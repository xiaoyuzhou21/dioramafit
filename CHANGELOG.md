# Changelog

All notable changes to dioramafit are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and the project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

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
