//! A small JSON Schema (draft 2020-12) checker for the tests (004 T016): enough of the
//! vocabulary for the committed `schemas/*.schema.json` and the contracts' expected schemas, with
//! no new dependency (Principle VIII). Unknown keywords panic, so a schema the checker does not
//! understand can never pass silently. Annotations (`description`, `title`, `format`, `$schema`)
//! are ignored.

#![allow(dead_code)]

use serde_json::Value;

/// Whether `value` is valid against `schema` (a whole schema document, whose `$defs` resolve
/// `#/$defs/...` references).
pub fn is_valid(schema: &Value, value: &Value) -> bool {
    check(schema, schema, value)
}

fn check(root: &Value, schema: &Value, value: &Value) -> bool {
    let Some(obj) = schema.as_object() else {
        return match schema {
            Value::Bool(b) => *b,
            _ => panic!("not a schema: {schema}"),
        };
    };
    for (key, arg) in obj {
        let ok = match key.as_str() {
            "$schema" | "$defs" | "description" | "title" | "format" => true,
            "$ref" => {
                let name = arg
                    .as_str()
                    .and_then(|r| r.strip_prefix("#/$defs/"))
                    .unwrap_or_else(|| panic!("unsupported $ref {arg}"));
                check(root, &root["$defs"][name], value)
            }
            "type" => match arg {
                Value::String(t) => has_type(t, value),
                Value::Array(ts) => ts.iter().any(|t| has_type(t.as_str().unwrap(), value)),
                _ => panic!("bad type {arg}"),
            },
            "properties" => match value.as_object() {
                None => true,
                Some(v) => arg
                    .as_object()
                    .unwrap()
                    .iter()
                    .all(|(k, s)| v.get(k).is_none_or(|x| check(root, s, x))),
            },
            "additionalProperties" => match value.as_object() {
                None => true,
                Some(v) => {
                    let known = obj.get("properties").and_then(Value::as_object);
                    v.iter()
                        .filter(|(k, _)| known.is_none_or(|p| !p.contains_key(*k)))
                        .all(|(_, x)| check(root, arg, x))
                }
            },
            "required" => match value.as_object() {
                None => true,
                Some(v) => arg
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|k| v.contains_key(k.as_str().unwrap())),
            },
            "items" => match value.as_array() {
                None => true,
                Some(items) => items.iter().all(|x| check(root, arg, x)),
            },
            "anyOf" => arg
                .as_array()
                .unwrap()
                .iter()
                .any(|s| check(root, s, value)),
            "allOf" => arg
                .as_array()
                .unwrap()
                .iter()
                .all(|s| check(root, s, value)),
            "oneOf" => {
                arg.as_array()
                    .unwrap()
                    .iter()
                    .filter(|s| check(root, s, value))
                    .count()
                    == 1
            }
            "enum" => arg.as_array().unwrap().contains(value),
            "const" => arg == value,
            "minimum" => value.as_f64().is_none_or(|v| v >= arg.as_f64().unwrap()),
            "maximum" => value.as_f64().is_none_or(|v| v <= arg.as_f64().unwrap()),
            "minLength" => value
                .as_str()
                .is_none_or(|s| s.chars().count() as u64 >= arg.as_u64().unwrap()),
            "minItems" => value
                .as_array()
                .is_none_or(|a| a.len() as u64 >= arg.as_u64().unwrap()),
            other => panic!("schema_check does not support the keyword `{other}`"),
        };
        if !ok {
            return false;
        }
    }
    true
}

fn has_type(t: &str, v: &Value) -> bool {
    match t {
        "object" => v.is_object(),
        "array" => v.is_array(),
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        "number" => v.is_number(),
        "integer" => v.is_i64() || v.is_u64(),
        _ => panic!("unknown type {t}"),
    }
}
