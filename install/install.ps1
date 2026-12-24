#requires -version 5.1
[CmdletBinding()]
param(
    [switch]$DryRun,
    [switch]$Yes,
    [switch]$NoImages,
    [string]$Folder = (Join-Path $env:LOCALAPPDATA 'Programs\Mayfly'),
    [switch]$Help
)

& {
    Set-StrictMode -Version 2.0
    $ErrorActionPreference = 'Stop'

    $Releases = '@RELEASES@'
    $Key = '@KEY@'
    $Protocols = '@PROTOCOLS@'
    $OldestQemu = 8
    $Target = 'x86_64-pc-windows-msvc'
    $Usage = @(
        'Installs Mayfly for this user. Not independently audited.',
        '',
        '  -DryRun          Show every step. Download and change nothing',
        '  -Yes             Do not ask before each step',
        '  -Folder <path>   Where to put the program. Default: %LOCALAPPDATA%\Programs\Mayfly',
        '  -NoImages        Do not download the system images now',
        '',
        'It checks the signature of the release before it uses anything from it.',
        'Remove everything again with: mayfly uninstall'
    ) -join "`n"

    function Stop-Install([string]$Reason) {
        throw "install.ps1: $Reason"
    }

    function Confirm-Step([string]$Question) {
        if ($DryRun) {
            Write-Host '  Dry run: not done.'
            return $false
        }
        if ($Yes) {
            return $true
        }
        return (Read-Host "  $Question [y/N]") -match '^(y|yes)$'
    }

    function Invoke-Program([string]$Path, [string[]]$Words) {
        $ErrorActionPreference = 'Continue'
        & $Path @Words
        if ($LASTEXITCODE -ne 0) {
            Stop-Install "$Path failed with exit code $LASTEXITCODE"
        }
    }

    function Get-Tool([string]$Name) {
        $Path = Join-Path $env:SystemRoot "System32\$Name"
        if (-not (Test-Path -LiteralPath $Path)) {
            Stop-Install "$Path is needed and was not found"
        }
        return $Path
    }

    function Get-QemuVersion {
        $Path = Join-Path $env:ProgramFiles 'qemu\qemu-system-x86_64.exe'
        if (-not (Test-Path -LiteralPath $Path)) {
            return 0
        }
        $First = @(& $Path --version)[0]
        if ($First -match '^QEMU emulator version (\d+)\.') {
            return [int]$Matches[1]
        }
        return 0
    }

    function Install-Qemu {
        $Found = Get-QemuVersion
        if ($Found -ge $OldestQemu) {
            Write-Host "QEMU: version $Found is installed."
            return
        }
        Write-Host "QEMU: Mayfly needs version $OldestQemu or newer. This installs it. Windows will ask for administrator rights:"
        Write-Host '    winget install --exact --id SoftwareFreedomConservancy.QEMU'
        if (-not (Confirm-Step 'Run that now?')) {
            if (-not $DryRun) {
                Stop-Install 'QEMU is needed. Install it, then run this again'
            }
            return
        }
        if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
            Stop-Install 'winget was not found. Install QEMU from https://www.qemu.org/download/#windows, then run this again'
        }
        Invoke-Program 'winget' @('install', '--exact', '--id', 'SoftwareFreedomConservancy.QEMU', '--accept-package-agreements', '--accept-source-agreements')
        $Found = Get-QemuVersion
        if ($Found -lt $OldestQemu) {
            Stop-Install "winget installed QEMU $Found, and Mayfly needs $OldestQemu or newer"
        }
        Write-Host "QEMU: version $Found is installed."
    }

    function Enable-Virtualization {
        if (Test-Path -LiteralPath (Join-Path $env:SystemRoot 'System32\WinHvPlatform.dll')) {
            Write-Host 'Virtualization: Windows Hypervisor Platform is installed.'
            return
        }
        $Command = 'Enable-WindowsOptionalFeature -Online -All -NoRestart -FeatureName HypervisorPlatform'
        Write-Host 'Virtualization: Windows Hypervisor Platform is off. This turns it on. Windows will ask for administrator rights:'
        Write-Host "    $Command"
        if (Confirm-Step 'Run that now?') {
            $Process = Start-Process powershell -Verb RunAs -Wait -PassThru -ArgumentList '-NoProfile', '-Command', $Command
            if ($Process.ExitCode -ne 0) {
                Stop-Install "Windows Hypervisor Platform could not be turned on: exit code $($Process.ExitCode)"
            }
            Write-Host 'Virtualization: restart Windows before you start a session.'
        }
    }

    function Get-File([string]$Address, [string]$Path, [int]$Limit) {
        Invoke-Program $Curl @('--disable', '--fail', '--silent', '--show-error', '--location', '--max-redirs', '5', '--tlsv1.2',
            '--proto', $Protocols, '--proto-redir', $Protocols, '--connect-timeout', '60', '--retry', '3', '--retry-delay', '1', '--retry-all-errors',
            '--max-filesize', "$Limit", '--user-agent', 'mayfly', '--output', $Path, $Address)
    }

    function Get-Release {
        $Manifest = Join-Path $Work 'manifest.json'
        $Signers = Join-Path $Work 'signers'
        Get-File "$Releases/latest/download/x86-64-manifest.json" $Manifest 65536
        Get-File "$Releases/latest/download/x86-64-manifest.json.sig" "$Manifest.sig" 65536
        [IO.File]::WriteAllText($Signers, "mayfly-release $Key`n")
        $Check = @{
            FilePath = $KeyTool
            ArgumentList = "-Y verify -f `"$Signers`" -I mayfly-release -n mayfly-release -s `"$Manifest.sig`""
            RedirectStandardInput = $Manifest
            RedirectStandardOutput = Join-Path $Work 'answer'
            RedirectStandardError = Join-Path $Work 'problem'
            NoNewWindow = $true
            Wait = $true
            PassThru = $true
        }
        $Process = Start-Process @Check
        if ($Process.ExitCode -ne 0) {
            Stop-Install "the release is not signed with Mayfly's key. Nothing was installed"
        }
        $Facts = [IO.File]::ReadAllText($Manifest) | ConvertFrom-Json
        $History = Join-Path $Data 'history'
        if (Test-Path -LiteralPath $History) {
            $Newest = [uint64][IO.File]::ReadAllText($History).Trim()
            if ([uint64]$Facts.serial -lt $Newest) {
                Stop-Install "the release on offer ($($Facts.serial)) is older than one this computer has used ($Newest). Nothing was installed"
            }
        }
        $Entry = $Facts.programs.PSObject.Properties[$Target]
        if ($null -eq $Entry) {
            Stop-Install "this release has no program for $Target"
        }
        $Total = 0
        foreach ($Machine in $Facts.machines.PSObject.Properties.Value) {
            $Total += $Machine.kernel.size + $Machine.initrd.size + $Machine.image.size
        }
        Write-Host "Release: $($Facts.version), signed with Mayfly's key."
        return @{ Version = $Facts.version; Hash = $Entry.Value.sha256; Size = $Entry.Value.size; Megabytes = [Math]::Floor($Total / 1000000) }
    }

    function Get-Receipt {
        if (Test-Path -LiteralPath $Receipt) {
            return @(Get-Content -LiteralPath $Receipt -Encoding UTF8)
        }
        return @()
    }

    function Install-Program {
        Write-Host "Program: $Program"
        if ($DryRun) {
            Write-Host "  Dry run: the signed release would be downloaded from $Releases, checked, and put there."
            return
        }
        $Exists = Test-Path -LiteralPath $Program
        if ($Exists -and (Get-Receipt) -notcontains $Program) {
            if (-not (Confirm-Step 'Another program is there. Replace it?')) {
                Stop-Install 'nothing was installed'
            }
        }
        New-Item -ItemType Directory -Force -Path $Data, $Folder | Out-Null
        if ($Exists -and (Get-FileHash -LiteralPath $Program -Algorithm SHA256).Hash -eq $Release.Hash) {
            Write-Host "  Version $($Release.Version) is there already."
        } else {
            $Draft = Join-Path $Folder 'mayfly.new.exe'
            Get-File "$Releases/download/v$($Release.Version)/x86-64-mayfly-$Target.exe" (Join-Path $Work 'mayfly.exe') $Release.Size
            if ((Get-FileHash -LiteralPath (Join-Path $Work 'mayfly.exe') -Algorithm SHA256).Hash -ne $Release.Hash) {
                Stop-Install 'the program does not match the signed release. Nothing was installed'
            }
            Copy-Item -LiteralPath (Join-Path $Work 'mayfly.exe') -Destination $Draft -Force
            Move-Item -LiteralPath $Draft -Destination $Program -Force
            Write-Host "  Version $($Release.Version) is installed."
        }
        if ((Get-Receipt) -notcontains $Program) {
            [IO.File]::AppendAllText($Receipt, "$Program`n")
        }
    }

    function Add-ToPath {
        $Settings = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
        $Current = [string]$Settings.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
        if (($Current -split ';') -contains $Folder) {
            return
        }
        Write-Host "PATH: this adds $Folder to your own PATH, so that you can type mayfly."
        if (Confirm-Step 'Do that now?') {
            $New = if (-not $Current) { $Folder } elseif ($Current.EndsWith(';')) { "$Current$Folder;" } else { "$Current;$Folder" }
            $Settings.SetValue('Path', $New, 'ExpandString')
            [Environment]::SetEnvironmentVariable('MAYFLY_PROGRAM', $null, 'User')
            $env:Path = "$env:Path;$Folder"
        }
    }

    function Install-Images {
        if (Test-Path -LiteralPath (Join-Path $Data 'images\manifest.json')) {
            Write-Host 'System images: installed. "mayfly update" fetches newer ones through the Tor network.'
            return
        }
        $Size = if ($DryRun) { '' } else { "$($Release.Megabytes) MB. " }
        Write-Host "System images: ${Size}This first download does not use the Tor network, so your network can see it."
        if (Confirm-Step 'Download them now?') {
            Invoke-Program $Program @('update', '--direct')
        } elseif (-not $DryRun) {
            Write-Host '  Later: mayfly update --direct'
        }
    }

    if ($Help) {
        Write-Host $Usage
        return
    }
    if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
        Stop-Install 'Mayfly needs 64-bit Windows on an Intel or AMD processor'
    }
    if (-not [IO.Path]::IsPathRooted($Folder)) {
        Stop-Install '-Folder needs a full path'
    }
    $Curl = Get-Tool 'curl.exe'
    $KeyTool = Get-Tool 'OpenSSH\ssh-keygen.exe'
    $Data = if ($env:MAYFLY_HOME) { $env:MAYFLY_HOME } else { Join-Path $env:LOCALAPPDATA 'mayfly' }
    $Receipt = Join-Path $Data 'receipt'
    $Program = Join-Path $Folder 'mayfly.exe'
    $Work = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
    New-Item -ItemType Directory -Path $Work | Out-Null
    try {
        if (-not $DryRun) {
            $Release = Get-Release
        }
        Install-Qemu
        Enable-Virtualization
        Install-Program
        Add-ToPath
        if (-not $NoImages) {
            Install-Images
        }
        if ($DryRun) {
            Write-Host 'Dry run: nothing was changed.'
        } else {
            Write-Host 'Done. Open a new terminal and start with: mayfly doctor'
        }
    } finally {
        Remove-Item -Recurse -Force -LiteralPath $Work
    }
}
