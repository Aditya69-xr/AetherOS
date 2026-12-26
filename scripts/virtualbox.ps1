param([switch]$PrepareOnly)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$exe=Join-Path $env:ProgramFiles 'Oracle\VirtualBox\VBoxManage.exe'
$image=Join-Path $root 'target\aether\aether.img'
if (!(Test-Path -LiteralPath $exe)) { throw 'Install Oracle VirtualBox 7 for Windows first.' }
if (!(Test-Path -LiteralPath $image)) { throw 'Build Aether before creating the VM.' }
function Invoke-AetherVBox {
    & $exe @args
    if ($LASTEXITCODE) { throw "VirtualBox command failed ($($args[0]))" }
}
$hash=(Get-FileHash -LiteralPath $image -Algorithm SHA256).Hash
$name='Aether OS - '+$hash.Substring(0,10)
$folder=Join-Path $root 'virtual-machines'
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
    try { if($file.Length -gt 16MB){throw 'Unexpected image size'}; $file.SetLength(16MB) } finally {$file.Dispose()}
    Invoke-AetherVBox convertfromraw $raw $vdi --format VDI
    Invoke-AetherVBox modifyvm $id --memory 1024 --cpus 1 --graphicscontroller vboxvga --vram 32 --nic1 none --mouse ps2 --keyboard ps2 --boot1 disk --boot2 none --boot3 none --boot4 none --ioapic on --uart1 0x3f8 4 --uartmode1 disconnected --clipboard-mode disabled --drag-and-drop disabled --audio-enabled off --rtc-use-utc off
    Invoke-AetherVBox storagectl $id --name IDE --add ide --controller PIIX4
    Invoke-AetherVBox storageattach $id --storagectl IDE --port 0 --device 0 --type hdd --medium $vdi
    Invoke-AetherVBox setextradata $id CustomVideoMode1 1280x720x32
    Set-Content -LiteralPath $marker -Value $id -Encoding ascii
}
$id=([guid](Get-Content -Raw -LiteralPath $marker).Trim()).ToString()
$info=Invoke-AetherVBox showvminfo $id --machinereadable
if ($info -notcontains ('name="'+$name+'"') -or $info -match '^nic\d+="(?!none")' -or $info -notcontains 'clipboard="disabled"' -or $info -notcontains 'draganddrop="disabled"' -or $info -match '^SharedFolderName') {
    throw 'VM settings changed. Check the identity, network and sharing configuration.'
}
Write-Output "$name ($id)"
if (!$PrepareOnly -and $info -contains 'VMState="poweroff"') { Invoke-AetherVBox startvm $id --type gui }
