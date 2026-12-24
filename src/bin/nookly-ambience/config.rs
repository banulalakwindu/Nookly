//! Ambience's settings, kept with the notch's in settings.txt (the notch's
//! Settings > Ambience writes them; we read them again when it says they
//! changed). Keys:
//!
//!   amb_snow amb_rain amb_petals amb_leaves amb_sand   "1" falls (snow by
//!                                    default)
//!   amb_amount   light | normal | heavy
//!   amb_wind     still | left | right | storm
//!   amb_around   "1" only over the desktop (default), "0" over everything
//!   amb_settle   "1" things settle and build up on edges (default)
//!   amb_pointer  "1" the pointer stirs things (default)
//!   amb_fps      30 (default) | 60
//!   amb_fullscreen "1" rests while a full-screen app or game runs (default)
//!   amb_battery  "1" rests on battery power

use crate::world::{Counts, Options, Wind};
use nookly_core::store::Settings;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Config {
    pub counts: Counts,
    pub wind: Wind,
    pub around: bool,
    pub settle: bool,
    pub pointer: bool,
    pub fps: f64,
    pub pause_fullscreen: bool,
    pub pause_battery: bool,
}

impl Config {
    pub fn load() -> Config {
        Config::from(&Settings::load())
    }

    pub fn from(st: &Settings) -> Config {
        let get = |k: &str| st.extra.get(k).map(String::as_str);
        let on = |k: &str, default: bool| get(k).map_or(default, |v| v == "1");
        let amount = match get("amb_amount") {
            Some("light") => 0.5,
            Some("heavy") => 2.0,
            _ => 1.0,
        };
        let n = |k: &str, default: bool, normal: f32| if on(k, default) { (normal * amount) as usize } else { 0 };
        let counts = Counts {
            snow: n("amb_snow", true, 400.0),
            rain: n("amb_rain", false, 450.0),
            petals: n("amb_petals", false, 110.0),
            leaves: n("amb_leaves", false, 45.0),
            sand: n("amb_sand", false, 700.0),
        };
        let wind = match get("amb_wind") {
            Some("left") => Wind::Breeze(-1.0),
            Some("right") => Wind::Breeze(1.0),
            Some("storm") => Wind::Storm,
            _ => Wind::Still,
        };
        Config {
            counts,
            wind,
            around: on("amb_around", true),
            settle: on("amb_settle", true),
            pointer: on("amb_pointer", true),
            fps: if get("amb_fps") == Some("60") { 60.0 } else { 30.0 },
            pause_fullscreen: on("amb_fullscreen", true),
            pause_battery: on("amb_battery", false),
        }
    }

    pub fn options(&self) -> Options {
        Options {
            around: self.around,
            build_up: self.settle,
            wind: self.wind,
            pointer: self.pointer,
        }
    }
}
