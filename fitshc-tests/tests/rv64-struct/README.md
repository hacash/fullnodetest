# RV64 结构体测试

六个入口覆盖值传递、引用、参数、容器、地址和调用链。`s3_param.test.fitsh` 在 L3 下验证参数边界，其他文件使用 L2。

在 fullnodetest 根目录运行 `python3 scripts/fitshc-locked.py --locked rv64-struct/`。在当前目录也可以运行 `./run.sh --locked /path/to/fitshc`。更新基线时将 `--locked` 换为 `--bless`。
