#requires -Version 7.2
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
. "$root/scripts/image-package.ps1"
function Assert-AetherRejected([byte[]]$Bytes,[string]$Reason) {
    try { $null=Read-AetherImagePackage $Bytes 8 $trust }
    catch {
        if ($_.Exception.Message -ne $Reason) {throw}
        return
    }
    throw "Unexpected acceptance ($Reason)"
}
$issuer=[Security.Cryptography.RSA]::Create(3072)
$other=[Security.Cryptography.RSA]::Create(3072)
$trust=[Security.Cryptography.RSA]::Create()
try {
    $trust.ImportParameters($issuer.ExportParameters($false))
    $image=[IO.File]::ReadAllBytes("$root/target/aether/aether.img")
    $packet=New-AetherImagePackage $image 9 $issuer
    $decoded=Read-AetherImagePackage $packet 8 $trust
    if ($decoded.Generation -ne 9 -or
        [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($image)) -cne
        [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($decoded.Image))) {
        throw 'Round trip mismatch'
    }
    $sample=[byte[]]::new(512)
    foreach ($generation in 7,8) {
        Assert-AetherRejected (New-AetherImagePackage $sample $generation $issuer) 'Update must be newer'
    }
    Assert-AetherRejected (New-AetherImagePackage $sample 9 $other) 'Invalid signature'
    $p=New-AetherImagePackage $sample 9 $issuer
    Assert-AetherRejected ($p + [byte[]]::new(512)) 'Invalid signature'
    Assert-AetherRejected ($p[0..($p.Length-2)]) 'Unsupported package size, key or platform'
    $rng=[Random]::new(117)
    foreach ($index in @(0,7,8,15,16,527,528,911) + @(1..128 | ForEach-Object {$rng.Next($p.Length)})) {
        $changed=$p.Clone()
        $changed[$index]=$changed[$index] -bxor 1
        $reason=if($index -lt 8){'Unsupported image format'}else{'Invalid signature'}
        Assert-AetherRejected $changed $reason
    }
    'PASS image round trip, old and repeated versions, wrong key, length and 136 mutation checks'
} finally {
    $issuer.Dispose()
    $other.Dispose()
    $trust.Dispose()
}
