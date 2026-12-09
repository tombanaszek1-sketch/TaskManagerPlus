# Task Manager+

[![Release](https://img.shields.io/github/v/release/tombanaszek1-sketch/TaskManagerPlus?style=flat-square)](https://github.com/tombanaszek1-sketch/TaskManagerPlus/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/tombanaszek1-sketch/TaskManagerPlus/total?style=flat-square)](https://github.com/tombanaszek1-sketch/TaskManagerPlus/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/tombanaszek1-sketch/TaskManagerPlus/ci.yml?branch=main&style=flat-square&label=build)](https://github.com/tombanaszek1-sketch/TaskManagerPlus/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](LICENSE)

A small, fast task manager for Windows 10 and 11, written in Rust. It shows what every app costs your PC, reads CPU, GPU and SSD temperatures, puts an FPS overlay over your games and keeps a 30-day history. One 13 MB exe, no installer, about 0.1 % CPU while idle.

**[Download the latest version](https://github.com/tombanaszek1-sketch/TaskManagerPlus/releases/latest)**

![Overview with every device in the PC](docs/overview.png)

## What it does

- Temperatures in one place: CPU package and per CCD, CPU power in watts, GPU temperature, fan speed and power, NVMe drive temperatures. CPU readings use the signed, open source PawnIO driver, which ships inside the exe and installs itself on first start.
- A game overlay with FPS, CPU and GPU load and temperatures, video memory, RAM and network. You pick the values, the corner, the size and the opacity. Ctrl+Shift+O shows or hides it in any game that runs in a window or borderless.
- Processes grouped by app, with icons, so Chrome or Discord is one row instead of twenty. Values are smoothed and rows only change places on a clear lead, so the list stays readable.
- Disk and network per app, from a kernel trace (needs administrator rights).
- A history of the last 30 days: averages, peaks and the apps that used the most CPU, with CSV export.
- A security check that verifies the signature of every running program and points out broken signatures, unsigned programs in Temp or Downloads and fakes of Windows process names.
- Services and autostart in one place, with start, stop, startup type and publisher.
- Hardware details: memory modules with maker, part number and speed, mainboard, drives, all with vendor marks.
- Color designs: Graphite (default), Night blue, Warm, Forest, Christmas, or your own background and accent.

## Screenshots

| Processes | CPU |
| --- | --- |
| ![Processes grouped by app](docs/processes.png) | ![CPU with temperature and power](docs/cpu.png) |
| **Overlay settings** | **Christmas design** |
| ![Overlay settings with live preview](docs/overlay.png) | ![Overview in the Christmas design](docs/designs.png) |

The screenshots use the built-in demo data (`--demo`), not a real PC.

## Light on your PC

Task Manager+ samples once per second on a single background thread and only redraws when new values arrive. The overlay is a plain Windows layered window that repaints once per sample. On a desktop PC it uses about 0.1 % of the total CPU while idle, with the overlay on, and around 115 MB of memory. While minimized it samples every 3 seconds.

There is no .NET runtime and no embedded browser. Version 2.0 is a full rewrite in Rust; 1.x was built on .NET and WebView2.

## Install

1. Download `TaskManagerPlus-2.0.0.exe` from the [latest release](https://github.com/tombanaszek1-sketch/TaskManagerPlus/releases/latest). `SHA256SUMS.txt` next to it lets you check the file.
2. Run it. It asks for administrator rights, which it needs for temperatures, per-app disk and network, the FPS counter and ending protected processes.
3. The exe is not code-signed, so Windows SmartScreen may warn the first time. Choose "More info", then "Run anyway".

Settings and history stay on your PC (`%APPDATA%\TaskManagerPlus` and `%LOCALAPPDATA%\TaskManagerPlus`). The app makes no network connections and collects no telemetry.

Requirements: Windows 10 or 11, 64-bit. GPU temperatures need a WDDM 2.4 or newer graphics driver. The FPS counter works with DirectX games (DXGI and Direct3D 9).

## Build from source

You need the [Rust toolchain](https://rustup.rs) (stable, MSVC) on Windows.

```powershell
git clone https://github.com/tombanaszek1-sketch/TaskManagerPlus.git
cd TaskManagerPlus
.\build.ps1
```

`build.ps1` downloads the PawnIO installer (pinned by SHA-256), builds the release and writes the exe, a zip and checksums to `dist/`. A plain `cargo build --release` also works; without the PawnIO installer the app still runs but cannot install the CPU temperature driver by itself.

Debug builds start without an administrator prompt. Run them with `--demo` to try the interface with sample data.

## How it works

| Data | Source |
| --- | --- |
| Processes, CPU time, memory | `NtQuerySystemInformation` |
| CPU, GPU engine and disk load | Performance counters (PDH) |
| GPU temperature, fan, power, clocks | `D3DKMTQueryAdapterInfo` from the display driver |
| CPU temperature and power | PawnIO driver with its signed AMD and Intel modules |
| Drive temperatures | `IOCTL_STORAGE_QUERY_PROPERTY` |
| Memory modules, mainboard | SMBIOS tables |
| Per-app disk and network | Kernel ETW session |
| FPS | DXGI and Direct3D 9 present events (ETW) |
| Signatures | `WinVerifyTrust` with catalog lookup |

The interface is drawn with [egui](https://github.com/emilk/egui). History lives in SQLite.

## License

MIT, see [LICENSE](LICENSE). Bundled fonts, icons, vendor marks and the PawnIO driver have their own licenses, listed in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt). Vendor marks belong to their owners.
