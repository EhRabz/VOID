<!-- VOID 2.0.5: public release series; native updater. -->
<div align="center">

<img src="launcher/public/void.png" alt="VOID" width="340">

**Xbox Series X / S native engine, translation layer and launcher for Windows.**

Developed by [EhRabz](https://github.com/EhRabz)

![Version](https://img.shields.io/badge/version-2.0.5-white?style=flat-square)
![Platform](https://img.shields.io/badge/platform-Windows%20x64-555555?style=flat-square)
![Status](https://img.shields.io/badge/status-experimental-orange?style=flat-square)
![License](https://img.shields.io/badge/license-GPL--3.0-555555?style=flat-square)

[Download](https://github.com/EhRabz/VOID/releases) · [Features](#features) · [Engines](#engines) · [Installation](#installation) · [Build](#build-from-source) · [Changelog](changelog.md)

</div>

## What is VOID?

<img src="docs/pictures/showcase.jpg" alt="VOID at a glance: 36 real FPS and 8.1 GB of VRAM on average at 1440p DLSS Quality on an RTX 3080 Ti 12 GB, 99.98% of shaders ready beforehand, PC apps on the in-game phone and settings you can change while you play" width="100%">

VOID runs an Xbox Series X/S game on a Windows PC, from your own game files. It has two experimental engines: **Native** makes a real Windows program out of the game, **Classic** translates the console program while it runs. One launcher holds the settings, controls, mods, saves and benchmarks for both.

The goal is better native frame rates and steadier frames without losing picture quality. Frame generation is there too, but it doesn't replace native FPS.

## Features

### DLSS 5 Neural Rendering

Native only. It has two models, A (full) and B (lighter), and three styles: Standard, Natural and Cinematic. You can change them while you play. It costs a lot of FPS and needs DLSS or FSR, a card and driver that support it, and NVIDIA's own `nvngx_dlssnr.dll`, which doesn't come with VOID.

<img src="docs/pictures/dlss5.jpg" alt="In the game with DLSS 5 Neural Rendering" width="100%">

### Menus in the game

- **F10** opens VOID's menu, small or fullscreen, with the same tabs as the launcher's Settings. Many options change while you play.
- **F9** shows performance: a compact line, `FPS 30(60) CPU 40%(80%)`, or a large panel with frame times, hardware and shader cache.
- The game's own pause menu has a **VOID menu** row.

<table>
<tr>
<td width="70%"><img src="docs/pictures/f10.jpg" alt="The small F10 menu in the game"></td>
<td width="30%"><img src="docs/pictures/pause-menu.jpg" alt="The pause menu with the VOID menu row"></td>
</tr>
<tr>
<td align="center">The small F10 menu</td>
<td align="center">VOID in the pause menu</td>
</tr>
</table>

### Controls

Change every button for controller, keyboard and mouse, with settings for keyboard driving and the driving camera.

<img src="docs/pictures/controls.jpg" alt="Controls, with a controller" width="100%">

### Apps on the in-game phone

App Maker puts your own apps on the phone in the game, with their own icon, menus and commands.

<table>
<tr>
<td width="50%"><img src="docs/pictures/phone-home.jpg" alt="Custom apps on the in-game phone"></td>
<td width="50%"><img src="docs/pictures/phone-chrome.jpg" alt="Chrome running on the in-game phone, held sideways"></td>
</tr>
<tr>
<td align="center">Your apps on the home screen</td>
<td align="center">Chrome on the phone, held sideways</td>
</tr>
</table>

- **Menu apps** — build pages of commands: give weapons, spawn vehicles, turn on noclip and more, with a live preview of the phone.
- **Trainer app** — one click adds a finished app with vehicles, weapons, player options and more. Most of it works in the native engine only.
- **PC programs** — a program from your PC, such as Chrome, Discord or Spotify, runs on the phone's screen. Mouse, keyboard or controller go to it. Esc, F12 or B goes back.
- **Project sideways** — your character holds the phone sideways, with the program in widescreen.
- **Live Push** — send changes to the running game.

<table>
<tr>
<td width="50%"><img src="docs/pictures/app-maker-menu.jpg" alt="App Maker with a weapons menu"></td>
<td width="50%"><img src="docs/pictures/app-maker-program.jpg" alt="App Maker with Chrome as a phone app"></td>
</tr>
<tr>
<td align="center">Making a menu app</td>
<td align="center">Adding a PC program</td>
</tr>
</table>

Programs that run as administrator and most PC games can't be used on the phone. Only add programs you trust: they run with your normal Windows rights.

### Benchmark

Repeatable camera flights powered by [VIrage](https://github.com/VIrage-bench/VIrage). Compare up to three sets of settings, look back at your runs and share the result as a picture.

<img src="docs/pictures/benchmark.jpg" alt="The Benchmark tab" width="100%">

### Six themes

<img src="docs/pictures/themes.jpg" alt="The six themes of the launcher" width="100%">

### And more

- **Mods** — manage DLL, ASI, VISE and script mods. VOID finds mods in its own folders and the game folder, and leaves them off until you turn them on.
- **Saves** — import existing saves and open the save folder.
- **Console profiles** — Series X or Series S, with resolution, display mode and frame rate cap.
- **Shaders** — prepare them before you play, so there is less stutter.
- **Versions** — update, or pick another public release, inside the launcher.
- **Console** — live log, Copy log and Send log.

## Engines

Choose the engine on the Play page or at the top of **Settings**.

| | Native (default) | Classic |
| --- | --- | --- |
| How it works | Makes a Windows program from your own game files and runs that | Runs the console program and translates its graphics and system calls |
| F10 menu and F9 panel | Yes | Yes |
| Upscaling | DLSS, FSR | DLSS, FSR, DittoSR |
| Frame generation | DLSS (RTX 40 and newer; RTX 20 and 30 with the MFG Unlocker), FSR and MVFG (any card) | DLSS, FSR, MVFG, DittoSR and the MFG options |
| Screen Effects | All | Motion blur |
| Mods | DLL, ASI, VISE and title script mods | DLL, ASI, VISE and title script mods |
| App Maker, PC programs on the phone | Yes | Yes |
| Benchmark | Yes | Yes |

**Native needs** a graphics card with mesh shaders and ray tracing (RTX 20, RX 6000 or newer) and a current driver. Resizable BAR is not needed, but Native is usually faster with it. Running without it is new in 2.0.5 and was about 10% slower in one test.

The first start of Native makes a file of about 1 GB from your game and then warms the shaders for your card. That needs about 7 GB of free space. A bar shows the time left, and **Stop** keeps what is ready. If your PC can't run Native, VOID says why and offers Classic.

NVIDIA developer driver 635.05 breaks Native's picture, so use a regular driver. Only shader model 6.10 in Classic needs 635.05.

Both engines use the same saves. Before Native starts for the first time, VOID copies them to `Documents\VOID\backup-before-2.0`.

## Installation

You need 64-bit Windows 10 or 11, a Direct3D 12 graphics card with a current driver, Microsoft Edge WebView2, an internet connection for the first install and your own game files.

1. Download **VOID.exe** from [Releases](https://github.com/EhRabz/VOID/releases).
2. Put it in a folder you can write to and open it.
3. Select **Install**. VOID downloads the rest of its files once, about 300 MB, and opens again when it is done.
4. Select the folder with your own `game_scarlett_master.exe` and finish the setup.
5. Choose your settings and press **Play**.

**Updating:** click the version number in the top bar. Your settings, saves and shaders stay. If an update was interrupted, close VOID and run `VOID.exe --void-recover`. Private builds from before 1.0.0 need one manual install first.

### Where your files are

| Folder | What is in it |
| --- | --- |
| `Documents\VOID\data` | Saves and player data. The game's saves are in `7952987A\saves` |
| `%LOCALAPPDATA%\VOID` | Engine files, shaders, cache and launcher settings |
| `%LOCALAPPDATA%\VOID\native` | The native engine's program and the file made from your game |
| `%LOCALAPPDATA%\VOID\apps` | Your phone apps |
| `%LOCALAPPDATA%\VOID\logs` | Logs |
| `%LOCALAPPDATA%\VOID\benchmark` | VIrage and your benchmark runs |

## Reporting a problem

Press **Send log** in the **Console** tab. It sends the log of your last session and a short summary to the developer of VOID. Your Windows user name is taken out.

To explain what happened, or if you want an answer, open an [issue](https://github.com/EhRabz/VOID/issues) as well. Issues are public. **Copy log** copies the same log if you want to paste it there, so check it for anything private first.

VOID can also send a report after each session, but only if you allow it. The service that takes the reports is in [`reports-service`](reports-service/README.md).

## Build from source

You need Node.js (22 LTS recommended), pnpm, Rust with the Windows MSVC toolchain, Python 3.10 or newer, and the Visual Studio C++ Build Tools with the Windows SDK.

1. Extract the complete source archive to a short path such as `C:\VOID`. This repository tracks the launcher, the build scripts and the changed engine source. The full archive also has the upstream engine tree and the original runtime.
2. If pnpm is missing, run `npm install -g pnpm`.
3. Close VOID and the game, then run **Build VOID.cmd**.
4. Open the new **VOID.exe**.

| Command | What it does |
| --- | --- |
| `"Build VOID.cmd"` | Builds the launcher and both engines |
| `"Build VOID.cmd" launcher` | Rebuilds the launcher with a matching prepared engine |
| `"Build VOID.cmd" clean` | Rebuilds with a clean workspace cache |
| `"Build VOID.cmd" reuse "PATH"` | Imports a compatible, verified engine build |
| `"Build VOID.cmd" original` | Restores the backed-up original engine |
| `"Build VOID.cmd" shaders` | Rechecks replacement shader inputs |

**Maintainers:** the release tag, version fields and update manifest must match. Upload the packed root `VOID.exe`, not the bare Cargo launcher.

## Status

VOID is experimental. Graphics errors, crashes and hardware that doesn't work are possible, and no setting promises more FPS. What changed in each version is in the [changelog](changelog.md).

## Credits and licensing

- **VOID:** [EhRabz](https://github.com/EhRabz).
- **Native engine:** [Darner](https://git.gtahub.st/TrustNo1/Darner/) by TrustNo1 and its contributors, built on Hustler by CoinTosser (both GPL-3.0-or-later). It also has fixes from Vodka Continued, VODKA, Suspect, PengVIn and WingVIn. See [CREDITS](native/CREDITS.md) and [NOTICE](native/NOTICE.md).
- **Launcher:** Rust, Tauri, TypeScript and Vite.
- **Benchmark tab:** [VIrage](https://github.com/VIrage-bench/VIrage) by The VIrage Team (GPL-3.0-or-later), downloaded from its own release on first use. The tab is modeled on the Benchmark page of VODKA (GPL-3.0).
- **Third-party technologies:** NVIDIA DLSS/Streamline, AMD FidelityFX, [DittoSR by Vancete](https://github.com/Vancete/DittoSR), Microsoft Direct3D 12 and SDL, where applicable.

The repository includes the [GNU GPL v3 license](LICENSE). Third-party components remain subject to their respective licenses and notices. VOID is an independent project and is not affiliated with or endorsed by the game publisher, Microsoft, NVIDIA or AMD.

Use your own lawfully obtained game files. No game files or user saves are distributed with VOID.

<div align="center">

**VOID — BY RABZ**

</div>
