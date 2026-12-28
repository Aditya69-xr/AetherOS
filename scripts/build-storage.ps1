param([switch]$Audio,[switch]$Journal)
if($Journal -and $Audio){throw 'Choose one lab profile'}
$ErrorActionPreference='Stop'
$profileName=if($Journal){'journal-lab'}elseif($Audio){'audio-lab'}else{'storage-lab'}
$root=Split-Path -Parent $PSScriptRoot
. "$root\scripts\environment.ps1"
Invoke-AetherEnvironment $root {
    $cargo=Join-Path $sysroot 'bin\cargo.exe'
    Invoke-AetherNative $cargo build --locked --release -p kernel --features $profileName --bin kernel --target x86_64-unknown-none
    Invoke-AetherNative $cargo build --locked --release -p xtask --features uefi
    $dir=if($Journal){"$root\target\journal"}else{"$root\target\storage"}
    $dest="$dir\target\x86_64-unknown-none\release"
    New-Item -ItemType Directory -Force $dest | Out-Null
    Copy-Item "$root\target\x86_64-unknown-none\release\kernel" "$dest\kernel" -Force
    Push-Location $dir
    try { Invoke-AetherNative "$root\target\release\xtask.exe" build; Invoke-AetherNative "$root\target\release\xtask.exe" uefi } finally { Pop-Location }
}
