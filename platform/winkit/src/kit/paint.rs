//! Per-window software pictures. Storage can be reused for a full repaint even when
//! the previous contents cannot be used for a partial one.
use super::{Framebuffer, Host, Hosted, Metric, RECT, Scale, perf, scrub};
use bevel_core::fb::Rect;
use bevel_core::kit::Form;
use bevel_core::luna;

/// Kept between paints only while the window is shown: minimized (WM_SIZE SIZE_MINIMIZED)
/// or hidden (WM_SHOWWINDOW false) it gives every picture back (`Host::release_pictures`),
/// and the next paint allocates again. A window holding a secret keeps none at all.
/// Nothing frees them on a timer: an idle window runs nothing.
#[derive(Default)]
pub(super) struct Buffers {
    pub(super) logical: Framebuffer,
    pub(super) scaled: Framebuffer,
    expanded: Framebuffer,
    list: Framebuffer,
    /// Only a complete, plain form can serve as the base for paint_part.
    pub(super) valid: bool,
    secret: bool,
}

#[cfg(test)]
impl Buffers {
    /// Every picture's reserved pixels together.
    pub(super) fn held(&self) -> usize {
        [&self.logical, &self.scaled, &self.expanded, &self.list].iter().map(|fb| fb.pixels.capacity()).sum()
    }
}

impl Drop for Buffers {
    fn drop(&mut self) {
        if self.secret {
            for picture in [&mut self.logical, &mut self.scaled, &mut self.expanded, &mut self.list] {
                scrub(picture);
            }
        }
    }
}

fn whole(fb: &Framebuffer) -> Rect {
    Rect::new(0, 0, fb.width, fb.height)
}

/// A restored window should not keep a maximized picture indefinitely. Leave room
/// for ordinary resizing and always compare with the window, never the update clip.
fn release_excess(fb: &mut Framebuffer, w: i32, h: i32) {
    let pixels = (w as usize).saturating_mul(h as usize);
    if fb.pixels.capacity() > pixels.saturating_mul(4).max(256 * 1024) {
        *fb = Framebuffer::default();
    }
}

/// At native size even a clipped presentation reads the original picture directly.
/// Fractional clips use the same absolute source coordinates as a full enlargement.
fn present_part(
    scale: Scale,
    fb: &Framebuffer,
    out: &mut Framebuffer,
    r: Rect,
    show: &mut impl FnMut(&Framebuffer, Rect, i32, i32),
) {
    if scale.whole_number() == Some(1) {
        show(fb, r, r.x, r.y);
    } else {
        scale.enlarge_part_into(fb, r, out);
        show(out, whole(out), r.x, r.y);
    }
}

impl<H: Hosted> Host<H> {
    /// Gives back the window's pictures (1x, enlarged, the expanded window and the list) while
    /// nothing of it is shown. Parts waiting for the kept picture go too: the next paint is whole.
    pub(super) fn release_pictures(&mut self) {
        self.buffers = Buffers::default();
        self.parts.get_mut().clear();
    }

    /// The painter owns the pictures until the final transfer. No borrow of the window
    /// list or of a retained picture spans a display call.
    pub(super) fn paint(&mut self, exact: bool, clip: RECT, mut show: impl FnMut(&Framebuffer, Rect, i32, i32)) {
        let mut buffers = std::mem::take(&mut self.buffers);
        buffers.secret = H::holds_secret();
        let mut paint = Some(perf::timer(Metric::Paint));
        if !self.uses_parts.get() || !self.paint_parts(&mut buffers, exact, &mut paint, &mut show) {
            self.parts.get_mut().clear();
            self.paint_full(&mut buffers, paint, clip, &mut show);
        }
        if !buffers.secret {
            self.buffers = buffers;
        }
        // Otherwise Drop wipes every picture, including the list and expanded window.
    }

    fn paint_parts(
        &self,
        buffers: &mut Buffers,
        exact: bool,
        paint: &mut Option<perf::Timer>,
        show: &mut impl FnMut(&Framebuffer, Rect, i32, i32),
    ) -> bool {
        let form = self.hosted.form();
        let fb = &mut buffers.logical;
        if !exact || !buffers.valid || (fb.width, fb.height) != form.size() || !self.plain() {
            return false;
        }
        let mut parts = self.parts.borrow_mut();
        if parts.is_empty() {
            return false;
        }
        // A failed part falls back to a cleared full picture before any part is shown.
        for &r in parts.iter() {
            if !form.paint_part(fb, self.look.theme, &self.look.fonts(), r) {
                return false;
            }
        }
        drop(paint.take());
        let _present = perf::timer(Metric::Present);
        for r in parts.drain(..).filter_map(|r| self.screen_part(r)) {
            present_part(self.look.scale, fb, &mut buffers.scaled, r, show);
        }
        true
    }

    fn paint_full(
        &self,
        buffers: &mut Buffers,
        paint: Option<perf::Timer>,
        clip: RECT,
        show: &mut impl FnMut(&Framebuffer, Rect, i32, i32),
    ) {
        buffers.valid = false;
        let form = self.hosted.form();
        let (w, h) = form.size();
        let s = self.look.scale;
        let q = s.quarters();
        let factor = if self.luna && q > 4 && q % 4 == 0 { q / 4 } else { 1 };
        let masters = self.luna && q > 4 && luna::upscaled();
        let fb = &mut buffers.logical;
        release_excess(fb, w, h);
        release_excess(&mut buffers.scaled, s.len(self.extent.0), s.len(self.extent.1));
        if self.luna {
            // Leave room for the caption before painting so even the first frame
            // can be extended in place without reallocating the painted pixels.
            fb.pixels.clear();
            // Record::taller adds one more row for a menu bar.
            fb.pixels.reserve_exact((w * (h + luna::TALLER + 1)) as usize);
        }
        fb.reset(w, h, 0);
        let ((((), recs), icons), form_ops) = luna::parts(masters, || {
            luna::with_icons(factor, || {
                luna::record(|| {
                    bevel_core::luna_controls::with_hot(self.hot_at, || {
                        form.paint(fb, self.look.theme, &self.look.fonts())
                    })
                })
            })
        });
        let (mut ox, mut oy) = self.origin;
        let mut ops: Vec<_> = form_ops.into_iter().map(|op| op.moved(ox, oy)).collect();
        let mut frame_icons = Vec::new();
        let rec = if self.luna || self.aero { luna::window_frame(recs, (w, h)) } else { None };
        if self.luna {
            if let Some(rec) = &rec {
                let taller = rec.taller();
                if taller > 0 {
                    let offset = (w * taller) as usize;
                    let len = fb.pixels.len();
                    fb.pixels.resize(len + offset, 0);
                    fb.pixels.copy_within(0..len, offset);
                    fb.pixels[..offset].fill(0);
                    fb.height += taller;
                }
                let (frame_ops, caption) =
                    luna::with_icons(factor, || luna::paint(fb, rec, self.frame_hot, &self.look.regular));
                frame_icons = caption;
                oy -= taller;
                ops.extend(frame_ops.into_iter().map(|op| op.moved(ox, oy)));
            }
        }
        if self.aero
            && let Some(aero) = self.look.aero
        {
            // Vista/7's Aero frame round the classic picture (lot 6):
            // displaced sideways and down, the glass over its edges.
            // The composed picture is the window's; what is left of the
            // origin is an open list's reach past it.
            if let Some(rec) = &rec {
                let button = |b: bevel_core::window::TitleButton| match b {
                    bevel_core::window::TitleButton::Help => bevel_core::aero_frame::Button::Help,
                    bevel_core::window::TitleButton::Minimize => bevel_core::aero_frame::Button::Minimize,
                    bevel_core::window::TitleButton::Maximize => {
                        if rec.kind == luna::Kind::Maximized {
                            bevel_core::aero_frame::Button::Restore
                        } else {
                            bevel_core::aero_frame::Button::Maximize
                        }
                    }
                    bevel_core::window::TitleButton::Close => bevel_core::aero_frame::Button::Close,
                };
                // Real glass when the backdrop can be read (2026-12-19):
                // the screen behind this window, itself left out,
                // blurred and colourised by the core engine with the
                // person's glass_* controls. A failed read keeps the
                // opaque simulated frame — never a black window.
                let behind = aero.settings.enabled.then(|| {
                    let mut r = RECT::default();
                    // SAFETY: plain query of our own window.
                    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(self.hwnd, &mut r) };
                    crate::backdrop::behind(self.hwnd, Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top))
                }).flatten();
                *fb = match behind {
                    Some(behind) => {
                        // The backdrop at the composed picture's 1x size.
                        let (dx, dy, bottom) = bevel_core::aero_frame::displacement(rec.kind);
                        let (ow, oh) = (w + 2 * dx, h + dy + bottom);
                        let mut small = Framebuffer::new(ow.max(1), oh.max(1), 0);
                        for y in 0..small.height {
                            for x in 0..small.width {
                                let sx = (x * behind.width / small.width.max(1)).min(behind.width - 1).max(0);
                                let sy = (y * behind.height / small.height.max(1)).min(behind.height - 1).max(0);
                                small.set(x, y, behind.get(sx, sy));
                            }
                        }
                        bevel_core::aero_frame::compose_glass(fb, rec, aero.era, self.frame_hot.map(button), self.frame_held.map(button), &small, (0, 0), &aero.settings)
                    }
                    None => bevel_core::aero_frame::compose(fb, rec, aero.era, self.frame_hot.map(button), self.frame_held.map(button), aero.glass),
                };
                let (dx, dy, _) = bevel_core::aero_frame::displacement(rec.kind);
                ox -= dx;
                oy -= dy;
            }
        }
        if self.luna || self.aero {
            *self.frame_rec.borrow_mut() = rec;
        }

        // An open list may extend past the form. When it fits, draw it directly
        // on the logical picture. Otherwise the larger window has its own stride.
        let fb = if self.extent != (fb.width, fb.height) || (ox, oy) != (0, 0) {
            release_excess(&mut buffers.expanded, self.extent.0, self.extent.1);
            buffers.expanded.reset(self.extent.0, self.extent.1, 0);
            buffers.expanded.blit(fb, ox, oy);
            &mut buffers.expanded
        } else {
            buffers.expanded = Framebuffer::default();
            fb
        };
        if let Some(d) = form.drop_rect() {
            release_excess(&mut buffers.list, d.w, d.h);
            buffers.list.reset(d.w, d.h, 0);
            form.paint_drop(&mut buffers.list, self.look.theme, &self.look.fonts());
            fb.blit(&buffers.list, d.x + self.origin.0, d.y + self.origin.1);
        } else {
            buffers.list = Framebuffer::default();
        }

        let overlay = (masters && !ops.is_empty()) || !icons.is_empty() || !frame_icons.is_empty();
        buffers.valid = self.uses_parts.get() && self.plain() && (fb.width, fb.height) == (w, h) && !overlay;
        drop(paint);
        let _present = perf::timer(Metric::Present);
        let (width, height) = (s.len(fb.width), s.len(fb.height));
        let (x, y) = (clip.left.max(0), clip.top.max(0));
        let (right, bottom) = (clip.right.min(width), clip.bottom.min(height));
        let clip = Rect::new(x, y, right - x, bottom - y);
        let clipped = clip.w > 0 && clip.h > 0 && clip != Rect::new(0, 0, width, height);
        let big = &mut buffers.scaled;
        if !overlay && clipped {
            present_part(s, fb, big, clip, show);
            return;
        }
        if s.whole_number() == Some(1) {
            show(fb, whole(fb), 0, 0);
            return;
        }
        s.enlarge_into(fb, big);
        if masters && !ops.is_empty() {
            luna::lay_masters(big, fb, &ops, s);
        }
        if !icons.is_empty() {
            luna::lay_icons(big, &icons, factor, (ox, self.origin.1));
        }
        if !frame_icons.is_empty() {
            luna::lay_icons(big, &frame_icons, factor, (ox, oy));
        }
        let source = if clipped { clip } else { whole(big) };
        show(big, source, source.x, source.y);
    }
}
