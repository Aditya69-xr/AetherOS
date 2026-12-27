param([switch]$Show)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
. "$root\scripts\environment.ps1"
Invoke-AetherEnvironment $root {
    $cargo=Join-Path $sysroot 'bin\cargo.exe'
    Invoke-AetherNative $cargo build --locked --target-dir target/native-build --release -p kernel --bin kernel --bin pcnetcheck --features native-reader --target x86_64-unknown-none
    Invoke-AetherNative $cargo build --locked --release -p xtask
    foreach ($role in 'client','server') {
        $dir="$root\target\native-reader\$role"
        $target="$dir\target\x86_64-unknown-none\release"
        $binary=if($role -eq 'client'){'kernel'}else{'pcnetcheck'}
        New-Item -ItemType Directory -Force $target | Out-Null
        Copy-Item -LiteralPath "$root\target\native-build\x86_64-unknown-none\release\$binary" -Destination "$target\kernel" -Force
        Push-Location $dir
        try { Invoke-AetherNative "$root\target\release\xtask.exe" build } finally { Pop-Location }
    }
    if ($Show) {
        Invoke-AetherNative python -I -B -S "$root\tests\virtualbox_network.py" --reader --show
    } else {
        Invoke-AetherNative python -I -B -S "$root\tests\virtualbox_network.py" --reader
    }
}
