//! Dragging files and folders: what a drop does in each look, the right-button drag's menu, the
//! pointers with their little marks, and the list of what Undo can take back. The rules were
//! measured on the three Reference PCs (`private/probes/drag18`, captures
//! `private/reference/refs/vm/<era>-truecolor-drag-*`):
//! - A drag with the left button moves within one drive and copies to another; a program file
//!   (.exe) makes a shortcut in Windows 95 and 98 (2000 moved it like any file). Ctrl copies,
//!   Ctrl+Shift makes a shortcut, Shift moves; the mark changes as soon as a key goes down or up.
//! - A drag with the right button asks at the drop: Move Here, Copy Here, Create Shortcut(s)
//!   Here, Cancel (2000: Copy Here first), what a left drag would do in bold.
//! - Undo: "Undo Move", "Undo Copy", "Undo Rename", "Undo Delete", several steps back; a shortcut
//!   made by a drag is not recorded (98).
//!
//! The platform does the work with Windows' own file machinery; this module only decides.

use crate::art::Look;
use crate::paint::{Menu, MenuEntry};
use crate::theme::Era;

/// What a drop does with the files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    Move,
    Copy,
    /// A shortcut to each file at the drop place.
    Link,
}

/// What the program a drag comes from allows a drop to do (OLE's offered effects). Bevel95's own
/// drags and Windows' Explorer offer all three; a browser's list of downloads only a copy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offered {
    pub moves: bool,
    pub copy: bool,
    pub link: bool,
}

impl Offered {
    pub const ALL: Offered = Offered { moves: true, copy: true, link: true };

    pub fn has(self, e: Effect) -> bool {
        match e {
            Effect::Move => self.moves,
            Effect::Copy => self.copy,
            Effect::Link => self.link,
        }
    }
}

/// The one rule for what a drop does (the safety review of 2026-11-18, A1): the look's wish
/// (`effect`, or a move for the Recycle Bin) narrowed by what the source offers, decided before
/// anything is done, for the pointer and the drop alike. A wish that is offered stays; else a
/// copy if offered, else a move if offered, else nothing (the "no" sign). A shortcut only where
/// one was wished for. The Recycle Bin (`recycle_bin`) takes only what may be moved: anything
/// else is refused, never turned into a copy.
pub fn narrow(wish: Option<Effect>, offered: Offered, recycle_bin: bool) -> Option<Effect> {
    let wish = wish?;
    if recycle_bin {
        return (wish == Effect::Move && offered.moves).then_some(Effect::Move);
    }
    if offered.has(wish) {
        return Some(wish);
    }
    if wish == Effect::Link {
        return None;
    }
    [Effect::Copy, Effect::Move].into_iter().find(|&e| offered.has(e))
}

/// What the right button's menu at a drop offers: the three (or only Move, for the Recycle Bin
/// and an icon moved about in its own window), each only if the source offers it.
pub fn menu_effects(offered: Offered, only_move: bool) -> Vec<Effect> {
    let all: &[Effect] = if only_move { &[Effect::Move] } else { &[Effect::Move, Effect::Copy, Effect::Link] };
    all.iter().copied().filter(|&e| offered.has(e)).collect()
}

/// The keys held during a drag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub ctrl: bool,
    pub shift: bool,
}

/// The drive (or network share) a path lies on, in lower case: "c:" or "\\server\share".
pub fn drive_of(path: &str) -> String {
    let p = path.replace('/', "\\");
    if let Some(rest) = p.strip_prefix("\\\\") {
        let mut parts = rest.splitn(3, '\\');
        let server = parts.next().unwrap_or("");
        let share = parts.next().unwrap_or("");
        return format!("\\\\{server}\\{share}").to_lowercase();
    }
    p.chars().take(2).collect::<String>().to_lowercase()
}

/// Whether a file is a program in the sense of the 95 and 98 shell's drag rule (it made a
/// shortcut of a dragged program instead of moving it; only .exe was measured).
pub fn is_program(path: &str) -> bool {
    path.to_lowercase().ends_with(".exe")
}

/// What a left-button drag does without keys: move within one drive, copy to another; in 95 and
/// 98 a shortcut when every dragged file is a program.
pub fn default_effect(era: Era, same_drive: bool, all_programs: bool) -> Effect {
    if era != Era::Win2000 && all_programs {
        return Effect::Link;
    }
    if same_drive { Effect::Move } else { Effect::Copy }
}

/// What a drop does with `keys` held (the same in all three looks): Ctrl+Shift a shortcut, Ctrl
/// a copy, Shift a move, else the default.
pub fn effect(era: Era, keys: Keys, same_drive: bool, all_programs: bool) -> Effect {
    match (keys.ctrl, keys.shift) {
        (true, true) => Effect::Link,
        (true, false) => Effect::Copy,
        (false, true) => Effect::Move,
        (false, false) => default_effect(era, same_drive, all_programs),
    }
}

/// Whether the folder `dest` is one of `sources` or lies inside one of them (a folder cannot go
/// into itself).
pub fn into_itself(sources: &[String], dest: &str) -> bool {
    let d = dest.trim_end_matches('\\').to_lowercase();
    sources.iter().any(|s| {
        let s = s.trim_end_matches('\\').to_lowercase();
        d == s || d.starts_with(&format!("{s}\\"))
    })
}

/// Whether every one of `sources` already lies directly in the folder `dest` (a move there
/// changes nothing; in the same window it only moves the icons).
pub fn all_in(sources: &[String], dest: &str) -> bool {
    let d = dest.trim_end_matches('\\').to_lowercase();
    !sources.is_empty()
        && sources.iter().all(|s| {
            let s = s.to_lowercase();
            s.rsplit_once('\\').is_some_and(|(parent, _)| parent.trim_end_matches('\\') == d)
        })
}

/// Whether a drop of `sources` on the folder `dest` with `effect` does anything: never into one of
/// them or a folder inside one of them, and a move never into the folder they all already lie in.
/// The one rule for a drop and for XP's task pane's Move and Copy (the review of 2026-11-30, 2).
pub fn drop_acts(effect: Effect, sources: &[String], dest: &str) -> bool {
    !into_itself(sources, dest) && !(effect == Effect::Move && all_in(sources, dest))
}

/// What a drop into a folder carries out, within what the source offers (the review of
/// 2026-12-09, finding 1): the look's wish (`effect`: the keys, else the look's default) when it
/// is offered. When it is not, a wish that was the look's own default (no keys) falls back to what
/// the source does offer, in Explorer's order of preference: a copy if offered, else a move; so a
/// program file (.exe) out of a source that offers only a move and a copy, whose default in 95 and
/// 98 is a shortcut, is copied instead of dropping nothing. A shortcut asked for by the keys
/// (Ctrl+Shift) is never turned into something else (the "no" sign); a copy or a move asked for by
/// a key falls back as before (`narrow`). `None`: nothing offered that a folder takes.
pub fn folder_effect(era: Era, keys: Keys, same_drive: bool, all_programs: bool, offered: Offered) -> Option<Effect> {
    let wish = effect(era, keys, same_drive, all_programs);
    if offered.has(wish) {
        return Some(wish);
    }
    if wish == Effect::Link && keys.ctrl && keys.shift {
        return None;
    }
    [Effect::Copy, Effect::Move].into_iter().find(|&e| offered.has(e))
}

/// The whole decision for a drop of `sources` into the folder `dest` (`folder_effect`, then the
/// checks of `drop_acts` on the effect actually chosen: never into itself, a move never into the
/// folder they already lie in). Made again at the drop from the list the source gives then.
///
/// A fallback (the wish was not offered) never makes a copy in the folder the files already lie
/// in (the review of 82544f6, finding 1): a copy-only source dropped on its own folder got a
/// "- Copy" duplicate; now nothing is done there (the "no" sign), as before 82544f6. A copy the
/// person asked for (Ctrl, offered) still makes the "- Copy", as Windows does.
pub fn folder_drop(era: Era, keys: Keys, sources: &[String], dest: &str, offered: Offered) -> Option<Effect> {
    if sources.is_empty() {
        return None;
    }
    let same_drive = sources.iter().all(|f| drive_of(f) == drive_of(dest));
    let programs = sources.iter().all(|f| is_program(f));
    let e = folder_effect(era, keys, same_drive, programs, offered)?;
    let wish = effect(era, keys, same_drive, programs);
    if e != wish && e == Effect::Copy && all_in(sources, dest) {
        return None;
    }
    drop_acts(e, sources, dest).then_some(e)
}

/// Whether a step of Undo would put something back into a temporary folder (the review of
/// 2026-12-09, findings 2 and 7): an item moved out of one (a Move whose item's old place lies
/// inside one), or sent to the Recycle Bin from one (a Delete). `in_temp` says whether a whole
/// path's folder lies in one of the temporary folders (the platform asks Windows).
pub fn back_into_temp(step: &Step, in_temp: impl Fn(&str) -> bool) -> bool {
    match step {
        Step::Move(moved) => moved.iter().any(|m| in_temp(&m.was)),
        Step::Delete(was, ..) => was.iter().any(|p| in_temp(p)),
        Step::Rename(_) | Step::Copy(_) => false,
    }
}

/// A step of Undo split by `back_into_temp`'s rule (the review of 82544f6, finding 2): (what can be
/// taken back, what stays where it is). A Move's items are split one by one (each carries its own
/// proof, and each goes back by its own whole path); a Delete with any item from a temporary folder
/// stays whole (its Restore is one command of the Recycle Bin's). Anything else is taken back whole.
pub fn split_by_temp(step: &Step, in_temp: impl Fn(&str) -> bool) -> (Option<Step>, Option<Step>) {
    match step {
        Step::Move(moved) => {
            let (temp, ordinary): (Vec<Moved>, Vec<Moved>) = moved.iter().cloned().partition(|m| in_temp(&m.was));
            let part = |items: Vec<Moved>| (!items.is_empty()).then_some(Step::Move(items));
            (part(ordinary), part(temp))
        }
        Step::Delete(..) if back_into_temp(step, &in_temp) => (None, Some(step.clone())),
        _ => (Some(step.clone()), None),
    }
}

/// The right-button drag's menu: (the menu, what each row does; `None` for the separator and
/// Cancel). `default` is drawn bold. 95 and 98: Move Here, Copy Here, Create Shortcut(s) Here,
/// a line, Cancel; 2000 the same with Copy Here first. Only the entries in `offered` show (a drop
/// on the Recycle Bin can only move).
pub fn drop_menu(era: Era, default: Effect, offered: &[Effect]) -> (Menu, Vec<Option<Effect>>) {
    let order: [Effect; 3] = if era == Era::Win2000 {
        [Effect::Copy, Effect::Move, Effect::Link]
    } else {
        [Effect::Move, Effect::Copy, Effect::Link]
    };
    let mut entries = Vec::new();
    let mut does = Vec::new();
    for e in order.into_iter().filter(|e| offered.contains(e)) {
        let label = match e {
            Effect::Move => "&Move Here",
            Effect::Copy => "&Copy Here",
            Effect::Link => "Create &Shortcut(s) Here",
        };
        let mut entry = MenuEntry::item(label, None);
        entry.bold = e == default;
        entries.push(entry);
        does.push(Some(e));
    }
    entries.push(MenuEntry::separator());
    does.push(None);
    entries.push(MenuEntry::item("Cancel", None));
    does.push(None);
    (Menu { show_keys: era.always_shows_keys(), ..Menu::new(entries) }, does)
}

/// One thing Undo can take back. Paths are whole paths as Windows names them.
///
/// Undo takes back only what it can prove (the outside review of 2026-11-17): what a move or a
/// copy made is decided before the operation (`plan`: each item's place at the destination and
/// whether it was free) and checked after it, item by item (`moved`, `copied`); nothing else of
/// the destination folder is ever looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Items moved: where each is now, where it was, and what it was like right after the move.
    Move(Vec<Moved>),
    /// Items copied: each copy made, with what it was like when made.
    Copy(Vec<Made>),
    /// An item renamed: its name now, its name before (whole paths), and what it was like right
    /// after the rename.
    Rename(Moved),
    /// Items sent to the Recycle Bin: where they were, and the operation's start and end
    /// (seconds since 1970), so the Recycle Bin's own records of them can be told from older and
    /// newer ones of the same name.
    Delete(Vec<String>, u64, u64),
}

/// What an item was like: a file's size and time of last change; a folder's number of items,
/// their total size and the newest time of change in it (read through the whole folder).
/// Times are nanoseconds since 1970.
///
/// A folder's `digest` sums up every item in it one by one (`entry_digest`: its place inside the
/// folder, kind, size and time of change), so that an edit that leaves the count, the total and
/// the newest time as they were (a file dated in the future beside it) still shows (an outside
/// review of 2026-12-12, finding 13). 0: not known (a file, or a record of `undo.txt` format 4 or
/// older): a folder recorded so is never taken back by Undo Copy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Proof {
    pub folder: bool,
    pub items: u64,
    pub bytes: u64,
    pub newest: u64,
    pub digest: u64,
}

/// One item's share of a folder's `Proof::digest`: its place inside the folder (`relative`, case as
/// it is), whether it is a folder, its size and time of change. The shares of all items are added
/// (`digest_of`), so the order they are read in does not count.
pub fn entry_digest(relative: &str, folder: bool, bytes: u64, newest: u64) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: u8| {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    relative.bytes().for_each(&mut eat);
    eat(0);
    eat(u8::from(folder));
    bytes.to_le_bytes().into_iter().chain(newest.to_le_bytes()).for_each(&mut eat);
    // A last mix, so that added shares do not cancel out in simple ways.
    let mut z = h.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A folder's digest from its items' shares (`entry_digest`); never 0 (0 means not known).
pub fn digest_of(shares: impl Iterator<Item = u64>) -> u64 {
    shares.fold(0x5eed_u64, u64::wrapping_add).max(1)
}

impl Proof {
    /// Whether a copy just made is like its source: a file of the same size and time of change
    /// (Windows' copy keeps the time), a folder of the same number of items and total size.
    pub fn copy_of(&self, source: &Proof) -> bool {
        self.folder == source.folder
            && self.items == source.items
            && self.bytes == source.bytes
            && (self.folder || self.newest == source.newest)
    }
}

/// One copy Undo Copy may take back: where it is and what it was like when made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub path: String,
    pub proof: Proof,
}

/// One item a move or a rename took somewhere Undo may take it back from: where it is now, where
/// it was, and what it was like right after (`proof`, read off the disk once the operation was
/// done). Undo takes it back only while the item there is still like that: if another program put
/// something else in its place meanwhile, Undo would otherwise move or rename the replacement (an
/// outside audit of 2026-12-03). `None`: a step from an `undo.txt` written before proofs were kept
/// (format 2), or an item that could not be read right after: such a step cannot be proven and
/// Undo refuses it (`undo_failed`), as an impossible step.
///
/// Since the same day's second step, also the item's identity where the volume gives stable ones
/// (`identity`: NTFS and ReFS, the volume's serial number and the file's ID). With one, the item is
/// the same whatever its size and time (a file renamed, then edited and saved, is still renamed
/// back); without (FAT, exFAT, a network drive, an older list) the proof decides as before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub now: String,
    pub was: String,
    pub proof: Option<Proof>,
    pub identity: Option<Identity>,
}

/// A file's or folder's identity on a volume that keeps it stable (NTFS, ReFS): the volume's serial
/// number and the file's 128-bit ID, as Windows gives them for an open handle (FILE_ID_INFO).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Identity {
    pub volume: u64,
    pub file: u128,
}

impl Identity {
    /// As `undo.txt` keeps it: the volume and the file ID in hexadecimal, a colon between.
    fn to_field(self) -> String {
        format!("{:016x}:{:032x}", self.volume, self.file)
    }

    fn from_field(s: &str) -> Option<Identity> {
        let (v, f) = s.split_once(':')?;
        Some(Identity { volume: u64::from_str_radix(v, 16).ok()?, file: u128::from_str_radix(f, 16).ok()? })
    }
}

impl Moved {
    /// `now` and `was` with the proof `proof_of` and the identity `identity_of` read of `now` (right
    /// after the operation).
    pub fn proven(
        now: String,
        was: String,
        proof_of: impl Fn(&str) -> Option<Proof>,
        identity_of: impl Fn(&str) -> Option<Identity>,
    ) -> Moved {
        let (proof, identity) = (proof_of(&now), identity_of(&now));
        Moved { now, was, proof, identity }
    }

    /// `now` and `was` without a proof (an older list's step; the tests' steps that are only shown).
    pub fn unproven(now: impl Into<String>, was: impl Into<String>) -> Moved {
        Moved { now: now.into(), was: was.into(), proof: None, identity: None }
    }

    /// Whether the item at `now` is still the one the operation left there: with a recorded
    /// identity, the item there now has the same (`identity_of`; its size and time do not matter);
    /// else its proof as it is now (`proof_of`) equals the one read right after. Without either:
    /// never.
    pub fn still_there(&self, proof_of: impl Fn(&str) -> Option<Proof>, identity_of: impl Fn(&str) -> Option<Identity>) -> bool {
        match self.identity {
            Some(id) => identity_of(&self.now) == Some(id),
            // A proof recorded without a digest (an older `undo.txt`, before format 5) is compared
            // as it was then, without the digest (a review of round 1 of the repairs after an
            // outside review of 2026-12-12: every older folder move and rename was refused).
            None => self.proof.is_some_and(|was| proof_of(&self.now).is_some_and(|now| now == was || (was.digest == 0 && Proof { digest: 0, ..now } == was))),
        }
    }
}

impl Step {
    /// A move's step of (now, was) pairs without proofs (an older list's; shown only).
    pub fn moved_unproven(pairs: Vec<(String, String)>) -> Step {
        Step::Move(pairs.into_iter().map(|(now, was)| Moved::unproven(now, was)).collect())
    }

    /// A rename's step without a proof (an older list's; shown only).
    pub fn renamed_unproven(now: String, was: String) -> Step {
        Step::Rename(Moved::unproven(now, was))
    }

    /// Whether every moved or renamed item of the step is still the one the operation left there
    /// (`proof_of` and `identity_of` read each as it is now; see `Moved`). Copy and Delete have
    /// their own checks: true.
    pub fn items_unchanged(&self, proof_of: impl Fn(&str) -> Option<Proof>, identity_of: impl Fn(&str) -> Option<Identity>) -> bool {
        match self {
            Step::Move(moved) => moved.iter().all(|m| m.still_there(&proof_of, &identity_of)),
            Step::Rename(m) => m.still_there(&proof_of, &identity_of),
            Step::Copy(_) | Step::Delete(..) => true,
        }
    }
}

/// One item of a move or a copy, decided before the operation: where it is, where it goes
/// (whole paths), and whether that place was free.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    pub from: String,
    pub to: String,
    pub free: bool,
}

/// The whole path of `name` in the folder `dir`.
pub fn join(dir: &str, name: &str) -> String {
    format!("{}\\{name}", dir.trim_end_matches('\\'))
}

/// The name Windows (today's, with FOF_RENAMEONCOLLISION) gives a copy of `name` in its own
/// folder: "a - Copy.txt", then "a - Copy (2).txt" and so on; a folder's dot is no extension
/// ("v1.2 - Copy"), a file's last dot is ("arc.tar - Copy.gz"); measured on Windows 11.
pub fn copy_name(name: &str, folder: bool, taken: impl Fn(&str) -> bool) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if !folder && i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    crate::desktop::new_name(&format!("{stem} - Copy"), ext, taken)
}

/// Where each of `sources` goes in the folder `dir`, decided before a move or copy. A copy of an
/// item of `dir` itself (`own_folder`) gets the copy's name, chosen free here (so it is known
/// exactly, not read off the folder afterwards); everything else keeps its name, and its place
/// is free only if nothing is there (`exists`) and no earlier item of the same operation goes
/// there.
pub fn plan(
    sources: &[String],
    dir: &str,
    copy: bool,
    own_folder: impl Fn(&str) -> bool,
    is_folder: impl Fn(&str) -> bool,
    exists: impl Fn(&str) -> bool,
) -> Vec<Planned> {
    let mut out: Vec<Planned> = Vec::new();
    for from in sources {
        let name = name_of(from).to_string();
        let planned = |p: &str, out: &[Planned]| out.iter().any(|o| o.to.eq_ignore_ascii_case(p));
        let to = if copy && own_folder(from) {
            join(dir, &copy_name(&name, is_folder(from), |n| exists(&join(dir, n)) || planned(&join(dir, n), &out)))
        } else {
            join(dir, &name)
        };
        let free = !exists(&to) && !planned(&to, &out);
        out.push(Planned { from: from.clone(), to, free });
    }
    out
}

/// What a move did that Undo can take back: each item whose place was free before, that is
/// there now and gone from where it was, as (now, was). An item that merged into or replaced
/// something already there is not among them.
pub fn moved(plan: &[Planned], exists: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    plan.iter().filter(|p| p.free && exists(&p.to) && !exists(&p.from)).map(|p| (p.to.clone(), p.from.clone())).collect()
}

/// What a copy made that Undo can take back: each item whose place was free before and that is
/// there now, like its source (`proof_of` reads an item as it is now), with its proof.
pub fn copied(plan: &[Planned], proof_of: impl Fn(&str) -> Option<Proof>) -> Vec<Made> {
    plan.iter()
        .filter(|p| p.free)
        .filter_map(|p| {
            let proof = proof_of(&p.to)?;
            let source = proof_of(&p.from)?;
            proof.copy_of(&source).then(|| Made { path: p.to.clone(), proof })
        })
        .collect()
}

/// What a move or copy leaves for Undo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recorded {
    /// What it provably made (all of it or a part): a new step.
    Step(Step),
    /// It provably did nothing: the list stays as it was.
    Nothing,
    /// Something may have happened that cannot be taken back: the list is emptied.
    Unproven,
}

/// What an operation planned as `plan` leaves for Undo, given the step of what it provably made
/// (`moved`, `copied`; None: nothing of it). Without a step the list is left as it is only when
/// the operation provably did nothing: every planned place was free before and is still free
/// (`free_now`), and every source is still where it was (`still_there`); nothing was made,
/// nothing went. In every other case, and whenever in doubt (a place or source that cannot be
/// read counts as changed, so the callbacks answer true only when sure), the list is emptied.
pub fn recorded(
    plan: &[Planned],
    step: Option<Step>,
    free_now: impl Fn(&str) -> bool,
    still_there: impl Fn(&str) -> bool,
) -> Recorded {
    match step {
        Some(step) => Recorded::Step(step),
        None if !plan.is_empty() && plan.iter().all(|p| p.free && free_now(&p.to) && still_there(&p.from)) => Recorded::Nothing,
        None => Recorded::Unproven,
    }
}

/// Undo Copy's choice: the copies still exactly as they were made (to the Recycle Bin, after the
/// look's question) and those changed since (left, with the look's message); a copy that is gone
/// is in neither. A folder is the same only with the same digest (every item in it one by one: an
/// outside review of 2026-12-12, finding 13); a folder recorded without one (an older `undo.txt`)
/// cannot be proven and is left.
pub fn undo_copy(made: &[Made], now: impl Fn(&str) -> Option<Proof>) -> (Vec<Made>, Vec<Left>) {
    let mut take = Vec::new();
    let mut left = Vec::new();
    for m in made {
        let provable = !(m.proof.folder && m.proof.digest == 0);
        match now(&m.path) {
            Some(p) if provable && p == m.proof => take.push(m.clone()),
            Some(_) => left.push(Left { path: m.path.clone(), unproven: !provable }),
            None => {}
        }
    }
    (take, left)
}

/// A copy Undo Copy leaves where it is: changed since it was made, or (`unproven`) a folder
/// recorded by an older Bevel95 without the digest that could prove it unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    pub path: String,
    pub unproven: bool,
}

/// Edit's Undo while there is nothing to take back (grayed): "Undo" with "Ctrl+Z" in all three
/// (`win98-truecolor-drag-undo-empty-editmenu`, 95's `win95-truecolor-folder-mc-menu-edit`; 95
/// and 98 drop the Ctrl+Z once the entry names a step).
pub fn empty_undo_label(_era: Era) -> &'static str {
    "&Undo\tCtrl+Z"
}

/// How many steps back Undo goes (the Reference PCs went back several; their limit was not
/// reached: Bevel95's ten, PROVISIONAL).
pub const DEPTH: usize = 10;

fn name_of(path: &str) -> &str {
    path.trim_end_matches('\\').rsplit('\\').next().unwrap_or(path)
}

impl Step {
    /// Every path the step names (where items are now and where they were).
    pub fn paths(&self) -> Vec<&str> {
        match self {
            Step::Move(moves) => moves.iter().flat_map(|m| [m.now.as_str(), m.was.as_str()]).collect(),
            Step::Copy(made) => made.iter().map(|m| m.path.as_str()).collect(),
            Step::Rename(m) => vec![m.now.as_str(), m.was.as_str()],
            Step::Delete(paths, ..) => paths.iter().map(String::as_str).collect(),
        }
    }

    /// Whether the step is all of a live test's own items (each named "Bevel95 test ..."): only
    /// such a step is taken back by a test's Undo (the third safety review of 2026-11-18, C4).
    pub fn test_only(&self) -> bool {
        let paths = self.paths();
        !paths.is_empty()
            && paths.iter().all(|p| p.trim_end_matches('\\').rsplit('\\').next().is_some_and(|name| name.starts_with("Bevel95 test")))
    }

    /// The word after "Undo".
    pub fn word(&self) -> &'static str {
        match self {
            Step::Move(_) => "Move",
            Step::Copy(_) => "Copy",
            Step::Rename(..) => "Rename",
            Step::Delete(..) => "Delete",
        }
    }

    /// The Edit menu's entry (and the menus on the empty area and the desktop): "&Undo Move", with
    /// "Ctrl+Z" beside it in 2000 only (the Reference PCs).
    pub fn label(&self, era: Era) -> String {
        let key = if era == Era::Win2000 { "\tCtrl+Z" } else { "" };
        format!("&Undo {}{key}", self.word())
    }

    /// The status bar's words for the entry (98: "Undo Move of 'a3'", "Undo Rename of 'a2' to
    /// 'r2'"). Several items: "of N items" (not measured, PROVISIONAL).
    pub fn help(&self) -> String {
        let of = |paths: Vec<&str>| match paths.as_slice() {
            [one] => format!("'{}'", name_of(one)),
            many => format!("{} items", many.len()),
        };
        match self {
            Step::Move(moved) => format!("Undo Move of {}", of(moved.iter().map(|m| m.was.as_str()).collect())),
            Step::Copy(made) => format!("Undo Copy of {}", of(made.iter().map(|m| m.path.as_str()).collect())),
            Step::Rename(m) => format!("Undo Rename of '{}' to '{}'", name_of(&m.was), name_of(&m.now)),
            Step::Delete(was, ..) => format!("Undo Delete of {}", of(was.iter().map(String::as_str).collect())),
        }
    }

    /// One line of `undo.txt`: the kind, then the fields, tab-separated (no Windows file name holds
    /// a tab). A copy: per copy its path, "file" or "folder", items, bytes and newest change. A move
    /// (per item) and a rename: now, was, then the proof the same way ("none" 0 0 0 without one),
    /// then the identity (`Identity::to_field`, or "none"; format 4).
    fn to_line(&self) -> String {
        let proof = |m: &Moved| {
            let p = match &m.proof {
                Some(p) => format!("{}\t{}\t{}\t{}\t{}", if p.folder { "folder" } else { "file" }, p.items, p.bytes, p.newest, p.digest),
                None => String::from("none\t0\t0\t0\t0"),
            };
            let id = m.identity.map_or_else(|| String::from("none"), Identity::to_field);
            format!("{p}\t{id}")
        };
        match self {
            Step::Move(moved) => {
                let mut s = String::from("move");
                for m in moved {
                    s.push_str(&format!("\t{}\t{}\t{}", m.now, m.was, proof(m)));
                }
                s
            }
            Step::Copy(made) => {
                let mut s = String::from("copy");
                for m in made {
                    let p = &m.proof;
                    let kind = if p.folder { "folder" } else { "file" };
                    s.push_str(&format!("\t{}\t{kind}\t{}\t{}\t{}\t{}", m.path, p.items, p.bytes, p.newest, p.digest));
                }
                s
            }
            Step::Rename(m) => format!("rename\t{}\t{}\t{}", m.now, m.was, proof(m)),
            Step::Delete(was, from, until) => {
                std::iter::once(format!("delete\t{from}\t{until}")).chain(was.iter().cloned()).collect::<Vec<_>>().join("\t")
            }
        }
    }

    /// A step of a line in format `version` (2: moves and renames without proofs; 3: with them; 4:
    /// with their identity too). `None`: a line that is not one (the list then leaves it out).
    fn from_line(line: &str, version: u32) -> Option<Step> {
        let mut f = line.split('\t');
        let kind = f.next()?;
        let rest: Vec<String> = f.map(str::to_string).collect();
        // A proof's fields (four; five with the digest from format 5 on): Some(None) for "none" (no
        // proof), None when malformed.
        let proof_fields = if version >= 5 { 5 } else { 4 };
        let proof_of = |c: &[String]| -> Option<Option<Proof>> {
            let folder = match c[0].as_str() {
                "folder" => true,
                "file" => false,
                "none" => return Some(None),
                _ => return None,
            };
            let digest = if version >= 5 { c[4].parse().ok()? } else { 0 };
            Some(Some(Proof { folder, items: c[1].parse().ok()?, bytes: c[2].parse().ok()?, newest: c[3].parse().ok()?, digest }))
        };
        // Fields per moved item: now and was, then the proof's from format 3 on, the identity from
        // format 4 on.
        let per = match version {
            5.. => 8,
            4 => 7,
            3 => 6,
            _ => 2,
        };
        let moved = |c: &[String]| -> Option<Moved> {
            let proof = if version >= 3 { proof_of(&c[2..2 + proof_fields])? } else { None };
            let identity = match (version >= 4).then(|| c[2 + proof_fields].as_str()) {
                None | Some("none") => None,
                Some(field) => Some(Identity::from_field(field)?),
            };
            Some(Moved { now: c[0].clone(), was: c[1].clone(), proof, identity })
        };
        let step = match kind {
            "move" if !rest.is_empty() && rest.len().is_multiple_of(per) => {
                Step::Move(rest.chunks(per).map(moved).collect::<Option<Vec<Moved>>>()?)
            }
            "copy" if !rest.is_empty() && rest.len().is_multiple_of(1 + proof_fields) => {
                let mut made = Vec::new();
                for c in rest.chunks(1 + proof_fields) {
                    let proof = proof_of(&c[1..1 + proof_fields])??;
                    made.push(Made { path: c[0].clone(), proof });
                }
                Step::Copy(made)
            }
            "rename" if rest.len() == per => Step::Rename(moved(&rest)?),
            "delete" if rest.len() >= 3 => Step::Delete(rest[2..].to_vec(), rest[0].parse().ok()?, rest[1].parse().ok()?),
            _ => return None,
        };
        Some(step)
    }
}

/// The first line of `undo.txt` in the format of 2026-12-03 (moves and renames with their proof, as
/// copies had since 2026-11-17). A file with the header of 2026-11-17 (`UNDO_HEADER_2`) still loads:
/// its moves and renames come without a proof, stay on the list in their place (so Undo never
/// reaches past them to an older step), and are refused when Undo comes to them. A file with
/// neither header is of the oldest format, whose steps cannot be proven: they are dropped.
/// Format 4 (the same day's second step) adds each moved or renamed item's identity (`Identity`); a
/// format-3 file still loads, its steps without one, proven by size and time as before.
/// Format 5 (an outside review of 2026-12-12, finding 13) adds each proof's digest (`Proof::digest`);
/// a format-4 file still loads, its proofs without one: a copied folder recorded so is left by Undo
/// Copy (with the look's message), never taken.
const UNDO_HEADER: &str = "bevel95 undo 5";
const UNDO_HEADER_4: &str = "bevel95 undo 4";
const UNDO_HEADER_3: &str = "bevel95 undo 3";
const UNDO_HEADER_2: &str = "bevel95 undo 2";

/// What Undo can take back, the newest last. Shared by the desktop and every folder window (the
/// shell's one list in Windows): kept in `undo.txt` in the data folder, which each program reads
/// before it shows or carries out Undo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UndoList {
    pub steps: Vec<Step>,
}

impl UndoList {
    pub fn parse(text: &str) -> UndoList {
        let mut lines = text.lines();
        let version = match lines.next().map(str::trim_end) {
            Some(UNDO_HEADER) => 5,
            Some(UNDO_HEADER_4) => 4,
            Some(UNDO_HEADER_3) => 3,
            Some(UNDO_HEADER_2) => 2,
            _ => return UndoList::default(),
        };
        UndoList { steps: lines.filter_map(|l| Step::from_line(l, version)).collect() }
    }

    pub fn to_text(&self) -> String {
        std::iter::once(format!("{UNDO_HEADER}\n")).chain(self.steps.iter().map(|s| s.to_line() + "\n")).collect()
    }

    /// What an operation leaves for Undo: its step, or, when nothing of it could be recorded (a
    /// merge, a replacement, a drop of which nothing is provably there), an empty list, so that
    /// Undo never reaches past it to an older step.
    pub fn record(&mut self, step: Option<Step>) {
        match step {
            Some(step) => self.push(step),
            None => self.steps.clear(),
        }
    }

    /// What a move or copy leaves (`recorded`): its step, nothing at all (an operation that
    /// provably did nothing leaves the list alone), or an empty list.
    pub fn leave(&mut self, r: Recorded) {
        match r {
            Recorded::Step(step) => self.push(step),
            Recorded::Nothing => {}
            Recorded::Unproven => self.steps.clear(),
        }
    }

    /// A new step; the oldest goes beyond `DEPTH`.
    pub fn push(&mut self, step: Step) {
        self.steps.push(step);
        if self.steps.len() > DEPTH {
            let extra = self.steps.len() - DEPTH;
            self.steps.drain(..extra);
        }
    }

    pub fn last(&self) -> Option<&Step> {
        self.steps.last()
    }

    pub fn pop(&mut self) -> Option<Step> {
        self.steps.pop()
    }
}

/// Whether `path` lies inside a drive's Recycle Bin folder (`X:\$Recycle.Bin\...`, and the older
/// `RECYCLER`, `RECYCLED`): an item dragged out of Windows' own Recycle Bin window.
pub fn in_recycle_bin(path: &str) -> bool {
    let p = path.replace('/', "\\").to_ascii_lowercase();
    let rest = p.strip_prefix(r"\\?\").unwrap_or(&p);
    let b = rest.as_bytes();
    if b.len() < 3 || !b[0].is_ascii_alphabetic() || b[1] != b':' || b[2] != b'\\' {
        return false;
    }
    let first = rest[3..].split('\\').next().unwrap_or("");
    matches!(first, "$recycle.bin" | "recycler" | "recycled") && rest[3..].contains('\\')
}

/// The message when a step cannot be taken back (an item is gone or its old place is taken):
/// (title, text). 98: "Error Renaming File" / "Cannot rename file:  File system error (1026)."
/// (two spaces, as on the PC); 2000: "Error Renaming File or Folder" / "Cannot rename file:
/// Cannot read from the source file or disk." (both measured after an impossible Undo Rename).
/// 95 had 98's shell. A move or copy taken back says "move" and "delete" in the same pattern
/// (not measured, PROVISIONAL).
pub fn undo_failed(era: Era, step: &Step) -> (String, String) {
    let (verb, title98, title2000) = match step {
        Step::Rename(..) => ("rename", "Error Renaming File", "Error Renaming File or Folder"),
        Step::Move(_) | Step::Delete(..) => ("move", "Error Moving File", "Error Moving File or Folder"),
        Step::Copy(_) => ("delete", "Error Deleting File", "Error Deleting File or Folder"),
    };
    match era {
        Era::Win2000 => (title2000.into(), format!("Cannot {verb} file: Cannot read from the source file or disk.")),
        _ => (title98.into(), format!("Cannot {verb} file:  File system error (1026).")),
    }
}

/// The message when Undo Delete left `n` items in the Recycle Bin because it holds more than one
/// deleted item of that name from that moment and cannot tell which one to put back (an outside
/// review of 2026-12-12, finding 14; shown since a review of its repair): (title, text). The title
/// is the look's for a Delete that cannot be taken back (`undo_failed`); the words are Bevel95's own,
/// PROVISIONAL.
pub fn undo_left_in_bin(era: Era, n: usize) -> (String, String) {
    let (title, gap) = if era == Era::Win2000 { ("Error Moving File or Folder", " ") } else { ("Error Moving File", "  ") };
    let text = if n == 1 {
        format!(
            "Cannot move file:{gap}1 item stayed in the Recycle Bin. It holds more than one deleted item of that name from that moment, and Undo cannot tell which one to put back. Open the Recycle Bin to restore the one you want."
        )
    } else {
        format!(
            "Cannot move {n} files:{gap}they stayed in the Recycle Bin. It holds more than one deleted item of each of their names from that moment, and Undo cannot tell which ones to put back. Open the Recycle Bin to restore the ones you want."
        )
    };
    (title.into(), text)
}

/// The message when Undo leaves items out of a temporary folder where they are (`back_into_temp`):
/// (title, text). `left`: the part of the step that stays (a Move's items, or a Delete's items in
/// the Recycle Bin); `others_back`: the step's other items were taken back. The title is the look's
/// own for a move that cannot be taken back (`undo_failed`); the words are Bevel95's own
/// (PROVISIONAL: the Reference PCs had no such case), one item or several, and for a Delete they
/// point to the Recycle Bin, where the items are.
pub fn undo_from_temp(era: Era, left: &Step, others_back: bool) -> (String, String) {
    let title = if era == Era::Win2000 { "Error Moving File or Folder" } else { "Error Moving File" };
    let (n, delete) = match left {
        Step::Move(moved) => (moved.len(), false),
        Step::Delete(was, ..) => (was.len(), true),
        Step::Rename(_) => (1, false),
        Step::Copy(made) => (made.len(), false),
    };
    let came = if n == 1 { "This item came".to_string() } else { format!("These {n} items came") };
    let rest = match (delete, n == 1) {
        (false, true) => "so it cannot be moved back. Delete it here if you do not want it.",
        (false, false) => "so they cannot be moved back. Delete them here if you do not want them.",
        (true, true) => "so it is not put back there. It is in the Recycle Bin: restore it from there if you need it.",
        (true, false) => "so they are not put back there. They are in the Recycle Bin: restore them from there if you need them.",
    };
    let before = if others_back { "The other items were moved back. " } else { "" };
    (title.into(), format!("{before}{came} from a temporary folder that the other program has removed or will remove, {rest}"))
}

/// The message when Undo Copy leaves copies that were changed after they were made: (title,
/// text), in the pattern of `undo_failed` (Bevel95's own words, PROVISIONAL: the Reference PCs
/// deleted a changed copy). Folders copied by an older Bevel95, which did not record enough to
/// prove them unchanged, are said to be so (PROVISIONAL words too).
pub fn copies_left(era: Era, left: &[Left]) -> (String, String) {
    let gap = if era == Era::Win2000 { " " } else { "  " };
    let title = if era == Era::Win2000 { "Error Deleting File or Folder" } else { "Error Deleting File" };
    let unproven = !left.is_empty() && left.iter().all(|l| l.unproven);
    let text = match (left, unproven) {
        ([one], false) => format!("Cannot delete file:{gap}'{}' was changed after it was copied, so Undo left it.", name_of(&one.path)),
        ([one], true) => format!(
            "Cannot delete file:{gap}'{}' was copied by an earlier version of Bevel95, which did not keep enough to prove it unchanged, so Undo left it.",
            name_of(&one.path)
        ),
        (many, false) if many.iter().any(|l| l.unproven) => format!(
            "Cannot delete {} files:{gap}they were changed after they were copied, or cannot be proven unchanged, so Undo left them.",
            many.len()
        ),
        (many, false) => format!("Cannot delete {} files:{gap}they were changed after they were copied, so Undo left them.", many.len()),
        (many, true) => format!(
            "Cannot delete {} files:{gap}they were copied by an earlier version of Bevel95, which did not keep enough to prove them unchanged, so Undo left them.",
            many.len()
        ),
    };
    (title.into(), text)
}

/// A drag pointer drawn from measured pixels: `#` black, `o` white, `a` gray (808080), `.`
/// see-through, and the pixel it points with.
pub struct PointerArt {
    pub rows: &'static [&'static str],
    pub hot: (i32, i32),
}

impl PointerArt {
    /// The pixel at (x, y) as 0xAARRGGBB (0 for see-through).
    pub fn pixel(&self, x: i32, y: i32) -> u32 {
        let c = (x >= 0 && y >= 0).then(|| self.rows.get(y as usize).and_then(|r| r.as_bytes().get(x as usize))).flatten();
        match c {
            Some(b'#') => 0xFF00_0000,
            Some(b'o') => 0xFFFF_FFFF,
            Some(b'a') => 0xFF80_8080,
            _ => 0,
        }
    }

    pub fn size(&self) -> (i32, i32) {
        (self.rows.iter().map(|r| r.len() as i32).max().unwrap_or(0), self.rows.len() as i32)
    }
}

/// The pointer during a drag in `era`: the arrow for a move, the arrow with a box holding a plus
/// (copy) or the shortcut arrow (link); `None` the "no" sign. Read off the Reference PCs
/// (`private/probes/drag18/pointers`): 95's are 98's pixel for pixel; 2000's arrow is a row longer
/// and its box sits 7 rows higher.
pub fn pointer(era: Era, effect: Option<Effect>) -> &'static PointerArt {
    let old = era != Era::Win2000;
    match (effect, old) {
        (None, _) => &NO,
        (Some(Effect::Move), true) => &MOVE_98,
        (Some(Effect::Copy), true) => &COPY_98,
        (Some(Effect::Link), true) => &LINK_98,
        (Some(Effect::Move), false) => &MOVE_2000,
        (Some(Effect::Copy), false) => &COPY_2000,
        (Some(Effect::Link), false) => &LINK_2000,
    }
}

const MOVE_98: PointerArt = PointerArt { rows: crate::art::rows("drag/move", Look::Win98).rows, hot: (0, 0) };

const COPY_98: PointerArt = PointerArt { rows: crate::art::rows("drag/copy", Look::Win98).rows, hot: (0, 0) };

const LINK_98: PointerArt = PointerArt { rows: crate::art::rows("drag/link", Look::Win98).rows, hot: (0, 0) };

const MOVE_2000: PointerArt = PointerArt { rows: crate::art::rows("drag/move", Look::Win2000).rows, hot: (0, 0) };

const COPY_2000: PointerArt = PointerArt { rows: crate::art::rows("drag/copy", Look::Win2000).rows, hot: (0, 0) };

const LINK_2000: PointerArt = PointerArt { rows: crate::art::rows("drag/link", Look::Win2000).rows, hot: (0, 0) };

const NO: PointerArt = PointerArt { rows: crate::art::rows("drag/no", Look::Win98).rows, hot: (9, 9) };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_already_in_a_recycle_bin_are_told() {
        assert!(in_recycle_bin(r"C:\$Recycle.Bin\S-1-5-21\$RAB12CD.txt"));
        assert!(in_recycle_bin(r"d:\$RECYCLE.BIN\S-1\$R1"));
        assert!(in_recycle_bin(r"\\?\C:\$Recycle.Bin\S-1\$R1"));
        assert!(in_recycle_bin(r"E:\RECYCLER\S-1\Dc1.txt"));
        assert!(!in_recycle_bin(r"C:\$Recycle.Bin"));
        assert!(!in_recycle_bin(r"C:\Users\someone\$Recycle.Bin\x.txt"));
        assert!(!in_recycle_bin(r"C:\Users\someone\Documents\notes.txt"));
        assert!(!in_recycle_bin(r"\\server\share\$Recycle.Bin\x"));
    }

    /// A live test's Undo takes back only a step of test items (the third safety review of
    /// 2026-11-18, C4): a move of a person's file into a test folder, or out of one, is not one.
    #[test]
    fn only_a_step_of_test_items_is_a_tests() {
        let made = |p: &str| Made { path: p.into(), proof: Proof::default() };
        assert!(Step::moved_unproven(vec![("C:\\t\\Bevel95 test b\\Bevel95 test x.txt".into(), "C:\\t\\Bevel95 test a\\Bevel95 test x.txt".into())]).test_only());
        assert!(Step::Copy(vec![made("C:\\Users\\someone\\Desktop\\Bevel95 test x - Copy.txt")]).test_only());
        assert!(Step::renamed_unproven("C:\\t\\Bevel95 test y".into(), "C:\\t\\Bevel95 test x".into()).test_only());
        assert!(!Step::moved_unproven(vec![("C:\\t\\Bevel95 test b\\Letter.docx".into(), "C:\\Users\\someone\\Letter.docx".into())]).test_only());
        assert!(!Step::renamed_unproven("C:\\t\\Bevel95 test y".into(), "C:\\t\\Taxes".into()).test_only());
        assert!(!Step::Delete(vec!["C:\\t\\Bevel95 test x".into(), "C:\\t\\Photos".into()], 0, 0).test_only());
        assert!(!Step::Copy(Vec::new()).test_only(), "an empty step is nobody's");
    }

    /// Every wish with every offer, into a folder and onto the Recycle Bin (the safety review of
    /// 2026-11-18, A1: a download offered only as a copy was moved, and binned on the Recycle Bin).
    #[test]
    fn a_drop_does_only_what_the_source_offers() {
        use Effect::{Copy, Link, Move};
        let offer = |m: bool, c: bool, l: bool| Offered { moves: m, copy: c, link: l };
        // (wish, offered moves/copy/link, into a folder, onto the Recycle Bin)
        type Row = (Option<Effect>, (bool, bool, bool), Option<Effect>, Option<Effect>);
        #[rustfmt::skip]
        let table: &[Row] = &[
            (Some(Move), (true, true, true),    Some(Move), Some(Move)),
            (Some(Move), (false, true, true),   Some(Copy), None),
            (Some(Move), (false, true, false),  Some(Copy), None),
            (Some(Move), (true, false, false),  Some(Move), Some(Move)),
            (Some(Move), (false, false, true),  None,       None),
            (Some(Move), (false, false, false), None,       None),
            (Some(Move), (true, true, false),   Some(Move), Some(Move)),
            (Some(Move), (true, false, true),   Some(Move), Some(Move)),
            (Some(Copy), (true, true, true),    Some(Copy), None),
            (Some(Copy), (true, false, false),  Some(Move), None),
            (Some(Copy), (true, false, true),   Some(Move), None),
            (Some(Copy), (false, true, false),  Some(Copy), None),
            (Some(Copy), (false, false, true),  None,       None),
            (Some(Copy), (false, false, false), None,       None),
            (Some(Copy), (true, true, false),   Some(Copy), None),
            (Some(Copy), (false, true, true),   Some(Copy), None),
            (Some(Link), (true, true, true),    Some(Link), None),
            (Some(Link), (true, true, false),   None,       None),
            (Some(Link), (false, false, true),  Some(Link), None),
            (Some(Link), (false, true, false),  None,       None),
            (Some(Link), (true, false, false),  None,       None),
            (Some(Link), (false, false, false), None,       None),
            (Some(Link), (true, false, true),   Some(Link), None),
            (Some(Link), (false, true, true),   Some(Link), None),
        ];
        for &(wish, (m, c, l), folder, bin) in table {
            assert_eq!(narrow(wish, offer(m, c, l), false), folder, "{wish:?} offered {m}/{c}/{l} into a folder");
            assert_eq!(narrow(wish, offer(m, c, l), true), bin, "{wish:?} offered {m}/{c}/{l} onto the Recycle Bin");
        }
        // Every combination: nothing refused stays refused, and what is done is always offered.
        for bits in 0..8u8 {
            let o = offer(bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
            for wish in [None, Some(Move), Some(Copy), Some(Link)] {
                assert_eq!(table.iter().filter(|r| r.0 == wish && offer(r.1.0, r.1.1, r.1.2) == o).count(), usize::from(wish.is_some()));
                for bin in [false, true] {
                    let done = narrow(wish, o, bin);
                    assert!(done.is_none_or(|e| o.has(e)), "{wish:?} {o:?}: {done:?} was not offered");
                    if wish.is_none() {
                        assert_eq!(done, None);
                    }
                }
            }
        }
        // Bevel95's own drags and Explorer's offer everything: the look's wish as before.
        for wish in [Move, Copy, Link] {
            assert_eq!(narrow(Some(wish), Offered::ALL, false), Some(wish));
        }
    }

    #[test]
    fn the_right_buttons_menu_offers_only_what_the_source_offers() {
        use Effect::{Copy, Link, Move};
        assert_eq!(menu_effects(Offered::ALL, false), [Move, Copy, Link]);
        assert_eq!(menu_effects(Offered::ALL, true), [Move]);
        let copy_only = Offered { copy: true, ..Offered::default() };
        assert_eq!(menu_effects(copy_only, false), [Copy]);
        assert!(menu_effects(copy_only, true).is_empty(), "the Recycle Bin offers nothing for a copy-only source");
        assert_eq!(menu_effects(Offered { copy: true, link: true, moves: false }, false), [Copy, Link]);
    }

    /// The review of 2026-12-09, finding 1: a program file out of a source that offers only a move
    /// and a copy (7-Zip) in the 95 or 98 look, whose default there is a shortcut, dropped nothing;
    /// now the look's default falls back to what is offered (a copy, else a move). Every look and
    /// every offered set, for a program and an ordinary file, on the same drive and another.
    #[test]
    fn the_looks_default_falls_back_to_what_the_source_offers() {
        use Effect::{Copy, Link, Move};
        let offer = |bits: u8| Offered { moves: bits & 1 != 0, copy: bits & 2 != 0, link: bits & 4 != 0 };
        let none = Keys::default();
        // A program in 95 and 98 (the default a shortcut), by offered set M, C, MC, L, ML, CL, MCL.
        #[rustfmt::skip]
        let program_9x: [(u8, Option<Effect>); 8] = [
            (0, None), (1, Some(Move)), (2, Some(Copy)), (3, Some(Copy)),
            (4, Some(Link)), (5, Some(Link)), (6, Some(Link)), (7, Some(Link)),
        ];
        for era in [Era::Win95, Era::Win98] {
            for same_drive in [true, false] {
                for (bits, want) in program_9x {
                    assert_eq!(folder_effect(era, none, same_drive, true, offer(bits)), want, "{era:?} a program, offered {bits}");
                }
            }
        }
        // 2000 moved a program like any file; an ordinary file in every look: the same drive's
        // default a move, another drive's a copy, falling back to a copy, else a move; never a
        // shortcut that was not wished for.
        #[rustfmt::skip]
        let same: [(u8, Option<Effect>); 8] = [
            (0, None), (1, Some(Move)), (2, Some(Copy)), (3, Some(Move)),
            (4, None), (5, Some(Move)), (6, Some(Copy)), (7, Some(Move)),
        ];
        #[rustfmt::skip]
        let other: [(u8, Option<Effect>); 8] = [
            (0, None), (1, Some(Move)), (2, Some(Copy)), (3, Some(Copy)),
            (4, None), (5, Some(Move)), (6, Some(Copy)), (7, Some(Copy)),
        ];
        for era in Era::ALL {
            for (bits, want) in same {
                assert_eq!(folder_effect(era, none, true, false, offer(bits)), want, "{era:?} a file, same drive, offered {bits}");
                if era == Era::Win2000 {
                    assert_eq!(folder_effect(era, none, true, true, offer(bits)), want, "2000 a program, same drive, offered {bits}");
                }
            }
            for (bits, want) in other {
                assert_eq!(folder_effect(era, none, false, false, offer(bits)), want, "{era:?} a file, another drive, offered {bits}");
                if era == Era::Win2000 {
                    assert_eq!(folder_effect(era, none, false, true, offer(bits)), want, "2000 a program, another drive, offered {bits}");
                }
            }
            // A shortcut asked for by Ctrl+Shift is never something else; a copy or move asked
            // for by a key falls back as `narrow` always did.
            let link_keys = Keys { ctrl: true, shift: true };
            assert_eq!(folder_effect(era, link_keys, true, true, offer(3)), None);
            assert_eq!(folder_effect(era, link_keys, true, false, offer(7)), Some(Link));
            assert_eq!(folder_effect(era, Keys { ctrl: true, shift: false }, true, false, offer(1)), Some(Move));
            assert_eq!(folder_effect(era, Keys { ctrl: false, shift: true }, true, false, offer(2)), Some(Copy));
            // Whatever is done is offered.
            for bits in 0..8 {
                for keys in [none, link_keys, Keys { ctrl: true, shift: false }, Keys { ctrl: false, shift: true }] {
                    for (same_drive, programs) in [(true, true), (true, false), (false, true), (false, false)] {
                        let done = folder_effect(era, keys, same_drive, programs, offer(bits));
                        assert!(done.is_none_or(|e| offer(bits).has(e)));
                        let wish = effect(era, keys, same_drive, programs);
                        let keyed_link = wish == Link && keys.ctrl && keys.shift;
                        let refused = bits == 0 || (bits == 4 && wish != Link) || (keyed_link && bits & 4 == 0);
                        assert_eq!(done.is_none(), refused, "{era:?} {keys:?} offered {bits}");
                    }
                }
            }
        }
        // The whole decision, with the checks made on the effect chosen: a program out of 7-Zip's
        // temporary folder (move and copy offered) into a folder: a copy in 98, a move in 2000; a
        // folder into itself or below itself refused; the fallback's move into the folder the
        // files already lie in refused, its copy there allowed.
        let mc = offer(3);
        let exe = vec!["C:\\Temp\\7zE0123ABCD\\Bevel95 test tool.exe".to_string()];
        assert_eq!(folder_drop(Era::Win98, none, &exe, "C:\\Bevel95 test", mc), Some(Copy));
        assert_eq!(folder_drop(Era::Win95, none, &exe, "D:\\Bevel95 test", mc), Some(Copy));
        assert_eq!(folder_drop(Era::Win2000, none, &exe, "C:\\Bevel95 test", mc), Some(Move));
        assert_eq!(folder_drop(Era::Win98, none, &exe, "C:\\Temp\\7zE0123ABCD", mc), None, "a fallback never copies beside it");
        assert_eq!(folder_drop(Era::Win98, none, &exe, "C:\\Temp\\7zE0123ABCD", offer(1)), None, "a move to where it is");
        let folder = vec!["C:\\Bevel95 test\\A".to_string()];
        assert_eq!(folder_drop(Era::Win98, none, &folder, "C:\\Bevel95 test\\A", mc), None);
        assert_eq!(folder_drop(Era::Win98, none, &folder, "C:\\Bevel95 test\\A\\B", mc), None);
        assert_eq!(folder_drop(Era::Win98, none, &[], "C:\\Bevel95 test", mc), None);
    }

    /// The review of 82544f6, finding 1: a copy-only source dropped on the folder its files already
    /// lie in made a "- Copy" duplicate through the fallback; now nothing, in every look, as before.
    /// Ctrl's own copy still makes one; another folder still gets the fallback's copy.
    #[test]
    fn a_fallback_never_copies_into_the_folder_the_files_lie_in() {
        use Effect::{Copy, Move};
        let copy_only = Offered { copy: true, ..Offered::default() };
        let file = vec!["C:\\Bevel95 test\\a.txt".to_string()];
        let exe = vec!["C:\\Bevel95 test\\tool.exe".to_string()];
        let ctrl = Keys { ctrl: true, shift: false };
        let shift = Keys { ctrl: false, shift: true };
        for era in Era::ALL {
            for sources in [&file, &exe] {
                assert_eq!(folder_drop(era, Keys::default(), sources, "C:\\Bevel95 test", copy_only), None, "{era:?} {sources:?}: its own folder");
                assert_eq!(folder_drop(era, shift, sources, "C:\\Bevel95 test", copy_only), None, "{era:?}: Shift's move falls back to nothing there");
                assert_eq!(folder_drop(era, ctrl, sources, "C:\\Bevel95 test", copy_only), Some(Copy), "{era:?}: Ctrl's copy, as Windows");
                assert_eq!(folder_drop(era, Keys::default(), sources, "C:\\Elsewhere", copy_only), Some(Copy), "{era:?}: another folder");
            }
            assert_eq!(folder_drop(era, Keys::default(), &file, "C:\\Bevel95 test", Offered::ALL), None, "{era:?}: all offered, as always");
            assert_eq!(folder_drop(era, Keys::default(), &file, "D:\\Elsewhere", Offered { moves: true, ..Offered::default() }), Some(Move));
        }
    }

    /// The review of 2026-12-09, findings 2 and 7: Undo never puts an item back into a temporary
    /// folder: a move out of one, or a delete from one; renames and copies are not concerned.
    #[test]
    fn undo_knows_a_step_that_would_go_back_into_a_temporary_folder() {
        let temp = |p: &str| p.to_lowercase().starts_with("c:\\temp\\");
        let mv = |was: &str| Moved { now: "C:\\Bevel95 test\\a.txt".into(), was: was.into(), proof: None, identity: None };
        assert!(back_into_temp(&Step::Move(vec![mv("C:\\Temp\\7zE0123ABCD\\a.txt")]), temp));
        assert!(back_into_temp(&Step::Move(vec![mv("C:\\Other\\a.txt"), mv("C:\\TEMP\\x\\b.txt")]), temp), "one of several");
        assert!(!back_into_temp(&Step::Move(vec![mv("C:\\Other\\a.txt")]), temp));
        assert!(back_into_temp(&Step::Delete(vec!["C:\\Temp\\a.txt".into()], 0, 0), temp));
        assert!(!back_into_temp(&Step::Delete(vec!["C:\\Other\\a.txt".into()], 0, 0), temp));
        assert!(!back_into_temp(&Step::Rename(mv("C:\\Temp\\b.txt")), temp));
        // Split: a mixed Move into its two parts; a Delete from a temporary folder whole; others whole.
        let mixed = Step::Move(vec![mv("C:\\Other\\a.txt"), mv("C:\\Temp\\b.txt"), mv("C:\\Other\\c.txt")]);
        assert_eq!(
            split_by_temp(&mixed, temp),
            (Some(Step::Move(vec![mv("C:\\Other\\a.txt"), mv("C:\\Other\\c.txt")])), Some(Step::Move(vec![mv("C:\\Temp\\b.txt")])))
        );
        assert_eq!(split_by_temp(&Step::Move(vec![mv("C:\\Other\\a.txt")]), temp), (Some(Step::Move(vec![mv("C:\\Other\\a.txt")])), None));
        let del = Step::Delete(vec!["C:\\Other\\a.txt".into(), "C:\\Temp\\b.txt".into()], 0, 0);
        assert_eq!(split_by_temp(&del, temp), (None, Some(del.clone())));
        let ren = Step::Rename(mv("C:\\Temp\\b.txt"));
        assert_eq!(split_by_temp(&ren, temp), (Some(ren.clone()), None));
        let one = Step::Move(vec![mv("C:\\Temp\\a.txt")]);
        let two = Step::Move(vec![mv("C:\\Temp\\a.txt"), mv("C:\\Temp\\b.txt")]);
        assert_eq!(undo_from_temp(Era::Win2000, &one, false).0, "Error Moving File or Folder");
        assert_eq!(
            undo_from_temp(Era::Win98, &one, false),
            ("Error Moving File".to_string(), "This item came from a temporary folder that the other program has removed or will remove, so it cannot be moved back. Delete it here if you do not want it.".to_string())
        );
        let (_, several) = undo_from_temp(Era::Win98, &two, true);
        assert!(several.starts_with("The other items were moved back. These 2 items came") && several.ends_with("Delete them here if you do not want them."));
        let (_, bin) = undo_from_temp(Era::Win95, &Step::Delete(vec!["C:\\Temp\\a.txt".into(), "C:\\Temp\\b.txt".into()], 0, 0), false);
        assert!(bin.contains("They are in the Recycle Bin: restore them from there") && !bin.contains("moved back") && !bin.contains("Delete"));
        let (_, bin1) = undo_from_temp(Era::Win95, &Step::Delete(vec!["C:\\Temp\\a.txt".into()], 0, 0), false);
        assert!(bin1.contains("It is in the Recycle Bin: restore it from there"));
    }

    #[test]
    fn a_left_drag_moves_within_a_drive_and_copies_to_another() {
        for era in Era::ALL {
            assert_eq!(default_effect(era, true, false), Effect::Move);
            assert_eq!(default_effect(era, false, false), Effect::Copy);
        }
        assert_eq!(default_effect(Era::Win95, true, true), Effect::Link, "95 made a shortcut of a program");
        assert_eq!(default_effect(Era::Win98, false, true), Effect::Link);
        assert_eq!(default_effect(Era::Win2000, true, true), Effect::Move, "2000 moved it");
    }

    #[test]
    fn keys_choose_the_same_way_in_every_look() {
        let k = |ctrl, shift| Keys { ctrl, shift };
        for era in Era::ALL {
            assert_eq!(effect(era, k(true, false), true, false), Effect::Copy);
            assert_eq!(effect(era, k(false, true), false, false), Effect::Move);
            assert_eq!(effect(era, k(true, true), true, false), Effect::Link);
            assert_eq!(effect(era, k(false, false), true, false), Effect::Move);
            assert_eq!(effect(era, k(true, false), true, true), Effect::Copy, "a key wins over the program rule");
        }
    }

    #[test]
    fn drives_and_folders() {
        assert_eq!(drive_of("C:\\Users\\x\\a.txt"), "c:");
        assert_eq!(drive_of("c:\\"), "c:");
        assert_eq!(drive_of("\\\\Server\\Share\\a\\b"), "\\\\server\\share");
        assert!(is_program("C:\\t\\Note.EXE"));
        assert!(!is_program("C:\\t\\exe.txt"));
        let src = vec!["C:\\t\\A".to_string()];
        assert!(into_itself(&src, "c:\\t\\a"));
        assert!(into_itself(&src, "C:\\t\\A\\Sub"));
        assert!(!into_itself(&src, "C:\\t\\AB"));
        assert!(all_in(&["C:\\t\\a.txt".into(), "C:\\t\\B".into()], "c:\\T\\"));
        assert!(!all_in(&["C:\\t\\a.txt".into(), "C:\\u\\b.txt".into()], "C:\\t"));
        assert!(all_in(&["C:\\a.txt".into()], "C:\\"));
    }

    #[test]
    fn the_right_drag_menu_in_each_look() {
        let all = [Effect::Move, Effect::Copy, Effect::Link];
        let labels = |m: &Menu| m.entries.iter().map(|e| e.label.clone()).collect::<Vec<_>>();
        let (m, does) = drop_menu(Era::Win98, Effect::Move, &all);
        assert_eq!(labels(&m), ["&Move Here", "&Copy Here", "Create &Shortcut(s) Here", "", "Cancel"]);
        assert!(m.entries[0].bold && !m.entries[1].bold);
        assert_eq!(does, [Some(Effect::Move), Some(Effect::Copy), Some(Effect::Link), None, None]);
        let (m, does) = drop_menu(Era::Win2000, Effect::Copy, &all);
        assert_eq!(labels(&m)[..2], ["&Copy Here", "&Move Here"]);
        assert!(m.entries[0].bold);
        assert_eq!(does[1], Some(Effect::Move));
        let (m, _) = drop_menu(Era::Win95, Effect::Move, &[Effect::Move]);
        assert_eq!(labels(&m), ["&Move Here", "", "Cancel"]);
    }

    #[test]
    fn undo_words_and_the_list() {
        let mv = Step::moved_unproven(vec![("C:\\B\\a3.txt".into(), "C:\\A\\a3.txt".into())]);
        assert_eq!(mv.label(Era::Win98), "&Undo Move");
        assert_eq!(mv.label(Era::Win2000), "&Undo Move\tCtrl+Z");
        assert_eq!(mv.help(), "Undo Move of 'a3.txt'");
        let rn = Step::renamed_unproven("C:\\A\\r2".into(), "C:\\A\\a2".into());
        assert_eq!(rn.help(), "Undo Rename of 'a2' to 'r2'");
        let made = |p: &str| Made { path: p.into(), proof: Proof { folder: p.ends_with('b'), items: 3, bytes: 40, newest: 7, digest: 0 } };
        let cp = Step::Copy(vec![made("D:\\a"), made("D:\\b")]);
        assert_eq!(cp.help(), "Undo Copy of 2 items");
        let del = Step::Delete(vec!["C:\\A\\x.txt".into()], 1_800_000_000, 1_800_000_003);
        let mut list = UndoList::default();
        for s in [mv.clone(), rn.clone(), cp.clone(), del.clone()] {
            list.push(s);
        }
        assert_eq!(UndoList::parse(&list.to_text()), list, "undo.txt reads back");
        assert_eq!(list.pop(), Some(del));
        assert_eq!(list.last(), Some(&cp));
        for _ in 0..20 {
            list.push(mv.clone());
        }
        assert_eq!(list.steps.len(), DEPTH);
        assert_eq!(UndoList::parse("bevel95 undo 2\nrubbish\nmove\tonly-one\n").steps, Vec::new());
        // The older format (no header, copies without proof) is dropped without an error.
        assert_eq!(UndoList::parse("copy\tC:\\t\\a - Copy.txt\nmove\tC:\\B\\a\tC:\\A\\a\n").steps, Vec::new());
    }

    /// Moves and renames carry a proof of what was left there (an outside audit of 2026-12-03):
    /// Undo takes the item back only while it is still like that, never a replacement put there by
    /// another program. A list of format 2 (no proofs) still loads: its moves and renames keep their
    /// place on the list and cannot be proven, so Undo refuses them.
    #[test]
    fn moves_and_renames_carry_their_proof() {
        let file = Proof { folder: false, items: 1, bytes: 12, newest: 1_800_000_000_000, digest: 0 };
        let folder = Proof { folder: true, items: 3, bytes: 40, newest: 7, digest: 0 };
        let no_id = |_: &str| None;
        let rn = Step::Rename(Moved { now: "C:\\t\\b.txt".into(), was: "C:\\t\\a.txt".into(), proof: Some(file), identity: None });
        let mv = Step::Move(vec![
            Moved { now: "D:\\d\\F".into(), was: "C:\\t\\F".into(), proof: Some(folder), identity: None },
            Moved { now: "D:\\d\\a.txt".into(), was: "C:\\t\\a.txt".into(), proof: None, identity: None },
        ]);
        let list = UndoList { steps: vec![rn.clone(), mv.clone()] };
        let text = list.to_text();
        assert!(text.starts_with("bevel95 undo 5\n"), "{text}");
        assert!(text.contains("rename\tC:\\t\\b.txt\tC:\\t\\a.txt\tfile\t1\t12\t1800000000000\t0\tnone\n"), "{text}");
        assert!(text.contains("\tnone\t0\t0\t0\t0\tnone"), "{text}");
        assert_eq!(UndoList::parse(&text), list, "read back with the proofs");
        // As it was: undone. Another file put in its place (another size or time): refused.
        assert!(rn.items_unchanged(|_| Some(file), no_id));
        assert!(!rn.items_unchanged(|_| Some(Proof { bytes: 13, ..file }), no_id), "a replacement of another size");
        assert!(!rn.items_unchanged(|_| Some(Proof { newest: file.newest + 1, ..file }), no_id), "a replacement of another time");
        assert!(!rn.items_unchanged(|_| None, no_id), "gone or unreadable");
        // A move with one item without a proof: never wholly proven.
        assert!(!mv.items_unchanged(|p| if p.ends_with('F') { Some(folder) } else { Some(file) }, no_id));
        // Format 2: moves and renames load without proofs, in their place.
        let old = UndoList::parse("bevel95 undo 2\nrename\tC:\\t\\b\tC:\\t\\a\nmove\tC:\\B\\a\tC:\\A\\a\ncopy\tC:\\t\\a - Copy.txt\tfile\t1\t5\t9\n");
        assert_eq!(old.steps.len(), 3);
        assert_eq!(old.steps[0], Step::renamed_unproven("C:\\t\\b".into(), "C:\\t\\a".into()));
        assert_eq!(old.steps[1], Step::moved_unproven(vec![("C:\\B\\a".into(), "C:\\A\\a".into())]));
        assert!(!old.steps[0].items_unchanged(|_| Some(file), no_id) && !old.steps[1].items_unchanged(|_| Some(file), no_id), "refused: no proof");
        assert!(old.steps[2].items_unchanged(|_| None, no_id), "a copy has its own check");
        // A format-3 rename of two fields only is not one.
        assert_eq!(UndoList::parse("bevel95 undo 3\nrename\tC:\\t\\b\tC:\\t\\a\n").steps, Vec::new());
    }

    /// The same day's second step: where the volume gives stable identities the item's is kept, and
    /// Undo takes back the same item whatever its size and time (renamed, then edited and saved);
    /// another item put in its place (another identity) is refused although its size and time fit.
    /// A format-3 list still loads: its steps have no identity and are proven by size and time.
    #[test]
    fn moves_and_renames_carry_their_identity() {
        let file = Proof { folder: false, items: 1, bytes: 12, newest: 1_800_000_000_000, digest: 0 };
        let id = Identity { volume: 0x1234_ABCD, file: 0x00FF_0000_0000_0000_0000_0000_0000_0042 };
        let rn = Step::Rename(Moved { now: "C:\\t\\b.txt".into(), was: "C:\\t\\a.txt".into(), proof: Some(file), identity: Some(id) });
        let list = UndoList { steps: vec![rn.clone()] };
        let text = list.to_text();
        assert!(text.contains("\t000000001234abcd:00ff0000000000000000000000000042\n"), "{text}");
        assert_eq!(UndoList::parse(&text), list, "read back with the identity");
        let edited = Proof { bytes: 40, newest: file.newest + 9, ..file };
        assert!(rn.items_unchanged(|_| Some(edited), |_| Some(id)), "edited since: the same file");
        assert!(!rn.items_unchanged(|_| Some(file), |_| Some(Identity { file: 7, ..id })), "another file of the same size and time");
        assert!(!rn.items_unchanged(|_| Some(file), |_| None), "gone, or its identity cannot be read");
        // Format 3: no identity, the proof decides.
        let three = UndoList::parse("bevel95 undo 3\nrename\tC:\\t\\b.txt\tC:\\t\\a.txt\tfile\t1\t12\t1800000000000\n");
        assert_eq!(three.steps, vec![Step::Rename(Moved { now: "C:\\t\\b.txt".into(), was: "C:\\t\\a.txt".into(), proof: Some(file), identity: None })]);
        assert!(three.steps[0].items_unchanged(|_| Some(file), |_| Some(id)));
        assert!(!three.steps[0].items_unchanged(|_| Some(edited), |_| Some(id)), "format 3: an edited file is refused, as before");
        // A malformed identity makes the line not one.
        assert_eq!(UndoList::parse("bevel95 undo 4\nrename\tC:\\t\\b\tC:\\t\\a\tfile\t1\t1\t1\tzz:1\n").steps, Vec::new());
    }

    /// A folder `C:\t` holding `a.txt` and the folder `F`; `D:\d` holding `F` (another `F`).
    fn on_disk(p: &str) -> bool {
        ["c:\\t\\a.txt", "c:\\t\\f", "d:\\d\\f", "d:\\d\\b.txt"].contains(&p.to_lowercase().as_str())
    }

    #[test]
    fn a_copy_into_its_own_folder_gets_a_name_chosen_before() {
        assert_eq!(copy_name("a.txt", false, |_| false), "a - Copy.txt");
        assert_eq!(copy_name("a.txt", false, |n| n == "a - Copy.txt"), "a - Copy (2).txt");
        assert_eq!(copy_name("arc.tar.gz", false, |_| false), "arc.tar - Copy.gz");
        assert_eq!(copy_name("v1.2", true, |_| false), "v1.2 - Copy", "a folder's dot is no extension");
        assert_eq!(copy_name("noext", false, |_| false), "noext - Copy");
        let own = |p: &str| p.to_lowercase().starts_with("c:\\t\\");
        let srcs = vec!["C:\\t\\a.txt".to_string(), "C:\\t\\a.txt".to_string()];
        let p = plan(&srcs, "C:\\t", true, own, |_| false, on_disk);
        assert_eq!(p[0].to, "C:\\t\\a - Copy.txt");
        assert_eq!(p[1].to, "C:\\t\\a - Copy (2).txt", "two copies in one operation get two names");
        assert!(p.iter().all(|i| i.free));
    }

    #[test]
    fn a_file_that_appears_during_a_copy_is_not_in_the_step() {
        let srcs = vec!["C:\\t\\a.txt".to_string()];
        let p = plan(&srcs, "D:\\d", true, |_| false, |_| false, on_disk);
        assert_eq!(p, [Planned { from: "C:\\t\\a.txt".into(), to: "D:\\d\\a.txt".into(), free: true }]);
        let file = Proof { folder: false, items: 1, bytes: 5, newest: 9, digest: 0 };
        // After the copy: a.txt is there, and so is b.txt (a download meanwhile).
        let after = |q: &str| ["c:\\t\\a.txt", "d:\\d\\a.txt", "d:\\d\\b.txt"].contains(&q.to_lowercase().as_str()).then_some(file);
        let made = copied(&p, after);
        assert_eq!(made, [Made { path: "D:\\d\\a.txt".into(), proof: file }], "only the planned copy, never b.txt");
        // A file that took the planned free name meanwhile is not like the source: not recorded.
        let other = |q: &str| match q.to_lowercase().as_str() {
            "c:\\t\\a.txt" => Some(file),
            "d:\\d\\a.txt" => Some(Proof { bytes: 77, ..file }),
            _ => None,
        };
        assert!(copied(&p, other).is_empty());
    }

    #[test]
    fn a_merged_folder_and_a_replaced_file_are_not_in_the_step() {
        // C:\t\F onto D:\d, which holds an F: merged. a.txt onto a D:\d that holds a.txt: replaced.
        let srcs = vec!["C:\\t\\F".to_string()];
        let p = plan(&srcs, "D:\\d", false, |_| false, |_| true, on_disk);
        assert!(!p[0].free);
        // After the move: D:\d\F is there, C:\t\F is gone.
        let after = |q: &str| q.eq_ignore_ascii_case("D:\\d\\F");
        assert!(moved(&p, after).is_empty(), "a merged folder is not carried back");
        let srcs = vec!["C:\\t\\b.txt".to_string()];
        let p = plan(&srcs, "D:\\d", true, |_| false, |_| false, on_disk);
        let file = Proof { folder: false, items: 1, bytes: 5, newest: 9, digest: 0 };
        assert!(copied(&p, |_| Some(file)).is_empty(), "a replaced file is not recorded");
        // A free one is: moved there, gone from where it was.
        let srcs = vec!["C:\\t\\a.txt".to_string()];
        let p = plan(&srcs, "D:\\d", false, |_| false, |_| false, on_disk);
        assert_eq!(moved(&p, |q| q.eq_ignore_ascii_case("D:\\d\\a.txt")), [("D:\\d\\a.txt".into(), "C:\\t\\a.txt".into())]);
        // Two items of one name from two folders: the second would merge into the first.
        let srcs = vec!["C:\\t\\x".to_string(), "C:\\u\\x".to_string()];
        let p = plan(&srcs, "D:\\d", false, |_| false, |_| true, |_| false);
        assert!(p[0].free && !p[1].free);
    }

    #[test]
    fn a_step_of_which_nothing_is_recorded_empties_the_list() {
        let mut list = UndoList::default();
        list.record(Some(Step::renamed_unproven("C:\\b".into(), "C:\\a".into())));
        assert_eq!(list.steps.len(), 1);
        list.record(None);
        assert_eq!(list.last(), None, "Undo does not reach past an operation it cannot take back");
    }

    #[test]
    fn an_operation_that_provably_did_nothing_leaves_the_list_alone() {
        let older = Step::renamed_unproven("C:\\t\\b".into(), "C:\\t\\a".into());
        let list = || UndoList { steps: vec![older.clone()] };
        let srcs = vec!["C:\\t\\a.txt".to_string(), "C:\\t\\F".to_string()];
        let planned = plan(&srcs, "D:\\e", false, |_| false, |_| false, on_disk);
        assert!(planned.iter().all(|p| p.free));
        let here = |p: &str| on_disk(p);
        let free = |p: &str| !on_disk(p);
        // Cancelled before anything happened: the places still free, the sources still there.
        let r = recorded(&planned, None, free, here);
        assert_eq!(r, Recorded::Nothing);
        let mut l = list();
        l.leave(r);
        assert_eq!(l, list(), "the older step stays");
        // One place taken now (something was made there, or appeared): emptied.
        let r = recorded(&planned, None, |p: &str| !p.eq_ignore_ascii_case("D:\\e\\F"), here);
        assert_eq!(r, Recorded::Unproven);
        let mut l = list();
        l.leave(r);
        assert!(l.steps.is_empty());
        // A source gone (something went): emptied.
        assert_eq!(recorded(&planned, None, free, |p: &str| !p.eq_ignore_ascii_case("C:\\t\\a.txt")), Recorded::Unproven);
        // A place that was taken before (a merge or a replacement Windows asked about): emptied,
        // even if it looks untouched.
        let taken = plan(&["C:\\t\\a.txt".to_string()], "C:\\t", false, |_| false, |_| false, on_disk);
        assert!(!taken[0].free);
        assert_eq!(recorded(&taken, None, |_| true, |_| true), Recorded::Unproven);
        // Nothing planned at all: in doubt, emptied.
        assert_eq!(recorded(&[], None, |_| true, |_| true), Recorded::Unproven);
        // A step: recorded as before.
        let mv = Step::moved_unproven(vec![("D:\\e\\a.txt".into(), "C:\\t\\a.txt".into())]);
        let mut l = list();
        l.leave(recorded(&planned, Some(mv.clone()), free, here));
        assert_eq!(l.steps, [older.clone(), mv]);
    }

    /// An outside review of 2026-12-12, finding 13: a copied folder whose count, total size and
    /// newest time are as they were but one item in it changed (its own time) is left by Undo Copy;
    /// a folder recorded without a digest (an older `undo.txt`) is left too, never taken; the digest
    /// does not depend on the order the items are read in; and it is kept through `undo.txt`.
    #[test]
    fn a_folder_with_one_item_changed_is_left_by_undo_copy() {
        let shares = |second: u64| [entry_digest("future.txt", false, 5, 9_000), entry_digest("second.txt", false, 7, second)];
        let as_made = digest_of(shares(100).into_iter());
        assert_eq!(digest_of(shares(100).into_iter().rev()), as_made, "the order does not count");
        let edited = digest_of(shares(200).into_iter());
        assert_ne!(edited, as_made, "one item's time changed");
        let proof = Proof { folder: true, items: 2, bytes: 12, newest: 9_000, digest: as_made };
        let made = vec![Made { path: "D:\\d\\F".into(), proof }, Made { path: "D:\\d\\Old".into(), proof: Proof { digest: 0, ..proof } }];
        let now = |p: &str| match p {
            "D:\\d\\F" => Some(Proof { digest: edited, ..proof }),
            _ => Some(Proof { digest: as_made, ..proof }),
        };
        let (take, left) = undo_copy(&made, now);
        assert!(take.is_empty());
        assert_eq!(left, [Left { path: "D:\\d\\F".into(), unproven: false }, Left { path: "D:\\d\\Old".into(), unproven: true }]);
        assert_eq!(undo_copy(&made[..1], |_| Some(proof)).0, made[..1], "unchanged: taken");
        let list = UndoList { steps: vec![Step::Copy(made.clone())] };
        assert_eq!(UndoList::parse(&list.to_text()), list, "the digest is kept in undo.txt");
        let old = "bevel95 undo 4\ncopy\tD:\\d\\F\tfolder\t2\t12\t9000\n";
        let Some(Step::Copy(read)) = UndoList::parse(old).steps.pop() else { panic!("a format-4 copy still loads") };
        assert_eq!(read[0].proof.digest, 0);
        let older = vec![Left { path: "D:\\d\\F".into(), unproven: true }];
        assert_eq!(undo_copy(&read, |_| Some(proof)), (vec![], older.clone()), "an older record of a folder: left");
        // Its words say why (a review of round 1 of the repairs after an outside review of 2026-12-12).
        assert!(copies_left(Era::Win98, &older).1.contains("earlier version of Bevel95"));
    }

    /// A review of round 1 of the repairs after an outside review of 2026-12-12: a folder's move or
    /// rename recorded before format 5 (no digest) is still taken back when its proof is as it was
    /// (compared without the digest, as then); a changed one is still refused.
    #[test]
    fn an_older_folder_move_is_compared_without_the_digest() {
        let was = Proof { folder: true, items: 3, bytes: 40, newest: 7, digest: 0 };
        let m = Moved { now: "D:\\b\\F".into(), was: "D:\\a\\F".into(), proof: Some(was), identity: None };
        let now = |digest| move |_: &str| Some(Proof { digest, ..was });
        assert!(m.still_there(now(12345), |_| None), "the same folder, read today with a digest");
        assert!(!m.still_there(|_| Some(Proof { items: 4, digest: 9, ..was }), |_| None), "another item in it");
        // A format-5 proof keeps its digest's say.
        let five = Moved { proof: Some(Proof { digest: 11, ..was }), ..m.clone() };
        assert!(!five.still_there(now(12345), |_| None));
        assert!(five.still_there(now(11), |_| None));
        let list = UndoList::parse("bevel95 undo 4\nmove\tD:\\b\\F\tD:\\a\\F\tfolder\t3\t40\t7\tnone\n");
        assert_eq!(list.steps, [Step::Move(vec![m])], "a format-4 move loads with digest 0");
    }

    #[test]
    fn a_changed_copy_is_left_by_undo_copy() {
        let proof = Proof { folder: true, items: 4, bytes: 100, newest: 50, digest: 7 };
        let made = vec![
            Made { path: "D:\\d\\F".into(), proof },
            Made { path: "D:\\d\\G".into(), proof },
            Made { path: "D:\\d\\H".into(), proof },
        ];
        let now = |p: &str| match p {
            "D:\\d\\F" => Some(proof),
            "D:\\d\\G" => Some(Proof { items: 5, newest: 60, ..proof }),
            _ => None,
        };
        let (take, left) = undo_copy(&made, now);
        assert_eq!(take, [made[0].clone()]);
        assert_eq!(left, [Left { path: "D:\\d\\G".into(), unproven: false }]);
        let (title, text) = copies_left(Era::Win98, &left);
        assert_eq!(title, "Error Deleting File");
        assert_eq!(text, "Cannot delete file:  'G' was changed after it was copied, so Undo left it.");
    }

    /// Undo Delete that left ambiguous items in the Recycle Bin says how many, in the look's title
    /// (a review of round 1 of the repairs after an outside review of 2026-12-12; the words are
    /// PROVISIONAL).
    #[test]
    fn undo_delete_says_how_many_stayed_in_the_recycle_bin() {
        let (title, one) = undo_left_in_bin(Era::Win98, 1);
        assert_eq!(title, "Error Moving File");
        assert!(one.contains("1 item stayed in the Recycle Bin") && one.contains("Open the Recycle Bin"));
        let (title, three) = undo_left_in_bin(Era::Win2000, 3);
        assert_eq!(title, "Error Moving File or Folder");
        assert!(three.starts_with("Cannot move 3 files: they stayed"));
    }

    #[test]
    fn an_undo_that_cannot_be_done_says_so() {
        let rn = Step::renamed_unproven("a".into(), "b".into());
        assert_eq!(undo_failed(Era::Win98, &rn), ("Error Renaming File".into(), "Cannot rename file:  File system error (1026).".into()));
        assert_eq!(undo_failed(Era::Win2000, &rn).0, "Error Renaming File or Folder");
    }

    #[test]
    fn pointers_have_their_marks_where_measured() {
        // The box's top left corner: (+11, +18) in 95 and 98, (+11, +11) in 2000.
        assert_eq!(pointer(Era::Win98, Some(Effect::Copy)).pixel(11, 18), 0xFF80_8080);
        assert_eq!(pointer(Era::Win2000, Some(Effect::Copy)).pixel(11, 11), 0xFF80_8080);
        assert_eq!(pointer(Era::Win95, Some(Effect::Link)).pixel(16, 21), 0xFF00_0000);
        assert_eq!(pointer(Era::Win98, Some(Effect::Move)).pixel(0, 0), 0xFF00_0000);
        assert_eq!(pointer(Era::Win98, Some(Effect::Move)).pixel(13, 0), 0);
        assert_eq!(pointer(Era::Win2000, None).size(), (20, 20));
    }
}
