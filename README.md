<!-- VOID 1.0.4: private AFK benchmark test; not published. -->
<div align="center">

<img src="launcher/public/void.png" alt="VOID" width="340">

# VOID

### 1.0.4 · New launcher, shader models, Play settings test

- **New launcher design** with a large Play button, the version number in the top bar and quick settings on the Play
  screen. Click the version number to check for updates or install a different release.
- **Phone** is the new place for App Maker. **Files** holds the game folder, saves, shader cache and shader heap.
- **Controls** shows the controller picture. Click the action beside a button to change it.
- **Shader model** has Automatic and 6.6 to 6.10. Automatic is the default. It uses 6.10 only when the driver
  passes the 6.10 check. On NVIDIA that needs developer driver 635.05. Otherwise it uses the next one down.
- **Forge → Play settings** runs with the same settings, mods and shader model as Play.
- The NVIDIA shader heap shows a check mark and its size when it is 2048 MB or more.

### 1.0.3 · PC programs on the phone

App Maker can put an `.exe` from your PC on the in-game phone. Open the **Phone** tab, choose **Add a PC program**, pick the
program, then **Live Push**. Open the app on the phone: the program starts and its window is drawn on the
phone itself. It shows nowhere else: no window on any monitor, no taskbar button, not in Alt+Tab.

- Mouse and keyboard go to the program. Esc or F12 goes back to the phone.
- Controller: left stick moves the pointer, A clicks, X right-clicks, Y is Enter, right stick scrolls, B goes back.
- A window can still flash for a moment as it opens.
- When the game ends, windows opened for the phone are closed. If a program asks about unsaved work, it becomes visible.
- A window you already had open goes back to where it was when you leave the app on the phone.
- Most PC games and programs that run as administrator can't be used this way.

### 1.0.3 · Shader constants log (Forge)

The first step towards shaders specialized while the game runs: a copy of a shader with its settings locked in
and the code they switch off removed. This version only measures whether there is enough to remove. It does not
raise the frame rate or change the picture.

Open Forge → **GPU passes + constants (1 run)**, then start the queue. Besides the V81 lines the
run's `.log` file holds:

- `VOID103_TOTAL`: frames sampled, programs and places seen. One frame in 60 is sampled, so the run may stutter.
- `VOID103_SPEC`: a program, its stage and where its constants are named (`t` table view, `v` root view, `c` root
  constants), then the values each dword held since the last line: hexadecimal, up to three with `|` between them,
  `-` where there were more, `text*n` for n dwords alike. `sets` counts different contents of the whole view.

`card` samples were in memory shaders write and are not kept. Constants a shader picks from the view heap by an
index it computes are not seen. Normal Play takes none of these samples.

### 1.0.2 · V81 full GPU pass log

Earlier timing logs named only the forty heaviest kinds of GPU work. About 12 ms of a 31 ms frame was below that
cut. V77 now logs all of them. It measures; it does not raise the frame rate.

Open Forge → **GPU passes + constants (1 run)**, then start the queue. The run's `.log` file holds:

- `VOID81_TOTAL`: frames, kinds of work and the queue's time, every third report.
- `VOID81_PASSES`: every kind with its ms a frame, stretches (`n`), draws and dispatches (`calls`), barrier calls
  that hold later work back (`waits`), thread groups of direct dispatches and the program's own name.
- `VOID81_ORDER`: one frame in the order the card ran it, as `number:ticks:calls:waits`.

The timestamps show when each pass ended, not how long the card stood still inside it. The timing itself costs time.

### V80 separate tile mapping queue

Ray tracing and streamed geometry use reserved buffers whose memory is mapped as it is needed. Each mapping
call made the graphics queue stand idle. In a synthetic test on an RTX 3080 Ti, 32 calls cost about 2.4 ms
on the graphics queue and about 0.01 ms from a queue of their own. The game's gain is not measured yet.

Open Forge → **V80 tiles** (V80C, V80, V80, V80C). V80C keeps the mappings on the graphics queue.
V80 moves them. Both use the T profile, eight workers and async off. Compare `v80_tile_pairs` in `report.json`;
`runs[].measurement.v80.calls_per_frame` says how many mapping calls the scene made. The image must not change.

For Play it is off by default: Settings → Performance → **Separate tile mapping queue** (`LARP_TILE_QUEUE=1`).
It applies to native Windows with an NVIDIA card only.

### 1.0.2 · V79 NVIDIA shader scheduling experiment

Extract into a fresh folder. Run `Build VOID.cmd clean` on Windows to rebuild the bundled baseline binaries.
Open Forge. Use **V79 quick** first, then repeat it with warm caches. Frame generation is off.
All V79 tests use eight workers, title async off, the T rendering profile and the original upload fences.

| Button | Queue | Purpose |
|---|---|---|
| V79 quick (default) | V79C, V79 | Compare the unchanged compiler against both passes |
| Breakdown | V79C, V79L, V79R, V79 | Isolate earlier buffer reads and shorter integer live ranges |
| V79 full | Breakdown, then reverse | Check run order and repeatability |

Each variant has a separate translated shader directory and pipeline cache. First launches can take longer
and use more disk space. Shader source changes also change the normal translation cache key once.
Use **Open Benchmarks** to find `report.json`. Compare `v79_shader_pairs` and check
`runs[].measurement.v79`. The counts include repeated reads of cached shaders. `loads` counts
earlier read instructions, `values` counts delayed single-use integer results and `slots` sums
their move distances in shader instructions. Actual GPU register allocation depends on the driver.
Missing evidence, unexpected worker settings or an unsupported adapter disqualify a run.
Check for graphical differences and retain both logs. This is a private source experiment.

### 1.0.2 · V78 private upload-fence experiment

Extract into a new folder and run `Build VOID.cmd clean` on Windows before testing.
The packaged binaries predate the experiment. Normal Play keeps the original queue settings.

Open Forge. Each V78 button replaces the current queue.

| Button | Runs | Question |
|---|---|---|
| Quick V78 | V78C, V78 | Does the split activate with five workers and async on? |
| V78 full | A, B, V78C, V78, V78, V78C, V78D, V78B | Compare both orders, then check split cost with eight workers. |
| GPU timing | V78P, V78Q | Compare calibrated graphics and compute timestamps. Excluded from FPS rankings. |

A/B keep the original five-worker async on/off controls. Every V78 leg delays mip publication until submission.
V78C and V78P use a combined batch. V78 and V78Q separate uploads if a compute submission occurred
in the current frame or previous four frames. V78D and V78B both disable title async with eight
workers. V78D combines uploads and V78B forces a separate signal even without compute.

Use **Open Benchmarks** and inspect `report.json`. Positive `gain_pct` under `v78_fence_pairs`
means the split had a higher median FPS. Review `runs[].measurement.v78` for phase counts,
queue wait estimates and split activity. A missing pair can indicate inactive phases or missing data.
Queue wait and eligibility values are fence-based estimates per frame. Only P/Q includes GPU timing.
The overlap estimate measures the intersection of timestamped graphics and compute list spans.
It excludes uninstrumented work and can miss overlap across reporting boundaries. Compute queue
busy percentage estimates timed list occupancy, not GPU core utilization. Keep the logs for each run.

### 1.0.2 · App Maker and VISF compatibility test

Extract the entire source ZIP into a fresh folder on Windows and run `Build VOID.cmd clean`.
The bundled binaries are from the ForgePairs base. The change takes effect after compilation.
Use your existing VISF installation. This archive adds no plugin binaries.

With managed title plugins, VOID installs its phone text lookup after plugin initialization.
Check the VOID log for `chained text lookup after title plugins` followed by
`native home-screen title hooks installed` when another plugin owns the lookup.
In VISF, check that the pause entries warning about differing text lookup bytes is gone.
Open the VISF pause menu, then focus two different App Maker tiles and verify their labels,
icons and actions. Check stock labels after leaving each tile. Repeat without VISF.
Unknown jumps leave the plugin in place and disable custom banner names for that session.


**Xbox Series X / S translation-layer launcher and performance development project for Windows.**

· Developed by [EhRabz](https://github.com/EhRabz)

![Version](https://img.shields.io/badge/version-1.0.4-white?style=flat-square)
![Platform](https://img.shields.io/badge/platform-Windows%20x64-555555?style=flat-square)
![Status](https://img.shields.io/badge/status-experimental-orange?style=flat-square)
![License](https://img.shields.io/badge/license-GPL--3.0-555555?style=flat-square)

[Features](#features) · [Installation](#installation) · [App Maker](#app-maker) · [Forge](#forge) · [Recall](#recall) · [Scheduling](#scheduling) · [Changelog](changelog.md)

</div>

## Mouse sensitivity

In-game, open F10 > Controls (choose Fullscreen F10 if Quick F10 is active). On foot, Driving, Aircraft, and Puzzles each have their own Mouse Sensitivity slider with Classic PC, Standard, and Custom. VOID switches between them automatically. Puzzle sensitivity applies when using the puzzle mouse bindings. The bracket keys no longer change sensitivity. Driving camera auto-recenter defaults to On; saved choices are preserved.

## What is VOID?

VOID is a standalone Windows launcher and experimental Xbox Series X/S translation layer. It brings graphics configuration, live in-game settings, GPU profiling and optimization experiments into one interface.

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
- **Automated benchmarking** — configurable runs and AFK queues in Forge.
- **Performance controls** — recording workers, GPU detiling, heap preparation and optional engine settings.
- **Forge** — shader experimentation, native benchmarking, GPU timing captures and session analysis.
- **Recall** — texture reuse and residency research, with isolated baseline and adaptive eviction tests.
- **Scheduling** — synchronization and submission diagnostics, fence-query experiments and recording-order tests.
- **Shader cache controls** — full precompile by default, adaptive compilation workers, headless Warm Cache and confirmed Clear Cache.
- **Live console** — default-on auto-scroll, Copy All and saved session logs.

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
3. Select **Install runtime** if prompted.
4. Select the folder containing your own `game_scarlett_master.exe` and complete first-run setup.
5. Choose your console profile and graphics settings, then press **Play**.

The patched engine and original backup are packed into the executable. The native updater retrieves verified runtime dependencies from the matching repository revision. Consumers do not need Python, Rust or a source checkout for normal installation and updates; optional developer and Forge analysis tools may require Python. Game files are not included.

### Updating an existing installation

Users of the previous private builds must install the first public release manually once, because 1.0.0 resets the version sequence. After that, the launcher checks for newer public releases (1.0.1, 1.1.0 and beyond) and ignores old private release numbering.

Click the version at the bottom left to select a compatible public release. Updates preserve settings, saves and existing caches, download missing or changed files and support interrupted-update recovery. If interrupted, close all VOID instances and run `VOID.exe --void-recover`.

### Build from source

1. Download and extract the complete source archive. The public repository tracks the launcher, build scripts and changed engine source; the full source archive includes the required upstream engine tree and original runtime.
2. Install the developer prerequisites above. If pnpm is missing, run `npm install -g pnpm`.
3. Close VOID and the game, then run **Build VOID.cmd** from the project root.
4. Open the generated **VOID.exe**.

The standard build now includes App Maker. No separate test launcher is required. The original runtime is retained for rollback, and the shared Cargo cache refreshes workspace packages when the source directory changes.

| Command | Purpose |
| --- | --- |
| `"Build VOID.cmd"` | Build launcher and prepare the engine |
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
- **PC programs:** **Add a PC program** puts a program of your PC on the phone. Its window is drawn on the phone and hidden everywhere else, and mouse, keyboard or controller go to it. Esc, F12 or B goes back. Programs that run as administrator and most PC games can't be used this way. Only add programs you trust: they run with your normal Windows rights.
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

## Current test version: 1.0.4

V77 keeps compiled pipelines in `%LOCALAPPDATA%\VOID\forge\pipelines\void77` by shader model. The first run can take longer while pipelines compile. Translated shaders and decoded assets stay shared.

Private V77 profiles draws with six color targets and depth. Build with `Build VOID.cmd`, then run V77 once in the AFK queue. Each phase records the total GPU time and the twelve heaviest groups in the log and report.json under gpu_timing.reports. Search for `VOID77 MRT6`. Each rt entry gives the DXGI format number, hexadecimal color write mask and blend flag in slot order. Timings cover draw groups and can include adjacent GPU work. Play and the V75 and V76 shadow tests remain unchanged.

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
| `%LOCALAPPDATA%\VOID\apps` | App Maker apps and registry |
| `%LOCALAPPDATA%\VOID\logs` | Normal gameplay logs |
| `%LOCALAPPDATA%\VOID\forge\logs` | Forge capture logs |
| `Documents\VOID\data` | Saves and player data (including redirected Documents) |

**Save location:** All saved games and player data are stored in your Windows Documents folder under `Documents\VOID\data`, not in the launcher folder or LocalAppData. For the current game, saves are located under `Documents\VOID\data\7952987A\saves`. You can open the folder directly from VOID's Save Manager.

`VOID.exe` remains wherever you put it and is replaced in place by the updater. Existing saves take priority; old data is not deleted by the normal migration. Developer source and build files remain in the checkout.

## Benchmarking and bug reports

For meaningful comparisons, use the same console profile, resolution, upscaler, save, route and capture mode. Test cold startup separately with Clear Cache, then repeat with a populated cache for steady-state benchmarks. Keep frame generation disabled for native comparisons and repeat tests when possible.

Logs are saved under `%LOCALAPPDATA%\VOID\logs` during normal gameplay and `%LOCALAPPDATA%\VOID\forge\logs` during Forge captures. Settings are stored in `%LOCALAPPDATA%\VOID\launcher\launch.ini`. Hardware telemetry is local; NVIDIA sampling may be unavailable on unsupported systems.

When opening an [issue](https://github.com/EhRabz/VOID/issues), include your VOID version, CPU, GPU, RAM, driver version, graphics settings, reproduction steps and relevant logs. Review logs for personal paths or other private information before sharing them.

## Project status

VOID 1.0.4 is a private test build in the public version sequence while the translation layer remains an experimental development project. Rendering issues, instability and hardware-specific incompatibilities are possible. Performance gains are not guaranteed.

The source package has passed local source, version, cache, packaging and App Maker checks. A final Windows build and gameplay regression test are still required before distributing the compiled public executable.

For the complete version history, including test results and limitations, see the [cumulative changelog](changelog.md).

## Credits and licensing

- **VOID:** [EhRabz](https://github.com/EhRabz).
- **Launcher:** Rust, Tauri, TypeScript and Vite.
- **Third-party technologies:** NVIDIA DLSS/Streamline, AMD FidelityFX, [DittoSR by Vancete](https://github.com/Vancete/DittoSR), Microsoft Direct3D 12 and SDL, where applicable.

The repository includes the [GNU GPL v3 license](LICENSE). Third-party components remain subject to their respective licenses and notices. VOID is an independent project and is not affiliated with or endorsed by the game publisher, Microsoft, NVIDIA or AMD.

Use your own lawfully obtained game files. No game assets or user saves are distributed with VOID.

---

<div align="center">

**VOID — BY RABZ**


</div>
