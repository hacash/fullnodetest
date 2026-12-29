# 语言回归测试

六个测试入口使用本目录的 `fitsh.toml` 和 `state.json`。在 fullnodetest 根目录运行 `python3 scripts/fitshc-locked.py --locked painpoints-corpus/`。

| 文件名 | 验证内容 |
| --- | --- |
| g04_varlen_head0 | 可变长度数据的起始位置 |
| g06_guard_stack_rebuild | 运行时检查后的栈值 |
| g11a_pinned_list_join | 列表元素类型合并 |
| g11b_address_map_key | 以地址为键的映射 |
| g11c_splice_hygiene | 拼接时的名字隔离 |
| g11d_if_head_arbitration | 条件表达式与块的解析边界 |
