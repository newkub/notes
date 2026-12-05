//! Domain layer — pure helpers shared by use cases. No I/O, no framework deps.

pub mod frontmatter;

/// First line of an encrypted ("locked") note file.
pub const LOCK_MARKER: &str = "CLI-NOTES-LOCKED:v1";

/// `true` when `content` is a locked note (marker line + base64 payload).
#[must_use]
pub fn is_locked_content(content: &str) -> bool {
    content.lines().next().is_some_and(|l| l.trim() == LOCK_MARKER)
}

/// Human-readable byte size: `0 B`, `512 B`, `1.4 KB`, `2.0 MB`, ...
#[must_use]
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::format_size;

    #[test]
    fn sizes() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(2048), "2.0 KB");
    }
}
