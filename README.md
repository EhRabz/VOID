<!-- VOID 4.0.0 experimental async lab distribution: native updater, no Python required for installation. -->
<div align="center">

<img src="launcher/public/void-3.5.2.png" alt="VOID" width="340">

# VOID

**Xbox Series X / S translation-layer launcher and performance development project for Windows.**

· Developed by [EhRabz](https://github.com/EhRabz)

![Version](https://img.shields.io/badge/version-4.0.0-white?style=flat-square)
![Platform](https://img.shields.io/badge/platform-Windows%20x64-555555?style=flat-square)
![Status](https://img.shields.io/badge/status-experimental-orange?style=flat-square)
![License](https://img.shields.io/badge/license-GPL--3.0-555555?style=flat-square)

[Features](#features) · [Installation](#installation) · [Forge](#forge) · [Recall](#recall) · [Scheduling](#scheduling) · [Changelog](changelog.md)

</div>

## What is VOID?

VOID is a standalone Windows launcher and experimental Xbox Series X/S translation layer. It brings graphics configuration, live in-game settings, GPU profiling and optimization experiments into one interface.

The goal is to improve **native rendering performance, frame consistency and resource efficiency without sacrificing visual quality**. Frame generation is available separately; it is not a substitute for improving native FPS.

VOID is under active development. Experimental features are evaluated against the stock engine before being considered for regular gameplay. I use a #.#.# version number where #1 is a major build change, #2 is an optimization , and #3 is small fixes / additions ( usually UI )

## Features

- **Native Windows launcher** — Rust and Tauri, with six visual themes, automatic settings persistence and first-run setup.
- **Series X / Series S profiles** — select the console profile, resolution, display mode and frame-rate cap.
- **Upscaling and frame generation** — DLSS, FSR, DittoSR and supported frame-generation backends, depending on hardware and installed runtimes.
- **F10 in-game menu** — adjust supported live upscaling and frame-generation settings without restarting.
- **Performance controls** — recording workers, GPU detiling, heap preparation and optional engine settings.
- **Forge** — shader experimentation, native benchmarking, GPU timing captures and session analysis.
- **Recall** — texture reuse and residency research, with isolated baseline and adaptive eviction tests.
- **Scheduling** — synchronization and submission diagnostics, fence-query experiments and recording-order tests.
- **Shader cache controls** — full precompile by default, adaptive compilation workers, headless Warm Cache and confirmed Clear Cache.
- **Live console** — default-on auto-scroll, Copy All and saved session logs.
- **Save import** — import existing saves without modifying the source files.

## Installation

### Requirements

| Component | Requirement |
| --- | --- |
| Operating system | 64-bit Windows 10 or 11 |
| GPU | Compatible Direct3D 12 GPU; feature availability varies |
| Game | Your own compatible game files |
| Build tools | Node.js (22 LTS recommended), pnpm, stable Rust with the Windows MSVC toolchain, Python 3.10+ |
| Windows dependencies | Visual Studio C++ Build Tools with Windows SDK, Microsoft Edge WebView2 |
| Optional tools | DXC for experimental shader compilation; NVIDIA driver utility for GPU hardware telemetry |

An internet connection is required for the initial build to obtain dependencies and the pinned upstream source. These are development prerequisites, not guaranteed minimum gaming specifications.

### Build and launch

1. Clone the repository, or download and extract the complete repository ZIP.

   ```powershell
   git clone https://github.com/EhRabz/VOID.git
   cd VOID
   ```

2. Install the build prerequisites. If pnpm is not installed, run `npm install -g pnpm`.
3. Run **Build VOID.cmd** from the project root and allow the build to finish.
4. Open the generated **VOID.exe**.
5. Select the folder containing your own `game_scarlett_master.exe` and complete first-run setup.
6. Choose your console profile and graphics settings, then press **Play**.

The normal build compiles the launcher and prepares the patched engine. The original runtime is retained for rollback. Game files are not included in this repository.

### Updating an existing installation

The native launcher checks GitHub Releases on startup. Download the compiled `VOID.exe` from Releases for a consumer installation. The patched engine and original backup are packed into the executable; verified runtime dependencies are retrieved from the matching repository revision. Updates retain user settings, saves and existing VOID caches, download only missing or changed files, and support interrupted-update recovery. No Python, Rust, source checkout or compilation is required for consumers.

**Maintainers:** Push matching source, runtime dependencies and version fields to `main`. The [Windows release workflow](https://github.com/EhRabz/VOID/actions/workflows/windows-release.yml) compiles the engine and launcher on Windows, tests and packages the root `VOID.exe`, then publishes the matching numbered release if it does not already exist. Failed builds never publish a release; existing releases are not overwritten. Manual builds remain supported. Do not publish the bare Cargo launcher executable.

Older Python-updater installations may need to download the new executable manually once. The commands below are for developers, not regular updates.

| Command | Purpose |
| --- | --- |
| `"Build VOID.cmd"` | Build launcher and prepare the engine |
| `"Build VOID.cmd" launcher` | Rebuild only the launcher for an already prepared installation |
| `"Build VOID.cmd" reuse "PATH"` | Import a compatible, verified engine build |
| `"Build VOID.cmd" forge` | Compile optional experimental shader variants |
| `"Build VOID.cmd" original` | Restore the backed-up original engine |

The experimental shader build is not needed for ordinary gameplay, Recall or scheduling captures.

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

### Current version: 4.0.0 (experimental branch)

The 4.0 async lab adds three controlled Forge modes with title instruction validation; no expanded async context support yet. Version 3.5.9 adds automated Windows builds and release publishing through GitHub Actions. Version 3.5.8 fixes F9 GPU reporting with a pre-mod DXGI adapter snapshot. Version 3.5.7 adds optional Discord Rich Presence for gameplay sessions. Version 3.5.6 adds driving camera auto-recenter and adjustable idle delay in both control menus. Version 3.5.5 exposes Keyboard Driving in the launcher and F10; restart the game to apply. Selecting Classic PC enables keyboard driving. Version 3.5.4 replaces control connector lines with adjacent key badges in every profile and gameplay context. Version 3.5.3 adds control profiles, contextual keyboard and mouse callouts, and four additional menu bindings. Windows runtime validation is pending. Version 3.5.2 introduces a GitHub release picker and the F10 Controls tab for live gameplay key rebinding. Version 3.5.1 fixes F9 hardware label overlap and F10 settings synchronization, exposes DittoSR in F10, and prepares its runtime before gameplay for supported live switching. MFG Unlocker changes require restart; controlled Forge captures remain locked. Version 3.5.0 adds DittoSR 0.7.1 as a built-in upscaler with automatic dependency installation and verification on launch. Forge Native now respects saved graphics and performance settings, including Reflex pre-tick sleep. Controlled captures disclose their temporary overrides. Full precompile remains the default, with optional demand-first startup, adaptive shader workers, Warm Cache and Clear Cache. Experimental SM 6.10 remains available; SM 6.6 is the default. Windows validation of the new DittoSR integration is pending.

Eight-worker async compute remains disabled because the title's original context-tracking capacity is insufficient. Full command-list consolidation and dependency-aware GPU parallelization are still development goals, not completed features.

## Benchmarking and bug reports

For meaningful comparisons, use the same console profile, resolution, upscaler, save, route and capture mode. Test cold startup separately with Clear Cache, then repeat with a populated cache for steady-state benchmarks. Keep frame generation disabled for native comparisons and repeat tests when possible.

Logs are saved under `%LOCALAPPDATA%\VOID\logs` during normal gameplay and `%LOCALAPPDATA%\VOID\forge\logs` during Forge captures. Settings are stored in `%LOCALAPPDATA%\VOID\launcher\launch.ini`. Hardware telemetry is local; NVIDIA sampling may be unavailable on unsupported systems.

When opening an [issue](https://github.com/EhRabz/VOID/issues), include your VOID version, CPU, GPU, RAM, driver version, graphics settings, reproduction steps and relevant logs. Review logs for personal paths or other private information before sharing them.

## Project status

VOID is an experimental development project. Builds may exhibit rendering issues, instability or hardware-specific incompatibilities. Performance gains are not guaranteed, and experimental optimization results are not promoted automatically.

For the complete version history, including internal changes, testing results and known limitations, see the [cumulative changelog](changelog.md).

## Credits and licensing

- **VOID:** [EhRabz](https://github.com/EhRabz).
- **Launcher:** Rust, Tauri, TypeScript and Vite.
- **Third-party technologies:** NVIDIA DLSS/Streamline, AMD FidelityFX, [DittoSR by Vancete](https://github.com/Vancete/DittoSR), Microsoft Direct3D 12 and SDL, where applicable.

The repository includes the [GNU GPL v3 license](LICENSE). Third-party components remain subject to their respective licenses and notices. VOID is an independent project and is not affiliated with or endorsed by the game publisher, Microsoft, NVIDIA or AMD.

Use your own lawfully obtained game files. No game assets or user saves are distributed with VOID.

---

<div align="center">

**VOID — BY RABZ**

Built to push the translation layer further.

</div>

### Single-executable installation (3.3.5+)

Download **VOID.exe** from GitHub Releases into a writable folder and open it. Select **Install runtime** on first run. The native updater checks the stable release and downloads verified DLLs, shaders and other runtime dependencies. The compiled patched engine and original backup are packed into VOID.exe by the developer build; end users do not need Python, Rust, update.json or a source checkout to install or update. The game itself is not included. Optional developer/Forge analysis scripts may still require Python.

For maintainers: GitHub Actions builds and publishes new versions from `main`. For a manual fallback, run the normal `Build VOID.cmd` and upload only the resulting root VOID.exe to a matching stable release tag. Do not upload the bare Cargo executable. If interrupted, close all VOID instances and run `VOID.exe --void-recover`. Native update progress is logged in `.void-update/last-update.log`.

### Runtime storage (3.3.5)

All launcher-generated runtime folders live under `%LOCALAPPDATA%\VOID`: engine/DLLs/shaders, cache, launcher settings and WebView data, Forge data, logs, and update staging/recovery. `VOID.exe` remains wherever you put it and is replaced in place by the updater. Save and player data live in the Windows Documents known folder under `VOID/data` (including redirected Documents). Existing adjacent user data is copied once without replacing existing files; originals and previous upstream shader caches are left intact. Developer source/build trees remain in the checkout. A new runtime installation is required before playing if the matching engine is not yet installed locally.

Existing Documents saves take priority. When Documents data is empty, the launcher copies legacy data from LocalAppData first, then from a recognized older installation if needed. Old saves are never deleted; use Import saves to select another source.

### 3.3.6 compiler and cache options

- Normal build: upstream Thin LTO. `Build VOID.cmd dist`: upstream Fat LTO / one codegen unit. `Build VOID.cmd fast`: no cross-crate LTO for build-time comparison. These are experimental profiles; benchmark before distribution.
- `Build VOID.cmd shaders`: recheck DXC and replacement shader build inputs. Content-addressed build cache is stored in `%LOCALAPPDATA%\VOID\build-shader-cache`, independent of Cargo clean. Worker settings remain upstream (override with LARP_DXC_JOBS).
- Set DXC or DXC_6_10 to the path of a working compiler. SM 6.10 detection uses an actual compile probe; unavailable compilers retain the existing fallback and emit one warning.
- Only VOID's own runtime cache is used. The launcher does not inspect or migrate legacy shader caches; upstream translator and driver cache validation remains intact. F9 displays shader cache hits/misses. Developer build statistics: `setup/engine-build/shader-build-report.json`.
- Developer replacement shader outputs are still separate from the repo's published runtime shader set. A compatible compiler and Windows benchmark are required to validate newer variants before shipping them.

### Cold-start pipeline changes (3.3.6)

Normal Play defaults to full precompile. Existing explicit startup settings are preserved. Optional demand-first mode uses: no whole-queue menu/phase hold, bounded speculative admissions (256 graphics / 1024 total for compute admission), urgent first-use work prioritized, watchdog-fed required draw/dispatch waits preserved. Previously discovered pipelines are not eagerly replayed in this mode. Workers park and resume under graduated physical/commit memory limits; the initial automatic ceiling is six on 16 GB and twelve on 32 GB (CPU count may lower it). In-play background limits still apply. These defaults are provisional until Windows benchmarks pass. Cold traversal can stutter as new pipelines are encountered.

Play has **Warm Cache** (headless shader scan and recorded pipeline recipes, without opening the game; cannot predict undiscovered world pipelines) and **Clear Cache** (runtime cache only; preserves saves, settings, developer cache and isolated Forge variants). Performance settings expose automatic/manual worker ceilings and demand-first/full startup. F9 and session logs show active workers, caps, remaining jobs, throughput, physical/commit headroom and cache hits/misses.

- Launcher responsiveness fix: Play, Warm Cache and Clear Cache run blocking disk operations off the UI thread. No runtime cache is deleted automatically.

### 3.3.7 — Console and clean startup

Console auto-scroll is enabled by default and can be switched off while reading older output. Copy All copies every log line received since launcher start or the last Console Clear, including lines beyond the 8,000-row display window. Console Clear affects only the in-memory console, not saved logs. Automatic legacy shader cache migration is removed; existing VOID caches are retained and fresh installs start empty. Save/settings migration and explicit save import are unchanged.

### Experimental Shader Model 6.10 (3.4.0)

Settings → Graphics → Shader model: choose SM 6.10 to install and check automatically, or use Install / Check to retry (Play also checks). VOID downloads Microsoft's Agility SDK 1.621.0 and DXC 1.10.2611 into its own LocalAppData directory; existing SDK 620 remains untouched. It verifies the SDK DLL's Microsoft Authenticode signature, the DXC archive's pinned SHA-256, a real compiler probe, selected adapter shader-model support and usable existing SM 6.10 replacements. Experimental pipeline cache is separate. No driver is installed automatically. See [Microsoft's hardware/driver table](https://devblogs.microsoft.com/directx/agility-sdk-1-621-retail-and-shader-model-6-10/). This first implementation uses the existing triangle-position shader variants, not new LinAlg/shared-memory/PSDB rewrites. Windows testing is required.

### DittoSR upscaling (3.5.0)

Select **Settings → Graphics → Upscaler → DittoSR**, then press Play (or start a Forge capture). VOID automatically obtains the pinned [official DittoSR 0.7.1 release](https://github.com/Vancete/DittoSR/releases/tag/v0.7.1) before the first gameplay launch, verifies the archive size and SHA-256 and checks the x64 DLL. The runtime is isolated under `%LOCALAPPDATA%\\VOID\\bin\\dittosr-0.7.1`; the verified archive is cached under `tools`. Subsequent launches reuse the verified package and repair a mismatched runtime DLL. No external installer is executed, and no game files are changed. An internet connection is required if the verified archive is missing. Installation errors cancel launch rather than silently proceeding with missing dependencies.

DittoSR upscaling is separate from the frame generator selector. For native FPS comparisons, disable frame generation and use the same resolution, upscaling mode, save and route as the DLSS or FSR baseline. Performance and visual-quality gains are not yet established; Windows runtime validation is pending.

### Release selector and controls (3.5.2)

Click the version at the bottom left of the launcher, beside Check Updates to select a published stable GitHub release. Compatible packed releases (3.3.5+) must have a verified VOID.exe asset. The updater validates the selected tag's manifest and uses the existing transactional install/rollback. Older releases without a packed engine are listed but disabled. Older launchers may not have the selector; use their normal update button to return to the latest version. Settings and saves remain in their existing locations; older versions may not understand newer options.

Open **F10 → Controls** to view and rebind the engine's 40 gameplay keyboard/mouse bindings. Choose a row, press Enter or click its control, release the initiating input, then press a keyboard key or Mouse3/4/5. Escape cancels; Delete clears. Individual and tab reset restore default bindings. Changes are applied live and stored in `%LOCALAPPDATA%\\VOID\\controls.ini`. Shared keys may be intentional across gameplay contexts. F9 and F10 remain fixed menu shortcuts. The launcher **Controls** tab edits the same bindings file while the game is stopped; changes apply on the next launch. Launcher **Settings → Game → Reset controls** backs up the file and restores defaults on next launch. Windows validation is pending.


### 4.0 async lab (experimental branch)

Use Forge with Stock shaders: Lab A (5 workers, async on), Lab B (5 workers, async off), Lab C (8 workers, async off). All use saved graphics, no frame generation/MFG, LPT off, Reflex sleep on and native timing. Match save, route and cache state; back up saves first. Known title startup instructions must match the requested mode or launch fails. These are verified startup instructions, not proof of actual GPU overlap or performance. Expanded worker async is deliberately prohibited pending a complete context and texture-state layout audit. Main remains 3.5.9.


### Testing unpublished versions

Run `Build VOID.cmd` in the full source checkout and open its packed `VOID.exe`. Startup installs the engine and runtime files from the checkout into the normal LocalAppData VOID runtime, regardless of GitHub release version. A packed executable opened elsewhere can reuse existing installed DLLs and shaders. If those dependencies are missing, open the full checkout or choose a published release manually. GitHub is only an optional update/distribution mechanism; a same-version public executable will not replace a local build automatically. Saves and settings remain in their normal locations. No separate developer mode or expanded executable payload.
