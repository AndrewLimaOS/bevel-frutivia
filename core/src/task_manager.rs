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

// ---- The window -------------------------------------------------------------------------
//
// The classic Task Manager window as a control kit form, in both styles: the
// tab strip, the sortable lists, the Performance graphs and the End Task
// button. The host feeds it a fresh [`Snapshot`] about once a second
// ([`TaskManagerWindow::set_snapshot`]) and carries out `Part::EndTask` only
// after showing the confirmation [`TaskManagerWindow::end_task_intent`]
// describes — this form never ends anything itself.

use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::paint::{Mark, Menu, MenuEntry};
use crate::text::{Fonts, split_access_key};
use crate::theme::{Era, Theme, rgb};
use crate::window::{self, ButtonLook, Frame, TitleButton, TitleLook};

/// The window's title, both styles.
pub const TITLE: &str = "Windows Task Manager";
/// The menu bar's titles.
pub const MENUS: [&str; 3] = ["&File", "&Options", "&Help"];

const SIZE: (i32, i32) = (820, 600);
const STATUS_H: i32 = 22;
const BUTTON_H: i32 = 26;
const SCROLL_W: i32 = 16;

/// What the menus ask the host to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Exit,
    Refresh,
    Style(Style),
    About,
}

/// The parts of the window the mouse and keyboard act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Icon,
    Minimize,
    Maximize,
    Close,
    Menu(usize),
    Tab(usize),
    Header(usize),
    Row(usize),
    ScrollUp,
    ScrollDown,
    ScrollTrack,
    ScrollThumb,
    /// End the selected task/process (the host confirms first).
    EndTask,
    /// Startup tab: open MSConfig, where entries can be changed.
    OpenMsConfig,
    Ask(Command),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowKind {
    Process(u32),
    GroupHeader(Group),
    Service(usize),
    User(usize),
    Startup(usize),
}

#[derive(Clone, Debug)]
struct Row {
    kind: RowKind,
    cells: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
struct Column {
    title: &'static str,
    width: i32,
    sort: Option<SortColumn>,
    right: bool,
}

/// The Task Manager window.
pub struct TaskManagerWindow {
    era: Era,
    style: Style,
    tab: Tab,
    snapshot: Snapshot,
    cpu_total: f32,
    sort: Sort,
    selection: Selection,
    selected_row: usize,
    scroll: usize,
    rows: Vec<Row>,
    users: Vec<UserRow>,
    cpu_history: Vec<f32>,
    memory_history: Vec<f32>,
    titles: Vec<Rect>,
    tab_rects: Vec<Rect>,
    chosen: Option<usize>,
    menu_open: bool,
    by_keyboard: bool,
    keys: bool,
    pressed: Option<Part>,
    focus: Part,
    active: bool,
    status_note: String,
}

impl TaskManagerWindow {
    pub fn new(era: Era, style: Style) -> TaskManagerWindow {
        TaskManagerWindow {
            era,
            style,
            tab: style.first_tab(),
            snapshot: Snapshot::default(),
            cpu_total: 0.0,
            sort: Sort::default(),
            selection: Selection::new(),
            selected_row: 0,
            scroll: 0,
            rows: Vec::new(),
            users: Vec::new(),
            cpu_history: Vec::new(),
            memory_history: Vec::new(),
            titles: Vec::new(),
            tab_rects: Vec::new(),
            chosen: None,
            menu_open: false,
            by_keyboard: false,
            keys: era.always_shows_keys(),
            pressed: None,
            focus: Part::Row(0),
            active: true,
            status_note: String::new(),
        }
    }

    pub fn era(&self) -> Era {
        self.era
    }

    pub fn set_era(&mut self, era: Era) {
        self.era = era;
    }

    pub fn style(&self) -> Style {
        self.style
    }

    /// Switches between the Windows 7 and Windows 10 shapes, keeping the tab
    /// when the other style has it too.
    pub fn set_style(&mut self, style: Style) {
        self.style = style;
        if !style.tabs().contains(&self.tab) {
            self.tab = style.first_tab();
        }
        self.scroll = 0;
        self.rebuild_rows();
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn set_tab(&mut self, tab: Tab) {
        if self.style.tabs().contains(&tab) {
            self.tab = tab;
            self.scroll = 0;
            self.rebuild_rows();
            self.sync_selected_row();
        }
    }

    /// A fresh reading of the machine. `cpu_total` is the whole machine's CPU
    /// percent as the host measured it (the Performance graph's line); the
    /// selection stays on its process across the refresh.
    pub fn set_snapshot(&mut self, snapshot: Snapshot, cpu_total: f32) {
        self.snapshot = snapshot;
        self.cpu_total = sanitize_percent(cpu_total);
        self.selection.retain_in(&self.snapshot);
        let performance = self.snapshot.performance();
        push_history(&mut self.cpu_history, self.cpu_total);
        push_history(&mut self.memory_history, performance.memory_percent());
        self.users = self.snapshot.users();
        self.rebuild_rows();
        self.sync_selected_row();
    }

    /// A line for the status bar (what the host last did or could not do).
    pub fn set_status_note(&mut self, note: impl Into<String>) {
        self.status_note = note.into();
    }

    pub fn selected_pid(&self) -> Option<u32> {
        self.selection.pid
    }

    /// The end-task intention for the selection: the host shows its
    /// confirmation (and refuses critical system processes) before acting.
    pub fn end_task_intent(&self) -> Option<EndTaskIntent> {
        self.selection.request_end_task(&self.snapshot)
    }

    pub fn sort(&self) -> Sort {
        self.sort
    }

    fn row_h(&self) -> i32 {
        match self.style {
            Style::Win7 => 18,
            Style::Win10 => 22,
        }
    }

    fn tabs_y(&self) -> i32 {
        window::CLIENT_Y_WITH_MENU + 6
    }

    fn content(&self) -> Rect {
        let top = self.tabs_y() + 28;
        Rect::new(8, top, SIZE.0 - 16, SIZE.1 - top - STATUS_H - BUTTON_H - 18)
    }

    fn list_area(&self) -> Rect {
        let content = self.content();
        let scroll = if self.max_scroll() > 0 { SCROLL_W } else { 0 };
        Rect::new(content.x, content.y + 21, content.w - scroll, content.h - 21)
    }

    fn visible_rows(&self) -> usize {
        // From the content, not `list_area` (whose scroll bar depends on this).
        ((self.content().h - 21) / self.row_h()).max(1) as usize
    }

    fn max_scroll(&self) -> usize {
        self.rows.len().saturating_sub(self.visible_rows())
    }

    fn columns(&self) -> Vec<Column> {
        let col = |title, width, sort, right| Column { title, width, sort, right };
        match (self.tab, self.style) {
            (Tab::Applications, _) => vec![col("Task", 560, Some(SortColumn::Name), false), col("Status", 220, Some(SortColumn::State), false)],
            (Tab::Processes, Style::Win10) => vec![
                col("Name", 430, Some(SortColumn::Name), false),
                col("Status", 130, Some(SortColumn::State), false),
                col("CPU", 100, Some(SortColumn::Cpu), true),
                col("Memory", 120, Some(SortColumn::Memory), true),
            ],
            (Tab::Processes, Style::Win7) | (Tab::Details, _) => vec![
                col("Image Name", 190, Some(SortColumn::Name), false),
                col("PID", 70, Some(SortColumn::Pid), true),
                col("User Name", 130, Some(SortColumn::User), false),
                col("CPU", 70, Some(SortColumn::Cpu), true),
                col("Memory", 100, Some(SortColumn::Memory), true),
                col("Status", 90, Some(SortColumn::State), false),
                col("Description", 130, None, false),
            ],
            (Tab::Services, _) => vec![
                col("Name", 200, None, false),
                col("PID", 80, None, true),
                col("Description", 280, None, false),
                col("Status", 110, None, false),
                col("Group", 110, None, false),
            ],
            (Tab::Users, _) => vec![
                col("User", 260, None, false),
                col("Session", 90, None, true),
                col("Processes", 110, None, true),
                col("CPU", 100, None, true),
                col("Memory", 140, None, true),
            ],
            (Tab::Startup, _) => vec![
                col("Name", 320, None, false),
                col("Publisher", 200, None, false),
                col("Status", 120, None, false),
                col("Startup impact", 140, None, false),
            ],
            (Tab::Performance, _) => Vec::new(),
        }
    }

    fn column_rects(&self) -> Vec<Rect> {
        let content = self.content();
        let mut x = content.x;
        self.columns()
            .iter()
            .map(|column| {
                let rect = Rect::new(x, content.y, column.width, 20);
                x += column.width;
                rect
            })
            .collect()
    }

    fn process_cells(&self, process: &Process) -> Vec<String> {
        match (self.tab, self.style) {
            (Tab::Applications, _) => vec![process.display_name().to_string(), process.state.label().to_string()],
            (Tab::Processes, Style::Win10) => vec![
                process.display_name().to_string(),
                if process.state == ProcessState::Running { String::new() } else { process.state.label().to_string() },
                format_percent(process.cpu_percent),
                format_memory(process.memory_bytes),
            ],
            _ => vec![
                process.name.clone(),
                process.pid.to_string(),
                process.user.clone(),
                format_percent(process.cpu_percent),
                format_memory(process.memory_bytes),
                process.state.label().to_string(),
                process.description.clone(),
            ],
        }
    }

    fn rebuild_rows(&mut self) {
        self.rows = match self.tab {
            Tab::Applications => self
                .snapshot
                .applications()
                .into_iter()
                .map(|p| Row { kind: RowKind::Process(p.pid), cells: self.process_cells(p) })
                .collect(),
            Tab::Processes if self.style.groups_processes() => {
                let mut rows = Vec::new();
                for group in self.snapshot.grouped(self.sort) {
                    rows.push(Row {
                        kind: RowKind::GroupHeader(group.group),
                        cells: vec![
                            format!("{} ({})", group.group.label(), group.totals.count),
                            String::new(),
                            format_percent(group.totals.cpu_percent),
                            format_memory(group.totals.memory_bytes),
                        ],
                    });
                    rows.extend(
                        group.processes.into_iter().map(|p| Row { kind: RowKind::Process(p.pid), cells: self.process_cells(p) }),
                    );
                }
                rows
            }
            Tab::Processes | Tab::Details => self
                .snapshot
                .sorted(self.sort)
                .into_iter()
                .map(|p| Row { kind: RowKind::Process(p.pid), cells: self.process_cells(p) })
                .collect(),
            Tab::Services => self
                .snapshot
                .services
                .iter()
                .enumerate()
                .map(|(i, s)| Row {
                    kind: RowKind::Service(i),
                    cells: vec![
                        s.name.clone(),
                        s.pid.map_or(String::new(), |pid| pid.to_string()),
                        s.description.clone(),
                        if s.running { "Running".into() } else { "Stopped".into() },
                        s.group.clone(),
                    ],
                })
                .collect(),
            Tab::Users => self
                .users
                .iter()
                .enumerate()
                .map(|(i, u)| Row {
                    kind: RowKind::User(i),
                    cells: vec![
                        u.user.clone(),
                        u.session.to_string(),
                        u.process_count.to_string(),
                        format_percent(u.cpu_percent),
                        format_memory(u.memory_bytes),
                    ],
                })
                .collect(),
            Tab::Startup => self
                .snapshot
                .startup
                .iter()
                .enumerate()
                .map(|(i, s)| Row {
                    kind: RowKind::Startup(i),
                    cells: vec![
                        s.name.clone(),
                        s.publisher.clone(),
                        if s.enabled { "Enabled".into() } else { "Disabled".into() },
                        s.impact.clone(),
                    ],
                })
                .collect(),
            Tab::Performance => Vec::new(),
        };
        self.scroll = self.scroll.min(self.max_scroll());
        if self.selected_row >= self.rows.len() {
            self.selected_row = self.rows.len().saturating_sub(1);
        }
    }

    fn sync_selected_row(&mut self) {
        if let Some(pid) = self.selection.pid
            && let Some(row) = self.rows.iter().position(|r| r.kind == RowKind::Process(pid))
        {
            self.selected_row = row;
            self.ensure_visible();
        }
    }

    fn ensure_visible(&mut self) {
        let visible = self.visible_rows();
        if self.selected_row < self.scroll {
            self.scroll = self.selected_row;
        } else if self.selected_row >= self.scroll + visible {
            self.scroll = self.selected_row + 1 - visible;
        }
        self.scroll = self.scroll.min(self.max_scroll());
    }

    fn select_row(&mut self, row: usize) {
        if row >= self.rows.len() {
            return;
        }
        self.selected_row = row;
        if let RowKind::Process(pid) = self.rows[row].kind {
            self.selection.select(pid);
        }
        self.focus = Part::Row(row);
        self.ensure_visible();
    }

    /// Moves the selection by rows, skipping group headers.
    fn move_selection(&mut self, delta: i32) {
        if self.rows.is_empty() {
            return;
        }
        let mut row = self.selected_row as i32;
        let step = if delta < 0 { -1 } else { 1 };
        for _ in 0..delta.abs() {
            let mut next = row + step;
            while next >= 0
                && (next as usize) < self.rows.len()
                && matches!(self.rows[next as usize].kind, RowKind::GroupHeader(_))
            {
                next += step;
            }
            if next < 0 || next as usize >= self.rows.len() {
                break;
            }
            row = next;
        }
        self.select_row(row.clamp(0, self.rows.len() as i32 - 1) as usize);
    }

    fn end_task_label(&self) -> &'static str {
        match self.tab {
            Tab::Applications => "End Task",
            _ => "End Process",
        }
    }

    fn end_task_rect(&self) -> Rect {
        Rect::new(SIZE.0 - 128, SIZE.1 - STATUS_H - BUTTON_H - 8, 120, BUTTON_H)
    }

    fn msconfig_rect(&self) -> Rect {
        Rect::new(8, SIZE.1 - STATUS_H - BUTTON_H - 8, 180, BUTTON_H)
    }

    fn status_text(&self) -> String {
        if !self.status_note.is_empty() {
            return self.status_note.clone();
        }
        let performance = self.snapshot.performance();
        format!(
            "Processes: {}    CPU Usage: {}    Memory: {} of {} ({})",
            performance.process_count,
            format_percent(self.cpu_total),
            format_memory(performance.memory_used_bytes),
            format_memory(performance.memory_total_bytes),
            format_percent(performance.memory_percent()),
        )
    }

    // Menus, as Calculator's form does them.

    fn entries(&self, menu: usize) -> Vec<Option<(&'static str, Command)>> {
        match menu {
            0 => vec![Some(("&Exit", Command::Exit))],
            1 => vec![
                Some(("&Refresh Now\tF5", Command::Refresh)),
                None,
                Some(("Windows &7 style", Command::Style(Style::Win7))),
                Some(("Windows 1&0 style", Command::Style(Style::Win10))),
            ],
            _ => vec![Some(("&About Task Manager", Command::About))],
        }
    }

    pub fn command_at(&self, menu: usize, entry: usize) -> Option<Command> {
        self.entries(menu).get(entry).copied().flatten().map(|(_, command)| command)
    }

    pub fn menu(&self, menu: usize) -> Menu {
        let items = self
            .entries(menu)
            .iter()
            .map(|entry| {
                let Some((label, command)) = *entry else {
                    return MenuEntry::separator();
                };
                let mark = match command {
                    Command::Style(style) if style == self.style => Some(Mark::Bullet),
                    _ => None,
                };
                MenuEntry { mark, ..MenuEntry::item(label, None) }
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

fn push_history(history: &mut Vec<f32>, value: f32) {
    history.push(sanitize_percent(value));
    if history.len() > 60 {
        history.remove(0);
    }
}

/// The program's own picture (a gauge with a green graph), drawn by code.
pub fn program_icon(size: i32) -> Icon {
    let mut fb = Framebuffer::new(32, 32, 0);
    let box_ = Rect::new(3, 5, 26, 22);
    fb.fill(box_, rgb(0x101418));
    fb.frame(box_, rgb(0x3A4652), rgb(0x3A4652));
    for row in 0..3 {
        fb.hline(5, 10 + row * 6, 22, rgb(0x24303A));
    }
    let points = [(5, 22), (10, 14), (14, 18), (19, 9), (24, 13), (27, 10)];
    for pair in points.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];
        for step in 0..=(x1 - x0) {
            let y = y0 + (y1 - y0) * step / (x1 - x0).max(1);
            fb.fill(Rect::new(x0 + step, y, 2, 2), rgb(0x37D67A));
        }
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

impl TaskManagerWindow {
    fn paint_tabs(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        for (i, (tab, rect)) in self.style.tabs().iter().zip(&self.tab_rects).enumerate() {
            let front = *tab == self.tab;
            let r = if front { Rect::new(rect.x - 2, rect.y - 2, rect.w + 4, rect.h + 2) } else { *rect };
            raised(fb, theme, r, false);
            if front {
                fb.hline(r.x + 1, r.bottom() - 1, r.w - 2, theme.colors.face);
            }
            let label = tab.label();
            let x = r.x + (r.w - fonts.regular.measure(label)) / 2;
            fonts.regular.draw(fb, x, r.y + 4, label, theme.colors.text);
            let _ = i;
        }
    }

    fn paint_list(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let content = self.content();
        let modern = self.style == Style::Win10;
        let paper = if modern { rgb(0xFFFFFF) } else { rgb(0xFFFFFF) };
        fb.fill(content, paper);
        sunken(fb, theme, content.inset(-2, -2, -2, -2));
        // Column headers.
        let columns = self.columns();
        for (i, (column, rect)) in columns.iter().zip(self.column_rects()).enumerate() {
            raised(fb, theme, rect, self.pressed == Some(Part::Header(i)));
            let label = fonts.regular.elide(column.title, rect.w - 16);
            fonts.regular.draw(fb, rect.x + 5, rect.y + 3, &label, theme.colors.text);
            if column.sort == Some(self.sort.column) && column.sort.is_some() {
                let cx = rect.right() - 9;
                let up = self.sort.direction == SortDirection::Ascending;
                for d in 0..4 {
                    let half = if up { d } else { 3 - d };
                    fb.hline(cx - half, rect.y + 7 + d, 2 * half + 1, theme.colors.text);
                }
            }
        }
        // Rows.
        let area = self.list_area();
        let visible = self.visible_rows();
        for (index, row) in self.rows.iter().enumerate().skip(self.scroll).take(visible) {
            let y = area.y + (index - self.scroll) as i32 * self.row_h();
            let rect = Rect::new(area.x, y, area.w, self.row_h());
            let header = matches!(row.kind, RowKind::GroupHeader(_));
            let selected = index == self.selected_row && !header;
            if header {
                fb.fill(rect, rgb(0xF0F0F0));
            } else if selected {
                fb.fill(rect, if modern { rgb(0xCCE8FF) } else { theme.colors.flash_face });
            }
            let mut x = area.x;
            for (column, cell) in columns.iter().zip(&row.cells) {
                let font = if header { fonts.bold } else { fonts.regular };
                let shown = font.elide(cell, column.width - 10);
                let text_x = if column.right {
                    x + column.width - 6 - font.measure(&shown)
                } else {
                    x + 5
                };
                let color = if selected && !modern {
                    theme.colors.flash_text
                } else if header {
                    rgb(0x1F3864)
                } else {
                    rgb(0x262626)
                };
                font.draw(fb, text_x, y + (self.row_h() - font.height) / 2, &shown, color);
                x += column.width;
            }
            if selected && self.keys && matches!(self.focus, Part::Row(_)) {
                dotted(fb, rect.inset(1, 1, 1, 1), theme.colors.text);
            }
        }
        if self.rows.is_empty() {
            let note = match self.tab {
                Tab::Startup => "No startup apps found in your own Run key or Startup folder.",
                Tab::Services => "No services could be read.",
                _ => "Nothing to show yet.",
            };
            fonts.regular.draw(fb, area.x + 8, area.y + 8, note, rgb(0x595959));
        }
        self.paint_scroll(fb, theme);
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

    fn scroll_rect(&self) -> Option<Rect> {
        if self.max_scroll() == 0 || self.tab == Tab::Performance {
            return None;
        }
        let content = self.content();
        Some(Rect::new(content.right() - SCROLL_W, content.y + 21, SCROLL_W, content.h - 21))
    }

    fn thumb_rect(&self) -> Option<Rect> {
        let track = self.scroll_rect()?;
        let (total, visible, max) = (self.rows.len().max(1) as i32, self.visible_rows() as i32, self.max_scroll() as i32);
        let span = (track.h - 2 * SCROLL_W).max(1);
        let thumb_h = (span * visible / total).max(16).min(span);
        let at = if max == 0 { 0 } else { (span - thumb_h) * self.scroll as i32 / max };
        Some(Rect::new(track.x, track.y + SCROLL_W + at, SCROLL_W, thumb_h))
    }

    fn paint_performance(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let content = self.content();
        fb.fill(content, rgb(0xFFFFFF));
        sunken(fb, theme, content.inset(-2, -2, -2, -2));
        let performance = self.snapshot.performance();
        let panel_w = (content.w - 24) / 2;
        let graph_h = 190;
        for (i, (title, history, headline, detail)) in [
            (
                "CPU Usage History",
                &self.cpu_history,
                format_percent(self.cpu_total),
                format!("{} processes", performance.process_count),
            ),
            (
                "Memory Usage History",
                &self.memory_history,
                format_percent(performance.memory_percent()),
                format!("{} of {}", format_memory(performance.memory_used_bytes), format_memory(performance.memory_total_bytes)),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let x = content.x + 8 + i as i32 * (panel_w + 8);
            fonts.bold.draw(fb, x, content.y + 8, title, rgb(0x1F3864));
            let graph = Rect::new(x, content.y + 30, panel_w, graph_h);
            fb.fill(graph, rgb(0x101418));
            fb.frame(graph, rgb(0x3A4652), rgb(0x3A4652));
            for row in 1..4 {
                fb.hline(graph.x + 1, graph.y + graph.h * row / 4, graph.w - 2, rgb(0x24303A));
            }
            for col in 1..6 {
                fb.vline(graph.x + graph.w * col / 6, graph.y + 1, graph.h - 2, rgb(0x24303A));
            }
            // The line, oldest at the left; a full minute of one-second samples.
            let n = history.len();
            for (index, value) in history.iter().enumerate() {
                let px = graph.x + 2 + (graph.w - 6) * index as i32 / 59;
                let py = graph.bottom() - 3 - ((graph.h - 8) as f32 * value / 100.0) as i32;
                fb.fill(Rect::new(px, py, 3, 3), rgb(0x37D67A));
                if index + 1 < n {
                    let next = history[index + 1];
                    let ny = graph.bottom() - 3 - ((graph.h - 8) as f32 * next / 100.0) as i32;
                    let steps = ((graph.w - 6) / 59).max(1);
                    for step in 0..steps {
                        let y = py + (ny - py) * step / steps;
                        fb.fill(Rect::new(px + step, y, 2, 2), rgb(0x37D67A));
                    }
                }
            }
            fonts.bold.draw(fb, x, graph.bottom() + 12, &headline, rgb(0x262626));
            fonts.regular.draw(fb, x, graph.bottom() + 32, &detail, rgb(0x595959));
        }
        let note_y = content.y + 30 + graph_h + 64;
        fonts.regular.draw(
            fb,
            content.x + 8,
            note_y,
            "CPU is the whole machine's use; memory is the sum of every process's working set.",
            rgb(0x595959),
        );
        let _ = theme;
    }

    fn paint_button(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, rect: Rect, label: &str, part: Part) {
        raised(fb, theme, rect, self.pressed == Some(part));
        let enabled = self.enabled(part);
        let shown = fonts.regular.elide(label, rect.w - 12);
        let x = rect.x + (rect.w - fonts.regular.measure(&shown)) / 2;
        let shift = i32::from(self.pressed == Some(part));
        let color = if enabled { theme.colors.text } else { theme.colors.shadow };
        fonts.regular.draw(fb, x + shift, rect.y + (rect.h - fonts.regular.height) / 2 + shift, &shown, color);
        if self.focus == part && self.keys {
            dotted(fb, rect.inset(3, 3, 3, 3), theme.colors.text);
        }
    }
}

fn dotted(fb: &mut Framebuffer, r: Rect, color: u32) {
    for x in r.x..r.right() {
        if (x - r.x) % 2 == 0 {
            fb.set(x, r.y, color);
            fb.set(x, r.bottom() - 1, color);
        }
    }
    for y in r.y..r.bottom() {
        if (y - r.y) % 2 == 0 {
            fb.set(r.x, y, color);
            fb.set(r.right() - 1, y, color);
        }
    }
}

impl Form for TaskManagerWindow {
    type Part = Part;

    fn title(&self) -> &str {
        TITLE
    }

    fn size(&self) -> (i32, i32) {
        SIZE
    }

    fn layout(&mut self, fonts: &Fonts) {
        self.titles = window::menu_bar_layout(fonts, &MENUS);
        let mut x = 8;
        self.tab_rects = self
            .style
            .tabs()
            .iter()
            .map(|tab| {
                let w = fonts.regular.measure(tab.label()) + 22;
                let rect = Rect::new(x, self.tabs_y(), w, 22);
                x += w + 2;
                rect
            })
            .collect();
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
        let frame = Frame { era: self.era, title: TITLE, active: self.active, icon: Some(&icon), buttons: &buttons };
        window::paint_frame(fb, theme, fonts, &frame);
        let looks: Vec<TitleLook> = (0..MENUS.len())
            .map(|i| if self.chosen == Some(i) { TitleLook::Chosen } else { TitleLook::Plain })
            .collect();
        window::paint_menu_bar(fb, theme, fonts, self.era, &MENUS, &self.titles, &looks, self.keys, self.active);
        self.paint_tabs(fb, theme, fonts);
        if self.tab == Tab::Performance {
            self.paint_performance(fb, theme, fonts);
        } else {
            self.paint_list(fb, theme, fonts);
        }
        if self.tab == Tab::Startup {
            self.paint_button(fb, theme, fonts, self.msconfig_rect(), "Change in MSConfig...", Part::OpenMsConfig);
            fonts.regular.draw(
                fb,
                self.msconfig_rect().right() + 10,
                self.msconfig_rect().y + 6,
                "Your own startup apps only. Changing them lives in MSConfig, with confirmation.",
                rgb(0x595959),
            );
        } else if self.tab != Tab::Performance {
            self.paint_button(fb, theme, fonts, self.end_task_rect(), self.end_task_label(), Part::EndTask);
        }
        let status = Rect::new(8, SIZE.1 - STATUS_H - 4, SIZE.0 - 16, STATUS_H);
        sunken(fb, theme, status);
        let text = fonts.regular.elide(&self.status_text(), status.w - 12);
        fonts.regular.draw(fb, status.x + 6, status.y + 4, &text, theme.colors.text);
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
        if let Some(i) = self.tab_rects.iter().position(|r| r.contains(x, y)) {
            return Some(Part::Tab(i));
        }
        if self.tab == Tab::Startup && self.msconfig_rect().contains(x, y) {
            return Some(Part::OpenMsConfig);
        }
        if self.tab != Tab::Performance && self.tab != Tab::Startup && self.end_task_rect().contains(x, y) {
            return Some(Part::EndTask);
        }
        if self.tab != Tab::Performance {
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
            if let Some(i) = self.column_rects().iter().position(|r| r.contains(x, y)) {
                return Some(Part::Header(i));
            }
            let area = self.list_area();
            if area.contains(x, y) {
                let row = self.scroll + ((y - area.y) / self.row_h()).max(0) as usize;
                if row < self.rows.len() {
                    return Some(Part::Row(row));
                }
            }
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
            Part::Tab(i) => self.tab_rects.get(i).copied()?,
            Part::Header(i) => self.column_rects().get(i).copied()?,
            Part::Row(i) => {
                let area = self.list_area();
                if i < self.scroll || i >= self.scroll + self.visible_rows() {
                    return None;
                }
                Rect::new(area.x, area.y + (i - self.scroll) as i32 * self.row_h(), area.w, self.row_h())
            }
            Part::ScrollUp => self.scroll_rect().map(|t| Rect::new(t.x, t.y, SCROLL_W, SCROLL_W))?,
            Part::ScrollDown => self.scroll_rect().map(|t| Rect::new(t.x, t.bottom() - SCROLL_W, SCROLL_W, SCROLL_W))?,
            Part::ScrollTrack => self.scroll_rect()?,
            Part::ScrollThumb => self.thumb_rect()?,
            Part::EndTask => self.end_task_rect(),
            Part::OpenMsConfig => self.msconfig_rect(),
            Part::Ask(_) => return None,
        })
    }

    fn enabled(&self, part: Part) -> bool {
        match part {
            Part::Maximize => false,
            Part::EndTask => self.end_task_intent().is_some(),
            Part::Header(i) => self.columns().get(i).is_some_and(|c| c.sort.is_some()),
            _ => true,
        }
    }

    fn focus(&self) -> Part {
        self.focus
    }

    fn set_focus(&mut self, part: Part) {
        self.focus = part;
        if let Part::Row(row) = part {
            self.select_row(row);
        }
    }

    fn tab_stops(&self) -> Vec<Part> {
        let mut stops = vec![Part::Row(self.selected_row)];
        if self.tab == Tab::Startup {
            stops.push(Part::OpenMsConfig);
        } else if self.tab != Tab::Performance && self.enabled(Part::EndTask) {
            stops.push(Part::EndTask);
        }
        stops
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
        Part::Row(self.selected_row)
    }

    fn escape(&self) -> Part {
        Part::Row(self.selected_row)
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
        match key {
            Key::Tab if mods.ctrl => {
                let tabs = self.style.tabs();
                let at = tabs.iter().position(|t| *t == self.tab).unwrap_or(0);
                let next = if mods.shift { (at + tabs.len() - 1) % tabs.len() } else { (at + 1) % tabs.len() };
                self.set_tab(tabs[next]);
            }
            Key::Up => self.move_selection(-1),
            Key::Down => self.move_selection(1),
            Key::PageUp => self.move_selection(-(self.visible_rows() as i32)),
            Key::PageDown => self.move_selection(self.visible_rows() as i32),
            Key::Home => self.select_row(0),
            Key::End => self.select_row(self.rows.len().saturating_sub(1)),
            Key::Delete => return Some(vec![Effect::Activate(Part::EndTask)]),
            Key::Other(0x74) => return Some(vec![Effect::Activate(Part::Ask(Command::Refresh))]), // F5
            Key::Enter if self.tab == Tab::Applications => self.go_to_process(),
            Key::Escape => {}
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
        match self.focus {
            Part::EndTask => vec![Effect::Activate(Part::EndTask)],
            Part::OpenMsConfig => vec![Effect::Activate(Part::OpenMsConfig)],
            _ => Vec::new(),
        }
    }

    fn press(&mut self, part: Option<Part>, _x: i32, y: i32) -> Press<Part> {
        match part {
            Some(Part::Minimize | Part::Close | Part::EndTask | Part::OpenMsConfig) => Press::Hold(part.unwrap()),
            Some(Part::Icon) => Press::Act(Part::Icon),
            Some(Part::Menu(i)) => Press::Act(Part::Menu(i)),
            Some(Part::Tab(i)) => {
                if let Some(tab) = self.style.tabs().get(i) {
                    self.set_tab(*tab);
                }
                Press::Done
            }
            Some(Part::Header(i)) => {
                if let Some(column) = self.columns().get(i).and_then(|c| c.sort) {
                    self.sort.click(column);
                    self.rebuild_rows();
                    self.sync_selected_row();
                }
                Press::Done
            }
            Some(Part::Row(row)) => {
                self.select_row(row);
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
                let page = self.visible_rows();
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
        if let Some(Part::Row(row)) = self.hit(x, y) {
            self.select_row(row);
            if self.tab == Tab::Applications {
                self.go_to_process();
            }
            return Some(Vec::new());
        }
        None
    }

    fn drag(&mut self, part: Part, grab_y: i32, value: i32, _x: i32, y: i32) -> bool {
        if part != Part::ScrollThumb {
            return false;
        }
        let span = self.list_area().h - 2 * SCROLL_W;
        let rows = if span > 0 { (y - grab_y) * self.rows.len() as i32 / span } else { 0 };
        let scroll = (value + rows).clamp(0, self.max_scroll() as i32) as usize;
        let changed = scroll != self.scroll;
        self.scroll = scroll;
        changed
    }

    fn wheel(&mut self, notches: i32) {
        self.scroll = (self.scroll as i32 - notches * 3).clamp(0, self.max_scroll() as i32) as usize;
    }
}

impl TaskManagerWindow {
    /// Applications > Go To Process: the Processes (or Details) tab, same pid.
    fn go_to_process(&mut self) {
        let pid = self.selection.pid;
        self.set_tab(Tab::Processes);
        if let Some(pid) = pid {
            self.selection.select(pid);
            self.sync_selected_row();
        }
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;
    use crate::text::Font;

    fn sample() -> Snapshot {
        Snapshot::new(
            vec![
                Process::new(4, "System", 1.0, 8 * 1024 * 1024, "SYSTEM", ProcessState::Running, Group::Windows).with_session(0),
                Process::new(1200, "explorer.exe", 2.5, 120 * 1024 * 1024, "Athrio", ProcessState::Running, Group::App)
                    .with_window()
                    .with_description("Windows Explorer"),
                Process::new(2400, "browser.exe", 45.0, 900 * 1024 * 1024, "Athrio", ProcessState::Running, Group::App).with_window(),
                Process::new(2600, "updater.exe", 0.5, 30 * 1024 * 1024, "Athrio", ProcessState::Suspended, Group::Background),
            ],
            8 * 1024 * 1024 * 1024,
        )
    }

    fn window(style: Style) -> TaskManagerWindow {
        let mut form = TaskManagerWindow::new(Era::Win2000, style);
        let regular = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        let bold = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap();
        form.layout(&Fonts { regular: &regular, bold: &bold });
        form.set_snapshot(sample(), 49.0);
        form
    }

    #[test]
    fn win7_opens_on_applications_and_goes_to_the_process() {
        let mut form = window(Style::Win7);
        assert_eq!(form.tab(), Tab::Applications);
        assert_eq!(form.rows.len(), 2, "only the windowed apps");
        form.select_row(0);
        let pid = form.selected_pid().unwrap();
        form.go_to_process();
        assert_eq!(form.tab(), Tab::Processes);
        assert_eq!(form.selected_pid(), Some(pid));
        assert_eq!(form.rows.len(), 4);
    }

    #[test]
    fn win10_groups_and_header_click_sorts() {
        let mut form = window(Style::Win10);
        assert_eq!(form.tab(), Tab::Processes);
        let headers = form.rows.iter().filter(|r| matches!(r.kind, RowKind::GroupHeader(_))).count();
        assert_eq!(headers, 3, "Apps, Background, Windows");
        // Click the Memory header (column 3): biggest first inside each group.
        form.press(Some(Part::Header(3)), 0, 0);
        assert_eq!(form.sort(), Sort { column: SortColumn::Memory, direction: SortDirection::Descending });
        let first_app = form.rows.iter().find(|r| matches!(r.kind, RowKind::Process(_))).unwrap();
        assert_eq!(first_app.cells[0], "browser.exe");
        // Again: flips.
        form.press(Some(Part::Header(3)), 0, 0);
        assert_eq!(form.sort().direction, SortDirection::Ascending);
    }

    #[test]
    fn selection_survives_a_refresh_and_end_task_warns() {
        let mut form = window(Style::Win7);
        form.set_tab(Tab::Processes);
        let row = form.rows.iter().position(|r| r.kind == RowKind::Process(2400)).unwrap();
        form.select_row(row);
        form.set_snapshot(sample(), 50.0);
        assert_eq!(form.selected_pid(), Some(2400));
        let intent = form.end_task_intent().unwrap();
        assert!(intent.requires_confirmation);
        assert_eq!(intent.warning, EndTaskWarning::UnsavedWork);
        // The critical one is flagged as such.
        let row = form.rows.iter().position(|r| r.kind == RowKind::Process(4)).unwrap();
        form.select_row(row);
        assert_eq!(form.end_task_intent().unwrap().warning, EndTaskWarning::CriticalSystemProcess);
        // Style switch keeps Processes and the selection.
        form.set_style(Style::Win10);
        assert_eq!(form.tab(), Tab::Processes);
        assert_eq!(form.selected_pid(), Some(4));
    }

    #[test]
    fn performance_history_is_kept_and_the_window_paints() {
        let mut form = window(Style::Win10);
        for i in 0..70 {
            form.set_snapshot(sample(), i as f32);
        }
        assert_eq!(form.cpu_history.len(), 60);
        form.set_tab(Tab::Performance);
        let regular = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        let bold = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap();
        form.layout(&Fonts { regular: &regular, bold: &bold });
        let theme = crate::theme::theme(Era::Win2000);
        let mut fb = Framebuffer::new(SIZE.0, SIZE.1, 0);
        form.paint(&mut fb, theme, &Fonts { regular: &regular, bold: &bold });
        assert_eq!(program_icon(16).width, 16);
    }
}
