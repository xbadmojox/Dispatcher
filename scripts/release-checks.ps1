function Assert-SignedFile([string]$Path, [string]$Version) {
    $metadata = (Get-Item -LiteralPath $Path).VersionInfo
    if ($metadata.ProductName -cne 'Dispatcher' -or $metadata.ProductVersion -cne $Version -or
        $metadata.OriginalFilename -cne (Split-Path $Path -Leaf)) {
        throw "Unexpected product, version or filename for $Path"
    }
    $signature = Get-AuthenticodeSignature -LiteralPath $Path
    if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode' -or
        !$signature.TimeStamperCertificate -or
        $signature.SignerCertificate.GetNameInfo('SimpleName',$false) -cne 'SignPath Foundation') {
        throw "Missing or unexpected release signature for $Path"
    }
}

function Assert-EmbeddedClient([string]$Installer, [string]$Client) {
    # include_bytes! embeds the signed executable and the dictionary without compression.
    $image = [Convert]::ToHexString([IO.File]::ReadAllBytes($Installer))
    foreach ($path in $Client,(Join-Path (Split-Path $PSScriptRoot) 'localization.json')) {
        $bytes = [IO.File]::ReadAllBytes($path)
        if (!$bytes.Length -or !$image.Contains([Convert]::ToHexString($bytes))) {
            throw "Unexpected embedded file in the installer: $path"
        }
    }
}
