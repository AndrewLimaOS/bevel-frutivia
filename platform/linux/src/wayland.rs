//! The Wayland residence: the bar as a `zwlr_layer_shell_v1` surface
//! anchored to the bottom edge with an exclusive zone, which is how a
//! panel lives on KWin (Plasma, so Frutivia Basic/Gaming) and on wlroots
//! compositors (sway and friends). GNOME's Mutter does not implement
//! layer-shell; there the run reports that plainly and `--backend auto`
//! falls back to the X11 window (XWayland) instead of crashing.
//!
//! The wire protocol is spoken by hand over the compositor socket, the
//! same way `src/dbus.rs` speaks D-Bus: no crate, no libwayland link, so
//! the binary runs the same on a machine with no Wayland libraries at
//! all. Only the objects the bar needs are implemented: `wl_compositor`,
//! `wl_shm` buffers painted from the core's framebuffer, `wl_seat`
//! pointer/keyboard, `wl_output`, and the layer shell itself. The Start
//! menu and its cascade are overlay layer surfaces above the bar.
//!
//! The window list comes from foreign-toplevel: the wlr protocol
//! (`zwlr_foreign_toplevel_manager_v1`, wlroots and KWin) when the
//! compositor offers it, with real titles, app ids, state, and
//! activate/minimize/close requests; else the newer ext list
//! (`ext_foreign_toplevel_list_v1`), which is read-only — titles and
//! app ids, no state and no activation — feeding the same buttons.
//! With neither, the bar stands without task buttons and the log says
//! why. A click on another program does not reach the bar (there is no
//! grab in layer-shell), so the menu closes on keyboard-focus loss,
//! Esc, Super when the compositor passes it, or a click on Start/the bar.

use std::collections::VecDeque;
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::layout::BarLayout;
use bevel_core::paint::{Bar, Pinned, Task, TaskState};
use bevel_core::theme::BarStyle;

use crate::apps::{self, DesktopApp};
use crate::shell::{clean_label, hit_bar, pointer_part, step_hover, BarHit};
use crate::startmenu::MenuAction;
use crate::tray::{Tray, TrayClick};
use crate::{demo, icons, render_bar_state, render_cascade, render_menu, tray, Look, MenuRender};

/// The marker `--backend auto` looks for: the compositor is there, it
/// just has no layer-shell to give a panel (GNOME). Any other failure is
/// a plain error.
pub const NO_LAYER_SHELL: &str = "no-layer-shell: ";

// ---------------------------------------------------------------------------
// The wire codec. A message is object id, then size<<16|opcode, then the
// arguments: integers as themselves, strings and arrays length-prefixed
// and padded to four bytes, file descriptors out of band (SCM_RIGHTS).

/// One wire argument. `Fixed` and `Array` are encoded for completeness
/// (the requests the bar sends today need neither; the tests cover them).
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
enum Arg {
    U32(u32),
    I32(i32),
    /// A Wayland `fixed`: 24.8, carried as its raw i32.
    Fixed(i32),
    Str(String),
    Obj(u32),
    NewId(u32),
    Array(Vec<u8>),
    Fd(i32),
}

fn encode(object: u32, opcode: u16, args: &[Arg]) -> (Vec<u8>, Vec<i32>) {
    let mut body = Vec::new();
    let mut fds = Vec::new();
    for arg in args {
        match arg {
            Arg::U32(v) | Arg::Obj(v) | Arg::NewId(v) => body.extend_from_slice(&v.to_ne_bytes()),
            Arg::I32(v) | Arg::Fixed(v) => body.extend_from_slice(&v.to_ne_bytes()),
            Arg::Str(text) => {
                let bytes = text.as_bytes();
                body.extend_from_slice(&((bytes.len() + 1) as u32).to_ne_bytes());
                body.extend_from_slice(bytes);
                body.push(0);
                while body.len() % 4 != 0 {
                    body.push(0);
                }
            }
            Arg::Array(bytes) => {
                body.extend_from_slice(&(bytes.len() as u32).to_ne_bytes());
                body.extend_from_slice(bytes);
                while body.len() % 4 != 0 {
                    body.push(0);
                }
            }
            Arg::Fd(fd) => fds.push(*fd),
        }
    }
    let size = (8 + body.len()) as u32;
    let mut message = Vec::with_capacity(size as usize);
    message.extend_from_slice(&object.to_ne_bytes());
    message.extend_from_slice(&((size << 16) | opcode as u32).to_ne_bytes());
    message.extend_from_slice(&body);
    (message, fds)
}

/// Reads one event's arguments back out of its body.
struct Reader<'a> {
    body: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(body: &'a [u8]) -> Reader<'a> {
        Reader { body, at: 0 }
    }
    fn u32(&mut self) -> u32 {
        let value = self.body.get(self.at..self.at + 4).map(|b| u32::from_ne_bytes(b.try_into().unwrap())).unwrap_or(0);
        self.at += 4;
        value
    }
    fn i32(&mut self) -> i32 {
        self.u32() as i32
    }
    fn fixed(&mut self) -> f64 {
        self.i32() as f64 / 256.0
    }
    fn string(&mut self) -> String {
        let len = self.u32() as usize;
        if len == 0 {
            return String::new();
        }
        let bytes = self.body.get(self.at..self.at + len.saturating_sub(1)).unwrap_or(&[]);
        let text = String::from_utf8_lossy(bytes).into_owned();
        self.at += len.div_ceil(4) * 4;
        text
    }
    fn array(&mut self) -> Vec<u8> {
        let len = self.u32() as usize;
        let bytes = self.body.get(self.at..self.at + len).unwrap_or(&[]).to_vec();
        self.at += len.div_ceil(4) * 4;
        bytes
    }
}

// sendmsg/recvmsg with SCM_RIGHTS, and poll, through libc directly (the
// same handful-of-calls rule as libX11 in x11.rs; no crate).
#[repr(C)]
struct Iovec {
    base: *mut u8,
    len: usize,
}
#[repr(C)]
struct Msghdr {
    name: *mut u8,
    namelen: u32,
    iov: *mut Iovec,
    iovlen: usize,
    control: *mut u8,
    controllen: usize,
    flags: i32,
}
#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

unsafe extern "C" {
    fn sendmsg(fd: i32, msg: *const Msghdr, flags: i32) -> isize;
    fn recvmsg(fd: i32, msg: *mut Msghdr, flags: i32) -> isize;
    fn poll(fds: *mut PollFd, nfds: u64, timeout: i32) -> i32;
    fn memfd_create(name: *const u8, flags: u32) -> i32;
    fn ftruncate(fd: i32, length: i64) -> i32;
    fn close(fd: i32) -> i32;
}

const SOL_SOCKET: i32 = 1;
const SCM_RIGHTS: i32 = 1;
const POLLIN: i16 = 1;

/// Sends bytes plus any file descriptors as one ancillary message.
fn send_with_fds(stream: &UnixStream, bytes: &[u8], fds: &[i32]) -> std::io::Result<()> {
    if fds.is_empty() {
        let mut stream = stream;
        return stream.write_all(bytes);
    }
    // cmsghdr is { usize len, i32 level, i32 type } then the fds, padded
    // to usize alignment.
    let data_len = fds.len() * 4;
    let cmsg_len = 16 + data_len;
    let control_len = cmsg_len.div_ceil(8) * 8;
    let mut control = vec![0u8; control_len];
    control[0..8].copy_from_slice(&(cmsg_len as u64).to_ne_bytes());
    control[8..12].copy_from_slice(&SOL_SOCKET.to_ne_bytes());
    control[12..16].copy_from_slice(&SCM_RIGHTS.to_ne_bytes());
    for (i, fd) in fds.iter().enumerate() {
        control[16 + i * 4..20 + i * 4].copy_from_slice(&fd.to_ne_bytes());
    }
    let mut iov = Iovec { base: bytes.as_ptr() as *mut u8, len: bytes.len() };
    let msg = Msghdr {
        name: std::ptr::null_mut(),
        namelen: 0,
        iov: &mut iov,
        iovlen: 1,
        control: control.as_mut_ptr(),
        controllen: control_len,
        flags: 0,
    };
    // SAFETY: plain sendmsg on the live socket; buffers outlive the call.
    let sent = unsafe { sendmsg(stream.as_raw_fd(), &msg, 0) };
    if sent < 0 {
        return Err(std::io::Error::last_os_error());
    }
    if (sent as usize) < bytes.len() {
        // A short write with fds attached would split the message from
        // its descriptors; the messages here are tiny and the socket
        // buffer is not, so this is a hard error rather than a retry.
        return Err(std::io::Error::new(std::io::ErrorKind::WriteZero, "short sendmsg to the compositor"));
    }
    Ok(())
}

/// One received chunk: bytes plus the descriptors that rode with them.
fn recv_with_fds(stream: &UnixStream, buf: &mut [u8]) -> std::io::Result<(usize, Vec<i32>)> {
    let mut control = [0u8; 256];
    let mut iov = Iovec { base: buf.as_mut_ptr(), len: buf.len() };
    let mut msg = Msghdr {
        name: std::ptr::null_mut(),
        namelen: 0,
        iov: &mut iov,
        iovlen: 1,
        control: control.as_mut_ptr(),
        controllen: control.len(),
        flags: 0,
    };
    // SAFETY: plain recvmsg on the live socket; buffers outlive the call.
    let got = unsafe { recvmsg(stream.as_raw_fd(), &mut msg, 0) };
    if got < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let mut fds = Vec::new();
    let mut at = 0usize;
    while at + 16 <= msg.controllen {
        let len = u64::from_ne_bytes(control[at..at + 8].try_into().unwrap()) as usize;
        let level = i32::from_ne_bytes(control[at + 8..at + 12].try_into().unwrap());
        let kind = i32::from_ne_bytes(control[at + 12..at + 16].try_into().unwrap());
        if len < 16 || at + len > msg.controllen {
            break;
        }
        if level == SOL_SOCKET && kind == SCM_RIGHTS {
            for chunk in control[at + 16..at + len].chunks_exact(4) {
                fds.push(i32::from_ne_bytes(chunk.try_into().unwrap()));
            }
        }
        at += len.div_ceil(8) * 8;
    }
    Ok((got as usize, fds))
}

struct Conn {
    stream: UnixStream,
    next_id: u32,
    inbuf: Vec<u8>,
    fds: VecDeque<i32>,
}

impl Conn {
    fn connect() -> Result<Conn, String> {
        let name = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
        let path = if name.starts_with('/') {
            PathBuf::from(&name)
        } else {
            let runtime = std::env::var_os("XDG_RUNTIME_DIR")
                .ok_or("XDG_RUNTIME_DIR is not set, so the Wayland socket cannot be found")?;
            PathBuf::from(runtime).join(&name)
        };
        let stream = UnixStream::connect(&path)
            .map_err(|e| format!("cannot connect to the Wayland compositor at {}: {e}", path.display()))?;
        println!("wayland: connected to {}", path.display());
        Ok(Conn { stream, next_id: 2, inbuf: Vec::new(), fds: VecDeque::new() })
    }

    fn new_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn send(&mut self, object: u32, opcode: u16, args: &[Arg]) -> Result<(), String> {
        let (bytes, fds) = encode(object, opcode, args);
        send_with_fds(&self.stream, &bytes, &fds).map_err(|e| format!("writing to the compositor failed: {e}"))
    }

    /// Waits up to `timeout` for input, reads what is there, and returns
    /// the whole messages it completed: (object, opcode, body).
    fn pump(&mut self, timeout: Duration) -> Result<Vec<(u32, u16, Vec<u8>)>, String> {
        let mut pfd = PollFd { fd: self.stream.as_raw_fd(), events: POLLIN, revents: 0 };
        // SAFETY: plain poll on the live socket.
        let ready = unsafe { poll(&mut pfd, 1, timeout.as_millis() as i32) };
        if ready > 0 && pfd.revents & POLLIN != 0 {
            let mut buf = [0u8; 8192];
            let (got, fds) = recv_with_fds(&self.stream, &mut buf)
                .map_err(|e| format!("reading from the compositor failed: {e}"))?;
            if got == 0 {
                return Err("the compositor closed the connection".into());
            }
            self.inbuf.extend_from_slice(&buf[..got]);
            self.fds.extend(fds);
        }
        let mut messages = Vec::new();
        loop {
            if self.inbuf.len() < 8 {
                break;
            }
            let object = u32::from_ne_bytes(self.inbuf[0..4].try_into().unwrap());
            let word = u32::from_ne_bytes(self.inbuf[4..8].try_into().unwrap());
            let (size, opcode) = ((word >> 16) as usize, (word & 0xFFFF) as u16);
            if size < 8 {
                return Err(format!("the compositor sent a malformed message (size {size})"));
            }
            if self.inbuf.len() < size {
                break;
            }
            let body = self.inbuf[8..size].to_vec();
            self.inbuf.drain(..size);
            messages.push((object, opcode, body));
        }
        Ok(messages)
    }
}

// Object ids the client owns. The display is always 1.
const DISPLAY: u32 = 1;
// wl_display requests / events
const DISPLAY_SYNC: u16 = 0;
const DISPLAY_GET_REGISTRY: u16 = 1;
// wl_registry
const REGISTRY_BIND: u16 = 0;
// wl_compositor
const COMPOSITOR_CREATE_SURFACE: u16 = 0;
// wl_shm
const SHM_CREATE_POOL: u16 = 0;
// wl_shm_pool
const POOL_CREATE_BUFFER: u16 = 0;
const POOL_DESTROY: u16 = 1;
// wl_buffer
const BUFFER_DESTROY: u16 = 0;
// wl_surface
const SURFACE_DESTROY: u16 = 0;
const SURFACE_ATTACH: u16 = 1;
const SURFACE_COMMIT: u16 = 6;
const SURFACE_DAMAGE_BUFFER: u16 = 9;
// wl_seat
const SEAT_GET_POINTER: u16 = 0;
const SEAT_GET_KEYBOARD: u16 = 1;
// zwlr_layer_shell_v1
const LAYER_GET_SURFACE: u16 = 0;
// zwlr_layer_surface_v1 requests
const LAYER_SET_SIZE: u16 = 0;
const LAYER_SET_ANCHOR: u16 = 1;
const LAYER_SET_EXCLUSIVE_ZONE: u16 = 2;
const LAYER_SET_MARGIN: u16 = 3;
const LAYER_SET_KEYBOARD: u16 = 4;
const LAYER_ACK_CONFIGURE: u16 = 6;
const LAYER_DESTROY: u16 = 7;
// Anchor edges and layers, as the protocol numbers them.
const ANCHOR_BOTTOM: u32 = 2;
const ANCHOR_LEFT: u32 = 4;
const ANCHOR_RIGHT: u32 = 8;
const LAYER_TOP: u32 = 2;
const LAYER_OVERLAY: u32 = 3;
const KEYBOARD_NONE: u32 = 0;
const KEYBOARD_EXCLUSIVE: u32 = 1;
// wl_shm format: ARGB8888 is 0, the core's 0xAARRGGBB in memory order.
const FORMAT_ARGB8888: u32 = 0;

#[derive(Clone, Debug)]
struct Global {
    name: u32,
    interface: String,
    version: u32,
}

#[derive(Clone, Debug, Default)]
struct OutputInfo {
    object: u32,
    name: String,
    width: i32,
    height: i32,
}

/// Which foreign-toplevel protocol feeds the task buttons. The wlr
/// one carries state and the activate/minimize/close requests; the
/// ext list is titles and app ids only. The wlr one wins when a
/// compositor offers both, so windows are never listed twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TaskProtocol {
    Wlr,
    Ext,
    None,
}

fn pick_task_protocol(has_wlr: bool, has_ext: bool) -> TaskProtocol {
    if has_wlr {
        TaskProtocol::Wlr
    } else if has_ext {
        TaskProtocol::Ext
    } else {
        TaskProtocol::None
    }
}

/// A toplevel's state as the wlr protocol numbers it in its array:
/// 0 maximized, 1 minimized, 2 activated, 3 fullscreen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct TopState {
    maximized: bool,
    minimized: bool,
    activated: bool,
    fullscreen: bool,
}

impl TopState {
    fn from_array(bytes: &[u8]) -> TopState {
        let mut state = TopState::default();
        for chunk in bytes.chunks_exact(4) {
            match u32::from_ne_bytes(chunk.try_into().unwrap()) {
                0 => state.maximized = true,
                1 => state.minimized = true,
                2 => state.activated = true,
                3 => state.fullscreen = true,
                _ => {}
            }
        }
        state
    }

    /// The core's task-button state, as the X11 host maps EWMH: the
    /// foreground window sunken and bold, the rest plain (a minimized
    /// window's button is plain too, as the originals drew it).
    fn task_state(self) -> TaskState {
        if self.activated && !self.minimized {
            TaskState::Active
        } else {
            TaskState::Normal
        }
    }
}

/// One window the compositor lists. Title, app id, state and outputs
/// accumulate as pending values and only stand at the handle's `done`
/// event, as both protocols ask; a window joins the bar at its first
/// `done` and leaves on `closed`.
#[derive(Clone, Debug)]
struct Toplevel {
    handle: u32,
    title: String,
    app_id: String,
    identifier: String,
    state: TopState,
    outputs: Vec<u32>,
    committed: bool,
    next_title: Option<String>,
    next_app_id: Option<String>,
    next_identifier: Option<String>,
    next_state: Option<TopState>,
    next_outputs: Option<Vec<u32>>,
}

impl Toplevel {
    fn new(handle: u32) -> Toplevel {
        Toplevel {
            handle,
            title: String::new(),
            app_id: String::new(),
            identifier: String::new(),
            state: TopState::default(),
            outputs: Vec::new(),
            committed: false,
            next_title: None,
            next_app_id: None,
            next_identifier: None,
            next_state: None,
            next_outputs: None,
        }
    }

    fn output_enter(&mut self, output: u32) {
        let outputs = self.next_outputs.get_or_insert_with(|| self.outputs.clone());
        if !outputs.contains(&output) {
            outputs.push(output);
        }
    }

    fn output_leave(&mut self, output: u32) {
        let outputs = self.next_outputs.get_or_insert_with(|| self.outputs.clone());
        outputs.retain(|o| *o != output);
    }

    /// Applies everything pending. Returns whether anything the bar
    /// shows actually changed (so repaints stay honest).
    fn apply_done(&mut self) -> bool {
        let mut changed = !self.committed;
        self.committed = true;
        if let Some(title) = self.next_title.take() {
            changed |= title != self.title;
            self.title = title;
        }
        if let Some(app_id) = self.next_app_id.take() {
            changed |= app_id != self.app_id;
            self.app_id = app_id;
        }
        if let Some(identifier) = self.next_identifier.take() {
            self.identifier = identifier;
        }
        if let Some(state) = self.next_state.take() {
            changed |= state != self.state;
            self.state = state;
        }
        if let Some(outputs) = self.next_outputs.take() {
            changed |= outputs != self.outputs;
            self.outputs = outputs;
        }
        changed
    }

    fn display_title(&self) -> &str {
        if !self.title.is_empty() {
            &self.title
        } else if !self.app_id.is_empty() {
            &self.app_id
        } else {
            "(untitled)"
        }
    }
}

/// The installed program a window's app id names: the `.desktop` file
/// whose id is the app id (with or without the suffix), case folded,
/// else a program whose name matches. `None` for a window whose
/// program has no desktop file here.
fn app_for_window<'a>(apps: &'a [DesktopApp], app_id: &str) -> Option<&'a DesktopApp> {
    if app_id.is_empty() {
        return None;
    }
    apps.iter()
        .find(|app| {
            let stem = app.id.strip_suffix(".desktop").unwrap_or(&app.id);
            stem.eq_ignore_ascii_case(app_id) || app.id.eq_ignore_ascii_case(app_id)
        })
        .or_else(|| apps.iter().find(|app| app.name.eq_ignore_ascii_case(app_id)))
}

/// The icon-theme name for a window: its program's `Icon=` when the
/// program is known, else the app id itself (the usual theme name),
/// else nothing and the core's generic picture stands.
fn icon_name_for_window(apps: &[DesktopApp], app_id: &str) -> Option<String> {
    match app_for_window(apps, app_id) {
        Some(app) => app.icon.clone().or_else(|| (!app_id.is_empty()).then(|| app_id.to_string())),
        None => (!app_id.is_empty()).then(|| app_id.to_string()),
    }
}

// zwlr_foreign_toplevel_handle_v1 requests.
const TOP_SET_MINIMIZED: u16 = 2;
const TOP_ACTIVATE: u16 = 4;
const TOP_CLOSE: u16 = 5;
const TOP_DESTROY: u16 = 7;
// ext_foreign_toplevel_handle_v1 requests.
const EXT_TOP_DESTROY: u16 = 0;

/// One layer surface on screen (the bar, the menu, the cascade).
struct LayerWindow {
    surface: u32,
    layer_surface: u32,
    width: i32,
    height: i32,
    configured: bool,
}

/// Everything the event loop routes between, mirroring x11.rs's Shell.
struct Shell {
    look: Look,
    scale: i32,
    output_w: i32,
    output_h: i32,
    bar: Bar,
    layout: BarLayout,
    bar_w: i32,
    bar_h: i32,
    apps: Vec<DesktopApp>,
    windows: Vec<Toplevel>,
    task_protocol: TaskProtocol,
    tasks_dirty: bool,
    tray: Tray,
    tray_visible: Vec<usize>,
    attention_phase: bool,
    last_launch: Option<(String, u32)>,
    menus: Vec<MenuWindow>,
    pointer_surface: u32,
    pointer_x: f64,
    pointer_y: f64,
    keyboard_surface: u32,
    keyboard_left_menu: bool,
}

struct MenuWindow {
    window: LayerWindow,
    render: MenuRender,
    hover: Option<usize>,
    /// Where the menu stands in output pixels (for cascade placement).
    x: i32,
    y: i32,
    from: Option<usize>,
    /// The bar's right-click menu, not the Start menu.
    context: bool,
}

impl Shell {
    /// The windows standing on the bar, in the compositor's order:
    /// committed handles only (a window joins at its first `done`).
    fn visible_windows(&self) -> Vec<&Toplevel> {
        self.windows.iter().filter(|w| w.committed).collect()
    }

    fn rebuild_bar(&mut self) {
        let smooth = self.look.style != BarStyle::Classic;
        let generic16 = crate::fallback_icon(self.look, 16);
        let windows = self.visible_windows();
        let tasks: Vec<Task> = windows
            .iter()
            .map(|w| Task {
                title: w.display_title().to_string(),
                icon: Some(
                    icons::program_icon(icon_name_for_window(&self.apps, &w.app_id).as_deref(), 16, smooth)
                        .unwrap_or_else(|| generic16.clone()),
                ),
                state: w.state.task_state(),
            })
            .collect();
        let big_icons: Vec<Option<bevel_core::fb::Icon>> = windows
            .iter()
            .map(|w| {
                Some(
                    icons::program_icon(icon_name_for_window(&self.apps, &w.app_id).as_deref(), 32, true)
                        .unwrap_or_else(|| crate::fallback_icon(self.look, 32)),
                )
            })
            .collect();
        // The 7 style's pinned slots: the first real programs, until
        // pinning is a setting; a pinned program with a window open
        // wears that window's task, as the original did.
        let pinned: Vec<Pinned> = self
            .apps
            .iter()
            .take(3)
            .map(|app| Pinned {
                icon: icons::program_icon(app.icon.as_deref(), 32, true)
                    .or_else(|| Some(crate::fallback_icon(self.look, 32))),
                task: windows
                    .iter()
                    .position(|w| app_for_window(&self.apps, &w.app_id).is_some_and(|found| found.id == app.id)),
            })
            .collect();
        let (start_pressed, pointer, pointer_down, tray_box_open) =
            (self.bar.start_pressed, self.bar.pointer, self.bar.pointer_down, self.bar.tray_box_open);
        self.bar = demo::bar_with_tasks(self.look, tasks, big_icons, pinned);
        self.bar.start_pressed = start_pressed;
        self.bar.pointer = pointer;
        self.bar.pointer_down = pointer_down;
        self.bar.tray_box_open = tray_box_open;
        self.tray_visible = tray::apply(&mut self.bar, self.look, self.tray.items(), tray_box_open, self.attention_phase);
    }

    fn launch(&mut self, app: &DesktopApp) {
        match apps::launch(app) {
            Ok(child) => {
                println!("launched {:?} (pid {}, Exec {:?}{})", app.name, child.id(), app.exec, if app.terminal { ", in a terminal" } else { "" });
                self.last_launch = Some((app.name.clone(), child.id()));
                drop(child);
            }
            Err(e) => println!("launch failed: {e}"),
        }
    }
}

/// The compositor objects the bar bound, and the buffers awaiting release.
struct Client {
    conn: Conn,
    compositor: u32,
    shm: u32,
    layer_shell: u32,
    toplevel_manager: u32,
    ext_toplevel_list: u32,
    seat: u32,
    seat_caps: u32,
    pointer: u32,
    keyboard: u32,
    outputs: Vec<OutputInfo>,
    bar_window: Option<LayerWindow>,
    pending_buffers: Vec<u32>,
    sync_done: Vec<u32>,
    closed: bool,
}

impl Client {
    fn bind(&mut self, global: &Global, want_version: u32) -> Result<u32, String> {
        let id = self.conn.new_id();
        let version = global.version.min(want_version);
        self.conn.send(
            2, // the registry, created first below
            REGISTRY_BIND,
            &[Arg::U32(global.name), Arg::Str(global.interface.clone()), Arg::U32(version), Arg::NewId(id)],
        )?;
        Ok(id)
    }

    /// Paints `fb` onto a layer surface through a fresh shm buffer. The
    /// buffer stays in `pending_buffers` until the compositor releases
    /// it; the pool and the memfd go right away.
    fn present(&mut self, window: &LayerWindow, fb: &Framebuffer) -> Result<(), String> {
        let stride = fb.width * 4;
        let size = stride * fb.height;
        // SAFETY: memfd_create/ftruncate/close are plain libc calls; the
        // descriptor is handed to the compositor and closed here after.
        let fd = unsafe { memfd_create(c"bevel-frutivia".as_ptr() as *const u8, 0) };
        if fd < 0 {
            return Err(format!("memfd_create failed: {}", std::io::Error::last_os_error()));
        }
        let result = (|| -> Result<u32, String> {
            // SAFETY: as above.
            if unsafe { ftruncate(fd, size as i64) } != 0 {
                return Err(format!("ftruncate on the shm file failed: {}", std::io::Error::last_os_error()));
            }
            // Write the pixels through a second descriptor of the same
            // file (the compositor maps the one it receives).
            {
                use std::os::unix::io::FromRawFd;
                // SAFETY: dup the memfd so closing this File does not
                // close the descriptor being sent.
                let dup = unsafe { libc_dup(fd) };
                if dup < 0 {
                    return Err(format!("dup of the shm file failed: {}", std::io::Error::last_os_error()));
                }
                let mut file = unsafe { std::fs::File::from_raw_fd(dup) };
                let mut bytes = Vec::with_capacity(fb.pixels.len() * 4);
                for pixel in &fb.pixels {
                    bytes.extend_from_slice(&pixel.to_ne_bytes());
                }
                file.write_all(&bytes).map_err(|e| format!("writing the shm buffer failed: {e}"))?;
            }
            let pool = self.conn.new_id();
            self.conn.send(self.shm, SHM_CREATE_POOL, &[Arg::NewId(pool), Arg::Fd(fd), Arg::I32(size)])?;
            let buffer = self.conn.new_id();
            self.conn.send(
                pool,
                POOL_CREATE_BUFFER,
                &[
                    Arg::NewId(buffer),
                    Arg::I32(0),
                    Arg::I32(fb.width),
                    Arg::I32(fb.height),
                    Arg::I32(stride),
                    Arg::U32(FORMAT_ARGB8888),
                ],
            )?;
            self.conn.send(pool, POOL_DESTROY, &[])?;
            self.conn.send(window.surface, SURFACE_ATTACH, &[Arg::Obj(buffer), Arg::I32(0), Arg::I32(0)])?;
            self.conn.send(window.surface, SURFACE_DAMAGE_BUFFER, &[Arg::I32(0), Arg::I32(0), Arg::I32(fb.width), Arg::I32(fb.height)])?;
            self.conn.send(window.surface, SURFACE_COMMIT, &[])?;
            Ok(buffer)
        })();
        // SAFETY: the descriptor was sent (or the attempt failed); either
        // way this process is done with it.
        unsafe { close(fd) };
        self.pending_buffers.push(result?);
        Ok(())
    }

    fn paint_bar(&mut self, shell: &mut Shell) -> Result<(), String> {
        let (fb, layout) = render_bar_state(shell.look, shell.bar_w / shell.scale, shell.scale, &shell.bar);
        shell.layout = layout;
        if let Some(window) = &self.bar_window {
            if window.configured {
                let window = LayerWindow { surface: window.surface, layer_surface: window.layer_surface, width: window.width, height: window.height, configured: true };
                self.present(&window, &fb)?;
            }
        }
        Ok(())
    }

    fn paint_menus(&mut self, shell: &mut Shell) -> Result<(), String> {
        let room = (shell.output_h - shell.bar_h) / shell.scale;
        for at in 0..shell.menus.len() {
            let (hover, from, context) = (shell.menus[at].hover, shell.menus[at].from, shell.menus[at].context);
            let render = if context {
                crate::render_context_menu(shell.look, hover, shell.scale).expect("context menu in a generic flavor")
            } else if from.is_none() {
                render_menu(shell.look, &shell.apps, room, hover, shell.scale)
            } else {
                let parent = &shell.menus[0];
                let parent_rect = Rect::new(parent.x, parent.y, parent.render.fb.width, parent.render.fb.height);
                let r = parent.render.layout.rects[from.unwrap()];
                let entry_rect = Rect::new(parent.x + r.x * shell.scale, parent.y + r.y * shell.scale, r.w * shell.scale, r.h * shell.scale);
                render_cascade(
                    shell.look,
                    &shell.apps,
                    Rect::new(0, 0, shell.output_w, shell.output_h),
                    parent_rect,
                    entry_rect,
                    hover,
                    shell.scale,
                )
                .0
            };
            shell.menus[at].render = render;
            if shell.menus[at].window.configured {
                let window = LayerWindow {
                    surface: shell.menus[at].window.surface,
                    layer_surface: shell.menus[at].window.layer_surface,
                    width: shell.menus[at].window.width,
                    height: shell.menus[at].window.height,
                    configured: true,
                };
                let fb = shell.menus[at].render.fb.clone();
                self.present(&window, &fb)?;
            }
        }
        Ok(())
    }

    /// Creates a layer surface with the given anchor/margin/size/exclusive
    /// zone and commits it; the picture follows on configure.
    fn layer_window(
        &mut self,
        output: u32,
        layer: u32,
        anchor: u32,
        margin: (i32, i32, i32, i32), // top, right, bottom, left
        size: (i32, i32),
        exclusive_zone: i32,
        keyboard: u32,
        namespace: &str,
    ) -> Result<LayerWindow, String> {
        let surface = self.conn.new_id();
        self.conn.send(self.compositor, COMPOSITOR_CREATE_SURFACE, &[Arg::NewId(surface)])?;
        let layer_surface = self.conn.new_id();
        self.conn.send(
            self.layer_shell,
            LAYER_GET_SURFACE,
            &[Arg::NewId(layer_surface), Arg::Obj(surface), Arg::Obj(output), Arg::U32(layer), Arg::Str(namespace.into())],
        )?;
        self.conn.send(layer_surface, LAYER_SET_SIZE, &[Arg::U32(size.0 as u32), Arg::U32(size.1 as u32)])?;
        self.conn.send(layer_surface, LAYER_SET_ANCHOR, &[Arg::U32(anchor)])?;
        self.conn.send(layer_surface, LAYER_SET_EXCLUSIVE_ZONE, &[Arg::I32(exclusive_zone)])?;
        self.conn.send(
            layer_surface,
            LAYER_SET_MARGIN,
            &[Arg::I32(margin.0), Arg::I32(margin.1), Arg::I32(margin.2), Arg::I32(margin.3)],
        )?;
        self.conn.send(layer_surface, LAYER_SET_KEYBOARD, &[Arg::U32(keyboard)])?;
        self.conn.send(surface, SURFACE_COMMIT, &[])?;
        Ok(LayerWindow { surface, layer_surface, width: size.0, height: size.1, configured: false })
    }

    fn destroy_window(&mut self, window: &LayerWindow) -> Result<(), String> {
        self.conn.send(window.layer_surface, LAYER_DESTROY, &[])?;
        self.conn.send(window.surface, SURFACE_DESTROY, &[])
    }
}

unsafe extern "C" {
    #[link_name = "dup"]
    fn libc_dup(fd: i32) -> i32;
}

/// Runs the bar on Wayland. `monitor_want` picks the output by name or
/// index (Wayland has no primary output; the first is the default).
pub fn run(
    look: Look,
    scale: i32,
    seconds: u64,
    apps: Vec<DesktopApp>,
    monitor_want: Option<&str>,
    no_strut: bool,
) -> Result<(), String> {
    let mut conn = Conn::connect()?;
    // The registry is object 2 by construction (first id allocated).
    let registry = conn.new_id();
    debug_assert_eq!(registry, 2);
    conn.send(DISPLAY, DISPLAY_GET_REGISTRY, &[Arg::NewId(registry)])?;
    let sync = conn.new_id();
    conn.send(DISPLAY, DISPLAY_SYNC, &[Arg::NewId(sync)])?;

    let mut client = Client {
        conn,
        compositor: 0,
        shm: 0,
        layer_shell: 0,
        toplevel_manager: 0,
        ext_toplevel_list: 0,
        seat: 0,
        seat_caps: 0,
        pointer: 0,
        keyboard: 0,
        outputs: Vec::new(),
        bar_window: None,
        pending_buffers: Vec::new(),
        sync_done: Vec::new(),
        closed: false,
    };
    let mut globals: Vec<Global> = Vec::new();
    let mut shell = Shell {
        look,
        scale: if scale == 0 { 1 } else { scale },
        output_w: 1280,
        output_h: 720,
        bar: demo::bar(look),
        layout: render_bar_state(look, 640, scale, &demo::bar(look)).1,
        bar_w: 1280,
        bar_h: look.theme().bar.height * scale,
        apps,
        windows: Vec::new(),
        task_protocol: TaskProtocol::None,
        tasks_dirty: false,
        tray: Tray::new(),
        tray_visible: Vec::new(),
        attention_phase: false,
        last_launch: None,
        menus: Vec::new(),
        pointer_surface: 0,
        pointer_x: 0.0,
        pointer_y: 0.0,
        keyboard_surface: 0,
        keyboard_left_menu: false,
    };
    shell.rebuild_bar();

    // First roundtrip: the globals. Without layer-shell there is no
    // panel residence to offer (GNOME), which --backend auto turns into
    // the X11 fallback and an explicit --backend wayland into an error.
    let deadline = Instant::now() + Duration::from_secs(5);
    while !client.sync_done.contains(&sync) {
        if Instant::now() >= deadline {
            return Err("the compositor did not answer the first roundtrip".into());
        }
        for (object, opcode, body) in client.conn.pump(Duration::from_millis(200))? {
            dispatch(&mut client, &mut shell, &mut globals, object, opcode, &body)?;
        }
    }
    let find = |interface: &str| globals.iter().find(|g| g.interface == interface).cloned();
    let Some(layer_global) = find("zwlr_layer_shell_v1") else {
        let offered: Vec<&str> = globals.iter().map(|g| g.interface.as_str()).collect();
        return Err(format!(
            "{NO_LAYER_SHELL}this compositor does not offer zwlr_layer_shell_v1 (it offers: {}), so a panel cannot reserve its strip here; GNOME/Mutter is the usual case",
            offered.join(", ")
        ));
    };
    let compositor_global = find("wl_compositor").ok_or("the compositor offers no wl_compositor")?;
    let shm_global = find("wl_shm").ok_or("the compositor offers no wl_shm")?;
    client.compositor = client.bind(&compositor_global, 4)?;
    client.shm = client.bind(&shm_global, 1)?;
    client.layer_shell = client.bind(&layer_global, 4)?;
    // The window list: wlr foreign-toplevel when offered (state plus
    // activate/minimize/close), else the ext list (read-only), else
    // no task buttons and the log says why. Binding before the second
    // roundtrip means the windows already open arrive with it.
    let wlr_global = find("zwlr_foreign_toplevel_manager_v1");
    let ext_global = find("ext_foreign_toplevel_list_v1");
    shell.task_protocol = pick_task_protocol(wlr_global.is_some(), ext_global.is_some());
    match shell.task_protocol {
        TaskProtocol::Wlr => {
            let global = wlr_global.unwrap();
            println!(
                "wayland tasks: zwlr_foreign_toplevel_manager_v1 v{} (titles, app ids, state, activate/minimize/close)",
                global.version.min(3)
            );
            client.toplevel_manager = client.bind(&global, 3)?;
        }
        TaskProtocol::Ext => {
            let global = ext_global.unwrap();
            println!(
                "wayland tasks: ext_foreign_toplevel_list_v1 v{} (read-only list: titles and app ids, no state, no activation)",
                global.version.min(1)
            );
            client.ext_toplevel_list = client.bind(&global, 1)?;
        }
        TaskProtocol::None => {
            println!(
                "wayland tasks: this compositor offers neither zwlr_foreign_toplevel_manager_v1 nor ext_foreign_toplevel_list_v1, so the bar stands without task buttons (pinned programs, tray, clock and menu are real)"
            );
        }
    }
    if let Some(seat_global) = find("wl_seat") {
        // Pointer/keyboard objects are only created when the seat
        // advertises the capability (asking earlier is a protocol
        // error, as a headless seat with no devices proves); the
        // capabilities event handler creates them as they appear.
        client.seat = client.bind(&seat_global, 5)?;
    }
    for global in globals.iter().filter(|g| g.interface == "wl_output") {
        let object = client.bind(global, 4)?;
        client.outputs.push(OutputInfo { object, ..Default::default() });
    }
    // Second roundtrip: output geometry/mode/name and seat capabilities.
    let sync2 = client.conn.new_id();
    client.conn.send(DISPLAY, DISPLAY_SYNC, &[Arg::NewId(sync2)])?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while !client.sync_done.contains(&sync2) {
        if Instant::now() >= deadline {
            return Err("the compositor did not answer the second roundtrip".into());
        }
        for (object, opcode, body) in client.conn.pump(Duration::from_millis(200))? {
            dispatch(&mut client, &mut shell, &mut globals, object, opcode, &body)?;
        }
    }
    if client.seat != 0 && client.pointer == 0 && client.keyboard == 0 {
        println!("wayland: the seat advertises no pointer/keyboard yet; input objects follow when it does");
    }

    // The output the bar stands on.
    let output = {
        let names: Vec<String> = client
            .outputs
            .iter()
            .map(|o| format!("{} {}x{}", if o.name.is_empty() { "(unnamed)" } else { &o.name }, o.width, o.height))
            .collect();
        if !names.is_empty() {
            println!("wayland outputs: {}", names.join(", "));
        }
        let chosen = match monitor_want {
            None | Some("primary") => client.outputs.first(),
            Some(word) => word
                .parse::<usize>()
                .ok()
                .and_then(|i| client.outputs.get(i))
                .or_else(|| client.outputs.iter().find(|o| o.name == word))
                .or_else(|| {
                    println!("monitor: no output {word:?}; using the first");
                    client.outputs.first()
                }),
        };
        chosen.cloned()
    };
    if let Some(output) = &output {
        if output.width > 0 {
            shell.output_w = output.width;
            shell.output_h = output.height;
            shell.bar_w = output.width;
        }
        println!("bar output: {} ({}x{})", if output.name.is_empty() { "(unnamed)" } else { &output.name }, shell.output_w, shell.output_h);
    }
    // Auto scale resolves against the real output (1x except 4K-class),
    // before the bar surface is sized from it.
    shell.scale = crate::resolve_scale(scale, shell.output_w, shell.output_h);
    shell.bar_h = look.theme().bar.height * shell.scale;
    println!("scale: {}x on a {}x{} output (--scale auto|1|2 overrides)", shell.scale, shell.output_w, shell.output_h);
    let output_object = output.map(|o| o.object).unwrap_or(0);

    // The bar surface: anchored bottom/left/right, exclusive zone its
    // height (or 0 with --no-strut, floating over maximized windows).
    // No keyboard interactivity: a panel that takes keyboard focus on
    // click deactivates the very window its task button just activated
    // (the sway proof caught exactly that); the menu surfaces ask for
    // exclusive keyboard while they stand instead.
    let exclusive = if no_strut { 0 } else { shell.bar_h };
    let window = client.layer_window(
        output_object,
        LAYER_TOP,
        ANCHOR_BOTTOM | ANCHOR_LEFT | ANCHOR_RIGHT,
        (0, 0, 0, 0),
        (0, shell.bar_h),
        exclusive,
        KEYBOARD_NONE,
        "bevel-frutivia",
    )?;
    client.bar_window = Some(window);
    println!(
        "{} bar on Wayland layer-shell: {}px tall, exclusive zone {} ({}), {} real programs; click Start",
        look.title(),
        shell.bar_h,
        exclusive,
        if no_strut { "--no-strut" } else { "maximized windows stop above it" },
        shell.apps.len()
    );
    if shell.task_protocol != TaskProtocol::None {
        println!("wayland: {} window(s) on the bar", shell.visible_windows().len());
    }

    let deadline = (seconds > 0).then(|| Instant::now() + Duration::from_secs(seconds));
    let mut last_blink = Instant::now();
    loop {
        for (object, opcode, body) in client.conn.pump(Duration::from_millis(20))? {
            dispatch(&mut client, &mut shell, &mut globals, object, opcode, &body)?;
        }
        if client.closed {
            println!("wayland: the compositor closed the bar surface; exiting");
            break;
        }
        if shell.tasks_dirty {
            shell.tasks_dirty = false;
            shell.rebuild_bar();
            client.paint_bar(&mut shell)?;
        }
        if shell.keyboard_left_menu {
            shell.keyboard_left_menu = false;
            let focus_in_menu = shell.menus.iter().any(|m| m.window.surface == shell.keyboard_surface);
            if !shell.menus.is_empty() && !focus_in_menu {
                close_menus(&mut client, &mut shell, "keyboard focus left")?;
            }
        }
        if crate::pack_changed() {
            println!("era pack changed; reloading the era from it");
            shell.rebuild_bar();
            client.paint_bar(&mut shell)?;
        }
        // The minute tick, the tray, the attention blink.
        let (clock, date) = demo::clock_and_date();
        if clock != shell.bar.clock || date != shell.bar.date {
            shell.bar.clock = clock;
            shell.bar.date = date;
            client.paint_bar(&mut shell)?;
        }
        if shell.tray.poll() {
            shell.rebuild_bar();
            client.paint_bar(&mut shell)?;
        }
        if shell.tray.items().iter().any(|i| i.needs_attention()) && last_blink.elapsed() >= Duration::from_millis(700) {
            last_blink = Instant::now();
            shell.attention_phase = !shell.attention_phase;
            shell.rebuild_bar();
            client.paint_bar(&mut shell)?;
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            break;
        }
    }
    if !shell.menus.is_empty() {
        close_menus(&mut client, &mut shell, "exiting")?;
    }
    if let Some(window) = client.bar_window.take() {
        client.destroy_window(&window)?;
    }
    Ok(())
}

/// Routes one compositor event. Globals are collected during the first
/// roundtrips and ignored after.
fn dispatch(
    client: &mut Client,
    shell: &mut Shell,
    globals: &mut Vec<Global>,
    object: u32,
    opcode: u16,
    body: &[u8],
) -> Result<(), String> {
    let mut r = Reader::new(body);
    if std::env::var_os("BEVEL_LINUX_DEBUG_INPUT").is_some() {
        println!("wayland event: object {object} opcode {opcode} body {} bytes", body.len());
    }
    if object == DISPLAY {
        match opcode {
            0 => {
                // wl_display.error: object, code, message.
                let (bad, code) = (r.u32(), r.u32());
                let message = r.string();
                return Err(format!("the compositor reported a protocol error on object {bad} (code {code}): {message}"));
            }
            1 => {} // delete_id: ids are never reused, nothing to do
            _ => {}
        }
        return Ok(());
    }
    if object == 2 {
        // wl_registry.global / global_remove
        if opcode == 0 {
            let name = r.u32();
            let interface = r.string();
            let version = r.u32();
            globals.push(Global { name, interface, version });
        }
        return Ok(());
    }
    if client.sync_done.len() < 64 && opcode == 0 && body.len() == 4 {
        // A wl_callback.done is the only 4-byte opcode-0 event among the
        // objects bound before the bar stands; after that, buffer
        // releases (0-byte) and configures (12-byte) take over. The sync
        // ids are checked by the caller, so recording every candidate is
        // harmless: a configure's serial is never a sync id.
        client.sync_done.push(object);
        // Fall through: a layer configure also lands here and is handled
        // by its object check below.
    }
    // wl_buffer.release
    if opcode == 0 && body.is_empty() && client.pending_buffers.contains(&object) {
        client.pending_buffers.retain(|b| *b != object);
        client.conn.send(object, BUFFER_DESTROY, &[])?;
        return Ok(());
    }
    // wl_output events
    if let Some(output) = client.outputs.iter_mut().find(|o| o.object == object) {
        match opcode {
            1 => {
                // mode: flags, width, height, refresh; the current mode
                // (flag 1) is the output's size.
                let (flags, width, height) = (r.u32(), r.i32(), r.i32());
                if flags & 1 != 0 {
                    output.width = width;
                    output.height = height;
                }
            }
            4 => output.name = r.string(),
            _ => {}
        }
        return Ok(());
    }
    // Layer surface configure/closed (bar, menu, cascade).
    let layer_at = if client.bar_window.as_ref().is_some_and(|w| w.layer_surface == object) {
        Some(usize::MAX)
    } else {
        shell.menus.iter().position(|m| m.window.layer_surface == object)
    };
    if let Some(at) = layer_at {
        match opcode {
            0 => {
                let (serial, width, height) = (r.u32(), r.i32(), r.i32());
                client.conn.send(object, LAYER_ACK_CONFIGURE, &[Arg::U32(serial)])?;
                if at == usize::MAX {
                    if width > 0 {
                        shell.bar_w = width;
                        shell.output_w = width;
                    }
                    if height > 0 {
                        shell.bar_h = height;
                    }
                    if let Some(window) = &mut client.bar_window {
                        window.configured = true;
                        window.width = shell.bar_w;
                        window.height = shell.bar_h;
                    }
                    println!("wayland: bar configured at {}x{}", shell.bar_w, shell.bar_h);
                    client.paint_bar(shell)?;
                } else {
                    shell.menus[at].window.configured = true;
                    client.paint_menus(shell)?;
                }
            }
            1 => {
                if at == usize::MAX {
                    client.closed = true;
                } else {
                    println!("wayland: the compositor closed a menu surface");
                    close_menus(client, shell, "compositor closed it")?;
                }
            }
            _ => {}
        }
        return Ok(());
    }
    // Foreign-toplevel managers: a new handle per window, and the
    // finished word when the compositor takes the protocol away.
    if object == client.toplevel_manager && client.toplevel_manager != 0 {
        match opcode {
            0 => {
                let handle = r.u32();
                shell.windows.push(Toplevel::new(handle));
            }
            1 => println!("wayland tasks: the compositor finished zwlr_foreign_toplevel_manager_v1; task buttons stop updating"),
            _ => {}
        }
        return Ok(());
    }
    if object == client.ext_toplevel_list && client.ext_toplevel_list != 0 {
        match opcode {
            0 => {
                let handle = r.u32();
                shell.windows.push(Toplevel::new(handle));
            }
            1 => println!("wayland tasks: the compositor finished ext_foreign_toplevel_list_v1; task buttons stop updating"),
            _ => {}
        }
        return Ok(());
    }
    // One window's handle. The two protocols number their events
    // differently; both accumulate pending values until `done`.
    if let Some(at) = shell.windows.iter().position(|w| w.handle == object) {
        let mut closed = false;
        match shell.task_protocol {
            TaskProtocol::Wlr => match opcode {
                0 => shell.windows[at].next_title = Some(r.string()),
                1 => shell.windows[at].next_app_id = Some(r.string()),
                2 => {
                    let output = r.u32();
                    shell.windows[at].output_enter(output);
                }
                3 => {
                    let output = r.u32();
                    shell.windows[at].output_leave(output);
                }
                4 => shell.windows[at].next_state = Some(TopState::from_array(&r.array())),
                5 => {
                    if shell.windows[at].apply_done() {
                        let w = &shell.windows[at];
                        println!(
                            "wayland task: {:?} (app_id {:?}, activated {}, minimized {})",
                            w.display_title(),
                            w.app_id,
                            w.state.activated,
                            w.state.minimized
                        );
                        shell.tasks_dirty = true;
                    }
                }
                6 => closed = true,
                _ => {} // parent and anything newer: not the bar's business
            },
            TaskProtocol::Ext => match opcode {
                0 => closed = true,
                1 => {
                    if shell.windows[at].apply_done() {
                        let w = &shell.windows[at];
                        println!("wayland task: {:?} (app_id {:?}, read-only list)", w.display_title(), w.app_id);
                        shell.tasks_dirty = true;
                    }
                }
                2 => shell.windows[at].next_title = Some(r.string()),
                3 => shell.windows[at].next_app_id = Some(r.string()),
                4 => shell.windows[at].next_identifier = Some(r.string()),
                _ => {}
            },
            TaskProtocol::None => {}
        }
        if closed {
            let gone = shell.windows.remove(at);
            println!("wayland task closed: {:?}", gone.display_title());
            shell.tasks_dirty = true;
            // The handle is destroyed by the client after `closed`,
            // as both protocols ask.
            let destroy = if shell.task_protocol == TaskProtocol::Ext { EXT_TOP_DESTROY } else { TOP_DESTROY };
            client.conn.send(object, destroy, &[])?;
        }
        return Ok(());
    }
    // Seat capabilities: create the pointer/keyboard objects as the
    // capabilities appear (and only then), and release them when a
    // capability leaves — a wl_pointer whose device went away never
    // speaks again, so the next device needs a fresh object (the sway
    // proof's second synthetic click caught exactly that).
    if object == client.seat && client.seat != 0 && opcode == 0 {
        let caps = r.u32();
        client.seat_caps = caps;
        if caps & 1 != 0 && client.pointer == 0 {
            client.pointer = client.conn.new_id();
            client.conn.send(client.seat, SEAT_GET_POINTER, &[Arg::NewId(client.pointer)])?;
            println!("wayland: seat gained a pointer");
        } else if caps & 1 == 0 && client.pointer != 0 {
            // wl_pointer.release (seat version 5 is bound above).
            client.conn.send(client.pointer, 1, &[])?;
            client.pointer = 0;
            shell.pointer_surface = 0;
            println!("wayland: seat lost its pointer");
        }
        if caps & 2 != 0 && client.keyboard == 0 {
            client.keyboard = client.conn.new_id();
            client.conn.send(client.seat, SEAT_GET_KEYBOARD, &[Arg::NewId(client.keyboard)])?;
            println!("wayland: seat gained a keyboard");
        } else if caps & 2 == 0 && client.keyboard != 0 {
            // wl_keyboard.release.
            client.conn.send(client.keyboard, 0, &[])?;
            client.keyboard = 0;
            shell.keyboard_surface = 0;
            println!("wayland: seat lost its keyboard");
        }
        return Ok(());
    }
    // Pointer events.
    if object == client.pointer && client.pointer != 0 {
        match opcode {
            0 => {
                // enter: serial, surface, x, y
                let _serial = r.u32();
                shell.pointer_surface = r.u32();
                shell.pointer_x = r.fixed();
                shell.pointer_y = r.fixed();
                if std::env::var_os("BEVEL_LINUX_DEBUG_INPUT").is_some() {
                    println!("wayland input: pointer enter surface {} at ({}, {})", shell.pointer_surface, shell.pointer_x, shell.pointer_y);
                }
            }
            1 => {
                shell.pointer_surface = 0;
                if shell.bar.pointer.is_some() {
                    shell.bar.pointer = None;
                    shell.bar.pointer_down = false;
                    client.paint_bar(shell)?;
                }
            }
            2 => {
                let _time = r.u32();
                shell.pointer_x = r.fixed();
                shell.pointer_y = r.fixed();
                pointer_motion(client, shell)?;
            }
            3 => {
                let (_serial, _time, button, state) = (r.u32(), r.u32(), r.u32(), r.u32());
                if std::env::var_os("BEVEL_LINUX_DEBUG_INPUT").is_some() {
                    println!("wayland input: button {button:#x} state {state} on surface {} at ({}, {})", shell.pointer_surface, shell.pointer_x, shell.pointer_y);
                }
                if state == 1 {
                    // evdev buttons: 0x110 left, 0x111 right, 0x112 middle.
                    let button = match button {
                        0x110 => 1,
                        0x112 => 2,
                        0x111 => 3,
                        _ => 0,
                    };
                    if button != 0 {
                        pointer_press(client, shell, button)?;
                    }
                }
            }
            _ => {}
        }
        return Ok(());
    }
    // Keyboard events.
    if object == client.keyboard && client.keyboard != 0 {
        match opcode {
            0 => {
                // keymap: format, fd, size. The stored letters need no
                // keymap; evdev codes are read directly. Close the fd.
                let _format = r.u32();
                let _size = r.u32();
                if let Some(fd) = client.conn.fds.pop_front() {
                    // SAFETY: the descriptor arrived with this event.
                    unsafe { close(fd) };
                }
            }
            1 => {
                let _serial = r.u32();
                shell.keyboard_surface = r.u32();
                let _keys = r.array();
            }
            2 => {
                let _serial = r.u32();
                let surface = r.u32();
                if shell.menus.iter().any(|m| m.window.surface == surface) {
                    shell.keyboard_left_menu = true;
                }
                if shell.keyboard_surface == surface {
                    shell.keyboard_surface = 0;
                }
            }
            3 => {
                let (_serial, _time, key, state) = (r.u32(), r.u32(), r.u32(), r.u32());
                if state == 1 {
                    key_press(client, shell, key)?;
                }
            }
            _ => {}
        }
        return Ok(());
    }
    Ok(())
}

fn pointer_motion(client: &mut Client, shell: &mut Shell) -> Result<(), String> {
    let (x, y) = (shell.pointer_x as i32, shell.pointer_y as i32);
    if !shell.menus.is_empty() {
        let at = shell.menus.iter().position(|m| m.window.surface == shell.pointer_surface);
        if let Some(at) = at {
            let hover = shell.menus[at].render.layout.hit(
                &shell.menus[at].render.menu,
                shell.menus[at].render.style,
                x / shell.scale,
                y / shell.scale,
            );
            if shell.menus[at].hover != hover {
                shell.menus[at].hover = hover;
                if let Some(i) = hover {
                    println!("menu hover: {:?}", clean_label(&shell.menus[at].render.menu.entries[i].label));
                }
                let on_programs = at == 0
                    && hover.is_some_and(|i| shell.menus[0].render.actions.get(i) == Some(&MenuAction::Programs));
                if on_programs && shell.menus.len() == 1 {
                    open_cascade(client, shell, hover.unwrap())?;
                } else if at == 0 && !on_programs && shell.menus.len() > 1 {
                    close_cascade(client, shell, "hovered another entry")?;
                } else {
                    client.paint_menus(shell)?;
                }
            }
        }
    } else if client.bar_window.as_ref().is_some_and(|w| w.surface == shell.pointer_surface)
        && shell.look.style != BarStyle::Classic
    {
        let hit = hit_bar(&shell.layout, x / shell.scale, y / shell.scale);
        let part = pointer_part(hit);
        if shell.bar.pointer != part {
            shell.bar.pointer = part;
            client.paint_bar(shell)?;
        }
    }
    Ok(())
}

fn pointer_press(client: &mut Client, shell: &mut Shell, button: u32) -> Result<(), String> {
    let (x, y) = (shell.pointer_x as i32, shell.pointer_y as i32);
    let on_bar = client.bar_window.as_ref().is_some_and(|w| w.surface == shell.pointer_surface);
    if !shell.menus.is_empty() {
        if let Some(at) = shell.menus.iter().position(|m| m.window.surface == shell.pointer_surface) {
            if let Some(i) = shell.menus[at].render.layout.hit(
                &shell.menus[at].render.menu,
                shell.menus[at].render.style,
                x / shell.scale,
                y / shell.scale,
            ) {
                return choose(client, shell, at, i);
            }
            return Ok(());
        }
        if on_bar {
            let hit = hit_bar(&shell.layout, x / shell.scale, y / shell.scale);
            if hit == BarHit::Start {
                return close_menus(client, shell, "Start clicked again");
            }
            close_menus(client, shell, "clicked on the bar")?;
            return bar_press(client, shell, x, y, button);
        }
        return Ok(());
    }
    if on_bar {
        shell.bar.pointer_down = true;
        bar_press(client, shell, x, y, button)?;
        shell.bar.pointer_down = false;
        client.paint_bar(shell)?;
    }
    Ok(())
}

/// A button press on the bar at bar-local screen pixels, as in x11.rs.
fn bar_press(client: &mut Client, shell: &mut Shell, x: i32, y: i32, button: u32) -> Result<(), String> {
    let hit = hit_bar(&shell.layout, x / shell.scale, y / shell.scale);
    if button == 3 && !matches!(hit, BarHit::Tray(_) | BarHit::Task(_)) {
        return open_context_menu(client, shell, x);
    }
    if button != 1 && !matches!(hit, BarHit::Tray(_) | BarHit::Task(_)) {
        println!("bar button {button} on {hit:?} (only the tray and task buttons answer it yet)");
        return Ok(());
    }
    match hit {
        BarHit::Start => open_menu(client, shell),
        BarHit::Task(i) => {
            // The i-th button is the i-th committed window, the order
            // rebuild_bar painted them in.
            let Some(window) = shell.visible_windows().get(i).map(|w| (*w).clone()) else {
                return Ok(());
            };
            match shell.task_protocol {
                TaskProtocol::Wlr if button == 2 => {
                    println!("task {:?} close requested (middle click)", window.display_title());
                    client.conn.send(window.handle, TOP_CLOSE, &[])
                }
                TaskProtocol::Wlr if button == 1 && window.state.activated && !window.state.minimized => {
                    println!("task {:?} minimized (it was active)", window.display_title());
                    client.conn.send(window.handle, TOP_SET_MINIMIZED, &[])
                }
                TaskProtocol::Wlr if button == 1 => {
                    if client.seat == 0 {
                        println!("task {:?} cannot activate: the compositor gave no seat", window.display_title());
                        return Ok(());
                    }
                    println!("task {:?} activated", window.display_title());
                    client.conn.send(window.handle, TOP_ACTIVATE, &[Arg::Obj(client.seat)])
                }
                TaskProtocol::Wlr => {
                    println!("task {:?} button {button} (right-click menus are a later step, logged only)", window.display_title());
                    Ok(())
                }
                TaskProtocol::Ext => {
                    println!(
                        "task {:?} clicked (ext_foreign_toplevel_list_v1 is read-only: no activation to ask for)",
                        window.display_title()
                    );
                    Ok(())
                }
                TaskProtocol::None => Ok(()),
            }
        }
        BarHit::Pinned(i) => {
            if let Some(app) = shell.apps.get(i).cloned() {
                println!("pinned program {:?} clicked; launching", app.name);
                shell.launch(&app);
            }
            Ok(())
        }
        BarHit::Tray(i) => {
            if let Some(&item_at) = shell.tray_visible.get(i) {
                let click = match button {
                    2 => TrayClick::SecondaryActivate,
                    3 => TrayClick::ContextMenu,
                    _ => TrayClick::Activate,
                };
                shell.tray.click(item_at, click, x, shell.output_h - shell.bar_h + y);
            } else {
                let name = demo::tray_names(shell.look).get(i).copied().unwrap_or("tray icon");
                println!("tray icon {name:?} clicked (demo tray: no StatusNotifier item stands)");
            }
            Ok(())
        }
        BarHit::TrayArrow => {
            shell.bar.tray_box_open = !shell.bar.tray_box_open;
            println!("hidden-icons arrow clicked; tray overflow {}", if shell.bar.tray_box_open { "open" } else { "closed" });
            shell.rebuild_bar();
            client.paint_bar(shell)
        }
        BarHit::Clock => {
            println!("clock clicked: {} {}", shell.bar.clock, shell.bar.date);
            Ok(())
        }
        BarHit::ShowDesktop => {
            // No show-desktop request exists in layer-shell/foreign-toplevel;
            // minimize every window the protocol lets us touch instead.
            println!("Show desktop clicked (minimizing windows via foreign-toplevel)");
            if shell.task_protocol == TaskProtocol::Wlr {
                for window in shell.visible_windows() {
                    client.conn.send(window.handle, TOP_SET_MINIMIZED, &[])?;
                }
            }
            Ok(())
        }
        BarHit::Empty => Ok(()),
    }
}

// Evdev key codes, as wl_keyboard reports them.
const KEY_ESC: u32 = 1;
const KEY_ENTER: u32 = 28;
const KEY_UP: u32 = 103;
const KEY_LEFT: u32 = 105;
const KEY_RIGHT: u32 = 106;
const KEY_DOWN: u32 = 108;
const KEY_LEFTMETA: u32 = 125;
const KEY_RIGHTMETA: u32 = 126;

fn key_press(client: &mut Client, shell: &mut Shell, key: u32) -> Result<(), String> {
    match key {
        KEY_ESC if shell.menus.len() > 1 => close_cascade(client, shell, "Esc"),
        KEY_ESC if !shell.menus.is_empty() => close_menus(client, shell, "Esc"),
        KEY_LEFTMETA | KEY_RIGHTMETA => {
            if shell.menus.is_empty() {
                open_menu(client, shell)
            } else {
                close_menus(client, shell, "Super")
            }
        }
        KEY_UP | KEY_DOWN if !shell.menus.is_empty() => {
            let dir = if key == KEY_DOWN { 1 } else { -1 };
            let at = shell.menus.len() - 1;
            let menu = &mut shell.menus[at];
            menu.hover = step_hover(&menu.render.menu, menu.render.style, menu.hover, dir);
            client.paint_menus(shell)
        }
        KEY_RIGHT if shell.menus.len() == 1 => {
            if let Some(i) = shell.menus[0].hover {
                if shell.menus[0].render.actions.get(i) == Some(&MenuAction::Programs) {
                    open_cascade(client, shell, i)?;
                    if let Some(cascade) = shell.menus.get_mut(1) {
                        cascade.hover = step_hover(&cascade.render.menu, cascade.render.style, None, 1);
                    }
                    return client.paint_menus(shell);
                }
            }
            Ok(())
        }
        KEY_LEFT if shell.menus.len() > 1 => close_cascade(client, shell, "Left"),
        KEY_ENTER if !shell.menus.is_empty() => {
            let at = shell.menus.len() - 1;
            if let Some(i) = shell.menus[at].hover {
                choose(client, shell, at, i)
            } else {
                Ok(())
            }
        }
        _ => Ok(()),
    }
}

fn open_menu(client: &mut Client, shell: &mut Shell) -> Result<(), String> {
    if !shell.menus.is_empty() {
        return Ok(());
    }
    let room = (shell.output_h - shell.bar_h) / shell.scale;
    let render = render_menu(shell.look, &shell.apps, room, None, shell.scale);
    let (w, h) = (render.fb.width, render.fb.height);
    let x = (shell.layout.start.x * shell.scale).clamp(0, (shell.output_w - w).max(0));
    // Anchored bottom/left with the bar's height as bottom margin and an
    // exclusive zone of -1, so the compositor neither reserves space for
    // the menu nor shifts it for the bar's own reservation.
    let window = client.layer_window(0, LAYER_OVERLAY, ANCHOR_BOTTOM | ANCHOR_LEFT, (0, 0, shell.bar_h, x), (w, h), -1, KEYBOARD_EXCLUSIVE, "bevel-frutivia-menu")?;
    shell.menus.push(MenuWindow { window, render, hover: None, x, y: shell.output_h - shell.bar_h - h, from: None, context: false });
    shell.bar.start_pressed = true;
    client.paint_bar(shell)?;
    println!("Start menu opened ({}, {} real programs)", shell.look.title(), shell.apps.len());
    if shell.look.frutivia { crate::frutivia::play_click(); }
    Ok(())
}

/// The bar's right-click menu at bar-local `x` (Add ISOs at any time in the
/// generic flavors; the Frutivia flavor has none).
fn open_context_menu(client: &mut Client, shell: &mut Shell, x: i32) -> Result<(), String> {
    if !shell.menus.is_empty() {
        return Ok(());
    }
    let Some(render) = crate::render_context_menu(shell.look, None, shell.scale) else {
        println!("bar right-click: no context menu in the Frutivia flavor (it never asks for ISOs)");
        return Ok(());
    };
    let (w, h) = (render.fb.width, render.fb.height);
    let x = x.clamp(0, (shell.output_w - w).max(0));
    let window = client.layer_window(0, LAYER_OVERLAY, ANCHOR_BOTTOM | ANCHOR_LEFT, (0, 0, shell.bar_h, x), (w, h), -1, KEYBOARD_EXCLUSIVE, "bevel-frutivia-menu")?;
    shell.menus.push(MenuWindow { window, render, hover: None, x, y: shell.output_h - shell.bar_h - h, from: None, context: true });
    println!("bar context menu opened (Add ISOs / Adicionar ISOs)");
    Ok(())
}

fn open_cascade(client: &mut Client, shell: &mut Shell, entry: usize) -> Result<(), String> {
    if shell.menus.len() != 1 {
        return Ok(());
    }
    let parent = &shell.menus[0];
    let parent_rect = Rect::new(parent.x, parent.y, parent.render.fb.width, parent.render.fb.height);
    let r = parent.render.layout.rects[entry];
    let entry_rect = Rect::new(parent.x + r.x * shell.scale, parent.y + r.y * shell.scale, r.w * shell.scale, r.h * shell.scale);
    let (render, x, y) = render_cascade(
        shell.look,
        &shell.apps,
        Rect::new(0, 0, shell.output_w, shell.output_h),
        parent_rect,
        entry_rect,
        None,
        shell.scale,
    );
    let (w, h) = (render.fb.width, render.fb.height);
    let bottom_margin = (shell.output_h - (y + h)).max(0);
    let window = client.layer_window(0, LAYER_OVERLAY, ANCHOR_BOTTOM | ANCHOR_LEFT, (0, 0, bottom_margin, x.max(0)), (w, h), -1, KEYBOARD_EXCLUSIVE, "bevel-frutivia-menu")?;
    shell.menus[0].hover = Some(entry);
    shell.menus.push(MenuWindow { window, render, hover: None, x, y, from: Some(entry), context: false });
    client.paint_menus(shell)?;
    println!("Programs cascade opened ({} programs)", shell.apps.len());
    Ok(())
}

fn close_cascade(client: &mut Client, shell: &mut Shell, why: &str) -> Result<(), String> {
    if shell.menus.len() < 2 {
        return Ok(());
    }
    let cascade = shell.menus.pop().unwrap();
    client.destroy_window(&cascade.window)?;
    client.paint_menus(shell)?;
    println!("Programs cascade closed ({why})");
    Ok(())
}

fn close_menus(client: &mut Client, shell: &mut Shell, why: &str) -> Result<(), String> {
    if shell.menus.is_empty() {
        return Ok(());
    }
    for menu in shell.menus.drain(..) {
        client.destroy_window(&menu.window)?;
    }
    shell.bar.start_pressed = false;
    client.paint_bar(shell)?;
    println!("Start menu closed ({why})");
    Ok(())
}

fn choose(client: &mut Client, shell: &mut Shell, at: usize, i: usize) -> Result<(), String> {
    let Some(menu) = shell.menus.get(at) else { return Ok(()) };
    let Some(entry) = menu.render.menu.entries.get(i) else { return Ok(()) };
    if !entry.choosable() {
        println!("menu entry {:?} is grayed out; nothing happens", clean_label(&entry.label));
        return Ok(());
    }
    let label = clean_label(&entry.label);
    match menu.render.actions.get(i).cloned().unwrap_or(MenuAction::None) {
        MenuAction::Programs => {
            if shell.menus.len() > 1 {
                close_cascade(client, shell, "Programs clicked again")
            } else {
                open_cascade(client, shell, i)
            }
        }
        MenuAction::Launch(app_at) => {
            let app = shell.apps.get(app_at).cloned();
            close_menus(client, shell, "program chosen")?;
            if let Some(app) = app {
                shell.launch(&app);
            }
            Ok(())
        }
        MenuAction::Fixed(name) => {
            close_menus(client, shell, "entry chosen")?;
            if !crate::actions::run(&name) {
                println!("menu choice: {name:?} (no Linux meaning mapped yet; logged only)");
            }
            Ok(())
        }
        MenuAction::ToggleBar => {
            close_menus(client, shell, "hide bar chosen")?;
            // Layer-shell has no global shortcut to bring a hidden surface
            // back, so hiding destroys the bar surface and the launcher
            // toggle (or the desktop's own shortcut for it) restarts it.
            if let Some(window) = client.bar_window.take() {
                client.destroy_window(&window)?;
            }
            println!("bar hidden (toggle); the launcher toggle brings it back");
            Ok(())
        }
        MenuAction::AddIsos => {
            close_menus(client, shell, "add ISOs chosen")?;
            #[cfg(feature = "generic")]
            crate::iso_setup::spawn_request();
            Ok(())
        }
        MenuAction::None => {
            println!("menu choice: {label:?} (nothing behind it)");
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_encode_the_way_the_wire_asks() {
        // wl_registry.bind: name, interface string, version, new id.
        let (bytes, fds) = encode(2, 0, &[Arg::U32(7), Arg::Str("wl_shm".into()), Arg::U32(1), Arg::NewId(9)]);
        assert!(fds.is_empty());
        assert_eq!(u32::from_ne_bytes(bytes[0..4].try_into().unwrap()), 2);
        let word = u32::from_ne_bytes(bytes[4..8].try_into().unwrap());
        assert_eq!(word & 0xFFFF, 0);
        assert_eq!((word >> 16) as usize, bytes.len());
        let mut r = Reader::new(&bytes[8..]);
        assert_eq!(r.u32(), 7);
        assert_eq!(r.string(), "wl_shm");
        assert_eq!(r.u32(), 1);
        assert_eq!(r.u32(), 9);
        // A string whose length needs padding, an array, a fixed, an fd.
        let (bytes, fds) = encode(
            5,
            3,
            &[Arg::Str("bevel-frutivia".into()), Arg::Array(vec![1, 2, 3]), Arg::Fixed(256 + 128), Arg::Fd(42)],
        );
        assert_eq!(fds, vec![42]);
        let mut r = Reader::new(&bytes[8..]);
        assert_eq!(r.string(), "bevel-frutivia");
        assert_eq!(r.array(), vec![1, 2, 3]);
        assert_eq!(r.fixed(), 1.5);
    }

    #[test]
    fn configure_and_pointer_events_read_back() {
        // zwlr_layer_surface_v1.configure: serial, width, height.
        let (bytes, _) = encode(11, 0, &[Arg::U32(99), Arg::U32(1280), Arg::U32(56)]);
        let mut r = Reader::new(&bytes[8..]);
        assert_eq!((r.u32(), r.i32(), r.i32()), (99, 1280, 56));
        // wl_pointer.enter: serial, surface, x and y as fixed.
        let (bytes, _) = encode(12, 0, &[Arg::U32(1), Arg::Obj(8), Arg::Fixed(40 * 256), Arg::Fixed(20 * 256 + 128)]);
        let mut r = Reader::new(&bytes[8..]);
        assert_eq!(r.u32(), 1);
        assert_eq!(r.u32(), 8);
        assert_eq!(r.fixed(), 40.0);
        assert_eq!(r.fixed(), 20.5);
        // An empty string and an empty array are just their length.
        let (bytes, _) = encode(3, 0, &[Arg::Str(String::new()), Arg::Array(Vec::new())]);
        let mut r = Reader::new(&bytes[8..]);
        assert_eq!(r.string(), "");
        assert_eq!(r.array(), Vec::<u8>::new());
    }

    #[test]
    fn toplevel_state_array_reads_the_protocol_numbers() {
        // maximized + activated, as the compositor sends the array.
        let mut bytes = Vec::new();
        for value in [0u32, 2] {
            bytes.extend_from_slice(&value.to_ne_bytes());
        }
        let state = TopState::from_array(&bytes);
        assert!(state.maximized && state.activated && !state.minimized && !state.fullscreen);
        assert_eq!(state.task_state(), TaskState::Active);
        // Minimized wins over a stale activated, as the X11 host maps it.
        let mut bytes = Vec::new();
        for value in [1u32, 2, 3, 99] {
            bytes.extend_from_slice(&value.to_ne_bytes());
        }
        let state = TopState::from_array(&bytes);
        assert!(state.minimized && state.fullscreen);
        assert_eq!(state.task_state(), TaskState::Normal);
        assert_eq!(TopState::from_array(&[]).task_state(), TaskState::Normal);
        // A torn final word is ignored, not read past.
        assert_eq!(TopState::from_array(&[2, 0, 0]).task_state(), TaskState::Normal);
    }

    #[test]
    fn toplevel_changes_stand_only_at_done() {
        let mut window = Toplevel::new(42);
        window.next_title = Some("Notes".into());
        window.next_app_id = Some("org.example.Notes".into());
        window.output_enter(7);
        // Nothing stands before done: the bar does not show it yet.
        assert!(!window.committed);
        assert_eq!(window.display_title(), "(untitled)");
        assert!(window.apply_done());
        assert!(window.committed);
        assert_eq!(window.display_title(), "Notes");
        assert_eq!(window.outputs, vec![7]);
        // A done with nothing new is not a change (no repaint).
        assert!(!window.apply_done());
        // A title change alone is.
        window.next_title = Some("Notes — edited".into());
        assert!(window.apply_done());
        assert_eq!(window.title, "Notes — edited");
        // Output leave accumulates against the standing list.
        window.output_leave(7);
        window.output_enter(9);
        assert!(window.apply_done());
        assert_eq!(window.outputs, vec![9]);
    }

    #[test]
    fn app_id_finds_its_program_and_icon() {
        let app = |id: &str, name: &str, icon: Option<&str>| DesktopApp {
            id: id.into(),
            name: name.into(),
            exec: "true".into(),
            icon: icon.map(str::to_string),
            terminal: false,
            categories: Vec::new(),
            path: std::path::PathBuf::from("/usr/share/applications").join(id),
        };
        let apps = vec![
            app("org.libreoffice.LibreOffice.writer.desktop", "LibreOffice Writer", Some("libreoffice-writer")),
            app("foot.desktop", "Foot", None),
        ];
        // The desktop-file id, with and without the suffix, any case.
        assert_eq!(app_for_window(&apps, "org.libreoffice.LibreOffice.writer").unwrap().name, "LibreOffice Writer");
        assert_eq!(app_for_window(&apps, "FOOT").unwrap().name, "Foot");
        assert_eq!(icon_name_for_window(&apps, "org.libreoffice.LibreOffice.writer").as_deref(), Some("libreoffice-writer"));
        // No Icon= on the program: the app id is the theme name.
        assert_eq!(icon_name_for_window(&apps, "foot").as_deref(), Some("foot"));
        // An unknown program still offers its app id as the icon name.
        assert!(app_for_window(&apps, "org.example.Unknown").is_none());
        assert_eq!(icon_name_for_window(&apps, "org.example.Unknown").as_deref(), Some("org.example.Unknown"));
        assert!(icon_name_for_window(&apps, "").is_none());
    }

    #[test]
    fn wlr_wins_over_ext_and_neither_is_honest() {
        assert_eq!(pick_task_protocol(true, true), TaskProtocol::Wlr);
        assert_eq!(pick_task_protocol(true, false), TaskProtocol::Wlr);
        assert_eq!(pick_task_protocol(false, true), TaskProtocol::Ext);
        assert_eq!(pick_task_protocol(false, false), TaskProtocol::None);
    }

    #[test]
    fn toplevel_requests_encode_their_opcodes() {
        // activate carries the seat object; minimize/close/destroy bare.
        let (bytes, _) = encode(42, TOP_ACTIVATE, &[Arg::Obj(9)]);
        let word = u32::from_ne_bytes(bytes[4..8].try_into().unwrap());
        assert_eq!(word & 0xFFFF, 4);
        let mut r = Reader::new(&bytes[8..]);
        assert_eq!(r.u32(), 9);
        for (opcode, want) in [(TOP_SET_MINIMIZED, 2), (TOP_CLOSE, 5), (TOP_DESTROY, 7), (EXT_TOP_DESTROY, 0)] {
            let (bytes, _) = encode(42, opcode, &[]);
            assert_eq!(bytes.len(), 8);
            let word = u32::from_ne_bytes(bytes[4..8].try_into().unwrap());
            assert_eq!(word & 0xFFFF, want);
        }
    }
}
