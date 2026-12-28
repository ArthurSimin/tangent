# Changelog

All versions of Tangent, newest first.

## 1.1.0 (2026-12-28)

### Added

- **Back On Track**, **Polargeist** and **Dry Out**, from start to finish, with jump pads, jump orbs, gravity
  portals and all their coins
- **Practice mode**, with checkpoints, its own song and its own best result
- A pause menu laid out like the original's, with volume sliders and an eye that hides it
- The original's keys: R restarts, Ctrl+R starts over completely, Z and X place and remove checkpoints, and P
  shows the hitboxes in practice
- **The Icon Kit**: every cube, ship, ball, UFO, wave, robot, spider, swing and jetpack, plus trails, ship
  flames, death effects, colours, glow and your name. Clicking the ship in the colour picker swaps it for the
  jetpack.
- **Rewards**: finishing a level gives a cube, finishing it in practice gives a colour, and coins, stars, jumps
  and attempts give more. A new player starts with the original's few icons and colours; pressing a locked one
  tells how to get it.
- Stars and orbs burst out on the results screen and fly to their counters, and new coins drop into place
- The characters in the main menu can be blown up, which has its own rewards
- The Facebook, Twitter, YouTube, Twitch, Discord and RobTop buttons open their pages
- A small lock on every level and button that doesn't work yet
- "Quit Game" asks first, as in the original
- A notice on the first start, about Geometry Dash's terms and Tangent's own license

### Fixed

- The ship's trail now leaves from the bottom of its engine
- The ship no longer throws the cube's dust. It has the original's red sparks instead.
- The end of a level now runs at the original's speed, compared frame by frame
- The characters in the main menu move like the original's: balls roll instead of jumping, ships and UFOs fly
  properly and may leave the screen, spiders and robots run at the right pace, and trails use the character's
  own colours
- Menus are laid out like the original's in squarer windows, instead of overlapping
- Sparks have sharp corners, drawn with the game's own picture
- Coins you already have are drawn as see-through outlines, as in the original
- The stars near the end of Stereo Madness beat with the music
- Pausing over and over no longer slows the game down: like the original, each attempt allows a few quick
  pauses and ignores more of them
- Everything is saved when the game closes, even in the middle of an attempt, and a save that gets interrupted
  no longer damages the old one

### Removed

- The sound when picking up a coin, which the original doesn't have

### Known issues

- Icons from shops, chests, online levels and the levels that are missing can't be unlocked yet.
- Only the first four levels can be played.
- Nobody has played it on Windows or macOS yet.

## 1.0.0 (2026-12-27)

The first release.

### Added

- A launcher that finds Geometry Dash in your Steam libraries, or lets you choose its folder
- The main menu and the level selector
- **Stereo Madness**, from start to finish:
  - the cube and the ship, with physics matched to the original at 240 steps per second
  - portals, all three secret coins and the colour changes
  - the camera, trails, sparks and light effects
  - dying, restarting, pausing, the ending and the results screen
  - your best run and collected coins, saved between sessions
- Rings that pulse with the level's own music
- Downloads for Linux and Windows. It also builds from source on macOS.
- The MIT license

### Known issues

- There's no macOS download, because GitHub had no free Mac machine to build it on.
- Only Stereo Madness can be played.
- The ship's trail is slightly out of line.
- The pause menu's animation doesn't match the original yet.
- The rings don't always pulse at the same moments as in the original.
- The results screen can count one jump more than the original.
- Nobody has played it on Windows or macOS yet.

See [the goals](https://github.com/ArthurSimin/tangent/blob/main/GOALS.MD) for what comes next.
