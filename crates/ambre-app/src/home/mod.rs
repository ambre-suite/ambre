// ambre-app/src/home/mod.rs
// ============================================================================
// The home screen once a session holds (`ambre-spec-launcher.md` section 2,
// the home, part by part). `research/mockups/launcher.html` draws it. It holds
// the header of the shell, the navigation, the creation row and the list. A
// phone adds a tab bar on the bottom edge. One tree serves both widths: the
// stylesheet lays it out.
//
// The page arranges the rows the Sync thread already decrypted, and nothing
// else (`CHROME-122`). The pure rules live in `doc_list.rs`, which the host
// tier tests. This file binds them to the DOM.
// ============================================================================

use crate::doc_list::{self, DocItem, ListView, Recency, RowAction};
use ambre_bus::{DocType, RestCommand, Role};
use ambre_chrome::{ComposedName, For, Openness, Show};
use ambre_core::Flag as _;
use ambre_core::id::{Document, Id, Space};
use ambre_core::{Instant, Relayed, Sec, UnixMs, Validated};
use ambre_logic::app::LogicCommand;
use ambre_murmure::chrome::MurmureRelay;
use leptos::prelude::*;
use leptos_icons::Icon;
use leptos_router::hooks::use_navigate;
use wasm_bindgen::JsCast;

/// What the home shows of a listing that failed or dropped an entry.
mod failure;
/// The menu of a row, in the list and in the trash.
mod menu;
/// The rail of the home: the Ambre menu, the navigation and the spaces.
mod rail;
/// A row of the list: its details, what its menu does, its rename and its delete.
mod row;
/// The home screen: its state, its wiring and its view.
mod screen;
/// The trash of the user, and the path of each ask about it.
mod trash;

pub(super) use screen::{HomeProps, HomeState, HomeWiring, Listing, home_view};
pub(super) use trash::{hear, offer_undo, restore_words, send};

use screen::Network;
use screen::Place;
use screen::Reach;
use screen::Rows;
use screen::open_file_label;
use screen::tile;
