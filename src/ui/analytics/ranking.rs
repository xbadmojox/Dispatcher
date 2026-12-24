use super::*;

#[derive(Default)]
pub(super) struct Ranking {
    pub visible: bool,
    pub metric: usize,
    pub reset_scroll: bool,
    pub(super) peak: bool,
    ascending: bool,
}

pub(super) fn link(ui: &Ui, id: &str, r: Rect, icon: char, text: &str) -> bool {
    fill(ui, r, 4, SURFACE);
    let response = button(ui, id, r).on_hover_cursor(CursorIcon::PointingHand);
    stroke_box(ui, r, if response.has_focus() { TEXT } else { ACCENT });
    glyph(ui, r.left_center() + vec2(18., 0.), icon, 14., ACCENT);
    strong(ui, r.center() + vec2(11., -1.), CENTER, text, 14., ACCENT);
    response.clicked()
}

impl Ranking {
    pub fn controls(&mut self, ui: &Ui, t: &Text, x: f32, y: f32) {
        if link(
            ui,
            "rank-back",
            rect(x, y, 126., 34.),
            '\u{e72b}',
            &t.back_chart,
        ) {
            self.visible = false;
            ui.ctx().request_repaint();
        }
        let mean = option(
            ui,
            "rank-mean",
            rect(x + 138., y, 104., 34.),
            &t.mean,
            !self.peak,
            true,
        );
        let peak = option(
            ui,
            "rank-peak",
            rect(x + 250., y, 78., 34.),
            &t.peak,
            self.peak,
            true,
        );
        if (mean || peak) && peak != self.peak {
            self.peak = peak;
            self.reset_scroll = true;
            ui.ctx().request_repaint();
        }
    }

    fn amount(&self, stats: &[Stat; 4]) -> u64 {
        let v = stats[self.metric];
        // All apps share one denominator: recorded machine seconds, including app downtime.
        if self.peak { v.peak } else { v.sum }
    }

    pub fn table(&mut self, ui: &mut Ui, t: &Text, card: Rect, data: &Series) -> Option<String> {
        let x = card.left();
        let y = card.top();
        bold(
            ui,
            pos2(x + 14., y + 17.),
            &format!("{} ({})", t.top_apps, data.apps.len()),
            17.,
        );
        label(
            ui,
            pos2(card.right() - 14., y + 17.),
            RIGHT,
            if self.peak {
                &t.rank_peak
            } else {
                &t.rank_mean
            },
            13.,
            SUB,
        );
        let header = rect(x, y + 36., card.width(), 36.);
        fill(ui, header, 0, HOVER);
        let width = card.width() - SCROLL_SPACE;
        let numeric = (width * 0.165).min(212.);
        let first = x + width - 4. * numeric;
        let column = |i: usize, row: Rect| {
            rect(first + i as f32 * numeric, row.top(), numeric, row.height())
        };
        strong(ui, pos2(x + 40., header.center().y), RIGHT, "#", 13., SUB);
        strong(
            ui,
            pos2(x + 54., header.center().y),
            LEFT,
            &t.name,
            14.,
            SUB,
        );
        for (i, name) in t.metrics.iter().enumerate() {
            let r = column(i, header);
            let b = button(ui, ("rank-sort", i), r).on_hover_cursor(CursorIcon::PointingHand);
            if b.clicked() {
                self.ascending = self.metric == i && !self.ascending;
                self.metric = i;
                self.reset_scroll = true;
                ui.ctx().request_repaint();
            }
            let active = self.metric == i;
            let color = if active { METRICS[i] } else { SUB };
            strong(
                ui,
                r.right_center() - vec2(29., 0.),
                RIGHT,
                name,
                14.,
                color,
            );
            if active {
                glyph(
                    ui,
                    r.right_center() - vec2(13., 0.),
                    if self.ascending {
                        '\u{e70e}'
                    } else {
                        '\u{e70d}'
                    },
                    11.,
                    color,
                );
            }
        }
        let mut rows: Vec<_> = data.apps.iter().collect();
        rows.sort_unstable_by(|(a, left), (b, right)| {
            let present = |stats: &[Stat; 4]| stats[self.metric].count > 0;
            present(right)
                .cmp(&present(left))
                .then_with(|| {
                    let desc = self.amount(right).cmp(&self.amount(left));
                    if self.ascending { desc.reverse() } else { desc }
                })
                .then_with(|| a.cmp(b))
        });
        let max = rows
            .iter()
            .map(|(_, stats)| self.amount(stats))
            .max()
            .unwrap_or(0);
        let body = Rect::from_min_max(header.left_bottom(), card.max);
        let mut child = ui.new_child(UiBuilder::new().max_rect(body));
        child.set_clip_rect(body);
        let mut scroll = ScrollArea::vertical()
            .id_salt("ranking")
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.reset_scroll) {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        let mut selected = None;
        scroll.show_rows(&mut child, 34., rows.len(), |ui, range| {
            for index in range {
                let (name, stats) = rows[index];
                let (_, r) = ui.allocate_space(vec2(width, 34.));
                let b = button(ui, ("rank-app", name), r).on_hover_cursor(CursorIcon::PointingHand);
                if b.clicked() {
                    selected = Some(name.clone());
                }
                b.on_hover_text(format!("{} · {name}", t.open_chart));
                ui.painter()
                    .hline(r.x_range(), r.bottom() - 1., Stroke::new(1_f32, DIVIDER));
                label(ui, pos2(x + 40., r.center().y), RIGHT, index + 1, 13., SUB);
                table::cell_text(
                    ui,
                    rect(x + 54., r.top(), first - x - 66., r.height()),
                    name,
                    false,
                    TEXT,
                );
                if max > 0 {
                    let mut bar = column(self.metric, r).shrink2(vec2(2., 3.));
                    bar.set_width(bar.width() * self.amount(stats) as f32 / max as f32);
                    fill(ui, bar, 2, METRICS[self.metric].gamma_multiply(0.16));
                }
                for (i, mut v) in stats.iter().copied().enumerate() {
                    if v.count > 0 && !self.peak {
                        v.count = data.recorded;
                    }
                    table::cell_text(
                        ui,
                        column(i, r).shrink2(vec2(11., 0.)),
                        &value(t, i, false, v, self.peak),
                        true,
                        TEXT,
                    );
                }
            }
        });
        selected
    }
}
