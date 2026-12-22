pub mod docx;
pub mod pdf;

#[cfg(test)]
mod bench {
    use std::time::Instant;

    #[test]
    #[ignore]
    fn measure_parser_throughput() {
        let mut md = String::new();
        for _ in 0..1500 {
            md.push_str("# Başlık\n\nParagraf **kalın** ve *italik* metin, `kod` ve [bağlantı](https://example.com).\n\n");
            md.push_str("| Özellik | Durum |\n| :--- | :--- |\n| A | B |\n\n");
            md.push_str("```rust\nfn main() { println!(\"merhaba\"); }\n```\n\n");
        }
        let mb = md.len() as f64 / 1_000_000.0;

        let t = Instant::now();
        let mut events = 0usize;
        for _ in 0..5 {
            for ev in pulldown_cmark::Parser::new_ext(&md, pulldown_cmark::Options::all()) {
                let _ = &ev;
                events += 1;
            }
        }
        let elapsed = t.elapsed().as_secs_f64() / 5.0;
        println!(
            "pulldown-cmark: {:.2} MB -> {:.2} ms/run, {:.0} MB/s, {} events/run",
            mb,
            elapsed * 1000.0,
            mb / elapsed,
            events / 5
        );

        let t = Instant::now();
        for _ in 0..3 {
            let _ = super::docx::markdown_to_docx(&md).unwrap();
        }
        let d = t.elapsed().as_secs_f64() / 3.0;
        println!("docx export (full): {:.2} ms/run, {:.0} MB/s", d * 1000.0, mb / d);

        let t = Instant::now();
        for _ in 0..3 {
            let _ = super::pdf::markdown_to_pdf(&md).unwrap();
        }
        let p = t.elapsed().as_secs_f64() / 3.0;
        println!("pdf export (full): {:.2} ms/run, {:.0} MB/s", p * 1000.0, mb / p);
    }
}

