<#
.AUTHOR
    DontKwo

.SYNOPSIS
Diagnoses, installs, and updates developer CLIs and versions.
#>

[CmdletBinding()]
param(
    [switch]$Install,
    [switch]$Update,
    [string[]]$Tool = @(),
    [switch]$ExportJson,
    [string]$ExportPath = ""
)

$allTools = @(
    "git", "uv", "python", "pnpm", "npm", "cargo", "docker", "wsl", "grep", "nano"
)

function Find-GitUnixBinDir {
    $candidates = [System.Collections.Generic.List[string]]::new()
    $gitCmd = Get-Command git -ErrorAction SilentlyContinue
    if ($gitCmd -and -not [string]::IsNullOrWhiteSpace($gitCmd.Source)) {
        $dir = Split-Path -Parent $gitCmd.Source
        for ($i = 0; $i -lt 3; $i++) {
            if ([string]::IsNullOrWhiteSpace($dir)) { break }
            $candidates.Add((Join-Path $dir "usr\bin"))
            $dir = Split-Path -Parent $dir
        }
    }
    if (-not [string]::IsNullOrWhiteSpace($env:ProgramFiles)) {
        $candidates.Add((Join-Path $env:ProgramFiles "Git\usr\bin"))
    }
    $pf86 = ${env:ProgramFiles(x86)}
    if (-not [string]::IsNullOrWhiteSpace($pf86)) {
        $candidates.Add((Join-Path $pf86 "Git\usr\bin"))
    }
    if (-not [string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
        $candidates.Add((Join-Path $env:LOCALAPPDATA "Programs\Git\usr\bin"))
    }
    if (-not [string]::IsNullOrWhiteSpace($env:USERPROFILE)) {
        $candidates.Add((Join-Path $env:USERPROFILE "scoop\apps\git\current\usr\bin"))
    }
    if (-not [string]::IsNullOrWhiteSpace($env:ProgramData)) {
        $candidates.Add((Join-Path $env:ProgramData "scoop\apps\git\current\usr\bin"))
    }
    foreach ($cand in $candidates) {
        if ([string]::IsNullOrWhiteSpace($cand)) { continue }
        if ((Test-Path -LiteralPath (Join-Path $cand "rm.exe")) -and (Test-Path -LiteralPath (Join-Path $cand "grep.exe"))) {
            return $cand
        }
    }
    return $null
}

function Enable-GitUnixToolsPath {
    param([string]$PackageManager)
    $usrBin = Find-GitUnixBinDir
    if (-not $usrBin) {
        Install-SingleTool -ToolName "git" -PackageManager $PackageManager
        $machinePath = [Environment]::GetEnvironmentVariable("Path", [EnvironmentVariableTarget]::Machine)
        $userPathRefresh = [Environment]::GetEnvironmentVariable("Path", [EnvironmentVariableTarget]::User)
        $combined = @($machinePath, $userPathRefresh) | Where-Object { -not [string]::IsNullOrWhiteSpace($_) }
        if ($combined.Count -gt 0) {
            $env:PATH = ($combined -join ';')
        }
        $usrBin = Find-GitUnixBinDir
    }
    if (-not $usrBin) {
        Write-Warning "Could not locate Git for Windows usr\bin directory."
        return
    }
    $normBin = $usrBin.TrimEnd('\', '/')
    $currUserPath = [Environment]::GetEnvironmentVariable("Path", [EnvironmentVariableTarget]::User)
    $hasUser = $false
    foreach ($p in ($currUserPath -split ';')) {
        if ($p.Trim().TrimEnd('\', '/') -ieq $normBin) { $hasUser = $true; break }
    }
    if (-not $hasUser) {
        $nextUser = if ([string]::IsNullOrWhiteSpace($currUserPath)) { $usrBin } else { ($currUserPath.Trim().TrimEnd(';') + ";" + $usrBin) }
        [Environment]::SetEnvironmentVariable("Path", $nextUser, [EnvironmentVariableTarget]::User)
        Write-Host "[OK] Added $usrBin to User PATH." -ForegroundColor Green
    }
    $hasProc = $false
    foreach ($p in ($env:PATH -split ';')) {
        if ($p.Trim().TrimEnd('\', '/') -ieq $normBin) { $hasProc = $true; break }
    }
    if (-not $hasProc) {
        $env:PATH = if ([string]::IsNullOrWhiteSpace($env:PATH)) { $usrBin } else { ($env:PATH.TrimEnd(';') + ";" + $usrBin) }
    }
}

# Tool package mapping for package managers and self-updaters
$toolDefinitions = @{
    "git" = @{
        WingetId     = "Git.Git"
        ScoopApp     = "git"
        ChocoPackage = "git"
        UpdateCmd    = "winget upgrade --id Git.Git -e --accept-source-agreements --accept-package-agreements"
    }
    "uv" = @{
        WingetId     = "astral-sh.uv"
        ScoopApp     = "uv"
        ChocoPackage = "uv"
        SelfUpdate   = { uv self update }
        ManualUrl    = "https://docs.astral.sh/uv/getting-started/installation/"  # noqa: 26
    }
    "python" = @{
        WingetId     = "Python.Python.3.12"
        ScoopApp     = "python"
        ChocoPackage = "python"
    }
    "pnpm" = @{
        WingetId     = "pnpm.pnpm"
        ScoopApp     = "pnpm"
        ChocoPackage = "pnpm"
        SelfUpdate   = {
            if (Get-Command npm -ErrorAction SilentlyContinue) {
                & npm install -g pnpm
            } elseif (Get-Command corepack -ErrorAction SilentlyContinue) {
                & corepack prepare pnpm@latest --activate
            }
        }
    }
    "npm" = @{
        WingetId     = "OpenJS.NodeJS"
        ScoopApp     = "nodejs"
        ChocoPackage = "nodejs"
        SelfUpdate   = { & npm install -g npm@latest }
    }
    "cargo" = @{
        WingetId     = "Rustlang.Rustup"
        ScoopApp     = "rustup"
        ChocoPackage = "rustup.install"
        SelfUpdate   = {
            if (Get-Command rustup -ErrorAction SilentlyContinue) {
                & rustup update
            }
        }
    }
    "docker" = @{
        WingetId     = "Docker.DockerDesktop"
        ScoopApp     = "docker"
        ChocoPackage = "docker-desktop"
    }
    "wsl" = @{
        WingetId     = "Microsoft.WSL"
        InstallCmd   = "wsl --install --no-distribution"
        SelfUpdate   = { & wsl --update }
    }
    "grep" = @{
        WingetId      = "Git.Git"
        ScoopApp      = "git"
        ChocoPackage  = "git"
        CustomInstall = { param($pm) Enable-GitUnixToolsPath -PackageManager $pm }
    }
    "nano" = @{
        WingetId      = "Git.Git"
        ScoopApp      = "git"
        ChocoPackage  = "git"
        CustomInstall = { param($pm) Enable-GitUnixToolsPath -PackageManager $pm }
    }
}

function Get-AvailablePackageManager {
    if (Get-Command winget -ErrorAction SilentlyContinue) { return "winget" }
    if (Get-Command scoop -ErrorAction SilentlyContinue) { return "scoop" }
    if (Get-Command choco -ErrorAction SilentlyContinue) { return "choco" }
    return $null
}

function Install-SingleTool {
    param([string]$ToolName, [string]$PackageManager)
    Write-Host "[*] Installing $ToolName..." -ForegroundColor Cyan
    $def = $toolDefinitions[$ToolName]
    if (-not $def) {
        Write-Warning "Unknown tool: $ToolName"
        return
    }

    if ($def.ContainsKey("CustomInstall")) {
        & $def.CustomInstall $PackageManager
        return
    }

    if ($PackageManager -eq "winget" -and $def.ContainsKey("WingetId")) {
        $id = $def.WingetId
        & winget install --id $id -e --accept-source-agreements --accept-package-agreements
        return
    }

    if ($PackageManager -eq "scoop" -and $def.ContainsKey("ScoopApp")) {
        $app = $def.ScoopApp
        & scoop install $app
        return
    }

    if ($PackageManager -eq "choco" -and $def.ContainsKey("ChocoPackage")) {
        $pkg = $def.ChocoPackage
        & choco install $pkg -y
        return
    }

    if ($def.ContainsKey("InstallCmd")) {
        & ([scriptblock]::Create($def.InstallCmd))
        return
    }

    if ($def.ContainsKey("ManualUrl")) {
        Write-Warning "No supported package manager found (winget, scoop, choco). Install $ToolName manually from: $($def.ManualUrl)"
        return
    }

    Write-Warning "No supported package manager found (winget, scoop, choco) to install $ToolName."
}

function Update-SingleTool {
    param([string]$ToolName, [string]$PackageManager)
    Write-Host "[*] Updating $ToolName..." -ForegroundColor Cyan
    $def = $toolDefinitions[$ToolName]
    if (-not $def) {
        Write-Warning "Unknown tool: $ToolName"
        return
    }

    if ($def.ContainsKey("SelfUpdate")) {
        try {
            & $def.SelfUpdate
            return
        } catch {
            Write-Warning "Self-update failed for $ToolName : $_"
        }
    }

    if ($PackageManager -eq "winget" -and $def.ContainsKey("WingetId")) {
        $id = $def.WingetId
        & winget upgrade --id $id -e --accept-source-agreements --accept-package-agreements
        return
    }

    if ($PackageManager -eq "scoop" -and $def.ContainsKey("ScoopApp")) {
        $app = $def.ScoopApp
        & scoop update $app
        return
    }

    if ($PackageManager -eq "choco" -and $def.ContainsKey("ChocoPackage")) {
        $pkg = $def.ChocoPackage
        & choco upgrade $pkg -y
        return
    }

    Write-Warning "No updater available for $ToolName."
}

# Determine which tools to target
$targetTools = if ($Tool.Count -gt 0) {
    $Tool | ForEach-Object { $_.ToLower() }
} else {
    $allTools
}

$pm = Get-AvailablePackageManager

# Perform actions if requested
if ($Install) {
    foreach ($t in $targetTools) {
        $cmd = Get-Command $t -ErrorAction SilentlyContinue
        if (-not $cmd) {
            Install-SingleTool -ToolName $t -PackageManager $pm
        } else {
            Write-Host "[OK] $t is already installed." -ForegroundColor Green
        }
    }
}

if ($Update) {
    foreach ($t in $targetTools) {
        $cmd = Get-Command $t -ErrorAction SilentlyContinue
        if ($cmd) {
            Update-SingleTool -ToolName $t -PackageManager $pm
        } else {
            Write-Warning "$t is not installed. Use -Install to install it."
        }
    }
}

# Always output current diagnostics
$results = foreach ($toolName in $allTools) {
    # Check if tool is available in PATH
    $command = Get-Command $toolName -ErrorAction SilentlyContinue

    if ($command) {
        $status = "Installed"
        try {
            # Execute and extract first line of version
            $output = (& $toolName --version 2>&1 | Out-String).Replace("`0", "")
            $version = ($output.Trim() -split '\r?\n')[0].Trim()
        } catch {
            $version = "Unknown"
        }
    } else {
        $status = "Missing"
        $version = "N/A"
    }

    [PSCustomObject]@{
        Tool    = $toolName
        Status  = $status
        Version = $version
    }
}

# Output structured JSON or aligned human-readable table
if ($ExportJson) {
    $payloadJson = ([PSCustomObject]@{ Tools = @($results) } | ConvertTo-Json -Depth 4)
    if (-not [string]::IsNullOrWhiteSpace($ExportPath)) {
        [System.IO.File]::WriteAllText($ExportPath, $payloadJson, (New-Object System.Text.UTF8Encoding($false)))
    } else {
        Write-Output $payloadJson
    }
} else {
    $results | Format-Table -AutoSize
}
