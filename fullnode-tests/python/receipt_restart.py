"""Exercise event selection and restart on a loopback redb node. Pass FULLNODE."""
import contextlib
import http.client
import json
from pathlib import Path
import signal
import socket
import subprocess
import sys
import tempfile
import time
from urllib.parse import urlencode

BLOCKS = [bytes.fromhex(b) for b in (Path(__file__).resolve().parent.parent / "fixtures" / "blocks-1-10.hex").read_text().splitlines()]


@contextlib.contextmanager
def running(binary, directory, extra="gas=true\nfee=true\ngas_fee=true\nreward=true\nburn=true", keep_blocks=0, startup_seconds=12.5):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    config = directory / "node.ini"
    config.write_text(f"""
[p2p]
offline=true
[display]
quiet=true
[chain]
unstable_block=1
[server]
enable=true
listen_ip=127.0.0.1
listen_port={port}
[receipt]
keep_blocks={keep_blocks}
[receipt.collect]
{extra}
""")
    def request(target, body=None, status=200):
        with contextlib.closing(http.client.HTTPConnection("127.0.0.1", port, timeout=10)) as conn:
            conn.request("GET" if body is None else "POST", target, body)
            response = conn.getresponse()
            data = response.read()
            assert response.status == status, (target, response.status, data[:300])
            return json.loads(data)

    process = subprocess.Popen([binary, "--config", config, "--data-dir", directory / "data"],
                               cwd=directory, stdout=subprocess.DEVNULL)
    try:
        for _ in range(int(20 * startup_seconds)):
            assert process.poll() is None, "node exited during startup"
            try:
                if request("/status")["ret"] == 0:
                    break
            except ConnectionRefusedError:
                time.sleep(0.05)
        else:
            raise AssertionError("node did not start")
        yield request
    finally:
        if process.poll() is None:
            process.send_signal(signal.SIGINT)
        try:
            process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
            raise


def advance(request, end):
    tip = request("/latest")["height"]
    for index in range(tip, end):
        result = request("/submit/block", BLOCKS[index])
        assert result.get("status") == "connected", (index + 1, result)
    assert request("/latest")["stable_height"] >= end - 1


def receipts(request, end):
    result = []
    for height in range(1, end + 1):
        response = request(f"/receipt?height={height}")
        assert response["ret"] == 0, response
        assert request(f"/v2/blocks/{height}/receipts") == response
        result.append(response)
    return result


def resume(page):
    return "/events?" + urlencode(dict(include="context", cursor=page["next_cursor"],
                                       resume=page["scan"]["resume"]))


def scan(request, query):
    # Scans split at collection changes even if a page has spare capacity.
    seen = set()
    suffix = ""
    result = []
    while True:
        page = request("/events?include=context&" + query + suffix)
        assert page["ret"] == 0 and page["target_height"] == 10, page
        result.extend(page["list"])
        cursor = page["next_cursor"]
        if cursor is None:
            return result
        assert cursor not in seen
        seen.add(cursor)
        suffix = "&" + urlencode(dict(cursor=cursor, resume=page["scan"]["resume"]))


def check_genesis(get):
    row = get("/v2/transaction?height=0&tx_index=0&include=receipt")
    assert row["stable"] and not row["pending"] and not row["receipt"]["available"]
    for confirm in (0, 1):
        for route in ("transaction", "transfer", "receipt", "events"):
            prefix = f"/v2/{route}?confirm={confirm}&include=context&"
            expected = get(prefix + "height=0&tx_index=0")
            actual = get(prefix + "id=" + row["id"])
            # ID lookup also consults the head. Scan metadata binds each
            # selector to its own filters, even when both select genesis.
            for value in (expected, actual):
                value.pop("scan", None)
                value.pop("context", None)
            assert actual == expected, (route, actual, expected)
    assert get("/v2/transactions/" + row["id"] + "?include=receipt") == row
    assert get("/v2/receipt?id=" + "ff" * 32, status=404)["code"] == "transaction_not_found"


def check_offline_rewind(binary):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        config = root / "node.ini"
        args = [binary, "--config", config, "--data-dir", root / "data"]
        with running(binary, root) as get:
            advance(get, 10)
            busy = subprocess.run([*args, "--check-config"], capture_output=True, text=True)
            assert busy.returncode == 0 and "not verified" in busy.stderr, busy
        original = config.read_text()
        config.write_text(original.replace("[chain]", "[chain]\ndiamond_form=true"))
        mismatch = subprocess.run([*args, "--check-config"], capture_output=True, text=True)
        assert mismatch.returncode and "diamond_form" in mismatch.stderr, mismatch
        limited = original.replace("[chain]", "[chain]\nheight_max=5")
        config.write_text(limited)
        refused = subprocess.run(args, capture_output=True, text=True, timeout=10)
        assert refused.returncode and "height_max" in refused.stderr, refused
        with running(binary, root) as get:
            assert get("/latest")["height"] == 10
        config.write_text(limited)
        subprocess.run([*args, "--rewind-to", "5"], timeout=20, check=True)
        with running(binary, root) as get:
            assert get("/latest")["height"] == 5
            advance(get, 10)


def run(binary):
    check_offline_rewind(binary)
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)
        with running(binary, path) as get:
            check_genesis(get)
            # A prelude can be unique now and repeat after the next commit.
            advance(get, 1)
            reward_id = get("/receipt?height=1&tx_index=0")["tx_id"]
            for route in ("transaction", "receipt", "transfer"):
                row = get(f"/{route}?id={reward_id}")
                assert row["block"]["height"] == 1 and row["block"]["tx_index"] == 0
            assert get("/events?id=" + reward_id)["list"][0]["height"] == 1
            assert get("/events?height=1&tx_index=100")["ret"] == 1
            advance(get, 6)
            for route in ("transaction", "receipt", "transfer", "events"):
                row = get(f"/{route}?id={reward_id}")
                assert row["code"] == "ambiguous_transaction" and row["tx_index"] == 0
                assert row["heights"] == list(range(1, 7))
                stable = get(f"/{route}?id={reward_id}&confirm=1")
                assert stable["heights"] == list(range(1, get("/latest")["stable_height"] + 1))
            assert get("/v2/transactions/" + reward_id, status=409)["heights"] == row["heights"]
            first = receipts(get, 5)
            for row in first:
                reward, = row["transactions"][0]["events"]
                assert reward["type"] == "reward"
                assert (reward["namespace"], reward["code"], reward["version"]) == (1, 4, 1)
            page = get("/events?include=context&limit=1")
            assert get(resume(page))["target_height"] == 6
        # Only change collection for subsequent blocks. Scans must continue
        # through the change without adding this feature to earlier history.
        with running(binary, path, "gas=true\nfee=true\ngas_fee=true\nreward=true\nburn=true\nlog=true") as get:
            assert get("/latest")["height"] >= 5
            assert receipts(get, 5) == first
            advance(get, 10)
            mixed = receipts(get, 9)
            assert mixed[:5] == first
            assert "log" not in first[0]["features"] and "log" in mixed[-1]["features"]
            assert get(resume(page))["target_height"] == 6
            current = get("/events?include=context&limit=1")
        with running(binary, path, "gas=true\nfee=true\ngas_fee=true\nreward=true\nburn=true\nlog=true") as get:
            assert get("/latest")["height"] >= 9
            check_genesis(get)
            assert receipts(get, 9) == mixed
            advance(get, 10)
            assert get(resume(current))["target_height"] == 10
            rewards = scan(get, "namespace=1&code=4&version=1")
            assert [e["height"] for e in rewards] == list(range(1, 11))
            for miss in ("namespace=50", "code=999", "version=2"):
                assert scan(get, miss) == []
        with running(binary, path, keep_blocks=3) as get:
            assert get("/events?height=1&tx_index=100")["ret"] == 1
            assert get("/events?height=1&cursor=1:1")["ret"] == 1
            missing = get("/events?height=1&tx_index=0")
            assert missing["ret"] == 0 and missing["list"] == [] and not missing["available"]
            assert get("/receipt?id=" + reward_id)["heights"][:2] == [1, 2]
            assert get(resume(current))["code"] == "cursor_invalidated"
    with tempfile.TemporaryDirectory() as tmp:
        with running(binary, Path(tmp), """
transfer=false
ast=false
tex=false
log=true
[receipt.collect.hvm]
log=false
maincall_return=false
[receipt.collect.hacd]
mint=true
inscription=true
""") as get:
            advance(get, 10)
            for original, filtered in zip(mixed, receipts(get, 9), strict=True):
                assert filtered["block_hash"] == original["block_hash"]
                assert sorted(filtered["features"]) == ["diamond_mint", "inscription", "log"]
                assert filtered["transactions"][0]["events"] == []
                assert "gas_used" not in filtered["transactions"][0]
            assert not get("/contract/logs?height=1")["available"]
    print("receipt restart, filters and independent collection passed")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    run(Path(sys.argv[1]).resolve())
