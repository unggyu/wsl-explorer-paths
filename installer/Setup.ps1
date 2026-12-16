[CmdletBinding(DefaultParameterSetName = 'Install')]
param(
    [Parameter(ParameterSetName = 'Install')]
    [ValidateNotNullOrEmpty()]
    [string]$Distribution,

    [Parameter(Mandatory, ParameterSetName = 'Uninstall')]
    [switch]$Uninstall
)

$ErrorActionPreference = 'Stop'
$directory = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'WslExplorerPaths'
$program = Join-Path $directory 'WslExplorerPaths.exe'
$startup = Join-Path ([Environment]::GetFolderPath('Startup')) 'WSL Explorer Paths.lnk'
$arguments = ''

if (!$Uninstall) {
    $source = Join-Path $PSScriptRoot 'wsl-explorer-paths.exe'
    if (!(Test-Path -LiteralPath $source -PathType Leaf)) {
        throw 'Extract the full release ZIP before running the installer.'
    }

    $registry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Lxss'
    if (!(Test-Path -LiteralPath $registry)) {
        throw 'Install and initialize a WSL distribution before running the installer.'
    }

    if ($Distribution) {
        $match = Get-ChildItem -LiteralPath $registry | Get-ItemProperty |
            Where-Object { $_.DistributionName -eq $Distribution } | Select-Object -First 1
        if (!$match -or $match.DistributionName -match '[\x00-\x1f"\\/]') {
            throw "WSL distribution '$Distribution' was not found or its name cannot be used."
        }
        $arguments = '--distro "' + $match.DistributionName + '"'
    } else {
        $default = (Get-ItemProperty -LiteralPath $registry).DefaultDistribution
        if (!$default -or !(Test-Path -LiteralPath (Join-Path $registry $default))) {
            throw 'No default WSL distribution found. Run wsl.exe --set-default first.'
        }
    }
}

Get-Process -Name WslExplorerPaths -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -eq $program } | ForEach-Object {
        Stop-Process -InputObject $_
        $_.WaitForExit()
    }

if ($Uninstall) {
    foreach ($file in $startup, $program) {
        if (Test-Path -LiteralPath $file -PathType Leaf) {
            Remove-Item -LiteralPath $file
        }
    }
    if ((Test-Path -LiteralPath $directory -PathType Container) -and
        !(Get-ChildItem -LiteralPath $directory -Force)) {
        Remove-Item -LiteralPath $directory
    }
    Write-Host 'WSL Explorer Paths was removed.'
    return
}

New-Item -Path $directory -ItemType Directory -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $program -Force
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($startup)
$shortcut.TargetPath = $program
$shortcut.Arguments = $arguments
$shortcut.WorkingDirectory = $directory
$shortcut.Description = 'Open Linux paths from the File Explorer address bar'
$shortcut.Save()

Start-Process -FilePath $startup
Write-Host 'WSL Explorer Paths was installed and registered to start when you sign in.'
