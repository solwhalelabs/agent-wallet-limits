# Testnet deployment

Network: Stellar **testnet** only. Deployed 15 Dec 2026, around 00:04 Cyprus time (UTC+2).
Token: native XLM Stellar Asset Contract `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`.

- Contract ID: `CB4QGODVMKL3J2OXWXPFCIEJXY7FBMVSENPOH5YR2HZYGJ7BUBRWQUTZ`
  ([Stellar Lab](https://lab.stellar.org/r/testnet/contract/CB4QGODVMKL3J2OXWXPFCIEJXY7FBMVSENPOH5YR2HZYGJ7BUBRWQUTZ))
- Wasm hash: `aafe4db165ea32d37a7c72d6cfa00e0bba387e3906d59624798bb34a318aa5cd`
- Limits at deploy: per transaction 10 XLM, per UTC day 25 XLM.

Accounts (testnet, public addresses only):

| Role | Address |
|---|---|
| Owner | `GA76FP2VEY5SYSYB4PYS77MJ4AON6QMIP7DTVFYOW5Y4BISCCUJJC2XT` |
| Agent | `GACX643EKVX5Z46H3IEYR7IZFWRHPBFEIM5HCKQIMBUX3XW6G7GRPEPE` |
| Merchant (allow-listed) | `GCHN2U326XOQ5YTENRG7CJN2LPABDRKUPYLRTI3ETQ37PKITS3E2VYBZ` |
| Other address (not allow-listed) | `GAWB7HD57EFZGMNJET6BPF44ZOZ7MUGQ63N6IW6DRM5IZ4YM64SJ7HWA` |

## Transactions

Links go to stellar.expert (testnet).

| Step | Signed by | Result | Transaction |
|---|---|---|---|
| Upload wasm | owner | ok | [04178f62…1671](https://stellar.expert/explorer/testnet/tx/04178f626c91043e021a93bbcc2009d2e7ab028a8f7f30847c3d99c203a21671) |
| Deploy with constructor | owner | ok | [4a524f70…1fc0](https://stellar.expert/explorer/testnet/tx/4a524f70ea8d1bea0f9adaae512a3fd005618e0f8265a801a8a98dac19ab1fc0) |
| Fund wallet with 100 XLM | owner | ok | [8c3f8163…7441](https://stellar.expert/explorer/testnet/tx/8c3f8163a8f8119760fa0c0517c32ffd9b23fa0169ce4953b2b226b062777441) |
| Allow-list the merchant | owner | ok | [c03b1579…1b24](https://stellar.expert/explorer/testnet/tx/c03b1579c4b0a7667d79a035f8800b5ed3efadc9b7a78e4794c15b605f651b24) |
| Pay 5 XLM to merchant | agent | ok | [b0d89041…c185](https://stellar.expert/explorer/testnet/tx/b0d89041ceeba2e9166e2e7dc52c029c17c44a8bb6205b3854704c30395cc185) |
| Pay 10 XLM | agent | ok | [739fccac…c67e](https://stellar.expert/explorer/testnet/tx/739fccac9e6474a4d2331f6583f01df62c5c25b392fadf9dc314f3499e2fc67e) |
| Pay 10 XLM (daily total reaches 25) | agent | ok | [884fe4af…32fb](https://stellar.expert/explorer/testnet/tx/884fe4af8184169de72945af0303c9be86aca6181503d3f7b0343eaba31b32fb) |
| Owner pauses | owner | ok | [8fbfa5fb…4344](https://stellar.expert/explorer/testnet/tx/8fbfa5fbd69df5e405ce833cf4abf2eb234abde7de042a249831bfdbb17a4344) |
| Owner unpauses | owner | ok | [33551d40…129b2](https://stellar.expert/explorer/testnet/tx/33551d402f46ce03fc086220dd6489b8368106dce2bcc4b6dbcf1dc5308129b2) |
| Owner revokes agent | owner | ok | [ca11ac75…1d04](https://stellar.expert/explorer/testnet/tx/ca11ac75d65b2d85da2d353da46962833843ca174a90c0a46751f1f3735a1d04) |
| Owner withdraws 10 XLM | owner | ok | [a2106722…3156](https://stellar.expert/explorer/testnet/tx/a21067227e06f50eb5e7b388650436a87e379efced85307902fbd298dfce3156) |

## Refused calls

These calls failed during simulation, so they were not submitted and have no transaction hash.
The error codes match the table in the README.

| Call | Signed by | Result |
|---|---|---|
| Pay 15 XLM (above the 10 XLM per-transaction limit) | agent | refused, `Error(Contract, #5)` OverPerTxLimit |
| Pay an address not on the allow-list | agent | refused, `Error(Contract, #3)` RecipientNotAllowed |
| Pay 1 XLM after 25 XLM spent that day | agent | refused, `Error(Contract, #6)` OverDailyLimit |
| Pay while paused | agent | refused, `Error(Contract, #1)` Paused |
| Pause the wallet | agent | refused, missing owner authorization |
| Pay after the owner revoked the agent | agent | refused, `Error(Contract, #2)` AgentRevoked |

State after the run: `spent_today` 25 XLM, `remaining_today` 0, wallet balance 65 XLM, `is_revoked` true.
