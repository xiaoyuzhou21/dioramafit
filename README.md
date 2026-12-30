**🌐 语言 / Language：[简体中文](README.md) | [English](README.en.md)**

# dioramafit

> 🧭 **统一入口**：这个小工具现在收在 [守验 guardvet](https://github.com/xiaoyuzhou21/guardvet) 一个入口里
> （`guardvet make diorama`；一个二进制 + 一个 MCP 服务器 + 一个路由 Skill，全部工具清单与安装方法都在里面）。
> 本仓保留、照常可用，维护降频为周巡检，修 bug 和真实反馈照样欢迎。
> 主线在 [pipefit](https://github.com/xiaoyuzhou21/pipefit)，主推 [unpackvet](https://github.com/xiaoyuzhou21/unpackvet)。

**给一个种子，还你一座微缩岛屿** —— 一个零依赖的 Rust 命令行工具，用种子程序化生成微缩岛屿景观，输出 GLB 模型、等距 PNG 预览和 JSON 摘要，并提供 MCP 与 SKILL 支持，方便 AI agent 调用。

```bash
dioramafit --seed 42 --theme harbor-night -o city.glb --preview city.png --json
```

![夜港种子 2026](docs/gallery/harbor-night-seed2026.png)

## 画廊：一颗种子，一座岛

换种子、换主题，就是另一座岛。下面每张图都是一条命令生成的，种子写在图注里，你可以原样复现：

| 夜港 · 种子 888 | 森林白日 · 种子 888 |
| --- | --- |
| ![夜港种子888](docs/gallery/harbor-night-seed888.png) | ![森林种子888](docs/gallery/forest-day-seed888.png) |
| 沙漠绿洲 · 种子 7 | 雪原 · 种子 888 |
| ![沙漠种子7](docs/gallery/desert-seed7.png) | ![雪原种子888](docs/gallery/snow-seed888.png) |
| 秋日枫红 · 种子 42 | 森林白日 · 种子 2026 |
| ![秋日种子42](docs/gallery/autumn-seed42.png) | ![森林种子2026](docs/gallery/forest-day-seed2026.png) |
| 雪原 · 种子 7 | 秋日枫红 · 种子 888 |
| ![雪原种子7](docs/gallery/snow-seed7.png) | ![秋日种子888](docs/gallery/autumn-seed888.png) |

复现任意一张（以夜港 888 为例，画廊图为 `--size 15`，主图为 `--size 11`）：

```bash
dioramafit --seed 888 --theme harbor-night --size 15 -o island.glb --preview island.png
```

## 安装（一键 / 让 AI 装 / 手动）

macOS / Linux 一行搞定（自动识别系统、校验 SHA256、装到 `~/.local/bin`，不用 sudo）：

```sh
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/dioramafit/main/install.sh | sh
```

Windows PowerShell：

```powershell
irm https://raw.githubusercontent.com/xiaoyuzhou21/dioramafit/main/install.ps1 | iex
```

**不想用命令行？** 有[桌面 App](https://github.com/xiaoyuzhou21/dioramafit/releases/tag/v0.1.4)：填种子选主题点一下生成（macOS 双架构 / Windows / Linux，未签名，首次打开方式见 Release 说明）。


> 不放心 `curl | sh` 很正常：脚本很短，先打开 [install.sh](install.sh) 看完再跑，或者到 [Releases](https://github.com/xiaoyuzhou21/dioramafit/releases) 手动下载对应系统的包并核对 `SHA256SUMS.txt`。装好后运行 `dioramafit --version` 验证。

**让 AI 帮你装**——把这一句话复制给你的 AI agent：

> 请帮我安装 dioramafit：从 https://github.com/xiaoyuzhou21/dioramafit 的最新 Release 下载适合我系统的版本，校验 SHA256，装到 PATH 并运行 `dioramafit --version` 验证，装好告诉我怎么用（一句话：种子生成微缩岛屿：`dioramafit --seed 42 --theme harbor-night`）。

有 Rust 工具链也可以从 [crates.io](https://crates.io/crates/dioramafit) 装：`cargo install dioramafit`。

## 它能做什么

- **种子生成**：一个整数种子即可确定性地生成一座微缩岛屿——地形、水面、建筑、树木与小物件排布在一张小网格上。
- **GLB 输出**：场景导出为二进制 glTF（`.glb`）文件，可在任何 glTF 查看器、游戏引擎或支持导入 glTF 的 3D 工具中打开。
- **等距 PNG 预览**：直接渲染一张预览图，不用打开 3D 查看器就能看到效果（agent 也能看图验收）。
- **JSON 摘要**：加上 `--json` 后，会输出本次运行的机器可读摘要（种子、主题、尺寸、写出的文件），方便脚本和 agent 解析。
- **为 agent 而备**：内置 MCP 支持并附带 `SKILL.md`，AI agent 可以把生成微缩岛屿当作一次工具调用，而不是盲目拼命令行。
- **零依赖**：单个自包含的 Rust 二进制文件，无需运行时、无需下载素材、无需联网。

## 安装

从 [Releases](https://github.com/xiaoyuzhou21/dioramafit/releases) 页面下载预编译二进制（当前版本：**v0.1.4**）。v0.1.4 的发布资产如下：

| 平台 | 资产文件 |
| --- | --- |
| Linux（x86_64） | `dioramafit-v0.1.4-linux-x86_64.tar.gz` |
| Linux（arm64） | `dioramafit-v0.1.4-linux-arm64.tar.gz` |
| macOS（Apple Silicon，arm64） | `dioramafit-v0.1.4-macos-arm64.tar.gz` |
| macOS（Intel，x86_64） | `dioramafit-v0.1.4-macos-x86_64.tar.gz` |
| Windows（x86_64） | `dioramafit-v0.1.4-windows-x86_64.zip` |
| 桌面 App（macOS） | `dioramafit_0.1.4_aarch64.dmg` / `dioramafit_0.1.4_x64.dmg` |
| 桌面 App（Windows） | `dioramafit_0.1.4_x64-setup.exe` / `dioramafit_0.1.4_x64_en-US.msi` |
| 桌面 App（Linux） | `dioramafit_0.1.4_amd64.deb` / `dioramafit_0.1.4_amd64.AppImage` |
| 离线演示页 | `dioramafit-demo.html` |
| 校验和 | `SHA256SUMS.txt` |

每个压缩包内含一个同名文件夹（例如 `dioramafit-v0.1.4-linux-x86_64/`），里面是 `dioramafit` 二进制（Windows 为 `dioramafit.exe`）及 LICENSE 与中英 README。Linux/macOS 上：

```bash
tar -xzf dioramafit-v0.1.4-linux-x86_64.tar.gz
cd dioramafit-v0.1.4-linux-x86_64
chmod +x ./dioramafit
./dioramafit --version
```

（压缩包与文件夹名换成你平台的那份。）Windows 上解压 `dioramafit-v0.1.4-windows-x86_64.zip`，运行解压文件夹内的 `dioramafit.exe`。下载后可在资产所在目录用 `sha256sum -c SHA256SUMS.txt`（macOS：`shasum -a 256 -c SHA256SUMS.txt`）校验。`dioramafit-demo.html` 是自包含的离线演示页，用浏览器打开即可，无需安装（源码：[`demo/index.html`](demo/index.html)）。

也可以用 Rust 工具链从源码构建：

```bash
git clone https://github.com/xiaoyuzhou21/dioramafit.git
cd dioramafit
cargo build --release
```

二进制体积：**493,984 字节**（Linux x86_64 release，strip 后实测）——零依赖、无网络。

## 用法

```bash
# 夜港主题，种子 42，带预览与 JSON 摘要
dioramafit --seed 42 --theme harbor-night -o city.glb --preview city.png --json

# 一座更大的森林岛
dioramafit --seed 7 --theme forest-day --size 17 -o forest.glb --preview forest.png

# 只要模型，不要预览
dioramafit --seed 123 --theme snow -o winter.glb --no-preview
```

| 选项 | 含义 | 默认值 |
| --- | --- | --- |
| `--seed <n>` | 决定整个场景的无符号 64 位整数种子 | `42` |
| `--theme <name>` | 场景主题（见下表） | `harbor-night` |
| `--size <n>` | 岛屿网格尺寸，范围 7–21 | `11` |
| `-o`、`--out <file.glb>` | 输出 GLB 模型路径 | `diorama.glb` |
| `--preview <file.png>` | 把等距 PNG 预览图写到此路径 | 默认开启：`--out` 路径换成 `.png` 后缀 |
| `--no-preview` | 不写 PNG 预览图 | 关闭（即默认写预览） |
| `--manifest <file.json>` | 同时把 JSON manifest 写到此文件 | —（不写） |
| `--json` | 把 JSON manifest 输出到 stdout（代替文字摘要） | 关闭 |
| `--lang <zh\|en>` | 帮助、摘要与错误信息的界面语言 | 跟随 locale（`LC_ALL` > `LC_MESSAGES` > `LANG`，含 `zh` 即中文） |
| `themes` | 子命令：列出可用主题（`themes --json` 输出 JSON） | — |
| `--version` | 输出版本号并退出 | — |
| `--help` | 输出帮助并退出 | — |

所以直接运行 `dioramafit` 会写出 `diorama.glb` 与其预览图 `diorama.png`（种子 42、`harbor-night`、尺寸 11）。

你所用构建的确切选项列表，以 `dioramafit --help` 为准。界面双语：`--lang zh` / `--lang en` 放在任意位置（含与 `--help` 同用）优先，不指定则跟随系统 locale；JSON 字段名两种语言下都保持英文。离线演示页中文默认，带 English 切换按钮。

## 主题

| 主题 | 氛围 |
| --- | --- |
| `harbor-night` | 夜幕下的小港镇：码头、亮着灯的窗、深色水面 |
| `forest-day` | 白日的绿色岛屿：树木、小路、村舍 |
| `desert` | 沙地、岩石与稀疏的旱地物件，明亮天空下 |
| `snow` | 安静的冬日岛屿：积雪的地面与屋顶 |
| `autumn` | 枫红圆树与金色草甸，低阳下的秋日小村 |

## 确定性种子

种子就是全部配方。在同一版本 dioramafit 上，相同的 `--seed`、`--theme` 与 `--size` 永远生成相同的岛屿布局，因此场景易于分享、复现、对比与回归测试：分享命令行即可，不必分享文件。三个输入中改动任何一个，就会得到一座不同的岛。注意生成细节可能随版本演进；当精确复现很重要时，请锁定 dioramafit 版本。

## MCP

dioramafit 可以作为 MCP（Model Context Protocol）服务器使用，把微缩岛屿生成暴露为一个工具，供支持 MCP 的 agent 与编辑器直接调用。该工具的输入与命令行一致——`seed`、`theme`、`size`、输出 GLB 路径与可选的预览路径——并返回所生成内容的 JSON 摘要，agent 生成场景后立刻知道模型与预览落在哪里。用 `dioramafit mcp` 启动（stdio JSON-RPC），工具名为 `diorama_generate`。服务器会协商 MCP 协议版本（支持 `2024-11-05`、`2025-03-26`），对畸形输入严格处理：非法 UTF-8、JSON 重复键、非对象消息、超过 1 MiB 的消息都会得到 JSON-RPC 错误回复，而不会终止会话。

## SKILL

仓库附带 [`SKILL.md`](SKILL.md)，说明 AI agent 应如何使用 dioramafit：何时该用它、确切的命令形式、主题与尺寸约束，以及如何读取 JSON 摘要与预览图来验收结果。把你的 agent 框架指向该 skill 文件，或将其复制到 agent 的 skills 目录即可。

## 它不做什么

诚实边界，先说在前面：

- **不是 Blender 的替代品。** dioramafit 只从种子生成一种特定场景——微缩岛屿景观。它不是通用 3D 建模、渲染或场景创作工具。
- **无雕刻、无动画。** 没有网格编辑、雕刻、绑定或动画功能，输出是静态场景。
- **不宣称可打印。** GLB 是为查看与导入 glTF 工具而做的，未按 3D 打印设计或测试，也不宣称可打印，且没有 STL 导出。
- **多盒体拼装几何。** GLB 由许多简单的盒体部件（建筑、树木、地形块、小物件）拼装而成。这种块状的玩具感既是它的美学，也是它的几何上限。

## 小型 Rust 工具组合的一员

dioramafit 是一个小型、单用途、对 agent 友好的 Rust 工具家族成员：

- [pipefit](https://github.com/xiaoyuzhou21/pipefit) —— 为 CLI 的 agent 友好度打分
- [enclofit](https://github.com/xiaoyuzhou21/enclofit) —— 参数化外壳 STL 生成
- [unpackvet](https://github.com/xiaoyuzhou21/unpackvet) —— 解压前检查压缩包
- [sendvet](https://github.com/xiaoyuzhou21/sendvet) —— 发送前检查 Office 文档泄漏风险
- [allowvet](https://github.com/xiaoyuzhou21/allowvet) —— 跨 Claude/Codex/Cursor 审计 agent 放行规则

## 许可证

MIT。见 [LICENSE](LICENSE)。版本历史见 [CHANGELOG.md](CHANGELOG.md)。

## MCP Registry

- MCP Registry name: `mcp-name: io.github.xiaoyuzhou21/dioramafit`
- 作为 MCP 服务器运行 / Run as an MCP server (stdio): `dioramafit mcp`
