# VOID 1.0.0

VOID is a Windows launcher and runtime for the LARP project, with configurable rendering, controls, mods, diagnostics and a native in-game App Maker.

**1.0.0 starts the public release series.** Internal development progressed through 8.5.9; the new numbering does not represent a feature rollback. See the [changelog](changelog.md) for the full development history.

## Installation

When the verified Windows executable is published, download `VOID.exe` from [GitHub Releases](https://github.com/EhRabz/VOID/releases). Existing private-build users should install the public release manually once; subsequent public releases (1.0.1 and newer) can be selected or checked from the launcher.

The game itself is not included. Use your own compatible game installation.

## Features

- Configurable graphics, upscaling and frame generation; in-game performance HUD and settings.
- Keyboard and controller remapping, save management, mod management and performance diagnostics.
- Native App Maker with custom phone icons, menus, live publishing and supported in-game commands. Unavailable commands are grouped separately.
- A single standard launcher and build entry point, without a bundled VISE runtime.

## Build from source

Extract the complete source archive. Close VOID and the game, install Node.js, pnpm, Python 3.10+ and Rust with the Windows MSVC toolchain, then run `Build VOID.cmd` and open the resulting `VOID.exe`.

User apps are stored in `%LOCALAPPDATA%\VOID\apps`. Parameter changes apply to the draft immediately; Save or Live Push publishes the draft.

## Release status

The 1.0.0 source package is prepared for the public series. A Windows build and final gameplay regression test are required before publishing the compiled executable. The release tag and its `update.json` must agree, with the public release-series marker and a verified `VOID.exe` asset. The private numbering is not eligible for automatic updates.

See [LICENSE](LICENSE) in the source package for third-party notices.
