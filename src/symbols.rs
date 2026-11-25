//! Reading rust-analyzer's symbol strings.
//!
//! Every item in the index has a symbol string like this one:
//!
//! ```text
//! rust-analyzer cargo spike 0.1.0 loader/impl#[CsvReader][Loader]load().
//! └── tool ───┘ └mgr┘ └pkg┘ └ver┘ └───────────── descriptors ──────────┘
//! ```
//!
//! The descriptors carry the meaning. Each one ends with a character that says
//! what it is: `loader/` is a module, `impl#` starts an impl block,
//! `[CsvReader]` and `[Loader]` are that impl's self type and trait, and
//! `load().` is a method. So this symbol is `<CsvReader as Loader>::load`.
//!
//! rust-analyzer releases from 2026-10-19 on put the Cargo target first, so
//! the same symbol reads `... lib/loader/impl#[CsvReader][Loader]load().`;
//! [`Format`] says which spelling an index uses.

use scip::symbol::{format_symbol, is_local_symbol, parse_symbol};
use scip::types::Descriptor;
use scip::types::descriptor::Suffix;

/// How the rust-analyzer that made an index spells its symbols.
///
/// From its 2026-10-19 release on, rust-analyzer starts every symbol of a
/// Cargo package with the target the item is in, so that a package's lib and
/// bin can't give two items one symbol: `lib/`, `proc-macro/` or
/// `custom-build/`, of which a package has one at most, or else the kind and
/// the target's name, as in `bin/rg/` or `test/integration/`. That prefix by
/// itself is the crate's root module. Earlier releases start with the
/// modules, and call the root module `crate/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Plain,
    TargetFirst,
}

/// Targets a package has one of at most: their prefix is the kind alone.
const SINGLE_TARGETS: [&str; 3] = ["lib", "proc-macro", "custom-build"];
/// Targets a package can have several of: the kind, then the target's name.
const NAMED_TARGETS: [&str; 4] = ["bin", "test", "example", "bench"];

impl Format {
    /// The format of an index, read from its symbols. A root module named
    /// `crate/` settles it as [`Format::Plain`]. Without one, a symbol that
    /// starts with a target kind makes it [`Format::TargetFirst`].
    pub fn detect<'a>(symbols: impl IntoIterator<Item = &'a str>) -> Format {
        let mut target_first = false;
        for symbol in symbols {
            if is_local_symbol(symbol) {
                continue;
            }
            let Ok(parsed) = parse_symbol(symbol) else {
                continue;
            };
            match parsed.descriptors.as_slice() {
                [root] if is_module(root) && root.name == "crate" => return Format::Plain,
                [first, ..]
                    if is_module(first)
                        && (SINGLE_TARGETS.contains(&first.name.as_str())
                            || NAMED_TARGETS.contains(&first.name.as_str())) =>
                {
                    target_first = true;
                }
                _ => {}
            }
        }
        if target_first {
            Format::TargetFirst
        } else {
            Format::Plain
        }
    }

    /// How many of the first descriptors name the target rather than a module.
    fn target_len(self, descriptors: &[Descriptor]) -> usize {
        if self == Format::Plain {
            return 0;
        }
        match descriptors {
            [kind, ..] if is_module(kind) && SINGLE_TARGETS.contains(&kind.name.as_str()) => 1,
            [kind, name, ..]
                if is_module(kind)
                    && is_module(name)
                    && NAMED_TARGETS.contains(&kind.name.as_str()) =>
            {
                2
            }
            _ => 0,
        }
    }
}

fn is_module(d: &Descriptor) -> bool {
    matches!(suffix(d), Suffix::Namespace | Suffix::Package)
}

/// The header of the impl block an item sits in: `impl Loader for CsvReader`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplHeader {
    pub self_type: String,
    pub trait_name: Option<String>,
}

/// What the last descriptor says the item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Module,
    Type,
    Method,
    /// Fields, constants, statics.
    Term,
    Macro,
    /// The impl block itself, e.g. `impl#[CsvReader][Loader]`.
    Impl,
    /// Type parameters, parameters and anything else we don't map.
    Other,
}

/// A symbol string taken apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSymbol {
    /// The Cargo package, e.g. `spike`.
    pub package: String,
    /// Modules above the item, outermost first, e.g. `["loader"]`.
    pub modules: Vec<String>,
    /// Set when the item sits inside an impl block.
    pub impl_header: Option<ImplHeader>,
    /// The type or trait directly around the item (not an impl block), e.g. `Loader`.
    pub owner: Option<String>,
    /// The item's own name, e.g. `load`.
    pub name: String,
    pub shape: Shape,
}

impl ParsedSymbol {
    /// The short name people use: `JsonReader::parse`, `<CsvReader as Loader>::load`.
    pub fn display_name(&self) -> String {
        if self.shape == Shape::Impl {
            return match &self.impl_header {
                Some(ImplHeader {
                    self_type,
                    trait_name: Some(t),
                }) => format!("impl {t} for {self_type}"),
                Some(ImplHeader {
                    self_type,
                    trait_name: None,
                }) => format!("impl {self_type}"),
                None => "impl".to_string(),
            };
        }
        match (&self.impl_header, &self.owner) {
            (
                Some(ImplHeader {
                    self_type,
                    trait_name: Some(t),
                }),
                _,
            ) => {
                format!("<{self_type} as {t}>::{}", self.name)
            }
            (
                Some(ImplHeader {
                    self_type,
                    trait_name: None,
                }),
                _,
            ) => {
                format!("{self_type}::{}", self.name)
            }
            (None, Some(owner)) => format!("{owner}::{}", self.name),
            (None, None) => self.name.clone(),
        }
    }

    /// Module path plus display name: `json_reader::JsonReader::parse`.
    pub fn full_path(&self) -> String {
        if self.modules.is_empty() {
            self.display_name()
        } else {
            format!("{}::{}", self.modules.join("::"), self.display_name())
        }
    }
}

fn suffix(d: &Descriptor) -> Suffix {
    d.suffix.enum_value_or_default()
}

/// Takes a symbol string apart, read in `format`. Returns `None` for local
/// symbols (variables inside a function) and for strings that don't parse.
/// A crate's root module comes back as the module `crate`, in either format.
pub fn parse(symbol: &str, format: Format) -> Option<ParsedSymbol> {
    if is_local_symbol(symbol) {
        return None;
    }
    let mut parsed = parse_symbol(symbol).ok()?;
    let package = parsed
        .package
        .as_ref()
        .map(|p| p.name.clone())
        .unwrap_or_default();
    let target = format.target_len(&parsed.descriptors);
    parsed.descriptors.drain(..target);
    if target > 0 && parsed.descriptors.is_empty() {
        return Some(ParsedSymbol {
            package,
            modules: Vec::new(),
            impl_header: None,
            owner: None,
            name: "crate".to_string(),
            shape: Shape::Module,
        });
    }
    let (last, rest) = parsed.descriptors.split_last()?;

    let mut modules = Vec::new();
    let mut impl_header: Option<ImplHeader> = None;
    let mut owner: Option<String> = None;
    // True right after `impl#`, while we read its `[SelfType][Trait]` brackets.
    let mut reading_impl_brackets = false;

    for d in rest {
        match suffix(d) {
            Suffix::Namespace | Suffix::Package if impl_header.is_none() && owner.is_none() => {
                modules.push(d.name.clone());
            }
            Suffix::Type if d.name == "impl" => {
                impl_header = Some(ImplHeader {
                    self_type: String::new(),
                    trait_name: None,
                });
                reading_impl_brackets = true;
            }
            Suffix::TypeParameter if reading_impl_brackets => {
                add_impl_bracket(impl_header.as_mut(), &d.name);
            }
            _ => {
                reading_impl_brackets = false;
                owner = Some(d.name.clone());
            }
        }
    }

    let (name, shape) = match suffix(last) {
        // The symbol is the impl block itself: its last bracket closes the header.
        Suffix::TypeParameter if reading_impl_brackets => {
            add_impl_bracket(impl_header.as_mut(), &last.name);
            ("impl".to_string(), Shape::Impl)
        }
        Suffix::Type if last.name == "impl" => ("impl".to_string(), Shape::Impl),
        Suffix::Namespace | Suffix::Package => (last.name.clone(), Shape::Module),
        Suffix::Type => (last.name.clone(), Shape::Type),
        Suffix::Method => (last.name.clone(), Shape::Method),
        Suffix::Term => (last.name.clone(), Shape::Term),
        Suffix::Macro => (last.name.clone(), Shape::Macro),
        _ => (last.name.clone(), Shape::Other),
    };

    Some(ParsedSymbol {
        package,
        modules,
        impl_header,
        owner,
        name,
        shape,
    })
}

/// The first bracket after `impl#` is the self type, the second the trait.
fn add_impl_bracket(header: Option<&mut ImplHeader>, name: &str) {
    if let Some(h) = header {
        if h.self_type.is_empty() {
            h.self_type = name.to_string();
        } else {
            h.trait_name = Some(name.to_string());
        }
    }
}

/// The symbol one level up: `loader/Loader#load().` becomes `loader/Loader#`.
/// Returns `None` for top-level symbols and local symbols.
pub fn parent(symbol: &str, format: Format) -> Option<String> {
    if is_local_symbol(symbol) {
        return None;
    }
    let mut parsed = parse_symbol(symbol).ok()?;
    let target = format.target_len(&parsed.descriptors);
    parsed.descriptors.pop()?;
    if parsed.descriptors.len() <= target {
        return None; // Only the target is left: the item is at the top.
    }
    // Leaving an impl's brackets behind would name half a header; drop them too.
    while parsed
        .descriptors
        .last()
        .is_some_and(|d| suffix(d) == Suffix::TypeParameter)
    {
        parsed.descriptors.pop();
    }
    if parsed.descriptors.last().is_some_and(|d| d.name == "impl") {
        return None; // The parent is an impl block; the builder resolves those separately.
    }
    if parsed.descriptors.is_empty() {
        return None;
    }
    Some(format_symbol(parsed))
}

/// `GlobBuilder<'a>::build` becomes `GlobBuilder::build`, and
/// `<Wrapper<T> as Area>::area` becomes `<Wrapper as Area>::area`. A `<`
/// right after a name opens generic arguments; the `<` of `<T as Trait>`
/// doesn't follow a name, so it stays.
pub fn strip_generics(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut depth = 0;
    let mut previous: Option<char> = None;
    for ch in name.chars() {
        if depth > 0 {
            match ch {
                '<' => depth += 1,
                '>' => depth -= 1,
                _ => {}
            }
            continue;
        }
        if ch == '<' && previous.is_some_and(|p| p.is_alphanumeric() || p == '_') {
            depth = 1;
            continue;
        }
        out.push(ch);
        previous = Some(ch);
    }
    out
}

/// `shapes::<Square as Area>::area` becomes `shapes::Square::area`.
/// Expects a name already passed through [`strip_generics`].
pub fn without_trait(name: &str) -> Option<String> {
    let start = name.find('<')?;
    let (self_type, rest) = name[start + 1..].split_once(" as ")?;
    let (_, item) = rest.split_once(">::")?;
    Some(format!("{}{self_type}::{item}", &name[..start]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREFIX: &str = "rust-analyzer cargo spike 0.1.0 ";

    fn p(descriptors: &str) -> ParsedSymbol {
        parse(&format!("{PREFIX}{descriptors}"), Format::Plain).expect("symbol should parse")
    }

    #[test]
    fn inherent_method() {
        let s = p("json_reader/impl#[JsonReader]parse().");
        assert_eq!(s.package, "spike");
        assert_eq!(s.modules, vec!["json_reader"]);
        assert_eq!(s.shape, Shape::Method);
        assert_eq!(s.display_name(), "JsonReader::parse");
        assert_eq!(s.full_path(), "json_reader::JsonReader::parse");
    }

    #[test]
    fn trait_impl_method() {
        let s = p("loader/impl#[CsvReader][Loader]load().");
        assert_eq!(
            s.impl_header,
            Some(ImplHeader {
                self_type: "CsvReader".into(),
                trait_name: Some("Loader".into())
            })
        );
        assert_eq!(s.display_name(), "<CsvReader as Loader>::load");
    }

    #[test]
    fn trait_method_and_trait() {
        assert_eq!(p("loader/Loader#load().").display_name(), "Loader::load");
        let t = p("loader/Loader#");
        assert_eq!(
            (t.shape, t.display_name()),
            (Shape::Type, "Loader".to_string())
        );
    }

    #[test]
    fn free_function_and_module() {
        assert_eq!(p("main().").display_name(), "main");
        let m = p("loader/");
        assert_eq!((m.shape, m.name.as_str()), (Shape::Module, "loader"));
    }

    #[test]
    fn impl_block_itself() {
        let s = p("loader/impl#[CsvReader][Loader]");
        assert_eq!(s.shape, Shape::Impl);
        assert_eq!(s.display_name(), "impl Loader for CsvReader");
    }

    #[test]
    fn local_symbols_are_skipped() {
        assert_eq!(parse("local 3", Format::Plain), None);
    }

    #[test]
    fn parents() {
        let parent_of = |d: &str| parent(&format!("{PREFIX}{d}"), Format::Plain);
        assert_eq!(
            parent_of("loader/Loader#load()."),
            Some(format!("{PREFIX}loader/Loader#"))
        );
        assert_eq!(
            parent_of("loader/Loader#"),
            Some(format!("{PREFIX}loader/"))
        );
        assert_eq!(parent_of("main()."), None);
        // Items in impl blocks have no symbol parent; the builder uses the impl header.
        assert_eq!(parent_of("loader/impl#[CsvReader][Loader]load()."), None);
    }

    #[test]
    fn strips_generic_arguments_but_not_trait_brackets() {
        assert_eq!(
            strip_generics("GlobBuilder<'a>::build"),
            "GlobBuilder::build"
        );
        assert_eq!(
            strip_generics("<Wrapper<T> as Area>::area"),
            "<Wrapper as Area>::area"
        );
        assert_eq!(strip_generics("<Vec<Box<dyn A>> as B>::c"), "<Vec as B>::c");
        assert_eq!(strip_generics("plain::path"), "plain::path");
    }

    #[test]
    fn a_trait_impl_method_is_also_type_then_method() {
        assert_eq!(
            without_trait("shapes::<Square as Area>::area").as_deref(),
            Some("shapes::Square::area")
        );
        assert_eq!(without_trait("Square::area"), None);
    }

    #[test]
    fn std_and_dependency_symbols_parse_like_workspace_ones() {
        // rust-analyzer gives std's crates a URL where a version would be.
        let s = parse(
            "rust-analyzer cargo core https://github.com/rust-lang/rust/library/core fmt/Write#",
            Format::Plain,
        )
        .expect("symbol should parse");
        assert_eq!(
            (s.package.as_str(), s.full_path(), s.shape),
            ("core", "fmt::Write".to_string(), Shape::Type)
        );
    }

    fn t(descriptors: &str) -> ParsedSymbol {
        parse(&format!("{PREFIX}{descriptors}"), Format::TargetFirst).expect("symbol should parse")
    }

    #[test]
    fn target_first_symbols_read_like_plain_ones() {
        for (target_first, plain) in [
            (
                "lib/json_reader/impl#[JsonReader]parse().",
                "json_reader/impl#[JsonReader]parse().",
            ),
            (
                "bin/spike/loader/impl#[CsvReader][Loader]load().",
                "loader/impl#[CsvReader][Loader]load().",
            ),
            ("test/api/tests/round_trip().", "tests/round_trip()."),
            ("example/walk/main().", "main()."),
            ("custom-build/main().", "main()."),
            ("proc-macro/derive_it!", "derive_it!"),
        ] {
            assert_eq!(t(target_first), p(plain), "{target_first}");
        }
        let std = parse(
            "rust-analyzer cargo core https://github.com/rust-lang/rust/library/core lib/fmt/Write#",
            Format::TargetFirst,
        )
        .expect("symbol should parse");
        assert_eq!(std.full_path(), "fmt::Write");
    }

    #[test]
    fn a_target_alone_is_the_crate_root() {
        for root in [
            "lib/",
            "bin/rg/",
            "test/integration/",
            "custom-build/",
            "proc-macro/",
        ] {
            let s = t(root);
            assert_eq!(
                (s.shape, s.name.as_str(), s.modules.len()),
                (Shape::Module, "crate", 0),
                "{root}"
            );
        }
    }

    #[test]
    fn target_first_parents_stop_at_the_target() {
        let parent_of = |d: &str| parent(&format!("{PREFIX}{d}"), Format::TargetFirst);
        assert_eq!(
            parent_of("lib/loader/Loader#"),
            Some(format!("{PREFIX}lib/loader/"))
        );
        assert_eq!(parent_of("lib/loader/"), None);
        assert_eq!(
            parent_of("bin/rg/flags/defs/"),
            Some(format!("{PREFIX}bin/rg/flags/"))
        );
        assert_eq!(parent_of("bin/rg/flags/"), None);
        assert_eq!(parent_of("lib/"), None);
    }

    #[test]
    fn plain_symbols_keep_modules_named_like_targets() {
        assert_eq!(p("test/util/helper().").full_path(), "test::util::helper");
        assert_eq!(p("lib/").name, "lib");
    }

    #[test]
    fn the_format_is_read_from_the_symbols() {
        let with = |descriptors: &[&str]| {
            let symbols: Vec<String> = descriptors.iter().map(|d| format!("{PREFIX}{d}")).collect();
            Format::detect(symbols.iter().map(String::as_str))
        };
        assert_eq!(with(&["crate/", "loader/Loader#"]), Format::Plain);
        // A module named `test` doesn't make a plain index look target-first.
        assert_eq!(with(&["test/util/helper().", "crate/"]), Format::Plain);
        assert_eq!(
            with(&["lib/", "lib/loader/Loader#", "bin/spike/main()."]),
            Format::TargetFirst
        );
        assert_eq!(with(&["main().", "local 1"]), Format::Plain);
    }
}
