param([switch]$Headless)
$ErrorActionPreference='Stop'
Set-Location -LiteralPath $PSScriptRoot
$env:RUSTUP_HOME=Join-Path $PSScriptRoot '.tools\rustup'
$env:CARGO_HOME=Join-Path $PSScriptRoot '.tools\cargo'
$env:AETHER_TOOLCHAIN='nightly-x86_64-pc-windows-gnu'
$tc=$env:AETHER_TOOLCHAIN
$env:Path="$env:USERPROFILE\.cargo\bin;$env:CARGO_HOME\bin;$env:Path"
function Install-AetherPackage([string]$Id){
    $wg=Get-Command winget.exe -ErrorAction SilentlyContinue
    if(!$wg){throw "WinGet unavailable. Cannot install $Id."}
    & $wg.Source install --exact --id $Id --source winget --silent --disable-interactivity --accept-package-agreements --accept-source-agreements
    if($LASTEXITCODE -ne 0){throw "WinGet failed for $Id ($LASTEXITCODE)"}
}
function Find-AetherQemu{
    $cmd=Get-Command qemu-system-x86_64.exe -ErrorAction SilentlyContinue
    if($cmd){return $cmd.Source}
    foreach($file in @("$env:ProgramFiles\qemu\qemu-system-x86_64.exe","$env:LOCALAPPDATA\Programs\qemu\qemu-system-x86_64.exe")){
        if(Test-Path -LiteralPath $file){return $file}
    }
}
function Invoke-AetherRustup{
    & rustup.exe @args
    if($LASTEXITCODE){throw "rustup failed ($LASTEXITCODE) on $($args[0])"}
}
$issues=@()
& ./dev.ps1 check
try {
    if(!(Get-Command rustup.exe -ErrorAction SilentlyContinue)){Install-AetherPackage 'Rustlang.Rustup'}
    $existing=Invoke-AetherRustup toolchain list
    if(!($existing -match "^$tc( |$)")){
        Invoke-AetherRustup toolchain install $tc --profile minimal --component 'rust-src,llvm-tools-preview,rustfmt,clippy' --target x86_64-unknown-none
    } else {
        Invoke-AetherRustup component add --toolchain $tc rust-src llvm-tools-preview rustfmt clippy
        Invoke-AetherRustup target add --toolchain $tc x86_64-unknown-none
    }
    Invoke-AetherRustup run $tc rustc -Vv
    & ./dev.ps1 test
    & ./dev.ps1 build
} catch { $issues+="Rust build: $($_.Exception.Message)" }
try {
    if(!(Find-AetherQemu)){Install-AetherPackage 'SoftwareFreedomConservancy.QEMU'}
    $q=Find-AetherQemu
    if(!$q){throw 'QEMU executable still missing after installation'}
    $env:Path="$(Split-Path -Parent $q);$env:Path"
    & $q --version
    if($LASTEXITCODE){throw 'Cannot start QEMU'}
} catch { $issues+="QEMU: $($_.Exception.Message)" }
if($issues.Count){throw ($issues -join [Environment]::NewLine)}
& ./dev.ps1 smoke
if(!$Headless){& ./dev.ps1 run}

