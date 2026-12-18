[CmdletBinding()]
param(
    [string]$OutputPath = "",
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$Version = "0.0.0"
)

$ErrorActionPreference = 'Stop'
$RootDir = Split-Path -Parent $PSScriptRoot
$GuiDir = Join-Path $RootDir "gui"
$BuildDir = Join-Path $RootDir "build"
$CsFile = Join-Path $PSScriptRoot "SaneWindowsHost.cs"
$AssetsZip = Join-Path $BuildDir "app-assets.zip"
$StageDir = Join-Path $BuildDir "gui-stage"

if ([string]::IsNullOrWhiteSpace($OutputPath)) {
    $OutputPath = Join-Path $BuildDir "SaneWindows-Windows.exe"
}

if (-not (Test-Path (Join-Path $GuiDir "index.html"))) {
    throw "gui/index.html missing."
}

New-Item -ItemType Directory -Path $BuildDir -Force | Out-Null
if (Test-Path $StageDir) {
    Remove-Item -LiteralPath $StageDir -Recurse -Force
}
New-Item -ItemType Directory -Path $StageDir -Force | Out-Null
Copy-Item -Path (Join-Path $GuiDir "*") -Destination $StageDir -Recurse -Force
$IconPng = Join-Path $RootDir "assets\icon.png"
if (Test-Path $IconPng) {
    $StageIcon = Join-Path $StageDir "icon.png"
    Add-Type -AssemblyName System.Drawing
    $srcImg = [System.Drawing.Image]::FromFile($IconPng)
    try {
        $thumb = New-Object System.Drawing.Bitmap(64, 64)
        try {
            $g = [System.Drawing.Graphics]::FromImage($thumb)
            try {
                $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $g.DrawImage($srcImg, 0, 0, 64, 64)
            } finally {
                $g.Dispose()
            }
            $thumb.Save($StageIcon, [System.Drawing.Imaging.ImageFormat]::Png)
        } finally {
            $thumb.Dispose()
        }
    } finally {
        $srcImg.Dispose()
    }
}
$PayloadDir = Join-Path $StageDir "payload"
New-Item -ItemType Directory -Path $PayloadDir -Force | Out-Null
foreach ($payloadName in @("setup.ps1", "setup_duplicate_tab.ps1", "clean-storage.ps1", "check-tooling.ps1", "config.yaml", "LICENSE")) {
    Copy-Item -LiteralPath (Join-Path $RootDir $payloadName) -Destination (Join-Path $PayloadDir $payloadName) -Force
}
$ProfilesDir = Join-Path $RootDir "profiles"
if (Test-Path $ProfilesDir) {
    Copy-Item -Path $ProfilesDir -Destination (Join-Path $PayloadDir "profiles") -Recurse -Force
}
if (Test-Path $AssetsZip) {
    Remove-Item -LiteralPath $AssetsZip -Force
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory($StageDir, $AssetsZip, [System.IO.Compression.CompressionLevel]::Optimal, $false)

$WinRoot = if ($env:WINDIR) { $env:WINDIR } else { $env:SystemRoot }
$CscCandidates = @(
    (Join-Path $WinRoot "Microsoft.NET\Framework64\v4.0.30319\csc.exe"),
    (Join-Path $WinRoot "Microsoft.NET\Framework\v4.0.30319\csc.exe")
)
$CscPath = $CscCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $CscPath) {
    throw "Could not locate .NET Framework csc.exe."
}

$AssemblyInfo = Join-Path $BuildDir "AssemblyInfo.g.cs"
$AssemblyLines = @(
    'using System.Reflection;',
    '[assembly: AssemblyTitle("Sane Windows")]',
    '[assembly: AssemblyProduct("Sane Windows")]',
    '[assembly: AssemblyCompany("DontKwo")]',
    '[assembly: AssemblyDescription("Preview, apply and undo Windows tweaks")]',
    ('[assembly: AssemblyVersion("{0}.0")]' -f $Version),
    ('[assembly: AssemblyFileVersion("{0}.0")]' -f $Version),
    ('[assembly: AssemblyInformationalVersion("{0}")]' -f $Version)
)
[System.IO.File]::WriteAllLines($AssemblyInfo, $AssemblyLines)

$BrandIco = Join-Path $RootDir "assets\icon.ico"
$CscArgs = @(
    "/nologo",
    "/optimize+",
    "/target:winexe",
    "/out:$OutputPath"
)
if (Test-Path $BrandIco) {
    $CscArgs += "/win32icon:$BrandIco"
}
$CscArgs += @(
    "/resource:$AssetsZip,app-assets.zip",
    "/reference:System.dll",
    "/reference:System.Core.dll",
    "/reference:System.IO.Compression.dll",
    "/reference:System.Net.Http.dll",
    "/reference:System.Web.Extensions.dll",
    $CsFile,
    $AssemblyInfo
)

& $CscPath @CscArgs
if ($LASTEXITCODE -ne 0) {
    throw "csc.exe failed with exit code $LASTEXITCODE"
}
Write-Host "Built $OutputPath"
