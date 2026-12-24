# Dispatcher roadmap

## Available in [v0.2.3](https://github.com/xbadmojox/Dispatcher/releases/tag/v0.2.3)

- Monitor live processes with the portable ZIP.
- Install the optional Windows service to record resource use for 1, 7 or 30 days.
- Search recorded apps and compare average and peak usage, including after an app closes.

## In development

- Start in the Windows display language when a translation is available. Keep a language selected in Settings across restarts.
- Show **Dispatcher** in the window, file properties and setup messages. Keep `dispecher.exe`, existing paths and saved settings compatible.

## WinGet

The [WinGet submission for v0.2.3](https://github.com/microsoft/winget-pkgs/pull/516436) covers the portable app and its translations. Once Microsoft publishes the package, we can add a verified install command to the guides. The recording service still requires the [Windows installer](README.en.md#install-the-app-and-service).

## What should come next?

[Suggest a feature](https://github.com/xbadmojox/Dispatcher/issues/new) and describe the problem you want to solve. Please leave private process names and paths out of screenshots.
