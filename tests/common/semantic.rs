//! The input of a semantic extraction: a `process` document in one repository
//! whose step names a receiving role in another, and the two modules they are
//! read with.

use std::path::Path;

use serde_json::json;

/// Writes the two repositories and two modules; `document` is the process
/// document under `source/spec`, whose one step names `receiver`.
pub fn write(
    source: &Path,
    roles: &Path,
    module: &Path,
    provider: &Path,
    document: &Path,
    receiver: &str,
) {
    for dir in [
        source.join("spec"),
        roles.join("spec"),
        module.join("schemas"),
        provider.to_path_buf(),
    ] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(
        module.join("manifest.yaml"),
        r#"manifest_version: 1.0.0
name: workflow-module
version: 0.1.0
semantic:
  contract_version: 1.0.0
  package: example/module-owner
  exports: [process]
  imports: {example/roles: 0.1.0}
  import_types: {example/roles: [RoleSpec, principal]}
  mappings: [record-sections]
  targets: [json-schema, markdown]
edge_types:
  receiver: {description: Receiving role, category: behavioral}
object_types:
- name: process
  allowed_links:
    receiver: [RoleSpec]
  data_schema:
    schema: schemas/Process.json
  body_extraction:
    yield_pattern:
      match:
        steps:
          from: table_row
          under_section: Steps
          required: false
          assert:
            columns: [Step, Kind, Receiver, Description]
            optional_columns: [Receiver, Description]
"#,
    )
    .unwrap();
    std::fs::write(
        provider.join("manifest.yaml"),
        r#"manifest_version: 1.0.0
name: role-module
version: 0.1.0
semantic:
  contract_version: 1.0.0
  package: example/roles
  exports: [RoleSpec, principal]
  mappings: []
  targets: [json-schema, markdown]
artifact_types:
- name: RoleSpec
  body_extraction:
    yield_pattern:
      match:
        id: {from: frontmatter_field, path: [id]}
object_types:
- name: principal
  body_extraction:
    yield_pattern:
      match:
        id: {from: frontmatter_field, path: [id]}
"#,
    )
    .unwrap();
    std::fs::write(module.join("schemas/Process.json"), json!({
            "$schema":"https://json-schema.org/draft/2020-12/schema",
            "$id":"https://example.test/Process.json", "type":"object",
            "properties":{"steps":{"type":"array","items":{"type":"object",
                "properties":{
                    "name":{"type":"string"}, "kind":{"type":"string"},
                    "doc":{"type":"string"},
                    "receiver":{"$ref":"https://schemas.agent-ix.org/semantic-core/0.3.3/SemanticId.json"}
                }
            }}}
        }).to_string()).unwrap();
    std::fs::write(
        roles.join("spec/ROLE.md"),
        "---\nid: ROLE\ntype: RoleSpec\n---\n# Receiving role\n",
    )
    .unwrap();
    std::fs::write(
        roles.join("spec/PRINCIPAL.md"),
        "---\nid: PRINCIPAL\ntype: principal\nobject: principal\n---\n# Principal\n",
    )
    .unwrap();
    std::fs::write(document, format!("---\nid: HANDOFF\ntype: process\nobject: process\n---\n# Handoff\n\n## Steps\n\n| Step | Kind | Receiver | Description |\n|---|---|---|---|\n| accept_request | command | {receiver} | Receive the handoff |\n")).unwrap();
}
