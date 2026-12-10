//! Lê o texto de um PDF de relatório da VISA para o mesmo leitor usado no texto colado.
//!
//! A extração padrão do `pdf-extract` põe espaço no meio das palavras quando a fonte
//! informa larguras imprecisas (ex.: "SU BSTITU IÇÃ O"). Aqui as letras de cada página
//! são agrupadas em linhas pela altura, mantidas na ordem em que o PDF as desenhou, e
//! um espaço só entra quando o PDF traz o espaço ou quando o vão entre letras é largo.
//! Vãos muito largos (outra coluna da tabela, como o número do item) viram outra linha.

use pdf_extract::{MediaBox, OutputDev, OutputError, Transform};
use regex::Regex;
use std::sync::LazyLock;

struct Glyph {
    x: f64,
    end: f64,
    y: f64,
    size: f64,
    text: String,
    seq: usize,
}

#[derive(Default)]
struct Collector {
    page_height: f64,
    glyphs: Vec<Glyph>,
    out: String,
}

impl Collector {
    fn flush_page(&mut self) {
        let mut glyphs = std::mem::take(&mut self.glyphs);
        glyphs.sort_by(|a, b| a.y.total_cmp(&b.y));
        let mut lines: Vec<Vec<Glyph>> = Vec::new();
        for g in glyphs {
            match lines.last_mut() {
                Some(line) if (g.y - line[0].y).abs() <= line[0].size.max(g.size) * 0.4 => {
                    line.push(g)
                }
                _ => lines.push(vec![g]),
            }
        }
        for mut line in lines {
            line.sort_by_key(|g| g.seq);
            let mut text = String::new();
            let mut last_end: Option<f64> = None;
            for g in &line {
                if let Some(end) = last_end {
                    let gap = g.x - end;
                    if gap > g.size * 2.0 {
                        self.out.push_str(text.trim());
                        self.out.push('\n');
                        text.clear();
                    } else if gap > g.size * 0.45 && !text.ends_with(' ') && g.text != " " {
                        text.push(' ');
                    }
                }
                text.push_str(&g.text);
                last_end = Some(g.end);
            }
            self.out.push_str(text.trim());
            self.out.push('\n');
        }
        self.out.push('\n');
    }
}

impl OutputDev for Collector {
    fn begin_page(
        &mut self,
        _: u32,
        media_box: &MediaBox,
        _: Option<(f64, f64, f64, f64)>,
    ) -> Result<(), OutputError> {
        self.page_height = media_box.ury - media_box.lly;
        self.glyphs.clear();
        Ok(())
    }
    fn end_page(&mut self) -> Result<(), OutputError> {
        self.flush_page();
        Ok(())
    }
    fn output_character(
        &mut self,
        trm: &Transform,
        width: f64,
        _: f64,
        font_size: f64,
        ch: &str,
    ) -> Result<(), OutputError> {
        let scale = (trm.m11 * trm.m22 - trm.m12 * trm.m21).abs().sqrt();
        let size = (font_size * scale).max(1.0);
        self.glyphs.push(Glyph {
            x: trm.m31,
            end: trm.m31 + width * size,
            y: self.page_height - trm.m32,
            size,
            text: ch.to_string(),
            seq: self.glyphs.len(),
        });
        Ok(())
    }
    fn begin_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}

/// Texto do PDF pronto para `parse_report`. `None` se o arquivo não puder ser lido.
pub fn pdf_text(bytes: &[u8]) -> Option<String> {
    let doc = pdf_extract::Document::load_mem(bytes).ok()?;
    let mut c = Collector::default();
    // O pdf-extract entra em pânico em alguns PDFs malformados.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pdf_extract::output_doc(&doc, &mut c)
    }))
    .ok()?
    .ok()?;
    Some(reorder_item_numbers(&c.out))
}

/// Quantidade de letras e números do texto: perto de zero indica PDF digitalizado.
pub fn has_text(text: &str) -> bool {
    text.chars().filter(|c| c.is_alphanumeric()).count() > 200
}

static NUMBER_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d{1,3})(?:\s+(.*))?$").unwrap());

/// Na tabela de exigências o número do item fica centralizado na altura da célula, então
/// aparece no meio do texto ("A) ...", "3", "B) ..."). Leva cada número para a linha
/// anterior ao "A)" do seu item, como o leitor espera.
///
/// Também tira o que é só diagramação: o número das linhas da tabela que não são
/// exigências (odontologia, documentos) e títulos soltos entre linhas em branco
/// (ex.: "TÉRREO -"), que senão iriam parar no texto do item anterior.
fn reorder_item_numbers(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let blanks_before = |i: usize| lines[..i].iter().rev().take_while(|l| l.is_empty()).count();
    let blank_after = |i: usize| lines.get(i + 1).is_none_or(|l| l.is_empty());

    let mut out: Vec<String> = Vec::new();
    let mut in_items = false;
    let mut expected = 1u32;
    let mut pending_a: Option<usize> = None; // "A)" ainda sem número
    let mut numbered_ahead = false; // o número veio antes do "A)" do item
    for (i, &line) in lines.iter().enumerate() {
        let up = line.to_uppercase();
        if up.contains("DESCRIÇÃO DOS ITENS") {
            in_items = true;
            expected = 1;
            pending_a = None;
            numbered_ahead = false;
            out.push(line.to_string());
            continue;
        }
        if up.contains("RECOMENDAÇÕES PARA O CONSULTÓRIO")
            || up.starts_with("REALIZAR AS MELHORIAS")
            || (up.starts_with("ENCAMINHAR") && (up.contains("CÓPIAS") || up.contains("DOCUMENTOS")))
        {
            in_items = false;
        }
        if !in_items {
            let lone_number = NUMBER_LINE.captures(line).is_some_and(|c| c.get(2).is_none());
            // Depois da primeira tabela, números soltos são só a numeração das linhas.
            if !(lone_number && expected > 1) {
                out.push(line.to_string());
            }
            continue;
        }
        if !line.is_empty()
            && line.chars().count() < 60
            && blanks_before(i) >= 3
            && blank_after(i)
            && !NUMBER_LINE.is_match(line)
        {
            continue; // título solto no meio da tabela
        }
        if let Some(c) = NUMBER_LINE.captures(line)
            && c[1].parse::<u32>().ok() == Some(expected)
        {
            let n = c[1].to_string();
            match pending_a.take() {
                Some(at) => {
                    out.insert(at, n);
                    numbered_ahead = false;
                }
                None => {
                    out.push(n);
                    numbered_ahead = true;
                }
            }
            expected += 1;
            if let Some(rest) = c.get(2) {
                out.push(rest.as_str().to_string());
            }
            continue;
        }
        if starts_with_a(line) {
            if numbered_ahead {
                numbered_ahead = false;
            } else {
                pending_a = Some(out.len());
            }
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

fn starts_with_a(line: &str) -> bool {
    line.strip_prefix('A')
        .is_some_and(|r| r.trim_start().starts_with(')'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_move_before_their_a_line() {
        let text = "Item\nDescrição dos itens encontrados (A)\n\
            A) SISTEMA COM DEFEITO\nODONTOLOGIA);\n1 B) REALIZAR A INSTALAÇÃO\nCONFORTO.\n\
            A) PRESENÇA DE PAREDE\nBANHEIROS);\n2\nB) REALIZAR O REPARO\n\
            A) AUSÊNCIA DE IDENTIFICAÇÃO (RECEPÇÃO E\n3 FARMÁCIA);\nB) INSTALAR DISPOSITIVO\n\
            4\nA) ARMÁRIO SEM TRANCA\nB) PROVIDENCIAR ARMÁRIOS";
        let got = reorder_item_numbers(text);
        let lines: Vec<&str> = got.lines().collect();
        assert_eq!(
            &lines[2..],
            &[
                "1", "A) SISTEMA COM DEFEITO", "ODONTOLOGIA);", "B) REALIZAR A INSTALAÇÃO",
                "CONFORTO.", "2", "A) PRESENÇA DE PAREDE", "BANHEIROS);", "B) REALIZAR O REPARO",
                "3", "A) AUSÊNCIA DE IDENTIFICAÇÃO (RECEPÇÃO E", "FARMÁCIA);",
                "B) INSTALAR DISPOSITIVO", "4", "A) ARMÁRIO SEM TRANCA", "B) PROVIDENCIAR ARMÁRIOS",
            ]
        );
        let parsed = super::super::parser::parse_report(&got);
        assert_eq!(parsed.items.len(), 4);
        assert_eq!(parsed.items[2].finding, "AUSÊNCIA DE IDENTIFICAÇÃO (RECEPÇÃO E FARMÁCIA);");
    }
}

/// Confere a leitura de PDFs reais sem guardá-los no repositório:
/// `TOFES_PDF=caminho.pdf cargo test --features ssr --no-default-features --lib pdf_from_env -- --ignored --nocapture`
#[cfg(test)]
#[test]
#[ignore]
fn pdf_from_env() {
    let path = std::env::var("TOFES_PDF").expect("TOFES_PDF");
    let text = pdf_text(&std::fs::read(path).unwrap()).expect("PDF ilegível");
    let parsed = super::parser::parse_report(&text);
    println!("vistoria: {:?}  fiscais: {:?}", parsed.inspection_date, parsed.inspectors);
    for it in &parsed.items {
        println!("[{}] {} | A: {} | B: {}", it.kind, it.number, it.finding, it.requirement);
    }
}
