Param(
    [switch]$Test,
    [switch]$Installer,
    # Package an existing build without compiling, e.g. to rebuild only the installer.
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
if ($Test -and $Installer) { throw "Only native builds may be packaged for installation." }
Set-Location $PSScriptRoot

if (!$SkipBuild) {
    $features = if ($Test) { "verify" } else { "native" }
    cargo build --release --locked --bin podlist --bin podlist-mcp --features $features -j 3
    if ($LASTEXITCODE -ne 0) { throw "GPUI build failed." }
    cargo build --release --locked --manifest-path ../cli/Cargo.toml --target-dir ../cli/target
    if ($LASTEXITCODE -ne 0) { throw "CLI build failed." }
}

$out = Join-Path $PSScriptRoot "target\PodList-GPUI-windows"
if (Test-Path $out) {
    Remove-Item -Recurse -Force $out
}
New-Item -ItemType Directory -Force -Path $out | Out-Null
Copy-Item -Force (Join-Path $PSScriptRoot "target\release\podlist.exe") $out
Copy-Item -Force (Join-Path $PSScriptRoot "target\release\podlist-mcp.exe") $out
Copy-Item -Force (Join-Path $PSScriptRoot "..\cli\target\release\podlist-cli.exe") $out
Copy-Item -Force (Join-Path $PSScriptRoot "assets\icons\LICENSE-lucide") $out
Copy-Item -Force (Join-Path $PSScriptRoot "..\..\LICENSE") $out
Copy-Item -Force (Join-Path $PSScriptRoot "packaging\windows\PodList.ico") $out
$module = Join-Path $out "PowerShell"
New-Item -ItemType Directory -Force -Path $module | Out-Null
Copy-Item -Recurse -Force (Join-Path $PSScriptRoot "packaging\windows\PodList") $module

if ($Installer) {
    $version = (cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version
    if (!$version) { throw "Missing GPUI package version." }
    $manifest = Import-PowerShellDataFile (Join-Path $PSScriptRoot "packaging\windows\PodList\PodList.psd1")
    if ($manifest.ModuleVersion -ne $version) {
        throw "PodList.psd1 ModuleVersion $($manifest.ModuleVersion) does not match package version $version."
    }
    $core = [version](($version -split '[-+]')[0])
    $numeric = "{0}.{1}.{2}.0" -f $core.Major, $core.Minor, [Math]::Max($core.Build, 0)
    makensis /V3 "/DVERSION=$version" "/DVERSION_NUMERIC=$numeric" packaging\windows.nsi
    if ($LASTEXITCODE -ne 0) { throw "Installer build failed." }
}
Write-Output $out
