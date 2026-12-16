//! WordPad's document, as pure logic with no painting and no window: a rich-text model
//! (paragraphs of formatted runs), basic editing over it, and a reader/writer for the
//! subset of RTF WordPad itself reads and writes. A future form paints from
//! [`Document::paragraphs`] and feeds keystrokes and toolbar clicks back as
//! [`Document::insert_text`], [`Document::delete_range`] and [`Document::apply_format`];
//! nothing in this module knows about eras or pixels.
//!
//! This is a reimplementation of the classic program's documented behaviour (the
//! WordPad shipped from Windows 95 to Windows 7, whose files are RTF). No Microsoft
//! code, binaries or assets are used; the RTF subset below is written from the RTF
//! specification's public description.
//!
//! Positions are character offsets (Unicode scalar values) into the plain-text view of
//! the document, where paragraphs are joined by a single `'\n'`. A soft line break
//! (`\line` in RTF) is stored as a `'\n'` inside a run, so it occupies one position
//! too but does not start a new paragraph; typing a newline through
//! [`Document::insert_text`] always starts a new paragraph instead.
//!
//! The RTF subset covers groups, `\par`, `\pard`, `\plain`, bold/italic/underline/
//! strikethrough, `\fs` sizes, `\f` fonts with a font table, `\cf` colours with a
//! colour table, alignment, left/first-line indents, space before/after, simple bullet
//! and numbered lists (the classic `\pntext` numbering WordPad writes), `\'hh`
//! Windows-1252 escapes and `\uN` Unicode escapes with surrogate pairs. Destinations
//! outside the subset (`\info`, `\pict`, `\stylesheet`, `\listtable`, unknown `\*`
//! destinations, …) are skipped, not preserved: opening a file and saving it again
//! keeps the text and the formatting above, and drops embedded pictures, fields and
//! styles. That matches what a form built on this model can honestly show.

/// The font a new document starts in: the Vista/7 WordPad default.
pub const DEFAULT_FONT: &str = "Calibri";
/// The size a new document starts at, in half-points as RTF counts them (11 pt).
pub const DEFAULT_SIZE_HALF_POINTS: u16 = 22;

/// An RGB colour, as the RTF colour table stores it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Rgb {
    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    pub const BLACK: Self = Self::new(0, 0, 0);
    pub const WHITE: Self = Self::new(255, 255, 255);
    pub const RED: Self = Self::new(255, 0, 0);
    pub const GREEN: Self = Self::new(0, 128, 0);
    pub const BLUE: Self = Self::new(0, 0, 255);
}

/// The formatting of a run of characters: WordPad's font box, size box, B/I/U buttons
/// and text colour, as one value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharFormat {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    /// The font family name, e.g. `"Calibri"`. Kept as written; the form resolves it
    /// against the fonts it can paint with.
    pub font: String,
    /// Font size in half-points (RTF `\fs`), so 22 is 11 pt and 21 is 10.5 pt.
    pub size_half_points: u16,
    /// Text colour, or `None` for the automatic colour (RTF `\cf0`).
    pub color: Option<Rgb>,
}

impl Default for CharFormat {
    fn default() -> Self {
        Self {
            bold: false,
            italic: false,
            underline: false,
            strikethrough: false,
            font: DEFAULT_FONT.to_string(),
            size_half_points: DEFAULT_SIZE_HALF_POINTS,
            color: None,
        }
    }
}

impl CharFormat {
    /// The size in points, for a size box that shows `10.5` rather than `21`.
    pub fn size_points(&self) -> f32 {
        self.size_half_points as f32 / 2.0
    }

    /// Sets the size from points, rounded to the nearest half-point and kept inside
    /// the range WordPad's size box accepts (1 to 1638 pt).
    pub fn set_size_points(&mut self, points: f32) {
        let half = (points * 2.0).round();
        self.size_half_points =
            if half.is_finite() { half.clamp(2.0, 3276.0) as u16 } else { DEFAULT_SIZE_HALF_POINTS };
    }
}

/// A partial change to character formatting, as a toolbar click makes: each field left
/// `None` keeps the formatting already there. `color` is doubly optional so a patch
/// can also set the colour back to automatic (`Some(None)`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormatPatch {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strikethrough: Option<bool>,
    pub font: Option<String>,
    pub size_half_points: Option<u16>,
    pub color: Option<Option<Rgb>>,
}

impl FormatPatch {
    pub fn bold(on: bool) -> Self {
        Self { bold: Some(on), ..Self::default() }
    }

    pub fn italic(on: bool) -> Self {
        Self { italic: Some(on), ..Self::default() }
    }

    pub fn underline(on: bool) -> Self {
        Self { underline: Some(on), ..Self::default() }
    }

    /// Applies the patch to one format in place.
    pub fn apply(&self, format: &mut CharFormat) {
        if let Some(on) = self.bold {
            format.bold = on;
        }
        if let Some(on) = self.italic {
            format.italic = on;
        }
        if let Some(on) = self.underline {
            format.underline = on;
        }
        if let Some(on) = self.strikethrough {
            format.strikethrough = on;
        }
        if let Some(font) = &self.font {
            format.font = font.clone();
        }
        if let Some(size) = self.size_half_points {
            format.size_half_points = size;
        }
        if let Some(color) = self.color {
            format.color = color;
        }
    }
}

/// Paragraph alignment: WordPad's four alignment buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Alignment {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

/// The simple lists WordPad's bullet button makes. Numbering is not stored: a run of
/// consecutive [`ListKind::Number`] paragraphs numbers itself from 1, which
/// [`Document::list_number`] reports for painting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListKind {
    #[default]
    None,
    Bullet,
    Number,
}

/// A stretch of text sharing one format. Runs never contain a paragraph break; a
/// `'\n'` inside `text` is a soft line break.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub format: CharFormat,
}

impl Run {
    pub fn new(text: impl Into<String>, format: CharFormat) -> Self {
        Self { text: text.into(), format }
    }

    /// Length in characters (Unicode scalar values), the unit positions count in.
    pub fn char_len(&self) -> usize {
        self.text.chars().count()
    }
}

/// One paragraph: its runs plus the paragraph-level formatting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paragraph {
    pub runs: Vec<Run>,
    pub alignment: Alignment,
    pub list: ListKind,
    /// Left indent in twips (RTF `\li`); 720 is half an inch.
    pub left_indent_twips: i32,
    /// First-line indent in twips (RTF `\fi`), negative for a hanging indent.
    pub first_line_indent_twips: i32,
    /// Space above the paragraph in twips (RTF `\sb`).
    pub space_before_twips: i32,
    /// Space below the paragraph in twips (RTF `\sa`).
    pub space_after_twips: i32,
}

impl Default for Paragraph {
    fn default() -> Self {
        Self {
            runs: Vec::new(),
            alignment: Alignment::Left,
            list: ListKind::None,
            left_indent_twips: 0,
            first_line_indent_twips: 0,
            space_before_twips: 0,
            space_after_twips: 0,
        }
    }
}

impl Paragraph {
    /// A paragraph of plain text in the default format.
    pub fn plain(text: impl Into<String>) -> Self {
        let text = text.into();
        let runs = if text.is_empty() { Vec::new() } else { vec![Run::new(text, CharFormat::default())] };
        Self { runs, ..Self::default() }
    }

    /// The paragraph's text, soft line breaks included, without a trailing break.
    pub fn text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }

    pub fn char_len(&self) -> usize {
        self.runs.iter().map(Run::char_len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.runs.iter().all(|run| run.text.is_empty())
    }

    /// Drops empty runs and merges neighbours that share a format, so two documents
    /// that look the same also compare equal.
    pub fn normalize(&mut self) {
        let mut runs: Vec<Run> = Vec::with_capacity(self.runs.len());
        for run in self.runs.drain(..) {
            if run.text.is_empty() {
                continue;
            }
            match runs.last_mut() {
                Some(last) if last.format == run.format => last.text.push_str(&run.text),
                _ => runs.push(run),
            }
        }
        self.runs = runs;
    }

    /// Splits the runs at a character offset inside the paragraph, returning the tail
    /// as its own runs. The paragraph keeps the head.
    fn split_runs_at(&mut self, offset: usize) -> Vec<Run> {
        let mut tail = Vec::new();
        let mut seen = 0usize;
        let mut head = Vec::new();
        for run in self.runs.drain(..) {
            let len = run.char_len();
            if seen + len <= offset {
                seen += len;
                head.push(run);
            } else if seen >= offset {
                tail.push(run);
            } else {
                let cut = offset - seen;
                let byte = run.text.char_indices().nth(cut).map_or(run.text.len(), |(byte, _)| byte);
                head.push(Run::new(run.text[..byte].to_string(), run.format.clone()));
                tail.push(Run::new(run.text[byte..].to_string(), run.format));
                seen = offset;
            }
        }
        self.runs = head;
        tail
    }
}

/// A WordPad document. Always holds at least one paragraph, even when empty, so a form
/// always has somewhere to put the caret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    pub paragraphs: Vec<Paragraph>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// An empty document: one empty paragraph.
    pub fn new() -> Self {
        Self { paragraphs: vec![Paragraph::default()] }
    }

    /// Imports plain text: each line becomes a paragraph in the default format.
    /// `\r\n` and lone `\r` are read as line breaks, as are `\n`.
    pub fn from_plain_text(text: &str) -> Self {
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut paragraphs: Vec<Paragraph> = normalized.split('\n').map(Paragraph::plain).collect();
        // A trailing newline ends the last paragraph rather than adding an empty one,
        // the way a text file's final newline reads in WordPad.
        if normalized.ends_with('\n') && paragraphs.len() > 1 {
            paragraphs.pop();
        }
        if paragraphs.is_empty() {
            paragraphs.push(Paragraph::default());
        }
        Self { paragraphs }
    }

    /// Exports plain text: paragraphs joined by `'\n'`, soft line breaks kept as
    /// `'\n'` too. No trailing newline is added.
    pub fn to_plain_text(&self) -> String {
        self.paragraphs.iter().map(Paragraph::text).collect::<Vec<_>>().join("\n")
    }

    /// Total length in characters, counting one per paragraph break.
    pub fn char_len(&self) -> usize {
        let text: usize = self.paragraphs.iter().map(Paragraph::char_len).sum();
        text + self.paragraphs.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.paragraphs.iter().all(Paragraph::is_empty)
    }

    /// Normalizes every paragraph and restores the at-least-one-paragraph invariant
    /// after direct edits to [`Document::paragraphs`].
    pub fn normalize(&mut self) {
        if self.paragraphs.is_empty() {
            self.paragraphs.push(Paragraph::default());
        }
        for paragraph in &mut self.paragraphs {
            paragraph.normalize();
        }
    }

    /// The number a numbered-list paragraph paints with, or `None` when the paragraph
    /// is not in a numbered list. Consecutive numbered paragraphs count from 1.
    pub fn list_number(&self, paragraph: usize) -> Option<usize> {
        if self.paragraphs.get(paragraph)?.list != ListKind::Number {
            return None;
        }
        let mut number = 1;
        let mut index = paragraph;
        while index > 0 && self.paragraphs[index - 1].list == ListKind::Number {
            number += 1;
            index -= 1;
        }
        Some(number)
    }

    /// Where a character position falls: paragraph index and offset inside it. The
    /// position of a paragraph break itself belongs to the end of its paragraph.
    fn locate(&self, position: usize) -> (usize, usize) {
        let mut remaining = position.min(self.char_len());
        for (index, paragraph) in self.paragraphs.iter().enumerate() {
            let len = paragraph.char_len();
            if remaining <= len {
                return (index, remaining);
            }
            remaining -= len + 1;
        }
        let last = self.paragraphs.len().saturating_sub(1);
        (last, self.paragraphs.get(last).map_or(0, Paragraph::char_len))
    }

    /// The format typed text would take at a position: the format of the character
    /// before the caret, as typing inherits from the left (at a paragraph's start, of
    /// the character after it). This is what WordPad's toolbar shows for the caret.
    /// An empty paragraph reports the default format.
    pub fn format_at(&self, position: usize) -> CharFormat {
        let (index, offset) = self.locate(position);
        let Some(paragraph) = self.paragraphs.get(index) else { return CharFormat::default() };
        let target = offset.saturating_sub(1);
        let mut seen = 0usize;
        for run in &paragraph.runs {
            let len = run.char_len();
            if target < seen + len {
                return run.format.clone();
            }
            seen += len;
        }
        paragraph.runs.last().map_or_else(CharFormat::default, |run| run.format.clone())
    }

    /// Inserts text at a position, taking the format already there (see
    /// [`Document::format_at`]). Newlines in `text` split paragraphs; the new
    /// paragraphs inherit the alignment, list and indents of the one split, so typing
    /// Enter inside a list continues the list. Returns the position after the text.
    pub fn insert_text(&mut self, position: usize, text: &str) -> usize {
        let format = self.format_at(position);
        self.insert_text_with_format(position, text, &format)
    }

    /// Inserts text at a position in an explicit format. Returns the position after
    /// the inserted text.
    pub fn insert_text_with_format(&mut self, position: usize, text: &str, format: &CharFormat) -> usize {
        self.normalize();
        let position = position.min(self.char_len());
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let segments: Vec<&str> = normalized.split('\n').collect();
        let (index, offset) = self.locate(position);
        if segments.len() == 1 {
            if !segments[0].is_empty() {
                let tail = self.paragraphs[index].split_runs_at(offset);
                self.paragraphs[index].runs.push(Run::new(segments[0], format.clone()));
                self.paragraphs[index].runs.extend(tail);
                self.paragraphs[index].normalize();
            }
            return position + segments[0].chars().count();
        }
        // Split the paragraph at the caret, then build the pieces between head and tail.
        let tail_runs = self.paragraphs[index].split_runs_at(offset);
        let props = self.paragraphs[index].clone();
        if !segments[0].is_empty() {
            self.paragraphs[index].runs.push(Run::new(segments[0], format.clone()));
        }
        let mut inserted: Vec<Paragraph> = Vec::new();
        for segment in &segments[1..segments.len() - 1] {
            let mut paragraph = Paragraph { runs: Vec::new(), ..props.clone() };
            if !segment.is_empty() {
                paragraph.runs.push(Run::new(*segment, format.clone()));
            }
            inserted.push(paragraph);
        }
        let mut last = Paragraph { runs: Vec::new(), ..props };
        if !segments[segments.len() - 1].is_empty() {
            last.runs.push(Run::new(segments[segments.len() - 1], format.clone()));
        }
        last.runs.extend(tail_runs);
        inserted.push(last);
        let count = inserted.len();
        self.paragraphs.splice(index + 1..index + 1, inserted);
        self.normalize();
        let _ = count;
        position + normalized.chars().count()
    }

    /// Deletes the characters in `start..end` (either order is accepted), joining the
    /// paragraphs at the ends into one that keeps the first paragraph's properties.
    /// Returns the position the deletion started at.
    pub fn delete_range(&mut self, start: usize, end: usize) -> usize {
        self.normalize();
        let (start, end) = (start.min(end), start.max(end));
        let end = end.min(self.char_len());
        let start = start.min(end);
        if start == end {
            return start;
        }
        let (first, first_offset) = self.locate(start);
        let (last, last_offset) = self.locate(end);
        if first == last {
            let tail = self.paragraphs[first].split_runs_at(end - start + first_offset);
            let _ = self.paragraphs[first].split_runs_at(first_offset);
            self.paragraphs[first].runs.extend(tail);
            self.paragraphs[first].normalize();
            return start;
        }
        let tail = self.paragraphs[last].split_runs_at(last_offset);
        let _ = self.paragraphs[first].split_runs_at(first_offset);
        self.paragraphs[first].runs.extend(tail);
        self.paragraphs.drain(first + 1..=last);
        self.normalize();
        start
    }

    /// Applies a formatting patch to every character in `start..end`, splitting runs
    /// at the boundaries so untouched text keeps its format exactly.
    pub fn apply_format(&mut self, start: usize, end: usize, patch: &FormatPatch) {
        self.normalize();
        let (start, end) = (start.min(end), start.max(end));
        let end = end.min(self.char_len());
        let start = start.min(end);
        if start == end {
            return;
        }
        let (first, first_offset) = self.locate(start);
        let (last, last_offset) = self.locate(end);
        for index in first..=last {
            let from = if index == first { first_offset } else { 0 };
            let to = if index == last { last_offset } else { self.paragraphs[index].char_len() };
            if from >= to {
                continue;
            }
            let tail = self.paragraphs[index].split_runs_at(to);
            let mut middle = self.paragraphs[index].split_runs_at(from);
            for run in &mut middle {
                patch.apply(&mut run.format);
            }
            self.paragraphs[index].runs.extend(middle);
            self.paragraphs[index].runs.extend(tail);
            self.paragraphs[index].normalize();
        }
    }

    /// The paragraphs a range touches, for paragraph-level commands. An empty range
    /// touches the paragraph the caret is in.
    fn paragraph_span(&self, start: usize, end: usize) -> (usize, usize) {
        let (start, end) = (start.min(end), start.max(end));
        let end = end.min(self.char_len());
        let (first, _) = self.locate(start.min(end));
        // A range ending exactly at a paragraph break does not touch the next one.
        let (last, last_offset) = self.locate(end);
        let last = if end > start && last_offset == 0 && last > first { last - 1 } else { last };
        (first, last)
    }

    /// Sets the alignment of every paragraph the range touches.
    pub fn set_alignment(&mut self, start: usize, end: usize, alignment: Alignment) {
        self.normalize();
        let (first, last) = self.paragraph_span(start, end);
        for paragraph in &mut self.paragraphs[first..=last] {
            paragraph.alignment = alignment;
        }
    }

    /// Sets the list kind of every paragraph the range touches.
    pub fn set_list(&mut self, start: usize, end: usize, list: ListKind) {
        self.normalize();
        let (first, last) = self.paragraph_span(start, end);
        for paragraph in &mut self.paragraphs[first..=last] {
            paragraph.list = list;
            if list != ListKind::None && paragraph.left_indent_twips == 0 && paragraph.first_line_indent_twips == 0 {
                // The hanging indent WordPad's bullet button gives the paragraph.
                paragraph.left_indent_twips = 720;
                paragraph.first_line_indent_twips = -360;
            }
        }
    }
}

// --------------------------------------------------------------------------- RTF writing

impl Document {
    /// Writes the document as RTF in the subset this module reads back, so
    /// `Document::from_rtf(doc.to_rtf().as_bytes())` reproduces `doc` exactly (after
    /// normalization). The output is pure ASCII: anything outside it is written as a
    /// `\uN` escape, so it can travel through any text channel unchanged.
    pub fn to_rtf(&self) -> String {
        let mut doc = self.clone();
        doc.normalize();
        // Font and colour tables, in order of first use. Colour index 0 is the
        // automatic colour, so real colours start at 1.
        let mut fonts: Vec<String> = Vec::new();
        let mut colors: Vec<Rgb> = Vec::new();
        for paragraph in &doc.paragraphs {
            for run in &paragraph.runs {
                if !fonts.contains(&run.format.font) {
                    fonts.push(run.format.font.clone());
                }
                if let Some(color) = run.format.color {
                    if !colors.contains(&color) {
                        colors.push(color);
                    }
                }
            }
        }
        if fonts.is_empty() {
            fonts.push(DEFAULT_FONT.to_string());
        }
        let mut out = String::from("{\\rtf1\\ansi\\ansicpg1252\\deff0");
        out.push_str("{\\fonttbl");
        for (index, font) in fonts.iter().enumerate() {
            out.push_str(&format!("{{\\f{index}\\fnil\\fcharset0 {};}}", escape_rtf_text(font)));
        }
        out.push('}');
        out.push_str("{\\colortbl;");
        for color in &colors {
            out.push_str(&format!("\\red{}\\green{}\\blue{};", color.red, color.green, color.blue));
        }
        out.push('}');
        out.push_str("\\viewkind4\\uc1");
        for paragraph in &doc.paragraphs {
            out.push_str("\n\\pard");
            out.push_str(match paragraph.alignment {
                Alignment::Left => "\\ql",
                Alignment::Center => "\\qc",
                Alignment::Right => "\\qr",
                Alignment::Justify => "\\qj",
            });
            if paragraph.left_indent_twips != 0 {
                out.push_str(&format!("\\li{}", paragraph.left_indent_twips));
            }
            if paragraph.first_line_indent_twips != 0 {
                out.push_str(&format!("\\fi{}", paragraph.first_line_indent_twips));
            }
            if paragraph.space_before_twips != 0 {
                out.push_str(&format!("\\sb{}", paragraph.space_before_twips));
            }
            if paragraph.space_after_twips != 0 {
                out.push_str(&format!("\\sa{}", paragraph.space_after_twips));
            }
            match paragraph.list {
                ListKind::None => {}
                // The classic paragraph-numbering group WordPad writes; the bullet or
                // number itself is regenerated by the reader, never stored as text.
                ListKind::Bullet => {
                    out.push_str("{\\pntext\\pnlvlblt\\pnf1\\pnindent0{\\pntxtb\\'b7}}")
                }
                ListKind::Number => {
                    out.push_str("{\\pntext\\pnlvlbody\\pnf0\\pnindent0\\pndec{\\pntxta.}}")
                }
            }
            for run in &paragraph.runs {
                let format = &run.format;
                let font = fonts.iter().position(|name| name == &format.font).unwrap_or(0);
                let color =
                    format.color.map_or(0, |color| colors.iter().position(|c| *c == color).map_or(0, |i| i + 1));
                out.push_str(&format!(
                    "\\f{font}\\fs{}{}{}{}\\cf{color} ",
                    format.size_half_points,
                    if format.bold { "\\b" } else { "\\b0" },
                    if format.italic { "\\i" } else { "\\i0" },
                    if format.underline { "\\ul" } else { "\\ulnone" },
                ));
                if format.strikethrough {
                    out.push_str("\\strike ");
                } else {
                    out.push_str("\\strike0 ");
                }
                out.push_str(&escape_rtf_text(&run.text));
            }
            out.push_str("\\par");
        }
        out.push_str("\n}\n");
        out
    }
}

/// Escapes text for an RTF body: the three structural characters, tabs and soft line
/// breaks as control words, everything non-ASCII as `\uN` (with a `?` fallback byte
/// for readers without Unicode, matching `\uc1`), surrogate pairs above the BMP.
fn escape_rtf_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\t' => out.push_str("\\tab "),
            '\n' => out.push_str("\\line "),
            '\r' => {}
            ch if (' '..='~').contains(&ch) => out.push(ch),
            ch => {
                let mut units = [0u16; 2];
                for unit in ch.encode_utf16(&mut units) {
                    // RTF counts \uN as a signed 16-bit value.
                    out.push_str(&format!("\\u{}?", *unit as i16));
                }
            }
        }
    }
    out
}

// --------------------------------------------------------------------------- RTF reading

/// Why an RTF file could not be read. The reader is tolerant about formatting it does
/// not know; these are the failures that mean the bytes are not RTF at all, or are
/// cut short.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RtfError {
    /// The input does not start with `{\rtf`, so it is not an RTF document.
    NotRtf,
    /// A group was opened and never closed (or closed once too often).
    UnbalancedBraces,
    /// A `\'hh` escape was not followed by two hex digits.
    BadHexEscape,
}

impl core::fmt::Display for RtfError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::NotRtf => "not an RTF document",
            Self::UnbalancedBraces => "unbalanced braces in RTF document",
            Self::BadHexEscape => "bad \\'hh escape in RTF document",
        })
    }
}

impl std::error::Error for RtfError {}

/// One lexical piece of an RTF file.
#[derive(Clone, Debug, PartialEq)]
enum Token {
    Open,
    Close,
    /// A control word: letters, with an optional signed argument.
    Control(String, Option<i32>),
    /// A control symbol: `\` followed by one non-letter, e.g. `\\`, `\~`, `\*`.
    Symbol(u8),
    /// A `\'hh` byte, still in the document's code page (read as Windows-1252).
    HexByte(u8),
    /// Literal text, already decoded from Windows-1252, structural characters removed.
    Text(String),
}

fn tokenize_rtf(input: &[u8]) -> Result<Vec<Token>, RtfError> {
    let mut tokens = Vec::new();
    let mut index = 0;
    let mut text = String::new();
    let flush = |text: &mut String, tokens: &mut Vec<Token>| {
        if !text.is_empty() {
            tokens.push(Token::Text(std::mem::take(text)));
        }
    };
    while index < input.len() {
        match input[index] {
            b'{' => {
                flush(&mut text, &mut tokens);
                tokens.push(Token::Open);
                index += 1;
            }
            b'}' => {
                flush(&mut text, &mut tokens);
                tokens.push(Token::Close);
                index += 1;
            }
            b'\\' => {
                flush(&mut text, &mut tokens);
                index += 1;
                let Some(&next) = input.get(index) else { return Err(RtfError::UnbalancedBraces) };
                if next == b'\'' {
                    let digits = input.get(index + 1..index + 3).ok_or(RtfError::BadHexEscape)?;
                    let hex = |byte: u8| (byte as char).to_digit(16).map(|d| d as u8);
                    let (Some(high), Some(low)) = (hex(digits[0]), hex(digits[1])) else {
                        return Err(RtfError::BadHexEscape);
                    };
                    tokens.push(Token::HexByte(high * 16 + low));
                    index += 3;
                } else if next.is_ascii_alphabetic() {
                    let start = index;
                    while index < input.len() && input[index].is_ascii_alphabetic() {
                        index += 1;
                    }
                    let name = String::from_utf8_lossy(&input[start..index]).into_owned();
                    // An optional signed argument, then one optional space delimiter
                    // that belongs to the control word, not to the text.
                    let arg_start = index;
                    if input.get(index) == Some(&b'-') {
                        index += 1;
                    }
                    while index < input.len() && input[index].is_ascii_digit() {
                        index += 1;
                    }
                    let arg = if index > arg_start && !(index == arg_start + 1 && input[arg_start] == b'-') {
                        String::from_utf8_lossy(&input[arg_start..index]).parse::<i32>().ok()
                    } else {
                        if index == arg_start + 1 {
                            index = arg_start; // a lone '-' was text, not an argument
                        }
                        None
                    };
                    if input.get(index) == Some(&b' ') {
                        index += 1;
                    }
                    tokens.push(Token::Control(name, arg));
                } else {
                    tokens.push(Token::Symbol(next));
                    index += 1;
                }
            }
            // Raw line breaks in the source are layout, never document text.
            b'\r' | b'\n' => index += 1,
            byte => {
                text.push(decode_cp1252(byte));
                index += 1;
            }
        }
    }
    flush(&mut text, &mut tokens);
    Ok(tokens)
}

/// Decodes one Windows-1252 byte (the `\ansicpg1252` WordPad writes). Bytes undefined
/// in the code page decode to the matching C1 control, as Windows itself maps them.
fn decode_cp1252(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{02C6}',
        '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}', '\u{0090}', '\u{2018}',
        '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}',
        '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
    ];
    match byte {
        0x80..=0x9F => HIGH[(byte - 0x80) as usize],
        _ => byte as char,
    }
}

/// Character formatting while parsing, with font and colour still table indexes; they
/// are resolved to names and RGB values once the whole file (tables included) is read.
#[derive(Clone, Debug)]
struct ParseFormat {
    bold: bool,
    italic: bool,
    underline: bool,
    strikethrough: bool,
    font: usize,
    size_half_points: u16,
    color: Option<usize>,
}

impl ParseFormat {
    fn plain(default_font: usize) -> Self {
        // \plain resets to the document default font at 12 pt (\fs24), the RTF default.
        Self {
            bold: false,
            italic: false,
            underline: false,
            strikethrough: false,
            font: default_font,
            size_half_points: 24,
            color: None,
        }
    }
}

/// What a group is for, decided by its first token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GroupKind {
    Body,
    /// A destination outside the subset: its contents are dropped.
    Skip,
    FontTable,
    ColorTable,
    /// Paragraph numbering (`\pntext` / `\pn`): capture the list kind, drop the text.
    Numbering,
}

/// One open group on the parser stack.
struct Frame {
    kind: GroupKind,
    /// The character format to restore when the group closes.
    saved_format: ParseFormat,
    /// Whether the group's first token has been seen (and its kind decided).
    started: bool,
    /// Inside a font table: the `\fN` being defined and its name so far.
    font_index: Option<usize>,
    font_name: String,
    /// Inside a colour table: the entry being built.
    color: (u8, u8, u8),
}

/// Destinations whose contents are not document text in this subset.
const SKIP_DESTINATIONS: &[&str] = &[
    "info", "pict", "object", "stylesheet", "listtable", "listoverridetable", "header", "headerl", "headerr",
    "headerf", "footer", "footerl", "footerr", "footerf", "footnote", "annotation", "fldinst", "datafield",
    "themedata", "colorschememapping", "latentstyles", "rsidtbl", "generator", "filetbl", "revtbl", "pgptbl",
    "fontemb", "keycode", "bkmkstart", "bkmkend", "xmlnstbl", "wgrffmtfilter", "datastore", "mmathPr", "listtext",
    "nonesttables", "panose", "falt",
];

impl Document {
    /// Reads an RTF document in the subset described at the top of this module.
    /// Unknown formatting is ignored and unknown destinations are skipped, so files
    /// from WordPad and Word both open; only non-RTF input, cut-short groups and bad
    /// `\'hh` escapes are errors.
    pub fn from_rtf(input: &[u8]) -> Result<Self, RtfError> {
        let tokens = tokenize_rtf(input)?;
        let is_rtf = matches!(tokens.first(), Some(Token::Open))
            && matches!(tokens.get(1), Some(Token::Control(name, _)) if name == "rtf");
        if !is_rtf {
            return Err(RtfError::NotRtf);
        }
        let mut parser = RtfParser {
            fonts: Vec::new(),
            colors: Vec::new(),
            default_font: 0,
            unicode_skip: 1,
            skip_fallback: 0,
            pending_surrogate: None,
            format: ParseFormat::plain(0),
            paragraph: Paragraph::default(),
            runs: Vec::new(),
            paragraphs: Vec::new(),
        };
        let mut stack: Vec<Frame> = Vec::new();
        for token in &tokens {
            match token {
                Token::Open => stack.push(Frame {
                    kind: GroupKind::Body,
                    saved_format: parser.format.clone(),
                    started: false,
                    font_index: None,
                    font_name: String::new(),
                    color: (0, 0, 0),
                }),
                Token::Close => {
                    let Some(frame) = stack.pop() else { return Err(RtfError::UnbalancedBraces) };
                    parser.format = frame.saved_format;
                    if frame.kind == GroupKind::FontTable {
                        parser.commit_font(frame.font_index, &frame.font_name);
                    }
                }
                _ => {
                    let parent_kind = if stack.len() > 1 { Some(stack[stack.len() - 2].kind) } else { None };
                    let Some(frame) = stack.last_mut() else {
                        // Text outside any group: only layout around the document.
                        continue;
                    };
                    if !frame.started {
                        frame.started = true;
                        frame.kind = match token {
                            Token::Symbol(b'*') => GroupKind::Skip,
                            Token::Control(name, _) if name == "fonttbl" => GroupKind::FontTable,
                            Token::Control(name, _) if name == "colortbl" => GroupKind::ColorTable,
                            Token::Control(name, _) if name == "pntext" || name == "pn" => GroupKind::Numbering,
                            Token::Control(name, _) if SKIP_DESTINATIONS.contains(&name.as_str()) => GroupKind::Skip,
                            _ => GroupKind::Body,
                        };
                        // A subgroup of a skipped destination stays skipped, and a
                        // font entry subgroup still belongs to the font table.
                        if let Some(parent) = parent_kind {
                            match parent {
                                GroupKind::Skip | GroupKind::Numbering => {
                                    if frame.kind == GroupKind::Body {
                                        frame.kind = parent;
                                    }
                                }
                                GroupKind::FontTable if frame.kind == GroupKind::Body => {
                                    frame.kind = GroupKind::FontTable;
                                }
                                _ => {}
                            }
                        }
                        let destination_name = matches!(token, Token::Symbol(b'*'))
                            || matches!(token, Token::Control(name, _)
                                if matches!(name.as_str(), "fonttbl" | "colortbl" | "pntext" | "pn")
                                    || SKIP_DESTINATIONS.contains(&name.as_str()));
                        if destination_name {
                            continue;
                        }
                    }
                    match frame.kind {
                        GroupKind::Skip => {}
                        GroupKind::Numbering => {
                            if let Token::Control(name, _) = token {
                                match name.as_str() {
                                    "pnlvlblt" => parser.paragraph.list = ListKind::Bullet,
                                    "pndec" | "pnucrm" | "pnlcrm" | "pnucltr" | "pnlcltr" | "pnlvlbody" => {
                                        if parser.paragraph.list == ListKind::None {
                                            parser.paragraph.list = ListKind::Number;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        GroupKind::FontTable => match token {
                            Token::Control(name, arg) if name == "f" => {
                                parser.commit_font(frame.font_index, &frame.font_name);
                                frame.font_index = arg.map(|n| n.max(0) as usize);
                                frame.font_name.clear();
                            }
                            Token::Text(text) => {
                                for part in text.split(';') {
                                    if part.is_empty() && text.contains(';') {
                                        parser.commit_font(frame.font_index, &frame.font_name);
                                        frame.font_index = None;
                                        frame.font_name.clear();
                                    } else {
                                        frame.font_name.push_str(part);
                                    }
                                }
                            }
                            Token::HexByte(byte) => frame.font_name.push(decode_cp1252(*byte)),
                            Token::Control(name, arg) if name == "u" => {
                                if let Some(ch) = arg.and_then(|n| char::from_u32(n as i16 as u16 as u32)) {
                                    frame.font_name.push(ch);
                                }
                            }
                            _ => {}
                        },
                        GroupKind::ColorTable => match token {
                            Token::Control(name, arg) => {
                                let value = arg.unwrap_or(0).clamp(0, 255) as u8;
                                match name.as_str() {
                                    "red" => frame.color.0 = value,
                                    "green" => frame.color.1 = value,
                                    "blue" => frame.color.2 = value,
                                    _ => {}
                                }
                            }
                            Token::Text(text) => {
                                for _ in text.matches(';') {
                                    parser.colors.push(Some(Rgb::new(frame.color.0, frame.color.1, frame.color.2)));
                                    frame.color = (0, 0, 0);
                                }
                            }
                            _ => {}
                        },
                        GroupKind::Body => parser.body_token(token),
                    }
                }
            }
        }
        if !stack.is_empty() {
            return Err(RtfError::UnbalancedBraces);
        }
        parser.finish_paragraph(true);
        // Resolve font indexes and colour indexes into the public model. Colour
        // index 0 is the automatic colour; the table's first entry is that slot.
        let paragraphs = parser
            .paragraphs
            .into_iter()
            .map(|(mut paragraph, runs)| {
                paragraph.runs = runs
                    .into_iter()
                    .map(|(text, format)| Run {
                        text,
                        format: CharFormat {
                            bold: format.bold,
                            italic: format.italic,
                            underline: format.underline,
                            strikethrough: format.strikethrough,
                            font: parser
                                .fonts
                                .get(format.font)
                                .cloned()
                                .flatten()
                                .unwrap_or_else(|| DEFAULT_FONT.to_string()),
                            size_half_points: format.size_half_points,
                            color: format.color.and_then(|index| parser.colors.get(index).copied().flatten()),
                        },
                    })
                    .collect();
                paragraph.normalize();
                paragraph
            })
            .collect::<Vec<_>>();
        let mut document = Self { paragraphs };
        document.normalize();
        Ok(document)
    }
}

/// The parser's working state while walking tokens.
struct RtfParser {
    fonts: Vec<Option<String>>,
    /// Colour table entries; entry 0 is the automatic colour (`None` in the model,
    /// stored here as whatever the table said and ignored at resolution).
    colors: Vec<Option<Rgb>>,
    default_font: usize,
    /// `\ucN`: fallback characters to skip after each `\uN`.
    unicode_skip: usize,
    skip_fallback: usize,
    pending_surrogate: Option<u16>,
    format: ParseFormat,
    paragraph: Paragraph,
    runs: Vec<(String, ParseFormat)>,
    paragraphs: Vec<(Paragraph, Vec<(String, ParseFormat)>)>,
}

impl RtfParser {
    fn commit_font(&mut self, index: Option<usize>, name: &str) {
        let (Some(index), name) = (index, name.trim()) else { return };
        if name.is_empty() {
            return;
        }
        if self.fonts.len() <= index {
            self.fonts.resize(index + 1, None);
        }
        self.fonts[index] = Some(name.to_string());
    }

    fn push_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        match self.runs.last_mut() {
            Some((last, format)) if format.bold == self.format.bold
                && format.italic == self.format.italic
                && format.underline == self.format.underline
                && format.strikethrough == self.format.strikethrough
                && format.font == self.format.font
                && format.size_half_points == self.format.size_half_points
                && format.color == self.format.color =>
            {
                last.push_str(text);
            }
            _ => self.runs.push((text.to_string(), self.format.clone())),
        }
    }

    /// Ends the current paragraph. At the end of the file (`last`), a trailing empty
    /// paragraph left by a final `\par` is dropped, but a document that is only that
    /// paragraph keeps it.
    fn finish_paragraph(&mut self, last: bool) {
        if last && self.runs.is_empty() && !self.paragraphs.is_empty() {
            return;
        }
        // Paragraph properties carry over a \par until the next \pard, as RTF has it.
        let paragraph = self.paragraph.clone();
        let runs = std::mem::take(&mut self.runs);
        self.paragraphs.push((paragraph, runs));
    }

    fn body_token(&mut self, token: &Token) {
        match token {
            Token::Text(text) => {
                let mut rest = text.as_str();
                if self.skip_fallback > 0 {
                    let skipped: usize = rest.chars().take(self.skip_fallback).map(char::len_utf8).sum();
                    self.skip_fallback -= rest.chars().take(self.skip_fallback).count();
                    rest = &rest[skipped..];
                }
                if !rest.is_empty() {
                    self.flush_surrogate();
                    self.push_text(rest);
                }
            }
            Token::HexByte(byte) => {
                if self.skip_fallback > 0 {
                    self.skip_fallback -= 1;
                    return;
                }
                self.flush_surrogate();
                self.push_text(&decode_cp1252(*byte).to_string());
            }
            Token::Symbol(symbol) => {
                self.flush_surrogate();
                match symbol {
                    b'\\' => self.push_text("\\"),
                    b'{' => self.push_text("{"),
                    b'}' => self.push_text("}"),
                    b'~' => self.push_text("\u{00A0}"),
                    b'-' => self.push_text("\u{00AD}"),
                    b'_' => self.push_text("\u{2011}"),
                    b'*' => {} // a \* that was not a destination marker
                    _ => {}
                }
            }
            Token::Control(name, arg) => self.control(name, *arg),
            Token::Open | Token::Close => unreachable!("groups are handled by the caller"),
        }
    }

    /// A high surrogate not followed by its low half becomes the replacement character.
    fn flush_surrogate(&mut self) {
        if self.pending_surrogate.take().is_some() {
            self.push_text("\u{FFFD}");
        }
    }

    fn control(&mut self, name: &str, arg: Option<i32>) {
        let on = arg != Some(0);
        match name {
            "par" | "sect" | "page" => {
                self.flush_surrogate();
                self.finish_paragraph(false);
            }
            "line" => {
                self.flush_surrogate();
                self.push_text("\n");
            }
            "tab" => {
                self.flush_surrogate();
                self.push_text("\t");
            }
            "pard" => {
                let list = ListKind::None;
                self.paragraph = Paragraph { list, ..Paragraph::default() };
            }
            "plain" => self.format = ParseFormat::plain(self.default_font),
            "deff" => {
                self.default_font = arg.unwrap_or(0).max(0) as usize;
                self.format.font = self.default_font;
            }
            "uc" => self.unicode_skip = arg.unwrap_or(1).max(0) as usize,
            "b" => self.format.bold = on,
            "i" => self.format.italic = on,
            "ul" => self.format.underline = on,
            "ulnone" => self.format.underline = false,
            "strike" => self.format.strikethrough = on,
            "f" => self.format.font = arg.unwrap_or(0).max(0) as usize,
            "fs" => {
                if let Some(size) = arg {
                    self.format.size_half_points = size.clamp(1, i32::from(u16::MAX)) as u16;
                }
            }
            "cf" => {
                self.format.color = match arg {
                    Some(index) if index > 0 => Some(index as usize),
                    _ => None,
                }
            }
            "ql" => self.paragraph.alignment = Alignment::Left,
            "qc" => self.paragraph.alignment = Alignment::Center,
            "qr" => self.paragraph.alignment = Alignment::Right,
            "qj" => self.paragraph.alignment = Alignment::Justify,
            "li" => self.paragraph.left_indent_twips = arg.unwrap_or(0),
            "fi" => self.paragraph.first_line_indent_twips = arg.unwrap_or(0),
            "sb" => self.paragraph.space_before_twips = arg.unwrap_or(0),
            "sa" => self.paragraph.space_after_twips = arg.unwrap_or(0),
            "u" => {
                let Some(value) = arg else { return };
                let unit = value as i16 as u16;
                self.skip_fallback = self.unicode_skip;
                if (0xD800..0xDC00).contains(&unit) {
                    self.flush_surrogate();
                    self.pending_surrogate = Some(unit);
                } else if (0xDC00..0xE000).contains(&unit) {
                    match self.pending_surrogate.take() {
                        Some(high) => {
                            let scalar = 0x10000 + ((u32::from(high) - 0xD800) << 10) + (u32::from(unit) - 0xDC00);
                            if let Some(ch) = char::from_u32(scalar) {
                                self.push_text(&ch.to_string());
                            }
                        }
                        None => self.push_text("\u{FFFD}"),
                    }
                } else {
                    self.flush_surrogate();
                    if let Some(ch) = char::from_u32(u32::from(unit)) {
                        self.push_text(&ch.to_string());
                    }
                }
            }
            "bullet" => self.push_text("\u{2022}"),
            "endash" => self.push_text("\u{2013}"),
            "emdash" => self.push_text("\u{2014}"),
            "lquote" => self.push_text("\u{2018}"),
            "rquote" => self.push_text("\u{2019}"),
            "ldblquote" => self.push_text("\u{201C}"),
            "rdblquote" => self.push_text("\u{201D}"),
            // Everything else (view settings, section properties, character styles,
            // table controls, …) is outside the subset and ignored.
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bold() -> CharFormat {
        CharFormat { bold: true, ..CharFormat::default() }
    }

    /// A document exercising every feature the model holds.
    fn rich_document() -> Document {
        let mut doc = Document::from_plain_text("Title\nplain bold red\ncentered\none\ntwo\nlast");
        doc.apply_format(0, 5, &FormatPatch { bold: Some(true), size_half_points: Some(32), ..Default::default() });
        doc.apply_format(12, 16, &FormatPatch::bold(true));
        doc.apply_format(
            17,
            20,
            &FormatPatch {
                italic: Some(true),
                underline: Some(true),
                font: Some("Georgia".into()),
                color: Some(Some(Rgb::RED)),
                ..Default::default()
            },
        );
        doc.set_alignment(21, 29, Alignment::Center);
        doc.set_list(30, 37, ListKind::Number);
        doc.paragraphs[5].alignment = Alignment::Justify;
        doc.paragraphs[5].space_after_twips = 200;
        doc.normalize();
        doc
    }

    #[test]
    fn plain_text_import_and_export() {
        let doc = Document::from_plain_text("one\r\ntwo\rthree\n");
        assert_eq!(doc.paragraphs.len(), 3);
        assert_eq!(doc.to_plain_text(), "one\ntwo\nthree");
        assert_eq!(doc.char_len(), 13);
        assert_eq!(Document::from_plain_text("").paragraphs.len(), 1);
        assert!(Document::new().is_empty());
        assert_eq!(Document::new().to_plain_text(), "");
    }

    #[test]
    fn insert_inherits_format_and_splits_paragraphs() {
        let mut doc = Document::from_plain_text("hello world");
        doc.apply_format(0, 5, &FormatPatch::bold(true));
        let caret = doc.insert_text(5, " brave");
        assert_eq!(caret, 11);
        assert_eq!(doc.to_plain_text(), "hello brave world");
        // Inserted at the end of the bold run, so it is bold; the rest is not.
        assert_eq!(doc.paragraphs[0].runs.len(), 2);
        assert_eq!(doc.paragraphs[0].runs[0].text, "hello brave");
        assert!(doc.paragraphs[0].runs[0].format.bold);
        let caret = doc.insert_text(11, "\nnew line");
        assert_eq!(caret, 20);
        assert_eq!(doc.paragraphs.len(), 2);
        assert_eq!(doc.to_plain_text(), "hello brave\nnew line world");
    }

    #[test]
    fn insert_with_explicit_format_and_list_continuation() {
        let mut doc = Document::from_plain_text("first\nsecond");
        doc.set_list(0, 12, ListKind::Bullet);
        doc.insert_text(5, "\ninserted");
        assert_eq!(doc.paragraphs.len(), 3);
        assert!(doc.paragraphs.iter().all(|p| p.list == ListKind::Bullet));
        assert_eq!(doc.paragraphs[1].left_indent_twips, 720);
        let red = CharFormat { color: Some(Rgb::RED), ..CharFormat::default() };
        doc.insert_text_with_format(0, ">> ", &red);
        assert_eq!(doc.paragraphs[0].runs[0].format.color, Some(Rgb::RED));
        assert_eq!(doc.paragraphs[0].runs[1].text, "first");
    }

    #[test]
    fn delete_keeps_surviving_runs_and_joins_paragraphs() {
        let mut doc = Document::from_plain_text("keep DROP keep\nsecond para");
        doc.apply_format(10, 14, &FormatPatch::bold(true));
        doc.delete_range(5, 10);
        assert_eq!(doc.to_plain_text(), "keep keep\nsecond para");
        assert!(doc.paragraphs[0].runs.iter().any(|run| run.text == "keep" && run.format.bold));
        // Deleting across the break joins into the first paragraph's properties.
        doc.set_alignment(0, 4, Alignment::Right);
        doc.delete_range(9, 16);
        assert_eq!(doc.paragraphs.len(), 1);
        assert_eq!(doc.to_plain_text(), "keep keep para");
        assert_eq!(doc.paragraphs[0].alignment, Alignment::Right);
        // Out-of-range and reversed ranges are clamped, not panics.
        doc.delete_range(999, 3);
        assert_eq!(doc.to_plain_text(), "kee");
    }

    #[test]
    fn apply_format_splits_runs_at_boundaries() {
        let mut doc = Document::from_plain_text("abcdefghij");
        doc.apply_format(3, 7, &FormatPatch::italic(true));
        let runs = &doc.paragraphs[0].runs;
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[1].text, "defg");
        assert!(runs[1].format.italic && !runs[0].format.italic && !runs[2].format.italic);
        doc.apply_format(3, 7, &FormatPatch::italic(false));
        assert_eq!(doc.paragraphs[0].runs.len(), 1, "same-format neighbours merge again");
        assert_eq!(doc.format_at(0), CharFormat::default());
    }

    #[test]
    fn numbered_list_counts_consecutive_paragraphs() {
        let mut doc = Document::from_plain_text("a\nb\nc\nd\ne");
        doc.set_list(0, 5, ListKind::Number);
        doc.set_list(8, 9, ListKind::Number);
        assert_eq!(doc.list_number(0), Some(1));
        assert_eq!(doc.list_number(2), Some(3));
        assert_eq!(doc.list_number(3), None);
        assert_eq!(doc.list_number(4), Some(1));
        assert_eq!(doc.list_number(99), None);
    }

    #[test]
    fn rtf_round_trip_rich_document() {
        let doc = rich_document();
        let rtf = doc.to_rtf();
        assert!(rtf.is_ascii());
        let back = Document::from_rtf(rtf.as_bytes()).expect("our own RTF reads back");
        assert_eq!(back, doc);
        // Writing the result again is byte-identical: the subset is stable.
        assert_eq!(back.to_rtf(), rtf);
    }

    #[test]
    fn rtf_round_trip_escapes_and_unicode() {
        let mut doc = Document::from_plain_text("braces { } back\\slash tab\there");
        doc.insert_text(doc.char_len(), "\nSão Paulo — “aspas” € 😀");
        let back = Document::from_rtf(doc.to_rtf().as_bytes()).unwrap();
        assert_eq!(back, doc);
        assert!(back.to_plain_text().contains("😀"), "surrogate pair survives");
    }

    #[test]
    fn rtf_reads_wordpad_style_file() {
        // Shaped like a file the Vista/7 WordPad writes: font and colour tables, an
        // info group to skip, \pard\plain paragraphs, \'hh and \u escapes.
        let rtf = concat!(
            "{\\rtf1\\ansi\\ansicpg1252\\deff0{\\fonttbl{\\f0\\fnil\\fcharset0 Calibri;}",
            "{\\f1\\fnil\\fcharset0 Georgia;}}",
            "{\\colortbl ;\\red255\\green0\\blue0;}",
            "{\\*\\generator Riched20 6.3.9600}\\viewkind4\\uc1",
            "\\pard\\sa200\\sl276\\slmult1\\qc\\f0\\fs22 Hello \\b bold\\b0  and \\cf1\\f1\\fs24 red\\cf0\\f0\\fs22\\par",
            "\\pard\\sa200\\ql S\\'e3o \\u8212? dash\\par",
            "\\pard{\\pntext\\pnlvlblt\\pnf1\\pnindent0{\\pntxtb\\'b7}}\\fi-360\\li720\\sa200 bullet item\\par",
            "}\n",
        );
        let doc = Document::from_rtf(rtf.as_bytes()).unwrap();
        assert_eq!(doc.paragraphs.len(), 3);
        assert_eq!(doc.paragraphs[0].alignment, Alignment::Center);
        assert_eq!(doc.paragraphs[0].text(), "Hello bold and red");
        let runs = &doc.paragraphs[0].runs;
        assert!(runs.iter().any(|run| run.text == "bold" && run.format.bold));
        let red = runs.iter().find(|run| run.text == "red").expect("red run");
        assert_eq!(red.format.color, Some(Rgb::RED));
        assert_eq!(red.format.font, "Georgia");
        assert_eq!(red.format.size_half_points, 24);
        assert_eq!(doc.paragraphs[1].text(), "São — dash");
        assert_eq!(doc.paragraphs[2].list, ListKind::Bullet);
        assert_eq!(doc.paragraphs[2].text(), "bullet item");
        assert_eq!(doc.paragraphs[2].left_indent_twips, 720);
    }

    #[test]
    fn rtf_skips_unknown_destinations_and_keeps_text() {
        let rtf = concat!(
            "{\\rtf1\\ansi{\\info{\\title Secret}{\\author Someone}}",
            "{\\pict\\pngblip 89504e47}\\pard visible {\\*\\bkmkstart x}text\\par}",
        );
        let doc = Document::from_rtf(rtf.as_bytes()).unwrap();
        assert_eq!(doc.to_plain_text(), "visible text");
    }

    #[test]
    fn rtf_group_scopes_formatting() {
        let rtf = "{\\rtf1\\ansi\\pard plain {\\b bold {\\i both} bold again} plain\\par}";
        let doc = Document::from_rtf(rtf.as_bytes()).unwrap();
        assert_eq!(doc.to_plain_text(), "plain bold both bold again plain");
        let runs = &doc.paragraphs[0].runs;
        assert!(runs.iter().any(|r| r.text == "both" && r.format.bold && r.format.italic));
        assert!(runs.iter().any(|r| r.text == " bold again" && r.format.bold && !r.format.italic));
        assert!(runs.last().unwrap().format == CharFormat { size_half_points: 24, ..CharFormat::default() });
    }

    #[test]
    fn rtf_paragraph_properties_carry_until_pard() {
        let rtf = "{\\rtf1\\ansi\\pard\\qc one\\par two\\par\\pard\\ql three\\par}";
        let doc = Document::from_rtf(rtf.as_bytes()).unwrap();
        assert_eq!(doc.paragraphs[0].alignment, Alignment::Center);
        assert_eq!(doc.paragraphs[1].alignment, Alignment::Center);
        assert_eq!(doc.paragraphs[2].alignment, Alignment::Left);
    }

    #[test]
    fn rtf_errors_are_reported_not_panicked() {
        assert_eq!(Document::from_rtf(b"hello"), Err(RtfError::NotRtf));
        assert_eq!(Document::from_rtf(b""), Err(RtfError::NotRtf));
        assert_eq!(Document::from_rtf(b"{\\rtf1\\pard never closed"), Err(RtfError::UnbalancedBraces));
        assert_eq!(Document::from_rtf(b"{\\rtf1\\pard bad \\'zz}"), Err(RtfError::BadHexEscape));
    }

    #[test]
    fn rtf_empty_document_round_trips() {
        let doc = Document::new();
        let back = Document::from_rtf(doc.to_rtf().as_bytes()).unwrap();
        assert_eq!(back, doc);
        let doc = Document::from_rtf(b"{\\rtf1\\ansi\\pard\\par}").unwrap();
        assert_eq!(doc.paragraphs.len(), 1);
        assert!(doc.is_empty());
    }

    #[test]
    fn format_size_points_converts() {
        let mut format = CharFormat::default();
        assert_eq!(format.size_points(), 11.0);
        format.set_size_points(10.5);
        assert_eq!(format.size_half_points, 21);
        format.set_size_points(0.0);
        assert_eq!(format.size_half_points, 2);
        let _ = bold();
    }
}

// ---- The window -------------------------------------------------------------------------
//
// The classic WordPad window as a control kit form: menu bar, formatting
// toolbar, the page, and a status bar, editing the [`Document`] above. The
// host owns files (Open/Save dialogs, reading and writing RTF or plain text)
// and the clipboard; this form owns the caret, the selection, undo and every
// formatting command, and asks the host through `Part::Ask` for the rest.
//
// Painting honesty: bold, underline, strikethrough, colour, alignment and
// lists paint as they will save. The font family, the point size and italic
// are kept exactly in the document (and in the RTF) but paint in the look's
// own letters at its size — the form has only the regular and bold faces the
// host hands it. That limit is stated here rather than hidden.

use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{Effect, Form, Key, Mods, Pointer, Press};
use crate::paint::{Mark, Menu, MenuEntry};
use crate::text::{Fonts, split_access_key};
use crate::theme::{Era, Theme, rgb};
use crate::window::{self, ButtonLook, Frame as WindowFrame, TitleButton, TitleLook};

/// The menu bar's titles.
pub const MENUS: [&str; 5] = ["&File", "&Edit", "&View", "F&ormat", "&Help"];
/// The fonts the toolbar's font box cycles through.
pub const FONTS: [&str; 8] = [
    "Calibri", "Arial", "Times New Roman", "Courier New", "Verdana", "Georgia", "Comic Sans MS", "Segoe UI",
];
/// The sizes the toolbar's size box cycles through, in points.
pub const SIZES: [u16; 12] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36];
/// The colours the toolbar's colour button cycles through (`None`: automatic).
pub const COLORS: [Option<Rgb>; 8] = [
    None,
    Some(Rgb::BLACK),
    Some(Rgb::RED),
    Some(Rgb::BLUE),
    Some(Rgb::GREEN),
    Some(Rgb::new(128, 0, 128)),
    Some(Rgb::new(255, 128, 0)),
    Some(Rgb::new(128, 128, 128)),
];

const SIZE: (i32, i32) = (840, 640);
const TOOLBAR_H: i32 = 30;
const STATUS_H: i32 = 22;
const SCROLL_W: i32 = 16;
const MARGIN: i32 = 36;

/// What the menus and keys ask for. Editing and formatting commands the form
/// carries out itself ([`WordPadWindow::command`] returns true); file and
/// clipboard commands are the host's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    New,
    Open,
    Save,
    SaveAs,
    Exit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    StatusBar,
    Bold,
    Italic,
    Underline,
    Strikethrough,
    Bullets,
    Numbering,
    Align(Alignment),
    Larger,
    Smaller,
    NextFont,
    NextColor,
    About,
}

/// Toolbar buttons, left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Font,
    Size,
    Bold,
    Italic,
    Underline,
    Strikethrough,
    Color,
    AlignLeft,
    AlignCenter,
    AlignRight,
    AlignJustify,
    Bullets,
    Numbering,
}

impl Tool {
    pub const ALL: [Self; 13] = [
        Self::Font,
        Self::Size,
        Self::Bold,
        Self::Italic,
        Self::Underline,
        Self::Strikethrough,
        Self::Color,
        Self::AlignLeft,
        Self::AlignCenter,
        Self::AlignRight,
        Self::AlignJustify,
        Self::Bullets,
        Self::Numbering,
    ];

    fn command(self) -> Command {
        match self {
            Self::Font => Command::NextFont,
            Self::Size => Command::Larger,
            Self::Bold => Command::Bold,
            Self::Italic => Command::Italic,
            Self::Underline => Command::Underline,
            Self::Strikethrough => Command::Strikethrough,
            Self::Color => Command::NextColor,
            Self::AlignLeft => Command::Align(Alignment::Left),
            Self::AlignCenter => Command::Align(Alignment::Center),
            Self::AlignRight => Command::Align(Alignment::Right),
            Self::AlignJustify => Command::Align(Alignment::Justify),
            Self::Bullets => Command::Bullets,
            Self::Numbering => Command::Numbering,
        }
    }
}

/// The parts of the window the mouse and keyboard act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Icon,
    Minimize,
    Maximize,
    Close,
    Menu(usize),
    Tool(usize),
    Page,
    ScrollUp,
    ScrollDown,
    ScrollTrack,
    ScrollThumb,
    Ask(Command),
}

#[derive(Clone, Debug)]
struct Segment {
    start: usize,
    text: String,
    format: CharFormat,
    x: i32,
    width: i32,
}

#[derive(Clone, Debug)]
struct VLine {
    start: usize,
    end: usize,
    alignment: Alignment,
    marker: Option<String>,
    indent: i32,
    width: i32,
    segments: Vec<Segment>,
}

/// The WordPad window.
pub struct WordPadWindow {
    era: Era,
    /// The document being edited. The host reads it to save.
    pub doc: Document,
    caret: usize,
    anchor: Option<usize>,
    pending: Option<CharFormat>,
    modified: bool,
    file_name: Option<String>,
    title: String,
    undo: Vec<(Document, usize)>,
    redo: Vec<(Document, usize)>,
    typing_run: bool,
    lines: Vec<VLine>,
    line_h: i32,
    scroll: usize,
    status_bar: bool,
    titles: Vec<Rect>,
    tool_rects: Vec<Rect>,
    chosen: Option<usize>,
    menu_open: bool,
    by_keyboard: bool,
    keys: bool,
    pressed: Option<Part>,
    active: bool,
    blink_on: bool,
}

impl WordPadWindow {
    pub fn new(era: Era) -> WordPadWindow {
        let mut form = WordPadWindow {
            era,
            doc: Document::new(),
            caret: 0,
            anchor: None,
            pending: None,
            modified: false,
            file_name: None,
            title: String::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            typing_run: false,
            lines: Vec::new(),
            line_h: 16,
            scroll: 0,
            status_bar: true,
            titles: Vec::new(),
            tool_rects: Vec::new(),
            chosen: None,
            menu_open: false,
            by_keyboard: false,
            keys: era.always_shows_keys(),
            pressed: None,
            active: true,
            blink_on: true,
        };
        form.refresh_title();
        form
    }

    pub fn era(&self) -> Era {
        self.era
    }

    pub fn set_era(&mut self, era: Era) {
        self.era = era;
    }

    pub fn modified(&self) -> bool {
        self.modified
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    /// A document the host read (or a fresh one), under `file_name`.
    pub fn set_document(&mut self, doc: Document, file_name: Option<String>) {
        self.doc = doc;
        self.doc.normalize();
        self.file_name = file_name;
        self.caret = 0;
        self.anchor = None;
        self.pending = None;
        self.undo.clear();
        self.redo.clear();
        self.scroll = 0;
        self.modified = false;
        self.refresh_title();
    }

    /// The host saved: the document is clean under this name now.
    pub fn mark_saved(&mut self, file_name: Option<String>) {
        self.file_name = file_name;
        self.modified = false;
        self.refresh_title();
    }

    fn refresh_title(&mut self) {
        let name = self.file_name.as_deref().unwrap_or("Document");
        self.title = format!("{name} - WordPad");
    }

    fn page_rect(&self) -> Rect {
        let top = window::CLIENT_Y_WITH_MENU + TOOLBAR_H + 4;
        let bottom = if self.status_bar { SIZE.1 - STATUS_H - 6 } else { SIZE.1 - 6 };
        Rect::new(6, top, SIZE.0 - 12, bottom - top)
    }

    fn text_rect(&self) -> Rect {
        let page = self.page_rect();
        Rect::new(page.x + MARGIN, page.y + 14, page.w - 2 * MARGIN - SCROLL_W, page.h - 28)
    }

    fn selection(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        if anchor == self.caret {
            None
        } else {
            Some((anchor.min(self.caret), anchor.max(self.caret)))
        }
    }

    /// The selected text, for Edit > Copy.
    pub fn copy_text(&self) -> Option<String> {
        let (start, end) = self.selection()?;
        Some(self.doc.to_plain_text().chars().skip(start).take(end - start).collect())
    }

    /// The selected text, removed, for Edit > Cut.
    pub fn cut_text(&mut self) -> Option<String> {
        let text = self.copy_text()?;
        self.push_undo(false);
        let (start, end) = self.selection().unwrap();
        self.caret = self.doc.delete_range(start, end);
        self.anchor = None;
        self.changed();
        Some(text)
    }

    /// Clipboard text in at the caret (Edit > Paste).
    pub fn paste_text(&mut self, text: &str) {
        self.insert_text(text);
    }

    /// The format the toolbar shows: the pending format, the selection's, or
    /// the caret's.
    pub fn current_format(&self) -> CharFormat {
        if let Some(format) = &self.pending {
            return format.clone();
        }
        match self.selection() {
            Some((start, _)) => self.doc.format_at(start + 1),
            None => self.doc.format_at(self.caret),
        }
    }

    fn changed(&mut self) {
        self.modified = true;
    }

    fn push_undo(&mut self, typing: bool) {
        if typing && self.typing_run {
            return;
        }
        self.typing_run = typing;
        self.undo.push((self.doc.clone(), self.caret));
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn insert_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.push_undo(!text.contains('\n'));
        if let Some((start, end)) = self.selection() {
            self.caret = self.doc.delete_range(start, end);
            self.anchor = None;
        }
        self.caret = match &self.pending {
            Some(format) => self.doc.insert_text_with_format(self.caret, text, format),
            None => self.doc.insert_text(self.caret, text),
        };
        self.changed();
    }

    fn delete_backward(&mut self) {
        self.push_undo(false);
        if let Some((start, end)) = self.selection() {
            self.caret = self.doc.delete_range(start, end);
            self.anchor = None;
        } else if self.caret > 0 {
            self.caret = self.doc.delete_range(self.caret - 1, self.caret);
        } else {
            return;
        }
        self.changed();
    }

    fn delete_forward(&mut self) {
        self.push_undo(false);
        if let Some((start, end)) = self.selection() {
            self.caret = self.doc.delete_range(start, end);
            self.anchor = None;
        } else if self.caret < self.doc.char_len() {
            self.caret = self.doc.delete_range(self.caret, self.caret + 1);
        } else {
            return;
        }
        self.changed();
    }

    fn move_caret(&mut self, to: usize, extend: bool) {
        let to = to.min(self.doc.char_len());
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.caret);
            }
        } else {
            self.anchor = None;
            self.pending = None;
        }
        self.caret = to;
        self.typing_run = false;
    }

    fn caret_line(&self) -> (usize, i32) {
        for (i, line) in self.lines.iter().enumerate() {
            if self.caret <= line.end {
                return (i, self.x_at(line, self.caret));
            }
        }
        (self.lines.len().saturating_sub(1), 0)
    }

    fn x_at(&self, line: &VLine, position: usize) -> i32 {
        for segment in &line.segments {
            let end = segment.start + segment.text.chars().count();
            if position <= end {
                let col = position - segment.start;
                let prefix: String = segment.text.chars().take(col).collect();
                // Proportional letters: the segment's width spread by characters
                // is wrong in detail, so the layout stored each segment's width
                // and the paint measures exactly; here a share is enough for
                // vertical movement and the caret is painted from segments.
                let share = if segment.text.is_empty() {
                    0
                } else {
                    segment.width * prefix.chars().count() as i32 / segment.text.chars().count().max(1) as i32
                };
                return line.indent + segment.x + share;
            }
        }
        line.indent + line.width
    }

    fn move_vertical(&mut self, delta: i32, extend: bool) {
        if self.lines.is_empty() {
            return;
        }
        let (row, x) = self.caret_line();
        let row = (row as i32 + delta).clamp(0, self.lines.len() as i32 - 1) as usize;
        let line = &self.lines[row];
        // The boundary in this line nearest x.
        let mut best = line.start;
        let mut best_d = i32::MAX;
        for position in line.start..=line.end {
            let d = (self.x_at(line, position) - x).abs();
            if d < best_d {
                best_d = d;
                best = position;
            }
        }
        self.move_caret(best, extend);
    }

    fn position_at(&self, x: i32, y: i32) -> usize {
        if self.lines.is_empty() {
            return 0;
        }
        let area = self.text_rect();
        let row = (self.scroll as i32 + (y - area.y).max(0) / self.line_h.max(1))
            .clamp(0, self.lines.len() as i32 - 1) as usize;
        let line = &self.lines[row];
        let rel = x - area.x - self.line_offset(line);
        let mut best = line.start;
        let mut best_d = i32::MAX;
        for position in line.start..=line.end {
            let d = (self.x_at(line, position) - rel).abs();
            if d < best_d {
                best_d = d;
                best = position;
            }
        }
        best
    }

    /// Where a line's text starts inside the text area (alignment).
    fn line_offset(&self, line: &VLine) -> i32 {
        let width = self.text_rect().w;
        match line.alignment {
            Alignment::Center => ((width - line.indent - line.width) / 2).max(0),
            Alignment::Right => (width - line.indent - line.width).max(0),
            _ => 0,
        }
    }

    fn visible_lines(&self) -> usize {
        (self.text_rect().h / self.line_h.max(1)).max(1) as usize
    }

    fn max_scroll(&self) -> usize {
        self.lines.len().saturating_sub(self.visible_lines())
    }

    fn ensure_caret_visible(&mut self) {
        if self.lines.is_empty() {
            self.scroll = 0;
            return;
        }
        let visible = self.visible_lines();
        let (row, _) = self.caret_line();
        if row < self.scroll {
            self.scroll = row;
        } else if row >= self.scroll + visible {
            self.scroll = row + 1 - visible;
        }
        self.scroll = self.scroll.min(self.max_scroll());
    }

    /// Applies a character-format change to the selection, or sets the
    /// pending format typing will take.
    fn apply_patch(&mut self, patch: FormatPatch) {
        match self.selection() {
            Some((start, end)) => {
                self.push_undo(false);
                self.doc.apply_format(start, end, &patch);
                self.changed();
            }
            None => {
                let mut format = self.current_format();
                patch.apply(&mut format);
                self.pending = Some(format);
            }
        }
    }

    /// Carries out a command the form owns. False: the host's (files,
    /// clipboard, About).
    pub fn command(&mut self, command: Command) -> bool {
        match command {
            Command::Undo => {
                if let Some((doc, caret)) = self.undo.pop() {
                    self.redo.push((std::mem::replace(&mut self.doc, doc), self.caret));
                    self.caret = caret.min(self.doc.char_len());
                    self.anchor = None;
                    self.changed();
                }
            }
            Command::Redo => {
                if let Some((doc, caret)) = self.redo.pop() {
                    self.undo.push((std::mem::replace(&mut self.doc, doc), self.caret));
                    self.caret = caret.min(self.doc.char_len());
                    self.anchor = None;
                    self.changed();
                }
            }
            Command::SelectAll => {
                self.anchor = Some(0);
                self.caret = self.doc.char_len();
            }
            Command::StatusBar => self.status_bar = !self.status_bar,
            Command::Bold => {
                let on = !self.current_format().bold;
                self.apply_patch(FormatPatch::bold(on));
            }
            Command::Italic => {
                let on = !self.current_format().italic;
                self.apply_patch(FormatPatch::italic(on));
            }
            Command::Underline => {
                let on = !self.current_format().underline;
                self.apply_patch(FormatPatch::underline(on));
            }
            Command::Strikethrough => {
                let on = !self.current_format().strikethrough;
                self.apply_patch(FormatPatch { strikethrough: Some(on), ..FormatPatch::default() });
            }
            Command::Bullets | Command::Numbering => {
                let kind = if command == Command::Bullets { ListKind::Bullet } else { ListKind::Number };
                let (start, end) = self.selection().unwrap_or((self.caret, self.caret));
                self.push_undo(false);
                // Toggling the same list off again, as the button does.
                let paragraph = self.paragraph_at(self.caret);
                let now = self.doc.paragraphs.get(paragraph).map_or(ListKind::None, |p| p.list);
                self.doc.set_list(start, end, if now == kind { ListKind::None } else { kind });
                self.changed();
            }
            Command::Align(alignment) => {
                let (start, end) = self.selection().unwrap_or((self.caret, self.caret));
                self.push_undo(false);
                self.doc.set_alignment(start, end, alignment);
                self.changed();
            }
            Command::Larger | Command::Smaller => {
                let points = self.current_format().size_points();
                let next = if command == Command::Larger {
                    SIZES.iter().copied().find(|s| f32::from(*s) > points).unwrap_or(36)
                } else {
                    SIZES.iter().rev().copied().find(|s| f32::from(*s) < points).unwrap_or(8)
                };
                self.apply_patch(FormatPatch { size_half_points: Some(next * 2), ..FormatPatch::default() });
            }
            Command::NextFont => {
                let now = self.current_format().font;
                let at = FONTS.iter().position(|f| *f == now).map_or(0, |i| (i + 1) % FONTS.len());
                self.apply_patch(FormatPatch { font: Some(FONTS[at].to_string()), ..FormatPatch::default() });
            }
            Command::NextColor => {
                let now = self.current_format().color;
                let at = COLORS.iter().position(|c| *c == now).map_or(0, |i| (i + 1) % COLORS.len());
                self.apply_patch(FormatPatch { color: Some(COLORS[at]), ..FormatPatch::default() });
            }
            Command::New
            | Command::Open
            | Command::Save
            | Command::SaveAs
            | Command::Exit
            | Command::Cut
            | Command::Copy
            | Command::Paste
            | Command::About => return false,
        }
        true
    }

    fn paragraph_at(&self, position: usize) -> usize {
        let mut remaining = position;
        for (i, paragraph) in self.doc.paragraphs.iter().enumerate() {
            let len = paragraph.char_len();
            if remaining <= len {
                return i;
            }
            remaining -= len + 1;
        }
        self.doc.paragraphs.len().saturating_sub(1)
    }

    // Menus, as Calculator's form does them.

    fn entries(&self, menu: usize) -> Vec<Option<(&'static str, Command)>> {
        match menu {
            0 => vec![
                Some(("&New\tCtrl+N", Command::New)),
                Some(("&Open...\tCtrl+O", Command::Open)),
                Some(("&Save\tCtrl+S", Command::Save)),
                Some(("Save &As...", Command::SaveAs)),
                None,
                Some(("E&xit", Command::Exit)),
            ],
            1 => vec![
                Some(("&Undo\tCtrl+Z", Command::Undo)),
                Some(("&Redo\tCtrl+Y", Command::Redo)),
                None,
                Some(("Cu&t\tCtrl+X", Command::Cut)),
                Some(("&Copy\tCtrl+C", Command::Copy)),
                Some(("&Paste\tCtrl+V", Command::Paste)),
                None,
                Some(("Select &All\tCtrl+A", Command::SelectAll)),
            ],
            2 => vec![Some(("&Status Bar", Command::StatusBar))],
            3 => vec![
                Some(("&Bold\tCtrl+B", Command::Bold)),
                Some(("&Italic\tCtrl+I", Command::Italic)),
                Some(("&Underline\tCtrl+U", Command::Underline)),
                Some(("Strike&through", Command::Strikethrough)),
                None,
                Some(("&Bullets", Command::Bullets)),
                Some(("&Numbering", Command::Numbering)),
                None,
                Some(("Align &Left", Command::Align(Alignment::Left))),
                Some(("Align &Center", Command::Align(Alignment::Center))),
                Some(("Align &Right", Command::Align(Alignment::Right))),
                Some(("&Justify", Command::Align(Alignment::Justify))),
                None,
                Some(("Lar&ger Font", Command::Larger)),
                Some(("S&maller Font", Command::Smaller)),
                Some(("Next Fon&t", Command::NextFont)),
                Some(("Next Colo&r", Command::NextColor)),
            ],
            _ => vec![Some(("&About WordPad", Command::About))],
        }
    }

    pub fn command_at(&self, menu: usize, entry: usize) -> Option<Command> {
        self.entries(menu).get(entry).copied().flatten().map(|(_, command)| command)
    }

    pub fn menu(&self, menu: usize) -> Menu {
        let format = self.current_format();
        let items = self
            .entries(menu)
            .iter()
            .map(|entry| {
                let Some((label, command)) = *entry else {
                    return MenuEntry::separator();
                };
                let mark = match command {
                    Command::Bold if format.bold => Some(Mark::Check),
                    Command::Italic if format.italic => Some(Mark::Check),
                    Command::Underline if format.underline => Some(Mark::Check),
                    Command::Strikethrough if format.strikethrough => Some(Mark::Check),
                    Command::StatusBar if self.status_bar => Some(Mark::Check),
                    _ => None,
                };
                let disabled = match command {
                    Command::Undo => self.undo.is_empty(),
                    Command::Redo => self.redo.is_empty(),
                    Command::Cut | Command::Copy => self.selection().is_none(),
                    _ => false,
                };
                MenuEntry { mark, disabled, ..MenuEntry::item(label, None) }
            })
            .collect();
        let mut menu = Menu::new(items);
        menu.show_keys = self.era != Era::Win2000 || self.by_keyboard;
        if self.by_keyboard {
            menu.hover = Some(0);
        }
        menu
    }

    pub fn show_menu(&mut self, menu: Option<usize>) {
        self.chosen = menu;
        self.menu_open = menu.is_some();
        if menu.is_none() {
            self.by_keyboard = false;
        }
    }

    pub fn back_to_bar(&mut self, menu: usize) {
        self.chosen = Some(menu);
        self.menu_open = false;
        self.by_keyboard = true;
        self.keys = true;
    }

    pub fn reached_by_keyboard(&mut self, by_keyboard: bool) {
        self.by_keyboard = by_keyboard;
    }

    pub fn title_rect(&self, menu: usize) -> Option<Rect> {
        self.titles.get(menu).copied()
    }

    fn menu_for(&self, ch: char) -> Option<usize> {
        let ch = ch.to_ascii_lowercase();
        MENUS.iter().position(|label| {
            let (text, at) = split_access_key(label);
            at.and_then(|k| text.chars().nth(k)).is_some_and(|c| c.to_ascii_lowercase() == ch)
        })
    }
}

/// Lays the document out into visual lines for `width` pixels of text.
fn layout_lines(fonts: &Fonts, doc: &Document, width: i32) -> Vec<VLine> {
    let mut lines = Vec::new();
    let mut paragraph_start = 0usize;
    for (index, paragraph) in doc.paragraphs.iter().enumerate() {
        let indent = (paragraph.left_indent_twips / 15).clamp(0, 240);
        let marker = match paragraph.list {
            ListKind::Bullet => Some("•".to_string()),
            ListKind::Number => doc.list_number(index).map(|n| format!("{n}.")),
            ListKind::None => None,
        };
        let marker_w = if marker.is_some() { 24 } else { 0 };
        let avail = (width - indent - marker_w).max(40);
        // Pieces: words with their trailing space, and soft line breaks.
        let mut pieces: Vec<(usize, String, CharFormat)> = Vec::new();
        let mut at = paragraph_start;
        for run in &paragraph.runs {
            let mut piece = String::new();
            let mut piece_start = at;
            for ch in run.text.chars() {
                if ch == '\n' {
                    if !piece.is_empty() {
                        pieces.push((piece_start, std::mem::take(&mut piece), run.format.clone()));
                    }
                    pieces.push((at, "\n".to_string(), run.format.clone()));
                    at += 1;
                    piece_start = at;
                } else {
                    if piece.is_empty() {
                        piece_start = at;
                    }
                    piece.push(ch);
                    at += 1;
                    if ch == ' ' {
                        pieces.push((piece_start, std::mem::take(&mut piece), run.format.clone()));
                    }
                }
            }
            if !piece.is_empty() {
                pieces.push((piece_start, piece, run.format.clone()));
            }
        }
        let measure = |text: &str, format: &CharFormat| {
            if format.bold { fonts.bold.measure(text) } else { fonts.regular.measure(text) }
        };
        let mut line_segments: Vec<Segment> = Vec::new();
        let mut line_width = 0;
        let mut line_start = paragraph_start;
        let mut first_line = true;
        let finish = |lines: &mut Vec<VLine>, segments: Vec<Segment>, width: i32, start: usize, first: bool| {
            let end = segments
                .last()
                .map_or(start, |s| s.start + s.text.chars().count());
            lines.push(VLine {
                start,
                end,
                alignment: paragraph.alignment,
                marker: if first { marker.clone() } else { None },
                indent: indent + marker_w,
                width,
                segments,
            });
        };
        for (start, text, format) in pieces {
            if text == "\n" {
                finish(&mut lines, std::mem::take(&mut line_segments), line_width, line_start, first_line);
                first_line = false;
                line_width = 0;
                line_start = start + 1;
                continue;
            }
            let piece_width = measure(&text, &format);
            if !line_segments.is_empty() && line_width + piece_width > avail {
                finish(&mut lines, std::mem::take(&mut line_segments), line_width, line_start, first_line);
                first_line = false;
                line_width = 0;
                line_start = start;
            }
            if line_segments.is_empty() && piece_width > avail {
                // A word wider than the page: break it by characters.
                let mut rest = text.as_str();
                let mut rest_start = start;
                while measure(rest, &format) > avail {
                    let mut cut = 1;
                    while cut < rest.chars().count()
                        && measure(&rest.chars().take(cut + 1).collect::<String>(), &format) <= avail
                    {
                        cut += 1;
                    }
                    let head: String = rest.chars().take(cut).collect();
                    let head_width = measure(&head, &format);
                    finish(
                        &mut lines,
                        vec![Segment { start: rest_start, text: head.clone(), format: format.clone(), x: 0, width: head_width }],
                        head_width,
                        rest_start,
                        first_line,
                    );
                    first_line = false;
                    rest = &rest[head.len()..];
                    rest_start += cut;
                }
                if !rest.is_empty() {
                    let rest_width = measure(rest, &format);
                    line_segments.push(Segment {
                        start: rest_start,
                        text: rest.to_string(),
                        format: format.clone(),
                        x: 0,
                        width: rest_width,
                    });
                    line_width = rest_width;
                    line_start = rest_start;
                }
                continue;
            }
            match line_segments.last_mut() {
                Some(last) if last.format == format && last.start + last.text.chars().count() == start => {
                    last.text.push_str(&text);
                    last.width += piece_width;
                }
                _ => line_segments.push(Segment { start, text, format, x: line_width, width: piece_width }),
            }
            line_width += piece_width;
        }
        finish(&mut lines, line_segments, line_width, line_start, first_line);
        paragraph_start += paragraph.char_len() + 1;
    }
    if lines.is_empty() {
        lines.push(VLine {
            start: 0,
            end: 0,
            alignment: Alignment::Left,
            marker: None,
            indent: 0,
            width: 0,
            segments: Vec::new(),
        });
    }
    lines
}

/// The program's own picture (a page with writing and a pencil), drawn by code.
pub fn program_icon(size: i32) -> Icon {
    let mut fb = Framebuffer::new(32, 32, 0);
    let page = Rect::new(6, 3, 19, 26);
    fb.fill(page, rgb(0xFFFFFF));
    fb.frame(page, rgb(0x3A4652), rgb(0x3A4652));
    for row in 0..5 {
        fb.hline(9, 8 + row * 4, 13 - (row % 3) * 2, rgb(0x5A6B7A));
    }
    // The pencil across the bottom right.
    for i in 0..12 {
        fb.fill(Rect::new(16 + i, 24 - i / 2, 3, 3), rgb(0xF2C230));
    }
    fb.fill(Rect::new(27, 17, 3, 3), rgb(0x262626));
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

fn sunken(fb: &mut Framebuffer, theme: &Theme, r: Rect) {
    let c = &theme.colors;
    fb.frame(r, c.shadow, c.highlight);
    fb.frame(r.inset(1, 1, 1, 1), c.dark_shadow, c.light);
}

fn raised(fb: &mut Framebuffer, theme: &Theme, r: Rect, pressed: bool) {
    let c = &theme.colors;
    fb.fill(r, c.face);
    if pressed {
        fb.frame(r, c.dark_shadow, c.highlight);
        fb.frame(r.inset(1, 1, 1, 1), c.shadow, c.light);
    } else {
        fb.frame(r, c.highlight, c.dark_shadow);
        fb.frame(r.inset(1, 1, 1, 1), c.light, c.shadow);
    }
}

impl WordPadWindow {
    fn tool_active(&self, tool: Tool) -> bool {
        let format = self.current_format();
        let paragraph = self.paragraph_at(self.caret);
        let alignment = self.doc.paragraphs.get(paragraph).map_or(Alignment::Left, |p| p.alignment);
        let list = self.doc.paragraphs.get(paragraph).map_or(ListKind::None, |p| p.list);
        match tool {
            Tool::Bold => format.bold,
            Tool::Italic => format.italic,
            Tool::Underline => format.underline,
            Tool::Strikethrough => format.strikethrough,
            Tool::AlignLeft => alignment == Alignment::Left,
            Tool::AlignCenter => alignment == Alignment::Center,
            Tool::AlignRight => alignment == Alignment::Right,
            Tool::AlignJustify => alignment == Alignment::Justify,
            Tool::Bullets => list == ListKind::Bullet,
            Tool::Numbering => list == ListKind::Number,
            _ => false,
        }
    }

    fn paint_toolbar(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let format = self.current_format();
        for (i, tool) in Tool::ALL.iter().enumerate() {
            let Some(rect) = self.tool_rects.get(i).copied() else { continue };
            let pressed = self.pressed == Some(Part::Tool(i)) || self.tool_active(*tool);
            raised(fb, theme, rect, pressed);
            let ink = theme.colors.text;
            let cy = rect.y + (rect.h - fonts.regular.height) / 2;
            match tool {
                Tool::Font => {
                    let shown = fonts.regular.elide(&format.font, rect.w - 22);
                    fonts.regular.draw(fb, rect.x + 6, cy, &shown, ink);
                    fonts.regular.draw(fb, rect.right() - 14, cy, "v", ink);
                }
                Tool::Size => {
                    let points = format.size_points();
                    let label = if points.fract() == 0.0 { format!("{points:.0}") } else { format!("{points}") };
                    fonts.regular.draw(fb, rect.x + 6, cy, &label, ink);
                    fonts.regular.draw(fb, rect.right() - 14, cy, "^", ink);
                }
                Tool::Bold => {
                    fonts.bold.draw(fb, rect.x + 10, cy, "B", ink);
                }
                Tool::Italic => {
                    fonts.regular.draw(fb, rect.x + 11, cy, "I", ink);
                }
                Tool::Underline => {
                    fonts.regular.draw(fb, rect.x + 10, cy, "U", ink);
                    fb.hline(rect.x + 9, cy + fonts.regular.height, 9, ink);
                }
                Tool::Strikethrough => {
                    fonts.regular.draw(fb, rect.x + 9, cy, "S", ink);
                    fb.hline(rect.x + 8, cy + fonts.regular.height / 2, 11, ink);
                }
                Tool::Color => {
                    fonts.bold.draw(fb, rect.x + 10, cy - 2, "A", ink);
                    let color = format.color.map_or(rgb(0x262626), |c| {
                        rgb((u32::from(c.red) << 16) | (u32::from(c.green) << 8) | u32::from(c.blue))
                    });
                    fb.fill(Rect::new(rect.x + 7, rect.bottom() - 6, 14, 3), color);
                }
                Tool::AlignLeft | Tool::AlignCenter | Tool::AlignRight | Tool::AlignJustify => {
                    for row in 0..4 {
                        let w = if row == 3 && *tool != Tool::AlignJustify { 10 } else { 16 };
                        let x = match tool {
                            Tool::AlignCenter => rect.x + (rect.w - w) / 2,
                            Tool::AlignRight => rect.right() - 6 - w,
                            _ => rect.x + 6,
                        };
                        fb.hline(x, rect.y + 6 + row * 4, w, ink);
                    }
                }
                Tool::Bullets | Tool::Numbering => {
                    for row in 0..3 {
                        let y = rect.y + 6 + row * 6;
                        if *tool == Tool::Bullets {
                            fb.fill(Rect::new(rect.x + 5, y + 1, 3, 3), ink);
                        } else {
                            fonts.regular.draw(fb, rect.x + 3, y - 2, &format!("{}", row + 1), ink);
                        }
                        fb.hline(rect.x + 12, y + 2, 11, ink);
                    }
                }
            }
        }
    }

    fn paint_page(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let page = self.page_rect();
        fb.fill(page, rgb(0xFFFFFF));
        sunken(fb, theme, page.inset(-2, -2, -2, -2));
        let area = self.text_rect();
        let selection = self.selection();
        let visible = self.visible_lines();
        for (row, line) in self.lines.iter().enumerate().skip(self.scroll).take(visible) {
            let y = area.y + (row - self.scroll) as i32 * self.line_h;
            let offset = self.line_offset(line);
            if let Some(marker) = &line.marker {
                fonts.regular.draw(fb, area.x + offset + line.indent - 20, y, marker, rgb(0x262626));
            }
            for segment in &line.segments {
                let x = area.x + offset + line.indent + segment.x;
                let font = if segment.format.bold { fonts.bold } else { fonts.regular };
                if let Some((start, end)) = selection {
                    let seg_end = segment.start + segment.text.chars().count();
                    if end > segment.start && start < seg_end {
                        let from = start.max(segment.start) - segment.start;
                        let to = end.min(seg_end) - segment.start;
                        let prefix: String = segment.text.chars().take(from).collect();
                        let chosen: String = segment.text.chars().skip(from).take(to - from).collect();
                        let x0 = x + font.measure(&prefix);
                        let x1 = x0 + font.measure(&chosen);
                        fb.fill(Rect::new(x0, y, (x1 - x0).max(2), fonts.regular.height + 1), theme.colors.flash_face);
                    }
                }
                let color = segment.format.color.map_or(rgb(0x262626), |c| {
                    rgb((u32::from(c.red) << 16) | (u32::from(c.green) << 8) | u32::from(c.blue))
                });
                font.draw(fb, x, y, &segment.text, color);
                if segment.format.underline {
                    fb.hline(x, y + fonts.regular.height, segment.width, color);
                }
                if segment.format.strikethrough {
                    fb.hline(x, y + fonts.regular.height / 2, segment.width, color);
                }
            }
        }
        if self.active && self.blink_on && selection.is_none() {
            let (row, _) = self.caret_line();
            if row >= self.scroll && row < self.scroll + visible {
                if let Some(line) = self.lines.get(row) {
                    let y = area.y + (row - self.scroll) as i32 * self.line_h;
                    // The exact caret x, measured in the segment's own letters.
                    let mut x = area.x + self.line_offset(line) + line.indent + line.width;
                    for segment in &line.segments {
                        let seg_end = segment.start + segment.text.chars().count();
                        if self.caret <= seg_end {
                            let font = if segment.format.bold { fonts.bold } else { fonts.regular };
                            let prefix: String =
                                segment.text.chars().take(self.caret - segment.start).collect();
                            x = area.x + self.line_offset(line) + line.indent + segment.x + font.measure(&prefix);
                            break;
                        }
                    }
                    fb.vline(x, y, fonts.regular.height, rgb(0x262626));
                }
            }
        }
        self.paint_scroll(fb, theme);
    }

    fn scroll_rect(&self) -> Option<Rect> {
        if self.max_scroll() == 0 {
            return None;
        }
        let page = self.page_rect();
        Some(Rect::new(page.right() - SCROLL_W - 2, page.y + 2, SCROLL_W, page.h - 4))
    }

    fn thumb_rect(&self) -> Option<Rect> {
        let track = self.scroll_rect()?;
        let (total, visible, max) = (self.lines.len().max(1) as i32, self.visible_lines() as i32, self.max_scroll() as i32);
        let span = (track.h - 2 * SCROLL_W).max(1);
        let thumb_h = (span * visible / total).max(16).min(span);
        let at = if max == 0 { 0 } else { (span - thumb_h) * self.scroll as i32 / max };
        Some(Rect::new(track.x, track.y + SCROLL_W + at, SCROLL_W, thumb_h))
    }

    fn paint_scroll(&self, fb: &mut Framebuffer, theme: &Theme) {
        let Some(track) = self.scroll_rect() else { return };
        fb.fill(track, rgb(0xE8E4DC));
        for (part, rect, up) in [
            (Part::ScrollUp, Rect::new(track.x, track.y, SCROLL_W, SCROLL_W), true),
            (Part::ScrollDown, Rect::new(track.x, track.bottom() - SCROLL_W, SCROLL_W, SCROLL_W), false),
        ] {
            raised(fb, theme, rect, self.pressed == Some(part));
            let (cx, cy) = (rect.x + SCROLL_W / 2, rect.y + SCROLL_W / 2);
            for d in 0..4 {
                let (half, y) = (d, if up { cy + 2 - d } else { cy - 2 + d });
                fb.hline(cx - half, y, 2 * half + 1, theme.colors.text);
            }
        }
        if let Some(thumb) = self.thumb_rect() {
            raised(fb, theme, thumb, self.pressed == Some(Part::ScrollThumb));
        }
    }
}

impl Form for WordPadWindow {
    type Part = Part;

    fn title(&self) -> &str {
        &self.title
    }

    fn size(&self) -> (i32, i32) {
        SIZE
    }

    fn layout(&mut self, fonts: &Fonts) {
        self.titles = window::menu_bar_layout(fonts, &MENUS);
        let y = window::CLIENT_Y_WITH_MENU + 3;
        let mut x = 6;
        self.tool_rects = Tool::ALL
            .iter()
            .map(|tool| {
                let w = match tool {
                    Tool::Font => 150,
                    Tool::Size => 52,
                    _ => 28,
                };
                let rect = Rect::new(x, y, w, TOOLBAR_H - 6);
                x += w + 3;
                rect
            })
            .collect();
        self.line_h = fonts.regular.height + 4;
        self.lines = layout_lines(fonts, &self.doc, self.text_rect().w);
        self.ensure_caret_visible();
    }

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let icon = program_icon(16);
        let buttons = [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close].map(|button| ButtonLook {
            button,
            rect: window::title_button_rect(SIZE.0, button),
            pressed: self.pressed
                == Some(match button {
                    TitleButton::Minimize => Part::Minimize,
                    TitleButton::Maximize => Part::Maximize,
                    _ => Part::Close,
                }),
            enabled: button != TitleButton::Maximize,
        });
        let frame = WindowFrame { era: self.era, title: &self.title, active: self.active, icon: Some(&icon), buttons: &buttons };
        window::paint_frame(fb, theme, fonts, &frame);
        let looks: Vec<TitleLook> = (0..MENUS.len())
            .map(|i| if self.chosen == Some(i) { TitleLook::Chosen } else { TitleLook::Plain })
            .collect();
        window::paint_menu_bar(fb, theme, fonts, self.era, &MENUS, &self.titles, &looks, self.keys, self.active);
        self.paint_toolbar(fb, theme, fonts);
        self.paint_page(fb, theme, fonts);
        if self.status_bar {
            let status = Rect::new(6, SIZE.1 - STATUS_H - 2, SIZE.0 - 12, STATUS_H);
            sunken(fb, theme, status);
            let paragraph = self.paragraph_at(self.caret);
            let words = self.doc.to_plain_text().split_whitespace().count();
            let format = self.current_format();
            let text = format!(
                "Paragraph {}   {} words   {} {} pt{}{}",
                paragraph + 1,
                words,
                format.font,
                format.size_points(),
                if format.italic { " italic (kept in the file)" } else { "" },
                if self.modified { "   Modified" } else { "" },
            );
            let shown = fonts.regular.elide(&text, status.w - 12);
            fonts.regular.draw(fb, status.x + 6, status.y + 4, &shown, theme.colors.text);
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        for (button, part) in [(TitleButton::Minimize, Part::Minimize), (TitleButton::Maximize, Part::Maximize), (TitleButton::Close, Part::Close)] {
            if window::title_button_rect(SIZE.0, button).contains(x, y) {
                return Some(part);
            }
        }
        if Rect::new(5, 4, 16, 16).contains(x, y) {
            return Some(Part::Icon);
        }
        if let Some(i) = self.titles.iter().position(|r| r.contains(x, y)) {
            return Some(Part::Menu(i));
        }
        if let Some(i) = self.tool_rects.iter().position(|r| r.contains(x, y)) {
            return Some(Part::Tool(i));
        }
        if let Some(track) = self.scroll_rect()
            && track.contains(x, y)
        {
            if y < track.y + SCROLL_W {
                return Some(Part::ScrollUp);
            }
            if y >= track.bottom() - SCROLL_W {
                return Some(Part::ScrollDown);
            }
            if self.thumb_rect().is_some_and(|r| r.contains(x, y)) {
                return Some(Part::ScrollThumb);
            }
            return Some(Part::ScrollTrack);
        }
        if self.page_rect().contains(x, y) {
            return Some(Part::Page);
        }
        None
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        Some(match part {
            Part::Icon => Rect::new(5, 4, 16, 16),
            Part::Minimize => window::title_button_rect(SIZE.0, TitleButton::Minimize),
            Part::Maximize => window::title_button_rect(SIZE.0, TitleButton::Maximize),
            Part::Close => window::title_button_rect(SIZE.0, TitleButton::Close),
            Part::Menu(i) => self.titles.get(i).copied()?,
            Part::Tool(i) => self.tool_rects.get(i).copied()?,
            Part::Page => self.page_rect(),
            Part::ScrollUp => self.scroll_rect().map(|t| Rect::new(t.x, t.y, SCROLL_W, SCROLL_W))?,
            Part::ScrollDown => self.scroll_rect().map(|t| Rect::new(t.x, t.bottom() - SCROLL_W, SCROLL_W, SCROLL_W))?,
            Part::ScrollTrack => self.scroll_rect()?,
            Part::ScrollThumb => self.thumb_rect()?,
            Part::Ask(_) => return None,
        })
    }

    fn enabled(&self, part: Part) -> bool {
        part != Part::Maximize
    }

    fn focus(&self) -> Part {
        Part::Page
    }

    fn set_focus(&mut self, _part: Part) {}

    fn tab_stops(&self) -> Vec<Part> {
        vec![Part::Page]
    }

    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }

    fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    fn show_keys(&mut self) {
        self.keys = true;
    }

    fn enter(&self) -> Part {
        Part::Page
    }

    fn escape(&self) -> Part {
        Part::Page
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        if self.chosen.is_some() && !self.menu_open {
            let n = MENUS.len();
            match key {
                Key::Left => {
                    if let Some(i) = self.chosen {
                        self.chosen = Some((i + n - 1) % n);
                    }
                }
                Key::Right => {
                    if let Some(i) = self.chosen {
                        self.chosen = Some((i + 1) % n);
                    }
                }
                Key::Down | Key::Up | Key::Enter => {
                    if let Some(i) = self.chosen {
                        self.by_keyboard = true;
                        self.keys = true;
                        return Some(vec![Effect::Activate(Part::Menu(i))]);
                    }
                }
                Key::Escape => {
                    self.chosen = None;
                    self.by_keyboard = false;
                }
                _ => {}
            }
            return Some(Vec::new());
        }
        if mods.ctrl {
            let command = match key {
                Key::Other(0x41) => Some(Command::SelectAll),
                Key::Other(0x42) => Some(Command::Bold),
                Key::Other(0x49) => Some(Command::Italic),
                Key::Other(0x55) => Some(Command::Underline),
                Key::Other(0x5A) => Some(Command::Undo),
                Key::Other(0x59) => Some(Command::Redo),
                Key::Other(0x43) => return Some(vec![Effect::Activate(Part::Ask(Command::Copy))]),
                Key::Other(0x58) => return Some(vec![Effect::Activate(Part::Ask(Command::Cut))]),
                Key::Other(0x56) => return Some(vec![Effect::Paste]),
                Key::Other(0x53) => return Some(vec![Effect::Activate(Part::Ask(Command::Save))]),
                Key::Other(0x4F) => return Some(vec![Effect::Activate(Part::Ask(Command::Open))]),
                Key::Other(0x4E) => return Some(vec![Effect::Activate(Part::Ask(Command::New))]),
                Key::Left => {
                    let text = self.doc.to_plain_text();
                    let to = word_left(&text, self.caret);
                    self.move_caret(to, mods.shift);
                    return Some(Vec::new());
                }
                Key::Right => {
                    let text = self.doc.to_plain_text();
                    let to = word_right(&text, self.caret);
                    self.move_caret(to, mods.shift);
                    return Some(Vec::new());
                }
                Key::Home => {
                    self.move_caret(0, mods.shift);
                    return Some(Vec::new());
                }
                Key::End => {
                    self.move_caret(self.doc.char_len(), mods.shift);
                    return Some(Vec::new());
                }
                _ => None,
            };
            if let Some(command) = command {
                self.command(command);
            }
            return Some(Vec::new());
        }
        match key {
            Key::Enter => self.insert_text("\n"),
            Key::Space => self.insert_text(" "),
            Key::Tab => self.insert_text("\t"),
            Key::Other(0x08) => self.delete_backward(),
            Key::Delete => self.delete_forward(),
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
                let (row, _) = self.caret_line();
                let start = self.lines.get(row).map_or(0, |l| l.start);
                self.move_caret(start, mods.shift);
            }
            Key::End => {
                let (row, _) = self.caret_line();
                let end = self.lines.get(row).map_or(0, |l| l.end);
                self.move_caret(end, mods.shift);
            }
            Key::PageUp => self.move_vertical(-(self.visible_lines() as i32), mods.shift),
            Key::PageDown => self.move_vertical(self.visible_lines() as i32, mods.shift),
            Key::Escape => self.anchor = None,
            _ => return None,
        }
        Some(Vec::new())
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.chosen.is_some() && !self.menu_open {
            return match self.menu_for(ch) {
                Some(menu) => {
                    self.by_keyboard = true;
                    self.keys = true;
                    vec![Effect::Activate(Part::Menu(menu))]
                }
                None => Vec::new(),
            };
        }
        if !ch.is_control() {
            let mut buf = [0u8; 4];
            self.insert_text(ch.encode_utf8(&mut buf));
        }
        Vec::new()
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        match self.menu_for(ch) {
            Some(menu) => {
                self.by_keyboard = true;
                self.keys = true;
                vec![Effect::Activate(Part::Menu(menu))]
            }
            None => Vec::new(),
        }
    }

    fn menu_key(&mut self) -> Vec<Effect<Part>> {
        if self.chosen.is_some() && !self.menu_open {
            self.chosen = None;
            self.by_keyboard = false;
        } else {
            self.chosen = Some(0);
            self.by_keyboard = true;
            self.keys = true;
        }
        Vec::new()
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        self.insert_text(" ");
        Vec::new()
    }

    fn press(&mut self, part: Option<Part>, x: i32, y: i32) -> Press<Part> {
        match part {
            Some(Part::Minimize | Part::Close) => Press::Hold(part.unwrap()),
            Some(Part::Icon) => Press::Act(Part::Icon),
            Some(Part::Menu(i)) => Press::Act(Part::Menu(i)),
            Some(Part::Tool(i)) => {
                if let Some(tool) = Tool::ALL.get(i) {
                    self.command(tool.command());
                }
                Press::Done
            }
            Some(Part::Page) => {
                let at = self.position_at(x, y);
                self.move_caret(at, false);
                Press::Done
            }
            Some(Part::ScrollUp) => {
                self.scroll = self.scroll.saturating_sub(1);
                Press::Done
            }
            Some(Part::ScrollDown) => {
                self.scroll = (self.scroll + 1).min(self.max_scroll());
                Press::Done
            }
            Some(Part::ScrollTrack) => {
                let page = self.visible_lines();
                if self.thumb_rect().is_some_and(|thumb| y < thumb.y) {
                    self.scroll = self.scroll.saturating_sub(page);
                } else {
                    self.scroll = (self.scroll + page).min(self.max_scroll());
                }
                Press::Done
            }
            Some(Part::ScrollThumb) => Press::Grab(Part::ScrollThumb, self.scroll as i32),
            _ => Press::Nothing,
        }
    }

    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        if self.page_rect().contains(x, y) {
            let at = self.position_at(x, y);
            let text = self.doc.to_plain_text();
            self.anchor = Some(word_left(&text, at + 1));
            self.caret = word_right(&text, at);
            return Some(Vec::new());
        }
        None
    }

    fn drag(&mut self, part: Part, grab_y: i32, value: i32, _x: i32, y: i32) -> bool {
        if part != Part::ScrollThumb {
            return false;
        }
        let span = self.page_rect().h - 2 * SCROLL_W;
        let rows = if span > 0 { (y - grab_y) * self.lines.len() as i32 / span } else { 0 };
        let scroll = (value + rows).clamp(0, self.max_scroll() as i32) as usize;
        let changed = scroll != self.scroll;
        self.scroll = scroll;
        changed
    }

    fn wheel(&mut self, notches: i32) {
        self.scroll = (self.scroll as i32 - notches * 3).clamp(0, self.max_scroll() as i32) as usize;
    }

    fn paste(&mut self, text: &str) {
        self.insert_text(&text.replace("\r\n", "\n").replace('\r', "\n"));
    }

    fn pointer(&self, x: i32, y: i32) -> Pointer {
        if self.page_rect().contains(x, y) {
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

    fn window() -> WordPadWindow {
        let mut form = WordPadWindow::new(Era::Win2000);
        let regular = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        let bold = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap();
        form.layout(&Fonts { regular: &regular, bold: &bold });
        form
    }

    fn relayout(form: &mut WordPadWindow) {
        let regular = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        let bold = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap();
        form.layout(&Fonts { regular: &regular, bold: &bold });
    }

    #[test]
    fn typing_formatting_and_undo_round_trip_through_rtf() {
        let mut form = window();
        form.insert_text("Olá, mundo");
        assert!(form.modified());
        form.anchor = Some(5);
        form.caret = 10;
        assert!(form.command(Command::Bold));
        assert!(form.doc.format_at(6).bold);
        assert!(!form.doc.format_at(1).bold);
        // The saved RTF reads back with the same text and bold run.
        let back = Document::from_rtf(form.doc.to_rtf().as_bytes()).unwrap();
        assert_eq!(back.to_plain_text(), "Olá, mundo");
        assert!(back.format_at(6).bold);
        // Undo takes the bold off, redo puts it back.
        form.command(Command::Undo);
        assert!(!form.doc.format_at(6).bold);
        form.command(Command::Redo);
        assert!(form.doc.format_at(6).bold);
    }

    #[test]
    fn pending_format_types_in_that_format() {
        let mut form = window();
        form.command(Command::Bold);
        form.command(Command::NextColor);
        form.insert_text("vermelho");
        let format = form.doc.format_at(2);
        assert!(format.bold);
        assert_eq!(format.color, Some(Rgb::BLACK));
        form.command(Command::Align(Alignment::Center));
        assert_eq!(form.doc.paragraphs[0].alignment, Alignment::Center);
        form.command(Command::Bullets);
        assert_eq!(form.doc.paragraphs[0].list, ListKind::Bullet);
        form.command(Command::Bullets);
        assert_eq!(form.doc.paragraphs[0].list, ListKind::None, "the button toggles off");
    }

    #[test]
    fn wrap_click_and_selection_agree() {
        let mut form = window();
        form.set_document(
            Document::from_plain_text("uma linha bem longa que certamente quebra em varias linhas dentro da pagina do WordPad classico, porque a pagina tem margem dos dois lados e a letra nao e tao pequena assim"),
            None,
        );
        relayout(&mut form);
        assert!(form.lines.len() > 1);
        let area = form.text_rect();
        let at = form.position_at(area.x + form.lines[1].indent, area.y + form.line_h);
        assert_eq!(at, form.lines[1].start);
        form.command(Command::SelectAll);
        assert_eq!(form.copy_text().unwrap().chars().count(), form.doc.char_len());
        let cut = form.cut_text().unwrap();
        assert!(!cut.is_empty());
        assert!(form.doc.is_empty());
    }

    #[test]
    fn the_window_paints() {
        let mut form = window();
        form.set_document(Document::from_plain_text("Documento de teste\nsegunda linha"), Some("teste.rtf".into()));
        relayout(&mut form);
        assert_eq!(form.title(), "teste.rtf - WordPad");
        let regular = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        let bold = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap();
        let theme = crate::theme::theme(Era::Win2000);
        let mut fb = Framebuffer::new(SIZE.0, SIZE.1, 0);
        form.paint(&mut fb, theme, &Fonts { regular: &regular, bold: &bold });
        assert_eq!(program_icon(16).width, 16);
    }
}
