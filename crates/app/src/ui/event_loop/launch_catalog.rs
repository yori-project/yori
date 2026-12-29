//! The agent catalog as the app starts with it: what it holds, and the
//! person's own marks over it.

use crate::language::{Languages, Said};
use crate::model::workspace::Workspace;
use crate::paths::Paths;

/// The agent catalog, and the harness's test catalog after it (only a harness
/// build reads it). What is wrong in that is added to `launch_problems`.
pub(super) fn load(workspace: &mut Workspace, launch_problems: &mut Vec<Said>) {
    let test_catalog = crate::model::catalog::test_catalog(std::env::var_os(crate::model::catalog::TEST_CATALOG));
    let (catalog, problems) = crate::model::catalog::Catalog::load(test_catalog.as_deref());
    for why in problems {
        eprintln!("yori-app: the test catalog: {why}");
        launch_problems.push(Said::AsSent(format!("the test catalog: {why}")));
    }
    workspace.catalog = catalog;
}

/// The person's own marks, over the catalog's.
pub(super) fn load_own_icons(workspace: &mut Workspace, paths: &Paths, launch_problems: &mut Vec<Said>) {
    workspace.own_icons = crate::model::own_icons::OwnIcons::new(paths.config.join(crate::model::own_icons::FOLDER));
    let (_, problems) = workspace.own_icons.apply(&mut workspace.catalog);
    for why in problems {
        eprintln!("yori-app: {}", Languages::english(&why));
        launch_problems.push(why);
    }
}
