"""Check effective mainnet limits and CLI validation with a persistent backend."""
import configparser
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def check(binary, folder):
    path = folder / "node.ini"
    data = folder / "node"
    common = f"""[database]
data_dir={data}
small_machine=true
[p2p]
offline=true
"""
    legacy = """sync_window=5
sync_max_blocks=2048
sync_max_bytes=8388608
serve_max_blocks=10000
serve_max_bytes=20971520
"""
    env = os.environ.copy()
    for key in ("HACASH_DATA_DIR", "HACASH_DB_SMALL_MACHINE"):
        env.pop(key, None)

    def invoke(text, small=None, mode="--print-config"):
        path.write_text(common + text)
        overrides = {} if small is None else {"HACASH_DB_SMALL_MACHINE": str(small).lower()}
        return subprocess.run([binary, "--config", path, mode], env={**env, **overrides},
                              text=True, capture_output=True, cwd=folder)

    def effective(text, small=None):
        proc = invoke(text, small)
        assert proc.returncode == 0, proc.stderr
        config = configparser.ConfigParser(interpolation=None)
        config.read_string(proc.stdout)
        assert config.getboolean("database", "small_machine") == (small is not False)
        assert not config.getboolean("chain", "fast_sync")
        return config["p2p"]

    for line in ("", legacy):
        net = effective(line)
        assert net.getint("sync_window") == 2
        for prefix in ("sync", "serve"):
            assert net.getint(prefix + "_max_blocks") == 512
            assert net.getint(prefix + "_max_bytes") == (1 << 20) + 100

        # Turning off the profile via the environment restores both original
        # mainnet defaults and explicit large user settings.
        net = effective(line, False)
        assert net.getint("sync_window") == 5
        assert net.getint("sync_max_blocks") == 2048
        assert net.getint("sync_max_bytes") == 8 << 20
        assert net.getint("serve_max_blocks") == 10000
        assert net.getint("serve_max_bytes") == 20 << 20
    net = effective("sync_window=1\nsync_max_blocks=23\nserve_max_blocks=7\n")
    assert net.getint("sync_window") == 1
    assert net.getint("sync_max_blocks") == 23 and net.getint("serve_max_blocks") == 7
    net = effective("sync_window=7\nsync_max_blocks=3000\n", False)
    assert net.getint("sync_window") == 7 and net.getint("sync_max_blocks") == 3000
    for bad in ("sync_window=9", "sync_max_blocks=0", "serve_max_bytes=1048576"):
        assert invoke(bad, mode="--check-config").returncode != 0
    assert not data.exists(), "configuration inspection must not create a database"


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        check(Path(sys.argv[1]).resolve(), Path(tmp))
