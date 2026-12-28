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
            if(!$events -or $events -notmatch 'GPT_MIRRORS_OK' -or $events -notmatch 'STORAGE_READ_OK AHCI' -or $events -notmatch 'AETHER_READY'){
                throw "Guest SATA check failed. See $serial"
            }
            Write-Output 'PASS VirtualBox AHCI guest GPT read'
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
