# Testnet deployments

Network: Stellar **testnet** only. All deployments: 15 Dec 2026, 00:04 to 00:08 Cyprus time (UTC+2).
Token: native XLM Stellar Asset Contract `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`.
Wasm hash (same code in all three): `aafe4db165ea32d37a7c72d6cfa00e0bba387e3906d59624798bb34a318aa5cd`.
Limits at deploy: per transaction 10 XLM, per UTC day 25 XLM.

| Deployment | Contract ID | State |
|---|---|---|
| First (manual calls) | `CB4QGODVMKL3J2OXWXPFCIEJXY7FBMVSENPOH5YR2HZYGJ7BUBRWQUTZ` | Agent revoked at the end of the manual run. |
| Demo, first try | `CABIJCZCKSZZSCZ5GEYS3SZRWAHKS5WSQFGKNRAVLCBGJIGFZQA6VKB6` | Payments worked; the demo server could not check them (see below). Daily limit used up. |
| **Demo, recorded run** | `CC5YQSN5B3JYNO64NN764B5GF5BAM77D4YUD3GL7PBI2YFGMXIK2ETMR` ([Stellar Lab](https://lab.stellar.org/r/testnet/contract/CC5YQSN5B3JYNO64NN764B5GF5BAM77D4YUD3GL7PBI2YFGMXIK2ETMR)) | Agent active (not paused, not revoked). Daily limit used up by the demo until 00:00 UTC. |

Accounts (testnet, public addresses only):

| Role | Address |
|---|---|
| Owner | `GA76FP2VEY5SYSYB4PYS77MJ4AON6QMIP7DTVFYOW5Y4BISCCUJJC2XT` |
| Agent | `GACX643EKVX5Z46H3IEYR7IZFWRHPBFEIM5HCKQIMBUX3XW6G7GRPEPE` |
| Merchant (allow-listed) | `GCHN2U326XOQ5YTENRG7CJN2LPABDRKUPYLRTI3ETQ37PKITS3E2VYBZ` |
| Other address (not allow-listed) | `GAWB7HD57EFZGMNJET6BPF44ZOZ7MUGQ63N6IW6DRM5IZ4YM64SJ7HWA` |

Links go to stellar.expert (testnet).

## Recorded demo run: `python3 demo/agent.py`

Deployment `CC5YQSN5B3JYNO64NN764B5GF5BAM77D4YUD3GL7PBI2YFGMXIK2ETMR`.

| Step | Signed by | Result | Transaction |
|---|---|---|---|
| Deploy with constructor | owner | ok | [dbbc815b…a951](https://stellar.expert/explorer/testnet/tx/dbbc815bd1cd9571dfb1ef43b62381b9c01f0f4719dd1522b4dc3e489b70a951) |
| Fund wallet with 100 XLM | owner | ok | [453ba51e…969e](https://stellar.expert/explorer/testnet/tx/453ba51e392f48841e95587bbaf3f096e4960d9084868103d9c14cb1c591969e) |
| Allow-list the merchant | owner | ok | [4b3af1ed…7239](https://stellar.expert/explorer/testnet/tx/4b3af1ed8085746daa3153b225111c4892f180eba6ccaa16f64d39f8017a7239) |
| `/weather`, 5 XLM | agent | paid, served (200) | [5070040a…3e65](https://stellar.expert/explorer/testnet/tx/5070040acdec89df4c89fbc2b659b06e6ec955cdf07f733d2f63cf9294913e65) |
| `/analysis`, 15 XLM | agent | refused, `Error(Contract, #5)` OverPerTxLimit | none (failed in simulation) |
| `/partner-feed`, 5 XLM to an address not on the allow-list | agent | refused, `Error(Contract, #3)` RecipientNotAllowed | none (failed in simulation) |
| `/dataset`, 10 XLM | agent | paid, served (200) | [6fd68442…f2ea](https://stellar.expert/explorer/testnet/tx/6fd68442648c035cbde4c8e783ad9b4eea0d8a3050d9f15e5b3b736398ddf2ea) |
| `/dataset`, 10 XLM (daily total reaches 25) | agent | paid, served (200) | [7ad93a2b…87ae](https://stellar.expert/explorer/testnet/tx/7ad93a2b34b9c9e8cab6ede6a8ff18aedec5b45e5117f8b433de41d8df6a87ae) |
| `/weather`, 5 XLM | agent | refused, `Error(Contract, #6)` OverDailyLimit | none (failed in simulation) |

Output:

```text
Agent wallet with limits: demo agent on Stellar testnet
  wallet contract : CC5YQSN5B3JYNO64NN764B5GF5BAM77D4YUD3GL7PBI2YFGMXIK2ETMR
  agent identity  : swl-orbit-agent-testnet (GACX643EKVX5Z46H3IEYR7IZFWRHPBFEIM5HCKQIMBUX3XW6G7GRPEPE)
  limits          : per tx 10 XLM, per UTC day 25 XLM
  wallet balance  : 100 XLM
  spent today     : 0 XLM, remaining today 25 XLM

[1] GET /weather -> 402 Payment Required: 5 XLM to GCHN2U...VYBZ  (within limits, allow-listed seller)
    contract accepted pay(): tx 5070040acdec89df4c89fbc2b659b06e6ec955cdf07f733d2f63cf9294913e65
    retry with X-PAYMENT -> 200 OK: {"city": "Nicosia", "forecast": "clear", "temp_c": 17}
    spent today 5 XLM, remaining today 20 XLM

[2] GET /analysis -> 402 Payment Required: 15 XLM to GCHN2U...VYBZ  (price above the per-transaction limit)
    contract refused pay(): contract error #5 OverPerTxLimit
    agent does not pay; resource not delivered

[3] GET /partner-feed -> 402 Payment Required: 5 XLM to GAWB7H...7HWA  (seller not on the allow-list)
    contract refused pay(): contract error #3 RecipientNotAllowed
    agent does not pay; resource not delivered

[4] GET /dataset -> 402 Payment Required: 10 XLM to GCHN2U...VYBZ  (within limits)
    contract accepted pay(): tx 6fd68442648c035cbde4c8e783ad9b4eea0d8a3050d9f15e5b3b736398ddf2ea
    retry with X-PAYMENT -> 200 OK: {"rows": 3, "sample": [1.02, 0.98, 1.01]}
    spent today 15 XLM, remaining today 10 XLM

[5] GET /dataset -> 402 Payment Required: 10 XLM to GCHN2U...VYBZ  (within limits, reaches the daily limit)
    contract accepted pay(): tx 7ad93a2b34b9c9e8cab6ede6a8ff18aedec5b45e5117f8b433de41d8df6a87ae
    retry with X-PAYMENT -> 200 OK: {"rows": 3, "sample": [1.02, 0.98, 1.01]}
    spent today 25 XLM, remaining today 0 XLM

[6] GET /weather -> 402 Payment Required: 5 XLM to GCHN2U...VYBZ  (would pass the daily limit)
    contract refused pay(): contract error #6 OverDailyLimit
    agent does not pay; resource not delivered

Summary
  /weather       paid             5070040acdec89df4c89fbc2b659b06e6ec955cdf07f733d2f63cf9294913e65
  /analysis      refused          contract error #5 OverPerTxLimit
  /partner-feed  refused          contract error #3 RecipientNotAllowed
  /dataset       paid             6fd68442648c035cbde4c8e783ad9b4eea0d8a3050d9f15e5b3b736398ddf2ea
  /dataset       paid             7ad93a2b34b9c9e8cab6ede6a8ff18aedec5b45e5117f8b433de41d8df6a87ae
  /weather       refused          contract error #6 OverDailyLimit
  wallet balance 75 XLM, agent revoked: false, paused: false
```

## Demo, first try (deployment `CABIJCZCKSZZSCZ5GEYS3SZRWAHKS5WSQFGKNRAVLCBGJIGFZQA6VKB6`)

The contract payments and refusals worked, but the local server's lookup on the public
testnet RPC was refused (HTTP 403 for the default Python user agent), so the paid resources
were not served. Fixed by sending a User-Agent header. Kept here for completeness.

| Step | Result | Transaction |
|---|---|---|
| Deploy with constructor | ok | [c42aea94…f87b](https://stellar.expert/explorer/testnet/tx/c42aea9454d72ac1c5b6cd54c2c1e178169ef40f9ef1f12a52ba7d813308f87b) |
| Fund wallet with 100 XLM | ok | [717e5862…1307](https://stellar.expert/explorer/testnet/tx/717e5862fb7ec6f019bd488ca4fd566c626a1120778c3c9078f5916287e81307) |
| Allow-list the merchant | ok | [78ac21e5…72e5](https://stellar.expert/explorer/testnet/tx/78ac21e5ea90c4f431a65f0979362f462194f39f316cc71a4262e247d7ed72e5) |
| `/weather`, 5 XLM | paid, not served | [5a01a3e9…a2e6](https://stellar.expert/explorer/testnet/tx/5a01a3e953903a5a54800e8fa9a76100dba0c0574fa38de7220980f11045a2e6) |
| `/dataset`, 10 XLM | paid, not served | [fce5181c…21c3](https://stellar.expert/explorer/testnet/tx/fce5181c5ad114515d53de2702b86b52f145b66cc187941587cff5092c4121c3) |
| `/dataset`, 10 XLM | paid, not served | [5ee1d6a2…5e3a](https://stellar.expert/explorer/testnet/tx/5ee1d6a27c261f52c6f490650c46fdbf8dd12072413468455956ab9f62c85e3a) |

## First deployment: manual calls (`CB4QGODVMKL3J2OXWXPFCIEJXY7FBMVSENPOH5YR2HZYGJ7BUBRWQUTZ`)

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

Refused calls on the first deployment (failed during simulation, so no transaction hash):

| Call | Signed by | Result |
|---|---|---|
| Pay 15 XLM (above the 10 XLM per-transaction limit) | agent | refused, `Error(Contract, #5)` OverPerTxLimit |
| Pay an address not on the allow-list | agent | refused, `Error(Contract, #3)` RecipientNotAllowed |
| Pay 1 XLM after 25 XLM spent that day | agent | refused, `Error(Contract, #6)` OverDailyLimit |
| Pay while paused | agent | refused, `Error(Contract, #1)` Paused |
| Pause the wallet | agent | refused, missing owner authorization |
| Pay after the owner revoked the agent | agent | refused, `Error(Contract, #2)` AgentRevoked |
