# Agent Wallet with Limits (Stellar Soroban)

A Soroban contract that holds an allowance for an AI agent and lets the agent spend it
only inside rules the owner sets on-chain:

- **Per-transaction limit**: one payment can be at most `per_tx_limit`.
- **Daily limit**: the agent's payments in one UTC day add up to at most `daily_limit`. The counter resets at 00:00 UTC.
- **Recipient allow-list**: the agent can pay only addresses the owner has added.
- **Owner-only controls**: pause and unpause, revoke the agent, name a new agent, change limits, edit the allow-list, and withdraw.

**Who it is for:** people and teams that give an AI agent a budget, for example to pay for
APIs or services, and want the chain itself to refuse payments outside the budget or to
unknown recipients, with a one-call stop.

Built for Stellar Hacks: Full Orbit (DoraHacks). All code in this repository was written
during the hackathon period (from 14 Dec 2026). The idea follows the organisers' prompt
"Agent wallet with real limits".

## Status

- Contract: written, 15 unit tests pass, deployed on **Stellar testnet**.
- Works with one token per wallet, set at deploy time (the testnet deployment uses native XLM).
- Not done yet: no x402 or MPP payment flow, no client or dashboard, no mainnet deployment.
- Not reviewed by a third party.

## How it works

| Function | Who | What it does |
|---|---|---|
| `__constructor(owner, agent, token, per_tx_limit, daily_limit)` | deployer | Sets the owner, agent, token and limits. Requires `0 < per_tx_limit <= daily_limit`. |
| `pay(to, amount)` | agent | Pays `amount` of the token to `to` if every rule holds. |
| `set_paused(paused)` | owner | Stops or resumes agent payments. |
| `revoke_agent()` | owner | Stops the current agent from paying. |
| `set_agent(agent)` | owner | Names a new agent and clears the revoked flag. |
| `set_limits(per_tx_limit, daily_limit)` | owner | Changes both limits. |
| `set_allowed(recipient, allowed)` | owner | Adds or removes a recipient. |
| `withdraw(to, amount)` | owner | Moves funds out, also while paused. |
| `is_allowed`, `spent_today`, `remaining_today`, `balance`, `owner`, `agent`, `token`, `per_tx_limit`, `daily_limit`, `is_paused`, `is_revoked` | anyone | Read-only views. |

`pay` fails with a contract error when a rule is broken:

| Code | Name | Meaning |
|---|---|---|
| 1 | Paused | The owner paused the wallet. |
| 2 | AgentRevoked | The owner revoked the agent. |
| 3 | RecipientNotAllowed | `to` is not on the allow-list. |
| 4 | InvalidAmount | `amount` is zero or negative. |
| 5 | OverPerTxLimit | `amount` is above the per-transaction limit. |
| 6 | OverDailyLimit | The payment would pass the daily limit. |
| 7 | InvalidLimit | Limits break `0 < per_tx_limit <= daily_limit`. |
| 8 | InsufficientBalance | The wallet holds less than `amount`. |

Anyone can top up the wallet by sending the token to the contract address.

## How to run

Requirements: Rust stable (`rustup default stable`, 1.84 or newer), the `wasm32v1-none`
target (`rustup target add wasm32v1-none`) and Stellar CLI 30.0.1. No environment variables
or secrets are needed for the tests.

Run the unit tests:

```sh
cargo test
```

Build the contract:

```sh
stellar contract build
```

### Try it on testnet

These commands use testnet only. Create three throwaway testnet identities (keys stay in the
Stellar CLI config directory):

```sh
stellar keys generate wallet-owner --network testnet --fund
stellar keys generate wallet-agent --network testnet --fund
stellar keys generate wallet-merchant --network testnet --fund
```

Deploy, with a per-transaction limit of 10 XLM and a daily limit of 25 XLM (amounts are in stroops):

```sh
XLM=$(stellar contract id asset --asset native --network testnet)
stellar contract deploy --wasm target/wasm32v1-none/release/agent_wallet.wasm \
  --source-account wallet-owner --network testnet --alias agent-wallet -- \
  --owner $(stellar keys address wallet-owner) --agent $(stellar keys address wallet-agent) \
  --token $XLM --per_tx_limit 100000000 --daily_limit 250000000
```

Fund the wallet with 100 XLM, allow the merchant, then pay as the agent:

```sh
stellar contract invoke --id $XLM --source-account wallet-owner --network testnet -- \
  transfer --from $(stellar keys address wallet-owner) --to agent-wallet --amount 1000000000
stellar contract invoke --id agent-wallet --source-account wallet-owner --network testnet -- \
  set_allowed --recipient $(stellar keys address wallet-merchant) --allowed true
stellar contract invoke --id agent-wallet --source-account wallet-agent --network testnet -- \
  pay --to $(stellar keys address wallet-merchant) --amount 50000000
```

A payment above the per-transaction limit is refused with `Error(Contract, #5)`:

```sh
stellar contract invoke --id agent-wallet --source-account wallet-agent --network testnet -- \
  pay --to $(stellar keys address wallet-merchant) --amount 150000000
```

## Testnet deployment

See [docs/TESTNET.md](docs/TESTNET.md) for the contract ID and transaction hashes.

## Licence

MIT. See [LICENSE](LICENSE).
