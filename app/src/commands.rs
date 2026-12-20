// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 art-tech

//! Every command of the viewer, and how the ribbon arranges them.
//!
//! The ribbon, the command search, the window bar and the macOS menu bar all
//! run commands through [`crate::app::ViewerApp::run`].

use crate::icons::Icon;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    Open,
    Close,
    Home,
    Settings,
    About,
    Quit,
    SearchCommands,
    Fit,
    FitAll,
    ZoomIn,
    ZoomOut,
    ToggleBrowser,
    ResetPanels,
    ThemeLight,
    ThemeDark,
    ThemeSystem,
    LayersAll,
    LayersNone,
    LayersInvert,
    LayersReset,
    Properties,
    FindText,
    CopyPath,
    CopyMcpConfig,
    CopyClaudeCommand,
}

impl Cmd {
    /// Name under the tool in the ribbon and in the command search.
    pub fn name(self) -> &'static str {
        match self {
            Cmd::Open => "Open",
            Cmd::Close => "Close Drawing",
            Cmd::Home => "Home",
            Cmd::Settings => "Settings",
            Cmd::About => "About",
            Cmd::Quit => "Quit",
            Cmd::SearchCommands => "Search Commands",
            Cmd::Fit => "Fit",
            Cmd::FitAll => "Fit All",
            Cmd::ZoomIn => "Zoom In",
            Cmd::ZoomOut => "Zoom Out",
            Cmd::ToggleBrowser => "Browser",
            Cmd::ResetPanels => "Reset Panels",
            Cmd::ThemeLight => "Light",
            Cmd::ThemeDark => "Dark",
            Cmd::ThemeSystem => "System",
            Cmd::LayersAll => "Show All",
            Cmd::LayersNone => "Hide All",
            Cmd::LayersInvert => "Invert",
            Cmd::LayersReset => "File Defaults",
            Cmd::Properties => "Properties",
            Cmd::FindText => "Find Text",
            Cmd::CopyPath => "Copy Path",
            Cmd::CopyMcpConfig => "Copy Config",
            Cmd::CopyClaudeCommand => "Copy Command",
        }
    }

    /// One line for the tooltip.
    pub fn hint(self) -> &'static str {
        match self {
            Cmd::Open => "Open a DXF file in a new tab",
            Cmd::Close => "Close the active drawing",
            Cmd::Home => "Show the start page",
            Cmd::Settings => "Theme and MCP server settings",
            Cmd::About => "About RustyDxf",
            Cmd::Quit => "Quit RustyDxf",
            Cmd::SearchCommands => "Find a command by name",
            Cmd::Fit => "Zoom to the visible layers",
            Cmd::FitAll => "Zoom to the whole drawing, hidden layers included",
            Cmd::ZoomIn => "Zoom in",
            Cmd::ZoomOut => "Zoom out",
            Cmd::ToggleBrowser => "Show or hide the browser panel",
            Cmd::ResetPanels => "Put the browser panel back in its place",
            Cmd::ThemeLight => "Use the light theme",
            Cmd::ThemeDark => "Use the dark theme",
            Cmd::ThemeSystem => "Follow the system theme",
            Cmd::LayersAll => "Show every layer",
            Cmd::LayersNone => "Hide every layer",
            Cmd::LayersInvert => "Swap shown and hidden layers",
            Cmd::LayersReset => "Show the layers as the file stores them",
            Cmd::Properties => "File, units, extents and entity counts",
            Cmd::FindText => "Search the drawing's text and zoom to it",
            Cmd::CopyPath => "Copy the drawing's file path",
            Cmd::CopyMcpConfig => "Copy the JSON that registers this install as an MCP server",
            Cmd::CopyClaudeCommand => "Copy the command that adds this install to Claude Code",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Cmd::Open => Icon::Folder,
            Cmd::Close => Icon::Close,
            Cmd::Home => Icon::Home,
            Cmd::Settings => Icon::Gear,
            Cmd::About => Icon::Help,
            Cmd::Quit => Icon::Close,
            Cmd::SearchCommands => Icon::Search,
            Cmd::Fit => Icon::Fit,
            Cmd::FitAll => Icon::FitAll,
            Cmd::ZoomIn => Icon::ZoomIn,
            Cmd::ZoomOut => Icon::ZoomOut,
            Cmd::ToggleBrowser => Icon::Sidebar,
            Cmd::ResetPanels => Icon::Reset,
            Cmd::ThemeLight => Icon::Sun,
            Cmd::ThemeDark => Icon::Moon,
            Cmd::ThemeSystem => Icon::Monitor,
            Cmd::LayersAll => Icon::Eye,
            Cmd::LayersNone => Icon::EyeOff,
            Cmd::LayersInvert => Icon::Invert,
            Cmd::LayersReset => Icon::Reset,
            Cmd::Properties => Icon::Properties,
            Cmd::FindText => Icon::FindText,
            Cmd::CopyPath => Icon::Copy,
            Cmd::CopyMcpConfig => Icon::Connect,
            Cmd::CopyClaudeCommand => Icon::Terminal,
        }
    }

    /// Whether the command acts on the active drawing.
    pub fn needs_document(self) -> bool {
        matches!(
            self,
            Cmd::Close
                | Cmd::Fit
                | Cmd::FitAll
                | Cmd::ZoomIn
                | Cmd::ZoomOut
                | Cmd::LayersAll
                | Cmd::LayersNone
                | Cmd::LayersInvert
                | Cmd::LayersReset
                | Cmd::Properties
                | Cmd::FindText
                | Cmd::CopyPath
        )
    }
}

/// A group of tools in a ribbon tab.
pub struct Group {
    pub name: &'static str,
    /// Shown as large tools.
    pub tools: &'static [Cmd],
    /// Less used: behind the ⌄ next to the group's name.
    pub more: &'static [Cmd],
}

pub struct Tab {
    pub name: &'static str,
    pub groups: &'static [Group],
}

pub const RIBBON: &[Tab] = &[
    Tab {
        name: "View",
        groups: &[
            Group {
                name: "Navigate",
                tools: &[Cmd::Fit, Cmd::ZoomIn, Cmd::ZoomOut],
                more: &[Cmd::FitAll],
            },
            Group {
                name: "Panels",
                tools: &[Cmd::ToggleBrowser],
                more: &[Cmd::ResetPanels],
            },
            Group {
                name: "Theme",
                tools: &[Cmd::ThemeLight, Cmd::ThemeDark, Cmd::ThemeSystem],
                more: &[Cmd::Settings],
            },
        ],
    },
    Tab {
        name: "Layers",
        groups: &[Group {
            name: "Visibility",
            tools: &[Cmd::LayersAll, Cmd::LayersNone, Cmd::LayersInvert],
            more: &[Cmd::LayersReset],
        }],
    },
    Tab {
        name: "Inspect",
        groups: &[Group {
            name: "Drawing",
            tools: &[Cmd::Properties, Cmd::FindText],
            more: &[Cmd::CopyPath],
        }],
    },
    Tab {
        name: "MCP",
        groups: &[Group {
            name: "Connect",
            tools: &[Cmd::CopyMcpConfig, Cmd::CopyClaudeCommand],
            more: &[Cmd::Settings],
        }],
    },
];

/// Commands the search lists that the ribbon does not show.
const OTHER: &[Cmd] = &[Cmd::Open, Cmd::Close, Cmd::Home, Cmd::About];

/// A command the search can list, with where it lives.
pub struct Found {
    pub cmd: Cmd,
    pub place: String,
}

/// Commands whose name contains `query` (case-insensitive), ribbon order.
pub fn search(query: &str) -> Vec<Found> {
    let query = query.trim().to_lowercase();
    let mut found: Vec<Found> = Vec::new();
    let mut add = |cmd: Cmd, place: String| {
        if cmd.name().to_lowercase().contains(&query) && !found.iter().any(|f| f.cmd == cmd) {
            found.push(Found { cmd, place });
        }
    };
    for tab in RIBBON {
        for group in tab.groups {
            for &cmd in group.tools.iter().chain(group.more) {
                add(cmd, format!("{} › {}", tab.name, group.name));
            }
        }
    }
    for &cmd in OTHER {
        add(cmd, "File".to_owned());
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_matches_names_once() {
        let zoom: Vec<Cmd> = search("zoom").into_iter().map(|f| f.cmd).collect();
        assert_eq!(zoom, vec![Cmd::ZoomIn, Cmd::ZoomOut]);
        // Settings sits behind two groups but is listed once.
        assert_eq!(search("SETTINGS").len(), 1);
        assert_eq!(search("fit")[0].place, "View › Navigate");
        assert!(search("no such command").is_empty());
        assert!(search("").len() > 10);
    }
}
