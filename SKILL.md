---
name: dioramafit
description: Generate seeded miniature island/village dioramas as GLB + isometric PNG preview + JSON manifest with one zero-dependency Rust binary, via CLI or MCP. Use when an agent needs a small stylised 3D island scene, a deterministic procedural diorama asset, or a preview image of one.
---

# dioramafit

`dioramafit` turns a seed into a miniature island diorama: terrain,
water, shore, trees, rocks, houses with lit windows, and a theme
landmark (lighthouse + dock, great tree, oasis well, or snowman;
the autumn theme reuses the great tree as a maple).
One command writes:

- a **GLB** model (binary glTF 2.0, Y-up, baked vertex colours,
  `KHR_materials_unlit`, normals retained),
- an **isometric PNG preview** (1024×768, indexed colour, ≤256 colours),
- a **JSON manifest** (stdout with `--json`, and/or a file with
  `--manifest`).

It is a single zero-dependency Rust binary. It is **not** a Blender
replacement and does not claim printability: geometry is axis-aligned
voxel-style boxes with flat baked shading, no textures, no animation.

## Determinism

The same `--seed` / `--theme` / `--size` always produces
**byte-identical** GLB and PNG files, on every platform. Generation is
integer arithmetic (splitmix64 + integer value noise); no timestamps
are embedded anywhere. The GLB `asset.extras` records
`seed`, `theme`, `size`, and `algo_version` (currently `1`), and the
PNG carries `Seed` / `Theme` / `Size` tEXt chunks, so any asset can be
traced back to the exact command that made it.

## CLI

```sh
dioramafit --seed 42 --theme harbor-night --size 11 -o city.glb --preview city.png
dioramafit --seed 7 --theme snow -o village.glb --json
dioramafit themes            # list themes
dioramafit themes --json
dioramafit --help
```

| Option | Default | Notes |
| --- | --- | --- |
| `--seed <N>` | `42` | Unsigned 64-bit integer |
| `--theme <NAME>` | `harbor-night` | `harbor-night`, `forest-day`, `desert`, `snow`, `autumn` |
| `--size <N>` | `11` | Island grid size, 7..=21 |
| `-o`, `--out <PATH>` | `diorama.glb` | GLB output path |
| `--preview <PATH>` | `--out` with `.png` extension | Isometric PNG preview |
| `--no-preview` | off | Skip the preview |
| `--manifest <PATH>` | — | Also write the JSON manifest to a file |
| `--json` | off | Print the manifest as JSON instead of a summary |
| `--lang <zh\|en>` | locale | Interface language (help/summary/errors/MCP descriptions); JSON field names stay English |

`--flag=value` forms are accepted. Parameters are validated strictly
*before* anything is written: unknown flags, missing values, duplicate
flags, out-of-range seed/size, unknown themes, identical output paths,
or a missing output directory all exit with code **2** and write
nothing (no partial files, no temp files left behind). I/O failures
exit **1**. Outputs are written via temporary files renamed into place.

### Manifest

```json
{"seed":42,"theme":"harbor-night","size":11,"algo_version":1,
 "generator":"dioramafit 0.1.2","boxes":289,"triangles":3468,
 "colors":62,"houses":9,"trees":13,"glb_bytes":209344,
 "preview_bytes":23467,"preview_width":1024,"preview_height":768,
 "files":["city.glb","city.png"]}
```

`colors` is the preview palette size (or the shaded colour count when
no preview is written). `preview_*` fields are `null` with
`--no-preview`.

## MCP server

```sh
dioramafit mcp
```

Serves the Model Context Protocol over stdio (newline-delimited
JSON-RPC 2.0). Typical client configuration:

```json
{
  "mcpServers": {
    "dioramafit": { "command": "dioramafit", "args": ["mcp"] }
  }
}
```

One tool, `diorama_generate`:

| Argument | Type | Required | Notes |
| --- | --- | --- | --- |
| `out` | string | yes | GLB path to write; parent directory must exist |
| `preview` | string | no | PNG preview path; omitted = no preview |
| `seed` | integer ≥ 0 | no | Default 42 |
| `theme` | string | no | One of the five themes; default `harbor-night` |
| `size` | integer 7..=21 | no | Default 11 |

The server only writes to paths the caller explicitly passes — it
invents no default output locations. Results return the manifest both
as text content and as `structuredContent`. Invalid arguments return an
`isError` tool result and write nothing. Notifications are never
answered, per JSON-RPC.

## Themes

- `harbor-night` — moonlit harbour: striped lighthouse, wooden dock,
  lamp posts, warm lit windows, stars and a crescent moon.
- `forest-day` — sunny village: great tree, round trees, flower
  meadows, clouds.
- `desert` — adobe oasis town: flat roofs with domes, cacti, stone
  well, turquoise water.
- `snow` — snowy pine village: snow-capped roofs and pines, frozen
  shore, a snowman, falling snow.
- `autumn` — maple-red round trees, golden meadows, fallen-leaf
  patches, a great maple, low sun.

Example previews (seed 42, size 11) live in `docs/`:
`docs/harbor-night-seed42.png`, `docs/forest-day-seed42.png`,
`docs/desert-seed42.png`,
`docs/autumn-seed42.png`.

## Building

```sh
cargo build --release   # rust-toolchain.toml pins Rust 1.85.0
cargo test
```

Zero dependencies; `#![forbid(unsafe_code)]`. GLB, PNG (fixed-Huffman
DEFLATE), JSON, and the MCP protocol are all hand-written on `std`.

## Limits

- Fixed preview camera (isometric) and size (1024×768).
- One merged mesh, one unlit material, vertex colours only.
- Sizes are small dioramas by design (grid 7..=21); this is an asset
  toy for agents and prototypes, not a scene editor.
