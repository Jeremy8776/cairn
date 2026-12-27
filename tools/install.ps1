# Puts the built Cairn on the system drive, in Apps\cairn of the user's folder, and opens it from there.
#
#     powershell -ExecutionPolicy Bypass -File tools/install.ps1
#
# Quit Cairn first: it is never stopped from here. Run it in a terminal of your own, not from a packaged app, because that sees
# a private copy of the registry. The first time it brings the settings along from app, beside the source. After that it changes
# only the program, and the one before it stays as cairn-previous.exe. "Start with Windows" and Claude Code's hooks are
# pointed at the new place if they were on.
param([string]$To = "$env:USERPROFILE\Apps\cairn")
$ErrorActionPreference = 'Stop'

$root = Split-Path $PSScriptRoot
$built = "$root\target\release\cairn.exe"
$old = "$root\app"
$program = "$To\cairn.exe"
if (Get-Process cairn -ErrorAction SilentlyContinue) { throw 'Cairn is running. Right-click its icon in the tray, choose Quit, and run this again.' }
if (-not (Test-Path $built)) { throw "There is no $built. Build it first: cargo build --release -j 8" }

New-Item -ItemType Directory -Force $To | Out-Null
if (-not (Test-Path "$To\cairn.json") -and (Test-Path "$old\cairn.json")) {
    # The settings go last, so that a run that was cut short begins again.
    foreach ($name in 'pictures', 'dial.json', 'cairn.json') {
        if (Test-Path "$old\$name") { Copy-Item -Recurse -Force "$old\$name" $To }
    }
    'The settings came along.'
}
if ((Test-Path $program) -and (Get-FileHash $program).Hash -ne (Get-FileHash $built).Hash) {
    Move-Item -Force $program "$To\cairn-previous.exe"
}
Copy-Item -Force $built $program
if ((Get-FileHash $program).Hash -ne (Get-FileHash $built).Hash) { throw 'The program was not copied whole. Run this again.' }

$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
if ((Get-ItemProperty $run).PSObject.Properties['Cairn']) {
    Set-ItemProperty $run Cairn "`"$program`" --tray"
    'It starts with Windows from the new place.'
}

$claude = "$env:USERPROFILE\.claude\settings.json"
if (Test-Path $claude) {
    $before = [IO.File]::ReadAllText($claude)
    $json = { param($path) $path.Replace('\', '\\') }
    $after = $before.Replace((& $json "$old\cairn.exe"), (& $json $program))
    if ($after -ne $before) {
        [IO.File]::WriteAllText("$claude.new", $after)
        Move-Item -Force "$claude.new" $claude
        'Claude Code reports to the new place. Sessions that are open now do so after a restart.'
    }
}

explorer.exe $program
"Cairn is in $To."
