param([switch]$CancelLab)
$profileName=if($CancelLab){'cancel-lab'}else{'internet'}
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
. "$root\scripts\environment.ps1"
Invoke-AetherEnvironment $root {
    $cargo=Join-Path $sysroot 'bin\cargo.exe'
    $wheel="$root\.tools\ziglang-0.14.1-py3-none-win_amd64.whl"
    if(!(Test-Path -LiteralPath $wheel)){
        Invoke-AetherNative python -m pip download --only-binary=:all: --no-deps --dest "$root\.tools" ziglang==0.14.1
    }
    if((Get-FileHash $wheel).Hash -ne 'e4f7e089a44d5ce34181853a90cdb8456e63c6640f5d44b844a117055326c375'){throw 'Zig wheel checksum mismatch'}
    if(!(Test-Path "$root\.tools\zig\ziglang\zig.exe")){
        Invoke-AetherNative python -I -m zipfile -e $wheel "$root\.tools\zig"
    }
    Invoke-AetherNative python -I -B -S "$root/scripts/verify-zig.py"
    & "$root/scripts/build-js.ps1"
    $oldJs=$env:AETHER_JS
    $env:AETHER_JS="$root\target\gx-js"
    $old=$env:RUSTFLAGS
    $oldCalc=$env:AETHER_CALC
    $oldUi=$env:AETHER_UI
    $oldVideo=$env:AETHER_VIDEO
    $oldNet=$env:AETHER_NET
    $oldTls=$env:AETHER_TLS
    $oldParser=$env:AETHER_PARSER
    try {
        $env:RUSTFLAGS='-Crelocation-model=static -Ccode-model=large'
        Invoke-AetherNative $cargo rustc --locked -p gx-parser --features guest --release --target x86_64-unknown-none --bin gx-parser '--' '-Clink-arg=-Tkernel/user/worker.ld' '-Clink-arg=--build-id=none' '-Cstrip=symbols'
        $env:AETHER_PARSER="$root\target\x86_64-unknown-none\release\gx-parser"
        $env:RUSTFLAGS='--cfg getrandom_backend="rdrand"'
        $kernelFlags=$env:RUSTFLAGS
        $env:CC_aether_tls="$root\scripts\zig-cc.cmd"
        $env:AR_aether_tls="llvm-ar"
        $env:CFLAGS_aether_tls="-target x86_64-freestanding -mcpu=baseline -nostdlibinc -ffreestanding -DRING_CORE_NOSTDLIBINC=1 -mno-red-zone -fPIC"
        if(!(Test-Path "$root\.tools\cargo\registry\src\*\ring-0.17.14")){
            Invoke-AetherNative $cargo fetch --locked
        }
        $env:AETHER_RING=(Get-Item "$root\.tools\cargo\registry\src\*\ring-0.17.14").FullName
        $env:ZIG_GLOBAL_CACHE_DIR="$root\target\zig-global"
        $env:ZIG_LOCAL_CACHE_DIR="$root\target\zig-local"
        $env:RUSTFLAGS='-Crelocation-model=static -Ccode-model=large'
        Invoke-AetherNative $cargo rustc --locked -Zjson-target-spec '-Zbuild-std=core,alloc' -Zbuild-std-features=compiler-builtins-mem -p gx-tls --features guest --release --target crates/gx-tls/aether-tls.json --bin gx-tls '--' '-Clink-arg=-Tcrates/gx-tls/tls.ld' '-Clink-arg=--build-id=none' '-Cstrip=symbols'
        $env:AETHER_TLS="$root\target\aether-tls\release\gx-tls"
        Invoke-AetherNative $cargo rustc --locked -p gx-net --features guest --release --target x86_64-unknown-none --bin gx-net '--' '-Clink-arg=-Tcrates/gx-tls/tls.ld' '-Clink-arg=--build-id=none' '-Cstrip=symbols'
        $env:AETHER_NET="$root\target\x86_64-unknown-none\release\gx-net"
        if(!(Test-Path "$root\.tools\cargo\registry\cache\*\vp8-decoder-0.1.3.crate")){
            Invoke-AetherNative $cargo fetch --locked
        }
        Invoke-AetherNative python -I -S -B scripts/prepare-video.py
        Invoke-AetherNative $cargo rustc --locked -p gx-video --features guest --release --target x86_64-unknown-none --bin gx-video '--' '-Clink-arg=-Tcrates/gx-tls/tls.ld' '-Clink-arg=--build-id=none' '-Cstrip=symbols'
        $env:AETHER_VIDEO="$root\target\x86_64-unknown-none\release\gx-video"
        $uiFeatures=if($CancelLab){'fault-lab'}else{'guest'}
        Invoke-AetherNative $cargo rustc --locked -p gx-ui --features $uiFeatures --release --target x86_64-unknown-none --bin gx-calc '--' '-Clink-arg=-Tcrates/gx-tls/tls.ld' '-Clink-arg=--build-id=none' '-Cstrip=symbols'
        $env:AETHER_CALC="$root\target\x86_64-unknown-none\release\gx-calc"
        Invoke-AetherNative $cargo rustc --locked -p gx-ui --features $uiFeatures --release --target x86_64-unknown-none --bin gx-ui '--' '-Clink-arg=-Tcrates/gx-tls/tls.ld' '-Clink-arg=--build-id=none' '-Cstrip=symbols'
        $env:AETHER_UI="$root\target\x86_64-unknown-none\release\gx-ui"
        $env:RUSTFLAGS=$kernelFlags
        Invoke-AetherNative $cargo build --locked --release -p kernel --features $profileName --bin kernel --target x86_64-unknown-none
    } finally { $env:AETHER_JS=$oldJs; $env:AETHER_CALC=$oldCalc; $env:AETHER_UI=$oldUi; $env:AETHER_VIDEO=$oldVideo; $env:AETHER_NET=$oldNet; $env:AETHER_TLS=$oldTls; $env:RUSTFLAGS=$old; $env:AETHER_PARSER=$oldParser }
    Invoke-AetherNative $cargo build --locked --release -p xtask --features uefi
    $dir="$root\target\$profileName"
    $dest="$dir\target\x86_64-unknown-none\release"
    New-Item -ItemType Directory -Force $dest | Out-Null
    Copy-Item "$root\target\x86_64-unknown-none\release\kernel" "$dest\kernel" -Force
    Push-Location $dir
    try { Invoke-AetherNative "$root\target\release\xtask.exe" build; Invoke-AetherNative "$root\target\release\xtask.exe" uefi } finally { Pop-Location }
}
