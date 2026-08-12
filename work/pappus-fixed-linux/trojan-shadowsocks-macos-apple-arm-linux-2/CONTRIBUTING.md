# 贡献指南

- 每个变更一个任务粒度提交，commit message 遵循 conventional commits（feat/fix/test/chore/docs）
- 提交前必须通过：`cargo fmt --check`、`cargo clippy --workspace -- -D warnings`、`cargo test --workspace`
- 测试不得依赖真实 sing-box，使用 stub
- 日志禁止输出完整密码
- 新增协议/功能优先在 core 层实现，GUI/CLI 只做入口
