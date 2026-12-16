//! Classic Sticky Notes, recreated natively as pure logic (Bevel Frutivia).
//!
//! The model is the one people know from the classic desktop sticky notes: a
//! collection of small coloured paper notes, each with its own text, position,
//! size and font size, in the six classic colours. This is a clean-room
//! reimplementation of that idea written from its documented behaviour; no
//! Microsoft code, binaries or artwork are used, and nothing here downloads or
//! embeds a redistributed original.
//!
//! The core owns the notes and their text format. It never touches the disk:
//! the host reads its own state file, hands the text to [`Notes::parse`], and
//! writes back whatever [`Notes::serialize`] returns. Painting a note (paper,
//! header strip, the `+` and `×` buttons, drag/resize) is the form's job; it
//! reads the accessors here and feeds edits back through the collection.
//!
//! The text format is deliberately forgiving, because a notes file the person
//! cannot recover is worse than a note in the wrong place: unknown lines,
//! comments, blank lines, CRLF endings and a byte-order mark are all skipped,
//! a malformed note line falls back to defaults field by field instead of
//! dropping the note, and duplicate ids are renumbered rather than merged.
//! [`Notes::parse`] reports how many lines it skipped so a host can warn.

/// Default note width in pixels, the classic near-square sticky.
pub const DEFAULT_WIDTH: i32 = 220;
/// Default note height in pixels.
pub const DEFAULT_HEIGHT: i32 = 220;
/// Smallest width a resize may leave a note at.
pub const MIN_WIDTH: i32 = 120;
/// Smallest height a resize may leave a note at.
pub const MIN_HEIGHT: i32 = 80;
/// Largest width a note may claim, so a corrupt file cannot make a giant.
pub const MAX_WIDTH: i32 = 1600;
/// Largest height a note may claim.
pub const MAX_HEIGHT: i32 = 1200;
/// Default font size in points.
pub const DEFAULT_FONT_SIZE: u8 = 14;
/// Smallest font size a note accepts.
pub const MIN_FONT_SIZE: u8 = 8;
/// Largest font size a note accepts.
pub const MAX_FONT_SIZE: u8 = 48;
/// How far each new note steps down-right from the previous one, so a run of
/// new notes cascades instead of stacking exactly on top of each other.
pub const CASCADE_STEP: i32 = 28;
/// Where the first note of an empty collection appears.
pub const FIRST_X: i32 = 40;
/// Where the first note of an empty collection appears.
pub const FIRST_Y: i32 = 40;

/// The six classic paper colours. Yellow is the colour a new note is born
/// with, as in the original.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NoteColor {
    #[default]
    Yellow,
    Blue,
    Green,
    Pink,
    Purple,
    White,
}

impl NoteColor {
    /// Every colour, in the order the classic colour menu lists them.
    pub const ALL: [Self; 6] = [Self::Yellow, Self::Blue, Self::Green, Self::Pink, Self::Purple, Self::White];

    /// The colour's name, as written in the text format and shown in menus.
    pub fn name(self) -> &'static str {
        match self {
            Self::Yellow => "Yellow",
            Self::Blue => "Blue",
            Self::Green => "Green",
            Self::Pink => "Pink",
            Self::Purple => "Purple",
            Self::White => "White",
        }
    }

    /// Paper colour as `(red, green, blue)`. Our own pastel values in the
    /// classic spirit, not sampled from any original artwork.
    pub fn paper_rgb(self) -> (u8, u8, u8) {
        match self {
            Self::Yellow => (255, 242, 171),
            Self::Blue => (199, 232, 255),
            Self::Green => (205, 243, 196),
            Self::Pink => (255, 205, 228),
            Self::Purple => (226, 205, 255),
            Self::White => (250, 250, 248),
        }
    }

    /// The slightly deeper header strip colour, same family as the paper.
    pub fn header_rgb(self) -> (u8, u8, u8) {
        match self {
            Self::Yellow => (245, 222, 110),
            Self::Blue => (150, 205, 245),
            Self::Green => (155, 224, 145),
            Self::Pink => (248, 160, 198),
            Self::Purple => (192, 160, 240),
            Self::White => (225, 225, 220),
        }
    }

    /// The next colour in menu order, wrapping around: what a "change colour"
    /// button that cycles would do.
    pub fn next(self) -> Self {
        let index = Self::ALL.iter().position(|c| *c == self).unwrap_or(0);
        Self::ALL[(index + 1) % Self::ALL.len()]
    }

    /// Parses a colour name tolerantly: any case, surrounding space, and the
    /// Portuguese names too, since the file may have been hand-edited.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_lowercase().as_str() {
            "yellow" | "amarelo" | "amarela" => Some(Self::Yellow),
            "blue" | "azul" => Some(Self::Blue),
            "green" | "verde" => Some(Self::Green),
            "pink" | "rosa" => Some(Self::Pink),
            "purple" | "roxo" | "roxa" | "violeta" => Some(Self::Purple),
            "white" | "branco" | "branca" => Some(Self::White),
            _ => None,
        }
    }
}

/// One sticky note. Geometry is in screen pixels as the host reports them;
/// the core only clamps sizes, never positions, so a note may sit partly
/// off-screen on a multi-monitor desktop exactly as the person left it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// Stable identity within the collection; never reused after a delete.
    pub id: u64,
    /// The note's text, line breaks and all.
    pub text: String,
    /// Paper colour.
    pub color: NoteColor,
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width, clamped to `MIN_WIDTH..=MAX_WIDTH` by every constructor.
    pub width: i32,
    /// Height, clamped to `MIN_HEIGHT..=MAX_HEIGHT` by every constructor.
    pub height: i32,
    /// Font size in points, clamped to `MIN_FONT_SIZE..=MAX_FONT_SIZE`.
    pub font_size: u8,
}

impl Note {
    /// A new empty yellow note at the given position, classic size and font.
    pub fn new(id: u64, x: i32, y: i32) -> Self {
        Self {
            id,
            text: String::new(),
            color: NoteColor::Yellow,
            x,
            y,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            font_size: DEFAULT_FONT_SIZE,
        }
    }

    /// Builds a note from untrusted parts (a parsed file, a host report),
    /// clamping size and font into the accepted ranges.
    #[allow(clippy::too_many_arguments)]
    pub fn from_parts(
        id: u64,
        text: String,
        color: NoteColor,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        font_size: u8,
    ) -> Self {
        let mut note = Self { id, text, color, x, y, width, height, font_size };
        note.clamp();
        note
    }

    /// Pulls width, height and font size back inside their ranges.
    pub fn clamp(&mut self) {
        self.width = self.width.clamp(MIN_WIDTH, MAX_WIDTH);
        self.height = self.height.clamp(MIN_HEIGHT, MAX_HEIGHT);
        self.font_size = self.font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
    }

    /// Moves the note; position itself is never clamped.
    pub fn move_to(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
    }

    /// Resizes the note, clamping to the accepted range.
    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
        self.clamp();
    }

    /// Sets the font size, clamped; returns the size actually kept.
    pub fn set_font_size(&mut self, font_size: u8) -> u8 {
        self.font_size = font_size;
        self.clamp();
        self.font_size
    }

    /// True when the note holds nothing but whitespace: what a host checks
    /// before asking "delete this empty note?" or quietly discarding it.
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// The first non-empty line, trimmed: the title a notes list shows.
    pub fn title(&self) -> &str {
        self.text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("")
    }

    /// Word count of the text, for a status line.
    pub fn word_count(&self) -> usize {
        self.text.split_whitespace().count()
    }

    /// True when the point is inside the note's rectangle.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /// Case-insensitive substring search over the text. An empty query
    /// matches every note, which is what an empty search box should show.
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty() || self.text.to_lowercase().contains(&query)
    }
}

/// What [`Notes::parse`] made of a text: the collection, plus how many lines
/// were skipped as unrecognisable so the host can mention it if it cares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseOutcome {
    /// The recovered notes.
    pub notes: Notes,
    /// Lines that were neither blank, comment, header nor a note.
    pub skipped_lines: usize,
}

/// The collection of notes, in z-order: later notes paint on top of earlier
/// ones, and [`Notes::bring_to_front`] moves a note to the end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    notes: Vec<Note>,
    next_id: u64,
}

impl Notes {
    /// An empty collection; the first note added gets id 1.
    pub fn new() -> Self {
        Self { notes: Vec::new(), next_id: 1 }
    }

    /// How many notes there are.
    pub fn len(&self) -> usize {
        self.notes.len()
    }

    /// True when there are no notes at all.
    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    /// All notes in z-order, back to front.
    pub fn iter(&self) -> impl Iterator<Item = &Note> {
        self.notes.iter()
    }

    /// The id the next added note will receive. Exposed so a host can show
    /// or log it; ids are never reused, even after deletions.
    pub fn next_id(&self) -> u64 {
        self.next_id
    }

    /// Finds a note by id.
    pub fn get(&self, id: u64) -> Option<&Note> {
        self.notes.iter().find(|note| note.id == id)
    }

    /// Finds a note by id, mutably.
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Note> {
        self.notes.iter_mut().find(|note| note.id == id)
    }

    /// Adds a fresh empty yellow note, cascaded down-right from the last one
    /// (or at the classic first spot when the desktop is empty), and returns
    /// its id.
    pub fn add(&mut self) -> u64 {
        let (x, y) = match self.notes.last() {
            Some(last) => (last.x + CASCADE_STEP, last.y + CASCADE_STEP),
            None => (FIRST_X, FIRST_Y),
        };
        self.add_at(x, y)
    }

    /// Adds a fresh empty yellow note at an exact position; returns its id.
    pub fn add_at(&mut self, x: i32, y: i32) -> u64 {
        let id = self.take_id();
        self.notes.push(Note::new(id, x, y));
        id
    }

    /// Adds a note with text and colour at a position; returns its id. This
    /// is the "new note from selection" path.
    pub fn add_with(&mut self, text: impl Into<String>, color: NoteColor, x: i32, y: i32) -> u64 {
        let id = self.take_id();
        let mut note = Note::new(id, x, y);
        note.text = text.into();
        note.color = color;
        self.notes.push(note);
        id
    }

    /// Replaces a note's text. False when the id is unknown.
    pub fn edit_text(&mut self, id: u64, text: impl Into<String>) -> bool {
        match self.get_mut(id) {
            Some(note) => {
                note.text = text.into();
                true
            }
            None => false,
        }
    }

    /// Recolours a note. False when the id is unknown.
    pub fn set_color(&mut self, id: u64, color: NoteColor) -> bool {
        match self.get_mut(id) {
            Some(note) => {
                note.color = color;
                true
            }
            None => false,
        }
    }

    /// Deletes a note and hands it back, so the host can offer undo. The id
    /// is retired: a later note never reuses it.
    pub fn delete(&mut self, id: u64) -> Option<Note> {
        let index = self.notes.iter().position(|note| note.id == id)?;
        Some(self.notes.remove(index))
    }

    /// Duplicates a note (same text, colour, size and font), cascaded from
    /// the original, and returns the copy's id.
    pub fn duplicate(&mut self, id: u64) -> Option<u64> {
        let original = self.get(id)?.clone();
        let new_id = self.take_id();
        let mut copy = original;
        copy.id = new_id;
        copy.x += CASCADE_STEP;
        copy.y += CASCADE_STEP;
        self.notes.push(copy);
        Some(new_id)
    }

    /// Moves a note to the front of the z-order. False when unknown.
    pub fn bring_to_front(&mut self, id: u64) -> bool {
        match self.notes.iter().position(|note| note.id == id) {
            Some(index) => {
                let note = self.notes.remove(index);
                self.notes.push(note);
                true
            }
            None => false,
        }
    }

    /// Drops every whitespace-only note and returns how many went. The
    /// classic app quietly discards an untouched new note on close; a host
    /// may do the same with this, after its own confirmation policy.
    pub fn remove_empty(&mut self) -> usize {
        let before = self.notes.len();
        self.notes.retain(|note| !note.is_empty());
        before - self.notes.len()
    }

    /// Notes whose text matches the query (case-insensitive substring; an
    /// empty query matches all), in z-order.
    pub fn search<'a>(&'a self, query: &str) -> Vec<&'a Note> {
        self.notes.iter().filter(|note| note.matches(query)).collect()
    }

    /// Ids of the notes matching the query, for a host that tracks selection
    /// by id.
    pub fn search_ids(&self, query: &str) -> Vec<u64> {
        self.search(query).iter().map(|note| note.id).collect()
    }

    fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1).max(1);
        id
    }

    /// Serializes the collection to the module's own text format:
    ///
    /// ```text
    /// bevel-sticky-notes 1
    /// next-id 4
    /// note 1 Yellow 40 40 220 220 14
    /// text Comprar leite\npão e café
    /// note 2 Blue 68 68 220 220 14
    /// text
    /// ```
    ///
    /// The text rides on one escaped line (`\\`, `\n`, `\r`, `\t`), so any
    /// note content round-trips exactly.
    pub fn serialize(&self) -> String {
        let mut out = String::from("bevel-sticky-notes 1\n");
        out.push_str(&format!("next-id {}\n", self.next_id));
        for note in &self.notes {
            out.push_str(&format!(
                "note {} {} {} {} {} {} {}\n",
                note.id,
                note.color.name(),
                note.x,
                note.y,
                note.width,
                note.height,
                note.font_size
            ));
            out.push_str("text");
            if !note.text.is_empty() {
                out.push(' ');
                out.push_str(&escape(&note.text));
            }
            out.push('\n');
        }
        out
    }

    /// Parses the text format tolerantly; see the module docs. Never fails:
    /// the worst case is an empty collection and a skipped-line count.
    pub fn parse(text: &str) -> ParseOutcome {
        let mut notes = Notes::new();
        let mut skipped = 0usize;
        let mut declared_next: Option<u64> = None;
        // The note a following `text` line belongs to, by index.
        let mut pending: Option<usize> = None;

        for raw_line in text.trim_start_matches('\u{feff}').lines() {
            let line = raw_line.trim_end_matches('\r');
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let mut words = trimmed.split_whitespace();
            match words.next() {
                Some("bevel-sticky-notes") => {
                    // Any version number is accepted; unknown future fields
                    // on note lines are ignored below.
                    pending = None;
                }
                Some("next-id") => {
                    declared_next = words.next().and_then(|w| w.parse().ok());
                    pending = None;
                }
                Some("note") => {
                    let fields: Vec<&str> = words.collect();
                    let field = |i: usize| fields.get(i).copied();
                    let parsed_id = field(0).and_then(|w| w.parse::<u64>().ok()).filter(|id| *id > 0);
                    let id = match parsed_id {
                        Some(id) if notes.get(id).is_none() => {
                            notes.next_id = notes.next_id.max(id.saturating_add(1));
                            id
                        }
                        // Missing, zero or duplicate id: renumber, keep note.
                        _ => notes.take_id(),
                    };
                    let color = field(1).and_then(NoteColor::parse).unwrap_or_default();
                    let number = |i: usize, fallback: i32| field(i).and_then(|w| w.parse().ok()).unwrap_or(fallback);
                    let font = field(6).and_then(|w| w.parse().ok()).unwrap_or(DEFAULT_FONT_SIZE);
                    let note = Note::from_parts(
                        id,
                        String::new(),
                        color,
                        number(2, FIRST_X),
                        number(3, FIRST_Y),
                        number(4, DEFAULT_WIDTH),
                        number(5, DEFAULT_HEIGHT),
                        font,
                    );
                    notes.notes.push(note);
                    pending = Some(notes.notes.len() - 1);
                }
                Some("text") => match pending {
                    Some(index) => {
                        // Everything after the word `text` and one space is
                        // the escaped payload, spaces included.
                        let payload = line.trim_start().strip_prefix("text").unwrap_or("");
                        let payload = payload.strip_prefix(' ').unwrap_or(payload);
                        notes.notes[index].text = unescape(payload);
                        pending = None;
                    }
                    None => skipped += 1,
                },
                _ => {
                    skipped += 1;
                    pending = None;
                }
            }
        }

        if let Some(next) = declared_next {
            notes.next_id = notes.next_id.max(next).max(1);
        }
        ParseOutcome { notes, skipped_lines: skipped }
    }

    /// Convenience for hosts that do not care about the skipped count.
    pub fn from_text(text: &str) -> Self {
        Self::parse(text).notes
    }
}

/// Escapes text onto one line: backslash first, then the control characters.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out
}

/// Reverses [`escape`], tolerantly: an unknown escape keeps the escaped
/// character, and a trailing lone backslash is kept as-is.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_note_is_classic_yellow() {
        let mut notes = Notes::new();
        let id = notes.add();
        let note = notes.get(id).unwrap();
        assert_eq!(id, 1);
        assert_eq!(note.color, NoteColor::Yellow);
        assert_eq!((note.x, note.y), (FIRST_X, FIRST_Y));
        assert_eq!((note.width, note.height, note.font_size), (DEFAULT_WIDTH, DEFAULT_HEIGHT, DEFAULT_FONT_SIZE));
        assert!(note.is_empty());
    }

    #[test]
    fn new_notes_cascade() {
        let mut notes = Notes::new();
        notes.add();
        let second = notes.add();
        let note = notes.get(second).unwrap();
        assert_eq!((note.x, note.y), (FIRST_X + CASCADE_STEP, FIRST_Y + CASCADE_STEP));
    }

    #[test]
    fn ids_are_never_reused_after_delete() {
        let mut notes = Notes::new();
        let first = notes.add();
        notes.add();
        let removed = notes.delete(first).unwrap();
        assert_eq!(removed.id, first);
        assert_eq!(notes.add(), 3);
        assert!(notes.get(first).is_none());
        assert!(notes.delete(999).is_none());
    }

    #[test]
    fn edit_and_recolour_report_unknown_ids() {
        let mut notes = Notes::new();
        let id = notes.add_with("antes", NoteColor::Pink, 0, 0);
        assert!(notes.edit_text(id, "depois"));
        assert!(notes.set_color(id, NoteColor::Blue));
        assert_eq!(notes.get(id).unwrap().text, "depois");
        assert_eq!(notes.get(id).unwrap().color, NoteColor::Blue);
        assert!(!notes.edit_text(42, "x"));
        assert!(!notes.set_color(42, NoteColor::Green));
    }

    #[test]
    fn sizes_and_font_are_clamped() {
        let mut note = Note::new(1, -500, 10_000);
        note.resize(10, 99_999);
        assert_eq!((note.width, note.height), (MIN_WIDTH, MAX_HEIGHT));
        assert_eq!(note.set_font_size(200), MAX_FONT_SIZE);
        assert_eq!(note.set_font_size(1), MIN_FONT_SIZE);
        // Position is the person's business, never clamped.
        assert_eq!((note.x, note.y), (-500, 10_000));
    }

    #[test]
    fn title_and_word_count() {
        let mut note = Note::new(1, 0, 0);
        note.text = "\n  \n  Comprar leite  \npão e café".into();
        assert_eq!(note.title(), "Comprar leite");
        assert_eq!(note.word_count(), 5);
        assert!(!note.is_empty());
        assert_eq!(Note::new(2, 0, 0).title(), "");
    }

    #[test]
    fn contains_uses_half_open_rectangle() {
        let note = Note::new(1, 100, 100);
        assert!(note.contains(100, 100));
        assert!(note.contains(100 + DEFAULT_WIDTH - 1, 100 + DEFAULT_HEIGHT - 1));
        assert!(!note.contains(100 + DEFAULT_WIDTH, 100));
        assert!(!note.contains(99, 100));
    }

    #[test]
    fn search_is_case_insensitive_and_empty_matches_all() {
        let mut notes = Notes::new();
        notes.add_with("Comprar LEITE", NoteColor::Yellow, 0, 0);
        notes.add_with("ligar para a mãe", NoteColor::Blue, 0, 0);
        notes.add_with("", NoteColor::Green, 0, 0);
        assert_eq!(notes.search_ids("leite").len(), 1);
        assert_eq!(notes.search_ids("MÃE").len(), 1);
        assert_eq!(notes.search("").len(), 3);
        assert_eq!(notes.search("  ").len(), 3);
        assert!(notes.search("inexistente").is_empty());
    }

    #[test]
    fn duplicate_and_bring_to_front_keep_z_order() {
        let mut notes = Notes::new();
        let first = notes.add_with("original", NoteColor::Purple, 10, 10);
        notes.add_with("outra", NoteColor::White, 0, 0);
        let copy = notes.duplicate(first).unwrap();
        assert_eq!(notes.get(copy).unwrap().text, "original");
        assert_eq!(notes.get(copy).unwrap().color, NoteColor::Purple);
        assert_eq!(notes.iter().last().unwrap().id, copy);
        assert!(notes.bring_to_front(first));
        assert_eq!(notes.iter().last().unwrap().id, first);
        assert!(!notes.bring_to_front(999));
        assert!(notes.duplicate(999).is_none());
    }

    #[test]
    fn remove_empty_drops_only_blank_notes() {
        let mut notes = Notes::new();
        notes.add_with("fica", NoteColor::Yellow, 0, 0);
        notes.add_with("   \n ", NoteColor::Yellow, 0, 0);
        notes.add();
        assert_eq!(notes.remove_empty(), 2);
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn colours_cycle_and_parse_in_english_and_portuguese() {
        assert_eq!(NoteColor::Yellow.next(), NoteColor::Blue);
        assert_eq!(NoteColor::White.next(), NoteColor::Yellow);
        for color in NoteColor::ALL {
            assert_eq!(NoteColor::parse(color.name()), Some(color));
        }
        assert_eq!(NoteColor::parse(" ROSA "), Some(NoteColor::Pink));
        assert_eq!(NoteColor::parse("roxo"), Some(NoteColor::Purple));
        assert_eq!(NoteColor::parse("turquesa"), None);
        // Header is a deeper shade of the paper for every colour.
        for color in NoteColor::ALL {
            let (pr, pg, pb) = color.paper_rgb();
            let (hr, hg, hb) = color.header_rgb();
            assert!(hr <= pr && hg <= pg && hb <= pb, "{color:?}");
        }
    }

    #[test]
    fn serialize_round_trips_exactly() {
        let mut notes = Notes::new();
        notes.add_with("linha um\nlinha dois\tcom tab \\ barra", NoteColor::Green, -20, 300);
        let gone = notes.add();
        notes.delete(gone);
        let third = notes.add();
        notes.edit_text(third, "  espaços nas pontas  ");
        let text = notes.serialize();
        let outcome = Notes::parse(&text);
        assert_eq!(outcome.skipped_lines, 0);
        assert_eq!(outcome.notes, notes);
        assert_eq!(outcome.notes.next_id(), notes.next_id());
    }

    #[test]
    fn parse_tolerates_junk_crlf_bom_and_comments() {
        let text = concat!(
            "\u{feff}# minhas notas\r\n\r\nbevel-sticky-notes 1\r\nlixo qualquer\r\n",
            "note 7 rosa 10 20 200 200 12\r\ntext olá\\nmundo\r\ntext órfão\r\n"
        );
        let outcome = Notes::parse(text);
        assert_eq!(outcome.notes.len(), 1);
        assert_eq!(outcome.skipped_lines, 2);
        let note = outcome.notes.get(7).unwrap();
        assert_eq!(note.color, NoteColor::Pink);
        assert_eq!(note.text, "olá\nmundo");
        assert_eq!(outcome.notes.next_id(), 8);
    }

    #[test]
    fn parse_renumbers_duplicate_and_missing_ids() {
        let text = "note 5 Yellow 0 0 220 220 14\ntext a\nnote 5 Blue 0 0 220 220 14\ntext b\nnote sem-id\ntext c\n";
        let outcome = Notes::parse(text);
        let ids: Vec<u64> = outcome.notes.iter().map(|n| n.id).collect();
        assert_eq!(ids.len(), 3);
        assert_eq!(ids[0], 5);
        assert_ne!(ids[1], 5);
        assert_ne!(ids[2], ids[1]);
        assert_eq!(outcome.notes.search_ids("b").len(), 1);
    }

    #[test]
    fn parse_defaults_bad_fields_instead_of_dropping_the_note() {
        let outcome = Notes::parse("note 3 turquesa x y 1 99999 250\ntext fica\n");
        let note = outcome.notes.get(3).unwrap();
        assert_eq!(note.color, NoteColor::Yellow);
        assert_eq!((note.x, note.y), (FIRST_X, FIRST_Y));
        assert_eq!((note.width, note.height), (MIN_WIDTH, MAX_HEIGHT));
        assert_eq!(note.font_size, MAX_FONT_SIZE);
        assert_eq!(note.text, "fica");
    }

    #[test]
    fn parse_empty_text_is_an_empty_collection() {
        let outcome = Notes::parse("");
        assert!(outcome.notes.is_empty());
        assert_eq!(outcome.skipped_lines, 0);
        assert_eq!(Notes::from_text("só lixo\n").len(), 0);
    }

    #[test]
    fn escape_round_trips_and_unescape_is_tolerant() {
        let original = "a\\b\nc\rd\te fim\\";
        assert_eq!(unescape(&escape(original)), original);
        assert_eq!(unescape("solto\\"), "solto\\");
        assert_eq!(unescape("\\q"), "q");
    }
}
