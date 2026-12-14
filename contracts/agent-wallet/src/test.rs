#![cfg(test)]
extern crate std;

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger as _, MockAuth, MockAuthInvoke},
    token, Address, Env, IntoVal,
};

const PER_TX: i128 = 100;
const DAILY: i128 = 250;
const FUND: i128 = 1_000;
/// 2026-12-15 00:00 UTC-ish; exact value does not matter, only the day boundary.
const T0: u64 = 1_797_292_800;

struct Setup<'a> {
    env: Env,
    owner: Address,
    agent: Address,
    merchant: Address,
    stranger: Address,
    token: token::TokenClient<'a>,
    wallet: AgentWalletClient<'a>,
    wallet_id: Address,
}

fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(T0);

    let owner = Address::generate(&env);
    let agent = Address::generate(&env);
    let merchant = Address::generate(&env);
    let stranger = Address::generate(&env);

    let issuer = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(issuer);
    let token_id = sac.address();
    let token = token::TokenClient::new(&env, &token_id);
    let token_admin = token::StellarAssetClient::new(&env, &token_id);

    let wallet_id = env.register(
        AgentWallet,
        (
            owner.clone(),
            agent.clone(),
            token_id.clone(),
            PER_TX,
            DAILY,
        ),
    );
    let wallet = AgentWalletClient::new(&env, &wallet_id);
    token_admin.mint(&wallet_id, &FUND);
    wallet.set_allowed(&merchant, &true);

    Setup {
        env,
        owner,
        agent,
        merchant,
        stranger,
        token,
        wallet,
        wallet_id,
    }
}

#[test]
fn constructor_stores_config() {
    let s = setup();
    assert_eq!(s.wallet.owner(), s.owner);
    assert_eq!(s.wallet.agent(), s.agent);
    assert_eq!(s.wallet.per_tx_limit(), PER_TX);
    assert_eq!(s.wallet.daily_limit(), DAILY);
    assert_eq!(s.wallet.balance(), FUND);
    assert!(!s.wallet.is_paused());
    assert!(!s.wallet.is_revoked());
    assert!(s.wallet.is_allowed(&s.merchant));
    assert!(!s.wallet.is_allowed(&s.stranger));
}

/// True if deploying with these limits fails (the constructor returns InvalidLimit).
fn deploy_panics(
    env: &Env,
    o: &Address,
    a: &Address,
    t: &Address,
    per_tx: i128,
    daily: i128,
) -> bool {
    let env2 = env.clone();
    let args = (o.clone(), a.clone(), t.clone(), per_tx, daily);
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        env2.register(AgentWallet, args);
    }))
    .is_err()
}

#[test]
fn constructor_rejects_bad_limits() {
    let env = Env::default();
    env.mock_all_auths();
    let o = Address::generate(&env);
    let a = Address::generate(&env);
    let t = Address::generate(&env);
    assert!(deploy_panics(&env, &o, &a, &t, 0, 10));
    assert!(deploy_panics(&env, &o, &a, &t, 20, 10));
    assert!(!deploy_panics(&env, &o, &a, &t, 5, 10));
}

#[test]
fn agent_pays_allowed_recipient_within_limits() {
    let s = setup();
    s.wallet.pay(&s.merchant, &60);
    assert_eq!(s.token.balance(&s.merchant), 60);
    assert_eq!(s.wallet.balance(), FUND - 60);
    assert_eq!(s.wallet.spent_today(), 60);
    assert_eq!(s.wallet.remaining_today(), DAILY - 60);
}

#[test]
fn rejects_amount_over_per_tx_limit() {
    let s = setup();
    let r = s.wallet.try_pay(&s.merchant, &(PER_TX + 1));
    assert_eq!(r, Err(Ok(Error::OverPerTxLimit)));
    assert_eq!(s.token.balance(&s.merchant), 0);
}

#[test]
fn rejects_zero_or_negative_amount() {
    let s = setup();
    assert_eq!(
        s.wallet.try_pay(&s.merchant, &0),
        Err(Ok(Error::InvalidAmount))
    );
    assert_eq!(
        s.wallet.try_pay(&s.merchant, &-5),
        Err(Ok(Error::InvalidAmount))
    );
}

#[test]
fn rejects_recipient_not_on_allow_list() {
    let s = setup();
    assert_eq!(
        s.wallet.try_pay(&s.stranger, &10),
        Err(Ok(Error::RecipientNotAllowed))
    );
    // Removing a recipient takes effect immediately.
    s.wallet.set_allowed(&s.merchant, &false);
    assert_eq!(
        s.wallet.try_pay(&s.merchant, &10),
        Err(Ok(Error::RecipientNotAllowed))
    );
}

#[test]
fn enforces_daily_limit_across_payments() {
    let s = setup();
    s.wallet.pay(&s.merchant, &100);
    s.wallet.pay(&s.merchant, &100);
    s.wallet.pay(&s.merchant, &50);
    assert_eq!(s.wallet.spent_today(), DAILY);
    assert_eq!(s.wallet.remaining_today(), 0);
    assert_eq!(
        s.wallet.try_pay(&s.merchant, &1),
        Err(Ok(Error::OverDailyLimit))
    );
    assert_eq!(s.token.balance(&s.merchant), DAILY);
}

#[test]
fn daily_limit_resets_at_next_utc_day() {
    let s = setup();
    s.wallet.pay(&s.merchant, &100);
    s.wallet.pay(&s.merchant, &100);
    s.wallet.pay(&s.merchant, &50);
    // Same day, later: still blocked.
    s.env.ledger().set_timestamp(T0 + 3_600);
    assert_eq!(
        s.wallet.try_pay(&s.merchant, &1),
        Err(Ok(Error::OverDailyLimit))
    );
    // Next UTC day: spend counter starts again.
    s.env.ledger().set_timestamp(T0 + DAY_SECONDS);
    assert_eq!(s.wallet.spent_today(), 0);
    s.wallet.pay(&s.merchant, &100);
    assert_eq!(s.wallet.spent_today(), 100);
}

#[test]
fn pause_blocks_agent_and_unpause_restores() {
    let s = setup();
    s.wallet.set_paused(&true);
    assert_eq!(s.wallet.try_pay(&s.merchant, &10), Err(Ok(Error::Paused)));
    assert_eq!(s.wallet.remaining_today(), 0);
    // Owner can still withdraw while paused.
    s.wallet.withdraw(&s.owner, &100);
    assert_eq!(s.token.balance(&s.owner), 100);
    s.wallet.set_paused(&false);
    s.wallet.pay(&s.merchant, &10);
    assert_eq!(s.token.balance(&s.merchant), 10);
}

#[test]
fn revoke_blocks_agent_until_owner_sets_new_agent() {
    let s = setup();
    s.wallet.revoke_agent();
    assert!(s.wallet.is_revoked());
    assert_eq!(
        s.wallet.try_pay(&s.merchant, &10),
        Err(Ok(Error::AgentRevoked))
    );
    let new_agent = Address::generate(&s.env);
    s.wallet.set_agent(&new_agent);
    assert!(!s.wallet.is_revoked());
    assert_eq!(s.wallet.agent(), new_agent);
    s.wallet.pay(&s.merchant, &10);
}

#[test]
fn rejects_payment_when_wallet_balance_too_low() {
    let s = setup();
    s.wallet.set_limits(&1_000, &10_000);
    s.wallet.withdraw(&s.owner, &(FUND - 5));
    assert_eq!(
        s.wallet.try_pay(&s.merchant, &10),
        Err(Ok(Error::InsufficientBalance))
    );
}

#[test]
fn owner_can_change_limits() {
    let s = setup();
    s.wallet.set_limits(&20, &40);
    assert_eq!(s.wallet.per_tx_limit(), 20);
    assert_eq!(
        s.wallet.try_pay(&s.merchant, &21),
        Err(Ok(Error::OverPerTxLimit))
    );
    assert_eq!(
        s.wallet.try_set_limits(&50, &10),
        Err(Ok(Error::InvalidLimit))
    );
}

/// Without mocked auths, a call signed by someone other than the owner must fail.
fn auth_as(s: &Setup, who: &Address, fn_name: &str, args: soroban_sdk::Vec<soroban_sdk::Val>) {
    s.env.mock_auths(&[MockAuth {
        address: who,
        invoke: &MockAuthInvoke {
            contract: &s.wallet_id,
            fn_name,
            args,
            sub_invokes: &[],
        },
    }]);
}

#[test]
fn non_owner_cannot_pause_revoke_or_withdraw() {
    let s = setup();
    auth_as(&s, &s.agent, "set_paused", (true,).into_val(&s.env));
    assert!(s.wallet.try_set_paused(&true).is_err());

    auth_as(&s, &s.agent, "revoke_agent", ().into_val(&s.env));
    assert!(s.wallet.try_revoke_agent().is_err());

    auth_as(
        &s,
        &s.agent,
        "withdraw",
        (s.agent.clone(), 10i128).into_val(&s.env),
    );
    assert!(s.wallet.try_withdraw(&s.agent, &10).is_err());

    auth_as(
        &s,
        &s.stranger,
        "set_allowed",
        (s.stranger.clone(), true).into_val(&s.env),
    );
    assert!(s.wallet.try_set_allowed(&s.stranger, &true).is_err());
    assert!(!s.wallet.is_paused());
    assert!(!s.wallet.is_revoked());
}

#[test]
fn non_agent_cannot_pay() {
    let s = setup();
    auth_as(
        &s,
        &s.stranger,
        "pay",
        (s.merchant.clone(), 10i128).into_val(&s.env),
    );
    assert!(s.wallet.try_pay(&s.merchant, &10).is_err());
    assert_eq!(s.token.balance(&s.merchant), 0);
}

#[test]
fn pay_without_any_auth_fails() {
    let s = setup();
    s.env.set_auths(&[]);
    assert!(s.wallet.try_pay(&s.merchant, &10).is_err());
}
