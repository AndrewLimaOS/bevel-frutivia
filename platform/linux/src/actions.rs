//! What the fixed Start-menu entries do on Linux (Documents, Computer,
//! Control Panel / Settings, Sleep, Restart, Shut Down, ...). Until the
//! 2026-12-17 fix these entries only logged; now every one maps to a real
//! command of the running desktop, chosen by `XDG_CURRENT_DESKTOP` with a
//! PATH-probed fallback chain, so KDE Plasma gets Dolphin/systemsettings,
//! Cinnamon gets Nemo/cinnamon-settings, GNOME Nautilus/gnome-control-center
//! and anything else `xdg-open`.
//!
//! Safety: Restart, Shut Down and Log Off ask first (kdialog/zenity/yad,
//! whichever the desktop ships; with none of them the action is refused and
//! logged, never executed unconfirmed). Sleep suspends directly, as the
//! originals did. Power goes through `systemctl`/`loginctl`, respecting the
//! session. `BEVEL_LINUX_DRY_RUN=1` prints the command instead of running
//! it (proof runs and tests use it; nothing powers off there).

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// A fixed menu entry's Linux meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fixed {
    /// The file manager at home — the Explorer/Computer entry.
    Computer,
    Home,
    Documents,
    Pictures,
    Music,
    Downloads,
    Videos,
    Recent,
    Favorites,
    Settings,
    Printers,
    Devices,
    Network,
    DefaultPrograms,
    Help,
    Run,
    Search,
    Update,
    Games,
    Sleep,
    Restart,
    ShutDown,
    LogOff,
    Lock,
}

/// The meaning of a menu label (English era labels and the Frutivia flavor's
/// EN/PT labels; the other Frutivia languages fall through to `None` and are
/// logged honestly until their labels join this table). Matching is on the
/// cleaned label, lowercased, trailing "..." removed.
pub fn meaning(label: &str) -> Option<Fixed> {
    let text = label.trim().trim_end_matches('.').trim().to_lowercase();
    let text = text.as_str();
    // "Log Off <user>" carries the account name; match the prefix.
    if text.starts_with("log off") || text.starts_with("fazer logoff") {
        return Some(Fixed::LogOff);
    }
    Some(match text {
        "computer" | "my computer" | "meu computador" | "computador" => Fixed::Computer,
        "home" | "pasta pessoal" => Fixed::Home,
        "documents" | "my documents" | "documentos" | "meus documentos" => Fixed::Documents,
        "pictures" | "my pictures" | "imagens" | "minhas imagens" => Fixed::Pictures,
        "music" | "my music" | "música" | "musica" | "minhas músicas" => Fixed::Music,
        "downloads" => Fixed::Downloads,
        "videos" | "vídeos" | "my videos" => Fixed::Videos,
        "recent items" | "my recent documents" | "recent documents" | "itens recentes" => Fixed::Recent,
        "favorites" | "favoritos" => Fixed::Favorites,
        "settings" | "control panel" | "configurações" | "configuracoes" | "painel de controle" => Fixed::Settings,
        "printers and faxes" | "printers" | "impressoras" => Fixed::Printers,
        "devices and printers" | "dispositivos e impressoras" => Fixed::Devices,
        "network" | "connect to" | "rede" => Fixed::Network,
        "default programs" | "programas padrão" => Fixed::DefaultPrograms,
        "help" | "help and support" | "ajuda" => Fixed::Help,
        "run" | "executar" => Fixed::Run,
        "search" | "find" | "pesquisar" | "buscar" => Fixed::Search,
        "windows update" | "update" | "atualizações" => Fixed::Update,
        "games" | "jogos" => Fixed::Games,
        "sleep" | "suspender" | "dormir" => Fixed::Sleep,
        "restart" | "reiniciar" => Fixed::Restart,
        "shut down" | "turn off computer" | "desligar" => Fixed::ShutDown,
        "lock" | "bloquear" => Fixed::Lock,
        _ => return None,
    })
}

/// Whether the action must ask the person first.
pub fn needs_confirmation(action: Fixed) -> bool {
    matches!(action, Fixed::Restart | Fixed::ShutDown | Fixed::LogOff)
}

/// The desktop family from `XDG_CURRENT_DESKTOP`-style text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Desktop {
    Kde,
    Cinnamon,
    Gnome,
    Xfce,
    Mate,
    Lxqt,
    Other,
}

pub fn desktop_of(xdg_current_desktop: &str) -> Desktop {
    let text = xdg_current_desktop.to_lowercase();
    if text.contains("kde") || text.contains("plasma") {
        Desktop::Kde
    } else if text.contains("cinnamon") {
        Desktop::Cinnamon
    } else if text.contains("gnome") || text.contains("unity") || text.contains("pantheon") {
        Desktop::Gnome
    } else if text.contains("xfce") {
        Desktop::Xfce
    } else if text.contains("mate") {
        Desktop::Mate
    } else if text.contains("lxqt") {
        Desktop::Lxqt
    } else {
        Desktop::Other
    }
}

/// One command to run: program + arguments.
pub type Cmd = Vec<String>;

fn cmd(parts: &[&str]) -> Cmd {
    parts.iter().map(|s| s.to_string()).collect()
}

/// The first candidate whose program `available` accepts.
fn first(candidates: Vec<Cmd>, available: &dyn Fn(&str) -> bool) -> Option<Cmd> {
    candidates.into_iter().find(|c| available(&c[0]))
}

/// The file-manager command opening `path` on this desktop: the desktop's
/// own manager first, then any known manager on PATH, then `xdg-open`.
pub fn file_manager(desktop: Desktop, path: &str, available: &dyn Fn(&str) -> bool) -> Cmd {
    let own = match desktop {
        Desktop::Kde => "dolphin",
        Desktop::Cinnamon => "nemo",
        Desktop::Gnome => "nautilus",
        Desktop::Xfce => "thunar",
        Desktop::Mate => "caja",
        Desktop::Lxqt => "pcmanfm-qt",
        Desktop::Other => "xdg-open",
    };
    let mut candidates = vec![cmd(&[own, path])];
    for manager in ["dolphin", "nemo", "nautilus", "thunar", "caja", "pcmanfm-qt", "pcmanfm"] {
        if manager != own {
            candidates.push(cmd(&[manager, path]));
        }
    }
    candidates.push(cmd(&["xdg-open", path]));
    first(candidates, available).unwrap_or_else(|| cmd(&["xdg-open", path]))
}

/// The settings command for a page (`None` = the settings home).
pub fn settings(desktop: Desktop, page: Option<&str>, available: &dyn Fn(&str) -> bool) -> Cmd {
    let own: Cmd = match (desktop, page) {
        (Desktop::Kde, _) => cmd(&["systemsettings"]),
        (Desktop::Cinnamon, Some(p)) => cmd(&["cinnamon-settings", p]),
        (Desktop::Cinnamon, None) => cmd(&["cinnamon-settings"]),
        (Desktop::Gnome, Some(p)) => cmd(&["gnome-control-center", p]),
        (Desktop::Gnome, None) => cmd(&["gnome-control-center"]),
        (Desktop::Xfce, _) => cmd(&["xfce4-settings-manager"]),
        (Desktop::Mate, _) => cmd(&["mate-control-center"]),
        (Desktop::Lxqt, _) => cmd(&["lxqt-config"]),
        (Desktop::Other, _) => cmd(&["systemsettings"]),
    };
    let mut candidates = vec![own];
    for program in ["systemsettings", "cinnamon-settings", "gnome-control-center", "xfce4-settings-manager", "mate-control-center", "lxqt-config"] {
        candidates.push(cmd(&[program]));
    }
    first(candidates, available).unwrap_or_else(|| cmd(&["systemsettings"]))
}

/// The command behind one fixed action. `home` and the XDG folders are
/// resolved by the caller (`folders`), so this stays pure and testable.
/// `session_id` is `$XDG_SESSION_ID` for the loginctl fallbacks.
pub fn command_for(
    action: Fixed,
    desktop: Desktop,
    folders: &Folders,
    session_id: Option<&str>,
    available: &dyn Fn(&str) -> bool,
) -> Option<Cmd> {
    let open = |path: &str| Some(file_manager(desktop, path, available));
    match action {
        Fixed::Computer | Fixed::Home => open(&folders.home),
        Fixed::Documents => open(&folders.documents),
        Fixed::Pictures => open(&folders.pictures),
        Fixed::Music => open(&folders.music),
        Fixed::Downloads => open(&folders.downloads),
        Fixed::Videos => open(&folders.videos),
        Fixed::Recent => open(match desktop {
            Desktop::Kde => "recent:/",
            _ => "recent:///",
        }),
        Fixed::Favorites => open(&folders.home),
        Fixed::Settings => Some(settings(desktop, None, available)),
        Fixed::Printers | Fixed::Devices => Some(match desktop {
            Desktop::Cinnamon => settings(desktop, Some("printers"), available),
            Desktop::Gnome => settings(desktop, Some("printers"), available),
            _ => first(vec![cmd(&["system-config-printer"]), settings(desktop, None, available)], available)
                .unwrap_or_else(|| settings(desktop, None, available)),
        }),
        Fixed::Network => Some(match desktop {
            Desktop::Gnome => settings(desktop, Some("network"), available),
            Desktop::Cinnamon => settings(desktop, Some("network"), available),
            _ => first(vec![cmd(&["nm-connection-editor"]), settings(desktop, None, available)], available)
                .unwrap_or_else(|| settings(desktop, None, available)),
        }),
        Fixed::DefaultPrograms => Some(match desktop {
            Desktop::Cinnamon => settings(desktop, Some("default"), available),
            Desktop::Gnome => settings(desktop, Some("default-apps"), available),
            _ => settings(desktop, None, available),
        }),
        Fixed::Help => first(
            vec![cmd(&["helpcenter"]), cmd(&["yelp"]), cmd(&["gnome-help"]), cmd(&["xdg-open", "https://github.com/AndrewLimaOS/bevel-frutivia"])],
            available,
        ),
        Fixed::Run | Fixed::Search => first(
            vec![
                cmd(&["krunner"]),
                cmd(&["xfce4-appfinder"]),
                cmd(&["rofi", "-show", "run"]),
                cmd(&["dmenu_run"]),
                cmd(&["mate-panel", "--run-dialog"]),
                cmd(&["cinnamon-settings"]),
            ],
            available,
        ),
        Fixed::Update => first(
            vec![
                cmd(&["plasma-discover"]),
                cmd(&["mintupdate"]),
                cmd(&["gnome-software"]),
                cmd(&["pamac-manager"]),
                cmd(&["octopi"]),
                settings(desktop, None, available),
            ],
            available,
        ),
        Fixed::Games => first(vec![cmd(&["steam"]), cmd(&["lutris"]), cmd(&["heroic"])], available)
            .or_else(|| open(&folders.home)),
        Fixed::Sleep => Some(cmd(&["systemctl", "suspend"])),
        Fixed::Restart => Some(cmd(&["systemctl", "reboot"])),
        Fixed::ShutDown => Some(cmd(&["systemctl", "poweroff"])),
        Fixed::LogOff => first(
            vec![
                cmd(&["qdbus", "org.kde.ksmserver", "/KSMServer", "logout", "0", "0", "0"]),
                cmd(&["qdbus6", "org.kde.ksmserver", "/KSMServer", "logout", "0", "0", "0"]),
                cmd(&["cinnamon-session-quit", "--logout", "--no-prompt"]),
                cmd(&["gnome-session-quit", "--logout", "--no-prompt"]),
            ],
            available,
        )
        .or_else(|| session_id.map(|id| cmd(&["loginctl", "terminate-session", id]))),
        Fixed::Lock => first(
            vec![
                cmd(&["loginctl", "lock-session"]),
                cmd(&["cinnamon-screensaver-command", "--lock"]),
                cmd(&["xdg-screensaver", "lock"]),
            ],
            available,
        ),
    }
}

/// The person's folders, XDG user dirs honored.
#[derive(Clone, Debug)]
pub struct Folders {
    pub home: String,
    pub documents: String,
    pub pictures: String,
    pub music: String,
    pub downloads: String,
    pub videos: String,
}

/// Parses `user-dirs.dirs` content (`XDG_DOCUMENTS_DIR="$HOME/Documentos"`).
pub fn parse_user_dirs(text: &str, home: &str) -> Folders {
    let get = |key: &str, fallback: &str| -> String {
        for line in text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix(key).and_then(|r| r.strip_prefix('=')) {
                let value = rest.trim().trim_matches('"');
                let value = value.replace("$HOME", home);
                if !value.is_empty() {
                    return value;
                }
            }
        }
        format!("{home}/{fallback}")
    };
    Folders {
        home: home.to_string(),
        documents: get("XDG_DOCUMENTS_DIR", "Documents"),
        pictures: get("XDG_PICTURES_DIR", "Pictures"),
        music: get("XDG_MUSIC_DIR", "Music"),
        downloads: get("XDG_DOWNLOAD_DIR", "Downloads"),
        videos: get("XDG_VIDEOS_DIR", "Videos"),
    }
}

fn folders() -> Folders {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
    let config = std::env::var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(&home).join(".config"));
    let text = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    parse_user_dirs(&text, &home)
}

fn on_path(program: &str) -> bool {
    if program.contains('/') {
        return std::path::Path::new(program).exists();
    }
    std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
        .unwrap_or(false)
}

fn spawn(command: &Cmd) {
    if std::env::var_os("BEVEL_LINUX_DRY_RUN").is_some() {
        println!("dry-run: would run {}", command.join(" "));
        return;
    }
    match Command::new(&command[0])
        .args(&command[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => println!("ran {} (pid {})", command.join(" "), child.id()),
        Err(e) => println!("could not run {}: {e}", command.join(" ")),
    }
}

/// Asks before a power action, in a helper thread so the bar stays alive:
/// kdialog, zenity or yad, whichever exists. With none of them the action
/// is refused (logged) rather than executed unconfirmed.
fn confirm_then(action: Fixed, command: Cmd) {
    let question = match action {
        Fixed::ShutDown => "Shut down the computer? / Desligar o computador?",
        Fixed::Restart => "Restart the computer? / Reiniciar o computador?",
        _ => "Log off? / Encerrar a sessão?",
    };
    if std::env::var_os("BEVEL_LINUX_DRY_RUN").is_some() {
        println!("dry-run: would ask {question:?} and then run {}", command.join(" "));
        return;
    }
    let dialog: Option<Cmd> = first(
        vec![
            cmd(&["kdialog", "--title", "Bevel Frutivia", "--yesno", question]),
            cmd(&["zenity", "--question", "--title=Bevel Frutivia", &format!("--text={question}")]),
            cmd(&["yad", "--question", "--title=Bevel Frutivia", &format!("--text={question}")]),
        ],
        &on_path,
    );
    let Some(dialog) = dialog else {
        println!("{action:?} refused: no confirmation dialog (kdialog/zenity/yad) on this system, so nothing was executed");
        return;
    };
    std::thread::spawn(move || {
        let answer = Command::new(&dialog[0]).args(&dialog[1..]).stdin(Stdio::null()).status();
        match answer {
            Ok(status) if status.success() => spawn(&command),
            Ok(_) => println!("{action:?} cancelled at the confirmation dialog"),
            Err(e) => println!("confirmation dialog {} failed: {e}; nothing was executed", dialog[0]),
        }
    });
}

/// Runs one fixed menu entry by its label. Returns false when the label has
/// no Linux meaning yet (the caller logs it honestly).
pub fn run(label: &str) -> bool {
    let Some(action) = meaning(label) else { return false };
    let desktop = desktop_of(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default());
    let session = std::env::var("XDG_SESSION_ID").ok();
    let Some(command) = command_for(action, desktop, &folders(), session.as_deref(), &on_path) else {
        println!("menu choice: {label:?} ({action:?}) has no command on this system");
        return true;
    };
    println!("menu choice: {label:?} -> {action:?} on {desktop:?}: {}", command.join(" "));
    if needs_confirmation(action) {
        confirm_then(action, command);
    } else {
        spawn(&command);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders() -> Folders {
        parse_user_dirs("XDG_DOCUMENTS_DIR=\"$HOME/Documentos\"\nXDG_DOWNLOAD_DIR=\"$HOME/Downloads\"\n", "/home/maria")
    }

    fn all(_: &str) -> bool {
        true
    }

    fn none(_: &str) -> bool {
        false
    }

    #[test]
    fn era_and_frutivia_labels_have_meanings() {
        for (label, want) in [
            ("Documents", Fixed::Documents),
            ("My Computer", Fixed::Computer),
            ("Computer", Fixed::Computer),
            ("Control Panel", Fixed::Settings),
            ("Settings", Fixed::Settings),
            ("Configurações", Fixed::Settings),
            ("Pasta pessoal", Fixed::Home),
            ("Documentos", Fixed::Documents),
            ("Suspender", Fixed::Sleep),
            ("Reiniciar", Fixed::Restart),
            ("Desligar", Fixed::ShutDown),
            ("Shut Down...", Fixed::ShutDown),
            ("Turn Off Computer", Fixed::ShutDown),
            ("Log Off maria...", Fixed::LogOff),
            ("Run...", Fixed::Run),
            ("Help and Support", Fixed::Help),
        ] {
            assert_eq!(meaning(label), Some(want), "{label}");
        }
        assert_eq!(meaning("Programs"), None);
    }

    #[test]
    fn explorer_is_the_desktops_own_file_manager() {
        let f = folders();
        assert_eq!(command_for(Fixed::Computer, Desktop::Kde, &f, None, &all).unwrap(), cmd(&["dolphin", "/home/maria"]));
        assert_eq!(command_for(Fixed::Computer, Desktop::Cinnamon, &f, None, &all).unwrap(), cmd(&["nemo", "/home/maria"]));
        assert_eq!(command_for(Fixed::Documents, Desktop::Kde, &f, None, &all).unwrap(), cmd(&["dolphin", "/home/maria/Documentos"]));
        // Nothing installed: xdg-open still opens the folder.
        assert_eq!(command_for(Fixed::Computer, Desktop::Kde, &f, None, &none).unwrap(), cmd(&["xdg-open", "/home/maria"]));
    }

    #[test]
    fn settings_is_systemsettings_on_kde_and_cinnamon_settings_on_cinnamon() {
        let f = folders();
        assert_eq!(command_for(Fixed::Settings, Desktop::Kde, &f, None, &all).unwrap(), cmd(&["systemsettings"]));
        assert_eq!(command_for(Fixed::Settings, Desktop::Cinnamon, &f, None, &all).unwrap(), cmd(&["cinnamon-settings"]));
        assert_eq!(command_for(Fixed::Settings, Desktop::Gnome, &f, None, &all).unwrap(), cmd(&["gnome-control-center"]));
    }

    #[test]
    fn power_maps_to_systemctl_and_asks_first() {
        let f = folders();
        assert_eq!(command_for(Fixed::Sleep, Desktop::Kde, &f, None, &all).unwrap(), cmd(&["systemctl", "suspend"]));
        assert_eq!(command_for(Fixed::Restart, Desktop::Kde, &f, None, &all).unwrap(), cmd(&["systemctl", "reboot"]));
        assert_eq!(command_for(Fixed::ShutDown, Desktop::Kde, &f, None, &all).unwrap(), cmd(&["systemctl", "poweroff"]));
        assert!(needs_confirmation(Fixed::ShutDown));
        assert!(needs_confirmation(Fixed::Restart));
        assert!(needs_confirmation(Fixed::LogOff));
        assert!(!needs_confirmation(Fixed::Sleep));
        // Log off falls back to loginctl for the session.
        assert_eq!(
            command_for(Fixed::LogOff, Desktop::Other, &f, Some("3"), &none).unwrap(),
            cmd(&["loginctl", "terminate-session", "3"])
        );
    }

    #[test]
    fn desktop_names_parse() {
        assert_eq!(desktop_of("KDE"), Desktop::Kde);
        assert_eq!(desktop_of("X-Cinnamon"), Desktop::Cinnamon);
        assert_eq!(desktop_of("GNOME"), Desktop::Gnome);
        assert_eq!(desktop_of(""), Desktop::Other);
    }
}
