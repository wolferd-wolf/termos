use crate::theme;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlowLayout {
    #[default]
    Hero,
    Compact,
    Mini,
}

impl FlowLayout {
    pub fn next(self) -> Self {
        match self {
            Self::Hero => Self::Compact,
            Self::Compact => Self::Mini,
            Self::Mini => Self::Hero,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hero => "hero",
            Self::Compact => "compact",
            Self::Mini => "mini",
        }
    }

    /// Auto-step down to Mini when the window is too small for Hero/Compact.
    pub fn effective(self, width: u16, height: u16) -> Self {
        if height < 18 || width < 60 {
            Self::Mini
        } else {
            self
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeroMetric {
    #[default]
    Net,
    Cpu,
    Mem,
    Disk,
}

impl HeroMetric {
    pub fn next(self) -> Self {
        match self {
            Self::Net => Self::Cpu,
            Self::Cpu => Self::Mem,
            Self::Mem => Self::Disk,
            Self::Disk => Self::Net,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Net => "NET",
            Self::Cpu => "CPU",
            Self::Mem => "MEM",
            Self::Disk => "DISK",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlowScale {
    #[default]
    Auto,
    Sqrt,
    Linear,
}

impl FlowScale {
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Sqrt,
            Self::Sqrt => Self::Linear,
            Self::Linear => Self::Auto,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Sqrt => "sqrt",
            Self::Linear => "linear",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProcSort {
    #[default]
    Memory,
    Cpu,
    Pid,
}

impl ProcSort {
    pub fn next(self) -> Self {
        match self {
            Self::Memory => Self::Cpu,
            Self::Cpu => Self::Pid,
            Self::Pid => Self::Memory,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Memory => "MEM",
            Self::Cpu => "CPU%",
            Self::Pid => "PID",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlowTheme {
    pub slug: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub description: &'static str,
    pub bg: Color,
    pub surface: Color,
    pub border: Color,
    pub border_focus: Color,
    pub text: Color,
    pub dim: Color,
    pub muted: Color,
    pub primary: Color,
    pub secondary: Color,
    pub peak: Color,
    pub grid: Color,
    pub down_stops: [[u8; 3]; 5],
    pub up_stops: [[u8; 3]; 5],
}

pub const FLOW_THEMES: [FlowTheme; 13] = [
    FlowTheme {
        slug: "termos-sync",
        name: "TermOS Sync",
        group: "Sync",
        description: "inherits active TermOS palette",
        // Placeholders; resolve_flow_theme("termos-sync") inherits live crate::theme::palette()
        bg: Color::Rgb(17, 19, 24),
        surface: Color::Rgb(24, 27, 34),
        border: Color::Rgb(42, 46, 56),
        border_focus: Color::Rgb(96, 104, 118),
        text: Color::Rgb(236, 239, 244),
        dim: Color::Rgb(152, 158, 170),
        muted: Color::Rgb(96, 102, 114),
        primary: Color::Rgb(104, 184, 138),
        secondary: Color::Rgb(136, 192, 208),
        peak: Color::Rgb(218, 176, 104),
        grid: Color::Rgb(54, 60, 72),
        down_stops: [
            [79, 148, 110],
            [104, 184, 138],
            [128, 204, 160],
            [162, 224, 188],
            [208, 242, 222],
        ],
        up_stops: [
            [86, 140, 168],
            [114, 170, 196],
            [136, 192, 208],
            [170, 214, 226],
            [212, 238, 245],
        ],
    },
    FlowTheme {
        slug: "atelier",
        name: "Atelier",
        group: "Flow",
        description: "sea-glass sage & vivid cyan",
        bg: Color::Rgb(17, 19, 24),
        surface: Color::Rgb(24, 30, 32),
        border: Color::Rgb(64, 90, 86),
        border_focus: Color::Rgb(166, 209, 137),
        text: Color::Rgb(243, 251, 248),
        dim: Color::Rgb(165, 187, 183),
        muted: Color::Rgb(106, 134, 129),
        primary: Color::Rgb(105, 196, 155),
        secondary: Color::Rgb(94, 191, 209),
        peak: Color::Rgb(240, 247, 176),
        grid: Color::Rgb(64, 90, 86),
        down_stops: [
            [0x4f, 0xa9, 0x91],
            [0x69, 0xc4, 0x9b],
            [0x91, 0xd5, 0x88],
            [0xc0, 0xe7, 0x95],
            [0xf0, 0xf7, 0xb0],
        ],
        up_stops: [
            [0x48, 0x9f, 0xc0],
            [0x5e, 0xbf, 0xd1],
            [0x7f, 0xd8, 0xd8],
            [0xa8, 0xeb, 0xe0],
            [0xe0, 0xfc, 0xef],
        ],
    },
    FlowTheme {
        slug: "linear",
        name: "Linear",
        group: "Flow",
        description: "indigo & mint crisp gradients",
        bg: Color::Rgb(15, 17, 23),
        surface: Color::Rgb(24, 28, 36),
        border: Color::Rgb(48, 55, 68),
        border_focus: Color::Rgb(129, 140, 248),
        text: Color::Rgb(250, 250, 251),
        dim: Color::Rgb(174, 181, 192),
        muted: Color::Rgb(124, 132, 147),
        primary: Color::Rgb(110, 133, 245),
        secondary: Color::Rgb(37, 191, 172),
        peak: Color::Rgb(196, 241, 254),
        grid: Color::Rgb(48, 55, 68),
        down_stops: [
            [0x5b, 0x63, 0xe8],
            [0x6e, 0x85, 0xf5],
            [0x60, 0xa5, 0xfa],
            [0x7d, 0xd3, 0xfc],
            [0xc4, 0xf1, 0xfe],
        ],
        up_stops: [
            [0x14, 0x9e, 0x90],
            [0x25, 0xbf, 0xac],
            [0x45, 0xd9, 0xb4],
            [0x80, 0xea, 0xc8],
            [0xc8, 0xf9, 0xe4],
        ],
    },
    FlowTheme {
        slug: "tokyo-night",
        name: "Tokyo Night",
        group: "Cool",
        description: "night blues, cyan & violet",
        bg: Color::Rgb(26, 27, 38),
        surface: Color::Rgb(36, 40, 59),
        border: Color::Rgb(49, 54, 79),
        border_focus: Color::Rgb(187, 154, 247),
        text: Color::Rgb(192, 202, 245),
        dim: Color::Rgb(154, 165, 206),
        muted: Color::Rgb(127, 139, 184),
        primary: Color::Rgb(122, 162, 247),
        secondary: Color::Rgb(187, 154, 247),
        peak: Color::Rgb(224, 175, 104),
        grid: Color::Rgb(59, 66, 97),
        down_stops: [
            [0x5a, 0x78, 0xc8],
            [0x6c, 0x92, 0xe4],
            [0x7a, 0xa2, 0xf7],
            [0x7d, 0xcf, 0xff],
            [0xc2, 0xe9, 0xff],
        ],
        up_stops: [
            [0x84, 0x68, 0xc4],
            [0x9d, 0x7c, 0xd8],
            [0xbb, 0x9a, 0xf7],
            [0xd0, 0xb8, 0xfc],
            [0xe8, 0xdc, 0xff],
        ],
    },
    FlowTheme {
        slug: "catppuccin-mocha",
        name: "Catppuccin",
        group: "Cool",
        description: "soft pastel mauve, blue & teal",
        bg: Color::Rgb(30, 30, 46),
        surface: Color::Rgb(49, 50, 68),
        border: Color::Rgb(69, 71, 90),
        border_focus: Color::Rgb(203, 166, 247),
        text: Color::Rgb(205, 214, 244),
        dim: Color::Rgb(166, 173, 200),
        muted: Color::Rgb(139, 147, 173),
        primary: Color::Rgb(137, 180, 250),
        secondary: Color::Rgb(166, 227, 161),
        peak: Color::Rgb(249, 226, 175),
        grid: Color::Rgb(69, 71, 90),
        down_stops: [
            [0x72, 0x87, 0xfd],
            [0x89, 0xb4, 0xfa],
            [0x74, 0xc7, 0xec],
            [0x94, 0xe2, 0xd5],
            [0xc8, 0xf2, 0xeb],
        ],
        up_stops: [
            [0x74, 0xa8, 0x7e],
            [0x8c, 0xc4, 0x90],
            [0xa6, 0xe3, 0xa1],
            [0xc2, 0xee, 0xbd],
            [0xe2, 0xf8, 0xdf],
        ],
    },
    FlowTheme {
        slug: "nord-frost",
        name: "Nord",
        group: "Cool",
        description: "polar frost blues & quiet contrast",
        bg: Color::Rgb(36, 41, 51),
        surface: Color::Rgb(46, 52, 64),
        border: Color::Rgb(59, 66, 82),
        border_focus: Color::Rgb(136, 192, 208),
        text: Color::Rgb(236, 239, 244),
        dim: Color::Rgb(198, 211, 226),
        muted: Color::Rgb(159, 179, 204),
        primary: Color::Rgb(136, 192, 208),
        secondary: Color::Rgb(163, 190, 140),
        peak: Color::Rgb(235, 203, 139),
        grid: Color::Rgb(67, 76, 94),
        down_stops: [
            [0x5e, 0x81, 0xac],
            [0x6f, 0x9b, 0xc2],
            [0x81, 0xa1, 0xc1],
            [0x88, 0xc0, 0xd0],
            [0xc5, 0xe4, 0xed],
        ],
        up_stops: [
            [0x4c, 0x8c, 0x8a],
            [0x66, 0xa8, 0xa5],
            [0x8f, 0xbc, 0xbb],
            [0xa3, 0xbe, 0x8c],
            [0xd4, 0xe6, 0xc8],
        ],
    },
    FlowTheme {
        slug: "dracula",
        name: "Dracula",
        group: "Cool",
        description: "gothic lavender & vibrant green",
        bg: Color::Rgb(33, 34, 44),
        surface: Color::Rgb(40, 42, 54),
        border: Color::Rgb(68, 71, 90),
        border_focus: Color::Rgb(255, 121, 198),
        text: Color::Rgb(248, 248, 242),
        dim: Color::Rgb(189, 147, 249),
        muted: Color::Rgb(139, 233, 253),
        primary: Color::Rgb(189, 147, 249),
        secondary: Color::Rgb(80, 250, 123),
        peak: Color::Rgb(241, 250, 140),
        grid: Color::Rgb(68, 71, 90),
        down_stops: [
            [0x7c, 0x68, 0xc8],
            [0x98, 0x7f, 0xe2],
            [0xbd, 0x93, 0xf9],
            [0xd6, 0xac, 0xff],
            [0xf0, 0xda, 0xff],
        ],
        up_stops: [
            [0x32, 0xa8, 0x68],
            [0x45, 0xc6, 0x7a],
            [0x50, 0xfa, 0x7b],
            [0x8a, 0xfb, 0xa8],
            [0xc9, 0xfd, 0xd7],
        ],
    },
    FlowTheme {
        slug: "rose-pine",
        name: "Rosé Pine",
        group: "Cool",
        description: "pine, foam, iris & muted warmth",
        bg: Color::Rgb(25, 23, 36),
        surface: Color::Rgb(31, 29, 46),
        border: Color::Rgb(38, 35, 58),
        border_focus: Color::Rgb(196, 167, 231),
        text: Color::Rgb(224, 222, 244),
        dim: Color::Rgb(144, 140, 170),
        muted: Color::Rgb(110, 106, 134),
        primary: Color::Rgb(122, 188, 201),
        secondary: Color::Rgb(196, 167, 231),
        peak: Color::Rgb(235, 188, 186),
        grid: Color::Rgb(54, 50, 78),
        down_stops: [
            [0x31, 0x74, 0x8f],
            [0x52, 0x9c, 0xb0],
            [0x7a, 0xbc, 0xc9],
            [0x9c, 0xcf, 0xd8],
            [0xc8, 0xe8, 0xee],
        ],
        up_stops: [
            [0x90, 0x7a, 0xb8],
            [0xa8, 0x90, 0xd0],
            [0xc4, 0xa7, 0xe7],
            [0xeb, 0xbc, 0xba],
            [0xf6, 0xde, 0xdd],
        ],
    },
    FlowTheme {
        slug: "gruvbox-dark",
        name: "Gruvbox",
        group: "Earth",
        description: "warm moss green & muted aqua",
        bg: Color::Rgb(29, 32, 33),
        surface: Color::Rgb(40, 40, 40),
        border: Color::Rgb(60, 56, 54),
        border_focus: Color::Rgb(254, 128, 25),
        text: Color::Rgb(235, 219, 178),
        dim: Color::Rgb(212, 197, 168),
        muted: Color::Rgb(181, 162, 140),
        primary: Color::Rgb(152, 187, 90),
        secondary: Color::Rgb(131, 165, 152),
        peak: Color::Rgb(250, 189, 47),
        grid: Color::Rgb(80, 73, 69),
        down_stops: [
            [0x68, 0x9d, 0x6a],
            [0x82, 0xb1, 0x64],
            [0x98, 0xbb, 0x5a],
            [0xb8, 0xbb, 0x26],
            [0xe2, 0xe0, 0x8c],
        ],
        up_stops: [
            [0x45, 0x85, 0x88],
            [0x64, 0xa3, 0x98],
            [0x83, 0xa5, 0x98],
            [0xa8, 0xc5, 0xb8],
            [0xd5, 0xe6, 0xdc],
        ],
    },
    FlowTheme {
        slug: "kanagawa",
        name: "Kanagawa",
        group: "Earth",
        description: "ink, mist & watercolor tones",
        bg: Color::Rgb(31, 31, 40),
        surface: Color::Rgb(42, 42, 55),
        border: Color::Rgb(54, 54, 70),
        border_focus: Color::Rgb(149, 127, 184),
        text: Color::Rgb(220, 215, 186),
        dim: Color::Rgb(147, 138, 169),
        muted: Color::Rgb(114, 113, 105),
        primary: Color::Rgb(126, 156, 216),
        secondary: Color::Rgb(152, 187, 108),
        peak: Color::Rgb(242, 236, 188),
        grid: Color::Rgb(54, 54, 70),
        down_stops: [
            [0x5e, 0x7a, 0xb0],
            [0x6e, 0x8c, 0xc6],
            [0x7e, 0x9c, 0xd8],
            [0x7f, 0xb4, 0xca],
            [0xb8, 0xd8, 0xe6],
        ],
        up_stops: [
            [0x6a, 0x95, 0x89],
            [0x7d, 0xad, 0x98],
            [0x98, 0xbb, 0x6c],
            [0xb8, 0xd1, 0x8e],
            [0xdc, 0xea, 0xbd],
        ],
    },
    FlowTheme {
        slug: "everforest",
        name: "Everforest",
        group: "Earth",
        description: "warm forest greens & cream",
        bg: Color::Rgb(35, 42, 40),
        surface: Color::Rgb(45, 53, 50),
        border: Color::Rgb(61, 74, 67),
        border_focus: Color::Rgb(167, 192, 128),
        text: Color::Rgb(232, 227, 223),
        dim: Color::Rgb(183, 196, 188),
        muted: Color::Rgb(143, 156, 151),
        primary: Color::Rgb(167, 192, 128),
        secondary: Color::Rgb(131, 192, 146),
        peak: Color::Rgb(226, 236, 194),
        grid: Color::Rgb(61, 74, 67),
        down_stops: [
            [0x6c, 0x98, 0x6e],
            [0x82, 0xac, 0x78],
            [0xa7, 0xc0, 0x80],
            [0xc2, 0xd4, 0x99],
            [0xe2, 0xec, 0xc2],
        ],
        up_stops: [
            [0x5c, 0x98, 0x88],
            [0x6e, 0xad, 0x98],
            [0x83, 0xc0, 0x92],
            [0xa3, 0xd4, 0xb0],
            [0xcd, 0xec, 0xd5],
        ],
    },
    FlowTheme {
        slug: "solarized-dark",
        name: "Solarized",
        group: "Classic",
        description: "muted blue teal & olive green",
        bg: Color::Rgb(0, 43, 54),
        surface: Color::Rgb(7, 54, 66),
        border: Color::Rgb(20, 72, 84),
        border_focus: Color::Rgb(38, 139, 210),
        text: Color::Rgb(238, 232, 213),
        dim: Color::Rgb(147, 161, 161),
        muted: Color::Rgb(88, 110, 117),
        primary: Color::Rgb(52, 158, 214),
        secondary: Color::Rgb(133, 153, 0),
        peak: Color::Rgb(181, 137, 0),
        grid: Color::Rgb(24, 78, 90),
        down_stops: [
            [0x26, 0x8b, 0xd2],
            [0x34, 0x9e, 0xd6],
            [0x45, 0xb8, 0xb8],
            [0x72, 0xcc, 0xc4],
            [0xb2, 0xe6, 0xe0],
        ],
        up_stops: [
            [0x6c, 0x99, 0x20],
            [0x85, 0x99, 0x00],
            [0x9c, 0xb8, 0x38],
            [0xb8, 0xd2, 0x6e],
            [0xdc, 0xeb, 0xaa],
        ],
    },
    FlowTheme {
        slug: "monochrome",
        name: "Monochrome",
        group: "Classic",
        description: "neutral grays with clear contrast",
        bg: Color::Rgb(18, 18, 18),
        surface: Color::Rgb(28, 28, 28),
        border: Color::Rgb(64, 64, 64),
        border_focus: Color::Rgb(210, 210, 210),
        text: Color::Rgb(255, 255, 255),
        dim: Color::Rgb(163, 163, 163),
        muted: Color::Rgb(128, 128, 128),
        primary: Color::Rgb(210, 210, 210),
        secondary: Color::Rgb(156, 156, 156),
        peak: Color::Rgb(242, 242, 242),
        grid: Color::Rgb(64, 64, 64),
        down_stops: [
            [0x6e, 0x6e, 0x6e],
            [0x8e, 0x8e, 0x8e],
            [0xb0, 0xb0, 0xb0],
            [0xd2, 0xd2, 0xd2],
            [0xf2, 0xf2, 0xf2],
        ],
        up_stops: [
            [0x5a, 0x5a, 0x5a],
            [0x7a, 0x7a, 0x7a],
            [0x9c, 0x9c, 0x9c],
            [0xbe, 0xbe, 0xbe],
            [0xe2, 0xe2, 0xe2],
        ],
    },
];

pub fn is_valid_flow_theme_slug(slug: &str) -> bool {
    let norm = slug.trim().to_ascii_lowercase();
    FLOW_THEMES.iter().any(|t| t.slug == norm)
}

pub fn flow_theme_index(slug: &str) -> usize {
    let norm = slug.trim().to_ascii_lowercase();
    FLOW_THEMES
        .iter()
        .position(|t| t.slug == norm)
        .unwrap_or(0)
}

fn color_rgb_tuple(c: Color, fallback: [u8; 3]) -> [u8; 3] {
    match c {
        Color::Rgb(r, g, b) => [r, g, b],
        _ => fallback,
    }
}

fn make_5_stops(base: [u8; 3], peak_tint: [u8; 3]) -> [[u8; 3]; 5] {
    let lerp = |a: [u8; 3], b: [u8; 3], t: f32| -> [u8; 3] {
        [
            (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t).round() as u8,
            (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t).round() as u8,
            (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t).round() as u8,
        ]
    };
    let dark = lerp(base, [20, 24, 30], 0.25);
    [
        dark,
        base,
        lerp(base, peak_tint, 0.25),
        lerp(base, peak_tint, 0.55),
        lerp(base, [242, 246, 250], 0.72),
    ]
}

pub fn resolve_flow_theme(slug: &str) -> FlowTheme {
    let norm = slug.trim().to_ascii_lowercase();
    if norm.is_empty() || norm == "termos-sync" {
        let pal = theme::palette();
        let preset = theme::current_preset();
        let (primary, secondary, peak) = match preset {
            theme::ThemePreset::Graphite => (
                theme::GREEN,
                Color::Rgb(124, 178, 214),
                theme::AMBER,
            ),
            theme::ThemePreset::Nord => (
                Color::Rgb(136, 192, 208),
                Color::Rgb(163, 190, 140),
                Color::Rgb(235, 203, 139),
            ),
            theme::ThemePreset::Gruvbox => (
                Color::Rgb(184, 187, 38),
                Color::Rgb(131, 165, 152),
                Color::Rgb(250, 189, 47),
            ),
            theme::ThemePreset::Ink => (
                Color::Rgb(124, 152, 198),
                Color::Rgb(104, 184, 138),
                theme::AMBER,
            ),
        };
        let p_rgb = color_rgb_tuple(primary, [104, 184, 138]);
        let s_rgb = color_rgb_tuple(secondary, [136, 192, 208]);
        let pk_rgb = color_rgb_tuple(peak, [218, 176, 104]);
        return FlowTheme {
            slug: "termos-sync",
            name: "TermOS Sync",
            group: "Sync",
            description: "inherits active TermOS palette",
            bg: pal.win_bg,
            surface: pal.win_alt,
            border: pal.border_dim,
            border_focus: pal.border_active,
            text: pal.fg,
            dim: pal.fg_dim,
            muted: pal.fg_muted,
            primary,
            secondary,
            peak,
            grid: pal.border_dim,
            down_stops: make_5_stops(p_rgb, pk_rgb),
            up_stops: make_5_stops(s_rgb, [230, 240, 248]),
        };
    }
    FLOW_THEMES
        .iter()
        .copied()
        .find(|t| t.slug == norm)
        .unwrap_or_else(|| resolve_flow_theme("termos-sync"))
}

pub fn five_stop_gradient(stops: &[[u8; 3]; 5], t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let seg = t * 4.0;
    let idx = (seg as usize).min(3);
    let local = (seg - idx as f32).clamp(0.0, 1.0);
    let a = stops[idx];
    let b = stops[idx + 1];
    Color::Rgb(
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * local).round() as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * local).round() as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * local).round() as u8,
    )
}

pub fn gradient_table(stops: &[[u8; 3]; 5], n: usize) -> Vec<Color> {
    if n <= 1 {
        return vec![Color::Rgb(stops[2][0], stops[2][1], stops[2][2])];
    }
    (0..n)
        .map(|i| five_stop_gradient(stops, (i as f32) / ((n - 1) as f32)))
        .collect()
}

/// 2x4 Unicode Braille dot mask: [dx (0..2)][dy (0..4)]
const DOT_MASK: [[u8; 4]; 2] = [
    [0x01, 0x02, 0x04, 0x40],
    [0x08, 0x10, 0x20, 0x80],
];

fn catmull_rom(samples: &[f64], t: f64) -> f64 {
    let n = samples.len();
    if n == 0 || !t.is_finite() {
        return 0.0;
    }
    if n == 1 || t <= 0.0 {
        return samples[0].clamp(0.0, 1.0);
    }
    if t >= (n - 1) as f64 {
        return samples[n - 1].clamp(0.0, 1.0);
    }
    let i = t.floor() as usize;
    let u = t - (i as f64);
    let p0 = samples[i.saturating_sub(1)];
    let p1 = samples[i];
    let p2 = samples[(i + 1).min(n - 1)];
    let p3 = samples[(i + 2).min(n - 1)];

    let val = 0.5
        * ((2.0 * p1)
            + (-p0 + p2) * u
            + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * u * u
            + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * u * u * u);
    if !val.is_finite() {
        0.0
    } else {
        val.clamp(0.0, 1.0)
    }
}

pub fn compute_scale_ceiling(
    top: &[u64],
    bottom: Option<&[u64]>,
    scale: FlowScale,
    fixed_max: Option<f64>,
) -> f64 {
    if let Some(m) = fixed_max
        && m > 0.0
    {
        return m;
    }
    let mut all: Vec<f64> = top.iter().map(|&v| v as f64).collect();
    if let Some(bot) = bottom {
        all.extend(bot.iter().map(|&v| v as f64));
    }
    let peak = all.iter().copied().fold(0.0f64, f64::max);
    if peak <= 0.0 {
        return 1.0;
    }
    match scale {
        FlowScale::Linear | FlowScale::Sqrt => (peak * 1.05).max(1.0),
        FlowScale::Auto => {
            if all.len() >= 12 {
                all.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let idx = ((all.len() - 1) as f64 * 0.92).round() as usize;
                let p92 = all[idx.min(all.len() - 1)];
                if p92 > 0.0 && peak > p92 * 2.2 {
                    return (p92 * 1.35).max(1.0);
                }
            }
            (peak * 1.08).max(1.0)
        }
    }
}

fn normalize_series(samples: &[u64], ceiling: f64, scale: FlowScale) -> Vec<f64> {
    if samples.is_empty() {
        return vec![0.0, 0.0];
    }
    let ceil = ceiling.max(1.0);
    let mut out: Vec<f64> = samples
        .iter()
        .map(|&v| {
            let ratio = ((v as f64) / ceil).clamp(0.0, 1.0);
            match scale {
                FlowScale::Linear => ratio,
                FlowScale::Sqrt => ratio.sqrt(),
                FlowScale::Auto => ratio.powf(0.65),
            }
        })
        .collect();
    if out.len() == 1 {
        out.push(out[0]);
    }
    out
}

pub fn velocity_glyph(samples: &[u64]) -> &'static str {
    if samples.len() < 4 {
        return "→";
    }
    let n = samples.len().min(12);
    let slice = &samples[samples.len() - n..];
    let mid = slice.len() / 2;
    let first: f64 = slice[..mid].iter().map(|&v| v as f64).sum::<f64>() / (mid.max(1) as f64);
    let second: f64 =
        slice[mid..].iter().map(|&v| v as f64).sum::<f64>() / ((slice.len() - mid).max(1) as f64);
    let base = first.max(1.0);
    let diff = (second - first) / base;
    if diff > 0.12 {
        "↗"
    } else if diff < -0.12 {
        "↘"
    } else {
        "→"
    }
}

pub struct BrailleWaveform<'a> {
    pub top: &'a [u64],
    pub bottom: Option<&'a [u64]>,
    pub scale: FlowScale,
    pub show_grid: bool,
    pub fixed_max: Option<f64>,
    pub down_stops: [[u8; 3]; 5],
    pub up_stops: [[u8; 3]; 5],
    pub axis_color: Color,
    pub grid_color: Color,
    pub bg_color: Color,
}

impl<'a> BrailleWaveform<'a> {
    pub fn new(top: &'a [u64], theme: &FlowTheme) -> Self {
        Self {
            top,
            bottom: None,
            scale: FlowScale::Auto,
            show_grid: true,
            fixed_max: None,
            down_stops: theme.down_stops,
            up_stops: theme.up_stops,
            axis_color: theme.dim,
            grid_color: theme.grid,
            bg_color: theme.bg,
        }
    }

    pub fn bottom(mut self, bottom: Option<&'a [u64]>) -> Self {
        self.bottom = bottom;
        self
    }

    pub fn scale(mut self, scale: FlowScale) -> Self {
        self.scale = scale;
        self
    }

    pub fn show_grid(mut self, show_grid: bool) -> Self {
        self.show_grid = show_grid;
        self
    }

    pub fn fixed_max(mut self, fixed_max: Option<f64>) -> Self {
        self.fixed_max = fixed_max;
        self
    }

    pub fn bg(mut self, bg: Color) -> Self {
        self.bg_color = bg;
        self
    }
}

impl Widget for BrailleWaveform<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let w = area.width as usize;
        let h = area.height as usize;

        for cy in 0..h {
            for cx in 0..w {
                if let Some(cell) = buf.cell_mut((area.x + cx as u16, area.y + cy as u16)) {
                    cell.set_char(' ').set_bg(self.bg_color);
                }
            }
        }

        let ceiling = compute_scale_ceiling(self.top, self.bottom, self.scale, self.fixed_max);
        let top_norm = normalize_series(self.top, ceiling, self.scale);
        let dot_cols = w * 2;
        let top_idle = top_norm.iter().all(|&v| v <= 0.02);

        if let Some(bot_samples) = self.bottom {
            // Mirrored mode: top grows upward from dedicated `┈┈┈` axis row, bottom grows downward
            let bot_norm = normalize_series(bot_samples, ceiling, self.scale);
            let bot_idle = bot_norm.iter().all(|&v| v <= 0.02);
            let idle = top_idle && bot_idle;

            let (top_rows, has_axis_row, bot_rows) = if h >= 3 {
                let tr = (h - 1) / 2;
                let br = h - 1 - tr;
                (tr, true, br)
            } else {
                let tr = (h / 2).max(1);
                let br = h.saturating_sub(tr);
                (tr, false, br)
            };

            let top_dot_rows = top_rows * 4;
            let bot_dot_rows = bot_rows * 4;
            let top_grad = gradient_table(&self.down_stops, top_dot_rows.max(1));
            let bot_grad = gradient_table(&self.up_stops, bot_dot_rows.max(1));

            let mut top_masks = vec![0u8; w * top_rows];
            let mut top_max_h = vec![0usize; w * top_rows];
            let mut bot_masks = vec![0u8; w * bot_rows];
            let mut bot_max_h = vec![0usize; w * bot_rows];

            if !idle {
                for col in 0..dot_cols {
                    let cx = col / 2;
                    let dx = col % 2;

                    let t_top = if dot_cols <= 1 {
                        0.0
                    } else {
                        (col as f64) / ((dot_cols - 1) as f64) * ((top_norm.len() - 1) as f64)
                    };
                    let v_top = catmull_rom(&top_norm, t_top);
                    let fill_top = (v_top * top_dot_rows as f64).round() as usize;
                    for r in 0..fill_top.min(top_dot_rows) {
                        let y = (top_dot_rows - 1) - r;
                        let cy = y / 4;
                        let dy = y % 4;
                        let idx = cy * w + cx;
                        top_masks[idx] |= DOT_MASK[dx][dy];
                        if r + 1 > top_max_h[idx] {
                            top_max_h[idx] = r + 1;
                        }
                    }

                    if bot_dot_rows > 0 {
                        let t_bot = if dot_cols <= 1 {
                            0.0
                        } else {
                            (col as f64) / ((dot_cols - 1) as f64) * ((bot_norm.len() - 1) as f64)
                        };
                        let v_bot = catmull_rom(&bot_norm, t_bot);
                        let fill_bot = (v_bot * bot_dot_rows as f64).round() as usize;
                        for r in 0..fill_bot.min(bot_dot_rows) {
                            let cy = r / 4;
                            let dy = r % 4;
                            let idx = cy * w + cx;
                            bot_masks[idx] |= DOT_MASK[dx][dy];
                            if r + 1 > bot_max_h[idx] {
                                bot_max_h[idx] = r + 1;
                            }
                        }
                    }
                }
            }

            // Render top half
            let top_mid_dot_y = (top_dot_rows.saturating_sub(1)) / 2;
            let top_mid_cy = top_mid_dot_y / 4;
            let top_mid_dy = top_mid_dot_y % 4;
            for cy in 0..top_rows {
                for cx in 0..w {
                    let idx = cy * w + cx;
                    let mask = top_masks[idx];
                    if idle && cy == top_rows - 1 {
                        // Subtle dotted idle baseline along bottom of top half
                        let ch = char::from_u32(0x2800 + DOT_MASK[0][3] as u32).unwrap_or('⡀');
                        if let Some(cell) = buf.cell_mut((area.x + cx as u16, area.y + cy as u16)) {
                            cell.set_char(ch)
                                .set_fg(self.axis_color)
                                .set_bg(self.bg_color);
                        }
                    } else if mask != 0 {
                        let ch = char::from_u32(0x2800 + mask as u32).unwrap_or(' ');
                        let ti = (top_max_h[idx].saturating_sub(1)).min(top_grad.len() - 1);
                        if let Some(cell) = buf.cell_mut((area.x + cx as u16, area.y + cy as u16)) {
                            cell.set_char(ch).set_fg(top_grad[ti]).set_bg(self.bg_color);
                        }
                    } else if !idle && self.show_grid && cy == top_mid_cy && top_rows >= 2 {
                        let ch = char::from_u32(0x2800 + DOT_MASK[0][top_mid_dy] as u32)
                            .unwrap_or(' ');
                        if let Some(cell) = buf.cell_mut((area.x + cx as u16, area.y + cy as u16)) {
                            cell.set_char(ch)
                                .set_fg(self.grid_color)
                                .set_bg(self.bg_color);
                        }
                    }
                }
            }

            // Dedicated center axis row (`┈┈┈┈`) matching flow
            if has_axis_row {
                let axis_y = area.y + top_rows as u16;
                for cx in 0..w {
                    if let Some(cell) = buf.cell_mut((area.x + cx as u16, axis_y)) {
                        cell.set_char('┈')
                            .set_fg(self.axis_color)
                            .set_bg(self.bg_color);
                    }
                }
            }

            // Render bottom half
            let bot_y_off = top_rows + usize::from(has_axis_row);
            let bot_mid_dot_y = bot_dot_rows / 2;
            let bot_mid_cy = bot_mid_dot_y / 4;
            let bot_mid_dy = bot_mid_dot_y % 4;
            for cy in 0..bot_rows {
                for cx in 0..w {
                    let idx = cy * w + cx;
                    let mask = bot_masks[idx];
                    if idle && cy == 0 {
                        let ch = char::from_u32(0x2800 + DOT_MASK[0][0] as u32).unwrap_or('⠁');
                        if let Some(cell) =
                            buf.cell_mut((area.x + cx as u16, area.y + (bot_y_off + cy) as u16))
                        {
                            cell.set_char(ch)
                                .set_fg(self.axis_color)
                                .set_bg(self.bg_color);
                        }
                    } else if mask != 0 {
                        let ch = char::from_u32(0x2800 + mask as u32).unwrap_or(' ');
                        let ti = (bot_max_h[idx].saturating_sub(1)).min(bot_grad.len() - 1);
                        if let Some(cell) =
                            buf.cell_mut((area.x + cx as u16, area.y + (bot_y_off + cy) as u16))
                        {
                            cell.set_char(ch).set_fg(bot_grad[ti]).set_bg(self.bg_color);
                        }
                    } else if !idle && self.show_grid && cy == bot_mid_cy && bot_rows >= 2 {
                        let ch = char::from_u32(0x2800 + DOT_MASK[0][bot_mid_dy] as u32)
                            .unwrap_or(' ');
                        if let Some(cell) =
                            buf.cell_mut((area.x + cx as u16, area.y + (bot_y_off + cy) as u16))
                        {
                            cell.set_char(ch)
                                .set_fg(self.grid_color)
                                .set_bg(self.bg_color);
                        }
                    }
                }
            }
        } else {
            // Single-sided mode: bottom-up filled Braille curve + optional `┈┈┈` baseline
            let (wave_rows, has_base_row) = if h >= 3 { (h - 1, true) } else { (h, false) };
            let dot_rows = wave_rows * 4;
            let grad = gradient_table(&self.down_stops, dot_rows.max(1));
            let mut masks = vec![0u8; w * wave_rows];
            let mut max_h = vec![0usize; w * wave_rows];

            if !top_idle {
                for col in 0..dot_cols {
                    let t = if dot_cols <= 1 {
                        0.0
                    } else {
                        (col as f64) / ((dot_cols - 1) as f64) * ((top_norm.len() - 1) as f64)
                    };
                    let v = catmull_rom(&top_norm, t);
                    let fill = (v * dot_rows as f64).round() as usize;
                    let cx = col / 2;
                    let dx = col % 2;
                    for r in 0..fill.min(dot_rows) {
                        let y = (dot_rows - 1) - r;
                        let cy = y / 4;
                        let dy = y % 4;
                        let idx = cy * w + cx;
                        masks[idx] |= DOT_MASK[dx][dy];
                        if r + 1 > max_h[idx] {
                            max_h[idx] = r + 1;
                        }
                    }
                }
            }

            let mid_dot_y = (dot_rows.saturating_sub(1)) / 2;
            let mid_cy = mid_dot_y / 4;
            let mid_dy = mid_dot_y % 4;
            for cy in 0..wave_rows {
                for cx in 0..w {
                    let idx = cy * w + cx;
                    let mask = masks[idx];
                    if top_idle && cy == wave_rows - 1 {
                        let ch = char::from_u32(0x2800 + DOT_MASK[0][3] as u32).unwrap_or('⡀');
                        if let Some(cell) = buf.cell_mut((area.x + cx as u16, area.y + cy as u16)) {
                            cell.set_char(ch)
                                .set_fg(self.axis_color)
                                .set_bg(self.bg_color);
                        }
                    } else if mask != 0 {
                        let ch = char::from_u32(0x2800 + mask as u32).unwrap_or(' ');
                        let ti = (max_h[idx].saturating_sub(1)).min(grad.len() - 1);
                        if let Some(cell) = buf.cell_mut((area.x + cx as u16, area.y + cy as u16)) {
                            cell.set_char(ch).set_fg(grad[ti]).set_bg(self.bg_color);
                        }
                    } else if !top_idle && self.show_grid && cy == mid_cy && wave_rows >= 2 {
                        let ch =
                            char::from_u32(0x2800 + DOT_MASK[0][mid_dy] as u32).unwrap_or(' ');
                        if let Some(cell) = buf.cell_mut((area.x + cx as u16, area.y + cy as u16)) {
                            cell.set_char(ch)
                                .set_fg(self.grid_color)
                                .set_bg(self.bg_color);
                        }
                    }
                }
            }

            if has_base_row {
                let base_y = area.y + wave_rows as u16;
                for cx in 0..w {
                    if let Some(cell) = buf.cell_mut((area.x + cx as u16, base_y)) {
                        cell.set_char('┈')
                            .set_fg(self.axis_color)
                            .set_bg(self.bg_color);
                    }
                }
            }
        }
    }
}

/// 5x5 block digit patterns ported directly from `programmersd21/flow/internal/ui/bigdigits.go`.
fn glyph_rows_5x5(ch: char) -> [&'static str; 5] {
    match ch {
        '0' => ["█████", "██ ██", "██ ██", "██ ██", "█████"],
        '1' => ["   ██", "   ██", "   ██", "   ██", "   ██"],
        '2' => ["█████", "   ██", "█████", "██   ", "█████"],
        '3' => ["█████", "   ██", "█████", "   ██", "█████"],
        '4' => ["██ ██", "██ ██", "█████", "   ██", "   ██"],
        '5' => ["█████", "██   ", "█████", "   ██", "█████"],
        '6' => ["█████", "██   ", "█████", "██ ██", "█████"],
        '7' => ["█████", "   ██", "   ██", "   ██", "   ██"],
        '8' => ["█████", "██ ██", "█████", "██ ██", "█████"],
        '9' => ["█████", "██ ██", "█████", "   ██", "█████"],
        '.' => ["  ", "  ", "  ", "  ", "██"],
        '-' => ["     ", "     ", "█████", "     ", "     "],
        '%' => ["██  █", "   █ ", "  █  ", " █   ", "█  ██"],
        _ => ["     ", "     ", "     ", "     ", "     "],
    }
}

/// Renders `flow`'s 5-row vertically shaded block digits using `▀` (`fg(topCol)` / `bg(botCol)`)
/// over a 10-step gradient from `stops`.
pub fn hero_digit_lines_5x5(value: &str, stops: &[[u8; 3]; 5], bg: Color) -> Vec<Line<'static>> {
    let mut raw_rows: [Vec<char>; 5] = Default::default();
    for (i, ch) in value.chars().enumerate() {
        if i > 0 {
            for r in &mut raw_rows {
                r.push(' ');
            }
        }
        let pat = glyph_rows_5x5(ch);
        for r in 0..5 {
            raw_rows[r].extend(pat[r].chars());
        }
    }

    let table = gradient_table(stops, 10);
    let mut out = Vec::with_capacity(5);
    for r in 0..5 {
        let top_col = table[9 - r * 2];
        let bot_col = table[8 - r * 2];
        let mut spans: Vec<Span<'static>> = Vec::new();
        let row = &raw_rows[r];
        let mut i = 0;
        while i < row.len() {
            if row[i] == ' ' {
                let mut j = i + 1;
                while j < row.len() && row[j] == ' ' {
                    j += 1;
                }
                spans.push(Span::styled(" ".repeat(j - i), Style::default().bg(bg)));
                i = j;
            } else {
                let mut j = i + 1;
                while j < row.len() && row[j] != ' ' {
                    j += 1;
                }
                spans.push(Span::styled(
                    "▀".repeat(j - i),
                    Style::default().fg(top_col).bg(bot_col),
                ));
                i = j;
            }
        }
        out.push(Line::from(spans));
    }
    out
}

/// Returns the plain character width of a 5x5 hero digit string.
pub fn hero_digits_width_5x5(value: &str) -> usize {
    let mut w = 0usize;
    for (i, ch) in value.chars().enumerate() {
        if i > 0 {
            w += 1;
        }
        w += glyph_rows_5x5(ch)[0].chars().count();
    }
    w
}

/// Renders `flow`'s 3-row shaded block digits as `Line`s for compact terminal heights.
pub fn hero_digit_lines_3x3(value: &str, stops: &[[u8; 3]; 5], bg: Color) -> Vec<Line<'static>> {
    let rows = big_digit_lines(value, "");
    let table = gradient_table(stops, 6);
    rows.iter()
        .enumerate()
        .map(|(r, text)| {
            let fg = table[(5 - r * 2).min(5)];
            Line::from(Span::styled(
                text.clone(),
                Style::default()
                    .fg(fg)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            ))
        })
        .collect()
}

fn glyph_rows(ch: char) -> [&'static str; 3] {
    match ch {
        '0' => ["█▀█", "█ █", "█▄█"],
        '1' => ["▄█ ", " █ ", "▄█▄"],
        '2' => ["▀▀█", "▄▀▀", "█▄▄"],
        '3' => ["▀▀█", " ▀█", "▄▄█"],
        '4' => ["█ █", "▀▀█", "  █"],
        '5' => ["█▀▀", "▀▀█", "▄▄█"],
        '6' => ["█▀▀", "█▀█", "█▄█"],
        '7' => ["▀▀█", "  █", "  █"],
        '8' => ["█▀█", "█▀█", "█▄█"],
        '9' => ["█▀█", "▀▀█", "▄▄█"],
        '.' => [" ", " ", "▄"],
        '%' => ["█ ▄", " ▀ ", "▀ █"],
        '/' => ["  █", " █ ", "█  "],
        '-' => ["   ", "▀▀▀", "   "],
        _ => [" ", " ", " "],
    }
}

/// Renders 3-row crisp Unicode block digits (`█`, `▀`, `▄`) with an optional compact unit suffix.
pub fn big_digit_lines(value: &str, unit: &str) -> [String; 3] {
    let mut rows = [String::new(), String::new(), String::new()];
    for (i, ch) in value.chars().enumerate() {
        if i > 0 {
            for r in &mut rows {
                r.push(' ');
            }
        }
        let g = glyph_rows(ch);
        for r in 0..3 {
            rows[r].push_str(g[r]);
        }
    }
    if !unit.is_empty() {
        let pad = " ".repeat(unit.chars().count() + 1);
        rows[0].push_str(&pad);
        rows[1].push_str(&pad);
        rows[2].push(' ');
        rows[2].push_str(unit);
    }
    rows
}

/// Formats bytes/sec (or bits/sec when `use_bits` is true) into `(number_str, unit_str)`.
pub fn format_rate(bytes_per_sec: u64, use_bits: bool) -> (String, &'static str) {
    let mut val = bytes_per_sec as f64;
    if use_bits {
        val *= 8.0;
    }
    let units: [&'static str; 5] = if use_bits {
        ["b/s", "Kb/s", "Mb/s", "Gb/s", "Tb/s"]
    } else {
        ["B/s", "KB/s", "MB/s", "GB/s", "TB/s"]
    };
    let mut ui = 0usize;
    while val >= 1024.0 && ui < units.len() - 1 {
        val /= 1024.0;
        ui += 1;
    }
    let num = if val >= 100.0 {
        format!("{val:.0}")
    } else if val >= 10.0 {
        format!("{val:.1}")
    } else if val >= 0.05 {
        format!("{val:.2}")
    } else {
        "0".to_string()
    };
    let trimmed = if num != "0" && num.contains('.') {
        let t = num.trim_end_matches('0').trim_end_matches('.');
        if t.is_empty() {
            "0".to_string()
        } else {
            t.to_string()
        }
    } else {
        num
    };
    (trimmed, units[ui])
}

pub fn format_rate_string(bytes_per_sec: u64, use_bits: bool) -> String {
    let (num, unit) = format_rate(bytes_per_sec, use_bits);
    format!("{num} {unit}")
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut ui = 0usize;
    while val >= 1024.0 && ui < UNITS.len() - 1 {
        val /= 1024.0;
        ui += 1;
    }
    if ui == 0 {
        format!("{bytes} B")
    } else if val >= 100.0 {
        format!("{val:.0} {}", UNITS[ui])
    } else {
        format!("{val:.1} {}", UNITS[ui])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_registry_has_nine_plus_palettes_and_resolves_termos_sync() {
        assert!(FLOW_THEMES.len() >= 9);
        assert!(is_valid_flow_theme_slug("termos-sync"));
        assert!(is_valid_flow_theme_slug("tokyo-night"));
        assert!(is_valid_flow_theme_slug("atelier"));
        assert!(is_valid_flow_theme_slug("linear"));
        assert!(!is_valid_flow_theme_slug("unknown-theme"));

        let sync = resolve_flow_theme("termos-sync");
        assert_eq!(sync.slug, "termos-sync");
        let drac = resolve_flow_theme("dracula");
        assert_eq!(drac.name, "Dracula");
    }

    #[test]
    fn braille_waveform_renders_single_and_mirrored_without_panic() {
        let theme = resolve_flow_theme("atelier");
        let top = vec![10, 40, 90, 30, 60, 80, 20, 50];
        let bot = vec![5, 20, 45, 15, 30, 40, 10, 25];

        let area = Rect::new(0, 0, 20, 7);
        let mut buf = Buffer::empty(area);
        BrailleWaveform::new(&top, &theme)
            .scale(FlowScale::Auto)
            .show_grid(true)
            .render(area, &mut buf);

        let mut has_braille = false;
        for y in 0..area.height {
            for x in 0..area.width {
                let ch = buf
                    .cell((x, y))
                    .map(|c| c.symbol().chars().next().unwrap_or(' '))
                    .unwrap_or(' ');
                if ('\u{2800}'..='\u{28FF}').contains(&ch) {
                    has_braille = true;
                }
            }
        }
        assert!(has_braille);

        let mut buf2 = Buffer::empty(area);
        BrailleWaveform::new(&top, &theme)
            .bottom(Some(&bot))
            .scale(FlowScale::Sqrt)
            .show_grid(true)
            .render(area, &mut buf2);

        let mut has_mirrored_braille = false;
        let mut has_axis = false;
        for y in 0..area.height {
            for x in 0..area.width {
                let ch = buf2
                    .cell((x, y))
                    .map(|c| c.symbol().chars().next().unwrap_or(' '))
                    .unwrap_or(' ');
                if ('\u{2800}'..='\u{28FF}').contains(&ch) {
                    has_mirrored_braille = true;
                }
                if ch == '┈' {
                    has_axis = true;
                }
            }
        }
        assert!(has_mirrored_braille);
        assert!(has_axis);
    }

    #[test]
    fn big_digit_lines_5x5_and_3x3_and_format_rate_work() {
        let theme = resolve_flow_theme("atelier");
        let lines5 = hero_digit_lines_5x5("4.52", &theme.down_stops, theme.bg);
        assert_eq!(lines5.len(), 5);
        assert_eq!(hero_digits_width_5x5("4.52"), 20);

        let lines = big_digit_lines("42.5", "MB/s");
        assert_eq!(lines.len(), 3);
        assert!(lines[2].ends_with(" MB/s"));
        assert!(lines[0].contains('█') || lines[0].contains('▀'));

        assert_eq!(format_rate(0, false), ("0".to_string(), "B/s"));
        assert_eq!(format_rate(1536, false), ("1.5".to_string(), "KB/s"));
        assert_eq!(format_rate(1_048_576, true), ("8".to_string(), "Mb/s"));
    }

    #[test]
    fn responsive_layout_steps_down_to_mini() {
        assert_eq!(FlowLayout::Hero.effective(80, 24), FlowLayout::Hero);
        assert_eq!(FlowLayout::Hero.effective(59, 24), FlowLayout::Mini);
        assert_eq!(FlowLayout::Hero.effective(80, 17), FlowLayout::Mini);
        assert_eq!(FlowLayout::Compact.effective(70, 20), FlowLayout::Compact);
    }
}
