// Own two-tone set, 24x24: solid shapes in currentColor, second tone at 50%.
use leptos::prelude::*;

#[derive(Clone, Copy)]
pub struct Glyph(&'static str);

pub const CALCULATOR: Glyph = Glyph(
    r#"<path fill-rule="evenodd" opacity=".5" d="M7 2h10a3 3 0 0 1 3 3v14a3 3 0 0 1 -3 3h-10a3 3 0 0 1 -3 -3v-14a3 3 0 0 1 3 -3z"/><path d="M8 5h8a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h-8a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1zM7.5 11.5h1.5a0.5 0.5 0 0 1 0.5 0.5v1.5a0.5 0.5 0 0 1 -0.5 0.5h-1.5a0.5 0.5 0 0 1 -0.5 -0.5v-1.5a0.5 0.5 0 0 1 0.5 -0.5zM11.25 11.5h1.5a0.5 0.5 0 0 1 0.5 0.5v1.5a0.5 0.5 0 0 1 -0.5 0.5h-1.5a0.5 0.5 0 0 1 -0.5 -0.5v-1.5a0.5 0.5 0 0 1 0.5 -0.5zM15 11.5h1.5a0.5 0.5 0 0 1 0.5 0.5v5.5a0.5 0.5 0 0 1 -0.5 0.5h-1.5a0.5 0.5 0 0 1 -0.5 -0.5v-5.5a0.5 0.5 0 0 1 0.5 -0.5zM7.5 15.5h1.5a0.5 0.5 0 0 1 0.5 0.5v1.5a0.5 0.5 0 0 1 -0.5 0.5h-1.5a0.5 0.5 0 0 1 -0.5 -0.5v-1.5a0.5 0.5 0 0 1 0.5 -0.5zM11.25 15.5h1.5a0.5 0.5 0 0 1 0.5 0.5v1.5a0.5 0.5 0 0 1 -0.5 0.5h-1.5a0.5 0.5 0 0 1 -0.5 -0.5v-1.5a0.5 0.5 0 0 1 0.5 -0.5z"/>"#,
);
pub const WRENCH: Glyph = Glyph(
    r#"<g transform="rotate(45 12 12)"><path d="M11 1.5h2a2 2 0 0 1 2 2v5a2 2 0 0 1 -2 2h-2a2 2 0 0 1 -2 -2v-5a2 2 0 0 1 2 -2z"/><path fill-rule="evenodd" opacity=".5" d="M11 10.5h2a0 0 0 0 1 0 0v9a0 0 0 0 1 0 0h-2a0 0 0 0 1 0 0v-9a0 0 0 0 1 0 0zM11 19.5h2l-.25 3h-1.5z"/></g>"#,
);
pub const ARROW_UP: Glyph = Glyph(
    r#"<path d="M12 2l8 8.5h-5V14H9v-3.5H4z"/><path fill-rule="evenodd" opacity=".5" d="M10 15.5h4a1 1 0 0 1 1 1v0.5a1 1 0 0 1 -1 1h-4a1 1 0 0 1 -1 -1v-0.5a1 1 0 0 1 1 -1zM10 19.5h4a1 1 0 0 1 1 1v0.5a1 1 0 0 1 -1 1h-4a1 1 0 0 1 -1 -1v-0.5a1 1 0 0 1 1 -1z"/>"#,
);
pub const MOON: Glyph =
    Glyph(r#"<path d="M10.5 3a9 9 0 1 0 10.5 10.5A7.5 7.5 0 0 1 10.5 3z"/><path fill-rule="evenodd" opacity=".5" d="M15.5 6a2 2 0 1 0 4 0a2 2 0 1 0 -4 0z"/>"#);
pub const SUN: Glyph = Glyph(
    r#"<path d="M7.5 12a4.5 4.5 0 1 0 9 0a4.5 4.5 0 1 0 -9 0z"/><g opacity=".5"><path transform="rotate(0 12 12)" d="M12 1.5h0a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h0a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1z"/><path transform="rotate(45 12 12)" d="M12 1.5h0a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h0a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1z"/><path transform="rotate(90 12 12)" d="M12 1.5h0a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h0a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1z"/><path transform="rotate(135 12 12)" d="M12 1.5h0a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h0a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1z"/><path transform="rotate(180 12 12)" d="M12 1.5h0a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h0a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1z"/><path transform="rotate(225 12 12)" d="M12 1.5h0a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h0a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1z"/><path transform="rotate(270 12 12)" d="M12 1.5h0a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h0a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1z"/><path transform="rotate(315 12 12)" d="M12 1.5h0a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h0a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1z"/></g>"#,
);
pub const TRENDING_UP: Glyph = Glyph(
    r#"<path fill-rule="evenodd" opacity=".5" d="M4 15h2a1 1 0 0 1 1 1v4a1 1 0 0 1 -1 1h-2a1 1 0 0 1 -1 -1v-4a1 1 0 0 1 1 -1zM11 11h2a1 1 0 0 1 1 1v8a1 1 0 0 1 -1 1h-2a1 1 0 0 1 -1 -1v-8a1 1 0 0 1 1 -1zM18 13h2a1 1 0 0 1 1 1v6a1 1 0 0 1 -1 1h-2a1 1 0 0 1 -1 -1v-6a1 1 0 0 1 1 -1z"/><path d="M15 3h6v6l-2.1-2.1-5.4 5.4-3-3L4.4 13.4 3 12l7.5-7.5 3 3 3.6-3.6z"/>"#,
);
pub const SETTINGS: Glyph = Glyph(
    r#"<path transform="rotate(0 12 12)" d="M9.75 2h4.5l.75 4.5H9z"/><path transform="rotate(60 12 12)" d="M9.75 2h4.5l.75 4.5H9z"/><path transform="rotate(120 12 12)" d="M9.75 2h4.5l.75 4.5H9z"/><path transform="rotate(180 12 12)" d="M9.75 2h4.5l.75 4.5H9z"/><path transform="rotate(240 12 12)" d="M9.75 2h4.5l.75 4.5H9z"/><path transform="rotate(300 12 12)" d="M9.75 2h4.5l.75 4.5H9z"/><path fill-rule="evenodd" d="M5 12a7 7 0 1 0 14 0a7 7 0 1 0 -14 0zM8.8 12a3.2 3.2 0 1 0 6.4 0a3.2 3.2 0 1 0 -6.4 0z"/>"#,
);
pub const ROTATE_CCW: Glyph = Glyph(
    r#"<path d="M12 3a9 9 0 1 1-9 9h2.7A6.3 6.3 0 1 0 12 5.7z"/><path d="M13 .8v7.1L7 4.35z"/><path opacity=".5" d="M9.5 12a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0z"/>"#,
);
pub const CHEVRON_DOWN: Glyph = Glyph(r#"<path d="M5 8.5h14L12 16z"/>"#);
pub const CPU: Glyph = Glyph(
    r#"<path fill-rule="evenodd" opacity=".5" d="M7.5 1.5h1a0.5 0.5 0 0 1 0.5 0.5v2a0.5 0.5 0 0 1 -0.5 0.5h-1a0.5 0.5 0 0 1 -0.5 -0.5v-2a0.5 0.5 0 0 1 0.5 -0.5zM7.5 19.5h1a0.5 0.5 0 0 1 0.5 0.5v2a0.5 0.5 0 0 1 -0.5 0.5h-1a0.5 0.5 0 0 1 -0.5 -0.5v-2a0.5 0.5 0 0 1 0.5 -0.5zM2 7h2a0.5 0.5 0 0 1 0.5 0.5v1a0.5 0.5 0 0 1 -0.5 0.5h-2a0.5 0.5 0 0 1 -0.5 -0.5v-1a0.5 0.5 0 0 1 0.5 -0.5zM20 7h2a0.5 0.5 0 0 1 0.5 0.5v1a0.5 0.5 0 0 1 -0.5 0.5h-2a0.5 0.5 0 0 1 -0.5 -0.5v-1a0.5 0.5 0 0 1 0.5 -0.5zM11.5 1.5h1a0.5 0.5 0 0 1 0.5 0.5v2a0.5 0.5 0 0 1 -0.5 0.5h-1a0.5 0.5 0 0 1 -0.5 -0.5v-2a0.5 0.5 0 0 1 0.5 -0.5zM11.5 19.5h1a0.5 0.5 0 0 1 0.5 0.5v2a0.5 0.5 0 0 1 -0.5 0.5h-1a0.5 0.5 0 0 1 -0.5 -0.5v-2a0.5 0.5 0 0 1 0.5 -0.5zM2 11h2a0.5 0.5 0 0 1 0.5 0.5v1a0.5 0.5 0 0 1 -0.5 0.5h-2a0.5 0.5 0 0 1 -0.5 -0.5v-1a0.5 0.5 0 0 1 0.5 -0.5zM20 11h2a0.5 0.5 0 0 1 0.5 0.5v1a0.5 0.5 0 0 1 -0.5 0.5h-2a0.5 0.5 0 0 1 -0.5 -0.5v-1a0.5 0.5 0 0 1 0.5 -0.5zM15.5 1.5h1a0.5 0.5 0 0 1 0.5 0.5v2a0.5 0.5 0 0 1 -0.5 0.5h-1a0.5 0.5 0 0 1 -0.5 -0.5v-2a0.5 0.5 0 0 1 0.5 -0.5zM15.5 19.5h1a0.5 0.5 0 0 1 0.5 0.5v2a0.5 0.5 0 0 1 -0.5 0.5h-1a0.5 0.5 0 0 1 -0.5 -0.5v-2a0.5 0.5 0 0 1 0.5 -0.5zM2 15h2a0.5 0.5 0 0 1 0.5 0.5v1a0.5 0.5 0 0 1 -0.5 0.5h-2a0.5 0.5 0 0 1 -0.5 -0.5v-1a0.5 0.5 0 0 1 0.5 -0.5zM20 15h2a0.5 0.5 0 0 1 0.5 0.5v1a0.5 0.5 0 0 1 -0.5 0.5h-2a0.5 0.5 0 0 1 -0.5 -0.5v-1a0.5 0.5 0 0 1 0.5 -0.5z"/><path fill-rule="evenodd" d="M6.5 4.5h11a2 2 0 0 1 2 2v11a2 2 0 0 1 -2 2h-11a2 2 0 0 1 -2 -2v-11a2 2 0 0 1 2 -2zM10 9h4a1 1 0 0 1 1 1v4a1 1 0 0 1 -1 1h-4a1 1 0 0 1 -1 -1v-4a1 1 0 0 1 1 -1z"/>"#,
);
pub const GPU: Glyph = Glyph(
    r#"<path d="M2 4h1a0.5 0.5 0 0 1 0.5 0.5v17a0.5 0.5 0 0 1 -0.5 0.5h-1a0.5 0.5 0 0 1 -0.5 -0.5v-17a0.5 0.5 0 0 1 0.5 -0.5z"/><path fill-rule="evenodd" opacity=".5" d="M6.5 6h14a2 2 0 0 1 2 2v7a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-7a2 2 0 0 1 2 -2z"/><path fill-rule="evenodd" d="M6 11.5a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0zM8.3 11.5a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0 -2.4 0z"/><path fill-rule="evenodd" d="M14 11.5a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0zM16.3 11.5a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0 -2.4 0z"/><path d="M6.5 18h8a0.5 0.5 0 0 1 0.5 0.5v1a0.5 0.5 0 0 1 -0.5 0.5h-8a0.5 0.5 0 0 1 -0.5 -0.5v-1a0.5 0.5 0 0 1 0.5 -0.5z"/>"#,
);
pub const MEMORY_STICK: Glyph = Glyph(
    r#"<path fill-rule="evenodd" opacity=".5" d="M3 6h18a1.5 1.5 0 0 1 1.5 1.5v7a1.5 1.5 0 0 1 -1.5 1.5h-18a1.5 1.5 0 0 1 -1.5 -1.5v-7a1.5 1.5 0 0 1 1.5 -1.5z"/><path d="M4.5 8h1.7999999999999998a0.5 0.5 0 0 1 0.5 0.5v4a0.5 0.5 0 0 1 -0.5 0.5h-1.7999999999999998a0.5 0.5 0 0 1 -0.5 -0.5v-4a0.5 0.5 0 0 1 0.5 -0.5zM9 8h1.7999999999999998a0.5 0.5 0 0 1 0.5 0.5v4a0.5 0.5 0 0 1 -0.5 0.5h-1.7999999999999998a0.5 0.5 0 0 1 -0.5 -0.5v-4a0.5 0.5 0 0 1 0.5 -0.5zM13.5 8h1.7999999999999998a0.5 0.5 0 0 1 0.5 0.5v4a0.5 0.5 0 0 1 -0.5 0.5h-1.7999999999999998a0.5 0.5 0 0 1 -0.5 -0.5v-4a0.5 0.5 0 0 1 0.5 -0.5zM18 8h1.7999999999999998a0.5 0.5 0 0 1 0.5 0.5v4a0.5 0.5 0 0 1 -0.5 0.5h-1.7999999999999998a0.5 0.5 0 0 1 -0.5 -0.5v-4a0.5 0.5 0 0 1 0.5 -0.5zM2.5 17h8v2.5h-8zM12.5 17h9v2.5h-9z"/>"#,
);
pub const X: Glyph = Glyph(r#"<path d="M6.5 4.5 12 10l5.5-5.5 2 2L14 12l5.5 5.5-2 2L12 14l-5.5 5.5-2-2L10 12 4.5 6.5z"/>"#);
pub const SEARCH: Glyph = Glyph(
    r#"<path fill-rule="evenodd" opacity=".5" d="M5 10a5 5 0 1 0 10 0a5 5 0 1 0 -10 0z"/><path fill-rule="evenodd" d="M2.5 10a7.5 7.5 0 1 0 15 0a7.5 7.5 0 1 0 -15 0zM5 10a5 5 0 1 0 10 0a5 5 0 1 0 -10 0z"/><path transform="rotate(-45 18 18)" d="M17.7 15h0.6000000000000001a1.2 1.2 0 0 1 1.2 1.2v5.6a1.2 1.2 0 0 1 -1.2 1.2h-0.6000000000000001a1.2 1.2 0 0 1 -1.2 -1.2v-5.6a1.2 1.2 0 0 1 1.2 -1.2z"/>"#,
);
pub const DOLLAR_SIGN: Glyph = Glyph(
    r#"<path fill-rule="evenodd" opacity=".5" d="M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0z"/><path d="M11 5h2v2h3v2.5h-5.5v1.5H14a2 2 0 0 1 2 2v2a2 2 0 0 1-2 2h-1v2h-2v-2H8v-2.5h5.5V13H10a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h1z"/>"#,
);
pub const TARGET: Glyph = Glyph(
    r#"<path fill-rule="evenodd" opacity=".5" d="M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0zM5 12a7 7 0 1 0 14 0a7 7 0 1 0 -14 0z"/><path fill-rule="evenodd" d="M7 12a5 5 0 1 0 10 0a5 5 0 1 0 -10 0zM9.8 12a2.2 2.2 0 1 0 4.4 0a2.2 2.2 0 1 0 -4.4 0z"/>"#,
);
pub const SLIDERS: Glyph = Glyph(
    r#"<path fill-rule="evenodd" opacity=".5" d="M6 2h0a1 1 0 0 1 1 1v18a1 1 0 0 1 -1 1h0a1 1 0 0 1 -1 -1v-18a1 1 0 0 1 1 -1zM12 2h0a1 1 0 0 1 1 1v18a1 1 0 0 1 -1 1h0a1 1 0 0 1 -1 -1v-18a1 1 0 0 1 1 -1zM18 2h0a1 1 0 0 1 1 1v18a1 1 0 0 1 -1 1h0a1 1 0 0 1 -1 -1v-18a1 1 0 0 1 1 -1z"/><path d="M4 13h4a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h-4a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1zM10 6h4a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h-4a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1zM16 15h4a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h-4a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1z"/>"#,
);
pub const INFO: Glyph = Glyph(
    r#"<path fill-rule="evenodd" opacity=".5" d="M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0z"/><path d="M10.4 7.5a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM11.5 10.5h1a1 1 0 0 1 1 1v6a1 1 0 0 1 -1 1h-1a1 1 0 0 1 -1 -1v-6a1 1 0 0 1 1 -1z"/>"#,
);
pub const LAYERS: Glyph = Glyph(
    r#"<path fill-rule="evenodd" opacity=".5" d="M5 2h14a2 2 0 0 1 2 2v16a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-16a2 2 0 0 1 2 -2z"/><path fill-rule="evenodd" d="M7 5h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1zM8.8 7.5h1.4a0.3 0.3 0 0 1 0.3 0.3v1.4a0.3 0.3 0 0 1 -0.3 0.3h-1.4a0.3 0.3 0 0 1 -0.3 -0.3v-1.4a0.3 0.3 0 0 1 0.3 -0.3z"/><path d="M15.5 5h0.5a0.5 0.5 0 0 1 0.5 0.5v8a0.5 0.5 0 0 1 -0.5 0.5h-0.5a0.5 0.5 0 0 1 -0.5 -0.5v-8a0.5 0.5 0 0 1 0.5 -0.5zM18 5h0.5a0.5 0.5 0 0 1 0.5 0.5v8a0.5 0.5 0 0 1 -0.5 0.5h-0.5a0.5 0.5 0 0 1 -0.5 -0.5v-8a0.5 0.5 0 0 1 0.5 -0.5zM6.5 16h11a0.5 0.5 0 0 1 0.5 0.5v1a0.5 0.5 0 0 1 -0.5 0.5h-11a0.5 0.5 0 0 1 -0.5 -0.5v-1a0.5 0.5 0 0 1 0.5 -0.5z"/>"#,
);
pub const HARD_DRIVE: Glyph = Glyph(
    r#"<path fill-rule="evenodd" opacity=".5" d="M3 7h17a1 1 0 0 1 1 1v8a1 1 0 0 1 -1 1h-17a1 1 0 0 1 -1 -1v-8a1 1 0 0 1 1 -1z"/><path d="M5 9h3a1 1 0 0 1 1 1v4a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-4a1 1 0 0 1 1 -1zM12 9h3a1 1 0 0 1 1 1v4a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-4a1 1 0 0 1 1 -1zM21 9h1.5v2H21zM21 12.5h1.5V15H21z"/>"#,
);
pub const BOX: Glyph = Glyph(
    r#"<path fill-rule="evenodd" opacity=".5" d="M7 2h10a2 2 0 0 1 2 2v15a2 2 0 0 1 -2 2h-10a2 2 0 0 1 -2 -2v-15a2 2 0 0 1 2 -2z"/><path fill-rule="evenodd" d="M8.5 4.5h7a1 1 0 0 1 1 1v8a1 1 0 0 1 -1 1h-7a1 1 0 0 1 -1 -1v-8a1 1 0 0 1 1 -1zM9.5 9.5a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0z"/><path d="M10.5 18a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0zM6.5 21h2a0.5 0.5 0 0 1 0.5 0.5v0.5a0.5 0.5 0 0 1 -0.5 0.5h-2a0.5 0.5 0 0 1 -0.5 -0.5v-0.5a0.5 0.5 0 0 1 0.5 -0.5zM15.5 21h2a0.5 0.5 0 0 1 0.5 0.5v0.5a0.5 0.5 0 0 1 -0.5 0.5h-2a0.5 0.5 0 0 1 -0.5 -0.5v-0.5a0.5 0.5 0 0 1 0.5 -0.5z"/>"#,
);
pub const ZAP: Glyph = Glyph(r#"<path d="M14 2 4.5 13.5H11L10 22l9.5-11.5H13z"/>"#);
pub const FAN: Glyph = Glyph(
    r#"<path fill-rule="evenodd" opacity=".5" d="M6 2h12a4 4 0 0 1 4 4v12a4 4 0 0 1 -4 4h-12a4 4 0 0 1 -4 -4v-12a4 4 0 0 1 4 -4zM3.1999999999999993 12a8.8 8.8 0 1 0 17.6 0a8.8 8.8 0 1 0 -17.6 0z"/><path transform="rotate(0 12 12)" d="M12.5 10c-1-3.5.5-6.5 3-6.5 2 0 3.5 1.5 3 3.5-.7 2.3-3.2 3.5-6 3z"/><path transform="rotate(90 12 12)" d="M12.5 10c-1-3.5.5-6.5 3-6.5 2 0 3.5 1.5 3 3.5-.7 2.3-3.2 3.5-6 3z"/><path transform="rotate(180 12 12)" d="M12.5 10c-1-3.5.5-6.5 3-6.5 2 0 3.5 1.5 3 3.5-.7 2.3-3.2 3.5-6 3z"/><path transform="rotate(270 12 12)" d="M12.5 10c-1-3.5.5-6.5 3-6.5 2 0 3.5 1.5 3 3.5-.7 2.3-3.2 3.5-6 3z"/><path d="M9.8 12a2.2 2.2 0 1 0 4.4 0a2.2 2.2 0 1 0 -4.4 0z"/>"#,
);

#[component]
pub fn Icon(glyph: Glyph, #[prop(into)] class: String) -> impl IntoView {
    view! {
        <svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="currentColor"
            class=class aria-hidden="true" inner_html=glyph.0></svg>
    }
}
