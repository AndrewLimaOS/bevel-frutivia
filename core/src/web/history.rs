//! History: the pages visited, newest first, as Internet Explorer's History bar listed them
//! (Today, Yesterday, Last week, Older). Bevel95's own model and its own text file
//! (`history.txt` in Bevel95's data folder, written whole through `winkit::state_file` by the
//! program), beside the web engine's own data, which is the engine's and not read here.
//!
//! **Privacy, plainly:** this code records nothing by itself. A visit is kept only when the
//! program calls `History::record` (the host does, when a page finishes loading: see
//! `programs/explorer-web`), and what is kept stays in that one file in Bevel95's data folder:
//! it is not sent anywhere, and the log never sees an address or a title. A host that never
//! calls `record` keeps no history. The file is the person's to delete (with the browser
//! closed) or to empty; Setup's Remove deletes it with the rest of Bevel95's data files.
//!
//! The core has no clock: the host hands in the moment of a visit, and "now", as seconds
//! since 1970-01-01 (UTC), the way `SystemTime` counts them. Day groups are calendar days
//! where the person is: `grouped` takes their offset from UTC in seconds (0 reads as UTC).
//!
//! The file, one visit a line, newest first, fields apart by a tab (a title never holds one:
//! titles are tidied to one line of words when they are taken in):
//!
//! ```text
//! # Bevel95 Internet Explorer history
//! 1765000000	3	Example Page	https://example.com/
//! ```
//!
//! The fields are the moment last visited, how many visits, the title, the address. A line
//! that does not read (a moment out of reach, an address of a kind the browser does not
//! open) is passed over, so a hand-edited or damaged file loses the bad lines and keeps the
//! rest. One entry an address: visiting a page again brings its entry to the front and
//! counts the visit, as Internet Explorer's list did.

use super::favorites::{clean_words, usable_url, TITLE_MOST};

/// The most visits kept (the oldest go first). At a line apiece the file stays small enough
/// to write whole on every visit.
pub const MAX_ENTRIES: usize = 1000;
/// The latest moment a line may claim (2100-01-01): past it is a damaged file's, not a visit.
pub const LATEST: i64 = 4_102_444_800;
const DAY: i64 = 86_400;

/// One visited page: where, what it called itself, when it was last visited (seconds since
/// 1970-01-01 UTC, from the host), and how many visits it has had.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visit {
    pub url: String,
    pub title: String,
    pub at: i64,
    pub visits: u32,
}

/// Which day a visit belongs to, as Internet Explorer's History bar headed its lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayGroup {
    Today,
    Yesterday,
    /// Two to seven days ago.
    LastWeek,
    Older,
}

impl DayGroup {
    /// The heading as the History bar showed it.
    pub fn label(&self) -> &'static str {
        match self {
            DayGroup::Today => "Today",
            DayGroup::Yesterday => "Yesterday",
            DayGroup::LastWeek => "Last week",
            DayGroup::Older => "Older",
        }
    }

    /// The group of a visit at `at`, with `now` the present moment and `utc_offset` the
    /// person's offset from UTC, all in seconds. A moment still to come (a clock put back)
    /// reads as Today rather than as a day that has not happened.
    pub fn of(at: i64, now: i64, utc_offset: i64) -> DayGroup {
        let day = |moment: i64| moment.saturating_add(utc_offset).div_euclid(DAY);
        match day(now) - day(at) {
            ..=0 => DayGroup::Today,
            1 => DayGroup::Yesterday,
            2..=7 => DayGroup::LastWeek,
            _ => DayGroup::Older,
        }
    }
}

/// The history: visits newest first, one an address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    entries: Vec<Visit>,
}

impl History {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// The visits, newest first.
    pub fn entries(&self) -> &[Visit] {
        &self.entries
    }

    /// Keeps a visit to `url` at `at` (seconds since 1970-01-01 UTC, from the host: the core
    /// has no clock, and records nothing the host does not hand it). The same address again
    /// brings its entry to the front, counts the visit, and takes the newer title (an empty
    /// title leaves the one there, or the address if there is none). Past `MAX_ENTRIES` the
    /// oldest go. True if anything changed (false: an address of a kind the browser does not
    /// open, or a moment out of reach).
    pub fn record(&mut self, url: &str, title: &str, at: i64) -> bool {
        let url = url.trim();
        if !usable_url(url) || !(0..=LATEST).contains(&at) {
            return false;
        }
        let title = clean_words(title, TITLE_MOST);
        let visits = match self.entries.iter().position(|v| v.url == url) {
            Some(place) => {
                let old = self.entries.remove(place);
                let title = if title.is_empty() { old.title } else { title };
                self.entries.insert(0, Visit { url: url.to_string(), title, at, visits: old.visits.saturating_add(1) });
                return true;
            }
            None => 1,
        };
        let title = if title.is_empty() { url.to_string() } else { title };
        self.entries.insert(0, Visit { url: url.to_string(), title, at, visits });
        self.entries.truncate(MAX_ENTRIES);
        true
    }

    /// Forgets the visit to `url`. True if one went.
    pub fn remove(&mut self, url: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|v| v.url != url.trim());
        self.entries.len() != before
    }

    /// Forgets everything (the program then writes the empty file, so it stays forgotten).
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// The visits whose title or address holds `text`, newest first, the letters' case not
    /// mattering. Empty text (or only spaces) is every visit.
    pub fn search(&self, text: &str) -> Vec<&Visit> {
        let needle = text.trim().to_lowercase();
        if needle.is_empty() {
            return self.entries.iter().collect();
        }
        self.entries
            .iter()
            .filter(|v| v.title.to_lowercase().contains(&needle) || v.url.to_lowercase().contains(&needle))
            .collect()
    }

    /// The visits under their day headings, Today first, a heading with nothing under it
    /// left out; each list newest first. `now` and `utc_offset` as `DayGroup::of`.
    pub fn grouped(&self, now: i64, utc_offset: i64) -> Vec<(DayGroup, Vec<&Visit>)> {
        let mut groups: Vec<(DayGroup, Vec<&Visit>)> = Vec::new();
        for group in [DayGroup::Today, DayGroup::Yesterday, DayGroup::LastWeek, DayGroup::Older] {
            let visits: Vec<&Visit> = self.entries.iter().filter(|v| DayGroup::of(v.at, now, utc_offset) == group).collect();
            if !visits.is_empty() {
                groups.push((group, visits));
            }
        }
        groups
    }

    /// Reads the file's text; a line that does not read is passed over (the module's words).
    /// What reads is put newest first (a hand-edited file need not be in order), an address
    /// twice keeps its newest line with the visits of both counted, and past `MAX_ENTRIES`
    /// the oldest are passed over.
    pub fn parse(text: &str) -> History {
        let mut entries: Vec<Visit> = Vec::new();
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() || line.trim_start().starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            let (at, visits, title, url) = match fields.as_slice() {
                [at, visits, title, url] => (*at, *visits, *title, *url),
                // A line without the count (hand-written): one visit.
                [at, title, url] => (*at, "1", *title, *url),
                _ => continue,
            };
            let (Ok(at), Ok(visits)) = (at.trim().parse::<i64>(), visits.trim().parse::<u32>()) else { continue };
            let url = url.trim();
            if !(0..=LATEST).contains(&at) || visits == 0 || !usable_url(url) {
                continue;
            }
            let title = clean_words(title, TITLE_MOST);
            let title = if title.is_empty() { url.to_string() } else { title };
            entries.push(Visit { url: url.to_string(), title, at, visits });
        }
        // Newest first, a line's place kept among equals; then one entry an address.
        entries.sort_by_key(|v| std::cmp::Reverse(v.at));
        let mut kept: Vec<Visit> = Vec::new();
        for visit in entries {
            match kept.iter_mut().find(|v| v.url == visit.url) {
                Some(there) => there.visits = there.visits.saturating_add(visit.visits),
                None => kept.push(visit),
            }
        }
        kept.truncate(MAX_ENTRIES);
        History { entries: kept }
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        let mut out = String::from(
            "# Bevel95 Internet Explorer history: the pages visited, newest first, one a line,\n\
             # fields apart by a tab: when last visited (seconds since 1970, UTC), how many\n\
             # visits, the title, the address. A line that does not read is passed over.\n\
             # This file stays in Bevel95's data folder and is not sent anywhere. Delete it\n\
             # (with the browser closed) to forget the history.\n",
        );
        for visit in &self.entries {
            out.push_str(&format!("{}\t{}\t{}\t{}\n", visit.at, visit.visits, visit.title, visit.url));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A moment to count from: 2026-12-16 12:00 UTC, in seconds.
    const NOW: i64 = 1_797_422_400;

    #[test]
    fn visits_are_kept_newest_first_and_counted() {
        let mut h = History::default();
        assert!(h.is_empty());
        assert!(h.record("https://example.com/", "Example", NOW - 100));
        assert!(h.record("https://example.org/", "", NOW - 50));
        assert_eq!(h.entries()[0].title, "https://example.org/", "no title: the address");
        // Again: to the front, counted, the newer title taken; an empty one leaves it.
        assert!(h.record("https://example.com/", "Example Page", NOW));
        assert_eq!(h.len(), 2);
        assert_eq!(h.entries()[0], Visit { url: "https://example.com/".into(), title: "Example Page".into(), at: NOW, visits: 2 });
        assert!(h.record("https://example.com/", "", NOW + 10));
        assert_eq!(h.entries()[0].title, "Example Page");
        assert_eq!(h.entries()[0].visits, 3);
        // Kinds the browser does not open, and moments out of reach, are not kept: the start
        // page and a script address never reach the file.
        for refused in ["about:blank", "javascript:alert(1)", "data:text/html,x", "mailto:someone", "example.com"] {
            assert!(!h.record(refused, "No", NOW), "{refused}");
        }
        assert!(!h.record("https://example.net/", "No", -1));
        assert!(!h.record("https://example.net/", "No", LATEST + 1));
        assert!(h.record("file:///C:/page1.htm", "A file", NOW + 20), "a file page is a visit");
        assert_eq!(h.len(), 3);
        // What is written is read back.
        assert_eq!(History::parse(&h.to_text()), h);
        // Forgetting one, then all.
        assert!(h.remove("https://example.org/"));
        assert!(!h.remove("https://example.org/"));
        h.clear();
        assert!(h.is_empty());
        assert_eq!(History::parse(&h.to_text()), h, "an empty history reads back empty");
    }

    #[test]
    fn days_are_calendar_days_where_the_person_is() {
        // NOW is midday UTC; three hours behind UTC (Brasilia) it is still the same morning.
        let brasilia = -3 * 3600;
        let mut h = History::default();
        h.record("https://today.example/", "Today", NOW - 3600);
        h.record("https://yesterday.example/", "Yesterday", NOW - DAY);
        h.record("https://week.example/", "Last week", NOW - 5 * DAY);
        h.record("https://older.example/", "Older", NOW - 30 * DAY);
        let groups = h.grouped(NOW, brasilia);
        let labels: Vec<(&str, Vec<&str>)> =
            groups.iter().map(|(g, vs)| (g.label(), vs.iter().map(|v| v.title.as_str()).collect())).collect();
        assert_eq!(
            labels,
            [("Today", vec!["Today"]), ("Yesterday", vec!["Yesterday"]), ("Last week", vec!["Last week"]), ("Older", vec!["Older"])]
        );
        // The edge of a day: 01:00 UTC is still yesterday three hours behind, today in UTC.
        let small_hours = NOW - 11 * 3600; // 01:00 UTC on NOW's day
        assert_eq!(DayGroup::of(small_hours, NOW, 0), DayGroup::Today);
        assert_eq!(DayGroup::of(small_hours, NOW, brasilia), DayGroup::Yesterday);
        // Seven days ago is Last week, eight is Older; a moment to come is Today.
        assert_eq!(DayGroup::of(NOW - 7 * DAY, NOW, 0), DayGroup::LastWeek);
        assert_eq!(DayGroup::of(NOW - 8 * DAY, NOW, 0), DayGroup::Older);
        assert_eq!(DayGroup::of(NOW + DAY, NOW, 0), DayGroup::Today);
        // A heading with nothing under it is left out.
        let mut only_today = History::default();
        only_today.record("https://example.com/", "Example", NOW);
        assert_eq!(only_today.grouped(NOW, 0).len(), 1);
    }

    #[test]
    fn search_reads_titles_and_addresses() {
        let mut h = History::default();
        h.record("https://www.microsoft.com/", "Microsoft – Cloud, Computers", NOW - 10);
        h.record("https://example.com/msn", "A page", NOW);
        h.record("https://example.org/", "Café", NOW - 20);
        let found: Vec<&str> = h.search("MICROSOFT").iter().map(|v| v.url.as_str()).collect();
        assert_eq!(found, ["https://www.microsoft.com/"], "the case does not matter");
        assert_eq!(h.search("msn").len(), 1, "the address is read too");
        assert_eq!(h.search("café").len(), 1);
        assert_eq!(h.search("").len(), 3, "empty text is every visit");
        assert_eq!(h.search("  ").len(), 3);
        assert!(h.search("nowhere").is_empty());
    }

    #[test]
    fn bad_lines_are_passed_over_and_the_rest_is_kept() {
        let text = format!(
            "# a comment\n\
             {old}\t2\tOlder line\thttps://example.com/\n\
             nonsense\n\
             not-a-moment\t1\tNo\thttps://no.example/\n\
             {now}\t0\tNo visits\thttps://no.example/\n\
             {now}\t1\tBad kind\tjavascript:alert(1)\n\
             {future}\t1\tToo late\thttps://no.example/\n\
             {hand}\tHand-written, no count\thttps://hand.example/\n\
             {now}\t3\tNewer line\thttps://example.com/\n",
            old = NOW - DAY,
            hand = NOW - 10,
            now = NOW,
            future = LATEST + 1,
        );
        let h = History::parse(&text);
        assert_eq!(h.len(), 2);
        // Newest first whatever the file's order; the address twice is one entry, its newest
        // line's title and moment, both lines' visits counted.
        assert_eq!(h.entries()[0], Visit { url: "https://example.com/".into(), title: "Newer line".into(), at: NOW, visits: 5 });
        assert_eq!(h.entries()[1].visits, 1, "the hand-written line counts one");
        assert_eq!(History::parse(""), History::default());
        assert_eq!(History::parse(&h.to_text()), h);
    }

    #[test]
    fn there_is_a_most_that_is_kept() {
        let mut h = History::default();
        for i in 0..MAX_ENTRIES + 5 {
            assert!(h.record(&format!("https://example.com/{i}"), "Page", NOW + i as i64));
        }
        assert_eq!(h.len(), MAX_ENTRIES);
        assert_eq!(h.entries()[0].url, format!("https://example.com/{}", MAX_ENTRIES + 4), "the newest is kept");
        assert!(!h.entries().iter().any(|v| v.url == "https://example.com/0"), "the oldest went");
    }
}
