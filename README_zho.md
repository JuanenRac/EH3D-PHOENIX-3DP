<!-- =============================================================================
EH3D-PHOENIX-3DP
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_PHOENIX_3DP_BANNER.svg" alt="EH3D-PHOENIX-3DP banner" width="100%">
</p>

# <img src="images/brand/icon-64.png" alt="" width="40" height="40" align="absmiddle"> EH3D-PHOENIX-3DP
<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | <a href="README_deu.md">🇩🇪 Deutsch</a> | 🇨🇳 <b>中文</b> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### 准备并发送 3D 打印：模型、打印机配置、安全的 G 代码，以及与你的打印机和 EH3D 服务器的连接

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.3-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
  <img src="https://img.shields.io/badge/Tests-1861-4CAF50.svg" alt="Tests">
</p>

---

**诚实检查 - 今天真正能运行的内容：** 一个由九个库和一个命令行程序（`phoenix-3dp`）组成的 Rust 工作区，带有 1861 个可在电脑上运行的测试。它读取并检查 STL、OBJ 和 3MF 模型，包含一个由公开数据建立的 120 个打印机配置的目录（没有一个在机器上试过），为 Marlin、Klipper、RepRapFirmware 和 Bambu 方言写出 G 代码，温度上限会拒绝超限的值而不是截断它，并能操作 Moonraker 和 OctoPrint 打印机以及 EH3D 服务器，但仅限模拟器（内存中的，以及本机的套接字）。它能把封闭模型切成平整的层，生成外壁、直线填充和实心表层（一个小型切片器，有网格和螺旋体填充、桥接、简易支撑、接缝、可变线宽、移动时抬升、裙边/帽檐/筏板、花瓶模式、短层降速、随移动距离变化的回抽，以及带加速度的时间估算；已有按高度划分的多材料（带清洗塔）、顶面熨平、压力提前、高度随形状变化的层、为防象脚而内缩的首层和流量上限，但尚无颜色涂绘）；窗口（套件的可停靠框架，有五个工作区，用 `--features gui` 构建）还没有人在屏幕上看过；没有任何内容在真实打印机上运行过。

---

> **安全状态：** 本程序不会单独控制机器，也不是安全系统。它的输出必须先由人检查，然后才能在打印机上运行；这里的任何内容都没有在真实硬件上运行过。

> **第三方名称：** 打印机厂商、型号和协议的名称（Bambu Lab、Prusa、Creality、Klipper、Moonraker、OctoPrint、Marlin 等）归其所有者所有，这里只用来说明指的是哪台机器或哪种协议；本程序不是由它们制作、认可或赞助的。它依据公开文档和事实编写，没有使用任何其他切片软件的代码、文字、图标或配置文件；名称、图形和文字均为自有。


## 📋 速览

| | |
|---|---|
| 版本 | `0.2.3` |
| 成熟度 | 可用 |
| 测试 | 1861 |
| 技术栈 | Rust |
| 真实硬件 | 未试验：这里的任何内容都没有在打印机上运行过，包括 Bambu Lab A1 和 P1S。 |

**跳转到：** [概述](#-概述) · [架构](#-架构) · [快速开始](#-快速开始) · [测试](#-测试) · [结构](#-仓库结构) · [相关项目](#-相关项目)

## 🚦 项目状态

每一行是本仓库的一个部分，灯号表示它今天做到了哪一步。内容依据仓库能够展示的证据（测试、构建、运行），而不是计划。

🟢 已完成并验证 · 🟡 可用，有已知限制 · 🟠 部分完成或尚未验证 · 🔴 未完成或不可用

| 领域 | 状态 | 在这里的含义 |
|---|---|---|
| 核心 | 🟡 | 以纳米为单位的长度、网格及其检查、读取器的上限、一个小型 JSON 读取器和一个绝不会打印出来的机密值；已在电脑上用正常和损坏的输入测试。 |
| 模型和文件 | 🟡 | 读取 STL（文本和二进制）、OBJ 和基础 3MF，带有大小限制，遇到不支持的内容会指明并拒绝；写出自有的 3MF 包、二进制 STL、OBJ 和 G 代码文件；其他程序的 3MF 项目会读取其中的对象、构建板和部分设置（只读）；已用模糊测试检查，没有用其他程序的真实文件集合检查。 |
| 打印机配置 | 🟠 | 由公开数据建立的 120 个型号（打印空间、喷嘴、方言、连接方式、前 46 个型号为厂商标称的上限（包括 Bambu Lab A1 和 P1S），其余为程序的保守上限，各配置会注明是哪一种；套件打印材料数据库中的耗材（477 种，包括通用配置和厂商公布的配置）会对照打印机和喷嘴检查，另有同一数据库的七种树脂，编辑配置时会说明改了什么）；没有一个在机器上试过，所以全部标为 `verified = false`。 |
| G 代码 | 🟡 | 四种方言的写出器，带有安全的开头和结尾；超过上限的温度会被拒绝且不写入任何内容；检查器能找出程序中超限的行；从未在打印机上运行过。 |
| 打印机驱动 | 🟠 | Moonraker 和 OctoPrint 经由传输层，仅用其协议模拟器测试；与局域网模式 Bambu Lab 打印机的直接连接（基于 TLS 的 MQTT，固定证书，默认关闭）可读取状态并发送指令，仅在同一台计算机上的模拟打印机上测试。同样的五个面板也可显示虚构打印机或记录文件（`bambu-state`）。本程序从未读取或指挥过任何真实打印机。 |
| 服务器连接 | 🟠 | 连接的设置，以及建立在套件通用客户端（登录、续期、重试、八种语言的错误信息）之上的服务器打印机插件客户端，已针对内存中的服务器试过；从未对真实服务器试过。 |
| 切片器 | 🟡 | 封闭网格的平整层、外壁、直线、网格或螺旋体填充、实心表层、桥接、简易支撑、接缝、可变线宽、按方言生成的 G 代码、以数据形式提供的逐层预览，以及带加速度的时间估算；已用固定种子形状上的性质测试检查（挤出的塑料量等于零件体积，没有任何内容超出热床，没有温度超过上限）；还没有用它在打印机上打印过。 |
| 命令行 | 🟡 | `phoenix-3dp`（`printers`、`info`、`check-profile`、`convert`、`filaments`、`resins`、`slice`、`project`、`version`）运行库中的函数并打印结果；每个错误都以消息和非零退出码返回。 |
| 测试 | 🟡 | 1861 个测试通过（`cargo test --workspace` + `cargo test --features gui`），包含正常情况、边界情况、损坏的输入，涉及随机的地方使用固定种子。 |
| 安全 | 🟡 | 纯安全 Rust（`forbid(unsafe_code)`）：上限是拒绝而不是截断；令牌绝不打印；收到的文件不会引发 panic；没有独立审查。 |
| 窗口 | 🟠 | 用 `--features gui` 写成，作为套件的可停靠框架，有五个工作区（准备、检查、运行、配置和紧凑），其面板可取下、放回、移动、组成标签页、浮动和折叠，另有菜单栏：带筛选的打印机和耗材列表、带滑块的分层方案、需要确认才能开始的服务器队列、紧急停止、可修改的快捷键、图片模式（`--shot`）、以着色实体显示零件的热床 3D 视图、带自动摆放方向和排列的零件面板、带预估的后台切片、可编辑的温度上限以及深色和浅色外观；布局保存在设置文件中；逻辑已在无屏幕下测试，README 展示了程序自身在虚拟屏幕上拍摄的窗口照片，以及由模型生成的工作区示意图；还没有人在真实屏幕上使用过这个窗口。菜单栏下方是含四个视图的功能区，停止按钮始终排在最前。 |
| 真实硬件 | 🔴 | 未试验：这里的任何内容都没有在打印机上运行过，包括 Bambu Lab A1 和 P1S。 |
| 文档 | 🟡 | 八种语言的 README、变更日志、`docs/` 文件夹（架构、路线图、尚未完成的内容、服务器）以及由 `docs/` 绘制的两张图。 |

## 🎯 概述

* **理念：** PHOENIX-3DP 是 PHOENIX 家族中的 3D 打印程序。EH3D 服务器及其客户端是整个套件的中心：本程序只是服务器的又一个客户端，直接与打印机通信的独立模式是默认关闭的选项。
* **模型**（`p3dp-formats`）：读取 STL（文本和二进制）、OBJ 和基础 3MF，对大小、三角形数量和 ZIP 包内容设有限制；读不了的内容会带着所发现内容的名称被拒绝。可写出二进制 STL、OBJ、自有的 3MF 包和 G 代码文件。其他程序保存为 3MF 的项目，会读取其中的对象、构建板和部分设置（只读，并设有防范恶意包的限制）。
* **配置**（`p3dp-profiles`）：一个包含 120 款打印机（FDM 和树脂）的目录，依据公开事实编写：打印空间、喷嘴、方言、连接方式、多材料系统，以及最高温度（前 46 个型号为厂商标称值，其余为程序的保守上限，每个配置都会注明是哪一种）。耗材（477 种：保留 `generic-pla` 等旧标识的通用配置，以及厂商公布的配置）来自套件的打印材料数据库（`eh3d-printmaterials`），可按厂商、材料或名称搜索，并会对照打印机和喷嘴检查：不合适的组合会连同原因一起被拒绝。同一数据库的七种通用树脂（标准、水洗、坚韧、柔性、可铸造、透明和高精度）自带各自类型的曝光和抬升值作为起点。配置可以在命令行中编辑：结果会作为整体检查，编辑过的配置不再是 `verified`，把温度上限提高到厂商标称值之上（Bambu Lab A1 mini 的热床 80 C 手动提高到 100 C）是允许的，并会给出提示。每个配置都会说明是否在机器上试过；目前没有一个试过。
* **套件打印机与你自己的文件：** `machines` 和 `machine` 显示 EH3D-COMMON 的打印机目录（Bambu Lab A1、P1P 和 P1S、三款 Creality、两款 Artillery），每项数值都附厂商页面，并给出起步耗材和工艺；这些机型以目录数值为准，并新增两款 Artillery，因此本程序提供 122 台打印机。`import` 导入 3MF 项目或你自己的 JSON、INI 配置中的设置，并逐一说明已应用、未应用、未使用或未读取的键；未使用键的值绝不显示。不会向任何打印机发送内容。
* **遵守机器限制：** `slice` 支持按喷嘴选用 `--process draft|standard|fine|strong`，遵守厂商标称的最大速度、加速度和流量（超速会被拒绝并指明，绝不削减；流量限制只减慢线条而不使其变细），并可用 `--start-gcode` 和 `--end-gcode` 加入你自己的起始和结束 G-code，逐行按温度和打印体积检查。`fit` 无需切片即可说明带裙边或底筏的零件能否放下（含旋转后）、哪些超出限制、哪些仍需在厂商页面核实。以上均未在打印机上试验过。
* **G 代码**（`p3dp-gcode`）：Marlin、Klipper、RepRapFirmware 和 Bambu 的写出器，各自带有安全的文件头、开头和结尾；不允许的温度或移动会被拒绝，绝不截断。检查器可读取任何程序，找出超过型号上限的行。
* **连接**（`p3dp-link`）：一个驱动 trait、一套规范化状态（十五种状态、温度、作业、警报）和一份命令列表；Moonraker 和 OctoPrint 基于传输层实现（仅用标准库编写的普通 HTTP，带时间和大小限制，已在本机套接字上试过），并针对各协议的内存模拟器测试；Bambu 局域网还有自带的直接连接（`p3dp-tls`），默认关闭。它还可以通过 FTP over TLS 将 `.3mf` 或 `.gcode` 上传到打印机（默认关闭，每次确认，任务进行中会被拒绝，并限制大小和时间），启动打印机上已有的项目并读取其摄像头；仅在模拟器上测试过。
* **服务器**（`p3dp-server-bridge`）：设置项 `server_address`、`server_token`、`server_machine`、`server_timeout_s`、`server_retries` 和 `server_mdns`，以及建立在套件通用客户端（`eh3d-serverclient`）之上的服务器 `printer3d` 插件客户端：作业进入队列并等待有人启动，温度上限在发送任何内容之前检查，并提供停止；已用内存中的服务器测试。
* **切片器**（`p3dp-slicer`）：封闭网格的平整层、外壁、带实心表层的直线、网格或螺旋体填充、桥接、简易支撑、接缝、可变线宽、移动时抬升、顶面熨平、压力提前、高度随形状变化的层、为防象脚而内缩的首层、流量上限、按高度划分的多材料（带清洗塔）、通过程序的写出器生成各方言的 G 代码，以及以数据形式提供的逐层预览和使用加速度的时间估算；放不进热床、超过温度上限或不是封闭网格的内容会被拒绝，绝不截断。
* **查看器**（`p3dp-viewer`）：不含图形代码的 3D 查看器模型：透视的环绕相机、在热床上的点击选择和框选、层的范围，以及供显卡使用的计划线条。用 wgpu 绘制的部分随窗口一起构建（`--features gui`），通过 `canvas = wgpu` 启用（默认关闭）；尚未在屏幕上试过。
* **其他文件：** 二进制 G 代码（`bgcode`）和开放的树脂层包（`.sl1`）只读取文件头，并给出曝光时间估算；树脂打印机的二进制文件（`.goo`，以及版本 2 的 `.cbddlp` 和 `.ctb`）按其格式的公开说明并带严格上限读取：先统计每一层的游程并应用说明中的校验和或加密，再给出文件头、像素大小、层数和曝光时间；版本 3 的 `.ctb`（无论有无密钥）以同样方式读取，但未经真实文件验证，并会注明；版本 4 和 5 的 `.ctb`，以及 `.photon`、`.pwmx`、`.phz`、`.fdg`、`.lys` 会以 `unsupported format (version)` 或 `unsupported format (type)` 被拒绝。二进制 G 代码的缩略图会被列出，最大的一张可以取出（`project 文件 --thumbnail 输出`）；普通 G 代码注释中的数值和缩略图（用丝量、时间、层高）也以同样方式读取，只读开头和结尾。二进制 G 代码内部的 G 代码可以解包为文本（`project 文件 --extract-gcode 输出`），`check-profile --gcode` 会像检查普通 G 代码一样检查它。
* **尚未完成：** 在屏幕上试用各层的 3D 绘制、涂色、Bambu 直接连接摄像头的实时画面（窗口一次拍摄一张图像），以及其他传输方式。路线图见 `docs/ROADMAP.md`，缺失项见 `docs/NOT_YET.md`。

## 🧩 在 EH3D 中的角色

EH3D-PHOENIX-3DP 是 EH3D Fabrication Suite 中 PHOENIX 家族的 3D 打印程序。目前它是一组库加一个命令行；窗口用 `--features gui` 构建。服务器 `eh3d-server` 及其客户端是套件的中心：打印机、队列和权限预计放在服务器里（由那里的 `printer3d` 插件负责），本程序通过套件通用的设置与它通信。参见 [docs/SERVER.md](docs/SERVER.md)。

## 🏛️ 架构

<p align="center">
  <img src="images/architecture.svg" alt="EH3D-PHOENIX-3DP 的架构：谁在使用、包含什么、依赖什么" width="100%">
</p>


本仓库各部分如何配合：谁使用它、它包含什么、它依赖什么。图由 `docs/architecture.json` 绘制并与代码核对。

## 🖼️ 屏幕截图

窗口的照片，由程序自身的截图模式拍摄（`--shot --demo`：模型和服务器都在内存中生成，因此不会连到打印机）：

<p align="center">
  <img src="images/screenshots/prepare.png" alt="准备：包含起始工艺、自定义开始和结束 G-code 以及受限内容的打印设置，热床上的模型和对象列表" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/preview.png" alt="预览：切片后的模型、G-code 图例、打印设置，以及时间、耗材、成本和层数" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/device.png" alt="设备：服务器上的机器、模拟机器的状态和队列" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/project.png" alt="项目：保存、打开和导出，窗口设置和键盘快捷键" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/attachments.png" alt="附件：打开的套件项目及其附件列表，带宏的文档标记为危险，项目显示在顶部栏下方" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/program.png" alt="套件项目：其 G 代码，已统计行数，温度和移动已与打印机比对，指出操作机器本身的指令，并从上方绘出一层" width="100%">
</p>

<p align="center">
  <img src="images/layouts/prepare.svg" alt="“准备”工作区：顶部是菜单栏；左侧以标签页放置打印设置和材料，中间是位于控制台和G-code上方的3D视图，右侧以标签页放置对象和打印机。" width="100%">
</p>

<p align="center">
  <img src="images/layouts/review.svg" alt="“检查”工作区：3D视图和分层预览以标签页呈现，右侧是位于打印设置上方的G-code图例。" width="100%">
</p>

<p align="center">
  <img src="images/layouts/run.svg" alt="“运行”工作区：设备（服务器及其机器）、机器状态和队列并排放置。" width="100%">
</p>

<p align="center">
  <img src="images/layouts/setup.svg" alt="“设置”工作区：项目和窗口设置（第二个标签页为附件），下方是控制台。" width="100%">
</p>

<p align="center">
  <img src="images/layouts/compact.svg" alt="“紧凑”工作区：只有一组标签页，即3D视图和打印设置。" width="100%">
</p>

各工作区出厂布局的示意图，由窗口的模型绘制（`cargo run --example workspace_pictures`）：菜单栏以及带标签页的面板组。照片和示意图由工作流 `Window pictures` 更新。

## ✨ 功能

* **上限就是拒绝：** 不允许的温度或移动是一个指明数值和上限的错误，绝不会被截断到上限；写出器、驱动和检查器都遵守。
* **不会自行开始：** 发往服务器队列的请求带有 `auto_start: false` 并要求确认；原始 G 代码默认关闭，开启后也按同样的上限逐行处理。
* **所有协议一种状态：** 十五种规范化状态、温度、作业和警报，打印机的原始文本单独保存，使程序其余部分只说一种语言。
* **测试用模拟器：** 每个协议都有可按需制造故障（无连接、超时、503）的内存模拟器，因此重试、拒绝和关机都无需网络即可测试。
* **类似切片软件的窗口：** 套件可停靠框架中的五个工作区（准备、检查、运行、配置和紧凑）；打印机、耗材和工艺面板；以着色实体显示零件的热床 3D 视图；每个零件的数值（位置、旋转、尺寸）、自动摆放方向和排列；后台切片，预估值显示在底部；深色和浅色两种外观。面板可取下、放回、移动、组成标签页、浮动和折叠，布局保存在设置文件中，菜单栏有文件、编辑、视图、工具、窗口和帮助。逻辑已在无屏幕下测试；窗口本身还没有人在屏幕上看过。
* **净室与自有图形：** 依据公开协议、手册和事实编写；不使用其他切片软件的代码、文字、图标或配置文件；在试用之前每个配置都标为 `verified = false`。
* **八种语言：** 程序文字和文档提供英语、西班牙语、德语、法语、意大利语、日语、中文和葡萄牙（葡萄牙）语版本。
* **没有 unsafe 代码：** 每个 crate 都有 `#![forbid(unsafe_code)]`。
* **从模型到打印机文件：** 零件可在热床上旋转、缩放和复制，可单独修改设置、选择起始工艺并加入您自己的起始和结束 G-code；因打印机而限制的内容会连同原因一起说明。对 Bambu 打印机，以 `.gcode.3mf` 结尾的名称会写出打包文件（G-code、校验和、图片、数据），`project` 可检查并打开它。尚未交给任何打印机：厂商未公开其完整结构。
* **带附件的套件项目（`.eh3d`）：** 一个文件为套件中的每个程序各留一个分支，本程序只写入 `3dp/`：零件及其摆放、切片设置、打印机、耗材和切片得到的 G 代码。可在“文件 > 套件项目”和 `project` 命令中打开、保存、另存为、导入模型或程序（保留原件并附报告）、从其他分支取用模型（带引用，来源变化时会提示）以及提取分支；会移除签名或改动此处未读取内容的写入会先询问；期间被其他程序保存过的项目不会被覆盖。“附件”面板把数据手册、说明书、文档和其他项目保存在文件内并显示它们（用随包附带的 PDFium 库显示 PDF 页面，显示图片、文本以及办公文档的文字）；程序、脚本、带宏的文件、压缩包和未知类型在离开项目前会先询问，不运行任何内容，也不下载任何内容。项目还会保存您自己的起始和结束 G 代码以及工艺配置：窗口会显示它们与您现有设置的差异，仅在您同意后使用；`slice` 会使用它们并打印差异（`--no-project-extras` 可忽略它们）。项目中的 G 代码会显示出来，其温度与打印机上限进行比对（`project open` 命令同样如此），但不会载入切片计划，也不会向打印机发送任何内容。尚未有人在屏幕上试用过。各层可以逐层绘制，每个移动都与打印空间比对，直接改动机器本身的指令会列出（`project layers` 和 `check-profile --gcode` 也一样）。项目可以保存您的打印机配置，它只能降低限值和打印空间。
* **更细的质量设置：**悬垂外壁降速并开风扇、支撑界面层、首层温度、填充重叠、先打印外壁、接缝放在最尖的角、仅跨越外壁时回抽、回抽时擦嘴、在指定层前暂停、进度标记、裙边最小长度；它们在设置文件和窗口的“质量”一栏中。除进度标记外，不指定就全部关闭，并且都没有实际打印过。
* **无需服务器连接 Bambu Lab 打印机：** 设置 `bambu_direct = on`、地址和序列号后，程序在局域网模式下直接与打印机通信。证书按指纹固定（或在你开启时于首次连接时记住），访问码保存在系统钥匙串中。停止、暂停和灯光始终可用；加热、运动、挤出和开始任务默认关闭，需逐项开启，每条此类指令都要确认，任务进行中一律拒绝（关闭加热器除外）。仅用模拟器测试，从未连接真实打印机。窗口和命令行还可以上传文件并拍摄摄像头图像；上传默认关闭，开启后每次都要确认；发送 `.3mf` 后，窗口会列出带 G-code 的盘。
* **按任务划分的功能区：** 四个视图（准备、预览、打印机、项目），每个按钮都有文字和自绘图标；按钮仅在可用时出现，尚未实现的功能单独列出且不可点击，停止按钮始终排在最前。
* **多种材料、按形状判断碰撞与其他程序：** `slice --tools` 按每个工具使用一种目录中的耗材切片，带擦料塔，换头式机器还带喷头偏移（窗口的“材料”面板里有同样的四行），文件包为每个工具列出一种耗材；`check-sequence` 把喷头和龙门架与已完成零件的高度对照；`export-project` 把模型连同任务设置写成 Prusa 系或 Orca 系的项目。这些都没有在打印机上试过，也没有在那些程序中打开过。
* **自己的打印机集中在一个视图：**在设置文件中列出 Moonraker、OctoPrint、PrusaLink（Digest 或 API 密钥）和 Duet 打印机，`my-printers status` 或窗口的设备页即可将它们与服务器上的机器一起显示。命令行中，当列表里没有任何打印机应答时，`status` 以 1 结束。在写入 `myprinters_network = on` 之前保持关闭；命令行指令（暂停、继续、取消、停止、开始、发送经检查的 G-code 文件）在写入 `myprinters_orders = on` 之前保持关闭，且每条都需要 `--yes`。密钥保存在系统钥匙串或 `EH3D_PRINTER_KEY_N` 中，从不写入文件。仅在测试服务器上测试过，从未在真实打印机上试过。 `https://` 地址仅在 `myprinters_tls = on`（默认关闭）时读取，并且只连接 `myprinter_N_fingerprint` 中写入的证书；`my-printers fingerprint N` 会显示它供您核对。“设备”标签页还可以通过安全 WebSocket 持续跟踪打印机；与 Bambu 的直连可列出打印机上的文件并读取打包文件中的打印盘（`bambu_allow_files_read`，默认关闭，只读）；多材料部分接受模型的涂色文件；项目会保存您自己的耗材和工艺配置。当项目带来一个与数据库中某耗材同名但数值不同的耗材时，会显示差异并由您选择使用哪一个（在窗口中，或用 `project open --filament-choice database|project`）；不提问时使用数据库中的耗材并给出提示。`slice` 也接受项目（`slice FILE.eh3d`），并按同样的规则使用其耗材。您的选择保存在项目中，只有数值改变时才会再次询问。

## 🔒 安全与防护

| 威胁 | 防御 |
|---|---|
| 损坏、被截断或恶意的模型文件 | 分配任何内存之前先检查大小；三角形、顶点、范围、ZIP 包的条目数及其解压后的大小都有上限，压缩炸弹会被拒绝；模糊测试在每个位置截断有效文件并输入乱码，任何情况都不得 panic |
| 内部藏有意外内容的包（负零件、包含自身的对象、过多的组件、声明的实体） | 会指明并拒绝，绝不跳过；声明的 XML 实体是错误 |
| 超过型号允许的温度 | 连同数值和上限一起被拒绝；绝不截断到上限；写出器、驱动和检查器遵守同一规则 |
| 绕过上限的原始 G 代码行 | 默认关闭；逐行处理；与其他一切使用相同的上限检查 |
| 进入路径或命令的文件名或标识 | 不允许文件夹、`..`、控制字符，只接受已知扩展名，进入路径的内容做百分号编码 |
| 日志或屏幕上的服务器令牌或打印机密钥 | 保存在会打印 `***` 的类型中；显示设置时令牌被隐藏 |
| 自行启动作业的队列 | 请求带有 `auto_start: false` 并要求确认；服务器能否自行启动作业是服务器的策略 |
| 不稳定的网络 | 只在不会发生两次的地方重试：连接被拒绝时任何请求都会重试，超时仅对可以重发的请求重试，POST 绝不重试 |
| 不安全的内存使用 | 使用 `forbid(unsafe_code)` 的纯安全 Rust |
| 对自己打印机的误操作指令，或密钥写入文件、发往其他地址 | 读取和指令默认关闭；每条指令都需要 `--yes` 和可接受它的状态；发送的文件按配置的上限检查；任何指令本身都不设定温度或移动轴；密钥从不写入文件，按类型和地址保存在钥匙串中。连接为未加密 HTTP：同一网络中的任何人都能读取和篡改 |
| 向打印机发出无人想发的指令，或有人冒充其地址应答 | 直接连接默认关闭；证书固定，其他证书收不到一个字节；加热、运动、挤出和开始默认关闭，逐条确认并对照打印机状态；访问码留在钥匙串中 |

**不在防护范围内的内容：** 写得干净的程序不等于可以放心运行的程序。上限是厂商标称的值，没有在机器上核对过；驱动只接触过模拟器；没有经过独立审查。请私下报告漏洞（见 [SECURITY.md](SECURITY.md)）。

## 🔌 接口

库有 `p3dp_core`、`p3dp_formats`、`p3dp_profiles`、`p3dp_gcode`、`p3dp_link`、`p3dp_server_bridge`、`p3dp_slicer` 和 `p3dp_viewer`；程序是库 `eh3d_phoenix_3dp` 和命令行 `phoenix-3dp`。每个命令把结果打印到标准输出，并把错误连同非零退出码报告到标准错误（所请求的操作失败为 1，命令写错为 2）。唯一的网络访问是驱动和服务器连接的传输层，且只访问给定的地址。

```text
phoenix-3dp printers [--vendor NAME] [--tech fdm|msla] [--search TEXT]
phoenix-3dp machines [--search TEXT]
phoenix-3dp machine ID [--nozzle MM] [--process draft|standard|fine|strong [--out FILE] [--force]]
phoenix-3dp import FILE.3mf|FILE.json|FILE.ini [--out SETTINGS] [--force]
phoenix-3dp info MODEL [--printer ID]
phoenix-3dp check-profile ID [--gcode FILE]
phoenix-3dp check-profile --file PROFILE [--gcode FILE]
phoenix-3dp check-profile ID|--file PROFILE --set "key=value;key=value" [--save FILE] [--force]
phoenix-3dp mesh FILE [--max-range MM] [--max-step MM] [--printer ID] [--strict] [--config FILE]
phoenix-3dp calibrate temperature-tower|pressure-advance|retraction|max-flow|flow|first-layer|acceleration|fan --printer ID [--start N] [--end N] [--steps N] [--layers N] [--out FILE.gcode] [--force] [--pick STEP [--save SETTINGS]] [--config FILE]
phoenix-3dp export-profile ID|FILE --target prusa-ini|orca-json [--kind printer|filament|process] [--out FILE] [--force]
phoenix-3dp export-project MODEL --target prusa-ini|orca-json --printer ID --out FILE.3mf [--filament ID] [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--name NAME] [--force]
phoenix-3dp link-state --family moonraker|octoprint|prusalink|duet --simulate [--live] [--steps N] [--lang CODE] [--config FILE]
phoenix-3dp server-events --simulate [--events N] [--lang CODE] [--config FILE]
phoenix-3dp my-printers list|status --config FILE [--lang CODE]
phoenix-3dp my-printers set-key|forget-key|fingerprint PRINTER --config FILE [--lang CODE]
phoenix-3dp my-printers pause|resume|cancel|stop PRINTER --config FILE [--yes]
phoenix-3dp my-printers start PRINTER FILE --config FILE [--yes]
phoenix-3dp my-printers upload PRINTER FILE.gcode [--start] --config FILE [--yes]
phoenix-3dp check-sequence MODEL --printer ID --copies N [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--turn DEG] [--scale PERCENT] [--collision-settings FILE] [--collision-set "key=value;key=value"] [--gap MM] [--find-gap]
phoenix-3dp bambu-state FILE|--simulate [--seed N] [--steps N] [--upto N] [--lang CODE] [--config FILE]
phoenix-3dp bambu-direct status|fingerprint|set-code|forget-code|forget-certificate --config FILE [--lang CODE]
phoenix-3dp bambu-direct stop|pause|resume|home|light on|off|move X|Y|Z MM|extrude MM|nozzle C|bed C|fan PERCENT|start PATH|start-project NAME [PLATE] --config FILE [--yes]
phoenix-3dp bambu-direct upload FILE.3mf|FILE.gcode --config FILE [--yes]
phoenix-3dp bambu-direct files|fetch NAME.3mf|NAME.gcode FILE --config FILE [--yes]
phoenix-3dp bambu-direct camera PICTURE.jpg [COUNT] --config FILE
phoenix-3dp wss fingerprint|forget --config FILE [--lang CODE]
phoenix-3dp wss remember FINGERPRINT --config FILE [--lang CODE]
phoenix-3dp wss follow [--updates N] --config FILE [--lang CODE]
phoenix-3dp convert IN OUT [--printer ID] [--plate N] [--force]
phoenix-3dp filaments [--printer ID] [--nozzle MM] [--hardened]
phoenix-3dp resins [--kind KIND] [--printer ID] [--part-ml ML]
phoenix-3dp fit MODEL --printer ID [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--filament ID] [--nozzle MM] [--hardened] [--turn DEG] [--scale PERCENT] [--copies N] [--gap MM] [--start-gcode FILE] [--end-gcode FILE]
phoenix-3dp slice MODEL|FILE.eh3d --printer ID [--filament-choice database|project] [--no-ask] [--no-project-extras] [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--filament ID] [--nozzle MM] [--hardened] [--turn DEG] [--scale PERCENT] [--copies N] [--gap MM] [--start-gcode FILE] [--end-gcode FILE] [--tools ID[:RRGGBB],... [--changes LAYER:TOOL,HEIGHTmm:TOOL] [--multi-settings FILE] [--multi-set "key=value;key=value"] [--head-offsets "tool_1 = X, Y, Z"] [--paint FILE]] [--report] [--out FILE.gcode|FILE.gcode.3mf] [--save-settings FILE] [--force]
phoenix-3dp project FILE.3mf|FILE.bgcode|FILE.gcode|FILE.sl1|FILE.goo|FILE.cbddlp|FILE.ctb [--thumbnail FILE] [--extract-gcode FILE] [--paint FILE [--plate N]] [--force] [--bottom-layers N] [--lift MM] [--light-power MW]
phoenix-3dp project list FILE.eh3d [--json]
phoenix-3dp project save FILE.eh3d [--model MODEL] [--settings FILE] [--printer ID] [--filament ID] [--gcode FILE.gcode] [--start-gcode FILE] [--end-gcode FILE] [--printer-file PROFILE] [--filament-file PROFILE] [--process-file SETTINGS] [--name NAME] [--id ID]
phoenix-3dp project layers FILE.eh3d [--layer N] [--printer ID]
phoenix-3dp project import FILE.eh3d MODEL|FILE.gcode [--printer ID] [--name NAME] [--id ID] [--strict]
phoenix-3dp project open FILE.eh3d [--into DIR] [--printer ID] [--filament-choice database|project] [--no-ask] [--strict] | take FILE.eh3d BRANCH NAME [--printer ID] [--strict] | extract FILE.eh3d BRANCH DIR
phoenix-3dp settings [--search TEXT] [--settings FILE]
phoenix-3dp help [COMMAND]
phoenix-3dp version
phoenix-3dp gui [SETTINGS] [--open MODEL] [--printer ID] [--shot FILE.png [--window TAB] [--size WxH] [--slice] [--demo] [--peek]]  the window (a build with --features gui)
```

## ⚙️ 配置

设置是一个由 `键 = 值` 行组成的文件（`--config 文件`）：读取器上限（`limit_*`）、与服务器的连接（`server_address`、`server_token`、`server_machine`、`server_timeout_s`、`server_retries`、`server_mdns`、`server_max_answer_mib`）、`direct_mode`（独立模式，默认关闭）、`lang`、`default_printer`、价格(`price_filament_per_kg`, `price_resin_per_litre`, `resin_waste_percent`)、报告(`report_slowest_layers`, `report_short_layer_s`)、队列(`queue_refuse_duplicates`, `queue_max_waiting`)以及普通 G 代码的搜索范围(`limit_gcode_head_kib`, `limit_gcode_tail_kib`, `limit_gcode_thumbnails`)，以及 `mesh` 所判断的热床网格上限（`mesh_max_range_mm`、`mesh_max_step_mm`、针对某台打印机的 `mesh_limits_<打印机 id> = RANGE,STEP`，以及 `mesh_strict`：关闭时超限只是警告，开启时为失败）。打印机配置是同类的另一个文件（`examples/my-printer.cfg`）。未知的键或超出范围的值都是会指明所在行的错误；所有默认值都偏保守。参见 `examples/phoenix-3dp.cfg`。窗口把自己的选择保存在同一个文件中：`theme`（`dark` 或 `light`）、`grid_mm`、`arrange_gap_mm`、`arrange_on_add`、`ui_hints`、`canvas`（`lines` 或 `wgpu`：用什么绘制预览的各层，下次启动生效）、`peek_wall_alpha`（向内看时预览中壁的不透明度）、以 `dock.` 开头的行中保存的面板布局，以及每台更改过温度上限的打印机的 `printer_limits_<id>`。 项目附件的上限为 `attachments.max_mb`（可附加或取出的最大文件，1024）以及 `viewer.max_attachment_mb`、`viewer.max_pdf_mb`、`viewer.max_image_mb`、`viewer.max_text_mb`、`viewer.max_office_mb` 和 `viewer.max_preview_mb`（程序内显示的范围），均为 1 到 4096 的整数。 本工位密钥（`server_station_key`，只写，在“服务器”部分）随登录一起发送，服务器据此将登录视为在车间完成；`https://` 地址只有在服务器证书按指纹固定时才会连接（`server_tls_pin`；`server_tls_pinning = off` 接受任何证书，仅用于测试台）。 服务器令牌保存在系统钥匙串中（Windows 凭据管理器、macOS 钥匙串或 Secret Service），而不是设置文件中；首次运行时会把文件中的令牌迁移过去。没有钥匙串时令牌留在文件中，仅所有者可读，并给出警告（`server_token_keychain = off` 让令牌留在文件中）。与 Bambu Lab 打印机的直接连接有自己的键，默认全部关闭或取保守值：`bambu_direct`, `bambu_host`, `bambu_serial`, `bambu_port`, `bambu_fingerprint`, `bambu_remember_certificate`, `bambu_timeout_s`, `bambu_refresh_s`, `bambu_allow_heat`, `bambu_allow_motion`, `bambu_allow_extrusion`, `bambu_allow_start`, `bambu_max_move_mm`, `bambu_max_extrude_mm`, `bambu_max_nozzle_c`, `bambu_max_bed_c`, `bambu_min_extrude_c`, `bambu_allow_upload`, `bambu_ftps_port`, `bambu_upload_timeout_s`, `bambu_max_upload_mb`, `bambu_camera_port`。访问码绝不在其中。 通往 Moonraker 或 OctoPrint 打印机的安全 WebSocket（`wss://`）有 `wss_link`、`wss_family`、`wss_host`、`wss_port`、`wss_path`、`wss_fingerprint` 和 `wss_timeout_s`：默认关闭，只连接指纹已写入的证书，没有指纹绝不连接。命令 `wss` 和“设备”页的“安全连接”部分使用它：首次使用时只显示证书，只有当您回填其指纹（或勾选已核对）后才会记住，绝不会用另一个证书覆盖它；API 密钥来自变量 `EH3D_WSS_API_KEY`，或仅为本次运行输入，从不写入文件。引导式校准有自己的键，数值保守，针对 0.4 mm 喷嘴和 PLA：`calibration_nozzle_mm`, `calibration_layer_mm`, `calibration_filament_mm`, `calibration_nozzle_c`, `calibration_bed_c`, `calibration_speed_mm_s`, `calibration_fan_pct`, `calibration_max_flow_mm3_s`, `calibration_max_retract_mm`, `calibration_max_accel_mm_s2`, `calibration_tower_mm`。`toolset_max_offset_mm` 是接受的换刀头偏移的最大值（40）。 `collision_settings` 指定检查零件打印顺序的设置文件（喷头和龙门架的尺寸；留空则使用并非来自厂商的保守默认值）。 自行读取的打印机有单独的键：`myprinters_network` 和 `myprinters_orders`, `myprinters_tls`（均默认关闭），以及 1 到 32 号打印机 N 的 `myprinter_N_name`、`myprinter_N_family`（`moonraker`、`octoprint`、`prusalink` 或 `duet`）、`myprinter_N_address`, `myprinter_N_fingerprint`、`myprinter_N_profile`（发送文件时必需），PrusaLink 另有 `myprinter_N_auth`（`digest` 或 `key`）和 `myprinter_N_user`。

当直接连接的打印机喷嘴或热床正在加热时关闭窗口（关闭按钮或退出），会先询问：停止并退出（关闭两个加热器，打印机确认后窗口关闭，最多等待 `leave_stop_wait` 秒，未设置时为 10，范围 1 到 600）或继续工作；若未得到确认，可选择重试、继续工作或不经确认退出。当打印机上有打印正在进行（准备中、打印中或已暂停）时，窗口会提示关闭后打印会在打印机上继续：可关闭窗口或继续工作；不会停止任何内容，也不提供停止选项。EH3D 服务器上的任务会继续，不会询问。仅在模拟打印机上测试过。

## 🚀 快速开始

需要稳定版 Rust 工具链（1.88 或更新）。请先在本仓库旁边克隆 EH3D-COMMON：服务器的通用客户端来自那里。

```bash
cargo build --release
cargo test --workspace
cargo test --features gui
cargo run --release -- printers --search bambu
cargo run --release -- info examples/cube-20mm.stl --printer bambu-lab-a1
cargo run --release -- check-profile --file examples/my-printer.cfg --gcode examples/job-too-hot.gcode
cargo run --release -- convert examples/cube-20mm.stl cube.3mf --printer prusa-mk4s
cargo run --release --features gui -- gui   # the window
```

在窗口中，没有 `key_` 行的菜单项通过设置文件中的 `key.<菜单项> = <快捷键>` 或 `none` 行指定按键，例如 `key.edit.orient = Ctrl+F5`；占用已在使用的按键、可能被输入到文本框，或使用 Escape、Enter、Ctrl+A 的行会被拒绝，状态栏会说明原因。窗口写出后又被其他程序修改过的 3MF 项目或 G-code 文件，需再次下达指令才会覆盖。**工具 > 有新版本时通知我**（开启之前一直关闭）最多每天一次向 GitHub 查询最新发布版本并校验其签名记录；不下载、不安装任何内容，也不发送任何关于您或您的文件的信息。

## 🧪 测试

测试套件有 1861 个测试（`cargo test --workspace` + `cargo test --features gui`，CI 中在 Windows 和 Linux 上运行），涉及随机的地方使用固定种子。它们检查正常情况、边界情况和损坏的输入：被截断的文件、乱码和恶意文件头绝不会 panic，目录中任何打印机的温度都不会超过其上限。CI 还会运行 `cargo fmt --all --check`、把警告当作错误的 `cargo clippy` 以及 `python -I tools/ci_validate.py`。

## 🏗️ 构建与发布

版本记录在 `Cargo.toml` 和 `eh3d.project.json` 中，每个版本在 [CHANGELOG.md](CHANGELOG.md) 中都有条目。`build.bat` / `build.sh` 构建程序，`test.bat` / `test.sh` 运行测试，`run.bat` / `run.sh` 带示例运行。发布版本会放在 GitHub 上，并提供适用于 Windows（64 位和 32 位）、Linux（64 位）和 macOS（Apple 芯片和 Intel）的现成程序：每个软件包 `phoenix-3dp-<版本>-<系统>.zip` 或 `.tar.gz` 都附带其 `.sha256` 和 `.sig` 文件。 软件包在程序旁附带附件查看器的 PDF 库（PDFium）及其许可证和声明。

## 📂 仓库结构

<p align="center">
  <img src="images/repository-structure.svg" alt="EH3D-PHOENIX-3DP 的仓库结构" width="100%">
</p>

<details>
<summary>目录树的文本版</summary>

```text
EH3D-PHOENIX-3DP/
├── crates/
│   ├── p3dp-core/                               单位、网格及检查、上限、JSON、设置
│   ├── p3dp-formats/                            STL、OBJ、3MF、项目、bgcode、G-code 注释和树脂的读取器；写出器、ZIP、PNG
│   ├── p3dp-profiles/                           依据公开事实的打印机、耗材、树脂、配置文件及其编辑
│   ├── p3dp-gcode/                              四种方言的 G 代码写出器和检查器
│   ├── p3dp-link/                               驱动、规范化状态、TCP、模拟器、Bambu LAN 及其指令
│   ├── p3dp-tls/                                打印机直接连接的 TLS
│   ├── p3dp-server-bridge/                      服务器连接设置、插件客户端、队列规则和看板
│   ├── p3dp-slicer/                             切片器：层、外壁、填充、桥接、支撑、裙边、帽檐、筏板、G-code
│   └── p3dp-viewer/                             3D 查看器的模型：相机、选择、层、空走
├── src/
│   ├── lib.rs                                   程序的库：命令行和窗口使用的部分
│   ├── main.rs                                  命令行和窗口的启动
│   ├── cli.rs                                   命令：printers、info、check-profile、convert、filaments、resins、slice、project、version
│   ├── eh3dfile.rs                              套件项目的 3dp/ 分支
│   ├── eh3dcli.rs                               套件项目的命令
│   ├── gui/suite.rs                             套件项目的窗口
│   ├── app_state.rs                             无窗口的窗口状态：标签页、打印机、模型、报告、模拟设备
│   ├── bambu_view.rs                            Bambu Lab 只读面板：状态、温度、AMS、错误
│   ├── hms_plain.rs                             用通俗语言解释 Bambu Lab 的健康代码
│   ├── bambu_files.rs                           供窗口使用的直接连接上传与摄像头，各自在独立线程中运行
│   ├── wss_link.rs                              安全 WebSocket 的设置与证书首次使用
│   ├── wss_cli.rs                               wss 命令
│   ├── wss_view.rs                              窗口对安全连接的处理
│   ├── wss_words.rs                             安全连接的八种语言文字
│   ├── my_printers.rs                           自己的打印机：设置、密钥、统一视图和需确认的指令
│   ├── mine_cli.rs                              my-printers 命令
│   ├── mine_words.rs                            自有打印机的八种语言文本
│   ├── gui/fleet.rs                             窗口中的全部打印机统一视图
│   ├── ribbon.rs                                功能区的内容
│   ├── glyphs.rs                                按钮图标
│   ├── config.rs                                设置文件：上限、服务器连接、语言、默认打印机、价格、报告和队列
│   ├── demo.rs                                  用于截图的演示模型：由几个半径旋转而成的高脚杯
│   ├── device.rs                                服务器的打印机、队列及其规则、需确认的开始、紧急停止
│   ├── i18n.rs                                  程序的八种语言文字
│   ├── keys.rs                                  键盘快捷键：系列通用方案、自定义方案和修改
│   ├── lists.rs                                 打印机和耗材列表及其筛选
│   ├── limits_ui.rs                             编辑并保存打印机的温度上限，以及编辑时的警告
│   ├── look.rs                                  窗口的颜色、标志、图案及按大小的布局
│   ├── objects.rs                               热床上的零件：放置、旋转、缩放、自动摆放方向、排列、重叠
│   ├── outside.rs                               窗口写出后被其他程序修改的文件
│   ├── panels.rs                                以数据形式保存窗口的面板、工作区和菜单
│   ├── preflight.rs                             打印前要检查的事项（来自材料数据库）
│   ├── preview.rs                               在窗口中切片、层滑块、屏幕上的方案、报告
│   ├── project.rs                               项目：模型及其打印机，保存在自有的 3MF 包中
│   ├── report.rs                                报告的文字：切片、树脂、缩略图和配置编辑（八种语言）
│   ├── server_ui.rs                             服务器设置、连接状态和登录，基于套件的共用面板
│   ├── shade.rs                                 3D 视图的实体外观：着色多边形、热床、标准视图和拾取
│   ├── shot.rs                                  窗口的图片模式（--shot）及其写出的 PNG 文件
│   ├── slice_job.rs                             后台切片和进度条的估算
│   ├── studio.rs                                “准备”标签页的工作台：零件、相机、后台切片、警告和预估
│   ├── userkeys.rs                              用户为其他菜单项指定的按键
│   ├── view.rs                                  把网格变成预览线条的轨道相机
│   └── gui.rs                                   窗口（egui，gui 特性）：工具栏、面板、3D 视图和操作传达
├── tests/
│   ├── end_to_end.rs                            从模型到程序再到模拟打印机的测试
│   ├── bambu_direct.rs                          通过 TLS 对模拟打印机的直接连接
│   ├── bambu_upload.rs                          通过 TLS 对模拟打印机的上传、项目启动和摄像头
│   ├── wss_link.rs                              在本机 TLS 服务器上测试安全连接
│   ├── my_printers.rs                           用本机测试服务器测试自有打印机
│   ├── eh3dfile.rs                              套件项目的测试
│   ├── examples.rs                              测试 examples/ 中的文件能配合命令使用
│   ├── fuzz.rs                                  固定种子的模糊测试：截断、损坏和恶意文件
│   ├── readme.rs                                测试 README 所述属实：测试数量和命令
│   ├── safety.rs                                测试目录中任何打印机的温度都不会超过其上限
│   └── reqs.rs                                  需求登记表的测试
├── examples/
│   ├── cube-20mm.stl                            20 毫米立方体（文本 STL）
│   ├── cube-20mm.obj                            同一个立方体（OBJ）
│   ├── phoenix-3dp.cfg                          含所有键及其默认值的设置文件
│   ├── my-printer.cfg                           手写的打印机配置（一台 Klipper 机器）
│   ├── job-safe.gcode                           遵守该配置上限的程序
│   ├── job-too-hot.gcode                        有两行超过上限的程序
│   ├── start-prime-line.gcode                   自定义起始行示例
│   ├── end-park.gcode                           自定义结束行示例
│   └── bambu-capture.json                       手写的 Bambu Lab 消息记录
├── docs/
│   ├── REQUIREMENTS.md                          需求登记表：每项的状态、证据和测试
│   ├── SCOPE.md                                 用途、不做什么以及永远不由它决定的事
│   ├── STATUS.md                                已有的、缺少的和仍未决定的
│   ├── THREAT_MODEL.md                          威胁模型：保护什么、不信任什么
│   ├── ARCHITECTURE.md                          按 crate 说明程序
│   ├── ROADMAP.md                               从基础到完整程序的九个步骤
│   ├── NOT_YET.md                               尚未完成的内容及各部分的需求
│   ├── SERVER.md                                程序如何与 EH3D 服务器配合
│   ├── architecture.json                        架构图数据
│   └── structure.json                           结构图数据
├── tools/                                       CI 检查、README 检查和图片工具
├── images/                                      图标和徽标、横幅图、两张示意图和工作区图片
├── .github/                                     CI 与发布工作流、议题和拉取请求模板
├── eh3d.project.json                            清单：版本、角色、成熟度和构建命令
├── Cargo.toml                                   工作区及其 crate
├── rust-toolchain.toml                          固定的 Rust 工具链
├── CHANGELOG.md                                 每个版本的变更
├── AGENTS.md                                    修改本仓库的人需要遵守的规则
├── SECURITY.md SUPPORT.md                       如何报告漏洞以及在哪里提问
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   如何贡献、行为准则和许可证
```

</details>

## 🗺️ 路线图与已知限制

**目前已知的限制**

* 切片器很小：支撑是简易的（直立支撑，或 `support_style = tree` 的树状支撑，从未实际打印；界面层只是排得更密的线），桥接没有调校，多材料仅按高度切换（没有在表面上涂绘颜色），也没有用它在打印机上打印过。
* 还没有连接过任何打印机，包括 Bambu Lab A1 和 P1S；每个配置都标为 `verified = false`。
* 3MF 读取器读取网格、组件和生产扩展、整个三角形的涂色以及耗材槽位；修改器、支撑屏蔽等区域会被略去，三角形局部的涂色不会读取。其他程序的项目绝不修改。
* Moonraker 和 OctoPrint 驱动使用明文 HTTP 传输，仅对本机端口和模拟器测试；仅固定证书的 `https://` 地址使用 TLS（`myprinters_tls`，默认关闭）；Moonraker 的 WebSocket 推送、OctoPrint 的 SockJS 推送和服务器的事件流只接触过内存中的服务器。Bambu 连接无论直接还是经服务器都只见过模拟器：从未读取或指挥真实打印机，文件上传和摄像头同样只见过该模拟器，也不包含 Bambu 云。
* 窗口（套件可停靠框架中的五个工作区）还没有人在屏幕上看过；README 中的图片是由其模型生成的示意图。

**下一步**

* H1：在屏幕上试用 3D 查看器的 wgpu 绘制（已可构建，默认关闭）和网格修复。
* H2：在真机上打印的校准立方体（网格和螺旋体填充、接缝、可变线宽、桥接和简易支撑已编写，并用固定种子的形状测试过）。
* H3：带继承的配置编辑器，以及配置与服务器的同步。
* H4 至 H6：自适应层高、其余质量设置、高级填充、支撑涂绘、树状支撑的打印试验（用 `support_style = tree` 切片，默认关闭），以及颜色涂绘。
* H7：在真实打印机上的 WebSocket 推送（已写好，仅用内存中的服务器测试过）、直接连接上的第一台真实打印机，包括文件上传和摄像头（两者均已写好，仅用模拟器测试）。PrusaLink 和 Duet 的驱动已经写好，但只接触过本仓库里写的内存中的打印机。
* H8：有真实机器证据的配置（Bambu Lab A1 和 P1S 是计划中的首批）、在真实机器上打印的引导式校准（命令 `calibrate` 会写出它们，但尚未打印过）以及不只看零件包围盒而是看形状的碰撞模拟（热床分板和逐个零件依次打印的顺序目前只针对包围盒）。完整计划见 `docs/ROADMAP.md`。

## 🌍 语言

README 和文本提供英语、西班牙语、法语、意大利语、德语、汉语、日语和欧洲葡萄牙语版本。

## 🔗 相关项目

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON): 共享的 crate，其中包括服务器的通用客户端
* [EH3D-SERVER](https://github.com/JuanenRac/EH3D-SERVER): 套件的服务器，打印机、队列和权限预计放在这里
* [EH3D-STUDIO](https://github.com/JuanenRac/EH3D-STUDIO): 套件的配置面板
* [EH3D-PHOENIX-LASER](https://github.com/JuanenRac/EH3D-PHOENIX-LASER): 激光雕刻和切割，同一家族的姊妹程序
* [EH3D-PHOENIX-PNP](https://github.com/JuanenRac/EH3D-PHOENIX-PNP): 贴片机（拾取与放置），同一家族的姊妹程序
* [EH3D-SUITE-LAUNCHER](https://github.com/JuanenRac/EH3D-SUITE-LAUNCHER): 查找并启动套件中各程序的中心

## 📚 文档

* [变更日志](CHANGELOG.md)
* [范围](docs/SCOPE.md)： 程序的用途、不做什么，以及永远不由它决定的事。
* [需求](docs/REQUIREMENTS.md)： 功能登记表、每项的状态以及证明它的测试。
* [状态](docs/STATUS.md)： 已有的、缺少的和仍未决定的。
* [威胁模型](docs/THREAT_MODEL.md)： 程序保护什么、不信任什么以及仍未解决的问题。
* [暂不包含](docs/NOT_YET.md)： 本版本暂不包含的好想法。
* [修改仓库的规则](AGENTS.md)： 修改本仓库的人需要遵守的规则。
* [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): 程序架构，按 crate 说明
* [docs/ROADMAP.md](docs/ROADMAP.md): 路线图：从基础到完整程序的九个步骤
* [docs/SERVER.md](docs/SERVER.md): 程序如何与 EH3D 服务器配合
* [docs/architecture.json](docs/architecture.json): 两张图的数据

## 🤝 参与贡献与社区

* 提交拉取请求前请运行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 和 `python -I tools/ci_validate.py`：必须全部通过。见 [CONTRIBUTING.md](CONTRIBUTING.md) 和[行为准则](CODE_OF_CONDUCT.md)。
* README 有八种语言：修改文字要在八个文件中同时进行，两张图由 `tools/make_architecture.py` 和 `tools/make_structure.py` 根据 `docs/architecture.json` 和 `docs/structure.json` 绘制。
* 请私下报告漏洞：[SECURITY.md](SECURITY.md)。问题、想法和报告：electrohobby3d@gmail.com（[SUPPORT.md](SUPPORT.md)）。

## 👤 作者

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 许可证

软件：GPL-3.0-or-later。见 [LICENSE](LICENSE)。套件的硬件设计使用 CERN OHL-S。
