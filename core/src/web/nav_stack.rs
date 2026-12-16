//! The lists beside Back and Forward and below the address box (lot 4, 2026-12-16): the pages
//! this window has been to, as Internet Explorer's little arrows listed them, and the addresses
//! typed into the address bar, as its list remembered them.
//!
//! The web engine keeps its own history and reports only whether Back and Forward can go
//! anywhere; the lists are Bevel95's own, kept in memory for the window's life (nothing is
//! written: the visits file is `history`, and it is the person's). Choosing from a list goes
//! to that page again and moves the place in the stack, as IE's did; the engine's own Back and
//! Forward keep working beside it. A page the engine reports that is the one already at the
//! place (a reload, a redirect landing where it was sent) does not double the entry.

use super::favorites::usable_url;

/// The most pages the stack keeps (the oldest go).
pub const MAX_STACK: usize = 64;
/// The most typed addresses the address list keeps.
pub const MAX_TYPED: usize = 25;

/// One page in the stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    pub url: String,
}

impl Entry {
    pub fn label(&self) -> &str {
        if self.title.is_empty() { &self.url } else { &self.title }
    }
}

/// The window's pages, oldest first, and where in them the person is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavStack {
    entries: Vec<Entry>,
    at: Option<usize>,
}

impl NavStack {
    /// The engine reported the page now shown. A new page goes on after the place (what was
    /// ahead of it is forgotten, as a browser's forward list is); the page already at the
    /// place only takes its fresher title.
    pub fn visited(&mut self, url: &str, title: &str) {
        let url = url.trim();
        if !usable_url(url) {
            return;
        }
        if let Some(at) = self.at
            && self.entries[at].url == url
        {
            if !title.is_empty() {
                self.entries[at].title = title.to_string();
            }
            return;
        }
        // Back or Forward in the engine lands on a neighbour: the place moves, nothing is added.
        if let Some(at) = self.at {
            for neighbour in [at.checked_sub(1), Some(at + 1)] {
                if let Some(i) = neighbour
                    && self.entries.get(i).is_some_and(|e| e.url == url)
                {
                    self.at = Some(i);
                    if !title.is_empty() {
                        self.entries[i].title = title.to_string();
                    }
                    return;
                }
            }
        }
        if let Some(at) = self.at {
            self.entries.truncate(at + 1);
        }
        self.entries.push(Entry { title: title.to_string(), url: url.to_string() });
        if self.entries.len() > MAX_STACK {
            let over = self.entries.len() - MAX_STACK;
            self.entries.drain(..over);
        }
        self.at = Some(self.entries.len() - 1);
    }

    /// The pages Back's list shows: the ones before the place, nearest first, each with its
    /// place in the stack (what choosing it hands back to `jump`).
    pub fn back_list(&self) -> Vec<(usize, &Entry)> {
        let Some(at) = self.at else { return Vec::new() };
        (0..at).rev().map(|i| (i, &self.entries[i])).collect()
    }

    /// The pages Forward's list shows: the ones after the place, nearest first.
    pub fn forward_list(&self) -> Vec<(usize, &Entry)> {
        let Some(at) = self.at else { return Vec::new() };
        (at + 1..self.entries.len()).map(|i| (i, &self.entries[i])).collect()
    }

    /// Choosing place `i` from a list: the place moves there and its address is gone to.
    pub fn jump(&mut self, i: usize) -> Option<String> {
        let entry = self.entries.get(i)?;
        self.at = Some(i);
        Some(entry.url.clone())
    }

    pub fn can_back(&self) -> bool {
        self.at.is_some_and(|at| at > 0)
    }

    pub fn can_forward(&self) -> bool {
        self.at.is_some_and(|at| at + 1 < self.entries.len())
    }
}

/// The addresses typed into the address bar and sent, newest first, as its list showed them.
/// In memory only, for the window's life.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TypedAddresses {
    list: Vec<String>,
}

impl TypedAddresses {
    /// An address was sent (Enter or Go): it heads the list, once.
    pub fn sent(&mut self, address: &str) {
        let address = address.trim();
        if address.is_empty() {
            return;
        }
        self.list.retain(|a| a != address);
        self.list.insert(0, address.to_string());
        self.list.truncate(MAX_TYPED);
    }

    pub fn list(&self) -> &[String] {
        &self.list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_follow_the_pages() {
        let mut stack = NavStack::default();
        assert!(stack.back_list().is_empty() && !stack.can_back());
        stack.visited("https://a.example/", "A");
        stack.visited("https://b.example/", "B");
        stack.visited("https://c.example/", "C");
        assert_eq!(stack.back_list().iter().map(|(_, e)| e.label()).collect::<Vec<_>>(), ["B", "A"], "nearest first");
        assert!(stack.forward_list().is_empty());
        // A reload of the page shown doubles nothing; its title freshens.
        stack.visited("https://c.example/", "C again");
        assert_eq!(stack.back_list().len(), 2);
        // The engine's Back lands on the neighbour: the place moves.
        stack.visited("https://b.example/", "B");
        assert_eq!(stack.back_list().iter().map(|(_, e)| e.label()).collect::<Vec<_>>(), ["A"]);
        assert_eq!(stack.forward_list().iter().map(|(_, e)| e.label()).collect::<Vec<_>>(), ["C again"]);
        // Choosing from Forward's list jumps there.
        let place = stack.forward_list()[0].0;
        assert_eq!(stack.jump(place).as_deref(), Some("https://c.example/"));
        assert!(stack.can_back() && !stack.can_forward());
        // A new page from the middle forgets what was ahead.
        stack.jump(0);
        stack.visited("https://d.example/", "D");
        assert_eq!(stack.back_list().iter().map(|(_, e)| e.label()).collect::<Vec<_>>(), ["A"]);
        assert!(stack.forward_list().is_empty());
        // Kinds the browser does not open never enter.
        stack.visited("about:home", "");
        stack.visited("javascript:alert(1)", "");
        assert_eq!(stack.back_list().len(), 1);
    }

    #[test]
    fn typed_addresses_head_the_list_once() {
        let mut typed = TypedAddresses::default();
        typed.sent("example.com");
        typed.sent("wikipedia.org");
        typed.sent("example.com");
        assert_eq!(typed.list(), ["example.com", "wikipedia.org"]);
        typed.sent("  ");
        assert_eq!(typed.list().len(), 2);
    }
}
