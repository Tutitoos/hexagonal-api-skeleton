use std::time::SystemTime;

/// Event type of a course creation. Subscribers match on it.
pub const COURSE_CREATED: &str = "course.created";

/// What an aggregate needs from the outside to record an event. The use case provides it: the domain never reads the clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventMeta {
    pub event_id: String,
    pub occurred_on: SystemTime,
}

/// JSON string literal with the escapes RFC 8259 requires. Keeps `domain` free of a serializer.
pub(crate) fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_string_escapes_quotes_backslashes_and_control_characters() {
        assert_eq!(json_string("a\"b\\c\nd\u{1}"), "\"a\\\"b\\\\c\\nd\\u0001\"");
    }

    #[test]
    fn json_string_keeps_non_ascii_text_as_is() {
        assert_eq!(json_string("Cálculo"), "\"Cálculo\"");
    }
}
