//! Rules for public identifiers and display controls at output boundaries.

pub(crate) const MAX_PUBLIC_LABEL_BYTES: usize = 256;

/// Syntax validation cannot classify opaque credentials. Callers must select
/// public labels independently of connection details.
pub(crate) fn is_public_label(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_PUBLIC_LABEL_BYTES
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
        && value.bytes().any(|byte| byte.is_ascii_alphanumeric())
}

pub(crate) fn public_label(value: &str) -> Option<String> {
    is_public_label(value).then(|| value.to_owned())
}

/// Preserve visible Unicode text while making terminal and bidirectional
/// controls visible when rendering untrusted strings.
pub(crate) fn is_display_control(ch: char) -> bool {
    ch.is_control()
        || matches!(
            ch,
            '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}
