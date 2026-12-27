#requires -Version 7.2
# M9 host laboratory. No installer or network. Supply the trust key and
# last accepted generation from outside the untrusted package.
function New-AetherImagePackage {
    param(
        [Parameter(Mandatory)][byte[]] $Image,
        [Parameter(Mandatory)][uint64] $Generation,
        [Parameter(Mandatory)][System.Security.Cryptography.RSA] $SigningKey
    )
    if (!$Generation -or $SigningKey.KeySize -ne 3072 -or $Image.Length -lt 512 -or
        $Image.Length -gt 16MB -or $Image.Length % 512 -or ![BitConverter]::IsLittleEndian) {
        throw 'Invalid image, key, generation or platform'
    }
    [byte[]] $packet = [byte[]]::new(16 + $Image.Length + 384)
    [Text.Encoding]::ASCII.GetBytes('AETHBI01').CopyTo($packet, 0)
    [BitConverter]::GetBytes($Generation).CopyTo($packet, 8)
    $Image.CopyTo($packet, 16)
    $signature = $SigningKey.SignData($packet, 0, $packet.Length - 384,
        [Security.Cryptography.HashAlgorithmName]::SHA256,
        [Security.Cryptography.RSASignaturePadding]::Pss)
    $signature.CopyTo($packet, $packet.Length - 384)
    return ,$packet
}

function Read-AetherImagePackage {
    param(
        [Parameter(Mandatory)][byte[]] $Package,
        [Parameter(Mandatory)][uint64] $InstalledGeneration,
        [Parameter(Mandatory)][System.Security.Cryptography.RSA] $TrustedKey
    )
    $size = $Package.Length - 400
    if ($size -lt 512 -or $size -gt 16MB -or $size % 512 -or
        $TrustedKey.KeySize -ne 3072 -or ![BitConverter]::IsLittleEndian) {
        throw 'Unsupported package size, key or platform'
    }
    # Snapshot the bounded input. Only return bytes from this verified copy.
    [byte[]] $packet = $Package.Clone()
    [byte[]] $signature = [byte[]]::new(384)
    [Array]::Copy($packet, $size + 16, $signature, 0, 384)
    if ([Text.Encoding]::ASCII.GetString($packet, 0, 8) -cne 'AETHBI01') {
        throw 'Unsupported image format'
    }
    if (!$TrustedKey.VerifyData($packet, 0, $size + 16, $signature,
        [Security.Cryptography.HashAlgorithmName]::SHA256,
        [Security.Cryptography.RSASignaturePadding]::Pss)) {
        throw 'Invalid signature'
    }
    $generation = [BitConverter]::ToUInt64($packet, 8)
    if ($generation -le $InstalledGeneration) { throw 'Update must be newer' }
    [byte[]] $verified = [byte[]]::new($size)
    [Array]::Copy($packet, 16, $verified, 0, $size)
    return [pscustomobject]@{Generation=$generation; Image=$verified}
}

# Offline staging lab. The directory and external minimum must be trusted.
# An explicit provisioned file is required. Never reset missing state to zero.
function Update-AetherStagedPackage {
    param(
        [Parameter(Mandatory)][string] $Directory,
        [Parameter(Mandatory)][byte[]] $Candidate,
        [Parameter(Mandatory)][uint64] $MinimumGeneration,
        [Parameter(Mandatory)][Security.Cryptography.RSA] $TrustedKey
    )
    $ErrorActionPreference='Stop'
    if (!$MinimumGeneration -or $Candidate.Length -gt (16MB+400)) {throw 'Invalid staging parameters'}
    $dir=[IO.Path]::GetFullPath($Directory)
    $active=[IO.Path]::Combine($dir,'current.pkg')
    $pending=[IO.Path]::Combine($dir,[IO.Path]::GetRandomFileName())
    $lock=[IO.File]::Open([IO.Path]::Combine($dir,'stage.lock'),'OpenOrCreate','ReadWrite','None')
    $created=$false
    try {
        $inputFile=[IO.File]::Open($active,'Open','Read','Read')
        try {
            if ($inputFile.Length -gt (16MB+400)) {throw 'Invalid current package'}
            $reader=[IO.BinaryReader]::new($inputFile)
            try {
                $old=Read-AetherImagePackage ($reader.ReadBytes([int]$inputFile.Length)) 0 $TrustedKey
            } finally { $reader.Dispose() }
        } finally { $inputFile.Dispose() }
        if ($old.Generation -lt $MinimumGeneration) { throw 'Current package below trusted minimum' }
        [byte[]]$snapshot=$Candidate.Clone()
        $next=Read-AetherImagePackage $snapshot $old.Generation $TrustedKey
        $outputFile=[IO.File]::Open($pending,'CreateNew','Write','None')
        $created=$true
        try {
            $outputFile.Write($snapshot,0,$snapshot.Length)
            $outputFile.Flush($true)
        } finally { $outputFile.Dispose() }
        [IO.File]::Replace($pending,$active,[NullString]::Value)
        $created=$false
        return $next.Generation
    } finally {
        try { if ($created) { [IO.File]::Delete($pending) } }
        finally { $lock.Dispose() }
    }
}
