function Get-AetherDownload([string]$Url, [string]$Hash, [string]$File) {
    if ((Test-Path -LiteralPath $File) -and (Get-FileHash -LiteralPath $File).Hash -eq $Hash) { return }
    $temp = "$File.part"
    Invoke-AetherNative curl.exe --fail --location --silent --show-error --retry 3 --max-time 1200 --output $temp $Url
    if ((Get-FileHash -LiteralPath $temp).Hash -ne $Hash) { throw "SHA-256 mismatch for $Url" }
    Move-Item -LiteralPath $temp -Destination $File -Force
}

function Install-AetherRust {
    if (!(Get-Command rustup.exe -ErrorAction SilentlyContinue)) {
        $exe = Join-Path $tools 'rustup-init.exe'
        Get-AetherDownload 'https://static.rust-lang.org/rustup/archive/1.29.3/x86_64-pc-windows-msvc/rustup-init.exe' '38027d51d69a5d05493627a0634dbea52d6cd793c8f072d2373d3f4163eec7db' $exe
        Invoke-AetherNative $exe -y --no-modify-path --default-toolchain none --default-host x86_64-pc-windows-gnu
    }
    if (!(Test-Path -LiteralPath "$sysroot\bin\rustc.exe")) {
        Invoke-AetherNative rustup.exe toolchain install $tc --profile minimal --component 'rust-src,llvm-tools-preview,rustfmt,clippy' --target x86_64-unknown-none --no-self-update
    } else {
        Invoke-AetherNative rustup.exe component add --toolchain $tc rust-src llvm-tools-preview rustfmt clippy
        Invoke-AetherNative rustup.exe target add --toolchain $tc x86_64-unknown-none
    }
    # LLVM's archive tool is a multicall binary. Its dlltool mode handles import
    # libraries directly, without a separate MinGW assembler on Windows.
    $source = Join-Path $llvm 'llvm-ar.exe'
    $dest = Join-Path $tools 'bin\dlltool.exe'
    New-Item -ItemType Directory -Path "$tools\bin" -Force | Out-Null
    if (!(Test-Path -LiteralPath $dest) -or (Get-FileHash -LiteralPath $dest).Hash -ne (Get-FileHash -LiteralPath $source).Hash) {
        Copy-Item -LiteralPath $source -Destination $dest -Force
    }
    $help = & $dest --help
    if (!($help -match 'llvm-dlltool')) { throw 'LLVM dlltool check failed' }
    Invoke-AetherNative "$sysroot\bin\rustc.exe" -Vv
}

function Install-AetherQemu {
    $q = Find-AetherQemu
    if (!$q) {
        $seven = "$env:ProgramFiles\7-Zip\7z.exe"
        if (!(Test-Path -LiteralPath $seven)) { $seven = (Get-Command 7z.exe -ErrorAction SilentlyContinue).Source }
        if (!$seven) { throw 'Install 7-Zip or QEMU for Windows and retry .\setup.ps1 -Headless.' }
        # WinGet SoftwareFreedomConservancy.QEMU 11.2.0, Windows x64.
        $file = Join-Path $tools 'qemu-w64-setup-20261218.exe'
        Get-AetherDownload 'https://qemu.weilnetz.de/w64/2026/qemu-w64-setup-20261218.exe' '43314f79211c787b33cbee2647fd7dadeb95d805643c34613279663177a1e64a' $file
        Invoke-AetherNative $seven x $file "-o$tools\qemu" -y
        $q = Find-AetherQemu
    }
    if (!$q) { throw 'QEMU extraction failed' }
    Invoke-AetherNative $q --version
}
