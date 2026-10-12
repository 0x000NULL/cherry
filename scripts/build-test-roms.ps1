<#
.SYNOPSIS
  Build WLA-DX at scripts/wla-dx-pin.txt (cached in tools\wla-dx-<tag>) and assemble Cherry's own
  test ROMs: tests/roms/<name>/<name>.asm -> tests/roms/bin/<name>.sms (committed, with
  tests/roms/bin/MANIFEST: sha1 and name; objects in tests/roms/<name>/build/, gitignored).
  Same steps as scripts/build-test-roms.sh (which CI runs). Needs git, cmake and MinGW gcc.
#>
[CmdletBinding()]
param(
    [string]$ToolsDir
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) '..')).Path
if (-not $ToolsDir) { $ToolsDir = Join-Path $root 'tools' }
$tag, $commit = (Get-Content (Join-Path $root 'scripts\wla-dx-pin.txt') -TotalCount 1).Trim() -split '\s+'
$wla = Join-Path $ToolsDir "wla-dx-$tag"
$asm = Join-Path $wla 'bin\wla-z80.exe'
$link = Join-Path $wla 'bin\wlalink.exe'
if (-not ((Test-Path $asm) -and (Test-Path $link))) {
    foreach ($tool in 'git', 'cmake', 'gcc', 'mingw32-make') {
        if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
            throw "building WLA-DX needs $tool on PATH (git, cmake, MinGW-W64 gcc and mingw32-make). The built ROMs are committed in tests/roms/bin: this is only needed after changing tests/roms."
        }
    }
    $src = "$wla-src"
    if (Test-Path $src) { Remove-Item -Recurse -Force $src }
    git init -q $src
    git -C $src remote add origin https://github.com/vhelin/wla-dx.git
    git -C $src fetch -q --depth 1 origin $commit
    if ($LASTEXITCODE) { throw "fetching WLA-DX $commit failed" }
    git -C $src checkout -q --detach FETCH_HEAD
    $log = cmake -S $src -B "$src\build" -G 'MinGW Makefiles' -DCMAKE_BUILD_TYPE=Release 2>&1
    if ($LASTEXITCODE) { $log | Write-Host; throw "cmake could not configure WLA-DX (output above)" }
    $log = cmake --build "$src\build" --target wla-z80 wlalink -j 8 2>&1
    if ($LASTEXITCODE) { $log | Write-Host; throw "cmake could not build WLA-DX (output above)" }
    New-Item -ItemType Directory -Force (Join-Path $wla 'bin') | Out-Null
    Copy-Item "$src\build\binaries\wla-z80.exe", "$src\build\binaries\wlalink.exe" (Join-Path $wla 'bin')
    Remove-Item -Recurse -Force $src
    Write-Host "WLA-DX: built $tag ($commit)"
} else {
    Write-Host "WLA-DX: cached $tag"
}
foreach ($dir in Get-ChildItem (Join-Path $root 'tests\roms') -Directory) {
    $name = $dir.Name
    if (-not (Test-Path (Join-Path $dir.FullName "$name.asm"))) { continue }
    $build = Join-Path $dir.FullName 'build'
    New-Item -ItemType Directory -Force $build | Out-Null
    Push-Location $dir.FullName
    try {
        & $asm -o "build/$name.o" "$name.asm"
        if ($LASTEXITCODE) { throw "wla-z80 failed on $name" }
        Set-Content -Path 'build/link.txt' -Value "[objects]`nbuild/$name.o" -NoNewline
        & $link -S build/link.txt "build/$name.sms"
        if ($LASTEXITCODE) { throw "wlalink failed on $name" }
    } finally { Pop-Location }
    $bin = Join-Path $root 'tests/roms/bin'
    New-Item -ItemType Directory -Force $bin | Out-Null
    Copy-Item (Join-Path $build "$name.sms") (Join-Path $bin "$name.sms")
    Write-Host "built tests/roms/bin/$name.sms"
}
$bin = Join-Path $root 'tests/roms/bin'
$lines = Get-ChildItem $bin -Filter *.sms | Sort-Object Name | ForEach-Object {
    "$((Get-FileHash -Algorithm SHA1 $_.FullName).Hash.ToLowerInvariant())  $($_.Name)"
}
[System.IO.File]::WriteAllText((Join-Path $bin 'MANIFEST'), (($lines -join "`n") + "`n"))
