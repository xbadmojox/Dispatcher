# Dispatcher — Windows Task Manager Alternative

[Русский](README.ru.md) · [English guide](README.en.md) · [Latest release](https://github.com/xbadmojox/Dispatcher/releases/latest)

**Dispatcher** is an open-source task manager for Windows 11 x64 built with Rust. See which apps are using the most CPU, memory, disk I/O or network bandwidth. If your PC slowed down earlier, check **Analytics** to see which apps were busy at the time, even if they’ve since closed.

[**Download ZIP**](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-windows-x64.zip) · [**Windows installer**](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-Setup.exe) · [Checksums](https://github.com/xbadmojox/Dispatcher/releases/latest/download/SHA256SUMS.txt)

Use the portable ZIP for live monitoring. The installer adds a local service that records usage even when the window is closed. It keeps one day of history by default, with options for 7 or 30 days. Replacing Windows Task Manager is optional.

[![Dispatcher Analytics showing CPU usage, a sleep interval and an app search with sample data](design/analytics-en.png)](design/analytics-en.png)

## Quick start

1. Extract both files from the ZIP into the same folder and run `dispecher.exe`. The window title in version 0.2.3 is `Dispecher`.
2. The app starts in Russian. Choose **Параметры → Язык интерфейса → English**.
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

## Code signing policy

**Version 0.2.3 and earlier releases are unsigned.** [Nikolay Kelchin (@xbadmojox)](https://github.com/xbadmojox) maintains the project and publishes releases. The automated signing workflow is disabled. Compare your downloads with the SHA-256 checksums attached to the same release. A matching checksum confirms file integrity but does not identify the publisher. [Signing and verification guide in Russian](docs/signing.md).

### Privacy policy

Dispatcher processes resource data locally. The app and installer send no telemetry, process names or resource history to the developer or third parties. The [resource log](README.en.md#what-the-log-contains) covers all Windows sessions on the PC. Your language preference stays on the device.

Choosing **Check for updates** sends an HTTPS request to the [GitHub Releases API](https://docs.github.com/en/rest/releases/releases#get-the-latest-release). GitHub receives your IP address and the application name. Dispatcher compares versions locally. Opening a release uses your default browser. Programs you launch have their own network and privacy settings.

## License

Copyright © 2026 Nikolay Kelchin. Dispatcher and its installer are licensed under the [GNU General Public License, version 3](LICENSE) (`GPL-3.0-only`). Third-party libraries retain their own licenses.
