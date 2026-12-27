$root = Split-Path -Parent $PSScriptRoot
$dev = Join-Path (Split-Path -Parent $root) 'dev-tools'
if(Test-Path "$dev\cargo\bin\cargo.exe") {
    $env:CARGO_HOME = "$dev\cargo"
    $env:RUSTUP_HOME = "$dev\rustup"
    $env:Path = "$dev\cargo\bin;$dev\mingw64\bin;$env:Path"
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "$dev\rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained\x86_64-w64-mingw32-gcc.exe"
}
$env:CARGO_TARGET_DIR = "$root\target"

