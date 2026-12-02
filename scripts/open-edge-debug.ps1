$ErrorActionPreference = "Stop"

$edgePaths = @(
    "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe",
    "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe"
)
$edge = $edgePaths | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $edge) {
    throw "Microsoft Edge nao encontrado nos caminhos padrao."
}

$profileDir = "$env:LOCALAPPDATA\Temp\edge-debug-wpp-session"
New-Item -ItemType Directory -Force -Path $profileDir | Out-Null

Write-Host "Abrindo Microsoft Edge em modo de depuracao na porta 9222..." -ForegroundColor Cyan
Start-Process -FilePath $edge -ArgumentList @(
    "--remote-debugging-port=9222",
    "--user-data-dir=$profileDir",
    "--new-window",
    "https://web.whatsapp.com/"
)

Start-Sleep -Seconds 3
try {
    $targets = Invoke-RestMethod "http://127.0.0.1:9222/json/list"
    Write-Host "Porta 9222 ativa! Abas detectadas:" -ForegroundColor Green
    $targets | Where-Object { $_.type -eq "page" } | Select-Object title, url | Format-Table -AutoSize
} catch {
    Write-Host "Edge aberto. Aguarde alguns segundos e verifique http://127.0.0.1:9222/json/list" -ForegroundColor Yellow
}
