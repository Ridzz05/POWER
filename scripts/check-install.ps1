# Checks install.ps1 without GitHub, in a temporary folder. `where.exe` stands in for power.exe: it fails at
# `setup`, so the script stops before the logon entry and the real install are touched.
$ErrorActionPreference = 'Stop'
$installer = Get-Content (Join-Path (Split-Path $PSScriptRoot) 'install.ps1') -Raw
$temp = Join-Path $env:TEMP "power-install-check-$PID"
New-Item -ItemType Directory "$temp\zip", "$temp\local", "$temp\temp" | Out-Null
Copy-Item "$env:SystemRoot\System32\where.exe" "$temp\zip\power.exe"
Compress-Archive "$temp\zip\*" "$temp\release.zip"
$asset = [pscustomobject]@{ name = 'power-windows-x64.zip'; browser_download_url = "$temp\release.zip"; digest = '' }

function Get-CimInstance { [pscustomobject]@{ Name = 'NVIDIA' } }
function Invoke-RestMethod { [pscustomobject]@{ draft = $false; prerelease = $false; assets = @($asset) } }
function Invoke-WebRequest($Uri, $OutFile) { Copy-Item $Uri $OutFile }
function Read-Host($Prompt, [switch]$AsSecureString) {
    if ($AsSecureString) { return ConvertTo-SecureString 'test-key' -AsPlainText -Force }
    if ($Prompt -like '*Indonesian*') { 'yes' }
}
function Install($expected) {
    try { Invoke-Expression $installer } catch {
        if ("$_" -notlike "*$expected*") { throw }
        return
    }
    throw "expected: $expected"
}

$old = $env:LOCALAPPDATA, $env:TEMP
try {
    $env:LOCALAPPDATA = "$temp\local"
    $env:TEMP = "$temp\temp"
    $settings = "$temp\local\power\.env"

    Install 'not the file that was published'
    if (Test-Path "$temp\local\power") { throw 'a wrong download was installed' }

    $asset.digest = 'sha256:' + (Get-FileHash "$temp\release.zip").Hash.ToLower()
    Install 'Speech was not downloaded'
    $want = "POWER_API_BASE='https://api.zrouter.dev/v1'", "POWER_API_KEY='test-key'",
        "POWER_MODEL='deepseek-v4.1-flash-1214-ultrafast'", 'POWER_LANGUAGE=id'
    if (Compare-Object (Get-Content $settings) $want) { throw '.env is not as answered' }

    Set-Content $settings 'mine'
    Install 'Speech was not downloaded'
    if ((Get-Content $settings) -ne 'mine') { throw 'an update overwrote .env' }
    Write-Host 'install.ps1: ok'
} finally {
    $env:LOCALAPPDATA, $env:TEMP = $old
    Remove-Item $temp -Recurse -Force
}
exit 0 # not the stand-in's exit code
