// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 art-tech

//! The window bar: a dark strip across the top that stands in for the title
//! bar. Logo and name, Home, the menus, the document tabs, then the buttons
//! that are about the app rather than the drawing.

use super::{BAR_H, IconColors, divider, elided, icon_button, menu_command, paint_text, tip};
use crate::app::{
    CLOSE_SHORTCUT, OPEN_SHORTCUT, PREFS_SHORTCUT, SEARCH_SHORTCUT, ViewerApp, file_name,
};
use crate::commands::Cmd;
use crate::icons::{self, Icon};
use crate::theme;
use egui::{Rect, Sense, Ui, Vec2, vec2};
use rustydxf_core::brand;

/// Room left for the macOS traffic lights.
const TRAFFIC_LIGHTS: f32 = 76.0;
/// Space kept for the buttons at the right end.
const RIGHT_END: f32 = 176.0;

pub fn window_bar(app: &mut ViewerApp, ui: &mut Ui) {
    let p = theme::of(ui);
    egui::Panel::top("window_bar")
        .exact_size(BAR_H)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(p.bar))
        .show(ui, |ui| {
            move_window(ui);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing = vec2(3.0, 0.0);
                contents(app, ui);
            });
        });
}

/// The bar is the title bar: drag it to move the window, double-click it to
/// zoom. Only where the OS title bar is hidden (macOS).
fn move_window(ui: &mut Ui) {
    if !cfg!(target_os = "macos") {
        return;
    }
    let response = ui.interact(
        ui.max_rect(),
        ui.scope_id().with("move_window"),
        Sense::click_and_drag(),
    );
    if response.double_clicked() {
        let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    } else if response.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

fn contents(app: &mut ViewerApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let p = theme::of(ui);
    let colors = IconColors::bar(ui);

    let fullscreen = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
    ui.add_space(if cfg!(target_os = "macos") && !fullscreen {
        TRAFFIC_LIGHTS
    } else {
        10.0
    });

    let (logo, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    super::logo(app, ui, logo);
    ui.add_space(4.0);
    super::text(
        ui,
        brand::PRODUCT_NAME,
        theme::semibold(theme::LARGE),
        p.bar_text,
    );
    ui.add_space(6.0);
    let home = icon_button(ui, Icon::Home, 24.0, 15.0, colors, app.active.is_none());
    if tip(home, Cmd::Home.hint()).clicked() {
        app.run(&ctx, Cmd::Home);
    }
    divider(ui, 16.0, p.bar_pill);

    bar_menu(ui, "File", |ui| {
        let key = |s| ctx.format_shortcut(s);
        menu_command(app, ui, Cmd::Open, "Open…", &key(&OPEN_SHORTCUT));
        menu_command(app, ui, Cmd::Close, "Close Drawing", &key(&CLOSE_SHORTCUT));
        ui.separator();
        menu_command(app, ui, Cmd::Settings, "Settings…", &key(&PREFS_SHORTCUT));
        if !cfg!(target_os = "macos") {
            ui.separator();
            menu_command(app, ui, Cmd::Quit, "Quit", "");
        }
    });
    bar_menu(ui, "Help", |ui| {
        let search = ctx.format_shortcut(&SEARCH_SHORTCUT);
        menu_command(app, ui, Cmd::SearchCommands, "Search Commands", &search);
        menu_command(app, ui, Cmd::CopyMcpConfig, "Copy MCP Config", "");
        ui.separator();
        let about = format!("About {}", brand::PRODUCT_NAME);
        menu_command(app, ui, Cmd::About, &about, "");
    });
    let open = icon_button(ui, Icon::Folder, 24.0, 15.0, colors, false);
    if tip(open, Cmd::Open.hint()).clicked() {
        app.run(&ctx, Cmd::Open);
    }
    divider(ui, 16.0, p.bar_pill);

    tabs(app, ui);
    let add = icon_button(ui, Icon::Plus, 22.0, 13.0, colors, false);
    if tip(add, Cmd::Open.hint()).clicked() {
        app.run(&ctx, Cmd::Open);
    }

    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.add_space(10.0);
        super::text(
            ui,
            concat!("v", env!("CARGO_PKG_VERSION")),
            theme::regular(theme::VERY_SMALL),
            p.bar_dim,
        );
        ui.add_space(4.0);
        let about = icon_button(ui, Icon::Help, 24.0, 15.0, colors, false);
        if tip(about, Cmd::About.hint()).clicked() {
            app.run(&ctx, Cmd::About);
        }
        let settings = icon_button(ui, Icon::Gear, 24.0, 15.0, colors, false);
        if tip(settings, Cmd::Settings.hint()).clicked() {
            app.run(&ctx, Cmd::Settings);
        }
        ui.add_space(2.0);
        if mcp_pill(app, ui).clicked() {
            app.run(&ctx, Cmd::Settings);
        }
    });
}

/// A text menu of the bar.
fn bar_menu(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    let p = theme::of(ui);
    let galley =
        ui.painter()
            .layout_no_wrap(title.to_owned(), theme::regular(theme::TAB), p.bar_text);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 16.0, 24.0), Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    if open || response.hovered() {
        ui.painter().rect_filled(rect, 6.0, p.bar_hover);
    }
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, p.bar_text);
    egui::Popup::menu(&response).gap(4.0).show(|ui| {
        ui.set_min_width(200.0);
        add(ui);
    });
}

/// The document tabs: the active one in bold on a lighter pill with a × to
/// close it, the others dimmed.
fn tabs(app: &mut ViewerApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let p = theme::of(ui);
    let count = app.docs.len();
    if count == 0 {
        return;
    }
    let room = (ui.available_width() - RIGHT_END - 26.0).max(0.0);
    let widest = (room / count as f32 - 3.0).clamp(54.0, 190.0);

    let mut activate = None;
    let mut close = None;
    for (index, doc) in app.docs.iter().enumerate() {
        let active = app.active == Some(index);
        let name = doc.drawing.file_name();
        let (font, color) = if active {
            (theme::semibold(theme::MEDIUM), p.bar_text)
        } else {
            (theme::regular(theme::MEDIUM), p.bar_dim)
        };
        let close_room = if active { 20.0 } else { 0.0 };
        let galley = elided(ui, &name, font, color, widest - 20.0 - close_room);
        let size = vec2(galley.size().x + 20.0 + close_room, 24.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        if active {
            ui.painter().rect_filled(rect, 6.0, p.bar_pill);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 6.0, p.bar_hover);
        }
        paint_text(ui, rect.shrink2(vec2(10.0, 0.0)), galley);
        if active {
            let x = Rect::from_center_size(
                egui::pos2(rect.right() - 13.0, rect.center().y),
                Vec2::splat(16.0),
            );
            let x_response = ui.interact(x, response.id.with("close"), Sense::click());
            if x_response.hovered() {
                ui.painter().rect_filled(x, 4.0, p.bar_hover);
            }
            icons::paint(ui.painter(), x.shrink(3.0), Icon::Close, p.bar_text, None);
            if tip(x_response, "Close this drawing").clicked() {
                close = Some(index);
            }
        }
        if response.middle_clicked() {
            close = Some(index);
        } else if response.clicked() {
            activate = Some(index);
        }
        let path = doc.drawing.path.as_deref().map(|p| p.display().to_string());
        tip(response, path.as_deref().unwrap_or(&name));
    }
    if let Some(index) = close {
        app.close_document(&ctx, index);
    } else if let Some(index) = activate {
        app.activate(&ctx, Some(index));
    }
    if let Some(name) = app.loading_name() {
        ui.add_space(4.0);
        ui.add(egui::Spinner::new().size(12.0).color(p.bar_dim));
        super::text(
            ui,
            &file_name(std::path::Path::new(&name)),
            theme::regular(theme::MEDIUM),
            p.bar_dim,
        );
    }
}

/// Whether an MCP client is connected to this window.
fn mcp_pill(app: &ViewerApp, ui: &mut Ui) -> egui::Response {
    let p = theme::of(ui);
    let live = app.mcp_live();
    let galley =
        ui.painter()
            .layout_no_wrap("MCP".to_owned(), theme::medium(theme::SMALL), p.bar_text);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 30.0, 20.0), Sense::click());
    let fill = if response.hovered() {
        p.bar_pill
    } else {
        p.bar_hover
    };
    ui.painter().rect_filled(rect, 10.0, fill);
    let dot = egui::pos2(rect.left() + 11.0, rect.center().y);
    if live {
        ui.painter().circle_filled(dot, 3.5, p.ok);
    } else {
        ui.painter()
            .circle_stroke(dot, 3.0, egui::Stroke::new(1.2, p.bar_dim));
    }
    ui.painter().galley(
        egui::pos2(rect.left() + 20.0, rect.center().y - galley.size().y / 2.0),
        galley,
        p.bar_text,
    );
    tip(
        response,
        if live {
            "An MCP client is connected to this window"
        } else {
            "No MCP client is connected. Click for the MCP settings"
        },
    )
}
