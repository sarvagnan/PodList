# PowerShell commands for the running PodList desktop app. Each command runs
# the shared CLI once with --json and returns its structured result as objects.
# Enable Command-Line Tool in Settings > Automation. Nothing here opens the Library
# database directly or retries an edit.

Set-StrictMode -Version 3.0

function Get-PodListCliPath {
    if ($env:PODLIST_CLI) { return $env:PODLIST_CLI }
    # In the portable layout podlist.exe is the GUI, so only use it as the
    # command when its installed GUI sibling is present.
    $installed = Join-Path $PSScriptRoot '..\..\podlist.exe'
    if ((Test-Path -LiteralPath (Join-Path $PSScriptRoot '..\..\podlist-gpui.exe')) -and (Test-Path -LiteralPath $installed)) {
        return (Resolve-Path -LiteralPath $installed).ProviderPath
    }
    $portable = Join-Path $PSScriptRoot '..\..\podlist-cli.exe'
    if (Test-Path -LiteralPath $portable) { return (Resolve-Path -LiteralPath $portable).ProviderPath }
    throw 'PodList command-line control was not found. Reinstall PodList or set PODLIST_CLI to podlist.exe.'
}

function Get-PodListAppPath {
    $app = Join-Path $PSScriptRoot '..\..\podlist-gpui.exe'
    if (Test-Path -LiteralPath $app) { return (Resolve-Path -LiteralPath $app).ProviderPath }
    # The portable folder keeps the app as podlist.exe beside podlist-cli.exe.
    $portable = Join-Path $PSScriptRoot '..\..\podlist.exe'
    if ((Test-Path -LiteralPath $portable) -and (Test-Path -LiteralPath (Join-Path $PSScriptRoot '..\..\podlist-cli.exe'))) {
        return (Resolve-Path -LiteralPath $portable).ProviderPath
    }
    throw 'PodList was not found beside this module.'
}

function Invoke-PodListCli {
    [CmdletBinding()]
    param([Parameter(Mandatory)][string[]]$Arguments)
    $cli = Get-PodListCliPath
    # Windows PowerShell 5.1 turns redirected stderr into a terminating error
    # under Stop. Collect it instead and report the CLI's own message below.
    $ErrorActionPreference = 'Continue'
    $output = & $cli --json @Arguments 2>&1
    $code = $LASTEXITCODE
    $errors = @($output | Where-Object { $_ -is [System.Management.Automation.ErrorRecord] })
    $text = (@($output | Where-Object { $_ -isnot [System.Management.Automation.ErrorRecord] }) -join "`n").Trim()
    if ($code -ne 0) {
        $message = ($errors | ForEach-Object { $_.ToString() }) -join ' '
        if (!$message) { $message = "podlist exited with code $code." }
        throw $message.Trim()
    }
    if (!$text) { return $null }
    return $text | ConvertFrom-Json
}

function Add-PodListType {
    param($Items, [string]$TypeName)
    foreach ($item in @($Items)) {
        if ($null -eq $item) { continue }
        $item.PSObject.TypeNames.Insert(0, $TypeName)
        $item
    }
}

function Get-PageArgument([int]$Offset, [int]$Limit) {
    return @('--offset', "$Offset", '--limit', "$Limit")
}

function Get-PodListView {
    [CmdletBinding()]
    param([ValidateRange(0, 1000000)][int]$Offset = 0, [ValidateRange(1, 200)][int]$Limit = 100)
    $result = Invoke-PodListCli (@('views') + (Get-PageArgument $Offset $Limit))
    Add-PodListType $result.views 'PodList.View'
}

function Get-PodListPlaylist {
    [CmdletBinding()]
    param([ValidateRange(0, 1000000)][int]$Offset = 0, [ValidateRange(1, 200)][int]$Limit = 100)
    $result = Invoke-PodListCli (@('playlists') + (Get-PageArgument $Offset $Limit))
    Add-PodListType $result.playlists 'PodList.Playlist'
}

function Get-PodListEpisode {
    [CmdletBinding(DefaultParameterSetName = 'View')]
    param(
        [Parameter(Mandatory, ParameterSetName = 'View')]
        [Alias('ViewId')][string]$View,
        [Parameter(Mandatory, ParameterSetName = 'Playlist')]
        [Alias('PlaylistId')][string]$Playlist,
        [ValidateRange(0, 1000000)][int]$Offset = 0,
        [ValidateRange(1, 200)][int]$Limit = 100
    )
    $source = if ($PSCmdlet.ParameterSetName -eq 'View') { @('--view', $View) } else { @('--playlist', $Playlist) }
    $result = Invoke-PodListCli (@('episodes') + $source + (Get-PageArgument $Offset $Limit))
    Add-PodListType $result.episodes 'PodList.Episode'
}

function Search-PodList {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory, Position = 0)][ValidateNotNullOrEmpty()][string]$Query,
        [ValidateRange(0, 1000000)][int]$Offset = 0,
        [ValidateRange(1, 200)][int]$Limit = 100
    )
    $result = Invoke-PodListCli (@('search', $Query) + (Get-PageArgument $Offset $Limit))
    Add-PodListType $result.episodes 'PodList.Episode'
}

function Get-PodListNowPlaying {
    [CmdletBinding()]
    param()
    Add-PodListType (Invoke-PodListCli @('now-playing')) 'PodList.NowPlaying'
}

function Start-PodListPlayback {
    [CmdletBinding(SupportsShouldProcess)]
    param(
        [Parameter(Position = 0, ValueFromPipelineByPropertyName)][Alias('Id', 'EpisodeId')][string]$Episode,
        [Alias('PlaylistId')][string]$Playlist
    )
    process {
        if ($Playlist -and !$Episode) { throw 'Supply -Episode with -Playlist.' }
        $arguments = @('play')
        if ($Episode) { $arguments += $Episode }
        if ($Playlist) { $arguments += @('--playlist', $Playlist) }
        if ($PSCmdlet.ShouldProcess($(if ($Episode) { $Episode } else { 'current Episode' }), 'Play')) {
            Invoke-PodListCli $arguments
        }
    }
}

function Suspend-PodListPlayback {
    [CmdletBinding()]
    param()
    Invoke-PodListCli @('pause')
}

function Switch-PodListPlayback {
    [CmdletBinding()]
    param()
    Invoke-PodListCli @('toggle')
}

function Move-PodListPlayhead {
    [CmdletBinding()]
    param([Parameter(Mandatory, Position = 0)][ValidateSet('Back', 'Forward')][string]$Direction)
    Invoke-PodListCli @('skip', $Direction.ToLowerInvariant())
}

function Add-PodListPlaylistEntry {
    [CmdletBinding(SupportsShouldProcess)]
    param(
        [Parameter(Mandatory, Position = 0, ValueFromPipelineByPropertyName)][Alias('Id', 'EpisodeId')][string[]]$Episode,
        [Alias('PlaylistId')][string]$Playlist,
        [switch]$Next
    )
    begin { $ids = [System.Collections.Generic.List[string]]::new() }
    process { foreach ($id in $Episode) { $ids.Add($id) } }
    end {
        if ($ids.Count -eq 0) { return }
        if ($ids.Count -gt 200) { throw 'Add at most 200 Episodes at once.' }
        $arguments = @('playlist', 'add') + $ids
        if ($Playlist) { $arguments += @('--playlist', $Playlist) }
        if ($Next) { $arguments += '--next' }
        $target = if ($Playlist) { "Playlist $Playlist" } else { 'the active Playlist' }
        if ($PSCmdlet.ShouldProcess($target, "Add $($ids.Count) Episodes")) { Invoke-PodListCli $arguments }
    }
}

function Set-PodListEpisode {
    [CmdletBinding(SupportsShouldProcess)]
    param(
        [Parameter(Mandatory, Position = 0, ValueFromPipelineByPropertyName)][Alias('Id', 'EpisodeId')][string[]]$Episode,
        [bool]$Starred,
        [bool]$Played
    )
    begin { $ids = [System.Collections.Generic.List[string]]::new() }
    process { foreach ($id in $Episode) { $ids.Add($id) } }
    end {
        if ($ids.Count -eq 0) { return }
        if ($ids.Count -gt 200) { throw 'Change at most 200 Episodes at once.' }
        $changes = @()
        if ($PSBoundParameters.ContainsKey('Starred')) { $changes += $(if ($Starred) { 'star' } else { 'unstar' }) }
        if ($PSBoundParameters.ContainsKey('Played')) { $changes += $(if ($Played) { 'played' } else { 'unplayed' }) }
        if ($changes.Count -eq 0) { throw 'Supply -Starred or -Played.' }
        foreach ($change in $changes) {
            if ($PSCmdlet.ShouldProcess("$($ids.Count) Episodes", "Mark $change")) {
                Invoke-PodListCli (@('episode', $change) + $ids)
            }
        }
    }
}

function Open-PodListLink {
    [CmdletBinding()]
    param([Parameter(Mandatory, Position = 0, ValueFromPipeline)][string]$Link)
    process {
        if ($Link -notmatch '^podlist://[^\s]+$') { throw 'Supply a podlist:// link.' }
        Start-Process -FilePath (Get-PodListAppPath) -ArgumentList ('"{0}"' -f $Link)
    }
}

function Import-PodListOpml {
    [CmdletBinding()]
    param([Parameter(Mandatory, Position = 0, ValueFromPipelineByPropertyName)][Alias('FullName')][string]$Path)
    process {
        $file = (Resolve-Path -LiteralPath $Path -ErrorAction Stop).ProviderPath
        if ([IO.Path]::GetExtension($file) -ne '.opml') { throw 'Supply an .opml file.' }
        # PodList shows the subscriptions for review before importing anything.
        Start-Process -FilePath (Get-PodListAppPath) -ArgumentList ('"{0}"' -f $file)
    }
}

Export-ModuleMember -Function @(
    'Get-PodListView', 'Get-PodListPlaylist', 'Get-PodListEpisode', 'Search-PodList',
    'Get-PodListNowPlaying', 'Start-PodListPlayback', 'Suspend-PodListPlayback',
    'Switch-PodListPlayback', 'Move-PodListPlayhead', 'Add-PodListPlaylistEntry',
    'Set-PodListEpisode', 'Open-PodListLink', 'Import-PodListOpml'
)
