# Run from a clean Git checkout with the Windows x64 GNU Rust toolchain.
param([string]$OutputDirectory = (Join-Path $PSScriptRoot '..\dist'))
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $toolchain = '+stable-x86_64-pc-windows-gnu'
    $meta = & cargo $toolchain metadata --offline --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cargo metadata failed.' }
    $version = $meta.packages[0].version
    $tag = "DiskFlow-v$version"
    $out = (New-Item -ItemType Directory -Path $OutputDirectory -Force).FullName
    $work = Join-Path $meta.target_directory 'package-win'
    New-Item -ItemType Directory -Path $work -Force | Out-Null
    $dirty = & git status --porcelain --untracked-files=normal
    if ($LASTEXITCODE -or $dirty) { throw 'Use a clean Git checkout for releases.' }
    & cargo $toolchain fmt --check
    if ($LASTEXITCODE) { throw 'Formatting check failed.' }
    & cargo $toolchain clippy --offline --locked --all-targets -- -D warnings
    if ($LASTEXITCODE) { throw 'Clippy failed.' }
    & cargo $toolchain test --offline --locked
    if ($LASTEXITCODE) { throw 'Tests failed.' }
    & cargo $toolchain build --offline --release --locked
    if ($LASTEXITCODE) { throw 'Release build failed.' }
    $exe = Join-Path $meta.target_directory 'release\DiskFlow.exe'
    $info = (Get-Item -LiteralPath $exe).VersionInfo
    if ($info.ProductName -ne 'DiskFlow' -or $info.FileVersion -ne $version -or $info.ProductVersion -ne $version) {
        throw 'Windows version resource does not match Cargo.toml.'
    }
    $start = Join-Path $work 'START.txt'
    Copy-Item -LiteralPath 'docs\START.txt' -Destination $start -Force
    $binary = Join-Path $out "$tag-windows-x64.zip"
    $source = Join-Path $out "$tag-source.zip"
    Compress-Archive -LiteralPath $exe,$start -DestinationPath $binary -Force
    & git archive --format=zip "--output=$source" "--prefix=$tag/" HEAD
    if ($LASTEXITCODE) { throw 'Source archive failed.' }
    $hashes = foreach ($file in @($binary,$source)) {
        $sum = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
        "$sum  $([IO.Path]::GetFileName($file))"
    }
    $hashes | Set-Content -LiteralPath (Join-Path $out 'SHA256SUMS.txt') -Encoding ascii
    Write-Output $hashes
} finally {
    Pop-Location
}
