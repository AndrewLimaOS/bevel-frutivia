//! The check for a new version (brief 125; the owner: "something to alert people to new versions
//! ... if no internet, then no error or anything visible"): the bar's first own connection to
//! the internet, narrow and plain. What it asks, what it reads and what it remembers are decided
//! here; the request itself is the Windows side's (`platform/win/src/update_check.rs`, WinHTTP).
//!
//! - ONE HTTPS request to `HOST`, path `PATH`, redirects not followed: GitHub answers with a
//!   redirect whose Location ends in `/tag/v<version>`. Nothing else is read (no body; the
//!   header's length is capped), nothing is sent beyond the request itself (the fixed User-Agent
//!   `USER_AGENT`, no cookies, no identifiers, no query string).
//! - A version is digits and dots only (`parse`), compared number by number (0.1.10 is newer
//!   than 0.1.9: `is_newer`).
//! - No answer, an odd answer, an equal or older version: nothing visible, one log line of fixed
//!   words (`log_line`), never any text from outside.

use std::cmp::Ordering;

/// The one host asked.
pub const HOST: &str = "github.com";
/// The one path asked: GitHub's page of the latest release, which redirects to its tag.
pub const PATH: &str = "/madkmedia/Bevel95/releases/latest";
/// The User-Agent sent: the name alone, no version.
pub const USER_AGENT: &str = "Bevel95";
/// The page "Updated version available!" opens in the person's own browser.
pub const PAGE: &str = crate::about::UPDATES_URL;
/// What the Location header must start with (GitHub's absolute address, or the same path).
const TAG_PREFIXES: [&str; 2] = ["https://github.com/madkmedia/Bevel95/releases/tag/v", "/madkmedia/Bevel95/releases/tag/v"];
/// The longest Location taken (characters); the Windows side reads no more than this either.
pub const MAX_LOCATION: usize = 512;
/// The longest version taken, and the most numbers in it.
const MAX_VERSION: usize = 24;
const MAX_PARTS: usize = 4;

/// The first check, this long after the bar starts (its start is not delayed), then every
/// `EVERY_SECS` while it runs.
pub const FIRST_AFTER_SECS: u64 = 45;
pub const EVERY_SECS: u64 = 24 * 60 * 60;
/// After a check that got no answer (no network yet at sign-in, a PC just woken): the next tries
/// come sooner, 10 minutes, then 1 hour after the one before; after that the 24-hour rhythm again
/// (a few tries, never a loop). Any real answer waits 24 hours (the review of brief 126, 6).
pub const RETRY_SECS: [u64; 2] = [10 * 60, 60 * 60];

/// Seconds until the next check after `outcome`; `misses`: the checks without an answer in a row,
/// this one included (0 after an answer).
pub fn next_check_secs(outcome: &Outcome, misses: u32) -> u64 {
    match outcome {
        Outcome::NoAnswer => misses.checked_sub(1).and_then(|i| RETRY_SECS.get(i as usize)).copied().unwrap_or(EVERY_SECS),
        Outcome::Current | Outcome::Newer(_) => EVERY_SECS,
    }
}
/// The timeouts of the request (milliseconds): short, a check that waits gives up.
pub const RESOLVE_MS: i32 = 5_000;
pub const CONNECT_MS: i32 = 5_000;
pub const SEND_MS: i32 = 5_000;
pub const RECEIVE_MS: i32 = 5_000;

/// The bar's menu's first entry (and the desktop's Bevel95 menu's) while a newer version is known.
pub const ENTRY: &str = "Updated version available!";

/// The state file that remembers a newer version found (`winkit::state_file`).
pub const STATE_FILE: &str = "update-check.txt";

/// The numbers of `version` ("0.1.10" -> [0, 1, 10]): digits and dots only, one to four numbers
/// of one to six digits each, no empty number; `None` for anything else.
pub fn parse(version: &str) -> Option<Vec<u32>> {
    if version.is_empty() || version.len() > MAX_VERSION {
        return None;
    }
    let parts: Vec<&str> = version.split('.').collect();
    if parts.len() > MAX_PARTS {
        return None;
    }
    parts.iter().map(|p| (!p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse().ok()).flatten()).collect()
}

/// `a` against `b`, number by number, a missing number counting as 0 (0.2 = 0.2.0).
fn compare(a: &[u32], b: &[u32]) -> Ordering {
    let n = a.len().max(b.len());
    (0..n).map(|i| a.get(i).unwrap_or(&0).cmp(b.get(i).unwrap_or(&0))).find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
}

/// Whether `found` is a newer version than `running` (both must be versions).
pub fn is_newer(found: &str, running: &str) -> bool {
    match (parse(found), parse(running)) {
        (Some(f), Some(r)) => compare(&f, &r) == Ordering::Greater,
        _ => false,
    }
}

/// The version a Location header names, if it is GitHub's tag of a release of this project
/// ending in `/tag/v<version>`; `None` for anything else (too long, a space or a control
/// character, another place, a version that is not digits and dots).
pub fn version_in_location(location: &str) -> Option<String> {
    if location.len() > MAX_LOCATION {
        return None;
    }
    let location = location.trim_matches(|c| c == ' ' || c == '\t' || c == '\r' || c == '\n');
    if location.chars().any(|c| c.is_control() || c.is_whitespace() || !c.is_ascii()) {
        return None;
    }
    let version = TAG_PREFIXES.iter().find_map(|p| location.strip_prefix(p))?;
    parse(version)?;
    Some(version.to_string())
}

/// What one check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// No answer, a failure, or an answer that is not a release's tag.
    NoAnswer,
    /// The latest release is this version or an older one.
    Current,
    /// A newer version (digits and dots only).
    Newer(String),
}

/// What a Location header (`None`: no answer) means for `running`.
pub fn outcome(location: Option<&str>, running: &str) -> Outcome {
    match location.and_then(version_in_location) {
        None => Outcome::NoAnswer,
        Some(v) if is_newer(&v, running) => Outcome::Newer(v),
        Some(_) => Outcome::Current,
    }
}

/// One check, through the seam `fetch` (the request; `None`: no answer). Switched off
/// (`enabled` false), no request is made at all and nothing is found.
pub fn check(enabled: bool, running: &str, fetch: &mut dyn FnMut() -> Option<String>) -> Option<Outcome> {
    if !enabled {
        return None;
    }
    Some(outcome(fetch().as_deref(), running))
}

/// The log's line for an outcome: fixed words, and the version only after it parsed.
pub fn log_line(outcome: &Outcome) -> String {
    match outcome {
        Outcome::NoAnswer => "update check: no answer".to_string(),
        Outcome::Current => "update check: current".to_string(),
        Outcome::Newer(v) if parse(v).is_some() => format!("update check: newer version {v}"),
        Outcome::Newer(_) => "update check: no answer".to_string(),
    }
}

/// The state file's text remembering `newer` (`None`: nothing remembered).
pub fn state_text(newer: Option<&str>) -> String {
    let mut text = String::from(
        "# Bevel95's check for a new version: the newer version found, so that the bar's menu can say\n\
         # so at its next start before the check answers. Written by Bevel95; delete it to forget.\n",
    );
    if let Some(v) = newer.filter(|v| parse(v).is_some()) {
        text += &format!("newer = {v}\n");
    }
    text
}

/// The newer version a state file remembers, if it is still newer than `running` (a version
/// that is not digits and dots, or no longer newer, is forgotten).
pub fn remembered(text: &str, running: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "newer").then(|| value.trim().to_string())
    })
    .filter(|v| is_newer(v, running))
}

/// About Bevel95's line while a newer version is known.
pub fn about_line(version: &str) -> String {
    format!("Version {version} is available.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_is_one_fixed_place() {
        assert_eq!((HOST, PATH, USER_AGENT), ("github.com", "/madkmedia/Bevel95/releases/latest", "Bevel95"));
        assert!(!PATH.contains('?') && !PATH.contains('#'));
        assert!(USER_AGENT == crate::about::NAME && !USER_AGENT.contains(crate::about::VERSION), "the name, no version");
        assert_eq!(PAGE, "https://github.com/madkmedia/Bevel95/releases/latest");
    }

    #[test]
    fn the_running_version_is_one_the_check_can_read() {
        // The review of brief 126, 8: a version such as "0.2.0-beta" would end every check
        // silently; it fails here instead.
        assert!(parse(crate::about::VERSION).is_some(), "Cargo.toml's version must be digits and dots");
    }

    #[test]
    fn no_answer_tries_again_sooner_then_daily() {
        let day = EVERY_SECS;
        assert_eq!(next_check_secs(&Outcome::NoAnswer, 1), 10 * 60);
        assert_eq!(next_check_secs(&Outcome::NoAnswer, 2), 60 * 60);
        assert_eq!(next_check_secs(&Outcome::NoAnswer, 3), day);
        assert_eq!(next_check_secs(&Outcome::NoAnswer, 40), day, "never a loop");
        assert_eq!(next_check_secs(&Outcome::Current, 0), day);
        assert_eq!(next_check_secs(&Outcome::Newer("0.2".into()), 0), day);
    }

    #[test]
    fn versions_are_digits_and_dots_compared_number_by_number() {
        assert_eq!(parse("0.1.10"), Some(vec![0, 1, 10]));
        assert!(is_newer("0.1.10", "0.1.9"));
        assert!(!is_newer("0.1.9", "0.1.10"));
        assert!(is_newer("0.2", "0.1.99"));
        assert!(!is_newer("0.1.7", "0.1.7"), "equal is not newer");
        assert!(!is_newer("0.1.7.0", "0.1.7"), "a missing number is 0");
        assert!(is_newer("1.0", "0.9.9.9"));
        // 0.2.0 follows 0.1.14 (and the 0.1.15 it was first planned as).
        assert!(is_newer("0.2.0", "0.1.14"));
        assert!(is_newer("0.2.0", "0.1.15"));
        assert!(!is_newer("0.1.14", "0.2.0"));
        assert_eq!(
            outcome(Some("https://github.com/madkmedia/Bevel95/releases/tag/v0.2.0"), "0.1.14"),
            Outcome::Newer("0.2.0".into())
        );
        for bad in ["", ".", "1.", ".1", "1..2", "v1.2", "1.2-beta", "1.2 ", " 1.2", "1,2", "1.2.3.4.5", "1234567", "１.２", "+1", "-1"] {
            assert_eq!(parse(bad), None, "{bad:?}");
            assert!(!is_newer(bad, "0.0.1"), "{bad:?}");
        }
        assert_eq!(parse(&"9".repeat(25)), None, "too long");
    }

    #[test]
    fn the_location_names_a_release_tag_or_nothing() {
        let good = "https://github.com/madkmedia/Bevel95/releases/tag/v0.1.8";
        assert_eq!(version_in_location(good).as_deref(), Some("0.1.8"));
        assert_eq!(version_in_location("/madkmedia/Bevel95/releases/tag/v0.2").as_deref(), Some("0.2"));
        assert_eq!(version_in_location(&format!("{good}\r\n")).as_deref(), Some("0.1.8"), "the line's end");
        // Odd answers.
        for odd in [
            "",
            "https://github.com/madkmedia/Bevel95/releases",
            "https://github.com/madkmedia/Bevel95/releases/tag/",
            "https://github.com/madkmedia/Bevel95/releases/tag/0.1.8",
            "https://github.com/madkmedia/Bevel95/releases/tag/v0.1.8-rc1",
            "https://github.com/madkmedia/Bevel95/releases/tag/v0.1.8/",
            "https://github.com/madkmedia/Bevel95/releases/tag/v0.1.8?x=1",
            "https://github.com/login?return_to=x",
            "https://github.com/other/Bevel95/releases/tag/v9.9",
        ] {
            assert_eq!(version_in_location(odd), None, "{odd:?}");
        }
        // Hostile answers: another host that ends the same, text for the log or a screen,
        // control characters, a version that would mislead.
        for hostile in [
            "https://evil.example/madkmedia/Bevel95/releases/tag/v9.9",
            "http://github.com/madkmedia/Bevel95/releases/tag/v9.9",
            "https://github.com.evil.example/madkmedia/Bevel95/releases/tag/v9.9",
            "https://github.com/madkmedia/Bevel95/releases/tag/v9.9 Click here",
            "https://github.com/madkmedia/Bevel95/releases/tag/v9.9\nupdate check: newer version 99",
            "https://github.com/madkmedia/Bevel95/releases/tag/v9.9\u{0}",
            "https://github.com/madkmedia/Bevel95/releases/tag/v9.9\u{202e}",
            "https://github.com/madkmedia/Bevel95/releases/tag/v9.9.9.9.9",
            "https://github.com/madkmedia/Bevel95/releases/tag/v../../x",
        ] {
            assert_eq!(version_in_location(hostile), None, "{hostile:?}");
        }
        // Huge: refused before it is looked at.
        let huge = format!("{good}{}", "9".repeat(MAX_LOCATION));
        assert_eq!(version_in_location(&huge), None);
        assert_eq!(version_in_location(&"x".repeat(1_000_000)), None);
    }

    #[test]
    fn the_outcome_and_its_log_line_say_only_fixed_words() {
        let at = |v: &str| format!("https://github.com/madkmedia/Bevel95/releases/tag/v{v}");
        assert_eq!(outcome(None, "0.1.7"), Outcome::NoAnswer);
        assert_eq!(outcome(Some("odd"), "0.1.7"), Outcome::NoAnswer);
        assert_eq!(outcome(Some(&at("0.1.7")), "0.1.7"), Outcome::Current);
        assert_eq!(outcome(Some(&at("0.1.6")), "0.1.7"), Outcome::Current);
        assert_eq!(outcome(Some(&at("0.1.10")), "0.1.7"), Outcome::Newer("0.1.10".into()));
        assert_eq!(log_line(&Outcome::NoAnswer), "update check: no answer");
        assert_eq!(log_line(&Outcome::Current), "update check: current");
        assert_eq!(log_line(&Outcome::Newer("0.1.10".into())), "update check: newer version 0.1.10");
        assert_eq!(log_line(&Outcome::Newer("evil text".into())), "update check: no answer");
    }

    #[test]
    fn switched_off_no_request_is_made() {
        let asked = std::cell::Cell::new(0);
        let mut fetch = || {
            asked.set(asked.get() + 1);
            Some("https://github.com/madkmedia/Bevel95/releases/tag/v9.0".to_string())
        };
        assert_eq!(check(false, "0.1.7", &mut fetch), None);
        assert_eq!(asked.get(), 0, "off: nothing asked");
        assert_eq!(check(true, "0.1.7", &mut fetch), Some(Outcome::Newer("9.0".into())));
        assert_eq!(asked.get(), 1, "on: one request");
        let mut silent = || None;
        assert_eq!(check(true, "0.1.7", &mut silent), Some(Outcome::NoAnswer));
    }

    #[test]
    fn a_newer_version_is_remembered_until_it_is_no_longer_newer() {
        let text = state_text(Some("0.1.9"));
        assert!(text.contains("newer = 0.1.9\n"));
        assert_eq!(remembered(&text, "0.1.7").as_deref(), Some("0.1.9"));
        assert_eq!(remembered(&text, "0.1.9"), None, "running it: forgotten");
        assert_eq!(remembered(&text, "0.2.0"), None);
        assert_eq!(remembered("newer = 1.0 beta", "0.1.7"), None);
        assert_eq!(remembered("", "0.1.7"), None);
        assert!(!state_text(Some("evil")).contains("evil"));
        assert!(!state_text(None).contains("newer ="));
        assert_eq!(about_line("0.1.9"), "Version 0.1.9 is available.");
    }
}
