use super::*;

pub(super) fn spark(ui: &Ui, r: Rect, index: usize, history: &History) {
    let values = history.points.iter().rev().take(32).map(|p| p[index]);
    if values.len() < 2 {
        return;
    }
    let intervals = (values.len() - 1) as f32;
    let finite = values.clone().filter(|v| v.is_finite());
    let max = finite.clone().fold(0., f32::max);
    let min = finite.fold(f32::INFINITY, f32::min).min(max);
    let span = (max - min).max(if index == 3 { 0.25 } else { 2. });
    let points: Vec<_> = values
        .enumerate()
        .map(|(n, v)| {
            pos2(
                r.right() - r.width() * n as f32 / intervals,
                r.bottom() - 2. - (v - min) / span * (r.height() - 5.),
            )
        })
        .collect();
    let color = METRICS[index];
    paint_curve(ui.painter(), r, &points, Stroke::new(1.45_f32, color), 0.13);
}

fn paint_curve(paint: &Painter, r: Rect, points: &[Pos2], stroke: Stroke, opacity: f32) {
    let fill = stroke.color.gamma_multiply(opacity);
    // Chord error falls quadratically with the number of steps. Give taller
    // plots more detail at sharp peaks without increasing work on the toolbar.
    let steps = (r.height().sqrt().ceil() as usize).clamp(8, 32);
    for run in points.split(|p| !p.y.is_finite()) {
        if run.len() < 2 {
            continue;
        }
        let line = smooth_curve(run, steps);
        let mut mesh = Mesh::default();
        mesh.reserve_vertices(2 * line.len());
        mesh.reserve_triangles(2 * (line.len() - 1));
        for (i, &p) in line.iter().enumerate() {
            mesh.colored_vertex(p, fill);
            mesh.colored_vertex(pos2(p.x, r.bottom()), fill);
            let k = 2 * i as u32;
            if i > 0 {
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k, k - 1, k + 1);
            }
        }
        paint.add(mesh);
        paint.line(line, stroke);
    }
}

// Monotone cubic Hermite interpolation for equally spaced readings. The harmonic
// mean limits the slope on steep transitions, and turns have a flat tangent.
fn smooth_curve(points: &[Pos2], steps: usize) -> Vec<Pos2> {
    let mut line = Vec::with_capacity(1 + steps * (points.len() - 1));
    line.push(points[0]);
    let mut start = points[1].y - points[0].y;
    for (i, pair) in points.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let delta = b.y - a.y;
        let end = match points.get(i + 2).map(|p| p.y - b.y) {
            Some(next) if delta * next > 0. => 2. * delta * next / (delta + next),
            Some(_) => 0.,
            None => delta,
        };
        if start != delta || end != delta {
            for step in 1..steps {
                let t = step as f32 / steps as f32;
                let y = a.y
                    + delta * t * t * (3. - 2. * t)
                    + t * (1. - t) * ((1. - t) * start - t * end);
                line.push(pos2(egui::lerp(a.x..=b.x, t), y));
            }
        }
        line.push(b);
        start = end;
    }
    line
}

fn graph(ui: &Ui, r: Rect, index: usize, history: &History, large: bool) -> f32 {
    let c = METRICS[index];
    let paint = ui.painter();
    let max = if index == 3 {
        history
            .points
            .iter()
            .map(|p| p[index])
            .filter(|v| v.is_finite())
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
    let points: Vec<_> = history
        .points
        .iter()
        .rev()
        .enumerate()
        .map(|(i, p)| {
            let y = if p[index].is_finite() {
                r.bottom() - r.height() * p[index].clamp(0., max) / max
            } else {
                f32::NAN
            };
            pos2(r.right() - r.width() * i as f32 / 59., y)
        })
        .collect();
    let stroke = Stroke::new(if large { 1.6 } else { 1_f32 }, c);
    paint_curve(&paint.with_clip_rect(r), r, &points, stroke, 0.18);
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
        if let Some(i) = selected {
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

#[cfg(test)]
mod tests {
    use super::*;

    // Measure the painted line in logical pixels, independently of its tessellation.
    fn spark_lines(values: &[f32], width: f32) -> Vec<Vec<Pos2>> {
        let mut history = History::default();
        history.points.extend(values.iter().map(|&v| [v; 4]));
        painted_lines(|ui| spark(ui, rect(0., 0., width, 20.), 0, &history))
    }

    fn painted_lines(draw: impl Fn(&Ui)) -> Vec<Vec<Pos2>> {
        let frame = Context::default().run(RawInput::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                draw(ui);
            });
        });
        frame
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                Shape::LineSegment { points, stroke } if stroke.color != DIVIDER => {
                    Some(points.to_vec())
                }
                Shape::Path(path) if !path.closed => Some(path.points),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn performance_rounds_peaks_on_both_the_main_chart_and_the_previews() {
        let mut history = History::default();
        history.points.extend([[0.; 4], [80.; 4], [0.; 4]]);
        for (large, width, height, peak_x, peak_y, offset, chord_y) in [
            (true, 944., 400., 928., 80., 4., 160.),
            (false, 59., 40., 58., 8., 0.25, 16.),
        ] {
            let lines = painted_lines(|ui| {
                graph(ui, rect(0., 0., width, height), 0, &history, large);
            });
            assert_eq!(height_at(&lines, peak_x), Some(peak_y));
            for x in [peak_x - offset, peak_x + offset] {
                let y = height_at(&lines, x).unwrap();
                assert!(
                    (peak_y..chord_y).contains(&y),
                    "large={large}, x={x}, y={y}"
                );
            }
        }
    }

    #[test]
    fn performance_network_leaves_missing_samples_out_of_the_scale_and_line() {
        for missing in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut history = History::default();
            for value in [1., 2.5, missing, 1., 1.5] {
                history.points.push_back([0., 0., 0., value]);
            }
            let lines = painted_lines(|ui| {
                let max = graph(ui, rect(0., 0., 590., 120.), 3, &history, true);
                assert_eq!(max, 3.);
            });
            // Five readings occupy the rightmost five of 60 slots.
            assert_eq!(height_at(&lines, 540.), None);
            assert_eq!(height_at(&lines, 560.), Some(20.));
            assert_eq!(height_at(&lines, 570.), None);
            assert_eq!(height_at(&lines, 590.), Some(60.));
        }
    }

    #[test]
    fn performance_keeps_the_network_baseline_visible_at_zero_traffic() {
        let mut history = History::default();
        history.points.extend([[0.; 4]; 2]);
        let lines = painted_lines(|ui| {
            let max = graph(ui, rect(0., 0., 590., 120.), 3, &history, true);
            assert_eq!(max, 1.);
        });
        assert_eq!(height_at(&lines, 585.), Some(120.));
    }

    fn height_at(lines: &[Vec<Pos2>], x: f32) -> Option<f32> {
        lines
            .iter()
            .flat_map(|line| line.windows(2))
            .find_map(|pair| {
                let (a, b) = (pair[0], pair[1]);
                (a.x.min(b.x)..=a.x.max(b.x))
                    .contains(&x)
                    .then(|| egui::remap(x, a.x..=b.x, a.y..=b.y))
            })
    }

    #[test]
    fn spark_rounds_both_sides_of_a_peak_without_lowering_it() {
        let lines = spark_lines(&[0., 15., 0.], 16.);
        assert_eq!(height_at(&lines, 8.), Some(3.));
        for x in [6., 10.] {
            let y = height_at(&lines, x).unwrap();
            // A straight flank is 3 + 15/4 pixels from the top here.
            assert!(
                (3.0..6.75).contains(&y),
                "sharp or overshooting peak at {x}, y={y}"
            );
        }
    }

    #[test]
    fn spark_preserves_plateaus_and_gaps_in_the_latest_32_samples() {
        let mut values = [0.; 33];
        values[0] = 100.; // Outside the visible range.
        values[1..8].copy_from_slice(&[0., 15., 15., 0., f32::NAN, 9., f32::NAN]);
        let lines = spark_lines(&values, 248.);
        assert_eq!(height_at(&lines, 0.), Some(18.));
        assert_eq!(height_at(&lines, 12.), Some(3.));
        for x in [32., 40., 48.] {
            assert_eq!(height_at(&lines, x), None);
        }
        assert_eq!(height_at(&lines, 248.), Some(18.));
        assert!(lines.iter().flatten().all(|p| (3.0..=18.).contains(&p.y)));
    }

    #[test]
    fn spark_keeps_a_shallow_rise_between_steep_climbs_monotone() {
        let lines = spark_lines(&[0., 7., 7.25, 15.], 24.);
        let mut y = height_at(&lines, 8.).unwrap();
        assert_eq!(y, 11.);
        for x in 9..=16 {
            let next = height_at(&lines, x as f32).unwrap();
            assert!(next <= y);
            y = next;
        }
        assert_eq!(y, 10.75);
    }
}
