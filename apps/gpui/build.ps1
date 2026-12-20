Param(
    [switch]$Test
)

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$features = if ($Test) { "verify" } else { "native" }
cargo build --release --locked --bin podlist --bin podlist-mcp --features $features -j 3

$out = Join-Path $PSScriptRoot "target\PodList-GPUI-windows"
if (Test-Path $out) {
    Remove-Item -Recurse -Force $out
}
New-Item -ItemType Directory -Force -Path $out | Out-Null
Copy-Item -Force (Join-Path $PSScriptRoot "target\release\podlist.exe") $out
Copy-Item -Force (Join-Path $PSScriptRoot "target\release\podlist-mcp.exe") $out
Write-Output $out
