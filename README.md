# Konserva

Konserva is a portable Minecraft server manager for Windows, written in pure Rust with a native GPUI interface.

Create, run, and manage local Minecraft servers without editing configs by hand.

## Features

- One-click server setup: Vanilla, Fabric, Forge, NeoForge, Quilt, and Paper
- Import existing server folders
- Live console with command input
- Mod and plugin management with Modrinth metadata and one-click updates
- Mod compatibility checks before launch
- Loader updates with optional full backup
- Java detection, per-server selection, and version checks
- Per-server RAM tuning, auto-restart, and UPnP port forwarding
- Full `server.properties` editor
- Self-updates verified with SHA-256
- System tray, dark/light/system themes, English and Russian languages
- Portable layout: all data is stored next to the executable

## Requirements

- Windows 10 or newer (x64)
- Java runtime compatible with the selected Minecraft version (Java 8 for 1.16 and older, 16 for 1.17, 17 for 1.18–1.20.4, 21 for 1.20.5+, 25+ for recent releases)
- For building from source: Rust stable (edition 2024) with the MSVC toolchain

## Run

Download a release, extract the archive, and run `Konserva.exe`. No installer is required.

## Build

```powershell
cargo build --release
```

The executable is written to `target\release\Konserva.exe`.

Run tests with:

```powershell
cargo test
```

## Data location

All application data lives in the same folder as `Konserva.exe`:

| Path | Contents |
|---|---|
| `konserva.json` | Application settings |
| `servers\` | Server files and `servers.json` |
| `downloads\` | Downloaded installers and server files |
| `logs\` | Application logs |
| `cache\` | Version and mod metadata cache |

## License

MIT. See [LICENSE](LICENSE).

Konserva is an unofficial, community-built tool. It is not affiliated with, endorsed by, or connected to Mojang Studios or Microsoft. Use at your own risk and always back up your worlds.
