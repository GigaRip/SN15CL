# SN-15C for Linux

A Linux port of [SN-15C](https://github.com/GigaRip/SN15C), GigaRip LLC's recreation
of the HP-15C advanced programmable scientific calculator. The calculator engine is
a line-by-line Rust port of the macOS app's Swift code: complex mode, matrices,
SOLVE and ∫ included. It replays the same recordings of HP's own firmware and
matches them display for display. The face is drawn with egui and runs on Wayland
and X11.

Licensed MIT OR Apache-2.0, like the original (`LICENSE-MIT`, `LICENSE-APACHE`).
The bundled fonts are under the SIL Open Font License: Liberation Sans and Serif
(`assets/fonts/LICENSE-OFL.txt`) and Gelasio (`assets/fonts/LICENSE-OFL-Gelasio.txt`).

## Fidelity

`tests/fixtures/` holds the 4,870 key sequences that the Swift app replays: keys
and the displays HP's own microcode showed for them, recorded on a processor
simulator. `cargo test` replays every one and compares the display, annunciators
included, position for position after every key. All of them agree. The worked
examples of the HP-15C Advanced Functions Handbook are tests too
(`tests/handbook.rs`). Functions are computed by a transcription of the firmware's
own thirteen-digit methods (`src/firmware.rs`), so an answer is the original's even
where the original is one out in the last digit.

## Fonts and licensing

The macOS app draws its legends in fonts that ship with macOS. Their licences
don't allow redistributing them, so the Linux version bundles free fonts with the
same letter widths. The layout is identical; the letterforms differ slightly.

| Font in the original | Used for | In this version | Why |
| --- | --- | --- | --- |
| Helvetica, Helvetica Neue (Medium, Bold Italic) | Plain legends: SOLVE, MATRIX, SST, PSE…; the badge | Liberation Sans (Regular, Bold, Bold Italic) | Commercial fonts (Linotype/Monotype) licensed to Apple for Macs only. Liberation has no medium weight, so Helvetica Neue Medium is imitated by drawing the Regular twice, a fraction of a pixel apart. |
| Georgia Bold Italic | y^x, 1/x, x≷y, raised powers | Gelasio Bold Italic | Georgia is Microsoft's; it can be installed free but not redistributed. Gelasio is designed to Georgia's metrics. |
| Times New Roman (Regular, Bold Italic), Times Bold | Italic x and y, π, ∫; the back label's serif | Liberation Serif (Regular, Bold, Bold Italic) | Not redistributable. Liberation Serif has Times New Roman's metrics. |

All three bundled families are under the SIL Open Font License, which allows
bundling them in the app. The Mac also thickens text slightly as it draws it, and
egui draws text lighter, so the serif letters are also drawn twice, slightly
offset, to match the original's weight. The ∫ is set at the Mac's width, since
Liberation's is narrower, so its limits sit where the original's do.

## Downloads

Every format installs the same program and adds **SN-15C** to the application
launcher. All of them are 64-bit x86 (`x86_64`). The native builds need glibc 2.35
or newer (Ubuntu 22.04 and later); the Flatpak runs anywhere Flatpak does.

| File | For | Install |
| --- | --- | --- |
| `SN-15C-<version>-x86_64.flatpak` | Any distro with Flatpak | `flatpak install --user SN-15C-<version>-x86_64.flatpak` |
| `sn15c_<version>-1_amd64.deb` | Ubuntu 22.04+, Debian 12+, Mint, Pop!_OS | `sudo apt install ./sn15c_<version>-1_amd64.deb` |
| `sn15c-<version>-1.x86_64.rpm` | Fedora, openSUSE | `sudo dnf install ./sn15c-<version>-1.x86_64.rpm` |
| `SN-15C-<version>-x86_64.AppImage` | Any distro, nothing installed | `chmod +x SN-15C-*.AppImage && ./SN-15C-*.AppImage` |
| `sn15c-<version>-linux-x86_64.tar.gz` | Any distro, manual install | Unpack, then `./install.sh` |

Notes:

- **Flatpak** pulls the freedesktop runtime from Flathub the first time. If Flathub
  isn't set up yet:
  `flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo`
- **AppImage** runs in place and doesn't add a launcher entry by itself. Gear Lever or
  AppImageLauncher can add one.
- **Tarball**: `install.sh` installs for the current user (`~/.local/bin` and
  `~/.local/share`). Run `sudo PREFIX=/usr/local ./install.sh` to install for
  everyone.
- `SHA256SUMS` lists the checksums of every file: `sha256sum -c SHA256SUMS`.

The calculator keeps its state between launches (continuous memory) in
`~/.local/share/sn15c/state.json`. The Flatpak keeps it in
`~/.var/app/com.gigarip.sn15c/data/sn15c/state.json`.

## Using it

Click the keys, or type: digits, `.`, `+ - * /`, `Enter` (ENTER), `Backspace` (←),
`Space` (R/S), `e` (EEX), `n` (CHS), `f`, `g`, `s` (STO), `r` (RCL). Click the
**sn 15C** badge to turn the calculator over and read the quick reference on the back.
Click anywhere to turn it face up again.

## Building the downloads

### On GitHub (recommended)

`.github/workflows/linux-packages.yml` builds every format on each push to `main`
and on demand (Actions → *Linux packages* → *Run workflow*). The files appear as
the run's artifacts. To publish a release, push a version tag to this
repository — GigaRip/SN15CL, where the workflow runs:

```bash
git tag v0.1.0
git push origin v0.1.0
```

The workflow then attaches all the files and `SHA256SUMS` to the GitHub release
for that tag. Download links can point to them:
`https://github.com/GigaRip/SN15CL/releases/latest/download/<file>`.

The workflow assumes this crate is the repository root. If it's placed in a
subfolder of another repository, add `working-directory:` to the `run` step and put
the folder in the paths.

### On your own machine

The tarball, `.deb`, `.rpm` and AppImage come from `packaging/build-linux.sh`. It
must run on an **old** base, Ubuntu 22.04. A binary built on a newer system needs
that system's glibc and won't start on older distros. On any machine with Docker
or Podman:

```bash
packaging/build-in-docker.sh      # → dist/
```

The Flatpak bundle (needs `flatpak`; installs the builder and SDK for the user
on first run):

```bash
packaging/build-flatpak.sh        # → dist/SN-15C-<version>-x86_64.flatpak
```

Both scripts run the full test suite first, including the firmware fixture replays.
They stop if anything fails.

### Changing the version

Set `version` in `Cargo.toml`, add a `<release>` line to
`packaging/linux/com.gigarip.sn15c.metainfo.xml`, commit, and tag
`v<version>`.

### App ID

The launcher entry, icons, AppStream metadata and Flatpak use the ID
`com.gigarip.sn15c`. The window reports it too, so docks match the
window to its icon. To publish under another ID, rename the files in
`packaging/linux/`, `packaging/flatpak/` and `assets/icons/`, and replace the ID
in `Cargo.toml`, the scripts, the workflow and `with_app_id` in `src/main.rs`.

## Developing

```bash
cargo build
cargo test        # engine tests, handbook examples, firmware fixture replays (the fidelity gate)
cargo run         # the calculator
```

Building from source needs a Rust toolchain. Nothing else is needed at build time:
OpenGL, Wayland, X11 and xkbcommon are loaded at run time. See `AGENTS.md` for the
architecture and the porting rules.
