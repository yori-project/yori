use super::*;

/// Every kind of action, comments, keys this version doesn't know and an
/// action of a kind it doesn't.
const FILE_TEXT: &str = r#"# Mine.

[[action]] # checks
id = "checks"
label = "Run checks" # daily
kind = "snippet"
snippet = "9b1e"
icon = "beaker"
later = 3

# Codex, beside.
[[action]]
id = "codex"
label = "Split with Codex"
kind = "agent"
agent = "codex"
in_pane = "split-right"
machines = ["macbook", "studio"]

[[action]]
id = "robot"
label = "From a newer version"
kind = "hologram"

[[action]]
label = "Changes"
kind = "panel"
panel = "changes"

[surfaces]
new_tab_menu = ["checks", "robot", "codex"] # the menu
show_detected_agents = false

[surfaces.sidebar]
pin = [
  # The editor first.
  "builtin:open-editor",
  "checks", # then mine
  "builtin:favourite-agent",
]
"#;

fn read(text: &str) -> QuickActions {
    let parsed = parse(text, &Surfaces::default()).unwrap();
    QuickActions { actions: parsed.actions, surfaces: parsed.surfaces }
}

fn problems(text: &str) -> Vec<String> {
    parse(text, &Surfaces::default())
        .unwrap()
        .problems
        .into_iter()
        .map(|p| match p.line {
            Some(l) => format!("line {l}: {}", p.message.in_english()),
            None => p.message.in_english(),
        })
        .collect()
}

fn action(id: &str, rest: &str) -> String {
    format!("[[action]]\nid = {id:?}\nlabel = \"L {id}\"\n{rest}\n")
}

fn mine(id: &str) -> Placed {
    Placed::Action(id.into())
}

fn snippet(label: &str, id: &str) -> Definition {
    let (icon, tint) = (ChosenIcon::Glyph(Glyph::Bolt), Tint::Lime);
    let does = Does::Snippet { id: id.into(), runs: Runs::Sent, icon, tint };
    Definition { label: label.into(), does, machines: Machines::Every }
}

/// The edit from `from` to what `change` makes of it.
fn edited(from: &QuickActions, change: impl FnOnce(&mut QuickActions)) -> Change {
    let mut to = from.clone();
    change(&mut to);
    Change::Edit(Box::new(Edited { from: from.clone(), to, named: Vec::new() }))
}

/// `text` with `change` made to what it says.
fn edit(text: &str, change: impl FnOnce(&mut QuickActions)) -> Result<String, String> {
    apply(text, &edited(&read(text), change))
}

/// `text` with action `i` saying `to`.
fn save(text: &str, i: usize, to: Definition) -> String {
    edit(text, |all| all.actions[i].definition = to).unwrap()
}

/// `text` with one more action.
fn add(text: &str, id: &str, definition: Definition) -> Result<String, String> {
    edit(text, |all| all.actions.push(Action { handle: id.into(), definition }))
}

#[test]
fn each_kind_is_read_and_one_this_version_doesnt_know_costs_only_itself() {
    let read = read(FILE_TEXT);
    let [checks, codex, changes] = read.actions.as_slice() else { panic!("{:?}", read.actions) };
    let icon = ChosenIcon::Glyph(Glyph::Beaker);
    let does = Does::Snippet { id: "9b1e".into(), runs: Runs::Sent, icon, tint: Tint::Lime };
    assert_eq!(checks.definition, Definition { label: "Run checks".into(), does, machines: Machines::Every });
    assert_eq!(codex.definition.does, Does::Agent { agent: Agent::Entry("codex".into()), opens: Opens::SplitRight });
    assert!(codex.definition.machines.include("MacBook") && !codex.definition.machines.include("macbook-2"));
    assert_eq!(changes.definition.does, Does::Panel(Panel::Changes));
    assert!(changes.handle.starts_with('~'), "no id: known by what it says");
    assert_eq!(problems(FILE_TEXT), ["line 23: this version has no quick action of the kind `hologram`"]);
}

#[test]
fn a_surface_shows_its_list_and_one_left_out_its_default() {
    let read = read(FILE_TEXT).surfaces;
    assert_eq!(read.list(Surface::NewTabMenu), [mine("checks"), mine("codex")], "the unusable one's place is skipped");
    assert!(!read.show_detected_agents);
    let editor = Placed::Builtin(Builtin::OpenEditor);
    assert_eq!(read.list(Surface::Pin), [editor.clone(), mine("checks"), Placed::FavouriteAgent]);
    let (terminal, copy) = (Placed::Builtin(Builtin::NewTerminal), Placed::Builtin(Builtin::CopyPath));
    assert_eq!(read.list(Surface::Folder), [Placed::Builtin(Builtin::PinToggle), terminal.clone(), copy.clone()]);
    let nothing_said = Surfaces::default();
    assert_eq!(nothing_said.list(Surface::Pin), [editor, terminal, Placed::FavouriteAgent]);
    assert_eq!(nothing_said.list(Surface::File), [copy]);
    assert!(nothing_said.list(Surface::PaneBar) == [Placed::Panel(Panel::RemoteDesktop)]);
    assert!(nothing_said.list(Surface::NewTabMenu).is_empty() && nothing_said.show_detected_agents);
    assert!(
        super::parse("[surfaces.sidebar]\npin = []\n", &nothing_said).unwrap().surfaces.list(Surface::Pin).is_empty()
    );
}

#[test]
fn an_entry_that_cant_be_used_is_reported_at_its_line() {
    for (rest, line, says) in [
        ("kind = \"snippet\"", 1, "no `snippet`"),
        ("snippet = \"a\"", 1, "no `kind`"),
        ("kind = 3", 4, "`kind` is text"),
        ("kind = \"snippet\"\nsnippet = \"a\"\nin_pane = \"above\"", 6, "`above` can't be"),
        ("kind = \"agent\"\nagent = \"codex\"\nin_pane = \"send\"", 6, "`send` can't be"),
        ("kind = \"panel\"\npanel = \"weather\"", 5, "`weather` can't be"),
        ("kind = \"extension\"\nextension = \"no-owner\"", 5, "`no-owner` can't be"),
        ("kind = \"builtin\"\nbuiltin = \"quit\"", 5, "`quit` can't be"),
        ("kind = \"builtin\"\nbuiltin = \"find\"\nmachines = []", 6, "never show"),
        ("kind = \"builtin\"\nbuiltin = \"find\"\nmachines = \"a\"", 6, "`machines` is a list"),
    ] {
        let text = format!("{}{}", action("bad", rest), action("good", "kind = \"builtin\"\nbuiltin = \"find\""));
        assert_eq!(read(&text).actions.iter().map(|a| a.handle.as_str()).collect::<Vec<_>>(), ["good"], "{rest}");
        let [problem] = problems(&text).try_into().unwrap_or_else(|p| panic!("{rest}: {p:?}"));
        assert!(problem.starts_with(&format!("line {line}: ")) && problem.contains(says), "{problem}");
    }
}

#[test]
fn an_icon_or_tint_that_cant_be_used_never_costs_the_action() {
    for (look, says) in
        [("icon = \"../up.svg\"", "icon"), ("icon = 4", "icon"), ("tint = \"puce\"", "tint"), ("icon = \"\"", "icon")]
    {
        let text = action("a", &format!("kind = \"snippet\"\nsnippet = \"s\"\n{look}"));
        assert_eq!(read(&text).actions[0].definition, snippet("L a", "s"), "{look}");
        let [problem] = problems(&text).try_into().unwrap_or_else(|p| panic!("{look}: {p:?}"));
        assert!(problem.starts_with("line 6: ") && problem.contains(says), "{problem}");
    }
    let text = action("a", "kind = \"snippet\"\nsnippet = \"s\"\nicon = \"my deploy.svg\"");
    let Does::Snippet { icon, .. } = read(&text).actions[0].definition.does.clone() else { panic!() };
    assert_eq!(icon, ChosenIcon::File("my deploy.svg".into()));
}

#[test]
fn actions_and_list_entries_are_bounded_and_repeats_and_strangers_arent_drawn() {
    let find = "kind = \"builtin\"\nbuiltin = \"find\"";
    let many: String = (0..70).map(|i| action(&format!("a{i}"), find)).collect();
    let names: Vec<String> = (0..70).map(|i| format!("\"a{i}\"")).collect();
    let text = format!("{many}[surfaces]\npane_bar = [{}]\n", names.join(", "));
    let read_all = read(&text);
    assert_eq!((read_all.actions.len(), read_all.surfaces.list(Surface::PaneBar).len()), (MAX_ACTIONS, MAX_PLACED));
    let said = problems(&text);
    assert!(said.iter().any(|p| p.contains("only the first 64 quick actions")), "{said:?}");
    assert!(said.iter().any(|p| p.contains("only the first 12 of this list")), "{said:?}");

    let list = "[surfaces]\npane_bar = [\"a\", \"gone\", \"a\", \"builtin:fly\"]\n";
    let text = format!("{}{list}", action("a", find));
    assert_eq!(read(&text).surfaces.list(Surface::PaneBar), [mine("a")]);
    let said = problems(&text);
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said.iter().all(|p| p.starts_with("line 7: ")), "{said:?}");
}

#[test]
fn what_needs_a_pane_is_reported_on_a_sidebar_row_and_stays_there() {
    let text = "[surfaces]\nnew_tab_menu = [\"builtin:find\"]\n[surfaces.sidebar]\nfile = [\"builtin:find\"]\n";
    assert_eq!(read(text).surfaces.list(Surface::File), [Placed::Builtin(Builtin::Find)]);
    let [problem] = problems(text).try_into().unwrap_or_else(|p| panic!("{p:?}"));
    assert!(problem.starts_with("line 4: ") && problem.contains("terminal's pane only"), "{problem}");
}

#[test]
fn a_list_that_isnt_one_keeps_what_its_surface_showed() {
    let last = parse("[surfaces]\npane_bar = [\"builtin:find\"]\n", &Surfaces::default()).unwrap().surfaces;
    for bad in ["pane_bar = 3", "pane_bar = [\"builtin:find\", 4]", "pane_bar = \"builtin:find\""] {
        let parsed = parse(&format!("[surfaces]\n{bad}\n"), &last).unwrap();
        assert_eq!(parsed.surfaces.list(Surface::PaneBar), [Placed::Builtin(Builtin::Find)], "{bad}");
        assert_eq!(parsed.problems.len(), 1, "{bad}");
    }
    assert_eq!(parse("surfaces = 3\n", &last).unwrap().surfaces, last);
    assert_eq!(parse("", &last).unwrap().surfaces, Surfaces::default(), "left out is the default");
}

#[test]
fn a_file_that_isnt_actions_is_one_problem_and_never_written_over() {
    for text in ["[[action]\n", "action = 3\n", "action = [{ id = \"a\" }]\n"] {
        assert_eq!(parse(text, &Surfaces::default()).unwrap_err().line, Some(1), "{text}");
        let one = Action { handle: "a".into(), definition: snippet("A", "a") };
        let change = edited(&QuickActions::default(), |all| all.actions.push(one));
        assert!(apply(text, &change).unwrap_err().contains("by hand"), "{text}");
    }
}

#[test]
fn a_new_action_goes_last_and_joins_its_lists_and_nothing_else_changes() {
    let deploy = || Action { handle: "new".into(), definition: snippet("Deploy", "d1") };
    let new = edit(FILE_TEXT, |all| {
        all.actions.push(deploy());
        for surface in [Surface::NewTabMenu, Surface::PaneBar, Surface::File] {
            all.append(surface, None, mine("new"));
        }
    });
    let new = new.unwrap();
    let entry = "\n[[action]]\nid = \"new\"\nlabel = \"Deploy\"\nkind = \"snippet\"\nsnippet = \"d1\"\n\
                 in_pane = \"send\"\nicon = \"bolt\"\ntint = \"lime\"\n";
    let expected = FILE_TEXT
        .replace("\"codex\"] # the menu", "\"codex\", \"new\"] # the menu")
        .replace("[surfaces]\n", "[surfaces]\npane_bar = [\"panel:remote-desktop\", \"new\"]\n")
        .replace("[surfaces.sidebar]\n", "[surfaces.sidebar]\nfile = [\"builtin:copy-path\", \"new\"]\n");
    assert_eq!(new, format!("{expected}{entry}"));
    // In an empty file, each in a table of its own.
    let first = edit("", |all| {
        all.actions.push(deploy());
        all.append(Surface::PaneBar, None, mine("new"));
    })
    .unwrap();
    assert!(first.starts_with("[[action]]\n") && first.ends_with("\npane_bar = [\"panel:remote-desktop\", \"new\"]\n"));
}

#[test]
fn an_edit_changes_only_its_values_and_keeps_line_ends_and_comments() {
    for text in [FILE_TEXT.to_string(), FILE_TEXT.replace('\n', "\r\n")] {
        let end = if text.contains('\r') { "\r\n" } else { "\n" };
        let actions = read(&text).actions;
        let mut to = actions[0].definition.clone();
        to.label = "Checks".into();
        to.machines = Machines::Only(vec!["studio".into()]);
        let expected = text.replace("\"Run checks\"", "\"Checks\"").replace(
            &format!("icon = \"beaker\"{end}"),
            &format!("icon = \"beaker\"{end}machines = [\"studio\"]{end}"),
        );
        assert_eq!(save(&text, 0, to), expected);
        // Another kind: the old one's keys go, its look stays.
        let mut to = actions[0].definition.clone();
        to.does = Does::Agent { agent: Agent::Favourite, opens: Opens::NewTab };
        let old = ["kind = \"snippet\"", "snippet = \"9b1e\"", ""].join(end);
        let new = ["kind = \"agent\"", "agent = \"favourite\"", "in_pane = \"new-tab\"", ""].join(end);
        assert_eq!(save(&text, 0, to), text.replacen(&old, &new, 1));
        // One with no id is given one.
        let mut to = actions[2].definition.clone();
        to.label = "Diffs".into();
        let expected = text.replace("label = \"Changes\"", &format!("id = \"given\"{end}label = \"Diffs\""));
        let from = read(&text);
        let mut after = from.clone();
        after.actions[2] = Action { handle: "given".into(), definition: to };
        let named = vec![(actions[2].handle.clone(), "given".into())];
        assert_eq!(apply(&text, &Change::Edit(Box::new(Edited { from, to: after, named }))).unwrap(), expected);
    }
}

#[test]
fn a_deleted_action_leaves_its_lists_with_its_own_comment_only() {
    let new = edit(FILE_TEXT, |all| all.forget("checks")).unwrap();
    let entry_end = FILE_TEXT.find("# Codex, beside.").unwrap();
    let expected = format!("# Mine.\n\n{}", &FILE_TEXT[entry_end..])
        .replace("[\"checks\", \"robot\"", "[\"robot\"")
        .replace("  \"checks\", # then mine\n", "  # then mine\n");
    assert_eq!(new, expected);
    // The last of a list goes with the comma before it.
    let new = edit(FILE_TEXT, |all| all.forget("codex")).unwrap();
    assert!(new.contains("new_tab_menu = [\"checks\", \"robot\"] # the menu\n"), "{new}");
}

#[test]
fn a_list_is_put_in_order_round_what_this_version_doesnt_know() {
    let after = vec![mine("codex"), mine("checks"), Placed::Builtin(Builtin::Find)];
    let new = edit(FILE_TEXT, |all| all.surfaces.set(Surface::NewTabMenu, after)).unwrap();
    let list = "[\"checks\", \"robot\", \"codex\"]";
    assert_eq!(new, FILE_TEXT.replace(list, "[\"codex\", \"robot\", \"checks\", \"builtin:find\"]"));

    let surface = Surface::Pin;
    let before = read(FILE_TEXT).surfaces.list(surface).to_vec();
    let after = vec![Placed::FavouriteAgent, mine("codex")];
    let new = edit(FILE_TEXT, |all| all.surfaces.set(surface, after)).unwrap();
    let list = "pin = [\n  # The editor first.\n  \"builtin:favourite-agent\",\n  \"codex\",\n]\n";
    assert!(new.contains("  # then mine\n") && new.contains("  \"codex\","), "{new}");
    assert_eq!(new.replace("  # then mine\n", "").split("[surfaces.sidebar]\n").nth(1), Some(list));

    let new = apply(FILE_TEXT, &Change::Reset { surface, before }).unwrap();
    assert!(new.ends_with("[surfaces.sidebar]\n"), "{new}");
    assert_eq!(read(&new).surfaces.list(surface), surface.default_list());
}

#[test]
fn a_change_never_lands_over_one_the_person_hasnt_seen() {
    let seen = read(FILE_TEXT);
    let elsewhere = FILE_TEXT.replace("Run checks", "Run every check").replace("\"robot\", \"codex\"]", "\"robot\"]");
    for change in [
        edited(&seen, |all| all.actions[0].definition = snippet("Mine", "m")),
        edited(&seen, |all| all.forget("checks")),
        Change::Reset { surface: Surface::NewTabMenu, before: vec![mine("checks"), mine("codex")] },
        edited(&seen, |all| all.surfaces.set(Surface::NewTabMenu, vec![mine("codex")])),
    ] {
        let refused = apply(&elsewhere, &change).unwrap_err();
        assert!(refused.contains("meanwhile"), "{refused}");
    }
}

#[test]
fn a_65th_action_and_a_13th_entry_are_refused() {
    let full: String =
        (0..MAX_ACTIONS).map(|i| action(&format!("a{i}"), "kind = \"builtin\"\nbuiltin = \"find\"")).collect();
    assert!(add(&full, "more", snippet("More", "m")).unwrap_err().contains("64"));
    let twelve: Vec<Placed> = (0..MAX_PLACED).map(|i| mine(&format!("a{i}"))).collect();
    let surface = Surface::PaneBar;
    let text = edit(&full, |all| all.surfaces.set(surface, twelve)).unwrap();
    assert!(edit(&text, |all| all.append(surface, None, mine("a20"))).unwrap_err().contains("12"));
}

#[test]
fn an_icons_file_name_stays_in_its_folder_and_ends_as_an_icon() {
    for good in ["deploy.svg", "My deploy-2_b.png", "a.b.svg", "a.SVG"] {
        assert!(icon_file::is_icon_file(good), "{good}");
    }
    let long = format!("{}.svg", "x".repeat(61));
    for bad in ["", ".svg", ".hidden.svg", "../a.svg", "a/b.svg", "a.jpg", "é.svg", long.as_str()] {
        assert!(!icon_file::is_icon_file(bad), "{bad}");
    }
    let names = |name: &str| icon_file::names_for(name).map(|n| n.take(2).collect::<Vec<_>>());
    assert_eq!(names("Deploy.svg").unwrap(), ["Deploy.svg", "Deploy-2.svg"]);
    assert_eq!(names("../é/..ro/cket.PNG").unwrap(), ["rocket.png", "rocket-2.png"]);
    assert_eq!(names("é.svg").unwrap()[0], "icon.svg");
    assert!(names("a.jpg").is_none());
    let every = icon_file::names_for(&format!("{}.svg", "y".repeat(200))).unwrap();
    assert!(every.into_iter().all(|n| icon_file::is_icon_file(&n)));
}

#[test]
fn a_word_stands_for_one_value_and_back() {
    assert!(Glyph::ALL.iter().all(|g| Glyph::parse(g.word()) == Some(*g)));
    assert_eq!((Glyph::ALL.len(), Tint::ALL.len(), Builtin::ALL.len(), Panel::ALL.len()), (16, 7, 7, 8));
    for surface in Surface::ALL {
        assert!(surface.default_list().iter().all(|p| Placed::parse(&p.word()).as_ref() == Some(p)));
    }
}

#[test]
fn each_glyph_is_drawn_within_its_grid_and_no_two_alike() {
    for (i, glyph) in Glyph::ALL.iter().enumerate() {
        assert!(!Glyph::ALL[..i].iter().any(|g| g.shapes() == glyph.shapes()), "{glyph:?}");
        for shape in glyph.shapes() {
            let ends = match shape {
                Shape::Line(points) | Shape::Closed(points) => points.to_vec(),
                Shape::Ring((x, y), r) => vec![(x - r, y - r), (x + r, y + r)],
                Shape::Rounded((x, y), (w, h), _) => vec![(*x, *y), (x + w, y + h)],
            };
            assert!(
                ends.iter().all(|(x, y)| (2.0..=22.0).contains(x) && (2.0..=22.0).contains(y)),
                "{glyph:?}: {shape:?}"
            );
        }
    }
}

#[test]
fn groups_parse_roundtrip_reject_nesting_and_clean_up_on_delete() {
    let text = "\
[[action]]
id = \"hi\"
label = \"Say hi\"
kind = \"snippet\"
snippet = \"s1\"

[[action]]
id = \"agents\"
label = \"Agents\"
kind = \"group\"
items = [\"hi\", \"builtin:new-terminal\", \"agents\", \"nested\", \"missing\", \"hi\"]
icon = \"star\"
tint = \"purple\"

[[action]]
id = \"nested\"
label = \"Other group\"
kind = \"group\"
items = [\"builtin:copy-path\"]
";
    let parsed = parse(text, &Surfaces::default()).unwrap();
    let group = parsed.actions.iter().find(|a| a.handle == "agents").expect("agents group");
    assert_eq!(
        group.definition.does,
        Does::Group {
            items: vec![mine("hi"), Placed::Builtin(Builtin::NewTerminal)],
            icon: ChosenIcon::Glyph(Glyph::Star),
            tint: Tint::Purple,
        }
    );
    let messages: Vec<String> = parsed.problems.iter().map(|p| p.message.in_english()).collect();
    assert!(messages.iter().any(|m| m.contains("contain itself")), "{messages:?}");
    assert!(messages.iter().any(|m| m.contains("other groups")), "{messages:?}");
    assert!(messages.iter().any(|m| m.contains("missing")), "{messages:?}");
    assert!(messages.iter().any(|m| m.contains("twice")), "{messages:?}");

    // Saving a new group writes `kind = "group"`, `items`, `icon`, `tint`.
    let clean = "\
[[action]]
id = \"hi\"
label = \"Say hi\"
kind = \"snippet\"
snippet = \"s1\"
";
    let def = Definition {
        label: "Tools".into(),
        does: Does::Group {
            items: vec![mine("hi"), Placed::Builtin(Builtin::NewTerminal)],
            icon: ChosenIcon::Glyph(Glyph::Rocket),
            tint: Tint::Blue,
        },
        machines: Machines::Every,
    };
    let saved = add(clean, "tools", def.clone()).unwrap();
    let reread = parse(&saved, &Surfaces::default()).unwrap();
    assert!(reread.problems.is_empty(), "{:?}", reread.problems);
    let saved_group = reread.actions.iter().find(|a| a.handle == "tools").unwrap();
    assert_eq!(saved_group.definition, def);

    // Deleting a member removes it from every group's `items`.
    let after_del = edit(&saved, |all| all.forget("hi")).unwrap();
    let after_read = parse(&after_del, &Surfaces::default()).unwrap();
    assert!(after_read.problems.is_empty(), "{:?}", after_read.problems);
    let updated_group = after_read.actions.iter().find(|a| a.handle == "tools").unwrap();
    assert_eq!(
        updated_group.definition.does,
        Does::Group {
            items: vec![Placed::Builtin(Builtin::NewTerminal)],
            icon: ChosenIcon::Glyph(Glyph::Rocket),
            tint: Tint::Blue,
        }
    );
}

#[test]
fn deleting_member_of_unidd_group_preserves_comments() {
    // Deleting a member of an un-id'd group the person hadn't seen cleans up items without writing `id = "~..."`.
    let text = "\
[[action]]
id = \"hi\"
label = \"Say hi\"
kind = \"snippet\"
snippet = \"s1\"

[[action]]
label = \"My group\"
kind = \"group\"
items = [
  # keep this comment
  \"hi\",
  \"builtin:copy-path\",
]
";
    let mut seen = read(text);
    seen.actions.retain(|a| a.handle == "hi");
    let after_del = apply(text, &edited(&seen, |all| all.forget("hi"))).unwrap();
    assert!(!after_del.contains("~"), "must not write hash handle as id:\n{after_del}");
    assert!(after_del.contains("# keep this comment"), "must preserve comment:\n{after_del}");
    let reread = parse(&after_del, &Surfaces::default()).unwrap();
    assert!(reread.problems.is_empty(), "{:?}", reread.problems);
}

#[test]
fn group_edit_preserves_unknown_entries_and_placing_unidd_assigns_id() {
    // Editing a group's items preserves comments and unknown entries.
    let with_unknown = "\
[[action]]
id = \"hi\"
label = \"Say hi\"
kind = \"snippet\"
snippet = \"s1\"

[[action]]
id = \"g\"
label = \"Group\"
kind = \"group\"
items = [
  # keep me
  \"hi\",
  \"builtin:future-thing\",
]
";
    let g_read = parse(with_unknown, &Surfaces::default()).unwrap();
    let g = g_read.actions.iter().find(|a| a.handle == "g").unwrap().clone();
    let mut updated = g.definition.clone();
    updated.does = Does::Group {
        items: vec![mine("hi"), Placed::Builtin(Builtin::CopyPath)],
        icon: ChosenIcon::Glyph(Glyph::Bolt),
        tint: Tint::Lime,
    };
    let saved = save(with_unknown, 1, updated);
    assert!(saved.contains("# keep me"), "comment lost:\n{saved}");
    assert!(saved.contains("builtin:future-thing"), "unknown entry lost:\n{saved}");
    assert!(saved.contains("builtin:copy-path"), "new item missing:\n{saved}");

    // Placing an un-id'd action onto a surface assigns it a real id atomically.
    let unidd = "[[action]]\nlabel = \"No id\"\nkind = \"panel\"\npanel = \"settings\"\n";
    let unidd_read = parse(unidd, &Surfaces::default()).unwrap();
    let handle = unidd_read.actions[0].handle.clone();
    assert!(handle.starts_with('~'));
    let from = read(unidd);
    let mut to = from.clone();
    to.rename_handle(&handle, "assigned12345678");
    to.append(Surface::PaneBar, None, mine("assigned12345678"));
    let named = vec![(handle, "assigned12345678".into())];
    let placed = apply(unidd, &Change::Edit(Box::new(Edited { from, to, named }))).unwrap();
    let final_read = parse(&placed, &Surfaces::default()).unwrap();
    assert!(final_read.problems.is_empty() && final_read.actions[0].handle == "assigned12345678");
    let rd = Placed::Panel(Panel::RemoteDesktop);
    assert_eq!(final_read.surfaces.list(Surface::PaneBar), &[rd, mine("assigned12345678")]);
}

#[test]
fn group_edit_and_member_delete_work_after_an_unreadable_entry() {
    let text = "\
[[action]]
id = \"future\"
label = \"Future\"
kind = \"hologram\"

[[action]]
id = \"hi\"
label = \"Say hi\"
kind = \"snippet\"
snippet = \"s1\"

[[action]]
id = \"g\"
label = \"Group\"
kind = \"group\"
items = [\"hi\", \"builtin:new-terminal\"]
";
    let read = parse(text, &Surfaces::default()).unwrap();
    let g = read.actions.iter().find(|a| a.handle == "g").unwrap().clone();
    let mut updated = g.definition.clone();
    updated.does = Does::Group {
        items: vec![mine("hi"), Placed::Builtin(Builtin::CopyPath)],
        icon: ChosenIcon::Glyph(Glyph::Bolt),
        tint: Tint::Lime,
    };
    let edited = save(text, 1, updated);
    let after_edit = parse(&edited, &Surfaces::default()).unwrap();
    let g_after = after_edit.actions.iter().find(|a| a.handle == "g").unwrap();
    assert_eq!(
        g_after.definition.does,
        Does::Group {
            items: vec![mine("hi"), Placed::Builtin(Builtin::CopyPath)],
            icon: ChosenIcon::Glyph(Glyph::Bolt),
            tint: Tint::Lime,
        }
    );

    // Deleting `hi` cleans `g`'s items even with the unreadable `future` table above it.
    let deleted = edit(text, |all| all.forget("hi")).unwrap();
    assert!(!deleted.contains("\"hi\""), "member id left in group:\n{deleted}");
    let after_del = parse(&deleted, &Surfaces::default()).unwrap();
    let g_del = after_del.actions.iter().find(|a| a.handle == "g").unwrap();
    assert_eq!(
        g_del.definition.does,
        Does::Group {
            items: vec![Placed::Builtin(Builtin::NewTerminal)],
            icon: ChosenIcon::Glyph(Glyph::Bolt),
            tint: Tint::Lime,
        }
    );
}

#[test]
fn top_bar_surface_and_direct_group_items_parse_and_round_trip() {
    let text = "\
[[action]]
id = \"agents\"
label = \"Agents\"
kind = \"group\"
items = [\"agent:claude-code\", \"panel:changes\", \"snippet:tests\", \"extension:acme/notes\"]

[surfaces]
top_bar = [\"agents\", \"panel:worktrees\"]
";
    let read = parse(text, &Surfaces::default()).unwrap();
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    assert_eq!(
        read.surfaces.list(Surface::TopBar),
        &[Placed::Action("agents".into()), Placed::Panel(Panel::Worktrees)]
    );
    let agents = read.actions.iter().find(|a| a.handle == "agents").unwrap();
    assert_eq!(
        agents.definition.does,
        Does::Group {
            items: vec![
                Placed::Agent("claude-code".into()),
                Placed::Panel(Panel::Changes),
                Placed::Snippet("tests".into()),
                Placed::Extension("acme/notes".into()),
            ],
            icon: ChosenIcon::Glyph(Glyph::Bolt),
            tint: Tint::Lime,
        }
    );
    for item in [
        Placed::Agent("claude-code".into()),
        Placed::Panel(Panel::Changes),
        Placed::Snippet("tests".into()),
        Placed::Extension("acme/notes".into()),
    ] {
        assert_eq!(Placed::parse(&item.word()), Some(item));
    }
}

#[test]
fn an_edit_of_a_group_its_items_and_the_list_it_is_on_is_written_at_once() {
    let text = "[surfaces]\ntop_bar = [\"agent:codex\", \"panel:changes\", \"agent:crush\"]\n";
    let grouped = edit(text, |all| {
        let landing = Landing::Onto(Placed::Agent("codex".into()));
        let lifted = Lifted::Row(RowAt::top(Placed::Agent("crush".into())));
        all.land(Surface::TopBar, &lifted, &landing, "g1").unwrap();
    });
    let grouped = grouped.unwrap();
    let now = read(&grouped);
    assert_eq!(now.surfaces.list(Surface::TopBar), [mine("g1"), Placed::Panel(Panel::Changes)]);
    assert_eq!(now.items_of(&mine("g1")), [Placed::Agent("codex".into()), Placed::Agent("crush".into())]);
    // And undone, the group is gone.
    let undo = Edited { from: now, to: read(text), named: Vec::new() };
    assert_eq!(read(&apply(&grouped, &Change::Edit(Box::new(undo))).unwrap()), read(text));
}
