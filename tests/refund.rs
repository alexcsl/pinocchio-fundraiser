mod common;

use common::*;
use solana_signer::Signer;

#[test]
fn refund_before_end() {
    let mut env = setup();
    initialize_fundraiser(&mut env);
    let maker = env.maker.pubkey();
    let (contributor, _) = fund_contributor(&mut env, 10_000_000);

    let ix = ix_contribute(&contributor.pubkey(), &maker, &env.mint, 1_000_000);
    send_ix(&mut env.svm, ix, &contributor).unwrap();

    let ix = ix_refund(&contributor.pubkey(), &maker, &env.mint);
    let result = send_ix(&mut env.svm, ix, &contributor);
    assert_custom_error(result, 5); // FundraiserNotEnded
}

#[test]
fn refund_success() {
    let mut env = setup();
    initialize_fundraiser(&mut env);
    let maker = env.maker.pubkey();
    let (contributor, contributor_ata) = fund_contributor(&mut env, 10_000_000);

    let ix = ix_contribute(&contributor.pubkey(), &maker, &env.mint, 1_000_000);
    send_ix(&mut env.svm, ix, &contributor).unwrap();

    let fundraiser = fundraiser_pda(&maker);
    let vault = ata(&fundraiser, &env.mint);
    assert_eq!(token_balance(&env.svm, &vault), 1_000_000);
    assert_eq!(token_balance(&env.svm, &contributor_ata), 9_000_000);

    // past the deadline with the 30M target unmet, so refund is allowed
    warp(&mut env.svm, DURATION_DAYS as i64 * ONE_DAY + 1);

    let ix = ix_refund(&contributor.pubkey(), &maker, &env.mint);
    send_ix(&mut env.svm, ix, &contributor).unwrap();

    assert_eq!(token_balance(&env.svm, &vault), 0);
    assert_eq!(token_balance(&env.svm, &contributor_ata), 10_000_000);
    assert_eq!(fundraiser_current_amount(&env.svm, &fundraiser), 0);

    let contributor_account = contributor_pda(&fundraiser, &contributor.pubkey());
    assert!(is_closed(&env.svm, &contributor_account));
}
