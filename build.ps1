# Builds the release: fetches the pinned PawnIO installer, compiles, and writes the exe, a zip and
# SHA-256 checksums to dist/. Local folder paths are remapped so they do not end up in the binary.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

# The PawnIO sensor driver installer (GPL-2.0, https://github.com/namazso/PawnIO) is embedded unmodified
# so CPU temperatures work without a separate download. The hash pins the official 2.2.0 release.
$pawnIo = @{
    Url    = 'https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe'
    Sha256 = '1F519A22E47187F70A1379A48CA604981C4FCF694F4E65B734AAA74A9FBA3032'
    Path   = Join-Path $PSScriptRoot 'third-party/PawnIO_setup.exe'
}
if (-not (Test-Path $pawnIo.Path) -or (Get-FileHash $pawnIo.Path -Algorithm SHA256).Hash -ne $pawnIo.Sha256) {
    Write-Host '==> Fetching PawnIO installer'
    New-Item -ItemType Directory -Force (Split-Path $pawnIo.Path) | Out-Null
    Invoke-WebRequest -Uri $pawnIo.Url -OutFile $pawnIo.Path -UseBasicParsing
    if ((Get-FileHash $pawnIo.Path -Algorithm SHA256).Hash -ne $pawnIo.Sha256) {
        throw 'The downloaded PawnIO installer does not match the expected SHA-256 hash.'
    }
}

Write-Host "==> Building Task Manager+ $version"
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$env:RUSTFLAGS = "--remap-path-prefix=$cargoHome=cargo --remap-path-prefix=$PSScriptRoot=src-root --remap-path-prefix=$env:USERPROFILE=home"
# cargo reports progress on stderr, which Windows PowerShell would treat as an error.
$ErrorActionPreference = 'Continue'
cargo build --release --locked
$ErrorActionPreference = 'Stop'
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

$dist = Join-Path $PSScriptRoot 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
$exe = Join-Path $dist "TaskManagerPlus-$version.exe"
Copy-Item target/release/taskmanagerplus.exe $exe -Force
$zip = Join-Path $dist "TaskManagerPlus-$version.zip"
Compress-Archive -Path $exe -DestinationPath $zip -Force
# LF line endings, so `sha256sum -c SHA256SUMS.txt` also works on Linux and in Git Bash.
$sums = (Get-FileHash $exe, $zip -Algorithm SHA256 | ForEach-Object { "$($_.Hash.ToLower())  $(Split-Path $_.Path -Leaf)" }) -join "`n"
[IO.File]::WriteAllText((Join-Path $dist 'SHA256SUMS.txt'), "$sums`n")
Get-Content (Join-Path $dist 'SHA256SUMS.txt')
