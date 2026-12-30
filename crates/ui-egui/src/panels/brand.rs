//! The PhotoCraft brand mark at the left of the title bar: the app icon (`assets/app-icon/`, see its README), where
//! the reference application shows its own. The framework `Picture` rasterises the artwork at the size it is
//! drawn, so no scaling softens it.

use craft::ui::contract::Show as _;
use craft::ui::display::{Picture, PictureSize};
use craft::ui::runtime::env::Env;

const ICON_SVG: &[u8] = include_bytes!("../../../../assets/app-icon/photocraft.svg");

/// Shows the brand mark, at the large icon size so that the artwork's details can be made out. It is a decorative
/// picture: the empty label keeps a screen reader from announcing it.
pub(crate) fn show_mark(ui: &mut egui::Ui) {
    let (side, bar) = {
        let env = Env::of(ui);
        let size = &env.tokens.tokens().size;
        (size.icon.lg, size.bar.title)
    };
    // The room is as high as the bar, so its middle is the bar's centre line, also while the bar is being measured.
    let (room, _) = ui.allocate_exact_size(egui::vec2(side, bar), egui::Sense::hover());
    let mark = egui::Rect::from_center_size(room.center(), egui::Vec2::splat(side));
    Picture::svg("", ICON_SVG).extent(PictureSize::Fit).show_at(ui, mark);
}
