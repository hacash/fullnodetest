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
def running(binary, directory, extra="core=true"):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    config = directory / "node.ini"
    config.write_text(f"""
[p2p]
enable=false
[display]
enable=false
[chain]
unstable_block=1
[server]
enable=true
listen_ip=127.0.0.1
listen_port={port}
[receipt]
enable=true
[receipt.collect]
{extra}
""")
    def request(target, body=None):
        with contextlib.closing(http.client.HTTPConnection("127.0.0.1", port, timeout=10)) as conn:
            conn.request("GET" if body is None else "POST", target, body)
            response = conn.getresponse()
            data = response.read()
            assert response.status == 200, (target, response.status, data[:300])
            return json.loads(data)

    process = subprocess.Popen([binary, "--config", config, "--data-dir", directory / "data"],
                               cwd=directory, stdout=subprocess.DEVNULL)
    try:
        for _ in range(250):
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


def run(binary):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)
        with running(binary, path) as get:
            advance(get, 6)
            first = receipts(get, 5)
            for row in first:
                reward, = row["transactions"][0]["events"]
                assert reward["type"] == "reward"
                assert (reward["namespace"], reward["code"], reward["version"]) == (1, 4, 1)
            page = get("/events?include=context&limit=1")
            assert get(resume(page))["target_height"] == 6
        # Only change collection for subsequent blocks. Scans must continue
        # through the change without adding this feature to earlier history.
        with running(binary, path, "core=true\nlog=true") as get:
            assert get("/latest")["height"] >= 5
            assert receipts(get, 5) == first
            advance(get, 10)
            mixed = receipts(get, 9)
            assert mixed[:5] == first
            assert "log" not in first[0]["features"] and "log" in mixed[-1]["features"]
            assert get(resume(page))["target_height"] == 6
            current = get("/events?include=context&limit=1")
        with running(binary, path, "core=true\nlog=true") as get:
            assert get("/latest")["height"] >= 9
            assert receipts(get, 9) == mixed
            advance(get, 10)
            assert get(resume(current))["target_height"] == 10
            rewards = scan(get, "namespace=1&code=4&version=1")
            assert [e["height"] for e in rewards] == list(range(1, 11))
            for miss in ("namespace=50", "code=999", "version=2"):
                assert scan(get, miss) == []
    with tempfile.TemporaryDirectory() as tmp:
        with running(binary, Path(tmp), """
core=false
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
