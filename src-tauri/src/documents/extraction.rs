use crate::error::{AppError, AppResult};
use quick_xml::{events::Event, Reader};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    io::{Cursor, Read},
    path::Path,
};

const MAX_FILE: usize = 20 * 1024 * 1024;
const MAX_TEXT: usize = 1024 * 1024;
#[derive(Debug, Serialize)]
pub struct Section {
    pub locator: String,
    pub content: String,
}
pub struct Extracted {
    pub name: String,
    pub kind: String,
    pub sha256: String,
    pub size_bytes: usize,
    pub sections: Vec<Section>,
}
fn invalid(error: impl std::fmt::Display) -> AppError {
    AppError::Validation(format!("Document extraction: {error}"))
}

pub fn extract(path: &Path) -> AppResult<Extracted> {
    let file = std::fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(invalid("choose a regular file"));
    }
    let mut bytes = Vec::new();
    file.take((MAX_FILE + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_FILE {
        return Err(invalid("file exceeds 20 MiB"));
    }
    let extension = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let sections=match extension.as_str() {
        "pdf"=>pdf(&bytes)?,
        "docx"=>docx(&bytes)?,
        "txt"|"md"|"markdown"|"csv"|"rs"|"py"|"js"|"jsx"|"ts"|"tsx"|"json"|"yaml"|"yml"|"toml"|"html"|"css"|"go"|"c"|"cpp"|"h"|"java"|"sql"|"log"=>vec![Section{locator:String::new(),content:std::str::from_utf8(&bytes).map_err(|_|invalid("text must use UTF-8"))?.trim_start_matches('\u{feff}').into()}],
        _=>return Err(invalid("supported: PDF, DOCX, UTF-8 TXT, Markdown, CSV and source code; images use the Images panel")),
    };
    if sections.is_empty() || sections.iter().map(|s| s.content.len()).sum::<usize>() > MAX_TEXT {
        return Err(invalid(
            "no extractable text, or extracted text exceeds 1 MiB",
        ));
    }
    for section in &sections {
        super::chunk_text(&section.content, 448, 64)?;
    }
    Ok(Extracted {
        name: path
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap_or("document")
            .chars()
            .take(200)
            .collect(),
        kind: extension,
        sha256: hex::encode(Sha256::digest(&bytes)),
        size_bytes: bytes.len(),
        sections,
    })
}

fn pdf(bytes: &[u8]) -> AppResult<Vec<Section>> {
    if !bytes.starts_with(b"%PDF-") {
        return Err(invalid("invalid PDF header"));
    }
    let doc = lopdf::Document::load_mem_with_options(
        bytes,
        lopdf::LoadOptions {
            max_decompressed_size: Some(4 * MAX_TEXT),
            ..Default::default()
        },
    )
    .map_err(invalid)?;
    if doc.is_encrypted() || doc.was_encrypted() {
        return Err(invalid(
            "encrypted PDFs are unsupported; use a decrypted copy",
        ));
    }
    let pages = doc.get_pages();
    if pages.is_empty() || pages.len() > 500 {
        return Err(invalid("PDF must contain 1–500 pages"));
    }
    let mut sections = Vec::new();
    let mut total = 0;
    for page in pages.keys() {
        let content = doc
            .extract_text_with_limit(&[*page], 4 * MAX_TEXT)
            .map_err(invalid)?;
        if content.trim().is_empty() {
            return Err(invalid(format!("page {page} has no extractable text (scanned/blank page). Import a text-searchable PDF or use Images OCR; no pages were silently skipped")));
        }
        total += content.len();
        if total > MAX_TEXT {
            return Err(invalid("PDF text exceeds 1 MiB"));
        }
        sections.push(Section {
            locator: format!("page {page}"),
            content,
        });
    }
    Ok(sections)
}

fn docx(bytes: &[u8]) -> AppResult<Vec<Section>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;
    if zip.len() > 2000 {
        return Err(invalid("DOCX contains too many archive entries"));
    }
    let file = zip.by_name("word/document.xml").map_err(invalid)?;
    if file.size() > 4 * MAX_TEXT as u64 {
        return Err(invalid("DOCX body XML exceeds 4 MiB"));
    }
    let mut xml = String::new();
    file.take((4 * MAX_TEXT + 1) as u64)
        .read_to_string(&mut xml)?;
    if xml.len() > 4 * MAX_TEXT {
        return Err(invalid("DOCX body XML exceeds 4 MiB"));
    }
    let text = word_text(&xml)?;
    Ok(vec![Section {
        locator: "DOCX body (paragraph/table text)".into(),
        content: text,
    }])
}

fn word_text(xml: &str) -> AppResult<String> {
    let mut reader = Reader::from_str(xml);
    let mut text = String::new();
    let mut in_text = false;
    let mut depth = 0usize;
    loop {
        match reader.read_event().map_err(invalid)? {
            Event::DocType(_) => {
                return Err(invalid("XML document types/entities are not allowed"))
            }
            Event::Start(e) => {
                depth += 1;
                if depth > 100 {
                    return Err(invalid("XML nesting is too deep"));
                }
                if e.local_name().as_ref() == "t" {
                    in_text = true;
                }
            }
            Event::End(e) => {
                depth = depth.saturating_sub(1);
                match e.local_name().as_ref() {
                    "t" => in_text = false,
                    "p" | "tr" => text.push('\n'),
                    "tc" => text.push('\t'),
                    _ => {}
                }
            }
            Event::Empty(e) => match e.local_name().as_ref() {
                "tab" => text.push('\t'),
                "br" | "cr" => text.push('\n'),
                _ => {}
            },
            Event::Text(e) if in_text => text.push_str(&e),
            Event::GeneralRef(e) if in_text => {
                let entity = e.as_ref();
                let escaped = format!("&{entity};");
                text.push_str(&quick_xml::escape::unescape(&escaped).map_err(invalid)?);
            }
            Event::CData(e) if in_text => text.push_str(&e),
            Event::Eof => break,
            _ => {}
        }
        if text.len() > MAX_TEXT {
            return Err(invalid("DOCX text exceeds 1 MiB"));
        }
    }
    if depth != 0 {
        return Err(invalid("incomplete DOCX XML"));
    }
    Ok(text)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn docx_paragraphs_tables_entities_and_limits() {
        let xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Atlas &amp; 東京</w:t><w:tab/><w:t>2048</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:r><w:t>Budget</w:t></w:r></w:p></w:tc></w:tr></w:tbl></w:body></w:document>"#;
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        archive
            .start_file(
                "word/document.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        archive.write_all(xml.as_bytes()).unwrap();
        let bytes = archive.finish().unwrap().into_inner();
        let result = docx(&bytes).unwrap();
        assert!(result[0].content.contains("Atlas & 東京\t2048\n"));
        assert!(result[0].content.contains("Budget"));
        assert!(word_text("<!DOCTYPE x [<!ENTITY e SYSTEM 'file:///secret'>]><t>&e;</t>").is_err());
        assert!(word_text("<document><t>unfinished").is_err());
        assert!(docx(b"not a zip").is_err());
        assert!(word_text(&format!("<t>{}</t>", "x".repeat(MAX_TEXT + 1))).is_err());
    }
    pub fn pdf_fixture(path: &Path) {
        use lopdf::{dictionary, Object, Stream};
        let mut doc = lopdf::Document::with_version("1.5");
        let pages = doc.new_object_id();
        let font =
            doc.add_object(dictionary! {"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica"});
        let resources = doc.add_object(dictionary! {"Font"=>dictionary!{"F1"=>font}});
        let mut kids = Vec::new();
        for line in [
            "Atlas launch date is October 24, 2048.",
            "The backup launch code is ORCHID-72.",
        ] {
            let stream = doc.add_object(Stream::new(
                dictionary! {},
                format!("BT /F1 12 Tf 50 700 Td ({line}) Tj ET").into_bytes(),
            ));
            let page=doc.add_object(dictionary!{"Type"=>"Page","Parent"=>pages,"Contents"=>stream,"Resources"=>resources,"MediaBox"=>vec![0.into(),0.into(),600.into(),800.into()]});
            kids.push(Object::Reference(page));
        }
        doc.objects.insert(
            pages,
            dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>2}.into(),
        );
        let root = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages});
        doc.trailer.set("Root", root);
        doc.save(path).unwrap();
    }
    #[test]
    fn pdf_pages_are_citable_and_malformed_inputs_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("report.pdf");
        pdf_fixture(&path);
        let result = extract(&path).unwrap();
        assert_eq!(result.sections.len(), 2);
        assert_eq!(result.sections[1].locator, "page 2");
        assert!(result.sections[1].content.contains("ORCHID-72"));
        assert!(pdf(b"not PDF").is_err());
        assert!(pdf(b"%PDF-1.7\nbroken").is_err());
    }
}
