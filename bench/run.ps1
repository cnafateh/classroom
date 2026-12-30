#requires -Version 7.4
# Standalone reference test. All server endpoints are loopback-only.
[CmdletBinding()]
param(
    [ValidateRange(15, 7200)]
    [int]$Seconds = 40,
    [ValidateSet('lecture', 'interactive')]
    [string]$Scenario = 'lecture',
    [string]$ToolsDirectory = (Join-Path $PSScriptRoot 'local')
)

$ErrorActionPreference = 'Stop'
$serverExe = (Resolve-Path (Join-Path $ToolsDirectory 'livekit/livekit-server.exe')).Path
$clientExe = (Resolve-Path (Join-Path $ToolsDirectory 'livekit-cli/lk.exe')).Path
$run = [IO.Directory]::CreateTempSubdirectory('classroom-')
$server = $null
$client = $null
$secret = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))
$env:LIVEKIT_URL = 'http://127.0.0.1:17880'
$env:LIVEKIT_API_KEY = 'local-bench'
$env:LIVEKIT_API_SECRET = $secret
$env:LK_NO_SKILLS_PROMPT = '1'
$env:LIVEKIT_CONFIG = @"
port: 17880
bind_addresses: ["127.0.0.1"]
rtc:
  udp_port: 17882
  tcp_port: 0
  use_external_ip: false
  enable_loopback_candidate: true
  ips:
    includes: ["127.0.0.1/32"]
logging:
  level: warn
keys:
  local-bench: $secret
"@

try {
    $server = Start-Process $serverExe -ArgumentList @('--node-ip', '127.0.0.1') -WorkingDirectory $run.FullName -WindowStyle Hidden -PassThru -RedirectStandardError "$run/server.err" -RedirectStandardOutput "$run/server.log"
    Start-Sleep -Seconds 1
    if ($server.HasExited) { throw 'Server failed to start. Check ports 17880 and 17882.' }
    $tcp = @(Get-NetTCPConnection -OwningProcess $server.Id -State Listen)
    $udp = @(Get-NetUDPEndpoint -OwningProcess $server.Id)
    if ($tcp.Count -ne 1 -or $tcp[0].LocalAddress -ne '127.0.0.1' -or $tcp[0].LocalPort -ne 17880 -or
        $udp.Count -ne 1 -or $udp[0].LocalAddress -ne '127.0.0.1' -or $udp[0].LocalPort -ne 17882) {
        throw 'Expected only local listeners.'
    }
    $server.Refresh()
    $idle = $server.WorkingSet64
    $publishers = if ($Scenario -eq 'lecture') { 1 } else { 4 }
    $layout = if ($Scenario -eq 'lecture') { 'speaker' } else { '3x3' }
    $arguments = @(
        '--legacy-auth', 'perf', 'load-test', '--room', $Scenario,
        '--video-publishers', $publishers, '--audio-publishers', $publishers,
        '--subscribers', (20 - $publishers), '--video-codec', 'vp8',
        '--video-resolution', 'high', '--duration', "${Seconds}s",
        '--layout', $layout, '--num-per-second', 5
    )
    $client = Start-Process $clientExe -ArgumentList $arguments -WorkingDirectory $run.FullName -WindowStyle Hidden -PassThru -RedirectStandardOutput "$run/client.log" -RedirectStandardError "$run/client.err"
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $samples = [Collections.Generic.List[object]]::new()
    while (!$client.HasExited) {
        if ($server.HasExited -or $timer.Elapsed.TotalSeconds -gt ($Seconds + 75)) {
            throw 'The reference test did not finish within its time budget.'
        }
        $server.Refresh()
        $samples.Add([pscustomobject]@{
            seconds = [Math]::Round($timer.Elapsed.TotalSeconds, 2)
            rssBytes = $server.WorkingSet64
            privateBytes = $server.PrivateMemorySize64
            cpuSec = $server.CPU
        })
        Start-Sleep -Milliseconds 1000
    }
    if ($client.ExitCode -ne 0) { throw "Client exited with $($client.ExitCode)" }
    $samples | Export-Csv "$run/samples.csv"
    $peak = ($samples | Measure-Object rssBytes -Maximum).Maximum
    Write-Output "Idle MiB $([math]::Round($idle / 1MB, 1))"
    Write-Output "Peak sampled MiB $([math]::Round($peak / 1MB, 1))"
    Get-Content "$run/client.log" | Select-String 'Total\s+│'
    Write-Output "Local output $run"
} finally {
    foreach ($process in @($client, $server)) {
        if ($null -ne $process -and !$process.HasExited) {
            $process.Kill()
            $process.WaitForExit()
        }
    }
    $env:LIVEKIT_CONFIG = $null
    $env:LIVEKIT_API_SECRET = $null
}
