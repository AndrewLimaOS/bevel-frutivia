# release.ps1: makes the installer a stranger downloads, and the portable zip (decisions.md,
# "The installer is Inno Setup", and "Bevel95 Setup").
#   - REFUSES when the working tree differs from the commit (a changed tracked file, or a file git
#     does not know that is not ignored: either could enter the build), and when HEAD changed
#     while it built (the audit of 2026-12-02, finding 4: it only warned, and a release could hold
#     code that no commit holds, under a commit's name)
#   - runs `cargo test --workspace` and Clippy as GitHub's check does, and refuses on a failure
#   - builds every program in release mode
#   - makes the shared art file bevel95.dat (core/examples/artfile.rs) and checks it against the bar
#   - checks every program's build stamp (this version, this commit)
#   - compiles the installer with Inno Setup 6 (tools\installer\bevel95.iss; ISCC.exe must be
#     installed, per user or for the machine) from exactly those files, into
#     private\dist\<build>\Bevel95-<version>.exe, and prints its size and SHA-256
#   - writes the portable zip beside it from the same files
# Nothing is installed, started or published, and nothing that is already in private\ is changed:
# if a file it would write exists, the script stops (move it away first).
#
# Run it (from anywhere):
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\release.ps1
# A rehearsal (-Rehearsal) skips the tests, Clippy and the refusals, and writes its files to
# private\dist\<build>-rehearsal instead: never a file to publish.
param([switch]$Rehearsal)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
$manifest = Join-Path $root "Cargo.toml"
# cargo takes .cargo\config.toml (the statically linked C runtime) from the folder it is started
# in, not from the manifest's folder: start it in the project's root, wherever this was run from.
Set-Location -LiteralPath $root

# Inno Setup's compiler, installed for this user (winget's default) or for the machine.
$iscc = @(
    (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
    $(if (${env:ProgramFiles(x86)}) { Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe" }),
    (Join-Path $env:ProgramFiles "Inno Setup 6\ISCC.exe")
) | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup 6 is not installed (ISCC.exe was not found in $env:LOCALAPPDATA\Programs\Inno Setup 6 nor in Program Files). Install it first, for example: winget install JRSoftware.InnoSetup. Nothing was made." }
$iss = Join-Path $root "tools\installer\bevel95.iss"

$meta = & $cargo metadata --format-version 1 --no-deps --manifest-path $manifest | ConvertFrom-Json
$version = ($meta.packages | Where-Object { $_.name -eq "bevel95" }).version
$build = (& git -C $root rev-parse --short=7 HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or !$build) { $build = "unknown" }
$head = (& git -C $root rev-parse HEAD).Trim()
# What differs from the commit: changed tracked files and files git does not know (ignored ones,
# private\ and target\ among them, are not listed).
function Get-Differences { @(& git -C $root -c core.quotepath=off status --porcelain --untracked-files=all) }
if (-not $Rehearsal) {
    $differences = Get-Differences
    if ($differences.Count -gt 0) {
        throw "Refused: the working tree differs from commit $build in $($differences.Count) file(s) (git status shows which). Commit or put them away first; a release holds exactly one commit. (A rehearsal: -Rehearsal.)"
    }
    & $cargo test --workspace --manifest-path $manifest
    if ($LASTEXITCODE -ne 0) { throw "Refused: cargo test --workspace failed; no release was made." }
    & $cargo clippy --workspace --all-targets --manifest-path $manifest -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw "Refused: Clippy found something (as GitHub's check would); no release was made." }
}
$dist = Join-Path $root ("private\dist\" + $(if ($Rehearsal) { "$build-rehearsal" } else { $build }))
$out = Join-Path $dist "Bevel95-$version.exe"
$zip = Join-Path $dist "Bevel95-$version-portable.zip"
foreach ($f in @($out, $zip)) { if (Test-Path -LiteralPath $f) { throw "$f exists already; move it away first (nothing was changed)." } }

# No other cargo or compiler may run meanwhile: another checkout or a test run building into the
# same build folder could replace the programs between this build and the packing (the review of
# 2026-12-03, C7). Their fingerprints are also taken right after the build and compared after the
# installer and the zip are made.
$others = @(Get-Process -Name cargo, rustc -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $PID })
if ($others.Count -gt 0) { throw "Refused: $($others.Count) other cargo or rustc process(es) run now and may build into the same folder; wait until they end (nothing was changed)." }
& $cargo build --workspace --release --manifest-path $manifest
if ($LASTEXITCODE -ne 0) { throw "The build failed; no release was made." }
# What was built is still that commit, and nothing changed meanwhile.
if (-not $Rehearsal) {
    if ((& git -C $root rev-parse HEAD).Trim() -ne $head) { throw "Refused: HEAD changed while the programs were built; run the release again." }
    if ((Get-Differences).Count -gt 0) { throw "Refused: the working tree changed while the programs were built; run the release again." }
}
$release = Join-Path $meta.target_directory "release"
$companions = @("bevel-help.exe", "folders.exe", "minefield.exe", "solitaire.exe", "hearts.exe", "calculator.exe", "explorer-web.exe", "paint.exe", "notepad.exe", "mail.exe", "progman.exe", "control-panel.exe", "freecell.exe", "mahjong.exe", "pinball.exe", "screensaver.exe", "sticky-notes.exe", "task-manager.exe", "msconfig.exe", "wordpad.exe", "spider.exe", "chess.exe", "purble.exe", "games-explorer.exe")
# restore-taskbar.exe: the way back to Windows' taskbar that needs no other file of Bevel95's, beside
# the bar in the installed folder and in the zip's root (2026-12-06).
$files = @("bevel95.exe", "restore-taskbar.exe") + $companions | ForEach-Object { Join-Path $release $_ }
foreach ($file in $files) { if (!(Test-Path -LiteralPath $file -PathType Leaf)) { throw "The build did not produce $file." } }
# Never a program built by cargo test (the third safety review of 2026-11-18, suspected 1).
. (Join-Path $PSScriptRoot "no-test-build.ps1")
Assert-NoTestBuild $files "put into the installer"
# Never a program that has grown past its size (all of bevel-art inside it: 2026-12-12).
. (Join-Path $PSScriptRoot "size-check.ps1")
Assert-ProgramSizes $release $companions "put into the installer"
# The shared art file (decisions.md, "The shared art file"), made by its one maker from this
# build's pictures and the bar's build stamp, and checked against the bar that was built.
$art = Join-Path $release "bevel95.dat"
& $cargo run --quiet --release --manifest-path $manifest -p bevel-core --example artfile -- $art (Join-Path $release "bevel95.exe")
if ($LASTEXITCODE -ne 0) { throw "The art file could not be made; no release was made." }
& $cargo run --quiet --release --manifest-path $manifest -p bevel-core --example artfile -- --check $art (Join-Path $release "bevel95.exe")
if ($LASTEXITCODE -ne 0) { throw "The art file does not fit the bar; no release was made." }
# Every program carries this version's and this commit's build stamp (`bevel_winkit::STAMP`).
foreach ($file in $files) {
    $text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($file))
    if ($text -notmatch "\x00Bevel95 build stamp (\S+) (\S+) ") { throw "$file carries no build stamp; no release was made." }
    if ($Matches[1] -ne $version -or $Matches[2] -ne $build) { throw "$file's stamp says '$($Matches[1]) $($Matches[2])', not '$version $build'; no release was made." }
}
# Every program says who it is, as Windows reads it (Properties > Details; tools\build\program_icon.rs):
# scanners count a program without version information against it.
function Assert-VersionInfo([string]$file, [string]$fileVersion, [string]$name) {
    $v = (Get-Item -LiteralPath $file).VersionInfo
    $want = [ordered]@{ FileVersion = $fileVersion; ProductVersion = $fileVersion; ProductName = "Bevel95"; CompanyName = "madkmedia" }
    if ($name) { $want.InternalName = $name; $want.OriginalFilename = $name }
    foreach ($key in $want.Keys) {
        # (Inno Setup pads its version texts with spaces.)
        $have = "$($v.$key)".Trim()
        if ($have -ne $want[$key]) { throw "$file's $key is '$have', not '$($want[$key])'; no release was made." }
    }
    if (-not $v.FileDescription) { throw "$file has no FileDescription; no release was made." }
}
foreach ($file in $files) { Assert-VersionInfo $file "$version.0" (Split-Path -Leaf $file) }
$inputs = @(@($files) + $art)
$built = @($inputs | ForEach-Object { (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash })
# The installer's own icon: Bevel95's silver B, made from the project's own picture (never one of
# Windows'), as an .ico beside the programs.
$icon = Join-Path $release "bevel95-setup.ico"
& $cargo run --quiet --release --manifest-path $manifest -p bevel-core --example setup_icon -- $icon
if ($LASTEXITCODE -ne 0) { throw "The installer's icon could not be made; no release was made." }

# The installer (Inno Setup; decisions.md, "The installer is Inno Setup"), compiled from
# exactly these files under a temporary name, which becomes the real one only once the files are
# found unchanged afterwards.
New-Item -ItemType Directory -Force $dist | Out-Null
$partialBase = "Bevel95-$version.partial"
$partialExe = Join-Path $dist "$partialBase.exe"
Remove-Item -LiteralPath $partialExe -ErrorAction SilentlyContinue
& $iscc /Q "/DAppVersion=$version" "/DSourceDir=$release" "/DOutputDir=$dist" "/DOutputBase=$partialBase" "/DSetupIcon=$icon" $iss
if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $partialExe)) {
    Remove-Item -LiteralPath $partialExe -ErrorAction SilentlyContinue
    throw "Inno Setup could not compile the installer; no release was made."
}
try { Assert-VersionInfo $partialExe "$version.0" $null } catch { Remove-Item -LiteralPath $partialExe -ErrorAction SilentlyContinue; throw }
$after = @($inputs | ForEach-Object { (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash })
if (($built -join '|') -ne ($after -join '|')) {
    Remove-Item -LiteralPath $partialExe -ErrorAction SilentlyContinue
    throw "Refused: a program in the build folder changed while the installer was made (another build?); it was taken away. Run the release again."
}
# The script and everything else ISCC read are still the commit's (the review of 2026-12-04, S6:
# the tree was checked only before ISCC ran).
if (-not $Rehearsal) {
    if ((& git -C $root rev-parse HEAD).Trim() -ne $head -or (Get-Differences).Count -gt 0) {
        Remove-Item -LiteralPath $partialExe -ErrorAction SilentlyContinue
        throw "Refused: the working tree or HEAD changed while the installer was made; it was taken away. Run the release again."
    }
}
Move-Item -LiteralPath $partialExe -Destination $out

$item = Get-Item -LiteralPath $out
$hash = (Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash.ToLowerInvariant()
Write-Host ""
Write-Host "Made $($item.FullName)"
Write-Host ("  {0:N0} bytes ({1:N1} MB); Inno Setup, from these files:" -f $item.Length, ($item.Length / 1MB))
for ($i = 0; $i -lt $inputs.Count; $i++) { Write-Host ("    {0,-18} sha256 {1}" -f (Split-Path -Leaf $inputs[$i]), $built[$i].ToLowerInvariant()) }
Write-Host "  SHA-256 $hash"

# The portable zip beside it (the owner, 2026-11-23: "Yes, add the zip"; since 2026-12-03 the only
# way to a portable copy; decisions.md, "Bevel95 Setup"): bevel95.exe, bevel95.dat,
# restore-taskbar.exe, programs\ with the ten companions, and settings.txt with Bevel95's mark (Bevel95's defaults: `pack
# --settings`). Made with .NET's own zip classes, the entries in a fixed order and dated with the
# commit's time, so the same commit gives the same zip. It is written under a temporary name and
# gets its real name only once its own checks below passed; a zip that fails them, and the
# temporary settings file, are removed whatever happens (the review before 0.1.5, C3).
$partial = "$zip.partial"
$settings = Join-Path $dist "settings.txt.portable"
Remove-Item -LiteralPath $partial, $settings -ErrorAction SilentlyContinue
try {
    & $cargo run --quiet --release --manifest-path $manifest -p bevel-winkit --example pack -- --settings $settings
    if ($LASTEXITCODE -ne 0) { throw "The portable settings.txt could not be made." }
    $time = [long](& git -C $root log -1 --format=%ct HEAD)
    # A zip cannot hold a date before 1980: without the commit's time, nothing is made.
    if ($LASTEXITCODE -ne 0 -or $time -lt 315532800) { throw "The commit's time could not be read; no zip was made." }
    $when = [DateTimeOffset]::FromUnixTimeSeconds($time)
    # Each entry with the fingerprint taken right after the build (the installer's inputs).
    $entries = @(, @("bevel95.exe", (Join-Path $release "bevel95.exe"), $built[0]))
    $entries += , @("bevel95.dat", $art, $built[$inputs.Count - 1])
    $entries += , @("restore-taskbar.exe", (Join-Path $release "restore-taskbar.exe"), $built[1])
    for ($i = 0; $i -lt $companions.Count; $i++) { $entries += , @("programs/$($companions[$i])", (Join-Path $release $companions[$i]), $built[$i + 2]) }
    $entries += , @("settings.txt", $settings, "")
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $stream = [IO.File]::Open($partial, [IO.FileMode]::CreateNew)
    try {
        $archive = New-Object IO.Compression.ZipArchive($stream, [IO.Compression.ZipArchiveMode]::Create)
        foreach ($e in $entries) {
            $entry = $archive.CreateEntry($e[0], [IO.Compression.CompressionLevel]::Optimal)
            $entry.LastWriteTime = $when
            $w = $entry.Open()
            $bytes = [IO.File]::ReadAllBytes($e[1])
            $w.Write($bytes, 0, $bytes.Length)
            $w.Dispose()
        }
        $archive.Dispose()
    } finally { $stream.Dispose() }

    # The zip checks its own work: each program and the art file are byte for byte the installer's
    # inputs (by the fingerprints taken right after the build), settings.txt holds Bevel95's mark,
    # and nothing else is in it.
    $check = [IO.Compression.ZipFile]::OpenRead($partial)
    try {
        $names = @($check.Entries | ForEach-Object FullName)
        $want = @($entries | ForEach-Object { $_[0] })
        if (($names -join '|') -ne ($want -join '|')) { throw "The zip holds $($names -join ', ') instead of $($want -join ', ')." }
        $sha = [Security.Cryptography.SHA256]::Create()
        for ($i = 0; $i -lt $entries.Count; $i++) {
            $s = $check.Entries[$i].Open(); $ms = New-Object IO.MemoryStream; $s.CopyTo($ms); $s.Dispose()
            $bytes = $ms.ToArray()
            if ($entries[$i][0] -eq 'settings.txt') {
                $text = [Text.Encoding]::UTF8.GetString($bytes)
                if (-not $text.StartsWith('# Bevel95 settings')) { throw "The zip's settings.txt has no mark." }
                # A new portable copy shows the first-launch welcome once (`welcome::portable_file`).
                if ($text -notmatch '(?m)^welcome = show$') { throw "The zip's settings.txt does not ask for the welcome." }
                continue
            }
            $digest = -join ($sha.ComputeHash($bytes) | ForEach-Object { $_.ToString('X2') })
            if ($digest -ne $entries[$i][2]) { throw "The zip's $($entries[$i][0]) is not the installer's input." }
        }
    } finally { $check.Dispose() }
    # Still the commit's tree after the zip too (S6).
    if (-not $Rehearsal -and ((& git -C $root rev-parse HEAD).Trim() -ne $head -or (Get-Differences).Count -gt 0)) {
        throw "the working tree or HEAD changed while the zip was made; run the release again."
    }
    Move-Item -LiteralPath $partial -Destination $zip
} catch {
    Remove-Item -LiteralPath $partial -ErrorAction SilentlyContinue
    throw "No portable zip was made: $_"
} finally {
    Remove-Item -LiteralPath $settings -ErrorAction SilentlyContinue
}
$zipItem = Get-Item -LiteralPath $zip
Write-Host ""
Write-Host "Made $($zipItem.FullName)"
Write-Host ("  {0:N0} bytes ({1:N1} MB); {2} files, each the installer's own; dated {3:u}" -f $zipItem.Length, ($zipItem.Length / 1MB), $entries.Count, $when.UtcDateTime)
Write-Host "  SHA-256 $((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant())"
