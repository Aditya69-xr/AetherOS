# Exercise orchestration in an isolated directory with no downloads or VM launches.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$folder = Join-Path $root "target\setup fixture $PID"
New-Item -ItemType Directory -Path "$folder\scripts" -Force | Out-Null
Copy-Item -LiteralPath "$root\setup.ps1","$root\rust-toolchain.toml" -Destination $folder
Copy-Item -LiteralPath "$root\scripts\environment.ps1" -Destination "$folder\scripts"
@(
    'function Install-AetherRust { $events.Add("rust"); if ($reject -eq "rust") { throw "simulated rust" } }'
    'function Install-AetherQemu { $events.Add("qemu"); if ($reject -eq "qemu") { throw "simulated qemu" } }'
) | Set-Content -LiteralPath "$folder\scripts\install.ps1"
@(
    'param($task)'
    '$events.Add($task)'
    'if ($task -eq $reject) { throw "simulated $task" }'
) | Set-Content -LiteralPath "$folder\dev.ps1"
$before = @($PWD.Path,$env:Path,$env:RUSTUP_HOME,$env:CARGO_HOME,$env:RUSTUP_TOOLCHAIN,$env:CARGO_TARGET_DIR,$env:CARGO_PROFILE_RELEASE_TRIM_PATHS) -join '|'
foreach ($reject in 'headless','window','rust','qemu','test','smoke') {
    $events = [Collections.Generic.List[string]]::new()
    try {
        & "$folder\setup.ps1" -Headless:($reject -eq 'headless')
        if ($reject -notin 'headless','window') { throw "setup ignored $reject" }
    } catch {
        if ($_.Exception.Message -notlike "*simulated $reject*") { throw }
    }
    $expected = switch ($reject) {
        'headless' { 'rust qemu test smoke' }
        'window'   { 'rust qemu test smoke launch' }
        'test'     { 'rust qemu test' }
        'smoke'    { 'rust qemu test smoke' }
        default    { 'rust qemu' }
    }
    if (($events -join ' ') -ne $expected) { throw "unexpected setup order for $reject ($events)" }
    $after = @($PWD.Path,$env:Path,$env:RUSTUP_HOME,$env:CARGO_HOME,$env:RUSTUP_TOOLCHAIN,$env:CARGO_TARGET_DIR,$env:CARGO_PROFILE_RELEASE_TRIM_PATHS) -join '|'
    if ($before -ne $after) { throw 'setup changed the calling shell' }
}
'PASS 6 setup simulations, including failure paths and environment restoration.'
