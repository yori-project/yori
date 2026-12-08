//! The languages the viewer highlights: each one's name, grammar and
//! highlights queries, and which a file's name says.

use super::NAMES;
use std::path::Path;
use std::sync::OnceLock;
use tree_sitter_highlight::HighlightConfiguration;

/// A language the viewer highlights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    /// Rust.
    Rust,
    /// C.
    C,
    /// C++.
    Cpp,
    /// Go.
    Go,
    /// Python.
    Python,
    /// JavaScript (and JSX).
    JavaScript,
    /// TypeScript.
    TypeScript,
    /// TypeScript with JSX.
    Tsx,
    /// JSON.
    Json,
    /// TOML.
    Toml,
    /// YAML.
    Yaml,
    /// Bash and other POSIX shells.
    Bash,
    /// HTML.
    Html,
    /// CSS.
    Css,
    /// Markdown (its block structure).
    Markdown,
    /// Java.
    Java,
    /// Ruby.
    Ruby,
    /// Lua.
    Lua,
    /// SQL.
    Sql,
    /// Makefiles.
    Make,
    /// Dockerfiles and Containerfiles.
    Dockerfile,
}

impl Language {
    /// Every language, in order.
    pub const ALL: [Language; 21] = [
        Language::Rust,
        Language::C,
        Language::Cpp,
        Language::Go,
        Language::Python,
        Language::JavaScript,
        Language::TypeScript,
        Language::Tsx,
        Language::Json,
        Language::Toml,
        Language::Yaml,
        Language::Bash,
        Language::Html,
        Language::Css,
        Language::Markdown,
        Language::Java,
        Language::Ruby,
        Language::Lua,
        Language::Sql,
        Language::Make,
        Language::Dockerfile,
    ];

    /// Its name, as the viewer's bar and `state` say it.
    pub fn name(self) -> &'static str {
        self.grammar_of().name
    }

    /// What the viewer knows of it, from its group's list.
    fn grammar_of(self) -> Grammar {
        match self {
            Language::Rust | Language::C | Language::Cpp | Language::Go | Language::Java => compiled(self),
            Language::Python
            | Language::JavaScript
            | Language::TypeScript
            | Language::Tsx
            | Language::Ruby
            | Language::Lua
            | Language::Bash => scripting(self),
            Language::Json
            | Language::Toml
            | Language::Yaml
            | Language::Html
            | Language::Css
            | Language::Markdown
            | Language::Sql => data_and_markup(self),
            Language::Make | Language::Dockerfile => build(self),
        }
    }

    /// Its grammar and highlights query (C++ and TypeScript build on C's
    /// and JavaScript's, as their grammars' own queries expect).
    fn grammar(self) -> (tree_sitter::Language, String) {
        let grammar = self.grammar_of();
        let query = grammar.queries.join("\n");
        // Its query captures comments as `@comment @spell`, and the
        // highlighter keeps a node's last capture, `spell`, which we
        // don't colour: without it they are comments.
        let query = if self == Language::Dockerfile { query.replace(" @spell", "") } else { query };
        ((grammar.parser)(), query)
    }

    /// Its highlighter's configuration, made once (`None` if its query
    /// doesn't load: it is then drawn plain).
    pub(super) fn config(self) -> Option<&'static HighlightConfiguration> {
        static CONFIGS: [OnceLock<Option<HighlightConfiguration>>; Language::ALL.len()] =
            [const { OnceLock::new() }; Language::ALL.len()];
        let i = Language::ALL.iter().position(|l| *l == self)?;
        CONFIGS[i]
            .get_or_init(|| {
                let (language, query) = self.grammar();
                let mut config = HighlightConfiguration::new(language, self.name(), &query, "", "").ok()?;
                let names: Vec<&str> = NAMES.iter().map(|(n, _)| *n).collect();
                config.configure(&names);
                Some(config)
            })
            .as_ref()
    }
}

/// What the viewer knows of a language.
struct Grammar {
    /// Its name.
    name: &'static str,
    /// Its parser.
    parser: fn() -> tree_sitter::Language,
    /// The highlights queries it is coloured by, joined in this order.
    queries: &'static [&'static str],
}

/// The compiled languages' grammars.
fn compiled(language: Language) -> Grammar {
    match language {
        Language::Rust => Grammar {
            name: "rust",
            parser: || tree_sitter_rust::LANGUAGE.into(),
            queries: &[tree_sitter_rust::HIGHLIGHTS_QUERY],
        },
        Language::C => {
            Grammar { name: "c", parser: || tree_sitter_c::LANGUAGE.into(), queries: &[tree_sitter_c::HIGHLIGHT_QUERY] }
        }
        Language::Cpp => Grammar {
            name: "c++",
            parser: || tree_sitter_cpp::LANGUAGE.into(),
            queries: &[tree_sitter_c::HIGHLIGHT_QUERY, tree_sitter_cpp::HIGHLIGHT_QUERY],
        },
        Language::Go => Grammar {
            name: "go",
            parser: || tree_sitter_go::LANGUAGE.into(),
            queries: &[tree_sitter_go::HIGHLIGHTS_QUERY],
        },
        Language::Java => Grammar {
            name: "java",
            parser: || tree_sitter_java::LANGUAGE.into(),
            queries: &[tree_sitter_java::HIGHLIGHTS_QUERY],
        },
        // Impossible: `Language::grammar_of` sends only these languages here,
        // and its match names every language, so a new one can't compile
        // until it has a group.
        _ => unreachable!("{language:?} isn't one of compiled's languages"),
    }
}

/// The scripting languages' grammars.
fn scripting(language: Language) -> Grammar {
    match language {
        Language::Python => Grammar {
            name: "python",
            parser: || tree_sitter_python::LANGUAGE.into(),
            queries: &[tree_sitter_python::HIGHLIGHTS_QUERY],
        },
        Language::JavaScript => Grammar {
            name: "javascript",
            parser: || tree_sitter_javascript::LANGUAGE.into(),
            queries: &[tree_sitter_javascript::HIGHLIGHT_QUERY, tree_sitter_javascript::JSX_HIGHLIGHT_QUERY],
        },
        Language::TypeScript => Grammar {
            name: "typescript",
            parser: || tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            queries: &[tree_sitter_typescript::HIGHLIGHTS_QUERY, tree_sitter_javascript::HIGHLIGHT_QUERY],
        },
        Language::Tsx => Grammar {
            name: "tsx",
            parser: || tree_sitter_typescript::LANGUAGE_TSX.into(),
            queries: &[
                tree_sitter_typescript::HIGHLIGHTS_QUERY,
                tree_sitter_javascript::HIGHLIGHT_QUERY,
                tree_sitter_javascript::JSX_HIGHLIGHT_QUERY,
            ],
        },
        Language::Ruby => Grammar {
            name: "ruby",
            parser: || tree_sitter_ruby::LANGUAGE.into(),
            queries: &[tree_sitter_ruby::HIGHLIGHTS_QUERY],
        },
        Language::Lua => Grammar {
            name: "lua",
            parser: || tree_sitter_lua::LANGUAGE.into(),
            queries: &[tree_sitter_lua::HIGHLIGHTS_QUERY],
        },
        Language::Bash => Grammar {
            name: "bash",
            parser: || tree_sitter_bash::LANGUAGE.into(),
            queries: &[tree_sitter_bash::HIGHLIGHT_QUERY],
        },
        // Impossible: `Language::grammar_of` sends only these languages here,
        // and its match names every language, so a new one can't compile
        // until it has a group.
        _ => unreachable!("{language:?} isn't one of scripting's languages"),
    }
}

/// The data, markup and query languages' grammars.
fn data_and_markup(language: Language) -> Grammar {
    match language {
        Language::Json => Grammar {
            name: "json",
            parser: || tree_sitter_json::LANGUAGE.into(),
            queries: &[tree_sitter_json::HIGHLIGHTS_QUERY],
        },
        Language::Toml => Grammar {
            name: "toml",
            parser: || tree_sitter_toml_ng::LANGUAGE.into(),
            queries: &[tree_sitter_toml_ng::HIGHLIGHTS_QUERY],
        },
        Language::Yaml => Grammar {
            name: "yaml",
            parser: || tree_sitter_yaml::LANGUAGE.into(),
            queries: &[tree_sitter_yaml::HIGHLIGHTS_QUERY],
        },
        Language::Html => Grammar {
            name: "html",
            parser: || tree_sitter_html::LANGUAGE.into(),
            queries: &[tree_sitter_html::HIGHLIGHTS_QUERY],
        },
        Language::Css => Grammar {
            name: "css",
            parser: || tree_sitter_css::LANGUAGE.into(),
            queries: &[tree_sitter_css::HIGHLIGHTS_QUERY],
        },
        Language::Markdown => Grammar {
            name: "markdown",
            parser: || tree_sitter_md::LANGUAGE.into(),
            queries: &[tree_sitter_md::HIGHLIGHT_QUERY_BLOCK],
        },
        Language::Sql => Grammar {
            name: "sql",
            parser: || tree_sitter_sequel::LANGUAGE.into(),
            queries: &[tree_sitter_sequel::HIGHLIGHTS_QUERY],
        },
        // Impossible: `Language::grammar_of` sends only these languages here,
        // and its match names every language, so a new one can't compile
        // until it has a group.
        _ => unreachable!("{language:?} isn't one of data_and_markup's languages"),
    }
}

/// The build files' grammars.
fn build(language: Language) -> Grammar {
    match language {
        Language::Make => Grammar {
            name: "make",
            parser: || tree_sitter_make::LANGUAGE.into(),
            queries: &[tree_sitter_make::HIGHLIGHTS_QUERY],
        },
        Language::Dockerfile => Grammar {
            name: "dockerfile",
            parser: || tree_sitter_containerfile::LANGUAGE.into(),
            queries: &[tree_sitter_containerfile::HIGHLIGHTS_QUERY],
        },
        // Impossible: `Language::grammar_of` sends only these languages here,
        // and its match names every language, so a new one can't compile
        // until it has a group.
        _ => unreachable!("{language:?} isn't one of build's languages"),
    }
}

/// Whole file names that say their language, whatever their suffix.
const FILE_NAMES: [(&str, Language); 9] = [
    ("makefile", Language::Make),
    ("gnumakefile", Language::Make),
    (".bashrc", Language::Bash),
    (".bash_profile", Language::Bash),
    (".profile", Language::Bash),
    (".zshrc", Language::Bash),
    ("cargo.lock", Language::Toml),
    ("dockerfile", Language::Dockerfile),
    ("containerfile", Language::Dockerfile),
];

/// The suffixes that say their language.
const SUFFIXES: [(&str, Language); 37] = [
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

/// The language a file's name says, if the viewer highlights it.
pub fn language_of(path: &Path) -> Option<Language> {
    let name = path.file_name()?.to_str()?;
    let lower = name.to_ascii_lowercase();
    if let Some(language) = listed(&FILE_NAMES, &lower) {
        return Some(language);
    }
    let ext = lower.rsplit_once('.').map(|(_, e)| e)?;
    listed(&SUFFIXES, ext).or_else(|| dockerfile_by_suffix(&lower, ext))
}

/// The language `key` says in `table`, if it is there.
fn listed(table: &[(&str, Language)], key: &str) -> Option<Language> {
    table.iter().find(|(k, _)| *k == key).map(|(_, language)| *language)
}

/// A Dockerfile's names are only a fallback. Another language's suffix
/// wins (`dockerfile.rs`, `Dockerfile.md`), and an ignore file is never
/// one (`Dockerfile.dockerignore`); then `app.dockerfile`, and
/// `Dockerfile.dev`, `Containerfile.prod` (a stage's name after the dot).
fn dockerfile_by_suffix(lower: &str, ext: &str) -> Option<Language> {
    if ext == "dockerignore" || ext == "containerignore" {
        return None;
    }
    let named = ext == "dockerfile"
        || ext == "containerfile"
        || lower.starts_with("dockerfile.")
        || lower.starts_with("containerfile.");
    named.then_some(Language::Dockerfile)
}
