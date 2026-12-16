//! The real machine, read through Windows' own APIs: processes from a
//! Toolhelp32 snapshot with CPU times and working sets, the whole machine's
//! CPU from `GetSystemTimes`, memory from `GlobalMemoryStatusEx`, services
//! from the Service Control Manager, and the person's own startup entries
//! from their `Run` key and Startup folder. Everything here only reads,
//! except [`end_process`], which the window calls only after the person
//! confirmed — and never for a critical system process (the window refuses
//! those before this is reached).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::ptr::{null, null_mut};

use bevel_core::task_manager::{
    Group, Process, ProcessState, ServiceRow, Snapshot, StartupRow,
};
use bevel_winkit::log::log;
use bevel_winkit::shell::known_folder;
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, FILETIME, HANDLE, HWND, LPARAM};
use windows_sys::Win32::Security::{
    GetTokenInformation, LookupAccountSidW, SID_NAME_USE, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_READ, REG_EXPAND_SZ, REG_SZ, RegCloseKey, RegEnumValueW, RegOpenKeyExW,
};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, ENUM_SERVICE_STATUS_PROCESSW, EnumServicesStatusExW, OpenSCManagerW, SC_ENUM_PROCESS_INFO,
    SERVICE_RUNNING, SERVICE_STATE_ALL, SERVICE_WIN32,
};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetProcessTimes, GetSystemTimes, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
};
use windows_sys::Win32::UI::Shell::FOLDERID_Startup;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
};

fn filetime(value: FILETIME) -> u64 {
    (u64::from(value.dwHighDateTime) << 32) | u64::from(value.dwLowDateTime)
}

fn wide_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: a null-terminated string Windows owns, read while it is valid.
    let len = unsafe { (0..).take_while(|&i| *ptr.add(i) != 0).count() };
    // SAFETY: `len` units up to the terminator.
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) })
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: a handle this module opened.
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// Keeps the previous reading, so CPU percents are deltas between refreshes.
#[derive(Default)]
pub struct Sampler {
    /// pid -> (creation time, kernel+user time), so a recycled pid is new.
    previous: HashMap<u32, (u64, u64)>,
    /// (idle, kernel, user) at the previous reading.
    previous_system: Option<(u64, u64, u64)>,
    /// Image path -> FileDescription, read once per program.
    descriptions: HashMap<String, String>,
}

impl Sampler {
    pub fn new() -> Sampler {
        Sampler::default()
    }

    /// One reading of the machine and the whole machine's CPU percent.
    pub fn snapshot(&mut self) -> (Snapshot, f32) {
        let (cpu_total, system_delta) = self.system_cpu();
        let windowed = windowed_pids();
        let mut processes = Vec::new();
        let mut now = HashMap::new();
        // SAFETY: a snapshot of the process list; closed below.
        let snapshot = Handle(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) });
        if !snapshot.0.is_null() && snapshot.0 as isize != -1 {
            let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            // SAFETY: the snapshot handle and a sized entry.
            let mut more = unsafe { Process32FirstW(snapshot.0, &mut entry) } != 0;
            while more {
                let pid = entry.th32ProcessID;
                let name = wide_string(entry.szExeFile.as_ptr());
                processes.push(self.process(pid, name, &windowed, system_delta, &mut now));
                // SAFETY: same snapshot and entry.
                more = unsafe { Process32NextW(snapshot.0, &mut entry) } != 0;
            }
        } else {
            log("Task Manager: the process list could not be read");
        }
        self.previous = now;
        let mut snap = Snapshot::new(processes, total_memory());
        snap.services = read_services();
        snap.startup = read_startup();
        (snap, cpu_total)
    }

    fn system_cpu(&mut self) -> (f32, u64) {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        // SAFETY: valid out-pointers.
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
            return (0.0, 0);
        }
        let now = (filetime(idle), filetime(kernel), filetime(user));
        let Some(previous) = self.previous_system.replace(now) else {
            return (0.0, 0);
        };
        let idle_delta = now.0.saturating_sub(previous.0);
        let total_delta = now.1.saturating_sub(previous.1) + now.2.saturating_sub(previous.2);
        if total_delta == 0 {
            return (0.0, 0);
        }
        let busy = total_delta.saturating_sub(idle_delta);
        ((busy as f32 / total_delta as f32 * 100.0).clamp(0.0, 100.0), total_delta)
    }

    fn process(
        &mut self,
        pid: u32,
        name: String,
        windowed: &HashSet<u32>,
        system_delta: u64,
        now: &mut HashMap<u32, (u64, u64)>,
    ) -> Process {
        let mut session = 0u32;
        // SAFETY: a valid out-pointer; failure leaves the session at 0.
        unsafe { ProcessIdToSessionId(pid, &mut session) };
        // SAFETY: query access only; the handle is closed by `Handle`.
        let handle = Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) });
        let (mut cpu, mut memory, mut user, mut description) = (0.0f32, 0u64, String::new(), String::new());
        if !handle.0.is_null() {
            let (mut creation, mut exit, mut kernel, mut user_time) =
                (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            // SAFETY: our query handle and valid out-pointers.
            if unsafe { GetProcessTimes(handle.0, &mut creation, &mut exit, &mut kernel, &mut user_time) } != 0 {
                let created = filetime(creation);
                let total = filetime(kernel) + filetime(user_time);
                now.insert(pid, (created, total));
                if let Some(&(was_created, was_total)) = self.previous.get(&pid)
                    && was_created == created
                    && system_delta > 0
                {
                    cpu = (total.saturating_sub(was_total) as f32 / system_delta as f32 * 100.0).clamp(0.0, 100.0);
                }
            }
            let mut counters = PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
            // SAFETY: our query handle and a sized structure.
            if unsafe { GetProcessMemoryInfo(handle.0, &mut counters, counters.cb) } != 0 {
                memory = counters.WorkingSetSize as u64;
            }
            user = process_user(handle.0);
            if let Some(path) = image_path(handle.0) {
                description = self.description_of(&path);
            }
        }
        if user.is_empty() {
            user = if session == 0 { "SYSTEM".to_string() } else { String::new() };
        }
        let has_window = windowed.contains(&pid);
        let group = if session == 0 || user.eq_ignore_ascii_case("SYSTEM") {
            Group::Windows
        } else if has_window {
            Group::App
        } else {
            Group::Background
        };
        let mut process = Process::new(pid, name, cpu, memory, user, ProcessState::Running, group)
            .with_description(description)
            .with_session(session);
        if has_window {
            process = process.with_window();
        }
        process
    }

    /// The FileDescription from the program's own version information,
    /// cached by path ("" when it has none or cannot be read).
    fn description_of(&mut self, path: &str) -> String {
        if let Some(known) = self.descriptions.get(path) {
            return known.clone();
        }
        let description = file_description(path).unwrap_or_default();
        self.descriptions.insert(path.to_string(), description.clone());
        description
    }
}

fn total_memory() -> u64 {
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: the structure's size is set and the buffer is writable.
    if unsafe { GlobalMemoryStatusEx(&mut status) } != 0 {
        status.ullTotalPhys
    } else {
        0
    }
}

/// Pids owning a visible top-level window with a title: the Applications tab.
fn windowed_pids() -> HashSet<u32> {
    extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> i32 {
        // SAFETY: `lparam` is the set `windowed_pids` passes, alive for the call.
        let pids = unsafe { &mut *(lparam as *mut HashSet<u32>) };
        // SAFETY: a window handle Windows gave the callback.
        unsafe {
            if IsWindowVisible(hwnd) != 0 && GetWindowTextLengthW(hwnd) > 0 {
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid != 0 {
                    pids.insert(pid);
                }
            }
        }
        1
    }
    let mut pids = HashSet::new();
    // SAFETY: the callback and the set it writes to, alive for the call.
    unsafe { EnumWindows(Some(collect), &mut pids as *mut HashSet<u32> as LPARAM) };
    pids
}

fn image_path(handle: HANDLE) -> Option<String> {
    let mut buffer = vec![0u16; 1024];
    let mut len = buffer.len() as u32;
    // SAFETY: our query handle and a buffer sized as told.
    if unsafe { QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut len) } == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buffer[..len as usize]))
}

fn process_user(handle: HANDLE) -> String {
    let mut token: HANDLE = null_mut();
    // SAFETY: our query handle and a valid out-pointer.
    if unsafe { OpenProcessToken(handle, TOKEN_QUERY, &mut token) } == 0 {
        return String::new();
    }
    let token = Handle(token);
    let mut needed = 0u32;
    // SAFETY: measuring call.
    unsafe { GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut needed) };
    let mut buffer = vec![0u8; needed.max(1) as usize];
    // SAFETY: a buffer of the measured size.
    if unsafe { GetTokenInformation(token.0, TokenUser, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut needed) } == 0 {
        return String::new();
    }
    // SAFETY: the TOKEN_USER at the buffer's start, valid while it lives.
    let sid = unsafe { (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    let mut name = vec![0u16; 256];
    let mut name_len = name.len() as u32;
    let mut domain = vec![0u16; 256];
    let mut domain_len = domain.len() as u32;
    let mut use_ = SID_NAME_USE::default();
    // SAFETY: the SID from the token and buffers sized as told.
    if unsafe {
        LookupAccountSidW(
            null(),
            sid,
            name.as_mut_ptr(),
            &mut name_len,
            domain.as_mut_ptr(),
            &mut domain_len,
            &mut use_,
        )
    } == 0
    {
        return String::new();
    }
    String::from_utf16_lossy(&name[..name_len as usize])
}

fn file_description(path: &str) -> Option<String> {
    let path_w = wide(path);
    let mut handle = 0u32;
    // SAFETY: a terminated path and a valid out-pointer.
    let size = unsafe { GetFileVersionInfoSizeW(path_w.as_ptr(), &mut handle) };
    if size == 0 {
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    // SAFETY: a buffer of the measured size.
    if unsafe { GetFileVersionInfoW(path_w.as_ptr(), 0, size, buffer.as_mut_ptr().cast()) } == 0 {
        return None;
    }
    // The first translation (language, code page), then FileDescription in it.
    let mut translation: *mut std::ffi::c_void = null_mut();
    let mut len = 0u32;
    let sub = wide("\\VarFileInfo\\Translation");
    // SAFETY: the version block and valid out-pointers.
    if unsafe { VerQueryValueW(buffer.as_ptr().cast(), sub.as_ptr(), &mut translation, &mut len) } == 0 || len < 4 {
        return None;
    }
    // SAFETY: four bytes of translation inside the block.
    let (language, code_page) = unsafe {
        let words = translation.cast::<u16>();
        (*words, *words.add(1))
    };
    let sub = wide(&format!("\\StringFileInfo\\{language:04x}{code_page:04x}\\FileDescription"));
    let mut text: *mut std::ffi::c_void = null_mut();
    let mut len = 0u32;
    // SAFETY: the version block and valid out-pointers.
    if unsafe { VerQueryValueW(buffer.as_ptr().cast(), sub.as_ptr(), &mut text, &mut len) } == 0 || len == 0 {
        return None;
    }
    // SAFETY: `len` UTF-16 units inside the block.
    let units = unsafe { std::slice::from_raw_parts(text.cast::<u16>(), len as usize) };
    let description = String::from_utf16_lossy(units).trim_end_matches('\0').trim().to_string();
    (!description.is_empty()).then_some(description)
}

/// Every Win32 service, for the Services tab. Read-only.
fn read_services() -> Vec<ServiceRow> {
    // SAFETY: the local machine's service manager, enumerate access only.
    let manager = unsafe { OpenSCManagerW(null(), null(), windows_sys::Win32::System::Services::SC_MANAGER_ENUMERATE_SERVICE) };
    if manager.is_null() {
        return Vec::new();
    }
    let mut needed = 0u32;
    let mut returned = 0u32;
    let mut resume = 0u32;
    // SAFETY: measuring call; no buffer yet.
    unsafe {
        EnumServicesStatusExW(manager, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, null_mut(), 0, &mut needed, &mut returned, &mut resume, null())
    };
    let mut buffer = vec![0u8; needed.max(1) as usize];
    resume = 0;
    // SAFETY: a buffer of the measured size; entries and strings live inside it.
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
            let pid = entry.ServiceStatusProcess.dwProcessId;
            services.push(ServiceRow {
                name: wide_string(entry.lpServiceName),
                pid: (pid != 0).then_some(pid),
                description: wide_string(entry.lpDisplayName),
                running: entry.ServiceStatusProcess.dwCurrentState == SERVICE_RUNNING,
                group: String::new(),
            });
        }
    }
    // SAFETY: opened above.
    unsafe { CloseServiceHandle(manager) };
    services.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    services
}

/// The person's own startup entries (Run key, backup of disabled ones,
/// Startup folder and its Disabled subfolder), for the Startup tab. The
/// same places MSConfig reads; changing them lives there.
fn read_startup() -> Vec<StartupRow> {
    let mut rows: Vec<StartupRow> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (key, enabled) in [
        ("Software\\Microsoft\\Windows\\CurrentVersion\\Run", true),
        ("Software\\BevelFrutivia\\MsConfig\\DisabledRun", false),
    ] {
        for name in run_value_names(key) {
            if seen.contains(&name.to_lowercase()) {
                continue;
            }
            seen.push(name.to_lowercase());
            let enabled = enabled && !approved_disabled(&name);
            rows.push(StartupRow { name, publisher: String::new(), enabled, impact: "Not measured".to_string() });
        }
    }
    if let Some(folder) = known_folder(&FOLDERID_Startup) {
        for (dir, enabled) in [(folder.clone(), true), (folder.join("Disabled"), false)] {
            for name in folder_file_names(&dir) {
                if seen.contains(&name.to_lowercase()) {
                    continue;
                }
                seen.push(name.to_lowercase());
                rows.push(StartupRow {
                    name: name.strip_suffix(".lnk").unwrap_or(&name).to_string(),
                    publisher: String::new(),
                    enabled,
                    impact: "Not measured".to_string(),
                });
            }
        }
    }
    rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    rows
}

/// Whether Task Manager's StartupApproved note disables this Run entry.
fn approved_disabled(name: &str) -> bool {
    let key_path = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
    let mut handle = null_mut();
    // SAFETY: a terminated path and a valid out-pointer.
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key_path.as_ptr(), 0, KEY_READ, &mut handle) } != ERROR_SUCCESS {
        return false;
    }
    let mut found = false;
    let mut index = 0;
    loop {
        let mut value_name = vec![0u16; 512];
        let mut name_len = value_name.len() as u32;
        let mut kind = 0u32;
        let mut data = [0u8; 16];
        let mut data_len = data.len() as u32;
        // SAFETY: buffers sized as told.
        let status = unsafe {
            RegEnumValueW(handle, index, value_name.as_mut_ptr(), &mut name_len, null_mut(), &mut kind, data.as_mut_ptr(), &mut data_len)
        };
        if status != ERROR_SUCCESS {
            break;
        }
        let value = String::from_utf16_lossy(&value_name[..name_len as usize]);
        if value.eq_ignore_ascii_case(name) {
            found = data.first().is_some_and(|flags| flags & 1 == 1);
            break;
        }
        index += 1;
    }
    // SAFETY: opened above.
    unsafe { RegCloseKey(handle) };
    found
}

/// The names of the text values under a Run-style key.
fn run_value_names(path: &str) -> Vec<String> {
    let path_w = wide(path);
    let mut handle = null_mut();
    // SAFETY: a terminated path and a valid out-pointer.
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path_w.as_ptr(), 0, KEY_READ, &mut handle) } != ERROR_SUCCESS {
        return Vec::new();
    }
    let mut names = Vec::new();
    let mut index = 0;
    loop {
        let mut name = vec![0u16; 512];
        let mut name_len = name.len() as u32;
        let mut kind = 0u32;
        let mut data_len = 0u32;
        // SAFETY: buffers sized as told; the data is only measured.
        let status = unsafe {
            RegEnumValueW(handle, index, name.as_mut_ptr(), &mut name_len, null_mut(), &mut kind, null_mut(), &mut data_len)
        };
        if status != ERROR_SUCCESS && data_len == 0 {
            break;
        }
        if kind == REG_SZ || kind == REG_EXPAND_SZ {
            let name = String::from_utf16_lossy(&name[..name_len as usize]);
            if !name.is_empty() {
                names.push(name);
            }
        }
        index += 1;
        if status != ERROR_SUCCESS && status != windows_sys::Win32::Foundation::ERROR_MORE_DATA {
            break;
        }
    }
    // SAFETY: opened above.
    unsafe { RegCloseKey(handle) };
    names
}

fn folder_file_names(dir: &PathBuf) -> Vec<String> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    read.filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.eq_ignore_ascii_case("desktop.ini"))
        .collect()
}

/// Ends `pid`, with the person's own privileges. The window has already
/// confirmed with the person and refused critical system processes; this
/// also refuses our own process. The error is Windows' error number.
pub fn end_process(pid: u32) -> Result<(), u32> {
    // SAFETY: a plain query about this process.
    if pid == unsafe { GetCurrentProcessId() } {
        return Err(5); // ERROR_ACCESS_DENIED: not ourselves.
    }
    // SAFETY: terminate access only; the handle is closed by `Handle`.
    let handle = Handle(unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) });
    if handle.0.is_null() {
        // SAFETY: the last error of the call above.
        return Err(unsafe { windows_sys::Win32::Foundation::GetLastError() });
    }
    // SAFETY: our terminate handle; exit code 1, as Task Manager's end does.
    if unsafe { TerminateProcess(handle.0, 1) } == 0 {
        // SAFETY: the last error of the call above.
        return Err(unsafe { windows_sys::Win32::Foundation::GetLastError() });
    }
    Ok(())
}
