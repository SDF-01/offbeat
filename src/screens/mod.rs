pub mod home;
pub mod import;
pub mod library;
pub mod options;
pub mod play;
pub mod story;

use crate::gfx::text::Font;
use crate::gfx::{alpha, hex, Rect, TextStyle, WHITE};
use crate::ui::{self, Style, TEXT};
use crate::{fit, Ctx, Nav, APP_NAME};

/// Height the menu bar takes at the top of the home, songs and options screens.
pub const BAR_H: f32 = 68.0;

/// The shared menu bar. `active`: 0 home, 1 songs, 2 import, 3 options.
pub fn menubar(ctx: &mut Ctx, active: usize) -> Nav {
    let w = ctx.cv.w;
    let mut nav = Nav::None;
    let bar = Rect::new(12.0, 8.0, w - 24.0, 52.0);
    ctx.ui.panel(&mut ctx.cv, bar, 20.0);
    ctx.cv.text(&APP_NAME.to_uppercase(), 34.0, 35.0, ui::display(23.0, WHITE, crate::theme::a()));
    let tabs = [("HOME", Nav::Home), ("SONGS", Nav::Library), ("IMPORT", Nav::YouTube), ("OPTIONS", Nav::Options)];
    for (i, (label, to)) in tabs.into_iter().enumerate() {
        let r = Rect::new(190.0 + i as f32 * 128.0, 17.0, 118.0, 34.0);
        if ctx.ui.button(&mut ctx.cv, &ctx.inp, &format!("tab{i}"), r, label, if i == active { Style::On } else { Style::Glass }) && i != active {
            nav = to;
        }
    }
    let piano = ctx.midi.connected().map(str::to_string);
    let status = match &piano {
        Some(name) => format!("Piano connected  ·  {name}"),
        None => "No piano found  ·  computer keys A–L play notes".to_string(),
    };
    let status = fit(&mut ctx.cv, &status, 12.0, Font::Bold, (w - 770.0).max(60.0));
    let tw = ctx.cv.text_width(&status, 12.0, Font::Bold);
    let dot = if piano.is_some() { hex(0x4dffa0) } else { hex(0xffb84d) };
    ctx.cv.halo(Rect::new(w - 44.0 - tw - 20.0, 30.0, 8.0, 8.0), 4.0, 8.0, alpha(dot, 0.6));
    ctx.cv.circle(w - 44.0 - tw - 16.0, 34.0, 4.0, dot);
    ctx.cv.text(&status, w - 44.0 - tw, 34.0, TextStyle::new(12.0, Font::Bold, TEXT));
    nav
}
