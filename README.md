# Clickless

Control the mouse pointer without taking your hands off the keyboard. Jump to a labeled region of the screen, refine the target, click, scroll, or move the pointer with Vim-style keys.

Free and open source. Windows is the primary platform; macOS and Linux (X11) are experimental.

**[Download Clickless](https://github.com/smresponsibilities/clickless/releases/latest)** · **[Try it in your browser](https://shivammahajan.com/clickless/)** · [Report a bug](https://github.com/smresponsibilities/clickless/issues)

The browser playground lets you practice grid selection on a simulated desktop without installing anything. It does not control your actual desktop.

## Install

Download the v0.1.3 archive for your platform. Rust is not required for the prebuilt packages.

| Platform | Download | Status |
| --- | --- | --- |
| Windows x64 | [ZIP](https://github.com/smresponsibilities/clickless/releases/download/v0.1.3/Clickless-windows-x64.zip) | Primary |
| macOS (Intel / Apple Silicon) | [Universal app ZIP](https://github.com/smresponsibilities/clickless/releases/download/v0.1.3/Clickless-macos.zip) | Experimental; ad-hoc signed, not notarized |
| Linux x86-64 (X11) | [tar.gz](https://github.com/smresponsibilities/clickless/releases/download/v0.1.3/Clickless-linux-x64.tar.gz) | Experimental |
| Ubuntu 24.04 amd64 | [DEB](https://github.com/smresponsibilities/clickless/releases/download/v0.1.3/clickless_0.1.3-1_amd64.deb) | Experimental |

Verify your download using [SHA256SUMS.txt](https://github.com/smresponsibilities/clickless/releases/download/v0.1.3/SHA256SUMS.txt). Keep the extracted files together.

### Windows — portable ZIP

1. Extract the ZIP into a folder.
2. Install the [Microsoft Visual C++ x64 Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe) (`Microsoft.VCRedist.2015+.x64`) and [Windows App Runtime 2](https://aka.ms/windowsappsdk/2.0/latest/windowsappruntimeinstall-x64.exe) if missing.
3. Run `clickless.exe`. Open `clickless-settings.exe` to change bindings or use Practice.
4. Use the tray menu to pause or quit Clickless.

[Windows setup guide](https://shivammahajan.com/clickless/how-to-control-mouse-with-keyboard-on-windows/)

### macOS and Linux — portable downloads

On macOS, extract the app and open Clickless. The app is ad-hoc signed, not notarized; grant Accessibility permission only if you trust the downloaded application. On Linux, extract the archive and launch `clickless` from its directory in a compatible X11 session. Required system libraries and input-device permissions depend on your distribution. Native Wayland support is not included.

## Package managers

### Windows — WinGet (Microsoft community catalog)

Clickless v0.1.3 was [approved and merged into Microsoft's WinGet manifest repository](https://github.com/microsoft/winget-pkgs/pull/502029) on December 28, 2026 (UTC). Catalog publication follows a separate indexing pipeline; if the search does not find it yet, retry after the catalog updates.

```powershell
winget source update
winget search --id smresponsibilities.clickless --exact
winget install --id smresponsibilities.clickless --exact --source winget
```

To remove it, run `winget uninstall --id smresponsibilities.clickless --exact`. WinGet uses the published package manifest and handles its declared dependencies. The [public-catalog acceptance workflow](.github/workflows/winget-catalog.yml) checks discovery, installation, CLI validation, and removal on Windows; it is separate from the existing local-manifest preflight and does not imply the catalog has already indexed the package.


### Windows — Scoop

```powershell
scoop bucket add smresponsibilities https://github.com/smresponsibilities/scoop-bucket
scoop install smresponsibilities/clickless
clicklessctl --version
```

Install the Microsoft Visual C++ x64 Redistributable and [Windows App Runtime 2](https://aka.ms/windowsappsdk/2.0/latest/windowsappruntimeinstall-x64.exe) from Microsoft if missing. The Scoop package documents these prerequisites; it does not automatically install them.

### macOS — Homebrew (experimental)

```bash
brew tap smresponsibilities/tap
brew install --cask smresponsibilities/tap/clickless
clicklessctl --version
```

The macOS app is ad-hoc signed, not notarized. Grant Accessibility permission only if you trust the downloaded application. macOS support remains experimental.

### Linux x86-64 — Homebrew (experimental)

```bash
brew tap smresponsibilities/tap
brew install smresponsibilities/tap/clickless-linux
clicklessctl --version
```

Requires a compatible X11 session, system libraries and input-device permissions. The Linux package is experimental; this is not Wayland support.

### Ubuntu 24.04 amd64 — DEB (experimental)

Download `clickless_0.1.3-1_amd64.deb` and its `.sha256` sidecar from the release, then run in the download directory:

```bash
sha256sum -c clickless_0.1.3-1_amd64.deb.sha256
sudo apt install ./clickless_0.1.3-1_amd64.deb
clicklessctl --version
```

The [public package acceptance run](https://github.com/smresponsibilities/clickless/actions/runs/48435716879) verified Scoop and both Homebrew installations, launches and removal. These are personal repositories, not official Scoop Extras or Homebrew core/cask catalog listings. WinGet submission [#502029](https://github.com/microsoft/winget-pkgs/pull/502029) is approved and merged; live catalog availability is verified separately by the public-catalog acceptance workflow.

## Quick start

### Grid Targeting Mode
1. Hold `CapsLock` (or press `Space` in mouse mode) to render the full-screen grid.
2. Type the displayed column and row characters (for example, `S` then `W`).
3. Press `Space` to click the selected cell's center, or hold a refinement key, optionally nudge, and release it to click.
4. Press `Esc` or `Backspace` to back out or cancel at any moment.

### Free Cursor Movement Mode
1. In mouse mode, use directional keys to glide the cursor across monitors.
2. Speed dynamically ramps up based on continuous hold duration.
3. Tap modifier or activation key to release control back to regular typing.

### Default Pointer Bindings

| Key Combo | Action |
|---|---|
| `H` / `J` / `K` / `L` | Move cursor Left / Down / Up / Right |
| `F` / `D` | Left Click / Right Click |
| `W` / `S` | Scroll Wheel Up / Down |
| `U` / `O` | Decrease / Increase Movement Speed |
| `Space` | Enter grid mode |
| `Esc` | Dismiss grid / Cancel action |

The grid selects screen coordinates, not buttons or text by their accessible names. Use Escape to cancel. If you need to return to ordinary keyboard input, pause or quit from the tray.

## What Clickless does

- Select a location from a labeled screen grid and refine it before clicking.
- Move continuously with H/J/K/L, with configurable speed and acceleration.
- Left-click, right-click and scroll using the keyboard.
- Change bindings and movement settings in the Settings app or TOML configuration.

Windows is the primary backend. macOS and X11 builds are available for testing; native Wayland and semantic UI targeting are not part of the current published release.


### Experimental semantic hints (Windows P0 candidate, not in v0.1.3)

The source-only semantic navigation MVP is available behind `--features semantic-hints` and is **Off** by default. Build and test it from the exact integration-branch commit, not from the published v0.1.3 packages. In standalone Settings, choose F8 or F9 only when the build supports this feature, save while Clickless is quit, and restart; the existing grid/free modes remain available. The semantic mode identifies accessibility targets with ephemeral labels and **moves the pointer only**—it never clicks automatically. Esc cancels. Experimental support is limited to verified Windows UI Automation targets and an English keyboard layout. Real-hardware acceptance and merge are still pending; see [`docs/semantic-physical-windows-acceptance.md`](docs/semantic-physical-windows-acceptance.md).

## Release verification

The [v0.1.3 release workflow](https://github.com/smresponsibilities/clickless/actions/runs/48417259196) records native launch checks and screenshots on Windows x64, macOS Intel and Apple Silicon, and Linux X11. These checks do not establish complete platform feature parity or compatibility with every clean machine.

## Configuration

Validate a file with the console tool:

```powershell
./target/release/clicklessctl.exe --check-config --config clickless.toml
```

Minimal example:

```toml
[settings]
enabled = true
leader = "capslock"
hold_ms = 200
start_speed_px_s = 300
max_speed_px_s = 3000
ramp_ms = 500
scroll_step = 1

[grid]
layout = "dense"
nudge_enabled = true
nudge_step_px = 1
drag_after_select = false
auto_free_mode_after_move = false

[layers.mouse]
h = "move_left"
j = "move_down"
k = "move_up"
l = "move_right"
f = "click_left"
d = "click_right"
w = "scroll_up"
s = "scroll_down"
u = "speed_down"
o = "speed_up"
space = "enter_grid"
```

Presets live in `configs/`.

## Diagnostics

```powershell
./target/release/clicklessctl.exe --help
./target/release/clicklessctl.exe --version
./target/release/clicklessctl.exe --check-config
./target/release/clicklessctl.exe --smoke-output
```

`--smoke-output` moves the real pointer, clicks once, scrolls, and restores the pointer. Run it only for an intentional native check.

## Build from source

### Prerequisites

- **Rust**: Stable toolchain (Rust 1.85+ recommended via `rustup`)
- **OS**: Windows 10/11, Linux (X11), or macOS
- **Windows runtime prerequisites**: Feature-enabled and normal native release builds can require the Microsoft Visual C++ v14 x64 Redistributable and a compatible Windows App SDK runtime; clean-machine support must be physically validated.

### Compilation & Building

Clone the repository and build release binaries:

```powershell
git clone https://github.com/smresponsibilities/clickless.git
cd clickless
cargo build --release --workspace
```

Build outputs located in `target/release/`:
- `clickless.exe`: Native GUI background tray application (no terminal window).
- `clicklessctl.exe`: Console CLI utility for validation, smoke tests, and diagnostics.
- `clickless-settings.exe`: Dedicated native configuration GUI.

## How It Works

### Target Grid Navigation Architecture

The default dense layout uses 10 column keys and 30 row keys (300 cells). A nested grid can shrink to keep labels legible on small target regions. The diagram shows only a few example cells.

```text
                Column key
               a      s      d      …
            +------+------+------+---
      q     | aq   | sq   | dq   |
      w     | aw   | [sw] | dw   |
Row   e     | ae   | se   | de   |
key   …     | …    | …    | …    |
            +------+------+------+---

Selected cell: sw
  Space              → click center
  Refinement key     → move to finer cell
  Hold + nudge       → adjust pointer
  Release refinement → click
```

### Low-Level System Hooks & Event Flow

1. **Activation Trigger**: Pressing `CapsLock` (hold for 200ms) or tapping the configured leader key intercepts input and overlays the transparent visual grid.
2. **Key Combo Resolution**: The first two characters select a column and row. A refinement key selects a finer coordinate; the grid does not identify UI elements.
3. **Click or refine**: Press Space to click the center of the selected region, or choose a refinement key.
4. **Nudge & release**: Hold the refinement key to adjust the pointer using configured nudge controls, then release it to click.

## Architecture & Crate Structure

```
clickless/
├── crates/
│   ├── clickless-core/         # Pure state machine: movement math, grid layout, layers, TOML config, backend interfaces
│   ├── clickless-platform/     # OS hooks, overlays, tray menus, Enigo output adapters (Windows, Linux, macOS)
│   └── clickless-cli/          # CLI runtime, shared GPUI Settings & Practice UI, binaries (clickless, clicklessctl, clickless-settings)
├── configs/                    # Presets (vim-ergonomic, wasd, simple_grid)
├── Cargo.toml                  # 3-crate workspace definition
└── README.md
```

| Crate | Responsibility |
|---|---|
| `clickless-core` | Pure layers, movement, grid navigation, actions, configuration, backend interfaces and shared rasterizer |
| `clickless-platform` | OS hooks, overlays, tray menus, output adapters (Windows, Linux, macOS) |
| `clickless` | CLI, shared runtime, GPUI Settings & Practice UI, binaries (`clickless`, `clicklessctl`, `clickless-settings`) |

OS-specific code stays in `clickless-platform`. Core and configuration remain platform-independent.

## Development

```powershell
cargo fmt --all --check
cargo build
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features -- --skip bfs_covers_canonical_states --skip seeded_fuzz_reports_every_failure
```

For the grid benchmark, run:

```bash
cargo run --release -p clickless-core --example grid_bench -- --check-budget
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for development gates, native input safety checks and reporting bugs. For planned improvements and limitations, see [open issues](https://github.com/smresponsibilities/clickless/issues). [Engineering case study](https://shivammahajan.com/projects/clickless/).

## Author

Built by [Shivam Mahajan](https://shivammahajan.com/).

## License & Attribution

- Licensed under MIT OR Apache-2.0, at your option. See LICENSE-MIT and LICENSE-APACHE.
- Clickless icons include Font Awesome Free 6.7.2's [arrow-pointer](https://fontawesome.com/icons/arrow-pointer), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Pointer path is unchanged. Clickless adds a slash and recenters the composition. This asset license is separate from the Rust source licenses.
