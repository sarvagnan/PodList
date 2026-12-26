# PodList GPUI on Windows

## Build

Install Rust and NSIS 3.06 or later, with `makensis` on PATH. From the repository root run

```powershell
.\apps\gpui\build.ps1             # portable folder: apps\gpui\target\PodList-GPUI-windows
.\apps\gpui\build.ps1 -Installer  # also apps\gpui\target\PodList-Setup-<version>.exe
.\apps\gpui\build.ps1 -Installer -SkipBuild  # repackage an existing build
```

The `ModuleVersion` in `PodList\PodList.psd1` must match the version in `apps/gpui/Cargo.toml`. `-Installer` checks this.

The release app uses the Windows GUI subsystem and embeds `PodList.ico`. Verification builds keep a console for the test harness. The shared CLI and MCP bridge remain console programs.

## Installer

`PodList-Setup-<version>.exe` installs for the current user without administrator rights into `%LOCALAPPDATA%\Programs\PodList`:

| File | Purpose |
| --- | --- |
| `podlist-gpui.exe` | The app. It takes one absolute `.opml` path or one `podlist://` link. |
| `podlist.exe` | [The shared CLI](../../../cli/README.md). |
| `podlist-mcp.exe` | The MCP bridge used by the CLI and AI clients. |
| `PowerShell\PodList` | The PowerShell module described below. |

Run it with `/S` to install silently and `/D=<folder>` (last, unquoted) to choose another folder. The installer leaves PATH alone. The Library, settings and downloads in `%LOCALAPPDATA%\PodList` are never touched by installing, upgrading or uninstalling.

### Registrations

All registrations are per-user under `HKCU`. Each is removed on uninstall only while it still names this install.

- **OPML.** The ProgID `PodList.GPUI.OPML` is added to Open With for `.opml`. The `.opml` default and other apps' entries are unchanged. The removed Electron app used `PodList.OPML`, so a computer that still has it can offer both.
- **Default apps.** `Software\PodList\GPUI\Capabilities` and `RegisteredApplications` list PodList for `.opml` and `podlist://` in Settings › Apps › Default apps. Users choose a default there. The installer never writes `UserChoice`.
- **`podlist://`.** Windows uses `Software\Classes\podlist` when the user has not picked a default. The installer claims it only if nothing handles it yet or it already points at this install. If another app owns it, the installer leaves it, records `LinksDeferred` and prints a note. Run the installer with `/ClaimLinks` to take it over. The replaced command is saved, and uninstall restores it. An Electron PodList still installed reclaims `podlist://` every time it starts.
- **Run.** `App Paths\podlist-gpui.exe` lets Win+R and `start podlist-gpui` find the app.
- **Start menu.** `PodList.lnk` in the user's Programs folder, found by Start search.

### Upgrades and updates

Run a newer installer. It reuses the recorded folder and refreshes registrations without changing a `podlist://` choice. If the app, CLI or bridge is running, the installer asks to quit them. Silent installs exit with code 2 instead of replacing files in use. There is no automatic updater yet. `update-windows.ps1` checks a downloaded installer's SHA-256 and Authenticode signature, refuses a downgrade, then runs it silently:

```powershell
.\apps\gpui\packaging\update-windows.ps1 -Setup .\PodList-Setup-0.2.0.exe -Sha256 <published hash>
```

Development installers are unsigned. Use `-SkipHash -AllowUnsigned` only for a build you made. Releases still need a signing certificate and published hashes.

### Uninstall

Use Settings › Apps or run `Uninstall.exe /S`. This removes the program files, shortcut and PodList's own registrations. It keeps the Library folder and unrelated handlers.

## PowerShell

The module wraps the CLI and returns objects. Turn on **Enable Command-Line Tool** in Settings › Automation. MCP can stay off.

```powershell
Import-Module "$env:LOCALAPPDATA\Programs\PodList\PowerShell\PodList"
Get-PodListPlaylist
Search-PodList "space" | Select-Object -First 3 | Add-PodListPlaylistEntry -Next
Get-PodListEpisode -View $viewId | Where-Object { -not $_.played } | Set-PodListEpisode -Starred $true
Get-PodListNowPlaying
Switch-PodListPlayback
Move-PodListPlayhead Forward
Open-PodListLink "podlist://playlist/<id>"
Import-PodListOpml .\subscriptions.opml   # PodList shows the list for review first
```

Commands that change the Library support `-WhatIf` and `-Confirm`. The module finds `podlist.exe` beside its install, or `podlist-cli.exe` in the portable folder. Set `PODLIST_CLI` to use another copy. To load it automatically, add the `Import-Module` line to your PowerShell profile. The installer does not change `PSModulePath`.

## Checks

- `windows/test-module.ps1` tests the module against a stand-in CLI under PowerShell 7 on any OS.
- `check-windows.ps1` installs, launches, upgrades and uninstalls on a **disposable** runner. It seeds another OPML handler, a foreign `podlist://` handler and a Library marker, and checks that each survives. With `-Launch` it checks the GUI subsystem, opens the app directly, via `podlist://` and with an OPML path, and confirms that a silent upgrade leaves the running app alone. It also starts a separate standalone profile through `podlist --launch` and checks that PowerShell can reach it while MCP stays off. It refuses to run unless `GITHUB_ACTIONS` or `PODLIST_DISPOSABLE_WINDOWS=1` is set.

The GPUI workflow runs both on `windows-latest`, and runs PSScriptAnalyzer on these scripts.

## Not yet supported

- **Signing.** The app, bridge, CLI and installer are unsigned, so SmartScreen warns.
- **Jump Lists, toasts and Windows Search.** Jump List tasks and toast notifications need app code and an AppUserModelID on the shortcut. Library content is not indexed by Windows Search. Use Start search to find the app, and `Search-PodList` or `podlist search` for content.
- **App Actions, Share Target and Command Palette.** These need package identity (MSIX or a signed sparse package), which the NSIS installer does not provide.
