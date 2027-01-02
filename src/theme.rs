//! Light and dark colour palettes. Every colour the window draws comes from here, so the whole
//! app (icons included) follows the chosen theme.

use eframe::egui::{self, Color32};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn parse(s: &str) -> Option<ThemeMode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "system" => Some(ThemeMode::System),
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::System => "system",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }
}

/// How the whole window is drawn: the colours, the corners, the spacing and where the menu is. One
/// set of pages reads these (through `Pal`); a design only changes what they hold. A new design is
/// a new value here, its two palettes below and its arm in `Pal::shape`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Design {
    /// Today's look: the toolbar across the top, the system's title bar.
    Original,
    /// A menu down the left side, round cards, the title bar drawn by the app.
    Nebula,
    /// Square and compact: a top strip, a row of buttons under it, lines between areas, numbers in
    /// the monospace font, a status line at the bottom.
    Ember,
    /// Everything floats as rounded cards on the page; a round bar of buttons under the top.
    Evergreen,
}

impl Design {
    pub const ALL: [Design; 4] = [Design::Nebula, Design::Ember, Design::Evergreen, Design::Original];
    pub fn parse(s: &str) -> Option<Design> {
        match s.trim().to_ascii_lowercase().as_str() {
            "original" => Some(Design::Original),
            "nebula" => Some(Design::Nebula),
            "ember" => Some(Design::Ember),
            "evergreen" => Some(Design::Evergreen),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Design::Original => "original",
            Design::Nebula => "nebula",
            Design::Ember => "ember",
            Design::Evergreen => "evergreen",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Design::Original => "Original",
            Design::Nebula => "Nebula",
            Design::Ember => "Ember",
            Design::Evergreen => "Evergreen",
        }
    }
    /// The window's own title bar is drawn by the app (its buttons are part of the design).
    pub fn own_title_bar(self) -> bool {
        self != Design::Original
    }
    /// The toolbar's buttons are a menu down the left side (and shares of a whole are rings).
    pub fn nebula(self) -> bool {
        self == Design::Nebula
    }
    /// A strip across the top holds the search, Activities, Settings and the window's buttons, with
    /// the page buttons in a row under it.
    pub fn top_strip(self) -> bool {
        matches!(self, Design::Ember | Design::Evergreen)
    }
}

/// The sizes a design draws with, in points.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    /// Cards, dialogs and menus.
    pub card: u8,
    /// Buttons, fields and the search box.
    pub control: u8,
    /// A selected row of the tree or the menu.
    pub row: u8,
    /// The space round a page.
    pub page_pad: f32,
    /// The space between cards.
    pub gap: f32,
    /// A page's title.
    pub title: f32,
    /// The tree's width, and a row's height in it.
    pub tree_w: f32,
    pub tree_row: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Pal {
    pub design: Design,
    pub dark: bool,
    /// What a card (a panel of a page) is filled with, its second accent (a second ring), the line
    /// under the menu's and the tree's selected row, its text, and the track of a ring.
    pub card: Color32,
    pub accent2: Color32,
    pub sel: Color32,
    pub sel_ink: Color32,
    pub track: Color32,
    pub ink: Color32,
    pub ink_soft: Color32,
    pub ink_faint: Color32,
    pub window: Color32,
    pub surface: Color32,
    pub sidebar: Color32,
    pub rail: Color32,
    pub input: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub toolbar: Color32,
    pub hover: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub link: Color32,
    pub icon: Color32,
    pub art: Color32,
    pub art_fill: Color32,
    pub nav_on: Color32,
    pub green: Color32,
    pub red: Color32,
    pub orange: Color32,
    pub blue: Color32,
    pub grey: Color32,
    pub stripe: Color32,
    /// A caution's background and its text: not enough memory, and the like.
    pub caution: Color32,
    pub caution_ink: Color32,
    /// A stop's background and its text: storage that's offline, and the like.
    pub danger: Color32,
    pub danger_ink: Color32,
}

pub const LIGHT: Pal = Pal {
    design: Design::Original,
    dark: false,
    ink: Color32::from_rgb(30, 34, 40),
    ink_soft: Color32::from_rgb(94, 102, 114),
    ink_faint: Color32::from_rgb(160, 166, 176),
    window: Color32::from_rgb(246, 247, 249),
    surface: Color32::WHITE,
    sidebar: Color32::WHITE,
    rail: Color32::from_rgb(240, 242, 246),
    input: Color32::WHITE,
    border: Color32::from_rgb(214, 218, 224),
    border_strong: Color32::from_rgb(160, 166, 176),
    toolbar: Color32::from_rgb(244, 246, 250),
    hover: Color32::from_rgb(229, 241, 251),
    accent: Color32::from_rgb(0, 120, 215),
    on_accent: Color32::WHITE,
    link: Color32::from_rgb(40, 90, 170),
    icon: Color32::from_rgb(70, 80, 96),
    art: Color32::from_rgb(70, 110, 160),
    art_fill: Color32::from_rgb(236, 242, 250),
    nav_on: Color32::from_rgb(218, 223, 232),
    green: Color32::from_rgb(34, 150, 60),
    red: Color32::from_rgb(205, 55, 50),
    orange: Color32::from_rgb(222, 140, 20),
    blue: Color32::from_rgb(30, 110, 210),
    grey: Color32::from_rgb(120, 128, 140),
    stripe: Color32::from_rgb(244, 246, 249),
    caution: Color32::from_rgb(255, 235, 156),
    caution_ink: Color32::from_rgb(156, 87, 0),
    danger: Color32::from_rgb(255, 199, 206),
    danger_ink: Color32::from_rgb(156, 0, 6),
    card: Color32::WHITE,
    accent2: Color32::from_rgb(0, 120, 215),
    sel: Color32::from_rgb(218, 223, 232),
    sel_ink: Color32::from_rgb(30, 34, 40),
    track: Color32::from_rgb(226, 229, 235),
};

pub const DARK: Pal = Pal {
    design: Design::Original,
    dark: true,
    ink: Color32::from_rgb(228, 231, 236),
    ink_soft: Color32::from_rgb(160, 168, 180),
    ink_faint: Color32::from_rgb(98, 106, 118),
    window: Color32::from_rgb(24, 27, 32),
    surface: Color32::from_rgb(33, 37, 44),
    sidebar: Color32::from_rgb(29, 32, 38),
    rail: Color32::from_rgb(22, 25, 30),
    input: Color32::from_rgb(38, 43, 51),
    border: Color32::from_rgb(52, 58, 68),
    border_strong: Color32::from_rgb(78, 86, 98),
    toolbar: Color32::from_rgb(33, 37, 44),
    hover: Color32::from_rgb(44, 56, 74),
    accent: Color32::from_rgb(56, 139, 233),
    on_accent: Color32::WHITE,
    link: Color32::from_rgb(110, 168, 254),
    icon: Color32::from_rgb(184, 192, 204),
    art: Color32::from_rgb(122, 162, 216),
    art_fill: Color32::from_rgb(38, 46, 60),
    nav_on: Color32::from_rgb(46, 52, 62),
    green: Color32::from_rgb(63, 185, 80),
    red: Color32::from_rgb(248, 81, 73),
    orange: Color32::from_rgb(240, 160, 48),
    blue: Color32::from_rgb(88, 166, 255),
    grey: Color32::from_rgb(140, 148, 160),
    stripe: Color32::from_rgb(38, 42, 50),
    caution: Color32::from_rgb(255, 235, 156),
    caution_ink: Color32::from_rgb(156, 87, 0),
    danger: Color32::from_rgb(255, 199, 206),
    danger_ink: Color32::from_rgb(156, 0, 6),
    card: Color32::from_rgb(33, 37, 44),
    accent2: Color32::from_rgb(56, 139, 233),
    sel: Color32::from_rgb(46, 52, 62),
    sel_ink: Color32::from_rgb(228, 231, 236),
    track: Color32::from_rgb(52, 58, 68),
};

pub const NEBULA_LIGHT: Pal = Pal {
    design: Design::Nebula,
    dark: false,
    ink: Color32::from_rgb(27, 30, 51),
    ink_soft: Color32::from_rgb(100, 107, 138),
    ink_faint: Color32::from_rgb(154, 160, 189),
    window: Color32::from_rgb(245, 246, 251),
    surface: Color32::from_rgb(255, 255, 255),
    sidebar: Color32::from_rgb(238, 240, 248),
    rail: Color32::from_rgb(255, 255, 255),
    input: Color32::from_rgb(255, 255, 255),
    border: Color32::from_rgb(220, 223, 240),
    border_strong: Color32::from_rgb(174, 179, 208),
    toolbar: Color32::from_rgb(255, 255, 255),
    hover: Color32::from_rgb(236, 234, 253),
    accent: Color32::from_rgb(106, 85, 240),
    on_accent: Color32::from_rgb(255, 255, 255),
    link: Color32::from_rgb(90, 69, 224),
    icon: Color32::from_rgb(70, 76, 110),
    art: Color32::from_rgb(106, 85, 240),
    art_fill: Color32::from_rgb(236, 235, 253),
    nav_on: Color32::from_rgb(229, 225, 255),
    green: Color32::from_rgb(22, 160, 106),
    red: Color32::from_rgb(220, 76, 76),
    orange: Color32::from_rgb(217, 138, 18),
    blue: Color32::from_rgb(59, 130, 246),
    grey: Color32::from_rgb(122, 129, 158),
    stripe: Color32::from_rgb(240, 241, 248),
    caution: Color32::from_rgb(255, 241, 194),
    caution_ink: Color32::from_rgb(138, 90, 0),
    danger: Color32::from_rgb(255, 217, 221),
    danger_ink: Color32::from_rgb(155, 28, 40),
    card: Color32::from_rgb(255, 255, 255),
    accent2: Color32::from_rgb(15, 158, 142),
    sel: Color32::from_rgb(229, 225, 255),
    sel_ink: Color32::from_rgb(106, 85, 240),
    track: Color32::from_rgb(227, 229, 242),
};

pub const NEBULA_DARK: Pal = Pal {
    design: Design::Nebula,
    dark: true,
    ink: Color32::from_rgb(236, 238, 250),
    ink_soft: Color32::from_rgb(143, 150, 181),
    ink_faint: Color32::from_rgb(93, 100, 134),
    window: Color32::from_rgb(16, 19, 31),
    surface: Color32::from_rgb(25, 29, 46),
    sidebar: Color32::from_rgb(20, 24, 40),
    rail: Color32::from_rgb(11, 13, 23),
    input: Color32::from_rgb(25, 29, 46),
    border: Color32::from_rgb(39, 44, 66),
    border_strong: Color32::from_rgb(58, 65, 96),
    toolbar: Color32::from_rgb(11, 13, 23),
    hover: Color32::from_rgb(34, 39, 61),
    accent: Color32::from_rgb(139, 124, 255),
    on_accent: Color32::from_rgb(255, 255, 255),
    link: Color32::from_rgb(167, 156, 255),
    icon: Color32::from_rgb(201, 205, 226),
    art: Color32::from_rgb(167, 156, 255),
    art_fill: Color32::from_rgb(31, 35, 64),
    nav_on: Color32::from_rgb(44, 42, 92),
    green: Color32::from_rgb(52, 211, 153),
    red: Color32::from_rgb(248, 113, 113),
    orange: Color32::from_rgb(251, 191, 36),
    blue: Color32::from_rgb(96, 165, 250),
    grey: Color32::from_rgb(143, 150, 181),
    stripe: Color32::from_rgb(22, 26, 42),
    caution: Color32::from_rgb(61, 52, 19),
    caution_ink: Color32::from_rgb(251, 191, 36),
    danger: Color32::from_rgb(74, 31, 38),
    danger_ink: Color32::from_rgb(252, 165, 165),
    card: Color32::from_rgb(25, 29, 46),
    accent2: Color32::from_rgb(45, 212, 191),
    sel: Color32::from_rgb(44, 42, 92),
    sel_ink: Color32::from_rgb(255, 255, 255),
    track: Color32::from_rgb(43, 48, 73),
};

static DESIGN_NOW: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Tells `round` which design is drawn (it is set as a design is applied).
pub fn set_design(d: Design) {
    DESIGN_NOW.store(Design::ALL.iter().position(|x| *x == d).unwrap_or(0) as u8, std::sync::atomic::Ordering::Relaxed);
}

/// A corner size as the pages ask for it (the original's, in points), as the design draws it: the
/// original keeps it; the rounder designs make a small corner a middle one and a card's a big one,
/// the square one makes every corner (nearly) square (a corner is never more than half the
/// shape's height).
pub fn round(r: f32) -> egui::CornerRadius {
    let d = Design::ALL[(DESIGN_NOW.load(std::sync::atomic::Ordering::Relaxed) as usize).min(Design::ALL.len() - 1)];
    let r = match d {
        Design::Original => r,
        _ if r < 3.0 && d != Design::Ember => r,
        Design::Nebula => if r < 7.0 { 8.0 } else { 16.0 },
        Design::Ember => r.min(2.0),
        Design::Evergreen => if r < 7.0 { 12.0 } else { 20.0 },
    };
    egui::CornerRadius::from(r)
}

pub const EMBER_LIGHT: Pal = Pal {
    design: Design::Ember,
    dark: false,
    ink: Color32::from_rgb(28, 29, 30),
    ink_soft: Color32::from_rgb(93, 97, 101),
    ink_faint: Color32::from_rgb(141, 145, 149),
    window: Color32::from_rgb(244, 243, 240),
    surface: Color32::from_rgb(236, 235, 231),
    sidebar: Color32::from_rgb(236, 235, 231),
    rail: Color32::from_rgb(231, 229, 224),
    input: Color32::from_rgb(248, 247, 245),
    border: Color32::from_rgb(207, 204, 197),
    border_strong: Color32::from_rgb(169, 165, 156),
    toolbar: Color32::from_rgb(231, 229, 224),
    hover: Color32::from_rgb(221, 217, 209),
    accent: Color32::from_rgb(168, 84, 0),
    on_accent: Color32::from_rgb(255, 255, 255),
    link: Color32::from_rgb(154, 74, 0),
    icon: Color32::from_rgb(58, 60, 62),
    art: Color32::from_rgb(168, 84, 0),
    art_fill: Color32::from_rgb(246, 223, 194),
    nav_on: Color32::from_rgb(246, 223, 194),
    green: Color32::from_rgb(43, 154, 59),
    red: Color32::from_rgb(201, 58, 48),
    orange: Color32::from_rgb(184, 104, 0),
    blue: Color32::from_rgb(31, 111, 208),
    grey: Color32::from_rgb(122, 126, 130),
    stripe: Color32::from_rgb(228, 226, 220),
    caution: Color32::from_rgb(251, 233, 196),
    caution_ink: Color32::from_rgb(122, 74, 0),
    danger: Color32::from_rgb(248, 212, 208),
    danger_ink: Color32::from_rgb(138, 31, 24),
    card: Color32::from_rgb(236, 235, 231),
    accent2: Color32::from_rgb(194, 106, 16),
    sel: Color32::from_rgb(246, 223, 194),
    sel_ink: Color32::from_rgb(90, 45, 0),
    track: Color32::from_rgb(217, 214, 207),
};

pub const EMBER_DARK: Pal = Pal {
    design: Design::Ember,
    dark: true,
    ink: Color32::from_rgb(233, 231, 226),
    ink_soft: Color32::from_rgb(142, 146, 150),
    ink_faint: Color32::from_rgb(91, 95, 99),
    window: Color32::from_rgb(14, 15, 16),
    surface: Color32::from_rgb(20, 22, 23),
    sidebar: Color32::from_rgb(20, 22, 23),
    rail: Color32::from_rgb(23, 25, 27),
    input: Color32::from_rgb(14, 15, 16),
    border: Color32::from_rgb(43, 46, 49),
    border_strong: Color32::from_rgb(67, 71, 75),
    toolbar: Color32::from_rgb(23, 25, 27),
    hover: Color32::from_rgb(34, 37, 42),
    accent: Color32::from_rgb(255, 157, 46),
    on_accent: Color32::from_rgb(26, 18, 7),
    link: Color32::from_rgb(255, 180, 92),
    icon: Color32::from_rgb(200, 198, 192),
    art: Color32::from_rgb(255, 157, 46),
    art_fill: Color32::from_rgb(42, 32, 19),
    nav_on: Color32::from_rgb(58, 42, 18),
    green: Color32::from_rgb(87, 209, 99),
    red: Color32::from_rgb(229, 86, 75),
    orange: Color32::from_rgb(255, 157, 46),
    blue: Color32::from_rgb(90, 169, 255),
    grey: Color32::from_rgb(142, 146, 150),
    stripe: Color32::from_rgb(25, 27, 29),
    caution: Color32::from_rgb(58, 42, 18),
    caution_ink: Color32::from_rgb(255, 180, 92),
    danger: Color32::from_rgb(74, 31, 27),
    danger_ink: Color32::from_rgb(255, 154, 144),
    card: Color32::from_rgb(20, 22, 23),
    accent2: Color32::from_rgb(255, 192, 107),
    sel: Color32::from_rgb(58, 42, 18),
    sel_ink: Color32::from_rgb(255, 217, 168),
    track: Color32::from_rgb(38, 41, 44),
};

pub const EVERGREEN_LIGHT: Pal = Pal {
    design: Design::Evergreen,
    dark: false,
    ink: Color32::from_rgb(23, 37, 30),
    ink_soft: Color32::from_rgb(95, 110, 102),
    ink_faint: Color32::from_rgb(147, 161, 153),
    window: Color32::from_rgb(238, 241, 238),
    surface: Color32::from_rgb(255, 255, 255),
    sidebar: Color32::from_rgb(255, 255, 255),
    rail: Color32::from_rgb(255, 255, 255),
    input: Color32::from_rgb(246, 248, 246),
    border: Color32::from_rgb(221, 227, 222),
    border_strong: Color32::from_rgb(185, 196, 189),
    toolbar: Color32::from_rgb(255, 255, 255),
    hover: Color32::from_rgb(233, 243, 238),
    accent: Color32::from_rgb(15, 138, 95),
    on_accent: Color32::from_rgb(255, 255, 255),
    link: Color32::from_rgb(11, 122, 84),
    icon: Color32::from_rgb(61, 81, 71),
    art: Color32::from_rgb(15, 138, 95),
    art_fill: Color32::from_rgb(220, 241, 231),
    nav_on: Color32::from_rgb(220, 241, 231),
    green: Color32::from_rgb(31, 169, 113),
    red: Color32::from_rgb(217, 96, 90),
    orange: Color32::from_rgb(217, 138, 18),
    blue: Color32::from_rgb(47, 127, 216),
    grey: Color32::from_rgb(127, 141, 133),
    stripe: Color32::from_rgb(243, 244, 243),
    caution: Color32::from_rgb(255, 241, 194),
    caution_ink: Color32::from_rgb(138, 90, 0),
    danger: Color32::from_rgb(251, 220, 218),
    danger_ink: Color32::from_rgb(155, 44, 38),
    card: Color32::from_rgb(255, 255, 255),
    accent2: Color32::from_rgb(47, 159, 208),
    sel: Color32::from_rgb(220, 241, 231),
    sel_ink: Color32::from_rgb(10, 92, 64),
    track: Color32::from_rgb(228, 234, 230),
};

pub const EVERGREEN_DARK: Pal = Pal {
    design: Design::Evergreen,
    dark: true,
    ink: Color32::from_rgb(230, 239, 233),
    ink_soft: Color32::from_rgb(147, 163, 154),
    ink_faint: Color32::from_rgb(95, 111, 102),
    window: Color32::from_rgb(18, 24, 21),
    surface: Color32::from_rgb(27, 36, 32),
    sidebar: Color32::from_rgb(27, 36, 32),
    rail: Color32::from_rgb(27, 36, 32),
    input: Color32::from_rgb(18, 24, 21),
    border: Color32::from_rgb(44, 56, 50),
    border_strong: Color32::from_rgb(67, 83, 74),
    toolbar: Color32::from_rgb(27, 36, 32),
    hover: Color32::from_rgb(36, 49, 43),
    accent: Color32::from_rgb(53, 194, 136),
    on_accent: Color32::from_rgb(6, 37, 26),
    link: Color32::from_rgb(95, 214, 162),
    icon: Color32::from_rgb(196, 212, 202),
    art: Color32::from_rgb(53, 194, 136),
    art_fill: Color32::from_rgb(29, 58, 45),
    nav_on: Color32::from_rgb(29, 58, 45),
    green: Color32::from_rgb(62, 207, 142),
    red: Color32::from_rgb(236, 113, 104),
    orange: Color32::from_rgb(240, 168, 72),
    blue: Color32::from_rgb(90, 169, 255),
    grey: Color32::from_rgb(147, 163, 154),
    stripe: Color32::from_rgb(32, 41, 37),
    caution: Color32::from_rgb(58, 50, 22),
    caution_ink: Color32::from_rgb(240, 192, 96),
    danger: Color32::from_rgb(74, 35, 32),
    danger_ink: Color32::from_rgb(255, 165, 158),
    card: Color32::from_rgb(27, 36, 32),
    accent2: Color32::from_rgb(90, 180, 232),
    sel: Color32::from_rgb(29, 58, 45),
    sel_ink: Color32::from_rgb(185, 240, 214),
    track: Color32::from_rgb(42, 54, 48),
};

/// The palette of a design, light or dark.
pub fn palette(design: Design, dark: bool) -> Pal {
    match (design, dark) {
        (Design::Original, false) => LIGHT,
        (Design::Original, true) => DARK,
        (Design::Nebula, false) => NEBULA_LIGHT,
        (Design::Nebula, true) => NEBULA_DARK,
        (Design::Ember, false) => EMBER_LIGHT,
        (Design::Ember, true) => EMBER_DARK,
        (Design::Evergreen, false) => EVERGREEN_LIGHT,
        (Design::Evergreen, true) => EVERGREEN_DARK,
    }
}

impl Pal {
    /// The corner sizes and spaces of this palette's design.
    pub fn shape(&self) -> Shape {
        match self.design {
            Design::Original => Shape { card: 8, control: 3, row: 2, page_pad: 0.0, gap: 8.0, title: 16.0, tree_w: 290.0, tree_row: 22.0 },
            Design::Nebula => Shape { card: 16, control: 10, row: 6, page_pad: 24.0, gap: 16.0, title: 24.0, tree_w: 284.0, tree_row: 31.0 },
            Design::Ember => Shape { card: 0, control: 2, row: 0, page_pad: 14.0, gap: 0.0, title: 18.0, tree_w: 270.0, tree_row: 26.0 },
            Design::Evergreen => Shape { card: 20, control: 16, row: 14, page_pad: 20.0, gap: 16.0, title: 22.0, tree_w: 276.0, tree_row: 32.0 },
        }
    }
}

/// egui's own widgets (menus, text boxes, dialogs, tables) in the same colours.
pub fn visuals(p: &Pal) -> egui::Visuals {
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    as_before(&mut v);
    v.panel_fill = p.window;
    v.window_fill = p.surface;
    v.window_stroke = egui::Stroke::new(1.0_f32, p.border);
    v.extreme_bg_color = p.input;
    v.faint_bg_color = p.stripe;
    v.hyperlink_color = p.link;
    v.selection.bg_fill = p.accent;
    v.selection.stroke = egui::Stroke::new(1.0_f32, p.on_accent);
    v.override_text_color = Some(p.ink);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_fill = p.hover;
    let shape = p.shape();
    v.window_corner_radius = egui::CornerRadius::from(if p.design == Design::Original { 8.0 } else { shape.card as f32 });
    v.menu_corner_radius = egui::CornerRadius::from(if p.design == Design::Original { 6.0 } else { shape.control as f32 });
    if p.design != Design::Original {
        let control = egui::CornerRadius::same(shape.control);
        let w = &mut v.widgets;
        for x in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            x.corner_radius = control;
        }
        w.inactive.weak_bg_fill = p.stripe;
        w.inactive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
        w.inactive.fg_stroke.color = p.ink;
        w.hovered.fg_stroke.color = p.ink;
        w.hovered.bg_stroke = egui::Stroke::new(1.0_f32, p.border_strong);
        w.active.weak_bg_fill = p.hover;
        w.active.fg_stroke.color = p.ink;
    }
    v
}

/// egui 0.38 rounded the buttons' corners more, lit them a little differently and changed a few
/// other looks; these are what the window had before it (0.32), so the update doesn't change how
/// it looks. (What doesn't follow the theme's colours is in `as_before_style`.)
fn as_before(v: &mut egui::Visuals) {
    let corners = |r: u8| egui::CornerRadius::same(r);
    let w = &mut v.widgets;
    w.noninteractive.corner_radius = corners(2);
    w.inactive.corner_radius = corners(2);
    w.hovered.corner_radius = corners(3);
    w.active.corner_radius = corners(2);
    w.open.corner_radius = corners(2);
    w.hovered.expansion = 1.0;
    w.active.expansion = 1.0;
    if v.dark_mode {
        w.inactive.weak_bg_fill = Color32::from_gray(60);
        w.hovered.weak_bg_fill = Color32::from_gray(70);
        w.active.weak_bg_fill = Color32::from_gray(55);
        w.inactive.fg_stroke.color = Color32::from_gray(180);
        w.hovered.fg_stroke.color = Color32::from_gray(240);
    }
    v.handle_shape = egui::style::HandleShape::Circle;
}

/// The same for what isn't the theme's colours: the spacing, how long a fade takes, the monospace
/// size. Applied to both themes' styles.
pub fn as_before_style(s: &mut egui::Style) {
    s.spacing.item_spacing = egui::vec2(8.0, 3.0);
    s.spacing.button_padding = egui::vec2(4.0, 1.0);
    s.spacing.interact_size = egui::vec2(40.0, 18.0);
    s.spacing.scroll.fade.strength = 0.0;
    s.interaction.resize_grab_radius_side = 5.0;
    s.animation_time = 1.0 / 12.0;
    s.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(12.0));
}
