//! Ikon SVG monokrom embedded + `AssetSource` untuk GPUI.
//!
//! Semua ikon memakai `stroke="currentColor"` sehingga warna mengikuti
//! `.text_color(...)` tiap pemakaian dan tajam di Dark & Light.

use std::borrow::Cow;

use gpui::{prelude::*, px, svg, AssetSource, Hsla, Result, SharedString, Svg};

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        fn isi(name: &str) -> Option<&'static [u8]> {
            match name {
                $($name => Some(include_bytes!(concat!("../assets/icons/", $name, ".svg")).as_slice()),)*
                _ => None,
            }
        }
        fn svg_path(name: &str) -> &'static str {
            match name {
                $($name => concat!("icons/", $name, ".svg"),)*
                _ => "icons/close.svg",
            }
        }
        const NAMES: &[&str] = &[$($name),*];
    };
}

icons! {
    "home", "search", "plus", "check", "sort", "play", "pause", "prev", "next",
    "shuffle", "repeat", "repeat-one", "lyrics", "queue", "volume", "volume-mute",
    "timer", "heart", "heart-filled", "settings", "stats", "history", "cassette",
    "more", "close", "sun", "moon", "user", "mail", "fullscreen-exit", "download",
    "offline", "chevron-down", "chevron-up", "arrow-up", "arrow-down", "eq", "mini",
    "expand", "pin", "edit", "panel-left", "panel-right", "social", "qr"
}

pub struct KasetAssets;

impl AssetSource for KasetAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let name = path.strip_prefix("icons/").unwrap_or(path);
        let name = name.strip_suffix(".svg").unwrap_or(name);
        Ok(isi(name).map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(NAMES
            .iter()
            .map(|n| SharedString::from(n.to_string()))
            .collect())
    }
}

/// Ikon SVG siap render. Nama tak dikenal → ikon `close` (tidak panic).
pub fn icon(name: &str, size: f32, color: Hsla) -> Svg {
    svg()
        .path(svg_path(name))
        .w(px(size))
        .h(px(size))
        .text_color(color)
}

/// Semua nama ikon (dipakai tes).
#[cfg_attr(not(test), allow(dead_code))]
pub fn semua() -> &'static [&'static str] {
    NAMES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semua_ikon_tertanam() {
        for n in semua() {
            assert!(isi(n).is_some(), "ikon {n} tidak ditemukan");
        }
    }
}
