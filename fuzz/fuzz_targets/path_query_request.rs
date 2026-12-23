//! The request reader behind `quire relations --path-query`: a request is
//! closed (FR-103), so an accepted one is a JSON object of the v1 schema with
//! no other top-level member, and reading it twice gives the same request.
#![no_main]

use libfuzzer_sys::fuzz_target;
use quire_rs::path_query::PathQueryRequest;

const MEMBERS: [&str; 9] = [
    "schema", "policy", "members", "scope", "as_of", "seeds", "steps", "limits", "evidence",
];

fuzz_target!(|data: &[u8]| {
    let Ok(request) = PathQueryRequest::from_json(data) else {
        return;
    };
    assert_eq!(PathQueryRequest::from_json(data).ok(), Some(request));
    let value: serde_json::Value = serde_json::from_slice(data).expect("accepted bytes are JSON");
    let object = value.as_object().expect("accepted request is an object");
    assert_eq!(object["schema"], "quire.path-query/v1");
    for key in object.keys() {
        assert!(MEMBERS.contains(&key.as_str()), "unknown member {key:?}");
    }
    for key in ["members", "seeds"] {
        assert!(
            object[key].as_array().is_some_and(|a| !a.is_empty()),
            "{key} is empty"
        );
    }
});
