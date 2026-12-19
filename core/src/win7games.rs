//! Catalog of the eleven Windows 7 games plus Classic Paint, as offered by the
//! win7games.com package, and pure detection of a copy the user already installed.
//!
//! Rules of this module (decision of 16 December 2026):
//!
//! - Nothing here downloads, installs or embeds Microsoft binaries or assets.
//!   The way forward is native recreation inside the core (see `native` and
//!   `recreation_rank` in the catalog, and `crate::mahjong` for the first
//!   Mahjong Titans logic).
//! - Detection is optional and read-only: the host lists paths that already
//!   exist on the user's machine (it owns all disk access) and this module
//!   only decides which of those paths may be offered in the menu and which
//!   one to launch. The core never touches the disk.
//! - The three Internet games lost their matchmaking servers years ago, so a
//!   detected original cannot really be played online; their native
//!   recreation is planned against a local computer opponent instead.
//!
//! Integration: the coordinator registers `pub mod win7games;` in `lib.rs`;
//! this file deliberately depends on nothing else in the crate so it can be
//! tested on its own (`rustc --test core/src/win7games.rs`).

/// One title of the package: the eleven Windows 7 games and Classic Paint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameId {
    Solitaire,
    SpiderSolitaire,
    Minesweeper,
    FreeCell,
    Hearts,
    ChessTitans,
    MahjongTitans,
    PurblePlace,
    /// Vista alone; not in the Windows 7 package, listed here so
    /// Games Explorer (Vista look) can offer the recreation.
    InkBall,
    InternetSpades,
    InternetCheckers,
    InternetBackgammon,
    ClassicPaint,
}

/// How sure we are about a folder/executable name from the typical install.
/// `Known`: the original Windows 7 layout, kept by the package.
/// `Typical`: the name the package is known to use, not verified on a live
/// install. `Uncertain`: a best guess; detection accepts alternatives and
/// the host should not present the path as fact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Certainty {
    Known,
    Typical,
    Uncertain,
}

/// State of the native recreation inside Bevel Frutivia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeState {
    /// A classic edition already exists in the core (95/98/2000 look); the
    /// Windows 7 look and its extra rules are still to come.
    ClassicExists,
    /// New native logic is being written now (FreeCell, another front).
    LogicInProgress,
    /// First native logic landed with this catalog (`crate::mahjong`);
    /// window, art and the full rule set are still missing.
    LogicStarted,
    /// Nothing native yet; see `recreation_rank`.
    Missing,
    /// Recreated natively in the core with its own window and host
    /// (FreeCell, Mahjong Titans, Spider Solitaire, Chess Titans,
    /// Purble Place); the Windows 7 look's own art is still to come.
    Recreated,
}

/// How strongly a found path matches a catalog entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchStrength {
    /// Only the executable name matched, somewhere unexpected.
    ExeOnly,
    /// Parent folder and executable both matched, under any root.
    FolderMatch,
    /// `...\Microsoft Games\<folder>\<exe>`: the package's own layout.
    PackageLayout,
}

/// One catalog row.
#[derive(Clone, Copy, Debug)]
pub struct CatalogEntry {
    pub id: GameId,
    /// Display name as in Windows 7 (English).
    pub name: &'static str,
    /// Folder under the install root (`C:\Program Files\Microsoft Games`
    /// for the games; Classic Paint is a separate offering of the site).
    pub folder: &'static str,
    /// Other folder names seen or plausible; matched the same way.
    pub folder_alternatives: &'static [&'static str],
    /// Executable names accepted for this title, best first.
    pub exe_candidates: &'static [&'static str],
    pub certainty: Certainty,
    /// True when the executable name alone is distinctive enough to offer
    /// the game from an unexpected folder. Generic names (`Chess.exe`,
    /// `mspaint.exe`) are not: `C:\Windows\System32\mspaint.exe` is the
    /// system's own Paint, not the user's Classic Paint install.
    pub exe_is_distinctive: bool,
    pub native: NativeState,
    /// Where the native version lives or will live in the core.
    pub native_module: &'static str,
    /// Recreation order among the titles that still need one (1 = first);
    /// `None` when a classic edition already covers the game.
    pub recreation_rank: Option<u8>,
    pub note: &'static str,
}

/// The typical install root of the games package. The installer offers no
/// folder choice and recreates the Windows 7 layout under it.
pub const TYPICAL_INSTALL_ROOT: &str = r"C:\Program Files\Microsoft Games";

/// The whole catalog, in the order the menu should list the titles:
/// card games, Minesweeper, the Titans/Purble group, Internet games, Paint.
pub const CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        id: GameId::Solitaire,
        name: "Solitaire",
        folder: "Solitaire",
        folder_alternatives: &[],
        exe_candidates: &["Solitaire.exe"],
        certainty: Certainty::Known,
        exe_is_distinctive: true,
        native: NativeState::ClassicExists,
        native_module: "crate::solitaire (Klondike, 95/98/2000 look)",
        recreation_rank: None,
        note: "Windows 7 added hints, undo and statistics; the classic game already plays.",
    },
    CatalogEntry {
        id: GameId::SpiderSolitaire,
        name: "Spider Solitaire",
        folder: "SpiderSolitaire",
        folder_alternatives: &["Spider Solitaire"],
        exe_candidates: &["SpiderSolitaire.exe"],
        certainty: Certainty::Known,
        exe_is_distinctive: true,
        native: NativeState::Recreated,
        native_module: "crate::spider (1/2/4 suits, stock deals, hints, window and host)",
        recreation_rank: None,
        note: "Recreated in lot 7; the Windows 7 look is the remaining fidelity step.",
    },
    CatalogEntry {
        id: GameId::Minesweeper,
        name: "Minesweeper",
        folder: "Minesweeper",
        folder_alternatives: &[],
        exe_candidates: &["Minesweeper.exe"],
        certainty: Certainty::Known,
        exe_is_distinctive: true,
        native: NativeState::ClassicExists,
        native_module: "crate::minefield (95/98/2000 look)",
        recreation_rank: None,
        note: "Windows 7 added a safe first click and question-mark-free boards; classic plays.",
    },
    CatalogEntry {
        id: GameId::FreeCell,
        name: "FreeCell",
        folder: "FreeCell",
        folder_alternatives: &[],
        exe_candidates: &["FreeCell.exe"],
        certainty: Certainty::Known,
        exe_is_distinctive: true,
        native: NativeState::Recreated,
        native_module: "crate::freecell (numbered deals, supermove, window and host)",
        recreation_rank: None,
        note: "Recreated; the Windows 7 look and statistics are the remaining fidelity step.",
    },
    CatalogEntry {
        id: GameId::Hearts,
        name: "Hearts",
        folder: "Hearts",
        folder_alternatives: &[],
        exe_candidates: &["Hearts.exe"],
        certainty: Certainty::Known,
        exe_is_distinctive: true,
        native: NativeState::ClassicExists,
        native_module: "crate::hearts (against three computer players)",
        recreation_rank: None,
        note: "The Windows 7 edition is the same game with new art; the classic one plays.",
    },
    CatalogEntry {
        id: GameId::ChessTitans,
        name: "Chess Titans",
        folder: "Chess",
        folder_alternatives: &["Chess Titans"],
        exe_candidates: &["Chess.exe"],
        certainty: Certainty::Known,
        exe_is_distinctive: false,
        native: NativeState::Recreated,
        native_module: "crate::chess (full rules, alpha-beta engine, window and host)",
        recreation_rank: None,
        note: "Recreated in lot 7 with a real engine; no quiescence search yet.",
    },
    CatalogEntry {
        id: GameId::MahjongTitans,
        name: "Mahjong Titans",
        folder: "Mahjong",
        folder_alternatives: &["Mahjong Titans"],
        exe_candidates: &["Mahjong.exe"],
        certainty: Certainty::Known,
        exe_is_distinctive: false,
        native: NativeState::Recreated,
        native_module: "crate::mahjong (solvable deal, window and host)",
        recreation_rank: None,
        note: "Tile-matching solitaire: no opponent, no engine. Layouts and tile art are the work.",
    },
    CatalogEntry {
        id: GameId::PurblePlace,
        name: "Purble Place",
        folder: "Purble Place",
        folder_alternatives: &["PurblePlace"],
        exe_candidates: &["PurblePlace.exe"],
        certainty: Certainty::Known,
        exe_is_distinctive: true,
        native: NativeState::Recreated,
        native_module: "crate::purble (Comfy Cakes, Purble Shop, Purble Pairs; window and host)",
        recreation_rank: None,
        note: "Recreated in lot 7, all three mini-games, art drawn by code.",
    },
    CatalogEntry {
        id: GameId::InkBall,
        name: "InkBall",
        folder: "inkball",
        folder_alternatives: &["InkBall"],
        exe_candidates: &["inkball.exe"],
        certainty: Certainty::Known,
        exe_is_distinctive: true,
        native: NativeState::Recreated,
        native_module: "crate::inkball (Vista only; five difficulties, window and host)",
        recreation_rank: None,
        note: "Vista alone: Windows 7 dropped InkBall (measured 2026-12-19), so only the Vista look lists it.",
    },
    CatalogEntry {
        id: GameId::InternetSpades,
        name: "Internet Spades",
        folder: "Multiplayer",
        folder_alternatives: &["Internet Spades"],
        // The Zone-era name kept by Windows 7; the friendly name is a guess.
        exe_candidates: &["shvlzm.exe", "Internet Spades.exe", "Spades.exe"],
        certainty: Certainty::Typical,
        exe_is_distinctive: true,
        native: NativeState::Missing,
        native_module: "crate::spades (planned; local computer partner/opponents)",
        recreation_rank: Some(5),
        note: "Servers are dead: a detected original cannot play online. Recreate vs local AI, reusing the Hearts trick-taking table.",
    },
    CatalogEntry {
        id: GameId::InternetCheckers,
        name: "Internet Checkers",
        folder: "Multiplayer",
        folder_alternatives: &["Internet Checkers"],
        exe_candidates: &["chkrzm.exe", "Internet Checkers.exe", "Checkers.exe"],
        certainty: Certainty::Typical,
        exe_is_distinctive: true,
        native: NativeState::Missing,
        native_module: "crate::checkers (planned; local computer opponent)",
        recreation_rank: Some(4),
        note: "Servers are dead. Smallest board game of the set: rules + a modest search make a good opponent.",
    },
    CatalogEntry {
        id: GameId::InternetBackgammon,
        name: "Internet Backgammon",
        folder: "Multiplayer",
        folder_alternatives: &["Internet Backgammon"],
        exe_candidates: &["bckgzm.exe", "Internet Backgammon.exe", "Backgammon.exe"],
        certainty: Certainty::Typical,
        exe_is_distinctive: true,
        native: NativeState::Missing,
        native_module: "crate::backgammon (planned; local computer opponent)",
        recreation_rank: Some(6),
        note: "Servers are dead. Dice + doubling cube; the opponent heuristic is the hard part.",
    },
    CatalogEntry {
        id: GameId::ClassicPaint,
        name: "Classic Paint",
        // Separate download on the site; its install folder was not verified.
        folder: "Classic Paint",
        folder_alternatives: &["Paint", "MSPaint"],
        exe_candidates: &["mspaint.exe"],
        certainty: Certainty::Uncertain,
        exe_is_distinctive: false,
        native: NativeState::ClassicExists,
        native_module: "crate::paint_app (classic Paint already in the core)",
        recreation_rank: None,
        note: "Never offer System32's mspaint.exe as this: only a folder match counts.",
    },
];

/// The catalog row for `id`.
pub fn entry(id: GameId) -> &'static CatalogEntry {
    CATALOG
        .iter()
        .find(|e| e.id == id)
        .expect("every GameId has a catalog row")
}

/// Titles still waiting for a native recreation, in recommended order.
pub fn recreation_queue() -> Vec<&'static CatalogEntry> {
    let mut queue: Vec<_> = CATALOG
        .iter()
        .filter(|e| e.recreation_rank.is_some())
        .collect();
    queue.sort_by_key(|e| e.recreation_rank);
    queue
}

/// Normalize a host-supplied path for comparison only (never for launching):
/// trims space and surrounding quotes, unifies separators to `/`, collapses
/// repeats, drops a leading `./` and a trailing `/`, and lowercases.
/// Windows paths are case-insensitive, and the host may report either slash.
pub fn normalize_path(path: &str) -> String {
    let trimmed = path.trim().trim_matches('"').trim();
    let mut out = String::with_capacity(trimmed.len());
    let mut last_was_slash = false;
    for ch in trimmed.chars() {
        let ch = if ch == '\\' { '/' } else { ch };
        if ch == '/' {
            if last_was_slash {
                continue;
            }
            last_was_slash = true;
        } else {
            last_was_slash = false;
        }
        out.extend(ch.to_lowercase());
    }
    let out = out.strip_prefix("./").unwrap_or(&out).to_string();
    out.strip_suffix('/').map(str::to_string).unwrap_or(out)
}

fn components(normalized: &str) -> Vec<&str> {
    normalized.split('/').filter(|c| !c.is_empty()).collect()
}

/// How strongly `path` (already normalized) matches `entry`, if at all.
fn match_strength(entry: &CatalogEntry, normalized: &str) -> Option<MatchStrength> {
    let parts = components(normalized);
    let (exe, dirs) = parts.split_last()?;
    if !entry
        .exe_candidates
        .iter()
        .any(|c| normalize_path(c) == *exe)
    {
        return None;
    }
    let folder_matches = dirs.last().is_some_and(|parent| {
        std::iter::once(entry.folder)
            .chain(entry.folder_alternatives.iter().copied())
            .any(|f| normalize_path(f) == *parent)
    });
    if !folder_matches {
        return Some(MatchStrength::ExeOnly);
    }
    let under_microsoft_games = dirs
        .windows(2)
        .any(|w| w == ["microsoft games", dirs[dirs.len() - 1]]);
    if under_microsoft_games {
        Some(MatchStrength::PackageLayout)
    } else {
        Some(MatchStrength::FolderMatch)
    }
}

/// One detected title: what to show, what to launch, and how sure we are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetectedGame {
    pub id: GameId,
    /// The host's original path, untouched, ready to launch.
    pub launch_path: String,
    pub strength: MatchStrength,
    /// Whether the menu may offer it. A bare executable-name match is only
    /// offered when that name is distinctive (see `exe_is_distinctive`).
    pub offer_in_menu: bool,
}

/// Full detection report over the paths the host says exist, in catalog
/// order, best match per title. Includes weak matches with
/// `offer_in_menu == false` so the host can log or ask instead of guessing.
/// Pure: no disk, no network, nothing installed or downloaded.
pub fn detect_report(existing_paths: &[&str]) -> Vec<DetectedGame> {
    let normalized: Vec<String> = existing_paths.iter().map(|p| normalize_path(p)).collect();
    let mut report = Vec::new();
    for entry in CATALOG {
        let mut best: Option<(MatchStrength, usize)> = None;
        for (i, path) in normalized.iter().enumerate() {
            let Some(strength) = match_strength(entry, path) else {
                continue;
            };
            // Stronger match wins; ties go to the shorter, then the
            // lexicographically smaller path, so the choice is stable
            // whatever order the host listed the paths in.
            let better = match best {
                None => true,
                Some((best_strength, best_i)) => {
                    strength > best_strength
                        || (strength == best_strength
                            && (path.len(), path) < (normalized[best_i].len(), &normalized[best_i]))
                }
            };
            if better {
                best = Some((strength, i));
            }
        }
        if let Some((strength, i)) = best {
            report.push(DetectedGame {
                id: entry.id,
                launch_path: existing_paths[i].to_string(),
                strength,
                offer_in_menu: strength >= MatchStrength::FolderMatch || entry.exe_is_distinctive,
            });
        }
    }
    report
}

/// Only the titles the menu may offer, in catalog order.
pub fn detect(existing_paths: &[&str]) -> Vec<DetectedGame> {
    detect_report(existing_paths)
        .into_iter()
        .filter(|d| d.offer_in_menu)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_INSTALL: &[&str] = &[
        r"C:\Program Files\Microsoft Games\Solitaire\Solitaire.exe",
        r"C:\Program Files\Microsoft Games\SpiderSolitaire\SpiderSolitaire.exe",
        r"C:\Program Files\Microsoft Games\Minesweeper\Minesweeper.exe",
        r"C:\Program Files\Microsoft Games\FreeCell\FreeCell.exe",
        r"C:\Program Files\Microsoft Games\Hearts\Hearts.exe",
        r"C:\Program Files\Microsoft Games\Chess\Chess.exe",
        r"C:\Program Files\Microsoft Games\Mahjong\Mahjong.exe",
        r"C:\Program Files\Microsoft Games\Purble Place\PurblePlace.exe",
        r"C:\Program Files\Microsoft Games\Multiplayer\shvlzm.exe",
        r"C:\Program Files\Microsoft Games\Multiplayer\chkrzm.exe",
        r"C:\Program Files\Microsoft Games\Multiplayer\bckgzm.exe",
        r"C:\Program Files\Classic Paint\mspaint.exe",
    ];

    #[test]
    fn catalog_covers_eleven_games_plus_paint() {
        // Eleven Windows 7 games, Classic Paint, and Vista-only InkBall.
        assert_eq!(CATALOG.len(), 13);
        for e in CATALOG {
            assert!(!e.exe_candidates.is_empty(), "{}", e.name);
            assert_eq!(entry(e.id).name, e.name);
        }
    }

    #[test]
    fn full_install_offers_everything_at_package_strength() {
        let found = detect(FULL_INSTALL);
        assert_eq!(found.len(), 12);
        // Classic Paint is not under Microsoft Games, so it is a folder match.
        assert!(found[..11]
            .iter()
            .all(|d| d.strength == MatchStrength::PackageLayout));
        assert_eq!(found[11].id, GameId::ClassicPaint);
        assert_eq!(found[11].strength, MatchStrength::FolderMatch);
        // Launch paths are the host's originals, untouched.
        assert_eq!(found[0].launch_path, FULL_INSTALL[0]);
    }

    #[test]
    fn partial_and_empty_installs() {
        assert!(detect(&[]).is_empty());
        let found = detect(&[
            r"D:\Games\Microsoft Games\Hearts\Hearts.exe",
            r"C:\Windows\System32\notepad.exe",
        ]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, GameId::Hearts);
    }

    #[test]
    fn case_and_separators_do_not_matter() {
        let found = detect(&[
            "c:/program files/microsoft games/solitaire/SOLITAIRE.EXE",
            r"C:\\Program Files\\Microsoft Games\\FreeCell\\freecell.exe",
            "  \"C:/Program Files/Microsoft Games/Chess/Chess.exe\"  ",
        ]);
        let ids: Vec<_> = found.iter().map(|d| d.id).collect();
        assert_eq!(
            ids,
            [GameId::Solitaire, GameId::FreeCell, GameId::ChessTitans]
        );
        assert!(found
            .iter()
            .all(|d| d.strength == MatchStrength::PackageLayout));
    }

    #[test]
    fn generic_exe_names_need_the_folder() {
        // The system's own Paint and a stray Chess.exe are not the package.
        let report = detect_report(&[
            r"C:\Windows\System32\mspaint.exe",
            r"C:\Users\athrio\Downloads\Chess.exe",
            r"C:\Users\athrio\Downloads\Mahjong.exe",
        ]);
        assert_eq!(report.len(), 3);
        assert!(report.iter().all(|d| !d.offer_in_menu));
        assert!(detect(&[r"C:\Windows\System32\mspaint.exe"]).is_empty());
    }

    #[test]
    fn distinctive_exe_is_offered_from_anywhere() {
        let found = detect(&[r"E:\backup\SpiderSolitaire.exe"]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].strength, MatchStrength::ExeOnly);
        assert!(found[0].offer_in_menu);
    }

    #[test]
    fn best_match_wins_regardless_of_order() {
        let weak = r"E:\backup\Solitaire.exe";
        let strong = r"C:\Program Files\Microsoft Games\Solitaire\Solitaire.exe";
        for paths in [[weak, strong], [strong, weak]] {
            let found = detect(&paths);
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].launch_path, strong);
        }
    }

    #[test]
    fn internet_games_share_the_multiplayer_folder() {
        let found = detect(&[
            r"C:\Program Files\Microsoft Games\Multiplayer\chkrzm.exe",
            r"C:\Program Files\Microsoft Games\Multiplayer\bckgzm.exe",
        ]);
        let ids: Vec<_> = found.iter().map(|d| d.id).collect();
        assert_eq!(ids, [GameId::InternetCheckers, GameId::InternetBackgammon]);
        for id in [
            GameId::InternetSpades,
            GameId::InternetCheckers,
            GameId::InternetBackgammon,
        ] {
            assert!(entry(id).note.contains("Servers are dead"), "{id:?}");
        }
    }

    #[test]
    fn recreation_queue_is_ranked_and_complete() {
        let queue = recreation_queue();
        let names: Vec<_> = queue.iter().map(|e| e.name).collect();
        // FreeCell, Mahjong, Spider, Chess and Purble left the queue as they
        // were recreated (lots 1-2 and 7); the Internet games remain.
        assert_eq!(names, ["Internet Checkers", "Internet Spades", "Internet Backgammon"]);
        // Everything not queued already exists natively, classic or recreated.
        for e in CATALOG.iter().filter(|e| e.recreation_rank.is_none()) {
            assert_ne!(e.native, NativeState::Missing, "{}", e.name);
        }
    }

    #[test]
    fn normalize_path_unifies_forms() {
        assert_eq!(
            normalize_path(r"  C:\\Games\\Hearts\\Hearts.exe "),
            "c:/games/hearts/hearts.exe"
        );
        assert_eq!(normalize_path("./Hearts.exe/"), "hearts.exe");
    }
}
