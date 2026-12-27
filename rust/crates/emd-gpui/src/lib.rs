pub mod ai_chat;
pub mod board_view;
pub mod connectors_view;
pub mod game_scene;
pub mod inline_edit;
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp_bridge;
#[cfg(target_arch = "wasm32")]
#[path = "mcp_bridge_wasm.rs"]
pub mod mcp_bridge;
#[cfg(target_arch = "wasm32")]
pub mod web_io;
pub mod modules;
pub mod popovers;
pub mod rmo_scrubber;
pub mod text_edit;
pub mod theme;
pub mod wireframe;

pub use board_view::{BoardLaunchOptions, EmdBoardView};
pub use modules::{ModuleMeta, ModuleRegistry};

use gpui_kit::App;
use std::borrow::Cow;

pub const PATRICK_HAND_TTF: &[u8] =
    include_bytes!("../../../../diagram/fonts/PatrickHand-Regular.ttf");

#[cfg(target_arch = "wasm32")]
const NOTO_SANS_REGULAR_TTF: &[u8] =
    include_bytes!("../../../../diagram/fonts/NotoSans-Regular.ttf");
#[cfg(target_arch = "wasm32")]
const NOTO_SANS_BOLD_TTF: &[u8] =
    include_bytes!("../../../../diagram/fonts/NotoSans-Bold.ttf");
#[cfg(target_arch = "wasm32")]
const DEJAVU_SANS_MONO_TTF: &[u8] =
    include_bytes!("../../../../diagram/fonts/DejaVuSansMono.ttf");

/// Registers bundled diagram fonts (Patrick Hand for Balsamiq wireframes, plus
/// Noto Sans & DejaVu Sans Mono fallbacks on WASM where no OS font DB exists).
pub fn register_fonts(cx: &App) {
    #[allow(unused_mut)]
    let mut fonts = vec![Cow::Borrowed(PATRICK_HAND_TTF)];
    #[cfg(target_arch = "wasm32")]
    {
        fonts.push(Cow::Borrowed(NOTO_SANS_REGULAR_TTF));
        fonts.push(Cow::Borrowed(NOTO_SANS_BOLD_TTF));
        fonts.push(Cow::Borrowed(DEJAVU_SANS_MONO_TTF));
    }
    let _ = cx.text_system().add_fonts(fonts);
}
