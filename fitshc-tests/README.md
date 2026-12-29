# FitSH 兼容性基线

共 122 个测试入口。19 个 DeFi 入口覆盖资产、池、闪贷、跨链桥和回执。其余 103 个入口覆盖守卫等级、语言样例、P2SH、历史回归和 RV64 结构体。

从 fullnodetest 工作区运行以下命令。脚本需要 Python 3.9 或更高版本。只有 `golden/kernel.test.fitsh` 会编译 Rust 内核。该用例沿用 Rust 1.92.0 和 `rust-src`，以复现原始镜像哈希和部署成本。

```sh
cargo build --locked --release -p fitshc-tests --bin fitshc
rustup toolchain install 1.92.0 --component rust-src --target riscv64imac-unknown-none-elf
python3 scripts/fitshc-locked.py --locked
```

默认只读核对全部结构化测试锁。传入路径片段可以筛选入口，多个片段取并集。脚本按入口选取状态、守卫等级和发布模式。可用 `--fitshc PATH` 指定程序，或用 `--jobs N` 设置并行数。

```sh
python3 scripts/fitshc-locked.py --fitshc target/debug/fitshc smoke/ exitobs/
python3 scripts/fitshc-locked.py guard-matrix/ rv64-struct/
bash defi-tests/run-all.sh target/release/fitshc
```

DeFi 验收脚本读取 `defi-tests/cases.tsv` 中的状态映射，分别按默认模式和 `--locked` 运行全部 19 个入口，并检查样例目录中是否有文件新增、改写或删除。也可以给 `scripts/fitshc-locked.py` 加 `--check-readonly`，对其他样例执行同样的检查。

失败回执按阶段、动作编号、错误码、具体原因和带类型的值比较。日志和错误描述仍可用于排查。需要更新基线时，运行 `python3 scripts/fitshc-locked.py --bless 路径片段`，检查锁文件变更后再执行 `--locked`。

## 完整回归

从 fullnodetest 运行 `bash scripts/fitshc-regression.sh`。它先执行编译器和 CLI 测试，再运行严格诊断检查、默认与关闭 AOT 的全部集成套件、合约两种模式和独立 DeFi 验收。该入口不会更新锁。可设置 `FITSHC_TEST_JOBS` 控制并行数，`FITSHC_REFERENCE` 指定旧 CLI 以对照命令、冷构建和缓存命中产物。

## Rust 集成测试

本工作区的 `fitshc-tests` 包包含 60 套测试。脚本自动发现普通文件和目录式测试入口，使用当前工作区工具链编译测试程序。合约内核使用 Rust 1.92.0，以复现已提交的镜像和清单。需要其他工具链时可设置 `FITSHC_TEST_TOOLCHAIN`。

```sh
python3 scripts/fitshc-integration.py
python3 scripts/fitshc-integration.py golden_artifacts golden_pack test_flag_matrix
python3 scripts/fitshc-integration.py --close-rv64-aot pack_image_run
```

默认包含 17 项需要真实 Rust 交叉编译工具链的测试。`--quick` 跳过这些测试。`--jobs N` 设置并行套件数。每套测试使用独立的临时内核缓存。

诊断清单最后一列 `site_id` 为每处诊断分配独立编号。移动源代码行会保留编号。重命名函数或改变模板时，应先核对语义并同步修改对应行，再刷新清单。多个相同模板按源顺序逐个匹配，合并分支时保留仍然生效的编号。该编号只用于覆盖率核对，不写入 VM 回执。可设置 `FITSH_SITE_REPORT` 让严格检查输出位置、测试名和编号的对应表，使用绝对路径以便从不同目录运行。

诊断清单可通过以下命令核对。普通检查会验证诊断位置、模板和已标注用例。`--strict` 还要求每条诊断都有对应的专项断言或明确的豁免。

```sh
cargo run --locked -p fitshc-tests --bin diag_manifest -- --check
```

检查器与 CLI 测试共用[诊断用例表](src/diagnostic_cases.rs)。每个用例包含失败输入和应当成功的相邻输入。清单的 `case:` 标记须匹配表中的用例名、源文件和诊断模板。只移动代码行时，可去掉 `--check` 重新生成清单并检查差异。新增或修改模板时，填写分类和对应的测试或证明。两种检查模式都不会改写清单。

### 验证诊断位置

```sh
cargo run --locked -p fitshc-tests --bin diag_manifest -- --strict
python3 scripts/fitshc-integration.py diagnostics_matrix
```

第一条命令还会运行 [verify_sites.py](../scripts/verify_sites.py)。它复制编译器、展示库和 CLI 的源码到临时工作区，用目录符号链接引用同级的 base、protocol、hvm 和 kit，然后在副本中记录单测实际触发的报错位置。运行环境需要能创建目录符号链接。第二条命令运行独立的 CLI 正反例。

[诊断清单](tests/fixtures/diagnostics/diagnostics.tsv) 中的 `class` 表示错误性质，`status` 记录验证方式。分类与模板分开维护，不从错误文案猜测类别。

| class | 含义 | 可用的验证方式 |
| --- | --- | --- |
| `input` | 非法输入、类型或语法错误 | `case:` 或 `unit:` |
| `limit` | 编译后端支持范围、资源和表示上限 | `case:` 或 `unit:` |
| `invariant` | 内部数据结构或阶段之间的约束 | 优先用直接测试。不可达时用 `proof:`，已有单独登记的豁免用 `exempt:` |

- `unit:` 后面是完整 Rust 单测名。同一测试可检查多个分支，但必须实际到达每个标注的位置。只匹配相同报错文字无法通过。
- `proof:模块::测试名 | 原因` 逐条记录阻止触发的上游校验或类型约束。严格检查要求指定测试在本次运行中通过，且没有单测命中防御分支。若该分支变得可达，改用直接触发的专项测试。
- `exempt:` 引用已有的 [豁免清单](tests/fixtures/diagnostics/exemptions.tsv)。表中的分配率包含豁免，不能当作执行覆盖率。

排查错误关联时，使用 `python3 scripts/verify_sites.py --report /tmp/fitshc-sites.tsv` 导出实际观察到的位置和测试名。正式构建不引入位置记录代码。
