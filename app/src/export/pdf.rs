//! Markdown -> PDF dönüştürücü (pulldown-cmark + printpdf, gömülü Roboto fontu).
//!
//! Harici program gerektirmez; Türkçe karakterleri desteklemek için Roboto Medium
//! ikili dosyaya gömülüdür. Kalın yazı, fontun dış hat çizimi (fill+stroke) ile
//! taklit edilir. Görseller gömülmez; yerine `[Görsel: alt metin]` yazılır.

use printpdf::*;
use pulldown_cmark::{Alignment, Event, Options, Parser, Tag, TagEnd};

static FONT_BYTES: &[u8] = include_bytes!("../../assets/fonts/Roboto-Medium.ttf");

// A4 sayfa ölçüleri (pt cinsinden; 1 mm ≈ 2.8346 pt)
const PAGE_W: f32 = 595.28;
const PAGE_H: f32 = 841.89;
const MARGIN_X: f32 = 56.7; // 20 mm
const MARGIN_TOP: f32 = 56.7;
const MARGIN_BOTTOM: f32 = 56.7;
const CONTENT_W: f32 = PAGE_W - 2.0 * MARGIN_X;

// Renkler (açık tema)
const C_TEXT: u32 = 0x1F2328;
const C_MUTED: u32 = 0x57606A;
const C_BORDER: u32 = 0xD0D7DE;
const C_CODE_BG: u32 = 0xF6F8FA;
const C_HEADER_BG: u32 = 0xF0F2F4;
const C_LINK: u32 = 0x0969DA;
const C_CODE_INLINE_BG: u32 = 0xEFF1F3;

// ---------------------------------------------------------------------------
// Belge modeli
// ---------------------------------------------------------------------------

#[derive(Clone, Default, PartialEq)]
struct Style {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    link: bool,
}

#[derive(Clone)]
struct Span {
    text: String,
    style: Style,
}

enum Block {
    Heading(u8, Vec<Span>),
    Paragraph { spans: Vec<Span>, quote: bool },
    ListItem {
        depth: usize,
        marker: Option<String>,
        spans: Vec<Span>,
        quote: bool,
    },
    Code(String),
    Rule,
    Table {
        aligns: Vec<Alignment>,
        rows: Vec<Vec<Vec<Span>>>,
    },
}

// ---------------------------------------------------------------------------
// Markdown olaylarını bloklara dönüştürme
// ---------------------------------------------------------------------------

struct ListCtx {
    ordered: bool,
    next_number: u64,
}

struct TableState {
    aligns: Vec<Alignment>,
    rows: Vec<Vec<Vec<Span>>>,
    current_row: Vec<Vec<Span>>,
    current_cell: Vec<Span>,
}

struct BlockBuilder {
    blocks: Vec<Block>,
    spans: Vec<Span>,
    style: Style,
    heading: Option<u8>,
    quote: usize,
    lists: Vec<ListCtx>,
    in_item: bool,
    pending_marker: Option<String>,
    code: Option<String>,
    in_image: bool,
    image_alt: String,
    table: Option<TableState>,
}

fn push_span(spans: &mut Vec<Span>, text: &str, style: &Style) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = spans.last_mut() {
        if last.style == *style {
            last.text.push_str(text);
            return;
        }
    }
    spans.push(Span {
        text: text.to_string(),
        style: style.clone(),
    });
}

impl BlockBuilder {
    fn new() -> Self {
        Self {
            blocks: Vec::new(),
            spans: Vec::new(),
            style: Style::default(),
            heading: None,
            quote: 0,
            lists: Vec::new(),
            in_item: false,
            pending_marker: None,
            code: None,
            in_image: false,
            image_alt: String::new(),
            table: None,
        }
    }

    /// Metin olaylarının hedefi: tablo hücresi, görsel alt metni, kod bloğu veya paragraf.
    fn text_target(&mut self, text: &str) {
        if self.in_image {
            self.image_alt.push_str(text);
            return;
        }
        if let Some(code) = self.code.as_mut() {
            code.push_str(text);
            return;
        }
        if let Some(table) = self.table.as_mut() {
            push_span(&mut table.current_cell, text, &self.style);
        } else {
            push_span(&mut self.spans, text, &self.style);
        }
    }

    fn inline_code(&mut self, text: &str) {
        let mut style = self.style.clone();
        style.code = true;
        if let Some(table) = self.table.as_mut() {
            push_span(&mut table.current_cell, text, &style);
        } else {
            push_span(&mut self.spans, text, &style);
        }
    }

    fn flush_item_paragraph(&mut self) {
        let spans = std::mem::take(&mut self.spans);
        if spans.is_empty() {
            return;
        }
        let depth = self.lists.len().saturating_sub(1);
        let marker = self.pending_marker.take();
        self.blocks.push(Block::ListItem {
            depth,
            marker,
            spans,
            quote: self.quote > 0,
        });
    }

    fn flush_paragraph(&mut self) {
        if !self.in_item {
            return;
        }
        self.flush_item_paragraph();
    }

    fn flush_normal_paragraph(&mut self) {
        let spans = std::mem::take(&mut self.spans);
        if spans.is_empty() {
            return;
        }
        if let Some(h) = self.heading {
            self.blocks.push(Block::Heading(h, spans));
        } else {
            self.blocks.push(Block::Paragraph {
                spans,
                quote: self.quote > 0,
            });
        }
    }

    fn start_tag(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph => {}
            Tag::Heading { level, .. } => {
                let h = match level {
                    pulldown_cmark::HeadingLevel::H1 => 1,
                    pulldown_cmark::HeadingLevel::H2 => 2,
                    pulldown_cmark::HeadingLevel::H3 => 3,
                    pulldown_cmark::HeadingLevel::H4 => 4,
                    pulldown_cmark::HeadingLevel::H5 => 5,
                    pulldown_cmark::HeadingLevel::H6 => 6,
                };
                self.heading = Some(h);
            }
            Tag::BlockQuote(_) => self.quote += 1,
            Tag::CodeBlock(_) => self.code = Some(String::new()),
            Tag::List(start) => {
                let ordered = start.is_some();
                self.lists.push(ListCtx {
                    ordered,
                    next_number: start.unwrap_or(1),
                });
            }
            Tag::Item => {
                self.in_item = true;
                let marker = match self.lists.last_mut() {
                    Some(list) if list.ordered => {
                        let m = format!("{}.", list.next_number);
                        list.next_number += 1;
                        m
                    }
                    Some(_) => {
                        let depth = self.lists.len().saturating_sub(1);
                        ["•", "–", "·"][depth.min(2)].to_string()
                    }
                    None => "•".to_string(),
                };
                self.pending_marker = Some(marker);
            }
            Tag::Table(aligns) => {
                self.table = Some(TableState {
                    aligns,
                    rows: Vec::new(),
                    current_row: Vec::new(),
                    current_cell: Vec::new(),
                });
            }
            Tag::TableHead => {
                if let Some(t) = self.table.as_mut() {
                    t.current_row.clear();
                }
            }
            Tag::TableRow => {
                if let Some(t) = self.table.as_mut() {
                    t.current_row.clear();
                }
            }
            Tag::TableCell => {
                if let Some(t) = self.table.as_mut() {
                    t.current_cell.clear();
                }
            }
            Tag::Strong => self.style.bold = true,
            Tag::Emphasis => self.style.italic = true,
            Tag::Strikethrough => self.style.strike = true,
            Tag::Link { .. } => self.style.link = true,
            Tag::Image { .. } => {
                self.in_image = true;
                self.image_alt.clear();
            }
            _ => {}
        }
    }

    fn end_tag(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                if self.table.is_some() {
                    // Hücre içi paragraflar hücreye zaten eklendi.
                } else if self.in_item {
                    self.flush_item_paragraph();
                } else {
                    self.flush_normal_paragraph();
                }
            }
            TagEnd::Heading(_) => {
                self.heading = None;
                self.flush_normal_paragraph();
            }
            TagEnd::BlockQuote(_) => self.quote = self.quote.saturating_sub(1),
            TagEnd::CodeBlock => {
                let code = self.code.take().unwrap_or_default();
                self.blocks.push(Block::Code(code));
            }
            TagEnd::List(_) => {
                self.lists.pop();
            }
            TagEnd::Item => {
                self.flush_item_paragraph();
                self.in_item = false;
                self.pending_marker = None;
            }
            TagEnd::Table => {
                if let Some(t) = self.table.take() {
                    if !t.rows.is_empty() {
                        self.blocks.push(Block::Table {
                            aligns: t.aligns,
                            rows: t.rows,
                        });
                    }
                }
            }
            TagEnd::TableHead | TagEnd::TableRow => {
                if let Some(t) = self.table.as_mut() {
                    let row = std::mem::take(&mut t.current_row);
                    t.rows.push(row);
                }
            }
            TagEnd::TableCell => {
                if let Some(t) = self.table.as_mut() {
                    let cell = std::mem::take(&mut t.current_cell);
                    t.current_row.push(cell);
                }
            }
            TagEnd::Strong => self.style.bold = false,
            TagEnd::Emphasis => self.style.italic = false,
            TagEnd::Strikethrough => self.style.strike = false,
            TagEnd::Link => self.style.link = false,
            TagEnd::Image => {
                self.in_image = false;
                let alt = if self.image_alt.trim().is_empty() {
                    "görsel".to_string()
                } else {
                    self.image_alt.trim().to_string()
                };
                let mut style = self.style.clone();
                style.italic = true;
                let label = format!("[Görsel: {}]", alt);
                push_span(&mut self.spans, &label, &style);
            }
            _ => {}
        }
    }
}

fn parse_blocks(markdown: &str) -> Vec<Block> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);

    let mut b = BlockBuilder::new();
    for event in Parser::new_ext(markdown, options) {
        match event {
            Event::Start(tag) => b.start_tag(tag),
            Event::End(tag) => b.end_tag(tag),
            Event::Text(text) => b.text_target(&text),
            Event::Code(text) => b.inline_code(&text),
            Event::SoftBreak => {
                if b.code.is_some() {
                    b.text_target("\n");
                } else {
                    b.text_target(" ");
                }
            }
            Event::HardBreak => {
                if b.code.is_some() {
                    b.text_target("\n");
                } else {
                    b.text_target("\n");
                }
            }
            Event::Rule => b.blocks.push(Block::Rule),
            Event::TaskListMarker(checked) => {
                b.text_target(if checked { "[x] " } else { "[ ] " });
            }
            Event::FootnoteReference(name) => {
                let label = format!("[^{}]", name);
                b.text_target(&label);
            }
            Event::Html(_) | Event::InlineHtml(_) => {}
            _ => {}
        }
    }
    if !b.spans.is_empty() {
        if b.in_item {
            b.flush_item_paragraph();
        } else {
            b.flush_normal_paragraph();
        }
    }
    b.blocks
}

// ---------------------------------------------------------------------------
// Satır sarma (word wrap)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Frag {
    text: String,
    style: Style,
    width: f32,
}

type Line = Vec<Frag>;

fn add_frag(line: &mut Line, text: &str, style: &Style, width: f32) {
    if let Some(last) = line.last_mut() {
        if last.style == *style {
            last.text.push_str(text);
            last.width += width;
            return;
        }
    }
    line.push(Frag {
        text: text.to_string(),
        style: style.clone(),
        width,
    });
}

// ---------------------------------------------------------------------------
// Yerleşim ve çizim
// ---------------------------------------------------------------------------

fn color(hex: u32) -> Color {
    Color::Rgb(Rgb::new(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
        None,
    ))
}

fn pt_to_mm(pt: f32) -> f32 {
    pt * 25.4 / 72.0
}

/// Sayfa üstünden `top` pt aşağıda, soldan `x` pt içeride bir nokta (PDF koordinatı).
fn point(x_pt: f32, top_pt: f32) -> Point {
    Point::new(Mm(pt_to_mm(x_pt)), Mm(pt_to_mm(PAGE_H - top_pt)))
}

struct Renderer<'a> {
    font: &'a ParsedFont,
    font_id: FontId,
    pages: Vec<Vec<Op>>,
    ops: Vec<Op>,
    y: f32,
}

impl<'a> Renderer<'a> {
    fn new(font: &'a ParsedFont, font_id: FontId) -> Self {
        Self {
            font,
            font_id,
            pages: Vec::new(),
            ops: Vec::new(),
            y: MARGIN_TOP,
        }
    }

    fn text_width(&self, text: &str, size: f32) -> f32 {
        let upm = self.font.units_per_em.max(1) as f32;
        let mut w = 0.0;
        for ch in text.chars() {
            let gw = self
                .font
                .lookup_glyph_index(ch as u32)
                .and_then(|g| self.font.get_glyph_width(g))
                .unwrap_or((upm * 0.5) as u16);
            w += gw as f32 / upm * size;
        }
        w
    }

    fn finish_page(&mut self) {
        let ops = std::mem::take(&mut self.ops);
        self.pages.push(ops);
    }

    fn ensure_space(&mut self, needed: f32) {
        if self.y + needed > PAGE_H - MARGIN_BOTTOM && !self.ops.is_empty() {
            self.finish_page();
            self.y = MARGIN_TOP;
        }
    }

    fn draw_rect(&mut self, x: f32, top: f32, w: f32, h: f32, fill: u32, stroke: Option<(u32, f32)>) {
        self.ops.push(Op::SetFillColor { col: color(fill) });
        self.ops.push(Op::DrawRectangle {
            rectangle: Rect {
                x: Pt(x),
                y: Pt(PAGE_H - top - h),
                width: Pt(w),
                height: Pt(h),
                mode: Some(PaintMode::Fill),
                winding_order: None,
            },
        });
        if let Some((sc, sw)) = stroke {
            self.ops.push(Op::SetOutlineColor { col: color(sc) });
            self.ops.push(Op::SetOutlineThickness { pt: Pt(sw) });
            self.ops.push(Op::DrawRectangle {
                rectangle: Rect {
                    x: Pt(x),
                    y: Pt(PAGE_H - top - h),
                    width: Pt(w),
                    height: Pt(h),
                    mode: Some(PaintMode::Stroke),
                    winding_order: None,
                },
            });
        }
    }

    fn draw_line(&mut self, x1: f32, top1: f32, x2: f32, top2: f32, stroke: u32, thickness: f32) {
        self.ops.push(Op::SetOutlineColor { col: color(stroke) });
        self.ops.push(Op::SetOutlineThickness { pt: Pt(thickness) });
        self.ops.push(Op::DrawLine {
            line: printpdf::Line {
                points: vec![
                    LinePoint {
                        p: point(x1, top1),
                        bezier: false,
                    },
                    LinePoint {
                        p: point(x2, top2),
                        bezier: false,
                    },
                ],
                is_closed: false,
            },
        });
    }

    /// Span listesini verilen genişliğe göre satırlara sarar.
    fn wrap(&self, spans: &[Span], max_width: f32, size: f32, force_bold: bool, force_italic: bool) -> Vec<Line> {
        let mut lines: Vec<Line> = Vec::new();
        let mut line: Line = Vec::new();
        let mut line_w = 0.0f32;
        let mut pending_space = false;

        let break_line = |lines: &mut Vec<Line>, line: &mut Line, line_w: &mut f32| {
            lines.push(std::mem::take(line));
            *line_w = 0.0;
        };

        for span in spans {
            let style = Style {
                bold: span.style.bold || force_bold,
                italic: span.style.italic || force_italic,
                ..span.style.clone()
            };
            let text = span.text.replace('\t', "    ");
            for (pi, part) in text.split('\n').enumerate() {
                if pi > 0 {
                    break_line(&mut lines, &mut line, &mut line_w);
                    pending_space = false;
                }
                for (wi, word) in part.split(' ').enumerate() {
                    if wi > 0 {
                        pending_space = true;
                    }
                    if word.is_empty() {
                        continue;
                    }
                    let ww = self.text_width(word, size);
                    let space_w = if pending_space && !line.is_empty() {
                        self.text_width(" ", size)
                    } else {
                        0.0
                    };
                    if !line.is_empty() && line_w + space_w + ww > max_width {
                        break_line(&mut lines, &mut line, &mut line_w);
                        pending_space = false;
                    }
                    if pending_space && !line.is_empty() {
                        add_frag(&mut line, " ", &style, space_w);
                        line_w += space_w;
                    }
                    pending_space = false;
                    if ww > max_width && line.is_empty() {
                        // Tek başına sayfaya sığmayan uzun kelimeyi karakterlerden böl.
                        let mut chunk = String::new();
                        let mut chunk_w = 0.0f32;
                        for ch in word.chars() {
                            let mut buf = [0u8; 4];
                            let s = ch.encode_utf8(&mut buf);
                            let cw = self.text_width(s, size);
                            if chunk_w + cw > max_width && !chunk.is_empty() {
                                add_frag(&mut line, &chunk, &style, chunk_w);
                                break_line(&mut lines, &mut line, &mut line_w);
                                chunk.clear();
                                chunk_w = 0.0;
                            }
                            chunk.push(ch);
                            chunk_w += cw;
                        }
                        if !chunk.is_empty() {
                            add_frag(&mut line, &chunk, &style, chunk_w);
                            line_w = chunk_w;
                        }
                    } else {
                        add_frag(&mut line, word, &style, ww);
                        line_w += ww;
                    }
                }
            }
        }
        if !line.is_empty() || lines.is_empty() {
            lines.push(line);
        }
        lines
    }

    fn draw_line_frags(&mut self, x: f32, top: f32, frags: &[Frag], size: f32, base_color: u32) {
        let baseline = top + size * 0.8;
        let mut cur_x = x;
        for f in frags {
            let fill = if f.style.link { C_LINK } else { base_color };
            if f.style.code {
                self.draw_rect(cur_x - 1.5, top + 0.5, f.width + 3.0, size * 1.32, C_CODE_INLINE_BG, None);
            }
            self.ops.push(Op::SaveGraphicsState);
            self.ops.push(Op::StartTextSection);
            self.ops.push(Op::SetFillColor { col: color(fill) });
            self.ops.push(Op::SetFont {
                font: PdfFontHandle::External(self.font_id.clone()),
                size: Pt(size),
            });
            if f.style.bold {
                self.ops.push(Op::SetTextRenderingMode {
                    mode: TextRenderingMode::FillStroke,
                });
                self.ops.push(Op::SetOutlineColor { col: color(fill) });
                self.ops.push(Op::SetOutlineThickness { pt: Pt(size * 0.032) });
            } else {
                self.ops.push(Op::SetTextRenderingMode {
                    mode: TextRenderingMode::Fill,
                });
            }
            self.ops.push(Op::SetTextCursor {
                pos: point(cur_x, baseline),
            });
            self.ops.push(Op::ShowText {
                items: vec![TextItem::Text(f.text.clone())],
            });
            self.ops.push(Op::EndTextSection);
            self.ops.push(Op::RestoreGraphicsState);
            if !f.text.trim().is_empty() {
                if f.style.strike {
                    self.draw_line(
                        cur_x,
                        baseline - size * 0.3,
                        cur_x + f.width,
                        baseline - size * 0.3,
                        fill,
                        0.6,
                    );
                }
                if f.style.link {
                    self.draw_line(cur_x, baseline + 1.3, cur_x + f.width, baseline + 1.3, fill, 0.5);
                }
            }
            cur_x += f.width;
        }
    }

    // -- Bloklar -------------------------------------------------------------

    fn render_heading(&mut self, level: u8, spans: &[Span]) {
        let size = match level {
            1 => 23.0,
            2 => 19.0,
            3 => 15.5,
            4 => 13.5,
            5 => 12.0,
            _ => 11.0,
        };
        let line_h = size * 1.3;
        let before = if self.y <= MARGIN_TOP + 0.1 {
            0.0
        } else {
            match level {
                1 => 16.0,
                2 => 14.0,
                3 => 11.0,
                _ => 9.0,
            }
        };
        let after = match level {
            1 => 10.0,
            2 => 8.0,
            _ => 6.0,
        };
        self.ensure_space(before + line_h * 2.0);
        self.y += before;
        let lines = self.wrap(spans, CONTENT_W, size, true, false);
        for line in &lines {
            if self.y + line_h > PAGE_H - MARGIN_BOTTOM {
                self.finish_page();
                self.y = MARGIN_TOP;
            }
            self.draw_line_frags(MARGIN_X, self.y, line, size, C_TEXT);
            self.y += line_h;
        }
        if level <= 2 {
            let gap = 3.0;
            self.y += gap;
            self.draw_line(
                MARGIN_X,
                self.y,
                MARGIN_X + CONTENT_W,
                self.y,
                C_BORDER,
                if level == 1 { 1.0 } else { 0.7 },
            );
        }
        self.y += after;
    }

    fn render_paragraph(&mut self, spans: &[Span], quote: bool, extra_indent: f32) {
        let size = 10.5;
        let line_h = 16.5;
        let quote_indent = if quote { 14.0 } else { 0.0 };
        let x = MARGIN_X + quote_indent + extra_indent;
        let max_w = (CONTENT_W - quote_indent - extra_indent).max(40.0);
        let text_color = if quote { C_MUTED } else { C_TEXT };
        let lines = self.wrap(spans, max_w, size, false, quote);
        for line in &lines {
            if self.y + line_h > PAGE_H - MARGIN_BOTTOM {
                self.finish_page();
                self.y = MARGIN_TOP;
            }
            if quote {
                self.draw_rect(
                    MARGIN_X + extra_indent + 3.0,
                    self.y,
                    3.0,
                    line_h - 1.0,
                    C_BORDER,
                    None,
                );
            }
            self.draw_line_frags(x, self.y, line, size, text_color);
            self.y += line_h;
        }
        self.y += if quote { 5.0 } else { 7.0 };
    }

    fn render_list_item(&mut self, depth: usize, marker: Option<&str>, spans: &[Span], quote: bool) {
        let size = 10.5;
        let line_h = 16.5;
        let quote_indent = if quote { 14.0 } else { 0.0 };
        let step = 18.0;
        let base_x = MARGIN_X + quote_indent + depth as f32 * step;
        let text_x = base_x + 16.0;
        let max_w = (MARGIN_X + CONTENT_W - text_x).max(40.0);
        let text_color = if quote { C_MUTED } else { C_TEXT };
        let lines = self.wrap(spans, max_w, size, false, false);

        let mut first = true;
        for line in &lines {
            if self.y + line_h > PAGE_H - MARGIN_BOTTOM {
                self.finish_page();
                self.y = MARGIN_TOP;
            }
            if quote {
                self.draw_rect(MARGIN_X + 3.0, self.y, 3.0, line_h - 1.0, C_BORDER, None);
            }
            if first {
                first = false;
                if let Some(m) = marker {
                    let frag = Frag {
                        text: m.to_string(),
                        style: Style::default(),
                        width: self.text_width(m, size),
                    };
                    self.draw_line_frags(base_x, self.y, &[frag], size, text_color);
                }
            }
            self.draw_line_frags(text_x, self.y, line, size, text_color);
            self.y += line_h;
        }
        self.y += 2.5;
    }

    fn render_code(&mut self, code: &str) {
        let size = 8.8;
        let line_h = 12.5;
        let pad = 8.0;
        let inner_w = CONTENT_W - 2.0 * pad - 4.0;
        let text = code.strip_suffix('\n').unwrap_or(code);
        let style = Style::default();
        let mut lines: Vec<Line> = Vec::new();
        if text.is_empty() {
            lines.push(Vec::new());
        } else {
            for raw in text.split('\n') {
                // Boşlukları bölünmez boşluğa çevir: sarma sırasında girinti korunur,
                // taşan satırlar karakter sınırından bölünür.
                let cooked = if raw.is_empty() {
                    "\u{00A0}".to_string()
                } else {
                    raw.replace(' ', "\u{00A0}")
                };
                let span = Span {
                    text: cooked,
                    style: style.clone(),
                };
                let wrapped = self.wrap(&[span], inner_w, size, false, false);
                for mut wl in wrapped {
                    for f in wl.iter_mut() {
                        f.text = f.text.replace('\u{00A0}', " ");
                    }
                    lines.push(wl);
                }
            }
        }

        // Blok yüksekliğine göre sayfa bölme
        let max_lines_per_page =
            (((PAGE_H - MARGIN_BOTTOM - MARGIN_TOP - 2.0 * pad) / line_h).floor() as usize).max(1);
        let mut idx = 0;
        while idx < lines.len() {
            let remaining = lines.len() - idx;
            let chunk = remaining.min(max_lines_per_page);
            let block_h = chunk as f32 * line_h + 2.0 * pad;
            self.ensure_space(block_h);
            if self.y + block_h > PAGE_H - MARGIN_BOTTOM {
                self.finish_page();
                self.y = MARGIN_TOP;
            }
            self.draw_rect(MARGIN_X, self.y, CONTENT_W, block_h, C_CODE_BG, Some((C_BORDER, 0.6)));
            let mut ty = self.y + pad;
            for line in &lines[idx..idx + chunk] {
                self.draw_line_frags(MARGIN_X + pad, ty, line, size, C_TEXT);
                ty += line_h;
            }
            self.y += block_h + 9.0;
            idx += chunk;
        }
    }

    fn render_rule(&mut self) {
        self.ensure_space(16.0);
        self.y += 7.0;
        self.draw_line(MARGIN_X, self.y, MARGIN_X + CONTENT_W, self.y, C_BORDER, 1.0);
        self.y += 9.0;
    }

    fn render_table(&mut self, aligns: &[Alignment], rows: &[Vec<Vec<Span>>]) {
        if rows.is_empty() {
            return;
        }
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
        let size = 9.2;
        let pad_x = 4.0;
        let pad_y = 3.5;
        let line_h = 12.2;

        // Sütun genişliklerini içeriğe göre hesapla
        let mut natural = vec![24.0f32; cols];
        for (ri, row) in rows.iter().enumerate() {
            for (ci, cell) in row.iter().enumerate() {
                let text: String = cell.iter().map(|s| s.text.as_str()).collect();
                let w = self.text_width(&text, size) + 2.0 * pad_x + 2.0;
                if w > natural[ci] {
                    natural[ci] = w;
                }
                let _ = ri;
            }
        }
        let total: f32 = natural.iter().sum();
        let mut widths: Vec<f32> = if total <= CONTENT_W {
            let extra = (CONTENT_W - total) / cols as f32;
            natural.iter().map(|w| w + extra).collect()
        } else {
            natural.iter().map(|w| w * CONTENT_W / total).collect()
        };
        // Yuvarlama artığını son sütuna ekle
        let sum: f32 = widths.iter().sum();
        if let Some(last) = widths.last_mut() {
            *last += CONTENT_W - sum;
        }

        let draw_row = |r: &mut Renderer, row: &[Vec<Span>], header: bool, widths: &[f32], aligns: &[Alignment]| -> bool {
            let row_h = {
                let mut max_lines = 1usize;
                for ci in 0..cols {
                    let cell_spans: &[Span] = row.get(ci).map(|v| v.as_slice()).unwrap_or(&[]);
                    let cell_w = (widths[ci] - 2.0 * pad_x).max(8.0);
                    let wrapped = r.wrap(cell_spans, cell_w, size, header, false);
                    max_lines = max_lines.max(wrapped.len());
                }
                max_lines as f32 * line_h + 2.0 * pad_y
            };
            if r.y + row_h > PAGE_H - MARGIN_BOTTOM {
                r.finish_page();
                r.y = MARGIN_TOP;
                return true;
            }
            let top = r.y;
            if header {
                r.draw_rect(MARGIN_X, top, CONTENT_W, row_h, C_HEADER_BG, None);
            }
            let mut x = MARGIN_X;
            for ci in 0..cols {
                let cell_spans: &[Span] = row.get(ci).map(|v| v.as_slice()).unwrap_or(&[]);
                let cell_w = widths[ci];
                let wrapped = r.wrap(cell_spans, (cell_w - 2.0 * pad_x).max(8.0), size, header, false);
                // Hücre çerçevesi
                r.ops.push(Op::SetOutlineColor { col: color(C_BORDER) });
                r.ops.push(Op::SetOutlineThickness { pt: Pt(0.6) });
                r.ops.push(Op::DrawRectangle {
                    rectangle: Rect {
                        x: Pt(x),
                        y: Pt(PAGE_H - top - row_h),
                        width: Pt(cell_w),
                        height: Pt(row_h),
                        mode: Some(PaintMode::Stroke),
                        winding_order: None,
                    },
                });
                let align = aligns.get(ci).copied().unwrap_or(Alignment::None);
                let mut ty = top + pad_y;
                for line in &wrapped {
                    let lw: f32 = line.iter().map(|f| f.width).sum();
                    let tx = match align {
                        Alignment::Center => x + pad_x + ((cell_w - 2.0 * pad_x) - lw).max(0.0) / 2.0,
                        Alignment::Right => x + cell_w - pad_x - lw,
                        _ => x + pad_x,
                    };
                    r.draw_line_frags(tx, ty, line, size, C_TEXT);
                    ty += line_h;
                }
                x += cell_w;
            }
            r.y = top + row_h;
            false
        };

        // Tablo başlamadan önce en az birkaç satırlık yer olduğundan emin ol
        self.ensure_space(40.0);

        let header_row: Vec<Vec<Span>> = rows[0].clone();
        for (ri, row) in rows.iter().enumerate() {
            let page_broke = draw_row(self, row, ri == 0, &widths, aligns);
            if page_broke && ri > 0 {
                // Yeni sayfada başlık satırını tekrarla
                draw_row(self, &header_row, true, &widths, aligns);
            }
        }
        self.y += 10.0;
    }

    fn render_blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            match block {
                Block::Heading(level, spans) => self.render_heading(*level, spans),
                Block::Paragraph { spans, quote } => self.render_paragraph(spans, *quote, 0.0),
                Block::ListItem {
                    depth,
                    marker,
                    spans,
                    quote,
                } => self.render_list_item(*depth, marker.as_deref(), spans, *quote),
                Block::Code(code) => self.render_code(code),
                Block::Rule => self.render_rule(),
                Block::Table { aligns, rows } => self.render_table(aligns, rows),
            }
        }
    }

    fn add_footers(&mut self) {
        let total = self.pages.len();
        let labels: Vec<(String, f32)> = (0..total)
            .map(|i| {
                let label = format!("{} / {}", i + 1, total);
                let w = self.text_width(&label, 8.0);
                (label, w)
            })
            .collect();
        for (i, ops) in self.pages.iter_mut().enumerate() {
            let (label, w) = &labels[i];
            let x = (PAGE_W - *w) / 2.0;
            let top = PAGE_H - 34.0;
            ops.push(Op::SetFillColor { col: color(0x8C959F) });
            ops.push(Op::StartTextSection);
            ops.push(Op::SetFont {
                font: PdfFontHandle::External(self.font_id.clone()),
                size: Pt(8.0),
            });
            ops.push(Op::SetTextCursor { pos: point(x, top) });
            ops.push(Op::ShowText {
                items: vec![TextItem::Text(label.clone())],
            });
            ops.push(Op::EndTextSection);
        }
    }
}

pub fn markdown_to_pdf(markdown: &str) -> Result<Vec<u8>, String> {
    let mut warnings = Vec::new();
    let font = ParsedFont::from_bytes(FONT_BYTES, 0, &mut warnings)
        .ok_or_else(|| "PDF yazı tipi yüklenemedi.".to_string())?;
    let mut doc = PdfDocument::new("Markdown Studio");
    let font_id = doc.add_font(&font);

    let blocks = parse_blocks(markdown);
    let mut renderer = Renderer::new(&font, font_id.clone());
    renderer.render_blocks(&blocks);
    if renderer.ops.is_empty() {
        renderer.y = MARGIN_TOP;
    }
    renderer.finish_page();
    renderer.add_footers();

    let pages: Vec<PdfPage> = renderer
        .pages
        .into_iter()
        .map(|ops| PdfPage::new(Mm(210.0), Mm(297.0), ops))
        .collect();

    let mut save_warnings = Vec::new();
    let bytes = doc
        .with_pages(pages)
        .save(&PdfSaveOptions::default(), &mut save_warnings);
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_pdf_with_turkish_content() {
        let md = "# Merhaba Dünya ğüşıöç\n\nBu bir **kalın** ve *eğik* metindir. [Bağlantı](https://example.com)\n\n- madde bir\n- madde iki\n  1. alt bir\n  2. alt iki\n\n> Alıntı satırı\n\n```rust\nfn main() { println!(\"merhaba\"); }\n```\n\n| Özellik | Durum |\n| :--- | :---: |\n| Türkçe | Aktif |\n| PDF | Aktif |\n\n---\n\n- [x] tamam\n- [ ] yapılacak\n";
        let bytes = markdown_to_pdf(md).expect("pdf üretilmeli");
        assert!(bytes.starts_with(b"%PDF"), "PDF başlığı yok");
        assert!(bytes.len() > 10_000, "PDF beklenenden küçük: {}", bytes.len());
    }

    #[test]
    fn exports_empty_pdf() {
        let bytes = markdown_to_pdf("").expect("boş pdf üretilmeli");
        assert!(bytes.starts_with(b"%PDF"));
    }
}
