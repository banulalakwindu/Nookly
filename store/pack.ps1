# The Microsoft Store package: the same exes as a normal release, with the
# add-ons inside (switched off), in an .msix that Partner Center signs.
#   .\build.ps1 -SkipInstaller -NoSelfTest     (first: the exes)
#   .\store\pack.ps1
# Name, Publisher and PublisherName are from Partner Center > Product
# identity. To try it on a PC with Developer Mode on (remove it before
# installing the Store's own):
#   .\store\pack.ps1 -Layout ; Add-AppxPackage -Register target\store\AppxManifest.xml
param(
    [string]$Name = 'BanulaLakwindu.NooklyNotch',
    [string]$Publisher = 'CN=DCC8A024-3D03-458D-A785-20A2A4918644',
    [string]$PublisherName = 'Banula Lakwindu',
    [string]$Exes = "$PSScriptRoot\..\target\release",
    [string]$Out = "$PSScriptRoot\..\target\store",
    [switch]$Layout
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version\s*=\s*"(.+)"').Matches[0].Groups[1].Value
$kit = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $kit) { throw 'The Windows SDK (makeappx.exe) is needed' }
$bin = $kit.DirectoryName

New-Item -ItemType Directory "$Out\Assets" -Force | Out-Null
$Out = (Resolve-Path $Out).Path
foreach ($f in 'nookly.exe', 'nookly-taskbar.exe', 'nookly-ambience.exe') { Copy-Item "$Exes\$f" $Out -Force }
Copy-Item "$root\LICENSE" "$Out\LICENSE.txt" -Force

# The pictures, all from the logo.
Add-Type -AssemblyName System.Drawing
$logo = [System.Drawing.Image]::FromFile("$root\assets\nookly.png")
function Save-Tile([string]$file, [int]$w, [int]$h, [double]$fill) {
    $b = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'; $g.SmoothingMode = 'HighQuality'
    $s = [math]::Round([math]::Min($w, $h) * $fill)
    $g.DrawImage($logo, [int](($w - $s) / 2), [int](($h - $s) / 2), [int]$s, [int]$s)
    $g.Dispose(); $b.Save("$Out\Assets\$file", [System.Drawing.Imaging.ImageFormat]::Png); $b.Dispose()
}
foreach ($p in 100, 200) {
    Save-Tile "StoreLogo.scale-$p.png" (50 * $p / 100) (50 * $p / 100) 1
    Save-Tile "Square44x44Logo.scale-$p.png" (44 * $p / 100) (44 * $p / 100) 1
    Save-Tile "Square150x150Logo.scale-$p.png" (150 * $p / 100) (150 * $p / 100) 0.6
    Save-Tile "Wide310x150Logo.scale-$p.png" (310 * $p / 100) (150 * $p / 100) 0.6
}
foreach ($n in 16, 24, 32, 48, 256) {
    Save-Tile "Square44x44Logo.targetsize-$n.png" $n $n 1
    Save-Tile "Square44x44Logo.targetsize-${n}_altform-unplated.png" $n $n 1
    Save-Tile "Square44x44Logo.targetsize-${n}_altform-lightunplated.png" $n $n 1
}
$logo.Dispose()

$xml = (Get-Content "$PSScriptRoot\AppxManifest.xml" -Raw -Encoding utf8).Replace('{NAME}', $Name).Replace('{PUBLISHER}', [Security.SecurityElement]::Escape($Publisher)).Replace('{PUBLISHER_NAME}', [Security.SecurityElement]::Escape($PublisherName)).Replace('{VERSION}', "$version.0")
[IO.File]::WriteAllText("$Out\AppxManifest.xml", $xml)

# Which picture is for which size (resources.pri).
$cfg = Join-Path ([IO.Path]::GetTempPath()) 'nookly-priconfig.xml'
& "$bin\makepri.exe" createconfig /cf $cfg /dq en-US /o | Out-Null
& "$bin\makepri.exe" new /pr $Out /cf $cfg /mn "$Out\AppxManifest.xml" /of "$Out\resources.pri" /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'makepri failed' }
Remove-Item $cfg
if ($Layout) { Write-Host "Package folder: $Out"; return }

$msix = Join-Path (Split-Path $Out) "Nookly-$version-store.msix"
& "$bin\makeappx.exe" pack /d $Out /p $msix /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'makeappx failed' }
Write-Host "Store package: $msix ($([math]::Round((Get-Item $msix).Length / 1MB, 1)) MB)"
