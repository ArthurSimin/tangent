<p align="center">
  <img src="docs/title.png" alt="Tangent" width="720">
</p>

<p align="center">
  <b>Geometry Dash, rewritten from scratch in Rust.</b><br>
  Native on Linux, Windows and macOS. No Wine, no Proton, no engine.
</p>

<p align="center">
  <a href="../../actions/workflows/build.yml"><img src="../../actions/workflows/build.yml/badge.svg" alt="Build status"></a>
</p>

<p align="center">
  <img src="docs/cube.gif" alt="The cube jumping over spikes and pillars" width="49%">
  <img src="docs/coin.gif" alt="Collecting the first secret coin" width="49%">
  <img src="docs/ship.gif" alt="Flying the ship through the first portal" width="49%">
  <img src="docs/ending.gif" alt="The third coin and the end of the level" width="49%">
</p>

<p align="center"><i>Everything above is Tangent itself, playing Stereo Madness with all three coins.</i></p>

> [!IMPORTANT]
> Tangent is an early prototype, and you need your own copy of Geometry Dash. It contains none of the
> game's art, music or levels: it reads them from your installation, and never changes anything there.

## What works

- The main menu and the level selector
- **Stereo Madness**, start to finish: cube, ship, portals, all three coins, the
  ending and your saved best
- A launcher that finds Geometry Dash in your Steam libraries

Other levels, practice mode, the icon kit, the editor and everything online aren't there yet.

## How it improves on the original

| | Original | Tangent |
|---|---|---|
| Linux | Through Proton | **Native**, on Wayland and X11 |
| Memory in the menu | 385 MB | **54 MB** |
| Processor in the menu | about 35% of one core | **3% of one core** |
| Processes | 13, with Proton's helpers | **1** |
| Graphics | OpenGL | Vulkan, Metal or DirectX 12 |

- **Safe with your game.** Your installation, mods and save are only ever read or left alone.
  Tangent keeps its own progress file.
- **Memory-safe language.** Rust rules out whole families of crashes.
- **Small and readable.** A few thousand lines of code, with no game engine underneath.

<details>
<summary>How this was measured</summary>

Both games sat in the main menu at 1280×720 and 60 FPS, without sound, on the same Linux PC with AMD
integrated graphics. The original ran through Proton 11, and its numbers include Proton's own processes.
Processor use was averaged over 10 seconds, after loading had finished. The original on Windows wasn't
measured, and it would need less than it does through Proton.

</details>

## How close is it?

The same recorded inputs were played in both games, and all 5,196 frames of video were compared.

- **Physics:** the inputs finish the level with all three coins in both games. Across ten recorded
  sessions, every death and every finish happens in the same place.
- **Camera:** its height stays within 0.001 units of the original for the whole level.
- **Not exact yet:** the rings on rods pulse with the music, but not always at the same moments as in the
  original.

## Run it

You need:

- **Geometry Dash**, bought and installed ([Steam](https://store.steampowered.com/app/322170/Geometry_Dash/))
- **Git** and **Rust** from [rustup.rs](https://rustup.rs). The right Rust version is picked automatically.

### Linux

Install the build tools first.

Debian, Ubuntu, Mint:

```bash
sudo apt install build-essential cmake pkg-config libasound2-dev libfontconfig-dev libwayland-dev libxkbcommon-x11-dev libx11-xcb-dev
```

Arch, CachyOS, Manjaro:

```bash
sudo pacman -S --needed base-devel cmake alsa-lib fontconfig wayland libxkbcommon-x11
```

Then:

```bash
git clone https://github.com/ArthurSimin/tangent.git
cd tangent
cargo build --release --workspace
./target/release/tangent
```

Install the game itself through Steam. Proton is only needed for the original, not for Tangent.

### Windows

Install the [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with
"Desktop development with C++". Then, in PowerShell:

```powershell
git clone https://github.com/ArthurSimin/tangent.git
cd tangent
cargo build --release --workspace
.\target\release\tangent.exe
```

### macOS

Install Xcode's command line tools with `xcode-select --install`. Then:

```bash
git clone https://github.com/ArthurSimin/tangent.git
cd tangent
cargo build --release --workspace
./target/release/tangent
```

> [!NOTE]
> Tangent is developed and played on Linux. On Windows and macOS it is built and tested automatically,
> but nobody has played it there yet. Reports are welcome.

### If the launcher can't find the game

Choose the folder that contains `GeometryDash.exe` (or `Geometry Dash.app` on macOS). You can also skip the
launcher:

```bash
./target/release/tangent-game "/path/to/Geometry Dash"
```

## Controls

| Action | Input |
|---|---|
| Jump, or fly up | Click, Space, Up or W |
| Pause | Escape |
| Full screen | F11 |

## Legal

Tangent is an unofficial fan project. It isn't affiliated with or endorsed by RobTop Games. Geometry Dash,
its art, its music and its levels belong to their owners.
[Buy the original](https://store.steampowered.com/app/322170/Geometry_Dash/); Tangent doesn't work
without it.

The idea comes from [Horizon](https://github.com/horizon-rust/horizon), which does the same for Minecraft.
