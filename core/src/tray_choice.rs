//! Which notification icons show (GitHub issue 13; the owner, 2026-12-03: "hiding certain icons
//! if it were in a settings area rather than make the system tray menus less faithful").
//!
//! One remembered list for every look: per icon one of three choices, the look's own rule
//! (`Choice::Default`), always shown, or hidden. What each look then does with a choice is its
//! `Rule`: the 95, 98 and 2000 looks had no hiding at all, so by default every icon shows and a
//! hidden one is simply not drawn; Windows XP hid inactive icons behind its round arrow ("Hide
//! inactive icons", ticked by default); a fresh Windows 7 put every program's icon into the box its
//! arrow opens.
//!
//! An icon is known by what it is, never by where it is: its GUID where the program gave one, else
//! its program's file (in a normal form that survives an update: `program_key`) and its number;
//! not its place or its tooltip (`Identity`). The list is kept in `FILE` in the data folder,
//! written whole and never replaced unread (the platform's `state_file`); it holds the names of
//! the person's programs, so nothing of it is ever logged.

use std::collections::HashMap;

/// The state file's name in Bevel95's data folder.
pub const FILE: &str = "notification-icons.txt";
/// Its first line (a file without it is not Bevel95's: kept as it is, never written).
pub const HEADER: &str = "Bevel95 notification icons 1";
/// A file larger than this is not read at all: treated as one that cannot be read (kept as it is,
/// never written, nothing hidden). A line is about 100 to 300 bytes: room for thousands of icons.
pub const MAX_FILE_BYTES: u64 = 1 << 20;

/// Under the XP style, an icon counts as inactive once it has had no click and no change of its
/// picture or tooltip for this long (PROVISIONAL: XP's own time was not measured; Microsoft's
/// documentation only says "icons that you have not used recently").
pub const XP_INACTIVE_AFTER_MS: u64 = 60_000;
/// Under the XP style, the opened area closes again this long after the pointer last was over the
/// notification area (PROVISIONAL: not measured on the XP PC).
pub const XP_OPEN_FOR_MS: u64 = 5_000;

/// What the person chose for one icon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    /// The look's own rule (XP's "Hide when inactive").
    #[default]
    Default,
    /// Always shown (XP's "Always show"; on 7's bar, not in the box).
    Show,
    /// Hidden (XP's "Always hide"; in 7's box; not drawn in the classic looks).
    Hide,
}

impl Choice {
    fn word(self) -> &'static str {
        match self {
            Choice::Default => "default",
            Choice::Show => "show",
            Choice::Hide => "hide",
        }
    }
}

/// An icon's own id within its program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconId {
    /// The GUID the program gave it (NIF_GUID), as Windows keeps it (little-endian fields).
    Guid([u8; 16]),
    /// Its number (the uID of Shell_NotifyIcon) when it has no GUID.
    Number(u32),
}

/// What an icon is. An icon with a GUID is that GUID, whatever program shows it (a GUID is made to
/// be one of a kind in the world; Windows itself knows such an icon by it): so it stays the same
/// icon across updates and moves, and can be chosen even when Windows will not say whose it is.
/// An icon without one is its program's file, in `program_key`'s normal form, and its number.
/// Two identities are equal when their `key` and `id` are; `program` is only the path last seen
/// (for the program's name and picture, and the file).
#[derive(Clone, Debug)]
pub struct Identity {
    /// The program's full path as Windows gave it last ("" when it would not say).
    pub program: String,
    /// `program_key(program)`, or "" for an icon with a GUID.
    key: String,
    pub id: IconId,
}

impl PartialEq for Identity {
    fn eq(&self, other: &Identity) -> bool {
        self.id == other.id && self.key == other.key
    }
}

impl Eq for Identity {}

impl std::hash::Hash for Identity {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key.hash(state);
        self.id.hash(state);
    }
}

impl Identity {
    /// The identity of an icon of `program` with `guid` (all zeros: none) and `number`.
    pub fn new(program: &str, guid: [u8; 16], number: u32) -> Identity {
        let program = program.trim().to_string();
        let (id, key) = if guid == [0; 16] { (IconId::Number(number), program_key(&program)) } else { (IconId::Guid(guid), String::new()) };
        Identity { program, key, id }
    }

    /// The program's part of the identity: `program_key` of its path, "" for an icon with a GUID.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Whether an icon of `program` with `guid` and `number` could be chosen: one with a GUID
    /// always, one without only when Windows said whose it is.
    pub fn possible(program: &str, guid: [u8; 16]) -> bool {
        guid != [0; 16] || !program.trim().is_empty()
    }

    /// One of Bevel95's own icons (its network's, its battery's: `n`) as Windows 7's dragging keeps
    /// it (no program's: never among the programs' icons listed, never dropped as gone).
    pub fn own(n: u32) -> Identity {
        Identity { program: String::new(), key: String::new(), id: IconId::Number(n) }
    }

    /// Whether it is one of Bevel95's own icons (`own`): a number with no program, which no other
    /// icon is (`possible`).
    pub fn is_own(&self) -> bool {
        self.key.is_empty() && matches!(self.id, IconId::Number(_))
    }

    /// The same icon.
    pub fn same(&self, other: &Identity) -> bool {
        self == other
    }
}

/// A program's path in the normal form that identifies it across updates (lower case, `\` only):
///
/// - A Store (MSIX) app, `...\WindowsApps\<Name>_<Version>_<Arch>_<Resource>_<Publisher>\rest`,
///   is `package:<Name>_<Publisher>\rest`: its package family name (what Windows calls the app
///   by, whatever its version and wherever its packages are kept) and the file within it.
/// - Any other path has each FOLDER whose name is a version, digits with at least one dot,
///   alone or after `app-` or `v` (`app-1.0.9010` of Squirrel's installs: Discord, Slack,
///   GitHub Desktop; `120.0.6099.71`; `v2.3`), written `*`.
///
/// Deliberately not covered: a version inside a longer folder name (`jdk-17.0.2`, `Python311`,
/// `Office16`), a version in the file's own name, and a program that moves to another folder
/// entirely at an update; such an icon starts again from the look's rule after the update, and
/// its old row goes when its file is gone (`Choices::prune`). Two versions of one program
/// installed side by side are one program here.
pub fn program_key(program: &str) -> String {
    let lower = program.trim().to_lowercase().replace('/', "\\");
    let parts: Vec<&str> = lower.split('\\').collect();
    if let Some(at) = parts.iter().position(|p| *p == "windowsapps")
        && at + 2 < parts.len()
        && let Some(family) = package_family(parts[at + 1])
    {
        return format!("package:{family}\\{}", parts[at + 2..].join("\\"));
    }
    let last = parts.len().saturating_sub(1);
    let parts: Vec<&str> = parts.iter().enumerate().map(|(k, p)| if k < last && is_version_folder(p) { "*" } else { p }).collect();
    parts.join("\\")
}

/// A package's full name (`Name_Version_Arch_Resource_Publisher`, the resource often empty) as its
/// family name (`Name_Publisher`); `None` for anything else.
pub fn package_family(full_name: &str) -> Option<String> {
    let f: Vec<&str> = full_name.split('_').collect();
    let [name, version, arch, _resource, publisher] = f[..] else { return None };
    let version_ok = version.split('.').count() >= 2 && version.split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let arch_ok = matches!(arch, "x86" | "x64" | "arm" | "arm64" | "neutral");
    let publisher_ok = publisher.len() == 13 && publisher.bytes().all(|b| b.is_ascii_alphanumeric());
    (!name.is_empty() && version_ok && arch_ok && publisher_ok).then(|| format!("{name}_{publisher}"))
}

/// A folder name that is a version (see `program_key`; any case).
pub fn is_version_folder(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let rest = lower.strip_prefix("app-").or_else(|| lower.strip_prefix('v')).unwrap_or(&lower);
    rest.split('.').count() >= 2 && rest.split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether `program` is a path `program_key` changed (a Store app's or one with a version folder):
/// such a program's file may be gone after an update while the program itself is still there.
pub fn has_version(program: &str) -> bool {
    program_key(program) != program.trim().to_lowercase().replace('/', "\\")
}

/// One remembered choice, with the program's name as it was last seen (for the list of icons whose
/// program is not running now).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub who: Identity,
    pub choice: Choice,
    pub name: String,
}

/// The remembered list. Only `Show` and `Hide` are kept: `Default` is no line at all. Looked up
/// through an index by the program's key and the icon's id, so that the paint asks it without
/// copying or lowering any text (the review of 2026-12-04, finding 5). Beside the choices, the
/// order Windows 7's bar and box show the icons in, once one was dragged (`order`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choices {
    entries: Vec<Entry>,
    index: HashMap<String, HashMap<IconId, usize>>,
    order: Vec<Identity>,
}

/// A GUID in its usual written form (as `tray::guid_text`).
pub fn guid_text(g: &[u8; 16]) -> String {
    let d1 = u32::from_le_bytes([g[0], g[1], g[2], g[3]]);
    let d2 = u16::from_le_bytes([g[4], g[5]]);
    let d3 = u16::from_le_bytes([g[6], g[7]]);
    format!(
        "{d1:08x}-{d2:04x}-{d3:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g[8], g[9], g[10], g[11], g[12], g[13], g[14], g[15]
    )
}

/// `guid_text` read back.
pub fn parse_guid(text: &str) -> Option<[u8; 16]> {
    let hex: String = text.chars().filter(|&c| c != '-').collect();
    if hex.len() != 32 || text.len() != 36 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok();
    let raw: Vec<u8> = (0..16).map(byte).collect::<Option<_>>()?;
    let mut g = [0u8; 16];
    // The first three fields are written as numbers, kept little-endian.
    g[..4].copy_from_slice(&[raw[3], raw[2], raw[1], raw[0]]);
    g[4..6].copy_from_slice(&[raw[5], raw[4]]);
    g[6..8].copy_from_slice(&[raw[7], raw[6]]);
    g[8..].copy_from_slice(&raw[8..]);
    Some(g)
}

fn id_text(id: IconId) -> String {
    match id {
        IconId::Guid(g) => format!("guid:{}", guid_text(&g)),
        IconId::Number(n) => format!("id:{n}"),
    }
}

fn clean(text: &str) -> String {
    text.chars().map(|c| if c == '\t' || c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string()
}

impl Choices {
    /// Reads the file's text. `None`: a text that is not Bevel95's list (no header): it is kept as
    /// it is and never written over. An empty text is an empty list. Lines it does not know are
    /// skipped; of two lines for one icon the later one counts. Lines written before identities
    /// had a normal form (the first build of 2026-12-04) hold a full path and are read the same
    /// way: their key is worked out from it here.
    pub fn parse(text: &str) -> Option<Choices> {
        let mut lines = text.lines();
        match lines.next().map(str::trim) {
            None | Some("") if text.trim().is_empty() => return Some(Choices::default()),
            Some(HEADER) => {}
            _ => return None,
        }
        let mut list = Choices::default();
        for line in lines {
            let mut f = line.split('\t');
            let (Some(word), Some(id), Some(program)) = (f.next(), f.next(), f.next()) else { continue };
            let name = f.next().unwrap_or("").to_string();
            let choice = match word {
                "show" => Some(Choice::Show),
                "hide" => Some(Choice::Hide),
                "order" => None,
                _ => continue,
            };
            let id = if let Some(g) = id.strip_prefix("guid:") {
                match parse_guid(g) {
                    Some(g) => IconId::Guid(g),
                    None => continue,
                }
            } else if let Some(n) = id.strip_prefix("id:") {
                match n.parse() {
                    Ok(n) => IconId::Number(n),
                    Err(_) => continue,
                }
            } else {
                continue;
            };
            let who = match id {
                IconId::Guid(g) => Identity::new(program, g, 0),
                IconId::Number(n) if !program.trim().is_empty() => Identity::new(program, [0; 16], n),
                IconId::Number(n) => Identity::own(n),
            };
            match choice {
                Some(choice) => list.put(Entry { who, choice, name }),
                None if !list.order.contains(&who) => list.order.push(who),
                None => {}
            }
        }
        Some(list)
    }

    /// The remembered choices, in the order they were first made.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// How many choices are remembered.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// No choice is remembered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn at(&self, key: &str, id: IconId) -> Option<usize> {
        self.index.get(key).and_then(|ids| ids.get(&id)).copied()
    }

    /// Adds `e`, or puts it in the place of the one entry for the same icon.
    fn put(&mut self, e: Entry) {
        match self.at(e.who.key(), e.who.id) {
            Some(i) => self.entries[i] = e,
            None => {
                self.index.entry(e.who.key().to_string()).or_default().insert(e.who.id, self.entries.len());
                self.entries.push(e);
            }
        }
    }

    fn reindex(&mut self) {
        self.index.clear();
        for (i, e) in self.entries.iter().enumerate() {
            self.index.entry(e.who.key().to_string()).or_default().insert(e.who.id, i);
        }
    }

    /// The file's text.
    pub fn text(&self) -> String {
        let mut out = format!("{HEADER}\n");
        for e in self.entries.iter().filter(|e| e.choice != Choice::Default) {
            let id = id_text(e.who.id);
            out.push_str(&format!("{}\t{id}\t{}\t{}\n", e.choice.word(), clean(&e.who.program), clean(&e.name)));
        }
        for who in &self.order {
            out.push_str(&format!("order\t{}\t{}\n", id_text(who.id), clean(&who.program)));
        }
        out
    }

    /// Where the icon with the program's `key` and `id` stands in the order Windows 7's bar and box
    /// show the icons in (`None`: not in it; such icons come after, in the order they arrived).
    pub fn order_of(&self, key: &str, id: IconId) -> Option<usize> {
        self.order.iter().position(|w| w.id == id && w.key == key)
    }

    /// The order the icons now take (an icon was dragged): `shown` as they are now, those
    /// remembered and not among them after, as they were.
    pub fn set_order(&mut self, shown: &[Identity]) {
        let rest = self.order.iter().filter(|w| !shown.contains(w)).cloned();
        self.order = shown.iter().cloned().chain(rest).collect();
    }

    /// The choice for an icon (`Default` when the list does not name it).
    pub fn choice(&self, who: &Identity) -> Choice {
        self.choice_by(who.key(), who.id)
    }

    /// The choice for the icon with the program's `key` (`Identity::key`) and `id`: two lookups,
    /// nothing copied (what the bar's paint asks for every icon).
    pub fn choice_by(&self, key: &str, id: IconId) -> Choice {
        self.at(key, id).map_or(Choice::Default, |i| self.entries[i].choice)
    }

    /// Sets an icon's choice (`Default` takes its line away); `name` is its program's name now.
    pub fn set(&mut self, who: &Identity, name: &str, choice: Choice) {
        if choice != Choice::Default {
            self.put(Entry { who: who.clone(), choice, name: name.to_string() });
        } else if let Some(i) = self.at(who.key(), who.id) {
            self.entries.remove(i);
            self.reindex();
        }
    }

    /// XP's Restore Defaults: every icon back to the look's own rule.
    pub fn restore_defaults(&mut self) {
        self.entries.clear();
        self.index.clear();
    }

    /// The remembered icons that are not among `present` (their program is not running now).
    pub fn past<'a>(&'a self, present: &'a [Identity]) -> impl Iterator<Item = &'a Entry> + 'a {
        let present: std::collections::HashSet<&Identity> = present.iter().collect();
        self.entries.iter().filter(move |e| !present.contains(&e.who) && !e.who.is_own())
    }

    /// Before the list is shown or saved: a remembered icon now `present` takes the path its
    /// program has now (an updated program's new folder); one not present whose program file is
    /// gone (`still_there` false: uninstalled, or an old version's folder) is dropped. Never one
    /// whose program merely is not running, nor one whose program Windows did not name. Answers
    /// how many were dropped.
    pub fn prune(&mut self, present: &[Identity], still_there: impl Fn(&str) -> bool) -> usize {
        let present: HashMap<&Identity, &Identity> = present.iter().map(|p| (p, p)).collect();
        let before = self.entries.len();
        for e in &mut self.entries {
            if let Some(now) = present.get(&e.who)
                && !now.program.is_empty()
            {
                e.who.program.clone_from(&now.program);
            }
        }
        self.entries.retain(|e| present.contains_key(&e.who) || e.who.program.is_empty() || still_there(&e.who.program));
        self.order.retain(|w| present.contains_key(w) || w.program.is_empty() || still_there(&w.program));
        let dropped = before - self.entries.len();
        if dropped > 0 {
            self.reindex();
        }
        dropped
    }
}

/// What a look does with a choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Windows 95, 98 and 2000: no hiding; a hidden icon is not drawn and takes no room.
    Classic,
    /// Windows XP: behind the round arrow; by default hidden while inactive when Taskbar
    /// Properties' "Hide inactive icons" is ticked.
    Xp { hide_inactive: bool },
    /// Windows 7: in the box the arrow opens; by default every program's icon is there.
    Seven,
}

impl Rule {
    /// Whether an icon with `choice` is hidden (not on the bar), `inactive` saying whether it has
    /// been inactive for long enough (XP's rule only). Under XP with Hide inactive icons unticked
    /// nothing is hidden, "Always hide" icons neither (XP showed every icon then and greyed
    /// Customize...); the choices stay remembered for when it is ticked again.
    pub fn hides(self, choice: Choice, inactive: bool) -> bool {
        match (choice, self) {
            (_, Rule::Xp { hide_inactive: false }) => false,
            (Choice::Show, _) => false,
            (Choice::Hide, _) => true,
            (Choice::Default, Rule::Classic) => false,
            (Choice::Default, Rule::Xp { .. }) => inactive,
            (Choice::Default, Rule::Seven) => true,
        }
    }

    /// A tick box "show" in Bevel95's own list (the classic looks and 7): ticked while the icon
    /// shows when it is active.
    pub fn ticked(self, choice: Choice) -> bool {
        !self.hides(choice, false)
    }

    /// The choice a tick box sets: the look's own rule where that gives what the box says, else
    /// the explicit choice (so a classic list ticked back leaves no line, and 7's unticked one
    /// neither).
    pub fn choice_for(self, ticked: bool) -> Choice {
        if self.ticked(Choice::Default) == ticked {
            Choice::Default
        } else if ticked {
            Choice::Show
        } else {
            Choice::Hide
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUID: [u8; 16] = [0x73, 0xae, 0x20, 0x78, 0xe3, 0x23, 0x29, 0x42, 0x82, 0xc1, 0xe4, 0x1c, 0xb6, 0x7d, 0x5b, 0x9c];

    #[test]
    fn the_three_choices_under_each_looks_rule() {
        let xp = Rule::Xp { hide_inactive: true };
        let xp_off = Rule::Xp { hide_inactive: false };
        for inactive in [false, true] {
            for rule in [Rule::Classic, xp, Rule::Seven] {
                assert!(!rule.hides(Choice::Show, inactive), "{rule:?}: shown is shown");
                assert!(rule.hides(Choice::Hide, inactive), "{rule:?}: hidden is hidden");
            }
            assert!(!Rule::Classic.hides(Choice::Default, inactive), "95, 98, 2000: every icon shows");
            assert!(Rule::Seven.hides(Choice::Default, inactive), "7: every program's icon in the box");
            for choice in [Choice::Default, Choice::Show, Choice::Hide] {
                assert!(!xp_off.hides(choice, inactive), "XP without Hide inactive icons: every icon shown, {choice:?} too");
            }
        }
        assert!(!xp.hides(Choice::Default, false) && xp.hides(Choice::Default, true), "XP: hidden while inactive");
    }

    #[test]
    fn a_tick_box_sets_the_looks_rule_where_it_agrees() {
        assert_eq!(Rule::Classic.choice_for(true), Choice::Default);
        assert_eq!(Rule::Classic.choice_for(false), Choice::Hide);
        assert_eq!(Rule::Seven.choice_for(true), Choice::Show);
        assert_eq!(Rule::Seven.choice_for(false), Choice::Default);
        assert!(Rule::Classic.ticked(Choice::Show) && !Rule::Seven.ticked(Choice::Default));
    }

    #[test]
    fn an_icon_is_known_by_its_program_and_id_not_its_place_or_tooltip() {
        let mut c = Choices::default();
        let a = Identity::new(r"C:\Programs\Chat\chat.exe", [0; 16], 1);
        c.set(&a, "Chat", Choice::Hide);
        // The program restarted: a new window, the same file and number (the path's case aside).
        assert_eq!(c.choice(&Identity::new(r"c:\programs\chat\CHAT.EXE", [0; 16], 1)), Choice::Hide);
        // Its second icon is another one.
        assert_eq!(c.choice(&Identity::new(r"C:\Programs\Chat\chat.exe", [0; 16], 2)), Choice::Default);
        // Another program's icon 1 is another one.
        assert_eq!(c.choice(&Identity::new(r"C:\Programs\Mail\mail.exe", [0; 16], 1)), Choice::Default);
        // An icon with a GUID is known by it, whatever number it has this time.
        let g = Identity::new(r"C:\Windows\explorer.exe", GUID, 100);
        c.set(&g, "Windows Explorer", Choice::Show);
        assert_eq!(c.choice(&Identity::new(r"C:\Windows\explorer.exe", GUID, 7)), Choice::Show);
        assert_eq!(c.choice(&Identity::new(r"C:\Windows\explorer.exe", [0; 16], 100)), Choice::Default);
        // Back to the rule: the line goes.
        c.set(&a, "Chat", Choice::Default);
        assert_eq!(c.len(), 1);
        // A GUID is the icon whatever program Windows names, none included.
        assert_eq!(c.choice(&Identity::new("", GUID, 1)), Choice::Show);
        assert_eq!(c.choice(&Identity::new(r"C:\Other\other.exe", GUID, 1)), Choice::Show);
        assert!(Identity::possible("", GUID) && !Identity::possible("  ", [0; 16]));
    }

    #[test]
    fn a_store_app_is_known_by_its_package_family_across_updates() {
        let old = r"C:\Program Files\WindowsApps\Microsoft.Chat_1.2.3.0_x64__8wekyb3d8bbwe\App\Chat.exe";
        let new = r"C:\Program Files\WindowsApps\Microsoft.Chat_1.3.0.0_x64__8wekyb3d8bbwe\App\Chat.exe";
        assert_eq!(program_key(old), r"package:microsoft.chat_8wekyb3d8bbwe\app\chat.exe");
        assert_eq!(Identity::new(old, [0; 16], 1), Identity::new(new, [0; 16], 1));
        // Kept on another drive, as a neutral package, with a resource id: the same family.
        assert_eq!(program_key(r"D:\WindowsApps\Microsoft.Chat_1.4.0.0_neutral_split.scale-100_8wekyb3d8bbwe\App\Chat.exe"), program_key(old));
        // Another publisher, another file in the package: another program.
        assert_ne!(program_key(r"C:\Program Files\WindowsApps\Microsoft.Chat_1.2.3.0_x64__0000000000000\App\Chat.exe"), program_key(old));
        assert_ne!(program_key(r"C:\Program Files\WindowsApps\Microsoft.Chat_1.2.3.0_x64__8wekyb3d8bbwe\App\Helper.exe"), program_key(old));
        // A folder called WindowsApps that does not hold a package: an ordinary path.
        assert_eq!(program_key(r"C:\Users\someone\AppData\Local\Microsoft\WindowsApps\winget.exe"), r"c:\users\someone\appdata\local\microsoft\windowsapps\winget.exe");
        assert!(has_version(old) && !has_version(r"C:\Programs\Chat\chat.exe"));
        assert_eq!(package_family("Microsoft.Chat_1.2.3.0_x64__8wekyb3d8bbwe").as_deref(), Some("Microsoft.Chat_8wekyb3d8bbwe"));
        assert_eq!(package_family("Microsoft.Chat_x64__8wekyb3d8bbwe"), None);
    }

    #[test]
    fn a_version_folder_does_not_make_a_new_program() {
        // Squirrel's installs (Discord, Slack, GitHub Desktop) and version folders like Chrome's.
        let a = r"C:\Users\someone\AppData\Local\Discord\app-1.0.9010\Discord.exe";
        let b = r"C:\Users\someone\AppData\Local\Discord\app-1.0.9011\Discord.exe";
        assert_eq!(program_key(a), r"c:\users\someone\appdata\local\discord\*\discord.exe");
        assert_eq!(Identity::new(a, [0; 16], 1), Identity::new(b, [0; 16], 1));
        assert_eq!(program_key(r"C:\Apps\Tool\120.0.6099.71\tool.exe"), r"c:\apps\tool\*\tool.exe");
        assert_eq!(program_key(r"C:\Apps\Tool\v2.3\tool.exe"), r"c:\apps\tool\*\tool.exe");
        // Not versions: a single number, a version inside a longer name, the file's own name.
        for path in [r"C:\Apps\Office16\word.exe", r"C:\Apps\2\tool.exe", r"C:\Apps\jdk-17.0.2\bin\java.exe", r"C:\Apps\Tool\tool-1.2.exe", r"C:\Apps\app-\x.exe"] {
            assert!(!has_version(path), "{path}");
        }
        // A line written by the first build (a full path) still finds the updated program.
        let text = format!("{HEADER}\nhide\tid:1\t{a}\tDiscord\n");
        assert_eq!(Choices::parse(&text).unwrap().choice(&Identity::new(b, [0; 16], 1)), Choice::Hide);
    }

    #[test]
    fn past_rows_go_only_when_their_program_file_is_gone() {
        let old = r"C:\Users\someone\AppData\Local\Discord\app-1.0.9010\Discord.exe";
        let new = r"C:\Users\someone\AppData\Local\Discord\app-1.0.9011\Discord.exe";
        let mut c = Choices::default();
        c.set(&Identity::new(old, [0; 16], 1), "Discord", Choice::Show);
        c.set(&Identity::new(r"C:\Gone\gone.exe", [0; 16], 1), "Gone", Choice::Hide);
        c.set(&Identity::new(r"C:\Asleep\asleep.exe", [0; 16], 1), "Asleep", Choice::Hide);
        c.set(&Identity::new("", GUID, 1), "", Choice::Hide);
        let there = |p: &str| p.eq_ignore_ascii_case(r"C:\Asleep\asleep.exe") || p.eq_ignore_ascii_case(new);
        // Discord runs updated: its row takes the new path; the old folder being gone does not count.
        let present = [Identity::new(new, [0; 16], 1)];
        assert_eq!(c.prune(&present, there), 1, "only the uninstalled program's row");
        let names: Vec<&str> = c.entries().iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Discord", "Asleep", ""]);
        assert_eq!(c.entries()[0].who.program, new);
        assert_eq!(c.choice(&Identity::new(r"C:\Asleep\asleep.exe", [0; 16], 1)), Choice::Hide, "the index follows");
        // Not running and its folder gone: its row goes too (the platform's `still_there` looks
        // for another version's folder first).
        assert_eq!(c.prune(&[], |_| false), 2);
        assert_eq!(c.len(), 1, "the GUID row whose program was never named stays");
    }

    #[test]
    fn a_huge_list_is_read_in_one_pass() {
        // The review's case: many lines of number 1 with different paths (each compared with every
        // earlier one before: billions of comparisons).
        let mut text = format!("{HEADER}\n");
        for k in 0..50_000 {
            text.push_str(&format!("hide\tid:1\tC:\\P{k}\\p.exe\tP\n"));
        }
        text.push_str("show\tid:1\tC:\\P7\\p.exe\tP\n");
        let started = std::time::Instant::now();
        let c = Choices::parse(&text).unwrap();
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "{:?}", started.elapsed());
        assert_eq!(c.len(), 50_000);
        assert_eq!(c.choice(&Identity::new(r"c:\p7\P.EXE", [0; 16], 1)), Choice::Show, "the later line counts");
        assert_eq!(c.choice_by(r"c:\p9\p.exe", IconId::Number(1)), Choice::Hide);
    }

    #[test]
    fn the_file_is_read_back() {
        let mut c = Choices::default();
        c.set(&Identity::new(r"C:\A\a.exe", [0; 16], 3), "A\tprogram", Choice::Hide);
        c.set(&Identity::new(r"C:\B\b.exe", GUID, 0), "B", Choice::Show);
        let text = c.text();
        assert!(text.starts_with(HEADER) && text.contains("guid:7820ae73-23e3-4229-82c1-e41cb67d5b9c"));
        let back = Choices::parse(&text).unwrap();
        assert_eq!(back.choice(&Identity::new(r"C:\A\a.exe", [0; 16], 3)), Choice::Hide);
        assert_eq!(back.choice(&Identity::new(r"C:\B\b.exe", GUID, 9)), Choice::Show);
        assert_eq!(back.entries()[0].name, "A program", "a tab in a name becomes a space");
        assert_eq!(Choices::parse("").unwrap(), Choices::default());
        assert_eq!(Choices::parse(&format!("{HEADER}\r\nhide\tid:x\tC:\\a.exe\tA\r\nodd line\r\n")).unwrap(), Choices::default());
    }

    /// Windows 7's order of dragged icons is kept and read back; a choice for one of them changes
    /// nothing of it; icons not in it have no place in it.
    #[test]
    fn the_order_of_dragged_icons_is_read_back() {
        let (a, b, c) = (Identity::new(r"C:\A\a.exe", [0; 16], 1), Identity::new(r"C:\B\b.exe", GUID, 0), Identity::new(r"C:\C\c.exe", [0; 16], 2));
        let mut list = Choices::default();
        list.set_order(&[b.clone(), a.clone()]);
        list.set(&a, "A", Choice::Show);
        let back = Choices::parse(&list.text()).unwrap();
        assert_eq!(back, list);
        assert_eq!((back.order_of(b.key(), b.id), back.order_of(a.key(), a.id), back.order_of(c.key(), c.id)), (Some(0), Some(1), None));
        assert_eq!(back.choice(&a), Choice::Show, "the choice beside its order");
        // Bevel95's own icons are kept too, and never listed as programs not running.
        let mut own = back.clone();
        own.set(&Identity::own(1), "", Choice::Hide);
        own.set_order(&[Identity::own(1), b.clone()]);
        let own = Choices::parse(&own.text()).unwrap();
        assert_eq!((own.choice(&Identity::own(1)), own.order_of("", IconId::Number(1))), (Choice::Hide, Some(0)));
        assert!(own.past(&[]).all(|e| !e.who.is_own()), "a hidden own icon is not a past program's");
        // A new order puts the shown icons first, the remembered others after.
        let mut again = back.clone();
        again.set_order(&[c.clone(), a.clone()]);
        assert_eq!(again.order, [c, a, b]);
    }

    #[test]
    fn a_text_that_is_not_the_list_is_not_taken_for_one() {
        assert_eq!(Choices::parse("hide\tid:1\tC:\\a.exe\tA\n"), None);
        assert_eq!(Choices::parse("something else\n"), None);
    }

    #[test]
    fn guids_are_written_as_windows_writes_them() {
        assert_eq!(guid_text(&GUID), "7820ae73-23e3-4229-82c1-e41cb67d5b9c");
        assert_eq!(parse_guid(&guid_text(&GUID)), Some(GUID));
        assert_eq!(parse_guid("7820ae73-23e3-4229-82c1-e41cb67d5b9"), None);
    }

    #[test]
    fn icons_whose_program_is_not_running_are_listed_from_the_file() {
        let mut c = Choices::default();
        let (a, b) = (Identity::new(r"C:\a.exe", [0; 16], 1), Identity::new(r"C:\b.exe", [0; 16], 1));
        c.set(&a, "A", Choice::Hide);
        c.set(&b, "B", Choice::Hide);
        let present = [a];
        assert_eq!(c.past(&present).map(|e| e.name.as_str()).collect::<Vec<_>>(), ["B"]);
    }
}
