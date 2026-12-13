//! Windows' own Recycle Bin, read and changed only through the shell's documented namespace: the
//! Recycle Bin's folder object (`CSIDL_BITBUCKET`), its items' details (`IShellFolder2::
//! GetDetailsEx`) and the shell's own verbs on its items (`undelete` = Restore, `delete` = delete
//! for good), and `SHEmptyRecycleBinW` for Empty Recycle Bin. Nothing here reads the
//! `$Recycle.Bin` folders or their index files (`BinWatch` only asks Windows to say when something
//! in them changed), and nothing deletes or moves a file itself.
//!
//! An item is known by the shell's own identity for it: its parsing name (`SHGDN_FORPARSING`, the
//! Recycle Bin's own name for that one deleted item, unique however many items share a display
//! name), kept with the prefix `ID_PREFIX` so that no code that takes an id for a path can ever
//! open, copy or delete it as a file. A command is carried out only on the items whose identity is
//! still in the Recycle Bin when it runs; if any is gone, the whole command is refused.
//!
//! Every call here is made off the window's thread (the folder program's reading threads and its
//! file jobs, `file_ops::on_thread`), with COM made usable on that thread.

use std::ffi::c_void;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{FILETIME, HWND, PROPERTYKEY};
use windows_sys::core::BOOL;
use windows_sys::Win32::Storage::FileSystem::FileTimeToLocalFileTime;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Variant::{VARIANT, VariantClear};
use windows_sys::Win32::UI::Shell::Common::{ITEMIDLIST, STRRET};
use windows_sys::Win32::UI::Shell::{
    CMF_NORMAL, CMINVOKECOMMANDINFO, CSIDL_BITBUCKET, SHCONTF_FOLDERS, SHCONTF_INCLUDEHIDDEN, SHCONTF_NONFOLDERS, SHGDN_FORPARSING,
    SHGDN_INFOLDER, SHGetDesktopFolder, SHGetFolderLocation, StrRetToBufW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreatePopupMenu, DestroyMenu, HMENU};
use windows_sys::core::{GUID, HRESULT};

use crate::com::{method, release};
use crate::log::log;

/// Every Recycle Bin item's id begins so: an id is never a path any file code would act on.
pub const ID_PREFIX: &str = "::recycled::";

/// The Recycle Bin's own place id (the desktop's and the folder program's).
pub const BIN_ID: &str = "::recycle-bin";

/// One item of the Recycle Bin, as the shell describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinItem {
    /// `ID_PREFIX` + the shell's parsing name for the item.
    pub id: String,
    /// Its name as the Recycle Bin shows it (Explorer's rule for extensions).
    pub name: String,
    /// The folder it was deleted from (the "Original Location" column).
    pub origin: String,
    /// When it was deleted, a FILETIME in local time (0: not known).
    pub deleted: u64,
    /// Its size in bytes (a folder: as the shell gives it, often 0).
    pub size: u64,
    pub folder: bool,
    /// The shell's own type name for it (the look may give its own instead).
    pub type_text: String,
    /// Its file's ending, lower case, without the dot (empty for a folder or none).
    pub extension: String,
}

impl BinItem {
    /// The shell's parsing name inside the id.
    pub fn parsing_name(&self) -> &str {
        parsing_of(&self.id).unwrap_or("")
    }
}

/// The mark between an id's parsing name and its Date Deleted: `|` is never in a path, so the
/// name ends at the last one.
const TIME_MARK: char = '|';

/// An item's id: `ID_PREFIX`, the shell's parsing name and, when the shell gave it, its Date
/// Deleted (a FILETIME), so a parsing name freed by a restore and given to an item deleted later
/// is another identity (the review of 2026-12-06, finding 6).
pub fn id_of(parsing: &str, deleted: u64) -> String {
    if deleted == 0 { format!("{ID_PREFIX}{parsing}") } else { format!("{ID_PREFIX}{parsing}{TIME_MARK}{deleted}") }
}

/// The parsing name an id holds, if it is a Recycle Bin item's id.
pub fn parsing_of(id: &str) -> Option<&str> {
    let rest = id.strip_prefix(ID_PREFIX)?;
    Some(match rest.rsplit_once(TIME_MARK) {
        Some((name, time)) if !time.is_empty() && time.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => rest,
    })
}

/// The Date Deleted an id holds (None: the shell gave none when it was read).
pub fn deleted_of(id: &str) -> Option<u64> {
    let rest = id.strip_prefix(ID_PREFIX)?;
    let (_, time) = rest.rsplit_once(TIME_MARK)?;
    time.parse().ok().filter(|&t| t != 0)
}

/// Whether an item now in the Recycle Bin (its parsing name and Date Deleted, 0 when not known) is
/// the one `id` names: the same parsing name, and the same Date Deleted where both are known.
pub fn same_item(id: &str, parsing: &str, deleted: u64) -> bool {
    parsing_of(id).is_some_and(|p| p.eq_ignore_ascii_case(parsing))
        && match deleted_of(id) {
            Some(t) if deleted != 0 => t == deleted,
            _ => true,
        }
}

/// Whether `id` is a Recycle Bin item's.
pub fn is_bin_item(id: &str) -> bool {
    id.starts_with(ID_PREFIX)
}

const IID_SHELL_FOLDER: GUID = GUID::from_u128(0x000214E6_0000_0000_C000_000000000046);
const IID_SHELL_FOLDER2: GUID = GUID::from_u128(0x93F2F68C_1D1B_11D3_A30E_00C04F79ABD1);
const IID_CONTEXT_MENU: GUID = GUID::from_u128(0x000214E4_0000_0000_C000_000000000046);
/// IUnknown's QueryInterface; IShellFolder's EnumObjects, BindToObject, GetAttributesOf,
/// GetUIObjectOf, GetDisplayNameOf; IShellFolder2's GetDetailsEx; IEnumIDList's Next;
/// IContextMenu's QueryContextMenu and InvokeCommand.
const QUERY_INTERFACE: usize = 0;
const ENUM_OBJECTS: usize = 4;
const BIND_TO_OBJECT: usize = 5;
const GET_ATTRIBUTES_OF: usize = 9;
const GET_UI_OBJECT_OF: usize = 10;
const GET_DISPLAY_NAME_OF: usize = 11;
const GET_DETAILS_EX: usize = 17;
const NEXT: usize = 3;
const QUERY_CONTEXT_MENU: usize = 3;
const INVOKE_COMMAND: usize = 4;
type QueryInterface = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type EnumObjects = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *mut *mut c_void) -> HRESULT;
type BindToObject = unsafe extern "system" fn(*mut c_void, *const ITEMIDLIST, *mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type GetAttributesOf = unsafe extern "system" fn(*mut c_void, u32, *const *const ITEMIDLIST, *mut u32) -> HRESULT;
type GetUiObjectOf =
    unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *const *const ITEMIDLIST, *const GUID, *mut u32, *mut *mut c_void) -> HRESULT;
type GetDisplayNameOf = unsafe extern "system" fn(*mut c_void, *const ITEMIDLIST, u32, *mut STRRET) -> HRESULT;
type GetDetailsEx = unsafe extern "system" fn(*mut c_void, *const ITEMIDLIST, *const PROPERTYKEY, *mut VARIANT) -> HRESULT;
type Next = unsafe extern "system" fn(*mut c_void, u32, *mut *mut ITEMIDLIST, *mut u32) -> HRESULT;
type QueryContextMenu = unsafe extern "system" fn(*mut c_void, HMENU, u32, u32, u32, u32) -> HRESULT;
type InvokeCommand = unsafe extern "system" fn(*mut c_void, *const CMINVOKECOMMANDINFO) -> HRESULT;

/// SFGAO_FOLDER (Win32::System::SystemServices, a feature this crate does not take for one value).
const SFGAO_FOLDER: u32 = 0x2000_0000;
/// CMINVOKECOMMANDINFO's mask: the work done before InvokeCommand returns (so a file job counts
/// until it is done).
const CMIC_MASK_NOASYNC: u32 = 0x0000_0100;

/// The Recycle Bin's own columns, as the shell documents them (shell's SCID_OriginalLocation and
/// SCID_DateDeleted: FMTID_Displaced, pids 2 and 3), and the system's Size and Item Type Text.
const KEY_ORIGIN: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9B174B33_40FF_11D2_A27E_00C04FC30871), pid: 2 };
const KEY_DELETED: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9B174B33_40FF_11D2_A27E_00C04FC30871), pid: 3 };
const KEY_SIZE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xB725F130_47EF_101A_A5F1_02608C9EEBAC), pid: 12 };
const KEY_TYPE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xB725F130_47EF_101A_A5F1_02608C9EEBAC), pid: 4 };

/// VARIANT types read here.
const VT_I4: u16 = 3;
const VT_DATE: u16 = 7;
const VT_BSTR: u16 = 8;
const VT_UI4: u16 = 19;
const VT_I8: u16 = 20;
const VT_UI8: u16 = 21;
const VT_FILETIME: u16 = 64;

/// The Recycle Bin's shell folder (an IShellFolder reference the caller releases), or null.
///
/// # Safety
/// COM must be usable on the calling thread.
unsafe fn open_bin() -> *mut c_void {
    // SAFETY: documented calls through their tables; every reference made here is let go or
    // handed back.
    unsafe {
        let mut desktop: *mut c_void = null_mut();
        if SHGetDesktopFolder(&mut desktop) < 0 || desktop.is_null() {
            return null_mut();
        }
        let mut pidl: *mut ITEMIDLIST = null_mut();
        let mut bin: *mut c_void = null_mut();
        if SHGetFolderLocation(null_mut(), CSIDL_BITBUCKET as i32, null_mut(), 0, &mut pidl) >= 0 && !pidl.is_null() {
            method::<BindToObject>(desktop, BIND_TO_OBJECT)(desktop, pidl, null_mut(), &IID_SHELL_FOLDER, &mut bin);
            CoTaskMemFree(pidl as *const c_void);
        }
        release(desktop);
        bin
    }
}

/// A STRRET as text.
///
/// # Safety
/// `name` must come from GetDisplayNameOf for `child`.
unsafe fn text_of(name: &mut STRRET, child: *const ITEMIDLIST) -> Option<String> {
    let mut buf = [0u16; 1024];
    // SAFETY: as the caller promises; the buffer's length is given.
    if unsafe { StrRetToBufW(name, child, buf.as_mut_ptr(), buf.len() as u32) } < 0 {
        return None;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

/// How a listing of the Recycle Bin's items ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// IEnumIDList::Next said there is nothing more (S_FALSE with no item).
    AtTheEnd,
    /// Next answered an error, or S_OK without an item: the list stopped part-way.
    Broken(HRESULT),
}

/// A listing split into the items with a parsing name, the items without one (to be let go), and
/// whether the list was read whole: it ended normally and every item had a name (an outside review
/// of 2026-12-12, fifth round, item 1: an error from Next was taken for the end of the list and an
/// item whose name could not be read was left out, so two short lists could agree and Yes emptied
/// the items neither had named).
pub fn sort_listing<T>(items: Vec<(T, Option<String>)>, ended: Ended) -> (Vec<(T, String)>, Vec<T>, bool) {
    let mut named = Vec::with_capacity(items.len());
    let mut nameless = Vec::new();
    for (t, p) in items {
        match p.filter(|p| !p.is_empty()) {
            Some(p) => named.push((t, p)),
            None => nameless.push(t),
        }
    }
    let whole = ended == Ended::AtTheEnd && nameless.is_empty();
    (named, nameless, whole)
}

/// How much of a listing a reader needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Need {
    /// What could be read (a window's display: an item the shell cannot name is left out, as before).
    WhatCanBeRead,
    /// All of it or nothing (Empty Recycle Bin's question and its Yes, Restore and delete for good).
    Whole,
}

/// Every child of the Recycle Bin with its parsing name: the item lists are the caller's to free.
/// With `Need::Whole`, None unless the list was read whole.
///
/// # Safety
/// `bin` must be the Recycle Bin's live IShellFolder.
unsafe fn children(bin: *mut c_void, need: Need) -> Option<Vec<(*mut ITEMIDLIST, String)>> {
    // SAFETY: as the caller promises.
    unsafe {
        let mut list: *mut c_void = null_mut();
        let flags = (SHCONTF_FOLDERS | SHCONTF_NONFOLDERS | SHCONTF_INCLUDEHIDDEN) as u32;
        let hr = method::<EnumObjects>(bin, ENUM_OBJECTS)(bin, null_mut(), flags, &mut list);
        if hr < 0 {
            return None;
        }
        // S_FALSE with no list: an empty Recycle Bin.
        if list.is_null() {
            return Some(Vec::new());
        }
        let mut items = Vec::new();
        let ended = loop {
            let mut child: *mut ITEMIDLIST = null_mut();
            let mut got = 0u32;
            let hr = method::<Next>(list, NEXT)(list, 1, &mut child, &mut got);
            if hr == 1 && (got == 0 || child.is_null()) {
                break Ended::AtTheEnd;
            }
            if hr < 0 || got == 0 || child.is_null() {
                if !child.is_null() {
                    CoTaskMemFree(child as *const c_void);
                }
                break Ended::Broken(hr);
            }
            let mut name = STRRET::default();
            let parsed = if method::<GetDisplayNameOf>(bin, GET_DISPLAY_NAME_OF)(bin, child, SHGDN_FORPARSING, &mut name) >= 0 {
                text_of(&mut name, child)
            } else {
                None
            };
            items.push((child, parsed));
        };
        release(list);
        let (named, nameless, whole) = sort_listing(items, ended);
        for c in nameless {
            CoTaskMemFree(c as *const c_void);
        }
        if !whole {
            log(&format!(
                "Recycle Bin: its list was not read whole ({}){}",
                match ended {
                    Ended::AtTheEnd => "an item without a name".to_string(),
                    Ended::Broken(hr) => format!("stopped part-way, 0x{hr:08X}"),
                },
                if need == Need::Whole { "; not used" } else { "; shown as far as read" }
            ));
            if need == Need::Whole {
                for (c, _) in named {
                    CoTaskMemFree(c as *const c_void);
                }
                return None;
            }
        }
        Some(named)
    }
}

/// A VARIANT's text, if it holds one.
fn variant_text(v: &VARIANT) -> Option<String> {
    // SAFETY: the union member read is the one its type names.
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        if inner.vt != VT_BSTR || inner.Anonymous.bstrVal.is_null() {
            return None;
        }
        let p = inner.Anonymous.bstrVal;
        let len = windows_sys::Win32::Foundation::SysStringLen(p) as usize;
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)))
    }
}

/// A VARIANT's number, if it holds one.
fn variant_number(v: &VARIANT) -> Option<u64> {
    // SAFETY: the union member read is the one its type names.
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        match inner.vt {
            VT_UI8 | VT_I8 => Some(inner.Anonymous.ullVal),
            VT_UI4 | VT_I4 => Some(u64::from(inner.Anonymous.lVal as u32)),
            _ => None,
        }
    }
}

/// A VARIANT's time as a local FILETIME. The shell gives Date Deleted as a VT_DATE in UTC (tried
/// on this PC: five hours off local time otherwise), a VT_FILETIME is in UTC too.
fn variant_time(v: &VARIANT) -> Option<u64> {
    // SAFETY: the union member read is the one its type names; plain conversions.
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        match inner.vt {
            VT_DATE | VT_FILETIME => {
                let utc = if inner.vt == VT_DATE { ole_date_to_filetime(inner.Anonymous.date)? } else { inner.Anonymous.ullVal };
                let ft = FILETIME { dwLowDateTime: utc as u32, dwHighDateTime: (utc >> 32) as u32 };
                let mut local = FILETIME::default();
                (FileTimeToLocalFileTime(&ft, &mut local) != 0)
                    .then(|| (u64::from(local.dwHighDateTime) << 32) | u64::from(local.dwLowDateTime))
            }
            _ => None,
        }
    }
}

/// An OLE automation date (days since 1899-12-30, the fraction the time of day; never before it
/// here) as a FILETIME (100 ns steps since 1601-01-01, 109,205 days earlier), to the millisecond.
pub fn ole_date_to_filetime(date: f64) -> Option<u64> {
    if !date.is_finite() || date < 0.0 {
        return None;
    }
    let ms = ((date + 109_205.0) * 86_400_000.0).round();
    Some(ms as u64 * 10_000)
}

/// One detail of `child` by its key, handed to `f`.
///
/// # Safety
/// `folder2` must be the Recycle Bin's live IShellFolder2 and `child` one of its item lists.
unsafe fn detail<T>(folder2: *mut c_void, child: *const ITEMIDLIST, key: &PROPERTYKEY, f: impl FnOnce(&VARIANT) -> Option<T>) -> Option<T> {
    // SAFETY: as the caller promises; the VARIANT is cleared after it is read.
    unsafe {
        let mut v = VARIANT::default();
        if method::<GetDetailsEx>(folder2, GET_DETAILS_EX)(folder2, child, key, &mut v) < 0 {
            return None;
        }
        let out = f(&v);
        VariantClear(&mut v);
        out
    }
}

/// A file's ending from the parsing name (the item's own file in the Recycle Bin keeps it).
pub fn ending_of(parsing: &str) -> String {
    let name = parsing.rsplit(['\\', '/']).next().unwrap_or("");
    match name.rfind('.') {
        Some(k) if k > 0 && k + 1 < name.len() => name[k + 1..].to_lowercase(),
        _ => String::new(),
    }
}

/// Everything in the Recycle Bin now that the shell could describe, for a window to show. `None`
/// when the Recycle Bin could not be read at all (a reader then keeps what it showed). Off the
/// window's thread. Never the ground for deleting anything: that is `read_whole`.
pub fn read() -> Option<Vec<BinItem>> {
    read_as(Need::WhatCanBeRead)
}

/// Everything in the Recycle Bin now, read whole, or None: the list stopped part-way or an item
/// could not be named (Empty Recycle Bin's question and its Yes go only by this).
pub fn read_whole() -> Option<Vec<BinItem>> {
    read_as(Need::Whole)
}

fn read_as(need: Need) -> Option<Vec<BinItem>> {
    crate::com::init();
    // SAFETY: COM objects through their documented tables; every reference and item list made
    // here is let go before the return.
    unsafe {
        let bin = open_bin();
        if bin.is_null() {
            log("Recycle Bin: its shell folder could not be opened");
            return None;
        }
        let mut folder2: *mut c_void = null_mut();
        method::<QueryInterface>(bin, QUERY_INTERFACE)(bin, &IID_SHELL_FOLDER2, &mut folder2);
        let Some(kids) = children(bin, need) else {
            if !folder2.is_null() {
                release(folder2);
            }
            release(bin);
            log("Recycle Bin: its items could not be listed");
            return None;
        };
        let mut out = Vec::with_capacity(kids.len());
        for (child, parsing) in kids {
            let c = child as *const ITEMIDLIST;
            let mut name = STRRET::default();
            let shown = if method::<GetDisplayNameOf>(bin, GET_DISPLAY_NAME_OF)(bin, c, SHGDN_INFOLDER, &mut name) >= 0 {
                text_of(&mut name, c)
            } else {
                None
            };
            let mut attributes = SFGAO_FOLDER;
            let folder = method::<GetAttributesOf>(bin, GET_ATTRIBUTES_OF)(bin, 1, &c, &mut attributes) >= 0 && attributes & SFGAO_FOLDER != 0;
            let (origin, deleted, size, type_text) = if folder2.is_null() {
                (String::new(), 0, 0, String::new())
            } else {
                (
                    detail(folder2, c, &KEY_ORIGIN, variant_text).unwrap_or_default(),
                    detail(folder2, c, &KEY_DELETED, variant_time).unwrap_or(0),
                    detail(folder2, c, &KEY_SIZE, variant_number).unwrap_or(0),
                    detail(folder2, c, &KEY_TYPE, variant_text).unwrap_or_default(),
                )
            };
            let extension = if folder { String::new() } else { ending_of(&parsing) };
            out.push(BinItem {
                id: id_of(&parsing, deleted),
                name: shown.unwrap_or_default(),
                origin,
                deleted,
                size,
                folder,
                type_text,
                extension,
            });
            CoTaskMemFree(child as *const c_void);
        }
        if !folder2.is_null() {
            release(folder2);
        }
        release(bin);
        Some(out)
    }
}

/// What a command on Recycle Bin items did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Carried out on every item named: none of them is in the Recycle Bin any more (Restore,
    /// Delete), or Windows took the command (Properties).
    Done(HRESULT),
    /// One or more of the items named are no longer in the Recycle Bin (restored, deleted or
    /// emptied elsewhere meanwhile): nothing was done.
    Gone { asked: usize, found: usize },
    /// The person stopped it in one of Windows' own windows (Cancel in its progress window, No or
    /// Cancel in Confirm File Replace): `left` of the items named are still in the Recycle Bin.
    Cancelled { left: usize },
    /// Windows answered with an error (`hr`, 0 when only the reading failed): nothing was done,
    /// or not all of it.
    Failed(HRESULT),
    /// Nothing was named.
    Nothing,
}

/// The HRESULTs of a cancel: ERROR_CANCELLED as an HRESULT, the copy engine's "user cancelled".
const CANCELLED: [HRESULT; 2] = [0x8007_04C7_u32 as HRESULT, 0x8027_0000_u32 as HRESULT];

/// What a command really did, from Windows' answer `hr`, whether its machinery said an operation
/// was aborted, and how many of the items named are still in the Recycle Bin after it (`left`,
/// None: not read again). Never "done" while an item named is still there (the review of
/// 2026-12-06, finding 4).
pub fn outcome_of(hr: HRESULT, aborted: bool, left: Option<usize>) -> Outcome {
    if CANCELLED.contains(&hr) || aborted {
        return Outcome::Cancelled { left: left.unwrap_or(0) };
    }
    if hr < 0 {
        return Outcome::Failed(hr);
    }
    match left {
        // Windows took it, and something named stayed: the person said No to Windows' own
        // question for it (Confirm File Replace), or it could not be done without a word.
        Some(n) if n > 0 => Outcome::Cancelled { left: n },
        _ => Outcome::Done(hr),
    }
}

/// Restore (the shell's `undelete` verb: each item back to its original place; Windows makes a
/// folder that is gone again and asks before a file that took the name is replaced). `owner`: the
/// window Windows' own windows (Confirm File Replace, an error) belong to, so they cannot fall
/// behind it.
pub fn restore(ids: &[String], owner: usize) -> Outcome {
    act(ids, Work::Verb(b"undelete\0"), owner)
}

/// Delete for good, after the look's own question: Windows' file machinery (`IFileOperation`'s
/// DeleteItems on the items' own data object, without FOF_ALLOWUNDO, with FOF_NOCONFIRMATION so
/// Windows does not ask a second time; its progress window and its error messages stay, owned by
/// `owner`). The shell's own `delete` verb was tried first: it asks Windows' own question whatever
/// the caller says (CMIC_MASK_FLAG_NO_UI is not honoured). This deletes the items for good.
pub fn delete_for_good(ids: &[String], owner: usize) -> Outcome {
    act(ids, Work::DeleteForGood, owner)
}

/// Windows' own Properties of the items (the shell's `properties` verb on them).
pub fn properties(ids: &[String], owner: usize) -> Outcome {
    act(ids, Work::Verb(b"properties\0"), owner)
}

/// What `act` does with the items once they are all found.
enum Work {
    Verb(&'static [u8]),
    DeleteForGood,
}

const CLSID_FILE_OPERATION: GUID = GUID::from_u128(0x3AD05575_8857_4850_9277_11B85BDB8E09);
const IID_FILE_OPERATION: GUID = GUID::from_u128(0x947AAB5F_0A5C_4C13_B4D6_4BF7836FC9F8);
const IID_DATA_OBJECT: GUID = GUID::from_u128(0x0000010E_0000_0000_C000_000000000046);
/// IFileOperation's SetOperationFlags, SetOwnerWindow, DeleteItems, PerformOperations,
/// GetAnyOperationsAborted.
const SET_OPERATION_FLAGS: usize = 5;
const SET_OWNER_WINDOW: usize = 9;
const DELETE_ITEMS: usize = 19;
const PERFORM_OPERATIONS: usize = 21;
const GET_ANY_OPERATIONS_ABORTED: usize = 22;
type SetOperationFlags = unsafe extern "system" fn(*mut c_void, u32) -> HRESULT;
type SetOwnerWindow = unsafe extern "system" fn(*mut c_void, HWND) -> HRESULT;
type DeleteItems = unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT;
type PerformOperations = unsafe extern "system" fn(*mut c_void) -> HRESULT;
type GetAnyOperationsAborted = unsafe extern "system" fn(*mut c_void, *mut BOOL) -> HRESULT;
/// FOF_NOCONFIRMATION (Windows' own question: Bevel95 asked the look's), FOF_NOCONFIRMMKDIR.
const DELETE_FLAGS: u32 = 0x0010 | 0x0200;

/// The items (`picked`, children of `bin`) deleted for good through IFileOperation, its windows
/// owned by `owner`: Windows' answer and whether an operation was aborted (Cancel in its progress
/// window).
///
/// # Safety
/// `bin` must be the Recycle Bin's live IShellFolder and `picked` its children.
unsafe fn delete_items(bin: *mut c_void, picked: &[*const ITEMIDLIST], owner: usize) -> (HRESULT, bool) {
    use windows_sys::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    // SAFETY: as the caller promises; every reference made here is let go.
    unsafe {
        let mut data: *mut c_void = null_mut();
        let hr = method::<GetUiObjectOf>(bin, GET_UI_OBJECT_OF)(bin, null_mut(), picked.len() as u32, picked.as_ptr(), &IID_DATA_OBJECT, null_mut(), &mut data);
        if hr < 0 || data.is_null() {
            return (if hr < 0 { hr } else { -1 }, false);
        }
        let mut op: *mut c_void = null_mut();
        let hr = CoCreateInstance(&CLSID_FILE_OPERATION, null_mut(), CLSCTX_ALL, &IID_FILE_OPERATION, &mut op);
        if hr < 0 || op.is_null() {
            release(data);
            return (if hr < 0 { hr } else { -1 }, false);
        }
        let mut hr = method::<SetOperationFlags>(op, SET_OPERATION_FLAGS)(op, DELETE_FLAGS);
        if hr >= 0 && owner != 0 {
            method::<SetOwnerWindow>(op, SET_OWNER_WINDOW)(op, owner as HWND);
        }
        if hr >= 0 {
            hr = method::<DeleteItems>(op, DELETE_ITEMS)(op, data);
        }
        if hr >= 0 {
            hr = method::<PerformOperations>(op, PERFORM_OPERATIONS)(op);
        }
        let mut aborted: BOOL = 0;
        method::<GetAnyOperationsAborted>(op, GET_ANY_OPERATIONS_ABORTED)(op, &mut aborted);
        release(op);
        release(data);
        (hr, aborted != 0)
    }
}

/// Which of `wanted` (ids) are among `present` (parsing names and Date Deleted): `Some` with the
/// index in `present` of each, in `wanted`'s order, only when every one is there (an item gone
/// refuses the whole command).
pub fn all_present(wanted: &[&str], present: &[(&str, u64)]) -> Option<Vec<usize>> {
    let mut out = Vec::new();
    for w in wanted {
        let at = present.iter().position(|(p, t)| same_item(w, p, *t))?;
        if !out.contains(&at) {
            out.push(at);
        }
    }
    Some(out)
}

fn act(ids: &[String], work: Work, owner: usize) -> Outcome {
    let changes = !matches!(work, Work::Verb(v) if v == b"properties\0");
    let outcome = act_now(ids, work, owner);
    // The program's after-change hook (its windows read again), as after every file command; also
    // after a part was done before a cancel or an error.
    if changes && !matches!(outcome, Outcome::Gone { .. } | Outcome::Nothing) {
        crate::file_ops::changed();
    }
    // Every Recycle Bin window of this program reads again, whatever Windows' notices say (the hook
    // above pokes them; a refusal too: something else changed the Recycle Bin meanwhile).
    if changes && matches!(outcome, Outcome::Gone { .. } | Outcome::Nothing) {
        poke();
    }
    outcome
}

/// Every child of the Recycle Bin with its parsing name and Date Deleted (0: not given).
///
/// # Safety
/// `bin` must be the Recycle Bin's live IShellFolder; the item lists are the caller's to free.
unsafe fn children_dated(bin: *mut c_void) -> Option<Vec<(*mut ITEMIDLIST, String, u64)>> {
    // SAFETY: as the caller promises; the IShellFolder2 asked for here is let go.
    unsafe {
        let kids = children(bin, Need::Whole)?;
        let mut folder2: *mut c_void = null_mut();
        method::<QueryInterface>(bin, QUERY_INTERFACE)(bin, &IID_SHELL_FOLDER2, &mut folder2);
        let out = kids
            .into_iter()
            .map(|(c, p)| {
                let t = if folder2.is_null() { 0 } else { detail(folder2, c, &KEY_DELETED, variant_time).unwrap_or(0) };
                (c, p, t)
            })
            .collect();
        if !folder2.is_null() {
            release(folder2);
        }
        Some(out)
    }
}

/// How many of `ids` are in the Recycle Bin now (None: it could not be read).
fn still_there(ids: &[String]) -> Option<usize> {
    // SAFETY: COM objects through their documented tables; every reference and item list is let go.
    unsafe {
        let bin = open_bin();
        if bin.is_null() {
            return None;
        }
        let kids = children_dated(bin);
        release(bin);
        let kids = kids?;
        let n = ids.iter().filter(|id| kids.iter().any(|(_, p, t)| same_item(id, p, *t))).count();
        for (c, ..) in kids {
            CoTaskMemFree(c as *const c_void);
        }
        Some(n)
    }
}

fn act_now(ids: &[String], work: Work, owner: usize) -> Outcome {
    let wanted: Vec<&str> = ids.iter().map(String::as_str).filter(|i| is_bin_item(i)).collect();
    if wanted.is_empty() {
        return Outcome::Nothing;
    }
    crate::com::init();
    let word = match work {
        Work::Verb(verb) => String::from_utf8_lossy(&verb[..verb.len() - 1]).into_owned(),
        Work::DeleteForGood => "delete for good".to_string(),
    };
    // SAFETY: COM objects through their documented tables; every reference, item list and menu
    // made here is let go.
    let (outcome, check) = unsafe {
        let bin = open_bin();
        if bin.is_null() {
            log(&format!("Recycle Bin {word}: its shell folder could not be opened; nothing done"));
            return Outcome::Failed(0);
        }
        let Some(kids) = children_dated(bin) else {
            release(bin);
            log(&format!("Recycle Bin {word}: its items could not be listed; nothing done"));
            return Outcome::Failed(0);
        };
        let present: Vec<(&str, u64)> = kids.iter().map(|(_, p, t)| (p.as_str(), *t)).collect();
        let result = match all_present(&wanted, &present) {
            None => {
                let found = wanted.iter().filter(|w| present.iter().any(|(p, t)| same_item(w, p, *t))).count();
                log(&format!("Recycle Bin {word}: {} of {} item(s) are no longer there; nothing done", wanted.len() - found, wanted.len()));
                (Outcome::Gone { asked: wanted.len(), found }, false)
            }
            Some(chosen) => {
                let picked: Vec<*const ITEMIDLIST> = chosen.iter().map(|&k| kids[k].0 as *const ITEMIDLIST).collect();
                match work {
                    Work::DeleteForGood => {
                        let (hr, aborted) = delete_items(bin, &picked, owner);
                        log(&format!("Recycle Bin {word} of {} item(s): 0x{hr:08X}{}", picked.len(), if aborted { ", stopped by the person" } else { "" }));
                        (outcome_of(hr, aborted, None), true)
                    }
                    Work::Verb(verb) => {
                        let mut menu: *mut c_void = null_mut();
                        let hr = method::<GetUiObjectOf>(bin, GET_UI_OBJECT_OF)(bin, null_mut(), picked.len() as u32, picked.as_ptr(), &IID_CONTEXT_MENU, null_mut(), &mut menu);
                        if hr < 0 || menu.is_null() {
                            log(&format!("Recycle Bin {word}: no menu for the items (0x{hr:08X}); nothing done"));
                            (Outcome::Failed(hr.min(0)), false)
                        } else {
                            let popup = CreatePopupMenu();
                            method::<QueryContextMenu>(menu, QUERY_CONTEXT_MENU)(menu, popup, 0, 1, 0x7FFF, CMF_NORMAL);
                            let info = CMINVOKECOMMANDINFO {
                                cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
                                fMask: CMIC_MASK_NOASYNC,
                                // Windows' own windows (Confirm File Replace, errors) belong to the
                                // Recycle Bin's window (the review of 2026-12-06, finding 3).
                                hwnd: owner as HWND,
                                lpVerb: verb.as_ptr(),
                                nShow: 1,
                                ..Default::default()
                            };
                            let hr = method::<InvokeCommand>(menu, INVOKE_COMMAND)(menu, &info);
                            log(&format!("Recycle Bin {word} of {} item(s): 0x{hr:08X}", picked.len()));
                            if !popup.is_null() {
                                DestroyMenu(popup);
                            }
                            release(menu);
                            // Properties only opens Windows' sheet: nothing to look at again.
                            let changes = verb != b"properties\0";
                            (if changes { outcome_of(hr, false, None) } else { Outcome::Done(hr) }, changes)
                        }
                    }
                }
            }
        };
        for (c, ..) in kids {
            CoTaskMemFree(c as *const c_void);
        }
        release(bin);
        result
    };
    if !check {
        return outcome;
    }
    // What really happened: the items named that are still in the Recycle Bin now.
    let left = still_there(ids);
    match outcome {
        Outcome::Done(hr) => outcome_of(hr, false, left),
        Outcome::Cancelled { .. } => Outcome::Cancelled { left: left.unwrap_or(0) },
        other => other,
    }
}

/// How many items the Recycle Bin holds (SHQueryRecycleBin, the documented count).
pub fn count() -> i64 {
    crate::file_ops::recycle_bin_count()
}

/// What Windows reports of the whole Recycle Bin (SHQueryRecycleBin over every drive): its items
/// and their bytes. None when it does not answer.
pub fn query() -> Option<(i64, i64)> {
    use windows_sys::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
    let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    // SAFETY: a correctly sized out-struct; a null root means every drive.
    (unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) } == 0).then_some((info.i64NumItems, info.i64Size))
}

/// What Empty Recycle Bin would remove: every item the Recycle Bin holds now (the shell's own
/// list). Empty itself takes no list: Windows empties the whole Recycle Bin. The tests use this
/// seam to see that their own test items are among what would go, without emptying anything.
pub fn would_empty() -> Option<Vec<BinItem>> {
    read()
}

/// Empty Recycle Bin through `empty`, once for each drive's Recycle Bin in `roots` (the real one is
/// `SHEmptyRecycleBinW` for that root without Windows' own question, reached only through
/// `empty_checked`); the answer is the first failure, else the last success. The tests give their
/// own and never empty this PC's.
pub fn empty_with(roots: &[String], mut empty: impl FnMut(&str) -> HRESULT) -> HRESULT {
    let mut answer = 0;
    let mut failed = 0;
    for root in roots {
        let hr = empty(root);
        if hr < 0 {
            failed += 1;
        }
        if answer >= 0 {
            answer = hr;
        }
    }
    log(&emptied_line(roots.len() - failed, failed, answer));
    answer
}

/// The log's line after Empty Recycle Bin: only the drives whose emptying Windows answered with a
/// success are counted as emptied, and the failures are counted apart (numbers only; the sixth round
/// of the repairs after the outside review of 2026-12-12, item 3: every drive asked was counted as
/// emptied).
fn emptied_line(emptied: usize, failed: usize, answer: HRESULT) -> String {
    format!("Empty Recycle Bin: {emptied} drive(s)' Recycle Bin emptied, {failed} failed, 0x{answer:08X}")
}

/// The folder whose Recycle Bin holds an item, from its parsing name: the name up to
/// `\$Recycle.Bin\`, its backslash kept (a drive's root such as `C:\`, or a volume's mount point).
/// None when the name has no such part.
pub fn bin_root_of(parsing: &str) -> Option<&str> {
    const MARK: &str = "\\$recycle.bin\\";
    let k = parsing.to_ascii_lowercase().find(MARK)?;
    // ASCII lower-casing keeps every byte's place, so `k` is a boundary in `parsing` too.
    (k > 0).then(|| &parsing[..=k])
}

/// The Recycle Bins (`bin_root_of`) that hold the items `ids` name, each once; None when one of them
/// cannot be told (then nothing is emptied).
pub fn roots_of(ids: &[String]) -> Option<Vec<String>> {
    let mut roots: Vec<String> = Vec::new();
    for id in ids {
        let root = bin_root_of(parsing_of(id)?)?;
        if !roots.iter().any(|r| r.eq_ignore_ascii_case(root)) {
            roots.push(root.to_string());
        }
    }
    Some(roots)
}

/// What Yes to Empty Recycle Bin found when it looked again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EmptyAnswer {
    /// The Recycle Bin held exactly what the question named: it was emptied (Windows' answer).
    Emptied(HRESULT),
    /// It holds something else now (an item more, fewer or another): nothing was emptied; the
    /// question is asked again with what it holds now (its items' ids and names; none when it is
    /// empty now: nothing to ask).
    Changed(Vec<(String, String)>),
    /// It could not be read again whole (the list stopped part-way, an item had no name, or an
    /// item's drive could not be told): nothing was emptied; the window says so.
    Unread,
}

/// The message when the Recycle Bin could not be read whole for Empty Recycle Bin (Bevel95's own
/// words, PROVISIONAL: the old Windows had no such case).
pub const UNREAD_TITLE: &str = "Recycle Bin";
pub const UNREAD_TEXT: &str = "The Recycle Bin could not be read completely, so nothing was deleted. Please try again.";

/// The same set of items: every id asked about is there and nothing else is.
pub fn same_set(asked: &[String], now: &[BinItem]) -> bool {
    asked.len() == now.len() && asked.iter().all(|a| now.iter().any(|b| b.id.eq_ignore_ascii_case(a)))
}

/// Yes to Empty Recycle Bin (the review of 2026-12-06, finding 1): the Recycle Bin is read again
/// whole (`read_whole`, off the window's thread); only when it holds exactly the items the
/// question named (`asked`, their ids) is it emptied (`empty`, given each drive's Recycle Bin that
/// holds one of them); otherwise nothing is emptied and the question is to be asked again with the
/// new count or name. A list not read whole, now or when the question was asked (`asked` is then
/// short of something, which `read` now finds), never empties: `read` must be `read_whole`, and the
/// drives emptied are only those whose items were named (an outside review of 2026-12-12, fifth
/// round, item 1: SHEmptyRecycleBin with no drive emptied every drive's, also the items no list
/// had shown). The tests give both and never empty this PC's.
pub fn empty_checked(asked: &[String], read: impl FnOnce() -> Option<Vec<BinItem>>, empty: impl FnMut(&str) -> HRESULT) -> EmptyAnswer {
    let Some(now) = read() else {
        log("Empty Recycle Bin: the Recycle Bin could not be read again whole at Yes; nothing emptied");
        return EmptyAnswer::Unread;
    };
    if !same_set(asked, &now) {
        log(&format!("Empty Recycle Bin: it changed since the question ({} item(s) asked about, {} now); asked again, nothing emptied", asked.len(), now.len()));
        return EmptyAnswer::Changed(now.into_iter().map(|b| (b.id, b.name)).collect());
    }
    let Some(roots) = roots_of(asked) else {
        log("Empty Recycle Bin: an item's drive could not be told; nothing emptied");
        return EmptyAnswer::Unread;
    };
    EmptyAnswer::Emptied(empty_with(&roots, empty))
}

/// Yes to Empty Recycle Bin from a window (`owner`: Windows' progress window belongs to it): read
/// again whole, emptied only if unchanged, and only the drives' Recycle Bins that hold the items
/// named (`empty_checked`). On a file job's thread.
pub fn empty_if_unchanged(asked: &[String], owner: usize) -> EmptyAnswer {
    let answer = empty_checked(asked, read_whole, |root| {
        use windows_sys::Win32::UI::Shell::{SHERB_NOCONFIRMATION, SHEmptyRecycleBinW};
        let root: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: a NUL-ended path on the drive whose Recycle Bin is emptied (never null: that
        // would empty every drive's).
        unsafe { SHEmptyRecycleBinW(owner as HWND, root.as_ptr(), SHERB_NOCONFIRMATION) }
    });
    if matches!(answer, EmptyAnswer::Emptied(_)) {
        crate::file_ops::changed();
    }
    answer
}

/// The message Windows' change notifications for the Recycle Bin come by (to the watch's own
/// message-only window, never seen by any other window).
const WM_BIN_CHANGED: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 0x51;
/// Bevel95's own word that it changed the Recycle Bin (`poke`), to the same window.
const WM_BIN_POKED: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 0x52;
const WATCH_CLASS: &str = "Bevel95RecycleWatch";

/// The message-only windows of this process's live watches (`poke` posts to each).
static WATCHES: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());

/// The kinds of notice the log has named already (once each per run: event and what it was about).
static LOGGED: std::sync::Mutex<Vec<(u32, About)>> = std::sync::Mutex::new(Vec::new());

/// Bevel95 itself changed the Recycle Bin, or may have (Restore, delete for good, Empty Recycle
/// Bin, a delete or a drop that sent something into it, Undo): every watch of this process says
/// "changed" at its next wait, so its window reads the Recycle Bin again soon whatever notices
/// Windows sends (a report of 2026-12-06: an emptying stayed on the screen until Refresh). Any
/// thread; nothing happens without a watch.
pub fn poke() {
    let windows = WATCHES.lock().map(|w| w.clone()).unwrap_or_default();
    for w in windows {
        // SAFETY: posting to a message-only window of ours (a handle gone meanwhile just fails).
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(w as HWND, WM_BIN_POKED, 0, 0) };
    }
}

/// What a notice was about, by its first item (the recorder's and the log's words; never a name).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    /// The Recycle Bin's own item or one inside it (the shell's namespace).
    Bin,
    /// A file or folder in a drive's `$Recycle.Bin` folder (the disk underneath the Recycle Bin).
    BinOnDisk,
    /// An event that names no item (a picture changing: `SHCNE_UPDATEIMAGE`).
    NoItem,
    /// Anything else.
    Elsewhere,
    /// Bevel95's own `poke`.
    Bevel95,
}

/// One notice a watch heard: Windows' event (`SHCNE_*` without the interrupt flag; 0 for a poke),
/// whether it came from the file system's own watch (`SHCNE_INTERRUPT`), and what it was about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heard {
    pub event: u32,
    pub interrupt: bool,
    pub about: About,
}

/// Windows' word for an event, for the log and the recorder.
pub fn event_name(event: u32) -> &'static str {
    use windows_sys::Win32::UI::Shell::*;
    match event {
        0 => "Bevel95's own",
        SHCNE_CREATE => "CREATE",
        SHCNE_DELETE => "DELETE",
        SHCNE_MKDIR => "MKDIR",
        SHCNE_RMDIR => "RMDIR",
        SHCNE_RENAMEITEM => "RENAMEITEM",
        SHCNE_RENAMEFOLDER => "RENAMEFOLDER",
        SHCNE_UPDATEDIR => "UPDATEDIR",
        SHCNE_UPDATEITEM => "UPDATEITEM",
        SHCNE_ATTRIBUTES => "ATTRIBUTES",
        SHCNE_UPDATEIMAGE => "UPDATEIMAGE",
        _ => "another",
    }
}

/// The events a watch asks for: every change of an item in or under the Recycle Bin (or a drive's
/// `$Recycle.Bin` folder), and any picture of the system changing (`SHCNE_UPDATEIMAGE`, a global
/// event Windows gives every watch that asks: the Recycle Bin's picture turning from full to empty
/// is told so, and an emptying may tell nothing else).
const EVENTS: u32 = {
    use windows_sys::Win32::UI::Shell::*;
    SHCNE_CREATE
        | SHCNE_DELETE
        | SHCNE_MKDIR
        | SHCNE_RMDIR
        | SHCNE_RENAMEITEM
        | SHCNE_RENAMEFOLDER
        | SHCNE_UPDATEDIR
        | SHCNE_UPDATEITEM
        | SHCNE_ATTRIBUTES
        | SHCNE_UPDATEIMAGE
};

/// Windows' own word that the Recycle Bin changed (the review of 2026-12-06, finding 10; widened
/// after the report of 2026-12-06 that an emptying was missed): `SHChangeNotifyRegister` on the
/// Recycle Bin's item (`CSIDL_BITBUCKET`, its contents included) and on every fixed drive's
/// `$Recycle.Bin` folder (the disk underneath: an emptying deletes there, whatever the shell tells
/// of the namespace), both the shell's own notices and the file system's (interrupt level),
/// `EVENTS`; and Bevel95's own `poke`. Delivered to a message-only window of the thread that made
/// the watch (the folder program's reader of a Recycle Bin window). That thread waits in `wait`,
/// which wakes when a notice comes or the time given has passed. Nothing in the `$Recycle.Bin`
/// folders is read: a notice only says that something changed, and the Recycle Bin is then read
/// through the shell as always.
pub struct BinWatch {
    window: HWND,
    id: u32,
    changed: bool,
    /// The Recycle Bin's item, to tell what a notice was about.
    bin: *mut ITEMIDLIST,
    /// The notices heard since `take_heard` (at most `HEARD_KEPT`).
    heard: Vec<Heard>,
}

const HEARD_KEPT: usize = 256;

impl BinWatch {
    /// A watch for the calling thread (COM usable on it); None when Windows refused it (the caller
    /// then reads by time, as before).
    pub fn new() -> Option<BinWatch> {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::Shell::{SHCNRF_InterruptLevel, SHCNRF_NewDelivery, SHCNRF_ShellLevel, SHChangeNotifyEntry, SHChangeNotifyRegister, SHSimpleIDListFromPath};
        use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, GWLP_USERDATA, HWND_MESSAGE, RegisterClassW, SetWindowLongPtrW, WNDCLASSW};
        static REGISTERED: std::sync::Once = std::sync::Once::new();
        let name = crate::util::wide(WATCH_CLASS);
        REGISTERED.call_once(|| {
            let class = WNDCLASSW {
                lpfnWndProc: Some(watch_proc),
                // SAFETY: our own module.
                hInstance: unsafe { GetModuleHandleW(std::ptr::null()) },
                lpszClassName: name.as_ptr(),
                ..Default::default()
            };
            // SAFETY: a fully initialized class description (the name is copied by Windows).
            if unsafe { RegisterClassW(&class) } == 0 {
                crate::log::log_win32("RegisterClassW(Recycle Bin watch)");
            }
        });
        // The fixed drives' `$Recycle.Bin` folders (asked here, on the reader's thread).
        let on_disk: Vec<Vec<u16>> = bin_folders_on_disk().into_iter().map(|p| crate::util::wide(&p)).collect();
        // SAFETY: a message-only window of the class just registered, on this thread; the item
        // lists of the drives' folders are freed after the registration, which copies them; the
        // Recycle Bin's is kept until the watch ends.
        unsafe {
            let window = CreateWindowExW(0, name.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), GetModuleHandleW(std::ptr::null()), std::ptr::null());
            if window.is_null() {
                crate::log::log_win32("CreateWindowExW(Recycle Bin watch)");
                return None;
            }
            let mut bin: *mut ITEMIDLIST = null_mut();
            if SHGetFolderLocation(null_mut(), CSIDL_BITBUCKET as i32, null_mut(), 0, &mut bin) < 0 || bin.is_null() {
                DestroyWindow(window);
                log("Recycle Bin: its item could not be had for a watch; read by time");
                return None;
            }
            // The window procedure tells by it what a notice was about.
            SetWindowLongPtrW(window, GWLP_USERDATA, bin as isize);
            let mut entries = vec![SHChangeNotifyEntry { pidl: bin, fRecursive: 1 }];
            for p in &on_disk {
                let pidl = SHSimpleIDListFromPath(p.as_ptr());
                if !pidl.is_null() {
                    entries.push(SHChangeNotifyEntry { pidl, fRecursive: 1 });
                }
            }
            let id = SHChangeNotifyRegister(window, SHCNRF_ShellLevel | SHCNRF_InterruptLevel | SHCNRF_NewDelivery, EVENTS as i32, WM_BIN_CHANGED, entries.len() as i32, entries.as_ptr());
            for e in &entries[1..] {
                CoTaskMemFree(e.pidl as *const c_void);
            }
            if id == 0 {
                CoTaskMemFree(bin as *const c_void);
                DestroyWindow(window);
                log("Recycle Bin: Windows refused a watch on it; read by time");
                return None;
            }
            if let Ok(mut w) = WATCHES.lock() {
                w.push(window as usize);
            }
            Some(BinWatch { window, id, changed: false, bin, heard: Vec::new() })
        }
    }

    /// Waits until a notice comes or `ms` have passed (the thread sleeps meanwhile); true when
    /// Windows or Bevel95 said the Recycle Bin changed since the last call.
    pub fn wait(&mut self, ms: u32) -> bool {
        self.wait_or(ms, None)
    }

    /// `wait`, and woken at once by `wake` too (a reader told to stop: the review of 2026-12-06,
    /// finding 4).
    pub fn wait_or(&mut self, ms: u32, wake: Option<&crate::wake::Wake>) -> bool {
        use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT};
        let handles = wake.map(|w| [w.handle()]);
        let (count, list) = match &handles {
            Some(h) => (1, h.as_ptr()),
            None => (0, std::ptr::null()),
        };
        // SAFETY: waiting on this thread's queue and taking its messages. Windows SENDS its notices:
        // they never come out of PeekMessage but go straight to the window procedure inside it
        // (`watch_proc`; measured on 2026-12-06: until then every notice went to DefWindowProcW
        // unheard, and a Recycle Bin window was read only by its 30-second backstop). Bevel95's
        // pokes are posted and dispatched to the same procedure.
        unsafe {
            if !self.pump() {
                MsgWaitForMultipleObjects(count, list, 0, ms, QS_ALLINPUT);
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
        }
        let mine = self.window as usize;
        let arrived: Vec<Heard> = ARRIVED.with(|a| {
            let mut a = a.borrow_mut();
            let (now, others): (Vec<_>, Vec<_>) = a.drain(..).partition(|(w, _)| *w == mine);
            *a = others;
            now.into_iter().map(|(_, h)| h).collect()
        });
        for heard in arrived {
            self.note(heard);
        }
        std::mem::take(&mut self.changed)
    }

    /// The notices heard since the last call (the recorder's; at most the last `HEARD_KEPT`).
    pub fn take_heard(&mut self) -> Vec<Heard> {
        std::mem::take(&mut self.heard)
    }

    fn note(&mut self, heard: Heard) {
        self.changed = true;
        if self.heard.len() >= HEARD_KEPT {
            self.heard.remove(0);
        }
        self.heard.push(heard);
        // The log names each kind of notice once a run (event and what about; never an item).
        if let Ok(mut logged) = LOGGED.lock()
            && !logged.contains(&(heard.event, heard.about))
            && logged.len() < 64
        {
            logged.push((heard.event, heard.about));
            log(&format!("Recycle Bin: a notice {} about {:?}{} (the window reads it again)", event_name(heard.event), heard.about, if heard.interrupt { ", from the disk" } else { "" }));
        }
    }

    /// Whether a message waits already (then no waiting).
    fn pump(&self) -> bool {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetQueueStatus, QS_ALLINPUT};
        // SAFETY: a plain query of this thread's queue.
        (unsafe { GetQueueStatus(QS_ALLINPUT) } >> 16) != 0
    }
}

thread_local! {
    /// The notices this thread's watch windows heard (their window and what), until `wait` takes them.
    static ARRIVED: std::cell::RefCell<Vec<(usize, Heard)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The watch window's procedure: Windows' notices (sent) and Bevel95's pokes (posted) are noted
/// for `BinWatch::wait`; everything else is Windows' default.
unsafe extern "system" fn watch_proc(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DefWindowProcW, GWLP_USERDATA, GetWindowLongPtrW};
    let heard = match msg {
        // SAFETY: a notice of this window's registration; its item list is the Recycle Bin's,
        // kept by the watch until the window is destroyed.
        WM_BIN_CHANGED => Some(unsafe { notice(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const ITEMIDLIST, wparam, lparam) }),
        WM_BIN_POKED => Some(Heard { event: 0, interrupt: false, about: About::Bevel95 }),
        _ => None,
    };
    match heard {
        Some(h) => {
            ARRIVED.with(|a| {
                let mut a = a.borrow_mut();
                if a.len() < HEARD_KEPT * 4 {
                    a.push((hwnd as usize, h));
                }
            });
            0
        }
        // SAFETY: Windows' default for every other message of this window.
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Takes a notice's shared memory (as NewDelivery requires: locked, read, unlocked) and tells what
/// it was about.
///
/// # Safety
/// `wparam` and `lparam` are those of a `WM_BIN_CHANGED` message; `bin` is the Recycle Bin's item
/// list or null.
unsafe fn notice(bin: *const ITEMIDLIST, wparam: usize, lparam: isize) -> Heard {
    use windows_sys::Win32::UI::Shell::{ILIsEqual, ILIsParent, SHCNE_INTERRUPT, SHCNE_UPDATEIMAGE, SHChangeNotification_Lock, SHChangeNotification_Unlock, SHGetPathFromIDListW};
    let mut pidls: *mut *mut ITEMIDLIST = null_mut();
    let mut event = 0i32;
    // SAFETY: as the caller promises; the item lists are read only while locked.
    unsafe {
        let lock = SHChangeNotification_Lock(wparam as _, lparam as u32, &mut pidls, &mut event);
        let raw = event as u32;
        let interrupt = raw & SHCNE_INTERRUPT != 0;
        let event = raw & !SHCNE_INTERRUPT;
        let mut about = About::Elsewhere;
        if lock.is_null() {
            about = About::NoItem;
        } else {
            let first = if pidls.is_null() { null_mut() } else { *pidls };
            if event == SHCNE_UPDATEIMAGE || first.is_null() {
                about = About::NoItem;
            } else if !bin.is_null() && (ILIsEqual(bin, first) != 0 || ILIsParent(bin, first, 0) != 0) {
                about = About::Bin;
            } else {
                let mut path = [0u16; 260];
                if SHGetPathFromIDListW(first, path.as_mut_ptr()) != 0 {
                    let end = path.iter().position(|&c| c == 0).unwrap_or(path.len());
                    if is_bin_folder_on_disk(&String::from_utf16_lossy(&path[..end])) {
                        about = About::BinOnDisk;
                    }
                }
            }
            SHChangeNotification_Unlock(lock);
        }
        Heard { event, interrupt, about }
    }
}

/// Whether `path` is a drive's `$Recycle.Bin` folder or lies in one ("X:\$Recycle.Bin\...").
pub fn is_bin_folder_on_disk(path: &str) -> bool {
    let lower = path.to_lowercase();
    let rest = lower.get(2..).unwrap_or("");
    lower.as_bytes().get(1) == Some(&b':') && (rest == "\\$recycle.bin" || rest.starts_with("\\$recycle.bin\\"))
}

/// Every fixed built-in drive's `$Recycle.Bin` folder that exists ("X:\$Recycle.Bin"): only its
/// presence is asked, nothing in it is read.
fn bin_folders_on_disk() -> Vec<String> {
    use windows_sys::Win32::Storage::FileSystem::GetLogicalDrives;
    // SAFETY: a plain call.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|k| mask & (1 << k) != 0)
        .map(|k| char::from(b'A' + k))
        .filter(|l| crate::change_watch::on_fixed_drive(std::path::Path::new(&format!("{l}:\\"))))
        .map(|l| format!("{l}:\\$Recycle.Bin"))
        .filter(|p| std::path::Path::new(p).is_dir())
        .collect()
}

impl Drop for BinWatch {
    fn drop(&mut self) {
        if let Ok(mut w) = WATCHES.lock() {
            w.retain(|&h| h != self.window as usize);
        }
        // SAFETY: the registration, the window and the item list made by `new` on this thread.
        unsafe {
            windows_sys::Win32::UI::Shell::SHChangeNotifyDeregister(self.id);
            windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(self.window);
            CoTaskMemFree(self.bin as *const c_void);
        }
        let mine = self.window as usize;
        ARRIVED.with(|a| a.borrow_mut().retain(|(w, _)| *w != mine));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A notice about the disk underneath the Recycle Bin is told by its path alone.
    #[test]
    fn a_drives_recycle_bin_folder_is_told_by_its_path() {
        assert!(is_bin_folder_on_disk("C:\\$Recycle.Bin"));
        assert!(is_bin_folder_on_disk("d:\\$RECYCLE.BIN\\S-1-5-21\\$RABC.txt"));
        assert!(!is_bin_folder_on_disk("C:\\$Recycle.Bins"));
        assert!(!is_bin_folder_on_disk("C:\\Users\\$Recycle.Bin"));
        assert!(!is_bin_folder_on_disk("C:\\"));
        assert!(!is_bin_folder_on_disk(""));
        assert!(!is_bin_folder_on_disk("::{645FF040-5081-101B-9F08-00AA002F954E}"));
    }

    #[test]
    fn an_id_is_never_a_path() {
        let id = format!("{ID_PREFIX}C:\\$Recycle.Bin\\S-1\\$RABC.txt");
        assert!(is_bin_item(&id));
        assert_eq!(parsing_of(&id), Some("C:\\$Recycle.Bin\\S-1\\$RABC.txt"));
        assert!(!std::path::Path::new(&id).exists());
        assert!(!is_bin_item("C:\\a.txt"));
        assert_eq!(ending_of("C:\\$Recycle.Bin\\S-1\\$RABC.TXT"), "txt");
        assert_eq!(ending_of("C:\\$Recycle.Bin\\S-1\\$RABC"), "");
    }

    /// Identity: a command names its items by the shell's parsing names and Date Deleted; one gone
    /// refuses all.
    #[test]
    fn an_item_gone_refuses_the_whole_command() {
        let present = [("C:\\$R\\$R1.txt", 100), ("C:\\$R\\$R2.txt", 200)];
        let id = |p: &str, t: u64| id_of(p, t);
        assert_eq!(all_present(&[&id("C:\\$R\\$R1.txt", 100)], &present), Some(vec![0]));
        assert_eq!(all_present(&[&id("C:\\$R\\$R1.txt", 100), &id("C:\\$R\\$R3.txt", 300)], &present), None);
        // The same parsing name in another case is the same item, named once.
        assert_eq!(all_present(&[&id("c:\\$r\\$r2.TXT", 200), &id("C:\\$R\\$R2.txt", 200)], &present), Some(vec![1]));
        // A parsing name freed and given to an item deleted later is another identity.
        assert_eq!(all_present(&[&id("C:\\$R\\$R2.txt", 150)], &present), None);
        // A time not known on either side: the parsing name alone.
        assert_eq!(all_present(&[&id("C:\\$R\\$R2.txt", 0)], &present), Some(vec![1]));
        assert_eq!(all_present(&[&id("C:\\$R\\$R2.txt", 150)], &[("C:\\$R\\$R2.txt", 0)]), Some(vec![0]));
    }

    #[test]
    fn an_id_carries_its_date_deleted() {
        let id = id_of("C:\\$Recycle.Bin\\S-1\\$RAB.txt", 133_000_000_000_000_000);
        assert_eq!(parsing_of(&id), Some("C:\\$Recycle.Bin\\S-1\\$RAB.txt"));
        assert_eq!(deleted_of(&id), Some(133_000_000_000_000_000));
        let bare = id_of("C:\\$R\\$RAB.txt", 0);
        assert_eq!(parsing_of(&bare), Some("C:\\$R\\$RAB.txt"));
        assert_eq!(deleted_of(&bare), None);
        assert!(same_item(&id, "c:\\$recycle.bin\\s-1\\$rab.TXT", 133_000_000_000_000_000));
        assert!(!same_item(&id, "C:\\$Recycle.Bin\\S-1\\$RAB.txt", 133_000_000_000_000_001));
    }

    /// What a command reports: never "done" while an item named is still there; a cancel is its
    /// own outcome; an error is a failure (the review of 2026-12-06, finding 4).
    #[test]
    fn a_command_reports_what_really_happened() {
        assert_eq!(outcome_of(0, false, Some(0)), Outcome::Done(0));
        assert_eq!(outcome_of(0, false, None), Outcome::Done(0));
        assert_eq!(outcome_of(0, false, Some(1)), Outcome::Cancelled { left: 1 });
        assert_eq!(outcome_of(0, true, Some(2)), Outcome::Cancelled { left: 2 });
        assert_eq!(outcome_of(0x8007_04C7_u32 as i32, false, Some(1)), Outcome::Cancelled { left: 1 });
        assert_eq!(outcome_of(0x8027_0000_u32 as i32, false, None), Outcome::Cancelled { left: 0 });
        assert_eq!(outcome_of(0x8007_0005_u32 as i32, false, Some(1)), Outcome::Failed(0x8007_0005_u32 as i32));
    }

    fn item(parsing: &str, t: u64, name: &str) -> BinItem {
        BinItem {
            id: id_of(parsing, t),
            name: name.into(),
            origin: String::new(),
            deleted: t,
            size: 0,
            folder: false,
            type_text: String::new(),
            extension: String::new(),
        }
    }

    /// Yes to Empty Recycle Bin looks again (the review of 2026-12-06, finding 1): the same set is
    /// emptied; one more, one fewer or a replaced item asks again and empties nothing.
    #[test]
    fn empty_at_yes_empties_only_what_the_question_named() {
        let a = item("C:\\$Recycle.Bin\\S\\$RA.doc", 1, "a.doc");
        let b = item("C:\\$Recycle.Bin\\S\\$RB.doc", 2, "b.doc");
        let c = item("C:\\$Recycle.Bin\\S\\$RC.doc", 3, "c.doc");
        let asked = vec![a.id.clone(), b.id.clone()];
        let run = |now: Vec<BinItem>| {
            let mut emptied = false;
            let answer = empty_checked(&asked, || Some(now), |_| {
                emptied = true;
                0
            });
            (answer, emptied)
        };
        let pairs = |v: &[&BinItem]| v.iter().map(|b| (b.id.clone(), b.name.clone())).collect::<Vec<_>>();
        assert_eq!(run(vec![b.clone(), a.clone()]), (EmptyAnswer::Emptied(0), true), "unchanged (in another order): emptied");
        assert_eq!(run(vec![a.clone(), b.clone(), c.clone()]), (EmptyAnswer::Changed(pairs(&[&a, &b, &c])), false), "one more");
        assert_eq!(run(vec![a.clone()]), (EmptyAnswer::Changed(pairs(&[&a])), false), "one fewer");
        assert_eq!(run(vec![a.clone(), c.clone()]), (EmptyAnswer::Changed(pairs(&[&a, &c])), false), "one replaced");
        let reused = item("C:\\$Recycle.Bin\\S\\$RB.doc", 9, "b.doc");
        assert_eq!(run(vec![a.clone(), reused.clone()]), (EmptyAnswer::Changed(pairs(&[&a, &reused])), false), "a name reused by a later item");
        assert_eq!(run(Vec::new()), (EmptyAnswer::Changed(Vec::new()), false), "emptied elsewhere");
        let mut emptied = false;
        assert_eq!(empty_checked(&asked, || None, |_| { emptied = true; 0 }), EmptyAnswer::Unread);
        assert!(!emptied);
    }

    /// What `children` makes of a listing as Next gave it, with `Need::Whole`: the parsing names
    /// in order, or None (the pidls stand in as numbers).
    fn listed(items: Vec<(u32, Option<&str>)>, ended: Ended) -> Option<Vec<String>> {
        let (named, _nameless, whole) = sort_listing(items.into_iter().map(|(t, p)| (t, p.map(String::from))).collect(), ended);
        whole.then(|| named.into_iter().map(|(_, p)| p).collect())
    }

    /// The fifth round's item 1: an enumeration that stops part-way, or an item the shell cannot
    /// name, is never a list Empty Recycle Bin goes by. Driven as the reads happen: the question is
    /// asked about a short list, Yes reads again, and the emptying (a fake) is called only for a
    /// whole list equal to what was asked, and only with the drives of the items named.
    #[test]
    fn a_list_not_read_whole_never_empties() {
        let a = "C:\\$Recycle.Bin\\S-1\\$RA.txt";
        let b = "C:\\$Recycle.Bin\\S-1\\$RB.txt";
        let d = "D:\\$Recycle.Bin\\S-1\\$RD.txt";
        // The listing rules.
        assert_eq!(listed(vec![(1, Some(a)), (2, Some(b))], Ended::AtTheEnd), Some(vec![a.to_string(), b.to_string()]));
        assert_eq!(listed(vec![], Ended::AtTheEnd), Some(vec![]), "an empty Recycle Bin is a whole list");
        assert_eq!(listed(vec![(1, Some(a))], Ended::Broken(0x8007_0015_u32 as HRESULT)), None, "an error from Next is not the end");
        assert_eq!(listed(vec![(1, Some(a))], Ended::Broken(0)), None, "S_OK without an item is not the end");
        assert_eq!(listed(vec![(1, Some(a)), (2, None)], Ended::AtTheEnd), None, "an item without a name");
        assert_eq!(listed(vec![(1, Some(a)), (2, Some(""))], Ended::AtTheEnd), None, "an item with an empty name");
        // Lenient (a window's display) keeps what could be named, and hands the rest back to free.
        let (named, nameless, whole) = sort_listing(vec![(1, Some(a.to_string())), (2, None)], Ended::AtTheEnd);
        assert_eq!((named.len(), nameless, whole), (1, vec![2], false));

        let to_items = |names: Option<Vec<String>>| names.map(|n| n.into_iter().enumerate().map(|(k, p)| item(&p, k as u64 + 1, "x")).collect::<Vec<_>>());
        let ids = |names: &[&str]| names.iter().enumerate().map(|(k, p)| id_of(p, k as u64 + 1)).collect::<Vec<_>>();
        let run = |asked: &[String], read: Option<Vec<BinItem>>| {
            let mut roots = Vec::new();
            let answer = empty_checked(asked, || read, |r| {
                roots.push(r.to_string());
                0
            });
            (answer, roots)
        };
        // The old hole: B's name could not be read at the question AND at Yes, so both lists were
        // [A] and agreed; now neither read is a list at all.
        let short = listed(vec![(1, Some(a)), (2, None)], Ended::AtTheEnd);
        assert_eq!(short, None, "the question's read gives no list: the desktop shows the message, no question");
        let (answer, roots) = run(&ids(&[a]), to_items(listed(vec![(1, Some(a)), (2, None)], Ended::AtTheEnd)));
        assert_eq!((answer, roots), (EmptyAnswer::Unread, vec![]), "Yes on a short read: nothing emptied");
        let (answer, roots) = run(&ids(&[a]), to_items(listed(vec![(1, Some(a))], Ended::Broken(0x8000_4005_u32 as HRESULT))));
        assert_eq!((answer, roots), (EmptyAnswer::Unread, vec![]), "Yes on a list stopped part-way: nothing emptied");
        // A window showed a short list [A] (lenient); Yes reads whole and finds B: asked again.
        let (answer, roots) = run(&ids(&[a]), to_items(listed(vec![(1, Some(a)), (2, Some(b))], Ended::AtTheEnd)));
        assert!(matches!(answer, EmptyAnswer::Changed(ref now) if now.len() == 2) && roots.is_empty(), "{answer:?}");
        // Whole and the same: only the drives of the items named, each once, never all drives.
        let (answer, roots) = run(&ids(&[a, b, d]), to_items(listed(vec![(1, Some(a)), (2, Some(b)), (3, Some(d))], Ended::AtTheEnd)));
        assert_eq!((answer, roots), (EmptyAnswer::Emptied(0), vec!["C:\\".to_string(), "D:\\".to_string()]));
        // An item whose drive cannot be told: nothing emptied.
        let odd = "C:\\Somewhere\\$RX.txt";
        let (answer, roots) = run(&ids(&[odd]), to_items(listed(vec![(1, Some(odd))], Ended::AtTheEnd)));
        assert_eq!((answer, roots), (EmptyAnswer::Unread, vec![]));
    }

    #[test]
    fn a_recycle_bin_is_told_by_its_items_parsing_name() {
        assert_eq!(bin_root_of("C:\\$Recycle.Bin\\S-1\\$RA.txt"), Some("C:\\"));
        assert_eq!(bin_root_of("d:\\$RECYCLE.BIN\\S-1\\$RA"), Some("d:\\"));
        assert_eq!(bin_root_of("C:\\Mount\\Vol\\$Recycle.Bin\\S-1\\$RA"), Some("C:\\Mount\\Vol\\"));
        assert_eq!(bin_root_of("\\\\server\\share\\$RECYCLE.BIN\\S-1\\$RA"), Some("\\\\server\\share\\"));
        assert_eq!(bin_root_of("$Recycle.Bin\\x"), None);
        assert_eq!(bin_root_of("C:\\Users\\someone\\a.txt"), None);
        let ids = [id_of("C:\\$Recycle.Bin\\S\\$R1", 1), id_of("c:\\$recycle.bin\\S\\$R2", 2), id_of("E:\\$Recycle.Bin\\S\\$R3", 0)];
        assert_eq!(roots_of(&ids), Some(vec!["C:\\".to_string(), "E:\\".to_string()]));
        assert_eq!(roots_of(&["not an id".to_string()]), None);
    }

    #[test]
    fn an_ole_date_becomes_a_filetime() {
        // 1899-12-30 00:00 is 109,205 days after 1601-01-01; 2026-12-05 12:00 is 46,361.5.
        assert_eq!(ole_date_to_filetime(0.0), Some(109_205 * 864_000_000_000));
        let ft = ole_date_to_filetime(46_361.5).unwrap();
        assert_eq!(ft, bevel_core::desktop_icons::local_filetime(2026, 12, 5, 12, 0));
        assert_eq!(ole_date_to_filetime(-1.0), None);
    }

    #[test]
    fn empty_goes_only_through_the_seam_given() {
        let mut called = Vec::new();
        let hr = empty_with(&["C:\\".to_string(), "D:\\".to_string()], |r| {
            called.push(r.to_string());
            if r == "C:\\" { 0x8007_0005_u32 as HRESULT } else { 0 }
        });
        assert_eq!(called, ["C:\\", "D:\\"]);
        assert_eq!(hr, 0x8007_0005_u32 as HRESULT, "the first failure is the answer");
        // The log's line (the test's scratch log, read back) counts only the drives that succeeded,
        // and the failures apart.
        let log_file = crate::log::data_dir().join("bevel95.log");
        let before = std::fs::read_to_string(&log_file).unwrap_or_default().len();
        let failing = 0x8000_4005_u32 as HRESULT;
        let roots = ["C:\\", "D:\\", "E:\\"].map(String::from);
        assert_eq!(empty_with(&roots, |r| if r == "D:\\" { 0 } else { failing }), failing);
        let text = std::fs::read_to_string(&log_file).unwrap_or_default();
        let added = text.get(before..).unwrap_or("");
        assert!(added.contains("Empty Recycle Bin: 1 drive(s)' Recycle Bin emptied, 2 failed, 0x80004005"), "{added:?}");
        let mut none = 0;
        assert_eq!(empty_with(&[], |_| { none += 1; 0 }), 0);
        assert_eq!(none, 0, "no drive named: nothing emptied");
    }
}
