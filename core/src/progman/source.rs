//! Where Program Manager's groups come from (Bevel95's choice: 3.1 kept its own .GRP files): the
//! Programs menu as Bevel95 reads it (`programs::Folder`) and the person's choice of what it shows
//! (`programs::Shown`, programs.txt), laid out as 3.1's Setup laid out its groups:
//!
//! - Main: File Manager (Bevel95's folder windows on the drives), Control Panel (Windows' own),
//!   MS-DOS Prompt (the command prompt), Bevel95 Settings (with 3.1's Windows Setup picture), and
//!   Read Me when there is one;
//! - Accessories: Bevel95's Notepad, Paint (named "Paintbrush", 3.1's name) and Calculator, then
//!   the rest of the Accessories folder (its folders' programs too: 3.1's groups held no folders);
//! - Games: Bevel95's Solitaire and Minesweeper (not Hearts: 3.1 had none; the person, 2026-12-12),
//!   then any other game found there;
//! - StartUp: the person's Startup folder;
//! - then one group for each other folder of the Programs menu, and "Applications" for the programs
//!   that stand in the Programs menu itself (3.1's Setup made a group of that name).
//!
//! The platform supplies Bevel95's own entries (it knows their files) and reads the pictures.

use crate::fb::Icon;
use crate::programs::{ACCESSORIES, Folder, Shown, Ticked, place};

use super::{APPLICATIONS, GAMES, MAIN, STARTUP};

/// Where an entry's picture comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum Picture {
    /// One of 3.1's own (`win31::program_picture`).
    Art(&'static str),
    /// A picture already made (Hearts': its own, reduced to 3.1's 16 colors).
    Ready(Icon),
    /// The file's own picture, read by the platform and reduced to 3.1's 16 colors.
    FromFile,
}

/// An entry of a group before its picture is read.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub target: String,
    pub picture: Picture,
    /// Its place in the Programs menu as programs.txt names it (for the ticked programs), if it has
    /// one there.
    pub place: Option<String>,
}

impl Entry {
    pub fn new(name: &str, target: &str, picture: Picture, place: Option<&str>) -> Entry {
        Entry { name: name.to_string(), target: target.to_string(), picture, place: place.map(str::to_string) }
    }
}

/// The Programs menu's Startup folder (today's name; 3.1 called the group "StartUp").
const STARTUP_FOLDER: &str = "Startup";

/// Every program in `folder` and its folders, with its place under `above`.
fn flatten(folder: &Folder, above: &mut Vec<String>, out: &mut Vec<(String, String, String)>) {
    for item in &folder.items {
        let names: Vec<&str> = above.iter().map(String::as_str).collect();
        out.push((item.name.clone(), item.target.clone(), place(&names, &item.name)));
    }
    for inner in &folder.folders {
        above.push(inner.name.clone());
        flatten(inner, above, out);
        above.pop();
    }
}

/// The groups: `main`, `accessories` and `games` are Bevel95's own entries for those groups; the
/// rest comes from `tree` as `shown` (and `ticked`, with `Shown::Ticked`) lets it.
pub fn plan(tree: &Folder, main: Vec<Entry>, accessories: Vec<Entry>, games: Vec<Entry>, shown: Shown, ticked: Option<&Ticked>) -> Vec<(String, Vec<Entry>)> {
    let keep_found = |p: &str| match shown {
        Shown::Everything => true,
        Shown::Classic => false,
        Shown::Ticked => ticked.is_none_or(|t| t.contains(p)),
    };
    let keep_own = |e: &Entry| shown != Shown::Ticked || e.place.as_deref().is_none_or(|p| ticked.is_none_or(|t| t.contains(p)));
    let found = |folder: Option<&Folder>, path: &[&str], skip: &[&str]| -> Vec<Entry> {
        let Some(folder) = folder else { return Vec::new() };
        let mut all = Vec::new();
        let mut above: Vec<String> = path.iter().map(|s| s.to_string()).collect();
        flatten(folder, &mut above, &mut all);
        all.into_iter()
            .filter(|(_, _, p)| keep_found(p) && !skip.iter().any(|s| p.to_lowercase().starts_with(&s.to_lowercase())))
            .map(|(name, target, p)| Entry { name, target, picture: Picture::FromFile, place: Some(p) })
            .collect()
    };
    let top = |name: &str| tree.folders.iter().find(|f| f.name.eq_ignore_ascii_case(name));
    let mut groups: Vec<(String, Vec<Entry>)> = Vec::new();
    groups.push((MAIN.to_string(), main.into_iter().filter(keep_own).collect()));
    let accessories_folder = top(ACCESSORIES);
    let games_skip = format!("{ACCESSORIES}\\{GAMES}\\");
    let mut acc: Vec<Entry> = accessories.into_iter().filter(keep_own).collect();
    acc.extend(found(accessories_folder, &[ACCESSORIES], &[&games_skip]));
    groups.push((ACCESSORIES.to_string(), acc));
    // Only what 3.1 had (2026-12-12: no Hearts), whatever the caller or a saved state names.
    let in_31 = |e: &Entry| crate::programs::offered_in_31(e.target.rsplit(['\\', '/']).next().unwrap_or(&e.target));
    let mut game_list: Vec<Entry> = games.into_iter().filter(keep_own).filter(in_31).collect();
    let inner_games = accessories_folder.and_then(|a| a.folders.iter().find(|f| f.name.eq_ignore_ascii_case(GAMES)));
    game_list.extend(found(inner_games, &[ACCESSORIES, GAMES], &[]));
    game_list.extend(found(top(GAMES), &[GAMES], &[]));
    groups.push((GAMES.to_string(), game_list));
    groups.push((STARTUP.to_string(), found(top(STARTUP_FOLDER), &[STARTUP_FOLDER], &[])));
    for folder in &tree.folders {
        let name = folder.name.as_str();
        if [ACCESSORIES, GAMES, STARTUP_FOLDER].iter().any(|n| n.eq_ignore_ascii_case(name)) {
            continue;
        }
        let entries = found(Some(folder), &[name], &[]);
        if !entries.is_empty() {
            groups.push((name.to_string(), entries));
        }
    }
    let loose: Vec<Entry> = tree
        .items
        .iter()
        .filter(|i| keep_found(&i.name))
        .map(|i| Entry { name: i.name.clone(), target: i.target.clone(), picture: Picture::FromFile, place: Some(i.name.clone()) })
        .collect();
    if !loose.is_empty() {
        groups.push((APPLICATIONS.to_string(), loose));
    }
    groups
}

/// What the Exit Windows box says (3.1's words, capture 12). In Bevel95 its OK switches to
/// Windows' own taskbar (the bar's Switch to Windows taskbar), nothing more: the Windows session
/// goes on.
pub const EXIT_TEXT: &str = "This will end your Windows session.";

/// About Program Manager's text (PROVISIONAL: capture S12 shows 3.1's box with the Microsoft
/// Windows logo, the licence lines and the memory; Bevel95's says what it is, and the memory).
pub fn about_text(version: &str, free_kib: Option<u64>) -> String {
    let mut t = format!("{} Program Manager\nVersion {version}\nIn the look of Windows 3.1", crate::about::NAME);
    if let Some(k) = free_kib {
        t.push_str(&format!("\n\nMemory:  {} KB Free", group_thousands(k)));
    }
    t
}

/// 50432 as "50,432" (capture S12).
fn group_thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::Item;

    fn tree() -> Folder {
        let mut root = Folder::default();
        root.add(&[ACCESSORIES], Item { name: "Snipping Tool".into(), target: "s.lnk".into() });
        root.add(&[ACCESSORIES, "System Tools"], Item { name: "Character Map".into(), target: "c.lnk".into() });
        root.add(&[ACCESSORIES, GAMES], Item { name: "Pinball".into(), target: "p.lnk".into() });
        root.add(&["Startup"], Item { name: "Clock".into(), target: "k.lnk".into() });
        root.add(&["Office"], Item { name: "Word".into(), target: "w.lnk".into() });
        root.add(&["Empty"], Item { name: "Gone".into(), target: "g.lnk".into() });
        root.add(&[], Item { name: "Browser".into(), target: "b.lnk".into() });
        root.sort();
        root
    }

    fn own(name: &str, art: &'static str, place: &str) -> Entry {
        Entry::new(name, name, Picture::Art(art), Some(place))
    }

    #[test]
    fn the_groups_are_3_1s_then_the_menus_folders() {
        let main = vec![own("File Manager", "program/winfile", "Windows Explorer")];
        let acc = vec![own("Notepad", "program/notepad", "Accessories\\Notepad")];
        let games = vec![own("Solitaire", "program/sol", "Accessories\\Games\\Solitaire")];
        let g = plan(&tree(), main, acc, games, Shown::Everything, None);
        let names: Vec<&str> = g.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Main", "Accessories", "Games", "StartUp", "Empty", "Office", "Applications"]);
        let acc: Vec<&str> = g[1].1.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(acc, ["Notepad", "Snipping Tool", "Character Map"], "the folders flattened, the games apart");
        let games: Vec<&str> = g[2].1.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(games, ["Solitaire", "Pinball"]);
        assert_eq!(g[3].1[0].name, "Clock");
    }

    #[test]
    fn the_persons_choice_is_kept() {
        let acc = vec![own("Notepad", "program/notepad", "Accessories\\Notepad")];
        let g = plan(&tree(), Vec::new(), acc.clone(), Vec::new(), Shown::Classic, None);
        let names: Vec<&str> = g.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Main", "Accessories", "Games", "StartUp"], "only Bevel95's own");
        assert_eq!(g[1].1.len(), 1);
        let ticked = Ticked::parse("Office\\Word\nBrowser\n");
        let g = plan(&tree(), Vec::new(), acc, Vec::new(), Shown::Ticked, Some(&ticked));
        let names: Vec<&str> = g.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Main", "Accessories", "Games", "StartUp", "Office", "Applications"]);
        assert!(g[1].1.is_empty(), "Notepad not ticked");
    }

    /// 3.1 had no Hearts (2026-12-12): Bevel95's Hearts is never in the Games group, even when the
    /// caller hands it over; the other games stay; elsewhere Hearts is offered as before.
    #[test]
    fn the_games_group_has_no_hearts() {
        let games = vec![
            own("Solitaire", "program/sol", "Accessories\\Games\\Solitaire"),
            own("Minesweeper", "program/winmine", "Accessories\\Games\\Minesweeper"),
            Entry::new("Hearts", "C:\\Bevel95\\programs\\hearts.exe", Picture::FromFile, Some("Accessories\\Games\\Hearts")),
        ];
        let g = plan(&tree(), Vec::new(), Vec::new(), games, Shown::Everything, None);
        let names: Vec<&str> = g[2].1.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Solitaire", "Minesweeper", "Pinball"]);
        assert!(!crate::programs::offered_in_31("HEARTS.EXE") && crate::programs::offered_in_31("minefield.exe"));
        let mut root = Folder::default();
        crate::programs::add_own_programs_under(&mut root, crate::theme::Era::Win95, true, |p| Some(p.file.to_string()));
        let mut all = Vec::new();
        flatten(&root, &mut Vec::new(), &mut all);
        assert!(all.iter().all(|(n, ..)| n != "Hearts") && all.iter().any(|(n, ..)| n == "Solitaire"), "3.1's list");
        let mut root = Folder::default();
        crate::programs::add_own_programs(&mut root, crate::theme::Era::Win95, |p| Some(p.file.to_string()));
        let mut all = Vec::new();
        flatten(&root, &mut Vec::new(), &mut all);
        assert!(all.iter().any(|(n, ..)| n == "Hearts"), "95's list keeps it");
    }

    #[test]
    fn about_says_what_it_is() {
        assert_eq!(group_thousands(50432), "50,432");
        assert!(about_text("0.1.14", Some(1234567)).contains("1,234,567 KB Free"));
    }
}
