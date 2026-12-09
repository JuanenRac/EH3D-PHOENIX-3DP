// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-formats/src/xml.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! A small XML tag reader: it walks the tags of a document and gives their names and attributes. It does not build a tree and it never expands an
//! external entity; only the five predefined entities and numeric references are replaced.

use crate::error::FormatError;
use std::borrow::Cow;
use std::ops::Range;

/// One tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    /// The name, with its prefix if it has one (`p:path` is an attribute, `m:colorgroup` a name).
    pub name: String,
    pub attrs: Vec<(String, String)>,
    /// `</name>`
    pub closing: bool,
    /// `<name/>`
    pub self_closing: bool,
}

impl Tag {
    /// The value of an attribute.
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

fn bad(reason: &str) -> FormatError {
    FormatError::malformed("xml", reason)
}

/// Replaces `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;` and `&#N;` / `&#xN;`; anything else is kept as it is.
pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if let Some(j) = rest.find(';').filter(|&j| j <= 10) {
            let ent = &rest[1..j];
            let rep = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => ent
                    .strip_prefix("#x")
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                    .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                    .and_then(char::from_u32),
            };
            if let Some(c) = rep {
                out.push(c);
                rest = &rest[j + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &rest[1..];
    }
    out.push_str(rest);
    out
}

/// Escapes a text for an attribute or an element.
pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\n' && c != '\t' => {}
            c => o.push(c),
        }
    }
    o
}

/// The most tags that one document may have: a model with five million triangles has a few more than that, so the real bound is the size of the entry.
pub const MAX_TAGS: usize = 40_000_000;

/// A tag as it lies in the text: nothing is copied until it is asked for.
pub(crate) struct TagRef<'a> {
    /// The text from the `<` of the tag.
    text: &'a str,
    pub(crate) name: &'a str,
    spans: &'a [Span],
    pub(crate) closing: bool,
    pub(crate) self_closing: bool,
}

/// Where the key and the value of an attribute are.
type Span = (Range<usize>, Range<usize>);

impl<'a> TagRef<'a> {
    fn value(&self, range: &Range<usize>) -> Cow<'a, str> {
        let raw = &self.text[range.clone()];
        if raw.contains('&') {
            Cow::Owned(unescape(raw))
        } else {
            Cow::Borrowed(raw)
        }
    }

    /// The value of an attribute (the first one, when a key is repeated).
    pub(crate) fn attr(&self, key: &str) -> Option<Cow<'a, str>> {
        self.spans
            .iter()
            .find(|(k, _)| &self.text[k.clone()] == key)
            .map(|(_, v)| self.value(v))
    }

    pub(crate) fn keys(&self) -> impl Iterator<Item = &'a str> + '_ {
        let text = self.text;
        self.spans.iter().map(move |(k, _)| &text[k.clone()])
    }

    fn to_tag(&self) -> Tag {
        Tag {
            name: self.name.to_string(),
            attrs: self
                .spans
                .iter()
                .map(|(k, v)| (self.text[k.clone()].to_string(), self.value(v).into_owned()))
                .collect(),
            closing: self.closing,
            self_closing: self.self_closing,
        }
    }
}

/// What starts at a `<`.
enum Step<'a> {
    /// A comment, a declaration and the like, of so many bytes.
    Skip(usize),
    /// A tag of so many bytes.
    Tag(usize, &'a str, bool, bool),
    /// The text ends before it can be told, and more of the document is to come.
    More,
}

/// Reads what starts at the `<` that `rest` begins with. With `end` there is no more text; without it, what would be an error only because the text stops is `More`.
fn step<'a>(rest: &'a str, end: bool, spans: &mut Vec<Span>) -> Result<Step<'a>, FormatError> {
    let cut = |reason: &str| {
        if end {
            Err(bad(reason))
        } else {
            Ok(Step::More)
        }
    };
    // the longest opening that is told apart is `<![CDATA[`
    if !end && rest.len() < 9 {
        return Ok(Step::More);
    }
    for (open, close, reason) in [
        ("<!--", "-->", "a comment is not closed"),
        ("<![CDATA[", "]]>", "a CDATA section is not closed"),
        ("<?", "?>", "a processing instruction is not closed"),
    ] {
        if rest.starts_with(open) {
            return match rest.find(close) {
                Some(e) => Ok(Step::Skip(e + close.len())),
                None => cut(reason),
            };
        }
    }
    if rest.starts_with("<!") {
        let close = rest.find('>');
        if close.is_none() && !end {
            return Ok(Step::More);
        }
        if rest[..close.unwrap_or(rest.len())].contains("<!ENTITY") {
            return Err(FormatError::unsupported("xml", "an entity declaration"));
        }
        return match close {
            Some(e) => Ok(Step::Skip(e + 1)),
            None => Err(bad("a declaration is not closed")),
        };
    }
    // an ordinary tag
    let b = rest.as_bytes();
    let mut j = 1;
    let closing = b.get(j) == Some(&b'/');
    if closing {
        j += 1;
    }
    let ns = j;
    while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'/' && b[j] != b'>' {
        j += 1;
    }
    if j >= b.len() {
        return cut("a tag with no name, or cut short");
    }
    if j == ns {
        return Err(bad("a tag with no name, or cut short"));
    }
    let name = &rest[ns..j];
    spans.clear();
    let mut self_closing = false;
    loop {
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        match b.get(j) {
            None => return cut("a tag is not closed"),
            Some(b'>') => {
                j += 1;
                break;
            }
            Some(b'/') => {
                match b.get(j + 1) {
                    Some(b'>') => {}
                    Some(_) => return Err(bad("a / that is not at the end of a tag")),
                    None => return cut("a / that is not at the end of a tag"),
                }
                self_closing = true;
                j += 2;
                break;
            }
            Some(_) => {
                let ks = j;
                while j < b.len()
                    && b[j] != b'='
                    && !b[j].is_ascii_whitespace()
                    && b[j] != b'>'
                    && b[j] != b'/'
                {
                    j += 1;
                }
                let key = ks..j;
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                match b.get(j) {
                    Some(b'=') => j += 1,
                    Some(_) => return Err(bad("an attribute with no value")),
                    None => return cut("an attribute with no value"),
                }
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                let q = match b.get(j) {
                    Some(&q) if q == b'"' || q == b'\'' => q,
                    Some(_) => return Err(bad("an attribute value with no quotes")),
                    None => return cut("an attribute value with no quotes"),
                };
                j += 1;
                let vs = j;
                while j < b.len() && b[j] != q {
                    j += 1;
                }
                if j >= b.len() {
                    return cut("an attribute value is not closed");
                }
                spans.push((key, vs..j));
                j += 1;
            }
        }
    }
    Ok(Step::Tag(j, name, closing, self_closing))
}

/// A document that arrives in pieces of bytes. Only what is not read yet is held. Whether it is UTF-8 and whether it is well formed are told at the end, by [`Stream::finish`]:
/// a caller can then say what is wrong in the same order as a reader that has the whole document.
#[derive(Default)]
pub(crate) struct Stream {
    pending: Vec<u8>,
    /// How much of `pending` is known to be UTF-8.
    valid: usize,
    /// A piece of markup that is not whole is looked at again only when this much is held, so a huge one is not walked once per piece.
    retry_at: usize,
    tags: usize,
    spans: Vec<Span>,
    not_utf8: bool,
    error: Option<FormatError>,
}

impl Stream {
    pub(crate) fn feed(&mut self, piece: &[u8], on_tag: &mut dyn FnMut(&TagRef)) {
        if self.not_utf8 {
            return;
        }
        self.pending.extend_from_slice(piece);
        match std::str::from_utf8(&self.pending[self.valid..]) {
            Ok(_) => self.valid = self.pending.len(),
            Err(e) => {
                self.valid += e.valid_up_to();
                // with no length it is a character that the next piece completes
                if e.error_len().is_some() {
                    self.not_utf8 = true;
                    self.pending = Vec::new();
                    return;
                }
            }
        }
        if self.error.is_some() {
            self.drop_read(self.valid);
        } else if self.pending.len() >= self.retry_at {
            self.walk(false, on_tag);
        }
    }

    /// The end of the document: `Ok(false)` when it was not UTF-8, the first error of its form otherwise.
    pub(crate) fn finish(mut self, on_tag: &mut dyn FnMut(&TagRef)) -> Result<bool, FormatError> {
        if self.not_utf8 || self.valid != self.pending.len() {
            return Ok(false);
        }
        if self.error.is_none() {
            self.walk(true, on_tag);
        }
        match self.error {
            Some(e) => Err(e),
            None => Ok(true),
        }
    }

    fn drop_read(&mut self, n: usize) {
        self.pending.drain(..n);
        self.valid -= n;
    }

    fn walk(&mut self, end: bool, on_tag: &mut dyn FnMut(&TagRef)) {
        // `valid` bytes were checked as they came in
        let Ok(text) = std::str::from_utf8(&self.pending[..self.valid]) else {
            self.not_utf8 = true;
            return;
        };
        let mut i = 0;
        let mut waiting = false;
        loop {
            let Some(off) = text[i..].find('<') else {
                i = text.len();
                break;
            };
            i += off;
            let rest = &text[i..];
            match step(rest, end, &mut self.spans) {
                Ok(Step::Skip(n)) => i += n,
                Ok(Step::Tag(n, name, closing, self_closing)) => {
                    if self.tags >= MAX_TAGS {
                        self.error = Some(bad("too many tags"));
                        break;
                    }
                    self.tags += 1;
                    on_tag(&TagRef {
                        text: rest,
                        name,
                        spans: &self.spans,
                        closing,
                        self_closing,
                    });
                    i += n;
                }
                Ok(Step::More) => {
                    waiting = true;
                    break;
                }
                Err(e) => {
                    self.error = Some(e);
                    break;
                }
            }
        }
        if self.error.is_some() {
            i = self.valid;
        }
        self.drop_read(i);
        // nothing of this markup could be read: wait until twice as much is held
        self.retry_at = if waiting && i == 0 {
            self.pending.len().saturating_mul(2)
        } else {
            0
        };
    }
}

/// Reads every tag of a document in order.
pub fn tags(text: &str) -> Result<Vec<Tag>, FormatError> {
    let mut out = Vec::new();
    let mut spans = Vec::new();
    let mut i = 0;
    while let Some(off) = text[i..].find('<') {
        i += off;
        let rest = &text[i..];
        match step(rest, true, &mut spans)? {
            Step::Skip(n) => i += n,
            Step::Tag(n, name, closing, self_closing) => {
                if out.len() >= MAX_TAGS {
                    return Err(bad("too many tags"));
                }
                let tag = TagRef {
                    text: rest,
                    name,
                    spans: &spans,
                    closing,
                    self_closing,
                };
                out.push(tag.to_tag());
                i += n;
            }
            // not given when the text is whole
            Step::More => break,
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_tags_and_attributes() {
        let t = tags("<?xml version=\"1.0\"?><!-- c --><model unit='millimeter'><vertex x=\"1\" y = \"2.5\" z=\"0\"/></model>").unwrap();
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].name, "model");
        assert_eq!(t[0].attr("unit"), Some("millimeter"));
        assert!(t[1].self_closing);
        assert_eq!(t[1].attr("y"), Some("2.5"));
        assert!(t[2].closing);
    }

    #[test]
    fn entities_are_replaced_and_escaped_back() {
        assert_eq!(
            unescape("a &amp; b &lt;&#65;&#x42;&gt; &quot;&apos; &bogus; &"),
            "a & b <AB> \"' &bogus; &"
        );
        assert_eq!(escape("a<b>&\"'"), "a&lt;b&gt;&amp;&quot;&apos;");
        let t = tags("<a k=\"x &amp; y\"/>").unwrap();
        assert_eq!(t[0].attr("k"), Some("x & y"));
    }

    #[test]
    fn a_quoted_greater_than_does_not_end_a_tag() {
        let t = tags("<a k=\"1>2\"><b/></a>").unwrap();
        assert_eq!(t[0].attr("k"), Some("1>2"));
        assert_eq!(t.len(), 3);
    }

    #[test]
    fn malformed_documents_are_errors() {
        for bad in [
            "<a",
            "<a k>",
            "<a k=1/>",
            "<a k=\"1/>",
            "<!-- x",
            "<a / >",
            "<>",
            "<?x",
            "<![CDATA[ x",
        ] {
            assert!(tags(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_entity_declaration_is_refused() {
        assert!(tags("<!DOCTYPE a [<!ENTITY x \"y\">]><a/>").is_err());
        assert!(tags("<!DOCTYPE html><a/>").is_ok());
    }

    #[test]
    fn text_between_tags_is_ignored() {
        let t = tags("<a>some text <b/> more</a>").unwrap();
        assert_eq!(t.len(), 3);
    }
}
