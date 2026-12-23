//! A Magic Wand call that repeats the current step's `coalesce` key adjusts that step: it ends on what one click with
//! the last Tolerance gives, whatever came before, and stays one History step and one step of a recorded action.

use photocraft_geom::Rect;
use serde_json::{Value, json};

use crate::Session;
use crate::actions_cmds::ActionsExt;

const WIDTH: i32 = 200;

/// A document with a grey staircase of 20 px columns, 10 levels apart, and the columns from 60 to 160 selected.
fn staircase() -> Session {
    let mut s = crate::session();
    s.execute("file.new", json!({"width": WIDTH, "height": 20, "background": "white"})).unwrap();
    let background = s.active().unwrap().doc.layers[0].id;
    s.edit("paint", |doc, _| {
        for k in 0..10 {
            let v = f32::from(100 + 10 * k as u8) / 255.0;
            doc.layer_mut(background).unwrap().surface_mut().unwrap().fill_rect(Rect::new(20 * k, 0, 20 * k + 20, 20), &[v, v, v, 1.0]);
        }
        Ok(())
    })
    .unwrap();
    s.execute("select.rect", json!({"x": 60, "y": 0, "width": 100, "height": 20})).unwrap();
    s
}

/// A click in the middle column at x 90.
fn wand(s: &mut Session, mode: &str, tolerance: u32, key: Option<&str>) {
    let mut params = json!({"x": 90, "y": 10, "tolerance": tolerance, "antiAlias": false, "mode": mode});
    if let Some(key) = key {
        params["coalesce"] = json!(key);
    }
    s.execute("select.magicWand", params).unwrap();
}

/// The coverage of one row of the selection.
fn selection(s: &Session) -> Vec<f32> {
    photocraft_algo::selection::mask_from_surface(s.active().unwrap().doc.selection.as_ref(), Rect::new(0, 10, WIDTH, 11))
}

fn steps(s: &Session) -> Vec<String> {
    s.active().unwrap().history.entries()
}

/// The selection one click in `mode` with `tolerance` makes.
fn one_click(mode: &str, tolerance: u32) -> Vec<f32> {
    let mut s = staircase();
    wand(&mut s, mode, tolerance, None);
    selection(&s)
}

#[test]
fn an_adjusted_click_ends_as_one_click_with_the_last_tolerance() {
    for mode in ["replace", "add", "subtract", "intersect"] {
        assert_ne!(one_click(mode, 5), one_click(mode, 60), "{mode}: the Tolerance matters here");
        for (first, last) in [(5, 60), (60, 5)] {
            let mut s = staircase();
            let (before, count) = (selection(&s), steps(&s).len());
            for tolerance in [first, 25, last] {
                wand(&mut s, mode, tolerance, Some("click"));
            }
            assert_eq!(selection(&s), one_click(mode, last), "{mode}: {first} to {last}");
            assert_eq!(steps(&s).len(), count + 1, "{mode}: one step");
            s.execute("edit.undo", json!({})).unwrap();
            assert_eq!(selection(&s), before, "{mode}: one Undo takes the click back");
        }
    }
}

/// The state before the step can be gone from the list, when the History keeps a single state.
#[test]
fn a_history_of_one_state_still_adjusts_from_before_the_click() {
    let mut s = staircase();
    s.active_mut().unwrap().history.max_states = 1;
    wand(&mut s, "add", 60, Some("click"));
    wand(&mut s, "add", 5, Some("click"));
    assert_eq!(selection(&s), one_click("add", 5));
}

#[test]
fn a_call_after_another_step_is_a_click_of_its_own() {
    let interruptions: [(&str, Value); 3] =
        [("select.modify.contract", json!({"radius": 2})), ("edit.purge.histories", json!({})), ("layer.new.layer", json!({}))];
    for (command, params) in interruptions {
        let mut s = staircase();
        wand(&mut s, "add", 60, Some("click"));
        s.execute(command, params).unwrap();
        s.execute("layer.select", json!({"layer": s.active().unwrap().doc.layers[0].id.0})).unwrap();
        let (kept, count) = (selection(&s), steps(&s).len());
        wand(&mut s, "add", 5, Some("click"));
        assert!(selection(&s).iter().zip(&kept).all(|(now, then)| now >= then), "{command}: adds to the selection as it is");
        assert_eq!(steps(&s).len(), count + 1, "{command}: a new step");
    }
}

#[test]
fn a_recorded_action_keeps_an_adjusted_click_once() {
    let mut s = staircase();
    s.execute("actions.record", json!({"name": "Wand"})).unwrap();
    wand(&mut s, "add", 60, Some("click"));
    wand(&mut s, "add", 5, Some("click"));
    wand(&mut s, "subtract", 5, Some("next click"));
    s.execute("actions.stop", json!({})).unwrap();
    let recorded: Vec<(String, Value)> = s.actions().list.actions()[0].steps.iter().map(|step| (step.command.clone(), step.params.clone())).collect();
    assert_eq!(
        recorded.iter().map(|(_, p)| (p["mode"].as_str(), p["tolerance"].as_u64())).collect::<Vec<_>>(),
        [(Some("add"), Some(5)), (Some("subtract"), Some(5))]
    );
    assert!(recorded.iter().all(|(_, p)| p.get("coalesce").is_none()), "playing it never adjusts a click: {recorded:?}");
}

/// A script may use one key for other commands too: what they did between two clicks stays, live and when played.
#[test]
fn another_command_with_the_same_key_is_kept_and_recorded() {
    let mut s = staircase();
    s.execute("actions.record", json!({"name": "Wand"})).unwrap();
    wand(&mut s, "add", 60, Some("k"));
    s.execute("select.rect", json!({"x": 0, "y": 0, "width": 10, "height": 20, "mode": "add", "coalesce": "k"})).unwrap();
    wand(&mut s, "subtract", 5, Some("k"));
    s.execute("actions.stop", json!({})).unwrap();
    let live = selection(&s);
    assert_eq!(live[5], 1.0, "the rectangle is still selected");
    let mut played = staircase();
    for step in &s.actions().list.actions()[0].steps {
        played.execute(&step.command, step.params.clone()).unwrap();
    }
    assert_eq!(selection(&played), live, "the action selects the same");
}

/// The wand samples the active layer, so the same key on another layer adjusts nothing.
#[test]
fn a_call_on_another_layer_adjusts_nothing() {
    let mut s = staircase();
    let click = |s: &mut Session| s.execute("select.magicWand", json!({"x": 90, "y": 10, "mode": "add", "coalesce": "click"})).unwrap()["adjusted"].clone();
    s.execute("layer.new.layer", json!({})).unwrap();
    assert_eq!([click(&mut s), click(&mut s)], [json!(false), json!(true)]);
    let background = s.active().unwrap().doc.layers[0].id.0;
    s.execute("layer.select", json!({"layer": background})).unwrap();
    assert_eq!(click(&mut s), json!(false));
}

/// A recording started between a click and its adjustment has no entry of the click to replace.
#[test]
fn a_recording_started_after_the_click_records_the_adjustment() {
    let mut s = staircase();
    wand(&mut s, "add", 60, Some("click"));
    s.execute("actions.record", json!({"name": "Wand"})).unwrap();
    wand(&mut s, "add", 5, Some("click"));
    s.execute("actions.stop", json!({})).unwrap();
    assert_eq!(s.actions().list.actions()[0].steps.len(), 1);
}
