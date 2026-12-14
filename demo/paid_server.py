#!/usr/bin/env python3
"""Tiny local x402-style paid API for the demo (Python standard library only).

A request without payment gets HTTP 402 with a JSON body naming the price (in
stroops of testnet XLM), the recipient and the network. The client pays through
the agent-wallet contract on Stellar testnet and retries with the header
`X-PAYMENT: <transaction hash>`. The server then checks on Stellar testnet that
the transaction succeeded and contains a token transfer FROM the wallet contract
TO the recipient for at least the price, and that the hash was not used before.

This is a demo stand-in for an x402 facilitator: it only listens on 127.0.0.1
and it is not the x402 protocol implementation.
"""
import argparse
import json
import time
import subprocess
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

RPC_URL = "https://soroban-testnet.stellar.org"
STROOPS = 10_000_000


def rpc_get_transaction(tx_hash):
    body = json.dumps(
        {"jsonrpc": "2.0", "id": 1, "method": "getTransaction", "params": {"hash": tx_hash}}
    ).encode()
    req = urllib.request.Request(
        RPC_URL,
        data=body,
        # The public RPC endpoint refuses the default Python-urllib user agent.
        headers={"Content-Type": "application/json", "User-Agent": "agent-wallet-demo/0.1"},
    )
    with urllib.request.urlopen(req, timeout=20) as r:
        return json.load(r).get("result", {})


def decode_event(xdr):
    out = subprocess.run(
        ["stellar", "xdr", "decode", "--type", "ContractEvent", "--output", "json", xdr],
        capture_output=True, text=True, timeout=20,
    )
    if out.returncode != 0:
        return None
    return json.loads(out.stdout)


def find_transfer(tx, token, wallet, recipient):
    """Return the transferred amount if tx moved `token` from `wallet` to `recipient`."""
    groups = tx.get("events", {}).get("contractEventsXdr", []) or []
    for group in groups:
        for xdr in group:
            ev = decode_event(xdr)
            if not ev or ev.get("contract_id") != token:
                continue
            topics = ev.get("body", {}).get("v0", {}).get("topics", [])
            if len(topics) < 3 or topics[0].get("symbol") != "transfer":
                continue
            if topics[1].get("address") == wallet and topics[2].get("address") == recipient:
                return int(ev["body"]["v0"]["data"]["i128"])
    return None


class PaidHandler(BaseHTTPRequestHandler):
    server_version = "PaidDemo/0.1"

    def log_message(self, fmt, *args):  # quiet; the demo prints its own lines
        pass

    def _json(self, status, obj, headers=None):
        data = json.dumps(obj).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        for k, v in (headers or {}).items():
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        cfg = self.server.cfg
        route = cfg["routes"].get(self.path)
        if route is None:
            return self._json(404, {"error": "not found"})
        price = route["price"]
        pay_to = route["pay_to"]
        requirement = {
            "x402Version": 1,
            "accepts": [{
                "scheme": "exact",
                "network": "stellar:testnet",
                "asset": cfg["token"],
                "maxAmountRequired": str(price),
                "payTo": pay_to,
                "resource": self.path,
                "description": route["description"],
            }],
        }
        tx_hash = (self.headers.get("X-PAYMENT") or "").strip().lower()
        if not tx_hash:
            requirement["error"] = "payment required"
            return self._json(402, requirement)
        if not (len(tx_hash) == 64 and all(c in "0123456789abcdef" for c in tx_hash)):
            requirement["error"] = "invalid payment hash"
            return self._json(402, requirement)
        if tx_hash in self.server.used:
            requirement["error"] = "payment already used"
            return self._json(402, requirement)
        tx = None
        last_err = None
        for attempt in range(6):  # a just-submitted tx can take a few seconds to show up
            try:
                tx = rpc_get_transaction(tx_hash)
                last_err = None
            except Exception as e:  # network problem: do not serve for free
                last_err = type(e).__name__
                break
            if tx.get("status") != "NOT_FOUND":
                break
            time.sleep(2)
        if last_err:
            requirement["error"] = f"could not check payment: {last_err}"
            return self._json(402, requirement)
        if tx.get("status") != "SUCCESS":
            requirement["error"] = "payment transaction not found or not successful"
            return self._json(402, requirement)
        paid = find_transfer(tx, cfg["token"], cfg["wallet"], pay_to)
        if paid is None or paid < price:
            requirement["error"] = "no matching payment from the wallet to this recipient"
            return self._json(402, requirement)
        self.server.used.add(tx_hash)
        return self._json(200, {
            "resource": self.path,
            "data": route["data"],
            "paid_stroops": paid,
            "payment_tx": tx_hash,
        }, {"X-PAYMENT-RESPONSE": tx_hash})


def make_server(port, cfg):
    srv = ThreadingHTTPServer(("127.0.0.1", port), PaidHandler)
    srv.cfg = cfg
    srv.used = set()
    return srv


def main():
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--port", type=int, default=8402)
    p.add_argument("--config", required=True, help="JSON file with token, wallet and routes")
    a = p.parse_args()
    with open(a.config) as f:
        cfg = json.load(f)
    srv = make_server(a.port, cfg)
    print(f"paid demo server on http://127.0.0.1:{a.port}", flush=True)
    srv.serve_forever()


if __name__ == "__main__":
    main()
