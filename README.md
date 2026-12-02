# sixmoon

**sixmoon** is **srmoon**'s compatibility layer that runs Xbox Series games on PC, from your own dump. It runs the game's x64 code directly on the processor. In place of the console's system it brings its own versions of the libraries, translates the Xbox's Direct3D 12 to the PC's, and recompiles the console's shaders for the PC.

On top of that come NVIDIA DLSS and frame generation (AMD FSR 3 frame generation on other cards), a launcher, its own in-game menu (F1) in the style of the game's menus, keyboard and mouse laid out like PC action games, and a mode that saves memory.

**Version 1.0** brings the launcher, an installer, **native ray tracing** (the game's own ray-tracing programs, running on the PC's card), and the controls redone after the game's own controller screens. **1.0.1** updates itself from the launcher and turns the camera from the keyboard too (I, J, K, L). **1.1.0** brings more native frame rate, the Quality, Balanced, Performance and Custom modes, and the fix of a crash (a texture copy between two block-compressed formats). **1.1.1** makes Quality the most picture and Performance the most frame rate on any PC, asks before full ray tracing turns on, and makes shortcuts in the Start menu and ones that play straight away, without the launcher. **1.1.2** uses about 7 GB less RAM and 4.6 GB less of the card's memory (a set of memory switches AconteseNvidia, by Rafa23xz, also turns on). **1.1.3** shows your own keys and the mouse in the game's prompts, makes the modes put their tabs back to the defaults first, and adds the launcher's Mods and What's new pages. **1.1.4** checks, on Play, what would make the game run better and says where to sort it out, and moves the controls from F1 to the launcher's Controls page (main and second keys, the mouse wheel, keys used twice, inverting the mouse). **1.1.5** redraws the F3 stats panel in the F1 menu's style. **1.1.7** sends the log from the launcher in one click (cleaned of your user and PC names) and says clear problems on the picture. **1.1.6** no longer holds the game on a black screen when Windows is short of memory, and gives "save memory" four levels (off, low, medium, high: the last one takes all of the card's free memory).

## What you need

- Windows 10 or 11 (x64) and a processor with AVX2.
- **32 GB of RAM.** 16 GB is at the limit: only with "Save memory" on and Windows' page file on automatic, and it will stutter.
- An SSD.
- A DirectX 12 graphics card with shader model 6.6. An NVIDIA GeForce RTX card is recommended: DLSS needs one, DLSS frame generation needs an RTX 40 or newer (more than 2x needs an RTX 50). Other cards can use AMD FSR 3 frame generation.
- **Your own dump** of the Xbox Series build v1.0.2.1 (the folder with `game_scarlett_master.exe`). sixmoon carries nothing of the game.

sixmoon is made for Windows. On Linux (Wine/Proton) it may not work; the launcher says so when it sees Wine.

## Getting started

1. Download `sixmoon-1.0.0.zip` from the [releases](https://github.com/srmooon/sixmoon/releases) and unzip it anywhere.
2. Double-click `sixmoon.exe`. The launcher opens.
3. **Your copy of the game:** pick your dump's `game_scarlett_master.exe` (or put `sixmoon.exe` beside it, or a `game` folder with the dump beside `sixmoon.exe`). The launcher tells whether it is the build sixmoon knows.
4. **Install** (optional): puts sixmoon in the Start menu, on the desktop if you want, and in Windows' list of installed apps, from where it can be uninstalled. Saves and settings are not touched by an uninstall.
5. **Recommended settings:** the launcher reads the processor, RAM and graphics card and offers the settings that run best on them. Apply them, or pick your own.
6. **Preload the shaders** (about 15 to 20 minutes, once): the game will not stutter the first time an effect or a place shows.
7. **Play.**

## Modes

In the launcher (Settings) and in F1 (PICTURE > Mode). Quality and Performance set the most picture and the most frame rate on any PC, Balanced the recommended settings for the PC it runs on; the three lock the picture, light and speed settings, and Custom lets you change everything. Controls and System are always yours. Measured on srmoon's PC (RTX 5090, Ryzen 9 9950X3D, 64 GB), walking in the city, frames the game renders:

| Mode | What it sets | fps native (low - median - high) |
|---|---|---|
| Quality | 4K output with DLAA, the Series X profile, no memory saving | 10.7 - 21.6 - 22.9 |
| Balanced | the recommended settings | 15.6 - 24.8 - 28.5 |
| Performance | the Series S profile at 540 lines, DLSS Performance, memory saving, frame generation (4x on an RTX 50) | 23.3 - 28.0 - 30.0 |
| Custom | what you pick | |

Frame generation (4x where the card has it) multiplies what is shown, not what is rendered: 2x, 4x and off render the same. Full ray tracing (experimental) stays out of the modes and asks before it turns on; the game's native ray tracing is always on.

## The launcher

| Page | What is there |
|---|---|
| Home | Play, the recommended settings, your copy of the game (verified or not), preloading the shaders, installing, and a new version: "Update now" downloads it from GitHub, checks it and replaces the program (saves, settings and keys stay) |
| Settings | every setting of the F1 menu, with what each one does |
| Controls | mouse and keyboard on or off, the prompts, the vehicle camera, inverting and capturing the mouse, the mouse sensitivity, and every key with a main and a second one (click it, press the new key, a mouse button or turn the wheel; a key used for two actions shows in yellow) |
| Saves | a backup of the save now, a backup before every start (the last 10 are kept), and putting a backup back (the current save is backed up first) |
| Requirements | what your PC needs, what this PC has, and the optional downloads: NVIDIA DLSS and frame generation (Streamline), AMD FSR 3, Microsoft's newer Direct3D 12 (Agility SDK, for Windows 10), MFG Unlocker |
| Mods | the mods of `%LOCALAPPDATA%\sixmoon\mods` (DLLs sixmoon loads at the start): turn each on or off, add or remove it; and mods others made for sixmoon's base, with a link to each (nothing is downloaded from the launcher) |
| What's new | what changed in each version, from the release's own readme |
| Tools | preload, clear the translated shaders, open the logs, report a bug, show the command windows, the language, install or uninstall, a shortcut on the desktop or in the Start menu, and (once the shaders are preloaded) shortcuts that play straight away (`sixmoon.exe play`, without the launcher and its save backup) |
| About | version, the project's page, releases, credits |

The launcher is in **Portuguese (Brazil), English and Spanish** (Windows' language by default). The command windows stay hidden unless "Show the command windows" is ticked in Tools.

Key editing and the mouse sensitivity are only there with **Mouse and keyboard** on, in the launcher's Controls page (F1 has no controls tab since 1.1.4).

### RecompLauncher

sixmoon ships a `recomplauncher.json`: RecompLauncher sets the game up from your dump folder, preloads the shaders as its "prepare" step, and shows every sixmoon setting on the game's page.

## The F1 menu

F1 opens and closes it in the game. **View + Menu** together on a pad open it too.

| Tab | What is there |
|---|---|
| PICTURE | DLSS, frame generation, frame rate cap, console (Series X or S), picture size, DLSS model |
| LIGHT | sixmoon's light and reflection estimates, fog, full ray tracing (experimental), water light, passes that smear the picture |
| SPEED | Save memory and the layer's performance switches |
| SYSTEM | the game's and the menu's language, FPS in the corner, start notice, the F3 panel, full screen |
| ACTIONS | save, preload shaders, recommended settings, reset to defaults |

- It works with the mouse, the keyboard (arrows, Tab, Enter, Esc) or a pad (d-pad, A, B, LB and RB).
- SAVE writes the settings. If something only applies after a restart, it asks "Restart now?".

## Controls

The game only understands a pad. With **Mouse and keyboard** on, sixmoon turns the keyboard and mouse into an Xbox pad, laid out after the game's own controller screens:

| Key | What it does | Button |
|---|---|---|
| W A S D | move; in a car: throttle, brake/reverse, steer | left stick |
| Mouse | turn the camera (1:1, sensitivity in Controls) | right stick |
| I K J L | turn the camera up, down, left, right without the mouse | right stick |
| Left button | fire · throttle | RT |
| Right button | aim / interact · brake | LT |
| Shift | sprint · horn/nitro · landing gear · swim faster | L3 |
| Space, Enter | jump/climb · handbrake · surface · parachute · dodge | A |
| C, Backspace | crouch · headlights · yaw right in a plane | B |
| R | melee · yaw left in a plane | X |
| F, E | interact · leave the vehicle · quick weapon swap | Y |
| Tab | draw/holster · inventory | LB |
| Q | take cover · quick throw · fire from a vehicle · dive | RB |
| Middle button, X | look behind | R3 |
| Esc, P | pause | Menu |
| M | map | View |
| Arrows | ↑ phone, ↓ objective, ← radio / left signal, → right signal / partner | d-pad |
| F1 / F3 | the sixmoon menu / the stats panel | |

Every key can be changed in the launcher (Controls), with a main and a second key for each action. They are kept in `%LOCALAPPDATA%\sixmoon\bindings.ini`.

## Memory

Measured on srmoon's PC (Ryzen 9 9950X3D, RTX 5090, 64 GB), in the city:

| Mode | RAM in use | fps |
|---|---|---|
| Normal | 21 GB | 21 to 33 |
| Save memory | 16 to 17 GB | 22 to 34 |

"Save memory" makes fewer copies of the game's memory, frees what is left over, and keeps the remaining copies in the graphics card's memory (with Resizable BAR).

Since 1.1.2 a set of memory switches is on in every mode: textures no shader read for a while are let go, copies of the game's memory sit on the card's side, and texture landings write back only the bytes that differ. Measured with the bench script on the same walk (memory committed to the process, not the table's "in use"): 37 GB down to 29.7 GB, and the card's memory 20.3 GB down to 15.7 GB, at the same frame rate.

## Where it stands

- It starts, plays and saves. About 20 to 30 frames rendered a second on srmoon's PC, by mode and place (see Modes), and 2x to 4x that shown with frame generation.
- **The processor and the graphics card both hold it back.** The game waits for each frame to come back: the layer's work on the processor (copying and checking the game's memory), then the card's. Picture settings change the frame rate little.
- **Native ray tracing:** the game's own ray-tracing programs run natively on the PC's card, translated from the console's (the console's one ray-tracing instruction is emulated), always on.
- **Full ray tracing (experimental)** is an extra still being fixed: it also runs the game's builder, which builds the scene for the rays every frame, so the rays light everything. It costs a lot of frame rate and its light lags behind fast camera turns, so it is off by default. Without it, sixmoon's estimate of the indirect light and reflections fills in, for next to nothing.
- The shader translator matches the console's results in every wave32 test program of its differential fuzzer; a few wave64 cases are still open.
- The first time each effect shows, it stutters unless the shaders were preloaded.

## Where things are

- Settings: `%LOCALAPPDATA%\sixmoon\sixmoon-settings.txt` (written by the launcher and the F1 menu)
- Keys: `%LOCALAPPDATA%\sixmoon\bindings.ini`
- Saves: `%LOCALAPPDATA%\sixmoon\data`; backups: `Documents\sixmoon saves`
- Logs: `%LOCALAPPDATA%\sixmoon\logs`
- Shader and pipeline cache: `%LOCALAPPDATA%\sixmoon\cache`
- Installed program: `%LOCALAPPDATA%\Programs\sixmoon`

## Building from source

You need [Rust](https://rustup.rs) (the project pins the version) and the Visual Studio Build Tools with "Desktop development with C++" (the Windows SDK gives `sixmoon.exe` its icon).

```powershell
cargo build --release --locked -p sixmoon      # target\release\sixmoon.exe
cargo test --workspace --locked
cargo xtask policy                              # nothing of the game in the tree
```

The command line is still there for scripts: `sixmoon play [game_scarlett_master.exe]`, `sixmoon play --preload-only`, `sixmoon get-dlss`, `sixmoon get-fsr`, `sixmoon get-d3d12`, `sixmoon install --desktop`, `sixmoon uninstall`, `sixmoon update`, and `sixmoon --help` for the rest.

## Origin and license

sixmoon is a modified version (since 2026-11-28) of free software under GPL-3.0-or-later. It was built on foxhound, VIctory and the projects they are based on. The license is the same, and it is in [LICENSE](LICENSE). The one file outside it is named in [docs/asset-policy.md](docs/asset-policy.md).

DLSS, frame generation, Reflex and Streamline are NVIDIA's, under NVIDIA's licenses; FidelityFX FSR 3 is AMD's; the Agility SDK is Microsoft's. sixmoon does not carry those files; the launcher downloads them from their makers.
