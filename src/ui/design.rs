use eframe::egui::{
    self, Align, Button, Color32, FontId, Frame, Layout, Margin, Pos2, Rect, Response, RichText,
    Sense, Stroke, Ui, WidgetInfo, WidgetType, lerp, pos2, vec2,
};

use crate::download::Progress;

pub const BACK: Color32 = Color32::from_rgb(20, 19, 23);
pub const RAIL: Color32 = Color32::from_rgb(26, 24, 30);
pub const SURFACE: Color32 = Color32::from_rgb(31, 29, 36);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(39, 36, 44);
pub const FIELD: Color32 = Color32::from_rgb(38, 35, 43);
pub const RULE: Color32 = Color32::from_rgb(60, 54, 65);
pub const TEXT: Color32 = Color32::from_rgb(246, 239, 243);
pub const DIM: Color32 = Color32::from_rgb(186, 173, 183);
pub const ROSE: Color32 = Color32::from_rgb(248, 169, 185);
pub const ROSE_HOVER: Color32 = Color32::from_rgb(255, 194, 207);
pub const ROSE_ACTIVE: Color32 = Color32::from_rgb(230, 144, 163);
pub const ROSE_BG: Color32 = Color32::from_rgb(64, 40, 49);
pub const GREEN: Color32 = Color32::from_rgb(157, 217, 184);
pub const GREEN_BG: Color32 = Color32::from_rgb(31, 51, 41);
pub const RED: Color32 = Color32::from_rgb(255, 172, 166);
pub const RED_BG: Color32 = Color32::from_rgb(59, 34, 37);

pub const ICON_BOX: f32 = 16.0;

pub trait Action {
    fn action(self) -> Self;
}

impl Action for Response {
    fn action(self) -> Self {
        if self.enabled() {
            self.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            self
        }
    }
}

fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        lerp(f32::from(a.r())..=f32::from(b.r()), t).round() as u8,
        lerp(f32::from(a.g())..=f32::from(b.g()), t).round() as u8,
        lerp(f32::from(a.b())..=f32::from(b.b()), t).round() as u8,
        lerp(f32::from(a.a())..=f32::from(b.a()), t).round() as u8,
    )
}

#[derive(Clone, Copy)]
pub enum Icon {
    Music,
    Video,
    Tools,
    Info,
    Folder,
    Download,
    Check,
    Pause,
    Close,
    Refresh,
    External,
    Book,
}

impl Icon {
    /// Draws a 16x16 stroke-matched vector glyph at `origin`.
    pub fn paint(self, ui: &Ui, origin: Pos2, color: Color32) {
        let p = ui.painter();
        let stroke = Stroke::new(1.6_f32, color);
        let at = |x: f32, y: f32| origin + vec2(x, y);
        let line = |points: &[(f32, f32)]| {
            p.add(egui::Shape::line(
                points.iter().map(|&(x, y)| at(x, y)).collect(),
                stroke,
            ));
        };
        let circle = |x: f32, y: f32, r: f32| p.circle_stroke(at(x, y), r, stroke);
        match self {
            Self::Music => {
                line(&[(6.0, 11.8), (6.0, 3.6), (13.2, 2.0), (13.2, 10.2)]);
                p.circle_filled(at(4.1, 12.1), 2.2, color);
                p.circle_filled(at(11.3, 10.5), 2.2, color);
            }
            Self::Video => {
                p.rect_stroke(
                    Rect::from_min_max(at(1.2, 2.8), at(14.8, 13.2)),
                    2.5,
                    stroke,
                );
                p.add(egui::Shape::closed_line(
                    vec![at(6.5, 5.4), at(11.0, 8.0), at(6.5, 10.6)],
                    stroke,
                ));
            }
            Self::Tools => {
                for (y, x) in [(3.4, 5.0), (8.0, 11.0), (12.6, 6.4)] {
                    line(&[(1.5, y), (x - 2.0, y)]);
                    line(&[(x + 2.0, y), (14.5, y)]);
                    circle(x, y, 1.9);
                }
            }
            Self::Info => {
                circle(8.0, 8.0, 6.3);
                p.circle_filled(at(8.0, 4.9), 1.0, color);
                line(&[(8.0, 7.3), (8.0, 11.3)]);
            }
            Self::Folder => {
                line(&[
                    (1.5, 13.0),
                    (1.5, 3.4),
                    (6.2, 3.4),
                    (7.8, 5.2),
                    (14.5, 5.2),
                    (14.5, 13.0),
                    (1.5, 13.0),
                ]);
            }
            Self::Download => {
                line(&[(8.0, 2.0), (8.0, 10.0)]);
                line(&[(4.8, 7.0), (8.0, 10.2), (11.2, 7.0)]);
                line(&[(2.4, 11.2), (2.4, 13.8), (13.6, 13.8), (13.6, 11.2)]);
            }
            Self::Check => {
                circle(8.0, 8.0, 6.3);
                line(&[(5.2, 8.1), (7.2, 10.1), (11.0, 6.2)]);
            }
            Self::Pause => {
                circle(8.0, 8.0, 6.3);
                line(&[(6.4, 5.4), (6.4, 10.6)]);
                line(&[(9.6, 5.4), (9.6, 10.6)]);
            }
            Self::Close => {
                line(&[(4.4, 4.4), (11.6, 11.6)]);
                line(&[(11.6, 4.4), (4.4, 11.6)]);
            }
            Self::Refresh => {
                let mut arc = Vec::with_capacity(13);
                for step in 0..=12 {
                    let angle = (-40.0 + (step as f32) * (290.0 / 12.0)).to_radians();
                    arc.push(at(8.0 + 5.3 * angle.cos(), 8.0 + 5.3 * angle.sin()));
                }
                p.add(egui::Shape::line(arc, stroke));
                line(&[(10.2, 2.2), (12.8, 4.4), (9.6, 5.4)]);
            }
            Self::External => {
                line(&[(8.8, 2.8), (13.2, 2.8), (13.2, 7.2)]);
                line(&[(13.2, 2.8), (7.4, 8.6)]);
                line(&[
                    (6.2, 3.8),
                    (2.8, 3.8),
                    (2.8, 13.2),
                    (12.2, 13.2),
                    (12.2, 9.8),
                ]);
            }
            Self::Book => {
                line(&[
                    (2.0, 3.4),
                    (8.0, 4.6),
                    (14.0, 3.4),
                    (14.0, 12.6),
                    (8.0, 13.8),
                    (2.0, 12.6),
                    (2.0, 3.4),
                ]);
                line(&[(8.0, 4.6), (8.0, 13.8)]);
            }
        }
    }
}

pub fn surface(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    Frame::none()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, RULE))
        .rounding(10.0)
        .inner_margin(Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            content(ui);
        });
}

pub fn pill(ui: &mut Ui, text: &str, color: Color32, bg: Color32, border: Color32) {
    Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(5.0)
        .inner_margin(Margin::symmetric(8.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(color).size(12.0).strong());
        });
}

/// Crisp progress bar with smooth animated interpolation and zero overlapping white-on-pink text.
pub fn progress_bar(
    ui: &mut Ui,
    id_source: impl std::hash::Hash,
    fraction: Option<f32>,
    height: f32,
    fill_color: Color32,
    right_label: Option<(&str, Color32, f32)>,
) {
    let ctx = ui.ctx().clone();
    let id = ui.make_persistent_id(id_source);
    let label_galley = right_label.map(|(text, color, min_w)| {
        let g = ui.fonts(|fonts| {
            fonts.layout_no_wrap(text.to_owned(), FontId::proportional(12.0), color)
        });
        (g, color, min_w)
    });

    let avail_w = ui.available_width();
    let label_space = label_galley
        .as_ref()
        .map_or(0.0, |(g, _, min_w)| g.size().x.max(*min_w) + 10.0);
    let row_h = label_galley
        .as_ref()
        .map_or(height, |(g, _, _)| height.max(g.size().y));
    let (row_rect, _) = ui.allocate_exact_size(vec2(avail_w, row_h), Sense::hover());

    let bar_w = (row_rect.width() - label_space).max(60.0);
    let bar_rect = Rect::from_min_size(
        pos2(row_rect.left(), row_rect.center().y - height * 0.5),
        vec2(bar_w, height),
    );
    let rounding = height * 0.5;
    let painter = ui.painter();

    painter.rect(bar_rect, rounding, FIELD, Stroke::new(1.0_f32, RULE));

    let inner = bar_rect.shrink(1.0);
    if inner.width() > 2.0 && inner.height() > 1.0 {
        if let Some(target) = fraction {
            let clamped = target.clamp(0.0, 1.0);
            let animated = ctx.animate_value_with_time(id, clamped, 0.14);
            if animated > 0.004 {
                let fill_w = (inner.width() * animated).max(inner.height());
                let fill_rect =
                    Rect::from_min_size(inner.min, vec2(fill_w.min(inner.width()), inner.height()));
                painter.rect_filled(fill_rect, rounding, fill_color);
            }
        } else {
            // Smooth indeterminate sweep while checking source or post-processing with FFmpeg.
            let t = (ctx.input(|i| i.time) * 0.85) as f32;
            let cycle = t - t.floor();
            let travel = cycle * 1.32 - 0.32;
            let start = travel.clamp(0.0, 1.0);
            let end = (travel + 0.32).clamp(0.0, 1.0);
            if end > start + 0.01 {
                let x0 = inner.left() + inner.width() * start;
                let x1 = inner.left() + inner.width() * end;
                let sweep = Rect::from_min_max(pos2(x0, inner.top()), pos2(x1, inner.bottom()));
                painter.rect_filled(sweep, rounding, fill_color.gamma_multiply(0.85));
            }
            ctx.request_repaint();
        }
    }

    if let Some((galley, color, _)) = label_galley {
        let x = row_rect.right() - galley.size().x;
        let y = row_rect.center().y - galley.size().y * 0.5;
        painter.galley(pos2(x, y), galley, color);
    }
}

pub fn banner(
    ui: &mut Ui,
    icon: Icon,
    color: Color32,
    bg: Color32,
    text: &str,
    action_ui: impl FnOnce(&mut Ui),
) {
    Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.45)))
        .rounding(8.0)
        .inner_margin(Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(ICON_BOX, ICON_BOX), Sense::hover());
                icon.paint(ui, rect.min, color);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    action_ui(ui);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(text).color(color).size(13.5)).wrap(),
                        );
                    });
                });
            });
        });
}

pub fn nav_button(
    ui: &mut Ui,
    label: &str,
    icon: Icon,
    selected: bool,
    dot_color: Option<Color32>,
) -> Response {
    let size = vec2(ui.available_width(), 38.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.action();
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));

    let hovered = response.hovered();
    let sel_t =
        ui.ctx()
            .animate_bool_with_time(ui.make_persistent_id(("nav-sel", label)), selected, 0.14);
    let hov_t = ui.ctx().animate_bool_with_time(
        ui.make_persistent_id(("nav-hov", label)),
        hovered && !selected,
        0.12,
    );

    let fill = mix_color(mix_color(RAIL, SURFACE_HOVER, hov_t), ROSE_BG, sel_t);
    let stroke_color = mix_color(
        mix_color(Color32::TRANSPARENT, RULE, hov_t),
        ROSE.gamma_multiply(0.45),
        sel_t,
    );
    let painter = ui.painter();
    painter.rect(rect, 7.0, fill, Stroke::new(1.0_f32, stroke_color));

    if sel_t > 0.02 {
        let half_h = (rect.height() * 0.5 - 8.0) * sel_t;
        let bar = Rect::from_min_max(
            pos2(rect.left() + 3.0, rect.center().y - half_h),
            pos2(rect.left() + 6.0, rect.center().y + half_h),
        );
        painter.rect_filled(bar, 1.5, ROSE.gamma_multiply(sel_t));
    }

    let icon_color = mix_color(DIM, ROSE, sel_t.max(hov_t));
    icon.paint(
        ui,
        pos2(rect.left() + 14.0, rect.center().y - ICON_BOX * 0.5),
        icon_color,
    );

    let text_color = mix_color(TEXT, ROSE, sel_t);
    let galley = ui.fonts(|fonts| {
        fonts.layout_no_wrap(label.to_owned(), FontId::proportional(14.0), text_color)
    });
    painter.galley(
        pos2(rect.left() + 38.0, rect.center().y - galley.size().y * 0.5),
        galley,
        text_color,
    );

    if let Some(dot) = dot_color {
        painter.circle_filled(pos2(rect.right() - 13.0, rect.center().y), 3.5, dot);
    }

    response
}

pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, current: &mut T, options: &[(T, &str)]) -> bool {
    let mut changed = false;
    let enabled = ui.is_enabled();
    let labels: Vec<_> = options
        .iter()
        .map(|&(value, label)| {
            let active = *current == value;
            let text_color = if !enabled {
                DIM.gamma_multiply(0.55)
            } else if active {
                ROSE
            } else {
                DIM
            };
            let galley = ui.fonts(|fonts| {
                fonts.layout_no_wrap(label.to_owned(), FontId::proportional(13.0), text_color)
            });
            let width = galley.size().x + 20.0;
            (value, label, active, text_color, galley, width)
        })
        .collect();
    let gap = 2.0_f32;
    let inner_w: f32 =
        labels.iter().map(|l| l.5).sum::<f32>() + gap * (labels.len().saturating_sub(1) as f32);
    let total_w = inner_w + 6.0;
    let track_id = ui.make_persistent_id(
        options
            .iter()
            .map(|(_, label)| *label)
            .collect::<Vec<_>>()
            .join("|"),
    );

    ui.allocate_ui_with_layout(
        vec2(total_w, 31.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            Frame::none()
                .fill(FIELD)
                .stroke(Stroke::new(1.0_f32, RULE))
                .rounding(7.0)
                .inner_margin(Margin::same(3.0))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let mut segments = Vec::with_capacity(labels.len());
                    let mut active_rect = None;
                    ui.horizontal(|ui| {
                        for (value, label, active, text_color, galley, width) in labels {
                            let (rect, response) =
                                ui.allocate_exact_size(vec2(width, 25.0), Sense::click());
                            let response = response.action();
                            response.widget_info(|| {
                                WidgetInfo::selected(
                                    WidgetType::SelectableLabel,
                                    enabled,
                                    active,
                                    label,
                                )
                            });
                            if active {
                                active_rect = Some(rect);
                            }
                            if enabled && response.clicked() && *current != value {
                                *current = value;
                                changed = true;
                            }
                            segments.push((rect, response, active, text_color, galley));
                        }
                    });

                    // Hover fills under the sliding active pill.
                    for (rect, response, active, _, _) in &segments {
                        if !*active && enabled && response.hovered() {
                            ui.painter().rect_filled(*rect, 5.0, SURFACE_HOVER);
                        }
                    }

                    // Smooth sliding active pill.
                    if let Some(target) = active_rect {
                        let anim_x = ui.ctx().animate_value_with_time(
                            track_id.with("x"),
                            target.left(),
                            0.14,
                        );
                        let anim_w = ui.ctx().animate_value_with_time(
                            track_id.with("w"),
                            target.width(),
                            0.14,
                        );
                        let pill_rect = Rect::from_min_size(
                            pos2(anim_x, target.top()),
                            vec2(anim_w, target.height()),
                        );
                        ui.painter().rect(
                            pill_rect,
                            5.0,
                            ROSE_BG,
                            Stroke::new(
                                1.0_f32,
                                ROSE.gamma_multiply(if enabled { 0.6 } else { 0.25 }),
                            ),
                        );
                    }

                    for (rect, _, _, text_color, galley) in segments {
                        ui.painter().galley(
                            pos2(
                                rect.center().x - galley.size().x * 0.5,
                                rect.center().y - galley.size().y * 0.5,
                            ),
                            galley,
                            text_color,
                        );
                    }
                });
        },
    );
    changed
}

pub fn icon_button(ui: &mut Ui, label: &str, icon: Icon, enabled: bool, primary: bool) -> Response {
    icon_button_with_height(
        ui,
        label,
        icon,
        enabled,
        primary,
        if primary { 38.0 } else { 32.0 },
    )
}

pub fn icon_button_with_height(
    ui: &mut Ui,
    label: &str,
    icon: Icon,
    enabled: bool,
    primary: bool,
    height: f32,
) -> Response {
    let effective_enabled = enabled && ui.is_enabled();
    let text_color = if effective_enabled && primary {
        BACK
    } else if effective_enabled {
        TEXT
    } else {
        DIM.gamma_multiply(0.6)
    };
    let galley = ui.fonts(|fonts| {
        fonts.layout_no_wrap(label.to_owned(), FontId::proportional(14.0), text_color)
    });
    let gap = if label.is_empty() { 0.0 } else { 7.0 };
    let pad_x = if label.is_empty() {
        8.0
    } else if primary {
        16.0
    } else {
        12.0
    };
    let content_w = ICON_BOX + gap + galley.size().x;
    let min_w = if primary { 156.0 } else { 0.0 };
    let btn_w = (content_w + pad_x * 2.0).max(min_w);

    let response = ui
        .scope(|ui| {
            let widgets = &mut ui.visuals_mut().widgets;
            if effective_enabled && primary {
                widgets.inactive.weak_bg_fill = ROSE;
                widgets.inactive.bg_stroke = Stroke::new(1.0_f32, ROSE);
                widgets.hovered.weak_bg_fill = ROSE_HOVER;
                widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ROSE_HOVER);
                widgets.active.weak_bg_fill = ROSE_ACTIVE;
                widgets.active.bg_stroke = Stroke::new(1.0_f32, ROSE_ACTIVE);
            } else if !effective_enabled && primary {
                widgets.inactive.weak_bg_fill = FIELD;
                widgets.inactive.bg_stroke = Stroke::new(1.0_f32, RULE);
            }
            ui.add_enabled(
                enabled,
                Button::new("").rounding(7.0).min_size(vec2(btn_w, height)),
            )
            .action()
        })
        .inner;

    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, effective_enabled, label));

    let icon_color = if effective_enabled && primary {
        BACK
    } else if effective_enabled && response.hovered() {
        ROSE
    } else if effective_enabled {
        TEXT
    } else {
        DIM.gamma_multiply(0.5)
    };
    let press_offset = if effective_enabled && response.is_pointer_button_down_on() {
        0.5
    } else {
        0.0
    };
    let start_x = response.rect.center().x - content_w * 0.5;
    icon.paint(
        ui,
        pos2(
            start_x,
            response.rect.center().y - ICON_BOX * 0.5 + press_offset,
        ),
        icon_color,
    );
    if !label.is_empty() {
        ui.painter().galley(
            pos2(
                start_x + ICON_BOX + gap,
                response.rect.center().y - galley.size().y * 0.5 + press_offset,
            ),
            galley,
            text_color,
        );
    }
    response
}

pub fn path_row(
    ui: &mut Ui,
    path_text: &str,
    hover_text: &str,
    missing: bool,
    button_label: &str,
    button_enabled: bool,
    open_enabled: bool,
) -> (Response, Option<Response>) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 34.0),
        Layout::right_to_left(Align::Center),
        |ui| {
            let browse = icon_button(ui, button_label, Icon::Folder, button_enabled, false);
            let open = open_enabled.then(|| {
                icon_button_with_height(ui, "", Icon::External, true, false, 32.0)
                    .on_hover_text("Open folder in Explorer")
            });
            let box_width = ui.available_width().max(80.0);
            let border = if missing {
                RED.gamma_multiply(0.65)
            } else {
                RULE
            };
            let text_color = if missing { RED } else { DIM };
            Frame::none()
                .fill(FIELD)
                .stroke(Stroke::new(1.0_f32, border))
                .rounding(7.0)
                .inner_margin(Margin::symmetric(12.0, 6.0))
                .show(ui, |ui| {
                    ui.set_width((box_width - 24.0).max(40.0));
                    ui.set_height(18.0);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(path_text).color(text_color)).truncate(),
                        )
                        .on_hover_text(hover_text);
                    });
                });
            (browse, open)
        },
    )
    .inner
}

fn counted(count: usize, suffix: &str) -> Option<String> {
    (count > 0).then(|| {
        format!(
            "{count} {} {suffix}",
            if count == 1 { "file" } else { "files" }
        )
    })
}

pub fn summary(progress: &Progress) -> [Option<String>; 3] {
    let saved = counted(progress.added, "saved").map(|label| {
        if progress.saved_bytes > 0 {
            format!(
                "{label} ({})",
                crate::storage::format_bytes(progress.saved_bytes)
            )
        } else {
            label
        }
    });
    [
        saved,
        counted(progress.skipped, "already present"),
        counted(progress.failed, "failed"),
    ]
}

pub fn about(
    ui: &mut Ui,
    mark: egui::TextureId,
    updates: impl FnOnce(&mut Ui),
    storage_info: impl FnOnce(&mut Ui),
) {
    surface(ui, |ui| {
        ui.horizontal(|ui| {
            Frame::none()
                .fill(RAIL)
                .stroke(Stroke::new(1.0_f32, RULE))
                .rounding(14.0)
                .inner_margin(Margin::same(6.0))
                .show(ui, |ui| {
                    ui.image((mark, vec2(64.0, 64.0)));
                });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("YT Rust Downloader").size(28.0).strong());
                ui.label(
                    RichText::new("YouTube music and video downloader for Windows")
                        .color(DIM)
                        .size(13.5),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    pill(
                        ui,
                        concat!("v", env!("CARGO_PKG_VERSION")),
                        ROSE,
                        ROSE_BG,
                        ROSE.gamma_multiply(0.45),
                    );
                    pill(ui, "Windows x64", DIM, FIELD, RULE);
                    pill(ui, "MIT License", DIM, FIELD, RULE);
                    ui.add_space(4.0);
                    ui.label(RichText::new("Maintained by").color(DIM).size(13.0));
                    ui.hyperlink_to(
                        RichText::new("Biraj Sarkar").size(13.0).color(ROSE),
                        "https://github.com/Biraj2004",
                    )
                    .action();
                });
            });
        });
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if icon_button(ui, "Project on GitHub", Icon::External, true, true).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://github.com/Biraj2004/yt-rust-downloader",
                ));
            }
            if icon_button(ui, "Website", Icon::External, true, false).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://biraj2004.github.io/yt-rust-downloader/",
                ));
            }
            if icon_button(ui, "User guide", Icon::Book, true, false).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://github.com/Biraj2004/yt-rust-downloader/blob/main/guide/USAGE.md",
                ));
            }
            if icon_button(ui, "Releases", Icon::Download, true, false).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://github.com/Biraj2004/yt-rust-downloader/releases",
                ));
            }
            if icon_button(ui, "MIT license", Icon::Info, true, false).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://github.com/Biraj2004/yt-rust-downloader/blob/main/LICENSE",
                ));
            }
            if icon_button(ui, "Report an issue", Icon::Info, true, false)
                .on_hover_text("Open GitHub Issues to report a bug or request a feature.")
                .clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://github.com/Biraj2004/yt-rust-downloader/issues/new/choose",
                ));
            }
        });
    });

    ui.add_space(12.0);
    updates(ui);
    ui.add_space(12.0);
    storage_info(ui);
    ui.add_space(12.0);

    ui.label(RichText::new("Credits").size(20.0).strong());
    ui.add_space(7.0);

    const ENGINE: [(&str, &str, &str); 5] = [
        (
            "yt-dlp",
            "Media & playlist retrieval engine",
            "https://github.com/yt-dlp/yt-dlp",
        ),
        (
            "FFmpeg & FFprobe",
            "Media conversion, muxing & tagging",
            "https://ffmpeg.org/",
        ),
        (
            "Gyan Doshi",
            "Verified Windows FFmpeg builds",
            "https://www.gyan.dev/ffmpeg/builds/",
        ),
        (
            "Deno",
            "Primary YouTube JS runtime (>= v2.3)",
            "https://github.com/denoland/deno",
        ),
        (
            "Node.js",
            "Fallback YouTube JS runtime (>= v22)",
            "https://nodejs.org/",
        ),
    ];
    const DESIGN: [(&str, &str, &str); 5] = [
        (
            "ytm-rs",
            "by grapedjuice · Native Rust & egui direction",
            "https://github.com/grapedjuice/ytm-rs",
        ),
        (
            "Seal",
            "by JunkFood02 · Media downloader UX inspiration",
            "https://github.com/JunkFood02/Seal",
        ),
        (
            "simple-ytmusic-downloader",
            "by Biraj Sarkar · Earlier downloader project",
            "https://github.com/Biraj2004/simple-ytmusic-downloader",
        ),
        (
            "egui / eframe",
            "by Emil Ernerfeldt · Immediate-mode Rust UI",
            "https://github.com/emilk/egui",
        ),
        (
            "Inno Setup",
            "by Jordan Russell · Per-user Windows installer",
            "https://jrsoftware.org/isinfo.php",
        ),
    ];

    if ui.available_width() >= 600.0 {
        ui.columns(2, |cols| {
            credits_card(&mut cols[0], "Media tools", &ENGINE);
            credits_card(&mut cols[1], "Design & interface", &DESIGN);
        });
    } else {
        credits_card(ui, "Media tools", &ENGINE);
        ui.add_space(10.0);
        credits_card(ui, "Design & interface", &DESIGN);
    }
}

fn credits_card(ui: &mut Ui, heading: &str, projects: &[(&str, &str, &str)]) {
    surface(ui, |ui| {
        ui.label(RichText::new(heading).color(ROSE).strong().size(13.5));
        ui.add_space(6.0);
        for &(name, detail, url) in projects {
            credit_row(ui, name, detail, url);
            ui.add_space(4.0);
        }
    });
}

fn truncated_line(
    ui: &Ui,
    text: &str,
    size: f32,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(FontId::proportional(size), color),
    );
    job.wrap = egui::text::TextWrapping {
        max_width,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.fonts(|fonts| fonts.layout_job(job))
}

fn credit_row(ui: &mut Ui, name: &str, detail: &str, url: &str) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 46.0), Sense::click());
    let response = response.action();
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Link, true, name));
    let hovered = response.hovered();
    let hov_t =
        ui.ctx()
            .animate_bool_with_time(ui.make_persistent_id(("credit-hov", name)), hovered, 0.12);

    ui.painter().rect(
        rect,
        7.0,
        mix_color(FIELD, SURFACE_HOVER, hov_t),
        Stroke::new(1.0_f32, mix_color(RULE, DIM.gamma_multiply(0.55), hov_t)),
    );

    let max_text_width = (rect.width() - 44.0).max(40.0);
    let name_color = mix_color(TEXT, ROSE, hov_t);
    let name_galley = truncated_line(ui, name, 13.5, name_color, max_text_width);
    let detail_galley = truncated_line(ui, detail, 12.0, DIM, max_text_width);

    let text_x = rect.left() + 11.0;
    let total_h = name_galley.size().y + 2.0 + detail_galley.size().y;
    let top_y = rect.center().y - total_h * 0.5;
    ui.painter()
        .galley(pos2(text_x, top_y), name_galley, name_color);
    ui.painter()
        .galley(pos2(text_x, top_y + 18.0), detail_galley, DIM);

    Icon::External.paint(
        ui,
        pos2(rect.right() - 26.0, rect.center().y - ICON_BOX * 0.5),
        mix_color(DIM, ROSE, hov_t),
    );

    if response.on_hover_text(url).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_handles_all_count_combinations() {
        assert_eq!(summary(&Progress::default()), [None, None, None]);

        let one_saved = Progress {
            added: 1,
            ..Progress::default()
        };
        assert_eq!(
            summary(&one_saved),
            [Some("1 file saved".into()), None, None]
        );

        let multi_saved_and_skipped = Progress {
            added: 3,
            skipped: 1,
            ..Progress::default()
        };
        assert_eq!(
            summary(&multi_saved_and_skipped),
            [
                Some("3 files saved".into()),
                Some("1 file already present".into()),
                None
            ]
        );

        let skipped_and_failed = Progress {
            skipped: 2,
            failed: 1,
            ..Progress::default()
        };
        assert_eq!(
            summary(&skipped_and_failed),
            [
                None,
                Some("2 files already present".into()),
                Some("1 file failed".into())
            ]
        );
    }
}
