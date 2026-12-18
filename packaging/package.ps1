param(
    [string]$Compiler,
    [string]$Binary,
    [string]$Target = $env:CARGO_BUILD_TARGET,
    [switch]$SkipBuild,
    [switch]$Portable
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
if (!$Binary) { $Binary = Join-Path $repo 'target/release/yt-rust-downloader.exe' }
if (!$Portable -and !$Compiler) {
    $candidates = @(
        (Join-Path $repo '.local/Inno/ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6/ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 7/ISCC.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs/Inno Setup 6/ISCC.exe')
    )
    $Compiler = $candidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
    if (!$Portable -and !$Compiler) { $Compiler = (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source }
}
if (!$Portable -and !$Compiler) { throw 'Install Inno Setup 6.7+ or 7 and pass its ISCC.exe path with -Compiler.' }

Push-Location $repo
try {
    if (!$SkipBuild) {
        cargo build --release --locked
        if ($LASTEXITCODE) { throw 'Release build failed.' }
    }
    $Binary = (Resolve-Path -LiteralPath $Binary).Path
    $version = [regex]::Match((Get-Content -Raw Cargo.toml), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
    if (!$version) { throw 'Missing package version.' }
    $buildDir = Join-Path $repo 'target'
    New-Item -ItemType Directory -Path $buildDir -Force | Out-Null
    if (!$Target) {
        $versionFile = Join-Path $buildDir 'packaging-rust-version.txt'
        $probe = Start-Process -FilePath (Get-Command rustc.exe).Source -ArgumentList '-vV' `
            -RedirectStandardOutput $versionFile -WindowStyle Hidden -Wait -PassThru
        if ($probe.ExitCode) { throw 'Unable to identify the Rust target.' }
        $Target = (Get-Content $versionFile | Where-Object { $_ -like 'host: *' }) -replace '^host: ', ''
    }
    if ($Target -notin @('x86_64-pc-windows-msvc', 'x86_64-pc-windows-gnu')) {
        throw "Unsupported packaging target: $Target"
    }
    $metadataFile = Join-Path $buildDir 'packaging-cargo-metadata.json'
    $probe = Start-Process -FilePath (Get-Command cargo.exe).Source `
        -ArgumentList @('metadata','--locked','--format-version','1','--filter-platform',$Target) `
        -RedirectStandardOutput $metadataFile -WindowStyle Hidden -Wait -PassThru
    if ($probe.ExitCode) { throw 'Unable to enumerate dependency notices.' }
    $metadata = Get-Content -LiteralPath $metadataFile -Raw | ConvertFrom-Json
    if (!$metadata.resolve) { throw 'Cargo metadata did not contain resolved dependencies.' }
    $resolved = [Collections.Generic.HashSet[string]]::new()
    foreach ($node in $metadata.resolve.nodes) { [void]$resolved.Add($node.id) }
    $notice = Join-Path $repo 'target/third-party-licenses.txt'
    $writer = [IO.StreamWriter]::new($notice, $false, [Text.UTF8Encoding]::new($false))
    try {
        $writer.WriteLine('THIRD-PARTY LICENSES')
        foreach ($package in ($metadata.packages | Where-Object { $_.source -and $resolved.Contains($_.id) } | Sort-Object name,version)) {
            $directory = Split-Path $package.manifest_path -Parent
            $writer.WriteLine()
            $writer.WriteLine("## $($package.name) $($package.version) ($($package.license))")
            $writer.WriteLine($package.repository)
            $files = Get-ChildItem -LiteralPath $directory -File |
                Where-Object { $_.Name -match '^(LICENSE|LICENCE|COPYING|NOTICE)(\b|[_-])' }
            if ($package.name -eq 'epaint' -and (Test-Path (Join-Path $directory 'fonts'))) {
                $files = @($files) + @(Get-ChildItem -LiteralPath (Join-Path $directory 'fonts') -File |
                    Where-Object { $_.Name -match 'license|^(OFL|UFL)\.' })
            }
            foreach ($file in $files) {
                $writer.WriteLine()
                $writer.WriteLine($file.Name)
                $writer.WriteLine([IO.File]::ReadAllText($file.FullName))
            }
        }
    } finally {
        $writer.Dispose()
    }
    if ($Portable) {
        $destination = Join-Path $repo 'executables'
        New-Item -ItemType Directory -Path $destination -Force | Out-Null
        $output = Join-Path $destination "yt-rust-downloader-$version-windows-x64.exe"
        Copy-Item -LiteralPath $Binary -Destination $output -Force
        Copy-Item -LiteralPath $notice -Destination (Join-Path $destination "yt-rust-downloader-$version-third-party-licenses.txt") -Force
    } else {
        & $Compiler "/DAppVersion=$version" "/DAppBinary=$Binary" "/DNotice=$notice" (Join-Path $PSScriptRoot 'setup.iss')
        if ($LASTEXITCODE) { throw 'Installer build failed.' }
        $output = Join-Path $repo "dist/yt-rust-downloader-$version-windows-x64-setup.exe"
    }
    $hash = (Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $(Split-Path $output -Leaf)" | Set-Content -LiteralPath "$output.sha256" -Encoding ascii
    Write-Output $output
} finally {
    Pop-Location
}
