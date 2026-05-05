use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Document {
    pub frontmatter: Option<String>,
    pub body: String,
    pub title: String,
    pub title_source: TitleSource,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TitleSource {
    Frontmatter,
    Heading,
    Filename,
    None,
}

pub fn parse_document(content: &str) -> Document {
    let (frontmatter, body) = split_frontmatter(content);
    let (title, title_source) = infer_title(body, frontmatter.as_deref());

    Document {
        frontmatter,
        body: body.to_string(),
        title,
        title_source,
    }
}

fn split_frontmatter(content: &str) -> (Option<String>, &str) {
    if let Some(rest) = content.strip_prefix("---\n").or_else(|| content.strip_prefix("---\r\n")) {
        if let Some(end_pos) = rest.find("\n---\n").or_else(|| rest.find("\n---\r\n")) {
            let fm = &rest[..end_pos];
            let body = &rest[end_pos + "\n---\n".len()..];
            return (Some(fm.to_string()), body);
        }
    }
    (None, content)
}

pub fn infer_title(body: &str, frontmatter: Option<&str>) -> (String, TitleSource) {
    if let Some(fm) = frontmatter {
        for line in fm.lines() {
            let trimmed = line.trim();
            if let Some(value) = trimmed.strip_prefix("title:") {
                let value = value.trim();
                let title = value
                    .strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
                    .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
                    .unwrap_or(value);
                if !title.is_empty() {
                    return (title.to_string(), TitleSource::Frontmatter);
                }
            }
        }
    }

    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(heading) = trimmed.strip_prefix("# ") {
            let title = heading.trim();
            if !title.is_empty() {
                return (title.to_string(), TitleSource::Heading);
            }
        }
        break;
    }

    (String::new(), TitleSource::None)
}

pub fn get_document_stats(content: &str) -> DocumentStats {
    let words = content.split_whitespace().count();
    let characters = content.chars().count();
    let paragraphs = content.lines().filter(|l| !l.trim().is_empty()).count();

    DocumentStats {
        words,
        characters,
        paragraphs,
    }
}

#[derive(Debug, Clone, Default)]
pub struct DocumentStats {
    pub words: usize,
    pub characters: usize,
    pub paragraphs: usize,
}

pub fn get_frontmatter_display_date(frontmatter: Option<&str>) -> Option<String> {
    let fm = frontmatter?;
    for line in fm.lines() {
        let trimmed = line.trim();
        if let Some(value) = trimmed.strip_prefix("date:") {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

pub fn update_frontmatter_in_text(text: &str, key: &str, value: &str) -> String {
    let (frontmatter, body) = split_frontmatter(text);

    if let Some(fm) = frontmatter {
        let mut lines: Vec<String> = fm.lines().map(|s| s.to_string()).collect();
        let mut found = false;
        for line in &mut lines {
            let trimmed = line.trim();
            if let Some(k) = trimmed.split_once(':').map(|(k, _)| k.trim()) {
                if k == key {
                    *line = format!("{}: {}", key, value);
                    found = true;
                    break;
                }
            }
        }
        if !found {
            lines.push(format!("{}: {}", key, value));
        }
        format!("---\n{}\n---\n{}", lines.join("\n"), body)
    } else {
        format!("---\n{}: {}\n---\n{}", key, value, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_document_with_frontmatter() {
        let content = "---\ntitle: Hello\n---\n\n# Heading\n\nBody text.";
        let doc = parse_document(content);
        assert_eq!(doc.title, "Hello");
        assert_eq!(doc.title_source, TitleSource::Frontmatter);
        assert_eq!(doc.body, "\n# Heading\n\nBody text.");
    }

    #[test]
    fn test_parse_document_with_heading() {
        let content = "# My Heading\n\nBody text.";
        let doc = parse_document(content);
        assert_eq!(doc.title, "My Heading");
        assert_eq!(doc.title_source, TitleSource::Heading);
    }

    #[test]
    fn test_parse_document_empty() {
        let content = "";
        let doc = parse_document(content);
        assert_eq!(doc.title, "");
        assert_eq!(doc.title_source, TitleSource::None);
    }

    #[test]
    fn test_document_stats() {
        let stats = get_document_stats("Hello world.\n\nSecond paragraph.");
        assert_eq!(stats.words, 4);
        assert_eq!(stats.paragraphs, 2);
    }
}
