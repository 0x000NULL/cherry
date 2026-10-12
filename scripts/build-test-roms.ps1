<#
.SYNOPSIS
  Build WLA-DX at scripts/wla-dx-pin.txt (cached in tools\wla-dx-<tag>) and assemble Cherry's own
  test ROMs: tests/roms/<name>/<name>.asm -> tests/roms/<name>/build/<name>.sms (gitignored).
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
    $src = "$wla-src"
    if (Test-Path $src) { Remove-Item -Recurse -Force $src }
    git init -q $src
    git -C $src remote add origin https://github.com/vhelin/wla-dx.git
    git -C $src fetch -q --depth 1 origin $commit
    git -C $src checkout -q --detach FETCH_HEAD
    cmake -S $src -B "$src\build" -G 'MinGW Makefiles' -DCMAKE_BUILD_TYPE=Release | Out-Null
    cmake --build "$src\build" --target wla-z80 wlalink -j 8 | Out-Null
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
    Write-Host "built tests/roms/$name/build/$name.sms"
}
