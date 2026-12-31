# AMBRE -- THE BUDGET REGISTER

**Type:** Register (every budget of the workspace)

> Every performance and resource target Ambre commits to, one row each. A rule that must hold a
> budget cites the row here instead of restating the figure.

* **Every budget of the workspace is a row here.** A budget a reader cannot compare to its
  neighbour is a number, not a target. No component spec carries one of its own, and a rule that
  must hold a budget cites the row instead (`CANVAS-005`, `FIXTURE-007`). `Method` names the mechanism
  that measures the row, and "**none exists**" is the honest value.
* **This file is a register, not a specification.** It states no rule of its own, so it declares no
  contract table: `ambre-spec-template.md section 4` holds what a file of this class owes.

---

## 1. THE CLIENT, PER OPERATION (TARGET: MOBILE HARDWARE 2024)

| Operation | Target (P95 mobile) | Ceiling | Thread | Method |
|-----------|-------------------|---------|--------|---------|
| queue send/receive UI <-> Logic (`ambre_bus::conduit`, shared heap, by move) | < 1 us | -- | UI <-> Logic | benchmark |
| Logic <-> Sync `postMessage` (postcard encode + structured clone / transfer) | < 1 ms | -- | Main <-> Sync | benchmark |
| Scroll round-trip UI -> Logic -> UI (P1) | < 2 ms | -- | UI <-> Logic | benchmark e2e |
| Outbound encryption 1 KB (compress+AEAD+HMAC+Ed25519) | < 200 us | < 500 us | Sync | criterion |
| Inbound decryption 1 KB (verify+HMAC+AEAD+decompress) | < 350 us | < 1 ms | Sync | criterion |
| Full crypto round-trip (excluding network) | < 600 us | < 1.5 ms | Sync | criterion |
| Log head in the public data of one update, wire bytes (`SYNC-206`) | 34 B, for a log under 128 entries | 43 B | Sync -> relay | `ambre_protocol::tests::a_log_head_costs_an_update_at_most_43_bytes` -- 2 B on an empty log, 34 B below 128 entries, 43 B at a place of `u64::MAX`, by postcard, read on 2026-11-14. The relay stores each update whole, so each delta stored costs the same bytes more. A peer checks a head against its log from the end, so a current head costs one comparison of 32 bytes. Only a head the log does not hold costs one more signature check |
| Log entry in the public data of one update, wire bytes (`SYNC-218`) | 264 B, for a log under 128 entries | 273 B | Sync -> relay | `ambre_protocol::tests::a_log_entry_costs_an_update_at_most_273_bytes` -- 1 B on an empty log. A revoke costs 233 B below 128 entries and clocks, and 251 B at a place and a cap of `u64::MAX`. An invite costs 264 B below 128 entries, and 273 B at a place of `u64::MAX`, by postcard, read on 2026-12-17. The digest of the member's keys added 32 B to each entry (`SYNC-369`): an entry cannot name the X-Wing key itself, 1 216 B. The digest of the wrap an invite or a self-join carries added 33 B to those, and 1 B to the others (`SYNC-348`). Dropping the exchange key, which that digest covers, took 32 B back from each entry (`SYNC-197`). A channel revoke adds at most 418 B: 16 document caps at clocks of `u64::MAX` (`SYNC-311`), read on 2026-11-23. A removal past 16 documents posts its other caps in continuations, each within the same 418 B (`SYNC-319`). Each snapshot name costs 48 B, and eight cost 386 B (`SYNC-401`), read on 2026-12-26. With the head, an update carries 298 B of log metadata below 128 entries. The relay stores each update whole, so each delta stored costs the same bytes more. A peer checks the entry only for a head its log does not hold: one encode, one hash and one signature check |
| Log head and log entry in the public data of one presence sample, wire bytes (`SYNC-262`) | 267 B, for a revoke in a log under 128 entries | 316 B | Sync -> relay | `ambre_protocol::tests::a_log_head_and_entry_cost_an_ephemeral_at_most_316_bytes` -- 3 B on an empty log. A revoke costs 267 B below 128 entries and clocks, and 294 B at a place and a cap of `u64::MAX`. An invite costs 316 B at a place of `u64::MAX`, by postcard, read on 2026-12-17. The digest of the member's keys added 32 B (`SYNC-369`), and the digest of the wrap an invite carries 33 B (`SYNC-348`). Dropping the exchange key took 32 B back (`SYNC-197`). A channel revoke adds at most 418 B, as for an update, read on 2026-11-23. Eight snapshot names add 386 B more (`SYNC-401`), read on 2026-12-26. The relay keeps no sample past its expiry, so the cost is per send, at the pace of presence. A current head costs a receiver one comparison of 32 bytes; only a head the log does not hold costs the check of its entry and of the sample signature |
| Body of one relay answer, bytes the Sync worker reads (`SYNC-277`) | -- | 16 MiB | relay -> Sync | `ambre_sync::http::tests::an_answer_past_its_ceiling_is_no_answer`. A members answer with its log is the largest relay answer, and stays far under it. The ceiling bounds the worker's memory against a relay that answers without end (audit `W206`) |
| Body of one object from the store, a snapshot or a media blob, bytes the Sync worker reads (`SYNC-277`) | -- | 128 MiB | store -> Sync | `ambre_sync::http::tests::an_answer_past_its_ceiling_is_no_answer`. It sits above the 50 MiB of a snapshot and the 100 MiB of a media blob, the defaults the relay binds into an upload link (`ambre-spec-object-store.md`) |
| One socket frame from the relay, bytes before the copy into the Sync worker (`SYNC-277`) | -- | 128 MiB | relay -> Sync | `ambre_sync::websocket::tests::a_socket_frame_past_its_ceiling_is_not_read`. A replay page is one frame of up to 1 000 deltas, so the ceiling sits far above one delta. A wasm memory never shrinks, so the check comes before the copy (audit `W206`) |
| Ciphertext one document holds in quarantine (`SYNC-276`), and again in each hold of deltas a listing decides (`SYNC-310`) | -- | 32 MiB | Sync | `ambre_sync::updates::tests::a_quarantine_past_its_bytes_drops_the_oldest`; `ambre_sync::updates::tests::a_hold_past_its_bytes_drops_the_oldest`. The count cap of 1 000 updates alone admits a thousand of the relay's largest deltas, gigabytes in all (audit `W206`) |
| Snapshot compression 100 KB (ruzstd) | < 5 ms | -- | Sync | criterion |
| Passphrase-sealed file, one seal or one open (Argon2id, then one AEAD pass over the whole container) | < 1 s | < 2 s | Sync | the login work factor, deliberately: 64 MiB, 3 passes, 1 lane, paid per file rather than per session, because it is also what an offline guessing attack pays (`ambre-spec-docfile.md`, `DOCFILE-014`). The 64 MiB is the largest transient the Sync worker allocates, and it is released with the call -- **none exists** |
| Quarantine release, 100 updates | < 1 ms | -- | Sync | criterion -- **none exists** |
| `doc.import()` Loro update (1 KB delta) | < 2 ms | -- | Logic | criterion |
| Murmure authorship check, one received delta read as a Loro JSON update | < 50 us | -- | Logic | criterion `ambre-murmure` `segment_json_check` -- 2.3 us on a desktop in native code, whatever the size of the segment. The fork it replaced measured 3.5 ms at 500 messages and 51.6 ms at 5000 (`segment_fork_check`). The phone figure assumes a phone about 7 times slower than the desktop: the ratio of the inbound open budget (350 us) to its desktop measure (50 us). The `Murmure measured on a phone` Story (`ambre-roadmap.md` E5) replaces that ratio with a measure |
| Authorship check, one received delta of Trame, Toile or Prose read from its Loro blob metadata | < 1 ms | -- | Logic | criterion -- **none exists**: `decode_import_blob_meta` decodes the whole blob without importing it, so its cost grows with the delta |
| Writers of each container, first read of the authored lists after an open of Prose or Toile | < 100 ms at 100 000 operations | -- | Logic | criterion -- **none exists**, and the target is a guess: `ContainerWriters` in `ambre-crdt` exports the whole log as JSON once, so its cost grows with the history; each later read takes only the operations written since. One entry per container ever written stays in memory (`AUTHOR-039`, audit `W703`) |
| Murmure space leave, the rotation of the space key and of every public channel key | < 2 s, for 50 public channels and 200 members, to measure on a phone | -- | Sync | the `crypto` page of `features/ambre-spec-murmure-phone-measures.md` -- one wrap per remaining member for each key, so 10 149 wraps at that size. The channel keys share one wrapper, so each member costs two exchanges in all (`MURMURE-671`). A 95th percentile of 63 ms on a desktop in headless Chrome, 2026-11-17, against 1.52 s with one exchange per wrap. A phone measure past the target brings back one key for every public channel (`features/ambre-spec-murmure-spaces.md`) |
| Murmure segment, Loro import of its snapshot, 5000 messages | < 10 ms | -- | Logic | criterion `ambre-murmure` `segment_snapshot` -- 3.0 ms on a desktop in native code |
| Murmure segment, Loro replay of one delta past its snapshot | < 250 us | -- | Logic | criterion `ambre-murmure` `segment_replay_one_by_one` -- about 35 us on a desktop in native code: 220 ms for the 6250 deltas of a segment at its close |
| Murmure pins, the list of a channel whose segment holds 5000 messages and 49 pins (`MURMURE-339`) | < 1 ms | -- | Logic | criterion `ambre-murmure` `segment_pins` -- 0.14 ms on a desktop in native code, whatever the size of the segment. A read of every message took 16.6 ms. The target is a native figure, and no wasm run exists. The first list after an open is not under it: it walks the segment once. A new pin walks it too, about 2 ms with its unpin |
| Trame formula DAG recompute (10k cells) | < 50 ms | -- | Logic | custom benchmark -- **none exists** |
| Scroll viewport response (P1, end-to-end) | < 15 ms | -- | Logic -> UI | benchmark e2e |
| Trame CSV import (10k lines) | < 200 ms | -- | the converter thread, then Logic | criterion -- **none exists** |
| Trame CSV export (10k lines) | < 100 ms | -- | Logic, then the converter thread | criterion -- **none exists** |
| Trame xlsx import (1k cells / 10k cells) | < 500 ms / < 3 s | -- | the converter thread, then Logic | criterion -- **none exists**. The import lands one slice of 256 cells per pass (`TRAME-IO-013`): 3 to 6 ms a slice on 10 250 cells, 2026-11-10, host release build in a cloud container. The codec alone reads 100k cells in about 100 ms: 2026-11-09, `cargo test --release -p ambre-xlsx --test large_sheet -- --nocapture`, host build in a cloud container, three runs |
| Trame xlsx export (10k cells) | < 1 s | -- | Logic, then the converter thread | criterion -- **none exists**, and no gesture reaches the codec. The codec alone writes 100k cells in 107 to 124 ms: 2026-11-09, the same command, the same three runs |
| Trame cell write to viewport (P2) | < 5 ms | -- | Logic | recompiles the bytecode and updates the DAG -- **none exists** for the write itself. The CI `instructions` job holds the whole undo and the whole redo of one cell write on the sheet of 10k formulas to this row, through `cell_write_undo` and `cell_write_redo` in `crates/ambre-trame/benches/instructions.rs`, counted in the functions named after them, against a ceiling of 4 000 000 each. Measured by callgrind on 2026-11-08, native release build in a cloud container: through the Loro undo manager, 247 030 884 for a first undo, 299 192 706 for a second and 199 521 206 for a redo, 99.9 % of each in its checkout. With the edit recording its own inverse (`TRAME-288`): 231 789 and 227 997 under `just instructions` On 2026-11-10, read by `python3 scripts/instructions.py` under the `fixed-hash-key` feature and a pinned peer, native release build in a cloud container, the same count in each of three runs: the undo of one cell write 173 915 and its redo 173 403. |
| Trame batch of 50 cells (P4) | < 1 ms | -- | Logic | **none exists** |
| Trame `SheetIndex` rebuild, 10k rows | < 10 ms | -- | Logic | at load time -- **none exists** |
| Trame structural edit on the Logic thread, 10k formula cells: the re-anchor walk and the engine step of one row or column insert, delete or move | < 10 ms | -- | Logic | the 15 ms of a content update, the Scroll viewport response row above, less the < 5 ms frame total of section 2. A recompute the user asks for is the Trame formula DAG recompute row, not this one. The CI `instructions` job holds it through `structural_edit` in `crates/ambre-trame/benches/instructions.rs`: a delete of the middle row, counted in `reanchor_formulas` and `carry_engine`, against a ceiling of 8 000 000. Measured by callgrind, native release build in an Intel Xeon 2.30 GHz cloud container. On 2026-11-05, before the carried engine: the walk 249 845 678 instructions; the reseed 11 003 622 904, of which the whole-graph cycle check 8 499 150 000, the compile and graph build about 1 841 000 000, the recompute 168 075 977; the whole delete 11 452 904 754. On 2026-11-06, after it: the walk and the engine step 4 408 783 under `just instructions`, about 5.5 ms on the target phone at the rate `scripts/instructions.py` assumes; the whole delete 162 433 725. The purge and the commit fall outside the count. The whole delete is the row below. On 2026-11-07: 87 204 under `just instructions`. The delete now derives the layout after it as it removes the line, outside the walk, and the engine step borrows that layout instead of copying it On 2026-11-10, read by `python3 scripts/instructions.py` under the `fixed-hash-key` feature and a pinned peer, native release build in a cloud container, the same count in each of three runs: 56 537. The same job holds one slice of the sweep of 500 hidden rows to this row through `many_line_sweep_slice`, counted in the whole `ambre_budget_trame_sweep_slice` function, against a ceiling of 8 000 000 (`TRAME-307`). On 2026-11-12, read the same way: 5 065 283 for a slice of 32 rows, and 88 691 941 for the 17 slices of the whole sweep. |
| Trame whole line delete on the Logic thread, 10k formula cells: one `DeleteSelectedRows` command from its start to its outcome, the commit and every cache included | < 10 ms | -- | Logic | the 15 ms of a content update, the Scroll viewport response row above, less the < 5 ms frame total of section 2, as for the structural edit row above, which is its walk and its engine step alone. The CI `instructions` job holds it through `line_delete` in `crates/ambre-trame/benches/instructions.rs`, counted in the whole `ambre_budget_trame_structural_edit` function, against a ceiling of 8 000 000. It holds the whole undo and the whole redo of that delete to the same budget each, through `line_delete_undo` and `line_delete_redo`, counted in the whole `ambre_budget_trame_line_delete_undo` and `ambre_budget_trame_line_delete_redo` functions. Those of a row insert in the middle of the sheet hold the same budget, through `line_insert_undo` and `line_insert_redo`. Each operation counts its step in a function of its own, named after it. Measured by callgrind, native release build in an Intel Xeon 2.30 GHz cloud container. On 2026-11-06: 162 433 725 instructions, about 203 ms on the target phone at the rate `scripts/instructions.py` assumes, of which the purge, a walk of the whole cell map, about 116 000 000. On 2026-11-07, with the purge read from an index by line, the slots read from the position cache and the layout lent to the engine: 4 858 050 under `just instructions`, about 6.1 ms. The tail of the undo 2 395 320 and of the redo 2 401 417, about 3.0 ms each. The step of the Loro undo manager fell outside the tail: about 336 000 000 for the undo and 288 000 000 for the redo, measured the same day. It rebuilt the state of the whole cell map at a version. Later on 2026-11-07, with the delete recording its own inverse (`TRAME-286`), the whole undo and the whole redo each, under `just instructions`: 6 045 659 and 5 354 932, about 7.6 ms and 6.7 ms. The whole delete reads 4 906 798 the same day. On 2026-11-08, an undo of a row insert went through the checkout of the Loro undo manager: 49 962 823 for the undo and 2 650 288 for the redo, under the same count. With the insert recording its own inverse: 5 158 926 and 5 552 100 under `just instructions`, about 6.4 ms and 6.9 ms. That path was withdrawn the same day: its redo put back a new list element, and the manager's redo of a later move revived the old one (`2-Trame/features/ambre-spec-trame-undo.md` section 6). The undo and the redo of the delete read 5 756 689 and 5 409 913 the same day. The delete of a block of rows is the row below. The undo and the redo of one line delete then read 6 187 243 and 2 517 595 under `just instructions`. Later on 2026-11-08, with every edit recording its own inverse into one history and no undo manager (`TRAME-288`): under `just instructions`, the undo and the redo of one line delete 3 721 120 and 3 351 188, those of a row insert 3 129 512 and 3 440 342. The whole delete reads 4 933 212. The tail of the undo is about 73 000 000 of it, the formula engine recompiling each restored formula and the change observers parsing each restored key. The delete itself cost 1 658 407 733 the same day, about 2.1 s On 2026-11-10, read by `python3 scripts/instructions.py` under the `fixed-hash-key` feature and a pinned peer, native release build in a cloud container, the same count in each of three runs: the delete 4 528 564, its undo 2 347 127 and its redo 2 355 539, the undo of a row insert 2 216 194 and its redo 2 209 545. The same job holds a line delete while 500 rows stay hidden to this row through `line_delete_after_block`, counted in the whole `ambre_budget_trame_line_delete_after_block` function, against a ceiling of 8 000 000 (`TRAME-308`). On 2026-11-12, read the same way: 4 509 806, where the line delete alone reads 4 572 224. |
| Trame delete of a block of five hundred rows on the Logic thread, 10k formula cells: one `DeleteSelectedRows` command, its whole undo and its whole redo, each | < 16 ms | -- | Logic | the frame at 60 FPS, the target set on 2026-11-08: a block delete is rarer than a keystroke, so it may take a frame where a content update takes 10 ms. `many_line_delete`, `many_line_delete_undo` and `many_line_delete_redo` in `crates/ambre-trame/benches/instructions.rs` count each in a function of its own. The CI `instructions` job holds each under the count reached plus 0.5 %, below the target since 2026-11-12: 9 160 000, 10 390 000 and 6 540 000 (`TRAME-296`, `TRAME-297`, `TRAME-298`, `TRAME-299`). A ceiling moves down only, except by a story that names the new figure and its cause. Measured by callgrind on 2026-11-08, native release build in a cloud container. At the start of the day: the delete 1 666 842 974 instructions, its undo 1 550 269 610 and its redo 1 454 367 305, about 2.1 s, 1.9 s and 1.8 s on the target phone at the rate `scripts/instructions.py` assumes. The delete walked the generation record and renumbered the layout once per line, and the undo read the row list once per element. With one history, one pass of the list and of the record for the whole block, and each key spelled by hand: 85 146 535, 101 044 252 and 73 363 855, about 106 ms, 126 ms and 92 ms. Of the undo, about 17 % hashes keys through SipHash, and the formula engine recompiles each of the 500 restored formulas. Later on 2026-11-08, the same base read 85 437 547, 101 414 089 and 74 238 101 under callgrind. With every Trame table on foldhash under a key drawn per process (`TRAME-292`): 58 398 348, 74 592 577 and 54 318 734. With the dirty closure walked without a `Dfs` per cell and the purge of the record by hash: 50 392 801, 70 865 335 and 50 280 585, about 63 ms, 89 ms and 63 ms. What stays is Loro: the list and map writes, the commit with its observers and the export are about half of each. The formula parser takes about 8 000 000 of the undo On 2026-11-09, under a random key, a run read 73 597 735 for the undo and 52 555 839 for the redo, each over its ceiling of then, with no change to the code. On 2026-11-10, read by `python3 scripts/instructions.py` under the `fixed-hash-key` feature and a pinned peer, native release build in a cloud container, the same count in each of three runs: 50 688 963, 70 227 650 and 51 738 504. On 2026-11-11, read the same way: 41 920 358, 55 227 907 and 42 612 313. The purge reaches each map once for the block, one subscription keeps both notes of Trame and parses each key once, and the engine walks the dirty closure once per batch. The Loro writes, the commit without its observers and the export are about 24 000 000, 28 000 000 and 26 000 000 of them, read from the same profiles: the row is out of reach of any pass on the Trame side (`TRAME-297`, `TRAME-299`). Later on 2026-11-11, read the same way: 41 921 379, 55 224 896 and 42 609 298 on the base. With the delete parking each removed formula and the undo reusing its bytecode (`TRAME-300`): 41 625 876, 47 150 108 and 42 379 032. The undo no longer parses or compiles the 500 restored formulas. Later on 2026-11-11, on `nightly-2026-11-11`, two runs read the same counts: 41 982 315, 47 912 075 and 42 844 674, up 0.86 %, 1.62 % and 1.10 %. The source is the same on both pins, so the move is the codegen of the new compiler. Each ceiling rose to the new count plus 0.5 %, rounded up to 10 000, by the story `The pinned nightly moved to nightly-2026-11-11`. On 2026-11-12, read by `python3 scripts/instructions.py` the same way, a block delete hides its lines under one register and writes no cell, and the undo reads the cells it brings back from the index by line (`TRAME-302`, `TRAME-299`): 9 113 943, 10 329 819 and 6 499 149, about 11.4 ms, 12.9 ms and 8.1 ms. Met. Each ceiling fell to the new count plus 0.5 %, rounded up to 10 000. The sweep that removes the hidden lines later runs off the gesture, one slice per pass of the Logic thread: the structural edit row holds a slice (`TRAME-307`). |
| Trame remote batch on the Logic thread, 10k formula cells: one `apply_remote_batch` of a peer's cell write and row delete, from the import to the events, every cache included | < 10 ms | -- | Logic | the 15 ms of a content update, the Scroll viewport response row above, less the < 5 ms frame total of section 2, as for the structural edit row above: a peer's change is a content update on this screen. The CI `instructions` job holds it through `remote_batch` in `crates/ambre-trame/benches/instructions.rs`, counted in the whole `ambre_budget_trame_remote_batch` function, against a ceiling of 8 000 000. Measured by callgrind on 2026-11-06, native release build in an Intel Xeon 2.10 GHz cloud container, command `valgrind --tool=callgrind --toggle-collect='*ambre_budget_trame_remote_batch*'` on the bench binary with the argument `remote_batch`. Before the carried apply: 1 218 213 117 instructions, about 1 523 ms on the target phone at the rate `scripts/instructions.py` assumes, of which the engine reseed 1 159 983 829. After it: 2 595 061, about 3.2 ms. Later the same day, with the walk of formulas that place on no cell and the ranged repaint: 2 652 475 under `just instructions`, about 3.3 ms. The layout derived from the list diffs replaced a read of the 10k-row list, which alone cost about 41 600 000 On 2026-11-10, under the fixed key and a pinned peer: 1 746 629, 1 745 580 and 1 745 500 in three runs. The import of the snapshot fills a block cache of Loro, `quick_cache` under a random `ahash` key, and the heap it leaves moves the count by about 0.1 %. The ceiling is the budget. |
| Trame pass of a conditional format over its range, 20k cells: a scale of three colours, the dearest kind, whose first screen after a write reads every number (`TRAME-434`) | < 5 ms | -- | Logic | the 15 ms of a content update, the Scroll viewport response row above, less the 5 ms of the cell write row and the < 5 ms frame total of section 2. The CI `instructions` job holds it through `scale_pass` in `crates/ambre-trame/benches/instructions.rs`, against a ceiling of 4 000 000. Measured by callgrind on 2026-12-29, native release build in a cloud container: 3 896 062. `scale_pass_by_formula` counts the same pass after a write outside the range that a formula of the range reads: 3 896 659. The figures of 2026-12-27 left out the read of the cells, which callgrind stopped counting in a closure of the pass. Counted whole, that pass took 5 613 789. The cost grows with the numbers of the range, and with each such rule |
| Trame paste of ten thousand rows on an empty sheet: a number and a formula per row, from the command to its delta (`TRAME-442`) | < 3 s | -- | Logic | a rare gesture, so its cost may show, and no longer than a file takes to open. A document takes no other edit meanwhile. The CI `instructions` job holds it through `long_paste` in `crates/ambre-trame/benches/instructions.rs`, under the count reached plus 0.5 %: 2 085 000 000. Measured by callgrind on 2026-12-29, native release build in a cloud container: 2 074 762 135, about 2.6 s of a phone at the rate of `scripts/instructions.py`, and 0.34 to 0.49 s of wall clock there. Before that day the same paste took 21.8 to 24.6 s of wall clock. It read the whole record of the lines at each new row, and copied the layout of the sheet at each cell |
| Chart values, one read of a range and its reduction, 10 000 points (`1-Foundations/ambre-spec-charts.md`) | < 2 ms | -- | Logic | half of the pass that answers a keystroke, the row below: a cell typed in the range waits behind the read -- **no benchmark exists**. The reduction alone takes 1.0 to 1.1 ms on 10 000 values, as one line or as three, and 2.4 to 3.9 ms on 30 000: 2026-12-26, wasm at the shipped `opt-level = "z"`, Node on a busy cloud container, median of 60. The read of a sheet is not in it |
| Chart paint, one chart of three series, 400 by 270 pixels | < 1 ms | -- | UI | a sheet shows several charts in one frame of 16 ms, beside its cells -- **no benchmark exists**. The calls to the surface take 0.12 ms at most, for a dense scatter, by the same run. The layout, done once per change and not per frame, takes 0.1 to 2.5 ms. The tessellation of the screen surface is in neither |
| Trame `range_index` scan, 1k range formulas | < 1 ms | -- | Logic | linear scan at the MVP, an interval tree later -- **none exists** |
| Toile visible-set query, 50 000 elements | < 1 ms | -- | Logic | must fit inside a frame with margin for tessellation -- **none exists** |
| Toile index update, one element | < 50 us | -- | Logic | a drag mutates one element per input event -- criterion `ambre-toile` `index_update_one_of_50000`: 1.3 us on a desktop in native code (`TOILE-091`) |
| Toile remote change, delta < 32 KB | < 2 ms | -- | Logic | keeps the client share of the < 300 ms inter-user budget -- criterion `ambre-toile` `remote_change_5000`: one move costs 0.8 ms on a desktop in native code, against 48 ms before the scaffolding was shared (`TOILE-265`) |
| Toile transform command (move, restyle) | < 1 ms | -- | Logic | one register write, one index update, one derivation -- **none exists** for the command itself. Its whole undo and its whole redo, on a board of 2 000 stickies, are `move_undo` and `move_redo` in `crates/ambre-toile/benches/instructions.rs`, each counted in a function named after it. Measured by callgrind on 2026-11-08, native release build in a cloud container: 59 930 493 and 59 594 465 instructions, about 75 ms on the target phone, 98 % of it the whole reseed of the caches. On 2026-11-09, once an undo refreshes only what it wrote (`3-Toile/features/ambre-spec-toile-undo.md`, `TOILE-292`): 769 315 and 768 985, the median of three runs of `valgrind --tool=callgrind --toggle-collect` on the bench binary. Met: the CI `instructions` job holds both at 800 000 (`TOILE-291`). The derivation of the viewport is 86 % of it, and SipHash over the paint order is 61 %: the margin is thin On 2026-11-10, with every table of Toile and of the history on `ambre_core::hash`, read by `python3 scripts/instructions.py` under the `fixed-hash-key` feature and a pinned peer, native release build in a cloud container, the same count in each of three runs: 419 225 and 415 173. Under a random SipHash key the day before, three runs read 770 226, 770 849 and 769 734 for the undo. |
| Toile body commit, a 4 KB body merged from its base | < 1 ms | -- | Logic | two character diffs capped at 256 edit steps, then the merge's edits written into the body, per close (`TOILE-UI-381`). The UI echo runs the same two diffs inside its frame (`TOILE-UI-382`) -- `callgrind` `ambre-toile` `body_commit`: about 690 000 instructions against a ceiling of 800 000 (`TOILE-UI-383`). Both diffs run to their cap cost about 6 million, 7 ms on the phone: the bound is held at 6.5 million, and it is not the budget On 2026-11-10, read by `python3 scripts/instructions.py` under the `fixed-hash-key` feature and a pinned peer, native release build in a cloud container, the same count in each of three runs: 714 603, and 5 844 281 with both diffs at their cap. |
| Toile slide transition, 500 elements per frame | < 4 ms | -- | Logic | leaves room to paint inside the frame during a transition -- **none exists** |
| Toile layout solve, 200 children | < 1 ms | -- | Logic | runs at derivation on every child edit -- **none exists**, and nothing calls the solver (`TOILE-FEAT-029`) |
| Toile reaction count | < 0.1 ms typical | -- | Logic | one scan of the reactions map on read, never stored -- **none exists** |
| Toile boolean combination, two typical paths | < 5 ms | -- | Logic | user-initiated and one-shot, off the render frame -- **none exists** |
| Toile SVG import, 5 000 nodes | < 500 ms | -- | the converter thread, then Logic | one-shot user action, off the render thread, applied in slices between the thread's messages (`TOILE-IO-028`) -- `crates/ambre-toile/benches/import.rs` measures the whole import and one slice, desktop only: about 280 ms whole and 1.7 ms a slice. The slice is what a camera move waits behind; an edit waits for the whole |
| Toile PPTX export, 50 slides | < 500 ms | -- | Logic, then the converter thread | the board walk on Logic, then the writer on the converter thread (`ARCH-129`). The writer alone took 18 ms for 50 slides of 26 items and one 256 px picture, on 2026-11-09, on the x86_64 host of the session, release build, through a timing test kept out of the tree -- **none exists** in CI (`3-Toile/features/ambre-spec-toile-pptx-export.md`) |
| Toile PDF export, 50 slides | < 3 s | -- | Logic, then the converter thread | acceptable for an explicit export, off the render frame. The pages are recorded one per pass of the Logic thread, so an edit waits behind one page, the row below, never behind the export (`3-Toile/features/ambre-spec-toile-pdf-export.md`, `TOILE-IO-099`) -- criterion `ambre-toile` `pdf_export_50_slides`, a deck of a title, a sticky and four shapes per slide, no picture, on the shipped faces. On 2026-11-14, native release build on the x86_64 host of a cloud session: 10.7 ms whole, of which 0.93 ms is the pass of the request that derives every page, 0.12 ms the first page, and 7.8 ms the PDF module writing the file in the pass of the last page. Since `ARCH-124` that write runs on the converter thread, so no pass of the Logic thread holds it. No CI job runs it. On 2026-11-15, `callgrind` on `deck_request` of `crates/ambre-toile/benches/instructions.rs`, native release build in a cloud container: 9 248 839 instructions for the whole pass of the request, which then derived every page. The derivation of the 50 pages took 7 880 736 of them, and the first page 1 367 560. Each pass now derives its own page alone, the row below |
| Toile PDF export, one slice: the recording of one slide | < 4 ms | -- | Logic | the Logic pass that answers a keystroke row: an edit of the board waits behind one page (`TOILE-IO-099`). The CI `instructions` job holds `deck_page` of `crates/ambre-toile/benches/instructions.rs` under 3 200 000: each page of the deck of the row above, counted apart, the dearest held. It holds `deck_request` under the same ceiling: the whole pass of the request. That pass reads the slides, the pictures and the version of the board, then frames, derives and records the first page. On 2026-11-14, `scripts/instructions.py` on `deck_page`, native release build in a cloud container: 1 384 090, the first page, which shapes its runs cold. On 2026-11-17, the same script, with each page derived in its own pass: 1 472 684 for `deck_page` and 2 971 844 for `deck_request`. The same day, after the request stopped reading each element: 1 516 899 for `deck_request`, and 1 714 580 for a deck of 200 slides, `deck_request_large`. On 2026-12-15, the same script, once a note body shrinks to fit its card (`TOILE-UI-448`): 2 525 990 for `deck_page`, 2 566 200 for `deck_request` and 2 761 377 for `deck_request_large`, which the job holds under 2 780 000. The fit shapes the body of the note twice on the first page. The step after an edit copies the board at the version of the request: 58 430 104 for `deck_freeze`, the same day, through `callgrind` on its function, and no ceiling holds it (`3-Toile/features/ambre-spec-toile-pdf-export.md section 6`). The pass of the last page is dearer, the row above |
| Coverage levels across a 30-degree vector edge | >= 8 of 256 | -- | UI | the antialiasing quality figure, measured rather than eyeballed: rendered headless, the alpha histogram along the edge is the mechanism, and a pipeline with no coverage term yields exactly 2 (`CANVAS-061`, `ambre-spec-drawing-surface.md`) -- **none exists** |
| Antialiasing band width, at any zoom | 1.0 physical px +/- 0.25 | -- | UI | measured at both ends of the zoom range on one shape; a band tessellated in model units and not divided by the transform scale fails it as the board zooms in (`CANVAS-063`) -- **none exists** |
| Toile first paint of a picture | < 15 ms | -- | UI | the display-latency budget: the placeholder paints and the network never blocks it -- **none exists** |
| Toile media cache hit on a revisit | 0 refetch | -- | Logic | the cache of the board answers a full-resolution picture it holds with its pixels and no download (`TOILE-IO-212`), `ambre_toile::logic::state::sharp::tests::a_full_picture_asked_again_is_answered_from_the_cache`. Past eight pictures the least recently asked one leaves, and a later ask downloads it again |
| Prose local text insert, transaction plus exported delta | < 2 ms | -- | Logic | **none exists** for the insert itself. Its whole undo and its whole redo, one key on a document of 300 paragraphs of 500 characters, are `key_undo` and `key_redo` in `crates/ambre-prose/benches/instructions.rs`, each counted in a function named after it, against a ceiling of 1 600 000. Measured by callgrind on 2026-11-08, native release build in a cloud container, through the one history: 4 015 618 and 3 991 777 instructions while the replay walked every root block, 95 % of it. With that walk skipped for a replay of text alone: 204 638 and 216 502, about 0.26 ms. Under `just instructions` on 2026-11-09: 196 090 and 209 364 (`4-Prose/features/ambre-spec-prose-undo.md`, `PROSE-135`) On 2026-11-10, read by `python3 scripts/instructions.py` under the `fixed-hash-key` feature and a pinned peer, native release build in a cloud container, the same count in each of three runs: the undo of a key 197 324 and its redo 209 410. |
| Prose pagination, full recompute of 100 pages | < 20 ms | -- | Logic | placement over already shaped runs, which is why the shaping rows below are charged apart (`features/ambre-spec-prose-pagination.md`) -- **none exists**, and no code either |
| Prose pagination, full recompute of 300 pages | < 60 ms | -- | Logic | a novel, the document Prose must hold, not an extreme of it. The 100-page row times three, held apart so that a cost that grows faster than the page count shows -- **none exists** |
| Prose pagination, partial reflow of 10 pages or fewer | < 3 ms | -- | Logic | the early exit converges inside the frame; an edit whose reflow does not converge is charged to the row above -- **none exists**, and no code either |
| Prose paragraph style picked, 100 pages: one `SetSelectionStyle` that changes the spacing of the middle paragraph, and the layout after it | < 5 ms | -- | Logic | the pick moves every page after the paragraph, so the reflow cannot stop early: placement over runs already shaped, and one walk of the root blocks. `style_pick` in `crates/ambre-prose/benches/instructions.rs`, against a ceiling of 4 000 000. Measured by callgrind on 2026-12-17: 3 382 143 instructions, down from 11 151 036 once a write of a style skips the repair walk and a document with no note skips the walk of its calls. A change of a stored style lays the document out whole, and the full recompute rows above hold it (`PROSE-FEAT-367`) |
| Prose change of case: one `SetSelectionCase` that gives a capital to each word of ten paragraphs of 500 characters | < 100 ms | -- | Logic | one press of the author, which no key waits on. It writes one letter per word, the most writes a case makes. `letter_case` in `crates/ambre-prose/benches/instructions.rs`, against a ceiling of 80 000 000. Measured by callgrind on 2026-12-29: 72 632 844 instructions. The cost follows the count of words, so a longer selection takes longer. On 2026-12-28, x86_64 cloud container of 4 vCPU, native release build without link-time optimization, one run each: 51 000 characters took 0.14 s in 100 paragraphs, and 0.8 s in one. A write of the letters that keep their case would cost less, and would move what a peer types between them (`PROSE-FEAT-530`) |
| Prose cold shape, 10 dirty blocks | < 5 ms | -- | Logic | a glyph-level pass, an order of magnitude over placement -- **none exists**, and no code either |
| Prose runs shaped again on a jump, a window of twelve pages | < 20 ms | -- | Logic | a jump to a page far from the pages held shapes the runs of the whole window again before its layout is handed over (`PROSE-137`). A scroll shapes the four pages it asks ahead of the ones it builds. Measured on 2026-11-10 by the probe of the `Prose shaped runs` row, on the x86_64 host of the session: 72 blocks in 14.6 ms in the middle of 300 pages, 70 in 13.6 ms at the end -- **none exists** in CI |
| Prose cold shape at document open, about 300 blocks | < 150 ms | -- | Logic | one-shot, off the interactive path -- **none exists**, and no code either |
| Prose page-layout handoff, 100 pages | < 1 ms | -- | Logic -> UI | a typed value by move on an `ambre_bus::conduit` queue, no serialization -- **none exists**, and no code either |
| Prose `export_snapshot()`, 100 pages | < 10 ms | -- | Logic | **none exists**, and no code either |
| Prose table-of-contents build, 50 headings | < 1 ms | -- | Logic | **none exists**, and no code either |
| Prose list ordinals, 100 items | < 500 us | -- | Logic | derived at read time, never stored (`PROSE-FEAT-002`) -- **none exists**, and no code either |
| Prose heading numbers, 50 headings | < 500 us | -- | Logic | **none exists**, and no code either |
| Prose headings list, 300 pages, 100 headings | < 6 ms | -- | Logic | read at the pause that recounts the words, never on the path of a keystroke (`PROSE-FEAT-484`). It runs on the Logic thread, 500 ms after the last edit, so no key of the author waits on it. The word count of the same pause may take three times its own row, which is per 100 pages. The CI `instructions` job holds `headings_list` of `crates/ambre-prose/benches/instructions.rs`, 900 blocks, under 4 800 000. On 2026-12-25, native build in a cloud container: 3 974 368, most of it the numbering walk |
| Prose track-changes command intercept | < 100 us | -- | Logic | on the path of every mutation while suggesting is on -- **none exists**, and no code either |
| Prose accept all, 100 suggestions | < 5 ms | -- | Logic | **none exists**, and no code either |
| Prose find, 100 pages, 10-character query | < 20 ms | -- | Logic | **none exists**, and no code either |
| Prose replace all, 50 occurrences | < 30 ms | -- | Logic | **none exists**, and no code either |
| Prose word count, 100 pages | < 5 ms | -- | Logic | debounced off the keystroke path -- **none exists**, and no code either |
| Prose spell check, 200 words, its lookups | < 10 ms | -- | Converter | the converter thread, never the Logic thread (`PROSE-FEAT-041`). On 2026-11-16, a scratch binary over `spellbook` 0.4.2, host release build in a cloud container, read 6 000 lookups in 0.6 ms in English and 30 ms in French: about 0.02 ms and 1 ms for 200 words. No bench of the workspace holds it, and no phone was measured |
| Prose spell check, the first load of one dictionary | < 300 ms | -- | Converter | the module parses its dictionary on its first request and keeps it. The same binary read 11 ms for English and 33 ms for French on the host, and 2.3 MB and 5.7 MB of resident memory, under the 64 MiB reset of a converter instance (`ARCH-099`) |
| Prose spelling suggestions, one word | < 1 s | -- | Converter | one job per press on an underlined word, never one per error (`features/ambre-spec-prose-spell-check.md section 4`). The same binary read 6 ms to 13 ms for an English word and 40 ms to 250 ms for a French one |
| Prose spell check, the Logic thread's half: the cut of the stale blocks into words | < 4 ms | -- | Logic | the words of one check are capped at 4 096, so a pasted book is cut in several passes -- **none exists**: no bench counts it |
| Prose DOCX import / export, 100 pages | < 500 ms / < 300 ms | -- | Logic, then the converter thread | sequential ZIP and XML work, one-shot and off the render frame. `crates/ambre-docx/benches/codec.rs` measures the codec alone, desktop only: on 2026-11-09, `cargo bench -p ambre-docx --bench codec` in a cloud container (Xeon at 2.1 GHz, host release build) reads 100 pages of 500 words, each with a table, a comment and a tracked change, in 7.9 ms and writes them in 4.5 ms. A novel of 300 pages reads in 3.7 ms, and a real 12 MB Word body in 270 to 550 ms. The module boundary and the mapping into the document are built and not measured, and **no mobile figure exists** |
| Prose DOCX import / export, 300 pages | < 1.5 s / < 1 s | -- | Logic, then the converter thread | a novel, the whole conversion. The Logic thread holds it a slice at a time, as the row below states (`PROSE-IO-048`). The converter thread holds the module call whole, so a key typed in another document never waits behind it (`ARCH-122`) -- **none exists** |
| Prose import or export, one slice: the write of 12 operations into the document, or the walk of 48 top-level blocks | < 4 ms | -- | Logic | the Logic pass that answers a keystroke row: a key typed in another document waits behind one slice (`PROSE-IO-099`). The CI `instructions` job holds `import_slice` and `export_slice` of `crates/ambre-prose/benches/instructions.rs` under 3 200 000 each, a slice past the middle of a file of 2 000 paragraphs. On 2026-11-12, native build in a cloud container: 2 169 924 and 2 195 180. On 2026-11-13, once an import wrote its list once and no longer rehearsed it, same build: 2 158 076 and 2 202 852. The module call stays whole, a few percent of the conversion: on 2026-11-12, host release build, a Markdown file of 11 MB read in 84 ms and wrote into the document in 3.8 s, and its walk took 1.3 s and its module write 92 ms. Through the Logic passes, by a probe kept out of the tree, 6 000 operations landed in 0.69 s over 1 000 passes, p95 0.56 ms a pass, against 0.7 s whole. The slowest pass, 191 ms, holds the module read or the layout at the end. One exception, accepted on 2026-12-31: the last slice of an import also packs the document, once, in about 113 ms for the largest file (`Prose document, held after an import` row of section 6) |
| Prose Markdown export, 100 pages | < 50 ms | -- | Logic | no layout required -- **none exists**, and no code either |
| Prose PDF export, 100 pages, without / with images | < 2 s / < 5 s | -- | Logic, then the converter thread | the walk draws each page over one pass or more (row below), shaping again the runs the paginator dropped, and the PDF module writes the file whole on the converter thread (`ARCH-124`). The second figure adds the pictures, each drawn as its stored file (`features/ambre-spec-prose-images.md section 3`) -- **none exists** |
| Prose PDF export, one slice: the shaping of runs for one page, or the drawing of one page | < 4 ms | -- | Logic | the Logic pass that answers a keystroke row: a key typed in another document waits behind one slice (`PROSE-IO-103`). A slice shapes again at most 500 characters of the runs the paginator dropped, or one longer block alone, and the slice after the last one draws the page. The CI `instructions` job holds `print_slice` of `crates/ambre-prose/benches/instructions.rs` under 3 200 000: each slice of page 1, near the view, and of a page past the middle of a file of 2 000 paragraphs, far from it, counted apart, the dearest held. On 2026-11-12, one slice a page, `scripts/instructions.py` on that operation: 11 724 885 far and 3 497 920 near, both above the ceiling. On 2026-11-13, native build in a cloud container, the same script: 2 511 589, the drawing of a page. Each slice apart, through `valgrind --dump-before` on the same functions: 2 490 403 for the near page, 2 501 557 for the drawing of the far page, and 847 376 to 919 288 for each of its ten shaping slices. A block longer than about 1 200 characters exceeds the row alone: a paragraph shapes whole. With the pictures drawn (`features/ambre-spec-prose-images.md section 3`), the same day and script: 2 498 757 for `print_slice`, and 2 728 514 for `print_slice_picture`, the same slices with pictures on the first pages, each drawn as its stored file and decoded nowhere. On 2026-11-14, the same container and script, once a page walks the items of each line once and the recorder sizes its lists: 2 181 903 for `print_slice`, 2 374 083 for `print_slice_picture`, and 2 831 143 for `print_slice_dense`, a page of short paragraphs that change style every few words and a picture after every third block. Before that change the dense page read 4 621 542: Parley walks a line from its start to reach each of its items. CI holds all three, `print_slice` under the row and the two others under their count plus 0.5 % |
| Prose picture decode, one picture: the Logic thread's half, the header check and the decode handed on | < 4 ms | -- | Logic | a slice of the Logic thread, as the export slice row above: a key typed in another document waits behind it (`features/ambre-spec-prose-images.md section 3`). On 2026-11-13, before the converter thread, x86_64 cloud container of 4 vCPU, Intel Xeon, native release build, by a timing test kept out of the tree, best of three, `ambre_prose::logic::document::picture::decode` whole on the Logic thread: a JPEG of 8000 by 6000 pixels and 4.7 MB, 642 ms; a photograph of 4032 by 3024 pixels and 0.9 MB, 235 ms. About 4.5 s and 1.6 s on the target phone at the rate `scripts/instructions.py` assumes. Later on 2026-11-13, a JPEG decodes on the converter thread (`PROSE-FEAT-330`, `ARCH-097`). The CI `instructions` job holds `picture_arrive` of `crates/ambre-prose/benches/instructions.rs` under 3 200 000: a photograph of 4032 by 3024 pixels arrives, and the count covers the whole media answer on the Logic thread. Read by `scripts/instructions.py` on that operation alone: 2 981. Met for a JPEG. The decode itself moved to the converter thread, and takes as long there: the same container, the images engine through `ambre_convert::Converter` at the cache edge and upright, by a timing test kept out of the tree, best of three, 235 ms for 4032 by 3024 and 646 ms for 8000 by 6000. On 2026-11-15, a PNG and a GIF decode on the converter thread too (`PROSE-FEAT-332`, `ARCH-116`), and the job holds `picture_arrive_png` and `picture_arrive_gif` under the same 3 200 000: the photograph as a PNG, and a GIF of ten frames of 640 by 480. Read by `scripts/instructions.py` on those operations alone, the same container: 3 242 for the JPEG, 2 847 for the PNG, 2 665 for the GIF. Met for every format. The decode itself, on the same container, by `crates/ambre-convert/benches/decode.rs` (`cargo bench -p ambre-convert --features images --bench decode`), native release build, the median of ten samples: the JPEG photograph at the cache edge, upright, 284 ms; the same photograph as a PNG, 443 ms; the GIF at the preview size, every frame, 101 ms; the photograph as a lossless WebP, whole, 186 ms |
| Prose HTML clipboard import, 500 KB | < 100 ms | -- | the converter thread, then Logic | on the paste path, so it is the one interop leg a user waits on. The markup module reads the HTML on the converter thread, so a key typed in another document never waits behind the read (`ARCH-130`). The write of the items into the document stays whole on the Logic thread -- `crates/ambre-prose/benches/html_paste.rs` measures the whole paste, desktop only; Google Docs, Word and the deepest nesting hold it, **a dense web page does not** |
| Prose plaintext `.ambre` export, 100 pages | < 10 ms | -- | Logic | **none exists**, and no code either |
| Prose document to intermediate form, 100 pages | < 50 ms | -- | Logic | one tree walk, shared by all four export formats -- **none exists**, and no code either |
| Prose scroll of one page | < 16 ms | -- | UI | culling plus the rebuild of the pages revealed (`features/ambre-spec-prose-viewport.md`) -- **none exists**, and no code either |
| Prose slash menu opened | < 8 ms | -- | UI | **none exists**, and no code either |
| Prose contextual toolbar shown | < 4 ms | -- | UI | **none exists**, and no code either |
| Keystroke to a local draft echo | < 2 ms | -- | UI | the editor echoes locally with no round trip: Trame's inline cell editor, Prose's draft buffer -- the `ambre:echo` probe on the page's timeline, read by `scripts/keystroke_probes.mjs` over single keys, a burst and a 10 KB paste; `?probes` prints its median and 95th percentile. Read by hand on a desktop only, and never on the slow devices the target names; Trame's editor is not measured |
| Keystroke to CRDT confirmation | 2 frames | -- | UI <-> Logic | counted in animation frames, not milliseconds: the first frame after the key paints the echo, and the answer is applied by the next one. The relay reads answers once a frame, so a time would measure the refresh rate, and reading sooner would move no pixel. The `ambre:confirm-frames` mark on the page's timeline, read by `scripts/keystroke_probes.mjs` over single keys, a burst and a 10 KB paste; `?probes` prints its median and 95th percentile. Read by hand on a desktop only, and never on the slow devices the target names |
| Logic pass that answers a keystroke | < 4 ms | -- | Logic | from the pass taking the command to its answer leaving, the part of the confirmation the Logic thread holds: under a frame, with room for the relay. The `ambre:logic-pass` measure on the worker's timeline, read from a Chrome trace by `scripts/keystroke_probes.mjs` over single keys. Read by hand on a desktop only, and never on the slow devices the target names. The desktop bench `crates/ambre-prose/benches/keystroke.rs` runs the same pass on the host. On 2026-12-23, native release build in a cloud container, median: 2.0 ms in 40 paragraphs of 2 000 characters. Beside a footnote call, in 300 paragraphs that hold 100 notes: 4.0 ms, at the limit, and 5.0 ms while each key walked the calls twice |
| Keydown to a moved caret, end to end | < 50 ms | < 100 ms | UI <-> Logic | from the input handler to the end of the first frame that shows it -- the `ambre:caret` probe on the page's timeline, read by `scripts/keystroke_probes.mjs` over single keys, a burst and a 10 KB paste; `?probes` prints its median and 95th percentile. Read by hand on a desktop only, and never on the slow devices the target names |
| Launcher search, one keystroke over 2 000 listed documents: the arrangement and the update of the list, to the end of the next frame (`CHROME-534`) | < 16 ms | -- | UI | the frame at 60 FPS: the list must keep up with typing. 2 000 is a member's list after a year of team work, an estimate set on 2026-12-08. The arrangement and the match of each kept name are counted by `callgrind`, the `home_search` operation of `crates/ambre-app/benches/instructions.rs`, under the row converted (`CHROME-579`). The update of the page is timed by `ambre_app::home::screen::tests::one_key_over_a_long_list_updates_it_before_the_next_frame`, which prints it, and read by hand on the phone (`CHROME-534`) |
| `ScrollViewport` send | < 1 ms | -- | UI | non-blocking -- **none exists** |
| Receive and render `TrameEvent::ViewportData` | < 5 ms | -- | UI | typed value by move, plus the vertex batch build -- **none exists** |
| Autocompletion, computation plus dropdown | < 2 ms | -- | UI | static lookup, no round trip -- **none exists** |
| Macro run started by a gesture (wall clock, network waits included) | -- | 30 s | Macro sandbox | the worker is terminated at the ceiling -- **none exists** |
| Macro run fired by an edit trigger (wall clock) | -- | 2 s | Macro sandbox | the worker is terminated at the ceiling -- **none exists** |
| Macro run fork, 10k-cell workbook | < 50 ms | -- | Logic | criterion -- **none exists** |
| Call audio bitrate, Opus, asked constant of each sender | 48 kbit/s | 64 kbit/s | Call worker | the ceiling is the bitrate whose 20 ms frame fills the 160 clear bytes of a chunk, and the target leaves a quarter of it free. `ambre_belt::murmure::tests::three_clients_decode_each_others_sealed_audio_through_the_sfu` counts no frame dropped for its size. On 2026-11-10, an instrumented run of that test read each 20 ms frame. Chrome 153 held 120 bytes on all 1 757. Firefox 160 ignores `cbr` and read 121 bytes at the median, 130 at P99 and 152 at most, over 1 749 frames of its fake microphone |
| Call chunk, one seal or one open in the transform | < 5 ms (P99) | -- | Call worker | **none exists**. The call worker seals and opens each chunk in its transform (`crates/ambre-call`), and no run measures one. `just call-proof-android` and `just call-proof-ios` measure it on a phone, its worker phase (`ambre-spec-call-proofs.md`). The Android phone is a Pixel 9a under Chrome, a phone of 2025. The README calibrates every target for a mid-range phone of 2024, so a figure read on it flatters that target. |
| Call worker load: three VP8 sizes and Opus sent, nine videos and the loudest audio received, about 1 500 chunks per second | < 25 % of one core | -- | Call worker | measured while the Sync worker seals a file -- **none exists**. No run measures the call worker with video. `just call-proof-android` and `just call-proof-ios` measure it on a phone, its worker phase (`ambre-spec-call-proofs.md`). The Android phone is a Pixel 9a under Chrome, a phone of 2025. The README calibrates every target for a mid-range phone of 2024, so a figure read on it flatters that target. |
| Call video sent, the three VP8 encodings of one camera | 320x180 at 150 kbit/s, 640x360 at 500 kbit/s, 1280x720 at 1 500 kbit/s | the same | UI | the sizes the encodings scale the camera to, and the bitrate each one is capped at (`CALL-096`). The bitrates are those of the synthetic participants of the SFU simulation, so its measures hold for a browser. A headless engine scales the camera down when its encoder lacks the CPU, and every size shrinks with it. `ambre_belt::murmure::tests::three_members_decode_each_others_video_at_the_size_the_sfu_chooses` reads the sizes and caps a sender asks, and the ratio of the sizes it encodes |
| Call screen sent, the one VP8 encoding of a share | 1920x1080 at most, 30 fps at most, 1 500 kbit/s | the same | UI | the capture asks for the size and the frame rate, and the encoding is capped at the frame rate and the bitrate (`CALL-115`). A browser that delivers a larger screen is scaled down to the size by the encoding, so no receiver refuses the picture (`CALL-178`). Text needs the full size. Under the hint `detail`, the browser spends spare bitrate on frame rate only once the text is sharp: a still document stays sharp, and a scroll or a demonstration reaches 30 fps. The bitrate cap, not the frame rate, sets the egress of the SFU, 49 times 1 500 kbit/s at worst, so the network budget does not move. The cost is encoder time on the sharer while the screen moves. No run measures that time, nor the decode of a screen on a phone |
| Call sender key switch, from a leave or a removal to the fresh key in use | 5 s | 12 s | Sync -> Call worker | the delay lets late wraps arrive, and a member who left opens chunks until it ends (`CALL-027`). The key model switches at the target, in simulated time: `ambre_sync::call::tests::a_leave_switches_each_remaining_sender_within_the_delay`. The handoff reaches the call worker, and `ambre_belt::murmure::tests::three_clients_decode_each_others_sealed_audio_through_the_sfu` finds a removed member decoding nothing 9 s after her leave, a bound and not a measure of the switch |
| Call state in the relay store, its time to live after the last heartbeat of a seat | 60 s | 60 s | Relay | nothing of a call outlives its last socket by more, and a seat no socket beats for, or a lost call, lasts one time to live at most (`SRV-248`, `SRV-251`, `ZK-022`), held by `ambre_server::ws::handler::call::tests::a_seat_that_stops_its_heartbeat_leaves_the_roster_and_frees_its_place` and by `ambre_server::ws::handler::call::tests::nothing_of_a_call_outlives_its_time_to_live_without_a_heartbeat` at a time to live of 1 s. The target trades the room a seat holds after its relay stops against the load of the heartbeat |
| Call heartbeat of an open call socket | 20 s | 20 s | Relay | three heartbeats per time to live, so one late beat loses no seat (`SRV-248`), held by `ambre_server::ws::handler::call::tests::a_call_whose_state_is_lost_ends` at a beat of 1 s and a time to live of 2 s |
| Call roster ask, the interval between two asks of one live call by a reader whose view shows its channel | 5 s | 5 s | Logic | the reader learns who joined or left within it, and a call whose last participant crashed shows ended one time to live and one interval after its last heartbeat at most (`MURMURE-592`, `MURMURE-595`). Each ask costs the relay one read of the state of the call. The interval is held by `ambre_logic::channels::tests::a_tick_asks_who_is_in_each_live_call_once_per_interval`. A channel never opened is asked about only while its cue or the relay names a live call (`MURMURE-691`), so a quiet channel costs nothing per tick. The listing of the channels names the calls that started before the watch: one read of a key per channel, in the read the listing makes. On 2026-11-25, by arithmetic over this design, 1,000 pages of 50 channels each, with 1 channel in 100 in a call, ask about 100 rosters per second. No run measures the load of the asks on the relay |
| Call ring, the time a call of a direct message rings with no answer, from the instant its call message was written | 30 s | 30 s | UI | the member has the time to reach the page, and the caller waits no longer than a telephone rings (`MURMURE-643`, `MURMURE-644`), held by `ambre_murmure::ui::call_ring::tests::a_ring_cue_of_a_direct_message_rings_a_free_page_until_its_timeout` and by `ambre_murmure::ui::call_ring::tests::a_decline_or_the_timeout_ends_the_ring_of_the_caller`. The page of the member reads the instant on its own clock, so a drift between two clocks moves its end. A hidden tab may fire its timer late. No run measures either |
| Call participants | 50 | 50 | -- | a cap: a join beyond it is refused with a notice (`CALL-021`), held by `ambre_server::ws::handler::call::tests::a_join_at_the_participant_cap_is_refused_with_a_notice`. The SFU refuses one too. A broadcast to hundreds is another product |
| Call videos forwarded to one receiver | 9: one at the top layer its estimate allows, eight at the lowest, over the phone width and under it | 9, 9 | SFU | a cap: the SFU forwards the videos a receiver chose, then the most recent speakers, up to the count its choice names (`CALL-041`, `MURMURE-704`). `ambre_sfu::sim::tests::a_receiver_gets_the_video_of_the_most_recent_speakers_alone` holds it. Each receiver holds 9 video slots and one screen slot (`CALL-045`), which carries one screen apart from the 9 (`CALL-104`). The desktop count and the phone count are two figures, equal today. A desktop count of 11 fills a grid of four by three; it waits on a measurement that holds the video stall row (the `Forward eleven videos to a desktop` Story (`ambre-roadmap.md`)) |
| Call audio forwarded to one receiver | 3: the most recent speakers | 3 | SFU | a cap: the SFU forwards the audio of the most recent speakers alone, over 3 audio slots (`CALL-047`), one audio track of each (`CALL-171`). `ambre_sfu::sim::tests::a_receiver_gets_the_audio_of_the_three_most_recent_speakers_alone` holds it |
| Call signalling sockets that wait for their admission | 256 in all, 8 per client address; 5 s for the admission, then 5 s for the offer | the same | SFU | caps: `WAITING_MAX`, `WAITING_PER_ADDRESS` and `ADMISSION_DEADLINE` in `ambre-sfu`. Each waiting socket holds one message of twice the cap of a session description at most, so the waiting sockets hold 32 MiB of the SFU at most. A page opens one socket per call, and a reload one more (`CALL-173`, `CALL-151`) |
| Call signalling messages of one seat | a burst of 32, then 8 per second | the same | SFU | a cap: `SIGNAL_BURST` and `SIGNAL_REFILL` in `ambre-sfu`. A join, a share and a later offer take a few; a page that resizes its grid sends a choice of videos per change. A seat past it loses its socket, so no seat holds the one media loop of every room (`CALL-174`) |
| Call signalling messages the SFU queues to one seat | 64 | the same | SFU | a cap: `SIGNAL_QUEUE` in `ambre-sfu`. The media loop never waits on a socket, and a seat whose queue is full loses its seat (`CALL-175`) |
| Call microphone gain set by hand, its highest value | 2 times the captured level | 2 | UI | a cap: past it a voice near the microphone clips in the encoder. The gain runs from silence, 0, and the automatic gain stays the default (`CALL-089`). `ambre_murmure::ui::call_volumes::tests::a_gain_past_its_cap_is_refused` holds the bounds |
| Call microphone meter, the interval between two readings of the level | 100 ms | 100 ms | UI | ten readings a second follow a voice. Each reads a window of 8 192 samples, about 170 ms at 48 kHz, longer than the interval, so no short sound falls between two readings. No run measures its load
| Call speaker, the outline of a participant who speaks: the interval between two readings of the level of each received audio slot, the level of speech, and the hold after the last speech | 100 ms, a level of 0.02, 600 ms | 100 ms, 0.02, 600 ms | UI | the interval follows a voice as the meter does. The level is about -34 dBov, the root mean square of the decrypted audio of the slot, above the noise the echo canceller and the noise filter leave. The hold keeps the outline through a pause between two words (`MURMURE-653`). `ambre_murmure::ui::call_videos::layout::tests::a_member_who_speaks_is_outlined_for_the_hold` holds the level and the hold. No run measures the level of a real voice through a browser |
| Call video paint, the UI-thread time of one frame that draws the received videos of a call on the canvas, nine at 30 fps | < 4 ms | -- | UI | the `ambre:video-paint` measure on the page's timeline, one per frame that draws a video, from the start of its paint to its present (`CALL-015`). `ambre_belt::murmure::tests::a_member_draws_the_video_of_another_on_its_canvas` prints its median, its 95th percentile and its maximum over one received video at the top size. On 2026-11-12, by `trunk build --release` then that test under `just test-browser` and `just test-browser-firefox`, on a cloud container of 4 vCPU, Intel Xeon 2.30 GHz, with no GPU: Chrome for Testing 157 over SwiftShader, median 47 ms to 52 ms and p95 66 ms; Firefox ESR 153 under Xvfb, median 0.7 ms and p95 3.0 ms to 3.6 ms. Chrome copies the picture in a call that waits for its software renderer, and Firefox queues the copy for its GPU process. **none exists** on a desktop with a GPU, or for nine videos. `Call client proofs on Android` Story (`ambre-roadmap.md` E5) holds the phone figure. `just call-proof-desktop` measures nine videos on a desktop with a GPU, and `just call-proof-android` on a phone (`ambre-spec-call-proofs.md`). |
| Call video stall, per 10 minutes of one received video: 50 participants at 150 ms of round trip and 2 % loss | < 1 s | -- | Browser | a stall is a gap between two pictures longer than three times the mean gap and longer than the mean plus 150 ms, as the WebRTC statistics count a freeze; a gap of 5 s or more is a pause. Measured on 2026-11-08 by `LOAD_SFU_CPUS=0,1 LOAD_SECONDS=600 taskset -c 2,3 cargo test -p ambre-sfu --release -- --ignored load_of_one_call`, on a cloud container of 4 vCPU, Intel Xeon 2.10 GHz, the SFU pinned to 2 of them and the 50 synthetic participants and their impairment relay to the other 2: 47.2 s per 10 minutes over 441 received videos and 600 s, the worst video 82.0 s. **It fails the target.** The synthetic receiver models the playout of a browser: a picture shows at its capture time plus the least transit plus the larger of one round trip and the 99th percentile of its lateness over 10 s. No browser ran in the load: the 2 vCPU beside the SFU held the participants at 1.36 vCPU. Later on 2026-11-08, with the probe of the next layer step and the 1 ms clock of the simulation, by the same command on the same machine: 11.2 s per 10 minutes, the worst video 20.4 s. **It still fails the target**. `just call-stall-proof`, with `scripts/call_stall_receivers.sh` on a second machine, measures it with real browsers (`ambre-spec-call-proofs.md`). |
| Call first media through TURN on TCP 443, from the join to the first decoded picture | < 5 s | -- | Browser | a network that opens TCP on port 443 alone (`CALL-042`), held by `ambre_belt::call::tests::a_browser_on_tcp_443_alone_decodes_the_call_through_turn`. Measured on 2026-11-08 by `just test-browser`, coturn over TCP behind a front at 150 ms of round trip, loopback, no loss: Chrome for Testing 157, first audio 2.1 s and first picture 2.4 s; Firefox ESR 153, 0.9 s and 1.3 s |
| Call TURN credential: its lifetime, and the margin before its expiry in which a renewal of the seat brings a fresh one | 300 s, a margin of 60 s | 300 s, 60 s | SFU | coturn reads the expiry when an allocation opens, never at its refresh, so the lifetime bounds the allocations a removed member opens (audit `P60`). The margin holds three heartbeats of the relay, so one late beat still brings a fresh credential, and the page restarts ICE once per lifetime, not per beat (`CALL-154`, `CALL-156`). Held by `ambre_sfu::turn::tests::a_credential_expires_one_turn_lifetime_after_it_is_minted` |
| Call mouth to ear, two phones on 4G | < 300 ms | < 400 ms through TURN | Browser | the inter-user budget of the README, applied to sound. Measured on 2026-11-08. Through TURN, by the TURN test above under Chrome for Testing 157: a tone onset sent to its onset heard, p95 166 ms to the relayed page and 182 ms from it. Under load, by `LOAD_SFU_CPUS=0,1 LOAD_SECONDS=600 taskset -c 2,3 cargo test -p ambre-sfu --release -- --ignored load_of_one_call`: the transit of each speech packet, p95 170 ms and p99 190 ms at 150 ms of round trip and 2 % loss. That transit leaves out capture, encode, jitter buffer and decode, which the TURN test measures at about 80 ms. No phone and no 4G network was measured |

* **The transport is not the cost.** UI <-> Logic stays zero-cost (`ambre_bus::conduit` by move,
  shared heap). The Logic <-> Sync `postMessage` hop adds a postcard encode plus a structured clone,
  or a zero-copy `ArrayBuffer` transfer for a large payload. The switchboard's cadence bounds
  it, well under the < 300 ms inter-user budget, because network latency dominates that path. The
  crypto bottleneck is Ed25519, 80 to 250 us.
* **p99 over peak.** A stable 45 FPS reads as smoother than 60 FPS with stutters, so the target is
  regularity. A guaranteed 60 FPS on every mobile device is not a goal.
* **The `.ambre` container has no budget, and that is a result.** It adds a 22-byte write and a
  22-byte parse. An export is `export_snapshot()` plus a header; an import is a header parse plus
  `import_snapshot`. Both are legs 2 to 4 of section 4. Its binary contribution is
  negligible for the same reason -- a few dozen bytes in `ambre-core`, shared rather than duplicated
  per app (`ambre-spec-docfile.md section 3`).
* **The curve25519 build of the Sync worker, measured on 2026-11-17.** `curve25519-dalek` signs,
  verifies and runs each key exchange. Two settings of its build were measured, alone and
  together. The first is `curve25519_dalek_bits="64"`, its 64-bit backend. The second is
  `opt-level = 3` for the crate alone in `wasm-release`, where every other crate stays at `"z"`.
* **The method.** The `crypto` page of `phone_bench` ran headless, by `wasm-bindgen-test-runner`
  under Chrome for Testing 157. The machine was a cloud container of 4 vCPU, Intel Xeon 2.10 GHz.
  The command is the one of `just phone-measures crypto`, without `NO_HEADLESS`. Each setting ran
  three times, interleaved with the others. The table gives the median of the three medians, in
  microseconds for the seal and the open and in milliseconds for the leave.
* **The size.** `cargo build --profile wasm-release` of `ambre-sync` and `ambre-call` under the flags
  of `.cargo/config.toml`, then `wasm-bindgen --target no-modules`. Brotli is at quality 11. Trunk
  did not run, so a figure differs from `just size`. The change between two settings is the figure
  to read.

| Setting | Seal 1 KB | Open 1 KB | Space leave | Sync raw | Sync brotli | Call worker raw | Verdict |
|---|---|---|---|---|---|---|---|
| 32-bit backend, `"z"`, before | 76.7 us | 151.7 us | 1 682 ms | 1 362 845 | 396 212 | 112 627 | -- |
| 64-bit backend, `"z"` | 120.8 us | 248.2 us | 2 815 ms | 1 364 567 | 396 337 | 112 627 | refused: the leave reads 67 % slower |
| 32-bit backend, level 3 | 72.4 us | 124.4 us | 1 483 ms | 1 385 877 | 401 379 | 112 461 | kept: the leave reads 12 % faster, the open 18 % |
| 64-bit backend, level 3 | 82.1 us | 192.2 us | 2 677 ms | 1 375 881 | 398 349 | 112 461 | refused: slower than both 32-bit rows |

* **Why the 64-bit backend loses on wasm32.** It multiplies two 64-bit limbs into 128 bits. Wasm has
  no such instruction, so the compiler emulates each product with several 64-bit multiplies. The 32-bit
  backend multiplies two 32-bit limbs into one native 64-bit multiply.
* **The level 3 build holds the size budget.** Sync grows by 23 032 raw bytes and 5 167 brotli. Sync
  holds no ceiling of its own, and the first download keeps about 850 KB of room under its 4 MB
  (section 5). The call worker reads 166 raw bytes less.
* **The phone figure is open.** On the phone, run `just phone-measures crypto <address>` as
  `5-Murmure/features/ambre-spec-murmure-phone-measures.md section 3.1` states. Run it once on the
  head of `main`, then once with the override of `Cargo.toml` removed.

| Date | Phone, browser and version | Setting | Seal 1 KB | Open 1 KB | Space leave |
|---|---|---|---|---|---|
| to fill | Pixel 9a, Chrome | 32-bit backend, `"z"` | -- | -- | -- |
| to fill | Pixel 9a, Chrome | 32-bit backend, level 3 | -- | -- | -- |

---

## 2. THE FRAME (16.6 MS AT 60 FPS)

| Phase | Budget | Thread | Notes |
|:---|:---|:---|:---|
| Keypress -> `beforeinput` -> dispatch | ~0.1 ms | UI | Negligible |
| `AppView::update` (drain the `UiEvent` queue) | < 0.1 ms | UI | Inbound IPC, dirty flag mutations |
| Content hit-test and input dispatch (in view) | < 0.2 ms | UI | `AppView::handle_input`, pointer and keyboard on the canvas area |
| View state update | < 0.5 ms | UI | Internal state mutations, transition logic |
| `LoroText::insert` | < 0.1 ms | Logic | Sequential insert, off the render frame |
| Text layout (Parley, dirty paragraph) | < 2 ms | UI or Logic | UI-thread shaping for the in-cell editor case (Trame cells, multi-line), typical < 0.5 ms. **Prose shapes on the UI thread the paragraphs an edit in flight changes, and no more**: a window of lines around the edit, until the layout that answers carries it, and the input method's preview (`features/ambre-spec-prose-text-editing.md section 3`). Pagination shapes in the Logic thread and ships pre-shaped `ParleyRunData`, so this row is a paragraph or two per edit on the UI thread for Prose. A key whose line breaks never fall back on the old ones shapes the rest of its paragraph, and the budget holds that worst case up to 500 characters, a paragraph of prose. A longer one costs what it costs, and nothing is degraded to save it (`PROSE-UI-215`). The CI `instructions` job holds it through `paragraph_shape` in `crates/ambre-prose/benches/instructions.rs` and 0.5-2 ms on the Logic thread (`features/ambre-spec-prose-pagination.md`, `features/ambre-spec-prose-page-rendering.md`) On 2026-11-10, under the fixed key: 1 219 438, 1 219 522 and 1 216 274 in three runs. parley and fontique seed their hashbrown tables from the clock, and the heap those tables leave moves the count by about 0.3 %. On 2026-11-14, with the emoji sequence scan of `CANVAS-090`: 1 220 150 and 1 219 819. The parent commit counted 1 222 450 and 1 220 121 in the same container, through `scripts/instructions.py`. The ceiling is the budget. |
| Content accessibility diff (AccessKit) | < 0.2 ms | UI | OS notifications on the delta only |
| Glyph rasterization (Swash) on a new glyph | ~0 ms nominal | UI | Atlas hit |
| Build the vertex batch (dirty only) | < 1 ms | UI | `QuadRenderer::begin_frame` plus the scene draw. Zero allocation in steady state |
| GPU upload and render pass | < 1 ms | UI | `write_buffer` plus up to 3 draw calls per layer (quads, mask glyphs, color glyphs). Typical 0.3-0.5 ms |
| Antialiasing band, share of a tessellated path | < 15 % of its vertices, < 5 % of the batch build | UI | The silhouette band of `ambre-spec-drawing-surface.md section 2` (`CANVAS-061`). It adds vertices to a buffer and a draw call that already exist, so it is charged against the two rows above and against nothing else: no pass, no dispatch, no attachment (`CANVAS-062`) -- **none exists** |
| Toile board paint, 2 000 visible elements | < 16 ms | UI | The whole frame for a busy board, and the reason the cull is the engine's job (`features/ambre-spec-toile-board-rendering.md`). The CI `instructions` job holds its content walk through `board_paint` in `crates/ambre-toile/benches/instructions.rs`, at most 5 ms of the 16: about 3 million instructions against a ceiling of 4 million (`CANVAS-072`). The tessellation, the upload and the GPU fall outside the count (`CANVAS-005`) On 2026-11-10, read by `python3 scripts/instructions.py` under the `fixed-hash-key` feature and a pinned peer, native release build in a cloud container, the same count in each of three runs: 3 061 069. |
| Toile pan and zoom, input to paint | < 15 ms | UI | The camera is applied locally, so the gesture never waits on the Logic thread (`features/ambre-spec-toile-viewport.md`) |
| Toile creation, release to the frame that shows it | the next frame; the input waits 250 ms at most | UI <-> Logic | The draft of the release stays on screen until the frame that holds the element lands, so the shape never leaves the screen (`TOILE-UI-464`). The input that comes before that frame waits, and replays on it (`TOILE-UI-465`). The ceiling bounds that wait: past it, the input goes to a board that does not hold the shape. Measured on 2026-12-22 in the browser tier, debug build, headless Chrome in a cloud container, by a readback of the canvas at each animation frame: the shape showed on the first frame after the release on a small board, and on the second on a fresh board or at 400 elements |
| Toile presence overlay, 20 cursors and their trails | < 1 ms | UI | Instanced quads and small ring buffers (`features/ambre-spec-toile-presence.md`) |
| Prose display list, 3 visible pages | < 4 ms | UI | Walking the placed blocks and assembling already shaped runs, with the highlights costing what is visible (`features/ambre-spec-prose-page-rendering.md`) |
| Prose page paint, 3 visible pages | < 14 ms | UI | The display list above, the vertex batch and upload (< 4 ms) and the submit (< 6 ms). A full page repaint is the busy case, as the board paint is for Toile |
| **Total target** | **< 5 ms typical** | UI | 11 ms of margin for a complex case |
| `TextCache`, 100 distinct layouts, cold cache | < 1 ms | UI | Not a frame phase: the shape budget of the cache itself, off the critical path once warm |

* **The scroll round-trip holds because the frame is a fifth of it.** Section 1 budgets the P1 scroll
  round-trip at < 15 ms. Rendering consumes < 5 ms. Queue transport is negligible: < 1 us per
  hop, no serialization, no boundary memcpy. Most of the budget is left to the Logic thread.
* **Threats to the frame, and the countermeasure each takes.**
  1. **Parley has no incremental layout** -> atomicity at the **paragraph**, one `Layout` per
     paragraph. For Prose this shaping runs in the Logic thread, and a monster paragraph is split
     internally and deferred through the P1-P4 priority scheduler
     (`4-Prose/features/ambre-spec-prose-pagination.md`). That scheduler is **not**
     `requestIdleCallback`, which does not exist in the `wasm_thread` Logic worker. It stays
     available for opportunistic
     UI-thread work.
  2. **Glyph atlas overflow** -> an LRU per 256^2 / 512^2 slot, one cache per size. UI thread.
  3. **Scrolling a long document** -> per-paragraph virtualization. Render the visible range plus a
     buffer, cache the pre-shaped runs in the UI `RunCache`, and cull by page for Prose
     (`features/ambre-spec-prose-viewport.md`).
  4. **A multi-paragraph selection** -> reuse the cached `Layout` to extract the rectangles.
  5. **A mid-range mobile device** -> wgpu quads hold 60 FPS; the risk is CPU (Parley, Loro and
     dispatch share 6 to 8 usable ms).

---

## 3. THE SERVER, PER OPERATION

| Operation | Target | Potential bottleneck | Method |
|---|---|---|---|
| WS `Update` receive and broadcast | < 5 ms p99 | Redis Lua plus PubSub | the load run of the next row reads it as the p99 of `handle_update`. On 2026-11-15, on a cloud container of 4 vCPU: 5.6 ms at 25 typists, 8.8 ms at 100. **It fails the target at every load measured** |
| Write path load of N typists, each at five keys a second. Per key: the signature check, the ordering script, the index row, its share of the hot-tail moves, and the broadcast | 200 active typists per host of 4 vCPU, at a p99 of `handle_update` under 50 ms. The owner set it on 2026-11-15 | the inline insert, which reads the count and the bytes of the inline tail of its document before it writes. At 200 typists it took 87 % of the statement time of Postgres, at 0.58 ms a key. The hot-tail moves took 9 % | measured on 2026-11-15, on `main` at 6cb1ba6, by `LOAD_TYPISTS=<N> cargo test -p ambre-server --release --features db,test-helpers -- --ignored --nocapture typist_load`. The command runs `ambre_server::ws::handler::typist_load::typist_load`, and no CI job runs it. Each typist is one session that calls `handle_update` every 200 ms, at a random phase. Four typists share a document, and one reader per document listens on the PubSub hub. A key is 160 B to 320 B of ciphertext. The run warms up for 10 s, then counts 60 s. The relay runs on a runtime of four workers, with its pool of 20 connections. The machine is a cloud container of 4 vCPU, Intel Xeon 2.10 GHz, 15 GB of memory. It holds the relay, Postgres 16.15 and Redis together, with the defaults of the database tier. By N, the p99 of `handle_update`, then the processor time of Postgres and of the relay: 25 typists, 125 keys/s: 5.6 ms, 0.13 vCPU, 0.07 vCPU. 100 typists, 500 keys/s: 8.8 ms, 0.59 vCPU, 0.25 vCPU. 200 typists, 1 000 keys/s: 41 ms, 1.18 vCPU, 0.41 vCPU. 300 typists: 240 ms, and 1 443 keys left late. From 400 typists, the tier passes 1 880 to 1 940 keys/s, and the queue of each session grows. Every key costs 8.0 Redis commands, 1.09 commits and about 2 090 B of WAL, with no trim in the run. Up to 100 typists, the p50 of a key stays near 2.6 ms, most of it the commit. A pool of 40 or 80 connections at 400 typists passed 1 834 and 1 943 keys/s, against 1 770 for 20, on a runtime of one thread. A `commit_delay` of 1 ms passed 1 689 keys/s. Alone after the run, the read of a tail of 120 rows took 0.15 ms to 0.20 ms. Past the ceiling, the readers heard 97 % of the keys at 400 typists and 53 % at 800, for a cause not known yet. **It holds the target: 41 ms at 200 typists. The tier stops near 380.** The `The inline insert reads no tail` Story (`ambre-roadmap.md`) names the cut |
| Redis Lua clock validation | < 1 ms | Redis round trip | **none exists** |
| Object write of a delta with no inline home, on the write path, before the index row and the echo (`SRV-336`) | one request to the object store, one round trip. The relay waits 2 s at most, then puts the frame in the index row (`SRV-034`) | the latency of the object store, which a Garage or a managed store sets | `DELTA_PUT_TIMEOUT` in `ambre_server::s3` holds the wait. `ambre_server::ws::handler::message::delivery_tests::an_object_put_past_its_wait_leaves_the_frame_in_its_row` counts one write per object, and gives up a write the store holds for 4 s between 2 s and 3 s, on the database tier. The latency of the round trip itself: **none exists** |
| `GET` deltas, 100 entries | < 20 ms | Postgres read | **none exists** |
| S3 presigned URL generation | < 50 ms | S3 SDK network I/O | **none exists** |
| Document cold start (snapshot plus N deltas) | < 500 ms | S3 plus Postgres read | **none exists** |
| OIDC auth callback | < 200 ms | Provider token exchange | **none exists** |
| Global S3 flush batch, 15 s cycle | < 2 s for 1000 deltas | Parallel S3 upload | **none exists** |
| Delta index write cost, per accepted delta: the insert of its row, the move to a batch object, and the delete by the trim | 1 680 B of WAL in the short run, a ceiling: the dearest measure plus 2 %. Each story on `updates` lowers it to its new measure plus 2 %. A raise needs a story row that names the new figure and its cause | the write-ahead log (WAL) of each row version and of each index of `updates`, and the full-page images after a checkpoint | The CI `test-db` job holds the ceiling through `just write-cost`, after the db tier, alone on its services (`SRV-259`). The recipe runs `ambre_server::hot_tail::write_cost::run::write_cost_short_run`, and `scripts/write_cost.py` holds the ceiling. The short run is 4 documents warmed up past the snapshots compaction keeps, then 4 000 deltas and a compaction pass each 500 deltas. It is unpaced, on one connection, with autovacuum off, and opens on a checkpoint. It counts the WAL inside the windows of the three steps and of the snapshot, which no disk changes. On 2026-11-14, ten runs of the debug build of the db tier, on the cloud container below and the same Postgres: 2 632 B to 2 643 B per delta, a spread of 0.41 %, of which 503 B to 512 B of full-page images. Four of the runs shared the machine with a full compile and read inside the same spread. By step: the insert 1 489 B to 1 507 B, the move 818 B to 835 B, the delete 307 B to 311 B, the snapshot 4 B. Each run took about 85 s, 65 s of it the warm-up. The margin of 2 % is about five times the spread. On 2026-11-14, the CI `test-db` job of run 43650328641 read 2 676 B per delta, of which 539 B of full-page images, in 27 s: 1.2 % over the dearest local run, with 1 254 distinct blocks modified against 1 181. The cause is not known yet, so the ceiling was that CI reading plus 2 %: 2 730 B. Each row of `updates` then carried a random key that no query read, and the primary key on it wrote a random page per insert. On 2026-11-15, `updates` is keyed by its document and its number, and the index on the same two columns is gone (`SRV-263`). By `just write-cost 5` on the same container, before: 2 638 B, 2 648 B and 2 639 B per delta in the three runs that finished, of which 507 B to 514 B of full-page images. After: 2 316 B to 2 327 B, a spread of 0.45 %, of which 348 B to 352 B of full-page images. By step: the insert 1 283 B to 1 292 B, the move 727 B to 746 B, the delete 288 B to 293 B, the snapshot 4 B. That is 12 % less, and the spread did not narrow, so the random key did not cause it. On 2026-11-15, with two snapshots kept in place of ten (`SRV-264`), five runs on the same container: 2 383 B to 2 397 B per delta, a spread of 0.57 %, of which 278 B to 284 B of full-page images. By step: the insert 1 392 B to 1 411 B, the move 769 B to 776 B, the delete 212 B to 213 B, the snapshot 3 B. Three runs of the branch point, the same day, read 2 638 B to 2 644 B: the gain is 9 %. The distinct blocks modified per delta fell from 0.30 to 0.23. Each run took about 23 s, 11 s of it the warm-up. On 2026-11-15, with both changes, by `just write-cost 5` on the same container: 2 197 B to 2 228 B per delta, a spread of 1.44 %, of which 244 B to 271 B of full-page images. By step: the insert 1 292 B to 1 328 B, the move 695 B to 702 B, the delete 201 B to 202 B, the snapshot 3 B. The two dearest runs also wrote 7 B to 11 B between the steps. The CI `test-db` job of the branch that keeps two snapshots read 2 383 B, inside the local spread of that branch. On main, the CI `test-db` job of run 43726544175 merged both changes and read 2 191 B per delta, of which 244 B of full-page images, with 0.210 distinct blocks modified per delta. By step: the insert 1 289 B, the move 697 B, the delete 202 B, the snapshot 3 B. The next two runs of main, 43768828218 and 43771488156 on 2026-11-15, read 2 194 B and 2 199 B. CI now reads under the dearest local run, by 1.7 %, where it read 1.2 % over it on 2026-11-14. The ceiling is the CI reading of run 43726544175 plus 2 %, rounded up to ten bytes: 2 240 B. The dearest local run of 2026-11-15 sits 0.5 % under it. On 2026-11-16, the cause of the CI gap is named. The run reads the WAL of the whole cluster, and autovacuum still visits the catalogs of every database. An autoanalyze that lands in a window charged its writes to `pg_statistic` and `pg_class` to a step: 7 B to 50 B per delta. The catalogs of the test database, written by the migrations, draw the worker in any run. In CI, the db tier also churns the register of `#[sqlx::test]` in `ambre_dev` just before the step. The CI reading of run 43650328641 holds at least 34 B per delta in blocks of another database, which covers its gap of 33 B. The 7 B to 11 B between the steps of the two dearest runs of 2026-11-15 are the same writes. The run now charges to no step a transaction that writes none of its relations, nor a record of no transaction that writes only blocks of other relations. By `just write-cost 5` on the same container, five runs on a quiet cluster and five after `just test-db`: 2 190 B to 2 200 B per delta, a spread of 0.44 %, of which 243 B to 246 B of full-page images. Six of the ten runs held 7 B to 50 B of foreign WAL, left out. The CI `test-db` job of run 43771488156, on `main` the day before, read 2 194 B, inside that spread. On 2026-11-16, with no foreign key from `updates` to `documents` (`SRV-274`), by `just write-cost 5` on the same container: 2 135 B to 2 177 B per delta, of which 242 B to 273 B of full-page images. By step: the insert 1 228 B to 1 266 B, the move 702 B to 712 B, the delete 200 B to 203 B, the snapshot 3 B. Five runs of the branch point, the same day, read 2 188 B to 2 242 B, the insert 1 289 B to 1 335 B: the gain is 2.7 %, about 60 B per insert. The ceiling stays as it is in this change. On 2026-11-16, with a trigger that removes the delta rows of a deleted document (`SRV-275`), by `just write-cost 5` on the same container: 2 133 B to 2 185 B per delta, the insert 1 230 B to 1 278 B. Five runs of its branch point, the same day, read 2 137 B to 2 186 B, the insert 1 234 B to 1 279 B: the trigger fires on a delete alone, and the insert is unchanged. On 2026-11-16, measured on its own branch point, before the two changes above: the partial index on the inline rows is gone, and the inline tail count reads the primary key above the newest number in a batch object (`SRV-150`). By `just write-cost 5` on the same container, with the index: 2 194 B to 2 199 B per delta, a spread of 0.24 %, of which 244 B to 247 B of full-page images, and the insert 1 287 B to 1 301 B. Without it: 2 089 B to 2 133 B, of which 239 B to 268 B of full-page images, and the insert 1 187 B to 1 228 B. The move and the delete did not change. The index cost about 100 B per delta, 4.6 %, all of it in the insert. The dearest run without it, 2 133 B, was the first after the build and wrote 7 B between the steps, as the dearest runs of 2026-11-15 did. A new index on `updates` costs more than the margin, so it fails the ceiling. `just write-cost 5` repeats the run and holds the dearest, for a story that measures its gain. `ambre_server::hot_tail::write_cost::write_cost_per_delta`, the by-hand run, drives the same functions at a fixed rate. It reads the WAL through `pg_walinspect` and the block writes through `pg_stat_io`, over one cycle between two checkpoints. No CI job runs it. Measured on 2026-11-13 by `cargo test -p ambre-server --release --features db -- --ignored --nocapture write_cost_per_delta`, with `LOAD_SEED` 1, 2 and 3. The run is 32 documents at 200 deltas a second for 240 s, after a warm-up of 5 750 deltas per document, and a compaction pass every 30 s. A delta is 120 B to 900 B, and one in 200 is 4 KB to 32 KB. The machine is a cloud container of 4 vCPU, Intel Xeon 2.70 GHz, 15 GB of memory, on a virtio disk of unknown type. Postgres is the 16.15 of the database tier, with its defaults: `full_page_writes` on, `wal_compression` off, `checkpoint_timeout` 300 s, `shared_buffers` 128 MB, `synchronous_commit` on. Over the cycle: 2 901 B to 2 966 B of WAL per delta, of which 690 B to 761 B are full-page images, and 0.27 to 0.28 block writes per delta. By step, per delta: the insert 1 729 B to 1 818 B, the move 795 B to 820 B, the delete 288 B to 332 B, the snapshot 1 B. The first 30 s after the checkpoint cost 3 717 B to 3 964 B per delta. A 30 s with no compaction pass and few new pages costs 2 220 B to 2 269 B. The heap of `updates` takes 0.15 of the 0.25 distinct blocks per delta that the checkpoint writes. A container predicts the ratios between steps and the WAL per delta, which the disk does not change. It predicts no throughput: no per-user delta rate is in the specs. On 2026-11-16, measured on its own branch point, with the pass period of section 6 (`SRV-277`) and the trim split into three deletes, by `just write-cost` then `just write-cost 3` on the same container: 2 217 B, then 2 193 B to 2 198 B per delta, of which 243 B to 264 B of full-page images. By step: the insert 1 285 B to 1 318 B, the move 698 B to 706 B, the delete 199 B to 201 B, the snapshot 3 B. The short run passes each 500 deltas whatever the period, so the figure stays inside the spread of 2026-11-15, and the ceiling stays. On 2026-11-17, with every change of 2026-11-16 above on one branch: no foreign key on `updates` (`SRV-274`), the trigger (`SRV-275`), the move written in place with no partial index (`SRV-276`), the trim split into three deletes (`SRV-277`) and the autovacuum WAL left out, by `just write-cost 5` on a cloud container of 4 vCPU and the same Postgres: 1 639 B to 1 643 B per delta, a spread of 0.22 %, of which 240 B to 246 B of full-page images. By step: the insert 1 133 B to 1 139 B, the move 298 B to 299 B, the delete 202 B to 206 B, the snapshot 3 B. Two of the runs left out 55 B of foreign WAL. The move fell from about 700 B to 298 B, and the insert by about 150 B. The ceiling falls to the dearest run plus 2 %, rounded up to ten bytes: 1 680 B. No CI reading of this branch exists yet |
| Presence write, per heartbeat | < 2 ms | Two Redis round trips: the entry, then its own expiry | **none exists** |
| SFU load, one call of 50 participants | < 2 vCPU | packet forwarding and the layer choice per receiver | measured on 2026-11-08 by `LOAD_SFU_CPUS=0,1 LOAD_SECONDS=600 taskset -c 2,3 cargo test -p ambre-sfu --release -- --ignored load_of_one_call`, on a cloud container of 4 vCPU, Intel Xeon 2.10 GHz, the SFU pinned to 2 of them and the 50 synthetic participants and their impairment relay to the other 2, at 150 ms of round trip and 2 % loss: 1.51 vCPU over 600 s. Earlier the same day, before the SFU spread its connections over threads, one thread saturated at 0.99 vCPU and the transit reached 7.5 s at p99. The pacer of str0m costs the most: it reads every send stream of a connection at each packet it sends. Later on 2026-11-08, with the congestion control of Ambre's own and 12 slots per receiver, on a cloud container of 4 vCPU, Intel Xeon 2.30 GHz, by the same command: 0.87 vCPU over 600 s, and a speech transit of 161 ms at p95. Later the same day, with the layer choice run at once on a lower target: 0.89 vCPU, and 161 ms at p95. Later on 2026-11-08, with the probe of the next layer step, by the same command on a cloud container of 4 vCPU, Intel Xeon 2.10 GHz: 1.04 vCPU over 600 s, and 162 ms at p95 |
| SFU layer drop, from a cap on the downlink of a receiver to a lower layer at that receiver | < 3 s | the estimate of the downlink, from the transport-wide feedback of the receiver | `ambre_sfu::sim::tests::a_capped_receiver_drops_a_layer_within_the_budget` measures it in simulated time, at 150 ms of round trip and 2 % loss, and no CI job runs it (`CALL-038`). On 2026-11-08, alone on the machine: 20 runs from 0.87 s to 2.33 s. Beside three other runs: 4 of 21 above 3 s, the slowest 4.0 s. **It fails the target under load.** In the load run of 50, no receiver held a layer above the lowest under 2 % loss, so the cap found no layer to drop there. Later on 2026-11-08, with the congestion control of Ambre's own and a congested drop that stops the current layer, the run is seeded and runs in the CI native tier over eight seeds. By `cargo test -p ambre-sfu --release a_capped_receiver -- --nocapture`, on a cloud container of 4 vCPU, Intel Xeon 2.30 GHz: from 0.82 s to 1.13 s. The same seeds on the estimate of str0m: from 0.83 s to 3.19 s. In the load run of 50 above, the capped receiver dropped after 1.58 s. Later on 2026-11-08, the layer choice runs at once on a lower target, and the SFU pads nothing under overuse. On the same machine, by the same two commands: from 0.68 s to 0.85 s over the eight seeds, and 0.87 s in the load run of 50. Later on 2026-11-08, with the probe of the next layer step and a simulated clock of 1 ms, on a cloud container of 4 vCPU, Intel Xeon 2.10 GHz, by the same two commands: from 0.72 s to 0.78 s over the eight seeds, and 0.88 s in the load run of 50 |
| SFU layer recovery, from a delay step with no lasting congestion to the top layer at that receiver | < 2 s | the end of the overuse, one probe of the next layer step, then the keyframe of the top layer | `ambre_sfu::sim::tests::a_receiver_climbs_back_to_the_top_layer_after_a_delay_step` measures it in simulated time, at 150 ms of round trip and 2 % loss, with a step of 40 ms on the one-way delay of the downlink, over eight seeds in the CI native tier (`CALL-050`). On 2026-11-08, by `cargo test -p ambre-sfu --release a_receiver_climbs_back -- --nocapture`, on a cloud container of 4 vCPU, Intel Xeon 2.10 GHz: from 1.12 s to 1.29 s. Of that time, the overuse of the step lasts 0.45 s to 0.53 s, the probe takes 0.35 s to 0.40 s, and the keyframe of the top layer arrives 0.25 s to 0.49 s later. Before the probe, the same seeds held the middle layer for over 7 s |
| SFU layer expiry, from the last packet of a camera layer to the first packet of a layer that still sends at its receiver | < 2 s at 150 ms of round trip | a silence of 1 s, then the next layer choice and the keyframe of the lower layer, one round trip | `ambre_sfu::sim::tests::a_top_layer_that_stops_hands_its_receivers_the_layer_below` measures it in simulated time, at 150 ms of round trip and 2 % loss, over eight seeds in the CI native tier (`CALL-164`). The speaker stops its top layer, and each of two receivers gets its middle layer. On 2026-11-25, by `cargo test -p ambre-sfu --release a_top_layer_that_stops -- --nocapture`, on a cloud container: from 1.32 s to 1.54 s. The silence of 1 s is two windows of the meter: a camera sends a picture well inside it |
| SFU switch to a chosen sender, from the choice the SFU reads to the first packet of that sender at the receiver | < 500 ms at 150 ms of round trip | one keyframe request to the sender and its keyframe back, one round trip | `ambre_sfu::sim::tests::a_chosen_sender_is_asked_a_keyframe_and_shows_within_the_budget` measures it in simulated time, with no loss, for two senders outside the nine a receiver of a call of twelve gets (`CALL-129`). On 2026-11-16, by `cargo test -p ambre-sfu --release a_chosen_sender_is -- --nocapture`, on a cloud container: 245 ms and 246 ms. The page and the Sync worker add the trip of the choice over the socket of the SFU, which no run measures |

---

## 4. OPENING A LARGE DOCUMENT -- A COMPOSITE OPERATION WITH NO END-TO-END TARGET

* **Every leg is budgeted, the whole is not.** Each row of section 1 budgets one leg; none budgets
  the chain, and two legs are unbudgeted entirely.

| Leg of an open | Stated budget |
|---|---|
| 1. Server read (snapshot plus N deltas from S3 and Postgres) | < 500 ms, section 3 |
| 2. Client AEAD open plus zstd decompress of a full snapshot | **none** -- section 1 budgets compression of 100 KB and inbound decryption per 1 KB |
| 3. `LoroDoc` import of a full snapshot | **none** -- `doc.import` in section 1 is < 2 ms for a **1 KB delta**, which says nothing about a 10 MB snapshot. A full-state read imports it **twice**: once into a scratch document to read the schema register, once into the live one (`ambre-spec-schema-version.md section 2`). Deliberate, and it is what makes a refused document cost the user nothing. A snapshot of the relay takes the same path. On 2026-12-29, on a cloud container of 4 vCPU, Intel Xeon 2.60 GHz, the scratch import of 100 000 cells took 15 ms of an open of 1.03 s in native code. In headless Chromium, under the `wasm-release` profile, it took 47 ms of 1.76 s. A Prose page of 2000 paragraphs of 500 characters took 3 ms of 70 ms, then 14 ms of 113 ms. Criterion `served_snapshot` reads the native figures; the wasm ones come from a page no recipe keeps |
| 4a. Engine rebuild after import: the Trame `SheetIndex` | < 10 ms for 10k rows, section 1 |
| 4b. Engine rebuild after import: the Trame reseed and the Toile `SpatialIndex` bulk load | **none** -- Trame's `import_snapshot` triggers the **full reseed**, which re-parses and recompiles every formula of every sheet (`ambre-spec-trame-engine.md`), and is dominant at 100k cells: the import beside it takes a few hundredths of the time leg 3 measured. The `SpatialIndex` bulk load of Toile has no budget either |
| 5. First painted frame | the frame budget of section 2, GPU-bound |

> **This section sets the missing figure, once it can be measured.** Legs 2 to 5 are pure functions
> of a snapshot, so a large document makes them measurable on host, with no network and no browser.
> Leg 1 needs the db tier. `ambre-spec-fixtures.md` (`FIXTURES P2`) builds the
> corpus and runs those benches. Inventing an "open in < X ms" target before then would produce a
> number with no basis. This is recorded as a **known gap with an owner**, not as a budget.

---

## 5. BINARY SIZE

* **Two binaries.** `ambre-app` carries UI plus Logic: wgpu, loro, leptos, the heavy one.
  `ambre-sync` carries crypto plus protocol plus gloo-net, small at ~6.8 MB unoptimized, with no
  wgpu, no loro and no leptos. Only crypto, protocol and serde are duplicated across the two; the heavy
  dependencies live once, in `ambre-app`. The two wasm fetches are parallelizable. The converter
  modules, one per format family, are each fetched on the first conversion of their family alone.
* **The first download, Main plus Sync, < 4 MB brotli**, and every format converter stays
  **lazy-loaded**, in the converter module of its family. One wasm carries the whole suite: an application is
  never a download of its own, so opening a second one costs nothing. 4G commonly runs at
  20 Mbit/s, where 4 MB takes 1.6 s. That leaves the rest of the README's 3 s initial load to
  compile and boot. The boot spawns no converter thread: the first job spawns it (`ARCH-112`).
* **The budgets count brotli, as served.** The release build writes a brotli copy at quality 11
  beside each compressible file (`scripts/trunk_post_build.py`). A static server sends it as it is,
  with no compression per request. On the wasm it weighs 27% less than gzip at level 9.
* **The ceilings count raw wasm bytes since 2026-11-11 (`ARCH-096`).** Two builds of one source
  differ by about 850 bytes of brotli on Main, and by about 63 raw bytes: see the noise band
  below. So a brotli ceiling passed or failed on noise. `scripts/wasm_size.py` still prints the
  brotli figure of each artefact, for information. The figures before that day stay in brotli,
  as written.
* **The noise band closed on 2026-11-14.** The `view!` macro of leptos emitted slots in the order
  of a map seeded per process, so each compile of Main wrote other bytes. The vendored copy fixes
  that order (`vendor/leptos_macro/PATCH.md`), and `just reproducible` read one client digest
  from two clean builds (`ZK-038`). The ceilings keep their floor of 1 000 bytes of room.
* **Cached for good after the first visit.** Every built file is named by a hash of its content
  (`filehash` in `Trunk.toml`), so a deployment caches it as immutable. Only the page is asked
  again, and a release downloads only the instance it changed.
* **The first download holds the budget.** On 2026-10-20 a release build weighed 3.07 MB brotli
  for Main and 0.34 MB for Sync. On 2026-11-07, `just size` read 3 128 174 bytes for Main and
  352 134 for Sync. The `wasm-release` profile builds every crate for size and strips the name
  section, which took Main from 6.9 MB to 4.27 MB gzip.
* **The build fails on the product budgets alone since 2026-11-15 (`ARCH-096`).** Until that day,
  each artefact held a raw ceiling a few hundred bytes above its measure. A feature that grew a
  module or a worker failed `just size`, and needed a raise story. So the ceilings rose one after
  another, on growth no user sees. The owner set the rule that day. `just size` fails on three
  figures alone:
  1. the first download, Main plus Sync, under 4 MB brotli;
  2. each lazy artefact, a converter module or the call worker, under its own brotli budget;
  3. the raw wasm of Main under a ceiling set at least 2 % above its measure. Since 2026-11-17,
     the raw wasm of Sync under its own ceiling too.
* **The brotli budgets are wide, so the brotli noise cannot move them.** Brotli moves Main by
  about 850 bytes between two builds of one source, and the first download holds about 856 KB of
  room. A tight brotli figure would pass or fail on that noise, which is why `ARCH-096` once moved
  the ceilings to raw bytes.
* **The Main ceiling is the net against growth on the first download.** It holds raw bytes, which
  move by about 63 bytes between two builds. It sits 2 % above the measure of `main`, rounded up to
  10 000. That is room for about 200 KB of raw growth, about 58 KB of brotli. A story that takes
  Main past it raises it through a row, which names the new figure and the cut tried first. The
  new ceiling sits 2 % above the new measure again (`ARCH-095`).
* **Every push prints the change of each artefact against `main` (`ARCH-115`).** The `size` CI job
  runs in the fast lane. A run of `main` saves its measure in the CI cache. A branch reads the
  measure of its merge base, or else the newest one, and the report names it by its commit. The
  report prints the raw and brotli bytes of each artefact and their change. The log and the run
  summary carry it, and no figure of it fails.
* **The figures of 2026-11-15.** `trunk build --release` then `scripts/wasm_size.py`, on the
  session container, over `main` at `6fe7e50`. The download time is the figure at 20 Mbit/s, the
  4G rate of the bullet above.

| Artefact | Raw | Brotli | Fails on | Room | 4G at 20 Mbit/s |
|---|---|---|---|---|---|
| Main | 10 442 998 | 2 773 165 | raw ceiling 10 920 000 | 477 002 raw, 4.6 % | -- |
| Sync | 1 269 817 | 370 575 | -- | -- | -- |
| First download | -- | 3 143 740 | brotli budget 4 000 000 | 856 260, 21 % | 1.26 s |
| Tables module | 122 422 | 43 595 | brotli budget 100 000 | 56 405, 56 % | 0.02 s |
| PDF module | 1 822 699 | 425 324 | brotli budget 600 000 | 174 676, 29 % | 0.17 s |
| Markup module | 868 158 | 246 446 | brotli budget 300 000 | 53 554, 18 % | 0.10 s |
| Images module | 813 828 | 253 750 | brotli budget 300 000 | 46 250, 15 % | 0.10 s |
| Office module | 1 457 724 | 394 037 | brotli budget 900 000 | 505 963, 56 % | 0.16 s |
| Call worker | 107 452 | 37 181 | brotli budget 100 000 | 62 819, 63 % | 0.01 s |

* **The shipped wasm builds `core` and `alloc` for size since 2026-11-17.** The `wasm-release`
  profile sets the `optimize_for_size` feature of both crates through a profile flag of
  `.cargo/config.toml`. Each sort then compiles to one small merge sort or heap sort per type.
  `twiggy monos` had counted about 400 KB of sort code in Main, one driftsort and one ipnsort per
  sorted type. The cut holds after a merge, since each new sorted type costs the small sort alone.
  The sorts stay O(n log n), with a slower constant.
* **The host builds keep the standard library as shipped.** The `build-std-features` key set the
  feature on every target. Three Trame counts of `just instructions` then rose by about 1 %, over
  their ceilings. The figures below are `trunk build --release` then `scripts/wasm_size.py` on the
  session container. The figure before is the branch base `98497c7`.

| Build | Main raw | Main brotli | Sync raw | What |
|---|---|---|---|---|
| `98497c7` | 10 721 437 | 2 840 362 | 1 363 501 | before the cut, 0.6 % over the ceiling of 10 660 000 |
| `build-std-features` with `optimize_for_size` | 10 263 160 | 2 774 220 | 1 331 533 | every target: three host counts fail |
| the profile flag on `core` and `alloc` | 10 258 960 | 2 773 437 | 1 331 940 | kept; the Main ceiling falls to 10 470 000, 2 % above |

* **The two spelling modules joined on 2026-11-16.** Each holds `spellbook` and one Hunspell
  dictionary, measured as `scripts/converter_build.py` builds them. The English module reads
  830 626 raw and 243 424 brotli, the French one 1 704 676 raw and 363 308 brotli. The dictionary
  is most of each: 166 KB and 287 KB of brotli for the files alone. Their budgets are 300 000 and
  450 000 bytes of brotli, by the The spell checker Story (`ambre-roadmap.md`).

* **The ceiling of Main went up to 10 710 000 on 2026-11-21.** The context panel, bar and menu
  took Main over its ceiling of 10 470 000. It read 10 333 174 raw bytes on `main` at `f525473`,
  and 10 533 657 on the branch. `twiggy` found no dead code and no duplicated table.
* **One cut came first.** The colour popover built one copy of its view per colour packing, 44 KB,
  and the zoom chip one per space, 23 KB. Each is now a thin generic wrapper over one view. Main
  then read 10 498 772.
* **The rest is the feature itself.** The ceiling sits 2 % above the cut figure, by the Main
  ceiling has room after the context panel Story (`ambre-roadmap.md`). The table below is
  `twiggy top` on a build that keeps the name section, `main` against the branch before the cut.

| Instance | What grew | Raw growth | Why |
|---|---|---|---|
| Main | `tachys`, `reactive_graph`, `leptos`, `alloc` | +60 KB | The views of the panel, its sections and the kit, each a type of its own |
| Main | `ambre-chrome` | +52 KB | The context panel, 33 KB, and the kit of typed controls, 19 KB |
| Main | `ambre-trame`, `ambre-prose`, `ambre-toile` | +43 KB | The sections each application writes; Trame's docked bars left, 37 KB less |
| Main | `ambre-commands`, `ambre-core` | +24 KB | A signal of a reading per value type a control edits, and the section keys |
| Main | `.rodata` | +14 KB | The labels and the icons of the sections |

* **Main sat over its ceiling again on 2026-11-24, and one cut brought it back under.** After the
  stories of tooltips, the header, suggestion mode, settings and the floating cover, Main read
  10 743 271 raw bytes at `349e867`. That is 33 271 over 10 710 000, under `just size`. The tool
  `twiggy top` ran on builds that keep the name section. Most growth sat in the views that
  hold an `IconButton` or a `Select`: 53 KB and 43 KB of build, rebuild and drop code.
* **The cut erases the view type of each control primitive.** `IconButton`, `Select`,
  `SegmentBar`, `Stepper`, `ColorSwatch` and `Slider` of `ambre-chrome` now end with `into_any`.
  Each caller then holds one opaque view in place of a copy of the control's type. Main read
  10 661 673 raw and 2 875 468 brotli, 81 598 and 15 718 bytes less. Sync did not move, at
  1 342 117. The ceiling stays at 10 710 000.
* **The view types of leptos stay typed (2026-11-25).** The `erase_components` cfg of leptos
  makes each component return an erased view, and gives each reactive closure of `view!` one shared
  type. It took 468 826 raw bytes and 125 603 brotli off Main. It also slows every change of the
  shape of a view, and the gain is one download that the cache then keeps. So the cfg stays off,
  and the Main ceiling stays at 10 860 000.
* **The ceiling of Main went up to 10 900 000 on 2026-11-25.** The hinter of Swash puts the
  bars and the cap height of a glyph on pixel rows (`CANVAS-099`). Over `main` at `4af51fc`, it took Main
  from 10 849 494 to 10 880 512 raw bytes. Brotli went from 2 922 430 to 2 931 225. No cut
  fits: Swash has no feature that leaves the hinter out. The new ceiling also holds the second step
  of the interface language, by the Main ceiling has room for hinted text Story
  (`ambre-roadmap.md`).
* **The ceiling of Main went up to 10 925 000 on 2026-11-26.** The words of Trame, Toile, Murmure,
  the shell and the shared chrome read the interface language (`SETTINGS-051` to `SETTINGS-054`).
  Over `main` at `61fca83`, they took Main from 10 890 186 to 10 915 699 raw bytes. Brotli went from
  2 935 044 to 2 942 939. A word read at render leaves the static template of `view!` for code of
  its own, about 45 raw bytes a word.
* **The cut before that raise.** A control that repeats the title of a property or a command reads
  that title. A lazy module of French words was not taken: a French page would wait
  on a fetch before its first frame. By the Main ceiling has room for the interface language Story
  (`ambre-roadmap.md`).
* **The ceiling of Main went up to 10 965 000 on 2026-11-26.** The census sets apart a thread
  with no receipt that counts and asks the owner (`SYNC-333`). A reply writes a fresh receipt
  under the current link key (`SYNC-334`).

  Over `ccr` at `e77a2f3`, the first took Main to 10 908 562 raw bytes, 18 364 more than `main`
  at `61fca83`. The second added about 11 512 more. Over the 10 915 699 of the interface language,
  the two make about 10 945 600. No cut was tried first. The owner of the project raised the
  ceiling for these two security fixes, by the Main ceiling has room for the thread receipts
  Story (`ambre-roadmap.md`).
* **The ceiling of Main went up to 10 985 000 on 2026-11-30.** The words outside the views read the
  interface language, and the failures of the core and the conversion reports are written once, in
  `ambre-commands`. Over `main` at `7906aad`, they took Main from 10 945 625 to 10 981 107 raw bytes.
  Brotli went from 2 950 119 to 2 959 741. The cut tried first wrote the report sentence once and not
  once per application, 5 026 raw bytes. By the Main ceiling has room for the last words of the
  interface Story (`ambre-roadmap.md`).
* **The ceiling of Main went up to 11 160 000 on 2026-12-01.** Wave 1 of Murmure draws the mockup: the
  timeline and the call card, the header and the sidebar, and the channel header and the composer.
  Before wave 1, Main measures 10 981 119 raw bytes. The timeline adds 18 796, the sidebar 102 543,
  and the header and the composer about 23 000: about 11 128 000 in all.

  The cut tried first folded the reactive closures of the space screen and the space list into
  views driven by state. That cut saved 2 330 raw bytes and was dropped. By the Main ceiling has
  room for Murmure wave 1 Story (`ambre-roadmap.md`).
* **The ceiling of Main went up to 11 200 000 on 2026-12-01.** Wave 2 of Murmure draws the call
  views and the call bubble of the mockup. With wave 1 on `main` at `3efdabb`, Main measures
  11 128 161 raw bytes. The channel header and the composer added 22 545 of them. The call band,
  the fill grid and the scene add 12 488 over their base. The bubble adds 18 826, so Main reaches
  about 11 159 500.

  No cut was tried first: the owner of the project chose mockup fidelity and set
  one ceiling for the wave. By the Main ceiling has room for Murmure wave 2 Story
  (`ambre-roadmap.md`).
* **The ceiling of Main went up to 11 250 000 on 2026-12-02.** The raise covers chrome group B
  and Murmure waves 2 and 3. Group B is the header, the status bar and zoom menu, and the command
  palette of the chrome mockup. On `main` at `dc78f77`, Main measured 11 150 448 raw bytes. The
  three stories merged took it to 11 195 677, 45 229 more, and brotli rose by 11 495.

  The header alone added 25 838, after a cut of 16 KB. The stack of collaborators lost its keyed
  list, its memo and its `Show`. The Logic thread sorts the set once. Sync did not move. The owner
  of the project chose mockup fidelity over a further cut. By the Main ceiling has room for chrome
  group B Story (`ambre-roadmap.md`).
* **The figures of the cfg.** `just size` on the session container, over `main` at `f2f601d`, by
  the Win back room in Main Story (`ambre-roadmap.md`).

| Build | Main raw | Main brotli | Sync raw |
|---|---|---|---|
| `f2f601d` | 10 775 229 | 2 896 738 | 1 349 581 |
| `erase_components` | 10 306 403 | 2 771 135 | 1 349 581 |

* **Where the bytes came from.** The table below is `twiggy top` on a build that keeps the name
  section, before the bindings. The count leaves the name section out, and reads 496 340 bytes
  less in all.

| Crate | Change | Why |
|---|---|---|
| `tachys` | -287 593 | The render, mount and rebuild code of each view type and each reactive closure |
| `core`, `leptos`, `reactive_graph` | -191 781 | The closures and the effects built for each of those types |
| `ambre-murmure`, `ambre-app`, `ambre-toile`, `ambre-chrome` | -37 933 | The component bodies, which build an erased view |
| `.rodata` | -7 560 | The type names and the vtables of the views that left |
| `alloc` | +12 178 | The shared box of each reactive closure |

* **What the cfg costs at run time.** A wasm test under `--profile wasm-release` mounted 200 Trame
  context panels of about 494 nodes each. It ran in headless Chrome 157 on the session container,
  4 vCPU at 2.1 GHz. Each figure is the range of two runs, on the warm round, per panel.

| Operation | Typed views | `erase_components` | Change |
|---|---|---|---|
| Mount | 6.7 to 6.8 ms | 8.3 to 8.4 ms | +23 % |
| A lone cell becomes a range and back: the sections change | 1.29 to 1.41 ms | 2.00 to 2.29 ms | +62 % |
| An arrow move between two lone cells: the values change | 15.2 to 17.3 us | 15.7 to 16.1 us | none, within the noise |
| Wasm memory growth on the cold round | 252 KB | 469 KB | +86 %, read in 64 KB pages |

* **The cfg measured again on 2026-12-23, and refused by the owner.** Over `0f9be02`, it took
  776 798 raw bytes and 248 743 brotli off Main. A throwaway wasm test under
  `--profile wasm-release` mounted 200 Trame context panels of 737 nodes each. It ran in headless
  Chrome 159 on the session container, 4 vCPU at 2.1 GHz.
* **How the figures were read.** Each run made one cold round and five to seven warm rounds. A
  figure is the median of the run medians, per panel: eight runs with typed views, four with
  the cfg. Three more runs with the cfg failed: Chrome stopped answering for 30 s. The arrow move
  counts one pass of the scheduler of leptos per step, so its figures exceed the table above.

| Operation | Typed views | `erase_components` | Change |
|---|---|---|---|
| Mount | 14.4 ms | 19.8 ms | +38 % |
| A lone cell becomes a range and back: the sections change | 3.65 ms | 5.2 ms | +42 % |
| An arrow move between two lone cells: the values change | 48.9 us | 59.8 us | +22 % |
| Wasm memory growth on the cold round | 123.7 MB | 201.4 MB | +63 % |

| Alternative | Rejected because |
|---|---|
| **`erase_components` on every wasm build** | Each change of the shape of a view costs about 60 % more, and each mount about 23 % more, for every session. The 126 KB of brotli it saves are one download, which the cache keeps for good. The first download holds 856 KB of room |
| **A lazy module for the panels** (`#[lazy]` of leptos, the `wasm_split` crates) | The macro writes `unsafe extern` and `#[unsafe(no_mangle)]` into our crate, and `unsafe_code = "forbid"` refuses them (`README.md`, the Security pillar). Trunk 0.22 has no split step. Each split module would also have to join the shared `+atomics` memory of Main |
| **`-Z merge-functions=trampolines`** | It grew the code of Main by 41 713 bytes: each folded copy keeps a thunk of its own. `ARCH-033` refuses a `-Z` flag in a rustflags list too |
| **`-Z merge-functions=aliases`** | It wrote the same bytes: the build already merges functions this way |
| **An `into_any` at each section of the panels** | `twiggy` shows the kit already builds one instance per value type, about 0.5 KB each. The estimate of 30 KB to 50 KB stays short of the 100 KB of the Story |
| **A shared box for each reactive closure of `view!`, alone** | The vendored macro wrapped each closure child in one boxed type. Main lost 5 645 bytes of code: each closure returns a view type of its own, so the boxes share no render code |

* **The cuts of the Win back room in Main Story (`ambre-roadmap.md`).** Each figure is
  `just size` on the session container. The base is the branch base `adc4bd8`, where Main
  read 20 639 bytes over its ceiling of 11 250 000.

| Build | Main raw | Main brotli | Sync raw | Cut |
|---|---|---|---|---|
| `adc4bd8` | 11 270 639 | 3 029 193 | 1 350 471 | -- |
| the shared `Show` | 11 144 567 | 3 020 563 | 1 350 471 | -126 072 raw |

* **The shared `Show`.** The `Show` of leptos is generic over its condition and its content.
  So each of its 54 call sites compiled its own build, mount and drop code, about 2.5 KB each.
  The `Show` of `ambre-chrome` takes the condition as a `Callback` and the content as
  `ChildrenFn`. Main then holds one copy of its render code. Each file that shows a view under a
  condition imports it by name, with the props of the leptos one.
* **Where the bytes of the shared `Show` came from.** The table below is `twiggy top` on builds
  that keep the name section, before the bindings. The code lost 137 204 bytes in all.

| Crate | Change | Why |
|---|---|---|
| `leptos` | -140 862 | The render closure of each `Show`, and the typed children of each call site |
| `tachys`, `reactive_graph`, `core` | -116 343 | The render, mount and drop code of each `Show` type, and its memo |
| `.rodata` | -4 096 | The type names and the vtables of the views that left |
| `alloc` | +70 200 | The shared box of the content of each call site |
| `tachys`, erased views | +50 999 | The erased view of the content of each call site |
| the rest | +2 898 | The application crates |

* **The ceiling of Main went up to 11 310 000 on 2026-12-10, by a ruling of the owner.** The
  ruling covers the views of the limits of an instance alone, so it sets no precedent. Main read
  11 228 806 raw bytes at `fc7e1b3`. The views of the home and the header took it to 11 276 959.
* **One cut came first.** The views share one line builder, end on `into_any`, and hold no `Show`.
  Their words join plain strings, with no `format!`. Main then read 11 263 185, still 13 185 over
  11 250 000. The refusal of the cap, the card of an expired document and the banner of Murmure
  still had to fit. The ceiling holds that room, by the A client shows the limits of its instance
  (`ambre-roadmap-journal.md`, shipped under MVP).
* **The ceiling of Main is 11 330 000 by a ruling of the owner of 2026-12-11.** The limits of an
  instance held under 11 310 000 alone, and so did the product choices of the MVP. Merged, they
  read 11 319 755 raw bytes. No cut was tried first: the owner ruled the raise. The row is the Main
  holds the limits and the MVP product choices together (`ambre-roadmap-journal.md`, shipped
  under MVP).
* **The ceiling of Main went up to 11 360 000 by a ruling of the owner of 2026-12-15.** The tab stops and
  the ruler read 11 357 120 raw bytes over the integration branch at `ba16ff4`. One cut came
  first: the keys and the stops of the ruler share one view builder of an erased type, for
  -10 588 raw bytes. Two tries grew Main and were reverted: an erased type for the branches of
  the root view, +13 KB, and one shared sort, +1.6 KB. The row is the Main ceiling has room for
  the tab stops and the ruler (`ambre-roadmap-journal.md`, shipped under MVP).
* **The ceiling of Main is 11 340 000 since 2026-12-15.** Two cuts took Main from 11 357 116 to
  11 331 847 raw bytes, read by `just size` on the session container. The parley shaper is
  instantiated in `ambre-draw` alone, for -23 039. The debug form of `StopCause` is written once,
  for -2 230. The ceiling was the new measure rounded up to 10 000. The row is the Win back the
  Main bytes of the tab stops (`ambre-roadmap-journal.md`, shipped under MVP).
* **The ceiling of Main is 11 560 000 by a ruling of the owner of 2026-12-15.** It sits 2 % above
  the measure of 11 331 847, rounded up to 10 000, as the rule of this section states. The three
  ceilings before it sat a few thousand bytes above their measure, and each story that grew Main
  needed a raise or a cut. The row is the Main ceiling holds the margin of its rule
  (`ambre-roadmap-journal.md`, shipped under MVP).
* **The ceiling of Main is 11 960 000 by a ruling of the owner of 2026-12-21.** It sits 2 % above
  the measure of 11 719 856, rounded up to 10 000. The `size` CI job read it on `e53fa1c17`,
  against 11 595 323 before that commit, 35 323 over the ceiling already. The
  commit adds 124 533: the Word layout of Prose, the colour picker of the text and the marker
  menus of the lists. No cut was tried first. The row is the Main ceiling has room for the Word
  layout of Prose (`ambre-roadmap-journal.md`, shipped under MVP).
* **The ceiling of Sync is 1 575 000 by a ruling of the owner of 2026-12-22.** It makes room for
  two MVP features of the network worker: the avatars, and the push notifications of about
  8 000 bytes. Sync is the one worker that runs browser promises, so the picture encoder of the
  avatars lives there too. The Logic thread parks between its passes, and the UI thread draws on
  no canvas but its surface (`UI-THREAD-058`).

  Each figure is `cargo build --profile
  wasm-release -p ambre-sync`, then `wasm-bindgen` 0.2.122 with `--target no-modules`, on the
  session container. That build reads the bytes of `just size`. The row is Sync's ceiling has
  room for the avatars and the push notifications (`ambre-roadmap-journal.md`, shipped under
  MVP).

| Build | Sync raw | Change | Verdict |
|---|---|---|---|
| `origin/main` at `fb91774` | 1 542 519 | -- | before the avatars |
| the avatars, by `just size` | 1 559 776 | +17 257 | the encoder 4 152, the set 5 497, the fetch 3 248, the removal 471 |
| cut: the put and the read share the helpers of a sealed object, the confirmation reads no body, and one task serves the three requests | 1 558 445 | -1 331 | kept |
| the encoder in the Logic thread | -- | -- | refused: the thread parks between its passes and runs no promise |
| `wasm-opt` | -- | -- | refused before, see below: the brotli download grows |

* **The ceiling of Main is 12 750 000 by a ruling of the owner of 2026-12-23.** The MVP batch of
  22 December took Main over 11 960 000, then over the 12 450 000 of the ruling of 2026-12-22. It
  holds the drop caps, the ruler, the spelling and the formatting marks of Prose, the table
  configuration and the style management. It also holds the catalogue of words, the avatars, the
  push notifications, the data tools of Trame and the presentation of Toile.

  No cut was tried first. A lazy
  module stays rejected, as the alternatives of this section state. The first download stays
  under its budget of 4 000 000 brotli bytes, with 54 000 bytes to spare. The row Main back under
  its first ceiling owes the return to 11 960 000, and a first download well under its budget
  (`ambre-roadmap.md`).

  Each figure is `just size` on the session container, over the integration branch. With the
  lanes of the batch merged, Main reads 12 628 006 raw bytes on 2026-12-22. The end of the
  presentation of Toile takes it to 12 703 253 on 2026-12-23, 46 747 under this ceiling.

| Build | Main raw | Change | First download brotli |
|---|---|---|---|
| after the first data tools of Trame | 11 951 833 | -- | -- |
| the Prose lanes and the catalogue of words | 12 048 375 | +96 542 | -- |
| the avatars and the push notifications | 12 090 650 | +42 275 | -- |
| the table configuration of Prose | 12 225 543 | +134 893 | -- |
| the style management of Prose | 12 382 806 | +157 263 | 3 872 161 |
| the data tools panel of Trame, the presentation of Toile and the call keys | 12 589 302 | +206 496 | 3 920 173 |
| the style of a list item | 12 589 705 | +403 | 3 920 792 |
| the end of the data tools of Trame | 12 628 006 | +38 301 | 3 927 484 |
| the end of the presentation of Toile | 12 703 253 | +75 247 | 3 946 001 |

* **The three ceilings rise once, by a ruling of the owner of 2026-12-25.** Main goes from
  12 750 000 to 13 050 000 raw bytes, and Sync from 1 575 000 to 1 600 000. The first download
  goes from 4 000 000 to 4 080 000 brotli bytes. One raise covers every story left before the release,
  so none asks for its own.

  The owner ruled again on 2026-12-26: a ceiling stops no story of the release. The first download
  then went to 4 130 000, then to 4 200 000 and to 4 350 000, and Main to 13 600 000. The charts of
  a sheet took Main to 13 938 818. It went to 14 400 000, and the first download to 4 500 000.

  Main read 12 745 606 before them, 4 394 under its ceiling. Each branch had
  its cuts first. The copy of a document compiles its walk once, and the headings list lays out
  its own rows. Sync lost five commands nothing sent. The row The first download is trimmed
  before the release owes the next cut (`ambre-roadmap.md`).

| Story, on its branch | Main raw | Sync raw |
|---|---|---|
| the pasted pictures and the typed punctuation | +16 786 | 0 |
| the grid of Trame: wide numbers, row height, inserted lines | +14 375 | -12 |
| the list of the headings | +20 600 | 0 |
| the text of the board, before its interface | +40 192 | -165 |
| the trash and the copy of a document, before their screens | +50 000 | -1 600 |
| the sessions of a user, before their screen | not measured alone | +14 000 |

* **The ceiling of Sync goes from 1 600 000 to 1 650 000, by a ruling of the owner of 2026-12-26.** A
  ceiling stops no story of the release. Two stories took the room: the signed departure from a space, and
  the channel log that stays open after it. Sync now reads 1 616 383 raw bytes under `just size`. It
  read 1 598 185 the same day before them.

* **Four copies leave Main, 2026-12-26.** The open branches, merged for the measure, read 13 189 966
  raw bytes, 139 966 over the ceiling. Each cut below keeps the behaviour, and each figure is a
  `wasm-release` build through wasm-bindgen on top of the row before. Brotli lost 39 704 in all,
  since repeated code compresses well.

| Cut | Main raw |
|---|---|
| the error of a refused send prints its reason alone (`BUS-049`) | -132 728 |
| the wake loop of `Effect` compiled once, not 105 times (`vendor/reactive_graph/PATCH.md`) | -67 612 |
| the wake loop of `RenderEffect` compiled once, not 119 times (the same file) | -56 768 |
| the CFF evaluator compiled once, not 8 times (`vendor/read-fonts/PATCH.md`) | -91 006 |

* **`just size` with the four cuts** read Main at 12 589 320 raw bytes and Sync at 1 577 502.
  The first download read 3 987 891 brotli bytes. That build holds the board and grid stories of the day,
  and not the trash.
* **A lead left for its own bench.** A `hashbrown` whose table growth is not inlined takes 49 574
  bytes more off Main. Each growth of a table then hashes through an indirect call.
* **The cuts of the Main back under its first ceiling Story (`ambre-roadmap.md`), 2026-12-23.**
  `twiggy` read a build that keeps the name section. It found no dead code and no duplicated
  table. The views of leptos weigh about 2.7 MB of code, and `.rodata` 1.28 MB. Loro and the
  text stack weigh 0.93 MB each, and wgpu with naga 0.84 MB.

  The profile already builds for size, with LTO and one codegen unit. Each figure below is
  `just size` on the session container.

| Build | Main raw | Main brotli | Sync raw | Verdict |
|---|---|---|---|---|
| `b128dec` | 12 628 396 | 3 462 859 | 1 574 499 | -- |
| eleven last callers of the `For` and `Show` of leptos take the shared ones | 12 587 125 | 3 457 583 | 1 574 499 | kept, -41 271 raw |
| the `log` facade compiled out by its static ceiling | 12 629 241 | 3 462 759 | 1 574 499 | reverted: LTO already drops each call, since no logger is set |
| one hasher write for `Uuid` and `FixedBytes`, over `41fb2c2` | 12 662 919 | 3 474 890 | 1 575 235 | reverted: Main grows by 974, Sync by 736 |

* **What stays out of this Story.** The owner refused `-Z location-detail=none` and the
  immediate abort of a panic on 2026-12-23: `ARCH-033` holds, and the panic messages stay.
  The `erase_components` cfg would put Main under 11 960 000. The owner refused it on
  2026-12-23 by its cost at run time, measured again above. The sorts of Main
  weigh about 61 KB, one copy per element type, which the One copy of each sort in Main
  Story owns. The return to 11 960 000 moves to V1 (`ambre-roadmap.md`).

* **The cuts of the Main ceiling has room after the panel states Story (`ambre-roadmap.md`).**
  Main read 11 207 609 raw bytes against its ceiling of 11 250 000 on 2026-12-09. The launcher
  home and the sign-in screens still have to fit. Each figure is `just size` on the session
  container, over `bf59511`. Each cut keeps the behaviour, and the ceiling stays.

| Build | Main raw | Main brotli | Sync raw | Cut |
|---|---|---|---|---|
| `bf59511` | 11 207 609 | 3 035 152 | 1 350 389 | -- |
| the constant evaluator of naga once per arity | 11 034 435 | -- | 1 350 389 | -173 174 raw |
| the shared `For` | 10 968 130 | 3 025 324 | 1 350 389 | -66 305 raw |

* **The constant evaluator of naga.** The WebGL2 backend of wgpu links it into Main. Each
  numeric built-in calls one generic function with a closure of its own, so the build held 40
  copies of its body, about 228 KB. The vendored naga compiles that body once per pair of
  arities, behind a trait object (`vendor/naga/PATCH.md`). Its row is the cargo build through
  `wasm-bindgen` alone, which writes the bytes of `just size`. There, `brotli -q 11` moved by
  795 bytes, inside the noise of brotli.
* **The shared `For`.** The `For` of leptos is generic over its items, its key and its row
  view. So each of its 11 call sites compiled its own keyed diff, build and drop code, about
  94 KB in all. The `For` of `ambre-chrome` boxes each item and keeps its key behind a trait
  object, which compares and hashes as the key type does. Each row view is an `AnyView`, so Main
  holds one copy of the keyed list. Each file that shows a keyed list imports it by name, with
  the props of the leptos one.
* **What stays out.** `opt-level = "s"` on the `wasm-release` profile grew Main to 13 988 561 raw
  bytes. A smaller PNG level for the thumbnails would drop a deflate encoder, but it changes the
  bytes each thumbnail stores.

* **A budget or the Main ceiling rises only through a story of its own (`ARCH-095`).** The ceiling
  of Main rose twice in a row, to 2.73 MB and then 2.74 MB, each time inside the merge of a feature
  story. A raise needs a story row of the roadmap or of the journal that names the new figure and
  the cut tried first. The `lint` CI job runs `scripts/ceiling_raise.py`, which compares the Main
  ceiling and each budget with its value on `origin/main`. Lowering stays free, and a figure the
  report alone prints needs no row.
* **A rename and a new artefact are read too (`ARCH-095`).** A renamed artefact meets the figure
  of its old name, and a new artefact needs a story row that names it and its figure. The bullets
  below that name a raise still state the crate that grew and why.
* **Both ceilings went up on 2026-11-07**, to 3.13 MB for Main and 0.36 MB for Sync. No dead code
  grew, so no cut was found. The table below is `twiggy top` on a build that keeps the name
  section, from the 2026-10-20 ceiling commit `a70872374` to that day. A crate's raw growth is
  net of the code that moved out of `ambre-bus`.

| Instance | Crate that grew | Raw growth | Why |
|---|---|---|---|
| Main | `ambre-trame`, `ambre-toile`, `ambre-murmure`, `ambre-app`, `ambre-logic`, `ambre-chrome`, `ambre-prose` | +148 KB | The message vocabulary moved in from `ambre-bus`, and new features: the switchboard, the outbox, the line uids of Trame schema 2 |
| Main | `reactive_graph`, `tachys`, `leptos` | +59 KB | The new chrome views of those features |
| Main | `ambre-core` and `hashbrown` | +51 KB | The generic newtype families (`ambre-spec-newtypes.md`) build one copy of each function per marker, a hash table included |
| Main | `blake2` | +7 KB | The line uid of Trame schema 2 is a BLAKE2b hash, so the hash now links into Main |
| Sync | `ambre-core` | +19 KB | The generic newtype families, one copy per marker |
| Sync | `ambre-sync`, `serde`, `percent-encoding` | +11 KB | The percent-encoded query (`SYNC-179`) and a flattened token pair |
* **Main sat over its ceiling on 2026-11-08.** That day, `just size` read 3 136 988 bytes for
  Main and 354 035 for Sync. The features merged since 2026-11-07 grew Main by 8 814 bytes. One
  cut took 4 461 back: `ambre-toile` now names `roxmltree` 0.21, the version usvg 0.47 links,
  so the instance carries one copy of the parser. Main then read 3 132 527, still 2 527 over.
* **The ceiling of Main went up to 3.14 MB on 2026-11-08.** The growth is the features
  themselves: the HTML half of the clipboard write (`UI-THREAD-055`) and the formula bind of
  Trame (`TRAME-289`).
* **The ceiling of Main came down to 3.10 MB on 2026-11-08.** That day, `just size` read
  3 134 561 bytes for Main before the cut and 3 098 641 after it: 35 920 bytes less. Sync did not
  move, at 354 020.
* **The cut aligns parley on the font readers of krilla.** krilla 0.8.2 is the newest release, and
  it and subsetter 0.2.6 pin skrifa 0.42 and read-fonts 0.39. Parley went back from 0.12 to 0.10,
  the last release on the same pair, so Main links one copy of each reader. The 0.10 line breaker
  already sets each line's x offset and width, which `MURMURE-570` needs. Two bans of `deny.toml`
  keep a newer pair out of the lock file.
* **The cut costs one change of layout.** Parley 0.10 breaks a CR LF twice, so a CR LF that
  reaches the canvas draws one empty line more (`CANVAS-084`). Prose, Trame and the browser
  input turn a CR LF into an LF first, so only a peer or an imported file can bring one.
* **The ceiling of Main went up to 3.11 MB later on 2026-11-08.** Trame's own undo history took
  Main to 3 102 694 bytes, 2 694 over the ceiling of the cut. Each edit now records its inverse
  (`TRAME-286`). The growth is the feature itself, so the ceiling keeps about 7 KB of
  room above it instead of a few hundred bytes.
* **The converter module left Main on 2026-11-08.** The PDF writer and the CSV reader and writer
  moved into a third artefact. The Sync worker fetches it on the first import or export
  (`ambre-spec-architecture.md section 2`, the converter module). That day, `trunk build --release`
  then `scripts/wasm_size.py`, on the session container, read the figures below. The ceiling of
  Main came down to 2.96 MB.

| Artefact | Before | After | Change | Why |
|---|---|---|---|---|
| Main | 3 102 694 | 2 951 673 | -151 021 | `krilla`, its subsetter and the CSV crate left; the draw list recorder, the request types and the loader came in |
| Sync | 354 020 | 355 125 | +1 105 | the fetch of the module and its digest check |
| Converter module | -- | 419 304 | new | `krilla`, `csv`, `postcard`, `std` and the workspace types they read, built single-threaded |

* **The converter module, < 420 KB brotli, outside the first download.** A user fetches it on the
  first import or export, then the browser caches it for good under its digest. `wasm_size.py`
  holds its ceiling apart and never adds it to the first download. On 4G at 20 Mbit/s, 420 KB
  takes 0.17 s: the first export waits that long once. The split below replaced this row on
  2026-11-09.
* **The ceiling of Main came down to 2.72 MB on 2026-11-09**, with the split below.
* **The converters split by format family on 2026-11-09.** Each family is its own module, fetched
  on the first conversion of that family and checked against its own digest
  (`ambre-spec-architecture.md section 2`, the converter modules). Prose's Markdown and HTML
  readers and Toile's SVG reader left Main for their family. That day, `trunk build --release`
  then `scripts/wasm_size.py`, on the session container, read the figures below. The Main figure
  before is the same build on the parent commit.

| Artefact | Before | After | Change | Why |
|---|---|---|---|---|
| Main | 2 949 129 | 2 712 212 | -236 917 | `pulldown-cmark`, `html5ever`, `usvg` and `roxmltree` left; the trees the modules answer came in |
| Sync | 355 038 | 355 660 | +622 | one digest and one module name per family |
| First download | 3 304 167 | 3 067 872 | -236 295 | Main plus Sync |
| Converter module | 419 468 | -- | gone | split into the four modules below |
| Tables module | -- | 43 318 | new | `csv` |
| PDF module | -- | 412 507 | new | `krilla` and the draw list it replays |
| Markup module | -- | 204 276 | new | `pulldown-cmark` and `html5ever` |
| Images module | -- | 180 880 | new | `usvg` and `roxmltree` |

* **WebP joined the images module on 2026-11-09.** Toile reads a WebP picture through the module,
  dropped or inside an SVG file. It writes the pixels as PNG with the encoder Main already links.
  Main's own `image` line keeps PNG and JPEG alone. `scripts/converter_build.py` then the brotli of
  each module, on the session container, read the figures below.

| Images module | Brotli | Change | Why |
|---|---|---|---|
| Without WebP | 180 880 | -- | `usvg` and `roxmltree` |
| With `image` and its `webp` feature, answering PNG | 318 205 | +137 325 | the `image` decoding frame, its colour management and the PNG encoder came with the decoder: past the 300 KB budget |
| With `image-webp` alone, answering pixels | 220 913 | +40 033 | the same pure-Rust decoder the `webp` feature wraps, called directly. Kept |

* **The Office module joined on 2026-11-10, and Main kept its 2.72 MB ceiling.** The Word codec,
  the package layer `ambre-opc`, `zip` and `quick-xml` link into the module alone. The Word
  mapping runs there too, over Prose's intermediate form in the leaf crate `ambre-prose-form`.
  The form crosses as postcard bytes, so Main links its serde code and none of the mapping.
* **Main made room by sending Prose's other mappings to the markup module.** The Markdown reader
  and writer, with their mapping onto the form, left Main. So did the walk that reads the HTML
  half of a paste into the blocks a copy writes, with its style parser. Main keeps the import and
  export entries, the builder of the review a Word file carries, and the serde code of the form.
  `trunk build --release` then `scripts/wasm_size.py`, on the session container, read the figures
  below. The figure before is the same build of `origin/main`.

| Artefact | Before | After | Change | Why |
|---|---|---|---|---|
| Main | 2 716 043 | 2 713 117 | -2 926 | the Markdown and HTML-paste mappings left; the Word entries, the review builder and the form's serde code came in |
| Sync | 355 413 | 355 668 | +255 | one digest and one module name more |
| First download | 3 071 456 | 3 068 785 | -2 671 | Main plus Sync |
| Tables module | 43 565 | 43 993 | +428 | the new variants of the request and answer types |
| PDF module | 413 216 | 413 306 | +90 | the same |
| Markup module | 204 510 | 239 785 | +35 275 | the Markdown mapping, the HTML-paste walk, the form's serde code and the float parser the walk reads a style with |
| Images module | 220 949 | 221 239 | +290 | the new variants of the request and answer types |
| Office module | -- | 253 527 | new | `ambre-docx`, `ambre-opc`, `zip`, `quick-xml`, the Word mapping, and `jiff` with the IANA database a Word date is read under |

* **The xlsx mapping joined the Office module on 2026-11-10, and Main kept its 2.72 MB ceiling.**
  The Excel codec reads and writes in the module, and maps the model to and from Trame's form, the
  `Book` of `ambre-xlsx`. A style crosses as the bytes Trame stores, so Main decodes no Excel style.
  Main keeps the sliced import, the sort of each formula and the walk of the export.
* **Main made room by sharing two image paths.** Toile's picture thumbnail dropped `thumbnail`, 18 KB
  of code, for the RGBA resize Murmure's preview runs and the PNG encoder the WebP path runs. Eleven
  `sort` calls over values whose equal elements are identical became `sort_unstable`. `trunk build
  --release` then `scripts/wasm_size.py`, on the session container, read the figures below. The
  figure before is the same build of `origin/main`.

| Artefact | Before | After | Change | Why |
|---|---|---|---|---|
| Main | 2 716 508 | 2 718 808 | +2 300 | the xlsx import and export entries, the form's serde code and the hidden sheets came in; the thumbnail resize and eleven stable sorts left |
| Office module | 253 731 | 321 908 | +68 177 | `ambre-xlsx` with its codec, and the map between the model and Trame's form |
| Main, after the merge of the call client | 2 725 968 | 2 727 284 | +1 316 | the same change over `origin/main` at `ba6d544`, against its 2.73 MB ceiling |

* **The PowerPoint writer joined the Office module on 2026-11-11, and Main shrank.** The module
  writes the deck Toile maps, and the deck crosses as postcard bytes, so no other module links its
  serde code. The board walk, the map and the deck's serde code came into Main.
* **Main paid for them with its log stack.** A dedicated subscriber, `ambre-app/src/console_trace.rs`,
  replaced the `tracing-subscriber` registry and the `tracing-wasm` layer: the same filter and
  the same console line. Every call site stays: the cut of the call sites is still out, as the
  table of compile-time cuts below states.
* **The method.** `trunk` was absent from the session container. `cargo build --profile
  wasm-release` of each artefact, `wasm-bindgen` 0.2.122 on Main, then brotli at quality 11 read
  the figures below. The figure before is the same build of `origin/main`. This build of
  `origin/main` at `3dc915c` reads Main at 2 728 222, where `just size` read 2 727 621. At
  `fb8ac9e`, it reads 2 733 129: past the ceiling before this change.

| Artefact | Before | After | Change | Why |
|---|---|---|---|---|
| Main, PPTX export wired, over `3dc915c` | 2 728 222 | 2 733 399 | +5 177 | the board walk, the map, the deck's serde code, the menu entry and the command |
| Main, with the dedicated subscriber, over `fb8ac9e` | 2 733 129 | 2 730 874 | -2 255 | the PPTX export came in; `tracing-subscriber`, `tracing-wasm`, `sharded-slab` and `thread_local` left |
| Tables module | 44 155 | 44 184 | +29 | the new variant of the request |
| PDF module | 413 257 | 413 029 | -228 | the same |
| Markup module | 239 949 | 240 360 | +411 | the same |
| Images module | 221 529 | 221 655 | +126 | the same |
| Office module | 321 822 | 332 922 | +11 100 | the PowerPoint writer of `ambre-pptx` and the deck's serde code |

* **The OpenDocument text codec joined the Office module on 2026-11-11, and Main kept its
  ceiling.** `ambre-odt` reads and writes an `.odt` onto the Word model. So it adds no mapping, and
  shares the zip, the XML parser and the Word mapping of the module. Main gains three palette
  entries and the request variants.
* **The method.** `trunk build --release` then `scripts/wasm_size.py`, on the
  session container, read the figures below. The figure before is the same build of `8211e1c`,
  the OpenDocument spreadsheet merged and the text codec not wired. The Office ceiling rises to
  400 KB, the next 10 KB above the figure, the spreadsheet codec included.

| Artefact | Before | After | Change | Why |
|---|---|---|---|---|
| Main, raw wasm, over `8211e1c` | 10 457 687 | 10 458 140 | +453 | the import, the export and the reviewed export entries, and the two request variants |
| Main, brotli, over `8211e1c` | 2 734 704 | 2 735 398 | +694 | the same |
| Office module, brotli, over `8211e1c` | 363 319 | 392 417 | +29 098 | `ambre-odt`: its reader, its writer and its XML tree over the shared package |

* **The subscriber took contract rows on 2026-11-11, and lost its timing code in a release.** The
  variant of a debug build exists in a debug binary alone, so a release links no timing mark
  (`ARCH-092`). A span prints a line that refuses it (`ARCH-093`). `trunk build --release` then
  `scripts/wasm_size.py`, on the session container, read the figures below.
* **Brotli at quality 11 is not monotonic on Main.** A smaller raw wasm can compress larger, by
  several hundred bytes. The raw figure is the one a change controls.

| Artefact | Before | After | Change | Why |
|---|---|---|---|---|
| Main, raw wasm, over `2fc5618` | 10 441 439 | 10 441 090 | -349 | the timing code left the release; the line of a refused span came in |
| Main, brotli, over `2fc5618` | 2 730 026 | 2 730 455 | +429 | the same change; the figure before is already 26 bytes past the ceiling |

* **The OpenDocument spreadsheet codec joined the Office module on 2026-11-11, and Main kept its
  ceiling.** The codec, its formula translation and its number styles run in the module alone, over
  the zip and XML readers it already linked. Main gained the two commands, the two menu entries and
  the format names. The method is `trunk build --release` and `scripts/wasm_size.py`, on the branch
  and on `origin/main` at `f498f34`.

| Artefact | Before | After | Change | Why |
|---|---|---|---|---|
| Main | 2 734 840 | 2 735 238 | +398 | the OpenDocument import and export commands, the menu entries and the format names |
| Office module | 332 922 | 363 195 | +30 273 | the OpenDocument codec of `ambre-xlsx`, its formula translation and its number styles, and the two conversions |

* **The PowerPoint reader joined the Office module on 2026-11-14, past its raw ceiling.** The reader
  of `ambre-pptx` flattens a deck in the module. `zune-jpeg` decodes the thumbnail of each JPEG
  picture there, since Main links no JPEG decoder. The brotli figure stays far under the 900 KB
  budget. The raw figure passes the 1 480 000 ceiling, which rises to 1 660 000 through its own story row.
* **The method.** `cargo build --profile wasm-release` of the office family, as
  `scripts/converter_build.py` runs it, then brotli at quality 11, on the session container. The
  figure before is the same build of `4691a55`. The cut tried first left the JPEG decode out.

| Artefact | Before | After | Change | Why |
|---|---|---|---|---|
| Office module, raw, over `4691a55` | 1 456 192 | 1 654 287 | +198 095 | the reader, its XML tree and its style chain; `zune-jpeg` and the thumbnail decode |
| Office module, brotli, over `4691a55` | 393 808 | 442 630 | +48 822 | the same |
| Office module, raw, without the JPEG decode | 1 456 192 | 1 528 559 | +72 367 | the reader alone: the cut tried first, still past the ceiling |

* **One budget per converter module.** A row below is the budget of one module: what its family
  may weigh with the formats the roadmap announces in it, never today's figure. `wasm_size.py`
  holds each module to its brotli budget alone, and adds none to the first download. A budget
  rises through a story row (`ARCH-095`), with the crate named here. On 4G at 20 Mbit/s, the
  largest budget, 900 KB, takes 0.36 s once.

| Module | Budget, brotli | Budget on 4G at 20 Mbit/s | Measured 2026-11-15 | Formats today | Formats the roadmap announces | Method |
|---|---|---|---|---|---|---|
| Tables | < 100 KB | 0.04 s | 43 595 | CSV, read and write | TSV; xlsx and ODS live in the Office family | `scripts/wasm_size.py`, run by `just size` |
| PDF | < 600 KB | 0.24 s | 425 324 | PDF, write | a selectable text layer, the Prose and Trame exports through the same writer | `scripts/wasm_size.py`, run by `just size` |
| Markup | < 300 KB | 0.12 s | 246 446 | Markdown and HTML, read and write; HTML, read for a paste | -- | `scripts/wasm_size.py`, run by `just size` |
| Images | < 300 KB | 0.12 s | 286 364 | SVG, WebP, JPEG, PNG and GIF, read | -- | `scripts/wasm_size.py`, run by `just size` |
| Office | < 900 KB | 0.36 s | 394 037 | DOCX, xlsx, ODS and ODT, read and write; PPTX, read and write | ODP, which joins this module: one ZIP reader and one XML parser for every office codec | `scripts/wasm_size.py`, run by `just size` |
| Versions | < 700 KB | 0.28 s | to read | a document at an earlier version, read | -- | `scripts/wasm_size.py`, run by `just size` |

* **The call worker joined on 2026-11-10, as a third artefact outside the first download.** The
  page spawns it on a join, and the browser fetches it then, once. It seals and opens the chunks of
  a call, so it links the chunk seal of `ambre-crypto` and no socket. That day, `trunk build
  --release` then `scripts/wasm_size.py`, on the session container, read the figures below. The
  figure before is the same build on the parent commit `fc030fb`. Sync already read 8 455 bytes over
  its ceiling there: the key flow of a call, merged without a new ceiling.
* **The ceilings rose with it.** Main rose to 2.73 MB and Sync to 0.38 MB. The growth of each is
  the feature itself, so each ceiling keeps under 10 KB of room above its figure.

| Artefact | Before | After | Change | Why |
|---|---|---|---|---|
| Main | 2 718 471 | 2 726 278 | +7 807 | the call client of the UI thread, the WebRTC bindings of `web-sys`, and the envelopes of a call in `ambre-bus` |
| Sync | 368 455 | 370 383 | +1 928 | the join command, the `meta` read of the channel and the port of the call worker |
| Call worker | -- | 35 300 | new | the chunk seal and open of `ambre-crypto`, ChaCha20-Poly1305 and HKDF-SHA256 |

| Artefact | Budget, brotli | Budget on 4G at 20 Mbit/s | Measured 2026-11-15 | Carries today | Method |
|---|---|---|---|---|---|
| Call worker | < 100 KB | 0.04 s | 37 181 | the audio of a call | `scripts/wasm_size.py`, run by `just size` |

* **The call controls joined Main on 2026-11-11, and its ceiling rose to 2.74 MB.** The call
  button, mute and hang up live in the header (`ambre-app/src/shell/call_bar/controls.rs`), with three
  `icondata` icons and the refusal of a microphone. On the session container, `trunk build
  --release` then `scripts/wasm_size.py` read the figures below. The figure before is the same
  build on `8f4b5ec`, which already read past the ceiling of 2.73 MB on that container. The growth
  is the feature itself, so the ceiling keeps under 10 KB of room above it.

| Artefact | Before | After | Change | Why |
|---|---|---|---|---|
| Main | 2 732 285 | 2 736 131 | +3 846 | three inlined SVG icons, the call bar view, the call controls of `ambre-murmure`, the refusal and mute paths |

* **Main took three cuts on 2026-11-11, and kept its 2.74 MB ceiling.** No behaviour changed, and
  each cut removes code that another path already links:
  * A Murmure draft row decodes through the slice reader of `serde_json`. The JSON update of a
    delta already links that reader, so the `str` reader left.
  * The `wasm-release` profile sets `trim-paths`. A panic location keeps its file and its line,
    and its path starts at the crate, without the registry path of the build machine. The
    `location-detail` cut, left out below, drops the location itself.
  * The callers of one sort order share one comparator, in `ambre_core::order` when two crates
    share it. The standard sort links one copy per comparator, and a copy weighs about 3.5 KB.
* **The method.** `trunk build --release` on the session container read the figures below. The
  first two rows build over `fb2533c`, the third over the merge of `origin/main` at `e5d3f19`.
  That commit alone reads 10 456 635 raw and 2 733 984 brotli.

| Artefact | Before | After | Change, raw | Change, brotli | Why |
|---|---|---|---|---|---|
| Main, the draft row | 10 441 141 raw, 2 730 732 brotli | 10 432 619 raw, 2 729 883 brotli | -8 522 | -849 | the `str` reader of `serde_json` left |
| Main, `trim-paths` | 10 432 619 raw, 2 729 883 brotli | 10 406 238 raw, 2 728 772 brotli | -26 381 | -1 111 | 651 paths of the registry and the toolchain left the panic locations |
| Main, the shared sorts | 10 421 819 raw, 2 733 612 brotli | 10 403 493 raw, 2 732 720 brotli | -18 326 | -892 | the duplicate copies of the standard sort left |
| Sync, `trim-paths` | 374 785 | 374 593 | -- | -192 | the same paths |

* **Brotli on Main moves by 850 bytes when the code does not.** On 2026-11-11, the session
  container built the head of the three cuts four more times with `trunk build --release`. One
  build followed `cargo clean -p ambre-app`. Three builds each changed one letter of one log text,
  at the same length. The raw wasm read from 10 403 458 to 10 403 521 bytes. The brotli read from
  2 732 378 to 2 733 228.
* **The same source does not give the same bytes twice.** The clean rebuild read 28 raw bytes and
  405 brotli bytes more than the first build of the head.
* **So a cut under about 1 KB of brotli cannot be read on one build.** The raw figure is the one a
  change controls. The whole wasm compresses to 26% of its raw size. The three cuts above removed
  code that repeats other code, and their brotli gain was 4% to 10% of their raw gain.

* **The device choice of a call joined Main on 2026-11-11, and its ceiling rose to 2.755 MB.** The
  device panel of the call bar, the change of device in `ambre-app/src/call/session.rs` and the
  `MediaDeviceInfo` bindings of `web-sys` came in. On the session container, `trunk build
  --release` then `scripts/wasm_size.py` read the figures below. The figure before is the same
  build on `54ee84e`. The growth is the feature itself, so the ceiling keeps under 10 KB of room
  above it.

| Artefact | Before | After | Change | Why |
|---|---|---|---|---|
| Main | 2 734 988 | 2 746 974 | +11 986 | the device panel, its two views and its selects; `enumerateDevices`, `replaceTrack`, `setSinkId` and the `devicechange` and `ended` listeners; the `MediaDeviceInfo`, `MediaDeviceKind` and `MediaStreamTrackState` bindings |

* **The ceilings moved to raw bytes on 2026-11-11.** Each ceiling is the raw figure rounded up to
  the next multiple of 10 000. When that leaves under 1 000 bytes of room, it takes the next one.
  That is the rule of the brotli ceilings, with a floor above the 63-byte noise band. The cut is
  not applicable: the change is one of unit, and no code moved. `trunk build --release` then
  `scripts/wasm_size.py`, on the session container, read the figures below on `origin/main` at
  `e3d6557`.

| Artefact | Raw | Raw ceiling | Brotli | Brotli ceiling before |
|---|---|---|---|---|
| Main | 10 463 059 | 10 470 000 | 2 745 742 | 2 755 000 |
| Sync | 1 300 477 | 1 310 000 | 374 853 | 380 000 |
| Tables module | 121 651 | 130 000 | 44 171 | 50 000 |
| PDF module | 1 785 317 | 1 790 000 | 413 058 | 420 000 |
| Markup module | 842 826 | 850 000 | 240 184 | 250 000 |
| Images module | 685 735 | 690 000 | 221 650 | 230 000 |
| Office module | 1 471 463 | 1 480 000 | 392 700 | 400 000 |
| Call worker | 100 164 | 110 000 | 35 285 | 40 000 |

* **The volumes of a call joined Main on 2026-11-11, and its ceiling rose to 10 510 000 raw
  bytes.** The `ambre-app` crate grew by the volumes panel of the call bar and the slot and gain
  paths of `ambre-app/src/call/session.rs`. The Web Audio graph of the gain and its `web-sys` bindings
  came with them. The
  `ambre-murmure` crate added the playout model and the codec of the stored volumes. Five cuts
  came first, each read by `trunk build --release` then `scripts/wasm_size.py` on the session
  container. The figure before is `origin/main` at `9fb2de9` on that container.

| Build | Main raw | Change | What |
|---|---|---|---|
| `origin/main` at `9fb2de9` | 10 463 056 | -- | before the story |
| the story, before any cut | 10 530 694 | +67 638 | the panel, the slots, the graph |
| cut 1: one slider component for the volumes and the gain, and one boxed call of the debouncer | 10 527 808 | -2 886 | kept |
| cut 2: vectors in place of the maps of the playout and the stored volumes | 10 516 864 | -10 944 | kept |
| cut 3: a text codec of its own for the stored volumes and gain, in place of JSON | 10 506 175 | -10 689 | kept |
| cut 4: the panel reads the signals of the call client, with no conversion to a `Signal` | 10 498 817 | -7 358 | kept |
| cut 5: plain functions in place of the two components | 10 498 585 | -232 | dropped, within the noise |
| cut 6: no read of the state of the audio context | 10 501 561 | +2 744 | dropped, it grew |
| kept, with the props of the slider typed | 10 498 785 | +35 729 | the ceiling rounds it up, with 1 215 bytes of room |
| merged on `main` after the undo bytecode park | 10 501 646 | +2 861 | the two stories together pass 10 500 000, so the ceiling rounds up to 10 510 000, with 8 354 bytes of room |

* **The pin moved to `nightly-2026-11-11` on 2026-11-11, and no ceiling moved.** The code is the
  same on both sides: the compiler alone changed, with one linker flag the threads transform needs
  (`__heap_base`). On the session container, `trunk build --release` then `scripts/wasm_size.py`
  read the figures below. The figure before is the same build on `origin/main` at `92b145e`, on
  `nightly-2026-03-29`.

| Artefact | Raw before | Raw after | Raw change | Brotli before | Brotli after |
|---|---|---|---|---|---|
| Main | 10 463 133 | 10 301 007 | -162 126 | 2 746 229 | 2 725 270 |
| Sync | 1 300 477 | 1 281 819 | -18 658 | 374 853 | 371 740 |
| Tables module | 121 651 | 122 795 | +1 144 | 44 171 | 44 690 |
| PDF module | 1 785 317 | 1 772 785 | -12 532 | 413 058 | 412 148 |
| Markup module | 842 826 | 836 108 | -6 718 | 240 184 | 238 734 |
| Images module | 685 735 | 684 474 | -1 261 | 221 650 | 221 888 |
| Office module | 1 471 463 | 1 448 409 | -23 054 | 392 700 | 392 154 |
| Call worker | 100 164 | 101 244 | +1 080 | 35 285 | 35 442 |

  The first download reads 3 097 010 brotli after, against 3 121 082 before.

* **The HTML import and export joined the markup module on 2026-11-12, and its ceiling rose to
  860 000 raw bytes.** The module now reads a whole document through the walk a paste runs, and
  writes the intermediate form as a standalone HTML document
  (`4-Prose/features/ambre-spec-prose-import-export.md section 3`). Both live in `ambre-convert`,
  with the look the form carries in `ambre-prose-form`. One cut came first: the writer spells a
  colour and a size with the walk's own helpers, so it adds no formatter of its own. The build
  is `scripts/converter_build.py`'s command for the markup family, on the session container. The
  figure before is the same build of `origin/main` at `b856771`.

| Build | Raw | Change | Brotli | What |
|---|---|---|---|---|
| `origin/main` at `b856771` | 836 108 | -- | 238 734 | before the story |
| the story, before the cut | 856 989 | +20 881 | -- | the document walk and its report, the list nesting, the writer, the look's serde code |
| the cut: the writer spells a colour and a size with the walk's helpers | 856 687 | -302 | 244 354 | kept; the ceiling rounds it up to 860 000, with 3 313 bytes of room |

* **Prose pictures raised three module ceilings on 2026-11-13.** The PDF module embeds a picture
  as its stored file, and krilla's `raster-images` decodes a PNG and reads a JPEG header there
  (`4-Prose/features/ambre-spec-prose-images.md section 3`). Each module also decodes the request
  types it shares with the others, and the recorded document gained an encoded picture. So the
  markup and images modules grew with its serde code, and with that of the picture of the form.

  The markup module also writes a picture as a `data:` address. Main took a cut first: the decode
  scales and turns RGB and RGBA samples alone, rather than every kind `DynamicImage` holds. The
  builds are `just size` on the session container.

| Artefact | Ceiling before | Raw after | Ceiling after | What |
|---|---|---|---|---|
| Main, before the cut | 10 510 000 | 10 531 471 | -- | the picture engine, its decode, scale and turn over every sample kind |
| Main, after the cut | 10 510 000 | 10 496 125 | 10 510 000 | kept: under its ceiling |
| PDF module | 1 790 000 | 1 823 919 | 1 830 000 | the PNG decode and the JPEG header reader of krilla, and the encoded picture |
| Markup module | 860 000 | 868 514 | 870 000 | the picture of the form, its `data:` address and the encoded picture's serde code |
| Images module | 690 000 | 691 281 | 700 000 | the serde code of the shared request types |

  A cut of the PDF growth was weighed and refused: a PNG decoded on the Logic thread. Printing its
  samples holds every picture of the file decoded until the file is written.

* **The JPEG decoder left Main on 2026-11-13.** Main linked `zune-jpeg` and the JPEG glue of
  `image` for three decodes: a Prose picture, a Toile drop and a Murmure preview. The images module
  now runs `zune-jpeg` on the converter thread, with a scale and a turn of its own
  (`ambre-spec-architecture.md section 2`, the converter thread). Main keeps the PNG decoder, which
  the encoder of the picture paths shares, and reads a JPEG header alone. The request type joined
  every module's serde code, so the Tables module grew too. The builds are `just size` on the
  session container; the figure before is the Main after the cut of the Images story above.

| Artefact | Ceiling before | Raw after | Ceiling after | What |
|---|---|---|---|---|
| Main | 10 510 000 | 10 388 763 | 10 390 000 | lowered by 120 000: `zune-jpeg` and the JPEG glue of `image` left, 107 362 bytes below 10 496 125 |
| Images module | 700 000 | 823 444 | 830 000 | `zune-jpeg`, the scale and the turn, and the request type |
| Tables module | 130 000 | 130 390 | 140 000 | the serde code of the new request type, which every module decodes |

  The cut tried first for the images module was the decoder without the `image` crate around it.
  That crate adds about 98 KB of brotli to a module, measured for WebP on 2026-11-09. It adds no
  pixel, so the module calls `zune-jpeg` directly.

  A cut of the Tables growth was weighed and refused. The request could cross as bytes that the
  images module alone decodes. That saves under 400 bytes, and costs an encode on the Logic thread
  for each picture. The Tables brotli, 46 277, sits under its budget.


* **The PNG and GIF decoders joined the images module on 2026-11-15.** A Prose picture and a
  Murmure preview decode on the converter thread in every format (`ARCH-116`). The module runs
  `png` and `gif` directly, with the scale and the turn of the JPEG decode. Main dropped the GIF
  decoder and the decode paths of `image`, to 10 401 873 raw bytes from 10 433 278. The images
  module grew to 934 412 raw bytes, with no raw ceiling to hold it. Its brotli, 286 364 bytes,
  stays under the budget of 300 000.
* **Screen sharing joined Main on 2026-11-14, and its ceiling rose to 10 410 000 raw bytes.**
  The `ambre-app` crate grew by the share of `ambre-app/src/call/session.rs`. It holds the capture, the
  screen sender and its single encoding, the offer that adds it, and the take-over. The
  `ambre-murmure` crate added the share button and its refusals. The `getDisplayMedia` and
  `RTCRtpSender` bindings of `web-sys` came with them. The builds are `just size` on the session
  container; the figure before is Main after the JPEG decoder left it, above.

| Build | Main raw | Change | What |
|---|---|---|---|
| `origin/main` at `3c03d56d` | 10 388 763 | -- | before the story |
| the story, merged | 10 401 951 | +13 188 | the capture, the screen sender, the offer and the take-over |
| the cut: one helper calls each JavaScript method in place of the typed bindings | -- | +2 015 | dropped, it grew; read on the story's branch before the merge |

  The growth is the feature itself, so the ceiling rounds the merged figure up to 10 410 000,
  with 8 049 bytes of room. The first download, 3 127 784 bytes of brotli, sits under its budget.

* **Two PDF exports took Main over its ceiling on 2026-11-14, and the ceiling rose to 10 470 000
  raw bytes on 2026-11-15.** The `size` CI job read 10 406 422 bytes on `fc5d798e`, the last
  green run. The crates that grew come from `twiggy top` on builds that keep the name section,
  one per step, on the session container. Each figure is the code of the crate, the name
  section left out.
  * Four stories, `fc5d798e` to `2ca71ef1`: the font, Prose import, converter trap and signed
    exchange keys. `ambre-logic` +4 833 bytes, `core` +1 855, `ambre-prose` +1 039, `hashbrown`
    +689. The one copy of each font face and the send window live on the Logic thread.
  * The sheet PDF export, `a95515c3`: `ambre-logic` +13 298, where the print walk of
    `ambre-trame` inlines into `run_trame_print`. `core` +7 151, of which a stable sort of the
    printed cells weighs 4 551. `ambre-trame` +5 479 and `alloc` +1 235.
  * The deck export off the board's pass, `51bd2384`: `ambre-logic` +2 427 and `hashbrown`
    +359. The page loop moved out of `run_conversion` into `resume_deck_export`.

  Four cuts came first. The builds are `just size` on the session container; the figure before
  is `origin/main` at `df6196a3` on that container.

| Build | Main raw | Change | What |
|---|---|---|---|
| `origin/main` at `df6196a3` | 10 446 744 | -- | before the story |
| cuts 1 and 2: the printed cells of a sheet page and the marks of a Prose run fill their map one insert at a time, in place of a `collect` that sorts the pairs first | 10 437 193 | -9 551 | kept |
| cuts 3 and 4: `ambre_core::order` sorts by an identifier, or by a key then an identifier, over the keys and their places. Seven callers in Prose, Toile and Murmure share one copy of the sort in place of one copy each | 10 423 590 | -13 603 | kept |
| merged on `main` at `7acf751d` after the launcher list, the script policy, the passphrase floor and the lazy converter spawn | 10 433 009 | +9 419 | under the ceiling, with 36 991 bytes of room |

  The growth left is the two exports themselves. The ceiling holds 40 000 bytes of room above
  10 423 590 for the stories that wait to merge. It rounds up to 10 470 000. The first
  download, 3 146 335 bytes of brotli before the cuts, sits under its budget.

* **The boards module joined on 2026-11-15, under a ceiling of 160 000 raw bytes.** It reads a
  Figma or a Miro export into a board that Toile maps
  (`3-Toile/features/ambre-spec-toile-import-export.md section 3`). The reader first ran in the
  images module, which it took past its ceiling of 830 000. The cut tried first was a JSON reader
  of the module's own in place of `serde_json`. It left the images module at 851 186, so the reader
  moved to a family of its own. The builds are `scripts/converter_build.py` on the session
  container; the figure before is `origin/main` at `6cb1ba6` on that container.

| Build | Images raw | Boards raw | What |
|---|---|---|---|
| `origin/main` at `6cb1ba6` | 813 828 | -- | before the story |
| the reader in the images module, over `serde_json` | 870 421 | -- | the reader over `serde_json::Value`, and the board in every module's answer type |
| the cut: a JSON reader of the module's own, and the board as bytes | 851 186 | -- | still past the ceiling of the images module |
| the reader in the boards module | 813 966 | 149 883 | kept; the boards ceiling rounds up to 160 000, as 150 000 would leave under 1 000 bytes of room |

  The boards module holds a brotli budget of 100 000, as the Tables module does. The images module
  keeps its ceiling, and grows by the 138 bytes of the new request variant.

* **Where the weight sits.** The table below splits the Main instance by
  subsystem, from `twiggy top` on a build that keeps the name section, on 2026-11-08 before the
  cut. The brotli column is an estimate: each part takes the ratio of the whole, 0.228. The
  parts that only an application needs weigh about 0.84 MB of brotli. Splitting them out would
  not have reached the old 2 MB budget: the shared part alone weighs about 2.3 MB.

| Part | Raw | Brotli, estimated | What it is |
|---|---|---|---|
| Data segments, glue, `core`, `alloc` and the generic code no crate names | 3 068 KB | ~700 KB | Shared, and not split by the measure |
| GPU | 1 635 KB | ~373 KB | `naga`, `wgpu-core` and `wgpu-hal`, needed by the WebGL2 backend |
| CRDT | 1 585 KB | ~361 KB | `loro` and its crates |
| Shared Ambre crates | 1 471 KB | ~335 KB | `ambre-app`, `ambre-logic`, `ambre-core`, `ambre-bus`, `ambre-canvas`, `ambre-chrome` |
| UI | 1 170 KB | ~267 KB | `leptos`, `tachys`, `reactive_graph` |
| Text | 1 126 KB | ~257 KB | `parley`, `swash`, `skrifa`, `read-fonts`, `harfrust`, `zeno` |
| PDF writer | 968 KB | ~221 KB | `krilla` and the second copy of `skrifa` and `read-fonts` it links, older than `parley`'s. The 2026-11-08 cut removed that copy |
| Toile | 849 KB | ~194 KB | `ambre-toile`, `usvg`, `roxmltree`, `i_overlay` |
| Prose | 664 KB | ~151 KB | `ambre-prose`, `html5ever`, `pulldown-cmark` |
| Trame | 541 KB | ~123 KB | `ambre-trame`, `petgraph` |
| Murmure | 352 KB | ~80 KB | `ambre-murmure` |
| Picture codecs | 296 KB | ~67 KB | `image`, `png`, `zune-jpeg`, `gif` |

* **Four compile-time cuts were measured on 2026-11-08 and left out.** Each figure is the brotli
  size of Main against the same build without the cut.

| Cut | Main | Why it stays out |
|---|---|---|
| `-Z location-detail=none` in the `wasm-release` profile | -75 697, and -8 709 on Sync | The primitive gate refuses a `-Z` flag in a rustflags list (`ARCH-033`) |
| `-Z fmt-debug=shallow` | -51 777 | Every `Debug` output loses its fields, the logs included, and `ARCH-033` refuses it too |
| `panic_immediate_abort` in `build-std-features` | not built | The panic loses the message that the fatal screen shows |
| `log` and `tracing` call sites removed in a release | -1 590 | No logger reads them, so they cost nothing at run time, and the gain is too small for a new dependency |

* **wasm-opt stays off.** Binaryen 124 takes 7% off the raw Main wasm, and the result compresses
  0.8% worse, in gzip and in brotli alike. The download is the budget, so the pass costs.

| Contribution | Estimated raw | Notes |
|---|---|---|
| `usvg` plus `lyon` (build-time icons) | ~80 KB | Icon pipeline, precompiled vertex buffers |
| `swash` | ~120 KB | Glyph rasterization |
| Fonts (Noto Sans plus Mono) | 0 KB binary | ~600 KB fetched and HTTP-cached: Regular plus Bold, Latin, Cyrillic, Greek |
| Icon atlas blob (vertex buffers) | < 200 KB | ~500 tessellated icons |
| `image` (PNG, JPEG, WebP, GIF) | ~60 KB | Feature-flagged, only the activated decoders |
| `ambre-sync` logic | ~50 KB | Excluding its dependencies |
| RustCrypto (chacha20, ed25519, blake2, hmac, argon2) | ~140 KB | Shared with `ambre-crypto`; Argon2 is there for login, and for a passphrase-sealed file, which reuses the same work factor rather than adding a second one (`ambre-spec-docfile.md`) |
| `ruzstd` (compression and decompression) | ~80 KB | |
| `gloo-net` (websocket and http) | ~40 KB | |
| `postcard` | ~15 KB | Shared |
| **`ambre-sync` total** | **~325 KB raw** | Shared dependencies deduplicate in the final binary |

* **The strength floor joined Sync on 2026-11-14, and Sync kept its ceiling of 1.31 MB raw.** The
  estimator of `ZK-035` runs in the Sync worker alone, on ASCII classes, so it links no Unicode
  table of the standard library. On the session container, `just size` read the figures below. The
  figure before is the same recipe on `origin/main` at `367b010`. Two cuts made the room: the
  estimator walks its runs in place, and it dropped the search for a unit the whole text repeats.
  Sync now sits 109 raw bytes under its ceiling.

| Artefact | Before | After | Change | Why |
|---|---|---|---|---|
| Sync, raw wasm | 1 303 731 | 1 309 891 | +6 160 | the estimator, its list of common passwords and its rows, and the refusal of a setup |

* **Two cuts took Sync to 1 257 356 raw bytes on 2026-11-15, and its ceiling fell to 1 270 000.**
  Sync read 1 315 088 bytes on `origin/main` at `6cb1ba6`, over its ceiling of 1 310 000. The
  ceiling had risen to 1 325 000 with no cut. `twiggy top` on a build that keeps the name section
  found two crates that a small call pulled in whole. The builds are `just size` on the session
  container.
  * The key fingerprint called the generic encoder of `data-encoding`: 18 611 bytes of code for
    20 bytes of base32. A hand-written encoder of RFC 4648 replaces it, and a property test holds
    it to the reference encoder.
  * The bounded zstd read went through the `std::io::Read` adapter of ruzstd. The adapter boxes
    each decoder error into an `io::Error`, which links the `Display` and `Debug` of every ruzstd
    error and the `io::Error` machinery. The read drops the error anyway. It now drives the frame
    decoder one block at a time, under the same ceiling.

| Build | Sync raw | Change | What |
|---|---|---|---|
| `origin/main` at `6cb1ba6` | 1 315 088 | -- | before the story |
| cut 1: the fingerprint spells its base32 by hand | 1 294 551 | -20 537 | kept |
| cut 2: the zstd read runs the frame decoder with no `Read` adapter | 1 257 356 | -37 195 | kept |
| cut 3: an empty struct in place of `json!({})` for the lease bodies | 1 295 082 | +531 | dropped, it grew; read after cut 1 |

  The inviter pin adds 3 331 bytes and waits to merge, so the figure to round is 1 260 687. The
  ceiling rounds it up to 1 270 000, with 9 313 bytes of room once the pin lands. Main and the
  converter modules hold their figures, and the call worker reads 77 bytes less. The first
  download reads 3 138 616 bytes of brotli.
* **Five cuts took Sync to 1 267 331 raw bytes on 2026-11-17, and a gate holds its ceiling.** Sync
  read 1 363 513 bytes over `claude/batch-merge` at `041e88f`, 93 513 over its ceiling of
  1 270 000. No script held that ceiling, so no build failed. `twiggy` compared a build of the crate
  alone that keeps the name section with the same build at `6fe7e50`. It found about 100 KB of
  code spread over the features of two days, and no crate pulled in whole. So each cut removes a
  copy that the code made per call site or per type, and the worker keeps every feature:
  1. The 227 `tracing` messages of the crate reach `tracing` through one call per level
     (`crates/ambre-sync/src/log.rs`). Each macro wrote a static callsite. The level, the text
     and the source line of each message stay.
  2. `spawn_local` takes a boxed future, so its scheduler links once and not once per task type.
  3. The JSON encode and decode of a REST body keep the serde call alone generic. The error
     mapping links once.
  4. The socket of the SFU reads its JSON through the slice reader of the REST answers. A second
     reader linked a second copy of the parser.
  5. Three stable sorts call the shared sorts of `ambre_core::order`.
* **`scripts/wasm_size.py` holds the raw ceiling of Sync since 2026-11-17 (`ARCH-096`).** The
  brotli budget of the first download holds about 770 KB of room, so it could not see Sync grow.
  The figures are `trunk build --release`, then `scripts/wasm_size.py`, on the session container.
  The two cuts dropped below were measured on the build of the crate alone, in code bytes.

| Build | Sync raw | Change | Verdict |
|---|---|---|---|
| `claude/batch-merge` at `041e88f` | 1 363 513 | -- | before the story |
| cuts 1 to 4 | 1 269 441 | -94 072 | kept |
| cut 5: the shared sorts | 1 267 331 | -2 110 | kept |
| each REST body decoded through a `serde_json::Value` | about -5 000 | -- | dropped: it builds a tree for each answer, and the error loses its line and column |
| a subscriber of the crate in place of `tracing-wasm` | about -18 000 | -- | not built: the marks of each log in the performance panel would go |

* **One cut took Sync to 1 292 682 raw bytes on 2026-11-20, and its ceiling fell to 1 320 000.**
  The security wave W10 put Sync at 1 320 706 raw bytes in CI on 2026-11-20, before its last
  merges. The ceiling rose to 1 350 000 with no cut. `twiggy` compared a build of the crate alone
  that keeps the name section with the same build at `76876c9`, before the wave. The wave spread
  about 55 KB of code over some 500 items, its own features, and no crate came in whole.
  * The cut kept is the log stack. The worker hands each message to `console.log` and to the
    performance profile itself (`ambre-spec-sync.md`, `SYNC-305`). Each log keeps its mark and its
    measure in the profile, the loss that kept the cut out on 2026-11-17. `tracing`,
    `tracing-subscriber`, `sharded-slab`, `thread_local` and `tracing-wasm` leave the worker.
  * No budget of section 1 and no security check moves. The level of `curve25519-dalek` stays 3.
* **The method.** The first and last rows are `trunk build --release`, then
  `scripts/wasm_size.py`, on the session container. The tries are
  `cargo build --profile wasm-release -p ambre-sync`, then `wasm-bindgen` 0.2.122 with
  `--target no-modules`, on the same container: 1 338 875 bytes before the story by that build.

| Build | Sync raw | Change | Verdict |
|---|---|---|---|
| `ccr-cd7c4606-wmq4hy` at `aed75fc`, by `just size` | 1 339 579 | -- | before the story; 405 788 brotli |
| the hash tables through `ambre_core::hash`, foldhash under the key of the process | 1 342 109 | +3 234 | dropped, it grew |
| the std hash tables behind one SipHash hasher out of line | 1 338 521 | -354 | dropped: the probe code of each table is the weight, not the hash |
| the log reaches the browser with no `tracing` | 1 291 984 | -46 891 | kept |
| the kept cut, by `just size` | 1 292 682 | -46 897 | 391 333 brotli; the ceiling is 2 % above it, rounded up to 10 000 |

  The ceiling holds 27 318 bytes of room. Main and the converter modules hold their figures. The
  first download reads 3 180 948 bytes of brotli, against 3 195 403 before.
  The merges of the kept session, the address reclaim and the membership cap came next. They put
  Sync at 1 328 640 raw bytes in CI. The ceiling went back to 1 350 000, the figure of the W10
  raise.

* **Four cuts took Sync to 1 321 521 raw bytes on 2026-11-24, under its ceiling of 1 350 000.**
  The W13 stories put Sync at 1 362 315 raw bytes in CI at `63f1cfc`, 12 315 over its ceiling.
  `twiggy` found the growth spread over some 400 items, and no crate came in whole. It also found
  that the JSON decode of the relay answers weighed about 150 KB. Each cut removes code that no
  answer reaches, and every body keeps its bytes on the wire:
  1. Three request bodies built a `serde_json::Value`. Typed bodies replace them, so the JSON
     tree, its map and its encoder leave the worker.
  2. Two token answers decoded through `#[serde(flatten)]`, which buffers the object and links a
     second decoder of every JSON value. A flat wire struct and a transparent decode replace it.
  3. The JSON read of an answer keeps `R::deserialize` alone generic.
  4. `serde_json` reads a struct from a JSON object or from a JSON array. The relay sends objects
     alone, so the array decoder of each struct was dead code. The wrapper of
     `crates/ambre-sync/src/json.rs` reads every struct as a map, at any depth. It refuses an
     array, as it refuses any value of the wrong JSON type.
* **No budget of section 1 moves.** The cuts touch the REST answers and the socket of the SFU,
  which no hot path reads. No security check moves, and the level of `curve25519-dalek` stays 3.
* **The method.** The first and last rows are `trunk build --release`, then
  `scripts/wasm_size.py`, on the session container. The tries are
  `cargo build --profile wasm-release -p ambre-sync`, then `wasm-bindgen` 0.2.122 with
  `--target no-modules`: 1 371 596 bytes at `1e07504` by that build.

| Build | Sync raw | Change | Verdict |
|---|---|---|---|
| CI at `63f1cfc`, by `just size` | 1 362 315 | -- | before the story; 408 954 brotli |
| typed bodies in place of `json!` | 1 364 500 | -7 096 | kept; read against 1 371 596 |
| no `#[serde(flatten)]` | 1 357 641 | -6 859 | kept |
| `R::deserialize` alone generic | 1 355 958 | -1 683 | kept |
| the merge of `ccr-cd7c4606-wmq4hy` | 1 356 752 | +794 | the signing key binding |
| every struct read as a map | 1 320 878 | -35 874 | kept |
| the kept cuts, by `just size` | 1 321 521 | -40 794 | 398 960 brotli; the ceiling stays 1 350 000 |
| the decode through `erased-serde` | 2 052 540 | +680 985 | dropped: a full visitor vtable per type |
| the JSON read through a trait object slot | 1 358 799 | +2 841 | dropped, it grew |
| `wasm-opt -Oz` of binaryen 124 | 1 201 519 | -119 359 | refused: 24 454 more brotli bytes, and the download is the budget |
| the merge of `ccr-cd7c4606-wmq4hy` at `9c86491`, by `just size` | 1 328 477 | +6 956 | the confirmed head and the lifted cap; 399 027 brotli |

  After that merge, 2 % above the measure rounds up to 1 360 000. The ceiling holds at 1 350 000,
  the figure of the W10 raise, with 21 523 bytes of room, 1.6 % of the measure. The first download
  reads 3 249 391 bytes of brotli. A cut under the former ceiling of 1 310 000 needs a cut that is
  refused: `wasm-opt`, or the size level of `curve25519-dalek`.

* **Six cuts took Sync to 1 325 809 raw bytes on 2026-11-25, so the next stories have room.**
  Merged over `ccr-cd7c4606-wmq4hy` at `52013a7`, the phantom thread put Sync at 1 356 102 raw
  bytes by `just size`. That is 6 102 over its ceiling of 1 350 000. `twiggy` found no crate
  that a small call pulled in whole beyond the two the roadmap named. So each other cut removes a
  copy that the code made per type, and every byte on the wire stays:
  1. A codec of `ambre-core` replaces the `base64` crate. It writes the padded base64 of RFC 4648
     for the sealed values and the checksum header (`SRV-348`).
  2. A socket frame is the postcard of the tuple of the version byte and the message, so the
     `to_extend` writer leaves the worker (`SRV-350`).
  3. The JSON read hands a field name to the field visitor of its struct as a string. The key read
     of `serde_json` then links once, out of line. The fields of one struct share one buffer.
  4. A request body keeps `T::serialize` alone generic.
  5. `FixedBytes` reads and writes its bytes through one visitor and one copy for every role.
  6. `Uuid` reads its 16 bytes through that loop. The derive of `[u8; 16]` unrolled 16 reads.
* **No budget of section 1 moves.** The cuts touch the REST answers, the base64 of sealed values
  and the decode of fixed-width values, which no hot path reads. A field name costs one copy into
  a buffer per field. No security check moves, and the level of `curve25519-dalek` stays 3.
* **The method.** The rows marked `just size` are `trunk build --release`, then
  `scripts/wasm_size.py`, on the session container. The tries are
  `cargo build --profile wasm-release -p ambre-sync`, then `wasm-bindgen` 0.2.122 with
  `--target no-modules`. That build reads 1 342 117 bytes at `52013a7`. It reads 1 355 410 with
  the phantom thread merged.

| Build | Sync raw | Change | Verdict |
|---|---|---|---|
| `52013a7` | 1 342 117 | -- | before the story |
| cut 1: the base64 codec of `ambre-core` | 1 335 652 | -6 465 | kept |
| cut 2: one postcard writer for the frames | 1 333 486 | -2 166 | kept |
| `-Zmerge-functions=aliases` on the profile | 1 333 178 | -308 | dropped: a flag of every instance for 308 bytes; `trampolines` grew by 909 |
| cut 3: a field name read once, as a string | 1 331 326 | -2 160 | kept |
| cut 5: the hex and tuple reads of `FixedBytes` shared | 1 329 959 | -1 367 | kept |
| cut 4, and the key read out of line | 1 328 794 | -1 165 | kept |
| the reader of an answer opened out of line | 1 332 664 | +3 870 | dropped, it grew |
| one buffer per struct for its field names | 1 328 858 | +64 | kept: one copy per field in place of one allocation |
| cut 6: the tuple loop of `Uuid` | 1 327 488 | -1 370 | kept |
| cut 5: one visitor of `FixedBytes` for every role | 1 326 340 | -1 148 | kept |
| the decode of `Encoded` by the values of its role | 1 326 430 | +90 | dropped, it grew |
| cut 5: one write and one copy of `FixedBytes` | 1 325 934 | -406 | kept |
| the kept cuts, by `just size` | 1 325 809 | -- | 400 894 brotli; no `just size` of `52013a7` alone was taken |
| the kept cuts with the phantom thread merged, by `just size` | 1 339 608 | -16 494 | 404 025 brotli; read against 1 356 102 |

  With the phantom thread merged, the ceiling of 1 350 000 holds 10 392 bytes of room. The
  ceiling does not move.

* **The PNG raster raised the PDF module ceiling on 2026-11-15.** The PNG export rasterizes a
  recorded page in the PDF module, on the converter thread
  (`3-Toile/features/ambre-spec-toile-import-export.md section 3`). Three cuts came before the
  raise. Each figure is the module built alone by the command of `scripts/converter_build.py`, on
  the session container. The figure before is the same command on `origin/main` at `1d26e12`.

| Build of the PDF module | Raw | Change | Brotli | Verdict |
|---|---|---|---|---|
| `origin/main` | 1 822 699 | -- | 425 324 | before the story |
| `tiny-skia` rasterizes and encodes | 2 204 715 | +382 016 | 485 000 | refused: its fill pipeline is about 250 KB |
| the cut: `tiny-skia` without `png-format`, the `png` encoder krilla links | 2 203 910 | +381 211 | 484 553 | refused: the encoder was not the weight |
| the cut: `zeno` rasterizes a coverage mask | 2 077 341 | +254 642 | 458 617 | refused: its stroker, dasher and mask paths are about 110 KB |
| the cut: a coverage rasterizer of the module's own, with the `png` encoder | 1 980 011 | +157 312 | 448 036 | refused: the encoder adds about 20 KB |
| the cut: the module writes the PNG chunks over the zlib stream krilla links | 1 953 691 | +130 992 | 440 771 | kept |
| the samples typed as peniko's premultiplied colour, not bare bytes | 1 953 835 | +131 136 | 440 804 | kept; the ceiling rounds it up to 1 960 000, with 6 165 bytes of room |

  The glyph outlines hold 91 655 bytes of the growth kept. skrifa draws them through a pen type of
  its own, and krilla's pen is private, so the module instantiates skrifa's outline code twice. A
  third cut, dead code elsewhere in the module, was not found: `twiggy diff` against
  `origin/main` names no other crate past 7 KB.

* **Three dependency cuts took Main to 10 972 614 raw bytes on 2026-12-02.** Each cut was
  measured alone, over the cuts kept before it. The figures are `just size` on the session
  container, against the branch base `21dad01`. The shares are `twiggy top` and
  `twiggy dominators` on a build with `CARGO_PROFILE_WASM_RELEASE_STRIP=none`, which keeps the
  name section. Sync links neither loro nor wgpu, and read 1 347 243 raw and 407 009 brotli bytes
  in every build. No ceiling moved.

| Build | Main raw | Change | Main brotli | Change | Verdict |
|---|---|---|---|---|---|
| the base `21dad01` | 11 163 341 | -- | 3 008 656 | -- | before the story |
| cut 1: loro with no default feature, so no `counter` container | 11 150 106 | -13 235 | 3 005 108 | -3 548 | kept |
| cut 2: wgpu with `webgl`, `webgpu`, `wgsl` and `std` alone | 11 149 935 | -171 | 3 005 801 | +693 | kept: cut 3 needs it |
| cut 3: the shaders as naga IR, with no WGSL front end | 10 972 614 | -177 321 | 2 952 435 | -53 366 | kept |

* **Cut 1 changes no document.** No schema writes a counter container. Loro reads a counter that
  a foreign peer writes as an unknown container. The frozen and current fixtures load through
  `just fixtures-check`. Two history tests write a counter, so the crates of those tests turn the
  feature on as a dev-dependency alone.
* **Cut 2 holds no weight of its own.** The native backends were already out of the wasm target,
  and loro still links `parking_lot`. The default features also named `wgsl`, so cut 3 needs the
  explicit list.
* **Cut 3 removes the WGSL front end.** `naga::front::wgsl::parse_str` retained 185 048 bytes of
  code on the build of cut 2. The `naga-ir` feature of wgpu adds the WGSL writer of naga, because
  the WebGPU backend hands the browser WGSL text. That writer and its path cost 43 610 bytes of
  code. `src/shaders.rs` of `ambre-canvas` parses the shaders on the host, and writes the Rust that
  builds the same IR (`CANVAS-100`).
* **WebGPU alone would take about 1.1 MB raw off Main, not measured by a build.** The drop of
  WebGL2 is a decision of the owner, and stays out of this story. The build of cut 3 reads these
  bytes of code: naga 576 783, `wgpu-core` 278 730 and `wgpu-hal` 113 010. `glow` reads 9 430,
  and the `wgpu-core` half of `wgpu` 95 561. The sum is 1 073 514 bytes, about 9.8 % of Main.
* **The generic code widens the WebGPU estimate.** The code that names those crates in a generic
  weighs 1 209 098 bytes with that half of `wgpu`. At the brotli ratio of Main, 0.269, the range
  reads about 289 KB to 325 KB of brotli.
* **The walk of a Prose page is compiled once since 2026-12-25.** Its surface is a table of calls, so
  the screen and the PDF recorder share one copy. An unstripped build of Main loses 6 438 bytes. The
  native counts of `just instructions` rise by 0.02 % for a print slice and by 0.20 % for a slice
  with a picture. A dense slice counts 0.05 % more, and the shaping of a paragraph 0.01 %. The PDF
  keeps its bytes.
* **The walk of a Trame sheet stays generic.** The same change made its paint count 3.80 % more, past
  the 2 % the story allowed. The paint of a Toile board counts 0.14 % more through the table, and
  keeps it.

* **The PNG codec left Main on 2026-12-26.** Main linked the `png` codec and the `image` crate for the
  pictures a board takes in. The converter thread now decodes each of them, as it did a JPEG
  (`ARCH-116`). Main keeps a reader and a writer of its own thumbnails, over `fdeflate`. The builds
  are `just size` on the session container, one before the change and one after.

| Artefact | Raw before | Raw after | Brotli before | Brotli after |
|---|---|---|---|---|
| Main | 12 822 086 | 12 662 628 | 3 593 167 | 3 534 289 |
| Images module | 959 802 | 960 364 | 292 317 | 292 059 |
| Office module, which decodes the pictures of a deck | 1 956 781 | 2 051 624 | 525 550 | 551 888 |
| First download | -- | -- | 4 063 528 | 4 004 627 |

**The Main instance, per contribution.** Estimates, and why the lazy-loading rule above exists.

| Contribution | Estimated raw | Estimated gzip | Notes |
|---|---|---|---|
| `ambre-prose`, engine plus features plus interop plus UI | ~230 KB | ~72 KB | Of which the UI module is ~50 KB raw |
| `unicode-segmentation` | ~40 KB | ~15 KB | Word and grapheme boundaries: the word count, caret movement |
| `spellbook` plus one dictionary | 830 626 raw for English, 1 704 676 for French | 243 424 and 363 308 brotli | Measured on 2026-11-16, `cargo build -p ambre-convert --features spell_en` then `spell_fr`, `wasm-release`, as `scripts/converter_build.py` builds them. A module of its own per language, fetched on the first check of that language. No instance links it (`PROSE-FEAT-104`) |
| `ambre-docx`, with `zip` and `quick-xml` | ~427 KB | ~147 KB brotli | The Word codec, read and write, in a test `cdylib` at `opt-level = "z"` with LTO, measured on 2026-11-09. `docx-rs` measured 505 KB of brotli in the same frame. No instance links it: the Office module does since 2026-11-10, over the package layer `ambre-opc`, and Main links its model alone |
| `html5ever` plus `markup5ever_rcdom` | ~200 KB | ~60 KB | In the markup module since 2026-11-09, fetched on the first paste of HTML or the first Markdown import. `markup5ever_rcdom` never linked: the module builds its own arena |
| `pulldown-cmark` and its writer | ~80 KB | ~25 KB | The parser is in the markup module since 2026-11-09, and Prose's own writer since 2026-11-10 |
| `krilla`, billed to `ambre-pdf` | ~400 KB | ~120 KB | Counted once, in the converter module since 2026-11-08 and in the PDF module since 2026-11-09: the Main instance links none of it (`ARCH-078`) |
| `loro` | ~400 KB | ~120 KB | Shared by every application |
| `parley` | ~200 KB | ~60 KB | Shared |
| `wgpu` plus `lyon` plus `swash` | ~800 KB | ~250 KB | Shared, and the `swash` row above is its glyph half alone |

* **The heavy render crates live in the Main instance.** wgpu, lyon and swash link once there,
  deduplicated with the rest; the separate Sync instance links none of them.
* **Fixture machinery contributes zero** (`FIXTURE-007`): it is host-only and gated behind a
  non-default `fixtures` feature that `ambre-app` never names.

---

## 6. MEMORY

* **Two independent** `WebAssembly.Memory` heaps -- Main shared across UI and Logic, Sync its own --
  each capped at 4 GiB by the platform.

| Holder | Budget | Notes |
|:---|:---|:---|
| CPU vertex buffers (`QuadRenderer`) | < 5 MB | Proportional to the visible draw-call count |
| wgpu textures and buffers | < 20 MB | Swap chain, staging buffers, `GlyphAtlas` (2048x2048 R8 = 4 MB). The RGBA color atlas (2048x2048 = 16 MB) is **allocated lazily** on the first color glyph -- a 1x1 placeholder otherwise -- so an emoji-free document pays nothing |
| Uploaded pictures, mip chains included | < 24 MB | `IMAGE_VRAM_BUDGET`, charged apart from the row above rather than sharing an unstated remainder of it. At four bytes a texel that is roughly six 1024x1024 photographs, each carrying a chain a third its own size. Held by the eviction (`CANVAS-066`) and measured by nothing: the frame where the budget starts to thrash -- evicting a picture the next frame asks for again -- is the figure no bench reads (`ambre-spec-drawing-surface.md section 5`) |
| Received video textures | a picture of at most 1 920 by 1 080 pixels, each side within the device limit: about 8.3 MB a tile, 10 tiles | `VIDEO_MAX_PIXELS`: the call screen row of section 1, which the sender scales its screen down to, so one constant binds both sides and an honest presentation always draws. A peer sets the size of its frames, so a picture past it draws nothing, and the texture of a tile only grows within it (`CALL-178`). Charged apart from the rows above |
| View state (content) | < 5 MB | Proportional to the visible content: cells, text runs |
| Fonts in memory | < 10 MB | Base fonts plus lazily loaded ones |
| Icon atlas | < 1 MB | Compiled vector blob |
| One answer of the identity provider, bytes the relay reads | 256 KiB | `PROVIDER_ANSWER_MAX_SIZE` in `ambre_server::oidc`: a discovery document, a key set or a token answer. A discovery document or a key set counts a few KiB, so the cap leaves a wide margin. An answer past it is refused before the relay reads more (`SRV-343`) |
| Murmure decoded pictures, per page | < 16 MiB | `PICTURES_MAX_SIZE` in `ambre-murmure`, shared by the channel's region and the thread's. Evicted least recently painted, never a picture on screen, which may hold it past the cap. One picture holds at most 8 MiB of frames (`PICTURE_MAX_SIZE` in `ambre-logic`), decoded at most 480x320: an animation past it plays the frames that fit (`features/ambre-spec-murmure-attachments.md`) |
| **Total UI thread** | **< 57 MB** | Within the global < 100 MB |
| `SyncState` base, per session | < 1 MB | `MasterSeed`, `SigningKey`, `ExchangeKey`, plus `HashMap` overhead |
| `SyncDocumentState`, per open document | < 1 MB | `DocumentKey`, counters, sync state, quarantine |
| `quarantine`, per document | ~2 MB max | Capped at 1000 updates of ~2 KB average |
| deltas held for a writer, per document | ~2 MB max | Capped at 1000 updates, as the quarantine (`SYNC-211`) |
| Trame lines one write adds past the used range | 10 000 lines | `MATERIALIZE_ROWS` and `MATERIALIZE_COLS` in `ambre_trame::logic::schema`. Each line costs one list element in the document of every peer, so a mistyped row number past the cap is refused rather than stored for ever (`TRAME-089`). The owner kept the cap on 2026-12-10 |
| Trame orders of the lines kept for a view that lags, per document | 3 orders, 16 bytes a line: < 5 MB on a sheet of 100 000 rows | `KEPT_ORDERS` in `ambre_trame::logic::shown_lines`: the order on screen and the newest ones. A view up to date keeps none. Past the cap the middle one is dropped, and a position on it is refused until the view catches up (`TRAME-UI-284`) |
| edits held while a channel log walks again, per document | ~2 MB max | Capped at 1000 edits, as the quarantine. Past it the walk drops them all (`SYNC-234`) |
| snapshots deferred while a channel log walks again, per document | ~64 KB max | Capped at 1000 identifiers, as the quarantine. The blob is fetched again after the walk (`SYNC-234`) |
| Links in the row of a kept log, per document | 32 links, 12 KiB | `KEPT_LINKS_LIMIT` in `ambre-sync`: the links nearest the kept key along its walk, so the row stops growing with each rotation (`SYNC-313`). The store reads every row at each session, and each read clones it. `ambre_sync::members::tests::the_row_of_a_kept_log_keeps_the_nearest_links_its_key_walks` holds the count and the bytes. On 2026-11-24, by that test, 32 links under empty log heads read 8 691 B; a head adds at most 41 B a link |
| `old_keys`, per document | negligible | Capped at 10 `DocumentKey` (32 bytes plus overhead) |
| Unconfirmed updates, per document | 1024 updates | `UNCONFIRMED_LIMIT`: the sent deltas the relay has not echoed yet, kept to resend one it refuses for its key (`SYNC-129`) or its clock (`SYNC-147`). Past the cap a later edit waits its turn, unsealed (`SYNC-424`) |
| Sync events held on Main past a full channel | 4096 events, released at 1024 | `SYNC_INBOX_MARKS`, high and low at four times and once the channel capacity. At the high mark the Sync worker closes its socket, and the relay holds the rest (`SYNC-059`). The bound is a count, not bytes: a replay batch is one event |
| View events held on Main past a full view queue | 2048 events per view: 1024 in its queue, 1024 in its backlog | `CHANNEL_CAPACITY` and `VIEW_BACKLOG_LIMIT` in `ambre-app`. A view reads both once a frame. A hidden page relays on its timer, and its views read nothing until it shows (`CANVAS-075`). Past the bound the oldest event drops, and the document is resent once the view reads again (`ambre-spec-message-bus.md`, `BUS-039`, `BUS-041`). **Reachable.** Measured on 2026-11-07 by `cargo test -p ambre-logic view_load -- --nocapture`, host debug build in a cloud container. A remote delta sends its view 3 events in Trame, 2 in Toile and 3 in Prose, alone in its pass or in a burst. So a hidden page overflows after about 683 remote cell writes, 1024 remote elements or 683 remote words. A replay batch sends 3 events, a paste of 10 000 cells 2, a CSV import 5, and an SVG import of 5 000 nodes about 3 per slice. A shown page reads each of those within a frame |
| Edits held before the session identity, per document | 256 commands, a sheet switch and a move of the active cell included | `HELD_EDITS_LIMIT` in `ambre-logic`. The wait is one message from the Sync worker, so the cap is reached only by a session opened before its unlock. Past the cap a new edit is dropped and logged (`AUTHOR-026`). A cached document restored in that wait is held too, one copy of its bytes until the identity lands (`AUTHOR-027`) |
| Sync overhead, 1 host document plus 3 embedded | ~4-8 MB | The typical scenario |
| `LoroDoc` | < 10 MB target, per 100k cells | |
| `LoroDoc` Prose | < 10 MB, per 100 pages and 50 000 words | |
| Prose page layout, 100 pages | < 200 KB | About 300 blocks, 20 footnotes and the header and footer runs. Derived, so it is re-allocated whole on a full recompute |
| Prose shaped runs, Logic thread | < 4 MB, a ceiling | The runs of the pages the view asked for and of four pages on each side, every other run dropped (`PROSE-136`, `PROSE-139`): about twenty pages. A run costs about 26 KB, a paragraph of eighty words, six to a page. Measured on 2026-11-10 in a cloud container, native release build, by a counting allocator in a probe kept out of the tree, on a document of 300 pages and a view asking for twelve: 46.5 MB with every run held, as every run was before `PROSE-136`. Then 2.56 MB at the start, 1.86 MB in the middle and 1.81 MB at the end |
| Prose document of 300 pages, Logic thread | < 32 MB | A novel: its `LoroDoc`, its page layout and the shaped runs it holds, within the documents-held-in-memory row below. Measured on 2026-11-10 by the probe of the row above, the whole Prose state of the Logic thread after a snapshot import, the 2.84 MB of the shipped faces included: 20.44 MB at the start, 19.79 MB in the middle and 19.75 MB at the end. Every run held, it took about 64 MB |
| Prose import, transient, Logic thread | < 100 MB, by a Markdown or HTML file of at most 3.5 MiB | The file, its form, its operation list and the blocks written. The import writes the document once, and each operation gives up its text once written. Measured on 2026-11-13 in a cloud container, native release build, by the peak resident size of a test process that imports a Markdown file of 400-character paragraphs and drops each slice's delta, as the Logic thread hands it on: 61.8 MB for 3.67 MB of file and 90.8 MB for 5.5 MB, about 17 times the file. A counting allocator in a probe kept out of the tree reads 63.0 MB and 97.3 MB. The document written holds about 16 times the file, and keeps it once the import ends. On 2026-11-14 the undo step of the import stopped copying the text, by the same probe: the peak fell to 56.5 MB for 3.67 MB, 15.4 times, and the document to 14.8 times (`Prose document, held after an import` row below). By the same probe, the rehearsal on a scratch document that this replaced held 130.4 MB for 5.5 MB, 23.7 times. The figure of 2026-11-12, 45 times, also kept every slice's delta. The markup module reads the file in its own memory, about 6.6 times the file, and the browser keeps that memory for the session. The bound of the file follows from the two: 100 MB over about 24 is about 4.2 MB, so 3.5 MiB, about 63 MB on the Logic thread and 87 MB with the module. Derived again on 2026-11-14 from the peak of 15.4 times: 100 MB over about 22 is about 4.5 MB. The bound stays 3.5 MiB, about 57 MB on the Logic thread and 81 MB with the module, and the 19 MB left is headroom for the browser's allocator, which the native figures do not measure. Derived again on 2026-11-17, from the document of 13.9 times by a heap profile (`Prose document, held after an import` row below). The document no longer sets the bound: the peak of the import does. By `import_memory` on the same day, the peak reads 15.0 times above the resident size before the import, about 55 MB. A wasm memory never shrinks, so the bound holds the peak plus the module: 100 MB over about 21.6 is about 4.6 MB. The bound stays 3.5 MiB, about 79 MB with the module, and the 21 MB left keeps the headroom of the browser's allocator. It is `ambre_prose::logic::interop::markdown::MAX_SIZE`, which HTML shares, and a file past it fails as `TooLarge` (`PROSE-IO-102`). `PROSE-IO-111` holds a ceiling of 20 times the file in CI. A Word or an OpenDocument package keeps the OOXML package bound below |
| Prose document, held after an import, Logic thread | < 15 times its Markdown file, by a file of 400-character paragraphs | What the document keeps once the import ends, part by part. Measured on 2026-11-17 in a cloud container, native release build, by the bytes the heap holds at exit under `valgrind --tool=dhat`. A probe kept out of the tree imports the Markdown file at the bound, 3.67 MB and 9 129 paragraphs, then drops one part at a time. In all 50.9 MB, 13.9 times. The `LoroDoc` holds 40.8 MB, 11.1 times: about 4.5 KB a paragraph, of which 400 bytes are its text. Of that, the B-tree of each body text allocates room for four internal nodes on its first character, 13.4 MB in all, 3.7 times. The string arena of its oplog holds 8.4 MB in 9 chunks for 3.7 MB of text, 2.3 times: each chunk doubles the one before, and a slice keeps its chunk. The same `LoroDoc` read again from its snapshot holds 30.3 MB once its state is decoded. The undo history holds 9.3 MB, 2.5 times. Its mirror is about 8.9 MB: a copy of every text, 3.6 MB, the table of the containers, 2.7 MB, and the node maps, 1.6 MB. The step of the import holds about 0.4 MB: the tree write of each commit, with the nodes it created. The rest of the state, the catch-up stamps and the block watch of the paginator, holds 0.8 MB. The same day, before the change, the same probe read 58.1 MB, 15.8 times, of which 16.5 MB in the undo history. The step of the import then kept a map write and a text write per paragraph, 5.7 MB, which no replay read (`UNDO-022`, `UNDO-023`). Each text of the mirror also kept room for four runs, 1.5 MB. On 2026-11-14 a counting allocator read 54.4 MB, 14.8 times, by a probe that measured each part another way. `PROSE-IO-119` holds a ceiling of 15 times in CI, by the bytes the heap holds under a counting global allocator. On 2026-11-17 the test reads 50.8 MB, 13.9 times, in a cloud container, native release build, by `cargo test --release -p ambre-prose --test document_memory`. Until that day it read the resident size of a child process under a fixed trim threshold of the C allocator: about 14.4 times, and 16.4 times on the branch point of the change. On 2026-12-31, under Loro 1.21.4, an import ends with a pass that packs the blocks nobody reads: the test reads 17.9 MB, 4.9 times, in a debug build. Without that pass it reads 56.3 MB, 15.3 times. The pass runs once, in the last slice, and takes 113 ms for 3.67 MB of text, by a probe kept out of the tree in a release build |
| Prose run cache, 500 runs | < 1 MB | The drawing state of the runs painted lately, about 50 pages: an index into runs the Logic thread already holds (`features/ambre-spec-prose-page-rendering.md`) |
| Prose view state, excluding the run cache | < 1 MB | |
| Import file, Trame workbook and every Toile file | 64 MiB | `FILE_MAX_SIZE` in `ambre-convert`, the bound a package inflates to in all, which a stored package reaches with no compression. The Logic thread refuses a file past it as too large, before its bytes cross to the converter thread (`INTEROP-029`). Prose holds the same figure for a Word file. The CSV row below holds its own, lower |
| OOXML package read, per conversion | 4096 parts; 32 MiB inflated per part; 64 MiB inflated in all | One set for DOCX, xlsx and PPTX, checked while the bytes inflate, never trusted off a header (`ambre_opc::MAX_PARTS`, `MAX_PART_SIZE`, `MAX_INFLATED`). A header is read to refuse alone: an end record that declares more parts fails before the directory is decoded (`INTEROP-028`). The sum is about 67 MB, so the model a codec builds beside the parts stays inside the < 100 MB total. A Word body of 12 MB and a sheet of 100 000 cells read under the bound of one part. Held by one test per bound in `ambre-opc` |
| Foreign-file tree, per part | 1 Mi nodes; 32 MiB of attributes | `ambre_opc::MAX_TREE_NODES` and `MAX_ATTR_BYTES`, one budget per part for every tree builder of the office codecs, the shared strings of a workbook and the two index parts of a package. Each element and each text node counts one node. Each attribute counts its value and a record of 32 bytes, so short attributes meet the bound as long ones do. The builder refuses the part at the first node past the bound, before it holds it (`PROSE-IO-121`, `PROSE-IO-125`, `TOILE-IO-193`, `TRAME-IO-094`). Estimated on 2026-11-19 by a Python count of elements and text nodes through `xml.parsers.expat`, over every part above 20 KB of the test files of `ambre-docx`, `ambre-odt` and `ambre-xlsx`. Word and OpenDocument XML hold a node per 28 to 36 bytes, about half of it attributes. So the largest real Word body measured, 12 MB, holds about 430 000 nodes. At some eighty bytes a node the bound holds about 80 MiB. A part of 32 MiB of empty elements asked for some 640 MiB before the bound. Not measured on a device |
| OpenDocument text walk, per document | 2 Mi nodes visited; 64 MiB of text | `MAX_WALK` and `MAX_TEXT` in `ambre-odt`: twice the tree bound above, and the package bound. The walk visits each node of the body and of the bands once. So only the copies of a repeated row, a repeated cell or a space mark pass it, and the reader refuses the document as too large (`PROSE-IO-126`). A tracked deletion expands at its first mark alone (`PROSE-IO-127`) |
| Flattened deck text, per conversion | 64 MiB | `MAX_TEXT_BYTES` in `ambre-pptx`, beside its picture bound: the names, the texts, the typefaces and the path segments of every item, once the masters are flattened onto every slide. The text of a master is copied onto each slide that shows it, as its logo is (`TOILE-IO-194`) |
| Word comment threads open over one run | 16 | `MAX_OPEN_THREADS` in `ambre-prose-form`. Each run of the form carries the threads open over it, so a file that opens many threads and closes none would copy them all into every run. Word nests a handful. A start past the bound leaves its thread without an anchor, and the report names it (`PROSE-IO-123`) |
| Spreadsheet read, per workbook | 1 024 sheets; 64 MiB of cell text | `MAX_SHEETS` and `MAX_TEXT_BYTES` in `ambre-xlsx`, beside `MAX_CELLS`. A workbook part lists a sheet in a few bytes, so the count is refused before any sheet is read, and the Trame import checks the answer again (`TRAME-IO-097`). The text counts each value and formula, each copy of a shared string or of a repeated row or cell included, before the copy is made (`TRAME-IO-098`). A first estimate, the package bound: no real workbook was measured against it |
| WebP answer edge | 2 048 px, the longest edge | `ANSWER_EDGE` in `ambre-convert`. A larger picture leaves the images module scaled down to it, its ratio kept, so the answer holds at most 16 MiB of pixels (`TOILE-IO-196`). The decode itself still holds the whole picture in the module, up to 256 MiB at the source bound of 8 192 px. The instance is then loaded again (`RESET_FOOTPRINT`, above) |
| Trame CSV import file | 8 MiB | `CSV_MAX_SIZE` in `ambre-convert`. The Logic thread refuses a file past it before any work, as too large (`TRAME-IO-090`). At ten columns of short text, the bound holds about 840 000 cells, the cells of the largest Excel sheet under the part bound above. It also holds the 100 000 rows of the grid at that width. The bound holds the time of the module call (section 8, `ARCH-128`). A read at the bound peaks under 100 MB of heap (`TRAME-IO-091`). The read keeps what fits the grid from the start cell, laid flat in one text, and only counts the rest (`TRAME-IO-092`). On 2026-11-17, before that change, the file of one-byte lines at the bound peaked at 729 MB of resident memory in the host bench process, x86_64 release build. Ten short fields a line peaked at 128 MB. On 2026-11-17, after it, `cargo test -p ambre-convert --features tables --test csv_memory -- --nocapture` read the peak of the heap in a cloud container, host debug build. The file and the request and answer bytes count. One-byte lines peaked at 34.7 MB and ten short fields a line at 43.5 MB, each keeping 100 000 rows |
| Prose decoded pictures, per document | < 64 MiB | `CACHE_CAP` in `ambre-prose`, a cache in the Logic thread counted in decoded bytes, evicted least recently painted, never a transfer in flight (`PROSE-FEAT-054`). One picture is at most 2048 px a side, 16 MiB, so it holds about three such pictures, or the pictures of a few pages, inside the < 100 MB total (`features/ambre-spec-prose-images.md`) |
| Prose picture source edge | 8192 px, each side | `MAX_SOURCE_EDGE` in `ambre-prose`, read off the header before any decode (`PROSE-FEAT-314`). A JPEG at the bound decodes to about 192 MiB of RGB samples before its scale, in the memory of the converter thread's images module: a transient peak past the < 100 MB total on the device that opens such a file. The row below gives that memory back. A PNG at the bound decodes to 256 MiB of RGBA samples in the same module, before its scale |
| Converter thread module memory, after a job | 64 MiB per instance | `RESET_FOOTPRINT` in `ambre-logic`. A WebAssembly memory never shrinks, so an instance past it after a job is dropped and loaded again from its bytes, and the peak of one decode does not stay for the session (`ARCH-099`). A decode under it keeps its instance, and the next decode reuses that memory |
| Toile PNG export raster edge | 4096 px, each side | `RASTER_EDGE` in `ambre-convert`. The Logic thread scales a page down until its longest edge meets it, and the PDF module refuses a request past it (`TOILE-IO-185`, `TOILE-IO-187`). At the bound the pixmap holds 64 MiB in the converter thread's instance of the module, so the instance is loaded again after the job (`ARCH-099`) |
| Converter module memory on the Logic thread, after a pass | 16 MiB per instance | `LOGIC_RESET_FOOTPRINT` in `ambre-logic`. The Logic thread holds one instance per family for the session, and a memory never shrinks. So at the end of each pass an instance past it is instantiated again from its compiled module, at its first span (`ARCH-125`). A module starts at 1.06 MiB to 1.38 MiB: the initial memory of the tables, PDF and markup modules, read from their `wasm-release` builds on 2026-11-16. Five families thus keep at most 80 MiB, where the 64 MiB of the converter thread would let them keep 320 MiB. Every module call runs on the converter thread (`ARCH-122`, `ARCH-129`, `ARCH-130`), so an instance of the Logic thread keeps its first span, and the bound renews none |
| Converter thread jobs in flight | 8 | `IN_FLIGHT` in `ambre-logic`. The rest wait in the Logic thread, oldest first, so each of the two queues of the thread, 16 slots, never fills (`ARCH-103`). Each job holds its file until its answer, a JPEG of a few megabytes |
| Converter threads spawned again, per session | 3 | `RESPAWN_LIMIT` in `ambre-logic`. A thread that missed its answer deadline is never terminated, and the row below counts what it keeps. A spawn that failed and is tried again by the next job counts too (`ARCH-118`). Past the third, no thread is spawned, and every job fails as a module that did not load (`ARCH-108`). Each answer deadline holds three times the largest input its family admits (`ARCH-127`, section 8), so a missed deadline means a thread that stopped, not a slow job. The limit bounds the workers a session leaves to stopped threads, and no export spends it |
| Converter threads held lost, per session | 4 threads; 8 MiB of stack in the shared heap | The first thread and the 3 spawned again (`ARCH-132`). Each keeps four things until it comes back. They are its worker, its stack and its thread-local block in the shared heap, the instance of each module it loaded, and the messages queued to it. The stack is the 2 MiB `DEFAULT_THREAD_STACK_SIZE` of wasm-bindgen 0.2.122, read in `wasm-bindgen-cli-support` on 2026-11-20: `wasm_thread` passes no size. Each instance holds its own memory outside the shared heap, at most 64 MiB after a job (`ARCH-099`), and more in the job it stopped in. Its queue holds at most 16 messages: 8 jobs in flight and one load a family. A thread that comes back drops that queue and ends, and its worker closes with its instances (`ARCH-131`). Its stack and its thread-local block stay in the shared heap: `wasm_thread` calls no `__wbindgen_thread_destroy`, for any thread that ends |
| Converter threads spawned at boot | 0 | The first job spawns the first thread, while its module downloads, and that spawn counts against no respawn limit (`ARCH-112`). A session that converts nothing holds no converter worker and no stack for one |
| Prose picture cache edge | 2048 px, the longer side | `CACHE_EDGE` in `ambre-prose`: a decoded picture is scaled down to it once (`PROSE-FEAT-315`). A full-width picture of an A4 page prints at about 300 dots an inch at it |
| Prose picture display edge | 4096 px, each side | `MAX_DISPLAY_EDGE` in `ambre-prose`: the document stores a display size clamped to it (`PROSE-FEAT-059`). Past it no page shows the picture, and a layout pays for nothing it draws |
| Prose export picture bytes, per export | < 32 MiB | `EXPORT_BYTES_CAP` in `ambre-prose`: the encoded bytes an export fetched and holds until its file is written (`PROSE-IO-106`). A picture past it goes out as a placeholder and a line in the report. The writer copies them into the file it builds, so the peak is about twice the figure, 64 MiB for the length of one export, beside the document of the row of 300 pages above inside the < 100 MB total |
| Toile export picture bytes, per export | < 32 MiB | `EXPORT_BYTES_CAP` in `ambre-toile`: the stored files a deck export fetched and holds until its file is written (`TOILE-IO-100`). A picture past it goes out from its thumbnail, and the report counts it. The writer copies them into the file, so the peak is about twice the figure for the length of one export |
| Trame export picture bytes, per export | < 32 MiB | `EXPORT_BYTES_CAP` in `ambre-trame`: the stored files an export to Excel, OpenDocument or PDF fetched and holds until its file is written (`TRAME-IO-136`). A picture past it is left out, and the report counts it. The writer copies them into the file, so the peak is about twice the figure for the length of one export |
| Toile stored thumbnail edge, read | 256 px, each side | `THUMB_EDGE` in `ambre-convert`, the edge of every thumbnail Toile writes. A stored thumbnail is read off its header first, and one past the edge decodes nothing on the Logic thread, which then paints the placeholder (`TOILE-307`). At the edge a decode holds 256 KiB of pixels |
| Toile sharp picture edge | 1 024 px, the longer side | `SHARP_EDGE` in `ambre-toile`: the converter thread decodes the stored file of a picture on screen scaled down to it (`TOILE-IO-208`). At four bytes a pixel one picture holds at most 4 MiB, and 5.3 MiB as a texture with its chain |
| Toile sharp frame budget | < 16 MiB, mip chains included | `SHARP_FRAME_BUDGET` in `ambre-toile`: the textures of the full-resolution pictures one frame draws (`TOILE-IO-209`). Three square pictures at the sharp edge fit, and the rest of `IMAGE_VRAM_BUDGET`, 8 MiB, holds the thumbnails. A frame that wanted more would evict and upload again on each paint |
| Toile full-resolution pictures on the Logic thread, per board | 8 pictures, < 32 MiB | `SHARP_SLOTS` in `ambre-toile`, the slots of the `MediaCache` of the board, each at most one picture at the sharp edge. Past it the least recently asked picture leaves, never one in flight (`TOILE-IO-007`) |
| Trame hidden line elements, per sheet | < 1 000, about 51 KB | Only two peers writing at once into one new line create one: each such race leaves one hidden element per line it adds (`2-Trame/features/ambre-spec-trame-rows-and-columns.md section 3`). None is removed, since a reference may name it. **None exists** to count them |
| Prose vertex buffers and atlases, 3 pages | < 50 MB VRAM | Stated by the Prose design and larger than the shared wgpu row above, which is the arithmetic the two rows now make visible. Reconciled by the `The memory budgets add up` Story (`ambre-roadmap.md` E7) |
| Trame DAG plus cache | < 50 MB, per 100k formula cells | |
| Trame formula text, per value | 32 767 characters | `TEXT_MAX_CHARS` in `ambre-trame`, the bound of a spreadsheet cell. A formula that would pass it reads `#VALUE!` and allocates nothing past it, whatever builds the text (`TRAME-313`). At four bytes a character, a value holds 128 KiB at most |
| Trame evaluation on the call stack | 32 cells in progress | `SETTLE_DEPTH` in `ambre-trame`. Past it, a cell settles the cells it reads with a stack on the heap, so a chain of ranges of any length holds this depth of the Logic thread's call stack (`TRAME-314`). A test evaluates ten thousand cells on a stack of 1 MiB |
| Prose pictures stored by one paste | 256 distinct files | `PASTED_PICTURES_MAX` in `ambre-prose`. Any page writes the bytes a paste reads, and each file is one request to the relay. A picture past it is left out and counted (`PROSE-UI-528`). A first estimate |
| Prose copied picture files, per copy | 16 MiB together | `COPIED_FILES_MAX` in `ambre-client-core`: the stored files a copy carries to another document (`PROSE-UI-526`). The first file past it stays out of the copy, and so does each one after it. Half of the row below, so another tab always reads the copy whole. A first estimate: the base64 encode on the UI thread was not measured |
| Prose picture files of one pasted page | 32 MiB together | `PASTED_FILES_MAX` in `ambre-convert`: the files a pasted HTML holds, decoded on the converter thread (`PROSE-UI-543`). The file that passes it is left out and counted. The host cuts a lone picture, and drops a Word RTF, past the bound of the private type. A first estimate |
| Toile copied picture files, per copy | 16 MiB together | `COPIED_FILES_MAX` in `ambre-client-core`: the stored files a copy carries to another board (`TOILE-335`). The first file past it stays out, and so does each one after it. The Prose row above gives the reason |
| Toile pictures stored by one paste | 256 distinct files | `PASTED_PICTURES_MAX` in `ambre-toile`. Any page writes the bytes a paste reads, and each file is one request to the relay. A picture past it is not carried, and its element shows a placeholder. A first estimate |
| Clipboard private payload, per paste | 32 MiB decoded | `CLIPBOARD_MAX_BYTES` in `ambre-app`. Any page can write the private type, and the UI thread decodes its base64 before the Logic thread reads it. A text that would decode past the bound reads as no payload, off its length before any decode, and the paste falls to the next rung (`UI-THREAD-081`). A board paste is held to the element count of one import as well (`UI-THREAD-082`). A first estimate |
| Toile pasted note, its text | 20 000 characters | `PASTED_NOTE_MAX` in `ambre-toile`. Any page writes the text a paste reads, and a note is shaped whole. On 2026-12-25, a scratch test in a native release build landed one in 2.2 ms on a board of 1 000 notes. Its first paint took 8.3 ms and each later one 0.8 ms (`TOILE-358`) |
| Toile split of a note | 200 notes | `SPLIT_MAX` in `ambre-toile`. A pasted list of thousands of lines would cover the board, and send every peer one element per line. On 2026-12-25, a scratch test in a native release build split 200 lines in 14.8 ms on a board of 1 000 notes, a delta of 46.4 KB (`TOILE-361`) |
| Toile stored path outline, read | 256 KiB of text; 16 384 segments; no arc | `OUTLINE_MAX_BYTES` and `OUTLINE_MAX_SEGMENTS` in `ambre-toile`. A peer writes the outline, and each peer reads it on its Logic thread. An outline past either bound, or one that holds an arc, reads as no outline, and each point is held inside the world bound (`TOILE-316`). A pen stroke of a few thousand samples writes some tens of kilobytes. A first estimate: no outline was measured against it |
| Toile stored stroke, read | 32 768 samples, each inside the world bound | `STROKE_MAX_SAMPLES` in `ambre-toile`. A peer writes the samples, and each derivation smooths each visible stroke. A pen stroke of a minute at 240 samples a second holds 14 400 (`TOILE-319`) |
| Toile stored style length, read | 1 000 board units | `STYLE_MAX_LENGTH` in `ambre-toile`: a stroke width, a corner, a shadow offset or a blur. One that is not finite reads as zero (`TOILE-319`). No surface offers a length near it |
| Toile table of a chart, read | 5 000 rows, 5 000 columns, 50 000 cells | `LINES_MAX` and `CELLS_MAX` of `message/chart.rs` in `ambre-toile`. A peer writes the lists, and each reader stops at one bound. A chart of three series over ten years of days holds 14 600 cells (`CHART-003`). A write past a bound adds no line |
| Toile selection ghosts, per peer and frame | 1 024 | `PRESENCE_MAX_GHOSTS` in `ambre-toile`. A peer sends the selection, and each frame draws one ghost per selected element it paints (`TOILE-320`) |
| Prose pasted table | 10 000 cells | `PASTE_MAX_CELLS` in `ambre-prose-form`. Any page writes the HTML a paste reads, and a row of no cell still becomes a row as wide as the widest. The reader lays out no grid past it (`PROSE-163`), and Prose mints nothing past it (`PROSE-157`). A spreadsheet range of 100 rows by 100 columns fits |
| Trame CSV export | 5 000 000 cells | `CSV_EXPORT_MAX_CELLS` in `ambre-trame`. A peer can append lines and write one far cell, and the export builds a string per position. A rectangle past it is refused (`TRAME-IO-107`) |
| Murmure attached file, per file | 100 MB, in units of 1024 | `FILE_MAX` in `ambre-murmure`, the default of the relay for one media blob. The page checks the size the browser names before it reads a byte, so a larger file never enters its memory (`MURMURE-933`) |
| Murmure attachments, read per message | 32 | `MESSAGE_MAX_ATTACHMENTS` in `ambre-murmure`. Each viewer fetches and decodes each picture of a row it shows, so the read keeps the first ones alone (`MURMURE-880`) |
| Canvas path, tessellated | a screen box of 1 048 576 px a side; 65 536 elements | `PATH_MAX_EXTENT` and `PATH_MAX_ELEMENTS` in `ambre-canvas`. A peer can store a curve of any size, and `lyon` flattens the whole curve at the tolerance of the zoom. A path past either bound, or with a coordinate that is not finite, draws nothing (`CANVAS-108`) |
| Canvas GPU buffer, one batch | 8 MiB | `BUFFER_MAX_BYTES` in `ambre-canvas`. A buffer doubles to fit its batch, and a peer sizes the paths of a board. A path mesh that would pass the bound is dropped, and a batch past it draws nothing that frame (`CANVAS-109`) |
| Trame PDF export, pages | 2 000 | `PDF_EXPORT_MAX_PAGES` in `ambre-trame`. One far cell sizes the range a peer writes, and the recorder keeps every page until the converter writes the file. A range past the bound stops before its first page (`TRAME-IO-108`) |
| Prose page, content box | at least 10 mm wide and 10 mm tall | `CONTENT_MIN` in `ambre-prose`. A page a peer stores just over its margins would hold one line or none, and a block of L lines then costs L squared to place. The read takes the default page, and the write refuses it (`PROSE-160`) |
| Toile pictures decoded, per import | 268 435 456 pixels | `IMPORT_MAX_DECODED_PIXELS` in `ambre-convert`: four pictures at the edge bound of 8 192 px. A file names any count of pictures, and the converter thread inflates each whole. Past it the import decodes nothing more and fails (`TOILE-325`) |
| Prose anchors, per read of one kind | 16 384 | `MAX_ANCHORS` in `ambre-prose`: the footnote calls or the cross references one read yields, one per marked carrier character (`PROSE-154`). Each anchor copies the value of its mark, so the bound and the mark bound below hold a read to some 16 MiB. A first estimate |
| Prose named styles, per read of the sheet | 1 024 styles, and 256 bytes per character default | `MAX_STYLES` and `MAX_STYLE_MARK_BYTES` in `ambre-prose`: the sheet reads the first ids alone, and a style keeps only the formatting keys whose value its grammar accepts. Every run copies the defaults of its style chain, so a peer that wrote large or many styles would size every layout (`PROSE-162`, audit `W702`) |
| Prose cross-reference mark value | 1 024 hex digits | `MARK_MAX_HEX` in `ambre-prose`: a record of 512 bytes, so a custom label of some 490 bytes. A longer value reads as no reference, and the insert command refuses one (`PROSE-154`) |
| Prose export nesting | 32 levels | `EXPORT_MAX_DEPTH` in `ambre-prose`. The export walk, each writer of the form and its drop recurse once per level of list items and table cells, so a block nested deeper is left out of the file (`PROSE-147`). Word nests nine list levels |
| Trame merges, entries read per sheet | 8 192 | `MERGE_MAX_ENTRIES` in `ambre-trame`. The merge entries of a sheet are read in key order, and an entry past the bound is skipped on every peer. Two placed merges are compared as two rectangles, so the overlap test costs at most some 33 million comparisons at open (`TRAME-315`) |
| Trame merges, cells covered per sheet | 262 144 | `SHEET_MERGED_MAX_CELLS` in `ambre-trame`. An entry that would take the sum of the merged areas past it is skipped on every peer, and the local merge command writes none. The covered set then holds about 4 MiB at most (`TRAME-315`) |
| Toile board plus index, 50 000 elements | proportional to the element count, inside the < 100 MB total | The R-tree adds a small multiple of its leaf count over the bounds map it mirrors |
| Server, per open document | ~50 KB | No in-process blob cache: `LIST doc:{id}:pending` buffers in Redis, ~50 deltas of ~1 KB over the 15 s window |
| Server, inline delta size | < 64 KB | A delta past it keeps an object of its own (`SRV-149`) |
| Server, inline deltas per document | 256 deltas or 256 KB, whichever comes first | Past it, the oldest move into one batch object (`SRV-150`, `SRV-151`). Bounds the register at the documents in use times this figure |
| Server, deltas past a document's served snapshot before the relay asks for one | 500 | `SNAPSHOT_THRESHOLD` in `ambre_server::compaction` (`SRV-038`). Bounds what a cold open replays. A first estimate, to measure against open times |
| Server, delta rows kept per document after a compaction pass | < 2 x the snapshot threshold above: 1 000 rows, while each snapshot comes at the threshold and is confirmed | `SNAPSHOTS_KEPT` in `ambre_server::compaction`, 2 (`SRV-264`). The trim stops at the older of the two snapshots kept, so a document keeps one threshold of deltas past it, plus the deltas past its latest snapshot. A client that answers no ask leaves the second part unbounded (`SRV-038`). A pass runs each pass period below, so a document at the design delta rate adds one threshold of deltas between two passes: about 1 500 rows at most before a pass. Once an hour, before 2026-11-16, let it add 18 000 rows at that rate. Ten snapshots kept, before 2026-11-15, left about 4 500 rows per active document in the write-cost run of 2026-11-13 |
| Server, design delta rate of one active document | 5 deltas a second | `DESIGN_DELTA_RATE` in `ambre_server::compaction`. A typist at 60 words a minute types 5 characters a second, and each key outside the send window leaves as one delta (`SYNC-192`). The send window caps a document at 40 deltas a second, a burst no person holds for minutes. A first estimate: no delta rate per user is measured yet |
| Server, compaction pass period | 100 s: the snapshot threshold over the design delta rate, 500 / 5 | `PASS_PERIOD` in `ambre_server::compaction` (`SRV-277`). A document at the design rate adds one threshold of deltas between two passes, so one pass at most falls between two of its snapshots. A document at the cap of the send window adds 4 000 deltas between two passes. Each instance runs the pass, and the trim reads the snapshots of every document: on 2026-11-16, over 2 000 documents of 1 000 rows each and two confirmed snapshots, the trim took 0.42 s and deleted nothing, by `EXPLAIN ANALYZE` on the Postgres of the database tier, on the cloud container of the write-cost row. The trim scans `updates` once, so its time grows with the rows kept over all documents |
| Documents held in memory, per client | < 32 MB, to measure | Every document the Logic thread holds: the ones a view shows. A closed view frees its document (`RESID-001`) |
| Local store, per client | < 500 MB, to measure | Inside the browser quota. Held by eviction (`RESID-002`) |
| Murmure segment, at its close | 5000 messages or 2 MB of snapshot, whichever comes first | Bounds the first display of a channel and every final snapshot. Measured with chat-length bodies: 5000 messages make a snapshot of 879 KB, 581 KB shallow, so the message count binds first |
| Murmure members before an `@channel` asks for confirmation | 10 | Past it, one `@channel` notifies enough people to warrant a second thought. A first estimate, to measure against use (`MURMURE-231`) |
| Murmure members past which a channel defaults to the mentions level | 30 | A busy room would otherwise wake every member for every line. `MENTIONS_DEFAULT_MEMBERS` in `ambre_core::push`. A first estimate (`PUSH-001`) |
| Murmure channels one removal from a space signs for | 256 | `SPACE_REMOVALS_MAX` in `ambre-protocol` (`SRV-491`, `SYNC-404`). With 16 caps and 8 names in each entry, the request weighs 320 317 bytes, under a quarter of the bound below. The relay lands it in about 0.8 s, in a debug build on a local database, read on 2026-12-26 |
| Body of one request the relay reads | 2 MiB | `REQUEST_BODY_MAX` in `ambre-protocol`, set on the router (`SRV-495`). Its largest body is the removal above. A file goes to the object store, never through a body |
| Push subscriptions of one account | 16 | `SUBSCRIPTIONS_PER_ACCOUNT` in `ambre_server::db::push`: one per browser of the user. A new one past it replaces the oldest, so a lost device ages out. A first estimate (`PUSH-004`) |
| Sessions one list answers | 100 | `SESSIONS_LISTED` in `ambre_server::db::sessions`: the latest used first. The end of all the others ends each one, listed or not. A first estimate (`SRV-465`) |
| Pushes the relay holds before it sends them | 1 024 | `QUEUE_CAPACITY` in `ambre_server::push::send`. A message past it wakes no device, and the store of the message never waits for room. A first estimate (`PUSH-016`) |
| Murmure members of a direct message, its creator included | 50 | Each member costs the relay one lookup and one signature check, so the cap bounds one request. `DIRECT_MESSAGE_MAX_MEMBERS` in `ambre_protocol::membership` (`SYNC-180`, `SRV-240`) |
| Erasures of thread names in one request to the relay | 256 | Each costs the relay one signature check and one row in one transaction, so the cap bounds one request. A removal past it posts in several, a few requests of the rate budget instead of one per name. `ERASURES_MAX_PER_REQUEST` in `ambre_protocol::thread_erasure` (`SRV-424`, `SYNC-367`) |
| Erasures of thread names one channel keeps | 4 096 | Every census of every member reads them all, so the cap bounds that answer and the table. A delta names one thread at most (`MURMURE-894`), so a writer reaches it only over thousands of deltas, each under the rate of the relay. `ERASURES_MAX_PER_CHANNEL` in `ambre_protocol::thread_erasure` (`SRV-433`) |
| Direct messages one account creates in a rolling day | 50 | Each asks every member who shares no space with the creator, so the cap bounds the requests one account sets off. A record of each creation outlives the channel, so a delete frees no place. The owner set the figure on 2026-12-17. `DIRECT_MESSAGES_PER_DAY` in `ambre_server::db::consent` (`SRV-441`) |
| Channels that hold a row of one account | 2 000 | The listing of channels serves each of them, so the cap bounds that answer. A pending row counts, as the member lists it once they accept. An add past it answers 409 and adds no row. The owner set the figure on 2026-12-17. `CHANNELS_PER_ACCOUNT` in `ambre_server::db::consent` (`SRV-442`) |
| Direct message requests that wait for one account | 100 | The listing of requests serves each of them, so the cap bounds that answer and what strangers ask of one account. A request past it answers 409 and writes nothing. The owner set the figure on 2026-12-17. `PENDING_REQUESTS_PER_ACCOUNT` in `ambre_server::db::consent` (`SRV-443`) |
| Murmure thread names per delta | 1 | A link names one thread, in its root or in the record of a locked one. A writer who names threads faster than an owner erases them then pays one delta per name. `MAX_THREAD_NAMES_PER_DELTA` in `ambre-murmure` (`MURMURE-894`) |
| Murmure fresh link receipts, per thread | 1 per member of the channel | The key of each entry names its thread and its writer, and that writer alone writes it (`MURMURE-739`). A hostile member thus fills one entry, which shadows no receipt that counts, and the bound evicts nothing. An entry costs about 200 bytes: 128 of hex, and a key of two identifiers |
| Murmure pins per channel | 50 | A pinned list longer than a screen stops being a list of what matters (`MURMURE-339`) |
| Murmure custom emoji, per space | 500, of 128 KB each at most | Every member loads the images the channel shows, so the cap bounds the space document and the images drawn |
| Murmure snapshot check, parts of an unsigned history it tries | 10 000 | `MAX_TRIES` in `ambre_murmure::logic::delta::vouching` (`MURMURE-950`). Two for each message of a full segment. Past it, the snapshot stays unchecked, so a hostile author buys a bounded wait. A first estimate, to measure on a phone |
| Murmure active segment, deltas past its latest snapshot | < 250, to measure on a phone | A cold open pays one inbound open (section 1, < 350 us) and one replay (section 1, < 250 us) for each. 250 of them cost about 150 ms of a phone cold open. Without a snapshot, a segment at its close replays 6250 deltas, fetched as 6250 objects. The relay asks for the snapshot (`SRV-038`). The phone figure assumes a phone about 7 times slower than the desktop: the ratio of the inbound open budget (350 us) to its desktop measure (50 us). The `Murmure measured on a phone` Story (`ambre-roadmap.md` E5) replaces that ratio with a measure |
| Light subscription, per document not held | < 1 KB | The key, the counters, the cursor and at most eight holes below it. `MAX_LIGHT_HOLES` in `ambre_sync::light` (`RESID-004`, `RESID-029`) |
| Avatar picture | 256 x 256 pixels, < 48 KB | A member list draws one per member, so the cap bounds the list of a large space (`PROFILE-005`) |
| Document or channel name | 128 characters, sealed in at most 697 bytes | Every listing of documents and of channels serves each sealed name, so the cap bounds a listing. The same cap as a display name. `SealedName::MAX_CHARS` in `ambre_core` (`SRV-230`, `SYNC-178`) |
| Name of a version | 80 characters | One line of the version panel. `DOC_VERSION_NAME_MAX_CHARS` in `ambre_core` (`VERSION-022`) |
| Channel topic | 128 characters | The header shows it on one line. The same cap as a name. `TOPIC_MAX_CHARS` in `ambre_bus` (`MURMURE-999`) |
| User settings document | < 256 KB, to measure | Pinned while the user is signed in (`SETTINGS-005`), and counted in the documents held in memory. The catalogue of `ambre-spec-user-settings.md section 3` weighs under 1 KB; the Murmure section takes the rest (`SETTINGS-006`) |
| Prose page serif | fetched on the first open of a Prose page or the first run set in the serif, never at boot; 405 000 bytes raw | Noto Serif in a Latin subset, regular, bold and italic, at `/fonts/` (`PROSE-UI-286`). By a ruling of the owner of 2026-12-16, it is the serif of every application (`CANVAS-107`). Charged to the fonts row above. On 2026-12-02, `stat` read 131 516, 132 056 and 141 428 bytes, and `brotli -q 11` 52 915, 53 414 and 57 787. `pyftsubset` cut them from Noto Serif 2.004, the Latin and Latin Extended blocks with no hinting |
| Sans medium | fetched the first time a text is shaped at weight 500 in the sans, never at boot; 283 272 bytes raw | Noto Sans Medium at `/fonts/`, the face of a shape label (`CANVAS-106`, `TOILE-315`). Charged to the fonts row above, and outside the first download: Main embeds none of its bytes (`CANVAS-018`). On 2026-12-10, `stat` read 283 272 bytes, and `brotli -q 11` 116 093, against 97 730 for the regular sans. `pyftsubset` cut it from Noto Sans 2.015, the unhinted file of `notofonts/notofonts.github.io` at `e454dbe`, to the codepoints of `NotoSans-Regular.ttf`, with no hinting |
| Metric faces | fetched one style at a time, when a run in that style names the family a face stands in for, never at boot | The seven faces of `CANVAS-101`, at `/fonts/`, unmodified upstream files (`CANVAS-102`). Charged to the fonts row above. On 2026-12-07, `stat` read the largest style of each face: Gelasio 160 812, Carlito 808 508, Caladea 84 492, Arimo 508 508, Tinos 597 880 and Cousine 308 292 bytes. On 2026-12-20, `stat` read EB Garamond 687 396 bytes. A document in regular Calibri adds 628 032 bytes, and the four styles of Carlito 2 734 244. The UI thread holds a second copy until the `The UI thread holds one copy of each font face` Story (`ambre-roadmap.md`) lands. Every style of every face, 11 681 996 bytes, passes the fonts row on its own |
| Color emoji font | loaded on first use, size to measure | Charged to the fonts row above. A full color emoji font weighs about 10 MB, so its size decides whether the fonts row still holds |

---

## 7. TOOLING

| Recipe | Target | Notes |
|---|---|---|
| `just fixtures` | ~30 s | A slow corpus is a corpus developers stop regenerating |
| `just fixtures-check` in CI | ~10 s | Holds only because the frozen set is capped at three per `doc_type`, and the check loads and migrates every one |
| Committed fixture artifact | 256 KB each, ~5 MB total | Indicative cap over `fixtures/current/` and `fixtures/frozen/`. The scale corpora are git-ignored and produced on demand (`ambre-spec-fixtures.md section 2`) |
| Interop input fixture | 64 KiB each, a ceiling | Each file under a `fixtures` directory of a crate, the `.expected` files included (`INTEROP-018`). A bigger file is a real document more often than a test case, and git carries it forever. On 2026-11-10, `just fixture-provenance` read 49 input files. The largest weighs 56 544 octets, `calamine/picture.xlsx`, and the 91 files of the fixture directories weigh 488 081 octets. A format that needs more raises this row in a reviewed edit |
| `just primitives`, the dependencies fresh, every workspace unit compiled again through the driver | 120 s, a ceiling | Measured on 2026-11-08 in a cloud container of 4 vCPU. The nine lint lines took 106 s after an earlier run of the gate, and 110 s right after `just lint` and `just lint-wasm`, 116 s for the whole recipe. The host line takes 29.5 s, the line of `ambre-belt` 2.2 s and the seven wasm lines 79 s, each printed by the gate. The spike timed the host library line alone at 9.3 s. A first run after a cold lint rebuilds the dependencies whose feature set differs, 7 min 50 s on the same day |
| `just primitives` after a one-line change to one crate, every other unit sealed (`ARCH-137`) | 120 s, a ceiling | Measured on 2026-12-20 on a workstation of 16 threads, the dependencies fresh, with `just primitives` and `time`. An unchanged workspace took 26 s, a line in the leaf `ambre-sfu` 27 s, and a line in `ambre-prose` 101 s, since 34 units read it. The gate before the seals took 462 s for the same `ambre-prose` line on the same machine. The first run in a new checkout or after a new driver reads every unit, 975 s with its dependencies cold |
| CI fast lane: a push of a branch other than `main`, from the start of the run to the end of its last job | 15 min | The lanes are `ambre-spec-testing.md section 7`. Before them, every push ran every job. Run 43574018216 of 2026-11-14, a branch push, took 60 min 29 s, set by `instructions` at 59 min 51 s. The jobs of today's fast lane took 18 min 59 s (`lint`), 21 min 58 s (`test-native`), 16 min 13 s (`test-wasm`), 5 min 13 s (`test-db`) and 26 s (`deny`). Each compiled every dependency again: `test-wasm` spent 9 min 40 s compiling and 30 s testing. Read from the job and step timestamps of the GitHub API. On 2026-11-14, in a cloud container of 4 vCPU, the build of `just test-native` took 15 min 42 s cold and 2 min 29 s from a `target/` that `just ci-cache prune` left, the `std` sources dated by `just ci-cache pin-std` after a fresh install: 31 workspace crates compiled, no dependency. With the lanes and the cache, run 43588651946 of 2026-11-14, a branch push on caches restored with a full match, took 12 min 19 s, set by `test-native` (10 min 9 s in `just test-native`). `lint` took 5 min 34 s, `test-wasm` 4 min 52 s, `test-db` 2 min 36 s and `deny` 27 s. No dependency compiled. Run 43585929042 before it, which filled the caches, took 28 min 55 s: a branch reads the caches of `main`, so a branch runs cold until `main` has run once under the `v1-rust` caches. On 2026-11-15, the branch pushes of the day took 9 min 13 s to 26 min 5 s. `test-native` set each one, from 8 min 53 s to 16 min 21 s, and a run that waited for a runner lost up to 10 min before its first job. The unit tests of `ambre-sfu` took 517 s of `test-native` in job 132759869196: the call simulation spends CPU alone, and the guard of `CALL-053` runs it four times. The `test` profile now builds `ambre-sfu` at `opt-level` 3, and the job no longer deletes the unused toolchains of the image, 99 s. Run 43719065570 of 2026-11-15, a branch push, took 8 min 14 s, set by `test-native` at 7 min 56 s, of which 195 s of `ambre-sfu` tests. The runner kept 79 GB free, and `target/` weighed 7.3 GB |
| CI full lane: a push of `main` or a pull request, each job counted from its start, never from its time in the queue | 30 min | The same run set the full lane too: 60 min 29 s. Its longest jobs were `instructions` (59 min 51 s for 26 counts on 4 cores), `test-browser` on Chrome (36 min 35 s, of which 23 min 17 s of belt tests one at a time) and on Firefox (26 min 39 s). The lane now counts the instructions in four shards and runs the belt of each engine in two parts. Run 43590023650 of 2026-11-14, a manual dispatch on a branch, built every full-lane job cold: no cache of `main` existed under `v1-rust`, and a branch writes none. Its shards of `instructions` took 12 min 41 s to 16 min 2 s. The Chrome part of Murmure took 35 min 44 s, of which 13 min 16 s of belt tests, and the Firefox part of the rest 22 min 58 s. `fuzz` took 15 min 20 s and `size` 10 min 48 s. With 26 jobs queued at once, one shard started 21 min after the run: the lane holds its row only when the nightly jobs do not share its runners. Run 43701241023 of 2026-11-15, a push of `main` on warm caches, took 20 min 58 s. It was set by `instructions` (1) at 19 min 43 s, then `instructions` (0) at 19 min 36 s and `test-browser` on Chrome, the rest, at 18 min 51 s. On 2026-12-02, the push of `main` at 4600d28a ran the Chrome part of the rest for 40 min, and the limit cancelled it. Its runner image held a stable Rust the others did not, so it restored no cache and built for 22 min 43 s. Its tests ran 16 min 28 s, and none hung. On warm caches the same part had taken 23 min 24 s to 25 min 36 s of tests in the six runs before, and the Firefox part 9 min 29 s. Chrome now runs its belt in four parts of about 9 to 14 min of tests. On 2026-12-03, the push of `main` at af519a8f ran beside the pull request of the same head, run 47045858947 beside 47045799308. Its browser lanes started 12 to 26 min after the run, behind the jobs of the pull request, and the Chrome part of the documents took 37 min 07 s: its runner restored no cache and built for 21 min 40 s, then ran its tests for 14 min 21 s, against 13 min 33 s on 2230338d with a cache. A browser lane of the push of `main` now cancels the lane of a pull request, and a pull request whose head `main` holds builds none |
| CI Rust cache: the entries a run of `main` saves, in all | 10 GB, a ceiling | The free cache of a GitHub repository holds 10 GB, and GitHub removes an entry that no job read for seven days (`ARCH-144`, `ambre-spec-testing.md section 7`). On 2026-12-03, run 47045858947 of `af519a8f`, the Chrome part of the documents restored no cache and built for 21 min 40 s. Not measured yet under the shared entries. Each `rust-cache` step logs `Cache Size` when it restores or saves an entry, and `just ci-cache prune` logs the MiB it keeps before the save |
| CI workflow `devcontainer`: the image, the stack and the probe | 60 min, a ceiling | The workflow runs outside the lanes, on a push that changes the dev container and nightly (`ambre-spec-testing.md section 7`). Measured on 2026-11-14 in a cloud container of 4 vCPU, by hand: the image built in about 10 min with no layer cache, 9 min of it compiling Trunk and `just`. In the container, the relay built cold in 5 min 10 s and the client in about 11 min, then `scripts/dev_stack.py probe` passed. CI run 43651629322 of 2026-11-14 took 20 min: the image in 7 min 26 s with no layer cache, the stack and the probe in 12 min 4 s |

---

## 8. POLICY DURATIONS

A duration a rule waits on before it acts. Each figure is a first estimate, to measure.

| Duration | Target | Why this order of size | Method |
|---|---|---|---|
| Grace period before a closing Murmure segment is finalized | 24 h | a typo fix lands within minutes, so a day keeps every recent edit out of a sealed segment | `FINALIZE_GRACE` in `ambre_server::routes::channels`, counted from the close and from the latest delta (`SRV-199`) |
| Ceiling of the grace of a closing Murmure segment, from its close | 7 days | one writer who sends a delta within each grace would otherwise keep the segment open for ever, so a week bounds the growth of the active segment (audit `W642`) | `FINALIZE_GRACE_CEILING` in `ambre_server::routes::channels` (`SRV-412`) |
| Requests of the sign-in tier, one address | 60 in 60 s | an office of tens of members signs in at one hour behind one address. A refresh token is random and a sign-in runs at the provider, so the figure bounds load and stops no guess (`SRV-508`) | `RateLimitCategory::limits` in `ambre_server::middleware::rate_limit` |
| Renewals, one account | 10 in 60 s | an access token lives fifteen minutes, so ten devices of one account renew in one minute at most when all wake together (`SRV-507`) | `RateLimitCategory::limits` in `ambre_server::middleware::rate_limit` |
| Openings of the connection, one address | 60 in 60 s | a browser sends no token on that request, so the members of an office share the window of their address. Sixty admits them all when their network returns (`SRV-508`) | `RateLimitCategory::limits` in `ambre_server::middleware::rate_limit` |
| Ordinary requests, one caller | 300 in 60 s | a page that opens reads tens of rows, and the read cursors add one request a second (`SRV-508`) | `RateLimitCategory::limits` in `ambre_server::middleware::rate_limit` |
| Deadline of one request of the relay to the identity provider | 10 s | a provider answers a discovery, a code exchange or a key fetch in well under a second, so ten seconds admits a slow network and holds no sign-in open for long (`SRV-296`) | `PROVIDER_DEADLINE` in `ambre_server::oidc` |
| Shortest interval between two fetches of the key set of one identity provider | 60 s | a provider rotates its key in days, so one fetch a minute follows a rotation within a minute. A stream of tokens under forged key ids then draws one fetch a minute at most (`SRV-342`) | `KEYS_REFRESH_INTERVAL` in `ambre_server::oidc` |
| Clock skew between the relay and an identity provider | 60 s | the clocks of two servers synchronised by their operating systems differ by seconds. A minute admits that, and an identity token lives minutes (`SRV-341`) | `PROVIDER_CLOCK_SKEW` in `ambre_server::oidc` |
| Murmure message grouping span | 5 min | consecutive messages of one author inside the span share one header, as every chat product groups them | `GROUP_SPAN` in `ambre_murmure::list` (`MURMURE-183`) |
| Refresh period of the presence in a space or a channel | 60 s | a member list needs a state per minute, and the relay then writes one entry per member per minute (`MURMURE-445`, `MURMURE-126`) | `REFRESH_PERIOD` in `ambre_murmure::members` |
| Presence expiry in a space or a channel | 180 s | three refresh periods: one for the tick that dates a sample, one for a lost sample, one for two timers drifting apart (`MURMURE-445`, `MURMURE-126`) | `PRESENCE_EXPIRY` in `ambre_murmure::members` |
| Tick of an open channel | 1 s | a typing indicator lasts seconds, so its expiry needs a clock finer than it (`MURMURE-124`) | `TICK_PERIOD` in `ambre_murmure::watchers` |
| Join clock skew: how far the clock of a later joiner may lag behind the clock of a participant | 60 s | the clocks of two devices synchronised by their operating systems differ by seconds. A minute admits that, and refuses a replayed join of a session that ended before the participant joined (`CALL-124`) | `JOIN_CLOCK_SKEW` in `ambre_sync::call` |
| Delay before a Murmure client fetches again a successor that failed to open | 1 s, doubled at each failure, five failures at most | a successor fetched before its first update lands within a second, and a relay down for minutes is not asked each tick (`MURMURE-482`) | `SUCCESSOR_RETRY` in `ambre_murmure::channel` |
| Refresh period of a typing indicator | 3 s | one sample per few seconds of typing, against one per keystroke (`MURMURE-124`) | `TYPING_REFRESH` in `ambre_murmure::watchers` |
| Typing indicator expiry | 6 s | two refresh periods: one for the tick that dates a sample, one for a lost sample (`MURMURE-124`) | `TYPING_EXPIRY` in `ambre_murmure::watchers` |
| Longest wait of a leave of a direct message for its line | 5 s | the relay sends a line back within a second, so five seconds admit a slow network, and a lost line holds a leave no longer (`MURMURE-1002`) | `LEAVE_LINE_WAIT` in `ambre_murmure` |
| Idle delay before a member shows as away | 10 min | a short break keeps a member online, and a meeting marks them away | **none exists** |
| Finalize lease | 30 s | long enough to encode, seal and upload one segment of about 2 MB | `FINALIZE_LEASE` in `ambre_server::routes::channels` (`SRV-119`), which the fold lease shares (`SRV-204`) |
| Answer deadline of the converter thread, images family | 45 s | three times the dearest images call on the target phone, rounded up to the next 5 s with 5 % to spare: a JPEG of 8192 by 8192 pixels, the Prose source bound, decoded upright down to the cache edge of 2048 px. On 2026-11-16, in an x86_64 cloud container of 4 vCPU, Intel Xeon at 2.30 GHz, host release build, by the commands of the next column: 10 642 561 413 instructions, 13.3 s at the phone rate of `scripts/instructions.py`. The native call took 0.79 s, best of three, about 5.5 s at the time ratio of 7 that `scripts/instructions.py` names. The deadline runs from the latest answer, under the family of the oldest job in flight (`ARCH-108`, `ARCH-127`) | `answer_deadline` in `ambre_logic::converter_thread`. The CI `instructions` job holds `images_largest` of `crates/ambre-convert/benches/instructions.rs` under 12 000 000 000, the deadline divided by 3. A photograph of 4032 by 3024 pixels, `images_dense`, counts 3 054 408 010 |
| Answer deadline of the converter thread, Office family | 40 s | three times the dearest Office call on the target phone, rounded the same way: the write of a sheet of 840 000 cells, whose part inflates to 32 772 106 bytes under the 32 MiB bound of `ambre_opc::MAX_PART_SIZE`. Half the cells are numbers, a quarter texts, a quarter formulas. On 2026-11-16, the same container: 10 035 483 151 instructions, 12.5 s at the phone rate; native, 1.45 s to 1.57 s. The read of the same file counts 8 273 978 111, native 0.69 s to 0.75 s. A Word body of 32 283 569 bytes counts 2 634 951 724 to read and 2 371 336 634 to write, native 0.37 s to 0.43 s and 0.21 s to 0.24 s | `answer_deadline` in `ambre_logic::converter_thread`. The CI `instructions` job holds `sheet_write_largest` of `crates/ambre-convert/benches/instructions.rs` under 10 666 666 666. A sheet of 100 000 cells, `sheet_write_dense`, counts 1 166 169 623 |
| Answer deadline of the converter thread, PDF family | 35 s | three times the dearest PDF call on the target phone, rounded the same way: the write of the Prose novel of the slice rows, 193 pages, with seven PNG photographs of 1182 by 1182 pixels, 28 MiB under the 32 MiB an export fetches. The module decodes and compresses each PNG again. On 2026-11-16, the same container, counted inside `ambre_pdf::document::write_document`: 7 979 577 555 instructions, 10.0 s at the phone rate; native, 0.86 s to 0.95 s. The copy of the request into the module falls outside the count. No bound holds the pages: each page of text adds about 6.6 ms at the phone rate, so a document past about 250 more pages with its pictures at the cap holds less than the margin of 3 | `answer_deadline` in `ambre_logic::converter_thread`. The CI `instructions` job holds `pdf_write_largest` of `crates/ambre-prose/benches/instructions.rs` under 9 333 333 333. The same novel with twenty small pictures, `pdf_write`, 198 pages, counts 1 045 410 730, native 0.11 s |
| Answer deadline of the converter thread, markup family | 30 s | the floor of every deadline: a deadline catches a thread that stopped, which is rare, so a shorter one catches it little sooner and fails more jobs that still work. The dearest markup call measured is the read of an HTML file at the 3.5 MiB bound of a Prose import. On 2026-11-16, the same container: 1 127 287 017 instructions, 1.4 s at the phone rate. A Markdown file at the bound counts 236 120 417. A write of Markdown or HTML has no bound and is not measured | `answer_deadline` in `ambre_logic::converter_thread`. The CI `instructions` job holds `html_largest` of `crates/ambre-convert/benches/instructions.rs` under 8 000 000 000 |
| Answer deadline of the converter thread, tables family | 45 s | three times the dearest tables call on the target phone, rounded as the images row: the read of a CSV file at the 8 MiB bound of an import, one field of one byte a line, so 4 194 304 records. On 2026-11-17, in an x86_64 cloud container, host release build, by `valgrind --tool=callgrind` over `csv_read_largest`: 10 522 858 129 instructions, 13.2 s at the phone rate of `scripts/instructions.py`. The native process took 1.5 s to 1.8 s, file built in. Ten short fields a line count a sixth of the dearest shape, twenty one-byte fields two fifths, and twenty empty fields a quarter. A write of CSV has no bound and is not measured. These counts predate the room of the read (`TRAME-IO-091`): a record past the grid now costs its parse alone, so the call can only cost less | `answer_deadline` in `ambre_logic::converter_thread`. The CI `instructions` job holds `csv_read_largest` of `crates/ambre-convert/benches/instructions.rs` under 12 000 000 000, the deadline divided by 3 (`ARCH-128`). A file of 10 000 common lines, `csv_read_dense`, counts 114 762 644 |
| Answer deadline of the converter thread, one run of a copy | 30 s | the floor of every deadline, as for markup. A document of 3 000 paragraphs, about 300 pages, took 0.16 s to 0.26 s to read and 0.34 s to 0.39 s to write. That was on 2026-12-25, in an x86_64 cloud container of 4 vCPU, host release build, best and worst of three. At the time ratio of 7 that `scripts/instructions.py` names, the write takes 2.7 s on the phone. The Logic thread exports the snapshot of the source in 18 ms to 21 ms. No phone was measured, and no bound holds the length of a document (`DUP-012`) | `FLOOR_DEADLINE` in `ambre_logic::converter_thread` |
| Answer deadline of the converter thread, versions family | 45 s | A document of 240 000 edits took 2.0 s to read at its oldest version, on 2026-12-26 in Chromium on a desktop. A phone about 7 times slower takes 14 s, and three times that is 42 s | `VERSIONS_DEADLINE` in `ambre-logic` |
| Work one automatic version covers | 1 h | A member finds a version of each hour they worked. A working day adds about 130 KB a year to a document, and a document edited day and night 540 KB | `AUTOMATIC_EVERY` in `ambre_crdt::versions` (`VERSION-003`) |
| Delay before the amendments of a segment fold into it | 7 days | a week batches the edits of one segment into one fold, and leaves three weeks of the erasure budget below for the confirmation | `FOLD_DELAY` in `ambre_server::routes::channels`, counted from the last fold or from the creation of the amendments (`SRV-206`); `FOLD_DELAY` in `ambre_murmure::channel`, which a client waits out after its own fold |
| Idle delay before a document's inline deltas move to a batch object | 24 h | a document untouched for a day is rarely opened within the next, and its tail then costs one object read | `IDLE_AFTER` in `ambre_server::hot_tail`, the delay the compaction pass reads (`SRV-152`) |
| Shortest interval between two replays of one document on one connection | 1 s | a reconnect asks once per document, so a second ask within the second is a client looping or an amplification attempt (`SRV-086`) | `REPLAY_MIN_INTERVAL` in `ambre_protocol::ws`, which the relay reads |
| Delay before Sync asks again for a stopped replay | 1 s, doubled at each stop, five stops at most | the first ask must outlast the replay interval above, or the relay drops it. Five stops wait 31 s in all, which outlasts a store that restarts, and a delta lost for good stops every ask (`SYNC-153`, `SYNC-154`) | `REPLAY_RETRY_BASE` and `REPLAY_RETRY_LIMIT` in `ambre_sync::websocket` |
| Shortest interval between two replay asks of one document Sync sends on one socket | 1.25 s | the asks must outlast the replay interval above, with a margin for the frames in flight. A watch and an open of one channel ask within the second (`SYNC-188`). A spacing at or under that interval fails the build (`SYNC-191`) | `REPLAY_ASK_SPACING` in `ambre_sync::websocket` |
| Period of the read cursor moves Sync sends | 1 s | the relay serves 300 REST requests a minute to one member. A member who reads a channel as it fills marks it read at each message, so a move per mark spends the whole budget at five messages a second. One move a second per document leaves most of it to the requests that carry content (`SYNC-269`) | `CURSOR_PERIOD` in `ambre_sync::cursors` |
| Delay before Sync sends again a delta the relay failed to sequence | 1 s, doubled at each failure since the last echo up to the fifth, then 30 s | five failures wait 31 s in all, which outlasts a clock store that restarts. Past them the page says that the edits wait, and a document asks the relay 120 times an hour. The creation of a new document keeps the same pace (`SYNC-159`, `SYNC-438`, `BUS-070`) | `RESEND_RETRY_BASE`, `RESEND_RETRY_LIMIT` and `RESEND_RETRY_PERIOD` in `ambre_sync::updates` |
| Edits that waited their turn, sent each second, per document | 32 | the relay serves 60 frames a second to a connection past a burst of 120. Half of it leaves room for the other frames. An hour offline at five keys a second leaves in ten minutes (`SYNC-424`) | `QUEUE_BATCH` in `ambre_sync::rekey` and `QUEUE_PERIOD` in `ambre_sync::updates` |
| Send window of a document's deltas | 25 ms | the client share of the inter-user budget is 50 ms (README). Outside the window, one key spends 24.55 ms of it on the targets of section 1: 2 ms for the Prose insert and its export, two hops between the instances at 1 ms each, 0.2 ms for the seal, 0.35 ms for the open, 2 ms for the import, 3 ms for a partial reflow and 15 ms for the display. The window takes the 25 ms left. A key typed alone waits for nothing, and a document sends at most 40 deltas a second (`SYNC-192`, `SYNC-193`) | `SEND_WINDOW` in `ambre_logic::send_window`; `ambre_logic::send_window::tests::no_key_waits_past_the_window` holds the wait on a simulated clock, and `ambre_logic::window_tests::a_held_delta_leaves_with_no_message` holds the wake of the thread |
| Age of the stored bytes a socket reads before it checks a delta against the storage cap | 30 s | the membership recheck of a socket waits as long, so one read of the register a document per half minute holds both, and the deltas of a burst add to the count the socket holds. An owner may pass the cap by the deltas of other sockets inside that age (`SRV-384`) | `STORED_BYTES_TTL` in `ambre_server::storage_cap` |
| Warning window before the relay deletes a document on its retention | 7 days | a week leaves a user who opens the document weekly one chance to export it (`CHROME-480`). A retention set or shortened on a running instance waits it out before it deletes (`SRV-388`) | `WARNING_WINDOW` in `ambre_server::retention` |
| Delay a deleted document waits in the trash before the relay erases it | 30 days | a month covers a holiday, and the erasure request of a user expects an answer within a month. The owner of a full account does not wait: an erasure from the trash gives the bytes back at once (`SRV-459`, `SRV-460`) | `TRASH_DELAY` in `ambre_core::trash` |
| Age of a delete in a catalogue before a client clears it from a live channel | 24 h | the delete writes its date before the relay answers, so a younger one can belong to a request on its way. A date on a live channel hides nothing, so the wait costs no user anything (`MURMURE-964`) | `HEAL_DELAY` in `ambre_murmure::logic::runtime::spaces::trash` |
| Delay before the relay erases a draft that never took its name | 24 h | a copy takes seconds, and a day covers a laptop closed in the middle of one. Until then its bytes count against the cap of a user who cannot see it (`SRV-463`) | `DRAFT_DELAY` in `ambre_server::trash` |
| Goal of one delta the Logic thread sends | 1 MiB | a quarter of the largest delta the relay takes, so the seal and a delta of one large operation keep their room. A copy of a long document or a large import then leaves in tens of deltas (`DUP-009`, `SYNC-425`) | `DELTA_GOAL` in `ambre_logic::delta_cut` |
| Largest edit the Sync worker seals | 2.5 MiB | the relay takes 4 MiB. An update of Murmure grows to the next multiple of 1 MiB (`ZK-067`), 3 MiB here, so no sealed delta closes the socket (`SYNC-426`) | `LARGEST_BODY` in `ambre_sync::updates` |
| Coalescing delay of the user settings, per device | 1 s | a fold or a side clicked several times in a second is one choice, so one delta carries it, and the relay learns one instant instead of each click (`SETTINGS-036`) | **none exists** |
| Margin before the announced expiry of an access token at which Sync renews it | 60 s | twice the request deadline of Sync: the renewal may take one, and a request sent under the old token just before it may take the other. Both land while the old token lives (`SYNC-183`) | `RENEWAL_MARGIN` in `ambre_sync::renewal` |
| Delay before Sync renews a kept session again at boot, after a failure that is no `401` | 1 s, doubled at each failure, five failures at most | five failures wait 31 s in all, which outlasts a relay that restarts and most rate-limit windows, while the page waits on the sign-in screen. Past the budget the record stays for the next boot (`SRV-331`) | `RESUME_RETRY_BASE` and `RESUME_RETRY_LIMIT` in `ambre_sync::kept` |
| Delay between a Murmure delete after the finalization and its erasure | < 30 days | the re-finalization runs in batches, and an erasure request expects an answer within a month | **none exists**: `FOLD_DELAY` bounds the wait for a fold (`SRV-206`), and nothing yet measures the confirmation after it (`SRV-208`) |
