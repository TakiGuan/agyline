$ErrorActionPreference = 'Stop'
$tempRoot = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [IO.Path]::GetTempPath() }
$fixture = Join-Path $tempRoot ("agyline-test-" + [guid]::NewGuid())
$originalProfile = $env:USERPROFILE
$originalInstallDir = $env:AGYLINE_INSTALL_DIR
$env:USERPROFILE = Join-Path $fixture 'test profile'
$env:AGYLINE_INSTALL_DIR = Join-Path $env:USERPROFILE '.antigravity'
[IO.Directory]::CreateDirectory($fixture) | Out-Null
try {
    $archive = 'agyline-vtest-x86_64-pc-windows-msvc.zip'
    $fixtureZip = Join-Path $fixture $archive
    Compress-Archive -Path target/release/agyline.exe -DestinationPath $fixtureZip
    $digest = (Get-FileHash $fixtureZip).Hash
    function Invoke-WebRequest($Uri, [switch]$UseBasicParsing, $OutFile) {
        if ($Uri -eq 'https://github.com/TakiGuan/agyline/releases/download/vtest/SHA256SUMS.txt') {
            return @{Content = "$digest  $archive"}
        }
        if ($Uri -ne "https://github.com/TakiGuan/agyline/releases/download/vtest/$archive") { throw "Unexpected URL $Uri" }
        Copy-Item -LiteralPath $fixtureZip -Destination $OutFile
    }
    $installer = [scriptblock]::Create((Get-Content scripts/install.ps1 -Raw).Replace('@RELEASE_TAG@', 'vtest'))
    & $installer
    $settings = Join-Path $env:USERPROFILE '.gemini/antigravity-cli/settings.json'
    $json = Get-Content -Raw -Encoding UTF8 -LiteralPath $settings | ConvertFrom-Json
    foreach ($command in @($json.title.command, $json.statusLine.command)) {
        $text = '{}' | cmd.exe /d /c $command
        if ($LASTEXITCODE -ne 0 -or !$text) { throw "Callback failed: $command" }
    }
    & $installer
    if (Get-ChildItem (Split-Path $settings) -Filter '*.bak') { throw 'Unexpected backup after reinstall' }
} finally {
    $env:USERPROFILE = $originalProfile
    $env:AGYLINE_INSTALL_DIR = $originalInstallDir
    Remove-Item -LiteralPath $fixture -Recurse -Force
}
