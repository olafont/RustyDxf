// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 art-tech

//! The ribbon: a floating card under the window bar holding every command
//! that acts on the drawing. There is no workspace card: RustyDxf has a
//! single workspace.

use super::{GAP, RIBBON_H, card, menu_command, tip};
use crate::app::{SEARCH_SHORTCUT, ViewerApp};
use crate::commands::{self, Cmd, Group, RIBBON};
use crate::icons::{self, Icon};
use crate::theme;
use egui::{Align, Id, Layout, Order, Rect, Sense, Stroke, Ui, UiBuilder, Vec2, pos2, vec2};

const TAB_ROW_H: f32 = 30.0;
const TOOL_H: f32 = 62.0;
const SEARCH_W: f32 = 220.0;

pub fn show(app: &mut ViewerApp, ctx: &egui::Context, view: Rect) {
    let top = view.top() + GAP;
    let left = view.left() + GAP;
    let ribbon_left = left;
    let width = (view.right() - GAP - ribbon_left).max(120.0);
    card(
        ctx,
        "ribbon",
        pos2(ribbon_left, top),
        width,
        Some(RIBBON_H),
        |ui| ribbon(app, ui),
    );
    search_results(app, ctx);
}

fn ribbon(app: &mut ViewerApp, ui: &mut Ui) {
    let p = theme::of(ui);
    let rect = ui.max_rect();
    let tab_row = Rect::from_min_size(rect.min, vec2(rect.width(), TAB_ROW_H));
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(tab_row.shrink2(vec2(8.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
            for (index, tab) in RIBBON.iter().enumerate() {
                if tab_button(ui, tab.name, app.chrome.ribbon_tab == index) {
                    app.chrome.ribbon_tab = index;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                search_field(app, ui);
            });
        },
    );
    ui.painter().line_segment(
        [
            pos2(rect.left() + 8.0, tab_row.bottom()),
            pos2(rect.right() - 8.0, tab_row.bottom()),
        ],
        Stroke::new(1.0, p.border.gamma_multiply(0.6)),
    );

    let tools = Rect::from_min_max(
        pos2(rect.left() + 8.0, tab_row.bottom() + 4.0),
        pos2(rect.right() - 8.0, rect.bottom() - 2.0),
    );
    let tab = &RIBBON[app.chrome.ribbon_tab.min(RIBBON.len() - 1)];
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(tools)
            .layout(Layout::left_to_right(Align::Min)),
        |ui| {
            ui.set_clip_rect(tools.intersect(ui.clip_rect()));
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            for (index, group) in tab.groups.iter().enumerate() {
                if index > 0 {
                    let (line, _) =
                        ui.allocate_exact_size(vec2(13.0, tools.height()), Sense::hover());
                    ui.painter().line_segment(
                        [
                            pos2(line.center().x, line.top() + 4.0),
                            pos2(line.center().x, line.bottom() - 6.0),
                        ],
                        Stroke::new(1.0, p.border),
                    );
                }
                tool_group(app, ui, group);
            }
        },
    );
}

/// A ribbon tab: plain text, the selected one blue on a light blue pill.
fn tab_button(ui: &mut Ui, name: &str, selected: bool) -> bool {
    let p = theme::of(ui);
    let (font, color) = if selected {
        (theme::medium(theme::TAB), p.accent)
    } else {
        (theme::regular(theme::TAB), p.text)
    };
    let galley = ui.painter().layout_no_wrap(name.to_owned(), font, color);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 22.0, 22.0), Sense::click());
    if selected {
        ui.painter().rect_filled(rect, 11.0, p.accent_soft);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 11.0, p.hover);
    }
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    response.clicked()
}

/// A group of tools with its name centred under them.
fn tool_group(app: &mut ViewerApp, ui: &mut Ui, group: &Group) {
    let p = theme::of(ui);
    ui.vertical(|ui| {
        let tools = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
            for &cmd in group.tools {
                tool(app, ui, cmd);
            }
        });
        let caption = ui.painter().layout_no_wrap(
            group.name.to_owned(),
            theme::regular(theme::SMALL),
            p.weak,
        );
        let width = tools.response.rect.width().max(caption.size().x + 20.0);
        let (rect, response) = ui.allocate_exact_size(vec2(width, 18.0), Sense::click());
        let color = if response.hovered() { p.text } else { p.weak };
        let text_w = caption.size().x;
        let left = rect.center().x - (text_w + 12.0) / 2.0;
        ui.painter().galley_with_override_text_color(
            pos2(left, rect.center().y - caption.size().y / 2.0),
            caption,
            color,
        );
        icons::paint(
            ui.painter(),
            Rect::from_center_size(
                pos2(left + text_w + 7.0, rect.center().y + 0.5),
                Vec2::splat(10.0),
            ),
            Icon::ChevronDown,
            color,
            None,
        );
        // The group's less used commands.
        egui::Popup::menu(&response).show(|ui| {
            ui.set_min_width(150.0);
            for &cmd in group.more {
                menu_command(app, ui, cmd, cmd.name(), "");
            }
        });
    });
}

/// A tool: a large two-tone icon with its name under it, framed on hover.
fn tool(app: &mut ViewerApp, ui: &mut Ui, cmd: Cmd) {
    let p = theme::of(ui);
    let enabled = app.enabled(cmd);
    let checked = app.checked(cmd);
    let (line, tone, ink) = if enabled {
        (p.accent, p.accent_tone, p.text)
    } else {
        (
            p.weak.gamma_multiply(0.55),
            p.border.gamma_multiply(0.6),
            p.weak.gamma_multiply(0.7),
        )
    };
    // The name goes on one line, or on two when it is long.
    let mut job = egui::text::LayoutJob::simple(
        cmd.name().to_owned(),
        theme::regular(theme::MEDIUM),
        ink,
        60.0,
    );
    job.halign = Align::Center;
    let name = ui.painter().layout_job(job);
    let width = (name.size().x + 12.0).max(50.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, TOOL_H), sense);
    if checked {
        ui.painter().rect_filled(rect, 6.0, p.accent_soft);
    } else if enabled && response.hovered() {
        ui.painter().rect_filled(rect, 6.0, p.hover);
    }
    icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(rect.center().x, rect.top() + 17.0), Vec2::splat(24.0)),
        cmd.icon(),
        line,
        Some(tone),
    );
    // A centred galley is positioned by its middle.
    ui.painter()
        .galley(pos2(rect.center().x, rect.top() + 31.0), name, ink);
    if tip(response, cmd.hint()).clicked() {
        let ctx = ui.ctx().clone();
        app.run(&ctx, cmd);
    }
}

fn search_id() -> Id {
    Id::unique("command_search")
}

/// The `Search commands` field at the right end of the tab row.
fn search_field(app: &mut ViewerApp, ui: &mut Ui) {
    let p = theme::of(ui);
    let ctx = ui.ctx().clone();
    let (rect, _) = ui.allocate_exact_size(vec2(SEARCH_W, 22.0), Sense::hover());
    let focused = ctx.memory(|m| m.has_focus(search_id()));
    ui.painter().rect(
        rect,
        6.0,
        p.field,
        Stroke::new(1.0, if focused { p.accent } else { p.border }),
        egui::StrokeKind::Inside,
    );
    icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), Vec2::splat(13.0)),
        Icon::Search,
        p.weak,
        None,
    );
    // The shortcut, in a small key cap.
    let key = ui.painter().layout_no_wrap(
        ctx.format_shortcut(&SEARCH_SHORTCUT),
        theme::regular(theme::VERY_SMALL),
        p.weak,
    );
    let cap = Rect::from_min_max(
        pos2(rect.right() - key.size().x - 13.0, rect.top() + 3.0),
        pos2(rect.right() - 4.0, rect.bottom() - 3.0),
    );
    ui.painter().rect(
        cap,
        4.0,
        p.hover,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .galley(cap.center() - key.size() / 2.0, key, p.weak);

    let field = Rect::from_min_max(
        pos2(rect.left() + 21.0, rect.top()),
        pos2(cap.left() - 2.0, rect.bottom()),
    );
    let edit = egui::TextEdit::singleline(&mut app.chrome.search)
        .id(search_id())
        .frame(egui::Frame::NONE)
        .hint_text("Search commands")
        .font(theme::regular(theme::MEDIUM))
        .desired_width(field.width());
    let response = ui.put(field, edit);

    if app.chrome.focus_search {
        app.chrome.focus_search = false;
        response.request_focus();
    }
    if response.gained_focus() {
        app.chrome.search_open = true;
        app.chrome.search_selected = 0;
    }
    if response.changed() {
        app.chrome.search_open = true;
        app.chrome.search_selected = 0;
    }
    app.chrome.search_rects[0] = rect;

    if !app.chrome.search_open {
        return;
    }
    let found = commands::search(&app.chrome.search);
    let last = found.len().saturating_sub(1);
    let (up, down, enter, escape, pressed) = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
            i.pointer.any_pressed().then(|| i.pointer.interact_pos()),
        )
    });
    if down {
        app.chrome.search_selected = (app.chrome.search_selected + 1).min(last);
    }
    if up {
        app.chrome.search_selected = app.chrome.search_selected.saturating_sub(1);
    }
    if enter && let Some(hit) = found.get(app.chrome.search_selected.min(last)) {
        close_search(app, &ctx);
        app.run(&ctx, hit.cmd);
        return;
    }
    // A press outside the field and its list closes the list.
    let outside = pressed.is_some_and(|pos| {
        pos.is_none_or(|pos| !app.chrome.search_rects.iter().any(|r| r.contains(pos)))
    });
    if escape || outside {
        close_search(app, &ctx);
    }
}

fn close_search(app: &mut ViewerApp, ctx: &egui::Context) {
    app.chrome.search_open = false;
    app.chrome.search.clear();
    app.chrome.search_rects[1] = Rect::NOTHING;
    ctx.memory_mut(|m| m.surrender_focus(search_id()));
}

/// The commands matching the search, listed under the field.
fn search_results(app: &mut ViewerApp, ctx: &egui::Context) {
    if !app.chrome.search_open {
        return;
    }
    let field = app.chrome.search_rects[0];
    let found = commands::search(&app.chrome.search);
    let selected = app
        .chrome
        .search_selected
        .min(found.len().saturating_sub(1));
    let mut run = None;
    let area = egui::Area::new(Id::unique("command_search_results"))
        .order(Order::Foreground)
        .fixed_pos(field.left_bottom() + vec2(0.0, 5.0))
        .show(ctx, |ui| {
            let p = theme::of(ui);
            theme::card_frame(ui.visuals().dark_mode)
                .inner_margin(egui::Margin::same(4))
                .show(ui, |ui| {
                    ui.set_width(field.width() - 10.0);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    if found.is_empty() {
                        ui.add_space(3.0);
                        super::text(
                            ui,
                            "  No command by that name",
                            theme::regular(theme::MEDIUM),
                            p.weak,
                        );
                        ui.add_space(3.0);
                        return;
                    }
                    egui::ScrollArea::vertical()
                        .max_height(26.0 * 9.0)
                        .show(ui, |ui| {
                            for (index, hit) in found.iter().enumerate() {
                                let enabled = app.enabled(hit.cmd);
                                let (rect, response) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 26.0),
                                    Sense::click(),
                                );
                                if index == selected {
                                    ui.painter().rect_filled(rect, 5.0, p.accent_soft);
                                } else if response.hovered() {
                                    ui.painter().rect_filled(rect, 5.0, p.hover);
                                }
                                let ink = if enabled { p.text } else { p.weak };
                                icons::paint(
                                    ui.painter(),
                                    Rect::from_center_size(
                                        pos2(rect.left() + 13.0, rect.center().y),
                                        Vec2::splat(14.0),
                                    ),
                                    hit.cmd.icon(),
                                    if enabled { p.accent } else { p.weak },
                                    None,
                                );
                                ui.painter().text(
                                    pos2(rect.left() + 27.0, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    hit.cmd.name(),
                                    theme::regular(theme::MEDIUM),
                                    ink,
                                );
                                ui.painter().text(
                                    pos2(rect.right() - 7.0, rect.center().y),
                                    egui::Align2::RIGHT_CENTER,
                                    &hit.place,
                                    theme::regular(theme::SMALL),
                                    p.weak,
                                );
                                if response.clicked() {
                                    run = Some(hit.cmd);
                                }
                            }
                        });
                });
        });
    app.chrome.search_rects[1] = area.response.rect;
    if let Some(cmd) = run {
        close_search(app, ctx);
        app.run(ctx, cmd);
    }
}
