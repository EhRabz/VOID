<div align="center">

<img src="launcher/public/void-3.3.1.png" alt="VOID" width="340">

# VOID

**Xbox Series X / S translation-layer launcher and performance development project for Windows.**

· Developed by [EhRabz](https://github.com/EhRabz)

![Version](https://img.shields.io/badge/version-3.3.1-white?style=flat-square)
![Platform](https://img.shields.io/badge/platform-Windows%20x64-555555?style=flat-square)
![Status](https://img.shields.io/badge/status-experimental-orange?style=flat-square)
![License](https://img.shields.io/badge/license-GPL--3.0-555555?style=flat-square)

[Features](#features) · [Installation](#installation) · [Forge](#forge) · [Recall](#recall) · [Scheduling](#scheduling) · [Changelog](changelog.md)

</div>

## What is VOID?

VOID is a standalone Windows launcher and experimental Xbox Series X/S translation layer. It brings graphics configuration, live in-game settings, GPU profiling and optimization experiments into one interface.

The goal is to improve **native rendering performance, frame consistency and resource efficiency without sacrificing visual quality**. Frame generation is available separately; it is not a substitute for improving native FPS.

VOID is under active development. Experimental features are evaluated against the stock engine before being considered for regular gameplay.

## Features

- **Native Windows launcher** — Rust and Tauri, with six visual themes, automatic settings persistence and first-run setup.
- **Series X / Series S profiles** — select the console profile, resolution, display mode and frame-rate cap.
- **Upscaling and frame generation** — DLSS, FSR and supported frame-generation backends, depending on hardware and installed runtimes.
- **F10 in-game menu** — adjust supported live upscaling and frame-generation settings without restarting.
- **Performance controls** — recording workers, GPU detiling, heap preparation and optional engine settings.
- **Forge** — shader experimentation, native benchmarking, GPU timing captures and session analysis.
- **Recall** — texture reuse and residency research, with isolated baseline and adaptive eviction tests.
- **Scheduling** — synchronization and submission diagnostics, fence-query experiments and recording-order tests.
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

The launcher checks GitHub Releases and downloads only missing or changed published binary assets, verified against GitHub SHA-256 digests. No Rust, Node, pnpm or engine compilation is performed by the updater. Python 3.10+ is required for the updater helper. Publish a stable release tagged `3.3.2` (or later) with `VOID.exe`. Include changed runtime files as individual release assets using `__` for directory separators, e.g. `bin__larp.exe`, `bin__example.dll`, `setup__update.py`, or `setup__f10.json`. Include matching runtime metadata when distributing a patched engine. Assets omitted from a release are retained; include the complete managed runtime asset set in each release to support users skipping versions. Do not upload user settings or caches. Existing source-updater installations must install the new launcher and `setup/update.py` once manually.


Extract new releases into a separate folder. If the previous engine was built using the same verified engine recipe, it can be imported without recompiling it.

For example, from the new installation directory in Command Prompt:

```bat
"Build VOID.cmd" reuse "E:\VOID-3.3.0"
"Build VOID.cmd"
```

Replace the example path with your actual previous installation directory. Version 3.3.1 can reuse the matching 3.3.0 engine. Incompatible builds must be rebuilt normally.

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

Capture modes temporarily apply controlled benchmark settings, including disabling frame generation. GPU timestamp profiling introduces overhead, so traced runs should not be directly compared with native runs.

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

### Current version: 3.3.1

Submission Readiness & Session Diagnostics introduces long-session performance graphs, optional NVIDIA hardware telemetry and the Reflex sleep experiment.

Eight-worker async compute remains disabled because the title's original context-tracking capacity is insufficient. Full command-list consolidation and dependency-aware GPU parallelization are still development goals, not completed features.

## Benchmarking and bug reports

For meaningful comparisons, use the same console profile, resolution, upscaler, save, route and capture mode. Warm the caches before measuring, keep frame generation disabled for native comparisons, and repeat tests when possible.

Logs are saved locally in `logs/` during normal gameplay and `forge/logs/` during Forge captures. Settings are stored in `launcher/launch.ini`. Hardware telemetry is local; NVIDIA sampling may be unavailable on unsupported systems.

When opening an [issue](https://github.com/EhRabz/VOID/issues), include your VOID version, CPU, GPU, RAM, driver version, graphics settings, reproduction steps and relevant logs. Review logs for personal paths or other private information before sharing them.

## Project status

VOID is an experimental development project. Builds may exhibit rendering issues, instability or hardware-specific incompatibilities. Performance gains are not guaranteed, and experimental optimization results are not promoted automatically.

For the complete version history, including internal changes, testing results and known limitations, see the [cumulative changelog](changelog.md).

## Credits and licensing

- **VOID:** [EhRabz](https://github.com/EhRabz).
- **Launcher:** Rust, Tauri, TypeScript and Vite.
- **Third-party technologies:** NVIDIA DLSS/Streamline, AMD FidelityFX, Microsoft Direct3D 12 and SDL, where applicable.

The repository includes the [GNU GPL v3 license](LICENSE). Third-party components remain subject to their respective licenses and notices. VOID is an independent project and is not affiliated with or endorsed by the game publisher, Microsoft, NVIDIA or AMD.

Use your own lawfully obtained game files. No game assets or user saves are distributed with VOID.

---

<div align="center">

**VOID — BY RABZ**

Built to push the translation layer further.

</div>
