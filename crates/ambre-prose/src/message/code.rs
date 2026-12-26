//! The languages a code block can be marked as, and the name each one shows
//! (`features/ambre-spec-prose-code-blocks.md section 4`).

use ambre_core::Validated;
use std::fmt;

use super::CodeLang;

/// A language the list offers. A document may carry any other tag, which an
/// import keeps as it was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Bash,
    C,
    Cpp,
    Css,
    Go,
    Html,
    Java,
    JavaScript,
    Json,
    Python,
    Rust,
    Sql,
    TypeScript,
}

impl Language {
    /// Every language of the list, in the order of the alphabet.
    pub const ALL: [Self; 13] = [
        Self::Bash,
        Self::C,
        Self::Cpp,
        Self::Css,
        Self::Go,
        Self::Html,
        Self::Java,
        Self::JavaScript,
        Self::Json,
        Self::Python,
        Self::Rust,
        Self::Sql,
        Self::TypeScript,
    ];

    /// The language a tag names. A tag has several spellings in the Markdown
    /// files of the world, and its case does not count.
    #[must_use]
    pub fn of(tag: &Validated<CodeLang>) -> Option<Self> {
        Some(match tag.as_str().to_ascii_lowercase().as_str() {
            "bash" | "sh" | "shell" => Self::Bash,
            "c" => Self::C,
            "cpp" | "c++" | "cxx" => Self::Cpp,
            "css" => Self::Css,
            "go" | "golang" => Self::Go,
            "html" => Self::Html,
            "java" => Self::Java,
            "javascript" | "js" => Self::JavaScript,
            "json" => Self::Json,
            "python" | "py" => Self::Python,
            "rust" | "rs" => Self::Rust,
            "sql" => Self::Sql,
            "typescript" | "ts" => Self::TypeScript,
            _ => return None,
        })
    }

    /// The tag the document stores for this language, as Markdown and HTML
    /// write it.
    #[must_use]
    pub fn tag(self) -> Option<Validated<CodeLang>> {
        let tag = match self {
            Self::Cpp => "cpp".to_owned(),
            other => other.to_string().to_ascii_lowercase(),
        };
        Validated::<CodeLang>::parse(tag).ok()
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Bash => "Bash",
            Self::C => "C",
            Self::Cpp => "C++",
            Self::Css => "CSS",
            Self::Go => "Go",
            Self::Html => "HTML",
            Self::Java => "Java",
            Self::JavaScript => "JavaScript",
            Self::Json => "JSON",
            Self::Python => "Python",
            Self::Rust => "Rust",
            Self::Sql => "SQL",
            Self::TypeScript => "TypeScript",
        })
    }
}

/// What a code block is marked as, as its name shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CodeName {
    /// No language.
    #[default]
    Plain,
    /// A language of the list.
    Listed(Language),
    /// A tag the list lacks, shown as the document holds it
    /// (`PROSE-UI-653`).
    Other(Validated<CodeLang>),
}

impl CodeName {
    /// The name of the tag a block stores.
    #[must_use]
    pub fn of(tag: Option<Validated<CodeLang>>) -> Self {
        match tag {
            None => Self::Plain,
            Some(tag) => Language::of(&tag).map_or(Self::Other(tag), Self::Listed),
        }
    }

    /// The tag a block of this name stores.
    #[must_use]
    pub fn tag(&self) -> Option<Validated<CodeLang>> {
        match self {
            Self::Plain => None,
            Self::Listed(language) => language.tag(),
            Self::Other(tag) => Some(tag.clone()),
        }
    }

    /// The names the list offers for a block of this name: no language first,
    /// then the languages. A tag the list lacks stays in it, second
    /// (`PROSE-UI-653`).
    #[must_use]
    pub fn offered(&self) -> Vec<Self> {
        let own = matches!(self, Self::Other(_)).then(|| self.clone());
        std::iter::once(Self::Plain)
            .chain(own)
            .chain(Language::ALL.into_iter().map(Self::Listed))
            .collect()
    }
}

impl fmt::Display for CodeName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Plain => f.write_str(ambre_commands::tr!("Plain text")),
            Self::Listed(language) => language.fmt(f),
            Self::Other(tag) => f.write_str(tag.as_str()),
        }
    }
}

/// The tests of the code module.
#[cfg(test)]
#[path = "code_tests.rs"]
mod tests;
