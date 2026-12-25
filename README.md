<!-- VOID 2.0.0: public release series; native updater. -->
<div align="center">

<img src="launcher/public/void.png" alt="VOID" width="340">

# VOID

**Xbox Series X / S native engine, translation layer and launcher for Windows.**

· Developed by [EhRabz](https://github.com/EhRabz)

![Version](https://img.shields.io/badge/version-2.0.0-white?style=flat-square)
![Platform](https://img.shields.io/badge/platform-Windows%20x64-555555?style=flat-square)
![Status](https://img.shields.io/badge/status-experimental-orange?style=flat-square)
![License](https://img.shields.io/badge/license-GPL--3.0-555555?style=flat-square)

[Features](#features) · [Engines](#engines) · [Installation](#installation) · [App Maker](#app-maker) · [Forge](#forge) · [Recall](#recall) · [Scheduling](#scheduling) · [Changelog](changelog.md)

</div>

## What is VOID?

VOID is a standalone Windows launcher with two experimental engines for an Xbox Series X/S game: one runs it as a native Windows program, the other translates the console program while it runs. VOID brings graphics configuration, live in-game settings, GPU profiling and optimization experiments into one interface.

The goal is to improve **native rendering performance, frame consistency and resource efficiency without sacrificing visual quality**. Frame generation is available separately; it is not a substitute for improving native FPS.

VOID remains under active development. Experimental features are evaluated against the stock engine before being considered for regular gameplay.

**Version 1.0.0 begins the public release series.** VOID previously used internal private numbering, progressing through 8.5.9. The switch to 1.0.0 is a numbering reset, not a rollback of the project or its features. Subsequent public versions follow the major.minor.patch format.

## Features

- **Native Windows launcher** — Rust and Tauri, with six visual themes, automatic settings persistence and first-run setup.
- **Series X / Series S profiles** — select the console profile, resolution, display mode and frame-rate cap.
- **Upscaling and frame generation** — DLSS, FSR, DittoSR and supported frame-generation backends, depending on hardware and installed runtimes.
- **F9 performance HUD** — compact and detailed views of native FPS, frame generation, hardware, resolution, shader cache and frame-time graphs.
- **F10 in-game menu** — quick and fullscreen layouts, graphics and performance settings and live control rebinding.
- **App Maker** — create native in-game phone apps with custom home-screen icons, menus, command parameters and live publishing.
- **Control profiles** — keyboard, mouse and controller remapping, configurable keyboard driving and driving camera settings.
- **Mod manager** — manage compatible external mods without bundling a VISE runtime.
- **Save manager** — import existing saves and access the save folder.
- **Release selector** — check for and select verified public releases directly in the launcher.
- **Benchmark** — repeatable camera flights powered by [VIrage](https://github.com/VIrage-bench/VIrage), with variants, run history and a shareable picture.
- **Automated benchmarking** — configurable runs and AFK queues in Forge.
- **Performance controls** — recording workers, GPU detiling, heap preparation and optional engine settings.
- **Forge** — shader experimentation, native benchmarking, GPU timing captures and session analysis.
- **Recall** — texture reuse and residency research, with isolated baseline and adaptive eviction tests.
- **Scheduling** — synchronization and submission diagnostics, fence-query experiments and recording-order tests.
- **Shader cache controls** — full precompile by default, adaptive compilation workers, headless Warm Cache and confirmed Clear Cache.
- **Live console** — default-on auto-scroll, Copy All and saved session logs.

## Engines

Choose the engine on the Play screen or at the top of **Settings**.

| | Native (default) | Classic |
| --- | --- | --- |
| How it works | Makes a Windows program from your own game files and runs that | Runs the console program and translates its graphics and system calls |
| In-game menu and performance panel | F10 and F9 | F10 and F9, the same |
| Upscaling | DLSS, FSR | DLSS, FSR, DittoSR |
| Frame generation | DLSS (RTX 40 and newer; RTX 20 and 30 with the MFG Unlocker), FSR and MVFG (any card) | DLSS, FSR, MVFG, DittoSR and the MFG options |
| Mods | DLL, ASI, VISE and title script mods | DLL, ASI, VISE and title script mods |
| App Maker, PC programs on the phone | Yes | Yes |
| Forge, Recall, Scheduling, Benchmark | No | Yes |

**Native needs** Resizable BAR, a graphics card with mesh shaders and ray tracing (RTX 20, RX 6000 or newer) and a current driver. Its first start makes a file of about 1 GB from your game and then warms the shaders for your card, which needs about 7 GB of free space. A bar shows the time left, and **Stop** keeps what is ready. If your PC can't run it, VOID says why and offers Classic.

NVIDIA developer driver 635.05 breaks the native engine's picture. Use a regular driver for Native; only shader model 6.10 in Classic needs 635.05.

Both engines use the same saves. Before the native engine starts for the first time, VOID copies them to `Documents\VOID\backup-before-2.0`.

## Installation

### Requirements

| Component | Requirement |
| --- | --- |
| Operating system | 64-bit Windows 10 or 11 |
| GPU | Compatible Direct3D 12 GPU; feature availability varies |
| Game | Your own compatible game files |
| Windows dependencies | Microsoft Edge WebView2; compatible graphics driver |
| Developer build tools | Node.js (22 LTS recommended), pnpm, Rust with the Windows MSVC toolchain, Python 3.10+ |
| Developer Windows dependencies | Visual Studio C++ Build Tools with Windows SDK |
| Optional tools | DXC for experimental shader compilation; NVIDIA driver utility for GPU hardware telemetry |

These are software prerequisites, not guaranteed minimum gaming specifications. Internet access is required for initial dependency downloads.

### Single-executable installation

1. Download the verified **VOID.exe** from [GitHub Releases](https://github.com/EhRabz/VOID/releases) when available.
2. Place it in a writable folder and open it.
3. Select **Install**. VOID downloads the rest of its files once, about 300 MB, and opens again when it is done.
4. Select the folder containing your own `game_scarlett_master.exe` and complete first-run setup.
5. Choose your console profile and graphics settings, then press **Play**.

Both engines and the original backup are packed into the executable. The native updater retrieves verified runtime dependencies from the matching repository revision. Consumers do not need Python, Rust or a source checkout for normal installation and updates; optional developer and Forge analysis tools may require Python. Game files are not included.

### Updating an existing installation

Users of the previous private builds must install the first public release manually once, because 1.0.0 resets the version sequence. After that, the launcher checks for newer public releases (1.0.1, 1.1.0 and beyond) and ignores old private release numbering.

Click the version number in the top bar to select a compatible public release. Updates preserve settings, saves and existing caches, download missing or changed files and support interrupted-update recovery. If interrupted, close all VOID instances and run `VOID.exe --void-recover`.

### Build from source

1. Download and extract the complete source archive to a short path such as `C:\VOID`. The public repository tracks the launcher, build scripts and changed engine source; the full source archive includes the required upstream engine tree and original runtime.
2. Install the developer prerequisites above. If pnpm is missing, run `npm install -g pnpm`.
3. Close VOID and the game, then run **Build VOID.cmd** from the project root.
4. Open the generated **VOID.exe**.

The standard build now includes App Maker. No separate test launcher is required. The original runtime is retained for rollback, and the shared Cargo cache refreshes workspace packages when the source directory changes.

| Command | Purpose |
| --- | --- |
| `"Build VOID.cmd"` | Build launcher and prepare both engines |
| `"Build VOID.cmd" launcher` | Rebuild launcher with a matching prepared engine |
| `"Build VOID.cmd" clean` | Rebuild with a clean workspace cache |
| `"Build VOID.cmd" reuse "PATH"` | Import a compatible, verified engine build |
| `"Build VOID.cmd" forge` | Compile optional experimental shader variants |
| `"Build VOID.cmd" original` | Restore the backed-up original engine |
| `"Build VOID.cmd" shaders` | Recheck replacement shader inputs |

**Maintainers:** The public release tag, version fields and update manifest must match. The manifest uses the public release-series marker. Run the Windows build and verify the packed root `VOID.exe` before publishing. Upload the packed executable, not the bare Cargo launcher. The Windows workflow builds a verified artifact; publishing the GitHub release is a separate step.

## App Maker

App Maker integrates user-created apps into the native in-game phone without modifying the game's asset files or requiring a VISE runtime.

- **App editor:** create and manage apps, import custom icons and organize nested menus.
- **Native phone integration:** custom home-screen tiles, phone display and supported command execution.
- **Command browser:** supported commands appear directly in their categories. Unavailable commands are grouped at the bottom under **Not implemented yet**.
- **Parameters:** changes apply to the draft automatically; no separate Apply Parameters button.
- **PC programs:** **Add a PC program** in the **Phone** tab puts a program of your PC on the phone. Its window is drawn on the phone and hidden everywhere else, and mouse, keyboard or controller go to it. Esc, F12 or B goes back. **Project sideways** has your character hold the phone sideways, with the program in widescreen on its screen. Programs that run as administrator and most PC games can't be used this way. Only add programs you trust: they run with your normal Windows rights.
- **Live Push:** publish changes to the running runtime, or save the app locally.

Apps are stored in `%LOCALAPPDATA%\VOID\apps`. Some commands remain unavailable until the relevant native runtime implementation is added. Only supported commands are expected to execute.

## Forge

Forge is VOID's profiling and shader optimization environment. It is designed to identify expensive workloads, evaluate controlled changes and compare results without confusing generated frames with native performance.

- Native FPS captures and workload-matched comparisons.
- Light and full GPU timing modes.
- Independent shadow and foliage shader experiments.
- Shared asset caches with isolated experimental pipeline caches.
- FPS, frame-time, draw-call and CPU preparation graphs.
- NVIDIA GPU temperature, graphics/memory clock, power and utilization monitoring when supported.
- Session reports and CSV exports.

Native benchmark is the default Forge mode and respects saved graphics and performance settings, while excluding external mods. Controlled timing, Recall and Scheduling captures disclose temporary overrides before launch, including eight subrender workers and disabled frame generation, MFG Unlocker and projection fallback. Scheduling also controls Reflex sleep and scheduling policies. Saved settings are preserved. Session logs record requested settings and explicit effective engine environment changes. GPU timestamp profiling introduces overhead, so traced runs should not be directly compared with native runs.

## Recall

Recall investigates unnecessary resource work and opportunities for texture reuse.

The current implementation audits uploads, GPU copies, existing cache hits, misses, evictions and reloads. Adaptive Residency experiments with frequency-, recency- and size-aware texture eviction while preserving existing VRAM limits and resource lifetime rules.

| Mode | Description |
| --- | --- |
| Recall baseline (LRU) | Original texture eviction policy with audit telemetry |
| Recall adaptive residency | Experimental alternative eviction policy |

Adaptive Residency has not demonstrated a reliable improvement in testing. Normal Play retains stock residency. Recall does not currently eliminate GPU copy commands.

## Scheduling

The scheduling subsystem investigates how CPU-recorded work reaches the GPU, including command-list gaps, submission overhead and synchronization.

| Capture mode | Description |
| --- | --- |
| Scheduling baseline | Native baseline with scheduling telemetry |
| Scheduling fence memo | Tests memoization of completed-fence queries |
| Scheduling independent phases | Tests conservative recording-phase ordering |
| Scheduling GPU trace (light) | Captures GPU timing and submission-gap information |
| Scheduling Reflex sleep off | Tests disabling the pre-tick Reflex sleep while retaining its initialization and markers |

## Current version: 2.0.0

2.0.0 adds the native engine, which runs the game as a Windows program, and one loading bar with the time left while shaders are warmed. See the [public changelog](changelog.md) for details.

1.0.5 makes the first install much faster, with one progress bar. It fixes switching back to an older version, and removes shader folders and an experimental renderer that normal Play never used.

1.0.4 brings a new launcher design, a shader model setting (Automatic or 6.6 to 6.10) and a Forge test that runs with your own Play settings. On NVIDIA, shader model 6.10 needs developer driver 635.05; without it, Automatic uses the next model down.

1.0.3 puts programs from your PC on the in-game phone, adds NVIDIA Reflex modes to the launcher and F10, and extends the AFK benchmark queue.

1.0.2 changes how App Maker shares phone text with VISF, adds per-context mouse sensitivity in F10 and introduces paired async tests in the AFK queue.

1.0.1 expands App Maker and improves native runtime actions:

- Searchable vehicle, NPC, weapon and inventory catalogs, with native spawn and inventory commands.
- Updated native waypoint and marker teleportation with terrain-height and streaming recovery.
- Expanded player and nearby NPC wardrobe actions, and improved noclip flight and phone-menu rendering.
- Preserves the 1.0.0 release foundation and existing features.

The first public version brought together the private development work through 8.5.9:

- Unified App Maker, phone icons, native display, supported commands and standard launch integration.
- Improved command navigation and automatic draft parameter editing.
- Renderer and shader optimization research through VOID 7.x, including native ray-tracing and mesh-shader work.
- Six launcher themes, quick/fullscreen F10, configurable control profiles, save and mod management and Forge benchmarking.
- Build-cache relocation fixes, bundled libdeflate resolution and a cleaned source distribution.
- Public release numbering, version validation and native updater compatibility.

The focus remains on native performance and visual correctness. Experimental options do not guarantee performance gains, and the eight-worker async-compute path remains disabled in normal operation. See the [cumulative changelog](changelog.md) for implementation details and private development history.

## Runtime storage

| Location | Contents |
| --- | --- |
| `%LOCALAPPDATA%\VOID` | Runtime binaries, shaders, cache, launcher settings and WebView data |
| `%LOCALAPPDATA%\VOID\native` | The native engine's program and the file made from your game |
| `%LOCALAPPDATA%\VOID\apps` | App Maker apps and registry |
| `%LOCALAPPDATA%\VOID\logs` | Normal gameplay logs |
| `%LOCALAPPDATA%\VOID\forge\logs` | Forge capture logs |
| `%LOCALAPPDATA%\VOID\forge\virage` | VIrage and the runs of the Benchmark tab |
| `Documents\VOID\data` | Saves and player data (including redirected Documents) |

**Save location:** All saved games and player data are stored in your Windows Documents folder under `Documents\VOID\data`, not in the launcher folder or LocalAppData. For the current game, saves are located under `Documents\VOID\data\7952987A\saves`. You can open the folder directly from the launcher's **Files** tab.

`VOID.exe` remains wherever you put it and is replaced in place by the updater. Existing saves take priority; old data is not deleted by the normal migration. Developer source and build files remain in the checkout.

## Benchmarking and bug reports

For meaningful comparisons, use the same console profile, resolution, upscaler, save, route and capture mode. Test cold startup separately with Clear Cache, then repeat with a populated cache for steady-state benchmarks. Keep frame generation disabled for native comparisons and repeat tests when possible.

Logs are saved under `%LOCALAPPDATA%\VOID\logs` during normal gameplay and `%LOCALAPPDATA%\VOID\forge\logs` during Forge captures. Settings are stored in `%LOCALAPPDATA%\VOID\launcher\launch.ini`. Hardware telemetry is local; NVIDIA sampling may be unavailable on unsupported systems.

When opening an [issue](https://github.com/EhRabz/VOID/issues), include your VOID version, CPU, GPU, RAM, driver version, graphics settings, reproduction steps and relevant logs. Review logs for personal paths or other private information before sharing them.

## Project status

VOID 2.0.0 continues public versioning while both engines remain experimental development projects. Rendering issues, instability and hardware-specific incompatibilities are possible. Performance gains are not guaranteed.

The source package has passed local source, version, cache, packaging and App Maker checks. A final Windows build and gameplay regression test are still required before distributing the compiled public executable.

For the complete version history, including test results and limitations, see the [cumulative changelog](changelog.md).

## Credits and licensing

- **VOID:** [EhRabz](https://github.com/EhRabz).
- **Native engine:** [Darner](https://git.gtahub.st/TrustNo1/Darner/) by TrustNo1 and its contributors, built on Hustler by CoinTosser (both GPL-3.0-or-later). See [CREDITS](native/CREDITS.md) and [NOTICE](native/NOTICE.md).
- **Launcher:** Rust, Tauri, TypeScript and Vite.
- **Benchmark tab:** [VIrage](https://github.com/VIrage-bench/VIrage) by The VIrage Team (GPL-3.0-or-later), downloaded from its own release on first use. The tab is modeled on the Benchmark page of VODKA (GPL-3.0).
- **Third-party technologies:** NVIDIA DLSS/Streamline, AMD FidelityFX, [DittoSR by Vancete](https://github.com/Vancete/DittoSR), Microsoft Direct3D 12 and SDL, where applicable.

The repository includes the [GNU GPL v3 license](LICENSE). Third-party components remain subject to their respective licenses and notices. VOID is an independent project and is not affiliated with or endorsed by the game publisher, Microsoft, NVIDIA or AMD.

Use your own lawfully obtained game files. No game assets or user saves are distributed with VOID.

---

<div align="center">

**VOID — BY RABZ**


</div>
