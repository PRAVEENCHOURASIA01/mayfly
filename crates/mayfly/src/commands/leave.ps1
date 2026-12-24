$ErrorActionPreference = 'Stop'
$Program = $env:MAYFLY_PROGRAM
$Folder = Split-Path -Parent $Program
Wait-Process -Id $env:MAYFLY_PROCESS -Timeout 60 -ErrorAction SilentlyContinue
for ($Try = 0; (Test-Path -LiteralPath $Program) -and $Try -lt 50; $Try++) {
    Remove-Item -LiteralPath $Program -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 100
}
if (Get-ChildItem -LiteralPath $Folder -Force) {
    exit
}
Remove-Item -LiteralPath $Folder
$Settings = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
$Old = [string]$Settings.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
$New = ($Old -split ';' | Where-Object { $_ -and $_ -ne $Folder }) -join ';'
if ($New -ne $Old) {
    $Settings.SetValue('Path', $New, 'ExpandString')
    [Environment]::SetEnvironmentVariable('MAYFLY_PROGRAM', $null, 'User')
}
