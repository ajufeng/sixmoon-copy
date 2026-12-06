# sixmoon

**sixmoon** is **srmoon**'s compatibility layer that runs Xbox Series games on PC, from your own dump. It runs the game's x64 code directly on the processor. In place of the console's system it brings its own versions of the libraries, translates the Xbox's Direct3D 12 to the PC's, and recompiles the console's shaders for the PC.

On top of that come NVIDIA DLSS and frame generation, a launcher, its own in-game menu (F1) in the style of the game's menus, keyboard and mouse laid out like PC action games, **achievements**, **cheats** and memory saving that picks itself.

**Discord:** [discord.gg/bxB7v6ghkU](https://discord.gg/bxB7v6ghkU): report bugs (with a picture, a video and the log), ask for help, follow the news and talk to srmoon directly. The launcher has a Discord button on its home and About pages.

## New in 1.3.11: logs during the shader preparation

- **Logs sent during the shader preparation say so.** After each update the first start prepares the shaders before the game, and that part wrote nothing in the log: four logs on the Discord came in empty. The log now begins before it and says how long it took and how it ended.

## New in 1.3.10: Police forget you (test)

- **New test cheat: Police forget you.** It replaces Cancel police reports, which did nothing (what it called only cuts the police radio's voice). It takes you off the game's crime lists and clears the wanted level, so the police may forget your looks and your clothes. It is an experiment: no other trainer has it, so say on the Discord whether it worked (and send the log). F1 > Cheats > Player.

## New in 1.3.9: shaders kept, C: not filled

- **No preparing the shaders again.** 1.3.8 changed the shader translator's fingerprint by mistake, so everyone who updated started making the shaders from scratch (more stutter at first). In 1.3.9 the shaders made before 1.3.8 count again.
- **sixmoon stops filling up C:.** When the translator changes, the old version's shaders are now deleted on their own, bit by bit and without slowing the game (17.9 GB of unused ones on a test PC). Old logs (logs\old) now keep the newest 10 and at most 3 GB more. Thanks, TheRealAce.

## New in 1.3.8: phone videos, clearer logs

- **Phone videos play again.** The Skip startup videos setting (System tab) also skipped the game's own videos, like the ones on the in-game phone, which showed stripes. It now skips only the videos at the start of the game. Thanks, DedHed.
- **Clearer logs.** Send log now adds a summary: the card, the mode, how long you played, the fps, the memory at the end and the last error. When Windows runs out of memory before the game's own warning, the launcher now says so; and when the game does not open, the reason is written in the log.
- **News on Discord.** Every new version is now announced in the server's news channel.
- **Thanks** to everyone who sent a log or reported a bug: AlKlep, akhu92, adcraft0127, JediofWeed, leandro and DedHed.

## New in 1.3.7: Max performance mode

- **New mode: Max performance.** Performance without the particle light indoors, for about a quarter more frame rate (smoke and dust indoors may come out too bright). In the launcher's settings and the F1 menu.
- **Portwatch test with more fps.** The Portwatch test mode now turns the particle light indoors off too; Quality, Balanced and Performance keep it on. Pick the mode again to get it.
- **A mode puts the light back.** Picking a mode in the F1 menu now puts every light setting back to the default, the fog and particle light too, as picking one in the launcher already did.

## New in 1.3.6: skip the startup videos

- **Skip the startup videos.** A new setting, Settings > System > Skip startup videos (also in the F1 menu, where it works live): when on, the logo and intro videos end right away. It may skip other videos of the game that do not loop too; turn it off in F1 and the next video plays again. Off by default. Asked for by a player on the Discord.

## New in 1.3.5: no white smoke indoors

- **No more white smoke indoors.** In some rooms (a bar, the boat shed) smoke and dust took the sky's light and filled the place with a thick white or blue veil. The particle light indoors is now on by default, so they are no brighter than the light around them. It costs some frame rate (about a quarter on a fixed test); to trade it back, turn off Particle light indoors in the F1 menu, Light tab.
- **Clearer fog cap setting.** In the F1 menu, the fog cap's last choice was called None, which looked like "no fog" but meant no cap, the most fog. It is now called No cap (most fog).

## New in 1.3.4: Discord status, better noclip keys

- **Discord status.** While you play, your Discord profile shows you are playing sixmoon, the version and mode, how long you have played, and a button to the sixmoon server. It only talks to the Discord app open on your PC: no account, no password, nothing that slows the game. Without Discord open nothing happens. Turn it off in Settings > System > Discord status.
- **Noclip with better keys.** W and S move where the camera looks, A and D go to the sides, Shift goes up, Ctrl goes down and Space goes faster.

## New in 1.3.3: no stutter on big cards, logs with a name

- **No more stutter on big cards in long sessions.** With frame generation on, sixmoon kept 30 % of the card's memory for it, sized for a 12 GB card: on a 32 GB card that was 9.4 GB held back, and in a busy place after an hour (a race with many cars) the textures ran out of room and were let go and loaded again, a slow frame about one second in six. What is kept for frame generation now stops at 3.5 GB; cards up to 12 GB are as before.
- **Logs say whose they are.** Send the log to srmoon now asks for your Discord name (once: the launcher remembers it), and the name shows at the top of the log in the staff channel, so srmoon can answer you.

## New in 1.3.2: Discord, the launcher's own icon

- **sixmoon on Discord.** The launcher has a Discord button on its home and About pages: report bugs, ask for help, follow the news and talk to srmoon directly. The Send the log to srmoon button now posts the log to the staff channel of the new server.
- **The launcher's own icon on the taskbar.** The launcher's window shows sixmoon's moon on the taskbar and in Alt+Tab, no longer Windows PowerShell's icon, and no longer groups with other PowerShell windows.

## New in 1.3.1: the light waits until it is ready

- **The light waits until it is ready.** Right after a place loads, the light that stands in for ray tracing no longer grows in over the first seconds (it looked like ray tracing switching on): the game's own light shows until the estimate is ready, for the fog and the reflections too. The fps does not change, and the shaders are not prepared again.

## New in 1.3.0: faster shaders, new light options, cheats kept

- **Faster shaders.** Five improvements to the shader translator: fewer guards around multiplications, constant reads moved out of loops, thread masks built with fewer operations, no cross-thread read of a value every thread already holds, and one more clean-up pass. On the author's fixed bench: 25 fps against 23.4 for 1.2.6 (median), the 1% low the same. **The shaders are prepared again once** (the first start, or Preload in the launcher).
- **New light options** (F1, Light; both off by default): **Particle light indoors** keeps dust, smoke and particles indoors no brighter than the light around them, but costs about 25% of the fps; **Indoor fog** keeps the fog near you no brighter than the wall you look at, so a dark room with a bright window is not covered by a white veil. **Fog cap** now changes at once, from 0.1 to 2. These three change in any mode (the rest of the Light tab still needs Mode > Custom).
- **Cheats are kept:** the cheats you switch on come back on at the next start. A new **On now** page (first in F4 and in the Cheats tab) lists them: Enter switches one off, **Switch all off** all of them. **Infinite focus** with a **Focus bar** choice (1 to 6).
- **Menu:** the list scrolls only with the wheel or the keys (the pointer resting at the bottom no longer scrolls it).
- **Launcher:** no more empty black window beside it where Windows opens new windows of commands in Windows Terminal.

## New in 1.2.6: the game no longer closes on a refused list, cheats by save

- **No more closing when the card refuses a list of drawing commands.** Twice in some twenty hours of play the card refused one, just after the game began a video, and the game closed. Now a list with no work runs in its place: at most a part of one frame is missing, and the game goes on.
- **Cheats by save:** on a save already played with cheats (its achievements are gone for good), the Cheats tab opens without asking to turn cheats on again. On a save that still gives achievements it still asks first.

## New in 1.2.5: a fuller F3 panel

- **Version and setup:** the panel names sixmoon's version, the mode (Quality, Balanced, Performance...), the frame rate cap, the graphics card with its memory and the processor, so a screenshot tells what was played on.
- **Average and 1% low** frame rates of the last two minutes, beside the frame rate now.
- **Memory warnings in red:** when the card's memory is full and some of it went to the PC's RAM, when the PC's RAM is almost full (Windows then uses the disk), and when other programs take much of the processor. The card's row "In the PC's RAM" shows how much it keeps there.

## New in 1.2.4

- **F4: the cheats beside the game.** F4 opens the cheats alone, in a panel at the right of the picture with the game in view; F1 over it opens the whole menu.
- **A pad works the menu.** Once the menu is open: the d-pad or the left stick picks and changes, A is Enter, B goes back, LB/RB turn the tabs, Y swaps the menu and the cheats panel.
- **Search in the lists.** The lists of vehicles, weapons and characters have a search at the top: type on the keyboard, or pick letters with ◄ ► and A on a pad (X deletes one).
- **The cheats' data in one click.** The launcher's Cheats page has a **Download** button: sixmoon makes the lists and data the cheats need on your PC, from GHST Trainer's public source on GitHub (about 0.5 MB, once).
- **New cheats:** a weapon with a silencer, and clearing the police's reports on you (what they know besides the wanted level). Clearing the wanted level clears the reports too.
- **Fixed: digits missing on a door's keypad.** Small textures the game paints by itself (a keypad's screen) stopped being looked at after about 20 seconds, so what was typed later never showed. They are now looked at for as long as they are shown.
- **Fixed: something left out for good after a long session.** When Windows ran short of memory after hours of play, a pipeline the driver refused stayed missing for the rest of the run (a keypad with no digits). It is now made again a moment later.

## New in 1.2.3

- **No white bar on the launcher.** Windows' title bar is gone: the dark background goes all the way up, with minimize, maximize and close buttons in sixmoon's style. Dragging, resizing and snapping work as before. The "Update now" window has a dark title bar too.

## New in 1.2.2: an installer

- **`sixmoon-setup.exe`** sits beside the zip in the [releases](https://github.com/srmooon/sixmoon/releases). Open it and press **Install**: it downloads the newest version from GitHub, checks the file against the size and SHA-256 GitHub lists, and installs sixmoon as an app (Start menu, the desktop if you want, Windows' list of installed apps). No zip to unpack. Already installed? It updates it; saves, settings and achievements stay as they are.
- It is small (under half a megabyte) because it carries no sixmoon of its own, so it always installs the newest release. The zip is still there for whoever prefers it.
- The first time, Windows may say **"Windows protected your PC"**: click **More info**, then **Run anyway**. sixmoon is open source and built in the open, but it has no paid signing certificate.

## New in 1.2.1

- **The whole trainer in F1.** The CHEATS tab now has nearly everything a trainer has, in pages: player, attributes, money, weapons, character, vehicle, cars, boats and aircraft to spawn, teleport, world, weather, time and info (see [Cheats](#cheats)).
- **A Turn cheats on button.** The tab starts locked; the button warns that the save loses achievements for good and unlocks only when pressed again.
- **F1 says AT RESTART** beside a changed setting that applies only at the next start, and what the running game has now.
- **The launcher's Cheats page** groups the toggles as F1 does.

## New in 1.2.0, the biggest update yet

- **Achievements.** The game's 55 achievements, with name, description, points and icon, in the launcher and in F1. When the game gives one, a card with its icon and a sound shows on the picture; a platinum sound plays when you have them all. They are kept on your PC and in `Documents\sixmoon saves`, so an uninstall does not lose them.
- **Cheats.** 28 of them, in F1 and in the launcher: 13 you switch on and off (god mode, infinite ammo, focus/stamina/health always full, never wanted, never fall, fast run, invisible, police ignore you, everyone ignores you, endless breath underwater, invincible vehicle, slow motion, empty streets) and 15 you do once (heal, clear or raise the wanted level, the game's four weapon sets, repair, flip, vehicle boost, go 10 m ahead, four times of day).
- **Honest achievements.** A cheat or a mod turns achievements off until the game closes, and a save written after that never gives them again. A save not made on your PC (downloaded or copied) gives none either.
- **Speed always on.** Everything that gives frame rate is on in every mode; the Speed tab is gone and memory saving picks itself from your PC's RAM and card. The modes change only the picture.
- **Less stutter the first time in a place.** Preloading the shaders now stores every pipeline the game knows, not only those of places already visited. After updating, preload once more.
- **Portwatch test mode**, the settings the site asks for its tests.
- **Ray tracing on the RTX cores (being tested, off by default):** far shadows through the leaves, real reflections on water and floors, and bounced light.
- **NVIDIA only.** sixmoon is made and tested on NVIDIA cards; AMD and Intel cards are refused at the start, and FSR is gone.
- **RecompLauncher** now opens sixmoon's launcher.

The full list of every version is on the launcher's What's new page and in the [releases](https://github.com/srmooon/sixmoon/releases).

## What you need

- Windows 10 or 11 (x64) and a processor with AVX2.
- **32 GB of RAM.** 16 GB is at the limit: sixmoon saves memory by itself there, but Windows' page file must be on automatic, and it will stutter.
- An SSD.
- An **NVIDIA GeForce RTX** card. AMD and Intel cards are refused at the start: sixmoon is made and tested on NVIDIA only (DLSS, DLSS frame generation and the RTX ray tracing are NVIDIA's). DLSS frame generation needs an RTX 40 or newer (more than 2x needs an RTX 50).
- **Your own dump** of the Xbox Series build v1.0.2.1 (the folder with `game_scarlett_master.exe`). sixmoon carries nothing of the game.

sixmoon is made for Windows. On Linux (Wine/Proton) it may not work; the launcher says so when it sees Wine.

## Getting started

1. **The easy way:** download **`sixmoon-setup.exe`** from the [releases](https://github.com/srmooon/sixmoon/releases), open it and press **Install** (step 4 done for you), then open sixmoon from the Start menu. **Or** download `sixmoon-1.3.11-windows.zip` and unzip it anywhere. Already on an older version? Press **Update now** in the launcher instead.
2. Double-click `sixmoon.exe` (or its shortcut). The launcher opens.
3. **Your copy of the game:** pick your dump's `game_scarlett_master.exe` (or put `sixmoon.exe` beside it, or a `game` folder with the dump beside `sixmoon.exe`). The launcher tells whether it is the build sixmoon knows.
4. **Install** (optional): puts sixmoon in the Start menu, on the desktop if you want, and in Windows' list of installed apps, from where it can be uninstalled. Saves, settings and achievements are not touched by an uninstall.
5. **Recommended settings:** the launcher reads the processor, RAM and graphics card and offers the settings that run best on them.
6. **Preload the shaders** (about 15 to 20 minutes, once, and once more after updating to 1.2.0): the game will not stutter the first time an effect or a place shows.
7. **Play.**

## Modes

In the launcher (Settings) and in F1 (PICTURE > Mode). Everything that gives frame rate is on in all of them; a mode only sets the picture.

| Mode | What it sets |
|---|---|
| Quality | 4K output with DLAA, the Series X profile |
| Balanced | the recommended picture for the PC it runs on |
| Performance | the Series S profile at 540 lines, DLSS Performance, frame generation (4x on an RTX 50) |
| Portwatch test | what the site asks for its tests: Series X, 4K output with DLSS Quality (1440p inside), no frame generation |
| Custom | what you pick |

Frame generation multiplies what is shown, not what is rendered. The RTX ray tracing stays out of the modes (F1, LIGHT, "Ray tracing (RTX)").

## Achievements

The launcher's **Achievements** page and the F1 menu's **ACHIEVEMENTS** tab list the game's 55 achievements: name, what it asks, points, icon (grey until you earn it), secret ones hidden until earned, and the date you earned each. The top shows how many you have and your points out of 1000.

- When the game gives one, a card with its icon, name and points slides in at the top of the picture, with a chime. The last one gives the **platinum** card and its own sound.
- They are written twice: in `%LOCALAPPDATA%\sixmoon` and in `Documents\sixmoon saves`. Uninstalling sixmoon keeps both, and either one brings the other back.
- **Only honest ones count.** A cheat used or a mod turned on stops achievements until the game closes, and the save written in that session is marked: loading it later still gives none. A save sixmoon never wrote on your PC (downloaded or copied in) gives none either. The F1 tab says when and why they are off. The marks are only fingerprints of the save as written, never the save itself.
- The list of names and the icons come from the game, so they are not in this repository or in the zip.

## Cheats

The F1 menu's **CHEATS** tab and the launcher's **Cheats** page. The tab starts locked: **Turn cheats on** warns that the save will never give achievements again, and unlocks the tab when pressed a second time. Toggles show ON or OFF, actions DO IT, numbers and choices ‹ › and a line at the bottom says what came of the last one. Esc goes back a page. In the launcher you tick which toggles start on with the game.

| Page | What is there |
|---|---|
| Player | heal, god mode, infinite ammo and stamina, fast run, bullet, fire, explosion and fall proof, no ragdoll, bars always full, wanted level (set, clear, one more, never), invisible, police or everyone ignore you, super jump, noclip, freeze, endless breath, explosive bullets, one-shot kills, relationship, criminal profile |
| Attributes | Lucia's and Jason's health, stamina, melee and focus ranks |
| Money | add money through the game's own reward (up to its $20,000 cash limit), or set cash past it (up to $2,000,000: back the save up first) |
| Weapons | the game's four cheat sets, a kit, or any weapon one by one, in your hands or dropped at your feet |
| Character | become any character of the list, and yourself again |
| Vehicle | repair, flip, boost, invincible, engine off, more power, tyres, auto-repair, invisible, seatbelt, doors, locks, lights, windows, jump, stop, power and speed limit, dirt, get in the nearest, explode, NOS on Shift, juggernaut, nitrous; cars, boats and aircraft to spawn |
| Teleport | the map's marker, three saved places, forward, up, down, the nearest vehicle, go to the other protagonist or bring them |
| World | times of day, freeze time, slow motion, clear the area, skip mission, skip checkpoint on fail, skip cutscene, spawn a companion or a prop, what you look at, traffic and people, empty streets, no cops, trains or boats, people flee, gravity, rain, wind, clear effects, stop the camera shake, next radio station |
| Weather, Time, Info | any weather now, natural or frozen; any hour, an hour on or back, the PC's clock; where you are, speed, health, wanted level, fps |

The lists of vehicles, weapons and characters (`trainer-lists.txt`) and the data that spawning, one weapon, the companion, the prop, clearing the area, skipping and money need (`trainer-sites.txt`) are the game's, so they are not in sixmoon: `sixmoon get-cheat-data` (the launcher's Cheats page, Download) makes both on the player's PC from GHST Trainer's public source (v0.4.5, about 0.5 MB from GitHub, each file checked against the copy tested) into `%LOCALAPPDATA%\sixmoon`. Without them those rows say what is missing.

The cheats are written from scratch in sixmoon. Most call the game's own script functions, found in the running game by the shape of their code; the rest call the game's own functions the data file names. They follow [GHST Trainer](https://github.com/yrndeen/ghst-trainer) (GPL-3.0-or-later) by El1xr and Mandy, which made them for an earlier base and is credited for it. Remember: **any cheat turns achievements off** (see above).

## The launcher

| Page | What is there |
|---|---|
| Home | Play, the recommended settings, your copy of the game (verified or not), preloading the shaders, installing, and a new version: "Update now" downloads it from GitHub, checks it and replaces the program (saves, settings, keys and achievements stay) |
| Settings | every setting of the F1 menu, with what each one does |
| Controls | mouse and keyboard on or off, the prompts, the vehicle camera, inverting and capturing the mouse, the mouse sensitivity, and every key with a main and a second one (click it, press the new key, a mouse button or turn the wheel; a key used for two actions shows in yellow) |
| Saves | a backup of the save now, a backup before every start (the last 10 are kept), and putting a backup back (the current save is backed up first) |
| Achievements | the 55 achievements, your total and points, a button to open the folder of the copy |
| Cheats | the warning about achievements and the toggles that start on with the game, grouped by F1's pages |
| Requirements | what your PC needs, what this PC has, and the optional downloads: NVIDIA DLSS and frame generation (Streamline), Microsoft's newer Direct3D 12 (Agility SDK, for Windows 10), MFG Unlocker |
| Mods | the mods of `%LOCALAPPDATA%\sixmoon\mods` (DLLs sixmoon loads at the start): turn each on or off, add or remove it; and mods others made for sixmoon's base, with a link to each (nothing is downloaded from the launcher). A mod on turns achievements off |
| What's new | what changed in each version, from the release's own readme |
| Tools | preload, clear the translated shaders, open the logs, send the log, report a bug, show the command windows, the language, install or uninstall, shortcuts on the desktop or in the Start menu, and shortcuts that play straight away |
| About | version, the project's page, releases, credits |

The launcher is in **Portuguese (Brazil), English and Spanish** (Windows' language by default). When the game closes with an error it offers to **send the log** to srmoon in one click, cleaned of your Windows user name and your PC's name; nothing is sent without that click.

### RecompLauncher

sixmoon ships a `recomplauncher.json`: RecompLauncher sets the game up from your dump folder and preloads the shaders as its "prepare" step. Its Play opens sixmoon's own launcher, where the settings, the achievements and the cheats are.

## The F1 menu

F1 opens and closes it in the game (from the keyboard: on a pad, both sticks clicked together are a move of the game's, so they open it only with `SIXMOON_MENU_PAD=1`). Once it is open, a pad works it: the d-pad or the left stick picks and changes, A is Enter, B goes back, LB/RB turn the tabs, Y swaps the menu and the cheats panel.

**F4** shows the cheats alone, in a panel at the right with the game in view. The lists of vehicles, weapons and characters have a search at the top: type on the keyboard, or pick letters with ◄ ► and A on a pad (X deletes one).

| Tab | What is there |
|---|---|
| PICTURE | the mode, DLSS, frame generation, frame rate cap, console (Series X or S), picture size, DLSS model |
| LIGHT | sixmoon's light and reflection estimates, fog, the RTX ray tracing (being tested), water light, passes that smear the picture |
| SYSTEM | the game's and the menu's language, FPS in the corner, start notice, the F3 panel, full screen |
| ACTIONS | save, preload shaders, recommended settings, reset to defaults |
| ACHIEVEMENTS | every achievement, earned or not, with its icon and points |
| CHEATS | every cheat, on the spot |

- It works with the mouse, the keyboard (arrows, Tab, Enter, Esc) or a pad (d-pad, A, B, LB and RB).
- SAVE writes the settings. If something only applies after a restart, it asks "Restart now?".
- F3 shows the stats panel; F8 marks a bug in the log with a screenshot.

## Controls

The game only understands a pad. With **Mouse and keyboard** on, sixmoon turns the keyboard and mouse into an Xbox pad, laid out after the game's own controller screens, and the game's prompts show your own keys and the mouse:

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
| F4 | the cheats alone, in a panel at the right with the game in view | |

Every key can be changed in the launcher (Controls), with a main and a second key for each action. They are kept in `%LOCALAPPDATA%\sixmoon\bindings.ini`.

## Memory

Memory saving is no longer a setting: sixmoon picks it from the PC's RAM and graphics card at every start, and takes from the card's free memory what it needs (copies of the game's memory on the card's side with Resizable BAR, textures no shader read for a while let go, only the bytes that differ written back). On a PC with plenty of both it stays off.

When something is clearly wrong (Windows out of memory, the RAM full, other programs holding much of the card), a yellow card at the top of the picture says what it is and what to do.

## Where it stands

- It starts, plays and saves. About 20 to 30 frames rendered a second on srmoon's PC (RTX 5090, Ryzen 9 9950X3D, 64 GB), by mode and place, and 2x to 4x that shown with frame generation.
- **The processor and the graphics card both hold it back.** The game waits for each frame to come back: the layer's work on the processor (copying and checking the game's memory), then the card's. Picture settings change the frame rate little.
- **Native ray tracing:** the game's own ray-tracing programs run natively on the PC's card, translated from the console's, always on.
- **RTX ray tracing (being tested):** the game's rays on the card's ray-tracing cores, for far shadows through the leaves, reflections and bounced light. Off in every mode for now: it weighs on the processor and can break up the sound.
- The shader translator matches the console's results in every wave32 test program of its differential fuzzer; a few wave64 cases are still open.
- The first time each effect shows, it stutters unless the shaders were preloaded.

## Where things are

- Settings: `%LOCALAPPDATA%\sixmoon\sixmoon-settings.txt` (written by the launcher and the F1 menu)
- Keys: `%LOCALAPPDATA%\sixmoon\bindings.ini`
- Saves: `%LOCALAPPDATA%\sixmoon\data`; backups: `Documents\sixmoon saves`
- Achievements: `%LOCALAPPDATA%\sixmoon\achievements.txt` and `Documents\sixmoon saves\achievements.txt`
- Logs: `%LOCALAPPDATA%\sixmoon\logs`
- Shader and pipeline cache: `%LOCALAPPDATA%\sixmoon\cache`
- Installed program: `%LOCALAPPDATA%\Programs\sixmoon`

`SIXMOON_HOME` moves all of `%LOCALAPPDATA%\sixmoon` elsewhere (for a full C: drive).

## Building from source

You need [Rust](https://rustup.rs) (the project pins the version) and the Visual Studio Build Tools with "Desktop development with C++" (the Windows SDK gives `sixmoon.exe` its icon).

```powershell
cargo build --release --locked -p sixmoon      # target\release\sixmoon.exe
cargo build --release --locked -p sixmoon-setup   # target\release\sixmoon-setup.exe, the installer
cargo test --workspace --locked
cargo xtask policy                              # nothing of the game in the tree
```

The command line is still there for scripts: `sixmoon play [game_scarlett_master.exe]`, `sixmoon play --preload-only`, `sixmoon get-dlss`, `sixmoon get-d3d12`, `sixmoon install --desktop`, `sixmoon uninstall`, `sixmoon update`, and `sixmoon --help` for the rest.

## Version history

**1.0** the launcher, an installer, native ray tracing and the controls redone after the game's own screens. **1.0.1** updates from the launcher, the camera on I, J, K, L. **1.1.0** more native frame rate, the modes, a crash fixed. **1.1.1** Quality and Performance the same on any PC, shortcuts that play straight away. **1.1.2** about 7 GB less RAM and 4.6 GB less of the card's memory. **1.1.3** your own keys in the game's prompts, the Mods and What's new pages. **1.1.4** checks before playing, the controls in the launcher. **1.1.5** the F3 panel in the F1 menu's style. **1.1.6** no black screen when Windows is short of memory, memory saving in levels. **1.1.7** the log sent from the launcher in one click, clear problems said in the game. **1.2.0** achievements, cheats, speed always on, less first-time stutter, NVIDIA only. **1.2.1** the whole trainer in F1's cheats, a Turn cheats on button, AT RESTART in F1. **1.2.2** an installer, `sixmoon-setup.exe`. **1.2.3** the launcher without Windows' white title bar. **1.2.4** F4's cheats panel, a pad in the menu, search, the cheats' data from the launcher, keypad fixes. **1.2.5** the F3 panel with the version, the mode, the PC, average and 1% low, memory warnings. **1.2.6** no closing when the card refuses a list, cheats by save. **1.3.0** faster shaders, new light options, cheats kept, the On now page. **1.3.1** the light waits until it is ready. **1.3.2** Discord, the launcher's own icon. **1.3.3** no stutter on big cards, logs with a name. **1.3.4** Discord status, better noclip keys. **1.3.5** no white smoke indoors. **1.3.6** skip the startup videos. **1.3.7** Max performance mode. **1.3.8** phone videos, clearer logs. **1.3.9** shaders kept, C: not filled. **1.3.10** Police forget you (test). **1.3.11** logs during the shader preparation.

## Origin and license

sixmoon is a modified version (since 2026-11-28) of free software under GPL-3.0-or-later. It was built on foxhound, VIctory and the projects they are based on. The license is the same, and it is in [LICENSE](LICENSE). The one file outside it is named in [docs/asset-policy.md](docs/asset-policy.md).

The cheats follow GHST Trainer (GPL-3.0-or-later). The native functions' names and argument lists come from the community's NativeDB (CC BY 4.0).

DLSS, frame generation, Reflex and Streamline are NVIDIA's, under NVIDIA's licenses; the Agility SDK is Microsoft's. sixmoon does not carry those files; the launcher downloads them from their makers.
