<#
.SYNOPSIS
  Builds the Microsoft Store package dist\Tasker-<version>-x64.msix from target\release\tasker.exe.

.DESCRIPTION
  The package is NOT signed: Partner Center signs it after certification. To install it on your own PC
  before uploading, use packaging\msix\test-install.ps1 (self-signed test certificate).

  Identity values come from Partner Center → the app → Product management → Product identity:
    -IdentityName          Package/Identity/Name                 (env MSIX_IDENTITY_NAME)
    -Publisher             Package/Identity/Publisher, "CN=..."  (env MSIX_PUBLISHER)
    -PublisherDisplayName  Package/Properties/PublisherDisplayName (env MSIX_PUBLISHER_DISPLAY_NAME)
  Without them placeholders are used: such a package installs locally but Partner Center rejects it.

  Needs the Windows 10/11 SDK (makeappx.exe, makepri.exe): preinstalled on GitHub windows runners,
  locally: Visual Studio Installer → "Windows 11 SDK", or winget install Microsoft.WindowsSDK.10.0.26100

.EXAMPLE
  cargo build --release -p tasker
  pwsh packaging\msix\build-msix.ps1 -Version 1.0.2 -IdentityName 12345Nik.TasksSchedule -Publisher "CN=1A2B..." -PublisherDisplayName nikvladimirovic
#>
param(
    [Parameter(Mandatory)][string]$Version,
    [string]$Exe = "target\release\tasker.exe",
    [string]$IdentityName = $env:MSIX_IDENTITY_NAME,
    [string]$Publisher = $env:MSIX_PUBLISHER,
    [string]$PublisherDisplayName = $env:MSIX_PUBLISHER_DISPLAY_NAME,
    [string]$OutDir = "dist",
    [switch]$RequireIdentity
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot\..\..").Path
Set-Location $root

if (-not $IdentityName -or -not $Publisher -or -not $PublisherDisplayName) {
    $msg = "MSIX identity is not set (MSIX_IDENTITY_NAME / MSIX_PUBLISHER / MSIX_PUBLISHER_DISPLAY_NAME): placeholders are used, Partner Center will reject this package"
    if ($RequireIdentity) { throw $msg }
    Write-Warning $msg
    if (-not $IdentityName) { $IdentityName = "Nikvladimirovic.TasksSchedule" }
    if (-not $Publisher) { $Publisher = "CN=nikvladimirovic" }
    if (-not $PublisherDisplayName) { $PublisherDisplayName = "nikvladimirovic" }
}
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version must be x.y.z (got '$Version')" }
$v4 = "$Version.0"

$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" -ErrorAction SilentlyContinue |
    Sort-Object { [version]($_.Directory.Parent.Name) } -Descending | Select-Object -First 1
if (-not $sdk) { throw "Windows SDK not found (makeappx.exe)" }
$bin = $sdk.DirectoryName
Write-Host "Windows SDK: $bin"

$work = Join-Path $root "target\msix"
$layout = Join-Path $work "layout"
if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Force "$layout\Assets" | Out-Null

Copy-Item $Exe "$layout\tasker.exe"
Copy-Item README.md, LICENSE "$layout\"
if (Test-Path THIRD_PARTY_LICENSES.html) { Copy-Item THIRD_PARTY_LICENSES.html "$layout\" }
else { Write-Warning "THIRD_PARTY_LICENSES.html missing (cargo about generate --workspace about.hbs -o THIRD_PARTY_LICENSES.html)" }
Copy-Item packaging\msix\Assets\*.png "$layout\Assets\"

$esc = { param($s) [Security.SecurityElement]::Escape($s) }
$manifest = (Get-Content -Raw -Encoding UTF8 packaging\msix\AppxManifest.xml).
    Replace('@IDENTITY_NAME@', (& $esc $IdentityName)).
    Replace('@PUBLISHER@', (& $esc $Publisher)).
    Replace('@PUBLISHER_DISPLAY_NAME@', (& $esc $PublisherDisplayName)).
    Replace('@VERSION@', $v4)
if ($manifest -match '@[A-Z_]+@') { throw "unfilled placeholder $($Matches[0])" }
[xml]$null = $manifest  # fail here with a clear message if the XML is malformed
[IO.File]::WriteAllText("$layout\AppxManifest.xml", $manifest, [Text.UTF8Encoding]::new($false))

# resources.pri: lets Windows pick Assets\*.scale-NNN / targetsize-NN for the logos named in the manifest
& "$bin\makepri.exe" createconfig /cf "$work\priconfig.xml" /dq en-US /pv 10.0.0 /o | Out-Host
if ($LASTEXITCODE) { throw "makepri createconfig failed" }
& "$bin\makepri.exe" new /pr $layout /cf "$work\priconfig.xml" /mn "$layout\AppxManifest.xml" /of "$work\resources.pri" /o | Out-Host
if ($LASTEXITCODE) { throw "makepri new failed" }
Move-Item "$work\resources.pri" "$layout\resources.pri"

New-Item -ItemType Directory -Force $OutDir | Out-Null
$out = Join-Path (Resolve-Path $OutDir).Path "Tasker-$Version-x64.msix"
& "$bin\makeappx.exe" pack /d $layout /p $out /o | Out-Host
if ($LASTEXITCODE) { throw "makeappx pack failed" }
Write-Host "MSIX: $out ($((Get-Item $out).Length) bytes), identity $IdentityName $v4, publisher $Publisher"
