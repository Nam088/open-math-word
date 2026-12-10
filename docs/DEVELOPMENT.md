# Developing OpenMathWord

OpenMathWord is written in Rust (edition 2024) with a GPU interface built on `gpui-kit`.

## Architecture

The project follows Clean Architecture, with ten crates in one workspace:

| Crate | Role |
| --- | --- |
| `openmath-domain` | Equation AST, value objects, domain errors (`#![forbid(unsafe_code)]`) |
| `openmath-app` | Use cases and port traits (`#![forbid(unsafe_code)]`) |
| `openmath-adapter-omml` | LaTeX parser to AST; OMML, MathML, LaTeX, SVG, PNG and PDF output; MathType (MTEF) conversion |
| `openmath-adapter-office-win` | Word/PowerPoint bridge over COM on a dedicated STA thread (Windows) |
| `openmath-adapter-office-mac` | Word/PowerPoint bridge over `osascript` and the pasteboard (macOS) |
| `openmath-adapter-storage` | History and template library as atomically written JSON |
| `openmath-adapter-clipboard` | Copies LaTeX, MathML and OMML to the clipboard |
| `openmath-i18n` | Vietnamese and English interface strings (`locales/*.json`) |
| `openmath-ui-gpui` | GPU interface built with `gpui-kit` |
| `openmath-desktop` | Composition root; picks the Office adapter for the current OS |

Design documents (in Vietnamese):
* Product requirements: [Markdown](FREE_MATH_EDITOR_REQUIREMENTS.md) | [HTML](FREE_MATH_EDITOR_REQUIREMENTS.html)
* Architecture: [Markdown](OPENMATHWORD_CLEAN_ARCHITECTURE.md) | [HTML](OPENMATHWORD_CLEAN_ARCHITECTURE.html)

## Building from source

### macOS (Apple Silicon and Intel)
1. Install the Xcode Command Line Tools: `xcode-select --install`.
2. Install stable Rust with `rustup` (CI uses 1.100.0).
3. Run:
   ```bash
   cargo run -p openmath-desktop
   ```

### Windows
1. Install the stable Rust MSVC toolchain.
2. Install **Visual Studio 2022 Build Tools** with the **Desktop development with C++** workload and the **Windows 10/11 SDK**.
3. Run:
   ```powershell
   cargo run -p openmath-desktop
   ```

Testing native equation insertion needs Microsoft Word installed.

## Tests and lints

The same commands CI runs:
```bash
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets -- -A clippy::pedantic -D warnings
```

## UI screenshots

`scripts/render-gallery.sh` builds with the `gallery-capture` feature. With `BUILD_APP=1` it also builds the desktop app, which can then save a screenshot and quit:

```bash
BUILD_APP=1 scripts/render-gallery.sh /tmp/gallery 1
OPENMATH_UI_SHOT=/tmp/app.png OPENMATH_UI_SIZE=1280x840 target/debug/openmath-desktop
```

Optional review hooks: `OPENMATH_UI_RIBBON=<tab index>`, `OPENMATH_UI_GRAPH=<example index>`, `OPENMATH_UI_CIRCUIT=<template index>`, `OPENMATH_UI_LATEX=<formula>`, `OPENMATH_UI_THEME=dark|hc`.

## Packaging and releases

* macOS: `scripts/package-macos.sh` (`.app` and `.dmg`, ad hoc signed)
* Windows: `scripts/package-windows.ps1` (`.zip`, plus an NSIS installer when `makensis` is available)

Pushing a `v*` tag runs `.github/workflows/release.yml`, which builds both platforms and publishes the packages.

## Build size

Debug builds carry no debug info for dependencies, and only line tables for the project's own crates, enough for readable backtraces (see `[profile.dev]` in the root `Cargo.toml`). That keeps `target/debug` around 3 GB instead of more than 30 GB. Run `cargo clean` to clear it.
