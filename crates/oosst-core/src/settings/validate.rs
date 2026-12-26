//! A small JSON Schema validator for the subset `schemars` emits for
//! [`super::Settings`]. It keeps ranges single-sourced (A3): the station and
//! the UI (through WASM) validate against the generated schema instead of
//! re-stating limits in code.
//!
//! Supported: `$ref` (local `$defs`), `anyOf`, `oneOf`, `allOf`, `const`,
//! `enum`, `type`, `minimum`, `maximum`, `exclusiveMinimum`,
//! `exclusiveMaximum`, `minItems`, `maxItems`, `items`, `uniqueItems`,
//! `properties`, `additionalProperties`, `required`, plus the OOSST
//! extensions `x-odd`, `x-format: "color-hex"`, `x-format: "lan-host"` and
//! `x-format: "id"` (`^[a-z0-9_]+$`).

use super::resolve;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Validates `value` against `schema` (which must carry its own `$defs`).
/// Returns one message per violation; paths start with `$`.
pub fn validate_value(schema: &Value, value: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    check(schema, schema, value, "$", &mut errors);
    errors
}

/// Gives back `value` when it agrees with `schema`, else each problem. The
/// value of a client goes through this check before the station parses it
/// (NFR-SEC-003). `.github/codeql/extensions` names this function: CodeQL
/// reports a parse of a client value without it.
pub fn checked(schema: &Value, value: Value) -> Result<Value, Vec<String>> {
    let errors = validate_value(schema, &value);
    if errors.is_empty() {
        Ok(value)
    } else {
        Err(errors)
    }
}

/// Checks the value of a client against the schema of `T` and then parses it
/// (NFR-SEC-003): the arguments of a command, a preset or a target.
///
/// # Errors
///
/// One text for each refused field.
pub fn parse_client_value<T: DeserializeOwned + JsonSchema>(
    value: Value,
) -> Result<T, Vec<String>> {
    let schema = Value::from(schemars::schema_for!(T));
    let value = checked(&schema, value)?;
    serde_json::from_value(value).map_err(|error| vec![error.to_string()])
}

/// As [`validate_value`], for the part `node` of the schema `root`. Each
/// message starts with `path`.
pub(super) fn validate_node(root: &Value, node: &Value, value: &Value, path: &str) -> Vec<String> {
    let mut errors = Vec::new();
    check(root, node, value, path, &mut errors);
    errors
}

fn check(root: &Value, node: &Value, value: &Value, path: &str, errors: &mut Vec<String>) {
    let node = match node {
        Value::Bool(true) => return,
        Value::Bool(false) => {
            errors.push(format!("{path}: no value is allowed here"));
            return;
        }
        other => other,
    };
    if node.get("$ref").is_some() {
        check(root, resolve(root, node), value, path, errors);
    }
    if let Some(options) = node
        .get("anyOf")
        .or_else(|| node.get("oneOf"))
        .and_then(Value::as_array)
    {
        let outcomes = options
            .iter()
            .map(|option| {
                let mut scratch = Vec::new();
                check(root, option, value, path, &mut scratch);
                scratch
            })
            .collect::<Vec<_>>();
        if !outcomes.iter().any(Vec::is_empty) {
            // Report the branch whose type fits (e.g. the object branch of an
            // optional object) so the message names the real violation.
            let type_mismatch = format!("{path}: expected ");
            let fitting = outcomes
                .into_iter()
                .filter(|errs| !errs.iter().any(|e| e.starts_with(&type_mismatch)))
                .collect::<Vec<_>>();
            match <[Vec<String>; 1]>::try_from(fitting) {
                Ok([only]) => errors.extend(only),
                Err(fitting) if fitting.is_empty() => errors.push(format!(
                    "{path}: {} does not match any allowed form",
                    short(value)
                )),
                // More than one form fits, for example `"auto"` or a number
                // of a range: name the problem of each form.
                Err(fitting) => {
                    let prefix = format!("{path}: ");
                    let forms: Vec<String> = fitting
                        .iter()
                        .map(|errs| errs.join("; ").replace(&prefix, ""))
                        .collect();
                    errors.push(format!("{prefix}{}", forms.join(", or ")));
                }
            }
        }
    }
    if let Some(all) = node.get("allOf").and_then(Value::as_array) {
        for part in all {
            check(root, part, value, path, errors);
        }
    }
    if let Some(expected) = node.get("const") {
        if !same(expected, value) {
            errors.push(format!("{path}: must be {expected}"));
        }
    }
    if let Some(allowed) = node.get("enum").and_then(Value::as_array) {
        if !allowed.iter().any(|a| same(a, value)) {
            let list = allowed
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            errors.push(format!("{path}: {} is not one of [{list}]", short(value)));
        }
    }
    if let Some(types) = node.get("type") {
        let ok = match types {
            Value::String(t) => type_matches(t, value),
            Value::Array(list) => list
                .iter()
                .filter_map(Value::as_str)
                .any(|t| type_matches(t, value)),
            _ => true,
        };
        if !ok {
            errors.push(format!("{path}: expected {types}, got {}", short(value)));
            return;
        }
    }
    match value {
        Value::Number(number) => {
            check_number(node, number.as_f64().unwrap_or(f64::NAN), path, errors)
        }
        Value::String(text) => {
            check_length(node, text, path, errors);
            if node.get("x-format").and_then(Value::as_str) == Some("color-hex")
                && !is_hex_color(text)
            {
                errors.push(format!("{path}: `{text}` is not a #rrggbb colour"));
            }
            if node.get("x-format").and_then(Value::as_str) == Some("id")
                && !text
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            {
                errors.push(format!("{path}: `{text}` must match ^[a-z0-9_]+$"));
            }
            if node.get("x-format").and_then(Value::as_str) == Some("lan-host")
                && !is_lan_host(text)
            {
                errors.push(format!(
                    "{path}: `{text}` is not an IPv4 address or host name without a port"
                ));
            }
        }
        Value::Array(items) => check_array(root, node, items, path, errors),
        Value::Object(object) => check_object(root, node, object, path, errors),
        _ => {}
    }
}

fn check_number(node: &Value, number: f64, path: &str, errors: &mut Vec<String>) {
    let bound = |key: &str| node.get(key).and_then(Value::as_f64);
    if let Some(min) = bound("minimum") {
        if number < min {
            errors.push(format!("{path}: {number} is below the minimum {min}"));
        }
    }
    if let Some(max) = bound("maximum") {
        if number > max {
            errors.push(format!("{path}: {number} is above the maximum {max}"));
        }
    }
    if let Some(min) = bound("exclusiveMinimum") {
        if number <= min {
            errors.push(format!("{path}: {number} must be greater than {min}"));
        }
    }
    if let Some(max) = bound("exclusiveMaximum") {
        if number >= max {
            errors.push(format!("{path}: {number} must be less than {max}"));
        }
    }
    if node.get("x-odd") == Some(&Value::Bool(true))
        && (number.fract() != 0.0 || number % 2.0 == 0.0)
    {
        errors.push(format!("{path}: {number} must be an odd integer"));
    }
}

/// `minLength` and `maxLength` count characters, not bytes.
fn check_length(node: &Value, text: &str, path: &str, errors: &mut Vec<String>) {
    let len = text.chars().count() as u64;
    if let Some(min) = node.get("minLength").and_then(Value::as_u64) {
        if len < min {
            errors.push(format!("{path}: needs at least {min} characters"));
        }
    }
    if let Some(max) = node.get("maxLength").and_then(Value::as_u64) {
        if len > max {
            errors.push(format!("{path}: allows at most {max} characters"));
        }
    }
}

fn check_array(root: &Value, node: &Value, items: &[Value], path: &str, errors: &mut Vec<String>) {
    let len = items.len() as u64;
    if let Some(min) = node.get("minItems").and_then(Value::as_u64) {
        if len < min {
            errors.push(format!("{path}: needs at least {min} items"));
        }
    }
    if let Some(max) = node.get("maxItems").and_then(Value::as_u64) {
        if len > max {
            errors.push(format!("{path}: allows at most {max} items"));
        }
    }
    if node.get("uniqueItems") == Some(&Value::Bool(true)) {
        for (i, a) in items.iter().enumerate() {
            if items[..i].iter().any(|b| same(a, b)) {
                errors.push(format!("{path}: duplicate item {}", short(a)));
            }
        }
    }
    if let Some(item_schema) = node.get("items") {
        for (i, item) in items.iter().enumerate() {
            check(root, item_schema, item, &format!("{path}[{i}]"), errors);
        }
    }
}

fn check_object(
    root: &Value,
    node: &Value,
    object: &serde_json::Map<String, Value>,
    path: &str,
    errors: &mut Vec<String>,
) {
    let properties = node.get("properties").and_then(Value::as_object);
    if let Some(required) = node.get("required").and_then(Value::as_array) {
        for key in required.iter().filter_map(Value::as_str) {
            if !object.contains_key(key) {
                errors.push(format!("{path}.{key}: is required"));
            }
        }
    }
    for (key, child) in object {
        let child_path = format!("{path}.{key}");
        match properties.and_then(|p| p.get(key)) {
            Some(child_schema) => check(root, child_schema, child, &child_path, errors),
            None => match node.get("additionalProperties") {
                Some(Value::Bool(false)) => errors.push(format!("{child_path}: unknown field")),
                Some(extra) => check(root, extra, child, &child_path, errors),
                None => {}
            },
        }
    }
}

fn type_matches(kind: &str, value: &Value) -> bool {
    match kind {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "string" => value.is_string(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "number" => value.is_number(),
        "integer" => value.as_f64().is_some_and(|n| n.fract() == 0.0),
        _ => true,
    }
}

/// JSON equality with numeric comparison (`1` equals `1.0`).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        _ => a == b,
    }
}

fn is_hex_color(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// An IPv4 address in dotted form, or a host name: 1 to 253 characters,
/// labels of `a-z`, `A-Z`, `0-9` and `-` that do not start or end with
/// `-`. A port, a scheme or a path is refused.
fn is_lan_host(text: &str) -> bool {
    if text.parse::<std::net::Ipv4Addr>().is_ok() {
        return true;
    }
    !text.is_empty()
        && text.len() <= 253
        && text.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

fn short(value: &Value) -> String {
    let text = value.to_string();
    if text.len() > 40 {
        format!(
            "{}…",
            &text[..text.char_indices().nth(40).map_or(text.len(), |(i, _)| i)]
        )
    } else {
        text
    }
}
