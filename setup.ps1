param([switch]$Headless)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\scripts\environment.ps1"
. "$PSScriptRoot\scripts\install.ps1"

Invoke-AetherEnvironment $PSScriptRoot {
    New-Item -ItemType Directory -Path $tools -Force | Out-Null
    $issues = @()
    try { Install-AetherRust } catch { $issues += "Rust setup failed. $($_.Exception.Message)" }
    try { Install-AetherQemu } catch { $issues += "QEMU setup failed. $($_.Exception.Message)" }
    if ($issues.Count) { throw ($issues -join [Environment]::NewLine) }
    & .\dev.ps1 test
    & .\dev.ps1 smoke
    if (!$Headless) { & .\dev.ps1 launch }
}
