[README.md](https://github.com/user-attachments/files/36238883/README.md)
# ColorEase

Quick-select screen tint overlay for dyslexic readers. Pick a colour, and the
whole screen takes that tint while the overlay stays click-through, so you keep
using your apps normally.

Offline only. No accounts, no telemetry, no network. The only state stored is
`settings.json` (last tint, strength, eight most recent colours, custom palette)
in the OS app config directory.

## Status

Scaffold. Working today:

- transparent, click-through, always-on-top overlay on the primary monitor
- starts untinted, with the picker visible; the tint appears only after you pick
- 28 preset tints: the 10 Irlen overlay colours plus 18 more, live strength slider (5–70%)
- edit mode: add any colour with the system colour picker, remove swatches, reset to the shipped palette
- tray icon: pick a tint, toggle overlay, quit
- global hotkey `Ctrl+Alt+C` opens the picker
- recent colours persisted to disk
- starts tinted, survives closing the picker

Not built yet:

- per-monitor overlays (one window per `available_monitors()` entry)
- gamma-ramp mode (see "Design notes")
- radial hotkey picker
- auto-start at login
- custom colour picker

## Build guide

### Requirements

| Tool | Version | Notes |
| --- | --- | --- |
| Rust | stable, 1.77.2+ | Install from <https://rustup.rs>. Windows default toolchain must be `x86_64-pc-windows-msvc`. |
| Visual Studio Build Tools | 2022 | "Desktop development with C++" workload. Needed for the MSVC linker, even though the app is Rust + web UI. |
| Tauri CLI | 2.x | `cargo install tauri-cli --version "^2"` — one time, takes a few minutes. |
| WebView2 runtime | any | Preinstalled on Windows 10/11. Only Windows 8.1 and old Windows 10 builds need the Evergreen installer. |

No Node.js, no npm, no bundler. The front end is plain HTML/CSS/JS and is
loaded straight from `src/`.

### First build

```powershell
git clone https://github.com/<you>/colorease.git
cd colorease
cargo tauri dev        # dev run, devtools enabled, hot reload off
```

The first `cargo tauri dev` compiles roughly 400 crates and takes 2–4 minutes.
Later runs are seconds. The first build also needs network access once so Tauri
can download the WiX and NSIS bundler tooling.

### Release build

```powershell
cargo tauri build
```

Takes about 1–2 minutes on a warm cache (LTO is on). Outputs live under
`src-tauri\target\release\`:

```
colorease.exe                                        portable, no install needed
bundle\nsis\ColorEase_<version>_x64-setup.exe        recommended installer
bundle\msi\ColorEase_<version>_x64_en-US.msi         MSI for managed deployments
```

`bundle.targets` is `"all"`, which means "every format this OS can produce".
On Linux a single `cargo tauri build` produces `.deb` and `.AppImage`; on macOS
a `.dmg` and `.app`. Cross-compiling is not supported — build each OS on its
own machine or in CI.

### Verify before publishing

```powershell
# portable build
src-tauri\target\release\colorease.exe

# or the installer, which is what users actually run
src-tauri\target\release\bundle\nsis\ColorEase_0.1.0_x64-setup.exe
```

Check: picker window appears, tray icon present, `Ctrl+Alt+C` opens the picker,
a colour tints the screen, `On/Off` returns the original screen, `Reset to
default` restores the 28 swatches, uninstall removes the Start Menu entry.

### Bump the version

Edit **both** files, they are not linked:

- `src-tauri/Cargo.toml` → `version`
- `src-tauri/tauri.conf.json` → `version`

Then rebuild. Installer filenames pick up the new version automatically.

### Regenerate icons

The master image is `src-tauri/icon-source.png` (1024×1024, white background
transparent, eye glyph). To change the icon, replace that file and run:

```powershell
cargo tauri icon src-tauri/icon-source.png
```

That rewrites `src-tauri/icons/` with every size, plus `icon.ico` (Windows) and
`icon.icns` (macOS). Delete the generated `android/` and `ios/` folders if you
do not ship mobile builds.

### Clean rebuild

```powershell
cargo clean --manifest-path src-tauri/Cargo.toml
```

`src-tauri\target` grows to about 4 GB with debug and release artifacts; the
compiled output itself is 6 MB.

### Troubleshooting

| Symptom | Fix |
| --- | --- |
| `cargo tauri` is not recognised | `cargo install tauri-cli --version "^2"`, then restart the shell so `%USERPROFILE%\.cargo\bin` is on `PATH`. |
| `link.exe not found` / `LINK : fatal error` | Install Visual Studio Build Tools with the C++ workload, or `rustup default stable-msvc`. |
| Blank white window | WebView2 runtime missing; install the Evergreen runtime. |
| `failed to bundle project: NSIS not found` | First build needs network so Tauri can download NSIS; allow it or install NSIS manually. |
| Antivirus flags the exe | Unsigned Rust binaries often trip heuristics. Sign the build, or submit a false-positive report. |
| Overlay invisible over a game | Expected: exclusive-fullscreen apps draw above every always-on-top window. |
| New icon does not appear in the exe | Tauri skips re-embedding the Windows icon on incremental builds. Run `cargo clean --manifest-path src-tauri/Cargo.toml` and rebuild; the exe must contain six `RT_ICON` entries in `icons/icon.ico` order (779, 1269, 1754, 3034, 4091, 16467 bytes). |
| `os error 32` (file in use) during build | An earlier `colorease.exe` is still running. `Get-Process colorease \| Stop-Process -Force`, then rebuild. |

### Code signing

Unsigned builds trigger SmartScreen ("Windows protected your PC"). Options:

- **Do nothing** and document it in the release notes. Most FOSS desktop apps do this.
- **SignPath / SignPath Foundation** — free code signing for open-source projects.
- **Commercial certificate** (OV or EV, ~$100–400/year).

macOS builds are unsigned and unnotarised by default; users must right-click →
Open, or you run `codesign` and `notarytool` with an Apple Developer account.

### Reproducing this repo from scratch

```powershell
cargo new --bin colorease
cd colorease
# add tauri, tauri-build, tauri-plugin-global-shortcut, serde, serde_json
# copy tauri.conf.json, capabilities/default.json, build.rs, src/main.rs
# copy src/*.html, src/*.js, src/style.css
cargo tauri icon path\to\logo.png
cargo tauri build
```

## Project layout

```
src/                     picker + overlay front end, plain HTML/CSS/JS
  index.html             picker window
  overlay.html           full-screen tint page
src-tauri/src/main.rs    tray, hotkey, overlay window, settings, commands
src-tauri/tauri.conf.json
src-tauri/icon-source.png  master icon image
src-tauri/icons/           generated icon set
```

The front end talks to Rust through `window.__TAURI__` (`withGlobalTauri`), so
there is no Node build step and no bundler.

## Design notes

**Overlay vs gamma ramp.** The overlay is a real window, so it can be tinted
precisely and toggled per monitor, but it removes contrast and cannot appear
over exclusive-fullscreen apps. Gamma ramp (`SetDeviceGammaRamp`) changes the
monitor output itself: no window, no input interception, and it lowers
black-on-white glare more gently. The best reading result usually combines a
gamma base with an optional overlay. Gamma does not work in HDR mode and some
drivers ignore it.

**Colour choice matters more than strength.** Dim or saturated tints hurt
legibility. The presets here are light, low-saturation tints. Keep the default
near 25–30%.

**Palette sourcing.** Irlen publishes ten overlay colours by name (Aqua,
Blue-Grey, Goldenrod, Grey, Green, Peach, Purple, Rose, Turquoise, Yellow) but
no hex values, so the "Irlen overlays" group approximates those sheets over
white paper. The only published numeric set for screen reading is Rello &
Bigham, "Good Background Colors for Readers" (2017), which found warm tints
(peach, orange, yellow) beat cool ones. Those backgrounds are far more
saturated than an overlay can produce at 25–30%, so raise the strength above
45% to approach them.

**Not a medical claim.** Coloured overlays target visual stress / scotopic
sensitivity; Irlen states they are not a dyslexia treatment, and dyslexia is a
language-processing difference. Describe the app as a reading-comfort tool, and
tell users a certified screener is the only reliable way to choose a tint.

## Known issues

- Overlay covers only the primary monitor.
- Overlay does not appear over exclusive-fullscreen games or video.
- Windows' own Color Filters (Settings → Accessibility → Color Filters) can
  conflict; turn them off.
- Unsigned installers get a SmartScreen "unknown publisher" warning. Sign the
  build if you can afford a certificate, otherwise document it in the release
  notes.

## Licence

MIT. Add a `LICENSE` file before publishing.
