# Offline orchestration tests. No executable downloads, package installs or real guest runs.
$ErrorActionPreference='Stop'
$folder=Join-Path ([IO.Path]::GetTempPath()) ('Aether fixture '+[guid]::NewGuid())
New-Item -ItemType Directory -Path $folder | Out-Null
Copy-Item -LiteralPath "$PSScriptRoot/../setup.ps1" -Destination $folder
@'
param($task)
$global:events.Add("dev $task")
if($task -eq $global:reject){throw "simulated failure at $task"}
'@ | Set-Content (Join-Path $folder 'dev.ps1')
function rustup.exe {
    $global:LASTEXITCODE=0
    $global:events.Add("rustup $args")
    if($args[0] -eq 'toolchain' -and $args[1] -eq 'list' -and $global:installed){'nightly-x86_64-pc-windows-gnu'}
    if($args[1] -eq 'install' -and $args[6] -ne 'rust-src,llvm-tools-preview,rustfmt,clippy'){throw "unexpected component argument: $args"}
}
function Get-Command {
    param($Name,$ErrorAction)
    if ($Name -eq 'qemu-system-x86_64.exe'){return @{Source=(Join-Path $folder 'fake-qemu.ps1')}}
    if ($Name -eq 'rustup.exe'){return @{Source='rustup.exe'}}
    throw "unexpected command lookup $Name"
}
'$global:LASTEXITCODE=0' | Set-Content (Join-Path $folder 'fake-qemu.ps1')
$global:events=[Collections.Generic.List[string]]::new()
$global:installed=$false
$global:reject='none'
& (Join-Path $folder setup.ps1) -Headless
if(($events -join '|') -notlike '*dev check*rustup toolchain install*dev test|dev build|dev smoke'){throw "bad first run: $events"}
$events.Clear()
$global:installed=$true
& (Join-Path $folder setup.ps1)
if(($events -join '|') -notlike '*rustup component add*rustup target add*dev test|dev build|dev smoke|dev run'){throw 'bad repeat run'}
$events.Clear()
$global:reject='build'
try{& (Join-Path $folder setup.ps1);throw 'did not stop'}catch{if($_.Exception.Message -notlike '*simulated failure at build*'){throw}}
if($events.Contains('dev smoke') -or $events.Contains('dev run')){throw 'started guest with bad build'}
'PASS: three simulated setup flows. No installation or boot attempted.'

