# 结构体测试

在 fullnodetest 根目录运行 `python3 scripts/fitshc-locked.py --locked golden/struct/`。每个源文件都有对应的测试合约和结构化测试锁。它们共同验证结构体的布局、复制、引用、存储、参数和解码失败。

| 合约 | 重点 |
| --- | --- |
| value_point | 定长字段与值复制 |
| value_token | 变长字段与存储 |
| ref_semantics | 引用共享和更新 |
| params_boundary | 跨函数参数与返回值 |
| negative_decode | 非法数据的拒绝和失败原因 |
