//! Favorites: the person's own list of pages, in folders, as Internet Explorer kept them (its
//! Favorites menu, and the `Links` folder whose pages the Links band lists). Bevel95's own model
//! and its own text file (`favorites.txt` in Bevel95's data folder, written whole through
//! `winkit::state_file` by the program): nothing is read from or written to Windows' own
//! Favorites folder, and no address in it is ever sent anywhere by this code.
//!
//! The file, one entry a line, fields apart by a tab (a title never holds one: titles are
//! tidied to one line of words when they are taken in):
//!
//! ```text
//! # Bevel95 Internet Explorer favorites
//! item	Microsoft	https://www.microsoft.com/
//! folder	Links
//! item	MSN	https://www.msn.com/
//! ```
//!
//! Items before the first `folder` line are the menu's own; the items after a `folder` line are
//! that folder's, until the next one. A line that does not read (an unknown word, a missing
//! field, an address of a kind the browser does not open: `usable_url`) is passed over, so a
//! hand-edited or damaged file loses the bad lines and keeps the rest. There is one level of
//! folders (no folder in a folder): the menu shows them flat for now (`menus`), and a second
//! level can come with the Organize window.
//!
//! The program seeds `defaults` only when the file is not there at all; a file that is there
//! and empty means the person has no favorites, and none are put back.

use super::nav;

/// The folder whose pages the Links band lists, as Internet Explorer named it.
pub const LINKS_FOLDER: &str = "Links";
/// The most favorites kept in all (a file past it: the rest of its lines are passed over).
pub const MAX_FAVORITES: usize = 1000;
/// The most folders kept.
pub const MAX_FOLDERS: usize = 100;
/// The longest title kept, in characters (longer is cut, not refused).
pub const TITLE_MOST: usize = 200;
/// The longest folder name kept, in characters.
pub const FOLDER_MOST: usize = 100;
/// The longest address kept, in characters (longer is refused).
pub const URL_MOST: usize = 4096;

/// The favorites a first run starts with: places that are really there, over https. Few, and
/// the person's to delete.
pub const DEFAULT_FAVORITES: &[(&str, &str)] = &[
    ("Microsoft", "https://www.microsoft.com/"),
    ("MSN", "https://www.msn.com/"),
    ("Wikipedia", "https://www.wikipedia.org/"),
    ("DuckDuckGo", "https://duckduckgo.com/"),
];

/// The Links band's pages a first run starts with (the `Links` folder's): as Internet
/// Explorer's were Microsoft's own first, with the Wayback Machine the start page points at.
pub const DEFAULT_LINKS: &[(&str, &str)] = &[
    ("Microsoft", "https://www.microsoft.com/"),
    ("MSN", "https://www.msn.com/"),
    ("DuckDuckGo", "https://duckduckgo.com/"),
    ("Wikipedia", "https://www.wikipedia.org/"),
    ("The Wayback Machine", "https://web.archive.org/"),
];

/// One favorite: what the menu calls it, and where it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Favorite {
    pub title: String,
    pub url: String,
}

/// A folder of favorites.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub name: String,
    pub items: Vec<Favorite>,
}

/// The favorites: the menu's own items, then its folders in their order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Favorites {
    pub items: Vec<Favorite>,
    pub folders: Vec<Folder>,
}

/// A favorite with the folder it is in (`None`: the menu's own), as `Favorites::flat` lists
/// them: the menu's own first, then each folder's in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flat<'a> {
    pub folder: Option<&'a str>,
    pub favorite: &'a Favorite,
}

/// A title or folder name as kept: its words on one line (no tab or newline can break the
/// file's lines), cut to `most` characters. Empty stays empty; the caller says what then.
pub(crate) fn clean_words(text: &str, most: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().take(most).collect::<String>().trim_end().to_string()
}

/// Whether `url` is an address a favorite (or a history entry) may hold: a web address or a
/// file, the kinds the address bar opens (`nav::to_open`), with a host where one belongs and
/// nothing in it that would break the file's lines. `javascript:`, `data:`, `about:`,
/// `mailto:` and every other program's kind are not.
pub fn usable_url(url: &str) -> bool {
    let url = url.trim();
    if url.is_empty() || url.chars().count() > URL_MOST || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    match nav::scheme_of(url).as_deref() {
        Some("http" | "https") => nav::host_of(url).is_some(),
        Some("file") => url.len() > "file:".len(),
        _ => false,
    }
}

/// A favorite made from a page's title and address, tidied; `None` for an address that is not
/// usable. A page without a title is called by its address, as the window's title does.
fn made(title: &str, url: &str) -> Option<Favorite> {
    let url = url.trim();
    if !usable_url(url) {
        return None;
    }
    let title = clean_words(title, TITLE_MOST);
    Some(Favorite { title: if title.is_empty() { url.to_string() } else { title }, url: url.to_string() })
}

/// Puts a parsed item where the lines have got to (`at`: `None` the menu's own, a folder's
/// place, or `usize::MAX` for a folder there was no room for, whose items are passed over).
fn put(favorites: &mut Favorites, at: Option<usize>, title: &str, url: &str) {
    match at {
        None => {
            favorites.add(title, url);
        }
        Some(place) if place != usize::MAX => {
            let name = favorites.folders[place].name.clone();
            favorites.add_to(&name, title, url);
        }
        Some(_) => {}
    }
}

impl Favorites {
    /// A first run's favorites (`DEFAULT_FAVORITES` and the `Links` folder's `DEFAULT_LINKS`).
    pub fn defaults() -> Favorites {
        let mut f = Favorites::default();
        for &(title, url) in DEFAULT_FAVORITES {
            f.add(title, url);
        }
        for &(title, url) in DEFAULT_LINKS {
            f.add_to(LINKS_FOLDER, title, url);
        }
        f
    }

    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// How many favorites there are in all, the folders' too.
    pub fn count(&self) -> usize {
        self.items.len() + self.folders.iter().map(|f| f.items.len()).sum::<usize>()
    }

    /// Whether `url` is a favorite anywhere (the menu's own or a folder's).
    pub fn contains(&self, url: &str) -> bool {
        self.flat().iter().any(|f| f.favorite.url == url.trim())
    }

    /// The folder called `name` (its letters' case does not matter, as Windows' folders had
    /// it), if there is one.
    pub fn folder(&self, name: &str) -> Option<&Folder> {
        self.folders.iter().find(|f| f.name.eq_ignore_ascii_case(name.trim()))
    }

    fn folder_mut(&mut self, name: &str) -> Option<&mut Folder> {
        self.folders.iter_mut().find(|f| f.name.eq_ignore_ascii_case(name.trim()))
    }

    /// The Links band's pages: the `Links` folder's, or none while there is no such folder.
    pub fn links(&self) -> &[Favorite] {
        self.folder(LINKS_FOLDER).map_or(&[], |f| &f.items)
    }

    /// Every favorite in the menu's order (the menu's own, then each folder's).
    pub fn flat(&self) -> Vec<Flat<'_>> {
        let own = self.items.iter().map(|favorite| Flat { folder: None, favorite });
        let in_folders = self.folders.iter().flat_map(|folder| {
            folder.items.iter().map(move |favorite| Flat { folder: Some(folder.name.as_str()), favorite })
        });
        own.chain(in_folders).collect()
    }

    /// Adds a page to the menu's own items. The same address again renames the one there
    /// instead of doubling it. True if anything changed (false: an unusable address, the same
    /// title as before, or `MAX_FAVORITES` reached).
    pub fn add(&mut self, title: &str, url: &str) -> bool {
        let Some(favorite) = made(title, url) else { return false };
        if let Some(there) = self.items.iter_mut().find(|f| f.url == favorite.url) {
            let changed = there.title != favorite.title;
            there.title = favorite.title;
            return changed;
        }
        if self.count() >= MAX_FAVORITES {
            return false;
        }
        self.items.push(favorite);
        true
    }

    /// Adds a page to the folder called `folder`, making the folder if it is not there (its
    /// name tidied; an empty name is the menu's own items, as `add`). As `add` otherwise.
    pub fn add_to(&mut self, folder: &str, title: &str, url: &str) -> bool {
        let name = clean_words(folder, FOLDER_MOST);
        if name.is_empty() {
            return self.add(title, url);
        }
        let Some(favorite) = made(title, url) else { return false };
        if self.folder(&name).is_none() && self.count() >= MAX_FAVORITES {
            return false;
        }
        if self.folder(&name).is_none() {
            if self.folders.len() >= MAX_FOLDERS {
                return false;
            }
            self.folders.push(Folder { name: name.clone(), items: Vec::new() });
        }
        let full = self.count() >= MAX_FAVORITES;
        let folder = self.folder_mut(&name).expect("the folder is there");
        if let Some(there) = folder.items.iter_mut().find(|f| f.url == favorite.url) {
            let changed = there.title != favorite.title;
            there.title = favorite.title;
            return changed;
        }
        if full {
            return false;
        }
        folder.items.push(favorite);
        true
    }

    /// Makes an empty folder. True if it was made (false: the name is empty or a folder of
    /// that name is there, or `MAX_FOLDERS` reached).
    pub fn add_folder(&mut self, name: &str) -> bool {
        let name = clean_words(name, FOLDER_MOST);
        if name.is_empty() || self.folder(&name).is_some() || self.folders.len() >= MAX_FOLDERS {
            return false;
        }
        self.folders.push(Folder { name, items: Vec::new() });
        true
    }

    /// Takes the favorite at `url` out of `folder` (`None`: the menu's own). True if one went.
    pub fn remove(&mut self, folder: Option<&str>, url: &str) -> bool {
        let url = url.trim();
        let items = match folder {
            None => &mut self.items,
            Some(name) => match self.folder_mut(name) {
                Some(folder) => &mut folder.items,
                None => return false,
            },
        };
        let before = items.len();
        items.retain(|f| f.url != url);
        items.len() != before
    }

    /// Calls the favorite at `url` in `folder` (`None`: the menu's own) `title` instead (an
    /// empty title: its address, as `add`). True if anything changed.
    pub fn rename(&mut self, folder: Option<&str>, url: &str, title: &str) -> bool {
        let url = url.trim();
        let items = match folder {
            None => &mut self.items,
            Some(name) => match self.folder_mut(name) {
                Some(folder) => &mut folder.items,
                None => return false,
            },
        };
        let Some(there) = items.iter_mut().find(|f| f.url == url) else { return false };
        let title = clean_words(title, TITLE_MOST);
        let title = if title.is_empty() { there.url.clone() } else { title };
        let changed = there.title != title;
        there.title = title;
        changed
    }

    /// Calls the folder `old` `new` instead. True if anything changed (false: no such folder,
    /// the new name is empty, or another folder has it: folders are not merged by a rename).
    pub fn rename_folder(&mut self, old: &str, new: &str) -> bool {
        let new = clean_words(new, FOLDER_MOST);
        if new.is_empty() || self.folder(old).is_none() {
            return false;
        }
        if !old.trim().eq_ignore_ascii_case(&new) && self.folder(&new).is_some() {
            return false;
        }
        let folder = self.folder_mut(old).expect("the folder is there");
        let changed = folder.name != new;
        folder.name = new;
        changed
    }

    /// Takes the folder `name` and its favorites out. True if one went.
    pub fn remove_folder(&mut self, name: &str) -> bool {
        let before = self.folders.len();
        self.folders.retain(|f| !f.name.eq_ignore_ascii_case(name.trim()));
        self.folders.len() != before
    }

    /// Reads the file's text; a line that does not read is passed over (the module's words).
    /// A folder named twice is one folder: the items after each of its lines are its.
    pub fn parse(text: &str) -> Favorites {
        let mut favorites = Favorites::default();
        // Where items go now: None for the menu's own, else the folder's place.
        let mut at: Option<usize> = None;
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() || line.trim_start().starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.as_slice() {
                // A folder line with no name: the items after it are the menu's own again.
                ["folder"] | ["folder", ""] => at = None,
                ["folder", name] => {
                    let name = clean_words(name, FOLDER_MOST);
                    if name.is_empty() {
                        at = None;
                    } else if let Some(place) = favorites.folders.iter().position(|f| f.name.eq_ignore_ascii_case(&name)) {
                        at = Some(place);
                    } else if favorites.folders.len() < MAX_FOLDERS {
                        favorites.folders.push(Folder { name, items: Vec::new() });
                        at = Some(favorites.folders.len() - 1);
                    } else {
                        // No room for the folder: its items have nowhere to go, so they are
                        // passed over with it (not put in the menu's own by mistake).
                        at = Some(usize::MAX);
                    }
                }
                // With a title, or the address alone (called by its address then).
                ["item", title, url] => put(&mut favorites, at, title, url),
                ["item", url] => put(&mut favorites, at, "", url),
                _ => {}
            }
        }
        favorites
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        let mut out = String::from(
            "# Bevel95 Internet Explorer favorites: the pages in the Favorites menu, and in the\n\
             # Links band (the Links folder). One a line, fields apart by a tab:\n\
             #   item<TAB>title<TAB>address\n\
             #   folder<TAB>name    (the items after it are in that folder)\n\
             # A line that does not read is passed over. Delete this file (with the browser\n\
             # closed) to get the favorites a first run starts with; an empty file means none.\n",
        );
        for favorite in &self.items {
            out.push_str(&format!("item\t{}\t{}\n", favorite.title, favorite.url));
        }
        for folder in &self.folders {
            out.push_str(&format!("folder\t{}\n", folder.name));
            for favorite in &folder.items {
                out.push_str(&format!("item\t{}\t{}\n", favorite.title, favorite.url));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_real_places_over_https() {
        let f = Favorites::defaults();
        assert_eq!(f.items.len(), DEFAULT_FAVORITES.len());
        assert_eq!(f.links().len(), DEFAULT_LINKS.len());
        for flat in f.flat() {
            assert!(flat.favorite.url.starts_with("https://"), "{}", flat.favorite.url);
            assert!(usable_url(&flat.favorite.url));
        }
        assert!(f.contains("https://www.microsoft.com/"));
        assert_eq!(f.folder("links").map(|f| f.name.as_str()), Some(LINKS_FOLDER), "the case does not matter");
        // What is written is read back, folders and all.
        assert_eq!(Favorites::parse(&f.to_text()), f);
    }

    #[test]
    fn adding_renaming_and_taking_out() {
        let mut f = Favorites::default();
        assert!(f.is_empty());
        assert!(f.add("Example", "https://example.com/"));
        assert!(!f.add("Example", "https://example.com/"), "the same again changes nothing");
        assert!(f.add("Example Page", "https://example.com/"), "the same address renames it");
        assert_eq!(f.count(), 1);
        // A page without a title is called by its address; a title is tidied to one line.
        assert!(f.add("", "https://example.org/a"));
        assert!(f.add("  Two\n\twords  ", "https://example.net/"));
        assert_eq!(f.items[1].title, "https://example.org/a");
        assert_eq!(f.items[2].title, "Two words");
        // Addresses of kinds the browser does not open are refused.
        for refused in ["javascript:alert(1)", "data:text/html,x", "about:blank", "mailto:someone", "https://", "example.com", "https://exa mple.com/"] {
            assert!(!f.add("No", refused), "{refused}");
        }
        assert!(f.add("A file", "file:///C:/page1.htm"), "a file page may be a favorite");
        // Folders: made by adding to them, found whatever the case.
        assert!(f.add_to("News", "Paper", "https://paper.example/"));
        assert!(f.add_to("news", "Daily", "https://daily.example/"));
        assert_eq!(f.folders.len(), 1);
        assert_eq!(f.folder("NEWS").map(|f| f.items.len()), Some(2));
        assert!(f.add_folder("Empty"));
        assert!(!f.add_folder("empty"), "already there");
        assert!(!f.add_folder("  "), "no name");
        // The menu's order: its own, then each folder's.
        let flat: Vec<(Option<&str>, &str)> = f.flat().iter().map(|x| (x.folder, x.favorite.title.as_str())).collect();
        assert_eq!(
            flat,
            [
                (None, "Example Page"),
                (None, "https://example.org/a"),
                (None, "Two words"),
                (None, "A file"),
                (Some("News"), "Paper"),
                (Some("News"), "Daily"),
            ]
        );
        // Renames and removals, in a folder and out of one.
        assert!(f.rename(Some("News"), "https://paper.example/", "The Paper"));
        assert!(!f.rename(Some("News"), "https://paper.example/", "The Paper"));
        assert!(!f.rename(None, "https://paper.example/", "No"), "not in the menu's own");
        assert!(f.rename_folder("news", "Papers"));
        assert!(!f.rename_folder("Papers", "Empty"), "another folder has that name");
        assert!(f.remove(Some("Papers"), "https://daily.example/"));
        assert!(!f.remove(Some("Papers"), "https://daily.example/"), "already gone");
        assert!(f.remove(None, "https://example.net/"));
        assert!(f.remove_folder("Empty"));
        assert!(!f.remove_folder("Empty"));
        assert_eq!(Favorites::parse(&f.to_text()), f, "what is left is read back");
    }

    #[test]
    fn bad_lines_are_passed_over_and_the_rest_is_kept() {
        let text = "\
# a comment

item\tKept\thttps://kept.example/
nonsense
item\tOnly a title
item\tBad kind\tjavascript:alert(1)
item\thttps://bare.example/
folder\tLinks
item\tIn Links\thttps://links.example/
folder\tlinks
item\tAlso in Links\thttps://also.example/
folder
item\tBack in the menu's own\thttps://own.example/
item\tToo\tmany\tfields\thttps://no.example/
";
        let f = Favorites::parse(text);
        let titles: Vec<&str> = f.flat().iter().map(|x| x.favorite.title.as_str()).collect();
        assert_eq!(titles, ["Kept", "https://bare.example/", "Back in the menu's own", "In Links", "Also in Links"]);
        assert_eq!(f.links().len(), 2, "the folder named twice is one folder");
        assert_eq!(Favorites::parse(""), Favorites::default(), "an empty file means none");
        assert_eq!(Favorites::parse(&f.to_text()), f);
    }

    #[test]
    fn there_is_a_most_that_is_kept() {
        let mut f = Favorites::default();
        for i in 0..MAX_FAVORITES {
            assert!(f.add(&format!("Page {i}"), &format!("https://example.com/{i}")));
        }
        assert!(!f.add("One too many", "https://example.com/over"));
        assert!(f.add("Renamed at the most", "https://example.com/0"), "renaming still works");
        assert_eq!(f.count(), MAX_FAVORITES);
        let mut g = Favorites::default();
        for i in 0..MAX_FOLDERS {
            assert!(g.add_folder(&format!("Folder {i}")));
        }
        assert!(!g.add_folder("One too many"));
        assert!(!g.add_to("One too many", "Page", "https://example.com/"));
    }
}
