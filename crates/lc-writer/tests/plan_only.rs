//! A run limited to some photos ([`WriteInput::only`]) and the per-photo
//! overwrite ([`WriteInput::overwrite_photos`]).

use lc_writer::live::{LivePhoto, LiveState};
use lc_writer::plan::{Plan, Step, WriteInput, plan};
use lc_writer::state::{CollectionEntry, EntryKind, PhotoFields, State};
use model::{
    Collection, CollectionKind, Keyword, Photo, QuickCollection, Rating, SmartCollection,
    SmartCombine, SmartRules, Stack,
};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

fn kw(parts: &[&str]) -> Keyword {
    Keyword::new(parts.iter().map(|s| s.to_string()).collect()).unwrap()
}

fn photo(id: i64) -> Photo {
    Photo::new(
        format!("/Users/example/Pictures/{id}.jpg"),
        id,
        Rating::new(3).unwrap(),
    )
    .with_global_id(format!("g{id}"))
}

fn collection(id: i64, kind: CollectionKind, parent: Option<i64>, members: &[i64]) -> Collection {
    Collection {
        lightroom_id: id,
        name: format!("c{id}"),
        kind,
        parent,
        members: members.to_vec(),
    }
}

/// Three photos, each with its own keyword; a folder with an album of
/// photos 1 and 2, another album of photo 3; a stack of 1 and 2 and one of
/// 3 alone with 2 unused; photos 1 and 3 in the Quick Collection.
fn library() -> WriteInput {
    let photo_keywords: BTreeMap<i64, Vec<Keyword>> = [
        (1, vec![kw(&["A", "One"])]),
        (2, vec![kw(&["Two"])]),
        (3, vec![kw(&["Three"])]),
    ]
    .into();
    WriteInput {
        photos: vec![photo(1), photo(2), photo(3), photo(4), photo(5)],
        keywords: vec![kw(&["A"]), kw(&["A", "One"]), kw(&["Two"]), kw(&["Three"])],
        photo_keywords,
        collections: vec![
            collection(10, CollectionKind::Folder, None, &[]),
            collection(11, CollectionKind::Album, Some(10), &[1, 2]),
            collection(12, CollectionKind::Album, None, &[3]),
        ],
        stacks: vec![
            Stack {
                lightroom_id: 20,
                members: vec![1, 2],
                collapsed: false,
            },
            Stack {
                lightroom_id: 21,
                members: vec![4, 5],
                collapsed: false,
            },
        ],
        quick: Some(QuickCollection {
            lightroom_id: 30,
            members: vec![1, 3],
        }),
        smart: vec![SmartCollection {
            lightroom_id: 40,
            name: "smart".into(),
            parent: None,
            rules: SmartRules {
                combine: SmartCombine::Intersect,
                rules: Vec::new(),
            },
        }],
        ..WriteInput::default()
    }
}

fn only(mut input: WriteInput, ids: &[i64]) -> WriteInput {
    input.only = Some(ids.iter().copied().collect());
    input
}

fn run(input: &WriteInput, state: &State) -> Plan {
    plan(input, state, &BTreeSet::new())
}

/// Every step as a short text.
fn steps(p: &Plan) -> Vec<String> {
    p.steps
        .iter()
        .map(|s| match s {
            Step::CreateKeyword { path, .. } => format!("keyword {path}"),
            Step::Import { global_id, .. } => format!("import {global_id}"),
            Step::VirtualCopy { global_id, .. } => format!("copy {global_id}"),
            Step::Update {
                global_id, command, ..
            } => format!("{command} {global_id}"),
            Step::CreateAlbum { collection_id, .. } => format!("album {collection_id}"),
            Step::GroupStack { stack_id, gids } => format!("stack {stack_id} {gids:?}"),
            Step::AddMembers {
                collection_id,
                gids,
            } => format!("add {collection_id} {gids:?}"),
            Step::RemoveMembers {
                collection_id,
                gids,
            } => format!("remove {collection_id} {gids:?}"),
            Step::QuickAdd { gids } => format!("quick {gids:?}"),
            Step::CreateSmart { collection_id, .. } => format!("smart {collection_id}"),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn only_the_selected_photo_with_its_keywords_and_memberships() {
    let got = steps(&run(&only(library(), &[1]), &State::default()));
    assert_eq!(
        got,
        [
            "keyword A",
            "keyword A|One",
            "import g1",
            "photo.rate g1",
            "photo.setMeta g1",
            "album 10",
            "album 11",
            "add 11 [\"g1\"]",
            "quick [\"g1\"]",
        ],
        "no stack: photo 2 is not in the library yet"
    );
}

#[test]
fn a_stack_is_grouped_with_the_members_the_library_has() {
    let mut state = State::default();
    state.record("g2", 2, json!(102), PhotoFields::imported_default());
    let got = steps(&run(&only(library(), &[1]), &state));
    assert!(
        got.contains(&"stack 20 [\"g1\", \"g2\"]".to_string()),
        "{got:?}"
    );
    assert!(!got.iter().any(|s| s.ends_with("g2")), "{got:?}");
}

#[test]
fn other_members_of_an_album_are_not_removed_or_added() {
    let mut state = State::default();
    for id in [1, 2, 3] {
        state.record(
            format!("g{id}").as_str(),
            id,
            json!(100 + id),
            PhotoFields::imported_default(),
        );
    }
    // Album 11 held photo 3 too, which has left it in Lightroom.
    state.record_collection(
        11,
        CollectionEntry {
            lightcraft_id: json!(500),
            kind: EntryKind::Album,
            name: "c11".into(),
            parent: Some(10),
            members: vec!["g3".into()],
            rules: None,
        },
    );
    let got = steps(&run(&only(library(), &[1]), &state));
    assert!(got.contains(&"add 11 [\"g1\"]".to_string()), "{got:?}");
    assert!(!got.iter().any(|s| s.starts_with("remove")), "{got:?}");

    let got = steps(&run(&only(library(), &[3]), &state));
    assert!(got.contains(&"remove 11 [\"g3\"]".to_string()), "{got:?}");
    assert!(!got.iter().any(|s| s.starts_with("add 11")), "{got:?}");
}

#[test]
fn a_recorded_photo_missing_from_the_catalog_is_not_reported() {
    let mut state = State::default();
    state.record("gone", 99, json!(1), PhotoFields::imported_default());
    let p = run(&only(library(), &[1]), &state);
    assert!(p.removed_photos().is_empty());
    assert_eq!(run(&library(), &state).removed_photos().len(), 1);
}

#[test]
fn a_virtual_copy_brings_a_master_the_library_does_not_have() {
    let mut input = library();
    let mut copy = photo(6);
    copy.master = Some(2);
    input.photos.push(copy);
    let input = only(input, &[6]);
    let p = run(&input, &State::default());
    assert_eq!(p.selected, Some([2, 6].into()));
    let got = steps(&p);
    assert!(got.contains(&"import g2".to_string()), "{got:?}");
    assert!(got.contains(&"copy g6".to_string()), "{got:?}");

    let mut state = State::default();
    state.record("g2", 2, json!(102), PhotoFields::imported_default());
    let p = run(&input, &state);
    assert_eq!(p.selected, Some([6].into()));
    assert!(!steps(&p).contains(&"import g2".to_string()));
}

#[test]
fn an_overwritten_photo_writes_its_conflicting_field() {
    let mut state = State::default();
    let mut last = PhotoFields::imported_default();
    last.rating = 1;
    state.record("g1", 1, json!(101), last.clone());
    state.record("g2", 2, json!(102), last);
    // LightCraft changed the rating of both to 5, Lightroom to 3.
    let lc = LivePhoto {
        rating: 5,
        flag: "none".into(),
        label: None,
        title: None,
        keywords: Default::default(),
        caption: None,
        copyright: None,
        creator: None,
        edited: false,
    };
    let mut input = WriteInput {
        photos: vec![photo(1), photo(2)],
        live: Some(LiveState {
            photos: [("g1".to_string(), lc.clone()), ("g2".to_string(), lc)].into(),
            ..LiveState::default()
        }),
        ..WriteInput::default()
    };
    assert_eq!(run(&input, &state).conflicts().len(), 2);
    input.overwrite_photos = [1].into();
    let p = run(&input, &state);
    assert_eq!(steps(&p), ["photo.rate g1"]);
    assert_eq!(p.conflicts().len(), 1);
    assert_eq!(p.conflicts()[0].photo, 2);
}
