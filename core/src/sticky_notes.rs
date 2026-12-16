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

// ---- The note window --------------------------------------------------------------------
//
// One floating note as a control kit form: the coloured paper, the header
// strip with `+` (new note) and `×` (delete this note), the text with a caret
// and selection, and a footer with the six colour swatches and the font-size
// buttons. The host owns the collection and the state file; this form owns
// one note's editing and tells the host, through `Part::New` / `Part::Delete`
// / `Part::ResizeDone`, when the collection itself must change. Everything
// else (text, colour, font size) changes in the note itself, which the host
// reads back and saves after every input.
//
// The stored font size is honoured as data and nudges the line spacing; the
// letters themselves are the look's font, so a 28 pt note does not paint
// 28 pt letters. That is a stated limit of this form, not a silent one.

use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{Effect, Form, Key, Mods, Pointer, Press};
use crate::text::Fonts;
use crate::theme::{Era, Theme, rgb};

/// The program's name (the taskbar button of every note).
pub const TITLE: &str = "Sticky Notes";

const HEADER_H: i32 = 24;
const FOOTER_H: i32 = 24;
const PAD: i32 = 8;

/// The parts of a note window the mouse and keyboard act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// `+` in the header: a new note (the host opens it).
    New,
    /// `×` in the header: delete this note (the host confirms and closes).
    Delete,
    /// One of the six colour swatches in the footer.
    Color(usize),
    /// Font size down / up (the stored size; see the section note).
    Smaller,
    Bigger,
    /// The text itself.
    Text,
    /// The bottom-right corner, dragged to resize the note.
    ResizeCorner,
    /// A corner drag finished: the host fits the window to the new size.
    ResizeDone,
}

/// One wrapped visual line: where it starts in the text (characters), its
/// text, and the x of every character boundary inside it, for click mapping.
#[derive(Clone, Debug)]
struct Line {
    start: usize,
    text: String,
    xs: Vec<i32>,
}

/// A sticky note window.
pub struct NoteWindow {
    /// The note being edited. The host reads it back to save.
    pub note: Note,
    era: Era,
    caret: usize,
    anchor: Option<usize>,
    pressed: Option<Part>,
    active: bool,
    blink_on: bool,
    lines: Vec<Line>,
    line_h: i32,
    scroll: usize,
    copy: Option<String>,
    keys: bool,
}

impl NoteWindow {
    pub fn new(note: Note, era: Era) -> NoteWindow {
        let caret = note.text.chars().count();
        NoteWindow {
            note,
            era,
            caret,
            anchor: None,
            pressed: None,
            active: true,
            blink_on: true,
            lines: Vec::new(),
            line_h: 16,
            scroll: 0,
            copy: None,
            keys: era.always_shows_keys(),
        }
    }

    pub fn era(&self) -> Era {
        self.era
    }

    pub fn set_era(&mut self, era: Era) {
        self.era = era;
    }

    /// The caret, in characters from the start of the text.
    pub fn caret(&self) -> usize {
        self.caret
    }

    fn text_rect(&self) -> Rect {
        let (w, h) = self.size();
        Rect::new(PAD, HEADER_H + 6, (w - 2 * PAD).max(10), (h - HEADER_H - FOOTER_H - 12).max(10))
    }

    fn new_rect(&self) -> Rect {
        Rect::new(4, 4, 16, 16)
    }

    fn delete_rect(&self) -> Rect {
        Rect::new(self.size().0 - 20, 4, 16, 16)
    }

    fn swatch_rect(&self, i: usize) -> Rect {
        let (_, h) = self.size();
        Rect::new(PAD + i as i32 * 18, h - FOOTER_H + 5, 14, 14)
    }

    fn smaller_rect(&self) -> Rect {
        let (w, h) = self.size();
        Rect::new(w - 76, h - FOOTER_H + 4, 22, 16)
    }

    fn bigger_rect(&self) -> Rect {
        let (w, h) = self.size();
        Rect::new(w - 50, h - FOOTER_H + 4, 22, 16)
    }

    fn corner_rect(&self) -> Rect {
        let (w, h) = self.size();
        Rect::new(w - 14, h - 14, 14, 14)
    }

    fn char_len(&self) -> usize {
        self.note.text.chars().count()
    }

    /// The selected range, if any (start, end) in characters.
    pub fn selection(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        if anchor == self.caret {
            None
        } else {
            Some((anchor.min(self.caret), anchor.max(self.caret)))
        }
    }

    fn selected_text(&self) -> Option<String> {
        let (start, end) = self.selection()?;
        Some(self.note.text.chars().skip(start).take(end - start).collect())
    }

    fn delete_selection(&mut self) -> bool {
        let Some((start, end)) = self.selection() else { return false };
        let kept: String = self
            .note
            .text
            .chars()
            .enumerate()
            .filter(|(i, _)| *i < start || *i >= end)
            .map(|(_, c)| c)
            .collect();
        self.note.text = kept;
        self.caret = start;
        self.anchor = None;
        true
    }

    /// Types text at the caret, replacing any selection.
    pub fn insert(&mut self, text: &str) {
        self.delete_selection();
        let at = self.caret.min(self.char_len());
        let byte = self.note.text.char_indices().nth(at).map_or(self.note.text.len(), |(b, _)| b);
        self.note.text.insert_str(byte, text);
        self.caret = at + text.chars().count();
        self.anchor = None;
    }

    fn backspace(&mut self) {
        if self.delete_selection() || self.caret == 0 {
            return;
        }
        let at = self.caret - 1;
        let byte = self.note.text.char_indices().nth(at).map_or(0, |(b, _)| b);
        self.note.text.remove(byte);
        self.caret = at;
    }

    fn delete_char(&mut self) {
        if self.delete_selection() || self.caret >= self.char_len() {
            return;
        }
        let byte = self.note.text.char_indices().nth(self.caret).map_or(self.note.text.len(), |(b, _)| b);
        if byte < self.note.text.len() {
            self.note.text.remove(byte);
        }
    }

    fn move_caret(&mut self, to: usize, extend: bool) {
        let to = to.min(self.char_len());
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.caret);
            }
        } else {
            self.anchor = None;
        }
        self.caret = to;
    }

    /// The visual line the caret is on and its column x.
    fn caret_line(&self) -> (usize, i32) {
        for (i, line) in self.lines.iter().enumerate() {
            let end = line.start + line.text.chars().count();
            if self.caret <= end {
                let col = self.caret - line.start;
                return (i, line.xs.get(col).copied().unwrap_or(0));
            }
        }
        (self.lines.len().saturating_sub(1), 0)
    }

    fn move_vertical(&mut self, delta: i32, extend: bool) {
        if self.lines.is_empty() {
            return;
        }
        let (row, x) = self.caret_line();
        let row = (row as i32 + delta).clamp(0, self.lines.len() as i32 - 1) as usize;
        let line = &self.lines[row];
        let col = line
            .xs
            .iter()
            .enumerate()
            .min_by_key(|&(_, &lx)| (lx - x).abs())
            .map_or(0, |(i, _)| i);
        self.move_caret(line.start + col, extend);
    }

    fn line_bounds(&self) -> (usize, usize) {
        if self.lines.is_empty() {
            return (0, self.char_len());
        }
        let (row, _) = self.caret_line();
        let line = &self.lines[row];
        (line.start, line.start + line.text.chars().count())
    }

    /// Where a click in the text lands, in characters.
    fn position_at(&self, x: i32, y: i32) -> usize {
        if self.lines.is_empty() {
            return self.char_len();
        }
        let area = self.text_rect();
        let row = (self.scroll as i32 + (y - area.y).max(0) / self.line_h.max(1))
            .clamp(0, self.lines.len() as i32 - 1) as usize;
        let line = &self.lines[row];
        let rel = x - area.x;
        let col = line
            .xs
            .iter()
            .enumerate()
            .min_by_key(|&(_, &lx)| (lx - rel).abs())
            .map_or(0, |(i, _)| i);
        line.start + col
    }

    fn ensure_caret_visible(&mut self) {
        if self.lines.is_empty() {
            self.scroll = 0;
            return;
        }
        let visible = (self.text_rect().h / self.line_h.max(1)).max(1) as usize;
        let (row, _) = self.caret_line();
        if row < self.scroll {
            self.scroll = row;
        } else if row >= self.scroll + visible {
            self.scroll = row + 1 - visible;
        }
        self.scroll = self.scroll.min(self.lines.len().saturating_sub(visible));
    }
}

/// Wraps `text` to `width` pixels with `font`, paragraph by paragraph. A word
/// longer than the line is broken by characters, as the classic notes did.
fn wrap_lines(font: &crate::text::Font, text: &str, width: i32) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut start = 0usize; // character offset of the paragraph
    for paragraph in text.split('\n') {
        let mut line = String::new();
        let mut line_start = start;
        let mut offset = start;
        for word in paragraph.split_inclusive(' ') {
            let word_chars = word.chars().count();
            if !line.is_empty() && font.measure(&format!("{line}{word}")) > width {
                lines.push(make_line(font, line_start, std::mem::take(&mut line)));
                line_start = offset;
            }
            // A single word wider than the note: break it by characters.
            if line.is_empty() && font.measure(word) > width {
                let mut piece = String::new();
                let mut piece_start = offset;
                for (i, ch) in word.chars().enumerate() {
                    if !piece.is_empty() && font.measure(&format!("{piece}{ch}")) > width {
                        lines.push(make_line(font, piece_start, std::mem::take(&mut piece)));
                        piece_start = offset + i;
                    }
                    piece.push(ch);
                }
                line = piece;
                line_start = piece_start;
            } else {
                line.push_str(word);
            }
            offset += word_chars;
        }
        lines.push(make_line(font, line_start, line));
        start = offset + 1; // the '\n'
    }
    if lines.is_empty() {
        lines.push(make_line(font, 0, String::new()));
    }
    lines
}

fn make_line(font: &crate::text::Font, start: usize, text: String) -> Line {
    let mut xs = Vec::with_capacity(text.chars().count() + 1);
    let mut prefix = String::new();
    xs.push(0);
    for ch in text.chars() {
        prefix.push(ch);
        xs.push(font.measure(&prefix));
    }
    Line { start, text, xs }
}

fn paper(color: NoteColor) -> u32 {
    let (r, g, b) = color.paper_rgb();
    rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b))
}

fn header_color(color: NoteColor) -> u32 {
    let (r, g, b) = color.header_rgb();
    rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b))
}

/// The program's own picture (a yellow note), drawn by code at `size` pixels.
pub fn program_icon(size: i32) -> Icon {
    let mut fb = Framebuffer::new(32, 32, 0);
    let note = Rect::new(4, 3, 24, 26);
    fb.fill(note, paper(NoteColor::Yellow));
    fb.fill(Rect::new(4, 3, 24, 6), header_color(NoteColor::Yellow));
    fb.frame(note, rgb(0x8A7A3A), rgb(0x8A7A3A));
    for row in 0..4 {
        fb.hline(8, 13 + row * 4, 16 - row * 2, rgb(0x6B5E2E));
    }
    // The folded corner.
    for i in 0..5 {
        fb.hline(23 + i, 24 + i, 5 - i, rgb(0xE8D98A));
    }
    scale_icon(Icon { width: 32, height: 32, pixels: fb.pixels }, size)
}

fn scale_icon(icon: Icon, size: i32) -> Icon {
    if size == 32 {
        icon
    } else if size < 32 {
        icon.downscaled(size.max(1))
    } else {
        let pixels = (0..size * size)
            .map(|i| icon.pixels[((i / size) * 32 / size * 32 + (i % size) * 32 / size) as usize])
            .collect();
        Icon { width: size, height: size, pixels }
    }
}

impl Form for NoteWindow {
    type Part = Part;

    fn title(&self) -> &str {
        TITLE
    }

    fn size(&self) -> (i32, i32) {
        (self.note.width, self.note.height)
    }

    fn layout(&mut self, fonts: &Fonts) {
        // The stored font size nudges the spacing (see the section note).
        let extra = (i32::from(self.note.font_size) - i32::from(DEFAULT_FONT_SIZE)).clamp(-4, 10) / 2;
        self.line_h = fonts.regular.height + 3 + extra.max(0);
        self.lines = wrap_lines(fonts.regular, &self.note.text, self.text_rect().w);
        self.ensure_caret_visible();
    }

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let (w, h) = self.size();
        let ink = rgb(0x262626);
        fb.fill(Rect::new(0, 0, w, h), paper(self.note.color));
        fb.fill(Rect::new(0, 0, w, HEADER_H), header_color(self.note.color));
        fb.frame(Rect::new(0, 0, w, h), rgb(0x9A9A92), rgb(0x6E6E66));
        // Header: + and ×, the note's first line between them.
        for (rect, plus) in [(self.new_rect(), true), (self.delete_rect(), false)] {
            let part = if plus { Part::New } else { Part::Delete };
            if self.pressed == Some(part) {
                // held: the frame alone shows it
                fb.frame(rect, rgb(0x6E6E66), rgb(0x6E6E66));
            }
            let (cx, cy) = (rect.x + 8, rect.y + 8);
            if plus {
                fb.hline(cx - 4, cy, 9, ink);
                fb.vline(cx, cy - 4, 9, ink);
            } else {
                for d in -4..=4 {
                    fb.set(cx + d, cy + d, ink);
                    fb.set(cx + d, cy - d, ink);
                }
            }
        }
        let heading = {
            let title = self.note.title();
            if title.is_empty() { "Sticky Note" } else { title }
        };
        let shown = fonts.bold.elide(heading, (w - 52).max(10));
        fonts.bold.draw(fb, 26, 5, &shown, ink);
        // The text, with the selection behind it and the caret in front.
        let area = self.text_rect();
        let selection = self.selection();
        let visible = (area.h / self.line_h.max(1)).max(1) as usize;
        for (row, line) in self.lines.iter().enumerate().skip(self.scroll).take(visible) {
            let y = area.y + (row - self.scroll) as i32 * self.line_h;
            if let Some((start, end)) = selection {
                let line_end = line.start + line.text.chars().count();
                if end > line.start && start < line_end {
                    let from = start.max(line.start) - line.start;
                    let to = end.min(line_end) - line.start;
                    let x0 = area.x + line.xs.get(from).copied().unwrap_or(0);
                    let x1 = area.x + line.xs.get(to).copied().unwrap_or(0);
                    fb.fill(Rect::new(x0, y, (x1 - x0).max(2), fonts.regular.height + 1), theme.colors.flash_face);
                }
            }
            fonts.regular.draw(fb, area.x, y, &line.text, ink);
        }
        if self.active && self.blink_on && self.selection().is_none() {
            let (row, x) = self.caret_line();
            if row >= self.scroll && row < self.scroll + visible {
                let y = area.y + (row - self.scroll) as i32 * self.line_h;
                fb.vline(area.x + x, y, fonts.regular.height, ink);
            }
        }
        // Footer: the six colours, the font-size buttons, the word count.
        fb.hline(0, h - FOOTER_H, w, header_color(self.note.color));
        for (i, color) in NoteColor::ALL.iter().enumerate() {
            let rect = self.swatch_rect(i);
            fb.fill(rect, paper(*color));
            let edge = if *color == self.note.color { ink } else { rgb(0x9A9A92) };
            fb.frame(rect, edge, edge);
            if *color == self.note.color {
                fb.frame(rect.inset(1, 1, 1, 1), edge, edge);
            }
        }
        for (rect, label, part) in [
            (self.smaller_rect(), "A-", Part::Smaller),
            (self.bigger_rect(), "A+", Part::Bigger),
        ] {
            if self.pressed == Some(part) {
                fb.frame(rect, rgb(0x6E6E66), rgb(0x6E6E66));
            }
            fonts.regular.draw(fb, rect.x + 4, rect.y + 2, label, ink);
        }
        let words = format!("{} words", self.note.word_count());
        let words_w = fonts.regular.measure(&words);
        if self.smaller_rect().x - (PAD + 6 * 18) > words_w + 8 {
            fonts.regular.draw(fb, self.smaller_rect().x - words_w - 8, h - FOOTER_H + 6, &words, rgb(0x595959));
        }
        // The resize corner's grip.
        let corner = self.corner_rect();
        for d in 0..3 {
            fb.hline(corner.right() - 4 - d * 3, corner.bottom() - 3 - d * 3, 3 + d * 3, rgb(0x9A9A92));
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        if self.new_rect().contains(x, y) {
            return Some(Part::New);
        }
        if self.delete_rect().contains(x, y) {
            return Some(Part::Delete);
        }
        if self.corner_rect().contains(x, y) {
            return Some(Part::ResizeCorner);
        }
        for i in 0..NoteColor::ALL.len() {
            if self.swatch_rect(i).contains(x, y) {
                return Some(Part::Color(i));
            }
        }
        if self.smaller_rect().contains(x, y) {
            return Some(Part::Smaller);
        }
        if self.bigger_rect().contains(x, y) {
            return Some(Part::Bigger);
        }
        if self.text_rect().contains(x, y) {
            return Some(Part::Text);
        }
        None
    }

    fn title_rows(&self) -> std::ops::Range<i32> {
        0..HEADER_H
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        Some(match part {
            Part::New => self.new_rect(),
            Part::Delete => self.delete_rect(),
            Part::Color(i) => self.swatch_rect(i),
            Part::Smaller => self.smaller_rect(),
            Part::Bigger => self.bigger_rect(),
            Part::Text => self.text_rect(),
            Part::ResizeCorner => self.corner_rect(),
            Part::ResizeDone => return None,
        })
    }

    fn enabled(&self, _part: Part) -> bool {
        true
    }

    fn focus(&self) -> Part {
        Part::Text
    }

    fn set_focus(&mut self, _part: Part) {}

    fn tab_stops(&self) -> Vec<Part> {
        vec![Part::Text]
    }

    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }

    fn show_keys(&mut self) {
        self.keys = true;
    }

    fn enter(&self) -> Part {
        Part::Text
    }

    fn escape(&self) -> Part {
        Part::Text
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        if mods.ctrl {
            return Some(match key {
                Key::Other(0x41) => {
                    // Ctrl+A
                    self.anchor = Some(0);
                    self.caret = self.char_len();
                    Vec::new()
                }
                Key::Other(0x43) => {
                    // Ctrl+C
                    match self.selected_text() {
                        Some(text) => {
                            self.copy = Some(text);
                            vec![Effect::Copy]
                        }
                        None => Vec::new(),
                    }
                }
                Key::Other(0x58) => {
                    // Ctrl+X
                    match self.selected_text() {
                        Some(text) => {
                            self.copy = Some(text);
                            self.delete_selection();
                            vec![Effect::Copy]
                        }
                        None => Vec::new(),
                    }
                }
                Key::Other(0x56) => vec![Effect::Paste], // Ctrl+V
                Key::Other(0x4E) => vec![Effect::Activate(Part::New)], // Ctrl+N
                Key::Left => {
                    let to = word_left(&self.note.text, self.caret);
                    self.move_caret(to, mods.shift);
                    Vec::new()
                }
                Key::Right => {
                    let to = word_right(&self.note.text, self.caret);
                    self.move_caret(to, mods.shift);
                    Vec::new()
                }
                _ => Vec::new(),
            });
        }
        match key {
            Key::Enter => self.insert("\n"),
            Key::Space => self.insert(" "),
            Key::Tab => self.insert("\t"),
            Key::Other(0x08) => self.backspace(),
            Key::Delete => self.delete_char(),
            Key::Left => {
                let to = self.caret.saturating_sub(1);
                self.move_caret(to, mods.shift);
            }
            Key::Right => {
                let to = self.caret + 1;
                self.move_caret(to, mods.shift);
            }
            Key::Up => self.move_vertical(-1, mods.shift),
            Key::Down => self.move_vertical(1, mods.shift),
            Key::Home => {
                let (start, _) = self.line_bounds();
                self.move_caret(start, mods.shift);
            }
            Key::End => {
                let (_, end) = self.line_bounds();
                self.move_caret(end, mods.shift);
            }
            Key::PageUp => self.move_vertical(-10, mods.shift),
            Key::PageDown => self.move_vertical(10, mods.shift),
            Key::Escape => self.anchor = None,
            _ => return None,
        }
        Some(Vec::new())
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if !ch.is_control() {
            let mut buf = [0u8; 4];
            self.insert(ch.encode_utf8(&mut buf));
        }
        Vec::new()
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        match ch.to_ascii_lowercase() {
            'n' => vec![Effect::Activate(Part::New)],
            'd' => vec![Effect::Activate(Part::Delete)],
            _ => Vec::new(),
        }
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        self.insert(" ");
        Vec::new()
    }

    fn press(&mut self, part: Option<Part>, x: i32, y: i32) -> Press<Part> {
        match part {
            Some(Part::New | Part::Delete) => Press::Hold(part.unwrap()),
            Some(Part::Color(i)) => {
                if let Some(color) = NoteColor::ALL.get(i) {
                    self.note.color = *color;
                }
                Press::Done
            }
            Some(Part::Smaller) => {
                let size = self.note.font_size.saturating_sub(1);
                self.note.set_font_size(size);
                Press::Done
            }
            Some(Part::Bigger) => {
                let size = self.note.font_size.saturating_add(1);
                self.note.set_font_size(size);
                Press::Done
            }
            Some(Part::Text) => {
                let at = self.position_at(x, y);
                self.move_caret(at, false);
                Press::Done
            }
            Some(Part::ResizeCorner) => Press::Grab(Part::ResizeCorner, self.note.width),
            _ => Press::Nothing,
        }
    }

    fn drag(&mut self, part: Part, _grab_y: i32, _value: i32, x: i32, y: i32) -> bool {
        if part != Part::ResizeCorner {
            return false;
        }
        let before = (self.note.width, self.note.height);
        self.note.resize(x + 7, y + 7);
        (self.note.width, self.note.height) != before
    }

    fn dropped(&mut self, part: Part, _x: i32, _y: i32) -> Vec<Effect<Part>> {
        if part == Part::ResizeCorner {
            vec![Effect::Activate(Part::ResizeDone)]
        } else {
            Vec::new()
        }
    }

    fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    fn wheel(&mut self, notches: i32) {
        let visible = (self.text_rect().h / self.line_h.max(1)).max(1) as usize;
        let max = self.lines.len().saturating_sub(visible);
        self.scroll = (self.scroll as i32 - notches * 3).clamp(0, max as i32) as usize;
    }

    fn paste(&mut self, text: &str) {
        self.insert(&text.replace("\r\n", "\n").replace('\r', "\n"));
    }

    fn take_copy(&mut self) -> Option<String> {
        self.copy.take()
    }

    fn pointer(&self, x: i32, y: i32) -> Pointer {
        if self.text_rect().contains(x, y) {
            Pointer::Text
        } else {
            Pointer::Arrow
        }
    }

    fn has_caret(&self) -> bool {
        true
    }

    fn blink(&mut self, on: bool) {
        self.blink_on = on;
    }
}

/// The start of the word before `caret` (Ctrl+Left).
fn word_left(text: &str, caret: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let mut at = caret.min(chars.len());
    while at > 0 && chars[at - 1].is_whitespace() {
        at -= 1;
    }
    while at > 0 && !chars[at - 1].is_whitespace() {
        at -= 1;
    }
    at
}

/// The start of the word after `caret` (Ctrl+Right).
fn word_right(text: &str, caret: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let mut at = caret.min(chars.len());
    while at < chars.len() && !chars[at].is_whitespace() {
        at += 1;
    }
    while at < chars.len() && chars[at].is_whitespace() {
        at += 1;
    }
    at
}

#[cfg(test)]
mod window_tests {
    use super::*;
    use crate::text::Font;

    fn fonts() -> (Font, Font) {
        (
            Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap(),
            Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap(),
        )
    }

    fn window(text: &str) -> NoteWindow {
        let mut note = Note::new(1, 40, 40);
        note.text = text.to_string();
        let mut form = NoteWindow::new(note, Era::Win2000);
        let (regular, bold) = fonts();
        form.layout(&Fonts { regular: &regular, bold: &bold });
        form
    }

    #[test]
    fn typing_selection_and_delete_edit_the_note() {
        let mut form = window("comprar leite");
        form.move_caret(7, false);
        form.insert(" pão e");
        assert_eq!(form.note.text, "comprar pão e leite");
        // Select "pão" and cut it.
        form.anchor = Some(8);
        form.caret = 11;
        let effects = form.key(Key::Other(0x58), Mods { shift: false, ctrl: true }).unwrap();
        assert_eq!(effects, vec![Effect::Copy]);
        assert_eq!(form.take_copy().as_deref(), Some("pão"));
        assert_eq!(form.note.text, "comprar  e leite");
        form.key(Key::Other(0x08), Mods::default());
        assert_eq!(form.note.text, "comprar e leite");
    }

    #[test]
    fn wrap_and_click_mapping_agree() {
        let mut form = window("uma nota bem longa que certamente quebra em varias linhas dentro do papel amarelo");
        assert!(form.lines.len() > 1, "wrapped: {:?}", form.lines.iter().map(|l| &l.text).collect::<Vec<_>>());
        // Clicking at the start of the second line lands at its first character.
        let area = form.text_rect();
        let at = form.position_at(area.x, area.y + form.line_h);
        assert_eq!(at, form.lines[1].start);
        form.move_caret(0, false);
        form.move_vertical(1, false);
        assert_eq!(form.caret, form.lines[1].start);
    }

    #[test]
    fn colour_and_font_buttons_change_the_note() {
        let mut form = window("oi");
        assert_eq!(form.press(Some(Part::Color(3)), 0, 0), Press::Done);
        assert_eq!(form.note.color, NoteColor::Pink);
        form.press(Some(Part::Bigger), 0, 0);
        assert_eq!(form.note.font_size, DEFAULT_FONT_SIZE + 1);
        form.press(Some(Part::Smaller), 0, 0);
        form.press(Some(Part::Smaller), 0, 0);
        assert_eq!(form.note.font_size, DEFAULT_FONT_SIZE - 1);
    }

    #[test]
    fn the_note_paints_its_paper_and_header() {
        let form = window("lembrar do café");
        let (regular, bold) = fonts();
        let theme = crate::theme::theme(Era::Win2000);
        let mut fb = Framebuffer::new(form.size().0, form.size().1, 0);
        form.paint(&mut fb, theme, &Fonts { regular: &regular, bold: &bold });
        assert_eq!(fb.get(2, 2), header_color(NoteColor::Yellow));
        assert_eq!(fb.get(2, HEADER_H + 2), paper(NoteColor::Yellow));
        assert_eq!(program_icon(16).width, 16);
        assert_eq!(program_icon(32).height, 32);
    }
}
