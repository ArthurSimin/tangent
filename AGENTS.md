# Working on Tangent

Instructions for AI agents, and a good start for people too. [README.md](README.md) explains the project to
players; this file explains how to change it.

Tangent is Geometry Dash (GD) rewritten in Rust. The goal is a **1:1 recreation**: it should look, move and
sound like the original. When something differs, the original is right, even where another way seems nicer.

## Rules that always apply

1. **Never add anything from the game.** No art, music, level data, fonts or save files, not even in tests,
   docs or a pull request. Tangent reads them from the player's own installation while it runs. Test data is
   made up (see `SAMPLE` in `game/src/level.rs`).
   The one exception is short text that exists only inside the game's `.exe`, such as the shopkeeper's messages in
   `shop.rs`. Reading it from the program's raw bytes (its hex) would be extremely fragile: a single change to
   the game could break everything. Anything that is in `Resources` is still read from there.
2. **Never write to the player's installation, mods or save.** Tangent only reads the game folder. Its own
   files go in its own settings folder.
3. **Match what the original does, not its code.** Watch it, record it and measure it. Don't decompile it,
   and don't paste or translate decompiled code, including code from modding projects.
4. **Compare with the game as it comes**, without Geode or other mods, so nobody's mod gets copied by mistake.
5. **Be careful with RobTop's servers.** Tangent doesn't use them yet; online levels are planned for 1.4. His terms
   don't allow other programs to, so it is a risk we keep small:
   - Only search for and download levels. No logins, uploads, likes, comments or leaderboards.
   - Off until the player turns it on, after a warning about the terms and that they could be IP-banned, also in
     the original game.
   - Few requests, only when the player asks for something. Keep what was downloaded instead of asking again.
   - If the servers refuse, stop and say so. Never work around a block or a ban.
   - Keep it easy to remove: if RobTop asks us to take it down, we do so immediately.
   - Tests never contact the servers. Use made-up answers.
6. **Don't guess silently.** If you couldn't measure something, say so in your summary or pull request.

If you don't have the game, you can still build, run the tests and work on anything they cover. Say that you
couldn't compare your change with the original.

## Layout

There are two programs in one Cargo workspace:

- **`tangent`** (`src/`): the launcher, made with GPUI. It finds the installation and starts the game.
  Its look comes from the installation too (`src/art.rs`), with plain shapes when there is none yet.
- **`tangent-game`** (`game/`): the game, made with wgpu, winit and rodio. There is no game engine.

| File in `game/src/` | What it does |
|---|---|
| `main.rs` | Start-up, the window, input, switching screens, saving on close |
| `assets.rs` | Reads sprite sheets, single pictures and bitmap fonts |
| `render.rs`, `shader.wgsl` | Draws sprites; `Canvas` and `Look` are what the screens use |
| `level.rs` | Unpacks and reads a level |
| `physics.rs` | Moves the player and finds collisions, 240 steps per second; the hitbox table |
| `play.rs` | A level being played: camera, effects, practice, ending; the `LEVELS` list |
| `scenery.rs` | How each level object looks: sprites, colour, drawing order |
| `particles.rs` | Runs the game's own particle settings |
| `audio.rs` | Music, sounds, and the beat that rings and stars follow |
| `menu.rs`, `runner.rs` | The main menu, and the characters that dash across it |
| `select.rs`, `pause.rs`, `prize.rs` | Level selector, pause menu, results screen |
| `kit.rs`, `icons.rs`, `profile.rs` | The Icon Kit, drawing icons, the player's choices |
| `shop.rs` | The shop: what it sells, its keeper and his messages, the gift |
| `settings.rs` | The options, and the settings, achievements and stats windows |
| `rewards.rs`, `unlocks.txt` | What is unlocked and how to earn the rest |
| `ui.rs` | Buttons, popups, easing curves |
| `shot.rs` | Pictures without a window, for comparing |

## Build, test, run

[README.md](README.md#build-it-yourself) lists the system libraries. `rust-toolchain.toml` picks the Rust version.

```bash
cargo build --release --workspace --locked
cargo test --release --workspace --locked
```

GitHub runs both on Linux, Windows and macOS. **Wait for the tests to finish before pushing**: a test that
doesn't compile fails the build even when the game does. The tests don't need the game installed.

Start the game without the launcher. The folder is the one that contains `GeometryDash.exe`:

```bash
./target/release/tangent-game "/path/to/Geometry Dash"
```

| Variable | Use |
|---|---|
| `TANGENT_CONFIG_DIR` | Where settings and progress are kept. **Always set this to an empty folder when testing**, so you don't change the player's real progress. |
| `TANGENT_LEVEL` | Which level `--shot … play`, `pause` and `film` use (1 to 13) |
| `TANGENT_TRACE` | A file where `--shot … play` logs every step: step, x, y, rotation, camera x and y, coins |

## Where to get information

Everything is in the game's `Resources` folder. Read it there; don't copy it here.

| You need | Look in |
|---|---|
| Sprites | `GJ_GameSheet*-uhd.plist` with the `.png` of the same name; Tangent uses the `-uhd` ones |
| Icons | `icons/` |
| Particle settings | `*.plist` such as `dragEffect.plist` |
| Fonts | `*.fnt`, such as `bigFont-uhd.fnt` |
| Built-in levels | `levels/<number>.txt` |
| Music and sounds | `*.mp3` and `*.ogg` |

**Levels** are gzipped text in URL-safe base64. Unpacked, `;` separates the header from the objects, and each
object is a list of `key,value` pairs: 1 is the id, 2 and 3 are x and y, 4 and 5 mirror it, 6 is the rotation,
7 to 9 a trigger's colour, 10 its blend time. `level.rs` is the reference.

This prints a summary of a level:

```bash
./target/release/tangent-game "/path/to/Geometry Dash" --level 1
```

**Units:** the screen is 320 units tall and y points up. `-uhd` pictures have 4 pixels per unit, and a block
is 30 units. A square window doesn't squeeze the layout: it gets taller, and things stick to the top, middle
or bottom.

## Comparing with the original

This is the most important part of most changes. The way that has worked:

1. **Use a separate copy** of the game folder, with a save of its own, so the player's stays untouched.
2. **Record the original** without losing frames, at 60 FPS, in a window of known size.
3. **Make the same moment in Tangent** with `--shot`, at the same size and with the same icons and colours.
   Items that are locked in the profile you use fall back to the defaults.
4. **Put both next to each other** and measure: positions, sizes, timing, frame by frame.
5. **Change the number, then compare again.** Note what you measured in the pull request.

```bash
export TANGENT_CONFIG_DIR="$(mktemp -d)"
GAME="/path/to/Geometry Dash"
./target/release/tangent-game "$GAME" --shot page.png 1280x720 page 0
./target/release/tangent-game "$GAME" --shot play.png 1280x720 play inputs.txt 2000 0
```

`inputs.txt` holds step numbers separated by spaces or lines: press, let go, press, and so on. `play` stops at
the given step and then runs for the given seconds. The other screens are `menu`, `kit`, `popup`, `panel`, `pause`,
`shop`, `runner`, `loading` and `film`; `take` in `shot.rs` shows what each one expects.

Good to know:

- Physics is exact: the same inputs always give the same run. After changing `physics.rs`, replay inputs that
  finish each level and check that they still do, with all the coins.
- Keyboard input reaches the original a few steps early or late, and that varies between sessions. Try a few
  offsets before you decide that the physics is wrong.
- Rings and stars follow the loudness of the level's music. Their timing isn't written down anywhere.
- Sparks are random. Compare how many there are, their size and their spread, not single ones.

## Common changes

**A new main level** (goal 6)

1. Add its name and song to `LEVELS` in `play.rs`. The number of the level file is its place in that list.
2. List the object ids it uses. Ids missing from `look_up` in `scenery.rs` are **skipped without a message**,
   and ids missing from `hitbox` in `physics.rs` can't be touched. Add what's missing.
3. New game modes, portals and speeds need physics, measured from the original.
4. Check that its rewards in `unlocks.txt` now unlock, and that the lock is gone from the level selector.
5. Finish it by replaying inputs, with every coin.

**Something that doesn't work yet** shows a small lock and does nothing else. Remove the lock only once it works.

**Anything the player earns or chooses** is saved right away through `save_file` in `profile.rs`. Old and
damaged files must still load: anything missing keeps its usual value.

## Style

- Plain, short names and few comments. A comment says why, or where a number comes from, in simple words.
- Match the code around you. Lines are up to about 110 characters; don't reformat files you aren't changing.
- Prefer a few lines of code to a new library. Every library ends up in the download and its license notices.
- Errors the player can fix say what to do. A missing sound device or a failed save doesn't stop the game.
- Add a test when the logic can be checked without the game's files.
- No compiler warnings.

## Before you finish

- [ ] The build has no warnings, and all tests pass
- [ ] You compared it with the original, or said that you couldn't
- [ ] No game files were added: look through `git status` and `git diff`
- [ ] `CHANGELOG.md` says what changed for players, under the newest version, or a new one if that is released
- [ ] If a goal is done, it's ticked in `GOALS.MD` and crossed out in `README.md`

Commit messages are one short sentence about the result, like "Explain missing Mac downloads". Goals come from
Arthur or the community, so suggest new ones in an issue instead of adding them yourself.

**Releases** are up to the maintainer. A tag such as `v1.1.0` makes GitHub build the downloads and a draft
release, with that version's part of `CHANGELOG.md` as its notes. The version is in both `Cargo.toml` files.
