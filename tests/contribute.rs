mod common;

use common::*;
use solana_signer::Signer;

#[test]
fn contribute_happy_twice() {
    let mut env = setup();
    initialize_fundraiser(&mut env);
    let maker = env.maker.pubkey();
    let (contributor, contributor_ata) = fund_contributor(&mut env, 10_000_000);

    let fundraiser = fundraiser_pda(&maker);
    let vault = ata(&fundraiser, &env.mint);

    let ix = ix_contribute(&contributor.pubkey(), &maker, &env.mint, 1_000_000);
    send_ix(&mut env.svm, ix, &contributor).unwrap();

    assert_eq!(token_balance(&env.svm, &vault), 1_000_000);
    assert_eq!(token_balance(&env.svm, &contributor_ata), 9_000_000);
    assert_eq!(fundraiser_current_amount(&env.svm, &fundraiser), 1_000_000);

    let contributor_account = contributor_pda(&fundraiser, &contributor.pubkey());
    let data = env.svm.get_account(&contributor_account).unwrap().data;
    assert_eq!(u64::from_le_bytes(data[0..8].try_into().unwrap()), 1_000_000);

    // identical transactions are deduplicated, grab a fresh blockhash
    env.svm.expire_blockhash();

    let ix = ix_contribute(&contributor.pubkey(), &maker, &env.mint, 1_000_000);
    send_ix(&mut env.svm, ix, &contributor).unwrap();

    assert_eq!(token_balance(&env.svm, &vault), 2_000_000);
    assert_eq!(fundraiser_current_amount(&env.svm, &fundraiser), 2_000_000);
    let data = env.svm.get_account(&contributor_account).unwrap().data;
    assert_eq!(u64::from_le_bytes(data[0..8].try_into().unwrap()), 2_000_000);
}

#[test]
fn contribute_too_big() {
    let mut env = setup();
    initialize_fundraiser(&mut env);
    let maker = env.maker.pubkey();
    let (contributor, _) = fund_contributor(&mut env, 10_000_000);

    // max is 10% of the 30M target, so 3M
    let ix = ix_contribute(&contributor.pubkey(), &maker, &env.mint, 3_000_001);
    let result = send_ix(&mut env.svm, ix, &contributor);
    assert_custom_error(result, 2); // ContributionTooBig
}

#[test]
fn contribute_too_small() {
    let mut env = setup();
    initialize_fundraiser(&mut env);
    let maker = env.maker.pubkey();
    let (contributor, _) = fund_contributor(&mut env, 10_000_000);

    // minimum is one whole token, 10^6
    let ix = ix_contribute(&contributor.pubkey(), &maker, &env.mint, 999_999);
    let result = send_ix(&mut env.svm, ix, &contributor);
    assert_custom_error(result, 3); // ContributionTooSmall
}

#[test]
fn contribute_after_deadline() {
    let mut env = setup();
    initialize_fundraiser(&mut env);
    let maker = env.maker.pubkey();
    let (contributor, _) = fund_contributor(&mut env, 10_000_000);

    warp(&mut env.svm, DURATION_DAYS as i64 * ONE_DAY + 1);

    let ix = ix_contribute(&contributor.pubkey(), &maker, &env.mint, 1_000_000);
    let result = send_ix(&mut env.svm, ix, &contributor);
    assert_custom_error(result, 6); // FundraiserEnded
}

#[test]
fn contribute_over_personal_cap() {
    let mut env = setup();
    initialize_fundraiser(&mut env);
    let maker = env.maker.pubkey();
    let (contributor, _) = fund_contributor(&mut env, 10_000_000);

    // first contribution hits the per contributor cap of 3M exactly
    let ix = ix_contribute(&contributor.pubkey(), &maker, &env.mint, 3_000_000);
    send_ix(&mut env.svm, ix, &contributor).unwrap();

    let ix = ix_contribute(&contributor.pubkey(), &maker, &env.mint, 1_000_000);
    let result = send_ix(&mut env.svm, ix, &contributor);
    assert_custom_error(result, 4); // MaximumContributionsReached
}
