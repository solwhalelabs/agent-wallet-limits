#![no_std]
//! Agent wallet with limits.
//!
//! An owner funds this contract with one Stellar token (a Stellar Asset Contract,
//! e.g. testnet XLM) and names an agent address. The agent can move tokens out of
//! the contract only when every rule set by the owner holds:
//!
//! * the wallet is not paused and the agent has not been revoked,
//! * the recipient is on the owner's allow-list,
//! * the amount is positive and no more than the per-transaction limit,
//! * the amount keeps the agent's spend for the current UTC day within the daily limit.
//!
//! Only the owner can change the rules, pause, revoke, rotate the agent or withdraw.

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, token, Address, Env,
};

const DAY_SECONDS: u64 = 86_400;
/// Keep instance and persistent entries alive for about 30 days, extend when below ~7 days.
const TTL_THRESHOLD: u32 = 120_960;
const TTL_EXTEND: u32 = 518_400;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    Paused = 1,
    AgentRevoked = 2,
    RecipientNotAllowed = 3,
    InvalidAmount = 4,
    OverPerTxLimit = 5,
    OverDailyLimit = 6,
    InvalidLimit = 7,
    InsufficientBalance = 8,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Owner,
    Agent,
    Token,
    PerTxLimit,
    DailyLimit,
    Paused,
    Revoked,
    /// (utc_day, amount spent that day)
    DaySpend,
    Allowed(Address),
}

#[contractevent]
pub struct Paid {
    #[topic]
    pub agent: Address,
    #[topic]
    pub to: Address,
    pub amount: i128,
    pub spent_today: i128,
}

#[contractevent]
pub struct PausedSet {
    #[topic]
    pub owner: Address,
    pub paused: bool,
}

#[contractevent]
pub struct AgentRevokedEvent {
    #[topic]
    pub owner: Address,
    pub agent: Address,
}

#[contractevent]
pub struct AgentSet {
    #[topic]
    pub owner: Address,
    pub agent: Address,
}

#[contractevent]
pub struct LimitsSet {
    #[topic]
    pub owner: Address,
    pub per_tx_limit: i128,
    pub daily_limit: i128,
}

#[contractevent]
pub struct AllowListSet {
    #[topic]
    pub recipient: Address,
    pub allowed: bool,
}

#[contractevent]
pub struct Withdrawn {
    #[topic]
    pub owner: Address,
    pub to: Address,
    pub amount: i128,
}

#[contract]
pub struct AgentWallet;

fn owner(env: &Env) -> Address {
    env.storage().instance().get(&DataKey::Owner).unwrap()
}

fn require_owner(env: &Env) {
    owner(env).require_auth();
}

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND);
}

fn utc_day(env: &Env) -> u64 {
    env.ledger().timestamp() / DAY_SECONDS
}

/// Amount the agent has spent during the current UTC day.
fn spent_today(env: &Env) -> i128 {
    match env
        .storage()
        .instance()
        .get::<_, (u64, i128)>(&DataKey::DaySpend)
    {
        Some((day, spent)) if day == utc_day(env) => spent,
        _ => 0,
    }
}

fn get_i128(env: &Env, key: &DataKey) -> i128 {
    env.storage().instance().get(key).unwrap_or(0)
}

fn get_bool(env: &Env, key: &DataKey) -> bool {
    env.storage().instance().get(key).unwrap_or(false)
}

#[contractimpl]
impl AgentWallet {
    /// Create the wallet. `per_tx_limit` and `daily_limit` are in the token's
    /// smallest unit and must satisfy 0 < per_tx_limit <= daily_limit.
    pub fn __constructor(
        env: Env,
        owner: Address,
        agent: Address,
        token: Address,
        per_tx_limit: i128,
        daily_limit: i128,
    ) -> Result<(), Error> {
        if per_tx_limit <= 0 || daily_limit < per_tx_limit {
            return Err(Error::InvalidLimit);
        }
        let s = env.storage().instance();
        s.set(&DataKey::Owner, &owner);
        s.set(&DataKey::Agent, &agent);
        s.set(&DataKey::Token, &token);
        s.set(&DataKey::PerTxLimit, &per_tx_limit);
        s.set(&DataKey::DailyLimit, &daily_limit);
        s.set(&DataKey::Paused, &false);
        s.set(&DataKey::Revoked, &false);
        bump_instance(&env);
        Ok(())
    }

    /// Agent pays `amount` of the wallet token to an allow-listed `to`.
    /// Needs the agent's authorization. Fails if any owner rule is broken.
    pub fn pay(env: Env, to: Address, amount: i128) -> Result<(), Error> {
        let agent: Address = env.storage().instance().get(&DataKey::Agent).unwrap();
        agent.require_auth();

        if get_bool(&env, &DataKey::Paused) {
            return Err(Error::Paused);
        }
        if get_bool(&env, &DataKey::Revoked) {
            return Err(Error::AgentRevoked);
        }
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let per_tx = get_i128(&env, &DataKey::PerTxLimit);
        if amount > per_tx {
            return Err(Error::OverPerTxLimit);
        }
        if !Self::is_allowed(env.clone(), to.clone()) {
            return Err(Error::RecipientNotAllowed);
        }
        let spent = spent_today(&env);
        let new_spent = spent.checked_add(amount).ok_or(Error::OverDailyLimit)?;
        if new_spent > get_i128(&env, &DataKey::DailyLimit) {
            return Err(Error::OverDailyLimit);
        }

        let token_id: Address = env.storage().instance().get(&DataKey::Token).unwrap();
        let client = token::TokenClient::new(&env, &token_id);
        let me = env.current_contract_address();
        if client.balance(&me) < amount {
            return Err(Error::InsufficientBalance);
        }

        env.storage()
            .instance()
            .set(&DataKey::DaySpend, &(utc_day(&env), new_spent));
        bump_instance(&env);
        client.transfer(&me, &to, &amount);

        Paid {
            agent,
            to,
            amount,
            spent_today: new_spent,
        }
        .publish(&env);
        Ok(())
    }

    // ----- owner controls -----

    /// Owner pauses (true) or resumes (false) agent payments.
    pub fn set_paused(env: Env, paused: bool) {
        require_owner(&env);
        env.storage().instance().set(&DataKey::Paused, &paused);
        bump_instance(&env);
        PausedSet {
            owner: owner(&env),
            paused,
        }
        .publish(&env);
    }

    /// Owner stops the current agent from paying. Only `set_agent` undoes this.
    pub fn revoke_agent(env: Env) {
        require_owner(&env);
        env.storage().instance().set(&DataKey::Revoked, &true);
        bump_instance(&env);
        let agent: Address = env.storage().instance().get(&DataKey::Agent).unwrap();
        AgentRevokedEvent {
            owner: owner(&env),
            agent,
        }
        .publish(&env);
    }

    /// Owner names a (new) agent and clears the revoked flag.
    pub fn set_agent(env: Env, agent: Address) {
        require_owner(&env);
        env.storage().instance().set(&DataKey::Agent, &agent);
        env.storage().instance().set(&DataKey::Revoked, &false);
        bump_instance(&env);
        AgentSet {
            owner: owner(&env),
            agent,
        }
        .publish(&env);
    }

    /// Owner changes both limits. Requires 0 < per_tx_limit <= daily_limit.
    pub fn set_limits(env: Env, per_tx_limit: i128, daily_limit: i128) -> Result<(), Error> {
        require_owner(&env);
        if per_tx_limit <= 0 || daily_limit < per_tx_limit {
            return Err(Error::InvalidLimit);
        }
        env.storage()
            .instance()
            .set(&DataKey::PerTxLimit, &per_tx_limit);
        env.storage()
            .instance()
            .set(&DataKey::DailyLimit, &daily_limit);
        bump_instance(&env);
        LimitsSet {
            owner: owner(&env),
            per_tx_limit,
            daily_limit,
        }
        .publish(&env);
        Ok(())
    }

    /// Owner adds (true) or removes (false) a recipient on the allow-list.
    pub fn set_allowed(env: Env, recipient: Address, allowed: bool) {
        require_owner(&env);
        let key = DataKey::Allowed(recipient.clone());
        if allowed {
            env.storage().persistent().set(&key, &true);
            env.storage()
                .persistent()
                .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND);
        } else {
            env.storage().persistent().remove(&key);
        }
        bump_instance(&env);
        AllowListSet { recipient, allowed }.publish(&env);
    }

    /// Owner moves `amount` of the wallet token to `to`. Works while paused.
    pub fn withdraw(env: Env, to: Address, amount: i128) -> Result<(), Error> {
        require_owner(&env);
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let token_id: Address = env.storage().instance().get(&DataKey::Token).unwrap();
        let client = token::TokenClient::new(&env, &token_id);
        let me = env.current_contract_address();
        if client.balance(&me) < amount {
            return Err(Error::InsufficientBalance);
        }
        client.transfer(&me, &to, &amount);
        Withdrawn {
            owner: owner(&env),
            to,
            amount,
        }
        .publish(&env);
        Ok(())
    }

    // ----- views -----

    pub fn is_allowed(env: Env, recipient: Address) -> bool {
        env.storage()
            .persistent()
            .get(&DataKey::Allowed(recipient))
            .unwrap_or(false)
    }

    pub fn spent_today(env: Env) -> i128 {
        spent_today(&env)
    }

    /// How much more the agent may spend today under the daily limit (0 if paused or revoked).
    pub fn remaining_today(env: Env) -> i128 {
        if get_bool(&env, &DataKey::Paused) || get_bool(&env, &DataKey::Revoked) {
            return 0;
        }
        get_i128(&env, &DataKey::DailyLimit) - spent_today(&env)
    }

    pub fn balance(env: Env) -> i128 {
        let token_id: Address = env.storage().instance().get(&DataKey::Token).unwrap();
        token::TokenClient::new(&env, &token_id).balance(&env.current_contract_address())
    }

    pub fn owner(env: Env) -> Address {
        owner(&env)
    }

    pub fn agent(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Agent).unwrap()
    }

    pub fn token(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Token).unwrap()
    }

    pub fn per_tx_limit(env: Env) -> i128 {
        get_i128(&env, &DataKey::PerTxLimit)
    }

    pub fn daily_limit(env: Env) -> i128 {
        get_i128(&env, &DataKey::DailyLimit)
    }

    pub fn is_paused(env: Env) -> bool {
        get_bool(&env, &DataKey::Paused)
    }

    pub fn is_revoked(env: Env) -> bool {
        get_bool(&env, &DataKey::Revoked)
    }
}

mod test;
