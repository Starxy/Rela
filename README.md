# Rela

**Rela** 是面向实验室成员的极简远程资源接入客户端，基于 **Tauri v2** 与 **EasyTier（`v2.7.1+`）** 构建。

普通成员无需理解任何底层组网概念（Peer、P2P、TUN、路由表等），只需向管理员领取一次 `credential` 连接凭据，即可在宿舍、家中或出差时一键接入实验室网络，稳定访问 GPU 服务器（SSH）、内部 Web 服务与 NAS 存储。

> **当前仓库状态**：已完成历史版本走查复盘与旧代码彻底清理，当前处于**从零重构的干净文档基线阶段**（保留品牌图标素材、第三方许可原文与线上生产清单 `resources.json`）。请按下方文档体系与实施路线图（M1 → M5）开始全新工程初始化与实现。

---

## 核心体验目标

- **一步开箱即连**：首次启动直达欢迎引导页，内置 `lab201` 默认线路离线兜底（国内弱网或无法直连 GitHub 时绝不卡死），粘贴 `credential` 即可保存并连接，所有底层网络参数默认折叠隐藏。
- **线上配置多源高可用与解耦**：后台自动在镜像源与 GitHub Raw 官方源间回退拉取最新 `resources.json`；在高级设置自定义备用连接节点时，不再阻断实验室资源列表的自动同步。
- **符合直觉的生命周期**：关闭窗口隐藏至系统托盘保持后台连接；**从托盘点击“退出 Rela”默认自动断开并停止服务**；首次授权后日常连接、断开与可选的**开机自启 / 自动连接**全程免重复 UAC；安装版卸载自动彻底清理系统服务，绿色版界面内支持一键卸载服务。
- **合规精简分发**：首期聚焦 Windows 10/11 x64（提供 NSIS 安装版与 Portable 绿色版），架构层隔离系统接口便于后续扩展 macOS / Linux；基于 EasyTier `v2.7.1+` 官方发行版，仅打包核心 3 文件（`easytier-core.exe`、`easytier-cli.exe`、`wintun.dll`），消除 Npcap 分发授权障碍。

---

## 文档导航

| 文档 | 内容说明 |
| --- | --- |
| [01 · 历史版本走查复盘与避坑指南](docs/01-history-and-retrospective.md) | 历史提交演进复盘、EasyTier `v2.6.4` 缺陷与 `v2.7.1+` CLI/RPC 契约备忘、旧版反模式红线。 |
| [02 · 产品需求文档（PRD）](docs/02-product-requirements.md) | 产品定位、核心用户旅程、首次引导、主页/资源/分层设置/诊断/托盘生命周期需求与非目标边界。 |
| [03 · 技术架构与接口数据规范](docs/03-architecture-and-specs.md) | Tauri v2 单一 crate 架构、跨平台抽象、三文件原子存储、多源配置合并、轻量化 Windows 服务控制与 IPC 契约。 |
| [04 · 从零实施路线图与验收标准](docs/04-roadmap-and-acceptance.md) | M1–M5 分阶段实施计划、编码质量红线与 Windows 实机全链路验收清单。 |
| [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) | EasyTier（LGPL-3.0）与 Wintun 第三方运行时组件及许可合规说明。 |
| [resources.json](resources.json) | 线上生产环境默认网络与实验室资源清单（维护在 `main` 分支根目录）。 |

---

## 当前仓库结构

```text
Rela/
├── docs/                        # 重构基线需求、架构、复盘与验收文档
├── assets/                      # 保留的品牌 SVG 与多尺寸应用图标素材
├── third-party-licenses/        # EasyTier LGPL-3.0 / GPL-3.0 / Wintun 许可原文
├── resources.json               # 线上默认网络与实验室资源配置清单
├── THIRD-PARTY-NOTICES.md       # 第三方运行时许可声明
└── README.md                    # 项目总览与文档入口
```
