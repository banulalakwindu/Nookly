//! The taskbar add-on's settings that both exes need: what the bar can hold
//! and in what order. All of it lives in settings.txt (`bar_*` keys),
//! written by the notch's Settings window and read by the taskbar.

use crate::store::Settings;

/// What the bar can hold besides widgets: (key, name in Settings, icon).
/// Like Windows, the right end has the hidden icons, the keyboard
/// language, Wi-Fi / sound / battery and the date and time; each can be
/// switched off, moved, and pinned or left to scroll like a widget.
pub const ITEMS: [(&str, &str, &str); 8] = [
    ("start", "Start", "\u{E80A}"),
    ("search", "Search", "\u{E721}"),
    ("apps", "Apps", "\u{ECAA}"),
    ("tray", "Hidden icons", "\u{E70E}"),
    ("lang", "Keyboard language", "\u{E765}"),
    ("quick", "Wi-Fi, sound and battery", "\u{E701}"),
    ("clock", "Date and time", "\u{E823}"),
    ("notifs", "Notifications", "\u{EA8F}"),
];

/// The right end's items that show a picture the notch draws (like a
/// widget): (item, face id, width in DIPs).
pub const SYS: [(&str, &str, f32); 3] = [("lang", "sys_lang", 34.0), ("quick", "sys_quick", 68.0), ("clock", "sys_clock", 66.0)];

/// The same on a side edge, where the bar is only as wide as an app.
pub const SYS_SIDE: [(&str, &str, f32); 3] = [("lang", "sys_lang", 34.0), ("quick", "sys_quickn", 44.0), ("clock", "sys_clockn", 44.0)];

/// The three places things had before there were sections (`bar_layout`,
/// still read, and written until a section is changed): pinned at the left
/// end, in the middle, pinned at the right end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Zone {
    Left,
    Mid,
    Right,
}

impl Zone {
    const ALL: [Zone; 3] = [Zone::Left, Zone::Mid, Zone::Right];
    fn key(self) -> &'static str {
        match self {
            Zone::Left => "l",
            Zone::Mid => "m",
            Zone::Right => "r",
        }
    }
    fn from_key(k: &str) -> Option<Zone> {
        Zone::ALL.into_iter().find(|z| z.key() == k)
    }
}

/// The most sections there can be.
pub const MAX_SECTIONS: usize = 8;
/// A section's own widest width (DIPs): from, to, and a step.
pub const SECTION_W: (u32, u32, u32) = (80, 2000, 40);
/// Where a width of its own starts when it was automatic.
const SECTION_START: u32 = 320;

/// What a section does with more than its width holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Fit {
    /// It scrolls with the wheel.
    #[default]
    Scroll,
    /// Smaller widgets, and fewer apps side by side (the rest under "more").
    Shrink,
}

/// A part of the bar: what's between two breaks.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Section {
    /// Your name for it (empty: "Section" and its place).
    pub name: String,
    /// Its widest width (DIPs; None: as wide as what's in it).
    pub max: Option<u32>,
    pub fit: Fit,
}

impl Section {
    /// What it's called at place `k`.
    pub fn label(&self, k: usize) -> String {
        if self.name.is_empty() { format!("Section {}", k + 1) } else { self.name.clone() }
    }
}

/// The longest name of a section (characters).
pub const NAME_MAX: usize = 32;

/// A name as it's kept: one line, no spaces around it, not too long.
fn clean_name(s: &str) -> String {
    let one = s.split_whitespace().collect::<Vec<_>>().join(" ");
    one.chars().filter(|c| !c.is_control()).take(NAME_MAX).collect::<String>().trim_end().to_string()
}

/// A name in the settings: what parts sections and things there is written
/// as its number.
fn name_out(s: &str) -> String {
    s.replace('%', "%25").replace(',', "%2C").replace('|', "%7C")
}

fn name_in(s: &str) -> String {
    clean_name(&text_in(s))
}

fn text_in(s: &str) -> String {
    s.replace("%2C", ",").replace("%7C", "|").replace("%25", "%")
}

/// One thing on the bar: an item (Start, Apps, the clock...) or a widget.
#[derive(Clone, Debug, PartialEq)]
pub enum Thing {
    Item(&'static str),
    Widget(String, Size),
    /// A pinned app with a place of its own (its key: what the taskbar knows
    /// it by), while the apps are split between sections (`split_apps`).
    App(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub thing: Thing,
    /// The section it's in (its place in `sections`).
    pub sec: usize,
    /// Items can be switched off (widgets are taken off instead).
    pub on: bool,
}

impl Entry {
    fn key(&self) -> String {
        match &self.thing {
            Thing::Item(k) => k.to_string(),
            Thing::Widget(id, _) => format!("@{id}"),
            Thing::App(k) => format!("!{k}"),
        }
    }
    /// In the settings: as before sections (with its place).
    fn save_old(&self) -> String {
        let z = Zone::ALL[self.sec.min(2)].key();
        match &self.thing {
            Thing::Item(k) => format!("{k}:{z}{}", if self.on { "" } else { ":off" }),
            Thing::Widget(id, size) => format!("@{id}:{}:{z}", size.key()),
            // (Only sections have those.)
            Thing::App(_) => String::new(),
        }
    }
    fn save(&self) -> String {
        match &self.thing {
            Thing::Item(k) => format!("{k}{}", if self.on { "" } else { ":off" }),
            Thing::Widget(id, size) => format!("@{id}:{}", size.key()),
            Thing::App(k) => format!("!{}", name_out(k)),
        }
    }
    /// What it is for the islands before sections: Start and Search, the
    /// apps, the widgets, the right end.
    fn kind(&self) -> u8 {
        match &self.thing {
            _ if self.sec == 2 => 3,
            Thing::Item("start" | "search") => 0,
            Thing::Item("apps") => 1,
            Thing::Widget(..) => 2,
            _ => 3,
        }
    }
}

/// Where an item goes when it's new: Windows' places.
fn home(key: &str) -> Zone {
    match key {
        "start" | "search" => Zone::Left,
        "apps" => Zone::Mid,
        _ => Zone::Right,
    }
}

/// The widgets a new taskbar starts with: offline ones (the weather goes
/// online, so it waits until you add it).
const DEFAULT_WIDGETS: &str = "system:m";

/// The sections and everything in them, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub secs: Vec<Section>,
    pub items: Vec<Entry>,
}

/// Are the sections yours (`bar_sections`)? Until one is changed they come
/// from the places before them, and those go on being written.
fn own_sections(st: &Settings) -> bool {
    st.extra.contains_key("bar_sections")
}

fn read_widget(e: &str) -> Option<(Thing, Option<&str>)> {
    let mut p = e.split(':');
    let id = p.next()?;
    let d = def(id)?;
    let size = p.next().and_then(Size::from_key).filter(|s| d.sizes.contains(s)).unwrap_or(d.default);
    Some((Thing::Widget(id.to_string(), size), p.next()))
}

/// Each thing once, and the apps always on.
fn tidy(v: &mut Vec<Entry>) {
    let mut seen: Vec<String> = Vec::new();
    v.retain(|e| {
        let k = e.key();
        let new = !seen.contains(&k);
        seen.push(k);
        new
    });
    for e in v.iter_mut().filter(|e| e.thing == Thing::Item("apps")) {
        e.on = true;
    }
}

/// Items new since the layout was saved go to their home, in the sections
/// `at` gives for it (the right end's before Notifications).
fn add_new(v: &mut Vec<Entry>, at: impl Fn(&[Entry], Zone) -> usize) {
    for (k, _, _) in ITEMS {
        if v.iter().any(|e| e.thing == Thing::Item(k)) {
            continue;
        }
        let bell = v.iter().position(|e| e.thing == Thing::Item("notifs")).filter(|_| home(k) == Zone::Right);
        let sec = bell.map_or_else(|| at(v, home(k)), |i| v[i].sec);
        let to = bell.unwrap_or_else(|| v.iter().rposition(|e| e.sec <= sec).map_or(0, |i| i + 1));
        v.insert(to, Entry { thing: Thing::Item(k), sec, on: true });
    }
}

/// The three places before sections (`bar_layout`; settings from before
/// that, `bar_order` and `bar_widgets` with its pins, are moved over).
fn places(st: &Settings) -> Vec<Entry> {
    let mut v: Vec<Entry> = match st.extra.get("bar_layout") {
        Some(raw) => raw
            .split(',')
            .filter_map(|e| {
                if let Some(w) = e.strip_prefix('@') {
                    let (thing, zone) = read_widget(w)?;
                    Some(Entry { thing, sec: zone.and_then(Zone::from_key).unwrap_or(Zone::Mid) as usize, on: true })
                } else {
                    let mut p = e.split(':');
                    let k = p.next()?;
                    let key = ITEMS.iter().find(|i| i.0 == k)?.0;
                    let zone = p.next().and_then(Zone::from_key).unwrap_or(home(key));
                    let on = p.next() != Some("off");
                    Some(Entry { thing: Thing::Item(key), sec: zone as usize, on })
                }
            })
            .collect(),
        None => moved_over(st),
    };
    tidy(&mut v);
    for e in v.iter_mut().filter(|e| e.thing == Thing::Item("apps")) {
        e.sec = Zone::Mid as usize;
    }
    add_new(&mut v, |_, z| z as usize);
    v.sort_by_key(|e| e.sec);
    v
}

/// The places as sections: one each, or in the styles in several shapes one
/// for each island they made (things of a kind).
fn from_places(v: Vec<Entry>, split: bool) -> Layout {
    if !split {
        return Layout { secs: vec![Section::default(); 3], items: v };
    }
    let (mut n, mut last): (usize, Option<(usize, Option<u8>)>) = (0, None);
    let items = v
        .into_iter()
        .map(|mut e| {
            // (What's off makes no island: it stays with what's before it.)
            let kind = e.on.then(|| e.kind());
            let (zone, was) = last.unwrap_or((e.sec, kind));
            let apart = zone != e.sec || kind.zip(was).is_some_and(|(a, b)| a != b);
            if apart && n + 1 < MAX_SECTIONS {
                n += 1;
            }
            last = Some((e.sec, if apart { kind } else { kind.or(was) }));
            e.sec = n;
            e
        })
        .collect();
    Layout { secs: vec![Section::default(); n + 1], items }
}

/// `start,search|%nWork,%w320,%shrink,apps,@system:m|tray,clock:off`: sections, each
/// with what's its own (%) and its things. Anything unknown is left out.
fn read_sections(raw: &str) -> Layout {
    let mut l = Layout { secs: Vec::new(), items: Vec::new() };
    for part in raw.split('|') {
        if l.secs.len() < MAX_SECTIONS {
            l.secs.push(Section::default());
        }
        let sec = l.secs.len() - 1;
        for e in part.split(',') {
            if let Some(o) = e.strip_prefix('%') {
                if o == "shrink" {
                    l.secs[sec].fit = Fit::Shrink;
                } else if let Some(w) = o.strip_prefix('w').and_then(|w| w.parse::<u32>().ok()) {
                    l.secs[sec].max = Some(w.clamp(SECTION_W.0, SECTION_W.1));
                } else if let Some(n) = o.strip_prefix('n') {
                    l.secs[sec].name = name_in(n);
                }
            } else if let Some((thing, _)) = e.strip_prefix('@').and_then(read_widget) {
                l.items.push(Entry { thing, sec, on: true });
            } else if let Some(k) = e.strip_prefix('!').filter(|k| !k.is_empty()) {
                l.items.push(Entry { thing: Thing::App(text_in(k)), sec, on: true });
            } else {
                let mut p = e.split(':');
                if let Some(i) = p.next().and_then(|k| ITEMS.iter().find(|i| i.0 == k)) {
                    l.items.push(Entry { thing: Thing::Item(i.0), sec, on: p.next() != Some("off") });
                }
            }
        }
    }
    tidy(&mut l.items);
    let end = l.secs.len() - 1;
    add_new(&mut l.items, |v, z| match z {
        Zone::Left => 0,
        // (Beside the widgets, or in the middle.)
        Zone::Mid => v.iter().find(|e| matches!(e.thing, Thing::Widget(..))).map_or(end.min(1), |e| e.sec),
        Zone::Right => end,
    });
    l
}

/// The sections of the bar and what's in them.
pub fn sections(st: &Settings) -> Layout {
    match st.extra.get("bar_sections") {
        Some(raw) => {
            let mut l = read_sections(raw);
            if !split_apps(st) {
                l.items.retain(|e| !matches!(e.thing, Thing::App(_)));
            }
            l
        }
        None => from_places(places(st), shape(st).split()),
    }
}

/// Everything on the bar, in order.
pub fn layout(st: &Settings) -> Vec<Entry> {
    sections(st).items
}

fn save_sections(st: &mut Settings, l: &Layout) {
    let v = write_sections(l);
    st.extra.insert("bar_sections".into(), v);
}

fn write_sections(l: &Layout) -> String {
    let part = |k: usize, s: &Section| -> String {
        let name = (!s.name.is_empty()).then(|| format!("%n{}", name_out(&s.name)));
        let own = name.into_iter().chain(s.max.map(|w| format!("%w{w}"))).chain((s.fit == Fit::Shrink).then(|| "%shrink".to_string()));
        own.chain(l.items.iter().filter(|e| e.sec == k).map(Entry::save)).collect::<Vec<_>>().join(",")
    };
    let v: Vec<String> = l.secs.iter().enumerate().map(|(k, s)| part(k, s)).collect();
    v.join("|")
}

/// Change the things (not the sections): kept the way they're kept now.
fn change(st: &mut Settings, f: impl FnOnce(&mut Vec<Entry>, bool)) {
    if own_sections(st) {
        let mut l = sections(st);
        f(&mut l.items, true);
        save_sections(st, &l);
    } else {
        let mut v = places(st);
        f(&mut v, false);
        let s: Vec<String> = v.iter().map(Entry::save_old).collect();
        st.extra.insert("bar_layout".into(), s.join(","));
    }
}

/// A row of the list in Settings: a section's start, or a thing (its place
/// in `layout`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Section(usize),
    Thing(usize),
    /// With the apps split: a pinned app without a place of its own, under
    /// the place for the other apps.
    Pin(usize),
}

pub fn rows(l: &Layout) -> Vec<Row> {
    let mut v = Vec::new();
    for s in 0..l.secs.len() {
        v.push(Row::Section(s));
        v.extend(l.items.iter().enumerate().filter(|(_, e)| e.sec == s).map(|(i, _)| Row::Thing(i)));
    }
    v
}

/// Put the rows in this order (the first is a section).
fn save_rows(st: &mut Settings, l: &Layout, rows: &[Row]) {
    let mut n = Layout { secs: Vec::new(), items: Vec::new() };
    for r in rows {
        match *r {
            Row::Section(k) => n.secs.push(l.secs[k].clone()),
            Row::Thing(k) => n.items.push(Entry { sec: n.secs.len() - 1, ..l.items[k].clone() }),
            Row::Pin(_) => {}
        }
    }
    save_sections(st, &n);
}

/// Move a thing's row to place `to` (where it is afterwards; past a
/// section's start it's in the section before). Where it is now.
pub fn move_row(st: &mut Settings, from: usize, to: usize) -> usize {
    let l = sections(st);
    let mut v = rows(&l);
    let to = to.clamp(1, v.len() - 1);
    if from == to || !matches!(v.get(from), Some(Row::Thing(_))) {
        return from;
    }
    let r = v.remove(from);
    v.insert(to, r);
    save_rows(st, &l, &v);
    to
}

/// The rows with `pins` pinned apps under the place for the other apps.
pub fn rows_with(l: &Layout, pins: usize) -> Vec<Row> {
    let mut v = rows(l);
    if let Some(at) = v.iter().position(|r| matches!(r, Row::Thing(i) if l.items[*i].thing == Thing::Item("apps"))) {
        v.splice(at + 1..at + 1, (0..pins).map(Row::Pin));
    }
    v
}

/// `move_row` with those pins (their keys) in the list: an app goes to any
/// section, and back when it's dropped among the other apps.
pub fn move_row_with(st: &mut Settings, pins: &[String], from: usize, to: usize) -> usize {
    let l = sections(st);
    let v = rows_with(&l, pins.len());
    let to = to.clamp(1, v.len() - 1);
    let (Some(&row), Some(apps)) = (v.get(from), l.items.iter().position(|e| e.thing == Thing::Item("apps"))) else { return from };
    let key = match row {
        Row::Section(_) => return from,
        Row::Pin(k) => Some(pins[k].clone()),
        Row::Thing(i) => match &l.items[i].thing {
            Thing::App(k) => Some(k.clone()),
            _ => None,
        },
    };
    if from == to {
        return from;
    }
    let find = |st: &Settings, pins: usize, what: &dyn Fn(&Entry) -> bool| {
        let l = sections(st);
        rows_with(&l, pins).iter().position(|r| matches!(r, Row::Thing(i) if what(&l.items[*i]))).unwrap_or(from)
    };
    let Some(key) = key else {
        // (The pins go with their place: nothing else lands between them.)
        let Row::Thing(i) = row else { return from };
        let all = rows(&l);
        let place = |r: Row| all.iter().position(|x| *x == if matches!(r, Row::Pin(_)) { Row::Thing(apps) } else { r }).unwrap_or(0);
        move_row(st, place(row), place(v[to]));
        let k = l.items[i].key();
        return find(st, pins.len(), &|e| e.key() == k);
    };
    let mut n = v.clone();
    n.remove(from);
    n.insert(to, row);
    if matches!(n[to - 1], Row::Pin(_)) || n[to - 1] == Row::Thing(apps) {
        unplace_app(st, &key);
        return find(st, pins.len(), &|e| e.thing == Thing::Item("apps"));
    }
    let sec = n[..to].iter().filter(|r| matches!(r, Row::Section(_))).count() - 1;
    let at = n[to + 1..].iter().find_map(|r| if let Row::Thing(i) = r { Some(*i) } else { None }).unwrap_or(l.items.len());
    place_app(st, &key, sec, Some(at));
    let left = pins.iter().filter(|p| **p != key).count();
    find(st, left, &|e| e.thing == Thing::App(key.clone()))
}

/// Those of the pinned apps without a place of their own.
pub fn loose_pins(l: &Layout, pins: &[Pin]) -> Vec<Pin> {
    pins.iter().filter(|p| !l.items.iter().any(|e| matches!(&e.thing, Thing::App(k) if *k == p.key))).cloned().collect()
}

/// The pinned apps can go to any section (Settings > Taskbar > Sections >
/// Split apps between sections). Off: all of them in one place.
pub fn split_apps(st: &Settings) -> bool {
    flag(st, "bar_split", false)
}

/// Off keeps where the apps were (`bar_split_was`), for when it's on again.
pub fn set_split(st: &mut Settings, on: bool) {
    if on == split_apps(st) {
        return;
    }
    let is_app = |e: &Entry| matches!(e.thing, Thing::App(_));
    let l = sections(st);
    st.extra.insert("bar_split".into(), if on { "1" } else { "0" }.into());
    if !on {
        st.extra.remove("bar_split_was");
        if l.items.iter().any(is_app) {
            st.extra.insert("bar_split_was".into(), write_sections(&l));
            let items = l.items.iter().filter(|e| !is_app(e)).cloned().collect();
            save_sections(st, &Layout { secs: l.secs, items });
        }
        return;
    }
    let Some(mut was) = st.extra.remove("bar_split_was").map(|r| read_sections(&r)) else { return };
    let others: Vec<Entry> = was.items.iter().filter(|e| !is_app(e)).cloned().collect();
    if others == l.items && was.secs.len() == l.secs.len() {
        // (The names and widths as they are now.)
        was.secs = l.secs;
        save_sections(st, &was);
    } else {
        // What's around them changed: to the end of their sections.
        for e in was.items.iter().filter(|e| is_app(e)) {
            if let Thing::App(k) = &e.thing {
                place_app(st, k, e.sec, None);
            }
        }
    }
}

/// Put a pinned app in section `sec`: before the thing at place `at` in
/// `layout`, or (None) beside the section's other apps, or at its end.
pub fn place_app(st: &mut Settings, key: &str, sec: usize, at: Option<usize>) {
    let mut l = sections(st);
    if !split_apps(st) || key.is_empty() {
        return;
    }
    let sec = sec.min(l.secs.len() - 1);
    let mut at = at;
    if let Some(k) = l.items.iter().position(|e| e.thing == Thing::App(key.to_string())) {
        l.items.remove(k);
        at = at.map(|a| if a > k { a - 1 } else { a });
    }
    let (a, b) = (l.items.iter().filter(|e| e.sec < sec).count(), l.items.iter().filter(|e| e.sec <= sec).count());
    let at = at.unwrap_or_else(|| (a..b).rev().find(|&i| matches!(l.items[i].thing, Thing::App(_))).map_or(b, |i| i + 1)).clamp(a, b);
    l.items.insert(at, Entry { thing: Thing::App(key.to_string()), sec, on: true });
    save_sections(st, &l);
}

/// Back to the other apps.
pub fn unplace_app(st: &mut Settings, key: &str) {
    let mut l = sections(st);
    let n = l.items.len();
    l.items.retain(|e| !matches!(&e.thing, Thing::App(k) if k == key));
    if l.items.len() != n {
        save_sections(st, &l);
    }
}

/// The start of section `right` goes to before the thing at `at`; `left` is
/// the one before it that shows (any between have nothing to show). Both
/// keep something.
pub fn move_break(st: &mut Settings, left: usize, right: usize, at: usize) -> bool {
    let mut l = sections(st);
    let a = l.items.iter().filter(|e| e.sec < left).count();
    let b = l.items.iter().filter(|e| e.sec <= right).count();
    if left >= right || at <= a || at >= b || (l.items[at - 1].sec == left && l.items[at].sec == right) {
        return false;
    }
    for (i, e) in l.items.iter_mut().enumerate().take(b).skip(a) {
        e.sec = if i < at { left } else { right };
    }
    save_sections(st, &l);
    true
}

/// A pinned app, as the taskbar tells the notch about them while they can be
/// split (`APPS_FILE`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pin {
    pub key: String,
    pub name: String,
}

const APPS_FILE: &str = "taskbar_apps.txt";

pub fn read_pins() -> Vec<Pin> {
    parse_pins(&crate::store::read(APPS_FILE))
}

fn parse_pins(s: &str) -> Vec<Pin> {
    s.lines().filter_map(|l| l.split_once('\t')).filter(|(k, _)| !k.is_empty()).map(|(k, n)| Pin { key: k.into(), name: n.into() }).collect()
}

/// False: it said so already.
pub fn write_pins(v: &[Pin]) -> bool {
    let one = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let text: String = v.iter().map(|p| format!("{}\t{}\n", one(&p.key), one(&p.name))).collect();
    if crate::store::read(APPS_FILE) == text {
        return false;
    }
    crate::store::write(APPS_FILE, &text);
    true
}

/// What the taskbar asks for (surfaces::COMMAND_*) that only changes the
/// sections. `at`: the message's lParam; `pins`: as in `read_pins`.
pub fn command(st: &mut Settings, what: usize, at: usize, pins: &[Pin]) -> bool {
    use crate::surfaces::*;
    match what {
        COMMAND_BREAK => {
            add_break(st, at);
        }
        COMMAND_JOIN => join_section(st, at),
        COMMAND_AUTOHIDE => toggle_autohide(st, at),
        COMMAND_MOVE_BREAK => {
            move_break(st, at >> 4 & 15, at & 15, at >> 8);
        }
        COMMAND_MOVE_SECTION => {
            move_section(st, at & 15, at >> 4 & 15);
        }
        COMMAND_APP => {
            let Some(p) = pins.get(at & 0xFFF) else { return false };
            let (to, sec) = (at >> 12 & 0x3FF, at >> 22 & 15);
            match sec {
                15 => unplace_app(st, &p.key),
                _ => place_app(st, &p.key, sec, (to != 0x3FF).then_some(to)),
            }
        }
        _ => return false,
    }
    true
}

/// COMMAND_APP's lParam: the pin at this place, to section `sec` (None: back
/// to the other apps), before the thing at `at` (None: beside the apps there).
pub fn app_to(pin: usize, sec: Option<usize>, at: Option<usize>) -> usize {
    pin.min(0xFFF) | at.map_or(0x3FF, |a| a.min(0x3FE)) << 12 | sec.map_or(15, |s| s.min(14)) << 22
}

/// Move a section, with all that's in it and its own settings, to place
/// `to` among the sections. False: it's there already, or there's no such.
pub fn move_section(st: &mut Settings, from: usize, to: usize) -> bool {
    let l = sections(st);
    let n = l.secs.len();
    if from >= n || from == to.min(n - 1) {
        return false;
    }
    let mut order: Vec<usize> = (0..n).collect();
    let s = order.remove(from);
    order.insert(to.min(n - 1), s);
    let new = Layout {
        secs: order.iter().map(|&k| l.secs[k].clone()).collect(),
        items: order.iter().enumerate().flat_map(|(at, &k)| l.items.iter().filter(move |e| e.sec == k).map(move |e| Entry { sec: at, ..e.clone() })).collect(),
    };
    save_sections(st, &new);
    true
}

/// Name a section (empty: its number again).
pub fn rename_section(st: &mut Settings, sec: usize, name: &str) {
    let mut l = sections(st);
    let name = clean_name(name);
    if let Some(s) = l.secs.get_mut(sec).filter(|s| s.name != name) {
        s.name = name;
        save_sections(st, &l);
    }
}

/// A new section: from the thing at place `at` on (past the last: an empty
/// one at the end). False: there can't be more, or one starts there already.
pub fn add_break(st: &mut Settings, at: usize) -> bool {
    let mut l = sections(st);
    let sec = l.items.get(at).map_or(l.secs.len(), |e| e.sec + 1);
    let first = at < l.items.len() && (at == 0 || l.items[at - 1].sec != l.items[at].sec);
    if l.secs.len() >= MAX_SECTIONS || first {
        return false;
    }
    l.secs.insert(sec, Section::default());
    for e in l.items.iter_mut().skip(at) {
        e.sec += 1;
    }
    save_sections(st, &l);
    // In one piece a break is only a gap: the line shows where it is.
    if !shape(st).split() && !st.extra.contains_key("bar_divider") {
        st.extra.insert("bar_divider".into(), "1".into());
    }
    true
}

/// Take a break away: what's after it joins the section before.
pub fn join_section(st: &mut Settings, sec: usize) {
    let mut l = sections(st);
    if sec == 0 || sec >= l.secs.len() {
        return;
    }
    l.secs.remove(sec);
    for e in l.items.iter_mut().filter(|e| e.sec >= sec) {
        e.sec -= 1;
    }
    save_sections(st, &l);
}

pub fn set_fit(st: &mut Settings, sec: usize, fit: Fit) {
    let mut l = sections(st);
    if let Some(s) = l.secs.get_mut(sec) {
        s.fit = fit;
        save_sections(st, &l);
    }
}

/// A section's widest width: a step up or down, or (0) automatic and back.
pub fn step_width(st: &mut Settings, sec: usize, by: i32) {
    let mut l = sections(st);
    if let Some(s) = l.secs.get_mut(sec) {
        s.max = match (s.max, by) {
            (None, _) => Some(SECTION_START),
            (Some(_), 0) => None,
            (Some(w), _) => Some((w as i32 + by * SECTION_W.2 as i32).clamp(SECTION_W.0 as i32, SECTION_W.1 as i32) as u32),
        };
        save_sections(st, &l);
    }
}

/// Back to the sections it comes with. Your widgets stay, and what's off
/// stays off.
pub fn reset_sections(st: &mut Settings) {
    let mut v: Vec<Entry> = ITEMS.iter().filter(|i| home(i.0) == Zone::Left || i.0 == "apps").map(|i| Entry { thing: Thing::Item(i.0), sec: home(i.0) as usize, on: true }).collect();
    let was = layout(st);
    v.extend(was.iter().filter(|e| matches!(e.thing, Thing::Widget(..))).map(|e| Entry { sec: Zone::Mid as usize, ..e.clone() }));
    v.extend(ITEMS.iter().filter(|i| home(i.0) == Zone::Right).map(|i| Entry { thing: Thing::Item(i.0), sec: Zone::Right as usize, on: true }));
    for e in v.iter_mut() {
        e.on = was.iter().find(|w| w.thing == e.thing).is_none_or(|w| w.on);
    }
    st.extra.remove("bar_sections");
    st.extra.remove("bar_divider");
    st.extra.remove("bar_align");
    for s in Style::ALL {
        st.extra.remove(&format!("bar_align_{}", s.key()));
    }
    change(st, |x, _| *x = v);
}

/// Where a style puts its sections along the edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    /// The first at the left, the last at the right, the rest between.
    Spread,
    /// As Windows has it: in the middle, the last one at the right.
    End,
}

impl Align {
    pub const ALL: [Align; 5] = [Align::Left, Align::Center, Align::Right, Align::Spread, Align::End];
    pub fn key(self) -> &'static str {
        match self {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
            Align::Spread => "spread",
            Align::End => "end",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Align::Left => "Left",
            Align::Center => "Centre",
            Align::Right => "Right",
            Align::Spread => "Spaced",
            Align::End => "Like Windows",
        }
    }
    /// On a side edge, where they go from top to bottom.
    pub fn name_on(self, side: bool) -> &'static str {
        match self {
            Align::Left if side => "Top",
            Align::Right if side => "Bottom",
            _ => self.name(),
        }
    }
    /// From one end of the screen to the other.
    pub fn wide(self) -> bool {
        matches!(self, Align::Spread | Align::End)
    }
}

/// Each style's own (`bar_align_<style>`); unless it's set, the one there
/// was for all (`bar_align`), and what the style came with.
pub fn align(st: &Settings, style: Style) -> Align {
    let of = |k: &str| st.extra.get(k).and_then(|v| Align::ALL.into_iter().find(|a| a.key() == v));
    of(&format!("bar_align_{}", style.key())).unwrap_or_else(|| match of("bar_align") {
        Some(Align::Left) => Align::Left,
        _ if matches!(style, Style::Classic | Style::Bare) => Align::End,
        _ => Align::Center,
    })
}

pub fn set_align(st: &mut Settings, a: Align) {
    let k = format!("bar_align_{}", shape(st).style.key());
    st.extra.insert(k, a.key().into());
}

/// Where the sections go in `span` (each one's left, from 0), at least `gap`
/// apart. `end`: the last of them is the one Windows has at the right, with
/// this much air before it while there's room.
pub fn place(align: Align, widths: &[f32], gap: f32, span: f32, end: Option<f32>) -> Vec<f32> {
    let n = widths.len();
    let total = widths.iter().sum::<f32>() + gap * n.saturating_sub(1) as f32;
    let free = (span - total).max(0.0);
    let last = widths.last().copied().unwrap_or(0.0);
    let (mut x, mut step) = (free / 2.0, gap);
    match align {
        Align::Left => x = 0.0,
        Align::Right => x = free,
        Align::Spread if n > 1 => (x, step) = (0.0, gap + free / (n - 1) as f32),
        // (In the middle of the screen, as long as the last leaves room.)
        Align::End if n > 1 && end.is_some() => {
            let most = (free - (end.unwrap_or(gap) - gap).max(0.0)).max(0.0);
            x = ((span - (total - last - gap)) / 2.0).clamp(0.0, most);
        }
        _ => {}
    }
    let mut v: Vec<f32> = widths
        .iter()
        .map(|w| {
            let at = x;
            x += w + step;
            at
        })
        .collect();
    if align == Align::End && n > 1 && end.is_some() {
        v[n - 1] = (span - last).max(v[n - 1]);
    }
    v
}

/// A thin line at each break (where the sections aren't islands).
pub fn divider(st: &Settings) -> bool {
    flag(st, "bar_divider", false) && shape(st).style != Style::Islands
}

/// The layout from the settings before it (the items' order with the
/// widgets in their slot; pinned widgets at the ends).
fn moved_over(st: &Settings) -> Vec<Entry> {
    let list = |k: &str| -> Vec<String> { st.extra.get(k).map(|s| s.split(',').filter(|x| !x.is_empty()).map(String::from).collect()).unwrap_or_default() };
    let (mut saved, off) = (list("bar_order"), list("bar_off"));
    if !saved.iter().any(|k| k == "lang" || k == "quick") {
        saved.retain(|k| k != "clock");
    }
    if saved.is_empty() {
        saved = ITEMS.iter().map(|i| i.0.to_string()).collect();
    }
    if !saved.iter().any(|k| k == "widgets") {
        // The widgets' slot: after the apps.
        let at = saved.iter().position(|k| k == "apps").map_or(saved.len(), |i| i + 1);
        saved.insert(at, "widgets".into());
    }
    let raw = st.extra.get("bar_widgets").cloned().unwrap_or_else(|| DEFAULT_WIDGETS.to_string());
    let widgets: Vec<(String, Size, Zone)> = raw
        .split(',')
        .filter_map(|e| {
            let mut p = e.split(':');
            let id = p.next()?;
            let d = def(id)?;
            let size = p.next().and_then(Size::from_key).filter(|s| d.sizes.contains(s)).unwrap_or(d.default);
            let zone = match p.next() {
                Some("l") => Zone::Left,
                Some("r") => Zone::Right,
                _ => Zone::Mid,
            };
            Some((id.to_string(), size, zone))
        })
        .collect();
    let mut v = Vec::new();
    for k in &saved {
        if k == "widgets" {
            for (id, size, zone) in &widgets {
                v.push(Entry { thing: Thing::Widget(id.clone(), *size), sec: *zone as usize, on: true });
            }
        } else if let Some(i) = ITEMS.iter().find(|i| i.0 == k) {
            v.push(Entry { thing: Thing::Item(i.0), sec: home(i.0) as usize, on: !off.contains(k) });
        }
    }
    v
}

/// The items, in order, and whether each is on.
pub fn order(st: &Settings) -> Vec<(&'static str, bool)> {
    layout(st)
        .into_iter()
        .filter_map(|e| match e.thing {
            Thing::Item(k) => Some((k, e.on)),
            _ => None,
        })
        .collect()
}

/// What the bars on the other screens leave out unless you say otherwise:
/// there it's the apps and the widgets that are used.
const OTHER_HIDES: &str = "start,search,tray,lang,quick,clock,notifs";

fn other_hidden(st: &Settings) -> Vec<String> {
    st.extra.get("bar_other_hide").map_or(OTHER_HIDES, String::as_str).split(',').filter(|s| !s.is_empty()).map(String::from).collect()
}

/// Is there a bar on the other screens?
pub fn other_screens(st: &Settings) -> bool {
    flag(st, "bar_screens", true)
}

/// Do the bars on the other screens show this (an item's key, or "@" and a
/// widget's id)? Whether the main one does doesn't matter for an item.
pub fn other_shows(st: &Settings, key: &str) -> bool {
    !other_hidden(st).iter().any(|k| k == key)
}

pub fn other_toggle(st: &mut Settings, key: &str) {
    let mut v = other_hidden(st);
    match v.iter().position(|k| k == key) {
        Some(i) => {
            v.remove(i);
        }
        None => v.push(key.to_string()),
    }
    st.extra.insert("bar_other_hide".into(), v.join(","));
}

/// Is an item on any bar?
pub fn anywhere(st: &Settings, key: &str) -> bool {
    order(st).iter().any(|&(k, on)| k == key && on) || (other_screens(st) && other_shows(st, key))
}

/// Switch an item on or off.
pub fn set_shown(st: &mut Settings, key: &str, shown: bool) {
    change(st, |v, _| {
        if let Some(e) = v.iter_mut().find(|e| matches!(e.thing, Thing::Item(k) if k == key)) {
            e.on = shown || key == "apps";
        }
    });
}

pub fn flag(st: &Settings, key: &str, default: bool) -> bool {
    st.extra.get(key).map_or(default, |v| v == "1")
}

/// Does the bar on this screen auto-hide? (0: the main one; else the number
/// in Windows' name for the screen, `screen_no`.) The same on all of them,
/// unless they're set one by one ("bar_autohide_each"): then a screen that
/// wasn't set stays as they all were.
pub fn autohide(st: &Settings, screen: usize) -> bool {
    let all = flag(st, "bar_autohide", false);
    if !flag(st, "bar_autohide_each", false) {
        return all;
    }
    hides(st).into_iter().find(|h| h.0 == screen).map_or(all, |h| h.1)
}

/// Auto-hide on or off: on this screen, or on all when they're the same.
pub fn toggle_autohide(st: &mut Settings, screen: usize) {
    let to = !autohide(st, screen);
    if !flag(st, "bar_autohide_each", false) {
        st.extra.insert("bar_autohide".into(), if to { "1" } else { "0" }.into());
        return;
    }
    let mut v = hides(st);
    v.retain(|h| h.0 != screen);
    v.push((screen, to));
    v.sort();
    let v: Vec<String> = v.into_iter().map(|(n, on)| format!("{n}:{}", on as u8)).collect();
    st.extra.insert("bar_autohide_at".into(), v.join(","));
}

fn hides(st: &Settings) -> Vec<(usize, bool)> {
    let v = st.extra.get("bar_autohide_at").map_or("", String::as_str);
    v.split(',').filter_map(|p| p.split_once(':')).filter_map(|(n, on)| Some((n.parse().ok()?, on == "1"))).collect()
}

/// The number in a screen's device name (`\\.\DISPLAY2`: 2; the main one's
/// is empty: 0).
pub fn screen_no(device: &str) -> usize {
    let n = device.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    device[n..].parse().unwrap_or(0)
}

/// The taskbar's theme key: its own, or the notch's ("follow", the default).
pub fn theme_key(st: &Settings) -> String {
    let key = match st.extra.get("bar_theme").map(String::as_str) {
        Some(k) if !k.is_empty() && k != "follow" => k.to_string(),
        _ => st.theme.clone(),
    };
    // Without a background, dark text would be lost on most wallpapers.
    if st.extra.get("bar_style").is_some_and(|s| s == Style::Bare.key()) {
        let t = crate::gfx::pick_theme(st, &key, false);
        if !t.glass && crate::gfx::luminance(t.bg) > 0.45 {
            return "default".into();
        }
    }
    key
}

// -------------------------------------------------------------- style

/// How the bar looks (`bar_style`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Grown out of the screen edge like the notch (the default).
    Notch,
    /// A few rounded islands: Start, the apps, the widgets, the right end.
    Islands,
    /// One rounded bar, a little off the edge.
    Floating,
    /// Along the whole edge, like Windows' own.
    Classic,
    /// No background at all.
    Bare,
}

impl Style {
    pub const ALL: [Style; 5] = [Style::Notch, Style::Islands, Style::Floating, Style::Classic, Style::Bare];
    pub fn key(self) -> &'static str {
        match self {
            Style::Notch => "notch",
            Style::Islands => "islands",
            Style::Floating => "floating",
            Style::Classic => "classic",
            Style::Bare => "bare",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Style::Notch => "Notch",
            Style::Islands => "Islands",
            Style::Floating => "Floating",
            Style::Classic => "Classic",
            Style::Bare => "Bare",
        }
    }
    /// Which of the options below mean anything for it.
    pub fn has(self, key: &str) -> bool {
        match key {
            "bar_corners" => matches!(self, Style::Islands | Style::Floating),
            "bar_opacity" => matches!(self, Style::Islands | Style::Floating | Style::Classic),
            "bar_gap" => matches!(self, Style::Islands | Style::Floating | Style::Bare),
            "bar_thick" | "bar_edge" => self != Style::Notch,
            _ => true,
        }
    }
}

/// Everything about the bar's shape (DIPs), as the settings say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub style: Style,
    pub height: f32,
    /// Corner radius.
    pub radius: f32,
    /// Its distance from the screen edge.
    pub gap: f32,
    /// How solid its background is (0 .. 1).
    pub opacity: f32,
    /// Along the top edge (else the bottom); with `side`, the left one (else
    /// the right).
    pub top: bool,
    /// Along the left or right edge: from top to bottom.
    pub side: bool,
}

impl Shape {
    /// In several shapes (else one holds it all).
    pub fn split(&self) -> bool {
        matches!(self.style, Style::Islands | Style::Bare)
    }
    /// The room inside a shape's ends (`notch`: the notch style's).
    pub fn pad(&self, notch: f32) -> f32 {
        match self.style {
            Style::Notch => notch,
            Style::Islands => 6.0,
            Style::Bare => 4.0,
            Style::Floating | Style::Classic => 8.0,
        }
    }
}

/// The option `key`, or what it is unless you say otherwise.
pub fn option(st: &Settings, style: Style, key: &str) -> String {
    let d = match key {
        "bar_corners" => "round",
        "bar_opacity" => "100",
        "bar_gap" if style == Style::Bare => "0",
        "bar_gap" => "8",
        "bar_thick" => "m",
        "bar_edge" => "bottom",
        _ => "",
    };
    st.extra.get(key).filter(|v| !v.is_empty()).map_or(d, String::as_str).to_string()
}

pub fn shape(st: &Settings) -> Shape {
    let style = st.extra.get("bar_style").and_then(|k| Style::ALL.into_iter().find(|s| s.key() == k)).unwrap_or(Style::Notch);
    if style == Style::Notch {
        return Shape { style, height: 48.0, radius: 16.0, gap: 0.0, opacity: 1.0, top: false, side: false };
    }
    let opt = |k: &str| option(st, style, k);
    let num = |k: &str, d: f32, lo: f32, hi: f32| opt(k).parse::<f32>().ok().filter(|v| v.is_finite()).unwrap_or(d).clamp(lo, hi);
    let height = match opt("bar_thick").as_str() {
        "s" => 44.0,
        "l" => 56.0,
        _ => 48.0,
    };
    let radius = match opt("bar_corners").as_str() {
        _ if style == Style::Classic => 0.0,
        "soft" => 12.0,
        "square" => 0.0,
        _ => height / 2.0,
    };
    let gap = if style == Style::Classic { 0.0 } else { num("bar_gap", 8.0, 0.0, 24.0) };
    let opacity = if style.has("bar_opacity") { num("bar_opacity", 100.0, 20.0, 100.0) / 100.0 } else { 1.0 };
    let edge = opt("bar_edge");
    Shape { style, height, radius, gap, opacity, top: matches!(edge.as_str(), "top" | "left"), side: matches!(edge.as_str(), "left" | "right") }
}

// ------------------------------------------------------------ widgets
//
// Four kinds of things, never mixed up:
//   panels          the notch's tabs (Music, Todo...)
//   live activities short-lived, on the notch's sides (a song, a timer)
//   status          tiny always-on values on the notch's sides (battery...)
//   widgets         cards on the taskbar, each about ONE thing, in sizes
//
// A widget shows one subject (Clock is the time, Date the date, Date & Time
// both); a bigger size shows more of it. The notch draws them all (see
// surfaces.rs), so a widget looks the same wherever it's drawn.

/// A widget's size on the taskbar: the bar is one height, so sizes are
/// widths (Small is about one app tile).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Size {
    S,
    M,
    L,
    W,
}

impl Size {
    pub const ALL: [Size; 4] = [Size::S, Size::M, Size::L, Size::W];
    pub fn key(self) -> &'static str {
        match self {
            Size::S => "s",
            Size::M => "m",
            Size::L => "l",
            Size::W => "w",
        }
    }
    pub fn from_key(k: &str) -> Option<Size> {
        Size::ALL.into_iter().find(|s| s.key() == k)
    }
    /// Width in DIPs (the height is surfaces::FACE_H).
    pub fn width(self) -> f32 {
        match self {
            Size::S => 44.0,
            Size::M => 100.0,
            Size::L => 156.0,
            Size::W => 236.0,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Size::S => "Small",
            Size::M => "Medium",
            Size::L => "Large",
            Size::W => "Wide",
        }
    }
    /// The letter on a size chip.
    pub fn letter(self) -> &'static str {
        match self {
            Size::S => "S",
            Size::M => "M",
            Size::L => "L",
            Size::W => "W",
        }
    }
}

/// A widget anyone can put on the taskbar.
pub struct Def {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    /// Where it's listed in Settings > Taskbar > Widgets.
    pub group: &'static str,
    /// What it shows, in a few words.
    pub about: &'static str,
    pub sizes: &'static [Size],
    pub default: Size,
    /// The notch feature it comes from ("" when always there), so Settings
    /// can say what to switch on.
    pub feature: &'static str,
}

const SMLW: &[Size] = &[Size::S, Size::M, Size::L, Size::W];
const SML: &[Size] = &[Size::S, Size::M, Size::L];
const SM: &[Size] = &[Size::S, Size::M];
const MLW: &[Size] = &[Size::M, Size::L, Size::W];

pub const GROUPS: [&str; 5] = ["Time & date", "System", "Weather & sky", "Media & money", "Your day"];

const fn d(id: &'static str, name: &'static str, icon: &'static str, group: &'static str, about: &'static str, sizes: &'static [Size], default: Size, feature: &'static str) -> Def {
    Def { id, name, icon, group, about, sizes, default, feature }
}

/// Every taskbar widget, in the order Settings lists them.
pub const CATALOG: &[Def] = &[
    d("clock", "Clock", "\u{E917}", "Time & date", "The time", SMLW, Size::M, ""),
    d("date", "Date", "\u{E787}", "Time & date", "Today's date", SMLW, Size::M, ""),
    d("datetime", "Date & Time", "\u{E823}", "Time & date", "The time and today's date together", MLW, Size::L, ""),
    d("worldclock", "World clock", "\u{E909}", "Time & date", "The time in other cities", MLW, Size::L, ""),
    d("dayprog", "Day progress", "\u{E916}", "Time & date", "How much of today has gone", SMLW, Size::S, ""),
    d("yearprog", "Year progress", "\u{E81C}", "Time & date", "How much of the year has gone", SMLW, Size::M, ""),
    d("uptime", "Uptime", "\u{E7E8}", "Time & date", "How long since Windows started", SML, Size::M, ""),
    d("system", "CPU & memory", "\u{E9D9}", "System", "Processor and memory, two live graphs", MLW, Size::L, "System Monitor"),
    d("cpu", "CPU", "\u{E950}", "System", "Processor use, with a graph", SMLW, Size::M, "System Monitor"),
    d("ram", "Memory", "\u{E964}", "System", "Memory in use, with a graph", SMLW, Size::M, "System Monitor"),
    d("net", "Network speed", "\u{E896}", "System", "Download and upload speed", SMLW, Size::M, "System Monitor"),
    d("disk", "Free space", "\u{EDA2}", "System", "Space left on your drives", SMLW, Size::M, ""),
    d("battery", "Battery", "\u{E83F}", "System", "Charge, charging and time left", SMLW, Size::M, ""),
    d("wifi", "Wi-Fi", "\u{E701}", "System", "Signal and network name", SMLW, Size::S, ""),
    d("volume", "Volume", "\u{E767}", "System", "Sound level", SMLW, Size::S, ""),
    d("mic", "Microphone", "\u{E720}", "System", "Muted or on", SM, Size::S, ""),
    d("bluetooth", "Bluetooth", "\u{E702}", "System", "On, off and connected devices", SMLW, Size::S, ""),
    d("lang", "Keyboard language", "\u{E765}", "System", "The keyboard language you type in", SM, Size::S, ""),
    d("recycle", "Recycle Bin", "\u{E74D}", "System", "What's in the Recycle Bin", SML, Size::S, ""),
    d("mode", "Light / dark", "\u{E793}", "System", "Windows' light or dark mode", SM, Size::S, ""),
    d("weather", "Weather", "\u{E706}", "Weather & sky", "Temperature, sky and the day's high and low", SMLW, Size::M, ""),
    d("sun", "Sunrise & sunset", "\u{E706}", "Weather & sky", "When the sun rises and sets, and daylight left", SMLW, Size::M, ""),
    d("moon", "Moon", "\u{E708}", "Weather & sky", "Tonight's moon and the next full moon", SML, Size::S, ""),
    d("media", "Now playing", "\u{E8D6}", "Media & money", "The song or video playing, with its cover", SMLW, Size::L, "Now Playing"),
    d("currency", "Currency", "\u{E8C7}", "Media & money", "Exchange rate of a pair you pick, today", SMLW, Size::M, ""),
    d("tasks", "Tasks", "\u{E73A}", "Your day", "Your next task and how many are left", SMLW, Size::M, "TodoList"),
    d("focus", "Focus", "\u{E916}", "Your day", "Focus time today", SMLW, Size::M, "Pomodoro"),
    d("water", "Water", "\u{E7BE}", "Your day", "Glasses of water today", SMLW, Size::M, "Water Reminder"),
    d("screentime", "Screen time", "\u{E7F4}", "Your day", "Time at the screen today", SMLW, Size::M, "Health"),
    d("countdown", "Countdown", "\u{E787}", "Your day", "Days until your next date", SMLW, Size::M, "Countdowns"),
    d("next_prayer", "Next prayer", "\u{E708}", "Your day", "The next prayer and when", SMLW, Size::M, "Prayer Times"),
    d("quote", "Quote of the day", "\u{E8F2}", "Your day", "A new thought each day", MLW, Size::W, ""),
];

/// What a widget's bubble shows: a notch panel that is about the same
/// thing (by its title), or a view of the widget's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Full {
    Panel(&'static str),
    Own,
}

/// Each widget's bubble (every widget has one, and each is its own).
pub fn full_for(id: &str) -> Option<Full> {
    Some(match id {
        "date" => Full::Panel("Calendar"),
        "volume" => Full::Panel("Volume"),
        "media" => Full::Panel("Now Playing"),
        "weather" => Full::Panel("Weather"),
        "tasks" => Full::Panel("TodoList"),
        "focus" => Full::Panel("Pomodoro"),
        "water" => Full::Panel("Water Reminder"),
        "screentime" => Full::Panel("Health"),
        "countdown" => Full::Panel("Countdowns"),
        "next_prayer" => Full::Panel("Prayer Times"),
        _ if def(id).is_some() => Full::Own,
        _ => return None,
    })
}

/// The notch panel a widget's bubble shows, if it shows one.
pub fn panel_for(id: &str) -> Option<&'static str> {
    match full_for(id) {
        Some(Full::Panel(t)) => Some(t),
        _ => None,
    }
}

pub fn def(id: &str) -> Option<&'static Def> {
    CATALOG.iter().find(|d| d.id == id)
}

/// A widget placed on the taskbar, at a size.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub id: String,
    pub size: Size,
}

impl Placed {
    /// Its face's name in the shared block: "clock@m".
    pub fn face(&self) -> String {
        format!("{}@{}", self.id, self.size.key())
    }
    /// Its width in DIPs.
    pub fn width(&self) -> f32 {
        SYS.iter().chain(&SYS_SIDE).find(|s| s.1 == self.id).map_or(self.size.width(), |s| s.2)
    }
}

/// Is there a picture of it as small as an app? (On a side edge the others
/// are their icon.)
pub fn narrow(id: &str) -> bool {
    def(id).is_some_and(|d| d.sizes.contains(&Size::S))
}

/// The widgets on the taskbar, in the layout's order (each once), at the
/// size they show: on a side edge the smallest.
pub fn placed(st: &Settings) -> Vec<Placed> {
    let side = shape(st).side;
    layout(st)
        .into_iter()
        .filter_map(|e| match e.thing {
            Thing::Widget(id, size) => Some(Placed { size: if side && narrow(&id) { Size::S } else { size }, id }),
            _ => None,
        })
        .collect()
}

/// The place in `v` of the widget at place `pos` among the widgets.
fn widget_at(v: &[Entry], pos: usize) -> Option<usize> {
    v.iter().enumerate().filter(|(_, e)| matches!(e.thing, Thing::Widget(..))).nth(pos).map(|(i, _)| i)
}

/// Put a widget on the taskbar (its usual size), after the other widgets
/// beside the apps; each goes on once (its size says how much it shows).
pub fn add_widget(st: &mut Settings, id: &str) {
    let Some(d) = def(id) else { return };
    if placed(st).iter().any(|p| p.id == id) {
        return;
    }
    let thing = Thing::Widget(id.to_string(), d.default);
    change(st, |v, own| {
        let apps = v.iter().position(|e| e.thing == Thing::Item("apps")).unwrap_or(0);
        let end = v.last().map_or(0, |e| e.sec);
        // (Never into the last section: that's the right end's.)
        let beside = |e: &Entry| e.sec == v[apps].sec || (e.sec > v[apps].sec && e.sec < end && matches!(e.thing, Thing::Widget(..)));
        let near = if own { v.iter().rposition(beside).unwrap_or(apps) } else { v.iter().rposition(|e| e.sec < 2).unwrap_or(apps) };
        let sec = if own { v[near].sec } else { Zone::Mid as usize };
        v.insert(near + 1, Entry { thing, sec, on: true });
    });
}

/// Take the widget at `pos` off the taskbar.
pub fn remove_widget(st: &mut Settings, pos: usize) {
    change(st, |v, _| {
        if let Some(k) = widget_at(v, pos) {
            v.remove(k);
        }
    });
}

/// Change the size of the widget at `pos`.
pub fn resize_widget(st: &mut Settings, pos: usize, size: Size) {
    change(st, |v, _| {
        if let Some(Thing::Widget(id, s)) = widget_at(v, pos).map(|k| &mut v[k].thing) {
            if def(id).is_some_and(|d| d.sizes.contains(&size)) {
                *s = size;
            }
        }
    });
}

/// The sizes of a widget smaller than this one, the nearest first.
pub fn smaller(id: &str, size: Size) -> Vec<Size> {
    let has = def(id).map_or(&[][..], |d| d.sizes);
    has.iter().rev().copied().filter(|s| s.width() < size.width()).collect()
}

/// The faces the notch draws for the taskbar (each widget and size once),
/// while the taskbar is on.
pub fn faces(st: &Settings) -> Vec<Placed> {
    if !flag(st, "taskbar_on", false) {
        return Vec::new();
    }
    let on = |key: &str| anywhere(st, key);
    let mut v = placed(st);
    let side = shape(st).side;
    if side {
        v.retain(|p| narrow(&p.id));
    }
    // In a section that shrinks, the smaller ones too.
    let l = sections(st);
    for e in l.items.iter().filter(|e| !side && l.secs[e.sec].fit == Fit::Shrink) {
        if let Thing::Widget(id, size) = &e.thing {
            v.extend(smaller(id, *size).into_iter().map(|size| Placed { id: id.clone(), size }));
        }
    }
    // The right end's language, Wi-Fi / sound / battery and clock.
    for (item, id, _) in if side { SYS_SIDE } else { SYS } {
        if on(item) {
            v.push(Placed { id: id.to_string(), size: Size::S });
        }
    }
    let mut seen = Vec::new();
    v.retain(|p| {
        let f = p.face();
        let new = !seen.contains(&f);
        seen.push(f);
        new
    });
    v
}

/// The taskbar is on and shows this widget (so the notch keeps its value
/// up to date, as it does for its own status items).
pub fn bar_wants(st: &Settings, id: &str) -> bool {
    flag(st, "taskbar_on", false)
        && (placed(st).iter().any(|p| p.id == id) || matches!(id, "wifi" | "volume" | "battery") && order(st).iter().any(|&(k, on)| k == "quick" && on))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a side edge: small widgets, no picture for those that have none so
    /// small, and nothing changes for the other edges.
    #[test]
    fn side_edges() {
        let mut s = st();
        for (k, v) in [("taskbar_on", "1"), ("bar_style", "islands"), ("bar_layout", "@weather:l:m,@datetime:l:m,start:l,apps:m,quick:r,clock:r")] {
            s.extra.insert(k.into(), v.into());
        }
        let names = |s: &Settings| faces(s).iter().map(Placed::face).collect::<Vec<_>>();
        let was = names(&s);
        assert!(was.contains(&"weather@l".to_string()) && was.contains(&"sys_quick@s".to_string()));
        for (edge, top, side) in [("bottom", false, false), ("top", true, false), ("left", true, true), ("right", false, true)] {
            s.extra.insert("bar_edge".into(), edge.into());
            let sh = shape(&s);
            assert_eq!((sh.top, sh.side), (top, side));
            let now = names(&s);
            if side {
                assert!(now.contains(&"weather@s".to_string()) && now.contains(&"sys_quickn@s".to_string()) && now.contains(&"sys_clockn@s".to_string()));
                assert!(!now.iter().any(|f| f.starts_with("datetime") || f == "sys_clock@s"));
                assert!(faces(&s).iter().all(|p| p.width() <= 44.0));
            } else {
                assert_eq!(now, was);
            }
        }
        // (The notch style has only the bottom.)
        s.extra.insert("bar_style".into(), "notch".into());
        assert!(!shape(&s).side);
    }

    fn st() -> Settings {
        let mut s = Settings::load();
        s.extra.clear();
        s
    }

    fn ids(s: &Settings) -> Vec<String> {
        placed(s).into_iter().map(|p| format!("{}:{}", p.id, p.size.key())).collect()
    }

    fn keys(s: &Settings) -> Vec<String> {
        places(s).iter().map(|e| e.save_old()).collect()
    }

    /// The sections, as they'd be saved.
    fn secs(s: &Settings) -> String {
        let mut c = s.clone();
        save_sections(&mut c, &sections(s));
        c.extra["bar_sections"].clone()
    }

    fn set(s: &mut Settings, k: &str, v: &str) {
        s.extra.insert(k.into(), v.into());
    }

    #[test]
    fn default_layout() {
        let s = st();
        assert_eq!(keys(&s), ["start:l", "search:l", "apps:m", "@system:m:m", "tray:r", "lang:r", "quick:r", "clock:r", "notifs:r"]);
        assert!(order(&s).iter().all(|x| x.1));
    }

    #[test]
    fn styles_and_their_options() {
        let mut s = st();
        let notch = shape(&s);
        assert_eq!((notch.style, notch.height, notch.gap, notch.top), (Style::Notch, 48.0, 0.0, false));
        // The options never touch the notch style.
        for (k, v) in [("bar_thick", "l"), ("bar_gap", "20"), ("bar_edge", "top"), ("bar_opacity", "50")] {
            s.extra.insert(k.into(), v.into());
        }
        assert_eq!(shape(&s), notch);
        s.extra.insert("bar_style".into(), "islands".into());
        let i = shape(&s);
        assert_eq!((i.height, i.radius, i.gap, i.opacity, i.top), (56.0, 28.0, 20.0, 0.5, true));
        s.extra.insert("bar_style".into(), "classic".into());
        assert_eq!((shape(&s).gap, shape(&s).radius), (0.0, 0.0));
        // Nonsense: as if it weren't there.
        s.extra.insert("bar_gap".into(), "NaN".into());
        s.extra.insert("bar_style".into(), "floating".into());
        assert_eq!(shape(&s).gap, 8.0);
        s.extra.insert("bar_style".into(), "whatever".into());
        assert_eq!(shape(&s), notch);
    }

    #[test]
    fn old_settings_move_over() {
        let mut s = st();
        s.extra.insert("bar_order".into(), "start,search,apps,widgets,tray,notifs".into());
        s.extra.insert("bar_off".into(), "search".into());
        s.extra.insert("bar_widgets".into(), "clock:s,date:m:r,cpu:m:l".into());
        assert_eq!(keys(&s), ["start:l", "search:l:off", "@cpu:m:l", "apps:m", "@clock:s:m", "@date:m:r", "tray:r", "lang:r", "quick:r", "clock:r", "notifs:r"]);
        assert_eq!(secs(&s), "start,search:off,@cpu:m|apps,@clock:s|@date:m,tray,lang,quick,clock,notifs");
    }

    #[test]
    fn places_become_sections() {
        let mut s = st();
        assert_eq!(secs(&s), "start,search|apps,@system:m|tray,lang,quick,clock,notifs");
        // Changing what's on it isn't changing the sections: still kept as before.
        add_widget(&mut s, "clock");
        add_widget(&mut s, "clock");
        assert_eq!(ids(&s), ["system:m", "clock:m"]);
        resize_widget(&mut s, 0, Size::L);
        set_shown(&mut s, "search", false);
        assert!(!s.extra.contains_key("bar_sections"));
        assert_eq!(secs(&s), "start,search:off|apps,@system:l,@clock:m|tray,lang,quick,clock,notifs");
        // As islands each kind was its own, and what's off makes none.
        set(&mut s, "bar_style", "islands");
        set(&mut s, "bar_layout", "@weather:m:l,@media:l:l,start:m,search:m:off,apps:m,lang:r,@recycle:s:r,quick:r,notifs:r,tray:r,clock:r:off");
        assert_eq!(secs(&s), "@weather:m,@media:l|start,search:off|apps|lang,@recycle:s,quick,notifs,tray,clock:off");
        set(&mut s, "bar_layout", "search:l:off,start:l,tray:m:off,apps:m,notifs:r");
        assert_eq!(secs(&s), "search:off,start|tray:off,apps|lang,quick,clock,notifs");
    }

    #[test]
    fn rows_and_breaks_move() {
        let mut s = st();
        // Row 0 is the first section; the system widget is row 5.
        assert_eq!(rows(&sections(&s))[3..6], [Row::Section(1), Row::Thing(2), Row::Thing(3)]);
        move_row(&mut s, 5, 1);
        assert_eq!(secs(&s), "@system:m,start,search|apps|tray,lang,quick,clock,notifs");
        // The apps go anywhere too: up past their section's start, they're
        // in the one before.
        assert_eq!(move_row(&mut s, 5, 4), 4);
        assert_eq!(move_row(&mut s, 2, 1) + move_row(&mut s, 1, 2), 3);
        assert_eq!(secs(&s), "@system:m,start,search,apps||tray,lang,quick,clock,notifs");
        // (A section's start isn't a thing, and there's nothing past the end.)
        assert_eq!((move_row(&mut s, 0, 3), move_row(&mut s, 5, 2), move_row(&mut s, 99, 3), move_row(&mut s, 1, 0)), (0, 5, 99, 1));
        set(&mut s, "bar_sections", "@system:m|%w320,%shrink,start,search,apps|tray,lang,quick,clock,notifs");
        assert_eq!(sections(&s).secs.len(), 3);
        // A break before the search; not twice at one place.
        assert!(add_break(&mut s, 2) && !add_break(&mut s, 2) && !add_break(&mut s, 0));
        assert_eq!(secs(&s), "@system:m|%w320,%shrink,start|search,apps|tray,lang,quick,clock,notifs");
        assert_eq!(s.extra["bar_divider"], "1");
        join_section(&mut s, 0);
        join_section(&mut s, 1);
        assert_eq!(secs(&s), "@system:m,start|search,apps|tray,lang,quick,clock,notifs");
        // An empty one at the end, up to the most there can be.
        let n = layout(&s).len();
        while add_break(&mut s, n) {}
        assert_eq!(sections(&s).secs.len(), MAX_SECTIONS);
        assert_eq!(layout(&s).len(), n);
        add_widget(&mut s, "clock");
        assert_eq!(layout(&s)[4], Entry { thing: Thing::Widget("clock".into(), Size::M), sec: 1, on: true });
        // What it comes with, but your widgets.
        reset_sections(&mut s);
        assert_eq!(secs(&s), "start,search|apps,@system:m,@clock:m|tray,lang,quick,clock,notifs");
        assert!(!s.extra.contains_key("bar_divider") && !own_sections(&s));
    }

    #[test]
    fn apps_split_and_come_back() {
        let mut s = st();
        // Off, nothing can be placed, and on alone changes nothing.
        place_app(&mut s, "code", 0, None);
        assert!(!s.extra.contains_key("bar_sections"));
        let was = sections(&s);
        set_split(&mut s, true);
        assert!(!s.extra.contains_key("bar_sections") && sections(&s) == was);
        // (Odd keys too: a path, commas, an equals sign.)
        let odd = "c:\\a, b|c\\100%.exe";
        place_app(&mut s, "code", 0, None);
        place_app(&mut s, odd, 0, Some(1));
        place_app(&mut s, "mail", 2, Some(99));
        assert_eq!(secs(&s), "start,!c:\\a%2C b%7Cc\\100%25.exe,search,!code|apps,@system:m|tray,lang,quick,clock,notifs,!mail");
        assert_eq!(layout(&s)[1].thing, Thing::App(odd.into()));
        // Moving on: once each, wherever it was.
        place_app(&mut s, "code", 0, Some(1));
        place_app(&mut s, "code", 0, Some(2));
        place_app(&mut s, "mail", 0, None);
        assert_eq!(secs(&s), "start,!code,!c:\\a%2C b%7Cc\\100%25.exe,!mail,search|apps,@system:m|tray,lang,quick,clock,notifs");
        // Off: one place again. On: as it was, with names given meanwhile.
        let split = secs(&s);
        set_split(&mut s, false);
        assert_eq!(secs(&s), "start,search|apps,@system:m|tray,lang,quick,clock,notifs");
        rename_section(&mut s, 1, "Mine");
        set_split(&mut s, true);
        assert_eq!(secs(&s), split.replace("|apps", "|%nMine,apps"));
        // Off, a section joined, and on: still all there.
        set_split(&mut s, false);
        join_section(&mut s, 1);
        set_split(&mut s, true);
        assert_eq!(layout(&s).iter().filter(|e| matches!(e.thing, Thing::App(_))).count(), 3);
        // Joining takes them to the neighbour; back to the others one by one.
        join_section(&mut s, 1);
        assert_eq!(sections(&s).secs.len(), 1);
        assert_eq!(layout(&s).iter().filter(|e| matches!(e.thing, Thing::App(_))).count(), 3);
        for k in ["code", odd, "mail", "none"] {
            unplace_app(&mut s, k);
        }
        assert!(!secs(&s).contains('!') && secs(&s).contains("apps"));
        // A reset too.
        place_app(&mut s, "code", 0, None);
        reset_sections(&mut s);
        assert!(!layout(&s).iter().any(|e| matches!(e.thing, Thing::App(_))));
    }

    #[test]
    fn pins_move_in_the_list() {
        let mut s = st();
        set_split(&mut s, true);
        let pins: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        // 0 S1, 1 start, 2 search, 3 S2, 4 apps, 5 a, 6 b, 7 c, 8 system, 9 S3...
        assert_eq!(rows_with(&sections(&s), 3)[4..9], [Row::Thing(2), Row::Pin(0), Row::Pin(1), Row::Pin(2), Row::Thing(3)]);
        // Among themselves, nothing; to another section, there.
        assert_eq!(move_row_with(&mut s, &pins, 5, 7), 4);
        assert!(!s.extra.contains_key("bar_sections"));
        assert_eq!(move_row_with(&mut s, &pins, 6, 2), 2);
        assert_eq!(secs(&s), "start,!b,search|apps,@system:m|tray,lang,quick,clock,notifs");
        // Now 5 apps, 6 a, 7 c. The widget dropped on a pin goes before the
        // apps, and the apps take their pins along.
        let pins: Vec<String> = ["a", "c"].map(String::from).to_vec();
        assert_eq!(move_row_with(&mut s, &pins, 8, 7), 5);
        assert_eq!(secs(&s), "start,!b,search|@system:m,apps|tray,lang,quick,clock,notifs");
        assert_eq!(move_row_with(&mut s, &pins, 6, 1), 1);
        assert_eq!(secs(&s), "apps,start,!b,search|@system:m|tray,lang,quick,clock,notifs");
        // 1 apps, 2 a, 3 c, 4 start, 5 b: dropped among the others, it's back.
        assert_eq!(move_row_with(&mut s, &pins, 5, 3), 1);
        assert_eq!(secs(&s), "apps,start,search|@system:m|tray,lang,quick,clock,notifs");
        // Last, and past the end.
        let pins: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        let n = rows_with(&sections(&s), 3).len();
        assert_eq!(move_row_with(&mut s, &pins, 2, 99), n - 1);
        assert!(secs(&s).ends_with("notifs,!a"));
    }

    #[test]
    fn breaks_move_on_the_bar() {
        let mut s = st();
        set(&mut s, "bar_sections", "start,search||apps,@system:m,@media:l|tray,clock,notifs,lang,quick");
        // (The empty one between them isn't on the bar: it stays empty.)
        assert!(move_break(&mut s, 0, 2, 1));
        assert_eq!(secs(&s), "start||search,apps,@system:m,@media:l|tray,clock,notifs,lang,quick");
        assert!(move_break(&mut s, 2, 3, 4) && move_break(&mut s, 0, 2, 3));
        assert_eq!(secs(&s), "start,search,apps||@system:m|@media:l,tray,clock,notifs,lang,quick");
        // Neither side ends up empty, and nothing odd breaks it.
        for (a, b, at) in [(0, 2, 0), (0, 2, 4), (0, 2, 3), (2, 0, 1), (3, 9, 99), (0, 0, 1)] {
            assert!(!move_break(&mut s, a, b, at), "{a} {b} {at}");
        }
    }

    #[test]
    fn the_taskbar_asks() {
        use crate::surfaces::*;
        let mut s = st();
        let pins = parse_pins("a\tApp A\nb\tB\n\tnone\nbad");
        assert_eq!(pins.len(), 2);
        assert!(command(&mut s, COMMAND_APP, app_to(1, Some(0), None), &pins));
        assert!(!s.extra.contains_key("bar_sections"));
        set_split(&mut s, true);
        assert!(command(&mut s, COMMAND_APP, app_to(1, Some(0), Some(0)), &pins));
        assert!(command(&mut s, COMMAND_APP, app_to(0, Some(2), None), &pins));
        assert_eq!(secs(&s), "!b,start,search|apps,@system:m|tray,lang,quick,clock,notifs,!a");
        assert!(command(&mut s, COMMAND_MOVE_BREAK, 1 | 2 << 8, &pins));
        assert!(command(&mut s, COMMAND_APP, app_to(0, None, None), &pins));
        assert_eq!(secs(&s), "!b,start|search,apps,@system:m|tray,lang,quick,clock,notifs");
        assert!(!command(&mut s, COMMAND_APP, app_to(7, Some(0), None), &pins) && !command(&mut s, 99, 0, &pins));
    }

    #[test]
    fn whole_sections_move() {
        let mut s = st();
        // From the places before sections, too: the apps' first, then last.
        assert!(move_section(&mut s, 1, 0));
        assert_eq!(secs(&s), "apps,@system:m|start,search|tray,lang,quick,clock,notifs");
        set_fit(&mut s, 0, Fit::Shrink);
        step_width(&mut s, 0, 0);
        rename_section(&mut s, 0, "Work");
        assert!(move_section(&mut s, 0, 9));
        assert_eq!(secs(&s), "start,search|tray,lang,quick,clock,notifs|%nWork,%w320,%shrink,apps,@system:m");
        assert!(!move_section(&mut s, 2, 2) && !move_section(&mut s, 2, 9) && !move_section(&mut s, 3, 0));
        // An empty one, between the others.
        let n = layout(&s).len();
        assert!(add_break(&mut s, n) && move_section(&mut s, 3, 1));
        assert_eq!(secs(&s), "start,search||tray,lang,quick,clock,notifs|%nWork,%w320,%shrink,apps,@system:m");
        assert!(move_section(&mut s, 0, 1));
        assert_eq!(secs(&s), "|start,search|tray,lang,quick,clock,notifs|%nWork,%w320,%shrink,apps,@system:m");
    }

    #[test]
    fn names_are_kept_as_typed() {
        let mut s = st();
        for (typed, kept) in [
            ("  My   apps ", "My apps"),
            ("a, b | c = 100% %2C", "a, b | c = 100% %2C"),
            ("\u{D9A}\u{DD2}\u{DBA}\u{DBD}\u{DD4} \u{1F3B5} \u{97F3}\u{697D}", "\u{D9A}\u{DD2}\u{DBA}\u{DBD}\u{DD4} \u{1F3B5} \u{97F3}\u{697D}"),
            ("one\nline\u{7}", "one line"),
        ] {
            rename_section(&mut s, 1, typed);
            assert_eq!(sections(&s).secs[1].name, kept);
            assert_eq!(sections(&s).secs.len(), 3);
        }
        rename_section(&mut s, 1, &"x".repeat(100));
        assert_eq!(sections(&s).secs[1].name.len(), NAME_MAX);
        // An empty one is its number again, wherever it is.
        rename_section(&mut s, 1, " ");
        assert_eq!(sections(&s).secs[1].label(1), "Section 2");
        rename_section(&mut s, 0, "First");
        move_section(&mut s, 0, 2);
        let names: Vec<String> = sections(&s).secs.iter().enumerate().map(|(k, x)| x.label(k)).collect();
        assert_eq!(names, ["Section 1", "Section 2", "First"]);
        // Joined, the one before keeps its own.
        join_section(&mut s, 2);
        assert_eq!(sections(&s).secs[1].label(1), "Section 2");
    }

    #[test]
    fn odd_sections_are_harmless() {
        let mut s = st();
        for raw in ["", "|", "||||||||||||||", "%w5,%what,nonsense,@nope:m|%wx", "apps,apps|start:off|apps:off", "|start|", "@system:q|@system:m"] {
            set(&mut s, "bar_sections", raw);
            let l = sections(&s);
            assert!((1..=MAX_SECTIONS).contains(&l.secs.len()), "{raw}");
            assert!(ITEMS.iter().all(|i| l.items.iter().filter(|e| e.thing == Thing::Item(i.0)).count() == 1), "{raw}");
            assert!(l.items.iter().all(|e| e.sec < l.secs.len()) && l.items.windows(2).all(|w| w[0].sec <= w[1].sec), "{raw}");
            assert!(l.items.iter().any(|e| e.thing == Thing::Item("apps") && e.on), "{raw}");
            // Saved and read again it's the same.
            let k = secs(&s);
            set(&mut s, "bar_sections", &k);
            assert_eq!(sections(&s), l, "{raw}");
        }
        set(&mut s, "bar_sections", "%w5,apps|%w99999,start");
        assert_eq!(sections(&s).secs.iter().map(|x| x.max).collect::<Vec<_>>(), [Some(80), Some(2000)]);
    }

    #[test]
    fn each_style_keeps_its_alignment() {
        let mut s = st();
        assert_eq!(Style::ALL.map(|x| align(&s, x)), [Align::Center, Align::Center, Align::Center, Align::End, Align::End]);
        set(&mut s, "bar_align", "left");
        set(&mut s, "bar_style", "islands");
        set_align(&mut s, Align::Spread);
        assert_eq!(Style::ALL.map(|x| align(&s, x)), [Align::Left, Align::Spread, Align::Left, Align::Left, Align::Left]);
        // Islands are apart anyway.
        set(&mut s, "bar_divider", "1");
        assert!(!divider(&s));
        set(&mut s, "bar_style", "bare");
        assert!(divider(&s));
    }

    #[test]
    fn a_section_that_shrinks_has_smaller_faces() {
        let mut s = st();
        set(&mut s, "taskbar_on", "1");
        set(&mut s, "bar_sections", "apps,@cpu:l|@clock:l,@quote:w|%shrink,@weather:l,@system:m");
        let f: Vec<String> = faces(&s).iter().map(|p| p.face()).filter(|f| !f.starts_with("sys_")).collect();
        assert_eq!(f, ["cpu@l", "clock@l", "quote@w", "weather@l", "system@m", "weather@m", "weather@s"]);
    }

    #[test]
    fn autohide_on_each_screen() {
        assert_eq!([screen_no(""), screen_no(r"\\.\DISPLAY2"), screen_no(r"\\.\DISPLAY12"), screen_no("odd")], [0, 2, 12, 0]);
        let mut s = st();
        let is = |s: &Settings| [0, 2, 3].map(|k| autohide(s, k));
        assert_eq!(is(&s), [false; 3]);
        // The same everywhere, wherever it's switched.
        toggle_autohide(&mut s, 2);
        assert_eq!(is(&s), [true; 3]);
        // One by one: as they were, until one is switched.
        s.extra.insert("bar_autohide_each".into(), "1".into());
        assert_eq!(is(&s), [true; 3]);
        toggle_autohide(&mut s, 2);
        assert_eq!(is(&s), [true, false, true]);
        toggle_autohide(&mut s, 0);
        assert_eq!(is(&s), [false, false, true]);
        // The same again, as they all were; and what each was is kept.
        s.extra.insert("bar_autohide_each".into(), "0".into());
        assert_eq!(is(&s), [true; 3]);
        s.extra.insert("bar_autohide_each".into(), "1".into());
        assert_eq!(is(&s), [false, false, true]);
        // Nonsense in the file: as they all were.
        s.extra.insert("bar_autohide_at".into(), "x,3,4:".into());
        assert_eq!(is(&s), [true; 3]);
    }

    #[test]
    fn other_screens_have_their_own() {
        let mut s = st();
        assert!(other_shows(&s, "apps") && other_shows(&s, "@system"));
        assert!(!other_shows(&s, "start") && !other_shows(&s, "notifs"));
        other_toggle(&mut s, "start");
        other_toggle(&mut s, "@system");
        assert!(other_shows(&s, "start") && !other_shows(&s, "@system") && !other_shows(&s, "search"));
        other_toggle(&mut s, "start");
        assert!(!other_shows(&s, "start"));
        // Off on the main bar, on on the others: the notch draws it.
        s.extra.insert("taskbar_on".into(), "1".into());
        set_shown(&mut s, "clock", false);
        assert!(!faces(&s).iter().any(|f| f.id == "sys_clock"));
        other_toggle(&mut s, "clock");
        assert!(faces(&s).iter().any(|f| f.id == "sys_clock"));
        s.extra.insert("bar_screens".into(), "0".into());
        assert!(!faces(&s).iter().any(|f| f.id == "sys_clock"));
        // Everything shown: kept as that, not as the default again.
        for k in ["search", "tray", "lang", "quick", "notifs", "start", "@system"] {
            if !other_shows(&s, k) {
                other_toggle(&mut s, k);
            }
        }
        assert!(other_shows(&s, "start") && other_shows(&s, "tray"));
    }

    #[test]
    fn catalog_is_sound() {
        for d in CATALOG {
            assert!(d.sizes.contains(&d.default), "{}", d.id);
            assert!(GROUPS.contains(&d.group), "{}", d.id);
            assert_eq!(CATALOG.iter().filter(|x| x.id == d.id).count(), 1, "{}", d.id);
        }
    }
}
