[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$build = Join-Path $root '.build'
$publish = Join-Path $build 'publish'

$compiler = Get-Command ISCC.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -First 1
if (-not $compiler) {
    $compiler = Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'
}
if (-not (Test-Path -LiteralPath $compiler -PathType Leaf)) {
    $compiler = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'
}
if (-not (Test-Path -LiteralPath $compiler -PathType Leaf)) {
    throw 'Inno Setup 6 is required to build the Windows installer.'
}

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vcInstallations = & $vswhere -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$redist = foreach ($installation in $vcInstallations) {
    Get-ChildItem -Path "$installation\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT" -Directory -ErrorAction SilentlyContinue
}
$crt = $redist | Sort-Object { [version]$_.Parent.Parent.Name } -Descending | Select-Object -First 1
if (-not $crt) {
    throw 'The Visual C++ x64 redistributable files are required to build the Windows installer.'
}

# Publish into an empty folder so files from earlier builds are never packaged.
if (Test-Path -LiteralPath $publish) {
    Remove-Item -LiteralPath $publish -Recurse -Force
}
New-Item -ItemType Directory -Force $build, $publish | Out-Null

Push-Location $root
try {
    & dotnet publish src/OldJames.Cards/OldJames.Cards.csproj -c Release -r win-x64 --self-contained true -p:RestoreLockedMode=true -o $publish
    if ($LASTEXITCODE -ne 0) { throw 'Old James publish failed.' }
    Copy-Item -Path (Join-Path $crt.FullName '*.dll') -Destination $publish
    & $compiler (Join-Path $root 'installer\OldJames.iss')
    if ($LASTEXITCODE -ne 0) { throw 'Old James installer build failed.' }
}
finally {
    Pop-Location
}
