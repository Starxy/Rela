<h1 align="center">
  <a href="assets/rela.svg"><img src="docs/assets/rela-banner.svg" width="960" alt="Rela"></a>
</h1>

<p align="center">
  <strong>从校外连接实验室网络。</strong><br>
  在 Windows、macOS 或 Linux 桌面上用管理员签发的凭据接入，访问实验室的 GPU 服务器、内部网站和 NAS 共享目录。
</p>

<p align="center">
  <a href="https://github.com/Starxy/Rela/releases/tag/v0.3.5"><img src="https://img.shields.io/badge/version-v0.3.5-4264d4?style=flat-square" alt="Rela 版本 0.3.5"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-344059?style=flat-square" alt="Windows、macOS 和 Linux">
  <a href="THIRD-PARTY-NOTICES.md"><img src="https://img.shields.io/badge/EasyTier-v2.7.1-486183?style=flat-square" alt="EasyTier v2.7.1"></a>
</p>

<p align="center">
  <a href="#快速开始">快速开始</a> ·
  <a href="#日常使用">日常使用</a> ·
  <a href="#开发与构建">开发与构建</a> ·
  <a href="#文档">文档</a>
</p>

## 快速开始

向实验室管理员领取连接凭据（`credential`），选择与操作系统和处理器架构相符的安装包。

### 1. 打开 Rela

v0.3.5 发布页提供 Windows、macOS 和 Linux 的安装包、Windows 绿色版及 SHA-256 校验清单。[下载 Rela v0.3.5](https://github.com/Starxy/Rela/releases/tag/v0.3.5)

| 版本 | 文件 | 启动方式 |
| --- | --- | --- |
| Windows 10/11 x64 安装版 | `Rela-0.3.5-windows-x64-setup.exe` | 运行安装程序，然后从开始菜单打开 Rela。 |
| Windows 10/11 x64 绿色版 | `Rela-0.3.5-windows-x64-portable.zip` | 完整解压，保留同目录的 `portable.txt`，双击 `Rela.exe`。本机配置与日志保存在同级 `data/` 中。 |
| macOS | `Rela-0.3.5-macos-arm64.pkg` 或 `Rela-0.3.5-macos-x86_64.pkg` | Apple 芯片选 arm64，Intel 选 x86_64。安装后从「应用程序」打开 Rela。安装包尚未使用 Developer ID 签名，也未经 Apple 公证。 |
| Linux | `Rela_0.3.5_amd64.deb` 或 `Rela_0.3.5_arm64.deb` | 在使用 systemd 的 Ubuntu 24.04 桌面上用 `sudo apt install ./文件名.deb` 安装，再从应用菜单打开。图形会话需要可用的 Secret Service 和 polkit 授权代理。 |

### 2. 保存凭据并连接

在欢迎页点击「粘贴」，再点击 **「保存并立即连接」**。首次连接时，在系统授权窗口确认安装网络服务。Windows 使用 DPAPI 保护凭据，macOS 和 Linux 分别使用钥匙串和 Secret Service 保护本机加密密钥。设备名称默认取自当前电脑。

如果暂时取不到线上配置，Rela 会使用上次同步的配置。首次启动时也可以用内置的 `lab201` 线路填写凭据并尝试连接。

<details>
<summary>查看首次连接界面</summary>

<p align="center">
  <img src="docs/assets/onboarding.png" width="320" alt="Rela 欢迎页，显示连接凭据输入框、粘贴按钮和保存并立即连接按钮">
</p>

</details>

### 3. 访问实验室资源

首页显示 **「已连接」** 后，点击「实验室资源」查看服务及其实测可达状态。点击 Spark 或 H800 卡片即可复制主机、端口、登录账号说明和 SSH 示例命令。把命令中的 `USERNAME` 换成自己在目标服务器上的用户名，即可从终端连接。两台机器共用 Spark 的实验室网络地址 `192.168.200.10`，端口 `22` 登录 Spark，端口 `42022` 经 Spark 转发到 H800。Web 和 NAS 资源可选择「打开」或复制地址。

## 日常使用

| 想做什么 | 在 Rela 中操作 |
| --- | --- |
| 查看连接情况 | 首页显示实测延迟、直连或中继状态以及实验室跳板在线状态。点击虚拟 IP 即可复制，点击「连接详情」可查看当前节点、实验室跳板和探测目标。 |
| 更新资源或检测端口 | 打开「实验室资源」并点击「同步清单」获取最新目录。连接到对应网络后，各项会显示 TCP 连接结果，可点击「重测端口」再测一次。 |
| 保持后台连接 | 关闭或最小化窗口会收起到系统托盘。要断开并退出，右键托盘图标，选择「退出 Rela」。 |
| 登录后自动连接 | 在「设置」中开启「开机自动启动」和「启动后自动连接」。首次部署完成后，接入配置与引擎一致时可免重复授权。 |
| 与已有 EasyTier 服务共用一台 Windows 电脑 | 保持已有服务运行，直接连接 Rela。Rela 通过独立的本机私有命名管道（`pipe://rela`）与自己的 `RelaEasyTier` 服务通信，不占用本机 TCP 管理端口，启停操作也只作用于它自己的服务。 |
| 使用备用节点 | 在「设置」的「高级网络设置」中填写管理员提供的节点。资源列表仍会从线上同步，节点变更在重连后生效。选择「恢复线上默认节点」可切回默认线路。 |
| 排查连接失败 | 打开「连接诊断」检查网络服务、虚拟网卡、节点握手、路由延迟和资源端口。需要管理员协助时，点击「复制诊断摘要」或「导出诊断文件」。报告中不含连接私钥。 |
| 移除客户端 | 安装版从 Windows「已安装的应用」卸载。绿色版先在「设置」中选择「卸载本机网络服务」，完成后退出 Rela 并删除解压目录。 |
| 移除 macOS 或 Linux 客户端 | 先在「设置」中选择「卸载本机网络服务」，再退出 Rela。Linux 使用 `sudo apt remove rela`。macOS 可移除 `/Applications/Rela.app` 和安装包专用的 `/Library/PrivilegedHelperTools/com.starxy.rela.network` 目录。 |

## 开发与构建

前端位于 `src/`，使用 React 19、TypeScript 和 Vite。Tauri v2 桌面程序和各平台的服务控制位于 `src-tauri/`，打包脚本位于 `scripts/`。

### Windows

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

### macOS 和 Linux

在目标系统和架构上准备 Rust stable（rustup）、Node.js 22.12+、CMake、libclang、curl、tar、unzip 和 patch。macOS 需要 Xcode Command Line Tools。Linux 还需要 C/C++ 工具链、mold、pkg-config、WebKitGTK 4.1、AppIndicator 和 D-Bus 开发库。CI 中列出了 Ubuntu 的安装命令。[原生构建流程](.github/workflows/unix.yml)

```sh
npm ci
npm run prepare:core
npm run desktop:build
```

Linux 的安装包位于 `target/release/bundle/deb/`。macOS 的 pkg 位于 `artifacts/`，包含桌面应用和系统网络组件。开发时运行 `npm run desktop:dev`。在新平台测试实际连接前，请先安装同一份引擎构建生成的系统组件。

运行 `npm test` 验证前端交互，运行 `cargo test --locked` 验证配置存储、服务控制和本地双节点握手。macOS 和 Linux 的凭据测试需要已解锁的系统密钥库。原生 CI 另行安装发布包，检查窗口、剪贴板、自启、TUN 连接、免授权重连和服务卸载。

## 文档

| 想了解什么 | 资料 |
| --- | --- |
| 实验室成员的使用流程与功能范围 | [产品需求](docs/02-product-requirements.md) |
| 凭据如何保存，客户端如何控制服务 | [架构与接口规范](docs/03-architecture-and-specs.md) |
| 管理员维护的默认网络、节点与资源列表 | [线上配置清单](resources.json) |
| 旧版实现的经验与 EasyTier CLI 行为 | [历史复盘](docs/01-history-and-retrospective.md) |
| 工程进度与 Windows 实机验证 | [路线图与验收标准](docs/04-roadmap-and-acceptance.md) |
| 项目标志 | [SVG 图标](assets/rela.svg) · [自适应横幅 SVG](docs/assets/rela-banner.svg) · [浅色横幅 PNG](docs/assets/rela-banner.png) |
