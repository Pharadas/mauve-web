<#
.SYNOPSIS
  Mauve Web — External Horizon Worldgen Crate Fetcher & Patcher (Windows)
.DESCRIPTION
  Populates wasm\vendor\{horizon-core,horizon-threads,horizon-world} locally
  from upstream Horizon (MIT) and applies wasm\patches\horizon-wasm.patch.
#>
param(
    [string]$HorizonDir = $env:HORIZON_DIR,
    [string]$RepoUrl = $(if ($env:HORIZON_REPO_URL) { $env:HORIZON_REPO_URL } else { "https://github.com/horizon-rust/horizon.git" }),
    [switch]$Force
)

$ErrorActionPreference = "Stop"

$WasmDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RootDir = Split-Path -Parent $WasmDir
$VendorDir = Join-Path $WasmDir "vendor"
$PatchFile = Join-Path $WasmDir "patches\horizon-wasm.patch"
$MarkerFile = Join-Path $VendorDir ".horizon-patched"

$HorizonCommit = "f4d8d62c31ec2b08046faded7bef1b476783f319"
$HorizonTag = "launcher@0.2.64"

if (-not (Test-Path $PatchFile)) {
    Write-Error "Missing Mauve WASM patch file: $PatchFile"
    exit 1
}

if (-not (Get-Command git -ErrorAction SilentlyContinue)) {
    Write-Error "git is required to apply horizon-wasm.patch (and fetch Horizon if needed)."
    exit 1
}

$PatchHash = (Get-FileHash -Algorithm SHA256 $PatchFile).Hash.ToLowerInvariant()
$ExpectedMarker = "${HorizonCommit}:${PatchHash}"

if (-not $Force `
    -and (Test-Path $MarkerFile) `
    -and (Test-Path (Join-Path $VendorDir "horizon-world\Cargo.toml")) `
    -and ((Get-Content $MarkerFile -Raw).Trim() -eq $ExpectedMarker)) {
    Write-Host "[MAUVE-WEB] wasm\vendor\ is already set up and patched ($($HorizonCommit.Substring(0,7)))."
    exit 0
}

if ([string]::IsNullOrWhiteSpace($HorizonDir)) {
    $Sibling = Join-Path (Split-Path -Parent $RootDir) "horizon"
    if ((Test-Path (Join-Path $Sibling "crates\horizon-world")) -or (Test-Path (Join-Path $Sibling ".git"))) {
        $HorizonDir = $Sibling
    }
}

$TmpRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("mauve-horizon-" + [System.Guid]::NewGuid().ToString("N").Substring(0, 8))
$StageDir = Join-Path $TmpRoot "vendor"
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

function Extract-FromGitRepo([string]$RepoPath, [string]$Ref) {
    $TarPath = Join-Path $TmpRoot "crates.tar"
    & git -C $RepoPath archive --format=tar -o $TarPath $Ref crates/horizon-core crates/horizon-threads crates/horizon-world
    if ($LASTEXITCODE -ne 0) { throw "git archive failed for $RepoPath ($Ref)" }
    & tar -xf $TarPath -C $StageDir --strip-components=1
    if ($LASTEXITCODE -ne 0) { throw "tar extraction failed" }
}

try {
    if (-not [string]::IsNullOrWhiteSpace($HorizonDir)) {
        if (-not (Test-Path $HorizonDir)) {
            throw "HORIZON_DIR does not exist: $HorizonDir"
        }
        $HasCommit = $false
        if (Test-Path (Join-Path $HorizonDir ".git")) {
            & git -C $HorizonDir cat-file -e "${HorizonCommit}^{commit}" 2>$null
            if ($LASTEXITCODE -eq 0) { $HasCommit = $true }
        }
        if ($HasCommit) {
            Write-Host "[MAUVE-WEB] Extracting pinned Horizon $($HorizonCommit.Substring(0,7)) from local git repo: $HorizonDir"
            Extract-FromGitRepo $HorizonDir $HorizonCommit
        } elseif (Test-Path (Join-Path $HorizonDir "crates\horizon-world\Cargo.toml")) {
            Write-Host "[MAUVE-WEB] Copying Horizon crates from local directory: $HorizonDir"
            Copy-Item -Recurse -Force (Join-Path $HorizonDir "crates\horizon-core") (Join-Path $StageDir "horizon-core")
            Copy-Item -Recurse -Force (Join-Path $HorizonDir "crates\horizon-threads") (Join-Path $StageDir "horizon-threads")
            Copy-Item -Recurse -Force (Join-Path $HorizonDir "crates\horizon-world") (Join-Path $StageDir "horizon-world")
        } else {
            throw "$HorizonDir does not contain crates\horizon-{core,threads,world}."
        }
    } else {
        Write-Host "[MAUVE-WEB] Fetching Horizon $($HorizonCommit.Substring(0,7)) from $RepoUrl ..."
        $FetchRepo = Join-Path $TmpRoot "repo"
        New-Item -ItemType Directory -Force -Path $FetchRepo | Out-Null
        & git -C $FetchRepo init -q
        & git -C $FetchRepo remote add origin $RepoUrl
        $Fetched = $false
        & git -C $FetchRepo fetch --depth 1 origin $HorizonCommit 2>$null
        if ($LASTEXITCODE -eq 0) { $Fetched = $true }
        if (-not $Fetched) {
            & git -C $FetchRepo fetch --depth 1 origin "refs/tags/${HorizonTag}" 2>$null
            if ($LASTEXITCODE -eq 0) { $Fetched = $true }
        }
        if (-not $Fetched) {
            Write-Error @"
Could not fetch Horizon commit $HorizonCommit from:
  $RepoUrl

If the upstream GitHub repo is temporarily unavailable, provide a local copy or mirror:
  set HORIZON_DIR=C:\path\to\horizon && build-wasm.bat
  set HORIZON_REPO_URL=https://<mirror>/horizon.git && build-wasm.bat
"@
            exit 1
        }
        Extract-FromGitRepo $FetchRepo "FETCH_HEAD"
    }

    $RemovePaths = @(
        "horizon-core\tests", "horizon-core\examples", "horizon-core\src\bin",
        "horizon-threads\examples",
        "horizon-world\tests", "horizon-world\examples", "horizon-world\src\bin", "horizon-world\src\main.rs"
    )
    foreach ($Rel in $RemovePaths) {
        $Full = Join-Path $StageDir $Rel
        if (Test-Path $Full) { Remove-Item -Recurse -Force $Full }
    }

    Write-Host "[MAUVE-WEB] Applying Mauve WASM patch (wasm\patches\horizon-wasm.patch) ..."
    Push-Location $StageDir
    try {
        & git apply --check $PatchFile
        if ($LASTEXITCODE -ne 0) { throw "git apply --check failed" }
        & git apply $PatchFile
        if ($LASTEXITCODE -ne 0) { throw "git apply failed" }
    } finally {
        Pop-Location
    }

    Set-Content -Path (Join-Path $StageDir ".horizon-patched") -Value $ExpectedMarker -NoNewline

    if (Test-Path $VendorDir) { Remove-Item -Recurse -Force $VendorDir }
    Move-Item -Path $StageDir -Destination $VendorDir
    Write-Host "[MAUVE-WEB] Horizon crates installed & patched into wasm\vendor\."
} finally {
    if (Test-Path $TmpRoot) { Remove-Item -Recurse -Force $TmpRoot }
}
