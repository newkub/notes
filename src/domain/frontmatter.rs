//! Frontmatter helpers — `---` fenced `tags: [a, b]` block at the top of a
//! note. Pure string functions; no I/O.
//!
//! Layout:
//! ```text
//! ---
//! tags: [rust, cli]
//! ---
//! # Title
//! ```

/// Fence line that opens/closes the frontmatter block.
const FENCE: &str = "---";

/// `true` when `content` starts with a `---` fence line.
#[must_use]
pub fn has_frontmatter(content: &str) -> bool {
    content
        .lines()
        .next()
        .is_some_and(|l| l.trim() == FENCE)
}

/// Locate the frontmatter body: `(start_line, end_line_exclusive)` line
/// indices, or `None` when there is no complete block.
fn block_lines(content: &str) -> Option<(usize, usize)> {
    if !has_frontmatter(content) {
        return None;
    }
    let mut start = None;
    for (i, line) in content.lines().enumerate() {
        if i == 0 {
            continue;
        }
        if line.trim() == FENCE {
            return start.map(|s| (s, i + 1));
        }
        if start.is_none() && !line.trim().is_empty() {
            start = Some(i);
        }
    }
    None
}

/// Parse the `tags:` value inside frontmatter → tag list.
/// Accepts `tags: [a, b]`, `tags: a, b`, or `tags: single`.
#[must_use]
pub fn parse_tags_value(raw: &str) -> Vec<String> {
    let v = raw.trim();
    let v = v
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(v);
    v.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// Tags declared in `content`'s frontmatter (empty when absent/malformed).
#[must_use]
pub fn tags(content: &str) -> Vec<String> {
    let Some((s, e)) = block_lines(content) else {
        return vec![];
    };
    for line in content.lines().skip(s).take(e.saturating_sub(s)) {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("tags") {
            if let Some(v) = rest.trim_start().strip_prefix(':') {
                return parse_tags_value(v);
            }
        }
    }
    vec![]
}

/// Content with frontmatter `tags:` set to `tags`.
///
/// - Existing frontmatter: replaces the `tags:` line, or inserts one right
///   after the opening fence when missing.
/// - No frontmatter and `tags` non-empty: prepends a new block.
/// - `tags` empty and no frontmatter: returns `content` unchanged.
#[must_use]
pub fn with_tags(content: &str, tags: &[String]) -> String {
    let tag_names: Vec<String> = tags
        .iter()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();

    if let Some((_s, e)) = block_lines(content) {
        let lines: Vec<&str> = content.lines().collect();
        let mut out: Vec<String> = Vec::with_capacity(lines.len() + 2);
        out.push(lines[0].to_string());
        let mut replaced = false;
        for line in lines.iter().skip(1).take(e.saturating_sub(1)) {
            let t = line.trim();
            if !replaced && t == FENCE {
                // closing fence — insert tags line before it if still needed
                if !tag_names.is_empty() {
                    out.push(format!("tags: [{}]", tag_names.join(", ")));
                }
                out.push(line.to_string());
                replaced = true;
                continue;
            }
            if !replaced
                && t
                    .strip_prefix("tags")
                    .is_some_and(|r| r.trim_start().starts_with(':'))
            {
                if !tag_names.is_empty() {
                    out.push(format!("tags: [{}]", tag_names.join(", ")));
                }
                replaced = true;
                continue;
            }
            out.push(line.to_string());
        }
        // Unclosed/edge cases fall through to appending remaining lines.
        for line in lines.iter().skip(e.min(lines.len())) {
            out.push(line.to_string());
        }
        let mut result = out.join("\n");
        if content.ends_with('\n') {
            result.push('\n');
        }
        return result;
    }

    if tag_names.is_empty() {
        return content.to_string();
    }
    let mut result = format!("{FENCE}\ntags: [{}]\n{FENCE}\n\n", tag_names.join(", "));
    result.push_str(content);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bracket_list() {
        let c = "---\ntags: [rust, cli notes]\n---\n# Hi\n";
        assert_eq!(tags(c), vec!["rust".to_string(), "cli notes".to_string()]);
        assert!(has_frontmatter(c));
    }

    #[test]
    fn no_frontmatter() {
        assert!(tags("# Hi\n").is_empty());
        assert!(!has_frontmatter("# Hi\n"));
    }

    #[test]
    fn adds_block() {
        let out = with_tags("# Hi\n", &["a".to_string(), "b".to_string()]);
        assert!(out.starts_with("---\ntags: [a, b]\n---\n"));
        assert_eq!(tags(&out), vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn replaces_existing() {
        let c = "---\ntags: [old]\nother: x\n---\nbody\n";
        let out = with_tags(c, &["new".to_string()]);
        assert_eq!(tags(&out), vec!["new".to_string()]);
        assert!(out.contains("other: x"));
    }

    #[test]
    fn inserts_when_missing() {
        let c = "---\nfoo: bar\n---\nbody\n";
        let out = with_tags(c, &["t".to_string()]);
        assert_eq!(tags(&out), vec!["t".to_string()]);
        assert!(out.contains("foo: bar"));
    }
}
