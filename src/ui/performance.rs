use super::*;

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
        let t = self.locale.text();
        if !v.is_finite() || self.data.processes.is_empty() {
            "—".into()
        } else if i == 3 {
            format!("{} {}", t.decimal(f64::from(v)), t.mbps)
        } else {
            format!("{v:.0}%")
        }
    }

    pub(super) fn performance(&mut self, ui: &Ui, area: Rect) {
        let t = self.locale.text();
        let start = area.left() + 14.;
        let top = area.top() + 18.;
        let width = 213.;
        for (i, name) in t.metrics.iter().enumerate() {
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
        bold(ui, pos2(x, top + 18.), &t.metrics[i], 29.);
        let subtitle = match i {
            0 => self.data.cpu_name.clone(),
            1 => format!(
                "{} {}",
                t.decimal(self.data.memory as f64 / 1073741824.),
                t.gb
            ),
            2 => t.all_disks.clone(),
            _ => t.all_interfaces.clone(),
        };
        label(ui, pos2(x, top + 44.), LEFT, subtitle, 14., TEXT);
        let max = graph(ui, big, i, &self.history, true);
        let what = &t.chart_labels[i];
        label(ui, pos2(x, big.top() - 12.), LEFT, what, 12., SUB);
        label(
            ui,
            pos2(right, big.top() - 12.),
            RIGHT,
            if i == 3 {
                format!("{max:.0} {}", t.mbps)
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
            &t.latest_samples,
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
                "{}  {}      {}  {}",
                t.logical_cores,
                self.data.cores,
                t.process_count,
                self.data.processes.len()
            ),
            1 => format!(
                "{}  {} {}      {}  {} {}",
                t.in_use,
                t.decimal(self.data.used as f64 / 1073741824.),
                t.gb,
                t.available,
                t.decimal(self.data.memory.saturating_sub(self.data.used) as f64 / 1073741824.),
                t.gb
            ),
            2 => t.disk_note.clone(),
            _ => t.network_note.clone(),
        };
        label(ui, pos2(x, big.bottom() + 85.), LEFT, note, 14., SUB);
    }

    fn language_menu(&mut self, ui: &mut Ui, row: Rect) {
        let locale = &self.locale;
        fill(ui, row, 4, FRAME);
        label(
            ui,
            row.left_center() + vec2(16., 0.),
            LEFT,
            &locale.text().language,
            14.,
            TEXT,
        );
        let id = Id::new("language-popup");
        let open = Popup::is_id_open(ui.ctx(), id);
        let field = rect(row.right() - 214., row.top() + 7., 202., 34.);
        fill(ui, field, 5, SURFACE);
        let response = button(ui, "language", field);
        stroke_box(
            ui,
            field,
            if open || response.has_focus() {
                ACCENT
            } else {
                Color32::from_rgb(74, 83, 94)
            },
        );
        let choice = &locale.languages[locale.current];
        table::cell_text(
            ui,
            rect(
                field.left() + 12.,
                field.top(),
                field.width() - 48.,
                field.height(),
            ),
            &choice.name,
            false,
            TEXT,
        );
        glyph(
            ui,
            field.right_center() - vec2(17., 0.),
            if open { '\u{e70e}' } else { '\u{e70d}' },
            12.,
            SUB,
        );
        let mut selected = None;
        Popup::menu(&response)
            .id(id)
            .width(field.width())
            .gap(4.)
            .frame(
                Frame::popup(ui.style())
                    .fill(FRAME)
                    .inner_margin(5)
                    .corner_radius(6),
            )
            .show(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ScrollArea::vertical().max_height(204.).show(ui, |ui| {
                    for (i, language) in locale.languages.iter().enumerate() {
                        let (_, r) = ui.allocate_space(vec2(ui.available_width(), 34.));
                        let active = locale.current == i;
                        if active {
                            fill(ui, r, 4, SELECTED);
                        }
                        let item = button(ui, ("choose-language", i), r);
                        if active {
                            glyph(
                                ui,
                                r.right_center() - vec2(17., 0.),
                                '\u{e73e}',
                                13.,
                                ACCENT,
                            );
                        }
                        let elided = table::cell_text(
                            ui,
                            rect(r.left() + 10., r.top(), r.width() - 42., r.height()),
                            &language.name,
                            false,
                            if active { ACCENT } else { TEXT },
                        );
                        if item.clicked() {
                            selected = Some(i);
                            ui.close();
                        }
                        if elided {
                            item.on_hover_text(&language.name);
                        }
                    }
                });
            });
        if let Some(i) = selected
            && i != self.locale.current
        {
            if self.locale.change(i).is_err() {
                self.error = Some(Problem::Save);
            }
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Title(self.locale.text().title.clone()));
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn settings(&mut self, ui: &mut Ui, area: Rect) {
        let x = area.left() + 24.;
        let width = (area.width() - 48.).min(680.);
        let compact = area.height() < 580.;
        self.language_menu(
            ui,
            rect(x, area.top() + if compact { 6. } else { 18. }, width, 48.),
        );
        let t = self.locale.text();
        let top = area.top() + if compact { 36. } else { 60. };
        let row_height = if compact { 35. } else { 46. };
        bold(
            ui,
            pos2(x, top + if compact { 36. } else { 30. }),
            &t.refresh_speed,
            16.,
        );
        for (i, ms) in RATES.iter().enumerate() {
            let name = &t.rates[i];
            let r = if compact {
                rect(
                    x + (i % 2) as f32 * (width + 8.) / 2.,
                    top + 54. + (i / 2) as f32 * row_height,
                    (width - 8.) / 2.,
                    row_height - 3.,
                )
            } else {
                rect(x, top + 54. + i as f32 * row_height, width, row_height - 3.)
            };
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
                if compact {
                    "F5".into()
                } else {
                    t.manual.clone()
                }
            } else {
                format!("{} {}", t.decimal(*ms as f64 / 1000.), t.seconds)
            };
            label(ui, r.right_center() - vec2(16., 0.), RIGHT, delay, 13., SUB);
        }
        let r = if compact {
            rect(x, area.top() + 165., width, 41.)
        } else {
            let next = top + 54. + 4. * row_height + 23.;
            bold(ui, pos2(x, next), &t.window_options, 16.);
            rect(x, next + 21., width, 48.)
        };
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
            &t.always_top,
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
        let r = rect(
            x,
            r.bottom() + if compact { 8. } else { 14. },
            width,
            if compact { 89. } else { 96. },
        );
        self.log_row(ui, r);
        self.release_row(
            ui,
            rect(
                x,
                r.bottom() + if compact { 9. } else { 14. },
                width,
                if compact { 60. } else { 64. },
            ),
        );
    }
}
