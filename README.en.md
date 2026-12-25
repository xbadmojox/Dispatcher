# Dispatcher user guide

[Русский](README.ru.md) · [Overview](README.md) · [Latest release](https://github.com/xbadmojox/Dispatcher/releases/latest) · [Restore Windows Task Manager](#restore-windows-task-manager)

**Dispatcher is a task manager and resource monitor for Windows 11 x64.** If your computer slows down, open **Processes** to see what is busy now. If the slowdown happened earlier, open **Analytics** to see which apps used the most CPU, memory, disk I/O or network bandwidth during that period. The graphs also show when the computer was asleep or powered off.

Use it alongside Windows Task Manager, or choose to open it with **Ctrl+Shift+Esc**. The app runs locally. Version 0.2.4 displays **Dispatcher** in the window title and process list. The executable is still `dispecher.exe`.

- [Portable ZIP](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-windows-x64.zip) — try the live monitor without installation. It can read an existing log if you have access.
- [Windows installer](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-Setup.exe) — install the app and a Windows service that records usage even when the window is closed. Replacing Windows Task Manager is optional.
- [SHA-256 checksums](https://github.com/xbadmojox/Dispatcher/releases/latest/download/SHA256SUMS.txt) — compare the files with the published build. See [Code signing](#code-signing).

## Quick start

1. Download the ZIP and extract **both files into the same folder**. Keep `localization.json` beside `dispecher.exe`.
2. Run `dispecher.exe`. On first launch, Dispatcher uses your [Windows display language](#languages) if available, otherwise English. To switch from Russian, choose **Параметры → Язык интерфейса → English**.
3. On **Processes**, click a column heading to sort. Expand a group to see each process ID (PID). Right-click a row to inspect the file, switch to its window or end the task.

You need Windows 11 x64 and a graphics driver with OpenGL support. The portable app runs with your current permissions. If the language file is missing or damaged, restore it from the same version of the ZIP.

![Dispatcher 0.2.4 settings with English selected](design/language.png)

## What you can do

| Tab | Use it to |
| --- | --- |
| Processes | Search by name, publisher or PID. See apps, background processes and Windows components in separate groups. |
| Performance | Watch the last 60 samples of CPU, memory, physical disk activity and network traffic. |
| App history | Compare CPU time and bytes read and written since you launched the app. |
| Startup apps | Enable or disable entries for one account or all users. |
| Details | Find the executable, PID and publisher, then jump to related services. |
| Services | Check each service's status, PID and startup type. Start or stop it, or change its startup type. |
| Analytics | Compare apps over time, inspect peaks and find gaps caused by sleep or a restart. |

The toolbar charts show up to 32 recent samples. In **Performance**, the main chart and the four previews on the left show up to 60 samples. The smooth curves preserve peak values and leave gaps where readings are missing.

Hover over a scrollbar to widen it, then drag the handle. **Settings** lets you keep the window on top, change the refresh interval or pause live updates. **Run new task** opens an executable.

## Install the app and service

Download [Dispatcher-Setup.exe](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-Setup.exe). Both files are inside the installer. Open PowerShell in the download folder and run one command.

| Command | Effect |
| --- | --- |
| `.\Dispatcher-Setup.exe install` | Install in `C:\Program Files\Dispecher` and preserve the current Task Manager selection. |
| `.\Dispatcher-Setup.exe replace` | Install and make Dispatcher the default Task Manager for all users. |
| `.\Dispatcher-Setup.exe status` | Check which Task Manager is selected and whether the recording service is running. |
| `.\Dispatcher-Setup.exe restore` | Restore Windows Task Manager for all users. Keep the app, service, history and language preference. |
| `.\Dispatcher-Setup.exe remove-service` | Stop recording and unregister the service. Keep existing data and settings. |

Windows requests administrator approval for system changes. The installer prints messages in Russian. Launch `C:\Program Files\Dispecher\dispecher.exe`. Both installation commands include the recording service. On a new installation, its display name is **Dispatcher Metrics**. Its service name remains `DispecherMetrics`. If setup detects different files or custom translations, it stops so you can [back them up before upgrading](#updates-and-removal).

### Use Dispatcher as the default

Run `.\Dispatcher-Setup.exe replace`. This changes a machine-wide launch setting after verifying both files. The Windows `Taskmgr.exe` file stays in place. Setup refuses to overwrite an unrelated command or launch filters.

Press **Ctrl+Shift+Esc**, select a tab, minimize the window and press the shortcut again. The same window should return with the same PID. One window is shared per folder and Windows session. A portable copy in a different folder runs independently.

On Windows 11 Pro x64 build 26300, the shortcut, **Ctrl+Alt+Del → Task Manager**, **Win+R → taskmgr**, the Start and Win+X shortcuts, and calls through System32 and SysWOW64 have been checked. The taskbar context menu was not tested separately.

## Restore Windows Task Manager

Open PowerShell in the installer folder and run the following command, even if the application file is missing.

```powershell
.\Dispatcher-Setup.exe restore
```

Approve the Windows prompt and check **Ctrl+Shift+Esc** or **Win+R → taskmgr**. Confirm that Windows Task Manager opens before moving or removing the app. You can still run Dispatcher from its installation folder.

<details>
<summary>Manual recovery if you no longer have the installer</summary>

Open `regedit` and export a backup of this key.

```text
HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe
```

Check the `Debugger` string (`REG_SZ`). Proceed only if it reads exactly `"C:\Program Files\Dispecher\dispecher.exe"`, including the quotes, and there are no filters. If the value differs or filters are present, leave them in place and check who configured them. Delete only the matching `Debugger` value. Keep the key and its other contents. Verify with **Win+R → taskmgr**.

</details>

## Analytics and resource history

Open **Analytics** and choose **Whole computer** or an app. Type any part of the name or executable in the search box. Both `fire` and `firefox.exe` find **Mozilla Firefox — firefox.exe**. Clear the query with **×**. Hover over a shortened name to see it in full.

The app remembers names seen in running processes and startup entries during the current session. If the name is missing or ambiguous, the list shows just the executable. The recorder groups samples by filename across sessions and folders.

![Searching for Firefox in Analytics using sample data](design/analytics-en.png)

Choose **5 min**, **1 hour**, **1 day**, **7 days** or **30 days**. Click a metric card. Hover over the graph to read all four counters at a local time. The five-minute view shows individual seconds. Longer views show interval boundaries, averages and peaks. A dash means a reading was unavailable.

### Find the busiest apps

In **Top apps**, click a metric heading to rank the apps. Click again to reverse the order. Select a row to open its graph for the same period. If that metric has no readings, the graph opens on the first available metric.

- **Average** in the ranking uses all recorded computer time. An app using 60% CPU for one minute out of five contributes 12% over those five minutes.
- The app's own graph averages only its samples. **Peak** gives each metric's highest reading. The four peaks may occur at different times.

### Sleep and shutdowns

Hover over a shaded span or a short event's icon to see its start, end and duration. The app reads sleep, hibernation, shutdown and restart events from the Windows System log. An unexpected shutdown is marked at detection during startup. The exact time and cause of the interruption may be unknown.

Only events within the retained computer measurements are shown, even on a 30-day graph. If the oldest data has been aggregated, the end of the first block is the earliest accepted time. An unexplained gap shows **No data**. The app keeps no separate copy of Windows events.

### How much history is kept

In **Settings → Resource log**, check the service and database size. Choose **1 day** (default), **7 days** or **30 days** for the whole computer. A shorter period removes older blocks. Increasing the period only affects future retention. Windows may request administrator approval.

| Age | Stored resolution |
| --- | --- |
| Last hour | 1 second |
| 1 hour to 1 day | 1 minute |
| 1 day to 7 days | 15 minutes |
| More than 7 days | 1 hour |

The service `DispecherMetrics` runs as LocalSystem independently of the window's refresh rate. It writes every 15 seconds and on a clean stop. A sudden shutdown can lose the last few seconds. Completed blocks are compressed with totals, sample counts and peaks. The database is capped at 128 MiB. Oldest blocks can expire earlier if space runs low.

Charts and rankings include the entire first aggregated block. The day, week and month views round the start down to a minute, 15 minutes and an hour respectively. The final interval ends when the log is read.

### What the log contains

The local SQLite file `C:\ProgramData\Dispecher\metrics-v1.db` contains computer metrics and usage by EXE name for all Windows sessions. It excludes paths, command lines, network addresses and traffic contents. The account that approved installation, administrators and SYSTEM can read it. Compression does not encrypt the file.

## Manage processes, startup apps and services

### End an unresponsive task

1. On **Processes**, expand the group to choose one PID. Right-click it and select **End task**, or press **Delete**.
2. Check the executable and PIDs in the confirmation. Confirm or press **Esc** to cancel.

Forced termination can lose unsaved work. Selecting a group targets its matching instances, including the effect of the search filter. Other executable files are separate. If the operation fails midway, some processes may already have exited. The app checks PID and start time, protects critical processes and itself, and reports access restrictions.

Right-click to copy a PID, open a file location, inspect properties or switch to a window. **Go to details** on a group prefers a process with a window. **Windows only** uses file location, publisher and known names to identify Windows components. Protected and unusual programs can be misclassified.

| Key | Action |
| --- | --- |
| Ctrl+F | Focus table search |
| F5 | Refresh once, even while paused |
| Delete | Ask to end the selection |
| Esc | Cancel, close the menu or clear the table search |

### Change what starts with Windows

On **Startup apps**, select an entry and choose **Disable** to prevent it from launching at the next sign-in. **Enable** restores it. The original command or shortcut stays in place. The list covers per-user and machine-wide `Run`, `Run32` and Startup folder entries. Scheduled tasks and other startup mechanisms are outside this list.

In **Services → Manage**, **Stop** and **Start** change the current state. **Disable startup** prevents future starts while a running service continues to run. Record the previous startup type before changing it. Choose **Manual** or **Automatic** to restore that type, then **Start** if you need the service right away.

Changing services can affect other apps. Some protected or unavailable entries have limited controls. Check the selection before confirming. Shared changes may require administrator approval. Press F5 to check the actual state after an error.

### Identify network and disk activity

Click **Network** on **Processes** to bring the busiest apps to the top of each section. Expand the group for per-process rates. A value of `9.7 Mbps` represents sending and receiving combined between samples. Zero means no measured traffic. A dash means another sample is needed or the counter is inaccessible.

A group adds available rates for matching processes. The top chart covers all network interfaces. The two totals can differ. The app's disk column measures read and write throughput, including non-disk I/O. The whole-computer view shows physical disk activity as a percentage.

## Updates and removal

Choose **Settings → Check for updates** to compare the installed version with the latest stable [GitHub release](https://github.com/xbadmojox/Dispatcher/releases/latest). Click **View release** to open the download page in your browser. The check works without a GitHub account. You choose which file to download and when to install it.

For a **portable copy**, extract both new files into a fresh folder. Back up your translations first.

For an **installed copy**, use the new installer in PowerShell.

1. If Dispatcher is the default, run `.\Dispatcher-Setup.exe restore` and verify Windows Task Manager opens. Close Dispatcher.
2. If the service is installed, run `.\Dispatcher-Setup.exe remove-service` and check `.\Dispatcher-Setup.exe status`. This preserves existing records and settings.
3. Move the old `Dispecher` installation folder to a backup location. Leave the destination path free.
4. Run `.\Dispatcher-Setup.exe install` or opt back in with `.\Dispatcher-Setup.exe replace`. Check the app and service, then merge any custom translations into the new dictionary.

To remove the app, stop after backing up the installation folder. Automatic cleanup stops when the service stops. To delete retained history, first unregister the service and close every app window, then remove only `C:\ProgramData\Dispecher\metrics-v1.db` with administrator permissions. Leave its directory in place. See the [detailed recovery guide in Russian](docs/windows-install.md).

## Languages

Starting with 0.2.4, Dispatcher checks for a saved language first. If the choice is missing or unavailable, Dispatcher looks for a translation matching the Windows display language, first by full tag (e.g. `ru-RU`), then by language (`ru`). If neither is available, it uses English.

Choose **Settings → Language** to switch languages, including while paused. The app saves your choice in `%LOCALAPPDATA%\Dispecher\language.txt`, even when you select the language already shown. That choice takes priority if you later change your Windows display language. Names and service descriptions supplied by Windows keep their original language.

To add a language, append an object to the `languages` array in [localization.json](localization.json). Separate it from the previous entry with a comma.

```json
{
  "id": "de",
  "name": "Deutsch",
  "strings": {
    "language": "Sprache",
    "new_task": "Neue Aufgabe"
  }
}
```

Save as UTF-8 and restart. Use a unique `id` for each language. Keep the complete `en` dictionary for missing translations. For a full translation, copy all of its fields and preserve the order and lengths of arrays and placeholders such as `{pid}`, `{count}`, `{tag}` and `{code}`.

## Build and test

The app uses Rust and egui. Install stable Rust for MSVC with edition 2024 support, Visual Studio Build Tools with C++ support, and the Windows SDK.

```powershell
git clone https://github.com/xbadmojox/Dispatcher.git
cd Dispatcher
cargo build --release --locked
.\target\release\dispecher.exe
```

Install the `rustfmt` and `clippy` components. Run the following in PowerShell to check formatting, lint, test the client and installer, and produce the Windows x64 package.

```powershell
.\scripts\verify.ps1
.\scripts\package.ps1
.\tests\release.ps1
```

The installer tests use a temporary directory and a test key under the current user. Integration tests need the RpcSs service and use disposable `findstr.exe` processes for termination tests. The optional window test requires an interactive desktop.

```powershell
.\scripts\cargo.ps1 test --release --locked --test single_instance '--' --ignored
```

The packaging script embeds the same client in [setup](setup) that it puts in the ZIP. It uses the static MSVC runtime and writes the ZIP, installer and checksums to `target\dist`. Building leaves system settings unchanged. The Cargo wrapper uses the local toolchain under `.tools` when present.

<details>
<summary>Capture the interface for review</summary>

```powershell
.\scripts\cargo.ps1 build --locked --features screenshots
.\target\debug\dispecher.exe --minimum --english --controls --picker
.\scripts\cargo.ps1 build --locked
```

Screenshot mode saves the app's own window to `target/ui/` and closes it. Some screens may include local process names. Check images before sharing them. The last command restores the ordinary build.

</details>

## Code signing

Version 0.2.4 is unsigned. Compare the output of `Get-FileHash .\Dispatcher-Setup.exe -Algorithm SHA256` with [SHA256SUMS.txt](https://github.com/xbadmojox/Dispatcher/releases/latest/download/SHA256SUMS.txt). Checksums can detect a mismatch but cannot identify the publisher. See the project's [code signing policy](README.md#code-signing-policy).

## Privacy and license

The app and installer send no telemetry or resource history to the developer. A manual update check contacts the public GitHub Releases API. GitHub receives ordinary connection information such as your IP address and the application name. The version comparison happens on your PC. Your browser and apps you launch have their own network settings.

Copyright © 2026 Nikolay Kelchin. The client and installer are licensed under [GNU GPL version 3](LICENSE) (`GPL-3.0-only`). Third-party libraries retain their own licenses.
