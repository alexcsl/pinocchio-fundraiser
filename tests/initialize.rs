mod common;

use common::*;
use solana_signer::Signer;

#[test]
fn initialize_happy() {
    let mut env = setup();
    let maker = env.maker.pubkey();

    let before = env.svm.get_sysvar::<solana_clock::Clock>().unix_timestamp;
    initialize_fundraiser(&mut env);

    let fundraiser = fundraiser_pda(&maker);
    let account = env.svm.get_account(&fundraiser).unwrap();
    assert_eq!(account.owner, PROGRAM_ID);
    assert_eq!(account.data.len(), 90);
    assert_eq!(&account.data[0..32], maker.as_ref());
    assert_eq!(&account.data[32..64], env.mint.as_ref());
    assert_eq!(
        u64::from_le_bytes(account.data[64..72].try_into().unwrap()),
        TARGET
    );
    assert_eq!(fundraiser_current_amount(&env.svm, &fundraiser), 0);
    assert_eq!(
        i64::from_le_bytes(account.data[80..88].try_into().unwrap()),
        before
    );
    assert_eq!(account.data[88], DURATION_DAYS);

    let vault = ata(&fundraiser, &env.mint);
    assert_eq!(env.svm.get_account(&vault).unwrap().owner, TOKEN_PROGRAM_ID);
    assert_eq!(token_balance(&env.svm, &vault), 0);
}

#[test]
fn initialize_amount_too_low() {
    let mut env = setup();
    let maker = env.maker.insecure_clone();

    // 3^6 is 729 and anything at or below that is rejected
    let ix = ix_initialize(&maker.pubkey(), &env.mint, 729, DURATION_DAYS);
    let result = send_ix(&mut env.svm, ix, &maker);
    assert_custom_error(result, 7); // InvalidAmount
}

#[test]
fn initialize_with_existing_vault() {
    let mut env = setup();
    let maker = env.maker.insecure_clone();
    let fundraiser = fundraiser_pda(&maker.pubkey());

    // anyone can create the ATA for the PDA ahead of time
    // this must not block initialization, which is why CreateIdempotent is used
    litesvm_token::CreateAssociatedTokenAccount::new(&mut env.svm, &maker, &env.mint)
        .owner(&fundraiser)
        .send()
        .unwrap();

    initialize_fundraiser(&mut env);

    let vault = ata(&fundraiser, &env.mint);
    assert_eq!(token_balance(&env.svm, &vault), 0);
    assert_eq!(env.svm.get_account(&fundraiser).unwrap().owner, PROGRAM_ID);
}
