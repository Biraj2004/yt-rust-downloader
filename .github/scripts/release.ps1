param(
    [Parameter(Mandatory)][ValidateSet('Prepare', 'Package', 'Publish')][string]$Phase,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$versionPattern = '[0-9]+\.[0-9]+\.[0-9]+'
$manifestPattern = "(?m)(^\[package\]\r?\nname\s*=\s*`"yt-rust-downloader`"\r?\nversion\s*=\s*`")($versionPattern)(`")"
$lockPattern = "(?m)(^\[\[package\]\]\r?\nname\s*=\s*`"yt-rust-downloader`"\r?\nversion\s*=\s*`")($versionPattern)(`")"
$nativePaths = @('Cargo.toml', 'Cargo.lock', 'build.rs', 'src/', 'packaging/', ':(exclude,glob,icase)**/*.md')
$source = (git rev-parse HEAD).Trim()
$assetsDir = Join-Path $OutputDirectory 'assets'
$planFile = Join-Path $OutputDirectory 'plan.json'
$notesFile = Join-Path $OutputDirectory 'notes.md'

function Set-ReleaseVersion([string]$Version) {
    foreach ($item in @(@{File='Cargo.toml'; Pattern=$manifestPattern}, @{File='Cargo.lock'; Pattern=$lockPattern})) {
        $file = (Resolve-Path -LiteralPath $item.File).Path
        $text = [IO.File]::ReadAllText($file)
        $pattern = [regex]::new($item.Pattern)
        if ($pattern.Matches($text).Count -ne 1) { throw "Missing or ambiguous app version in $($item.File)." }
        $replacement = '${1}' + $Version + '${3}'
        [IO.File]::WriteAllText($file, $pattern.Replace($text, $replacement), [Text.UTF8Encoding]::new($false))
    }
}

function Get-TagSource([string]$Tag) {
    $commit = (git rev-list -1 $Tag).Trim()
    if ((git show -s --format=%s $commit) -ceq "Release $Tag") {
        return (git rev-parse "$commit^").Trim()
    }
    return $commit
}

function Test-Ancestor([string]$Older, [string]$Newer) {
    $PSNativeCommandUseErrorActionPreference = $false
    git merge-base --is-ancestor $Older $Newer
    if ($LASTEXITCODE -notin @(0, 1)) { throw 'Unable to compare release ancestry.' }
    return ($LASTEXITCODE -eq 0)
}

function Write-WorkflowPlan([bool]$Release, [string]$Version) {
    if ($env:GITHUB_OUTPUT) {
        "release=$($Release.ToString().ToLowerInvariant())", "version=$Version" |
            Add-Content -LiteralPath $env:GITHUB_OUTPUT -Encoding utf8
    }
}

function Get-AssetNames([string]$Version) {
    $prefix = "yt-rust-downloader-$Version"
    return @(
        "$prefix-windows-x64.exe",
        "$prefix-windows-x64.exe.sha256",
        "$prefix-windows-x64-setup.exe",
        "$prefix-windows-x64-setup.exe.sha256",
        "$prefix-third-party-licenses.txt"
    )
}

if ($Phase -eq 'Prepare') {
    $manifest = [regex]::Match((Get-Content Cargo.toml -Raw), $manifestPattern)
    if (!$manifest.Success) { throw 'Cargo.toml must declare a stable app version.' }
    $version = [version]$manifest.Groups[2].Value
    $stable = @(git tag --list | Where-Object { $_ -cmatch "^v?$versionPattern$" } |
        Sort-Object { [version]($_.TrimStart('v')) } -Descending)
    $latest = $stable | Select-Object -First 1
    if ($latest) {
        $lastVersion = [version]($latest.TrimStart('v'))
        $lastSource = Get-TagSource $latest
        if ($lastSource -ne $source -and (Test-Ancestor $source $lastSource)) {
            Write-Output "A newer source commit already has release tag $latest."
            Write-WorkflowPlan $false ''
            return
        }
        if ($lastSource -eq $source -and $latest.StartsWith('v')) {
            $version = $lastVersion
        } else {
            $next = [version]::new($lastVersion.Major, $lastVersion.Minor, $lastVersion.Build + 1)
            if ($version -lt $next) { $version = $next }
        }
    }
    $tag = "v$version"
    $previous = $null
    $previousSource = $null
    $publishedTags = $stable
    if ($env:GITHUB_ACTIONS -eq 'true') {
        $publishedTags = @(gh release list --repo $env:GITHUB_REPOSITORY --limit 100 --exclude-drafts --exclude-pre-releases --json tagName --jq '.[].tagName')
    }
    foreach ($candidate in $stable) {
        if ($candidate -cnotin $publishedTags) { continue }
        $candidateSource = Get-TagSource $candidate
        if ($candidateSource -ne $source -and (Test-Ancestor $candidateSource $source)) {
            $previous = $candidate
            $previousSource = $candidateSource
            break
        }
    }
    $range = if ($previousSource) { "$previousSource..$source" } else { $source }
    if ($previous -and !(git diff --name-only $previousSource $source -- $nativePaths)) {
        Write-Output "No native changes after $previous."
        Write-WorkflowPlan $false ''
        return
    }
    $commits = @(git log --max-count=12 '--format=%H%x09%s' $range -- $nativePaths)
    $url = 'https://github.com/Biraj2004/yt-rust-downloader'
    $notes = @(
        '## Windows x64 Downloads'
        ''
        'Both files run the same app and store settings and app-managed tools in `%LOCALAPPDATA%\YT Rust Downloader`. Choose the one that fits how you want to run it:'
        ''
        "- **Per-user Installer (``yt-rust-downloader-$version-windows-x64-setup.exe``) — Recommended for everyday use:** Installs into ``%LOCALAPPDATA%\Programs\YT Rust Downloader\`` (no admin rights required), adds a Start Menu shortcut (optional Desktop shortcut), registers in Windows **Installed apps** for clean removal, and upgrades in place when you run a newer installer."
        "- **Portable / Direct EXE (``yt-rust-downloader-$version-windows-x64.exe``) — No installation required:** Double-click to run directly from any folder without shortcuts or an Installed apps entry. Replace the ``.exe`` file to update."
        ''
        "SHA-256 checksums (``.sha256``) and dependency notices (``yt-rust-downloader-$version-third-party-licenses.txt``) are attached below."
        ''
        '## Changes'
        ''
    )
    foreach ($line in $commits) {
        $sha, $subject = $line -split "`t", 2
        $subject = [regex]::Replace($subject, '([\\`*_{}\[\]<>@])', '\$1')
        $notes += "- $subject ([$($sha.Substring(0, 7))]($url/commit/$sha))"
    }
    if (!$commits.Count) { $notes += '- Initial automated Windows release.' }
    $notes += ''
    if ($previous) { $notes += "**Full changelog** [$previous…$tag]($url/compare/$previous...$tag)" }
    else { $notes += "**Source** [$($source.Substring(0, 7))]($url/commit/$source)" }

    New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
    @{version="$version"; tag=$tag; source=$source} | ConvertTo-Json | Set-Content -LiteralPath $planFile -Encoding utf8
    $notes | Set-Content -LiteralPath $notesFile -Encoding utf8
    Set-ReleaseVersion "$version"
    Write-WorkflowPlan $true "$version"
    Write-Output "Prepared $tag from $source."
    return
}

$plan = Get-Content -Raw -LiteralPath $planFile | ConvertFrom-Json
if ($plan.source -cne $source -or $plan.version -cnotmatch "^$versionPattern$" -or $plan.tag -cne "v$($plan.version)") {
    throw 'The release plan does not match this checkout.'
}
$names = @(Get-AssetNames $plan.version)

if ($Phase -eq 'Package') {
    & ./packaging/package.ps1 -Portable -SkipBuild
    & ./packaging/package.ps1 -SkipBuild
    New-Item -ItemType Directory -Path $assetsDir -Force | Out-Null
    foreach ($name in $names) {
        $folder = if ($name.Contains('-setup.exe')) { 'dist' } else { 'executables' }
        Copy-Item -LiteralPath (Join-Path $folder $name) -Destination $assetsDir -Force
    }
}

foreach ($name in $names) {
    $file = Get-Item -LiteralPath (Join-Path $assetsDir $name)
    if ($file.Length -le 0) { throw "Missing release content: $name." }
    if ($name.EndsWith('.exe')) {
        $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        $expected = (Get-Content -Raw -LiteralPath "$($file.FullName).sha256").TrimEnd()
        if ($expected -cne "$hash  $name") { throw "Invalid checksum for $name." }
    }
}
if ($Phase -eq 'Package') { return }

$tag = $plan.tag
$repo = $env:GITHUB_REPOSITORY
if ($repo -ne 'Biraj2004/yt-rust-downloader') { throw "Unexpected release repository: $repo." }
if (git tag --list $tag) {
    if ((Get-TagSource $tag) -cne $source) { throw "Tag $tag points to another source commit." }
} else {
    Set-ReleaseVersion $plan.version
    git add -- Cargo.toml Cargo.lock
    if (git diff --cached --name-only) {
        git -c 'user.name=github-actions[bot]' -c 'user.email=41898282+github-actions[bot]@users.noreply.github.com' commit -m "Release $tag"
    }
    git tag $tag
    gh auth setup-git --hostname github.com
    git push origin "refs/tags/$tag"
}

$releases = gh release list --repo $repo --limit 100 --json tagName,isDraft | ConvertFrom-Json
$release = $releases | Where-Object tagName -CEQ $tag | Select-Object -First 1
if ($release -and !$release.isDraft) {
    Write-Output "$tag is already published."
    return
}
if (!$release) {
    gh release create $tag --repo $repo --verify-tag --draft --title "YT Rust Downloader $tag" --notes-file $notesFile
}
$files = @($names | ForEach-Object { Join-Path $assetsDir $_ })
gh release upload $tag @files --repo $repo --clobber
$remote = (gh release view $tag --repo $repo --json assets | ConvertFrom-Json).assets
foreach ($file in $files) {
    $local = Get-Item -LiteralPath $file
    if (!($remote | Where-Object { $_.name -ceq $local.Name -and $_.size -eq $local.Length })) {
        throw "GitHub did not receive the complete asset $($local.Name)."
    }
}
gh release edit $tag --repo $repo --draft=false --latest
$published = gh release view $tag --repo $repo --json isDraft,url | ConvertFrom-Json
if ($published.isDraft -or !$published.url) { throw "Could not confirm publication of $tag." }
Write-Output "Published $($published.url)"
