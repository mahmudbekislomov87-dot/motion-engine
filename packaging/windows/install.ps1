[CmdletBinding()]
param(
    [string]$InstallDirectory = (Join-Path $env:LOCALAPPDATA "Programs\MotionEngine"),
    [switch]$SkipClaudeConfig
)

$ErrorActionPreference = "Stop"
$Repo = "mahmudbekislomov87-dot/motion-engine"
$AssetName = "MotionEngine-Windows-x64.zip"
$TempZip = Join-Path $env:TEMP $AssetName
$TempDir = Join-Path $env:TEMP ("MotionEngine-" + [guid]::NewGuid().ToString("N"))

Write-Host "Motion Engine installer" -ForegroundColor Cyan
Write-Host "Downloading the latest Windows package..."

$release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest"
$asset = $release.assets | Where-Object { $_.name -eq $AssetName } | Select-Object -First 1
if (-not $asset) {
    throw "No Windows package found in the latest release. The maintainer must publish a release first."
}

Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $TempZip
New-Item -ItemType Directory -Force -Path $TempDir | Out-Null
Expand-Archive -LiteralPath $TempZip -DestinationPath $TempDir -Force

$payload = Get-ChildItem -LiteralPath $TempDir -Directory | Select-Object -First 1
if (-not $payload) { throw "The downloaded package is empty or has an unexpected layout." }

New-Item -ItemType Directory -Force -Path $InstallDirectory | Out-Null
Copy-Item -Path (Join-Path $payload.FullName "*") -Destination $InstallDirectory -Recurse -Force

$serverExe = Join-Path $InstallDirectory "motion-engine-mcp.exe"
$rendererExe = Join-Path $InstallDirectory "motion-render.exe"
if (-not (Test-Path $serverExe) -or -not (Test-Path $rendererExe)) {
    throw "The package is missing the MCP server or renderer executable."
}

if (-not $SkipClaudeConfig) {
    $configPath = Join-Path $env:APPDATA "Claude\claude_desktop_config.json"
    $configDir = Split-Path $configPath -Parent
    New-Item -ItemType Directory -Force -Path $configDir | Out-Null

    if (Test-Path $configPath) {
        $raw = Get-Content -LiteralPath $configPath -Raw
        if ([string]::IsNullOrWhiteSpace($raw)) { $config = [pscustomobject]@{} }
        else { $config = $raw | ConvertFrom-Json }
    } else {
        $config = [pscustomobject]@{}
    }

    if (-not $config.PSObject.Properties["mcpServers"]) {
        $config | Add-Member -MemberType NoteProperty -Name "mcpServers" -Value ([pscustomobject]@{})
    }
    $serverConfig = [pscustomobject]@{
        command = $serverExe
        args = @()
        env = @{
            MOTION_ENGINE_WORKSPACE = (Join-Path ([Environment]::GetFolderPath("MyDocuments")) "MotionEngine")
            MOTION_RENDER_BIN = $rendererExe
        }
    }
    $config.mcpServers | Add-Member -Force -MemberType NoteProperty -Name "motion-engine" -Value $serverConfig
    $json = $config | ConvertTo-Json -Depth 30
    [System.IO.File]::WriteAllText($configPath, $json, [System.Text.UTF8Encoding]::new($false))
    Write-Host "Claude Desktop configuration updated: $configPath" -ForegroundColor Green
}

Write-Host ""
Write-Host "Motion Engine files installed to: $InstallDirectory" -ForegroundColor Green
Write-Host "Restart Claude Desktop to load the Motion Engine MCP tools."
Write-Warning "MP4 export also requires FFmpeg to be installed and available on PATH. A font file must be placed in the MotionEngine workspace and supplied to render tools."
Write-Host "Installer does not modify or remove any other Claude MCP server entries."
Remove-Item -LiteralPath $TempZip -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $TempDir -Recurse -Force -ErrorAction SilentlyContinue
