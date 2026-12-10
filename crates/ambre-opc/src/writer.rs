//! The package a codec writes: its parts, their content types and their
//! relationships, in an archive that is the same for the same parts.

use std::collections::BTreeMap;
use std::io::{Cursor, Write};

use ambre_core::Payload;

use crate::package::CONTENT_TYPES;
use crate::{OpcError, PackageBytes, PartBytes, PartName, RelId, RelKind, RelTarget, root, xml};

/// A package being written: its parts, their content types and their
/// relationships. The archive it writes is the same for the same parts:
/// every entry carries the one date of a ZIP archive's epoch.
#[derive(Default)]
pub struct PackageWriter {
    parts: Vec<(PartName, Payload<PartBytes>)>,
    defaults: BTreeMap<String, String>,
    overrides: Vec<(PartName, String)>,
    relationships: BTreeMap<PartName, Vec<(RelId, RelKind, RelTarget)>>,
}

impl PackageWriter {
    /// A package with the two defaults every package uses: the
    /// relationships parts and plain XML.
    #[must_use]
    pub fn new() -> Self {
        let mut writer = Self::default();
        writer.default_type(
            "rels",
            "application/vnd.openxmlformats-package.relationships+xml",
        );
        writer.default_type("xml", "application/xml");
        writer
    }

    /// Give every part of `extension` the content type `content_type`.
    pub fn default_type(&mut self, extension: &str, content_type: &str) {
        self.defaults
            .insert(extension.to_owned(), content_type.to_owned());
    }

    /// Add the part `name` holding `bytes`, with its own content type when
    /// one is given. A part added twice keeps the last bytes and type, at the
    /// place of the first.
    pub fn part(&mut self, name: PartName, content_type: Option<&str>, bytes: Payload<PartBytes>) {
        self.overrides.retain(|(held, _)| held.key() != name.key());
        if let Some(content_type) = content_type {
            self.overrides.push((name.clone(), content_type.to_owned()));
        }
        match self
            .parts
            .iter_mut()
            .find(|(held, _)| held.key() == name.key())
        {
            Some((_, held)) => *held = bytes,
            None => self.parts.push((name, bytes)),
        }
    }

    /// Whether the package holds the part `name` so far.
    #[must_use]
    pub fn holds(&self, name: &PartName) -> bool {
        self.parts.iter().any(|(held, _)| held.key() == name.key())
    }

    /// Add a relationship from `source` and answer its id, numbered from
    /// `rId1` in the order the relationships of `source` were added.
    pub fn relate(&mut self, source: &PartName, kind: RelKind, target: RelTarget) -> RelId {
        let rels = self.relationships.entry(source.clone()).or_default();
        let id = RelId(format!("rId{}", rels.len() + 1));
        rels.push((id.clone(), kind, target));
        id
    }

    /// The archive.
    ///
    /// # Errors
    ///
    /// [`OpcError::DanglingRelationship`] when a relationship hangs from or
    /// reaches a part the package does not hold, and
    /// [`OpcError::WriteFailed`] when the ZIP writer fails.
    pub fn finish(self) -> Result<Payload<PackageBytes>, OpcError> {
        let dangling = self.relationships.iter().any(|(source, rels)| {
            (*source != root() && !self.holds(source))
                || rels.iter().any(|(_, _, target)| match target {
                    RelTarget::Part(name) => !self.holds(name),
                    RelTarget::External(_) => false,
                })
        });
        if dangling {
            return Err(OpcError::DanglingRelationship);
        }
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .last_modified_time(zip::DateTime::default());
        let mut put = |name: &str, bytes: &[u8]| -> Result<(), OpcError> {
            zip.start_file(name, options)
                .map_err(|_| OpcError::WriteFailed)?;
            zip.write_all(bytes).map_err(|_| OpcError::WriteFailed)
        };
        put(CONTENT_TYPES, self.content_types().as_bytes())?;
        for (source, rels) in &self.relationships {
            put(
                source.relationships().as_str(),
                relationships_part(source, rels).as_bytes(),
            )?;
        }
        for (name, bytes) in &self.parts {
            put(name.as_str(), bytes.as_bytes())?;
        }
        let cursor = zip.finish().map_err(|_| OpcError::WriteFailed)?;
        Ok(Payload::new(cursor.into_inner()))
    }

    fn content_types(&self) -> Payload<PartBytes> {
        let mut xml = xml::XmlWriter::new();
        xml.open(
            "Types",
            &[(
                "xmlns",
                "http://schemas.openxmlformats.org/package/2006/content-types",
            )],
        );
        for (extension, content_type) in &self.defaults {
            xml.empty(
                "Default",
                &[("Extension", extension), ("ContentType", content_type)],
            );
        }
        for (name, content_type) in &self.overrides {
            let part = format!("/{}", name.as_str());
            xml.empty(
                "Override",
                &[("PartName", &part), ("ContentType", content_type)],
            );
        }
        xml.close("Types");
        xml.finish()
    }
}

/// The relationships part of `source`, each target part written relative to
/// the folder of `source`, as Office writes it.
fn relationships_part(
    source: &PartName,
    rels: &[(RelId, RelKind, RelTarget)],
) -> Payload<PartBytes> {
    let mut xml = xml::XmlWriter::new();
    xml.open(
        "Relationships",
        &[(
            "xmlns",
            "http://schemas.openxmlformats.org/package/2006/relationships",
        )],
    );
    for (id, kind, target) in rels {
        match target {
            RelTarget::Part(name) => {
                let relative = relative_target(source, name);
                xml.empty(
                    "Relationship",
                    &[
                        ("Id", id.as_str()),
                        ("Type", kind.uri()),
                        ("Target", &relative),
                    ],
                );
            }
            RelTarget::External(address) => xml.empty(
                "Relationship",
                &[
                    ("Id", id.as_str()),
                    ("Type", kind.uri()),
                    ("Target", address),
                    ("TargetMode", "External"),
                ],
            ),
        }
    }
    xml.close("Relationships");
    xml.finish()
}

/// The path from the folder of `source` to the part `target`, as a
/// relationship writes it: `media/a.png` from `word/document.xml`, and
/// `../slideLayouts/slideLayout1.xml` from `ppt/slides/slide1.xml`.
pub(super) fn relative_target(source: &PartName, target: &PartName) -> String {
    let from: Vec<&str> = source
        .folder()
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    let to: Vec<&str> = target.as_str().split('/').collect();
    let shared = from
        .iter()
        .zip(&to)
        .take_while(|(a, b)| a.eq_ignore_ascii_case(b))
        .count();
    let climbs = from.len().saturating_sub(shared);
    let mut path: Vec<&str> = std::iter::repeat_n("..", climbs).collect();
    path.extend(to.iter().skip(shared));
    path.join("/")
}
