//! The faults of the values of a stamp.

use crate::prompt;

/// Whether a stamp can hold a value as one plain line: it holds no control character, no line or
/// paragraph separator, and no white space at its start or end.
pub(crate) fn one_line(value: &str) -> bool {
    let broken = value
        .chars()
        .any(|c| c.is_control() || c == '\u{2028}' || c == '\u{2029}');
    !broken && value.trim() == value
}

/// The name of the first value that a stamp cannot hold as one plain line, or `None`.
pub(crate) fn stamp_fault_in(values: &[(&'static str, String)]) -> Option<&'static str> {
    values
        .iter()
        .find_map(|(name, value)| (prompt::STAMPED.contains(name) && !one_line(value)).then_some(*name))
}

/// One field of a stamp stays one line, and one that a comment may trim. The fault is said by name.
pub(crate) fn stamp_fault(values: &[(&'static str, String)]) -> Option<String> {
    stamp_fault_in(values).map(|name| {
        format!(
            "the value of '--{}' holds a control character or a line break, or white space at its start or end, and a stamp holds it as one line",
            name
        )
    })
}
