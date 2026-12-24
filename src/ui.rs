mod actions;
mod analytics;
mod manage;
mod performance;
mod release;
#[cfg(feature = "screenshots")]
mod screenshots;
mod table;

use crate::{
    language::{Localization, Problem, Text},
    model::{History, Instance, View},
    monitor::{Monitor, Snapshot},
    windows,
};
use eframe::egui::{self, *};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

const FRAME: Color32 = Color32::from_rgb(25, 29, 36);
const SURFACE: Color32 = Color32::from_rgb(19, 23, 29);
const HOVER: Color32 = Color32::from_rgb(35, 42, 51);
const DIVIDER: Color32 = Color32::from_rgb(49, 56, 66);
const TEXT: Color32 = Color32::from_rgb(243, 245, 248);
const SUB: Color32 = Color32::from_rgb(187, 197, 208);
const FAINT: Color32 = Color32::from_rgb(136, 144, 155);
const ACCENT: Color32 = Color32::from_rgb(116, 236, 190);
const SELECTED: Color32 = Color32::from_rgb(35, 63, 59);
const METRICS: [Color32; 4] = [
    ACCENT,
    Color32::from_rgb(204, 151, 247),
    Color32::from_rgb(254, 182, 117),
    Color32::from_rgb(111, 188, 255),
];
const SCROLL_SPACE: f32 = 20.;
const RESIZE_EDGE: f32 = 4.;
const TITLE_H: f32 = 47.;
const NAV_H: f32 = 46.;
const TOOLS_H: f32 = 60.;
const FOOTER_H: f32 = 37.;
const LEFT: Align2 = Align2::LEFT_CENTER;
const RIGHT: Align2 = Align2::RIGHT_CENTER;
const CENTER: Align2 = Align2::CENTER_CENTER;
const RATES: [u64; 4] = [500, 1000, 4000, 0];

pub fn app_icon() -> IconData {
    IconData {
        rgba: crate::icon::pixels(32),
        width: 32,
        height: 32,
    }
}

fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let root = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()))
        .join("Fonts");
    for (name, file) in [
        ("Segoe", "segoeui.ttf"),
        ("Bold", "seguisb.ttf"),
        ("Symbols", "SegoeIcons.ttf"),
    ] {
        let family = if name == "Segoe" {
            FontFamily::Proportional
        } else {
            FontFamily::Name(name.into())
        };
        let mut fallback = fonts.families[&FontFamily::Proportional].clone();
        if let Ok(data) =
            std::fs::read(root.join(file)).or_else(|_| std::fs::read(root.join("segmdl2.ttf")))
        {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(data).into());
            fallback.insert(0, name.into());
        }
        fonts.families.insert(family, fallback);
    }
    ctx.set_fonts(fonts);
    ctx.style_mut(|s| {
        s.visuals = Visuals::dark();
        s.visuals.override_text_color = Some(TEXT);
        s.visuals.selection.bg_fill = SELECTED;
        s.visuals.panel_fill = FRAME;
        s.visuals.window_fill = FRAME;
        s.visuals.widgets.active.bg_fill = SELECTED;
        s.spacing.scroll = egui::style::ScrollStyle {
            floating_width: 10.,
            bar_width: 18.,
            floating_allocated_width: SCROLL_SPACE,
            handle_min_length: 34.,
            foreground_color: true,
            dormant_handle_opacity: 0.65,
            active_handle_opacity: 0.8,
            interact_handle_opacity: 1.,
            ..egui::style::ScrollStyle::thin()
        };
        s.spacing.item_spacing = Vec2::ZERO;
        s.interaction.tooltip_delay = 0.45;
    });
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn fill(ui: &Ui, r: Rect, radius: u8, color: Color32) {
    ui.painter().rect_filled(r, radius, color);
}
fn label(ui: &Ui, at: Pos2, align: Align2, text: impl ToString, size: f32, color: Color32) {
    ui.painter()
        .text(at, align, text, FontId::proportional(size), color);
}
fn bold(ui: &Ui, at: Pos2, text: &str, size: f32) {
    strong(ui, at, LEFT, text, size, TEXT);
}
fn strong(ui: &Ui, at: Pos2, align: Align2, text: &str, size: f32, color: Color32) {
    ui.painter().text(
        at,
        align,
        text,
        FontId::new(size, FontFamily::Name("Bold".into())),
        color,
    );
}
fn stroke_box(ui: &Ui, r: Rect, color: Color32) {
    ui.painter()
        .rect_stroke(r, 5, Stroke::new(1_f32, color), StrokeKind::Inside);
}
fn glyph(ui: &Ui, at: Pos2, code: char, size: f32, color: Color32) {
    ui.painter().text(
        at,
        CENTER,
        code,
        FontId::new(size, FontFamily::Name("Symbols".into())),
        color,
    );
}
fn button(ui: &Ui, id: impl std::hash::Hash, r: Rect) -> Response {
    let response = ui.interact(r, Id::new(id), Sense::click());
    if response.hovered() {
        fill(ui, r, 4, HOVER);
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(r, 3, Stroke::new(1_f32, ACCENT), StrokeKind::Inside);
    }
    response
}

enum Job {
    Read,
    End(Vec<Instance>),
    Change(crate::control::Change),
}

struct Sample {
    snapshot: Snapshot,
    action_result: Option<Result<(), Problem>>,
}

pub struct App {
    locale: Localization,
    view: View,
    data: Snapshot,
    history: History,
    on_top: bool,
    rate: usize,
    update: release::Check,
    log: analytics::Panel,
    resource: usize,
    more: bool,
    management: manage::Management,
    selection: Option<actions::Target>,
    process_menu: Option<Pos2>,
    confirmation: Option<actions::Target>,
    error: Option<Problem>,
    icons: HashMap<PathBuf, Option<TextureHandle>>,
    logo: TextureHandle,
    request: mpsc::SyncSender<Job>,
    receiver: mpsc::Receiver<Sample>,
    ending: bool,
    last: Instant,
    pending: bool,
    #[cfg(feature = "screenshots")]
    shots: screenshots::Shots,
}

impl App {
    pub fn new(ctx: &Context, locale: Localization) -> Self {
        setup(ctx);
        let icon = app_icon();
        let logo = ctx.load_texture(
            "Dispatcher",
            ColorImage::from_rgba_unmultiplied([32, 32], &icon.rgba),
            TextureOptions::LINEAR,
        );
        // One sample can already be queued when the user confirms an action.
        let (request, work) = mpsc::sync_channel(2);
        let (send, receiver) = mpsc::channel();
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let mut monitor = Monitor::default();
            while let Ok(job) = work.recv() {
                let action_result = match job {
                    Job::Read => None,
                    Job::End(targets) => Some(windows::terminate(&targets)),
                    Job::Change(change) => Some(change.execute()),
                };
                if send
                    .send(Sample {
                        snapshot: monitor.read(),
                        action_result,
                    })
                    .is_err()
                {
                    break;
                }
                wake.request_repaint();
            }
        });
        let mut app = Self {
            locale,
            view: View::default(),
            data: Snapshot::default(),
            history: History::default(),
            on_top: false,
            rate: 1,
            update: Default::default(),
            log: Default::default(),
            resource: 0,
            more: false,
            management: Default::default(),
            selection: None,
            process_menu: None,
            confirmation: None,
            error: None,
            icons: HashMap::new(),
            logo,
            request,
            receiver,
            ending: false,
            last: Instant::now(),
            pending: false,
            #[cfg(feature = "screenshots")]
            shots: Default::default(),
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        if !self.pending {
            self.pending = self.request.try_send(Job::Read).is_ok();
            self.last = Instant::now();
        }
    }

    fn apply_sample(&mut self, sample: Sample) {
        let Sample {
            snapshot: mut next,
            action_result,
        } = sample;
        // The monitor starts a new measurement interval on every read, including
        // the one that might still be in flight when termination is confirmed.
        self.history
            .record(&mut next.processes, next.seconds, next.metrics);
        if (self.ending || self.management.busy) && action_result.is_none() {
            // Keep the table unchanged until the post-action sample arrives.
            return;
        }
        if let Some(result) = action_result {
            self.ending = false;
            self.management.busy = false;
            self.error = result.err();
            if self.error.is_none() {
                self.management.submitted = None;
            }
        }
        if let Some(p) = next.processes.iter().find(|p| p.pid == std::process::id())
            && !p.path.as_os_str().is_empty()
        {
            self.icons.insert(p.path.clone(), Some(self.logo.clone()));
        }
        self.log.remember_names(&next);
        self.data = next;
        self.pending = false;
    }

    fn poll(&mut self, ctx: &Context) {
        self.update.poll();
        if let Some(error) = self.log.poll(ctx, self.view.current) {
            self.error = Some(error);
        }
        while let Ok(sample) = self.receiver.try_recv() {
            self.apply_sample(sample);
        }
        let interval = Duration::from_millis(RATES[self.rate]);
        if !interval.is_zero() && !self.pending {
            if self.last.elapsed() >= interval {
                self.refresh();
            } else {
                ctx.request_repaint_after(interval.saturating_sub(self.last.elapsed()));
            }
        }
        if ctx.input(|i| i.key_pressed(Key::F5)) {
            self.log.refresh();
            self.refresh();
        }
    }
    fn title(&mut self, ui: &mut Ui, w: f32) {
        let t = self.locale.text();
        let maxed = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        let drag = ui.interact(
            rect(5., 4., w - 145., TITLE_H - 4.),
            Id::new("title"),
            Sense::click_and_drag(),
        );
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Maximized(!maxed));
        }
        ui.painter().image(
            self.logo.id(),
            rect(19., 11., 24., 24.),
            rect(0., 0., 1., 1.),
            Color32::WHITE,
        );
        bold(ui, pos2(56., 22.), "Dispatcher", 19.);
        for (i, (icon, cmd, hint)) in [
            (
                '\u{e921}',
                ViewportCommand::Minimized(true),
                t.minimize.as_str(),
            ),
            (
                if maxed { '\u{e923}' } else { '\u{e922}' },
                ViewportCommand::Maximized(!maxed),
                if maxed {
                    t.restore.as_str()
                } else {
                    t.maximize.as_str()
                },
            ),
            ('\u{e8bb}', ViewportCommand::Close, t.close.as_str()),
        ]
        .into_iter()
        .enumerate()
        {
            let area = rect(w - 46. * (3 - i) as f32, 0., 46., 34.);
            let action = button(ui, ("caption", i), area);
            if action.hovered() && i == 2 {
                fill(ui, area, 0, Color32::from_rgb(195, 43, 28));
            }
            glyph(
                ui,
                area.center(),
                icon,
                10.,
                if action.hovered() { TEXT } else { SUB },
            );
            if action.on_hover_text(hint).clicked() {
                ui.ctx().send_viewport_cmd(cmd);
            }
        }
        if matches!(self.view.current, 1 | 6 | 7) {
            return;
        }
        let search = rect(w / 2. - 202., 7., 404., 32.);
        fill(ui, search, 6, Color32::from_rgb(34, 39, 47));
        stroke_box(ui, search, Color32::from_rgb(67, 74, 85));
        glyph(
            ui,
            search.left_center() + vec2(19., 0.),
            '\u{e721}',
            14.,
            SUB,
        );
        let input = TextEdit::singleline(&mut self.view.query)
            .font(FontId::proportional(14.))
            .frame(false)
            .margin(Vec2::ZERO)
            .hint_text(
                RichText::new(match self.view.current {
                    0 | 4 => t.search_process.as_str(),
                    5 => t.search_service.as_str(),
                    _ => t.search_app.as_str(),
                })
                .color(Color32::from_gray(212)),
            )
            .desired_width(search.width() - 74.);
        let resp = ui.place(
            rect(
                search.left() + 39.,
                search.top() + 6.,
                search.width() - 74.,
                20.,
            ),
            input,
        );
        if resp.changed() {
            self.view.query_changed();
        }
        let overlay = self.management.confirm.is_some()
            || self.management.menu.is_some()
            || self.confirmation.is_some()
            || self.process_menu.is_some()
            || self.error.is_some();
        if !overlay && ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::F)) {
            resp.request_focus();
        }
        if resp.has_focus() {
            stroke_box(ui, search, ACCENT);
        }
        let clear = search.right_center() - vec2(16., 0.);
        if !self.view.query.is_empty() {
            let resp = button(ui, "clear", Rect::from_center_size(clear, Vec2::splat(28.)));
            glyph(ui, clear, '\u{e711}', 11., SUB);
            if resp.clicked() || (!overlay && ui.input(|i| i.key_pressed(Key::Escape))) {
                self.view.query.clear();
                self.view.query_changed();
            }
        }
    }

    fn tabs(&mut self, ui: &Ui, w: f32) {
        let bar = rect(0., TITLE_H, w, NAV_H);
        fill(ui, bar, 0, FRAME);
        fill(ui, rect(0., bar.top(), w, 1.), 0, DIVIDER);
        fill(ui, rect(0., bar.bottom() - 1., w, 1.), 0, DIVIDER);
        let size = if w < 925. {
            13.
        } else if w < 1130. {
            14.
        } else {
            16.
        };
        let t = self.locale.text();
        let mut pages = t.tabs.each_ref().to_vec();
        if w < 1130. {
            pages[3] = &t.short_login;
        }
        pages.push(&t.analytics);
        let count = pages.len() as f32;
        let widths: Vec<_> = pages
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let font = FontId::new(size, FontFamily::Name("Bold".into()));
                ui.painter()
                    .layout_no_wrap(name.to_string(), font, TEXT)
                    .size()
                    .x
                    + if i == 6 { 27. } else { 0. }
            })
            .collect();
        let margin = if w < 1000. { 8. } else { 18. };
        let available = w - margin * 2. - 18.;
        let room = available - widths.iter().sum::<f32>();
        let padding = (room / count).clamp(8., 60.);
        let mut x = margin;
        for i in [0, 1, 2, 3, 4, 5, 7, 6] {
            let name = pages[i];
            let width = if room < count * padding {
                available / count
            } else {
                widths[i] + padding
            };
            if i == 6 {
                x = w - margin - width;
                fill(
                    ui,
                    rect(x - 9., bar.center().y - 12., 1., 24.),
                    0,
                    Color32::from_rgb(75, 84, 93),
                );
            }
            let r = rect(x, bar.top() + 7., width, 32.);
            let action = button(ui, ("nav", i), r);
            let active = self.view.current == i;
            if active {
                fill(
                    ui,
                    r,
                    6,
                    if action.hovered() {
                        Color32::from_rgb(146, 249, 210)
                    } else {
                        ACCENT
                    },
                );
                if action.has_focus() {
                    stroke_box(ui, r.expand(2.), TEXT);
                }
            }
            let color = if active { SURFACE } else { TEXT };
            if i == 6 {
                glyph(
                    ui,
                    r.left_center() + vec2(padding / 2. + 9., 0.),
                    '\u{e713}',
                    17.,
                    color,
                );
            }
            let pos = r.center() + vec2(if i == 6 { 13. } else { 0. }, -1.);
            if widths[i] + padding > width {
                let mut area = r.shrink2(vec2(padding / 2., 0.));
                if i == 6 {
                    area.min.x += 27.;
                }
                table::cell_text(ui, area, name, false, color);
                action.clone().on_hover_text(name);
            } else if active {
                strong(ui, pos, CENTER, name, size, color);
            } else {
                label(ui, pos, CENTER, name, size, color);
            }
            if action.clicked() && !active {
                self.view.open(i);
                self.more = false;
                ui.ctx().request_repaint();
            }
            x += width;
        }
    }

    fn toolbar(&mut self, ui: &Ui, w: f32) {
        let top = TITLE_H + NAV_H;
        let y = top + TOOLS_H / 2.;
        let compact = w < 1000.;
        let margin = if compact { 10. } else { 18. };
        let size = if compact { 13. } else { 14. };
        let launch = button(
            ui,
            "launch",
            rect(margin, y - 17., if compact { 128. } else { 146. }, 34.),
        );
        stroke_box(ui, launch.rect, ACCENT);
        glyph(
            ui,
            launch.rect.left_center() + vec2(18., 0.),
            '\u{e710}',
            14.,
            ACCENT,
        );
        label(
            ui,
            launch.rect.left_center() + vec2(35., -1.),
            LEFT,
            &self.locale.text().new_task,
            size,
            TEXT,
        );
        if matches!(self.view.current, 0 | 3 | 4 | 5) {
            let end = rect(
                launch.rect.right() + 12.,
                y - 17.,
                if compact { 158. } else { 179. },
                34.,
            );
            if matches!(self.view.current, 3 | 5) {
                self.manage_button(ui, end, size);
            } else {
                self.end_button(ui, end, size);
            }
        }
        let start = (w * 0.32).max(if compact { 326. } else { 373. });
        let width = (w - start) / 4.;
        for (i, name) in self.locale.text().metrics.iter().enumerate() {
            let x = start + width * i as f32;
            fill(ui, rect(x, top + 9., 1., TOOLS_H - 18.), 0, DIVIDER);
            let span = if compact { 10. } else { 15. };
            let value = self.metric(i);
            let heading = format!("{name}  {value}");
            let font_size = if width < 160. { 13. } else { 15. };
            let length = ui
                .painter()
                .layout_no_wrap(
                    heading.clone(),
                    FontId::new(font_size, FontFamily::Name("Bold".into())),
                    TEXT,
                )
                .size()
                .x;
            let wrap = length > width - 2. * span;
            if wrap {
                strong(ui, pos2(x + span, y - 12.), LEFT, name, font_size, TEXT);
                label(ui, pos2(x + span, y + 10.), LEFT, &value, 12., METRICS[i]);
            } else {
                strong(ui, pos2(x + span, y - 10.), LEFT, &heading, font_size, TEXT);
                let graph = rect(x + span, y + 2., width - span * 2., 20.);
                performance::spark(ui, graph, i, &self.history);
            }
        }
        fill(ui, rect(0., top + TOOLS_H - 1., w, 1.), 0, DIVIDER);
        if launch.clicked()
            && let Some(file) = windows::choose_program(self.locale.text())
        {
            match std::process::Command::new(file).spawn() {
                Ok(_) => self.refresh(),
                Err(e) => self.error = Some(Problem::Launch(e.raw_os_error())),
            }
        }
    }
    fn footer(&mut self, ui: &Ui, w: f32, h: f32) {
        let y = h - FOOTER_H / 2.;
        fill(ui, rect(0., h - FOOTER_H, w, FOOTER_H), 0, FRAME);
        fill(ui, rect(0., h - FOOTER_H, w, 1.), 0, DIVIDER);
        let t = self.locale.text();
        let status = if self.view.current == 7 {
            &t.history_refresh
        } else {
            &t.refresh_status[self.rate]
        };
        let menu = button(ui, "more", rect(8., y - 14., 244., 28.));
        ui.painter().circle_filled(
            pos2(23., y),
            4.,
            if self.view.current != 7 && self.rate == 3 {
                METRICS[2]
            } else {
                ACCENT
            },
        );
        label(ui, pos2(38., y - 1.), LEFT, status, 13., SUB);
        glyph(ui, pos2(237., y), '\u{e70e}', 10., SUB);
        if menu.on_hover_text(t.refresh_hint.as_str()).clicked() {
            self.more = !self.more;
        }
        if self.view.current == 0 {
            let toggle = button(ui, "windows-only", rect(w - 184., y - 14., 172., 28.));
            if toggle.clicked() {
                self.view.toggle_windows();
            }
            let check = rect(w - 171., y - 7., 14., 14.);
            if self.view.windows_only {
                fill(ui, check, 3, ACCENT);
                glyph(ui, check.center(), '\u{e73e}', 10., SURFACE);
            } else {
                stroke_box(ui, check, FAINT);
            }
            label(
                ui,
                pos2(w - 148., y - 1.),
                LEFT,
                &t.only_windows,
                13.,
                if self.view.windows_only { ACCENT } else { TEXT },
            );
        }
    }
}
fn edges(ctx: &Context, r: Rect) {
    use egui::ResizeDirection::*;
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let Some(p) = ctx.pointer_hover_pos() else {
        return;
    };
    let x = if p.x < RESIZE_EDGE {
        -1
    } else if p.x > r.right() - RESIZE_EDGE {
        1
    } else {
        0
    };
    let y = if p.y < RESIZE_EDGE {
        -1
    } else if p.y > r.bottom() - RESIZE_EDGE {
        1
    } else {
        0
    };
    let (dir, cursor) = match (x, y) {
        (-1, -1) => (NorthWest, CursorIcon::ResizeNwSe),
        (1, 1) => (SouthEast, CursorIcon::ResizeNwSe),
        (1, -1) => (NorthEast, CursorIcon::ResizeNeSw),
        (-1, 1) => (SouthWest, CursorIcon::ResizeNeSw),
        (-1, 0) => (West, CursorIcon::ResizeHorizontal),
        (1, 0) => (East, CursorIcon::ResizeHorizontal),
        (0, -1) => (North, CursorIcon::ResizeVertical),
        (0, 1) => (South, CursorIcon::ResizeVertical),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}

impl eframe::App for App {
    #[cfg(feature = "screenshots")]
    fn raw_input_hook(&mut self, _ctx: &Context, input: &mut RawInput) {
        // No real clicks or key presses should reach an automatically staged dialog.
        input
            .events
            .retain(|e| matches!(e, Event::Screenshot { .. }));
        if std::env::args().any(|arg| arg == "--controls") {
            let width = _ctx.content_rect().width();
            match self.shots.frame {
                36 | 37 => input.events.push(Event::PointerMoved(pos2(
                    width - 60.,
                    if self.shots.frame == 36 { 297. } else { 319. },
                ))),
                29..=31 => input.events.push(Event::PointerMoved(pos2(
                    132. + (width - 182.) * 0.70,
                    311.,
                ))),
                32 => input.events.push(Event::PointerMoved(pos2(
                    132. + (width - 182.) * 0.134,
                    297.,
                ))),
                33 => input.events.push(Event::PointerMoved(pos2(
                    132. + (width - 182.) * 0.242,
                    297.,
                ))),
                34 => input.events.push(Event::PointerMoved(pos2(
                    132. + (width - 182.) * 0.41,
                    322.,
                ))),
                35 => input.events.push(Event::PointerMoved(pos2(
                    132. + (width - 182.) * 0.94,
                    401.,
                ))),
                23 => input.events.push(Event::PointerMoved(pos2(135., 300.))),
                24 => input
                    .events
                    .push(Event::PointerMoved(pos2(width - 53., 420.))),
                25 => input
                    .events
                    .push(Event::PointerMoved(pos2(132. + (width - 182.) * 0.4, 350.))),
                27 => input
                    .events
                    .push(Event::PointerMoved(pos2(width - 14., 210.))),
                _ => input.events.push(Event::PointerGone),
            }
        }
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
        #[cfg(feature = "screenshots")]
        self.capture(ctx);
        self.draw(ctx);
    }
}

impl App {
    fn draw(&mut self, ctx: &Context) {
        let screen = ctx.content_rect();
        let (w, h) = (screen.width(), screen.height());
        CentralPanel::default()
            .frame(Frame::NONE.fill(SURFACE))
            .show(ctx, |ui| {
                self.title(ui, w);
                self.tabs(ui, w);
                if !matches!(self.view.current, 0 | 4) || self.data.processes.is_empty() {
                    self.selection = None;
                    self.process_menu = None;
                }
                if !matches!(self.view.current, 3 | 5) || self.data.processes.is_empty() {
                    self.management.selected = None;
                    self.management.menu = None;
                }
                let mut top = TITLE_H + NAV_H;
                if self.view.current < 6 {
                    top += TOOLS_H;
                }
                self.footer(ui, w, h);
                let area = rect(0., top, w, h - top - FOOTER_H);
                match self.view.current {
                    6 => self.settings(ui, area),
                    7 => self.analytics(ui, area),
                    _ if self.data.processes.is_empty() => label(
                        ui,
                        area.center(),
                        CENTER,
                        &self.locale.text().loading,
                        14.,
                        SUB,
                    ),
                    1 => self.performance(ui, area),
                    _ => self.table(ui, area),
                }
                if self.view.current < 6 {
                    self.toolbar(ui, w);
                }
            });
        self.process_actions(ctx);
        self.manage_actions(ctx);
        if self.more {
            let menu = Area::new(Id::new("popup"))
                .order(Order::Foreground)
                .fixed_pos(pos2(12., h - FOOTER_H - 83.))
                .show(ctx, |ui| {
                    Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_width(194.);
                        if ui
                            .add_sized(
                                [194., 32.],
                                Button::new(format!("{}     F5", self.locale.text().refresh)),
                            )
                            .clicked()
                        {
                            self.log.refresh();
                            self.refresh();
                            self.more = false;
                        }
                        if ui
                            .add_sized(
                                [194., 32.],
                                Button::new(self.locale.text().tabs[6].as_str()),
                            )
                            .clicked()
                        {
                            self.view.open(6);
                            self.more = false;
                        }
                    });
                });
            if menu.response.clicked_elsewhere()
                && !ctx.input(|i| {
                    i.pointer
                        .hover_pos()
                        .is_some_and(|p| p.y > h - FOOTER_H && p.x < 252.)
                })
                || ctx.input(|i| i.key_pressed(Key::Escape))
            {
                self.more = false;
            }
        }
        if let Some(problem) = self.error {
            let message = self.locale.text().problem(problem);
            if matches!(problem, Problem::Control(_))
                && let Some(change) = self.management.submitted.as_ref()
            {
                if manage::error_dialog(ctx, change, self.locale.text(), &message) {
                    self.management.submitted = None;
                    self.error = None;
                }
                return;
            }
            Window::new("Dispatcher")
                .anchor(CENTER, Vec2::ZERO)
                .frame(
                    Frame::window(&ctx.style())
                        .fill(FRAME)
                        .inner_margin(16)
                        .stroke(Stroke::new(1_f32, DIVIDER)),
                )
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(message);
                    if ui.button(self.locale.text().close.as_str()).clicked() {
                        self.error = None;
                    }
                });
        }
        if self.confirmation.is_none() && self.management.confirm.is_none() && self.error.is_none()
        {
            edges(ctx, screen);
        }
    }
}
