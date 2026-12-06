sixmoon 1.3.11 (by srmoon)
=========================

Runs Xbox Series games on PC, from YOUR OWN dump. sixmoon carries nothing of
the game (nor does the pipeline list: see PIPELINES below and ASSETS.md).

DISCORD: https://discord.gg/bxB7v6ghkU
  Bugs (send a picture, a video and the log), help, news and talking to
  srmoon directly. The launcher has a Discord button on its home and About.

NEW IN 1.3.11
- Logs sent during the shader preparation say so. After each update the
  first start prepares the shaders before the game, and that part wrote
  nothing in the log: four logs on the Discord came in empty. The log now
  begins before it and says how long it took and how it ended.

NEW IN 1.3.10
- New test cheat: Police forget you. It replaces Cancel police reports,
  which did nothing (what it called only cuts the police radio's voice). It
  takes you off the game's crime lists and clears the wanted level, so the
  police may forget your looks and your clothes. It is an experiment: no
  other trainer has it, so say on the Discord whether it worked (and send
  the log). F1 > Cheats > Player.

NEW IN 1.3.9
- No preparing the shaders again. 1.3.8 changed the shader translator's
  fingerprint by mistake, so everyone who updated started making the shaders
  from scratch (more stutter at first). In 1.3.9 the shaders made before
  1.3.8 count again.
- sixmoon stops filling up C:. When the translator changes, the old
  version's shaders are now deleted on their own, bit by bit and without
  slowing the game (17.9 GB of unused ones on a test PC). Old logs
  (logs\old) now keep the newest 10 and at most 3 GB more. Thanks,
  TheRealAce.

NEW IN 1.3.8
- Phone videos play again. The Skip startup videos setting (System tab) also
  skipped the game's own videos, like the ones on the in-game phone, which
  showed stripes. It now skips only the videos at the start of the game.
  Thanks, DedHed.
- Clearer logs. Send log now adds a summary: the card, the mode, how long
  you played, the fps, the memory at the end and the last error. When
  Windows runs out of memory before the game's own warning, the launcher now
  says so; and when the game does not open, the reason is written in the
  log.
- News on Discord. Every new version is now announced in the server's news
  channel.
- Thanks to everyone who sent a log or reported a bug: AlKlep, akhu92,
  adcraft0127, JediofWeed, leandro and DedHed.

NEW IN 1.3.7
- New mode: Max performance. Performance without the particle light indoors,
  for about a quarter more frame rate (smoke and dust indoors may come out
  too bright). In the launcher's settings and the F1 menu.
- Portwatch test with more fps. The Portwatch test mode now turns the
  particle light indoors off too; Quality, Balanced and Performance keep it
  on. Pick the mode again to get it.
- A mode puts the light back. Picking a mode in the F1 menu now puts every
  light setting back to the default, the fog and particle light too, as
  picking one in the launcher already did.

NEW IN 1.3.6
- Skip the startup videos. A new setting, Settings > System > Skip startup
  videos (also in the F1 menu, where it works live): when on, the logo and
  intro videos end right away. It may skip other videos of the game that do
  not loop too; turn it off in F1 and the next video plays again. Off by
  default. Asked for by a player on the Discord.

NEW IN 1.3.5
- No more white smoke indoors. In some rooms (a bar, the boat shed) smoke
  and dust took the sky's light and filled the place with a thick white or
  blue veil. The particle light indoors is now on by default, so they are no
  brighter than the light around them. It costs some frame rate (about a
  quarter on a fixed test); to trade it back, turn off Particle light
  indoors in the F1 menu, Light tab.
- Clearer fog cap setting. In the F1 menu, the fog cap's last choice was
  called None, which looked like "no fog" but meant no cap, the most fog. It
  is now called No cap (most fog).

NEW IN 1.3.4
- Discord status. While you play, your Discord profile shows you are playing
  sixmoon, the version and mode, how long you have played, and a button to
  the sixmoon server. It only talks to the Discord app open on your PC: no
  account, no password, nothing that slows the game. Without Discord open
  nothing happens. Turn it off in Settings > System > Discord status.
- Noclip with better keys. W and S move where the camera looks, A and D go
  to the sides, Shift goes up, Ctrl goes down and Space goes faster.

NEW IN 1.3.3
- No more stutter on big cards in long sessions. With frame generation on,
  sixmoon kept 30 % of the card's memory for it, sized for a 12 GB card: on
  a 32 GB card that was 9.4 GB held back, and in a busy place after an hour
  (a race with many cars) the textures ran out of room and were let go and
  loaded again, a slow frame about one second in six. What is kept for frame
  generation now stops at 3.5 GB; cards up to 12 GB are as before.
- Logs say whose they are. Send the log to srmoon now asks for your Discord
  name (once: the launcher remembers it), and the name shows at the top of
  the log in the staff channel, so srmoon can answer you.

NEW IN 1.3.2
- sixmoon on Discord. The launcher has a Discord button on its home and
  About pages: report bugs, ask for help, follow the news and talk to srmoon
  directly. The Send the log to srmoon button now posts the log to the staff
  channel of the new server.
- The launcher's own icon on the taskbar. The launcher's window shows
  sixmoon's moon on the taskbar and in Alt+Tab, no longer Windows
  PowerShell's icon, and no longer groups with other PowerShell windows.

NEW IN 1.3.1
- The light waits until it is ready. Right after a place loads, the light
  that stands in for ray tracing no longer grows in over the first seconds
  (it looked like ray tracing switching on): the game's own light shows
  until the estimate is ready, for the fog and the reflections too. The fps
  does not change, and the shaders are not prepared again.

NEW IN 1.3.0
- Faster shaders. Five improvements to the shader translator: fewer guards
  around multiplications, constant reads moved out of loops, thread masks
  built with fewer operations, no cross-thread read of a value every thread
  already holds, and one more clean-up pass. On the author's fixed bench: 25
  fps against 23.4 for 1.2.6 (median), the 1% low the same. The shaders are
  prepared again once (the first start, or Preload in the launcher).
- New light options (F1, Light; both off by default): Particle light indoors
  keeps dust, smoke and particles indoors no brighter than the light around
  them, but costs about 25% of the fps; Indoor fog keeps the fog near you no
  brighter than the wall you look at, so a dark room with a bright window is
  not covered by a white veil. Fog cap now changes at once, from 0.1 to 2.
  These three change in any mode (the rest of the Light tab still needs Mode
  > Custom).
- Cheats are kept: the cheats you switch on come back on at the next start.
  A new On now page (first in F4 and in the Cheats tab) lists them: Enter
  switches one off, Switch all off all of them. Infinite focus with a Focus
  bar choice (1 to 6).
- Menu: the list scrolls only with the wheel or the keys (the pointer
  resting at the bottom no longer scrolls it).
- Launcher: no more empty black window beside it where Windows opens new
  windows of commands in Windows Terminal.

NEW IN 1.2.6
- THE GAME NO LONGER CLOSES WHEN THE CARD REFUSES A LIST OF DRAWING
  COMMANDS. Twice in some 20 hours of play the card refused one, just after
  a video began, and the game closed. Now a list with no work runs in its
  place: at most a part of one frame is missing, and the game goes on.
- CHEATS BY SAVE: on a save already played with cheats (its achievements
  are gone for good), the Cheats tab opens without asking to turn cheats on
  again. On a save that still gives achievements it still asks first.

NEW IN 1.2.5
- A FULLER F3 PANEL: it shows sixmoon's version, the mode (Quality,
  Balanced, Performance...), the frame rate cap, the graphics card with its
  memory and the processor. A screenshot of F3 tells what PC and settings
  the game ran on.
- AVERAGE AND 1% LOW frame rates of the last 2 minutes, beside the frame
  rate now.
- RED WARNINGS when the card's memory is full and some went to the RAM,
  when the PC's RAM is almost full (Windows then uses the disk) and when
  other programs use much of the processor. The "In the PC's RAM" row shows
  how much the card keeps in the RAM.

NEW IN 1.2.4
- F4: THE CHEATS BESIDE THE GAME. F4 opens the cheats alone, in a panel at
  the right with the game in view. F1 over it opens the whole menu.
- A PAD WORKS THE MENU: once it is open, the d-pad or the left stick picks
  and changes, A is Enter, B goes back, LB/RB turn the tabs, Y swaps the menu
  and the cheats panel.
- SEARCH IN THE LISTS of vehicles, weapons and characters: type on the
  keyboard, or on a pad pick the letter with ◄ ► and press A (X deletes).
- THE CHEATS' DATA IN ONE CLICK: in the launcher, Cheats page, Download.
  sixmoon makes the lists and data on this PC from GHST Trainer's open source
  on GitHub (~0.5 MB, once).
- NEW CHEATS: a weapon with a silencer, and clearing the police's reports on
  you (what they know besides the wanted level). Clearing the wanted level
  clears the reports too.
- FIXED: digits missing on a door's keypad. sixmoon stopped looking at small
  textures the game paints by itself after about 20 seconds; it now looks
  while they are shown.
- FIXED: after hours of play, with Windows short of memory, a part of the
  game could stay missing until it was closed (a keypad with no digits). It
  is now made again a moment later.

NEW IN 1.2.3
- NO WHITE BAR ON THE LAUNCHER: Windows' title bar is gone. The dark
  background goes all the way up, with minimize, maximize and close buttons
  in sixmoon's style. Dragging, resizing and snapping to the screen's edges
  work as before.
- The "Update now" window has a dark title bar too.

NEW IN 1.2.2
- INSTALLER: the GitHub releases page now has sixmoon-setup.exe beside the
  zip. Open it, press Install and that is it: it downloads the newest
  version from GitHub, checks the file is the same as GitHub's and installs
  sixmoon as an app (Start menu, the desktop if you want, the list of
  installed apps). No zip to unpack. Saves and settings stay as they are.
  The first time, Windows may say "Windows protected your PC": click "More
  info" and then "Run anyway" (sixmoon has no paid signing certificate). The
  zip is still there for whoever prefers it.

NEW IN 1.2.1
- FULL CHEATS: the F1 CHEATS tab now has nearly all of a trainer, in
  pages: Player, Attributes (Lucia's and Jason's health, stamina, melee and
  focus), Money, Weapons (one by one or a kit, in your hands or on the
  ground), Character (become someone else), Vehicle (repair, NOS on Shift,
  juggernaut, doors, lights, windows, jump, speed limit), cars, boats and
  aircraft to spawn, Teleport (map marker, 3 saved places, go to the other
  protagonist or bring them), World (traffic, people, gravity, rain, wind,
  clear the area, skip mission, skip cutscene, skip checkpoint on fail,
  spawn a companion), Weather, Time and Info. Also: noclip, super jump,
  explosive bullets, one-shot kills, proofs, relationship and criminal
  profile.
- TURN CHEATS ON BUTTON: the tab starts locked. "Turn cheats on" warns
  that the save loses achievements for good and unlocks only when pressed
  again.
- NOT IN THE ZIP: the lists of cars, weapons and characters and the data
  file that spawning, weapons, money and skipping a mission use are the
  game's, so they stay out of sixmoon (like the achievement list). Without
  them those rows say what is missing; the rest works.
- F1 SAYS "AT RESTART": a changed setting that applies only when the game
  starts again stays marked, and its explanation says what the running game
  has now.
- LAUNCHER: the Cheats page groups the toggles as F1 does.

NEW IN 1.2.0
- ACHIEVEMENTS: the game's 55 achievements, with name, description, points
  and icon, in the launcher (Achievements page) and in F1 (ACHIEVEMENTS
  tab). When the game gives one, a card with its icon shows on the picture
  with a sound; a platinum sound plays when you have them all. They are kept
  on this PC and in Documents\sixmoon saves: an uninstall does not lose
  them. The list and the icons are not in the zip (sixmoon carries nothing
  of the game).
- CHEATS: a CHEATS tab in F1 and a Cheats page in the launcher, with 28
  cheats. On and off: god mode, infinite ammo, focus/stamina/health always
  full, never wanted, never fall, fast run, invisible, police ignore you,
  everyone ignores you, endless breath underwater, invincible vehicle, slow
  motion and empty streets. Once: heal, clear or raise the wanted level, the
  game's 4 weapon sets, repair, flip, vehicle boost, go 10 m ahead and the
  time of day. In the launcher you pick which start on. Written from scratch
  in sixmoon with the game's own functions, after GHST Trainer (GPL-3.0).
- HONEST ACHIEVEMENTS: using a cheat or turning a mod on turns achievements
  off until the game closes, and the save written after that never gives
  achievements again. A save not made on your PC (downloaded or copied)
  gives none either.
- SPEED ALWAYS ON: everything that gives frame rate is on in every mode. The
  Speed tab is gone and memory saving is automatic (picked from your PC's
  RAM and card). Quality, Balanced and Performance change only the picture.
- LESS STUTTER THE FIRST TIME IN A PLACE: Preload shaders now stores every
  pipeline the game knows, not only those of places you already visited.
  After updating, press PRELOAD SHADERS once more.
- PORTWATCH TEST MODE: what the site asks for its tests (Series X, 4K output
  with DLSS Quality, no frame generation).
- RAY TRACING (RTX), BEING TESTED: the game's rays on the card's RTX cores:
  far shadows through the leaves, real reflections on water and floors and
  bounced light. OFF in every mode (it weighs on the processor and can break
  up the sound). To try it: F1, LIGHT, "Ray tracing (RTX)".
- SOUND: the game's sound decoder runs at a higher priority, so it does not
  break up with many sounds at once.
- NVIDIA CARDS ONLY: sixmoon is made and tested on NVIDIA cards only. AMD and
  Intel cards are refused at the start, and FSR is gone.
- RECOMPLAUNCHER: RecompLauncher's Play now opens sixmoon's launcher, where
  every setting is.

NEW IN 1.1.7
- SEND THE LOG: when the game closes with an error, the launcher opens the
  "Send the log to srmoon" page (also in Tools and About). It says what most
  likely happened when the log makes it clear (the graphics card stopped
  responding, Windows ran out of memory, the RAM filled up, other programs
  holding the card's memory) and what to do. One click sends the log of the
  last time the game ran to the project's channel, without your Windows user
  name or the PC's name, with whatever you write. Nothing leaves the PC
  without the click on Send; with no internet the log is saved on the
  desktop.
- ALERTS IN THE GAME: when the problem is clear, a yellow card at the top of
  the picture says what it is and what to do, for 15 seconds: Windows out of
  free memory, the RAM full (Windows using the disk in its place) or other
  programs using much of the graphics card's memory (OBS, a browser, Discord
  with video). The same alert comes back at most every 10 minutes.

NEW IN 1.1.6
- PCS SHORT OF MEMORY: the memory guard no longer holds the game back for
  good. When Windows has almost no free committed memory (close heavy
  programs) it waited and the game sat on a black screen at 1 fps; now,
  after 15 seconds, the graphics go on one at a time and the log says so.
  The System tab has a "Memory guard" option to turn it off altogether (with
  a warning of what that means).
- SAVE MEMORY IN LEVELS: Off, Low (less RAM, nothing more on the graphics
  card: 8 GB cards), Medium (as before: up to 6 GB of copies on the card) and
  High (the copies and the textures take all of the card's free memory, with
  a margin for Windows and other programs: little RAM and a card of 16 GB or
  more). It needs Resizable BAR on to use the card.

NEW IN 1.1.5
- A NEW F3 PANEL: in the F1 menu's style (purple box, pink headings,
  Windows' fonts, in the menu's language): the frame rate big, the time a
  frame and the worst one, frame generation with how many are shown, the
  Picture, Graphics card and Processor and RAM numbers (red when memory runs
  short) and the last 2 minutes as coloured graphs (fps, CPU, RAM and the
  card's memory).

NEW IN 1.1.4
- BEFORE YOU PLAY: on Play, the launcher checks what makes the game run
  better on this PC (a new version, preloaded shaders, missing downloads,
  your copy of the game, memory, the mode, full ray tracing, mouse and
  keyboard, mods on) and shows a list with where to sort each one out and a
  "Go there" button. Play anyway, or cancel and sort it out.
- CONTROLS IN THE LAUNCHER ONLY: the CONTROLS tab left F1. All of it is on
  the launcher's Controls page, now with a main and a second key for each
  action, the mouse wheel as a key, a yellow warning for a key used for two
  actions, and inverting the mouse (up and down).

NEW IN 1.1.3
- YOUR KEYS IN THE GAME'S PROMPTS: with mouse and keyboard on, the game's
  prompts show your keys (the ones in bindings.ini, such as Shift, Space,
  Tab) and a mouse for the mouse buttons, in place of the pad's buttons.
  Change a key and the prompt follows. (The mouse pictures and the reading of
  bindings.ini are from AconteseNvidia, by Rafa23xz.)
- MODES: picking Quality, Balanced or Performance puts everything in
  Picture, Light and Speed back to its default before the mode applies, in
  the launcher and in F1. Nothing changed before stays stuck under the lock
  (a light filter, a slower setting).
- RESTARTING FROM F1 no longer opens a command window when "show the command
  windows" is off.
- LAUNCHER: a MODS page (turn the mods of the mods folder on and off, add and
  remove them, and the community's mods with a link to each) and a WHAT'S NEW
  page (what changed in each version).

NEW IN 1.1.2
- LESS MEMORY: sixmoon turns on a set of memory switches it already had off
  (the ones AconteseNvidia, by Rafa23xz, turns on): textures no shader read
  for a while let go, copies of the game's memory on the card's side, only
  the bytes that differ written back for textures. On the test PC (RTX 5090),
  walking in the city: RAM in use 37 GB down to 29.7 GB and the card's memory
  20.3 GB down to 15.7 GB, at the same frame rate. In a playtest trees and
  foliage did not flicker.
- The preloaded shaders stay good.

NEW IN 1.1.1
- Quality and Performance no longer depend on the PC: Quality is the most
  picture (4K with DLAA, Series X) and Performance the most frame rate
  (Series S at 540p inside, DLSS Performance, memory saving, frame
  generation). Balanced still picks for your PC.
- The modes lock Picture, Light and Speed: only Custom lets you change them.
- Turning on full ray tracing (experimental) now asks first and says the
  game's native ray tracing is already on.
- SHORTCUTS (Tools): the launcher's shortcut on the desktop or in the Start
  menu, and, once the shaders are preloaded, "sixmoon - play now" shortcuts
  that open the game without the launcher (the same as "sixmoon.exe play";
  they do not make the automatic save backup).

NEW IN 1.1.0
- MORE NATIVE FPS: sixmoon prepares each frame faster (memory guards without
  the lock every thread fought over, and Windows asked ahead). On the test PC
  (RTX 5090, Ryzen 9 9950X3D): light places 23.6 -> 27.2 fps, a crowded bar at
  night 17.9 -> 19.9, the street 24 -> 26.6.
- MODES: in the launcher (Settings) and in F1 (PICTURE > Mode):
  . Quality: the most picture, on any PC: 4K output with DLAA, Series X
    (~11-23 fps native, heavy);
  . Balanced: the settings recommended for your PC (~16-28 fps native);
  . Performance: the most frame rate, on any PC: Series S at 540p inside,
    DLSS Performance, memory saving and frame generation (~23-30 fps);
  . Custom: you change everything.
  The first three lock Picture, Light and Speed; Controls and System are
  always yours. Full ray tracing (experimental) stays out of the modes and
  asks before it turns on: the game's native ray tracing is always on.
  (fps measured on the test PC, walking in the city; with 4x frame
  generation, about 4 times that shown.)
- CRASH FIXED: the game sometimes closed with "a host command list did not
  close" (a BC3 to BC7 texture copy the PC's card refuses). It now goes
  through a buffer and the game goes on.
- The shaders preloaded with 1.0.1 stay good.

NEW IN 1.0.1
- UPDATES FROM THE LAUNCHER: when a new version is out, the launcher says so,
  and UPDATE NOW downloads it from GitHub, checks it and replaces the program
  by itself. Saves, settings and keys stay as they are. (On 1.0, download
  1.0.1 by hand once; from then on it is the button.)
- CAMERA FROM THE KEYBOARD: I, K, J and L turn the camera (as the right stick),
  together with the mouse. They can be changed in the launcher or in F1,
  CONTROLS.
- The launcher finds the game picked under "Your copy of the game" (it did not).
- The English fps box no longer comes up by itself at the start (F2 shows it).
- The shaders preloaded with 1.0 stay good.

NEW IN 1.0
- LAUNCHER: a double click on sixmoon.exe opens a window of its own, in
  Portuguese, English and Spanish, with everything before the game starts:
  . PLAY, the recommended settings for your PC, and a notice of new versions;
  . your copy of the game (it tells whether it is the build sixmoon knows);
  . PRELOAD SHADERS without starting the game;
  . every setting of the F1 menu, with what each one does;
  . CONTROLS: mouse and keyboard, sensitivity and every key (click it, press
    the new one). Keys and sensitivity are only there with "Mouse and
    keyboard" on, in the launcher and in F1;
  . SAVES: a backup now, a backup before every start (the last 10 are kept),
    and putting a backup back (the current save is backed up first);
  . REQUIREMENTS: what the PC needs, what yours has, and the downloads:
    NVIDIA DLSS and frame generation (Streamline), AMD FSR 3, Microsoft's newer
    Direct3D 12 (Windows 10) and MFG Unlocker;
  . TOOLS: clear shaders, logs, report a bug, language, install;
  . a link to the project's GitHub page.
- INSTALL: the launcher installs sixmoon as an app: a Start menu shortcut (and
  a desktop one, if you want) and sixmoon in Windows' list of apps, from where
  it can be uninstalled. Saves and settings are kept on uninstall.
- The black command windows stay hidden. To see them: TOOLS, "Show the command
  windows".
- Controls redone after the game's own controller screens, and the key screen
  back in F1, with a mouse sensitivity slider.
- NATIVE RAY TRACING: the game's own ray-tracing programs already run natively
  on the PC's card, translated from the console's, always on.
- FULL RAY TRACING (EXPERIMENTAL): an extra we are still fixing. It builds the
  scene for the rays every frame, so they light everything. It costs a lot of
  frame rate, so it is off by default (F1, LIGHT, "Full ray tracing", or the
  launcher's Settings). Without it, sixmoon's light estimate fills in the light
  for next to nothing.
- Many shader translator errors fixed (0 errors in the 32-lane tests).
- On Linux (Wine/Proton) the launcher warns that it may not work.

WHAT YOU NEED
- Windows 10 or 11, a processor with AVX2.
- 32 GB of RAM. 16 GB is at the limit: sixmoon saves memory by itself, but
  leave Windows' page file on automatic and close the rest.
- An NVIDIA GeForce RTX graphics card (AMD and Intel cards are refused).
  DLSS frame generation: RTX 40 or newer (more than 2x: RTX 50).
- Your dump of the Xbox Series build v1.0.2.1 (the folder with
  game_scarlett_master.exe).

HOW TO USE IT
1. The easy way: download sixmoon-setup.exe from GitHub, open it and press
   Install; then open sixmoon from the Start menu. Or unzip everything
   anywhere (the "pipelines" folder stays beside sixmoon.exe).
2. Double-click sixmoon.exe (or the shortcut): the launcher opens.
3. Under "Your copy of the game", PICK: your dump's game_scarlett_master.exe.
4. If you like, INSTALL (Start menu, desktop and the list of apps).
5. APPLY the recommended settings.
6. PRELOAD SHADERS (about 15 to 20 minutes, once; again after updating to
   1.2.0).
7. PLAY.

IN THE GAME
- F1 opens sixmoon's menu (mouse, keyboard or pad): PICTURE, LIGHT, SYSTEM,
  ACTIONS, ACHIEVEMENTS and CHEATS. F4: the cheats alone, in a panel at the
  right with the game in view. F3: stats panel. F8: marks a bug in the log
  with a screenshot.
- Open it with F1 or F4 on the keyboard; once open, a pad works it: the
  d-pad or the left stick picks and changes, A is Enter, B goes back, LB/RB
  turn the tabs, Y swaps the menu and the cheats panel.
- The lists of vehicles, weapons and characters have a search at the top:
  type on the keyboard, or on a pad pick the letter with ◄ ► and press A (X
  deletes).
- The cheats' lists and data are not in the zip: in the launcher, Cheats page,
  press Download. sixmoon makes both files on this PC from GHST Trainer's open
  source, on GitHub (~0.5 MB, once).
- With "Mouse and keyboard" on: WASD moves, the mouse turns the camera, left
  button fires, right aims/interacts, Shift sprints, Space jumps (car:
  handbrake), C crouches, R melee, F (or E) interacts / leaves the vehicle,
  Q cover, Tab weapons, middle button (or X) looks behind, M map, Esc pause,
  arrows: phone, objective, radio, partner. Every key can be changed in the
  launcher (Controls).

PIPELINES
pipelines\known-pipelines.bin is only a list: for each pipeline, the BLAKE3
fingerprints of the shaders it uses and its drawing state. It holds no code or
art of the game; the shaders come from your dump, at the preload. Details in
ASSETS.md.

WHERE THINGS ARE
%LOCALAPPDATA%\sixmoon  (saves in data, logs in logs, F8 screenshots in
logs\marks, settings in sixmoon-settings.txt, keys in bindings.ini, shader
cache in cache, achievements in achievements.txt)
Save and achievement backups: Documents\sixmoon saves
Installed program: %LOCALAPPDATA%\Programs\sixmoon

IN RECOMPLAUNCHER
RecompLauncher asks for your dump's folder and preloads the shaders as its
prepare step. Its Play opens sixmoon's launcher, with the settings, the
achievements and the cheats.

LICENSE
GPL-3.0-or-later (LICENSE file). Source: https://github.com/srmooon/sixmoon
Third-party files and the pipeline list are explained in ASSETS.md.
The cheats follow GHST Trainer (GPL-3.0-or-later). DLSS and frame generation
are NVIDIA's and the Agility SDK is Microsoft's, downloaded from them, under
their licenses.
