<p align="center">
  <img src="docs/title.png" alt="Tangent" width="720">
</p>

<p align="center">
  <b>Geometry Dash, rewritten from scratch in Rust.</b><br>
  Native on Linux, Windows and macOS. No Wine, no Proton, no engine.
</p>

<p align="center">
  <a href="../../actions/workflows/build.yml"><img src="../../actions/workflows/build.yml/badge.svg" alt="Build status"></a>
  <a href="../../releases/latest"><img src="https://img.shields.io/github/v/release/ArthurSimin/tangent?color=c4521a" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-c4521a" alt="MIT license"></a>
</p>

<p align="center">
  <img src="docs/cube.gif" alt="The cube jumping over spikes and pillars" width="49%">
  <img src="docs/coin.gif" alt="Collecting the first secret coin" width="49%">
  <img src="docs/ship.gif" alt="Flying the ship through the first portal" width="49%">
  <img src="docs/ending.gif" alt="The third coin and the end of the level" width="49%">
</p>

<p align="center"><i>Everything above is Tangent itself, playing Stereo Madness with all three coins.</i></p>

> [!IMPORTANT]
> Tangent plays the first thirteen levels so far, and you need your own copy of Geometry Dash. The program contains
> none of the game's art, music or levels: it reads them from your installation, and never changes anything there.

## What works

- The main menu and the level selector
- **Stereo Madness**, **Back On Track**, **Polargeist**, **Dry Out**, **Base After Base**, **Cant Let Go**,
  **Jumper**, **Time Machine**, **Cycles**, **xStep**, **Clutterfunk**, **Theory of Everything** and
  **Electroman Adventures**, start to finish: cube, ship, ball, UFO, mini size, pads, orbs, gravity, mirror
  portals, all the coins, the ending and your saved best
- Practice mode, with checkpoints
- The pause menu, with the original's keys
- Settings, achievements and stats
- The Icon Kit, with icons, trails, death effects and colours to unlock by playing
- The shop, where orbs buy more of them. Be nice to its keeper.
- A launcher in the style of the original's menu, which finds Geometry Dash in your Steam libraries

The other levels, the other shops, the editor and everything online aren't there yet. In the game, a small lock
marks what doesn't work.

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

## Goals

1. ~~Add settings~~ (done in 1.2)
2. ~~Fix ship trail alignment~~ (done in 1.1)
3. ~~Improve the pause menu's animation to match Geometry Dash exactly~~ (done in 1.1)
4. ~~Remove coin sounds~~ (done in 1.1)
5. Add an AI MCP
6. Add every main level (13 of 22 so far)

**For 1.4**

- Add all levels up to Theory of Everything 2
- Add online levels support. Make sure it can at least play ReTray and The Nightmare.

Every new goal is either an idea from me (Arthur) or one from the community! Progress is tracked in
[GOALS.MD](GOALS.MD), and you can [suggest one](../../issues/new). Finished work is listed in the
[changelog](CHANGELOG.md).

## Download

You need **Geometry Dash**, bought and installed
([Steam](https://store.steampowered.com/app/322170/Geometry_Dash/)). On Linux, install it through Steam too;
Proton is only needed for the original, not for Tangent.

Get the file for your system from the [latest release](../../releases/latest), unpack it, and keep the two
programs in the same folder.

- **Linux** (`linux-x86_64.tar.gz`): run `./tangent`
- **Windows** (`windows-x86_64.zip`): open `tangent.exe`. Windows may warn you because the program isn't
  signed.
- **macOS** (`macos-universal.tar.gz`, Apple and Intel): run `./tangent` in Terminal. The program isn't signed
  either, so you may have to allow it under System Settings, Privacy & Security.

> [!WARNING]
> Mac downloads are sometimes missing. They're built on GitHub's Mac machines, and when none are free, GitHub
> cancels the build before it starts. The build badge at the top can show a failure for the same reason, even
> when nothing is wrong with Tangent.

> [!NOTE]
> Tangent is developed and played on Linux, and has been tried on Windows 10. On macOS it is built and tested
> automatically, but nobody has played it there yet. Reports are welcome.

## Build it yourself

You need **Git** and **Rust** from [rustup.rs](https://rustup.rs). The right Rust version is picked automatically.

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

### If the launcher can't find the game

Choose the folder that contains `GeometryDash.exe` (or `Geometry Dash.app` on macOS). You can also skip the
launcher:

```bash
./tangent-game "/path/to/Geometry Dash"
```

## Controls

| Action | Input |
|---|---|
| Jump, or fly up | Click, Space, Up or W |
| Pause | Escape |
| Leave the level, from the pause menu | Escape |
| Restart | R |
| Restart and clear checkpoints | Ctrl+R |
| Place or remove a checkpoint, in practice | Z or X |
| Show hitboxes, in practice | P |
| Turn pages | Left and Right, or A and D |
| Full screen | F11 |

## License

Tangent's code is under the [MIT License](LICENSE).

Tangent is an unofficial fan project. It isn't affiliated with or endorsed by RobTop Games. Geometry Dash,
its art, its music and its levels belong to their owners.
[Buy the original](https://store.steampowered.com/app/322170/Geometry_Dash/); Tangent doesn't work
without it.

The idea comes from [Horizon](https://github.com/horizon-rust/horizon), which does the same for Minecraft.
