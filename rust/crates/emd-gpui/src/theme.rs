use gpui_kit::{Hsla, hsla, rgb};
use std::cell::Cell;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "System",
            ThemeMode::Light => "Light",
            ThemeMode::Dark => "Dark",
        }
    }
}

thread_local! {
    static DARK_MODE: Cell<bool> = const { Cell::new(false) };
}

#[inline]
pub fn set_dark_mode(dark: bool) {
    DARK_MODE.with(|c| c.set(dark));
}

#[inline]
pub fn is_dark_mode() -> bool {
    DARK_MODE.with(Cell::get)
}

#[inline]
fn pick(light: u32, dark: u32) -> Hsla {
    if is_dark_mode() {
        rgb(dark).into()
    } else {
        rgb(light).into()
    }
}

pub fn board_bg() -> Hsla {
    pick(0xffffff, 0x11161f)
}

pub fn surface_bg() -> Hsla {
    pick(0xffffff, 0x1b2230)
}

pub fn surface_elevated() -> Hsla {
    pick(0xf8fafc, 0x222a3a)
}

pub fn surface_muted() -> Hsla {
    pick(0xe2e8f0, 0x334155)
}

pub fn surface_chrome() -> Hsla {
    if is_dark_mode() {
        hsla(220.0 / 360.0, 0.25, 0.14, 0.95)
    } else {
        hsla(0.0, 0.0, 1.0, 0.94)
    }
}

pub fn surface_glass() -> Hsla {
    if is_dark_mode() {
        hsla(220.0 / 360.0, 0.25, 0.14, 0.78)
    } else {
        hsla(0.0, 0.0, 1.0, 0.75)
    }
}

pub fn text_primary() -> Hsla {
    pick(0x1c1c1c, 0xe6edf3)
}

pub fn wire_ink() -> Hsla {
    text_primary()
}

pub fn text_muted() -> Hsla {
    pick(0x5b6470, 0x94a3b8)
}

pub fn border_subtle() -> Hsla {
    pick(0xd4dae2, 0x30394a)
}

pub fn popover_border() -> Hsla {
    pick(0x94a3b8, 0x475569)
}

pub fn divider_color() -> Hsla {
    if is_dark_mode() {
        hsla(0.0, 0.0, 1.0, 0.10)
    } else {
        hsla(0.0, 0.0, 0.0, 0.08)
    }
}

pub fn wfl_blue() -> Hsla {
    pick(0x0055ff, 0x4f8cff)
}

pub fn accent_bg() -> Hsla {
    pick(0xe8f0ff, 0x1d3557)
}

pub fn accent_bg_soft() -> Hsla {
    pick(0xf0f6ff, 0x192d4a)
}

pub fn accent_border() -> Hsla {
    pick(0x2563eb, 0x4f8cff)
}

pub fn accent_border_soft() -> Hsla {
    pick(0x8ab4f8, 0x3b6cb5)
}

pub fn accent_fg() -> Hsla {
    pick(0x1d4ed8, 0x93c5fd)
}

pub fn selection_bg() -> Hsla {
    if is_dark_mode() {
        hsla(213.0 / 360.0, 0.94, 0.68, 0.36)
    } else {
        hsla(217.0 / 360.0, 0.91, 0.60, 0.28)
    }
}

pub fn wire_btn_bg() -> Hsla {
    pick(0xf9fafb, 0x263142)
}

pub fn wire_tbl_hdr_bg() -> Hsla {
    pick(0xf3f4f6, 0x2a3446)
}

pub fn wire_tbl_rule() -> Hsla {
    pick(0xe5e7eb, 0x364152)
}

pub fn table_row_alt() -> Hsla {
    if is_dark_mode() {
        hsla(0.0, 0.0, 1.0, 0.08)
    } else {
        hsla(0.0, 0.0, 1.0, 0.22)
    }
}

pub fn table_hdr_fill() -> Hsla {
    if is_dark_mode() {
        hsla(0.0, 0.0, 1.0, 0.12)
    } else {
        hsla(0.0, 0.0, 0.11, 0.06)
    }
}

pub fn table_rule_color() -> Hsla {
    if is_dark_mode() {
        hsla(214.0 / 360.0, 0.25, 0.78, 0.24)
    } else {
        hsla(0.0, 0.0, 0.11, 0.22)
    }
}

pub fn com_hdr() -> Hsla {
    pick(0x7cc0e2, 0x1f5a7a)
}

pub fn com_bg() -> Hsla {
    pick(0xd6edf8, 0x16364a)
}

pub fn rmo_hdr() -> Hsla {
    pick(0x7dca97, 0x1f6640)
}

pub fn rmo_bg() -> Hsla {
    pick(0xdaf3e1, 0x153b27)
}

pub fn emd_gwt_bg() -> Hsla {
    pick(0xf3f8f5, 0x141d1c)
}

pub fn emd_gwt_border() -> Hsla {
    pick(0xb8d6c3, 0x274437)
}

pub fn emd_gwt_label() -> Hsla {
    pick(0x2f6b47, 0x7cc69c)
}

pub fn evt_hdr() -> Hsla {
    pick(0xe7a772, 0x8a4f1f)
}

pub fn evt_bg() -> Hsla {
    pick(0xfde8d4, 0x452a16)
}

pub fn err_hdr() -> Hsla {
    pick(0xe68888, 0x8a2e34)
}

pub fn err_bg() -> Hsla {
    pick(0xfcd9d9, 0x471c20)
}

pub fn pro_hdr() -> Hsla {
    pick(0xbec6d4, 0x3f4b5e)
}

pub fn pro_bg() -> Hsla {
    pick(0xedf1f6, 0x232b38)
}

pub fn scr_bg() -> Hsla {
    pick(0xffffff, 0x1b222e)
}

pub fn scr_hdr() -> Hsla {
    pick(0xe8ecf2, 0x2a3444)
}

pub fn map_bg() -> Hsla {
    pick(0xfff5d8, 0x473915)
}

pub fn map_fg() -> Hsla {
    pick(0x6e4f00, 0xfde68a)
}

pub fn prop_hot_bg() -> Hsla {
    pick(0xfff1a8, 0x5c4813)
}

pub fn prop_hot_border() -> Hsla {
    pick(0xd4a900, 0xeab308)
}

pub fn com_data_fill() -> Hsla {
    pick(0xcce6fb, 0x1b4965)
}

pub fn rmo_data_fill() -> Hsla {
    pick(0xd2f1d9, 0x1a4d32)
}

pub fn err_data_fill() -> Hsla {
    pick(0xfcd9d9, 0x5c1f24)
}

pub fn connector_ink(alpha: f32) -> Hsla {
    if is_dark_mode() {
        hsla(214.0 / 360.0, 0.28, 0.78, alpha.clamp(0.05, 1.0))
    } else {
        hsla(0.0, 0.0, 0.11, alpha.clamp(0.05, 1.0))
    }
}

pub fn connector_hot() -> Hsla {
    wfl_blue()
}

pub fn card_colors(kind: &str) -> (Hsla, Hsla) {
    match kind {
        "com" => (com_hdr(), com_bg()),
        "rmo" => (rmo_hdr(), rmo_bg()),
        "evt" => (evt_hdr(), evt_bg()),
        "err" => (err_hdr(), err_bg()),
        "pro" => (pro_hdr(), pro_bg()),
        _ => (scr_hdr(), scr_bg()),
    }
}
