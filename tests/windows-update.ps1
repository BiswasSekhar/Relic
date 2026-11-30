# Check in the real host that an installed app keeps its saved data across updates.
# Installs two throwaway apps for the current user and removes them afterwards.
param (
    [string]$Executable = (Join-Path $PSScriptRoot '../host/target/release/relic-opener.exe'),
    # An earlier host build, used to create a genuine old-style install to migrate.
    [string]$LegacyExecutable,
    [string]$WorkDirectory = [IO.Path]::GetTempPath()
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -Name Window -Namespace RelicUpdateTest -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll", CharSet=System.Runtime.InteropServices.CharSet.Unicode)] public static extern System.IntPtr FindWindow(string className, string title);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr window, out uint processId);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr window, uint message, System.UIntPtr wparam, System.IntPtr lparam);
'@

$Executable = (Resolve-Path -LiteralPath $Executable).Path
$pack = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../skills/relic/scripts/pack.py')).Path
$run = [guid]::NewGuid().ToString('N').Substring(0, 8)
$work = Join-Path $WorkDirectory "relic-update-$run"
$ids = @("e2e-update-$run", "e2e-legacy-$run")
$apps = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Relic\Apps'
$shortcuts = Join-Path ([Environment]::GetFolderPath('Programs')) 'Relic Apps'
$started = [Collections.Generic.List[Diagnostics.Process]]::new()
# Keep the test's browser storage away from the profile that real apps use.
$previousProfile = $env:WEBVIEW2_USER_DATA_FOLDER
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $work 'webview'

function Wait-For($Test, $Message) {
    $limit = [DateTime]::UtcNow.AddSeconds(30)
    do {
        $result = & $Test
        if ($result) { return $result }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $limit)
    throw $Message
}
function Assert-Equal($Actual, $Expected, $What) {
    if ($Actual -cne $Expected) { throw "$What. Expected '$Expected', got '$Actual'." }
    Write-Output "ok  ${What}: $Actual"
}
function Shortcut-Path($Id) {
    Join-Path $shortcuts ($Id.Substring(0, 1).ToUpperInvariant() + $Id.Substring(1) + '.lnk')
}
function Digest($Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }
function Record($Id) {
    Get-Content -LiteralPath (Join-Path $apps "app-$Id\app.json") -Raw | ConvertFrom-Json
}

# Build A saves "first" and counts its own runs. Build B saves "second". Every build
# reports all three, so an unchanged count after an update shows that no old page ran.
# -CachingWorker adds a service worker that serves this build's page from its cache.
function New-Build($Id, $Build, [switch]$CachingWorker) {
    $source = Join-Path $work "$Id-$Build"
    [void](New-Item -ItemType Directory -Force $source)
    $register = ''
    if ($CachingWorker) {
        $register = 'navigator.serviceWorker.register("sw.js").catch(() => {});'
        $worker = @'
self.addEventListener("install", event => event.waitUntil(
    caches.open("app").then(cache => cache.add("index.html")).then(() => self.skipWaiting())));
self.addEventListener("activate", event => event.waitUntil(self.clients.claim()));
self.addEventListener("fetch", event => event.respondWith(
    caches.match(event.request).then(hit => hit || fetch(event.request))));
'@
        Set-Content -LiteralPath (Join-Path $source 'sw.js') -Value $worker -Encoding ascii
    }
    $page = @"
<!doctype html><meta charset="utf-8"><title>probe</title><h1 id="out">starting</h1>
<script>
if ("$Build" === "A") {
    localStorage.setItem("first", "from-A");
    localStorage.setItem("runs", 1 + Number(localStorage.getItem("runs")));
}
if ("$Build" === "B") localStorage.setItem("second", "from-B");
document.getElementById("out").textContent = "build=$Build first=" +
    (localStorage.getItem("first") || "none") + " second=" + (localStorage.getItem("second") || "none") +
    " runs=" + Number(localStorage.getItem("runs"));
$register
</script>
"@
    Set-Content -LiteralPath (Join-Path $source 'index.html') -Value $page -Encoding ascii
    $package = Join-Path $work "$Id-$Build.relic"
    python $pack $source $package --id $Id --name "Relic update test" | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Packaging build $Build failed." }
    return $package
}

function Read-App($FilePath, $Arguments, $Build) {
    $options = @{ FilePath = $FilePath; PassThru = $true }
    if ($Arguments) { $options.ArgumentList = $Arguments }
    $process = Start-Process @options
    $started.Add($process)
    $text = Wait-For {
        $process.Refresh()
        if ($process.HasExited) { throw "Build $Build exited before it rendered." }
        if ($process.MainWindowHandle -ne 0) {
            $window = [System.Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
            $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) |
                ForEach-Object { $_.Current.Name } |
                Where-Object { $_ -like "build=$Build *" } |
                Select-Object -First 1
        }
    } "Build $Build did not render."
    # Give the browser a moment to commit storage before closing the window.
    Start-Sleep -Seconds 2
    [void]$process.CloseMainWindow()
    if (!$process.WaitForExit(15000)) { throw "Build $Build did not close." }
    Start-Sleep -Seconds 2
    return $text
}

# Answer is 6 (Yes) or 7 (No). Omit it when no confirmation should appear.
function Install-Build($Package, $Answer, $HostPath = $Executable) {
    $process = Start-Process -FilePath $HostPath -ArgumentList '--install', "`"$Package`"" -PassThru
    $started.Add($process)
    $null = $process.Handle
    if ($Answer) {
        $dialog = Wait-For {
            $window = [RelicUpdateTest.Window]::FindWindow('#32770', 'Update installed app?')
            $owner = [uint32]0
            [void][RelicUpdateTest.Window]::GetWindowThreadProcessId($window, [ref]$owner)
            if ($owner -eq $process.Id) { $window }
        } 'The host did not ask before replacing the installed build.'
        Start-Sleep -Milliseconds 300
        [void][RelicUpdateTest.Window]::PostMessage($dialog, 0x111, [UIntPtr][uint32]$Answer, [IntPtr]::Zero)
    }
    if (!$process.WaitForExit(20000)) { throw 'Installation did not finish. Check for an open dialog.' }
    if ($process.ExitCode -ne 0) { throw "Installation exited with $($process.ExitCode)." }
}

try {
    [void](New-Item -ItemType Directory -Force $work)

    $id = $ids[0]
    $a = New-Build $id 'A' -CachingWorker
    $b = New-Build $id 'B'
    $c = New-Build $id 'C'
    $link = Shortcut-Path $id

    Assert-Equal (Read-App $Executable "`"$a`"" 'A') 'build=A first=from-A second=none runs=1' 'preview before install'
    Install-Build $a
    $origin = (Record $id).origin
    Assert-Equal $origin "relic-$((Digest $a).Substring(0, 32))" 'first install keeps the preview origin'
    Assert-Equal (Read-App $link $null 'A') 'build=A first=from-A second=none runs=2' 'installed app launches by ID'

    Install-Build $b 6
    Assert-Equal (Record $id).current (Digest $b) 'update selects the new build'
    Assert-Equal (Record $id).origin $origin 'update keeps the origin'
    Assert-Equal (Read-App $link $null 'B') 'build=B first=from-A second=from-B runs=2' 'updated app sees saved data'

    Assert-Equal (Read-App $Executable "`"$c`"" 'C') 'build=C first=none second=none runs=0' 'uninstalled build is isolated'
    Assert-Equal (Read-App $Executable "`"$a`"" 'A') 'build=A first=from-A second=none runs=1' 'replaced first build cannot see new data'

    Install-Build $c 7
    Assert-Equal (Record $id).current (Digest $b) 'declined update keeps the build'
    Assert-Equal (Read-App $link $null 'B') 'build=B first=from-A second=from-B runs=2' 'declined update keeps the app working'

    $id = $ids[1]
    $a = New-Build $id 'A' -CachingWorker
    $b = New-Build $id 'B'
    $link = Shortcut-Path $id
    if ($LegacyExecutable) {
        Install-Build $a $null (Resolve-Path -LiteralPath $LegacyExecutable).Path
    } else {
        $versions = Join-Path $apps "app-$id"
        [void](New-Item -ItemType Directory -Force $versions)
        [void](New-Item -ItemType Directory -Force $shortcuts)
        $stored = Join-Path $versions "$(Digest $a).relic"
        Copy-Item -LiteralPath $a -Destination $stored
        $old = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
        $old.TargetPath = $Executable
        $old.Arguments = "`"$stored`""
        $old.Save()
    }
    # Launch twice so that a worker, if the old host allows one, controls the page.
    Assert-Equal (Read-App $link $null 'A') 'build=A first=from-A second=none runs=1' 'old-style install runs'
    Assert-Equal (Read-App $link $null 'A') 'build=A first=from-A second=none runs=2' 'old-style install relaunches'
    Install-Build $b 6
    Assert-Equal (Read-App $link $null 'B') 'build=B first=from-A second=from-B runs=2' 'old-style install keeps its data'
    Assert-Equal (New-Object -ComObject WScript.Shell).CreateShortcut($link).Arguments "--run $id" 'shortcut launches by ID'

    Write-Output 'Passed install, update, isolation, declined update and old-install migration.'
} finally {
    foreach ($process in $started) {
        if (!$process.HasExited) { $process.Kill() }
    }
    foreach ($id in $ids) {
        Remove-Item -LiteralPath (Shortcut-Path $id) -Force -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath (Join-Path $apps "app-$id") -Recurse -Force -ErrorAction SilentlyContinue
    }
    $env:WEBVIEW2_USER_DATA_FOLDER = $previousProfile
    Start-Sleep -Seconds 2
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
