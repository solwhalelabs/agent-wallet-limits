# Agent Wallet with Limits (Stellar Soroban)

A Soroban contract that holds a budget for an AI agent and enforces the owner's spending
rules on-chain, plus a small demo agent that buys data from x402-style paid APIs through it.

Built for Stellar Hacks: Full Orbit (DoraHacks). All code in this repository was written
during the hackathon period (from 14 Dec 2026). The idea follows the organisers' prompt
"Agent wallet with real limits".

## The problem

An AI agent that pays for APIs, data or services needs funds it can spend on its own. If the
agent holds the keys to a normal account, a bug, a bad prompt or a malicious paid endpoint can
drain the whole balance, pay an unknown recipient, or spend far more than intended. Checking
limits inside the agent's own code does not help when that code is what went wrong.

## Who it is for

- Developers running agents that pay per request, for example over x402 or MPP.
- Teams that want to give an agent a fixed budget and a list of approved sellers, and keep
  a one-call stop (pause or revoke) for themselves.

## How it works

```text
            owner (sets rules, pause / revoke / withdraw)
                              |
                              v
  +----------------+   402: price + payTo   +---------------------------+
  | paid API       | <------------------- | demo agent                |
  | (demo server)  |                      | demo/agent.py             |
  +----------------+                      +---------------------------+
          ^                                          |
          | retry with X-PAYMENT: tx hash            | pay(to = payTo, amount = price)
          |                                          v
          |                               +---------------------------+
          |                               | agent-wallet contract     |
          |                               |  - agent authorised?      |
          |                               |  - not paused / revoked?  |
          |                               |  - payTo allow-listed?    |
          |                               |  - amount <= per-tx limit?|
          |                               |  - day total <= daily?    |
          |                               +---------------------------+
          |                                          |
          +---- server checks the transfer  <--------+ token transfer to payTo
                in the tx on Stellar testnet            (only if every check passes)
```

The rules live in the contract, so they apply no matter what the agent does:

- **Per-transaction limit**: one payment can be at most `per_tx_limit`.
- **Daily limit**: the agent's payments in one UTC day add up to at most `daily_limit`. The counter resets at 00:00 UTC.
- **Recipient allow-list**: the agent can pay only addresses the owner has added.
- **Owner-only controls**: pause and unpause, revoke the agent, name a new agent, change limits, edit the allow-list, and withdraw.

### Contract functions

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

### Demo agent and paid server

- `demo/paid_server.py` is a tiny local HTTP server (Python standard library only). A request
  without payment gets HTTP 402 and a JSON body with the price, the recipient (`payTo`) and
  the network, in the style of x402. It listens on 127.0.0.1 only.
- `demo/agent.py` requests each endpoint, reads the 402, calls `pay` on the contract through
  the Stellar CLI (signed by the agent identity in the CLI config), and, if the contract
  accepts, retries the request with `X-PAYMENT: <tx hash>`. If the contract refuses, the agent
  reports the contract error and nothing is paid.
- Before serving, the paid server looks up the transaction on Stellar testnet RPC and checks
  that it succeeded, that it contains a token transfer from the wallet contract to the
  recipient for at least the price, and that the hash was not used before.

## Status

Works today:

- The contract, with 15 unit tests, deployed on **Stellar testnet**.
- The demo agent and local paid server, run end to end on testnet: three purchases paid and
  served, and three refusals (price over the per-transaction limit, seller not on the
  allow-list, daily limit reached). See [docs/TESTNET.md](docs/TESTNET.md).

Mocked, simplified or not done:

- The paid server is a **local stand-in** for an x402 service. It copies the 402 +
  `X-PAYMENT` flow but is not the x402 protocol or a real facilitator, and the demo data it
  returns is made up.
- Payments go straight from the wallet contract to the seller. The demo does not use x402
  signed payment payloads or MPP channels.
- One token per wallet, fixed at deploy time (the testnet deployments use native XLM).
- The demo uses ordinary testnet accounts for owner, agent and sellers. It does not use
  smart accounts, passkeys or Protocol 27 delegated authentication.
- The daily limit is per UTC calendar day, not a rolling 24 hours.
- No mainnet deployment, no user interface. Not reviewed by a third party.

## How to run

Requirements: Rust stable (`rustup default stable`, 1.84 or newer), the `wasm32v1-none`
target (`rustup target add wasm32v1-none`), Stellar CLI 30.0.1 and Python 3.9 or newer. No
environment variables are needed. The demo signs with testnet identities stored in the
Stellar CLI config directory; no secret key is read or printed by the demo.

Run the unit tests:

```sh
cargo test
```

Build the contract:

```sh
stellar contract build
```

### One-command demo (testnet)

`demo/demo-config.json` points at the testnet deployment and the agent identity used for the
recorded run. The agent identity must exist in your Stellar CLI config to sign. To run it with
your own identities, deploy as in the next section, then edit `demo/demo-config.json`:
`wallet` (contract ID), `agent_identity` (CLI identity name) and the `pay_to` recipients.

```sh
python3 demo/agent.py
```

It starts the local paid server, walks through six requests and prints each 402, each
contract payment or refusal with its error code, and a summary. The recorded output is in
[docs/TESTNET.md](docs/TESTNET.md). Note: the demo spends the wallet's daily limit, so a second
run on the same UTC day is refused with `OverDailyLimit` until 00:00 UTC, unless a fresh wallet
is deployed.

To run the server on its own: `python3 demo/paid_server.py --config demo/demo-config.json`.

### Deploy your own on testnet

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

## Testnet deployments

See [docs/TESTNET.md](docs/TESTNET.md) for contract IDs, transaction hashes and the demo output.

## Layout

```text
contracts/agent-wallet/   Soroban contract (src/lib.rs) and unit tests (src/test.rs)
demo/                     paid_server.py, agent.py, demo-config.json
docs/TESTNET.md           testnet contract IDs, tx hashes, demo output
```

## Licence

MIT. See [LICENSE](LICENSE).
