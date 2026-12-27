use crate::events::{Collection, GwtCard, TableCell, WireNode};
use crate::export::{
    ExportCard, ExportFlow, ExportGwt, ExportLane, ExportModel, ExportWfl, build_zip, clean_text,
    esc_xml, palette_for, table_cell_str,
};
use std::collections::HashMap;
use std::fmt::Write as _;

const EMU_PER_PX: f64 = 9525.0;
const MAX_SLIDE_EMU: f64 = 45_720_000.0; // ~50 in max canvas limit in Google Slides

#[derive(Clone, Copy)]
struct PptxCtx {
    scale: f64,
}

impl PptxCtx {
    fn emu(self, px: f64) -> i64 {
        (px * EMU_PER_PX * self.scale).round().max(0.0) as i64
    }

    fn pt(self, pt_x100: i32) -> i32 {
        ((pt_x100 as f64 * self.scale).round() as i32).max(150)
    }

    fn stroke_emu(self, px_stroke: f64) -> i64 {
        ((px_stroke * EMU_PER_PX * self.scale).round() as i64).max(6350)
    }
}

fn srgb(hex: &str) -> String {
    let h = hex.trim().trim_start_matches('#');
    if h.len() >= 6 && h.is_ascii() {
        h[..6].to_ascii_uppercase()
    } else {
        "FFFFFF".to_string()
    }
}

fn data_class_colors(data_class: &str, default_fill: &str, default_stroke: &str) -> (&'static str, &'static str) {
    if data_class.contains("com-data") {
        ("DCEEFF", "2563EB")
    } else if data_class.contains("rmo-data") {
        ("DCFCE7", "16A34A")
    } else {
        (
            match default_fill {
                "FFFFFF" | "#ffffff" | "#FFFFFF" => "FFFFFF",
                "F8FAFC" | "#f8fafc" | "#F8FAFC" => "F8FAFC",
                "E2E8F0" | "#e2e8f0" | "#E2E8F0" => "E2E8F0",
                _ => "FFFFFF",
            },
            match default_stroke {
                "475569" | "#475569" => "475569",
                "94A3B8" | "#94a3b8" => "94A3B8",
                "CBD5E1" | "#cbd5e1" => "CBD5E1",
                _ => "94A3B8",
            },
        )
    }
}

fn table_cell_class(cell: &TableCell) -> &str {
    match cell {
        TableCell::CellWrapper { data_class, content, .. } => {
            if !data_class.is_empty() {
                data_class.as_str()
            } else {
                table_cell_class(content)
            }
        }
        TableCell::RichText { data_class, .. } => data_class.as_str(),
        TableCell::Node(n) => match n.as_ref() {
            WireNode::Label { data_class, .. }
            | WireNode::Span { data_class, .. }
            | WireNode::Text { data_class, .. }
            | WireNode::Date { data_class, .. }
            | WireNode::Dropdown { data_class, .. }
            | WireNode::Radio { data_class, .. }
            | WireNode::Button { data_class, .. }
            | WireNode::Group { data_class, .. } => data_class.as_str(),
            _ => "",
        },
        TableCell::Text(_) => "",
    }
}

/// Estimates `(min_width_px, height_px)` for a `Collection` grid rendered as aligned rectangles.
pub(crate) fn collection_box_size(col: &Collection) -> (i32, i32) {
    let cols = col.headers.len().max(
        col.rows.iter().map(|r| r.len()).max().unwrap_or(0),
    ).max(1);
    let cap_h = if clean_text(&col.caption).is_empty() { 0 } else { 18 };
    let hdr_h = if col.headers.iter().any(|h| !clean_text(h).is_empty()) {
        20
    } else {
        0
    };
    let rows_h = (col.rows.len() as i32) * 20;
    let max_row_w = col
        .rows
        .iter()
        .map(|r| r.iter().map(|c| c.value_str().chars().count()).sum::<usize>())
        .max()
        .unwrap_or(0);
    let hdr_chars: usize = col.headers.iter().map(|h| h.chars().count()).sum();
    let w = ((cols as i32 * 56)
        .max((hdr_chars.max(max_row_w) as f32 * 7.2) as i32 + cols as i32 * 14 + 24))
    .clamp(170, 420);
    (w, cap_h + hdr_h + rows_h + 6)
}

/// Estimates `(min_width_px, height_px)` for recursive `WireNode` vector shapes.
pub(crate) fn wire_node_box_size(node: &WireNode) -> (i32, i32) {
    match node {
        WireNode::Heading { text } => {
            let w = (clean_text(text).chars().count() as f32 * 8.0 + 20.0) as i32;
            (w.clamp(120, 400), 22)
        }
        WireNode::Label { caption, text, .. } => {
            let len = clean_text(caption).chars().count() + clean_text(text).chars().count() + 2;
            (((len as f32 * 7.2 + 20.0) as i32).clamp(110, 380), 20)
        }
        WireNode::Span { text, .. } => {
            let len = clean_text(text).chars().count();
            (((len as f32 * 7.2 + 18.0) as i32).clamp(90, 360), 20)
        }
        WireNode::Radio { label, value, .. } => {
            let txt = label
                .as_deref()
                .map(table_cell_str)
                .filter(|s| !s.is_empty())
                .or_else(|| value.as_deref().map(clean_text))
                .unwrap_or_default();
            (((txt.chars().count() as f32 * 7.2 + 36.0) as i32).clamp(110, 360), 20)
        }
        WireNode::Text { caption, value, data_prop, .. }
        | WireNode::Date { caption, value, data_prop, .. } => {
            let lbl = if !caption.trim().is_empty() { caption } else { data_prop };
            let chars = clean_text(lbl).chars().count() + clean_text(value).chars().count() + 3;
            (((chars as f32 * 7.4 + 28.0) as i32).clamp(130, 380), 26)
        }
        WireNode::Dropdown { caption, selected, data_prop, .. } => {
            let lbl = if !caption.trim().is_empty() { caption } else { data_prop };
            let chars = clean_text(lbl).chars().count() + clean_text(selected).chars().count() + 5;
            (((chars as f32 * 7.4 + 32.0) as i32).clamp(130, 380), 26)
        }
        WireNode::Button { text, .. } => {
            let w = (clean_text(text).chars().count() as f32 * 7.8 + 26.0) as i32;
            (w.clamp(72, 240), 24)
        }
        WireNode::GameScene { .. } => (264, 168),
        WireNode::Table { headers, rows } => {
            let cols = headers
                .len()
                .max(rows.iter().map(|r| r.len()).max().unwrap_or(0))
                .max(1);
            let hdr_h = if headers.is_empty() { 0 } else { 20 };
            let row_h = (rows.len() as i32) * 20;
            let hdr_chars: usize = headers.iter().map(|h| table_cell_str(h).chars().count()).sum();
            let row_chars = rows
                .iter()
                .map(|r| r.iter().map(|c| table_cell_str(c).chars().count()).sum::<usize>())
                .max()
                .unwrap_or(0);
            let w = ((cols as i32 * 56)
                .max((hdr_chars.max(row_chars) as f32 * 7.2) as i32 + cols as i32 * 14 + 16))
            .clamp(160, 420);
            (w, hdr_h + row_h + 6)
        }
        WireNode::Col { children } => {
            let mut max_w = 120i32;
            let mut total_h = 0i32;
            for (i, ch) in children.iter().enumerate() {
                let (cw, ch_h) = wire_node_box_size(ch);
                max_w = max_w.max(cw);
                total_h += ch_h;
                if i + 1 < children.len() {
                    total_h += 4;
                }
            }
            (max_w, total_h)
        }
        WireNode::Row { children, .. } => {
            let mut sum_w = 0i32;
            let mut max_h = 22i32;
            for (i, ch) in children.iter().enumerate() {
                let (cw, ch_h) = wire_node_box_size(ch);
                sum_w += cw;
                if i + 1 < children.len() {
                    sum_w += 6;
                }
                max_h = max_h.max(ch_h);
            }
            (sum_w.clamp(120, 420), max_h)
        }
        WireNode::Area { legend, children } | WireNode::Group { legend, children, .. } => {
            let hdr = if legend.trim().is_empty() { 6 } else { 20 };
            let mut max_w = 140i32;
            let mut total_h = hdr;
            for (i, ch) in children.iter().enumerate() {
                let (cw, ch_h) = wire_node_box_size(ch);
                max_w = max_w.max(cw + 12);
                total_h += ch_h;
                if i + 1 < children.len() {
                    total_h += 4;
                }
            }
            (max_w.clamp(150, 420), total_h + 6)
        }
    }
}

struct SlideBuilder {
    ctx: PptxCtx,
    next_id: u32,
    out: String,
}

impl SlideBuilder {
    fn new(ctx: PptxCtx) -> Self {
        Self {
            ctx,
            next_id: 2,
            out: String::with_capacity(64 * 1024),
        }
    }

    fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn write_xfrm(&mut self, x: f64, y: f64, w: f64, h: f64, flip_h: bool, flip_v: bool) {
        let fh = if flip_h { " flipH=\"1\"" } else { "" };
        let fv = if flip_v { " flipV=\"1\"" } else { "" };
        let _ = write!(
            self.out,
            "<a:xfrm{fh}{fv}><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>",
            self.ctx.emu(x),
            self.ctx.emu(y),
            self.ctx.emu(w),
            self.ctx.emu(h)
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn push_rect_shape(
        &mut self,
        prst: &str,
        name: &str,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        fill_hex: Option<&str>,
        stroke_hex: Option<&str>,
        stroke_px: f64,
        paragraphs: &[(&str, bool, &str, i32, &str)], // (text, bold, color_hex, pt_x100, algn)
        v_anchor: &str,
        pad_px: (f64, f64),
    ) {
        let id = self.alloc_id();
        let _ = write!(
            self.out,
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>",
            esc_xml(name)
        );
        self.write_xfrm(x, y, w.max(2.0), h.max(2.0), false, false);
        let _ = write!(self.out, "<a:prstGeom prst=\"{prst}\">");
        if prst == "roundRect" {
            self.out.push_str("<a:avLst><a:gd name=\"adj\" fmla=\"val 6000\"/></a:avLst>");
        } else {
            self.out.push_str("<a:avLst/>");
        }
        self.out.push_str("</a:prstGeom>");
        match fill_hex {
            Some(hex) => {
                let _ = write!(self.out, "<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", srgb(hex));
            }
            None => self.out.push_str("<a:noFill/>"),
        }
        match stroke_hex {
            Some(hex) if stroke_px > 0.0 => {
                let _ = write!(
                    self.out,
                    "<a:ln w=\"{}\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:ln>",
                    self.ctx.stroke_emu(stroke_px),
                    srgb(hex)
                );
            }
            _ => self.out.push_str("<a:ln><a:noFill/></a:ln>"),
        }
        self.out.push_str("</p:spPr>");

        let h_ins = self.ctx.emu(pad_px.0);
        let v_ins = self.ctx.emu(pad_px.1);
        let _ = write!(
            self.out,
            "<p:txBody><a:bodyPr wrap=\"square\" lIns=\"{h_ins}\" tIns=\"{v_ins}\" rIns=\"{h_ins}\" bIns=\"{v_ins}\" anchor=\"{v_anchor}\"><a:noAutofit/></a:bodyPr><a:lstStyle/>"
        );
        if paragraphs.is_empty() {
            self.out.push_str("<a:p><a:endParaRPr lang=\"en-US\"/></a:p>");
        } else {
            for (txt, bold, color_hex, sz, algn) in paragraphs {
                let b_attr = if *bold { " b=\"1\"" } else { "" };
                let sz_scaled = self.ctx.pt(*sz);
                let c_hex = srgb(color_hex);
                let _ = write!(
                    self.out,
                    "<a:p><a:pPr algn=\"{algn}\"/><a:r><a:rPr lang=\"en-US\" sz=\"{sz_scaled}\"{b_attr}><a:solidFill><a:srgbClr val=\"{c_hex}\"/></a:solidFill><a:latin typeface=\"Arial\"/><a:cs typeface=\"Arial\"/></a:rPr><a:t>{}</a:t></a:r></a:p>",
                    esc_xml(txt)
                );
            }
        }
        self.out.push_str("</p:txBody></p:sp>");
    }

    #[allow(clippy::too_many_arguments)]
    fn push_connector(
        &mut self,
        name: &str,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        stroke_hex: &str,
        stroke_px: f64,
        arrow_end: bool,
    ) {
        let id = self.alloc_id();
        let x = x1.min(x2);
        let y = y1.min(y2);
        let cx = (x2 - x1).abs();
        let cy = (y2 - y1).abs();
        let flip_h = x2 < x1;
        let flip_v = y2 < y1;
        let tail = if arrow_end {
            "<a:tailEnd type=\"triangle\" w=\"med\" len=\"med\"/>"
        } else {
            ""
        };
        let _ = write!(
            self.out,
            "<p:cxnSp><p:nvCxnSpPr><p:cNvPr id=\"{id}\" name=\"{}\"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr>",
            esc_xml(name)
        );
        self.write_xfrm(x, y, cx, cy, flip_h, flip_v);
        let _ = write!(
            self.out,
            "<a:prstGeom prst=\"straightConnector1\"><a:avLst/></a:prstGeom><a:ln w=\"{}\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>{tail}</a:ln></p:spPr></p:cxnSp>",
            self.ctx.stroke_emu(stroke_px),
            srgb(stroke_hex)
        );
    }

    fn begin_group(&mut self, name: &str, x: f64, y: f64, w: f64, h: f64) {
        let id = self.alloc_id();
        let ex = self.ctx.emu(x);
        let ey = self.ctx.emu(y);
        let ew = self.ctx.emu(w.max(2.0));
        let eh = self.ctx.emu(h.max(2.0));
        let _ = write!(
            self.out,
            "<p:grpSp><p:nvGrpSpPr><p:cNvPr id=\"{id}\" name=\"{}\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"{ex}\" y=\"{ey}\"/><a:ext cx=\"{ew}\" cy=\"{eh}\"/><a:chOff x=\"{ex}\" y=\"{ey}\"/><a:chExt cx=\"{ew}\" cy=\"{eh}\"/></a:xfrm></p:grpSpPr>",
            esc_xml(name)
        );
    }

    fn end_group(&mut self) {
        self.out.push_str("</p:grpSp>");
    }

    fn push_gear(&mut self, cx_px: f64, cy_px: f64) {
        let size = 44.0;
        let gx = cx_px - size / 2.0;
        let gy = cy_px - size / 2.0;
        let gear_id = self.alloc_id();
        const VERTS: [(u32, u32); 32] = [
            (39100, 20510), (44740, 20710), (44740, 27290), (39100, 27490),
            (37140, 32210), (40990, 36340), (36340, 40990), (32210, 37140),
            (27490, 39100), (27290, 44740), (20710, 44740), (20510, 39100),
            (15790, 37140), (11660, 40990), (7010, 36340), (10860, 32210),
            (8900, 27490), (3260, 27290), (3260, 20710), (8900, 20510),
            (10860, 15790), (7010, 11660), (11660, 7010), (15790, 10860),
            (20510, 8900), (20710, 3260), (27290, 3260), (27490, 8900),
            (32210, 10860), (36340, 7010), (40990, 11660), (37140, 15790),
        ];
        let _ = write!(
            self.out,
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{gear_id}\" name=\"PRO Gear\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>"
        );
        self.write_xfrm(gx, gy, size, size, false, false);
        self.out.push_str("<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l=\"0\" t=\"0\" r=\"r\" b=\"b\"/><a:pathLst><a:path w=\"48000\" h=\"48000\">");
        let _ = write!(
            self.out,
            "<a:moveTo><a:pt x=\"{}\" y=\"{}\"/></a:moveTo>",
            VERTS[0].0, VERTS[0].1
        );
        for &(px, py) in &VERTS[1..] {
            let _ = write!(self.out, "<a:lnTo><a:pt x=\"{px}\" y=\"{py}\"/></a:lnTo>");
        }
        self.out.push_str("<a:close/></a:path></a:pathLst></a:custGeom><a:solidFill><a:srgbClr val=\"334155\"/></a:solidFill><a:ln w=\"6350\"><a:solidFill><a:srgbClr val=\"1E293B\"/></a:solidFill></a:ln></p:spPr></p:sp>");

        // White hollow center axle (avoids evenodd fill incompatibilities across Google Slides/Drawings)
        let hole = 13.0;
        self.push_rect_shape(
            "ellipse",
            "PRO Gear Hub",
            cx_px - hole / 2.0,
            cy_px - hole / 2.0,
            hole,
            hole,
            Some("FFFFFF"),
            Some("334155"),
            1.0,
            &[],
            "ctr",
            (0.0, 0.0),
        );
        // Subtle vertical half-gear split seam
        self.push_connector("PRO Seam", cx_px, gy + 2.0, cx_px, gy + size - 2.0, "FFFFFF", 1.0, false);
    }

    /// Renders a table as aligned rectangle `<p:sp>` cells (zero `<a:tbl>`, preserving Google Drawings copy/paste).
    #[allow(clippy::too_many_arguments)]
    fn push_table_grid(
        &mut self,
        label_prefix: &str,
        x: f64,
        y: f64,
        w: f64,
        headers: &[(&str, &str)], // (text, data_class)
        rows: &[Vec<(String, String)>], // (text, data_class)
        hdr_fill: &str,
        stroke: &str,
    ) -> f64 {
        let cols = headers
            .len()
            .max(rows.iter().map(|r| r.len()).max().unwrap_or(0))
            .max(1);
        let col_w = w / (cols as f64);
        let mut cy = y;
        if !headers.is_empty() {
            for (ci, (htxt, _)) in headers.iter().enumerate() {
                self.push_rect_shape(
                    "rect",
                    &format!("{label_prefix} hdr {ci}"),
                    x + (ci as f64) * col_w,
                    cy,
                    col_w,
                    20.0,
                    Some(hdr_fill),
                    Some(stroke),
                    0.75,
                    &[(htxt, true, "111827", 900, "l")],
                    "ctr",
                    (4.0, 1.0),
                );
            }
            cy += 20.0;
        }
        for (ri, row) in rows.iter().enumerate() {
            for ci in 0..cols {
                let (txt, dc) = row
                    .get(ci)
                    .map(|(t, d)| (t.as_str(), d.as_str()))
                    .unwrap_or(("", ""));
                let (cfill, cstroke) = data_class_colors(dc, "FFFFFF", stroke);
                self.push_rect_shape(
                    "rect",
                    &format!("{label_prefix} r{ri}c{ci}"),
                    x + (ci as f64) * col_w,
                    cy,
                    col_w,
                    20.0,
                    Some(cfill),
                    Some(cstroke),
                    0.75,
                    &[(txt, false, "1F2937", 900, "l")],
                    "ctr",
                    (4.0, 1.0),
                );
            }
            cy += 20.0;
        }
        cy
    }

    fn push_wire_node(&mut self, node: &WireNode, x: f64, y: f64, w: f64, card_title: &str) -> f64 {
        match node {
            WireNode::Heading { text } => {
                let t = clean_text(text);
                if t.is_empty() {
                    return y;
                }
                self.push_rect_shape(
                    "rect",
                    &format!("{card_title} Heading"),
                    x,
                    y,
                    w,
                    22.0,
                    None,
                    None,
                    0.0,
                    &[(&t, true, "0F172A", 1050, "l")],
                    "ctr",
                    (2.0, 1.0),
                );
                y + 22.0
            }
            WireNode::Label { caption, text, data_class, .. } => {
                let c = clean_text(caption);
                let t = clean_text(text);
                let line = match (c.is_empty(), t.is_empty()) {
                    (false, false) => format!("{c}: {t}"),
                    (false, true) => c,
                    (true, false) => t,
                    (true, true) => String::new(),
                };
                if line.is_empty() {
                    return y;
                }
                let has_cls = data_class.contains("com-data") || data_class.contains("rmo-data");
                let (fill, stroke) = data_class_colors(data_class, "FFFFFF", "CBD5E1");
                self.push_rect_shape(
                    if has_cls { "roundRect" } else { "rect" },
                    &format!("{card_title} Label"),
                    x,
                    y,
                    w,
                    20.0,
                    if has_cls { Some(fill) } else { None },
                    if has_cls { Some(stroke) } else { None },
                    0.75,
                    &[(&line, false, "1E293B", 950, "l")],
                    "ctr",
                    (4.0, 1.0),
                );
                y + 20.0
            }
            WireNode::Span { text, data_class, .. } => {
                let t = clean_text(text);
                if t.is_empty() {
                    return y;
                }
                let has_cls = data_class.contains("com-data") || data_class.contains("rmo-data");
                let (fill, stroke) = data_class_colors(data_class, "FFFFFF", "CBD5E1");
                self.push_rect_shape(
                    if has_cls { "roundRect" } else { "rect" },
                    &format!("{card_title} Span"),
                    x,
                    y,
                    w,
                    20.0,
                    if has_cls { Some(fill) } else { None },
                    if has_cls { Some(stroke) } else { None },
                    0.75,
                    &[(&t, false, "1E293B", 950, "l")],
                    "ctr",
                    (4.0, 1.0),
                );
                y + 20.0
            }
            WireNode::Radio { label, value, checked, data_class, .. } => {
                let mark = if *checked { "[x]" } else { "[ ]" };
                let txt = label
                    .as_deref()
                    .map(table_cell_str)
                    .filter(|s| !s.is_empty())
                    .or_else(|| value.as_deref().map(clean_text))
                    .unwrap_or_default();
                let full = if txt.is_empty() {
                    mark.to_string()
                } else {
                    format!("{mark} {txt}")
                };
                let has_cls = data_class.contains("com-data") || data_class.contains("rmo-data");
                let (fill, stroke) = data_class_colors(data_class, "FFFFFF", "CBD5E1");
                self.push_rect_shape(
                    "roundRect",
                    &format!("{card_title} Radio"),
                    x,
                    y,
                    w,
                    20.0,
                    if has_cls { Some(fill) } else { None },
                    if has_cls { Some(stroke) } else { None },
                    0.75,
                    &[(&full, false, "1E293B", 950, "l")],
                    "ctr",
                    (4.0, 1.0),
                );
                y + 20.0
            }
            WireNode::Text { caption, value, data_prop, data_class, .. }
            | WireNode::Date { caption, value, data_prop, data_class, .. } => {
                let lbl = clean_text(if !caption.trim().is_empty() {
                    caption
                } else if !data_prop.trim().is_empty() {
                    data_prop
                } else {
                    "input"
                });
                let val = clean_text(value);
                let txt = if val.is_empty() {
                    lbl
                } else {
                    format!("{lbl}: {val}")
                };
                let (fill, stroke) = data_class_colors(data_class, "FFFFFF", "94A3B8");
                self.push_rect_shape(
                    "roundRect",
                    &format!("{card_title} Input"),
                    x,
                    y,
                    w,
                    24.0,
                    Some(fill),
                    Some(stroke),
                    1.0,
                    &[(&txt, false, "0F172A", 950, "l")],
                    "ctr",
                    (6.0, 2.0),
                );
                y + 26.0
            }
            WireNode::Dropdown { caption, selected, data_prop, data_class, .. } => {
                let lbl = clean_text(if !caption.trim().is_empty() {
                    caption
                } else if !data_prop.trim().is_empty() {
                    data_prop
                } else {
                    "select"
                });
                let sel = clean_text(selected);
                let txt = if sel.is_empty() {
                    format!("{lbl} v")
                } else {
                    format!("{lbl}: {sel} v")
                };
                let (fill, stroke) = data_class_colors(data_class, "FFFFFF", "94A3B8");
                self.push_rect_shape(
                    "roundRect",
                    &format!("{card_title} Select"),
                    x,
                    y,
                    w,
                    24.0,
                    Some(fill),
                    Some(stroke),
                    1.0,
                    &[(&txt, false, "0F172A", 950, "l")],
                    "ctr",
                    (6.0, 2.0),
                );
                y + 26.0
            }
            WireNode::Button { text, data_class, .. } => {
                let lbl = clean_text(text);
                if lbl.is_empty() {
                    return y;
                }
                let (fill, stroke) = data_class_colors(data_class, "E2E8F0", "475569");
                let bw = ((lbl.chars().count() as f64 * 8.0 + 24.0).clamp(64.0, w)).min(w);
                self.push_rect_shape(
                    "roundRect",
                    &format!("{card_title} Button"),
                    x,
                    y,
                    bw,
                    22.0,
                    Some(fill),
                    Some(stroke),
                    1.0,
                    &[(&lbl, true, "0F172A", 950, "ctr")],
                    "ctr",
                    (4.0, 1.0),
                );
                y + 24.0
            }
            WireNode::GameScene { title, elements } => {
                let lbl = if title.trim().is_empty() {
                    format!("Game Scene ({} items)", elements.len())
                } else {
                    format!("Game Scene: {}", clean_text(title))
                };
                self.push_rect_shape(
                    "rect",
                    &format!("{card_title} GameScene"),
                    x,
                    y,
                    w,
                    156.0,
                    Some("111827"),
                    Some("38BDF8"),
                    1.2,
                    &[(&lbl, true, "F8FAFC", 950, "ctr")],
                    "ctr",
                    (6.0, 4.0),
                );
                y + 162.0
            }
            WireNode::Table { headers, rows } => {
                let hdr_strs: Vec<String> = headers.iter().map(table_cell_str).collect();
                let hdr_pairs: Vec<(&str, &str)> = hdr_strs.iter().map(|s| (s.as_str(), "")).collect();
                let body_rows: Vec<Vec<(String, String)>> = rows
                    .iter()
                    .map(|r| {
                        r.iter()
                            .map(|c| (table_cell_str(c), table_cell_class(c).to_string()))
                            .collect()
                    })
                    .collect();
                self.push_table_grid(
                    &format!("{card_title} WireTable"),
                    x,
                    y,
                    w,
                    &hdr_pairs,
                    &body_rows,
                    "E2E8F0",
                    "94A3B8",
                ) + 4.0
            }
            WireNode::Col { children } => {
                let mut cy = y;
                for (i, ch) in children.iter().enumerate() {
                    cy = self.push_wire_node(ch, x, cy, w, card_title);
                    if i + 1 < children.len() {
                        cy += 2.0;
                    }
                }
                cy
            }
            WireNode::Row { children, .. } => {
                if children.is_empty() {
                    return y;
                }
                let n = children.len() as f64;
                let gap = 4.0;
                let cw = ((w - gap * (n - 1.0)) / n).max(36.0);
                let mut max_y = y;
                for (i, ch) in children.iter().enumerate() {
                    let ny = self.push_wire_node(ch, x + (i as f64) * (cw + gap), y, cw, card_title);
                    if ny > max_y {
                        max_y = ny;
                    }
                }
                max_y
            }
            WireNode::Area { legend, children } | WireNode::Group { legend, children, .. } => {
                let (_, est_h) = wire_node_box_size(node);
                let box_h = est_h.max(28) as f64;
                self.push_rect_shape(
                    "roundRect",
                    &format!("{card_title} Area"),
                    x,
                    y,
                    w,
                    box_h,
                    Some("F8FAFC"),
                    Some("CBD5E1"),
                    1.0,
                    &[],
                    "t",
                    (0.0, 0.0),
                );
                let mut cy = y + 4.0;
                let leg = clean_text(legend);
                if !leg.is_empty() {
                    self.push_rect_shape(
                        "rect",
                        &format!("{card_title} Legend"),
                        x + 6.0,
                        cy,
                        w - 12.0,
                        16.0,
                        None,
                        None,
                        0.0,
                        &[(&leg, true, "475569", 900, "l")],
                        "ctr",
                        (2.0, 0.0),
                    );
                    cy += 16.0;
                }
                for ch in children {
                    cy = self.push_wire_node(ch, x + 6.0, cy, (w - 12.0).max(40.0), card_title);
                }
                y + box_h.max(cy - y + 4.0)
            }
        }
    }

    fn push_standard_card(&mut self, c: &ExportCard) {
        let cx = c.x as f64;
        let cy = c.y as f64;
        let cw = c.w as f64;
        let ch = c.h as f64;
        self.begin_group(&format!("Card: {}", c.title), cx, cy, cw, ch);

        let fill = srgb(c.colors.fill);
        let hdr_fill = srgb(c.colors.hdr_fill);
        let stroke = srgb(c.colors.stroke);

        // Outer frame
        self.push_rect_shape(
            "roundRect",
            &format!("{} bg", c.title),
            cx,
            cy,
            cw,
            ch,
            Some(&fill),
            Some(&stroke),
            1.5,
            &[],
            "t",
            (0.0, 0.0),
        );

        let hh = if c.has_body { c.hdr_h as f64 } else { ch };
        let hdr_color = if c.has_body { &hdr_fill } else { &fill };
        self.push_rect_shape(
            "roundRect",
            &format!("{} header", c.title),
            cx,
            cy,
            cw,
            hh,
            Some(hdr_color),
            Some(&stroke),
            1.5,
            &[(&c.title, true, "111827", 1100, "l")],
            "ctr",
            (8.0, 2.0),
        );

        let mut cur_y = cy + hh + 6.0;
        let inner_w = (cw - 16.0).max(40.0);

        if c.kind == "scr" {
            if let Some(wire) = &c.wire {
                cur_y = self.push_wire_node(wire, cx + 8.0, cur_y, inner_w, &c.title);
            }
        } else if !c.props.is_empty() {
            let prop_lines: Vec<String> = c
                .props
                .iter()
                .filter_map(|p| {
                    let k = clean_text(&p.name);
                    let v = clean_text(&p.value);
                    if k.is_empty() && v.is_empty() {
                        None
                    } else if v.is_empty() {
                        Some(k)
                    } else {
                        Some(format!("{k}: {v}"))
                    }
                })
                .collect();
            if !prop_lines.is_empty() {
                let ph = (prop_lines.len() as f64) * 16.0 + 4.0;
                let paras: Vec<(&str, bool, &str, i32, &str)> = prop_lines
                    .iter()
                    .map(|l| (l.as_str(), false, "1F2937", 950, "l"))
                    .collect();
                self.push_rect_shape(
                    "rect",
                    &format!("{} props", c.title),
                    cx + 6.0,
                    cur_y,
                    cw - 12.0,
                    ph,
                    None,
                    None,
                    0.0,
                    &paras,
                    "t",
                    (4.0, 1.0),
                );
                cur_y += ph + 2.0;
            }
        }

        // Multi-row collections rendered as aligned <p:sp> cell rectangles (zero <a:tbl>)
        for (ci, col) in c.collections.iter().enumerate() {
            let cap = clean_text(&col.caption);
            if !cap.is_empty() {
                self.push_rect_shape(
                    "rect",
                    &format!("{} col {ci} cap", c.title),
                    cx + 8.0,
                    cur_y,
                    inner_w,
                    16.0,
                    None,
                    None,
                    0.0,
                    &[(&cap, true, "1F2937", 900, "l")],
                    "ctr",
                    (2.0, 0.0),
                );
                cur_y += 16.0;
            }
            let hdr_strs: Vec<String> = col.headers.iter().map(|h| clean_text(h)).collect();
            let hdr_pairs: Vec<(&str, &str)> = if hdr_strs.iter().any(|h| !h.is_empty()) {
                hdr_strs.iter().map(|s| (s.as_str(), "")).collect()
            } else {
                Vec::new()
            };
            let body_rows: Vec<Vec<(String, String)>> = col
                .rows
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|cell| (clean_text(cell.value_str()), String::new()))
                        .collect()
                })
                .collect();
            cur_y = self.push_table_grid(
                &format!("{} col {ci}", c.title),
                cx + 8.0,
                cur_y,
                inner_w,
                &hdr_pairs,
                &body_rows,
                &hdr_fill,
                &stroke,
            ) + 4.0;
        }

        // Fallback if card had body_lines without structured fields
        if c.wire.is_none() && c.props.is_empty() && c.collections.is_empty() && !c.body_lines.is_empty() {
            let paras: Vec<(&str, bool, &str, i32, &str)> = c
                .body_lines
                .iter()
                .map(|l| (l.as_str(), false, "1F2937", 950, "l"))
                .collect();
            let bh = (ch - hh - 8.0).max(20.0);
            self.push_rect_shape(
                "rect",
                &format!("{} lines", c.title),
                cx + 6.0,
                cur_y,
                cw - 12.0,
                bh,
                None,
                None,
                0.0,
                &paras,
                "t",
                (4.0, 1.0),
            );
        }

        self.end_group();
    }

    fn push_pro_card(&mut self, c: &ExportCard) {
        let cx = c.x as f64;
        let cy = c.y as f64;
        let cw = c.w as f64;
        if !c.has_body {
            let gh = (c.h as f64).max(72.0);
            self.begin_group(&format!("PRO: {}", c.title), cx, cy, cw, gh);
            self.push_rect_shape(
                "rect",
                &format!("{} title", c.title),
                cx,
                cy,
                cw,
                22.0,
                None,
                None,
                0.0,
                &[(&c.title, true, "111827", 1050, "ctr")],
                "ctr",
                (2.0, 0.0),
            );
            self.push_gear(cx + cw / 2.0, cy + gh - 24.0);
            self.end_group();
            return;
        }

        let card_h = c.h as f64;
        let total_h = card_h + 52.0;
        self.begin_group(&format!("PRO: {}", c.title), cx, cy, cw, total_h);
        // Inner white card
        let mut card_copy = ExportCard {
            id: c.id.clone(),
            kind: "pro".into(),
            slc: c.slc,
            band: c.band.clone(),
            lane: c.lane.clone(),
            title: c.title.clone(),
            props: c.props.clone(),
            collections: c.collections.clone(),
            wire: c.wire.clone(),
            body_lines: c.body_lines.clone(),
            x: c.x,
            y: c.y,
            w: c.w,
            h: c.h,
            hdr_h: c.hdr_h,
            has_body: c.has_body,
            colors: c.colors,
        };
        card_copy.colors.fill = "#ffffff";
        card_copy.colors.hdr_fill = "#f8fafc";
        card_copy.colors.stroke = "#525252";
        self.push_standard_card(&card_copy);
        self.push_gear(cx + cw / 2.0, cy + card_h + 28.0);
        self.end_group();
    }

    fn push_gwt(&mut self, g: &ExportGwt) {
        let gx = g.x as f64;
        let gy = g.y as f64;
        let gw = g.w as f64;
        let gh = g.h as f64;
        self.begin_group(&format!("GWT: {}", g.id), gx, gy, gw, gh);
        self.push_rect_shape(
            "roundRect",
            &format!("{} frame", g.id),
            gx,
            gy,
            gw,
            gh,
            Some("F8FAFC"),
            Some("CBD5E1"),
            1.0,
            &[],
            "t",
            (0.0, 0.0),
        );
        let mut cy = gy + 4.0;
        let cw = (gw - 8.0).max(40.0);
        for (idx, gc) in g.cards.iter().enumerate() {
            let pal = palette_for(&gc.kind);
            let lines = gwt_card_lines(gc);
            let ch = if lines.is_empty() {
                26.0
            } else {
                22.0 + (lines.len() as f64) * 14.0
            };
            self.push_rect_shape(
                "roundRect",
                &format!("GWT card {idx}: {}", gc.title),
                gx + 4.0,
                cy,
                cw,
                ch,
                Some(pal.fill),
                Some(pal.stroke),
                1.0,
                &[],
                "t",
                (0.0, 0.0),
            );
            let mut paras: Vec<(&str, bool, &str, i32, &str)> =
                vec![(&gc.title, true, "111827", 950, "l")];
            for l in &lines {
                paras.push((l.as_str(), false, "1F2937", 850, "l"));
            }
            self.push_rect_shape(
                "rect",
                &format!("GWT text {idx}"),
                gx + 6.0,
                cy + 2.0,
                cw - 4.0,
                ch - 4.0,
                None,
                None,
                0.0,
                &paras,
                "t",
                (4.0, 1.0),
            );
            cy += ch + 4.0;
        }
        self.end_group();
    }

    fn push_workflow(&mut self, wf: &ExportWfl) {
        let wx = wf.x as f64;
        let wy = wf.y as f64;
        let ww = wf.w as f64;
        let wh = wf.h as f64;
        self.begin_group(&format!("WFL: {}", wf.goal), wx, wy, ww, wh);
        self.push_rect_shape(
            "roundRect",
            &format!("WFL box: {}", wf.goal),
            wx,
            wy,
            ww,
            (wh - 12.0).max(24.0),
            Some("EFF6FF"),
            Some("2563EB"),
            1.25,
            &[(&wf.goal, true, "1D4ED8", 1100, "l")],
            "ctr",
            (8.0, 2.0),
        );
        self.push_connector(
            &format!("WFL arrow: {}", wf.goal),
            wx,
            wy + wh - 6.0,
            wx + ww,
            wy + wh - 6.0,
            "2563EB",
            2.25,
            true,
        );
        self.end_group();
    }

    fn push_lane(&mut self, lane: &ExportLane) {
        let lx = lane.x as f64;
        let ly = lane.y as f64;
        let row_right = (lane.row_x + lane.row_w) as f64;
        let total_w = (row_right - lx).max(lane.w as f64);
        self.begin_group(&format!("Lane: {}", lane.name), lx, ly, total_w, lane.h as f64);
        self.push_rect_shape(
            "roundRect",
            &format!("{} band", lane.name),
            lane.row_x as f64,
            ly,
            lane.row_w as f64,
            lane.h as f64,
            Some("F8FAFC"),
            Some("E2E8F0"),
            1.0,
            &[],
            "t",
            (0.0, 0.0),
        );
        self.push_rect_shape(
            "roundRect",
            &format!("{} chip", lane.name),
            lx,
            ly,
            lane.w as f64,
            38.0,
            Some("FFFFFF"),
            Some("CBD5E1"),
            1.25,
            &[(&lane.name, true, "1E293B", 1050, "ctr")],
            "ctr",
            (6.0, 2.0),
        );
        self.end_group();
    }

    fn push_flow(&mut self, f: &ExportFlow, idx: usize, by_id: &HashMap<&str, &ExportCard>) {
        let (Some(src), Some(dst)) = (by_id.get(f.from_id.as_str()), by_id.get(f.to_id.as_str()))
        else {
            return;
        };
        let stagger = ((idx % 5) as f64 - 2.0) * 4.0;
        let mut pts: Vec<(f64, f64)> = Vec::new();
        if dst.kind == "pro" && dst.has_body {
            let sx = src.x as f64 + src.w as f64 / 2.0;
            let sy = src.y as f64;
            let tx = dst.x as f64 + dst.w as f64 / 2.0 - 22.0;
            let ty = dst.y as f64 + dst.h as f64 + 28.0;
            pts.extend([(sx, sy), (sx, ty), (tx, ty)]);
        } else if src.kind == "pro" && src.has_body {
            let sx = src.x as f64 + src.w as f64 / 2.0 + 22.0;
            let sy = src.y as f64 + src.h as f64 + 28.0;
            let tx = dst.x as f64 + dst.w as f64 / 2.0;
            let ty = dst.y as f64;
            pts.extend([(sx, sy), (tx, sy), (tx, ty)]);
        } else {
            let up_flow = dst.y < src.y;
            let sx = src.x as f64 + src.w as f64 / 2.0;
            let sy = if up_flow {
                src.y as f64
            } else {
                (src.y + src.h) as f64
            };
            let tx = dst.x as f64 + dst.w as f64 / 2.0;
            let ty = if up_flow {
                (dst.y + dst.h) as f64
            } else {
                dst.y as f64
            };
            if (sx - tx).abs() < 1.0 {
                pts.extend([(sx, sy), (tx, ty)]);
            } else {
                let mid_y = ((sy + ty) / 2.0 + stagger).max(8.0);
                pts.extend([(sx, sy), (sx, mid_y), (tx, mid_y), (tx, ty)]);
            }
        }

        let segs: Vec<(f64, f64, f64, f64)> = pts
            .windows(2)
            .filter_map(|w| {
                let (x1, y1) = w[0];
                let (x2, y2) = w[1];
                if (x2 - x1).abs() < 0.5 && (y2 - y1).abs() < 0.5 {
                    None
                } else {
                    Some((x1, y1, x2, y2))
                }
            })
            .collect();
        if segs.is_empty() {
            return;
        }
        let color = if dst.kind == "err" || src.kind == "err" {
            "B91C1C"
        } else {
            "334155"
        };
        if segs.len() == 1 {
            let (x1, y1, x2, y2) = segs[0];
            self.push_connector(&format!("Flow {}", f.id), x1, y1, x2, y2, color, 1.5, true);
        } else {
            let min_x = segs.iter().map(|s| s.0.min(s.2)).fold(f64::INFINITY, f64::min);
            let min_y = segs.iter().map(|s| s.1.min(s.3)).fold(f64::INFINITY, f64::min);
            let max_x = segs.iter().map(|s| s.0.max(s.2)).fold(0.0, f64::max);
            let max_y = segs.iter().map(|s| s.1.max(s.3)).fold(0.0, f64::max);
            self.begin_group(
                &format!("Flow {}", f.id),
                min_x,
                min_y,
                (max_x - min_x).max(4.0),
                (max_y - min_y).max(4.0),
            );
            for (si, &(x1, y1, x2, y2)) in segs.iter().enumerate() {
                let is_last = si + 1 == segs.len();
                self.push_connector(
                    &format!("Flow {} seg {si}", f.id),
                    x1,
                    y1,
                    x2,
                    y2,
                    color,
                    1.5,
                    is_last,
                );
            }
            self.end_group();
        }
    }
}

pub(crate) fn gwt_card_lines(gc: &GwtCard) -> Vec<String> {
    let mut out = Vec::new();
    for p in &gc.props {
        let k = clean_text(&p.name);
        let v = clean_text(&p.value);
        if !k.is_empty() || !v.is_empty() {
            out.push(if v.is_empty() { k } else { format!("{k}: {v}") });
        }
    }
    for col in &gc.collections {
        let cap = clean_text(&col.caption);
        if !cap.is_empty() {
            out.push(format!("[{cap}]"));
        }
        for r in &col.rows {
            let vals: Vec<String> = r.iter().map(|c| clean_text(c.value_str())).collect();
            if vals.iter().any(|v| !v.is_empty()) {
                out.push(vals.join(" | "));
            }
        }
    }
    out
}

/// Renders an `ExportModel` into an uncompressed OOXML Presentation (`.pptx`) ZIP archive
/// whose shapes, groups, tables, gears, and connectors import cleanly into Google Slides
/// as native editable vector objects ready to copy/paste into Google Drawings / Docs.
pub fn export_pptx(model: &ExportModel) -> Vec<u8> {
    let total_w_px = model.total_w.max(640) as f64;
    let total_h_px = model.total_h.max(360) as f64;
    let raw_w = total_w_px * EMU_PER_PX;
    let raw_h = total_h_px * EMU_PER_PX;
    let scale = (MAX_SLIDE_EMU / raw_w).min(MAX_SLIDE_EMU / raw_h).min(1.0);
    let slide_cx = (raw_w * scale).round().max(1.0) as i64;
    let slide_cy = (raw_h * scale).round().max(1.0) as i64;

    let mut sb = SlideBuilder::new(PptxCtx { scale });

    // Background lanes first
    for lane in &model.lanes {
        sb.push_lane(lane);
    }

    // Connectors behind card borders
    let by_id: HashMap<&str, &ExportCard> = model.cards.iter().map(|c| (c.id.as_str(), c)).collect();
    for (idx, f) in model.flows.iter().enumerate() {
        sb.push_flow(f, idx, &by_id);
    }

    // Workflow banners
    for wf in &model.workflows {
        sb.push_workflow(wf);
    }

    // Cards & split PRO gears
    for c in &model.cards {
        if c.kind == "pro" {
            sb.push_pro_card(c);
        } else {
            sb.push_standard_card(c);
        }
    }

    // MAP translation notes
    for map in &model.maps {
        sb.push_rect_shape(
            "roundRect",
            &format!("MAP: {}", map.text),
            map.x as f64,
            map.y as f64,
            map.w as f64,
            map.h as f64,
            Some("FFF6B8"),
            Some("CA8A04"),
            1.2,
            &[(&map.text, true, "713F12", 950, "ctr")],
            "ctr",
            (6.0, 2.0),
        );
    }

    // GWT timelines (only emitted when model.gwts is non-empty)
    for g in &model.gwts {
        sb.push_gwt(g);
    }

    let slide_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:sld xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>",
        sb.out
    );

    let presentation_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:presentation xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" saveSubsetFonts=\"1\"><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst><p:sldId id=\"256\" r:id=\"rId2\"/></p:sldIdLst><p:sldSz cx=\"{slide_cx}\" cy=\"{slide_cy}\" type=\"custom\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>"
    );

    build_zip(&[
        ("[Content_Types].xml", CONTENT_TYPES_XML.as_bytes()),
        ("_rels/.rels", ROOT_RELS_XML.as_bytes()),
        ("ppt/presentation.xml", presentation_xml.as_bytes()),
        ("ppt/_rels/presentation.xml.rels", PRESENTATION_RELS_XML.as_bytes()),
        ("ppt/slideMasters/slideMaster1.xml", SLIDE_MASTER_XML.as_bytes()),
        ("ppt/slideMasters/_rels/slideMaster1.xml.rels", SLIDE_MASTER_RELS_XML.as_bytes()),
        ("ppt/slideLayouts/slideLayout1.xml", SLIDE_LAYOUT_XML.as_bytes()),
        ("ppt/slideLayouts/_rels/slideLayout1.xml.rels", SLIDE_LAYOUT_RELS_XML.as_bytes()),
        ("ppt/theme/theme1.xml", THEME_XML.as_bytes()),
        ("ppt/slides/slide1.xml", slide_xml.as_bytes()),
        ("ppt/slides/_rels/slide1.xml.rels", SLIDE_RELS_XML.as_bytes()),
    ])
}

const CONTENT_TYPES_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/>
  <Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/>
  <Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>
  <Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>
  <Override PartName="/ppt/slides/slide1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>
</Types>"#;

const ROOT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>
</Relationships>"#;

const PRESENTATION_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide1.xml"/>
  <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/>
</Relationships>"#;

const SLIDE_MASTER_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/>
</Relationships>"#;

const SLIDE_LAYOUT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/>
</Relationships>"#;

const SLIDE_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
</Relationships>"#;

const SLIDE_MASTER_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld>
    <p:bg><p:bgPr><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
    </p:spTree>
  </p:cSld>
  <p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>
  <p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst>
  <p:txStyles>
    <p:titleStyle><a:lvl1pPr algn="l"><a:defRPr sz="2400"><a:latin typeface="Arial"/><a:cs typeface="Arial"/></a:defRPr></a:lvl1pPr></p:titleStyle>
    <p:bodyStyle><a:lvl1pPr algn="l"><a:defRPr sz="1100"><a:latin typeface="Arial"/><a:cs typeface="Arial"/></a:defRPr></a:lvl1pPr></p:bodyStyle>
    <p:otherStyle><a:lvl1pPr algn="l"><a:defRPr sz="1000"><a:latin typeface="Arial"/><a:cs typeface="Arial"/></a:defRPr></a:lvl1pPr></p:otherStyle>
  </p:txStyles>
</p:sldMaster>"#;

const SLIDE_LAYOUT_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank" preserve="1">
  <p:cSld name="Blank">
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
    </p:spTree>
  </p:cSld>
  <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>
</p:sldLayout>"#;

const THEME_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="EMD Theme">
  <a:themeElements>
    <a:clrScheme name="EMD">
      <a:dk1><a:srgbClr val="111827"/></a:dk1>
      <a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>
      <a:dk2><a:srgbClr val="1E293B"/></a:dk2>
      <a:lt2><a:srgbClr val="F8FAFC"/></a:lt2>
      <a:accent1><a:srgbClr val="2563EB"/></a:accent1>
      <a:accent2><a:srgbClr val="B85D19"/></a:accent2>
      <a:accent3><a:srgbClr val="2B7A4B"/></a:accent3>
      <a:accent4><a:srgbClr val="CA8A04"/></a:accent4>
      <a:accent5><a:srgbClr val="1F76A8"/></a:accent5>
      <a:accent6><a:srgbClr val="B91C1C"/></a:accent6>
      <a:hlink><a:srgbClr val="2563EB"/></a:hlink>
      <a:folHlink><a:srgbClr val="1D4ED8"/></a:folHlink>
    </a:clrScheme>
    <a:fontScheme name="Arial">
      <a:majorFont><a:latin typeface="Arial"/><a:ea typeface=""/><a:cs typeface="Arial"/></a:majorFont>
      <a:minorFont><a:latin typeface="Arial"/><a:ea typeface=""/><a:cs typeface="Arial"/></a:minorFont>
    </a:fontScheme>
    <a:fmtScheme name="EMD">
      <a:fillStyleLst>
        <a:solidFill><a:schemeClr val="phClr"/></a:solidFill>
        <a:solidFill><a:schemeClr val="phClr"/></a:solidFill>
        <a:solidFill><a:schemeClr val="phClr"/></a:solidFill>
      </a:fillStyleLst>
      <a:lnStyleLst>
        <a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>
        <a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>
        <a:ln w="28575"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>
      </a:lnStyleLst>
      <a:effectStyleLst>
        <a:effectStyle><a:effectLst/></a:effectStyle>
        <a:effectStyle><a:effectLst/></a:effectStyle>
        <a:effectStyle><a:effectLst/></a:effectStyle>
      </a:effectStyleLst>
      <a:bgFillStyleLst>
        <a:solidFill><a:schemeClr val="phClr"/></a:solidFill>
        <a:solidFill><a:schemeClr val="phClr"/></a:solidFill>
        <a:solidFill><a:schemeClr val="phClr"/></a:solidFill>
      </a:bgFillStyleLst>
    </a:fmtScheme>
  </a:themeElements>
</a:theme>"#;
