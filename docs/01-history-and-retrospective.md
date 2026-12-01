# 01 · 历史版本走查复盘与避坑指南

> 本文档完整记录对 Rela 历史 16 次提交（`4d17032` → `d4a8184`）、旧版前后端代码及 11 份碎片文档的走查结论，以及 EasyTier 上游版本演进与踩坑细节，旨在为**从零重构**提供明确的技术备忘与反模式红线。

---

## 1. 历史演进脉络（`4d17032` → `d4a8184`）

旧版 Rela 在 2026-09-28 至 2026-10-06 期间经历了五次剧烈的架构与范围转向，导致代码高度堆砌且体验偏离初衷：

| 阶段 | 代表提交 | 当时决策与实现 | 遗留问题与后果 |
| --- | --- | --- | --- |
| 1. 极简愿景雏形 | `4d17032` | 提出“零组网概念暴露”定位，规划 `rela-agent` 后台服务 + 邀请码注册 + Config Server | 仅实现静态演示前端，服务端与 Agent 成本过高 |
| 2. 直管服务 + 共享密码 | `d4d85ed` → `a825421` | 砍掉 `rela-agent` 与后端，改由 Tauri 直管 Windows 服务 `RelaEasyTier`，集成 EasyTier `v2.6.4` 与共享 `network_secret`；加入托盘隐藏和绿色版 ZIP | 为方便调试将 `network_name`、`peers`、`private_mode`、`disable_p2p` 全量暴露在设置首页；共享密码缺乏单设备撤销能力 |
| 3. 切换 Credential + 临时构建 | `74aa49c` | 放弃共享主密码，切换为管理员签发的 Secure Mode `credential`；因 `v2.6.4` 存在 TOML 凭据加载缺陷，被迫锁定 GitHub Actions 临时构建 `2.7.0-0a783c8e` | 临时构建需登录 `gh` CLI 下载且 90 天过期（`2026-12-21`）；同期无差别打包 Npcap `Packet.dll` 与 `WinDivert64.sys`，埋下公开发布授权隐患 |
| 4. 过度工程化膨胀 | `62d551a` | 单次提交新增 **22,958 行 / 121 文件**：自研 Ed25519 签名 crate（`rela-manifests`）、仿 Git 双哈希不可变配置库（`ConfigStore`）、NSIS/Portable 应用内自动更新器、`engine`→`engine-v2` 800 行两阶段崩溃事务日志 | 维护复杂度爆炸，客户端逻辑远超“轻量实验室入口”的合理边界 |
| 5. 半途裁减与打补丁 | `08d4d19` → `d4a8184` | 删除 1.46 万行自动更新器，改用手动跳转 GitHub 下载；资源清单改为根目录普通 JSON；往 Windows SCM 服务描述塞入 JSON 元数据并手写 1,100 行裸 Win32 SDDL 控制免重复 UAC | 残留 `rela-manifests`、未发布过的 `software/stable.json` 请求（404）、旧密码/旧签名缓存/旧 `engine` 目录兼容代码；文档裂变为 11 份互相补丁的说明；真实 Windows 服务/TUN 始终未完成实机闭环 |

---

## 2. EasyTier 历史缺陷与 `v2.7.1+` 技术要点备忘

旧版排查中沉淀了极具价值的 EasyTier 底层兼容性事实，重写时直接以官方 **`v2.7.1`**（或更新的稳定版）为基线，同时必须严格保留对 `v2.7` CLI / RPC 协议行为的正确处理。

### 2.1 曾遭遇的 `v2.6.4` 缺陷（已由上游修复）

1. **客户端 TOML `credential` 身份丢失（上游 Issue #2489）**：
   - `v2.6.4` 的 `TomlConfigLoader::new_from_str` 总是调用 `NetworkIdentity::new` 并将空密码补为空字符串，而非在开启 `[secure_mode]` 且无 `network_secret` 时调用 `NetworkIdentity::new_credential`，导致以 `--config-file core.toml` 启动时握手报错 `invalid proof and unknown credential`（尽管命令行 `--credential` 可用，但明文凭据绝不允许出现在进程命令行参数中）。
2. **服务端 Secure Mode 密钥未自动初始化**：
   - `v2.6.4` 管理节点若仅在 TOML 写入 `[secure_mode] enabled = true` 而未显式配置密钥对、且启动命令未附带 `--secure-mode` 参数，会因未生成本地私钥而报 `local private key is not set`。
   - **运维备忘**：若实验室管理节点已升级至 `v2.7.x` 或已在服务端受保护 TOML 中持久化有效 Secure Mode 密钥对，则不再受此问题影响。

### 2.2 上游最新正式发行版状态（新基线）

截至 2026-12，EasyTier 官方 GitHub Releases 已正式发布 **`v2.7.0`**（2026-10-06）与 **`v2.7.1`**（2026-11-16）：

- **官方永久资产（无需 `gh` 认证，不会过期）**：
  - 下载地址：`https://github.com/EasyTier/EasyTier/releases/download/v2.7.1/easytier-windows-x86_64-v2.7.1.zip`
  - 归档 SHA-256：`6279ce18906f345345780b2f0c507125fcae861a54c45cc62efe58d5312de46b`
  - 同时提供 macOS（`aarch64` / `x86_64`）与 Linux（`x86_64`）同名规则归档，便于后续跨平台扩展。
- **关键修复收益**：
  - 完整包含客户端 TOML `credential` 身份加载与附加 CLI 参数合并修复（#2489、#2515、#2562）。
  - 修复 Windows 虚拟网卡重启与名称复用问题（#2773）以及开机无网络时的 TUN 启动问题（#2500、#2579）。
  - 改进 NAT 打洞、中继故障切换与 QUIC 协议稳定性。
- **二进制分发裁剪结论**：
  - Rela 仅使用标准 TUN 虚拟网卡组网模式，Windows x64 只需随包提取 3 个文件：**`easytier-core.exe`、`easytier-cli.exe`、`wintun.dll`**。
  - **不再打包 `Packet.dll`（Npcap 1.79 商业受限许可）与 `WinDivert64.sys`**，一举解决旧版公开发布的法律授权卡点并显著缩减包体积。

### 2.3 重写时必须遵守的 EasyTier `v2.7` CLI / RPC 契约

在旧版隔离测试与实网测试中验证过的 `v2.7` CLI 细节，重写时切勿遗漏：

| 交互点 | 必须遵守的契约细节 |
| --- | --- |
| **服务安装参数** | `easytier-cli service --name RelaEasyTier install ...` 传递 Core 参数时**必须使用 `--core-args`**；旧版 `--` 分隔符会被 `v2.7` CLI 直接拒绝（退出码 2）。 |
| **`connector --output json`** | `v2.7` CLI 采用 protobuf JSON：默认枚举值 `0`（即 `CONNECTED`）**会被省略不输出**；断开或重连态输出字符串 `"DISCONNECTED"` / `"CONNECTING"`。解析时必须校验非空 `url.url`，仅当 `status` 省略、`0` 或 `"CONNECTED"` 时认定节点已连上，未知值不得误判为已连接。 |
| **`node --output json`** | 尚未分配 DHCP 地址时可能省略 `ipv4_addr` 字段；响应中的 `config` 字段包含明文凭据私钥，**反序列化结构体必须主动丢弃 `config` 字段**，严禁透传至前端或日志。 |
| **`route --output json`** | `path_len == 0` 为本机路由行，计算延迟/连接方式时必须过滤；`path_len == 1` 为直连（`direct`），`path_len > 1` 为中继（`relay`）；`path_latency` 是 OSPF 路由代价而非真实 RTT，直连延迟应读取有限且 `> 0.0` 的 `next_hop_lat`（`0.0` 表示尚无测量样本），中继或配置网关时使用 ICMP 实测 RTT。 |
| **“已连接”真值判定** | 绝不能把“Windows 服务处于 Running”等同于“已连接”。必须同时满足：① `RelaEasyTier` 服务运行且 RPC `inst_id` 匹配；② 至少一个 connector 已连接；③ 已获得有效虚拟 IPv4；④ 操作系统中名称为 `Rela` 的虚拟网卡确实已绑定该 IPv4 地址。 |

---

## 3. 旧版体验痛点与代码反模式清单（重写红线）

在全新架构设计与编码阶段，明确禁止重犯以下 6 类旧版错误：

1. **红线 1 · 无离线兜底与无首次引导**：
   - 旧版移除了构建内置默认线路，首次启动若无法直连 `raw.githubusercontent.com`（国内校园网常态），首页即永久卡死在灰色的“等待获取网络配置”；且无首次引导页，迫使用户自己去设置二级弹窗的工程表单里找 `credential` 输入框。
   - **新规范**：内置 `lab201` 默认线路离线兜底 + 首次启动直达极简欢迎引导页，粘贴一次凭据即可一步保存并连接。
2. **红线 2 · 节点覆盖锁死资源同步**：
   - 旧版只要用户在本地修改了备用节点 `peers`，就会停止整个 `resources.json` 的自动拉取，导致成员再也收不到管理员新增的实验室服务器资源。
   - **新规范**：`peers` 覆盖与 `resources` 目录同步彻底解耦；同时引入国内镜像源与官方源自动回退。
3. **红线 3 · 违反直觉的退出与卸载生命周期**：
   - 旧版点击托盘“退出 Rela”居然不断开 VPN 服务，卸载安装版也不移除 `RelaEasyTier` 系统服务，还要求用户去命令行运行 `.cmd` 手动输入 `REMOVE`；设置页还长期挂着两个灰掉的“开机启动/自动连接”假开关。
   - **新规范**：关闭窗口隐藏到托盘保持连接；点击托盘“退出”默认断开连接并停止服务；安装版卸载自动彻底清理系统服务；绿色版在界面内提供一键卸载系统服务入口；正式实现可用的“开机自启”与“启动后自动连接”。
4. **红线 4 · 过度设计的存储与签名体系**：
   - 旧版为几个几十字节的配置文件造了仿 Git 双哈希对象存储（`ConfigStore`）与自定义 Ed25519 签名 crate（`rela-manifests`），甚至保留了对从未正式发布过的 `network.dat` 和签名缓存的迁移分支。
   - **新规范**：采用 3 个清晰文件（`settings.json`、`credential.bin`、`resources.cache.json`）+ 原子文件替换；版本检查直接对接 GitHub Releases API（带镜像回退），不维护自研签名清单体系，不背负任何 0.1.0 历史文件迁移包袱。
5. **红线 5 · 把服务部署搞成 800 行数据库事务引擎**：
   - 旧版维护了 `engine` / `engine-v2` 双目录、10 阶段崩溃恢复日志，并把 JSON 塞进 Windows SCM 服务描述（Service Description）里传递哈希，代码可读性极差。
   - **新规范**：固定 `%ProgramData%\Rela\engine\`、受保护的 `core.toml` 与普通用户只读的 `deployed.json`；配置和引擎哈希一致时直接普通权限启停服务（零 UAC），变化时执行一次性提权替换，逻辑清晰可控。
6. **红线 6 · 假数据与纯轮询迟滞**：
   - 旧版诊断页硬编码“实验室资源：尚未配置资源目录”，前端每 5 秒盲目并发 4 个 IPC 轮询（包括根本不该高频轮询的软件更新检查），托盘与主窗口状态割裂。
   - **新规范**：诊断 100% 读取真实链路与资源探测结果；后端统一管理状态轮询并通过 Tauri Event 实时推送给前端与系统托盘。
