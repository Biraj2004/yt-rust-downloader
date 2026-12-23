<# :
@echo off
setlocal EnableDelayedExpansion
title YT Rust Downloader Suite - All Tools Installer ^& PATH Manager - by Biraj2004
cd /d "%~dp0"

:: =======================================================================================================
:: GitHub      : https://github.com/Biraj2004
:: Developer   : Biraj
:: Description : Complete audit, installer, updater, SHA-256 verifier, and Windows System/User PATH manager
::               for all software used by YT Rust Downloader (Biraj2004/yt-rust-downloader):
::                 1. yt-dlp             (yt-dlp.exe / yt-dlp_arm64.exe)       [Core extractor engine]
::                 2. FFmpeg Suite       (ffmpeg.exe, ffprobe.exe, ffplay.exe) [Media mux/transcode]
::                 3. Deno               (deno.exe, min v2.3.0)                [Primary JS runtime]
::                 4. Node.js LTS        (node.exe, npm, npx, min v22.0.0)     [Fallback JS runtime]
::                 5. YT Rust Downloader (yt-rust-downloader.exe)              [Desktop application]
::               - Runs a read-only audit FIRST without requesting Administrator privileges.
::               - Only requests UAC elevation when installs/updates or System Environment PATH (HKLM)
::                 edits are actually needed (or falls back cleanly to User PATH with --user-path).
::               - Resolves latest official releases dynamically without hitting GitHub API rate limits.
::               - Verifies official SHA-256 checksums and file headers prior to atomic installation.
::               - Safely updates HKLM System Path (default) or HKCU User Path while preserving
::                 REG_EXPAND_SZ variables (%SystemRoot%, %USERPROFILE%, etc.) + WM_SETTINGCHANGE.
::               - Interactive safety confirmation gates protect against unintended downloads or edits.
::               - CLI flags: --audit | --all | --path-only | --tools a,b | --user-path | --yes | --help
:: =======================================================================================================

where powershell >nul 2>&1
if errorlevel 1 (
    echo [ERROR] PowerShell was not found on this system. Cannot continue.
    echo.
    pause
    exit /b 1
)

set "YT_TOOLS_BAT_PATH=%~f0"
powershell -NoProfile -NoLogo -ExecutionPolicy Bypass -Command "& ([scriptblock]::Create([System.IO.File]::ReadAllText('%~f0')))" %*
set "PS_EXIT=!ERRORLEVEL!"

echo -------------------------------------------------------------------------------------------------------
echo =======================================================================================================
echo [FINISHED] Script execution finished. GitHub: https://github.com/Biraj2004
echo =======================================================================================================
echo.
if "%~1"=="" pause
endlocal & exit /b %PS_EXIT%
#>

$ErrorActionPreference = 'Stop'
try {
    $Host.UI.RawUI.WindowTitle = 'YT Rust Downloader Suite - All Tools Installer & PATH Manager - by Biraj2004'
} catch { }

# Ensure TLS 1.2+ for all HTTPS downloads/checks
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    if ([Enum]::GetNames([Net.SecurityProtocolType]) -contains 'Tls13') {
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls13
    }
} catch { }

$script:DividerHeavy = '=' * 103
$script:DividerLight = '-' * 103
$script:ActiveTempRoot = $null
$script:BatchFilePath  = '%~f0'
$script:KeepOpen       = $false

function Exit-Script {
    param([int]$Code = 0)
    if ($script:ActiveTempRoot -and (Test-Path -LiteralPath $script:ActiveTempRoot)) {
        Remove-Item -LiteralPath $script:ActiveTempRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
    if ($script:KeepOpen) {
        Write-Host ''
        try { Read-Host 'Press Enter to close this elevated window' | Out-Null } catch { }
    }
    [System.Environment]::Exit($Code)
}

# -----------------------------------------------------------------------------
# 0. Runtime Configuration, Privilege Check & Safe Sandbox Hooks
# -----------------------------------------------------------------------------
$script:IsAdmin = $false
try {
    $principal = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    $script:IsAdmin = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
} catch { }

$script:UserRegSubKey = if ($env:YT_TOOLS_REG_SUBKEY) { $env:YT_TOOLS_REG_SUBKEY } else { 'Environment' }
$script:SysRegSubKey  = if ($env:YT_TOOLS_SYS_REG_SUBKEY) { $env:YT_TOOLS_SYS_REG_SUBKEY } else { 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment' }
$script:SysRegInHkcu  = [bool]$env:YT_TOOLS_SYS_REG_SUBKEY
$script:CustomRoot    = if ($env:YT_TOOLS_ROOT) { $env:YT_TOOLS_ROOT.Trim() } else { $null }
$script:LocalAppData  = if ($script:CustomRoot) { Join-Path $script:CustomRoot 'LocalAppData' } else { $env:LOCALAPPDATA }
$script:UserProfile   = if ($script:CustomRoot) { Join-Path $script:CustomRoot 'UserProfile' }  else { $env:USERPROFILE }
$script:ProgramFiles  = if ($script:CustomRoot) { Join-Path $script:CustomRoot 'ProgramFiles' } elseif ($env:ProgramFiles) { $env:ProgramFiles } else { 'C:\Program Files' }
$script:ProgramData   = if ($script:CustomRoot) { Join-Path $script:CustomRoot 'ProgramData' } elseif ($env:ProgramData) { $env:ProgramData } else { 'C:\ProgramData' }
$script:TargetScope   = 'Machine'  # Machine (System PATH HKLM, default) | User (HKCU fallback)
$script:CanWriteSysDirect = $script:IsAdmin -or ([bool]$script:CustomRoot -and $script:SysRegInHkcu)

# Detect Windows architecture (X64 vs Arm64)
$script:IsArm64 = $false
try {
    $arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
    if ($arch -eq 'Arm64') { $script:IsArm64 = $true }
} catch {
    if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { $script:IsArm64 = $true }
}

# Check optional helper binaries
$script:HasCurl = [bool](Get-Command 'curl.exe' -ErrorAction SilentlyContinue)
try { Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction SilentlyContinue } catch { }

# Win32 SendMessageTimeoutW for WM_SETTINGCHANGE broadcast
if (-not ('WinEnvBroadcast' -as [type])) {
    try {
        Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class WinEnvBroadcast {
    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Auto)]
    public static extern IntPtr SendMessageTimeout(
        IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam,
        uint fuFlags, uint uTimeout, out UIntPtr lpdwResult
    );
    public static void NotifyEnvironmentChanged() {
        UIntPtr res;
        SendMessageTimeout((IntPtr)0xffff, 0x001A, UIntPtr.Zero, "Environment", 0x0002, 5000, out res);
    }
}
'@
    } catch { }
}

# -----------------------------------------------------------------------------
# 1. Visual Banner & CLI Arguments
# -----------------------------------------------------------------------------
function Show-Banner {
    $privLabel = if ($script:IsAdmin) { 'Administrator (Elevated)' } else { 'Standard User (UAC only if System PATH edits needed)' }
    $scopeLabel = if ($script:TargetScope -eq 'Machine') {
        if ($script:SysRegInHkcu) { 'System PATH (Sandbox HKCU\' + $script:SysRegSubKey + ')' } else { 'System Environment Variable PATH (HKLM) + %ProgramData%\YT-Downloader-Tools' }
    } else {
        'User Environment Variable PATH (HKCU\' + $script:UserRegSubKey + ') + %LOCALAPPDATA%'
    }

    Write-Host $script:DividerHeavy -ForegroundColor Cyan
    Write-Host '          YT RUST DOWNLOADER SUITE - ALL TOOLS INSTALLER, UPDATER & ENV PATH MANAGER' -ForegroundColor Cyan
    Write-Host '                                   Developed by : Biraj' -ForegroundColor Gray
    Write-Host '                                   GitHub       : https://github.com/Biraj2004' -ForegroundColor Gray
    Write-Host $script:DividerHeavy -ForegroundColor Cyan
    Write-Host ''
    Write-Host ('[INFO] Working Folder   : ' + (Get-Location).Path) -ForegroundColor White
    Write-Host ('[INFO] OS Architecture  : ' + $(if ($script:IsArm64) { 'ARM64 (Windows)' } else { 'x64 (Windows)' })) -ForegroundColor White
    Write-Host ('[INFO] Privilege Level  : ' + $privLabel) -ForegroundColor White
    Write-Host ('[INFO] Managed Software : yt-dlp, FFmpeg Suite (ffmpeg/ffprobe/ffplay), Deno, Node.js LTS, YT Rust Downloader') -ForegroundColor White
    Write-Host ('[INFO] PATH Scope       : ' + $scopeLabel) -ForegroundColor White
    Write-Host ('[INFO] Verification     : Official release feeds + strict SHA-256 checksum & REG_EXPAND_SZ preservation') -ForegroundColor White
    Write-Host ''
}

function Show-Help {
    Write-Host 'Usage:' -ForegroundColor Cyan
    Write-Host '  Win_Install_YT_Downloader_Tools_And_Set_Env_Path.bat [options]' -ForegroundColor White
    Write-Host ''
    Write-Host 'Options:' -ForegroundColor Cyan
    Write-Host '  --audit              Run full status, version, and System/User PATH audit only (no UAC)' -ForegroundColor White
    Write-Host '  --all                Install missing, update outdated, and configure System PATH for all 5 tools' -ForegroundColor White
    Write-Host '  --path-only          Add/prepend detected tool directories in System PATH without downloading' -ForegroundColor White
    Write-Host '  --tools <list>       Comma-separated IDs: ytdlp,ffmpeg,deno,node,app' -ForegroundColor White
    Write-Host '  --user-path          Target User Environment PATH (HKCU) + %LOCALAPPDATA% instead of System PATH' -ForegroundColor White
    Write-Host '  --system-path        Target System Environment PATH (HKLM) + %ProgramData% (default)' -ForegroundColor White
    Write-Host '  -y, --yes            Skip interactive confirmation prompt (requests UAC if elevation needed)' -ForegroundColor White
    Write-Host '  -h, --help           Show this help message and exit' -ForegroundColor White
    Write-Host ''
}

# Parse CLI flags
$script:CliMode      = $null   # audit | all | path-only | select
$script:CliTools     = @()
$script:CliYes       = $false
$script:ShowHelpOnly = $false

if ($args -and $args.Count -gt 0) {
    for ($i = 0; $i -lt $args.Count; $i++) {
        $arg = [string]$args[$i]
        if ([string]::IsNullOrWhiteSpace($arg)) { continue }
        $norm = $arg.Trim().ToLowerInvariant().TrimStart('-', '/')
        switch ($norm) {
            'audit'       { $script:CliMode = 'audit' }
            'check'       { $script:CliMode = 'audit' }
            'status'      { $script:CliMode = 'audit' }
            'all'         { $script:CliMode = 'all' }
            'sync'        { $script:CliMode = 'all' }
            'install'     { $script:CliMode = 'all' }
            'update'      { $script:CliMode = 'all' }
            'path-only'   { $script:CliMode = 'path-only' }
            'path'        { $script:CliMode = 'path-only' }
            'user-path'   { $script:TargetScope = 'User' }
            'user'        { $script:TargetScope = 'User' }
            'system-path' { $script:TargetScope = 'Machine' }
            'system'      { $script:TargetScope = 'Machine' }
            'keep-open'   { $script:KeepOpen = $true }
            'y'           { $script:CliYes  = $true }
            'yes'         { $script:CliYes  = $true }
            'h'           { $script:ShowHelpOnly = $true }
            'help'        { $script:ShowHelpOnly = $true }
            '?'           { $script:ShowHelpOnly = $true }
            'tools' {
                if (($i + 1) -lt $args.Count) {
                    $i++
                    $script:CliTools = @(([string]$args[$i] -split '[,;\s]+') | Where-Object { $_ } | ForEach-Object { $_.Trim().ToLowerInvariant() })
                    if (-not $script:CliMode) { $script:CliMode = 'all' }
                }
            }
            default {
                if ($norm -like 'tools=*') {
                    $val = $norm.Substring(6)
                    $script:CliTools = @(($val -split '[,;\s]+') | Where-Object { $_ } | ForEach-Object { $_.Trim().ToLowerInvariant() })
                    if (-not $script:CliMode) { $script:CliMode = 'all' }
                }
            }
        }
    }
}

Show-Banner
if ($script:ShowHelpOnly) {
    Show-Help
    Exit-Script 0
}

# -----------------------------------------------------------------------------
# 2. HTTP, Checksum, Version Comparison, and Registry PATH Helpers
# -----------------------------------------------------------------------------
function Invoke-HttpText {
    param(
        [Parameter(Mandatory)][string]$Url,
        [int]$TimeoutSec = 12
    )
    if ($script:HasCurl) {
        $prevPref = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try {
            $lines = & curl.exe -fsSL --connect-timeout $TimeoutSec --max-time ($TimeoutSec * 2) -H "User-Agent: Biraj2004-YT-Tools-Manager/1.0" "$Url" 2>$null
            $code = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $prevPref
        }
        if ($code -eq 0 -and $null -ne $lines) {
            return ($lines -join "`n")
        }
    }
    try {
        $resp = Invoke-WebRequest -Uri $Url -UseBasicParsing -TimeoutSec $TimeoutSec -Headers @{ 'User-Agent' = 'Biraj2004-YT-Tools-Manager/1.0' }
        return [string]$resp.Content
    } catch {
        return $null
    }
}

function Get-GitHubLatestTag {
    param(
        [Parameter(Mandatory)][string]$Owner,
        [Parameter(Mandatory)][string]$Repo,
        [int]$TimeoutSec = 10
    )
    $latestUrl = "https://github.com/$Owner/$Repo/releases/latest"

    # Method 1: Fast HEAD/redirect check (never consumes GitHub API quota)
    if ($script:HasCurl) {
        $prevPref = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try {
            $hdrLines = & curl.exe -sI --connect-timeout $TimeoutSec --max-time ($TimeoutSec * 2) -H "User-Agent: Biraj2004-YT-Tools-Manager/1.0" "$latestUrl" 2>$null
            $code = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $prevPref
        }
        if ($code -eq 0 -and $hdrLines) {
            foreach ($line in $hdrLines) {
                if ($line -match '(?i)^location:\s*(.+)$') {
                    $loc = $Matches[1].Trim()
                    if ($loc -match '/releases/tag/([^/?#\s]+)') {
                        return $Matches[1].Trim()
                    }
                }
            }
        }
    }

    # Method 2: .NET HttpWebRequest redirect without AutoRedirect
    try {
        $req = [System.Net.HttpWebRequest]::Create($latestUrl)
        $req.Method = 'HEAD'
        $req.AllowAutoRedirect = $false
        $req.Timeout = $TimeoutSec * 1000
        $req.UserAgent = 'Biraj2004-YT-Tools-Manager/1.0'
        $resp = $req.GetResponse()
        try {
            $loc = $resp.Headers['Location']
            if ($loc -and $loc -match '/releases/tag/([^/?#\s]+)') {
                return $Matches[1].Trim()
            }
            if ($resp.ResponseUri -and $resp.ResponseUri.AbsoluteUri -match '/releases/tag/([^/?#\s]+)') {
                return $Matches[1].Trim()
            }
        } finally {
            $resp.Close()
        }
    } catch [System.Net.WebException] {
        $wresp = $_.Exception.Response
        if ($wresp) {
            try {
                $loc = $wresp.Headers['Location']
                if ($loc -and $loc -match '/releases/tag/([^/?#\s]+)') {
                    return $Matches[1].Trim()
                }
            } finally {
                $wresp.Close()
            }
        }
    } catch { }

    return $null
}

function Invoke-FileDownload {
    param(
        [Parameter(Mandatory)][string]$Url,
        [Parameter(Mandatory)][string]$Destination,
        [int]$TimeoutSec = 600
    )
    if (Test-Path -LiteralPath $Destination) {
        Remove-Item -LiteralPath $Destination -Force -ErrorAction SilentlyContinue
    }
    if ($script:HasCurl) {
        $prevPref = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try {
            & curl.exe -fL --retry 2 --retry-delay 2 --connect-timeout 15 --speed-limit 10240 --speed-time 30 --max-time $TimeoutSec -H "User-Agent: Biraj2004-YT-Tools-Manager/1.0" -o "$Destination" "$Url"
            $code = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $prevPref
        }
        if ($code -eq 0 -and (Test-Path -LiteralPath $Destination)) {
            $fi = Get-Item -LiteralPath $Destination
            if ($fi.Length -gt 1024) { return $true }
        }
        Remove-Item -LiteralPath $Destination -Force -ErrorAction SilentlyContinue
    }
    try {
        Invoke-WebRequest -Uri $Url -OutFile $Destination -UseBasicParsing -TimeoutSec $TimeoutSec -Headers @{ 'User-Agent' = 'Biraj2004-YT-Tools-Manager/1.0' }
        if (Test-Path -LiteralPath $Destination) {
            $fi = Get-Item -LiteralPath $Destination
            if ($fi.Length -gt 1024) { return $true }
        }
    } catch { }
    return $false
}

function Parse-Sha256Text {
    param(
        [Parameter(Mandatory)][string]$Text,
        [string]$AssetName
    )
    if ([string]::IsNullOrWhiteSpace($Text)) { return $null }
    $lines = $Text -split "`r?`n"

    # Format 1: PowerShell Format-List (e.g. Deno .sha256sum: "Hash : ABCDEF...")
    foreach ($line in $lines) {
        if ($line -match '(?i)^\s*Hash\s*:\s*([A-Fa-f0-9]{64})\s*$') {
            return $Matches[1].ToLowerInvariant()
        }
    }

    # Format 2: Multi-file SUMS list ("<64hex>  <filename>")
    if ($AssetName) {
        $escaped = [regex]::Escape($AssetName)
        foreach ($line in $lines) {
            if ($line -match "(?i)^\s*([A-Fa-f0-9]{64})[\s\*]+(?:\./)?$escaped\s*$") {
                return $Matches[1].ToLowerInvariant()
            }
        }
    }

    # Format 3: Single-hash file ("<64hex>" or "<64hex>  <filename>")
    foreach ($line in $lines) {
        if ($line -match '^\s*([A-Fa-f0-9]{64})(?:\s|$)') {
            return $Matches[1].ToLowerInvariant()
        }
    }
    return $null
}

function Test-FileHeaderMagic {
    param(
        [Parameter(Mandatory)][string]$FilePath,
        [Parameter(Mandatory)][ValidateSet('exe', 'zip')][string]$ExpectedKind
    )
    try {
        $fs = [System.IO.File]::OpenRead($FilePath)
        try {
            $buf = New-Object byte[] 4
            $read = $fs.Read($buf, 0, 4)
            if ($read -lt 2) { return $false }
            if ($ExpectedKind -eq 'exe') {
                return ($buf[0] -eq 0x4D -and $buf[1] -eq 0x5A) # 'MZ'
            } else {
                return ($buf[0] -eq 0x50 -and $buf[1] -eq 0x4B) # 'PK'
            }
        } finally {
            $fs.Dispose()
        }
    } catch {
        return $false
    }
}

function ConvertTo-VersionTuple {
    param([string]$VersionText)
    if ([string]::IsNullOrWhiteSpace($VersionText)) { return $null }
    $clean = $VersionText.Trim()
    # Extract leading numeric version run (e.g. v2.9.10, 2026.12.12, 9.1, 8.1-essentials_build...)
    if ($clean -match 'v?(\d+(?:\.\d+)+)') {
        $parts = @($Matches[1] -split '\.' | ForEach-Object { [int]$_ })
        return ,$parts
    }
    if ($clean -match '^v?(\d+)$') {
        return ,@([int]$Matches[1])
    }
    return $null
}

function Compare-VersionTuple {
    param(
        [int[]]$A,
        [int[]]$B
    )
    if ($null -eq $A -and $null -eq $B) { return 0 }
    if ($null -eq $A) { return -1 }
    if ($null -eq $B) { return 1 }
    $max = [Math]::Max($A.Count, $B.Count)
    for ($i = 0; $i -lt $max; $i++) {
        $va = if ($i -lt $A.Count) { $A[$i] } else { 0 }
        $vb = if ($i -lt $B.Count) { $B[$i] } else { 0 }
        if ($va -lt $vb) { return -1 }
        if ($va -gt $vb) { return 1 }
    }
    return 0
}

function Normalize-PathSegment {
    param([string]$Segment)
    if ([string]::IsNullOrWhiteSpace($Segment)) { return '' }
    $trimmed = $Segment.Trim().Trim('"').Trim()
    if ($trimmed.Length -gt 3) {
        $trimmed = $trimmed.TrimEnd('\', '/')
    }
    return $trimmed
}

function Expand-RegPathSegment {
    param([string]$Segment)
    $clean = Normalize-PathSegment $Segment
    if (-not $clean) { return '' }
    $expanded = [Environment]::ExpandEnvironmentVariables($clean)
    return (Normalize-PathSegment $expanded)
}

function Get-RegistryPathState {
    param([ValidateSet('User', 'Machine')][string]$Scope = 'User')

    if ($Scope -eq 'Machine') {
        $rootHive = if ($script:SysRegInHkcu) { [Microsoft.Win32.Registry]::CurrentUser } else { [Microsoft.Win32.Registry]::LocalMachine }
        $subKey   = $script:SysRegSubKey
    } else {
        $rootHive = [Microsoft.Win32.Registry]::CurrentUser
        $subKey   = $script:UserRegSubKey
    }

    $regKey = $rootHive.OpenSubKey($subKey, $false)
    if (-not $regKey) {
        return [PSCustomObject]@{
            RawValue = ''
            Kind     = [Microsoft.Win32.RegistryValueKind]::ExpandString
            Segments = @()
        }
    }
    try {
        $names = $regKey.GetValueNames()
        $pathName = $names | Where-Object { $_ -ieq 'Path' } | Select-Object -First 1
        if (-not $pathName) {
            return [PSCustomObject]@{
                RawValue = ''
                Kind     = [Microsoft.Win32.RegistryValueKind]::ExpandString
                Segments = @()
            }
        }
        $kind = $regKey.GetValueKind($pathName)
        $raw  = [string]$regKey.GetValue($pathName, '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        $segs = @($raw -split ';' | ForEach-Object { Normalize-PathSegment $_ } | Where-Object { $_ })
        return [PSCustomObject]@{
            RawValue = $raw
            Kind     = $kind
            Segments = $segs
        }
    } finally {
        $regKey.Dispose()
    }
}

function Set-RegistryPath {
    param(
        [ValidateSet('User', 'Machine')][string]$Scope = 'Machine',
        [string[]]$PrependDirs,
        [string[]]$RemovePatterns = @()
    )
    $state = Get-RegistryPathState -Scope $Scope
    $existingSegments = @($state.Segments)

    # Filter out stale/duplicate occurrences of directories we are prepending or cleaning
    $prependNormalized = @()
    $seenPrepend = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($dir in $PrependDirs) {
        $norm = Expand-RegPathSegment $dir
        if ($norm -and $seenPrepend.Add($norm)) {
            $prependNormalized += $norm
        }
    }

    $kept = New-Object System.Collections.Generic.List[string]
    $seenKept = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($p in $prependNormalized) {
        [void]$seenKept.Add($p)
        [void]$kept.Add($p)
    }

    foreach ($seg in $existingSegments) {
        $expandedSeg = Expand-RegPathSegment $seg
        if (-not $expandedSeg) { continue }

        $drop = $false
        foreach ($pat in $RemovePatterns) {
            if ($expandedSeg -like $pat) {
                $drop = $true
                break
            }
        }
        if ($drop) { continue }

        if ($seenKept.Add($expandedSeg)) {
            # Keep original unexpanded text (%SystemRoot%\system32, %USERPROFILE%\.local\bin) intact!
            [void]$kept.Add($seg)
        }
    }

    $newRaw = ($kept -join ';')
    if ($newRaw.Length -gt 32767) {
        throw "Resulting $Scope PATH length ($($newRaw.Length) chars) exceeds Windows 32,767-char limit. Aborting PATH write safely."
    }

    $targetKind = if ($state.Kind -eq [Microsoft.Win32.RegistryValueKind]::String -and $newRaw -notmatch '%[^%]+%') {
        [Microsoft.Win32.RegistryValueKind]::String
    } else {
        [Microsoft.Win32.RegistryValueKind]::ExpandString
    }

    if ($Scope -eq 'Machine') {
        $rootHive = if ($script:SysRegInHkcu) { [Microsoft.Win32.Registry]::CurrentUser } else { [Microsoft.Win32.Registry]::LocalMachine }
        $subKey   = $script:SysRegSubKey
    } else {
        $rootHive = [Microsoft.Win32.Registry]::CurrentUser
        $subKey   = $script:UserRegSubKey
    }

    $regKey = $rootHive.CreateSubKey($subKey, $true)
    try {
        $regKey.SetValue('Path', $newRaw, $targetKind)
    } finally {
        $regKey.Dispose()
    }

    $isRealEnv = (($Scope -eq 'User' -and $script:UserRegSubKey -eq 'Environment') -or
                  ($Scope -eq 'Machine' -and -not $script:SysRegInHkcu))

    if ($isRealEnv -and ('WinEnvBroadcast' -as [type])) {
        try { [WinEnvBroadcast]::NotifyEnvironmentChanged() } catch { }
    }

    if ($isRealEnv) {
        $sysState  = Get-RegistryPathState -Scope 'Machine'
        $userState = Get-RegistryPathState -Scope 'User'
        $sysExp  = @($sysState.Segments  | ForEach-Object { Expand-RegPathSegment $_ } | Where-Object { $_ })
        $userExp = @($userState.Segments | ForEach-Object { Expand-RegPathSegment $_ } | Where-Object { $_ })
        $procList = New-Object System.Collections.Generic.List[string]
        $seenProc = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
        foreach ($s in $sysExp)  { if ($seenProc.Add($s)) { [void]$procList.Add($s) } }
        foreach ($u in $userExp) { if ($seenProc.Add($u)) { [void]$procList.Add($u) } }
        $env:Path = ($procList -join ';')
    }

    return [PSCustomObject]@{
        NewRaw     = $newRaw
        ValueKind  = $targetKind
        EntryCount = $kept.Count
        Scope      = $Scope
    }
}

# -----------------------------------------------------------------------------
# 3. Tool Definitions (All 5 Software Packages Used by YT Rust Downloader)
# -----------------------------------------------------------------------------
function Get-ManagedToolCatalog {
    $sysToolsRoot = Join-Path $script:ProgramData 'YT-Downloader-Tools'

    $userFfmpegDir = Join-Path $script:LocalAppData 'FFmpeg'
    $userFfmpegBin = Join-Path $userFfmpegDir 'bin'
    $userYtdlpDir  = Join-Path $script:LocalAppData 'yt-dlp'
    $userDenoDir   = Join-Path $script:UserProfile  '.deno\bin'
    $userNodeDir   = Join-Path $script:LocalAppData 'NodeJS'

    $sysYtdlpDir   = Join-Path $sysToolsRoot 'yt-dlp'
    $sysFfmpegRoot = Join-Path $sysToolsRoot 'ffmpeg'
    $sysFfmpegBin  = Join-Path $sysFfmpegRoot 'bin'
    $sysDenoDir    = Join-Path $sysToolsRoot 'deno'
    $sysNodeDir    = Join-Path $sysToolsRoot 'nodejs'
    $sysAppDir     = Join-Path $sysToolsRoot 'app'

    # Respect Inno Setup / existing YT Rust Downloader installation if present
    $appProgramUser   = Join-Path $script:LocalAppData 'Programs\YT Rust Downloader'
    $appProgramSystem = Join-Path $script:ProgramFiles 'YT Rust Downloader'
    $appPortableDir   = Join-Path $script:LocalAppData 'YT Rust Downloader'

    if ($script:TargetScope -eq 'Machine') {
        $ytdlpDir      = $sysYtdlpDir
        $ffmpegDir     = $sysFfmpegRoot
        $ffmpegBin     = $sysFfmpegBin
        $denoDir       = $sysDenoDir
        $nodeDir       = $sysNodeDir
        $appInstallDir = if (Test-Path -LiteralPath (Join-Path $appProgramSystem 'yt-rust-downloader.exe')) {
            $appProgramSystem
        } elseif (Test-Path -LiteralPath (Join-Path $appProgramUser 'yt-rust-downloader.exe')) {
            $appProgramUser
        } else {
            $sysAppDir
        }
    } else {
        $ytdlpDir      = $userYtdlpDir
        $ffmpegDir     = $userFfmpegDir
        $ffmpegBin     = $userFfmpegBin
        $denoDir       = $userDenoDir
        $nodeDir       = $userNodeDir
        $appInstallDir = if (Test-Path -LiteralPath (Join-Path $appProgramUser 'yt-rust-downloader.exe')) {
            $appProgramUser
        } elseif (Test-Path -LiteralPath (Join-Path $appProgramSystem 'yt-rust-downloader.exe')) {
            $appProgramSystem
        } else {
            $appProgramUser
        }
    }

    return @(
        [PSCustomObject]@{
            Index          = 1
            Id             = 'ytdlp'
            Name           = 'yt-dlp'
            Role           = 'Core Media Extractor'
            ExeName        = 'yt-dlp.exe'
            CompanionExes  = @()
            InstallDir     = $ytdlpDir
            MinVersion     = $null
            ProcessName    = 'yt-dlp'
            ExtraProbeDirs = @(
                $sysYtdlpDir,
                $userYtdlpDir,
                (Join-Path $script:LocalAppData 'YT Rust Downloader\engines\yt-dlp'),
                (Join-Path $script:LocalAppData 'Programs\yt-dlp'),
                (Join-Path $script:LocalAppData 'Microsoft\WinGet\Links')
            )
            StalePathGlobs = @()
        },
        [PSCustomObject]@{
            Index          = 2
            Id             = 'ffmpeg'
            Name           = 'FFmpeg Suite'
            Role           = 'Media Muxing & Transcoding (ffmpeg + ffprobe + ffplay)'
            ExeName        = 'ffmpeg.exe'
            CompanionExes  = @('ffprobe.exe', 'ffplay.exe')
            InstallDir     = $ffmpegBin
            RootDir        = $ffmpegDir
            ExtraRoots     = @($sysFfmpegRoot, $userFfmpegDir)
            MinVersion     = $null
            ProcessName    = 'ffmpeg'
            ExtraProbeDirs = @(
                $sysFfmpegBin,
                $userFfmpegBin,
                (Join-Path $script:LocalAppData 'YT Rust Downloader\engines\ffmpeg'),
                (Join-Path $script:LocalAppData 'Microsoft\WinGet\Links')
            )
            StalePathGlobs = @(
                (Join-Path $userFfmpegDir 'ffmpeg-*\bin'),
                (Join-Path $sysFfmpegRoot 'ffmpeg-*\bin')
            )
        },
        [PSCustomObject]@{
            Index          = 3
            Id             = 'deno'
            Name           = 'Deno'
            Role           = 'Primary JS Challenge Runtime (min v2.3.0)'
            ExeName        = 'deno.exe'
            CompanionExes  = @()
            InstallDir     = $denoDir
            MinVersion     = '2.3.0'
            ProcessName    = 'deno'
            ExtraProbeDirs = @(
                $sysDenoDir,
                $userDenoDir,
                (Join-Path $script:LocalAppData 'YT Rust Downloader\engines\deno'),
                (Join-Path $script:LocalAppData 'Microsoft\WinGet\Links')
            )
            StalePathGlobs = @()
        },
        [PSCustomObject]@{
            Index          = 4
            Id             = 'node'
            Name           = 'Node.js LTS'
            Role           = 'Fallback JS Runtime + npm/npx (min v22.0.0)'
            ExeName        = 'node.exe'
            CompanionExes  = @('npm.cmd', 'npx.cmd')
            InstallDir     = $nodeDir
            MinVersion     = '22.0.0'
            ProcessName    = 'node'
            ExtraProbeDirs = @(
                $sysNodeDir,
                $userNodeDir,
                (Join-Path $script:ProgramFiles 'nodejs'),
                (Join-Path $script:LocalAppData 'Programs\nodejs')
            )
            StalePathGlobs = @()
        },
        [PSCustomObject]@{
            Index          = 5
            Id             = 'app'
            Name           = 'YT Rust Downloader'
            Role           = 'Desktop App (Biraj2004/yt-rust-downloader)'
            ExeName        = 'yt-rust-downloader.exe'
            CompanionExes  = @()
            InstallDir     = $appInstallDir
            MinVersion     = $null
            ProcessName    = 'yt-rust-downloader'
            ExtraProbeDirs = @(
                $sysAppDir,
                $appProgramSystem,
                $appProgramUser,
                $appPortableDir
            )
            StalePathGlobs = @()
        }
    )
}

function Find-LocalToolExecutable {
    param(
        [Parameter(Mandatory)]$Tool,
        [string[]]$UserPathExpanded,
        [string[]]$SystemPathExpanded
    )
    $candidates = New-Object System.Collections.Generic.List[PSCustomObject]
    $seenFiles  = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)

    # 1. Process PATH first (exact command precedence) unless isolated sandbox root is active
    if (-not $script:CustomRoot) {
        $cmd = Get-Command $Tool.ExeName -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($cmd -and (Test-Path -LiteralPath $cmd.Source)) {
            if ($seenFiles.Add($cmd.Source)) {
                [void]$candidates.Add([PSCustomObject]@{ Exe = $cmd.Source; Origin = 'Active PATH' })
            }
        }
    }

    # 2. Scan HKLM System PATH first (Windows precedence), then HKCU User PATH
    if (-not ($script:CustomRoot -and -not $script:SysRegInHkcu)) {
        foreach ($dir in $SystemPathExpanded) {
            $p = Join-Path $dir $Tool.ExeName
            if ((Test-Path -LiteralPath $p) -and $seenFiles.Add($p)) {
                [void]$candidates.Add([PSCustomObject]@{ Exe = $p; Origin = 'System PATH' })
            }
        }
    }
    foreach ($dir in $UserPathExpanded) {
        $p = Join-Path $dir $Tool.ExeName
        if ((Test-Path -LiteralPath $p) -and $seenFiles.Add($p)) {
            [void]$candidates.Add([PSCustomObject]@{ Exe = $p; Origin = 'User PATH' })
        }
    }

    # 3. Scan known local/system folders (including legacy versioned FFmpeg subfolders)
    $probeDirs = New-Object System.Collections.Generic.List[string]
    foreach ($d in $Tool.ExtraProbeDirs) { [void]$probeDirs.Add($d) }
    if ($Tool.Id -eq 'ffmpeg' -and $Tool.ExtraRoots) {
        foreach ($rt in $Tool.ExtraRoots) {
            if ($rt -and (Test-Path -LiteralPath $rt)) {
                $subBins = Get-ChildItem -LiteralPath $rt -Directory -ErrorAction SilentlyContinue | ForEach-Object { Join-Path $_.FullName 'bin' }
                foreach ($sb in $subBins) { [void]$probeDirs.Add($sb) }
            }
        }
    }
    foreach ($dir in $probeDirs) {
        $p = Join-Path $dir $Tool.ExeName
        if ((Test-Path -LiteralPath $p) -and $seenFiles.Add($p)) {
            [void]$candidates.Add([PSCustomObject]@{ Exe = $p; Origin = 'Known Folder' })
        }
    }

    if ($candidates.Count -eq 0) {
        return $null
    }

    return [PSCustomObject]@{
        Primary    = $candidates[0]
        AllMatches = $candidates.ToArray()
    }
}

function Get-InstalledToolVersion {
    param(
        [Parameter(Mandatory)][string]$ToolId,
        [Parameter(Mandatory)][string]$ExePath
    )
    if (-not (Test-Path -LiteralPath $ExePath)) { return $null }

    try {
        if ($ToolId -eq 'app') {
            # Never spawn GUI app binary just for a version string; read PE FileVersionInfo, .version marker, or Uninstall registry
            $vi = (Get-Item -LiteralPath $ExePath).VersionInfo
            $raw = if ($vi.ProductVersion) { $vi.ProductVersion } else { $vi.FileVersion }
            if ($raw -and $raw -match '(\d+\.\d+\.\d+)') {
                return [PSCustomObject]@{ Display = $Matches[1]; Raw = $raw.Trim() }
            }
            $verMarker = $ExePath + '.version'
            if (Test-Path -LiteralPath $verMarker) {
                $mText = ([IO.File]::ReadAllText($verMarker)).Trim()
                if ($mText -match '(\d+\.\d+\.\d+)') {
                    return [PSCustomObject]@{ Display = $Matches[1]; Raw = $mText }
                }
            }
            if (-not $script:CustomRoot) {
                $exeDir = Normalize-PathSegment (Split-Path -Parent $ExePath)
                foreach ($hive in @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*')) {
                    $uEntry = Get-ItemProperty $hive -ErrorAction SilentlyContinue | Where-Object {
                        ($_.DisplayName -like 'YT Rust Downloader*') -and ((Normalize-PathSegment $_.InstallLocation) -ieq $exeDir)
                    } | Select-Object -First 1
                    if ($uEntry -and $uEntry.DisplayVersion -and $uEntry.DisplayVersion -match '(\d+\.\d+\.\d+)') {
                        return [PSCustomObject]@{ Display = $Matches[1]; Raw = [string]$uEntry.DisplayVersion }
                    }
                }
            }
            return $null
        }

        $verArg = switch ($ToolId) {
            'ytdlp'  { '--version' }
            'ffmpeg' { '-version' }
            'deno'   { '--version' }
            'node'   { '--version' }
        }

        $prevPref = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try {
            $outLines = & "$ExePath" $verArg 2>$null
            $code = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $prevPref
        }
        if ($code -ne 0 -or -not $outLines) { return $null }
        $firstLine = ($outLines | Select-Object -First 1).ToString().Trim()

        switch ($ToolId) {
            'ytdlp' {
                if ($firstLine -match '(\d{4}\.\d+\.\d+(?:\.\d+)?)') {
                    return [PSCustomObject]@{ Display = $Matches[1]; Raw = $firstLine }
                }
            }
            'ffmpeg' {
                if ($firstLine -match 'ffmpeg\s+version\s+([^\s]+)') {
                    $tok = $Matches[1]
                    if ($tok -match '^(\d+(?:\.\d+)+)') {
                        return [PSCustomObject]@{ Display = $Matches[1]; Raw = $tok }
                    }
                    return [PSCustomObject]@{ Display = $tok; Raw = $firstLine }
                }
            }
            'deno' {
                if ($firstLine -match 'deno\s+(\d+\.\d+\.\d+)') {
                    return [PSCustomObject]@{ Display = $Matches[1]; Raw = $firstLine }
                }
            }
            'node' {
                if ($firstLine -match 'v?(\d+\.\d+\.\d+)') {
                    return [PSCustomObject]@{ Display = $Matches[1]; Raw = $firstLine }
                }
            }
        }
        return [PSCustomObject]@{ Display = $firstLine; Raw = $firstLine }
    } catch {
        return $null
    }
}

function Get-OnlineReleaseInfo {
    param([Parameter(Mandatory)][string]$ToolId)

    switch ($ToolId) {
        'ytdlp' {
            $tag = Get-GitHubLatestTag -Owner 'yt-dlp' -Repo 'yt-dlp'
            if (-not $tag) { return $null }
            $asset = if ($script:IsArm64) { 'yt-dlp_arm64.exe' } else { 'yt-dlp.exe' }
            return [PSCustomObject]@{
                Version     = $tag.TrimStart('v')
                Tag         = $tag
                Label       = $tag
                AssetName   = $asset
                DownloadUrl = "https://github.com/yt-dlp/yt-dlp/releases/download/$tag/$asset"
                ChecksumUrl = "https://github.com/yt-dlp/yt-dlp/releases/download/$tag/SHA2-256SUMS"
                Kind        = 'exe'
            }
        }
        'ffmpeg' {
            # Prefer fast GitHub CDN (GyanD/codexffmpeg) and verify against official gyan.dev SHA-256 feed
            $tag = Get-GitHubLatestTag -Owner 'GyanD' -Repo 'codexffmpeg'
            $gyanVer = Invoke-HttpText -Url 'https://www.gyan.dev/ffmpeg/builds/release-version' -TimeoutSec 10
            if ($gyanVer) { $gyanVer = $gyanVer.Trim() }
            if ($tag) {
                $ver = $tag.TrimStart('v')
                $asset = "ffmpeg-$ver-essentials_build.zip"
                $sumUrl = if ($gyanVer -and ($gyanVer.TrimStart('v') -eq $ver)) {
                    'https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip.sha256'
                } else {
                    $null
                }
                $digestHex = $null
                if (-not $sumUrl) {
                    $relJson = Invoke-HttpText -Url "https://api.github.com/repos/GyanD/codexffmpeg/releases/tags/$tag" -TimeoutSec 12
                    if ($relJson) {
                        try {
                            $relObj = $relJson | ConvertFrom-Json
                            $matchAsset = $relObj.assets | Where-Object { $_.name -eq $asset } | Select-Object -First 1
                            if ($matchAsset -and $matchAsset.digest -match '^sha256:([A-Fa-f0-9]{64})$') {
                                $digestHex = $Matches[1].ToLowerInvariant()
                            }
                        } catch { }
                    }
                }
                return [PSCustomObject]@{
                    Version        = $ver
                    Tag            = $tag
                    Label          = "$ver (GyanD/codexffmpeg)"
                    AssetName      = $asset
                    DownloadUrl    = "https://github.com/GyanD/codexffmpeg/releases/download/$tag/$asset"
                    ChecksumUrl    = $sumUrl
                    ChecksumDigest = $digestHex
                    Kind           = 'zip'
                }
            }
            if ($gyanVer) {
                return [PSCustomObject]@{
                    Version     = $gyanVer.TrimStart('v')
                    Tag         = $gyanVer
                    Label       = "$gyanVer (gyan.dev essentials)"
                    AssetName   = 'ffmpeg-release-essentials.zip'
                    DownloadUrl = 'https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip'
                    ChecksumUrl = 'https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip.sha256'
                    Kind        = 'zip'
                }
            }
            return $null
        }
        'deno' {
            $tag = Get-GitHubLatestTag -Owner 'denoland' -Repo 'deno'
            if (-not $tag) { return $null }
            $asset = if ($script:IsArm64) { 'deno-aarch64-pc-windows-msvc.zip' } else { 'deno-x86_64-pc-windows-msvc.zip' }
            return [PSCustomObject]@{
                Version     = $tag.TrimStart('v')
                Tag         = $tag
                Label       = $tag.TrimStart('v')
                AssetName   = $asset
                DownloadUrl = "https://github.com/denoland/deno/releases/download/$tag/$asset"
                ChecksumUrl = "https://github.com/denoland/deno/releases/download/$tag/$asset.sha256sum"
                Kind        = 'zip'
            }
        }
        'node' {
            $rawJson = Invoke-HttpText -Url 'https://nodejs.org/dist/index.json' -TimeoutSec 12
            if (-not $rawJson) { return $null }
            $archTag = if ($script:IsArm64) { 'win-arm64-zip' } else { 'win-x64-zip' }
            $zipSuffix = if ($script:IsArm64) { 'win-arm64.zip' } else { 'win-x64.zip' }
            try {
                # Unwrap top-level array explicitly in PowerShell 5.1 before filtering
                $lts = $rawJson | ConvertFrom-Json | ForEach-Object { $_ } | Where-Object {
                    ($_.lts -is [string]) -and ($_.files -contains $archTag)
                } | Select-Object -First 1
            } catch {
                return $null
            }
            if (-not $lts -or -not $lts.version) { return $null }
            $verTag = [string]$lts.version
            $asset = "node-$verTag-$zipSuffix"
            return [PSCustomObject]@{
                Version     = $verTag.TrimStart('v')
                Tag         = $verTag
                Label       = "$($verTag.TrimStart('v')) (LTS $($lts.lts))"
                AssetName   = $asset
                DownloadUrl = "https://nodejs.org/dist/$verTag/$asset"
                ChecksumUrl = "https://nodejs.org/dist/$verTag/SHASUMS256.txt"
                Kind        = 'zip'
            }
        }
        'app' {
            $tag = Get-GitHubLatestTag -Owner 'Biraj2004' -Repo 'yt-rust-downloader'
            if (-not $tag) { return $null }
            $ver = $tag.TrimStart('v')
            $asset = "yt-rust-downloader-$ver-windows-x64.exe"
            $setupAsset = "yt-rust-downloader-$ver-windows-x64-setup.exe"
            return [PSCustomObject]@{
                Version          = $ver
                Tag              = $tag
                Label            = $ver
                AssetName        = $asset
                DownloadUrl      = "https://github.com/Biraj2004/yt-rust-downloader/releases/download/$tag/$asset"
                ChecksumUrl      = "https://github.com/Biraj2004/yt-rust-downloader/releases/download/$tag/$asset.sha256"
                SetupAssetName   = $setupAsset
                SetupDownloadUrl = "https://github.com/Biraj2004/yt-rust-downloader/releases/download/$tag/$setupAsset"
                SetupChecksumUrl = "https://github.com/Biraj2004/yt-rust-downloader/releases/download/$tag/$setupAsset.sha256"
                Kind             = 'exe'
            }
        }
    }
    return $null
}

# -----------------------------------------------------------------------------
# 4. Audit Engine (Strictly Read-Only)
# -----------------------------------------------------------------------------
function Invoke-FullToolsAudit {
    param([switch]$SkipOnline)

    Write-Host '[PROCESSING] Auditing local tools, version compliance, online releases, and Windows PATH...' -ForegroundColor White
    Write-Host ''

    $catalog   = Get-ManagedToolCatalog
    $userState = Get-RegistryPathState -Scope 'User'
    $sysState  = Get-RegistryPathState -Scope 'Machine'
    $userExp   = @($userState.Segments | ForEach-Object { Expand-RegPathSegment $_ } | Where-Object { $_ })
    $sysExp    = if ($script:CustomRoot -and -not $script:SysRegInHkcu) {
        @()
    } else {
        @($sysState.Segments | ForEach-Object { Expand-RegPathSegment $_ } | Where-Object { $_ })
    }
    $sysSet    = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($s in $sysExp) { [void]$sysSet.Add($s) }
    $userSet   = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($u in $userExp) { [void]$userSet.Add($u) }

    $results = New-Object System.Collections.Generic.List[PSCustomObject]

    foreach ($tool in $catalog) {
        $found   = Find-LocalToolExecutable -Tool $tool -UserPathExpanded $userExp -SystemPathExpanded $sysExp
        $instDir = if ($found) { Split-Path -Parent $found.Primary.Exe } else { $null }
        $verInfo = if ($found) { Get-InstalledToolVersion -ToolId $tool.Id -ExePath $found.Primary.Exe } else { $null }
        $online  = if ($SkipOnline) { $null } else { Get-OnlineReleaseInfo -ToolId $tool.Id }

        # Check companion executables (e.g. ffprobe.exe / ffplay.exe or npm.cmd)
        $missingCompanions = @()
        if ($found -and $tool.CompanionExes.Count -gt 0) {
            foreach ($comp in $tool.CompanionExes) {
                $compPath = Join-Path $instDir $comp
                if (-not (Test-Path -LiteralPath $compPath)) {
                    $missingCompanions += $comp
                }
            }
        }

        # PATH membership and System-override / scope checks
        $inUserPath = $false
        $inSysPath  = $false
        $sysOverride = $false
        if ($instDir) {
            $normInst = Expand-RegPathSegment $instDir
            $inUserPath = $userSet.Contains($normInst)
            $inSysPath  = $sysSet.Contains($normInst)
        }
        $targetDirInSys = $sysSet.Contains((Expand-RegPathSegment $tool.InstallDir))
        if ($found) {
            foreach ($m in $found.AllMatches) {
                $mDir = Expand-RegPathSegment (Split-Path -Parent $m.Exe)
                if ($sysSet.Contains($mDir) -and -not ($mDir -ieq (Expand-RegPathSegment $tool.InstallDir))) {
                    $sysOverride = $true
                }
            }
        }

        # Scope-aware PATH action check: in System (Machine) mode, missing from HKLM System Path triggers PATH action
        $pathMissingForScope = if ($script:TargetScope -eq 'Machine') {
            (-not $inSysPath)
        } else {
            (-not $inUserPath -and -not $inSysPath)
        }

        # Policy minimum version check (Deno >= 2.3.0, Node >= 22.0.0)
        $meetsMinPolicy = $true
        if ($tool.MinVersion -and $verInfo) {
            $curTup = ConvertTo-VersionTuple $verInfo.Display
            $minTup = ConvertTo-VersionTuple $tool.MinVersion
            if ($curTup -and $minTup -and ((Compare-VersionTuple $curTup $minTup) -lt 0)) {
                $meetsMinPolicy = $false
            }
        }

        # Determine unified tool status
        $status = 'NOT INSTALLED'
        $needsBinaryAction = $false
        $needsPathAction   = $false

        if (-not $found) {
            $status = 'NOT INSTALLED'
            $needsBinaryAction = $true
            $needsPathAction   = $true
        } elseif (-not $meetsMinPolicy) {
            $status = 'BELOW MIN VERSION'
            $needsBinaryAction = $true
            if ($pathMissingForScope) { $needsPathAction = $true }
        } elseif ($missingCompanions.Count -gt 0 -and $tool.Id -eq 'ffmpeg') {
            $status = 'INCOMPLETE SUITE'
            $needsBinaryAction = $true
            if ($pathMissingForScope) { $needsPathAction = $true }
        } elseif ($online -and $verInfo) {
            $curTup = ConvertTo-VersionTuple $verInfo.Display
            $latTup = ConvertTo-VersionTuple $online.Version
            if ($curTup -and $latTup) {
                $cmp = Compare-VersionTuple $curTup $latTup
                if ($cmp -lt 0) {
                    $status = 'UPDATE AVAILABLE'
                    $needsBinaryAction = $true
                } else {
                    $status = 'UP TO DATE'
                }
            } else {
                $status = 'INSTALLED'
            }
            if ($pathMissingForScope -or ($needsBinaryAction -and $script:TargetScope -eq 'Machine' -and -not $targetDirInSys)) {
                $needsPathAction = $true
            }
        } else {
            $status = if ($SkipOnline) {
                'INSTALLED'
            } elseif ($online -and -not $verInfo) {
                'INSTALLED (VERSION UNKNOWN)'
            } else {
                'INSTALLED (OFFLINE CHECK)'
            }
            if ($pathMissingForScope) { $needsPathAction = $true }
        }

        [void]$results.Add([PSCustomObject]@{
            Tool              = $tool
            Found             = $found
            InstallDirFound   = $instDir
            InstalledVersion  = $verInfo
            Online            = $online
            MissingCompanions = $missingCompanions
            InUserPath        = $inUserPath
            InSystemPath      = $inSysPath
            SystemOverride    = $sysOverride
            MeetsMinPolicy    = $meetsMinPolicy
            Status            = $status
            NeedsBinaryAction = $needsBinaryAction
            NeedsPathAction   = $needsPathAction
        })
    }

    return [PSCustomObject]@{
        Items            = $results.ToArray()
        UserPathRawLen   = $userState.RawValue.Length
        UserPathKind     = $userState.Kind
        UserPathCount    = $userState.Segments.Count
        SysPathRawLen    = $sysState.RawValue.Length
        SysPathKind      = $sysState.Kind
        SysPathCount     = $sysState.Segments.Count
    }
}

function Show-AuditReport {
    param([Parameter(Mandatory)]$Audit)

    Write-Host $script:DividerHeavy -ForegroundColor Gray
    Write-Host '                         YT RUST DOWNLOADER SUITE - STATUS & PATH AUDIT' -ForegroundColor Cyan
    Write-Host $script:DividerHeavy -ForegroundColor Gray
    Write-Host ''

    foreach ($item in $Audit.Items) {
        $t = $item.Tool
        $statusColor = switch ($item.Status) {
            'UP TO DATE'                { 'Green' }
            'INSTALLED'                 { 'Green' }
            'INSTALLED (OFFLINE CHECK)' { 'Yellow' }
            'UPDATE AVAILABLE'          { 'Yellow' }
            'BELOW MIN VERSION'         { 'Red' }
            'INCOMPLETE SUITE'          { 'Yellow' }
            default                     { 'Red' }
        }

        $instVerStr = if ($item.InstalledVersion) { $item.InstalledVersion.Display } else { 'Not installed' }
        $latVerStr  = if ($item.Online) { $item.Online.Label } else { 'Unavailable (offline or skipped)' }
        $pathState  = if (-not $item.Found) {
            'Not in PATH (will set -> ' + $t.InstallDir + ')'
        } elseif ($item.InUserPath -and $item.InSystemPath) {
            'In BOTH User & System PATH'
        } elseif ($item.InUserPath) {
            'Configured in User PATH (' + $item.InstallDirFound + ')'
        } elseif ($item.InSystemPath) {
            'Configured in System PATH (' + $item.InstallDirFound + ')'
        } else {
            'MISSING from persistent User/System PATH (' + $item.InstallDirFound + ')'
        }

        Write-Host (" [$($t.Index)] $($t.Name) — $($t.Role)") -ForegroundColor Cyan
        Write-Host ("     Status            : $($item.Status)") -ForegroundColor $statusColor
        Write-Host ("     Installed Version : $instVerStr") -ForegroundColor White
        Write-Host ("     Latest Online     : $latVerStr") -ForegroundColor Gray
        Write-Host ("     Environment PATH  : $pathState") -ForegroundColor $(if ($item.NeedsPathAction) { 'Yellow' } else { 'Gray' })

        if ($item.Found) {
            Write-Host ("     Active Binary     : $($item.Found.Primary.Exe) [$($item.Found.Primary.Origin)]") -ForegroundColor Gray
            if ($item.Found.AllMatches.Count -gt 1) {
                Write-Host ("     Shadowed Copies   : $($item.Found.AllMatches.Count) copies found (first wins in PATH)") -ForegroundColor Yellow
            }
        } else {
            Write-Host ("     Target Folder     : $($t.InstallDir)") -ForegroundColor Gray
        }

        if ($item.MissingCompanions.Count -gt 0) {
            Write-Host ("     [WARNING] Missing companion binary/file(s): $($item.MissingCompanions -join ', ')") -ForegroundColor Yellow
        }
        $sysRegHint = if ($script:SysRegInHkcu) { "HKCU\$($script:SysRegSubKey)" } else { 'HKLM\...\Environment' }
        if ($item.SystemOverride -and $script:TargetScope -eq 'User' -and ($item.InUserPath -or $item.NeedsBinaryAction)) {
            Write-Host '     [WARNING] HKLM System PATH contains an older/external copy that overrides User PATH precedence.' -ForegroundColor Yellow
        } elseif ($item.SystemOverride -and $script:TargetScope -eq 'Machine') {
            Write-Host '     [NOTE] Existing System PATH copy detected; updating/prepending will take precedence ahead of it.' -ForegroundColor Yellow
        }
        if (-not $item.MeetsMinPolicy) {
            Write-Host ("     [WARNING] Installed version is below required minimum v$($t.MinVersion)!") -ForegroundColor Red
        }
        Write-Host ''
    }

    $sysLabel = if ($script:SysRegInHkcu) { "HKCU\$($script:SysRegSubKey)\Path" } else { 'HKLM\...\Environment\Path (System)' }
    Write-Host (" [ENV] {0,-38} : {1} entries, {2} chars (Type: {3})" -f $sysLabel, $Audit.SysPathCount, $Audit.SysPathRawLen, $Audit.SysPathKind) -ForegroundColor Gray
    Write-Host (" [ENV] {0,-38} : {1} entries, {2} chars (Type: {3})" -f "HKCU\$($script:UserRegSubKey)\Path (User)", $Audit.UserPathCount, $Audit.UserPathRawLen, $Audit.UserPathKind) -ForegroundColor Gray
    if ($Audit.SysPathRawLen -gt 2048 -or $Audit.UserPathRawLen -gt 2048) {
        Write-Host ' [WARNING] A PATH variable exceeds 2,048 legacy characters (modern Windows supports up to 32,767).' -ForegroundColor Yellow
    }
    Write-Host ''
}

# -----------------------------------------------------------------------------
# 5. Atomic Install / Update & PATH Configuration Engine
# -----------------------------------------------------------------------------
function Refresh-SessionPathFromRegistry {
    $sysState  = Get-RegistryPathState -Scope 'Machine'
    $userState = Get-RegistryPathState -Scope 'User'
    $sysExp  = @($sysState.Segments  | ForEach-Object { Expand-RegPathSegment $_ } | Where-Object { $_ })
    $userExp = @($userState.Segments | ForEach-Object { Expand-RegPathSegment $_ } | Where-Object { $_ })
    $procList = New-Object System.Collections.Generic.List[string]
    $seenProc = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($s in $sysExp)  { if ($seenProc.Add($s)) { [void]$procList.Add($s) } }
    foreach ($u in $userExp) { if ($seenProc.Add($u)) { [void]$procList.Add($u) } }
    $env:Path = ($procList -join ';')
}

function Invoke-NativeToolUpdate {
    param(
        [Parameter(Mandatory)]$AuditItem,
        [Parameter(Mandatory)]$Online
    )
    if ($script:CustomRoot -or -not $AuditItem.Found -or -not $AuditItem.InstallDirFound) {
        return $null
    }

    $t       = $AuditItem.Tool
    $instDir = $AuditItem.InstallDirFound
    $exePath = $AuditItem.Found.Primary.Exe

    # 1. WinGet-managed package update in place (preserves WinGet default folder & PATH ownership)
    if ($instDir -like '*\Microsoft\WinGet\Packages\*' -and (Get-Command 'winget.exe' -ErrorAction SilentlyContinue)) {
        $pkgId = switch ($t.Id) {
            'ytdlp'  { if ($instDir -like '*\yt-dlp.yt-dlp*') { 'yt-dlp.yt-dlp' } }
            'ffmpeg' { if ($instDir -like '*\Gyan.FFmpeg*')   { 'Gyan.FFmpeg' } }
            'deno'   { if ($instDir -like '*\DenoLand.Deno*') { 'DenoLand.Deno' } }
        }
        if ($pkgId) {
            Write-Host (" [NATIVE] Updating $($t.Name) in place via WinGet ($pkgId)...") -ForegroundColor Cyan
            $prevPref = $ErrorActionPreference
            $ErrorActionPreference = 'Continue'
            try {
                $wgArgs = @('upgrade', '--id', $pkgId, '--exact', '--accept-package-agreements', '--accept-source-agreements')
                if ($pkgId -eq 'yt-dlp.yt-dlp') { $wgArgs += '--skip-dependencies' }
                & winget.exe @wgArgs
                $wgCode = $LASTEXITCODE
                if ($wgCode -ne 0 -and $pkgId -eq 'yt-dlp.yt-dlp') {
                    & winget.exe upgrade --id $pkgId --exact --accept-package-agreements --accept-source-agreements
                    $wgCode = $LASTEXITCODE
                }
            } finally {
                $ErrorActionPreference = $prevPref
            }
            if ($wgCode -eq 0) {
                Refresh-SessionPathFromRegistry
                return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Installed'; Message = "Updated via WinGet ($pkgId)"; TargetDir = $null }
            }
            Write-Host (" [WARNING] WinGet upgrade exited with code $wgCode; falling back to direct update.") -ForegroundColor Yellow
        }
    }

    # 2. pip / standalone yt-dlp self-update in place
    if ($t.Id -eq 'ytdlp') {
        if ($instDir -like '*\Python*\Scripts*') {
            $pyRoot = Split-Path -Parent $instDir
            $pyExe  = Join-Path $pyRoot 'python.exe'
            if (Test-Path -LiteralPath $pyExe) {
                Write-Host " [NATIVE] Updating yt-dlp in place via Python pip..." -ForegroundColor Cyan
                $prevPref = $ErrorActionPreference
                $ErrorActionPreference = 'Continue'
                try {
                    & "$pyExe" -m pip install --upgrade yt-dlp
                    $pipCode = $LASTEXITCODE
                } finally {
                    $ErrorActionPreference = $prevPref
                }
                if ($pipCode -eq 0) {
                    return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Installed'; Message = "Updated via pip in $instDir"; TargetDir = $null }
                }
            }
        } elseif (-not ($instDir -ieq (Expand-RegPathSegment $t.InstallDir))) {
            Write-Host " [NATIVE] Updating standalone yt-dlp in place via yt-dlp -U..." -ForegroundColor Cyan
            $prevPref = $ErrorActionPreference
            $ErrorActionPreference = 'Continue'
            try {
                & "$exePath" -U
                $ytCode = $LASTEXITCODE
            } finally {
                $ErrorActionPreference = $prevPref
            }
            if ($ytCode -eq 0) {
                return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Installed'; Message = "Self-updated in $instDir"; TargetDir = $null }
            }
        }
    }

    # 3. nvm4w Node.js update in place (preserves C:\nvm4w\nodejs symlink)
    if ($t.Id -eq 'node' -and $env:NVM_SYMLINK -and ($instDir -ieq (Normalize-PathSegment $env:NVM_SYMLINK)) -and (Get-Command 'nvm.exe' -ErrorAction SilentlyContinue)) {
        Write-Host (" [NATIVE] Installing and activating Node.js v$($Online.Version) via nvm4w...") -ForegroundColor Cyan
        $prevPref = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try {
            & nvm.exe install $Online.Version
            $n1 = $LASTEXITCODE
            & nvm.exe use $Online.Version
            $n2 = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $prevPref
        }
        if ($n1 -eq 0 -and $n2 -eq 0) {
            return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Installed'; Message = "Activated Node v$($Online.Version) via nvm4w"; TargetDir = $null }
        }
        Write-Host " [WARNING] nvm4w update failed; falling back to direct archive install." -ForegroundColor Yellow
    }

    return $null
}

function Install-OrUpdateTool {
    param(
        [Parameter(Mandatory)]$AuditItem,
        [Parameter(Mandatory)][string]$TempRoot
    )
    $t      = $AuditItem.Tool
    $online = $AuditItem.Online

    if (-not $online) {
        $online = Get-OnlineReleaseInfo -ToolId $t.Id
    }
    if (-not $online) {
        return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Failed'; Message = 'Could not resolve official release metadata online.'; TargetDir = $null }
    }

    $nativeResult = Invoke-NativeToolUpdate -AuditItem $AuditItem -Online $online
    if ($nativeResult) {
        return $nativeResult
    }

    # If installed in non-writable System Program Files and not custom root, avoid blind write failure unless user-writable
    $targetDir = $t.InstallDir
    if ($AuditItem.InstallDirFound -and $AuditItem.InstallDirFound -like "$($script:ProgramFiles)*") {
        # Check write permission; if not admin, redirect cleanly to user-local InstallDir + prepend User PATH
        try {
            $probeFile = Join-Path $AuditItem.InstallDirFound ".write_probe_$([guid]::NewGuid().ToString('N').Substring(0,8))"
            [System.IO.File]::WriteAllText($probeFile, 'ok')
            Remove-Item -LiteralPath $probeFile -Force -ErrorAction SilentlyContinue
            $targetDir = $AuditItem.InstallDirFound
        } catch {
            Write-Host (" [INFO] $($t.Name) currently lives in read-only Program Files; installing managed copy to $targetDir") -ForegroundColor Yellow
        }
    }

    # Check if binary is currently running & locked
    $targetExe = Join-Path $targetDir $t.ExeName
    if (Test-Path -LiteralPath $targetExe) {
        $running = Get-Process -Name $t.ProcessName -ErrorAction SilentlyContinue | Where-Object {
            try { $_.Path -ieq $targetExe } catch { $false }
        }
        if ($running) {
            return [PSCustomObject]@{
                Id = $t.Id; Outcome = 'Skipped';
                Message = "$($t.ExeName) is currently running ($($running.Id -join ', ')). Close it first, then re-run.";
                TargetDir = $targetDir
            }
        }
    }

    $appDefaultDir = Join-Path $script:LocalAppData 'Programs\YT Rust Downloader'
    $useInnoSetup  = ($t.Id -eq 'app') -and (-not $script:CustomRoot) -and $online.SetupDownloadUrl -and (
        ($targetDir -ieq $appDefaultDir) -or
        ($AuditItem.InstallDirFound -and (Test-Path -LiteralPath (Join-Path $AuditItem.InstallDirFound 'unins000.exe')))
    )
    if ($useInnoSetup -and $AuditItem.InstallDirFound -and (Test-Path -LiteralPath (Join-Path $AuditItem.InstallDirFound 'unins000.exe'))) {
        $targetDir = $AuditItem.InstallDirFound
        $targetExe = Join-Path $targetDir $t.ExeName
    }

    $dlAssetName   = if ($useInnoSetup) { $online.SetupAssetName } else { $online.AssetName }
    $dlUrl         = if ($useInnoSetup) { $online.SetupDownloadUrl } else { $online.DownloadUrl }
    $dlChecksumUrl = if ($useInnoSetup) { $online.SetupChecksumUrl } else { $online.ChecksumUrl }

    $workDir = Join-Path $TempRoot $t.Id
    New-Item -ItemType Directory -Path $workDir -Force | Out-Null
    $dlFile  = Join-Path $workDir $dlAssetName

    Write-Host (" [DOWNLOAD] $($t.Name) v$($online.Version) <- $dlUrl") -ForegroundColor White
    if (-not (Invoke-FileDownload -Url $dlUrl -Destination $dlFile)) {
        return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Failed'; Message = "Download failed from $dlUrl"; TargetDir = $targetDir }
    }

    # Header sanity check ('MZ' for .exe, 'PK' for .zip)
    if (-not (Test-FileHeaderMagic -FilePath $dlFile -ExpectedKind $online.Kind)) {
        return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Failed'; Message = "Downloaded file failed binary header check ($($online.Kind))."; TargetDir = $targetDir }
    }

    # Strict SHA-256 verification required for all downloads (never bypass checksum verification)
    $expectedHash = $null
    if ($dlChecksumUrl) {
        $sumText = Invoke-HttpText -Url $dlChecksumUrl -TimeoutSec 12
        if ($sumText) {
            $expectedHash = Parse-Sha256Text -Text $sumText -AssetName $dlAssetName
        }
    }
    if (-not $expectedHash -and (-not $useInnoSetup) -and $online.ChecksumDigest -and ($online.ChecksumDigest -match '^[A-Fa-f0-9]{64}$')) {
        $expectedHash = $online.ChecksumDigest.ToLowerInvariant()
    }
    if (-not $expectedHash) {
        return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Failed'; Message = "Missing or unparseable SHA-256 checksum for $dlAssetName. Refusing unverified binary."; TargetDir = $targetDir }
    }
    $actualHash = (Get-FileHash -LiteralPath $dlFile -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actualHash -ne $expectedHash) {
        return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Failed'; Message = "SHA-256 mismatch! Expected $expectedHash, got $actualHash"; TargetDir = $targetDir }
    }
    Write-Host (" [VERIFY] SHA-256 verified ($($actualHash.Substring(0, 16))...)") -ForegroundColor Green

    # Stage & install atomically
    if ($useInnoSetup) {
        Write-Host (" [SETUP] Running verified Inno Setup installer -> $targetDir") -ForegroundColor White
        $setupArgs = @('/VERYSILENT', '/SP-', '/CLOSEAPPLICATIONS', '/NORESTART', "/DIR=`"$targetDir`"")
        $proc = Start-Process -FilePath $dlFile -ArgumentList $setupArgs -Wait -PassThru
        if ($proc.ExitCode -ne 0) {
            return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Failed'; Message = "Setup exited with code $($proc.ExitCode)."; TargetDir = $targetDir }
        }
        if (-not (Test-Path -LiteralPath $targetExe)) {
            return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Failed'; Message = "Expected $targetExe was not present after setup."; TargetDir = $targetDir }
        }
        Write-Host (" [INSTALLED] $($t.Name) -> $targetExe") -ForegroundColor Green
        return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Installed'; Message = "Installed v$($online.Version) -> $targetExe"; TargetDir = $targetDir }
    }

    New-Item -ItemType Directory -Path $targetDir -Force | Out-Null

    if ($online.Kind -eq 'exe') {
        $tmpDest = Join-Path $targetDir ($t.ExeName + '.staging')
        Copy-Item -LiteralPath $dlFile -Destination $tmpDest -Force
        Move-Item -LiteralPath $tmpDest -Destination $targetExe -Force
        if ($t.Id -eq 'app' -and $online.Version) {
            [IO.File]::WriteAllText(($targetExe + '.version'), $online.Version, [Text.UTF8Encoding]::new($false))
        }
        Write-Host (" [INSTALLED] $($t.Name) -> $targetExe") -ForegroundColor Green
        return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Installed'; Message = "Installed v$($online.Version) -> $targetExe"; TargetDir = $targetDir }
    }

    # Extract archive cleanly into temp folder first
    $extractDir = Join-Path $workDir 'extracted'
    New-Item -ItemType Directory -Path $extractDir -Force | Out-Null
    Write-Host (" [EXTRACT] Extracting $($online.AssetName) ...") -ForegroundColor White

    $extractedOk = $false
    try {
        [System.IO.Compression.ZipFile]::ExtractToDirectory($dlFile, $extractDir)
        $extractedOk = $true
    } catch {
        if (Get-Command 'tar.exe' -ErrorAction SilentlyContinue) {
            $prevPref = $ErrorActionPreference
            $ErrorActionPreference = 'Continue'
            try {
                & tar.exe -xf "$dlFile" -C "$extractDir" 2>$null
                if ($LASTEXITCODE -eq 0) { $extractedOk = $true }
            } finally {
                $ErrorActionPreference = $prevPref
            }
        }
    }
    if (-not $extractedOk) {
        return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Failed'; Message = "Archive extraction failed for $($online.AssetName)"; TargetDir = $targetDir }
    }

    if ($t.Id -eq 'ffmpeg') {
        $binSub = Get-ChildItem -LiteralPath $extractDir -Directory | ForEach-Object { Join-Path $_.FullName 'bin' } | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
        if (-not $binSub) {
            return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Failed'; Message = 'Could not locate bin/ directory inside FFmpeg archive.'; TargetDir = $targetDir }
        }
        Get-ChildItem -LiteralPath $binSub -File | ForEach-Object {
            $dst = Join-Path $targetDir $_.Name
            $stg = $dst + '.staging'
            Copy-Item -LiteralPath $_.FullName -Destination $stg -Force
            Move-Item -LiteralPath $stg -Destination $dst -Force
        }
    } elseif ($t.Id -eq 'deno') {
        $denoExeSrc = Get-ChildItem -LiteralPath $extractDir -Filter 'deno.exe' -Recurse -File | Select-Object -First 1
        if (-not $denoExeSrc) {
            return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Failed'; Message = 'Could not locate deno.exe inside Deno archive.'; TargetDir = $targetDir }
        }
        $stg = $targetExe + '.staging'
        Copy-Item -LiteralPath $denoExeSrc.FullName -Destination $stg -Force
        Move-Item -LiteralPath $stg -Destination $targetExe -Force
    } elseif ($t.Id -eq 'node') {
        $nodeExeSrc = Get-ChildItem -LiteralPath $extractDir -Filter 'node.exe' -Recurse -File | Select-Object -First 1
        if (-not $nodeExeSrc) {
            return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Failed'; Message = 'Could not locate node.exe inside Node.js archive.'; TargetDir = $targetDir }
        }
        $nodeSrcRoot = Split-Path -Parent $nodeExeSrc.FullName
        # Mirror Node.js zip contents (node.exe, npm, npx, corepack, node_modules) cleanly
        $prevPref = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try {
            & robocopy "$nodeSrcRoot" "$targetDir" /E /IS /IT /NFL /NDL /NJH /NJS /NC /NS /NP | Out-Null
            $rc = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $prevPref
        }
        if ($rc -ge 8) {
            # Fallback recursive Copy-Item if robocopy had an issue
            Copy-Item -Path (Join-Path $nodeSrcRoot '*') -Destination $targetDir -Recurse -Force
        }
    }

    if (-not (Test-Path -LiteralPath $targetExe)) {
        return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Failed'; Message = "Expected $targetExe was not present after install."; TargetDir = $targetDir }
    }

    Write-Host (" [INSTALLED] $($t.Name) v$($online.Version) -> $targetDir") -ForegroundColor Green
    return [PSCustomObject]@{ Id = $t.Id; Outcome = 'Installed'; Message = "Installed v$($online.Version) -> $targetDir"; TargetDir = $targetDir }
}

# -----------------------------------------------------------------------------
# 6. Action Selection & Safety Confirmation Gates
# -----------------------------------------------------------------------------
$audit = Invoke-FullToolsAudit
Show-AuditReport -Audit $audit

if ($script:CliMode -eq 'audit') {
    Write-Host '[SUCCESS] Read-only audit complete. No files or registry keys were modified.' -ForegroundColor Green
    Exit-Script 0
}

$selectedAction = $null
if ($script:CliMode -eq 'all')       { $selectedAction = '1' }
elseif ($script:CliMode -eq 'path-only') { $selectedAction = '3' }

if (-not $selectedAction) {
    $scopeText = if ($script:TargetScope -eq 'Machine') { 'System PATH (HKLM)' } else { 'User PATH (HKCU)' }
    Write-Host $script:DividerHeavy -ForegroundColor Gray
    Write-Host '  Select an action:' -ForegroundColor White
    Write-Host ("    [1] Sync All 5 Tools       (Install missing, update outdated, verify SHA-256, prepend $scopeText)") -ForegroundColor Cyan
    Write-Host '    [2] Choose Specific Tools  (Select by numbers, e.g. 1,2,3 or 1 3 5)' -ForegroundColor Cyan
    Write-Host ("    [3] Repair $scopeText Only (Add detected tool folders to $scopeText; zero downloads)") -ForegroundColor White
    Write-Host '    [4] Exit (No changes)' -ForegroundColor Gray
    Write-Host $script:DividerHeavy -ForegroundColor Gray
    Write-Host ''
    $choice = (Read-Host -Prompt 'Enter choice (1, 2, 3, or 4)').Trim()
    if ($choice -in @('1', '2', '3')) {
        $selectedAction = $choice
    } else {
        Write-Host ''
        Write-Host '[CANCELLED] No files or Environment PATH entries were modified. Exiting cleanly.' -ForegroundColor Yellow
        Exit-Script 0
    }
}

# Determine which tools are in scope
$selectedItems = @()
if ($selectedAction -eq '2') {
    Write-Host ''
    Write-Host ' Available Tools: [1] yt-dlp   [2] FFmpeg Suite   [3] Deno   [4] Node.js LTS   [5] YT Rust Downloader' -ForegroundColor White
    $rawPick = (Read-Host -Prompt ' Enter numbers/IDs separated by commas (e.g. 1,2,3) or N to cancel').Trim()
    if (-not $rawPick -or $rawPick -match '^(?i:n|no|cancel|exit)$') {
        Write-Host ''
        Write-Host '[CANCELLED] Selection cancelled. No changes were made.' -ForegroundColor Yellow
        Exit-Script 0
    }
    $tokens = @($rawPick -split '[,;\s]+' | Where-Object { $_ } | ForEach-Object { $_.Trim().ToLowerInvariant() })
    $selectedItems = @($audit.Items | Where-Object {
        ($tokens -contains [string]$_.Tool.Index) -or ($tokens -contains $_.Tool.Id)
    })
    if ($selectedItems.Count -eq 0) {
        Write-Host ''
        Write-Host '[ERROR] No matching tools were selected. Exiting safely without modifications.' -ForegroundColor Red
        Exit-Script 1
    }
} elseif ($script:CliTools.Count -gt 0) {
    $selectedItems = @($audit.Items | Where-Object {
        ($script:CliTools -contains [string]$_.Tool.Index) -or ($script:CliTools -contains $_.Tool.Id)
    })
    if ($selectedItems.Count -eq 0) {
        Write-Host '[ERROR] --tools filter matched none of: ytdlp, ffmpeg, deno, node, app' -ForegroundColor Red
        Exit-Script 1
    }
} else {
    $selectedItems = @($audit.Items)
}

# Short-circuit BEFORE asking for confirmation or UAC if selected tools are already complete
$itemsNeedingWork = @($selectedItems | Where-Object {
    if ($selectedAction -eq '3') {
        $_.Found -and $_.NeedsPathAction
    } else {
        (-not $_.Found) -or $_.NeedsBinaryAction -or $_.NeedsPathAction
    }
})

if ($itemsNeedingWork.Count -eq 0) {
    Write-Host ''
    Write-Host $script:DividerHeavy -ForegroundColor Green
    $upCount = ($selectedItems | Where-Object { $_.Found }).Count
    $skipCount = $selectedItems.Count - $upCount
    Write-Host '[OK] All selected software is already installed, up to date, and properly configured in PATH.' -ForegroundColor Green
    Write-Host '     Zero downloads, zero registry changes, and zero elevation prompts required.' -ForegroundColor Gray
    Write-Host $script:DividerHeavy -ForegroundColor Green
    Write-Host ''
    Write-Host $script:DividerHeavy -ForegroundColor Cyan
    Write-Host '[SUMMARY] Execution Metrics' -ForegroundColor Cyan
    Write-Host ("  Already Up-to-Date : $upCount") -ForegroundColor White
    Write-Host '  Installed/Updated  : 0' -ForegroundColor Gray
    Write-Host '  Env PATH Fixed     : 0' -ForegroundColor Gray
    Write-Host ("  Skipped            : $skipCount") -ForegroundColor $(if ($skipCount -gt 0) { 'Yellow' } else { 'Gray' })
    Write-Host '  Failed             : 0' -ForegroundColor Gray
    Write-Host $script:DividerHeavy -ForegroundColor Cyan
    Write-Host ''
    Write-Host '[SUCCESS] Environment verification complete. Nothing needed updating.' -ForegroundColor Green
    Exit-Script 0
}

# Conditional Confirmation & UAC Elevation Gate (only reached when writes ARE needed)
$needElevationNow = ($script:TargetScope -eq 'Machine') -and (-not $script:CanWriteSysDirect)

if (-not $script:CliYes) {
    Write-Host ''
    Write-Host $script:DividerHeavy -ForegroundColor Yellow
    if ($needElevationNow) {
        Write-Host ' WARNING: Administrator rights (UAC) are needed to update System Environment PATH (HKLM)' -ForegroundColor Yellow
        Write-Host '          and install machine-wide tools under %ProgramData%\YT-Downloader-Tools.' -ForegroundColor Yellow
    } elseif ($selectedAction -eq '3') {
        $regLabel = if ($script:TargetScope -eq 'Machine') { 'HKLM System Environment Path' } else { 'HKCU User Environment Path' }
        Write-Host (" WARNING: This will update $regLabel to include detected tool folders.") -ForegroundColor Yellow
        Write-Host '          Existing %VAR% expand strings and unrelated PATH entries will be preserved.' -ForegroundColor Yellow
    } else {
        $regLabel = if ($script:TargetScope -eq 'Machine') { 'HKLM System Environment Path' } else { 'HKCU User Environment Path' }
        Write-Host ' WARNING: This will download missing/outdated tools from official publishers, verify' -ForegroundColor Yellow
        Write-Host ("          SHA-256 checksums, install them, and prepend folders to $regLabel.") -ForegroundColor Yellow
    }
    Write-Host ("          Action items: " + (($itemsNeedingWork | ForEach-Object { $_.Tool.Name }) -join ', ')) -ForegroundColor Yellow
    Write-Host $script:DividerHeavy -ForegroundColor Yellow
    Write-Host ''

    if ($needElevationNow) {
        $confirm = (Read-Host -Prompt 'Type Y to elevate via UAC & proceed, U for User PATH only (no UAC), or N to cancel').Trim()
        if ($confirm -match '^(?i:u|user)$') {
            $script:TargetScope = 'User'
            $needElevationNow = $false
            Write-Host ''
            Write-Host '[INFO] Switched to User PATH (HKCU + %LOCALAPPDATA%) mode without UAC elevation.' -ForegroundColor Cyan
            $selectedIds = @($selectedItems | ForEach-Object { $_.Tool.Id })
            $audit = Invoke-FullToolsAudit
            $selectedItems = @($audit.Items | Where-Object { $selectedIds -contains $_.Tool.Id })
            $itemsNeedingUserWork = @($selectedItems | Where-Object {
                if ($selectedAction -eq '3') { $_.Found -and $_.NeedsPathAction }
                else { (-not $_.Found) -or $_.NeedsBinaryAction -or $_.NeedsPathAction }
            })
            if ($itemsNeedingUserWork.Count -eq 0) {
                $upCnt = ($selectedItems | Where-Object { $_.Found }).Count
                $skCnt = $selectedItems.Count - $upCnt
                Write-Host ''
                Write-Host '[OK] All selected software is already up to date and configured in User PATH (HKCU).' -ForegroundColor Green
                Write-Host $script:DividerHeavy -ForegroundColor Cyan
                Write-Host '[SUMMARY] Execution Metrics' -ForegroundColor Cyan
                Write-Host ("  Already Up-to-Date : $upCnt") -ForegroundColor White
                Write-Host '  Installed/Updated  : 0' -ForegroundColor Gray
                Write-Host '  User PATH Fixed    : 0' -ForegroundColor Gray
                Write-Host ("  Skipped            : $skCnt") -ForegroundColor $(if ($skCnt -gt 0) { 'Yellow' } else { 'Gray' })
                Write-Host '  Failed             : 0' -ForegroundColor Gray
                Write-Host $script:DividerHeavy -ForegroundColor Cyan
                Write-Host ''
                Write-Host '[SUCCESS] Environment verification complete. Nothing needed updating.' -ForegroundColor Green
                Exit-Script 0
            }
        } elseif ($confirm -notmatch '^(?i:y|yes)$') {
            Write-Host ''
            Write-Host '[CANCELLED] Execution cancelled by user. No files or Environment PATH entries were modified.' -ForegroundColor Yellow
            Exit-Script 0
        }
    } else {
        $confirm = (Read-Host -Prompt 'Type Y and press Enter to proceed, or N to cancel').Trim()
        if ($confirm -notmatch '^(?i:y|yes)$') {
            Write-Host ''
            Write-Host '[CANCELLED] Execution cancelled by user. No files or Environment PATH entries were modified.' -ForegroundColor Yellow
            Exit-Script 0
        }
    }
}

# Launch UAC-elevated instance if Machine (System PATH) writes are required and not Admin
if ($needElevationNow) {
    $batPath = if ($env:YT_TOOLS_BAT_PATH -and (Test-Path -LiteralPath $env:YT_TOOLS_BAT_PATH)) {
        $env:YT_TOOLS_BAT_PATH
    } else {
        Join-Path (Get-Location).Path 'Win_Install_YT_Downloader_Tools_And_Set_Env_Path.bat'
    }
    if (-not (Test-Path -LiteralPath $batPath)) {
        Write-Host '[ERROR] Could not locate batch file path for UAC self-elevation.' -ForegroundColor Red
        Exit-Script 1
    }

    $fwdFlags = New-Object System.Collections.Generic.List[string]
    if ($selectedAction -eq '3') {
        [void]$fwdFlags.Add('--path-only')
    } else {
        [void]$fwdFlags.Add('--all')
    }
    [void]$fwdFlags.Add('--system-path')
    if ($selectedItems.Count -lt $audit.Items.Count) {
        [void]$fwdFlags.Add('--tools')
        [void]$fwdFlags.Add((($selectedItems | ForEach-Object { $_.Tool.Id }) -join ','))
    }
    [void]$fwdFlags.Add('--yes')
    if (-not $script:CliMode) {
        [void]$fwdFlags.Add('--keep-open')
    }

    $flagJoined = ($fwdFlags -join ' ')
    Write-Host ''
    Write-Host '[ELEVATION] Requesting Windows Administrator permission (UAC) for System Environment PATH setup...' -ForegroundColor Cyan
    try {
        $proc = Start-Process -FilePath 'cmd.exe' -ArgumentList "/c `"`"$batPath`" $flagJoined`"" -Verb RunAs -Wait -PassThru -ErrorAction Stop
        $elevExit = if ($null -ne $proc.ExitCode) { [int]$proc.ExitCode } else { 0 }
        if ($elevExit -eq 0) {
            Write-Host '[SUCCESS] Elevated System Environment PATH operation finished cleanly.' -ForegroundColor Green
        } else {
            Write-Host ("[WARNING] Elevated process exited with code $elevExit.") -ForegroundColor Yellow
        }
        Exit-Script $elevExit
    } catch {
        Write-Host ''
        Write-Host '[CANCELLED] Administrator elevation was declined or failed. No changes were made.' -ForegroundColor Yellow
        Write-Host '[TIP] Re-run with --user-path to install per-user without Administrator permission.' -ForegroundColor Gray
        Exit-Script 1
    }
}

Write-Host ''

# -----------------------------------------------------------------------------
# 7. Execute Selected Operations with Counters & Temp Cleanup
# -----------------------------------------------------------------------------
$countUpToDate  = 0
$countInstalled = 0
$countPathFixed = 0
$countSkipped   = 0
$countFailed    = 0

$dirsToPrepend    = New-Object System.Collections.Generic.List[string]
$stalePathGlobs   = New-Object System.Collections.Generic.List[string]
$tempRoot         = Join-Path ([System.IO.Path]::GetTempPath()) ("Win_YTTools_" + $PID + "_" + [guid]::NewGuid().ToString('N').Substring(0, 8))
$script:ActiveTempRoot = $tempRoot

try {
    if ($selectedAction -ne '3') {
        New-Item -ItemType Directory -Path $tempRoot -Force | Out-Null
    }

    foreach ($item in $selectedItems) {
        $t = $item.Tool
        Write-Host $script:DividerLight -ForegroundColor Gray
        Write-Host (" [TASK] $($t.Name) ($($item.Status))") -ForegroundColor Cyan

        if ($selectedAction -eq '3') {
            if ($item.Found -and $item.InstallDirFound) {
                if (-not $item.NeedsPathAction) {
                    Write-Host (" [OK] Already configured in PATH ($($item.InstallDirFound))") -ForegroundColor Green
                    $countUpToDate++
                } else {
                    # Prefer managed tool dir if a copy already exists there
                    $preferredDir = $item.InstallDirFound
                    if (Test-Path -LiteralPath (Join-Path $t.InstallDir $t.ExeName)) {
                        $preferredDir = $t.InstallDir
                    }
                    [void]$dirsToPrepend.Add($preferredDir)
                    Write-Host (" [QUEUE] Will add $preferredDir to $script:TargetScope PATH") -ForegroundColor White
                }
            } else {
                Write-Host (" [SKIP] $($t.Name) is not installed yet; skipping PATH entry.") -ForegroundColor Yellow
                $countSkipped++
            }
            continue
        }

        if (-not $item.NeedsBinaryAction -and $item.Found) {
            $verLabel = if ($item.InstalledVersion) { "v$($item.InstalledVersion.Display)" } else { 'version unknown' }
            Write-Host (" [OK] Already up to date ($verLabel). Skipping download.") -ForegroundColor Green
            $countUpToDate++
            $targetForPath = if ($item.InstallDirFound) { $item.InstallDirFound } else { $t.InstallDir }
            if ($item.NeedsPathAction) {
                [void]$dirsToPrepend.Add($targetForPath)
            }
            continue
        }

        $res = Install-OrUpdateTool -AuditItem $item -TempRoot $tempRoot
        switch ($res.Outcome) {
            'Installed' {
                $countInstalled++
                if ($res.TargetDir) { [void]$dirsToPrepend.Add($res.TargetDir) }
                foreach ($g in $t.StalePathGlobs) { [void]$stalePathGlobs.Add($g) }
            }
            'Skipped' {
                Write-Host (" [WARNING] $($res.Message)") -ForegroundColor Yellow
                $countSkipped++
            }
            default {
                Write-Host (" [ERROR] $($res.Message)") -ForegroundColor Red
                $countFailed++
            }
        }
    }

    # Update Target (System HKLM or User HKCU) PATH safely if any directories queued
    if ($dirsToPrepend.Count -gt 0) {
        Write-Host $script:DividerLight -ForegroundColor Gray
        $targetRegName = if ($script:TargetScope -eq 'Machine') {
            if ($script:SysRegInHkcu) { "HKCU\$($script:SysRegSubKey)" } else { 'HKLM\...\Environment' }
        } else {
            "HKCU\$($script:UserRegSubKey)"
        }
        Write-Host (" [PATH] Updating $targetRegName\Path (prepending $($dirsToPrepend.Count) dir(s))...") -ForegroundColor White
        try {
            $pathRes = Set-RegistryPath -Scope $script:TargetScope -PrependDirs $dirsToPrepend.ToArray() -RemovePatterns $stalePathGlobs.ToArray()
            $countPathFixed = $dirsToPrepend.Count
            Write-Host (" [OK] $($script:TargetScope) PATH updated cleanly ($($pathRes.EntryCount) entries, $($pathRes.NewRaw.Length) chars, Kind=$($pathRes.ValueKind)).") -ForegroundColor Green
            foreach ($d in $dirsToPrepend) {
                Write-Host ("      + $d") -ForegroundColor Gray
            }
        } catch {
            Write-Host (" [ERROR] Failed to update $($script:TargetScope) PATH: $($_.Exception.Message)") -ForegroundColor Red
            $countFailed++
        }
    }
} finally {
    if (Test-Path -LiteralPath $tempRoot) {
        Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# -----------------------------------------------------------------------------
# 8. Post-Execution Verification & Summary
# -----------------------------------------------------------------------------
Write-Host ''
if ($selectedAction -ne '3' -and $countInstalled -gt 0) {
    Write-Host '[VERIFY] Verifying newly installed/updated binaries ...' -ForegroundColor White
    $postAudit = Invoke-FullToolsAudit -SkipOnline
    foreach ($pi in $postAudit.Items) {
        if ($selectedItems.Tool.Id -notcontains $pi.Tool.Id) { continue }
        $vStr = if ($pi.InstalledVersion) { "v$($pi.InstalledVersion.Display)" } else { 'missing' }
        $loc  = if ($pi.Found) { $pi.Found.Primary.Exe } else { 'not resolved' }
        Write-Host ("  - $($pi.Tool.Name.PadRight(20)) : $vStr  ($loc)") -ForegroundColor $(if ($pi.Found) { 'Green' } else { 'Yellow' })
    }
    Write-Host ''
}

$pathSummaryLabel = if ($script:TargetScope -eq 'Machine') { 'System PATH Fixed ' } else { 'User PATH Fixed   ' }
Write-Host $script:DividerHeavy -ForegroundColor Cyan
Write-Host '[SUMMARY] Execution Metrics' -ForegroundColor Cyan
Write-Host ("  Already Up-to-Date : $countUpToDate") -ForegroundColor White
Write-Host ("  Installed/Updated  : $countInstalled") -ForegroundColor Green
Write-Host ("  $pathSummaryLabel : $countPathFixed") -ForegroundColor Green
Write-Host ("  Skipped            : $countSkipped") -ForegroundColor Yellow
Write-Host ("  Failed             : $countFailed") -ForegroundColor $(if ($countFailed -gt 0) { 'Red' } else { 'Gray' })
Write-Host $script:DividerHeavy -ForegroundColor Cyan
Write-Host ''

if ($countFailed -gt 0) {
    Write-Host '[WARNING] Completed with one or more errors. Review the log lines above.' -ForegroundColor Yellow
    Exit-Script 1
}

Write-Host '[SUCCESS] All selected YT Rust Downloader suite operations completed cleanly.' -ForegroundColor Green
Exit-Script 0
