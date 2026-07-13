#![allow(dead_code)]

use litesvm::{
    types::{FailedTransactionMetadata, TransactionMetadata},
    LiteSVM,
};
use litesvm_token::{CreateAssociatedTokenAccount, CreateMint, MintTo};
use solana_clock::Clock;
use solana_instruction::{AccountMeta, Instruction};
use solana_keypair::Keypair;
use solana_message::Message;
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use solana_transaction::Transaction;

pub const PROGRAM_ID: Pubkey =
    Pubkey::from_str_const("38wNcA1owjZS1nrSG6GveNrw47ztjpLjbHJxvnqEisxV");
pub const TOKEN_PROGRAM_ID: Pubkey =
    Pubkey::from_str_const("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
pub const ATA_PROGRAM_ID: Pubkey =
    Pubkey::from_str_const("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL");
pub const SYSTEM_PROGRAM_ID: Pubkey = Pubkey::from_str_const("11111111111111111111111111111111");

pub const DECIMALS: u8 = 6;
pub const TARGET: u64 = 30_000_000; // 30 whole tokens at 6 decimals
pub const DURATION_DAYS: u8 = 7;
pub const ONE_DAY: i64 = 86_400;

pub struct Env {
    pub svm: LiteSVM,
    pub maker: Keypair,
    pub mint: Pubkey,
}

pub fn setup() -> Env {
    let mut svm = LiteSVM::new();
    svm.add_program_from_file(PROGRAM_ID, "target/deploy/fundraiser_pinocchio.so")
        .expect("run `cargo build-sbf` before `cargo test`");

    let maker = Keypair::new();
    svm.airdrop(&maker.pubkey(), 100_000_000_000).unwrap();

    let mint = CreateMint::new(&mut svm, &maker)
        .decimals(DECIMALS)
        .send()
        .unwrap();

    Env { svm, maker, mint }
}

/// Creates a funded contributor with a SOL airdrop, an ATA and `tokens` minted to it
pub fn fund_contributor(env: &mut Env, tokens: u64) -> (Keypair, Pubkey) {
    let contributor = Keypair::new();
    env.svm
        .airdrop(&contributor.pubkey(), 10_000_000_000)
        .unwrap();
    let ata = CreateAssociatedTokenAccount::new(&mut env.svm, &contributor, &env.mint)
        .send()
        .unwrap();
    MintTo::new(&mut env.svm, &env.maker, &env.mint, &ata, tokens)
        .send()
        .unwrap();
    (contributor, ata)
}

pub fn fundraiser_pda(maker: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"fundraiser", maker.as_ref()], &PROGRAM_ID).0
}

pub fn contributor_pda(fundraiser: &Pubkey, contributor: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[b"contributor", fundraiser.as_ref(), contributor.as_ref()],
        &PROGRAM_ID,
    )
    .0
}

pub fn ata(owner: &Pubkey, mint: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[owner.as_ref(), TOKEN_PROGRAM_ID.as_ref(), mint.as_ref()],
        &ATA_PROGRAM_ID,
    )
    .0
}

pub fn ix_initialize(maker: &Pubkey, mint: &Pubkey, amount: u64, duration: u8) -> Instruction {
    let fundraiser = fundraiser_pda(maker);
    let vault = ata(&fundraiser, mint);
    let mut data = vec![0u8];
    data.extend_from_slice(&amount.to_le_bytes());
    data.push(duration);
    Instruction {
        program_id: PROGRAM_ID,
        accounts: vec![
            AccountMeta::new(*maker, true),
            AccountMeta::new_readonly(*mint, false),
            AccountMeta::new(fundraiser, false),
            AccountMeta::new(vault, false),
            AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
            AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),
            AccountMeta::new_readonly(ATA_PROGRAM_ID, false),
        ],
        data,
    }
}

pub fn ix_contribute(
    contributor: &Pubkey,
    maker: &Pubkey,
    mint: &Pubkey,
    amount: u64,
) -> Instruction {
    let fundraiser = fundraiser_pda(maker);
    let mut data = vec![1u8];
    data.extend_from_slice(&amount.to_le_bytes());
    Instruction {
        program_id: PROGRAM_ID,
        accounts: vec![
            AccountMeta::new(*contributor, true),
            AccountMeta::new_readonly(*mint, false),
            AccountMeta::new(fundraiser, false),
            AccountMeta::new(contributor_pda(&fundraiser, contributor), false),
            AccountMeta::new(ata(contributor, mint), false),
            AccountMeta::new(ata(&fundraiser, mint), false),
            AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),
            AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
        ],
        data,
    }
}

pub fn ix_check_contributions(maker: &Pubkey, mint: &Pubkey) -> Instruction {
    let fundraiser = fundraiser_pda(maker);
    Instruction {
        program_id: PROGRAM_ID,
        accounts: vec![
            AccountMeta::new(*maker, true),
            AccountMeta::new_readonly(*mint, false),
            AccountMeta::new(fundraiser, false),
            AccountMeta::new(ata(&fundraiser, mint), false),
            AccountMeta::new(ata(maker, mint), false),
            AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),
            AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
            AccountMeta::new_readonly(ATA_PROGRAM_ID, false),
        ],
        data: vec![2u8],
    }
}

pub fn ix_refund(contributor: &Pubkey, maker: &Pubkey, mint: &Pubkey) -> Instruction {
    let fundraiser = fundraiser_pda(maker);
    Instruction {
        program_id: PROGRAM_ID,
        accounts: vec![
            AccountMeta::new(*contributor, true),
            AccountMeta::new_readonly(*maker, false),
            AccountMeta::new_readonly(*mint, false),
            AccountMeta::new(fundraiser, false),
            AccountMeta::new(contributor_pda(&fundraiser, contributor), false),
            AccountMeta::new(ata(contributor, mint), false),
            AccountMeta::new(ata(&fundraiser, mint), false),
            AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),
            AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
        ],
        data: vec![3u8],
    }
}

// the large Err variant is litesvm's own return type
#[allow(clippy::result_large_err)]
pub fn send_ix(
    svm: &mut LiteSVM,
    ix: Instruction,
    payer: &Keypair,
) -> Result<TransactionMetadata, FailedTransactionMetadata> {
    let message = Message::new(&[ix], Some(&payer.pubkey()));
    let tx = Transaction::new(&[payer], message, svm.latest_blockhash());
    svm.send_transaction(tx)
}

/// Initializes the standard test fundraiser with a 30M target over 7 days
pub fn initialize_fundraiser(env: &mut Env) {
    let ix = ix_initialize(&env.maker.pubkey(), &env.mint, TARGET, DURATION_DAYS);
    let maker = env.maker.insecure_clone();
    send_ix(&mut env.svm, ix, &maker).unwrap();
}

pub fn assert_custom_error(
    result: Result<TransactionMetadata, FailedTransactionMetadata>,
    code: u32,
) {
    let err = result.expect_err("expected the transaction to fail");
    let formatted = format!("{:?}", err.err);
    assert!(
        formatted.contains(&format!("Custom({code})")),
        "expected Custom({code}), got: {formatted}\nlogs: {:?}",
        err.meta.logs
    );
}

/// SPL token account balance, the amount field sits at offset 64
pub fn token_balance(svm: &LiteSVM, token_account: &Pubkey) -> u64 {
    let account = svm.get_account(token_account).unwrap();
    u64::from_le_bytes(account.data[64..72].try_into().unwrap())
}

/// Fundraiser.current_amount at offset 72, after 32 maker + 32 mint + 8 amount_to_raise
pub fn fundraiser_current_amount(svm: &LiteSVM, fundraiser: &Pubkey) -> u64 {
    let account = svm.get_account(fundraiser).unwrap();
    u64::from_le_bytes(account.data[72..80].try_into().unwrap())
}

pub fn is_closed(svm: &LiteSVM, address: &Pubkey) -> bool {
    svm.get_account(address)
        .is_none_or(|a| a.lamports == 0 && a.data.is_empty())
}

pub fn warp(svm: &mut LiteSVM, delta_seconds: i64) {
    let mut clock: Clock = svm.get_sysvar();
    clock.unix_timestamp += delta_seconds;
    svm.set_sysvar(&clock);
}
