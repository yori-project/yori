//! Order the named colours once, at read time. Resolve them against the
//! incoming theme only when it changes.
use super::{ColorRef, Colour};
use crate::model::theme::Theme;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Assignment {
    pub name: String,
    pub colors: Vec<Colour>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Changes(Vec<Assignment>);

impl Changes {
    pub fn ordered(mut pending: Vec<Assignment>) -> Result<Self, String> {
        let explicit = pending.iter().map(|a| a.name.clone()).collect::<std::collections::HashSet<_>>();
        let mut sorted = Vec::new();
        while !pending.is_empty() {
            let Some(i) = pending.iter().position(|a| dependency(a, &pending, &explicit).is_none()) else {
                return Err(first_cycle(&pending, &explicit));
            };
            sorted.push(pending.remove(i));
        }
        Ok(Self(sorted))
    }

    pub fn apply(&self, theme: &mut Theme) {
        if self.0.is_empty() {
            return;
        }
        let mut incoming = theme.clone();
        // Let the layout's UI win over inherited card colours before applying
        // any explicit card values, irrespective of dependency order.
        if let Some(chrome) = &mut theme.chrome {
            let keep = |(key, _): &(String, _)| !self.0.iter().any(|a| a.name.strip_prefix("ui.") == Some(key));
            chrome.sidebar.retain(keep);
            chrome.strip.retain(keep);
        }
        for assignment in &self.0 {
            let key = assignment.name.as_str();

            let values = assignment
                .colors
                .iter()
                .map(|c| {
                    let is_self = matches!(&c.value,ColorRef::Named(name) if name==key);
                    let mut value = if is_self { c.resolve(&mut incoming) } else { c.resolve(theme) };
                    if key.starts_with("look.") {
                        value.a = 255;
                    }
                    toml::Value::String(value.to_hex())
                })
                .collect::<Vec<_>>();
            let value = if values.len() == 1 { values[0].clone() } else { toml::Value::Array(values) };
            theme.set_layout_colour(key, value);
        }
    }
}

fn dependency(a: &Assignment, pending: &[Assignment], explicit: &std::collections::HashSet<String>) -> Option<usize> {
    a.colors.iter().find_map(|c| {
        let ColorRef::Named(name) = &c.value else { return None };
        if *name == a.name {
            return None;
        }
        if !explicit.contains(name)
            && let Some(key) = name.strip_prefix("chrome.sidebar.").or_else(|| name.strip_prefix("chrome.strip."))
        {
            return pending.iter().position(|other| other.name.strip_prefix("ui.") == Some(key));
        }
        pending.iter().position(|other| other.name == *name)
    })
}

/// Follow a chain into its cycle, then name the earliest member in file order.
fn first_cycle(pending: &[Assignment], explicit: &std::collections::HashSet<String>) -> String {
    let mut chain = Vec::new();
    let mut i = 0;
    loop {
        if let Some(start) = chain.iter().position(|&index| index == i) {
            let index = chain[start..].iter().copied().min().unwrap_or(i);
            return pending[index].name.clone();
        }
        chain.push(i);
        i = dependency(&pending[i], pending, explicit).expect("every remaining name depends on another");
    }
}
