use eframe::egui::{
    self, Align2, Color32, FontFamily, FontId, Rect, Response, RichText, Sense, Ui, pos2, vec2,
};

pub(super) fn weight(name: &'static str) -> FontFamily {
    FontFamily::Name(name.into())
}

pub(super) fn heading(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(weight("Bold")).size(size)
}

pub(super) fn semibold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(weight("Semibold")).size(size)
}

pub(super) fn paint_glyph(ui: &Ui, glyph: &str, rect: Rect, size: f32, color: Color32) {
    let center = rect.center();
    match glyph {
        "▶" | "◀◀" | "▶▶" => {
            let double = glyph != "▶";
            let direction = if glyph == "◀◀" { -1.0 } else { 1.0 };
            let half = size * if double { 0.24 } else { 0.36 };
            for offset in if double {
                &[-0.23, 0.23][..]
            } else {
                &[0.0][..]
            } {
                let x = center.x + offset * size;
                ui.painter().add(egui::Shape::convex_polygon(
                    vec![
                        pos2(x - direction * half, center.y - half),
                        pos2(x + direction * half, center.y),
                        pos2(x - direction * half, center.y + half),
                    ],
                    color,
                    egui::Stroke::NONE,
                ));
            }
        }
        "Ⅱ" => {
            for direction in [-1.0, 1.0] {
                ui.painter().rect_filled(
                    Rect::from_center_size(
                        center + vec2(size * 0.22 * direction, 0.0),
                        vec2(size * 0.31, size),
                    ),
                    2,
                    color,
                );
            }
        }
        _ => {
            let family = if glyph
                .chars()
                .next()
                .is_some_and(|c| ('\u{e000}'..='\u{f8ff}').contains(&c))
            {
                weight("Icons")
            } else {
                FontFamily::Proportional
            };
            ui.painter().text(
                center,
                Align2::CENTER_CENTER,
                glyph,
                FontId::new(size, family),
                color,
            );
        }
    }
}

pub(super) fn icon_at(
    ui: &Ui,
    bounds: Rect,
    glyph: &str,
    face: f32,
    label: &str,
    enabled: bool,
) -> Response {
    let response = icon_hit(ui, bounds, label, enabled);
    paint_glyph(
        ui,
        glyph,
        bounds,
        face,
        ui.visuals()
            .text_color()
            .gamma_multiply(if enabled { 1.0 } else { 0.38 }),
    );
    response
}

pub(super) fn icon_hit(ui: &Ui, bounds: Rect, label: &str, enabled: bool) -> Response {
    let response = ui.interact(
        bounds,
        ui.id().with(label),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let palette = ui.visuals();
    if enabled && (response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(
            bounds,
            bounds.height() / 2.0,
            palette.widgets.hovered.weak_bg_fill,
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    response.on_hover_text(label)
}

pub(super) fn gradient(ui: &Ui, bounds: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(bounds.left_top(), top);
    mesh.colored_vertex(bounds.right_top(), top);
    mesh.colored_vertex(bounds.left_bottom(), bottom);
    mesh.colored_vertex(bounds.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(2, 1, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

pub(super) fn slider(
    ui: &mut Ui,
    value: &mut f64,
    end: f64,
    compact: bool,
    enabled: bool,
    label: &str,
) -> Response {
    let width = ui.available_width();
    let height = if compact { 13.0 } else { 24.0 };
    let response = ui
        .scope(|ui| {
            ui.set_opacity(0.0);
            ui.spacing_mut().slider_width = width;
            ui.spacing_mut().interact_size.y = height;
            ui.add_enabled(
                enabled,
                egui::Slider::new(value, 0.0..=end.max(0.001)).show_value(false),
            )
        })
        .inner;
    let bounds = response.rect;
    let row = Rect::from_center_size(
        bounds.center(),
        vec2(width, if compact { 3.0 } else { 6.0 }),
    );
    let color = ui.visuals().text_color();
    ui.painter().rect_filled(row, 3, color.gamma_multiply(0.18));
    let fraction = if end > 0.0 {
        (*value / end).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let filled = Rect::from_min_max(row.min, pos2(row.left() + width * fraction, row.bottom()));
    ui.painter()
        .rect_filled(filled, 3, color.gamma_multiply(0.85));
    if enabled && !compact && width >= 20.0 {
        let x = (row.left() + width * fraction).clamp(row.left() + 10.0, row.right() - 10.0);
        ui.painter().rect_filled(
            Rect::from_center_size(pos2(x, row.center().y), vec2(20.0, 16.0)),
            8,
            color,
        );
    }
    response.on_hover_text(label)
}

pub(super) fn segments<T: Copy + PartialEq>(
    ui: &mut Ui,
    selected: &mut T,
    options: &[(T, &str)],
    accent: Color32,
) {
    let neutral = ui.visuals().widgets.inactive.bg_fill;
    egui::Frame::new()
        .fill(neutral)
        .corner_radius(6)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for &(value, label) in options {
                    let mut text = semibold(label, 13.0);
                    let picked = *selected == value;
                    if picked {
                        text = text.color(Color32::WHITE);
                    }
                    let button = egui::Button::new(text)
                        .min_size(vec2(0.0, 24.0))
                        .fill(if picked { accent } else { neutral })
                        .stroke(egui::Stroke::NONE);
                    if ui.add(button).clicked() {
                        *selected = value;
                    }
                }
            });
        });
}

pub(super) fn setting(ui: &mut Ui, title: &str, detail: &str, controls: impl FnOnce(&mut Ui)) {
    let (bounds, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
    let right = (bounds.width() * 0.46).min(248.0);
    let text = Rect::from_min_max(bounds.min + vec2(16.0, 7.0), bounds.max - vec2(right, 2.0));
    {
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(text));
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.add(egui::Label::new(RichText::new(title).size(14.0)).truncate());
        ui.add(egui::Label::new(RichText::new(detail).size(12.0).weak()).truncate());
    }
    let control = Rect::from_min_max(
        egui::pos2(text.right(), bounds.top()),
        bounds.max - vec2(16.0, 0.0),
    );
    controls(
        &mut ui.new_child(
            egui::UiBuilder::new()
                .max_rect(control)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        ),
    );
    ui.painter().line_segment(
        [
            bounds.left_bottom() + vec2(16.0, 0.0),
            bounds.right_bottom(),
        ],
        egui::Stroke::new(0.7_f32, ui.visuals().text_color().gamma_multiply(0.10)),
    );
}

pub(super) fn switch(ui: &mut Ui, value: &mut bool, label: &str, accent: Color32) {
    let (rect, response) = ui.allocate_exact_size(vec2(54.0, 24.0), Sense::click());
    if response.clicked() {
        *value = !*value;
    }
    let tone = if *value {
        accent
    } else if ui.visuals().dark_mode {
        Color32::from_gray(82)
    } else {
        Color32::from_gray(207)
    };
    ui.painter().rect_filled(rect, 12, tone);
    let x = if *value {
        rect.right() - 18.0
    } else {
        rect.left() + 18.0
    };
    let thumb = Rect::from_center_size(pos2(x, rect.center().y), vec2(32.0, 20.0));
    ui.painter().rect(
        thumb,
        10,
        Color32::WHITE,
        egui::Stroke::new(0.5_f32, Color32::from_black_alpha(65)),
        egui::StrokeKind::Outside,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *value, label)
    });
}
