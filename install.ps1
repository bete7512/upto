# Install Upto from the latest GitHub release (Windows 10/11, x64).
#
#   irm https://raw.githubusercontent.com/bete7512/upto/main/install.ps1 | iex
#
# Installs for the current user only (no administrator rights needed). Upto
# doesn't start recording until you tell it to.
# Set $env:UPTO_VERSION = "0.1.0" first to install a specific version.
$ErrorActionPreference = "Stop"
$repo = "bete7512/upto"

if ($env:UPTO_VERSION) {
  $version = $env:UPTO_VERSION.TrimStart("v")
} else {
  $version = (Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest").tag_name.TrimStart("v")
}
$base = "https://github.com/$repo/releases/download/v$version"
$file = "Upto_${version}_x64-setup.exe"
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("upto-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
  Write-Host "upto: downloading Upto $version ($file)"
  $exe = Join-Path $tmp $file
  Invoke-WebRequest "$base/$file" -OutFile $exe -UseBasicParsing

  $sumsFile = Join-Path $tmp "SHA256SUMS.txt"
  Invoke-WebRequest "$base/SHA256SUMS.txt" -OutFile $sumsFile -UseBasicParsing
  $line = Get-Content $sumsFile | Where-Object { $_ -match "\s$([regex]::Escape($file))\s*$" } | Select-Object -First 1
  $expected = ($line -split "\s+")[0]
  $actual = (Get-FileHash $exe -Algorithm SHA256).Hash.ToLower()
  if (-not $expected -or $expected -ne $actual) { throw "checksum mismatch for $file" }
  Write-Host "upto: checksum verified"

  Write-Host "upto: installing"
  $p = Start-Process -FilePath $exe -ArgumentList "/S" -Wait -PassThru
  if ($p.ExitCode -ne 0) { throw "installer exited with code $($p.ExitCode)" }
  Write-Host "upto: done. Open Upto from the Start menu and choose Start recording."
} finally {
  Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
