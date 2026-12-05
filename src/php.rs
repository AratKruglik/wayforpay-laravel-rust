//! Ports of the PHP built-ins whose exact output the WayForPay protocol depends on.

use std::fmt::Write as _;
use std::sync::LazyLock;

use regex::bytes::Regex;
use serde_json::{Map, Value};

/// PHP `(string) $value` cast.
pub fn to_php_string(value: &Value) -> String {
    match value {
        Value::Null | Value::Bool(false) => String::new(),
        Value::Bool(true) => "1".to_string(),
        // PHP `json_decode` turns integers outside the i64 range into floats; serde_json keeps up to u64::MAX.
        Value::Number(n) if n.is_f64() || n.as_i64().is_none() => php_float_to_string(n.as_f64().unwrap_or_default()),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        Value::Array(_) | Value::Object(_) => "Array".to_string(),
    }
}

/// PHP `parse_str($input, $result)`: the variable-name rules of `php_register_variable_ex` (leading spaces dropped,
/// `.` and space in the base name become `_`, `a[b]` and `a[]` nest, an unclosed `[` becomes `_`). Like PHP it stops
/// after `max_input_vars` pairs. Nested PHP lists become JSON arrays; the top level stays an object, as
/// `$request->all()` does.
pub fn parse_str(input: &[u8], max_input_vars: usize) -> Map<String, Value> {
    let pairs = input.split(|&b| b == b'&').filter(|pair| !pair.is_empty()).map(|pair| {
        let (name, value) = match pair.iter().position(|&b| b == b'=') {
            Some(eq) => (&pair[..eq], &pair[eq + 1..]),
            None => (pair, &b""[..]),
        };
        (url_decode(name), url_decode(value))
    });
    register_variables(pairs, max_input_vars)
}

/// The text fields of a `multipart/form-data` body as the PHP SAPI puts them in `$_POST` (rfc1867.c): file parts go
/// to `$_FILES` and are skipped, names follow the `parse_str` rules, and at most `max_input_vars` fields count.
pub fn parse_multipart_form_data(body: &[u8], content_type: &str, max_input_vars: usize) -> Map<String, Value> {
    let Some(boundary) = multipart_boundary(content_type) else {
        return Map::new();
    };
    let delimiter = [b"--", boundary.as_bytes()].concat();
    let mut fields = Vec::new();
    let mut rest = match find_bytes(body, &delimiter) {
        Some(at) => &body[at + delimiter.len()..],
        None => body,
    };
    let part_end = [b"\r\n", delimiter.as_slice()].concat();
    while !rest.starts_with(b"--") {
        let Some(part) = rest.strip_prefix(b"\r\n") else { break };
        let Some(end) = find_bytes(part, &part_end) else { break };
        let (headers, value) = match find_bytes(&part[..end], b"\r\n\r\n") {
            Some(split) => (&part[..split], &part[split + 4..end]),
            None => break,
        };
        if let Some(name) = form_data_name(headers) {
            fields.push((name, String::from_utf8_lossy(value).into_owned()));
        }
        rest = &part[end + part_end.len()..];
    }
    register_variables(fields.into_iter(), max_input_vars)
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

/// The `boundary` parameter, unquoted, cut at `,` or `;` when unquoted, as rfc1867.c reads it.
fn multipart_boundary(content_type: &str) -> Option<String> {
    let after = &content_type[content_type.find("boundary")?..];
    let value = &after[after.find('=')? + 1..];
    let boundary = match value.strip_prefix('"') {
        Some(quoted) => &quoted[..quoted.find('"')?],
        None => value.split([',', ';']).next().unwrap_or_default(),
    };
    // shortcut: boundaries over RFC 2046's 70 bytes are refused (PHP accepts them) so the byte search stays linear.
    (!boundary.is_empty() && boundary.len() <= 70).then(|| boundary.to_string())
}

/// The `name` of a `Content-Disposition: form-data` part that is not a file upload.
fn form_data_name(headers: &[u8]) -> Option<String> {
    let headers = String::from_utf8_lossy(headers);
    let disposition = headers.split("\r\n").find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim().eq_ignore_ascii_case("content-disposition").then_some(value)
    })?;
    let mut name = None;
    for param in disposition.split(';').map(str::trim) {
        let Some((key, value)) = param.split_once('=') else {
            continue;
        };
        let value = value.trim();
        let value = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .unwrap_or(value);
        match key.trim().to_ascii_lowercase().as_str() {
            "filename" => return None,
            "name" => name = Some(value.to_string()),
            _ => {}
        }
    }
    name
}

/// PHP `max_input_nesting_level`.
const MAX_INPUT_NESTING_LEVEL: usize = 64;

/// A PHP array under construction: insertion-ordered, with O(1) lookup and PHP's next free index.
struct PhpArray {
    positions: std::collections::HashMap<String, usize>,
    entries: Vec<(String, PhpValue)>,
    /// `None` once the index passed `i64::MAX`, where PHP refuses `[]` appends.
    next_index: Option<i64>,
}

enum PhpValue {
    String(String),
    Array(PhpArray),
}

impl PhpArray {
    fn new() -> Self {
        Self {
            positions: std::collections::HashMap::new(),
            entries: Vec::new(),
            next_index: Some(0),
        }
    }

    /// The slot for `key`, or for the next index when `key` is `None`; `None` when PHP drops the element.
    fn slot(&mut self, key: Option<String>) -> Option<&mut PhpValue> {
        let key = match key {
            Some(key) => key,
            None => self.next_index?.to_string(),
        };
        if is_php_integer_key(&key)
            && let (Ok(index), Some(next)) = (key.parse::<i64>(), self.next_index)
            && index >= next
        {
            self.next_index = index.checked_add(1);
        }
        let position = *self.positions.entry(key.clone()).or_insert_with(|| {
            self.entries.push((key, PhpValue::String(String::new())));
            self.entries.len() - 1
        });
        Some(&mut self.entries[position].1)
    }

    fn insert(&mut self, key: Option<String>, rest: &[Option<String>], value: String) {
        let Some(slot) = self.slot(key) else { return };
        let Some((next, rest)) = rest.split_first() else {
            *slot = PhpValue::String(value);
            return;
        };
        if !matches!(slot, PhpValue::Array(_)) {
            *slot = PhpValue::Array(Self::new());
        }
        if let PhpValue::Array(child) = slot {
            child.insert(next.clone(), rest, value);
        }
    }

    fn into_map(self) -> Map<String, Value> {
        self.entries
            .into_iter()
            .map(|(key, value)| (key, value.into_value()))
            .collect()
    }
}

impl PhpValue {
    fn into_value(self) -> Value {
        match self {
            Self::String(s) => Value::String(s),
            Self::Array(array) => {
                let is_list = array
                    .entries
                    .iter()
                    .enumerate()
                    .all(|(i, (key, _))| *key == i.to_string());
                let map = array.into_map();
                if is_list && !map.is_empty() {
                    Value::Array(map.into_iter().map(|(_, v)| v).collect())
                } else {
                    Value::Object(map)
                }
            }
        }
    }
}

fn register_variables(pairs: impl Iterator<Item = (String, String)>, max_input_vars: usize) -> Map<String, Value> {
    let mut result = PhpArray::new();
    for (name, value) in pairs.take(max_input_vars) {
        register_variable(&mut result, &name, value);
    }
    result.into_map()
}

fn register_variable(result: &mut PhpArray, name: &str, value: String) {
    let name = name.trim_start_matches(' ');
    let (base, mut rest) = name.find('[').map_or((name, None), |i| (&name[..i], Some(&name[i..])));
    let mut base = base.replace([' ', '.'], "_");
    let mut indices: Vec<Option<String>> = Vec::new();

    while let Some(bracketed) = rest {
        if indices.len() == MAX_INPUT_NESTING_LEVEL {
            return;
        }
        let inner = &bracketed[1..];
        let after = if let Some(after) = inner.strip_prefix(' ').unwrap_or(inner).strip_prefix(']') {
            indices.push(None);
            after
        } else if let Some(end) = inner.find(']') {
            indices.push(Some(inner[..end].to_string()));
            &inner[end + 1..]
        } else {
            if indices.is_empty() {
                base = format!("{base}_{}", inner.replace([' ', '.', '['], "_"));
            }
            break;
        };
        rest = after.starts_with('[').then_some(after);
    }

    if base.is_empty() {
        return;
    }
    result.insert(Some(base), &indices, value);
}

/// Whether PHP stores this array key as an integer (`ZEND_HANDLE_NUMERIC_STR`): canonical decimal within i64.
pub fn is_php_integer_key(key: &str) -> bool {
    let digits = key.strip_prefix('-').unwrap_or(key);
    !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (!digits.starts_with('0') || key == "0")
        && key.parse::<i64>().is_ok()
}

/// PHP `urldecode`: `+` is a space, `%XX` a byte, a malformed `%` stays literal. Invalid UTF-8 is replaced, because a
/// `Value` string cannot hold it.
fn url_decode(input: &[u8]) -> String {
    let hex = |b: u8| (b as char).to_digit(16);
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        match input[i] {
            b'+' => out.push(b' '),
            b'%' => match (
                input.get(i + 1).copied().and_then(hex),
                input.get(i + 2).copied().and_then(hex),
            ) {
                (Some(high), Some(low)) => {
                    out.push((high * 16 + low) as u8);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// PHP `(string) $float` with the default `precision=14`.
pub fn php_float_to_string(value: f64) -> String {
    zend_gcvt(value, Some(14), 'E')
}

/// PHP `(int) $value`.
pub fn to_php_int(value: &Value) -> i64 {
    match value {
        Value::Null | Value::Bool(false) => 0,
        Value::Bool(true) => 1,
        Value::Number(n) => n
            .as_i64()
            .unwrap_or_else(|| float_to_php_int(n.as_f64().unwrap_or_default())),
        Value::String(s) => string_to_php_int(s),
        Value::Array(items) => i64::from(!items.is_empty()),
        Value::Object(map) => i64::from(!map.is_empty()),
    }
}

/// PHP `zend_dval_to_lval`: out-of-range floats wrap modulo 2^64.
fn float_to_php_int(d: f64) -> i64 {
    const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0;
    const TWO_POW_64: f64 = 18_446_744_073_709_551_616.0;
    if !d.is_finite() {
        return 0;
    }
    if (-TWO_POW_63..TWO_POW_63).contains(&d) {
        return d as i64;
    }
    let mut wrapped = d % TWO_POW_64;
    if wrapped < 0.0 {
        wrapped += TWO_POW_64;
    }
    if wrapped >= TWO_POW_63 {
        wrapped -= TWO_POW_64;
    }
    wrapped as i64
}

/// PHP `(int) $string`: the leading numeric prefix, saturating on overflow.
fn string_to_php_int(s: &str) -> i64 {
    static NUMERIC_PREFIX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[ \t\n\r\x0b\x0c]*([+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)").unwrap()
    });

    let Some(captures) = NUMERIC_PREFIX.captures(s.as_bytes()) else {
        return 0;
    };
    let number = std::str::from_utf8(&captures[1]).unwrap_or_default();
    number
        .parse::<i64>()
        .unwrap_or_else(|_| number.parse::<f64>().map_or(0, |d| d as i64))
}

/// PHP `is_numeric($value)` for a decoded JSON value: numbers, and strings in PHP numeric-string syntax (leading and
/// trailing whitespace allowed, no hex).
pub fn is_numeric(value: &Value) -> bool {
    static NUMERIC_STRING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[ \t\n\r\x0b\x0c]*[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?[ \t\n\r\x0b\x0c]*\z")
            .unwrap()
    });

    match value {
        Value::Number(_) => true,
        Value::String(s) => NUMERIC_STRING.is_match(s.as_bytes()),
        _ => false,
    }
}

/// PHP `implode($sep, $values)`.
pub fn implode(sep: &str, values: &[Value]) -> String {
    values.iter().map(to_php_string).collect::<Vec<_>>().join(sep)
}

/// PHP `json_encode($value)` without flags and with the default `serialize_precision=-1`.
///
/// An empty object encodes as `[]`, because `Value` stands in for a PHP array and PHP encodes an empty array as `[]`.
pub fn json_encode(value: &Value) -> String {
    let mut out = String::new();
    write_json(&mut out, value);
    out
}

fn write_json(out: &mut String, value: &Value) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) if n.is_f64() => out.push_str(&zend_gcvt(n.as_f64().unwrap_or_default(), None, 'e')),
        Value::Number(n) => out.push_str(&n.to_string()),
        Value::String(s) => write_json_string(out, s),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json(out, item);
            }
            out.push(']');
        }
        Value::Object(map) if map.is_empty() => out.push_str("[]"),
        Value::Object(map) => {
            out.push('{');
            for (i, (key, item)) in map.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json_string(out, key);
                out.push(':');
                write_json(out, item);
            }
            out.push('}');
        }
    }
}

fn write_json_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '/' => out.push_str("\\/"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || (c as u32) > 0x7f => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Port of `zend_gcvt`: `ndigit` `Some(n)` is dtoa mode 2 with `n` digits, `None` is mode 0 (shortest round-trip,
/// exponent threshold 17), which is what `serialize_precision=-1` selects.
fn zend_gcvt(value: f64, ndigit: Option<usize>, exponent: char) -> String {
    if value.is_nan() {
        return "NAN".to_string();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-INF" } else { "INF" }.to_string();
    }

    let abs = value.abs();
    let scientific = match ndigit {
        Some(n) => format!("{:.*e}", n - 1, abs),
        None => closest_shortest(abs),
    };
    let (mantissa, exp) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let mut digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    if !keeps_trailing_zeros(abs, ndigit) {
        while digits.len() > 1 && digits.ends_with('0') {
            digits.pop();
        }
    }
    let decpt = exp.parse::<i32>().unwrap_or(0) + 1;
    let ndigit = ndigit.unwrap_or(17) as i32;

    let mut out = String::new();
    if value.is_sign_negative() {
        out.push('-');
    }

    if (decpt >= 0 && decpt > ndigit) || decpt < -3 {
        let e = decpt - 1;
        out.push_str(&digits[..1]);
        out.push('.');
        out.push_str(if digits.len() > 1 { &digits[1..] } else { "0" });
        out.push(exponent);
        out.push(if e < 0 { '-' } else { '+' });
        out.push_str(&e.abs().to_string());
    } else if decpt < 0 {
        out.push_str("0.");
        out.push_str(&"0".repeat(decpt.unsigned_abs() as usize));
        out.push_str(&digits);
    } else {
        let decpt = decpt as usize;
        if digits.len() <= decpt {
            out.push_str(&digits);
            out.push_str(&"0".repeat(decpt - digits.len()));
        } else {
            out.push_str(if decpt == 0 { "0" } else { &digits[..decpt] });
            out.push('.');
            out.push_str(&digits[decpt..]);
        }
    }
    out
}

/// dtoa mode 0: the shortest digits that round-trip and, among those, the closest to the value (ties to even).
/// Rust's `{:e}` is shortest but may pick the farther of two equally short candidates.
fn closest_shortest(abs: f64) -> String {
    let shortest = format!("{abs:e}");
    let len = shortest.split_once('e').map_or(1, |(m, _)| m.replace('.', "").len());
    let closest = format!("{:.*e}", len - 1, abs);
    if closest.parse::<f64>() == Ok(abs) {
        closest
    } else {
        shortest
    }
}

/// zend_dtoa's "small integer" path (integral value below 1e15) leaves trailing zeros in place when a halfway
/// 15th digit rounds down to an even 14th digit, so PHP prints `703255551729005.0` as `7.0325555172900E+14`.
fn keeps_trailing_zeros(abs: f64, ndigit: Option<usize>) -> bool {
    if ndigit != Some(14) || abs.fract() != 0.0 || !(1e14..1e15).contains(&abs) {
        return false;
    }
    let integer = abs as u64;
    integer % 10 == 5 && (integer / 10).is_multiple_of(2)
}

/// PHP `htmlspecialchars($s, ENT_QUOTES | ENT_SUBSTITUTE | ENT_HTML401, 'UTF-8')`.
pub fn htmlspecialchars(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#039;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

/// The `scheme` component of PHP `parse_url($s)`, `None` when it has none or `parse_url` returns `false`.
pub fn parse_url_scheme(s: &str) -> Option<String> {
    parse_url(s.as_bytes())?
        .scheme
        .map(|scheme| String::from_utf8_lossy(scheme).into_owned())
}

/// PHP `filter_var($s, FILTER_VALIDATE_URL) !== false` (php-src 8.2 `php_filter_validate_url`).
pub fn filter_validate_url(s: &str) -> bool {
    const ALLOWED: &[u8] = b"$-_.+!*'(),{}|\\^~[]`<>#%\";/?:@&=";
    let bytes = s.as_bytes();
    // php_filter_url strips every other byte first; a changed length fails validation.
    if !bytes.iter().all(|b| b.is_ascii_alphanumeric() || ALLOWED.contains(b)) {
        return false;
    }
    let Some(url) = parse_url(bytes) else {
        return false;
    };
    let Some(scheme) = url.scheme else {
        return false;
    };

    if scheme.eq_ignore_ascii_case(b"http") || scheme.eq_ignore_ascii_case(b"https") {
        let Some(host) = url.host else {
            return false;
        };
        if !is_valid_ipv6_hostname(host) && !validate_hostname(host) {
            return false;
        }
    }

    if url.host.is_none() && !matches!(scheme, b"mailto" | b"news" | b"file") {
        return false;
    }

    url.user.is_none_or(is_userinfo_valid) && url.pass.is_none_or(is_userinfo_valid)
}

#[derive(Default)]
struct UrlParts<'a> {
    scheme: Option<&'a [u8]>,
    user: Option<&'a [u8]>,
    pass: Option<&'a [u8]>,
    host: Option<&'a [u8]>,
    port: u16,
}

fn find(b: &[u8], from: usize, to: usize, c: u8) -> Option<usize> {
    b[from..to].iter().position(|x| *x == c).map(|i| from + i)
}

fn rfind(b: &[u8], from: usize, to: usize, c: u8) -> Option<usize> {
    b[from..to].iter().rposition(|x| *x == c).map(|i| from + i)
}

fn starts_with_double_slash(b: &[u8], s: usize) -> bool {
    s + 1 < b.len() && b[s] == b'/' && b[s + 1] == b'/'
}

/// C `strtol(buf, &end, 10)`: `None` when no digits were consumed.
fn strtol(buf: &[u8]) -> Option<i64> {
    let mut i = buf
        .iter()
        .take_while(|b| matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r'))
        .count();
    let negative = buf.get(i) == Some(&b'-');
    if matches!(buf.get(i), Some(b'-' | b'+')) {
        i += 1;
    }
    let digits = &buf[i..];
    let len = digits.iter().take_while(|b| b.is_ascii_digit()).count();
    if len == 0 {
        return None;
    }
    let n = digits[..len].iter().fold(0i64, |n, d| n * 10 + i64::from(d - b'0'));
    Some(if negative { -n } else { n })
}

enum Step {
    Port(usize),
    Host,
    Path,
}

/// Port of php-src 8.2 `php_url_parse_ex2`, reduced to the components the filters read
/// (path, query and fragment are never inspected).
fn parse_url(b: &[u8]) -> Option<UrlParts<'_>> {
    let ue = b.len();
    let mut ret = UrlParts::default();
    let mut s = 0;

    let step = match find(b, 0, ue, b':') {
        Some(e) if e != s => {
            let scheme_is_valid = b[s..e]
                .iter()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'.' | b'-'));
            if !scheme_is_valid {
                let query_or_fragment = b"?#".iter().filter_map(|c| find(b, s, ue, *c)).min().unwrap_or(ue);
                if e + 1 < ue && e < query_or_fragment {
                    Step::Port(e)
                } else if starts_with_double_slash(b, s) {
                    s += 2;
                    Step::Host
                } else {
                    Step::Path
                }
            } else if e + 1 == ue {
                ret.scheme = Some(&b[s..e]);
                return Some(ret);
            } else if b[e + 1] != b'/' {
                let p = e + 1 + b[e + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
                if (p == ue || b[p] == b'/') && p - e < 7 {
                    Step::Port(e)
                } else {
                    ret.scheme = Some(&b[s..e]);
                    Step::Path
                }
            } else {
                let scheme = &b[s..e];
                ret.scheme = Some(scheme);
                if e + 2 < ue && b[e + 2] == b'/' {
                    s = e + 3;
                    if scheme.eq_ignore_ascii_case(b"file") && e + 3 < ue && b[e + 3] == b'/' {
                        Step::Path
                    } else {
                        Step::Host
                    }
                } else {
                    Step::Path
                }
            }
        }
        Some(e) => Step::Port(e),
        None if starts_with_double_slash(b, s) => {
            s += 2;
            Step::Host
        }
        None => Step::Path,
    };

    match step {
        Step::Path => return Some(ret),
        Step::Port(e) => {
            let p = e + 1;
            let pp = p + b[p..].iter().take(6).take_while(|c| c.is_ascii_digit()).count();
            if pp - p > 0 && pp - p < 6 && (pp == ue || b[pp] == b'/') {
                match strtol(&b[p..pp]) {
                    Some(port @ 0..=65535) => {
                        ret.port = port as u16;
                        if starts_with_double_slash(b, s) {
                            s += 2;
                        }
                    }
                    _ => return None,
                }
            } else if p == pp && pp == ue {
                return None;
            } else if starts_with_double_slash(b, s) {
                s += 2;
            } else {
                return Some(ret);
            }
        }
        Step::Host => {}
    }

    let e = b"/?#".iter().filter_map(|c| find(b, s, ue, *c)).min().unwrap_or(ue);

    if let Some(at) = rfind(b, s, e, b'@') {
        match find(b, s, at, b':') {
            Some(colon) => {
                ret.user = Some(&b[s..colon]);
                ret.pass = Some(&b[colon + 1..at]);
            }
            None => ret.user = Some(&b[s..at]),
        }
        s = at + 1;
    }

    let colon = if s < ue && b[s] == b'[' && b[e - 1] == b']' {
        None
    } else {
        rfind(b, s, e, b':')
    };

    let host_end = match colon {
        Some(p) => {
            if ret.port == 0 {
                let digits = &b[p + 1..e];
                if digits.len() > 5 {
                    return None;
                }
                if !digits.is_empty() {
                    match strtol(digits) {
                        Some(port @ 0..=65535) => ret.port = port as u16,
                        _ => return None,
                    }
                }
            }
            p
        }
        None => e,
    };

    if host_end < s + 1 {
        return None;
    }
    ret.host = Some(&b[s..host_end]);
    Some(ret)
}

fn is_userinfo_valid(s: &[u8]) -> bool {
    const VALID: &[u8] = b"-._~!$&'()*+,;=:";
    let at = |i: usize| s.get(i).copied().unwrap_or(0);
    let mut i = 0;
    while i < s.len() {
        if s[i].is_ascii_alphanumeric() || VALID.contains(&s[i]) {
            i += 1;
        } else if s[i] == b'%' && at(i + 1).is_ascii_digit() && at(i + 2).is_ascii_hexdigit() {
            i += 3;
        } else {
            return false;
        }
    }
    true
}

fn is_valid_ipv6_hostname(s: &[u8]) -> bool {
    s.len() >= 2 && s[0] == b'[' && s[s.len() - 1] == b']' && validate_ipv6(&s[1..s.len() - 1])
}

/// Port of `_php_filter_validate_domain` with `FILTER_FLAG_HOSTNAME`; bytes past the end read as C's NUL terminator.
fn validate_hostname(domain: &[u8]) -> bool {
    let at = |i: usize| domain.get(i).copied().unwrap_or(0);
    let mut e = domain.len();
    if e > 0 && domain[e - 1] == b'.' {
        e -= 1;
    }
    if e > 253 {
        return false;
    }
    if at(0) == b'.' || !at(0).is_ascii_alphanumeric() {
        return false;
    }

    let mut label_len = 1;
    for (s, &c) in domain[..e].iter().enumerate() {
        if c == b'.' {
            if at(s + 1) == b'.' || !at(s - 1).is_ascii_alphanumeric() || !at(s + 1).is_ascii_alphanumeric() {
                return false;
            }
            label_len = 1;
        } else {
            if label_len > 63 || ((c != b'-' || at(s + 1) == 0) && !c.is_ascii_alphanumeric()) {
                return false;
            }
            label_len += 1;
        }
    }
    true
}

fn validate_ipv4(b: &[u8]) -> bool {
    let mut i = 0;
    let mut parts = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            return false;
        }
        let leading_zero = b[i] == b'0';
        let mut len = 1;
        let mut num = u32::from(b[i] - b'0');
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            num = num * 10 + u32::from(b[i] - b'0');
            i += 1;
            len += 1;
            if num > 255 || len > 3 {
                return false;
            }
        }
        if leading_zero && (num != 0 || len > 1) {
            return false;
        }
        parts += 1;
        if parts == 4 {
            return i == b.len();
        }
        if i >= b.len() || b[i] != b'.' {
            return false;
        }
        i += 1;
    }
    false
}

/// Port of `_php_filter_validate_ipv6` called with `ip = NULL`.
fn validate_ipv6(b: &[u8]) -> bool {
    if !b.contains(&b':') {
        return false;
    }
    let mut end = b.len();
    let mut blocks = 0;
    if let Some(dot) = b.iter().position(|c| *c == b'.') {
        let mut ipv4 = dot;
        while ipv4 > 0 && b[ipv4 - 1] != b':' {
            ipv4 -= 1;
        }
        if !validate_ipv4(&b[ipv4..]) {
            return false;
        }
        end = ipv4;
        if end < 2 {
            return false;
        }
        if b[ipv4 - 2] != b':' {
            end -= 1;
        }
        blocks = 2;
    }

    let mut compressed = false;
    let mut i = 0;
    while i < end {
        if b[i] == b':' {
            i += 1;
            if i >= end {
                return false;
            }
            if b[i] == b':' {
                if compressed {
                    return false;
                }
                compressed = true;
                blocks += 1;
                i += 1;
                if i == end {
                    if blocks > 8 {
                        return false;
                    }
                    break;
                }
            } else if i - 1 == 0 {
                return false;
            }
        }
        let digits = b[i..end].iter().take_while(|c| c.is_ascii_hexdigit()).count();
        i += digits;
        if !(1..=4).contains(&digits) {
            return false;
        }
        blocks += 1;
        if blocks > 8 {
            return false;
        }
    }
    (compressed && blocks <= 8) || blocks == 8
}

/// PHP `filter_var($s, FILTER_VALIDATE_EMAIL) !== false` (php-src 8.2 `php_filter_validate_email`, `regexp1`).
///
/// The `regex` crate has no lookaround, so each negative lookahead of the PCRE pattern is checked in code next to
/// the branch it guards; `(?:X{1,126}){1,}` is written as the equivalent `X+`.
pub fn filter_validate_email(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() > 320 {
        return false;
    }
    let Some(at) = b.iter().rposition(|c| *c == b'@') else {
        return false;
    };
    let (local, domain) = (&b[..at], &b[at + 1..]);

    local_part_lookaheads_pass(b)
        && EMAIL_LOCAL.is_match(local)
        && (domain_name_matches(domain)
            || EMAIL_IP_LITERAL
                .iter()
                .any(|(re, check)| re.is_match(domain) && check(domain)))
}

const ATOM: &str = r"[\x21\x23-\x27\x2A\x2B\x2D\x2F-\x39\x3D\x3F\x5E-\x7E]+";
const QUOTED: &str = r"\x22(?:[\x01-\x08\x0B\x0C\x0E-\x1F\x21\x23-\x5B\x5D-\x7F]|(?:\x5C[\x00-\x7F]))*\x22";
const IPV4: &str = r"(?:(?:25[0-5])|(?:2[0-4][0-9])|(?:1[0-9]{2})|(?:[1-9]?[0-9]))(?:\.(?:(?:25[0-5])|(?:2[0-4][0-9])|(?:1[0-9]{2})|(?:[1-9]?[0-9]))){3}";
const HEX: &str = "[a-f0-9]{1,4}";

fn pcre(pattern: &str) -> Regex {
    Regex::new(&format!("(?i-u)^(?:{pattern})$")).expect("valid email pattern")
}

static EMAIL_LOCAL: LazyLock<Regex> =
    LazyLock::new(|| pcre(&format!(r"(?:{ATOM}|{QUOTED})(?:\.(?:{ATOM}|{QUOTED}))*")));

static EMAIL_DOMAIN: LazyLock<Regex> = LazyLock::new(|| {
    pcre(r"(?:(?:xn--)?[a-z0-9]+(?:-+[a-z0-9]+)*\.)+(?:(?:[a-z][a-z0-9]*)|(?:(?:xn--)[a-z0-9]+))(?:-+[a-z0-9]+)*")
});

type IpLiteralBranch = (Regex, fn(&[u8]) -> bool);

static EMAIL_IP_LITERAL: LazyLock<[IpLiteralBranch; 5]> = LazyLock::new(|| {
    [
        (pcre(&format!(r"\[IPv6:{HEX}(?::{HEX}){{7}}\]")), |_| true),
        (
            pcre(&format!(
                r"\[IPv6:(?:{HEX}(?::{HEX}){{0,5}})?::(?:{HEX}(?::{HEX}){{0,5}})?\]"
            )),
            |d| hex_followed_by(&d[6..], b":]") < 7,
        ),
        (pcre(&format!(r"\[IPv6:{HEX}(?::{HEX}){{5}}:{IPV4}\]")), |_| true),
        (
            pcre(&format!(
                r"\[IPv6:(?:{HEX}(?::{HEX}){{0,3}})?::(?:{HEX}(?::{HEX}){{0,3}}:)?{IPV4}\]"
            )),
            |d| hex_followed_by(&d[6..], b":") < 5,
        ),
        (pcre(&format!(r"\[{IPV4}\]")), |_| true),
    ]
});

/// Occurrences of `[a-f0-9][<followers>]` (case-insensitive), as counted by `(?!(?:.*[a-f0-9][...]){n,})`.
fn hex_followed_by(s: &[u8], followers: &[u8]) -> usize {
    s.windows(2)
        .filter(|w| w[0].is_ascii_hexdigit() && followers.contains(&w[1]))
        .count()
}

/// The domain-name branch with its `(?!.*[^.]{64,})` lookahead.
fn domain_name_matches(domain: &[u8]) -> bool {
    let longest_label = domain.split(|c| *c == b'.').map(<[u8]>::len).max().unwrap_or(0);
    longest_label < 64 && EMAIL_DOMAIN.is_match(domain)
}

/// The two lookaheads at the start of the pattern: no 255 local-part "units" anywhere, and no 65 units before an `@`.
/// A unit is `"?\\[\x00-\x7E]"?` or `"?[^\\"]"?`; `max_units[i]` is the most units that can end at byte `i`.
fn local_part_lookaheads_pass(b: &[u8]) -> bool {
    let mut max_units: Vec<Option<usize>> = vec![None; b.len() + 1];
    max_units[0] = Some(0);
    for i in 0..b.len() {
        let Some(units) = max_units[i] else { continue };
        if units >= 255 || (b[i] == b'@' && units >= 65) {
            return false;
        }
        for start in [i, i + 1] {
            if start > i && b[i] != b'"' {
                continue;
            }
            let core_end = match b.get(start) {
                Some(b'\\') if b.get(start + 1).is_some_and(|c| *c <= 0x7e) => start + 2,
                Some(c) if *c != b'\\' && *c != b'"' => start + 1,
                _ => continue,
            };
            for end in [core_end, core_end + 1] {
                if end > b.len() || (end > core_end && b[core_end] != b'"') {
                    continue;
                }
                max_units[end] = max_units[end].max(Some(units + 1));
            }
        }
    }
    max_units[b.len()].is_none_or(|units| units < 255)
}
