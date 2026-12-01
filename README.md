# Rela

**Rela** 是面向实验室成员的极简远程资源接入客户端，基于 **Tauri v2** 与 **EasyTier（`v2.7.1+`）** 构建。

普通成员无需理解任何底层组网概念（Peer、P2P、TUN、路由表等），只需向管理员领取一次 `credential` 连接凭据，即可在宿舍、家中或出差时一键接入实验室网络，稳定访问 GPU 服务器（SSH）、内部 Web 服务与 NAS 存储。

当前实现为 **v0.2.0，面向 Windows 10/11 x64**。安装版适合固定使用的电脑，绿色版使用解压目录下的 `data/` 保存本机数据。实机验收进度见[路线图](docs/04-roadmap-and-acceptance.md)。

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

## 在 Windows x64 上构建

准备 Node.js 22.12 或更高版本、Rust stable MSVC、Visual Studio C++ 构建工具与 Windows SDK、CMake、libclang、7-Zip、curl 和 Windows 自带的 tar。将 `7z` 和 `cmake` 加入 PATH。如果系统未安装 LLVM，可按 CI 配置安装 Python 的 `libclang==18.1.1` 并将 `LIBCLANG_PATH` 指向含 `libclang.dll` 的目录。

```powershell
npm ci
npm run prepare:core
npm run desktop:build
npm run package:portable
npm run verify:packages
```

`artifacts/` 包含安装器、绿色版和两者的 SHA-256 校验文件。绿色版 ZIP 内另有逐文件校验清单。日常开发可使用 `npm run desktop:dev`。本地测试与 CI 使用回环网络、临时目录和平台测试替身，真实服务安装、网卡和登录自启须在独立测试机上验收。

## 仓库结构

```text
Rela/
├── src/                         # React 主窗口
├── src-tauri/                   # Rust 后端、Windows 平台与安装器钩子
├── scripts/                     # 引擎准备、绿色版打包与产物校验
├── .github/workflows/ci.yml     # Windows 自动化验证
├── docs/                        # 重构基线需求、架构、复盘与验收文档
├── assets/                      # 保留的品牌 SVG 与多尺寸应用图标素材
├── third-party-licenses/        # EasyTier LGPL-3.0 / GPL-3.0 / Wintun 许可原文
├── resources.json               # 线上默认网络与实验室资源配置清单
├── THIRD-PARTY-NOTICES.md       # 第三方运行时许可声明
└── README.md                    # 项目总览与文档入口
```
