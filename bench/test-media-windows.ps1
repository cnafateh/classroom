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
    [int]$MediaPort = 17880,
    [ValidateRange(0,900)]
    [int]$LoadSeconds = 0,
    [ValidateRange(1,19)]
    [int]$LoadGuests = 19,
    [ValidateRange(1,19)]
    [int]$LoadJoinBatch = 5,
    [IPAddress]$MediaNodeIp = [IPAddress]::Loopback
)

$ErrorActionPreference = 'Stop'
$kit = (Resolve-Path -LiteralPath $LiveKitServer).Path
if ($BrowserExecutable) { $BrowserExecutable = (Resolve-Path -LiteralPath $BrowserExecutable).Path }
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$portList = @($ClassroomPort, $MediaPort, ($MediaPort + 1))
$loopbackIce = [IPAddress]::IsLoopback($MediaNodeIp)
if (!$loopbackIce -and !(Get-NetIPAddress -IPAddress $MediaNodeIp.ToString() -ErrorAction SilentlyContinue)) {
    throw 'The ICE address must belong to this test host.'
}
if ($LoadSeconds) {
    if ($LoadSeconds -lt 20 -or $MediaPort -gt 65532) {
        throw 'Load tests require at least 20 seconds and one port after the media UDP port.'
    }
    $metricsPort = $MediaPort + 3
    $portList += $metricsPort
    $metricsConfig = "prometheus:`n  port: $metricsPort"
}
if (($portList | Select-Object -Unique).Count -ne $portList.Count) { throw 'The test TCP ports must be distinct.' }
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
  node_ip: "$MediaNodeIp"
  enable_loopback_candidate: $($loopbackIce.ToString().ToLowerInvariant())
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
$metricsConfig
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

function Read-MediaCounters([Net.Http.HttpClient]$Client, [int]$Port) {
    $text = $Client.GetStringAsync("http://127.0.0.1:$Port/metrics").GetAwaiter().GetResult()
    $totals = @{ incoming = 0L; outgoing = 0L; retransmitted = 0L }
    foreach ($metric in [regex]::Matches($text, '(?m)^livekit_packet_bytes(?:_total)?\{([^}]+)\}\s+(\S+)')) {
        $labels = $metric.Groups[1].Value
        $bytes = [long][double]::Parse($metric.Groups[2].Value, [Globalization.CultureInfo]::InvariantCulture)
        if ($labels -match 'direction="(incoming|outgoing)"') {
            $direction = $Matches[1]
            $totals[$direction] += $bytes
            if ($direction -eq 'outgoing' -and $labels -match 'transmission="retransmit"') {
                $totals.retransmitted += $bytes
            }
        }
    }
    $totals
}

function Get-LoadSample([System.Diagnostics.Process]$App, [System.Diagnostics.Process]$Sfu, [Net.Http.HttpClient]$Metrics, [int]$Port) {
    $counters = Read-MediaCounters $Metrics $Port
    $idle = $kernel = $user = 0L
    if (![ClassroomBenchmark.WindowsCpu]::GetSystemTimes([ref]$idle, [ref]$kernel, [ref]$user)) {
        throw 'Could not sample host CPU counters.'
    }
    [pscustomobject]@{
        time = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        appWorkingSet = $App.WorkingSet64
        sfuWorkingSet = $Sfu.WorkingSet64
        appCpuMs = [long]$App.TotalProcessorTime.TotalMilliseconds
        sfuCpuMs = [long]$Sfu.TotalProcessorTime.TotalMilliseconds
        hostBusyMs = [long](($kernel + $user - $idle) / 10000)
        hostTotalMs = [long](($kernel + $user) / 10000)
        sfuIngress = $counters.incoming
        sfuEgress = $counters.outgoing
        sfuResent = $counters.retransmitted
    }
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
    CLASSROOM_LOAD_DIR = $runDir
    CLASSROOM_LOAD_SECONDS = "$LoadSeconds"
    CLASSROOM_LOAD_GUESTS = "$LoadGuests"
    CLASSROOM_LOAD_JOIN_BATCH = "$LoadJoinBatch"
    CLASSROOM_LOAD_PROCESSORS = [string][Environment]::ProcessorCount
}
$before = @{}
foreach ($name in $settings.Keys) {
    $before[$name] = [Environment]::GetEnvironmentVariable($name)
    [Environment]::SetEnvironmentVariable($name, $settings[$name])
}

$appProcess = $null
$kitProcess = $null
$runner = $null
$metricsClient = $null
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

    $arguments = @('node_modules/@playwright/test/cli.js', 'test', '--config', 'playwright.media.config.mjs', '--reporter', 'line')
    if ($LoadSeconds) {
        $arguments = @('bench/load-media.mjs')
        if (!('ClassroomBenchmark.WindowsCpu' -as [type])) {
            Add-Type -Name WindowsCpu -Namespace ClassroomBenchmark -MemberDefinition @'
                [System.Runtime.InteropServices.DllImport("kernel32.dll", SetLastError = true)]
                public static extern bool GetSystemTimes(out long idle, out long kernel, out long user);
'@
        }
        $metricsClient = [Net.Http.HttpClient]::new()
        $metricsClient.Timeout = [TimeSpan]::FromSeconds(3)
        $timeline = [Collections.Generic.List[object]]::new()
        $timeline.Add((Get-LoadSample $appProcess $kitProcess $metricsClient $metricsPort))
    }
    $runner = Start-Process -FilePath (Get-Command node).Source -ArgumentList $arguments -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $runDir 'test.out') -RedirectStandardError (Join-Path $runDir 'test.err')

    $sampleInterval = if ($LoadSeconds) { 1000 } else { 500 }
    while (!$runner.WaitForExit($sampleInterval)) {
        $appProcess.Refresh()
        $kitProcess.Refresh()
        $appPeak = [Math]::Max($appPeak, $appProcess.WorkingSet64)
        $kitPeak = [Math]::Max($kitPeak, $kitProcess.WorkingSet64)
        $samples++
        if ($LoadSeconds) {
            $timeline.Add((Get-LoadSample $appProcess $kitProcess $metricsClient $metricsPort))
        }
    }
    if ($LoadSeconds) {
        $timeline | Export-Csv -LiteralPath (Join-Path $runDir 'process.csv') -UseQuotes Never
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
    if ($LoadSeconds) {
        node bench/summarize-media-load.mjs $runDir
        if ($LASTEXITCODE -ne 0) { throw 'Could not summarize the load test.' }
    }
} finally {
    Pop-Location
    foreach ($process in @($runner, $appProcess, $kitProcess)) {
        if ($process -and !$process.HasExited) { Stop-Process -InputObject $process -ErrorAction SilentlyContinue }
    }
    foreach ($name in $before.Keys) { [Environment]::SetEnvironmentVariable($name, $before[$name]) }
    if ($metricsClient) { $metricsClient.Dispose() }
    Remove-Item -LiteralPath $keyPath,$kitConfig -ErrorAction SilentlyContinue
}
