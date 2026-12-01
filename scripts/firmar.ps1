<#
.SYNOPSIS
  Firma target\release\tesela-app.exe con signtool y sello de tiempo RFC 3161.

.EXAMPLE
  .\scripts\firmar.ps1 -Thumbprint "ABCDEF..."      # certificado en el almacen de Windows
  .\scripts\firmar.ps1 -Thumbprint "ABC..." -Exe "C:\ruta\otro.exe"

La clave privada NUNCA debe estar en el repositorio. Usa el almacen de certificados o un token/HSM.
#>
param(
  [Parameter(Mandatory = $true)][string]$Thumbprint,
  [string]$Exe = (Join-Path $PSScriptRoot "..\target\release\tesela-app.exe"),
  [string]$TimestampUrl = "http://timestamp.digicert.com"
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $Exe)) { throw "No existe $Exe. Compila antes con: cargo build --release -p tesela-app" }

$signtool = (Get-Command signtool.exe -ErrorAction SilentlyContinue).Source
if (-not $signtool) {
  $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue |
    Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
}
if (-not $signtool) { throw "signtool.exe no encontrado. Instala el Windows SDK (componente 'Signing Tools')." }

& $signtool sign /sha1 $Thumbprint /fd SHA256 /tr $TimestampUrl /td SHA256 /d "Tesela" $Exe
if ($LASTEXITCODE -ne 0) { throw "La firma fallo (codigo $LASTEXITCODE)." }

& $signtool verify /pa /v $Exe
if ($LASTEXITCODE -ne 0) { throw "La verificacion de la firma fallo." }

$hash = (Get-FileHash $Exe -Algorithm SHA256).Hash
Write-Host "`nFirmado correctamente."
Write-Host "SHA-256: $hash"
