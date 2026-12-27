use crate::theme::is_dark_mode;
use emd_core::GameSceneElement;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Bounds, Hsla, IntoElement, ParentElement, PathBuilder, Pixels, Point, Styled,
    Window, canvas, div, fill, hsla, px, size,
};

pub const GAME_SCENE_W: f32 = 252.0;
pub const GAME_SCENE_H: f32 = 156.0;

pub const GAME_ELEMENT_KINDS: &[(&str, &str)] = &[
    ("character", "+ Char"),
    ("hitbox", "+ HitBox"),
    ("floor", "+ Floor"),
    ("ceiling", "+ Ceiling"),
    ("wall", "+ Wall"),
    ("stairs", "+ Stairs"),
    ("map", "+ Map"),
    ("drawing", "+ Draw"),
];

pub fn default_game_scene_for_title(title: &str) -> Vec<GameSceneElement> {
    let scene_label = if title.trim().is_empty() {
        "Hero".to_string()
    } else {
        title.trim().chars().take(18).collect()
    };
    vec![
        GameSceneElement {
            kind: "ceiling".into(),
            label: "Ceiling".into(),
            x: 0,
            y: 0,
            w: 1000,
            h: 105,
            variant: "beams".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        GameSceneElement {
            kind: "wall".into(),
            label: "Left Wall".into(),
            x: 0,
            y: 105,
            w: 62,
            h: 745,
            variant: "brick".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        GameSceneElement {
            kind: "wall".into(),
            label: "Right Wall".into(),
            x: 938,
            y: 105,
            w: 62,
            h: 745,
            variant: "brick".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        GameSceneElement {
            kind: "floor".into(),
            label: "Ground".into(),
            x: 0,
            y: 845,
            w: 1000,
            h: 155,
            variant: "ground".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        GameSceneElement {
            kind: "floor".into(),
            label: "Ledge".into(),
            x: 590,
            y: 555,
            w: 348,
            h: 70,
            variant: "platform".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        GameSceneElement {
            kind: "stairs".into(),
            label: "Stairs".into(),
            x: 410,
            y: 555,
            w: 182,
            h: 290,
            variant: "right".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        GameSceneElement {
            kind: "map".into(),
            label: "Map".into(),
            x: 705,
            y: 140,
            w: 215,
            h: 235,
            variant: "grid".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        GameSceneElement {
            kind: "drawing".into(),
            label: "Arc".into(),
            x: 215,
            y: 445,
            w: 210,
            h: 195,
            variant: "arc".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        GameSceneElement {
            kind: "drawing".into(),
            label: "Star".into(),
            x: 318,
            y: 375,
            w: 72,
            h: 95,
            variant: "star".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        GameSceneElement {
            kind: "drawing".into(),
            label: "Crate".into(),
            x: 105,
            y: 725,
            w: 76,
            h: 120,
            variant: "crate".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        GameSceneElement {
            kind: "hitbox".into(),
            label: "Hurt".into(),
            x: 205,
            y: 565,
            w: 96,
            h: 280,
            variant: "hurt".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        GameSceneElement {
            kind: "hitbox".into(),
            label: "Hit".into(),
            x: 300,
            y: 620,
            w: 88,
            h: 130,
            variant: "attack".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        GameSceneElement {
            kind: "character".into(),
            label: scene_label,
            x: 218,
            y: 575,
            w: 70,
            h: 268,
            variant: "hero".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        GameSceneElement {
            kind: "character".into(),
            label: "Enemy".into(),
            x: 735,
            y: 388,
            w: 72,
            h: 168,
            variant: "enemy".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
    ]
}

pub fn next_game_element_template(kind: &str, count: usize) -> GameSceneElement {
    let shift = ((count % 4) as i32) * 36;
    match kind {
        "character" => GameSceneElement {
            kind: "character".into(),
            label: format!("Unit {}", count + 1),
            x: (160 + shift * 2).min(820),
            y: 575,
            w: 70,
            h: 268,
            variant: if count % 3 == 0 {
                "hero"
            } else if count % 3 == 1 {
                "enemy"
            } else {
                "npc"
            }
            .into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        "hitbox" => GameSceneElement {
            kind: "hitbox".into(),
            label: "Box".into(),
            x: (280 + shift).min(780),
            y: 600,
            w: 100,
            h: 140,
            variant: if count % 2 == 0 { "attack" } else { "hurt" }.into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        "floor" => GameSceneElement {
            kind: "floor".into(),
            label: "Platform".into(),
            x: (160 + shift * 2).min(640),
            y: 440 - ((count % 2) as i32) * 70,
            w: 240,
            h: 64,
            variant: "platform".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        "ceiling" => GameSceneElement {
            kind: "ceiling".into(),
            label: "Ceiling".into(),
            x: 0,
            y: 0,
            w: 1000,
            h: 105,
            variant: "beams".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        "wall" => GameSceneElement {
            kind: "wall".into(),
            label: "Wall".into(),
            x: (480 + shift).min(880),
            y: 260,
            w: 58,
            h: 585,
            variant: "brick".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        "stairs" => GameSceneElement {
            kind: "stairs".into(),
            label: "Stairs".into(),
            x: (360 + shift).min(740),
            y: 555,
            w: 180,
            h: 290,
            variant: if count % 2 == 0 { "right" } else { "left" }.into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        "map" => GameSceneElement {
            kind: "map".into(),
            label: "Map".into(),
            x: 705,
            y: 140,
            w: 215,
            h: 235,
            variant: "grid".into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
        _ => GameSceneElement {
            kind: "drawing".into(),
            label: "Draw".into(),
            x: (220 + shift * 2).min(760),
            y: 380,
            w: 120,
            h: 120,
            variant: match count % 4 {
                0 => "star",
                1 => "crate",
                2 => "door",
                _ => "arc",
            }
            .into(),
            data_prop: String::new(),
            data_class: String::new(),
        },
    }
}

pub fn cycle_game_element_variant(el: &mut GameSceneElement) {
    let next = match el.kind.as_str() {
        "character" => match el.variant.as_str() {
            "hero" => "enemy",
            "enemy" => "npc",
            "npc" => "jump",
            _ => "hero",
        },
        "hitbox" => match el.variant.as_str() {
            "hurt" => "attack",
            "attack" => "trigger",
            _ => "hurt",
        },
        "stairs" => {
            if el.variant == "left" {
                "right"
            } else {
                "left"
            }
        }
        "drawing" => match el.variant.as_str() {
            "arc" => "star",
            "star" => "crate",
            "crate" => "door",
            _ => "arc",
        },
        "floor" => {
            if el.variant == "platform" {
                "ground"
            } else {
                "platform"
            }
        }
        _ => el.variant.as_str(),
    };
    el.variant = next.to_string();
}

fn rgba(hex: u32, alpha: f32) -> Hsla {
    let mut c: Hsla = gpui_kit::rgb(hex).into();
    c.a = alpha;
    c
}

fn pt(x: f32, y: f32) -> Point<Pixels> {
    Point::new(px(x), px(y))
}

fn paint_rect(
    window: &mut Window,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    bg: Hsla,
    border: Option<(f32, Hsla)>,
) {
    if w <= 0.5 || h <= 0.5 {
        return;
    }
    let b = Bounds::new(pt(x, y), size(px(w), px(h)));
    window.paint_quad(fill(b, bg));
    if let Some((sw, bc)) = border {
        let mut p = PathBuilder::stroke(px(sw));
        p.move_to(pt(x, y));
        p.line_to(pt(x + w, y));
        p.line_to(pt(x + w, y + h));
        p.line_to(pt(x, y + h));
        p.line_to(pt(x, y));
        if let Ok(path) = p.build() {
            window.paint_path(path, bc);
        }
    }
}

fn paint_line(window: &mut Window, x0: f32, y0: f32, x1: f32, y1: f32, sw: f32, color: Hsla) {
    let mut p = PathBuilder::stroke(px(sw));
    p.move_to(pt(x0, y0));
    p.line_to(pt(x1, y1));
    if let Ok(path) = p.build() {
        window.paint_path(path, color);
    }
}

fn paint_dashed_rect(
    window: &mut Window,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    sw: f32,
    color: Hsla,
) {
    let dash = 4.0f32.max(sw * 2.5);
    let gap = 3.0f32.max(sw * 1.8);
    let step = dash + gap;

    let mut cx = x;
    while cx < x + w {
        let x1 = (cx + dash).min(x + w);
        paint_line(window, cx, y, x1, y, sw, color);
        paint_line(window, cx, y + h, x1, y + h, sw, color);
        cx += step;
    }
    let mut cy = y;
    while cy < y + h {
        let y1 = (cy + dash).min(y + h);
        paint_line(window, x, cy, x, y1, sw, color);
        paint_line(window, x + w, cy, x + w, y1, sw, color);
        cy += step;
    }
}

fn paint_circle(window: &mut Window, cx: f32, cy: f32, r: f32, color: Hsla) {
    if r <= 0.5 {
        return;
    }
    let mut p = PathBuilder::fill();
    let segs = 16usize;
    for i in 0..=segs {
        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let q = pt(cx + r * a.cos(), cy + r * a.sin());
        if i == 0 {
            p.move_to(q);
        } else {
            p.line_to(q);
        }
    }
    p.close();
    if let Ok(path) = p.build() {
        window.paint_path(path, color);
    }
}

fn paint_element(window: &mut Window, ox: f32, oy: f32, cw: f32, ch: f32, el: &GameSceneElement, dark: bool) {
    let x = ox + (el.x.clamp(0, 1000) as f32 / 1000.0) * cw;
    let y = oy + (el.y.clamp(0, 1000) as f32 / 1000.0) * ch;
    let w = ((el.w.clamp(10, 1000) as f32 / 1000.0) * cw).max(4.0);
    let h = ((el.h.clamp(10, 1000) as f32 / 1000.0) * ch).max(4.0);

    let slab_bg = if dark { rgba(0x334155, 1.0) } else { rgba(0x94a3b8, 1.0) };
    let slab_edge = if dark { rgba(0x64748b, 1.0) } else { rgba(0x475569, 1.0) };
    let hatch = if dark { rgba(0x1e293b, 0.9) } else { rgba(0x64748b, 0.55) };
    let lip = if dark { rgba(0x22c55e, 1.0) } else { rgba(0x16a34a, 1.0) };

    match el.kind.as_str() {
        "floor" => {
            paint_rect(window, x, y, w, h, slab_bg, Some((1.0, slab_edge)));
            paint_rect(window, x, y, w, (h * 0.24).clamp(2.5, 5.0), lip, None);
            let mut hx = x + 6.0;
            while hx < x + w - 2.0 {
                paint_line(window, hx, y + 4.0, (hx - 5.0).max(x), y + h, 0.8, hatch);
                hx += 12.0;
            }
        }
        "ceiling" => {
            paint_rect(window, x, y, w, h, slab_bg, Some((1.0, slab_edge)));
            paint_rect(window, x, y + h - 2.5, w, 2.5, slab_edge, None);
            let mut hx = x + 8.0;
            while hx < x + w {
                paint_line(window, hx, y, (hx - 8.0).max(x), y + h, 1.0, hatch);
                hx += 22.0;
            }
        }
        "wall" => {
            paint_rect(window, x, y, w, h, slab_bg, Some((1.0, slab_edge)));
            let row_h = 10.0;
            let mut ry = y + row_h;
            let mut odd = false;
            while ry < y + h {
                paint_line(window, x, ry, x + w, ry, 0.8, hatch);
                let mx = if odd { x + w * 0.35 } else { x + w * 0.65 };
                paint_line(window, mx, ry - row_h, mx, ry, 0.8, hatch);
                ry += row_h;
                odd = !odd;
            }
        }
        "stairs" => {
            let steps = 6usize;
            let sw = w / steps as f32;
            let sh = h / steps as f32;
            let ascend_right = el.variant != "left";
            let mut p = PathBuilder::fill();
            if ascend_right {
                p.move_to(pt(x, y + h));
                for i in 0..steps {
                    let sx = x + i as f32 * sw;
                    let sy = y + h - (i + 1) as f32 * sh;
                    p.line_to(pt(sx, sy));
                    p.line_to(pt(sx + sw, sy));
                }
                p.line_to(pt(x + w, y + h));
            } else {
                p.move_to(pt(x, y));
                for i in 0..steps {
                    let sx = x + i as f32 * sw;
                    let sy = y + (i + 1) as f32 * sh;
                    p.line_to(pt(sx + sw, sy - sh));
                    p.line_to(pt(sx + sw, sy));
                }
                p.line_to(pt(x, y + h));
            }
            p.close();
            if let Ok(path) = p.build() {
                window.paint_path(path, if dark { rgba(0x475569, 1.0) } else { rgba(0x94a3b8, 1.0) });
            }
            // Outline tread edges for crisp staircase silhouette.
            let mut o = PathBuilder::stroke(px(1.1));
            if ascend_right {
                o.move_to(pt(x, y + h));
                for i in 0..steps {
                    let sx = x + i as f32 * sw;
                    let sy = y + h - (i + 1) as f32 * sh;
                    o.line_to(pt(sx, sy));
                    o.line_to(pt(sx + sw, sy));
                }
                o.line_to(pt(x + w, y + h));
            } else {
                o.move_to(pt(x, y + h));
                o.line_to(pt(x, y));
                for i in 0..steps {
                    let sx = x + i as f32 * sw;
                    let sy = y + i as f32 * sh;
                    o.line_to(pt(sx + sw, sy));
                    o.line_to(pt(sx + sw, sy + sh));
                }
                o.line_to(pt(x, y + h));
            }
            if let Ok(path) = o.build() {
                window.paint_path(path, if dark { rgba(0x94a3b8, 1.0) } else { rgba(0x334155, 1.0) });
            }
        }
        "map" => {
            let map_bg = if dark { rgba(0x0b1120, 0.92) } else { rgba(0xf8fafc, 0.94) };
            let map_bdr = if dark { rgba(0x475569, 1.0) } else { rgba(0x64748b, 1.0) };
            let room_bg = if dark { rgba(0x1e293b, 1.0) } else { rgba(0xdbeafe, 1.0) };
            paint_rect(window, x, y, w, h, map_bg, Some((1.0, map_bdr)));
            let rw = w * 0.28;
            let rh = h * 0.28;
            let r1x = x + w * 0.12;
            let r1y = y + h * 0.16;
            let r2x = x + w * 0.54;
            let r2y = y + h * 0.16;
            let r3x = x + w * 0.54;
            let r3y = y + h * 0.58;
            paint_line(window, r1x + rw, r1y + rh * 0.5, r2x, r2y + rh * 0.5, 1.4, map_bdr);
            paint_line(window, r2x + rw * 0.5, r2y + rh, r3x + rw * 0.5, r3y, 1.4, map_bdr);
            paint_rect(window, r1x, r1y, rw, rh, room_bg, Some((0.9, map_bdr)));
            paint_rect(window, r2x, r2y, rw, rh, room_bg, Some((0.9, map_bdr)));
            paint_rect(window, r3x, r3y, rw, rh, room_bg, Some((0.9, map_bdr)));
            paint_circle(window, r1x + rw * 0.5, r1y + rh * 0.5, (w * 0.055).max(2.0), rgba(0x38bdf8, 1.0));
            paint_circle(window, r3x + rw * 0.5, r3y + rh * 0.5, (w * 0.055).max(2.0), rgba(0xef4444, 1.0));
        }
        "hitbox" => {
            let (tint, stroke) = match el.variant.as_str() {
                "attack" => (rgba(0xef4444, 0.20), rgba(0xef4444, 0.95)),
                "trigger" => (rgba(0xf59e0b, 0.18), rgba(0xf59e0b, 0.95)),
                _ => (rgba(0x38bdf8, 0.16), rgba(0x38bdf8, 0.95)),
            };
            paint_rect(window, x, y, w, h, tint, None);
            paint_dashed_rect(window, x, y, w, h, 1.1, stroke);
            // Corner ticks
            let tk = 4.0f32.min(w * 0.3).min(h * 0.3);
            paint_line(window, x, y, x + tk, y, 1.6, stroke);
            paint_line(window, x, y, x, y + tk, 1.6, stroke);
            paint_line(window, x + w - tk, y + h, x + w, y + h, 1.6, stroke);
            paint_line(window, x + w, y + h - tk, x + w, y + h, 1.6, stroke);
        }
        "character" => {
            let (head_c, body_c, accent_c) = match el.variant.as_str() {
                "enemy" => (rgba(0xf87171, 1.0), rgba(0xdc2626, 1.0), rgba(0xfef08a, 1.0)),
                "npc" => (rgba(0x4ade80, 1.0), rgba(0x16a34a, 1.0), rgba(0xfde68a, 1.0)),
                "jump" => (rgba(0x60a5fa, 1.0), rgba(0x2563eb, 1.0), rgba(0x38bdf8, 1.0)),
                _ => (rgba(0x38bdf8, 1.0), rgba(0x0284c7, 1.0), rgba(0xe0f2fe, 1.0)),
            };
            let cx = x + w * 0.5;
            let head_r = (w.min(h * 0.45) * 0.32).clamp(3.0, 9.0);
            let head_y = y + head_r + 1.0;
            // Cape / scarf behind hero
            if el.variant == "hero" || el.variant == "jump" {
                let mut cape = PathBuilder::fill();
                cape.move_to(pt(cx - head_r * 0.5, head_y + head_r));
                cape.line_to(pt(cx - w * 0.65, head_y + h * 0.46));
                cape.line_to(pt(cx - head_r * 0.2, head_y + h * 0.34));
                cape.close();
                if let Ok(path) = cape.build() {
                    window.paint_path(path, rgba(0x0ea5e9, 0.85));
                }
            }
            // Torso
            let torso_y = head_y + head_r * 0.9;
            let torso_w = (w * 0.56).max(5.0);
            let torso_h = (h * 0.38).max(6.0);
            paint_rect(window, cx - torso_w * 0.5, torso_y, torso_w, torso_h, body_c, None);
            // Legs
            let leg_y0 = torso_y + torso_h;
            let leg_y1 = y + h;
            let spread = if el.variant == "jump" { w * 0.45 } else { w * 0.28 };
            paint_line(window, cx - torso_w * 0.25, leg_y0, cx - spread, leg_y1, 2.4, head_c);
            paint_line(window, cx + torso_w * 0.25, leg_y0, cx + spread, leg_y1, 2.4, head_c);
            // Arms
            let arm_y = torso_y + torso_h * 0.25;
            paint_line(window, cx - torso_w * 0.45, arm_y, cx - w * 0.58, arm_y + torso_h * 0.55, 2.0, head_c);
            let arm_x1 = if el.variant == "hero" { cx + w * 0.72 } else { cx + w * 0.58 };
            paint_line(window, cx + torso_w * 0.45, arm_y, arm_x1, arm_y + torso_h * 0.15, 2.0, head_c);
            // Head & visor/eyes
            paint_circle(window, cx, head_y, head_r, head_c);
            paint_rect(window, cx + head_r * 0.1, head_y - head_r * 0.32, head_r * 0.72, head_r * 0.38, accent_c, None);
        }
        _ => {
            // "drawing": arc | star | crate | door | polyline
            let stroke = rgba(0xf59e0b, 1.0);
            match el.variant.as_str() {
                "star" => {
                    let cx = x + w * 0.5;
                    let cy = y + h * 0.5;
                    let r_out = (w.min(h) * 0.46).max(4.0);
                    let r_in = r_out * 0.45;
                    let mut p = PathBuilder::fill();
                    for i in 0..10 {
                        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                        let r = if i % 2 == 0 { r_out } else { r_in };
                        let q = pt(cx + r * a.cos(), cy + r * a.sin());
                        if i == 0 {
                            p.move_to(q);
                        } else {
                            p.line_to(q);
                        }
                    }
                    p.close();
                    if let Ok(path) = p.build() {
                        window.paint_path(path, rgba(0xfbbf24, 1.0));
                    }
                }
                "crate" => {
                    paint_rect(window, x, y, w, h, rgba(0xb45309, 0.9), Some((1.2, rgba(0xfcd34d, 0.95))));
                    paint_line(window, x, y, x + w, y + h, 1.0, rgba(0xfcd34d, 0.85));
                    paint_line(window, x + w, y, x, y + h, 1.0, rgba(0xfcd34d, 0.85));
                }
                "door" => {
                    let fill_c = if dark { rgba(0x312e81, 0.95) } else { rgba(0x6366f1, 0.85) };
                    paint_rect(window, x, y + h * 0.2, w, h * 0.8, fill_c, Some((1.2, rgba(0xa5b4fc, 1.0))));
                    paint_circle(window, x + w * 0.5, y + h * 0.24, w * 0.48, fill_c);
                    paint_circle(window, x + w * 0.72, y + h * 0.6, (w * 0.08).max(1.5), rgba(0xfbbf24, 1.0));
                }
                raw if raw.contains(',') => {
                    let mut p = PathBuilder::stroke(px(1.8));
                    let mut started = false;
                    for pair in raw.split_whitespace() {
                        if let Some((px_s, py_s)) = pair.split_once(',')
                            && let (Ok(rx), Ok(ry)) = (px_s.parse::<f32>(), py_s.parse::<f32>())
                        {
                            let q = pt(
                                ox + (rx.clamp(0.0, 1000.0) / 1000.0) * cw,
                                oy + (ry.clamp(0.0, 1000.0) / 1000.0) * ch,
                            );
                            if !started {
                                p.move_to(q);
                                started = true;
                            } else {
                                p.line_to(q);
                            }
                        }
                    }
                    if started && let Ok(path) = p.build() {
                        window.paint_path(path, stroke);
                    }
                }
                _ => {
                    // Curved jump/slash arc with dashed segments and arrowhead
                    let p0 = (x, y + h * 0.85);
                    let pc = (x + w * 0.48, y);
                    let p1 = (x + w, y + h * 0.55);
                    let segs = 8usize;
                    let mut prev = p0;
                    for i in 1..=segs {
                        let t = i as f32 / segs as f32;
                        let mt = 1.0 - t;
                        let q = (
                            mt * mt * p0.0 + 2.0 * mt * t * pc.0 + t * t * p1.0,
                            mt * mt * p0.1 + 2.0 * mt * t * pc.1 + t * t * p1.1,
                        );
                        if i % 2 == 1 {
                            paint_line(window, prev.0, prev.1, q.0, q.1, 1.6, stroke);
                        }
                        prev = q;
                    }
                    paint_line(window, p1.0, p1.1, p1.0 - 6.0, p1.1 - 3.0, 1.5, stroke);
                    paint_line(window, p1.0, p1.1, p1.0 - 2.0, p1.1 - 7.0, 1.5, stroke);
                }
            }
        }
    }
}

pub fn render_game_scene_canvas(
    title: &str,
    elements: &[GameSceneElement],
    scale: f32,
) -> AnyElement {
    let s = scale.clamp(0.25, 3.0);
    let owned: Vec<GameSceneElement> = if elements.is_empty() {
        default_game_scene_for_title(title)
    } else {
        elements.to_vec()
    };
    let dark = is_dark_mode();
    let frame_bg = if dark { rgba(0x0f172a, 1.0) } else { rgba(0xeef3f8, 1.0) };
    let grid_c = if dark { rgba(0x1e293b, 0.85) } else { rgba(0xcbd5e1, 0.85) };
    let frame_bdr = if dark { rgba(0x334155, 1.0) } else { rgba(0x94a3b8, 1.0) };
    let badge_bg = if dark { rgba(0x0f172a, 0.82) } else { rgba(0xffffff, 0.86) };
    let badge_fg = if dark { rgba(0xe2e8f0, 1.0) } else { rgba(0x0f172a, 1.0) };

    let label_text = if title.trim().is_empty() {
        "Game Scene".to_string()
    } else {
        title.trim().to_string()
    };
    let prop_chips: Vec<String> = owned
        .iter()
        .filter(|el| !el.data_prop.trim().is_empty())
        .map(|el| {
            if el.label.trim().is_empty() {
                el.data_prop.trim().to_string()
            } else {
                format!("{}: {}", el.data_prop.trim(), el.label.trim())
            }
        })
        .collect();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(3.0 * s))
        .child(
            div()
                .relative()
                .w_full()
                .h(px((GAME_SCENE_H * s).max(40.0)))
                .rounded(px(4.0))
                .overflow_hidden()
                .border_1()
                .border_color(frame_bdr)
                .bg(frame_bg)
                .child(
                    canvas(
                        move |_bounds, _window, _cx| (),
                        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx| {
                            let ox = f32::from(bounds.origin.x);
                            let oy = f32::from(bounds.origin.y);
                            let cw = f32::from(bounds.size.width).max(1.0);
                            let ch = f32::from(bounds.size.height).max(1.0);

                            let step = (20.0 * s).max(8.0);
                            let mut gx = ox + step;
                            while gx < ox + cw {
                                paint_line(window, gx, oy, gx, oy + ch, 0.6, grid_c);
                                gx += step;
                            }
                            let mut gy = oy + step;
                            while gy < oy + ch {
                                paint_line(window, ox, gy, ox + cw, gy, 0.6, grid_c);
                                gy += step;
                            }

                            for el in &owned {
                                paint_element(window, ox, oy, cw, ch, el, dark);
                            }
                        },
                    )
                    .size_full(),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(5.0 * s))
                        .top(px((18.0 * s).max(4.0)))
                        .px(px(4.0 * s))
                        .py(px(1.5 * s))
                        .rounded(px(3.0))
                        .bg(badge_bg)
                        .border_1()
                        .border_color(frame_bdr)
                        .text_size(px((8.5 * s).clamp(4.0, 18.0)))
                        .text_color(badge_fg)
                        .child(label_text),
                ),
        )
        .when(!prop_chips.is_empty(), |d| {
            d.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(3.0 * s))
                    .children(prop_chips.into_iter().map(|txt| {
                        div()
                            .px(px(4.0 * s))
                            .py(px(1.0 * s))
                            .rounded(px(3.0))
                            .bg(hsla(0.55, 0.65, 0.45, 0.16))
                            .border_1()
                            .border_color(hsla(0.55, 0.65, 0.45, 0.4))
                            .text_size(px((8.5 * s).clamp(4.0, 16.0)))
                            .text_color(badge_fg)
                            .child(txt)
                    })),
            )
        })
        .into_any_element()
}
