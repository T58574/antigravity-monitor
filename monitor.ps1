param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$ArgsList
)

$exe = Join-Path $PSScriptRoot "target\release\antigravity-monitor.exe"

if (-not (Test-Path $exe)) {
    Write-Host "Бинарник не найден. Выполняется сборка release..." -ForegroundColor Yellow
    cargo build --release --manifest-path (Join-Path $PSScriptRoot "Cargo.toml")
}

if ($ArgsList) {
    & $exe $ArgsList | Out-Host
} else {
    & $exe --help | Out-Host
}
