# 03 · 技术架构与接口数据规范

> 本文档为 Rela 从零重写的工程架构蓝图与数据/接口契约规范。设计遵循**简洁、模块化、跨平台可演进与最小权限**原则，彻底剔除旧版的过度设计与历史兼容包袱。

---

## 1. 技术栈与推荐工程结构

| 层级 | 技术选型 | 职责边界 |
| --- | --- | --- |
| **前端界面** | React 19 + TypeScript + Vite | 欢迎引导、主控面板、实验室资源、分层设置、诊断视图；不持有凭据明文，不接触系统命令或文件系统。 |
| **桌面宿主** | Tauri v2（Windows WebView2、macOS WKWebView、Linux WebKitGTK） | 单实例窗口管理、受限 IPC 命令、实时事件推送、系统托盘。 |
| **原生核心** | Rust（单一 `src-tauri` crate） | 配置与凭据存储、线上配置多源同步、EasyTier 服务与 CLI/RPC 管控、资源探测与安全启动、真实诊断、轻量更新检测。 |
| **网络引擎** | EasyTier 官方 `v2.7.1+`（Windows 仅随包分发 `easytier-core.exe`、`easytier-cli.exe`、`wintun.dll`） | 虚拟网卡（TUN）、Noise 加密握手、路由转发、节点重连。 |

> **简化说明**：取消旧版无意义的 `crates/rela-protocol` 与 `crates/rela-manifests` 多 crate 拆分，将桌面原生逻辑收敛于单一 `src-tauri` crate 的清晰模块边界内，避免维护额外的跨 crate 模板代码与自研签名工具链。

### 推荐目录结构

```text
Rela/
├── assets/                          # 品牌 SVG 与应用图标源素材
├── docs/                            # 需求、架构与路线图文档（本目录）
├── resources.json                   # 生产线上网络与实验室资源清单（固定 main 根目录）
├── third-party-licenses/            # EasyTier LGPL-3.0 / GPL-3.0 / Wintun 许可原文
├── THIRD-PARTY-NOTICES.md           # 第三方运行时声明
├── scripts/
│   ├── prepare-easytier.mjs         # 从固定版本的源码构建并校验各平台的 EasyTier 组件
│   ├── package-macos.mjs            # 将桌面应用与系统网络组件打包为 macOS pkg
│   └── package-portable.mjs         # 打包 Portable ZIP 与 SHA-256 校验文件
├── src/                             # React + TypeScript 前端
│   ├── App.tsx                      # 路由/视图切换（引导页 ↔ 主视图 + 弹窗抽屉）
│   ├── state/useRelaState.ts        # 订阅后端事件流 + 调用 IPC 命令
│   ├── services/ipc.ts              # 强类型 Tauri invoke / listen 封装
│   ├── types/protocol.ts            # 与 Rust 1:1 对应的业务模型定义
│   └── views/
│       ├── OnboardingView.tsx       # 首次启动欢迎引导页
│       ├── HomeView.tsx             # 主界面（状态环、3 项指标、资源入口）
│       ├── ResourcesView.tsx        # 实验室资源列表、探测与复制/打开
│       ├── SettingsView.tsx         # 分层设置（常规、凭据、折叠高级、维护）
│       └── DiagnosticsView.tsx      # 真实链路诊断与摘要复制/导出
└── src-tauri/                       # 单一 Rust 原生后端
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── installer/hooks.nsh          # NSIS 升级停服务 + 卸载彻底删服务钩子
    └── src/
        ├── main.rs                  # 入口：拦截 --elevate-deploy / --elevate-uninstall / --minimized
        ├── lib.rs                   # Tauri Builder、单实例、托盘与后台状态机启动
        ├── protocol.rs              # 前后端共享的强类型 DTO 与统一 AppError
        ├── paths.rs                 # 安装版 vs 绿色版（portable.txt）路径解析
        ├── commands.rs              # 薄封装 Tauri Commands
        ├── tray.rs                  # 动态托盘图标、Tooltip、连接/断开/资源/退出断连菜单
        ├── config/
        │   ├── mod.rs               # 有效配置合并器（内置兜底 + 线上缓存 + 本地覆盖）
        │   ├── store.rs             # 极简三文件原子存储（settings / credential / cache）
        │   └── sync.rs              # 多源回退拉取 resources.json（镜像源 ↔ GitHub Raw）
        ├── engine/
        │   ├── mod.rs               # EasyTierCore 管理器、状态轮询与 Tauri Event 推送
        │   ├── toml_gen.rs          # Secure Mode TOML 生成与 X25519 公钥推导
        │   ├── cli_rpc.rs           # easytier-cli protobuf JSON 解析与状态真值判定
        │   └── assets.rs            # 按目标平台核验随包组件的 SHA-256
        ├── resources.rs             # 实验室资源并发 TCP 探测与安全打开
        ├── diagnostics.rs           # 5 项真实链路诊断与脱敏摘要生成
        ├── updater.rs               # 基于 GitHub Releases API 的轻量新版检查
        └── platform/
            ├── mod.rs               # 跨平台抽象 Trait（PlatformOps）
            ├── windows/             # Windows SCM、UAC Helper、DPAPI、注册表自启、Wintun 核验、ICMP
            ├── unix/                # 用户授权、服务控制、本机密钥封装与桌面操作
            ├── macos.rs             # LaunchDaemon / Keychain / LaunchAgent / utun
            └── linux.rs             # systemd / Secret Service / XDG / tun
```

---

## 2. 跨平台抽象层（`PlatformOps`）

核心业务模块（`config`、`engine`、`resources`、`diagnostics`）严禁直接依赖 `windows-sys` 等操作系统特定 API，统一通过 `platform::PlatformOps` Trait 调用：

| 抽象能力 | Windows | macOS / Linux |
| --- | --- | --- |
| **凭据安全存储** | Windows DPAPI（`CryptProtectData` / `CryptUnprotectData`，绑定当前用户） | macOS Keychain / Linux Secret Service |
| **引擎服务控制** | Windows SCM `RelaEasyTier`（普通用户授权启停；变更时一次性 UAC Helper 部署） | macOS LaunchDaemon / Linux systemd unit |
| **服务卸载清理** | 停止并删除 `RelaEasyTier` 服务 + 清理 `%ProgramData%\Rela` | 卸载对应系统守护进程与特权目录 |
| **开机自启开关** | 当前用户注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`（无需 UAC） | macOS LaunchAgent / Linux `~/.config/autostart/*.desktop` |
| **虚拟网卡 IP 核验** | Win32 `GetAdaptersAddresses` 核对名称为 `Rela` 的网卡是否持有分配的 IPv4 | `getifaddrs` 核对 `utun` / `Rela` 网卡 |
| **ICMP 延迟探测** | Win32 `IcmpSendEcho`（超时 1.2s） | 系统原生 ping / 非特权 ICMP socket |
| **资源安全打开** | Web 调默认浏览器；NAS 调 `explorer.exe`；SSH 调 Windows Terminal / `cmd` + `ssh.exe` 参数数组 | `open` / `xdg-open` 与终端参数数组 |

macOS 的 pkg 与 Linux 的 deb 安装系统所有的组件。首次连接时，授权助手将本机用户 UID 登记到 launchd 或 systemd 管理的服务中。服务通过 `control.sock` 校验本机对端身份，只接受配置、启停和状态请求。EasyTier 使用独立的 `engine.sock` 供特权进程读取节点状态。桌面应用收到的字段由 Rust 类型限定。配置和部署记录由 root 原子写入，退出会停止引擎，设置中的卸载操作移除系统任务和部署数据。

两个平台使用系统密钥库保存随机的 AES-256-GCM 密钥，`credential.bin` 存放使用独立随机 nonce 加密的网络名和凭据。macOS 核对系统分配的 `utunN` 接口上的地址，Linux 核对 `Rela` 接口上的地址。

---

## 3. 极简本地存储设计（三文件 + 原子写）

彻底淘汰旧版仿 Git 双哈希对象池，本地仅维护 **3 个职责清晰的文件**，写入均采用“同目录临时文件 + `sync_all` + 原子重命名替换”：

### 3.1 目录位置（`paths.rs`）

- **便携模式（Portable）**：当 `Rela.exe` 同级目录存在 `portable.txt` 文件时激活：
  - 配置与缓存：`<exe_dir>\data\config\`
  - 诊断日志：`<exe_dir>\data\logs\`
  - WebView2 缓存：`<exe_dir>\data\webview\`
- **安装模式（Installed）**：使用系统标准用户目录（`%APPDATA%\com.starxy.rela\config`、`%LOCALAPPDATA%\com.starxy.rela\logs`、`%LOCALAPPDATA%\com.starxy.rela\webview`）。
- **受保护系统引擎目录（两种模式共用）**：固定为 `%ProgramData%\Rela\`。

### 3.2 三文件内容契约

1. **`settings.json`**（明文配置，不含任何凭据）：
   ```json
   {
     "schema_version": 1,
     "device_name": "Starxy-PC",
     "launch_at_login": false,
     "auto_connect": false,
     "network_override": null,
     "peers_override": null,
     "private_mode": true,
     "disable_p2p": true,
     "gateway_ip": null,
     "custom_resources_url": null,
     "ignored_release_version": null
   }
   ```
   - `device_name` 初始默认取操作系统主机名经清洗后的 1–64 字符值（回退 `"Rela-PC"`）。
   - `network_override` 与 `peers_override` 为 `null` 时表示跟随线上/内置默认值。

2. **`credential.bin`**（平台安全存储密文）：
   - 解密后为 UTF-8 JSON：`{ "network_name": "lab201", "credential_secret": "<44字符Base64>" }`。
   - **安全规则**：前端永远只能拿到 `has_credential: bool`；保存网络名变更时若与已存 `network_name` 不一致，必须显式传入新凭据或先清除旧凭据；若跨电脑/换 Windows 用户导致 DPAPI 无法解密，明确返回 `credential_unreadable` 状态并引导用户重新粘贴凭据。

3. **`resources.cache.json`**（线上清单缓存）：
   - 存放最近一次校验通过的 `resources.json` 对象，附加本地元数据 `etag: Option<String>`、`synced_at: String`（RFC 3339）与 `source_url: String`。

---

## 4. 线上 `resources.json` 规范、多源回退与解耦合并

### 4.1 清单 Schema v1（完全兼容现有根目录 `resources.json`）

```json
{
  "schema_version": 1,
  "version": 1,
  "network": "lab201",
  "peer": ["tcp://47.93.55.228:12010"],
  "resources": [
    {
      "id": "spark",
      "name": "Spark",
      "kind": "ssh",
      "address": "192.168.200.10",
      "port": 22,
      "description": "实验室主 GPU 服务器"
    }
  ]
}
```

严格校验规则（Rust 端使用 `#[serde(deny_unknown_fields)]`）：
- 文件大小 ≤ `512 KiB`；`schema_version == 1`；`version` 仅用于展示，**不要求单调递增**，始终采用固定源返回的最新合法内容。
- `network`：1–128 字符，无首尾空白与控制字符。
- `peer`：1–16 个去重合法节点 URI（`tcp` / `udp` / `quic` / `ws` / `wss`），禁止含用户名、密码、查询参数或片段。
- `resources`：最多 256 项，`id` 唯一；禁止包含 `credential` 或 `availability` 等字段。
  - `ssh`：合法主机名或 IPv4/IPv6 + 必填端口 `1–65535`（禁止命令行注入字符）。
  - `web`：仅允许 `http://` 或 `https://` URL，禁止 URL 内嵌账号密码。
  - `nas`：合法 Windows UNC 路径 `\\host\share[\subpath]`，禁止路径穿越（`..`）、设备路径（`\\?\`）与非法字符。

### 4.2 多源回退拉取策略

客户端内置默认配置源列表（若用户在高级设置填写了 `custom_resources_url` 则插在首位）：
1. 国内镜像源（例如 jsDelivr / 实验室托管镜像或可靠加速源，单源超时 **4 秒**）。
2. 官方直连源：`https://raw.githubusercontent.com/Starxy/Rela/refs/heads/main/resources.json`（超时 **5 秒**）。

拉取流程：
- 限制仅允许 HTTPS 协议与可控重定向次数（≤ 3 次），响应体严格限流 ≤ 512 KiB。
- 支持 `If-None-Match`（ETag）减少重复流量；任一源返回 `200` 且通过 Schema 严格校验后即原子更新 `resources.cache.json` 并停止尝试后续源。
- 全部源失败时保留现有缓存（无缓存则使用编译内置兜底），绝不影响连接。

### 4.3 内置兜底与覆盖解耦合并规则

编译期内置离线兜底常量：
- `BUILTIN_NETWORK = "lab201"`
- `BUILTIN_PEERS = ["tcp://47.93.55.228:12010"]`

最终生效配置计算规则（**实现节点覆盖与资源同步解耦的关键**）：

```text
effective_network   = settings.network_override ?? cache.network ?? BUILTIN_NETWORK
effective_peers     = settings.peers_override   ?? cache.peer    ?? BUILTIN_PEERS
effective_resources = if effective_network == (cache.network ?? BUILTIN_NETWORK)
                        then cache.resources (无缓存为空列表)
                        else []  // 接入其他独立网络时不混淆展示 lab201 专属资源
```

- 启动与手动同步时，**无论 `settings.peers_override` 是否设置，均正常后台拉取最新 `resources.json`** 更新 `resources.cache.json`。
- 用户仅自定义备用节点时，既保留自己的备用节点，又能持续收到管理员新发布的实验室资源。

---

## 5. EasyTier `v2.7.1+` 集成与轻量化服务生命周期

### 5.1 随包资产清单与校验

构建前由 `scripts/prepare-easytier.mjs` 从官方 GitHub Releases 下载指定版本归档（首期锁定 **`v2.7.1`**，`easytier-windows-x86_64-v2.7.1.zip`，SHA-256 强校验），**仅提取以下 3 个文件**放入打包资源目录，并生成内嵌 SHA-256 校验清单：

- `easytier-core.exe`
- `easytier-cli.exe`
- `wintun.dll`

v0.2.0 的构建校验发现，上游归档的 Core 和 CLI 均静态导入 `Packet.dll`。发行包从同一官方标签及锁文件编译这两个程序，保留默认功能中的全部项目，仅关闭 `faketcp`。Wintun 使用已校验官方归档内的原件。所选功能、来源与摘要记录在 `scripts/engine-source.json`，构建后检查 PE 导入、版本和三个组件的 SHA-256。

### 5.2 生成的 `core.toml` 规范

```toml
instance_name = "rela"
instance_id = "5f9e7c9b-747a-47e5-b62b-3c2b607c312e"
hostname = "<device_name>"
dhcp = true
listeners = []

[network_identity]
network_name = "<effective_network>"

[secure_mode]
enabled = true
local_private_key = "<credential_secret>"
local_public_key = "<x25519_derived_public_key>"

[flags]
private_mode = true
disable_p2p = true
dev_name = "Rela"

[[peer]]
uri = "tcp://47.93.55.228:12010"
```

- `local_public_key` 由 `x25519-dalek` 从 32 字节 `credential_secret` 推导得出；严禁写入 `network_secret`。

### 5.3 轻量化 Windows 服务控制与免重复 UAC 机制

```mermaid
sequenceDiagram
    participant UI as "Rela GUI (普通用户权限)"
    participant Meta as "ProgramData/Rela/deployed.json (只读)"
    participant Helper as "Rela.exe --elevate-deploy (一次性 UAC)"
    participant SCM as "Windows SCM (RelaEasyTier)"
    participant Core as "EasyTier Core（本机动态管理端口）"

    UI->>Meta: 比对目标 core_sha256 + config_sha256 + 当前用户 SID
    alt 全部匹配且服务已注册
        UI->>SCM: 普通权限直接 StartService / StopService (0 次 UAC)
    else 首次连接 / 引擎升级 / 配置有变化
        UI->>Helper: 写入临时 DPAPI 加密请求并触发一次性 UAC
        Helper->>SCM: 停止旧服务 → 替换 engine 与 core.toml → 安装服务 (--core-args)
        Helper->>SCM: 授予发起用户 SID SERVICE_START | SERVICE_STOP | QUERY_STATUS
        Helper->>Meta: 写入最新 deployed.json (管理员可写，普通用户只读)
        Helper->>SCM: 启动服务并退出
    end
    UI->>Core: easytier-cli --instance-name rela --output json 查询状态
```

**受保护目录 `%ProgramData%\Rela\` 布局**（彻底摒弃旧版 800 行双目录事务日志与 SCM 描述塞 JSON 的做法）：
- `engine\`（`SYSTEM` & `Administrators` 写，`Users` 只读执行）：`easytier-core.exe`、`easytier-cli.exe`、`wintun.dll`。
- `core.toml`（仅 `SYSTEM` & `Administrators` 可读写，普通用户不可读，保护 `local_private_key`）。
- `core.rpc` 由引擎在成功监听后写入，内容为当前 PID 和管理端口，普通用户只读。引擎退出时 Windows 自动删除该文件。
- `deployed.json`（`SYSTEM` & `Administrators` 写，`Users` 只读）：记录 `engine_version`、`engine_sha256`、`config_sha256`（由不含明文泄露风险的规范化 TOML 字节计算 SHA-256）与 `authorized_user_sid`。

**核心服务行为细节**：
1. **服务注册命令**（严格使用 `v2.7` CLI 的 `--core-args`）：
   ```text
   easytier-cli.exe service --name RelaEasyTier install
     --display-name "Rela Network"
     --description "Rela laboratory virtual network engine"
     --disable-autostart true
     --disable-restart-on-failure true
     --core-path "C:\ProgramData\Rela\engine\easytier-core.exe"
     --service-work-dir "C:\ProgramData\Rela\engine"
     --core-args --disable-env-parsing --config-file "C:\ProgramData\Rela\core.toml" --rpc-portal 127.0.0.1:35888+ --rpc-portal-whitelist 127.0.0.1/32 --no-listener
   ```
2. **退出自动断连**：用户在托盘点击“退出 Rela”时，后端在进程退出前同步调用普通权限 `StopService` 停止 `RelaEasyTier`（最长等待 5 秒），若本机服务已停止或未安装则直接退出，全程 0 次 UAC。
3. **开机自启与启动后自动连接**：
   - `launch_at_login` 开启时，写入当前用户注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Rela = "\"<Rela.exe>\" --minimized"`（免 UAC）。
   - 启动参数含 `--minimized` 时，主窗口保持隐藏仅驻留系统托盘。
   - 若同时开启 `auto_connect`、本地有有效凭据且 `deployed.json` 校验通过（即免 UAC 可直接启动），后端自动触发连接并更新托盘状态；若配置或引擎变化需要 UAC，则托盘展示轻量待授权提示而不强行在开机时弹出刺眼的 UAC 窗口。
4. **一键卸载本机网络服务（绿色版友好）与 NSIS 自动卸载**：
   - 应用内触发 `Rela.exe --elevate-uninstall`（或由 NSIS 卸载钩子 `un.onInit` / `Uninstall` 段直接调用同一清理逻辑）：停止运行中的 Rela 进程 → 停止并删除 `RelaEasyTier` 服务 → 校验无重解析点后删除 `%ProgramData%\Rela` → 清理当前用户 `Run\Rela` 自启项。

### 5.4 CLI RPC 状态解析与健康判定

Windows 后端核对 `core.rpc` 中的 PID、SCM 返回的服务 PID 和 Windows TCP 监听端口的所有者，再向该端口发起查询。`easytier-cli.exe --rpc-portal 127.0.0.1:<实际端口> --instance-name rela --output json` 查询 `node`、`connector` 和 `route`。每次调用的超时为 3 秒，输出上限为 512 KiB，子进程使用 `CREATE_NO_WINDOW`。

- **状态真值判定**（严守 `v2.7` protobuf JSON 规则）：
  - `connected = service_running && inst_id_matches && any_connector_connected && ipv4_assigned && os_tun_has_ipv4`
  - 当 `service_running` 但尚未满足其余条件时，精确输出子阶段：`ConnectingPeer` / `AcquiringIp` / `WaitingTun`，前端据此展示清晰的实时等待原因。
- **路由与延迟计算**：
  - 过滤 `path_len == 0` 的本机路由。
  - 若配置 `gateway_ip`：查匹配该 IP 或其 `proxy_cidrs` 的路由确定 `direct` / `relay`，对 `gateway_ip` 发 ICMP 探测得真实 `latency_ms`。
  - 若未配置 `gateway_ip`：从远端节点路由优选最小 `path_len`、其次最低有效 `next_hop_lat` 的目标；若为直连（`path_len == 1`）且 `next_hop_lat > 0.0` 则取该值，否则对该目标发 ICMP 实测 RTT；严禁将 OSPF 代价 `path_latency` 显示为延迟。

---

## 6. 前后端 IPC 契约与实时事件流

### 6.1 后端主动事件推送（取代旧版前端高频盲轮询）

- 后端统一管理单一状态轮询循环：
  - 连接/断开过渡阶段（`Starting` / `Connecting` / `Stopping`）：每 **800 ms** 探测一次并推送。
  - 稳定已连接态：每 **5 s** 探测一次；若关键字段变化立即推送。
  - 已停止态：停止高频轮询，仅响应用户动作或窗口聚焦事件。
- 通过 Tauri Event **`rela://state-changed`** 将最新 `AppSnapshot`（含 `connection_status`、`sync_status`、`resources`）同时驱动 React UI 与系统托盘图标/菜单，保证主窗口与托盘状态 100% 同步。

### 6.2 Tauri Commands 列表

| Command | 入参 | 返回值 / 行为 |
| --- | --- | --- |
| `get_app_snapshot` | 无 | `AppSnapshot`（首次加载一次性拉取完整状态、配置视图、资源与版本） |
| `connect` | 无 | 发起连接（按需一次性 UAC 部署，否则零 UAC 启动） |
| `disconnect` | 无 | 停止 `RelaEasyTier` 服务断开连接 |
| `reconnect` | 无 | 应用最新配置重新连接 |
| `complete_onboarding` | `{ credential, device_name?, network_override?, peers_override? }` | 引导页一步校验保存并立即触发连接 |
| `get_settings` | 无 | `SettingsView`（含本机设置、线上默认值对比、是否覆盖、`has_credential`） |
| `save_settings` | `{ update: SettingsUpdate }` | 校验并原子保存（处理开机自启注册表、凭据更新/清除及网络名绑定校验） |
| `restore_default_peers` | 无 | 清除 `peers_override` / `network_override`，恢复跟随线上默认线路 |
| `sync_remote_config` | 无 | 手动触发多源回退拉取最新 `resources.json` |
| `probe_resources` | 无 | 手动触发实验室资源 TCP 端口并发探测 |
| `open_resource` | `{ id: String }` | 仅接受清单 ID，校验已连接后通过参数数组安全打开 |
| `run_diagnostics` | 无 | 执行 5 项真实链路检查并返回 `DiagnosticReport` |
| `export_diagnostics` | 无 | 导出脱敏 JSON 报告到日志目录并返回保存路径 |
| `check_update` | 无 | 通过 GitHub Releases API（带镜像回退）检查新版本 |
| `ignore_update` | `{ version: String }` | 持久化忽略指定版本提醒 |
| `open_release_page` | `{ version: String }` | 在系统浏览器打开固定仓库对应版本的 Release 页 |
| `uninstall_service` | 无 | 触发一次 UAC 停止并彻底卸载 `RelaEasyTier` 服务、引擎目录及自启项 |

### 6.3 统一错误模型

所有失败的 Tauri Command 统一返回 `{ "code": "<snake_case>", "message": "<面向用户的友好中文说明>" }`，严禁将未清洗的底层 CLI 输出或包含凭据的字符串返回前端。典型错误码：`invalid_credential`、`credential_unreadable`、`invalid_config`、`permission_cancelled`、`service_conflict`、`engine_integrity_failed`、`not_connected`。

---

## 7. 安全与隐私边界

1. **前端零高危权限**：Tauri Capability 仅开放应用自定义业务命令与剪贴板写入（用于复制 IP / 地址 / 诊断摘要），严禁开放任意 shell、任意文件系统读写或任意 URL 打开权限；CSP 禁止加载任何远程脚本或框架。
2. **凭据零泄漏防线**：
   - `credential_secret` 在内存中封装为不实现 `Debug` 的新类型，绝不写入普通日志、错误文案、命令行参数或诊断导出文件。
   - 用户目录仅以当前用户 DPAPI 加密形式存盘；服务目录 `core.toml` 严格设置 Windows ACL 仅允许 `SYSTEM` 与 `Administrators` 访问。
3. **本机服务隔离**：
   - 启停或移除 `RelaEasyTier` 前，校验服务名、程序路径、配置路径和完整参数。升级兼容 `%ProgramData%\Rela\engine-v2\easytier-core.exe` 和 `engine\easytier-core.exe` 的旧版固定端口注册，用户点击连接并授权后迁移。
   - `127.0.0.1:35888+` 是 Rela 随包引擎支持的写法。每次启动时，引擎从 `35888` 开始实际绑定，遇到端口占用或系统保留就递增，直到成功监听。服务始终使用 `--rpc-portal-whitelist 127.0.0.1/32` 与 `--no-listener`。
4. **单实例保护**：接入 `tauri-plugin-single-instance`，防止用户重复打开多个 Rela 窗口互相争抢状态与服务控制；二次点击快捷方式时自动唤醒已有主窗口。
