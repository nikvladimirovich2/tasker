<#
.SYNOPSIS
  Installs an unsigned Tasker MSIX on this PC for testing, signed with a self-signed certificate.

.DESCRIPTION
  Run in an elevated PowerShell (the test certificate goes to LocalMachine\TrustedPeople).
  The certificate subject must equal the package Publisher, so it is read from the package.
  The original .msix is not changed (upload that one to Partner Center); a signed copy
  *.test-signed.msix is installed. -Uninstall removes the package and the test certificates.

.EXAMPLE
  pwsh -File packaging\msix\test-install.ps1 dist\Tasker-1.0.2-x64.msix
  pwsh -File packaging\msix\test-install.ps1 dist\Tasker-1.0.2-x64.msix -Uninstall
#>
#Requires -RunAsAdministrator
param(
    [Parameter(Mandatory)][string]$Msix,
    [switch]$Uninstall
)
$ErrorActionPreference = "Stop"
$Msix = (Resolve-Path $Msix).Path

Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::OpenRead($Msix)
try {
    $reader = New-Object IO.StreamReader($zip.GetEntry("AppxManifest.xml").Open())
    [xml]$manifest = $reader.ReadToEnd()
    $reader.Close()
} finally { $zip.Dispose() }
$name = $manifest.Package.Identity.Name
$publisher = $manifest.Package.Identity.Publisher
$friendly = "Tasker MSIX test certificate"

if ($Uninstall) {
    Get-AppxPackage -Name $name | Remove-AppxPackage
    foreach ($store in "Cert:\CurrentUser\My", "Cert:\LocalMachine\TrustedPeople") {
        Get-ChildItem $store | Where-Object { $_.FriendlyName -eq $friendly -or ($_.Subject -eq $publisher -and $store -like "*TrustedPeople") } | Remove-Item
    }
    Write-Host "Removed $name and the test certificates."
    return
}

$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.FriendlyName -eq $friendly -and $_.Subject -eq $publisher } | Select-Object -First 1
if (-not $cert) {
    $cert = New-SelfSignedCertificate -Type Custom -Subject $publisher -KeyUsage DigitalSignature -FriendlyName $friendly `
        -CertStoreLocation Cert:\CurrentUser\My -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
}
$cer = Join-Path $env:TEMP "tasker-msix-test.cer"
Export-Certificate -Cert $cert -FilePath $cer | Out-Null
Import-Certificate -FilePath $cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null

$signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\signtool.exe" |
    Sort-Object { [version]($_.Directory.Parent.Name) } -Descending | Select-Object -First 1
if (-not $signtool) { throw "signtool.exe not found (Windows SDK)" }
$signed = [IO.Path]::ChangeExtension($Msix, ".test-signed.msix")
Copy-Item $Msix $signed -Force
& $signtool.FullName sign /fd SHA256 /sha1 $cert.Thumbprint /s My $signed | Out-Host
if ($LASTEXITCODE) { throw "signtool failed" }

Add-AppxPackage -Path $signed -ForceApplicationShutdown -ForceUpdateFromAnyVersion
$pkg = Get-AppxPackage -Name $name
if (-not $pkg) { throw "package $name is not installed" }
Write-Host "Installed $($pkg.PackageFullName). Start menu: 'Tasks schedule'; terminal: tasker --version"
$pkg
