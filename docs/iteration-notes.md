# Pappus 迭代需求整理（截至 2026-08-13）

## 一、已完成（按迭代轮次）

### R0 首发（M1–M4，2026-08-11）

- 双平台客户端：core / CLI / GUI 三层架构；Trojan / Shadowsocks、HTTP + SOCKS5 混合端口、UDP 转发
- 全局 / PAC / 手动模式、macOS / Linux 系统代理、PAC（GFWList + 用户规则）
- 服务器 / 订阅 / 二维码 / 延迟测试 / 日志 / 托盘 / 设置 / 中英双语
- 打包：macOS dmg；Linux deb / AppImage（CI 配置）

### R1 v1.1（2026-08-11）

- 内核随包捆绑（sing-box 1.13.18，按平台自动选择架构）
- macOS 26 Liquid Glass UI 重设计 + 字号放大
- 主题三态（跟随系统 / 浅色 / 深色）
- 设置页"关于"显示内核版本/架构；`pappus status` 输出内核信息

### R2 试用修复轮（2026-08-11 ~ 08-12）

**连通性**
- 修复 sing-box 1.13 DNS 自引用死循环、mixed inbound `udp` 字段
- 服务器证书校验：新增 `allowInsecure`（跳过证书校验），与 tanpopo 行为一致
- 系统代理按活动网卡（默认路由）设置，不再设到未启用的 Wi-Fi
- GFWList 随安装包捆绑；PAC 正确解析 AdblockPlus 语法（`||` 剥离、`@@` 例外、跳过正则）、紧凑对象查表、私有网段 / `.local` 直连快通道

**系统代理**
- `networksetup` 免密直设（与 tanpopo 相同，实测无需 root）
- 切换模式"先清理再设置"，杜绝手动代理 + PAC 残留共存
- 模式切换始终按目标模式对齐（不再被内核运行状态卡住）
- 系统代理自动对账：代理开启时每 20 秒检查，漂移自动重新应用

**模式语义**
- 本地（直连）/ 仅本地端口 / PAC / 全局 四档明确区分

**日志**
- 捕获内核 stderr；清理 ANSI 与非法字符；显示本机时间

**交互**
- 添加服务器：手动 / 分享链接 / 扫码 三标签
- 托盘：左键弹菜单、模式单选勾、切换后同步
- 退出清理内核 + 启动回收残留进程
- 设置页保存错误可见；PAC 重启竞态修复
- 合并 Linux 实测版（gsettings 加固、`matches` 校验、CLI dry-run 格式）

### R3 UI 优化 v1.2（2026-08-12 ~ 08-13）

- 布局现代化：侧边栏 + 内容区 + 底部速度栏
- 导航切换滑动动画
- 毛玻璃控件（输入框 / 下拉框 / 文本域 / 服务器名称框），深浅色自适应
- 全部勾选框改为 iPhone 风格滑动开关
- 全局字体放大
- 弹窗小窗口可滚动；主按钮渐变毛玻璃统一
- 默认窗口 1120×760
- 底部实时上传 / 下载速度栏（基于 sing-box clash_api 流量统计）
- 设置页下拉框统一尺寸；添加服务器弹窗标签页 / 按钮风格统一（2026-08-13）

### R4 规划中：连接可视化 + AI 接入（2026-08-13 设计已确认，文档先行，未实施）

**连接可视化**
- 新增「连接」页：本机 → 内核（sing-box）→ 服务器 三节点实时链路
- 本机节点：代理开关、系统代理是否生效、本地端口监听
- 内核节点：进程状态、启动时长、实时上传/下载速率、连接数
- 服务器节点：名称/IP、TCP 延迟（≤5s 刷新）、TLS 握手状态、最近错误
- 流畅动画：流量流光随速率联动；节点状态平滑过渡；深浅色适配；`prefers-reduced-motion` 关闭动画
- 数据聚合命令 `get_diagram_state()`，1s 刷新；错误检测读日志 ERROR/FATAL

**AI 接入（AI-native proxy）**
- `crates/pappus-mcp`：stdio MCP server，工具 = 只读（get_status / get_traffic / list_servers / test_latency / get_logs / get_kernel_info / diagnose）+ 写（set_proxy / set_mode / select_server，`--allow-write` 门控）
- `skills/pappus/`：给 agent 框架的 SKILL.md + 参考文档（架构、CLI/MCP 用法、故障排查决策树）
- core 新增 `diagnose()` 结构化诊断 + CLI `pappus diagnose [--json]`
- 日志支持 JSON lines 模式，便于 AI 分析与自我迭代

## 二、待办（backlog，按优先级）

### P0（体验）

- ~~持久免密~~（已取消：本机 macOS 上 `networksetup` 改系统代理无需 root，无需特权助手）
- **Linux 产物 CI 化**：推送远端后由 GitHub Actions 自动构建 deb / AppImage（本机已有实测 amd64 deb 在 `outputs/linux/`）

### P1（功能）

- 内核在线更新（软件内选择更新 sing-box）
- 规则模式（Clash 风格 rule-set）
- 订阅格式扩展（Clash YAML）
- 连接可视化页（R4，PRD 已定稿）
- AI 接入：MCP server / skills / diagnose / 结构化日志（R4，PRD 已定稿）

### P2（远期）

- TUN 虚拟网卡
- 自动更新
- Windows 支持
- 设置导入 / 导出

## 三、待用户决策

- GitHub 远端仓库地址（推送与 CI 用）
- 项目图标最终版

## 四、交付物位置

- macOS 安装包：`outputs/pappus_0.1.0_aarch64.dmg`
- Linux 安装包：`outputs/linux/pappus_0.1.0_amd64.deb`
- 文档：`docs/`（需求 / PRD / 技术方案 / 实施计划 / 本文件）
