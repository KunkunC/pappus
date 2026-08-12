# 需求文档：轻量跨平台 Trojan / Shadowsocks 代理客户端

- 文档版本：v0.1（草稿，待用户审阅）
- 日期：2026-08-11
- 状态：待审阅
- 项目名：Pappus（蒲羽）
- 下一步产出：PRD → 技术方案 → 代码实现（M1–M4）

## 1. 背景与定位

开发一款面向个人使用的轻量跨平台代理客户端，支持 Trojan 与 Shadowsocks 协议，提供 HTTP 与 SOCKS5 本地代理能力。产品对标 tanpopo 的交互体验（服务器/订阅/设置/日志、全局与 PAC 模式、托盘常驻），但采用现代化架构，核心目标为**轻量化、易迁移、可扩展**。

项目免费开源，主要由作者自用，同时欢迎社区使用与贡献。

## 2. 目标与非目标

### 2.1 目标（首发范围）

- 双平台：macOS（Apple Silicon，arm64）与 Linux（x86_64）
- 协议：Trojan、Shadowsocks（主流 AEAD 加密 + SS2022 基本支持）
- 传输：TCP 与 UDP 完整转发
- 本地代理：单端口混合模式（同一端口同时提供 HTTP 代理与 SOCKS5），端口可配置
- 代理模式：全局 / PAC / 手动 三档
- 服务器管理：手动添加、分享链接解析、订阅管理、二维码生成与扫码导入、TCP 延迟测试
- 菜单栏/托盘常驻：快捷开关、右键菜单、开机自启选项
- 日志：界面内查看（级别筛选/搜索/清空/复制）+ 落盘轮转
- 命令行模式（headless）：无 GUI 环境下可配置与运行
- 国际化：首发中英双语，代码内置 i18n 框架
- 开源：GPLv3（因捆绑 GPLv3 的 sing-box 内核，待 PRD 定稿确认）

### 2.2 非目标（首发不做，留作扩展点）

- TUN 虚拟网卡模式
- Clash 式规则模式（rule-set）
- 自动更新
- 下载测速（仅 TCP 延迟测试）
- Windows 支持
- 设置导入/导出
- 自定义主题（仅跟随系统深浅色）
- 多用户/服务端能力

## 3. 目标平台与运行环境

| 平台 | 架构 | 最低版本 | 说明 |
| --- | --- | --- | --- |
| macOS | arm64 | macOS 14+ | Apple Silicon |
| Linux | x86_64 | Ubuntu 20.04+ | 其他发行版尽力兼容（Debian 12+、Fedora 40+ 为次要目标） |

- 桌面环境（Linux）：GNOME 优先适配，KDE 尽力适配；无桌面环境时使用 CLI 模式
- 无头服务器：仅安装 CLI + 核心库，不依赖 GUI 组件

## 4. 功能需求

### 4.1 服务器管理

- 手动添加：类型（Trojan / Shadowsocks）、名称、服务器地址、端口、密码、加密方式（SS）、SNI/ALPN 等可选字段（Trojan）、UDP 开关
- 分享链接：粘贴 `ss://`、`trojan://` 链接，解析后预览再保存
- 编辑、删除、设为当前服务器
- TCP 延迟测试：列表中显示每个服务器的延迟值（ms）或失败状态
- 二维码：为服务器生成对应分享链接二维码；扫码导入服务器
- 列表展示：名称、协议类型图标、延迟值；按"手动添加"与各订阅分组

### 4.2 订阅管理

- 添加订阅：名称 + URL
- 手动刷新节点；拉取失败时保留上次成功节点并提示
- 编辑、删除订阅；展开查看节点，节点可设为当前
- 节点元数据：显示更新时间、节点数

### 4.3 代理协议与本地代理

- Trojan：TCP + UDP 转发，TLS/SNI 配置
- Shadowsocks：主流 AEAD 加密（aes-128-gcm、aes-256-gcm、chacha20-ietf-poly1305 等），支持 SS2022
- 本地监听：单端口混合模式（HTTP 代理 + SOCKS5），默认端口 1080，监听地址默认 127.0.0.1，均可配置
- UDP 转发默认开启，可在设置中关闭

### 4.4 代理模式与系统代理

- 全局模式：系统代理直接指向本地混合端口，所有流量走代理
- PAC 模式：系统代理指向本地 PAC 服务端口，PAC 按规则决定直连或走代理
- 手动模式：不修改系统代理，仅开放本地端口，由应用自行配置
- 系统代理设置失败（macOS 权限被拒 / Linux 无桌面接口）时降级为手动模式并提示，不阻塞内核运行
- 关闭代理后必须完整还原系统代理设置

### 4.5 PAC 与用户规则

- 本地 PAC 服务：HTTP 端口提供 PAC 文件，默认端口 8090，可配置
- PAC 内容：GFWList 规则（可开关）+ 用户自定义规则动态生成
- 用户规则支持常用语法：`DOMAIN-SUFFIX`、`DOMAIN`、`IP-CIDR` 等，代理/直连均可

### 4.6 菜单栏 / 托盘

- 菜单栏（macOS）/ 系统托盘（Linux）常驻图标，两态区分代理开关状态
- 点击菜单：代理开关、模式切换子菜单、服务器快速切换子菜单、打开主窗口、退出
- 开机自启：设置页提供开关（macOS launchd / Linux autostart desktop entry）

### 4.7 设置

- 代理：默认模式、混合端口、PAC 端口、监听地址、UDP 开关
- PAC：GFWList 开关、用户自定义规则编辑
- 通用：开机自启、语言（中文 / English）、日志级别、清空日志、关于/开源许可证
- 外观：跟随系统深浅色

### 4.8 日志

- 界面内日志页：实时列表、级别筛选（debug/info/warn/error）、搜索、自动滚动开关、清空、复制
- 落盘：按大小轮转（默认单文件上限 10MB、保留 5 份，可配置）
- CLI 无头模式：日志输出到 stdout 与/或文件

### 4.9 命令行模式（headless）

核心库、CLI、GUI 三层分离，CLI 与 GUI 共享同一份配置与核心逻辑。

CLI 命令（首发）：

- `run`：以配置文件启动代理（前台运行），日志输出到 stdout/文件
- `servers add / list / remove / update`：服务器增删改查
- `subscription add / update / refresh / remove`：订阅管理
- `mode set <global|pac|manual>`：切换模式
- `config validate`：校验配置文件
- `status`：查询运行状态

运行互斥：同一时刻仅一个实例可持有 sing-box 进程（锁文件机制）。GUI 运行期间，CLI 仅允许配置操作，`run` 提示已有实例。

### 4.10 国际化

- 首发语言：简体中文、English
- 代码内置 i18n 框架，缺失文案视为缺陷
- 运行时切换语言即时生效

## 5. 非功能需求

- **轻量化**：安装包 < 30MB；常驻内存 < 100MB
- **可迁移**：GUI 与 CLI 共用核心库与同一 JSON 配置；配置可直接备份、同步、手工编辑
- **可扩展**：协议内核基于 sing-box，天然支持更多协议；核心库分层清晰，新增协议/功能不侵入 UI
- **安全性**：凭据以明文 JSON 存储（与 Clash/tanpopo 一致）；日志不得输出完整密码；分享链接解析失败不得泄漏敏感字段
- **稳定性**：内核崩溃自动重启（带退避），配置损坏可自愈（备份后重建）

## 6. 架构概要

> 详细设计见技术方案文档，此处仅记录需求层面的架构约束。

### 6.1 分层

- **core（Rust 库）**：配置读写、服务器/订阅管理、分享链接解析、二维码生成、PAC 生成与本地服务、sing-box 子进程管理、系统代理（平台抽象）、日志、CLI 命令逻辑
- **cli（Rust 二进制）**：调用 core，提供无头命令行交互
- **gui（Tauri 2 应用）**：Rust 侧 Tauri commands + Web 前端（Vue 3 + TypeScript），负责界面、托盘、开机自启

### 6.2 核心组件

| 组件 | 职责 |
| --- | --- |
| ConfigStore | JSON 配置读写、原子写入、启动校验、损坏自愈 |
| ServerManager | 服务器 CRUD、分享链接解析、订阅拉取与合并、延迟测试 |
| PacServer | GFWList + 用户规则生成 PAC，本地 HTTP 端口提供 |
| CoreManager | 生成 sing-box 配置、启停/重启子进程、崩溃监控与退避重启 |
| SystemProxy | 平台抽象：macOS 网络配置接口；Linux gsettings（GNOME）/ KDE 配置；失败降级 |
| LogManager | tracing 统一日志：内存环形缓冲（UI 查询）+ 文件轮转 |

### 6.3 数据流

- 界面/CLI 操作 → core 逻辑 → 更新配置 → 需要时重启 sing-box → 模式变化时同步系统代理
- 订阅刷新：URL → 拉取 → 解析 → 合并节点 → 通知 UI 刷新
- 日志：core 事件 → 内存环形缓冲 + 落盘轮转
- 多实例：锁文件保证单一运行实例

### 6.4 配置模型（概要）

```json
{
  "version": 1,
  "mode": "global | pac | manual",
  "proxy": { "mixedPort": 1080, "pacPort": 8090, "listen": "127.0.0.1", "udp": true },
  "selectedServer": "<uuid>",
  "servers": [
    {
      "id": "<uuid>",
      "type": "trojan | ss",
      "name": "",
      "host": "",
      "port": 443,
      "password": "",
      "cipher": "",
      "sni": "",
      "udp": true
    }
  ],
  "subscriptions": [
    { "id": "<uuid>", "name": "", "url": "", "nodes": [], "updatedAt": "" }
  ],
  "pac": { "useGfwlist": true, "customRules": [] },
  "logs": { "level": "info", "maxSizeMB": 10, "maxFiles": 5 },
  "i18n": "zh-CN | en"
}
```

配置目录：macOS `~/Library/Application Support/<app>/`；Linux `~/.config/<app>/`。

## 7. 错误处理要求

| 场景 | 处理 |
| --- | --- |
| 端口占用 | 启动前检测，冲突则停止启动并明确提示 |
| 内核异常 | 记录退出码与 stderr；30 秒内崩溃超过 3 次则停止并告警 |
| 配置损坏 | 备份 `.bak` 后重建，提示用户 |
| 订阅拉取失败 | 区分超时/HTTP 错误/解析失败，分别提示，保留上次节点 |
| 系统代理设置失败 | 降级为手动模式并提示，不阻塞内核 |
| 多实例 | 锁文件阻止重复启动内核 |
| 延迟测试失败 | 显示"超时/失败" |

所有失败操作必须有明确用户提示，不静默失败。

## 8. 测试与验收标准

### 8.1 测试策略

- 单元测试：分享链接解析（合法/非法样例）、PAC 生成、配置读写与迁移、sing-box 配置生成（快照测试）
- 集成测试：本地 mock 服务器验证 TCP / HTTP / SOCKS5 / UDP 端到端转发
- 平台测试：GitHub Actions 双平台矩阵（macOS arm64、Linux x86_64）；macOS 系统代理授权流程真机手动验证
- 前端测试：Vue 组件测试 + 关键流程 e2e

### 8.2 验收标准

- 双平台可安装运行；添加 Trojan/SS 服务器后 TCP 与 UDP 转发正常
- 全局 / PAC / 手动三档模式系统代理正确生效，关闭后完整还原
- PAC 按 GFWList + 用户规则正确分流
- CLI 无头模式可独立配置与运行，日志输出到 stdout/文件
- 安装包 < 30MB，常驻内存 < 100MB
- 日志轮转不无限增长；中英切换无遗漏文案

## 9. 里程碑

| 里程碑 | 内容 |
| --- | --- |
| M1 | 项目骨架 + core 库 + CLI（配置、服务器 CRUD、`run`、单元测试） |
| M2 | GUI 骨架 + 服务器管理 + 连接状态 + 日志页 |
| M3 | PAC + 系统代理 + 托盘 + 设置页 + i18n |
| M4 | 订阅 + 二维码 + 延迟测试 + 打包（macOS dmg / Linux deb + AppImage）+ 验收 |

## 10. 许可证与开源

- 建议采用 GPLv3：sing-box 内核为 GPLv3，捆绑分发需保持许可证兼容
- 仓库将包含 LICENSE 与贡献指南（CONTRIBUTING）

## 11. 待定项

- 代码仓库托管位置（GitHub 等）
