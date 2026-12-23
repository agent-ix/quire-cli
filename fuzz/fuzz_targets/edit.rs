//! The writeback behind `quire edit --heading`: a successful edit replaces one
//! run of bytes, right after a heading line that holds the query, and keeps
//! every byte before and after it.
//!
//! Input: the document, a NUL byte, one byte that picks the section.
//!
//! Left out, a known defect (PLAT-2550): a leading `---` block that is not a
//! YAML mapping.
#![no_main]

use libfuzzer_sys::fuzz_target;
use quire_rs::{
    extract_frontmatter, parse_document, update_section, FrontmatterStatus, QuireSection,
};

const NEW: &str = "\u{1}REPLACEMENT\u{1}\n";

fn headings<'a>(sections: &'a [QuireSection], into: &mut Vec<&'a str>) {
    for section in sections {
        into.push(&section.heading);
        headings(&section.children, into);
    }
}

fn known_defect(raw: &str) -> bool {
    let text = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    let Some(rest) = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
    else {
        return false;
    };
    let Some(close) = rest.find("\n---") else {
        return false;
    };
    !rest[..close].trim().is_empty()
        && extract_frontmatter(raw).status != FrontmatterStatus::Present
}

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };
    let Some((raw, pick)) = input.split_once('\0') else {
        return;
    };
    if raw.contains(NEW.trim_end()) || known_defect(raw) {
        return;
    }
    let document = parse_document(raw);
    let mut names = Vec::new();
    headings(&document.sections, &mut names);
    if names.is_empty() {
        return;
    }
    let name = names[usize::from(pick.bytes().next().unwrap_or(0)) % names.len()];
    let Ok(edited) = update_section(&document, name, NEW) else {
        return;
    };

    let at = edited.find(NEW).expect("the replacement is in the result");
    let (mut before, after) = (&edited[..at], &edited[at + NEW.len()..]);
    assert!(raw.ends_with(after), "bytes after the section changed");
    if !raw.starts_with(before) {
        // A heading that ends the document gets its line end first.
        before = before.strip_suffix('\n').expect("bytes before changed");
        assert_eq!(before, raw, "bytes before the section changed");
    }
    assert!(before.len() + after.len() <= raw.len(), "bytes repeated");
    let heading = before.trim_end_matches(['\r', '\n']);
    let heading = heading.rsplit('\n').next().unwrap_or(heading);
    assert!(
        heading.to_lowercase().contains(&name.to_lowercase()),
        "the replaced run does not follow the heading {name:?}: {heading:?}"
    );
});
