# Install this build as the current user's .relic file opener.
[CmdletBinding()]
param([string]$Executable = (Join-Path $PSScriptRoot 'target\debug\relic-opener.exe'))

$ErrorActionPreference = 'Stop'
# Use the utility module shipped with the running PowerShell edition.
Import-Module (Join-Path $PSHOME 'Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1') -ErrorAction Stop
$source = (Get-Item -LiteralPath $Executable).FullName
$installDirectory = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs\Relic'
$installed = Join-Path $installDirectory 'Relic.exe'
$programId = 'Relic.Package'
$classes = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Software\Classes')

function Set-ClassValue([string]$Subkey, [string]$Name, [string]$Value) {
    $key = $classes.CreateSubKey($Subkey)
    try { $key.SetValue($Name, $Value, [Microsoft.Win32.RegistryValueKind]::String) }
    finally { $key.Dispose() }
}

try {
    [IO.Directory]::CreateDirectory($installDirectory) | Out-Null
    if (!(Test-Path -LiteralPath $installed) -or
        (Get-FileHash -LiteralPath $source).Hash -ne (Get-FileHash -LiteralPath $installed).Hash) {
        Copy-Item -LiteralPath $source -Destination $installed -Force
    }
    Set-ClassValue $programId '' 'Relic application'
    Set-ClassValue "$programId\DefaultIcon" '' ('"{0}",0' -f $installed)
    Set-ClassValue "$programId\shell\open\command" '' ('"{0}" "%1"' -f $installed)
    Set-ClassValue '.relic\OpenWithProgids' $programId ''
    $old = [Microsoft.Win32.Registry]::GetValue('HKEY_CLASSES_ROOT\.relic', '', $null)
    if (!$old -or $old -eq $programId) {
        Set-ClassValue '.relic' '' $programId
    } else {
        Write-Output "Existing handler preserved. Choose Open with > Relic for .relic files."
    }
} finally {
    $classes.Dispose()
}

Add-Type -Namespace RelicSetup -Name Shell -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("shell32.dll")]
public static extern void SHChangeNotify(int eventId, uint flags, System.IntPtr item1, System.IntPtr item2);
'@
[RelicSetup.Shell]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
Write-Output "Installed $installed"
