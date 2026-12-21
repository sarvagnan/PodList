; Build with build.ps1 -Installer. Per-user install: no administrator, no PATH
; changes. The Library lives in %LOCALAPPDATA%\PodList and is never touched.
;
; Registrations are additive and per-user. PodList adds itself to Open With for
; .opml and to Default Apps, but never replaces the .opml default. It claims
; podlist:// only when no other app handles it, or with /ClaimLinks, in which
; case uninstall restores the previous handler. Uninstall removes only values
; that still point at this install. See packaging/windows/README.md.
Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include "LogicLib.nsh"
!include "FileFunc.nsh"

!if ${NSIS_PACKEDVERSION} < 0x03006000
    !error "NSIS 3.06 or later is required for DeleteRegKey /ifnosubkeys /ifnovalues."
!endif
!ifndef VERSION
    !error "Pass /DVERSION=<package version>."
!endif
!ifndef VERSION_NUMERIC
    !error "Pass /DVERSION_NUMERIC=<major.minor.patch.0>."
!endif
!ifndef BIN
    !define BIN "..\target\PodList-GPUI-windows"
!endif
!ifndef OUTFILE
    !define OUTFILE "..\target\PodList-Setup-${VERSION}.exe"
!endif

!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\PodListGPUI"
!define APP_PATHS "Software\Microsoft\Windows\CurrentVersion\App Paths\podlist-gpui.exe"
!define CLASSES "Software\Classes"
!define APP_KEY "Software\PodList\GPUI"
!define APP_EXE "podlist-gpui.exe"
!define OPML_PROGID "PodList.GPUI.OPML"
!define LINK_PROGID "PodList.GPUI.Link"
!define REGISTERED_NAME "PodList GPUI"
!define SHCNE_ASSOCCHANGED 0x08000000

Name "PodList"
VIProductVersion "${VERSION_NUMERIC}"
VIFileVersion "${VERSION_NUMERIC}"
VIAddVersionKey "ProductName" "PodList"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "PodList Setup"
VIAddVersionKey "CompanyName" "PodList Contributors"
VIAddVersionKey "LegalCopyright" "PodList Contributors"
OutFile "${OUTFILE}"
Icon "windows\PodList.ico"
UninstallIcon "windows\PodList.ico"
InstallDir "$LOCALAPPDATA\Programs\PodList"
; Upgrades reuse the existing folder unless /D= is given.
InstallDirRegKey HKCU "${UNINSTALL}" "InstallLocation"
ShowInstDetails show
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Var Command

; A running executable cannot be opened for writing. Ask the user to quit PodList,
; and fail with exit code 2 when silent instead of half-replacing files.
!macro RequireClosed FILE
    ${If} ${FileExists} "${FILE}"
        ${Do}
            ClearErrors
            FileOpen $0 "${FILE}" a
            ${IfNot} ${Errors}
                FileClose $0
                ${ExitDo}
            ${EndIf}
            ${IfNot} ${Cmd} `MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Quit PodList and any tool using PodList command-line control, then choose Retry." /SD IDCANCEL IDRETRY`
                DetailPrint "${FILE} is in use."
                SetErrorLevel 2
                Quit
            ${EndIf}
        ${Loop}
    ${EndIf}
!macroend

!macro RequireAllClosed
    !insertmacro RequireClosed "$INSTDIR\${APP_EXE}"
    !insertmacro RequireClosed "$INSTDIR\podlist.exe"
    !insertmacro RequireClosed "$INSTDIR\podlist-mcp.exe"
!macroend

Function RegisterOpml
    WriteRegStr HKCU "${CLASSES}\${OPML_PROGID}" "" "OPML Podcast Subscriptions"
    WriteRegStr HKCU "${CLASSES}\${OPML_PROGID}\DefaultIcon" "" '"$INSTDIR\PodList.ico"'
    WriteRegStr HKCU "${CLASSES}\${OPML_PROGID}\shell\open\command" "" $Command
    ; An Open With entry only. The .opml default and other entries stay as they are.
    WriteRegStr HKCU "${CLASSES}\.opml\OpenWithProgids" "${OPML_PROGID}" ""
    WriteRegStr HKCU "${CLASSES}\Applications\${APP_EXE}" "FriendlyAppName" "PodList"
    WriteRegStr HKCU "${CLASSES}\Applications\${APP_EXE}\DefaultIcon" "" '"$INSTDIR\PodList.ico"'
    WriteRegStr HKCU "${CLASSES}\Applications\${APP_EXE}\SupportedTypes" ".opml" ""
    WriteRegStr HKCU "${CLASSES}\Applications\${APP_EXE}\shell\open\command" "" $Command
FunctionEnd

; Settings > Default apps lists PodList for .opml and podlist:// through these.
Function RegisterCapabilities
    WriteRegStr HKCU "${CLASSES}\${LINK_PROGID}" "" "URL:PodList Link"
    WriteRegStr HKCU "${CLASSES}\${LINK_PROGID}" "URL Protocol" ""
    WriteRegStr HKCU "${CLASSES}\${LINK_PROGID}\DefaultIcon" "" '"$INSTDIR\PodList.ico"'
    WriteRegStr HKCU "${CLASSES}\${LINK_PROGID}\shell\open\command" "" $Command
    WriteRegStr HKCU "${APP_KEY}\Capabilities" "ApplicationName" "PodList"
    WriteRegStr HKCU "${APP_KEY}\Capabilities" "ApplicationIcon" '"$INSTDIR\PodList.ico"'
    WriteRegStr HKCU "${APP_KEY}\Capabilities" "ApplicationDescription" "Play and manage podcasts."
    WriteRegStr HKCU "${APP_KEY}\Capabilities\FileAssociations" ".opml" "${OPML_PROGID}"
    WriteRegStr HKCU "${APP_KEY}\Capabilities\URLAssociations" "podlist" "${LINK_PROGID}"
    WriteRegStr HKCU "Software\RegisteredApplications" "${REGISTERED_NAME}" "${APP_KEY}\Capabilities"
    WriteRegStr HKCU "${APP_PATHS}" "" "$INSTDIR\${APP_EXE}"
    WriteRegStr HKCU "${APP_PATHS}" "Path" "$INSTDIR"
FunctionEnd

; Windows falls back to Software\Classes\podlist when the user picked no default.
Function RegisterLink
    ReadRegStr $1 HKCU "${CLASSES}\podlist\shell\open\command" ""
    ${GetParameters} $2
    ClearErrors
    ${GetOptions} $2 "/ClaimLinks" $3
    ${If} ${Errors}
        StrCpy $3 0
    ${Else}
        StrCpy $3 1
    ${EndIf}
    ${If} $1 == ""
    ${OrIf} $1 == $Command
        DeleteRegValue HKCU "${APP_KEY}" "LinksDeferred"
    ${ElseIf} $3 == 1
        ; Keep the first handler that was replaced, so repeated upgrades cannot lose it.
        ReadRegStr $4 HKCU "${APP_KEY}" "PreviousLinkCommand"
        ${If} $4 == ""
            WriteRegStr HKCU "${APP_KEY}" "PreviousLinkCommand" $1
            ReadRegStr $4 HKCU "${CLASSES}\podlist\DefaultIcon" ""
            WriteRegStr HKCU "${APP_KEY}" "PreviousLinkIcon" $4
        ${EndIf}
        DeleteRegValue HKCU "${APP_KEY}" "LinksDeferred"
    ${Else}
        DetailPrint "podlist:// links stay with $1. Rerun with /ClaimLinks or choose PodList in Default apps."
        WriteRegDWORD HKCU "${APP_KEY}" "LinksDeferred" 1
        Return
    ${EndIf}
    WriteRegStr HKCU "${CLASSES}\podlist" "" "URL:PodList Link"
    WriteRegStr HKCU "${CLASSES}\podlist" "URL Protocol" ""
    WriteRegStr HKCU "${CLASSES}\podlist\DefaultIcon" "" '"$INSTDIR\PodList.ico"'
    WriteRegStr HKCU "${CLASSES}\podlist\shell\open\command" "" $Command
FunctionEnd

Section "PodList"
    !insertmacro RequireAllClosed
    SetOutPath "$INSTDIR"
    SetOverwrite on
    File /oname=${APP_EXE} "${BIN}\podlist.exe"
    File /oname=podlist.exe "${BIN}\podlist-cli.exe"
    File "${BIN}\podlist-mcp.exe"
    File "${BIN}\LICENSE-lucide"
    File "${BIN}\LICENSE"
    File "windows\PodList.ico"
    SetOutPath "$INSTDIR\PowerShell\PodList"
    File "windows\PodList\PodList.psd1"
    File "windows\PodList\PodList.psm1"
    SetOutPath "$INSTDIR"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\PodList.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\PodList.ico" 0 SW_SHOWNORMAL "" "Play and manage podcasts"

    StrCpy $Command '"$INSTDIR\${APP_EXE}" "%1"'
    Call RegisterOpml
    Call RegisterCapabilities
    Call RegisterLink
    WriteRegStr HKCU "${APP_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${APP_KEY}" "Version" "${VERSION}"

    WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "PodList"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINSTALL}" "Publisher" "PodList Contributors"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" '"$INSTDIR\PodList.ico"'
    WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
    WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
    ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
    IntFmt $0 "0x%08X" $0
    WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" "$0"
    System::Call 'shell32::SHChangeNotify(i ${SHCNE_ASSOCCHANGED}, i 0, p 0, p 0)'
SectionEnd

; Remove a value only while it still names this install.
!macro DeleteOwnedKey KEY
    ReadRegStr $1 HKCU "${KEY}\shell\open\command" ""
    ${If} $1 == $Command
        DeleteRegKey HKCU "${KEY}"
    ${EndIf}
!macroend

Function un.UnregisterLink
    ReadRegStr $1 HKCU "${CLASSES}\podlist\shell\open\command" ""
    ${If} $1 != $Command
        Return
    ${EndIf}
    ReadRegStr $2 HKCU "${APP_KEY}" "PreviousLinkCommand"
    ${If} $2 == ""
        DeleteRegKey HKCU "${CLASSES}\podlist"
        Return
    ${EndIf}
    WriteRegStr HKCU "${CLASSES}\podlist\shell\open\command" "" $2
    ReadRegStr $3 HKCU "${APP_KEY}" "PreviousLinkIcon"
    ${If} $3 == ""
        DeleteRegKey HKCU "${CLASSES}\podlist\DefaultIcon"
    ${Else}
        WriteRegStr HKCU "${CLASSES}\podlist\DefaultIcon" "" $3
    ${EndIf}
FunctionEnd

Section "Uninstall"
    !insertmacro RequireAllClosed
    StrCpy $Command '"$INSTDIR\${APP_EXE}" "%1"'
    Call un.UnregisterLink
    ReadRegStr $1 HKCU "${CLASSES}\${OPML_PROGID}\shell\open\command" ""
    ${If} $1 == $Command
        DeleteRegValue HKCU "${CLASSES}\.opml\OpenWithProgids" "${OPML_PROGID}"
        DeleteRegKey /ifnosubkeys /ifnovalues HKCU "${CLASSES}\.opml\OpenWithProgids"
        DeleteRegKey /ifnosubkeys /ifnovalues HKCU "${CLASSES}\.opml"
    ${EndIf}
    !insertmacro DeleteOwnedKey "${CLASSES}\${OPML_PROGID}"
    !insertmacro DeleteOwnedKey "${CLASSES}\${LINK_PROGID}"
    !insertmacro DeleteOwnedKey "${CLASSES}\Applications\${APP_EXE}"
    ReadRegStr $1 HKCU "${APP_PATHS}" ""
    ${If} $1 == "$INSTDIR\${APP_EXE}"
        DeleteRegKey HKCU "${APP_PATHS}"
    ${EndIf}
    ReadRegStr $1 HKCU "${APP_KEY}" "InstallLocation"
    ${If} $1 == $INSTDIR
        DeleteRegValue HKCU "Software\RegisteredApplications" "${REGISTERED_NAME}"
        DeleteRegKey HKCU "${APP_KEY}"
        DeleteRegKey /ifnosubkeys /ifnovalues HKCU "Software\PodList"
    ${EndIf}

    Delete "$SMPROGRAMS\PodList.lnk"
    Delete "$INSTDIR\${APP_EXE}"
    Delete "$INSTDIR\podlist.exe"
    Delete "$INSTDIR\podlist-mcp.exe"
    Delete "$INSTDIR\LICENSE-lucide"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\PodList.ico"
    Delete "$INSTDIR\PowerShell\PodList\PodList.psd1"
    Delete "$INSTDIR\PowerShell\PodList\PodList.psm1"
    RMDir "$INSTDIR\PowerShell\PodList"
    RMDir "$INSTDIR\PowerShell"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
    ReadRegStr $1 HKCU "${UNINSTALL}" "InstallLocation"
    ${If} $1 == $INSTDIR
        DeleteRegKey HKCU "${UNINSTALL}"
    ${EndIf}
    System::Call 'shell32::SHChangeNotify(i ${SHCNE_ASSOCCHANGED}, i 0, p 0, p 0)'
SectionEnd
