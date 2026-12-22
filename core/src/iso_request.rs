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
use crate::theme::{rgb, Theme};
use crate::window::{self, TitleButton};

/// The selector window's size as it opens, and the smallest the person
/// can drag it to (Athrio, 2026-12-22: "Tinha que ter os botões de
/// janela essenciais para o seletor de ISOs, como fechar, minimizar e
/// maximizar"). It was the one own window with no frame at all -- a
/// full-bleed picture with no caption buttons; now it wears the
/// sizable era frame every program window wears (classic caption in
/// the classic looks, Luna under XP, Aero glass under Vista/7, the
/// host composing those over this classic frame), with Minimize,
/// Maximize/Restore and Close working for real.
pub const DEFAULT_SIZE: (i32, i32) = (908, 672);
pub const MIN_SIZE: (i32, i32) = (760, 700);

/// Where the request's own picture stands inside a window of `size`:
/// below the era caption, inside the sizable frame (no frame at all
/// while maximized, as Windows puts it past the screen's edges).
pub fn content_rect(size: (i32, i32), maximized: bool) -> Rect {
    let frame = window::sizable_border(maximized);
    let top = frame + window::CAPTION_H + 1;
    Rect::new(frame, top, (size.0 - 2 * frame).max(0), (size.1 - top - frame).max(0))
}

/// The caption buttons of a selector window `size` wide, left to
/// right: Minimize, Maximize (Restore while maximized), Close.
pub fn title_buttons(size: (i32, i32), maximized: bool) -> [(TitleButton, Rect); 3] {
    [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close]
        .map(|button| (button, window::sizable_button_rect(size.0, maximized, button)))
}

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
    /// Per era, whether it is ticked to go with (Athrio, 2026-12-21:
    /// "Tinha que ter a opção de ir com todos as ISOs escolhidas ou ir
    /// só com uma quantidade escolhidas, nem que seja só uma"). A ready
    /// era unticked is left out -- its pack is switched off, not
    /// deleted -- and a chosen ISO unticked is not built.
    pub included: Vec<bool>,
    /// The era that applies when the person continues (Athrio,
    /// 2026-12-22: "O seletor de ISOs não está fazendo mudar tudo do
    /// Windows ao clicar em escolher as ISOs, nada" -- the selection
    /// only built/switched packs and never wore the chosen era). The
    /// last ISO picked, the last era ticked, or the row clicked to
    /// activate; painted on its row so several ticked ISOs still name
    /// the one that takes over the desktop.
    pub active: Option<PackEra>,
    /// The keyboard's row.
    pub selected: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Repaint,
    /// Open the file picker for this era.
    Browse(PackEra),
    /// Tick or untick this era.
    Toggle(PackEra),
    /// Make this era the active one: it applies on Continue (and as
    /// soon as its pack finishes building).
    Activate(PackEra),
    /// Build the packs for every chosen ISO.
    Build,
    /// Continue without any ISO at all: every pack switched off, the
    /// reduced mode in every era.
    ContinueReduced,
    /// Continue with the ticked ISOs (one is enough): faithful where
    /// their packs stand, reduced where they do not.
    Continue,
}

impl Request {
    /// A request over the eras, `ready` naming the packs already built.
    pub fn new(ready: &[PackEra]) -> Request {
        Request::with_switched_off(ready, &[])
    }

    /// As `new`, with `off` naming ready packs the person switched off
    /// last time: they stand ready but unticked, so ticking one brings
    /// its pack back without picking the ISO again.
    pub fn with_switched_off(ready: &[PackEra], off: &[PackEra]) -> Request {
        Request {
            eras: ERAS
                .iter()
                .map(|&era| (era, if ready.contains(&era) { EraState::Ready } else { EraState::Missing }))
                .collect(),
            included: ERAS.iter().map(|era| !off.contains(era)).collect(),
            active: None,
            selected: 0,
        }
    }

    /// Ticks or unticks an era. Ticking one makes it the active era
    /// (the last one chosen is the one that applies); unticking the
    /// active era hands active to the last era still ticked with a
    /// pack or an ISO chosen.
    pub fn toggle(&mut self, era: PackEra) {
        if let Some(i) = ERAS.iter().position(|e| *e == era) {
            self.included[i] = !self.included[i];
            if self.included[i] {
                self.active = Some(era);
            } else if self.active == Some(era) {
                self.active = self.fallback_active();
            }
        }
    }

    /// Clicking an era's row: tick it (if it was out) and make it the
    /// active era, the one that applies on Continue.
    pub fn activate(&mut self, era: PackEra) {
        if let Some(i) = ERAS.iter().position(|e| *e == era) {
            self.included[i] = true;
            self.active = Some(era);
            self.selected = i;
        }
    }

    fn usable(&self, era: PackEra) -> bool {
        self.is_included(era)
            && self
                .eras
                .iter()
                .any(|(e, state)| *e == era && matches!(state, EraState::Ready | EraState::Chosen(_)))
    }

    fn fallback_active(&self) -> Option<PackEra> {
        ERAS.iter().rev().copied().find(|era| self.usable(*era))
    }

    /// The era that takes over on Continue / when its pack lands: the
    /// active era while it stands ticked with a pack or ISO chosen,
    /// else the last ticked era that does (so ticking several ready
    /// packs and continuing still changes the desktop, to the newest
    /// era ticked, named on its row).
    pub fn active_era(&self) -> Option<PackEra> {
        match self.active {
            Some(era) if self.usable(era) => Some(era),
            _ => self.fallback_active(),
        }
    }

    /// Whether any ticked ISO is still chosen or building: the active
    /// era applies only once the builds settle.
    pub fn building_any(&self) -> bool {
        self.eras.iter().zip(&self.included).any(|((_, state), included)| {
            *included && matches!(state, EraState::Chosen(_) | EraState::Building)
        })
    }

    /// Whether this era is ticked to go with.
    pub fn is_included(&self, era: PackEra) -> bool {
        ERAS.iter().position(|e| *e == era).is_some_and(|i| self.included[i])
    }

    /// How many ticked eras have a pack ready or an ISO chosen: the
    /// number the primary button names.
    pub fn selected_count(&self) -> usize {
        self.eras
            .iter()
            .zip(&self.included)
            .filter(|((_, state), included)| {
                **included && matches!(state, EraState::Ready | EraState::Chosen(_))
            })
            .count()
    }

    /// The ticked eras whose pack stands ready.
    pub fn included_ready(&self) -> Vec<PackEra> {
        self.eras
            .iter()
            .zip(&self.included)
            .filter(|((_, state), included)| **included && *state == EraState::Ready)
            .map(|((era, _), _)| *era)
            .collect()
    }

    /// The unticked eras whose pack stands ready: continuing switches
    /// these off (the pack stays on disk, unused).
    pub fn excluded_ready(&self) -> Vec<PackEra> {
        self.eras
            .iter()
            .zip(&self.included)
            .filter(|((_, state), included)| !**included && *state == EraState::Ready)
            .map(|((era, _), _)| *era)
            .collect()
    }

    /// Whether the request needs to stand at all: some era has no pack.
    pub fn needed(&self) -> bool {
        self.eras.iter().any(|(_, state)| *state != EraState::Ready)
    }

    pub fn choose(&mut self, era: PackEra, path: String) {
        if let Some((_, state)) = self.eras.iter_mut().find(|(e, _)| *e == era) {
            *state = EraState::Chosen(path);
        }
        // Picking an ISO is choosing to go with it -- and to wear it:
        // the last ISO picked is the active era.
        if let Some(i) = ERAS.iter().position(|e| *e == era) {
            self.included[i] = true;
            self.active = Some(era);
            self.selected = i;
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

    /// The ticked eras with an ISO chosen and waiting to build.
    pub fn chosen(&self) -> Vec<(PackEra, &str)> {
        self.eras
            .iter()
            .zip(&self.included)
            .filter_map(|((era, state), included)| match (included, state) {
                (true, EraState::Chosen(path)) => Some((*era, path.as_str())),
                _ => None,
            })
            .collect()
    }

    /// The primary button's meaning: build the ticked ISOs chosen;
    /// else continue with the ticked packs that stand (even one);
    /// with none ticked it is the without-any road, said plainly.
    pub fn primary(&self) -> Action {
        if !self.chosen().is_empty() {
            Action::Build
        } else if self.selected_count() > 0 {
            Action::Continue
        } else {
            Action::ContinueReduced
        }
    }

    /// The primary button's words, EN + PT, naming how many ISOs go
    /// with the person (Athrio, 2026-12-21: all of them or only a
    /// chosen quantity, even just one -- never a bare "continue
    /// without ISOs" while packs stand ready).
    pub fn primary_label(&self) -> String {
        let n = self.selected_count();
        match self.primary() {
            Action::Build => format!("Build {n} selected ISO(s) / Montar {n} ISO(s) selecionada(s)"),
            Action::Continue => {
                format!("Continue with {n} selected ISO(s) / Continuar com {n} ISO(s) selecionada(s)")
            }
            _ => "Continue without any ISO / Continuar sem nenhuma ISO".to_string(),
        }
    }

    /// The separate button beside it: no ISO at all, every era reduced.
    pub fn without_any_label() -> &'static str {
        "Without any ISO / Sem nenhuma ISO"
    }
}

/// Where everything stands in the request's picture (`window` is the
/// picture's own rectangle inside the era frame): one row per era
/// with its tick box and Browse button, the primary button (continue
/// with the ticked ISOs) and, beside it, the without-any-ISO button.
/// The picture follows the window's size (maximized, dragged smaller
/// or bigger): the explanation stays at the top, the buttons at the
/// bottom, and the era rows take the height between, growing taller
/// in a taller window instead of leaving a hole.
pub struct Layout {
    pub window: Rect,
    pub rows: Vec<(PackEra, Rect, Rect, Rect)>, // era, row, browse button, tick box
    pub primary: Rect,
    pub without_any: Rect,
}

pub fn layout(request: &Request, window: Rect) -> Layout {
    let primary = Rect::new(window.x + 40, window.bottom() - 64, (window.w - 80 - 296).max(120), 40);
    let without_any = Rect::new(primary.right() + 8, primary.y, 288, 40);
    let top = window.y + 292;
    let room = (primary.y - 12 - top).max(7 * 39 - 5);
    let row_h = ((room + 5) / 7 - 5).clamp(34, 72);
    let rows = request
        .eras
        .iter()
        .enumerate()
        .map(|(i, (era, _))| {
            let row = Rect::new(window.x + 40, top + i as i32 * (row_h + 5), window.w - 80, row_h);
            let browse = Rect::new(row.right() - 118, row.y + (row_h - 26) / 2, 110, 26);
            let tick = Rect::new(row.x + 10, row.y + (row_h - 18) / 2, 18, 18);
            (*era, row, browse, tick)
        })
        .collect();
    Layout { window, rows, primary, without_any }
}

impl Layout {
    pub fn hit(&self, request: &Request, x: i32, y: i32) -> Action {
        if self.primary.contains(x, y) {
            return request.primary();
        }
        if self.without_any.contains(x, y) {
            return Action::ContinueReduced;
        }
        for (era, row, browse, tick) in &self.rows {
            if tick.contains(x, y) {
                return Action::Toggle(*era);
            }
            if browse.contains(x, y) {
                return Action::Browse(*era);
            }
            if row.contains(x, y) {
                return Action::Activate(*era);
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
    let whole = layout.window;
    for y in whole.y..whole.bottom() {
        let share = ((y - whole.y) * 255 / whole.h.max(1)) as u32;
        let mix = |a: i32, b: i32| (a + (b - a) * share as i32 / 255) as u32;
        fb.hline(whole.x, y, whole.w, rgb((mix(0x1D, 0x0E) << 16) | (mix(0x5A, 0x2E) << 8) | mix(0x7A, 0x4A)));
    }
    let title = crate::text::segoe(22, true);
    title.draw(fb, whole.x + 41, whole.y + 29, "Bring your Windows ISOs", rgb(0x0A2438));
    title.draw(fb, whole.x + 40, whole.y + 28, "Bring your Windows ISOs", rgb(0xFFFFFF));
    // Explicit, EN + PT (Athrio, 2026-12-21): the best editions are
    // the tested ones, and perfect fidelity asks for them.
    let lines = [
        "Bevel Frutivia is faithful to each era with the icons, sounds, wallpapers,",
        "logon screens and window dress from your own Windows ISO, read only, built",
        "on this computer, nothing sent anywhere. Without an ISO an era runs reduced.",
        "For perfect fidelity use the best editions, the tested ones named in each row:",
        "3.11 for Workgroups, 95 OSR 2.5, 98 SE, 2000 Pro SP4, XP Pro SP3, Vista",
        "Ultimate SP2 x64, 7 Ultimate SP1 x64. Other editions may build only partial.",
        "Para fidelidade perfeita, use as melhores edições, as testadas acima; outras",
        "edições podem montar só um pacote parcial.",
        "Tick only the ISOs you want to go with -- all of them, or just one.",
        "Marque só as ISOs que quiser levar -- todas, ou nem que seja uma só.",
        "The ACTIVE era (click its row) takes over at once on Continue: bar, desktop,",
        "wallpaper, windows, sounds and Aero, all from its ISO. / A era ATIVA (clique",
        "na linha dela) assume na hora ao continuar: barra, desktop, papel e Aero.",
    ];
    for (i, line) in lines.iter().enumerate() {
        fonts.regular.draw(fb, whole.x + 40, whole.y + 66 + i as i32 * (fonts.regular.height + 3), line, rgb(0xD8E6F2));
    }
    for (i, (era, row, browse, tick)) in layout.rows.iter().enumerate() {
        let state = &request.eras[i].1;
        let ready = *state == EraState::Ready;
        let included = request.included[i];
        let is_active = request.active_era() == Some(*era);
        fb.fill(*row, if ready && included { rgb(0x1E4A3A) } else { rgb(0x14324A) });
        fb.frame(*row, if is_active { rgb(0xFFD75E) } else { rgb(0x7FB2D9) }, if is_active { rgb(0xFFD75E) } else { rgb(0x7FB2D9) });
        // The tick box: go with this era's ISO, or leave it out.
        fb.fill(*tick, rgb(0xFFFFFF));
        fb.frame(*tick, rgb(0x7FB2D9), rgb(0x7FB2D9));
        if included {
            for d in 0..5 {
                fb.hline(tick.x + 3 + d, tick.y + 9 + d / 2, 2, rgb(0x1E6A3A));
                fb.hline(tick.x + 7 + d, tick.y + 11 - d, 2, rgb(0x1E6A3A));
            }
        }
        let ink = if included { rgb(0xFFFFFF) } else { rgb(0x8AA4B8) };
        let text_y = row.y + ((row.h - (fonts.bold.height + 1 + fonts.regular.height)) / 2).max(4);
        fonts.bold.draw(fb, row.x + 40, text_y, era_title(*era), ink);
        if is_active {
            let mark = "ACTIVE / ATIVA";
            let x = browse.x - 10 - fonts.bold.measure(mark);
            fonts.bold.draw(fb, x, text_y, mark, rgb(0xFFD75E));
        }
        let words = fonts.regular.elide(&state_words(state), row.w - 176);
        fonts.regular.draw(fb, row.x + 40, text_y + fonts.bold.height + 1, &words, rgb(0xB9D2E8));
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
    let x = primary.x + (primary.w - fonts.bold.measure(&label)) / 2;
    fonts.bold.draw(fb, x, primary.y + (primary.h - fonts.bold.height) / 2, &label, rgb(0xFFFFFF));
    let without = layout.without_any;
    fb.fill(without, rgb(0x1B4258));
    fb.frame(without, rgb(0x7FB2D9), rgb(0x7FB2D9));
    let label = Request::without_any_label();
    let x = without.x + (without.w - fonts.bold.measure(label)) / 2;
    fonts.bold.draw(fb, x, without.y + (without.h - fonts.bold.height) / 2, label, rgb(0xD8E6F2));
}

/// The whole selector window: the sizable era frame (caption with
/// Minimize, Maximize/Restore and Close, `title_buttons`) round the
/// request's picture. Under XP's Luna and Vista/7's Aero the host
/// composes that era's frame over this classic one, buttons and
/// all, as it does for every program window; in the classic looks
/// this caption is the era's own. `pressed` is the caption button
/// held down, `active` whether the window is in front.
#[allow(clippy::too_many_arguments)]
pub fn paint_window(
    fb: &mut Framebuffer,
    theme: &Theme,
    fonts: &Fonts,
    request: &Request,
    layout: &Layout,
    active: bool,
    pressed: Option<TitleButton>,
    maximized: bool,
) {
    let icon = crate::bevel_icon::icon(16);
    window::paint_sizable_frame(
        fb,
        theme,
        fonts,
        theme.era,
        "Bring your Windows ISOs",
        &icon,
        active,
        pressed,
        maximized,
    );
    paint(fb, fonts, request, layout);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_flow() {
        let mut request = Request::new(&[PackEra::Xp]);
        assert!(request.needed());
        // One pack ready and ticked is enough to continue with it --
        // never a bare "continue without ISOs" while it stands.
        assert_eq!(request.primary(), Action::Continue);
        assert_eq!(request.selected_count(), 1);
        assert!(request.primary_label().contains("Continue with 1 selected"));
        request.choose(PackEra::Seven, "/isos/win7.iso".into());
        assert_eq!(request.primary(), Action::Build);
        assert_eq!(request.chosen(), vec![(PackEra::Seven, "/isos/win7.iso")]);
        request.building(PackEra::Seven);
        request.built(PackEra::Seven, Ok(()));
        assert_eq!(request.primary(), Action::Continue, "go with the two that stand");
        assert_eq!(request.selected_count(), 2);
        // Unticking down to one, then to none.
        request.toggle(PackEra::Xp);
        assert_eq!(request.selected_count(), 1);
        assert_eq!(request.excluded_ready(), vec![PackEra::Xp]);
        assert_eq!(request.primary(), Action::Continue);
        request.toggle(PackEra::Seven);
        assert_eq!(request.selected_count(), 0);
        assert_eq!(request.primary(), Action::ContinueReduced);
        request.toggle(PackEra::Seven);
        assert_eq!(request.primary(), Action::Continue);
        // A ready era can be given another ISO at any time: its button stands and
        // choosing again rebuilds only that era.
        let mut again = Request::new(&ERAS);
        let lay = layout(&again, Rect::new(0, 0, 900, 640));
        let (_, _, browse, tick) = lay.rows[6];
        assert_eq!(lay.hit(&again, browse.x + 2, browse.y + 2), Action::Browse(PackEra::Seven));
        assert_eq!(lay.hit(&again, tick.x + 2, tick.y + 2), Action::Toggle(PackEra::Seven));
        assert_eq!(
            lay.hit(&again, lay.without_any.x + 2, lay.without_any.y + 2),
            Action::ContinueReduced
        );
        again.choose(PackEra::Seven, "/isos/win7-new.iso".into());
        assert_eq!(again.chosen(), vec![(PackEra::Seven, "/isos/win7-new.iso")]);
        assert_eq!(again.primary(), Action::Build);
        let all = Request::new(&ERAS);
        assert!(!all.needed());
        assert_eq!(all.primary(), Action::Continue);
        let lay0 = layout(&request, Rect::new(0, 0, 900, 640));
        let (_, _, browse, _) = lay0.rows[0];
        assert_eq!(lay0.hit(&request, browse.x + 2, browse.y + 2), Action::Browse(PackEra::Win31));
        assert_eq!(lay0.hit(&request, lay0.primary.x + 2, lay0.primary.y + 2), request.primary());
        // A pack switched off last time stands ready but unticked.
        let off = Request::with_switched_off(&ERAS, &[PackEra::Win95]);
        assert_eq!(off.selected_count(), 6);
        assert_eq!(off.excluded_ready(), vec![PackEra::Win95]);
        // The active era (Athrio, 2026-12-22: choosing ISOs changed
        // nothing): the last ISO picked applies, ticking hands it
        // over, clicking a row activates, unticking the active era
        // falls back to the last ticked era that stands.
        let mut wear = Request::new(&ERAS);
        assert_eq!(wear.active_era(), Some(PackEra::Seven), "all ticked: newest applies, named on its row");
        wear.choose(PackEra::Vista, "/isos/vista.iso".into());
        assert_eq!(wear.active_era(), Some(PackEra::Vista), "last ISO picked is active");
        wear.choose(PackEra::Xp, "/isos/xp.iso".into());
        assert_eq!(wear.active_era(), Some(PackEra::Xp));
        wear.activate(PackEra::Win98);
        assert_eq!(wear.active_era(), Some(PackEra::Win98), "row click activates");
        let lay = layout(&wear, Rect::new(0, 0, 900, 640));
        let (_, row, _, _) = lay.rows[4];
        assert_eq!(lay.hit(&wear, row.x + 60, row.y + 2), Action::Activate(PackEra::Xp));
        wear.toggle(PackEra::Win98);
        assert_eq!(wear.active_era(), Some(PackEra::Seven), "unticked active falls back");
        wear.toggle(PackEra::Win95);
        wear.toggle(PackEra::Win95);
        assert_eq!(wear.active_era(), Some(PackEra::Win95), "last ticked applies");
        // One ticked ISO alone is the active era.
        let mut one = Request::with_switched_off(&ERAS, &ERAS[..6]);
        assert_eq!(one.active_era(), Some(PackEra::Seven));
        one.activate(PackEra::Win31);
        assert_eq!(one.active_era(), Some(PackEra::Win31));
        assert!(one.is_included(PackEra::Win31), "activating ticks it back on");
        // Every pack era wears its own look, and back.
        for era in ERAS {
            let (look_era, style) = era.look();
            assert_eq!(PackEra::of(look_era, style), era);
        }
        // An unticked chosen ISO is not built.
        let mut pick = Request::new(&[]);
        pick.choose(PackEra::Win95, "/isos/win95.iso".into());
        pick.toggle(PackEra::Win95);
        assert!(pick.chosen().is_empty());
        assert_eq!(pick.primary(), Action::ContinueReduced);
    }
    #[test]
    fn window_buttons_and_layout_follow_the_window_size() {
        // Athrio, 2026-12-22: the selector had no essential window
        // buttons. Minimize, Maximize/Restore and Close stand in the
        // caption at every size, and the rows/buttons stay inside
        // the picture from the minimum size to a maximized window.
        let request = Request::new(&ERAS);
        for (size, maximized) in [(DEFAULT_SIZE, false), (MIN_SIZE, false), ((1920, 1040), true), ((1280, 800), false)] {
            let buttons = title_buttons(size, maximized);
            assert_eq!(
                buttons.map(|(b, _)| b),
                [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close]
            );
            for (_, r) in buttons {
                assert!(r.x >= 0 && r.right() <= size.0 && r.y >= 0 && r.bottom() <= size.1, "{r:?} in {size:?}");
            }
            assert!(buttons[0].1.right() <= buttons[1].1.x && buttons[1].1.right() <= buttons[2].1.x);
            let content = content_rect(size, maximized);
            let lay = layout(&request, content);
            assert_eq!(lay.rows.len(), 7);
            for (_, row, browse, tick) in &lay.rows {
                for r in [row, browse, tick] {
                    assert!(r.x >= content.x && r.right() <= content.right(), "{r:?}");
                    assert!(r.y >= content.y && r.bottom() <= lay.primary.y, "{r:?} above the buttons");
                }
            }
            assert!(lay.primary.right() < lay.without_any.x);
            assert!(lay.without_any.right() <= content.right() - 40 + 1);
            assert!(lay.primary.bottom() <= content.bottom());
        }
        // A taller window gives taller rows, not a hole.
        let small = layout(&request, content_rect(MIN_SIZE, false));
        let tall = layout(&request, content_rect((1280, 1000), false));
        assert!(tall.rows[0].1.h > small.rows[0].1.h);
        // The default picture is the size the request always had.
        let content = content_rect(DEFAULT_SIZE, false);
        assert_eq!((content.w, content.h), (900, 645));
    }
}
