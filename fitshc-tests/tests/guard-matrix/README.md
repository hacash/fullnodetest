# 守卫等级矩阵

这组测试覆盖类型转换、布尔条件、容器、函数入口和出口、调用与拼接。每个以 `_l0` 到 `_l3` 结尾的文件用对应的 guard 等级运行，未标注的文件使用 L2。测试锁同时核对等级和执行结果。

在 fullnodetest 根目录运行 `python3 scripts/fitshc-locked.py --locked guard-matrix/`。在当前目录也可以运行 `./run.sh --locked /path/to/fitshc`。更新基线时将 `--locked` 换为 `--bless`。
