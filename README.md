<h1 align="center">
  <a href="assets/rela.svg"><img src="docs/assets/rela-banner.svg" width="960" alt="Rela"></a>
</h1>

<p align="center">
  <strong>从校外连接实验室网络。</strong><br>
  在 Windows 上用管理员签发的凭据接入，访问实验室的 GPU 服务器、内部网站和 NAS 共享目录。
</p>

<p align="center">
  <a href="package.json"><img src="https://img.shields.io/badge/version-v0.2.0-4264d4?style=flat-square" alt="Rela 版本 0.2.0"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-344059?style=flat-square" alt="Windows x64">
  <a href="THIRD-PARTY-NOTICES.md"><img src="https://img.shields.io/badge/EasyTier-v2.7.1-486183?style=flat-square" alt="EasyTier v2.7.1"></a>
</p>

<p align="center">
  <a href="#快速开始">快速开始</a> ·
  <a href="#日常使用">日常使用</a> ·
  <a href="#开发与构建">开发与构建</a> ·
  <a href="#文档">文档</a>
</p>

## 快速开始

准备一台 **Windows 10/11 x64** 电脑，并向实验室管理员领取连接凭据（`credential`）。

### 1. 打开 Rela

从发布页下载 Windows x64 安装版或绿色版，按下表启动。两种包也可以从源码构建。[下载 Rela v0.2.0](https://github.com/Starxy/Rela/releases/tag/v0.2.0) · [本地构建步骤](#开发与构建)

| 版本 | 文件 | 启动方式 |
| --- | --- | --- |
| 安装版 | `Rela-0.2.0-windows-x64-setup.exe` | 运行安装程序，然后从 Windows 开始菜单打开 Rela。 |
| 绿色版 | `Rela-0.2.0-windows-x64-portable.zip` | 完整解压，保留同目录的 `portable.txt`，双击 `Rela.exe`。本机配置与日志保存在同级 `data/` 中。 |

### 2. 保存凭据并连接

在欢迎页点击「粘贴」，再点击 **「保存并立即连接」**。首次连接时，在 Windows 授权窗口确认安装网络服务。凭据由 Windows 加密保存在本机，设备名称默认取自当前电脑。

如果暂时取不到线上配置，Rela 会使用上次同步的配置。首次启动时也可以用内置的 `lab201` 线路填写凭据并尝试连接。

<details>
<summary>查看首次连接界面</summary>

<p align="center">
  <img src="docs/assets/onboarding.png" width="320" alt="Rela 欢迎页，显示连接凭据输入框、粘贴按钮和保存并立即连接按钮">
</p>

</details>

### 3. 访问实验室资源

首页显示 **「已连接」** 后，点击「实验室资源」查看管理员配置的服务及其实测可达状态。选择「打开」即可用系统 OpenSSH 连接服务器、用默认浏览器访问网站，或用文件资源管理器打开 NAS。习惯使用自己的 SSH 客户端时，也可以直接复制服务器地址和端口。

## 日常使用

| 想做什么 | 在 Rela 中操作 |
| --- | --- |
| 查看连接情况 | 首页显示实测延迟、直连或中继状态。点击虚拟 IP 即可复制，点击「连接详情」可查看当前节点和探测目标。 |
| 保持后台连接 | 关闭或最小化窗口会收起到系统托盘。要断开并退出，右键托盘图标，选择「退出 Rela」。 |
| 登录 Windows 后自动连接 | 在「设置」中开启「开机自动启动」和「启动后自动连接」。首次部署完成后，接入配置与引擎一致时可免重复授权。 |
| 使用备用节点 | 在「设置」的「高级网络设置」中填写管理员提供的节点。资源列表仍会从线上同步，节点变更在重连后生效。选择「恢复线上默认节点」可切回默认线路。 |
| 排查连接失败 | 打开「连接诊断」检查网络服务、虚拟网卡、节点握手、路由延迟和资源端口。需要管理员协助时，点击「复制诊断摘要」或「导出诊断文件」。报告中不含连接私钥。 |
| 移除客户端 | 安装版从 Windows「已安装的应用」卸载。绿色版先在「设置」中选择「卸载本机网络服务」，完成后退出 Rela 并删除解压目录。 |

## 开发与构建

前端位于 `src/`，使用 React 19、TypeScript 和 Vite。Tauri v2 桌面程序和 Windows 服务控制位于 `src-tauri/`，打包脚本位于 `scripts/`。

在 Windows x64 上准备 Node.js 22.12 或更高版本、Rust stable MSVC、Visual Studio C++ 构建工具及 Windows SDK。引擎构建还需要 CMake、libclang、7-Zip、curl 和 tar。请确保 `cmake` 和 `7z` 在 PATH 中，并将 `LIBCLANG_PATH` 指向含 `libclang.dll` 的目录。CI 使用 Python 的 `libclang==18.1.1`。[Windows CI 配置](.github/workflows/ci.yml)

在项目根目录执行以下命令即可生成并校验两个 Windows 包。

```powershell
npm ci
npm run prepare:core
npm run desktop:build
npm run package:portable
npm run verify:packages
```

构建产物位于 `artifacts/`，包括安装包、绿色版 ZIP 和 `SHA256SUMS.txt`。两个包共用同一套引擎文件。Core 和 CLI 从 EasyTier v2.7.1 官方源码关闭 `faketcp` 后编译，Wintun 来自已校验的官方发行归档。[第三方组件与许可](THIRD-PARTY-NOTICES.md)

日常开发在准备好引擎后运行 `npm run desktop:dev`。运行 `npm test` 验证前端交互，运行 `cargo test --locked` 验证配置存储、服务控制和本地回环网络上的真实双节点握手。v0.2.0 的本地验证结果和待执行的 Windows 实机检查见[验收清单](docs/04-roadmap-and-acceptance.md)。

## 文档

| 想了解什么 | 资料 |
| --- | --- |
| 实验室成员的使用流程与功能范围 | [产品需求](docs/02-product-requirements.md) |
| 凭据如何保存，客户端如何控制服务 | [架构与接口规范](docs/03-architecture-and-specs.md) |
| 管理员维护的默认网络、节点与资源列表 | [线上配置清单](resources.json) |
| 旧版实现的经验与 EasyTier CLI 行为 | [历史复盘](docs/01-history-and-retrospective.md) |
| 工程进度与 Windows 实机验证 | [路线图与验收标准](docs/04-roadmap-and-acceptance.md) |
| 项目标志 | [SVG 图标](assets/rela.svg) · [自适应横幅 SVG](docs/assets/rela-banner.svg) · [浅色横幅 PNG](docs/assets/rela-banner.png) |
