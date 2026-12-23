//! A Magic Wand click whose Tolerance the drag, or the options bar's field, goes on changing.

use craft::behavior::{Cursor, PaintedCursor};
use egui::Modifiers;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use photocraft_geom::Rect;
use serde_json::json;

use crate::PhotocraftApp;
use crate::canvas::testing::{control, frame, in_gesture, key, tool_event_response};
use crate::canvas::{ToolEvent, tool_event};
use crate::state::Tool;

/// The middle of the document, where the tests click.
const CLICK: [f64; 2] = [210.0, 50.0];

/// A grey staircase of 20 px columns, 10 levels apart, and the Magic Wand with a Tolerance that takes one column on
/// each side of the clicked one.
fn app() -> Box<PhotocraftApp> {
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), crate::Services::default());
    open_staircase(&mut app);
    app.ui.tool = Tool::MagicWand;
    app.ui.tool_options.anti_alias = false;
    app.ui.tool_options.tolerance = 12.0;
    app
}

fn open_staircase(app: &mut PhotocraftApp) {
    app.run("file.new", json!({"width": 400, "height": 100, "background": "white"})).unwrap();
    let background = app.session.active().unwrap().doc.layers[0].id;
    app.session
        .edit("paint", |doc, _| {
            for k in 0..20 {
                let v = f32::from(20 + 10 * k as u8) / 255.0;
                doc.layer_mut(background).unwrap().surface_mut().unwrap().fill_rect(Rect::new(20 * k, 0, 20 * k + 20, 100), &[v, v, v, 1.0]);
            }
            Ok(())
        })
        .unwrap();
    app.sync_views();
}

fn down(app: &mut PhotocraftApp, mods: Modifiers) {
    tool_event(app, ToolEvent::Down { x: CLICK[0], y: CLICK[1], pressure: 1.0 }, mods);
}

/// Moves the held pointer `dx` document pixels to the right of the click.
fn drag_to(app: &mut PhotocraftApp, dx: f64) {
    tool_event(app, ToolEvent::Move { x: CLICK[0] + dx, y: CLICK[1], pressure: 1.0 }, Modifiers::NONE);
}

fn up(app: &mut PhotocraftApp, dx: f64) {
    tool_event(app, ToolEvent::Up { x: CLICK[0] + dx, y: CLICK[1] }, Modifiers::NONE);
}

fn click(app: &mut PhotocraftApp) {
    down(app, Modifiers::NONE);
    up(app, 0.0);
}

/// The width of the selection, 0 for none.
fn width(app: &PhotocraftApp) -> i32 {
    app.session.active().unwrap().doc.selection.as_ref().map_or(0, |s| s.content_bounds().width() as i32)
}

fn steps(app: &PhotocraftApp) -> usize {
    app.session.active().unwrap().history.entries().len()
}

fn tolerance(app: &PhotocraftApp) -> f32 {
    app.ui.tool_options.tolerance
}

/// Runs frames until `done`: the selection waits a moment between two runs of the wand before it follows a held drag.
fn until(app: &mut PhotocraftApp, done: impl Fn(&PhotocraftApp) -> bool) {
    for _ in 0..400 {
        if done(app) {
            return;
        }
        pass_time(app);
    }
    panic!("the selection did not follow the Tolerance");
}

fn pass_time(app: &mut PhotocraftApp) {
    std::thread::sleep(std::time::Duration::from_millis(5));
    frame(app);
}

#[test]
fn a_sideways_drag_grows_and_shrinks_the_selection_in_one_step() {
    let mut app = app();
    let before = steps(&app);
    down(&mut app, Modifiers::NONE);
    let (clicked, clicked_tolerance) = (width(&app), tolerance(&app));
    assert!(clicked > 0, "the press selects");

    drag_to(&mut app, 100.0);
    until(&mut app, |app| width(app) != clicked);
    let (grown, raised) = (width(&app), tolerance(&app));
    assert!(grown > clicked && raised > clicked_tolerance, "right grows it: {clicked} to {grown}, Tolerance {raised}");

    drag_to(&mut app, -100.0);
    up(&mut app, -100.0);
    assert!(width(&app) < clicked && tolerance(&app) < clicked_tolerance, "left shrinks it: {} from {clicked}", width(&app));
    assert_eq!(steps(&app), before + 1, "one step");
    app.run("edit.undo", json!({})).unwrap();
    assert_eq!(width(&app), 0, "one Undo takes it back");
}

/// Adding by dragging must be able to give back what a wider part of the same drag took.
#[test]
fn an_added_area_shrinks_back_to_the_selection_before_the_press() {
    let mut app = app();
    app.run("select.rect", json!({"x": 0, "y": 0, "width": 10, "height": 100})).unwrap();
    app.ui.set_selection_mode(1);
    let covered = |app: &PhotocraftApp| {
        let row = photocraft_algo::selection::mask_from_surface(app.session.active().unwrap().doc.selection.as_ref(), Rect::new(0, 50, 400, 51));
        row.iter().filter(|v| **v > 0.5).count()
    };
    down(&mut app, Modifiers::NONE);
    let clicked = covered(&app);
    drag_to(&mut app, 150.0);
    until(&mut app, |app| covered(app) > clicked);
    up(&mut app, 0.0);
    assert_eq!(covered(&app), clicked);
}

#[test]
fn a_click_that_does_not_go_sideways_keeps_the_tolerance() {
    let mut app = app();
    click(&mut app);
    let clicked = (width(&app), tolerance(&app));
    app.run("select.deselect", json!({})).unwrap();
    down(&mut app, Modifiers::NONE);
    tool_event(&mut app, ToolEvent::Move { x: CLICK[0], y: 90.0, pressure: 1.0 }, Modifiers::NONE);
    tool_event(&mut app, ToolEvent::Up { x: CLICK[0], y: 90.0 }, Modifiers::NONE);
    assert_eq!((width(&app), tolerance(&app)), clicked);
}

/// The pointer is over the selection the press made, where a new press would move the outline.
#[test]
fn the_wand_cursor_stays_while_the_drag_adjusts() {
    let mut app = app();
    down(&mut app, Modifiers::NONE);
    let to = ToolEvent::Move { x: CLICK[0] + 15.0, y: CLICK[1], pressure: 1.0 };
    let cursor = tool_event_response(&mut app, to, Modifiers::NONE).cursor;
    assert!(matches!(cursor, Some(Cursor::Painted(PaintedCursor::Tool { .. }))), "got {cursor:?}");
}

#[test]
fn escape_goes_back_to_the_press() {
    let mut app = app();
    down(&mut app, Modifiers::NONE);
    let pressed = (width(&app), tolerance(&app), steps(&app));
    drag_to(&mut app, 100.0);
    until(&mut app, |app| width(app) != pressed.0);
    key(&mut app, egui::Key::Escape, Modifiers::NONE);
    frame(&mut app);
    assert!(!in_gesture(&app));
    assert_eq!((width(&app), tolerance(&app), steps(&app)), pressed);
    up(&mut app, 100.0);
    assert_eq!((width(&app), tolerance(&app), steps(&app)), pressed, "the rest of the press does nothing");
}

#[test]
fn an_undo_during_the_drag_ends_the_adjustment() {
    let mut app = app();
    down(&mut app, Modifiers::NONE);
    let pressed = tolerance(&app);
    app.run("edit.undo", json!({})).unwrap();
    let undone = steps(&app);
    drag_to(&mut app, 100.0);
    up(&mut app, 100.0);
    assert_eq!((width(&app), steps(&app), tolerance(&app)), (0, undone, pressed));
}

#[test]
fn a_document_switch_during_the_drag_leaves_the_other_document_alone() {
    let mut app = app();
    open_staircase(&mut app);
    app.run("select.rect", json!({"x": 0, "y": 0, "width": 30, "height": 100})).unwrap();
    app.run("document.activate", json!({"document": 0})).unwrap();
    app.sync_views();
    down(&mut app, Modifiers::NONE);
    let pressed = tolerance(&app);
    drag_to(&mut app, 100.0);
    app.run("document.activate", json!({"document": 1})).unwrap();
    app.sync_views();
    let other = (width(&app), steps(&app));
    drag_to(&mut app, 150.0);
    up(&mut app, 150.0);
    assert_eq!((width(&app), steps(&app)), other);
    assert_eq!(tolerance(&app), pressed);
}

#[test]
fn a_whole_automated_gesture_ends_on_its_last_position() {
    let mut app = app();
    click(&mut app);
    let (clicked, before) = (width(&app), steps(&app));
    app.run("select.deselect", json!({})).unwrap();
    let events: Vec<_> = [("down", 0.0), ("move", 40.0), ("move", 120.0), ("up", 120.0)]
        .iter()
        .map(|(kind, dx)| json!({"kind": kind, "x": CLICK[0] + dx, "y": CLICK[1]}))
        .collect();
    control(&mut app, "ui.pointer", json!({"events": events}));
    assert!(width(&app) > clicked);
    assert_eq!(steps(&app), before + 2, "Deselect and one Magic Wand step");
}

/// Types `text` in the options bar's Tolerance field.
fn type_tolerance(mut app: Box<PhotocraftApp>, text: &str) -> Box<PhotocraftApp> {
    app.use_en_us_number_region_in_raw_ui();
    let mut h = Harness::builder().with_context(app.ctx().clone()).with_size(egui::vec2(1000.0, 60.0)).build_ui_state(
        |ui, app: &mut Option<Box<PhotocraftApp>>| {
            if let Some(app) = app {
                crate::panels::options_bar(app, ui);
            }
        },
        Some(app),
    );
    h.run_steps(4);
    h.get_by_role(Role::SpinButton).click();
    h.run_steps(4);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.into()));
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    let app = h.state_mut().take().unwrap();
    drop(h);
    assert_eq!(tolerance(&app).to_string(), text, "the field took the number");
    app
}

#[test]
fn editing_the_tolerance_field_adjusts_the_last_click() {
    let mut app = app();
    click(&mut app);
    let (clicked, before) = (width(&app), steps(&app));
    let mut app = type_tolerance(app, "60");
    until(&mut app, |app| width(app) > clicked);
    assert_eq!(steps(&app), before, "in the click's own step");
}

#[test]
fn editing_the_tolerance_field_leaves_other_steps_alone() {
    let interruptions: [fn(&mut PhotocraftApp); 3] = [
        |app| {
            app.run("select.inverse", json!({})).unwrap();
        },
        |app| {
            app.run("edit.undo", json!({})).unwrap();
        },
        |app| {
            crate::tool_memory::select(app, Tool::Lasso);
            frame(app);
            crate::tool_memory::select(app, Tool::MagicWand);
        },
    ];
    for (i, interrupt) in interruptions.into_iter().enumerate() {
        let mut app = app();
        click(&mut app);
        interrupt(&mut app);
        let before = (width(&app), steps(&app));
        let mut app = type_tolerance(app, "60");
        for _ in 0..40 {
            pass_time(&mut app);
        }
        assert_eq!((width(&app), steps(&app)), before, "case {i}");
    }
}

/// With Live Tolerance off the wand only clicks: a slip of the hand changes nothing, and the field is for the next click.
#[test]
fn with_live_tolerance_off_neither_the_drag_nor_the_field_adjusts_the_click() {
    let mut app = app();
    app.ui.tool_options.magic_wand_live_tolerance = false;
    down(&mut app, Modifiers::NONE);
    let clicked = (width(&app), tolerance(&app), steps(&app));
    drag_to(&mut app, 100.0);
    up(&mut app, 100.0);
    assert_eq!((width(&app), tolerance(&app), steps(&app)), clicked, "the drag");
    let mut app = type_tolerance(app, "60");
    for _ in 0..40 {
        pass_time(&mut app);
    }
    assert_eq!((width(&app), steps(&app)), (clicked.0, clicked.2), "the field");
}

/// The option is shared with the Paint Bucket and set by resets and presets, which are no edit of the click.
#[test]
fn a_tolerance_set_elsewhere_does_not_adjust_the_last_click() {
    let mut app = app();
    click(&mut app);
    let clicked = width(&app);
    app.ui.tool_options.tolerance = 60.0;
    for _ in 0..40 {
        pass_time(&mut app);
    }
    assert_eq!(width(&app), clicked);
}
