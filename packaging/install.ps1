$ErrorActionPreference = "Stop"
$repo = "diviatrix/stream-tracker"
$tag = if ($env:TAG) { $env:TAG } else { "latest" }
if ($tag -eq "latest") {
  $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest"
} else {
  try {
    $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/tags/$tag"
  } catch {
    $clean = $tag -replace "^v", ""
    $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/tags/v$clean"
  }
}
$asset = $release.assets | Where-Object { $_.name -like "*-windows-x86_64-nsis.tar.gz" } | Select-Object -First 1
if (-not $asset) {
  throw "no windows-x86_64-nsis asset in release $($release.tag_name)"
}
$dir = Join-Path ([System.IO.Path]::GetTempPath()) "stream-tracker-install"
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Path $dir | Out-Null
$tgz = Join-Path $dir $asset.name
Write-Host "Installing Stream Tracker $($release.tag_name) ($($asset.name))"
Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $tgz
tar -xzf $tgz -C $dir
$setup = Get-ChildItem -Path $dir -Filter "*-setup.exe" | Select-Object -First 1
if (-not $setup) {
  throw "no *-setup.exe in the archive"
}
Start-Process -FilePath $setup.FullName -ArgumentList "/S" -Wait
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
Write-Host "Installed. Stream Tracker is in the Start menu."
