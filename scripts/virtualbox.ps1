param([switch]$PrepareOnly,[switch]$Reader,[switch]$Workspace,[switch]$Uefi,[switch]$Internet,[switch]$Portable,[switch]$VirtualSSD,[switch]$CancelLab,[ValidateSet(64,96)][int]$SsdMiB=64)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$exe=Join-Path $env:ProgramFiles 'Oracle\VirtualBox\VBoxManage.exe'
$image=Join-Path $root 'target\aether\aether.img'
if ($Internet) {
    if ($Workspace -or $Reader) {throw 'Separate native internet profile required.'}
    $image=Join-Path $root 'target\internet\target\aether\aether.img'
}
if ($Uefi) {
    if ($Workspace -or $Reader) { throw 'UEFI test uses a dedicated offline VM.' }
    $image=Join-Path $root 'target\aether\aether-uefi.img'
    if($Internet){ $image=Join-Path $root 'target\internet\target\aether\aether-uefi.img' }
}
if($CancelLab){
    if(!$Internet -or !$Uefi -or !$PrepareOnly -or $Portable -or $VirtualSSD){throw 'Dedicated UEFI test VM required'}
    $image=Join-Path $root 'target\cancel-lab\target\aether\aether-uefi.img'
}
if (!(Test-Path -LiteralPath $exe)) { throw 'Install Oracle VirtualBox 7 for Windows first.' }
if (!(Test-Path -LiteralPath $image)) { throw 'Build Aether before creating the VM.' }
function Invoke-AetherVBox {
    & $exe @args
    if ($LASTEXITCODE) { throw "VirtualBox command failed ($($args[0]))" }
}
if($VirtualSSD){
    if(!$Portable -or !$Internet -or !$Uefi -or !$PrepareOnly){throw 'SSD test only supports portable EFI exports'}
    $image=python -I -B -S "$root\tests\virtual_ssd.py" --mib $SsdMiB
    if($LASTEXITCODE -or !(Test-Path -LiteralPath $image -PathType Leaf)){throw 'SSD preflight failed'}
}
$bus=if($VirtualSSD){'SATA'}else{'IDE'}
$hash=(Get-FileHash -LiteralPath $image -Algorithm SHA256).Hash
$name='Aether OS - '+$hash.Substring(0,10)
if($Internet){$name='Gxsink Native - '+$hash.Substring(0,10)}
if($CancelLab){$name='Gxsink Cancel Lab - '+$hash.Substring(0,10)}
if($Uefi -and !$Internet){$name='Aether UEFI - '+$hash.Substring(0,10)}
if($Workspace -and $Reader){throw 'Reader cannot mount a workspace disk.'}
if($Workspace){$name='Aether Workspace - '+$hash.Substring(0,10)}
if($Reader){ $name='Gxsink Reader - '+$hash.Substring(0,10) }
$folder=Join-Path $root 'virtual-machines'
if ($Portable) {
    if (!$Internet -or !$Uefi -or !$PrepareOnly) {throw 'Portable export requires -Internet -Uefi -PrepareOnly'}
    $name='Aether Native '+$hash.Substring(0,10)
    $folder=Join-Path $root ('target\portable-'+[guid]::NewGuid())
}
$vm=Join-Path $folder $name
$marker=Join-Path $vm 'machine.id'
if (!(Test-Path -LiteralPath $marker)) {
    if (Test-Path -LiteralPath $vm) {throw "Existing directory preserved at $vm."}
    Invoke-AetherVBox createvm --name $name --basefolder $folder --ostype Other_64 --register
    $id=([xml](Get-Content -Raw -LiteralPath (Join-Path $vm "$name.vbox"))).VirtualBox.Machine.uuid.Trim('{}')
    if(!$id){ throw 'Missing VM ID' }
    $raw=Join-Path $vm 'boot.raw'
    $vdi=Join-Path $vm 'boot.vdi'
    [IO.File]::Copy($image,$raw,$false)
    if((Get-FileHash $raw).Hash -ne $hash){throw 'Image changed while copying'}
    $file=[IO.File]::OpenWrite($raw)
    try { if(($VirtualSSD -and $file.Length -ne ($SsdMiB * 1MB)) -or (!$VirtualSSD -and $file.Length -gt 16MB)){throw 'Unexpected image size'}; if (!$Uefi) {$file.SetLength(16MB)} } finally {$file.Dispose()}
    Invoke-AetherVBox convertfromraw $raw $vdi --format VDI
    Invoke-AetherVBox modifyvm $id --memory 4096 --cpus 1 --graphicscontroller vboxvga --vram 32 --nic1 none --mouse ps2 --keyboard ps2 --boot1 disk --boot2 none --boot3 none --boot4 none --ioapic on --uart1 0x3f8 4 --uartmode1 disconnected --clipboard-mode disabled --drag-and-drop disabled --audio-enabled off --audio-in off --audio-out off --vrde off --recording off --clipboard-file-transfers disabled --rtc-use-utc off
    if ($Internet) {
        Invoke-AetherVBox modifyvm $id --rtc-use-utc on --nic1 nat --nic-type1 Am79C973 --mac-address1 525400123456
    }
    if ($Uefi) {
        Invoke-AetherVBox modifyvm $id --firmware efi64 --vram 4
        Invoke-AetherVBox setextradata $id VBoxInternal2/EfiGraphicsResolution 1280x720
    }
    if($VirtualSSD){
        Invoke-AetherVBox storagectl $id --name SATA --add sata --controller IntelAhci --portcount 1
        Invoke-AetherVBox storageattach $id --storagectl SATA --port 0 --device 0 --type hdd --medium $vdi --nonrotational on
    }else{
        Invoke-AetherVBox storagectl $id --name IDE --add ide --controller PIIX4
        Invoke-AetherVBox storageattach $id --storagectl IDE --port 0 --device 0 --type hdd --medium $vdi
    }
    if($Workspace){
        $seed=Join-Path $vm 'empty.raw'
        $volume=Join-Path $vm 'workspace.vdi'
        $stream=[IO.File]::Open($seed,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write)
        try {
            $stream.SetLength(1MB)
            $header=[Text.Encoding]::ASCII.GetBytes('AETHER-NOTES-V1')
            $stream.Write($header,0,$header.Length)
        } finally {$stream.Dispose()}
        Invoke-AetherVBox convertfromraw $seed $volume --format VDI
        Invoke-AetherVBox storageattach $id --storagectl IDE --port 0 --device 1 --type hdd --medium $volume
        Invoke-AetherVBox setextradata $id VBoxInternal/Devices/piix3ide/0/Config/PrimarySlave/SerialNumber AETHERNOTES01
    }
    Invoke-AetherVBox setextradata $id CustomVideoMode1 1280x720x32
    Set-Content -LiteralPath $marker -Value $id -Encoding ascii
}
$id=([guid](Get-Content -Raw -LiteralPath $marker).Trim()).ToString()
$info=Invoke-AetherVBox showvminfo $id --machinereadable
if ($info -notcontains 'memory=4096' -or $info -notcontains ('name="'+$name+'"') -or (!$Internet -and $info -match '^nic\d+="(?!none")') -or $info -notcontains 'clipboard="disabled"' -or $info -notcontains 'draganddrop="disabled"' -or $info -match '^SharedFolderName') {
    throw 'VM settings changed. Check the identity, network and sharing configuration.'
}
# Check host integration before every launch, including reused profiles.
$required = @('uartmode1="disconnected"','uart3="off"','uart4="off"','lpt1="off"','lpt2="off"',
    'vrde="off"','audio_in="off"','clipboard_file_transfers="off"','recording_enabled="off"','usb="off"')
if ($Uefi) { $required += 'firmware="EFI64"'; $required += 'vram=4' }
if (!$Reader) { $required += 'uart2="off"' }
if ($Internet) {
    $required += @('nic1="nat"','macaddress1="525400123456"','nictype1="Am79C973"','rtcuseutc="on"')
    $xml=Get-Content -Raw -LiteralPath (Join-Path $vm "$name.vbox")
    if ($xml -match 'trace="(true|1)"') {throw 'Unexpected network recording'}
    if ($info -match '^Forwarding') {throw 'No incoming NAT mappings allowed'}
} else { $required += 'nic1="none"' }
foreach ($adapter in 2..8) { $required += ('nic'+$adapter+'="none"') }
foreach ($setting in $required) {
    if ($info -cnotcontains $setting) { throw "Unexpected host integration. Required setting $setting" }
}
if ($info -notcontains 'VMState="poweroff"' -and $info -notcontains 'VMState="running"') {
    throw 'This launcher requires a cold boot. A saved session is preserved.'
}
$media=@($info | Where-Object {$_ -match '^"(IDE|SATA)-\d+-\d+"=' -and $_ -notmatch '="none"$'} | ForEach-Object {$_.Replace('\\','\')})
if (@($info | Where-Object {$_ -match '^storagecontrollername'}).Count -ne 1 -or
    $media.Count -ne (1+[int]$Workspace.IsPresent) -or
    $media -notcontains ('"'+$bus+'-0-0"="'+(Join-Path $vm 'boot.vdi')+'"') -or
    ($Workspace -and $media -notcontains ('"IDE-0-1"="'+(Join-Path $vm 'workspace.vdi')+'"'))) {
    throw 'Unexpected virtual disk configuration.'
}
if ($Portable) {
    # Only unregister the fresh export. Keep the virtual disk and settings.
    Invoke-AetherVBox unregistervm $id
    $config=Join-Path $vm "$name.vbox"
    $text=Get-Content -Raw -LiteralPath $config
    if ($text -match '[A-Za-z]:\\|SharedFolder |stateFile=|trace="true"|hostMode="(RawFile|HostPipe)"' -or
        !$text.Contains('location="boot.vdi"')) {throw 'Unexpected export configuration'}
    $zip=Join-Path $folder 'Aether-Native-VM.zip'
    $licenses=New-Item -ItemType Directory -Path "$folder\licenses"
    foreach($dep in 'ring-0.17.14','vp8-decoder-0.1.3'){
        $source=Get-Item "$root\.tools\cargo\registry\src\*\$dep"
        if(!$source){throw "Missing license source $dep"}
        foreach($file in (Get-ChildItem $source.FullName -File -Recurse -Include 'LICENSE*','NOTICE*')){
            $path=Join-Path "$licenses\$dep" $file.FullName.Substring($source.FullName.Length+1)
            New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
            Copy-Item -LiteralPath $file.FullName -Destination $path
        }
    }
    Copy-Item "$root/vendor/mquickjs/LICENSE" "$licenses/LICENSE-mquickjs"
    Copy-Item "$root/.tools/zig/ziglang/lib/libc/musl/COPYRIGHT" "$licenses/LICENSE-musl"
    Copy-Item "$root\crates\desktop\assets\*OFL.txt" $licenses.FullName
    Compress-Archive -LiteralPath @($config,$vdi,$licenses.FullName,(Join-Path $root 'docs\START-HERE.txt')) -DestinationPath $zip
    Write-Output $zip
    return
}
Write-Output "$name ($id)"
if ($Reader -and !$PrepareOnly) {throw "Use Run-VirtualBox-Reader.cmd for this profile."}
if (!$PrepareOnly -and $info -contains 'VMState="poweroff"') { Invoke-AetherVBox startvm $id --type gui }
