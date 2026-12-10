//! Minimal YAML-frontmatter parser.
//!
//! Covers the subset of YAML found in real-world SKILL.md files: scalars,
//! inline lists, block lists and literal/folded blocks. Mirrors the reference
//! implementation, including its rejection of unterminated flow collections.

use std::collections::HashMap;

use regex::Regex;

/// A parsed frontmatter value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<Value>),
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Python `str(v)` rendering, used when coercing list items.
    pub fn to_py_str(&self) -> String {
        match self {
            Value::Null => "None".to_string(),
            Value::Bool(true) => "True".to_string(),
            Value::Bool(false) => "False".to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => {
                let s = f.to_string();
                if s.contains('.') || s.contains('e') || s.contains("inf") || s.contains("NaN") {
                    s
                } else {
                    format!("{s}.0")
                }
            }
            Value::Str(s) => s.clone(),
            Value::List(items) => {
                let inner: Vec<String> = items.iter().map(|v| v.to_py_str()).collect();
                format!("[{}]", inner.join(", "))
            }
        }
    }
}

/// Frontmatter parse failure.
#[derive(Debug, Clone)]
pub struct FrontmatterError(pub String);

impl std::fmt::Display for FrontmatterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FrontmatterError {}

pub type Frontmatter = HashMap<String, Value>;

fn fm_re() -> Regex {
    Regex::new(r"(?s)\A---[ \t]*\r?\n(.*?)\r?\n---[ \t]*(?:\r?\n|\z)").unwrap()
}

fn key_re() -> Regex {
    Regex::new(r"^([A-Za-z0-9_.-]+)[ \t]*:[ \t]*(.*)$").unwrap()
}

fn list_item_re() -> Regex {
    Regex::new(r"^[ \t]*-[ \t]+(.*)$").unwrap()
}

fn int_re() -> Regex {
    Regex::new(r"^[+-]?\d+$").unwrap()
}

fn float_re() -> Regex {
    Regex::new(r"^[+-]?\d*\.\d+$").unwrap()
}

/// Return `(raw_frontmatter_text, body)`. raw is `None` when absent.
pub fn split_frontmatter(text: &str) -> (Option<String>, String) {
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(text);
    match fm_re().captures(stripped) {
        Some(caps) => {
            let whole = caps.get(0).unwrap();
            let raw = caps.get(1).unwrap().as_str().to_string();
            (Some(raw), stripped[whole.end()..].to_string())
        }
        None => (None, stripped.to_string()),
    }
}

pub fn has_frontmatter(text: &str) -> bool {
    let stripped = text.trim_start_matches('\u{feff}');
    fm_re().is_match(stripped)
}

/// Parse a document with YAML frontmatter.
///
/// Returns `(data, body)`. `data` is empty when no frontmatter is present.
/// Errors when frontmatter is present but malformed.
pub fn parse_frontmatter(text: &str) -> Result<(Frontmatter, String), FrontmatterError> {
    let (raw, body) = split_frontmatter(text);
    match raw {
        None => Ok((Frontmatter::new(), body)),
        Some(raw) => Ok((parse_minimal(&raw)?, body)),
    }
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

const NULLS: [&str; 3] = ["null", "~", ""];

fn bool_value(low: &str) -> Option<bool> {
    match low {
        "true" | "yes" | "on" => Some(true),
        "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Parse the frontmatter body (without the `---` fences).
pub fn parse_minimal(raw: &str) -> Result<Frontmatter, FrontmatterError> {
    let mut data = Frontmatter::new();
    let lines: Vec<&str> = raw.split('\n').collect();
    // Split on '\n' then strip trailing '\r' so CRLF files parse like the
    // Python reference's str.splitlines().
    let lines: Vec<String> = lines
        .iter()
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect();
    let mut i = 0usize;
    let n = lines.len();

    while i < n {
        let line = lines[i].as_str();
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            i += 1;
            continue;
        }
        let caps = key_re()
            .captures(line)
            .ok_or_else(|| FrontmatterError(format!("cannot parse line {}: {:?}", i + 1, line)))?;
        let key = caps.get(1).unwrap().as_str().to_string();
        let rest = caps.get(2).unwrap().as_str().trim().to_string();
        i += 1;

        if matches!(rest.as_str(), "|" | ">" | "|-" | ">-" | "|+" | ">+") {
            let (block, next) = consume_block(&lines, i, rest.starts_with('>'));
            i = next;
            data.insert(key, Value::Str(block));
        } else if rest.is_empty() {
            let (value, next) = consume_indented(&lines, i);
            i = next;
            data.insert(key, value);
        } else if rest.starts_with('[') && rest.ends_with(']') {
            let items = parse_inline_list(&rest)?;
            data.insert(key, Value::List(items));
        } else if rest.starts_with('[') || rest.starts_with('{') {
            return Err(FrontmatterError(format!(
                "unterminated flow collection in frontmatter line {}: {:?}",
                i + 1,
                rest
            )));
        } else {
            data.insert(key, parse_scalar(&rest));
        }
    }
    Ok(data)
}

fn consume_block(lines: &[String], start: usize, folded: bool) -> (String, usize) {
    let mut collected: Vec<String> = Vec::new();
    let mut i = start;
    let mut indent: Option<usize> = None;

    while i < lines.len() {
        let line = lines[i].as_str();
        if line.trim().is_empty() {
            collected.push(String::new());
            i += 1;
            continue;
        }
        let cur_indent = line.len() - line.trim_start_matches(' ').len();
        match indent {
            None => {
                if cur_indent == 0 {
                    break;
                }
                indent = Some(cur_indent);
            }
            Some(ind) if cur_indent < ind => break,
            Some(ind) => {
                collected.push(line[ind.min(line.len())..].to_string());
                i += 1;
                continue;
            }
        }
        collected.push(line[cur_indent.min(line.len())..].to_string());
        i += 1;
    }

    while collected.last().map(|s| s.is_empty()).unwrap_or(false) {
        collected.pop();
    }

    let text = if folded {
        let mut parts: Vec<String> = Vec::new();
        let mut buf: Vec<String> = Vec::new();
        for item in &collected {
            if item.is_empty() {
                if !buf.is_empty() {
                    parts.push(buf.join(" "));
                    buf.clear();
                }
                parts.push("\n".to_string());
            } else {
                buf.push(item.clone());
            }
        }
        if !buf.is_empty() {
            parts.push(buf.join(" "));
        }
        parts.concat()
    } else {
        collected.join("\n")
    };
    (text.trim().to_string(), i)
}

fn consume_indented(lines: &[String], start: usize) -> (Value, usize) {
    let mut block: Vec<String> = Vec::new();
    let mut i = start;
    while i < lines.len() {
        let line = lines[i].as_str();
        if line.trim().is_empty() {
            i += 1;
            continue;
        }
        let cur_indent = line.len() - line.trim_start_matches(' ').len();
        if cur_indent == 0 {
            break;
        }
        block.push(line.to_string());
        i += 1;
    }

    if block.is_empty() {
        return (Value::Null, i);
    }

    let list_re = list_item_re();
    if block.iter().all(|l| list_re.is_match(l)) {
        let items = block
            .iter()
            .map(|l| {
                let item = list_re.captures(l).unwrap().get(1).unwrap().as_str().trim();
                parse_scalar(item)
            })
            .collect();
        (Value::List(items), i)
    } else {
        let joined = block
            .iter()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        (Value::Str(joined), i)
    }
}

fn parse_inline_list(raw: &str) -> Result<Vec<Value>, FrontmatterError> {
    let trimmed = raw.trim();
    let inner = &trimmed[1..trimmed.len() - 1];
    if inner.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    let mut buf = String::new();
    let mut in_quote: Option<char> = None;
    for ch in inner.chars() {
        match in_quote {
            Some(q) => {
                buf.push(ch);
                if ch == q {
                    in_quote = None;
                }
            }
            None => {
                if ch == '\'' || ch == '"' {
                    in_quote = Some(ch);
                    buf.push(ch);
                } else if ch == ',' {
                    items.push(parse_scalar(buf.trim()));
                    buf.clear();
                } else {
                    buf.push(ch);
                }
            }
        }
    }
    if !buf.trim().is_empty() {
        items.push(parse_scalar(buf.trim()));
    }
    Ok(items)
}

fn parse_scalar(raw: &str) -> Value {
    let s = raw.trim();
    let chars: Vec<char> = s.chars().collect();
    if chars.len() >= 2 {
        let first = chars[0];
        let last = chars[chars.len() - 1];
        if first == last && (first == '\'' || first == '"') {
            return Value::Str(chars[1..chars.len() - 1].iter().collect());
        }
    }
    let low = s.to_ascii_lowercase();
    if NULLS.contains(&low.as_str()) {
        return Value::Null;
    }
    if let Some(b) = bool_value(&low) {
        return Value::Bool(b);
    }
    if int_re().is_match(s) {
        return Value::Int(s.parse::<i64>().unwrap_or(0));
    }
    if float_re().is_match(s) {
        return Value::Float(s.parse::<f64>().unwrap_or(0.0));
    }
    Value::Str(s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_frontmatter() {
        let (raw, body) = split_frontmatter("# hello\n");
        assert!(raw.is_none());
        assert_eq!(body, "# hello\n");
    }

    #[test]
    fn with_frontmatter() {
        let (raw, body) = split_frontmatter("---\nname: x\n---\nbody\n");
        assert_eq!(raw.as_deref(), Some("name: x"));
        assert_eq!(body, "body\n");
    }

    #[test]
    fn bom_is_tolerated() {
        let (raw, _body) = split_frontmatter("\u{feff}---\nname: x\n---\nbody");
        assert_eq!(raw.as_deref(), Some("name: x"));
    }

    #[test]
    fn scalars() {
        let (data, body) =
            parse_frontmatter("---\nname: demo\ncount: 3\nenabled: true\nempty:\n---\nB\n")
                .unwrap();
        assert_eq!(data.get("name"), Some(&Value::Str("demo".into())));
        assert_eq!(data.get("count"), Some(&Value::Int(3)));
        assert_eq!(data.get("enabled"), Some(&Value::Bool(true)));
        assert_eq!(data.get("empty"), Some(&Value::Null));
        assert_eq!(body, "B\n");
    }

    #[test]
    fn quoted_scalars() {
        let (data, _) =
            parse_frontmatter("---\nname: \"has: colon\"\nother: 'raw'\n---\n").unwrap();
        assert_eq!(data.get("name"), Some(&Value::Str("has: colon".into())));
        assert_eq!(data.get("other"), Some(&Value::Str("raw".into())));
    }

    #[test]
    fn inline_list() {
        let (data, _) =
            parse_frontmatter("---\nallowed-tools: [Read, Write, 'Glob']\n---\n").unwrap();
        assert_eq!(
            data.get("allowed-tools"),
            Some(&Value::List(vec![
                Value::Str("Read".into()),
                Value::Str("Write".into()),
                Value::Str("Glob".into())
            ]))
        );
    }

    #[test]
    fn block_list() {
        let (data, _) =
            parse_frontmatter("---\nallowed-tools:\n  - Read\n  - Write\n---\n").unwrap();
        assert_eq!(
            data.get("allowed-tools"),
            Some(&Value::List(vec![
                Value::Str("Read".into()),
                Value::Str("Write".into())
            ]))
        );
    }

    #[test]
    fn folded_block() {
        let (data, _) =
            parse_frontmatter("---\ndescription: >-\n  line one\n  line two\n---\n").unwrap();
        assert_eq!(
            data.get("description"),
            Some(&Value::Str("line one line two".into()))
        );
    }

    #[test]
    fn literal_block() {
        let (data, _) =
            parse_frontmatter("---\ndescription: |\n  line one\n  line two\n---\n").unwrap();
        assert_eq!(
            data.get("description"),
            Some(&Value::Str("line one\nline two".into()))
        );
    }

    #[test]
    fn multiline_body_preserved() {
        let (data, body) = parse_frontmatter("---\nname: x\n---\n# Title\n\ntext\n").unwrap();
        assert_eq!(data.get("name"), Some(&Value::Str("x".into())));
        assert!(body.contains("# Title"));
    }

    #[test]
    fn invalid_frontmatter_raises() {
        // top-level sequence is not a mapping
        assert!(parse_frontmatter("---\n[1, 2]\n---\nbody\n").is_err());
    }

    #[test]
    fn broken_yaml_raises() {
        assert!(parse_frontmatter("---\nfoo: [unclosed\n---\nbody\n").is_err());
    }

    #[test]
    fn minimal_parser_rejects_unterminated_flow() {
        assert!(parse_minimal("foo: [unclosed").is_err());
        assert!(parse_minimal("foo: {unclosed").is_err());
    }

    #[test]
    fn minimal_parser_invalid_line_raises() {
        assert!(parse_minimal(":::not yaml:::").is_err());
    }

    #[test]
    fn minimal_parser_parses_common_shapes() {
        let data = parse_minimal(
            "name: demo\n\
             description: >-\n\
             \x20 line one\n\
             \x20 line two\n\
             allowed-tools:\n\
             \x20 - Read\n\
             \x20 - Write\n\
             tags: [a, b]\n",
        )
        .unwrap();
        assert_eq!(data.get("name"), Some(&Value::Str("demo".into())));
        assert_eq!(
            data.get("description"),
            Some(&Value::Str("line one line two".into()))
        );
        assert_eq!(
            data.get("allowed-tools"),
            Some(&Value::List(vec![
                Value::Str("Read".into()),
                Value::Str("Write".into())
            ]))
        );
        assert_eq!(
            data.get("tags"),
            Some(&Value::List(vec![
                Value::Str("a".into()),
                Value::Str("b".into())
            ]))
        );
    }

    #[test]
    fn missing_frontmatter_returns_empty() {
        let (data, body) = parse_frontmatter("just text").unwrap();
        assert!(data.is_empty());
        assert_eq!(body, "just text");
    }
}
