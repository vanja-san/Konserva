<div align="center">

# Konserva

**A portable Minecraft server manager for Windows.**

Create, run, and manage local Minecraft servers without editing config files by hand.

[![CI](https://github.com/vanja-san/Konserva.Rust/actions/workflows/ci.yml/badge.svg)](https://github.com/vanja-san/Konserva.Rust/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/vanja-san/Konserva.Rust)](https://github.com/vanja-san/Konserva.Rust/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
![Windows 10+](https://img.shields.io/badge/Platform-Windows%2010%2B-0078D4)

</div>

<!-- Screenshots: place the image files in docs/screenshots/ and remove the comments. -->

<div align="center">

<!-- Uncomment after adding screenshots:
| Servers | Server console |
| --- | --- |
| <img src="docs/screenshots/servers.png" alt="Servers screen" width="420"> | <img src="docs/screenshots/console.png" alt="Server console" width="420"> |
| **Mods and plugins** | **Server properties** |
| <img src="docs/screenshots/mods.png" alt="Mods and plugins" width="420"> | <img src="docs/screenshots/properties.png" alt="Server properties" width="420"> |
-->

</div>

## Features

- One-click setup for Vanilla, Fabric, Forge, NeoForge, Quilt, and Paper
- Import of existing server folders with automatic version and loader detection
- Live console with command input and crash summaries
- Mod and plugin management with Modrinth metadata, compatibility checks, and one-click updates
- Loader updates with optional full backup
- Java detection, per-server selection, and version checks
- Per-server RAM tuning, auto-restart, and UPnP port forwarding
- Full `server.properties` editor with validation
- Self-updates verified with SHA-256
- System tray, dark/light/system themes, English and Russian UI
- Portable layout: all data stays next to the executable

## Requirements

- Windows 10 or newer (x64)
- Java runtime for the selected Minecraft version: Java 8 for 1.16 and older, 16 for 1.17, 17 for 1.18–1.20.4, 21 for 1.20.5 and newer, 25+ for recent releases

## Download

Get `konserva-v<version>.zip` from [Releases](https://github.com/vanja-san/Konserva.Rust/releases/latest), extract it, and run `konserva.exe`. Keep `konserva-updater.exe` next to it: the app uses it for self-updates. No installer is required.

## Data location

All application data lives in the same folder as `konserva.exe`:

| Path | Contents |
| --- | --- |
| `konserva.json` | Application settings |
| `servers\` | Server files and `servers.json` |
| `downloads\` | Downloaded installers and server files |
| `logs\` | Application logs |
| `cache\` | Version and mod metadata cache |

## Built with

- [Rust](https://www.rust-lang.org/) (edition 2024)
- [GPUI](https://www.gpui.rs/) with gpui-base components

## License

MIT. See [LICENSE](LICENSE).

Konserva is an unofficial, community-built tool. It is not affiliated with, endorsed by, or connected to Mojang Studios or Microsoft. Use at your own risk and always back up your worlds.
