// =============================================================================
// EH3D-PHOENIX-3DP - src/userkeys.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The keys of the entries of the menus that have no `key_` line of the scheme (see [`crate::keys`]), changed by the person in the settings file: `key.<name of the entry> =
//! <shortcut>`, or `none` for no key. A line that would take the key of another entry, of an action of the scheme or of the frame, that could be typed into a text box, or that
//! uses a key the window reads by itself is refused, the usual key stays and the window says why. The stop is an action of the scheme, so no line here touches it.

use crate::i18n::Msg;
use crate::keys::{Action, Scheme};
use crate::panels;
use eh3d_dock::menu::{Act, Entry, Item, MenuBar};
use eh3d_dock::shortcuts::{DockKeys, Shortcut};

/// What every line of a key of an entry starts with.
pub const PREFIX: &str = "key.";
/// The most lines of keys that are read.
pub const MAX_LINES: usize = 200;
/// The keys the window reads by itself (they close a window or accept what is typed), with or without modifiers. `Ctrl+A` (select all of a text box) is another one.
pub const RESERVED: [&str; 2] = ["Escape", "Enter"];

/// Why a line was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// No entry of the program has that name.
    Unknown,
    /// The value is not a shortcut.
    Unreadable,
    /// A key that would be typed into a text box: it needs Ctrl or Alt, or it is a function key.
    Alone,
    /// The window reads that key by itself.
    Reserved,
    /// Another entry, an action of the scheme or the frame of panels has that shortcut.
    Taken,
    /// The entry has its `key_` line of the scheme.
    OwnLine,
}

impl Why {
    /// What the window says; its place `{}` is the refused line.
    pub fn msg(self) -> Msg {
        match self {
            Why::Unknown => Msg::KeyUnknown,
            Why::Unreadable => Msg::KeyUnreadable,
            Why::Alone => Msg::KeyAlone,
            Why::Reserved => Msg::KeyReserved,
            Why::Taken => Msg::KeyTaken,
            Why::OwnLine => Msg::KeyOwnLine,
        }
    }
}

/// A line that was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The line, cut short.
    pub line: String,
    /// Why.
    pub why: Why,
}

/// The shortcuts that no entry may take: the ones of the frame of panels (with what the person changed in its `dock.key.` lines) and every chord of the scheme.
pub fn taken(scheme: &Scheme, dock_text: &str) -> Vec<Shortcut> {
    let pairs: Vec<(String, String)> = dock_text
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect();
    let frame = DockKeys::from_pairs(&pairs)
        .0
        .named()
        .into_iter()
        .map(|(_, s)| s);
    let own = Action::ALL
        .into_iter()
        .filter_map(|a| scheme.chord(a))
        .filter_map(|c| Shortcut::new(c.ctrl, c.alt, c.shift, &c.key));
    frame.chain(own).collect()
}

fn each<A>(items: &mut [Item<A>], f: &mut dyn FnMut(&mut Entry<A>)) {
    for item in items {
        match item {
            Item::Entry(e) => f(e),
            Item::Submenu(m) => each(&mut m.items, f),
            _ => {}
        }
    }
}

struct Known {
    id: String,
    own: bool,
    key: Option<Shortcut>,
}

struct Wanted {
    at: usize,
    key: Option<Shortcut>,
    line: String,
}

fn read_value(value: &str) -> Result<Option<Shortcut>, Why> {
    if value.eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    let s = Shortcut::parse(value).map_err(|_| Why::Unreadable)?;
    let all = Shortcut::parse("Ctrl+A").ok();
    if RESERVED.contains(&s.key.as_str()) || all.as_ref() == Some(&s) {
        return Err(Why::Reserved);
    }
    let function = s.key.len() > 1 && s.key.starts_with('F');
    if !s.has_modifier() && !function {
        return Err(Why::Alone);
    }
    Ok(Some(s))
}

/// Puts the keys of `lines` (the name of an entry and its value) on the entries of the program in `bar`. `taken` holds the shortcuts no entry may take. Gives the lines that
/// were refused.
pub fn apply<A>(
    bar: &mut MenuBar<A>,
    lines: &[(String, String)],
    taken: &[Shortcut],
) -> Vec<Refused> {
    let mut known: Vec<Known> = Vec::new();
    for menu in &mut bar.menus {
        each(&mut menu.items, &mut |e| {
            known.push(Known {
                id: e.id.clone(),
                own: matches!(e.action, Act::App(_)),
                key: e.shortcut.clone(),
            });
        });
    }
    let mut refused = Vec::new();
    let mut wanted: Vec<Wanted> = Vec::new();
    for (name, value) in lines.iter().take(MAX_LINES) {
        let shown: String = format!("{PREFIX}{name} = {value}")
            .chars()
            .take(80)
            .collect();
        let mut refuse = |why| {
            refused.push(Refused {
                line: shown.clone(),
                why,
            })
        };
        let Some(at) = known.iter().position(|k| k.own && &k.id == name) else {
            refuse(Why::Unknown);
            continue;
        };
        if Action::ALL
            .into_iter()
            .any(|a| panels::menu_entry_of(a) == Some(name.as_str()))
        {
            refuse(Why::OwnLine);
            continue;
        }
        match read_value(value.trim()) {
            Ok(key) => {
                // the last line of an entry is the one that counts
                wanted.retain(|w| w.at != at);
                wanted.push(Wanted {
                    at,
                    key,
                    line: shown.clone(),
                });
            }
            Err(why) => refuse(why),
        }
    }
    // a refused line gives its entry the usual key again, which may clash with another line: so this goes on until nothing clashes
    loop {
        let now = |i: usize| {
            wanted
                .iter()
                .find(|w| w.at == i)
                .map_or(known[i].key.as_ref(), |w| w.key.as_ref())
        };
        let clash = wanted.iter().rposition(|w| {
            w.key.as_ref().is_some_and(|s| {
                taken.contains(s) || (0..known.len()).any(|i| i != w.at && now(i) == Some(s))
            })
        });
        let Some(position) = clash else {
            break;
        };
        let gone = wanted.remove(position);
        refused.push(Refused {
            line: gone.line,
            why: Why::Taken,
        });
    }
    for w in wanted {
        let id = &known[w.at].id;
        for menu in &mut bar.menus {
            each(&mut menu.items, &mut |e| {
                if &e.id == id {
                    e.shortcut = w.key.clone();
                }
            });
        }
    }
    refused
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::SchemeId;
    use crate::panels::{menu_bar, Cmd};

    fn key_of<A>(items: &[Item<A>], id: &str) -> Option<String> {
        items.iter().find_map(|item| match item {
            Item::Entry(e) if e.id == id => e.shortcut.as_ref().map(ToString::to_string),
            Item::Submenu(m) => key_of(&m.items, id),
            _ => None,
        })
    }

    fn key(bar: &MenuBar<Cmd>, id: &str) -> Option<String> {
        bar.menus.iter().find_map(|m| key_of(&m.items, id))
    }

    fn lines(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn the_keys_of_the_other_entries_can_be_changed_and_a_line_that_clashes_is_refused() {
        let scheme = Scheme::of(SchemeId::Family);
        let taken = taken(&scheme, "");
        let mut bar = menu_bar(&scheme);
        let good = lines(&[("edit.orient", "Ctrl+F5"), ("edit.duplicate", "none")]);
        assert!(apply(&mut bar, &good, &taken).is_empty());
        assert_eq!(key(&bar, "edit.orient").as_deref(), Some("Ctrl+F5"));
        assert_eq!(key(&bar, "edit.duplicate"), None);
        let mut bar = menu_bar(&scheme);
        let bad = lines(&[
            ("edit.orient", "K"),
            ("tools.queue", "Ctrl+A"),
            ("tools.demo", "Banana"),
            ("nothing", "Ctrl+K"),
            // the chord of an action of the scheme, and the entry of one
            ("edit.arrange", "Ctrl+S"),
            ("tools.emergency_stop", "Ctrl+F7"),
        ]);
        let why: Vec<Why> = apply(&mut bar, &bad, &taken)
            .iter()
            .map(|r| r.why)
            .collect();
        assert_eq!(why.len(), 6, "{why:?}");
        for expected in [
            Why::Alone,
            Why::Reserved,
            Why::Unreadable,
            Why::Unknown,
            Why::Taken,
            Why::OwnLine,
        ] {
            assert!(why.contains(&expected), "{expected:?}");
        }
        assert_eq!(key(&bar, "edit.arrange").as_deref(), Some("A"));
        assert_eq!(
            key(&bar, "tools.emergency_stop").as_deref(),
            Some("Ctrl+Shift+E")
        );
    }
}
