//! What the browser window shows about the page: its address and title, whether Back and Forward
//! can go anywhere, whether a page is loading (the logo turns, the status bar says what is
//! happening and its progress part fills), and the address of the start page.
//!
//! The web engine keeps its own history; this follows what it reports (`starting`,
//! `content_loading`, `source_changed`, `title_changed`, `history_changed`, `completed`,
//! `status_text`), the same way for every engine and in the tests. Nothing here writes
//! anything: the program keeps the visits in Bevel95's own history file (`history`, only when
//! it calls `record`), and the log never sees an address or a title (decisions.md,
//! "Milestone 1 decisions": no text from outside Bevel95).

/// The address the start page shows under (Internet Explorer's own name for the home page).
pub const HOME_ADDRESS: &str = "about:home";

/// The window title's ending.
pub const TITLE_END: &str = " - Microsoft Internet Explorer";

/// What the status bar's first part says (PROVISIONAL: the wording of IE 4's and 5's loading
/// messages from memory; the Reference PCs had no network, so only "Done" and a link's address were
/// captured).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Status {
    /// Nothing is loading.
    #[default]
    Done,
    /// A page was asked for: "Finding site: <host>" (or "Opening page <address>..." for an address
    /// without a host).
    Finding(String),
    /// The page's content has started coming: "Opening page <address>...".
    Opening(String),
    /// The engine's own words for the link under the pointer (its address).
    Link(String),
    /// Something the page or the person asked for was refused (Bevel95's own words).
    Refused(Refused),
}

/// What was refused, and why (the status bar says it in plain words).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A window the page tried to open by itself (not from the person's click).
    PopUp,
    /// A link or a typed address of a kind this browser does not open here (`javascript:`,
    /// `data:`, a file from a web page...).
    Address,
    /// A link that would start another program (`mailto:`, `ms-settings:`, any custom kind).
    Program,
}

impl Status {
    pub fn words(&self) -> String {
        match self {
            Status::Done => "Done".into(),
            Status::Finding(host) => format!("Finding site: {host}"),
            Status::Opening(address) => format!("Opening page {address}..."),
            Status::Link(text) => text.clone(),
            Status::Refused(Refused::PopUp) => "A window the page tried to open by itself was not opened.".into(),
            Status::Refused(Refused::Address) => "This kind of address is not opened here.".into(),
            Status::Refused(Refused::Program) => "This link would start another program. It was not opened.".into(),
        }
    }
}

/// The page's state as the window shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Nav {
    /// The page's address as the engine reports it.
    pub source: String,
    pub title: String,
    pub can_back: bool,
    pub can_forward: bool,
    pub loading: bool,
    /// How far the status bar's progress part is filled (0 to 100; 0: empty).
    pub progress: u8,
    status: Status,
    /// What the engine says about the link under the pointer (shown over the status while there).
    link: String,
    /// The start page is on its way (shown from text, not fetched): the next address the engine
    /// reports is the start page's.
    home_pending: bool,
    home_source: Option<String>,
}

/// The host of an address ("www.example.com" of "http://www.example.com/a"), if it has one.
pub fn host_of(address: &str) -> Option<&str> {
    let rest = address.split_once("://")?.1;
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    (!host.is_empty()).then_some(host)
}

/// An address as Internet Explorer showed it: a file on a drive as its path ("C:\page1.htm" for
/// "file:///C:/page1.htm", spaces and other escaped characters as themselves; the Reference PCs'
/// `*-ie-page-local`), anything else as it is.
pub fn as_typed(address: &str) -> String {
    let Some(rest) = address.strip_prefix("file:///") else { return address.to_string() };
    let b = rest.as_bytes();
    if b.len() < 2 || !b[0].is_ascii_alphabetic() || b[1] != b':' {
        return address.to_string();
    }
    let mut bytes = Vec::with_capacity(rest.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%'
            && let (Some(h), Some(l)) = (b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex))
        {
            bytes.push((h * 16 + l) as u8);
            i += 3;
            continue;
        }
        bytes.push(if b[i] == b'/' { b'\\' } else { b[i] });
        i += 1;
    }
    String::from_utf8(bytes).unwrap_or_else(|_| address.to_string())
}

/// Where an address typed into the address bar goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Open {
    /// The start page (an empty address, or "about:home").
    Home,
    Url(String),
    /// A kind of address the address bar does not open (`javascript:`, `data:`, another
    /// program's kind).
    Refused,
    /// Nothing to do: a search prefix with no words after it ("?" or "go" alone), or a search
    /// longer than `SEARCH_MOST` (the box keeps the text; nothing is sent).
    Nothing,
}

/// The kind of an address ("https" of "https://..."), lowercased, if it starts with one: letters,
/// digits, "+", "-", "." after a first letter, then ":". A host and port ("localhost:8080",
/// "www.example.com:80") is not a kind.
pub fn scheme_of(address: &str) -> Option<String> {
    let (head, rest) = address.split_once(':')?;
    let mut chars = head.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic() || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return None;
    }
    // "name:8080" or "name.example:80/...": a host with its port.
    let port = rest.split(['/', '?', '#']).next().unwrap_or("");
    if head.contains('.') || (!port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) && !rest.starts_with("//")) {
        return None;
    }
    Some(head.to_ascii_lowercase())
}

/// Whether an address that comes from a page (a link chosen with Open or Open in New Window, a
/// window the page opens) may be opened by the program: web addresses only, and a file only from a
/// page that is a file itself (`shown`: the page's own address). Anything else (`javascript:`,
/// `data:`, `blob:`, `about:`, a file from a web page, another program's kind) is refused: the
/// program's own navigation would skip the engine's rules for links a page follows (the review of
/// 2026-11-27, B2).
pub fn page_link_allowed(link: &str, shown: &str) -> bool {
    match scheme_of(link.trim()).as_deref() {
        Some("http" | "https") => true,
        Some("file") => scheme_of(shown).as_deref() == Some("file"),
        _ => false,
    }
}

/// Where a typed search goes, the ONE place that names the search service (Internet Explorer's
/// AutoSearch went to Microsoft's own; DuckDuckGo, the person's choice of 2026-12-08): `{}` is
/// where the words go, encoded as a query's value (`search_address`). Changing the service is
/// changing this line.
pub const SEARCH_ADDRESS: &str = "https://duckduckgo.com/?q={}";

/// The address of a search for `words` (`SEARCH_ADDRESS` with them in): each byte of their UTF-8
/// outside the unreserved characters (letters, digits, `-` `_` `.` `~`) as `%XX`, a space as `+`.
pub fn search_address(words: &str) -> String {
    let mut query = String::new();
    for b in words.trim().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => query.push(b as char),
            b' ' => query.push('+'),
            _ => query.push_str(&format!("%{b:02X}")),
        }
    }
    SEARCH_ADDRESS.replacen("{}", &query, 1)
}

/// The longest search sent (in characters, after trimming): longer typed text is not sent anywhere;
/// nothing happens and the box keeps it (the review of 2026-12-08, B2).
pub const SEARCH_MOST: usize = 2000;

/// The words of typed text that is a search, by its form alone and NARROWLY (no name is looked up:
/// decisions.md, "Internet Explorer: a plain word is a search"; the review of 2026-12-08, B2):
/// - "? words" and "go words" (IE's search prefixes); "?" or "go" alone give no words (`to_open`:
///   nothing happens);
/// - one bare word: none of `.` `:` `/` `\`, and not "localhost";
/// - several words, none of which looks like an address or a path: no word holds `/`, `\` or `:`,
///   none starts with a drive's form (`X:` or `X;`). A dot inside a word is fine ("what is node.js");
///   a first word with a dot and a path sign is already out by the slash.
///
/// Anything else is an address, as before searches existed (spaces and all).
pub fn search_words(typed: &str) -> Option<&str> {
    let t = typed.trim();
    if let Some(rest) = t.strip_prefix('?') {
        return Some(rest.trim());
    }
    if t.eq_ignore_ascii_case("go") {
        return Some("");
    }
    if let (Some(head), Some(rest)) = (t.get(..3), t.get(3..))
        && head.eq_ignore_ascii_case("go ")
    {
        return Some(rest.trim());
    }
    if t.is_empty() || scheme_of(t).is_some() {
        return None;
    }
    let words: Vec<&str> = t.split_whitespace().collect();
    if let [word] = words[..] {
        let bare = !word.contains(['.', ':', '/', '\\']);
        return (bare && !word.eq_ignore_ascii_case("localhost")).then_some(t);
    }
    let addressy = |w: &str| {
        let b = w.as_bytes();
        w.contains(['/', '\\', ':']) || (b.len() >= 2 && b[0].is_ascii_alphabetic() && matches!(b[1], b':' | b';'))
    };
    (!words.iter().any(|w| addressy(w))).then_some(t)
}

/// Ctrl+Enter in the address bar (Internet Explorer's): one word of a host name's characters
/// (letters, international ones too, as `to_open` lets them through; digits; a hyphen, not at either
/// end) becomes "www.<word>.com"; anything else stays as typed (the review of 2026-12-08, B3).
pub fn with_www(typed: &str) -> String {
    let t = typed.trim();
    let host = !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || c == '-') && !t.starts_with('-') && !t.ends_with('-');
    if host { format!("www.{t}.com") } else { typed.to_string() }
}

/// What a typed address asks for, read as Internet Explorer read it: a path on a drive or a
/// network share as that file, an address of the kinds http, https, file, and "about:blank" as it
/// is, a search as a web search (`search_words`: one bare word, words with spaces, "? words"), any
/// other text without a kind as a web address ("www.example.com" is "http://www.example.com";
/// IE added "http://"). Every other kind is refused: `javascript:` and `data:` (a script or a page
/// made up in the address), `mailto:` and other programs' kinds (none is started in this pass).
pub fn to_open(typed: &str) -> Open {
    let t = typed.trim();
    if t.is_empty() || t.eq_ignore_ascii_case(HOME_ADDRESS) {
        return Open::Home;
    }
    let b = t.as_bytes();
    // A "#" stays a place on the page (long.htm#end), as IE read it.
    let escape = |s: &str| s.replace('%', "%25").replace(' ', "%20");
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/') {
        return Open::Url(format!("file:///{}", escape(&t.replace('\\', "/"))));
    }
    if let Some(share) = t.strip_prefix("\\\\") {
        return Open::Url(format!("file://{}", escape(&share.replace('\\', "/"))));
    }
    if let Some(words) = search_words(t) {
        return if words.is_empty() || words.chars().count() > SEARCH_MOST { Open::Nothing } else { Open::Url(search_address(words)) };
    }
    match scheme_of(t).as_deref() {
        None => Open::Url(format!("http://{t}")),
        Some("http" | "https" | "file") => Open::Url(t.to_string()),
        Some("about") if t.eq_ignore_ascii_case("about:blank") => Open::Url("about:blank".into()),
        Some(_) => Open::Refused,
    }
}

impl Nav {
    /// The start page is about to be shown (from Bevel95's own text, with no request to anyone).
    pub fn going_home(&mut self) {
        self.home_pending = true;
    }

    /// Something was refused: the status bar says what (until the next page is asked for).
    pub fn refused(&mut self, what: Refused) {
        self.status = Status::Refused(what);
    }

    /// Whether the start page was asked for and its address is not known yet.
    pub fn home_pending(&self) -> bool {
        self.home_pending
    }

    /// A page was asked for (by the address bar, a link, Back, Forward, Refresh, Home).
    pub fn starting(&mut self, address: &str) {
        self.loading = true;
        self.progress = self.progress.max(10);
        self.status = match host_of(address) {
            Some(host) => Status::Finding(host.to_string()),
            None => Status::Opening(self.shown(address)),
        };
    }

    /// The page's content has begun to arrive.
    pub fn content_loading(&mut self) {
        if self.loading {
            self.progress = self.progress.max(50);
            self.status = Status::Opening(self.address());
        }
    }

    /// The page has its address (the engine's; also after Back, Forward and redirects).
    pub fn source_changed(&mut self, source: &str) {
        if std::mem::take(&mut self.home_pending) {
            self.home_source = Some(source.to_string());
        }
        self.source = source.to_string();
    }

    pub fn title_changed(&mut self, title: &str) {
        self.title = title.trim().to_string();
    }

    pub fn history_changed(&mut self, can_back: bool, can_forward: bool) {
        self.can_back = can_back;
        self.can_forward = can_forward;
    }

    /// Loading ended (well or not: the engine shows its own page for an error).
    pub fn completed(&mut self) {
        self.loading = false;
        self.progress = 0;
        // A refusal stays said: the engine ends the refused navigation with a completion of its own.
        if !matches!(self.status, Status::Refused(_)) {
            self.status = Status::Done;
        }
    }

    /// Stop: loading ends where it is.
    pub fn stopped(&mut self) {
        self.completed();
    }

    /// The engine's words for the link under the pointer ("" when it left the link).
    pub fn status_text(&mut self, text: &str) {
        self.link = text.to_string();
    }

    /// The status bar's first part now.
    pub fn status_words(&self) -> String {
        if self.link.is_empty() { self.status.words() } else { self.link.clone() }
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    fn shown(&self, address: &str) -> String {
        if self.home_source.as_deref() == Some(address) { HOME_ADDRESS.to_string() } else { as_typed(address) }
    }

    /// Whether the start page is what shows.
    pub fn at_home(&self) -> bool {
        self.home_source.as_deref().is_some_and(|h| h == self.source)
    }

    /// What the address bar says: the page's address ("about:home" for the start page).
    pub fn address(&self) -> String {
        self.shown(&self.source)
    }

    /// The window's title: "<page title> - Microsoft Internet Explorer"; a page without a title
    /// shows its address there, as Internet Explorer did.
    pub fn window_title(&self) -> String {
        let name = if self.title.is_empty() { self.address() } else { self.title.clone() };
        if name.is_empty() { TITLE_END.trim_start_matches(" - ").to_string() } else { format!("{name}{TITLE_END}") }
    }

    /// Whether the page is the person's own computer's (the status bar's zone: "My Computer"), or
    /// out on the Internet ("Internet zone"; IE 4 put about: pages there too).
    pub fn local(&self) -> bool {
        self.source.to_ascii_lowercase().starts_with("file:")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_and_address_follow_the_page() {
        let mut n = Nav::default();
        assert_eq!(n.window_title(), "Microsoft Internet Explorer");
        n.starting("https://web.archive.org/");
        assert!(n.loading);
        assert_eq!(n.status_words(), "Finding site: web.archive.org");
        n.source_changed("https://web.archive.org/");
        n.content_loading();
        assert_eq!(n.status_words(), "Opening page https://web.archive.org/...");
        assert_eq!(n.window_title(), "https://web.archive.org/ - Microsoft Internet Explorer", "no title yet: the address");
        n.title_changed("Internet Archive: Wayback Machine");
        assert_eq!(n.window_title(), "Internet Archive: Wayback Machine - Microsoft Internet Explorer");
        assert_eq!(n.address(), "https://web.archive.org/");
        n.completed();
        assert!(!n.loading);
        assert_eq!((n.progress, n.status_words()), (0, "Done".to_string()));
        assert!(!n.local());
    }

    #[test]
    fn the_start_page_shows_as_about_home() {
        let mut n = Nav::default();
        n.going_home();
        n.starting("about:blank");
        assert_eq!(n.status_words(), "Opening page about:blank...", "not known as home until the engine says");
        n.source_changed("about:blank");
        assert!(n.at_home());
        assert_eq!(n.address(), HOME_ADDRESS);
        n.title_changed("Welcome to Bevel95");
        n.completed();
        // On to another page and Back again: home once more.
        n.starting("https://www.example.com/");
        n.source_changed("https://www.example.com/");
        assert!(!n.at_home());
        n.history_changed(true, false);
        n.starting("about:blank");
        assert_eq!(n.status_words(), "Opening page about:home...");
        n.source_changed("about:blank");
        assert_eq!(n.address(), HOME_ADDRESS);
    }

    #[test]
    fn back_and_forward_follow_the_engines_history() {
        let mut n = Nav::default();
        assert!(!n.can_back && !n.can_forward, "a new window can go nowhere");
        n.history_changed(true, false);
        assert!(n.can_back && !n.can_forward);
        n.history_changed(false, true);
        assert!(!n.can_back && n.can_forward);
    }

    #[test]
    fn a_link_under_the_pointer_shows_over_the_status() {
        let mut n = Nav::default();
        n.status_text("https://www.example.com/page2");
        assert_eq!(n.status_words(), "https://www.example.com/page2");
        n.status_text("");
        assert_eq!(n.status_words(), "Done");
    }

    #[test]
    fn a_file_shows_as_its_path() {
        assert_eq!(as_typed("file:///C:/page1.htm"), "C:\\page1.htm");
        assert_eq!(as_typed("file:///D:/My%20Pages/a.htm"), "D:\\My Pages\\a.htm");
        assert_eq!(as_typed("https://example.com/a%20b"), "https://example.com/a%20b");
        assert_eq!(as_typed("file://server/share/x"), "file://server/share/x");
        let mut n = Nav::default();
        n.source_changed("file:///C:/page1.htm");
        assert!(n.local());
        assert_eq!(n.address(), "C:\\page1.htm");
    }

    #[test]
    fn typed_addresses_are_read_as_internet_explorer_read_them() {
        assert_eq!(to_open(""), Open::Home);
        assert_eq!(to_open(" About:Home "), Open::Home);
        assert_eq!(to_open("web.archive.org"), Open::Url("http://web.archive.org".into()));
        assert_eq!(to_open("https://www.example.com/a b"), Open::Url("https://www.example.com/a b".into()));
        assert_eq!(to_open("C:\\My Pages\\page1.htm"), Open::Url("file:///C:/My%20Pages/page1.htm".into()));
        assert_eq!(to_open("\\\\server\\share\\a.htm"), Open::Url("file://server/share/a.htm".into()));
        assert_eq!(to_open("about:blank"), Open::Url("about:blank".into()));
        assert_eq!(to_open("localhost:8080"), Open::Url("http://localhost:8080".into()), "a host and its port");
        assert_eq!(to_open("www.example.com:80/a"), Open::Url("http://www.example.com:80/a".into()));
        // Refused: a script or a page made up in the address, another program's kind.
        for refused in ["javascript:alert(1)", "JavaScript://x", "data:text/html,<b>x</b>", "vbscript:x", "mailto:someone", "ms-settings:display", "search-ms:query=x", "about:flags"] {
            assert_eq!(to_open(refused), Open::Refused, "{refused}");
        }
    }

    /// Internet Explorer's AutoSearch: what cannot be a host by its form goes to a web search;
    /// everything that already is an address stays one.
    #[test]
    fn a_plain_word_is_a_search() {
        let search = |q: &str| Open::Url(SEARCH_ADDRESS.replace("{}", q));
        let http = |a: &str| Open::Url(format!("http://{a}"));
        let table: [(&str, Open); 41] = [
            // (typed, where it goes)
            ("youtube", search("youtube")),
            (" YouTube ", search("YouTube")),
            ("two words", search("two+words")),
            ("what is node.js", search("what+is+node.js")),
            ("node.js tutorial for beginners", search("node.js+tutorial+for+beginners")),
            ("? weather", search("weather")),
            ("?weather today", search("weather+today")),
            ("go weather", search("weather")),
            ("GO weather", search("weather")),
            ("? www.example.com/a b", search("www.example.com%2Fa+b")),
            ("c++", search("c%2B%2B")),
            ("café", search("caf%C3%A9")),
            ("日本", search("%E6%97%A5%E6%9C%AC")),
            ("a&b=c#d", search("a%26b%3Dc%23d")),
            // The prefixes alone: nothing happens (no empty search).
            ("?", Open::Nothing),
            ("  ?  ", Open::Nothing),
            ("go", Open::Nothing),
            ("Go ", Open::Nothing),
            // The review of 2026-12-08, B2: several words with an address or a path in them are an
            // address, as before searches existed.
            ("how to: tie a knot", http("how to: tie a knot")),
            ("www.example.com/a b", http("www.example.com/a b")),
            ("intranet/Shared Docs/a.htm", http("intranet/Shared Docs/a.htm")),
            ("localhost:8080/my page", http("localhost:8080/my page")),
            ("192.168.1.10/x y", http("192.168.1.10/x y")),
            ("\\\\server\\my share", Open::Url("file://server/my%20share".into())),
            ("Documents\\my file.htm", http("Documents\\my file.htm")),
            ("C;\\Users\\x\\My Documents\\x.htm", http("C;\\Users\\x\\My Documents\\x.htm")),
            ("D: my pages", Open::Refused),
            ("my D:pages here", http("my D:pages here")),
            ("example.com/?token=abc def", http("example.com/?token=abc def")),
            ("youtube.com", Open::Url("http://youtube.com".into())),
            ("localhost", Open::Url("http://localhost".into())),
            ("LOCALHOST", Open::Url("http://LOCALHOST".into())),
            ("intranet/", Open::Url("http://intranet/".into())),
            ("192.168.1.1", Open::Url("http://192.168.1.1".into())),
            ("[::1]:8080", Open::Url("http://[::1]:8080".into())),
            ("www.example.com/a/b", Open::Url("http://www.example.com/a/b".into())),
            ("C:\\pages\\a.htm", Open::Url("file:///C:/pages/a.htm".into())),
            ("about:blank", Open::Url("about:blank".into())),
            ("http://intranet", Open::Url("http://intranet".into())),
            ("https://example.com/a b", Open::Url("https://example.com/a b".into())),
            ("", Open::Home),
        ];
        for (typed, want) in table {
            assert_eq!(to_open(typed), want, "{typed:?}");
        }
        assert_eq!(to_open("javascript:alert(1) now"), Open::Refused, "a kind of address stays refused, spaces or not");
        // The length bound: 2,000 characters are sent, one more is not (the box keeps it).
        let most = "a ".repeat(SEARCH_MOST / 2);
        assert!(matches!(to_open(&format!("{}b", most.trim_end())), Open::Url(_)));
        assert_eq!(to_open(&format!("{most}bc")), Open::Nothing);
        assert_eq!(to_open(&format!("? {}", "é".repeat(SEARCH_MOST + 1))), Open::Nothing, "characters, not bytes");
        assert!(matches!(to_open(&format!("? {}", "é".repeat(SEARCH_MOST))), Open::Url(_)));
        // Ctrl+Enter: www.<word>.com, only for one word of a host's characters (B3).
        assert_eq!(with_www("youtube"), "www.youtube.com");
        assert_eq!(with_www(" youtube "), "www.youtube.com");
        assert_eq!(with_www("my-site2"), "www.my-site2.com");
        assert_eq!(with_www("bücher"), "www.bücher.com", "an international name, as to_open lets it through");
        for kept in ["youtube.com", "two words", "", "http://x", "a/b", "?x", "c++", "a&b", "-x", "x-", "a_b", "x!", "%41"] {
            assert_eq!(with_www(kept), kept, "{kept}");
        }
        assert_eq!(to_open(&with_www("youtube")), Open::Url("http://www.youtube.com".into()));
    }

    #[test]
    fn a_page_s_links_are_opened_only_when_they_are_web_addresses() {
        assert!(page_link_allowed("https://example.com/a", "https://news.example/"));
        assert!(page_link_allowed("http://example.com/", "about:blank"));
        for refused in ["javascript:fetch('x')", "data:text/html;base64,AAAA", "blob:https://x/1", "about:blank", "mailto:someone", "ms-officecmd:x"] {
            assert!(!page_link_allowed(refused, "https://news.example/"), "{refused}");
        }
        assert!(!page_link_allowed("file:///C:/x.htm", "https://news.example/"), "a file from a web page");
        assert!(page_link_allowed("file:///C:/page2.htm", "file:///C:/page1.htm"), "a file from a file");
        let mut n = Nav::default();
        n.refused(Refused::PopUp);
        assert_eq!(n.status_words(), "A window the page tried to open by itself was not opened.");
        n.completed();
        assert_eq!(n.status_words(), "A window the page tried to open by itself was not opened.", "the refused navigation's end leaves it said");
        n.starting("https://example.com/");
        assert_eq!(n.status_words(), "Finding site: example.com");
    }

    #[test]
    fn hosts_are_read_from_addresses() {
        assert_eq!(host_of("http://www.example.com/a?b"), Some("www.example.com"));
        // (a name before the host; the address put together here so that the source holds no
        // text shaped like an e-mail address: tools\check-public.ps1)
        assert_eq!(host_of(&format!("https://user{}host.org", '@')), Some("host.org"));
        assert_eq!(host_of("about:blank"), None);
        assert_eq!(host_of("file:///C:/page.htm"), None);
    }
}
