# Dispatcher — Windows Task Manager Alternative

[![Latest release](https://img.shields.io/github/v/release/xbadmojox/Dispatcher?label=release&color=35b489)](https://github.com/xbadmojox/Dispatcher/releases/latest)
[![Release asset downloads](https://img.shields.io/github/downloads/xbadmojox/Dispatcher/total?label=asset%20downloads&color=478bd6)](https://github.com/xbadmojox/Dispatcher/releases)
[![GPL-3.0-only](https://img.shields.io/github/license/xbadmojox/Dispatcher)](LICENSE)
[![Windows release build](https://github.com/xbadmojox/Dispatcher/actions/workflows/release.yml/badge.svg?branch=main)](https://github.com/xbadmojox/Dispatcher/actions/workflows/release.yml)

[Dispatcher website](https://sreda.win/dispatcher) · [Русский](README.ru.md) · [English guide](README.en.md) · [Screenshots](#screenshots) · [Roadmap](ROADMAP.md)

**What slowed down your PC yesterday?** Dispatcher is an open-source task manager for Windows 11 x64 built with Rust. Watch CPU, memory, disk and network usage live. With recording enabled, you can trace a spike back to an app even after it closes.

[**Download ZIP**](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-windows-x64.zip) · [**Windows installer**](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-Setup.exe) · [Checksums](https://github.com/xbadmojox/Dispatcher/releases/latest/download/SHA256SUMS.txt)

[![From live processes to the busiest apps in the last day and a 30-day CPU graph for Firefox](design/dispatcher.gif)](design/dispatcher.gif)

*18-second demo with sample data. [View still images](#screenshots).*

Use the **ZIP** for live monitoring. The **installer** adds a local service that records usage even when the window is closed. It keeps one day of history by default, with options for 7 or 30 days. Replacing Windows Task Manager is optional.

## Quick start

1. Extract both files from the ZIP into the same folder and run `dispecher.exe`.
2. [Dispatcher 0.2.4](https://github.com/xbadmojox/Dispatcher/releases/tag/v0.2.4) uses your Windows display language when a translation is available. To switch to English from Russian, choose **Параметры → Язык интерфейса → English**.
3. In **Processes**, click a column heading to sort. Expand an app to see each process ID (PID) and its resource usage.

You need Windows 11 x64 and a graphics driver with OpenGL support. The portable app leaves **Ctrl+Shift+Esc** unchanged.

## Record resource history

For a new installation, open PowerShell in the download folder and run the command below. For an existing installation, follow the [update instructions](README.en.md#updates-and-removal).

```powershell
.\Dispatcher-Setup.exe install
```

Approve the Windows prompt and open `C:\Program Files\Dispecher\dispecher.exe`. This installs the recording service for all users and keeps your current Task Manager selection. To investigate a slowdown, open **Analytics → Top apps**, select a time range and click an app to see its graph.

- [Install Dispatcher or assign it to Ctrl+Shift+Esc](README.en.md#install-the-app-and-service)
- [Restore Windows Task Manager](README.en.md#restore-windows-task-manager)
- [Manage processes, startup apps and services](README.en.md#manage-processes-startup-apps-and-services)
- [Build and test from source](README.en.md#build-and-test)

## Screenshots

Select an image to open it at full size. The examples use sample data.

| Live processes | CPU performance |
| --- | --- |
| [![Applications sorted by CPU use](design/processes.png)](design/processes.png) | [![Live CPU, memory, disk and network graphs](design/performance.png)](design/performance.png) |
| **Top apps over the last day** | **30 days of CPU history** |
| [![Average resource use by executable](design/top-apps.png)](design/top-apps.png) | [![Average and peak CPU use for Firefox](design/history.png)](design/history.png) |

If Dispatcher helped you track down a slowdown, give it a **Star** on GitHub so others can find it. See the [roadmap](ROADMAP.md) or [suggest an improvement](https://github.com/xbadmojox/Dispatcher/issues/new).

## Code signing policy

**Version 0.2.4 and earlier releases are unsigned.** [Nikolay Kelchin (@xbadmojox)](https://github.com/xbadmojox) maintains the project and publishes releases. The automated signing workflow is disabled. Compare your downloads with the SHA-256 checksums attached to the same release. A matching checksum confirms file integrity but does not identify the publisher. [Signing and verification guide in Russian](docs/signing.md).

### Privacy policy

Dispatcher processes resource data locally. The app and installer send no telemetry, process names or resource history to the developer or third parties. The [resource log](README.en.md#what-the-log-contains) covers all Windows sessions on the PC. Your language preference stays on the device.

Choosing **Check for updates** sends an HTTPS request to the [GitHub Releases API](https://docs.github.com/en/rest/releases/releases#get-the-latest-release). GitHub receives your IP address and the application name. Dispatcher compares versions locally. Opening a release uses your default browser. Programs you launch have their own network and privacy settings.

## License

Copyright © 2026 Nikolay Kelchin. Dispatcher and its installer are licensed under the [GNU General Public License, version 3](LICENSE) (`GPL-3.0-only`). Third-party libraries retain their own licenses.
