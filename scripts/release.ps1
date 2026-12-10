# Builds the installer into release\, replacing the old one, then deletes the build output.
#
#   .\scripts\release.ps1              signed installer plus latest.json, for a GitHub release
#   .\scripts\release.ps1 -Unsigned    installer only, with update checks left off
#
# Add -KeepBuild to leave the Rust build in place.
param(
    [string]$Key = "$env:USERPROFILE\.tauri\warren.key",
    [switch]$Unsigned,
    [switch]$KeepBuild
)

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

$version = (Get-Content src-tauri\tauri.conf.json -Raw | ConvertFrom-Json).version
$name = "Warren_${version}_x64-setup.exe"
$bundle = "src-tauri\target\release\bundle\nsis"

if (-not $env:WARREN_GITHUB_CLIENT_ID) {
    Write-Warning "WARREN_GITHUB_CLIENT_ID is not set, so sign-in will be off in this build."
}

$build = @("tauri", "build")
$config = $null
if (-not $Unsigned) {
    if (-not (Test-Path $Key) -or -not (Test-Path "$Key.pub")) {
        throw "No signing key at $Key. Make one with: pnpm tauri signer generate -w `"$Key`""
    }
    # The public half goes into this build only, so installed copies can check later downloads.
    $config = Join-Path $env:TEMP "warren-release.json"
    $settings = @{
        bundle  = @{ createUpdaterArtifacts = $true }
        plugins = @{ updater = @{ pubkey = (Get-Content "$Key.pub" -Raw).Trim() } }
    }
    [IO.File]::WriteAllText($config, ($settings | ConvertTo-Json -Depth 5))
    $build += @("--config", $config)

    if (-not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) {
        $typed = Read-Host "Password for the signing key" -AsSecureString
        $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Net.NetworkCredential]::new("", $typed).Password
        $forget = $true
    }
    $env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content $Key -Raw).Trim()
}

try {
    & pnpm @build
    if ($LASTEXITCODE -ne 0) { throw "The build failed." }
}
finally {
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY -ErrorAction SilentlyContinue
    if ($forget) { Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue }
    if ($config) { Remove-Item $config -ErrorAction SilentlyContinue }
}

# Only the newest release is kept.
New-Item -ItemType Directory -Force release | Out-Null
Get-ChildItem release -File | Where-Object { $_.Name -match "^(Warren_.*|latest\.json$)" } | Remove-Item
Copy-Item "$bundle\$name" release\

if (-not $Unsigned) {
    $latest = @{
        version   = $version
        notes     = "See the release page."
        pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
        platforms = @{
            "windows-x86_64" = @{
                signature = (Get-Content "$bundle\$name.sig" -Raw).Trim()
                url       = "https://github.com/Abudora-0/Warren/releases/download/v$version/$name"
            }
        }
    }
    # Without a byte order mark, which the updater cannot read.
    [IO.File]::WriteAllText("$root\release\latest.json", ($latest | ConvertTo-Json -Depth 5))
}

if (-not $KeepBuild) {
    & cargo clean --manifest-path src-tauri\Cargo.toml
    Remove-Item dist, test-results -Recurse -Force -ErrorAction SilentlyContinue
}

Get-ChildItem release | Format-Table Name, Length
if (-not $Unsigned) {
    Write-Host "To publish, upload both files to a release tagged v$version, for example:"
    Write-Host "gh release create v$version release\$name release\latest.json --notes-file docs\RELEASE_NOTES_$version.md"
}
