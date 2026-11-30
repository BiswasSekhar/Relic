# Exercise the native file picker and live summary feed in the release host.
param([string]$Executable = (Join-Path $PSScriptRoot '../host/target/release/relic-opener.exe'))

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -Name Menus -Namespace RelicSummaryTest -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern System.IntPtr GetMenu(System.IntPtr window);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern uint GetMenuItemID(System.IntPtr menu, int position);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr window, uint msg, System.UIntPtr wparam, System.IntPtr lparam);
[System.Runtime.InteropServices.DllImport("user32.dll", CharSet=System.Runtime.InteropServices.CharSet.Unicode)] public static extern System.IntPtr SendMessage(System.IntPtr window, uint msg, System.UIntPtr wparam, string text);
'@

function Wait-For($Check, $Message) {
    $limit = [DateTime]::UtcNow.AddSeconds(16)
    do {
        $result = & $Check
        if ($result) { return $result }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $limit)
    throw $Message
}

function Find-Element($Root, $Property, $Value) {
    $condition = [System.Windows.Automation.PropertyCondition]::new($Property, $Value)
    $Root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
}

function Wait-Text($Process, $Value) {
    [void](Wait-For {
        $Process.Refresh()
        if ($Process.HasExited) { throw 'The dashboard closed unexpectedly.' }
        if ($Process.MainWindowHandle -ne 0) {
            $root = [System.Windows.Automation.AutomationElement]::FromHandle($Process.MainWindowHandle)
            Find-Element $root ([System.Windows.Automation.AutomationElement]::NameProperty) $Value
        }
    } "Missing dashboard text: $Value")
}

function Invoke-Menu($Process, $Position) {
    $menu = [RelicSummaryTest.Menus]::GetMenu($Process.MainWindowHandle)
    $command = [RelicSummaryTest.Menus]::GetMenuItemID($menu, $Position)
    if ($command -eq [UInt32]::MaxValue -or ![RelicSummaryTest.Menus]::PostMessage($Process.MainWindowHandle, 0x111, [UIntPtr]$command, [IntPtr]::Zero)) {
        throw 'Unable to invoke the native menu.'
    }
}

$Executable = (Resolve-Path -LiteralPath $Executable).Path
$root = Split-Path -Parent $PSScriptRoot
$id = 'brief-test-' + [guid]::NewGuid().ToString('N').Substring(0, 8)
$package = Join-Path ([IO.Path]::GetTempPath()) "$id.relic"
$report = Join-Path ([IO.Path]::GetTempPath()) "$id.json"
$grantDir = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) "Relic\Apps\app-$id"
$process = $null
$grant = $null
if (Test-Path -LiteralPath $grantDir) { throw 'Test app ID already exists.' }
try {
    python -B (Join-Path $root 'skills/relic/scripts/pack.py') (Join-Path $root 'examples/team-brief/web') $package --id $id --name 'Team Brief' --summary-feed
    if ($LASTEXITCODE -ne 0) { throw 'Could not build the dashboard.' }
    $digest = (Get-FileHash -LiteralPath $package).Hash.ToLowerInvariant()
    $grant = Join-Path $grantDir "$digest.summary.json"
    Copy-Item -LiteralPath (Join-Path $root 'examples/team-brief/sample-summary.json') -Destination $report
    $sample = Get-Content -Raw -LiteralPath $report | ConvertFrom-Json

    $process = Start-Process -FilePath $Executable -ArgumentList ('"' + $package + '"') -PassThru
    Wait-Text $process 'Waiting for a summary file'
    Invoke-Menu $process 1
    $desktop = [System.Windows.Automation.AutomationElement]::RootElement
    $dialog = Wait-For {
        $match = Find-Element $desktop ([System.Windows.Automation.AutomationElement]::NameProperty) 'Choose a summary JSON file to share with this app'
        if ($match -and $match.Current.ProcessId -eq $process.Id) { $match }
    } 'File picker did not open.'
    $controls = $dialog.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    $edit = $controls | Where-Object { $_.Current.AutomationId -eq '1148' -and $_.Current.ClassName -eq 'Edit' } | Select-Object -First 1
    if (!$edit) { throw 'File picker has no filename input.' }
    [void][RelicSummaryTest.Menus]::SendMessage([IntPtr]$edit.Current.NativeWindowHandle, 0xC, [UIntPtr]::Zero, $report)
    $open = Find-Element $dialog ([System.Windows.Automation.AutomationElement]::AutomationIdProperty) '1'
    if (!$open -or ![RelicSummaryTest.Menus]::PostMessage([IntPtr]$dialog.Current.NativeWindowHandle, 0x111, [UIntPtr]1, [IntPtr]$open.Current.NativeWindowHandle)) {
        throw 'Unable to open the summary in the native picker.'
    }
    [void](Wait-For { Test-Path -LiteralPath $grant } 'The native picker did not save the selection.')
    Wait-Text $process 'Connected to summary file'
    Wait-Text $process 'Release checklist updated'

    $sample.summary = 'The second report appeared without restarting.'
    [IO.File]::WriteAllText($report, ($sample | ConvertTo-Json -Depth 5))
    Wait-Text $process $sample.summary
    [IO.File]::WriteAllText($report, '{')
    Wait-Text $process "Summary file unavailable $([char]183) showing last update"
    Wait-Text $process $sample.summary
    [IO.File]::WriteAllText($report, ($sample | ConvertTo-Json -Depth 5))

    [void]$process.CloseMainWindow()
    if (!$process.WaitForExit(6000)) { throw 'Dashboard would not close.' }
    $process = Start-Process -FilePath $Executable -ArgumentList ('"' + $package + '"') -PassThru
    Wait-Text $process $sample.summary
    Invoke-Menu $process 2
    Wait-Text $process 'Waiting for a summary file'
    if (Test-Path -LiteralPath $grant) { throw 'The grant was not removed.' }
    'Passed native selection, automatic refresh, invalid-file recovery, relaunch, and disconnect.'
} finally {
    if ($process -and !$process.HasExited) {
        [void]$process.CloseMainWindow()
        if (!$process.WaitForExit(2000)) { $process.Kill() }
    }
    if ($grant -and (Test-Path -LiteralPath $grant)) { Remove-Item -LiteralPath $grant }
    if (Test-Path -LiteralPath $grantDir) { [IO.Directory]::Delete($grantDir) }
    foreach ($file in $package, $report) {
        if (Test-Path -LiteralPath $file) { Remove-Item -LiteralPath $file }
    }
}
