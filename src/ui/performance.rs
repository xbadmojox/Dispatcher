use super::table::decimal;
use super::*;

pub(super) const NAMES: [&str; 4] = ["ЦП", "Память", "Диск", "Сеть"];

pub(super) fn spark(ui: &Ui, r: Rect, index: usize, history: &History) {
    let values: Vec<_> = history
        .points
        .iter()
        .rev()
        .take(32)
        .map(|p| p[index])
        .collect();
    let max = values.iter().copied().fold(0., f32::max);
    let min = values
        .iter()
        .copied()
        .fold(f32::INFINITY, f32::min)
        .min(max);
    let span = (max - min).max(if index == 3 { 0.25 } else { 2. });
    let mut previous: Option<Pos2> = None;
    let color = METRICS[index];
    for (n, v) in values.iter().enumerate() {
        if !v.is_finite() {
            previous = None;
            continue;
        }
        let pt = pos2(
            r.right() - r.width() * n as f32 / (values.len().max(2) - 1) as f32,
            r.bottom() - 2. - (v - min) / span * (r.height() - 5.),
        );
        if let Some(last) = previous {
            ui.painter().add(Shape::convex_polygon(
                vec![pt, last, pos2(last.x, r.bottom()), pos2(pt.x, r.bottom())],
                color.gamma_multiply(0.13),
                Stroke::NONE,
            ));
            ui.painter()
                .line_segment([pt, last], Stroke::new(1.45_f32, color));
        }
        previous = Some(pt);
    }
}
fn graph(ui: &Ui, r: Rect, index: usize, history: &History, large: bool) -> f32 {
    let c = METRICS[index];
    let paint = ui.painter();
    let max = if index == 3 {
        history
            .points
            .iter()
            .map(|p| p[index])
            .fold(1., f32::max)
            .ceil()
    } else {
        100.
    };
    if large {
        for i in 1..12 {
            let x = r.left() + r.width() * i as f32 / 12.;
            paint.vline(x, r.y_range(), Stroke::new(1_f32, DIVIDER));
        }
        for i in 1..10 {
            let y = r.top() + r.height() * i as f32 / 10.;
            paint.hline(r.x_range(), y, Stroke::new(1_f32, DIVIDER));
        }
    }
    let mut previous = None;
    for (i, p) in history.points.iter().rev().enumerate() {
        if !p[index].is_finite() {
            previous = None;
            continue;
        }
        let pt = pos2(
            r.right() - r.width() * i as f32 / 59.,
            r.bottom() - r.height() * p[index].clamp(0., max) / max,
        );
        if let Some(last) = previous {
            paint.add(Shape::convex_polygon(
                vec![pt, last, pos2(last.x, r.bottom()), pos2(pt.x, r.bottom())],
                c.gamma_multiply(0.18),
                Stroke::NONE,
            ));
            paint.line_segment([pt, last], Stroke::new(if large { 1.6 } else { 1_f32 }, c));
        }
        previous = Some(pt);
    }
    paint.rect_stroke(
        r,
        0,
        Stroke::new(1_f32, c.gamma_multiply(0.65)),
        StrokeKind::Inside,
    );
    max
}

impl App {
    pub(super) fn metric(&self, i: usize) -> String {
        let v = self.data.metrics[i];
        if !v.is_finite() || self.data.processes.is_empty() {
            "—".into()
        } else if i == 3 {
            format!("{} Мбит/с", decimal(v))
        } else {
            format!("{v:.0}%")
        }
    }

    pub(super) fn performance(&mut self, ui: &Ui, area: Rect) {
        let start = area.left() + 14.;
        let top = area.top() + 18.;
        let width = 213.;
        for (i, name) in NAMES.iter().enumerate() {
            let r = rect(start, top + 74. * i as f32, width, 70.);
            if button(ui, ("metric", i), r).clicked() {
                self.resource = i;
            }
            if self.resource == i {
                fill(ui, r, 5, SELECTED);
            }
            graph(
                ui,
                rect(r.left() + 10., r.top() + 14., 62., 42.),
                i,
                &self.history,
                false,
            );
            label(ui, r.min + vec2(84., 23.), LEFT, name, 16., TEXT);
            label(ui, r.min + vec2(84., 46.), LEFT, self.metric(i), 12., SUB);
        }
        let i = self.resource;
        let x = start + width + 28.;
        let right = area.right() - 28.;
        let big = rect(x, top + 80., right - x, area.height() - 222.);
        bold(ui, pos2(x, top + 18.), NAMES[i], 29.);
        let subtitle = match i {
            0 => self.data.cpu_name.clone(),
            1 => format!("{} ГБ", decimal(self.data.memory as f32 / 1073741824.)),
            2 => "Все физические диски".into(),
            _ => "Все сетевые интерфейсы".into(),
        };
        label(ui, pos2(x, top + 44.), LEFT, subtitle, 14., TEXT);
        let max = graph(ui, big, i, &self.history, true);
        let what = [
            "Загрузка",
            "Использование памяти",
            "Активное время",
            "Отправка и получение",
        ][i];
        label(ui, pos2(x, big.top() - 12.), LEFT, what, 12., SUB);
        label(
            ui,
            pos2(right, big.top() - 12.),
            RIGHT,
            if i == 3 {
                format!("{max:.0} Мбит/с")
            } else {
                "100%".into()
            },
            12.,
            SUB,
        );
        label(
            ui,
            pos2(x, big.bottom() + 12.),
            LEFT,
            "Последние 60 измерений",
            12.,
            SUB,
        );
        label(ui, pos2(right, big.bottom() + 12.), RIGHT, "0", 12., SUB);
        label(
            ui,
            pos2(x, big.bottom() + 53.),
            LEFT,
            self.metric(i),
            25.,
            TEXT,
        );
        let note = match i {
            0 => format!(
                "Логических процессоров  {}      Процессов  {}",
                self.data.cores,
                self.data.processes.len()
            ),
            1 => format!(
                "Используется  {} ГБ      Доступно  {} ГБ",
                decimal(self.data.used as f32 / 1073741824.),
                decimal(self.data.memory.saturating_sub(self.data.used) as f32 / 1073741824.)
            ),
            2 => "Средняя активность всех дисков".into(),
            _ => "Суммарная скорость приёма и передачи".into(),
        };
        label(ui, pos2(x, big.bottom() + 85.), LEFT, note, 14., SUB);
    }

    pub(super) fn settings(&mut self, ui: &Ui, area: Rect) {
        let x = area.left() + 24.;
        let width = (area.width() - 48.).min(680.);
        bold(
            ui,
            pos2(x, area.top() + 30.),
            "Скорость обновления в реальном времени",
            16.,
        );
        for (i, (name, ms)) in RATES.iter().enumerate() {
            let r = rect(x, area.top() + 56. + i as f32 * 46., width, 43.);
            fill(ui, r, 4, FRAME);
            if button(ui, ("rate", i), r).clicked() {
                self.rate = i;
                self.last = Instant::now();
                ui.ctx().request_repaint();
            }
            let p = r.left_center() + vec2(20., 0.);
            ui.painter().circle_stroke(
                p,
                7.,
                Stroke::new(
                    if self.rate == i { 4. } else { 1_f32 },
                    if self.rate == i { ACCENT } else { SUB },
                ),
            );
            label(ui, p + vec2(20., 0.), LEFT, name, 14., TEXT);
            let delay = if *ms == 0 {
                "Обновить вручную · F5".into()
            } else {
                format!("{} с", decimal(*ms as f32 / 1000.))
            };
            label(ui, r.right_center() - vec2(16., 0.), RIGHT, delay, 13., SUB);
        }
        bold(ui, pos2(x, area.top() + 269.), "Управление окном", 16.);
        let r = rect(x, area.top() + 292., width, 48.);
        fill(ui, r, 4, FRAME);
        if button(ui, "ontop", r).clicked() {
            self.on_top = !self.on_top;
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::WindowLevel(if self.on_top {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                }));
        }
        label(
            ui,
            r.left_center() + vec2(16., 0.),
            LEFT,
            "Поверх остальных окон",
            14.,
            TEXT,
        );
        let p = r.right_center() - vec2(36., 0.);
        fill(
            ui,
            Rect::from_center_size(p, vec2(40., 20.)),
            10,
            if self.on_top {
                ACCENT
            } else {
                Color32::from_gray(91)
            },
        );
        ui.painter().circle_filled(
            p + vec2(if self.on_top { 10. } else { -10. }, 0.),
            6.,
            if self.on_top { FRAME } else { TEXT },
        );
    }
}
