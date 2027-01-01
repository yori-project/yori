//! Object edits leave neighboring values, including opaque JSON, alone.
use super::{Value, Verification, WriteError, write};

pub(super) fn set(text: &str, key: &str, value: &str) -> Result<String, WriteError> {
    let object = Value::all_of(text).map_err(|_| Verification)?;
    write::apply(text, vec![write::edit(text, object, key, value).ok_or(Verification)?])
}

pub(super) fn without(text: &str, keys: &[&str]) -> Result<String, WriteError> {
    let fields = Value::all_of(text).map_err(|_| Verification)?.fields().ok_or(Verification)?;
    let mut output = String::new();
    let mut start = 1;
    for (name, value) in fields {
        let range = value.range_in(text);
        if !keys.contains(&name.as_str()) {
            if output.is_empty() {
                output.push('{');
                let first = &text[start..range.end];
                output.push_str(if start == 1 { first } else { first.trim_start().trim_start_matches(',') });
            } else {
                output.push_str(&text[start..range.end]);
            }
        }
        start = range.end;
    }
    if output.is_empty() {
        output.push('{');
    }
    output.push_str(&text[start..]);
    Ok(output)
}
