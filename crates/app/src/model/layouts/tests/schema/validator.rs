//! JSON Schema, as much of it as the layouts' schema uses: a keyword it
//! doesn't know fails the test that meets it.

use serde_json::Value;

/// Words about a schema, which take nothing out.
const ABOUT: [&str; 6] = ["$schema", "title", "description", "definitions", "then", "else"];

pub(super) struct Validator<'s> {
    whole: &'s Value,
}

impl<'s> Validator<'s> {
    pub(super) fn of(whole: &'s Value) -> Validator<'s> {
        Validator { whole }
    }

    pub(super) fn accepts(&self, value: &Value) -> bool {
        self.takes(self.whole, value)
    }

    fn takes(&self, schema: &Value, value: &Value) -> bool {
        let Value::Object(rules) = schema else { return schema.as_bool().expect("a schema") };
        rules.iter().filter(|(word, _)| !ABOUT.contains(&word.as_str())).all(|(word, rule)| match word.as_str() {
            "$ref" => self.takes(self.named(rule), value),
            "anyOf" => all(rule).iter().any(|schema| self.takes(schema, value)),
            "allOf" => all(rule).iter().all(|schema| self.takes(schema, value)),
            "if" => {
                rules.get(if self.takes(rule, value) { "then" } else { "else" }).is_none_or(|s| self.takes(s, value))
            }
            "enum" => all(rule).contains(value),
            "const" => rule == value,
            "type" => is_a(rule, value),
            "minimum" | "exclusiveMinimum" | "maximum" => value.as_f64().is_none_or(|n| in_range(word, rule, n)),
            "pattern" => value.as_str().is_none_or(|text| matches_id(rule.as_str().unwrap(), text)),
            "properties" | "additionalProperties" | "required" | "minProperties" | "maxProperties" => {
                value.as_object().is_none_or(|_| self.takes_fields(word, rule, rules, value))
            }
            "items" | "minItems" | "maxItems" | "uniqueItems" => {
                value.as_array().is_none_or(|list| self.takes_items(word, rule, list))
            }
            unknown => panic!("`{unknown}` isn't one this validator knows"),
        })
    }

    fn named(&self, rule: &Value) -> &Value {
        let path = rule.as_str().unwrap().strip_prefix('#').unwrap();
        self.whole.pointer(path).unwrap_or_else(|| panic!("nothing is at {path}"))
    }

    fn takes_fields(&self, word: &str, rule: &Value, rules: &serde_json::Map<String, Value>, value: &Value) -> bool {
        let fields = value.as_object().unwrap();
        match word {
            "properties" => {
                let schemas = rule.as_object().unwrap();
                schemas.iter().all(|(name, schema)| fields.get(name).is_none_or(|value| self.takes(schema, value)))
            }
            "additionalProperties" => {
                assert_eq!(rule, false);
                fields.keys().all(|name| rules["properties"].get(name).is_some())
            }
            "required" => all(rule).iter().all(|name| fields.contains_key(name.as_str().unwrap())),
            "minProperties" => fields.len() as u64 >= rule.as_u64().unwrap(),
            _ => fields.len() as u64 <= rule.as_u64().unwrap(),
        }
    }

    fn takes_items(&self, word: &str, rule: &Value, list: &[Value]) -> bool {
        match word {
            "items" if rule.is_array() => all(rule).iter().zip(list).all(|(schema, item)| self.takes(schema, item)),
            "items" => list.iter().all(|item| self.takes(rule, item)),
            "minItems" => list.len() as u64 >= rule.as_u64().unwrap(),
            "maxItems" => list.len() as u64 <= rule.as_u64().unwrap(),
            _ => list.iter().enumerate().all(|(i, item)| !list[..i].contains(item)),
        }
    }
}

fn all(rule: &Value) -> &Vec<Value> {
    rule.as_array().expect("a list")
}

fn in_range(word: &str, rule: &Value, n: f64) -> bool {
    let bound = rule.as_f64().unwrap();
    match word {
        "minimum" => n >= bound,
        "maximum" => n <= bound,
        _ => n > bound,
    }
}

fn is_a(rule: &Value, value: &Value) -> bool {
    match rule.as_str().unwrap() {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "number" => value.is_number(),
        "integer" => value.as_f64().is_some_and(|n| n.fract() == 0.0),
        other => panic!("`{other}` isn't one this validator knows"),
    }
}

/// Whether `text` matches the one pattern there is, that of a node's name.
fn matches_id(pattern: &str, text: &str) -> bool {
    assert_eq!(pattern, super::made::id_pattern());
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
    (1..=64).contains(&text.len()) && text.chars().all(plain)
}
