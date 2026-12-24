use super::*;
use metrics::power::{Kind, Span};

fn duration(t: &Text, seconds: u64, precise: bool) -> String {
    let values = [seconds / 3600, seconds / 60 % 60, seconds % 60];
    values
        .into_iter()
        .zip(&t.time_units)
        .enumerate()
        .filter(|(i, (n, _))| *n > 0 && (precise || *i < 2 || seconds < 60))
        .map(|(_, (n, unit))| format!("{n} {unit}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn icon(kind: Kind) -> char {
    match kind {
        Kind::Sleep => '\u{e708}',
        Kind::Hibernate => '\u{e823}',
        Kind::Off => '\u{e7e8}',
        Kind::Restart => '\u{e72c}',
        Kind::Unexpected => '\u{e7ba}',
    }
}

// Points occupy the centres of their measurement buckets. Retain the fraction
// inside a bucket so even a short restart has a marker in a monthly view.
pub(super) fn bands(
    ui: &Ui,
    t: &Text,
    r: Rect,
    card: Rect,
    series: &Series,
    pointer: Option<Pos2>,
) -> Option<Span> {
    let dx = r.width() / (series.points.len() - 1) as f32;
    let x = |ts: u64| {
        let slot = ts.saturating_sub(series.start) as f32 / series.step as f32;
        (r.left() + (slot - 0.5) * dx).clamp(r.left(), r.right())
    };
    let mut captions = vec![];
    // Markers are chronological. Use a separate lane when two handles would
    // overlap, including when both times round to the last pixel of the plot.
    let mut lanes = vec![f32::NEG_INFINITY; (r.height() / 22.).floor() as usize];
    let mut markers = vec![];
    let mut hovered = None;
    let mut distance = f32::INFINITY;
    for &event in &series.timeline.events {
        let start = x(event.start);
        let end = x(event.end);
        let width = end - start;
        let center = (start + end) / 2.;
        let small = width < 48.;
        let marker = center.clamp(r.left() + 10., r.right() - 10.);
        let handle = if small {
            lanes
                .iter_mut()
                .enumerate()
                .find(|(_, right)| marker - 10. >= **right)
                .map(|(lane, right)| {
                    *right = marker + 11.;
                    Rect::from_center_size(
                        pos2(marker, r.top() + 11. + lane as f32 * 22.),
                        vec2(20., 20.),
                    )
                })
        } else {
            None
        };
        let color = if event.kind == Kind::Unexpected {
            METRICS[2]
        } else {
            SUB
        };
        let hit = pointer.is_some_and(|p| {
            let near_top = p.y <= r.top() + 23.;
            let idx = (((p.x - r.left()) / dx).round() as usize).min(series.points.len() - 1);
            // Preserve access to measurements in partially occupied time buckets.
            let has_data = series.points[idx].iter().any(|v| v.count > 0);
            if handle.is_some_and(|r| r.contains(p)) {
                distance = -1.;
                return true;
            }
            let d = (p.x - center).abs();
            let inside = (start..end).contains(&p.x);
            if d < distance && inside && (!has_data || near_top) {
                distance = d;
                return true;
            }
            false
        });
        if hit {
            hovered = Some(event);
        }
        let band = rect(start, r.top(), width, r.height());
        fill(
            ui,
            band,
            0,
            Color32::from_rgba_unmultiplied(150, 165, 184, if hit { 46 } else { 26 }),
        );
        ui.painter().vline(
            start,
            r.y_range(),
            Stroke::new(
                if small { 2_f32 } else { 1_f32 },
                color.gamma_multiply(0.55),
            ),
        );
        if width > 3. {
            ui.painter().vline(
                end,
                r.y_range(),
                Stroke::new(1_f32, color.gamma_multiply(0.45)),
            );
        }
        if let Some(handle) = handle {
            markers.push((handle, event.kind, color));
        } else if !small && !hit {
            captions.push((event, band.center(), width));
        }
    }
    for (handle, kind, color) in markers {
        fill(ui, handle, 4, HOVER);
        glyph(ui, handle.center(), icon(kind), 14., color);
    }
    let overlay = pointer.map(|p| match hovered {
        Some(e) => state_rect(r, card, p, e.kind),
        None => metrics_rect(
            r,
            card,
            pos2(r.left() + ((p.x - r.left()) / dx).round() * dx, p.y),
            series.step > 1,
        ),
    });
    for (event, at, width) in captions {
        let name = &t.power_states[event.kind as usize];
        let line = format!("{name}  ·  {}", duration(t, event.end - event.start, false));
        let measure = |s: &str| {
            ui.painter()
                .layout_no_wrap(s.to_owned(), FontId::proportional(14.), SUB)
                .size()
                .x
        };
        let caption = if measure(&line) + 40. < width {
            line.as_str()
        } else if measure(name) + 40. < width {
            name
        } else {
            ""
        };
        let offset = if caption.is_empty() {
            0.
        } else {
            (measure(caption) + 24.) / 2. - 8.
        };
        let anchor = at - vec2(offset, 0.);
        let bounds = Rect::from_center_size(at, vec2(measure(caption) + 32., 24.));
        if overlay.is_some_and(|tip| tip.intersects(bounds)) {
            continue;
        }
        glyph(ui, anchor, icon(event.kind), 16., SUB);
        label(ui, anchor + vec2(16., 0.), LEFT, caption, 14., SUB);
    }
    hovered
}

fn state_rect(r: Rect, card: Rect, p: Pos2, kind: Kind) -> Rect {
    popup_rect(
        r,
        card,
        p,
        316.,
        if kind == Kind::Unexpected { 76. } else { 124. },
    )
}

pub(super) fn popup(ui: &Ui, t: &Text, r: Rect, card: Rect, p: Pos2, event: Span) {
    let paint = ui.painter();
    paint.vline(p.x, r.y_range(), Stroke::new(1_f32, SUB));
    let fault = event.kind == Kind::Unexpected;
    let area = state_rect(r, card, p, event.kind);
    fill(ui, area, 5, SURFACE);
    stroke_box(ui, area, FAINT);
    glyph(
        ui,
        area.min + vec2(21., 20.),
        icon(event.kind),
        16.,
        if fault { METRICS[2] } else { SUB },
    );
    bold(
        ui,
        area.min + vec2(39., 19.),
        &t.power_states[event.kind as usize],
        15.,
    );
    let row = |i: usize, y: f32, text: String, color: Color32| {
        label(
            ui,
            area.min + vec2(14., y),
            LEFT,
            &t.power_times[i],
            13.,
            SUB,
        );
        strong(
            ui,
            pos2(area.right() - 14., area.top() + y),
            RIGHT,
            &text,
            14.,
            color,
        );
    };
    if fault {
        row(3, 52., clock(event.end, 0, true), TEXT);
    } else {
        row(0, 49., clock(event.start, 0, true), TEXT);
        row(1, 73., clock(event.end, 0, true), TEXT);
        row(2, 101., duration(t, event.end - event.start, true), ACCENT);
    }
}
