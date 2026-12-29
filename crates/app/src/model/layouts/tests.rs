mod hostile;
mod look;
mod mistakes;
mod schema;
mod usual;
mod writing;

use super::*;
use crate::model::blocks::{Ask, Asks, LookNumbers, Node, arrange};

/// A layout whose root is `root`.
fn file(root: &str) -> String {
    format!(r#"{{ "format": 1, "root": {root} }}"#)
}

fn tree(root: &str) -> Node {
    read(&file(root)).expect("a layout").tree(&LookNumbers::default())
}

/// The mistake in a layout whose root is `root`.
fn mistake(root: &str) -> Mistake {
    read(&file(root)).expect_err("a mistake in it")
}

#[test]
fn yoris_own_file_has_no_mistake_and_nothing_passed_over() {
    assert_eq!(read(YORIS_FILE).expect("Yori's own file").notices, []);
}
