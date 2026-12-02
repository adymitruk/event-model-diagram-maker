use gpui_kit::{Hsla, hsla, rgb};

pub fn board_bg() -> Hsla {
    rgb(0xffffff).into()
}

pub fn text_primary() -> Hsla {
    rgb(0x1c1c1c).into()
}

pub fn wire_ink() -> Hsla {
    text_primary()
}

pub fn text_muted() -> Hsla {
    rgb(0x5b6470).into()
}

pub fn border_subtle() -> Hsla {
    rgb(0xd4dae2).into()
}

pub fn wfl_blue() -> Hsla {
    rgb(0x0055ff).into()
}

pub fn com_hdr() -> Hsla {
    rgb(0x7cc0e2).into()
}

pub fn com_bg() -> Hsla {
    rgb(0xd6edf8).into()
}

pub fn rmo_hdr() -> Hsla {
    rgb(0x7dca97).into()
}

pub fn rmo_bg() -> Hsla {
    rgb(0xdaf3e1).into()
}

pub fn evt_hdr() -> Hsla {
    rgb(0xe7a772).into()
}

pub fn evt_bg() -> Hsla {
    rgb(0xfde8d4).into()
}

pub fn err_hdr() -> Hsla {
    rgb(0xe68888).into()
}

pub fn err_bg() -> Hsla {
    rgb(0xfcd9d9).into()
}

pub fn pro_hdr() -> Hsla {
    rgb(0xbec6d4).into()
}

pub fn pro_bg() -> Hsla {
    rgb(0xedf1f6).into()
}

pub fn scr_bg() -> Hsla {
    rgb(0xffffff).into()
}

pub fn map_bg() -> Hsla {
    rgb(0xfff5d8).into()
}

pub fn map_fg() -> Hsla {
    rgb(0x6e4f00).into()
}

pub fn prop_hot_bg() -> Hsla {
    rgb(0xfff1a8).into()
}

pub fn prop_hot_border() -> Hsla {
    rgb(0xd4a900).into()
}

pub fn com_data_fill() -> Hsla {
    rgb(0xcce6fb).into()
}

pub fn rmo_data_fill() -> Hsla {
    rgb(0xd2f1d9).into()
}

pub fn err_data_fill() -> Hsla {
    rgb(0xfcd9d9).into()
}

pub fn connector_ink(alpha: f32) -> Hsla {
    hsla(0.0, 0.0, 0.11, alpha.clamp(0.05, 1.0))
}

pub fn connector_hot() -> Hsla {
    rgb(0x0055ff).into()
}

pub fn card_colors(kind: &str) -> (Hsla, Hsla) {
    match kind {
        "com" => (com_hdr(), com_bg()),
        "rmo" => (rmo_hdr(), rmo_bg()),
        "evt" => (evt_hdr(), evt_bg()),
        "err" => (err_hdr(), err_bg()),
        "pro" => (pro_hdr(), pro_bg()),
        _ => (rgb(0xe8ecf2).into(), scr_bg()),
    }
}
