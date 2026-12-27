# Changelog

All notable changes to dioramafit are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and the project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.2] - 2026-12-28

### Added

- Fifth theme, `autumn`: maple-red round trees, golden meadows,
  fallen-leaf patches, a great maple landmark, and a low sun in the
  preview. Available everywhere the other themes are: CLI `--theme`,
  MCP `diorama_generate`, the offline demo page, and the desktop app
  source.

Existing themes are unchanged (same `algo_version` 1): at seed 42
all four pre-existing themes produce GLBs identical to v0.1.1 apart
from the embedded generator version string, and pixel-identical
previews (only the PNG `Software` text chunk changes).

## [0.1.1] - 2026-12-28

### Fixed

- MCP stdio server no longer dies on a malformed line: invalid UTF-8,
  invalid JSON (including duplicate object keys, now rejected by the
  parser instead of silently taking the first value), and messages
  over 1 MiB each get a `-32700` parse-error reply and the session
  continues. Non-object messages (including JSON-RPC batch arrays)
  get `-32600` instead of being silently dropped.
- MCP `initialize` negotiates the protocol version: supported
  revisions (`2024-11-05`, `2025-03-26`) are echoed, anything else
  is answered with the latest supported revision instead of echoing
  an unknown version back.

Seed generation is unchanged (same `algo_version`); identical
seed/theme/size still produces byte-identical GLB/PNG output.

## [0.1.0] - 2026-12-28

### Added

- Initial release: zero-dependency Rust binary that generates seeded
  miniature island dioramas.
- CLI: `--seed`, `--theme`, `--size` (7..=21), `-o/--out`, `--preview`,
  `--no-preview`, `--manifest`, `--json`; `themes` and `mcp`
  subcommands; `--help` / `--version`. Strict parameter validation
  (exit 2, nothing written) and atomic output writes.
- Four themes: `harbor-night` (lighthouse + dock), `forest-day`
  (great tree), `desert` (adobe oasis + well), `snow` (snowman).
- Hand-written GLB writer: Y-up baked axis conversion, linear
  `COLOR_0` vertex colours via an sRGB LUT, `KHR_materials_unlit`,
  retained normals, automatic u16/u32 indices, seed/theme/algo_version
  in `asset.extras`.
- Hand-written isometric PNG preview: z-buffer rasterizer sharing the
  GLB's baked three-face shading, indexed colour (≤256), per-row
  filter selection, fixed-Huffman DEFLATE with stored-block fallback,
  seed/theme tEXt provenance, no timestamps.
- MCP stdio server (`dioramafit mcp`) exposing `diorama_generate`
  with structured manifest results; writes only to caller-specified
  paths.
- Deterministic generation (splitmix64 + integer value noise):
  identical seed/theme/size gives byte-identical files.
