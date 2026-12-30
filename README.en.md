**🌐 语言 / Language：[简体中文](README.md) | [English](README.en.md)**

# dioramafit

> 🧭 **One entry point**: this tool is now collected under
> [guardvet](https://github.com/xiaoyuzhou21/guardvet) (`guardvet make diorama`; one binary + one MCP server +
> one routing Skill, with the full tool index and install guide).
> This repo stays and remains usable; maintenance is now a slower weekly pass —
> bug fixes and real-world reports still welcome. Main line:
> [pipefit](https://github.com/xiaoyuzhou21/pipefit) · Featured:
> [unpackvet](https://github.com/xiaoyuzhou21/unpackvet).

**One seed in, a tiny island diorama out** — a zero-dependency Rust CLI that procedurally generates a miniature island scene and writes it as a GLB model, an isometric PNG preview, and a JSON summary, with MCP and SKILL support for AI agents.

```bash
dioramafit --seed 42 --theme harbor-night -o city.glb --preview city.png --json
```

![Harbor night, seed 2026](docs/gallery/harbor-night-seed2026.png)

## Gallery: one seed, one island

Change the seed or the theme and you get a different island. Every image below came from a single command, and the seed is in the caption so you can reproduce it exactly:

| Harbor night · seed 888 | Forest day · seed 888 |
| --- | --- |
| ![Harbor seed 888](docs/gallery/harbor-night-seed888.png) | ![Forest seed 888](docs/gallery/forest-day-seed888.png) |
| Desert oasis · seed 7 | Snow · seed 888 |
| ![Desert seed 7](docs/gallery/desert-seed7.png) | ![Snow seed 888](docs/gallery/snow-seed888.png) |
| Autumn maple · seed 42 | Forest day · seed 2026 |
| ![Autumn seed 42](docs/gallery/autumn-seed42.png) | ![Forest seed 2026](docs/gallery/forest-day-seed2026.png) |
| Snow · seed 7 | Autumn maple · seed 888 |
| ![Snow seed 7](docs/gallery/snow-seed7.png) | ![Autumn seed 888](docs/gallery/autumn-seed888.png) |

Reproduce any of them (harbor 888 shown; gallery images use `--size 15`, the hero uses `--size 11`):

```bash
dioramafit --seed 888 --theme harbor-night --size 15 -o island.glb --preview island.png
```

## Install (one line / let your AI do it / manual)

macOS / Linux, one line (detects OS/arch, verifies SHA256, installs to `~/.local/bin`, no sudo):

```sh
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/dioramafit/main/install.sh | sh
```

Windows PowerShell:

```powershell
irm https://raw.githubusercontent.com/xiaoyuzhou21/dioramafit/main/install.ps1 | iex
```

**No command line?** Grab the [desktop app](https://github.com/xiaoyuzhou21/dioramafit/releases/tag/v0.1.4): type a seed, pick a theme, click (macOS both archs / Windows / Linux, unsigned — see release notes for first-open steps).


> Wary of `curl | sh`? Fair. The script is short — read [install.sh](install.sh) first, or grab the package for your OS from [Releases](https://github.com/xiaoyuzhou21/dioramafit/releases) and check it against `SHA256SUMS.txt`. Verify with `dioramafit --version`.

**Let your AI install it** — paste this one sentence to your AI agent:

> Please install dioramafit for me: download the build for my OS from the latest Release at https://github.com/xiaoyuzhou21/dioramafit, verify its SHA256, put it on my PATH, run `dioramafit --version` to verify, then tell me how to use it (in one line: generate a miniature island from a seed: `dioramafit --seed 42 --theme harbor-night`).

With a Rust toolchain, install from [crates.io](https://crates.io/crates/dioramafit): `cargo install dioramafit`.

## What it does

- **Seeded generation**: a single integer seed deterministically lays out a miniature island — terrain, water, buildings, trees, and props arranged on a small grid.
- **GLB output**: the scene is exported as a binary glTF (`.glb`) file you can open in any glTF viewer, game engine, or 3D tool that imports glTF.
- **Isometric PNG preview**: a rendered preview image so you (or an agent) can see the result without opening a 3D viewer.
- **JSON summary**: with `--json`, a machine-readable summary of the run (seed, theme, size, and the files written) is printed for scripts and agents.
- **Agent-ready**: ships with MCP support and a `SKILL.md`, so AI agents can generate dioramas as a tool call instead of shelling out blindly.
- **Zero dependencies**: a single self-contained Rust binary. No runtime, no assets to download, no network access needed.

## Install

Download a prebuilt binary from the [Releases](https://github.com/xiaoyuzhou21/dioramafit/releases) page (current version: **v0.1.4**). The v0.1.4 release assets are:

| Platform | Asset |
| --- | --- |
| Linux (x86_64) | `dioramafit-v0.1.4-linux-x86_64.tar.gz` |
| Linux (arm64) | `dioramafit-v0.1.4-linux-arm64.tar.gz` |
| macOS (Apple Silicon, arm64) | `dioramafit-v0.1.4-macos-arm64.tar.gz` |
| macOS (Intel, x86_64) | `dioramafit-v0.1.4-macos-x86_64.tar.gz` |
| Windows (x86_64) | `dioramafit-v0.1.4-windows-x86_64.zip` |
| Desktop app (macOS) | `dioramafit_0.1.4_aarch64.dmg` / `dioramafit_0.1.4_x64.dmg` |
| Desktop app (Windows) | `dioramafit_0.1.4_x64-setup.exe` / `dioramafit_0.1.4_x64_en-US.msi` |
| Desktop app (Linux) | `dioramafit_0.1.4_amd64.deb` / `dioramafit_0.1.4_amd64.AppImage` |
| Offline demo page | `dioramafit-demo.html` |
| Checksums | `SHA256SUMS.txt` |

Each archive contains a folder (for example `dioramafit-v0.1.4-linux-x86_64/`) holding the `dioramafit` binary (`dioramafit.exe` on Windows) plus LICENSE and the READMEs. On Linux/macOS:

```bash
tar -xzf dioramafit-v0.1.4-linux-x86_64.tar.gz
cd dioramafit-v0.1.4-linux-x86_64
chmod +x ./dioramafit
./dioramafit --version
```

(Use your platform's archive and folder names.) On Windows, unzip `dioramafit-v0.1.4-windows-x86_64.zip` and run `dioramafit.exe` inside the extracted folder. Verify downloads against `SHA256SUMS.txt` with `sha256sum -c SHA256SUMS.txt` (macOS: `shasum -a 256 -c SHA256SUMS.txt`) in the folder containing the downloaded assets. `dioramafit-demo.html` is a self-contained offline demo page — open it in a browser, no install needed (source: [`demo/index.html`](demo/index.html)).

Or build from source with a Rust toolchain:

```bash
git clone https://github.com/xiaoyuzhou21/dioramafit.git
cd dioramafit
cargo build --release
```

Binary size: **493,984 bytes** (Linux x86_64 release, stripped, measured) — zero dependencies, no network.

## Usage

```bash
# Harbor at night, seed 42, with preview and JSON summary
dioramafit --seed 42 --theme harbor-night -o city.glb --preview city.png --json

# A larger forest island
dioramafit --seed 7 --theme forest-day --size 17 -o forest.glb --preview forest.png

# Just the model, no preview
dioramafit --seed 123 --theme snow -o winter.glb --no-preview
```

| Option | Meaning | Default |
| --- | --- | --- |
| `--seed <n>` | Unsigned 64-bit integer seed that determines the whole scene | `42` |
| `--theme <name>` | Scene theme (see table below) | `harbor-night` |
| `--size <n>` | Island grid size, from 7 to 21 | `11` |
| `-o`, `--out <file.glb>` | Output GLB model path | `diorama.glb` |
| `--preview <file.png>` | Write an isometric PNG preview to this path | on: the `--out` path with its extension replaced by `.png` |
| `--no-preview` | Skip the PNG preview | off (preview is written) |
| `--manifest <file.json>` | Also write the JSON manifest to this file | — (not written) |
| `--json` | Print the JSON manifest to stdout instead of a summary | off |
| `--lang <zh\|en>` | Interface language for help, summary and errors | follows the locale (`LC_ALL` > `LC_MESSAGES` > `LANG`; containing `zh` means Chinese) |
| `themes` | Subcommand: list the available themes (`themes --json` for JSON) | — |
| `--version` | Print the version and exit | — |
| `--help` | Print the help text and exit | — |

So a bare `dioramafit` writes `diorama.glb` plus its preview `diorama.png` (seed 42, `harbor-night`, size 11).

Run `dioramafit --help` for the authoritative option list of your build. The interface is bilingual: `--lang zh` / `--lang en` anywhere (including with `--help`) wins, otherwise it follows your locale; JSON field names stay English either way. The offline demo page is Chinese by default with an English toggle.

## Themes

| Theme | Mood |
| --- | --- |
| `harbor-night` | A small harbor town after dark: docks, lit windows, dark water |
| `forest-day` | Green island in daylight: trees, paths, cottages |
| `desert` | Sand, rock, and sparse dry-land props under a bright sky |
| `snow` | A quiet winter island: snow-covered ground and roofs |
| `autumn` | Maple-red round trees and golden meadows under a low sun |

## Deterministic seeds

The seed is the whole recipe. The same `--seed`, `--theme`, and `--size` on the same version of dioramafit always produce the same island layout, so a scene is easy to share, reproduce, diff, and regression-test: share the command line, not the file. Change any one of the three inputs and you get a different island. Note that generation details may evolve between versions, so pin the dioramafit version when exact reproducibility matters.

## MCP

dioramafit can be used as an MCP (Model Context Protocol) server, exposing diorama generation as a tool that MCP-capable agents and editors can call directly. The tool takes the same inputs as the CLI — `seed`, `theme`, `size`, output GLB path, and optional preview path — and returns the JSON summary of what was generated, so an agent can generate a scene and immediately know where the model and preview landed. Start it with `dioramafit mcp` (stdio JSON-RPC); the tool is `diorama_generate`. The server negotiates the MCP protocol version (supported: `2024-11-05`, `2025-03-26`) and is strict about malformed input: invalid UTF-8, duplicate JSON keys, non-object messages, and messages over 1 MiB get a JSON-RPC error reply instead of ending the session.

## SKILL

The repository ships a [`SKILL.md`](SKILL.md) describing how an AI agent should use dioramafit: when to reach for it, the exact command shape, the theme and size constraints, and how to read the JSON summary and preview to verify the result. Point your agent framework at the skill file, or copy it into your agent's skills directory.

## What it does not do

Honest boundaries, up front:

- **Not a Blender replacement.** dioramafit generates one specific kind of scene — a miniature island diorama — from a seed. It is not a general-purpose 3D modeling, rendering, or scene-authoring tool.
- **No sculpting, no animation.** There is no mesh editing, sculpting, rigging, or animation. The output is a static scene.
- **Not claimed printable.** The GLB is made for viewing and importing into glTF-aware tools. It is not designed, tested, or claimed as a 3D-printable model, and there is no STL export.
- **Box-assembled geometry.** The GLB is assembled from many simple box-shaped parts (buildings, trees, terrain blocks, props). That chunky, toy-like look is the aesthetic — and also the limit of the geometry.

## Part of a small Rust tool portfolio

dioramafit is one of a family of small, single-purpose, agent-friendly Rust tools:

- [pipefit](https://github.com/xiaoyuzhou21/pipefit) — scores how agent-friendly a CLI is
- [enclofit](https://github.com/xiaoyuzhou21/enclofit) — parametric enclosure STL generation
- [unpackvet](https://github.com/xiaoyuzhou21/unpackvet) — checks archives before extraction
- [sendvet](https://github.com/xiaoyuzhou21/sendvet) — checks Office documents for leaks before sending
- [allowvet](https://github.com/xiaoyuzhou21/allowvet) — audits agent allow-rules across Claude/Codex/Cursor

## License

MIT. See [LICENSE](LICENSE). Release history: [CHANGELOG.md](CHANGELOG.md).
