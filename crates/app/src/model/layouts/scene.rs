//! The same paths are installed when Scene becomes an editable layout.
pub(crate) const NAME: &str = "scene";

macro_rules! assets {
    (fonts: [$($font:literal),+], files: [$($file:literal),+]) => {
        pub(crate) const FONTS: [&str;4]=[$($font),+];
        pub(crate) const ASSETS: &[(&str,&[u8])] = &[
            $(($font,include_bytes!(concat!("../../../layouts/scene/",$font)))),+,
            $(($file,include_bytes!(concat!("../../../layouts/scene/",$file)))),+
        ];
    };
}

assets! {
    fonts: [
        "fonts/IBMPlexMono-Regular.ttf",
        "fonts/IBMPlexMono-Bold.ttf",
        "fonts/IBMPlexMono-Italic.ttf",
        "fonts/IBMPlexMono-BoldItalic.ttf"
    ],
    files: ["images/hills-day.svg","images/hills-night.svg","fonts/IBMPlexMono-OFL.txt"]
}

pub(crate) fn asset(path: &str) -> Option<&'static [u8]> {
    ASSETS.iter().find_map(|(name, bytes)| (*name == path).then_some(*bytes))
}
