#!/usr/bin/env python3
"""Demo agent: buys data from x402-style paid endpoints and pays through the
agent-wallet contract on Stellar testnet.

For each endpoint the agent:
  1. requests the resource and reads the HTTP 402 payment requirement,
  2. asks the wallet contract to pay the price to the recipient (`pay`),
     signed by the agent identity held in the Stellar CLI config,
  3. if the contract accepts, retries the request with `X-PAYMENT: <tx hash>`,
  4. if the contract refuses, reports the contract error and does not pay.

The agent never reads a secret key: it passes the identity NAME to the Stellar
CLI, which signs from its own config directory.

Usage: python3 demo/agent.py            (starts the local paid server itself)
       python3 demo/agent.py --server http://127.0.0.1:8402   (use a running server)
"""
import argparse
import json
import os
import re
import subprocess
import sys
import threading
import urllib.error
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from paid_server import make_server  # noqa: E402

STROOPS = 10_000_000
ERRORS = {
    1: "Paused",
    2: "AgentRevoked",
    3: "RecipientNotAllowed",
    4: "InvalidAmount",
    5: "OverPerTxLimit",
    6: "OverDailyLimit",
    7: "InvalidLimit",
    8: "InsufficientBalance",
}
SECRET_RE = re.compile(r"\bS[A-Z2-7]{55}\b")


def xlm(stroops):
    return f"{int(stroops) / STROOPS:g} XLM"


def cli(args):
    env = dict(os.environ)
    env["PATH"] = os.path.expanduser("~/.local/bin") + os.pathsep + env.get("PATH", "")
    out = subprocess.run(["stellar"] + args, capture_output=True, text=True, env=env, timeout=120)
    return out.returncode, SECRET_RE.sub("[redacted]", out.stdout), SECRET_RE.sub("[redacted]", out.stderr)


def view(contract, source, fn):
    rc, so, se = cli(["contract", "invoke", "--id", contract, "--source-account", source,
                      "--network", "testnet", "--send=no", "--", fn])
    if rc != 0:
        raise RuntimeError(f"view {fn} failed: {se.strip()[:200]}")
    return json.loads(so.strip())


def http_get(url, tx_hash=None):
    req = urllib.request.Request(url)
    if tx_hash:
        req.add_header("X-PAYMENT", tx_hash)
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, json.load(r)
    except urllib.error.HTTPError as e:
        return e.code, json.load(e)


def pay(contract, agent_identity, to, amount):
    rc, so, se = cli(["contract", "invoke", "--id", contract, "--source-account", agent_identity,
                      "--network", "testnet", "--", "pay", "--to", to, "--amount", str(amount)])
    if rc == 0:
        m = re.search(r"explorer/testnet/tx/([0-9a-f]{64})", se + so)
        return True, (m.group(1) if m else None), None
    m = re.search(r"Error\(Contract, #(\d+)\)", se + so)
    if m:
        code = int(m.group(1))
        return False, None, f"contract error #{code} {ERRORS.get(code, '')}".strip()
    last = [l for l in (se + so).splitlines() if l.strip()]
    return False, None, (last[-1][:160] if last else "unknown error")


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    ap = argparse.ArgumentParser(description="Demo agent for the agent wallet with limits")
    ap.add_argument("--config", default=os.path.join(here, "demo-config.json"))
    ap.add_argument("--server", default=None, help="URL of a running paid server; default: start one locally")
    ap.add_argument("--port", type=int, default=8402)
    a = ap.parse_args()
    with open(a.config) as f:
        cfg = json.load(f)

    contract = cfg["wallet"]
    agent_id = cfg["agent_identity"]
    srv = None
    if a.server:
        base = a.server.rstrip("/")
    else:
        srv = make_server(a.port, cfg)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        base = f"http://127.0.0.1:{a.port}"

    print("Agent wallet with limits: demo agent on Stellar testnet")
    print(f"  wallet contract : {contract}")
    print(f"  agent identity  : {agent_id} ({view(contract, agent_id, 'agent')})")
    print(f"  limits          : per tx {xlm(view(contract, agent_id, 'per_tx_limit'))}, "
          f"per UTC day {xlm(view(contract, agent_id, 'daily_limit'))}")
    print(f"  wallet balance  : {xlm(view(contract, agent_id, 'balance'))}")
    print(f"  spent today     : {xlm(view(contract, agent_id, 'spent_today'))}, "
          f"remaining today {xlm(view(contract, agent_id, 'remaining_today'))}")
    if view(contract, agent_id, "is_revoked") or view(contract, agent_id, "is_paused"):
        print("  wallet is paused or the agent is revoked; stopping")
        return 1
    print()

    results = []
    for i, step in enumerate(cfg["steps"], 1):
        path = step["path"]
        status, body = http_get(base + path)
        if status != 402:
            print(f"[{i}] GET {path}: expected 402, got {status}")
            results.append((path, "unexpected", None))
            continue
        acc = body["accepts"][0]
        price, pay_to = int(acc["maxAmountRequired"]), acc["payTo"]
        print(f"[{i}] GET {path} -> 402 Payment Required: {xlm(price)} to {pay_to[:6]}...{pay_to[-4:]}"
              f"  ({step['label']})")
        ok, tx, err = pay(contract, agent_id, pay_to, price)
        if not ok:
            print(f"    contract refused pay(): {err}")
            print(f"    agent does not pay; resource not delivered")
            results.append((path, "refused", err))
            print()
            continue
        print(f"    contract accepted pay(): tx {tx}")
        status2, body2 = http_get(base + path, tx)
        if status2 == 200:
            print(f"    retry with X-PAYMENT -> 200 OK: {json.dumps(body2['data'])}")
            results.append((path, "paid", tx))
        else:
            print(f"    retry -> {status2}: {body2.get('error')}")
            results.append((path, "paid-not-served", tx))
        print(f"    spent today {xlm(view(contract, agent_id, 'spent_today'))}, "
              f"remaining today {xlm(view(contract, agent_id, 'remaining_today'))}")
        print()

    print("Summary")
    for path, outcome, info in results:
        print(f"  {path:<14} {outcome:<16} {info or ''}")
    print(f"  wallet balance {xlm(view(contract, agent_id, 'balance'))}, "
          f"agent revoked: {str(view(contract, agent_id, 'is_revoked')).lower()}, "
          f"paused: {str(view(contract, agent_id, 'is_paused')).lower()}")
    if srv:
        srv.shutdown()
    return 0


if __name__ == "__main__":
    sys.exit(main())
