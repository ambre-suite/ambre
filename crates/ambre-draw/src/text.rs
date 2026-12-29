// ambre-draw/src/text.rs
// ============================================================================
// The font choices every thread has to make the same way.
//
// Two peers paginate the same document and must reach the same page count
// (`features/ambre-spec-prose-pagination.md section 1.5`). A layout is a
// function of the text, the page box and the faces it was measured on. The
// first two are shared through the CRDT; the faces are not.
//
// So the faces are pinned instead. Ambre ships its own, none is taken from the
// device, and a family label is resolved by the label alone. What remains is
// script coverage, which a peer gains as it fetches. A set of `LazyScripts`
// names what a measurement was missing, so a consumer tells a settled layout
// from one still waiting for a face.
// ============================================================================

use ambre_core::{AssetPaths, Flags, FlagsKind, FontFamily, MetricFace, Slant, StaticKey, Weight};

use crate::face::FontFace;
use parley::fontique::Script;

/// One of the families the application ships (`PROSE-108`, `CANVAS-017`).
///
/// A document writes a family label as free text and nothing checks it. The
/// set of faces that label can reach is closed, and it is this enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BundledFamily {
    /// Noto Sans, in regular, bold, italic and bold-italic.
    Sans,
    /// DejaVu Serif, a base face. No family resolves to it: it stands in for
    /// the serif until Noto Serif arrives (`CANVAS-107`).
    Serif,
    /// DejaVu Sans Mono.
    Mono,
    /// Noto Serif in a Latin subset, in regular, bold and italic: the serif
    /// of every application, and the face of the Prose page. It is a lazy
    /// face, fetched on the first open of a Prose page or the first run set
    /// in the serif. A run in it shapes on DejaVu Serif until it arrives
    /// (`CANVAS-107`).
    PageSerif,
    /// A face with the metrics of a family Ambre cannot ship, in regular,
    /// bold, italic and bold-italic (`CANVAS-101`). Each style is a lazy face,
    /// fetched when a run in it names its family. A run falls back to the sans
    /// until it arrives.
    Metric(MetricFace),
}

impl BundledFamily {
    /// The name the shaper knows this family by.
    #[must_use]
    pub fn face_name(self) -> &'static str {
        match self {
            BundledFamily::Sans => "Noto Sans",
            BundledFamily::Serif => "DejaVu Serif",
            BundledFamily::Mono => "DejaVu Sans Mono",
            BundledFamily::PageSerif => "Noto Serif",
            BundledFamily::Metric(face) => face.face_name(),
        }
    }

    /// The height of a line of this family over its font size. It is the
    /// ascent and the descent of the face, or of the family a metric face stands in
    /// for. A line spacing of one is this height.
    #[must_use]
    pub fn line_factor(self) -> f32 {
        match self {
            BundledFamily::Sans | BundledFamily::PageSerif => 1.362,
            BundledFamily::Serif | BundledFamily::Mono => 1.1641,
            BundledFamily::Metric(face) => face.line_factor(),
        }
    }

    /// The room set after each character, over the font size. A metric face
    /// narrower than the family it stands in for is set out to its width.
    #[must_use]
    pub fn tracking(self) -> f32 {
        match self {
            BundledFamily::Metric(face) => face.tracking(),
            _ => 0.0,
        }
    }

    /// The lazy face a run of this family in `style` is drawn in, or `None`
    /// for a base family (`CANVAS-102`). A metric face is fetched per style.
    #[must_use]
    pub fn lazy_face(self, style: MetricStyle) -> Option<LazyFont> {
        match self {
            BundledFamily::Sans | BundledFamily::Serif | BundledFamily::Mono => None,
            BundledFamily::PageSerif => Some(LazyFont::PageSerif),
            BundledFamily::Metric(face) => Some(LazyFont::Metric(face, style)),
        }
    }
}

/// One of the four styles a metric face ships in, each in a file of its own
/// and fetched apart (`CANVAS-102`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MetricStyle {
    Regular,
    Bold,
    Italic,
    BoldItalic,
}

impl MetricStyle {
    /// Every style, in the order of the files of a face.
    pub const ALL: [MetricStyle; 4] = [
        MetricStyle::Regular,
        MetricStyle::Bold,
        MetricStyle::Italic,
        MetricStyle::BoldItalic,
    ];

    /// The style a run of `weight` and `slant` is drawn in.
    #[must_use]
    pub fn of(weight: Weight, slant: Slant) -> Self {
        match (weight, slant) {
            (Weight::Regular, Slant::Upright) => MetricStyle::Regular,
            (Weight::Bold, Slant::Upright) => MetricStyle::Bold,
            (Weight::Regular, Slant::Italic) => MetricStyle::Italic,
            (Weight::Bold, Slant::Italic) => MetricStyle::BoldItalic,
        }
    }

    /// The weight of the style.
    #[must_use]
    pub fn weight(self) -> Weight {
        match self {
            MetricStyle::Regular | MetricStyle::Italic => Weight::Regular,
            MetricStyle::Bold | MetricStyle::BoldItalic => Weight::Bold,
        }
    }

    /// The slant of the style.
    #[must_use]
    pub fn slant(self) -> Slant {
        match self {
            MetricStyle::Regular | MetricStyle::Bold => Slant::Upright,
            MetricStyle::Italic | MetricStyle::BoldItalic => Slant::Italic,
        }
    }
}

/// Resolve a family to a shipped face, reading nothing but the family.
///
/// This is the whole of family resolution in the workspace (`CANVAS-017`). It
/// never consults a font context, so two peers resolve one family alike even
/// when their contexts hold different faces (`PROSE-108`).
///
/// A face name reads as its family ([`FontFamily::from_label`]), which makes
/// the mapping idempotent: a caller may route an already-resolved face through
/// here again. A family no face ships for lands on the shipped sans. An
/// unmatched name handed to the shaper would produce no glyphs at all, and
/// that measures as an empty block.
///
/// A family that a metric face stands in for resolves to that face, by its
/// label alone (`CANVAS-101`). The arrival of the face does not change the
/// answer, so two peers measure one family on one face.
///
/// The serif resolves to Noto Serif, the face of the Prose page, by a ruling
/// of the owner of 2026-12-16 (`CANVAS-107`).
#[must_use]
pub fn resolve_family(family: &FontFamily) -> BundledFamily {
    match family {
        FontFamily::Serif => BundledFamily::PageSerif,
        FontFamily::Mono => BundledFamily::Mono,
        FontFamily::Other(name) if name == BundledFamily::PageSerif.face_name() => {
            BundledFamily::PageSerif
        }
        FontFamily::Other(_) => family
            .metric_face()
            .map_or(BundledFamily::Sans, BundledFamily::Metric),
        FontFamily::Sans => BundledFamily::Sans,
    }
}

/// A script the shipped base faces do not cover, fetched when text needs it.
///
/// The base faces cover Latin, Latin Extended, Cyrillic and Greek. Anything
/// else is one of these, and it arrives only once a codepoint asks for it
/// (`CANVAS-006`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LazyFont {
    /// Han ideographs, Kana, Hangul, CJK symbols and full/half-width forms.
    Cjk,
    /// Arabic, its supplements, and the Arabic presentation forms.
    Arabic,
    /// Devanagari.
    Devanagari,
    /// Full-color emoji, from the CBDT bitmap build of Noto Color Emoji.
    Emoji,
    /// The page serif, [`BundledFamily::PageSerif`]. No codepoint asks for
    /// it; the first open of a Prose page, or the first run in the serif,
    /// does. A run set in it that a
    /// context cannot cover is missing it, as a run misses a script.
    PageSerif,
    /// One style of a metric face, [`BundledFamily::Metric`]. No codepoint
    /// asks for it; a run in that style, set in a family the face stands in
    /// for, does (`CANVAS-102`).
    Metric(MetricFace, MetricStyle),
    /// The medium face of Noto Sans, weight 500, in the subset of the regular
    /// face. No codepoint asks for it; the first text shaped at the medium
    /// weight in the sans does, which a shape label is (`CANVAS-106`). Until
    /// it arrives, the run draws in the regular face.
    SansMedium,
}

/// The signs of Miscellaneous Symbols and Dingbats, U+2600 to U+27BF, that
/// the emoji face draws, one bit each.
const EMOJI_SYMBOLS: [u64; 7] = [
    0x0700_c44d_2132_401f,
    0xc800_0169_800f_ff05,
    0x6003_0c83_1afc_0000,
    0x27bf_0600_001a_c130,
    0x0018_0102_2054_bf24,
    0x0000_0018_00b8_5090,
    0x8001_0002_00e0_0000,
];

/// Whether the emoji face draws the symbol `code` of the first plane.
fn is_emoji_symbol(code: u32) -> bool {
    let bit = code.wrapping_sub(0x2600);
    let listed = EMOJI_SYMBOLS
        .get((bit / 64) as usize)
        .is_some_and(|word| (word >> (bit % 64)) & 1 == 1);
    listed || matches!(code, 0x2B05..=0x2B07 | 0x2B1B | 0x2B1C | 0x2B50 | 0x2B55)
}

impl LazyFont {
    /// Every lazy script, in the order [`LazyScripts::iter`] reports them.
    pub const ALL: [LazyFont; 34] = [
        LazyFont::Cjk,
        LazyFont::Arabic,
        LazyFont::Devanagari,
        LazyFont::Emoji,
        LazyFont::PageSerif,
        LazyFont::Metric(MetricFace::Gelasio, MetricStyle::Regular),
        LazyFont::Metric(MetricFace::Gelasio, MetricStyle::Bold),
        LazyFont::Metric(MetricFace::Gelasio, MetricStyle::Italic),
        LazyFont::Metric(MetricFace::Gelasio, MetricStyle::BoldItalic),
        LazyFont::Metric(MetricFace::Carlito, MetricStyle::Regular),
        LazyFont::Metric(MetricFace::Carlito, MetricStyle::Bold),
        LazyFont::Metric(MetricFace::Carlito, MetricStyle::Italic),
        LazyFont::Metric(MetricFace::Carlito, MetricStyle::BoldItalic),
        LazyFont::Metric(MetricFace::Caladea, MetricStyle::Regular),
        LazyFont::Metric(MetricFace::Caladea, MetricStyle::Bold),
        LazyFont::Metric(MetricFace::Caladea, MetricStyle::Italic),
        LazyFont::Metric(MetricFace::Caladea, MetricStyle::BoldItalic),
        LazyFont::Metric(MetricFace::Arimo, MetricStyle::Regular),
        LazyFont::Metric(MetricFace::Arimo, MetricStyle::Bold),
        LazyFont::Metric(MetricFace::Arimo, MetricStyle::Italic),
        LazyFont::Metric(MetricFace::Arimo, MetricStyle::BoldItalic),
        LazyFont::Metric(MetricFace::Tinos, MetricStyle::Regular),
        LazyFont::Metric(MetricFace::Tinos, MetricStyle::Bold),
        LazyFont::Metric(MetricFace::Tinos, MetricStyle::Italic),
        LazyFont::Metric(MetricFace::Tinos, MetricStyle::BoldItalic),
        LazyFont::Metric(MetricFace::Cousine, MetricStyle::Regular),
        LazyFont::Metric(MetricFace::Cousine, MetricStyle::Bold),
        LazyFont::Metric(MetricFace::Cousine, MetricStyle::Italic),
        LazyFont::Metric(MetricFace::Cousine, MetricStyle::BoldItalic),
        LazyFont::Metric(MetricFace::EbGaramond, MetricStyle::Regular),
        LazyFont::Metric(MetricFace::EbGaramond, MetricStyle::Bold),
        LazyFont::Metric(MetricFace::EbGaramond, MetricStyle::Italic),
        LazyFont::Metric(MetricFace::EbGaramond, MetricStyle::BoldItalic),
        LazyFont::SansMedium,
    ];

    /// Classify a codepoint into the lazy script covering it.
    ///
    /// `None` means the base faces already cover it: Latin, Cyrillic, Greek,
    /// punctuation and symbols. Only a `Some` can ever ask for a fetch.
    ///
    /// The ranges follow the Unicode blocks, and they take the common blocks
    /// per script rather than every one. An unassigned codepoint inside a
    /// covered block maps to that script, which still renders tofu from the
    /// right family.
    #[must_use]
    pub fn for_char(c: char) -> Option<LazyFont> {
        match c as u32 {
            // Arabic, Arabic Supplement, Arabic Extended-A, and the two
            // presentation-forms blocks.
            0x0600..=0x06FF
            | 0x0750..=0x077F
            | 0x08A0..=0x08FF
            | 0xFB50..=0xFDFF
            | 0xFE70..=0xFEFF => Some(LazyFont::Arabic),
            // Devanagari.
            0x0900..=0x097F => Some(LazyFont::Devanagari),
            // CJK: symbols and punctuation, Hiragana, Katakana, Han ext-A, Han
            // unified, Hangul syllables, CJK compatibility ideographs, and the
            // half and full-width forms.
            0x3000..=0x30FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFF00..=0xFFEF => Some(LazyFont::Cjk),
            // Emoji: the supplementary-plane pictograph blocks, the enclosed
            // and symbol blocks including the regional indicators. Then the
            // BMP symbols the emoji face draws, and no other: a music note
            // comes from a base face (`CANVAS-117`).
            //
            // The BMP text-arrows block is left to the base faces. Those
            // glyphs are monochrome symbols, so claiming them here would fetch
            // the emoji face and still tofu.
            0x1F000..=0x1FAFF => Some(LazyFont::Emoji),
            code => is_emoji_symbol(code).then_some(LazyFont::Emoji),
        }
    }

    /// The family name this script's face registers under.
    ///
    /// A collection that answers this name holds the face, so a caller can ask
    /// whether it is able to measure the script at all (`PROSE-110`).
    #[must_use]
    pub fn face_name(self) -> &'static str {
        match self {
            LazyFont::Cjk => "Noto Sans SC",
            LazyFont::Arabic => "Noto Sans Arabic",
            LazyFont::Devanagari => "Noto Sans Devanagari",
            LazyFont::Emoji => "Noto Color Emoji",
            LazyFont::PageSerif => "Noto Serif",
            LazyFont::Metric(face, _) => face.face_name(),
            // The medium face joins the family of the base sans.
            LazyFont::SansMedium => "Noto Sans",
        }
    }

    /// Whether `font_cx` holds this face. A metric face is held per style: its
    /// family must hold a face of that weight and slant (`CANVAS-103`).
    #[must_use]
    pub fn is_held(self, font_cx: &mut parley::FontContext) -> bool {
        let Some(id) = font_cx.collection.family_id(self.face_name()) else {
            return false;
        };
        let Some(family) = font_cx.collection.family(id) else {
            return false;
        };
        let style = match self {
            LazyFont::Metric(_, style) => style,
            // The base sans holds the family alone: the medium face is held
            // once a face of weight 500 joins it.
            LazyFont::SansMedium => {
                return family
                    .fonts()
                    .iter()
                    .any(|font| font.weight() == parley::fontique::FontWeight::MEDIUM);
            }
            _ => return true,
        };
        family.fonts().iter().any(|font| {
            let weight = if font.weight() >= parley::fontique::FontWeight::SEMI_BOLD {
                Weight::Bold
            } else {
                Weight::Regular
            };
            let slant = if font.style() == parley::fontique::FontStyle::Normal {
                Slant::Upright
            } else {
                Slant::Italic
            };
            weight == style.weight() && slant == style.slant()
        })
    }

    /// The scripts, as the shaper itemizes text, whose runs fall back to this
    /// face when the asked family misses a glyph (`CANVAS-089`).
    ///
    /// A CJK punctuation mark and some emoji itemize as the common script, so
    /// both faces answer it. Parley reaches most emoji through the generic
    /// emoji family instead, which [`register_face`] also wires.
    #[must_use]
    pub fn fallback_scripts(self) -> &'static [Script] {
        const CJK: [Script; 6] = [
            Script::from_bytes(*b"Hani"),
            Script::from_bytes(*b"Hira"),
            Script::from_bytes(*b"Kana"),
            Script::from_bytes(*b"Hang"),
            Script::from_bytes(*b"Bopo"),
            COMMON_SCRIPT,
        ];
        const ARABIC: [Script; 1] = [Script::from_bytes(*b"Arab")];
        const DEVANAGARI: [Script; 1] = [Script::from_bytes(*b"Deva")];
        const EMOJI: [Script; 1] = [COMMON_SCRIPT];
        match self {
            LazyFont::Cjk => &CJK,
            LazyFont::Arabic => &ARABIC,
            LazyFont::Devanagari => &DEVANAGARI,
            LazyFont::Emoji => &EMOJI,
            // A family, not a script: a run reaches it by its family alone.
            LazyFont::PageSerif | LazyFont::Metric(..) | LazyFont::SansMedium => &[],
        }
    }

    /// Every same-origin asset this face is fetched from. A script has one
    /// file, the page serif three styles, and a style of a metric face one.
    ///
    /// The files live under `crates/ambre-app/fonts/` and Trunk copies them to
    /// `dist/fonts/`. A missing file leaves tofu rather than failing a boot.
    /// Each is a path on the origin that served the application, never a URL
    /// of another host (`CANVAS-105`).
    #[must_use]
    pub fn asset_urls(self) -> &'static [StaticKey<AssetPaths>] {
        const PAGE_SERIF_FILES: [StaticKey<AssetPaths>; 3] = [
            StaticKey::new("/fonts/NotoSerif-Regular.ttf"),
            StaticKey::new("/fonts/NotoSerif-Bold.ttf"),
            StaticKey::new("/fonts/NotoSerif-Italic.ttf"),
        ];
        const CJK: [StaticKey<AssetPaths>; 1] = [StaticKey::new("/fonts/NotoSansSC-Regular.otf")];
        const ARABIC: [StaticKey<AssetPaths>; 1] =
            [StaticKey::new("/fonts/NotoSansArabic-Regular.ttf")];
        const DEVANAGARI: [StaticKey<AssetPaths>; 1] =
            [StaticKey::new("/fonts/NotoSansDevanagari-Regular.ttf")];
        const EMOJI: [StaticKey<AssetPaths>; 1] = [StaticKey::new("/fonts/NotoColorEmoji.ttf")];
        const SANS_MEDIUM: [StaticKey<AssetPaths>; 1] =
            [StaticKey::new("/fonts/NotoSans-Medium.ttf")];
        match self {
            LazyFont::Cjk => &CJK,
            LazyFont::Arabic => &ARABIC,
            LazyFont::Devanagari => &DEVANAGARI,
            LazyFont::Emoji => &EMOJI,
            LazyFont::PageSerif => &PAGE_SERIF_FILES,
            LazyFont::SansMedium => &SANS_MEDIUM,
            LazyFont::Metric(face, style) => {
                let at = style as usize;
                metric_files(face).get(at..=at).unwrap_or(&[])
            }
        }
    }

    /// The set that holds this script alone: its bit in a set of
    /// [`LazyScripts`].
    #[must_use]
    pub const fn as_set(self) -> Flags<LazyScripts> {
        match self {
            LazyFont::Cjk => Flags::of::<1>(),
            LazyFont::Arabic => Flags::of::<2>(),
            LazyFont::Devanagari => Flags::of::<4>(),
            LazyFont::Emoji => Flags::of::<8>(),
            LazyFont::PageSerif => Flags::of::<16>(),
            // Bit 33, after the 28 bits of the metric faces.
            LazyFont::SansMedium => Flags::of::<{ 1 << 33 }>(),
            // Bits 5 to 32: four per face, one per style, in the order of
            // `MetricFace::ALL` and `MetricStyle::ALL`.
            LazyFont::Metric(face, style) => {
                // Each bit lies inside `LazyScripts::ALL`, so `new` never
                // refuses one (`each_lazy_face_holds_its_own_bit`).
                match Flags::new(1 << (5 + (face as u64) * 4 + (style as u64))) {
                    Some(set) => set,
                    None => Flags::EMPTY,
                }
            }
        }
    }
}

/// The lazy scripts, the marker of the set `Flags<LazyScripts>`: held as
/// bits so two peers compare one value. Each member is a
/// [`LazyFont::as_set`].
///
/// Pagination carries one of these to name the scripts a document used and no
/// face covered (`PROSE-110`). Empty means the measurement had every face it
/// asked for, which is the only state a stored page number may rest on
/// (`PROSE-112`).
#[derive(PartialEq, Eq)]
pub enum LazyScripts {}

impl FlagsKind for LazyScripts {
    type Repr = u64;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ScriptSet");
    const ALL: u64 = (1 << 34) - 1;
}

/// The four styles of a metric face, in the order of [`MetricStyle::ALL`],
/// under `/fonts/` (`CANVAS-102`).
fn metric_files(face: MetricFace) -> &'static [StaticKey<AssetPaths>] {
    macro_rules! styles {
        ($name:literal) => {{
            const FILES: [StaticKey<AssetPaths>; 4] = [
                StaticKey::new(concat!("/fonts/", $name, "-Regular.ttf")),
                StaticKey::new(concat!("/fonts/", $name, "-Bold.ttf")),
                StaticKey::new(concat!("/fonts/", $name, "-Italic.ttf")),
                StaticKey::new(concat!("/fonts/", $name, "-BoldItalic.ttf")),
            ];
            &FILES
        }};
    }
    match face {
        MetricFace::Gelasio => styles!("Gelasio"),
        MetricFace::Carlito => styles!("Carlito"),
        MetricFace::Caladea => styles!("Caladea"),
        MetricFace::Arimo => styles!("Arimo"),
        MetricFace::Tinos => styles!("Tinos"),
        MetricFace::Cousine => styles!("Cousine"),
        MetricFace::EbGaramond => styles!("EBGaramond"),
    }
}

impl LazyScripts {
    /// The scripts in `set`, in the order of [`LazyFont::ALL`].
    pub fn iter(set: Flags<Self>) -> impl Iterator<Item = LazyFont> {
        LazyFont::ALL
            .into_iter()
            .filter(move |script| set.contains(script.as_set()))
    }

    /// Every lazy script a string asks for.
    #[must_use]
    pub fn of_text(text: &str) -> Flags<Self> {
        text.chars()
            .filter_map(LazyFont::for_char)
            .fold(Flags::EMPTY, |set, script| set.with(script.as_set()))
    }
}

/// A font context holding nothing but what a caller registers into it
/// (`PROSE-114`, `PDF-007`, `CANVAS-069`).
///
/// A default context discovers the faces of the machine it runs on. Parley
/// then falls back to them for any codepoint the asked family misses, inside
/// the shaper and below every rule a caller states. A device face would bend a
/// measurement or a page with nothing to catch it. Sealing the collection is
/// the only place the ban can hold, so every thread builds its context here.
#[must_use]
pub fn sealed_font_context() -> parley::FontContext {
    parley::FontContext {
        collection: parley::fontique::Collection::new(parley::fontique::CollectionOptions {
            shared: false,
            system_fonts: false,
        }),
        source_cache: parley::fontique::SourceCache::default(),
    }
}

/// The script of a codepoint every script shares: punctuation, symbols, most
/// emoji.
const COMMON_SCRIPT: Script = Script::from_bytes(*b"Zyyy");

/// A face that answers the scripts the asked family misses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fallback {
    /// A base face, held from the start.
    Base(BundledFamily),
    /// A lazy face, once it arrives.
    Lazy(LazyFont),
}

impl Fallback {
    fn face_name(self) -> &'static str {
        match self {
            Self::Base(family) => family.face_name(),
            Self::Lazy(script) => script.face_name(),
        }
    }

    /// The scripts whose runs reach this face. A sign takes the script of the
    /// letters around it, so a base face answers each script it can write. An
    /// Arabic or a CJK run keeps the face of its script.
    fn scripts(self) -> &'static [Script] {
        const WRITTEN: [Script; 4] = [
            COMMON_SCRIPT,
            Script::from_bytes(*b"Latn"),
            Script::from_bytes(*b"Grek"),
            Script::from_bytes(*b"Cyrl"),
        ];
        match self {
            Self::Base(_) => &WRITTEN,
            Self::Lazy(script) => script.fallback_scripts(),
        }
    }
}

/// The order in which the faces answer a script several of them cover.
///
/// The emoji face comes first: the others draw some emoji in monochrome.
/// The two base faces come before the CJK face, which holds many signs too.
/// Every peer holds the base faces, so a sign no lazy face is fetched for
/// draws alike everywhere (`CANVAS-116`).
///
/// The order is fixed, never the order of arrival. Two peers then shape one
/// codepoint on one face, whichever face each fetched first (`PROSE-108`).
pub(crate) const FALLBACK_ORDER: [Fallback; 6] = [
    Fallback::Lazy(LazyFont::Emoji),
    Fallback::Base(BundledFamily::Serif),
    Fallback::Base(BundledFamily::Mono),
    Fallback::Lazy(LazyFont::Cjk),
    Fallback::Lazy(LazyFont::Arabic),
    Fallback::Lazy(LazyFont::Devanagari),
];

/// Register the faces of one font file into `font_cx`, and make each face of
/// `FALLBACK_ORDER` the fallback of the scripts it covers (`CANVAS-089`).
///
/// A sealed context has no fallback table: the system backend alone fills
/// one, and the seal turns that backend off. Parley then tries the asked
/// family and nothing else, so a lazy script under a base family shapes as
/// glyph 0. So does a sign the sans lacks, such as a double arrow. Every registration of the workspace goes through here, so each
/// thread and the export context wire the same table.
///
/// The table names only the faces already in the collection, so a lazy face
/// still costs nothing until its script appears (`CANVAS-006`). Each call
/// rewrites the table whole, in `FALLBACK_ORDER`: a face registered twice
/// is named once, and the order of arrival leaves no trace.
///
/// The context registers the shared blob of `face`, so it reads the bytes the
/// caller holds and copies none (`CANVAS-097`).
pub fn register_face(font_cx: &mut parley::FontContext, face: &FontFace) {
    let families = face.register_into(&mut font_cx.collection);
    let held: Vec<(Fallback, parley::fontique::FamilyId)> = FALLBACK_ORDER
        .into_iter()
        .filter_map(|face| {
            let id = font_cx.collection.family_id(face.face_name())?;
            Some((face, id))
        })
        .collect();
    let arrived = held
        .iter()
        .any(|(_, id)| families.iter().any(|(registered, _)| registered == id));
    if !arrived {
        // A face that answers no script: the table stays as it was.
        return;
    }
    for &(face, _) in &held {
        for &key in face.scripts() {
            let answering = held
                .iter()
                .filter(|(other, _)| other.scripts().contains(&key))
                .map(|&(_, id)| id);
            font_cx.collection.set_fallbacks(key, answering);
        }
    }
    if let Some(&(_, emoji)) = held
        .iter()
        .find(|(face, _)| *face == Fallback::Lazy(LazyFont::Emoji))
    {
        // Parley asks the generic emoji family for a cluster it reads as an
        // emoji, before any script fallback.
        font_cx
            .collection
            .set_generic_families(parley::GenericFamily::Emoji, core::iter::once(emoji));
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;

/// Each lazy face, once registered, serves its script under every base family
/// (`CANVAS-089`).
///
/// A caller names a base family and nothing else. The shaper then has to find
/// the lazy face by itself, on a sealed context, as a peer shapes a document
/// that mixes scripts. Glyph 0 is the face's missing glyph: a run that holds
/// one drew tofu.
#[cfg(test)]
#[path = "text_fallback_tests.rs"]
pub(crate) mod fallback_tests;
