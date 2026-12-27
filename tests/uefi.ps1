$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
. "$root\scripts\environment.ps1"
Invoke-AetherEnvironment $root {
    $cargo=Join-Path $sysroot 'bin\cargo.exe'
    Invoke-AetherNative $cargo build --locked --release -p kernel --target x86_64-unknown-none
    Invoke-AetherNative $cargo build --locked --release -p xtask --features uefi
    Invoke-AetherNative "$root\target\release\xtask.exe" uefi
    Invoke-AetherNative python -I -S -B "$root\tests\uefi.py"
}
