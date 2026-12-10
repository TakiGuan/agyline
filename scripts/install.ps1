# Keep this script ASCII-only for PowerShell 5.1 WebClient.DownloadString compatibility.
& {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $ErrorActionPreference = 'Stop'
    $arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
    if ($arch -ne 'AMD64') { throw "Unsupported Windows architecture: $arch" }

    $tag = '@RELEASE_TAG@'
    if ($tag.StartsWith('@')) { throw 'Run the installer attached to a GitHub Release.' }
    $base = "https://github.com/TakiGuan/agyline/releases/download/$tag"
    $archive = "agyline-$tag-x86_64-pc-windows-msvc.zip"
    $dir = if ($env:AGYLINE_INSTALL_DIR) { $env:AGYLINE_INSTALL_DIR } else { Join-Path $env:USERPROFILE '.antigravity' }
    $dir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($dir)
    $tmp = Join-Path $dir ('.agyline-install-' + [guid]::NewGuid())
    [IO.Directory]::CreateDirectory($tmp) | Out-Null
    try {
        $zip = Join-Path $tmp $archive
        $manifest = (Invoke-WebRequest -UseBasicParsing "$base/SHA256SUMS.txt").Content
        if ($manifest -is [byte[]]) { $manifest = [Text.Encoding]::ASCII.GetString($manifest) }
        $pattern = '(?m)^([a-fA-F0-9]{64})  ' + [regex]::Escape($archive) + '\r?$'
        $rows = [regex]::Matches($manifest, $pattern)
        if ($rows.Count -ne 1) { throw "Missing or ambiguous checksum for $archive" }
        Invoke-WebRequest -UseBasicParsing "$base/$archive" -OutFile $zip
        if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $rows[0].Groups[1].Value) {
            throw "SHA256 mismatch: $archive"
        }
        Expand-Archive -LiteralPath $zip -DestinationPath $tmp
        $newExe = Join-Path $tmp 'agyline.exe'
        $exe = Join-Path $dir 'agyline.exe'
        & $newExe --version
        if ($LASTEXITCODE -ne 0) { throw 'Unable to run downloaded agyline.' }
        if ([IO.Directory]::Exists($exe)) { throw "Expected a file: $exe" }
        if ([IO.File]::Exists($exe)) {
            if ((Get-FileHash -LiteralPath $exe).Hash -ne (Get-FileHash -LiteralPath $newExe).Hash) {
                for ($attempt = 1; $attempt -le 3; $attempt++) {
                    try {
                        [IO.File]::Replace($newExe, $exe, (Join-Path $tmp 'previous.exe'))
                        break
                    } catch {
                        if ($attempt -eq 3) { throw "Update failed. Close all agy sessions and retry. $_" }
                        Start-Sleep -Milliseconds 500
                    }
                }
            }
        } else { [IO.File]::Move($newExe, $exe) }
        & $exe --configure
        if ($LASTEXITCODE -ne 0) { throw 'Configuration failed. See the agyline message above.' }
        Write-Output 'Installation complete. Reopen all agy sessions.'
    } finally {
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}
