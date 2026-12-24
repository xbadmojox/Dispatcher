mod picker;
mod power;
mod ranking;
use super::*;
use crate::{
    control,
    metrics::{self, Series, Stat, State, Status},
};

#[derive(Default)]
pub(super) struct Panel {
    status: Status,
    checked: Option<Instant>,
    changing: Option<mpsc::Receiver<Result<(), control::Failure>>>,
    read: Option<mpsc::Receiver<Result<Series, ()>>>,
    loaded: Option<Instant>,
    series: Option<Series>,
    failed: bool,
    app: String,
    range: usize,
    pub(super) metric: usize,
    ranking: ranking::Ranking,
    names: picker::Names,
    filter: String,
    outdated: bool,
}

impl Panel {
    #[cfg(test)]
    pub(super) fn seed(&mut self, series: Series, app: &str, range: usize) {
        self.series = Some(series);
        self.app = app.to_owned();
        self.range = range;
    }

    #[cfg(test)]
    pub(super) fn selected_range(&self) -> usize {
        self.range
    }

    pub(super) fn remember_names(&mut self, data: &Snapshot) {
        self.names.remember(data);
    }

    pub fn refresh(&mut self) {
        self.checked = None;
        self.loaded = None;
    }
    fn select(&mut self) {
        self.loaded = None;
        self.series = None;
        self.failed = false;
        self.outdated = self.read.is_some();
    }
    pub fn poll(&mut self, ctx: &Context, view: usize) -> Option<Problem> {
        if let Some(rx) = &self.changing {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => (),
                result => {
                    self.changing = None;
                    self.refresh();
                    if let Err(failure) = result.unwrap_or(Err(control::Failure::Changed)) {
                        return Some(Problem::Control(failure));
                    }
                    self.select();
                }
            }
        }
        if view < 6 {
            return None;
        }
        ctx.request_repaint_after(Duration::from_secs(2));
        if self
            .checked
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(2))
        {
            self.status = metrics::status();
            self.checked = Some(Instant::now());
        }
        if view != 7 {
            return None;
        }
        if let Some(rx) = &self.read {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return None,
                result => {
                    self.read = None;
                    if !self.outdated {
                        self.series = result.ok().and_then(Result::ok);
                        self.failed = self.series.is_none();
                    }
                }
            }
        }
        if self
            .loaded
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(15))
        {
            self.outdated = false;
            self.loaded = Some(Instant::now());
            let (send, recv) = mpsc::channel();
            self.read = Some(recv);
            let ctx = ctx.clone();
            let app = self.app.clone();
            let range = self.range;
            std::thread::spawn(move || {
                let result = metrics::chart(range, &app).map_err(|_| ());
                let _ = send.send(result);
                ctx.request_repaint();
            });
        }
        None
    }
    fn set(&mut self, days: u32, ctx: Context) {
        let (send, recv) = mpsc::channel();
        self.changing = Some(recv);
        std::thread::spawn(move || {
            let result = match metrics::apply(days.into()) {
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    control::elevate(metrics::CHANGE, days.into())
                }
                other => other.map_err(control::Failure::from),
            };
            let _ = send.send(result);
            ctx.request_repaint();
        });
    }
}

fn description(status: Status, t: &Text) -> (&str, Color32) {
    let (i, color) = match status.state {
        State::Missing => (0, SUB),
        State::Stopped => (1, METRICS[2]),
        State::Starting => (2, SUB),
        State::Running => (3, ACCENT),
        State::Failed => (4, actions::DANGER),
        State::Unavailable => (5, actions::DANGER),
    };
    (&t.log_states[i], color)
}

fn option(
    ui: &Ui,
    id: impl std::hash::Hash,
    r: Rect,
    name: &str,
    active: bool,
    enabled: bool,
) -> bool {
    fill(ui, r, 4, if active { SELECTED } else { SURFACE });
    let action = if enabled {
        Some(button(ui, id, r))
    } else {
        None
    };
    let color = if active { ACCENT } else { SUB };
    stroke_box(
        ui,
        r,
        if active {
            ACCENT
        } else if enabled {
            FAINT
        } else {
            DIVIDER
        },
    );
    if action.as_ref().is_some_and(|a| a.has_focus()) {
        stroke_box(ui, r.expand(2.), TEXT);
    }
    if active {
        glyph(ui, r.left_center() + vec2(13., 0.), '\u{e73e}', 11., ACCENT);
    }
    label(
        ui,
        r.center() + vec2(if active { 7. } else { 0. }, -1.),
        CENTER,
        name,
        13.,
        color,
    );
    action.is_some_and(|a| a.clicked())
}

impl App {
    pub(super) fn log_row(&mut self, ui: &Ui, r: Rect) {
        let t = self.locale.text();
        let log = &mut self.log;
        let status = log.status;
        let (state, color) = description(status, t);
        let installed = !matches!(status.state, State::Missing | State::Unavailable);
        let x = r.left() + 16.;
        let y = r.center().y;
        fill(ui, r, 4, FRAME);
        bold(ui, pos2(x, y - 24.), &t.log_title, 16.);
        glyph(ui, pos2(x + 169., y - 23.), '\u{e946}', 14., SUB);
        ui.interact(
            rect(x, y - 39., 189., 31.),
            Id::new("log-help"),
            Sense::hover(),
        )
        .on_hover_text(&t.log_details);
        let text = if log.changing.is_some() {
            t.applying.clone()
        } else if status.bytes > 0 && installed {
            format!(
                "{}   ·   {} / 128 {}",
                state,
                t.decimal(status.bytes as f64 / 1048576.),
                t.mb
            )
        } else {
            state.into()
        };
        label(ui, pos2(x, y + 1.), LEFT, text, 14., color);
        let start = r.right() - 306.;
        label(ui, pos2(start, y - 28.), LEFT, &t.retention, 13., SUB);
        for (i, &days) in metrics::DAYS.iter().enumerate() {
            let field = rect(start + i as f32 * 99., y - 14., 92., 32.);
            if option(
                ui,
                ("days", days),
                field,
                &t.periods[i + 2],
                installed && days == status.days,
                installed && log.changing.is_none(),
            ) && days != status.days
            {
                log.set(days, ui.ctx().clone());
            }
        }
        let note = if status.state == State::Missing {
            &t.log_help
        } else {
            &t.log_note
        };
        label(ui, pos2(x, y + 29.), LEFT, note, 13., SUB);
    }

    pub(super) fn analytics(&mut self, ui: &mut Ui, area: Rect) {
        let t = self.locale.text();
        let log = &mut self.log;
        let x = area.left() + 20.;
        let y = area.top() + 14.;
        let width = area.width() - 40.;
        if log.ranking.visible {
            log.ranking.controls(ui, t, x, y);
        } else {
            let field = rect(x, y, (width - 645.).min(540.), 34.);
            log.app_menu(ui, t, field);
            if ranking::link(
                ui,
                "top-apps",
                rect(field.right() + 8., y, 155., 34.),
                '\u{e9d2}',
                &t.top_apps,
            ) {
                log.ranking.visible = true;
                ui.ctx().request_repaint();
            }
        }
        for (i, period) in t.periods.iter().enumerate() {
            let r = rect(x + width - 464. + i as f32 * 94., y, 88., 34.);
            if option(ui, ("period", i), r, period, log.range == i, true) && i != log.range {
                log.range = i;
                log.ranking.reset_scroll = true;
                log.select();
                ui.ctx().request_repaint();
            }
        }
        let card = if log.ranking.visible {
            rect(x, y + 48., width, area.height() - 75.)
        } else {
            log.cards(ui, t, x, y, width);
            rect(x, y + 130., width, area.height() - 157.)
        };
        fill(ui, card, 6, FRAME);
        let (state, color) = description(log.status, t);
        let series = log.series.as_ref();
        if log.ranking.visible
            && let Some(data) = series.filter(|s| !s.apps.is_empty())
        {
            if let Some(app) = log.ranking.table(ui, t, card, data) {
                log.app = app;
                let stats = &data.apps[&log.app];
                log.metric = log.ranking.metric;
                if stats[log.metric].count == 0
                    && let Some(available) = stats.iter().position(|v| v.count > 0)
                {
                    log.metric = available;
                }
                log.ranking.visible = false;
                log.select();
                ui.ctx().request_repaint();
            }
        } else if !log.ranking.visible
            && let Some(data) =
                series.filter(|s| s.total[log.metric].count > 0 || !s.timeline.events.is_empty())
        {
            log.graph(ui, t, card, data);
        } else {
            let (msg, hint) = match log.status.state {
                State::Missing if log.series.is_none() => (state, t.log_help.as_str()),
                _ if log.failed => (t.read_error.as_str(), state),
                _ if log.series.is_none() => (t.loading.as_str(), state),
                State::Running
                    if log.series.as_ref().is_some_and(|s| s.apps.is_empty()) && log.range == 0 =>
                {
                    (t.first_sample.as_str(), state)
                }
                _ => (t.no_samples.as_str(), state),
            };
            bold_center(ui, card.center() - vec2(0., 15.), msg);
            label(ui, card.center() + vec2(0., 14.), CENTER, hint, 14., SUB);
        }
        label(
            ui,
            pos2(area.right() - 20., area.bottom() + 18.),
            RIGHT,
            state,
            13.,
            color,
        );
    }
}
fn bold_center(ui: &Ui, at: Pos2, text: &str) {
    strong(ui, at, CENTER, text, 17., TEXT)
}

fn value(t: &Text, i: usize, system: bool, v: Stat, peak: bool) -> String {
    if v.count == 0 {
        return "—".into();
    }
    let n = if peak {
        v.peak as f64
    } else {
        v.sum as f64 / f64::from(v.count)
    };
    let (number, unit) = match i {
        0 => (n / 100., "%"),
        1 => (n / 1048576., t.mb.as_str()),
        2 if system => (n / 100., "%"),
        2 => (n / 1048576., t.mb_second.as_str()),
        _ => (n * 8. / 1e6, t.mbps.as_str()),
    };
    let rounded = if number > 0. && number < 0.05 {
        format!("<{}", t.decimal(0.1))
    } else {
        t.decimal(number)
    };
    if unit == "%" {
        format!("{rounded}%")
    } else {
        format!("{rounded} {unit}")
    }
}

fn metrics_rect(r: Rect, card: Rect, p: Pos2, grouped: bool) -> Rect {
    let (width, height) = if grouped { (356., 138.) } else { (232., 118.) };
    popup_rect(r, card, p, width, height)
}

fn popup_rect(r: Rect, card: Rect, p: Pos2, width: f32, height: f32) -> Rect {
    let left = if p.x + 14. + width < card.right() - 6. {
        p.x + 14.
    } else {
        p.x - 14. - width
    };
    let top = (p.y - height / 2.).clamp(r.top(), (r.bottom() - height).max(r.top()));
    rect(left, top, width, height)
}

fn clock(second: u64, range: usize, detail: bool) -> String {
    use windows_sys::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    };
    let ticks = (second + 11_644_473_600) * 10_000_000;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        if FileTimeToSystemTime(&file, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0
        {
            return "—".into();
        }
    }
    let time = format!("{:02}:{:02}", local.wHour, local.wMinute);
    if detail {
        format!(
            "{:02}.{:02}  {time}:{:02}",
            local.wDay, local.wMonth, local.wSecond
        )
    } else if range == 0 {
        format!("{time}:{:02}", local.wSecond)
    } else if range >= 3 {
        format!("{:02}.{:02}", local.wDay, local.wMonth)
    } else {
        time
    }
}

impl Panel {
    fn cards(&mut self, ui: &Ui, t: &Text, x: f32, y: f32, width: f32) {
        let w = (width + 10.) / 4.;
        for (i, name) in t.metrics.iter().enumerate() {
            let r = rect(x + w * i as f32, y + 48., w - 10., 70.);
            let active = self.metric == i;
            fill(ui, r, 6, if active { HOVER } else { FRAME });
            let b = button(ui, ("chart", i), r);
            if b.clicked() {
                self.metric = i;
                ui.ctx().request_repaint();
            }
            if active {
                stroke_box(ui, r, METRICS[i]);
            }
            if b.has_focus() {
                stroke_box(ui, r.expand(2.), TEXT);
            }
            let color = if active { METRICS[i] } else { TEXT };
            label(
                ui,
                r.min + vec2(14., 17.),
                LEFT,
                format!("{name}  ·  {}", t.mean),
                13.,
                SUB,
            );
            let v = self.series.as_ref().map(|s| s.total[i]).unwrap_or_default();
            strong(
                ui,
                r.min + vec2(14., 44.),
                LEFT,
                &value(t, i, self.app.is_empty(), v, false),
                21.,
                color,
            );
        }
    }

    fn graph(&self, ui: &Ui, t: &Text, card: Rect, series: &Series) {
        let i = self.metric;
        let system = self.app.is_empty();
        let total = series.total[i];
        let avg = METRICS[i];
        let peak = if i == 2 { METRICS[3] } else { METRICS[2] };
        let r = Rect::from_min_max(card.min + vec2(112., 49.), card.max - vec2(30., 34.));
        let paint = ui.painter();
        let at = card.min + vec2(20., 22.);
        paint.circle_filled(at, 4., avg);
        strong(
            ui,
            at + vec2(12., -1.),
            LEFT,
            &format!(
                "{}  ·  {}  {}",
                t.metrics[i],
                t.mean,
                value(t, i, system, total, false)
            ),
            15.,
            avg,
        );
        strong(
            ui,
            pos2(card.right() - 20., at.y - 1.),
            RIGHT,
            &format!("{}  {}", t.peak, value(t, i, system, total, true)),
            15.,
            peak,
        );
        let max = if i == 0 || (i == 2 && system) {
            10000.max(total.peak)
        } else {
            total.peak.max(1)
        };
        for j in 0..=4 {
            let frac = j as f32 / 4.;
            let y = r.bottom() - r.height() * frac;
            let x = r.left() + r.width() * frac;
            paint.hline(r.x_range(), y, Stroke::new(1_f32, DIVIDER));
            paint.vline(x, r.y_range(), Stroke::new(1_f32, DIVIDER));
            let scale = Stat {
                peak: max * j / 4,
                count: 1,
                sum: 0,
            };
            label(
                ui,
                pos2(r.left() - 12., y),
                RIGHT,
                if j == 0 {
                    "0".into()
                } else {
                    value(t, i, system, scale, true)
                },
                12.,
                SUB,
            );
            let ts = series
                .interval((series.points.len() - 1) * j as usize / 4)
                .0;
            label(
                ui,
                pos2(x, r.bottom() + 16.),
                CENTER,
                clock(ts, self.range, false),
                12.,
                SUB,
            );
        }
        let pointer = ui
            .interact(r, Id::new("log-plot"), Sense::hover())
            .hover_pos()
            .filter(|_| !Popup::is_id_open(ui.ctx(), Id::new("metric-menu")));
        let event = power::bands(ui, t, r, card, series, pointer);
        let dx = r.width() / (series.points.len() - 1) as f32;
        let mut previous: Option<(Pos2, Pos2)> = None;
        for (index, values) in series.points.iter().enumerate() {
            let v = values[i];
            if v.count == 0 {
                previous = None;
                continue;
            }
            let point = |n: f32| {
                pos2(
                    r.left() + index as f32 * dx,
                    r.bottom() - r.height() * n / max as f32,
                )
            };
            let mean = point(v.sum as f32 / v.count as f32);
            let high = point(v.peak as f32);
            if let Some((a, b)) = previous {
                paint.add(Shape::convex_polygon(
                    vec![a, mean, pos2(mean.x, r.bottom()), pos2(a.x, r.bottom())],
                    avg.gamma_multiply(0.16),
                    Stroke::NONE,
                ));
                paint.line_segment([b, high], Stroke::new(1.3_f32, peak));
                paint.line_segment([a, mean], Stroke::new(1.8_f32, avg));
            } else {
                paint.circle_filled(high, 2., peak);
                paint.circle_filled(mean, 2., avg);
            }
            previous = Some((mean, high));
        }
        if let Some(p) = pointer {
            if let Some(event) = event {
                power::popup(ui, t, r, card, p, event);
                return;
            }
            let n = (((p.x - r.left()) / dx).round() as usize).min(series.points.len() - 1);
            let x = r.left() + n as f32 * dx;
            paint.vline(x, r.y_range(), Stroke::new(1_f32, SUB));
            let (start, end) = series.interval(n);
            let grouped = series.step > 1;
            let popup = metrics_rect(r, card, pos2(x, p.y), grouped);
            let left = popup.left();
            let top = popup.top();
            fill(ui, popup, 5, SURFACE);
            stroke_box(ui, popup, FAINT);
            let mut time = clock(start, self.range, true);
            let right = popup.right() - 13.;
            let mean_x = if grouped { right - 122. } else { right };
            if grouped {
                time.push_str(" – ");
                time.push_str(&clock(end, self.range, true));
                label(ui, pos2(mean_x, top + 36.), RIGHT, &t.mean, 12., SUB);
                label(ui, pos2(right, top + 36.), RIGHT, &t.peak, 12., SUB);
            }
            bold(ui, popup.min + vec2(13., 16.), &time, 14.);
            if series.points[n].iter().all(|v| v.count == 0) {
                label(ui, pos2(right, top + 16.), RIGHT, &t.no_data, 12., SUB);
            }
            for (j, v) in series.points[n].into_iter().enumerate() {
                let y = popup.bottom() - 18. - 21. * (3 - j) as f32;
                paint.circle_filled(pos2(left + 16., y), 3.5, METRICS[j]);
                label(ui, pos2(left + 28., y), LEFT, &t.metrics[j], 13., SUB);
                label(
                    ui,
                    pos2(mean_x, y),
                    RIGHT,
                    value(t, j, system, v, false),
                    13.,
                    TEXT,
                );
                if grouped {
                    label(
                        ui,
                        pos2(right, y),
                        RIGHT,
                        value(t, j, system, v, true),
                        13.,
                        TEXT,
                    );
                }
            }
        }
    }
}
#[cfg(feature = "screenshots")]
impl Panel {
    pub(super) fn stage(&mut self, frame: usize, ctx: &Context) {
        self.read = None;
        self.checked = Some(Instant::now());
        self.loaded = self.checked;
        self.status = Status {
            state: match frame {
                1 | 20 => State::Missing,
                2 => State::Stopped,
                3 => State::Failed,
                _ => State::Running,
            },
            days: if frame == 2 {
                7
            } else if frame == 4 {
                30
            } else {
                1
            },
            bytes: 2228224,
        };
        self.failed = frame == 20;
        if frame < 17 || frame == 20 {
            self.series = None;
            return;
        }
        self.ranking.visible = matches!(frame, 21 | 22);
        self.ranking.peak = frame == 22;
        self.ranking.metric = if frame == 22 { 3 } else { 0 };
        let long = matches!(frame, 18 | 22 | 24 | 25);
        let (step, count, range) = if frame >= 28 {
            (300, 288, 2)
        } else if long {
            (1800, 336, 3)
        } else {
            (1, 300, 0)
        };
        self.range = range;
        self.metric = match frame {
            18 | 24 => 2,
            23 | 25 => 3,
            19 => 1,
            _ => 0,
        };
        self.app = if frame == 24 {
            "приложение-с-длинным-названием.exe".into()
        } else if frame == 42 {
            "kpm.exe".into()
        } else if frame == 18 {
            "firefox.exe".into()
        } else {
            String::new()
        };
        let mut points = vec![[Stat::default(); 4]; count];
        let mut total = [Stat::default(); 4];
        for (i, p) in points.iter_mut().enumerate() {
            if (95..136).contains(&i) || (frame >= 28 && (136..269).contains(&i)) {
                continue;
            }
            let n = (2000. + (i as f32 / 17.).sin() * 1150.) as u64 + (i as u64 * 431) % 570;
            for (j, m) in [
                n,
                11_000_000_000 + n * 900000,
                if self.app.is_empty() { n / 2 } else { n * 1024 },
                n * 390,
            ]
            .into_iter()
            .enumerate()
            {
                p[j] = Stat {
                    sum: m * 2,
                    count: 2,
                    peak: m + m * (i as u64 % 7) / 12,
                };
                total[j].count += 2;
                total[j].sum += p[j].sum;
                total[j].peak = total[j].peak.max(p[j].peak);
            }
        }
        let end = metrics::now();
        let start = (end / step + 1 - count as u64) * step;
        let mut timeline = metrics::Timeline::default();
        if frame >= 28 {
            use metrics::power::{Kind, Span};
            timeline.events = vec![
                Span {
                    kind: Kind::Restart,
                    start: start + 39 * step,
                    end: start + 39 * step + 38,
                },
                Span {
                    kind: Kind::Unexpected,
                    start: start + 70 * step,
                    end: start + 70 * step,
                },
                Span {
                    kind: match frame {
                        30 => Kind::Off,
                        31 => Kind::Hibernate,
                        _ => Kind::Sleep,
                    },
                    start: start + 136 * step,
                    end: start + 269 * step,
                },
            ];
        }
        if matches!(frame, 36 | 37) {
            use metrics::power::{Kind, Span};
            timeline.events.extend([
                Span {
                    kind: Kind::Restart,
                    start: end - 60,
                    end: end - 20,
                },
                Span {
                    kind: Kind::Unexpected,
                    start: end - 10,
                    end: end - 10,
                },
            ]);
        }
        self.series = Some(Series {
            timeline,
            recorded: total[1].count,
            start,
            period: start..=end,
            step,
            points,
            total,
            apps: (0..70)
                .map(|i| {
                    let name = [
                        "firefox.exe",
                        "приложение-с-длинным-названием.exe",
                        "steam.exe",
                        "dispecher.exe",
                        "explorer.exe",
                        "terminal.exe",
                        "audiodg.exe",
                    ]
                    .get(i)
                    .map_or_else(|| format!("demo-{i:02}.exe"), |s| s.to_string());
                    let mut stats = total;
                    if self.app.is_empty() {
                        stats[2].sum *= 4096;
                        stats[2].peak *= 4096;
                    }
                    for (j, v) in stats.iter_mut().enumerate() {
                        let k = 1 + ((i * (1 + j * 2)) % 71) as u64;
                        v.sum /= k;
                        v.peak /= k;
                    }
                    (name, stats)
                })
                .collect(),
        });
        if matches!(frame, 38..=42) {
            for (file, title) in [
                ("calc.exe", "Calculator"),
                ("kpm.exe", "Kaspersky Password Manager"),
                (
                    "helper.exe",
                    "Background Helper for Desktop Applications with an Unusually Long Product Name",
                ),
                ("browser.exe", "Browser"),
            ] {
                self.names.observe(file, title);
                self.series
                    .as_mut()
                    .unwrap()
                    .apps
                    .insert(file.into(), total);
            }
            self.filter = match frame {
                39 => "KPM",
                40 => "background",
                41 => "not-installed",
                _ => "",
            }
            .into();
        }
        if matches!(frame, 19 | 38..=41) {
            Popup::open_id(ctx, Id::new("metric-menu"));
            ctx.memory_mut(|m| m.request_focus(Id::new("log-search")));
        } else if frame == 42 {
            Popup::close_id(ctx, Id::new("metric-menu"));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn analytics_separates_low_traffic_from_idle_and_missing_counters() {
        let locale = Localization::test();
        let t = locale.text();
        let v = Stat {
            sum: 2500,
            count: 10,
            peak: 2500,
        };
        assert_eq!(value(t, 3, false, v, false), "<0,1 Мбит/с");
        assert_eq!(value(t, 2, false, v, true), "<0,1 МБ/с");
        assert_eq!(
            value(
                t,
                3,
                false,
                Stat {
                    count: 1,
                    ..Default::default()
                },
                false
            ),
            "0,0 Мбит/с"
        );
        assert_eq!(value(t, 3, false, Stat::default(), false), "—");
    }

    #[test]
    fn short_chart_labels_keep_seconds() {
        let label = clock(172800 + 4, 0, false);
        assert!(label.ends_with(":04") && label.len() == 8, "{label}");
    }
}
