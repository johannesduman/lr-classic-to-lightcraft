//! A run limited to one photo, through the fake control port: only that
//! photo is written, a later full run adds the rest once, and an unknown
//! photo is refused.

use lc_test_support::fake_lightcraft::{Config, FakeLightCraft};
use lr2lc_core::labels::LabelMode;
use lr2lc_core::{ErrorKind, Finished, Job, NoProgress, PhotoSelector, finish, prepare};
use lrcat_fixtures::write_keyword_edge_catalog_with_files;
use model::PathMappings;
use serde_json::Value;

struct Setup {
    _photos: tempfile::TempDir,
    _work: tempfile::TempDir,
    job: Job,
    fake: FakeLightCraft,
}

fn setup() -> Setup {
    let photos = tempfile::tempdir().unwrap();
    let catalog = write_keyword_edge_catalog_with_files(photos.path()).unwrap();
    let work = tempfile::tempdir().unwrap();
    let library = work.path().join("Test.lightcraft");
    let fake = FakeLightCraft::start(Config::new(&library));
    let job = Job {
        catalog,
        mappings: PathMappings::default(),
        labels: LabelMode::Auto,
        library: Some(library),
        apply: true,
        port: fake.port(),
        allow_xmp: false,
        overwrite_develop: false,
        areas: lr2lc_core::Areas::ALL,
        anonymize: false,
        existing: Default::default(),
        removed: Default::default(),
        photos: Vec::new(),
        overwrite_photos: Vec::new(),
    };
    Setup {
        _photos: photos,
        _work: work,
        job,
        fake,
    }
}

fn run(job: &Job) -> Finished {
    let prepared = prepare(job, &mut NoProgress).unwrap();
    let done = finish(job, prepared, &mut NoProgress).unwrap();
    done.result().unwrap();
    done
}

fn report(done: &Finished) -> Value {
    serde_json::from_str(&done.report_json()).unwrap()
}

#[test]
fn one_photo_is_written_and_a_full_run_adds_the_rest_once() {
    let mut s = setup();
    let first = prepare(&s.job, &mut NoProgress)
        .unwrap()
        .input
        .photos
        .iter()
        .find(|p| p.global_id.is_some() && p.master.is_none())
        .unwrap()
        .clone();
    s.job.photos = vec![PhotoSelector::Id(first.lightroom_id)];
    let done = run(&s.job);
    assert_eq!(s.fake.photos().len(), 1, "{:?}", s.fake.photos());
    let r = report(&done);
    assert_eq!(r["photo_counts"]["total"], 1, "{}", r["photo_counts"]);
    assert_eq!(r["photo_counts"]["transferred"], 1);
    let entries = r["entries"].as_array().unwrap();
    assert!(
        entries.iter().any(|e| e["code"] == "photo_selection"),
        "{entries:?}"
    );
    assert!(
        entries
            .iter()
            .all(|e| e["photo"].is_null() || e["photo"] == first.lightroom_id),
        "no entry about another photo: {entries:?}"
    );
    assert!(done.writer_summary.contains("photos: 1 selected of "));

    // The same photo by its global id: nothing left to do.
    s.job.photos = vec![PhotoSelector::from(first.global_id.as_deref().unwrap())];
    let writes = s.fake.write_commands().len();
    run(&s.job);
    assert_eq!(s.fake.write_commands().len(), writes);

    s.job.photos.clear();
    let done = run(&s.job);
    let all = prepare(&s.job, &mut NoProgress).unwrap().input.photos;
    assert_eq!(
        s.fake.photos().len(),
        all.iter().filter(|p| p.master.is_none()).count()
    );
    assert_eq!(report(&done)["writer"]["photos_existing"], 0);
}

#[test]
fn a_photo_the_catalog_does_not_hold_is_refused() {
    let mut s = setup();
    for selector in ["987654", "no-such-global-id"] {
        s.job.photos = vec![PhotoSelector::from(selector)];
        let Err(e) = prepare(&s.job, &mut NoProgress) else {
            panic!("{selector} must be refused");
        };
        assert_eq!(e.kind, ErrorKind::Photo);
        assert_eq!(e.to_string(), format!("no photo {selector} in the catalog"));
    }
    assert!(s.fake.commands().is_empty());
}
