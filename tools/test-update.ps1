# Exercise the packaged updater on isolated copies, without GitHub or a real user profile.
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$target = (Resolve-Path -LiteralPath (Join-Path $project 'target')).Path
$zip = Join-Path $project 'dist\SuDM-Windows-x64.zip'
$source = Join-Path $project 'dist\SuDM'
$expected = (Get-FileHash -LiteralPath $zip).Hash
$version = (Get-Item -LiteralPath (Join-Path $source 'SuDM.exe')).VersionInfo.ProductVersion
$script = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'install-update.ps1') -Encoding UTF8 -Raw
foreach ($case in 'success','bad-hash','locked') {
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
        if ($case -eq 'locked') { $hold = [IO.File]::Open($file,'Open','Read','None') }
        & "$PSHOME\powershell.exe" -NoProfile -NonInteractive -Command $script
        $exit = $LASTEXITCODE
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
            if (!$exit -or !(Test-Path -LiteralPath "$root\update-error.txt")) { throw 'Expected rejection' }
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
