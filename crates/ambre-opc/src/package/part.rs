//! The name of a part, normalized and checked so it never climbs out of the
//! package.

/// The name of a part inside a package, absolute and without its leading
/// slash: `word/document.xml`.
///
/// A name compares in ASCII lower case, as the conventions compare it. It
/// never climbs out of the package: a target that would is refused.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartName(String);

impl PartName {
    /// A part the package layer names itself, spelled as the conventions fix
    /// it: the content types part, the `mimetype` entry, the manifest.
    pub(super) fn fixed(name: &str) -> Self {
        Self(name.to_owned())
    }

    /// The part `name` names, with or without its leading slash, or `None`
    /// for an empty name or one that climbs out of the package. A backslash
    /// reads as a slash, as some writers spell a folder.
    #[must_use]
    pub fn new(name: &str) -> Option<Self> {
        Self::resolve_from("", name)
    }

    /// The name as the archive spells it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The folder the part sits in, with its trailing slash, or the empty
    /// text at the root.
    pub(super) fn folder(&self) -> &str {
        self.0
            .rfind('/')
            .map_or("", |at| self.0.get(..=at).unwrap_or(""))
    }

    /// The extension of the part's name, after its last dot.
    #[must_use]
    pub fn extension(&self) -> Option<&str> {
        let file = self.0.rsplit('/').next().unwrap_or(&self.0);
        file.rsplit_once('.').map(|(_, extension)| extension)
    }

    /// The name of the relationships part of this part:
    /// `word/_rels/document.xml.rels`, or `_rels/.rels` for [`root`].
    #[must_use]
    pub fn relationships(&self) -> Self {
        let folder = self.folder();
        let file = self.0.get(folder.len()..).unwrap_or_default();
        Self(format!("{folder}_rels/{file}.rels"))
    }

    /// The part a relationship target names, read against this part's folder.
    #[must_use]
    pub fn resolve(&self, target: &str) -> Option<Self> {
        Self::resolve_from(self.folder(), target)
    }

    fn resolve_from(folder: &str, target: &str) -> Option<Self> {
        let target = target.replace('\\', "/");
        let (base, rest) = match target.strip_prefix('/') {
            Some(rest) => ("", rest),
            None => (folder, target.as_str()),
        };
        let mut segments: Vec<&str> = base.split('/').filter(|s| !s.is_empty()).collect();
        for segment in rest.split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    segments.pop()?;
                }
                segment => segments.push(segment),
            }
        }
        (!segments.is_empty()).then(|| Self(segments.join("/")))
    }

    /// The name in ASCII lower case, the form two names compare in.
    pub(super) fn key(&self) -> String {
        self.0.to_ascii_lowercase()
    }
}

/// The package root, whose relationships name the main part.
#[must_use]
pub fn root() -> PartName {
    PartName(String::new())
}
