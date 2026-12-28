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
    clean_name(&s.replace("%2C", ",").replace("%7C", "|").replace("%25", "%"))
}

/// One thing on the bar: an item (Start, Apps, the clock...) or a widget.
#[derive(Clone, Debug, PartialEq)]
pub enum Thing {
    Item(&'static str),
    Widget(String, Size),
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
        }
    }
    /// In the settings: as before sections (with its place).
    fn save_old(&self) -> String {
        let z = Zone::ALL[self.sec.min(2)].key();
        match &self.thing {
            Thing::Item(k) => format!("{k}:{z}{}", if self.on { "" } else { ":off" }),
            Thing::Widget(id, size) => format!("@{id}:{}:{z}", size.key()),
        }
    }
    fn save(&self) -> String {
        match &self.thing {
            Thing::Item(k) => format!("{k}{}", if self.on { "" } else { ":off" }),
            Thing::Widget(id, size) => format!("@{id}:{}", size.key()),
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
        Some(raw) => read_sections(raw),
        None => from_places(places(st), shape(st).split()),
    }
}

/// Everything on the bar, in order.
pub fn layout(st: &Settings) -> Vec<Entry> {
    sections(st).items
}

fn save_sections(st: &mut Settings, l: &Layout) {
    let part = |k: usize, s: &Section| -> String {
        let name = (!s.name.is_empty()).then(|| format!("%n{}", name_out(&s.name)));
        let own = name.into_iter().chain(s.max.map(|w| format!("%w{w}"))).chain((s.fit == Fit::Shrink).then(|| "%shrink".to_string()));
        own.chain(l.items.iter().filter(|e| e.sec == k).map(Entry::save)).collect::<Vec<_>>().join(",")
    };
    let v: Vec<String> = l.secs.iter().enumerate().map(|(k, s)| part(k, s)).collect();
    st.extra.insert("bar_sections".into(), v.join("|"));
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

/// A row of the list in Settings: a section's start, or a thing (its place in `layout`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Section(usize),
    Thing(usize),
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
    /// Along the top edge (else the bottom).
    pub top: bool,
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
        return Shape { style, height: 48.0, radius: 16.0, gap: 0.0, opacity: 1.0, top: false };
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
    Shape { style, height, radius, gap, opacity, top: opt("bar_edge") == "top" }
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
        SYS.iter().find(|s| s.1 == self.id).map_or(self.size.width(), |s| s.2)
    }
}

/// The widgets on the taskbar, in the layout's order (each once).
pub fn placed(st: &Settings) -> Vec<Placed> {
    layout(st)
        .into_iter()
        .filter_map(|e| match e.thing {
            Thing::Widget(id, size) => Some(Placed { id, size }),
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
    // In a section that shrinks, the smaller ones too.
    let l = sections(st);
    for e in l.items.iter().filter(|e| l.secs[e.sec].fit == Fit::Shrink) {
        if let Thing::Widget(id, size) = &e.thing {
            v.extend(smaller(id, *size).into_iter().map(|size| Placed { id: id.clone(), size }));
        }
    }
    // The right end's language, Wi-Fi / sound / battery and clock.
    for (item, id, _) in SYS {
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
