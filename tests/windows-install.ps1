# Exercise a first install of the packaged Inkplate example using the registered host.
param (
    [string]$PackagePath = (Join-Path $PSScriptRoot '../inkplate.relic'),
    [string]$ShortcutName = 'Inkplate.lnk'
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -Name Menu -Namespace RelicTest -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern System.IntPtr GetMenu(System.IntPtr window);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern uint GetMenuItemID(System.IntPtr menu, int index);
[System.Runtime.InteropServices.DllImport("user32.dll", CharSet=System.Runtime.InteropServices.CharSet.Unicode)] public static extern int GetMenuString(System.IntPtr menu,uint index,System.Text.StringBuilder text,int max,uint flags);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr window,uint message,System.UIntPtr wparam,System.IntPtr lparam);
'@
function Wait-For($Test, $Message) {
    $limit = [DateTime]::UtcNow.AddSeconds(20)
    do {
        $result = & $Test
        if ($result) { return $result }
        Start-Sleep -Milliseconds 20
    } while ([DateTime]::UtcNow -lt $limit)
    throw $Message
}
function Menu-Label($Menu) {
    $label = [Text.StringBuilder]::new(100)
    [void][RelicTest.Menu]::GetMenuString($Menu,0,$label,100,1024)
    return $label.ToString()
}
$source = (Resolve-Path -LiteralPath $PackagePath).Path
$linkPath = Join-Path (Join-Path ([Environment]::GetFolderPath('Programs')) 'Relic Apps') $ShortcutName
if (Test-Path -LiteralPath $linkPath) { throw 'Inkplate is already installed. Use a clean test account to measure a first installation.' }
$preview = Start-Process -FilePath $source -PassThru
try {
    $menu = Wait-For {
        $preview.Refresh()
        if ($preview.HasExited) { throw 'Preview exited.' }
        $handle = [RelicTest.Menu]::GetMenu($preview.MainWindowHandle)
        if ($handle -ne [IntPtr]::Zero -and (Menu-Label $handle) -eq 'Install as app') { $handle }
    } 'Missing native Install as app command.'
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $id = [RelicTest.Menu]::GetMenuItemID($menu, 0)
    if (![RelicTest.Menu]::PostMessage($preview.MainWindowHandle, 0x111, [UIntPtr]$id, [IntPtr]::Zero)) { throw 'Install command failed.' }
    [void](Wait-For { (Menu-Label $menu) -eq 'Installed in Start' } 'Host did not report a completed installation.')
    $timer.Stop()
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut($linkPath)
    if ($link.Arguments -cnotmatch '^--run ([a-z][a-z0-9-]*)$') { throw 'Shortcut does not launch an installed app by ID.' }
    $versions = Join-Path (Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Relic\Apps') "app-$($Matches[1])"
    $record = Get-Content -LiteralPath (Join-Path $versions 'app.json') -Raw | ConvertFrom-Json
    $copy = Join-Path $versions "$($record.current).relic"
    if ($copy -eq $source -or (Get-FileHash -LiteralPath $copy).Hash -ne (Get-FileHash -LiteralPath $source).Hash) {
        throw 'The installed app is not an independent, byte-identical package.'
    }
    $launch = [Diagnostics.Stopwatch]::StartNew()
    $app = Start-Process -FilePath $linkPath -PassThru
    [void](Wait-For {
        $app.Refresh()
        if ($app.HasExited) { throw 'Installed app exited.' }
        if ($app.MainWindowHandle -ne 0) {
            $window = [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
            $condition = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, 'Import image')
            $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
        }
    } 'Installed editor did not render.')
    $launch.Stop()
    Write-Output "PackageBytes=$((Get-Item -LiteralPath $source).Length) InstallMs=$($timer.ElapsedMilliseconds) LaunchToEditorMs=$($launch.ElapsedMilliseconds) Shortcut=$linkPath"
    [void]$app.CloseMainWindow()
} finally {
    if (!$preview.HasExited) { [void]$preview.CloseMainWindow() }
}
