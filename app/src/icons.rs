// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 art-tech

//! Line icons, drawn with the painter on a 24 × 24 grid.
//!
//! With `tone` set, closed areas are filled with it first: that is the
//! two-tone look of the ribbon's tools. Without it the icon is monochrome.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Folder,
    Close,
    Plus,
    Gear,
    Help,
    Search,
    Dots,
    Grip,
    ChevronDown,
    ChevronUp,
    ChevronRight,
    Eye,
    EyeOff,
    Document,
    Properties,
    Fit,
    FitAll,
    ZoomIn,
    ZoomOut,
    Sun,
    Moon,
    Monitor,
    Invert,
    Reset,
    FindText,
    Copy,
    Terminal,
    Connect,
    Sidebar,
}

struct Pen<'a> {
    painter: &'a Painter,
    origin: Pos2,
    scale: f32,
    stroke: Stroke,
    tone: Option<Color32>,
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        pos2(
            self.origin.x + x * self.scale,
            self.origin.y + y * self.scale,
        )
    }

    fn line(&self, a: (f32, f32), b: (f32, f32)) {
        self.painter
            .line_segment([self.p(a.0, a.1), self.p(b.0, b.1)], self.stroke);
    }

    fn path(&self, points: &[(f32, f32)], closed: bool) {
        let points: Vec<Pos2> = points.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.painter.add(if closed {
            Shape::closed_line(points, self.stroke)
        } else {
            Shape::line(points, self.stroke)
        });
    }

    /// Fill a convex area with the second tone, if there is one.
    fn fill(&self, points: &[(f32, f32)]) {
        if let Some(tone) = self.tone {
            let points: Vec<Pos2> = points.iter().map(|&(x, y)| self.p(x, y)).collect();
            self.painter
                .add(Shape::convex_polygon(points, tone, Stroke::NONE));
        }
    }

    fn fill_rect(&self, min: (f32, f32), max: (f32, f32)) {
        self.fill(&[min, (max.0, min.1), max, (min.0, max.1)]);
    }

    fn circle(&self, c: (f32, f32), r: f32) {
        self.painter
            .circle_stroke(self.p(c.0, c.1), r * self.scale, self.stroke);
    }

    fn fill_circle(&self, c: (f32, f32), r: f32) {
        if let Some(tone) = self.tone {
            self.painter
                .circle_filled(self.p(c.0, c.1), r * self.scale, tone);
        }
    }

    fn dot(&self, c: (f32, f32), r: f32) {
        self.painter
            .circle_filled(self.p(c.0, c.1), r * self.scale, self.stroke.color);
    }

    fn rect(&self, min: (f32, f32), max: (f32, f32)) {
        self.fill_rect(min, max);
        self.painter.rect_stroke(
            Rect::from_min_max(self.p(min.0, min.1), self.p(max.0, max.1)),
            2.0 * self.scale,
            self.stroke,
            egui::StrokeKind::Middle,
        );
    }

    /// Points of an arc, angles in turns, clockwise on screen from "east".
    fn arc(c: (f32, f32), r: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
        let steps = 24;
        (0..=steps)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / steps as f32) * TAU;
                (c.0 + r * a.cos(), c.1 + r * a.sin())
            })
            .collect()
    }

    fn rays(&self, c: (f32, f32), inner: f32, outer: f32, count: usize) {
        for i in 0..count {
            let a = i as f32 / count as f32 * TAU;
            let (s, co) = a.sin_cos();
            self.line(
                (c.0 + inner * co, c.1 + inner * s),
                (c.0 + outer * co, c.1 + outer * s),
            );
        }
    }

    fn magnifier(&self) {
        self.fill_circle((10.5, 10.5), 6.5);
        self.circle((10.5, 10.5), 6.5);
        self.line((15.3, 15.3), (20.5, 20.5));
    }

    fn eye(&self) {
        let outline = [
            (2.5, 12.0),
            (5.5, 8.2),
            (9.0, 6.4),
            (12.0, 6.0),
            (15.0, 6.4),
            (18.5, 8.2),
            (21.5, 12.0),
            (18.5, 15.8),
            (15.0, 17.6),
            (12.0, 18.0),
            (9.0, 17.6),
            (5.5, 15.8),
        ];
        self.fill(&outline);
        self.path(&outline, true);
        self.circle((12.0, 12.0), 2.8);
    }

    fn document(&self) {
        let outline = [
            (6.0, 3.0),
            (14.0, 3.0),
            (18.5, 7.5),
            (18.5, 21.0),
            (6.0, 21.0),
        ];
        self.fill(&outline);
        self.path(&outline, true);
        self.path(&[(14.0, 3.0), (14.0, 7.5), (18.5, 7.5)], false);
    }

    fn corners(&self) {
        self.path(&[(3.0, 8.0), (3.0, 3.0), (8.0, 3.0)], false);
        self.path(&[(16.0, 3.0), (21.0, 3.0), (21.0, 8.0)], false);
        self.path(&[(21.0, 16.0), (21.0, 21.0), (16.0, 21.0)], false);
        self.path(&[(8.0, 21.0), (3.0, 21.0), (3.0, 16.0)], false);
    }
}

/// Draw `icon` centred in `rect`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32, tone: Option<Color32>) {
    let side = rect.width().min(rect.height());
    let scale = side / 24.0;
    let pen = Pen {
        painter,
        origin: rect.center() - egui::vec2(12.0, 12.0) * scale,
        scale,
        stroke: Stroke::new((1.5 * scale).max(1.15), color),
        tone,
    };
    match icon {
        Icon::Home => {
            pen.fill_rect((5.5, 10.0), (18.5, 20.0));
            pen.path(&[(3.0, 11.0), (12.0, 3.5), (21.0, 11.0)], false);
            pen.path(&[(5.5, 9.5), (5.5, 20.0), (18.5, 20.0), (18.5, 9.5)], false);
            pen.path(
                &[(10.0, 20.0), (10.0, 14.0), (14.0, 14.0), (14.0, 20.0)],
                false,
            );
        }
        Icon::Folder => {
            pen.fill_rect((3.0, 8.5), (21.0, 19.0));
            pen.path(
                &[
                    (3.0, 6.0),
                    (9.0, 6.0),
                    (11.0, 8.5),
                    (21.0, 8.5),
                    (21.0, 19.0),
                    (3.0, 19.0),
                ],
                true,
            );
        }
        Icon::Close => {
            pen.line((6.0, 6.0), (18.0, 18.0));
            pen.line((18.0, 6.0), (6.0, 18.0));
        }
        Icon::Plus => {
            pen.line((12.0, 5.0), (12.0, 19.0));
            pen.line((5.0, 12.0), (19.0, 12.0));
        }
        Icon::Gear => {
            pen.fill_circle((12.0, 12.0), 6.8);
            pen.circle((12.0, 12.0), 6.8);
            pen.circle((12.0, 12.0), 2.6);
            pen.rays((12.0, 12.0), 6.8, 9.6, 8);
        }
        Icon::Help => {
            pen.fill_circle((12.0, 12.0), 9.0);
            pen.circle((12.0, 12.0), 9.0);
            let mut hook = Pen::arc((12.0, 9.6), 2.9, -0.5, 0.2);
            hook.push((12.0, 13.4));
            hook.push((12.0, 14.2));
            pen.path(&hook, false);
            pen.dot((12.0, 17.0), 1.0);
        }
        Icon::Search => pen.magnifier(),
        Icon::Dots => {
            for x in [6.0, 12.0, 18.0] {
                pen.dot((x, 12.0), 1.6);
            }
        }
        Icon::Grip => {
            for x in [9.0, 15.0] {
                for y in [6.0, 12.0, 18.0] {
                    pen.dot((x, y), 1.5);
                }
            }
        }
        Icon::ChevronDown => pen.path(&[(7.0, 9.5), (12.0, 14.5), (17.0, 9.5)], false),
        Icon::ChevronUp => pen.path(&[(7.0, 14.5), (12.0, 9.5), (17.0, 14.5)], false),
        Icon::ChevronRight => pen.path(&[(9.5, 7.0), (14.5, 12.0), (9.5, 17.0)], false),
        Icon::Eye => pen.eye(),
        Icon::EyeOff => {
            pen.eye();
            pen.line((4.5, 4.5), (19.5, 19.5));
        }
        Icon::Document => pen.document(),
        Icon::Properties => {
            pen.document();
            pen.line((9.0, 12.0), (15.5, 12.0));
            pen.line((9.0, 16.0), (15.5, 16.0));
        }
        Icon::Fit => {
            pen.corners();
            pen.rect((8.0, 8.0), (16.0, 16.0));
        }
        Icon::FitAll => {
            pen.corners();
            pen.rect((7.0, 7.0), (13.0, 13.0));
            pen.rect((11.0, 11.0), (17.0, 17.0));
        }
        Icon::ZoomIn => {
            pen.magnifier();
            pen.line((10.5, 7.5), (10.5, 13.5));
            pen.line((7.5, 10.5), (13.5, 10.5));
        }
        Icon::ZoomOut => {
            pen.magnifier();
            pen.line((7.5, 10.5), (13.5, 10.5));
        }
        Icon::Sun => {
            pen.fill_circle((12.0, 12.0), 4.2);
            pen.circle((12.0, 12.0), 4.2);
            pen.rays((12.0, 12.0), 6.8, 9.4, 8);
        }
        Icon::Moon => {
            // A crescent: most of a circle, closed by a smaller arc.
            let mut outline = Pen::arc((11.0, 12.0), 8.5, 0.1, 0.9);
            let inner = Pen::arc((15.5, 12.0), 5.5, 0.82, 0.18);
            outline.extend(inner);
            pen.path(&outline, true);
        }
        Icon::Monitor => {
            pen.rect((3.0, 4.0), (21.0, 16.0));
            pen.line((12.0, 16.0), (12.0, 20.0));
            pen.line((8.0, 20.0), (16.0, 20.0));
        }
        Icon::Invert => {
            let half = Pen::arc((12.0, 12.0), 8.5, -0.25, 0.25);
            let fill = pen.tone.unwrap_or(color);
            let points: Vec<Pos2> = half.iter().map(|&(x, y)| pen.p(x, y)).collect();
            painter.add(Shape::convex_polygon(points, fill, Stroke::NONE));
            pen.circle((12.0, 12.0), 8.5);
            pen.line((12.0, 3.5), (12.0, 20.5));
        }
        Icon::Reset => {
            // Three quarters of a turn, ending in an arrow at the upper left.
            pen.path(&Pen::arc((12.0, 12.5), 7.5, -0.17, 0.67), false);
            pen.path(&[(3.7, 5.7), (8.4, 5.9), (6.1, 9.9)], false);
        }
        Icon::FindText => {
            pen.magnifier();
            pen.path(&[(7.8, 13.6), (10.5, 7.2), (13.2, 13.6)], false);
            pen.line((8.8, 11.4), (12.2, 11.4));
        }
        Icon::Copy => {
            pen.path(
                &[
                    (16.0, 6.5),
                    (16.0, 4.0),
                    (4.0, 4.0),
                    (4.0, 16.0),
                    (6.5, 16.0),
                ],
                false,
            );
            pen.rect((8.0, 8.0), (20.0, 20.0));
        }
        Icon::Terminal => {
            pen.rect((3.0, 4.0), (21.0, 20.0));
            pen.path(&[(7.0, 9.0), (10.5, 12.0), (7.0, 15.0)], false);
            pen.line((12.5, 15.0), (17.0, 15.0));
        }
        Icon::Connect => {
            pen.line((8.4, 10.9), (15.6, 7.1));
            pen.line((8.4, 13.1), (15.6, 16.9));
            for c in [(6.0, 12.0), (18.0, 6.0), (18.0, 18.0)] {
                pen.fill_circle(c, 2.7);
                pen.circle(c, 2.7);
            }
        }
        Icon::Sidebar => {
            pen.fill_rect((3.0, 4.0), (9.0, 20.0));
            pen.painter.rect_stroke(
                Rect::from_min_max(pen.p(3.0, 4.0), pen.p(21.0, 20.0)),
                2.0 * scale,
                pen.stroke,
                egui::StrokeKind::Middle,
            );
            pen.line((9.0, 4.0), (9.0, 20.0));
        }
    }
}
