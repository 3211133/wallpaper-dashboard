//! Minimal JSON reader and writer helpers (no external crates).

use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub(crate) enum JsonValue {
    Null,
    Bool,
    Number(String),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

pub(crate) fn parse(input: &str) -> Result<JsonValue, String> {
    JsonParser::new(input).parse()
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
        JsonValue::Number(value) if !value.contains(['.', 'e', 'E']) => value
            .parse()
            .map_err(|_| format!("{field} must be a non-negative integer")),
        _ => Err(format!("{field} must be an integer")),
    }
}

pub(crate) fn number(value: JsonValue, field: &str) -> Result<String, String> {
    match value {
        JsonValue::Number(value) => Ok(value),
        _ => Err(format!("{field} must be a number")),
    }
}

/// Encodes `value` as a JSON string literal, quotes included.
pub(crate) fn quote(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');
    for character in value.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            character if character <= '\u{001f}' => {
                escaped.push_str(&format!("\\u{:04x}", character as u32))
            }
            character => escaped.push(character),
        }
    }
    escaped.push('"');
    escaped
}

struct JsonParser<'a> {
    input: &'a str,
    cursor: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, cursor: 0 }
    }

    fn parse(mut self) -> Result<JsonValue, String> {
        let value = self.parse_value(0)?;
        self.skip_whitespace();
        if self.cursor != self.input.len() {
            return Err(self.error("unexpected trailing data"));
        }
        Ok(value)
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, String> {
        if depth > 64 {
            return Err(self.error("maximum JSON nesting depth exceeded"));
        }
        self.skip_whitespace();
        match self.peek() {
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => {
                self.parse_literal("true")?;
                Ok(JsonValue::Bool)
            }
            Some(b'f') => {
                self.parse_literal("false")?;
                Ok(JsonValue::Bool)
            }
            Some(b'n') => {
                self.parse_literal("null")?;
                Ok(JsonValue::Null)
            }
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            _ => Err(self.error("expected a JSON value")),
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, String> {
        self.expect(b'{')?;
        self.skip_whitespace();
        let mut object = BTreeMap::new();
        if self.consume(b'}') {
            return Ok(JsonValue::Object(object));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(self.error("object key must be a string"));
            }
            let key = self.parse_string()?;
            self.skip_whitespace();
            self.expect(b':')?;
            let value = self.parse_value(depth)?;
            if object.insert(key.clone(), value).is_some() {
                return Err(self.error(&format!("duplicate object key '{key}'")));
            }
            self.skip_whitespace();
            if self.consume(b'}') {
                break;
            }
            self.expect(b',')?;
        }
        Ok(JsonValue::Object(object))
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, String> {
        self.expect(b'[')?;
        self.skip_whitespace();
        let mut values = Vec::new();
        if self.consume(b']') {
            return Ok(JsonValue::Array(values));
        }
        loop {
            values.push(self.parse_value(depth)?);
            self.skip_whitespace();
            if self.consume(b']') {
                break;
            }
            self.expect(b',')?;
        }
        Ok(JsonValue::Array(values))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut output = String::new();
        loop {
            let byte = self
                .peek()
                .ok_or_else(|| self.error("unterminated string"))?;
            match byte {
                b'"' => {
                    self.cursor += 1;
                    return Ok(output);
                }
                b'\\' => {
                    self.cursor += 1;
                    let escape = self
                        .peek()
                        .ok_or_else(|| self.error("incomplete string escape"))?;
                    self.cursor += 1;
                    match escape {
                        b'"' => output.push('"'),
                        b'\\' => output.push('\\'),
                        b'/' => output.push('/'),
                        b'b' => output.push('\u{0008}'),
                        b'f' => output.push('\u{000c}'),
                        b'n' => output.push('\n'),
                        b'r' => output.push('\r'),
                        b't' => output.push('\t'),
                        b'u' => output.push(self.parse_unicode_escape()?),
                        _ => return Err(self.error("invalid string escape")),
                    }
                }
                0..=0x1f => return Err(self.error("unescaped control character in string")),
                _ => {
                    let character = self.input[self.cursor..]
                        .chars()
                        .next()
                        .ok_or_else(|| self.error("invalid UTF-8"))?;
                    output.push(character);
                    self.cursor += character.len_utf8();
                }
            }
        }
    }

    fn parse_unicode_escape(&mut self) -> Result<char, String> {
        let first = self.parse_hex_quad()?;
        let scalar = if (0xd800..=0xdbff).contains(&first) {
            if self.input.as_bytes().get(self.cursor..self.cursor + 2) != Some(b"\\u") {
                return Err(self.error("high surrogate is missing its low surrogate"));
            }
            self.cursor += 2;
            let second = self.parse_hex_quad()?;
            if !(0xdc00..=0xdfff).contains(&second) {
                return Err(self.error("invalid low surrogate"));
            }
            0x1_0000 + (((first - 0xd800) as u32) << 10) + (second - 0xdc00) as u32
        } else if (0xdc00..=0xdfff).contains(&first) {
            return Err(self.error("unexpected low surrogate"));
        } else {
            first as u32
        };
        char::from_u32(scalar).ok_or_else(|| self.error("invalid Unicode scalar value"))
    }

    fn parse_hex_quad(&mut self) -> Result<u16, String> {
        let end = self
            .cursor
            .checked_add(4)
            .ok_or_else(|| self.error("invalid Unicode escape"))?;
        let part = self
            .input
            .get(self.cursor..end)
            .ok_or_else(|| self.error("incomplete Unicode escape"))?;
        let value =
            u16::from_str_radix(part, 16).map_err(|_| self.error("invalid Unicode escape"))?;
        self.cursor = end;
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<String, String> {
        let start = self.cursor;
        self.consume(b'-');
        match self.peek() {
            Some(b'0') => {
                self.cursor += 1;
                if self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
                    return Err(self.error("leading zero in number"));
                }
            }
            Some(b'1'..=b'9') => {
                while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
                    self.cursor += 1;
                }
            }
            _ => return Err(self.error("invalid number")),
        }
        if self.consume(b'.') {
            let fraction_start = self.cursor;
            while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
                self.cursor += 1;
            }
            if self.cursor == fraction_start {
                return Err(self.error("fraction requires digits"));
            }
        }
        if self.peek().is_some_and(|byte| byte == b'e' || byte == b'E') {
            self.cursor += 1;
            if self.peek().is_some_and(|byte| byte == b'+' || byte == b'-') {
                self.cursor += 1;
            }
            let exponent_start = self.cursor;
            while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
                self.cursor += 1;
            }
            if self.cursor == exponent_start {
                return Err(self.error("exponent requires digits"));
            }
        }
        Ok(self.input[start..self.cursor].to_owned())
    }

    fn parse_literal(&mut self, literal: &str) -> Result<(), String> {
        if self.input[self.cursor..].starts_with(literal) {
            self.cursor += literal.len();
            Ok(())
        } else {
            Err(self.error("invalid literal"))
        }
    }

    fn skip_whitespace(&mut self) {
        while self
            .peek()
            .is_some_and(|byte| matches!(byte, b' ' | b'\n' | b'\r' | b'\t'))
        {
            self.cursor += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.input.as_bytes().get(self.cursor).copied()
    }

    fn consume(&mut self, expected: u8) -> bool {
        if self.peek() == Some(expected) {
            self.cursor += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, expected: u8) -> Result<(), String> {
        if self.consume(expected) {
            Ok(())
        } else {
            Err(self.error(&format!("expected '{}'", expected as char)))
        }
    }

    fn error(&self, message: &str) -> String {
        format!("JSON parse error at byte {}: {message}", self.cursor)
    }
}
