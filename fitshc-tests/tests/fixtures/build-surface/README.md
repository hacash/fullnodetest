# build-surface fixtures

Kernel-free sources for `tests/build_surface.rs` and `tests/build_determinism.rs`
(H3: `fitshc build` artifact surface + determinism). Each test copies the
fixtures it needs into a private temp project dir, so fixture files are pure
source text — no fitsh.toml lives here (one would be discovered upward and
poison unrelated cases).

The address `emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS` is the CONTRACT-type address
the other hardening fixtures reuse; `1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9` is a
USER-type address (the `--addr` type rejection case).
