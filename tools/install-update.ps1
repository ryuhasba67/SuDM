# Embedded in SuDM.exe. Only replace known portable files from the verified release.
$ErrorActionPreference = 'Stop'
$stage = [IO.Path]::GetFullPath($env:SUDM_STAGE)
$root = [IO.Path]::GetDirectoryName($stage)
if ([IO.Path]::GetFileName($stage) -notmatch '^\.sudm-update-[0-9a-f-]{36}$' -or
    !(Test-Path -LiteralPath (Join-Path $root 'SuDM.exe') -PathType Leaf)) { throw 'Invalid update location' }
$lock = $null
$changed = [Collections.Generic.List[string]]::new()
$ok = $false
$interactive = $env:SUDM_INTERACTIVE -eq '1'
$held = [Collections.Generic.List[IO.FileStream]]::new()
$backup = Join-Path $stage 'backup'
$unpack = Join-Path $stage 'incoming'
$zip = Join-Path $stage 'SuDM-Windows-x64.zip'
$files = @('README.md','bin/gh.exe','bin/gh-LICENSE.txt','bin/deno.exe','bin/Deno-LICENSE.txt',
    'bin/ffmpeg.exe','bin/ffprobe.exe','bin/FFmpeg-LICENSE.txt','bin/yt-dlp.exe','bin/yt-dlp-LICENSE.txt',
    'extension/detect.js','extension/icons.js','extension/LUCIDE-LICENSE.txt','extension/manifest.json',
    'extension/overlay.js','extension/popup.css','extension/popup.html','extension/popup.js',
    'extension/su128.png','extension/su16.png','extension/su32.png','extension/su48.png','extension/worker.js','SuDM.exe')
try {
    foreach ($item in @($stage,$zip,(Join-Path $root 'bin'),(Join-Path $root 'extension'))) {
        if ((Get-Item -LiteralPath $item -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected link' }
    }
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $stream = [IO.File]::OpenRead($zip)
    try {
        if ((Get-FileHash -InputStream $stream -Algorithm SHA256).Hash -ne $env:SUDM_HASH) { throw 'SHA-256 mismatch' }
        $stream.Position = 0
        $archive = [IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Read)
        try {
            $seen = @{}
            $total = 0L
            foreach ($entry in $archive.Entries) {
                $path = $entry.FullName.Replace('\','/')
                if (!$path.StartsWith('SuDM/')) { throw 'Invalid root' }
                $file = $path.Substring(5)
                $total += $entry.Length
                if ($file -cnotin $files -or $seen[$file] -or $total -gt 2GB) { throw 'Invalid archive' }
                $seen[$file] = $true
            }
            if ($seen.Count -ne $files.Count) { throw 'Missing package files' }
            foreach ($dir in @($unpack,$backup)) {
                if (Test-Path -LiteralPath $dir) { throw 'Existing stage' }
                [void][IO.Directory]::CreateDirectory((Join-Path $dir 'bin'))
                [void][IO.Directory]::CreateDirectory((Join-Path $dir 'extension'))
            }
            $done = 0L
            foreach ($entry in $archive.Entries) {
                $path = Join-Path $unpack $entry.FullName.Substring(5)
                [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$path,$false)
                if ($interactive) {
                    $held.Add([IO.File]::OpenRead($path))
                    $done += $entry.Length
                    [Console]::WriteLine(('EXTRACT {0} {1}' -f $done,$total))
                }
            }
        } finally { $archive.Dispose() }
    } finally { $stream.Dispose() }
    $exe = Join-Path $unpack 'SuDM.exe'
    if ([Diagnostics.FileVersionInfo]::GetVersionInfo($exe).ProductVersion -ne $env:SUDM_VERSION) { throw 'Version mismatch' }
    $manifest = Get-Content -LiteralPath (Join-Path $unpack 'extension/manifest.json') -Encoding UTF8 -Raw | ConvertFrom-Json
    if ($manifest.version -ne $env:SUDM_VERSION) { throw 'Extension version mismatch' }
    if ($interactive) {
        # Keep the verified payload read-only until the app explicitly commits on exit.
        [Console]::WriteLine('READY')
        $decision = [Console]::ReadLine()
        if ($decision -notin 'restart','install') { throw 'Cancelled' }
        $env:SUDM_RESTART = if ($decision -eq 'restart') { '1' } else { '0' }
    }
    $parent = Get-Process -Id ([int]$env:SUDM_PID) -ErrorAction SilentlyContinue
    if ($parent -and !$parent.WaitForExit(60000)) { throw 'SuDM is still running' }
    $lock = [IO.File]::Open($env:SUDM_LOCK, 'OpenOrCreate', 'ReadWrite', 'None')
    foreach ($item in @($stage,$unpack,$backup,(Join-Path $root 'bin'),(Join-Path $root 'extension'))) {
        if ((Get-Item -LiteralPath $item -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected link' }
    }
    foreach ($handle in $held) { $handle.Dispose() }
    foreach ($file in $files) {
        $dst = Join-Path $root $file
        $src = Join-Path $unpack $file
        if ([IO.File]::Exists($dst)) {
            if ((Get-Item -LiteralPath $dst -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected link' }
            [IO.File]::Replace($src,$dst,(Join-Path $backup $file))
        } else { [IO.File]::Move($src,$dst) }
        $changed.Add($file)
    }
    $ok = $true
} catch {
    $failure = $_.Exception.Message
    for ($i = $changed.Count - 1; $i -ge 0; $i--) {
        $file = $changed[$i]
        $old = Join-Path $backup $file
        $dst = Join-Path $root $file
        if ([IO.File]::Exists($old)) { [IO.File]::Replace($old,$dst,(Join-Path $unpack $file)) }
        else { [IO.File]::Move($dst,(Join-Path $unpack $file)) }
    }
    if ($lock -or !$interactive) { [IO.File]::WriteAllText((Join-Path (Split-Path -Parent $env:SUDM_LOCK) 'update-error.txt'),$failure) }
    if (!$interactive) { Write-Warning $failure }
} finally {
    foreach ($handle in $held) { $handle.Dispose() }
    if ($lock) { $lock.Dispose() }
}
if ($ok -and [IO.Path]::GetDirectoryName($stage) -eq $root -and [IO.Path]::GetFileName($stage) -match '^\.sudm-update-[0-9a-f-]{36}$') {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}
if ($env:SUDM_RESTART -eq '1' -and $lock) {
    Start-Process -FilePath (Join-Path $root 'SuDM.exe') -WorkingDirectory $root -WindowStyle Hidden
}
if (!$ok) { exit 1 }
