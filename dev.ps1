param(
    [ValidateSet('doctor','check','test','lint','build','run','launch','smoke','capture','soak','interact','latency','private','privacy','traffic')]
    [string]$Task = 'doctor',
    [ValidateRange(1,600)][int]$TimeoutSeconds = 45,
    [ValidateRange(1,7200)][int]$DurationSeconds = 60,
    [ValidateSet('720','900','1080')][string]$Display = '900',
    [ValidateSet('256','1024','2048','4096')][string]$Ram = '4096'
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\scripts\environment.ps1"

Invoke-AetherEnvironment $PSScriptRoot {
    $env:AETHER_DISPLAY = $Display
    $env:AETHER_RAM = $Ram
    if ($Task -eq 'doctor') { Show-AetherDoctor; return }
    $q = Find-AetherQemu
    if ($Task -in 'run','launch','smoke','capture','soak','interact','latency','private','privacy','traffic' -and !$q) { throw 'QEMU missing. Run .\setup.ps1 -Headless' }
    if ($Task -in 'launch','private') {
        if (!(Test-Path target\release\xtask.exe) -or !(Test-Path target\aether\aether.img)) {
            throw 'Missing build. Run .\setup.ps1 -Headless'
        }
        $mode=if ($Task -eq 'private') { 'private' } else { 'run' }
        Invoke-AetherNative .\target\release\xtask.exe $mode $q $TimeoutSeconds
        return
    }
    $cargo = Join-Path $sysroot 'bin\cargo.exe'
    if (!(Test-Path -LiteralPath $cargo)) { throw 'Pinned Rust missing. Run .\setup.ps1 -Headless' }
    if ($Task -eq 'check') {
        Invoke-AetherNative $cargo test --offline --locked -p boot-log
        return
    }
    if ($Task -eq 'test') {
        Invoke-AetherNative $cargo test --locked -p gx-video -p gx-net -p framebuffer -p boot-log -p aether-memory -p desktop -p notebook
        Invoke-AetherNative $cargo test --locked -p gx-parser --test protocol
        Invoke-AetherNative $cargo test --locked --release -p xtask
        & .\tests\setup.ps1
        return
    }
    if ($Task -eq 'lint') {
        Invoke-AetherNative $cargo fmt --all '--' --check
        Invoke-AetherNative $cargo clippy --locked --release -p gx-ui --features fault-lab --bin gx-ui --target x86_64-unknown-none '--' -D warnings
        Invoke-AetherNative $cargo clippy --locked --release -p kernel --features journal-lab --bin kernel --target x86_64-unknown-none '--' -D warnings
        Invoke-AetherNative $cargo clippy --locked -p gx-parser --lib --test protocol '--' -D warnings
        Invoke-AetherNative $cargo clippy --locked --release -p gx-video -p gx-net -p framebuffer -p boot-log -p aether-memory -p desktop -p notebook -p xtask --all-targets '--' -D warnings
        Invoke-AetherNative $cargo clippy --locked --release -p kernel --target x86_64-unknown-none '--' -D warnings
        return
    }
    Invoke-AetherNative $cargo build --locked --release -p kernel --target x86_64-unknown-none
    Invoke-AetherNative $cargo build --locked --release -p xtask
    Invoke-AetherNative .\target\release\xtask.exe build
    if ($Task -ne 'build') { Invoke-AetherNative .\target\release\xtask.exe $Task $q $TimeoutSeconds $DurationSeconds }
}
