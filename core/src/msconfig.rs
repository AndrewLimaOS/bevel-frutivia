//! Classic System Configuration (MSConfig), recreated natively as pure
//! logic (Bevel Frutivia): the General, Boot, Services, Startup and Tools
//! tabs, with the startup entries the person can switch on and off.
//!
//! This is a clean-room reimplementation of that documented behaviour; no
//! Microsoft code, binaries or artwork are used, and nothing here downloads
//! or embeds a redistributed original.
//!
//! # What the host may write — and what it must never write
//!
//! The core touches neither disk nor registry. The host supplies the entries
//! it found, and every change the person makes here is an *intention*
//! ([`ToggleIntent`]) that only takes effect in the model when the host
//! reports the person's explicit confirmation back through
//! [`MsConfig::apply_confirmed`]. When the host does apply a confirmed
//! intention, its scope is strictly the person's own sign-in:
//!
//! - **Allowed, after confirmation:** the current user's `Run` key
//!   (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`) and the current
//!   user's Startup folder. That is why [`StartupLocation`] has exactly two
//!   variants: a system-wide entry cannot even be represented here.
//! - **Never:** `HKLM` or any other user's keys, the boot configuration
//!   (BCD) behind the Boot tab, and service start types behind the Services
//!   tab. Those tabs are modelled for display and diagnosis only; their
//!   toggles produce intentions the host must not apply to the system — at
//!   most it explains where Windows itself manages them.
//!
//! A sane host disables a `Run` entry by moving its value to its own backup
//! key under `HKCU` (for example `HKCU\Software\BevelFrutivia\MsConfig\
//! DisabledRun`) and restores it on re-enable, and disables a Startup-folder
//! entry by moving the shortcut into a `Disabled` subfolder of the user's
//! own Startup folder. Either way the change is reversible from this same
//! window, which is the whole point of the classic tool.

/// Which tab of the classic window is showing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    General,
    Boot,
    Services,
    Startup,
    Tools,
}

impl Tab {
    /// Tabs in tab-strip order.
    pub const ALL: [Self; 5] = [Self::General, Self::Boot, Self::Services, Self::Startup, Self::Tools];

    /// The tab's caption.
    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Boot => "Boot",
            Self::Services => "Services",
            Self::Startup => "Startup",
            Self::Tools => "Tools",
        }
    }
}

/// Where a startup entry lives. Only the current user's own locations exist
/// here, by construction: see the module docs for the host contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StartupLocation {
    /// `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
    CurrentUserRun,
    /// The current user's Startup folder.
    CurrentUserStartupFolder,
}

impl StartupLocation {
    /// Both locations, registry first, as the classic list shows them.
    pub const ALL: [Self; 2] = [Self::CurrentUserRun, Self::CurrentUserStartupFolder];

    /// Location column text, in the classic wording.
    pub fn label(self) -> &'static str {
        match self {
            Self::CurrentUserRun => "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            Self::CurrentUserStartupFolder => "Startup folder (current user)",
        }
    }

    /// Short token used in the text format.
    pub fn token(self) -> &'static str {
        match self {
            Self::CurrentUserRun => "run",
            Self::CurrentUserStartupFolder => "folder",
        }
    }

    /// Parses a text-format token, tolerantly.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_lowercase().as_str() {
            "run" | "hkcu-run" | "registry" => Some(Self::CurrentUserRun),
            "folder" | "startup" | "startup-folder" => Some(Self::CurrentUserStartupFolder),
            _ => None,
        }
    }
}

/// One entry that runs at the person's sign-in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupEntry {
    /// Display name, e.g. `OneDrive`.
    pub name: String,
    /// The command line, exactly as found.
    pub command: String,
    /// Where the host found it (always a current-user location).
    pub location: StartupLocation,
    /// Whether it currently runs at sign-in.
    pub enabled: bool,
}

impl StartupEntry {
    /// Builds an entry, trimming name and command. None when either is
    /// empty: a nameless or commandless entry is not a thing the person can
    /// meaningfully switch.
    pub fn new(
        name: impl Into<String>,
        command: impl Into<String>,
        location: StartupLocation,
        enabled: bool,
    ) -> Option<Self> {
        let name = name.into().trim().to_string();
        let command = command.into().trim().to_string();
        if name.is_empty() || command.is_empty() {
            None
        } else {
            Some(Self { name, command, location, enabled })
        }
    }

    /// Identity for duplicate checks and toggle lookup: name plus location,
    /// name compared case-insensitively. The same program may legitimately
    /// appear once in `Run` and once in the Startup folder.
    fn same_identity(&self, name: &str, location: StartupLocation) -> bool {
        self.location == location && self.name.eq_ignore_ascii_case(name.trim())
    }
}

/// The General tab's startup selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StartupMode {
    /// Load everything, as usual.
    #[default]
    Normal,
    /// Basic devices and services only (diagnosis).
    Diagnostic,
    /// The person's own mix of the two check boxes below.
    Selective,
}

impl StartupMode {
    /// All three, in the order the radio buttons list them.
    pub const ALL: [Self; 3] = [Self::Normal, Self::Diagnostic, Self::Selective];

    /// Radio-button caption, in the classic wording.
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal startup",
            Self::Diagnostic => "Diagnostic startup",
            Self::Selective => "Selective startup",
        }
    }

    /// Text-format token.
    pub fn token(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Diagnostic => "diagnostic",
            Self::Selective => "selective",
        }
    }

    /// Parses a text-format token, tolerantly.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_lowercase().as_str() {
            "normal" => Some(Self::Normal),
            "diagnostic" => Some(Self::Diagnostic),
            "selective" => Some(Self::Selective),
            _ => None,
        }
    }
}

/// One row of the Boot tab, supplied by the host for display. Read-only in
/// the core and for the host: this tool never writes boot configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootEntry {
    /// Operating-system name as the boot menu words it.
    pub os_name: String,
    /// The entry Windows boots by default.
    pub is_default: bool,
    /// The entry the machine actually booted this time.
    pub is_current: bool,
}

/// The Boot tab's display state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootOptions {
    /// Entries the host read from the boot configuration.
    pub entries: Vec<BootEntry>,
    /// Boot-menu timeout in seconds, as read.
    pub timeout_seconds: u32,
    /// Whether safe boot is set, as read.
    pub safe_boot: bool,
}

impl Default for BootOptions {
    fn default() -> Self {
        Self { entries: Vec::new(), timeout_seconds: 30, safe_boot: false }
    }
}

/// One row of the Services tab, supplied by the host for display. Toggling
/// produces an intention the host must not apply to the system (see module
/// docs); the row exists so the person can see what is running and use
/// "Hide all Microsoft services" to spot third-party entries, as in the
/// classic tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceEntry {
    /// Service name.
    pub name: String,
    /// Manufacturer wording, e.g. `Microsoft Corporation`.
    pub manufacturer: String,
    /// Whether it is currently running.
    pub running: bool,
    /// Whether it is set to start (the check box state).
    pub enabled: bool,
}

impl ServiceEntry {
    /// True for a Microsoft service: what "Hide all Microsoft services"
    /// filters out, and what deserves the strongest warning.
    pub fn is_microsoft(&self) -> bool {
        self.manufacturer.to_lowercase().contains("microsoft")
    }
}

/// One row of the Tools tab: a classic diagnostic tool the host may offer to
/// launch. The core only catalogues them; launching is the host's business,
/// and only ever on the person's click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolEntry {
    /// Tool name, as the classic list words it.
    pub name: &'static str,
    /// One-line description.
    pub description: &'static str,
    /// The command a Windows host would run. Descriptive data for the host,
    /// never executed by the core.
    pub command: &'static str,
}

/// The classic Tools-tab catalogue.
pub const TOOLS: &[ToolEntry] = &[
    ToolEntry {
        name: "About Windows",
        description: "Shows the Windows version and build.",
        command: "winver.exe",
    },
    ToolEntry {
        name: "Change UAC Settings",
        description: "Adjusts User Account Control notifications.",
        command: "UserAccountControlSettings.exe",
    },
    ToolEntry {
        name: "Security and Maintenance",
        description: "Reviews security and maintenance messages.",
        command: "wscui.cpl",
    },
    ToolEntry {
        name: "Windows Troubleshooting",
        description: "Runs automated troubleshooters.",
        command: "control.exe /name Microsoft.Troubleshooting",
    },
    ToolEntry {
        name: "Computer Management",
        description: "Manages disks, users, services and more.",
        command: "compmgmt.msc",
    },
    ToolEntry {
        name: "System Information",
        description: "Detailed hardware and software inventory.",
        command: "msinfo32.exe",
    },
    ToolEntry {
        name: "Event Viewer",
        description: "Reads the system and application event logs.",
        command: "eventvwr.msc",
    },
    ToolEntry {
        name: "Programs",
        description: "Uninstalls or changes installed programs.",
        command: "appwiz.cpl",
    },
    ToolEntry {
        name: "System Properties",
        description: "Computer name, hardware and remote settings.",
        command: "sysdm.cpl",
    },
    ToolEntry {
        name: "Internet Options",
        description: "Browser connection and security settings.",
        command: "inetcpl.cpl",
    },
    ToolEntry {
        name: "Internet Protocol Configuration",
        description: "Shows the machine's IP configuration.",
        command: "ipconfig.exe",
    },
    ToolEntry {
        name: "Performance Monitor",
        description: "Charts performance counters over time.",
        command: "perfmon.exe",
    },
    ToolEntry {
        name: "Resource Monitor",
        description: "Live CPU, disk, network and memory use.",
        command: "resmon.exe",
    },
    ToolEntry {
        name: "Task Manager",
        description: "Processes, performance and startup apps.",
        command: "taskmgr.exe",
    },
    ToolEntry {
        name: "Command Prompt",
        description: "A command-line window.",
        command: "cmd.exe",
    },
    ToolEntry {
        name: "Registry Editor",
        description: "Edits the registry directly. Handle with care.",
        command: "regedit.exe",
    },
    ToolEntry {
        name: "Remote Assistance",
        description: "Invites someone trusted to help remotely.",
        command: "msra.exe",
    },
    ToolEntry {
        name: "System Restore",
        description: "Restores the system to an earlier point.",
        command: "rstrui.exe",
    },
];

/// What a toggle intention would touch if the host applied it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntentScope {
    /// The current user's own startup entry: the host may apply this after
    /// the person's explicit confirmation, and only this.
    CurrentUserStartup,
    /// A service: display/diagnosis only. The host must not change service
    /// configuration from this tool.
    ServiceDisplayOnly,
}

/// The intention to switch one entry on or off. Creating one changes
/// nothing; the model only moves when the host reports confirmation through
/// [`MsConfig::apply_confirmed`], and a stale intention (the entry changed
/// or vanished meanwhile) is refused rather than applied blind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToggleIntent {
    /// Entry name, as shown in the confirmation.
    pub name: String,
    /// Where the entry lives, for startup entries.
    pub location: Option<StartupLocation>,
    /// State when the intention was created.
    pub from_enabled: bool,
    /// State the person asked for.
    pub to_enabled: bool,
    /// Confirmation is always required; set by construction, never false,
    /// so a host cannot "forget" to ask.
    pub requires_confirmation: bool,
    /// Whether the host may apply this at all (see [`IntentScope`]).
    pub scope: IntentScope,
}

impl ToggleIntent {
    /// The sentence the confirmation dialog shows.
    pub fn confirmation_message(&self) -> String {
        let verb = if self.to_enabled { "Enable" } else { "Disable" };
        match self.scope {
            IntentScope::CurrentUserStartup => {
                format!("{verb} \"{}\" at your sign-in? This only changes your own startup entries.", self.name)
            }
            IntentScope::ServiceDisplayOnly => {
                format!(
                    "\"{}\" is a system service. This tool does not change services; Windows manages them in Services.",
                    self.name
                )
            }
        }
    }
}

/// What [`MsConfig::parse`] made of a text: the state, plus how many lines
/// were skipped as unrecognisable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseOutcome {
    /// The recovered state.
    pub config: MsConfig,
    /// Lines that were neither blank, comment, header nor a known record.
    pub skipped_lines: usize,
}

/// The whole window's model: General-tab choices, the person's startup
/// entries, and the display-only Boot/Services state the host supplied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MsConfig {
    /// General tab: startup selection.
    pub mode: StartupMode,
    /// General tab, Selective: "Load system services" check box. Modelled
    /// for display; applying it is outside the host's allowed scope.
    pub load_system_services: bool,
    /// General tab, Selective: "Load startup items" check box.
    pub load_startup_items: bool,
    /// Startup tab: the person's own entries.
    pub entries: Vec<StartupEntry>,
    /// Boot tab display state.
    pub boot: BootOptions,
    /// Services tab display rows.
    pub services: Vec<ServiceEntry>,
    /// Services tab: "Hide all Microsoft services" check box.
    pub hide_microsoft_services: bool,
}

impl Default for MsConfig {
    fn default() -> Self {
        Self {
            mode: StartupMode::Normal,
            load_system_services: true,
            load_startup_items: true,
            entries: Vec::new(),
            boot: BootOptions::default(),
            services: Vec::new(),
            hide_microsoft_services: false,
        }
    }
}

impl MsConfig {
    /// A fresh model: Normal startup, no entries yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a startup entry. False when an entry with the same name already
    /// exists in the same location (the host enumerated it twice).
    pub fn add_entry(&mut self, entry: StartupEntry) -> bool {
        if self.entries.iter().any(|existing| existing.same_identity(&entry.name, entry.location)) {
            return false;
        }
        self.entries.push(entry);
        true
    }

    /// Finds an entry by name and location.
    pub fn entry(&self, name: &str, location: StartupLocation) -> Option<&StartupEntry> {
        self.entries.iter().find(|entry| entry.same_identity(name, location))
    }

    /// Entries in list order: `Run` entries first, then Startup-folder
    /// entries, each alphabetical — the order the classic list presents.
    pub fn entries_sorted(&self) -> Vec<&StartupEntry> {
        let mut rows: Vec<&StartupEntry> = self.entries.iter().collect();
        rows.sort_by(|a, b| {
            let rank = |location: StartupLocation| match location {
                StartupLocation::CurrentUserRun => 0,
                StartupLocation::CurrentUserStartupFolder => 1,
            };
            rank(a.location)
                .cmp(&rank(b.location))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        rows
    }

    /// How many entries currently run at sign-in.
    pub fn enabled_count(&self) -> usize {
        self.entries.iter().filter(|entry| entry.enabled).count()
    }

    /// Records the intention to flip one entry. Changes nothing; see
    /// [`ToggleIntent`]. None when the entry is unknown.
    pub fn request_toggle(&self, name: &str, location: StartupLocation) -> Option<ToggleIntent> {
        let entry = self.entry(name, location)?;
        Some(ToggleIntent {
            name: entry.name.clone(),
            location: Some(location),
            from_enabled: entry.enabled,
            to_enabled: !entry.enabled,
            requires_confirmation: true,
            scope: IntentScope::CurrentUserStartup,
        })
    }

    /// Records intentions to enable every entry ("Enable all"). Entries
    /// already enabled produce no intention.
    pub fn request_enable_all(&self) -> Vec<ToggleIntent> {
        self.request_set_all(true)
    }

    /// Records intentions to disable every entry ("Disable all").
    pub fn request_disable_all(&self) -> Vec<ToggleIntent> {
        self.request_set_all(false)
    }

    fn request_set_all(&self, enabled: bool) -> Vec<ToggleIntent> {
        self.entries
            .iter()
            .filter(|entry| entry.enabled != enabled)
            .map(|entry| ToggleIntent {
                name: entry.name.clone(),
                location: Some(entry.location),
                from_enabled: entry.enabled,
                to_enabled: enabled,
                requires_confirmation: true,
                scope: IntentScope::CurrentUserStartup,
            })
            .collect()
    }

    /// Records the intention to flip a service's check box. The scope is
    /// [`IntentScope::ServiceDisplayOnly`]: the host explains instead of
    /// applying. None when the service is unknown.
    pub fn request_service_toggle(&self, name: &str) -> Option<ToggleIntent> {
        let service = self.services.iter().find(|service| service.name.eq_ignore_ascii_case(name.trim()))?;
        Some(ToggleIntent {
            name: service.name.clone(),
            location: None,
            from_enabled: service.enabled,
            to_enabled: !service.enabled,
            requires_confirmation: true,
            scope: IntentScope::ServiceDisplayOnly,
        })
    }

    /// Applies an intention the person explicitly confirmed. The host calls
    /// this only after its confirmation dialog said yes — and, for a
    /// startup entry, after it has written the person's own `Run` key or
    /// Startup folder. Refuses (false, nothing changed) when the intention
    /// is stale: the entry vanished, or its state no longer matches
    /// `from_enabled`. Service intentions are never applied here.
    pub fn apply_confirmed(&mut self, intent: &ToggleIntent) -> bool {
        if intent.scope != IntentScope::CurrentUserStartup {
            return false;
        }
        let Some(location) = intent.location else { return false };
        match self.entries.iter_mut().find(|entry| entry.same_identity(&intent.name, location)) {
            Some(entry) if entry.enabled == intent.from_enabled => {
                entry.enabled = intent.to_enabled;
                // Touching startup items is, by definition, Selective
                // startup in the classic window's own terms.
                if self.mode == StartupMode::Normal {
                    self.mode = StartupMode::Selective;
                }
                true
            }
            _ => false,
        }
    }

    /// Applies a confirmed batch ("Enable all" / "Disable all" behind one
    /// confirmation), returning how many intentions actually applied.
    pub fn apply_confirmed_all(&mut self, intents: &[ToggleIntent]) -> usize {
        intents.iter().filter(|intent| self.apply_confirmed(intent)).count()
    }

    /// Services-tab rows as shown: Microsoft services filtered out when the
    /// "Hide all Microsoft services" box is checked.
    pub fn visible_services(&self) -> Vec<&ServiceEntry> {
        self.services
            .iter()
            .filter(|service| !(self.hide_microsoft_services && service.is_microsoft()))
            .collect()
    }

    /// The Tools-tab catalogue.
    pub fn tools(&self) -> &'static [ToolEntry] {
        TOOLS
    }

    /// Serializes the model's own state (General choices plus the person's
    /// entries) to a forgiving text format. Boot and Services display rows
    /// are the host's to re-read, so they are not stored:
    ///
    /// ```text
    /// bevel-msconfig 1
    /// mode selective
    /// load-services yes
    /// load-startup yes
    /// entry<TAB>run<TAB>yes<TAB>OneDrive<TAB>"C:\...\OneDrive.exe" /background
    /// ```
    ///
    /// Entry fields are tab-separated with backslash escaping (`\\`, `\t`,
    /// `\n`, `\r`), so names and commands round-trip exactly.
    pub fn serialize(&self) -> String {
        let yes_no = |value: bool| if value { "yes" } else { "no" };
        let mut out = String::from("bevel-msconfig 1\n");
        out.push_str(&format!("mode {}\n", self.mode.token()));
        out.push_str(&format!("load-services {}\n", yes_no(self.load_system_services)));
        out.push_str(&format!("load-startup {}\n", yes_no(self.load_startup_items)));
        for entry in &self.entries {
            out.push_str(&format!(
                "entry\t{}\t{}\t{}\t{}\n",
                entry.location.token(),
                yes_no(entry.enabled),
                escape(&entry.name),
                escape(&entry.command)
            ));
        }
        out
    }

    /// Parses the text format tolerantly: unknown lines, comments, blank
    /// lines, CRLF and a byte-order mark are skipped; a malformed entry line
    /// is counted and dropped rather than guessed at. Never fails.
    pub fn parse(text: &str) -> ParseOutcome {
        let mut config = MsConfig::new();
        let mut skipped = 0usize;
        for raw_line in text.trim_start_matches('\u{feff}').lines() {
            let line = raw_line.trim_end_matches('\r');
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let mut words = trimmed.split_whitespace();
            match words.next() {
                Some("bevel-msconfig") => {}
                Some("mode") => match words.next().and_then(StartupMode::parse) {
                    Some(mode) => config.mode = mode,
                    None => skipped += 1,
                },
                Some("load-services") => match words.next().and_then(parse_yes_no) {
                    Some(value) => config.load_system_services = value,
                    None => skipped += 1,
                },
                Some("load-startup") => match words.next().and_then(parse_yes_no) {
                    Some(value) => config.load_startup_items = value,
                    None => skipped += 1,
                },
                Some("entry") => {
                    let fields: Vec<&str> = line.split('\t').collect();
                    let parsed = (|| {
                        if fields.len() < 5 {
                            return None;
                        }
                        let location = StartupLocation::parse(fields[1])?;
                        let enabled = parse_yes_no(fields[2].trim())?;
                        // Extra tabs belong to the command, escaped or not.
                        let command = fields[4..].join("\t");
                        StartupEntry::new(unescape(fields[3]), unescape(&command), location, enabled)
                    })();
                    match parsed {
                        Some(entry) => {
                            if !config.add_entry(entry) {
                                skipped += 1;
                            }
                        }
                        None => skipped += 1,
                    }
                }
                _ => skipped += 1,
            }
        }
        ParseOutcome { config, skipped_lines: skipped }
    }

    /// Convenience for hosts that do not care about the skipped count.
    pub fn from_text(text: &str) -> Self {
        Self::parse(text).config
    }
}

/// Parses the format's booleans, tolerantly.
fn parse_yes_no(text: &str) -> Option<bool> {
    match text.trim().to_lowercase().as_str() {
        "yes" | "true" | "1" | "on" | "sim" => Some(true),
        "no" | "false" | "0" | "off" | "não" | "nao" => Some(false),
        _ => None,
    }
}

/// Escapes a field onto one tab-separated line.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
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

    fn sample() -> MsConfig {
        let mut config = MsConfig::new();
        assert!(config.add_entry(
            StartupEntry::new(
                "OneDrive",
                "\"C:\\Users\\Athrio\\OneDrive.exe\" /background",
                StartupLocation::CurrentUserRun,
                true,
            )
                .unwrap()
        ));
        assert!(config.add_entry(
            StartupEntry::new(
                "Steam",
                "\"C:\\Program Files\\Steam\\steam.exe\" -silent",
                StartupLocation::CurrentUserRun,
                true,
            )
                .unwrap()
        ));
        assert!(config.add_entry(
            StartupEntry::new(
                "Meu script",
                "C:\\Users\\Athrio\\script.bat",
                StartupLocation::CurrentUserStartupFolder,
                false,
            )
                .unwrap()
        ));
        config
    }

    #[test]
    fn tabs_are_the_classic_five() {
        let labels: Vec<&str> = Tab::ALL.iter().map(|tab| tab.label()).collect();
        assert_eq!(labels, vec!["General", "Boot", "Services", "Startup", "Tools"]);
        assert_eq!(Tab::default(), Tab::General);
    }

    #[test]
    fn only_current_user_locations_exist() {
        // The host contract in type form: no HKLM, no other user, no system.
        assert_eq!(StartupLocation::ALL.len(), 2);
        for location in StartupLocation::ALL {
            assert!(location.label().contains("HKCU") || location.label().contains("current user"));
            assert_eq!(StartupLocation::parse(location.token()), Some(location));
        }
        assert_eq!(StartupLocation::parse("hklm"), None);
    }

    #[test]
    fn entries_need_a_name_and_a_command() {
        assert!(StartupEntry::new("  ", "cmd", StartupLocation::CurrentUserRun, true).is_none());
        assert!(StartupEntry::new("Nome", " ", StartupLocation::CurrentUserRun, true).is_none());
        let entry = StartupEntry::new(" Nome ", " cmd /x ", StartupLocation::CurrentUserRun, true).unwrap();
        assert_eq!((entry.name.as_str(), entry.command.as_str()), ("Nome", "cmd /x"));
    }

    #[test]
    fn duplicates_are_per_location_not_global() {
        let mut config = sample();
        assert!(!config.add_entry(
            StartupEntry::new("onedrive", "outro.exe", StartupLocation::CurrentUserRun, false).unwrap()
        ));
        assert!(config.add_entry(
            StartupEntry::new("OneDrive", "atalho.lnk", StartupLocation::CurrentUserStartupFolder, true).unwrap()
        ));
        assert_eq!(config.entries.len(), 4);
    }

    #[test]
    fn sorted_list_puts_run_first_then_alphabetical() {
        let config = sample();
        let names: Vec<&str> = config.entries_sorted().iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, vec!["OneDrive", "Steam", "Meu script"]);
        assert_eq!(config.enabled_count(), 2);
    }

    #[test]
    fn toggle_is_an_intention_until_confirmed() {
        let mut config = sample();
        let intent = config.request_toggle("Steam", StartupLocation::CurrentUserRun).unwrap();
        assert!(intent.requires_confirmation);
        assert_eq!(intent.scope, IntentScope::CurrentUserStartup);
        assert_eq!((intent.from_enabled, intent.to_enabled), (true, false));
        assert!(intent.confirmation_message().contains("your own startup entries"));
        // Asking changed nothing.
        assert!(config.entry("Steam", StartupLocation::CurrentUserRun).unwrap().enabled);
        assert_eq!(config.mode, StartupMode::Normal);

        assert!(config.apply_confirmed(&intent));
        assert!(!config.entry("Steam", StartupLocation::CurrentUserRun).unwrap().enabled);
        // Touching startup items makes it Selective, as in the classic tool.
        assert_eq!(config.mode, StartupMode::Selective);
        // The same intention again is stale and refused.
        assert!(!config.apply_confirmed(&intent));
        assert!(config.request_toggle("Inexistente", StartupLocation::CurrentUserRun).is_none());
    }

    #[test]
    fn enable_and_disable_all_only_intend_what_changes() {
        let mut config = sample();
        let disable = config.request_disable_all();
        assert_eq!(disable.len(), 2);
        assert_eq!(config.apply_confirmed_all(&disable), 2);
        assert_eq!(config.enabled_count(), 0);
        let enable = config.request_enable_all();
        assert_eq!(enable.len(), 3);
        assert_eq!(config.apply_confirmed_all(&enable), 3);
        assert_eq!(config.enabled_count(), 3);
        assert!(config.request_enable_all().is_empty());
    }

    #[test]
    fn service_toggles_are_display_only_and_never_applied() {
        let mut config = sample();
        config.services = vec![
            ServiceEntry {
                name: "Spooler".into(),
                manufacturer: "Microsoft Corporation".into(),
                running: true,
                enabled: true,
            },
            ServiceEntry {
                name: "MeuServico".into(),
                manufacturer: "Exemplo Ltda".into(),
                running: false,
                enabled: true,
            },
        ];
        let intent = config.request_service_toggle("Spooler").unwrap();
        assert_eq!(intent.scope, IntentScope::ServiceDisplayOnly);
        assert!(intent.confirmation_message().contains("does not change services"));
        assert!(!config.apply_confirmed(&intent));
        assert!(config.services[0].enabled);

        assert_eq!(config.visible_services().len(), 2);
        config.hide_microsoft_services = true;
        let visible = config.visible_services();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].name, "MeuServico");
    }

    #[test]
    fn tools_catalogue_has_the_classics() {
        let names: Vec<&str> = TOOLS.iter().map(|tool| tool.name).collect();
        for expected in ["Event Viewer", "System Information", "Task Manager", "Registry Editor", "System Restore"] {
            assert!(names.contains(&expected), "{expected}");
        }
        assert!(TOOLS.iter().all(|tool| !tool.description.is_empty() && !tool.command.is_empty()));
    }

    #[test]
    fn boot_options_are_display_state_with_classic_defaults() {
        let boot = BootOptions::default();
        assert_eq!(boot.timeout_seconds, 30);
        assert!(!boot.safe_boot);
        assert!(boot.entries.is_empty());
    }

    #[test]
    fn serialize_round_trips_entries_and_general_choices() {
        let mut config = sample();
        config.mode = StartupMode::Selective;
        config.load_startup_items = false;
        assert!(config.add_entry(
            StartupEntry::new(
                "Com\ttab",
                "cmd \"a\\b\"\nsegunda linha",
                StartupLocation::CurrentUserStartupFolder,
                true,
            )
                .unwrap()
        ));
        let outcome = MsConfig::parse(&config.serialize());
        assert_eq!(outcome.skipped_lines, 0);
        assert_eq!(outcome.config, config);
    }

    #[test]
    fn parse_tolerates_junk_crlf_bom_and_comments() {
        let text = concat!(
            "\u{feff}# estado\r\nbevel-msconfig 1\r\nmode selective\r\nload-startup não\r\nlixo\r\n",
            "entry\trun\tsim\tApp\tapp.exe /x\r\nentry\thklm\tyes\tSistema\tsys.exe\r\n",
            "entry\tfolder\tmaybe\tQuebrado\tq.exe\r\n"
        );
        let outcome = MsConfig::parse(text);
        assert_eq!(outcome.config.mode, StartupMode::Selective);
        assert!(!outcome.config.load_startup_items);
        assert_eq!(outcome.config.entries.len(), 1);
        assert_eq!(outcome.config.entries[0].name, "App");
        // Junk line + the HKLM entry (unrepresentable, dropped) + bad boolean.
        assert_eq!(outcome.skipped_lines, 3);
    }

    #[test]
    fn parse_empty_text_is_the_default_model() {
        let outcome = MsConfig::parse("");
        assert_eq!(outcome.config, MsConfig::default());
        assert_eq!(outcome.skipped_lines, 0);
        assert_eq!(MsConfig::from_text("só lixo\n").entries.len(), 0);
    }

    #[test]
    fn startup_modes_parse_and_label() {
        for mode in StartupMode::ALL {
            assert_eq!(StartupMode::parse(mode.token()), Some(mode));
            assert!(mode.label().ends_with("startup"));
        }
        assert_eq!(StartupMode::parse("turbo"), None);
    }
}

// ---- The window -------------------------------------------------------------------------
//
// The classic System Configuration window as a control kit form: General,
// Boot, Services, Startup and Tools tabs. Only the Startup tab changes
// anything, and even there the form only records intentions
// ([`MsConfig::request_toggle`]): the host confirms with the person, writes
// the current user's own `Run` key or Startup folder, and reports back
// through [`MsConfigWindow::apply_confirmed`]. General, Boot and Services
// are read-only display, and say so in the window.

use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::text::Fonts;
use crate::theme::{Era, Theme, rgb};
use crate::window::{self, ButtonLook, Frame, TitleButton};

/// The window's title.
pub const TITLE: &str = "System Configuration";

const SIZE: (i32, i32) = (760, 560);
const STATUS_H: i32 = 22;
const BUTTON_H: i32 = 26;
const SCROLL_W: i32 = 16;
const ROW_H: i32 = 20;

/// The parts of the window the mouse and keyboard act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Icon,
    Minimize,
    Maximize,
    Close,
    Tab(usize),
    /// A row of the current tab's list (Startup, Services or Tools).
    Row(usize),
    /// The check box of Startup row `i`: the host confirms and writes.
    ToggleStartup(usize),
    /// The check box of Services row `i`: display only, the host explains.
    ToggleService(usize),
    HideMicrosoft,
    EnableAll,
    DisableAll,
    /// Tools tab: launch the selected tool (the host runs it).
    Launch,
    Ok,
    Cancel,
    ScrollUp,
    ScrollDown,
    ScrollTrack,
    ScrollThumb,
}

/// The System Configuration window.
pub struct MsConfigWindow {
    era: Era,
    /// The model: the person's startup entries plus display-only state.
    pub config: MsConfig,
    tab: Tab,
    selected: usize,
    scroll: usize,
    tab_rects: Vec<Rect>,
    pressed: Option<Part>,
    focus: Part,
    active: bool,
    keys: bool,
    status_note: String,
}

impl MsConfigWindow {
    pub fn new(era: Era, config: MsConfig) -> MsConfigWindow {
        MsConfigWindow {
            era,
            config,
            tab: Tab::General,
            selected: 0,
            scroll: 0,
            tab_rects: Vec::new(),
            pressed: None,
            focus: Part::Ok,
            active: true,
            keys: era.always_shows_keys(),
            status_note: String::new(),
        }
    }

    pub fn era(&self) -> Era {
        self.era
    }

    pub fn set_era(&mut self, era: Era) {
        self.era = era;
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn set_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.selected = 0;
        self.scroll = 0;
    }

    /// Replaces the model with a fresh reading (after a write, or a re-read),
    /// keeping the tab.
    pub fn set_config(&mut self, config: MsConfig) {
        self.config = config;
        self.selected = self.selected.min(self.row_count().saturating_sub(1));
        self.scroll = self.scroll.min(self.max_scroll());
    }

    pub fn set_status_note(&mut self, note: impl Into<String>) {
        self.status_note = note.into();
    }

    /// The Startup entry at sorted row `i`, as shown.
    pub fn startup_at(&self, i: usize) -> Option<&StartupEntry> {
        self.config.entries_sorted().get(i).copied()
    }

    /// The intention to flip Startup row `i` (the host confirms and writes).
    pub fn toggle_intent(&self, i: usize) -> Option<ToggleIntent> {
        let entry = self.startup_at(i)?;
        self.config.request_toggle(&entry.name, entry.location)
    }

    /// The intention behind a Services check box: display only by scope.
    pub fn service_intent(&self, i: usize) -> Option<ToggleIntent> {
        let service = self.config.visible_services().get(i).copied()?;
        self.config.request_service_toggle(&service.name)
    }

    /// The Tools row selected now.
    pub fn selected_tool(&self) -> Option<&'static ToolEntry> {
        TOOLS.get(self.selected)
    }

    /// Reports a confirmed, written intention back into the model.
    pub fn apply_confirmed(&mut self, intent: &ToggleIntent) -> bool {
        self.config.apply_confirmed(intent)
    }

    fn row_count(&self) -> usize {
        match self.tab {
            Tab::Startup => self.config.entries.len(),
            Tab::Services => self.config.visible_services().len(),
            Tab::Tools => TOOLS.len(),
            Tab::General | Tab::Boot => 0,
        }
    }

    fn tabs_y(&self) -> i32 {
        window::CLIENT_Y + 8
    }

    fn page(&self) -> Rect {
        let top = self.tabs_y() + 24;
        Rect::new(10, top, SIZE.0 - 20, SIZE.1 - top - STATUS_H - BUTTON_H - 22)
    }

    fn list_area(&self) -> Rect {
        let page = self.page();
        let top = page.y + 34;
        let scroll = if self.max_scroll() > 0 { SCROLL_W } else { 0 };
        Rect::new(page.x + 10, top + 21, page.w - 20 - scroll, page.bottom() - top - 21 - 40)
    }

    fn visible_rows(&self) -> usize {
        // From the page, not `list_area` (whose scroll bar depends on this).
        let page = self.page();
        ((page.bottom() - (page.y + 34) - 21 - 40) / ROW_H).max(1) as usize
    }

    fn max_scroll(&self) -> usize {
        self.row_count().saturating_sub(self.visible_rows())
    }

    fn ok_rect(&self) -> Rect {
        Rect::new(SIZE.0 - 188, SIZE.1 - STATUS_H - BUTTON_H - 10, 84, BUTTON_H)
    }

    fn cancel_rect(&self) -> Rect {
        Rect::new(SIZE.0 - 96, SIZE.1 - STATUS_H - BUTTON_H - 10, 84, BUTTON_H)
    }

    fn enable_all_rect(&self) -> Rect {
        let page = self.page();
        Rect::new(page.right() - 196, page.bottom() - 36, 88, 24)
    }

    fn disable_all_rect(&self) -> Rect {
        let page = self.page();
        Rect::new(page.right() - 100, page.bottom() - 36, 88, 24)
    }

    fn launch_rect(&self) -> Rect {
        let page = self.page();
        Rect::new(page.right() - 100, page.bottom() - 36, 88, 24)
    }

    fn hide_microsoft_rect(&self) -> Rect {
        let page = self.page();
        Rect::new(page.x + 12, page.bottom() - 32, 260, 18)
    }

    fn scroll_rect(&self) -> Option<Rect> {
        if self.max_scroll() == 0 {
            return None;
        }
        let area = self.list_area();
        Some(Rect::new(area.right(), area.y, SCROLL_W, area.h))
    }

    fn thumb_rect(&self) -> Option<Rect> {
        let track = self.scroll_rect()?;
        let (total, visible, max) = (self.row_count().max(1) as i32, self.visible_rows() as i32, self.max_scroll() as i32);
        let span = (track.h - 2 * SCROLL_W).max(1);
        let thumb_h = (span * visible / total).max(16).min(span);
        let at = if max == 0 { 0 } else { (span - thumb_h) * self.scroll as i32 / max };
        Some(Rect::new(track.x, track.y + SCROLL_W + at, SCROLL_W, thumb_h))
    }

    fn ensure_visible(&mut self) {
        let visible = self.visible_rows();
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if self.selected >= self.scroll + visible {
            self.scroll = self.selected + 1 - visible;
        }
        self.scroll = self.scroll.min(self.max_scroll());
    }

    fn select(&mut self, row: usize) {
        if self.row_count() == 0 {
            return;
        }
        self.selected = row.min(self.row_count() - 1);
        self.focus = Part::Row(self.selected);
        self.ensure_visible();
    }

    fn status_text(&self) -> String {
        if !self.status_note.is_empty() {
            return self.status_note.clone();
        }
        match self.tab {
            Tab::Startup => format!(
                "{} of {} startup items enabled. Only your own sign-in entries are listed or changed.",
                self.config.enabled_count(),
                self.config.entries.len()
            ),
            Tab::Services => "Services are shown for diagnosis; this tool does not change them.".to_string(),
            Tab::Boot => "Boot settings are shown as read; this tool never writes boot configuration.".to_string(),
            Tab::General => "Only the Startup tab writes anything, after your confirmation.".to_string(),
            Tab::Tools => "Launch starts the selected Windows tool.".to_string(),
        }
    }
}

/// The program's own picture (a checklist with sliders), drawn by code.
pub fn program_icon(size: i32) -> Icon {
    let mut fb = Framebuffer::new(32, 32, 0);
    let box_ = Rect::new(5, 3, 22, 26);
    fb.fill(box_, rgb(0xFFFFFF));
    fb.frame(box_, rgb(0x3A4652), rgb(0x3A4652));
    for row in 0..3 {
        let y = 8 + row * 7;
        fb.frame(Rect::new(8, y, 6, 6), rgb(0x3A4652), rgb(0x3A4652));
        if row != 1 {
            for d in 0..3 {
                fb.set(9 + d, y + 3 + d / 2, rgb(0x1E7A34));
                fb.set(12 + d, y + 4 - d, rgb(0x1E7A34));
            }
        }
        fb.hline(17, y + 2, 7, rgb(0x8A94A0));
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

fn check_box(fb: &mut Framebuffer, theme: &Theme, x: i32, y: i32, checked: bool, enabled: bool) {
    let rect = Rect::new(x, y, 13, 13);
    fb.fill(rect, if enabled { rgb(0xFFFFFF) } else { theme.colors.face });
    sunken(fb, theme, rect);
    if checked {
        let color = if enabled { rgb(0x262626) } else { theme.colors.shadow };
        for d in 0..3 {
            fb.set(x + 3 + d, y + 6 + d / 2, color);
            fb.set(x + 3 + d, y + 7 + d / 2, color);
        }
        for d in 0..5 {
            fb.set(x + 6 + d, y + 8 - d, color);
            fb.set(x + 6 + d, y + 9 - d, color);
        }
    }
}

fn radio(fb: &mut Framebuffer, theme: &Theme, x: i32, y: i32, chosen: bool, enabled: bool) {
    let (cx, cy) = (x + 6, y + 6);
    for dy in -6..=6 {
        let half = (36i32 - dy * dy).isqrt();
        fb.hline(cx - half, cy + dy, 2 * half + 1, if enabled { rgb(0xFFFFFF) } else { theme.colors.face });
    }
    for dy in -6..=6 {
        let half = (36i32 - dy * dy).isqrt();
        fb.set(cx - half, cy + dy, theme.colors.shadow);
        fb.set(cx + half, cy + dy, theme.colors.shadow);
    }
    if chosen {
        for dy in -2..=2 {
            let half = (4i32 - dy * dy).isqrt();
            fb.hline(cx - half, cy + dy, 2 * half + 1, rgb(0x262626));
        }
    }
}

impl MsConfigWindow {
    fn paint_button(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, rect: Rect, label: &str, part: Part) {
        raised(fb, theme, rect, self.pressed == Some(part));
        let enabled = self.enabled(part);
        let x = rect.x + (rect.w - fonts.regular.measure(label)) / 2;
        let shift = i32::from(self.pressed == Some(part));
        let color = if enabled { theme.colors.text } else { theme.colors.shadow };
        fonts.regular.draw(fb, x + shift, rect.y + (rect.h - fonts.regular.height) / 2 + shift, label, color);
        if self.focus == part && self.keys {
            dotted(fb, rect.inset(3, 3, 3, 3), theme.colors.text);
        }
    }

    fn paint_general(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let page = self.page();
        let x = page.x + 24;
        let mut y = page.y + 24;
        fonts.bold.draw(fb, x, y, "Startup selection", theme.colors.text);
        y += 30;
        for mode in StartupMode::ALL {
            radio(fb, theme, x + 12, y, self.config.mode == mode, false);
            let label = match mode {
                StartupMode::Normal => "Normal startup - load all device drivers and services",
                StartupMode::Diagnostic => "Diagnostic startup - load basic devices and services only",
                StartupMode::Selective => "Selective startup",
            };
            fonts.regular.draw(fb, x + 34, y + 1, label, theme.colors.shadow);
            y += 26;
        }
        y += 6;
        for (checked, label) in [
            (self.config.load_system_services, "Load system services"),
            (self.config.load_startup_items, "Load startup items"),
        ] {
            check_box(fb, theme, x + 44, y, checked, false);
            fonts.regular.draw(fb, x + 66, y + 1, label, theme.colors.shadow);
            y += 26;
        }
        y += 18;
        for line in [
            "This recreation never writes boot configuration or service settings,",
            "so the choices above are shown as they stand, not applied from here.",
            "What it does change - only after you confirm each change - is your",
            "own startup entries on the Startup tab: your Run key and your",
            "Startup folder, nothing system-wide and nobody else's.",
        ] {
            fonts.regular.draw(fb, x, y, line, rgb(0x404040));
            y += 18;
        }
    }

    fn paint_boot(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let page = self.page();
        let x = page.x + 24;
        let mut y = page.y + 24;
        fonts.bold.draw(fb, x, y, "Operating system", theme.colors.text);
        y += 30;
        if self.config.boot.entries.is_empty() {
            fonts.regular.draw(fb, x + 12, y, "The boot configuration was not read.", theme.colors.shadow);
            y += 24;
        }
        for entry in &self.config.boot.entries {
            let mut label = entry.os_name.clone();
            if entry.is_current {
                label.push_str("  (current OS)");
            }
            if entry.is_default {
                label.push_str("  (default OS)");
            }
            fonts.regular.draw(fb, x + 12, y, &label, theme.colors.text);
            y += 24;
        }
        y += 12;
        fonts.regular.draw(
            fb,
            x,
            y,
            &if self.config.boot.timeout_seconds == 0 {
                "Timeout: not read (the boot configuration is not opened)".to_string()
            } else {
                format!("Timeout: {} seconds      Safe boot: {}", self.config.boot.timeout_seconds, if self.config.boot.safe_boot { "on" } else { "off" })
            },
            theme.colors.text,
        );
        y += 36;
        for line in [
            "Shown for diagnosis only. This tool never writes the boot",
            "configuration (BCD); Windows' own System Configuration and",
            "bcdedit remain the way to change it, with administrator rights.",
        ] {
            fonts.regular.draw(fb, x, y, line, rgb(0x404040));
            y += 18;
        }
    }

    /// One list tab (Startup, Services, Tools): header, rows, scroll bar.
    fn paint_list(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let page = self.page();
        let heading = match self.tab {
            Tab::Startup => "Startup items that run when you sign in (yours only):",
            Tab::Services => "Services (shown for diagnosis; not changed from here):",
            _ => "Diagnostic tools:",
        };
        fonts.regular.draw(fb, page.x + 12, page.y + 12, heading, theme.colors.text);
        let area = self.list_area();
        let header = Rect::new(area.x, area.y - 21, area.w, 20);
        fb.fill(Rect::new(area.x, header.y, area.w, area.h + 21), rgb(0xFFFFFF));
        sunken(fb, theme, Rect::new(area.x, header.y, area.w, area.h + 21).inset(-2, -2, -2, -2));
        let columns: &[(&str, i32)] = match self.tab {
            Tab::Startup => &[("Startup Item", 210), ("Command", 300), ("Location", 190)],
            Tab::Services => &[("Service", 260), ("Manufacturer", 220), ("Status", 120)],
            _ => &[("Tool Name", 240), ("Description", 460)],
        };
        let mut x = area.x;
        for (title, width) in columns {
            let rect = Rect::new(x, header.y, *width, 20);
            raised(fb, theme, rect, false);
            fonts.regular.draw(fb, rect.x + 5, rect.y + 3, title, theme.colors.text);
            x += width;
        }
        let visible = self.visible_rows();
        for index in self.scroll..(self.scroll + visible).min(self.row_count()) {
            let y = area.y + (index - self.scroll) as i32 * ROW_H;
            let rect = Rect::new(area.x, y, area.w, ROW_H);
            let selected = index == self.selected;
            if selected {
                fb.fill(rect, theme.colors.flash_face);
            }
            let color = if selected { theme.colors.flash_text } else { rgb(0x262626) };
            let mut cells: Vec<(i32, String)> = Vec::new();
            match self.tab {
                Tab::Startup => {
                    if let Some(entry) = self.startup_at(index) {
                        check_box(fb, theme, area.x + 4, y + 3, entry.enabled, true);
                        cells = vec![
                            (210, entry.name.strip_suffix(".lnk").unwrap_or(&entry.name).to_string()),
                            (300, entry.command.clone()),
                            (190, entry.location.label().to_string()),
                        ];
                        // The name sits right of its check box.
                        let shown = fonts.regular.elide(&cells[0].1, 210 - 30);
                        fonts.regular.draw(fb, area.x + 24, y + 3, &shown, color);
                        cells.remove(0);
                        x = area.x + 210;
                    }
                }
                Tab::Services => {
                    if let Some(service) = self.config.visible_services().get(index).copied() {
                        check_box(fb, theme, area.x + 4, y + 3, service.enabled, false);
                        cells = vec![
                            (260, service.name.clone()),
                            (220, service.manufacturer.clone()),
                            (120, if service.running { "Running".into() } else { "Stopped".into() }),
                        ];
                        let shown = fonts.regular.elide(&cells[0].1, 260 - 30);
                        fonts.regular.draw(fb, area.x + 24, y + 3, &shown, color);
                        cells.remove(0);
                        x = area.x + 260;
                    }
                }
                _ => {
                    if let Some(tool) = TOOLS.get(index) {
                        cells = vec![(240, tool.name.to_string()), (460, tool.description.to_string())];
                        x = area.x;
                    }
                }
            }
            for (width, cell) in cells {
                let shown = fonts.regular.elide(&cell, width - 10);
                fonts.regular.draw(fb, x + 5, y + 3, &shown, color);
                x += width;
            }
            if selected && self.keys && matches!(self.focus, Part::Row(_)) {
                dotted(fb, rect.inset(1, 1, 1, 1), theme.colors.text);
            }
        }
        if self.row_count() == 0 {
            let note = match self.tab {
                Tab::Startup => "No startup items in your Run key or Startup folder.",
                Tab::Services => "No services could be read (or all are hidden).",
                _ => "Nothing to show.",
            };
            fonts.regular.draw(fb, area.x + 8, area.y + 8, note, rgb(0x595959));
        }
        // The scroll bar.
        if let Some(track) = self.scroll_rect() {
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
        match self.tab {
            Tab::Startup => {
                self.paint_button(fb, theme, fonts, self.enable_all_rect(), "Enable all", Part::EnableAll);
                self.paint_button(fb, theme, fonts, self.disable_all_rect(), "Disable all", Part::DisableAll);
            }
            Tab::Services => {
                let rect = self.hide_microsoft_rect();
                check_box(fb, theme, rect.x, rect.y + 2, self.config.hide_microsoft_services, true);
                fonts.regular.draw(fb, rect.x + 20, rect.y + 3, "Hide all Microsoft services", theme.colors.text);
            }
            Tab::Tools => {
                self.paint_button(fb, theme, fonts, self.launch_rect(), "Launch", Part::Launch);
            }
            _ => {}
        }
    }
}

impl Form for MsConfigWindow {
    type Part = Part;

    fn title(&self) -> &str {
        TITLE
    }

    fn size(&self) -> (i32, i32) {
        SIZE
    }

    fn layout(&mut self, fonts: &Fonts) {
        let mut x = 12;
        self.tab_rects = Tab::ALL
            .iter()
            .map(|tab| {
                let w = fonts.regular.measure(tab.label()) + 24;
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
        // The tab strip and its page.
        let page = self.page();
        raised(fb, theme, page, false);
        for (tab, rect) in Tab::ALL.iter().zip(&self.tab_rects) {
            let front = *tab == self.tab;
            let r = if front { Rect::new(rect.x - 2, rect.y - 2, rect.w + 4, rect.h + 2) } else { *rect };
            raised(fb, theme, r, false);
            if front {
                fb.hline(r.x + 1, r.bottom() - 1, r.w - 2, theme.colors.face);
            }
            let x = r.x + (r.w - fonts.regular.measure(tab.label())) / 2;
            fonts.regular.draw(fb, x, r.y + 4, tab.label(), theme.colors.text);
        }
        match self.tab {
            Tab::General => self.paint_general(fb, theme, fonts),
            Tab::Boot => self.paint_boot(fb, theme, fonts),
            _ => self.paint_list(fb, theme, fonts),
        }
        self.paint_button(fb, theme, fonts, self.ok_rect(), "OK", Part::Ok);
        self.paint_button(fb, theme, fonts, self.cancel_rect(), "Cancel", Part::Cancel);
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
        if let Some(i) = self.tab_rects.iter().position(|r| r.contains(x, y)) {
            return Some(Part::Tab(i));
        }
        if self.ok_rect().contains(x, y) {
            return Some(Part::Ok);
        }
        if self.cancel_rect().contains(x, y) {
            return Some(Part::Cancel);
        }
        match self.tab {
            Tab::Startup => {
                if self.enable_all_rect().contains(x, y) {
                    return Some(Part::EnableAll);
                }
                if self.disable_all_rect().contains(x, y) {
                    return Some(Part::DisableAll);
                }
            }
            Tab::Services => {
                if self.hide_microsoft_rect().contains(x, y) {
                    return Some(Part::HideMicrosoft);
                }
            }
            Tab::Tools => {
                if self.launch_rect().contains(x, y) {
                    return Some(Part::Launch);
                }
            }
            _ => {}
        }
        if self.row_count() > 0 {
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
            let area = self.list_area();
            if area.contains(x, y) {
                let row = self.scroll + ((y - area.y) / ROW_H).max(0) as usize;
                if row < self.row_count() {
                    // The check box itself toggles; the rest of the row selects.
                    if x < area.x + 22 {
                        return Some(match self.tab {
                            Tab::Startup => Part::ToggleStartup(row),
                            Tab::Services => Part::ToggleService(row),
                            _ => Part::Row(row),
                        });
                    }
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
            Part::Tab(i) => self.tab_rects.get(i).copied()?,
            Part::Row(i) | Part::ToggleStartup(i) | Part::ToggleService(i) => {
                let area = self.list_area();
                if i < self.scroll || i >= self.scroll + self.visible_rows() {
                    return None;
                }
                Rect::new(area.x, area.y + (i - self.scroll) as i32 * ROW_H, area.w, ROW_H)
            }
            Part::HideMicrosoft => self.hide_microsoft_rect(),
            Part::EnableAll => self.enable_all_rect(),
            Part::DisableAll => self.disable_all_rect(),
            Part::Launch => self.launch_rect(),
            Part::Ok => self.ok_rect(),
            Part::Cancel => self.cancel_rect(),
            Part::ScrollUp => self.scroll_rect().map(|t| Rect::new(t.x, t.y, SCROLL_W, SCROLL_W))?,
            Part::ScrollDown => self.scroll_rect().map(|t| Rect::new(t.x, t.bottom() - SCROLL_W, SCROLL_W, SCROLL_W))?,
            Part::ScrollTrack => self.scroll_rect()?,
            Part::ScrollThumb => self.thumb_rect()?,
        })
    }

    fn enabled(&self, part: Part) -> bool {
        match part {
            Part::Maximize => false,
            Part::EnableAll => self.config.entries.iter().any(|e| !e.enabled),
            Part::DisableAll => self.config.entries.iter().any(|e| e.enabled),
            Part::Launch => self.selected_tool().is_some(),
            _ => true,
        }
    }

    fn focus(&self) -> Part {
        self.focus
    }

    fn set_focus(&mut self, part: Part) {
        self.focus = part;
        if let Part::Row(row) = part {
            self.select(row);
        }
    }

    fn tab_stops(&self) -> Vec<Part> {
        let mut stops = Vec::new();
        if self.row_count() > 0 {
            stops.push(Part::Row(self.selected));
        }
        match self.tab {
            Tab::Startup => {
                if self.enabled(Part::EnableAll) {
                    stops.push(Part::EnableAll);
                }
                if self.enabled(Part::DisableAll) {
                    stops.push(Part::DisableAll);
                }
            }
            Tab::Services => stops.push(Part::HideMicrosoft),
            Tab::Tools => stops.push(Part::Launch),
            _ => {}
        }
        stops.push(Part::Ok);
        stops.push(Part::Cancel);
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
        Part::Ok
    }

    fn escape(&self) -> Part {
        Part::Cancel
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        match key {
            Key::Tab if mods.ctrl => {
                let at = Tab::ALL.iter().position(|t| *t == self.tab).unwrap_or(0);
                let next = if mods.shift { (at + Tab::ALL.len() - 1) % Tab::ALL.len() } else { (at + 1) % Tab::ALL.len() };
                self.set_tab(Tab::ALL[next]);
            }
            Key::Up => self.select(self.selected.saturating_sub(1)),
            Key::Down => self.select(self.selected + 1),
            Key::PageUp => self.select(self.selected.saturating_sub(self.visible_rows())),
            Key::PageDown => self.select(self.selected + self.visible_rows()),
            Key::Home => self.select(0),
            Key::End => self.select(self.row_count().saturating_sub(1)),
            Key::Space if matches!(self.focus, Part::Row(_)) => {
                return Some(match self.tab {
                    Tab::Startup => vec![Effect::Activate(Part::ToggleStartup(self.selected))],
                    Tab::Services => vec![Effect::Activate(Part::ToggleService(self.selected))],
                    _ => Vec::new(),
                });
            }
            _ => return None,
        }
        Some(Vec::new())
    }

    fn typed(&mut self, _ch: char) -> Vec<Effect<Part>> {
        Vec::new()
    }

    fn access(&mut self, _ch: char) -> Vec<Effect<Part>> {
        Vec::new()
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        match self.focus {
            Part::Ok | Part::Cancel | Part::EnableAll | Part::DisableAll | Part::Launch | Part::HideMicrosoft => {
                vec![Effect::Activate(self.focus)]
            }
            Part::Row(row) => match self.tab {
                Tab::Startup => vec![Effect::Activate(Part::ToggleStartup(row))],
                Tab::Services => vec![Effect::Activate(Part::ToggleService(row))],
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    fn press(&mut self, part: Option<Part>, _x: i32, y: i32) -> Press<Part> {
        match part {
            Some(
                Part::Minimize
                | Part::Close
                | Part::Ok
                | Part::Cancel
                | Part::EnableAll
                | Part::DisableAll
                | Part::Launch
                | Part::ToggleStartup(_)
                | Part::ToggleService(_),
            ) => Press::Hold(part.unwrap()),
            Some(Part::Icon) => Press::Act(Part::Icon),
            Some(Part::Tab(i)) => {
                if let Some(tab) = Tab::ALL.get(i) {
                    self.set_tab(*tab);
                }
                Press::Done
            }
            Some(Part::Row(row)) => {
                self.select(row);
                Press::Done
            }
            Some(Part::HideMicrosoft) => {
                self.config.hide_microsoft_services = !self.config.hide_microsoft_services;
                self.selected = 0;
                self.scroll = 0;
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
            self.select(row);
            return Some(match self.tab {
                Tab::Startup => vec![Effect::Activate(Part::ToggleStartup(row))],
                Tab::Tools => vec![Effect::Activate(Part::Launch)],
                _ => Vec::new(),
            });
        }
        None
    }

    fn drag(&mut self, part: Part, grab_y: i32, value: i32, _x: i32, y: i32) -> bool {
        if part != Part::ScrollThumb {
            return false;
        }
        let span = self.list_area().h - 2 * SCROLL_W;
        let rows = if span > 0 { (y - grab_y) * self.row_count() as i32 / span } else { 0 };
        let scroll = (value + rows).clamp(0, self.max_scroll() as i32) as usize;
        let changed = scroll != self.scroll;
        self.scroll = scroll;
        changed
    }

    fn wheel(&mut self, notches: i32) {
        self.scroll = (self.scroll as i32 - notches * 3).clamp(0, self.max_scroll() as i32) as usize;
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;
    use crate::text::Font;

    fn sample() -> MsConfig {
        let mut config = MsConfig::new();
        config.add_entry(StartupEntry::new("OneDrive", "\"C:\\OneDrive.exe\" /background", StartupLocation::CurrentUserRun, true).unwrap());
        config.add_entry(StartupEntry::new("Chat", "C:\\Chat\\chat.exe", StartupLocation::CurrentUserStartupFolder, false).unwrap());
        config.services = vec![
            ServiceEntry { name: "Spooler".into(), manufacturer: "Microsoft Corporation".into(), running: true, enabled: true },
            ServiceEntry { name: "Updater".into(), manufacturer: "Example Ltd".into(), running: false, enabled: true },
        ];
        config.boot.entries = vec![BootEntry { os_name: "Windows 11".into(), is_default: true, is_current: true }];
        config
    }

    fn window() -> MsConfigWindow {
        let mut form = MsConfigWindow::new(Era::Win2000, sample());
        let regular = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        let bold = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap();
        form.layout(&Fonts { regular: &regular, bold: &bold });
        form
    }

    #[test]
    fn startup_rows_toggle_only_through_a_confirmed_intention() {
        let mut form = window();
        form.set_tab(Tab::Startup);
        assert_eq!(form.row_count(), 2);
        // Sorted: the Run entry first.
        assert_eq!(form.startup_at(0).unwrap().name, "OneDrive");
        let intent = form.toggle_intent(0).unwrap();
        assert!(intent.requires_confirmation);
        assert_eq!(intent.scope, IntentScope::CurrentUserStartup);
        assert!(!intent.to_enabled);
        // Nothing changed until the host confirms and writes.
        assert!(form.config.entries[0].enabled);
        assert!(form.apply_confirmed(&intent));
        assert!(!form.config.entries[0].enabled);
        assert_eq!(form.config.mode, StartupMode::Selective);
    }

    #[test]
    fn services_are_display_only_and_hide_microsoft_filters() {
        let mut form = window();
        form.set_tab(Tab::Services);
        assert_eq!(form.row_count(), 2);
        let intent = form.service_intent(0).unwrap();
        assert_eq!(intent.scope, IntentScope::ServiceDisplayOnly);
        assert!(!form.apply_confirmed(&intent), "a service intention is never applied");
        form.press(Some(Part::HideMicrosoft), 0, 0);
        assert_eq!(form.row_count(), 1);
        assert_eq!(form.config.visible_services()[0].name, "Updater");
    }

    #[test]
    fn every_tab_paints() {
        let mut form = window();
        let regular = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        let bold = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap();
        let theme = crate::theme::theme(Era::Win2000);
        for tab in Tab::ALL {
            form.set_tab(tab);
            form.layout(&Fonts { regular: &regular, bold: &bold });
            let mut fb = Framebuffer::new(SIZE.0, SIZE.1, 0);
            form.paint(&mut fb, theme, &Fonts { regular: &regular, bold: &bold });
        }
        assert_eq!(program_icon(16).width, 16);
    }
}
