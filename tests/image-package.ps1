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
    $stage=Join-Path $root ('target/stage-'+[guid]::NewGuid())
    [void][IO.Directory]::CreateDirectory($stage)
    $current=Join-Path $stage 'current.pkg'
    function Assert-StageDenied([byte[]]$Candidate,[uint64]$Floor) {
        $before=if([IO.File]::Exists($current)){(Get-FileHash $current).Hash}
        try { $null=Update-AetherStagedPackage $stage $Candidate $Floor $trust }
        catch {
            $after=if([IO.File]::Exists($current)){(Get-FileHash $current).Hash}
            if ($before -ne $after) {throw 'Rejected update changed state'}
            return
        }
        throw 'Unexpected staging success'
    }
    try {
        Assert-StageDenied $p 8
        $initial=New-AetherImagePackage $sample 8 $issuer
        [IO.File]::WriteAllBytes($current,$initial)
        Assert-StageDenied $p 9
        Assert-StageDenied (New-AetherImagePackage $sample 10 $other) 8
        $held=[IO.File]::Open((Join-Path $stage 'stage.lock'),'OpenOrCreate','ReadWrite','None')
        try { Assert-StageDenied $p 8 } finally { $held.Dispose() }
        if ((Update-AetherStagedPackage $stage $p 8 $trust) -ne 9) {throw 'Staging failed'}
        Assert-StageDenied $p 8
        Assert-StageDenied $initial 8
        if ((Read-AetherImagePackage ([IO.File]::ReadAllBytes($current)) 8 $trust).Generation -ne 9) {throw 'Bad staged version'}
        [IO.File]::WriteAllBytes($current,$changed)
        Assert-StageDenied (New-AetherImagePackage $sample 10 $issuer) 8
        'PASS offline staged replacement, missing and corrupted state, lock, minimum and replay'
    } finally {
        [IO.File]::Delete($current)
        [IO.File]::Delete((Join-Path $stage 'stage.lock'))
        [IO.Directory]::Delete($stage)
    }
    'PASS image round trip, old and repeated versions, wrong key, length and 136 mutation checks'
} finally {
    $issuer.Dispose()
    $other.Dispose()
    $trust.Dispose()
}
