#requires -Version 7.4
[CmdletBinding()]
param([string]$Destination = (Join-Path $PSScriptRoot 'local/sqlite'))

$ErrorActionPreference = 'Stop'
$version = '3550000'
$checksum = '5f7a30b2c16df8173222e9f2d32713ee894c0b8bc71e378d5880043ed3820a14'
$temp = [IO.Directory]::CreateTempSubdirectory('classroom-sqlite-')
$zip = Join-Path $temp.FullName 'sqlite.zip'
$envTarget = 'x86_64-pc-windows-gnu'
$rustc = (Get-Command rustc -ErrorAction Stop).Source
$target = (& $rustc -vV | Where-Object { $_ -like 'host: *' }) -replace '^host: '
if ($target -ne $envTarget) { throw "Expected Rust toolchain $envTarget" }
$sysroot = & $rustc --print sysroot
if ($LASTEXITCODE -ne 0) { throw 'Could not resolve the Rust sysroot.' }
$linker = Join-Path $sysroot "lib/rustlib/$envTarget/bin/rust-lld.exe"
Invoke-WebRequest -Uri "https://sqlite.org/2026/sqlite-dll-win-x64-$version.zip" -OutFile $zip -TimeoutSec 120
$digest = [Convert]::ToHexString([Security.Cryptography.SHA3_256]::HashData([IO.File]::ReadAllBytes($zip)))
if ($digest -ne $checksum) { throw 'SQLite download checksum did not match.' }
Expand-Archive -LiteralPath $zip -DestinationPath $temp.FullName
$resolved = (New-Item -Path $Destination -ItemType Directory -Force).FullName
$exports = Get-Content -Raw -LiteralPath (Join-Path $temp.FullName 'sqlite3.def')
$definition = Join-Path $temp.FullName 'sqlite3.named.def'
[IO.File]::WriteAllText($definition, "LIBRARY sqlite3.dll`n" + $exports)
& $linker -flavor link /lib /machine:x64 "/def:$definition" "/out:$resolved/libsqlite3.dll.a"
if ($LASTEXITCODE -ne 0) { throw 'Failed to create the SQLite import library.' }
Copy-Item -LiteralPath (Join-Path $temp.FullName 'sqlite3.dll') -Destination $resolved
$env:SQLITE3_LIB_DIR = $resolved
$env:Path = "$resolved;$env:Path"
Write-Output "SQLite is ready at $resolved for this PowerShell session."
