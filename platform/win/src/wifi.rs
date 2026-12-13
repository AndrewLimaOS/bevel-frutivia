//! The Wi-Fi networks in range, for Windows 7's network flyout (its list under the connected
//! networks): the Native Wi-Fi API (wlanapi), a handle opened and closed by each call.
//!
//! Windows 11 counts the network list and a scan as location use (Microsoft's "Changes to API
//! behavior for Wi-Fi access and location"; `status::read_signal` avoids them for that reason):
//! these are asked only when the person opens the flyout or presses its refresh button, and an
//! answer of "access denied" (location turned off for desktop apps) gives an empty list, logged,
//! which the flyout explains, offering Windows' own list.
//!
//! A network without a profile gets one made here (`profile_xml`, from what the adapter heard of
//! its security, as Windows 7's "Connect to a Network" made one: named after the network, here for
//! the current user only, "Connect automatically" as its connection mode), removed again when the
//! connection fails or is cancelled (`Progress`).
//! A key passes through to Windows and is never saved, logged nor kept by Bevel95: it goes only
//! into that XML, handed to Windows (which encrypts it in the profile), and the XML and its UTF-16
//! copy are wiped from memory as soon as Windows has them (`connect_new`).

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::NetworkManagement::WiFi::{
    DOT11_SSID, WLAN_AVAILABLE_NETWORK, WLAN_CONNECTION_ATTRIBUTES, WLAN_RADIO_STATE, WlanDeleteProfile, WlanQueryInterface, WlanSetProfile,
    dot11_radio_state_off, wlan_interface_state_authenticating, wlan_interface_state_associating, wlan_interface_state_connected,
    wlan_interface_state_disconnected, wlan_interface_state_discovering, wlan_intf_opcode_current_connection,
    wlan_intf_opcode_interface_state, wlan_intf_opcode_radio_state, WLAN_AVAILABLE_NETWORK_CONNECTED, WLAN_AVAILABLE_NETWORK_HAS_PROFILE, WLAN_AVAILABLE_NETWORK_LIST,
    WLAN_CONNECTION_PARAMETERS, WLAN_INTERFACE_INFO, WLAN_PROFILE_USER, WLAN_INTERFACE_INFO_LIST, WlanCloseHandle, WlanConnect, WlanDisconnect,
    WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList, WlanOpenHandle, WlanScan, dot11_BSS_type_any,
    wlan_connection_mode_profile, wlan_interface_state_not_ready, L2_NOTIFICATION_DATA, WLAN_NOTIFICATION_SOURCE_ACM,
    WlanRegisterNotification, wlan_notification_acm_scan_complete, wlan_notification_acm_scan_fail,
};
use windows_sys::core::GUID;

use crate::log::log;

/// A Wi-Fi network in range, one per name.
#[derive(Clone)]
pub struct Available {
    pub ssid: String,
    /// The WLAN API's signal quality, 0 to 100.
    pub signal: u8,
    pub secured: bool,
    pub connected: bool,
    pub has_profile: bool,
    /// The saved profile's name (empty without one).
    pub profile: String,
    /// The adapter that sees it.
    pub interface: GUID,
    /// Its name's bytes as heard (the profile's hex), and its security as the adapter heard it
    /// (DOT11_AUTH_ALGORITHM, DOT11_CIPHER_ALGORITHM).
    pub raw: Vec<u8>,
    pub auth: i32,
    pub cipher: i32,
}

/// The profile's security for a network heard with `auth` and `cipher`: its authentication, its
/// encryption, and the key's type (`None`: no key asked). `None`: one this profile cannot make
/// (802.1X networks: Windows' own list asks for them).
pub fn security(auth: i32, cipher: i32) -> Option<(&'static str, &'static str, Option<&'static str>)> {
    // WEP-40, WEP-104, the group cipher and WEP of any length (DOT11_CIPHER_ALGO_WEP, 0x101).
    let wep = matches!(cipher, 1 | 5 | 0x100 | 0x101);
    let aes = if cipher == 2 { "TKIP" } else { "AES" };
    Some(match auth {
        1 if wep => ("open", "WEP", Some("networkKey")),
        1 => ("open", "none", None),
        2 => ("shared", "WEP", Some("networkKey")),
        4 => ("WPAPSK", aes, Some("passPhrase")),
        7 => ("WPA2PSK", aes, Some("passPhrase")),
        9 => ("WPA3SAE", "AES", Some("passPhrase")),
        10 => ("OWE", "AES", None),
        _ => return None,
    })
}

/// For a network whose key is a passphrase (WPA, WPA2, WPA3 personal), whether a 64-hexadecimal-
/// digit key is allowed too (`Some(true)`: not for WPA3); `None` for any other (WEP's key, an open
/// network, one this profile cannot make). The key dialog checks the key typed by it
/// (`key_dialog::passphrase_key_type`).
pub fn passphrase_rule(n: &Available) -> Option<bool> {
    matches!(security(n.auth, n.cipher), Some((_, _, Some("passPhrase")))).then_some(n.auth != 9)
}

/// `text` safe inside an XML element.
fn xml_escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// The WLAN profile (WLANProfile v1) for network `n` with `key`, connecting by itself when in
/// range with `auto`; `None` for a security it cannot make (`security`). The key is escaped
/// straight into the answer, whose room is reserved first: no other copy of it is ever made, so
/// wiping the answer (`wipe`) leaves none behind.
pub fn profile_xml(n: &Available, key: &str, auto: bool) -> Option<String> {
    let (auth, cipher, key_type) = security(n.auth, n.cipher)?;
    // A passphrase network's key: exactly 64 hexadecimal digits is the key itself (networkKey), 8
    // to 63 characters a passphrase; anything else is refused (the dialog has said so already).
    let key_type = match (key_type, passphrase_rule(n)) {
        (Some(_), Some(hex)) => Some(bevel_core::seven::key_dialog::passphrase_key_type(key, hex)?),
        (t, _) => t,
    };
    let name = xml_escaped(&n.ssid);
    let hex: String = n.raw.iter().map(|b| format!("{b:02X}")).collect();
    let mode = if auto { "auto" } else { "manual" };
    let head = format!(
        "<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{name}</name>\
         <SSIDConfig><SSID><hex>{hex}</hex><name>{name}</name></SSID></SSIDConfig><connectionType>ESS</connectionType>\
         <connectionMode>{mode}</connectionMode><MSM><security><authEncryption><authentication>{auth}</authentication>\
         <encryption>{cipher}</encryption><useOneX>false</useOneX></authEncryption>"
    );
    let (open, close) = match key_type {
        Some(t) => (format!("<sharedKey><keyType>{t}</keyType><protected>false</protected><keyMaterial>"), "</keyMaterial></sharedKey>"),
        None => (String::new(), ""),
    };
    let tail = "</security></MSM></WLANProfile>";
    // An escaped character is at most 6 bytes (&quot;): the key never makes the answer grow.
    let mut xml = String::with_capacity(head.len() + open.len() + 6 * key.len() + close.len() + tail.len());
    xml.push_str(&head);
    xml.push_str(&open);
    if key_type.is_some() {
        for c in key.chars() {
            match c {
                '&' => xml.push_str("&amp;"),
                '<' => xml.push_str("&lt;"),
                '>' => xml.push_str("&gt;"),
                '"' => xml.push_str("&quot;"),
                '\'' => xml.push_str("&apos;"),
                c => xml.push(c),
            }
        }
    }
    xml.push_str(close);
    xml.push_str(tail);
    Some(xml)
}

/// Overwrites a UTF-16 copy with zeros, its spare room too (as `wipe`).
fn wipe_wide(wide: &mut Vec<u16>) {
    wide.resize(wide.capacity(), 0);
    // SAFETY: the vector's own initialised elements, seen as bytes.
    wipe(unsafe { std::slice::from_raw_parts_mut(wide.as_mut_ptr().cast::<u8>(), wide.len() * 2) });
    wide.clear();
}

/// Overwrites `bytes` with zeros in a way the compiler keeps (the memory a key passed through).
pub(crate) fn wipe(bytes: &mut [u8]) {
    for b in bytes.iter_mut() {
        // SAFETY: a valid, exclusive reference to the byte.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

/// `wipe` over words (the pixels of a line that showed a key: `secret::Secret::paint`).
pub(crate) fn wipe_words(words: &mut [u32]) {
    // SAFETY: the slice's own initialised words, seen as their bytes (u8 has no alignment need).
    wipe(unsafe { std::slice::from_raw_parts_mut(words.as_mut_ptr().cast::<u8>(), std::mem::size_of_val(words)) });
}

/// One entry per network name: the connected one, else one with a saved profile, else the
/// strongest, each kept whole with its own adapter (with two adapters, Connect and Disconnect go to
/// the one that is connected or has the profile); the connected first, then the strongest first;
/// hidden networks (no name) left out.
fn sorted(found: Vec<Available>) -> Vec<Available> {
    let rank = |n: &Available| (n.connected, n.has_profile, n.signal);
    let mut out: Vec<Available> = Vec::new();
    for n in found.into_iter().filter(|n| !n.ssid.is_empty()) {
        match out.iter_mut().find(|o| o.ssid == n.ssid) {
            Some(o) if rank(&n) > rank(o) => *o = n,
            Some(_) => {}
            None => out.push(n),
        }
    }
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then(b.signal.cmp(&a.signal)));
    out
}

/// Runs `f` with an open WLAN handle and the interfaces' list, both freed after; `None` when the
/// API refuses (logged as `what`).
fn with_interfaces<R>(what: &str, f: impl FnOnce(HANDLE, &[WLAN_INTERFACE_INFO]) -> R) -> Option<R> {
    // SAFETY: the WLAN API with valid out-pointers; the list is read within its count and freed
    // with WlanFreeMemory, the handle closed, before returning.
    unsafe {
        let (mut version, mut handle) = (0u32, null_mut());
        let e = WlanOpenHandle(2, null(), &mut version, &mut handle);
        if e != 0 {
            log(&format!("wi-fi: {what}: WlanOpenHandle error {e}"));
            return None;
        }
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
        let e = WlanEnumInterfaces(handle, null(), &mut list);
        if e != 0 || list.is_null() {
            log(&format!("wi-fi: {what}: WlanEnumInterfaces error {e}"));
            WlanCloseHandle(handle, null());
            return None;
        }
        let first = std::ptr::addr_of!((*list).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>();
        let infos = std::slice::from_raw_parts(first, (*list).dwNumberOfItems as usize);
        let result = f(handle, infos);
        WlanFreeMemory(list.cast());
        WlanCloseHandle(handle, null());
        Some(result)
    }
}

fn text(chars: &[u16]) -> String {
    let len = chars.iter().position(|&c| c == 0).unwrap_or(chars.len());
    String::from_utf16_lossy(&chars[..len])
}

/// The network list was refused in this run (logged once).
static REFUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The networks in range now (what the last scan found; no scan), and whether an adapter's list
/// was refused with "access denied" (location access turned off for desktop apps).
pub fn available() -> (Vec<Available>, bool) {
    let mut denied = false;
    let found = with_interfaces("list", |handle, infos| {
        let mut found = Vec::new();
        for i in infos.iter().filter(|i| i.isState != wlan_interface_state_not_ready) {
            let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = null_mut();
            // SAFETY: a valid handle and interface id; the list is read within its count and freed.
            unsafe {
                let e = WlanGetAvailableNetworkList(handle, &i.InterfaceGuid, 0, null(), &mut list);
                if e != 0 || list.is_null() {
                    // 5: access denied (Windows 11's location setting); said once a run.
                    denied |= e == 5;
                    if !REFUSED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        log(&format!("wi-fi: WlanGetAvailableNetworkList error {e}; the flyout lists no Wi-Fi network"));
                    }
                    continue;
                }
                let first = std::ptr::addr_of!((*list).Network).cast::<WLAN_AVAILABLE_NETWORK>();
                for n in std::slice::from_raw_parts(first, (*list).dwNumberOfItems as usize) {
                    let len = (n.dot11Ssid.uSSIDLength as usize).min(n.dot11Ssid.ucSSID.len());
                    found.push(Available {
                        ssid: String::from_utf8_lossy(&n.dot11Ssid.ucSSID[..len]).into_owned(),
                        signal: n.wlanSignalQuality.min(100) as u8,
                        secured: n.bSecurityEnabled != 0,
                        connected: n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                        has_profile: n.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0,
                        profile: text(&n.strProfileName),
                        interface: i.InterfaceGuid,
                        raw: n.dot11Ssid.ucSSID[..len].to_vec(),
                        auth: n.dot11DefaultAuthAlgorithm,
                        cipher: n.dot11DefaultCipherAlgorithm,
                    });
                }
                WlanFreeMemory(list.cast());
            }
        }
        found
    });
    (sorted(found.unwrap_or_default()), denied)
}

/// How many scans Windows has said ended (complete or failed) in this run, for `scan`'s wait.
static SCANS_ENDED: std::sync::Mutex<u64> = std::sync::Mutex::new(0);
static SCAN_ENDED: std::sync::Condvar = std::sync::Condvar::new();

/// Windows' notification callback (one of its threads): a scan's end is counted. Only statics are
/// touched, so a late call after the handle closed is harmless; nothing here can panic.
unsafe extern "system" fn scan_notified(data: *mut L2_NOTIFICATION_DATA, _: *mut std::ffi::c_void) {
    // SAFETY: Windows passes a valid notification for the call's duration (checked for null).
    let Some(d) = (unsafe { data.as_ref() }) else { return };
    let code = d.NotificationCode as i32;
    if d.NotificationSource == WLAN_NOTIFICATION_SOURCE_ACM && (code == wlan_notification_acm_scan_complete || code == wlan_notification_acm_scan_fail) {
        *SCANS_ENDED.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        SCAN_ENDED.notify_all();
    }
}

/// The longest wait for a scan's end (Windows asks drivers for 4 s; 2.2 s and 5.6 s were measured on
/// a Windows 11 PC, so a fixed 3 s wait read some lists before the scan had ended).
pub const SCAN_LIMIT: Duration = Duration::from_secs(8);

/// Asks every adapter to look for networks again and waits (call it on a worker) until Windows says
/// each scan ended (its scan-complete or scan-failed notification), at most `limit`: then
/// `available` lists what the scan found. Without the notification, `limit` is waited out.
pub fn scan(limit: Duration) {
    let deadline = std::time::Instant::now() + limit;
    with_interfaces("scan", |handle, infos| {
        let before = *SCANS_ENDED.lock().unwrap_or_else(|e| e.into_inner());
        let mut prev = 0;
        // SAFETY: a valid handle; the callback touches only statics. Closing the handle (by
        // `with_interfaces`) ends the registration.
        let e = unsafe { WlanRegisterNotification(handle, WLAN_NOTIFICATION_SOURCE_ACM, 1, Some(scan_notified), null(), null(), &mut prev) };
        if e != 0 {
            log(&format!("wi-fi: WlanRegisterNotification error {e}"));
        }
        let mut asked = 0;
        for i in infos.iter().filter(|i| i.isState != wlan_interface_state_not_ready) {
            // SAFETY: a valid handle and interface id; no SSID nor extra data.
            let e = unsafe { WlanScan(handle, &i.InterfaceGuid, null(), null(), null()) };
            if e != 0 {
                log(&format!("wi-fi: WlanScan error {e}"));
            } else {
                asked += 1;
            }
        }
        if asked > 0 && !wait_for_scans(before, asked, deadline) {
            log("wi-fi: no scan's end heard in time; the list as Windows has it is read");
        }
    });
}

/// Waits until `asked` more scans than `before` ended (`SCANS_ENDED`) or `deadline` passes: true
/// when they ended.
fn wait_for_scans(before: u64, asked: u64, deadline: std::time::Instant) -> bool {
    let mut ended = SCANS_ENDED.lock().unwrap_or_else(|e| e.into_inner());
    while *ended < before + asked {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return false;
        }
        ended = SCAN_ENDED.wait_timeout(ended, left).unwrap_or_else(|e| e.into_inner()).0;
    }
    true
}

/// Connects to `n` with its saved profile; false without one (the caller opens Windows' own list,
/// which asks for the password) or when Windows refuses.
pub fn connect(n: &Available) -> bool {
    if !n.has_profile || n.profile.is_empty() {
        return false;
    }
    let profile: Vec<u16> = n.profile.encode_utf16().chain(Some(0)).collect();
    with_interfaces("connect", |handle, _| {
        let params = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: wlan_connection_mode_profile,
            strProfile: profile.as_ptr(),
            pDot11Ssid: null_mut::<DOT11_SSID>(),
            pDesiredBssidList: null_mut(),
            dot11BssType: dot11_BSS_type_any,
            dwFlags: 0,
        };
        // SAFETY: a valid handle; the profile's name lives until the call returns.
        let e = unsafe { WlanConnect(handle, &n.interface, &params, null()) };
        if e != 0 {
            log(&format!("wi-fi: WlanConnect error {e}"));
        }
        e == 0
    })
    .unwrap_or(false)
}

/// What a connection's attempt (`connect_new`) shares with the dialog that started it: whether it
/// was cancelled, whether its profile was written, and whether it was undone already.
#[derive(Default)]
pub struct Progress {
    cancelled: AtomicBool,
    made: AtomicBool,
    /// The undoing: 0 not done, 1 being done (by one thread), 2 done and the profile seen gone.
    undone: std::sync::atomic::AtomicU8,
}

impl Progress {
    /// Cancels the attempt on `n` (Cancel, Close, the session's end, a change of look, the bar's
    /// end), on the calling thread: once its profile is written, it is undone here; before, the
    /// attempt sees the flag and stops or undoes it itself.
    pub fn cancel(&self, n: &Available) {
        self.cancel_by(n, undo_in_windows, REMOVE_PAUSE);
    }

    /// `cancel`, with `wlan` doing Windows' part of the undoing (the tests' seam).
    fn cancel_by(&self, n: &Available, wlan: impl FnMut(&Available) -> bool, pause: Duration) {
        self.cancelled.store(true, SeqCst);
        self.undo_by(n, "the connection was cancelled", wlan, pause);
    }

    /// Only the flag (on the bar's thread, at once; the undoing follows on a worker).
    pub fn mark_cancelled(&self) {
        self.cancelled.store(true, SeqCst);
    }

    fn cancelled(&self) -> bool {
        self.cancelled.load(SeqCst)
    }

    /// Whether it was cancelled (the tests of the attempts' tracking, `key_dialog`).
    #[cfg(test)]
    pub fn was_cancelled(&self) -> bool {
        self.cancelled()
    }

    /// Undoes an ended attempt, once, whichever thread comes first: WlanDisconnect on its adapter
    /// (only while it is this attempt's connection), then WlanDeleteProfile of the profile made for
    /// it. (`made` is set before `cancelled` is read, and `cancelled` before `made`: one of the two
    /// sides sees both.) With `wlan` doing Windows' part (never called when no profile was made: a profile
    /// this attempt did not create is never deleted); `wlan` answers whether the profile is gone,
    /// asked up to `REMOVE_TRIES` times `pause` apart while this attempt still owns its profile.
    /// Done is recorded, and the log says "removed", only once Windows says the profile is gone
    /// (an outside review of 2026-12-12, finding 19, and its fifth round, item 5: a failed
    /// connection's path said "removed" before it asked, and never looked at the answer); else
    /// the log says it may be left in Windows, and a later end of the same attempt (the bar's end,
    /// the session's end) may try again, never two at once. `why`: Bevel95's own words of how the
    /// attempt ended. The answer: None when nothing was undone here (no profile made, or undone or
    /// being undone by another), else whether it is gone.
    fn undo_by(&self, n: &Available, why: &str, mut wlan: impl FnMut(&Available) -> bool, pause: Duration) -> Option<bool> {
        if !self.made.load(SeqCst) || self.undone.compare_exchange(0, 1, SeqCst, SeqCst).is_err() {
            return None;
        }
        let mut gone = false;
        for i in 0..REMOVE_TRIES {
            if i > 0 {
                std::thread::sleep(pause);
            }
            if wlan(n) {
                gone = true;
                break;
            }
        }
        self.undone.store(if gone { 2 } else { 0 }, SeqCst);
        log(&format!("wi-fi: {why}; {}", if gone { REMOVED_WORDS } else { LEFT_WORDS }));
        Some(gone)
    }
}

/// How many times an attempt's profile is asked to go, and the pause between.
const REMOVE_TRIES: u32 = 3;
const REMOVE_PAUSE: Duration = Duration::from_millis(300);

/// The log's words after an undoing (no network's name: the log's rule): "removed" only when Windows
/// said the profile is gone.
const REMOVED_WORDS: &str = "the profile made for it is removed";
const LEFT_WORDS: &str =
    "the profile made for it could not be removed after 3 tries and may be left in Windows (Windows' list of saved networks can forget it)";

/// Windows' part of undoing a cancelled attempt on `n`: the adapter is disconnected only while its
/// connection (or the one it is making) is the profile made for this attempt, never the network
/// the person was on before; then that profile is deleted. True when Windows says it is gone.
fn undo_in_windows(n: &Available) -> bool {
    let ours = query::<WLAN_CONNECTION_ATTRIBUTES>(&n.interface, wlan_intf_opcode_current_connection).is_some_and(|c| text(&c.strProfileName) == n.ssid);
    if ours {
        disconnect(&n.interface);
    }
    remove_profile(n)
}

/// Removes the profile named after `n` from its adapter: true when it is gone (deleted, or not
/// there: ERROR_NOT_FOUND).
fn remove_profile(n: &Available) -> bool {
    const ERROR_NOT_FOUND: u32 = 1168;
    let name: Vec<u16> = n.ssid.encode_utf16().chain(Some(0)).collect();
    let answer = with_interfaces("remove profile", |handle, _| {
        // SAFETY: a valid handle; the name lives until the call returns.
        unsafe { WlanDeleteProfile(handle, &n.interface, name.as_ptr(), null()) }
    });
    matches!(answer, Some(0 | ERROR_NOT_FOUND))
}

/// Makes a profile for `n` (which has none) with `key` and connects with it, waiting for the
/// answer (call it on a thread of its own): true once connected. On failure the profile made is
/// removed again, as Windows 7 did; once `progress` is cancelled, the attempt stops and is undone
/// (`Progress::cancel`).
///
/// The key passes through to Windows only: it is never saved, logged nor kept. It is wiped as soon
/// as the profile's XML holds it (`key` dropped); the XML and its UTF-16 copy (each made once, in
/// room reserved up front) are wiped right after WlanSetProfile has them, whatever it answered.
pub fn connect_new(n: &Available, key: bevel_core::secret::Secret, auto: bool, progress: &Progress) -> bool {
    let xml = profile_xml(n, key.expose(), auto);
    drop(key);
    let Some(mut xml) = xml else {
        return false;
    };
    let mut wide: Vec<u16> = Vec::with_capacity(xml.len() + 1);
    wide.extend(xml.encode_utf16());
    wide.push(0);
    // SAFETY: zeros are valid UTF-8; the string is dropped right after.
    wipe(unsafe { xml.as_bytes_mut() });
    drop(xml);
    let made = (!progress.cancelled()).then(|| {
        with_interfaces("profile", |handle, _| {
            let mut reason = 0;
            // SAFETY: a valid handle; the XML lives until the call returns. For the current user only.
            let e = unsafe { WlanSetProfile(handle, &n.interface, WLAN_PROFILE_USER, wide.as_ptr(), null(), 0, null(), &mut reason) };
            if e != 0 {
                log(&format!("wi-fi: WlanSetProfile error {e}, reason {reason}"));
            }
            e == 0
        })
    });
    wipe_wide(&mut wide);
    drop(wide);
    if made != Some(Some(true)) {
        return false;
    }
    progress.made.store(true, SeqCst);
    let with_profile = Available { has_profile: true, profile: n.ssid.clone(), ..n.clone() };
    let ok = !progress.cancelled() && connect(&with_profile) && wait_connected(&n.interface, &n.ssid, &progress.cancelled);
    finish(progress, n, ok, undo_in_windows, REMOVE_PAUSE)
}

/// How an attempt whose profile was made ends (`ok`: connected): cancelled meanwhile or failed (a
/// refusal, the 30 s wait run out), its profile is undone through `Progress::undo_by` (`wlan`,
/// the tests' seam), which says "removed" only when Windows confirmed it. True only when connected
/// and not cancelled.
fn finish(progress: &Progress, n: &Available, ok: bool, wlan: impl FnMut(&Available) -> bool, pause: Duration) -> bool {
    if progress.cancelled() {
        progress.undo_by(n, "the connection was cancelled", wlan, pause);
        return false;
    }
    if !ok {
        progress.undo_by(n, "the connection failed", wlan, pause);
    }
    ok
}

/// Waits (up to 30 s) for adapter `interface` to be connected with profile `profile`: false when it
/// is cancelled, gives up (back to disconnected after trying) or the time runs out.
fn wait_connected(interface: &GUID, profile: &str, cancelled: &AtomicBool) -> bool {
    let mut tried = false;
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(500));
        if cancelled.load(SeqCst) {
            return false;
        }
        let state = query::<i32>(interface, wlan_intf_opcode_interface_state).unwrap_or(wlan_interface_state_disconnected);
        if state == wlan_interface_state_connected {
            let now = query::<WLAN_CONNECTION_ATTRIBUTES>(interface, wlan_intf_opcode_current_connection);
            if now.is_some_and(|c| text(&c.strProfileName) == profile) {
                return true;
            }
        }
        tried |= [wlan_interface_state_associating, wlan_interface_state_discovering, wlan_interface_state_authenticating].contains(&state);
        if tried && state == wlan_interface_state_disconnected {
            return false;
        }
    }
    false
}

/// What WlanQueryInterface answers for `opcode` on `interface`, copied out.
fn query<T: Copy>(interface: &GUID, opcode: i32) -> Option<T> {
    with_interfaces("query", |handle, _| {
        let (mut size, mut data, mut kind) = (0u32, null_mut(), 0);
        // SAFETY: a valid handle; the answer is read only when it is at least a T, then freed.
        unsafe {
            if WlanQueryInterface(handle, interface, opcode, null(), &mut size, &mut data, &mut kind) != 0 || data.is_null() {
                return None;
            }
            let value = (size as usize >= size_of::<T>()).then(|| std::ptr::read_unaligned(data.cast::<T>()));
            WlanFreeMemory(data);
            value
        }
    })
    .flatten()
}

/// Every Wi-Fi adapter's radio is off (turned off in Windows' settings or by a switch); false
/// without a Wi-Fi adapter.
pub fn radio_off() -> bool {
    let ids = with_interfaces("radio", |_, infos| infos.iter().map(|i| i.InterfaceGuid).collect::<Vec<_>>()).unwrap_or_default();
    !ids.is_empty()
        && ids.iter().all(|id| {
            query::<WLAN_RADIO_STATE>(id, wlan_intf_opcode_radio_state).is_some_and(|r| {
                r.PhyRadioState[..(r.dwNumberOfPhys as usize).min(64)]
                    .iter()
                    .all(|p| p.dot11SoftwareRadioState == dot11_radio_state_off || p.dot11HardwareRadioState == dot11_radio_state_off)
            })
        })
}

/// Disconnects the adapter `interface`.
pub fn disconnect(interface: &GUID) -> bool {
    with_interfaces("disconnect", |handle, _| {
        // SAFETY: a valid handle and interface id.
        let e = unsafe { WlanDisconnect(handle, interface, null()) };
        if e != 0 {
            log(&format!("wi-fi: WlanDisconnect error {e}"));
        }
        e == 0
    })
    .unwrap_or(false)
}

/// Windows' radios (Windows.Devices.Radios, the Radio Management API) through their COM ABI, which
/// windows-sys leaves out: the way a desktop program turns the Wi-Fi radio on without being an
/// administrator (WlanSetInterface's radio state asks for one). Blocking: call on a thread of its own.
pub mod radio {
    use std::ffi::c_void;
    use windows_sys::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows_sys::core::{GUID, HRESULT};

    type Raw = *mut c_void;

    #[link(name = "combase", kind = "raw-dylib")]
    unsafe extern "system" {
        fn RoGetActivationFactory(class: Raw, iid: *const GUID, factory: *mut Raw) -> HRESULT;
        fn WindowsCreateString(text: *const u16, len: u32, out: *mut Raw) -> HRESULT;
        fn WindowsDeleteString(text: Raw) -> HRESULT;
    }

    // The interfaces' ids and methods' places, from the windows crate's bindings (0.62).
    const RADIO_STATICS: GUID = GUID::from_u128(0x5fb6a12e_67cb_46ae_aae9_65919f86eff4);
    const ASYNC_INFO: GUID = GUID::from_u128(0x00000036_0000_0000_c000_000000000046);
    const WIFI: i32 = 1;
    const ON: i32 = 1;
    const ALLOWED: i32 = 1;

    /// Method `i` of `this`'s table.
    unsafe fn method<F: Copy>(this: Raw, i: usize) -> F {
        // SAFETY: the caller names a method of the right signature at its place in the table.
        unsafe { std::mem::transmute_copy(&*(*(this as *const *const usize)).add(i)) }
    }

    unsafe fn release(this: Raw) {
        // SAFETY: IUnknown::Release of a pointer we own.
        unsafe { method::<unsafe extern "system" fn(Raw) -> u32>(this, 2)(this) };
    }

    /// The result of the asynchronous operation `op` (released), waited for up to 10 s.
    unsafe fn wait<T: Default>(op: Raw) -> Option<T> {
        // SAFETY: `op` is an IAsyncOperation<T>: QueryInterface (0), IAsyncInfo::Status (7),
        // IAsyncOperation::GetResults (8).
        unsafe {
            let mut info: Raw = std::ptr::null_mut();
            if method::<unsafe extern "system" fn(Raw, *const GUID, *mut Raw) -> HRESULT>(op, 0)(op, &ASYNC_INFO, &mut info) != 0 || info.is_null() {
                release(op);
                return None;
            }
            let mut status = 0;
            for _ in 0..500 {
                if method::<unsafe extern "system" fn(Raw, *mut i32) -> HRESULT>(info, 7)(info, &mut status) != 0 {
                    status = 3;
                }
                if status != 0 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let mut out = T::default();
            let got = status == 1 && method::<unsafe extern "system" fn(Raw, *mut T) -> HRESULT>(op, 8)(op, &mut out) == 0;
            release(info);
            release(op);
            got.then_some(out)
        }
    }

    /// The Wi-Fi radios (each `f(radio)`, an IRadio), once access to them is allowed: `Err` says why not.
    fn each_wifi_radio(mut f: impl FnMut(Raw)) -> Result<(), String> {
        // SAFETY: COM on this thread; the factory, the operations, the list and the radios are
        // used through their tables as the bindings give them, and released.
        unsafe {
            CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32);
            let class: Vec<u16> = "Windows.Devices.Radios.Radio".encode_utf16().collect();
            let mut name: Raw = std::ptr::null_mut();
            WindowsCreateString(class.as_ptr(), class.len() as u32, &mut name);
            let mut statics: Raw = std::ptr::null_mut();
            let e = RoGetActivationFactory(name, &RADIO_STATICS, &mut statics);
            WindowsDeleteString(name);
            if e != 0 {
                return Err(format!("RoGetActivationFactory {e:#x}"));
            }
            // An operation, only when the call succeeded and gave one (a failed call's is not used).
            let call = |i: usize| {
                let mut op: Raw = std::ptr::null_mut();
                let e = method::<unsafe extern "system" fn(Raw, *mut Raw) -> HRESULT>(statics, i)(statics, &mut op);
                (e == 0 && !op.is_null()).then_some(op)
            };
            // RequestAccessAsync (9), then GetRadiosAsync (6), each checked before its answer is used.
            let access = call(9).and_then(|op| wait::<i32>(op));
            let list = if access == Some(ALLOWED) { call(6).and_then(|op| wait::<usize>(op)).map(|p| p as Raw) } else { None };
            release(statics);
            let Some(list) = list.filter(|l| !l.is_null()) else {
                return Err(format!("radio access {access:?}"));
            };
            // IVectorView<Radio>: GetAt (6), Size (7); IRadio::Kind (11).
            let mut n = 0u32;
            if method::<unsafe extern "system" fn(Raw, *mut u32) -> HRESULT>(list, 7)(list, &mut n) != 0 {
                n = 0;
            }
            for k in 0..n {
                let mut radio: Raw = std::ptr::null_mut();
                let e = method::<unsafe extern "system" fn(Raw, u32, *mut Raw) -> HRESULT>(list, 6)(list, k, &mut radio);
                if e != 0 || radio.is_null() {
                    continue;
                }
                let mut kind = 0;
                let e = method::<unsafe extern "system" fn(Raw, *mut i32) -> HRESULT>(radio, 11)(radio, &mut kind);
                if e == 0 && kind == WIFI {
                    f(radio);
                }
                release(radio);
            }
            release(list);
            Ok(())
        }
    }

    /// Turns every Wi-Fi radio on (IRadio::SetStateAsync, 6): true when one was.
    pub fn turn_wifi_on() -> bool {
        let mut on = false;
        let done = each_wifi_radio(|radio| {
            let mut op: Raw = std::ptr::null_mut();
            // SAFETY: IRadio::SetStateAsync(RadioState, out IAsyncOperation<RadioAccessStatus>).
            let status = unsafe {
                method::<unsafe extern "system" fn(Raw, i32, *mut Raw) -> HRESULT>(radio, 6)(radio, ON, &mut op);
                if op.is_null() { None } else { wait::<i32>(op) }
            };
            crate::log::log(&format!("wi-fi: turning the radio on: {status:?}"));
            on |= status == Some(ALLOWED);
        });
        if let Err(e) = done {
            crate::log::log(&format!("wi-fi: the radios could not be reached: {e}"));
        }
        on
    }

    /// The Wi-Fi radios' states (IRadio::State, 9: 1 on, 2 off), read only.
    #[cfg(test)]
    pub fn wifi_states() -> Result<Vec<i32>, String> {
        let mut states = Vec::new();
        each_wifi_radio(|radio| {
            let mut state = 0;
            // SAFETY: IRadio::State(out RadioState).
            unsafe { method::<unsafe extern "system" fn(Raw, *mut i32) -> HRESULT>(radio, 9)(radio, &mut state) };
            states.push(state);
        })?;
        Ok(states)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(ssid: &str, signal: u8, connected: bool, profile: &str) -> Available {
        Available {
            ssid: ssid.into(),
            signal,
            secured: true,
            connected,
            has_profile: !profile.is_empty(),
            profile: profile.into(),
            interface: GUID::from_u128(0),
            raw: ssid.as_bytes().to_vec(),
            auth: 7,
            cipher: 4,
        }
    }

    /// The profile: the name escaped, its bytes in hex, the security heard, the key escaped, the
    /// mode from "Connect automatically"; no key for an open network, none made for 802.1X.
    #[test]
    fn the_profile_says_the_network_and_its_key() {
        let mut n = net("Café <&> \"x\"", 50, false, "");
        let xml = profile_xml(&n, "p&ss<'>word", true).unwrap();
        assert!(xml.contains("<name>Café &lt;&amp;&gt; &quot;x&quot;</name>"));
        assert!(xml.contains("<hex>436166C3A9203C263E20227822</hex>"));
        assert!(xml.contains("<authentication>WPA2PSK</authentication><encryption>AES</encryption>"));
        assert!(xml.contains("<keyType>passPhrase</keyType><protected>false</protected><keyMaterial>p&amp;ss&lt;&apos;&gt;word</keyMaterial>"));
        assert!(xml.contains("<connectionMode>auto</connectionMode>"));
        // 64 hexadecimal digits are the key itself; too short or too long a key makes no profile.
        let hex64 = "00112233445566778899aabbccddeeff00112233445566778899AABBCCDDEEFF";
        assert!(profile_xml(&n, hex64, true).unwrap().contains("<keyType>networkKey</keyType>"));
        assert_eq!(profile_xml(&n, "short", true), None);
        assert_eq!(profile_xml(&n, &"x".repeat(64), true), None);
        assert_eq!(passphrase_rule(&n), Some(true));
        (n.auth, n.cipher) = (4, 2);
        let xml = profile_xml(&n, "kkkkkkkk", false).unwrap();
        assert!(xml.contains("<authentication>WPAPSK</authentication><encryption>TKIP</encryption>") && xml.contains("<connectionMode>manual</connectionMode>"));
        (n.auth, n.cipher) = (9, 4);
        assert!(profile_xml(&n, "kkkkkkkk", true).unwrap().contains("<authentication>WPA3SAE</authentication>"));
        assert_eq!((profile_xml(&n, hex64, true), passphrase_rule(&n)), (None, Some(false)), "WPA3: no hexadecimal key");
        (n.auth, n.cipher) = (1, 5);
        assert!(profile_xml(&n, "k", true).unwrap().contains("<encryption>WEP</encryption><useOneX>false</useOneX></authEncryption><sharedKey><keyType>networkKey"));
        assert_eq!(passphrase_rule(&n), None, "WEP's key is Windows' to judge");
        (n.auth, n.cipher) = (1, 0x101);
        assert!(profile_xml(&n, "k", true).unwrap().contains("<encryption>WEP</encryption>"));
        (n.auth, n.cipher) = (1, 0);
        let open = profile_xml(&n, "", true).unwrap();
        assert!(open.contains("<authentication>open</authentication><encryption>none</encryption>") && !open.contains("sharedKey"));
        (n.auth, n.cipher) = (6, 4);
        assert_eq!(profile_xml(&n, "k", true), None);
    }

    /// One entry a name (the strongest, keeping the connection and the profile), the connected
    /// first, then by signal; no hidden networks.
    #[test]
    fn the_list_is_one_name_each_connected_first() {
        let list = sorted(vec![
            net("A", 40, false, ""),
            net("B", 90, false, ""),
            net("", 99, false, ""),
            net("A", 70, false, "A"),
            net("C", 30, true, "C"),
            net("B", 50, false, "B"),
        ]);
        let got: Vec<(&str, u8, bool, &str)> = list.iter().map(|n| (n.ssid.as_str(), n.signal, n.connected, n.profile.as_str())).collect();
        assert_eq!(got, [("C", 30, true, "C"), ("A", 70, false, "A"), ("B", 50, false, "B")]);
        assert!(list.iter().all(|n| n.has_profile));
    }

    /// With two adapters, the entry kept is the connected adapter's (Disconnect goes to it), even
    /// when the other hears the network louder.
    #[test]
    fn the_connected_adapter_is_kept() {
        let mut far = net("A", 30, true, "A");
        far.interface = GUID::from_u128(1 << 96);
        let near = net("A", 90, false, "");
        let list = sorted(vec![near, far]);
        assert_eq!((list.len(), list[0].interface.data1, list[0].connected), (1, 1, true));
    }

    /// The memory a key passed through is zeroed: the XML (the key escaped straight into it, its
    /// room reserved so it never moved) and its UTF-16 copy, spare room included.
    #[test]
    fn a_wiped_key_is_gone() {
        let mut xml = profile_xml(&net("A", 50, false, ""), "s<&>\"'tt", true).unwrap();
        assert!(xml.contains("<keyMaterial>s&lt;&amp;&gt;&quot;&apos;tt</keyMaterial>"));
        assert!(xml.len() <= xml.capacity());
        let mut wide: Vec<u16> = Vec::with_capacity(xml.len() + 8);
        wide.extend(xml.encode_utf16());
        // SAFETY: zeros are valid UTF-8.
        wipe(unsafe { xml.as_bytes_mut() });
        assert!(xml.bytes().all(|b| b == 0));
        let (at, room) = (wide.as_ptr(), wide.capacity());
        wipe_wide(&mut wide);
        // SAFETY: the same buffer, all of it initialised by the wipe.
        let all = unsafe { std::slice::from_raw_parts(at, room) };
        assert!(wide.is_empty() && all.iter().all(|&c| c == 0));
        // The words form (a painted line's pixels): every word zero, none past the slice touched.
        let mut words = [0xFFFF_FFFFu32; 9];
        wipe_words(&mut words[..8]);
        assert_eq!((words[..8].iter().all(|&w| w == 0), words[8]), (true, 0xFFFF_FFFF));
    }

    /// A cancel undoes on the calling thread, at once (the session's end and the bar's end cannot
    /// wait for a worker): only a profile this attempt made, and only once whoever comes first.
    #[test]
    fn a_cancel_undoes_at_once_on_its_own_thread_and_only_its_own_profile() {
        let n = net("A", 50, false, "");
        let here = std::thread::current().id();
        let undone = std::cell::Cell::new(0);
        let wlan = |_: &Available| {
            assert_eq!(std::thread::current().id(), here);
            undone.set(undone.get() + 1);
            true
        };
        // No profile made yet: nothing is deleted, the attempt sees the flag.
        let p = Progress::default();
        p.cancel_by(&n, wlan, Duration::ZERO);
        assert!(p.cancelled() && undone.get() == 0);
        // Made, then cancelled: undone here, once; the attempt's own undo after it does nothing.
        let p = Progress::default();
        p.made.store(true, SeqCst);
        p.cancel_by(&n, wlan, Duration::ZERO);
        assert_eq!(undone.get(), 1);
        p.cancel_by(&n, wlan, Duration::ZERO);
        assert_eq!(p.undo_by(&n, "x", wlan, Duration::ZERO), None);
        assert_eq!(undone.get(), 1);
    }

    /// An outside review of 2026-12-12, finding 19: the undoing is recorded done only once Windows
    /// says the profile is gone; a removal that failed is tried again by whoever comes next (here
    /// through the seam only: no profile is written and Windows is not asked).
    #[test]
    fn an_undo_is_done_only_once_the_profile_is_gone() {
        let n = net("A", 50, false, "");
        let tries = std::cell::Cell::new(0);
        let p = Progress::default();
        p.made.store(true, SeqCst);
        p.cancel_by(
            &n,
            |_| {
                tries.set(tries.get() + 1);
                false
            },
            Duration::ZERO,
        );
        assert_eq!(p.undone.load(SeqCst), 0, "Windows refused: not recorded done");
        assert_eq!(tries.get(), REMOVE_TRIES, "asked its tries");
        p.undo_by(
            &n,
            "x",
            |_| {
                tries.set(tries.get() + 1);
                true
            },
            Duration::ZERO,
        );
        assert_eq!((tries.get(), p.undone.load(SeqCst)), (REMOVE_TRIES + 1, 2), "tried again, and done");
        p.undo_by(
            &n,
            "x",
            |_| {
                tries.set(tries.get() + 1);
                true
            },
            Duration::ZERO,
        );
        assert_eq!(tries.get(), REMOVE_TRIES + 1, "never again once done");
    }

    /// The fifth round's item 5: a failed or timed-out attempt (`finish`, the end of every keyed
    /// attempt and open network's join) has its profile removed, tried again while Windows refuses,
    /// recorded done and said "removed" only when Windows confirms; else said to be possibly left,
    /// and the bar's end may try once more. A connected attempt keeps its profile; one that made no
    /// profile asks nothing. Seams only: no WLAN call, no profile, no radio.
    #[test]
    fn a_failed_attempt_says_removed_only_when_windows_confirms() {
        let n = net("A", 50, false, "");
        let answers = std::cell::RefCell::new(Vec::new());
        let wlan = |_: &Available| answers.borrow_mut().pop().unwrap_or(false);
        let made = || {
            let p = Progress::default();
            p.made.store(true, SeqCst);
            p
        };
        // Failed; Windows refuses twice, then takes it: removed on the third try, recorded done.
        let p = made();
        *answers.borrow_mut() = vec![true, false, false];
        assert!(!finish(&p, &n, false, wlan, Duration::ZERO));
        assert!(answers.borrow().is_empty(), "three tries");
        assert_eq!(p.undone.load(SeqCst), 2);
        // A later end of the same attempt (the bar's end) asks nothing more.
        *answers.borrow_mut() = vec![true];
        p.cancel_by(&n, wlan, Duration::ZERO);
        assert_eq!(answers.borrow().len(), 1, "not asked again once removed");
        // Failed; Windows never takes it: not recorded done, and the bar's end tries once more.
        let p = made();
        *answers.borrow_mut() = vec![false, false, false];
        assert_eq!(p.undo_by(&n, "the connection failed", wlan, Duration::ZERO), Some(false));
        assert_eq!(p.undone.load(SeqCst), 0);
        *answers.borrow_mut() = vec![true];
        p.cancel_by(&n, wlan, Duration::ZERO);
        assert_eq!(p.undone.load(SeqCst), 2, "the bar's end removed it");
        // Connected: the profile stays (Windows 7 kept it); nothing asked.
        let p = made();
        *answers.borrow_mut() = vec![true];
        assert!(finish(&p, &n, true, wlan, Duration::ZERO));
        assert_eq!(answers.borrow().len(), 1);
        // No profile made: nothing asked.
        let p = Progress::default();
        assert!(!finish(&p, &n, false, wlan, Duration::ZERO));
        assert_eq!(answers.borrow().len(), 1);
        // The words: "removed" only when Windows confirmed.
        assert!(REMOVED_WORDS.contains("is removed"));
        assert!(!LEFT_WORDS.contains("is removed") && LEFT_WORDS.contains("may be left"));
        assert!(LEFT_WORDS.contains(&format!("after {REMOVE_TRIES} tries")));
    }

    /// A scan's wait ends when Windows says every scan asked ended (here the count is moved as the
    /// notification would), and gives up at its deadline when none comes; no WLAN call.
    #[test]
    fn a_scan_waits_for_its_end_or_its_limit() {
        use std::time::Instant;
        let before = *SCANS_ENDED.lock().unwrap();
        let tell = std::thread::spawn(|| {
            for _ in 0..2 {
                std::thread::sleep(Duration::from_millis(30));
                *SCANS_ENDED.lock().unwrap() += 1;
                SCAN_ENDED.notify_all();
            }
        });
        let start = Instant::now();
        assert!(wait_for_scans(before, 2, start + Duration::from_secs(10)), "both ends heard");
        assert!(start.elapsed() < Duration::from_secs(5), "not the limit");
        tell.join().unwrap();
        let start = Instant::now();
        assert!(!wait_for_scans(before + 2, 1, start + Duration::from_millis(80)), "none heard");
        assert!(start.elapsed() >= Duration::from_millis(80));
    }

    /// The radios on this PC, read through the Radio Management API without changing them.
    #[test]
    #[ignore = "asks this PC's radios; run on request"]
    fn this_pcs_radios() {
        println!("wifi radios: {:?}, all off by WLAN: {}", radio::wifi_states(), radio_off());
    }

    /// The real list on this PC (prints counts and signals only).
    #[test]
    #[ignore = "asks this PC's Wi-Fi adapter; run on request"]
    fn this_pcs_networks() {
        let (list, denied) = available();
        println!("networks: {}, denied: {denied}, connected: {}, signals: {:?}", list.len(), list.iter().any(|n| n.connected), list.iter().map(|n| n.signal).collect::<Vec<_>>());
    }
}
