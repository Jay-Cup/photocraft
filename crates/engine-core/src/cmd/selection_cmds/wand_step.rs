//! Adjusting the latest Magic Wand click: a `select.magicWand` call that repeats the `coalesce` key of the click's step
//! replaces its result, so a smaller Tolerance gives back what a larger one took. [`adjusts`] is the one test of which
//! calls do that; the selection, the recorded action and the desktop app all go by it.

use photocraft_doc::DocId;
use photocraft_raster::Surface;
use serde_json::Value;

use crate::Session;

pub(super) const COMMAND: &str = "select.magicWand";

/// The last Magic Wand call that carried a `coalesce` key.
#[derive(Clone, Debug)]
pub(crate) struct WandStep {
    key: String,
    document: DocId,
    /// The document's revision right after the call. A later edit, undo, or change of layer or channel moves it on.
    revision: u64,
    /// The selection from before the click.
    before: Option<Surface>,
    /// The call adjusted the step instead of making it.
    adjusted: bool,
}

/// Whether a `select.magicWand` call with this `coalesce` key would adjust the latest click: that click carried the key,
/// its document is the active one, and nothing there has changed since.
pub fn adjusts(s: &Session, key: &str) -> bool {
    current(s, key).is_some()
}

fn current<'a>(s: &'a Session, key: &str) -> Option<&'a WandStep> {
    let st = s.active()?;
    let step = s.edit_state.wand_step.as_ref()?;
    (step.key == key && step.document == st.doc.id && step.revision == st.revision && st.coalesce.as_deref() == Some(key)).then_some(step)
}

/// What the running call combines with, and whether it adjusts the latest click: then the selection from before that
/// click, else the document's own.
pub(super) fn base(s: &Session) -> (Option<Surface>, bool) {
    match s.coalesce_request.as_deref().and_then(|key| current(s, key)) {
        Some(step) => (step.before.clone(), true),
        None => (s.active().and_then(|st| st.doc.selection.clone()), false),
    }
}

/// Notes the call that just changed the selection, for the ones that may adjust it.
pub(super) fn note(s: &mut Session, before: Option<Surface>, adjusted: bool) {
    let step = s.coalesce_request.clone().zip(s.active()).map(|(key, st)| WandStep { key, document: st.doc.id, revision: st.revision, before, adjusted });
    s.edit_state.wand_step = step;
}

/// Journal hook: a call that adjusted a click replaces the click's entry, so an action records it once, as it ended.
/// Entries of commands that changed nothing in the document (a zoom) may follow the click's. A recording started since
/// the click has no entry of its own to replace, so it records the call.
pub(crate) fn replace_adjusted(s: &mut Session, id: &str, params: &Value) -> bool {
    if id != COMMAND {
        return false;
    }
    let Some(key) = s.edit_state.wand_step.as_ref().filter(|step| step.adjusted).map(|step| step.key.as_str()) else { return false };
    let start = s.recording.target.map_or(0, |(start, _)| start);
    let entry = s.journal.iter_mut().skip(start).rev().find(|(id, p)| id == COMMAND && p.get("coalesce").and_then(Value::as_str) == Some(key));
    let Some((_, recorded)) = entry else { return false };
    *recorded = params.clone();
    true
}

/// A Magic Wand step as an action keeps it: without its key, so playing it always clicks and never adjusts a click that
/// happens to have the same one.
pub(crate) fn forget_key((id, mut params): (String, Value)) -> (String, Value) {
    if id == COMMAND
        && let Some(fields) = params.as_object_mut()
    {
        fields.remove("coalesce");
    }
    (id, params)
}
