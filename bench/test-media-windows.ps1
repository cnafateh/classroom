# Requires PowerShell 7.4+, Rust, SQLite on Windows, and npm ci.
param(
    [Parameter(Mandatory)]
    [string]$LiveKitServer,
    [string]$BrowserExecutable,
    [switch]$Headless,
    [switch]$DebugBuild,
    [ValidateRange(1024,65533)]
    [int]$ClassroomPort = 3120,
    [ValidateRange(1024,65533)]
    [int]$MediaPort = 17880
)

$ErrorActionPreference = 'Stop'
$kit = (Resolve-Path -LiteralPath $LiveKitServer).Path
if ($BrowserExecutable) { $BrowserExecutable = (Resolve-Path -LiteralPath $BrowserExecutable).Path }
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$portList = @($ClassroomPort, $MediaPort, ($MediaPort + 1))
if (Get-NetTCPConnection -State Listen -LocalPort $portList -ErrorAction SilentlyContinue) {
    throw 'A requested test TCP port is already in use.'
}
if (Get-NetUDPEndpoint -LocalPort ($MediaPort + 2) -ErrorAction SilentlyContinue) {
    throw 'The requested test UDP port is already in use.'
}
if (!(Test-Path -LiteralPath (Join-Path $root 'node_modules/@playwright/test/cli.js'))) {
    throw 'Install the locked Playwright dependencies with npm ci.'
}
$runDir = Join-Path ([IO.Path]::GetTempPath()) ('classroom-media-' + [Guid]::NewGuid())
New-Item -ItemType Directory -Path $runDir | Out-Null
$keyPath = Join-Path $runDir 'keys.json'
$kitConfig = Join-Path $runDir 'livekit.yaml'
$secret = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))
$password = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(24))
@{'classroom-test' = $secret} | ConvertTo-Json -Compress |
    Set-Content -LiteralPath $keyPath -Encoding utf8NoBOM
@"
port: $MediaPort
bind_addresses: ["127.0.0.1"]
rtc:
  node_ip: 127.0.0.1
  enable_loopback_candidate: true
  tcp_port: $($MediaPort + 1)
  udp_port: $($MediaPort + 2)
  use_external_ip: false
room:
  auto_create: false
  max_participants: 20
token_revocation:
  enabled: true
keys:
  classroom-test: $secret
logging:
  level: warn
"@ | Set-Content -LiteralPath $kitConfig -Encoding utf8NoBOM

function Wait-Http([string]$Address, [int]$ExpectedStatus, [System.Diagnostics.Process]$Process) {
    $until = [DateTime]::UtcNow.AddSeconds(12)
    do {
        if ($Process.HasExited) { throw "Test process $($Process.Id) exited. Logs are in $runDir." }
        try {
            $result = Invoke-WebRequest -Uri $Address -TimeoutSec 2 -SkipHttpErrorCheck
            if ([int]$result.StatusCode -eq $ExpectedStatus) { return }
        } catch {
            Start-Sleep -Milliseconds 250
        }
    } while ([DateTime]::UtcNow -lt $until)
    throw "Service did not become ready at $Address. Logs are in $runDir."
}

$settings = @{
    CLASSROOM_BIND = "127.0.0.1:$ClassroomPort"
    CLASSROOM_ORIGIN = "http://127.0.0.1:$ClassroomPort"
    CLASSROOM_DB = (Join-Path $runDir 'classroom.db')
    CLASSROOM_MEDIA_API_URL = "http://127.0.0.1:$MediaPort"
    CLASSROOM_MEDIA_WS_URL = "ws://127.0.0.1:$MediaPort"
    CLASSROOM_MEDIA_KEY = 'classroom-test'
    CLASSROOM_MEDIA_KEY_FILE = $keyPath
    CLASSROOM_TEST_URL = "http://127.0.0.1:$ClassroomPort"
    CLASSROOM_TEST_TEACHER = 'teacher-ci'
    CLASSROOM_TEST_PASSWORD = $password
    CLASSROOM_TEST_BROWSER = $BrowserExecutable
    CLASSROOM_TEST_HEADLESS = $Headless.ToString().ToLowerInvariant()
}
$before = @{}
foreach ($name in $settings.Keys) {
    $before[$name] = [Environment]::GetEnvironmentVariable($name)
    [Environment]::SetEnvironmentVariable($name, $settings[$name])
}

$appProcess = $null
$kitProcess = $null
$runner = $null
Push-Location -LiteralPath $root
try {
    $profile = 'release'
    if ($DebugBuild) {
        $profile = 'debug'
        cargo build --locked --bin classroom-core
    } else {
        cargo build --locked --release --bin classroom-core
    }
    if ($LASTEXITCODE -ne 0) { throw 'Classroom build failed.' }
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
    $app = Join-Path $target "$profile/classroom-core.exe"
    $password | & $app add-teacher teacher-ci --password-stdin
    if ($LASTEXITCODE -ne 0) { throw 'Could not provision the disposable teacher.' }

    $kitProcess = Start-Process -FilePath $kit -ArgumentList @('--config', ('"{0}"' -f $kitConfig)) -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $runDir 'sfu.out') -RedirectStandardError (Join-Path $runDir 'sfu.err')
    Wait-Http "http://127.0.0.1:$MediaPort/" 200 $kitProcess
    $appProcess = Start-Process -FilePath $app -ArgumentList 'serve' -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $runDir 'app.out') -RedirectStandardError (Join-Path $runDir 'app.err')
    Wait-Http "$($settings.CLASSROOM_ORIGIN)/healthz" 204 $appProcess
    $appProcess.Refresh()
    $kitProcess.Refresh()
    $appIdle = $appProcess.WorkingSet64
    $kitIdle = $kitProcess.WorkingSet64
    $appPeak = $appIdle
    $kitPeak = $kitIdle
    $samples = 0

    $runner = Start-Process -FilePath (Get-Command node).Source -ArgumentList @(
        'node_modules/@playwright/test/cli.js', 'test', '--config', 'playwright.media.config.mjs', '--reporter', 'line'
    ) -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $runDir 'test.out') -RedirectStandardError (Join-Path $runDir 'test.err')

    while (!$runner.WaitForExit(500)) {
        $appProcess.Refresh()
        $kitProcess.Refresh()
        $appPeak = [Math]::Max($appPeak, $appProcess.WorkingSet64)
        $kitPeak = [Math]::Max($kitPeak, $kitProcess.WorkingSet64)
        $samples++
    }
    Get-Content -LiteralPath (Join-Path $runDir 'test.out'),(Join-Path $runDir 'test.err')
    [pscustomobject]@{
        AppProfile = $profile
        Samples = $samples
        AppIdleMiB = [Math]::Round($appIdle / 1MB, 2)
        AppPeakMiB = [Math]::Round($appPeak / 1MB, 2)
        SfuIdleMiB = [Math]::Round($kitIdle / 1MB, 2)
        SfuPeakMiB = [Math]::Round($kitPeak / 1MB, 2)
        LogDirectory = $runDir
    } | Format-List
    if ($runner.ExitCode -ne 0) { throw 'The local WebRTC browser test failed.' }
} finally {
    Pop-Location
    foreach ($process in @($runner, $appProcess, $kitProcess)) {
        if ($process -and !$process.HasExited) { Stop-Process -InputObject $process -ErrorAction SilentlyContinue }
    }
    foreach ($name in $before.Keys) { [Environment]::SetEnvironmentVariable($name, $before[$name]) }
    Remove-Item -LiteralPath $keyPath,$kitConfig -ErrorAction SilentlyContinue
}
