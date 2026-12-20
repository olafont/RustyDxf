// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 art-tech

//! The viewer application: document state, background loading, the camera,
//! input handling and the IPC jobs coming from other RustyDxf processes.

use crate::commands::Cmd;
use crate::gpu;
use crate::ipc::{self, Request, Response, ViewerState};
use crate::settings::{Settings, Theme};
use crate::theme;
use crate::ui::{VIEW_INSET_BOTTOM, VIEW_INSET_TOP};
use egui::{Color32, Key, KeyboardShortcut, Modifiers, PointerButton, Sense};
use rustydxf_core::brand;
use rustydxf_core::camera::Camera;
use rustydxf_core::geom::{BBox, Vec2, vec2};
use rustydxf_core::model::{Drawing, HAlign, VAlign, text_corners};
use rustydxf_core::render::ViewUniform;
use rustydxf_core::tessellate::{Mesh, TessellateOptions, TextItem, tessellate};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub const OPEN_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
pub const CLOSE_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::W);
pub const PREFS_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma);
pub const SEARCH_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::K);
pub const FIND_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);

/// One step of the zoom buttons and keys.
const ZOOM_STEP: f64 = 1.25;

/// Most text labels drawn in one frame.
const MAX_TEXTS_PER_FRAME: usize = 4000;
/// Text smaller than this (in points) is not drawn.
const MIN_TEXT_POINTS: f32 = 2.5;
/// Ratio of font size to cap height for egui's default proportional font.
const FONT_SIZE_PER_CAP_HEIGHT: f32 = 1.45;

/// A drawing open in a tab.
pub struct Document {
    /// Names the drawing's GPU buffers.
    pub id: u64,
    pub drawing: Arc<Drawing>,
    pub texts: Vec<TextItem>,
    /// Origin of the GPU buffers (see `Mesh::origin`).
    pub origin: Vec2,
    pub visible: Vec<bool>,
    visible_shared: Arc<[bool]>,
    /// Camera in screen points (not physical pixels).
    camera: Camera,
    fit_requested: bool,
}

impl Document {
    pub fn set_visible(&mut self, layer: usize, on: bool) {
        if let Some(v) = self.visible.get_mut(layer) {
            *v = on;
            self.visible_shared = self.visible.clone().into();
        }
    }

    pub fn set_all_visible(&mut self, on: bool) {
        self.visible.iter_mut().for_each(|v| *v = on);
        self.visible_shared = self.visible.clone().into();
    }

    pub fn invert_visible(&mut self) {
        self.visible.iter_mut().for_each(|v| *v = !*v);
        self.visible_shared = self.visible.clone().into();
    }

    /// Show the layers as the file stores them.
    pub fn reset_visible(&mut self) {
        self.visible = self
            .drawing
            .layers
            .iter()
            .map(|l| l.visible_by_default())
            .collect();
        self.visible_shared = self.visible.clone().into();
    }

    pub fn all_visible(&self) -> bool {
        self.visible.iter().all(|v| *v)
    }

    pub fn zoom(&self) -> f64 {
        self.camera.zoom
    }

    /// Show exactly the named layers (case-insensitive).
    fn show_only(&mut self, names: &[String]) {
        for (i, layer) in self.drawing.layers.iter().enumerate() {
            self.visible[i] = names.iter().any(|n| n.eq_ignore_ascii_case(&layer.name));
        }
        self.visible_shared = self.visible.clone().into();
    }
}

struct Loaded {
    drawing: Drawing,
    mesh: Mesh,
}

/// View settings to apply once a file requested over IPC has loaded.
#[derive(Default)]
struct PendingView {
    layers: Option<Vec<String>>,
    bbox: Option<[f64; 4]>,
}

struct Loading {
    path: PathBuf,
    started: Instant,
    rx: mpsc::Receiver<Result<Loaded, String>>,
    view: PendingView,
    replies: Vec<mpsc::Sender<Response>>,
}

pub struct ViewerApp {
    /// The open drawings, in tab order.
    pub docs: Vec<Document>,
    /// The tab shown; `None` is the start page.
    pub active: Option<usize>,
    next_doc_id: u64,
    loading: Option<Loading>,
    /// Size of the drawing area in points, as of the last frame.
    view_size: (f64, f64),
    /// The drawing area on screen, as of the last frame.
    pub view_rect: egui::Rect,
    pub cursor_world: Option<Vec2>,
    /// State of the window's chrome (panels, ribbon, dialogs).
    pub chrome: crate::ui::Chrome,
    pub settings: Settings,
    /// Why the last attempt to save the preferences failed, if it did.
    pub settings_error: Option<String>,
    pub error: Option<String>,
    pub toast: Option<(String, Instant)>,
    render_state: Option<egui_wgpu::RenderState>,
    ipc_jobs: mpsc::Receiver<ipc::Job>,
    ipc_server: Option<ipc::Server>,
    /// The macOS menu bar; `None` where the in-window menu is used.
    native_menu: Option<crate::platform::NativeMenu>,
    /// The traffic lights, moved down into the window bar (macOS).
    traffic_lights: crate::platform::TrafficLights,
}

impl ViewerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial: Vec<PathBuf>) -> Self {
        let settings = Settings::load();
        theme::install_fonts(&cc.egui_ctx);
        theme::install_style(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, settings.theme);

        if let Some(rs) = &cc.wgpu_render_state {
            gpu::install(rs);
        }

        // Other RustyDxf processes (a second launch, the MCP server) reach
        // this window through the IPC endpoint.
        let (tx, ipc_jobs) = mpsc::channel();
        let ctx = cc.egui_ctx.clone();
        let ipc_server = match ipc::Server::start(tx, move || ctx.request_repaint()) {
            Ok(s) => Some(s),
            Err(e) => {
                log::warn!("IPC endpoint unavailable (single-instance and live MCP disabled): {e}");
                None
            }
        };

        crate::platform::register_repaint(cc.egui_ctx.clone());

        let mut app = ViewerApp {
            docs: Vec::new(),
            active: None,
            next_doc_id: 1,
            loading: None,
            view_size: (0.0, 0.0),
            view_rect: egui::Rect::NOTHING,
            cursor_world: None,
            chrome: crate::ui::Chrome::new(&cc.egui_ctx),
            settings,
            settings_error: None,
            error: None,
            toast: None,
            render_state: cc.wgpu_render_state.clone(),
            ipc_jobs,
            ipc_server,
            native_menu: crate::platform::NativeMenu::install(&cc.egui_ctx),
            traffic_lights: Default::default(),
        };
        if let Some(path) = initial.into_iter().next_back() {
            app.open(&cc.egui_ctx, path, PendingView::default(), None);
        }
        app
    }

    /// Apply and persist the preferences after the user changed them.
    pub fn settings_changed(&mut self, ctx: &egui::Context) {
        apply_theme(ctx, self.settings.theme);
        self.settings_error = self.settings.save().err().map(|e| format!("{e:#}"));
    }

    pub fn mcp_live(&self) -> bool {
        self.ipc_server
            .as_ref()
            .is_some_and(|s| s.mcp_clients() > 0)
    }

    pub fn loading_name(&self) -> Option<String> {
        self.loading.as_ref().map(|l| file_name(&l.path))
    }

    /// The drawing in the active tab.
    pub fn doc(&self) -> Option<&Document> {
        self.active.and_then(|i| self.docs.get(i))
    }

    pub fn doc_mut(&mut self) -> Option<&mut Document> {
        self.active.and_then(|i| self.docs.get_mut(i))
    }

    /// Whether `cmd` can run now.
    pub fn enabled(&self, cmd: Cmd) -> bool {
        !cmd.needs_document() || self.doc().is_some()
    }

    /// Whether `cmd` is a switch that is currently on.
    pub fn checked(&self, cmd: Cmd) -> bool {
        match cmd {
            Cmd::ToggleBrowser => self.chrome.show_browser,
            Cmd::ThemeLight => self.settings.theme == Theme::Light,
            Cmd::ThemeDark => self.settings.theme == Theme::Dark,
            Cmd::ThemeSystem => self.settings.theme == Theme::System,
            _ => false,
        }
    }

    /// Run a command from the ribbon, a menu, the search or a shortcut.
    pub fn run(&mut self, ctx: &egui::Context, cmd: Cmd) {
        if !self.enabled(cmd) {
            return;
        }
        match cmd {
            Cmd::Open => self.open_dialog(ctx),
            Cmd::Close => {
                if let Some(index) = self.active {
                    self.close_document(ctx, index);
                }
            }
            Cmd::Home => self.activate(ctx, None),
            Cmd::Settings => self.chrome.show_prefs = true,
            Cmd::About => self.chrome.show_about = true,
            Cmd::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Cmd::SearchCommands => self.chrome.focus_search = true,
            Cmd::Fit => self.fit(false),
            Cmd::FitAll => self.fit(true),
            Cmd::ZoomIn => self.zoom_by(ZOOM_STEP),
            Cmd::ZoomOut => self.zoom_by(1.0 / ZOOM_STEP),
            Cmd::ToggleBrowser => self.chrome.show_browser = !self.chrome.show_browser,
            Cmd::ResetPanels => {
                self.chrome.browser_offset = egui::Vec2::ZERO;
                self.chrome.browser_collapsed = false;
                self.chrome.show_browser = true;
            }
            Cmd::ThemeLight => self.set_theme(ctx, Theme::Light),
            Cmd::ThemeDark => self.set_theme(ctx, Theme::Dark),
            Cmd::ThemeSystem => self.set_theme(ctx, Theme::System),
            Cmd::LayersAll => self.with_doc(|d| d.set_all_visible(true)),
            Cmd::LayersNone => self.with_doc(|d| d.set_all_visible(false)),
            Cmd::LayersInvert => self.with_doc(Document::invert_visible),
            Cmd::LayersReset => self.with_doc(Document::reset_visible),
            Cmd::Properties => self.chrome.show_properties = true,
            Cmd::FindText => {
                self.chrome.show_find = true;
                self.chrome.focus_find = true;
            }
            Cmd::CopyPath => {
                let path = self.doc().and_then(|d| d.drawing.path.clone());
                if let Some(path) = path {
                    ctx.copy_text(path.display().to_string());
                    self.say("File path copied to the clipboard");
                }
            }
            Cmd::CopyMcpConfig => self.copy_mcp_config(ctx),
            Cmd::CopyClaudeCommand => match crate::mcp::claude_code_command() {
                Ok(command) => {
                    ctx.copy_text(command);
                    self.say("Claude Code command copied to the clipboard");
                }
                Err(e) => self.error = Some(format!("Cannot build the command: {e}")),
            },
        }
    }

    fn with_doc(&mut self, change: impl FnOnce(&mut Document)) {
        if let Some(doc) = self.doc_mut() {
            change(doc);
        }
    }

    fn set_theme(&mut self, ctx: &egui::Context, theme: Theme) {
        if self.settings.theme != theme {
            self.settings.theme = theme;
            self.settings_changed(ctx);
        }
    }

    /// Show a short message at the bottom of the view.
    pub fn say(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }

    /// Switch to a tab, or to the start page.
    pub fn activate(&mut self, ctx: &egui::Context, index: Option<usize>) {
        self.active = index.filter(|i| *i < self.docs.len());
        let name = self.doc().map(|d| d.drawing.file_name());
        set_title(ctx, name.as_deref());
    }

    pub fn open_dialog(&mut self, ctx: &egui::Context) {
        let picked = rfd::FileDialog::new()
            .set_title("Open DXF")
            .add_filter("DXF drawing", &["dxf", "DXF"])
            .add_filter("All files", &["*"])
            .pick_file();
        if let Some(path) = picked {
            self.open(ctx, path, PendingView::default(), None);
        }
    }

    /// Start loading a file on a background thread.
    fn open(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
        view: PendingView,
        reply: Option<mpsc::Sender<Response>>,
    ) {
        // A newer request supersedes one still loading.
        if let Some(old) = self.loading.take() {
            for r in old.replies {
                let _ = r.send(Response::error("superseded by a newer open request"));
            }
        }
        let (tx, rx) = mpsc::channel();
        let (thread_path, thread_ctx) = (path.clone(), ctx.clone());
        let spawned = std::thread::Builder::new()
            .name("rustydxf-load".into())
            .spawn(move || {
                let result = rustydxf_core::load_file(&thread_path)
                    .map(|drawing| {
                        let mesh = tessellate(&drawing, TessellateOptions::default());
                        Loaded { drawing, mesh }
                    })
                    .map_err(|e| e.to_string());
                let _ = tx.send(result);
                thread_ctx.request_repaint();
            });
        if let Err(e) = spawned {
            let message = format!("cannot start the loader thread: {e}");
            if let Some(r) = reply {
                let _ = r.send(Response::error(message.clone()));
            }
            self.error = Some(message);
            return;
        }
        self.error = None;
        self.loading = Some(Loading {
            path,
            started: Instant::now(),
            rx,
            view,
            replies: reply.into_iter().collect(),
        });
    }

    /// Close the tab at `index`.
    pub fn close_document(&mut self, ctx: &egui::Context, index: usize) {
        if index >= self.docs.len() {
            return;
        }
        let doc = self.docs.remove(index);
        if let Some(rs) = &self.render_state {
            gpu::remove_mesh(rs, doc.id);
        }
        self.error = None;
        let next = match self.active {
            Some(active) if active == index => {
                // The neighbour takes its place; the start page when none is left.
                (!self.docs.is_empty()).then(|| index.min(self.docs.len() - 1))
            }
            Some(active) if active > index => Some(active - 1),
            other => other,
        };
        self.activate(ctx, next);
    }

    /// Frame the active drawing: its visible layers, or all of it.
    fn fit(&mut self, all_layers: bool) {
        let Some(doc) = self.doc() else { return };
        let visible = if all_layers {
            None
        } else {
            rustydxf_core::query::visible_extents(&doc.drawing, &doc.visible)
        };
        let camera = visible.or(doc.drawing.bbox).map(|b| self.framed(&b, 0.04));
        if let Some(doc) = self.doc_mut() {
            if let Some(camera) = camera {
                doc.camera = camera;
            }
            doc.fit_requested = false;
        }
    }

    /// The part of the drawing area the floating cards leave free, as
    /// (top, height) in points from the top of the area.
    fn free_band(&self) -> (f64, f64) {
        let (_, h) = self.effective_view_size();
        let free = h - (VIEW_INSET_TOP + VIEW_INSET_BOTTOM) as f64;
        if free >= 80.0 {
            (VIEW_INSET_TOP as f64, free)
        } else {
            (0.0, h)
        }
    }

    /// A camera that frames `bbox` in the free part of the drawing area.
    fn framed(&self, bbox: &BBox, margin: f64) -> Camera {
        let (w, h) = self.effective_view_size();
        let (top, free) = self.free_band();
        let mut camera = Camera::fit(bbox, (w, free), margin);
        // `fit` centres in the whole area; move to the middle of the band.
        camera.pan(vec2(0.0, top + free / 2.0 - h / 2.0));
        camera
    }

    /// The world rectangle seen in the free part of the drawing area.
    fn visible_world(&self, camera: &Camera) -> BBox {
        let size = self.effective_view_size();
        let (top, free) = self.free_band();
        BBox::from_corners(
            camera.screen_to_world(vec2(0.0, top), size),
            camera.screen_to_world(vec2(size.0, top + free), size),
        )
    }

    fn zoom_by(&mut self, factor: f64) {
        let size = self.effective_view_size();
        let (top, free) = self.free_band();
        let anchor = vec2(size.0 / 2.0, top + free / 2.0);
        if let Some(doc) = self.doc_mut() {
            doc.camera.zoom_about(anchor, factor, size);
        }
    }

    /// Centre the view on a point, at a zoom where `height` (in drawing
    /// units) is comfortable to read.
    pub fn show_point(&mut self, at: [f64; 2], height: f64) {
        let reach = if height.is_finite() && height > 0.0 {
            height * 12.0
        } else {
            10.0
        };
        let bbox = BBox::from_corners(
            vec2(at[0] - reach, at[1] - reach),
            vec2(at[0] + reach, at[1] + reach),
        );
        let camera = self.framed(&bbox, 0.0);
        if let Some(doc) = self.doc_mut() {
            doc.camera = camera;
            doc.fit_requested = false;
        }
    }

    fn effective_view_size(&self) -> (f64, f64) {
        if self.view_size.0 >= 1.0 && self.view_size.1 >= 1.0 {
            self.view_size
        } else {
            (1000.0, 700.0)
        }
    }

    fn state(&self) -> ViewerState {
        let mut s = ViewerState {
            loading: self.loading.is_some(),
            zoom: Camera::default().zoom,
            ..Default::default()
        };
        if let Some(doc) = self.doc() {
            s.zoom = doc.camera.zoom;
            s.file = doc.drawing.path.as_ref().map(|p| p.display().to_string());
            let b = self.visible_world(&doc.camera);
            s.viewport_bbox = Some([b.min.x, b.min.y, b.max.x, b.max.y]);
            for (layer, visible) in doc.drawing.layers.iter().zip(&doc.visible) {
                if *visible {
                    s.visible_layers.push(layer.name.clone());
                } else {
                    s.hidden_layers.push(layer.name.clone());
                }
            }
            s.entity_count = doc.drawing.entities.len();
            s.units = doc.drawing.header.units.clone();
        }
        s
    }

    fn apply_view(&mut self, view: &PendingView) {
        if let (Some(names), Some(doc)) = (&view.layers, self.doc_mut()) {
            doc.show_only(names);
        }
        match view.bbox {
            Some([x0, y0, x1, y1]) if [x0, y0, x1, y1].iter().all(|v| v.is_finite()) => {
                let b = BBox::from_corners(vec2(x0, y0), vec2(x1, y1));
                let camera = self.framed(&b, 0.0);
                if let Some(doc) = self.doc_mut() {
                    doc.camera = camera;
                    doc.fit_requested = false;
                }
            }
            _ if view.layers.is_some() => self.fit(false),
            _ => {}
        }
    }

    /// The tab showing `path`, if it is open.
    fn tab_of(&self, path: &Path) -> Option<usize> {
        self.docs.iter().position(|d| {
            d.drawing
                .path
                .as_deref()
                .is_some_and(|open| same_file(open, path))
        })
    }

    fn finish_loading(&mut self, ctx: &egui::Context) {
        let Some(loading) = &self.loading else { return };
        let result = match loading.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("the loader stopped unexpectedly".into()),
        };
        let Some(loading) = self.loading.take() else {
            return;
        };
        match result {
            Ok(loaded) => {
                log::info!(
                    "loaded {} ({} entities) in {:.0?}",
                    loading.path.display(),
                    loaded.drawing.entities.len(),
                    loading.started.elapsed()
                );
                let id = self.next_doc_id;
                self.next_doc_id += 1;
                if let Some(rs) = &self.render_state {
                    gpu::set_mesh(rs, id, &loaded.mesh);
                }
                let visible: Vec<bool> = loaded
                    .drawing
                    .layers
                    .iter()
                    .map(|l| l.visible_by_default())
                    .collect();
                let doc = Document {
                    id,
                    visible_shared: visible.clone().into(),
                    visible,
                    origin: loaded.mesh.origin,
                    texts: loaded.mesh.texts,
                    drawing: Arc::new(loaded.drawing),
                    camera: Camera::default(),
                    fit_requested: true,
                };
                // A file that is already open is reloaded in its own tab.
                let index = match self.tab_of(&loading.path) {
                    Some(index) => {
                        let old = std::mem::replace(&mut self.docs[index], doc);
                        if let Some(rs) = &self.render_state {
                            gpu::remove_mesh(rs, old.id);
                        }
                        index
                    }
                    None => {
                        self.docs.push(doc);
                        self.docs.len() - 1
                    }
                };
                self.activate(ctx, Some(index));
                self.error = None;
                if self.view_size.0 >= 1.0 {
                    self.fit(false);
                }
                self.apply_view(&loading.view);
                let state = self.state();
                for r in loading.replies {
                    let _ = r.send(Response::ok(Some(state.clone())));
                }
            }
            Err(message) => {
                let text = format!("Cannot open {}: {message}", file_name(&loading.path));
                log::warn!("{text}");
                for r in loading.replies {
                    let _ = r.send(Response::error(text.clone()));
                }
                self.error = Some(text);
            }
        }
    }

    fn handle_ipc(&mut self, ctx: &egui::Context) {
        while let Ok(job) = self.ipc_jobs.try_recv() {
            // Hello and Focus stay allowed; they reveal and change nothing.
            let controls_viewer = matches!(job.request, Request::State | Request::Open { .. });
            if job.from_mcp && controls_viewer && !self.settings.mcp.allow_viewer_control {
                let _ = job.reply.send(Response::error(
                    "MCP control of the viewer is turned off in the RustyDxf settings",
                ));
                continue;
            }
            match job.request {
                Request::Hello { .. } => {
                    let _ = job.reply.send(Response::ok(None));
                }
                Request::State => {
                    let _ = job.reply.send(Response::ok(Some(self.state())));
                }
                Request::Focus => {
                    focus_window(ctx);
                    let _ = job.reply.send(Response::ok(Some(self.state())));
                }
                Request::Open { path, layers, bbox } => {
                    focus_window(ctx);
                    let path = PathBuf::from(path);
                    let view = PendingView { layers, bbox };
                    let open_tab = if self.loading.is_none() {
                        self.tab_of(&path)
                    } else {
                        None
                    };
                    if let Some(index) = open_tab {
                        // Already open: show its tab and adjust the view.
                        self.activate(ctx, Some(index));
                        self.apply_view(&view);
                        let _ = job.reply.send(Response::ok(Some(self.state())));
                    } else {
                        self.open(ctx, path, view, Some(job.reply));
                    }
                }
            }
        }
    }

    fn handle_menu(&mut self, ctx: &egui::Context) {
        use crate::platform::MenuAction;
        let Some(menu) = &self.native_menu else {
            return;
        };
        for action in menu.take_actions() {
            match action {
                MenuAction::About => self.run(ctx, Cmd::About),
                MenuAction::Preferences => self.run(ctx, Cmd::Settings),
                MenuAction::Open => self.run(ctx, Cmd::Open),
                MenuAction::Close => self.close_document_or_window(ctx),
                MenuAction::ZoomExtents => self.run(ctx, Cmd::Fit),
                MenuAction::ToggleLayers => self.run(ctx, Cmd::ToggleBrowser),
                MenuAction::CopyMcpConfig => self.run(ctx, Cmd::CopyMcpConfig),
            }
        }
        if let Some(menu) = &self.native_menu {
            menu.sync(self.doc().is_some(), self.chrome.show_browser);
        }
    }

    pub fn copy_mcp_config(&mut self, ctx: &egui::Context) {
        match crate::mcp::client_config_json() {
            Ok(json) => {
                ctx.copy_text(json);
                self.say("MCP config copied to the clipboard");
            }
            Err(e) => self.error = Some(format!("Cannot build the MCP config: {e}")),
        }
    }

    fn close_document_or_window(&mut self, ctx: &egui::Context) {
        if let Some(index) = self.active {
            self.close_document(ctx, index);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (open, close, prefs, search, find) = ctx.input_mut(|i| {
            (
                i.consume_shortcut(&OPEN_SHORTCUT),
                i.consume_shortcut(&CLOSE_SHORTCUT),
                i.consume_shortcut(&PREFS_SHORTCUT),
                i.consume_shortcut(&SEARCH_SHORTCUT),
                i.consume_shortcut(&FIND_SHORTCUT),
            )
        });
        if open {
            self.run(ctx, Cmd::Open);
        }
        if prefs {
            self.run(ctx, Cmd::Settings);
        }
        if close {
            self.close_document_or_window(ctx);
        }
        if search {
            self.run(ctx, Cmd::SearchCommands);
        }
        if find {
            self.run(ctx, Cmd::FindText);
        }
        // Plain keys, unless a text field is being typed in.
        if !ctx.egui_wants_keyboard_input() {
            let (fit, zoom_in, zoom_out) = ctx.input(|i| {
                let plain = i.modifiers.is_none() || i.modifiers.shift_only();
                (
                    i.modifiers.is_none() && i.key_pressed(Key::F),
                    plain && (i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals)),
                    i.modifiers.is_none() && i.key_pressed(Key::Minus),
                )
            });
            if fit {
                self.run(ctx, Cmd::Fit);
            }
            if zoom_in {
                self.run(ctx, Cmd::ZoomIn);
            }
            if zoom_out {
                self.run(ctx, Cmd::ZoomOut);
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if let Some(path) = dropped.into_iter().next_back()
            && !path.as_os_str().is_empty()
        {
            self.open(ctx, path, PendingView::default(), None);
        }
    }

    /// The drawing area: input, the GPU paint callback and text labels.
    pub fn viewport(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        let size = (rect.width() as f64, rect.height() as f64);
        self.view_size = size;
        self.view_rect = rect;
        if size.0 < 1.0 || size.1 < 1.0 {
            return;
        }
        if self.doc().is_some_and(|d| d.fit_requested) {
            self.fit(false);
        }

        self.navigate(ui, &response, rect);

        let painter = ui.painter_at(rect);
        if let Some(doc) = self.doc() {
            // Geometry: one paint callback; only the view uniform changes.
            let ppp = ui.ctx().pixels_per_point() as f64;
            let px_camera = Camera {
                center: doc.camera.center,
                zoom: doc.camera.zoom * ppp,
            };
            let view = ViewUniform::new(
                &px_camera,
                doc.origin,
                (size.0 * ppp, size.1 * ppp),
                (1.25 * ppp) as f32,
                ui.visuals().dark_mode,
            );
            painter.add(egui_wgpu::Callback::new_paint_callback(
                rect,
                gpu::DrawCallback {
                    doc: doc.id,
                    view,
                    visible: doc.visible_shared.clone(),
                },
            ));
            self.paint_texts(&painter, rect, doc);
        } else if self.loading.is_none() {
            crate::ui::start_page(self, ui, self.free_rect(rect));
        }

        let palette = theme::of(ui);
        if let Some(loading) = &self.loading {
            let center = self.free_rect(rect).center();
            egui::Spinner::new()
                .size(32.0)
                .color(palette.accent)
                .paint_at(
                    ui,
                    egui::Rect::from_center_size(center, egui::vec2(32.0, 32.0)),
                );
            painter.text(
                center + egui::vec2(0.0, 34.0),
                egui::Align2::CENTER_CENTER,
                format!("Loading {}…", file_name(&loading.path)),
                theme::regular(theme::MEDIUM),
                palette.text,
            );
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
    }

    /// The part of the drawing area `rect` left free by the floating cards.
    fn free_rect(&self, rect: egui::Rect) -> egui::Rect {
        let (top, free) = self.free_band();
        egui::Rect::from_min_size(
            rect.left_top() + egui::vec2(0.0, top as f32),
            egui::vec2(rect.width(), free as f32),
        )
    }

    fn navigate(&mut self, ui: &egui::Ui, response: &egui::Response, rect: egui::Rect) {
        let size = self.view_size;
        let to_local = |p: egui::Pos2| vec2((p.x - rect.left()) as f64, (p.y - rect.top()) as f64);

        let hover = response.hover_pos();
        let Some(index) = self.active.filter(|i| *i < self.docs.len()) else {
            self.cursor_world = None;
            return;
        };
        let camera = &mut self.docs[index].camera;
        self.cursor_world = hover.map(|p| camera.screen_to_world(to_local(p), size));

        // Drag to pan: middle button, space + drag, or a plain primary drag.
        let space = ui.input(|i| i.key_down(Key::Space));
        if response.dragged_by(PointerButton::Middle)
            || response.dragged_by(PointerButton::Primary)
            || (space && response.dragged())
        {
            let d = response.drag_delta();
            camera.pan(vec2(d.x as f64, d.y as f64));
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if space && response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }

        let Some(hover) = hover else { return };
        let anchor = to_local(hover);

        // Pinch gestures and ctrl/cmd + scroll arrive as a zoom factor.
        let zoom = ui.input(|i| i.zoom_delta());
        if zoom != 1.0 {
            camera.zoom_about(anchor, zoom as f64, size);
        }

        // A mouse wheel (line/page units) zooms around the cursor; a
        // trackpad or Magic Mouse (point units) pans, as in other macOS apps.
        let (wheel, pan) = ui.input(|i| {
            let mut wheel = 0.0f32;
            let mut pan = egui::Vec2::ZERO;
            for event in &i.raw.events {
                if let egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } = event
                {
                    if modifiers.ctrl || modifiers.command {
                        continue; // Already reported through zoom_delta().
                    }
                    match unit {
                        egui::MouseWheelUnit::Point => pan += *delta,
                        egui::MouseWheelUnit::Line => wheel += delta.y,
                        egui::MouseWheelUnit::Page => wheel += delta.y * 10.0,
                    }
                }
            }
            (wheel, pan)
        });
        if wheel != 0.0 {
            let factor = (wheel as f64 * 0.18).clamp(-2.0, 2.0).exp();
            camera.zoom_about(anchor, factor, size);
        }
        if pan != egui::Vec2::ZERO {
            camera.pan(vec2(pan.x as f64, pan.y as f64));
        }
    }

    /// TEXT / MTEXT are drawn with egui, positioned, sized and rotated to
    /// match the drawing. Fonts are approximate.
    fn paint_texts(&self, painter: &egui::Painter, rect: egui::Rect, doc: &Document) {
        let size = self.view_size;
        let view = doc.camera.visible_bbox(size);
        let dark = painter.ctx().global_style().visuals.dark_mode;
        let mut drawn = 0;
        for item in &doc.texts {
            if !doc
                .visible
                .get(item.layer as usize)
                .copied()
                .unwrap_or(true)
            {
                continue;
            }
            let t = &item.text;
            let cap_points = (t.height * doc.camera.zoom) as f32;
            if cap_points < MIN_TEXT_POINTS {
                continue;
            }
            let corners = text_corners(t);
            let mut bounds = BBox::from_point(corners[0]);
            corners.iter().for_each(|c| bounds.expand(*c));
            if !bounds.intersects(&view) {
                continue;
            }
            drawn += 1;
            if drawn > MAX_TEXTS_PER_FRAME {
                break;
            }

            let rgb = item.color.display_rgb(dark);
            let color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            let font_size = (cap_points * FONT_SIZE_PER_CAP_HEIGHT).min(2000.0);
            let galley =
                painter.layout_no_wrap(t.content.clone(), theme::drawing_font(font_size), color);
            let gs = galley.size();
            // Anchor inside the unrotated galley (y down).
            let ax = match t.halign {
                HAlign::Left => 0.0,
                HAlign::Center => gs.x / 2.0,
                HAlign::Right => gs.x,
            };
            let ay = match t.valign {
                // The baseline sits a little above the bottom of the last row.
                VAlign::Baseline => gs.y - font_size * 0.22,
                VAlign::Bottom => gs.y,
                VAlign::Middle => gs.y / 2.0,
                VAlign::Top => font_size * 0.12,
            };
            // egui angles are clockwise on screen; drawing angles are CCW.
            let angle = -(t.rotation as f32);
            let (s, c) = angle.sin_cos();
            let offset = egui::vec2(ax * c - ay * s, ax * s + ay * c);
            let p = doc.camera.world_to_screen(t.pos, size);
            let anchor = egui::pos2(rect.left() + p.x as f32, rect.top() + p.y as f32);
            painter.add(egui::Shape::Text(
                egui::epaint::TextShape::new(anchor - offset, galley, color).with_angle(angle),
            ));
        }
    }
}

impl eframe::App for ViewerApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Files opened from Finder arrive as Apple Events (macOS).
        for path in crate::platform::take_opened_files() {
            focus_window(ctx);
            self.open(ctx, path, PendingView::default(), None);
        }
        self.handle_ipc(ctx);
        self.finish_loading(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.traffic_lights.place(frame);
        self.handle_shortcuts(&ctx);
        self.handle_dropped_files(&ctx);

        self.handle_menu(&ctx);

        // The window bar, then the view under it, edge to edge. Everything
        // else floats over the view as cards.
        crate::ui::window_bar(self, ui);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::of(ui).view))
            .show(ui, |ui| self.viewport(ui));
        crate::ui::cards(self, &ctx);
        crate::ui::dialogs(self, &ctx);
        crate::ui::drop_hint(self, &ctx);
        crate::ui::toast(self, &ctx);
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::from(theme::palette(visuals.dark_mode).view).to_array()
    }
}

fn apply_theme(ctx: &egui::Context, theme: Theme) {
    ctx.set_theme(match theme {
        Theme::System => egui::ThemePreference::System,
        Theme::Dark => egui::ThemePreference::Dark,
        Theme::Light => egui::ThemePreference::Light,
    });
}

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn set_title(ctx: &egui::Context, file: Option<&str>) {
    let title = match file {
        Some(name) if !name.is_empty() => format!("{} — {name}", brand::PRODUCT_NAME),
        _ => brand::PRODUCT_NAME.to_string(),
    };
    ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
}

fn focus_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}
