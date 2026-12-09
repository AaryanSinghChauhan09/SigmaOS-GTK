//! GResource bundle model: `.gresource.xml` manifest parsing and
//! resource-path lookup.
//!
//! Faithful to GLib's GResource format: `<gresources>` contains one or
//! more `<gresource prefix="/org/app">` sections listing `<file>`
//! entries (with optional `compressed`, `preprocess`, `alias`,
//! `locale` attributes) and `<alias name="..." target="..."/>`.
//! Resource paths are `/prefix/path` lookups.
#![forbid(unsafe_code)]
use std::collections::BTreeMap;

/// One `<file>` entry in a gresource section.
#[derive(Debug, Clone, PartialEq)]
pub struct FileEntry {
    /// Path relative to the section prefix (e.g. "ui/main.ui").
    pub path: String,
    /// Source file on disk (optional; may be generated).
    pub source: Option<String>,
    /// `compressed` attribute ("true"/"zlib" etc.).
    pub compressed: Option<String>,
    /// `preprocess` attribute (e.g. "xml-stripblanks", "to-pixdata").
    pub preprocess: Vec<String>,
    /// `locale` attribute — gettext translation domain marker.
    pub locale: Option<String>,
}

/// One `<alias>` entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Alias {
    /// Alias name relative to prefix.
    pub name: String,
    /// Alias target relative to prefix.
    pub target: String,
}

/// One `<gresource prefix="...">` section.
#[derive(Debug, Clone)]
pub struct Section {
    /// Path prefix (e.g. "/org/example/App").
    pub prefix: String,
    /// File entries.
    pub files: Vec<FileEntry>,
    /// Alias entries.
    pub aliases: Vec<Alias>,
}

impl Section {
    /// Full resource path for a file.
    pub fn full_path(&self, file: &FileEntry) -> String {
        format!("{}/{}", self.prefix.trim_end_matches('/'), file.path)
    }
}

/// Whole parsed manifest.
#[derive(Debug, Clone, Default)]
pub struct GResourceManifest {
    /// Sections in file order.
    pub sections: Vec<Section>,
}

impl GResourceManifest {
    /// Look up the file entry for a full resource path
    /// ("/org/app/ui/main.ui"). Follows aliases.
    pub fn lookup(&self, path: &str) -> Option<(&Section, &FileEntry)> {
        // strip leading /
        let p = path.trim_start_matches('/');
        for sec in &self.sections {
            let pref = sec.prefix.trim_start_matches('/');
            if let Some(rest) = p.strip_prefix(pref).and_then(|r| r.strip_prefix('/')) {
                // try alias first
                for a in &sec.aliases {
                    if a.name == rest {
                        return self.lookup_in(sec, &a.target);
                    }
                }
                for f in &sec.files {
                    if f.path == rest {
                        return Some((sec, f));
                    }
                }
            }
        }
        None
    }

    fn lookup_in<'a>(
        &'a self,
        sec: &'a Section,
        rel: &str,
    ) -> Option<(&'a Section, &'a FileEntry)> {
        for a in &sec.aliases {
            if a.name == rel {
                return self.lookup_in(sec, &a.target);
            }
        }
        for f in &sec.files {
            if f.path == rel {
                return Some((sec, f));
            }
        }
        None
    }

    /// All file paths across sections.
    pub fn all_paths(&self) -> Vec<String> {
        let mut out = Vec::new();
        for s in &self.sections {
            for f in &s.files {
                out.push(s.full_path(f));
            }
        }
        out
    }
}

// ---------- minimal XML parse (attribute-focused) ----------

fn parse_attrs(s: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let start = i;
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'-' || b[i] == b'_') {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let key = &s[start..i];
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() || b[i] != b'=' {
            continue;
        }
        i += 1;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
            let q = b[i];
            i += 1;
            let vs = i;
            while i < b.len() && b[i] != q {
                i += 1;
            }
            map.insert(key.to_string(), s[vs..i].to_string());
            i += 1;
        }
    }
    map
}

/// One XML item: open tag, close tag, or text.
#[derive(Debug)]
enum Elem {
    Open {
        name: String,
        attrs: BTreeMap<String, String>,
    },
    Close {
        name: String,
    },
    Text(String),
}

/// Scan XML for elements, comments, PIs, and text.
fn elements(xml: &str) -> Vec<Elem> {
    let mut out = Vec::new();
    let b = xml.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' {
            let start = i;
            while i < b.len() && b[i] != b'<' {
                i += 1;
            }
            let text = xml[start..i].trim();
            if !text.is_empty() {
                out.push(Elem::Text(text.to_string()));
            }
            continue;
        }
        if xml[i..].starts_with("<!--") {
            match xml[i..].find("-->") {
                Some(e) => i += e + 3,
                None => break,
            };
            continue;
        }
        if xml[i..].starts_with("<?") || xml[i..].starts_with("<!") {
            match xml[i..].find('>') {
                Some(e) => i += e + 1,
                None => break,
            };
            continue;
        }
        let mut j = i + 1;
        let mut quote = 0u8;
        while j < b.len() {
            let c = b[j];
            if quote != 0 {
                if c == quote {
                    quote = 0;
                }
            } else if c == b'"' || c == b'\'' {
                quote = c;
            } else if c == b'>' {
                break;
            }
            j += 1;
        }
        let inner = xml[i + 1..j.min(b.len())].trim();
        let closing = inner.starts_with('/');
        let inner = inner.trim_start_matches('/').trim();
        if !inner.is_empty() {
            let self_close = !closing && inner.ends_with('/');
            let inner = inner.trim_end_matches('/').trim();
            if !inner.is_empty() {
                let sp = inner.find(char::is_whitespace);
                let (name, attr_src) = match sp {
                    Some(p) => (&inner[..p], &inner[p..]),
                    None => (inner, ""),
                };
                let name = name.to_string();
                let attrs = parse_attrs(attr_src);
                if closing {
                    out.push(Elem::Close { name });
                } else {
                    out.push(Elem::Open {
                        name: name.clone(),
                        attrs,
                    });
                    if self_close {
                        out.push(Elem::Close { name });
                    }
                }
            }
        }
        i = (j + 1).min(b.len());
    }
    out
}

/// Parse a `.gresource.xml` manifest.
pub fn parse(xml: &str) -> Result<GResourceManifest, String> {
    let mut m = GResourceManifest::default();
    let mut cur: Option<Section> = None;
    let mut pending_file: Option<FileEntry> = None;
    for el in elements(xml) {
        match el {
            Elem::Text(t) => {
                if let Some(f) = pending_file.as_mut() {
                    if f.path.is_empty() {
                        f.path = t;
                    }
                }
            }
            Elem::Open { name, attrs } => match name.as_str() {
                "gresource" => {
                    if let Some(s) = cur.take() {
                        m.sections.push(s);
                    }
                    cur = Some(Section {
                        prefix: attrs.get("prefix").cloned().unwrap_or_default(),
                        files: Vec::new(),
                        aliases: Vec::new(),
                    });
                }
                "file" => {
                    if let Some(s) = cur.as_mut() {
                        let mut f = FileEntry {
                            path: attrs.get("name").cloned().unwrap_or_default(),
                            source: attrs.get("source").cloned(),
                            compressed: attrs.get("compressed").cloned(),
                            preprocess: attrs
                                .get("preprocess")
                                .map(|p| p.split(',').map(str::to_string).collect())
                                .unwrap_or_default(),
                            locale: attrs.get("locale").cloned(),
                        };
                        if f.path.is_empty() {
                            pending_file = Some(FileEntry {
                                path: String::new(),
                                source: f.source.take(),
                                compressed: f.compressed.take(),
                                preprocess: std::mem::take(&mut f.preprocess),
                                locale: f.locale.take(),
                            });
                        } else {
                            s.files.push(f);
                        }
                    }
                }
                "alias" => {
                    if let Some(s) = cur.as_mut() {
                        s.aliases.push(Alias {
                            name: attrs.get("name").cloned().unwrap_or_default(),
                            target: attrs.get("target").cloned().unwrap_or_default(),
                        });
                    }
                }
                _ => {}
            },
            Elem::Close { name } => {
                if name == "file" {
                    if let (Some(s), Some(f)) = (cur.as_mut(), pending_file.take()) {
                        s.files.push(f);
                    }
                }
                if name == "gresource" {
                    if let Some(s) = cur.take() {
                        m.sections.push(s);
                    }
                }
            }
        }
    }
    if let Some(s) = cur.take() {
        m.sections.push(s);
    }
    if let Some(f) = pending_file {
        // file at EOF without close — still record under last section
        if let Some(s) = m.sections.last_mut() {
            s.files.push(f);
        }
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<gresources>
  <gresource prefix="/org/example/App">
    <file compressed="true" preprocess="xml-stripblanks">ui/main.ui</file>
    <file>icons/app.svg</file>
    <file locale="true">po/app.mo</file>
    <alias name="main-window.ui" target="ui/main.ui"/>
  </gresource>
  <gresource prefix="/org/example/Lib">
    <file>data/schema.json</file>
  </gresource>
</gresources>"#;

    #[test]
    fn parses_sections_and_files() {
        let m = parse(XML).unwrap();
        assert_eq!(m.sections.len(), 2);
        let s = &m.sections[0];
        assert_eq!(s.prefix, "/org/example/App");
        assert_eq!(s.files.len(), 3);
        assert_eq!(s.files[0].compressed.as_deref(), Some("true"));
        assert_eq!(s.files[0].preprocess, vec!["xml-stripblanks"]);
        assert_eq!(s.files[2].locale.as_deref(), Some("true"));
        assert_eq!(s.aliases.len(), 1);
    }

    #[test]
    fn lookup_and_alias() {
        let m = parse(XML).unwrap();
        let (_, f) = m.lookup("/org/example/App/ui/main.ui").unwrap();
        assert_eq!(f.path, "ui/main.ui");
        // alias resolves
        let (_, f2) = m.lookup("/org/example/App/main-window.ui").unwrap();
        assert_eq!(f2.path, "ui/main.ui");
        // other section
        let (_, f3) = m.lookup("org/example/Lib/data/schema.json").unwrap();
        assert_eq!(f3.path, "data/schema.json");
        assert!(m.lookup("/nope").is_none());
    }

    #[test]
    fn all_paths() {
        let m = parse(XML).unwrap();
        let paths = m.all_paths();
        assert_eq!(paths.len(), 4);
        assert!(paths.contains(&"/org/example/App/icons/app.svg".to_string()));
    }
}
