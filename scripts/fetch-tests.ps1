<#
.SYNOPSIS
  Fetch the CPU test data into tools/tests (gitignored). Same pins as scripts/fetch-tests.sh
  (which CI runs).

  - SingleStepTests/z80 (MIT) at scripts/sst-pin.txt -> $CHERRY_TESTS_DIR/z80 (1.3 GB unpacked)
  - zexdoc.com / zexall.com (Frank D. Cringle, GPL-2.0) from agn453/ZEXALL at a pinned commit,
    SHA-256 checked -> $CHERRY_TESTS_DIR/zex
  - FluBBa's SMS VDP Test v1.31 (no licence stated; fetched from its author's host on SMS Power!,
    never redistributed), SHA-256 checked -> $CHERRY_TESTS_DIR/flubba/VDPTEST.sms
  - enik2's Game Gear build of it (2019-07-20; no licence stated; fetched from its author's post
    on the SMS Power! forums, never redistributed), SHA-256 checked
    -> $CHERRY_TESTS_DIR/enik2/VDPTEST_GG.sms

.PARAMETER TestsDir
  Defaults to $env:CHERRY_TESTS_DIR, else <repo>/tools/tests.
#>
[CmdletBinding()]
param(
    [string]$TestsDir
)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
if (-not $TestsDir) {
    $TestsDir = if ($env:CHERRY_TESTS_DIR) { $env:CHERRY_TESTS_DIR } else { Join-Path $here '..\tools\tests' }
}
New-Item -ItemType Directory -Force $TestsDir | Out-Null
$TestsDir = (Resolve-Path $TestsDir).Path

$sst = (Get-Content (Join-Path $here 'sst-pin.txt') -TotalCount 1).Trim()
$sstDir = Join-Path $TestsDir 'z80'
if (-not (Test-Path (Join-Path $sstDir '.git'))) {
    git init -q $sstDir
    git -C $sstDir remote add origin https://github.com/SingleStepTests/z80.git
}
if ((git -C $sstDir rev-parse -q --verify HEAD 2>$null) -ne $sst) {
    git -C $sstDir fetch -q --depth 1 origin $sst
    git -C $sstDir checkout -q --detach FETCH_HEAD
    Write-Host "z80 SST: $sst"
} else {
    Write-Host 'z80 SST: cached'
}

$zexCommit = '8f71d418bae69a476a5a0e5c6e122c8801b8d9f4'
$zexDir = Join-Path $TestsDir 'zex'
New-Item -ItemType Directory -Force $zexDir | Out-Null
$zex = @{
    'zexdoc.com' = '34923a7ed82285d3038b2d54bd64899e12173eebb61f9d07b4fc72e78af2ae8f'
    'zexall.com' = '6e2da55147a04f28d303d5da6a1e6b771557ac244653590a0f24a2d39c8537e8'
}
foreach ($name in $zex.Keys) {
    $p = Join-Path $zexDir $name
    if ((Test-Path $p) -and ((Get-FileHash $p -Algorithm SHA256).Hash.ToLowerInvariant() -eq $zex[$name])) {
        Write-Host "${name}: cached"
        continue
    }
    Invoke-WebRequest -Uri "https://raw.githubusercontent.com/agn453/ZEXALL/$zexCommit/$name" -OutFile $p -UseBasicParsing
    $got = (Get-FileHash $p -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($got -ne $zex[$name]) { Remove-Item $p; throw "${name}: checksum mismatch ($got)" }
    Write-Host "${name}: $zexCommit"
}

$vdpUrl = 'https://www.smspower.org/uploads/Homebrew/SMSVDPTest-SMS-1.31.zip'
$vdpSha = '6b8f113e54c084d542ae2f87951451724b4dfa85eae95f3b9a5121e6b1bd1179'
$vdpDir = Join-Path $TestsDir 'flubba'
$vdpPin = Join-Path $vdpDir '.pin'
if ((Test-Path $vdpPin) -and ((Get-Content $vdpPin -TotalCount 1).Trim() -eq $vdpSha)) {
    Write-Host 'SMS VDP Test: cached'
} else {
    $zip = Join-Path ([System.IO.Path]::GetTempPath()) "cherry-vdptest-$PID.zip"
    Invoke-WebRequest -Uri $vdpUrl -OutFile $zip -UseBasicParsing -UserAgent 'Mozilla/5.0'
    $got = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($got -ne $vdpSha) { Remove-Item $zip; throw "SMS VDP Test: checksum mismatch ($got)" }
    if (Test-Path $vdpDir) { Remove-Item -Recurse -Force $vdpDir }
    $x = Join-Path ([System.IO.Path]::GetTempPath()) "cherry-vdptest-$PID"
    Expand-Archive -Path $zip -DestinationPath $x
    New-Item -ItemType Directory -Force $vdpDir | Out-Null
    Copy-Item (Join-Path $x 'VDPTEST.sms') $vdpDir
    Remove-Item -Recurse -Force $x, $zip
    Set-Content -Path $vdpPin -Value $vdpSha -NoNewline
    Write-Host 'SMS VDP Test: 1.31'
}

$ggUrl = 'https://www.smspower.org/forums/download.php?id=15228'
$ggSha = 'cbda1ec3ad4d2ad9acc7235fd578d350efd034f7588d26234363a63c1419dd7f'
$ggDir = Join-Path $TestsDir 'enik2'
$ggPin = Join-Path $ggDir '.pin'
if ((Test-Path $ggPin) -and ((Get-Content $ggPin -TotalCount 1).Trim() -eq $ggSha)) {
    Write-Host 'GG VDP Test: cached'
} else {
    $zip = Join-Path ([System.IO.Path]::GetTempPath()) "cherry-ggvdptest-$PID.zip"
    Invoke-WebRequest -Uri $ggUrl -OutFile $zip -UseBasicParsing -UserAgent 'Mozilla/5.0'
    $got = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($got -ne $ggSha) { Remove-Item $zip; throw "GG VDP Test: checksum mismatch ($got)" }
    if (Test-Path $ggDir) { Remove-Item -Recurse -Force $ggDir }
    $x = Join-Path ([System.IO.Path]::GetTempPath()) "cherry-ggvdptest-$PID"
    Expand-Archive -Path $zip -DestinationPath $x
    New-Item -ItemType Directory -Force $ggDir | Out-Null
    Copy-Item (Join-Path $x 'VDPTEST_GG.sms') $ggDir
    Remove-Item -Recurse -Force $x, $zip
    Set-Content -Path $ggPin -Value $ggSha -NoNewline
    Write-Host 'GG VDP Test: 2019-07-20'
}

Write-Host ""
Write-Host "done. set:  `$env:CHERRY_TESTS_DIR = `"$TestsDir`""
