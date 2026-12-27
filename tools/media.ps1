# Get the current Windows x64 media tools from their GitHub repositories.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
New-Item -ItemType Directory -Force -Path "$root\bin","$root\target" | Out-Null
Add-Type -AssemblyName System.IO.Compression.FileSystem
function Get-SuDMReleaseAsset($repo, $name, $file) {
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases/latest" -Headers @{'User-Agent'='SuDM'}
    $asset = $release.assets | Where-Object name -like $name | Select-Object -First 1
    if (!$asset -or $asset.digest -notmatch '^sha256:[a-fA-F0-9]{64}$') { throw "Cannot verify $repo/$name" }
    Invoke-WebRequest -UseBasicParsing -Uri $asset.browser_download_url -OutFile "$file.tmp"
    if ("sha256:$((Get-FileHash -LiteralPath "$file.tmp" -Algorithm SHA256).Hash)" -ne $asset.digest) { throw "Invalid hash: $name" }
    Move-Item -LiteralPath "$file.tmp" -Destination $file -Force
}
function Expand-SuDMTool($file, $names) {
    $zip = [IO.Compression.ZipFile]::OpenRead($file)
    try {
        foreach ($name in $names) {
            $entry = $zip.Entries | Where-Object Name -eq $name | Select-Object -First 1
            if (!$entry) { throw "Missing: $name" }
            $out = if ($name -eq 'LICENSE.txt') { 'FFmpeg-LICENSE.txt' } elseif ($name -eq 'LICENSE') { 'gh-LICENSE.txt' } else { $name }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,"$root\bin\$out",$true)
        }
    } finally { $zip.Dispose() }
}
Get-SuDMReleaseAsset 'yt-dlp/yt-dlp' 'yt-dlp.exe' "$root\bin\yt-dlp.exe"
Get-SuDMReleaseAsset 'cli/cli' 'gh_*_windows_amd64.zip' "$root\target\gh.zip"
Expand-SuDMTool "$root\target\gh.zip" @('gh.exe','LICENSE')
Get-SuDMReleaseAsset 'FFmpeg-Builds/FFmpeg-Builds' 'ffmpeg-master-latest-win64-lgpl.zip' "$root\target\ffmpeg.zip"
Expand-SuDMTool "$root\target\ffmpeg.zip" @('ffmpeg.exe','ffprobe.exe','LICENSE.txt')
Get-SuDMReleaseAsset 'denoland/deno' 'deno-x86_64-pc-windows-msvc.zip' "$root\target\deno.zip"
Expand-SuDMTool "$root\target\deno.zip" @('deno.exe')
Invoke-WebRequest -UseBasicParsing -Uri 'https://raw.githubusercontent.com/denoland/deno/HEAD/LICENSE.md' -OutFile "$root\bin\Deno-LICENSE.txt"
Invoke-WebRequest -UseBasicParsing -Uri 'https://raw.githubusercontent.com/yt-dlp/yt-dlp/HEAD/LICENSE' -OutFile "$root\bin\yt-dlp-LICENSE.txt"
