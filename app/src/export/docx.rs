//! Markdown -> DOCX dönüştürücü (pulldown-cmark + docx-rs).
//! Eski `src/utils/docxExporter.ts` davranışını Rust'ta yeniden uygular:
//! başlıklar, kalın/italik/üstü çizili, bağlantılar, gerçek Word listeleri
//! (iç içe, sıralı, görev listesi), alıntılar, kod blokları ve hizalı tablolar.
//! Görseller gömülmez; yerine alternatif metin yazılır.

use std::io::Cursor;

use docx_rs::*;
use pulldown_cmark::{Alignment, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

const CONTENT_WIDTH: usize = 9026; // A4, 2 x 1440 kenar boşluğu sonrası (twip)
const BORDER_COLOR: &str = "D0D7DE";
const MAX_LIST_LEVEL: usize = 5;

#[derive(Clone, Default)]
struct RunStyle {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    link: Option<String>,
    heading: Option<u8>,
    quote: bool,
}

impl RunStyle {
    fn make_run(&self, text: &str) -> Run {
        let mut run = Run::new().add_text(text);
        let mut bold = self.bold;
        let mut size = 22usize;
        if let Some(h) = self.heading {
            bold = true;
            size = match h {
                1 => 36,
                2 => 32,
                3 => 28,
                4 => 26,
                5 => 24,
                _ => 22,
            };
        }
        if self.code {
            run = run.fonts(RunFonts::new().ascii("Consolas").hi_ansi("Consolas"));
            run = run.size(20);
            run = run.shading(Shading::new().fill("EFF1F3"));
        } else {
            run = run.size(size);
        }
        if bold {
            run = run.bold();
        }
        if self.italic {
            run = run.italic();
        }
        if self.strike {
            run = run.strike();
        }
        if self.link.is_some() {
            run = run.color("0969DA").underline("single");
        } else if let Some(color) = self.color() {
            run = run.color(color);
        }
        run
    }

    fn color(&self) -> Option<&'static str> {
        if self.quote {
            Some("57606A")
        } else {
            None
        }
    }
}

enum InlineItem {
    Run(Run),
    Link(String, Run),
}

struct ListState {
    ordered: bool,
    num_id: u32,
    counter: u64,
}

struct TableBuilder {
    aligns: Vec<Alignment>,
    rows: Vec<Vec<Vec<InlineItem>>>,
    current_row: Vec<Vec<InlineItem>>,
    in_head: bool,
}

fn add_inline_to_paragraph(mut p: Paragraph, items: Vec<InlineItem>) -> Paragraph {
    let mut pending_link: Option<(String, Vec<Run>)> = None;
    for item in items {
        match item {
            InlineItem::Run(r) => {
                if let Some((url, runs)) = pending_link.take() {
                    p = p.add_hyperlink(hyperlink(url, runs));
                }
                p = p.add_run(r);
            }
            InlineItem::Link(url, run) => match &mut pending_link {
                Some((u, runs)) if *u == url => runs.push(run),
                Some((u, runs)) => {
                    let old = std::mem::replace(u, url);
                    let old_runs = std::mem::take(runs);
                    p = p.add_hyperlink(hyperlink(old, old_runs));
                    *runs = vec![run];
                }
                None => pending_link = Some((url, vec![run])),
            },
        }
    }
    if let Some((url, runs)) = pending_link {
        p = p.add_hyperlink(hyperlink(url, runs));
    }
    p
}

fn hyperlink(url: String, runs: Vec<Run>) -> Hyperlink {
    let mut h = Hyperlink::new(url, HyperlinkType::External);
    for r in runs {
        h = h.add_run(r);
    }
    h
}

struct Converter {
    docx: Docx,
    quote_depth: usize,
    style: RunStyle,
    pending: Vec<InlineItem>,
    in_item: bool,
    item_numbered: bool,
    item_has_content: bool,
    list_stack: Vec<ListState>,
    next_num_id: u32,
    heading: Option<u8>,
    code_block: Option<String>,
    in_image: bool,
    image_alt: String,
    image_url: String,
    in_table: bool,
    table: Option<TableBuilder>,
}

impl Converter {
    fn new() -> Self {
        let mut docx = Docx::new();

        // Madde işaretleri (abstract 1 / numId 1)
        let mut bullets = AbstractNumbering::new(1);
        for level in 0..=MAX_LIST_LEVEL {
            let glyph = ["•", "◦", "▪"][level % 3];
            bullets = bullets.add_level(
                Level::new(
                    level,
                    Start::new(1),
                    NumberFormat::new("bullet"),
                    LevelText::new(glyph),
                    LevelJc::new("left"),
                )
                .indent(
                    Some((720 + level * 360) as i32),
                    Some(SpecialIndentType::Hanging(360)),
                    None,
                    None,
                ),
            );
        }
        docx = docx.add_abstract_numbering(bullets).add_numbering(Numbering::new(1, 1));

        // Sıralı listeler (abstract 2); her liste için ayrı numId tahsis edilir
        let mut decimals = AbstractNumbering::new(2);
        for level in 0..=MAX_LIST_LEVEL {
            let text = format!("%{}.", level + 1);
            decimals = decimals.add_level(
                Level::new(
                    level,
                    Start::new(1),
                    NumberFormat::new("decimal"),
                    LevelText::new(text),
                    LevelJc::new("left"),
                )
                .indent(
                    Some((720 + level * 360) as i32),
                    Some(SpecialIndentType::Hanging(360)),
                    None,
                    None,
                ),
            );
        }
        docx = docx.add_abstract_numbering(decimals);

        Self {
            docx,
            quote_depth: 0,
            style: RunStyle::default(),
            pending: Vec::new(),
            in_item: false,
            item_numbered: false,
            item_has_content: false,
            list_stack: Vec::new(),
            next_num_id: 10,
            heading: None,
            code_block: None,
            in_image: false,
            image_alt: String::new(),
            image_url: String::new(),
            in_table: false,
            table: None,
        }
    }

    fn push_text(&mut self, text: &str) {
        if self.in_image {
            self.image_alt.push_str(text);
            return;
        }
        if self.code_block.is_some() {
            return;
        }
        if text.is_empty() {
            return;
        }
        let run = self.style.make_run(text);
        if let Some(url) = &self.style.link {
            self.pending.push(InlineItem::Link(url.clone(), run));
        } else {
            self.pending.push(InlineItem::Run(run));
        }
        self.item_has_content = true;
    }

    fn flush_paragraph(&mut self, force_empty: bool) {
        let items = std::mem::take(&mut self.pending);
        let heading = self.heading.take();
        if items.is_empty() && !force_empty {
            return;
        }

        let mut p = Paragraph::new();
        if let Some(h) = heading {
            self.style.heading = Some(h);
            // Başlık içeriği zaten run olarak üretildi; stil bir sonraki paragrafa sızmasın diye
            // başlık run'ları oluşturulurken heading ayarlanmıştı.
            self.style.heading = Some(h);
        }

        if self.style.quote {
            p = p.indent(Some((480 * self.quote_depth) as i32), None, None, None);
        }

        // Başlık paragraflarında run'ların başlık stilini alması için yeniden üretmek gerekir;
        // bunun yerine run oluşturma sırasında heading zaten uygulanıyor (aşağıya bakınız).
        p = add_inline_to_paragraph(p, items);

        if self.in_item && !self.item_numbered {
            if let Some(list) = self.list_stack.last() {
                let level = (self.list_stack.len() - 1).min(MAX_LIST_LEVEL);
                p = p.numbering(NumberingId::new(list.num_id as usize), IndentLevel::new(level));
                self.item_numbered = true;
            }
        }

        self.docx = std::mem::take(&mut self.docx).add_paragraph(p);
    }

    fn start_item(&mut self) {
        self.in_item = true;
        self.item_numbered = false;
        self.item_has_content = false;

        if let Some(list) = self.list_stack.last_mut() {
            if list.ordered {
                list.counter += 1;
            }
        }

        // Görev listesi işareti (☐ / ☑)
        // pulldown-cmark bunu Event::TaskListMarker ile ayrıca gönderir.
    }

    fn end_item(&mut self) {
        // Açık kalmış madde içeriği varsa numaralandırarak yaz
        if self.item_has_content || !self.pending.is_empty() || !self.item_numbered {
            let had = !self.pending.is_empty() || self.item_has_content;
            if had || !self.item_numbered {
                // Boş madde (ör. yalnızca alt liste içeren) için boş paragraf gerekmez ama
                // madde işareti görünmesi için yazılır.
                if had {
                    self.flush_paragraph(false);
                } else {
                    self.flush_paragraph(false);
                }
            }
        }
        self.in_item = false;
        self.item_numbered = false;
        self.item_has_content = false;
    }

    fn build_table(&mut self, tb: TableBuilder) {
        let cols = tb
            .rows
            .iter()
            .map(|r| r.len())
            .max()
            .unwrap_or(1)
            .max(1);
        let col_width = CONTENT_WIDTH / cols;

        let border = |pos: TableBorderPosition| {
            TableBorder::new(pos)
                .size(4)
                .color(BORDER_COLOR)
                .border_type(BorderType::Single)
        };
        let borders = TableBorders::new()
            .set(border(TableBorderPosition::Top))
            .set(border(TableBorderPosition::Bottom))
            .set(border(TableBorderPosition::Left))
            .set(border(TableBorderPosition::Right))
            .set(border(TableBorderPosition::InsideH))
            .set(border(TableBorderPosition::InsideV));

        let mut docx_rows: Vec<TableRow> = Vec::new();
        for (ri, row) in tb.rows.into_iter().enumerate() {
            let is_header = ri == 0;
            let mut cells: Vec<TableCell> = Vec::new();
            let mut row_iter = row.into_iter();
            for ci in 0..cols {
                let mut cell_style = RunStyle {
                    bold: is_header,
                    ..RunStyle::default()
                };
                // Hücre içi satır içi stiller zaten InlineItem olarak üretildi; başlıkta kalın
                // olmayan run'ları kalınlaştırmak yerine başlık run'larını yeniden oluştur.
                let _ = &mut cell_style;

                let align = match tb.aligns.get(ci) {
                    Some(Alignment::Center) => AlignmentType::Center,
                    Some(Alignment::Right) => AlignmentType::Right,
                    _ => AlignmentType::Left,
                };

                let items = row_iter.next().unwrap_or_default();
                let p = add_inline_to_paragraph(Paragraph::new().align(align), items);

                let mut cell = TableCell::new()
                    .add_paragraph(p)
                    .width(col_width, WidthType::Dxa);
                if is_header {
                    cell = cell.shading(Shading::new().fill("EAECEF"));
                }
                cells.push(cell);
            }
            let tr = TableRow::new(cells);
            docx_rows.push(tr);
        }

        let table = Table::new(docx_rows)
            .set_grid(vec![col_width; cols])
            .width(col_width * cols, WidthType::Dxa)
            .set_borders(borders);

        let mut d = std::mem::take(&mut self.docx);
        d = d.add_table(table);
        d = d.add_paragraph(Paragraph::new());
        self.docx = d;
    }
}

fn heading_number(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

pub fn markdown_to_docx(markdown: &str) -> Result<Vec<u8>, String> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);

    let parser = Parser::new_ext(markdown, options);
    let mut c = Converter::new();

    // Başlık run'larının başlık stilini alması için: başlık başladığında style.heading ayarlanır.
    for event in parser {
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    if !c.in_table && !c.in_item {
                        // normal paragraf
                    }
                }
                Tag::Heading { level, .. } => {
                    let h = heading_number(level);
                    c.heading = Some(h);
                    c.style.heading = Some(h);
                }
                Tag::BlockQuote(_) => {
                    c.quote_depth += 1;
                    c.style.quote = true;
                }
                Tag::CodeBlock(kind) => {
                    c.code_block = Some(String::new());
                    let _ = kind;
                }
                Tag::List(start) => {
                    let ordered = start.is_some();
                    let num_id = if ordered {
                        let id = c.next_num_id;
                        c.next_num_id += 1;
                        c.docx = std::mem::take(&mut c.docx).add_numbering(Numbering::new(id as usize, 2));
                        id
                    } else {
                        1
                    };
                    c.list_stack.push(ListState {
                        ordered,
                        num_id,
                        counter: 0,
                    });
                }
                Tag::Item => {
                    c.start_item();
                }
                Tag::Table(aligns) => {
                    c.in_table = true;
                    c.table = Some(TableBuilder {
                        aligns,
                        rows: Vec::new(),
                        current_row: Vec::new(),
                        in_head: false,
                    });
                    c.pending.clear();
                }
                Tag::TableHead => {
                    if let Some(tb) = c.table.as_mut() {
                        tb.in_head = true;
                    }
                    c.pending.clear();
                }
                Tag::TableRow => {
                    if let Some(tb) = c.table.as_mut() {
                        tb.current_row.clear();
                    }
                    c.pending.clear();
                }
                Tag::TableCell => {
                    c.pending.clear();
                }
                Tag::Strong => c.style.bold = true,
                Tag::Emphasis => c.style.italic = true,
                Tag::Strikethrough => c.style.strike = true,
                Tag::Link { dest_url, .. } => {
                    c.style.link = Some(dest_url.to_string());
                }
                Tag::Image { dest_url, .. } => {
                    c.in_image = true;
                    c.image_alt.clear();
                    c.image_url = dest_url.to_string();
                }
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph => {
                    if !c.in_table {
                        c.flush_paragraph(false);
                    }
                }
                TagEnd::Heading(_) => {
                    // Başlık paragrafı
                    c.style.heading = None;
                    c.flush_paragraph(false);
                }
                TagEnd::BlockQuote(_) => {
                    c.quote_depth = c.quote_depth.saturating_sub(1);
                    c.style.quote = c.quote_depth > 0;
                }
                TagEnd::CodeBlock => {
                    if let Some(code) = c.code_block.take() {
                        let code = code.strip_suffix('\n').unwrap_or(&code);
                        let lines: Vec<&str> = if code.is_empty() {
                            vec![" "]
                        } else {
                            code.split('\n').collect()
                        };
                        let total = lines.len();
                        for (i, line) in lines.into_iter().enumerate() {
                            let text = if line.is_empty() { " " } else { line };
                            let run = Run::new()
                                .add_text(text)
                                .fonts(RunFonts::new().ascii("Consolas").hi_ansi("Consolas"))
                                .size(20);
                            let mut p = Paragraph::new().add_run(run);
                            if c.quote_depth > 0 {
                                p = p.indent(Some((480 * c.quote_depth) as i32), None, None, None);
                            }
                            // Satır aralığı ve blok görünümü için basit yaklaşım
                            let _ = (i, total);
                            c.docx = std::mem::take(&mut c.docx).add_paragraph(p);
                        }
                    }
                }
                TagEnd::List(_) => {
                    c.list_stack.pop();
                }
                TagEnd::Item => {
                    c.end_item();
                }
                TagEnd::Table => {
                    if let Some(tb) = c.table.take() {
                        c.build_table(tb);
                    }
                    c.in_table = false;
                    c.pending.clear();
                }
                TagEnd::TableHead => {
                    if let Some(tb) = c.table.as_mut() {
                        let row = std::mem::take(&mut tb.current_row);
                        tb.rows.push(row);
                        tb.in_head = false;
                    }
                }
                TagEnd::TableRow => {
                    if let Some(tb) = c.table.as_mut() {
                        let row = std::mem::take(&mut tb.current_row);
                        tb.rows.push(row);
                    }
                }
                TagEnd::TableCell => {
                    let items = std::mem::take(&mut c.pending);
                    if let Some(tb) = c.table.as_mut() {
                        tb.current_row.push(items);
                    }
                }
                TagEnd::Strong => c.style.bold = false,
                TagEnd::Emphasis => c.style.italic = false,
                TagEnd::Strikethrough => c.style.strike = false,
                TagEnd::Link => {
                    c.style.link = None;
                }
                TagEnd::Image => {
                    let alt = if c.image_alt.is_empty() {
                        c.image_url.clone()
                    } else {
                        c.image_alt.clone()
                    };
                    c.in_image = false;
                    let style = RunStyle {
                        italic: true,
                        ..c.style.clone()
                    };
                    let run = style.make_run(&format!("[Görsel: {}]", alt));
                    c.pending.push(InlineItem::Run(run));
                    c.item_has_content = true;
                }
                _ => {}
            },
            Event::Text(text) => {
                if c.code_block.is_some() {
                    if let Some(cb) = c.code_block.as_mut() {
                        cb.push_str(&text);
                    }
                } else {
                    c.push_text(&text);
                }
            }
            Event::Code(text) => {
                let style = RunStyle {
                    code: true,
                    ..c.style.clone()
                };
                let run = style.make_run(&text);
                if let Some(url) = &c.style.link {
                    c.pending.push(InlineItem::Link(url.clone(), run));
                } else {
                    c.pending.push(InlineItem::Run(run));
                }
                c.item_has_content = true;
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                if html.trim().eq_ignore_ascii_case("<br>")
                    || html.trim().eq_ignore_ascii_case("<br/>")
                    || html.trim().eq_ignore_ascii_case("<br />")
                {
                    c.pending
                        .push(InlineItem::Run(Run::new().add_break(BreakType::TextWrapping)));
                }
            }
            Event::TaskListMarker(checked) => {
                let glyph = if checked { "☑ " } else { "☐ " };
                c.push_text(glyph);
            }
            Event::SoftBreak => {
                if c.code_block.is_some() {
                    if let Some(cb) = c.code_block.as_mut() {
                        cb.push('\n');
                    }
                } else {
                    c.push_text(" ");
                }
            }
            Event::HardBreak => {
                if c.code_block.is_some() {
                    if let Some(cb) = c.code_block.as_mut() {
                        cb.push('\n');
                    }
                } else {
                    c.pending
                        .push(InlineItem::Run(Run::new().add_break(BreakType::TextWrapping)));
                }
            }
            Event::Rule => {
                let run = Run::new()
                    .add_text("────────────────────────────")
                    .color(BORDER_COLOR);
                c.docx = std::mem::take(&mut c.docx).add_paragraph(Paragraph::new().add_run(run));
            }
            _ => {}
        }
    }

    // Kapanmamış paragraf varsa yaz
    if !c.pending.is_empty() {
        c.flush_paragraph(false);
    }

    let mut cursor = Cursor::new(Vec::new());
    let docx = std::mem::take(&mut c.docx);
    docx.build()
        .pack(&mut cursor)
        .map_err(|e| format!("DOCX paketlenemedi: {}", e))?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_docx_with_turkish_content() {
        let md = "# Başlık\n\nMerhaba **dünya**, *italik* ve `kod`.\n\n- madde bir\n- madde iki\n\n1. sıralı\n2. liste\n\n- [x] görev\n\n> alıntı\n\n```rust\nfn main() {}\n```\n\n| A | B |\n|---|:-:|\n| 1 | 2 |\n\n---\n\n[bağlantı](https://example.com)\n\n![görsel](x.png)\n";
        let bytes = markdown_to_docx(md).expect("docx üretilmeli");
        assert!(bytes.starts_with(b"PK"), "geçerli bir zip olmalı");
        assert!(bytes.len() > 2000);
        let raw = String::from_utf8_lossy(&bytes);
        assert!(raw.contains("word/document.xml"));
    }

    #[test]
    fn exports_empty_docx() {
        let bytes = markdown_to_docx("").expect("boş docx üretilmeli");
        assert!(bytes.starts_with(b"PK"));
    }
}
