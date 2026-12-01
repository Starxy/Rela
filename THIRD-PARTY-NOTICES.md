# 第三方运行时组件与许可说明（Third-Party Notices）

Rela 桌面客户端的 Windows x64 发行包（NSIS 安装版与 Portable 绿色版）在标准虚拟网卡（TUN）模式下，**仅随包分发**来自 EasyTier 官方正式发行版的 3 个未修改二进制组件：`easytier-core.exe`、`easytier-cli.exe` 与 `wintun.dll`。

---

## 1. EasyTier Core 与 CLI（`v2.7.1+` 官方发行版）

- **上游项目与发布页**：https://github.com/EasyTier/EasyTier/releases
- **版权归属**：EasyTier Contributors
- **开源许可**：GNU Lesser General Public License v3.0（LGPL-3.0）
- **随包许可原文**：
  - [third-party-licenses/EasyTier-LGPL-3.0.txt](third-party-licenses/EasyTier-LGPL-3.0.txt)
  - [third-party-licenses/GPL-3.0.txt](third-party-licenses/GPL-3.0.txt)
- **分发与源码义务**：
  - Rela 不对 EasyTier 源码进行修改，仅按官方发布包的 SHA-256 摘要校验后直接打包使用。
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

Rela 前端（React / TypeScript / Vite）与后端（Tauri v2 / Rust）的直接及传递开源依赖在初始化新工程后分别由锁文件固定，并在首次正式发布前完成完整开源依赖清单与许可证核查。
