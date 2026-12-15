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
