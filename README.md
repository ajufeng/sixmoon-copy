# sixmoon

**sixmoon** is **srmoon**'s compatibility layer that runs Xbox Series games on PC, from your own dump. It runs the game's x64 code directly on the processor. In place of the console's system it brings its own versions of the libraries, translates the Xbox's Direct3D 12 to the PC's, and recompiles the console's shaders for the PC.

On top of that come NVIDIA DLSS and frame generation, its own menu (F1) in the style of the game's menus, keyboard and mouse laid out like PC action games, and a mode that saves memory.

## What you need

- Windows 10 or 11 (x64) and a processor with AVX2.
- **32 GB of RAM.** 16 GB is at the limit: only with "Save memory" on and Windows' page file on automatic, and it will stutter.
- An SSD.
- An NVIDIA GeForce RTX card with a recent driver. Frame generation needs an RTX 40 or newer, with hardware-accelerated GPU scheduling on. More than 2x needs an RTX 50.
- Resizable BAR on in the BIOS, for the mode that keeps copies in the card's memory.
- [Rust](https://rustup.rs) (the project pins the version) and the Visual Studio Build Tools with "Desktop development with C++".
- **Your own dump** of the Xbox Series build v1.0.2.1 (the folder with `game_scarlett_master.exe`). sixmoon carries nothing of the game.

## How to start it

Once:

```powershell
copy sixmoon.example.toml sixmoon.toml      # then set game_dir to your dump's folder
.\Get-NVIDIA-DLSS.cmd                        # NVIDIA's DLSS and frame generation files, about 70 MB
cargo build --release --locked -p sixmoon
```

To play:

```powershell
scripts\play-nvidia.ps1 -Exe 'D:\Games\MyDump\game_scarlett_master.exe'
```

### The first time

1. A few seconds after the start, the **recommended settings** show. They read the processor, the RAM, the graphics card and its memory, and show what will be set for the best performance: console (Series X from 32 GB of RAM and a 12 GB card, else Series S, whose textures are smaller), DLSS, frame generation, Save memory (below 48 GB) and mouse look. YES applies them and restarts the game.
2. Then it asks whether to **preload the shaders**. The benefit: no stutter when an effect or a place shows for the first time. It takes about 15 to 20 minutes: the game closes, translates everything and starts again by itself. The game shows most of its pipelines only the first time it loads the world, so once it has, sixmoon asks once more; that second preload is quick (the shaders are done, only the new pipelines are made), and from then on the game is steady. It also asks again after a change of a setting the translations depend on.

## The F1 menu

F1 opens and closes it. **View + Menu** together on a pad open it too.

| Tab | What is there |
|---|---|
| PICTURE | DLSS, frame generation, frame rate cap, console (Series X or S), picture size, DLSS model |
| LIGHT | indirect light estimate, reflections, fog, the game's ray tracing (slow), water light, passes that smear the picture |
| SPEED | Save memory and the layer's performance switches |
| CONTROLS | mouse look, and every key (each can be rebound) |
| SYSTEM | the menu's language, FPS in the corner, start notice, the F3 panel, full screen |
| ACTIONS | save, preload shaders, recommended settings, reset to defaults |

- It works with the mouse (hover, click, the wheel scrolls the list), the keyboard (arrows, Tab, Enter, Esc) or a pad (d-pad, A, B, LB and RB).
- Texts in Portuguese, English and Spanish.
- SAVE writes the settings. If something only applies after a restart, it asks "Restart now?".
- The game's own language is changed in the game's own menu.

## Controls

The game only understands a pad. sixmoon turns the keyboard and mouse into an Xbox pad, with the game's own controller layout put on the keys PC action games use:

| Key | On foot | In a car | Button |
|---|---|---|---|
| W A S D | walk | steer, speed up, brake | left stick |
| Mouse | turn the camera (with "Mouse look") | | right stick |
| Left button | fire | speed up | RT |
| Right button | aim / interact with people | brake / reverse | LT |
| Shift | run | horn | L3 |
| Space | jump / climb | handbrake | A |
| Ctrl | crouch | duck | B |
| R | punch / melee | hit with the door | X |
| F | interact, enter a vehicle | leave the vehicle | Y |
| Q | cover | shoot | RB |
| Tab | loadout / holster | sidearm | LB |
| C | look behind | | R3 |
| M | map | map | View |
| Esc | pause | pause | Menu |
| Arrows | ↑ phone, ↓ objective, ← radio, → partner | ← car menu | d-pad |

While aiming (right button held), **E, R and F** press **A, Y and X**: the options the game lists beside someone you aim at (talk and others). Let go, and R and F punch and interact again.

Enter and Backspace also work as A and B, for the game's menus. In F1, CONTROLS, every line can take another key: press Enter (or click), then the new key or mouse button. It applies at once and is saved.

## Memory

Measured on srmoon's PC (Ryzen 9 9950X3D, RTX 5090, 64 GB), in the city:

| Mode | RAM in use | fps |
|---|---|---|
| Normal | 21 GB | 21 to 33 |
| Save memory | 16 to 17 GB | 22 to 34 |

"Save memory" makes fewer copies of the game's memory, frees what is left over, and keeps the remaining copies in the graphics card's memory (with Resizable BAR). The card's memory use follows the card's size by itself.

## Where it stands

- It starts, plays and saves. About 25 to 33 frames rendered a second, and 2x to 4x that with frame generation.
- **The processor and the graphics card both hold it back.** The game waits for each frame to come back: the layer's work on the processor (copying and checking the game's memory, about 20 to 27 ms a frame, much of it beside the frame), then the card's (about 25 ms a frame even on an RTX 5090, measured with the diagnostics timeline). No one part is big: picture settings change the frame rate little.
- No real ray tracing. The game's own can be turned on, but it is slow and the picture breaks; an estimate of indirect light and reflections stands in for it.
- The first time each effect shows, it stutters unless the shaders were preloaded (and preloaded again after the first time in the world, as the menu asks).

## Launcher options

| Option | What it does |
|---|---|
| *(none)* | what the F1 menu saved |
| `-FrameGen`, `-FrameGenX 4` | frame generation on from the start, 2 to 6 frames shown for each one rendered |
| `-Dlss off` / `dlaa` / `balanced` / `performance` | the game's own upscaling, or another DLSS mode |
| `-Fps 60` | a frame rate cap (30 is the game's own) |
| `-SeriesS` | the Series S profile: 1280x720 inside, lighter |
| `-Res 1080to1440` / `4k` | the scene at 1080p upscaled by the game, or the stock 4K output |
| `-Build diag` | the diagnostics build (slower; captures and the profiler) |
| `-Preload` | preload the shaders before the start |

What the F1 menu saved (`sixmoon-settings.txt`) goes over these options. Delete that file to go back to them.

## Where things are

- Logs: `%LOCALAPPDATA%\sixmoon\logs`
- Saves: `%LOCALAPPDATA%\sixmoon\data`
- Shader and pipeline cache: `%LOCALAPPDATA%\sixmoon\cache`
- NVIDIA's files: `%LOCALAPPDATA%\sixmoon\nvidia-sdk`

## Origin and license

sixmoon is a modified version (since 2026-11-28) of free software under GPL-3.0-or-later. It was built on foxhound and the projects foxhound is based on. The license is the same, and it is in [LICENSE](LICENSE). The one file outside it is named in [docs/asset-policy.md](docs/asset-policy.md).

DLSS, frame generation, Reflex and Streamline are NVIDIA's, under NVIDIA's licenses. sixmoon does not carry those files; `Get-NVIDIA-DLSS.cmd` downloads them from NVIDIA.
