//! Vista's and 7's clock flyout (lot 10, 2026-12-17): a single click
//! on the tray clock opens the analog clock and month calendar
//! (`bevel_core::clock_flyout`), as those Windows did; "Change date
//! and time settings..." opens Date/Time Properties. The classic eras
//! and XP keep their double-click straight to Date/Time Properties.

use bevel_core::clock_flyout::{ClockFlyout, Part};
use bevel_core::theme::BarStyle;

use crate::bar::{self, with_app};
use crate::kit::{self, Hosted};
use crate::log::log;
use crate::util::take_focus;

const TICK: usize = 3;

pub struct ClockFlyoutHost {
    form: ClockFlyout,
}

impl Hosted for ClockFlyoutHost {
    type F = ClockFlyout;
    fn form(&self) -> &ClockFlyout {
        &self.form
    }
    fn form_mut(&mut self) -> &mut ClockFlyout {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Close => kit::close::<ClockFlyoutHost>(),
            Part::Minimize => {
                if let Some(hwnd) = kit::hwnd::<ClockFlyoutHost>() {
                    // SAFETY: our own window.
                    unsafe {
                        windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(
                            hwnd,
                            windows_sys::Win32::UI::WindowsAndMessaging::SW_MINIMIZE,
                        )
                    };
                }
            }
            Part::PrevMonth => kit::update::<ClockFlyoutHost>(|host| host.form.step_month(-1)),
            Part::NextMonth => kit::update::<ClockFlyoutHost>(|host| host.form.step_month(1)),
            Part::Settings => {
                kit::close::<ClockFlyoutHost>();
                crate::datetime_window::open();
            }
            Part::Icon | Part::Maximize => {}
        }
    }
    fn timers() -> &'static [(usize, u32)] {
        &[(TICK, 250)]
    }
    fn timer(&mut self, _id: usize) -> bool {
        let Some(offset) = with_app(|app| app.clock_offset) else {
            return false;
        };
        let now = bar::clock_now(offset);
        if self.form.now == now {
            return false;
        }
        self.form.now = now;
        true
    }
}

/// Opens the flyout above the bar's right end (or brings it forward).
pub fn open() {
    if let Some(hwnd) = kit::hwnd::<ClockFlyoutHost>() {
        take_focus(hwnd);
        return;
    }
    let Some((vista, offset)) = with_app(|app| (app.bar_style == BarStyle::Vista, app.clock_offset)) else {
        return;
    };
    let form = ClockFlyout::for_era(bar::clock_now(offset), vista);
    let place = |w: i32, h: i32| {
        with_app(|app| {
            let x = (app.monitor.right - w - 8).max(app.monitor.left);
            let y = (app.bar_top_on_screen() - h - 4).max(app.monitor.top);
            (x, y)
        })
        .unwrap_or((0, 0))
    };
    if kit::open(ClockFlyoutHost { form }, place).is_some() {
        log("opened the clock flyout");
    }
}
