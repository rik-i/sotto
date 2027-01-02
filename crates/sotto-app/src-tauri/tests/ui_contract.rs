//! Static contract between the UI scripts and their HTML templates.
//!
//! Every `getElementById("…")` in a page script must resolve to an element in the
//! matching HTML file. This catches broken markup/script pairings without launching
//! a webview.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

fn ui_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ui")
}

fn element_ids(html: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let mut rest = html;
    while let Some(pos) = rest.find("id=\"") {
        rest = &rest[pos + 4..];
        if let Some(end) = rest.find('"') {
            ids.insert(rest[..end].to_owned());
            rest = &rest[end..];
        }
    }
    ids
}

fn referenced_ids(js: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let needle = "getElementById(\"";
    let mut rest = js;
    while let Some(pos) = rest.find(needle) {
        rest = &rest[pos + needle.len()..];
        if let Some(end) = rest.find('"') {
            ids.insert(rest[..end].to_owned());
            rest = &rest[end..];
        }
    }
    ids
}

#[test]
fn every_script_element_id_exists_in_its_markup() {
    let dir = ui_dir();
    let pairs = [
        ("settings.js", "settings.html"),
        ("main.js", "index.html"),
        ("overlay.js", "overlay.html"),
    ];
    for (js_name, html_name) in pairs {
        let js = fs::read_to_string(dir.join(js_name)).expect(js_name);
        let html = fs::read_to_string(dir.join(html_name)).expect(html_name);
        let present = element_ids(&html);
        let missing: Vec<_> = referenced_ids(&js)
            .into_iter()
            .filter(|id| !present.contains(id))
            .collect();
        assert!(
            missing.is_empty(),
            "{js_name} references ids missing from {html_name}: {missing:?}"
        );
    }
}

#[test]
fn settings_script_handles_every_label_in_settings_markup() {
    // The settings page fills all visible text from the strings catalog; every
    // `id="label-…"` and `id="btn-…"` must be wired in the script.
    let dir = ui_dir();
    let js = fs::read_to_string(dir.join("settings.js")).expect("settings.js");
    let html = fs::read_to_string(dir.join("settings.html")).expect("settings.html");
    let present = element_ids(&html);
    for id in present {
        if id.starts_with("label-") || id.starts_with("btn-") {
            let wired = js.contains(&format!("\"{id}\"")) || js.contains(&format!("'{id}'"));
            assert!(wired, "settings.html element #{id} is not referenced by settings.js");
        }
    }
}
