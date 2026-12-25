use super::*;
use crate::model::Problem;

const FILE_TEXT: &str = "# Mine.\n\n[[snippet]] # first\nid = \"web\"\nname = \"Start the web server\" # daily\n\
                         command = 'npm run dev'\ncolour = 3\n\n# Leeks.\n[[snippet]]\nname = \"Leeks\"\n\
                         command = '''\necho one\necho two'''\n\n[other]\nkept = true\n";

fn read(text: &str) -> Vec<Snippet> {
    parse(text).unwrap().snippets
}

fn text(name: &str, command: &str) -> Text {
    Text::new(name, command).unwrap()
}

fn problems(text: &str) -> Vec<String> {
    let said = |p: Problem| format!("line {}: {}", p.line.expect("a line"), p.message.in_english());
    parse(text).unwrap().problems.into_iter().map(said).collect()
}

fn entry(id: &str, name: &str, command: &str) -> String {
    format!("[[snippet]]\nid = {id:?}\nname = {name:?}\ncommand = {command:?}\n")
}

#[test]
fn a_file_is_read_in_its_order_and_an_entry_without_an_id_is_known_by_what_it_says() {
    let parsed = parse(FILE_TEXT).unwrap();
    assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
    let [web, leeks] = parsed.snippets.as_slice() else { panic!("{:?}", parsed.snippets) };
    assert_eq!((web.handle.as_str(), web.command.as_str()), ("web", "npm run dev"));
    assert_eq!((leeks.name.as_str(), leeks.command.as_str()), ("Leeks", "echo one\necho two"));
    assert!(leeks.handle.starts_with('~'));
    let changed = read(&FILE_TEXT.replace("echo two", "echo three"));
    assert_ne!(changed[1].handle, leeks.handle, "changed, it is another");
    assert_eq!(read(FILE_TEXT)[1].handle, leeks.handle, "read again, the same");
    assert!(read("").is_empty());
}

#[test]
fn a_bad_entry_costs_only_itself_and_names_its_line() {
    let good = entry("a", "Good", "ls");
    for (bad, line, says) in [
        ("[[snippet]]\nname = \"n\"\ncommand = 7\n", 8, "`command` should be text"),
        ("[[snippet]]\nname = \"n\"\n", 6, "no `command`"),
        ("[[snippet]]\ncommand = \"ls\"\n", 6, "no `name`"),
        ("[[snippet]]\nname = \" \"\ncommand = \"ls\"\n", 7, "needs a name"),
        ("[[snippet]]\nname = \"n\"\ncommand = \"\\n\"\n", 8, "needs a command"),
        ("[[snippet]]\nname = \"n\"\ncommand = \"\\u001b[A\"\n", 8, "U+001B"),
    ] {
        let text = format!("{good}\n{bad}{}", entry("z", "Last", "pwd"));
        assert_eq!(read(&text).iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Good", "Last"], "{bad}");
        let [problem] = problems(&text).try_into().unwrap_or_else(|p| panic!("{bad}: {p:?}"));
        assert!(problem.starts_with(&format!("line {line}: ")) && problem.contains(says), "{problem}");
    }
}

#[test]
fn an_id_that_cant_be_used_or_is_taken_and_a_name_given_twice_are_reported_and_still_load() {
    let text = [entry("a", "One", "1"), entry("a", "Two", "2"), entry("no way", "one", "3")].concat();
    let handles: Vec<String> = read(&text).into_iter().map(|s| s.handle).collect();
    assert_eq!(handles.len(), 3);
    assert!(handles[0] == "a" && handles[1].starts_with('~') && handles[2].starts_with('~'), "{handles:?}");
    let said = problems(&text);
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[0].starts_with("line 6: another snippet has the id `a`"), "{said:?}");
    assert!(said[1].starts_with("line 10: a snippet's `id`"), "{said:?}");
    assert!(said[2].starts_with("line 11: another snippet is called `one`"), "{said:?}");
}

#[test]
fn a_file_that_isnt_snippets_is_one_problem() {
    for (text, line) in [("a = 1\n[[snippet]\n", 2), ("\nsnippet = 3\n", 2), ("[snippet]\nname = 'x'\n", 1)] {
        assert_eq!(parse(text).unwrap_err().line, Some(line), "{text}");
    }
}

#[test]
fn a_name_loses_what_could_disguise_it_and_a_command_its_last_line_breaks_only() {
    let kept = Text::new(" evil\u{202e}\u{7}txt ", "ls  \r\n\tpwd \r\r\n\n").unwrap();
    assert_eq!((kept.name(), kept.command()), ("eviltxt", "ls  \n\tpwd "));
    assert!(Text::new(&"x".repeat(MAX_NAME), &"y".repeat(MAX_COMMAND)).is_ok());
    assert!(Text::new(&"x".repeat(MAX_NAME + 1), "ls").is_err());
    assert!(Text::new("x", &"y".repeat(MAX_COMMAND + 1)).unwrap_err().in_english().contains("too long"));
    for bad in ["", "\n\n", "  ", "a\0b", "a\u{1b}[31m", "a\u{85}b"] {
        assert!(Text::new("x", bad).is_err(), "{bad:?}");
    }
}

#[test]
fn an_edit_changes_only_what_it_is_about_whatever_ends_the_lines() {
    for eol in ["\n", "\r\n"] {
        let file = FILE_TEXT.replace('\n', eol);
        let change = Change::Edit { from: read(&file)[0].clone(), to: text("Serve", "npm run dev") };
        let new = apply(&file, &change, "unused").unwrap();
        assert_eq!(new, file.replace("\"Start the web server\"", "\"Serve\""));
    }
}

#[test]
fn an_entry_without_a_usable_id_gets_one_as_it_is_edited() {
    let from = read(FILE_TEXT)[1].clone();
    let new = apply(FILE_TEXT, &Change::Edit { from, to: text("Leeks", "echo") }, "fresh").unwrap();
    assert!(new.contains("# Leeks.\n[[snippet]]\nid = \"fresh\"\nname = \"Leeks\"\ncommand = \"echo\"\n"), "{new}");
    let bad = entry("no way", "One", "1");
    let new = apply(&bad, &Change::Edit { from: read(&bad)[0].clone(), to: text("One", "2") }, "fresh").unwrap();
    assert_eq!(new, entry("fresh", "One", "2"));
}

#[test]
fn a_new_one_goes_last_and_says_what_was_typed() {
    let awkward = "say \"hi\" '''\\ \"\"\" \t$x\n\n  next \u{202e}line ";
    for file in ["", "# only a comment", FILE_TEXT, "a = 1\r\n"] {
        let new = apply(file, &Change::Add(text("It's \"new\"", awkward)), "fresh").unwrap();
        assert!(new.starts_with(file), "{new}");
        let last = read(&new).pop().unwrap();
        assert_eq!((last.handle.as_str(), last.command.as_str()), ("fresh", awkward));
        assert_eq!(last.name, "It's \"new\"");
    }
}

#[test]
fn a_deleted_one_takes_its_own_comment_and_leaves_the_rest() {
    let snippets = read(FILE_TEXT);
    let without_leeks = apply(FILE_TEXT, &Change::Delete(snippets[1].clone()), "").unwrap();
    let from = FILE_TEXT.find("# Leeks.").unwrap();
    let to = FILE_TEXT.find("[other]").unwrap();
    assert_eq!(without_leeks, format!("{}{}", &FILE_TEXT[..from], &FILE_TEXT[to..]));
    let without_web = apply(FILE_TEXT, &Change::Delete(snippets[0].clone()), "").unwrap();
    assert_eq!(without_web, format!("# Mine.\n\n{}", &FILE_TEXT[from..]), "a comment a blank line up stays");
}

#[test]
fn a_line_of_a_command_that_looks_like_a_comment_isnt_taken_for_one() {
    let file = "[[snippet]]\nname = 'a'\ncommand = '''\nls\n# done'''\n[[snippet]]\nname = 'b'\ncommand = 'c'\n";
    let new = apply(file, &Change::Delete(read(file)[1].clone()), "").unwrap();
    assert_eq!(new, "[[snippet]]\nname = 'a'\ncommand = '''\nls\n# done'''\n");
}

#[test]
fn an_entry_with_a_table_of_its_own_goes_whole_and_one_with_others_settings_inside_is_refused() {
    let own = format!("{}[snippet.more]\nk = 1\n", entry("a", "One", "1"));
    assert_eq!(apply(&own, &Change::Delete(read(&own)[0].clone()), "").unwrap(), "");
    let split = format!("{}[other]\nk = 1\n[snippet.more]\nk = 1\n", entry("a", "One", "1"));
    let why = apply(&split, &Change::Delete(read(&split)[0].clone()), "").unwrap_err().in_english();
    assert!(why.contains("by hand"), "{why}");
}

#[test]
fn a_change_never_lands_over_one_the_person_hasnt_seen() {
    let seen = read(FILE_TEXT)[0].clone();
    let edit = Change::Edit { from: seen.clone(), to: text("Serve", "x") };
    let delete = Change::Delete(seen);
    for (file, says) in [
        (FILE_TEXT.replace("npm run dev", "yarn dev"), "changed"),
        (FILE_TEXT.replace("\"web\"", "\"other\""), "changed or deleted"),
        ("[[snippet]".to_string(), "fix it by hand"),
    ] {
        for change in [&edit, &delete] {
            let why = apply(&file, change, "x").unwrap_err().in_english();
            assert!(why.contains(says) && why.contains(FILE), "{why}");
        }
    }
}

#[test]
fn two_that_cant_be_told_apart_are_left_to_be_changed_by_hand() {
    let twice = "[[snippet]]\nname = 'a'\ncommand = 'b'\n".repeat(2);
    let why = apply(&twice, &Change::Delete(read(&twice)[0].clone()), "").unwrap_err().in_english();
    assert!(why.contains("twice"), "{why}");
}

#[test]
fn a_name_another_has_is_refused_letter_case_aside_but_one_kept_isnt() {
    let snippets = read(FILE_TEXT);
    let taken = text("LEEKS", "x");
    assert!(apply(FILE_TEXT, &Change::Add(taken.clone()), "x").unwrap_err().in_english().contains("called `Leeks`"));
    let edit = Change::Edit { from: snippets[0].clone(), to: taken };
    assert!(apply(FILE_TEXT, &edit, "x").is_err());
    let recased = Change::Edit { from: snippets[1].clone(), to: text("LEEKS", "x") };
    assert!(apply(FILE_TEXT, &recased, "x").is_ok(), "its own name in capitals");
    let twins = [entry("a", "One", "1"), entry("b", "one", "2")].concat();
    let kept = Change::Edit { from: read(&twins)[1].clone(), to: text("one", "3") };
    assert!(apply(&twins, &kept, "x").is_ok(), "a name the file already gave to two");
}

#[test]
fn ids_are_random_and_can_be_read_back() {
    let (a, b) = (new_id().unwrap(), new_id().unwrap());
    assert!(a != b && a.len() == 16);
    assert_eq!(read(&entry(&a, "n", "c"))[0].handle, a);
}

#[test]
fn what_goes_around_a_command_is_counted_in_its_limit() {
    let mut screen = crate::model::pane::Pane::new(crate::model::layout::PaneId(1), yori_client::Size::new(80, 24));
    screen.screen.feed(b"\x1b[?2004h");
    assert_eq!(screen.screen.encode_paste("").len() + 1, AROUND);
}

/// A draft with `command` in Command, which has the keys.
fn writing(command: &str) -> Draft {
    let mut draft = Draft::new(1, Start::Snippet(read(&entry("a", "A", command)).remove(0)));
    draft.focus(Control::Field(Field::Command));
    draft
}

#[test]
fn what_is_typed_in_a_name_is_one_line_and_a_command_keeps_its_tabs_and_lines() {
    let mut draft = Draft::new(1, Start::Empty);
    draft.type_text("Say\n it");
    draft.paste(Field::Name, "!\nsecond line").unwrap();
    draft.focus(Control::Field(Field::Command));
    draft.type_text("\t");
    draft.paste(Field::Command, "a\nb").unwrap();
    let text = draft.text().unwrap();
    assert_eq!((text.name(), text.command()), ("Say it!", "\ta\nb"));
    assert!(draft.paste(Field::Command, &"x".repeat(MAX_COMMAND + 1)).unwrap_err().in_english().contains("too long"));
    assert_eq!(draft.text().unwrap().command(), "\ta\nb", "nothing of it went in");
    // A second paste whose combined length exceeds the cap is refused, while replacing a full selection fits.
    let half = "x".repeat(MAX_COMMAND / 2 + 10);
    draft.focused().unwrap().select_all();
    draft.paste(Field::Command, &half).unwrap();
    assert!(draft.paste(Field::Command, &half).unwrap_err().in_english().contains("too long"));
    draft.focused().unwrap().select_all();
    draft.paste(Field::Command, &"z".repeat(MAX_COMMAND)).unwrap();
    assert_eq!(draft.text().unwrap().command().len(), MAX_COMMAND);
}

#[test]
fn a_draft_is_changed_once_it_says_something_else_and_not_once_put_back() {
    let mut draft = writing("ls");
    assert!(!draft.is_changed());
    draft.type_text("x");
    assert!(draft.is_changed());
    draft.focused().unwrap().backspace();
    assert!(!draft.is_changed());
    let pane = crate::model::layout::PaneId(1);
    assert!(Draft::new(1, Start::Selection { command: "ls".into(), pane }).is_changed(), "the selection would go");
}

#[test]
fn a_field_scrolls_to_its_caret_and_shows_all_it_can() {
    let lines = (1..=20).map(|n| n.to_string()).collect::<Vec<_>>().join("\n");
    let mut draft = writing(&lines);
    let room = Extent { lines: 12, columns: 10 };
    draft.input_mut(Field::Command).drawn(room);
    draft.focused().unwrap().move_doc_end(false);
    draft.input_mut(Field::Command).follow_caret();
    assert_eq!(draft.input(Field::Command).scrolled().lines, 8);
    assert!(draft.input_mut(Field::Command).scroll(-3));
    assert_eq!(draft.input(Field::Command).scrolled().lines, 5, "the wheel leaves the caret behind");
    assert!(!draft.input_mut(Field::Command).scroll(0));
    draft.input_mut(Field::Command).scroll(99);
    assert_eq!(draft.input(Field::Command).scrolled().lines, 8, "held at the end");
    // Taller, it shows more rather than nothing under the last line.
    assert_eq!(draft.input(Field::Command).scrolled_in(Extent { lines: 20, columns: 10 }).lines, 0);
    draft.type_text("0123456789");
    draft.input_mut(Field::Command).follow_caret();
    assert_eq!(draft.input(Field::Command).scrolled().columns, 3);
}

#[test]
fn a_command_is_shown_with_nothing_hidden_in_it() {
    assert_eq!(shown_command("a\nb\nc", 1), (vec!["a".to_string()], 2));
    assert_eq!(shown_command("ls", 3), (vec!["ls".to_string()], 0));
    let (lines, _) = shown_command("rm\u{202e}x", 1);
    assert_eq!(lines, ["rm\\u{202e}x"]);
}
