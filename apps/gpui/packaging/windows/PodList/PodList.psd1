@{
    RootModule = 'PodList.psm1'
    ModuleVersion = '0.1.0'
    GUID = '5c3f0d52-8f0e-4c0a-9a43-3e5f8f7c1b2d'
    Author = 'PodList Contributors'
    Description = 'Control the running PodList desktop app from PowerShell.'
    PowerShellVersion = '5.1'
    CompatiblePSEditions = @('Desktop', 'Core')
    FunctionsToExport = @(
        'Get-PodListView', 'Get-PodListPlaylist', 'Get-PodListEpisode', 'Search-PodList',
        'Get-PodListNowPlaying', 'Start-PodListPlayback', 'Suspend-PodListPlayback',
        'Switch-PodListPlayback', 'Move-PodListPlayhead', 'Add-PodListPlaylistEntry',
        'Set-PodListEpisode', 'Open-PodListLink', 'Import-PodListOpml'
    )
    CmdletsToExport = @()
    VariablesToExport = @()
    AliasesToExport = @()
}
