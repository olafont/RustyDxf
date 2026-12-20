// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 art-tech

//! The cards around the view: the browser at the left, the bar along the
//! bottom, the view toolbar above it and the orientation widget.

use super::{
    BOTTOM_H, GAP, IconColors, PANEL_W, TOOLBAR_H, VIEW_INSET_TOP, card, coordinate_digits,
    divider, elided, icon_button, menu_command, paint_text, tip,
};
use crate::app::ViewerApp;
use crate::commands::Cmd;
use crate::icons::{self, Icon};
use crate::theme;
use egui::{Align, Color32, Id, Layout, Order, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

const HEADER_H: f32 = 32.0;
const ROW_H: f32 = 26.0;

/// The header of a panel: a grip, the title in bold, then the panel's own
/// buttons at the right. Returns the grip's response.
fn panel_header(
    ui: &mut Ui,
    title: &str,
    height: f32,
    movable: bool,
    buttons: impl FnOnce(&mut Ui),
) -> egui::Response {
    let p = theme::of(ui);
    let mut grip = None;
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), height),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_height(height);
            ui.add_space(5.0);
            let sense = if movable {
                Sense::drag()
            } else {
                Sense::hover()
            };
            let (rect, response) = ui.allocate_exact_size(vec2(18.0, 22.0), sense);
            let color = if movable && (response.hovered() || response.dragged()) {
                p.text
            } else {
                p.weak
            };
            icons::paint(
                ui.painter(),
                rect.shrink2(vec2(2.0, 4.0)),
                Icon::Grip,
                color,
                None,
            );
            grip = Some(response);
            ui.add_space(3.0);
            super::text(ui, title, theme::semibold(theme::LARGE), p.text);
            buttons(ui);
        },
    );
    grip.expect("the header was laid out")
}

/// The browser: a tree of the drawing and its layers, each with an eye.
pub fn browser(app: &mut ViewerApp, ctx: &egui::Context, view: Rect) {
    if !app.chrome.show_browser {
        return;
    }
    let home = pos2(view.left() + GAP, view.top() + VIEW_INSET_TOP);
    let floor = view.bottom() - (GAP + BOTTOM_H + GAP);
    // Keep the panel inside the view, under the ribbon.
    let reach = vec2(
        (view.right() - GAP - PANEL_W - home.x).max(0.0),
        (floor - HEADER_H - 2.0 - home.y).max(0.0),
    );
    app.chrome.browser_offset = app.chrome.browser_offset.clamp(Vec2::ZERO, reach);
    let pos = home + app.chrome.browser_offset;
    let tree_room = (floor - pos.y - HEADER_H - 10.0).max(ROW_H);

    card(ctx, "browser", pos, PANEL_W, None, |ui| {
        let colors = IconColors::card(ui);
        let collapsed = app.chrome.browser_collapsed;
        let grip = panel_header(ui, "Browser", HEADER_H, true, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(5.0);
                let fold = if collapsed {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronUp
                };
                let fold = icon_button(ui, fold, 22.0, 14.0, colors, false);
                let hint = if collapsed {
                    "Expand the browser"
                } else {
                    "Collapse the browser to its header"
                };
                if tip(fold, hint).clicked() {
                    app.chrome.browser_collapsed = !collapsed;
                }
                let more = icon_button(ui, Icon::Dots, 22.0, 14.0, colors, false);
                egui::Popup::menu(&more).show(|ui| {
                    ui.set_min_width(160.0);
                    for cmd in [Cmd::LayersAll, Cmd::LayersNone, Cmd::LayersInvert] {
                        menu_command(app, ui, cmd, cmd.name(), "");
                    }
                    menu_command(app, ui, Cmd::LayersReset, "File Defaults", "");
                    ui.separator();
                    menu_command(app, ui, Cmd::ResetPanels, "Reset Position", "");
                    menu_command(app, ui, Cmd::ToggleBrowser, "Hide Browser", "");
                });
                tip(more, "Browser options");
            });
        });
        if grip.dragged() {
            app.chrome.browser_offset += grip.drag_delta();
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if grip.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if !app.chrome.browser_collapsed {
            tree(app, ui, tree_room);
            ui.add_space(5.0);
        }
    });
}

enum Row {
    Root,
    Folder,
    Layer(usize),
}

fn tree(app: &mut ViewerApp, ui: &mut Ui, room: f32) {
    let p = theme::of(ui);
    let Some(index) = app.active.filter(|i| *i < app.docs.len()) else {
        ui.horizontal(|ui| {
            ui.set_height(ROW_H);
            ui.add_space(12.0);
            super::text(ui, "No drawing open", theme::regular(theme::MEDIUM), p.weak);
        });
        return;
    };
    let root_open = app.chrome.tree_root_open;
    let layers_open = app.chrome.tree_layers_open;
    let drawing = app.docs[index].drawing.clone();
    let layer_count = drawing.layers.len();
    let rows = 1 + if root_open {
        1 + if layers_open { layer_count } else { 0 }
    } else {
        0
    };
    let dark = ui.visuals().dark_mode;

    // The panel is as tall as its rows, up to the room there is. The height
    // is set outright: left to shrink-to-fit, it would grow a frame at a time.
    let height = (rows as f32 * ROW_H).min(room);
    egui::ScrollArea::vertical()
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink([false, false])
        .show_rows(ui, ROW_H, rows, |ui, range| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            for row in range {
                let row = match row {
                    0 => Row::Root,
                    1 => Row::Folder,
                    n => Row::Layer(n - 2),
                };
                let doc = &mut app.docs[index];
                match row {
                    Row::Root => {
                        let all = doc.all_visible();
                        let any = doc.visible.iter().any(|v| *v);
                        let out = tree_row(
                            ui,
                            TreeRow {
                                depth: 0,
                                open: Some(root_open),
                                icon: RowIcon::Icon(Icon::Document),
                                label: &drawing.file_name(),
                                bold: true,
                                active: true,
                                count: None,
                                eye: any,
                            },
                        );
                        if out.eye {
                            doc.set_all_visible(!all);
                        } else if out.row {
                            app.chrome.tree_root_open = !root_open;
                        }
                    }
                    Row::Folder => {
                        let all = doc.all_visible();
                        let any = doc.visible.iter().any(|v| *v);
                        let out = tree_row(
                            ui,
                            TreeRow {
                                depth: 1,
                                open: Some(layers_open),
                                icon: RowIcon::Icon(Icon::Folder),
                                label: "Layers",
                                bold: false,
                                active: false,
                                count: Some(layer_count),
                                eye: any,
                            },
                        );
                        if out.eye {
                            doc.set_all_visible(!all);
                        } else if out.row {
                            app.chrome.tree_layers_open = !layers_open;
                        }
                    }
                    Row::Layer(i) => {
                        let Some(layer) = drawing.layers.get(i) else {
                            continue;
                        };
                        let on = doc.visible.get(i).copied().unwrap_or(true);
                        let rgb = layer.color.display_rgb(dark);
                        let out = tree_row(
                            ui,
                            TreeRow {
                                depth: 2,
                                open: None,
                                icon: RowIcon::Swatch(Color32::from_rgb(rgb[0], rgb[1], rgb[2])),
                                label: &layer.name,
                                bold: false,
                                active: false,
                                count: None,
                                eye: on,
                            },
                        );
                        if out.eye {
                            doc.set_visible(i, !on);
                        }
                        let mut hint = format!("{} entities", layer.entity_count);
                        if layer.frozen {
                            hint.push_str(" · frozen in the file");
                        }
                        if !layer.on {
                            hint.push_str(" · off in the file");
                        }
                        tip(out.response, &hint);
                    }
                }
            }
        });
}

enum RowIcon {
    Icon(Icon),
    Swatch(Color32),
}

struct TreeRow<'a> {
    depth: usize,
    /// Whether the row is unfolded; `None` when it has no children.
    open: Option<bool>,
    icon: RowIcon,
    label: &'a str,
    bold: bool,
    /// Marks the active document.
    active: bool,
    count: Option<usize>,
    /// Whether what the row stands for is shown.
    eye: bool,
}

struct RowOutcome {
    row: bool,
    eye: bool,
    response: egui::Response,
}

fn tree_row(ui: &mut Ui, row: TreeRow<'_>) -> RowOutcome {
    let p = theme::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    let eye_rect = Rect::from_center_size(
        pos2(rect.right() - 18.0, rect.center().y),
        Vec2::splat(20.0),
    );
    let eye = ui.interact(eye_rect, response.id.with("eye"), Sense::click());
    if response.hovered() || eye.hovered() {
        ui.painter()
            .rect_filled(rect.shrink2(vec2(4.0, 1.0)), 5.0, p.hover);
    }

    let mut x = rect.left() + 8.0 + row.depth as f32 * 14.0;
    let y = rect.center().y;
    if let Some(open) = row.open {
        let chevron = if open {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        };
        icons::paint(
            ui.painter(),
            Rect::from_center_size(pos2(x + 6.0, y), Vec2::splat(12.0)),
            chevron,
            p.weak,
            None,
        );
    }
    x += 16.0;
    match row.icon {
        RowIcon::Icon(icon) => icons::paint(
            ui.painter(),
            Rect::from_center_size(pos2(x + 8.0, y), Vec2::splat(15.0)),
            icon,
            p.accent,
            Some(p.accent_tone),
        ),
        RowIcon::Swatch(color) => {
            let swatch = Rect::from_center_size(pos2(x + 8.0, y), Vec2::splat(11.0));
            ui.painter().rect(
                swatch,
                3.0,
                color,
                Stroke::new(1.0, p.border),
                egui::StrokeKind::Inside,
            );
        }
    }
    x += 22.0;

    let ink = if row.eye { p.text } else { p.weak };
    let font = if row.bold {
        theme::semibold(theme::MEDIUM)
    } else {
        theme::regular(theme::MEDIUM)
    };
    let label = elided(ui, row.label, font, ink, eye_rect.left() - 22.0 - x);
    let label_w = label.size().x;
    paint_text(ui, Rect::from_min_max(pos2(x, rect.top()), rect.max), label);
    x += label_w + 7.0;
    if row.active {
        // The active document's marker.
        ui.painter().circle_filled(pos2(x + 3.0, y), 3.0, p.accent);
        ui.painter()
            .circle_stroke(pos2(x + 3.0, y), 5.5, Stroke::new(1.0, p.accent_tone));
    }
    if let Some(count) = row.count {
        ui.painter().text(
            pos2(x, y),
            egui::Align2::LEFT_CENTER,
            count.to_string(),
            theme::regular(theme::SMALL),
            p.weak,
        );
    }

    let (icon, color) = if row.eye {
        (Icon::Eye, if eye.hovered() { p.text } else { p.weak })
    } else {
        (Icon::EyeOff, p.weak.gamma_multiply(0.7))
    };
    icons::paint(ui.painter(), eye_rect.shrink(2.5), icon, color, None);
    let eye_clicked = tip(eye, if row.eye { "Hide" } else { "Show" }).clicked();
    RowOutcome {
        row: response.clicked(),
        eye: eye_clicked,
        response,
    }
}

/// The bar along the bottom: what is open, and where the pointer is.
pub fn bottom_bar(app: &mut ViewerApp, ctx: &egui::Context, view: Rect) {
    let pos = pos2(view.left() + GAP, view.bottom() - GAP - BOTTOM_H);
    let width = (view.width() - 2.0 * GAP).max(120.0);
    card(ctx, "bottom_bar", pos, width, Some(BOTTOM_H), |ui| {
        let p = theme::of(ui);
        let colors = IconColors::card(ui);
        panel_header(ui, "Drawing", BOTTOM_H - 2.0, false, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            ui.add_space(4.0);
            divider(ui, 18.0, p.border);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                let more = icon_button(ui, Icon::Dots, 22.0, 14.0, colors, false);
                egui::Popup::menu(&more).show(|ui| {
                    ui.set_min_width(160.0);
                    for cmd in [Cmd::Properties, Cmd::FindText, Cmd::CopyPath] {
                        menu_command(app, ui, cmd, cmd.name(), "");
                    }
                    ui.separator();
                    menu_command(app, ui, Cmd::Close, "Close Drawing", "");
                });
                tip(more, "Drawing options");
                divider(ui, 18.0, p.border);
                let coordinates = match (app.cursor_world, app.doc()) {
                    (Some(at), Some(doc)) => {
                        let digits = coordinate_digits(doc.zoom());
                        format!("X {:.*}   Y {:.*}", digits, at.x, digits, at.y)
                    }
                    _ => "X —   Y —".to_owned(),
                };
                super::text(ui, &coordinates, theme::mono(theme::MEDIUM), p.text);
                ui.add_space(4.0);
                // What is left, between the title and the coordinates.
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                    status(app, ui);
                });
            });
        });
    });
}

fn status(app: &mut ViewerApp, ui: &mut Ui) {
    let p = theme::of(ui);
    let small = theme::regular(theme::SMALL);
    if let Some(error) = app.error.clone() {
        let dismiss = icon_button(ui, Icon::Close, 18.0, 11.0, IconColors::card(ui), false);
        if tip(dismiss, "Dismiss").clicked() {
            app.error = None;
        }
        let room = ui.available_width() - 8.0;
        let galley = elided(ui, &error, theme::regular(theme::MEDIUM), p.error, room);
        let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
        paint_text(ui, rect, galley);
        tip(response, &error);
        return;
    }
    if let Some(name) = app.loading_name() {
        ui.add(egui::Spinner::new().size(14.0).color(p.accent));
        super::text(
            ui,
            &format!("Loading {name}…"),
            theme::regular(theme::MEDIUM),
            p.text,
        );
        return;
    }
    let Some(doc) = app.doc() else {
        super::text(ui, "No drawing open", theme::regular(theme::MEDIUM), p.weak);
        return;
    };
    let d = &doc.drawing;
    let name = elided(
        ui,
        &d.file_name(),
        theme::medium(theme::MEDIUM),
        p.text,
        (ui.available_width() * 0.4).max(60.0),
    );
    let (rect, response) = ui.allocate_exact_size(name.size(), Sense::hover());
    paint_text(ui, rect, name);
    if let Some(path) = &d.path {
        tip(response, &path.display().to_string());
    }
    divider(ui, 14.0, p.border);
    super::text(
        ui,
        &format!("{} entities", d.entities.len()),
        small.clone(),
        p.weak,
    );
    let shown = doc.visible.iter().filter(|v| **v).count();
    divider(ui, 14.0, p.border);
    super::text(
        ui,
        &format!("{shown} of {} layers shown", d.layers.len()),
        small.clone(),
        p.weak,
    );
    divider(ui, 14.0, p.border);
    super::text(
        ui,
        &format!("Units: {}", d.header.units),
        small.clone(),
        p.weak,
    );
    let unsupported = d.unsupported_total();
    if unsupported > 0 {
        divider(ui, 14.0, p.border);
        let details: Vec<String> = d
            .unsupported
            .iter()
            .map(|(kind, n)| format!("{kind}: {n}"))
            .collect();
        let label = super::text(ui, &format!("{unsupported} unsupported"), small, p.warn);
        tip(
            label,
            &format!("Entities not drawn: {}", details.join(", ")),
        );
    }
}

/// The small toolbar for the view, centred above the bottom bar.
pub fn view_toolbar(app: &mut ViewerApp, ctx: &egui::Context, view: Rect) {
    let anchor = pos2(view.center().x, view.bottom() - (GAP + BOTTOM_H + GAP));
    let dark = ctx.global_style().visuals.dark_mode;
    egui::Area::new(Id::unique("view_toolbar"))
        .order(Order::Middle)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(anchor)
        .constrain(false)
        .show(ctx, |ui| {
            theme::card_frame(dark)
                .corner_radius((TOOLBAR_H / 2.0) as u8)
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_height(TOOLBAR_H - 8.0);
                        ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                        let p = theme::of(ui);
                        let colors = IconColors::card(ui);
                        ui.add_enabled_ui(app.doc().is_some(), |ui| {
                            for cmd in [Cmd::ZoomOut, Cmd::ZoomIn, Cmd::Fit] {
                                let button = icon_button(ui, cmd.icon(), 26.0, 16.0, colors, false);
                                if tip(button, cmd.hint()).clicked() {
                                    app.run(ctx, cmd);
                                }
                            }
                        });
                        divider(ui, 16.0, p.border);
                        display_options(app, ui);
                        divider(ui, 16.0, p.border);
                        let on = app.chrome.show_browser;
                        let browser = icon_button(ui, Icon::Sidebar, 26.0, 16.0, colors, on);
                        if tip(browser, Cmd::ToggleBrowser.hint()).clicked() {
                            app.run(ctx, Cmd::ToggleBrowser);
                        }
                    });
                });
        });
}

/// The theme button of the view toolbar, with a ⌃ that opens its menu.
fn display_options(app: &mut ViewerApp, ui: &mut Ui) {
    let p = theme::of(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(38.0, 26.0), Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    if open || response.hovered() {
        ui.painter().rect_filled(rect, 6.0, p.hover);
    }
    let icon = if ui.visuals().dark_mode {
        Icon::Moon
    } else {
        Icon::Sun
    };
    icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), Vec2::splat(16.0)),
        icon,
        p.text,
        None,
    );
    icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(rect.right() - 9.0, rect.center().y), Vec2::splat(10.0)),
        Icon::ChevronUp,
        p.weak,
        None,
    );
    egui::Popup::menu(&response).show(|ui| {
        ui.set_min_width(130.0);
        for cmd in [Cmd::ThemeLight, Cmd::ThemeDark, Cmd::ThemeSystem] {
            menu_command(app, ui, cmd, cmd.name(), "");
        }
    });
    tip(response, "Display options");
}

/// The round orientation widget at the top right of the view, with its Home
/// button. A drawing is flat: X goes right and Y goes up.
pub fn orientation(app: &mut ViewerApp, ctx: &egui::Context, view: Rect) {
    const SIDE: f32 = 58.0;
    let dark = ctx.global_style().visuals.dark_mode;
    egui::Area::new(Id::unique("orientation"))
        .order(Order::Middle)
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(pos2(
            view.right() - GAP - 2.0,
            view.top() + VIEW_INSET_TOP + 2.0,
        ))
        .constrain(false)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                theme::card_frame(dark)
                    .corner_radius((SIDE / 2.0) as u8)
                    .show(ui, |ui| {
                        let p = theme::of(ui);
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(SIDE - 2.0), Sense::hover());
                        let origin = rect.center() + vec2(-9.0, 9.0);
                        let painter = ui.painter();
                        let x_color = Color32::from_rgb(0xD6, 0x45, 0x45);
                        let y_color = Color32::from_rgb(0x2E, 0x9E, 0x5B);
                        let reach = 20.0;
                        painter.arrow(origin, vec2(reach, 0.0), Stroke::new(1.6, x_color));
                        painter.arrow(origin, vec2(0.0, -reach), Stroke::new(1.6, y_color));
                        painter.circle_filled(origin, 2.5, p.text);
                        painter.text(
                            origin + vec2(reach + 2.0, 8.0),
                            egui::Align2::RIGHT_TOP,
                            "X",
                            theme::medium(theme::VERY_SMALL),
                            x_color,
                        );
                        painter.text(
                            origin + vec2(-5.0, -reach + 1.0),
                            egui::Align2::RIGHT_CENTER,
                            "Y",
                            theme::medium(theme::VERY_SMALL),
                            y_color,
                        );
                        tip(response, "X to the right, Y up");
                    });
                theme::card_frame(dark).corner_radius(13).show(ui, |ui| {
                    ui.add_enabled_ui(app.doc().is_some(), |ui| {
                        let home =
                            icon_button(ui, Icon::Home, 24.0, 14.0, IconColors::card(ui), false);
                        if tip(home, "Back to the whole drawing").clicked() {
                            app.run(ctx, Cmd::Fit);
                        }
                    });
                });
            });
        });
}
