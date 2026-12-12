# size-check.ps1: dot-sourced by install.ps1 and release.ps1. Refuses programs that have grown far
# past their size: a picture looked up while a program runs (instead of while it is built) puts every
# picture of bevel-art into every program, about 19 MB each (2026-12-12: 3.1's drawing code did so).
# The limits stand well above the sizes after that repair (bevel95.exe 10.0 MB, folders.exe 5.4 MB,
# the other companions 2.2 to 2.9 MB) and well below a program holding all of bevel-art.

$BarLimitMB = 16
$CompanionLimitMB = 5
$FoldersLimitMB = 9

function Assert-ProgramSizes([string]$release, [string[]]$companions, [string]$what) {
    $bar = Join-Path $release 'bevel95.exe'
    $mb = (Get-Item -LiteralPath $bar).Length / 1MB
    if ($mb -gt $BarLimitMB) { throw ("Refused: bevel95.exe is {0:N1} MB, over its limit of {1} MB (tools\size-check.ps1): a picture is probably looked up while the program runs (art/tests/one_place.rs). Nothing was {2}." -f $mb, $BarLimitMB, $what) }
    foreach ($name in $companions) {
        $file = Join-Path $release $name
        $limit = if ($name -eq 'folders.exe') { $FoldersLimitMB } else { $CompanionLimitMB }
        $mb = (Get-Item -LiteralPath $file).Length / 1MB
        if ($mb -gt $limit) { throw ("Refused: {0} is {1:N1} MB, over its limit of {2} MB (tools\size-check.ps1): a picture is probably looked up while the program runs (art/tests/one_place.rs). Nothing was {3}." -f $name, $mb, $limit, $what) }
    }
    # Windows 7's glass pictures belong in the bar only: in Minesweeper they mean all of bevel-art is there.
    $mine = Join-Path $release 'minefield.exe'
    if (Select-String -LiteralPath $mine -Pattern 'seven/glass-reflection' -SimpleMatch -Quiet) {
        throw "Refused: minefield.exe holds Windows 7's glass pictures (`"seven/glass-reflection`"): all of bevel-art is inside it, a picture is looked up while a program runs (art/tests/one_place.rs). Nothing was $what."
    }
}
