//! The fonts bundled with the app (D32; THIRD_PARTY_NOTICES.md).

use crate::model::ui_font::UiFont;

/// JetBrains Mono, the terminals': regular, bold, italic, bold italic.
pub const MONO: [&[u8]; 4] = [
    include_bytes!("../../../fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../../../fonts/JetBrainsMono-Bold.ttf"),
    include_bytes!("../../../fonts/JetBrainsMono-Italic.ttf"),
    include_bytes!("../../../fonts/JetBrainsMono-BoldItalic.ttf"),
];

/// An interface font's regular, medium and semibold.
pub fn ui(font: UiFont) -> [&'static [u8]; 3] {
    match font {
        UiFont::Manrope => [
            include_bytes!("../../../fonts/Manrope-Regular.ttf"),
            include_bytes!("../../../fonts/Manrope-Medium.ttf"),
            include_bytes!("../../../fonts/Manrope-SemiBold.ttf"),
        ],
        UiFont::IbmPlexSans => [
            include_bytes!("../../../fonts/IBMPlexSans-Regular.ttf"),
            include_bytes!("../../../fonts/IBMPlexSans-Medium.ttf"),
            include_bytes!("../../../fonts/IBMPlexSans-SemiBold.ttf"),
        ],
    }
}
