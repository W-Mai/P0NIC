<div align="center">

<img src="docs/assets/logo.svg" alt="P0NIC Logo" width="420" />

### Office Crucible Survivor · 公司修罗场生存

<p>
  <a href="https://benign.host/P0NIC/"><img src="docs/assets/badge-play-en.svg" alt="Play in Browser" height="20" /></a>
  <a href="https://github.com/W-Mai/P0NIC/releases"><img src="docs/assets/badge-releases-en.svg" alt="Portable Releases" height="20" /></a>
  <a href="https://github.com/W-Mai/P0NIC/actions/workflows/pages.yml"><img src="https://github.com/W-Mai/P0NIC/actions/workflows/pages.yml/badge.svg?branch=main" alt="CI & Pages" height="20" /></a>
  <a href="https://github.com/W-Mai/mirui"><img src="docs/assets/badge-engine.svg" alt="mirui v0.60" height="20" /></a>
  <img src="docs/assets/badge-rust.svg" alt="Rust 2024" height="20" />
</p>

<p>
  <a href="README.md">中文</a> · <strong>English</strong> · <a href="https://benign.host/P0NIC/"><strong>Play in Browser ↗</strong></a> · <a href="https://github.com/W-Mai/P0NIC/releases"><strong>Portable Releases ↗</strong></a>
</p>

<a href="https://benign.host/P0NIC/">
  <img src="docs/assets/hero_en.png" alt="P0NIC Arena Combat Screenshot" width="100%" />
</a>

</div>

---

Friday, 5:30 PM. Somebody just force-pushed to `main`.

**P0NIC** is a top-down arena survivor built in pure Rust on top of [`mirui`](https://github.com/W-Mai/mirui). There are no external sprite sheets or audio files in the repo: craters, shockwaves, and projectiles are drawn as live vectors, heroes and bosses are 32-layer voxel stacks (`mirui-sprite-stack`), and every synth riff and hit sound is generated in real time.

Survive 20 waves of scope creep, internet critters, and P0 outages across an indigo slate floor. Stack up *Keyboard Warrior*, *Merge Conflict*, and *Blue Screen* until the whole room is craters.

## What's Inside

- **One Codebase, Two Targets**: A single `install()` function drives both native desktop `SDL2` and browser `WebAssembly + Canvas`.
- **Vectors Meet Voxel Stacks**: Full-resolution vector ground and blast craters underneath, a transparent 3D sprite-stack stage in the middle, and layered danmaku + crit numbers on top. Flip between **Top-down** and **Third-person** camera mid-wave.
- **Visible Item Mutations**: 18 playable characters, 300 weapons, and 800 items. Picking up items visibly mutates your character's voxel body, tint, accessories, and walk cycle—Isaac style.
- **9 Bosses with 3-Phase Spell Cards**: From *The Butcher* to *Merge Hell* and *Prod Outage*, each boss gets a freeze-frame camera intro, segmented spell-card health bars, sky-fall hazards, and a dynamic synth soundtrack that shifts with the fight.

## Controls

| Key | Action |
| :--- | :--- |
| `W` `A` `S` `D` / `↑` `↓` `←` `→` | Move (weapons auto-aim and fire) |
| `V` | Toggle **Top-down** / **Third-person** camera |
| `Q` / `E` | Rotate camera in Third-person view |
| `1` – `4` / `Enter` | Pick upgrade or shop card / Confirm |
| `R` | Reroll shop offers |
| `C` / `A` / `S` | Open **Codex** / **Achievements** / **Settings** on title |
| `Esc` / `P` | Pause / Back |

## Portable Releases (No Installer Needed)

Self-contained bundles with `SDL2` pre-packed inside are published on [GitHub Releases](https://github.com/W-Mai/P0NIC/releases):

- **macOS (Apple Silicon & Intel)**: Unzip `P0NIC-macos-*.app.zip` to get **`P0NIC.app`**.
  > **macOS Gatekeeper ("damaged" or "unverified developer" prompt)**: Because the portable bundle is ad-hoc signed rather than Apple-notarized, browsers attach the `com.apple.quarantine` attribute on download. Strip the quarantine flag and re-sign locally with:
  > ```bash
  > xattr -cr P0NIC.app && codesign --force --deep --sign - P0NIC.app
  > ```
- **Windows (x86_64)**: Unzip `P0NIC-windows-x86_64-portable.zip` and run **`P0NIC.exe`**.
- **Linux (x86_64)**: Extract `P0NIC-linux-x86_64-portable.tar.gz` and run **`./P0NIC/P0NIC`**.

## Building Locally

> **Note**: Software voxel rasterization needs compiler optimizations—always run desktop builds with `--release`.

```bash
# Install directly from crates.io (requires SDL2 installed)
cargo install p0nic

# Or run from source
cargo run --release --bin p0nic

# Package a self-contained macOS P0NIC.app bundle (outputs to dist/P0NIC.app)
sh tools/package_macos_app.sh

# WebAssembly bundle (outputs to web-dist/)
sh tools/build_web.sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory web-dist
```

Optional desktop flags for internal render resolution and frame pacing:

```bash
cargo run --release --bin p0nic -- --res-preset 720p --fps 120
```

## License

MIT License © [W-Mai](https://github.com/W-Mai)
