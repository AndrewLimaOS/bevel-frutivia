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
