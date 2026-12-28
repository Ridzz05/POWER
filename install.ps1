# Install or update Power on Windows:
#   irm https://raw.githubusercontent.com/Ridzz05/POWER/main/install.ps1 | iex
# Running it again updates the program and keeps .env, memory and settings.

# In its own scope, and `throw` rather than `exit`: under `iex`, `exit` would close the window.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # Windows PowerShell downloads crawl with the bar shown

    $name = 'power-windows-x64.zip'
    $folder = Join-Path $env:LOCALAPPDATA 'power'
    $exe = Join-Path $folder 'power.exe'
    $settings = Join-Path $folder '.env'

    if (-not (Get-CimInstance Win32_VideoController | Where-Object Name -match 'NVIDIA')) {
        if ((Read-Host 'No NVIDIA GPU found, and speech recognition needs one. Install anyway? (yes/no)') -ne 'yes') {
            throw 'Nothing was installed.'
        }
    }
    $runtime = "$env:SystemRoot\System32\vcruntime140.dll"
    if (-not (Test-Path $runtime)) {
        Write-Host 'Installing the Microsoft Visual C++ runtime...'
        winget install -e --id Microsoft.VCRedist.2015+.x64
        if (-not (Test-Path $runtime)) {
            throw 'Install https://aka.ms/vs/17/release/vc_redist.x64.exe and run this again.'
        }
    }

    # The newest release that has the PC program; the newest of all may be the phone app's.
    $asset = (Invoke-RestMethod 'https://api.github.com/repos/Ridzz05/POWER/releases?per_page=100') |
        Where-Object { -not $_.draft -and -not $_.prerelease } |
        ForEach-Object { $_.assets } |
        Where-Object name -eq $name |
        Select-Object -First 1
    if (-not $asset) { throw "No release has $name yet." }

    Write-Host 'Downloading Power...'
    $zip = Join-Path $env:TEMP "power-$PID.zip"
    try {
        Invoke-WebRequest $asset.browser_download_url -OutFile $zip -UseBasicParsing
        # GitHub tells what it was given; this catches a broken or swapped download.
        if ("sha256:$((Get-FileHash $zip -Algorithm SHA256).Hash)" -ne $asset.digest) {
            throw "$name is not the file that was published; nothing was installed."
        }
        if ((Test-Path $exe) -and (Get-Process power -ErrorAction SilentlyContinue)) {
            & $exe stop
            Start-Sleep 3
        }
        Expand-Archive $zip $folder -Force
    } finally {
        Remove-Item $zip -ErrorAction SilentlyContinue
    }

    if (-not (Test-Path $settings)) {
        $base = Read-Host 'Address of your language model API [https://api.zrouter.dev/v1]'
        if (-not $base) { $base = 'https://api.zrouter.dev/v1' }
        $secure = Read-Host 'Your API key for it (not shown)' -AsSecureString
        $key = [Net.NetworkCredential]::new('', $secure).Password.Trim()
        if (-not $key) { throw 'Power needs an API key. Run this again when you have one.' }
        $model = Read-Host 'Model name [deepseek-v4.1-flash-1214-ultrafast]'
        if (-not $model) { $model = 'deepseek-v4.1-flash-1214-ultrafast' }
        $lines = "POWER_API_BASE='$base'", "POWER_API_KEY='$key'", "POWER_MODEL='$model'"
        if ((Read-Host 'Speak Indonesian as well as English? (yes/no)') -eq 'yes') { $lines += 'POWER_LANGUAGE=id' }
        [IO.File]::WriteAllLines($settings, [string[]]$lines) # UTF-8 without a BOM
    }

    # Power reads .env from the folder it is started in.
    Push-Location $folder
    try {
        & $exe setup # says what speech needs, how big it is, and asks
        if ($LASTEXITCODE) { throw 'Speech was not downloaded. Run this again to continue.' }
        & $exe autostart on
        if ($LASTEXITCODE) { throw 'Power could not be set to start at logon.' }
    } finally {
        Pop-Location
    }
    Start-Process conhost.exe -ArgumentList '--headless', "`"$exe`"", 'run', '--asleep' -WorkingDirectory $folder -WindowStyle Hidden

    Write-Host "Power is running and starts at every logon. Say 'hey Power'."
    Write-Host "Settings: & '$exe' settings    Stop: & '$exe' stop    Keys and options: $settings"
}
