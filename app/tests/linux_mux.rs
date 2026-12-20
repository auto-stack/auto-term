// Add to tests/ in a disposable copy of the emitted Rust crate.
// Use the matching absolute AUTOTERM_ENGINE_DLL and a private bash profile.
#![cfg(target_os = "linux")]
include!("../src/main.rs");

#[test]
fn pane_exit_is_independent_of_focus() {
    let cfg = std::env::var("AUTOTERM_CONFIG").unwrap();
    assert!(std::path::Path::new(&cfg).is_absolute());
    let snapshot = || serde_json::from_str::<serde_json::Value>(&db::mux_snapshot()).unwrap();
    let tab = db::mux_init();
    assert!(tab > 0);
    let first = db::mux_focus_id();
    let second = db::mux_split(1);
    assert!(first > 0 && second > 0 && first != second);
    db::mux_focus(second);
    assert_eq!(db::mux_focus_id(), second);
    let before = snapshot();
    assert_eq!(before["panes"].as_array().unwrap().len(), 2);
    assert_eq!(before["panes"][0]["exited"], false);
    assert_eq!(before["panes"][1]["exited"], false);
    db::term_send("exit 37");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        db::get_lines();
        if db::term_exited() {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let exited = snapshot();
    db::mux_focus(first);
    db::get_lines();
    let focused = snapshot();
    assert!(!db::term_exited());
    let other_tab = db::mux_new_tab("");
    assert!(other_tab > 0);
    db::get_lines();
    let hidden = snapshot();
    assert_eq!(db::mux_close_tab(other_tab), 1);
    for pane in before["panes"].as_array().unwrap() {
        term::engine_free(pane["handle"].as_i64().unwrap());
    }
    for state in [exited, focused, hidden] {
        assert_eq!(state["panes"][0]["id"], first);
        assert_eq!(state["panes"][0]["exited"], false);
        assert_eq!(state["panes"][1]["id"], second);
        assert_eq!(state["panes"][1]["exited"], true);
    }
}
