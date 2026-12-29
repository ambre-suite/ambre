# AMBRE -- FEATURE: THE RENDER ASSETS

**Type:** Horizontal (framework)

> What the renderer loads before it can draw anything: the fonts a script needs, the glyphs
> rasterized from them, the icons, the embedded images. Loaded once, cached bounded, shared by every
> application.

A user who types Japanese, pastes an emoji and drops a photograph asks the same thing of the
renderer three times. Find the resource, put it on the GPU, do not keep it for ever. The rules
below are that, and nothing about how a frame is drawn (`ambre-spec-frame.md`).

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `CANVAS`, shared with
`ambre-spec-frame.md`, `ambre-spec-drawing-surface.md` and `ambre-spec-high-density.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CANVAS-017` | `INV` | Every font family label MUST resolve to a loaded face before shaping; an unmatched label MUST NOT reach the shaper. | this spec section 2 | `ambre_canvas::text_cache::tests::family_labels_map_to_registered_faces`; `::registered_face_names_pass_through` | none | verified |
| `CANVAS-081` | `INV` | A layout shaped with styled spans MUST be cached apart from the same text with other spans, and a span off the text MUST shape nothing. | this spec section 2; `MURMURE-565` | `ambre_canvas::text_cache::tests::each_set_of_spans_shapes_and_caches_apart` -- a bold span adds a face and widens the text, a span past the end shapes one face, and the same set hits | none | verified |
| `CANVAS-086` | `INV` | A layout MUST be cached apart for each alignment of the same text, so a justified or a left-aligned text is never served a start-aligned layout. | this spec section 2 | `ambre_canvas::text_cache::tests::each_alignment_of_a_text_is_cached_apart` -- six alignments of one text hold six entries, and the justified line lands its last glyph further right | none | verified |
| `CANVAS-084` | `INV` | A span's indent MUST start each line of the paragraphs it holds that far right, a wrapped line too, and keep the line within the width. | this spec section 2; `MURMURE-570` | `ambre_canvas::text_shape::tests::an_indent_starts_each_line_of_its_paragraphs_past_it` -- each wrapped line of the held paragraph starts at the indent and ends within the width, the paragraphs around it start at the edge, and the CR and the LF of a CR LF each end a paragraph, as parley 0.10 breaks them | none | verified |
| `CANVAS-112` | `INV` | A span that states a font size MUST keep it while the text around it is fitted to a room. | this spec section 2; `CANVAS-081` | `ambre_canvas::text_fit::tests::a_run_with_its_own_size_keeps_it_through_a_fit` -- a title of 30 units in a text that shrinks to its room | none | verified |
| `CANVAS-113` | `INV` | Each paragraph of one layout MUST take the alignment its span states, and break where it breaks alone. An empty paragraph MUST start at its indent. | this spec section 2; `CANVAS-084`; `CANVAS-086` | `ambre_canvas::text_shape::tests::each_paragraph_takes_its_own_alignment`; `::a_mix_of_alignments_breaks_each_line_where_it_broke_alone`; `::an_empty_paragraph_starts_at_its_indent` | none | verified |
| `CANVAS-067` | `INV` | A face the application has loaded MUST be held by every thread that measures text, never by the thread that fetched it alone. | this spec section 2; `ambre-spec-architecture.md section 2` | `ambre_logic::dispatch::tests::every_prose_document_takes_the_faces_whenever_it_was_opened` -- it opens one document before the delivery and one after, and reads the face count back off both | none | verified |
| `CANVAS-097` | `INV` | The Logic thread MUST hold one copy of each face the application has loaded, however many documents and contexts measure on it. | this spec section 2; `CANVAS-067`; `ambre-spec-budgets.md section 6` | `ambre_logic::dispatch::tests::the_logic_thread_holds_one_copy_of_each_face` -- two Prose documents, one opened before the delivery and one after, a late face and a second delivery: every face handle of the export context, of each document list and of each measuring context is the registry copy by pointer identity; `ambre_draw::face::tests::a_face_built_apart_is_another_copy` -- the identity check refuses an equal copy | none | verified |
| `CANVAS-069` | `INV` | The context the UI thread shapes on MUST hold only the faces the application loaded into it: a face of the machine MUST NOT be discoverable from it. | this spec section 2; `PROSE-114` | `ambre_canvas::fonts::tests::a_built_context_discovers_no_face_of_the_machine` -- it asks for families a desktop carries; structural -- `font_context_from` builds on `font_context_from_bytes`, the one constructor, which starts from `ambre_draw::sealed_font_context`; `ambre_draw::text::tests::a_sealed_context_discovers_no_face_of_the_machine` -- that context, asked for the same families | none | verified |
| `CANVAS-018` | `INV` | A font MUST NOT be embedded in a binary. | this spec section 3; `ambre-spec-budgets.md section 5` | ci-gate -- the rustc driver of `crates/ambre-primitives`, run by `just primitives` in the CI `lint` job, refuses each font file a compile loads, whatever macro included it (`ambre_primitives::driver::rules::a_font_a_foreign_macro_includes_is_refused`) | none | verified |
| `CANVAS-100` | `INV` | The IR the renderer builds for a shader MUST hold the program that its WGSL source states. | this spec section 3; `ambre-spec-budgets.md section 5` | `ambre_canvas::shaders::tests::each_built_module_matches_its_parsed_source` -- the parsed source and the built IR of each shader validate, and write back to the same WGSL; `ambre_canvas::shaders::tests::the_committed_shader_ir_is_not_stale` -- the committed file is what the generator writes | none | verified |
| `CANVAS-101` | `INV` | A family that a metric face stands in for MUST resolve to that face by its label alone, and a family no face ships for MUST resolve to the sans. | this spec section 2, the metric faces; `CANVAS-017`; `PROSE-108` | `ambre_core::font::tests::each_named_family_maps_to_its_metric_face` -- the eight spellings, any ASCII case, and each face name map to their face, and an unknown label to none; `ambre_core::font::tests::helvetica_is_set_in_the_face_that_stands_in_for_arial` -- Helvetica sets in Arimo, as Word for Windows sets it in Arial; `ambre_draw::text::tests::each_named_family_resolves_to_its_metric_face` -- each family resolves to its face with no context; `ambre_draw::text::tests::a_face_name_resolves_to_itself` -- the map is idempotent | none | verified |
| `CANVAS-104` | `INV` | The font control of a panel MUST name a family a metric face stands in for, then that face. | this spec section 3 | `ambre_core::font::tests::the_shown_label_names_the_family_and_its_face` -- `Georgia (Gelasio)`, a face name alone, an unknown family alone; `ambre_chrome::controls_ui::an_unlisted_family_shows_its_name_and_the_face_that_draws_it` -- wasm tier: the shared picker shows the label in Prose, Trame and Toile alike | none | verified |
| `CANVAS-105` | `INV` | A lazy face MUST be fetched from the origin that served the application alone, by a path that names the face, and with no referrer. | this spec section 2, the metric faces; `ZK-001`; `ZK-060`; `UI-THREAD-004`; `CANVAS-051` | `ambre_draw::text::fallback_tests::every_lazy_face_is_a_path_on_the_own_origin` -- every path of every lazy face sits under `/fonts/`, holds no scheme and no host, and ships in the tree; `ambre_canvas::fonts::tests::every_face_is_fetched_from_the_page_origin` -- every base and lazy face path, refused a scheme or a host; `ambre_app::shell::no_referrer::an_asset_fetch_sends_no_referrer` -- wasm tier: the options of every asset fetch set an empty referrer and the `no-referrer` policy; `ambre_app::shell::no_referrer::the_page_sets_no_referrer_for_every_request` -- the page carries the referrer policy | none | verified |
| `CANVAS-051` | `INV` | A font MUST be fetched from the same origin. | this spec section 3; `UI-THREAD-004` | `ambre_canvas::fonts::tests::every_face_is_fetched_from_the_page_origin` -- every base and lazy face path, refused a scheme or a host | none | verified |
| `CANVAS-019` | `OBS` | A layout mixing text and colour emoji MUST paint both: a colour glyph through the colour atlas, a mask glyph through the alpha atlas. | this spec section 2 | `ambre_canvas::render::atlas::tests::an_emoji_rasterizes_to_colour_and_a_letter_to_a_mask` -- the raster; `ambre_canvas::render::surface::tests::a_mask_glyph_and_a_colour_glyph_land_in_their_own_batch` -- the batch each one is drawn through | none | verified |
| `CANVAS-020` | `INV` | The colour atlas MUST NOT be allocated at full size before the first colour glyph appears. | this spec section 2; `ambre-spec-budgets.md section 6` | `ambre_canvas::render::atlas::tests::the_color_atlas_is_grown_only_for_a_color_glyph` -- no request without a colour glyph, one with the first | none | verified |
| `CANVAS-087` | `INV` | A glyph past the raster cap MUST be rasterized at the cap and drawn scaled up to the size asked, so its bitmap stays bounded and the text stays visible. | this spec section 2; `ambre-spec-budgets.md section 6` | `ambre_canvas::render::atlas::tests::a_glyph_past_the_raster_cap_is_made_at_the_cap_and_drawn_scaled` -- one pixel past the side and a million share the bitmap made at the cap and carry their ratio, infinity and NaN give no glyph, and Swash is never asked past the cap; `ambre_canvas::render::surface::tests::a_glyph_made_at_the_cap_is_drawn_at_the_size_asked` -- the quad takes the ratio | none | verified |
| `CANVAS-110` | `INV` | A glyph whose bitmap is wider or taller than the atlas MUST be cached as an empty slot that takes no place in the atlas. | this spec section 2; `CANVAS-087` | `ambre_canvas::render::atlas::tests::a_glyph_larger_than_the_atlas_queues_no_upload` -- a mask wider and a mask taller than the atlas each cache an empty slot and queue no upload, and the packer refuses a rectangle wider than its side | none | verified |
| `CANVAS-108` | `INV` | A path MUST reach the tessellator only with a finite screen box inside the path extent bound and at most the path element bound of elements. | this spec section 2; `ambre-spec-budgets.md section 6` | `ambre_canvas::render::surface::tests::a_path_past_its_bounds_is_never_tessellated` -- a NaN point, a point at 1e30, a scale of 1e12 and seventy thousand elements are refused, and a line of a board is drawn | none | verified |
| `CANVAS-109` | `INV` | A GPU buffer of a batch MUST NOT grow past the buffer bound. | this spec section 2; `ambre-spec-budgets.md section 6`; `CANVAS-108` | `ambre_canvas::render::gpu::tests::a_buffer_never_grows_past_its_bound` -- a need below the bound doubles up to it, and a need past it leaves the buffer as it was | none | verified |
| `CANVAS-088` | `INV` | A stored, received or pasted font size past the cap of its application MUST read as that cap, never as a decode error. | this spec section 2; `PROSE-FEAT-022` | `ambre_core::font::tests::a_size_past_the_cap_reads_as_the_cap` -- a million points decode as the ceiling of every application, and an in-range size keeps its bytes; `ambre_prose::logic::document::style::tests::a_stored_size_past_the_prose_cap_reads_as_the_cap` -- a Prose mark, and a command still refused; `ambre_prose::logic::clipboard::html_paste::colours_and_sizes_land_canonical` -- a Prose paste; `ambre_prose::logic::clipboard::tests::a_crafted_payload_writes_only_the_marks_a_typed_mark_may` -- a Prose own-bytes paste; `ambre_prose::logic::document::tests::a_default_size_past_the_cap_reads_as_the_cap` -- a Prose default; `ambre_trame::message::style::tests::a_cell_size_past_the_cap_reads_as_the_cap` -- a Trame cell style; `ambre_toile::message::tests::a_size_choice_past_the_cap_reads_as_the_cap` -- a Toile text size | none | verified |
| `CANVAS-007` | `INV` | Every decoded image MUST pass through one bounded cache, whichever application decoded it. | this spec section 2; `ambre-spec-budgets.md section 6` | not built | unbuilt -- lands with the `One media cache` Story (`ambre-roadmap.md` E8). Toile holds a `MediaCache` in its own Logic module, and Murmure a shelf of its own in the view | unimplemented |
| `CANVAS-023` | `INV` | An icon MUST stay a vector buffer: it MUST NOT be rasterized into a bitmap atlas. | this spec section 2 | not built | unbuilt -- lands with the `The icon pipeline` Story (`ambre-roadmap.md` E6) | unimplemented |
| `CANVAS-024` | `INV` | An icon MUST be tessellated at build time, never on the frame path. | this spec section 2 | not built | unbuilt -- lands with the `The icon pipeline` Story (`ambre-roadmap.md` E6) | unimplemented |

### 1.2 Fetch a script font

A codepoint the loaded faces cannot cover appears in a string being shaped. The face it needs is
fetched, and the strings that were shaped without it are dropped.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CANVAS-006` | `POST` | A script-specific font MUST be fetched only when text needing it appears. | this spec section 2 | `ambre_canvas::fonts::tests::latin_and_symbols_never_trigger` -- every codepoint the base faces cover must classify to no lazy font, so a fetch armed for ordinary text fails | none | verified |
| `CANVAS-052` | `POST` | A script-specific font MUST be fetched once. | this spec section 2 | `ambre_canvas::fonts::tests::observe_latches_each_script_once` -- it reads the request count back after repeated observations of the same script and asserts it stays at one | none | verified |
| `CANVAS-053` | `FRAME` | Fetching a font MUST NOT block the frame that needed it. | this spec section 2; `ambre-spec-frame.md` | `ambre_canvas::fonts::tests::drain_is_empty_without_fetches` -- the empty case; `ambre_canvas::text_cache::tests::a_missing_script_arms_a_fetch_and_its_face_lands_later` -- the frame shapes at once, and the face lands on a later one | none | verified |
| `CANVAS-073` | `POST` | A face fetched after startup MUST be drained back for the other threads, and its delivery MUST reach every open document. | this spec section 2 | `ambre_canvas::fonts::tests::a_drained_face_comes_back_for_the_other_threads` -- the drain hands the registered bytes back; `ambre_logic::dispatch::tests::every_prose_document_takes_the_faces_whenever_it_was_opened` -- a later delivery reaches both documents | none | verified |
| `CANVAS-068` | `POST` | A face fetched after startup MUST travel to the other threads by the same path a base face travels. | this spec section 2 | `ambre_app::host::frame::tests::a_late_face_reaches_the_logic_thread_as_a_base_face_does` -- the base faces at boot and each late face leave through one function, and a face sent through it arrives as a font load with its bytes intact | none | verified |
| `CANVAS-089` | `POST` | A face fetched after startup MUST draw its script in every base family, on every context it is registered in, whatever order the faces arrived in. | this spec section 2; `PROSE-108`, `PDF-007` | `ambre_draw::text::fallback_tests::arabic_falls_back_to_its_face_under_every_base_family`; `::devanagari_falls_back_to_its_face_under_every_base_family`; `::cjk_falls_back_to_its_face_under_every_base_family`; `::emoji_falls_back_to_its_face_under_every_base_family` -- each script under the sans, the serif and the mono on a sealed context, no glyph 0; `::the_order_of_arrival_leaves_the_fallback_table_unchanged` -- two arrival orders hold one table; `ambre_canvas::text_cache::tests::a_drained_lazy_face_draws_its_script_in_the_base_family` -- the screen, through the drain; `selectable::a_cluster_of_several_glyphs_reads_back_once`; `::emoji_read_back_as_their_sequences`; `::a_cjk_line_reads_back`; `::a_right_to_left_word_reads_back_in_logical_order` -- the export, under the base sans; structural -- every registration of the workspace calls `ambre_draw::register_face` | none | verified |
| `CANVAS-090` | `POST` | An emoji closed by a presentation selector MUST draw from the emoji face in a base family, once that face arrived. | this spec section 2 | `ambre_draw::shaping::tests::an_emoji_closed_by_a_selector_draws_from_the_emoji_face_under_every_base_family` -- `U+2764 U+FE0F` and `U+263A U+FE0F` under the sans, the serif and the mono, alone, in a word and joined, no glyph 0; `::a_bare_heart_shapes_as_before`; `::before_the_emoji_face_arrives_a_sequence_shapes_in_its_base_family`; `::the_letters_around_a_sequence_keep_their_family`; `::a_family_pushed_as_a_property_is_dropped`; `ambre_canvas::text_cache::tests::a_drained_emoji_face_draws_a_selected_emoji_on_the_screen` -- the screen, through the drain; `ambre_canvas::editor::tests::a_typed_selected_emoji_draws_from_the_emoji_face` -- the inline editor with no span; ci-gate -- the rustc driver of `crates/ambre-primitives`, run by `just primitives` in the CI `lint` job, refuses a parley layout builder called outside `ambre_draw::text_builder`, in a test build too (`ambre_primitives::driver::bounds::a_layout_built_outside_the_one_constructor_is_refused`) | none | verified |
| `CANVAS-102` | `POST` | A style of a metric face MUST be fetched once, when a run in that style is set in a family the face stands in for, and never at startup. | this spec section 2, the metric faces; `CANVAS-006` | `ambre_canvas::text_cache::tests::a_named_metric_family_arms_its_face_once` -- a base family arms nothing, two regular texts in Georgia arm one fetch, a span in Calibri arms its own, a bold run in Georgia arms the bold file; `ambre_canvas::text_cache::tests::the_faces_a_layout_missed_arm_their_fetch_once` -- the faces a Prose layout missed arm once each, and a held cache arms none; `ambre_draw::text::fallback_tests::a_metric_face_is_held_style_by_style` -- each style names one file of its own | none | verified |
| `CANVAS-103` | `POST` | A run in a family a metric face stands in for MUST shape on the sans until the face arrives in the style of the run, then MUST be laid out again on that face. | this spec section 2, the metric faces; `PROSE-111`; `PROSE-UI-286` | `ambre_draw::text::fallback_tests::a_metric_family_shapes_on_the_sans_until_its_face_arrives` -- each face: the sans stands in, then the face registers under its name, draws Latin and its bold run takes the bold face; `ambre_draw::text::fallback_tests::a_metric_face_is_held_style_by_style` -- the regular file holds the regular style alone, and the four files hold all four; `ambre_prose::logic::layout::reflow::convergence::a_metric_face_is_missing_until_it_arrives_then_lays_the_page_out_again` -- the layout names Gelasio missing, and its arrival re-shapes the page | none | verified |
| `CANVAS-106` | `POST` | The medium face of the sans MUST be fetched once, from `/fonts/` apart from the boot faces, the first time a text is shaped at the medium weight in the sans. That text MUST shape on the regular face until the medium face arrives, then be laid out again on it. | this spec section 2, the medium sans; `CANVAS-051`; `CANVAS-053`; `ambre-spec-budgets.md section 6`, the sans medium | `ambre_canvas::text_cache::tests::a_medium_sans_text_arms_the_medium_face_once` -- the regular and the bold weight arm nothing, the monospace arms nothing, two medium texts arm one fetch; `ambre_draw::text::fallback_tests::the_medium_sans_shapes_on_the_regular_face_until_its_face_arrives` -- the regular face stands in, then the medium face joins the sans family and draws its own advances; `ambre_draw::text::fallback_tests::every_lazy_face_is_a_path_on_the_own_origin` -- its file sits under `/fonts/` and ships in the tree | none | verified |
| `CANVAS-107` | `POST` | A run set in the serif MUST shape on Noto Serif once it arrives, fetched once from `/fonts/` and never at startup. Until it arrives, the run MUST shape on DejaVu Serif, then be laid out again on Noto Serif. | this spec section 2, the serif; `CANVAS-017`; `PROSE-UI-286`; `ambre-spec-budgets.md section 6`, the page serif | `ambre_draw::text::tests::the_toolbar_labels_reach_their_face` -- the serif label resolves to Noto Serif and asks for its lazy face; `ambre_draw::text::fallback_tests::the_serif_shapes_on_dejavu_serif_until_noto_serif_arrives` -- DejaVu Serif stands in, not the sans, then Noto Serif draws Latin and Greek reaches DejaVu Serif; `ambre_canvas::text_cache::tests::a_serif_text_arms_noto_serif_once_and_its_arrival_lays_it_out_again` -- two serif texts arm one fetch, and the arrival drops the stale layouts; `ambre_canvas::fonts::tests::the_page_serif_is_required_once_and_fetched_outside_the_boot` -- no boot face | none | verified |
| `CANVAS-116` | `POST` | A sign the asked family lacks and a base face holds MUST draw on that base face, the same before and after any lazy face arrives. | this spec section 2, the fallback table; `PROSE-108` | `ambre_draw::text::fallback_tests::a_sign_the_family_lacks_draws_on_one_base_face_everywhere` -- nine signs, beside a letter and alone, under the sans, the serif, the mono and a metric face, with the lazy faces and without them | none | verified |
| `CANVAS-117` | `POST` | A symbol of the first plane MUST ask for the emoji face when that face draws it, and for no face otherwise. | this spec section 2, the fallback table; `CANVAS-051` | `ambre_draw::text::fallback_tests::a_symbol_asks_for_the_emoji_face_only_when_that_face_draws_it` -- each code of the three blocks, against the map of the file | none | verified |

### 1.3 Overflow an atlas or a cache

The working set outgrows its cap. Both stores answer the same way: drop the coldest entries and
keep the allocation where it is.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `CANVAS-021` | `POST` | The glyph atlas MUST repack by least recent use on overflow, never grow. | this spec section 2; `ambre-spec-budgets.md section 6` | `ambre_canvas::render::atlas::tests::an_overflow_repacks_the_hot_glyphs_at_the_next_frame` -- an atlas driven past its capacity keeps its size | none | verified |
| `CANVAS-022` | `POST` | The layout cache MUST evict by least recent use on overflow, never clear itself whole. | this spec section 2 | `ambre_canvas::text_cache::tests::an_overflow_evicts_the_coldest_layouts_and_keeps_the_rest` -- a cache driven past its cap | none | verified |
| `CANVAS-054` | `FRAME` | A repack or an eviction MUST NOT change what a surviving glyph or layout draws. | this spec section 2; derived | `ambre_canvas::render::atlas::tests::a_repack_moves_a_surviving_glyph_and_changes_nothing_it_draws` -- the repack; `ambre_canvas::text_cache::tests::an_eviction_changes_nothing_a_surviving_layout_draws` -- the eviction | none | verified |

* **Budget.** six rows: the memory and atlas caps of `ambre-spec-budgets.md section 6`, the
  `< 1 ms` cold-cache shape of `section 2`, and the binary rows of `section 5`. None is read by a
  check.
* **Boundary.** the font fetch is the one network path this layer opens, same-origin by
  `CANVAS-018` and the single exception `UI-THREAD-004` names to the UI thread's ban. This layer
  holds no key and reaches no relay. A metric face too (`CANVAS-105`).
* **Verification.** 38 `verified`, 3 `unimplemented`. The atlases and the layout cache are driven on
  the host past their capacity, and what survives is compared with what it drew before. The font
  fetch and its origin are read from the paths, and a source gate refuses an embedded face. The send
  of a late face runs in the browser tier, through the function the boot send calls.

---

## 2. MODEL

**CRDT containers.** none. An asset is derived from the document, never stored in it.

**The two font tiers.** One byte type, two lifetimes. There is no third: a face of the machine is
never read, on any thread (`CANVAS-069`, `PDF-007`, `PROSE-114`).

```rust
// ambre-canvas/src/fonts.rs

/// The base faces, fetched at startup from the same origin. A face that fails
/// to fetch is logged and omitted.
pub async fn fetch_base_font_faces() -> Vec<FontBytes>;

/// The lazy faces (`ambre-draw`), so the Logic thread classifies a codepoint
/// without the graphics stack.
pub enum LazyFont { Cjk, Arabic, Devanagari, Emoji, PageSerif, Metric(MetricFace, MetricStyle), SansMedium }

/// Which lazy scripts were requested, and the faces fetched since the last drain.
pub struct LazyFontLoader { /* private: the requested set and the inbox */ }

impl LazyFontLoader {
    /// Start one fetch per lazy script seen for the first time in `text`.
    pub fn observe(&mut self, text: &str);
    /// Register the arrived faces and hand their bytes back, for the other threads.
    pub fn drain_into(&mut self, font_cx: &mut parley::FontContext) -> Vec<FontBytes>;
}
```

| Tier | Faces | When it loads | Coverage |
|---|---|---|---|
| base | Noto Sans in four styles, DejaVu Serif, DejaVu Sans Mono | at startup, one `fetch` on the UI thread | Latin, Latin Extended, Cyrillic, Greek |
| lazy | CJK, Arabic, Devanagari, and Noto Color Emoji | the first time Parley meets a codepoint the base faces do not cover (`CANVAS-006`) | one face per script, fetched once |
| lazy | the six metric faces, one file per style | the first time a run in that style names a family one stands in for (`CANVAS-102`) | Latin, with the advances of the family it replaces |
| lazy | Noto Serif in a Latin subset, regular, bold and italic | the first time a run is set in the serif, or a Prose page opens (`CANVAS-107`, `PROSE-UI-286`) | Latin; DejaVu Serif draws the rest |
| lazy | Noto Sans Medium, weight 500 | the first time a text is shaped at the medium weight in the sans, which a shape label is (`CANVAS-106`) | the codepoints of the regular sans |

The UI thread is the only one that can fetch. It fetches once and hands the bytes to the Logic
thread over the bus (`CANVAS-067`, `CANVAS-068`). Two `FontContext` in one linear memory
read the same blob. The Logic thread measures pages (`PROSE-115`) and exports PDF, and a face it
never received shapes into tofu.

**One copy per face on the Logic thread** (`CANVAS-097`). The thread holds a context per open
Prose document and one export context. A clone of the bytes per holder would cost each face
2 + 2N times for N documents. So a delivered face enters one `FaceRegistry`, which wraps the bytes
in the reference-counted blob fontique reads. Every holder takes a clone of that blob, which shares
the bytes, and a face delivered twice is admitted once. A context built later, such as the text
cache of an export, seeds itself from the registry and fetches nothing.

A script face fetched later takes the same route, on the frame that registers it
(`CANVAS-068`). All bundled faces are OFL 1.1
or equally permissive (`crates/ambre-app/fonts/LICENSES.md`). Under Trunk the files sit in
`crates/ambre-app/fonts/` and are copied to `dist/fonts/`.

**The medium sans.** A stored record holds a bold flag or a weight on the CSS scale, and the base
sans ships 400 and 700 alone. A look of the layout cache adds the medium face, 500, which the
board draws a shape label in (`features/ambre-spec-toile-elements.md`, `TOILE-315`). The face
joins the family of the sans by its typographic family name, so the shaper picks it by weight. Until
it arrives, the shaper matches 500 to the regular face, as CSS does.

Its arrival drains like a
script face, which drops the stale layouts (`CANVAS-106`). A metric face ships no medium file, so a
medium run in a metric family asks for its regular style.

**The serif.** By a ruling of the owner of 2026-12-16, the serif is Noto Serif in every
application. A label `Serif` draws the face of the Prose page and of the chrome mockup. Main
embeds none of its bytes, so the face is fetched the first time a run is set in it. Until it
arrives, the run shapes on DejaVu Serif, a base face, and never on the sans.

Its arrival drains like a script face, which drops the stale layouts (`CANVAS-107`). DejaVu Serif
also draws each script the Latin subset of Noto Serif lacks.

**The metric faces.** An imported document names the family its author's machine held, such as
Georgia. Ambre cannot ship those faces, so each named family maps to one face under the SIL Open
Font License 1.1 with the same advance widths. A line of the document then breaks where it broke.

No free face holds the widths of Garamond. The owner ruled on 2026-12-20 that EB Garamond stands
in for it all the same. The text keeps its design, and a line may break where it did not.

| Family | Face | Upstream |
|---|---|---|
| Georgia | Gelasio | `SorkinType/Gelasio` |
| Calibri | Carlito | `google/fonts`, `ofl/carlito` |
| Cambria | Caladea | `google/fonts`, `ofl/caladea` |
| Arial, Helvetica | Arimo | `googlefonts/arimo` |
| Times New Roman, Times | Tinos | `googlefonts/tinos` |
| Courier New, Courier | Cousine | `googlefonts/cousine` |
| Garamond | EB Garamond, its own widths | `octaviopardo/EBGaramond12` |

`ambre_core::MetricFace` holds the map, so the panel names the face without the graphics stack
(`CANVAS-104`). The label alone resolves the face (`CANVAS-101`), and a run shapes on the sans until
it arrives in the style of the run (`CANVAS-103`). Each style is a file fetched on its own, so a
document in regular Calibri never fetches its bold.

Arimo, Tinos and Cousine are the faces Liberation 2 derives from, with the same metrics. Each file,
its source and its digest are in `crates/ambre-app/fonts/LICENSES.md`.

The origin that served the application learns which face a browser fetched, as it learns a script.
No fetch carries a referrer, since the address of the page names the document a view shows. No
other host learns anything (`CANVAS-105`, `ZK-060`).

**The fallback table.** A sealed context has none: the system backend fills it, and the seal turns
that backend off. So `ambre_draw::register_face` writes it, on every thread and in the export
context alike. Each lazy face answers the scripts it covers, and the emoji face also answers the
generic emoji family (`CANVAS-089`).

Each registration rewrites the table in one fixed order: the emoji face, DejaVu Serif, DejaVu Sans
Mono, then CJK. Two peers then shape a shared symbol on one face.

The two DejaVu faces answer the common, Latin, Greek and Cyrillic scripts, since a sign takes the
script of the letters around it. Noto Sans holds few arrows and few mathematical signs. Without the
two faces, a double arrow drew the box of a missing glyph until the CJK face came (`CANVAS-116`). A
sign the emoji face draws too, such as a diagonal arrow, still moves to it on arrival. A symbol that
face does not draw, such as a music note, never fetches its 10 MB (`CANVAS-117`).

**An emoji closed by a presentation selector.** parley 0.10 counts `U+FE0F` as mapped, so a base
face claims `U+2764 U+FE0F` whole and the table never sees it. `ambre_draw::text_builder` is the
one constructor of a layout. It gives each such sequence the generic emoji family, then its base
family (`CANVAS-090`). That family is empty until the emoji face arrives. The inline editor lays
such a text out through it too.

**Family resolution is shared** (`CANVAS-017`). Every renderer and every inline editor maps a
toolbar label through `registered_face` to a shipped face. A label is `Sans`, `Serif`,
`Monospace`, `Default`, a CSS generic, or an unknown string. The mapping is idempotent: a face name maps to
itself, save DejaVu Serif, which names the serif and so maps to Noto Serif (`CANVAS-107`). A lazy
face goes to the shaper with the base face that stands in for it, so the label always reaches a
loaded face. An unmatched `Named` family handed to Parley shapes zero glyphs, which is the failure this
rule exists to make impossible.

**Shaping.** Parley delegates to HarfRust and Skrifa, both pure Rust. The Unicode bidirectional
algorithm and the UAX #14 line-breaking algorithm are Parley's, so Arabic and Hebrew need no code
of ours.

**From a string to pixels.** Four stages, and a cache between each pair.

1. `TextCache` keys a Parley `Layout` on the text, the size, the wrap width, the alignment, the
   weight, the slant, the emergency-break flag and the family. The styled spans join the key
   (`CANVAS-081`). A span's indent starts the lines of its paragraphs past it (`CANVAS-084`).
   A span may state a size and an alignment of its own (`CANVAS-112`, `CANVAS-113`).
   A hit costs nothing; a miss shapes (`CANVAS-022`).
2. every string the cache shapes is offered to the lazy loader. It fetches a face the first time it
   sees a codepoint the base faces cannot cover (`CANVAS-006`).
3. Swash rasterizes each glyph, keyed on the font blob id, the glyph id and the size. A peer
   writes the size, so each application reads a size past its cap as the cap (`CANVAS-088`).
   The caps are those of the office counterparts: 1638 points for Prose, 409 for Trame and
   4000 for Toile (`PROSE-FEAT-313`, `TRAME-259`, `TOILE-UI-399`). `FontSize` itself holds at
   most the highest of the three. A zoom can still multiply that size. So the atlas rasterizes
   past half its side at that cap, and the quad draws the bitmap scaled up (`CANVAS-087`).
4. the glyph lands in one of two atlases, and its slot records which (`CANVAS-019`).

| Atlas | Format | Size | Holds | Allocation |
|---|---|---|---|---|
| alpha | `R8Unorm` | 2048x2048 | every mask glyph, tinted by the vertex colour | at startup |
| colour | `Rgba8Unorm` | 2048x2048 | a `Content::Color` glyph, straight alpha, drawn untinted | lazily, on the first colour glyph (`CANVAS-020`) |

Both use a shelf packer, a one-pixel pad against bilinear bleed, and LRU compaction that re-queues
retained bitmaps rather than calling Swash again (`CANVAS-021`). Two pipelines share the
`GlyphVertex` layout and the same blending; `draw_glyphs` routes each glyph by `slot.atlas`, so
one layout paints digits and emoji correctly.

**The emoji face is a bitmap build.** Noto Color Emoji in its CBDT form, because swash 0.2.7 does
not rasterize COLRv1. It is lazy, never in the startup bundle, and every application gets colour
emoji through `draw_glyphs` with no work of its own.

**The icons, as designed.** A vector pipeline with no run-time cost, and no code today.

```rust
/// Index into the compiled icon atlas. Each icon is a pre-tessellated vertex buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Icon(pub u16);
```

1. a build script scans `assets/icons/*.svg`;
2. `usvg` parses each file into curves;
3. the curves become a `lyon::path::Path`;
4. lyon tessellates it into `VertexBuffers<Vertex, u16>`;
5. the buffers are serialized into one blob, included with `include_bytes!`;
6. `Icon(u16)` indexes an offset in that blob.

At run time the blob loads once and each icon is one draw call through the paths pipeline
(`CANVAS-023`, `CANVAS-024`).

**The images.** A decoded image is RGBA8 pixels, produced by the `image` crate with only the PNG,
JPEG, WebP and GIF decoders compiled in. One bounded LRU serves every consumer: a board picture, a
sheet chart, an inline illustration. The memory budget is therefore one number rather than the sum
of three nobody set together (`CANVAS-007`). Toile is the heaviest consumer, so the **cap** may need
revisiting; the **mechanism** stays common.

**Code:** `crates/ambre-canvas/src/fonts.rs` holds the script classifier and the lazy loader, and
`crates/ambre-canvas/src/text_cache.rs` the layout cache and `registered_face`. The two
atlases, the shelf packer and the compaction are in `crates/ambre-canvas/src/render/atlas.rs`.
The icon pipeline and the shared image cache have no code.

---

## 3. SURFACE

| Trigger | Behaviour |
|---|---|
| the application starts | the base faces are fetched from the same origin and text is drawable |
| a character outside the base faces appears | its face is fetched once, and the text reflows when it arrives |
| an emoji appears | the colour atlas is allocated on the first one, and the emoji paints in colour |
| a font family is picked in a toolbar | the label resolves to a loaded face, and an unknown label falls back to the sans |
| a document names Georgia, Calibri, Cambria, Arial, Times or Courier | its metric face is fetched once, the text lays out again on it, and the panel names the family and the face |
| the same string is drawn again | it is served from the layout cache with no shaping |
| a document embeds an image | it is decoded once and served from the shared cache on every later frame |
| an icon is drawn | its pre-tessellated vertex buffer is submitted, sharp at any density |
| a render pipeline is built | its shader reaches wgpu as naga IR that generated code builds, so the client parses no WGSL |

**Two rows above are designs.** No icon exists in the tree, and the shared image cache does not
exist: an image reaches a surface only through the path
`3-Toile/features/ambre-spec-toile-media.md` describes.

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| Fonts are fetched, never embedded | `include_bytes!` | it pays the weight twice and caches nothing. Both the UI thread and the Logic thread need the same faces, and a fetch from the same origin is deduplicated by the browser's HTTP cache: one download, two contexts. It also takes about 600 KB of raw weight out of the WASM binary, which `ambre-spec-budgets.md section 5` counts. |
| The fonts are served from the Ambre server | Google Fonts or any other CDN | a font request carries the page that made it and the scripts the reader needs. Sent to a third party, that is a profile of what a user reads, and it is sent on a document nobody else is supposed to see. |
| A script-specific face is fetched on first sight | one bundle covering everything | bundling CJK, Arabic, Devanagari and colour emoji at startup costs every user the union of every script. Fetching on the first uncovered codepoint costs each user their own. |
| A script-specific face is fetched on first sight | a per-document declaration of the scripts it uses | a paste falsifies it immediately: the codepoint arrives after the declaration was written, and the face it needs is the one nobody asked for. |
| Two atlases, not one | a single `Rgba8Unorm` atlas | it pays four times the memory so that emoji, which are rare, can share a pipeline with digits, which are not. Text dominates the working set and a mask glyph costs one byte a texel. |
| Two atlases, not one | a colour atlas allocated at startup | it spends 16 MB on documents that hold no emoji, which is most of them. |
| The emoji face is the CBDT bitmap build | the COLRv1 build | it is smaller and currently invisible: swash 0.2.7 rasterizes no COLRv1 table, so the vector build shapes and paints nothing. A bitmap emoji at atlas resolution is what the user actually sees. |
| Shaping is pure Rust | HarfBuzz through a C binding | a C binding is an unaudited dependency inside the process that holds the plaintext document, and the pillar in `README.md` refuses it. HarfRust is HarfBuzz ported by the same people. |
| A lazy face is a script fallback | each caller names the lazy faces in its family stack | every renderer, measurer and export builds its own stack, so each would get the bug once. A face named in a stack also answers the codepoints the base face covers: the emoji face maps the digits. |
| An emoji sequence takes the emoji family in its style | parley 0.12 | a spike on 2026-11-10 still drew `U+263A U+FE0F` from a base face and regressed a bare `U+2764`. It also added 18 KB to Main and a second `skrifa`. |
| A lazy face is a script fallback | the fallback table in order of arrival | two peers fetch the faces in different orders, so a symbol two faces cover would shape on a different face per peer (`PROSE-108`). |
| Arial, Times and Courier map to Arimo, Tinos and Cousine | Liberation Sans, Serif and Mono | Liberation 2 derives from these three, with the same metrics. Its built files ship only as a release attachment, which no git object pins, and its tree holds FontForge sources. Each face here is a git blob at a pinned commit, so its digest is checked against upstream. |
| A metric face ships as upstream built it | a Latin subset cut by `pyftsubset` | a cut face is a modified version, and Carlito reserves its name under the OFL. An unmodified file also keeps its digest equal to the upstream blob. |
| A metric face ships as four static files | the variable builds of `google/fonts` | one instance per style is what the PDF writer embeds and what the shaper selects by weight. A variable face asks both to handle the `fvar` axes. |
| The family label is resolved in one place | each renderer mapping its own labels | it is what `CANVAS-017` withdrew: an unmatched `Named` family shapes zero glyphs, so the failure is invisible text rather than an error, and each renderer gets to have the bug once. |
| Icons stay vector | a bitmap texture atlas | it blurs on a high-density screen and needs a second set at each density. A tessellated path is sharp at any density, so `ambre-spec-high-density.md` has nothing to say about icons; the tessellation is a build-time cost and the frame path pays a draw call and nothing else. |
| A shader reaches wgpu as naga IR built by generated code | WGSL text, parsed at run time | the WGSL front end of naga weighs 177 321 raw bytes and 53 366 brotli bytes of Main, measured on 2026-12-02 (`ambre-spec-budgets.md section 5`). It parses five fixed files on every start. |
| A shader reaches wgpu as naga IR built by generated code | the IR serialized at build time and deserialized at run time | the deserializer of every IR type links in place of the front end, and serde code is no smaller than a parser. |
| A shader reaches wgpu as naga IR built by generated code | SPIR-V, through `ShaderSource::SpirV` | the SPIR-V front end of naga links `petgraph` and a parser of its own, so Main trades one front end for another. |
| One image cache for the suite | a decoded-image cache per application | it is what exists today: three caches means the memory budget is the sum of three caps nobody set together, and a picture pasted from a board into a sheet is decoded twice. |

---

## 5. NOT BUILT, AND NOT YET RULED

* **No icon exists.** There is no `assets/icons/` directory, no `Icon` type and no tessellation
  step. The two generators of `ambre-canvas` write the design tokens (`src/tokens.rs`) and the
  shader IR (`src/shaders.rs`), and nothing else. The whole pipeline of section 2 is a design
  (`The icon pipeline`, `ambre-roadmap.md` E6).
* **The shared image cache does not exist.** Toile holds a `MediaCache` in its Logic thread, keyed
  by content hash, and it is a fetch deduplicator rather than a decoded-pixel cache. No application
  shares it and no budget row is read against it (`CANVAS-007`).
* **No atlas is measured.** The 4 MB alpha atlas, the 16 MB colour atlas and the under 10 MB font
  budget are figures in `ambre-spec-budgets.md section 6` that nothing reports. An overflow is
  discovered as a dropped frame.
* **The layout cache is bounded by its caller.** `evict_if_oversized` takes the cap as a parameter
  and the frame passes 5 000. The bound is a literal in the render path rather than a budget.
* **Nothing rules on a font that fails to load.** A `fetch` for a lazy face can 404 or time out,
  and no row says what the text does then.
* **System fonts are banned, not merely absent.** Every context is sealed in `ambre-draw`, so a
  native build discovers no face either. A native desktop that wanted them would lift the ban in a
  row of its own, and give up that two peers shape alike (`README.md`).

---

## 6. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| When a frame runs, and which layers it rebuilds | `ambre-spec-frame.md` |
| The call a renderer makes to paint a glyph or an image | `ambre-spec-drawing-surface.md` |
| What a high-density display changes about rasterization | `ambre-spec-high-density.md` |
| Why the UI thread may open this one network path at all | `ambre-spec-ui.md`, `UI-THREAD-004` |
| The memory, binary and shaping budgets these figures come from | `ambre-spec-budgets.md` |
| How a picture is uploaded, hashed, fetched and placed in a document | `3-Toile/features/ambre-spec-toile-media.md`, `4-Prose/features/ambre-spec-prose-images.md` |
| How a page is paginated in the Logic thread, and why it needs the same faces | `4-Prose/features/ambre-spec-prose-pagination.md` |
