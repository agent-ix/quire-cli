//! The decisions of the container rehearsal (FR-047-AC-16).

use ix_trace_rs::trace;
use quire_qualify::selftest_container::{failed_tests, require_noticed, seed};
use serde_json::json;

#[trace("FR-047-AC-16")]
#[test]
fn a_fault_is_seeded_only_where_the_program_holds_the_text() {
    let mut bytes = *b"xx abc abc";
    assert_eq!(seed(&mut bytes, "abc", "abd").expect("two places"), 2);
    assert_eq!(&bytes, b"xx abd abd");
    assert!(seed(&mut bytes, "abc", "abd").is_err());
    assert!(seed(&mut bytes, "abd", "ab").is_err());
}

#[trace("FR-047-AC-16")]
#[test]
fn a_record_that_leaves_out_a_test_is_refused() {
    let record = json!({"toolVersion": "quire 1.2.3", "results": [
        {"id": "a", "status": "pass"}, {"id": "b", "status": "fail"}]});
    assert_eq!(
        failed_tests(&record, "quire 1.2.3", &["a", "b"]).expect("a full record"),
        ["b"]
    );
    assert!(failed_tests(&record, "quire 1.2.3", &["a", "b", "c"]).is_err());
    assert!(failed_tests(&record, "quire 1.2.4", &["a", "b"]).is_err());
}

#[trace("FR-047-AC-16")]
#[test]
fn only_a_failed_test_that_states_the_seeded_text_has_noticed() {
    let record = |status: &str, detail: &str, stderr: &str| {
        json!({"results": [
            {"id": "a", "status": status, "detail": detail, "stderr": stderr}]})
    };
    assert!(require_noticed(&record("fail", "abd", ""), "a", "abd").is_ok());
    assert!(require_noticed(&record("fail", "", "abd"), "a", "abd").is_ok());
    for status in ["error", "not-executed", "pass"] {
        assert!(require_noticed(&record(status, "abd", "abd"), "a", "abd").is_err());
    }
    assert!(require_noticed(&record("fail", "abc", "abc"), "a", "abd").is_err());
    assert!(require_noticed(&record("fail", "abd", ""), "b", "abd").is_err());
}
