//! The Vista/7 Calculator's Programmer mode, as pure logic with no painting and no
//! window: hex/dec/oct/bin shown at once, Qword/Dword/Word/Byte word sizes, the bit
//! operations (AND, OR, XOR, NOT, shifts, rotates) beside the ordinary arithmetic, and
//! the classic unit conversion the same Calculator offered. A future form paints from
//! [`ProgrammerCalc::display_all`] and feeds button presses back as
//! [`ProgrammerCalc::input_digit`], [`ProgrammerCalc::press`] and friends; nothing in
//! this module knows about eras or pixels. The Standard and Scientific modes already
//! live in `calculator`; this is the mode they were missing.
//!
//! This is a reimplementation of the classic program's documented behaviour. No
//! Microsoft code, binaries or assets are used.
//!
//! Values are a fixed-width bit pattern of the current word size. Hex, octal and
//! binary show the pattern itself; decimal shows it as a signed two's-complement
//! number, the way the Vista/7 Programmer mode does (a Byte `FF` is `-1` in decimal).
//! Arithmetic wraps inside the word size and sets [`ProgrammerCalc::overflowed`] when
//! the true result did not fit the word under either reading of it, signed or
//! unsigned (so a Byte `100 + 100` and a Byte `3 - 5` both report overflow, one for
//! each reading). Division and Mod work on the signed value and truncate
//! toward zero; `Rsh` is a logical shift (zeros enter at the top), `Rol`/`Ror` rotate
//! inside the word size. Typing a digit that would overflow the word size is refused,
//! as is any digit the current base does not have.

/// The four bases of the Programmer mode, in the order the classic window lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    Hex,
    Dec,
    Oct,
    Bin,
}

impl Base {
    pub const ALL: [Self; 4] = [Self::Hex, Self::Dec, Self::Oct, Self::Bin];

    /// The radio-button caption.
    pub fn label(self) -> &'static str {
        match self {
            Self::Hex => "Hex",
            Self::Dec => "Dec",
            Self::Oct => "Oct",
            Self::Bin => "Bin",
        }
    }

    pub fn radix(self) -> u32 {
        match self {
            Self::Hex => 16,
            Self::Dec => 10,
            Self::Oct => 8,
            Self::Bin => 2,
        }
    }

    /// The value of a digit character in this base, or `None` when the base does not
    /// have that digit (an `8` in octal, an `A` outside hex, …). Hex letters are
    /// accepted in either case.
    pub fn digit_value(self, digit: char) -> Option<u32> {
        digit.to_digit(self.radix())
    }

    /// How many digits make one group when digit grouping is on: the classic window
    /// groups hex and binary by four, decimal and octal by three.
    fn group_size(self) -> usize {
        match self {
            Self::Hex | Self::Bin => 4,
            Self::Dec | Self::Oct => 3,
        }
    }
}

/// The four word sizes of the Programmer mode, widest first as listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordSize {
    Qword,
    Dword,
    Word,
    Byte,
}

impl WordSize {
    pub const ALL: [Self; 4] = [Self::Qword, Self::Dword, Self::Word, Self::Byte];

    /// The radio-button caption.
    pub fn label(self) -> &'static str {
        match self {
            Self::Qword => "Qword",
            Self::Dword => "Dword",
            Self::Word => "Word",
            Self::Byte => "Byte",
        }
    }

    pub fn bits(self) -> u32 {
        match self {
            Self::Qword => 64,
            Self::Dword => 32,
            Self::Word => 16,
            Self::Byte => 8,
        }
    }

    /// The bit pattern with every bit of the word set; values are kept inside it.
    pub fn mask(self) -> u64 {
        match self {
            Self::Qword => u64::MAX,
            _ => (1u64 << self.bits()) - 1,
        }
    }

    /// The largest signed decimal value the word holds (`127` for a Byte).
    pub fn max_signed(self) -> i64 {
        match self {
            Self::Qword => i64::MAX,
            _ => (1i64 << (self.bits() - 1)) - 1,
        }
    }

    /// The smallest signed decimal value the word holds (`-128` for a Byte).
    pub fn min_signed(self) -> i64 {
        match self {
            Self::Qword => i64::MIN,
            _ => -(1i64 << (self.bits() - 1)),
        }
    }
}

/// A two-operand button: the arithmetic row and the bit-operation row of the classic
/// window. Shifts and rotates take their count from the second operand, as `Lsh` and
/// `Rsh` always did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Mod,
    And,
    Or,
    Xor,
    ShiftLeft,
    ShiftRight,
    RotateLeft,
    RotateRight,
}

impl BinaryOp {
    /// The button caption.
    pub fn label(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Subtract => "-",
            Self::Multiply => "*",
            Self::Divide => "/",
            Self::Mod => "Mod",
            Self::And => "AND",
            Self::Or => "OR",
            Self::Xor => "XOR",
            Self::ShiftLeft => "Lsh",
            Self::ShiftRight => "Rsh",
            Self::RotateLeft => "Rol",
            Self::RotateRight => "Ror",
        }
    }
}

/// Why the display is showing an error instead of a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalcError {
    DivideByZero,
}

impl core::fmt::Display for CalcError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::DivideByZero => "Cannot divide by zero",
        })
    }
}

impl std::error::Error for CalcError {}

/// Formats a bit pattern in one base at one word size. Decimal is signed (see the
/// module notes); the other bases show the pattern, uppercase, with no leading zeros
/// beyond the number itself. Grouping inserts a space every group of digits.
pub fn format_value(value: u64, base: Base, word_size: WordSize, grouped: bool) -> String {
    let value = value & word_size.mask();
    let (sign, digits) = match base {
        Base::Dec => {
            let signed = sign_extend(value, word_size);
            (if signed < 0 { "-" } else { "" }, signed.unsigned_abs().to_string())
        }
        Base::Hex => ("", format!("{value:X}")),
        Base::Oct => ("", format!("{value:o}")),
        Base::Bin => ("", format!("{value:b}")),
    };
    if grouped {
        format!("{sign}{}", group_digits(&digits, base.group_size()))
    } else {
        format!("{sign}{digits}")
    }
}

/// Reads a bit pattern as a signed two's-complement number of the word size.
pub fn sign_extend(value: u64, word_size: WordSize) -> i64 {
    let bits = word_size.bits();
    let value = value & word_size.mask();
    if bits == 64 {
        value as i64
    } else if value & (1u64 << (bits - 1)) != 0 {
        value as i64 - (1i64 << bits)
    } else {
        value as i64
    }
}

fn group_digits(digits: &str, group: usize) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / group);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % group == 0 {
            out.push(' ');
        }
        out.push(digit);
    }
    out
}

/// The Programmer-mode calculator: one value, one pending operation, and the entry
/// being typed. Defaults match the classic window opening: Dec, Qword, grouping on.
#[derive(Clone, Debug)]
pub struct ProgrammerCalc {
    base: Base,
    word_size: WordSize,
    grouping: bool,
    /// The value shown when not typing (a result, or a unary operation's outcome).
    current: u64,
    /// The digits being typed, in the current base, with a leading `-` for a negative
    /// decimal entry. `None` when the display shows `current` instead.
    entry: Option<String>,
    accumulator: Option<u64>,
    pending: Option<BinaryOp>,
    /// The last `=` operation and its right operand, for pressing `=` again.
    repeat: Option<(BinaryOp, u64)>,
    overflowed: bool,
    error: Option<CalcError>,
}

impl Default for ProgrammerCalc {
    fn default() -> Self {
        Self::new()
    }
}

impl ProgrammerCalc {
    pub fn new() -> Self {
        Self {
            base: Base::Dec,
            word_size: WordSize::Qword,
            grouping: true,
            current: 0,
            entry: None,
            accumulator: None,
            pending: None,
            repeat: None,
            overflowed: false,
            error: None,
        }
    }

    pub fn base(&self) -> Base {
        self.base
    }

    pub fn word_size(&self) -> WordSize {
        self.word_size
    }

    pub fn grouping(&self) -> bool {
        self.grouping
    }

    pub fn set_grouping(&mut self, grouping: bool) {
        self.grouping = grouping;
    }

    /// Whether the last operation's true result did not fit the word size (the value
    /// shown is the wrapped one). Cleared by the next operation or entry.
    pub fn overflowed(&self) -> bool {
        self.overflowed
    }

    pub fn error(&self) -> Option<CalcError> {
        self.error
    }

    /// The pending two-operand operation, for highlighting its button.
    pub fn pending(&self) -> Option<BinaryOp> {
        self.pending
    }

    /// Whether digits are being typed (Backspace and CE act on the entry then).
    pub fn is_entering(&self) -> bool {
        self.entry.is_some()
    }

    /// The current value as a bit pattern inside the word size: the entry being typed,
    /// or the last result.
    pub fn value(&self) -> u64 {
        match &self.entry {
            Some(entry) => self.parse_entry(entry),
            None => self.current & self.word_size.mask(),
        }
    }

    /// The current value read as a signed decimal number.
    pub fn signed_value(&self) -> i64 {
        sign_extend(self.value(), self.word_size)
    }

    /// The main display: the entry as typed (grouped if grouping is on), the result
    /// in the current base, or the error text.
    pub fn display(&self) -> String {
        if let Some(error) = self.error {
            return error.to_string();
        }
        match &self.entry {
            Some(entry) if self.grouping => {
                let (sign, digits) = entry.strip_prefix('-').map_or(("", entry.as_str()), |rest| ("-", rest));
                format!("{sign}{}", group_digits(digits, self.base.group_size()))
            }
            Some(entry) => entry.clone(),
            None => format_value(self.current, self.base, self.word_size, self.grouping),
        }
    }

    /// The value in one base, for the simultaneous Hex/Dec/Oct/Bin readout. While
    /// typing, every base follows the entry.
    pub fn display_in(&self, base: Base) -> String {
        if self.error.is_some() {
            return String::new();
        }
        if base == self.base {
            return self.display();
        }
        format_value(self.value(), base, self.word_size, self.grouping)
    }

    /// All four bases at once, in [`Base::ALL`] order.
    pub fn display_all(&self) -> [(Base, String); 4] {
        Base::ALL.map(|base| (base, self.display_in(base)))
    }

    /// Switches the entry/display base. The value and any pending operation carry
    /// over; an entry being typed is re-rendered in the new base.
    pub fn set_base(&mut self, base: Base) {
        if base == self.base {
            return;
        }
        let value = self.value();
        self.base = base;
        if self.entry.is_some() {
            self.entry = Some(self.render_entry(value));
        }
    }

    /// Switches the word size, truncating the value, the accumulator and a repeated
    /// operand to the narrower width. Truncating bits away sets the overflow flag.
    pub fn set_word_size(&mut self, word_size: WordSize) {
        if word_size == self.word_size {
            return;
        }
        let mask = word_size.mask();
        let value = self.value();
        self.overflowed = value & !mask != 0;
        self.word_size = word_size;
        self.current &= mask;
        if let Some(accumulator) = &mut self.accumulator {
            *accumulator &= mask;
        }
        if let Some((_, operand)) = &mut self.repeat {
            *operand &= mask;
        }
        if self.entry.is_some() {
            self.entry = Some(self.render_entry(value & mask));
        }
    }

    /// Puts a value on the display directly (a form pasting a number, say), masked to
    /// the word size, ending any entry in progress.
    pub fn set_value(&mut self, value: u64) {
        self.error = None;
        self.overflowed = false;
        self.current = value & self.word_size.mask();
        self.entry = None;
    }

    /// Types one digit. Returns `false` — and changes nothing — when the current base
    /// does not have the digit, when it would overflow the word size, or while an
    /// error is showing. A digit typed over a result starts a fresh entry.
    pub fn input_digit(&mut self, digit: char) -> bool {
        if self.error.is_some() {
            return false;
        }
        let Some(digit_value) = self.base.digit_value(digit) else { return false };
        let entry = self.entry.clone().unwrap_or_else(|| "0".to_string());
        let (negative, digits) = entry.strip_prefix('-').map_or((false, entry.as_str()), |rest| (true, rest));
        let magnitude = u128::from_str_radix(digits, self.base.radix()).unwrap_or(0);
        let candidate = magnitude * u128::from(self.base.radix()) + u128::from(digit_value);
        // Decimal entry is signed, so its ceiling is the signed range; the other
        // bases type the bit pattern itself, up to the mask.
        let limit = match (self.base, negative) {
            (Base::Dec, false) => self.word_size.max_signed() as u128,
            (Base::Dec, true) => self.word_size.min_signed().unsigned_abs() as u128,
            _ => u128::from(self.word_size.mask()),
        };
        if candidate > limit {
            return false;
        }
        let sign = if negative { "-" } else { "" };
        self.entry = Some(format!("{sign}{}", render_magnitude(candidate as u64, self.base)));
        self.overflowed = false;
        true
    }

    /// Types a string of digits (a paste, or a form feeding a whole number), stopping
    /// at the first refused digit. A leading `-` in Dec starts a negative entry.
    /// Returns how many characters were accepted.
    pub fn input_str(&mut self, text: &str) -> usize {
        let mut accepted = 0;
        for (index, ch) in text.char_indices() {
            if index == 0 && ch == '-' && self.base == Base::Dec && self.error.is_none() {
                self.entry = Some("-0".to_string());
                accepted += 1;
                continue;
            }
            if !self.input_digit(ch) {
                break;
            }
            accepted += 1;
        }
        accepted
    }

    /// Backspace: removes the last typed digit. Does nothing over a result.
    pub fn backspace(&mut self) {
        let Some(entry) = &mut self.entry else { return };
        entry.pop();
        if entry.is_empty() || entry == "-" {
            *entry = "0".to_string();
        }
    }

    /// CE: clears the entry (or the displayed result) to zero, keeping any pending
    /// operation. Also clears an error, as the classic window allows.
    pub fn clear_entry(&mut self) {
        self.error = None;
        self.overflowed = false;
        self.current = 0;
        self.entry = Some("0".to_string());
    }

    /// C: everything back to zero, keeping base, word size and grouping.
    pub fn clear(&mut self) {
        self.current = 0;
        self.entry = None;
        self.accumulator = None;
        self.pending = None;
        self.repeat = None;
        self.overflowed = false;
        self.error = None;
    }

    /// The `+/-` button: two's-complement negation inside the word size. While typing
    /// a decimal entry it flips the entry's sign instead, so `-128` can be typed in
    /// Byte size even though `128` cannot.
    pub fn negate(&mut self) {
        if self.error.is_some() {
            return;
        }
        if self.base == Base::Dec {
            if let Some(entry) = &self.entry {
                let flipped = match entry.strip_prefix('-') {
                    Some(rest) => {
                        // -128 in a Byte has no positive twin; negating it stays put
                        // and reports overflow, like the arithmetic does.
                        if rest.parse::<i64>().unwrap_or(0) > self.word_size.max_signed() {
                            self.overflowed = true;
                            return;
                        }
                        rest.to_string()
                    }
                    None => format!("-{entry}"),
                };
                self.entry = Some(flipped);
                self.overflowed = false;
                return;
            }
        }
        let value = self.value();
        let negated = value.wrapping_neg() & self.word_size.mask();
        self.overflowed = value == (1u64 << (self.word_size.bits() - 1));
        self.current = negated;
        self.entry = None;
    }

    /// The NOT button: every bit of the word flipped.
    pub fn not(&mut self) {
        if self.error.is_some() {
            return;
        }
        self.current = !self.value() & self.word_size.mask();
        self.entry = None;
        self.overflowed = false;
    }

    /// Presses a two-operand button. With an operation already pending and a fresh
    /// entry typed, the pending operation is evaluated first (chaining, as the
    /// classic window does); pressing two operation buttons in a row just replaces
    /// the pending one.
    pub fn press(&mut self, op: BinaryOp) {
        if self.error.is_some() {
            return;
        }
        match (self.pending, self.accumulator) {
            (Some(pending), Some(accumulator)) if self.entry.is_some() => {
                match self.evaluate(pending, accumulator, self.value()) {
                    Ok((result, overflowed)) => {
                        self.accumulator = Some(result);
                        self.current = result;
                        self.overflowed = overflowed;
                    }
                    Err(error) => return self.fail(error),
                }
            }
            _ => {
                self.accumulator = Some(self.value());
                self.current = self.value();
            }
        }
        self.pending = Some(op);
        self.entry = None;
        self.repeat = None;
    }

    /// The `=` button. With nothing pending, pressing it again repeats the last
    /// operation with the same right operand.
    pub fn equals(&mut self) {
        if self.error.is_some() {
            return;
        }
        let (op, left, right) = match (self.pending, self.accumulator, self.repeat) {
            (Some(op), Some(accumulator), _) => (op, accumulator, self.value()),
            (None, _, Some((op, operand))) => (op, self.value(), operand),
            _ => return,
        };
        match self.evaluate(op, left, right) {
            Ok((result, overflowed)) => {
                self.current = result;
                self.overflowed = overflowed;
                self.repeat = Some((op, right));
                self.pending = None;
                self.accumulator = None;
                self.entry = None;
            }
            Err(error) => self.fail(error),
        }
    }

    fn fail(&mut self, error: CalcError) {
        self.error = Some(error);
        self.entry = None;
        self.pending = None;
        self.accumulator = None;
        self.repeat = None;
    }

    /// One operation on two bit patterns, returning the wrapped result and whether
    /// the true result overflowed the word size.
    fn evaluate(&self, op: BinaryOp, left: u64, right: u64) -> Result<(u64, bool), CalcError> {
        let mask = self.word_size.mask();
        let bits = self.word_size.bits();
        let (left, right) = (left & mask, right & mask);
        let result = match op {
            BinaryOp::Add | BinaryOp::Subtract | BinaryOp::Multiply => {
                // Overflow under either reading of the word: unsigned wrap, or a
                // signed result outside the word's signed range.
                let (unsigned, signed) = match op {
                    BinaryOp::Add => (
                        u128::from(left) + u128::from(right),
                        i128::from(sign_extend(left, self.word_size)) + i128::from(sign_extend(right, self.word_size)),
                    ),
                    BinaryOp::Subtract => (
                        u128::from(left.wrapping_sub(right) & mask),
                        i128::from(sign_extend(left, self.word_size)) - i128::from(sign_extend(right, self.word_size)),
                    ),
                    _ => (
                        u128::from(left) * u128::from(right),
                        i128::from(sign_extend(left, self.word_size)) * i128::from(sign_extend(right, self.word_size)),
                    ),
                };
                let unsigned_overflow = match op {
                    BinaryOp::Subtract => left < right,
                    _ => unsigned > u128::from(mask),
                };
                let signed_overflow =
                    signed < i128::from(self.word_size.min_signed())
                        || signed > i128::from(self.word_size.max_signed());
                (unsigned as u64 & mask, unsigned_overflow || signed_overflow)
            }
            BinaryOp::Divide | BinaryOp::Mod => {
                let (left, right) = (sign_extend(left, self.word_size), sign_extend(right, self.word_size));
                if right == 0 {
                    return Err(CalcError::DivideByZero);
                }
                // The one signed overflow: the most negative value divided by -1.
                let overflowed = left == self.word_size.min_signed() && right == -1;
                let value = if op == BinaryOp::Divide { left.wrapping_div(right) } else { left.wrapping_rem(right) };
                (value as u64 & mask, overflowed)
            }
            BinaryOp::And => (left & right, false),
            BinaryOp::Or => (left | right, false),
            BinaryOp::Xor => (left ^ right, false),
            BinaryOp::ShiftLeft => {
                if right >= u64::from(bits) {
                    (0, left != 0)
                } else {
                    let full = u128::from(left) << right;
                    (full as u64 & mask, full > u128::from(mask))
                }
            }
            BinaryOp::ShiftRight => {
                if right >= u64::from(bits) {
                    (0, false)
                } else {
                    (left >> right, false)
                }
            }
            BinaryOp::RotateLeft => {
                let count = (right % u64::from(bits)) as u32;
                ((left << count | left >> ((bits - count) % bits)) & mask, false)
            }
            BinaryOp::RotateRight => {
                let count = (right % u64::from(bits)) as u32;
                ((left >> count | left << ((bits - count) % bits)) & mask, false)
            }
        };
        Ok(result)
    }

    /// The bit pattern an entry string names, in the current base.
    fn parse_entry(&self, entry: &str) -> u64 {
        let (negative, digits) = entry.strip_prefix('-').map_or((false, entry), |rest| (true, rest));
        let magnitude = u64::from_str_radix(digits, self.base.radix()).unwrap_or(0);
        let value = if negative { magnitude.wrapping_neg() } else { magnitude };
        value & self.word_size.mask()
    }

    /// An entry string naming a value in the current base (decimal signed).
    fn render_entry(&self, value: u64) -> String {
        format_value(value, self.base, self.word_size, false)
    }
}

/// Renders a magnitude (no sign) in a base, uppercase, for building entry strings.
fn render_magnitude(value: u64, base: Base) -> String {
    match base {
        Base::Hex => format!("{value:X}"),
        Base::Dec => value.to_string(),
        Base::Oct => format!("{value:o}"),
        Base::Bin => format!("{value:b}"),
    }
}

/// The classic Calculator's unit conversion: the nine categories the Vista/7 window
/// offered, with the units it listed. Factors are the exact definitions where one
/// exists (the inch is exactly 25.4 mm, the pound exactly 0.45359237 kg, the US gallon
/// exactly 3.785411784 litres, the electronvolt exactly 1.602176634e-19 J), so
/// conversions round-trip to within floating-point noise. Temperature is affine, not
/// a ratio, and is handled by the same formula through each unit's offset.
pub mod units {
    /// A conversion category, in the order the classic window listed them.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Category {
        Length,
        Mass,
        Temperature,
        Area,
        Volume,
        Energy,
        Power,
        Speed,
        Time,
    }

    impl Category {
        pub const ALL: [Self; 9] = [
            Self::Length,
            Self::Mass,
            Self::Temperature,
            Self::Area,
            Self::Volume,
            Self::Energy,
            Self::Power,
            Self::Speed,
            Self::Time,
        ];

        pub fn label(self) -> &'static str {
            match self {
                Self::Length => "Length",
                Self::Mass => "Mass",
                Self::Temperature => "Temperature",
                Self::Area => "Area",
                Self::Volume => "Volume",
                Self::Energy => "Energy",
                Self::Power => "Power",
                Self::Speed => "Speed",
                Self::Time => "Time",
            }
        }
    }

    /// One unit. A value converts to the category's base unit as
    /// `(value + offset) * factor` and back as `base / factor - offset`; the offset
    /// is zero for every ratio unit and carries the temperature scales.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Unit {
        pub name: &'static str,
        pub symbol: &'static str,
        pub category: Category,
        pub factor: f64,
        pub offset: f64,
    }

    const fn unit(name: &'static str, symbol: &'static str, category: Category, factor: f64) -> Unit {
        Unit { name, symbol, category, factor, offset: 0.0 }
    }

    /// Length, base metre. Imperial lengths hang off the exact inch (25.4 mm).
    pub const LENGTH: &[Unit] = &[
        unit("Millimetre", "mm", Category::Length, 0.001),
        unit("Centimetre", "cm", Category::Length, 0.01),
        unit("Metre", "m", Category::Length, 1.0),
        unit("Kilometre", "km", Category::Length, 1_000.0),
        unit("Inch", "in", Category::Length, 0.0254),
        unit("Foot", "ft", Category::Length, 0.3048),
        unit("Yard", "yd", Category::Length, 0.9144),
        unit("Mile", "mi", Category::Length, 1_609.344),
        unit("Nautical mile", "nmi", Category::Length, 1_852.0),
        unit("Angstrom", "Å", Category::Length, 1e-10),
    ];

    /// Mass, base kilogram. Imperial masses hang off the exact pound (0.45359237 kg).
    pub const MASS: &[Unit] = &[
        unit("Milligram", "mg", Category::Mass, 1e-6),
        unit("Gram", "g", Category::Mass, 0.001),
        unit("Kilogram", "kg", Category::Mass, 1.0),
        unit("Tonne", "t", Category::Mass, 1_000.0),
        unit("Carat", "ct", Category::Mass, 0.0002),
        unit("Grain", "gr", Category::Mass, 0.000_064_798_91),
        unit("Ounce", "oz", Category::Mass, 0.028_349_523_125),
        unit("Pound", "lb", Category::Mass, 0.453_592_37),
        unit("Stone", "st", Category::Mass, 6.350_293_18),
        unit("Short ton", "ton", Category::Mass, 907.184_74),
        unit("Long ton", "long ton", Category::Mass, 1_016.046_908_8),
    ];

    /// Temperature, base degree Celsius. The offsets carry the scales' zero points:
    /// `°C = (°F - 32) * 5/9`, `°C = K - 273.15`, `°C = (°R - 491.67) * 5/9`.
    pub const TEMPERATURE: &[Unit] = &[
        Unit { name: "Celsius", symbol: "°C", category: Category::Temperature, factor: 1.0, offset: 0.0 },
        Unit { name: "Fahrenheit", symbol: "°F", category: Category::Temperature, factor: 5.0 / 9.0, offset: -32.0 },
        Unit { name: "Kelvin", symbol: "K", category: Category::Temperature, factor: 1.0, offset: -273.15 },
        Unit { name: "Rankine", symbol: "°R", category: Category::Temperature, factor: 5.0 / 9.0, offset: -491.67 },
    ];

    /// Area, base square metre. The acre is exactly 43,560 square feet.
    pub const AREA: &[Unit] = &[
        unit("Square centimetre", "cm²", Category::Area, 0.0001),
        unit("Square metre", "m²", Category::Area, 1.0),
        unit("Hectare", "ha", Category::Area, 10_000.0),
        unit("Square kilometre", "km²", Category::Area, 1_000_000.0),
        unit("Square inch", "in²", Category::Area, 0.000_645_16),
        unit("Square foot", "ft²", Category::Area, 0.092_903_04),
        unit("Square yard", "yd²", Category::Area, 0.836_127_36),
        unit("Acre", "acre", Category::Area, 4_046.856_422_4),
        unit("Square mile", "mi²", Category::Area, 2_589_988.110_336),
    ];

    /// Volume, base litre. US liquid measures hang off the exact gallon
    /// (231 cubic inches = 3.785411784 litres).
    pub const VOLUME: &[Unit] = &[
        unit("Millilitre", "mL", Category::Volume, 0.001),
        unit("Litre", "L", Category::Volume, 1.0),
        unit("Cubic metre", "m³", Category::Volume, 1_000.0),
        unit("Teaspoon (US)", "tsp", Category::Volume, 0.004_928_921_593_75),
        unit("Tablespoon (US)", "tbsp", Category::Volume, 0.014_786_764_781_25),
        unit("Fluid ounce (US)", "fl oz", Category::Volume, 0.029_573_529_562_5),
        unit("Cup (US)", "cup", Category::Volume, 0.236_588_236_5),
        unit("Pint (US)", "pt", Category::Volume, 0.473_176_473),
        unit("Quart (US)", "qt", Category::Volume, 0.946_352_946),
        unit("Gallon (US)", "gal", Category::Volume, 3.785_411_784),
        unit("Cubic inch", "in³", Category::Volume, 0.016_387_064),
        unit("Cubic foot", "ft³", Category::Volume, 28.316_846_592),
        unit("Cubic yard", "yd³", Category::Volume, 764.554_857_984),
    ];

    /// Energy, base joule. The calorie is the thermochemical one (exactly 4.184 J),
    /// the BTU the International Table one (1055.05585262 J).
    pub const ENERGY: &[Unit] = &[
        unit("Joule", "J", Category::Energy, 1.0),
        unit("Kilojoule", "kJ", Category::Energy, 1_000.0),
        unit("Calorie", "cal", Category::Energy, 4.184),
        unit("Kilocalorie", "kcal", Category::Energy, 4_184.0),
        unit("Watt-hour", "Wh", Category::Energy, 3_600.0),
        unit("Kilowatt-hour", "kWh", Category::Energy, 3_600_000.0),
        unit("British thermal unit", "BTU", Category::Energy, 1_055.055_852_62),
        unit("Foot-pound", "ft·lbf", Category::Energy, 1.355_817_948_331_400_4),
        unit("Electronvolt", "eV", Category::Energy, 1.602_176_634e-19),
        unit("Erg", "erg", Category::Energy, 1e-7),
    ];

    /// Power, base watt. Horsepower is the mechanical one (550 foot-pounds per
    /// second = 745.6998715822702 W).
    pub const POWER: &[Unit] = &[
        unit("Watt", "W", Category::Power, 1.0),
        unit("Kilowatt", "kW", Category::Power, 1_000.0),
        unit("Megawatt", "MW", Category::Power, 1_000_000.0),
        unit("Horsepower", "hp", Category::Power, 745.699_871_582_270_2),
        unit("BTU per hour", "BTU/h", Category::Power, 1_055.055_852_62 / 3_600.0),
        unit("Calorie per second", "cal/s", Category::Power, 4.184),
        unit("Foot-pound per second", "ft·lbf/s", Category::Power, 1.355_817_948_331_400_4),
    ];

    /// Speed, base metre per second. The knot is one nautical mile per hour; Mach is
    /// left out, as it depends on the air the classic window could not know either.
    pub const SPEED: &[Unit] = &[
        unit("Metre per second", "m/s", Category::Speed, 1.0),
        unit("Kilometre per hour", "km/h", Category::Speed, 1.0 / 3.6),
        unit("Mile per hour", "mph", Category::Speed, 0.447_04),
        unit("Knot", "kn", Category::Speed, 1_852.0 / 3_600.0),
        unit("Foot per second", "ft/s", Category::Speed, 0.3048),
        unit("Centimetre per second", "cm/s", Category::Speed, 0.01),
    ];

    /// Time, base second. The year is the Julian year of exactly 365.25 days, the
    /// definition astronomy and the classic conversion both use.
    pub const TIME: &[Unit] = &[
        unit("Millisecond", "ms", Category::Time, 0.001),
        unit("Second", "s", Category::Time, 1.0),
        unit("Minute", "min", Category::Time, 60.0),
        unit("Hour", "h", Category::Time, 3_600.0),
        unit("Day", "d", Category::Time, 86_400.0),
        unit("Week", "wk", Category::Time, 604_800.0),
        unit("Year", "yr", Category::Time, 31_557_600.0),
    ];

    /// The units of one category, in the order a form should list them.
    pub fn units(category: Category) -> &'static [Unit] {
        match category {
            Category::Length => LENGTH,
            Category::Mass => MASS,
            Category::Temperature => TEMPERATURE,
            Category::Area => AREA,
            Category::Volume => VOLUME,
            Category::Energy => ENERGY,
            Category::Power => POWER,
            Category::Speed => SPEED,
            Category::Time => TIME,
        }
    }

    /// Finds a unit in a category by name or symbol, case-insensitively.
    pub fn find(category: Category, name_or_symbol: &str) -> Option<&'static Unit> {
        units(category)
            .iter()
            .find(|unit| {
                unit.name.eq_ignore_ascii_case(name_or_symbol) || unit.symbol.eq_ignore_ascii_case(name_or_symbol)
            })
    }

    /// Converts a value between two units of the same category. `None` when the
    /// categories differ (converting metres to kilograms is a form bug, not a number).
    pub fn convert(value: f64, from: &Unit, to: &Unit) -> Option<f64> {
        if from.category != to.category {
            return None;
        }
        let base = (value + from.offset) * from.factor;
        Some(base / to.factor - to.offset)
    }

    /// Converts by unit name or symbol within a category.
    pub fn convert_by_name(value: f64, category: Category, from: &str, to: &str) -> Option<f64> {
        convert(value, find(category, from)?, find(category, to)?)
    }
}

#[cfg(test)]
mod tests {
    use super::units::{self, Category};
    use super::*;

    fn make_calc(base: Base, size: WordSize) -> ProgrammerCalc {
        let mut calc = ProgrammerCalc::new();
        calc.set_base(base);
        calc.set_word_size(size);
        calc
    }

    #[test]
    fn simultaneous_display_in_all_bases() {
        let mut calc = make_calc(Base::Hex, WordSize::Byte);
        assert_eq!(calc.input_str("FF"), 2);
        let all = calc.display_all();
        assert_eq!(all[0], (Base::Hex, "FF".to_string()));
        assert_eq!(all[1], (Base::Dec, "-1".to_string()), "decimal is signed");
        assert_eq!(all[2], (Base::Oct, "377".to_string()));
        assert_eq!(all[3], (Base::Bin, "1111 1111".to_string()));
        assert_eq!(calc.signed_value(), -1);
        calc.set_grouping(false);
        assert_eq!(calc.display_in(Base::Bin), "11111111");
    }

    #[test]
    fn grouping_by_base() {
        assert_eq!(format_value(1_234_567, Base::Dec, WordSize::Dword, true), "1 234 567");
        assert_eq!(format_value(0xDEAD_BEEF, Base::Hex, WordSize::Dword, true), "DEAD BEEF");
        assert_eq!(format_value(0o1234567, Base::Oct, WordSize::Dword, true), "1 234 567");
        assert_eq!(format_value(u64::MAX, Base::Dec, WordSize::Qword, true), "-1");
        assert_eq!(format_value(0, Base::Bin, WordSize::Byte, true), "0");
    }

    #[test]
    fn invalid_digits_are_refused_per_base() {
        let mut calc = make_calc(Base::Oct, WordSize::Dword);
        assert!(calc.input_digit('7'));
        assert!(!calc.input_digit('8'));
        assert!(!calc.input_digit('A'));
        assert_eq!(calc.display(), "7");
        calc.set_base(Base::Bin);
        calc.clear();
        assert_eq!(calc.input_str("102"), 2, "stops at the digit bin does not have");
        assert_eq!(calc.value(), 2);
        calc.set_base(Base::Hex);
        calc.clear();
        assert_eq!(calc.input_str("aF"), 2, "hex takes either case");
        assert_eq!(calc.display(), "AF");
    }

    #[test]
    fn entry_overflow_is_refused() {
        let mut calc = make_calc(Base::Hex, WordSize::Byte);
        assert_eq!(calc.input_str("FF"), 2);
        assert!(!calc.input_digit('0'), "a third hex digit does not fit a Byte");
        assert_eq!(calc.value(), 0xFF);
        let mut calc = make_calc(Base::Dec, WordSize::Byte);
        assert_eq!(calc.input_str("127"), 3);
        calc.clear();
        assert_eq!(calc.input_str("128"), 2, "128 is past a Byte's signed ceiling");
        assert_eq!(calc.value(), 12);
        calc.clear();
        assert_eq!(calc.input_str("-128"), 4, "but -128 fits");
        assert_eq!(calc.signed_value(), -128);
        assert_eq!(calc.display(), "-128");
        assert_eq!(calc.display_in(Base::Hex), "80");
    }

    #[test]
    fn word_size_truncates_and_reports() {
        let mut calc = make_calc(Base::Hex, WordSize::Dword);
        calc.input_str("1234");
        calc.set_word_size(WordSize::Byte);
        assert_eq!(calc.value(), 0x34);
        assert!(calc.overflowed());
        calc.set_word_size(WordSize::Word);
        assert_eq!(calc.value(), 0x34);
        assert!(!calc.overflowed());
    }

    #[test]
    fn bit_operations() {
        let mut calc = make_calc(Base::Hex, WordSize::Byte);
        calc.input_str("F0");
        calc.press(BinaryOp::And);
        calc.input_str("3C");
        calc.equals();
        assert_eq!(calc.value(), 0x30);
        calc.press(BinaryOp::Or);
        calc.input_str("0F");
        calc.equals();
        assert_eq!(calc.value(), 0x3F);
        calc.press(BinaryOp::Xor);
        calc.input_str("FF");
        calc.equals();
        assert_eq!(calc.value(), 0xC0);
        calc.not();
        assert_eq!(calc.value(), 0x3F);
        assert_eq!(calc.display_in(Base::Dec), "63");
    }

    #[test]
    fn shifts_and_rotates_stay_in_the_word() {
        let mut calc = make_calc(Base::Hex, WordSize::Byte);
        calc.input_str("81");
        calc.press(BinaryOp::RotateLeft);
        calc.input_digit('1');
        calc.equals();
        assert_eq!(calc.value(), 0x03, "the top bit rotates into the bottom");
        calc.press(BinaryOp::RotateRight);
        calc.input_digit('1');
        calc.equals();
        assert_eq!(calc.value(), 0x81);
        calc.press(BinaryOp::ShiftLeft);
        calc.input_digit('1');
        calc.equals();
        assert_eq!(calc.value(), 0x02);
        assert!(calc.overflowed(), "a bit was shifted out");
        calc.press(BinaryOp::ShiftRight);
        calc.input_digit('1');
        calc.equals();
        assert_eq!(calc.value(), 0x01);
        calc.press(BinaryOp::ShiftLeft);
        calc.input_str("20");
        calc.equals();
        assert_eq!(calc.value(), 0, "shifting by more than the width empties the word");
    }

    #[test]
    fn arithmetic_wraps_with_overflow_flag() {
        let mut calc = make_calc(Base::Dec, WordSize::Byte);
        calc.input_str("100");
        calc.press(BinaryOp::Add);
        calc.input_str("100");
        calc.equals();
        assert_eq!(calc.signed_value(), -56, "200 wrapped in a Byte");
        assert!(calc.overflowed());
        calc.clear();
        calc.input_str("3");
        calc.press(BinaryOp::Subtract);
        calc.input_str("5");
        calc.equals();
        assert_eq!(calc.signed_value(), -2);
        assert!(calc.overflowed(), "unsigned borrow");
        calc.clear();
        calc.input_str("16");
        calc.press(BinaryOp::Multiply);
        calc.input_str("16");
        calc.equals();
        assert_eq!(calc.value(), 0);
        assert!(calc.overflowed());
    }

    #[test]
    fn signed_division_and_mod() {
        let mut calc = make_calc(Base::Dec, WordSize::Word);
        calc.input_str("-7");
        calc.press(BinaryOp::Divide);
        calc.input_digit('2');
        calc.equals();
        assert_eq!(calc.signed_value(), -3, "truncates toward zero");
        calc.clear();
        calc.input_str("-7");
        calc.press(BinaryOp::Mod);
        calc.input_digit('2');
        calc.equals();
        assert_eq!(calc.signed_value(), -1, "remainder takes the dividend's sign");
    }

    #[test]
    fn divide_by_zero_errors_until_cleared() {
        let mut calc = make_calc(Base::Dec, WordSize::Dword);
        calc.input_digit('5');
        calc.press(BinaryOp::Divide);
        calc.input_digit('0');
        calc.equals();
        assert_eq!(calc.error(), Some(CalcError::DivideByZero));
        assert_eq!(calc.display(), "Cannot divide by zero");
        assert!(!calc.input_digit('1'), "digits are refused over an error");
        calc.clear_entry();
        assert_eq!(calc.error(), None);
        assert!(calc.input_digit('1'));
    }

    #[test]
    fn chaining_and_repeat_equals() {
        let mut calc = make_calc(Base::Dec, WordSize::Dword);
        calc.input_digit('2');
        calc.press(BinaryOp::Add);
        calc.input_digit('3');
        calc.press(BinaryOp::Add);
        assert_eq!(calc.display(), "5", "the pending operation evaluated on chaining");
        calc.input_digit('4');
        calc.equals();
        assert_eq!(calc.value(), 9);
        calc.equals();
        assert_eq!(calc.value(), 13, "equals repeats +4");
        // Two operation buttons in a row replace the pending one.
        calc.clear();
        calc.input_digit('6');
        calc.press(BinaryOp::Add);
        calc.press(BinaryOp::Multiply);
        calc.input_digit('7');
        calc.equals();
        assert_eq!(calc.value(), 42);
    }

    #[test]
    fn negate_in_each_base() {
        let mut calc = make_calc(Base::Dec, WordSize::Byte);
        calc.input_str("5");
        calc.negate();
        assert_eq!(calc.display(), "-5");
        calc.negate();
        assert_eq!(calc.display(), "5");
        calc.clear();
        calc.input_str("-128");
        calc.negate();
        assert_eq!(calc.signed_value(), -128, "no positive twin in a Byte");
        assert!(calc.overflowed());
        let mut calc = make_calc(Base::Hex, WordSize::Byte);
        calc.input_str("1");
        calc.negate();
        assert_eq!(calc.value(), 0xFF);
        assert_eq!(calc.display_in(Base::Dec), "-1");
    }

    #[test]
    fn base_switch_mid_entry_and_backspace() {
        let mut calc = make_calc(Base::Dec, WordSize::Word);
        calc.input_str("255");
        calc.set_base(Base::Hex);
        assert_eq!(calc.display(), "FF");
        assert!(calc.is_entering());
        calc.backspace();
        assert_eq!(calc.display(), "F");
        assert_eq!(calc.value(), 15);
        calc.backspace();
        assert_eq!(calc.display(), "0");
        calc.set_base(Base::Dec);
        calc.input_str("12");
        calc.clear_entry();
        assert_eq!(calc.display(), "0");
        calc.clear();
        assert_eq!(calc.display(), "0");
        assert_eq!(calc.pending(), None);
    }

    #[test]
    fn qword_extremes() {
        let mut calc = ProgrammerCalc::new();
        assert_eq!(calc.input_str("9223372036854775807"), 19);
        assert_eq!(calc.signed_value(), i64::MAX);
        calc.clear();
        assert_eq!(calc.input_str("-9223372036854775808"), 20);
        assert_eq!(calc.signed_value(), i64::MIN);
        calc.set_base(Base::Hex);
        assert_eq!(calc.display(), "8000 0000 0000 0000");
    }

    #[test]
    fn unit_conversion_exact_factors() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9 * b.abs().max(1.0);
        assert!(close(units::convert_by_name(1.0, Category::Length, "Mile", "Metre").unwrap(), 1_609.344));
        assert!(close(units::convert_by_name(1.0, Category::Length, "in", "mm").unwrap(), 25.4));
        assert!(close(units::convert_by_name(1.0, Category::Mass, "lb", "kg").unwrap(), 0.453_592_37));
        assert!(close(units::convert_by_name(16.0, Category::Mass, "oz", "lb").unwrap(), 1.0));
        assert!(close(units::convert_by_name(1.0, Category::Volume, "gal", "L").unwrap(), 3.785_411_784));
        assert!(close(units::convert_by_name(1.0, Category::Area, "acre", "m²").unwrap(), 4_046.856_422_4));
        assert!(close(units::convert_by_name(1.0, Category::Energy, "kWh", "J").unwrap(), 3_600_000.0));
        assert!(close(units::convert_by_name(1.0, Category::Power, "hp", "W").unwrap(), 745.699_871_582_270_2));
        assert!(close(units::convert_by_name(60.0, Category::Speed, "mph", "km/h").unwrap(), 96.560_64));
        assert!(close(units::convert_by_name(1.0, Category::Time, "yr", "d").unwrap(), 365.25));
    }

    #[test]
    fn unit_conversion_temperature_is_affine() {
        let convert =
            |v: f64, from: &str, to: &str| units::convert_by_name(v, Category::Temperature, from, to).unwrap();
        assert!((convert(100.0, "°C", "°F") - 212.0).abs() < 1e-9);
        assert!((convert(32.0, "Fahrenheit", "Celsius")).abs() < 1e-9);
        assert!((convert(-40.0, "°C", "°F") + 40.0).abs() < 1e-9, "the scales cross at -40");
        assert!((convert(0.0, "K", "°C") + 273.15).abs() < 1e-9);
        assert!((convert(491.67, "°R", "°C")).abs() < 1e-9);
    }

    #[test]
    fn unit_conversion_round_trips_and_rejects_mismatch() {
        for category in Category::ALL {
            let table = units::units(category);
            assert!(table.len() >= 4, "{} has units", category.label());
            for from in table {
                for to in table {
                    let there = units::convert(123.456, from, to).unwrap();
                    let back = units::convert(there, to, from).unwrap();
                    assert!((back - 123.456).abs() < 1e-6, "{} {} -> {}", category.label(), from.name, to.name);
                }
            }
        }
        let metre = units::find(Category::Length, "m").unwrap();
        let kilogram = units::find(Category::Mass, "kg").unwrap();
        assert_eq!(units::convert(1.0, metre, kilogram), None);
        assert_eq!(units::convert_by_name(1.0, Category::Length, "m", "furlong"), None);
    }
}
