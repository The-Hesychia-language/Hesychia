//! Source text as the editor sees it: paths and URIs, positions, and the declaration and
//! comment around a line.

use std::path::{Path, PathBuf};

/// `file:///home/a%20b/x.hsy` → `/home/a b/x.hsy`.
pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok());
        match (bytes[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    let path = String::from_utf8(out).ok()?;
    // `file:///C:/x` on Windows.
    let path = match path.as_bytes() {
        [b'/', _, b':', ..] => path[1..].to_string(),
        _ => path,
    };
    Some(PathBuf::from(path))
}

pub fn path_to_uri(path: &Path) -> String {
    let text = path.display().to_string().replace('\\', "/");
    let mut uri = String::from(if text.starts_with('/') { "file://" } else { "file:///" });
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' | b':' => {
                uri.push(byte as char);
            }
            _ => uri.push_str(&format!("%{byte:02X}")),
        }
    }
    uri
}

/// Line `line` of the source, counted from 1.
pub fn line(source: &str, line: u32) -> &str {
    source.lines().nth(line.saturating_sub(1) as usize).unwrap_or("")
}

/// The editor counts columns in UTF-16 units from 0; the compiler in characters from 1.
pub fn to_utf16(line_text: &str, col: u32) -> u32 {
    line_text.chars().take(col.saturating_sub(1) as usize).map(|c| c.len_utf16() as u32).sum()
}

pub fn from_utf16(line_text: &str, units: u32) -> u32 {
    let mut seen = 0;
    let mut col = 1;
    for c in line_text.chars() {
        if seen >= units {
            break;
        }
        seen += c.len_utf16() as u32;
        col += 1;
    }
    col
}

pub fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The column where `name` is found as a whole word on the line, from `col` on.
pub fn find_word(line_text: &str, name: &str, col: u32) -> Option<u32> {
    let chars: Vec<char> = line_text.chars().collect();
    let wanted: Vec<char> = name.chars().collect();
    if wanted.is_empty() {
        return None;
    }
    let boundary = |i: usize| chars.get(i).is_none_or(|&c| !is_word_char(c));
    let from = col.saturating_sub(1) as usize;
    (from..chars.len().saturating_sub(wanted.len() - 1))
        .find(|&i| {
            chars[i..].starts_with(&wanted) && boundary(i + wanted.len()) && (i == 0 || boundary(i - 1))
        })
        .map(|i| i as u32 + 1)
}

/// The line of `other` that holds the text of line `line` of `source`: the same line when it
/// has not changed, or the closest one with the same text.
pub fn same_line(source: &str, other: &str, line: u32) -> Option<u32> {
    let wanted = self::line(source, line);
    if self::line(other, line) == wanted {
        return Some(line);
    }
    if wanted.trim().is_empty() {
        return None;
    }
    other
        .lines()
        .enumerate()
        .filter(|(_, text)| *text == wanted)
        .map(|(i, _)| i as u32 + 1)
        .min_by_key(|&found| found.abs_diff(line))
}

/// The declaration starting on `line`, with the decorators above it, up to the line where its
/// brackets close: `manual fn read(f: &File) -> str`, without the final `:`.
pub fn declaration(source: &str, line: u32) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let first = line.saturating_sub(1) as usize;
    let mut start = first;
    while start > 0 && lines[start - 1].trim_start().starts_with('@') {
        start -= 1;
    }
    let mut end = first;
    let mut depth = 0i32;
    for (i, text) in lines.iter().enumerate().skip(first) {
        end = i;
        depth += bracket_balance(text);
        if depth <= 0 {
            break;
        }
    }
    let indent = lines.get(start).map_or(0, |l| l.len() - l.trim_start().len());
    let text: Vec<&str> = (start..=end.min(lines.len().saturating_sub(1)))
        .filter_map(|i| lines.get(i))
        .map(|l| l.get(indent..).unwrap_or(l.trim_start()))
        .collect();
    let text = text.join("\n");
    text.trim_end().strip_suffix(':').unwrap_or(text.trim_end()).to_string()
}

/// Opened minus closed brackets on a line, outside strings and comments.
fn bracket_balance(text: &str) -> i32 {
    let mut depth = 0;
    let mut quote = false;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' if quote => {
                chars.next();
            }
            '"' => quote = !quote,
            '#' if !quote => break,
            '(' | '[' | '{' if !quote => depth += 1,
            ')' | ']' | '}' if !quote => depth -= 1,
            _ => {}
        }
    }
    depth
}

/// The comment lines right above a declaration and its decorators, without their `#`.
pub fn doc_above(source: &str, line: u32) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let mut i = line.saturating_sub(1) as usize;
    while i > 0 && lines[i - 1].trim_start().starts_with('@') {
        i -= 1;
    }
    let mut doc = Vec::new();
    while i > 0 && lines[i - 1].trim_start().starts_with('#') {
        i -= 1;
        let text = lines[i].trim_start().trim_start_matches('#');
        doc.push(text.strip_prefix(' ').unwrap_or(text));
    }
    doc.reverse();
    doc.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uris_and_paths() {
        let path = uri_to_path("file:///home/a%20b/x.hsy").unwrap();
        assert_eq!(path, PathBuf::from("/home/a b/x.hsy"));
        assert_eq!(path_to_uri(&path), "file:///home/a%20b/x.hsy");
    }

    #[test]
    fn columns() {
        let text = "é = 😀 + x";
        assert_eq!(to_utf16(text, 10), 10);
        assert_eq!(from_utf16(text, 10), 10);
        assert_eq!(find_word("a.len(len)", "len", 2), Some(3));
        assert_eq!(same_line("a\nb\nc", "a\nx\nb\nc", 3), Some(4));
    }

    #[test]
    fn declarations_and_docs() {
        let source = "# Reads.\n# Twice.\n@test\nmanual fn read(a: i32,\n        b: i32) -> i32:\n    pass\n";
        assert_eq!(declaration(source, 4), "@test\nmanual fn read(a: i32,\n        b: i32) -> i32");
        assert_eq!(doc_above(source, 4), "Reads.\nTwice.");
    }
}
