$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
. "$root\scripts\environment.ps1"
Invoke-AetherEnvironment $root {
    $cargo=Join-Path $sysroot 'bin\cargo.exe'
    Invoke-AetherNative $cargo build --locked --release -p kernel --bin pcnetcheck --features network-lab --target x86_64-unknown-none
    Invoke-AetherNative $cargo build --offline --locked --release -p xtask
    $dir="$root\target\pcnet-lab"
    $target="$dir\target\x86_64-unknown-none\release"
    New-Item -ItemType Directory -Force $target | Out-Null
    Copy-Item -LiteralPath "$root\target\x86_64-unknown-none\release\pcnetcheck" -Destination "$target\kernel" -Force
    Push-Location $dir
    try { Invoke-AetherNative "$root\target\release\xtask.exe" build } finally { Pop-Location }
    Invoke-AetherNative python -I -B -S "$root\tests\virtualbox_network.py"
}
