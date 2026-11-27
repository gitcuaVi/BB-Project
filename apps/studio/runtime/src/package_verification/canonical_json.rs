//! RFC 8785 (JCS) for integer-only JSON, the subset used by signed manifests.
//!
//! Keys sort by UTF-16 code units and strings escape like ECMAScript `JSON.stringify`.
//! Non-integer numbers are rejected instead of reproducing ECMAScript float formatting,
//! so Rust, TypeScript and PHP always sign the same bytes.

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NonIntegerNumber;

pub fn canonicalize(value: &Value) -> Result<String, NonIntegerNumber> {
    let mut output = String::new();
    write_value(value, &mut output)?;
    Ok(output)
}

fn write_value(value: &Value, output: &mut String) -> Result<(), NonIntegerNumber> {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(flag) => output.push_str(if *flag { "true" } else { "false" }),
        Value::Number(number) if number.is_i64() || number.is_u64() => {
            output.push_str(&number.to_string());
        }
        Value::Number(_) => return Err(NonIntegerNumber),
        Value::String(text) => write_string(text, output),
        Value::Array(items) => {
            output.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_value(item, output)?;
            }
            output.push(']');
        }
        Value::Object(members) => {
            let mut keys: Vec<&String> = members.keys().collect();
            keys.sort_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
            output.push('{');
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_string(key, output);
                output.push(':');
                if let Some(member) = members.get(key) {
                    write_value(member, output)?;
                }
            }
            output.push('}');
        }
    }
    Ok(())
}

/// Same escapes as `JSON.stringify`: `"`, `\`, the short forms for \b \f \n \r \t,
/// lowercase `\u00xx` for other control characters, and everything else verbatim.
fn write_string(text: &str, output: &mut String) {
    output.push('"');
    for character in text.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\u{8}' => output.push_str("\\b"),
            '\u{c}' => output.push_str("\\f"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            control if u32::from(control) < 0x20 => {
                output.push_str(&format!("\\u{:04x}", u32::from(control)));
            }
            other => output.push(other),
        }
    }
    output.push('"');
}

#[cfg(test)]
mod tests {
    use super::{NonIntegerNumber, canonicalize};
    use serde_json::json;

    #[test]
    fn sorts_keys_and_removes_whitespace() {
        let value = json!({"b": [1, {"z": null, "a": true}], "a": "x"});
        assert_eq!(
            canonicalize(&value),
            Ok(r#"{"a":"x","b":[1,{"a":true,"z":null}]}"#.into())
        );
    }

    #[test]
    fn escapes_like_json_stringify() {
        let value = json!("q\"\\\u{8}\u{c}\n\r\t\u{1}/é😀");
        assert_eq!(
            canonicalize(&value),
            Ok("\"q\\\"\\\\\\b\\f\\n\\r\\t\\u0001/é😀\"".into())
        );
    }

    #[test]
    fn orders_keys_by_utf16_code_units() {
        // U+FF61 sorts after U+1F600 in UTF-8 but before it in UTF-16 (surrogate 0xD83D).
        let value = json!({"\u{ff61}": 1, "\u{1f600}": 2});
        assert_eq!(canonicalize(&value), Ok("{\"😀\":2,\"｡\":1}".into()));
    }

    #[test]
    fn rejects_non_integer_numbers() {
        assert_eq!(canonicalize(&json!({"size": 1.5})), Err(NonIntegerNumber));
    }
}
