//! Property tests of `quire edit` (FR-012): a successful edit changes the named
//! section or block and no other byte. Documents are built from parts, so the
//! expected output is put together without reading quire's answer.

mod common;

use std::fs;

use ix_trace_rs::trace;
use proptest::prelude::*;
use proptest::test_runner::Config;

/// What stands before the title.
#[derive(Debug, Clone)]
enum Front {
    None,
    /// A YAML mapping, or a `---` pair with nothing between.
    Mapping(Vec<String>),
    /// A `---` block that is not a YAML mapping.
    NotMapping(Vec<String>),
}

#[derive(Debug, Clone)]
struct Section {
    level: usize,
    word: String,
    body: Vec<String>,
}

#[derive(Debug, Clone)]
struct Document {
    bom: bool,
    front: Front,
    sections: Vec<Section>,
    eol: &'static str,
    final_eol: bool,
}

/// Lines that open no heading, fence, HTML block or `---` underline.
fn line() -> impl Strategy<Value = String> {
    "([A-Za-zé][A-Za-z0-9 é→.,:;!?()*_#=|-]{0,30})?"
}

fn lines() -> impl Strategy<Value = Vec<String>> {
    prop::collection::vec(line(), 0..5)
}

fn eol() -> impl Strategy<Value = &'static str> {
    prop_oneof![Just("\n"), Just("\r\n")]
}

fn mapping_front() -> impl Strategy<Value = Front> {
    prop_oneof![
        Just(Front::None),
        Just(Front::Mapping(vec![])),
        "[a-z]{1,8}"
            .prop_map(|v| Front::Mapping(vec!["id: FR-1".to_owned(), format!("title: {v}")])),
    ]
}

fn not_mapping_front() -> impl Strategy<Value = Front> {
    prop_oneof![
        Just("- item"),
        Just("just text"),
        Just("null"),
        Just("# a comment"),
        Just("key: [unterminated"),
    ]
    .prop_map(|body| Front::NotMapping(vec![body.to_owned()]))
}

fn document(front: impl Strategy<Value = Front>) -> impl Strategy<Value = Document> {
    let section = (2usize..=3, "[a-z]{1,8}", lines()).prop_map(|(level, word, body)| Section {
        level,
        word,
        body,
    });
    (
        any::<bool>(),
        front,
        prop::collection::vec(section, 1..5),
        eol(),
        any::<bool>(),
    )
        .prop_map(|(bom, front, sections, eol, final_eol)| Document {
            bom,
            front,
            sections,
            eol,
            final_eol,
        })
}

struct Built {
    text: String,
    /// Per section: start of its heading line, start of its body, end of body.
    spans: Vec<(usize, usize, usize)>,
}

fn heading(index: usize, section: &Section) -> String {
    format!(
        "{} S{index} {} {{#blk-{index}}}",
        "#".repeat(section.level),
        section.word
    )
}

fn build(document: &Document) -> Built {
    let mut lines: Vec<String> = Vec::new();
    if let Front::Mapping(body) | Front::NotMapping(body) = &document.front {
        lines.push("---".to_owned());
        lines.extend(body.iter().cloned());
        lines.push("---".to_owned());
    }
    lines.push("# Title".to_owned());
    lines.push(String::new());
    // Index of each heading line.
    let mut headings = Vec::new();
    for (index, section) in document.sections.iter().enumerate() {
        headings.push(lines.len());
        lines.push(heading(index, section));
        lines.extend(section.body.iter().cloned());
    }

    let mut text = String::new();
    if document.bom {
        text.push('\u{FEFF}');
    }
    let mut starts = Vec::new();
    for (number, line) in lines.iter().enumerate() {
        starts.push(text.len());
        text.push_str(line);
        if document.final_eol || number + 1 < lines.len() {
            text.push_str(document.eol);
        }
    }
    let spans = headings
        .iter()
        .enumerate()
        .map(|(index, &line)| {
            let body = starts.get(line + 1).copied().unwrap_or(text.len());
            let end = headings
                .get(index + 1)
                .map_or(text.len(), |&next| starts[next]);
            (starts[line], body, end)
        })
        .collect();
    Built { text, spans }
}

/// Runs `quire edit` and returns the updated document.
fn edit(document: &str, selector: [&str; 2], content: &str) -> String {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("doc.md");
    let replacement = dir.path().join("content.md");
    fs::write(&path, document).expect("write document");
    fs::write(&replacement, content).expect("write content");
    let output = common::quire()
        .arg("edit")
        .arg(&path)
        .args(selector)
        .arg("--content")
        .arg(&replacement)
        .output()
        .expect("run quire edit");
    assert_eq!(
        output.status.code(),
        Some(0),
        "edit of {document:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("UTF-8 output")
}

/// `content` as lines that are each terminated.
fn terminated(lines: &[String], eol: &str) -> String {
    lines.iter().map(|line| format!("{line}{eol}")).collect()
}

fn check_heading_edit(
    document: &Document,
    pick: prop::sample::Index,
    content: &str,
) -> Result<(), TestCaseError> {
    let built = build(document);
    let index = pick.index(document.sections.len());
    let (_, body, end) = built.spans[index];
    let name = format!("S{index} {}", document.sections[index].word);

    let actual = edit(&built.text, ["--heading", &name], content);

    let before = &built.text[..body];
    // A heading that ends the document has no line end of its own.
    let separator = if content.is_empty() || before.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let expected = format!("{before}{separator}{content}{}", &built.text[end..]);
    prop_assert_eq!(actual, expected, "document {:?}", built.text);
    Ok(())
}

fn check_block_edit(
    document: &Document,
    pick: prop::sample::Index,
    body_lines: &[String],
) -> Result<(), TestCaseError> {
    let built = build(document);
    let index = pick.index(document.sections.len());
    let (start, _, end) = built.spans[index];
    let mut block = vec![format!("## Replaced {{#blk-{index}}}")];
    block.extend_from_slice(body_lines);
    let content = terminated(&block, document.eol);

    let actual = edit(
        &built.text,
        ["--block-id", &format!("blk-{index}")],
        &content,
    );

    let expected = format!("{}{content}{}", &built.text[..start], &built.text[end..]);
    prop_assert_eq!(actual, expected, "document {:?}", built.text);
    Ok(())
}

fn config() -> Config {
    Config {
        cases: 256,
        failure_persistence: None,
        ..Config::default()
    }
}

#[trace("FR-012-AC-1")]
#[test]
fn an_edit_by_heading_changes_only_that_section() {
    proptest!(config(), |(
        document in document(mapping_front()),
        pick: prop::sample::Index,
        new_lines in lines(),
        new_eol in eol(),
    )| {
        check_heading_edit(&document, pick, &terminated(&new_lines, new_eol))?;
    });
}

#[trace("FR-012-AC-2")]
#[test]
fn an_edit_by_block_id_changes_only_that_block() {
    proptest!(config(), |(
        document in document(mapping_front()),
        pick: prop::sample::Index,
        new_lines in lines(),
    )| {
        check_block_edit(&document, pick, &new_lines)?;
    });
}

// The input class the two tests above leave out: a leading `---` block that is
// not a YAML mapping. A refusal that leaves the document alone would satisfy the
// requirement too; `edit` today accepts and edits another place.
#[trace("FR-012-AC-1")]
#[test]
#[ignore = "PLAT-2550: after a `---` block that is not a mapping, edit changes the wrong section"]
fn an_edit_after_a_block_that_is_not_a_mapping_changes_only_that_section() {
    proptest!(config(), |(
        document in document(not_mapping_front()),
        pick: prop::sample::Index,
        new_lines in lines(),
    )| {
        check_heading_edit(&document, pick, &terminated(&new_lines, document.eol))?;
    });
}
