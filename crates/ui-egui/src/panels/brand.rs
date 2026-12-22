//! The PhotoCraft brand mark at the left of the title bar: the app icon (`assets/app-icon/`, see its README), where
//! the reference application shows its own. It is the compact artwork, which the framework `Picture` rasterises at
//! the size it is drawn, so no scaling softens it.

use craft::ui::display::Picture;

const ICON_SVG: &[u8] = include_bytes!("../../../../assets/app-icon/photocraft-compact.svg");

/// The brand mark as a decorative picture: the empty label keeps a screen reader from announcing it.
pub(crate) fn mark() -> Picture<'static> {
    Picture::svg("", ICON_SVG)
}
