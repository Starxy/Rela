# 04 · 从零实施路线图与验收标准

> 本文档定义基于干净仓库基线从零实现 Rela 的分阶段开发计划（M1 → M5）、编码质量红线，以及面向 Windows 10/11 x64 的实机验收矩阵。

---

## 1. 分阶段实施路线图（M1 → M5）

每个里程碑均为可独立编译、可测试验证的完整增量，严格按顺序推进，避免再次出现“未验证核心链路就堆积外围复杂系统”的问题。

```mermaid
flowchart LR
    M1["M1 · 工程脚手架与<br/>配置存储核心"] --> M2["M2 · EasyTier v2.7.1<br/>服务控制与 RPC 状态"]
    M2 --> M3["M3 · 新版 UI、引导页、<br/>托盘与自启闭环"]
    M3 --> M4["M4 · 真实诊断与<br/>轻量版本检查"]
    M4 --> M5["M5 · 双包打包、卸载清理<br/>与 Windows 实机验收"]
```

### M1 · 工程脚手架与配置存储核心
- **目标**：搭好干净、现代的 Tauri v2 + React 19 + TypeScript + Rust 单一 crate 骨架，打通本地配置存储与线上 `resources.json` 多源同步逻辑。
- **关键任务**：
  1. 初始化前端（Vite + React 19 + TypeScript + Vitest + ESLint）与 `src-tauri`（Tauri v2 + `tauri-plugin-single-instance`），接入 `assets/` 中的应用图标并配置 `400 × 580` 紧凑主窗口与严格 CSP。
  2. 实现 `paths.rs`（安装版 vs `portable.txt` 绿色版目录分流）与 `platform/` 跨平台抽象 Trait（首期实现 Windows DPAPI 加密存储与原子文件替换）。
  3. 实现 `config/store.rs`（`settings.json`、`credential.bin`、`resources.cache.json` 三文件存储与校验）和 `config/sync.rs`（国内镜像源 + GitHub Raw 多源短超时回退、ETag 缓存、内置 `lab201` 兜底及“节点覆盖不阻断 `resources` 同步”合并器）。
- **阶段退出门槛**：
  - 单元测试覆盖：离线无缓存兜底、国内镜像失败回退官方源、修改 `peers_override` 后 `resources` 仍能自动更新、修改 `network_override` 强制凭据校验、DPAPI 加解密与防凭据泄漏断言。

### M2 · EasyTier `v2.7.1` 引擎集成与 Windows 服务控制
- **目标**：打通真实 EasyTier `v2.7.1` 资产准备、TOML 配置生成、轻量化 Windows 服务控制与 `v2.7` CLI protobuf JSON 状态解析。
- **关键任务**：
  1. 编写 `scripts/prepare-easytier.mjs`，校验官方 v2.7.1 发行归档和对应源码。v0.2.0 从源码关闭 `faketcp` 编译 Core 和 CLI，复用归档中的 Wintun。校验 PE 导入、版本与文件 SHA-256，只分发 `easytier-core.exe`、`easytier-cli.exe` 和 `wintun.dll`。
  2. 实现 `engine/toml_gen.rs`（Secure Mode `local_private_key` + X25519 公钥推导）与 `engine/cli_rpc.rs`（严格适配 2.7 protobuf JSON 省略 `status=0` 语义、丢弃 `node.config`、正确区分 `next_hop_lat` 与 `path_latency`）。
  3. 实现 `platform/windows/` 与 `platform/unix/` 服务控制：Windows 采用一次性 UAC Helper（`--elevate-deploy`）完成引擎部署、受保护 `core.toml`、`deployed.json`、受限 Named Pipe 只读 RPC（`pipe://rela`）与当前用户 SID 启停授权；日常连接/断开/退出断连在哈希一致时免 UAC 启停；支持 `--elevate-uninstall` 一键卸载服务。macOS/Linux 通过 LaunchDaemon / systemd 受限 Unix 套接字代理实现同等隔离。
  4. 实现后端状态机循环与 `rela://state-changed` 事件推送机制。
- **阶段退出门槛**：
  - 本地隔离 `no_tun` 双节点集成测试通过（验证 TOML 凭据握手成功、错误凭据拒绝、RPC 状态解析正确）；Rust 单元测试覆盖 X25519 RFC 7748 向量、TOML 生成、protobuf JSON 边界解析与 `deployed.json` 比对逻辑。

### M3 · 全新用户界面、首次引导与托盘/自启闭环
- **目标**：落地符合直觉的极简用户界面，打通首次引导、日常连接、资源访问、开机自启与托盘退出断连的完整交互闭环。
- **关键任务**：
  1. 实现 **OnboardingView**（无凭据直达、一键粘贴校验、默认预填系统主机名、折叠高级选项、一步“保存并立即连接”）。
  2. 实现 **HomeView**（5 态开关与实时连接子阶段反馈、已连接点击复制虚拟 IP、3 项精简指标卡、资源入口与连接详情）。
  3. 实现 **ResourcesView**（可取消有界并发 TCP 端口探测、同步清单与重测端口、搜索、复制 SSH 连接说明，以及打开 Web/NAS 和复制地址）。
  4. 实现 **SettingsView**（常规与真实可用的“开机自启 / 启动后自动连接”、接入与凭据、默认折叠的高级网络设置、关于与“卸载本机网络服务”）。
  5. 实现 **tray.rs**（实时动态 Tooltip 与菜单：连接/断开、打开主窗口、实验室资源、退出 Rela 自动停止服务断连）及 `--minimized` 静默自启路径。
- **阶段退出门槛**：
  - 前端组件与状态测试全部通过；本地桌面端可完成“引导粘贴凭据 → 连接 → 隐藏托盘 → 托盘点击退出自动停服务”完整流转。

### M4 · 真实链路诊断与轻量版本更新提示
- **目标**：补齐真实排障与新版本提醒能力，保证无任何假数据或 404 废请求。
- **关键任务**：
  1. 实现 `diagnostics.rs` 的 5 项真实检查（引擎服务、虚拟网卡与 IP、节点连接与凭据、路由与网关延迟、实验室资源端口可达性汇总）与一键“复制诊断摘要 / 导出脱敏 JSON”。
  2. 实现 `updater.rs`：启动时与用户手动点击时查询 `api.github.com/repos/Starxy/Rela/releases/latest`（带镜像回退与超时），比较 SemVer，支持在首页横幅提示新版本、跳转浏览器下载与“忽略此版本”。
- **阶段退出门槛**：
  - 诊断导出严格通过脱敏测试（绝不含 `credential` 或 TOML 原文）；版本比较与忽略逻辑单元测试通过。

### M5 · 双包打包、卸载钩子、CI 与 Windows 实机验收
- **目标**：交付干净可发布的 NSIS 安装包与 Portable 绿色版 ZIP，完成自动化 CI 与真实 Windows 环境的端到端验收。
- **关键任务**：
  1. 编写 `src-tauri/installer/hooks.nsh`：覆盖升级安装前自动关闭运行中的 Rela 并停止服务（保留用户配置）；**卸载时自动停止并删除 `RelaEasyTier` 系统服务、`%ProgramData%\Rela` 目录与自启注册表项**。
  2. 编写 `scripts/package-portable.mjs`：打包干净的 Portable ZIP（含主程序、`portable.txt`、核心 3 个引擎文件、许可文件与 `SHA256SUMS.txt`）。
  3. 配置简洁的 GitHub Actions CI（代码格式、Lint、Clippy、前后端单测、Windows 双包构建与基础完整性校验，绝不将 `Packet.dll` / `WinDivert64.sys` 或敏感配置打入发行包）。
  4. 在独立干净的 Windows 10/11 x64 环境完成下方实机验收矩阵并发布首个正式版本。

---

## 2. 工程质量红线与编码准则

1. **拒绝巨石文件**：单个 Rust 或 TypeScript 源文件保持职责单一，原则上不超过 400 行（平台 FFI 封装可按子域拆分为 `windows/scm.rs`、`windows/dpapi.rs`、`windows/net.rs` 等小模块），禁止重演旧版 1,100 行单文件杂烩。
2. **零警告基线**：前端保持 `eslint` + `tsc --noEmit` 零错误零警告；Rust 保持 `cargo fmt --check` + `cargo clippy -- -D warnings` 零警告。
3. **无假状态、无假开关**：未实现的功能不放在界面上；未探测到的指标一律显示 `—` 或明确中文原因，绝不伪造“已连接”或“可达”。
4. **安全第一的自动化测试**：涉及真实系统服务安装/卸载的端到端验收必须在独立测试机或可还原虚拟机中执行，单元测试严禁修改开发机系统服务、网卡或注册表。

---

### v0.2.0 本地自动化验收记录

- [x] **M1** 临时目录覆盖安装版与绿色版路径、DPAPI 凭据读写、网络绑定、无缓存离线启动、多源回退与 ETag；覆盖节点后仍能更新资源。
- [x] **M2** 打包用 Core 和 CLI 在回环高端口完成 `no_tun` 双节点握手。已签发凭据能取得节点状态与远端路由，随机凭据收到拒绝信号。测试还覆盖 X25519 向量、四项连接判定、延迟来源、服务归属和普通用户的 SCM 权限。
- [x] **M3** 组件测试覆盖引导粘贴、连接中取消、复制 IP、资源搜索与复制。临时存储和平台替身验证自启写入回滚、凭据保护及先停服务再退出。绿色包在含中文与空格的目录启动，真实 WebView2 在离线环境显示 400 × 580 引导页；已核对明暗主界面、详情与设置入口。
- [x] **M4** 在同一绿色包内运行五项诊断并导出到同级 `data/logs`。测试核对屏幕、摘要和导出文件的对应关系及敏感字段排除，覆盖稳定版比较、镜像回退、暂无公开版本和忽略记录持久化。
- [x] **M5** 本地通过格式检查、Clippy、Rust 测试、ESLint、TypeScript、Vitest 和生产构建。对实际 NSIS 与 ZIP 逐文件核验，两包共享同一套引擎字节，ZIP 内外 SHA-256 清单通过。对应 Windows CI 配置见 [ci.yml](../.github/workflows/ci.yml)。

### v0.3.3 演进与加固记录

- **Windows 只读 Named Pipe RPC 与 Unix 升级安全**：Windows 引擎默认改用受 ACL 保护的只读 Named Pipe（`pipe://rela`，隐藏 `node.config`）；Unix 服务单位改为结构化归属校验并自动迁移旧版单元，修复卸载清理与进程退出路径。
- **配置与状态韧性**：补齐来源感知的清单防降级逻辑（防止镜像缓存覆盖新版内置或官方源清单）、损坏/新版 `settings.json` 自动备份回退、锁定系统密钥库聚焦/手动重载恢复、可取消且去重的并发端口探测，以及全量阻塞命令异步化。
- **前端表单与交互**：修复网络名编辑、网关 IPv4 与自定义源校验、`restore_default_peers` 保留自定义网络、独立 `syncing` 与诊断 `level` 枚举字段，以及无跳动提示条和跨平台字体回退。

## 3. Windows 实机验收矩阵（交付门槛）

正式发布前，须在独立干净的 Windows 10/11 x64 机器上逐项通过以下验收：

建议用可还原的虚拟机，准备一份管理员签发的测试凭据，记下原有 EasyTier 服务与网络接口。先按 A、B 验证安装版的首连授权、无效凭据、取消授权及资源访问。连接后使用 `Get-NetIPAddress -InterfaceAlias Rela -AddressFamily IPv4` 对照首页 IP。

按 C 分别验证日常重连、托盘退出和重新登录，使用 `Get-Service -Name RelaEasyTier` 观察服务状态。覆盖安装前记录配置与加密凭据的文件哈希，更新后核对保留情况。卸载后核对服务、ProgramData 引擎目录和当前用户的登录自启值。还原快照后再测试绿色版的应用内卸载及与原生 EasyTier 共存。

### A. 首次引导与弱网韧性
- [ ] 在断网或屏蔽 `raw.githubusercontent.com` 的环境下首次打开安装版/绿色版，能够立即进入欢迎引导页（内置 `lab201` 默认线路），不卡死在“等待获取网络配置”。
- [ ] 在引导页粘贴无效格式字符串时即时提示格式错误且不回显原文；粘贴有效 `credential` 点击“保存并立即连接”，触发 1 次 UAC 后成功接入并自动进入主界面。
- [ ] 在国内常规校园网/家庭宽带环境下，多源同步能够成功拉取最新 `resources.json` 并展示实验室资源列表。

### B. 连接真值、节点覆盖与资源访问
- [ ] 连接过程中首页实时展示阶段文案，且等待期间随时可点击取消并停止服务。
- [ ] 连接成功后，系统确实创建名称为 `Rela` 的 Wintun 虚拟网卡并绑定显示的虚拟 IPv4；点击虚拟 IP 可成功复制。
- [ ] 错误凭据、不可达节点、取消 UAC 授权均明确提示失败原因，绝不误报“已连接”。
- [ ] 在高级设置自定义备用节点后，点击同步或重启应用，**线上最新 `resources` 实验室资源列表依然正常更新**，且本地备用节点不被覆盖；点击“恢复线上默认节点”可一键还原。
- [ ] 连接成功后实验室资源自动完成真实 TCP 端口探测。点击 SSH 卡片能复制对应的主机、端口、账号说明和命令，Web 和 NAS 可打开或复制地址。

### C. 免重复 UAC、托盘、开机自启与退出/卸载生命周期
- [ ] 首次授权完成后，同一 Windows 用户的日常“断开 → 连接 → 重连”全程 **0 次 UAC 弹窗**。
- [ ] 点击主窗口右上角 `×` 或最小化后隐藏至托盘，后台连接持续保持，托盘 Tooltip 与菜单状态实时同步。
- [ ] 在托盘右键点击 **“退出 Rela”** 后，`RelaEasyTier` 服务自动停止、虚拟网卡断开、GUI 进程干净退出（0 次 UAC）。
- [ ] 开启“开机自动启动”与“启动后自动连接”并重启登录 Windows：Rela 静默驻留托盘并免 UAC 自动连回实验室网络。
- [ ] **安装版覆盖升级**：新版安装包自动停止旧进程与服务、顺利完成替换，原有配置与凭据完整保留。
- [ ] **安装版系统卸载**：通过 Windows“已安装的应用”卸载后，`RelaEasyTier` 服务、`%ProgramData%\Rela` 目录与开机自启注册表项全部被彻底清除，无僵尸服务残留。
- [ ] **绿色版生命周期**：在含中文和空格的路径解压运行，全部用户数据严格落在同级 `data/` 目录；在设置页点击“卸载本机网络服务”并确认 UAC 后，系统服务与引擎目录被彻底清理。
- [ ] 本机若同时存在用户自行安装的原生 EasyTier 客户端/服务，Rela 的连接、断开与卸载均不对其造成任何干扰。

### D. 诊断、更新提示与分发合规
- [ ] 连接诊断 5 项均反映真实状态；复制或导出的诊断摘要中完全不包含 `credential` 私钥或 TOML 原文。
- [ ] 版本检查可正确识别 GitHub Release 更高版本并打开对应发布页，“忽略此版本”重启后生效。
- [x] v0.2.0 本地生产安装包与绿色版 ZIP 的引擎目录均仅含 `easytier-core.exe`、`easytier-cli.exe`、`wintun.dll`，对应许可文件齐全。实际归档清单与来源文件的逐字节校验通过，未混入 `Packet.dll`、`WinDivert64.sys`、凭据或本地配置文件。
