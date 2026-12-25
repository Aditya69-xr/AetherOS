. "$PSScriptRoot/../scripts/log.ps1"
$good="BOOT_ENTRY`nSERIAL_OK`nFRAMEBUFFER_OK 1024x768`nAETHER_READY`n"
if (!(Test-AetherLog $good)) {throw 'valid log rejected'}
foreach($bad in @('','AETHER_READY',($good+'AETHER_FAIL panic'),$good.Replace('1024x768','0x0'),$good.Replace('SERIAL_OK',''),$good.Replace('AETHER_READY',''))) {
  if(Test-AetherLog $bad){throw 'malformed log accepted'}
}
Write-Output 'Log parser passed 7 synthetic checks. These are not guest boots.'
