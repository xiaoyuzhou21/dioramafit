# Contributing to dioramafit

Thanks for your interest. dioramafit is intentionally tiny and
dependency-free; contributions that keep it that way are the most
welcome.

## Development setup

The toolchain is pinned in `rust-toolchain.toml` (Rust 1.85.0). With
rustup installed, plain `cargo` commands pick it up automatically:

```sh
cargo build --release
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

All four must pass before a change is merged.

## Ground rules

- **Zero dependencies.** GLB, PNG/DEFLATE, JSON, and MCP are
  hand-written on top of `std`. Please don't add crates; if you think
  one is truly necessary, open an issue first.
- **No unsafe code.** The crate root has `#![forbid(unsafe_code)]`.
- **Determinism is a feature.** The same seed/theme/size must produce
  byte-identical GLB and PNG output on every platform. That means:
  integer arithmetic in generation, no timestamps or randomness in
  output, and no hash-map iteration order leaking into written bytes.
- **Algorithm changes bump `algo_version`.** If a change alters the
  scene produced for existing seeds, increment `ALGO_VERSION` in
  `src/scene.rs` and note it in the changelog.
- **No half-finished output.** Parameters are validated before
  anything is written, and files land via temp-file-plus-rename.
  Invalid input exits 2 and writes nothing.
- **Tests for format changes.** Anything touching the GLB/PNG/JSON/MCP
  writers needs a structural test (the existing suites self-parse the
  GLB, inflate the PNG IDAT, and drive the real binary end to end).

## Adding a theme

Themes are literal-RGB palettes plus three behavioural switches
(roof style, tree style, landmark) in `src/scene.rs`. A new theme
needs: a `Theme` entry in `THEMES`, a background decoration arm in
`src/render.rs` if it wants one, and a line in the changelog. The
test suite automatically covers every theme for generation, GLB
structure, and preview palette limits.

## Reporting bugs

Please include the exact command (seed/theme/size), the dioramafit
version (`dioramafit --version`), and what you expected versus what
happened. Because generation is deterministic, a seed is a complete
reproduction case.
