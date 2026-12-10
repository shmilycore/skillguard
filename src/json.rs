//! Minimal JSON reader (subset) shared by baseline files and trend compares.

#[derive(Debug, Clone)]
pub enum Json {
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&Vec<Json>> {
        match self {
            Json::Array(a) => Some(a),
            _ => None,
        }
    }

    /// String field convenience (cloned).
    pub fn str_field(&self, key: &str) -> Option<String> {
        self.get(key)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    }

    /// Integer field convenience (floats truncated).
    pub fn int_field(&self, key: &str) -> Option<i64> {
        self.get(key).and_then(|v| v.as_f64()).map(|n| n as i64)
    }
}

/// Parse a JSON document into a `Json` tree.
pub fn parse(text: &str) -> Result<Json, String> {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let value = parse_value(bytes, &mut i)?;
    skip_ws(bytes, &mut i);
    Ok(value)
}

fn skip_ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\n' | b'\r') {
        *i += 1;
    }
}

fn parse_value(b: &[u8], i: &mut usize) -> Result<Json, String> {
    skip_ws(b, i);
    match b.get(*i) {
        Some(b'"') => parse_string(b, i).map(Json::Str),
        Some(b'[') => {
            *i += 1;
            let mut items = Vec::new();
            loop {
                skip_ws(b, i);
                if b.get(*i) == Some(&b']') {
                    *i += 1;
                    return Ok(Json::Array(items));
                }
                items.push(parse_value(b, i)?);
                skip_ws(b, i);
                match b.get(*i) {
                    Some(b',') => *i += 1,
                    Some(b']') => {
                        *i += 1;
                        return Ok(Json::Array(items));
                    }
                    _ => return Err("expected , or ] in array".to_string()),
                }
            }
        }
        Some(b'{') => parse_object(b, i).map(Json::Object),
        Some(b't') => {
            expect_word(b, i, "true")?;
            Ok(Json::Bool(true))
        }
        Some(b'f') => {
            expect_word(b, i, "false")?;
            Ok(Json::Bool(false))
        }
        Some(b'n') => {
            expect_word(b, i, "null")?;
            Ok(Json::Null)
        }
        Some(c) if c.is_ascii_digit() || *c == b'-' || *c == b'+' => {
            let start = *i;
            while *i < b.len()
                && (b[*i].is_ascii_digit() || matches!(b[*i], b'-' | b'+' | b'.' | b'e' | b'E'))
            {
                *i += 1;
            }
            let text = std::str::from_utf8(&b[start..*i]).map_err(|_| "bad number")?;
            text.parse::<f64>()
                .map(Json::Num)
                .map_err(|_| format!("bad number {text:?}"))
        }
        _ => Err("unexpected token".to_string()),
    }
}

fn expect_word(b: &[u8], i: &mut usize, word: &str) -> Result<(), String> {
    if b.len() >= *i + word.len() && &b[*i..*i + word.len()] == word.as_bytes() {
        *i += word.len();
        Ok(())
    } else {
        Err(format!("expected {word}"))
    }
}

fn parse_object(b: &[u8], i: &mut usize) -> Result<Vec<(String, Json)>, String> {
    skip_ws(b, i);
    if b.get(*i) != Some(&b'{') {
        return Err("expected {".to_string());
    }
    *i += 1;
    let mut fields = Vec::new();
    loop {
        skip_ws(b, i);
        if b.get(*i) == Some(&b'}') {
            *i += 1;
            return Ok(fields);
        }
        let key = parse_string(b, i)?;
        skip_ws(b, i);
        if b.get(*i) != Some(&b':') {
            return Err("expected :".to_string());
        }
        *i += 1;
        let value = parse_value(b, i)?;
        fields.push((key, value));
        skip_ws(b, i);
        match b.get(*i) {
            Some(b',') => *i += 1,
            Some(b'}') => {
                *i += 1;
                return Ok(fields);
            }
            _ => return Err("expected , or } in object".to_string()),
        }
    }
}

fn parse_string(b: &[u8], i: &mut usize) -> Result<String, String> {
    if b.get(*i) != Some(&b'"') {
        return Err("expected string".to_string());
    }
    *i += 1;
    let mut out = String::new();
    while *i < b.len() {
        match b[*i] {
            b'"' => {
                *i += 1;
                return Ok(out);
            }
            b'\\' => {
                *i += 1;
                match b.get(*i) {
                    Some(b'n') => out.push('\n'),
                    Some(b'r') => out.push('\r'),
                    Some(b't') => out.push('\t'),
                    Some(b'"') => out.push('"'),
                    Some(b'\\') => out.push('\\'),
                    Some(b'/') => out.push('/'),
                    Some(b'u') => {
                        let hex = b
                            .get(*i + 1..*i + 5)
                            .and_then(|s| std::str::from_utf8(s).ok())
                            .ok_or("bad \\u escape")?;
                        let code = u32::from_str_radix(hex, 16).map_err(|_| "bad \\u escape")?;
                        out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        *i += 4;
                    }
                    _ => return Err("bad escape".to_string()),
                }
                *i += 1;
            }
            _ => {
                // multi-byte UTF-8 passes through
                let start = *i;
                *i += 1;
                while *i < b.len() && (b[*i] & 0xC0) == 0x80 {
                    *i += 1;
                }
                out.push_str(std::str::from_utf8(&b[start..*i]).map_err(|_| "bad utf-8")?);
            }
        }
    }
    Err("unterminated string".to_string())
}
