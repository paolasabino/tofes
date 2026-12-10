//! Lê o texto de um relatório de vistoria da VISA (copiado do PDF) e separa os itens:
//! exigências numeradas (A = encontrado, B = adequação solicitada), recomendações para
//! o consultório odontológico e documentos solicitados.
//!
//! O resultado é um ponto de partida: a GAB revisa e corrige os itens na tela.

use regex::Regex;
use sqlx::types::chrono::NaiveDate;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedItem {
    pub kind: &'static str,
    pub number: String,
    pub finding: String,
    pub requirement: String,
}

#[derive(Debug, Default)]
pub struct ParsedReport {
    pub inspection_date: Option<NaiveDate>,
    pub inspectors: Option<String>,
    pub items: Vec<ParsedItem>,
}

static ITEM_START: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d{1,3})(?:\s+([AB]\s*\).*))?$").unwrap());
static AB_MARK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|\s)([AB])\s*\)\s*[;:]?\s*").unwrap());
static DOC_START: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([A-Z])\s*\)\s*(.*)$").unwrap());
static ODONTO_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([A-ZÁÉÍÓÚÂÊÔÃÕÇ][\p{L}\-]+(?: [\p{L}\-]+){0,3})\s*:\s*(.*)$").unwrap()
});
static DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)data da vistoria\s*:\s*(\d{2})/(\d{2})/(\d{4})").unwrap()
});
static INSPECTORS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)fiscais sanit[áa]rios\s*:\s*(.+)").unwrap());

fn upper(s: &str) -> String {
    s.to_uppercase()
}

fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn parse_report(text: &str) -> ParsedReport {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    let mut out = ParsedReport::default();
    if let Some(c) = DATE.captures(text) {
        out.inspection_date = NaiveDate::from_ymd_opt(
            c[3].parse().unwrap_or(0),
            c[2].parse().unwrap_or(0),
            c[1].parse().unwrap_or(0),
        );
    }
    if let Some(c) = INSPECTORS.captures(text) {
        out.inspectors = Some(clean(&c[1]));
    }

    let find = |from: usize, pred: &dyn Fn(&str) -> bool| -> Option<usize> {
        (from..lines.len()).find(|&i| pred(&upper(lines[i])))
    };

    let items_start = find(0, &|l| l.contains("DESCRIÇÃO DOS ITENS"))
        .map(|i| i + 1)
        .unwrap_or(0);
    let odonto_start = find(items_start, &|l| l.contains("RECOMENDAÇÕES PARA O CONSULTÓRIO"));
    let docs_start = find(items_start, &|l| {
        l.contains("ENCAMINHAR") && (l.contains("CÓPIAS") || l.contains("DOCUMENTOS"))
    });
    let closing = |l: &str| {
        l.contains("REALIZAR AS MELHORIAS")
            || l.contains("ENCAMINHAR PLANO")
            || l.starts_with("LEGISLAÇÃO")
            || l.starts_with("FISCAIS SANIT")
            || (l.contains("ENCAMINHAR") && (l.contains("CÓPIAS") || l.contains("DOCUMENTOS")))
    };

    let items_end = [odonto_start, find(items_start, &closing)]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(lines.len());
    out.items.extend(parse_requirements(&lines[items_start..items_end]));

    if let Some(start) = odonto_start {
        let end = find(start + 1, &closing).unwrap_or(lines.len());
        out.items.extend(parse_odonto(&lines[start + 1..end]));
    }

    if let Some(start) = docs_start {
        let end = find(start + 1, &|l| {
            l.contains("ENCAMINHAR PLANO") || l.starts_with("PRAZO") || l.starts_with("LEGISLAÇÃO")
        })
        .unwrap_or(lines.len());
        out.items.extend(parse_documents(&lines[start + 1..end]));
    }

    out
}

/// Exigências numeradas: "1", "A) ...", "B) ...", "2", ...
fn parse_requirements(lines: &[&str]) -> Vec<ParsedItem> {
    let mut raw: Vec<(String, String)> = Vec::new(); // (número, texto)
    let mut orphan = String::new(); // texto antes do primeiro número
    for line in lines {
        if let Some(c) = ITEM_START.captures(line) {
            let n: u32 = c[1].parse().unwrap_or(0);
            let expected = raw
                .last()
                .and_then(|(num, _)| num.parse::<u32>().ok())
                .map(|last| last + 1);
            if expected.is_none_or(|e| e == n) {
                let rest = c.get(2).map(|m| m.as_str()).unwrap_or("");
                raw.push((n.to_string(), format!("{} {}", std::mem::take(&mut orphan), rest)));
                continue;
            }
        }
        match raw.last_mut() {
            Some((_, text)) => {
                text.push(' ');
                text.push_str(line);
            }
            None => {
                orphan.push(' ');
                orphan.push_str(line);
            }
        }
    }

    let mut items: Vec<ParsedItem> = Vec::new();
    let mut carry: Option<String> = None; // "A)" que o PDF colocou antes do número
    for (number, text) in raw {
        let segments = split_ab(&text);
        let mut finding = carry.take().unwrap_or_default();
        let mut requirement = String::new();
        let mut loose = String::new();
        for (mark, seg) in segments {
            match mark {
                Some('A') if requirement.is_empty() && finding.is_empty() => finding = seg,
                Some('A') if !requirement.is_empty() => carry = Some(seg),
                Some('A') => finding = format!("{finding} {seg}"),
                Some(_) if requirement.is_empty() => requirement = seg,
                Some(_) => requirement = format!("{requirement} {seg}"),
                None => loose = seg,
            }
        }
        if finding.is_empty() {
            finding = loose;
        }
        items.push(ParsedItem {
            kind: "exigencia",
            number,
            finding: clean(&finding),
            requirement: clean(&requirement),
        });
    }
    items
}

/// Divide o texto nos marcadores "A)" e "B)", em ordem. Texto antes do primeiro
/// marcador vem com `None`.
fn split_ab(text: &str) -> Vec<(Option<char>, String)> {
    let mut out = Vec::new();
    let mut last_end = 0;
    let mut last_mark: Option<char> = None;
    for c in AB_MARK.captures_iter(text) {
        let m = c.get(0).unwrap();
        let before = text[last_end..m.start()].trim();
        if !before.is_empty() || last_mark.is_some() {
            out.push((last_mark, before.to_string()));
        }
        last_mark = c[1].chars().next();
        last_end = m.end();
    }
    let tail = text[last_end..].trim();
    if !tail.is_empty() || last_mark.is_some() {
        out.push((last_mark, tail.to_string()));
    }
    out
}

/// Recomendações do consultório odontológico: "Rótulo: texto ..."
fn parse_odonto(lines: &[&str]) -> Vec<ParsedItem> {
    let mut items: Vec<ParsedItem> = Vec::new();
    for line in lines {
        if let Some(c) = ODONTO_LABEL.captures(line) {
            items.push(ParsedItem {
                kind: "odontologia",
                number: c[1].trim().to_string(),
                finding: c[2].to_string(),
                requirement: String::new(),
            });
        } else if let Some(last) = items.last_mut() {
            last.finding.push(' ');
            last.finding.push_str(line);
        }
    }
    for it in &mut items {
        it.finding = clean(&it.finding);
    }
    items
}

/// Documentos solicitados: "A) CONTROLE DE VETORES ...", "B) ..."
fn parse_documents(lines: &[&str]) -> Vec<ParsedItem> {
    let mut items: Vec<ParsedItem> = Vec::new();
    for line in lines {
        if let Some(c) = DOC_START.captures(line) {
            items.push(ParsedItem {
                kind: "documento",
                number: c[1].to_string(),
                finding: c[2].to_string(),
                requirement: String::new(),
            });
        } else if let Some(last) = items.last_mut() {
            last.finding.push(' ');
            last.finding.push_str(line);
        }
    }
    for it in &mut items {
        it.finding = clean(it.finding.trim_end_matches([';', '.']));
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    const EFAPI: &str = "ESTADO DE SANTA CATARINA MUNICÍPIO DE CHAPECÓ SECRETARIA DE SAÚDE VIGILÂNCIA EM SAÚDE
RELATÓRIO CSF EFAPI
Data da vistoria: 30/10/2026
Item Descrição dos itens encontrados (A) e solicitações de adequação (B)
1
A) PRESENÇA DE PRODUTOS E/OU INSUMOS VENCIDOS, EXEMPLO: PAPEL GRAU CIRÚRGICO ROLO PARA
ESTERILIZAÇÃO E POMADA.
B) REALIZAR A CONFERÊNCIA DOS PRODUTOS E INSUMOS E RETIRAR DE USO ANTES DO VENCIMENTO.
2
A) VERIFICADO QUE O ABRIGO EXTERNO DE RESÍDUOS NÃO POSSUI RECIPIENTE ROSQUEÁVEL PARA
RESÍDUOS.
B) MANTER O ABRIGO EXTERNO DE RESÍDUOS COM BOMBONAS PARA DEPÓSITO DE LIXO.
3
A)PRESENÇA DE EQUIPAMENTOS SEM A CALIBRAÇÃO OU MANUTENÇÃO PREVENTIVA/CORRETIVA
B) REALIZAR A MANUTENÇÃO E CALIBRAÇÃO PREVENTIVA/CORRETIVA DE TODOS OS EQUIPAMENTOS
UTILIZADOS NA ASSISTÊNCIA.
4 A) PRESENÇA DE CAIXAS DE PAPELÃO DA CENTRAL DE MATERIAL ESTERILIZADO (CME).
B) PROVIDENCIAR A RETIRADA DAS CAIXAS DE PAPELÃO DA CME
SEGUEM AS RECOMENDAÇÕES PARA O CONSULTÓRIO ODONTOLÓGICO DA RDC 1002/2025:
Esterilização: O monitoramento da esterilização deve ser realizado em pacote teste.
Todos os pacotes devem ser identificados.
Lavatórios: As salas de atendimento devem dispor de lavatório com água corrente, de uso exclusivo para
higienização das mãos.
REALIZAR AS MELHORIAS CONFORME PRAZO DE VIGÊNCIA DA NORMA
ENCAMINHAR OS SEGUINTES CÓPIAS DOS DOCUMENTOS ATUALIZADOS:
A)CONTROLE DE VETORES E PRAGAS;
B) LIMPEZA DA CAIXA DE ÁGUA;
C) PMOC (REGISTRO DE HIGIENIZAÇÃO DOS APARELHOS DE AR CONDICIONADO);
ENCAMINHAR PLANO DE AÇÃO DAS EXIGÊNCIAS DESCRITAS E FOTOS DAS MELHORIAS REALIZADAS.
PRAZO 20 DIAS A PARTIR DO RECEBIMENTO DESTE DOCUMENTO.
Fiscais sanitários: Josiane Dalpiaz e Vinicius Ornelas Rosa
Chapecó, 30/10/2026.";

    #[test]
    fn reads_efapi() {
        let r = parse_report(EFAPI);
        assert_eq!(r.inspection_date, NaiveDate::from_ymd_opt(2026, 10, 30));
        assert_eq!(r.inspectors.as_deref(), Some("Josiane Dalpiaz e Vinicius Ornelas Rosa"));

        let req: Vec<_> = r.items.iter().filter(|i| i.kind == "exigencia").collect();
        assert_eq!(req.len(), 4);
        assert_eq!(req[0].number, "1");
        assert!(req[0].finding.starts_with("PRESENÇA DE PRODUTOS"));
        assert!(req[0].finding.ends_with("ESTERILIZAÇÃO E POMADA."));
        assert!(req[0].requirement.starts_with("REALIZAR A CONFERÊNCIA"));
        assert!(req[2].finding.starts_with("PRESENÇA DE EQUIPAMENTOS"));
        assert!(req[3].finding.starts_with("PRESENÇA DE CAIXAS"));

        let odonto: Vec<_> = r.items.iter().filter(|i| i.kind == "odontologia").collect();
        assert_eq!(odonto.len(), 2);
        assert_eq!(odonto[0].number, "Esterilização");
        assert!(odonto[0].finding.ends_with("devem ser identificados."));
        assert_eq!(odonto[1].number, "Lavatórios");

        let docs: Vec<_> = r.items.iter().filter(|i| i.kind == "documento").collect();
        assert_eq!(docs.len(), 3);
        assert_eq!(docs[0].finding, "CONTROLE DE VETORES E PRAGAS");
        assert_eq!(docs[2].number, "C");
    }

    #[test]
    fn moves_a_part_printed_before_its_number() {
        // No PDF do Belvedere, o "A)" do item 4 aparece antes do número 4.
        let text = "Item Descrição dos itens encontrados (A) e solicitações de adequação (B)
3
A)PRESENÇA DE EQUIPAMENTOS SEM CALIBRAÇÃO
B) REALIZAR A MANUTENÇÃO.
A) ATENTAR-SE PARA A VALIDADE DOS PRODUTOS
4
B) REALIZAR A CONFERÊNCIA DOS PRODUTOS
5
A); AUSÊNCIA DE IDENTIFICAÇÃO NO ABRIGO.
B); PROVIDENCIAR A IDENTIFICAÇÃO.";
        let r = parse_report(text);
        assert_eq!(r.items.len(), 3);
        assert_eq!(r.items[0].requirement, "REALIZAR A MANUTENÇÃO.");
        assert_eq!(r.items[1].finding, "ATENTAR-SE PARA A VALIDADE DOS PRODUTOS");
        assert_eq!(r.items[1].requirement, "REALIZAR A CONFERÊNCIA DOS PRODUTOS");
        assert_eq!(r.items[2].finding, "AUSÊNCIA DE IDENTIFICAÇÃO NO ABRIGO.");
        assert_eq!(r.items[2].requirement, "PROVIDENCIAR A IDENTIFICAÇÃO.");
    }

    #[test]
    fn numbers_inside_text_do_not_start_items() {
        let text = "1
A) AUTOCLAVES
B) ESPAÇAMENTO DE
3
METROS
2
A) OUTRO
B) AJUSTE";
        let r = parse_report(text);
        assert_eq!(r.items.len(), 2);
        assert!(r.items[0].requirement.contains("3 METROS"));
    }
}
