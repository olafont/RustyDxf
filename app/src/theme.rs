// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 art-tech

//! Look of the window: colours, fonts, type sizes and the shared card frame.
//!
//! Light chrome floating over a pale grey-blue view, one blue accent, dark
//! slate text, IBM Plex Sans throughout (IBM Plex Mono for numbers).

use egui::epaint::text::{FontData, FontDefinitions, FontTweak, VariationCoords};
use egui::{Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Shadow, Stroke, TextStyle};
use std::sync::{Arc, OnceLock};

const SANS: &[u8] = include_bytes!("../../assets/fonts/ibm-plex/IBMPlexSans-Variable.ttf");
const MONO: &[u8] = include_bytes!("../../assets/fonts/ibm-plex/IBMPlexMono-Regular.ttf");

/// The four type sizes of the interface, in points.
pub const VERY_SMALL: f32 = 10.0;
pub const SMALL: f32 = 11.0;
pub const MEDIUM: f32 = 12.0;
pub const LARGE: f32 = 14.0;
/// Ribbon tabs and the window bar's menus sit one point above `MEDIUM`.
pub const TAB: f32 = 13.0;

/// Corner radius of the floating cards.
pub const CARD_RADIUS: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    SemiBold,
    Bold,
}

impl Weight {
    const ALL: [Weight; 4] = [
        Weight::Regular,
        Weight::Medium,
        Weight::SemiBold,
        Weight::Bold,
    ];

    fn font_name(self) -> &'static str {
        match self {
            Weight::Regular => "plex-regular",
            Weight::Medium => "plex-medium",
            Weight::SemiBold => "plex-semibold",
            Weight::Bold => "plex-bold",
        }
    }

    fn axis_value(self) -> f32 {
        match self {
            Weight::Regular => 400.0,
            Weight::Medium => 500.0,
            Weight::SemiBold => 600.0,
            Weight::Bold => 700.0,
        }
    }

    /// In egui a weight is a font family of its own.
    fn family(self) -> FontFamily {
        static FAMILIES: OnceLock<[FontFamily; 3]> = OnceLock::new();
        let named = FAMILIES.get_or_init(|| {
            [
                FontFamily::Name("plex-medium".into()),
                FontFamily::Name("plex-semibold".into()),
                FontFamily::Name("plex-bold".into()),
            ]
        });
        match self {
            Weight::Regular => FontFamily::Proportional,
            Weight::Medium => named[0].clone(),
            Weight::SemiBold => named[1].clone(),
            Weight::Bold => named[2].clone(),
        }
    }
}

pub fn font(weight: Weight, size: f32) -> FontId {
    FontId::new(size, weight.family())
}

pub fn regular(size: f32) -> FontId {
    font(Weight::Regular, size)
}

pub fn medium(size: f32) -> FontId {
    font(Weight::Medium, size)
}

pub fn semibold(size: f32) -> FontId {
    font(Weight::SemiBold, size)
}

pub fn bold(size: f32) -> FontId {
    font(Weight::Bold, size)
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// The font the drawing's own TEXT / MTEXT is set in. It stays egui's
/// built-in face: the core crate measures text with that same font.
pub fn drawing_font(size: f32) -> FontId {
    static FAMILY: OnceLock<FontFamily> = OnceLock::new();
    let family = FAMILY.get_or_init(|| FontFamily::Name("drawing".into()));
    FontId::new(size, family.clone())
}

/// Register IBM Plex: one family per weight, all cut from the variable font.
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    // egui's built-in faces stay as fallbacks (symbols such as the ⌘ key).
    let fallback_sans = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let fallback_mono = defs
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    for weight in Weight::ALL {
        let tweak = FontTweak {
            coords: VariationCoords::new([(b"wght", weight.axis_value())]),
            ..Default::default()
        };
        defs.font_data.insert(
            weight.font_name().to_owned(),
            Arc::new(FontData::from_static(SANS).tweak(tweak)),
        );
        let mut chain = vec![weight.font_name().to_owned()];
        chain.extend(fallback_sans.iter().cloned());
        defs.families.insert(weight.family(), chain);
    }
    defs.font_data.insert(
        "plex-mono".to_owned(),
        Arc::new(FontData::from_static(MONO)),
    );
    let mut chain = vec!["plex-mono".to_owned()];
    chain.extend(fallback_mono);
    defs.families.insert(FontFamily::Monospace, chain);
    defs.families
        .insert(FontFamily::Name("drawing".into()), fallback_sans);
    ctx.set_fonts(defs);
}

/// Colours of one theme.
pub struct Palette {
    /// The window bar and what is written on it.
    pub bar: Color32,
    pub bar_text: Color32,
    pub bar_dim: Color32,
    pub bar_pill: Color32,
    pub bar_hover: Color32,
    /// Background of the main view.
    pub view: Color32,
    /// Floating cards.
    pub card: Color32,
    pub border: Color32,
    pub field: Color32,
    pub hover: Color32,
    pub text: Color32,
    pub weak: Color32,
    pub accent: Color32,
    /// Fill behind the selected tab and active tools.
    pub accent_soft: Color32,
    /// Second tone of the ribbon's two-tone icons.
    pub accent_tone: Color32,
    pub error: Color32,
    pub warn: Color32,
    pub ok: Color32,
    pub tooltip: Color32,
}

const LIGHT: Palette = Palette {
    bar: Color32::from_rgb(0x1B, 0x2A, 0x4A),
    bar_text: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    bar_dim: Color32::from_rgb(0xA6, 0xB1, 0xC6),
    bar_pill: Color32::from_rgb(0x36, 0x45, 0x66),
    bar_hover: Color32::from_rgb(0x29, 0x38, 0x59),
    view: Color32::from_rgb(0xE4, 0xEA, 0xF2),
    card: Color32::from_rgb(0xFB, 0xFC, 0xFD),
    border: Color32::from_rgb(0xD3, 0xD9, 0xE2),
    field: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    hover: Color32::from_rgb(0xEC, 0xF0, 0xF6),
    text: Color32::from_rgb(0x24, 0x31, 0x48),
    weak: Color32::from_rgb(0x6C, 0x78, 0x8D),
    accent: Color32::from_rgb(0x25, 0x63, 0xEB),
    accent_soft: Color32::from_rgb(0xDD, 0xE8, 0xFD),
    accent_tone: Color32::from_rgb(0xBC, 0xD2, 0xFA),
    error: Color32::from_rgb(0xC9, 0x2A, 0x2A),
    warn: Color32::from_rgb(0xA8, 0x6A, 0x00),
    ok: Color32::from_rgb(0x2F, 0xB3, 0x6B),
    tooltip: Color32::from_rgb(0x1F, 0x29, 0x3B),
};

const DARK: Palette = Palette {
    bar: Color32::from_rgb(0x12, 0x1A, 0x2E),
    bar_text: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    bar_dim: Color32::from_rgb(0x93, 0x9F, 0xB6),
    bar_pill: Color32::from_rgb(0x2D, 0x3A, 0x58),
    bar_hover: Color32::from_rgb(0x20, 0x2B, 0x46),
    view: Color32::from_rgb(24, 26, 31),
    card: Color32::from_rgb(0x26, 0x2B, 0x35),
    border: Color32::from_rgb(0x3B, 0x43, 0x51),
    field: Color32::from_rgb(0x1C, 0x20, 0x28),
    hover: Color32::from_rgb(0x32, 0x39, 0x46),
    text: Color32::from_rgb(0xDD, 0xE3, 0xEC),
    weak: Color32::from_rgb(0x8F, 0x9A, 0xAC),
    accent: Color32::from_rgb(0x6A, 0xA3, 0xFF),
    accent_soft: Color32::from_rgb(0x2A, 0x3F, 0x66),
    accent_tone: Color32::from_rgb(0x34, 0x52, 0x8A),
    error: Color32::from_rgb(0xFF, 0x7B, 0x72),
    warn: Color32::from_rgb(0xE6, 0xBE, 0x5A),
    ok: Color32::from_rgb(0x4C, 0xD0, 0x8A),
    tooltip: Color32::from_rgb(0x0E, 0x12, 0x1B),
};

pub fn palette(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

/// The palette of the theme `ui` is drawn in.
pub fn of(ui: &egui::Ui) -> &'static Palette {
    palette(ui.visuals().dark_mode)
}

fn soft_shadow(dark: bool) -> Shadow {
    Shadow {
        offset: [0, 2],
        blur: 10,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 90 } else { 34 }),
    }
}

/// A floating card: near-white, rounded, hairline border, soft shadow.
pub fn card_frame(dark: bool) -> Frame {
    let p = palette(dark);
    Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .shadow(soft_shadow(dark))
}

/// Tooltips and toasts: a small dark pill.
pub fn pill_frame(dark: bool) -> Frame {
    Frame::new()
        .fill(palette(dark).tooltip)
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(9, 4))
}

/// Apply the type scale and colours to both of egui's themes.
pub fn install_style(ctx: &egui::Context) {
    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        ctx.style_mut_of(theme, |style| {
            let p = palette(dark);
            style.text_styles = [
                (TextStyle::Small, regular(SMALL)),
                (TextStyle::Body, regular(MEDIUM)),
                (TextStyle::Button, medium(MEDIUM)),
                (TextStyle::Heading, semibold(LARGE)),
                (TextStyle::Monospace, mono(MEDIUM)),
            ]
            .into();
            style.spacing.item_spacing = egui::vec2(6.0, 5.0);
            style.spacing.button_padding = egui::vec2(9.0, 3.0);
            style.spacing.interact_size.y = 22.0;
            style.spacing.menu_margin = Margin::same(5);
            style.spacing.window_margin = Margin::same(14);
            style.interaction.selectable_labels = false;

            let v = &mut style.visuals;
            *v = if dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            };
            v.panel_fill = p.card;
            v.window_fill = p.card;
            v.window_stroke = Stroke::new(1.0, p.border);
            v.window_corner_radius = CornerRadius::same(CARD_RADIUS);
            v.menu_corner_radius = CornerRadius::same(CARD_RADIUS);
            v.window_shadow = soft_shadow(dark);
            v.popup_shadow = soft_shadow(dark);
            v.extreme_bg_color = p.field;
            v.hyperlink_color = p.accent;
            v.selection.bg_fill = p.accent_soft;
            v.selection.stroke = Stroke::new(1.0, p.accent);
            v.error_fg_color = p.error;
            v.warn_fg_color = p.warn;

            let radius = CornerRadius::same(6);
            let w = &mut v.widgets;
            w.noninteractive.fg_stroke.color = p.text;
            w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
            w.noninteractive.corner_radius = radius;
            w.inactive.fg_stroke.color = p.text;
            w.inactive.weak_bg_fill = p.hover;
            w.inactive.bg_fill = p.hover;
            w.inactive.bg_stroke = Stroke::new(1.0, p.border);
            w.inactive.corner_radius = radius;
            w.hovered.fg_stroke.color = p.text;
            w.hovered.weak_bg_fill = p.accent_soft;
            w.hovered.bg_fill = p.accent_soft;
            w.hovered.bg_stroke = Stroke::new(1.0, p.accent);
            w.hovered.corner_radius = radius;
            w.hovered.expansion = 0.0;
            w.active.fg_stroke.color = p.text;
            w.active.weak_bg_fill = p.accent_tone;
            w.active.bg_fill = p.accent_tone;
            w.active.bg_stroke = Stroke::new(1.0, p.accent);
            w.active.corner_radius = radius;
            w.active.expansion = 0.0;
            w.open.fg_stroke.color = p.text;
            w.open.weak_bg_fill = p.accent_soft;
            w.open.bg_fill = p.accent_soft;
            w.open.bg_stroke = Stroke::new(1.0, p.border);
            w.open.corner_radius = radius;
        });
    }
}
