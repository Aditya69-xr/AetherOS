# Keep all toolchain state local, including when called from an existing shell.
function Invoke-AetherEnvironment([string]$Root, [scriptblock]$Body) {
    $saved = @{}
    foreach ($key in 'Path','RUSTUP_HOME','RUSTUP_TOOLCHAIN','CARGO_HOME','CARGO_TARGET_DIR','CARGO_PROFILE_RELEASE_TRIM_PATHS','AETHER_DISPLAY','AETHER_RAM','CC_aether_tls','AR_aether_tls','CFLAGS_aether_tls','AETHER_RING','ZIG_GLOBAL_CACHE_DIR','ZIG_LOCAL_CACHE_DIR') {
        $saved[$key] = [Environment]::GetEnvironmentVariable($key)
    }
    Push-Location -LiteralPath $Root
    try {
        $pin = Get-Content -LiteralPath 'rust-toolchain.toml' -Raw
        if ($pin -notmatch '(?m)^channel = "(nightly-\d{4}-\d{2}-\d{2}-x86_64-pc-windows-gnu)"') {
            throw 'Invalid Rust toolchain pin.'
        }
        $tc = $Matches[1]
        $tools = Join-Path $Root '.tools'
        $env:RUSTUP_HOME = Join-Path $tools 'rustup'
        $env:CARGO_HOME = Join-Path $tools 'cargo'
        $env:RUSTUP_TOOLCHAIN = $tc
        # Each bootloader stage must be allowed its own Cargo build directory.
        $env:CARGO_TARGET_DIR = $null
        # Inherit this in all four nested BIOS builds as well as the kernel.
        $env:CARGO_PROFILE_RELEASE_TRIM_PATHS = 'all'
        $sysroot = Join-Path $env:RUSTUP_HOME "toolchains\$tc"
        $llvm = Join-Path $sysroot 'lib\rustlib\x86_64-pc-windows-gnu\bin'
        $env:Path = "$tools\bin;$sysroot\bin;$llvm;$env:CARGO_HOME\bin;$env:USERPROFILE\.cargo\bin;$env:Path"
        & $Body
    } finally {
        foreach ($key in $saved.Keys) { [Environment]::SetEnvironmentVariable($key, $saved[$key]) }
        Pop-Location
    }
}

function Find-AetherQemu {
    $local = Join-Path $tools 'qemu\qemu-system-x86_64.exe'
    if (Test-Path -LiteralPath $local -PathType Leaf) { return $local }
    $cmd = Get-Command qemu-system-x86_64.exe -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    foreach ($dir in $env:ProgramFiles, "$env:LOCALAPPDATA\Programs") {
        $file = Join-Path $dir 'qemu\qemu-system-x86_64.exe'
        if (Test-Path -LiteralPath $file -PathType Leaf) { return $file }
    }
}

function Invoke-AetherNative {
    $Program = $args[0]
    $arguments = @($args | Select-Object -Skip 1)
    & $Program @arguments
    if ($LASTEXITCODE -ne 0) { throw "$args failed ($LASTEXITCODE)" }
}

function Show-AetherDoctor {
    "Host $env:PROCESSOR_ARCHITECTURE, PowerShell $($PSVersionTable.PSVersion)"
    "Project toolchain $tc"
    foreach ($tool in 'rustup.exe','rustc.exe','cargo.exe','link.exe','rust-lld.exe','dlltool.exe') {
        $cmd = Get-Command $tool -ErrorAction SilentlyContinue
        if ($cmd) { "$tool $($cmd.Source)" } else { "$tool absent (MSVC link.exe is optional)" }
    }
    $q = Find-AetherQemu
    if ($q) {
        "QEMU $q"
        & $q --version
        & $q -display help
    } else { 'QEMU missing. Run .\setup.ps1 -Headless' }
    # A proxy such as rustc.exe can auto-install the selected toolchain.
    # Only query already installed binaries, never invoke an unconfigured proxy.
    if (!(Test-Path -LiteralPath "$sysroot\bin\rustc.exe")) {
        'Missing pinned Rust. Run .\setup.ps1 -Headless'
        return
    }
    & "$sysroot\bin\rustc.exe" -Vv
    & "$sysroot\bin\cargo.exe" -V
    & "$llvm\rust-lld.exe" -flavor gnu --version
    if (!(Test-Path -LiteralPath "$tools\bin\dlltool.exe")) { 'Missing LLVM dlltool. Run .\setup.ps1 -Headless' }
    if (Get-Command rustup.exe -ErrorAction SilentlyContinue) {
        & rustup.exe -V
        & rustup.exe target list --installed --toolchain $tc
        $components = & rustup.exe component list --installed --toolchain $tc
        $components
        foreach ($part in 'rust-src','llvm-tools','rustfmt','clippy','rust-std-x86_64-unknown-none') {
            if (!($components -match "^$part(-|$)")) { "Missing $part. Run .\setup.ps1 -Headless" }
        }
    }
}
