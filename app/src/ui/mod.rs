// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 art-tech

//! The window's chrome.
//!
//! One window: a dark bar across the top, and under it the drawing, edge to
//! edge. Everything else (ribbon, browser, bottom bar, small toolbars) floats
//! over the drawing as cards.

mod bar;
mod dialogs;
mod panels;
mod ribbon;

pub use bar::window_bar;
pub use dialogs::dialogs;

use crate::app::{OPEN_SHORTCUT, ViewerApp};
use crate::commands::Cmd;
use crate::icons::{self, Icon};
use crate::theme;
use egui::{Color32, Galley, Id, Margin, Order, Rect, Response, Sense, Stroke, Ui, Vec2, vec2};
use rustydxf_core::brand;
use rustydxf_core::query::TextHit;
use std::sync::Arc;
use std::time::Duration;

/// Height of the window bar.
pub const BAR_H: f32 = 40.0;
/// Space between cards, and between a card and the window's edge.
pub const GAP: f32 = 6.0;
pub const RIBBON_H: f32 = 118.0;
pub const PANEL_W: f32 = 250.0;
pub const BOTTOM_H: f32 = 42.0;
pub const TOOLBAR_H: f32 = 34.0;
/// What the cards cover at the top and bottom of the view. A drawing is
/// framed in the band between them.
pub const VIEW_INSET_TOP: f32 = GAP + RIBBON_H + GAP;
pub const VIEW_INSET_BOTTOM: f32 = GAP + BOTTOM_H + GAP + TOOLBAR_H + GAP;

/// State of the chrome: which panels and dialogs are open, and where.
pub struct Chrome {
    pub logo: Option<egui::TextureHandle>,
    pub show_browser: bool,
    pub browser_collapsed: bool,
    /// Where the browser was dragged to, from its home under the ribbon.
    pub browser_offset: Vec2,
    pub tree_root_open: bool,
    pub tree_layers_open: bool,
    pub ribbon_tab: usize,
    pub search: String,
    pub search_open: bool,
    pub search_selected: usize,
    pub focus_search: bool,
    /// Field and result list of the command search, as of the last frame.
    pub search_rects: [Rect; 2],
    pub show_about: bool,
    pub show_prefs: bool,
    pub show_properties: bool,
    pub show_find: bool,
    pub focus_find: bool,
    pub find_query: String,
    /// Results of the text search, with the document and query they are for.
    pub find_hits: Vec<TextHit>,
    pub find_key: Option<(u64, String)>,
}

impl Chrome {
    pub fn new(ctx: &egui::Context) -> Chrome {
        let logo = match eframe::icon_data::from_png_bytes(crate::ICON_PNG) {
            Ok(icon) => {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                );
                let options = egui::TextureOptions {
                    mipmap_mode: Some(egui::TextureFilter::Linear),
                    ..egui::TextureOptions::LINEAR
                };
                Some(ctx.load_texture("logo", image, options))
            }
            Err(e) => {
                log::warn!("cannot decode the logo: {e}");
                None
            }
        };
        Chrome {
            logo,
            show_browser: true,
            browser_collapsed: false,
            browser_offset: Vec2::ZERO,
            tree_root_open: true,
            tree_layers_open: true,
            ribbon_tab: 0,
            search: String::new(),
            search_open: false,
            search_selected: 0,
            focus_search: false,
            search_rects: [Rect::NOTHING; 2],
            show_about: false,
            show_prefs: false,
            show_properties: false,
            show_find: false,
            focus_find: false,
            find_query: String::new(),
            find_hits: Vec::new(),
            find_key: None,
        }
    }
}

fn dark(ctx: &egui::Context) -> bool {
    ctx.global_style().visuals.dark_mode
}

/// A small dark pill with white text.
pub fn tip(response: Response, text: &str) -> Response {
    if text.is_empty() {
        return response;
    }
    let mut tooltip = egui::Tooltip::for_enabled(&response);
    tooltip.popup = tooltip
        .popup
        .frame(theme::pill_frame(dark(&response.ctx)))
        .gap(6.0);
    tooltip.show(|ui| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .font(theme::regular(theme::MEDIUM))
                    .color(Color32::WHITE),
            )
            .wrap_mode(egui::TextWrapMode::Extend),
        );
    });
    response
}

/// One line of text, cut with an ellipsis when wider than `max_width`.
pub fn elided(
    ui: &Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    max_width: f32,
) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(8.0));
    ui.painter().layout_job(job)
}

/// Paint text on one line, left-aligned and vertically centred in `rect`.
pub fn paint_text(ui: &Ui, rect: Rect, galley: Arc<Galley>) {
    let pos = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(pos, galley, Color32::PLACEHOLDER);
}

/// A piece of text as a widget of its own.
pub fn text(ui: &mut Ui, text: &str, font: egui::FontId, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, color);
    response
}

/// Colours of an icon button.
#[derive(Clone, Copy)]
pub struct IconColors {
    pub icon: Color32,
    pub hover: Color32,
    /// Fill when the button is a switch that is on.
    pub on: Color32,
}

impl IconColors {
    /// For buttons on a card.
    pub fn card(ui: &Ui) -> IconColors {
        let p = theme::of(ui);
        IconColors {
            icon: p.text,
            hover: p.hover,
            on: p.accent_soft,
        }
    }

    /// For buttons on the window bar.
    pub fn bar(ui: &Ui) -> IconColors {
        let p = theme::of(ui);
        IconColors {
            icon: p.bar_text,
            hover: p.bar_hover,
            on: p.bar_pill,
        }
    }
}

/// A square button showing a line icon, framed only when hovered.
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    side: f32,
    glyph: f32,
    colors: IconColors,
    on: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    if ui.is_rect_visible(rect) {
        let enabled = ui.is_enabled();
        if on {
            ui.painter().rect_filled(rect, 6.0, colors.on);
        } else if enabled && response.hovered() {
            ui.painter().rect_filled(rect, 6.0, colors.hover);
        }
        let color = if enabled {
            colors.icon
        } else {
            colors.icon.gamma_multiply(0.4)
        };
        icons::paint(
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(glyph)),
            icon,
            color,
            None,
        );
    }
    response
}

/// A thin vertical line between groups of controls.
pub fn divider(ui: &mut Ui, height: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, height), Sense::hover());
    ui.painter().line_segment(
        [rect.center_top(), rect.center_bottom()],
        Stroke::new(1.0, color),
    );
}

/// A command as a row of a menu.
pub fn menu_command(app: &mut ViewerApp, ui: &mut Ui, cmd: Cmd, label: &str, shortcut: &str) {
    let mut button =
        egui::Button::new(egui::RichText::new(label).font(theme::regular(theme::MEDIUM)))
            .selected(app.checked(cmd));
    if !shortcut.is_empty() {
        button = button.shortcut_text(shortcut.to_owned());
    }
    if ui.add_enabled(app.enabled(cmd), button).clicked() {
        ui.close();
        let ctx = ui.ctx().clone();
        app.run(&ctx, cmd);
    }
}

/// A floating card at a fixed place. With `height` unset the card is as
/// tall as what it holds.
pub fn card(
    ctx: &egui::Context,
    id: &str,
    pos: egui::Pos2,
    width: f32,
    height: Option<f32>,
    add: impl FnOnce(&mut Ui),
) -> Rect {
    egui::Area::new(Id::unique(id))
        .order(Order::Middle)
        .fixed_pos(pos)
        .constrain(false)
        .show(ctx, |ui| {
            theme::card_frame(dark(ctx))
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    // The frame's hairline is outside its content.
                    ui.set_width(width - 2.0);
                    if let Some(height) = height {
                        ui.set_height(height - 2.0);
                    }
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    add(ui);
                });
        })
        .response
        .rect
}

/// The floating cards over the view.
pub fn cards(app: &mut ViewerApp, ctx: &egui::Context) {
    let view = app.view_rect;
    if !view.is_positive() {
        return;
    }
    ribbon::show(app, ctx, view);
    panels::browser(app, ctx, view);
    panels::bottom_bar(app, ctx, view);
    panels::view_toolbar(app, ctx, view);
    panels::orientation(app, ctx, view);
}

/// Paint the logo in `rect`.
pub fn logo(app: &ViewerApp, ui: &Ui, rect: Rect) {
    if let Some(texture) = &app.chrome.logo {
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
    }
}

/// What the view shows when no drawing is open.
pub fn start_page(app: &mut ViewerApp, ui: &mut Ui, rect: Rect) {
    let p = theme::of(ui);
    let center = rect.center();
    logo(
        app,
        ui,
        Rect::from_center_size(center - vec2(0.0, 62.0), Vec2::splat(56.0)),
    );
    ui.painter().text(
        center - vec2(0.0, 18.0),
        egui::Align2::CENTER_CENTER,
        brand::PRODUCT_NAME,
        theme::semibold(theme::LARGE),
        p.text,
    );
    let hint = format!(
        "Drop a .dxf file here, or press {} to open one",
        ui.ctx().format_shortcut(&OPEN_SHORTCUT)
    );
    ui.painter().text(
        center + vec2(0.0, 4.0),
        egui::Align2::CENTER_CENTER,
        hint,
        theme::regular(theme::MEDIUM),
        p.weak,
    );
    let button = egui::Button::new(
        egui::RichText::new("Open…")
            .font(theme::medium(theme::MEDIUM))
            .color(Color32::WHITE),
    )
    .fill(p.accent)
    .stroke(Stroke::NONE)
    .corner_radius(13);
    let place = Rect::from_center_size(center + vec2(0.0, 38.0), vec2(84.0, 26.0));
    if ui.put(place, button).clicked() {
        let ctx = ui.ctx().clone();
        app.run(&ctx, Cmd::Open);
    }
}

/// Shown while a file is dragged over the window.
pub fn drop_hint(app: &ViewerApp, ctx: &egui::Context) {
    if ctx.input(|i| i.raw.hovered_files.is_empty()) || !app.view_rect.is_positive() {
        return;
    }
    let p = theme::palette(dark(ctx));
    let painter = ctx.layer_painter(egui::LayerId::new(
        Order::Foreground,
        Id::unique("drop_hint"),
    ));
    let rect = app.view_rect;
    painter.rect_filled(rect, 0.0, Color32::from_black_alpha(110));
    painter.rect_stroke(
        rect.shrink(12.0),
        8.0,
        Stroke::new(2.0, p.accent),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Drop a DXF file to open it",
        theme::semibold(theme::LARGE),
        Color32::WHITE,
    );
}

/// A short message over the bottom of the view.
pub fn toast(app: &mut ViewerApp, ctx: &egui::Context) {
    let Some((text, since)) = &app.toast else {
        return;
    };
    let shown = Duration::from_secs(3);
    if since.elapsed() > shown {
        app.toast = None;
        return;
    }
    egui::Area::new(Id::unique("toast"))
        .anchor(
            egui::Align2::CENTER_BOTTOM,
            vec2(0.0, -(VIEW_INSET_BOTTOM + 8.0)),
        )
        .order(Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            theme::pill_frame(dark(ctx)).show(ui, |ui| {
                ui.label(
                    egui::RichText::new(text)
                        .font(theme::regular(theme::MEDIUM))
                        .color(Color32::WHITE),
                );
            });
        });
    ctx.request_repaint_after(shown.saturating_sub(since.elapsed()));
}

/// Decimal places worth showing at the current zoom (about 0.1 px).
fn coordinate_digits(zoom: f64) -> usize {
    if !zoom.is_finite() || zoom <= 0.0 {
        return 3;
    }
    ((zoom * 10.0).log10().ceil().max(0.0) as usize).clamp(2, 8)
}

#[cfg(test)]
mod tests {
    use super::coordinate_digits;

    #[test]
    fn coordinate_precision_follows_zoom() {
        assert_eq!(coordinate_digits(1.0), 2);
        assert_eq!(coordinate_digits(1000.0), 4);
        assert_eq!(coordinate_digits(1e-6), 2);
        assert_eq!(coordinate_digits(1e12), 8);
        assert_eq!(coordinate_digits(f64::NAN), 3);
    }
}
