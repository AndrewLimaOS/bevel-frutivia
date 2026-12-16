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
