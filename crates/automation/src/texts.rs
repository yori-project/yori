//! Readers for `state`'s `texts`: every text a harness build's window draws,
//! each with where its words came from.

use serde_json::Value;

/// `text` and, all the way down, the values put into it.
pub fn parts(text: &Value) -> Vec<&Value> {
    let values = text["values"].as_array().into_iter().flatten().flat_map(parts);
    std::iter::once(text).chain(values).collect()
}
