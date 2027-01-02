# Run the Windows integration tests against synthetic data and temporary loopback ports.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\env.ps1"
Push-Location -LiteralPath $root
try {
    $tests = @(
        'tests::update_dialog_and_toast_activation'
        'tests::paired_bridge'
        'tests::range_probe_must_not_publish_partial_200'
        'tests::conversion::retry_merged_pdf_uses_each_pages_checkpoint'
        'tests::conversion::download_three_webp_one_jpg'
    )
    $log = Join-Path $root 'target\windows-tests.txt'
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $log) | Out-Null
    $output = & cargo test --release --locked --offline -- --exact --include-ignored --test-threads=1 @tests |
        Tee-Object -FilePath $log
    $output
    if ($LASTEXITCODE -ne 0 -or !($output -match 'test result: ok\. 5 passed; 0 failed;')) {
        throw "Windows integration tests did not all pass. See $log"
    }
} finally {
    Pop-Location
}
