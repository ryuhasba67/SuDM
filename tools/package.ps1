param([switch]$Offline, [switch]$NoZip, [switch]$Draft)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\env.ps1"
Push-Location $root
try {
    $flags = @('build', '--release', '--locked')
    if ($Offline) { $flags += '--offline' }
    & cargo @flags
    if ($LASTEXITCODE) { throw 'Rust build failed' }
    $out = if ($Draft) { "$root\dist\draft" } else { "$root\dist" }
    $dest = "$out\SuDM"
    New-Item -ItemType Directory -Force -Path $dest,"$dest\extension","$dest\bin" | Out-Null
    Copy-Item -LiteralPath "$root\target\release\sudm.exe" -Destination "$dest\SuDM.exe" -Force
    if (Test-Path -LiteralPath "$dest\WebView2Loader.dll") {
        Remove-Item -LiteralPath "$dest\WebView2Loader.dll" -Force
    }
    Copy-Item -Path "$root\extension\*" -Destination "$dest\extension" -Force
    foreach ($tool in 'ffmpeg.exe','ffprobe.exe','yt-dlp.exe','deno.exe','gh.exe','gh-LICENSE.txt') {
        Copy-Item -LiteralPath "$root\bin\$tool" -Destination "$dest\bin" -Force
    }
    Copy-Item -Path "$root\bin\*.txt" -Destination "$dest\bin" -Force
    Copy-Item -LiteralPath "$root\README.md" -Destination $dest -Force
    if (!$NoZip) {
        $zip = "$out\SuDM-Windows-x64.zip"
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $temp = "$out\SuDM-$([guid]::NewGuid()).zip"
        [IO.Compression.ZipFile]::CreateFromDirectory($dest,$temp,[IO.Compression.CompressionLevel]::Fastest,$true)
        Move-Item -LiteralPath $temp -Destination $zip -Force
    }
    Write-Output "$dest\SuDM.exe"
} finally { Pop-Location }
