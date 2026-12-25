param([ValidateSet('doctor','test','build','run','smoke','check')][string]$Task='doctor',[int]$TimeoutSeconds=45)
$ErrorActionPreference='Stop'
Set-Location -LiteralPath $PSScriptRoot
. ./scripts/log.ps1
if(!$env:AETHER_TOOLCHAIN -and (Test-Path '.tools/rustup/toolchains/nightly-x86_64-pc-windows-gnu')){
 $env:RUSTUP_HOME=Join-Path $PSScriptRoot '.tools/rustup'
 $env:CARGO_HOME=Join-Path $PSScriptRoot '.tools/cargo'
 $env:AETHER_TOOLCHAIN='nightly-x86_64-pc-windows-gnu'
}
$q=(Get-Command qemu-system-x86_64.exe -ErrorAction SilentlyContinue).Source
if(!$q -and (Test-Path "$env:ProgramFiles\qemu\qemu-system-x86_64.exe")){$q="$env:ProgramFiles\qemu\qemu-system-x86_64.exe"}
if($Task -eq 'doctor'){
 "Host $env:PROCESSOR_ARCHITECTURE, PowerShell $($PSVersionTable.PSVersion)"
 foreach($tool in 'rustup','rustc','cargo','link.exe','qemu-system-x86_64.exe'){
   $cmd=Get-Command $tool -ErrorAction SilentlyContinue
   if($cmd){"$tool $($cmd.Source)"}else{"$tool missing from PATH"}
 }
 if($q){& $q --version}
 if(Get-Command rustup -ErrorAction SilentlyContinue){
   $nightly=if($env:AETHER_TOOLCHAIN){$env:AETHER_TOOLCHAIN}else{'nightly'}
   $versions=& rustup toolchain list
   $versions
   if($versions -match ('^'+[regex]::Escape($nightly)+'(-| |$)')){
     & rustup run $nightly rustc -Vv
     & rustup run $nightly cargo -V
     & rustup target list --installed --toolchain $nightly
     & rustup component list --installed --toolchain $nightly
   }else{"Missing or inaccessible toolchain: $nightly"}
 }
 return
}
if($Task -in 'check','test'){& ./tests/logs.ps1;if($Task -eq 'check'){return}}
$tc=if($env:AETHER_TOOLCHAIN){$env:AETHER_TOOLCHAIN}else{'nightly'}
function Invoke-AetherCargo {
 & rustup run $tc cargo @args
 if($LASTEXITCODE -ne 0){throw "Cargo failed: $args"}
}
if($Task -eq 'test'){Invoke-AetherCargo test -p framebuffer;return}
if(($Task -in 'smoke','run') -and !$q){throw 'QEMU missing. See README.md'}
$env:CARGO_TARGET_DIR=Join-Path $PSScriptRoot 'target'
Invoke-AetherCargo build --release -p kernel --target x86_64-unknown-none
Invoke-AetherCargo run --release -p xtask
if($Task -eq 'build'){return}
$base=@('-machine','pc','-accel','tcg','-smp','1','-m','256M','-vga','std','-nic','none','-no-reboot','-no-shutdown','-monitor','none','-drive','file=target/aether/aether.img,format=raw,if=ide,snapshot=on')
if($Task -eq 'run'){
 & $q @base -serial "file:target/aether/run-$([guid]::NewGuid()).log"
 if($LASTEXITCODE){throw 'QEMU returned an error'}
 return
}
foreach($n in 1,2){
 $log="target/aether/smoke-$([guid]::NewGuid()).log"
 $params=$base+@('-display','none','-serial',"file:$log")
 $proc=Start-Process -FilePath $q -ArgumentList $params -WorkingDirectory $PSScriptRoot -WindowStyle Hidden -PassThru
 try{
   $end=[datetime]::UtcNow.AddSeconds($TimeoutSeconds)
   while($true){
     if($proc.HasExited){throw "Guest exited early. See $log"}
     if([datetime]::UtcNow -gt $end){throw "Boot timed out. See $log"}
     Start-Sleep -Milliseconds 250
     if(Test-Path $log){
       $msg=Get-Content $log -Raw
       if($msg -match 'AETHER_FAIL|panic'){throw "Boot failure. See $log"}
       if(Test-AetherLog $msg){"Cold boot $n passed. See $log";break}
     }
   }
 }finally{if(!$proc.HasExited){$proc.Kill();$proc.WaitForExit()};$proc.Dispose()}
}
