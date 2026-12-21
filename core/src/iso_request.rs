//! The first-run ISO request (lot 12, Athrio 2026-12-17): "Faça um
//! pedido ao usuário para que ele coloque as ISOs para que o programa
//! funcione como intendido."
//!
//! The generic flavors are faithful only with the person's own era
//! asset pack, built locally from their own Windows ISOs by the
//! extractor. So on first run (and whenever an era has no pack) the
//! program asks for the ISOs the person has — one file picker per
//! era — explains in one breath that the faithful icons, sounds,
//! wallpapers, logon furniture and window dress come from their ISO,
//! that the ISO is read only and nothing is sent anywhere, builds
//! the pack locally, and only then is the era 100% faithful.
//! Continuing without a pack is offered plainly as the reduced mode.
//! The Frutivia flavor never asks: it has its own identity.
//!
//! This module is the testable model and painting; the platform
//! layers feed it the packs already built, open the file pickers and
//! run the embedded extractor. No password is ever asked, and no ISO
//! ever leaves the machine.

use crate::era_assets::PackEra;
use crate::fb::{Framebuffer, Rect};
use crate::text::Fonts;
use crate::theme::rgb;

/// The entry that opens this request at any time (Athrio, 2026-12-21), in the bar's
/// right-click menu and in Bevel95 Settings: English first, Portuguese beside it.
pub const ADD_ISOS_LABEL: &str = "Add ISOs / Adicionar ISOs...";

/// The eras the request offers, in the order they are listed: every era
/// 3.1 to 7, no exception (Athrio, 2026-12-21). Windows 2000's extractor
/// list is not measured on a medium yet (none in the owner's set); the
/// path stands and what cannot be read is reported per file.
pub const ERAS: [PackEra; 7] = [
    PackEra::Win31,
    PackEra::Win95,
    PackEra::Win98,
    PackEra::Win2000,
    PackEra::Xp,
    PackEra::Vista,
    PackEra::Seven,
];

/// What stands for one era in the request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EraState {
    /// No pack built and no ISO chosen yet.
    Missing,
    /// The person picked this ISO file; the pack is not built yet.
    Chosen(String),
    /// The extractor is building the pack from the chosen ISO.
    Building,
    /// The pack stands (built now or found from before): the era is
    /// faithful.
    Ready,
    /// The build failed; the words say why, in the person's terms.
    Failed(String),
}

/// The request screen as a state machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub eras: Vec<(PackEra, EraState)>,
    /// The keyboard's row.
    pub selected: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Repaint,
    /// Open the file picker for this era.
    Browse(PackEra),
    /// Build the packs for every chosen ISO.
    Build,
    /// Continue without (the remaining) packs: the reduced mode.
    ContinueReduced,
    /// Every era the person chose is ready: continue faithful.
    Continue,
}

impl Request {
    /// A request over the eras, `ready` naming the packs already built.
    pub fn new(ready: &[PackEra]) -> Request {
        Request {
            eras: ERAS
                .iter()
                .map(|&era| (era, if ready.contains(&era) { EraState::Ready } else { EraState::Missing }))
                .collect(),
            selected: 0,
        }
    }

    /// Whether the request needs to stand at all: some era has no pack.
    pub fn needed(&self) -> bool {
        self.eras.iter().any(|(_, state)| *state != EraState::Ready)
    }

    pub fn choose(&mut self, era: PackEra, path: String) {
        if let Some((_, state)) = self.eras.iter_mut().find(|(e, _)| *e == era) {
            *state = EraState::Chosen(path);
        }
    }

    pub fn building(&mut self, era: PackEra) {
        if let Some((_, state)) = self.eras.iter_mut().find(|(e, _)| *e == era) {
            *state = EraState::Building;
        }
    }

    pub fn built(&mut self, era: PackEra, result: Result<(), String>) {
        if let Some((_, state)) = self.eras.iter_mut().find(|(e, _)| *e == era) {
            *state = match result {
                Ok(()) => EraState::Ready,
                Err(words) => EraState::Failed(words),
            };
        }
    }

    /// The eras with an ISO chosen and waiting to build.
    pub fn chosen(&self) -> Vec<(PackEra, &str)> {
        self.eras
            .iter()
            .filter_map(|(era, state)| match state {
                EraState::Chosen(path) => Some((*era, path.as_str())),
                _ => None,
            })
            .collect()
    }

    /// The primary button's meaning: build what was chosen; else
    /// continue (faithful where packs stand, reduced where they do not).
    pub fn primary(&self) -> Action {
        if !self.chosen().is_empty() {
            Action::Build
        } else if self.needed() {
            Action::ContinueReduced
        } else {
            Action::Continue
        }
    }

    pub fn primary_label(&self) -> &'static str {
        match self.primary() {
            Action::Build => "Build the packs from my ISOs",
            Action::ContinueReduced => "Continue without ISOs (reduced mode)",
            _ => "Continue",
        }
    }
}

/// Where everything stands in a `w`×`h` window: one row per era with
/// its Browse button, and the primary button along the bottom.
pub struct Layout {
    pub rows: Vec<(PackEra, Rect, Rect)>, // era, row, browse button
    pub primary: Rect,
}

pub fn layout(request: &Request, window: Rect) -> Layout {
    let row_h = 36;
    let top = window.y + 252;
    let rows = request
        .eras
        .iter()
        .enumerate()
        .map(|(i, (era, _))| {
            let row = Rect::new(window.x + 40, top + i as i32 * (row_h + 6), window.w - 80, row_h);
            let browse = Rect::new(row.right() - 118, row.y + 7, 110, 30);
            (*era, row, browse)
        })
        .collect();
    let primary = Rect::new(window.x + 40, window.bottom() - 64, window.w - 80, 40);
    Layout { rows, primary }
}

impl Layout {
    pub fn hit(&self, request: &Request, x: i32, y: i32) -> Action {
        if self.primary.contains(x, y) {
            return request.primary();
        }
        for (era, _, browse) in &self.rows {
            if browse.contains(x, y) {
                return Action::Browse(*era);
            }
        }
        Action::None
    }
}

/// The row title names the best, tested edition of the era (Athrio,
/// 2026-12-21: be explicit that the best ISOs are the ones to use,
/// the ones that were tested).
pub fn era_title(era: PackEra) -> &'static str {
    match era {
        PackEra::Win31 => "Windows 3.11 for Workgroups",
        PackEra::Win95 => "Windows 95 OSR 2.5",
        PackEra::Win98 => "Windows 98 Second Edition",
        PackEra::Win2000 => "Windows 2000 Professional SP4",
        PackEra::Xp => "Windows XP Professional SP3",
        PackEra::Vista => "Windows Vista Ultimate SP2 x64",
        PackEra::Seven => "Windows 7 Ultimate SP1 x64",
    }
}

fn state_words(state: &EraState) -> String {
    match state {
        EraState::Missing => "no pack yet — pick the ISO if you have it".to_string(),
        EraState::Chosen(path) => format!("ISO chosen: {path}"),
        EraState::Building => "building the pack from your ISO…".to_string(),
        EraState::Ready => "pack ready — this era is faithful (Replace ISO… rebuilds it)".to_string(),
        EraState::Failed(words) => format!("could not build: {words}"),
    }
}

/// Paints the request: the explanation, one row per era with its
/// state and Browse button, and the primary button. Neutral dress of
/// its own (it stands before any era is chosen), aqua glass in the
/// Frutivia family without being the Frutivia flavor.
pub fn paint(fb: &mut Framebuffer, fonts: &Fonts, request: &Request, layout: &Layout) {
    let whole = Rect::new(0, 0, fb.width, fb.height);
    for y in 0..fb.height {
        let share = (y * 255 / fb.height.max(1)) as u32;
        let mix = |a: i32, b: i32| (a + (b - a) * share as i32 / 255) as u32;
        fb.hline(0, y, fb.width, rgb((mix(0x1D, 0x0E) << 16) | (mix(0x5A, 0x2E) << 8) | mix(0x7A, 0x4A)));
    }
    let _ = whole;
    let title = crate::text::segoe(22, true);
    title.draw(fb, 41, 29, "Bring your Windows ISOs", rgb(0x0A2438));
    title.draw(fb, 40, 28, "Bring your Windows ISOs", rgb(0xFFFFFF));
    // Explicit, EN + PT (Athrio, 2026-12-21): the best editions are
    // the tested ones, and perfect fidelity asks for them.
    let lines = [
        "Bevel Frutivia is faithful to each era with the icons, sounds, wallpapers,",
        "logon screens and window dress from your own Windows ISO, read only,",
        "built on this computer, nothing sent anywhere. Without an ISO an era",
        "still runs reduced, with drawn stand-ins instead of its own artwork.",
        "For perfect fidelity use the best editions, the tested ones named in",
        "each row below: 3.11 for Workgroups, 95 OSR 2.5, 98 SE, 2000 Pro SP4,",
        "XP Pro SP3, Vista Ultimate SP2 x64, 7 Ultimate SP1 x64. Other editions",
        "may build only a partial pack. / Para fidelidade perfeita, use as",
        "melhores edições, as testadas nomeadas em cada linha abaixo; outras",
        "edições podem montar só um pacote parcial.",
    ];
    for (i, line) in lines.iter().enumerate() {
        fonts.regular.draw(fb, 40, 66 + i as i32 * (fonts.regular.height + 3), line, rgb(0xD8E6F2));
    }
    for (i, (era, row, browse)) in layout.rows.iter().enumerate() {
        let state = &request.eras[i].1;
        let ready = *state == EraState::Ready;
        fb.fill(*row, if ready { rgb(0x1E4A3A) } else { rgb(0x14324A) });
        fb.frame(*row, rgb(0x7FB2D9), rgb(0x7FB2D9));
        fonts.bold.draw(fb, row.x + 14, row.y + 6, era_title(*era), rgb(0xFFFFFF));
        let words = fonts.regular.elide(&state_words(state), row.w - 150);
        fonts.regular.draw(fb, row.x + 14, row.y + 6 + fonts.bold.height + 2, &words, rgb(0xB9D2E8));
        // Every era keeps its button: a ready era's ISO can be replaced at any time
        // (Athrio, 2026-12-21), rebuilding only that era's pack.
        fb.fill(*browse, rgb(0x2E6DA8));
        fb.frame(*browse, rgb(0xCFE2F2), rgb(0xCFE2F2));
        let label = if ready { "Replace ISO…" } else { "Pick ISO…" };
        let x = browse.x + (browse.w - fonts.regular.measure(label)) / 2;
        fonts.regular.draw(fb, x, browse.y + (browse.h - fonts.regular.height) / 2, label, rgb(0xFFFFFF));
    }
    let primary = layout.primary;
    fb.fill(primary, rgb(0x2E7DA8));
    fb.frame(primary, rgb(0xFFFFFF), rgb(0xFFFFFF));
    let label = request.primary_label();
    let x = primary.x + (primary.w - fonts.bold.measure(label)) / 2;
    fonts.bold.draw(fb, x, primary.y + (primary.h - fonts.bold.height) / 2, label, rgb(0xFFFFFF));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_flow() {
        let mut request = Request::new(&[PackEra::Xp]);
        assert!(request.needed());
        assert_eq!(request.primary(), Action::ContinueReduced);
        request.choose(PackEra::Seven, "/isos/win7.iso".into());
        assert_eq!(request.primary(), Action::Build);
        assert_eq!(request.chosen(), vec![(PackEra::Seven, "/isos/win7.iso")]);
        request.building(PackEra::Seven);
        request.built(PackEra::Seven, Ok(()));
        assert_eq!(request.primary(), Action::ContinueReduced, "other eras still missing");
        // A ready era can be given another ISO at any time: its button stands and
        // choosing again rebuilds only that era.
        let mut again = Request::new(&ERAS);
        let lay = layout(&again, Rect::new(0, 0, 900, 640));
        let (_, _, browse) = lay.rows[6];
        assert_eq!(lay.hit(&again, browse.x + 2, browse.y + 2), Action::Browse(PackEra::Seven));
        again.choose(PackEra::Seven, "/isos/win7-new.iso".into());
        assert_eq!(again.chosen(), vec![(PackEra::Seven, "/isos/win7-new.iso")]);
        assert_eq!(again.primary(), Action::Build);
        let all = Request::new(&ERAS);
        assert!(!all.needed());
        assert_eq!(all.primary(), Action::Continue);
        let layout = layout(&request, Rect::new(0, 0, 900, 640));
        let (_, _, browse) = layout.rows[0];
        assert_eq!(layout.hit(&request, browse.x + 2, browse.y + 2), Action::Browse(PackEra::Win31));
        assert_eq!(layout.hit(&request, layout.primary.x + 2, layout.primary.y + 2), request.primary());
    }
}
