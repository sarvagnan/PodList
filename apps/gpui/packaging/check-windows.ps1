# Installer lifecycle check for a disposable Windows runner. It installs PodList
# for the current user, registers file and link handlers, seeds unrelated
# handlers and a Library marker, upgrades, uninstalls and checks what is left.
# Never run it on a machine someone uses: it changes per-user registrations.
Param(
    [Parameter(Mandatory)][string]$Setup,
    # A newer installer to upgrade to. Defaults to reinstalling $Setup.
    [string]$UpgradeSetup,
    [string]$UpgradeVersion,
    # Also start the app: window, media controls, podlist:// cold launch, OPML argument, upgrade lock.
    [switch]$Launch
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version 3.0
if (!$env:GITHUB_ACTIONS -and $env:PODLIST_DISPOSABLE_WINDOWS -ne "1") {
    throw "Run this only on a disposable Windows runner (set PODLIST_DISPOSABLE_WINDOWS=1)."
}
$Setup = (Resolve-Path -LiteralPath $Setup).ProviderPath
if (!$UpgradeSetup) { $UpgradeSetup = $Setup }
$UpgradeSetup = (Resolve-Path -LiteralPath $UpgradeSetup).ProviderPath

$app = Join-Path $env:LOCALAPPDATA "Programs\PodList"
$command = '"{0}\podlist-gpui.exe" "%1"' -f $app
$classes = "HKCU:\Software\Classes"
$appKey = "HKCU:\Software\PodList\GPUI"
$uninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PodListGPUI"
$appPaths = "HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\podlist-gpui.exe"
$registered = "HKCU:\Software\RegisteredApplications"
$other = '"C:\Other\other.exe" "%1"'
$library = Join-Path $env:LOCALAPPDATA "PodList"
$marker = Join-Path $library "installer-check-marker.txt"
$scratch = Join-Path ([IO.Path]::GetTempPath()) ("podlist-installer-" + [guid]::NewGuid())

function Step([string]$name) { Write-Output "== $name" }
function Check([bool]$condition, [string]$message) { if (!$condition) { throw "Check failed: $message" } }
function Read-Value([string]$path, [string]$name = "(default)") {
    if ($name -eq "(default)") { $name = "" }
    $key = Get-Item -LiteralPath $path -ErrorAction SilentlyContinue
    if ($null -ne $key) { return $key.GetValue($name) }
}
function Set-Value([string]$path, [string]$name, [string]$value) {
    if (!(Test-Path -LiteralPath $path)) { New-Item -Path $path -Force | Out-Null }
    if ($name -eq "(default)") { Set-Item -LiteralPath $path -Value $value } else { New-ItemProperty -LiteralPath $path -Name $name -Value $value -PropertyType String -Force | Out-Null }
}
function Has-Value([string]$path, [string]$name) {
    $item = Get-Item -LiteralPath $path -ErrorAction SilentlyContinue
    return $null -ne $item -and $item.GetValueNames() -contains $name
}
function Run([string]$file, [string[]]$arguments) {
    $proc = Start-Process -FilePath $file -ArgumentList $arguments -Wait -PassThru
    return $proc.ExitCode
}
function Install([string]$file, [string[]]$extra = @()) {
    $code = Run $file (@("/S") + $extra)
    Check ($code -eq 0) "installer $file /S $extra exited $code"
}
function Uninstall {
    # _?= keeps the uninstaller in place so -Wait covers the whole removal.
    $code = Run "$app\Uninstall.exe" @("/S", "_?=$app")
    Check ($code -eq 0) "uninstaller exited $code"
    Remove-Item -LiteralPath "$app\Uninstall.exe" -Force
    Remove-Item -LiteralPath $app -Force -ErrorAction SilentlyContinue
}

function Assert-Installed([string]$version) {
    foreach ($file in "podlist-gpui.exe", "podlist.exe", "podlist-mcp.exe", "Uninstall.exe", "PodList.ico", "LICENSE",
        "PowerShell\PodList\PodList.psd1", "PowerShell\PodList\PodList.psm1") {
        Check (Test-Path -LiteralPath (Join-Path $app $file)) "missing $file"
    }
    Check (Test-Path -LiteralPath (Join-Path ([Environment]::GetFolderPath("Programs")) "PodList.lnk")) "missing Start menu shortcut"
    if ($version) { Check ((Read-Value $uninstallKey "DisplayVersion") -eq $version) "uninstall entry shows version $version" }
    Check ((Read-Value $uninstallKey "InstallLocation") -eq $app) "uninstall entry records the folder"
    Check ((Read-Value "$classes\PodList.GPUI.OPML\shell\open\command") -eq $command) "OPML ProgID opens PodList"
    Check ((Read-Value "$classes\PodList.GPUI.Link\shell\open\command") -eq $command) "link ProgID opens PodList"
    Check (Has-Value "$classes\.opml\OpenWithProgids" "PodList.GPUI.OPML") "PodList is in Open With for .opml"
    Check ((Read-Value "$classes\Applications\podlist-gpui.exe\shell\open\command") -eq $command) "Applications entry"
    Check ((Read-Value "$appKey\Capabilities\FileAssociations" ".opml") -eq "PodList.GPUI.OPML") "Default apps file capability"
    Check ((Read-Value "$appKey\Capabilities\URLAssociations" "podlist") -eq "PodList.GPUI.Link") "Default apps link capability"
    Check ((Read-Value $registered "PodList GPUI") -eq "Software\PodList\GPUI\Capabilities") "RegisteredApplications entry"
    Check ((Read-Value $appPaths) -eq "$app\podlist-gpui.exe") "App Paths entry"
}

function Assert-Unrelated {
    Check ((Read-Value "$classes\.opml") -eq "Other.OPML") "the .opml default stays with the other app"
    Check (Has-Value "$classes\.opml\OpenWithProgids" "Other.OPML") "other Open With entries stay"
    Check ((Read-Value "$classes\Other.OPML\shell\open\command") -eq $other) "other ProgID stays"
    Check (Test-Path -LiteralPath $marker) "the Library folder is untouched"
}

function Assert-Removed {
    Check (!(Test-Path -LiteralPath "$app\podlist-gpui.exe")) "app removed"
    Check (!(Test-Path -LiteralPath "$app\PowerShell")) "PowerShell module removed"
    Check (!(Test-Path -LiteralPath (Join-Path ([Environment]::GetFolderPath("Programs")) "PodList.lnk"))) "Start menu shortcut removed"
    Check (!(Test-Path -LiteralPath $uninstallKey)) "uninstall entry removed"
    Check (!(Test-Path -LiteralPath "$classes\PodList.GPUI.OPML")) "OPML ProgID removed"
    Check (!(Test-Path -LiteralPath "$classes\PodList.GPUI.Link")) "link ProgID removed"
    Check (!(Test-Path -LiteralPath "$classes\Applications\podlist-gpui.exe")) "Applications entry removed"
    Check (!(Has-Value "$classes\.opml\OpenWithProgids" "PodList.GPUI.OPML")) "Open With entry removed"
    Check (!(Test-Path -LiteralPath $appKey)) "capabilities removed"
    Check (!(Has-Value $registered "PodList GPUI")) "RegisteredApplications entry removed"
    Check (!(Test-Path -LiteralPath $appPaths)) "App Paths entry removed"
    Assert-Unrelated
}

function Wait-Window([System.Diagnostics.Process]$proc, [string]$what) {
    $deadline = (Get-Date).AddSeconds(60)
    while ((Get-Date) -lt $deadline) {
        $proc.Refresh()
        if ($proc.HasExited) { throw "$what exited with code $($proc.ExitCode) before showing a window." }
        if ($proc.MainWindowHandle -ne [IntPtr]::Zero) {
            # Media controls register against the window right after it opens. A
            # missing or invalid handle used to abort the process here.
            Start-Sleep -Seconds 8
            $proc.Refresh()
            if ($proc.HasExited) { throw "$what exited with code $($proc.ExitCode) after showing a window." }
            Write-Output "$what showed '$($proc.MainWindowTitle)' and stayed running."
            return
        }
        Start-Sleep -Milliseconds 500
    }
    throw "$what showed no window within 60 seconds."
}

function Stop-App {
    Get-Process -Name "podlist-gpui" -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -eq "$app\podlist-gpui.exe" } | Stop-Process -Force
    Start-Sleep -Seconds 1
}

function Find-App([string]$argument) {
    $deadline = (Get-Date).AddSeconds(30)
    while ((Get-Date) -lt $deadline) {
        $match = Get-CimInstance Win32_Process -Filter "Name = 'podlist-gpui.exe'" |
            Where-Object { $_.CommandLine -and $_.CommandLine.Contains($argument) } | Select-Object -First 1
        if ($match) { return Get-Process -Id $match.ProcessId }
        Start-Sleep -Milliseconds 500
    }
    throw "No PodList process received $argument."
}

# Reject an occupied runner before entering cleanup. The finally block may only
# remove registrations and data created by this test.
Step "Clean runner"
foreach ($path in $app, $library, $uninstallKey, $appKey, $appPaths, "$classes\podlist",
    "$classes\.opml", "$classes\Other.OPML", "$classes\PodList.GPUI.OPML", "$classes\PodList.GPUI.Link") {
    Check (!(Test-Path -LiteralPath $path)) "expected a clean runner, found $path"
}
Check (!(Has-Value $registered "PodList GPUI")) "no earlier app registration"
New-Item -ItemType Directory -Path $scratch | Out-Null
try {
    Step "Seed another OPML app and a Library marker"
    Set-Value "$classes\.opml" "(default)" "Other.OPML"
    Set-Value "$classes\.opml\OpenWithProgids" "Other.OPML" ""
    Set-Value "$classes\Other.OPML\shell\open\command" "(default)" $other
    New-Item -ItemType Directory -Force -Path $library | Out-Null
    Set-Content -LiteralPath $marker -Value "keep"

    Step "Fresh install"
    Install $Setup
    Assert-Installed $null
    Assert-Unrelated
    Check ((Read-Value "$classes\podlist\shell\open\command") -eq $command) "unclaimed podlist:// goes to PodList"
    Check ((Read-Value "$classes\podlist" "URL Protocol") -eq "") "podlist:// is a URL protocol"

    Step "Command-line and PowerShell control"
    & "$app\podlist.exe" --version
    Check ($LASTEXITCODE -eq 0) "podlist --version"
    & "$app\podlist.exe" --help | Out-Null
    Check ($LASTEXITCODE -eq 0) "podlist --help"
    Import-Module (Join-Path $app "PowerShell\PodList") -Force
    $commands = @(Get-Command -Module PodList)
    Check ($commands.Count -eq 13) "13 PodList PowerShell commands (found $($commands.Count))"
    $failed = $false
    try { Get-PodListNowPlaying | Out-Null } catch { $failed = $true; Write-Output "Without a running app: $_" }
    Check $failed "PowerShell reports an error when no app is running"
    Remove-Module PodList

    if ($Launch) {
        Step "Launch and media controls"
        $env:PODLIST_UI_DATA_DIRECTORY = Join-Path $scratch "profile"
        $exeBytes = [IO.File]::ReadAllBytes("$app\podlist-gpui.exe")
        $pe = [BitConverter]::ToInt32($exeBytes, 0x3c)
        # PE signature + COFF header, then Subsystem at byte 68 of the optional header.
        Check ([BitConverter]::ToUInt16($exeBytes, $pe + 24 + 68) -eq 2) "release app uses the Windows GUI subsystem"
        $proc = Start-Process -FilePath "$app\podlist-gpui.exe" -PassThru -RedirectStandardError (Join-Path $scratch "launch.err")
        Wait-Window $proc "Direct launch"

        Step "Upgrade refuses to replace a running app"
        $code = Run $UpgradeSetup @("/S")
        Check ($code -eq 2) "silent upgrade while running exits 2 (got $code)"
        $proc.Refresh()
        Check (!$proc.HasExited) "the running app is left alone"
        Stop-App

        Step "Detached CLI launch with MCP disabled"
        $env:PODLIST_UI_DATA_DIRECTORY = Join-Path $scratch "cli-profile"
        New-Item -ItemType Directory -Path $env:PODLIST_UI_DATA_DIRECTORY | Out-Null
        Set-Content -LiteralPath (Join-Path $env:PODLIST_UI_DATA_DIRECTORY "profile.json") -Encoding ascii -Value '{"mode":{"mode":"standalone"},"cli_enabled":true,"mcp_enabled":false}'
        & "$app\podlist.exe" --launch now-playing --json
        Check ($LASTEXITCODE -eq 0) "podlist --launch opens the standalone Library"
        foreach ($ext in "port", "token") {
            Check (Test-Path (Join-Path $env:PODLIST_UI_DATA_DIRECTORY "podlist-cli.$ext")) "CLI $ext exists"
            Check (!(Test-Path (Join-Path $env:PODLIST_UI_DATA_DIRECTORY "podlist-mcp.$ext"))) "MCP $ext absent"
        }
        Import-Module (Join-Path $app "PowerShell\PodList") -Force
        $playing = Get-PodListNowPlaying
        Check ($playing.playing -eq $false) "the app still answers PowerShell after the CLI exits"
        Remove-Module PodList
        Stop-App
        $env:PODLIST_UI_DATA_DIRECTORY = Join-Path $scratch "profile"

        Step "podlist:// cold launch"
        $link = "podlist://view/installer-check"
        Start-Process $link
        Wait-Window (Find-App $link) "Link launch"
        Stop-App

        Step "OPML argument launch"
        $opml = Join-Path $scratch "Check Subscriptions.opml"
        Set-Content -LiteralPath $opml -Encoding utf8 -Value '<?xml version="1.0"?><opml version="2.0"><head><title>Check</title></head><body/></opml>'
        Start-Process -FilePath "$app\podlist-gpui.exe" -ArgumentList ('"{0}"' -f $opml)
        Wait-Window (Find-App $opml) "OPML launch"
        Stop-App
        Remove-Item Env:\PODLIST_UI_DATA_DIRECTORY
    }

    Step "Upgrade in place"
    Install $UpgradeSetup
    Assert-Installed $UpgradeVersion
    Assert-Unrelated
    Check ((Read-Value "$classes\podlist\shell\open\command") -eq $command) "upgrade keeps podlist://"

    Step "Uninstall"
    Uninstall
    Assert-Removed
    Check (!(Test-Path -LiteralPath "$classes\podlist")) "podlist:// handler removed"

    Step "Another app already owns podlist://"
    Set-Value "$classes\podlist" "(default)" "URL:Other"
    Set-Value "$classes\podlist" "URL Protocol" ""
    Set-Value "$classes\podlist\shell\open\command" "(default)" $other
    Install $Setup
    Assert-Installed $null
    Check ((Read-Value "$classes\podlist\shell\open\command") -eq $other) "a foreign podlist:// handler is kept"
    Check ((Read-Value $appKey "LinksDeferred") -eq 1) "the deferred claim is recorded"
    Uninstall
    Assert-Removed
    Check ((Read-Value "$classes\podlist\shell\open\command") -eq $other) "uninstall keeps the foreign handler"

    Step "Claim podlist:// on request and restore it on uninstall"
    Install $Setup @("/ClaimLinks")
    Check ((Read-Value "$classes\podlist\shell\open\command") -eq $command) "/ClaimLinks takes podlist://"
    Check ((Read-Value $appKey "PreviousLinkCommand") -eq $other) "the replaced handler is saved"
    Install $UpgradeSetup
    Check ((Read-Value "$classes\podlist\shell\open\command") -eq $command) "a later upgrade keeps the claim"
    Check ((Read-Value $appKey "PreviousLinkCommand") -eq $other) "a later upgrade keeps the saved handler"
    Uninstall
    Assert-Removed
    Check ((Read-Value "$classes\podlist\shell\open\command") -eq $other) "uninstall restores the replaced handler"

    Write-Output "Windows installer checks passed."
} finally {
    Stop-App
    foreach ($key in "$classes\podlist", "$classes\.opml", "$classes\Other.OPML") {
        Remove-Item -LiteralPath $key -Recurse -Force -ErrorAction SilentlyContinue
    }
    Remove-Item -LiteralPath $marker -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $library -Recurse -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath (Join-Path $scratch "launch.err")) { Get-Content (Join-Path $scratch "launch.err") }
    Remove-Item -LiteralPath $scratch -Recurse -Force -ErrorAction SilentlyContinue
}
