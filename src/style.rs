use gpui::{prelude::*, *};
use std::borrow::Cow;

pub const BG: u32 = 0x141517;
pub const PANEL: u32 = 0x202225;
pub const EDGE: u32 = 0x343639;
pub const HOVER: u32 = 0x2a2d30;
pub const TEXT: u32 = 0xf5f5f4;
pub const SUB: u32 = 0xadafb5;
pub const GREEN: u32 = 0x80d99a;
pub const GOLD: u32 = 0xf2c660;
pub const RED: u32 = 0xf69d8b;
pub const COLORS: [u32; 3] = [0x484b50, 0xb69237, 0x4f925f];

pub struct Icons;
impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let glyph = match path {
            "tune" => {
                "M3 6h4m4 0h10M3 18h10m4 0h4M11 6a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0M18 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0"
            }
            "plus" => "M12 5v14M5 12h14",
            "photo" => {
                "M3 4h18v16H3zM3 17l5-5 4 4 4-5 5 5M10 9a1.5 1.5 0 1 1-3 0 1.5 1.5 0 1 1 3 0"
            }
            "help" => {
                "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M9.2 9a2.85 2.85 0 1 1 4.2 2.5C12 12.3 12 13 12 14M12 17h.01"
            }
            "edit" => "M4 15 16.5 2.5a2 2 0 0 1 2.8 0l2.2 2.2a2 2 0 0 1 0 2.8L9 20l-6 1zM14 5l5 5",
            "copy" => {
                "M9 8h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2V10a2 2 0 0 1 2-2ZM16 5V4a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2"
            }
            "check" => "M4 12l5 5L20 6",
            "right" => "m9 5 7 7-7 7",
            "left" => "m15 5-7 7 7 7",
            "arrow" => "M3 12h17m-7-7 7 7-7 7",
            "back" => "M21 12H4m7-7-7 7 7 7",
            "down" => "m5 9 7 7 7-7",
            "eye" => "M2 12Q12-4 22 12 12 28 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
            "hidden" => {
                "M3 3l18 18M9 5.5Q16 3 22 12l-3 4M6 7Q4 8 2 12q6 10 15 6M10 10a3 3 0 0 0 4 4"
            }
            "skill" => {
                "M21.6 11a9.5 9.5 0 1 1-8.5-8.5M17 11a5 5 0 1 1-4-4M12 12l6-6m-1 1V4l4-3v3h3l-4 3z"
            }
            "luck" => {
                "M12 12C8 7 6 4 9 2.5Q11 1 12 3q2-2 4 0 2 3-4 9Zm0 0q7-9 10-3 .7 2-1 3 2 2 0 4-3 2-9-4Zm0 0q9 7 3 10-2 .7-3-1-2 2-4 0-2-3 4-9Zm0 0Q5 21 2 15q-1-2 1-3-2-2 0-4 3-2 9 4ZM12 12Q10 20 3 22"
            }
            "steps" => "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z",
            "close" => "M5 5l14 14M19 5 5 19",
            _ => return Ok(None),
        };
        Ok(Some(Cow::Owned(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{glyph}" fill="none" stroke="black" stroke-width="1.9" stroke-linejoin="round" stroke-linecap="round"/></svg>"#).into_bytes())))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

pub fn icon(path: &'static str, n: f32, color: u32) -> Svg {
    svg()
        .path(path)
        .size(px(n))
        .flex_none()
        .text_color(rgb(color))
}
pub fn row() -> Div {
    div().flex().flex_row().items_center().flex_none()
}
pub fn col() -> Div {
    div().flex().flex_col().flex_none()
}
pub fn line() -> Div {
    div().w_full().h(px(1.)).flex_none().bg(rgb(EDGE))
}
pub fn label(t: impl Into<SharedString>, n: f32, color: u32) -> Div {
    div()
        .text_size(px(n))
        .line_height(px(n * 1.36))
        .text_color(rgb(color))
        .child(t.into())
}
pub fn bold(t: impl Into<SharedString>, n: f32, color: u32) -> Div {
    label(t, n, color).font_weight(FontWeight::BOLD)
}
pub fn small(t: impl Into<SharedString>) -> Div {
    bold(t, 11.5, SUB)
}
pub fn prose(t: impl Into<SharedString>) -> Div {
    label(t, 17., TEXT)
        .line_height(px(25.))
        .font_family(if cfg!(target_os = "linux") {
            "serif"
        } else {
            "Georgia"
        })
}
pub fn action(id: impl Into<ElementId>) -> Stateful<Div> {
    control(id)
        .hover(|s| s.bg(rgb(HOVER)))
        .active(|s| s.bg(rgb(EDGE)))
}
fn control(id: impl Into<ElementId>) -> Stateful<Div> {
    row()
        .id(id)
        .gap(px(7.))
        .cursor_pointer()
        .justify_center()
        .rounded(px(7.))
}
pub fn button(
    id: &'static str,
    glyph: &'static str,
    t: &'static str,
    primary: bool,
) -> Stateful<Div> {
    let color = if primary { BG } else { TEXT };
    control(id)
        .when(!primary, |d| {
            d.hover(|s| s.bg(rgb(HOVER))).active(|s| s.bg(rgb(EDGE)))
        })
        .px(px(15.))
        .h(px(38.))
        .border_1()
        .border_color(rgb(if primary { GREEN } else { EDGE }))
        .when(primary, |d| {
            d.bg(rgb(GREEN))
                .hover(|s| s.bg(rgb(0xa2e8b5)))
                .active(|s| s.bg(rgb(0x68bf82)))
        })
        .child(icon(glyph, 16., color))
        .child(bold(t, 14., color))
}

pub fn robot(n: f32) -> Div {
    let u = n / 36.;
    let block = |x: f32, y: f32, w: f32, h: f32, r: f32, c| {
        div()
            .absolute()
            .left(px(x * u))
            .top(px(y * u))
            .w(px(w * u))
            .h(px(h * u))
            .rounded(px(r * u))
            .bg(rgb(c))
    };
    div()
        .relative()
        .size(px(n))
        .flex_none()
        .child(block(16.5, 3., 3., 9., 0., GREEN))
        .child(block(14.5, 0., 7., 7., 3.5, GOLD))
        .child(block(0., 17., 36., 10., 3., GREEN))
        .child(block(3., 10., 30., 23., 6., GREEN))
        .child(block(7., 14., 22., 14., 4., BG))
        .child(block(11., 18., 4., 6., 2., GREEN))
        .child(block(21., 18., 4., 6., 2., GREEN))
}

pub fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}
pub fn score(n: Option<u8>) -> String {
    n.map_or("—".into(), |v| v.to_string())
}
pub fn count(n: usize) -> String {
    if n < 1000 {
        n.to_string()
    } else {
        format!("{},{:03}", n / 1000, n % 1000)
    }
}
pub fn pattern(code: u8, n: f32) -> Div {
    row()
        .gap(px(2.))
        .children(crate::engine::tiles(code).map(|t| {
            div()
                .size(px(n))
                .rounded(px(1.5))
                .bg(rgb(COLORS[t as usize]))
        }))
}
