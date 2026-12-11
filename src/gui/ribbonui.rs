// =============================================================================
// EH3D-PHOENIX-3DP - src/gui/ribbonui.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The drawing of the ribbon (`ribbon` says what is in it), in the form the programs of the suite share. Every button has a drawing and its words, answers the pointer (it lights up
//! and lifts its drawing when the pointer is over it, and sinks while it is pressed) and a group goes to a further row as a whole when the window is narrow, so that no button is cut
//! and no word is broken in two. The first room of the ribbon is the one of the stop.

use crate::glyphs::Glyph;
use crate::i18n::Lang;
use crate::ribbon::{say, Act, Group, Item, Size, Tint};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Layout, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2,
};
use eh3d_dock::icons::Mark;
use eh3d_dock::tokens::SMALL;
use std::sync::Arc;

/// The height of a tall button, and of two short ones in a column.
pub const BUTTON_H: f32 = 62.0;
const SHORT_H: f32 = 30.0;
const GAP: f32 = 2.0;
/// The narrowest tall button.
const BIG_MIN: f32 = 50.0;
/// The width the words of a tall button take before they go to a second line.
const BIG_WORDS: f32 = 64.0;
/// The widest name of a text without spaces that is kept on one line.
const ONE_LINE: f32 = 92.0;
/// The room of the name of a group under its buttons.
const CAPTION_H: f32 = SMALL + 5.0;

/// Paints a drawing of the ribbon in a square.
pub fn paint_glyph(painter: &egui::Painter, rect: Rect, glyph: Glyph, ink: Color32) {
    let side = rect.width().min(rect.height());
    let origin = rect.center() - Vec2::splat(side / 2.0);
    let at = |p: &[f32; 2]| Pos2::new(origin.x + p[0] * side, origin.y + p[1] * side);
    let stroke = Stroke::new((side / 12.0).max(1.2), ink);
    for mark in glyph.marks() {
        match mark {
            Mark::Line(points) => {
                painter.add(Shape::line(points.iter().map(at).collect(), stroke));
            }
            Mark::Fill(points) => {
                painter.add(Shape::convex_polygon(
                    points.iter().map(at).collect(),
                    ink,
                    Stroke::NONE,
                ));
            }
            Mark::Ring(c, r) => {
                painter.circle_stroke(at(c), r * side, stroke);
            }
            Mark::Dot(c, r) => {
                painter.circle_filled(at(c), r * side, ink);
            }
        }
    }
}

/// The colour of a drawing in the look in use.
fn tint_colour(tint: Tint, v: &egui::Visuals) -> Color32 {
    use eh3d_dock::controls::Tint as Shared;
    let shared = match tint {
        Tint::Plain => Shared::Plain,
        Tint::Accent => Shared::Accent,
        Tint::Amber => Shared::Amber,
        Tint::Green => Shared::Green,
        Tint::Blue => Shared::Blue,
        Tint::Violet => Shared::Violet,
        Tint::Red => Shared::Red,
    };
    shared.colour(v)
}

/// The words of a tall button, centred, on at most two lines.
fn two_lines(ui: &Ui, words: &str) -> Arc<egui::Galley> {
    let font = FontId::proportional(SMALL);
    let single = ui
        .painter()
        .layout_no_wrap(words.to_string(), font.clone(), Color32::PLACEHOLDER)
        .size()
        .x;
    let longest = words
        .split_whitespace()
        .map(|w| {
            ui.painter()
                .layout_no_wrap(w.to_string(), font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    // Chinese and Japanese may be broken anywhere, so a short name of theirs is kept on one line; a word of the other languages is never broken
    let anywhere = words.chars().any(|c| c >= '\u{2E80}');
    let mut width = if single <= BIG_WORDS || (anywhere && single <= ONE_LINE) {
        single
    } else if anywhere {
        BIG_WORDS.max(single / 2.0 + SMALL)
    } else {
        longest.max(BIG_WORDS).max(single / 2.0)
    };
    loop {
        let mut job = egui::text::LayoutJob::simple(
            words.to_string(),
            font.clone(),
            Color32::PLACEHOLDER,
            width + 1.0,
        );
        job.halign = Align::Center;
        let galley = ui.painter().layout_job(job);
        if galley.rows.len() <= 2 || width >= single {
            return galley;
        }
        width += 6.0;
    }
}

fn big_width(galley: &egui::Galley, list: bool) -> f32 {
    let extra = if list { 8.0 } else { 0.0 };
    (galley.size().x + 10.0 + extra).max(BIG_MIN)
}

fn short_width(ui: &Ui, words: &str, list: bool) -> f32 {
    let text = ui
        .painter()
        .layout_no_wrap(
            words.to_string(),
            FontId::proportional(SMALL),
            Color32::PLACEHOLDER,
        )
        .size()
        .x;
    text + 34.0 + if list { 8.0 } else { 0.0 }
}

/// The ground of a button as the pointer finds it; gives the colour of its drawing, the colour of its words, how far it is moved and how much its drawing grows.
fn ground(ui: &Ui, rect: Rect, response: &Response, item: &Item) -> (Color32, Color32, Vec2, f32) {
    let enabled = ui.is_enabled();
    let hovered = enabled && response.hovered();
    let down = enabled && response.is_pointer_button_down_on();
    let t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), hovered, 0.12);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let v = ui.visuals();
    let accent = v.hyperlink_color;
    let fill = if down {
        accent.gamma_multiply(0.45)
    } else if item.primary {
        v.selection.bg_fill.lerp_to_gamma(accent, 0.22 * t)
    } else if item.on {
        v.widgets.active.bg_fill
    } else {
        v.widgets.hovered.bg_fill.gamma_multiply(t)
    };
    let outline = if down {
        Stroke::new(2.0, accent)
    } else if item.on || item.primary || response.has_focus() {
        Stroke::new(1.0 + 0.5 * t, accent)
    } else {
        Stroke::new(1.0, accent.gamma_multiply(t))
    };
    let shown = if down { rect.shrink(1.0) } else { rect };
    ui.painter().rect(
        shown,
        CornerRadius::same(6),
        fill,
        outline,
        StrokeKind::Inside,
    );
    let text = if item.primary && !down {
        v.selection.stroke.color
    } else if down {
        v.strong_text_color()
    } else {
        v.widgets.inactive.fg_stroke.color
    };
    let ink = if item.primary || down {
        text
    } else {
        tint_colour(item.tint, v)
    };
    let shift = if down {
        Vec2::new(0.0, 1.5)
    } else {
        Vec2::new(0.0, -t)
    };
    (ink, text, shift, if down { -1.0 } else { 2.0 * t })
}

/// The little triangle of a button that opens a list.
fn list_mark(ui: &Ui, at: Pos2, ink: Color32) {
    ui.painter().add(Shape::convex_polygon(
        vec![
            at + Vec2::new(-3.5, -2.0),
            at + Vec2::new(3.5, -2.0),
            at + Vec2::new(0.0, 2.5),
        ],
        ink,
        Stroke::NONE,
    ));
}

fn tall_button(ui: &mut Ui, item: &Item, words: &str) -> Response {
    let galley = two_lines(ui, words);
    let list = !item.menu.is_empty();
    let size = Vec2::new(big_width(&galley, list), BUTTON_H);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let (ink, text, shift, grow) = ground(ui, rect, &response, item);
    let icon = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 17.0) + shift,
        Vec2::splat(24.0 + grow),
    );
    paint_glyph(ui.painter(), icon, item.glyph, ink);
    // two lines start under the drawing; one line sits in the middle of their room
    let lines = galley.rows.len().max(1) as f32;
    let top = rect.top() + 31.0 + (2.0 - lines).max(0.0) * 6.0;
    ui.painter()
        .galley(Pos2::new(rect.center().x, top) + shift, galley, text);
    if list {
        list_mark(ui, Pos2::new(rect.right() - 8.0, rect.top() + 10.0), text);
    }
    response
}

fn short_button(ui: &mut Ui, item: &Item, words: &str, width: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, SHORT_H), Sense::click());
    let (ink, text, shift, grow) = ground(ui, rect, &response, item);
    let icon = Rect::from_center_size(
        Pos2::new(rect.left() + 15.0, rect.center().y) + shift,
        Vec2::splat(16.0 + grow),
    );
    paint_glyph(ui.painter(), icon, item.glyph, ink);
    let galley = ui.painter().layout_no_wrap(
        words.to_string(),
        FontId::proportional(SMALL),
        Color32::PLACEHOLDER,
    );
    let at = Pos2::new(rect.left() + 28.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(at + shift, galley, text);
    if !item.menu.is_empty() {
        list_mark(ui, Pos2::new(rect.right() - 7.0, rect.center().y), text);
    }
    response
}

/// One button; gives what was asked for.
fn button(ui: &mut Ui, item: &Item, lang: Lang, width: f32) -> Option<Act> {
    let words = item.label.get(lang);
    let response = match item.size {
        Size::Big => tall_button(ui, item, words),
        Size::Small => short_button(ui, item, words, width),
    };
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, words));
    let response = match item.hint {
        Some(hint) if hint.get(lang) != words => response.on_hover_text(hint.get(lang)),
        _ => response,
    };
    if item.menu.is_empty() {
        return item.act.clone().filter(|_| response.clicked());
    }
    let mut chosen = None;
    egui::Popup::menu(&response).show(|ui| {
        ui.set_min_width(220.0);
        for (label, act) in &item.menu {
            if ui.button(label.get(lang)).clicked() {
                chosen = Some(act.clone());
                ui.close();
            }
        }
    });
    chosen
}

/// The columns of a group: a tall button alone, short ones two by two.
fn columns(items: &[Item]) -> Vec<&[Item]> {
    let mut out = Vec::new();
    let mut from = 0;
    while from < items.len() {
        let pair = items[from].size == Size::Small
            && items.get(from + 1).is_some_and(|i| i.size == Size::Small);
        let len = if pair { 2 } else { 1 };
        out.push(&items[from..from + len]);
        from += len;
    }
    out
}

fn column_width(ui: &Ui, column: &[Item], lang: Lang) -> f32 {
    column
        .iter()
        .map(|i| match i.size {
            Size::Big => big_width(&two_lines(ui, i.label.get(lang)), !i.menu.is_empty()),
            Size::Small => short_width(ui, i.label.get(lang), !i.menu.is_empty()),
        })
        .fold(0.0, f32::max)
}

/// The room of a group of this width: its buttons, its name under them and the line after it. `add` draws the buttons.
fn framed(ui: &mut Ui, caption: &str, content: f32, add: impl FnOnce(&mut Ui)) {
    let name = ui
        .painter()
        .layout_no_wrap(
            caption.to_string(),
            FontId::proportional(SMALL),
            Color32::PLACEHOLDER,
        )
        .size()
        .x;
    let size = Vec2::new(content.max(name + 4.0), BUTTON_H + CAPTION_H);
    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
        ui.set_min_size(size);
        ui.spacing_mut().item_spacing = Vec2::new(GAP, 1.0);
        ui.allocate_ui_with_layout(
            Vec2::new(size.x, BUTTON_H),
            Layout::left_to_right(Align::Min),
            |ui| {
                ui.set_min_height(BUTTON_H);
                ui.add_space(((size.x - content) / 2.0).max(0.0));
                add(ui);
            },
        );
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(caption).small().weak());
        });
    });
    let (line, _) = ui.allocate_exact_size(Vec2::new(9.0, size.y), Sense::hover());
    ui.painter().vline(
        line.center().x,
        line.shrink(5.0).y_range(),
        ui.visuals().widgets.noninteractive.bg_stroke,
    );
}

fn group(ui: &mut Ui, group: &Group, lang: Lang) -> Option<Act> {
    let columns = columns(&group.items);
    let widths: Vec<f32> = columns.iter().map(|c| column_width(ui, c, lang)).collect();
    let content = widths.iter().sum::<f32>() + GAP * widths.len().saturating_sub(1) as f32;
    let mut chosen = None;
    framed(ui, say(group.caption, lang), content, |ui| {
        for (column, width) in columns.iter().zip(&widths) {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
                for item in *column {
                    chosen = button(ui, item, lang, *width).or(chosen.take());
                }
            });
        }
    });
    chosen
}

/// What the ribbon of a frame gave: the room it kept for the stop and what was asked for.
pub struct Shown {
    pub stop_slot: Rect,
    pub chosen: Option<Act>,
}

/// The ribbon under the menu bar. The first thing in it is the room of the stop (`stop_width` wide, with `stop_caption` under it), so that no width of the window pushes it out; the
/// window draws the button over it, above everything.
pub fn show(
    ui: &mut Ui,
    groups: &[Group],
    lang: Lang,
    stop_width: f32,
    stop_caption: &str,
) -> Shown {
    let mut stop_slot = Rect::NOTHING;
    let mut chosen = None;
    let frame = egui::Frame::NONE
        .fill(ui.visuals().widgets.noninteractive.bg_fill)
        .inner_margin(egui::Margin::symmetric(8, 4));
    egui::Panel::top("ribbon").frame(frame).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
            framed(ui, stop_caption, stop_width, |ui| {
                stop_slot = ui
                    .allocate_exact_size(Vec2::new(stop_width, BUTTON_H), Sense::hover())
                    .0;
            });
            for g in groups {
                chosen = group(ui, g, lang).or(chosen.take());
            }
        });
    });
    Shown { stop_slot, chosen }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::Tab;
    use crate::ribbon::{groups, Facts};

    /// Draws the ribbon with no window and gives every text painted with its place and the part of the screen it could use.
    fn painted(width: f32, f: &Facts, lang: Lang) -> Vec<(String, Rect, Rect)> {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 700.0));
        let input = || egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let draw = |ui: &mut Ui| {
            show(ui, &groups(f), lang, 120.0, "Stop");
        };
        for _ in 0..3 {
            ctx.run_ui(input(), draw).drop_without_applying_deltas();
        }
        let out = ctx.run_ui(input(), draw);
        let texts = out
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Text(t) => Some((
                    t.galley.text().to_string(),
                    c.shape.visual_bounding_rect(),
                    c.clip_rect.intersect(screen),
                )),
                _ => None,
            })
            .collect();
        out.drop_without_applying_deltas();
        texts
    }

    /// Every button of every view is drawn with its words, whole, from the smallest width of the window up, in every language.
    #[test]
    fn every_button_has_its_words_whole_at_every_width_in_every_language() {
        for view in Tab::ALL {
            let facts = Facts {
                view,
                has_parts: true,
                has_selection: true,
                several_parts: true,
                has_plan: true,
                has_server: true,
                link_allowed: true,
                link_active: true,
                link_printing: true,
                link_connected: true,
                link_may_resume: true,
                link_may_home: true,
                ..Facts::default()
            };
            for lang in Lang::ALL {
                for width in [900.0, 1280.0, 1640.0] {
                    let texts = painted(width, &facts, lang);
                    for g in groups(&facts) {
                        for item in &g.items {
                            let words = item.label.get(lang);
                            let found: Vec<_> = texts.iter().filter(|t| t.0 == words).collect();
                            assert!(
                                !found.is_empty(),
                                "{view:?} {lang:?} {width}: {words} is not drawn"
                            );
                            for (_, place, room) in found {
                                assert!(
                                    room.expand(1.0).contains_rect(*place),
                                    "{view:?} {lang:?} {width}: {words} is cut: {place:?} in {room:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    /// A long word with an accent is not cut in two, as a text without spaces would be.
    #[test]
    fn a_word_is_never_broken_in_two() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            for word in [
                "Einstellungen",
                "Impostazioni",
                "Defini\u{e7}\u{f5}es",
                "Enregistrer",
            ] {
                assert_eq!(two_lines(ui, word).rows.len(), 1, "{word}");
            }
            assert!(two_lines(ui, "An Warteschlange").rows.len() <= 2);
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn short_buttons_go_two_by_two_and_tall_ones_alone() {
        for g in groups(&Facts::default()) {
            let cols = columns(&g.items);
            assert_eq!(cols.iter().map(|c| c.len()).sum::<usize>(), g.items.len());
            for c in cols {
                assert!(c.len() == 1 || c.iter().all(|i| i.size == Size::Small));
                assert!(c.len() <= 2);
            }
        }
    }
}
