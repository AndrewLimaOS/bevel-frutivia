# install.ps1: builds Bevel95 and installs it for everyday use.
#   - copies the program to %LOCALAPPDATA%\Bevel95\bevel95.exe (next to settings.txt and the log),
#     the shared art file bevel95.dat beside it, and its bundled applications in the programs
#     subfolder
#     and restore-taskbar.exe beside the bar (the way back that needs no other file of Bevel95's)
#   - puts two shortcuts on the desktop: "Bevel95" (start it) and
#     "Exit Bevel95 - Return to Windows 11" (10 on Windows 10; the emergency button: it starts
#     restore-taskbar.exe; until 2026-12-06 bevel95 --restore, which is rewritten), replacing
#     Bevel95's own "Restore Windows taskbar" of earlier versions
# If Bevel95 is running, it is closed first (a running program can't be replaced; closing
# brings the Windows taskbar back meanwhile) and started again afterwards.
#
# Run it (from anywhere):
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\install.ps1

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
$manifest = Join-Path $root "Cargo.toml"
# cargo takes .cargo\config.toml (the statically linked C runtime) from the folder it is started
# in, not from the manifest's folder: start it in the project's root, wherever this was run from.
Set-Location -LiteralPath $root

& $cargo build --workspace --release --manifest-path $manifest
if ($LASTEXITCODE -ne 0) { Write-Host "The build failed; nothing was installed."; exit 1 }
# The build folder may be moved by .cargo\config.toml; ask cargo where it is.
$target = (& $cargo metadata --format-version 1 --no-deps --manifest-path $manifest | ConvertFrom-Json).target_directory
$release = Join-Path $target "release"
$built = Join-Path $release "bevel95.exe"

$dir = Join-Path $env:LOCALAPPDATA "Bevel95"
$installed = Join-Path $dir "bevel95.exe"
$programDir = Join-Path $dir "programs"
$programs = @("bevel-help.exe", "folders.exe", "minefield.exe", "solitaire.exe", "hearts.exe", "calculator.exe", "explorer-web.exe", "paint.exe", "notepad.exe", "mail.exe", "progman.exe", "control-panel.exe", "freecell.exe", "mahjong.exe", "pinball.exe", "screensaver.exe", "sticky-notes.exe", "task-manager.exe", "msconfig.exe", "wordpad.exe", "spider.exe", "chess.exe", "purble.exe", "games-explorer.exe")
# The way back to Windows' taskbar that needs no other file of Bevel95's, beside the bar (2026-12-06).
$restoreName = "restore-taskbar.exe"
$restore = Join-Path $dir $restoreName
foreach ($file in @("bevel95.exe", $restoreName) + $programs) {
    if (!(Test-Path -LiteralPath (Join-Path $release $file) -PathType Leaf)) { throw "Build did not produce $file." }
}
# Never a program built by cargo test (the third safety review of 2026-11-18, suspected 1).
. (Join-Path $PSScriptRoot "no-test-build.ps1")
Assert-NoTestBuild (@("bevel95.exe", $restoreName) + $programs | ForEach-Object { Join-Path $release $_ }) "installed"
# Never a program that has grown past its size (all of bevel-art inside it: 2026-12-12).
. (Join-Path $PSScriptRoot "size-check.ps1")
Assert-ProgramSizes $release $programs "installed"
# The shared art file every program reads at its start (decisions.md, "The shared art file"),
# made by its one maker (core/examples/artfile.rs) from this build's pictures, beside the built bar
# (so the copy as built runs too). The maker checks it against the bar that was built and fails
# when they differ. It is installed just before the bar, once the old bar has ended, and the
# companions after the bar.
$art = Join-Path $release "bevel95.dat"
& $cargo run --quiet --release --manifest-path $manifest -p bevel-core --example artfile -- $art $built
if ($LASTEXITCODE -ne 0) { Write-Host "The art file could not be made; nothing was installed."; exit 1 }
# One installed copy. A program started from a packaged (MSIX) app, such as the Claude desktop
# app, does not always write where it says: a folder it creates at the top of %LOCALAPPDATA%
# lands in that app's private area (Packages\<the app's package>\LocalCache\Local), and from then on everything it writes at the top of
# that folder stays there, hidden from the desktop shortcut, which keeps starting the old
# program in the real folder (found 2026-11-12; decisions.md, "One installed copy").
function Get-PrivateCopy {
    Get-ChildItem -LiteralPath (Join-Path $env:LOCALAPPDATA "Packages") -Directory -ErrorAction SilentlyContinue |
        ForEach-Object { Join-Path $_.FullName "LocalCache\Local\Bevel95" } |
        Where-Object { Test-Path -LiteralPath $_ }
}
$private = @(Get-PrivateCopy)
if ($private) {
    throw "Nothing was installed: a private copy of the installed folder hides the real one ($($private -join ', ')): run this script from a program that is not a packaged (MSIX) app, such as Windows PowerShell started from the Start menu."
}
New-Item -ItemType Directory -Force $dir | Out-Null
$private = @(Get-PrivateCopy)
if ($private) {
    # The real folder did not exist, and the one just made is private. Take it away again.
    foreach ($p in $private) { if (!(Get-ChildItem -LiteralPath $p -Force)) { Remove-Item -LiteralPath $p } }
    throw "Nothing was installed: $dir does not exist yet and cannot be made from inside the app this script was started from. Open PowerShell from the Start menu, run: mkdir `"$dir`" and then run this script again."
}
if ((Get-Item -LiteralPath $dir).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Installation folder is a reparse point: $dir" }
New-Item -ItemType Directory -Force $programDir | Out-Null
if ((Get-Item -LiteralPath $programDir).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Programs folder is a reparse point: $programDir" }

# Stage in the same directory before replacing each executable. A failed copy or
# a locked program leaves the existing executable intact.
function Install-Program([string]$source, [string]$destination) {
    $existing = Get-Item -LiteralPath $destination -ErrorAction SilentlyContinue
    if ($existing) {
        if ($existing.PSIsContainer -or ($existing.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Unexpected target: $destination" }
        if ($existing.Length -eq (Get-Item -LiteralPath $source).Length -and
            (Get-FileHash -LiteralPath $destination).Hash -eq (Get-FileHash -LiteralPath $source).Hash) { return }
    }
    $stage = Join-Path (Split-Path $destination -Parent) ([IO.Path]::GetRandomFileName())
    try {
        [IO.File]::Copy($source, $stage)
        if ($existing) { [IO.File]::Replace($stage, $destination, [NullString]::Value) }
        else { [IO.File]::Move($stage, $destination) }
    } finally {
        if ([IO.File]::Exists($stage)) { [IO.File]::Delete($stage) }
    }
}

# Leave a running legacy game and its media available until the next update.
# All three strings identify the project's older binaries across release builds.
function Remove-LegacyGame([string]$destination) {
    $path = Join-Path $destination "minefield.exe"
    $old = Get-Item -LiteralPath $path -ErrorAction SilentlyContinue
    if (!$old -or $old.PSIsContainer -or ($old.Attributes -band [IO.FileAttributes]::ReparsePoint)) { return $true }
    try {
        $bytes = [IO.File]::ReadAllBytes($path)
        if ($bytes.Length -lt 2 -or $bytes[0] -ne 0x4d -or $bytes[1] -ne 0x5a) { return $true }
        $binary = [Text.Encoding]::ASCII.GetString($bytes)
        foreach ($marker in 'BEVEL95_MINEFIELD_SEED', 'minefield.txt', 'Bevel95Window') {
            if (!$binary.Contains($marker)) { return $true }
        }
        if (Get-Process -Name minefield -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $path }) {
            Write-Warning "The older Minesweeper is running. Run the installer again after closing the game to remove its old files."
            return $false
        }
        Remove-Item -LiteralPath $path
    } catch {
        Write-Warning "Could not retire the older Minesweeper at $path ($($_.Exception.Message))"
        return $false
    }
    return $true
}

# Match the bytes previously installed. Keep other files, including modified
# sounds and books, and never traverse directory junctions in these paths.
function Remove-LegacyMedia([string]$destination) {
    $base = Get-Item -LiteralPath $destination -ErrorAction Stop
    if ($base.Attributes -band [IO.FileAttributes]::ReparsePoint) { return }
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        foreach ($entry in Get-Content -LiteralPath (Join-Path $PSScriptRoot "legacy-files.txt")) {
            $name, $size, $digest = $entry -split ' '
            $parts = $name.Split('/')
            $folders = @()
            $path = $base.FullName
            for ($i = 0; $i -lt $parts.Count - 1; $i++) {
                $path = Join-Path $path $parts[$i]
                $folder = Get-Item -LiteralPath $path -ErrorAction SilentlyContinue
                if (!$folder -or !$folder.PSIsContainer -or ($folder.Attributes -band [IO.FileAttributes]::ReparsePoint)) { break }
                $folders = @($folder) + $folders
            }
            if ($folders.Count -ne $parts.Count - 1) { continue }
            $path = Join-Path $path $parts[-1]
            $item = Get-Item -LiteralPath $path -ErrorAction SilentlyContinue
            if (!$item -or $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $item.Length -ne [int]$size) { continue }
            try {
                $bytes = [IO.File]::ReadAllBytes($item.FullName)
                if ($bytes.Length -ne [int]$size) { continue }
                if ($item.Extension -eq '.chw') {
                    # HTML Help timestamps in the generated Win98 keyword index.
                    [Array]::Clear($bytes, 16, 4)
                    [Array]::Clear($bytes, 358, 8)
                }
                if ([BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-', '') -ne $digest) { continue }
                Remove-Item -LiteralPath $item.FullName -ErrorAction Stop
                foreach ($folder in $folders) {
                    if (!$folder.GetFileSystemInfos().Length) { $folder.Delete($false) }
                }
            } catch { Write-Warning "Could not clean old file $name ($($_.Exception.Message))" }
        }
    } finally { $sha.Dispose() }
}
$installedArt = Join-Path $dir "bevel95.dat"
# The art file an install replaces: programs map it (decisions.md, "The shared art file"), and
# a mapped file cannot be overwritten, only renamed. So it is renamed aside, never copied over, to
# bevel95.old.<its fingerprint>.dat: a program that stays as it was (the open web browser below)
# still starts once closed, as every program whose bevel95.dat does not fit tries the old file with
# its own fingerprint. Taken away by the next install that leaves nothing behind.
function Get-OldArtName([string]$path) {
    $head = New-Object byte[] 40
    $stream = [IO.File]::Open($path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]'ReadWrite, Delete')
    try { $n = $stream.Read($head, 0, 40) } finally { $stream.Dispose() }
    $magic = [Text.Encoding]::ASCII.GetBytes("Bevel95 art file")
    $ours = $n -eq 40 -and [BitConverter]::ToUInt32($head, 16) -eq 1
    for ($i = 0; $ours -and $i -lt 16; $i++) { if ($head[$i] -ne $magic[$i]) { $ours = $false } }
    if ($ours) { return "bevel95.old.{0:x16}.dat" -f [BitConverter]::ToUInt64($head, 32) }
    return "bevel95.old.other.dat"
}
function Get-OldArtFiles {
    Get-ChildItem -LiteralPath $dir -File -Force -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^bevel95\.old\.([0-9a-f]{16}|[0-9]+|other)\.dat$' -or $_.Name -eq 'bevel95.old.dat' }
}
function Test-SameFile([string]$a, [string]$b) {
    (Test-Path -LiteralPath $a -PathType Leaf) -and (Test-Path -LiteralPath $b -PathType Leaf) -and
        (Get-Item -LiteralPath $a).Length -eq (Get-Item -LiteralPath $b).Length -and
        (Get-FileHash -LiteralPath $a).Hash -eq (Get-FileHash -LiteralPath $b).Hash
}
function Get-InstalledBar { Get-Process bevel95 -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $installed } }

# The two desktop shortcuts, the same as Setup's (core/src/own_shortcuts.rs, the one place of their
# names; a test there reads this file): "Bevel95" and "Exit Bevel95 - Return to Windows 11" (10 on
# Windows 10: Windows 11 is build 22000 and up, read from Windows' own CurrentBuildNumber). Made
# while the bar is closed, so the classic desktop finds the exit shortcut's new name in place of the
# old one at its start and keeps its place. The exit shortcut of an earlier name ("Restore Windows
# taskbar", or the other Windows') goes once the new one is there, but only one of Bevel95's own:
# its target this installed restore-taskbar.exe with no arguments, or (its earlier form, until
# 2026-12-06) this installed bevel95.exe with --restore. Any other file of that name stays. The exit
# shortcut of the current name is (re)written each time to start restore-taskbar.exe.
$desktop = [Environment]::GetFolderPath("Desktop")
$shell = New-Object -ComObject WScript.Shell
$build = [int](Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').CurrentBuildNumber
$windows = if ($build -ge 22000) { 11 } else { 10 }
$exitName = "Exit Bevel95 - Return to Windows $windows"
$earlierExitNames = @("Exit Bevel95 - Return to Windows $(21 - $windows)", "Restore Windows taskbar")
function Set-Shortcut([string]$name, [string]$target, [string]$arguments, [string]$description) {
    $link = $shell.CreateShortcut((Join-Path $desktop "$name.lnk"))
    $link.TargetPath = $target
    $link.Arguments = $arguments
    $link.WorkingDirectory = $dir
    $link.Description = $description
    $link.Save()
}
function Test-ExitShortcut([string]$path) {
    if (!(Test-Path -LiteralPath $path -PathType Leaf)) { return $false }
    $link = $shell.CreateShortcut($path)
    $toRestore = [string]::Equals($link.TargetPath, $restore, [StringComparison]::OrdinalIgnoreCase) -and ($link.Arguments.Trim() -eq "")
    $toBar = [string]::Equals($link.TargetPath, $installed, [StringComparison]::OrdinalIgnoreCase) -and ($link.Arguments.Trim() -eq "--restore")
    return $toRestore -or $toBar
}
function Update-Shortcuts {
    Set-Shortcut "Bevel95" $installed "" "Start the Windows 95-style taskbar"
    Set-Shortcut $exitName $restore "" "Exit Bevel95 and bring back the Windows taskbar"
    if (Test-ExitShortcut (Join-Path $desktop "$exitName.lnk")) {
        foreach ($earlier in $earlierExitNames) {
            $path = Join-Path $desktop "$earlier.lnk"
            if (Test-ExitShortcut $path) {
                Remove-Item -LiteralPath $path
                Write-Host "Replaced the desktop shortcut `"$earlier`" by `"$exitName`"."
            }
        }
    }
}
$wasRunning = $null -ne (Get-InstalledBar)
try {
    if ($wasRunning) {
        Write-Host "Closing the running Bevel95 (the Windows taskbar comes back meanwhile)..."
        Start-Process -FilePath $built -ArgumentList "--restore" -WindowStyle Hidden -Wait
        $deadline = (Get-Date).AddSeconds(10)
        while ((Get-InstalledBar) -and ((Get-Date) -lt $deadline)) {
            Start-Sleep -Milliseconds 100
        }
        # Its windows are gone but it still runs: if it holds the mark "finishing file jobs", it is
        # finishing a copy or move of your files (decisions.md, "File jobs outlive their
        # window"). It is never ended by force; wait for it (Windows' taskbar is back meanwhile), at
        # most 30 minutes. Without the mark it is not finishing anything: say so and stop.
        function Test-Finishing {
            foreach ($p in @(Get-InstalledBar)) {
                $mark = $null
                if ([Threading.EventWaitHandle]::TryOpenExisting("Local\Bevel95.FinishingFileJobs.$($p.Id)", [ref]$mark)) {
                    $mark.Dispose()
                    return $true
                }
            }
            return $false
        }
        if ((Get-InstalledBar) -and !(Test-Finishing)) {
            throw "The old Bevel95 (process $(@(Get-InstalledBar)[0].Id)) did not end within 10 seconds and is not finishing a copy or move: bevel95.exe was not replaced. End it in Task Manager and run this script again."
        }
        $deadline = (Get-Date).AddMinutes(30)
        $said = [DateTime]::MinValue
        while ((Get-InstalledBar) -and ((Get-Date) -lt $deadline)) {
            if (((Get-Date) - $said).TotalSeconds -ge 15) {
                Write-Host "The old Bevel95 is still finishing a copy or move of files (Windows' progress window shows it); waiting for it to end..."
                $said = Get-Date
            }
            Start-Sleep -Milliseconds 500
        }
        if (Get-InstalledBar) { throw "The old Bevel95 is still finishing a file job after 30 minutes: bevel95.exe was not replaced. Run this script again once it has ended." }
        # The bar's watcher (restore-taskbar.exe --watch, 2026-12-08) sees its bar end the ordinary way
        # and ends at once: waited for at most 5 seconds, so its file is free. One still there (it is
        # restoring after an end that did not give the taskbar back) is left; the copy below then
        # replaces the file beside it as for any program in use.
        $deadline = (Get-Date).AddSeconds(5)
        while ((Get-Process restore-taskbar -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $restore }) -and ((Get-Date) -lt $deadline)) {
            Start-Sleep -Milliseconds 100
        }
    }
    # The art file just before the bar, once the old bar has ended (the review of 2026-12-03,
    # finding 4: it was installed first, so a bar that did not close was restarted old beside a
    # new art file that does not fit it). The one it replaces is renamed aside first (above).
    $hadArt = Test-Path -LiteralPath $installedArt -PathType Leaf
    $artChanges = !(Test-SameFile $art $installedArt)
    $aside = $null
    if ($artChanges) {
        if ($hadArt) {
            $aside = Join-Path $dir (Get-OldArtName $installedArt)
            # One of that name already: the same pictures. It goes first (File.Move does not replace).
            if (Test-Path -LiteralPath $aside) { [IO.File]::Delete($aside) }
            [IO.File]::Move($installedArt, $aside)
        }
        $stage = Join-Path $dir ([IO.Path]::GetRandomFileName())
        try {
            [IO.File]::Copy($art, $stage)
            [IO.File]::Move($stage, $installedArt)
        } catch {
            if ([IO.File]::Exists($stage)) { [IO.File]::Delete($stage) }
            if ($aside) { [IO.File]::Move($aside, $installedArt) }
            throw
        }
    }
    try {
        Install-Program $built $installed
    } catch {
        # The bar was not replaced: the old one gets its art file back (renamed back over the new).
        if ($artChanges) {
            [IO.File]::Delete($installedArt)
            if ($aside) { [IO.File]::Move($aside, $installedArt) }
        }
        throw
    }
    # restore-taskbar.exe beside the bar (as the installer puts it), before the shortcut that starts it.
    Install-Program (Join-Path $release $restoreName) $restore
    # The companions last, as Setup does.
    $left = @()
    foreach ($program in $programs) {
        $destination = Join-Path $programDir $program
        # The web browser while a window of it is open: its program and the web engine's helper
        # programs (msedgewebview2.exe, started by it) hold it and its data. It is not replaced then:
        # the open browser keeps its version until the next install (brief 124), and its art file
        # stays beside the new one under its old name, so it opens again once closed.
        if ($program -eq "explorer-web.exe" -and (Get-Process explorer-web -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $destination })) {
            Write-Warning "Internet Explorer (explorer-web.exe) is open: it was not replaced. Close its windows and run this script again."
            $left += $program
            continue
        }
        Install-Program (Join-Path $release $program) $destination
    }
    $oldFiles = @(Get-OldArtFiles)
    if ($left.Count -eq 0) {
        # Also one a program still maps (one replaced under a running game): Windows takes its name
        # away at once and its bytes when that program ends. One it refuses stays for next time.
        foreach ($old in $oldFiles) {
            try { [IO.File]::Delete($old.FullName); Write-Host "Removed $($old.Name) (no program was left as it was)." }
            catch { Write-Host "Could not remove $($old.Name) yet ($($_.Exception.Message)); the next install tries again." }
        }
    } elseif ($oldFiles) {
        Write-Host "Kept $($oldFiles.Name -join ', ') for the program(s) left as they were: $($left -join ', ')."
    }
    # The shortcuts while the bar is still closed (above).
    Update-Shortcuts
} finally {
    # Explorer itself starts it (start.ps1), as it does for the desktop shortcut: the bar is
    # then an ordinary program of the owner's, not one of whatever ran this script (the Claude
    # app's own programs get the private area described above).
    if ($wasRunning -and (Test-Path -LiteralPath $installed)) { & (Join-Path $PSScriptRoot "start.ps1") }
}
if (Remove-LegacyGame $dir) { Remove-LegacyMedia $dir }
Remove-LegacyMedia $release

# [IO.File]::Replace over a program that is running leaves the old copy beside it under a name
# like "folders.exe~RF1669db9a.TMP" (Windows' backup of the replaced file, still in use then).
# Such leftovers of Bevel95's own eleven programs go at the next install; one still in use stays.
function Remove-ReplaceLeftovers([string]$folder) {
    $names = @("bevel95.exe", "bevel95.dat", "bevel95.old.dat", $restoreName) + $programs
    $pattern = '^(' + (($names | ForEach-Object { [regex]::Escape($_) }) -join '|') + ')~RF[0-9a-f]+\.TMP$'
    Get-ChildItem -LiteralPath $folder -File -Force -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match $pattern -and !($_.Attributes -band [IO.FileAttributes]::ReparsePoint) } |
        ForEach-Object {
            try { [IO.File]::Delete($_.FullName); Write-Host "Removed an old copy left by an earlier install: $($_.Name)" }
            catch { Write-Host "An old copy left by an earlier install is still in use and stays until the next install: $($_.Name)" }
        }
}
Remove-ReplaceLeftovers $dir
Remove-ReplaceLeftovers $programDir

foreach ($file in @($installed, (Join-Path $dir "bevel95.dat"), $restore) + @($programs | ForEach-Object { Join-Path $programDir $_ })) {
    $item = Get-Item -LiteralPath $file
    Write-Host ("Installed {0} ({1:N0} bytes, built {2:yyyy-MM-dd HH:mm})" -f $item.FullName, $item.Length, $item.LastWriteTime)
}
