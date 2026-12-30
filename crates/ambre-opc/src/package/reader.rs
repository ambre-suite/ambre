//! The OPC package a reader opens: the archive and its content types, and the
//! payload kinds of its bytes.

use std::collections::BTreeMap;

use ambre_core::{Payload, PayloadKind};

use crate::{Archive, OpcError, PartName, RelId, RelKind, RelTarget, RelType, Relationship, xml};

/// An open OPC package: the archive and its content types.
pub struct Package<'a> {
    archive: Archive<'a>,
    defaults: BTreeMap<String, String>,
    overrides: BTreeMap<String, String>,
}

/// The name of the content types part, which every package carries.
pub(super) const CONTENT_TYPES: &str = "[Content_Types].xml";

impl<'a> Package<'a> {
    /// The package `bytes` hold.
    ///
    /// # Errors
    ///
    /// Every error of [`Archive::open`], and any error of reading
    /// `[Content_Types].xml`.
    pub fn open(bytes: &'a [u8]) -> Result<Self, OpcError> {
        let mut package = Self {
            archive: Archive::open(bytes)?,
            defaults: BTreeMap::new(),
            overrides: BTreeMap::new(),
        };
        let types = PartName::fixed(CONTENT_TYPES);
        let bytes = package
            .part(&types)?
            .ok_or(OpcError::MissingPart(CONTENT_TYPES))?;
        let entries =
            xml::elements(bytes.as_bytes()).map_err(|_| OpcError::Malformed(CONTENT_TYPES))?;
        for entry in entries {
            let content_type = entry.attr("ContentType").unwrap_or_default();
            match entry.name.as_str() {
                "Default" => {
                    if let Some(extension) = entry.attr("Extension") {
                        package
                            .defaults
                            .insert(extension.to_ascii_lowercase(), content_type.to_owned());
                    }
                }
                "Override" => {
                    if let Some(name) = entry.attr("PartName").and_then(PartName::new) {
                        package
                            .overrides
                            .insert(name.key(), content_type.to_owned());
                    }
                }
                _ => {}
            }
        }
        Ok(package)
    }

    /// Whether the package holds the part `name`.
    #[must_use]
    pub fn contains(&self, name: &PartName) -> bool {
        self.archive.contains(name)
    }

    /// The name of every part, as [`Archive::part_names`] lists them.
    #[must_use]
    pub fn part_names(&self) -> Vec<PartName> {
        self.archive.part_names()
    }

    /// The content type of the part `name`: its override, or the default of
    /// its extension.
    #[must_use]
    pub fn content_type(&self, name: &PartName) -> Option<&str> {
        self.overrides
            .get(&name.key())
            .or_else(|| {
                name.extension()
                    .and_then(|extension| self.defaults.get(&extension.to_ascii_lowercase()))
            })
            .map(String::as_str)
    }

    /// The bytes of the part `name`, as [`Archive::part`] reads them.
    ///
    /// # Errors
    ///
    /// Every error of [`Archive::part`].
    pub fn part(&mut self, name: &PartName) -> Result<Option<Payload<PartBytes>>, OpcError> {
        self.archive.part(name)
    }

    /// The relationships of the part `source`, or of the package for
    /// [`root`](crate::root). A part with no relationships part has none.
    ///
    /// # Errors
    ///
    /// Any error of reading the relationships part, and
    /// [`OpcError::Malformed`] for one that is not well-formed.
    pub fn relationships(&mut self, source: &PartName) -> Result<Vec<Relationship>, OpcError> {
        let Some(bytes) = self.part(&source.relationships())? else {
            return Ok(Vec::new());
        };
        let entries = xml::elements(bytes.as_bytes())
            .map_err(|_| OpcError::Malformed("a relationships part"))?;
        Ok(entries
            .into_iter()
            .filter(|entry| entry.name == "Relationship")
            .filter_map(|entry| {
                let id = RelId::new(entry.attr("Id")?);
                let kind = RelType::spelled(entry.attr("Type").unwrap_or_default());
                let target = entry.attr("Target")?;
                let target = if entry.attr("TargetMode") == Some("External") {
                    RelTarget::External(target.to_owned())
                } else {
                    RelTarget::Part(source.resolve(target)?)
                };
                Some(Relationship { id, kind, target })
            })
            .collect())
    }

    /// The part the first relationship of `kind` from `source` names.
    ///
    /// # Errors
    ///
    /// Any error of reading the relationships part.
    pub fn related(
        &mut self,
        source: &PartName,
        kind: RelKind,
    ) -> Result<Option<PartName>, OpcError> {
        Ok(self
            .relationships(source)?
            .into_iter()
            .find_map(|rel| match rel.target {
                RelTarget::Part(name) if rel.is(kind) => Some(name),
                _ => None,
            }))
    }
}

/// The bytes of one part of a package, as the archive stores them
/// inflated. `Payload<PartBytes>`.
pub enum PartBytes {}

impl PayloadKind for PartBytes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PartBytes");
}

/// The bytes of a written package. `Payload<PackageBytes>`.
pub enum PackageBytes {}

impl PayloadKind for PackageBytes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PackageBytes");
}

/// A written package is the file a codec hands back.
impl ambre_core::Becomes<ambre_client_core::FileBytes> for PackageBytes {}

/// A file a package embeds whole, as the workbook of a chart.
impl ambre_core::Becomes<PartBytes> for ambre_client_core::FileBytes {}
