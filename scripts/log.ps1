function Test-AetherLog([string]$Text) {
    if ($Text -match 'AETHER_FAIL|panic') {return $false}
    return $Text -match '(?ms)^BOOT_ENTRY\r?\nSERIAL_OK\r?\nFRAMEBUFFER_OK [1-9]\d*x[1-9]\d*\r?\nAETHER_READY\r?\n'
}
