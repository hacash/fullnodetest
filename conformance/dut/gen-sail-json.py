#!/usr/bin/env python3
"""Generate the four calc sail.json configs from the sail-riscv 0.16 shipped
example (rv64d_v64_e64.json). Kept as code so the transformation is
reproducible: single RAM region at CODE_BASE 0x1000 (Zicclsm: misaligned
never traps), CLINT + interrupt-generator MMIO regions (never touched by the
selected tests but required by the platform schema), and exactly the
extension set each calc profile admits.

Sail 0.16 extension keys the profiles need beyond the obvious letters:
  - Zba/Zbb/Zbs/Zbc (+Zbkc: sail executes the clmul family under it) for the
    bitmanip profiles;
  - Zca for the compressed profiles (the plain "C" key alone leaves integer
    compressed instructions illegal).
"""
import json
import sys
from pathlib import Path

import pyjson5

CONF = Path(__file__).resolve().parent
TOOLS = CONF.parent / "tools"
EXAMPLE = TOOLS / "sail/share/sail-riscv/config/rv64d_v64_e64.json"
SCHEMA = "https://github.com/riscv/sail-riscv/releases/download/0.16/sail_riscv_config_schema.json"

PROFILES = {
    0: {"M"},
    1: {"M", "B", "Zba", "Zbb", "Zbs", "Zbc", "Zbkc"},
    2: {"M", "C", "Zca"},
    3: {"M", "C", "Zca", "B", "Zba", "Zbb", "Zbs", "Zbc", "Zbkc"},
}


def attrs(main: bool) -> dict:
    return {
        "mem_type": "MainMemory" if main else "IOMemory",
        "cacheable": main, "coherent": True, "executable": main,
        "readable": True, "writable": True, "read_idempotent": main,
        "write_idempotent": main,
        "misaligned_exceptions": {"load_store": {"None": None}, "vector": {"None": None},
                                  "amo": "AccessFault", "lrsc": "AccessFault"},
        "atomic_support": "AMONone",
        "misaligned_atomicity_granule_size_exp": 0,
        "vector_misaligned_atomicity_granule_size_exp": 0,
        "reservability": "RsrvNone",
        "supports_cbo_zero": False, "supports_pte_read": False,
        "supports_pte_write": False,
    }


def region(base: int, size: int, main: bool) -> dict:
    return {"base": {"len": 64, "value": hex(base)}, "size": {"len": 64, "value": hex(size)},
            "attributes": attrs(main), "include_in_device_tree": False}


def fix_context_states(o):
    """No F/D/S/V: mstatus FS/VS must be read-only zero."""
    if isinstance(o, dict):
        for k, v in o.items():
            if k in ("fs_legal_states", "vs_legal_states"):
                o[k] = "ExtContext_Off"
            else:
                fix_context_states(v)
    elif isinstance(o, list):
        for i in o:
            fix_context_states(i)


def main() -> int:
    base = pyjson5.loads(EXAMPLE.read_text())
    base["$schema"] = SCHEMA
    for p, on in PROFILES.items():
        d = json.loads(json.dumps(base))
        clint = d["platform"]["clint"]["base"]
        sig = d["platform"]["simple_interrupt_generator"]["base"]
        # RAM at CODE_BASE 0x1000, 16 MiB (matches link.ld RAM_LENGTH), plus
        # the platform device regions the schema demands be covered.
        d["memory"]["regions"] = [
            region(0x1000, 0x1000000, True),
            region(clint, 0x1000000, False),
            region(sig, 0x1000, False),
        ]
        for k, v in d["extensions"].items():
            if not isinstance(v, dict):
                continue
            v["supported"] = k in on
            if "support_level" in v and k not in on:
                v["support_level"] = "Disabled"
            if "mutable_misa" in v:
                v["mutable_misa"] = False

        def disable_nested(o):
            if isinstance(o, dict):
                for k, v in o.items():
                    if isinstance(v, dict):
                        if "supported" in v and v["supported"] and k not in on:
                            v["supported"] = False
                        if "support_level" in v and v["support_level"] != "Disabled" and k not in on:
                            v["support_level"] = "Disabled"
                        if "mutable_misa" in v and v["mutable_misa"]:
                            v["mutable_misa"] = False
                        disable_nested(v)
            elif isinstance(o, list):
                for i in o:
                    disable_nested(i)

        disable_nested(d["extensions"])
        fix_context_states(d)
        out = CONF / f"calc-p{p}" / "sail.json"
        json.dump(d, open(out, "w"), indent=2)
        print(f"calc-p{p}: " + " ".join(
            f"{k}={d['extensions'][k]['supported']}" for k in sorted(on)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
