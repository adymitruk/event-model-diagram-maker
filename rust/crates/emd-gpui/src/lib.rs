pub mod ai_chat;
pub mod board_view;
pub mod card_editor;
pub mod connectors_view;
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp_bridge;
pub mod modules;
pub mod popovers;
pub mod rmo_scrubber;
pub mod theme;
pub mod wireframe;

pub use board_view::{BoardLaunchOptions, EmdBoardView};
pub use modules::{ModuleMeta, ModuleRegistry};

use gpui_kit::App;
use std::borrow::Cow;

pub const PATRICK_HAND_TTF: &[u8] =
    include_bytes!("../../../../diagram/fonts/PatrickHand-Regular.ttf");

/// Registers bundled diagram fonts (Patrick Hand for Balsamiq wireframes).
pub fn register_fonts(cx: &App) {
    let _ = cx
        .text_system()
        .add_fonts(vec![Cow::Borrowed(PATRICK_HAND_TTF)]);
}
