//! The file viewer's highlighting tests.

use super::*;
use std::path::Path;

fn roles(language: Language, text: &str) -> Vec<(String, Role)> {
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    let spans = highlight(language, &lines).expect("highlighted");
    spans
        .iter()
        .enumerate()
        .flat_map(|(i, line)| line.iter().map(move |s| (i, *s)))
        .map(|(i, s)| (lines[i][s.start..s.end].to_string(), s.role))
        .collect()
}

#[test]
fn every_language_loads_and_rust_is_coloured_by_role() {
    for language in Language::ALL {
        assert!(language.config().is_some(), "{} doesn't load", language.name());
    }
    let got = roles(Language::Rust, "fn main() {\n    // hi\n    let n = \"x\";\n}");
    assert!(got.contains(&("fn".into(), Role::Keyword)), "{got:?}");
    assert!(got.contains(&("main".into(), Role::Function)), "{got:?}");
    assert!(got.contains(&("// hi".into(), Role::Comment)), "{got:?}");
    assert!(got.contains(&("\"x\"".into(), Role::String)), "{got:?}");
}

#[test]
fn a_span_never_crosses_a_line() {
    let lines: Vec<String> = ["/* one", "two */ int x;"].iter().map(|s| s.to_string()).collect();
    let spans = highlight(Language::C, &lines).unwrap();
    assert_eq!(spans[0][0], Span { start: 0, end: 6, role: Role::Comment });
    assert_eq!(spans[1][0], Span { start: 0, end: 6, role: Role::Comment });
}

#[test]
fn a_files_name_says_its_language() {
    assert_eq!(language_of(Path::new("src/main.rs")), Some(Language::Rust));
    assert_eq!(language_of(Path::new("Makefile")), Some(Language::Make));
    assert_eq!(language_of(Path::new("a/b.TSX")), Some(Language::Tsx));
    assert_eq!(language_of(Path::new("notes.txt")), None);
    assert_eq!(language_of(Path::new("logo.bin")), None);
}

/// A Dockerfile by its whole name, its last
/// suffix, or a name that starts with one, any case; another
/// language's suffix wins, and an ignore file is never one.
#[test]
fn dockerfiles_and_containerfiles_are_dockerfile() {
    for name in [
        "Dockerfile",
        "Containerfile",
        "dockerfile",
        "CONTAINERFILE",
        "ci/Dockerfile.dev",
        "Dockerfile.prod.arm64",
        "containerfile.test",
        "build/app.dockerfile",
        "web.Containerfile",
        "x.DOCKERFILE",
    ] {
        assert_eq!(language_of(Path::new(name)), Some(Language::Dockerfile), "{name}");
    }
    assert_eq!(language_of(Path::new("Dockerfiles")), None);
    assert_eq!(language_of(Path::new("mydockerfile")), None);
    assert_eq!(language_of(Path::new("Dockerfile-dev")), None);
    assert_eq!(language_of(Path::new("notes.docker")), None);
    assert_eq!(language_of(Path::new("Dockerfile.dockerignore")), None);
    assert_eq!(language_of(Path::new("ci/runners/linux/Dockerfile.dockerignore")), None);
    assert_eq!(language_of(Path::new("Containerfile.containerignore")), None);
    assert_eq!(language_of(Path::new("src/dockerfile.rs")), Some(Language::Rust));
    assert_eq!(language_of(Path::new("dockerfile.go")), Some(Language::Go));
    assert_eq!(language_of(Path::new("dockerfile.ts")), Some(Language::TypeScript));
    assert_eq!(language_of(Path::new("Dockerfile.md")), Some(Language::Markdown));
    assert_eq!(Language::ALL.len(), 21, "twenty-one languages");
}

/// `tree-sitter-containerfile`'s parser (ABI 15) and
/// its highlights query load on this tree-sitter, and a small
/// Dockerfile is coloured by role. No injections, so a `RUN`
/// line's command is plain after its keyword.
#[test]
fn a_dockerfile_is_highlighted() {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&tree_sitter_containerfile::LANGUAGE.into()).expect("the grammar loads");
    let text = [
        "# build the app",
        "FROM rust:1.89 AS build",
        "ARG PROFILE=release",
        "ENV PATH=\"/opt/bin:${PATH}\"",
        "RUN cargo build --release",
        "COPY <<EOF /etc/motd",
        "hello",
        "EOF",
        "EXPOSE 8080",
        "CMD [\"yori\", \"serve\"]",
    ]
    .join("\n");
    let tree = parser.parse(&text, None).expect("parsed");
    assert!(!tree.root_node().has_error(), "{}", tree.root_node().to_sexp());
    assert!(Language::Dockerfile.config().is_some(), "the highlights query loads");
    let got = roles(Language::Dockerfile, &text);
    for want in [
        ("# build the app", Role::Comment),
        ("FROM", Role::Keyword),
        ("AS", Role::Keyword),
        ("ARG", Role::Keyword),
        ("PROFILE", Role::Property),
        ("ENV", Role::Keyword),
        ("PATH", Role::Property),
        ("PATH", Role::Constant),
        ("RUN", Role::Keyword),
        ("COPY", Role::Keyword),
        ("<<EOF", Role::Attribute),
        ("hello", Role::String),
        ("8080", Role::Number),
        ("\"yori\"", Role::String),
    ] {
        assert!(got.contains(&(want.0.to_string(), want.1)), "{want:?} not in {got:?}");
    }
    assert!(
        got.iter().any(|(t, r)| t.starts_with("\"/opt/bin:") && *r == Role::String),
        "the quoted value is a string: {got:?}"
    );
    // No shell inside `RUN`: nothing after its keyword is coloured.
    assert!(!got.iter().any(|(t, _)| t.contains("cargo") || t.contains("--release")), "{got:?}");
}

#[test]
fn every_language_says_its_name() {
    let names = Language::ALL.map(Language::name);
    assert_eq!(
        names,
        [
            "rust",
            "c",
            "c++",
            "go",
            "python",
            "javascript",
            "typescript",
            "tsx",
            "json",
            "toml",
            "yaml",
            "bash",
            "html",
            "css",
            "markdown",
            "java",
            "ruby",
            "lua",
            "sql",
            "make",
            "dockerfile",
        ]
    );
}

#[test]
fn every_role_has_its_theme_key() {
    let keys = Role::ALL.map(Role::key);
    assert_eq!(
        keys,
        [
            "keyword",
            "string",
            "comment",
            "number",
            "function",
            "type",
            "constant",
            "property",
            "tag",
            "attribute",
            "operator",
            "punctuation",
            "escape",
        ]
    );
}

/// Each language is parsed by its own grammar and coloured by every query
/// it joins: C++ by C's too, TypeScript by JavaScript's, and JavaScript
/// and TSX by JSX's.
#[test]
fn each_language_is_highlighted_by_its_own_grammar_and_queries() {
    use Role::*;
    type Expected = &'static [(&'static str, Role)];
    let cases: [(Language, &str, Expected); 21] = [
        (
            Language::Rust,
            "fn main() {}",
            &[
                ("fn", Keyword),
                ("main", Function),
                ("(", Punctuation),
                (")", Punctuation),
                ("{", Punctuation),
                ("}", Punctuation),
            ],
        ),
        (
            Language::C,
            "int main(void) { return 0; }",
            &[("int", Type), ("main", Function), ("void", Type), ("return", Keyword), ("0", Number)],
        ),
        (
            Language::Cpp,
            "class A { public: int x; };",
            &[("class", Keyword), ("A", Type), ("public", Keyword), ("int", Type), ("x", Property)],
        ),
        (Language::Go, "package main\nfunc f() {}", &[("package", Keyword), ("func", Keyword)]),
        (Language::Python, "def f():\n    pass", &[("def", Keyword), ("f", Function), ("pass", Keyword)]),
        (
            Language::JavaScript,
            "function f() { return <div/>; }",
            &[
                ("function", Keyword),
                ("f", Function),
                ("(", Punctuation),
                (")", Punctuation),
                ("{", Punctuation),
                ("return", Keyword),
                ("<", Punctuation),
                ("div", Tag),
                ("/>", Punctuation),
                (";", Punctuation),
                ("}", Punctuation),
            ],
        ),
        (
            Language::TypeScript,
            "interface A { x: number }",
            &[
                ("interface", Keyword),
                ("A", Type),
                ("{", Punctuation),
                ("x", Property),
                ("number", Type),
                ("}", Punctuation),
            ],
        ),
        (
            Language::Tsx,
            "const a: number = <div>hi</div>;",
            &[
                ("const", Keyword),
                ("number", Type),
                ("=", Operator),
                ("<", Punctuation),
                ("div", Tag),
                (">", Punctuation),
                ("</", Punctuation),
                ("div", Tag),
                (">", Punctuation),
                (";", Punctuation),
            ],
        ),
        (Language::Json, "{\"a\": 1}", &[("\"a\"", String), ("1", Number)]),
        (Language::Toml, "a = 1", &[("a ", Property), ("=", Operator), (" ", Property), ("1", Number)]),
        (Language::Yaml, "a: 1", &[("a", Property), (":", Punctuation), ("1", Number)]),
        (
            Language::Bash,
            "if true; then echo hi; fi",
            &[("if", Keyword), ("true", Function), ("then", Keyword), ("echo", Function), ("fi", Keyword)],
        ),
        (
            Language::Html,
            "<p class=\"x\">hi</p>",
            &[
                ("<", Punctuation),
                ("p", Tag),
                ("class", Attribute),
                ("x", String),
                (">", Punctuation),
                ("</", Punctuation),
                ("p", Tag),
                (">", Punctuation),
            ],
        ),
        (
            Language::Css,
            "a { color: red; }",
            &[
                ("a", Tag),
                ("{", Punctuation),
                ("color", Property),
                (":", Punctuation),
                (";", Punctuation),
                ("}", Punctuation),
            ],
        ),
        (Language::Markdown, "# Title\n\ntext", &[("#", Punctuation), ("Title", Tag)]),
        (Language::Java, "public class A {}", &[("public", Keyword), ("class", Keyword), ("A", Type)]),
        (Language::Ruby, "def f\nend", &[("def", Keyword), ("f", Function), ("end", Keyword)]),
        (Language::Lua, "local x = 1", &[("local", Keyword), ("=", Operator), ("1", Number)]),
        (Language::Sql, "SELECT 1 FROM t", &[("SELECT", Keyword), ("1", String), ("FROM", Keyword), ("t", Type)]),
        (Language::Make, "all:\n\techo hi", &[("all", Constant), (":", Punctuation)]),
        (Language::Dockerfile, "FROM x", &[("FROM", Keyword)]),
    ];
    for (language, text, want) in cases {
        let want: Vec<(std::string::String, Role)> = want.iter().map(|(t, r)| (t.to_string(), *r)).collect();
        assert_eq!(roles(language, text), want, "{}", language.name());
    }
}

/// Every whole name and every suffix the viewer knows, in any case.
#[test]
fn every_known_name_and_suffix_says_its_language() {
    let names: [(&str, Language); 9] = [
        ("makefile", Language::Make),
        ("GNUmakefile", Language::Make),
        (".bashrc", Language::Bash),
        (".bash_profile", Language::Bash),
        (".profile", Language::Bash),
        (".zshrc", Language::Bash),
        ("Cargo.lock", Language::Toml),
        ("Dockerfile", Language::Dockerfile),
        ("containerfile", Language::Dockerfile),
    ];
    let suffixes: [(&str, Language); 37] = [
        ("rs", Language::Rust),
        ("c", Language::C),
        ("h", Language::C),
        ("cc", Language::Cpp),
        ("cpp", Language::Cpp),
        ("cxx", Language::Cpp),
        ("hpp", Language::Cpp),
        ("hh", Language::Cpp),
        ("hxx", Language::Cpp),
        ("go", Language::Go),
        ("py", Language::Python),
        ("pyi", Language::Python),
        ("js", Language::JavaScript),
        ("mjs", Language::JavaScript),
        ("cjs", Language::JavaScript),
        ("jsx", Language::JavaScript),
        ("ts", Language::TypeScript),
        ("mts", Language::TypeScript),
        ("cts", Language::TypeScript),
        ("tsx", Language::Tsx),
        ("json", Language::Json),
        ("toml", Language::Toml),
        ("yaml", Language::Yaml),
        ("yml", Language::Yaml),
        ("sh", Language::Bash),
        ("bash", Language::Bash),
        ("zsh", Language::Bash),
        ("html", Language::Html),
        ("htm", Language::Html),
        ("css", Language::Css),
        ("md", Language::Markdown),
        ("markdown", Language::Markdown),
        ("java", Language::Java),
        ("rb", Language::Ruby),
        ("lua", Language::Lua),
        ("sql", Language::Sql),
        ("mk", Language::Make),
    ];
    for (name, language) in names {
        assert_eq!(language_of(Path::new(&format!("a/{name}"))), Some(language), "{name}");
        assert_eq!(language_of(Path::new(&name.to_ascii_uppercase())), Some(language), "{name}");
    }
    for (suffix, language) in suffixes {
        assert_eq!(language_of(Path::new(&format!("a/b.{suffix}"))), Some(language), "{suffix}");
        assert_eq!(language_of(Path::new(&format!("B.{}", suffix.to_ascii_uppercase()))), Some(language), "{suffix}");
    }
}
