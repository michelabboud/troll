use std::collections::BTreeSet;

use serde_json::Value;

fn declared_operations(source: &str) -> BTreeSet<(String, String)> {
    let mut operations = BTreeSet::new();
    for route in source.split(".route(").skip(1) {
        let route = route.trim_start();
        let Some(route) = route.strip_prefix('"') else {
            continue;
        };
        let Some((path, body)) = route.split_once('"') else {
            continue;
        };
        if path != "/healthz" && !path.starts_with("/api/v1/") {
            continue;
        }
        let mut depth = 1;
        let end = body
            .char_indices()
            .find_map(|(index, ch)| {
                match ch {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                (depth == 0).then_some(index)
            })
            .expect("unterminated route declaration");
        for method in ["get", "post", "patch", "delete"] {
            if body[..end].contains(&format!("{method}(")) {
                operations.insert((method.to_owned(), path.to_owned()));
            }
        }
    }
    operations
}

fn verify_references(spec: &Value, value: &Value) {
    match value {
        Value::Object(object) => {
            if let Some(reference) = object.get("$ref") {
                let reference = reference.as_str().unwrap();
                assert!(
                    reference.starts_with("#/"),
                    "external reference {reference}"
                );
                assert!(
                    spec.pointer(&reference[1..]).is_some(),
                    "missing reference {reference}"
                );
            }
            for child in object.values() {
                verify_references(spec, child);
            }
        }
        Value::Array(array) => {
            for child in array {
                verify_references(spec, child);
            }
        }
        _ => {}
    }
}

#[test]
fn openapi_covers_actual_external_routes_and_mutation_credentials() {
    let spec: Value = serde_json::from_str(include_str!("../web/openapi.json")).unwrap();
    for (schema, field) in [("SweepRequest", "leases"), ("SweepResult", "kept")] {
        let protocol = &spec["components"]["schemas"][schema]["properties"][field]["items"]["properties"]
            ["protocol"];
        assert_eq!(protocol["default"], "tcp");
        assert_eq!(protocol["enum"], serde_json::json!(["tcp", "udp"]));
    }
    assert_eq!(spec["openapi"], "3.0.3");
    assert_eq!(spec["info"]["version"], env!("CARGO_PKG_VERSION"));
    verify_references(&spec, &spec);
    let mut actual = declared_operations(include_str!("../src/serve/api.rs"));
    actual.extend(declared_operations(include_str!("../src/serve/parking.rs")));
    let mut documented = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for (path, methods) in spec["paths"].as_object().unwrap() {
        for (method, operation) in methods.as_object().unwrap() {
            documented.insert((method.to_owned(), path.to_owned()));
            assert!(
                ids.insert(operation["operationId"].as_str().unwrap()),
                "duplicate operation ID"
            );
            assert!(
                operation["responses"]
                    .as_object()
                    .unwrap()
                    .keys()
                    .any(|code| code.starts_with('2'))
            );
            if method != "get" {
                assert_eq!(
                    operation["security"][0]["SessionToken"],
                    serde_json::json!([]),
                    "{method} {path}"
                );
                assert!(
                    operation["parameters"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|p| p["name"] == "Origin"
                            && p["in"] == "header"
                            && p["required"] == true),
                    "{method} {path}"
                );
            }
        }
    }
    assert_eq!(
        documented, actual,
        "OpenAPI must match actual external routes; dashboard controls remain private"
    );
}
