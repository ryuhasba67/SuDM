param([switch]$Draft)
# Exercise the packaged updater on isolated copies, without GitHub or a real user profile.
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$target = (Resolve-Path -LiteralPath (Join-Path $project 'target')).Path
$out = if ($Draft) { "$project\dist\draft" } else { "$project\dist" }
$zip = Join-Path $out 'SuDM-Windows-x64.zip'
$source = Join-Path $out 'SuDM'
$expected = (Get-FileHash -LiteralPath $zip).Hash
$version = (Get-Item -LiteralPath (Join-Path $source 'SuDM.exe')).VersionInfo.ProductVersion
$script = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'install-update.ps1') -Encoding UTF8 -Raw
foreach ($case in 'success','bad-hash','mismatch','cancel','locked') {
    $root = Join-Path $target "update-test-$([guid]::NewGuid())"
    $stage = Join-Path $root ".sudm-update-$([guid]::NewGuid())"
    $file = Join-Path $root 'extension\worker.js'
    $hold = $null
    try {
        New-Item -ItemType Directory -Path $stage,"$root\bin","$root\extension" | Out-Null
        foreach ($name in 'SuDM.exe','README.md','bin\gh.exe','extension\worker.js','mine.txt') {
            [IO.File]::WriteAllText((Join-Path $root $name),'original')
        }
        Copy-Item -LiteralPath $zip -Destination $stage
        $env:SUDM_STAGE = $stage
        $env:SUDM_VERSION = $version
        $env:SUDM_RESTART = '0'
        $env:SUDM_LOCK = Join-Path $root 'app.lock'
        $env:SUDM_PID = '2147483647'
        $env:SUDM_HASH = if ($case -eq 'bad-hash') { '0' * 64 } else { $expected }
        if ($case -eq 'mismatch') {
            Add-Type -AssemblyName System.IO.Compression.FileSystem
            $copy = Join-Path $stage 'SuDM-Windows-x64.zip'
            $archive = [IO.Compression.ZipFile]::Open($copy,'Update')
            try {
                $entry = $archive.Entries | Where-Object { $_.FullName.Replace('\','/') -eq 'SuDM/extension/manifest.json' }
                $stream = $entry.Open()
                try {
                    $stream.SetLength(0)
                    $data = [Text.Encoding]::UTF8.GetBytes('{"version":"0.0.1"}')
                    $stream.Write($data,0,$data.Length)
                } finally { $stream.Dispose() }
            } finally { $archive.Dispose() }
            $env:SUDM_HASH = (Get-FileHash -LiteralPath $copy).Hash
        }
        if ($case -eq 'locked') { $hold = [IO.File]::Open($file,'Open','Read','None') }
        $env:SUDM_INTERACTIVE = '1'
        $decision = if ($case -eq 'cancel') { 'cancel' } else { 'install' }
        $output = @($decision | & "$PSHOME\powershell.exe" -NoProfile -NonInteractive -Command $script)
        $exit = $LASTEXITCODE
        $prepared = $case -in 'success','cancel','locked'
        if ($prepared -ne ($output -contains 'READY')) { throw "Unexpected READY state in $case" }
        if ($prepared -and @($output -match '^EXTRACT \d+ \d+$').Count -ne 24) { throw 'Missing extraction progress' }
        if ($hold) { $hold.Dispose() }
        if ([IO.File]::ReadAllText("$root\mine.txt") -ne 'original') { throw 'Unrelated file changed' }
        if ($case -eq 'success') {
            if ($exit -or (Test-Path -LiteralPath $stage)) { throw 'Installation failed' }
            foreach ($entry in Get-ChildItem -LiteralPath $source -File -Recurse) {
                $name = $entry.FullName.Substring($source.Length + 1)
                if ((Get-FileHash -LiteralPath $entry.FullName).Hash -ne (Get-FileHash -LiteralPath (Join-Path $root $name)).Hash) {
                    throw "Incorrect installed file $name"
                }
            }
        } else {
            if (!$exit) { throw 'Expected rejection' }
            if ($case -eq 'locked' -and !(Test-Path -LiteralPath "$root\update-error.txt")) { throw 'Missing rollback error' }
            foreach ($name in 'SuDM.exe','README.md','bin\gh.exe','extension\worker.js') {
                if ([IO.File]::ReadAllText((Join-Path $root $name)) -ne 'original') { throw "Rollback failed for $name" }
            }
            if (Test-Path -LiteralPath "$root\bin\deno.exe") { throw 'Incomplete rollback' }
        }
        Write-Output "PASS $case"
    } finally {
        if ($hold) { $hold.Dispose() }
        $resolved = (Resolve-Path -LiteralPath $root).Path
        if ([IO.Path]::GetDirectoryName($resolved) -eq $target -and [IO.Path]::GetFileName($resolved) -match '^update-test-[0-9a-f-]{36}$') {
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    }
}
