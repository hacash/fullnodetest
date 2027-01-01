"""Loopback-only HTTP regression tests. Pass an optional longer mainnet hex fixture."""
import contextlib
import http.client
import json
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from urllib.parse import urlencode

HERE = Path(__file__).resolve().parent
EXAMPLES = json.loads((HERE.parent / "fixtures" / "api-examples.json").read_text())["examples"]
WITHOUT_MINING = sys.argv[2:] == ["--without-mining"]
BLOCK_FILE = Path(sys.argv[2]) if len(sys.argv) > 2 and not WITHOUT_MINING else HERE.parent / "fixtures" / "blocks-1-10.hex"
BLOCKS = [bytes.fromhex(b) for b in BLOCK_FILE.read_text().splitlines()]
BINARY = Path(sys.argv[1]).resolve()
ADDRESS = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9"


@contextlib.contextmanager
def node(enabled, stats=True):
    options = "[chain]\nrecent_blocks=true\naverage_fee_purity=true\ndiamond_form=true" if stats else ""
    with tempfile.TemporaryDirectory() as tmp:
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            port = s.getsockname()[1]
        config = Path(tmp) / "test.ini"
        config.write_text(f"""
[p2p]
offline=true
{options}
[display]
quiet=true
[server]
enable=true
listen_ip=127.0.0.1
listen_port={port}
debug_routes={str(enabled).lower()}
[receipt.collect]
gas={str(enabled).lower()}
fee={str(enabled).lower()}
gas_fee={str(enabled).lower()}
reward={str(enabled).lower()}
burn={str(enabled).lower()}
ast={str(enabled).lower()}
transfer={str(enabled).lower()}
tex={str(enabled).lower()}
[receipt.collect.hvm]
log={str(enabled).lower()}
maincall_return={str(enabled).lower()}
[miner]
enable={str(enabled).lower()}
reward={ADDRESS}
""" + ("[vm]\nlog_delete_auth_hash=test-only\n" if enabled else ""))
        process = subprocess.Popen([BINARY, "--memory", "--config", config], cwd=tmp, stdout=subprocess.DEVNULL)
        def request(target, body=None, status=200, raw=False):
            with contextlib.closing(http.client.HTTPConnection("127.0.0.1", port, timeout=10)) as conn:
                if isinstance(body, dict):
                    body = json.dumps(body).encode()
                conn.request("POST" if body is not None else "GET", target, body)
                resp = conn.getresponse()
                data = resp.read()
                assert resp.status == status, (target, resp.status, data[:200])
                assert resp.getheader("Cache-Control") == "no-store", target
                if raw:
                    return data, resp
                assert resp.getheader("Content-Type").startswith("application/json")
                return json.loads(data)
        try:
            for _ in range(150):
                assert process.poll() is None, "node failed to start"
                try:
                    if request("/status")["ret"] == 0:
                        break
                except ConnectionRefusedError:
                    time.sleep(0.05)
            else:
                raise AssertionError("node startup timed out")
            yield request
        finally:
            if process.poll() is None:
                process.terminate()
            process.wait(timeout=5)


def compatible(previous, current, path):
    if isinstance(previous, dict):
        assert isinstance(current, dict) and previous.keys() <= current.keys(), (path, previous.keys(), current)
        for k, v in previous.items():
            compatible(v, current[k], path + "." + k)
    elif isinstance(previous, list):
        assert isinstance(current, list) and len(previous) == len(current), (path, previous, current)
        for a, b in zip(previous, current):
            compatible(a, b, path + "[]")
    else:
        assert type(previous) is type(current), (path, previous, current)
        if path.endswith((".ret", ".pending", ".status", ".available", ".unstable", ".exists",
                          ".stable", ".confirmations", ".next_cursor", ".fee", ".id",
                          ".hash", ".tx_id", ".block_hash", ".prev_hash", ".hashes", ".fee_purity_floor",
                          ".fee_full_u232", ".fee_discount_u232", ".hacash", ".satoshi",
                          ".diamond_count", ".billing_size", ".gas_used", ".gas_charged")):
            assert previous == current, (path, previous, current)


def replay_examples(get, height, enabled):
    for e in EXAMPLES:
        t = e["target"]
        if e["method"] != "GET" or e["head_height"] != height or e["receipt_enabled"] != enabled:
            continue
        if "height=1&cursor=" in t or t.startswith("/diamondminer/"):
            continue
        if "response" not in e:
            body, r = get(t, raw=True)
            if t != "/":
                assert len(body) == e["response_bytes"], t
            assert r.getheader("Content-Type") == e["content_type"], t
        else:
            current = get(t)
            compatible(e["response"], current, t)
            if current["ret"] == 0:
                compatible(current, get("/v2" + t), "/v2" + t)


def check_schemas(doc):
    """Compare field types and discriminators with the original success payloads."""
    paths = doc["paths"]
    assert "unit" in [p["name"] for p in paths["/miner/pending"]["get"]["parameters"]]
    for path in ["/transaction/simulate", "/contract/simulate"]:
        content = paths[path]["post"]["requestBody"]["content"]
        assert content["application/json"]["schema"]["required"] == ["hex"]
        assert {"text/plain", "application/octet-stream"} <= content.keys()
    for path in ["/create/transaction", "/create/transfer", "/transaction/sign", "/fee/raise"]:
        assert {"application/json", "text/plain"} <= paths[path]["post"]["requestBody"]["content"].keys()
    error = doc["components"]["responses"]["Error"]["content"]["application/json"]["schema"]
    assert {"check_by", "retry_at", "retry", "id", "hash", "pool_accepted"} <= error["properties"].keys()
    assert {"tx_id", "heights", "height", "tx_index", "tx_indexes", "block_hash"} <= error["properties"].keys()
    for path, key in [("/events", "selectors"), ("/receipt", "selectors"), ("/supply", "exact_fees")]:
        schema = paths[path]["get"]["responses"]["200"]["content"]["application/json"]["schema"]
        assert key in schema["properties"]
    kinds = {bool: "boolean", dict: "object", list: "array", str: "string",
             int: "integer", type(None): "null", float: "number"}
    for example in EXAMPLES:
        value = example.get("response", {})
        if value.get("ret") != 0:
            continue
        path = example["target"].split("?")[0]
        operation = doc["paths"][path][example["method"].lower()]
        schema = operation["responses"]["200"]["content"]["application/json"]["schema"]
        for key, item in value.items():
            if key == "ret":
                continue
            allowed = schema["properties"][key]["type"]
            assert kinds[type(item)] in (allowed if isinstance(allowed, list) else [allowed]), (path, key)
        if "oneOf" in schema:
            matches = [b for b in schema["oneOf"] if set(b["required"]) <= value.keys()
                       and not ("not" in b and set(b["not"]["required"]) <= value.keys())]
            assert len(matches) == 1, (path, value.keys())


def walk(get, route, params):
    rows = []
    seen = set()
    for _ in range(2000):
        page = get(route + "?" + urlencode(params))
        assert page["ret"] == 0, page
        rows.extend(page["list"])
        cursor = page["next_cursor"]
        if cursor is None:
            assert page["scan"]["resume"] is None
            return rows
        assert cursor not in seen
        seen.add(cursor)
        params = {**params, "cursor": cursor, "resume": page["scan"]["resume"]}
    raise AssertionError("cursor loop")


def check_transaction_types(get):
    tx = {"main_address": ADDRESS, "to": ADDRESS, "fee": "1:244", "hacash": "1:248", "timestamp": 1000}
    for prefix, invalid_status in (("", 200), ("/v2", 400)):
        for ty in (2, 3):
            assert get(f"{prefix}/fee?tx_type={ty}")["ret"] == 0
        # A large integer must never wrap around to a supported u8 envelope.
        for ty in (0, 1, 4, 255, 258, 259):
            error = get(prefix + "/create/transfer", dict(tx, type=ty), invalid_status)
            assert error["code"] == "create_transaction_invalid_type", error
            assert error["field"] == "type" and error["err"] == "expected type 2 or 3", error
            fee = get(f"{prefix}/fee?tx_type={ty}", status=invalid_status)
            assert fee["ret"] == 1, fee
            if ty < 256:
                assert fee["err"] == "expected tx_type 2 or 3", fee


def post_contracts(get):
    check_transaction_types(get)
    unsigned = next(e["response"] for e in EXAMPLES if e["target"] == "/transaction/parse" and e["response"]["ret"] == 0)
    body = bytes.fromhex(unsigned["body"])
    for route in ["/transaction/parse", "/transaction/preflight", "/transaction/simulate", "/contract/simulate"]:
        example = next(e["response"] for e in EXAMPLES if e["target"] == route)
        raw = get(route, body)
        compatible(example, raw, route)
        if route.endswith("/simulate"):
            assert get(route, {"hex": body.hex()}) == raw
            assert get(route + "?encoding=json", {"hex": "0x" + body.hex()}) == raw
    for route in ["/create/account?quantity=0", "/transaction/sign", "/fee/raise",
                  "/submit/transaction", "/contract/logs/delete", "/submit/miner/success", "/submit/diamondminer/success"]:
        response = get(route, {} if route in ("/transaction/sign", "/fee/raise") else b"")
        assert response["ret"] == 1 and response["err"], (route, response)
    transfer = next(e["response"] for e in EXAMPLES if e["target"].startswith("/create/transfer?"))
    built = get("/create/transfer?unit=mei&include=actions,description,signatures", {
        "type": 2, "main_address": transfer["main_address"], "fee": "1:244", "timestamp": transfer["timestamp"],
        "to": ADDRESS, "hacash": "1:248"})
    compatible(transfer, built, "/create/transfer")
    assert built["id"] == transfer["id"]
    assert built["hash"] == transfer["hash"]
    raised = get("/create/transfer?unit=mei", {
        "type": 2, "main_address": transfer["main_address"], "fee": "2:244",
        "timestamp": transfer["timestamp"], "to": ADDRESS, "hacash": "1:248"})
    assert raised["id"] == built["id"] and raised["hash"] != built["hash"]
    for route in ("transaction", "receipt", "transfer", "events"):
        assert get(f"/{route}?hash={built['id']}")["code"] == "invalid_selector"
    # The historical SDK fixture uses the old mint wrapper. Keep the original
    # fixture unchanged while checking the current action codec on the wire.
    fixture = HERE.parents[2]/"sdk/tests/fixtures/action-descriptions.json"
    if fixture.is_file():
        kinds = set()
        for case in json.loads(fixture.read_text())["cases"]:
            kind = case["kind"]
            if not case["sdk_profile"] or kind in kinds:
                continue
            action = json.loads(case["json"])
            if kind == 4 and "d" in action:
                action["mint"] = action.pop("d")
            tx = {"type": 3, "main_address": "1271438866CSDpJUqrnchoJAiGGBFSQhjd", "fee": "1:244",
                "timestamp": 1700000000, "actions": [action]}
            result = get("/v2/create/transaction?include=actions", tx)
            assert result["actions"] == [action], (kind, result)
            kinds.add(kind)
        assert len(kinds) == 36


def client_projections(get):
    """Exercise the exact projections consumed by wallets, the indexer and fitshc."""
    latest = get("/latest")
    for prefix in ["", "/v2"]:
        live = get(prefix + "/balance?include=context,assets,asset_meta,diamonds&unit=mei&address=" + ADDRESS)
        assert (live["height"], live["hash"]) == (latest["height"], latest["block_hash"])
        row, = live["list"]
        assert row["address"] == ADDRESS and isinstance(row["diamond_count"], int)
        assert all(isinstance(row[k], str) for k in ("hacash", "satoshi", "diamonds"))
        assert isinstance(row["assets"], list)
        stable = get(prefix + "/balance?confirm=true&unit=fin&address=" + ADDRESS)
        assert stable["stable"] is True and stable["height"] == latest["stable_height"]
        assert stable["hash"] == get(prefix + "/block?height=" + str(stable["height"]))["hash"]
        tx = get(prefix + "/transaction?height=1&tx_index=0&include=body,actions,description")
        assert tx["pending"] is False and tx["confirmations"] == latest["height"] - 1
        assert tx["block"]["hash"] == get(prefix + "/block?height=1")["hash"]
        assert tx["body"] and tx["id"] and tx["hash"] and isinstance(tx["actions"], list)
        original = get(prefix + "/block?height=1")
        assert "header" not in original and "tx_proof" not in original
        proof = get(prefix + "/block?height=1&proof_index=0&include=header,tx_ids")
        assert bytes.fromhex(proof["header"]) == BLOCKS[0][:89]
        assert proof["tx_proof"] == {"hash": tx["hash"], "count": 1, "index": 0, "siblings": []}
        assert proof["merkle_root"] == tx["hash"] and proof["tx_ids"] == []
        assert get(prefix + "/block?height=1&proof_index=1",
                   status=400 if prefix else 200)["code"] == "invalid_parameter"
        for operation in ("deploy", "update"):
            quote = get(prefix + "/contract/storage_fee?charge_bytes=100&operation=" + operation)
            assert quote["fee_purity_unit"] == 232 and quote["raw_charge_bytes"] == 100
            assert quote["charge_bytes"] == max(0, 100 - quote[operation + "_free_bytes"])
            assert quote["fee_purity_floor"].isdigit() and quote["fee_full_u232"].isdigit()


def context_budget(get):
    for route in ["/block/list", "/transaction", "/transfer", "/receipt", "/events",
                  "/diamond/inscription", "/contract/logs"]:
        query = ("height=1&index=0&include=list,context" if route == "/contract/logs"
                 else "cursor=1&end_height=1&include=context")
        url = "/v2" + route + "?" + query
        body, _ = get(url, raw=True)
        assert json.loads(body)["scan"]["resume"] is None, route
        exact = url + "&size=" + str(len(body))
        assert get(exact, raw=True)[0] == body, route
        assert get(url + "&size=" + str(len(body) - 1), status=400)["ret"] == 1, route

    # A non-terminal page must also reserve the exact marker bytes.
    url = "/block/list?cursor=1&limit=1&include=context"
    body, _ = get(url, raw=True)
    assert json.loads(body)["scan"]["resume"]
    assert get(url + "&size=" + str(len(body)), raw=True)[0] == body
    assert get(url + "&size=" + str(len(body) - 1))["ret"] == 1


def test():
    expected = {(e["method"], e["target"].split("?")[0]) for e in EXAMPLES}
    assert len(expected) == 50
    assert len(BLOCKS) >= 10, "expected at least the first ten blocks"
    with node(False, stats=False) as get:
        balance = get("/balance?address=" + ADDRESS)
        assert isinstance(balance["list"][0]["diamond_count"], int)
        names = get("/balance?include=diamonds&address=" + ADDRESS)
        assert names["ret"] == 1 and "diamond_form" in str(names), names
    with node(False) as get:
        caps = get("/capabilities")
        assert not caps["block_miner"] and not caps["receipt"]
        assert len(caps["routes"]) == 47
        for t in ["/p2sh/scriptmh", "/contract/storage", "/contract/logs/delete"]:
            assert get("/v2" + t, status=404)["code"] == "route_not_found"
        replay_examples(get, 0, False)
    with node(True) as get:
        routes = get("/capabilities")["routes"]
        assert {(e["method"], e["path"]) for e in routes} == expected
        doc = get("/openapi.json")
        check_schemas(doc)
        assert {(m.upper(), p) for p, methods in doc["paths"].items() if "{" not in p for m in methods} == expected
        assert "/transactions/{id}" in doc["paths"] and "/blocks/{height}/receipts" in doc["paths"]
        assert get("/v2/transactions/" + "ff" * 32, status=404)["code"] == "transaction_not_found"
        assert get("/v2/blocks/0/receipts") == get("/receipt?height=0")
        assert get("/v2/blocks/0/receipts?tx_index=0", status=400)["code"] == "invalid_selector"
        for route in ["/balance?address=" + ADDRESS + "&", "/diamond/bidding?", "/contract?address=XFfLWaUpJR5KqrYg4Fh2BiyEMRdHA48ki&"]:
            assert get("/v2" + route + "size=1", status=413)["code"] == "response_too_large"
        assert len(doc["paths"]["/receipt"]["get"]["responses"]["200"]["content"]["application/json"]["schema"]["oneOf"]) == 4
        for prefix in ["", "/v2"]:
            assert get(prefix + "/unknown", status=404 if prefix else 200)["ret"] == 1
            assert get(prefix + "/latest", b"", 405 if prefix else 200)["code"] == "method_not_allowed"
            assert get(prefix + "/transaction?id=" + "ff" * 32, status=404 if prefix else 200)["code"] == "transaction_not_found"
            assert get(prefix + "/latest")["height"] == 0
            assert get(prefix + "/transaction/parse", b"x" * 2097353, 413 if prefix else 200)["code"] == "body_too_large"
        replay_examples(get, 0, True)
        post_contracts(get)
        for path in ["/diamondminer/init", "/diamondminer/notice"]:
            assert get(path)["ret"] == 1
        quote = get("/contract/storage_fee?operation=deploy&charge_bytes=100")
        assert quote["fee_purity_floor"] == "50000000000" and quote["charge_bytes"] == 100
        assert get("/fee?consumption=100")["head_hash"] == get("/latest")["block_hash"]
        for e in EXAMPLES:
            if e["target"] == "/create/transaction?include=actions":
                v = e["response"]
                built = get(e["target"], {k: v[k] for k in ("type", "fee", "actions", "main_address", "timestamp")})
                assert built["actions"] == v["actions"]
                parsed = get("/transaction/parse", bytes.fromhex(built["body"]))
                assert (parsed["id"], parsed["hash"]) == (built["id"], built["hash"])
        for height, block in enumerate(BLOCKS, 1):
            result = get("/submit/block", block)
            assert result.get("status") == "connected", (height, result)
            if height == 1:
                tid = get("/receipt?height=1&tx_index=0")["tx_id"]
                for route in ("transaction", "receipt", "events", "transfer"):
                    target = f"/{route}?id={tid}&include=context&confirm=true"
                    result = get(target)
                    assert result.get("unstable") and result["context"]["coverage"] == "unstable"
                    error = get(target + "&cursor=1:0&resume=x")
                    assert error["code"] == ("cursor_invalidated" if route == "events" else "invalid_selector")
            if height in [1, 5]:
                for route in ["/receipt", "/transaction", "/transfer"]:
                    assert get(route + "?height=1&cursor=1:0&confirm=1")["code"] == "invalid_selector"
            if height in [5, 24, 520]:
                replay_examples(get, height, True)
            if height == 5:
                first = get("/events?include=context&limit=1")
                assert first["next_cursor"]
                assert get("/hashrate?days=3&scale=1000&precision=scaled")["recent"] == [0, 0, 1000]
        ctx = get("/v2/blocks/1/receipts?include=context")["context"]
        assert ctx["coverage"] == "collected" and ctx["head"]["height"] == len(BLOCKS)
        assert get("/submit/block", BLOCKS[-1])["status"] == "already_known"
        client_projections(get)
        context_budget(get)
        # Early unstable responses cannot silently accept an unvalidated marker.
        for path in ["/events", "/diamond/inscription", "/contract/logs"]:
            params = {"height": len(BLOCKS), "include": "context", "confirm": "true"}
            if path == "/contract/logs":
                params.update(include="list,context", index=0)
            else:
                params["cursor"] = len(BLOCKS)
            target = path + "?" + urlencode(params)
            assert get(target)["context"]["coverage"] == "unstable", path
            target += "&resume=" + first["scan"]["resume"]
            assert get(target)["code"] == "cursor_invalidated"
            assert get("/v2" + target, status=409)["code"] == "cursor_invalidated"
        single = get("/v2/contract/logs?height=1&include=context")
        assert single["end"] and single["context"]["coverage"] == "collected"
        assert single["context"]["stable"]["height"] >= 1 and "head" not in single["context"]
        for route in ["/transaction?height=1&tx_index=0", "/receipt?height=1",
                      "/transfer?height=1&tx_index=0", "/contract/logs?height=1"]:
            target = route + "&resume=" + first["scan"]["resume"]
            assert get(target)["code"] == "cursor_invalidated"
            assert get("/v2" + target, status=409)["code"] == "cursor_invalidated"
        resume = {"include": "context", "cursor": first["next_cursor"], "resume": first["scan"]["resume"]}
        assert get("/events?" + urlencode(resume))["target_height"] == 5
        for bad in [{"type": "burn"}, {"cursor": "2:99"}, {"resume": "5.invalid"}]:
            assert get("/v2/events?" + urlencode({**resume, **bad}), status=409)["code"] == "cursor_invalidated"
        for route in ["/events", "/receipt", "/transaction", "/transfer", "/block/list", "/diamond/inscription"]:
            opts = {"include": "context", "cursor": "1", "end_height": 6, "confirm": "true"}
            one = walk(get, route, opts)
            assert one == walk(get, route, {**opts, "limit": 1}), route
            if one:
                assert one == walk(get, route, {**opts, "size": 2400}), route
        assert get("/contract/logs?height=1&include=list,context")["list"] == []
        descending = {"include": "context", "order": "desc", "confirm": "true", "end_height": 6}
        reverse = walk(get, "/block/list", {**descending, "limit": 1})
        assert reverse == list(reversed(walk(get, "/block/list", {**descending, "order": "asc"})))
        assert [row["height"] for row in reverse] == list(range(6, 0, -1))
        record, _ = get("/receipt?height=1", raw=True)
        assert get("/receipt?height=1&size=" + str(len(record)))["ret"] == 0
        assert get("/receipt?height=1&size=" + str(len(record) - 1))["ret"] == 1
        assert get("/supply?include=groups")["groups"]["burn"]["burned_fee"] == get("/supply")["burned_fee"]
        legacy = get("/supply?unit=mei&include=groups")
        response = get("/supply?unit=mei&include=groups,exact_fees")
        exact = response.pop("exact_fees")
        assert response == legacy and exact["unit"] == "mei"
        if len(BLOCKS) <= 10:
            for key in ("tx_fee_pay_total", "tx_fee_got_total", "burned_legacy_tx_extra9_fee", "burned_ast_vm_gas"):
                assert exact[key] == legacy[key]
        if len(BLOCKS) >= 520:
            for t in ["/events?type=channel_open&", "/diamond/inscription?"]:
                page = get(t + "include=context")
                assert page["list"] == [] and page["next_cursor"] == "513:0"
                assert get(t + "include=context&cursor=513:0&resume=" + page["scan"]["resume"])["next_cursor"] is None
        samples = []
        for _ in range(31):
            start = time.perf_counter()
            value = get("/block/pools")
            samples.append((time.perf_counter() - start) * 1000)
            if len(samples) == 1:
                reference = value
            assert value == reference
        if len(BLOCKS) == 520:
            assert reference == next(e["response"] for e in EXAMPLES if e["target"] == "/block/pools")
        print(f"HTTP contracts passed, {len(BLOCKS)} blocks. "
              f"Pools sample {samples[0]:.2f} ms, warm p95 {sorted(samples[1:])[28]:.2f} ms")


def test_without_mining():
    with node(False, stats=False) as get:
        balance = get("/balance?address=" + ADDRESS)
        assert isinstance(balance["list"][0]["diamond_count"], int)
        names = get("/balance?include=diamonds&address=" + ADDRESS)
        assert names["ret"] == 1 and "diamond_form" in str(names), names
    with node(False) as get:
        caps = get("/capabilities")
        paths = {entry["path"] for entry in caps["routes"]}
        assert not caps["block_miner"] and not caps["diamond_miner"]
        assert {"/status", "/contract/storage_fee"} <= paths
        assert not any("miner" in path for path in paths)
        assert not any("miner" in path for path in get("/openapi.json")["paths"])
        for path in ("/miner/pending", "/diamondminer/init"):
            assert get(path)["code"] == "route_not_found"
            assert get("/v2" + path, status=404)["code"] == "route_not_found"
        print("HTTP contracts passed without mining")


if __name__ == "__main__":
    if WITHOUT_MINING:
        test_without_mining()
    else:
        test()
