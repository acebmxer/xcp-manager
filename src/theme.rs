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

/// The palette of a design, light or dark; in Nebula, in a set of colors.
pub fn palette(design: Design, colors: ColorSet, dark: bool) -> Pal {
    let base = match (design, dark) {
        (Design::Original, false) => LIGHT,
        (Design::Original, true) => DARK,
        (Design::Nebula, false) => NEBULA_LIGHT,
        (Design::Nebula, true) => NEBULA_DARK,
        (Design::Ember, false) => EMBER_LIGHT,
        (Design::Ember, true) => EMBER_DARK,
        (Design::Evergreen, false) => EVERGREEN_LIGHT,
        (Design::Evergreen, true) => EVERGREEN_DARK,
    };
    match colors.scheme(dark).filter(|_| design == Design::Nebula) {
        Some(s) => s.recolor(base),
        None => base,
    }
}

/// A set of colors for Nebula (Settings, Colors). Only colors: the layout, shapes and sizes are
/// the design's. A new set is a value here, its name and its two `Scheme`s.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorSet {
    /// Nebula's own colors.
    Default,
    Nord,
    Solarized,
    Dracula,
    Monokai,
}

impl ColorSet {
    pub const ALL: [ColorSet; 5] = [ColorSet::Default, ColorSet::Nord, ColorSet::Solarized, ColorSet::Dracula, ColorSet::Monokai];
    pub fn parse(s: &str) -> Option<ColorSet> {
        ColorSet::ALL.into_iter().find(|c| c.as_str() == s.trim().to_ascii_lowercase())
    }
    pub fn as_str(self) -> &'static str {
        match self {
            ColorSet::Default => "default",
            ColorSet::Nord => "nord",
            ColorSet::Solarized => "solarized",
            ColorSet::Dracula => "dracula",
            ColorSet::Monokai => "monokai",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            ColorSet::Default => "Default",
            ColorSet::Nord => "Nord",
            ColorSet::Solarized => "Solarized",
            ColorSet::Dracula => "Dracula",
            ColorSet::Monokai => "Monokai",
        }
    }
    /// The colors of this set, light or dark (None: the design's own).
    fn scheme(self, dark: bool) -> Option<&'static Scheme> {
        match (self, dark) {
            (ColorSet::Default, _) => None,
            (ColorSet::Nord, false) => Some(&NORD_LIGHT),
            (ColorSet::Nord, true) => Some(&NORD_DARK),
            (ColorSet::Solarized, false) => Some(&SOLARIZED_LIGHT),
            (ColorSet::Solarized, true) => Some(&SOLARIZED_DARK),
            (ColorSet::Dracula, false) => Some(&DRACULA_LIGHT),
            (ColorSet::Dracula, true) => Some(&DRACULA_DARK),
            (ColorSet::Monokai, false) => Some(&MONOKAI_LIGHT),
            (ColorSet::Monokai, true) => Some(&MONOKAI_DARK),
        }
    }
}

/// What a set of colors says, as 0xRRGGBB: the rest of a palette is worked out from these.
pub struct Scheme {
    /// The page, and the cards on it.
    pub bg: u32,
    pub surface: u32,
    /// Text, and softer text (about 4.5:1 on both, where the set allows).
    pub text: u32,
    pub soft: u32,
    /// The accent, and the text on it.
    pub accent: u32,
    pub on_accent: u32,
    /// Running, off, a warning, a link-like blue, a second accent.
    pub green: u32,
    pub red: u32,
    pub orange: u32,
    pub blue: u32,
    pub teal: u32,
    /// A selected row, and its text.
    pub sel: u32,
    pub sel_ink: u32,
}

// Each set's own published colors (Nord: nordtheme.com, MIT; Solarized: ethanschoonover.com, MIT;
// Dracula and its light version Alucard: draculatheme.com, MIT; Monokai: the classic scheme by
// Wimer Hazenberg, as in Visual Studio Code's Monokai theme, MIT). Nord and Monokai have no
// light version: theirs are made here, the set's own hues on its light page, each made darker
// (and no less saturated than it needs to stay apart from the others) until it reads at 4.5:1 on
// the card. Solarized's own blue and green (the accent, links and filled buttons are the blue) are
// too faint for text at 3.5:1 or less: here they keep their hue and are made lighter (dark) or darker
// (light) until they read at 4.6:1, and the light set's filled buttons take its own cream for text;
// they differ from the published values. Its other colors are as published. Licenses: assets/colors/LICENSE-COLOR-SETS.txt.

pub const NORD_DARK: Scheme = Scheme { bg: 0x2e3440, surface: 0x3b4252, text: 0xeceff4, soft: 0xacb1ba, accent: 0x88c0d0, on_accent: 0x2e3440, green: 0xa3be8c, red: 0xbf616a, orange: 0xd08770, blue: 0x81a1c1, teal: 0x8fbcbb, sel: 0x434c5e, sel_ink: 0xeceff4 };
pub const NORD_LIGHT: Scheme = Scheme { bg: 0xe5e9f0, surface: 0xeceff4, text: 0x2e3440, soft: 0x616671, accent: 0x3f6da5, on_accent: 0xffffff, green: 0x4e752c, red: 0xb5454f, orange: 0xa85237, blue: 0x3c6e9f, teal: 0x2d7674, sel: 0xd8dee9, sel_ink: 0x2e3440 };
pub const SOLARIZED_DARK: Scheme = Scheme { bg: 0x002b36, surface: 0x073642, text: 0x93a1a1, soft: 0x839496, accent: 0x4aa1de, on_accent: 0x002b36, green: 0x8fa400, red: 0xdc322f, orange: 0xcb4b16, blue: 0x4aa1de, teal: 0x2aa198, sel: 0x586e75, sel_ink: 0xfdf6e3 };
pub const SOLARIZED_LIGHT: Scheme = Scheme { bg: 0xeee8d5, surface: 0xfdf6e3, text: 0x073642, soft: 0x586e75, accent: 0x1d6ca2, on_accent: 0xfdf6e3, green: 0x5f6d00, red: 0xdc322f, orange: 0xcb4b16, blue: 0x1d6ca2, teal: 0x2aa198, sel: 0xeee8d5, sel_ink: 0x073642 };
pub const DRACULA_DARK: Scheme = Scheme { bg: 0x282a36, surface: 0x363848, text: 0xf8f8f2, soft: 0xa3a4a7, accent: 0xbd93f9, on_accent: 0x282a36, green: 0x50fa7b, red: 0xff5555, orange: 0xffb86c, blue: 0x8be9fd, teal: 0xff79c6, sel: 0x44475a, sel_ink: 0xf8f8f2 };
pub const DRACULA_LIGHT: Scheme = Scheme { bg: 0xfffbeb, surface: 0xfffdf5, text: 0x1f1f1f, soft: 0x72716e, accent: 0x644ac9, on_accent: 0xffffff, green: 0x14710a, red: 0xcb3a2a, orange: 0xa34d14, blue: 0x036a96, teal: 0xa3144d, sel: 0xcfcfde, sel_ink: 0x1f1f1f };
pub const MONOKAI_DARK: Scheme = Scheme { bg: 0x272822, surface: 0x3e3d32, text: 0xf8f8f2, soft: 0xaaa9a1, accent: 0x66d9ef, on_accent: 0x272822, green: 0xa6e22e, red: 0xf92672, orange: 0xfd971f, blue: 0x66d9ef, teal: 0xae81ff, sel: 0x49483e, sel_ink: 0xf8f8f2 };
pub const MONOKAI_LIGHT: Scheme = Scheme { bg: 0xefefe6, surface: 0xf8f8f2, text: 0x272822, soft: 0x6a6b65, accent: 0x0f7a8e, on_accent: 0xffffff, green: 0x577a11, red: 0xde0654, orange: 0xaa5d02, blue: 0x0f7a8e, teal: 0x8541ff, sel: 0xe0e0d2, sel_ink: 0x272822 };

/// A color from 0xRRGGBB.
const fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// `a` with `t` (0 to 1) of `b` mixed in.
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// How well `a` reads on `b`: 1 to 21 (WCAG's contrast ratio).
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let l = |c: Color32| {
        let f = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    };
    let (x, y) = (l(a), l(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// `fg` moved towards `toward` until it reads at 4.5:1 on `bg` (as is when it already does).
fn readable(fg: Color32, bg: Color32, toward: Color32) -> Color32 {
    (0..=100).map(|i| mix(fg, toward, i as f32 / 100.0)).find(|c| contrast(*c, bg) >= 4.5).unwrap_or(toward)
}

impl Scheme {
    /// `base` (Nebula's palette) in these colors: what isn't said is worked out from what is.
    fn recolor(&self, base: Pal) -> Pal {
        let (bg, surface, text, accent) = (hex(self.bg), hex(self.surface), hex(self.text), hex(self.accent));
        let (red, orange) = (hex(self.red), hex(self.orange));
        // (black on a light page, white on a dark one)
        let extreme = if base.dark { Color32::WHITE } else { Color32::BLACK };
        let border = mix(surface, text, 0.16);
        let caution = mix(surface, orange, 0.2);
        let danger = mix(surface, red, 0.2);
        Pal {
            ink: text,
            ink_soft: hex(self.soft),
            ink_faint: mix(text, surface, 0.55),
            window: bg,
            surface,
            sidebar: mix(bg, surface, 0.5),
            rail: if base.dark { mix(bg, Color32::BLACK, 0.3) } else { surface },
            input: surface,
            border,
            border_strong: mix(surface, text, 0.38),
            toolbar: if base.dark { mix(bg, Color32::BLACK, 0.3) } else { surface },
            hover: mix(surface, accent, 0.14),
            accent,
            on_accent: hex(self.on_accent),
            link: accent,
            icon: mix(text, surface, 0.15),
            art: accent,
            art_fill: mix(surface, accent, 0.12),
            nav_on: hex(self.sel),
            green: hex(self.green),
            red,
            orange,
            blue: hex(self.blue),
            grey: hex(self.soft),
            stripe: mix(surface, bg, 0.5),
            caution,
            caution_ink: readable(orange, caution, extreme),
            danger,
            danger_ink: readable(red, danger, extreme),
            card: surface,
            accent2: hex(self.teal),
            sel: hex(self.sel),
            sel_ink: hex(self.sel_ink),
            track: border,
            ..base
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn set_pal(c: ColorSet, dark: bool) -> Pal {
        palette(Design::Nebula, c, dark)
    }

    /// The default colors are Nebula's own, and a set only changes Nebula's colors.
    #[test]
    fn the_default_colors_are_nebulas_and_the_other_designs_keep_theirs() {
        for dark in [false, true] {
            assert_eq!(set_pal(ColorSet::Default, dark).accent, if dark { NEBULA_DARK.accent } else { NEBULA_LIGHT.accent });
            for d in [Design::Original, Design::Ember, Design::Evergreen] {
                let own = palette(d, ColorSet::Default, dark);
                for c in ColorSet::ALL {
                    assert_eq!(palette(d, c, dark).accent, own.accent, "{:?} is drawn in its own colors", d);
                }
            }
            for c in ColorSet::ALL.into_iter().skip(1) {
                let p = set_pal(c, dark);
                assert_eq!((p.design, p.dark), (Design::Nebula, dark));
                assert_ne!(p.window, set_pal(ColorSet::Default, dark).window, "{} has its own colors", c.name());
            }
        }
    }

    #[test]
    fn a_color_set_is_read_back_by_its_name_and_an_unknown_one_is_none() {
        for c in ColorSet::ALL {
            assert_eq!(ColorSet::parse(c.as_str()), Some(c));
        }
        assert_eq!(ColorSet::parse(" Nord "), Some(ColorSet::Nord));
        assert_eq!(ColorSet::parse("gruvbox"), None);
    }

    /// Text reads at 4.5:1 on the page and on the cards in every set, light and dark, and the
    /// light versions made here (Nord, Monokai) read at 4.5:1 in every color of theirs too. The
    /// official ones (Solarized's greens and reds, and the like) are kept as published, and the
    /// ones that come out lower are listed in the CHANGELOG notes, not hidden.
    #[test]
    fn text_reads_in_every_set_and_the_made_light_versions_read_in_every_color() {
        // (the default's own colors are Nebula's, as before)
        for c in ColorSet::ALL.into_iter().skip(1) {
            for dark in [false, true] {
                let p = set_pal(c, dark);
                let what = format!("{} {}", c.name(), if dark { "dark" } else { "light" });
                assert!(contrast(p.ink, p.window) >= 4.5, "{}: text on the page", what);
                assert!(contrast(p.ink, p.surface) >= 4.5, "{}: text on a card", what);
                assert!(contrast(p.sel_ink, p.sel) >= 4.5, "{}: text on a selected row", what);
                assert!(contrast(p.caution_ink, p.caution) >= 4.5, "{}: a caution's text", what);
                assert!(contrast(p.danger_ink, p.danger) >= 4.5, "{}: a stop's text", what);
                if c == ColorSet::Solarized {
                    for (n, col) in [("accent", p.accent), ("green", p.green), ("blue", p.blue)] {
                        assert!(contrast(col, p.surface) >= 4.5 && contrast(col, p.window) >= 4.5, "{}: {}", what, n);
                    }
                    assert!(contrast(p.on_accent, p.accent) >= 4.5, "{}: text on a filled button", what);
                }
                let made = !dark && matches!(c, ColorSet::Nord | ColorSet::Monokai);
                if made {
                    for (n, col) in [("soft text", p.ink_soft), ("accent", p.accent), ("green", p.green), ("red", p.red), ("orange", p.orange), ("blue", p.blue)] {
                        assert!(contrast(col, p.surface) >= 4.5, "{}: {} on a card", what, n);
                    }
                    assert!(contrast(p.on_accent, p.accent) >= 4.5, "{}: text on a filled button", what);
                }
            }
        }
    }

    /// Running, off and a warning stay apart in every set (a shade of each is not the other's).
    #[test]
    fn running_off_and_a_warning_are_told_apart_in_every_set() {
        // (hues in degrees: Nord's own red and orange are 22 apart)
        let hue = |c: Color32| {
            let (r, g, b) = (c.r() as f32, c.g() as f32, c.b() as f32);
            let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
            let h = if mx == r { (g - b) / (mx - mn) } else if mx == g { 2.0 + (b - r) / (mx - mn) } else { 4.0 + (r - g) / (mx - mn) };
            (h * 60.0).rem_euclid(360.0)
        };
        let far = |a: Color32, b: Color32| {
            let d = (hue(a) - hue(b)).abs();
            d.min(360.0 - d) >= 15.0
        };
        for c in ColorSet::ALL {
            for dark in [false, true] {
                let p = set_pal(c, dark);
                assert!(far(p.green, p.red) && far(p.red, p.orange) && far(p.green, p.orange), "{} {}", c.name(), if dark { "dark" } else { "light" });
            }
        }
    }

    /// Prints each set's contrasts, for the notes (`cargo test contrast_table -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn contrast_table() {
        for c in ColorSet::ALL.into_iter().skip(1) {
            for dark in [false, true] {
                let p = set_pal(c, dark);
                let r = |n: &str, a: Color32, b: Color32| format!("{} {:.1}", n, contrast(a, b));
                println!(
                    "{:10} {:5} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {}",
                    c.name(),
                    if dark { "dark" } else { "light" },
                    r("text/page", p.ink, p.window),
                    r("text/card", p.ink, p.surface),
                    r("soft/card", p.ink_soft, p.surface),
                    r("faint/card", p.ink_faint, p.surface),
                    r("onaccent", p.on_accent, p.accent),
                    r("accent/card", p.accent, p.surface),
                    r("green/card", p.green, p.surface),
                    r("red/card", p.red, p.surface),
                    r("orange/card", p.orange, p.surface),
                    r("sel", p.sel_ink, p.sel),
                );
            }
        }
    }
}
