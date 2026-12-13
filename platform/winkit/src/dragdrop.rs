//! Dragging files with Windows' own drag-and-drop interface (OLE), so that files go between
//! Bevel95's windows (the desktop in the bar's program, the folder windows in another) and to
//! and from every other program that takes files, by one way.
//!
//! - A window that takes files registers a drop target (`register`): a small COM object written
//!   out by hand (windows-sys has no interfaces), which hands every step of a drag over it to the
//!   window's own function (`Handler`) on the window's thread. It reads only the file names
//!   (CF_HDROP) from what is dragged; anything else (text, a web picture) is refused.
//! - A drag that starts in Bevel95 (`run`) gives Windows the files as the shell's own data object
//!   (SHCreateDataObject on their item lists, as Explorer does), with a drop source of our own:
//!   Esc or the other button cancels, the look's pointers show the mark (`bevel_core::drag`), and
//!   a see-through window of our own carries the look's dragged picture beside the pointer.
//! - A drop on a Bevel95 window is carried out by that window, through Windows' file machinery
//!   (`file_ops::drop_files`). A move it does itself is reported to the source as "nothing", so a
//!   source program never deletes its files afterwards (the shell's "optimized move").
//!
//! Every object made for a drag is released when it ends; the picture's window, its bitmap and
//! its device context go with it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};

use bevel_core::drag::{self, Effect, Keys, Offered};
use bevel_core::fb::Framebuffer;
use bevel_core::scale::Scale;
use bevel_core::theme::Era;
use windows_sys::Win32::Foundation::{
    DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DV_E_FORMATETC, E_NOINTERFACE, E_POINTER, HANDLE, HWND, POINT, POINTL, S_OK, SIZE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateBitmap, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC, ScreenToClient, SelectObject,
};
use windows_sys::Win32::System::Com::{CoTaskMemFree, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, TYMED_HGLOBAL};
use windows_sys::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE, DoDragDrop, OleInitialize, RegisterDragDrop,
    ReleaseStgMedium, RevokeDragDrop,
};
use windows_sys::Win32::UI::Shell::Common::ITEMIDLIST;
use windows_sys::Win32::UI::Shell::{
    CSIDL_DESKTOP, ILClone, ILCreateFromPathW, ILFindLastID, ILFree, ILIsEqual, ILRemoveLastID,
    SHCreateDataObject, SHGetFolderLocation,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetAncestor, GetClassNameW, GetCursorPos,
    GetSystemMetrics, HCURSOR, HWND_TOPMOST, ICONINFO, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, PostQuitMessage,
    QS_ALLINPUT, RegisterClassW, SM_CXCURSOR, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, TranslateMessage, WM_QUIT,
    SetCursor, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WindowFromPoint, GA_ROOT,
};
use windows_sys::core::{GUID, HRESULT};

use crate::com::{method, release};
use crate::log::{log, log_win32};
use crate::util::wide;

const IID_UNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_C000_000000000046);
const IID_DROP_TARGET: GUID = GUID::from_u128(0x00000122_0000_0000_C000_000000000046);
const IID_DROP_SOURCE: GUID = GUID::from_u128(0x00000121_0000_0000_C000_000000000046);
const IID_DATA_OBJECT: GUID = GUID::from_u128(0x0000010E_0000_0000_C000_000000000046);

/// The key and button flags OLE passes (MK_*).
const MK_LBUTTON: u32 = 1;
const MK_RBUTTON: u32 = 2;
const MK_SHIFT: u32 = 4;
const MK_CONTROL: u32 = 8;

/// IDataObject's GetData.
const GET_DATA: usize = 3;
type GetData = unsafe extern "system" fn(*mut c_void, *const FORMATETC, *mut STGMEDIUM) -> HRESULT;

/// Makes OLE's drag and drop usable on the calling thread (a window thread: single-threaded
/// apartment). Harmless to repeat; logged if it fails.
pub fn init() {
    // SAFETY: plain call.
    let hr = unsafe { OleInitialize(null()) };
    if hr < 0 {
        log(&format!("drag and drop: OleInitialize 0x{hr:08X}"));
    }
}

fn keys_of(state: u32) -> Keys {
    Keys { ctrl: state & MK_CONTROL != 0, shift: state & MK_SHIFT != 0 }
}

fn effect_bits(e: Option<Effect>) -> u32 {
    match e {
        Some(Effect::Move) => DROPEFFECT_MOVE,
        Some(Effect::Copy) => DROPEFFECT_COPY,
        Some(Effect::Link) => DROPEFFECT_LINK,
        None => DROPEFFECT_NONE,
    }
}

/// OLE's offered effects as the core's `Offered`.
fn offered_of(bits: u32) -> Offered {
    Offered { moves: bits & DROPEFFECT_MOVE != 0, copy: bits & DROPEFFECT_COPY != 0, link: bits & DROPEFFECT_LINK != 0 }
}

/// What the window said, kept within what the source offers (`drag::narrow`): the handlers
/// narrow it themselves before they do anything (`drop_effect`), so this only guards.
fn allowed(wanted: Option<Effect>, offered: u32) -> Option<Effect> {
    drag::narrow(wanted, offered_of(offered), false)
}

// ---------------------------------------------------------------------------------------------
// What is being dragged, as a window sees it.

/// A drag that started in this program, while it lasts: the window it came from and its files.
#[derive(Clone, Debug)]
pub struct OwnDrag {
    pub source: HWND,
    pub paths: Vec<String>,
    /// The look's own icons dragged along (their ids: only their places move, on the desktop).
    pub others: Vec<String>,
    pub right: bool,
}

thread_local! {
    static OWN: RefCell<Option<OwnDrag>> = const { RefCell::new(None) };
}

/// The drag that started in this program and is going on now, if any.
pub fn own_drag() -> Option<OwnDrag> {
    OWN.with(|o| o.borrow().clone())
}

/// The step of a drag over a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Enter,
    Over,
    Leave,
    /// Asked once at the drop, before the source is asked for its files again (the review of
    /// 2026-12-09, finding 3): whether the place the window last showed takes files at all from a
    /// source offering `Over::offered` (`takes`), whatever files come. `None`: the drop cannot act
    /// there, and the source is not asked (a slow source would hold the window for nothing). The
    /// handler changes nothing for it.
    Takes,
    Drop,
}

/// A drag over a window: where the pointer is (the window's own pixels, not scaled down), the
/// keys, whether the right button drags, the files, and whether it started in this program.
#[derive(Clone, Debug)]
pub struct Over {
    pub x: i32,
    pub y: i32,
    pub keys: Keys,
    pub right: bool,
    pub files: Vec<String>,
    pub own: Option<OwnDrag>,
    /// What the source allows.
    pub offered: u32,
}

impl Over {
    /// What the source allows, as the core's `Offered`.
    pub fn offers(&self) -> Offered {
        offered_of(self.offered)
    }
}

/// A window's part in a drag: says what a drop at that point would do (and shows it), and at
/// `Phase::Drop` does it (and returns what it did). `Leave` ends it without a drop.
pub type Handler = fn(HWND, Phase, &Over) -> Option<Effect>;

#[repr(C)]
struct TargetVtbl {
    query_interface: unsafe extern "system" fn(*mut Target, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut Target) -> u32,
    release: unsafe extern "system" fn(*mut Target) -> u32,
    drag_enter: unsafe extern "system" fn(*mut Target, *mut c_void, u32, POINTL, *mut u32) -> HRESULT,
    drag_over: unsafe extern "system" fn(*mut Target, u32, POINTL, *mut u32) -> HRESULT,
    drag_leave: unsafe extern "system" fn(*mut Target) -> HRESULT,
    drop: unsafe extern "system" fn(*mut Target, *mut c_void, u32, POINTL, *mut u32) -> HRESULT,
}

/// The drop target object: the method table first, as COM wants it.
#[repr(C)]
struct Target {
    vtbl: *const TargetVtbl,
    refs: AtomicU32,
    hwnd: HWND,
    handler: Handler,
    /// The drag over the window now: its files (read at DragEnter) and its button.
    files: RefCell<Option<(Vec<String>, bool)>>,
    offered: Cell<u32>,
}

static TARGET_VTBL: TargetVtbl = TargetVtbl {
    query_interface: target_qi,
    add_ref: target_add_ref,
    release: target_release,
    drag_enter: target_enter,
    drag_over: target_over,
    drag_leave: target_leave,
    drop: target_drop,
};

unsafe extern "system" fn target_qi(this: *mut Target, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    // SAFETY: COM's rules: `out` is valid; `this` is our object.
    unsafe {
        if out.is_null() {
            return E_POINTER;
        }
        let iid = &*iid;
        if guid_eq(iid, &IID_UNKNOWN) || guid_eq(iid, &IID_DROP_TARGET) {
            target_add_ref(this);
            *out = this.cast();
            S_OK
        } else {
            *out = null_mut();
            E_NOINTERFACE
        }
    }
}

fn guid_eq(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

unsafe extern "system" fn target_add_ref(this: *mut Target) -> u32 {
    // SAFETY: a live object.
    unsafe { (*this).refs.fetch_add(1, Ordering::SeqCst) + 1 }
}

unsafe extern "system" fn target_release(this: *mut Target) -> u32 {
    // SAFETY: a live object; freed by the last reference (made by Box::into_raw).
    unsafe {
        let left = (*this).refs.fetch_sub(1, Ordering::SeqCst) - 1;
        if left == 0 {
            drop(Box::from_raw(this));
        }
        left
    }
}

/// The pointer's place in the window's own pixels.
fn client_point(hwnd: HWND, pt: POINTL) -> (i32, i32) {
    let mut p = POINT { x: pt.x, y: pt.y };
    // SAFETY: our own window and a valid point.
    unsafe { ScreenToClient(hwnd, &mut p) };
    (p.x, p.y)
}

impl Target {
    fn over(&self, state: u32, pt: POINTL) -> Over {
        let (x, y) = client_point(self.hwnd, pt);
        let (files, right) = self.files.borrow().clone().unwrap_or_default();
        Over { x, y, keys: keys_of(state), right, files, own: own_drag(), offered: self.offered.get() }
    }
}

unsafe extern "system" fn target_enter(this: *mut Target, data: *mut c_void, state: u32, pt: POINTL, effect: *mut u32) -> HRESULT {
    // SAFETY: OLE passes a live data object and a valid effect pointer.
    unsafe {
        let t = &*this;
        let files = if data.is_null() { Vec::new() } else { read_files(data) };
        let right = state & MK_RBUTTON != 0;
        *t.files.borrow_mut() = Some((files, right));
        t.offered.set(*effect);
        let over = t.over(state, pt);
        let e = allowed((t.handler)(t.hwnd, Phase::Enter, &over), *effect);
        *effect = effect_bits(e);
    }
    S_OK
}

unsafe extern "system" fn target_over(this: *mut Target, state: u32, pt: POINTL, effect: *mut u32) -> HRESULT {
    // SAFETY: as above.
    unsafe {
        let t = &*this;
        t.offered.set(*effect);
        let over = t.over(state, pt);
        let e = allowed((t.handler)(t.hwnd, Phase::Over, &over), *effect);
        *effect = effect_bits(e);
    }
    S_OK
}

unsafe extern "system" fn target_leave(this: *mut Target) -> HRESULT {
    // SAFETY: as above.
    unsafe {
        let t = &*this;
        let over = t.over(0, POINTL { x: i32::MIN / 2, y: i32::MIN / 2 });
        (t.handler)(t.hwnd, Phase::Leave, &over);
        t.files.borrow_mut().take();
    }
    S_OK
}

unsafe extern "system" fn target_drop(this: *mut Target, data: *mut c_void, state: u32, pt: POINTL, effect: *mut u32) -> HRESULT {
    // SAFETY: as above.
    unsafe {
        let t = &*this;
        let offered = *effect;
        t.offered.set(offered);
        // The files are asked for again now, as Explorer does at the drop (GitHub issue 34): a
        // source may hand over only at the drop what exists only then. 7-Zip's File Manager
        // offers an empty placeholder folder while an item of an archive is dragged and extracts
        // the item at the first request after the button is let go, giving its real path. The
        // request is a call into the source's process and waits for it (as in Explorer), so it
        // is made only when a drop here could act at all (the review of 2026-12-09, 3); a
        // right-button drop always asks, its menu needs the true list.
        if !data.is_null() {
            let (entered, right) = t.files.borrow().clone().unwrap_or_default();
            let asks = right || (t.handler)(t.hwnd, Phase::Takes, &t.over(state, pt)).is_some();
            let at_drop = if asks {
                files_at_drop(entered, read_files(data))
            } else {
                log("drag and drop: the place shown takes nothing the source offers; the source was not asked for its files again");
                Vec::new()
            };
            *t.files.borrow_mut() = Some((at_drop, right));
        }
        let over = t.over(state, pt);
        // How a copy or move started by this drop tells when it is done (`drop_job`).
        let way = way_of(data, over.own.is_some());
        let answered_after = matches!(way, Way::Wait);
        WAY.with(|w| *w.borrow_mut() = Some(way));
        WAITED_INSTEAD.with(|w| w.set(false));
        let _ = allowed((t.handler)(t.hwnd, Phase::Drop, &over), offered);
        let answered_after = answered_after || WAITED_INSTEAD.with(|w| w.replace(false));
        // Taken whatever it is, so no way is left for a later copy outside a drop (XP's task
        // pane's Move and Copy; checked for the review of 2026-11-30, 11).
        if let Some(Way::Later(cap)) = WAY.with(|w| w.borrow_mut().take()) {
            release(cap); // nothing was copied or moved: the source is not asked to wait
        }
        let finished = wait_for_drop_jobs();
        t.files.borrow_mut().take();
        // What the source is told is what happened (the review of 2026-12-09, 6): a copy only
        // once it really finished, whole; a move carried out here as nothing (the shell's
        // "optimized move": the source deletes nothing); a failed or cancelled operation, a
        // shortcut, a Recycle Bin drop, a question still waiting, a drop answered before its work
        // is done (Bevel95's own drags; a source that can wait, told by EndOperation instead):
        // nothing.
        let told = if answered_after { told_of(finished) & offered } else { DROPEFFECT_NONE };
        // Another program's data object is also told on itself, as Explorer tells it (the
        // documented "Performed DropEffect", the reliable answer, and "Logical Performed
        // DropEffect", what was done): only what finished, never a move as performed.
        if answered_after && finished != DROPEFFECT_NONE && !data.is_null() {
            tell_performed(data, told, finished);
        }
        *effect = told;
    }
    S_OK
}

/// What the source is told for an operation that `finished` (DROPEFFECT_MOVE or _COPY: what was
/// wholly done; NONE: nothing finished): a copy as itself; a move done here, or nothing, as
/// DROPEFFECT_NONE (the shell's "optimized move": the source deletes nothing).
fn told_of(finished: u32) -> u32 {
    if finished == DROPEFFECT_COPY { DROPEFFECT_COPY } else { DROPEFFECT_NONE }
}

/// The files of a drop: what the source gives at the drop (`at_drop`, asked for again then, as
/// Explorer asks), whatever it gave while the drag went on (`entered`). A source that gave files
/// then and none now drops nothing (the "no" sign, nothing done). Logged when they differ (their
/// number only: no names from outside Bevel95 go into the log).
fn files_at_drop(entered: Vec<String>, at_drop: Vec<String>) -> Vec<String> {
    if entered != at_drop {
        log(&format!(
            "drag and drop: the source gave other files at the drop than while dragging ({} then, {} now); the drop takes those of the drop",
            entered.len(),
            at_drop.len()
        ));
    }
    at_drop
}

/// Tells `data` what the drop did, as Explorer does after a drop: "Performed DropEffect"
/// (`performed`: what the source must act on) and "Logical Performed DropEffect" (`logical`: the
/// operation as the person sees it). A source that takes neither is not asked again.
unsafe fn tell_performed(data: *mut c_void, performed: u32, logical: u32) {
    for (name, value) in [("Performed DropEffect", performed), ("Logical Performed DropEffect", logical)] {
        // SAFETY: a live data object; the block is the object's once SetData takes it (release
        // TRUE), else freed here.
        unsafe {
            let block = windows_sys::Win32::System::Memory::GlobalAlloc(windows_sys::Win32::System::Memory::GMEM_MOVEABLE, 4);
            if block.is_null() {
                return;
            }
            let p = windows_sys::Win32::System::Memory::GlobalLock(block) as *mut u32;
            if p.is_null() {
                windows_sys::Win32::Foundation::GlobalFree(block);
                return;
            }
            *p = value;
            windows_sys::Win32::System::Memory::GlobalUnlock(block);
            let mut medium = STGMEDIUM { tymed: TYMED_HGLOBAL as u32, ..Default::default() };
            medium.u.hGlobal = block;
            let format = FORMATETC { cfFormat: registered(name), ptd: null_mut(), dwAspect: DVASPECT_CONTENT, lindex: -1, tymed: TYMED_HGLOBAL as u32 };
            if method::<SetData>(data, SET_DATA)(data, &format, &medium, 1) < 0 {
                windows_sys::Win32::Foundation::GlobalFree(block);
            }
        }
    }
}

/// A clipboard format registered by name (the shell's own names are registered formats too).
fn registered(name: &str) -> u16 {
    let w = wide(name);
    // SAFETY: a valid null-terminated name.
    unsafe { windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW(w.as_ptr()) as u16 }
}

/// For live tests (`folders.exe`'s test drop): a drop of `files` from another program that
/// offers `offered`, at the window's own pixel (`x`, `y`), carried through the same steps as one
/// by OLE (DragOver, then Drop, each narrowed and answered as above). Returns what the source
/// would be told (DROPEFFECT_*).
pub fn test_drop(hwnd: HWND, handler: Handler, files: Vec<String>, offered: u32, x: i32, y: i32) -> u32 {
    let mut target = Target {
        vtbl: &TARGET_VTBL,
        refs: AtomicU32::new(1),
        hwnd,
        handler,
        files: RefCell::new(Some((files, false))),
        offered: Cell::new(offered),
    };
    let mut p = POINT { x, y };
    // SAFETY: our own window; `target` lives on this stack for both calls and is never handed
    // to COM (no reference is taken or released).
    unsafe {
        windows_sys::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut p);
        let pt = POINTL { x: p.x, y: p.y };
        let this: *mut Target = &mut target;
        let mut effect = offered;
        target_over(this, 0, pt, &mut effect);
        let mut effect = offered;
        target_drop(this, null_mut(), 0, pt, &mut effect);
        effect
    }
}

/// The files a data object holds (CF_HDROP), or none.
unsafe fn read_files(data: *mut c_void) -> Vec<String> {
    let format = FORMATETC { cfFormat: CF_HDROP, ptd: null_mut(), dwAspect: DVASPECT_CONTENT, lindex: -1, tymed: TYMED_HGLOBAL as u32 };
    let mut medium = STGMEDIUM::default();
    // SAFETY: a live data object; the medium is released after reading.
    unsafe {
        let hr = method::<GetData>(data, GET_DATA)(data, &format, &mut medium);
        if hr < 0 {
            if hr != DV_E_FORMATETC {
                log(&format!("drag and drop: the dragged data gave no files (0x{hr:08X})"));
            }
            return Vec::new();
        }
        let out = if medium.tymed == TYMED_HGLOBAL as u32 { files_of_block(medium.u.hGlobal) } else { Vec::new() };
        ReleaseStgMedium(&mut medium);
        out
    }
}

/// At most this many names in one dropped list, and this many characters in one name (Windows'
/// longest path): a list beyond either is refused whole (the review of 2026-12-09, finding 4).
const MOST_FILES: usize = 100_000;
const LONGEST_NAME: usize = 32_767;
/// The DROPFILES header: pFiles (4 bytes), pt (8), fNC (4), fWide (4).
const DROPFILES_HEADER: usize = 20;

/// The file names of a CF_HDROP block (a drop's, or the clipboard's), read by our own bounded
/// reader instead of DragQueryFileW, which trusts the block (the review of 2026-12-09, finding 4):
/// the block's own size (GlobalSize), the list's start inside it, wide or ANSI as the block says,
/// every name ending inside the block, the list's ending, at most `MOST_FILES` names of at most
/// `LONGEST_NAME` characters, in one pass. A block that breaks a bound gives no files at all (the
/// drop is refused) and one log line of numbers.
pub(crate) unsafe fn files_of_block(block: windows_sys::Win32::Foundation::HGLOBAL) -> Vec<String> {
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    if block.is_null() {
        return Vec::new();
    }
    // SAFETY: a memory block the caller holds; read only within the size Windows gives for it,
    // while it is locked.
    unsafe {
        let size = GlobalSize(block);
        let p = GlobalLock(block) as *const u8;
        if p.is_null() || size == 0 {
            if !p.is_null() {
                GlobalUnlock(block);
            }
            log(&format!("drag and drop: a dropped file list could not be read (size {size})"));
            return Vec::new();
        }
        let bytes = std::slice::from_raw_parts(p, size);
        let parsed = parse_drop_list(bytes, ansi_text);
        GlobalUnlock(block);
        match parsed {
            Ok(files) => files,
            Err(broken) => {
                log(&format!(
                    "drag and drop: a dropped file list broke a bound (case {}, {} bytes, list at {}, wide {}, {} names read); no files taken",
                    broken.case as u8, size, broken.at, u8::from(broken.wide), broken.names
                ));
                Vec::new()
            }
        }
    }
}

/// Which bound a dropped file list broke (numbers only go to the log).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bound {
    /// Shorter than the DROPFILES header.
    Header = 1,
    /// The list starts inside the header or beyond the block's end.
    Start = 2,
    /// A name, or the list, does not end inside the block.
    Ending = 3,
    /// More than `MOST_FILES` names.
    TooMany = 4,
    /// A name longer than `LONGEST_NAME` characters.
    TooLong = 5,
    /// A name that is not a whole path (`whole_path`).
    NotWhole = 6,
}

/// Whether `name` is a whole path, the only kind a drop or Paste takes (the review of 82544f6,
/// finding 3): a drive letter, ":\" and something after it, or a network path
/// "\\server\share\..." with a server and a share; never a relative name, "C:" alone or "C:x",
/// and never one with a null inside.
fn whole_path(name: &str) -> bool {
    if name.contains('\0') {
        return false;
    }
    let b = name.as_bytes();
    if b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' {
        return true;
    }
    match name.strip_prefix("\\\\") {
        Some(rest) => {
            let mut parts = rest.splitn(3, '\\');
            let (server, share) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            !server.is_empty() && !share.is_empty()
        }
        None => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Broken {
    case: Bound,
    at: usize,
    wide: bool,
    names: usize,
}

/// The names in a CF_HDROP block's bytes (`block`: the whole block, header first), or the bound
/// it broke. `ansi` turns an ANSI name (the system's code page) into text. Linear in the block's
/// size; nothing outside `block` is read. An empty list (its ending first) is no names.
fn parse_drop_list(block: &[u8], ansi: impl Fn(&[u8]) -> String) -> Result<Vec<String>, Broken> {
    let mut broken = Broken { case: Bound::Header, at: 0, wide: false, names: 0 };
    if block.len() < DROPFILES_HEADER {
        return Err(broken);
    }
    let word = |at: usize| u32::from_le_bytes([block[at], block[at + 1], block[at + 2], block[at + 3]]);
    let start = word(0) as usize;
    broken.at = start;
    broken.wide = word(16) != 0;
    if start < DROPFILES_HEADER || start > block.len() {
        broken.case = Bound::Start;
        return Err(broken);
    }
    let list = &block[start..];
    let mut out = Vec::new();
    // Each name as the units between its start and its ending zero; the list's ending is an
    // empty name. A wide list counts whole two-byte units only: an odd last byte is never read.
    let unit_size = if broken.wide { 2 } else { 1 };
    let units = list.len() / unit_size;
    let unit = |i: usize| if broken.wide { u16::from_le_bytes([list[2 * i], list[2 * i + 1]]) } else { u16::from(list[i]) };
    let mut from = 0;
    let mut i = 0;
    loop {
        if i >= units {
            broken.case = Bound::Ending;
            broken.names = out.len();
            return Err(broken);
        }
        if unit(i) == 0 {
            if i == from {
                return Ok(out);
            }
            if out.len() == MOST_FILES {
                broken.case = Bound::TooMany;
                broken.names = out.len();
                return Err(broken);
            }
            let name = if broken.wide {
                let wide: Vec<u16> = (from..i).map(unit).collect();
                String::from_utf16_lossy(&wide)
            } else {
                ansi(&list[from..i])
            };
            if !whole_path(&name) {
                broken.case = Bound::NotWhole;
                broken.names = out.len();
                return Err(broken);
            }
            out.push(name);
            from = i + 1;
        } else if i - from >= LONGEST_NAME {
            broken.case = Bound::TooLong;
            broken.names = out.len();
            return Err(broken);
        }
        i += 1;
    }
}

/// An ANSI name (the system's code page, as an ANSI CF_HDROP has it) as text.
fn ansi_text(bytes: &[u8]) -> String {
    use windows_sys::Win32::Globalization::{CP_ACP, MultiByteToWideChar};
    if bytes.is_empty() {
        return String::new();
    }
    let len = bytes.len().min(i32::MAX as usize) as i32;
    // SAFETY: a byte slice of the length given; the buffer of the length Windows asked for.
    unsafe {
        let n = MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), len, null_mut(), 0);
        if n <= 0 {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        let mut buf = vec![0u16; n as usize];
        let n = MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), len, buf.as_mut_ptr(), n);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

// ---------------------------------------------------------------------------------------------
// Files that vanish when the drag call returns (the safety review of 2026-11-18, "suspected 1",
// proven: a source that deleted its file the moment its drag call returned left nothing for the
// copy, which starts on a thread of its own). Archive and mail programs hand over files they
// extracted to a temporary folder and delete them so. Windows' Explorer, as a target, carries out
// a drop from such a source before its Drop returns; a source may instead say it can wait
// (IDataObjectAsyncCapability), and is then told when the work is done.

const IID_ASYNC: GUID = GUID::from_u128(0x3D8B0590_F691_11D2_8EA9_006097DF5BD4);
/// IDataObjectAsyncCapability's table: IUnknown's three, then SetAsyncMode, GetAsyncMode,
/// StartOperation, InOperation, EndOperation.
const GET_ASYNC_MODE: usize = 4;
const START_OPERATION: usize = 5;
const END_OPERATION: usize = 7;
/// IDataObject's QueryGetData and SetData.
const QUERY_GET_DATA: usize = 5;
const SET_DATA: usize = 7;
type QueryInterface = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type GetAsyncMode = unsafe extern "system" fn(*mut c_void, *mut windows_sys::core::BOOL) -> HRESULT;
type StartOperation = unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT;
type EndOperation = unsafe extern "system" fn(*mut c_void, HRESULT, *mut c_void, u32) -> HRESULT;
type QueryGetData = unsafe extern "system" fn(*mut c_void, *const FORMATETC) -> HRESULT;
type SetData = unsafe extern "system" fn(*mut c_void, *const FORMATETC, *const STGMEDIUM, windows_sys::core::BOOL) -> HRESULT;

/// How the copy or move of the drop being carried out tells it is done.
enum Way {
    /// As before: on its own thread, the drop answered at once (a drag of Bevel95's own: its
    /// files stay where they are until Bevel95 moves them).
    Now,
    /// Another program that may delete its files when its drag call returns: the drop answers
    /// only once the work is done (the window's messages are handled meanwhile).
    Wait,
    /// Another program that said it can wait (its async capability, a reference of ours): it is
    /// told when the work starts and when it is done; the drop answers at once.
    Later(*mut c_void),
}

/// What a drop's job wholly finished (DROPEFFECT_MOVE or _COPY; NONE: nothing, or not wholly),
/// set by the job's thread before it signals.
type Finished = std::sync::Arc<AtomicU32>;

thread_local! {
    static WAY: RefCell<Option<Way>> = const { RefCell::new(None) };
    /// The events of the jobs this drop waits for with what each finished, and sources to tell
    /// afterwards (if telling them from the job's thread could not be arranged).
    static WAITS: RefCell<Vec<(HANDLE, Finished)>> = const { RefCell::new(Vec::new()) };
    static END_AFTER: RefCell<Vec<(*mut c_void, Finished)>> = const { RefCell::new(Vec::new()) };
    /// This drop's source said it can wait but refused StartOperation: the drop waited for its job
    /// instead and answers as for a source that cannot wait (`drop_job`, `target_drop`).
    static WAITED_INSTEAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What a source that can wait is told by EndOperation for what `finished`: its result (S_OK
/// only when something wholly finished) and the effect (`told_of`).
fn end_of(finished: u32) -> (HRESULT, u32) {
    let hr = if finished == DROPEFFECT_NONE { windows_sys::Win32::Foundation::E_FAIL } else { S_OK };
    (hr, told_of(finished))
}

/// The format that marks a drag of Bevel95's own (between its two programs): what it drags stays
/// where it is until Bevel95 moves it, so such a drop is carried out as before.
fn own_format() -> u16 {
    static FORMAT: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
    *FORMAT.get_or_init(|| {
        let name = wide("Bevel95 drag");
        // SAFETY: a valid null-terminated name.
        unsafe { windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW(name.as_ptr()) as u16 }
    })
}

fn own_formatetc() -> FORMATETC {
    FORMATETC { cfFormat: own_format(), ptd: null_mut(), dwAspect: DVASPECT_CONTENT, lindex: -1, tymed: TYMED_HGLOBAL as u32 }
}

/// Marks a data object of Bevel95's own drag (`own_format`).
unsafe fn mark_own(data: *mut c_void) {
    // SAFETY: a live data object; the block is the object's once SetData takes it.
    unsafe {
        let block = windows_sys::Win32::System::Memory::GlobalAlloc(windows_sys::Win32::System::Memory::GMEM_MOVEABLE, 4);
        if block.is_null() {
            return;
        }
        let mut medium = STGMEDIUM { tymed: TYMED_HGLOBAL as u32, ..Default::default() };
        medium.u.hGlobal = block;
        let format = own_formatetc();
        if method::<SetData>(data, SET_DATA)(data, &format, &medium, 1) < 0 {
            windows_sys::Win32::Foundation::GlobalFree(block);
            log("drag and drop: the drag could not be marked as Bevel95's own");
        }
    }
}

/// How a drop from `data` is carried out (`own`: a drag of this program).
unsafe fn way_of(data: *mut c_void, own: bool) -> Way {
    if own {
        return Way::Now;
    }
    if data.is_null() {
        return Way::Wait;
    }
    // SAFETY: a live data object handed to Drop; the capability's reference is ours.
    unsafe {
        let format = own_formatetc();
        if method::<QueryGetData>(data, QUERY_GET_DATA)(data, &format) == S_OK {
            return Way::Now;
        }
        let mut cap: *mut c_void = null_mut();
        if method::<QueryInterface>(data, 0)(data, &IID_ASYNC, &mut cap) >= 0 && !cap.is_null() {
            let mut on: windows_sys::core::BOOL = 0;
            if method::<GetAsyncMode>(cap, GET_ASYNC_MODE)(cap, &mut on) >= 0 && on != 0 {
                return Way::Later(cap);
            }
            release(cap);
        }
    }
    Way::Wait
}

/// What a copy or move started by a drop does when it is done (`drop_job`): kept by the job's
/// thread and dropped at its end, also when it unwinds. The job says what it wholly finished
/// (`finished`) before; a job that unwinds or fails finished nothing.
pub struct DropJob {
    finish: Finish,
    finished: Option<Effect>,
}

enum Finish {
    Nothing,
    /// Notes what finished and sets the event the drop waits for.
    Signal(HANDLE, Finished),
    /// Tells the source (its capability, marshaled to the job's thread) what finished.
    End(*mut c_void),
}

// SAFETY: an event handle may be set from any thread; the stream is made to be unmarshaled on
// another thread, once.
unsafe impl Send for DropJob {}

impl DropJob {
    /// The job wholly did `effect` (every item moved or copied as planned, Windows' machinery
    /// reporting no error and nothing cancelled): only then is the source told a copy.
    pub(crate) fn finished(&mut self, effect: Effect) {
        self.finished = Some(effect);
    }
}

impl Drop for DropJob {
    fn drop(&mut self) {
        let finished = match self.finished {
            Some(Effect::Move) => DROPEFFECT_MOVE,
            Some(Effect::Copy) => DROPEFFECT_COPY,
            _ => DROPEFFECT_NONE,
        };
        // SAFETY: our own event (closed by the drop's thread only after it is set); the stream
        // from `CoMarshalInterThreadInterfaceInStream`, used once.
        unsafe {
            match &self.finish {
                Finish::Nothing => {}
                Finish::Signal(event, out) => {
                    out.store(finished, Ordering::SeqCst);
                    windows_sys::Win32::System::Threading::SetEvent(*event);
                }
                Finish::End(stream) => {
                    let mut cap: *mut c_void = null_mut();
                    let hr = windows_sys::Win32::System::Com::StructuredStorage::CoGetInterfaceAndReleaseStream(*stream, &IID_ASYNC, &mut cap);
                    if hr >= 0 && !cap.is_null() {
                        let (result, told) = end_of(finished);
                        method::<EndOperation>(cap, END_OPERATION)(cap, result, null_mut(), told);
                        release(cap);
                    } else {
                        log(&format!("drag and drop: the source could not be told the drop is done (0x{hr:08X})"));
                    }
                }
            }
        }
    }
}

/// For `file_ops::drop_files`, on the window's thread while it carries out a drop: how its copy
/// or move must tell when it is done. Outside a drop (Paste, XP's task pane, a test's own
/// message), or for a drag of Bevel95's own, nothing.
pub(crate) fn drop_job() -> DropJob {
    let job = |finish| DropJob { finish, finished: None };
    let way = WAY.with(|w| w.borrow_mut().take());
    // The drop waits for this job before it answers (a source that cannot wait, or one that would
    // not start waiting).
    let waited = || {
        // SAFETY: a plain call; the event is closed by `wait_for_drop_jobs`.
        let event = unsafe { windows_sys::Win32::System::Threading::CreateEventW(null(), 1, 0, null()) };
        if event.is_null() {
            log_win32("CreateEventW (a drop that waits for its copy)");
            return job(Finish::Nothing);
        }
        let out = Finished::default();
        WAITS.with(|w| w.borrow_mut().push((event, out.clone())));
        job(Finish::Signal(event, out))
    };
    // SAFETY: plain calls; the capability is ours (from `way_of`) and released here.
    unsafe {
        match way {
            None | Some(Way::Now) => job(Finish::Nothing),
            Some(Way::Wait) => waited(),
            Some(Way::Later(cap)) => {
                // A source that said it can wait but refuses to start: it never agreed to keep its
                // files, so the drop waits for the job as for a source that cannot wait, answers
                // with what finished, and is never told an end of a start it did not take (an
                // outside review of 2026-12-12, finding 28).
                let started = method::<StartOperation>(cap, START_OPERATION)(cap, null_mut());
                if started < 0 {
                    log(&format!("drag and drop: the source would not start waiting (0x{started:08X}); the drop waits for its copy instead"));
                    release(cap);
                    WAITED_INSTEAD.with(|w| w.set(true));
                    return waited();
                }
                let mut stream: *mut c_void = null_mut();
                let hr = windows_sys::Win32::System::Com::Marshal::CoMarshalInterThreadInterfaceInStream(&IID_ASYNC, cap, &mut stream);
                if hr >= 0 && !stream.is_null() {
                    release(cap);
                    return job(Finish::End(stream));
                }
                // Not to be told from the job's thread: the drop waits, then tells it here.
                log(&format!("drag and drop: the source's wait could not be passed on (0x{hr:08X}); the drop waits instead"));
                let out = Finished::default();
                END_AFTER.with(|e| e.borrow_mut().push((cap, out.clone())));
                let event = windows_sys::Win32::System::Threading::CreateEventW(null(), 1, 0, null());
                if event.is_null() {
                    return job(Finish::Nothing);
                }
                WAITS.with(|w| w.borrow_mut().push((event, out.clone())));
                job(Finish::Signal(event, out))
            }
        }
    }
}

/// After a drop's handler: waits for the jobs it started that must be done before the drop
/// answers (`Way::Wait`), handling the thread's messages meanwhile so the windows keep painting
/// and answering (Windows' progress window runs on the job's thread). Returns what they wholly
/// finished (DROPEFFECT_MOVE or _COPY when every job finished that; else NONE).
fn wait_for_drop_jobs() -> u32 {
    let waits = WAITS.with(|w| std::mem::take(&mut *w.borrow_mut()));
    let started = std::time::Instant::now();
    let mut quit = None;
    for (event, _) in &waits {
        // SAFETY: our own events, waited for and closed here; the thread's messages handled.
        unsafe {
            loop {
                let r = MsgWaitForMultipleObjects(1, event as *const HANDLE, 0, u32::MAX, QS_ALLINPUT);
                if r == WAIT_OBJECT_0 {
                    break;
                }
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_QUIT {
                        quit = Some(msg.wParam as i32);
                        continue;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if r != WAIT_OBJECT_0 + 1 {
                    log_win32("MsgWaitForMultipleObjects (a drop that waits for its copy)");
                    break;
                }
            }
            windows_sys::Win32::Foundation::CloseHandle(*event);
        }
    }
    for (cap, out) in END_AFTER.with(|e| std::mem::take(&mut *e.borrow_mut())) {
        let (result, told) = end_of(out.load(Ordering::SeqCst));
        // SAFETY: our reference of the source's capability, used and released once.
        unsafe {
            method::<EndOperation>(cap, END_OPERATION)(cap, result, null_mut(), told);
            release(cap);
        }
    }
    let all: Vec<u32> = waits.iter().map(|(_, out)| out.load(Ordering::SeqCst)).collect();
    let finished = match all.first() {
        Some(&first) if all.iter().all(|&f| f == first) => first,
        _ => DROPEFFECT_NONE,
    };
    if !waits.is_empty() {
        log(&format!(
            "drag and drop: a drop from another program answered once its work was done ({} ms; finished {finished})",
            started.elapsed().as_millis()
        ));
    }
    if let Some(code) = quit {
        // SAFETY: the WM_QUIT taken meanwhile goes back for the thread's own loop.
        unsafe { PostQuitMessage(code) };
    }
    finished
}

/// `hwnd` takes dragged files from now on; `handler` hears every step. Logged if Windows refuses.
pub fn register(hwnd: HWND, handler: Handler) {
    let target = Box::into_raw(Box::new(Target {
        vtbl: &TARGET_VTBL,
        refs: AtomicU32::new(1),
        hwnd,
        handler,
        files: RefCell::new(None),
        offered: Cell::new(0),
    }));
    // SAFETY: a live object; RegisterDragDrop keeps its own reference, ours is let go.
    unsafe {
        let hr = RegisterDragDrop(hwnd, target.cast());
        if hr < 0 {
            log(&format!("drag and drop: RegisterDragDrop 0x{hr:08X}"));
        }
        target_release(target);
    }
}

/// `hwnd` takes no more drops (before it is destroyed).
pub fn revoke(hwnd: HWND) {
    // SAFETY: a plain call; Windows lets go of its reference.
    unsafe { RevokeDragDrop(hwnd) };
}

/// Where a drop on a Bevel95 window goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dest {
    Folder(PathBuf),
    RecycleBin,
    /// It takes no files (My Computer, Control Panel, Printers, a window's title bar).
    Refuse,
}

/// What a drop of `files` into `dest` does with `keys` held, in `era`'s way
/// (`bevel_core::drag`): `None` refuses (the "no" sign): nothing dragged that is a file, a folder
/// into itself, or a move to where they already are.
pub fn effect_for(era: Era, dest: &Dest, files: &[String], keys: Keys) -> Option<Effect> {
    if files.is_empty() {
        return None;
    }
    match dest {
        Dest::Refuse => None,
        Dest::RecycleBin => Some(Effect::Move),
        Dest::Folder(dir) => {
            let dir = dir.to_string_lossy();
            let same_drive = files.iter().all(|f| drag::drive_of(f) == drag::drive_of(&dir));
            let programs = files.iter().all(|f| drag::is_program(f));
            let e = drag::effect(era, keys, same_drive, programs);
            // (the one rule, also for XP's task pane's Move and Copy)
            drag::drop_acts(e, files, &dir).then_some(e)
        }
    }
}

/// What a drop of `over`'s files into `dest` does, decided once for the pointer and the drop
/// (the safety review of 2026-11-18, A1): the look's wish (`effect_for`) narrowed by what the
/// source offers (`drag::narrow`); the Recycle Bin only for what may be moved. `None`: the "no"
/// sign, and nothing is done.
pub fn drop_effect(era: Era, dest: &Dest, over: &Over) -> Option<Effect> {
    // Items already in a Recycle Bin (out of Windows' own Recycle Bin window) onto the Recycle
    // Bin: the "no" sign, nothing done, and the source told nothing was moved.
    if *dest == Dest::RecycleBin && over.files.iter().any(|f| drag::in_recycle_bin(f)) {
        return None;
    }
    match dest {
        // The look's wish within what is offered, a default that is not offered falling back to
        // what is, and the checks made on the effect chosen (`drag::folder_drop`; the review of
        // 2026-12-09, finding 1).
        Dest::Folder(dir) => drag::folder_drop(era, over.keys, &over.files, &dir.to_string_lossy(), over.offers()),
        _ => drag::narrow(effect_for(era, dest, &over.files, over.keys), over.offers(), *dest == Dest::RecycleBin),
    }
}

/// Whether a drop on `dest` could act at all from a source offering `offered`, whatever files it
/// gives (`Phase::Takes`): a folder takes anything offered; the Recycle Bin only a move; a place
/// that takes no files nothing.
pub fn takes(dest: &Dest, offered: Offered) -> Option<Effect> {
    match dest {
        Dest::Refuse => None,
        Dest::RecycleBin => offered.moves.then_some(Effect::Move),
        Dest::Folder(_) => [Effect::Move, Effect::Copy, Effect::Link].into_iter().find(|&e| offered.has(e)),
    }
}

/// What the right button's menu offers for a drop into `dest` (`only_move`: an icon moved about
/// in its own window), within what the source offers.
pub fn menu_effects(dest: &Dest, only_move: bool, over: &Over) -> Vec<Effect> {
    drag::menu_effects(over.offers(), only_move || *dest == Dest::RecycleBin)
}

// ---------------------------------------------------------------------------------------------
// A drag out of a Bevel95 window.

#[repr(C)]
struct SourceVtbl {
    query_interface: unsafe extern "system" fn(*mut Source, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut Source) -> u32,
    release: unsafe extern "system" fn(*mut Source) -> u32,
    query_continue: unsafe extern "system" fn(*mut Source, i32, u32) -> HRESULT,
    give_feedback: unsafe extern "system" fn(*mut Source, u32) -> HRESULT,
}

#[repr(C)]
struct Source {
    vtbl: *const SourceVtbl,
    refs: AtomicU32,
    right: bool,
    era: Era,
    ghost: Option<Ghost>,
}

static SOURCE_VTBL: SourceVtbl = SourceVtbl {
    query_interface: source_qi,
    add_ref: source_add_ref,
    release: source_release,
    query_continue: source_continue,
    give_feedback: source_feedback,
};

unsafe extern "system" fn source_qi(this: *mut Source, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    // SAFETY: COM's rules.
    unsafe {
        if out.is_null() {
            return E_POINTER;
        }
        let iid = &*iid;
        if guid_eq(iid, &IID_UNKNOWN) || guid_eq(iid, &IID_DROP_SOURCE) {
            source_add_ref(this);
            *out = this.cast();
            S_OK
        } else {
            *out = null_mut();
            E_NOINTERFACE
        }
    }
}

unsafe extern "system" fn source_add_ref(this: *mut Source) -> u32 {
    // SAFETY: a live object.
    unsafe { (*this).refs.fetch_add(1, Ordering::SeqCst) + 1 }
}

unsafe extern "system" fn source_release(this: *mut Source) -> u32 {
    // SAFETY: a live object, freed by its last reference.
    unsafe {
        let left = (*this).refs.fetch_sub(1, Ordering::SeqCst) - 1;
        if left == 0 {
            drop(Box::from_raw(this));
        }
        left
    }
}

/// Esc or the other button cancels (the Reference PCs); letting the dragging button go drops.
unsafe extern "system" fn source_continue(this: *mut Source, escape: i32, state: u32) -> HRESULT {
    // SAFETY: a live object.
    let right = unsafe { (*this).right };
    let (held, other) = if right { (MK_RBUTTON, MK_LBUTTON) } else { (MK_LBUTTON, MK_RBUTTON) };
    if escape != 0 || state & other != 0 {
        return DRAGDROP_S_CANCEL;
    }
    if state & held == 0 {
        return DRAGDROP_S_DROP;
    }
    S_OK
}

/// The look's pointer for what a drop would do here, and the dragged picture beside it.
unsafe extern "system" fn source_feedback(this: *mut Source, effect: u32) -> HRESULT {
    // SAFETY: a live object.
    let s = unsafe { &*this };
    let e = if effect & DROPEFFECT_MOVE != 0 {
        Some(Effect::Move)
    } else if effect & DROPEFFECT_COPY != 0 {
        Some(Effect::Copy)
    } else if effect & DROPEFFECT_LINK != 0 {
        Some(Effect::Link)
    } else {
        None
    };
    let cursor = drag_cursor(s.era, e);
    if !cursor.is_null() {
        // SAFETY: a cursor made by `drag_cursor`.
        unsafe { SetCursor(cursor) };
    }
    if let Some(g) = &s.ghost {
        g.follow();
    }
    S_OK
}

/// What a drag out of a window takes along and shows.
pub struct Out {
    /// The window it starts in.
    pub hwnd: HWND,
    /// The files and folders (whole paths).
    pub paths: Vec<String>,
    /// The look's own icons along (ids), which only move on the desktop they are on.
    pub others: Vec<String>,
    pub right: bool,
    pub era: Era,
    /// The look's dragged picture (0xAARRGGBB at 1×) and where its top left corner is from the
    /// pointer, in 1× pixels; and the size it is shown at.
    pub picture: Option<(Framebuffer, i32, i32)>,
    pub scale: Scale,
}

/// Runs a drag until it is dropped or cancelled (Windows' own loop: the program's windows keep
/// painting meanwhile). Returns what the drop did as the target reported it (`None`: cancelled,
/// refused, or a move the target carried out itself).
pub fn run(out: Out) -> Option<Effect> {
    let Out { hwnd, paths, others, right, era, picture, scale } = out;
    let data = data_object(&paths);
    if data.is_null() {
        return None;
    }
    // SAFETY: the live data object just made.
    unsafe { mark_own(data) };
    let ghost = picture.and_then(|(pic, dx, dy)| Ghost::new(&pic, dx, dy, scale));
    let source = Box::into_raw(Box::new(Source { vtbl: &SOURCE_VTBL, refs: AtomicU32::new(1), right, era, ghost }));
    OWN.with(|o| *o.borrow_mut() = Some(OwnDrag { source: hwnd, paths: paths.clone(), others, right }));
    let mut done = DROPEFFECT_NONE;
    // SAFETY: live objects for the call; both released after it.
    let hr = unsafe { DoDragDrop(data, source.cast(), DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK, &mut done) };
    OWN.with(|o| o.borrow_mut().take());
    // SAFETY: our references.
    unsafe {
        source_release(source);
        release(data);
    }
    if hr < 0 {
        log(&format!("drag and drop: DoDragDrop 0x{hr:08X}"));
    }
    if hr != DRAGDROP_S_DROP {
        return None;
    }
    match done {
        d if d & DROPEFFECT_MOVE != 0 => Some(Effect::Move),
        d if d & DROPEFFECT_COPY != 0 => Some(Effect::Copy),
        d if d & DROPEFFECT_LINK != 0 => Some(Effect::Link),
        _ => None,
    }
}

/// The shell's data object for `paths` (empty if there are none: only the look's own icons
/// move, on the desktop they are on). Null if Windows would not make one.
fn data_object(paths: &[String]) -> *mut c_void {
    // SAFETY: item lists made and freed here; the data object holds its own copies.
    unsafe {
        let pidls: Vec<*mut ITEMIDLIST> = paths
            .iter()
            .filter_map(|p| {
                let w = wide(p);
                let pidl = ILCreateFromPathW(w.as_ptr());
                (!pidl.is_null()).then_some(pidl)
            })
            .collect();
        if pidls.len() != paths.len() {
            log("drag and drop: an item list could not be made for a dragged item");
        }
        // One folder holding them all: that folder and their own ids, as Explorer gives them;
        // else the desktop and their whole lists (the desktop shows two folders' items).
        let parents: Vec<*mut ITEMIDLIST> = pidls
            .iter()
            .map(|&p| {
                let c = ILClone(p);
                if !c.is_null() {
                    ILRemoveLastID(c);
                }
                c
            })
            .collect();
        let one = parents.first().is_some_and(|&first| !first.is_null() && parents.iter().all(|&p| !p.is_null() && ILIsEqual(first, p) != 0));
        let mut folder: *mut ITEMIDLIST = null_mut();
        let children: Vec<*const ITEMIDLIST> = if one {
            folder = ILClone(parents[0]);
            pidls.iter().map(|&p| ILFindLastID(p) as *const ITEMIDLIST).collect()
        } else {
            if SHGetFolderLocation(null_mut(), CSIDL_DESKTOP as i32, null_mut(), 0, &mut folder) < 0 {
                folder = null_mut();
            }
            pidls.iter().map(|&p| p as *const ITEMIDLIST).collect()
        };
        let mut data: *mut c_void = null_mut();
        let hr = SHCreateDataObject(
            folder,
            children.len() as u32,
            if children.is_empty() { null() } else { children.as_ptr() },
            null_mut(),
            &IID_DATA_OBJECT,
            &mut data,
        );
        if hr < 0 || data.is_null() {
            log(&format!("drag and drop: SHCreateDataObject 0x{hr:08X}"));
            data = null_mut();
        }
        if !folder.is_null() {
            ILFree(folder);
        }
        for p in parents.into_iter().chain(pidls) {
            if !p.is_null() {
                CoTaskMemFree(p as *const c_void);
            }
        }
        data
    }
}

// ---------------------------------------------------------------------------------------------
// The pointers and the dragged picture.

thread_local! {
    static CURSORS: RefCell<HashMap<(u8, Option<Effect>), HCURSOR>> = RefCell::new(HashMap::new());
}

/// How many times the measured pixels are drawn: as big as Windows draws its own pointers.
fn factor() -> i32 {
    // SAFETY: a plain query.
    let size = unsafe { GetSystemMetrics(SM_CXCURSOR) };
    ((size + 16) / 32).max(1)
}

/// The look's drag pointer (made once per thread and kept for the program's life).
fn drag_cursor(era: Era, effect: Option<Effect>) -> HCURSOR {
    if let Some(c) = CURSORS.with(|c| c.borrow().get(&(era as u8, effect)).copied()) {
        return c;
    }
    let c = make_cursor(drag::pointer(era, effect));
    CURSORS.with(|m| m.borrow_mut().insert((era as u8, effect), c));
    c
}

/// A 32-bit top-down DIB section of `w` × `h` and its pixels.
unsafe fn dib(w: i32, h: i32) -> (HBITMAP, *mut u32) {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = null_mut();
    // SAFETY: a valid header; the bits belong to the bitmap.
    let bmp = unsafe { CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
    (bmp, bits.cast())
}

fn make_cursor(art: &drag::PointerArt) -> HCURSOR {
    let k = factor();
    let (w, h) = art.size();
    let side = ((w.max(h) * k + 31) / 32 * 32).max(32);
    // SAFETY: bitmaps made, used for the cursor (which copies them) and deleted.
    unsafe {
        let (color, bits) = dib(side, side);
        if color.is_null() || bits.is_null() {
            log_win32("CreateDIBSection (a drag pointer)");
            return null_mut();
        }
        for y in 0..side {
            for x in 0..side {
                let p = art.pixel(x / k, y / k);
                // Opaque pixels only: straight and premultiplied are the same.
                *bits.add((y * side + x) as usize) = p;
            }
        }
        let mask_bits = vec![0u8; (side / 8 * side) as usize];
        let mask = CreateBitmap(side, side, 1, 1, mask_bits.as_ptr().cast());
        let (hx, hy) = art.hot;
        let info = ICONINFO { fIcon: 0, xHotspot: (hx * k + k / 2) as u32, yHotspot: (hy * k + k / 2) as u32, hbmMask: mask, hbmColor: color };
        let cursor = CreateIconIndirect(&info);
        if cursor.is_null() {
            log_win32("CreateIconIndirect (a drag pointer)");
        }
        DeleteObject(color as HGDIOBJ);
        if !mask.is_null() {
            DeleteObject(mask as HGDIOBJ);
        }
        cursor
    }
}

const GHOST_CLASS: &str = "Bevel95DragPicture";

/// The see-through window that carries the dragged picture beside the pointer. It takes no
/// clicks (Windows looks through it for the window under the pointer) and shows only over
/// Bevel95's own windows (98 showed it only over the shell's; another program just gets the
/// pointer).
struct Ghost {
    hwnd: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    /// The picture's top left corner from the pointer, in screen pixels.
    offset: (i32, i32),
    size: (i32, i32),
    shown: Cell<bool>,
}

impl Ghost {
    fn new(pic: &Framebuffer, dx: i32, dy: i32, scale: Scale) -> Option<Ghost> {
        let s = scale;
        // Premultiplied, as UpdateLayeredWindow wants it, before it is enlarged: a size between
        // whole numbers then mixes the edges' colors by how much of each shows (never by light:
        // `enlarge_premultiplied`).
        let mut pre = pic.clone();
        for p in &mut pre.pixels {
            let a = *p >> 24;
            let ch = |sh: u32| (((*p >> sh) & 0xFF) * a / 255) << sh;
            *p = (a << 24) | ch(16) | ch(8) | ch(0);
        }
        let big = s.enlarge_premultiplied(&pre);
        let (w, h) = (big.width, big.height);
        if w <= 0 || h <= 0 {
            return None;
        }
        // SAFETY: a class with Windows' own procedure; objects made here are freed in `drop`.
        unsafe {
            let class = wide(GHOST_CLASS);
            let wc = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), lpszClassName: class.as_ptr(), ..Default::default() };
            RegisterClassW(&wc); // a second time fails harmlessly
            let style: u32 = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let hwnd = CreateWindowExW(style, class.as_ptr(), null(), WS_POPUP, 0, 0, w, h, null_mut(), null_mut(), null_mut(), null());
            if hwnd.is_null() {
                log_win32("CreateWindowExW (the dragged picture)");
                return None;
            }
            let (bitmap, bits) = dib(w, h);
            if bitmap.is_null() || bits.is_null() {
                log_win32("CreateDIBSection (the dragged picture)");
                DestroyWindow(hwnd);
                return None;
            }
            std::ptr::copy_nonoverlapping(big.pixels.as_ptr(), bits, big.pixels.len());
            let dc = CreateCompatibleDC(null_mut());
            let old = SelectObject(dc, bitmap as HGDIOBJ);
            let ghost = Ghost { hwnd, dc, bitmap, old, offset: (s.at(dx), s.at(dy)), size: (w, h), shown: Cell::new(false) };
            ghost.follow();
            Some(ghost)
        }
    }

    /// Moves the picture to the pointer; shown over Bevel95's windows only.
    fn follow(&self) {
        let mut p = POINT::default();
        // SAFETY: plain calls on our own window and objects.
        unsafe {
            GetCursorPos(&mut p);
            let at = POINT { x: p.x + self.offset.0, y: p.y + self.offset.1 };
            let ours = is_ours(WindowFromPoint(p));
            if ours {
                let size = SIZE { cx: self.size.0, cy: self.size.1 };
                let src = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                if !self.shown.get() {
                    let screen = GetDC(null_mut());
                    if UpdateLayeredWindow(self.hwnd, screen, &at, &size, self.dc, &src, 0, &blend, ULW_ALPHA) == 0 {
                        log_win32("UpdateLayeredWindow (the dragged picture)");
                    }
                    ReleaseDC(null_mut(), screen);
                    ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                    self.shown.set(true);
                }
                SetWindowPos(self.hwnd, HWND_TOPMOST, at.x, at.y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                // Under the bar's Monitor Lines (`on_top`; brief 102).
                crate::on_top::shown();
            } else if self.shown.get() {
                ShowWindow(self.hwnd, SW_HIDE);
                self.shown.set(false);
            }
        }
    }
}

impl Drop for Ghost {
    fn drop(&mut self) {
        // SAFETY: our own objects, each freed once.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteDC(self.dc);
            DeleteObject(self.bitmap as HGDIOBJ);
            DestroyWindow(self.hwnd);
        }
    }
}

/// Whether `hwnd` belongs to one of Bevel95's windows (the kit's or the desktop's).
fn is_ours(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
    // SAFETY: plain queries.
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    let mut buf = [0u16; 64];
    // SAFETY: a buffer of the length given.
    let n = unsafe { GetClassNameW(if root.is_null() { hwnd } else { root }, buf.as_mut_ptr(), buf.len() as i32) };
    let name = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    name == crate::kit::KIT_CLASS || name == "Bevel95Desktop"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// A drop from another program (no mark of Bevel95's own, no word that it can wait) answers
    /// only once its copy is done, so a source that deletes its file the moment its drag call
    /// returns (an archive or mail program's temporary file) leaves the copy whole; a drag of
    /// Bevel95's own answers at once, as before (the safety review of 2026-11-18, suspected 1:
    /// the copy started on its own thread after the answer and found the file gone).
    #[test]
    fn a_drop_from_another_program_answers_once_its_copy_is_done() {
        let dir = crate::undo::tests::scratch("drop waits");
        let src = dir.join("Bevel95 test temp.bin");
        let dst = dir.join("Bevel95 test copy.bin");
        std::fs::write(&src, vec![7u8; 1 << 20]).unwrap();
        // SAFETY: no data object: a source of another program that says nothing.
        WAY.with(|w| *w.borrow_mut() = Some(unsafe { way_of(null_mut(), false) }));
        let mut job = drop_job();
        let (s, d) = (src.clone(), dst.clone());
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            std::fs::copy(&s, &d).unwrap();
            job.finished(Effect::Copy);
        });
        let started = std::time::Instant::now();
        assert_eq!(wait_for_drop_jobs(), DROPEFFECT_COPY, "what the job wholly finished");
        assert!(started.elapsed() >= std::time::Duration::from_millis(250), "the drop waited for its copy");
        std::fs::remove_file(&src).unwrap(); // the source, the moment the drop answered
        assert_eq!(std::fs::metadata(&dst).map(|m| m.len()).ok(), Some(1 << 20), "the copy is whole");
        // A job that fails (or unwinds) finished nothing.
        // SAFETY: as above.
        WAY.with(|w| *w.borrow_mut() = Some(unsafe { way_of(null_mut(), false) }));
        drop(drop_job());
        assert_eq!(wait_for_drop_jobs(), DROPEFFECT_NONE);
        // A drag of Bevel95's own: nothing waits.
        // SAFETY: as above.
        WAY.with(|w| *w.borrow_mut() = Some(unsafe { way_of(null_mut(), true) }));
        assert!(matches!(drop_job().finish, Finish::Nothing));
        assert!(WAITS.with(|w| w.borrow().is_empty()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Bevel95's own drags between its two programs are marked and carried out as before; the
    /// shell's data object unmarked is "another program".
    #[test]
    fn a_drag_of_bevel95s_own_is_known_by_its_mark() {
        init();
        let dir = crate::undo::tests::scratch("drag mark");
        let file = dir.join("Bevel95 test marked.txt");
        std::fs::write(&file, b"x").unwrap();
        let data = data_object(&[file.to_string_lossy().into_owned()]);
        assert!(!data.is_null());
        // SAFETY: the live data object just made, released at the end.
        unsafe {
            let way = way_of(data, false);
            assert!(!matches!(way, Way::Now), "unmarked: another program's");
            if let Way::Later(cap) = way {
                release(cap);
            }
            mark_own(data);
            assert!(matches!(way_of(data, false), Way::Now), "marked: Bevel95's own");
            release(data);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    // A source as 7-Zip's File Manager drags an item out of an archive (GitHub issue 34; its
    // protocol read in its public source and recorded live, `private/probes/sevenzip-drop`): its
    // data object offers CF_HDROP alone; while the button is down the files are an empty
    // placeholder folder of its own in the temporary folder; at the first request after the
    // button is let go it extracts the item into that folder and gives the item's own path; it
    // takes what the target tells it by SetData; after its drag call it removes the folder.
    #[repr(C)]
    struct FakeVtbl {
        qi: unsafe extern "system" fn(*mut Fake, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut Fake) -> u32,
        release: unsafe extern "system" fn(*mut Fake) -> u32,
        get_data: unsafe extern "system" fn(*mut Fake, *const FORMATETC, *mut STGMEDIUM) -> HRESULT,
        get_data_here: unsafe extern "system" fn(*mut Fake) -> HRESULT,
        query_get_data: unsafe extern "system" fn(*mut Fake, *const FORMATETC) -> HRESULT,
        canonical: unsafe extern "system" fn(*mut Fake) -> HRESULT,
        set_data: unsafe extern "system" fn(*mut Fake, *const FORMATETC, *mut STGMEDIUM, windows_sys::core::BOOL) -> HRESULT,
        enum_formats: unsafe extern "system" fn(*mut Fake) -> HRESULT,
        advise: unsafe extern "system" fn(*mut Fake) -> HRESULT,
        unadvise: unsafe extern "system" fn(*mut Fake) -> HRESULT,
        enum_advise: unsafe extern "system" fn(*mut Fake) -> HRESULT,
    }

    #[repr(C)]
    struct Fake {
        vtbl: *const FakeVtbl,
        /// The placeholder folder (empty while dragging).
        folder: PathBuf,
        /// The button is let go: the next request extracts.
        released: Cell<bool>,
        /// What GetData answers at the drop instead of the files (a source whose files went away:
        /// DV_E_FORMATETC; any other error).
        error_at_drop: Option<HRESULT>,
        /// Requests made after the button was let go.
        asked: Cell<u32>,
        extracted: Cell<bool>,
        /// The extracted item's name.
        item: &'static str,
        /// What the target told by SetData: (format, value).
        told: RefCell<Vec<(u16, u32)>>,
        /// SetData fails (the block stays the target's to free).
        set_fails: bool,
        /// Says it can wait (IDataObjectAsyncCapability, async mode on).
        cap: FakeCap,
    }

    const ITEM: &str = "Bevel95 test inner.txt";

    unsafe extern "system" fn fake_qi(this: *mut Fake, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
        // SAFETY: test object; `out` valid.
        unsafe {
            if guid_eq(&*iid, &IID_UNKNOWN) || guid_eq(&*iid, &IID_DATA_OBJECT) {
                *out = this.cast();
                S_OK
            } else if guid_eq(&*iid, &IID_ASYNC) && (*this).cap.on {
                *out = (&raw mut (*this).cap).cast();
                S_OK
            } else {
                *out = null_mut();
                E_NOINTERFACE
            }
        }
    }
    unsafe extern "system" fn fake_ref(_: *mut Fake) -> u32 {
        1
    }
    unsafe extern "system" fn fake_not(_: *mut Fake) -> HRESULT {
        windows_sys::Win32::Foundation::E_NOTIMPL
    }
    unsafe extern "system" fn fake_get(this: *mut Fake, f: *const FORMATETC, m: *mut STGMEDIUM) -> HRESULT {
        // SAFETY: test object and valid pointers from the caller.
        unsafe {
            let t = &*this;
            if (*f).cfFormat != CF_HDROP {
                return DV_E_FORMATETC;
            }
            let paths: Vec<String> = if t.released.get() {
                t.asked.set(t.asked.get() + 1);
                if let Some(hr) = t.error_at_drop {
                    return hr;
                }
                if !t.extracted.get() {
                    std::fs::write(t.folder.join(t.item), b"A file inside the test archive.").unwrap();
                    t.extracted.set(true);
                }
                vec![t.folder.join(t.item).to_string_lossy().into_owned()]
            } else {
                vec![t.folder.to_string_lossy().into_owned()]
            };
            let bytes = drop_block(&paths);
            let block = windows_sys::Win32::System::Memory::GlobalAlloc(windows_sys::Win32::System::Memory::GMEM_MOVEABLE, bytes.len());
            let p = windows_sys::Win32::System::Memory::GlobalLock(block) as *mut u8;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            windows_sys::Win32::System::Memory::GlobalUnlock(block);
            *m = STGMEDIUM { tymed: TYMED_HGLOBAL as u32, ..Default::default() };
            (*m).u.hGlobal = block;
            S_OK
        }
    }
    unsafe extern "system" fn fake_query(_: *mut Fake, f: *const FORMATETC) -> HRESULT {
        // SAFETY: a valid format from the caller.
        if unsafe { (*f).cfFormat } == CF_HDROP { S_OK } else { DV_E_FORMATETC }
    }
    unsafe extern "system" fn fake_set(this: *mut Fake, f: *const FORMATETC, m: *mut STGMEDIUM, release_it: windows_sys::core::BOOL) -> HRESULT {
        // SAFETY: test object; the medium the caller gave, released here as asked.
        unsafe {
            let p = windows_sys::Win32::System::Memory::GlobalLock((*m).u.hGlobal) as *const u32;
            (*this).told.borrow_mut().push(((*f).cfFormat, *p));
            windows_sys::Win32::System::Memory::GlobalUnlock((*m).u.hGlobal);
            if (*this).set_fails {
                // Refused: the medium stays the caller's (it frees it).
                return windows_sys::Win32::Foundation::E_FAIL;
            }
            if release_it != 0 {
                ReleaseStgMedium(m);
            }
            S_OK
        }
    }

    static FAKE_VTBL: FakeVtbl = FakeVtbl {
        qi: fake_qi,
        add_ref: fake_ref,
        release: fake_ref,
        get_data: fake_get,
        get_data_here: fake_not,
        query_get_data: fake_query,
        canonical: fake_not,
        set_data: fake_set,
        enum_formats: fake_not,
        advise: fake_not,
        unadvise: fake_not,
        enum_advise: fake_not,
    };

    /// A CF_HDROP block of `paths` (wide), as a source builds it.
    fn drop_block(paths: &[String]) -> Vec<u8> {
        let mut bytes = header(DROPFILES_HEADER as u32, true);
        for p in paths {
            bytes.extend(wide(p).iter().flat_map(|c| c.to_le_bytes()));
        }
        bytes.extend([0, 0]);
        bytes
    }

    /// A DROPFILES header: the list at `at`, wide or not.
    fn header(at: u32, wide: bool) -> Vec<u8> {
        let mut h = vec![0u8; DROPFILES_HEADER];
        h[0..4].copy_from_slice(&at.to_le_bytes());
        h[16..20].copy_from_slice(&u32::from(wide).to_le_bytes());
        h
    }

    /// The source's IDataObjectAsyncCapability (a source that says it can wait).
    #[repr(C)]
    struct FakeCapVtbl {
        qi: unsafe extern "system" fn(*mut FakeCap, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut FakeCap) -> u32,
        release: unsafe extern "system" fn(*mut FakeCap) -> u32,
        set_async_mode: unsafe extern "system" fn(*mut FakeCap, windows_sys::core::BOOL) -> HRESULT,
        get_async_mode: unsafe extern "system" fn(*mut FakeCap, *mut windows_sys::core::BOOL) -> HRESULT,
        start: unsafe extern "system" fn(*mut FakeCap, *mut c_void) -> HRESULT,
        in_operation: unsafe extern "system" fn(*mut FakeCap, *mut windows_sys::core::BOOL) -> HRESULT,
        end: unsafe extern "system" fn(*mut FakeCap, HRESULT, *mut c_void, u32) -> HRESULT,
    }

    #[repr(C)]
    struct FakeCap {
        vtbl: *const FakeCapVtbl,
        on: bool,
        started: Cell<bool>,
        /// StartOperation is refused (E_FAIL): the source would not start waiting.
        refuses_start: bool,
        /// EndOperation's calls: (result, effect).
        ended: RefCell<Vec<(HRESULT, u32)>>,
    }

    unsafe extern "system" fn cap_qi(this: *mut FakeCap, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
        // SAFETY: test object; `out` valid.
        unsafe {
            if guid_eq(&*iid, &IID_UNKNOWN) || guid_eq(&*iid, &IID_ASYNC) {
                *out = this.cast();
                S_OK
            } else {
                *out = null_mut();
                E_NOINTERFACE
            }
        }
    }
    unsafe extern "system" fn cap_ref(_: *mut FakeCap) -> u32 {
        1
    }
    unsafe extern "system" fn cap_set_mode(_: *mut FakeCap, _: windows_sys::core::BOOL) -> HRESULT {
        S_OK
    }
    unsafe extern "system" fn cap_get_mode(_: *mut FakeCap, on: *mut windows_sys::core::BOOL) -> HRESULT {
        // SAFETY: a valid out-pointer.
        unsafe { *on = 1 };
        S_OK
    }
    unsafe extern "system" fn cap_start(this: *mut FakeCap, _: *mut c_void) -> HRESULT {
        // SAFETY: test object.
        unsafe {
            if (*this).refuses_start {
                return windows_sys::Win32::Foundation::E_FAIL;
            }
            (*this).started.set(true)
        };
        S_OK
    }
    unsafe extern "system" fn cap_in(_: *mut FakeCap, on: *mut windows_sys::core::BOOL) -> HRESULT {
        // SAFETY: a valid out-pointer.
        unsafe { *on = 1 };
        S_OK
    }
    unsafe extern "system" fn cap_end(this: *mut FakeCap, hr: HRESULT, _: *mut c_void, effect: u32) -> HRESULT {
        // SAFETY: test object.
        unsafe { (*this).ended.borrow_mut().push((hr, effect)) };
        S_OK
    }

    static CAP_VTBL: FakeCapVtbl = FakeCapVtbl {
        qi: cap_qi,
        add_ref: cap_ref,
        release: cap_ref,
        set_async_mode: cap_set_mode,
        get_async_mode: cap_get_mode,
        start: cap_start,
        in_operation: cap_in,
        end: cap_end,
    };

    thread_local! {
        /// What the window's handler saw at each step, and what it does at the drop.
        static SEEN: RefCell<Vec<(Phase, Vec<String>)>> = const { RefCell::new(Vec::new()) };
        static DOES: Cell<Option<Effect>> = const { Cell::new(None) };
        /// A handler that decides as the real ones do: the look and the place shown.
        static DECIDE: RefCell<Option<(Era, Dest)>> = const { RefCell::new(None) };
        /// What it decided at the drop.
        static DECIDED: Cell<Option<Effect>> = const { Cell::new(None) };
        /// Its job finishes what it decided (else it fails).
        static FINISHES: Cell<bool> = const { Cell::new(true) };
    }

    /// The window's part in the tests: records every step; decides as the real handlers do
    /// (`takes` for the place, `drop_effect` from the list it is given) when `DECIDE` is set,
    /// else does `DOES`; at the drop starts its job as `file_ops::drop_files` does (not for a
    /// shortcut), which wholly finishes or fails (`FINISHES`).
    fn recording_handler(_: HWND, phase: Phase, over: &Over) -> Option<Effect> {
        SEEN.with(|s| s.borrow_mut().push((phase, over.files.clone())));
        let decided = match DECIDE.with(|d| d.borrow().clone()) {
            Some((_, dest)) if phase == Phase::Takes => takes(&dest, over.offers()),
            Some((era, dest)) => drop_effect(era, &dest, over),
            None if over.files.is_empty() => None,
            None => DOES.with(Cell::get),
        };
        if phase == Phase::Drop {
            DECIDED.with(|d| d.set(decided));
            if let Some(e) = decided.filter(|&e| e != Effect::Link) {
                let mut job = drop_job();
                if FINISHES.with(Cell::get) {
                    job.finished(e);
                }
            }
        }
        decided
    }

    /// How a test drag goes.
    struct Drag {
        does: Option<Effect>,
        error_at_drop: Option<HRESULT>,
        item: &'static str,
        set_fails: bool,
        can_wait: bool,
        refuses_start: bool,
        right: bool,
        offered: u32,
    }

    impl Default for Drag {
        fn default() -> Drag {
            // As 7-Zip offers (since its 18.04): a move and a copy.
            Drag {
                does: None,
                error_at_drop: None,
                item: ITEM,
                set_fails: false,
                can_wait: false,
                refuses_start: false,
                right: false,
                offered: DROPEFFECT_MOVE | DROPEFFECT_COPY,
            }
        }
    }

    /// What one drag saw: the handler's steps with their files, the drop's answer, what the source
    /// was told by SetData, whether the source was asked again at the drop, and what a source
    /// that can wait was told (started, EndOperation's calls).
    struct Seen {
        steps: Vec<(Phase, Vec<String>)>,
        answer: u32,
        told: Vec<(u16, u32)>,
        asked: bool,
        started: bool,
        ended: Vec<(HRESULT, u32)>,
    }

    impl Seen {
        fn at(&self, phase: Phase) -> Option<Vec<String>> {
            self.steps.iter().find(|(p, _)| *p == phase).map(|(_, f)| f.clone())
        }
    }

    /// One drag of the 7-Zip-like source over a window: DragEnter, DragOver, then (the button let
    /// go) Drop.
    fn drag_from_archive(folder: &Path, how: Drag) -> Seen {
        init();
        // Leaked: COM may keep a reference of the capability for a moment after the drop.
        let fake: &'static mut Fake = Box::leak(Box::new(Fake {
            vtbl: &FAKE_VTBL,
            folder: folder.to_path_buf(),
            released: Cell::new(false),
            error_at_drop: how.error_at_drop,
            asked: Cell::new(0),
            extracted: Cell::new(false),
            item: how.item,
            told: RefCell::new(Vec::new()),
            set_fails: how.set_fails,
            cap: FakeCap { vtbl: &CAP_VTBL, on: how.can_wait, started: Cell::new(false), refuses_start: how.refuses_start, ended: RefCell::new(Vec::new()) },
        }));
        let mut target = Target {
            vtbl: &TARGET_VTBL,
            refs: AtomicU32::new(1),
            hwnd: null_mut(),
            handler: recording_handler,
            files: RefCell::new(None),
            offered: Cell::new(0),
        };
        SEEN.with(|s| s.borrow_mut().clear());
        DOES.with(|d| d.set(how.does));
        DECIDED.with(|d| d.set(None));
        let offered = how.offered;
        let button = if how.right { MK_RBUTTON } else { MK_LBUTTON };
        let pt = POINTL { x: 0, y: 0 };
        // SAFETY: the target lives on this stack for the calls; the source is leaked; neither is
        // released by COM.
        let answer = unsafe {
            let data: *mut c_void = (fake as *mut Fake).cast();
            let this: *mut Target = &mut target;
            let mut e = offered;
            target_enter(this, data, button, pt, &mut e);
            let mut e = offered;
            target_over(this, button, pt, &mut e);
            assert!(!fake.extracted.get(), "nothing is extracted while the button is down");
            fake.released.set(true);
            let mut e = offered;
            target_drop(this, data, 0, pt, &mut e);
            e
        };
        Seen {
            steps: SEEN.with(|s| s.borrow().clone()),
            answer,
            told: fake.told.borrow().clone(),
            asked: fake.asked.get() > 0,
            started: fake.cap.started.get(),
            ended: fake.cap.ended.borrow().clone(),
        }
    }

    /// GitHub issue 34: a file dragged out of an archive in 7-Zip's File Manager arrived as an
    /// empty temporary folder, because the drop used the files read at DragEnter (7-Zip's
    /// placeholder). Now the files are asked for again at the drop, as Explorer asks: the handler
    /// gets the extracted item; the source is told what really finished (the review of
    /// 2026-12-09, 6): a copy as a copy only once its job wholly finished, a move never as one,
    /// a failed job, a shortcut or nothing done as nothing.
    #[test]
    fn a_drop_takes_the_files_the_source_gives_at_the_drop() {
        let dir = crate::undo::tests::scratch("drop from archive");
        let folder = dir.join("7zE0123ABCD");
        let item = folder.join(ITEM).to_string_lossy().into_owned();
        let placeholder = folder.to_string_lossy().into_owned();
        let performed = registered("Performed DropEffect");
        let logical = registered("Logical Performed DropEffect");
        let fresh = || {
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).unwrap();
        };
        for (does, finishes, answer, told) in [
            (Effect::Move, true, DROPEFFECT_NONE, vec![(performed, DROPEFFECT_NONE), (logical, DROPEFFECT_MOVE)]),
            (Effect::Copy, true, DROPEFFECT_COPY, vec![(performed, DROPEFFECT_COPY), (logical, DROPEFFECT_COPY)]),
            (Effect::Copy, false, DROPEFFECT_NONE, vec![]),
            (Effect::Move, false, DROPEFFECT_NONE, vec![]),
            (Effect::Link, true, DROPEFFECT_NONE, vec![]),
        ] {
            fresh();
            FINISHES.with(|f| f.set(finishes));
            let seen = drag_from_archive(&folder, Drag { does: Some(does), offered: DROPEFFECT_MOVE | DROPEFFECT_COPY | DROPEFFECT_LINK, ..Drag::default() });
            assert_eq!(seen.at(Phase::Enter), Some(vec![placeholder.clone()]), "while dragging: the placeholder");
            assert_eq!(seen.at(Phase::Over), Some(vec![placeholder.clone()]));
            assert_eq!(seen.at(Phase::Drop), Some(vec![item.clone()]), "at the drop: the extracted item, not its folder");
            assert!(seen.asked, "the drop's request made the source extract");
            assert_eq!(seen.answer, answer, "{does:?} finished {finishes}: the drop's answer");
            assert_eq!(seen.told, told, "{does:?} finished {finishes}: what the source was told on its data object");
        }
        FINISHES.with(|f| f.set(true));
        // A source that gives nothing at the drop (its files gone), or fails with another error:
        // nothing is dropped, nothing told.
        for hr in [DV_E_FORMATETC, windows_sys::Win32::Foundation::E_UNEXPECTED] {
            fresh();
            let seen = drag_from_archive(&folder, Drag { does: Some(Effect::Copy), error_at_drop: Some(hr), ..Drag::default() });
            assert_eq!(seen.at(Phase::Drop), Some(Vec::new()), "0x{hr:08X}");
            assert_eq!(seen.answer, DROPEFFECT_NONE);
            assert!(seen.told.is_empty(), "nothing done: nothing told");
        }
        // SetData refused by the source: the copy is still answered as a copy, and nothing breaks
        // (the block stays ours and is freed).
        fresh();
        let seen = drag_from_archive(&folder, Drag { does: Some(Effect::Copy), set_fails: true, ..Drag::default() });
        assert_eq!(seen.answer, DROPEFFECT_COPY);
        assert_eq!(seen.told.len(), 2, "both were offered");
        // A source that says it can wait: the drop answers at once with nothing, and the source is
        // told by EndOperation what finished (a copy as a copy; a failure as E_FAIL and nothing),
        // never on its data object.
        for (finishes, ended) in [(true, (S_OK, DROPEFFECT_COPY)), (false, (windows_sys::Win32::Foundation::E_FAIL, DROPEFFECT_NONE))] {
            fresh();
            FINISHES.with(|f| f.set(finishes));
            let seen = drag_from_archive(&folder, Drag { does: Some(Effect::Copy), can_wait: true, ..Drag::default() });
            assert!(seen.started, "told when the work starts");
            assert_eq!(seen.ended, [ended], "finished {finishes}");
            assert_eq!(seen.answer, DROPEFFECT_NONE, "answered before its work is done: nothing");
            assert!(seen.told.is_empty());
        }
        FINISHES.with(|f| f.set(true));
        // A source that says it can wait but refuses StartOperation (an outside review of
        // 2026-12-12, finding 28): never told an end of a start it did not take; the drop waits for
        // its copy as for a source that cannot wait, and answers with what finished.
        for (finishes, answer) in [(true, DROPEFFECT_COPY), (false, DROPEFFECT_NONE)] {
            fresh();
            FINISHES.with(|f| f.set(finishes));
            let seen = drag_from_archive(&folder, Drag { does: Some(Effect::Copy), can_wait: true, refuses_start: true, ..Drag::default() });
            assert!(!seen.started);
            assert!(seen.ended.is_empty(), "no EndOperation without a start");
            assert_eq!(seen.answer, answer, "finished {finishes}: answered once its work was done");
        }
        FINISHES.with(|f| f.set(true));
        assert_eq!(files_at_drop(vec!["a".into()], vec!["b".into()]), vec!["b".to_string()]);
        assert_eq!((told_of(DROPEFFECT_MOVE), told_of(DROPEFFECT_COPY), told_of(DROPEFFECT_LINK)), (DROPEFFECT_NONE, DROPEFFECT_COPY, DROPEFFECT_NONE));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The review of 2026-12-09, findings 3 and 8: the decision at the drop is made again from the
    /// list given then, as the real handlers make it (`takes`, `drop_effect`): the target folder
    /// itself and its parent refused, another drive copied, a program in 98 copied (no shortcut
    /// offered), a Recycle Bin's item onto the Recycle Bin refused. A place that takes nothing the
    /// source offers does not ask the source again; a right-button drop always asks.
    #[test]
    fn the_drop_decides_again_from_the_list_given_at_the_drop() {
        let dir = crate::undo::tests::scratch("drop decides");
        let folder = dir.join("7zE0123ABCD");
        let fresh = || {
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).unwrap();
        };
        let decide = |era: Era, dest: Dest, item: &'static str, how: Drag| {
            fresh();
            DECIDE.with(|d| *d.borrow_mut() = Some((era, dest)));
            let seen = drag_from_archive(&folder, Drag { item, ..how });
            DECIDE.with(|d| d.borrow_mut().take());
            (seen, DECIDED.with(Cell::get))
        };
        let inside = |name: &str| Dest::Folder(folder.join(name));
        // The target is the dragged item itself, or below it.
        std::fs::create_dir_all(&folder).unwrap();
        let (_, done) = decide(Era::Win98, inside("Bevel95 test sub"), "Bevel95 test sub", Drag::default());
        assert_eq!(done, None, "a folder into itself");
        let (_, done) = decide(Era::Win98, Dest::Folder(folder.clone()), "Bevel95 test x.txt", Drag::default());
        assert_eq!(done, None, "a move into the folder it lies in");
        let (_, done) = decide(Era::Win98, Dest::Folder(dir.clone()), "Bevel95 test x.txt", Drag::default());
        assert_eq!(done, Some(Effect::Move), "into its parent: a move on the same drive");
        // Another drive: a copy.
        let other = if drag::drive_of(&dir.to_string_lossy()) == "z:" { "Y:\\Bevel95 test" } else { "Z:\\Bevel95 test" };
        let (_, done) = decide(Era::Win98, Dest::Folder(PathBuf::from(other)), "Bevel95 test x.txt", Drag::default());
        assert_eq!(done, Some(Effect::Copy));
        // A program in 95 and 98 (its default a shortcut, not offered): copied; in 2000 moved.
        for (era, want) in [(Era::Win95, Effect::Copy), (Era::Win98, Effect::Copy), (Era::Win2000, Effect::Move)] {
            let (seen, done) = decide(era, Dest::Folder(dir.clone()), "Bevel95 test tool.exe", Drag::default());
            assert_eq!(done, Some(want), "{era:?}");
            assert_eq!(seen.answer, if want == Effect::Copy { DROPEFFECT_COPY } else { DROPEFFECT_NONE });
        }
        // Onto the Recycle Bin: an item of a Recycle Bin refused; an offered move taken.
        let bin_item = over(&["C:\\$Recycle.Bin\\S-1-5-21\\$R0123.txt"], DROPEFFECT_MOVE | DROPEFFECT_COPY);
        assert_eq!(drop_effect(Era::Win98, &Dest::RecycleBin, &bin_item), None);
        let (_, done) = decide(Era::Win2000, Dest::RecycleBin, "Bevel95 test x.txt", Drag::default());
        assert_eq!(done, Some(Effect::Move));
        // A place that takes nothing offered: the source is not asked again, nothing done.
        let (seen, done) = decide(Era::Win98, Dest::RecycleBin, "Bevel95 test x.txt", Drag { offered: DROPEFFECT_COPY, ..Drag::default() });
        assert!(!seen.asked && done.is_none() && seen.answer == DROPEFFECT_NONE, "the Recycle Bin and a copy-only source");
        let (seen, done) = decide(Era::Win98, Dest::Refuse, "Bevel95 test x.txt", Drag::default());
        assert!(!seen.asked && done.is_none(), "a place that takes no files");
        assert_eq!(seen.at(Phase::Drop), Some(Vec::new()));
        // A right-button drop asks all the same (its menu needs the true list).
        let (seen, _) = decide(Era::Win98, Dest::Refuse, "Bevel95 test x.txt", Drag { right: true, ..Drag::default() });
        assert!(seen.asked);
        assert!(seen.at(Phase::Takes).is_none(), "not even asked whether the place takes anything");
        assert!(takes(&Dest::Folder(dir.clone()), offered_of(DROPEFFECT_LINK)).is_some());
        assert!(takes(&Dest::Folder(dir.clone()), offered_of(0)).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The review of 2026-12-09, finding 4: a dropped list is read by our own bounded reader.
    #[test]
    fn a_dropped_list_is_read_within_its_bounds() {
        let ansi = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        let names = vec!["C:\\a\\one.txt".to_string(), "C:\\b\\two.txt".to_string()];
        // Well formed, wide and ANSI.
        assert_eq!(parse_drop_list(&drop_block(&names), ansi), Ok(names.clone()));
        let mut a = header(20, false);
        a.extend(b"C:\\a\\one.txt\0C:\\b\\two.txt\0\0");
        assert_eq!(parse_drop_list(&a, ansi), Ok(names.clone()));
        assert_eq!(parse_drop_list(&a, ansi_text), Ok(names.clone()), "the system's code page");
        // A block longer than its list (GlobalAlloc rounds up): what follows the ending is not read.
        let mut long = drop_block(&names);
        long.extend([0x41, 0, 0x42]);
        assert_eq!(parse_drop_list(&long, ansi), Ok(names.clone()));
        // Zero entries: no files (the drop refused), not an error.
        let mut empty = header(20, true);
        empty.extend([0, 0, 0, 0]);
        assert_eq!(parse_drop_list(&empty, ansi), Ok(vec![]));
        let case = |r: Result<Vec<String>, Broken>| r.err().map(|b| b.case);
        // Shorter than its header; the list starting inside the header or beyond the end.
        assert_eq!(case(parse_drop_list(&[0; 19], ansi)), Some(Bound::Header));
        let mut beyond = drop_block(&names);
        let len = beyond.len() as u32;
        beyond[0..4].copy_from_slice(&(len + 1).to_le_bytes());
        assert_eq!(case(parse_drop_list(&beyond, ansi)), Some(Bound::Start));
        beyond[0..4].copy_from_slice(&len.to_le_bytes());
        assert_eq!(case(parse_drop_list(&beyond, ansi)), Some(Bound::Ending), "an empty list region has no ending");
        beyond[0..4].copy_from_slice(&8u32.to_le_bytes());
        assert_eq!(case(parse_drop_list(&beyond, ansi)), Some(Bound::Start));
        // No ending: a name running to the end; a list without its last zero.
        let mut open = header(20, true);
        open.extend(wide("C:\\a").iter().take(4).flat_map(|c| c.to_le_bytes()));
        assert_eq!(case(parse_drop_list(&open, ansi)), Some(Bound::Ending));
        let mut no_double = drop_block(&names);
        no_double.truncate(no_double.len() - 2);
        assert_eq!(case(parse_drop_list(&no_double, ansi)), Some(Bound::Ending));
        // An odd byte count: the last half unit is never read as part of a name or the ending.
        let mut odd = drop_block(&names);
        odd.truncate(odd.len() - 1);
        assert_eq!(case(parse_drop_list(&odd, ansi)), Some(Bound::Ending));
        let mut odd_after = drop_block(&names);
        odd_after.push(7);
        assert_eq!(parse_drop_list(&odd_after, ansi), Ok(names.clone()));
        // The cap on the number of names: exactly the most is taken, one more refused.
        let many = |n: usize| {
            let mut b = header(20, false);
            for _ in 0..n {
                b.extend(b"C:\\a\0");
            }
            b.push(0);
            b
        };
        assert_eq!(parse_drop_list(&many(MOST_FILES), ansi).map(|v| v.len()), Ok(MOST_FILES));
        let too_many = parse_drop_list(&many(MOST_FILES + 1), ansi).unwrap_err();
        assert_eq!((too_many.case, too_many.names), (Bound::TooMany, MOST_FILES));
        // The cap on one name's length.
        let mut b = header(20, false);
        b.extend(b"C:\\");
        b.extend(vec![b'a'; LONGEST_NAME - 3]);
        b.extend([0, 0]);
        assert_eq!(parse_drop_list(&b, ansi).map(|v| v[0].len()), Ok(LONGEST_NAME));
        let mut b = header(20, false);
        b.extend(b"C:\\");
        b.extend(vec![b'a'; LONGEST_NAME - 2]);
        b.extend([0, 0]);
        assert_eq!(case(parse_drop_list(&b, ansi)), Some(Bound::TooLong));
        // Only whole paths (the review of 82544f6, finding 3): one name that is not makes the whole
        // list empty; drive paths and network paths pass, as Paste's ordinary files do.
        let block_of = |names: &[&str]| drop_block(&names.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let ok = ["C:\\Users\\x\\a.txt", "d:\\b", "\\\\server\\share\\c.txt", "\\\\server\\share"];
        assert_eq!(parse_drop_list(&block_of(&ok), ansi).map(|v| v.len()), Ok(4));
        for bad in ["relative name.txt", "C:", "C:a.txt", "C:\\", "\\\\server", "\\\\server\\", "\\\\\\share\\x", "\\x\\y", "..\\x", "C:/x"] {
            let broken = parse_drop_list(&block_of(&["C:\\fine.txt", bad]), ansi).unwrap_err();
            assert_eq!((broken.case, broken.names), (Bound::NotWhole, 1), "{bad:?}");
        }
        assert!(!whole_path("C:\\a\0b") && whole_path("C:\\a b\\c"));
        // Through a real memory block, as a drop gives it: the same names; a broken one none.
        // SAFETY: blocks made and freed here.
        unsafe {
            use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
            for bytes in [drop_block(&names), no_double.clone()] {
                let block = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len());
                let p = GlobalLock(block) as *mut u8;
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
                GlobalUnlock(block);
                let got = files_of_block(block);
                // GlobalAlloc may round the size up: the zeros that follow end a list without its
                // last zero; a block of exactly its size gives nothing for it.
                if bytes.len() == no_double.len() && GlobalSize(block) == bytes.len() {
                    assert!(got.is_empty());
                } else {
                    assert_eq!(got, names);
                }
                windows_sys::Win32::Foundation::GlobalFree(block);
            }
        }
    }

    fn over(files: &[&str], offered: u32) -> Over {
        Over { x: 0, y: 0, keys: Keys::default(), right: false, files: files.iter().map(|f| f.to_string()).collect(), own: None, offered }
    }

    /// A download offered only as a copy, dropped on the same drive: the handlers carried out the
    /// look's wish (`effect_for`: a move), now what the pointer showed (a copy); on the Recycle
    /// Bin nothing. Explorer's and Bevel95's own drags (all three offered) as before.
    #[test]
    fn a_drop_carries_out_what_the_source_offers() {
        let file = ["C:\\Users\\x\\Downloads\\Bevel95 test.zip"];
        let desktop = Dest::Folder(PathBuf::from("C:\\Users\\x\\Desktop"));
        let copy_only = over(&file, DROPEFFECT_COPY);
        assert_eq!(effect_for(Era::Win98, &desktop, &copy_only.files, copy_only.keys), Some(Effect::Move), "the look's wish");
        assert_eq!(drop_effect(Era::Win98, &desktop, &copy_only), Some(Effect::Copy));
        assert_eq!(drop_effect(Era::Win98, &Dest::RecycleBin, &copy_only), None);
        assert_eq!(menu_effects(&desktop, false, &copy_only), [Effect::Copy]);
        assert!(menu_effects(&Dest::RecycleBin, false, &copy_only).is_empty());
        let all = over(&file, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK);
        for era in [Era::Win95, Era::Win98, Era::Win2000] {
            assert_eq!(drop_effect(era, &desktop, &all), effect_for(era, &desktop, &all.files, all.keys));
            assert_eq!(drop_effect(era, &Dest::RecycleBin, &all), Some(Effect::Move));
        }
        // A move offered alone, to another drive: carried out as a move (reported as nothing),
        // never as a copy the source would answer by deleting its files.
        let move_only = over(&file, DROPEFFECT_MOVE);
        let other = Dest::Folder(PathBuf::from("D:\\Bevel95 test"));
        assert_eq!(drop_effect(Era::Win98, &other, &move_only), Some(Effect::Move));
    }
}

