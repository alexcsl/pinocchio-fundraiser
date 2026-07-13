mod common;

use common::*;
use solana_signer::Signer;

#[test]
fn check_contributions_target_not_met() {
    let mut env = setup();
    initialize_fundraiser(&mut env);
    let maker = env.maker.insecure_clone();
    let (contributor, _) = fund_contributor(&mut env, 10_000_000);

    let ix = ix_contribute(&contributor.pubkey(), &maker.pubkey(), &env.mint, 2_000_000);
    send_ix(&mut env.svm, ix, &contributor).unwrap();

    let ix = ix_check_contributions(&maker.pubkey(), &env.mint);
    let result = send_ix(&mut env.svm, ix, &maker);
    assert_custom_error(result, 0); // TargetNotMet
}

#[test]
fn check_contributions_success() {
    let mut env = setup();
    initialize_fundraiser(&mut env);
    let maker = env.maker.insecure_clone();

    // the per contributor cap is 10% of the target
    // so ten contributors of 3M each are needed to reach 30M
    for _ in 0..10 {
        let (contributor, _) = fund_contributor(&mut env, 3_000_000);
        let ix = ix_contribute(&contributor.pubkey(), &maker.pubkey(), &env.mint, 3_000_000);
        send_ix(&mut env.svm, ix, &contributor).unwrap();
    }

    let fundraiser = fundraiser_pda(&maker.pubkey());
    let vault = ata(&fundraiser, &env.mint);
    assert_eq!(token_balance(&env.svm, &vault), TARGET);

    // maker_ata does not exist yet, the instruction creates it on the fly
    let maker_ata = ata(&maker.pubkey(), &env.mint);
    assert!(env.svm.get_account(&maker_ata).is_none());

    let ix = ix_check_contributions(&maker.pubkey(), &env.mint);
    send_ix(&mut env.svm, ix, &maker).unwrap();

    assert_eq!(token_balance(&env.svm, &maker_ata), TARGET);
    assert_eq!(token_balance(&env.svm, &vault), 0);
    assert!(is_closed(&env.svm, &fundraiser));
}
