// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 art-tech

//! Dialogs: Settings, About, the drawing's properties and the text search.

use super::{elided, paint_text};
use crate::app::ViewerApp;
use crate::settings::{RenderBackground, Theme};
use crate::theme;
use egui::{Order, RichText, Sense, Ui, Vec2, vec2};
use rustydxf_core::brand;

pub fn dialogs(app: &mut ViewerApp, ctx: &egui::Context) {
    settings(app, ctx);
    about(app, ctx);
    properties(app, ctx);
    find_text(app, ctx);
}

/// What every dialog shares.
fn dialog(title: &str) -> egui::Window<'static> {
    egui::Window::new(RichText::new(title).font(theme::semibold(theme::LARGE)))
        .id(egui::Id::unique(("dialog", title)))
        .order(Order::Foreground)
        .collapsible(false)
        .resizable(false)
}

/// A heading inside a dialog.
fn heading(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::bold(theme::MEDIUM))
            .color(theme::of(ui).text),
    );
}

fn weak(ui: &mut Ui, text: impl Into<String>) {
    ui.label(
        RichText::new(text)
            .font(theme::regular(theme::SMALL))
            .color(theme::of(ui).weak),
    );
}

fn settings(app: &mut ViewerApp, ctx: &egui::Context) {
    if !app.chrome.show_prefs {
        return;
    }
    let before = app.settings.clone();
    let mut open = true;
    let mut copied: Option<&str> = None;
    dialog("Settings")
        .open(&mut open)
        .default_width(470.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 7.0;

            heading(ui, "Appearance");
            ui.horizontal(|ui| {
                ui.label("Theme");
                let theme = &mut app.settings.theme;
                ui.selectable_value(theme, Theme::System, "System");
                ui.selectable_value(theme, Theme::Light, "Light");
                ui.selectable_value(theme, Theme::Dark, "Dark");
            });
            weak(
                ui,
                "White (color 7) entities are drawn black on the light theme.",
            );

            ui.add_space(4.0);
            ui.separator();
            heading(ui, "MCP server");
            let mcp = &mut app.settings.mcp;
            ui.checkbox(
                &mut mcp.allow_viewer_control,
                "Let MCP clients control this window",
            )
            .on_hover_text(
                "Allows the show_in_viewer and get_viewer_state tools. The tools that only \
                 read files (open_dxf, render_png, …) always work.",
            );
            ui.add_enabled(
                mcp.allow_viewer_control,
                egui::Checkbox::new(
                    &mut mcp.launch_viewer,
                    "Let show_in_viewer start RustyDxf when it is not running",
                ),
            );
            ui.horizontal(|ui| {
                ui.label("Default render_png background");
                let bg = &mut mcp.render_background;
                ui.selectable_value(bg, RenderBackground::Dark, "Dark");
                ui.selectable_value(bg, RenderBackground::Light, "Light");
            })
            .response
            .on_hover_text("Used when the MCP client does not ask for a background.");
            ui.horizontal(|ui| {
                ui.label("HTTP port");
                ui.add(egui::DragValue::new(&mut mcp.http_port).range(1024..=65535));
                let url = format!(
                    "rustydxf --mcp --http serves http://127.0.0.1:{}/mcp",
                    mcp.http_port
                );
                weak(ui, url);
            });

            ui.add_space(4.0);
            ui.label("Client configuration (stdio)");
            match crate::mcp::client_config_json() {
                Ok(json) => {
                    egui::Frame::group(ui.style())
                        .fill(theme::of(ui).field)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&json).font(theme::mono(theme::SMALL)),
                                )
                                .wrap(),
                            );
                        });
                    ui.horizontal(|ui| {
                        if ui
                            .button("Copy JSON")
                            .on_hover_text("For Claude Desktop's claude_desktop_config.json")
                            .clicked()
                        {
                            ctx.copy_text(json);
                            copied = Some("MCP config copied to the clipboard");
                        }
                        if ui.button("Copy Claude Code command").clicked()
                            && let Ok(command) = crate::mcp::claude_code_command()
                        {
                            ctx.copy_text(command);
                            copied = Some("Claude Code command copied to the clipboard");
                        }
                    });
                }
                Err(e) => {
                    ui.colored_label(ui.visuals().error_fg_color, format!("{e:#}"));
                }
            }

            ui.add_space(2.0);
            if let Some(error) = &app.settings_error {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!("Settings could not be saved: {error}"),
                );
            } else {
                weak(
                    ui,
                    "Changes are saved immediately; MCP settings apply to the next tool call.",
                );
            }
        });
    app.chrome.show_prefs = open;
    if let Some(text) = copied {
        app.say(text);
    }
    if app.settings != before {
        app.settings_changed(ctx);
    }
}

fn about(app: &mut ViewerApp, ctx: &egui::Context) {
    if !app.chrome.show_about {
        return;
    }
    let mut open = true;
    let title = format!("About {}", brand::PRODUCT_NAME);
    dialog(&title)
        .open(&mut open)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_width(330.0);
            ui.vertical_centered(|ui| {
                ui.add_space(6.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
                super::logo(app, ui, rect);
                ui.add_space(4.0);
                ui.label(RichText::new(brand::PRODUCT_NAME).font(theme::semibold(theme::LARGE)));
                weak(ui, format!("Version {}", env!("CARGO_PKG_VERSION")));
                ui.add_space(4.0);
                ui.label(brand::DESCRIPTION);
                ui.add_space(4.0);
                weak(ui, brand::COPYRIGHT);
                weak(
                    ui,
                    "Set in IBM Plex, © IBM Corp., SIL Open Font License 1.1.",
                );
                ui.add_space(6.0);
            });
        });
    app.chrome.show_about = open;
}

fn properties(app: &mut ViewerApp, ctx: &egui::Context) {
    if !app.chrome.show_properties {
        return;
    }
    let Some(doc) = app.doc() else {
        app.chrome.show_properties = false;
        return;
    };
    let d = doc.drawing.clone();
    let mut open = true;
    dialog("Properties")
        .open(&mut open)
        .default_pos(app.view_rect.center() - vec2(190.0, 150.0))
        .show(ctx, |ui| {
            ui.set_width(380.0);
            let p = theme::of(ui);
            let row = |ui: &mut Ui, name: &str, value: String, mono: bool| {
                ui.label(RichText::new(name).color(p.weak));
                let font = if mono {
                    theme::mono(theme::MEDIUM)
                } else {
                    theme::regular(theme::MEDIUM)
                };
                ui.add(egui::Label::new(RichText::new(value).font(font)).wrap());
                ui.end_row();
            };
            heading(ui, "File");
            egui::Grid::new("properties_file")
                .num_columns(2)
                .spacing(vec2(14.0, 5.0))
                .show(ui, |ui| {
                    row(ui, "Name", d.file_name(), false);
                    if let Some(folder) = d.path.as_deref().and_then(|p| p.parent()) {
                        row(ui, "Folder", folder.display().to_string(), false);
                    }
                    row(ui, "DXF version", d.header.version.clone(), false);
                    row(ui, "Units", d.header.units.clone(), false);
                });
            ui.add_space(4.0);
            ui.separator();
            heading(ui, "Extents");
            egui::Grid::new("properties_extents")
                .num_columns(2)
                .spacing(vec2(14.0, 5.0))
                .show(ui, |ui| match &d.bbox {
                    Some(b) => {
                        row(
                            ui,
                            "Minimum",
                            format!("{:.3}, {:.3}", b.min.x, b.min.y),
                            true,
                        );
                        row(
                            ui,
                            "Maximum",
                            format!("{:.3}, {:.3}", b.max.x, b.max.y),
                            true,
                        );
                        let size = format!("{:.3} × {:.3}", b.width(), b.height());
                        row(ui, "Size", size, true);
                    }
                    None => row(ui, "Geometry", "none".to_owned(), false),
                });
            ui.add_space(4.0);
            ui.separator();
            heading(ui, "Contents");
            egui::Grid::new("properties_contents")
                .num_columns(2)
                .spacing(vec2(14.0, 5.0))
                .show(ui, |ui| {
                    row(ui, "Layers", d.layers.len().to_string(), true);
                    row(ui, "Entities", d.entities.len().to_string(), true);
                    for (kind, count) in d.flattened_counts() {
                        row(ui, &format!("  {kind}"), count.to_string(), true);
                    }
                    if d.unsupported_total() > 0 {
                        let list: Vec<String> = d
                            .unsupported
                            .iter()
                            .map(|(kind, n)| format!("{kind} × {n}"))
                            .collect();
                        row(ui, "Not drawn", list.join(", "), false);
                    }
                });
        });
    app.chrome.show_properties = open;
}

fn find_text(app: &mut ViewerApp, ctx: &egui::Context) {
    if !app.chrome.show_find {
        return;
    }
    let Some(doc) = app.doc() else {
        app.chrome.show_find = false;
        return;
    };
    // Search again only when the drawing or the query changed.
    let key = (doc.id, app.chrome.find_query.clone());
    if app.chrome.find_key.as_ref() != Some(&key) {
        app.chrome.find_hits = rustydxf_core::query::find_text(&doc.drawing, &key.1);
        app.chrome.find_key = Some(key);
    }

    let mut open = true;
    let mut go_to = None;
    dialog("Find Text")
        .open(&mut open)
        .default_pos(app.view_rect.right_top() + vec2(-390.0, super::VIEW_INSET_TOP + 70.0))
        .show(ctx, |ui| {
            ui.set_width(300.0);
            let p = theme::of(ui);
            let field = ui.add(
                egui::TextEdit::singleline(&mut app.chrome.find_query)
                    .hint_text("Text to find")
                    .desired_width(f32::INFINITY),
            );
            if app.chrome.focus_find {
                app.chrome.focus_find = false;
                field.request_focus();
            }
            let hits = &app.chrome.find_hits;
            weak(
                ui,
                match hits.len() {
                    0 => "No text matches".to_owned(),
                    1 => "1 text".to_owned(),
                    n => format!("{n} texts"),
                },
            );
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical()
                .max_height(260.0)
                .auto_shrink([false, true])
                .show_rows(ui, 24.0, hits.len(), |ui, range| {
                    for index in range {
                        let hit = &hits[index];
                        let (rect, response) = ui
                            .allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
                        if response.hovered() {
                            ui.painter().rect_filled(rect, 5.0, p.hover);
                        }
                        let layer = ui.painter().layout_no_wrap(
                            hit.layer.clone(),
                            theme::regular(theme::SMALL),
                            p.weak,
                        );
                        let layer_w = layer.size().x.min(rect.width() * 0.4);
                        let flat = hit.text.replace(['\n', '\r'], " ");
                        let text = elided(
                            ui,
                            &flat,
                            theme::regular(theme::MEDIUM),
                            p.text,
                            rect.width() - layer_w - 24.0,
                        );
                        paint_text(ui, rect.shrink2(vec2(7.0, 0.0)), text);
                        ui.painter().with_clip_rect(rect).galley(
                            egui::pos2(
                                rect.right() - layer_w - 7.0,
                                rect.center().y - layer.size().y / 2.0,
                            ),
                            layer,
                            p.weak,
                        );
                        if response.clicked() {
                            go_to = Some((hit.position, hit.height));
                        }
                    }
                });
        });
    app.chrome.show_find = open;
    if let Some((at, height)) = go_to {
        app.show_point(at, height);
    }
}
