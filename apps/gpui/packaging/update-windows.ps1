# Update an installed PodList from a downloaded installer. The installer reuses
# the existing folder and keeps the Library, settings and link choices. PodList
# has no automatic updater yet.
#
#   .\update-windows.ps1 -Setup .\PodList-Setup-0.2.0.exe -Sha256 <published hash>
Param(
    [Parameter(Mandatory)][string]$Setup,
    # The SHA-256 published with the release. Required unless -SkipHash.
    [string]$Sha256,
    [switch]$SkipHash,
    # Development builds are unsigned. Releases must carry a valid signature.
    [switch]$AllowUnsigned,
    [switch]$AllowDowngrade
)

$ErrorActionPreference = "Stop"
$Setup = (Resolve-Path -LiteralPath $Setup).ProviderPath
$entry = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PodListGPUI"

if (!$SkipHash) {
    if (!$Sha256) { throw "Supply -Sha256 from the release notes, or -SkipHash for a local build." }
    $actual = (Get-FileHash -LiteralPath $Setup -Algorithm SHA256).Hash
    if ($actual -ne $Sha256.Trim().ToUpperInvariant()) { throw "SHA-256 mismatch: $actual" }
}
$signature = Get-AuthenticodeSignature -LiteralPath $Setup
if ($signature.Status -ne "Valid" -and !$AllowUnsigned) {
    throw "The installer signature is $($signature.Status). Use -AllowUnsigned only for a build you made."
}
$next = (Get-Item -LiteralPath $Setup).VersionInfo.ProductVersion
$installed = (Get-ItemProperty -LiteralPath $entry -ErrorAction SilentlyContinue).DisplayVersion
if ($installed -and $next -and !$AllowDowngrade) {
    $parse = { param($v) [version](($v -split '[-+]')[0]) }
    if ((& $parse $next) -lt (& $parse $installed)) { throw "Installer $next is older than installed $installed." }
}

$proc = Start-Process -FilePath $Setup -ArgumentList "/S" -Wait -PassThru
switch ($proc.ExitCode) {
    0 { }
    2 { throw "PodList or its command-line control is running. Quit it and try again." }
    default { throw "The installer exited with code $($proc.ExitCode)." }
}
$now = (Get-ItemProperty -LiteralPath $entry).DisplayVersion
Write-Output "PodList $now is installed."
