param([switch]$VirtualSSD)
# Only use with locally generated, trusted Aether test images.
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$exe=Join-Path $env:ProgramFiles 'Oracle\VirtualBox\VBoxManage.exe'
function Invoke-PortableCheck {
    & $exe @args
    if ($LASTEXITCODE) {throw "VirtualBox check failed for $($args[0])"}
}
$zip=Get-Content "$root\target\portable.log" -Tail 1
if($VirtualSSD){
    python -I -B -S "$root\tests\portable_privacy.py" $zip
    if($LASTEXITCODE){throw 'Portable guest archive check failed'}
}
$dir=Join-Path $root ('target\verify-portable-'+[guid]::NewGuid())
Expand-Archive -LiteralPath $zip -DestinationPath $dir
$config=(Get-ChildItem -LiteralPath $dir -Filter '*.vbox').FullName
$id=([xml](Get-Content -LiteralPath $config -Raw)).VirtualBox.Machine.uuid.Trim('{}')
$expected=(Get-FileHash "$root\target\internet\target\aether\aether-uefi.img").Hash
if($VirtualSSD){
    $vm=[xml](Get-Content -LiteralPath $config -Raw)
    $controllers=$vm.VirtualBox.Machine.Hardware.StorageControllers.StorageController
    if($controllers.name -ne "SATA" -or $controllers.type -ne "AHCI" -or $controllers.AttachedDevice.nonrotational -ne "true"){throw 'Expected one AHCI SSD'}
    $expected=(Get-FileHash (Join-Path (Split-Path $zip) "$($vm.VirtualBox.Machine.name)\boot.raw")).Hash
}
Invoke-PortableCheck clonemedium disk "$dir\boot.vdi" "$dir\verified.img" --format RAW
if ((Get-FileHash "$dir\verified.img").Hash -ne $expected) {throw 'Different boot disk'}
Invoke-PortableCheck registervm $config
$started=$false
try {
    $info=Invoke-PortableCheck showvminfo $id --machinereadable
    foreach ($setting in 'VMState="poweroff"','uart2="off"','uartmode1="disconnected"','nic1="nat"','memory=4096','firmware="EFI64"','clipboard="disabled"','draganddrop="disabled"') {
        if($info -cnotcontains $setting){throw "Missing $setting"}
    }
    if($VirtualSSD) {
        # Boot the extracted copy with a temporary COM1 diagnostic log. The
        # archive is untouched and the subsequent live check has COM1 detached.
        $serial=Join-Path $dir 'read-check.log'
        Invoke-PortableCheck modifyvm $id --uartmode1 file $serial
        try {
            Invoke-PortableCheck startvm $id --type headless
            $started=$true
            $deadline=(Get-Date).AddSeconds(60)
            do {
                Start-Sleep -Milliseconds 400
                $events=if(Test-Path $serial){Get-Content $serial -Raw}
            } until ($events -match 'AETHER_READY|AETHER_FAIL' -or (Get-Date) -gt $deadline)
            if(!$events -or $events -notmatch "(?m)^STORAGE_SECTORS $((Get-Item "$dir/verified.img").Length / 512)\r?$" -or $events -notmatch 'GPT_MIRRORS_OK' -or $events -notmatch 'STORAGE_READ_OK AHCI' -or $events -notmatch 'UI_RING3_OK' -or $events -notmatch 'AETHER_READY'){
                throw "Guest SATA check failed. See $serial"
            }
            $kernel="$root\target\internet\target\x86_64-unknown-none\release\kernel"
            $markers=python -I -S -B "$root\tests\uefi_image.py" --guest-files "$dir\verified.img" $kernel
            if($LASTEXITCODE -or $markers.Count -ne 2){throw 'Invalid expected boot files'}
            foreach($marker in $markers){
                if(!$events.Contains($marker)){throw "Guest FAT read failed. See $serial"}
                Write-Output "PASS VirtualBox AHCI guest GPT and FAT read $marker"
            }
            function Wait-VideoEvent($token,$count=1){
                $deadline=(Get-Date).AddSeconds(45)
                do {
                    Start-Sleep -Milliseconds 150
                    $events=Get-Content $serial -Raw
                    if($events -match 'VIDEO_(LOAD_)?ERROR|AETHER_FAIL'){throw "Playback failed. See $serial"}
                    if([regex]::Matches($events,$token).Count -ge $count){return}
                } while((Get-Date) -lt $deadline)
                throw "Timed out on $token. See $serial"
            }
            Invoke-PortableCheck controlvm $id keyboardputscancode 1d 32 b2 9d
            Wait-VideoEvent VIDEO_STARTED
            Start-Sleep -Milliseconds 1900
            Invoke-PortableCheck controlvm $id keyboardputscancode 39 b9
            Wait-VideoEvent VIDEO_PAUSED
            Start-Sleep -Milliseconds 300
            Invoke-PortableCheck controlvm $id screenshotpng "$dir\video.png"
            Start-Sleep -Milliseconds 550
            Invoke-PortableCheck controlvm $id screenshotpng "$dir\still.png"
            Invoke-PortableCheck controlvm $id keyboardputscancode 39 b9
            Wait-VideoEvent VIDEO_DONE
            Wait-VideoEvent VIDEO_REAP_OK
            Start-Sleep -Milliseconds 250
            Invoke-PortableCheck controlvm $id screenshotpng "$dir\last.png"
            Add-Type -AssemblyName System.Drawing
            function Get-ImageSamples($name){
                $img=[Drawing.Bitmap]::new("$dir\$name.png")
                try{
                    foreach($dx in -150,-75,0,75,150){
                        foreach($dy in -75,-30,0,30,75){
                            $img.GetPixel($img.Width/2+$dx,$img.Height/2+$dy).ToArgb()
                        }
                    }
                }finally{$img.Dispose()}
            }
            $first=Get-ImageSamples video
            if(($first -join ',') -ne ((Get-ImageSamples still) -join ',')){throw 'Paused image changed'}
            $last=Get-ImageSamples last
            if(@(0..24 | Where-Object {$first[$_] -ne $last[$_]}).Count -lt 10){throw 'Video image static'}
            Invoke-PortableCheck controlvm $id keyboardputscancode 39 b9
            Wait-VideoEvent VIDEO_STARTED 2
            Invoke-PortableCheck controlvm $id keyboardputscancode 01 81
            Wait-VideoEvent VIDEO_REAP_OK 2
            Write-Output 'PASS VP8 frames, pause, resume, replay and cancel with frame recovery'
            Write-Output "$dir\video.png"
        } finally {
            if($started){Invoke-PortableCheck controlvm $id poweroff; $started=$false}
            Invoke-PortableCheck modifyvm $id --uartmode1 disconnected
        }
    }
    Invoke-PortableCheck startvm $id --type headless
    $started=$true
    Start-Sleep -Seconds 10
    Invoke-PortableCheck controlvm $id keyboardputscancode 1d 26 a6 9d
    Start-Sleep -Milliseconds 500
    Invoke-PortableCheck controlvm $id keyboardputstring example.org
    Start-Sleep -Milliseconds 500
    Invoke-PortableCheck controlvm $id keyboardputscancode 1c 9c
    Start-Sleep -Seconds 9
    Invoke-PortableCheck controlvm $id screenshotpng "$dir\portable.png"
    Write-Output "$dir\portable.png"
} finally {
    if($started){Invoke-PortableCheck controlvm $id poweroff}
    Invoke-PortableCheck unregistervm $id
}
