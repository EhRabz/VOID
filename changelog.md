# VOID 2.0.6 — Settings test, settings that work at once, and fixes for reflections, blood and sound (2026-12-31)

**Native engine**

- **Settings test** — F10, Performance, Settings test. Stand still and turn it on: the game freezes, and VOID tries 50 graphics settings one after the other, measures what each costs your graphics card and takes a picture of each. It takes about 30 minutes and up to about 1 GB of disk space. Stop it early from the same row and you keep what it has. Your settings come back at the end. The results are in `%LOCALAPPDATA%\VOID\native\settings-test`: open `results.html`.
- **Sound gone after a dropped audio device** — If your only sound device disconnected for a moment, a USB mixer or headset for example, the game stayed silent until you restarted it. The sound now comes back with the device.
- **Black blocks in water and other reflections** — After Global illumination quality had been on Ultra and was lowered again, reflections were missing in small squares until the next start. The settings test did this too. The squares are gone now.
- **Squares missing from blood** — Blood on bodies could be missing in small squares, with clean clothes showing through. Dirt, stains and markings could have the same holes. They are whole now.
- **F10 skipping choices** — Some settings freeze the game for a moment when you change them, and F10 took one press for a held one. Global illumination quality jumped over Low and Medium, for example. One press is one step now.
- **On or off instead of Default** — Nine options had Default, Off and On. They are plain switches now and show what the game really uses: Motion blur, Damage models, Particle shadows, Tinted see-through shadows, Volumetric full resolution, Ray-traced distant lights, Ray-traced moving shadows, Tree tessellation and Variable-rate shading.
- **Grass detail distance** — It did nothing. It now sets how far away grass is drawn, at once. Draw distance changes grass too now.
- **Variable-rate shading** — It did nothing. On now draws trees and some other surfaces less sharply to save work, at once.
- **Water quality** — It did nothing. It now sets lighting, simulation, waves and tessellation of water together, at once. Any of the four you set yourself stays.
- **Volumetrics quality** — It did nothing. It now sets the quality of fog and light shafts, at once. Ultra also draws them in full resolution.
- **Ray-traced distant lights** — It did nothing. It now does the same as Distant ray-traced shadows.
- **Ray-traced local shadows** — A change counted only after a restart. It counts at once now.
- **Ray-traced moving shadows** — The same.
- **See-through shadow quality** — The same.
- **Water wave simulation** — The same.
- **Water tessellation** — The same.
- **Time-of-day quality** — The same.
- **Water reflection width** — The same.
- **Water reflection height** — The same.
- **Hair memory budget** — The same.
- **Lens flare resolution shift** — The same.
- **High-detail vehicles** — The same.
- **People props texture limit** — The same, for what loads after the change.
- **Reflection quality** — It needed a restart, because changing it while playing was said to crash the game. It counts at once now: the game makes its reflection textures again together with the change.
- **14 options taken out** — The game never uses them, so they did nothing. They are gone from F10 and the launcher:
  - Asynchronous compute
  - Transfer queues
  - Parallax occlusion quality
  - Long shadows
  - Screen-space samples
  - Water screen-space reflection
  - Map multisampling
  - Texture quality
  - People texture limit
  - Vehicle texture limit
  - Weapon texture limit
  - Second sharpening strength
  - Graphics quality preset
  - Desired frame rate

**Launcher**

- **Skip setup** — The first-time setup has a Skip setup button, so you can look around in VOID before setting anything up or downloading the rest of its files. VOID doesn't ask again at the next start. To set it up later, use the button on the Play page or Run setup in Settings, under Launcher.

**Reports and logs**

- **Crash details in reports** — A report of a crash could leave out what caused it, because VOID writes that to a separate file. Reports, Send log and Copy log now include the crashes of that session, and a report names the first one at the top. Both engines.

# VOID 2.0.5 — Native without Resizable BAR, sharper far trees and about 50 changes (2026-12-30)

Most engine fixes come from other projects, named at the end. They are in VOID's native engine unless a line says otherwise. They were not each tested one by one in VOID.

**Crashes and starting**

- **Ray tracing off** — Starting the game with ray tracing off crashed.
- **Crash right after the start** — A part of the game could ask for memory before it was set up. It waits now. This was fixed in two places.
- **Shader warming** — On PCs that get Resizable BAR through NVIDIA's driver, warming failed and the game could not start.
- **Too many objects nearby** — The game stopped when more than 1,500 were there in full. There is room for 3,000 now.
- **Too many objects in use** — The same with a second limit, raised from 40,000 to 60,000.
- **Very long frames** — The game stopped itself when a frame took so long that the next ones found no free place. It waits now.
- **Changing graphics settings** — Changing one such as antialiasing could crash, because a shader was thrown away while a frame still used it.
- **After a teleport** — Loading very much at once could write past the end of a list and end the game.
- **Loading objects** — A request that was emptied while the game worked on it could crash.
- **Trainer teleports** — Long ones use the game's own teleport and take your vehicle along. All of them wait until the map or pause menu is closed.
- **Lost graphics card** — If the card stops responding while frame generation runs, the game now ends with a message instead of a frozen picture.
- **Windows out of memory** — VOID waits for Windows to make the page file larger, lets go of textures it only kept, and tells you once when memory is nearly gone. Before, the game ended.
- **Mods that fix the same error** — If a mod already changed one of these places, its change stays and the game still starts.

**Picture**

- **Flickering characters** — With Windows Developer Mode on, characters and hair could flicker in the light. VOID was turning off the NVIDIA driver's own shader cache there. It no longer does.
- **Blurry trees far away** — Heat haze no longer covers far trees by distance alone. Hot ground such as roads still shimmers. Classic is unchanged.
- **Sharper far trees** — Imposter quality's Default is now the same as High. In one test it cost no FPS, but about 0.5 GB of card memory. A choice you made before stays.
- **Trees that went missing** — With Tree quality on High or Ultra, a tree could disappear before its flat picture took over.
- **Things missing for a moment** — Trees and objects shown for the first time could be gone for a frame or a few, or be drawn with the wrong shader.
- **Objects missing from ray tracing for good** — Two kinds of memory address could be mixed up, and an object was never built for ray-traced light.
- **Flicker in reflections** — Objects could be missing from reflections for a frame when the game let go of them.
- **Rays that hit nothing** — An old address could belong to something else by then, and rays into it found nothing at all.
- **Daylight through windows** — With an upscaler such as DLSS, ray tracing took window glass for solid, so no light came through.
- **Lit windows far away** — At night they could stay white or flash.
- **Late textures** — With some drivers textures came many seconds late, because too many small jobs waited. They go together now.
- **Outdated textures** — A texture that changed while it was on its way to the card is sent again.
- **Sky but no world** — On some PCs memory lay in a place VOID refused, and only the sky was drawn.
- **Sun and sharpening** — The sun keeps its glare with CAS or RCAS, and CAS no longer makes single bright pixels far too bright.
- **Memory safety** — Clearing a buffer could write over the data behind it, and empty views could be of the wrong kind.

**Speed and memory**

- **Slower in long sessions** — After a long time the game ran out of short addresses, and some data was read back from the card for every draw. Room is kept for it now, and free addresses are joined again.
- **Unused textures** — At most 128 MB of textures that are not on screen are kept. Before, it could be more than 1 GB.
- **Forgotten pictures** — Pictures the game no longer uses make room first when the card's memory is full, instead of textures you can see.
- **Less waiting** — Handing work to the card no longer stands still for memory requests, and the game's work is split up less often.
- **Smooth frame pacing** — New. When the game can't reach the frame rate limit, pictures are shown in even steps. It may add a little input delay and pauses while frame generation runs. On by default, F10 → Performance turns it off. Benchmarks run without it.
- **Frame Warp** — It did nothing with DLSS frame generation, although the menu said On. Now it works, and it follows the stick more evenly.

**Resizable BAR**

- **Native without it** — Native no longer needs Resizable BAR, so it can also start on RTX 20 cards and on PCs where it is off. Data then goes to the card by copies, which was about 10% slower in one test. With it on, everything stays as it was. This is new and has not been tried yet on a PC where Resizable BAR is really off.
- **Card memory** — New in Settings → Performance. It can choose copies by hand, for PCs where Native runs at only a few FPS.
- **Set up by itself** — If Windows doesn't offer it but NVIDIA's driver does, VOID uses the driver's without a setting.
- **Checked before the start** — If it is off, the log says what to turn on in the BIOS for more speed.

**New settings**

- **Tree detail distance** — Trees can stay full trees up to 10 times farther away, up to 500 m, in steps of 0.25. Default is 1.25×, and 1× is the game's own distance. Higher costs FPS. F10 → Experimental → Objects and world, or in the launcher.
- **DLSS 5 model and style** — Neural Rendering has two models, A (full) and B (lighter), and three styles: Standard, Natural and Cinematic. Both can be changed while you play.

**Controllers**

- **Xbox controllers** — VOID only sends something when it changes, instead of 80 times a second, and not before the world is there. This is meant to help with lag and slow connecting, but is not confirmed.
- **Other devices** — VOID no longer asks every connected device for its name every two seconds.
- **Triggers** — They no longer shake from the vehicle while the map or the pause menu is open.

**Launcher**

- **Black hole on the Play page** — The background moves. Stars and gas fall into the black hole, with "Play" inside it. The word lights up under the mouse, and its light bends into the hole. It takes your theme's colour. Nothing is drawn while VOID is minimized or the game runs.
- **Icons on the Play page** — Each part of the bar at the bottom has its own small icon.
- **Finds your mods** — VOID looks through its own folders and the game folder for mods and adds them to the Mods tab, switched off until you turn them on. Later scans only open new or changed files.
- **Updates** — When GitHub is busy (error 503), VOID tries again and uses a second address if needed. If GitHub refuses because of too many requests, VOID says so. This helps with updates from 2.0.5 on.

**F9, logs and reports**

- **Compact F9 panel** — Shorter: `FPS 30(60) CPU 40%(80%)`. The brackets hold the frame rate with frame generation and the busiest processor thread. Same in both engines.
- **Large F9 panel** — Shows how evenly frames come. Near 0 is smooth. Native only.
- **More in the log** — The card's time for each part of a frame, its clock, power and temperature (NVIDIA), what else the PC did during a long frame, and the size of NVIDIA's shader cache.
- **Reports and Copy log** — They include the log of the shader warming and whether Resizable BAR is on.

**Known issue**

- Some micro stutter is possible in Native in the first minutes of a session.

**Where the fixes come from:** Darner, Vodka Continued, VODKA, Suspect, PengVIn and WingVIn, and the people named in [NOTICE](native/NOTICE.md) and in the source files.

# VOID 2.0.4 — Benchmark in Native, kept shaders, card memory and reports (2026-12-25)

- **Benchmark in Native** — The Benchmark tab now runs the engine you chose. Before, it always started Classic. Each run shows its engine, so you can put a Native and a Classic run of the same track in one picture. Native can also run at 3440 × 1440, which Classic can't. If shaders are missing, they are prepared before the first run. This is new and untested.
- **Shaders in Native** — With Windows' Developer Mode on, half of what the warm-up made was thrown away, because VOID switched off the Windows cache that keeps it. Shaders then loaded slowly and could make the game stutter, although they had been warmed. That cache now stays on. The first start checks what is missing and warms it once more. With Developer Mode off, nothing was lost.
- **First warm-up** — The graphics driver's own cache now stays on while shaders are warmed, which should shorten it. It is deleted afterwards as before. The whole warm-up still comes before play.
- **Card memory in Native** — VOID now watches the graphics card's memory while you play. When less than 512 MB is free, for example because another program takes some, the game loads less detail step by step, and more again once there is room. Before, that was decided once at the start, and the frame rate dropped when the memory ran over.
- **Large F9 panel in Native** — It could show a few lines and then smear them down the whole panel, and flash. The graphics driver drew it with the size of the small F9 panel. The size now goes to the driver in a way it can't mix up.
- **Flashing in Native** — The whole screen could flash while Jason is out of breath and in the cinematic camera. The game measures the picture's brightness, and it empties its numbers and adds up new ones without waiting in between. Native now waits there, as Classic already did.
- **CPU in F9** — Both sizes of the F9 panel now show how busy the processor is and how busy its busiest thread is, in both engines. Both are for the whole PC over the last second. Not tried in Classic yet.
- **Copy log** — A button in the Console and in Settings → Launcher copies the last session's log, ready to paste into Discord. Your Windows user name is taken out of it. The old **Copy all** is now called **Copy console**.
- **Reports** — VOID asks once whether it may send the whole log after each session, compressed to about a tenth, with a short summary: version, engine, graphics card, frame rate, stutters and how the game ended. A log that didn't get out, because VOID was closed or there was no internet, is sent the next time VOID opens. Nothing is sent unless you say yes, and you can change it in Settings → Launcher. **Send log** sends the last log by hand, whatever you chose. Your Windows user name is taken out. These parts only show in builds that have an address for reports. Sending a missed log later is new and untested.

# VOID 2.0.3 — The trainer in App Maker (2026-12-25)

- **Trainer in App Maker** — All of the native engine's trainer options are now commands for your phone apps: player, weapons, vehicle, police, world, teleport, money, character, camera and story. A switch can turn an option on, off or over, and lists such as the weather or the time of day have a pick each. They work in the native engine only; Classic says so on the phone. They are new and untested.
- **Trainer app** — **Add the Trainer app** in the Phone tab adds a finished app with all of it. Press Live Push and use it, or change it like any other app. The options that change your save ask first.
- **Vehicles and weapons by category** — Spawn vehicle, Give weapon and Give ammunition sort their lists into categories, such as Sports, Boats or Handguns, and can show one category alone. Binoculars, the camera and the fishing rod are new in Give weapon. **Give a set of weapons** gives a basic, police, SWAT or heavy set.
- **Give weapon** — A gun from the phone app now goes on the weapon wheel, in both engines. Before, VOID had the game put it away with the guns the character owns but does not carry, so it never showed on the wheel, and every further try said "Weapon transaction rejected". A gun that was put away goes on the wheel and not in the hand; one that is on the wheel already gets the ammo. This is new and untested.
- **Lists in App Maker** — The category box is one line high, and the list below it is only as long as what is in it. A long list scrolls.
- **Command search** — A command you click in the search results is now used at once. Before, while the game was running, the click was lost and you had to open the list and pick it a second time. The row also takes the command's name right away.
- **Project sideways with Jason** — Jason now has a sideways hold of his own, in both engines, so his hand sits right on the phone. His jacket's sleeve flickered over the phone, so his jacket is hidden while he holds it sideways and is back as soon as he stops. This is new and untested.
- **Villain Wear in Native** — The mod loads without VISF too. It knows the game by its size, and VOID only gave its own copy of the game the right size when certain other mods were on.

# VOID 2.0.2 — Pause menu, VISF's mouse and the shader heap (2026-12-25)

- **Mouse with VISF in Native** — Moving the camera no longer stutters while VISF is installed. VISF took the mouse from VOID for the whole session, because it did not find the place where it can share it. Now it does: VOID keeps the mouse, and VISF's scene camera and scroll wheel get it too. VOID makes its copy of the game's program again once for this.
- **Pause menu in Native** — The **VOID menu** row is in the game's pause menu and opens VOID's F10 menu. In 2.0.1 it was left out, because a check took VOID's own copy of the game for a changed one. It is also there beside VISF's own Mod Settings row.
- **Achievements page removed** — VOID no longer has an Achievements row or page. The game's own achievements still count, and VOID still shows a short message when you unlock one.
- **Shader heap** — On NVIDIA cards, the launcher checks at every start whether the driver's shader heap is set to 2048 MB for both engines. If it is not, a popup says so and sets it with one button. The first setup has a step for it too. Windows asks for permission once.
- **Stop driver recompiling** — A new switch in Experimental, for Native. It keeps the graphics driver from recompiling shaders while you play. It is off by default and untested.

# VOID 2.0.1 — Screen Effects and more settings (2026-12-25)

- **Screen Effects** — A new tab in Settings with vignette, aim and speed vignette, dark screen edges, screen overlay and their strength, lens flare, heat haze, depth of field, motion blur with its strength and limit, distant ray-traced shadows and water light.
- **Display** — Exposure, gamma, shadow lift, HDR, upscaler sharpener and sharpening, supersampling, aspect ratio and stretch to fill.
- **Upscaling & Frame Gen** — One tab in place of the two.
- **Performance** — A new tab with NVIDIA Reflex, which no longer has a tab of its own, ray tracing, Ray Reconstruction, NVIDIA Frame Warp, texture sharpness, the game's own render scale and draw distance.
- **Frame Warp reach** — Defaults to 4.0°, the furthest, so fast turns are followed further. Frame Warp itself is still off until you turn it on. Lower the reach if edges show holes or grain.
- **Neural Rendering (DLSS 5)** — In Upscaling & Frame Gen, with its resolution. It needs a card and driver that have it, and NVIDIA's own `nvngx_dlssnr.dll` in `%LOCALAPPDATA%\VOID\bin\dlss`. Frame Warp needs `nvngx_latewarp.dll` in the same folder. VOID comes with neither file.
- **Experimental** — 81 more of the game's own options for shadows, lighting, ray tracing, water, detail distance and textures. They are untested, and a few do nothing.
- **F10** — Both engines have the same new tabs and options, and changes made there show in the launcher after the game ends. Each option says whether it changes live or needs a restart.
- **Both engines** — An option both engines have is saved for both. One that only Native has is marked **Native engine** in Classic's F10 and is saved for Native.
- **Aim sensitivity** — A slider in Controls → Keyboard and mouse → On foot, and in F10's Controls, for the mouse speed while you aim a gun on foot, in both engines.
- **Game's own upscaler** — The upscaler's **Off** is now called **Game's own** and shows its real sizes, such as 1706x960 > 2560x1440. It never was off: the game draws at two thirds of the resolution and scales the picture up itself. The render scale for DLSS and FSR is hidden then, as it did nothing.
- **DLSS preset** — Only shown while DLSS is the upscaler.
- **F5 and F8** — No longer switch keyboard driving and camera recenter. Both are in Controls, in the launcher and in F10.
- **F10 in Native** — The arrows step over DittoSR, which only Classic has. They stopped there before.
- **Popups** — The native engine's shader popup and its other messages have VOID's look.
- **Reset defaults** — Also resets the new options.
- **Forge removed** — Its tab, its AFK queue, and its scripts and tests are gone. The Benchmark tab stays, and its earlier runs move to `%LOCALAPPDATA%\VOID\benchmark`. The shader caches of Forge's tests are deleted at the next start; its old logs are left alone.

# VOID 2.0.0 — The native engine (2026-12-24)

- **Native engine** — VOID can now run the game as a Windows program of its own instead of translating the console program while you play. It is made on your PC from your own game files. The engine is [Darner](https://git.gtahub.st/TrustNo1/Darner/) by TrustNo1, which is built on Hustler by CoinTosser.
- **Engine choice** — Pick **Native** (the default) or **Classic**, the translation layer of 1.x, on the Play screen or in Settings. If your PC can't run Native, VOID says why and offers Classic.
- **What Native needs** — Resizable BAR turned on, a graphics card with mesh shaders and ray tracing (RTX 20, RX 6000 or newer), a current driver, and the same game version as before. The first start makes a file of about 1 GB from your game and warms the shaders, which needs about 7 GB more free space and takes a while.
- **Frame generation in Native** — MVFG makes 2x to 6x on any card, FSR 2x on any card, and DLSS up to 4x on RTX 40 and newer, or up to 6x on RTX 20 and newer with the MFG Unlocker from Settings. The launcher's settings apply to both engines, and F10 changes them while you play.
- **Mods in Native** — DLL, ASI, VISE and title script mods from the Mods tab.
- **Phone apps in Native** — App Maker's apps and PC programs are drawn on the in-game phone's own screen, with live push.
- **Project sideways** — A new option for PC programs in App Maker, for both engines. Your character turns the phone sideways and holds it that way while the program fills its screen in widescreen. Leaving the app brings the normal hold back. Where the phone can't be held sideways, the program shows in a window over the game.
- **Only in Classic** — DittoSR, Forge and the Benchmark tab.
- **Warming shaders** — One loading bar with the estimated time left, for both engines, in place of the line of numbers. Stop keeps what is ready.
- **F10 and F9** — Both engines have VOID's own F10 menu, with its quick and fullscreen layouts and control rebinding, and its F9 performance panel in small and medium. An option only Classic has stays in Native's menu, is marked **Classic engine** and is saved for Classic.
- **One set of settings and keys** — The launcher's Settings and Controls and the F10 menu change the same settings, keys and controller buttons for both engines.
- **Performance panel at start** — Choose in Settings → Display whether the F9 panel shows from the start, and its size.
- **Saves** — Both engines use the same saves. Before the native engine starts for the first time, VOID copies them to `Documents\VOID\backup-before-2.0`.
- **NVIDIA driver 635.05** — This developer driver refuses some of the native engine's shaders, which breaks its picture. Use a regular driver for Native; only shader model 6.10 in Classic needs 635.05.
- **Building from source** — `Build VOID.cmd` also builds the native engine, so the first build takes longer. Extract the source to a short path such as `C:\VOID`.

# VOID 1.0.5 — VIrage benchmark, faster first install and version switching (2026-12-23)

- **Benchmark tab** — Runs [VIrage](https://github.com/VIrage-bench/VIrage) by The VIrage Team: the game starts by itself and the camera flies the same route every time, so results can be compared between settings, PCs and launchers. Choose a track and repeats, compare up to 3 variants with your own settings, and save or copy a picture of up to 3 runs. Runs use your Play settings without frame generation, mods or phone apps, and never touch your saves. The first run downloads VIrage 0.7.3 from its GitHub release (about 6.4 MB) and checks it. It can't run at 3440 × 1440 or 5120 × 1440 yet.
- **First install** — Each file is downloaded once, several at a time, with one progress bar instead of a list of every file. Failed downloads are tried again, and a stopped install continues where it was. The setup box has one Install button and says what is downloaded.
- **Switching versions** — Going back to 1.0.3 no longer ends in "Invalid shader model", and the shader model you chose is kept when you return. A `VOID.exe` in a build folder now says when it can't switch to a version from there.
- **Smaller install** — Removed every numbered `void` folder in `bin`. They held copies of VOID's shaders that only old tests used. An existing install deletes them the next time VOID starts, together with their leftover shader cache. Normal Play uses the same shaders as before.
- **VOID 7.1 renderer** — The experimental switch in Settings is gone. It made no measurable difference to the frame rate.
- **First start after updating** — VOID prepares its shaders again once, so the first start takes longer than usual.
- **Forge** — Removed the paired tests I to N and S to Z, which needed the removed folders.
- **Building from source** — Fixed the build stopping with "missing or invalid `CACHEDIR.TAG`" after the build cache was deleted.

# VOID 1.0.4 — New launcher and shader models (2026-12-23)

- **New launcher** — A new design on every screen, with a large Play button that turns into Stop while the game runs. The six most used settings can be changed on the Play screen, and all six themes recolor the whole launcher.
- **Version menu** — The version number is always in the top bar. Click it to check for updates or install a different release.
- **Settings and controls** — Settings are grouped by what they change, with a search box. On the controller picture, click the action beside a button to change it.
- **Phone and Files** — App Maker has its own Phone tab. Game folder, saves, shader cache and shader heap are together in Files.
- **Shader models** — Choose Automatic or 6.6 to 6.10. Automatic is the new default and uses the highest model the card and driver run. A saved choice is set to Automatic once after updating. On NVIDIA, 6.10 needs developer driver 635.05; without it, Automatic uses the next model down. 6.7 to 6.9 run the same shader code as 6.6.
- **Forge** — The new Play settings test runs with the same settings, mods and shader model as Play. It is not ranked against the other tests.
- **NVIDIA shader heap** — A check mark and the size show when it is set to 2048 MB or more.

# VOID 1.0.3 — PC programs on the phone (2026-12-23)

- **PC programs in App Maker** — Add an `.exe` from your PC as a phone app. Its name and icon are filled in from the program. Opening the app runs the program and draws its window on the in-game phone.
- **Input** — Mouse, keyboard and controller go to the open program. Esc, F12 or B goes back to the phone. Works with classic Windows programs, WPF, Store apps and Chromium or Electron programs. Most PC games and programs that run as administrator can't be used this way.
- **Hidden windows** — A program opened on the phone is hidden on your monitors, in the taskbar and in Alt+Tab. Its window can flash briefly as it opens. When the game ends, windows opened for the phone are closed, and windows you already had open go back to where they were.
- **NVIDIA Reflex** — Choose Off, Low Latency or Low Latency + Boost in Settings → Performance, or live in F10 → Performance. Low Latency stays the default.
- **Separate tile mapping queue** — An experimental option for NVIDIA cards, off by default. It maps ray tracing and geometry memory beside rendering. The in-game gain has not been measured.
- **Forge** — New AFK tests for upload fences (V78), NVIDIA shader scheduling (V79) and tile mappings (V80), plus a one-run log of every GPU pass and of which shader constants hold still. These are measurements and experiments. Normal Play keeps its shaders.

# VOID 1.0.2 — App Maker, controls and AFK benchmarks (2026-12-21)

- **App Maker and VISF** — VOID now waits for managed title plugins to initialize before installing its phone text hook. This addresses a conflict that could prevent VISF from adding pause-menu entries. If VOID encounters an unfamiliar hook, it leaves it in place and skips custom banner names for that session. In-game verification is pending.
- **Mouse sensitivity** — Set separate values for on-foot movement, driving, aircraft and puzzles in F10 → Controls. VOID switches settings with the active context. Driving camera recentering defaults to on, and the bracket keys no longer change sensitivity.
- **AFK queue** — Add the same test more than once, append runs with the plus button and drag them into order. Follow the current test and phase in the launcher, then choose **Open Benchmarks** to view the results. Runs request noon and clear weather for consistent comparisons.
- **Forge comparisons** — The 13 experimental profiles each have an async-on and async-off option. The default queue runs A, B, B, A. When both sides have results, the report compares their median FPS under `async_pairs`. Results depend on hardware and workload.

# VOID 1.0.1 — Standalone App Maker trainer, spawning and inventory (2026-12-20)
 
- Expands the App Maker wardrobe actions to support nearby NPC clothing removal, using the native update queue, configurable radius and player exclusion.
- Reworks waypoint teleportation to resolve primary map waypoints, pause-map markers, GPS route slots, active routed blips and alternate map pins. Rechecks landing elevation while the destination streams in, with bounded recovery and result reporting.
- Keeps the standard build and native command dispatch; no bundled external trainer or VISE runtime.


- Fixes native phone menu surface lifetime across home refresh and command-list close, with a no-copy watchdog and temporary fallback panel; preserves all command catalogs and prior wardrobe actions. Noclip suspends entity physics and maintains a position anchor for hover/flight, restoring physics on exit. Runtime validation pending.

- Adds vehicle spawn (327 named catalog entries), NPC spawn (2,714), prop spawn by model hash, give inventory item (241), give weapon and ammunition (142 named weapons), and give ammo.
- Adds a dedicated Spawning & inventory command category and name-first searchable selection lists for vehicles, characters, weapons and inventory items. New actions require an explicit selection; the phone row label is generated from the selected name and can be customized. Existing marker hashes remain compatible. Props have no supplied named catalog and retain advanced hash entry. Catalog data and ABI information are from the supplied Menyuke 3.1.0 GPL-3.0-or-later source; title model metadata is checked at runtime.
- Dedicated streaming state machine: one pending vehicle/NPC request, retained request token, per-tick residency polling, bounded timeout, model-type verification, vehicle completion polling by handle/model; rejects additional asynchronous requests during pending spawn. Vehicle spawning uses the title cheat vehicle factory; exit the current vehicle first. NPC creation includes randomized MetaPed outfit request where supported; props are asynchronous creation requests, not confirmed entity handles.
- Inventory calls use Story Mode transaction functions, validate quantity and transaction IDs, and conditionally equip only when ownership is visible. No arbitrary user-provided addresses or external mod runtime.
- This is an experimental source build. Native offsets and ABI were reviewed against Menyuke source, not verified in a running title; compile/gameplay validation pending. No ports yet for bodyguards, mission controls, character replacement, full object management, or all remaining trainer actions. The supplied original engine executable must be rebuilt.


- Adds world gravity, player/vehicle opacity, instant vehicle stop, vehicle gravity strength, fuel refill, coordinate waypoint set/clear, and clock rate to the App Maker command picker.
- Adds ten convenience presets for existing native actions (freeze/unfreeze vehicle, hide/show vehicle, lock/unlock doors, player/vehicle gravity toggles).
- Direct actions are typed, range checked, bounded, and drained only by VOID's existing in-game update hook; the separate script interpreter cannot consume them. Exact title hash and original main-tick call target are checked. Guarded calls fail closed on unsupported builds or a caught fault.
- Native actions still use the existing verified native bridge. No Menyuke, VISE, or VISF runtime files added. Menyuke 3.1.0 GPL-3.0-or-later supplied source was consulted for title ABI/RVA evidence; no Menyuke menu or hook bundled.
- Adds toggle/disable noclip with keyboard flight and adjustable speed, native waypoint teleport with height-map validation and short settlement correction, and bounded player/nearby NPC outerwear removal preserving base clothing (20 ft default radius), plus a separate all-clothing action restricted to the original local adult story protagonist. Existing body masking may require a wardrobe refresh. Motion calls are update-thread guarded and disabled after an access violation. Build VOID.cmd must rebuild the modified engine and launcher before gameplay validation.

---

# VOID changelog

## [1.0.0] — First public release

- VOID transitions from private/internal development numbering (ending at 8.5.9) to the public 1.0.0 release series. This is a numbering reset, not a rollback of features.
- Includes the unified App Maker: native phone icons and display, supported command execution, live app updates, and automatic draft parameter changes.
- Supported commands appear directly in their categories; unavailable commands are grouped at the bottom.
- Standard build and launch handle App Maker without separate test scripts. Source relocation and bundled libdeflate resolution are covered by build-cache regression checks.
- The public updater recognizes 1.0.0 and subsequent public releases, excluding the earlier private numbering.
- Existing private builds should be replaced manually for this one-time transition. The source package requires a Windows compilation and final gameplay regression check before distributing the compiled executable.

## Private development history

Versions below are historical internal build numbers, not public release tags.

### [8.5.9] — Unified App Maker and build cleanup

- Standard VOID Play enables the tested native icons, phone surface and command bridge. Diagnostic probes are opt-in; no separate test launcher.
- Supported commands are shown directly in their categories; unavailable commands remain in one collapsed bottom category.
- Shared Cargo cache refreshes local workspace packages on source relocation or source revision changes; bundled libdeflate is resolved from the current source tree.
- Removed redundant launcher scripts, old setup notes, duplicate logo/icon assets and generated build files from source distribution. Consolidated third-party notices into LICENSE.
- Windows compilation and unified launch regression testing remain pending.

---

### [8.5.8] — Native picture bridge test

- Experimental native home-screen icon registration uses the game's picture dictionary and image lookup hooks, on a verified title build. No game asset files are changed and no VISE runtime is bundled.
- The test launcher enables the picture bridge. The normal launcher leaves it disabled until tested.
- All unavailable named commands are grouped in one collapsed Not implemented yet category. Existing supported commands remain in their own groups.
- Parameter changes update the saved draft command immediately; generated Luau is hidden and invalid input blocks Save / Live Push. Use Save or Live Push to publish the draft.
- Retains the 8.5.7 input handoff fix.
- Registered icon generations stay alive until title exit (64 unique textures per session). Reopen the phone to refresh the tile. If registration or ABI validation fails, the stock tile fallback remains.
- Source build; Windows compilation and live gameplay have not been verified.

---

### [8.5.7] — App Maker input handoff test

- Phone menu reads configured keyboard and mouse buttons and remapped controllers.
- Backspace, Escape and native Cancel return from folders or close the root menu.
- F12 closes the custom menu from any depth. Release the key, then press the normal phone-close control.
- Native phone lifecycle events are no longer blanket-suppressed.
- New home tile texture binding diagnostic. Uploaded home tile artwork still requires a native atlas binding; the opened menu continues to use the cached custom icon.
- No VISE runtime is bundled. No game files are modified. This is source; Windows compilation and gameplay are not verified.

### [8.5.6] — Standalone native command bridge (experimental)
- 66 public native operations plus four target and health helper handlers.
- Current player and vehicle handle resolution, typed argument validation, native result reporting.
- ABI and embedded hash verification, script TLS/context gating, SEH guard.
- Test App Maker enables native command bridge. No bundled VISE.
- Correct normalized vehicle health presets; retain the previous portrait surface experiment.

### [8.5.5] — Native phone surface experiment
- ABI-checked native focused-app label and visibility binding.
- Opt-in portrait render target copy using the 512x1024 sRGB candidate.
- Exit-event classification and phase-aware target diagnostics.
- Native home tile icon binding remains pending.

### [8.5.4] — Consolidated App Maker integration

- Full source distribution; original patch already applied.
- Correct App Maker image content policy and asynchronous icon assignment.
- Render cached app icon in the open menu overlay.
- Drain standalone commands on the title update hook; guard opening confirm.
- Preserve native tile registration across remove/re-add.
- Mark missing standalone command ABIs unavailable rather than promising execution.
- Validate core module exports and refresh only the affected release cache.
- Native stock home-screen text and texture binding remain pending; Windows build and gameplay require testing.

### [8.5.0] — Native App Maker runtime

- One native phone tile per custom app with persistent app/native ids;
  selecting a tile opens VOID's menu, never a stock app.
- Menu navigation: nested folders, back, toggles, numeric rows,
  confirmation dialogs, status/error messages; GameInput owns input
  while an app is open.
- Validated command dispatcher (no arbitrary Luau, no VISF/VISE):
  notify, set/freeze time and clear weather execute; commands without a
  verified VOID ABI report in-phone instead of faking success.
- Live Push Apps: atomic registry write, engine poll + ack file, honest
  live/saved status in the launcher. Add/remove/rename/re-icon without
  restarting the game.
- Icons: PNG/JPEG/WebP normalized to 128x128, cached as PNG + RGBA.
  Tile texture is still a stock placeholder pending the phone render
  target probe (`VOID_PHONE_RT_PROBE=1`).

### [8.4.0] — Native tile registration probe (experimental, uncompiled)
- Opt-in native tile registration and selection probe.
- Exact game hash and function entry validation.

### [8.3.0] — App Maker editor and command catalog
- Port Whisky App Maker editor and command catalog; save nested menus locally.
- Fix legacy engine marker selection after version reset.
- Native phone runtime remains pending.

### [8.2.0] — App Maker icon-cache preview

Browse-selected PNGs are validated and cached by SHA-256 under `%LOCALAPPDATA%/VOID/apps/icons`. Native phone registration, texture binding and action execution remain unimplemented. No game files are modified. Windows build and gameplay unverified.

### [8.1.0] — Development preview
- Forge App Maker draft registry and PNG icon storage. No native phone registration or game file modifications.

## 8.0.3
- Embed supplied controller artwork in launcher and F10, with live action labels.
- Anchor input device tabs and prevent flex collapse.

### [8.0.2] — Controller action maps and launcher spacing

- Matching controller callout layouts in launcher and F10, with action names and editable mappings.
- Explicit keyboard/controller tabs in F10.
- Reserve 76px titlebar and add 16px non-Play panel padding.

### [8.0.1] — HUD build identity and layout correction

- Visible new engine and launcher version; explicit frontend asset tracking.
- Fixed grid-based launcher footer; strengthened cosmic HUD and controller outlines.
- Launcher shortcut uses compatibility-aware build.

## 8.0.0 — Cosmic HUD and trigger bindings

- Compact HUD hides upscaling and inactive FG; active FG shows multiplier and output rate (estimated on Streamline).
- Detailed HUD uses a connected frame-time trace. Full F10 and detailed HUD have procedural black-hole backgrounds.
- Controller mapping supports LT/RT and migrates 14-button mappings.
- Launcher utility buttons remain anchored below scrollable navigation; added GitHub link.

## 8.0.0 — Controller and save-folder revision

- Literal save-directory opening with explicit errors.
- F10 digital controller capture, live remapping and persisted mapping; physical menu navigation unchanged.
- Compact HUD border and reduced detailed memory rows.
- Windows build and visual verification pending.

## 8.0.0 — Dashboard layout revision

- Replaced the Play page with a compact two-column dashboard and panel-contained artwork.
- Existing runtime actions retained; no renderer changes.

## 8.0.0 — UI development preview

Cosmic launcher styling, setup cache selection, resolution and scale options, heap action, save import shortcut, benchmark duration controls, F9/F10 palette updates. Existing renderer retained. App Maker removed. Added persistent Quick F10, launcher digital button remapping, save-set backup/export/restore, and native webview mod drop import. SM 6.9 and native ASI loading remain pending. Windows build not verified.

# 7.1.1 — native pipeline recovery

Exclude two observed native PSO failures and retry rejected native compute pipelines with replacement shaders. Separate pipeline cache; preserve 7.0 crash guard. Windows gameplay unverified.

# 7.1.0 — experimental native RT routing

Prefer native compute RT translation only when all replacement RT views already match the translated interface; retain replacement paths for other programs. Preserve 6.9.2 queue guard and 7.0 mesh/RT cache. T remains the default Play path; AutoBench T,V71,T requires native selection evidence. Windows build and performance unverified.

### [7.0.0] — Private renderer candidate

- Added a separate VOID 7 Play path using configured workers and standard queue scheduling.
- Combined shared integer shader expressions and eliminated duplicate descriptor reads in two packed foliage shaders.
- Added a bounded, sharded RT size cache and improved the choice of free ranges within structure buffers.
- Added a shared per-frame wait budget for pending mesh pipelines and per-shader failure evidence.
- Added V70 AutoBench, cache separation, matching warmup and full link-time optimization by default.
- Retained standard Play, existing quality settings, private updates, controls and mod management.
- Windows and in-game verification pending.

### [6.9.2] — Private renderer stability candidate

- Preserve original queue placement and host waits while measuring resource dependencies.
- Disable experimental texture barrier fusion, global barrier compaction and readback prefix batching in the integrated profile.
- Identify indirect mesh failures and record routing counters on stalls. Keep the watchdog enabled.
- Isolate the pipeline cache, verify the engine marker and validate V69/V69P against the new queue policy.
- Retain the 6.9.1 mod repair. No graphics quality settings changed.

### [6.9.1] — Private mod startup update

- Start VISE before VISF and defer Villain Wear in mixed profiles.
- Check active image identity, bound the wait, and show startup feedback in Mods.
- Preserve matching 6.9.0 profiles, standalone mod behavior and renderer settings.

### [6.9.0] — Private adaptive renderer

- Added optional 6.9 Play mode and isolated V69/V69P profiles.
- Enabled native async compute and dependency-aware partial overlap routing with rotating calibration.
- Added integer compiler rewrites, exact readback range merging and compatible barrier fusion.
- Restored stock shadow path, retained 6.7.3 mod staging fixes, excluded bundled mod runtime.
- No graphics setting reductions or verified performance claims.

### [6.8.0] — Private, 2026-12-17

- Added V68 and V68P with single-entry shadow branch guards on the V65L baseline.
- Added shader-tree validation, isolated cache, DLSS settings checks and grouped last-stage GPU costs.
- Kept Play, update behavior and 6.7.1 mod handling unchanged.

### [6.6.0] - 2026-12-17 (private)

### [6.7.1] — Private title-aware mod loader

- Detect the BBC initialization ABI from the PE's named export table. Skip its recognized XInput proxy and invoke the payload at the engine's title main-thread startup boundary after built-in hooks and TLS attachment.
- Manage package data under runner mods subdirectories with content-checked ownership, preserving pre-existing user files. Refuse an existing unmanaged XInput proxy instead of overwriting it.
- Retain V67/V67P performance candidates, private update behavior, and optional VISE bootstrap. Windows compilation and actual co-loading remain unverified.

### [6.7.0] — Private hot shader and mod manager

- V67/V67P: V65L-based tiled-cascade shadow experiment, fixed 32-lane exchange slots and one fewer group barrier; foliage pixel shader whole-quad early rejection before normal/texture work, isolated pipeline caches and shader selection/bind evidence.
- Mods tab: DLL, ASI, Luau and ZIP import, archive-safe staging, enable/disable/remove, duplicate library resolution, explicit conflict reporting, optional VISE/Luau runtime without proxy overwrite.
- Existing private version/update behavior retained. Normal Play remains stock; mod profiles excluded from Forge. No Windows performance or compatibility claims before testing.


- V66 combines the 6.5 lighting candidate with shared material/owner gating for five native ray-query shadow shaders; defer candidate triangle data to the alpha-test path and retain exact ray tracing and alpha evaluation semantics.
- Explicitly reuse the pair of sheen/specular IBL samples; retain per-pixel light traversal.
- Isolated two-heap shader builds, generated-header cache identity and transactional installation. Record ray and lighting bind/fallback evidence; V66P diagnostic timing. Old profiles and private update behavior unchanged.
- No measured 6.6 performance or visual equivalence claim before target-PC tests.

### [6.5.0] - 2026-12-17 (private)

- Experimental V65L: native per-pixel clustered deferred lighting list traversal, explicit divergent bindless descriptor indexing, and conditional shadow fetch for accepted bilateral filter taps.
- Isolated shader tree with two heap sizes for both lighting shader variants, pinned sources, transactional build, digest-keyed pipeline caches and gameplay bind/fallback telemetry.
- AutoBench T,V65L,T; TP,V65LP diagnostic-only. Preserve stock and all 6.4 profiles. No GitHub release required for private builds. No FPS or visual equivalence claim without target GPU measurements.

### [6.4.0] — Native compute experiment (private)

- V64N executes isolated detile work on an actual D3D12 COMPUTE queue and hands off through a native fence to graphics; preserve DIRECT lists and COPY queue.
- V64S implements exact same-direction scalar shift chain folding and an isolated shader cache fingerprint.
- Reduce graph hash and tape overhead; log adaptive rejection reasons.
- Atomic compact AutoBench reports, disk-space checks, stop on disk exhaustion, completed-leg cleanup and copy/paste input handling.
- Default matched test T,V64N,V64S,T. No public version matching or publishing. Normal Play unchanged.

### [6.3.0] — Private renderer experiment

- Isolate batching, direct presentation and bounded private readback coalescing as V63B, V63P and V63C; V63 combines them on V6S.
- Add V63A adaptive placement using sparsely sampled GPU durations and conservative measured-cost windows, retaining committed-fence synchronization.
- Report actual swap-chain buffer count, batching and copy activity, measured costs and queue placement. Exclude inactive candidates from rankings.
- Add V63D and V63AD timing profiles; keep prior profiles, normal Play and isolated caches.
- Preserve local-only launch and optional public update checks; no public version match or publication.
- No new shader rewrite or claimed FPS gain; Windows linking and gameplay verification pending.

### [6.2.0] — Private renderer experiment

- Keep V6S as the comparison profile and normal Play on the stock renderer.
- Reuse matching target bindings across compatible draws and eliminate identical consecutive full clears.
- Segment selected compute command sequences, carry signalled completion writes and preserve cross-queue handoffs.
- Track reasons for pinned work, actual moves during gameplay and completed fence checks. Exclude inactive adaptive runs from rankings.
- Add per-phase GPU work rankings and a separate tiled shadow shader experiment for both heap sizes.
- Preserve optional public update checks without requiring a matching public version.

### [6.1.0] — Private renderer experiment

- Record translated command categories and build a streaming dependency graph for host submissions.
- Add V61 serial and V61A adaptive scheduling with hazard tracking, queue handoff fences and conservative native fallback.
- Merge eligible adjacent texture transitions and reduce redundant immutable uploads.
- Add TP, V6SP, V61P and V61AP diagnostics with per-phase GPU queue averages. Keep diagnostics out of FPS rankings.
- Compare V6S, V61 and V61A between two T controls and report graph evidence, queue routes, waits and planning costs.
- Keep normal Play, private startup and optional public update checks independent of local experimental profiles.

### [6.0.0] — Private development build

- Local builds and startup work without a public tag or update manifest. The launcher checks the latest GitHub release after the window opens. Installing any public version requires confirmation.
- Verify the local engine payload and build metadata independently of GitHub. Keep digest and manifest verification for public downloads.
- Make the Windows workflow manual and remove automatic publication.
- Added V6, V6S and V6P profiles with isolated pipeline caches. Normal Play and T remain available.
- Added scalar integer chain folding, texture dependency scheduling, redundant mip operation removal, variable-size scratch arenas and paired NVIDIA detiling.
- Enabled existing native async compute in V6 and V6P. Added graph and compute evidence to AutoBench and a T,V6,T performance screen.
- Updated two test imports to use the current engine setup module.
- Windows build, performance and visual validation pending.

### [5.1.0] — Development candidate

- Added AY upload planning, subresource barriers, cascade control flow, shared mesh descriptors and foliage material changes.
- Isolated and verified AY shader and pipeline files. Retained T and AX.
- Updated AutoBench to T,AY,T with pipeline progress monitoring and an advisory performance screen.
- Windows gameplay and visual qualification remain open.

# 5.0.0 development candidate (unqualified)

- Materialized full editable engine source tree and direct build.
- Added experimental region-DAG/known-bit shader backend AX; T retained.
- External AutoBench profile registry with validated aliases; 20% screening gate.
- No performance or visual equivalence claim; Windows build and validation pending.

### [4.0.0] — Async compute lab (experimental branch)

- Forge modes A/B/C isolate stock five-worker async-on/off and eight-worker async-off baselines, with LPT off and matched native rendering settings.
- Byte-check the known title startup worker-count and async-switch instructions; refuse unsupported builds or silent patch fallback.
- Record experimental mode and effective worker count in capture logs.
- No eight-worker async activation: 17 context slots exceed the known 12, and texture tracking also uses an eight-bit mask and bounded sidecar cells. No unverified memory expansion.
- Install the current executable's verified embedded engine and matching checkout dependencies into the normal runtime on startup, without consulting GitHub. Keep updates optional and never force replacement by a same-version published executable. No separate developer mode.
- No stable release or automatic build. Manual Windows compilation and gameplay tests pending; no FPS improvement claimed.

### [3.5.9] — Automated Windows builds

- Compile the pinned engine and native launcher on a GitHub-hosted Windows x64 runner.
- Validate version consistency, run packaging and Discord IPC unit tests, and package the verified engine and original backup inside VOID.exe.
- Automatically publish successful new versions with matching numeric title and tag, changelog, and packed VOID.exe asset.
- Retain build artifacts and logs, never replace existing releases, and prevent stale builds from publishing.
- Fixed the CI preflight invocation so a successful PowerShell script cannot skip engine compilation; validate engine outputs before the launcher build.
- Cache Rust dependencies, compiled engine and launcher outputs, pinned upstream source, replacement shaders and pnpm packages for subsequent builds. Cargo and the existing shader cache still validate inputs; cached final executables are never published directly.
- Local Build VOID.cmd remains supported. Gameplay and GPU validation still require a real gaming PC.

### [3.5.8] — Accurate F9 GPU identity

- Snapshot physical DXGI adapter names and LUIDs before NVAPI, MFG Unlocker and other optional mod hooks load.
- Match the active D3D12 device's LUID against the snapshot so F9 shows the real rendering GPU, including multi-GPU systems.
- Report an unknown GPU rather than a potentially spoofed name when no match exists.
- Record pre-mod GPU names and LUIDs in the session log. No changes to adapter selection or frame generation.
- Windows build and MFG-enabled gameplay validation pending.

### [3.5.7] — Discord Rich Presence

- Native local Discord IPC integration using the VOID application ID.
- Show Grand Theft Auto VI, VOID version and elapsed session time while the game runs; use the application's name and icon from Discord.
- Clear activity on game exit and reconnect automatically when Discord becomes available.
- Add a persistent opt-out toggle in launcher Settings → Game. Skip headless cache warming and Forge captures.
- No bot token, account login, additional SDK or background executable. This does not change game capture.
- Windows build and Discord desktop testing pending.

### [3.5.6] — Driving camera recenter

- Add Camera Auto-Recenter toggle and 0–10 second delay slider (0.5-second increments) in launcher and F10 Controls → Driving.
- Default delay 1.5 seconds after last mouse motion; zero allows native recenter immediately. Off keeps the free camera.
- Save both settings to controls.ini; use the existing verified vehicle-camera hook for live F10 changes on the supported game build.
- Synchronize release metadata. Windows build and gameplay validation pending.

### [3.5.5] — Keyboard Driving

- Add Keyboard Driving toggle to launcher Controls → Driving and F10 Controls → Driving.
- Save the option to controls.ini; use movement keys for gas and brake/reverse when enabled. Restart the game to apply the setting.
- Enable keyboard driving when selecting Classic PC; preserve explicit settings when loading existing profiles.
- Correct driving mouse reference while keyboard driving is enabled.
- Synchronize release metadata. Windows build and gameplay validation pending.

### [3.5.4] — Cleaner controls reference

- Replace overlapping connector lines with adjacent key badges in the launcher and F10.
- Apply the same layout to Classic PC, Standard and Custom across On foot, Driving, Aircraft and Puzzles.
- Keep the keyboard and mouse visual, with active keys highlighted. Display multiple assigned keys, unbound controls and numpad bindings in the reference.
- Synchronize all version metadata for the native updater. Windows build and runtime validation pending.

### [3.5.3] — Control profiles and keyboard layout

- Classic PC, Standard and persistent Custom control profiles in launcher and F10.
- Contextual keyboard and mouse callout diagrams; numpad bindings remain editable without drawing the numpad.
- Expose Pause, Map, Confirm and Cancel in both binding editors.
- Reset Custom to Classic PC; share controls.ini with the live F10 editor.
- Synchronize release manifest, launcher package and engine build version for native updating. Windows compilation and runtime validation pending.

### [3.5.2] — Release selection and live controls

- Click the bottom-left launcher version beside Check Updates to retrieve published stable releases from GitHub and choose an installation target, including supported downgrades. Only packed native-updater releases (3.3.5+) with a verified executable are installable; older releases or missing assets are listed but disabled.
- Selected releases resolve their own tag and matching runtime manifest, retain digest checks and transactional rollback, and use the legacy engine marker for 3.3.5–3.3.7. Older launcher builds will not contain the new selector; use their normal Update action to return to the latest release.
- F10 now includes a Controls tab with 40 existing keyboard and mouse gameplay bindings, live capture, clear, individual reset and tab reset. Esc cancels and Delete clears. Context-specific shared keys are permitted. F9/F10 themselves remain fixed menu shortcuts.
- Added a launcher Controls tab with the same 40 keyboard/mouse bindings, capture, clear, individual reset and reset-all. Edits are saved to the same controls.ini used by F10 and apply on next launch.
- Launcher Settings → Game → Reset controls backs up the existing controls.ini and restores defaults on next launch.
- F9 remains diagnostics only. Windows build and runtime validation pending.

### [3.5.1] — In-game settings and diagnostics

- F9 hardware names now use separate rows from CPU/GPU labels to avoid overlap.
- F10 exposes DittoSR and uses the existing live upscaling API when supported. DittoSR runtime is prepared before normal gameplay regardless of selected upscaler.
- F10 reads the actual launcher settings path instead of deriving it from the relocated save directory; preserves settings outside the in-game menu.
- Forge Native no longer locks F10 or forces its displayed frame generation/MFG settings off. Controlled experiments retain their locks.
- MFG Unlocker uses launcher installation status; changes are persisted for next launch, not hot-loaded. Actual FG support remains hardware/runtime dependent.
- Windows runtime validation pending.

### [3.5.0] — DittoSR integration

- Adds DittoSR as a built-in selectable upscaler. Automatically downloads the pinned official 0.7.1 package when selected at launch, verifies SHA-256 and installs an isolated x64 runtime. No game files modified.
- Retains Forge Native settings fixes and Full precompile default.

### [3.4.0] — Experimental SM 6.10

- Forge Native now preserves Play graphics/performance settings, including subrender workers and frame generation; external mods remain excluded. Controlled captures disclose and confirm their overrides. Default Forge capture mode is Native. Session logs include requested settings and explicit effective engine environment changes.

- Fix Forge Native and non-scheduling captures overriding Reflex pre-tick sleep. Honor the launcher toggle and report the effective value in capture metadata; explicit Scheduling experiments retain their controlled overrides.

- Default new or unset shader startup settings to Full precompile to move known pipeline compilation ahead of gameplay; preserve explicit existing selections.

- Add NVIDIA developer-account and driver-install confirmation before selecting SM 6.10. Link official 635.05 download; require actual GPU capability probe after installation. Return to SM 6.6 on failed checks. Strip ANSI escape sequences and unrelated engine logs from compatibility popup.

- Rename developer engine and menu helpers, build folder and runtime engine marker to VOID names. Preserve pinned upstream source attribution and legal notices.

- Default SM 6.6, optional SM 6.10 with local Agility 621 and DXC installation, signature/hash checks, capability probe and isolated pipeline cache. Use actual selected adapter and existing triangle-position replacements. Driver updates remain manual. Windows build/runtime testing outstanding.

### [3.3.7] — Console and clean startup

- Repair Cargo.lock after removing the unused Windows dependency: remove nine unreachable package records and normalize remaining dependency references without upgrading versions. Remove the final two reported unused HLE items (retired control descriptions and menu enum variants); update batch pattern bindings. Explicitly approve the pinned esbuild install script in pnpm. Keep the SM 6.10 compatibility warning.

- Fix cleanup patch anchor to match the already-replaced VOID view function. Check cleanup ranges against the pinned sources after the relevant preceding transforms; print full traceback and missing anchor names for source-patch failures.

- Follow-up warning cleanup: remove retired F10 layout, rendering helpers, preset/restart/heap menu code, unused imports/variable, obsolete worker retirement implementation and inactive heap reporting. Remove unused direct Windows launcher dependency. Retain compiler warnings and SM 6.10 fallback; Windows build must confirm remaining warnings.

- Default-on Console auto-scroll toggle; preserve manual reading position when disabled.
- Copy All copies complete console history since opening the launcher or the last Console Clear, including output beyond the visible 8,000-row buffer.
- Remove automatic legacy shader cache migration and its marker/progress logic. Keep existing VOID cache, headless Warm Cache and confirmed Clear Cache.
- Preserve save/settings migration, saved log files and developer build cache.
- Keep launch and cache deletion off the UI thread.
- Windows build and clipboard behavior require validation.

### [3.3.6] — Shader and compiler optimization

- Fix potential launcher hangs during large legacy cache migrations or runtime cache deletion by moving launch/cache work to a blocking worker and displaying migration progress.

- Default cold startup to bounded demand-first pipeline scheduling instead of waiting for the entire speculative queue.
- Preserve required pipeline waits; retain full preload as an explicit mode.
- Graduated RAM/commit-aware compiler limits, conservative automatic worker ceilings and parked workers that resume as memory permits.
- Add headless Warm Cache and confirmed Clear Cache controls to the Play tab, plus startup mode and shader compiler worker settings.
- Report compile throughput, active workers, memory limits and deferred speculative admissions in logs and F9.


- Initially added legacy runtime cache migration (removed in 3.3.7); retain upstream compatibility checks.
- Add persistent SHA-256 replacement shader build cache and compiler capability probes, including SM 6.10 fallback reporting.
- Report shader build hits/misses and cumulative worker time; show runtime shader cache counts in detailed F9.
- Remove obsolete classic F10 rendering helpers; keep active settings/input logic.
- Keep Thin LTO default; add optional Fat LTO and no-LTO build profiles for testing.
- Keep standalone installer, LocalAppData runtime and Documents save paths.
- Windows build, GPU benchmarks, and distribution of newly compiled replacement shaders remain unverified/outstanding.

### [3.3.5] — Standalone native installer

- Store runtime, caches, launcher settings, logs and update transactions under `%LOCALAPPDATA%\VOID`; replace the launcher at its original path across drives.
- Save and player data use the Windows Documents known folder (`VOID/data`), with non-overwriting legacy migration; original files retained.

- Replaced the launcher's Python update subprocess with a native Rust updater and embedded release manifest.
- Added first-run runtime installation, verified release and Git blob downloads, staging and interrupted-update recovery.
- Pack the compiled VOID engine and its original backup into the root VOID.exe; publish a single release asset.
- Build engine before packing launcher; refuse mismatched engine versions and recipes.
- Windows compilation and fresh-machine installation still require testing.

### [3.3.4] — Build iteration

- Preserve Cargo artifacts and avoid rewriting identical patched engine sources.
- Add engine-only and explicit clean builds, Cargo timing reports and process preflight.
- Restrict pnpm optional architecture selection to Windows x64.
- Synchronize versioned icons and metadata; remove unnecessary CPUID unsafe blocks.
- Windows build and performance validation pending.

### [3.3.3] — F9 system information

- Added build version, selected GPU, CPU model and active output resolution to the detailed F9 performance panel.
- Compact F9 panel adds the version; existing graphs, statistics and sampling cadence remain unchanged.
- Windows compilation and in-game layout verification pending.

# VOID 3.3.2 — Frame Pacing & GitHub Updates (2026-12-14)

- Analyzed the two 3.3.1 native captures. Reflex pre-tick sleep off produced roughly 0.5% lower workload-matched frame time, 37.5% lower CPU preparation time and 80% lower reported 95th-percentile frame-to-frame variation across 42 balanced interval equivalents. GPU utilization rose from about 93% to 99%; temperature and graphics clocks remained stable after warm-up. These are single-run comparisons, not pooled per-frame percentiles or proof of reduced input latency.
- Added persistent **Reflex pre-tick sleep** under Performance settings. Default remains On; Off sets LARP_REFLEX_SLEEP=0 on normal Play. Values are validated, saved in the existing config/launch.ini, and explicitly overridden for controlled Forge captures. Existing configurations migrate to On. No engine, shaders, frame-generation defaults, or residency-policy changes.
- Added **Scheduling GPU trace (sleep off)** alongside the sleep-on trace, with identical light timing probe rate and stock settings. Session analysis now associates timestamped present reports with host intervals, exports per-interval p95/p99 frame time, frame-to-frame variation and the host-reported GPU time, and graphs these alongside existing telemetry. The reported GPU field is not additive frame time. Old logs with missing fields remain supported.
- GitHub source updater checks the public EhRabz/VOID main branch automatically at startup, compares numeric release versions from update.json, and exposes the version/check/install button in the launcher. Installation requires explicit confirmation while the game is stopped. It pins the checked Git commit, checks the branch head again, enumerates its Git tree, validates managed paths and blob lengths/hashes, reuses byte-identical local files, and downloads changed files only. It stages the source and builds before replacing installed files; it attempts verified engine reuse first, falling back to a normal engine build when necessary. It requires Python and the existing Node/pnpm/Rust/MSVC build tools. There is no unsigned third-party release URL or updater background service. The trusted source is the repository over HTTPS, not an independently signed package.
- The updater waits for the old launcher to exit, checks for active VOID/larp processes, locks the installation and uses a backup journal before replacing managed files. Saves, game files, launcher settings, logs, caches and unrelated local files are excluded; tracked runtime files can be updated and backed up. A failed build leaves the original install unchanged; caught replacement errors roll back. Backups remain in .void-update. For an interrupted update, close the updater/game/launcher and run `py -3 setup\update.py recover` from the installation directory; the recovery command uses the updater lock and restores an unsettled journal before clearing the pending marker. Power-loss recovery and Windows integration still need real-world validation. Old managed files are not deleted automatically.
- 3.3.2 is launcher/analyzer-only: the matching 3.3.0/3.3.1 engine recipe remains unchanged. No shader build or engine recompilation is required if reuse succeeds. Actual command-list consolidation and eight-worker asynchronous compute are not implemented. No new native FPS claim.
- Validation: 33 Python tests passed, including updater path/version/blob checks and rollback simulation; TypeScript strict check with dependency stubs passed. Windows launcher compilation, live updater/network installation, desktop shortcut and pacing trace comparisons remain unverified here.

---

# VOID 3.3.1 — Submission Readiness & Session Diagnostics (2026-12-14)

- Analyzed 3.3.0 scheduling trace: no graphics/compute cross-queue waits or completion queries were issued, and the existing engine already rejected redundant wait requests. Do not prioritize Fence Memo for this eight-worker configuration. Command-list gap categories overlap and profiling incurs overhead. Eight-worker async compute remains disabled by the title's context-slot limitation.
- The previous run showed a raw FPS decline from the first minute to minute five as rendering workload increased, with VRAM leveling off around 7.9 GB. The new timestamped analyzer reproduces that trend and, within nine balanced early/late intervals across two workload strata, reports a 4.39% lower late frame time; this is limited evidence, not proof against thermal throttling or a long-session issue.
- Added opt-in Scheduling Reflex sleep off native capture. This uses the pinned upstream LARP_REFLEX_SLEEP=0 setting to omit the driver's pre-tick CPU sleep, retaining Reflex initialization and markers. Scheduling baseline explicitly uses LARP_REFLEX_SLEEP=1. The experiment may affect throughput, pacing, input latency and power; it is not a claimed FPS improvement or a new GPU scheduler. All other scheduling capture settings remain unchanged (stock shaders, eight workers, FG/MFG disabled, dynamic POP off, stock residency, cap6 unless independent-phase experiment). Regular Play does not opt into this change.
- Scheduling modes now sample NVIDIA driver GPU identity, temperature, graphics and memory clocks, utilization, allocated memory, power and P-state via nvidia-smi at approximately five-second intervals. Polling uses standard Windows driver locations, a hidden subprocess, a three-second timeout and a three-failure stop. Sampling is tied to the active game's PID and session log; no persistent service or external telemetry upload. Missing driver tool, unsupported fields and failed samples are handled without stopping the game. Samples are separate from engine-reported WDDM memory budget and may add a small overhead.
- New session analysis reads timestamped engine FPS, frame time, draws, preparation, dropped/pending pipelines, busy percentage, VRAM and budget, and Reflex sleep; preserves startup rows in CSV, but charts and minute means use eligible gameplay intervals. NVIDIA samples are kept per UUID; only an unambiguous adapter-name match is charted, unsupported metrics remain null. Early/late comparison matches 1,000-draw/100-indirect strata, requires at least six balanced intervals, and does not infer causality or actual per-frame percentiles. Prior logs remain analyzable without driver data.
- Forge report UI adds time plots for FPS, draws, CPU preparation, engine VRAM, GPU temperature, graphics clock and power; minute table and matched early/late comparison; exports session, GPU and minute CSVs with the existing JSON and workload reports. No game-side shader, resource, fence or command-list execution changes in this release. Command-list fragmentation, copyback reordering, context expansion and actual async GPU execution are not implemented yet; the trace does not establish a safe change to those paths.
- Engine source recipe, original bin files, shader replacements, existing Recall/Forge modes and cumulative history preserved. The matching 3.3.0 engine can be reused with Build VOID.cmd reuse followed by Build VOID.cmd; no shader compile required. Launcher version and icon resource filenames bumped with unchanged artwork. No user saves or game assets packaged.
- Validation: 26 Python tests passed, previous 3.3.0 capture reanalyzed, TypeScript static check with dependency stubs passed; stock bin contents and recipe verified unchanged and archive integrity checked. Windows Rust build, nvidia-smi integration, live charts and performance remain unverified in this environment. No FPS gain claimed.

---

# VOID 3.3.0 — Scheduling Foundation (2026-12-14)

- 3.2.1 test outcome: adaptive changed 226,045 of 233,954 eviction decisions (96.6%) but did not improve request-normalized texture reuse. Both Recall policies remain opt-in; regular Play retains stock LRU. No GPU-copy elimination promoted. Forge shader candidates remain experimental.
- Investigated pinned `apps/larp/src/subrender.rs`: title has twelve context tracking slots; eight workers with graphics and compute contexts plus render thread would require seventeen. The upstream expanded-worker patch intentionally disables title async compute. This release does not override that switch, expand the tracking slots, change queue types or remove dependency waits. Five-worker mode previously suffered a watchdog crash, so scheduling captures retain eight workers and dynamic POP off.
- New opt-in completed-fence memo in `Host::order`: per-host, per-queue watermark from actual completed values on the opposite queue's private monotonically signalled fence. Uses the existing waited lock, preserves the old already-ordered path, never assumes a signalled value has completed, excludes the UINT64_MAX device-removal sentinel from the cache, and leaves all actual wait placement and dependency discovery unchanged. This targets CPU driver-query overhead, not GPU execution time; benefit may be negligible with eight workers.
- Added scheduling audit (all builds, opt-in) with cumulative per-queue counters for already-ordered requests, observed completions, memo hits, queries, actual waits by six upstream reason classes, title list batches and list counts, and host fence signals. It does not count every internal prelude or measure GPU idle time. Reports may straddle concurrent operations and omit the final seconds. Existing light GPU timestamps are available in the separate trace mode to inspect command-list gaps and timing reports. Trace overhead makes its FPS unsuitable for direct comparison with native runs.
- Forge adds Scheduling baseline (dynamic LPT, cap6 dependency hoisting), Scheduling fence memo (same configuration plus memo), Scheduling independent phases (existing upstream dynamic LPT with dependent-phase hoisting off, memo off), and Scheduling GPU trace (light timestamps with baseline scheduling). All use stock shaders, eight recording workers, dynamic POP off, two host direct queues, frame generation/MFG/projection disabled, locked F10 capture settings. Normal Play clears the scheduling experiment variable and retains previous launcher behavior. Independent phases is an upstream scheduler configuration experiment, not a newly implemented async scheduler. No automatic enablement.
- Analyzer supports cumulative scheduling snapshots, checks both queues and consistent policy, rejects malformed/nonmonotonic records; reports query savings and wait reasons without treating them as elapsed GPU time. Native sample filter retained. Launcher displays the new counters, defaults to Scheduling baseline. All prior Forge/Recall modes remain available.
- Engine build recipe pins the original host.rs blob and verifies exact source anchors; original executable retained until successful build. Reuse requires matching 3.3.0 recipe and engine hash; normal build required from 3.2.1. No experimental shader compilation required. Versioned launcher icon filenames updated without changing the artwork. No game files or saves packaged.
- Validation: 22 Python tests passed, TypeScript static check with dependency stubs passed, seven host patch anchors verified against pinned upstream source; previous stock runtime files and cumulative changelog preserved. Embedded Rust completion-watermark test included but not executed here. Windows Rust compilation, runtime telemetry, stability, visual parity and performance are unverified. No FPS increase claimed; cross-queue scheduling remains a future gated investigation.

---

# VOID 3.2.1 — Recall Adaptive Residency (2026-12-14)

- Recall 3.2.0 audit (596 cumulative snapshots): 236,091 drained copy subresources, no exact repeat pairs, 84 chained parts; 277,406 kept reuse hits versus 390,087 misses, 370,372 evictions and 32.91 GB cumulative dropped bytes. No evidence to justify deleting GPU copies. Exit code 1 was recorded without a confirmed watchdog signature. No GPU-copy elimination is enabled.
- New opt-in Adaptive Residency v1 changes only victim selection in the existing completed-mip texture store. Considers up to eight oldest kept entries (early exit at zero score), ranks recent repeated requests by a modest size-class penalty, chooses strictly lower score than oldest, uses oldest on ties or absent history. One-touch textures receive no protection; frequency saturates at 15 and halves every 240 frames of inactivity. All existing ownership, descriptor, synchronization, retirement, cap, floor and VRAM pressure logic remains intact. No new GPU resources are held, no quality changes, no memory budget increase. This is a heuristic, not a proven optimal policy.
- Bounded 65,536-slot direct-mapped CPU metadata history, lazily allocated only for Recall sessions. Names are compared in full after hashing; collisions discard history, never substitute content. Stores no texture references. Tracks recent absent-name requests after eviction (within 1,200 frames), collisions, evicted bytes, requests, decisions, candidate counts, changed victims and score delta. Ghost reloads are estimates, not physical reads or proven avoidable transfers. Some invalid/unmade lookups are excluded from history. Snapshot data includes startup and is cumulative; no timestamp profiling in either Recall mode.
- Forge now offers Recall baseline (original LRU) and Recall adaptive residency, with stock shaders, eight recording workers, FG/MFG disabled and both audit streams enabled. Regular Play and other Forge modes clear the new environment switch and retain stock eviction. No auto-promotion. Analyzer reports policy-specific totals and request-normalized ghost/eviction rates, validates policy and monotonic snapshots and remains backward-compatible with 3.2.0. Launcher displays the new audit metrics. Shader candidates remain optional and need not be rebuilt for Recall.
- Pinned upstream source anchors verified exactly once. Source recipe and built binary marker include residency, so a 3.2.0 engine cannot be reused unchanged; normal build required. Stock runtime binaries, shaders and historical changelog preserved; launcher version/icon resource filenames bumped without artwork changes. No game files or user save data shipped.
- Validation: 17 Python tests, TypeScript static check with dependency stubs, prior 3.2.0 log successfully reanalyzed, archive integrity and original runtime bytes verified. Embedded Rust history tests supplied but not run (no Rust compiler/Windows D3D12 toolchain here). Windows build, cache benefit, performance and visual parity remain unverified. Compare warmed, repeated same-route baseline/adaptive runs before considering regular-play enablement.

---

# VOID 3.2.0 — Recall phase 1 (2026-12-14)

- Introduced opt-in Recall audit in the pinned GPU mip streamer. This is an observation-only foundation, not a GPU work-elimination release.
- Records drained uploads/copies/publications, repeated copy-pair candidates inside uninterrupted source/destination runs, copy-chain parts within a drain, capped drains, self-copy operations, queued copy bytes and existing completed-texture reuse/misses/evictions/read savings. No persistent pointer identities, no retained resource references, no command elimination or synchronization changes. Tracking cap: 4,096 entries per map per drain; capped drains may undercount.
- Uses cumulative snapshots from the existing periodic mip report, even in non-diagnostics builds, only when VOID_RECALL_AUDIT=1. Counts are queued/drained activity, not GPU completion; final seconds may be missing. Recall requires stock shaders, eight workers, FG disabled and no timestamp profiling.
- Forge adds Recall audit mode (default in this release), checks the built engine marker/hash, and exposes audit totals in the report UI. Normal Play clears the audit environment variable. Existing shader experiments and separate pipeline caches retained; no shader candidate build required for Recall.
- Engine installer verifies the pinned mips.rs blob and exact patch anchors, adds audit source to recipe hash and marks built runtime. An engine rebuild is required because Recall runs inside the GPU layer; previous 3.1.1 engine cannot be reused. Original runtime remains in package and is backed up on successful build. Launcher version and icon resource paths updated; icon artwork unchanged.
- Analyzer handles cumulative reports without double counting, rejects malformed/nonmonotonic snapshots and missing audit reports. No FPS gain claimed. Visual feedback: 3.1.1 lighting/shadows appeared unchanged; foliage was not specifically inspected. All candidates remain experimental.
- Validation: Python analyzer/patch fixture tests and TypeScript static checks; Windows Rust compilation, native runtime telemetry and visual verification remain pending. Embedded Rust tracker tests are provided but not executed here.

---

# VOID changelog

**Recovered release history: 1.0.0–3.1.1** · Updated 2026-12-14.

Newest first. This is a cumulative history of VOID's own releases, including same-version revisions, development kits, abandoned experiments and hotfixes. A delivered source package does not mean Windows compilation or runtime behaviour was verified. Earlier experiments are historical, not necessarily enabled in the current build.

### Evidence and scope

- 2.6.3: original detailed changelog from December 14, 2026.
- 2.6.x: retained release ZIPs, their embedded instructions, source-change notes and earlier conversations.
- 2.5.x: retained 2.5.2 archive, hotfix README files and earlier conversations.
- 1.0.0–2.5.2: original `assets/CHANGELOG.md` inside `VOID 2.5.2 Clean Install.zip`, supplemented with recovered December 10–13 conversations. Local history is preserved below, including its integrated Vodka 0.5.5 notes. The full independent upstream Vodka history is not duplicated here.
- Missing numbers are not fabricated: no independently identifiable release records were recovered for 1.2.0–1.2.2, 1.8.x, 1.9.x, 2.1.2–2.4.x or other intervening numbers not listed. This does not prove they never existed.

### [3.1.1] — 2026-12-14 — Forge workload specialization

**Status:** Experimental source package. Stock remains default. Windows launcher compilation, DXC candidate compilation, live visual parity and FPS benefit are not verified. No engine or bundled stock shader changes.

- New independent `shadow-control-v2` candidate for `191ecaed66eea3b1.compute`: coalesces 662 contiguous predicated register-assignment blocks in the pinned source; replaces two unsigned multiply-high remainder sequences with exact `% 9u`. The identity is proven over all 32-bit unsigned inputs and sampled in automated tests. No changes to floating-point arithmetic, wave exchange, resource writes or synchronization. DXC may already perform equivalent optimizations; identical generated binaries are not installed.
- New independent `foliage-late-v1` candidate for `d9fcb8a4425fc59b.pixel`: performs alpha determination after the original texture samples; rejects fully discarded quads before normal calculations, then retains the normal math and quad derivatives before per-pixel discard. Defers velocity, view-vector/Fresnel, roughness and tint calculation until after the final discard. Sampling, lighting formulas, bindings and render output interface are preserved in source; helper-lane behavior and moving-scene parity require runtime testing.
- Both candidates originate independently from the pinned stock source rather than stacking with the earlier bit-plane experiment. Compile strict IEEE `-Gis`, `-O3`, SM6.6, normal and wide heap sizes. No forced precision reduction, altered graphics settings, or new queue scheduling. `Build VOID.cmd forge` builds the two new variants; supply an optional variant ID to build just one (including `shadow-bitplane-v1`). The builder uses the pinned source archive and archived headers in a temporary directory; stock files remain untouched. Old bit-plane variant remains available on request.
- Launcher validates candidate and stock SHA-256 hashes for both heap layouts, checks source commit and variant identity, refuses identical or stale variants, and logs candidate hashes. Variant manifests stored in `forge/manifests/`, not scanned as DXIL; migrates legacy metadata outside replacement folders. Existing candidate directory is retained rather than overwritten.
- Shared original cache root for DirectStorage, translated shaders and loaded images. Only compiled pipelines use isolated paths `forge/pipelines/<variant>/<binary-key>/` through upstream `LARP_PIPELINE_CACHE_DIR`. First pipeline warm-up may still be required per variant; no cache files are deleted. Clear inherited shadow/skip overrides for Forge. Regular Play remains unchanged.
- Native benchmark becomes default Forge mode; eight-worker baseline and FG disabling remain. Analyzer schema 2 retains per-interval FPS, frame time, draw counts, indirect count, GPU busy and preparation time. Excludes intervals under 85% GPU busy, fewer than 1000 draws, pending/dropped pipelines, and >=150 ms. Records session end and crash indicators. `setup/forge_compare.py` matches common 1000-draw/100-indirect strata across A1 B1 B2 A2, uses balanced minimum-bin weights and minimum support/coverage, checks matching settings and candidate hashes, and accepts three-run sets as provisional only. Draw counts are workload proxies, not proof of identical scenes. No automatic promotion. Reanalysis of three supplied 3.1.0 logs: matched stock 50.19 ms, B1 56.98 ms, B2 48.99 ms, provisional mean candidate 52.99 ms; ~5.6% higher frame time, substantial variability, no promotion. User reported no visible shadow differences in bit-plane test.
- Optional `Build VOID.cmd reuse "<previous installation>"` imports a verified existing 3.1.0 engine, backup, build marker and pinned source archive into a fresh extraction, after checking the exact unchanged F10 build recipe and source hashes. Then normal Build VOID.cmd skips engine recompilation if marker matches. It does not copy saves or launcher settings; source installation untouched. Fresh installs can still use normal build.
- Launcher, native icon/resource names, title, package and shortcut version set to 3.1.1. Themes and sidebar artwork unchanged. Cumulative history retained.
- Validation: eight Python unit tests pass (including remainder identity, ordering, matched coverage and incomplete comparisons); actual pinned source anchors inspected; all three prior logs reanalyzed; TypeScript static check with local dependency stubs; stock runtime file hashes and ZIP integrity verified. Windows Rust/Tauri build, DXC generation and visual/performance checks remain pending. The experimental candidates may be slower or compile identically; retain Stock if either happens.

### [3.1.0] — 2026-12-14

**Status:** Forge experimental source release. Windows engine/launcher compilation, candidate DXC compilation and visual/performance parity remain unverified. No FPS gain claimed.

- Preserved stock 3.0.4 runtime, graphics defaults, dynamic POP off, F10 and launcher appearance. Forge temporarily forces eight recording workers after the five-worker async-compute crash; regular Play is unchanged. No queue scheduling modifications yet.
- First shader specialization: `191ecaed66eea3b1.compute` tiled cascade shadow material flag lookup. The source masks the index to 0..31. Forge generates an equivalent integer bit-plane expression, exhaustively checks all 32 values, retains IEEE-strict `-Gis` and `-O3`, and builds both heap-size variants with Windows DXC. No change to shadow sampling, barriers, floating-point math or descriptor layout. The candidate is experimental and may be slower.
- `Build VOID.cmd forge` compiles the candidate separately from the engine and stages an independent replacement tree, with SHA-256 manifest checks at launch. Stock replacements never overwritten; candidate-only cache. No forced `-Od` workaround (known blocky-shadow problem on Ampere).
- Forge adds stock A / shadow B selection and light/full/native modes. Light changes duplicate readback-probe frequency from 1/8 to 1/64 lists, preserving the main timestamp readback and scaling the estimate accordingly. Native disables GPU timestamps entirely for performance comparisons. Native analyzer reports filtered gameplay intervals; no claims of per-frame percentiles.
- Added `setup/forge_compare.py` for four-leg native A/B comparison (A1 B1 B2 A2). Requires distinct reports, matching hardware/driver/settings and at least 12 eligible gameplay intervals per leg. Advisory score only; never auto-enables candidate.
- Corrected invalid `LARP_FRAME_GENERATOR=off` engine environment value: omit generator override and use zero requested generated frames instead. Existing saved Off UI remains.
- Bumped launcher version, icon paths and shortcuts. Keep cumulative changelog; Cortex/Recall and queue scheduling remain research, not shipped features.

### [3.0.4] — 2026-12-14

**Status:** Launcher layout refinement. Archive/source verification only; Windows build and live display remain unverified.

- Reduced sidebar VOID logo maximum width from 156 to 104 px (one-third smaller); compact windows now use 80 px instead of 116 px. Preserve original square aspect ratio, monochrome artwork, centered alignment and existing BY RABZ signature.
- Bumped launcher version, versioned artwork and icon paths, executable metadata, and desktop shortcut version to 3.0.4. Image and ICO contents are unchanged. Retain 3.0.3 icon-resource rebuild fix and all six space themes.
- No changes to engine, F10, Forge, shader files, performance settings or build logic. Launcher-only rebuild suffices on an already built installation.

### [3.0.3] — 2026-12-14

**Status:** Launcher icon hotfix. Source and archive verification only; Windows build and icon display remain unverified.

- Confirmed the 3.0.2 PNG and ICO already contain the approved monochrome logo. User reports the old green V; exact cause not confirmed (stale compiled resources, old installation or Windows icon caching are possible).
- Explicitly embed a versioned ICO in Windows executable resources using Tauri build attributes; force a clean rebuild of only the launcher Cargo package, retaining cached dependency builds. Add explicit icon asset rebuild dependencies.
- Set the native window/taskbar icon directly from embedded 256x256 RGBA artwork, independent of the default window icon. Version the web logo and favicon URLs; retain BY RABZ artwork and existing themes.
- New desktop shortcut points directly to the versioned ICO, avoiding reuse of the previous executable icon cache key. The versioned shortcut still launches VOID.exe in the installation folder. Existing shortcuts and user data are not deleted.
- Bump launcher metadata and UI to 3.0.3. No engine, F10, Forge, runtime or shader changes; launcher-only build is sufficient on an already working installation.

### [3.0.2] — 2026-12-14

**Status:** Branding and launcher appearance only. Windows compilation and live UI verification pending.

- Replaced launcher logo and embedded Windows ICO with the approved monochrome VOID black-hole artwork; favicon and window/taskbar icon use the same artwork. ICO includes 16, 24, 32, 48, 64, 128 and 256 px images. Desktop shortcut references the executable icon.
- Restored the original graffiti credit directly beneath the logo, cropped to read **BY RABZ**. Removed redundant text wordmark, hardware tagline and separate credit image. Compact-height layout keeps navigation usable. No startup delay added.
- Replaced old themes with six space-inspired launcher palettes: Black Hole (default), Nebula, Pulsar, Supernova, Event Horizon and Aurora. Themes change launcher surfaces and accent colors; F10 styling unchanged. Legacy theme IDs map to related new palettes; unknown IDs fall back to Black Hole. First-run wizard uses the selected accent and surface.
- Bumped launcher version, window/title labels, session metadata and shortcut version to 3.0.2. Added explicit `Build VOID.cmd launcher` mode for an already built installation to rebuild only the launcher and shortcut, retaining the existing engine. Fresh installations still use the normal full build.
- Preserved Forge, F10 code, engine runtime, shaders, graphics defaults, capture settings and all prior release history. No performance changes or shader experiments.

### [3.0.1] — 2026-12-14

**Status:** VOID rebrand and Forge capture readiness hotfix. No new shader optimizations. Windows build and gameplay testing pending.

- Project is now **VOID**, not a release codename. Renamed launcher, executable (`VOID.exe`), `Build VOID.cmd`, desktop shortcut, package metadata/identifier, UI text, F10 title, internal symbols, profile-lock environment variable, logs and logo/icon. Historical version numbers and changes are retained; former branding and historical filenames are normalized to the current name in this document. Existing installation-relative `launcher/settings.json`, `launcher/launch.ini`, `data/`, and the upstream shared shader cache stay at their existing locations; no automatic migration or deletion of previous installations.
- Restored explicit **Off** in both launcher and F10 frame generator choices. Selecting Off forces the multiplier Off; select a generator before setting a nonzero multiplier. F10 requests zero generated frames via the existing live API. Default remains MVFG 2x on a fresh installation; MFG remains independent.
- Forge **Disable** button saves generator Off, multiplier Off, MFG Unlocker Off and projection fallback Off in shared settings. No manual navigation to Graphics required.
- Start GPU Capture no longer depends on saved FG/MFG settings; it is available with a valid game folder and no active game/busy operation. Shows a reason and browse action when the game folder is invalid.
- Capture launch enforces temporary native-only overrides in Rust, even if the UI was bypassed: zero generated frames, MFG disabled, inherited external unlocker path cleared, XeSS FG zero, projection fallback removed and native mods disabled. Normal Play settings are not overwritten by the temporary capture. Capture logs record the effective settings. F10 shows capture overrides rather than the saved play configuration, and editing remains locked.
- Existing capture log names remain readable within the Forge log folder. No change to renderer defaults, runtime DLLs, shader replacements, scheduling, or Forge analysis algorithms. Prior release remains rollback baseline.

### [3.0.0] — 2026-12-14

**Status:** Forge profiling foundation, first experimental VOID release based on 2.6.6. No new optimized shaders or measured FPS improvement yet. Windows build and gameplay capture pending.

- Renamed the major release to **VOID 3.0 VOID**; internal semantic version `3.0.0`. Launcher title, version display, package metadata and desktop shortcut updated. Previous release remains an independent rollback baseline.
- Added Forge launcher tab: Start GPU Capture, refresh/select a completed capture, analyze and open the Forge folder. Ordinary Play remains non-profiling; inherited `LARP_CARD_TIMES` and `VOID_FORGE_PROFILE` are cleared for normal launches.
- Opt-in GPU capture uses existing upstream `LARP_CARD_TIMES=1` timing instrumentation. Requires frame generation and MFG Unlocker off, leaving resolution, graphics and existing stability configuration unchanged. F10 configuration edits and resets are blocked during Forge captures to preserve comparable settings; viewing the menu remains possible.
- Capture logs are written under `forge/logs/` even if ordinary session logging is disabled. They are not subject to ordinary ten-log rotation. The launcher writes initial console profile, requested settings and optional overrides as JSON metadata in the log. Capture settings are not silently changed by the launcher.
- Added Python standard-library analyzer `setup/forge.py` (Python 3 already required by the build). Parses upstream timing reports, weights costs by reported frame count, keeps graphics/compute queue totals separate, identifies missed timestamps and malformed reports, extracts adapter/driver where logged, and reports median native FPS of associated logged intervals where available.
- Candidate ranking: separate aggregated draw-program costs and compute dispatch costs, match shader hashes against existing replacement DXIL filenames, de-duplicate candidate hashes and generate conservative investigation suggestions. Ranked observed costs are lower bounds because the upstream timing report truncates its lists. Timings may include adjacent work and overlapping queues; not isolated shader instruction timings. Candidate status does not assert that a shader replacement is active or proven faster.
- Export persistent JSON plus workload, draw-program and candidate CSV files under `forge/reports/`, with source capture SHA-256. Reports are local; no telemetry uploads. No automatic changes to shaders, caches or GPU configuration.
- Added `setup/test_forge.py` synthetic fixture tests for weighted aggregation, candidate deduplication/matching, metadata, output and missing reports. Strict TypeScript check using local declarations; Windows native build not verified.
- Retained prior F10 mouse input routing, live DLSS and FG controls, MFG installation, save import, versioned shortcut, session logging and disabled Dynamic LPT POP. Custom F10 source still requires Windows compilation; original runtime binaries and shaders remain unchanged in archive.
- Planned next phases (not implemented): guarded shader variants and visual parity tests, hardware/driver-keyed validated variant selection, controlled A/B testing, then Recall dependency-safe work reuse and conservative GPU queue overlap. No performance claims until measured.

### [2.6.6] — 2026-12-14

**Status:** Full F10 mouse interaction update, based on 2.6.5. Windows compilation and in-game input tests pending.

- Reused the existing F6 cursor-capture release routine when opening F10; displays the standard Windows pointer over the client area even in controller mode.
- Added mouse hit regions generated from the actual painted tab, row, switch, selector arrow, option and footer coordinates. Left-click selects or changes controls; scroll wheel navigates; right-click backs out; reset confirmation supports clicks. Keyboard and controller controls remain available.
- Normalized hit regions to the rendered output and game client dimensions. Generation-stamped hit maps invalidate stale render callbacks; window messages enqueue actions for the existing settings input poll rather than touching game state from the window procedure.
- While F10 is open, consumes gameplay mouse messages, raw input and keyboard messages at the window boundary; preserves the original neutral gamepad/keyboard polling behaviour. Prevents F7 first-person and Alt+Enter display changes while the menu owns input. Flushes mouse button and accumulated motion state.
- Closing F10 waits for held mouse buttons to release before restoring previous camera capture when focused and not on the game map; does not send the closing click into gameplay. Focus loss abandons automatic recapture.
- Bumped launcher/build version to 2.6.6 and retained the versioned desktop shortcut, cumulative changelog, MFG/FG controls, logging and stability defaults. No shader or scheduler changes; no Forge changes.
- Runtime binaries remain pristine in the distributed archive. The custom menu requires a Windows local build; cursor behavior, input isolation and capture restoration must be confirmed in-game.

### [2.6.5] — 2026-12-14

**Status:** Full frame generation controls hotfix, based on 2.6.4. Windows compilation and in-game tests pending.

- Restored independent frame generator selection in launcher Settings → Graphics and F10 → Performance → Frames: NVIDIA DLSS FG, AMD FSR FG, MVFG, DittoSR FG (`LARP_FRAME_GENERATOR`).
- Restored frame generation multiplier: Off, 2×, 3×, 4×, 5×, 6× (`LARP_FRAME_GENERATION`). Requested multiplier is not a guarantee; runtime capability limits remain in effect. FSR/DittoSR support up to 2×, MVFG up to 6×; DLSS depends on the GPU and unlocker.
- F10 uses upstream `larp_gpu::dlssfg::ask_generator` and `ask` to request live changes at the next present. The menu displays actual running generator/multiplier and upstream status. Requests also persist through `launcher/launch.ini`; launcher reloads on game exit. If a backend is unavailable, the requested selection may not be active. The original DLSS integration backend setting remains separate (Streamline).
- New explicit defaults: MVFG, 2×, reflecting the observed pre-MFG gameplay configuration. MFG Unlocker remains independently installed/enabled, off by default, restart-only. Enabling it does not select a generator or multiplier. Restoring defaults resets both FG controls. Other 2.6.4 settings, original engine and shader package preserved. No Forge changes.
- Bumped release/launcher/desktop shortcut version to 2.6.5. No extra legal folder. Cumulative history retained.

### [2.6.4] — 2026-12-14

**Status:** Full experimental MFG integration release, based on 2.6.3. Windows build and in-game compatibility not tested in the packaging environment.

### Added — optional MFG Unlocker

- Added **Install MFG Unlock** and **Use MFG Unlocker** in launcher Settings → Graphics. Installed state is detected from the local x64 DLL. Install and configuration changes are blocked while playing. Installation alone does not turn it on.
- Installer retrieves the fixed official dashdogy MFG Unlocker v1.7.3 release asset (`MFGUnlocker-v1.7.3.zip`) from GitHub. Checks the official release asset metadata, SHA-256, length and x64 PE DLL header; fails closed if verification fails. Extracts only `MFGUnlocker.dll` and writes it to `mfg/MFGUnlocker.dll` without overwriting an existing file. No third-party DLL is bundled or downloaded until requested.
- Added `LARP_MFG_UNLOCKER=0` to default launcher settings; enabled launches set it to `1` and pass the explicit DLL path through `LARP_MFG_UNLOCKER_DLL`. Removes inherited explicit DLL paths on disabled launches. Requires existing Streamline components and sets `LARP_FG_BACKEND=streamline` when enabled. A missing installation or required Streamline component blocks an enabled launch with a clear error.
- Added matching restart-only F10 → Performance → Frames switch (21 launch options total). Saves in the shared `launcher/launch.ini`; enabling via F10 requires the DLL to exist. The launcher reloads F10 settings when play ends. Restoring defaults disables MFG. Existing live upscaling changes retained.
- MFG Unlocker's own menu is accessed with Backspace according to its release notes. This is an experimental integration, especially on Ampere: upstream warns the external NGX hook can interfere with direct DLSS Super Resolution on RTX 20/30. FSR or disabling the unlocker is a possible fallback. Actual MFG modes, FPS and compatibility are not guaranteed. No native-rendering performance improvement is claimed.
- Version bumped to 2.6.4 across launcher UI, package metadata, Rust lockfile and versioned desktop shortcut (existing version-driven shortcut script).
- Added cumulative `changelog.md` to the root. Removed the `legal` folder; retained upstream GPL license at root and existing bundled notices. Original runtime and shader files unchanged. No Forge changes in this release.
- Upstream corresponding source: https://github.com/larpalpatin/LarpCeption/tree/a52133514dc98c47967c915f0180b2de70d8b831 (GPL-3.0; custom source changes in `setup/void_engine.py`, `setup/void_menu_batch.rs`, `setup/void_menu_actions.rs`, `setup/void_menu_view.rs`). MFG Unlocker release: https://github.com/dashdogy/MFG-Unlocker/releases/tag/v1.7.3 .

### [2.6.3] — 2026-12-14

**Status:** Full test release. Changes compared with VOID 2.6.2 Stability.

### Added — first-run setup and save import

- Added a two-step, themed setup wizard: locate the game, then import saved games or skip import.
- Game folder selection uses a directory picker and validates the presence of `game_scarlett_master.exe` before continuing.
- Persists setup completion in launcher configuration (`setupDone`, default false for existing configurations without the field). An invalid game path can trigger setup again.
- Added an Import saves control under launcher Game settings, available after initial setup.
- Accepts a previous installation, its title/data directory, or its `saves` folder. Imports the complete save tree to `data/7952987A/saves`.
- Copies rather than moves source files; stages the copy before installing it. Rejects empty save sets, importing onto itself, and importing while the game is running. Rejects existing nonempty destination save folders rather than merging or overwriting them. Rejects symlinks and reparse-point entries in the copied tree.
- Added success and error dialogs for save import, plus wizard Back and Skip / Finish controls.

### Added — live F10 upscaling

- Added live DLSS preset requests for J, K, L and M when DLSS is active and NVIDIA NGX is initialized.
- Live preset selection uses an atomic request consumed by the DLSS feature creation path. The preset is included in the feature compatibility check and failed-creation key.
- The requested preset is passed to NGX's render-preset hints when creating a replacement feature. The runtime retains its existing reference-counted feature lifetime, and creates new temporal history for the replacement feature.
- When a requested preset fails to create and the existing feature remains compatible with the dimensions and exposure requirements, the code retains that previous feature rather than discarding it. The failed request is not retried continuously for the same feature parameters.
- Added live upscaler selection (DLSS, FSR or Off) and render-scale requests through the existing render-thread/frame-reset hooks when the selected runtime is available and the hooks support the change.
- Live requests are persisted to the shared launch configuration first. Unsupported changes remain saved for the next launch.
- F10 reads the current upscaler, taken render scale and active DLSS feature preset to distinguish the requested and running values.
- Added live/restart status and pending-setting notes. Resetting a tab restores its VOID defaults and requests supported live changes; other defaults apply on restart.
- No new live scheduling, resolution, display-mode or memory switches were implemented in this release. Those controls remain restart-only.

### Changed — F10 and launcher interface

- Retained the custom black-and-green VOID F10 design and batch-only setting scope from 2.6.2; unrelated upstream settings remain hidden.
- Added concise descriptions beneath F10 row labels and matching descriptions in the launcher for every exposed launch setting.
- Added descriptions for console profile, resolution, display mode, FPS cap, upscaler, upscaler mode, DLSS preset, frame-generation backend, projection camera fallback, skip intro, subrender workers, RAM priority, GPU detile, in-place copies, Heap Ahead, recompilation, descriptor stripes, copy memoization, texture AT cache and wait spin.
- Added render-size labels beside upscaler mode choices in F10 and the launcher. Sizes update with the configured output resolution, using the runtime's nearest-16-pixel alignment and output-size cap.
- Changed the launcher DLSS preset selector from segmented buttons to a dropdown with model-purpose descriptions. Added matching preset descriptions in F10's options/help panel.
- Preset guidance: J — earlier DLSS 4 transformer; K — Quality/Balanced; L — Ultra Performance; M — Performance. These are model hints, not render-scale modes; the installed DLSS model determines actual support. L remains the VOID baseline.
- Clarified optional overrides: disabling one removes the override rather than necessarily disabling the underlying runtime feature.
- Added styling for the first-run modal and setup path display; updated the launcher and build version identifiers to 2.6.3.

#### Render-size example (2560 × 1440 output)

| Upscaler mode | Nominal linear scale | Aligned internal resolution |
| --- | ---: | --- |
| Quality | 66.67% | 1712 × 960 |
| Balanced | 58% | 1488 × 832 |
| Performance | 50% | 1280 × 720 |
| Ultra Performance | 33.33% | 848 × 480 |

### Added — desktop shortcut and build integration

- Added `setup/shortcut.ps1`, invoked by `Build VOID.cmd` after the build completes.
- Creates `VOID v2.6.3.lnk` on the Windows desktop. Uses the actual version from the launcher configuration rather than hardcoding the shortcut name.
- Shortcut points to the installed `VOID.exe`, uses its embedded icon and sets its installation folder as the working directory. Differently named older version shortcuts are retained. An existing shortcut with the same version name is updated.
- Shortcut failure prints a warning rather than preventing the user from opening the executable directly.
- Extended the pinned-source transformation to modify `crates/larp-gpu/src/dlss.rs` in addition to the existing F10 `settings/look.rs` and `settings/menu.rs` modifications. Added the upstream DLSS file's blob-hash check.
- Original runtime binary is retained until the local build succeeds. The original backup/rollback mechanism remains available through `Build VOID.cmd original`.

### Retained — stability baseline and logging (introduced in 2.6.2)

These are not new 2.6.3 changes:

- `LARP_LPT_DYNAMIC_POP=0`: less aggressive render-task scheduling, intended to avoid the observed descriptor-ring allocator deadlock. Standard LPT remains unchanged. The workaround was promising in the user's initial test, but is not a proven universal fix.
- Heap Ahead defaults to Off (`LARP_HEAP_AHEAD=0`); eight subrender workers by default.
- Series X, 2560 × 1440, DLSS Quality, preset L remain the default profile. No scheduling source or shader files changed in 2.6.3.
- `LARP_STALL_S=5`: first stall report after five seconds; attempts thread stacks at the second report (15 seconds) when supported by the build.
- Informational logging requested at launch (`LARP_LOG=info`), with timestamped session capture in `logs/` enabled by default, last-ten-session retention, logging toggle and Open Logs Folder control.
- Shared launch configuration, standalone packaging, original runtime fallback and existing shader caches remain in use.

### Verification and known limitations

- Compared the 2.6.3 and 2.6.2 ZIP manifests: one file added (`setup/shortcut.ps1`), twelve existing files changed, no files removed. This comparison is for the original release archives, before adding this changelog.
- Changes are supplied as launcher source and build-time runtime transformations, not a precompiled custom F10 executable. ZIP integrity, source anchors and TypeScript checks were reported passing at release; Windows compilation, shortcut creation, save import and live gameplay switching have not been verified here.
- Preset switching may require a new DLSS feature and briefly interrupt rendering. Live availability depends on the active upscaler, initialized libraries and frame-reset hooks. The saved selection can differ from the actual active feature if a live request fails.
- Long-session stability remains unverified. No claimed FPS improvement or universal crash fix.

### Changed files (relative to 2.6.2)

- `Build VOID.cmd`
- `launcher/package.json`
- `launcher/src/main.ts`
- `launcher/src/shell.css`
- `launcher/src-tauri/Cargo.lock`
- `launcher/src-tauri/Cargo.toml`
- `launcher/src-tauri/src/main.rs`
- `launcher/src-tauri/tauri.conf.json`
- `setup/void_engine.py`
- `setup/void_menu_batch.rs`
- `setup/void_menu_view.rs`
- `legal/Source.md` — updated source/build attribution for this existing release
- **New:** `setup/shortcut.ps1`

### [2.6.2] — 2026-12-14 — Stability baseline

**Package:** `VOID_2.6.2_Stability.zip` (full release, 381 ZIP entries).

### Fixed / changed
- Investigated intermittent freezes occurring in both VOID and stock LarpCeption v2. The 5-second/15-second stall dump showed multiple game rendering workers waiting at `GAME+0x4d9f49c`, matching the descriptor-ring allocator wait documented upstream in `docs/rea-cpu-handoff.md` and `docs/merge-instructions.md`. No pending pipeline jobs or obvious VRAM exhaustion were observed at the stall. The earlier memory-pressure theory was not established as the cause.
- Set `LARP_LPT_DYNAMIC_POP=0` by default. Standard LPT and eight subrender workers retained. Disables the more aggressive ready-task promotion path; the initial user test ran without crashing, but no universal deadlock fix or measured FPS difference was established.
- Heap Ahead off, Series X, 2560 × 1440, DLSS Quality, preset L baseline retained. No speculative shader or graphics tweaks.
- `LARP_STALL_S=5` requests earlier stall reporting; thread-stack diagnostics at 15 seconds when supported.
- Replaced the previous all-options F10 layout with a custom black/green batch-only menu: 20 settings, shared with launcher through `launcher/launch.ini`. All changes in this revision are saved for next launch, not live. Removed unrelated upstream rows from the interface.
- Added timestamped session logging in `logs/`, enabled by default, last ten sessions retained, logging toggle and Open Logs Folder control. Requests informational logging at launch (`LARP_LOG=info`).
- Added F10 batch configuration and presentation source files; retained original runtime and shader bytes, pinned source build and `Build VOID.cmd original` rollback.
- ZIP/static checks passed as reported; Windows compilation and extended gameplay stability unverified.

### [2.6.1] — 2026-12-13–14 — Classic launcher and F10 redesign

Multiple artifacts share this version number. They are successive revisions, not separate version numbers.

### Clean / classic launcher
- `VOID_2.6.1.zip`: fresh standalone integration with a simpler build layout, original LarpCeption executable, runtime libraries and shader bundle, and independent launcher.
- `VOID_2.6.1_Classic_Launcher.zip`: restored the original VOID sidebar, branding, fonts, Sour theme and Tauri settings design. Launcher settings restricted to options from the supplied BAT files, rather than forwarding unverified legacy engine settings.
- Pinned LarpCeption v2 commit `a52133514dc98c47967c915f0180b2de70d8b831`; original `larp.exe` SHA-256 `707489256d31344c0f3e9d31e070d7f6362219eb52a646494078483cd64a155b`. No new engine optimization claimed.

### F10 Theme / Full
- `VOID_2.6.1_F10_Theme.zip`: source transformation and build script for native F10 styling; interim update only.
- `VOID_2.6.1_Full.zip`: bundled complete launcher and F10 theme build. Modern black/neon-green theme, default modern menu, existing engine settings and input/render behaviour retained. Local build retrieves exact pinned source and modifies F10 appearance. Original executable backed up; `Build VOID.cmd original` restores it. Full standalone ZIPs preferred over scattered incremental patches going forward.

### Graphics / Performance
- `VOID_2.6.1_Graphics.zip`: merged the four experimental graphics tabs into a Graphics tab with Quality, Shadows, Textures, Water & Volumetrics groups. Reset All covers the combined tab.
- `VOID_2.6.1_Performance.zip`: combined Upscaling, Frames and Memory under Performance, in that order. Reset All covers all three sections. Other tabs: Display, Controls, HUD, Graphics. No gameplay setting values, shader arithmetic or rendering behaviour changed by these UI-only transformations.
- The F10 scope in these intermediate packages still retained upstream controls; the strict 20-option BAT-only replacement was delivered in 2.6.2.
- Local source build required for custom F10, original shipped engine preserved before build. AVX2 comparison was investigated separately; no verified AVX2 integration or FPS claim is recorded for these releases.

### [2.6.0] — 2026-12-13 — LarpCeption v2 migration

Archives were released as `2.6`, normalized to 2.6.0 here. The migration went through several delivered test packages; not all experiments survived in the final core.

### Stage 1 — Engine compatibility test
- `VOID_2.6_Stage1_Engine_Test.zip`: test against the supplied original LarpCeption v2 Windows x64 engine. Optional VISE 0.4.0 install/enable/disable scripts, disabled by default. Original runtime, shaders, game data and BAT settings untouched. No custom phone scripts; no complete launcher or phone port. Verified executable/payload hashes, not Windows gameplay.
- `VOID_2.6_Stage1_Path_Fix.zip`: installer detects the original engine alongside the script or in a single immediate child directory, still verifies executable SHA-256. No engine changes.

### Standalone integration preview
- `VOID_2.6_LarpCeption_Standalone.zip`: migrated from old Vodka-based engine to precompiled LarpCeption v2 (pinned commit above). Original executable, libraries and shader files retained. First-run launcher-only build; direct BAT launch fallback if GUI build fails.
- Default Series X, 1440p, DLSS Quality, preset L, eight workers, Streamline; isolated VOID26 data directory and local cache, explicit save migration. Old runtime updates disabled and legacy tuning controls not assumed compatible.
- Optional VISE installer/uninstaller and experimental App Maker 2.5.5 compatibility through VISE canvas rather than the previous texture compositor; supports project saving without VISE, but actual playback still required it. PresentMon initially retained; old internal diagnostics were not compatible with unmodified v2.
- `VOID_2.6_Standalone_No_PresentMon.zip`: subsequent preview removes external PresentMon integration. No engine or shader changes.

### Independent phone runtime — development kit, not playable
- `VOID_2.6_Independent_Phone_Runtime_Source.zip`: experimental C++17 engine-neutral parser, navigation, pagination, hot reload and typed command requests. Launcher exports atomic WAPP v1 snapshots alongside existing atlas/project data. Maximum 12 apps, 32-frame atlas, 64 MiB snapshot limit; seven initial frames plus app/row frames. Retains compatibility publishing until engine integration exists.
- Verified descriptor metadata, rejects unsupported legacy script requests rather than silently executing them; host must validate native ABI and own input, rendering, synchronization and script dispatch. No engine bridge, native registration hook, actual gameplay execution or standalone phone runtime was completed. C++ synthetic tests and TypeScript checks reported passing. Development kit superseded by core-only direction.

### Core standalone baseline
- `VOID_2.6_Core.zip`: excludes optional mod runtimes, phone/App Maker integration and external frame capture. Retains VOID launcher/theme, common graphics controls, PC checks, logs, paths and save import. Uses `%LOCALAPPDATA%\VOID26Core`; local cache, no automatic old-cache migration.
- Original v2 binary, runtime libraries and shaders byte-identical to original package. Direct-play Series S/X BAT files; F10 native settings and F9 native FPS/VRAM. Frame generation separately configurable, not forced. No old VOID GPU optimizations ported into this baseline.
- Upstream v2 includes dynamic LPT/RT phase scheduling, ReBAR and page-table improvements, lock-free recording and caches, parallel BVH work, barrier corrections, FG pacing, shader compiler improvements and updated replacement shaders. These are inherited upstream changes, not independent VOID performance gains.

### F10 settings update
- `VOID_2.6_F10_Settings_Update.zip`: exact source build of pinned engine with modern VOID Sour menu, grouped tabs, switches and Live / Frame Reset / Restart / Locked labels. Retained stock setting timings and explicitly marked experimental controls. Local source archive or download supported; backup old executable and source, no replacement shader/cache/save changes.
- Default preset L; Auto policy requests K for DLAA/Ultra Quality/Quality/Balanced, M for Performance, L for Ultra Performance; manual J/K/L/M. Policy change itself required restart; model hints depend on NVIDIA runtime support.
- One-time `settings.ini` seeding preserves existing values and migrates launcher resolution/preset; console profile, window mode, FG backend and workers still launch-owned. No changes to scheduler or ray-tracing barriers.

### Launcher Settings Restore
- `VOID_2.6_Launcher_Settings_Restore.zip`: restored 24 normal controls plus 81 upstream experimental graphics settings and engine controls (stream/card budgets, workers, FG backend, heap ahead, GPU detile, optional script CPU switches). Launcher-only compile; refuses unknown source versions. Settings changes apply on next launch.
- Old VOID-only HDR, ray reconstruction, INT8, post-FX, population hooks and old controller-binding format not ported. Advanced settings could have no effect or be unstable; Auto returns title defaults.

### Shader Cache Restore / launcher progress fix
- `VOID_2.6_Shader_Cache_Restore.zip`: restored Prewarm Shaders next to Play; cache folder controls, skip startup prewarm (`LARP_PIPELINE_DEMAND_ONLY=1`), persistent blobs (`LARP_PIPELINE_BLOBS`), startup/gameplay worker limits (`LARP_PRELOAD_THREADS`, `LARP_IN_PLAY_WORKERS`), and manual native preload (`LARP_PRELOAD=1`). Uses same cache and command paths as play, prewarms known pipelines only.
- Cache reset moves selected shader/blob folders into recovery, retaining discovery lists, images, DirectStorage cache, replacement shaders and saves. Refuses custom pipeline path reset and other active game builds. Clear & rebuild resets then preloads. Recovery consumes disk until removed.
- `VOID_2.6_Launcher_Progress_Fix.zip`: launcher-only progress presentation follow-up (`main.ts`, `prewarm.ts`, `style.css`, build script). Native queue progress stays in game; launcher reports status, elapsed time and available log-derived counts. No engine rewrite.

### Complete package
- `VOID_2.6_Complete.zip`: bundled previous core, F10 and restored launcher/cache controls into fresh source-build package. `Start VOID.cmd` builds pinned engine and launcher on first run, later starts compiled launcher. Original engine shipped as fallback. No external benchmarks or optional mod runtimes.
- Local build requires Python, Rust/MSVC, Node/pnpm, WebView2; game files not bundled. Windows compilation, graphics effects and prewarm operation unverified in packaging environment. Subsequent 2.6.1 simplified launcher and styling.

### [2.5.5] — 2026-12-13 — App Maker pagination (experimental)

**Package:** `VOID_App_Maker_2.5.5_Pagination.zip`.
- Replaced two-app limit with custom pages for up to 12 apps, six icons per page. For 3+ apps, first app remains native and second tile becomes More Apps; all apps available in custom grid without new native IDs. One/two-app behaviour retained.
- Q/E or LB/RB switches pages; arrows/D-pad navigate; Enter/A opens; Back/B returns; Shift+1 opens/exits overlay, Home exits. Native shoulder transitions not fully suppressed.
- Shared 32-frame atlas: seven base frames, one per app when >2, one per menu row. Add App disabled at budget limit; actual capacity depends on rows. Hot publishing retained.
- Installer checks source hashes, backs up three launcher files and rebuilds launcher only. Project JSON, live script and atlas unchanged until republish; no core/GPU rebuild. Compact grid rendering not fixed. Windows/in-game untested at delivery.

### [2.5.4] — 2026-12-13 — App Maker navigation fix

**Package:** `VOID_App_Maker_2.5.4_Navigation_Fix.zip`.
- Registration after first home-grid fill had tracked IDs but not landed native tiles. Queued app registration while phone is closed, acknowledges stable key at open, queues again after close; retained bounded retries/retirement.
- Added prequeue, landed, focus-armed and opened diagnostics. Native core still owns registration. No definitions, atlas, menu, commands or core changes; patched existing runtime and source with backups.
- User reported it seemed to work; native tile rendering on compact layout and long-term behaviour not independently established.

### [2.5.3] — 2026-12-13 — App Maker registration hotfix

**Packages:** `VOID_App_Maker_2.5.3_Hotfix.zip` and `VOID_App_Maker_2.5.3_Hotfix_Installer_Fixed.zip`.
- Re-registers apps across phone open/close cycles, retires tracked IDs when closing, retries registration up to three times per opening, avoids duplicate entries on failed retirement.
- Added lifecycle, home-cycle, tracked/retired ID and render-request diagnostics. Patches template and published runtime without changing definitions, generated actions, revision or atlas; backs up previous scripts. Original script preserved if no project published.
- Does not fix renderer's original 14-stock-app/two-icon layout assumption when game presents compact nine-stock-app layout; cogwheel/missing icon/name may persist. No engine rebuild or new unverified memory offsets.
- Same-version installer correction: supplies real backup path to `File.Replace` for Windows PowerShell 5.1; safe rerun, preserves backups and skips already patched files. Exact transformations tested, not Windows execution.

### [2.5.2] - Clean install and nested command picker

- Player category expanded by default; other categories and native function subgroups collapsed.
- Friendly command labels without duplicate raw native names; per-row search and inline parameters retained.
- Fresh-install layout with existing App Maker core and required runtime assets, editable sources and root-level setup.
- Old staging directories, logs, backups and dependency caches not bundled.
- Recovered chat: delivered approximately 40 MB clean-install archive on December 13; existing compiled App Maker core included, launcher changes only. Windows/in-game unverified.


### [2.5.1] - Inline command dropdown

- Full command library in each menu row dropdown, with live per-row search and inline parameters.
- No separate command library panel. Core and existing published apps preserved.
- Recovered chat: per-row catalog contained 6,903 entries with independent filtering and grouped categories; launcher-only rebuild.


### [2.5.0] - App Maker command library

- Searchable VISE native catalog, configurable trainer presets and custom Luau.
- Launcher-only update; existing App Maker core preserved.
- Recovered chat: roughly 6,900 native entries and 61 trainer presets; hot publishing and generated Luau. Root-folder update, not a new core. In-game compatibility unverified.


### [2.1.1] — Optional Raw reflection tuning

- Adds guarded reflection-only Raw tuning from the larp frontier reference (sov87 / larp-rt-ultra 2.0.0, GPL-3.0-or-later). Defaults to Stock.
- Preserves shadow, GI and history dispatches, shader code, and existing cache validation.
- Requires a restart; refuses unsupported image hashes, PE timestamps, missing frame hook, invalid section bounds or mismatched known stock values.
- Recovered chat: Raw Reflection update and cumulative correction both delivered December 11. No claimed benchmark improvement.


### [2.1.0] — Vodka 0.5.5 and selected Gimzzy rendering improvements

- Integrated upstream warm manifest, smoke compiler fix, RR fix, display and runtime changes.
- Restored upstream submission/translation defaults; legacy experiments disabled by default, VOID diagnostics retained.
- Ported Gimzzy dual-field sampler bias, reserved sampler initialization and persistent root ordering.
- Shader validation remains active; a partial rebuild may be required.

- Recovered chat: delivered December 11; 44 modified files reported. Persistent root signatures and texture mip/sampler work included.

### Upstream release notes (historically bundled; not measured VOID gains)

#### Vodka 0.5.5 — Warm Pipeline Manifest, Red Smoke Compiler Fix, Ray Reconstruction Moiré Fix, 16:10, Languages & Launcher Polish

> **First launch after upgrading (~5–7 min one-time, >92% cache preserved):** Fixing the `narrow_guarded_selects` shader compiler bug triggers a one-time CPU DXIL re-translation and recompiles only the ~5% of pipelines (`~5,520` of `107,356`) whose DXIL actually changed — **over 92% of your existing D3D12 pipeline blobs remain cached on disk**. Every launch after that uses the new **Warm Pipeline Manifest** (`warm-manifest-v1.bin`) and completes startup in **~10 seconds**.

### Startup Speed & Pipeline Caching
- **Near-instant warm launches via `warm-manifest-v1.bin` (ported from `larpcity/larp`):**
  - Persists a validated mapping from title pipeline keys to on-disk blob hashes (`crates/larp-gpu/src/pipeline/manifest.rs`), skipping ~97% of already-cached graphics pipelines (`~104,665` of `107,356` in ~70 ms) without re-translating shaders or rebuilding host descriptions (`LARP_WARM_MANIFEST=0|1|verify`, default on).
- **Hide "Compiling pipelines" banner option (#223):**
  - Added **Hide Compiling Pipelines Banner** in **Settings → Graphics** (`LARP_HIDE_PIPELINE_BANNER=1`) to hide the top-of-screen banner while background compilation continues.

### Visual & Shader Fixes
- **Fixed red/orange smoke & explosions at night and indoors (#222 — huge credit to Heyguys34 for isolating `6a17862db2c70793` and the `FOLD` pass):**
  - Fixed a live-arm corruption bug in `narrow_guarded_selects()` (`crates/larp-shader/src/emit/bitcode/opt.rs`) where dead `select` instructions (`uses == 0`) mutated operands shared with live arms during the backward pass, stripping the `Texture3D` volumetric ambient Red channel on `ptfx_PS_alphathreshold_mv_uvdistort` and ~5,500 affected pipeline permutations.
- **Fixed bright screen-door moiré in DLSS Ray Reconstruction (PR #242 by @Jaerin):**
  - Preserved the signed normal-to-view dot product in `crates/larp-gpu/src/rr/convert.rs` and clamped `saturate(abs(NoV))` inside `EnvBRDFApprox2` so back-facing normals no longer collapse to grazing angles.
- **Cleaned retired shader overrides from the release package (#227):**
  - Excluded 13 retired `.dxil` files from `vodka-win64.zip` (now ships 163 active shaders instead of 176).

### Frame Generation & Display
- **Fixed `frame_generator = xess` in `settings.ini` silently falling back to DLSS FG (#265):**
  - `dlssfg::ask_generator()` now retains `3` (`xess`) and `xefg::asked()` falls back to `settings.ini` when `LARP_XESS_FG` is unset.
- **Cleaner DLSS-G re-arm & fewer sync-present mutex skips (#227):**
  - Split `dlssg_rearm()` into a clean two-frame `Off → On` transition to eliminate same-frame duplicate `slDLSSGSetOptions` calls.
- **16:10 resolutions & auto-ultrawide support (PR #233 by @SixEyedVixen):**
  - Added `3840×2400`, `2560×1600`, `1920×1200`, `1680×1050`, and `1280×800` presets with automatic `larp-ultrawide` scaling and proper UI plane backbuffer budgeting.
- **Dynamic Default resolution label (#227):**
  - Resolution dropdown now shows `Default (3840×2160 · Series X)` or `Default (1920×1080 · Series S)` dynamically based on the active console profile.

### Languages, Controls & Launcher Quality-of-Life
- **In-game Language selector + 12-language Launcher UI (#231, building on PR #137 by @megumiss):**
  - Added **Game Language** in **Settings → Game & Paths** (`LARP_GAME_LANGUAGE`, supporting all 13 GTA VI locales via `GetUserDefaultLocaleName` and `XPackageGetUserLocale`).
  - Added **Launcher Language** selector supporting 12 languages: English, Simplified Chinese, Traditional Chinese, Spanish, Portuguese (Brazil), French, German, Russian, Italian, Polish, Turkish, and Korean.
- **Auto-minimize launcher while playing:**
  - Automatically minimizes `vodka-launcher.exe` when the game starts and restores it on exit (default on; helps prevent WebView2 from interfering with NVIDIA Instant Replay / ShadowPlay).
- **Configurable Texture Retention Cache Budget in Launcher (#263):**
  - Exposed **Texture Retention Cache Budget (MiB)** (`LARP_KEPT_MIPS_MB`) under **Settings → Advanced** so 16–32 GB GPUs can keep more streamed texture mips resident in VRAM.
- **Right-stick minigame KBM prompts & control-enabled detection:**
  - Replaced `(R)` right-stick prompt glyphs in KBM mode with `Mouse` / directional mouse labels (`crates/larp-game/src/prompts.rs`) and upgraded `native_actions.rs` to check GTA VI's per-control resolved enabled bit (`[control + 0x158] & 2`).



### [2.0.1] — Automatic performance profile

- Migrate older performance settings once; retain graphics, paths, cache and UI.
- Select deferred translation automatically at runtime; keep successful choices for five minutes.
- Restore exact heap batching, four-way layout cache, compatible mip copy and bounded pipeline learning.
- Reduce default submission splits in optimized mode; eliminate intermediate host-list allocations.
- Report real outstanding pipeline jobs and completion rate without changing cache validation.


### [2.0.0]

- Rebase engine onto Vodka 0.5.4; preserve VOID launcher, benchmark and local build.
- Retain bounded pipeline learning, ownership diagnostics, exact-byte batching, descriptor layout cache and compatible mip-source state experiment.
- Expose upstream deferred command lists, async compute, XeSS and world controls.
- Upstream baseline mode disables VOID experiments by default.


### [1.7.0] — GPU execution and rendering correctness (December 10, 2026)
- Optional mip copy fast path avoids redundant source transitions for compatible read states and consolidates eligible complete texture copies. Existing destination barriers and queue dependencies are retained.
- Learn and optionally prioritize missing graphics pipeline keys during startup prewarming. Expose the existing strict geometry pipeline wait policy as an independent option.
- Expand dropped-operation and memory ownership diagnostics to distinguish requested-range overlaps from enclosing-window overlaps and unknown read lengths.
- Remove the hard-coded Series S benchmark scenario label. Windows compilation and runtime performance remain unverified.


### [1.6.0] — Stall learning and early submission (December 10, 2026)
- Record graphics PSO stalls of 50 ms or longer, including the pipeline key in logs. Persist up to 256 base graphics keys ranked by worst observed stall, using a separate hint file. Record even with replay disabled while learned prewarming is enabled. Existing cache is preserved.
- Optional stall-prioritized prewarming reorders the existing learned tier; retains the original bounded resident budget and startup memory check, requeues selected blob-only warm entries if necessary. No dropped draws, new synchronous-wait policy or PSO eviction.
- Optional earlier adaptive submission changes the first candidate boundary for large batches only. Existing list-boundary, dependency, ordering, fence, group count and retry limits remain in place. No changes to copy waits.
- Both experiments default off and report their effective policy in native captures. Added targeted regression tests. Windows build and GPU runtime unverified.


### [1.5.0] — Copy and descriptor experiments (December 10, 2026)
- Expose existing graphics helper-list coalescing and compute heap scatter as independent restart-required experiments. Preserve explicit legacy shell overrides and original resource/fence safeguards. Scatter is an alternative GPU upload path, not a proven performance improvement.
- Optional regrouping of interleaved disjoint uploads uses the existing destination-order copy planner; last-writer-wins overlap handling is unchanged. Add a byte-equivalence regression test.
- Optional four-way per-bucket descriptor layout metadata cache (64 entries per thread); exact header/raw-byte checks and malformed-entry fallback retained. Add collision and mutation regression test. Deep timing reports layout hit/miss counts.
- Native capture status includes requested/effective experiment policies (not proof the path ran); all four default off. Baseline gates the new policies. Existing 1.4 settings retained.
- No removal of global copy waits, no shader or build-profile changes. Windows compilation and runtime performance are unverified.


### [1.4.0] — Measured architecture experiments (December 10, 2026)
- Fast path for disjoint, out-of-order copy batches after sorting; overlapping destinations retain the original last-write-wins sweep. No fence or ownership changes.
- Opt-in exact-byte heap batching uses the existing single-lock snapshot coalescer with gap bridging disabled. Opt-in bounded descriptor layout metadata cache checks raw layout bytes and header before reuse; never caches GPU descriptor handles.
- Separate speculative gameplay worker limit from full startup pool; urgent jobs may use the entire pool. Auto startup cap on 32 GiB raised to 16 with split scheduling; explicit counts override auto.
- Advanced launcher switches and persisted worker counts, shell overrides take precedence. Baseline mode disables all new architecture policies.
- Native capture status records actual console, frame-generation count range, architecture flags and process environment overrides. Saved INI settings are still not a complete live graphics snapshot.
- Preserve shared storage, cache migration, TTDB cleanup and cumulative changelog. No change to shader arithmetic, resource ownership or GPU fence ordering. Windows build and runtime performance unverified.


### [1.3.2] — Stop duplicating game assets

- Never recursively import the original game data directory; migrate only known legacy user saves, persistent storage, settings and bindings without overwriting existing files.
- Add explicit verified duplicate TTDB cleanup with SHA-256 comparison against the original game directory. Preserve unmatched files, refuse overlapping paths and skip redirected entries.
- No changes to game executable, graphics or cache policies.


### [1.3.1] — Shared settings and movable cache

- Centralize launcher preferences in LocalAppData with per-installation records and a latest-settings snapshot; auto-import only on first launch.
- Detect the last cache, select a destination and move shaders, pipelines, images and DirectStorage cache together. Cross-volume moves verify files before deletion. Conflicts are preserved, not overwritten.
- Keep build-specific replacement shaders and persistent game data separate.
- Preserve existing per-installation settings, retain cumulative changelog and all 1.3.0 rendering changes.


### [1.3.0] — Experimental architecture pass

- Learn up to 2,048 first-used graphics pipeline keys and persist the ordered hints alongside the existing pipeline cache. Replay known pipelines first; retain up to 256 speculative graphics PSOs (maximum 512 configurable) only with at least 8 GiB free system RAM at warm-up. Existing on-demand lifetime and blob validation remain unchanged.
- Avoid building dependency summaries and copying flight ranges for submissions below the existing split threshold. Use two groups for moderate batches and up to three for larger batches unless an explicit group count is supplied. Existing ordering and dependency guards remain intact.
- Compile pipelines requested by a draw or dispatch at normal priority instead of background priority when a worker picks up urgent work. Existing bulk-load scheduling and nonurgent E-core preference remain intact.
- Add per-feature disable switches and VOID_ARCH_BASELINE=1 to restore the previous policies without a rebuild.
- Keep the native/external benchmarks, report export, shared storage, settings, icon, and desktop shortcut. Restore the cumulative root changelog.
- No shader arithmetic, ray-tracing structure or GPU resource ownership changes in this pass. Windows build, visual equivalence and performance unverified.


### [1.2.3] — Native performance diagnostics

- Add native title-frame benchmark and diagnostic ZIP exports.
- Add optional deep GPU timing for the next game launch.
- Capture engine counters, CPU and GPU-memory samples, graphics settings and bounded runtime logs.
- Keep PresentMon for cross-build comparisons.
- Display the compiled launcher version in the sidebar, title bar and initial benchmark label.
- Recovered chat: package validation reported 922 files; subsequent same-version version-display synchronization fix and expanded cumulative changelog. Earlier 21.48 FPS result used Series S; later Series X measurements are not comparable.


### [1.1.2] — Shared storage and desktop shortcut

- Shared runtime, installer and persistent data directories in LocalAppData.
- Migrate existing local files without overwriting shared files.
- Create or update the VOID desktop shortcut after a successful build.
- Add a root changelog.txt for each release.
- Recovered chat: first build failed because the changelog still identified 1.1.1; corrected package synchronized version and changelog. Reported 921-file integrity check. Windows migration/build unverified.


### [1.1.1] — Shader build recovery

- Content-based shader invalidation instead of timestamp checks.
- Validate DXIL containers and repair missing or invalid outputs automatically.
- Retain Cargo dependency caches and all 1.1 features.


### [1.1.0] — VOID launcher and benchmark update

- Integrated benchmark lab and shared LocalAppData history.
- First-launch settings import and cache selection wizard.
- Portable settings import/export, NVIDIA profile feedback and cleaner branding/theme layout.
- Preserves local-only builds and the launcher-only build option.


### [1.0.0] — VOID local fork

Five cocktail palettes, local-only updater disabled, and single-mode cached build. The upstream history is maintained separately.
- Original cocktail themes: Sour (green/black), On the Rocks (black/ember), Old Fashioned (black/orange), Irish Coffee (black/cream), Pickle Back (ember/green). Green void-glass icon and local build branding.


---

## Historical verification notes

- Version labels are VOID release identifiers, not the engine's embedded version string. Early builds could still emit upstream Vodka version identifiers; a recovered build log reported v0.4.15 while producing VOID-branded artifacts.
- Do not compare the Series S 1.2.3 historical benchmark directly against later Series X sessions. The reported 1.4 compilation duration increased to about 19 minutes (previously about 12); those observations were not controlled performance measurements.
- The original 1.x/2.x archive entries describe delivered experiments and configuration gates, not proof of runtime improvement. The later engine rebase superseded many experiments.
- No missing releases have been invented. A future recovered archive or chat may add a dated entry or correction. This history includes all identifiable VOID versioned packages found in the accessible records, not every unrecorded edit.

## Documentation convention for future releases

Maintain this cumulative `changelog.md` in the root of every full VOID release. Record every change, including minor hotfixes and same-version revisions, internal code changes, defaults, removals, known problems, migration and validation status. Preserve older entries; label planned work and unverified behaviour separately. Do not bundle a separate `legal` directory merely for documentation; retain required upstream notices and licenses as appropriate.


## 4.0.0 local — Forge AutoBench experimental source update

- Added native controller/keyboard Continue pulse and optional right-stick camera sweep, gated by an explicit AutoBench-only environment variable.
- Added Forge queue, per-leg isolated save/settings copies, draw-count/pipeline readiness, timeout/cancellation, separate stationary/camera interval statistics, and incremental JSON report.
- Existing J–X performance recipes and caches preserved. Historical manual baselines retained as references only. No route replay or FPS-percentile claim.
- Source and TypeScript checks only; Windows Rust compile and actual gameplay not validated.

### 8.0.0 UI correction source
- Restore setup entry and prompt once on upgraded installations; interactive support and search controls.
- AFK queue: built-in variant selection, ordered repeats, three durations, isolated Play settings leg (excluded from controlled ranking).
- Elevated PowerShell heap action; dedicated narrow Quick F10 panel; cosmic background treatments.
- Windows compilation and runtime verification pending.

### UI integration follow-up
- Hardware detection and compact mod status; compact HUD live upscaling and FG labels. Launcher-only build preflight validates the engine before compiling.
