"""Loopback-only sync interoperability test using the first ten mainnet blocks.

Run with python3 fullnode-tests/python/p2p_contract.py /path/to/fullnode.
No seeds, persisted peers or remote services are used.
"""
import contextlib
import http.client
import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile
import time

ADDRESS = "127.0.0.1"
MAGIC = struct.pack(">I", 2480357196)
BINARY = Path(sys.argv[1]).resolve()
BLOCKS = [bytes.fromhex(line) for line in (Path(__file__).resolve().parent.parent / "fixtures" / "blocks-1-10.hex").read_text().splitlines()]
GENESIS = BLOCKS[0][11:43]
SYNC = 1 << 32


def free_port():
    with socket.socket() as sock:
        sock.bind((ADDRESS, 0))
        return sock.getsockname()[1]


def crc32c(data):
    crc = 0xffffffff
    for byte in data:
        crc ^= byte
        for _ in range(8):
            crc = (crc >> 1) ^ (0x82f63b78 if crc & 1 else 0)
    return crc ^ 0xffffffff


def send(sock, kind, body=b""):
    check = crc32c(bytes([kind]) + body)
    sock.sendall(struct.pack(">IBI", len(body), kind, check) + body)


def receive(sock):
    while True:
        header = sock.recv(9, socket.MSG_WAITALL)
        assert len(header) == 9, header
        size, kind, check = struct.unpack(">IBI", header)
        body = sock.recv(size, socket.MSG_WAITALL) if size else b""
        assert len(body) == size and crc32c(bytes([kind]) + body) == check
        if kind == 18:
            send(sock, 19)
        elif kind != 19:
            return kind, body


@contextlib.contextmanager
def peer(port, modern, status_only=False, height=0):
    with socket.create_connection((ADDRESS, port), timeout=5) as sock:
        sock.sendall(MAGIC)
        assert sock.recv(4, socket.MSG_WAITALL) == MAGIC
        types = bytes([255]) if modern or status_only else b""
        version = struct.pack(">HQ16s16sH32sQBBB", 2, 5 | (SYNC if modern else 0),
                              os.urandom(16), b"fixture", 0, GENESIS, 0, 1, 0, len(types))
        send(sock, 16, version + types)
        kind, body = receive(sock)
        assert kind == 16 and int.from_bytes(body[2:10], "big") & SYNC
        send(sock, 17)
        assert receive(sock) == (17, b"")
        if types:
            kind, body = receive(sock)
            assert kind == 255 and len(body) == 80
            tip = bytes([42]) * 32 if height else GENESIS
            send(sock, 255, bytes(4) + GENESIS + struct.pack(">Q", height) + tip + bytes(4))
        else:
            assert receive(sock) == (1, b"")
            kind, body = receive(sock)
            assert kind == 2 and len(body) == 78
            send(sock, 2, GENESIS + body[32:41] + bytes(5) + GENESIS)
        yield sock


def check(port):
    with peer(port, True) as s:
        send(s, 27, struct.pack(">QQH", 1, 2, 3))
        # The three hashes are committed in the next three block headers.
        assert receive(s) == (28, struct.pack(">QQH", 1, 2, 3) +
                              b"".join(b[11:43] for b in reversed(BLOCKS[:3])))
        for tag, start, count, limit, code in [
            (2, 0, 2, 4096, 1), (3, 11, 1, 4096, 3), (4, 1, 2, 1, 6)
        ]:
            send(s, 29, struct.pack(">QQII", tag, start, count, limit))
            assert receive(s) == (31, struct.pack(">QB", tag, code))
        # A late, otherwise valid error must not close the session.
        send(s, 31, struct.pack(">QB", 800, 255))
        for call, limit in [(5, sum(map(len, BLOCKS[:2]))), (6, 2**31)]:
            request = struct.pack(">QQII", call, 1, 10001, limit)
            send(s, 29, request)
            expected = request + struct.pack(">QI", 10, 2)
            expected += b"".join(struct.pack(">I", len(b)) + b for b in BLOCKS[:2])
            assert receive(s) == (30, expected)
    for status_only in (False, True):
        with peer(port, False, status_only) as s:
            send(s, 3, struct.pack(">BQ", 2, 2))
            assert receive(s) == (4, struct.pack(">Q", 2) + BLOCKS[2][11:43] + BLOCKS[1][11:43])
            for tag, count in [(0, 1), (42, 2)]:
                send(s, 25, struct.pack(">QQII", tag, 1, count, 65536))
                header = struct.pack(">QQQQQHH", 10, 1, count, count, tag, 256, 1)
                assert receive(s) == (26, header + b"".join(BLOCKS[:count]))


def check_download(port, head, stable, head_hash):
    for scenario in ("unknown_error", "wrong_height", "wrong_budget"):
        with peer(port, True, height=head + 1) as s:
            kind, body = receive(s)
            assert kind == 27, kind
            tag, end, count = struct.unpack(">QQH", body)
            assert tag and end == head and count == head - stable + 1
            if scenario == "wrong_height":
                send(s, 28, struct.pack(">QQH", tag, head - 1, 1) + head_hash)
            else:
                if scenario == "wrong_budget":
                    # Report a fork at 10 so our next answer can contain a real,
                    # correctly linked block at the requested height.
                    hashes = bytes([42]) * 32 + BLOCKS[-1][11:43]
                else:
                    hashes = head_hash
                send(s, 28, struct.pack(">QQH", tag, end, len(hashes) // 32) + hashes)
                kind, body = receive(s)
                assert kind == 29
                tag, start, count, budget = struct.unpack(">QQII", body)
                if scenario == "unknown_error":
                    assert (start, count) == (head + 1, 1)
                    # A matched error ends this round. The session still serves requests.
                    send(s, 31, struct.pack(">QB", tag, 200))
                    send(s, 27, struct.pack(">QQH", 910, head, 1))
                    assert receive(s) == (28, struct.pack(">QQH", 910, head, 1) + head_hash)
                    continue
                assert (start, count) == (head, 2)
                header = struct.pack(">QQIIQI", tag, start, count, budget - 1, head + 1, 1)
                send(s, 30, header + struct.pack(">I", len(BLOCKS[-1])) + BLOCKS[-1])
            try:
                assert s.recv(1) == b""
            except ConnectionResetError:
                pass


def main():
    with tempfile.TemporaryDirectory() as tmp:
        port, api = free_port(), free_port()
        config = Path(tmp) / "test.ini"
        config.write_text(f"""
[chain]
unstable_block=4
[p2p]
enable=true
listen_ip={ADDRESS}
listen_port={port}
find_nodes=false
use_stable_nodes=false
accept_nodes=true
sync_max_blocks=20000
serve_max_blocks=2
[server]
enable=true
listen_ip={ADDRESS}
listen_port={api}
""")
        def request(path, data=None):
            with contextlib.closing(http.client.HTTPConnection(ADDRESS, api, timeout=5)) as c:
                c.request("GET" if data is None else "POST", path, data)
                response = json.loads(c.getresponse().read())
                assert response["ret"] == 0, response
                return response
        proc = subprocess.Popen([BINARY, "--memory", "--config", config], cwd=tmp)
        try:
            for _ in range(150):
                assert proc.poll() is None
                try:
                    request("/status")
                    break
                except ConnectionRefusedError:
                    time.sleep(.05)
            for block in BLOCKS:
                request("/submit/block", block)
            assert request("/status")["height"] == 10
            check(port)
            status = request("/status")
            check_download(port, 10, status["stable_height"],
                           bytes.fromhex(request("/block?height=10")["hash"]))
        finally:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=10)


if __name__ == "__main__":
    main()
