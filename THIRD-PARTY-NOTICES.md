# 第三方运行时组件与许可说明（Third-Party Notices）

Rela 的 Windows x64 发行包随附 `easytier-core.exe`、`easytier-cli.exe` 和 `wintun.dll`。前两项基于 EasyTier v2.7.1 编译。Rela 的补丁为 Core 增加本机管理端口自动选择，并为 CLI 注册 `RelaEasyTier` 时增加同名服务保护。安装包与绿色包的 `third-party-sources/easytier/` 包含修改源码和补丁。Windows 构建关闭 faketcp 功能，并检查两个程序的 PE 导入表。Wintun 保留官方归档中的原始字节。[Windows 管理接口修改](scripts/easytier-windows)

macOS 与 Linux 安装包随附同一版本的 `easytier-core` 和 `easytier-cli`。构建时在上述源码上应用 Rela 的本机管理接口补丁，通过 Unix 域套接字访问系统网络进程。安装包的 `third-party-sources/easytier/` 包含这项修改的源码及补丁，原始版本的源码归档见下节。[管理接口修改](scripts/easytier) · [构建脚本](scripts/prepare-easytier.mjs)

---

## 1. EasyTier Core 与 CLI（`v2.7.1+` 官方发行版）

- **上游项目与发布页**：https://github.com/EasyTier/EasyTier/releases
- **版权归属**：EasyTier Contributors
- **开源许可**：GNU Lesser General Public License v3.0（LGPL-3.0）
- **随包许可原文**：
  - [third-party-licenses/EasyTier-LGPL-3.0.txt](third-party-licenses/EasyTier-LGPL-3.0.txt)
  - [third-party-licenses/GPL-3.0.txt](third-party-licenses/GPL-3.0.txt)
- **分发与源码义务**：
  - Rela 固定 v2.7.1 对应的上游提交 `0d9c52b169dc2112687ddefcf571cd01d383193c`，保留上游 Cargo.lock。所选功能、源码 SHA-256 和构建命令分别见 `scripts/engine-source.json` 与 `scripts/prepare-easytier.mjs`。[对应源码归档](https://github.com/EasyTier/EasyTier/archive/0d9c52b169dc2112687ddefcf571cd01d383193c.tar.gz)
  - 每次对外发布 Rela 正式 Release 时，须保留本声明与上述许可文本，并在对应 Release 附件或明确链接中提供所打包 EasyTier 精确版本（例如 `v2.7.1`）的对应源码归档，以满足 LGPL-3.0 的相应源码（Corresponding Source）义务。

---

## 2. Wintun（`0.14.1`）

- **上游项目**：https://www.wintun.net/
- **版权归属**：Copyright © 2018–2021 WireGuard LLC（Wintun 为 Jason A. Donenfeld 注册商标）
- **随包许可原文**：[third-party-licenses/Wintun-LICENSE.txt](third-party-licenses/Wintun-LICENSE.txt)
- **说明**：随包分发的 `wintun.dll` 取自 EasyTier 官方 Windows x64 发行归档中的官方签名二进制版本，遵循 Wintun 预编译二进制分发许可（与源码许可独立）。

---

## 3. 合规裁剪说明（不再分发的组件）

与旧版 `0.1.0` 草稿不同，重构后的 Rela 标准 TUN 模式**不再随包分发**以下组件：

- **`Packet.dll`（Npcap）**：Npcap 采用独立的商业受限许可，非 LGPL 开源授权。Rela 仅使用标准 TUN 模式，无需 pcap 链路抓包能力，剔除该文件后可彻底消除公开发布时的授权合规阻碍。
- **`WinDivert64.sys`（WinDivert）**：Rela 不启用依赖 WinDivert 驱动的高级旁路/重定向特性，剔除该驱动可减小安装包体积并降低系统驱动面风险。

---

## 4. 应用层依赖说明

随包附有 Barlow 的 [SIL Open Font License](third-party-licenses/Barlow-OFL.txt)，以及 React、React DOM、Scheduler、Lucide 和 Tauri 前端 API 的[许可证文本](third-party-licenses/Frontend-LICENSES.txt)。应用依赖的精确版本记录在 `package-lock.json` 与 `Cargo.lock` 中。
