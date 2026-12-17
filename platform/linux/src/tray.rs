//! The real notification area: StatusNotifierItem/Watcher over the session
//! bus (the KDE/freedesktop tray protocol every Linux desktop speaks),
//! through the hand-rolled D-Bus client in `dbus`.
//!
//! The bar is a StatusNotifier **host**. When no watcher owns
//! `org.kde.StatusNotifierWatcher` yet, the bar takes that role too (items
//! register with it directly, `RegisteredStatusNotifierItems` is answered,
//! the registered/unregistered signals are emitted); when a watcher already
//! runs (Plasma, a standalone watcher), the bar registers as a host and
//! follows its item list. Either way each item's properties are read
//! (`Title`, `Status`, `IconName`/`IconPixmap`, attention variants,
//! `ToolTip`, `ItemIsMenu`), its `NewIcon`/`NewStatus`/... signals refresh
//! it, `NameOwnerChanged` removes it when its program exits, and clicks go
//! back as `Activate`/`SecondaryActivate`/`ContextMenu` with screen
//! coordinates, as the protocol asks.
//!
//! With no session bus or no items the caller keeps the demo tray and says
//! so in the log; the moment a real item stands, the demo pictures go.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use bevel_core::fb::Icon;
use bevel_core::paint::Bar;
use bevel_core::theme::BarStyle;

use crate::dbus::{Connection, Message, Value, MSG_CALL, MSG_ERROR, MSG_RETURN, MSG_SIGNAL};
use crate::{icons, Look};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM_IFACE: &str = "org.kde.StatusNotifierItem";
const ITEM_PATH: &str = "/StatusNotifierItem";
const PROPS_IFACE: &str = "org.freedesktop.DBus.Properties";
const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";

/// How many tray icons stand before the overflow arrow (XP/7) or the cap
/// (classic/Vista) hides the rest. The originals hid by policy; here the
/// arrow opens them all, honestly counted in the log.
const TRAY_CAP: usize = 8;
const TRAY_HARD_CAP: usize = 16;

/// One registered StatusNotifier item, as last read from its properties.
#[derive(Clone, Debug)]
pub struct TrayItem {
    /// Bus name the item lives on (unique or well-known).
    pub bus: String,
    /// Object path of the item on that bus name.
    pub path: String,
    pub title: String,
    /// `Passive`, `Active` or `NeedsAttention`.
    pub status: String,
    pub icon_name: Option<String>,
    pub attention_icon_name: Option<String>,
    /// The best `IconPixmap` offered, raw (fitted to 16 at paint time).
    pub icon_pixmap: Option<Icon>,
    pub attention_pixmap: Option<Icon>,
    pub tooltip: String,
    pub item_is_menu: bool,
}

impl TrayItem {
    fn new(bus: String, path: String) -> TrayItem {
        TrayItem {
            bus,
            path,
            title: String::new(),
            status: "Active".into(),
            icon_name: None,
            attention_icon_name: None,
            icon_pixmap: None,
            attention_pixmap: None,
            tooltip: String::new(),
            item_is_menu: false,
        }
    }
    pub fn key(&self) -> String {
        format!("{}{}", self.bus, self.path)
    }
    pub fn needs_attention(&self) -> bool {
        self.status == "NeedsAttention"
    }
    /// The 16×16 picture for the bar. `attention_phase` alternates while an
    /// item needs attention, so it blinks between its attention and normal
    /// pictures (or in and out, with no attention picture of its own).
    pub fn icon16(&self, smooth: bool, attention_phase: bool) -> Option<Icon> {
        if self.needs_attention() && attention_phase {
            if let Some(raw) = &self.attention_pixmap {
                return Some(icons::fit(raw, 16, smooth));
            }
            if let Some(icon) = icons::program_icon(self.attention_icon_name.as_deref(), 16, smooth) {
                return Some(icon);
            }
            // No attention picture: blink out on the attention phase.
            return None;
        }
        if let Some(raw) = &self.icon_pixmap {
            return Some(icons::fit(raw, 16, smooth));
        }
        icons::program_icon(self.icon_name.as_deref(), 16, smooth)
    }
}

/// What a tray click means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayClick {
    Activate,
    SecondaryActivate,
    ContextMenu,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    /// No bus (yet).
    None,
    /// Connected, still finding out who watches.
    Settling,
    /// We own the watcher name; items register with us.
    Watcher,
    /// Someone else watches; we registered as a host.
    Host,
}

enum Pending {
    Hello,
    NameHasOwner,
    RequestWatcher,
    RequestHostName,
    RegisterHost,
    GetRegistered,
    ItemProps(String),
    FireAndForget(&'static str),
}

/// The tray host: connection, role, items. `poll` drives it from the X11
/// loop; it never blocks.
pub struct Tray {
    conn: Option<Connection>,
    role: Role,
    items: Vec<TrayItem>,
    pending: HashMap<u32, Pending>,
    host_registered: bool,
    last_try: Option<Instant>,
    /// Said once per connection state, so the log is not spammed.
    announced: bool,
}

impl Default for Tray {
    fn default() -> Tray {
        Tray::new()
    }
}

impl Tray {
    pub fn new() -> Tray {
        let mut tray = Tray {
            conn: None,
            role: Role::None,
            items: Vec::new(),
            pending: HashMap::new(),
            host_registered: false,
            last_try: None,
            announced: false,
        };
        tray.try_connect();
        tray
    }

    pub fn items(&self) -> &[TrayItem] {
        &self.items
    }

    pub fn connected(&self) -> bool {
        self.conn.as_ref().is_some_and(|c| !c.is_dead())
    }

    fn try_connect(&mut self) {
        self.last_try = Some(Instant::now());
        match Connection::connect() {
            Ok(Some(mut conn)) => {
                println!("tray: session bus connected; asking who watches StatusNotifier items");
                self.role = Role::Settling;
                match conn.call(DBUS, DBUS_PATH, DBUS, "Hello", "", &[]) {
                    Ok(serial) => {
                        self.pending.insert(serial, Pending::Hello);
                    }
                    Err(e) => println!("tray: Hello failed: {e}"),
                }
                self.conn = Some(conn);
            }
            Ok(None) => {
                if !self.announced {
                    println!("tray: no session bus address; demo tray stands until one appears");
                    self.announced = true;
                }
            }
            Err(e) => {
                if !self.announced {
                    println!("tray: {e}; demo tray stands");
                    self.announced = true;
                }
            }
        }
    }

    /// Drives the connection: reads messages, answers watcher calls,
    /// refreshes items. Returns whether the visible tray changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if self.conn.as_ref().is_none_or(|c| c.is_dead()) {
            if !self.items.is_empty() {
                self.items.clear();
                changed = true;
            }
            self.conn = None;
            self.role = Role::None;
            self.pending.clear();
            // A bus may appear later (the bar can start before the session).
            if self.last_try.is_none_or(|t| t.elapsed() >= Duration::from_secs(5)) {
                self.try_connect();
            }
            return changed;
        }
        let messages = self.conn.as_mut().unwrap().poll();
        for message in messages {
            changed |= self.handle(message);
        }
        changed
    }

    fn call(&mut self, pending: Pending, dest: &str, path: &str, iface: &str, member: &str, sig: &str, body: &[Value]) {
        if let Some(conn) = &mut self.conn {
            match conn.call(dest, path, iface, member, sig, body) {
                Ok(serial) => {
                    self.pending.insert(serial, pending);
                }
                Err(e) => println!("tray: call {member} to {dest} failed: {e}"),
            }
        }
    }

    fn add_match(&mut self, rule: &str) {
        self.call(Pending::FireAndForget("AddMatch"), DBUS, DBUS_PATH, DBUS, "AddMatch", "s", &[Value::Str(rule.into())]);
    }

    fn watch_signals(&mut self) {
        self.add_match("type='signal',interface='org.freedesktop.DBus',member='NameOwnerChanged'");
        self.add_match(&format!("type='signal',interface='{WATCHER}'"));
        self.add_match(&format!("type='signal',interface='{ITEM_IFACE}'"));
    }

    /// Starts tracking an item (idempotent) and reads its properties.
    fn track(&mut self, bus: &str, path: &str) -> bool {
        if self.items.iter().any(|i| i.bus == bus && i.path == path) {
            self.refresh(bus, path);
            return false;
        }
        println!("tray: item registered: {bus}{path}");
        self.items.push(TrayItem::new(bus.to_string(), path.to_string()));
        self.refresh(bus, path);
        true
    }

    fn refresh(&mut self, bus: &str, path: &str) {
        let key = format!("{bus}{path}");
        self.call(
            Pending::ItemProps(key),
            bus,
            path,
            PROPS_IFACE,
            "GetAll",
            "s",
            &[Value::Str(ITEM_IFACE.into())],
        );
    }

    fn untrack(&mut self, bus: &str, path: Option<&str>) -> bool {
        let before = self.items.len();
        self.items.retain(|i| !(i.bus == bus && path.is_none_or(|p| i.path == p)));
        if self.items.len() != before {
            println!("tray: item gone: {bus}{}", path.unwrap_or(""));
            true
        } else {
            false
        }
    }

    fn handle(&mut self, message: Message) -> bool {
        match message.kind {
            MSG_RETURN | MSG_ERROR => self.handle_reply(message),
            MSG_SIGNAL => self.handle_signal(message),
            MSG_CALL => self.handle_call(message),
            _ => false,
        }
    }

    fn handle_reply(&mut self, message: Message) -> bool {
        let Some(serial) = message.reply_serial else { return false };
        let Some(pending) = self.pending.remove(&serial) else { return false };
        if message.kind == MSG_ERROR {
            let name = message.error_name.as_deref().unwrap_or("?");
            let text = message.body.first().and_then(|v| v.as_str()).unwrap_or("");
            match pending {
                Pending::FireAndForget(what) => {
                    if what != "AddMatch" {
                        println!("tray: {what} failed: {name} {text}");
                    }
                }
                Pending::ItemProps(key) => {
                    println!("tray: reading {key} failed: {name} {text}");
                    // An item that will not answer its properties is not
                    // shown with a guessed picture; drop it.
                    let (bus, path) = split_key(&key);
                    return self.untrack(&bus, Some(&path));
                }
                _ => println!("tray: a bus call failed: {name} {text}"),
            }
            return false;
        }
        match pending {
            Pending::Hello => {
                if let Some(name) = message.body.first().and_then(|v| v.as_str()) {
                    if let Some(conn) = &mut self.conn {
                        conn.unique_name = Some(name.to_string());
                    }
                    println!("tray: on the session bus as {name}");
                }
                self.watch_signals();
                self.call(
                    Pending::NameHasOwner,
                    DBUS,
                    DBUS_PATH,
                    DBUS,
                    "NameHasOwner",
                    "s",
                    &[Value::Str(WATCHER.into())],
                );
                false
            }
            Pending::NameHasOwner => {
                let owned = message.body.first().and_then(|v| v.as_bool()).unwrap_or(false);
                if owned {
                    println!("tray: a StatusNotifierWatcher already runs; registering as host");
                    let host = format!("org.kde.StatusNotifierHost-{}-1", std::process::id());
                    self.call(Pending::RequestHostName, DBUS, DBUS_PATH, DBUS, "RequestName", "su", &[Value::Str(host), Value::UInt32(4)]);
                } else {
                    println!("tray: no StatusNotifierWatcher; the bar takes the watcher role");
                    self.call(
                        Pending::RequestWatcher,
                        DBUS,
                        DBUS_PATH,
                        DBUS,
                        "RequestName",
                        "su",
                        &[Value::Str(WATCHER.into()), Value::UInt32(4)],
                    );
                }
                false
            }
            Pending::RequestWatcher => {
                // 1 = primary owner, 2 = queued, 3 = exists, 4 = already owner.
                let code = message.body.first().and_then(|v| v.as_u32()).unwrap_or(0);
                if code == 1 || code == 4 {
                    self.role = Role::Watcher;
                    self.host_registered = true;
                    println!("tray: watcher role taken ({WATCHER}); items register with the bar");
                } else {
                    // Someone took it between the check and the request:
                    // fall back to host.
                    println!("tray: watcher name was taken meanwhile (code {code}); registering as host");
                    let host = format!("org.kde.StatusNotifierHost-{}-1", std::process::id());
                    self.call(Pending::RequestHostName, DBUS, DBUS_PATH, DBUS, "RequestName", "su", &[Value::Str(host), Value::UInt32(4)]);
                }
                false
            }
            Pending::RequestHostName => {
                let host = format!("org.kde.StatusNotifierHost-{}-1", std::process::id());
                self.role = Role::Host;
                self.call(
                    Pending::RegisterHost,
                    WATCHER,
                    WATCHER_PATH,
                    WATCHER,
                    "RegisterStatusNotifierHost",
                    "s",
                    &[Value::Str(host)],
                );
                false
            }
            Pending::RegisterHost => {
                self.host_registered = true;
                println!("tray: registered as StatusNotifier host");
                self.call(
                    Pending::GetRegistered,
                    WATCHER,
                    WATCHER_PATH,
                    PROPS_IFACE,
                    "Get",
                    "ss",
                    &[Value::Str(WATCHER.into()), Value::Str("RegisteredStatusNotifierItems".into())],
                );
                false
            }
            Pending::GetRegistered => {
                let mut changed = false;
                if let Some(Value::Variant(inner)) = message.body.first() {
                    if let Value::Array(entries) = &**inner {
                        for entry in entries {
                            if let Some(text) = entry.as_str() {
                                let (bus, path) = split_key(text);
                                changed |= self.track(&bus, &path);
                            }
                        }
                    }
                }
                changed
            }
            Pending::ItemProps(key) => {
                let props = message.dict();
                let Some(item) = self.items.iter_mut().find(|i| i.key() == key) else { return false };
                let before = format!("{:?}", (item.title.clone(), item.status.clone(), item.icon_name.clone()));
                if let Some(v) = props.get("Title").and_then(|v| v.as_str()) {
                    item.title = v.to_string();
                }
                if let Some(v) = props.get("Status").and_then(|v| v.as_str()) {
                    item.status = v.to_string();
                }
                item.icon_name = props.get("IconName").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(str::to_string);
                item.attention_icon_name =
                    props.get("AttentionIconName").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(str::to_string);
                item.icon_pixmap = props.get("IconPixmap").and_then(best_pixmap);
                item.attention_pixmap = props.get("AttentionIconPixmap").and_then(best_pixmap);
                item.item_is_menu = props.get("ItemIsMenu").and_then(|v| v.as_bool()).unwrap_or(false);
                if let Some(Value::Struct(fields)) = props.get("ToolTip") {
                    let title = fields.get(2).and_then(|v| v.as_str()).unwrap_or("");
                    let text = fields.get(3).and_then(|v| v.as_str()).unwrap_or("");
                    item.tooltip = if text.is_empty() { title.to_string() } else { format!("{title}: {text}") };
                }
                let after = format!("{:?}", (item.title.clone(), item.status.clone(), item.icon_name.clone()));
                println!(
                    "tray: item {key} is {:?} ({}, icon {}, tooltip {:?})",
                    item.title,
                    item.status,
                    item.icon_name.as_deref().unwrap_or(if item.icon_pixmap.is_some() { "pixmap" } else { "none" }),
                    item.tooltip
                );
                before != after || true // first read always paints
            }
            Pending::FireAndForget(_) => false,
        }
    }

    fn handle_signal(&mut self, message: Message) -> bool {
        let interface = message.interface.as_deref().unwrap_or("");
        let member = message.member.as_deref().unwrap_or("");
        match (interface, member) {
            ("org.freedesktop.DBus", "NameOwnerChanged") => {
                let name = message.body.first().and_then(|v| v.as_str()).unwrap_or("");
                let new_owner = message.body.get(2).and_then(|v| v.as_str()).unwrap_or("");
                if !new_owner.is_empty() {
                    return false;
                }
                if name == WATCHER && self.role == Role::Host {
                    println!("tray: the watcher left; the bar takes the watcher role");
                    self.role = Role::Settling;
                    self.call(
                        Pending::RequestWatcher,
                        DBUS,
                        DBUS_PATH,
                        DBUS,
                        "RequestName",
                        "su",
                        &[Value::Str(WATCHER.into()), Value::UInt32(4)],
                    );
                    return false;
                }
                self.untrack(name, None)
            }
            (WATCHER, "StatusNotifierItemRegistered") => {
                if self.role != Role::Host {
                    return false; // our own signal, echoed back
                }
                let Some(text) = message.body.first().and_then(|v| v.as_str()) else { return false };
                let (bus, path) = split_key(text);
                self.track(&bus, &path)
            }
            (WATCHER, "StatusNotifierItemUnregistered") => {
                if self.role != Role::Host {
                    return false;
                }
                let Some(text) = message.body.first().and_then(|v| v.as_str()) else { return false };
                let (bus, path) = split_key(text);
                self.untrack(&bus, Some(&path))
            }
            (ITEM_IFACE, "NewIcon" | "NewAttentionIcon" | "NewStatus" | "NewTitle" | "NewToolTip") => {
                let (Some(sender), Some(path)) = (&message.sender, &message.path) else { return false };
                if self.items.iter().any(|i| &i.bus == sender && &i.path == path) {
                    println!("tray: {member} from {sender}{path}; refreshing");
                    self.refresh(sender, path);
                }
                false // the property reply paints
            }
            _ => false,
        }
    }

    /// Incoming calls: the watcher interface when we own it, plus the
    /// properties/introspection every object owes.
    fn handle_call(&mut self, message: Message) -> bool {
        let interface = message.interface.clone().unwrap_or_default();
        let member = message.member.clone().unwrap_or_default();
        let path = message.path.clone().unwrap_or_default();
        let mut changed = false;
        let reply = |tray: &mut Tray, sig: &str, body: &[Value]| {
            if let Some(conn) = &mut tray.conn {
                if let Err(e) = conn.reply(&message, sig, body) {
                    println!("tray: reply failed: {e}");
                }
            }
        };
        match (interface.as_str(), member.as_str()) {
            (WATCHER, "RegisterStatusNotifierItem") if self.role == Role::Watcher => {
                let service = message.body.first().and_then(|v| v.as_str()).unwrap_or("").to_string();
                let sender = message.sender.clone().unwrap_or_default();
                // The argument is a bus name, or an object path on the
                // sender's connection (the ayatana spelling).
                let (bus, item_path) = if service.starts_with('/') {
                    (sender, service)
                } else if service.is_empty() {
                    (sender, ITEM_PATH.to_string())
                } else {
                    split_key(&service)
                };
                changed = self.track(&bus, &item_path);
                reply(self, "", &[]);
                if let Some(conn) = &mut self.conn {
                    let _ = conn.signal(
                        WATCHER_PATH,
                        WATCHER,
                        "StatusNotifierItemRegistered",
                        "s",
                        &[Value::Str(format!("{bus}{item_path}"))],
                    );
                }
            }
            (WATCHER, "RegisterStatusNotifierHost") if self.role == Role::Watcher => {
                let host = message.body.first().and_then(|v| v.as_str()).unwrap_or("");
                println!("tray: another host registered: {host}");
                self.host_registered = true;
                reply(self, "", &[]);
                if let Some(conn) = &mut self.conn {
                    let _ = conn.signal(WATCHER_PATH, WATCHER, "StatusNotifierHostRegistered", "", &[]);
                }
            }
            (PROPS_IFACE, "Get") if path == WATCHER_PATH && self.role == Role::Watcher => {
                let property = message.body.get(1).and_then(|v| v.as_str()).unwrap_or("");
                match self.watcher_property(property) {
                    Some(value) => reply(self, "v", &[Value::Variant(Box::new(value))]),
                    None => self.reply_error(&message, "org.freedesktop.DBus.Error.InvalidArgs", "no such property"),
                }
            }
            (PROPS_IFACE, "GetAll") if path == WATCHER_PATH && self.role == Role::Watcher => {
                let entries = ["RegisteredStatusNotifierItems", "IsStatusNotifierHostRegistered", "ProtocolVersion"]
                    .iter()
                    .filter_map(|name| {
                        self.watcher_property(name).map(|value| {
                            Value::DictEntry(
                                Box::new(Value::Str(name.to_string())),
                                Box::new(variant_of(value)),
                            )
                        })
                    })
                    .collect();
                reply(self, "a{sv}", &[Value::Array(entries)]);
            }
            ("org.freedesktop.DBus.Introspectable", "Introspect") => {
                reply(self, "s", &[Value::Str(WATCHER_XML.into())]);
            }
            ("org.freedesktop.DBus.Peer", "Ping") => reply(self, "", &[]),
            _ => {
                self.reply_error(
                    &message,
                    "org.freedesktop.DBus.Error.UnknownMethod",
                    &format!("{interface}.{member} is not served here"),
                );
            }
        }
        changed
    }

    fn reply_error(&mut self, call: &Message, name: &str, text: &str) {
        if let Some(conn) = &mut self.conn {
            let _ = conn.reply_error(call, name, text);
        }
    }

    fn watcher_property(&self, name: &str) -> Option<Value> {
        match name {
            "RegisteredStatusNotifierItems" => {
                Some(Value::Array(self.items.iter().map(|i| Value::Str(i.key())).collect()))
            }
            "IsStatusNotifierHostRegistered" => Some(Value::Bool(self.host_registered)),
            "ProtocolVersion" => Some(Value::Int32(0)),
            _ => None,
        }
    }

    /// Sends a click to item `at` (an index into `items`), at screen
    /// coordinates (x, y), as the protocol asks.
    pub fn click(&mut self, at: usize, click: TrayClick, x: i32, y: i32) {
        let Some(item) = self.items.get(at).cloned() else { return };
        // An item that is only a menu opens its menu on the primary click.
        let member = match click {
            TrayClick::Activate if item.item_is_menu => "ContextMenu",
            TrayClick::Activate => "Activate",
            TrayClick::SecondaryActivate => "SecondaryActivate",
            TrayClick::ContextMenu => "ContextMenu",
        };
        println!("tray: {member}({x}, {y}) -> {:?} ({})", item.title, item.key());
        self.call(
            Pending::FireAndForget("tray click"),
            &item.bus,
            &item.path,
            ITEM_IFACE,
            member,
            "ii",
            &[Value::Int32(x), Value::Int32(y)],
        );
    }
}

/// A variant stating its signature when the value cannot (empty arrays).
fn variant_of(value: Value) -> Value {
    match &value {
        Value::Array(items) if items.is_empty() => Value::TypedVariant("as".into(), Box::new(value)),
        _ => Value::Variant(Box::new(value)),
    }
}

/// Splits a registered-item string (`:1.42/StatusNotifierItem` or a plain
/// bus name) into (bus, path).
fn split_key(text: &str) -> (String, String) {
    match text.find('/') {
        Some(at) if at > 0 => (text[..at].to_string(), text[at..].to_string()),
        _ => (text.to_string(), ITEM_PATH.to_string()),
    }
}

/// The best picture from an `IconPixmap` value (`a(iiay)`, ARGB in network
/// byte order): the smallest at least 16px, else the largest offered.
fn best_pixmap(value: &Value) -> Option<Icon> {
    let Value::Array(entries) = value else { return None };
    let mut best: Option<(i32, Icon)> = None;
    for entry in entries {
        let Value::Struct(fields) = entry else { continue };
        let (Some(w), Some(h)) = (fields.first().and_then(|v| v.as_i32()), fields.get(1).and_then(|v| v.as_i32())) else {
            continue;
        };
        let Some(Value::Array(bytes)) = fields.get(2) else { continue };
        if w <= 0 || h <= 0 || w > 512 || h > 512 || bytes.len() < (w * h * 4) as usize {
            continue;
        }
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for px in bytes.chunks_exact(4) {
            let (Value::Byte(a), Value::Byte(r), Value::Byte(g), Value::Byte(b)) = (&px[0], &px[1], &px[2], &px[3]) else {
                return None;
            };
            pixels.push((u32::from(*a) << 24) | (u32::from(*r) << 16) | (u32::from(*g) << 8) | u32::from(*b));
        }
        let icon = Icon { width: w, height: h, pixels };
        let better = match &best {
            None => true,
            Some((best_w, _)) => {
                (w >= 16 && (*best_w < 16 || w < *best_w)) || (w < 16 && *best_w < 16 && w > *best_w)
            }
        };
        if better {
            best = Some((w, icon));
        }
    }
    best.map(|(_, icon)| icon)
}

/// Puts the real tray items on `bar` in place of the demo pictures, per
/// era: Passive items and overflow past the cap hide behind the XP/7 arrow
/// (opened out when `expanded`), classic/Vista simply cap. Returns the
/// indices into `items` now visible, left to right, for click routing.
/// With no items at all the bar keeps its demo tray and this returns empty.
pub fn apply(bar: &mut Bar, look: Look, items: &[TrayItem], expanded: bool, attention_phase: bool) -> Vec<usize> {
    if items.is_empty() {
        return Vec::new();
    }
    let smooth = look.style != BarStyle::Classic;
    let cap = if expanded { TRAY_HARD_CAP } else { TRAY_CAP };
    let mut visible: Vec<usize> = Vec::new();
    let mut hidden = 0usize;
    for (i, item) in items.iter().enumerate() {
        let passive_hidden = item.status == "Passive" && !expanded;
        if passive_hidden || visible.len() >= cap {
            hidden += 1;
            continue;
        }
        visible.push(i);
    }
    bar.tray = visible.iter().map(|&i| items[i].icon16(smooth, attention_phase)).collect();
    bar.tray_number = None;
    match look.style {
        BarStyle::Classic => {}
        BarStyle::Xp => {
            bar.xp_arrow = if hidden > 0 || expanded { Some(expanded) } else { None };
        }
        BarStyle::Vista => {
            bar.system_icons = 0;
            bar.xp_arrow = if hidden > 0 || expanded { Some(expanded) } else { None };
        }
        BarStyle::Seven => {
            bar.tray_all_shown = hidden == 0 && !expanded;
        }
        BarStyle::Win31 => unreachable!("Windows 3.1 has no taskbar; it is not in LOOKS"),
    }
    visible
}

const WATCHER_XML: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node>
  <interface name="org.kde.StatusNotifierWatcher">
    <method name="RegisterStatusNotifierItem"><arg name="service" type="s" direction="in"/></method>
    <method name="RegisterStatusNotifierHost"><arg name="service" type="s" direction="in"/></method>
    <property name="RegisteredStatusNotifierItems" type="as" access="read"/>
    <property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
    <property name="ProtocolVersion" type="i" access="read"/>
    <signal name="StatusNotifierItemRegistered"><arg name="service" type="s"/></signal>
    <signal name="StatusNotifierItemUnregistered"><arg name="service" type="s"/></signal>
    <signal name="StatusNotifierHostRegistered"/>
  </interface>
</node>"#;

/// The selftest's fake StatusNotifier item (also usable by hand): registers
/// with the watcher, serves its properties, and appends every click it
/// receives to `log`. With `own_watcher` it also owns the watcher name and
/// serves registrations, so the bar's host role can be proven against it.
/// Runs until killed.
pub fn fake_item(log: &std::path::Path, own_watcher: bool) -> Result<(), String> {
    let mut conn = Connection::connect()?.ok_or("fake tray item: no session bus address")?;
    let note = |text: &str| {
        println!("fake tray item: {text}");
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
            use std::io::Write;
            let _ = writeln!(file, "{text}");
        }
    };
    let hello_serial = conn.call(DBUS, DBUS_PATH, DBUS, "Hello", "", &[])?;
    let mut register_serial: Option<u32> = None;
    let mut registered = false;
    let mut registered_items: Vec<String> = Vec::new();
    let mut host_registered = false;
    let mut last_register_try = Instant::now() - Duration::from_secs(1);
    note("started");
    loop {
        for message in conn.poll() {
            match message.kind {
                MSG_RETURN if message.reply_serial == Some(hello_serial) => {
                    if let Some(name) = message.body.first().and_then(|v| v.as_str()) {
                        conn.unique_name = Some(name.to_string());
                        note(&format!("on the bus as {name}"));
                    }
                    // Own a well-known name, and the watcher name when asked.
                    conn.call(
                        DBUS,
                        DBUS_PATH,
                        DBUS,
                        "RequestName",
                        "su",
                        &[Value::Str("org.bevel.TestTrayItem".into()), Value::UInt32(4)],
                    )?;
                    if own_watcher {
                        conn.call(
                            DBUS,
                            DBUS_PATH,
                            DBUS,
                            "RequestName",
                            "su",
                            &[Value::Str(WATCHER.into()), Value::UInt32(4)],
                        )?;
                    }
                }
                MSG_CALL => {
                    let interface = message.interface.as_deref().unwrap_or("");
                    let member = message.member.as_deref().unwrap_or("");
                    match (interface, member) {
                        (PROPS_IFACE, "GetAll") if message.path.as_deref() != Some(WATCHER_PATH) => {
                            let entries = fake_properties()
                                .into_iter()
                                .map(|(k, v)| {
                                    Value::DictEntry(Box::new(Value::Str(k.into())), Box::new(variant_of(v)))
                                })
                                .collect();
                            let _ = conn.reply(&message, "a{sv}", &[Value::Array(entries)]);
                        }
                        (PROPS_IFACE, "Get") if message.path.as_deref() != Some(WATCHER_PATH) => {
                            let property = message.body.get(1).and_then(|v| v.as_str()).unwrap_or("");
                            match fake_properties().into_iter().find(|(k, _)| *k == property) {
                                Some((_, value)) => {
                                    let _ = conn.reply(&message, "v", &[variant_of(value)]);
                                }
                                None => {
                                    let _ = conn.reply_error(&message, "org.freedesktop.DBus.Error.InvalidArgs", "no such property");
                                }
                            }
                        }
                        (ITEM_IFACE, "Activate" | "SecondaryActivate" | "ContextMenu") => {
                            let x = message.body.first().and_then(|v| v.as_i32()).unwrap_or(0);
                            let y = message.body.get(1).and_then(|v| v.as_i32()).unwrap_or(0);
                            note(&format!("{member} {x} {y}"));
                            let _ = conn.reply(&message, "", &[]);
                        }
                        (WATCHER, "RegisterStatusNotifierItem") if own_watcher => {
                            let service = message.body.first().and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let sender = message.sender.clone().unwrap_or_default();
                            let key = if service.starts_with('/') { format!("{sender}{service}") } else { service };
                            note(&format!("watcher: item registered {key}"));
                            if !registered_items.contains(&key) {
                                registered_items.push(key.clone());
                            }
                            let _ = conn.reply(&message, "", &[]);
                            let _ = conn.signal(WATCHER_PATH, WATCHER, "StatusNotifierItemRegistered", "s", &[Value::Str(key)]);
                        }
                        (WATCHER, "RegisterStatusNotifierHost") if own_watcher => {
                            let host = message.body.first().and_then(|v| v.as_str()).unwrap_or("");
                            note(&format!("watcher: host registered {host}"));
                            host_registered = true;
                            let _ = conn.reply(&message, "", &[]);
                            let _ = conn.signal(WATCHER_PATH, WATCHER, "StatusNotifierHostRegistered", "", &[]);
                        }
                        (PROPS_IFACE, "Get") if own_watcher && message.path.as_deref() == Some(WATCHER_PATH) => {
                            let property = message.body.get(1).and_then(|v| v.as_str()).unwrap_or("");
                            let value = match property {
                                "RegisteredStatusNotifierItems" => {
                                    Some(Value::Array(registered_items.iter().cloned().map(Value::Str).collect()))
                                }
                                "IsStatusNotifierHostRegistered" => Some(Value::Bool(host_registered)),
                                "ProtocolVersion" => Some(Value::Int32(0)),
                                _ => None,
                            };
                            match value {
                                Some(value) => {
                                    let _ = conn.reply(&message, "v", &[variant_of(value)]);
                                }
                                None => {
                                    let _ = conn.reply_error(&message, "org.freedesktop.DBus.Error.InvalidArgs", "no such property");
                                }
                            }
                        }
                        (PROPS_IFACE, "GetAll") if own_watcher && message.path.as_deref() == Some(WATCHER_PATH) => {
                            let entries = vec![
                                ("RegisteredStatusNotifierItems", Value::Array(registered_items.iter().cloned().map(Value::Str).collect())),
                                ("IsStatusNotifierHostRegistered", Value::Bool(host_registered)),
                                ("ProtocolVersion", Value::Int32(0)),
                            ]
                            .into_iter()
                            .map(|(k, v)| Value::DictEntry(Box::new(Value::Str(k.into())), Box::new(variant_of(v))))
                            .collect();
                            let _ = conn.reply(&message, "a{sv}", &[Value::Array(entries)]);
                        }
                        ("org.freedesktop.DBus.Peer", "Ping") => {
                            let _ = conn.reply(&message, "", &[]);
                        }
                        _ => {
                            let _ = conn.reply_error(
                                &message,
                                "org.freedesktop.DBus.Error.UnknownMethod",
                                &format!("{interface}.{member} is not served here"),
                            );
                        }
                    }
                }
                MSG_RETURN => {
                    if message.reply_serial == register_serial {
                        note("watcher answered the registration");
                    }
                }
                MSG_ERROR => {
                    let name = message.error_name.as_deref().unwrap_or("?");
                    note(&format!("a call failed: {name} (watcher may not be up yet; retrying)"));
                    registered = false;
                }
                _ => {}
            }
        }
        // Register (and keep retrying until the watcher answers): the bar
        // may start after us, or take the watcher role a moment later.
        if !registered && conn.unique_name.is_some() && last_register_try.elapsed() >= Duration::from_millis(500) {
            last_register_try = Instant::now();
            match conn.call(
                WATCHER,
                WATCHER_PATH,
                WATCHER,
                "RegisterStatusNotifierItem",
                "s",
                &[Value::Str("org.bevel.TestTrayItem".into())],
            ) {
                Ok(s) => {
                    register_serial = Some(s);
                    registered = true; // optimistic; an error reply unsets it
                    note("registered with the watcher (or asked to)");
                    let _ = conn.signal(ITEM_PATH, ITEM_IFACE, "NewIcon", "", &[]);
                }
                Err(e) => note(&format!("register failed: {e}")),
            }
        }
        if conn.is_dead() {
            return Err("fake tray item: the session bus closed".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The fake item's properties: a magenta/cyan 22×22 pixmap no era would
/// draw, so its presence on the bar is unmistakable in a screenshot.
fn fake_properties() -> Vec<(&'static str, Value)> {
    let (w, h) = (22i32, 22i32);
    let mut bytes = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let border = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            let (a, r, g, b) = if border { (255, 255, 0, 255) } else { (255, 0, 220, 220) };
            bytes.extend([Value::Byte(a), Value::Byte(r), Value::Byte(g), Value::Byte(b)]);
        }
    }
    vec![
        ("Category", Value::Str("ApplicationStatus".into())),
        ("Id", Value::Str("bevel-test-tray".into())),
        ("Title", Value::Str("Bevel Test Tray".into())),
        ("Status", Value::Str("Active".into())),
        ("IconName", Value::Str(String::new())),
        (
            "IconPixmap",
            Value::Array(vec![Value::Struct(vec![Value::Int32(w), Value::Int32(h), Value::Array(bytes)])]),
        ),
        ("ItemIsMenu", Value::Bool(false)),
        (
            "ToolTip",
            Value::Struct(vec![
                Value::Str(String::new()),
                Value::Array(vec![]),
                Value::Str("Bevel Test Tray".into()),
                Value::Str("the selftest's fake item".into()),
            ]),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(status: &str) -> TrayItem {
        let mut item = TrayItem::new(":1.1".into(), ITEM_PATH.into());
        item.status = status.into();
        item.icon_pixmap = Some(Icon { width: 16, height: 16, pixels: vec![0xFF00_FF00; 256] });
        item
    }

    #[test]
    fn split_key_reads_registered_strings() {
        assert_eq!(split_key(":1.42/StatusNotifierItem"), (":1.42".into(), "/StatusNotifierItem".into()));
        assert_eq!(split_key("org.example.App"), ("org.example.App".into(), "/StatusNotifierItem".into()));
    }

    #[test]
    fn pixmap_picks_the_smallest_big_enough() {
        let entry = |size: i32| {
            Value::Struct(vec![
                Value::Int32(size),
                Value::Int32(size),
                Value::Array(vec![Value::Byte(255); (size * size * 4) as usize]),
            ])
        };
        let icon = best_pixmap(&Value::Array(vec![entry(48), entry(22), entry(16)])).unwrap();
        assert_eq!(icon.width, 16);
        let icon = best_pixmap(&Value::Array(vec![entry(48), entry(22)])).unwrap();
        assert_eq!(icon.width, 22);
        assert!(best_pixmap(&Value::Array(vec![])).is_none());
    }

    // The XP arrow rule; the Frutivia-only build carries no XP look.
    #[cfg(feature = "generic")]
    #[test]
    fn apply_hides_passive_and_overflow_behind_the_arrow() {
        let look = crate::LOOKS[3]; // XP
        let mut items: Vec<TrayItem> = (0..10).map(|_| item("Active")).collect();
        items.push(item("Passive"));
        let mut bar = Bar::default();
        let visible = apply(&mut bar, look, &items, false, false);
        assert_eq!(visible.len(), TRAY_CAP);
        assert_eq!(bar.xp_arrow, Some(false));
        let visible = apply(&mut bar, look, &items, true, false);
        assert_eq!(visible.len(), 11);
        assert_eq!(bar.xp_arrow, Some(true));
        // No items: the demo tray is the caller's, untouched.
        let mut bar = Bar { tray: vec![None, None], ..Bar::default() };
        assert!(apply(&mut bar, look, &[], false, false).is_empty());
        assert_eq!(bar.tray.len(), 2);
    }
}
