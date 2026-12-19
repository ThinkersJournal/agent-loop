// SPDX-License-Identifier: MIT OR Apache-2.0
//! Session ids as key-safe names, shared by the blob store, the inbox and the record log.

/// `session` as a file-name-safe string. Empty is not a session.
///
/// Only lowercase ASCII letters, digits, `-` and `_` are kept; every other byte, **uppercase letters included**, becomes `%XX`,
/// so two ids never share a name on a case-insensitive filesystem. The result starts with `s_`, so it is never a Windows device
/// name (`con`, `nul`, `aux`, ...), which Windows reads as a device whatever the extension.
pub(crate) fn encode(session: &str) -> Option<String> {
    if session.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(session.len() + 2);
    out.push_str("s_");
    for b in session.bytes() {
        if b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_' {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::encode;

    #[test]
    fn lowercase_digits_dash_and_underscore_are_kept_and_everything_else_is_percent_encoded() {
        assert_eq!(encode("abc-_09").as_deref(), Some("s_abc-_09"));
        // Uppercase is encoded (case-insensitive file systems), and so are dots, spaces, `%` and non-ASCII bytes.
        assert_eq!(encode("A").as_deref(), Some("s_%41"));
        assert_eq!(encode("a.b").as_deref(), Some("s_a%2Eb"));
        assert_eq!(encode("a b").as_deref(), Some("s_a%20b"));
        assert_eq!(encode("%").as_deref(), Some("s_%25"));
        assert_eq!(encode("é").as_deref(), Some("s_%C3%A9"));
        // Each of the four kept classes on its own, so none can be dropped or widened unnoticed.
        for (s, want) in [
            ("a", "s_a"),
            ("z", "s_z"),
            ("0", "s_0"),
            ("9", "s_9"),
            ("-", "s_-"),
            ("_", "s__"),
        ] {
            assert_eq!(encode(s).as_deref(), Some(want), "{s}");
        }
        for (s, want) in [
            ("`", "s_%60"),
            ("{", "s_%7B"),
            ("/", "s_%2F"),
            (":", "s_%3A"),
            (".", "s_%2E"),
            ("`", "s_%60"),
        ] {
            assert_eq!(encode(s).as_deref(), Some(want), "{s}");
        }
        assert_eq!(encode(""), None);
    }
}
