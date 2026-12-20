//! JSON reading (serde_json) and the schema helpers the readers share.

use serde_core::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone)]
pub(crate) enum JsonValue {
    Null,
    Bool,
    Number(serde_json::Number),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

/// Parses `input` with serde_json. Objects with a repeated key are refused,
/// as the schema readers expect each field once.
pub(crate) fn parse(input: &str) -> Result<JsonValue, String> {
    let mut deserializer = serde_json::Deserializer::from_str(input);
    let value = JsonValue::deserialize(&mut deserializer)
        .and_then(|value| deserializer.end().map(|()| value))
        .map_err(|error| {
            format!(
                "JSON parse error at line {} column {}: {}",
                error.line(),
                error.column(),
                strip_position(&error.to_string())
            )
        })?;
    Ok(value)
}

/// serde_json appends " at line L column C"; the prefix already says where.
fn strip_position(message: &str) -> &str {
    message
        .rfind(" at line ")
        .map_or(message, |index| &message[..index])
}

pub(crate) fn take(
    object: &mut BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<JsonValue, String> {
    object
        .remove(key)
        .ok_or_else(|| format!("missing required field '{key}'"))
}

pub(crate) fn reject_unknown(
    object: &BTreeMap<String, JsonValue>,
    allowed: &[&str],
    context: &str,
) -> Result<(), String> {
    if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(format!("{context} contains unknown field '{key}'"));
    }
    Ok(())
}

pub(crate) fn into_object(
    value: JsonValue,
    field: &str,
) -> Result<BTreeMap<String, JsonValue>, String> {
    match value {
        JsonValue::Object(object) => Ok(object),
        _ => Err(format!("{field} must be an object")),
    }
}

pub(crate) fn array(value: JsonValue, field: &str) -> Result<Vec<JsonValue>, String> {
    match value {
        JsonValue::Array(values) => Ok(values),
        _ => Err(format!("{field} must be an array")),
    }
}

pub(crate) fn string(value: JsonValue, field: &str) -> Result<String, String> {
    match value {
        JsonValue::String(value) => Ok(value),
        _ => Err(format!("{field} must be a string")),
    }
}

pub(crate) fn integer(value: JsonValue, field: &str) -> Result<u64, String> {
    match value {
        JsonValue::Number(value) if !value.is_f64() => value
            .as_u64()
            .ok_or_else(|| format!("{field} must be a non-negative integer")),
        _ => Err(format!("{field} must be an integer")),
    }
}

pub(crate) fn number(value: JsonValue, field: &str) -> Result<String, String> {
    match value {
        JsonValue::Number(value) => Ok(value.to_string()),
        _ => Err(format!("{field} must be a number")),
    }
}

/// Encodes `value` as a JSON string literal, quotes included.
pub(crate) fn quote(value: &str) -> String {
    serde_json::to_string(value).expect("a string always serializes")
}

impl<'de> Deserialize<'de> for JsonValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(JsonValueVisitor)
    }
}

struct JsonValueVisitor;

impl<'de> Visitor<'de> for JsonValueVisitor {
    type Value = JsonValue;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<JsonValue, E> {
        Ok(JsonValue::Null)
    }

    fn visit_bool<E>(self, _value: bool) -> Result<JsonValue, E> {
        Ok(JsonValue::Bool)
    }

    fn visit_u64<E>(self, value: u64) -> Result<JsonValue, E> {
        Ok(JsonValue::Number(value.into()))
    }

    fn visit_i64<E>(self, value: i64) -> Result<JsonValue, E> {
        Ok(JsonValue::Number(value.into()))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<JsonValue, E> {
        serde_json::Number::from_f64(value)
            .map(JsonValue::Number)
            .ok_or_else(|| E::custom("number is not finite"))
    }

    fn visit_str<E>(self, value: &str) -> Result<JsonValue, E> {
        Ok(JsonValue::String(value.to_owned()))
    }

    fn visit_string<E>(self, value: String) -> Result<JsonValue, E> {
        Ok(JsonValue::String(value))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<JsonValue, A::Error> {
        let mut values = Vec::new();
        while let Some(value) = sequence.next_element()? {
            values.push(value);
        }
        Ok(JsonValue::Array(values))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<JsonValue, A::Error> {
        let mut object = BTreeMap::new();
        while let Some(key) = map.next_key::<String>()? {
            let value = map.next_value()?;
            if object.contains_key(&key) {
                return Err(de::Error::custom(format!("duplicate object key '{key}'")));
            }
            object.insert(key, value);
        }
        Ok(JsonValue::Object(object))
    }
}

#[cfg(test)]
mod tests {
    use super::{integer, parse, quote, JsonValue};

    #[test]
    fn reads_values_escapes_and_nesting() {
        let JsonValue::Object(mut root) =
            parse(r#" {"a":[1,-2.5e3,true,false,null],"s":"\u3042\ud83d\ude00\n\/"} "#).unwrap()
        else {
            panic!("root must be an object")
        };
        let JsonValue::String(text) = root.remove("s").unwrap() else {
            panic!("s must be a string")
        };
        assert_eq!(text, "あ😀\n/");
        let JsonValue::Array(values) = root.remove("a").unwrap() else {
            panic!("a must be an array")
        };
        assert_eq!(values.len(), 5);
    }

    #[test]
    fn refuses_malformed_documents() {
        for input in [
            "",
            "{",
            "[1,]",
            "{\"a\":1,}",
            "01",
            "1.",
            "1e",
            "-",
            "tru",
            "\"\\x\"",
            "\"\u{1}\"",
            "\"\\ud800\"",
            "\"\\udc00\"",
            "{\"a\":1} 2",
            "{a:1}",
            "NaN",
            "1e999",
            "{\"a\":1,\"a\":2}",
        ] {
            assert!(parse(input).is_err(), "{input:?} must be refused");
        }
        assert!(parse("{\"a\":1,\"a\":2}")
            .unwrap_err()
            .contains("duplicate object key 'a'"));
        assert!(parse("[")
            .unwrap_err()
            .starts_with("JSON parse error at line 1 column"));
    }

    #[test]
    fn integers_must_be_whole_and_non_negative() {
        assert_eq!(integer(parse("2").unwrap(), "n").unwrap(), 2);
        assert!(integer(parse("2.0").unwrap(), "n").is_err());
        assert!(integer(parse("-1").unwrap(), "n").is_err());
        assert!(integer(parse("1e3").unwrap(), "n").is_err());
    }

    #[test]
    fn quote_round_trips_control_characters() {
        let text = "a\"b\\c\n\t\u{1}あ";
        let JsonValue::String(back) = parse(&quote(text)).unwrap() else {
            panic!("quote must produce a string")
        };
        assert_eq!(back, text);
    }
}
