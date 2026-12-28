$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
. "$root\scripts\environment.ps1"
Invoke-AetherEnvironment $root {
    $cargo=Join-Path $sysroot 'bin\cargo.exe'
    $old=$env:RUSTFLAGS
    $oldNet=$env:AETHER_NET
    $oldTls=$env:AETHER_TLS
    $oldParser=$env:AETHER_PARSER
    try {
        $env:RUSTFLAGS='-Crelocation-model=static -Ccode-model=large'
        Invoke-AetherNative $cargo rustc --locked -p gx-parser --features guest --release --target x86_64-unknown-none --bin gx-parser '--' '-Clink-arg=-Tkernel/user/worker.ld' '-Clink-arg=--build-id=none' '-Cstrip=symbols'
        $env:AETHER_PARSER="$root\target\x86_64-unknown-none\release\gx-parser"
        $env:RUSTFLAGS='--cfg getrandom_backend="rdrand" --cfg aes_backend="soft" --cfg chacha20_backend="soft" --cfg poly1305_backend="soft" --cfg polyval_backend="soft" --cfg sha2_backend="soft" --cfg curve25519_dalek_backend="serial"'
        $kernelFlags=$env:RUSTFLAGS
        $env:RUSTFLAGS+=' -Crelocation-model=static -Ccode-model=large'
        Invoke-AetherNative $cargo rustc --locked -p gx-tls --features guest --release --target x86_64-unknown-none --bin gx-tls '--' '-Clink-arg=-Tcrates/gx-tls/tls.ld' '-Clink-arg=--build-id=none' '-Cstrip=symbols'
        $env:AETHER_TLS="$root\target\x86_64-unknown-none\release\gx-tls"
        Invoke-AetherNative $cargo rustc --locked -p gx-net --features guest --release --target x86_64-unknown-none --bin gx-net '--' '-Clink-arg=-Tcrates/gx-tls/tls.ld' '-Clink-arg=--build-id=none' '-Cstrip=symbols'
        $env:AETHER_NET="$root\target\x86_64-unknown-none\release\gx-net"
        $env:RUSTFLAGS=$kernelFlags
        Invoke-AetherNative $cargo build --locked --release -p kernel --features internet --bin kernel --target x86_64-unknown-none
    } finally { $env:AETHER_NET=$oldNet; $env:AETHER_TLS=$oldTls; $env:RUSTFLAGS=$old; $env:AETHER_PARSER=$oldParser }
    Invoke-AetherNative $cargo build --locked --release -p xtask --features uefi
    $dir="$root\target\internet"
    $dest="$dir\target\x86_64-unknown-none\release"
    New-Item -ItemType Directory -Force $dest | Out-Null
    Copy-Item "$root\target\x86_64-unknown-none\release\kernel" "$dest\kernel" -Force
    Push-Location $dir
    try { Invoke-AetherNative "$root\target\release\xtask.exe" build; Invoke-AetherNative "$root\target\release\xtask.exe" uefi } finally { Pop-Location }
}
