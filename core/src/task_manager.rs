//! Classic Task Manager, recreated natively as pure logic (Bevel Frutivia),
//! in both shapes people know: the Windows 7 style (Applications, Processes,
//! Performance, Services, Users) and the Windows 10 style (Processes,
//! Performance, Startup, Users, Details, Services, with processes grouped
//! into Apps / Background processes / Windows processes).
//!
//! This is a clean-room reimplementation of that documented behaviour; no
//! Microsoft code, binaries or artwork are used, and nothing here downloads
//! or embeds a redistributed original.
//!
//! The core never reads processes, services or users itself and never ends
//! anything. The host supplies a [`Snapshot`] built from the operating
//! system's own APIs (on Windows, process enumeration; on Linux, `/proc`)
//! and paints from the accessors here. Sorting, grouping, totals, selection
//! and formatting all live in the core so they can be tested headless.
//!
//! "End task" is modelled as an *intention*, not an action:
//! [`Snapshot::request_end_task`] only describes what the person asked for,
//! including the warning the confirmation dialog should show. The host shows
//! that confirmation, and only then asks the operating system to end the
//! process, with the person's own privileges. This module cannot terminate,
//! suspend or otherwise modify any process, and a host must refuse or
//! strongly warn on the critical system processes flagged by
//! [`EndTaskWarning::CriticalSystemProcess`].

/// Which classic shape the form paints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Style {
    /// Windows 7 style: Applications first, flat process list.
    #[default]
    Win7,
    /// Windows 10 style: grouped Processes first, Details and Startup tabs.
    Win10,
}

impl Style {
    /// Both styles, oldest first.
    pub const ALL: [Self; 2] = [Self::Win7, Self::Win10];

    /// Short label for a style picker.
    pub fn label(self) -> &'static str {
        match self {
            Self::Win7 => "Windows 7 style",
            Self::Win10 => "Windows 10 style",
        }
    }

    /// The tabs this style shows, in tab-strip order.
    pub fn tabs(self) -> &'static [Tab] {
        match self {
            Self::Win7 => &[Tab::Applications, Tab::Processes, Tab::Performance, Tab::Services, Tab::Users],
            Self::Win10 => &[Tab::Processes, Tab::Performance, Tab::Startup, Tab::Users, Tab::Details, Tab::Services],
        }
    }

    /// The tab shown first when the window opens.
    pub fn first_tab(self) -> Tab {
        self.tabs()[0]
    }

    /// True when the Processes tab groups rows (Windows 10 style) instead of
    /// listing them flat (Windows 7 style).
    pub fn groups_processes(self) -> bool {
        matches!(self, Self::Win10)
    }
}

/// One tab of the classic window. Which tabs exist depends on [`Style`];
/// see [`Style::tabs`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Applications,
    Processes,
    Performance,
    Services,
    Users,
    Details,
    Startup,
}

impl Tab {
    /// Every tab either style knows.
    pub const ALL: [Self; 7] = [
        Self::Applications,
        Self::Processes,
        Self::Performance,
        Self::Services,
        Self::Users,
        Self::Details,
        Self::Startup,
    ];

    /// The tab's caption.
    pub fn label(self) -> &'static str {
        match self {
            Self::Applications => "Applications",
            Self::Processes => "Processes",
            Self::Performance => "Performance",
            Self::Services => "Services",
            Self::Users => "Users",
            Self::Details => "Details",
            Self::Startup => "Startup",
        }
    }

    /// Column captions for the tab's list, in the given style. Performance is
    /// graphs, not a list, so it has no columns. The Windows 10 Processes
    /// tab is the friendly summary (Name / Status / CPU / Memory); the
    /// Windows 7 Processes tab and the Windows 10 Details tab are the full
    /// technical list.
    pub fn columns(self, style: Style) -> &'static [&'static str] {
        match (self, style) {
            (Self::Applications, _) => &["Task", "Status"],
            (Self::Processes, Style::Win10) => &["Name", "Status", "CPU", "Memory"],
            (Self::Processes, Style::Win7) | (Self::Details, _) => {
                &["Image Name", "PID", "User Name", "CPU", "Memory", "Status", "Description"]
            }
            (Self::Performance, _) => &[],
            (Self::Services, _) => &["Name", "PID", "Description", "Status", "Group"],
            (Self::Users, _) => &["User", "Session", "Status", "CPU", "Memory"],
            (Self::Startup, _) => &["Name", "Publisher", "Status", "Startup impact"],
        }
    }
}

/// How a process is doing, as the Status column words it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ProcessState {
    #[default]
    Running,
    Suspended,
    NotResponding,
    Stopped,
}

impl ProcessState {
    /// Status column text.
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Suspended => "Suspended",
            Self::NotResponding => "Not responding",
            Self::Stopped => "Stopped",
        }
    }
}

/// Which Windows 10 group a process belongs to. The host classifies; the
/// core only groups and totals. In the Windows 7 style the group is unused
/// except for the Applications tab, which lists windowed apps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Group {
    /// A foreground app, normally with a window.
    App,
    /// A background process belonging to the person's session.
    #[default]
    Background,
    /// A Windows/system process.
    Windows,
}

impl Group {
    /// Groups in the order the Windows 10 tab stacks them.
    pub const ALL: [Self; 3] = [Self::App, Self::Background, Self::Windows];

    /// Group header text, as the classic tab words it.
    pub fn label(self) -> &'static str {
        match self {
            Self::App => "Apps",
            Self::Background => "Background processes",
            Self::Windows => "Windows processes",
        }
    }
}

/// One process row, as supplied by the host. CPU is the normalised 0–100
/// percent the classic window shows (share of total capacity, all cores);
/// memory is the working set in bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    /// Process id.
    pub pid: u32,
    /// Image name, e.g. `explorer.exe`.
    pub name: String,
    /// Friendly description, e.g. "Windows Explorer"; may be empty.
    pub description: String,
    /// CPU share, 0.0–100.0; sanitised by [`Process::new`].
    pub cpu_percent: f32,
    /// Working set in bytes.
    pub memory_bytes: u64,
    /// Owning user name, e.g. the person's name or `SYSTEM`.
    pub user: String,
    /// Running / suspended / not responding / stopped.
    pub state: ProcessState,
    /// Windows 10 grouping.
    pub group: Group,
    /// True when the process owns a visible top-level window: what puts it
    /// on the Windows 7 Applications tab.
    pub has_window: bool,
    /// Session id, for the Users tab; 0 is the services session.
    pub session: u32,
}

impl Process {
    /// Builds a row, sanitising the CPU figure: NaN becomes 0 and the value
    /// is clamped to 0.0–100.0, so a host misreading can never paint "NaN%"
    /// or "412%".
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        pid: u32,
        name: impl Into<String>,
        cpu_percent: f32,
        memory_bytes: u64,
        user: impl Into<String>,
        state: ProcessState,
        group: Group,
    ) -> Self {
        Self {
            pid,
            name: name.into(),
            description: String::new(),
            cpu_percent: sanitize_percent(cpu_percent),
            memory_bytes,
            user: user.into(),
            state,
            group,
            has_window: false,
            session: 1,
        }
    }

    /// Builder: marks the process as owning a visible window.
    pub fn with_window(mut self) -> Self {
        self.has_window = true;
        self
    }

    /// Builder: sets the friendly description.
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// Builder: sets the session id.
    pub fn with_session(mut self, session: u32) -> Self {
        self.session = session;
        self
    }

    /// The name a list shows: the description when there is one (Windows 10
    /// style), otherwise the image name.
    pub fn display_name(&self) -> &str {
        if self.description.is_empty() { &self.name } else { &self.description }
    }

    /// True for the handful of processes whose end would take the session or
    /// the system down with them. Matched on the image name without its
    /// extension, case-insensitively. The host must refuse, or at minimum
    /// warn far more strongly than for an ordinary process.
    pub fn is_critical_system(&self) -> bool {
        const CRITICAL: [&str; 10] = [
            "system", "registry", "smss", "csrss", "wininit", "winlogon", "services", "lsass", "svchost", "dwm",
        ];
        let stem = self.name.rsplit(['\\', '/']).next().unwrap_or(&self.name);
        let stem = stem.strip_suffix(".exe").or_else(|| stem.strip_suffix(".EXE")).unwrap_or(stem);
        self.pid <= 4 || CRITICAL.iter().any(|name| stem.eq_ignore_ascii_case(name))
    }
}

/// Clamps a percent into 0.0–100.0, mapping NaN and infinities to a bound.
pub fn sanitize_percent(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 100.0)
    }
}

/// A column the process list can sort by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SortColumn {
    #[default]
    Name,
    Pid,
    Cpu,
    Memory,
    User,
    State,
}

impl SortColumn {
    /// Every sortable column.
    pub const ALL: [Self; 6] = [Self::Name, Self::Pid, Self::Cpu, Self::Memory, Self::User, Self::State];

    /// Column caption.
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Pid => "PID",
            Self::Cpu => "CPU",
            Self::Memory => "Memory",
            Self::User => "User Name",
            Self::State => "Status",
        }
    }

    /// The direction a first click on this column sorts in: numbers biggest
    /// first (who is eating the machine?), text A–Z.
    pub fn default_direction(self) -> SortDirection {
        match self {
            Self::Cpu | Self::Memory => SortDirection::Descending,
            _ => SortDirection::Ascending,
        }
    }
}

/// Sort direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SortDirection {
    #[default]
    Ascending,
    Descending,
}

impl SortDirection {
    /// The opposite direction: what a second click on the column does.
    pub fn flipped(self) -> Self {
        match self {
            Self::Ascending => Self::Descending,
            Self::Descending => Self::Ascending,
        }
    }
}

/// The list's current sort: column plus direction. Clicking the active
/// column flips it; clicking another column switches at that column's
/// default direction — the classic header behaviour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    /// Active column.
    pub column: SortColumn,
    /// Active direction.
    pub direction: SortDirection,
}

impl Default for Sort {
    fn default() -> Self {
        // The classic window opens sorted by name, A–Z.
        Self { column: SortColumn::Name, direction: SortDirection::Ascending }
    }
}

impl Sort {
    /// A sort by one column at its default direction.
    pub fn by(column: SortColumn) -> Self {
        Self { column, direction: column.default_direction() }
    }

    /// Header click: same column flips, new column switches.
    pub fn click(&mut self, column: SortColumn) {
        if self.column == column {
            self.direction = self.direction.flipped();
        } else {
            *self = Self::by(column);
        }
    }

    /// Orders two processes. Ties always fall back to name, then pid, so the
    /// list never reshuffles equal rows between refreshes.
    pub fn compare(&self, a: &Process, b: &Process) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        let primary = match self.column {
            SortColumn::Name => a.display_name().to_lowercase().cmp(&b.display_name().to_lowercase()),
            SortColumn::Pid => a.pid.cmp(&b.pid),
            SortColumn::Cpu => a.cpu_percent.total_cmp(&b.cpu_percent),
            SortColumn::Memory => a.memory_bytes.cmp(&b.memory_bytes),
            SortColumn::User => a.user.to_lowercase().cmp(&b.user.to_lowercase()),
            SortColumn::State => a.state.label().cmp(b.state.label()),
        };
        let primary = match self.direction {
            SortDirection::Ascending => primary,
            SortDirection::Descending => primary.reverse(),
        };
        primary
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.pid.cmp(&b.pid))
            .then(Ordering::Equal)
    }
}

/// Totals for one group, for its header row.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroupTotals {
    /// Processes in the group.
    pub count: usize,
    /// Summed CPU percent, capped at 100.
    pub cpu_percent: f32,
    /// Summed working set in bytes.
    pub memory_bytes: u64,
}

/// One group with its rows, already sorted: what the Windows 10 Processes
/// tab paints, header then rows.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessGroup<'a> {
    /// Which group this is.
    pub group: Group,
    /// Its header totals.
    pub totals: GroupTotals,
    /// Its rows, in the requested sort order.
    pub processes: Vec<&'a Process>,
}

/// The Performance tab's headline numbers, derived from a snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Performance {
    /// Total CPU percent, capped at 100.
    pub cpu_percent: f32,
    /// Summed working set of every process, in bytes.
    pub memory_used_bytes: u64,
    /// Physical memory the host reported, in bytes; 0 when unknown.
    pub memory_total_bytes: u64,
    /// How many processes there are.
    pub process_count: usize,
}

impl Performance {
    /// Memory used as a percent of the total; 0 when the total is unknown.
    pub fn memory_percent(&self) -> f32 {
        if self.memory_total_bytes == 0 {
            0.0
        } else {
            sanitize_percent(self.memory_used_bytes as f32 / self.memory_total_bytes as f32 * 100.0)
        }
    }
}

/// One Users-tab row: a user's processes rolled up.
#[derive(Clone, Debug, PartialEq)]
pub struct UserRow {
    /// User name.
    pub user: String,
    /// Session the user's processes sit in (the lowest seen).
    pub session: u32,
    /// How many processes the user owns.
    pub process_count: usize,
    /// Summed CPU percent, capped at 100.
    pub cpu_percent: f32,
    /// Summed working set in bytes.
    pub memory_bytes: u64,
}

/// One Services-tab row, supplied by the host. Read-only in the core:
/// starting or stopping a service is a host action behind its own
/// confirmation and privileges, never something this model performs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceRow {
    /// Service name, e.g. `Spooler`.
    pub name: String,
    /// Owning process id, when running.
    pub pid: Option<u32>,
    /// Friendly description.
    pub description: String,
    /// Running or stopped.
    pub running: bool,
    /// Service group, when the host knows it.
    pub group: String,
}

/// One Startup-tab row (Windows 10 style), supplied by the host. Toggling an
/// entry is modelled in the `msconfig` module as a confirmed intention; this
/// row is only the display shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupRow {
    /// Entry name.
    pub name: String,
    /// Publisher, when known.
    pub publisher: String,
    /// Whether it runs at sign-in.
    pub enabled: bool,
    /// Startup impact wording ("None", "Low", "Medium", "High"), when known.
    pub impact: String,
}

/// Why ending a task deserves a sterner confirmation than usual.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndTaskWarning {
    /// An ordinary background process: a plain confirmation is enough.
    None,
    /// A foreground app: it may hold unsaved work.
    UnsavedWork,
    /// A critical system process: ending it can crash the session or the
    /// machine. The host should refuse, or warn in the strongest terms.
    CriticalSystemProcess,
}

impl EndTaskWarning {
    /// The sentence the confirmation dialog shows.
    pub fn message(self) -> &'static str {
        match self {
            Self::None => "End this process?",
            Self::UnsavedWork => "This app may have unsaved work. End it anyway?",
            Self::CriticalSystemProcess => {
                "This is a critical system process. Ending it can crash Windows. This should not be done."
            }
        }
    }
}

/// The intention to end a task. Creating one changes nothing; the host shows
/// the confirmation named by `warning`, and only on an explicit yes asks the
/// operating system to end `pid`, with the person's own privileges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndTaskIntent {
    /// Process the person asked to end.
    pub pid: u32,
    /// Its image name at the time of asking, for the dialog.
    pub name: String,
    /// Confirmation is always required; this flag exists so a host cannot
    /// "forget" — it is set by construction and never false.
    pub requires_confirmation: bool,
    /// Which warning the confirmation must show.
    pub warning: EndTaskWarning,
}

/// A point-in-time view of the machine, supplied whole by the host on each
/// refresh. The core sorts, groups and totals it; it never fetches it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// Every process the host enumerated.
    pub processes: Vec<Process>,
    /// Physical memory in bytes, for the Performance tab; 0 when unknown.
    pub total_memory_bytes: u64,
    /// Services-tab rows, when the host enumerated them.
    pub services: Vec<ServiceRow>,
    /// Startup-tab rows, when the host enumerated them.
    pub startup: Vec<StartupRow>,
}

impl Snapshot {
    /// A snapshot of processes and total memory, no services/startup rows.
    pub fn new(processes: Vec<Process>, total_memory_bytes: u64) -> Self {
        Self { processes, total_memory_bytes, services: Vec::new(), startup: Vec::new() }
    }

    /// Finds a process by pid.
    pub fn get(&self, pid: u32) -> Option<&Process> {
        self.processes.iter().find(|process| process.pid == pid)
    }

    /// Every process in the requested sort order (the Windows 7 flat list,
    /// and the Details tab).
    pub fn sorted(&self, sort: Sort) -> Vec<&Process> {
        let mut rows: Vec<&Process> = self.processes.iter().collect();
        rows.sort_by(|a, b| sort.compare(a, b));
        rows
    }

    /// The Windows 10 grouped view: Apps, Background processes, Windows
    /// processes, empty groups omitted, rows sorted inside each group.
    pub fn grouped(&self, sort: Sort) -> Vec<ProcessGroup<'_>> {
        Group::ALL
            .iter()
            .filter_map(|group| {
                let mut rows: Vec<&Process> =
                    self.processes.iter().filter(|process| process.group == *group).collect();
                if rows.is_empty() {
                    return None;
                }
                rows.sort_by(|a, b| sort.compare(a, b));
                Some(ProcessGroup { group: *group, totals: totals_of(&rows), processes: rows })
            })
            .collect()
    }

    /// The Windows 7 Applications tab: windowed apps, name order. A process
    /// that is not responding still lists, with its status saying so.
    pub fn applications(&self) -> Vec<&Process> {
        let mut rows: Vec<&Process> =
            self.processes.iter().filter(|process| process.has_window && process.group == Group::App).collect();
        rows.sort_by(|a, b| Sort::default().compare(a, b));
        rows
    }

    /// Totals over every process.
    pub fn totals(&self) -> GroupTotals {
        totals_of(&self.processes.iter().collect::<Vec<_>>())
    }

    /// Totals for one group.
    pub fn group_totals(&self, group: Group) -> GroupTotals {
        totals_of(&self.processes.iter().filter(|process| process.group == group).collect::<Vec<_>>())
    }

    /// The Performance tab's headline numbers.
    pub fn performance(&self) -> Performance {
        let totals = self.totals();
        Performance {
            cpu_percent: totals.cpu_percent,
            memory_used_bytes: totals.memory_bytes,
            memory_total_bytes: self.total_memory_bytes,
            process_count: totals.count,
        }
    }

    /// The Users tab: processes rolled up per user, busiest memory first.
    pub fn users(&self) -> Vec<UserRow> {
        let mut rows: Vec<UserRow> = Vec::new();
        for process in &self.processes {
            match rows.iter_mut().find(|row| row.user == process.user) {
                Some(row) => {
                    row.session = row.session.min(process.session);
                    row.process_count += 1;
                    row.cpu_percent = sanitize_percent(row.cpu_percent + process.cpu_percent);
                    row.memory_bytes = row.memory_bytes.saturating_add(process.memory_bytes);
                }
                None => rows.push(UserRow {
                    user: process.user.clone(),
                    session: process.session,
                    process_count: 1,
                    cpu_percent: process.cpu_percent,
                    memory_bytes: process.memory_bytes,
                }),
            }
        }
        rows.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes).then_with(|| a.user.cmp(&b.user)));
        rows
    }

    /// The heaviest process by CPU, then memory: "what is eating the
    /// machine?" in one call. None on an empty snapshot.
    pub fn top_by_cpu(&self) -> Option<&Process> {
        self.sorted(Sort::by(SortColumn::Cpu)).into_iter().next()
    }

    /// The heaviest process by memory. None on an empty snapshot.
    pub fn top_by_memory(&self) -> Option<&Process> {
        self.sorted(Sort::by(SortColumn::Memory)).into_iter().next()
    }

    /// Records the intention to end a task. This changes nothing and ends
    /// nothing: the host confirms with the person (showing
    /// [`EndTaskWarning::message`]) and only then acts, with the person's
    /// own privileges. None when the pid is not in this snapshot — a stale
    /// row must never become an intention against a recycled pid.
    pub fn request_end_task(&self, pid: u32) -> Option<EndTaskIntent> {
        let process = self.get(pid)?;
        let warning = if process.is_critical_system() {
            EndTaskWarning::CriticalSystemProcess
        } else if process.group == Group::App && process.has_window {
            EndTaskWarning::UnsavedWork
        } else {
            EndTaskWarning::None
        };
        Some(EndTaskIntent {
            pid: process.pid,
            name: process.name.clone(),
            requires_confirmation: true,
            warning,
        })
    }
}

fn totals_of(rows: &[&Process]) -> GroupTotals {
    GroupTotals {
        count: rows.len(),
        cpu_percent: sanitize_percent(rows.iter().map(|process| process.cpu_percent).sum()),
        memory_bytes: rows.iter().fold(0u64, |sum, process| sum.saturating_add(process.memory_bytes)),
    }
}

/// Which row is selected, by pid, so a refresh that re-sorts the list keeps
/// the selection on the same process instead of the same row number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    /// Selected pid, if any.
    pub pid: Option<u32>,
}

impl Selection {
    /// Nothing selected.
    pub fn new() -> Self {
        Self { pid: None }
    }

    /// Selects a pid (the host passes one from the current snapshot).
    pub fn select(&mut self, pid: u32) {
        self.pid = Some(pid);
    }

    /// Clears the selection.
    pub fn clear(&mut self) {
        self.pid = None;
    }

    /// True when this pid is the selected one.
    pub fn is_selected(&self, pid: u32) -> bool {
        self.pid == Some(pid)
    }

    /// After a refresh: keeps the selection if the process still exists,
    /// clears it if the process is gone. Returns whether it survived.
    pub fn retain_in(&mut self, snapshot: &Snapshot) -> bool {
        match self.pid {
            Some(pid) if snapshot.get(pid).is_some() => true,
            Some(_) => {
                self.pid = None;
                false
            }
            None => false,
        }
    }

    /// Moves the selection one row in the given sorted order (arrow keys),
    /// clamping at both ends. With nothing selected, Down picks the first
    /// row and Up the last. Returns the new selected pid, if any.
    pub fn move_by(&mut self, rows: &[&Process], delta: i32) -> Option<u32> {
        if rows.is_empty() {
            self.pid = None;
            return None;
        }
        let current = self.pid.and_then(|pid| rows.iter().position(|process| process.pid == pid));
        let next = match current {
            Some(index) => (index as i32 + delta).clamp(0, rows.len() as i32 - 1) as usize,
            None if delta >= 0 => 0,
            None => rows.len() - 1,
        };
        self.pid = Some(rows[next].pid);
        self.pid
    }

    /// The end-task intention for the selected row, if it still exists.
    pub fn request_end_task(&self, snapshot: &Snapshot) -> Option<EndTaskIntent> {
        self.pid.and_then(|pid| snapshot.request_end_task(pid))
    }
}

/// Formats a byte count the way the classic Memory column does: binary
/// units, one decimal place, trailing `.0` trimmed (`512 MB`, `1.2 GB`).
pub fn format_memory(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if (value.fract()).abs() < 0.05 {
        format!("{:.0} {}", value, UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Formats a percent for the CPU column: whole numbers once past 10
/// (`42%`), one decimal below (`3.5%`), and never NaN or over 100.
pub fn format_percent(value: f32) -> String {
    let value = sanitize_percent(value);
    if value >= 10.0 || value == 0.0 {
        format!("{value:.0}%")
    } else {
        format!("{value:.1}%")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Snapshot {
        Snapshot::new(
            vec![
                Process::new(4, "System", 1.0, 8 * 1024 * 1024, "SYSTEM", ProcessState::Running, Group::Windows)
                    .with_session(0),
                Process::new(1200, "explorer.exe", 2.5, 120 * 1024 * 1024, "Athrio", ProcessState::Running, Group::App)
                    .with_window()
                    .with_description("Windows Explorer"),
                Process::new(2400, "browser.exe", 45.0, 900 * 1024 * 1024, "Athrio", ProcessState::Running, Group::App)
                    .with_window(),
                Process::new(
                    2600,
                    "updater.exe",
                    0.5,
                    30 * 1024 * 1024,
                    "Athrio",
                    ProcessState::Suspended,
                    Group::Background,
                ),
                Process::new(800, "svchost.exe", 3.0, 60 * 1024 * 1024, "SYSTEM", ProcessState::Running, Group::Windows)
                    .with_session(0),
            ],
            8 * 1024 * 1024 * 1024,
        )
    }

    #[test]
    fn tabs_follow_the_style() {
        assert_eq!(
            Style::Win7.tabs(),
            &[Tab::Applications, Tab::Processes, Tab::Performance, Tab::Services, Tab::Users]
        );
        assert_eq!(
            Style::Win10.tabs(),
            &[Tab::Processes, Tab::Performance, Tab::Startup, Tab::Users, Tab::Details, Tab::Services]
        );
        assert_eq!(Style::Win7.first_tab(), Tab::Applications);
        assert_eq!(Style::Win10.first_tab(), Tab::Processes);
        assert!(!Style::Win7.groups_processes());
        assert!(Style::Win10.groups_processes());
        // Every tab the task names exists in at least one style.
        for tab in Tab::ALL {
            assert!(Style::ALL.iter().any(|style| style.tabs().contains(&tab)), "{tab:?}");
        }
    }

    #[test]
    fn columns_differ_between_friendly_and_technical_lists() {
        assert_eq!(Tab::Processes.columns(Style::Win10), &["Name", "Status", "CPU", "Memory"]);
        assert!(Tab::Processes.columns(Style::Win7).contains(&"PID"));
        assert_eq!(Tab::Details.columns(Style::Win10), Tab::Processes.columns(Style::Win7));
        assert!(Tab::Performance.columns(Style::Win10).is_empty());
    }

    #[test]
    fn cpu_is_sanitised_on_construction() {
        let nan = Process::new(1, "x", f32::NAN, 0, "u", ProcessState::Running, Group::Background);
        assert_eq!(nan.cpu_percent, 0.0);
        let over = Process::new(1, "x", 412.0, 0, "u", ProcessState::Running, Group::Background);
        assert_eq!(over.cpu_percent, 100.0);
        assert_eq!(sanitize_percent(-3.0), 0.0);
        assert_eq!(sanitize_percent(f32::INFINITY), 100.0);
    }

    #[test]
    fn sorting_by_each_column_with_stable_ties() {
        let snapshot = sample();
        let names = |sort: Sort| snapshot.sorted(sort).iter().map(|p| p.pid).collect::<Vec<_>>();
        assert_eq!(names(Sort::by(SortColumn::Cpu)), vec![2400, 800, 1200, 4, 2600]);
        assert_eq!(names(Sort::by(SortColumn::Memory)), vec![2400, 1200, 800, 2600, 4]);
        assert_eq!(names(Sort::by(SortColumn::Pid)), vec![4, 800, 1200, 2400, 2600]);
        // Name sort uses the display name: "Windows Explorer" sorts under W.
        assert_eq!(names(Sort::default()), vec![2400, 800, 4, 2600, 1200]);
        let mut sort = Sort::by(SortColumn::Cpu);
        sort.click(SortColumn::Cpu);
        assert_eq!(sort.direction, SortDirection::Ascending);
        assert_eq!(names(sort), vec![2600, 4, 1200, 800, 2400]);
        sort.click(SortColumn::Name);
        assert_eq!(sort, Sort::default());
    }

    #[test]
    fn grouping_stacks_apps_background_windows_and_omits_empty() {
        let snapshot = sample();
        let groups = snapshot.grouped(Sort::by(SortColumn::Cpu));
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].group, Group::App);
        assert_eq!(groups[0].totals.count, 2);
        assert_eq!(groups[0].processes[0].pid, 2400);
        assert_eq!(groups[1].group, Group::Background);
        assert_eq!(groups[2].group, Group::Windows);
        assert_eq!(groups[2].totals.memory_bytes, 68 * 1024 * 1024);

        let only_apps = Snapshot::new(
            vec![Process::new(1, "a.exe", 1.0, 1, "u", ProcessState::Running, Group::App)],
            0,
        );
        assert_eq!(only_apps.grouped(Sort::default()).len(), 1);
        assert!(Snapshot::default().grouped(Sort::default()).is_empty());
    }

    #[test]
    fn applications_tab_lists_windowed_apps_only() {
        let snapshot = sample();
        let apps: Vec<u32> = snapshot.applications().iter().map(|p| p.pid).collect();
        assert_eq!(apps, vec![2400, 1200]);
    }

    #[test]
    fn totals_and_performance_cap_cpu_at_100() {
        let snapshot = sample();
        let totals = snapshot.totals();
        assert_eq!(totals.count, 5);
        assert_eq!(totals.cpu_percent, 52.0);
        let performance = snapshot.performance();
        assert_eq!(performance.process_count, 5);
        assert!(performance.memory_percent() > 13.0 && performance.memory_percent() < 14.0);

        let busy = Snapshot::new(
            vec![
                Process::new(1, "a", 80.0, 1, "u", ProcessState::Running, Group::App),
                Process::new(2, "b", 80.0, 1, "u", ProcessState::Running, Group::App),
            ],
            0,
        );
        assert_eq!(busy.totals().cpu_percent, 100.0);
        assert_eq!(busy.performance().memory_percent(), 0.0);
    }

    #[test]
    fn users_roll_up_per_user() {
        let users = sample().users();
        assert_eq!(users.len(), 2);
        assert_eq!(users[0].user, "Athrio");
        assert_eq!(users[0].process_count, 3);
        assert_eq!(users[1].user, "SYSTEM");
        assert_eq!(users[1].session, 0);
    }

    #[test]
    fn top_processes_answer_what_is_eating_the_machine() {
        let snapshot = sample();
        assert_eq!(snapshot.top_by_cpu().unwrap().pid, 2400);
        assert_eq!(snapshot.top_by_memory().unwrap().pid, 2400);
        assert!(Snapshot::default().top_by_cpu().is_none());
    }

    #[test]
    fn end_task_is_only_an_intention_with_the_right_warning() {
        let snapshot = sample();
        let app = snapshot.request_end_task(2400).unwrap();
        assert!(app.requires_confirmation);
        assert_eq!(app.warning, EndTaskWarning::UnsavedWork);
        assert_eq!(snapshot.request_end_task(2600).unwrap().warning, EndTaskWarning::None);
        assert_eq!(snapshot.request_end_task(4).unwrap().warning, EndTaskWarning::CriticalSystemProcess);
        assert_eq!(snapshot.request_end_task(800).unwrap().warning, EndTaskWarning::CriticalSystemProcess);
        // A stale pid never becomes an intention.
        assert!(snapshot.request_end_task(9999).is_none());
        // Asking changed nothing.
        assert_eq!(snapshot.processes.len(), 5);
    }

    #[test]
    fn critical_detection_ignores_path_case_and_extension() {
        let process = |name: &str| Process::new(1234, name, 0.0, 0, "SYSTEM", ProcessState::Running, Group::Windows);
        assert!(process("C:\\Windows\\System32\\LSASS.EXE").is_critical_system());
        assert!(process("winlogon.exe").is_critical_system());
        assert!(!process("notepad.exe").is_critical_system());
        assert!(!process("systemsettings.exe").is_critical_system());
    }

    #[test]
    fn selection_follows_the_pid_across_refresh_and_arrows() {
        let snapshot = sample();
        let rows = snapshot.sorted(Sort::by(SortColumn::Cpu));
        let mut selection = Selection::new();
        assert_eq!(selection.move_by(&rows, 1), Some(2400));
        assert_eq!(selection.move_by(&rows, 1), Some(800));
        assert_eq!(selection.move_by(&rows, -1), Some(2400));
        assert_eq!(selection.move_by(&rows, -5), Some(2400));
        assert!(selection.is_selected(2400));
        assert!(selection.retain_in(&snapshot));

        let mut gone = Snapshot::new(vec![], 0);
        assert!(!selection.retain_in(&gone));
        assert_eq!(selection.pid, None);
        gone.processes.push(Process::new(7, "a", 0.0, 0, "u", ProcessState::Running, Group::App));
        let rows = gone.sorted(Sort::default());
        assert_eq!(selection.move_by(&rows, -1), Some(7));
        assert_eq!(selection.request_end_task(&gone).unwrap().pid, 7);
        selection.clear();
        assert!(selection.request_end_task(&gone).is_none());
        assert_eq!(selection.move_by(&[], 1), None);
    }

    #[test]
    fn memory_formatting_uses_binary_units() {
        assert_eq!(format_memory(0), "0 B");
        assert_eq!(format_memory(512), "512 B");
        assert_eq!(format_memory(64 * 1024), "64 KB");
        assert_eq!(format_memory(512 * 1024 * 1024), "512 MB");
        assert_eq!(format_memory(1536 * 1024 * 1024), "1.5 GB");
        assert_eq!(format_memory(2 * 1024 * 1024 * 1024), "2 GB");
    }

    #[test]
    fn percent_formatting_is_tidy_and_safe() {
        assert_eq!(format_percent(0.0), "0%");
        assert_eq!(format_percent(3.54), "3.5%");
        assert_eq!(format_percent(42.4), "42%");
        assert_eq!(format_percent(f32::NAN), "0%");
        assert_eq!(format_percent(412.0), "100%");
    }
}
