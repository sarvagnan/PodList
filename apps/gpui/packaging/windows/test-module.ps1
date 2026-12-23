# Checks the PodList PowerShell module against a stand-in CLI. Needs no app,
# Library or install, and runs under PowerShell 7 on Windows, macOS or Linux.
$ErrorActionPreference = "Stop"
Set-StrictMode -Version 3.0
$work = Join-Path ([IO.Path]::GetTempPath()) ("podlist-module-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $work | Out-Null
$log = Join-Path $work "calls.txt"
$env:PODLIST_FAKE_LOG = $log

$views = '{"views":[{"id":"v1","name":"All","count":2,"active":true}],"has_more":false,"offset":0}'
$episodes = '{"episodes":[{"id":"e1","title":"One","podcast":"P"},{"id":"e2","title":"Two","podcast":"P"}],"has_more":false,"offset":0}'
if ($IsWindows -or $env:OS -eq "Windows_NT") {
    $fake = Join-Path $work "podlist.cmd"
    Set-Content -LiteralPath $fake -Encoding ascii -Value @"
@echo off
rem The redirect comes first: after "--limit 5" it would read as handle 5.
>>"%PODLIST_FAKE_LOG%" echo %*
if "%2"=="views" goto views
if "%2"=="search" goto episodes
if "%2"=="now-playing" goto fail
echo {"ok":true}
exit /b 0
:views
echo $views
exit /b 0
:episodes
echo $episodes
exit /b 0
:fail
echo podlist: command-line tool is off in Settings 1>&2
exit /b 1
"@
} else {
    $fake = Join-Path $work "podlist"
    Set-Content -LiteralPath $fake -Value @"
#!/bin/sh
printf '%s\n' "`$*" >> "`$PODLIST_FAKE_LOG"
case "`$2" in
  views) echo '$views' ;;
  search) echo '$episodes' ;;
  now-playing) echo 'podlist: command-line tool is off in Settings' >&2; exit 1 ;;
  *) echo '{"ok":true}' ;;
esac
"@
    chmod +x $fake
}
$env:PODLIST_CLI = $fake

function Check([bool]$condition, [string]$message) {
    if (!$condition) { throw "Check failed: $message. Last calls: $(@(Calls) -join ' | ')" }
}
# cmd.exe logs quoted arguments with their quotes; sh does not.
function Calls { @(Get-Content -LiteralPath $log | ForEach-Object { $_.Replace('"', '').Trim() }) }

try {
    Import-Module (Join-Path $PSScriptRoot "PodList") -Force
    Check (@(Get-Command -Module PodList).Count -eq 13) "13 exported commands"

    $view = @(Get-PodListView -Limit 5)
    Check ($view.Count -eq 1 -and $view[0].id -eq "v1") "views are objects"
    Check ($view[0].PSObject.TypeNames[0] -eq "PodList.View") "views carry a type name"
    Check (@(Calls)[-1] -eq "--json views --offset 0 --limit 5") "views paging arguments"

    $found = @(Search-PodList "space talk")
    Check ($found.Count -eq 2) "search returns Episodes"
    Check (@(Calls)[-1] -eq "--json search space talk --offset 0 --limit 100") "search arguments"

    $found | Add-PodListPlaylistEntry -Playlist p1 -Next | Out-Null
    Check (@(Calls)[-1] -eq "--json playlist add e1 e2 --playlist p1 --next") "piped Episodes are added in order in one call"

    Set-PodListEpisode e1, e2 -Starred $false -Played $true | Out-Null
    Check (@(Calls)[-2] -eq "--json episode unstar e1 e2") "unstar"
    Check (@(Calls)[-1] -eq "--json episode played e1 e2") "played"

    Move-PodListPlayhead Forward | Out-Null
    Check (@(Calls)[-1] -eq "--json skip forward") "skip forward"
    Start-PodListPlayback e2 -Playlist p1 | Out-Null
    Check (@(Calls)[-1] -eq "--json play e2 --playlist p1") "play in Playlist"
    $before = @(Calls).Count
    Start-PodListPlayback e1 -WhatIf
    Check (@(Calls).Count -eq $before) "-WhatIf does not call the CLI"

    $message = $null
    try { Get-PodListNowPlaying | Out-Null } catch { $message = "$_" }
    Check ($message -like "*command-line tool is off*") "CLI errors become PowerShell errors (got '$message')"

    $threw = $false
    try { Open-PodListLink "https://example.com" } catch { $threw = $true }
    Check $threw "only podlist:// links open"

    # Exercise discovery with both executable names present, without launching anything.
    Remove-Module PodList
    Remove-Item Env:\PODLIST_CLI
    $modules = New-Item -ItemType Directory -Path (Join-Path $work "PowerShell")
    Copy-Item -Recurse -LiteralPath (Join-Path $PSScriptRoot "PodList") -Destination $modules.FullName
    $module = Import-Module (Join-Path $modules.FullName "PodList") -Force -PassThru
    $common = Join-Path $work "podlist.exe"
    $portable = Join-Path $work "podlist-cli.exe"
    $installed = Join-Path $work "podlist-gpui.exe"
    New-Item -ItemType File -Path $common, $portable | Out-Null
    Check ((& $module { Get-PodListCliPath }) -eq $portable) "portable CLI"
    Check ((& $module { Get-PodListAppPath }) -eq $common) "portable GUI"
    Move-Item -LiteralPath $portable -Destination $installed
    Check ((& $module { Get-PodListCliPath }) -eq $common) "installed CLI"
    Check ((& $module { Get-PodListAppPath }) -eq $installed) "installed GUI"
    # The stand-in failed once on purpose. CI ends a step with the last program's exit code.
    $global:LASTEXITCODE = 0
    Write-Output "PodList PowerShell module checks passed."
} finally {
    Remove-Module PodList -ErrorAction SilentlyContinue
    Remove-Item Env:\PODLIST_CLI, Env:\PODLIST_FAKE_LOG -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
