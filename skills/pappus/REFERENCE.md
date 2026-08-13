# Pappus MCP & CLI 参考

## MCP 服务器

启动（stdio）：

```bash
pappus-mcp                       # 只读
pappus-mcp --allow-write         # 启用写工具
```

协议：MCP 2024-11-05，JSON-RPC 2.0，换行分隔。

### 工具

| 工具 | 说明 |
| --- | --- |
| `get_status` | 模式、内核运行、系统代理一致性、当前服务器 |
| `get_traffic` | 累计 up/down 字节 |
| `list_servers` | 服务器列表（无密码） |
| `test_latency` | 参数 `id`，返回 `latencyMs` |
| `get_logs` | 参数 `limit` / `level` |
| `get_kernel_info` | 内核版本/架构/来源 |
| `diagnose` | 结构化诊断（diagnose.v1） |
| `set_proxy`（写） | 参数 `enabled: bool`；仅无头环境 |
| `set_mode`（写） | 参数 `mode: local\|manual\|pac\|global` |
| `select_server`（写） | 参数 `id` |

## CLI 常用

```bash
pappus status --json
pappus diagnose --json
pappus servers list --json
pappus mode set pac
pappus proxy apply --mode global --dry-run
```

## 诊断 JSON（diagnose.v1）字段

`config`（mode/端口/服务器数）、`kernel`（running/lastExit/version/arch）、`systemProxy`（consistent/detail）、`server`（name/host/port/latencyMs）、`recentErrors`（ts/level/message）、`traffic`（up/down）。

## 常见问题速查

| 现象 | 判断 | 动作 |
| --- | --- | --- |
| 打不开外网 | `systemProxyConsistent=false` | 切模式重新应用或提示手动配置 |
| 打开后时好时坏 | `recentErrors` 含 timeout/reset | 换节点；检查节点延迟 |
| 证书告警 | 服务器 TLS 失败 | 建议开启 `allowInsecure`（有安全提示） |
| 内核退出 | `kernelRunning=false` | GUI 看护自动重启；CLI 用 `pappus run` |
| 端口被占 | 启动日志 `address already in use` | 清理残留进程（应用启动自愈） |
