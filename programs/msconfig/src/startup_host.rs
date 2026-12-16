//! Reading and writing the person's own startup entries, and reading (never
//! writing) services and the boot entry for display.
//!
//! The write scope is exactly what `bevel_core::msconfig` allows by
//! construction: the current user's `Run` key and the current user's Startup
//! folder. Disabling a `Run` entry moves its value, byte for byte, to our
//! own backup key under HKCU (`Software\BevelFrutivia\MsConfig\DisabledRun`)
//! and enabling moves it back; disabling a Startup-folder entry moves the
//! file into a `Disabled` subfolder of that same folder. Entries Windows
//! itself disabled through Task Manager (`StartupApproved`) are shown
//! disabled, and enabling one clears that note, as Task Manager does.
//! Nothing under HKLM is ever written; the boot entry is read from HKLM's
//! version values only, and the BCD is not touched at all.

use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use bevel_core::msconfig::{BootEntry, BootOptions, ServiceEntry, StartupEntry, StartupLocation, ToggleIntent};
use bevel_winkit::log::log;
use bevel_winkit::shell::known_folder;
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE,
    REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegEnumValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
    RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, ENUM_SERVICE_STATUS_PROCESSW, EnumServicesStatusExW, OpenSCManagerW, OpenServiceW,
    QUERY_SERVICE_CONFIGW, QueryServiceConfigW, SC_ENUM_PROCESS_INFO, SC_HANDLE, SC_MANAGER_ENUMERATE_SERVICE,
    SERVICE_QUERY_CONFIG, SERVICE_RUNNING, SERVICE_STATE_ALL, SERVICE_WIN32,
};
use windows_sys::Win32::UI::Shell::FOLDERID_Startup;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APPROVED_RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
const APPROVED_FOLDER_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder";
const BACKUP_KEY: &str = "Software\\BevelFrutivia\\MsConfig\\DisabledRun";

// ---- Registry helpers (HKCU unless said otherwise) -------------------------

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: opened by `open_key`/`create_key` below.
        unsafe { RegCloseKey(self.0) };
    }
}

fn open_key(root: HKEY, path: &str, access: u32) -> Option<Key> {
    let path_w = wide(path);
    let mut handle: HKEY = null_mut();
    // SAFETY: a terminated path and a valid out-pointer.
    let status = unsafe { RegOpenKeyExW(root, path_w.as_ptr(), 0, access, &mut handle) };
    (status == ERROR_SUCCESS).then_some(Key(handle))
}

fn create_key(path: &str) -> Result<Key, String> {
    let path_w = wide(path);
    let mut handle: HKEY = null_mut();
    // SAFETY: a terminated path and a valid out-pointer.
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path_w.as_ptr(),
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_READ,
            null(),
            &mut handle,
            null_mut(),
        )
    };
    if status == ERROR_SUCCESS {
        Ok(Key(handle))
    } else {
        Err(format!("the registry key could not be opened (error {status})"))
    }
}

/// Every value of `path` under HKCU: (name, type, raw bytes).
fn read_values(path: &str) -> Vec<(String, u32, Vec<u8>)> {
    let Some(key) = open_key(HKEY_CURRENT_USER, path, KEY_READ) else {
        return Vec::new();
    };
    let mut values = Vec::new();
    let mut index = 0;
    loop {
        let mut name = vec![0u16; 512];
        let mut name_len = name.len() as u32;
        let mut kind = 0u32;
        let mut data_len = 0u32;
        // SAFETY: buffers sized as told; the first call only measures the data.
        let status = unsafe {
            RegEnumValueW(
                key.0,
                index,
                name.as_mut_ptr(),
                &mut name_len,
                null_mut(),
                &mut kind,
                null_mut(),
                &mut data_len,
            )
        };
        if status == ERROR_NO_MORE_ITEMS {
            break;
        }
        if status != ERROR_SUCCESS && status != ERROR_MORE_DATA {
            log(&format!("MSConfig: reading startup entries stopped (error {status})"));
            break;
        }
        let mut data = vec![0u8; data_len as usize];
        let mut name_len2 = name.len() as u32;
        // SAFETY: same buffers, now with room for the data measured above.
        let status = unsafe {
            RegEnumValueW(
                key.0,
                index,
                name.as_mut_ptr(),
                &mut name_len2,
                null_mut(),
                &mut kind,
                data.as_mut_ptr(),
                &mut data_len,
            )
        };
        if status == ERROR_SUCCESS {
            let name = String::from_utf16_lossy(&name[..name_len2 as usize]);
            data.truncate(data_len as usize);
            values.push((name, kind, data));
        }
        index += 1;
    }
    values
}

fn value_text(kind: u32, bytes: &[u8]) -> Option<String> {
    if kind != REG_SZ && kind != REG_EXPAND_SZ {
        return None;
    }
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    Some(String::from_utf16_lossy(&units).trim_end_matches('\0').to_string())
}

/// One value of `path` under HKCU, raw.
fn read_value(path: &str, name: &str) -> Option<(u32, Vec<u8>)> {
    read_values(path).into_iter().find(|(n, _, _)| n.eq_ignore_ascii_case(name)).map(|(_, kind, data)| (kind, data))
}

fn write_value(path: &str, name: &str, kind: u32, bytes: &[u8]) -> Result<(), String> {
    let key = create_key(path)?;
    let name_w = wide(name);
    // SAFETY: an open key, a terminated name, `bytes.len()` bytes of data.
    let status = unsafe { RegSetValueExW(key.0, name_w.as_ptr(), 0, kind, bytes.as_ptr(), bytes.len() as u32) };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("the registry value could not be written (error {status})"))
    }
}

fn delete_value(path: &str, name: &str) -> Result<(), String> {
    let Some(key) = open_key(HKEY_CURRENT_USER, path, KEY_SET_VALUE) else {
        return Ok(()); // The key is not there; neither is the value.
    };
    let name_w = wide(name);
    // SAFETY: an open key and a terminated name.
    let status = unsafe { RegDeleteValueW(key.0, name_w.as_ptr()) };
    if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(format!("the registry value could not be removed (error {status})"))
    }
}

/// Whether Windows' own StartupApproved note disables `name` under `key`
/// (12 bytes; an odd first byte means disabled, as Task Manager writes it).
fn approved_disabled(key: &str, name: &str) -> bool {
    read_value(key, name).is_some_and(|(_, bytes)| bytes.first().is_some_and(|flags| flags & 1 == 1))
}

// ---- The Startup tab --------------------------------------------------------

/// The current user's Startup folder, when Windows names one.
pub fn startup_folder() -> Option<PathBuf> {
    known_folder(&FOLDERID_Startup)
}

fn folder_entries(folder: &Path, disabled_dir: bool) -> Vec<(String, PathBuf)> {
    let dir = if disabled_dir { folder.join("Disabled") } else { folder.to_path_buf() };
    let Ok(read) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut entries: Vec<(String, PathBuf)> = read
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (!name.eq_ignore_ascii_case("desktop.ini")).then_some((name, entry.path()))
        })
        .collect();
    entries.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    entries
}

/// Every startup entry of the current user, enabled and disabled alike.
pub fn read_entries() -> Vec<StartupEntry> {
    let mut entries = Vec::new();
    let mut seen_run: Vec<String> = Vec::new();
    for (name, kind, bytes) in read_values(RUN_KEY) {
        let Some(command) = value_text(kind, &bytes) else { continue };
        let enabled = !approved_disabled(APPROVED_RUN_KEY, &name);
        if let Some(entry) = StartupEntry::new(name.clone(), command, StartupLocation::CurrentUserRun, enabled) {
            seen_run.push(name.to_lowercase());
            entries.push(entry);
        }
    }
    for (name, kind, bytes) in read_values(BACKUP_KEY) {
        if seen_run.contains(&name.to_lowercase()) {
            continue; // The live Run value wins; the backup is stale.
        }
        let Some(command) = value_text(kind, &bytes) else { continue };
        if let Some(entry) = StartupEntry::new(name, command, StartupLocation::CurrentUserRun, false) {
            entries.push(entry);
        }
    }
    if let Some(folder) = startup_folder() {
        let mut seen_folder: Vec<String> = Vec::new();
        for (name, path) in folder_entries(&folder, false) {
            let enabled = !approved_disabled(APPROVED_FOLDER_KEY, &name);
            if let Some(entry) = StartupEntry::new(
                name.clone(),
                path.to_string_lossy().into_owned(),
                StartupLocation::CurrentUserStartupFolder,
                enabled,
            ) {
                seen_folder.push(name.to_lowercase());
                entries.push(entry);
            }
        }
        for (name, path) in folder_entries(&folder, true) {
            if seen_folder.contains(&name.to_lowercase()) {
                continue;
            }
            if let Some(entry) = StartupEntry::new(
                name,
                path.to_string_lossy().into_owned(),
                StartupLocation::CurrentUserStartupFolder,
                false,
            ) {
                entries.push(entry);
            }
        }
    }
    entries
}

/// A name that is safe to use as a file name inside the Startup folder.
fn safe_file_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['\\', '/', ':'])
}

/// Applies one confirmed intention. Only the current user's own entries are
/// ever written; anything stale or unsafe is refused with the reason.
pub fn apply_toggle(intent: &ToggleIntent) -> Result<(), String> {
    let Some(location) = intent.location else {
        return Err("this entry has no startup location".to_string());
    };
    match location {
        StartupLocation::CurrentUserRun => apply_run_toggle(intent),
        StartupLocation::CurrentUserStartupFolder => apply_folder_toggle(intent),
    }
}

fn apply_run_toggle(intent: &ToggleIntent) -> Result<(), String> {
    if intent.to_enabled {
        if let Some((kind, bytes)) = read_value(BACKUP_KEY, &intent.name) {
            // Move the backed-up value back into Run, exactly as it was.
            write_value(RUN_KEY, &intent.name, kind, &bytes)?;
            delete_value(BACKUP_KEY, &intent.name)?;
            return Ok(());
        }
        if approved_disabled(APPROVED_RUN_KEY, &intent.name) {
            // Task Manager disabled it; enabling clears that note.
            return delete_value(APPROVED_RUN_KEY, &intent.name);
        }
        Err(format!("\"{}\" is no longer in your Run key; nothing was changed", intent.name))
    } else {
        let Some((kind, bytes)) = read_value(RUN_KEY, &intent.name) else {
            return Err(format!("\"{}\" is no longer in your Run key; nothing was changed", intent.name));
        };
        if let Some((_, kept)) = read_value(BACKUP_KEY, &intent.name)
            && kept != bytes
        {
            return Err(format!(
                "a different disabled copy of \"{}\" is already kept; nothing was changed",
                intent.name
            ));
        }
        write_value(BACKUP_KEY, &intent.name, kind, &bytes)?;
        delete_value(RUN_KEY, &intent.name)
    }
}

fn apply_folder_toggle(intent: &ToggleIntent) -> Result<(), String> {
    if !safe_file_name(&intent.name) {
        return Err(format!("\"{}\" is not a file name this tool will move", intent.name));
    }
    let folder = startup_folder().ok_or("your Startup folder could not be found")?;
    let live = folder.join(&intent.name);
    let kept = folder.join("Disabled").join(&intent.name);
    if intent.to_enabled {
        if kept.is_file() {
            if live.exists() {
                return Err(format!("\"{}\" already exists in your Startup folder; nothing was moved", intent.name));
            }
            std::fs::rename(&kept, &live).map_err(|e| format!("the file could not be moved back ({e})"))?;
            return Ok(());
        }
        if live.is_file() && approved_disabled(APPROVED_FOLDER_KEY, &intent.name) {
            return delete_value(APPROVED_FOLDER_KEY, &intent.name);
        }
        Err(format!("\"{}\" is no longer in your Startup folder; nothing was changed", intent.name))
    } else {
        if !live.is_file() {
            return Err(format!("\"{}\" is no longer in your Startup folder; nothing was changed", intent.name));
        }
        let disabled = folder.join("Disabled");
        std::fs::create_dir_all(&disabled).map_err(|e| format!("the Disabled folder could not be made ({e})"))?;
        if kept.exists() {
            return Err(format!("a disabled copy of \"{}\" already exists; nothing was moved", intent.name));
        }
        std::fs::rename(&live, &kept).map_err(|e| format!("the file could not be moved ({e})"))
    }
}

// ---- Services and Boot, read-only -------------------------------------------

fn wide_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: a null-terminated string Windows owns, read while it is valid.
    let len = unsafe { (0..).take_while(|&i| *ptr.add(i) != 0).count() };
    // SAFETY: `len` units up to the terminator.
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) })
}

/// The manufacturer wording for a service binary: Microsoft's own services
/// live under the Windows folder. A heuristic, labelled as such in the
/// window's status line only through "Hide all Microsoft services" doing
/// what it says for those.
fn manufacturer_of(binary_path: &str) -> String {
    let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    let path = binary_path.trim_start_matches('"').to_lowercase();
    if path.starts_with(&system_root.to_lowercase()) {
        "Microsoft Corporation".to_string()
    } else {
        String::new()
    }
}

/// Every Win32 service, for display. Read once when the window opens.
pub fn read_services() -> Vec<ServiceEntry> {
    // SAFETY: the local machine's service manager, enumerate access only.
    let manager = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE) };
    if manager.is_null() {
        log("MSConfig: the service manager could not be opened");
        return Vec::new();
    }
    let mut needed = 0u32;
    let mut returned = 0u32;
    let mut resume = 0u32;
    // SAFETY: measuring call; no buffer yet.
    unsafe {
        EnumServicesStatusExW(
            manager,
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_STATE_ALL,
            null_mut(),
            0,
            &mut needed,
            &mut returned,
            &mut resume,
            null(),
        )
    };
    let mut buffer = vec![0u8; needed.max(1) as usize];
    resume = 0;
    // SAFETY: a buffer of the measured size; the entries and their strings
    // live inside it until it is dropped below.
    let ok = unsafe {
        EnumServicesStatusExW(
            manager,
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_STATE_ALL,
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            &mut needed,
            &mut returned,
            &mut resume,
            null(),
        )
    };
    let mut services = Vec::new();
    if ok != 0 {
        // SAFETY: `returned` entries of this type at the buffer's start.
        let entries = unsafe {
            std::slice::from_raw_parts(buffer.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(), returned as usize)
        };
        for entry in entries {
            let name = wide_string(entry.lpServiceName);
            let display = wide_string(entry.lpDisplayName);
            let running = entry.ServiceStatusProcess.dwCurrentState == SERVICE_RUNNING;
            let (manufacturer, enabled) = service_config(manager, &name);
            services.push(ServiceEntry {
                name: if display.is_empty() { name } else { display },
                manufacturer,
                running,
                enabled,
            });
        }
    } else {
        log("MSConfig: services could not be enumerated");
    }
    // SAFETY: opened above.
    unsafe { CloseServiceHandle(manager) };
    services.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    services
}

/// The manufacturer wording and whether the service is set to start
/// (start type is not Disabled), from its configuration.
fn service_config(manager: SC_HANDLE, name: &str) -> (String, bool) {
    let name_w = wide(name);
    // SAFETY: the manager is open; query access only.
    let service = unsafe { OpenServiceW(manager, name_w.as_ptr(), SERVICE_QUERY_CONFIG) };
    if service.is_null() {
        return (String::new(), false);
    }
    let mut needed = 0u32;
    // SAFETY: measuring call.
    unsafe { QueryServiceConfigW(service, null_mut(), 0, &mut needed) };
    let mut buffer = vec![0u8; needed.max(1) as usize];
    // SAFETY: a buffer of the measured size, holding the config and strings.
    let ok = unsafe {
        QueryServiceConfigW(
            service,
            buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>(),
            buffer.len() as u32,
            &mut needed,
        )
    };
    // SERVICE_DISABLED is 4; every other start type may start.
    let (manufacturer, enabled) = if ok != 0 {
        // SAFETY: the config at the buffer's start, valid while it lives.
        let config = unsafe { &*buffer.as_ptr().cast::<QUERY_SERVICE_CONFIGW>() };
        (manufacturer_of(&wide_string(config.lpBinaryPathName)), config.dwStartType != 4)
    } else {
        (String::new(), false)
    };
    // SAFETY: opened above.
    unsafe { CloseServiceHandle(service) };
    (manufacturer, enabled)
}

/// The boot entry as read from the version values (the BCD is not read or
/// written; the timeout is reported as unknown, 0).
pub fn read_boot() -> BootOptions {
    let read = |value: &str| -> Option<String> {
        let key = wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
        let value_w = wide(value);
        let mut size = 0u32;
        // SAFETY: terminated strings; measuring, then filling.
        unsafe {
            if RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value_w.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut size)
                != ERROR_SUCCESS
            {
                return None;
            }
            let mut data = vec![0u8; size as usize];
            if RegGetValueW(
                HKEY_LOCAL_MACHINE,
                key.as_ptr(),
                value_w.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                data.as_mut_ptr().cast(),
                &mut size,
            ) != ERROR_SUCCESS
            {
                return None;
            }
            value_text(REG_SZ, &data)
        }
    };
    let name = match (read("ProductName"), read("DisplayVersion")) {
        (Some(product), Some(version)) => format!("{product} {version}"),
        (Some(product), None) => product,
        _ => "Windows (version not read)".to_string(),
    };
    BootOptions {
        entries: vec![BootEntry { os_name: name, is_default: true, is_current: true }],
        timeout_seconds: 0,
        safe_boot: false,
    }
}
