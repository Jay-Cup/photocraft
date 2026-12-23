//! The Magic Wand's live Tolerance: after a click, dragging sideways with the button still down (right raises the
//! Tolerance, left lowers it) or editing the options bar's Tolerance field changes the selection that click made.
//!
//! Each change runs `select.magicWand` again with the click's own parameters, the new Tolerance and the click's
//! `coalesce` key, so the engine replaces the click's History step and combines with the selection from before it: one
//! click is one Undo step, however often it is adjusted. Agents do the same by repeating the command with one key.
//!
//! The drag gesture and running the wand again from the selection before the press are adapted from
//! storytold/photocraft PR 9350 by erenova.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use craft::behavior::geometry::SelectionOperation;
use craft::behavior::kurbo::Point;
use craft::ui::canvas::{ToolContext, ToolPointer};
use photocraft_engine::selection_cmds::wand_step;
use serde_json::{Value, json};
use web_time::Instant;

use crate::PhotocraftApp;

/// Tolerance levels per screen point of sideways drag.
const LEVELS_PER_POINT: f32 = 0.5;

/// The least time between two runs of the wand while the Tolerance keeps changing.
const MIN_INTERVAL: Duration = Duration::from_millis(33);

/// A Magic Wand click: where, and how it combines with the selection.
pub(super) struct WandClick {
    pub(super) at: Point,
    pub(super) operation: SelectionOperation,
}

/// What the wand's gestures and the options bar reported since the last [`WandAdjust::drain`], in order: automation
/// can deliver whole gestures in one pass.
enum Report {
    /// A press that samples.
    Click(WandClick),
    /// The Tolerance change the running drag asks for, in levels.
    Drag(f32),
    /// The button came up, at this change.
    Release(f32),
    /// The gesture ended without a release (Escape, a tool or document switch).
    Cancel,
    /// The person set the options bar's field to this Tolerance.
    Edit(f32),
}

/// The running press of a click: where it started across the screen, and the distance that is still a click.
#[derive(Clone, Copy)]
struct Press {
    x: f32,
    slop: f32,
}

impl Press {
    /// The levels a drag to `pointer` adds to the Tolerance, counted from the edge of the click distance, so the
    /// value starts moving without a jump and returns to the press's when the pointer does.
    fn levels(self, pointer: &ToolPointer) -> f32 {
        let distance = pointer.pos.x - self.x;
        (distance.abs() - self.slop).max(0.0).copysign(distance) * LEVELS_PER_POINT
    }
}

/// The last click that selected something, which the Tolerance can still change.
pub(super) struct AdjustableClick {
    /// The `coalesce` key of its History step, its own among all clicks.
    key: String,
    params: Value,
    /// The Tolerance of the click itself, which a cancelled drag goes back to.
    clicked: f32,
    /// The Tolerance to select with, and the one the selection has now.
    wanted: f32,
    applied: f32,
    /// When the wand last ran for this click and how long that took, for the pause before the next run.
    ran: Instant,
    cost: Duration,
}

impl AdjustableClick {
    /// Clicks: runs `select.magicWand` with `params`, to which this adds the `tolerance` and a `coalesce` key of its
    /// own. `None` when nothing is selected after it, so there is nothing to adjust.
    pub(super) fn click(app: &mut PhotocraftApp, mut params: Value, tolerance: f32) -> Result<Option<Self>, String> {
        static CLICKS: AtomicU64 = AtomicU64::new(0);
        let key = format!("magicWand.{}", CLICKS.fetch_add(1, Ordering::Relaxed));
        params["coalesce"] = json!(key);
        params["tolerance"] = json!(tolerance);
        let (result, cost) = run_wand(app, &params);
        let selected = result?["selected"] == json!(true);
        Ok(selected.then(|| Self { key, params, clicked: tolerance, wanted: tolerance, applied: tolerance, ran: Instant::now(), cost }))
    }

    /// The engine would still adjust it: another step, an Undo, or another layer or document ends that.
    fn is_current(&self, app: &PhotocraftApp) -> bool {
        wand_step::adjusts(&app.session, &self.key)
    }

    /// The time to wait before the wand runs again: about twice what it last took, so the window keeps answering on a
    /// large document.
    fn pause(&self) -> Duration {
        MIN_INTERVAL.max(self.cost * 2).saturating_sub(self.ran.elapsed())
    }
}

/// The Magic Wand's click presses and the click they or the options bar adjust.
#[derive(Default)]
pub(crate) struct WandAdjust {
    press: Option<Press>,
    reports: Vec<Report>,
    click: Option<AdjustableClick>,
    /// The button of `click`'s press is still down.
    dragging: bool,
}

impl WandAdjust {
    /// A click's button is down.
    pub(super) fn pressed(&self) -> bool {
        self.press.is_some()
    }

    pub(super) fn press(&mut self, click: WandClick, pointer: &ToolPointer, cx: &ToolContext<'_>) {
        self.press = Some(Press { x: pointer.pos.x, slop: cx.slop });
        self.reports.push(Report::Click(click));
    }

    pub(super) fn drag(&mut self, pointer: &ToolPointer) {
        if let Some(press) = self.press {
            self.reports.push(Report::Drag(press.levels(pointer)));
        }
    }

    pub(super) fn release(&mut self, pointer: &ToolPointer) {
        if let Some(press) = self.press.take() {
            self.reports.push(Report::Release(press.levels(pointer)));
        }
    }

    pub(super) fn cancel(&mut self) {
        if self.press.take().is_some() {
            self.reports.push(Report::Cancel);
        }
    }

    /// The person set the options bar's field to `tolerance`. Only such an edit calls this: a reset, a preset or
    /// another tool's use of the shared option leaves the last click's selection alone.
    pub(super) fn edit_tolerance(&mut self, tolerance: f32) {
        self.reports.push(Report::Edit(tolerance));
    }

    /// Runs what the pass reported; `sample` runs a click. A click stays adjustable while the wand is the tool
    /// (`wand_active`).
    pub(super) fn drain(&mut self, app: &mut PhotocraftApp, wand_active: bool, sample: impl Fn(&mut PhotocraftApp, &WandClick) -> Option<AdjustableClick>) {
        for report in std::mem::take(&mut self.reports) {
            match report {
                Report::Click(click) => {
                    // An edit still waiting for its turn belongs to the step this click builds on.
                    self.follow(app);
                    self.click = sample(app, &click);
                    self.dragging = self.click.is_some();
                }
                Report::Drag(levels) => self.drag_to(app, levels),
                Report::Release(levels) => {
                    self.drag_to(app, levels);
                    self.follow(app);
                    self.dragging = false;
                }
                Report::Cancel => {
                    self.drag_to(app, 0.0);
                    self.follow(app);
                    self.dragging = false;
                }
                Report::Edit(tolerance) => {
                    if let Some(click) = self.click.as_mut().filter(|click| click.is_current(app)) {
                        click.wanted = tolerance;
                    }
                }
            }
        }
        if !wand_active && !self.dragging {
            self.follow(app);
            self.click = None;
        }
        let Some(click) = self.click.as_ref().filter(|click| click.wanted != click.applied) else { return };
        let pause = click.pause();
        if pause.is_zero() {
            self.follow(app);
        } else {
            craft::ui::runtime::frame::request_repaint_after(app.ctx(), pause.as_secs_f64());
        }
    }

    /// The running drag is `levels` from the press: shows that Tolerance in the options bar at once, and the
    /// selection follows.
    fn drag_to(&mut self, app: &mut PhotocraftApp, levels: f32) {
        let Some(click) = self.click.as_mut().filter(|_| self.dragging) else { return };
        // The field takes whole numbers. No distance is the click's own value, also when automation set a fraction.
        let tolerance = if levels == 0.0 { click.clicked } else { (click.clicked + levels).clamp(0.0, 255.0).round() };
        click.wanted = tolerance;
        show(app, tolerance);
    }

    /// Selects with the wanted Tolerance now. When the click can't be adjusted any more (its step is gone, or the wand
    /// failed), the adjustment ends, and a drag's Tolerance goes back to what it was before.
    fn follow(&mut self, app: &mut PhotocraftApp) {
        let Some(click) = self.click.as_mut() else { return };
        if !click.is_current(app) {
            let clicked = click.clicked;
            self.click = None;
            if std::mem::take(&mut self.dragging) {
                show(app, clicked);
            }
            return;
        }
        if click.wanted == click.applied {
            return;
        }
        click.params["tolerance"] = json!(click.wanted);
        let (result, cost) = run_wand(app, &click.params);
        click.cost = cost;
        click.ran = Instant::now();
        match result {
            Ok(_) => click.applied = click.wanted,
            Err(error) => {
                let applied = click.applied;
                self.click = None;
                self.dragging = false;
                show(app, applied);
                crate::dialogs::alerts::report_error(app, error);
            }
        }
    }
}

/// Runs the wand's command, and says how long it took.
fn run_wand(app: &mut PhotocraftApp, params: &Value) -> (Result<Value, String>, Duration) {
    let started = Instant::now();
    let result = app.run("select.magicWand", params.clone());
    (result, started.elapsed())
}

/// Puts `tolerance` in the options bar.
fn show(app: &mut PhotocraftApp, tolerance: f32) {
    // Writing an unchanged value would still count as an options change.
    if app.ui.tool_options.tolerance != tolerance {
        app.ui.tool_options.tolerance = tolerance;
        craft::ui::runtime::frame::request_repaint(app.ctx());
    }
}

#[cfg(test)]
#[path = "wand_adjust_tests.rs"]
mod tests;
