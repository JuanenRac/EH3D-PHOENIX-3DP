// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/bambu_report.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The state of a Bambu Lab printer as the local report of its MQTT link tells it, read only. A printer in LAN mode publishes JSON messages on `device/<serial>/report`: the first one
//! (the answer to `pushall`) carries everything and the following ones carry only what changed, so the state is built by applying the messages one after the other.
//!
//! The shape of the `print` object of those messages is taken from the public description of the local protocol (the field names and what each means), not from the code of any
//! other program: `gcode_state`, `nozzle_temper`, `nozzle_target_temper`, `bed_temper`, `bed_target_temper`, `chamber_temper`, `mc_percent`, `mc_remaining_time` (minutes),
//! `layer_num`, `total_layer_num`, `subtask_name`, `spd_lvl`, the fan steps (`cooling_fan_speed`, `big_fan1_speed`, `big_fan2_speed`, `heatbreak_fan_speed`, 0 to 15, never a
//! percentage), `fan_gear` (the PWM of the fans packed in one number, a byte each), `wifi_signal` (like `-45dBm`), `lights_report`, `print_error`, `stg_cur`, `nozzle_type`,
//! `hms` (pairs `attr` and `code`), the `ams` object (units, trays and `tray_now`) and `vt_tray` (the spool outside the AMS). The answer `info.get_version` gives the modules of the
//! printer and their firmware; its serial numbers are never kept. Several numbers come as text and are accepted both ways.
//!
//! The reader is held to hard limits (the size of a message, the number of values, the depth, the length of a text, the units, trays and errors it keeps), never panics, gives every
//! failure a stable code, ignores the fields it does not know (and counts them) and drops a value that is out of range or of the wrong kind (and says which one) instead of
//! cutting it down. A message that cannot be read changes nothing. The tests use messages written by hand; their shape (keys and kinds) was compared with reports of one real printer.

use crate::bambu::map_gcode_state;
use crate::types::{Family, JobInfo, JobState, PrinterState, Temperature};
use p3dp_core::json::{self, Value};
use p3dp_core::machine::Zone;

/// The most modules of the answer about the versions that are accepted.
const MAX_MODULES: usize = 24;

/// The hard limits of the reader of one message. Each default is conservative: a report of a printer with four AMS units is a few kilobytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportLimits {
    /// The largest message, in bytes.
    pub max_message_bytes: usize,
    /// The most JSON values (numbers, texts, arrays, objects) in a message.
    pub max_values: usize,
    /// The deepest nesting.
    pub max_depth: usize,
    /// The longest text that is kept, in bytes.
    pub max_text_bytes: usize,
    /// The most AMS units that are kept.
    pub max_ams_units: usize,
    /// The most trays of one unit.
    pub max_trays: usize,
    /// The most errors of the HMS list that are accepted in one message.
    pub max_hms: usize,
    /// The most lights that are accepted in one message.
    pub max_lights: usize,
}

impl Default for ReportLimits {
    fn default() -> ReportLimits {
        ReportLimits {
            max_message_bytes: 256 << 10,
            max_values: 4096,
            max_depth: 12,
            max_text_bytes: 128,
            max_ams_units: 8,
            max_trays: 4,
            max_hms: 32,
            max_lights: 8,
        }
    }
}

/// Why a message was not read. The codes are stable: they are shown, logged and tested, and never translated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportError {
    /// The message is longer than the limit.
    TooLarge { bytes: usize, max: usize },
    /// The message is not valid UTF-8 text.
    NotText,
    /// The message is not JSON.
    NotJson(String),
    /// The message is JSON but not an object.
    NotAnObject,
    /// The message nests deeper than the limit.
    TooDeep { max: usize },
    /// The message has more values than the limit.
    TooManyValues { max: usize },
    /// The `print` member is there and is not an object.
    BadPrint,
    /// A capture holds more messages than the limit.
    TooManyMessages { max: usize },
    /// A capture holds no message.
    EmptyCapture,
}

impl ReportError {
    /// The stable code of the failure.
    pub fn code(&self) -> &'static str {
        match self {
            ReportError::TooLarge { .. } => "bambu-report-too-large",
            ReportError::NotText => "bambu-report-not-text",
            ReportError::NotJson(_) => "bambu-report-not-json",
            ReportError::NotAnObject => "bambu-report-not-object",
            ReportError::TooDeep { .. } => "bambu-report-too-deep",
            ReportError::TooManyValues { .. } => "bambu-report-too-many-values",
            ReportError::BadPrint => "bambu-report-bad-print",
            ReportError::TooManyMessages { .. } => "bambu-capture-too-many-messages",
            ReportError::EmptyCapture => "bambu-capture-empty",
        }
    }
}

impl std::fmt::Display for ReportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let code = self.code();
        match self {
            ReportError::TooLarge { bytes, max } => {
                write!(f, "{code}: the message is {bytes} bytes, more than {max}")
            }
            ReportError::NotText => write!(f, "{code}: the message is not text"),
            ReportError::NotJson(why) => write!(f, "{code}: {why}"),
            ReportError::NotAnObject => write!(f, "{code}: the message is not a JSON object"),
            ReportError::TooDeep { max } => {
                write!(f, "{code}: the message nests deeper than {max} levels")
            }
            ReportError::TooManyValues { max } => {
                write!(f, "{code}: the message has more than {max} values")
            }
            ReportError::BadPrint => write!(f, "{code}: the print member is not an object"),
            ReportError::TooManyMessages { max } => {
                write!(f, "{code}: the capture has more than {max} messages")
            }
            ReportError::EmptyCapture => write!(f, "{code}: the capture has no message"),
        }
    }
}

impl std::error::Error for ReportError {}

/// What kind of message was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    /// A report with a `print` object: the state was updated with it.
    Status,
    /// The answer about the versions: the list of modules was updated.
    Versions,
    /// Another message of the printer (a reply, the system): nothing was updated.
    Other,
}

/// What applying one message did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyOutcome {
    pub kind: MessageKind,
    /// The fields that were read into the state.
    pub applied: usize,
    /// The fields that are not part of the model (they are ignored, never an error).
    pub ignored: usize,
    /// The names of the fields that were dropped for being out of range or of the wrong kind (the first 16).
    pub rejected: Vec<String>,
    /// How many fields were dropped.
    pub rejected_count: usize,
}

impl ApplyOutcome {
    fn new(kind: MessageKind) -> ApplyOutcome {
        ApplyOutcome {
            kind,
            applied: 0,
            ignored: 0,
            rejected: Vec::new(),
            rejected_count: 0,
        }
    }

    fn reject(&mut self, name: &str) {
        self.rejected_count += 1;
        if self.rejected.len() < 16 {
            self.rejected.push(clean(name, 48));
        }
    }
}

/// The temperatures of one heater, each one known only after the printer said it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Heater {
    pub actual: Option<f64>,
    pub target: Option<f64>,
}

/// What a light of the printer is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightMode {
    On,
    Off,
    Flashing,
    /// A mode this program does not know.
    Other,
}

impl LightMode {
    /// The key of the mode (the program translates the key).
    pub fn key(self) -> &'static str {
        match self {
            LightMode::On => "on",
            LightMode::Off => "off",
            LightMode::Flashing => "flashing",
            LightMode::Other => "other",
        }
    }
}

/// A light of the printer (`chamber_light`, `work_light`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Light {
    pub node: String,
    pub mode: LightMode,
}

/// The tray of the AMS that is feeding the nozzle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTray {
    /// None is loaded.
    None,
    /// The spool outside the AMS.
    External,
    /// A tray of a unit.
    Slot { unit: u8, slot: u8 },
}

/// One tray of an AMS unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tray {
    pub id: u8,
    /// The material the tray says (`PLA`, `PETG`...), if it says one.
    pub material: Option<String>,
    /// The colour as `RRGGBB` or `RRGGBBAA`, upper case.
    pub color: Option<String>,
    /// What is left of the spool, 0 to 100; `None` when the printer does not know (it says -1).
    pub remain_pct: Option<u8>,
    pub brand: Option<String>,
}

impl Tray {
    /// A tray that says nothing about a spool is empty.
    pub fn is_empty(&self) -> bool {
        self.material.is_none() && self.remain_pct.is_none() && self.color.is_none()
    }
}

/// One AMS unit.
#[derive(Debug, Clone, PartialEq)]
pub struct AmsUnit {
    pub id: u8,
    /// The humidity level the unit shows, 1 (wet) to 5 (dry).
    pub humidity_level: Option<u8>,
    /// The humidity in percent, when the unit says it.
    pub humidity_pct: Option<f64>,
    pub temp_c: Option<f64>,
    pub trays: Vec<Tray>,
}

/// How serious an error of the HMS list is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HmsSeverity {
    Fatal,
    Serious,
    Common,
    Info,
    Unknown,
}

impl HmsSeverity {
    pub fn key(self) -> &'static str {
        match self {
            HmsSeverity::Fatal => "fatal",
            HmsSeverity::Serious => "serious",
            HmsSeverity::Common => "common",
            HmsSeverity::Info => "info",
            HmsSeverity::Unknown => "unknown",
        }
    }
}

/// An entry of the list of errors of the printer (HMS): the two numbers it publishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hms {
    pub attr: u32,
    pub code: u32,
}

impl Hms {
    /// The code as the printer shows it, `HMS_AAAA_BBBB_CCCC_DDDD`, upper case.
    pub fn code_text(&self) -> String {
        format!(
            "HMS_{:04X}_{:04X}_{:04X}_{:04X}",
            self.attr >> 16,
            self.attr & 0xFFFF,
            self.code >> 16,
            self.code & 0xFFFF
        )
    }

    /// The severity, from the high half of the code (1 fatal, 2 serious, 3 common, 4 information).
    pub fn severity(&self) -> HmsSeverity {
        match self.code >> 16 {
            1 => HmsSeverity::Fatal,
            2 => HmsSeverity::Serious,
            3 => HmsSeverity::Common,
            4 => HmsSeverity::Info,
            _ => HmsSeverity::Unknown,
        }
    }
}

/// The PWM of the fans as `fan_gear` packs them, 0 to 255 each: the part fan in the low byte, then the auxiliary and the chamber fan. Only the low byte was seen to move on a
/// real printer; the order of the other two is the one of the public description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FanPwm {
    pub part: u8,
    pub aux: u8,
    pub chamber: u8,
}

impl FanPwm {
    fn unpack(packed: u32) -> FanPwm {
        let [part, aux, chamber, _] = packed.to_le_bytes();
        FanPwm { part, aux, chamber }
    }
}

/// One module of the printer as the answer about the versions names it. Its serial number is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    /// The name of the module, or its hardware code when the message gives no name.
    pub name: String,
    pub hw_ver: Option<String>,
    pub sw_ver: Option<String>,
}

/// The state of one Bambu printer, built from the messages of its report. A field that no message has said is `None` (or empty), so a screen can tell «unknown» from «zero».
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BambuState {
    /// What the printer said in `gcode_state`, as it said it (upper case).
    pub raw_state: Option<String>,
    /// That state in the normalized list of the program.
    pub state: Option<JobState>,
    pub nozzle: Heater,
    pub bed: Heater,
    pub chamber: Heater,
    /// The diameter of the nozzle in millimetres.
    pub nozzle_diameter_mm: Option<f64>,
    /// The name of the job that is under way or was the last.
    pub file: Option<String>,
    pub progress_pct: Option<f64>,
    pub layer: Option<u32>,
    pub total_layers: Option<u32>,
    pub remaining_s: Option<u64>,
    /// 1 silent, 2 standard, 3 sport, 4 ludicrous.
    pub speed_level: Option<u8>,
    pub part_fan_pct: Option<u8>,
    pub aux_fan_pct: Option<u8>,
    pub chamber_fan_pct: Option<u8>,
    /// The fan of the heat sink of the nozzle.
    pub heatbreak_fan_pct: Option<u8>,
    /// The PWM of the fans, when `fan_gear` was said.
    pub fan_pwm: Option<FanPwm>,
    /// The number of the stage of the work (`stg_cur`); the program gives it no name.
    pub stage_code: Option<i32>,
    /// The kind of nozzle as the printer says it (`hardened_steel`...).
    pub nozzle_type: Option<String>,
    /// The spool outside the AMS (`vt_tray`).
    pub external_spool: Option<Tray>,
    /// The modules and their firmware, from the answer about the versions.
    pub modules: Vec<Module>,
    /// The strength of the wifi in dBm (negative).
    pub wifi_dbm: Option<i32>,
    pub lights: Vec<Light>,
    pub ams: Vec<AmsUnit>,
    pub active_tray: Option<ActiveTray>,
    /// The code of the error of the print; 0 is none.
    pub print_error: Option<u32>,
    pub hms: Vec<Hms>,
    /// How many reports were applied.
    pub reports: u64,
}

/// The lowest and the highest temperature a heater may report, in degrees; a figure outside is a damaged message, not a reading.
const TEMP_MIN: f64 = -50.0;
const TEMP_MAX: f64 = 700.0;
/// The longest remaining time, in minutes (a year).
const REMAINING_MAX_MIN: f64 = 525_600.0;
/// The most layers a print may say.
const LAYERS_MAX: f64 = 1_000_000.0;

/// The text without control characters, cut to `max` bytes at a character boundary.
fn clean(s: &str, max: usize) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_control() {
            continue;
        }
        if out.len() + c.len_utf8() > max {
            break;
        }
        out.push(c);
    }
    out
}

/// A number that comes as a number or as text (`"22.3"`, `"-45dBm"`); never one that is not finite.
fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Num(n) if n.is_finite() => Some(*n),
        Value::Str(s) => {
            let t = s.trim();
            let t = t.strip_suffix("dBm").unwrap_or(t).trim();
            t.parse::<f64>().ok().filter(|n| n.is_finite())
        }
        _ => None,
    }
}

fn ranged(v: &Value, lo: f64, hi: f64) -> Option<f64> {
    num(v).filter(|n| (lo..=hi).contains(n))
}

/// A whole number in a range.
fn whole(v: &Value, lo: f64, hi: f64) -> Option<u64> {
    ranged(v, lo.max(0.0), hi)
        .filter(|n| n.fract() == 0.0)
        .map(|n| n as u64)
}

/// A text that is not longer than the limit, without control characters.
fn text(v: &Value, max: usize) -> Option<String> {
    let s = v.as_str()?;
    if s.len() > max {
        return None;
    }
    Some(clean(s, max))
}

fn set_ranged(slot: &mut Option<f64>, v: &Value, lo: f64, hi: f64) -> bool {
    match ranged(v, lo, hi) {
        Some(n) => {
            *slot = Some(n);
            true
        }
        None => false,
    }
}

/// A fan step of the printer (0 to 15) as a percentage.
fn fan_pct(v: &Value) -> Option<u8> {
    let step = ranged(v, 0.0, 15.0)?.round();
    Some(((step * 100.0) / 15.0).round() as u8)
}

/// A colour as 6 or 8 hexadecimal digits, upper case.
fn colour(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    if (s.len() == 6 || s.len() == 8) && s.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(s.to_ascii_uppercase())
    } else {
        None
    }
}

fn measure(
    v: &Value,
    depth: usize,
    values: &mut usize,
    limits: &ReportLimits,
) -> Result<(), ReportError> {
    *values += 1;
    if *values > limits.max_values {
        return Err(ReportError::TooManyValues {
            max: limits.max_values,
        });
    }
    if depth > limits.max_depth {
        return Err(ReportError::TooDeep {
            max: limits.max_depth,
        });
    }
    match v {
        Value::Arr(items) => {
            for item in items {
                measure(item, depth + 1, values, limits)?;
            }
        }
        Value::Obj(members) => {
            for (_, item) in members {
                measure(item, depth + 1, values, limits)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Reads a message into a JSON value, held to the limits. Nothing is kept of a message that fails.
pub fn read_message(bytes: &[u8], limits: &ReportLimits) -> Result<Value, ReportError> {
    if bytes.len() > limits.max_message_bytes {
        return Err(ReportError::TooLarge {
            bytes: bytes.len(),
            max: limits.max_message_bytes,
        });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| ReportError::NotText)?;
    let value = json::parse(text).map_err(|e| ReportError::NotJson(e.to_string()))?;
    if !matches!(value, Value::Obj(_)) {
        return Err(ReportError::NotAnObject);
    }
    let mut values = 0;
    measure(&value, 0, &mut values, limits)?;
    Ok(value)
}

impl BambuState {
    /// A state that knows nothing yet.
    pub fn new() -> BambuState {
        BambuState::default()
    }

    /// Reads one message (the bytes of an MQTT payload) and applies it. A message that cannot be read is an error and changes nothing; the fields of a readable message that
    /// are out of range are dropped one by one and named in the outcome.
    pub fn apply_bytes(
        &mut self,
        bytes: &[u8],
        limits: &ReportLimits,
    ) -> Result<ApplyOutcome, ReportError> {
        let value = read_message(bytes, limits)?;
        self.apply_value(&value, limits)
    }

    /// The same for a message that is text already.
    pub fn apply_text(
        &mut self,
        text: &str,
        limits: &ReportLimits,
    ) -> Result<ApplyOutcome, ReportError> {
        self.apply_bytes(text.as_bytes(), limits)
    }

    /// Applies a message that was read and measured by `read_message`.
    pub fn apply_value(
        &mut self,
        message: &Value,
        limits: &ReportLimits,
    ) -> Result<ApplyOutcome, ReportError> {
        let Value::Obj(_) = message else {
            return Err(ReportError::NotAnObject);
        };
        let Some(print) = message.get("print") else {
            return Ok(self.apply_info(message));
        };
        let Value::Obj(members) = print else {
            return Err(ReportError::BadPrint);
        };
        let mut out = ApplyOutcome::new(MessageKind::Status);
        for (key, val) in members {
            match self.apply_field(key, val, limits) {
                Field::Applied => out.applied += 1,
                Field::Ignored => out.ignored += 1,
                Field::Rejected => out.reject(key),
            }
        }
        self.reports += 1;
        Ok(out)
    }

    /// The answer to `info.get_version`. Any other message, or an answer with no module, changes nothing.
    fn apply_info(&mut self, message: &Value) -> ApplyOutcome {
        let other = ApplyOutcome::new(MessageKind::Other);
        let Some(info) = message.get("info") else {
            return other;
        };
        if info.get("command").and_then(Value::as_str) != Some("get_version") {
            return other;
        }
        let Some(items) = info.get("module").and_then(Value::as_array) else {
            return other;
        };
        if items.is_empty() {
            return other;
        }
        let mut out = ApplyOutcome::new(MessageKind::Versions);
        if items.len() > MAX_MODULES {
            out.reject("info.module");
            return out;
        }
        let mut modules = Vec::new();
        for item in items {
            let get = |key: &str| {
                item.get(key)
                    .and_then(|v| text(v, 32))
                    .filter(|s| !s.is_empty())
            };
            let hw_ver = get("hw_ver");
            match get("name").or_else(|| hw_ver.clone()) {
                Some(name) => {
                    modules.push(Module {
                        name,
                        hw_ver,
                        sw_ver: get("sw_ver"),
                    });
                    out.applied += 1;
                }
                None => out.reject("info.module"),
            }
        }
        self.modules = modules;
        out
    }

    fn apply_field(&mut self, key: &str, v: &Value, limits: &ReportLimits) -> Field {
        let ok = match key {
            "gcode_state" => match text(v, 32) {
                Some(raw) if !raw.is_empty() => {
                    let raw = raw.to_ascii_uppercase();
                    self.state = Some(map_gcode_state(&raw));
                    self.raw_state = Some(raw);
                    true
                }
                _ => false,
            },
            "nozzle_temper" => set_ranged(&mut self.nozzle.actual, v, TEMP_MIN, TEMP_MAX),
            "nozzle_target_temper" => set_ranged(&mut self.nozzle.target, v, 0.0, TEMP_MAX),
            "bed_temper" => set_ranged(&mut self.bed.actual, v, TEMP_MIN, TEMP_MAX),
            "bed_target_temper" => set_ranged(&mut self.bed.target, v, 0.0, TEMP_MAX),
            "chamber_temper" => set_ranged(&mut self.chamber.actual, v, TEMP_MIN, TEMP_MAX),
            "nozzle_diameter" => set_ranged(&mut self.nozzle_diameter_mm, v, 0.1, 2.0),
            "subtask_name" => match text(v, limits.max_text_bytes) {
                Some(name) => {
                    self.file = if name.is_empty() { None } else { Some(name) };
                    true
                }
                None => false,
            },
            "mc_percent" => set_ranged(&mut self.progress_pct, v, 0.0, 100.0),
            "layer_num" => match whole(v, 0.0, LAYERS_MAX) {
                Some(n) => {
                    self.layer = Some(n as u32);
                    true
                }
                None => false,
            },
            "total_layer_num" => match whole(v, 0.0, LAYERS_MAX) {
                Some(n) => {
                    self.total_layers = Some(n as u32);
                    true
                }
                None => false,
            },
            "mc_remaining_time" => match ranged(v, 0.0, REMAINING_MAX_MIN) {
                Some(minutes) => {
                    self.remaining_s = Some((minutes * 60.0).round() as u64);
                    true
                }
                None => false,
            },
            "spd_lvl" => match whole(v, 1.0, 4.0) {
                Some(n) => {
                    self.speed_level = Some(n as u8);
                    true
                }
                None => false,
            },
            "cooling_fan_speed" => set_fan(&mut self.part_fan_pct, v),
            "big_fan1_speed" => set_fan(&mut self.aux_fan_pct, v),
            "big_fan2_speed" => set_fan(&mut self.chamber_fan_pct, v),
            "heatbreak_fan_speed" => set_fan(&mut self.heatbreak_fan_pct, v),
            "fan_gear" => match whole(v, 0.0, f64::from(0x00FF_FFFF_u32)) {
                Some(n) => {
                    self.fan_pwm = Some(FanPwm::unpack(n as u32));
                    true
                }
                None => false,
            },
            "stg_cur" => match ranged(v, -1.0, 1000.0).filter(|n| n.fract() == 0.0) {
                Some(n) => {
                    self.stage_code = Some(n as i32);
                    true
                }
                None => false,
            },
            "nozzle_type" => match text(v, 32) {
                Some(kind) => {
                    self.nozzle_type = if kind.is_empty() { None } else { Some(kind) };
                    true
                }
                None => false,
            },
            "vt_tray" => self.set_external(v),
            "wifi_signal" => match ranged(v, -127.0, 0.0) {
                Some(n) => {
                    self.wifi_dbm = Some(n.round() as i32);
                    true
                }
                None => false,
            },
            "print_error" => match whole(v, 0.0, f64::from(u32::MAX)) {
                Some(n) => {
                    self.print_error = Some(n as u32);
                    true
                }
                None => false,
            },
            "lights_report" => self.set_lights(v, limits),
            "hms" => self.set_hms(v, limits),
            "ams" => self.set_ams(v, limits),
            _ => return Field::Ignored,
        };
        if ok {
            Field::Applied
        } else {
            Field::Rejected
        }
    }

    fn set_lights(&mut self, v: &Value, limits: &ReportLimits) -> bool {
        let Some(items) = v.as_array() else {
            return false;
        };
        if items.len() > limits.max_lights {
            return false;
        }
        let mut lights = Vec::new();
        for item in items {
            let node = item.get("node").and_then(|n| text(n, 32));
            let mode = item.get("mode").and_then(|m| text(m, 16));
            let (Some(node), Some(mode)) = (node, mode) else {
                return false;
            };
            let mode = match mode.to_ascii_lowercase().as_str() {
                "on" => LightMode::On,
                "off" => LightMode::Off,
                "flashing" => LightMode::Flashing,
                _ => LightMode::Other,
            };
            lights.push(Light { node, mode });
        }
        self.lights = lights;
        true
    }

    fn set_hms(&mut self, v: &Value, limits: &ReportLimits) -> bool {
        let Some(items) = v.as_array() else {
            return false;
        };
        if items.len() > limits.max_hms {
            return false;
        }
        let mut list = Vec::new();
        let mut whole_list = true;
        for item in items {
            let attr = item
                .get("attr")
                .and_then(|a| whole(a, 0.0, f64::from(u32::MAX)));
            let code = item
                .get("code")
                .and_then(|c| whole(c, 0.0, f64::from(u32::MAX)));
            match (attr, code) {
                (Some(attr), Some(code)) => list.push(Hms {
                    attr: attr as u32,
                    code: code as u32,
                }),
                _ => whole_list = false,
            }
        }
        // the entries that can be read are kept even when one of them cannot
        self.hms = list;
        whole_list
    }

    fn set_external(&mut self, v: &Value) -> bool {
        if !matches!(v, Value::Obj(_)) {
            return false;
        }
        let spool = self.external_spool.get_or_insert_with(|| empty_tray(254));
        fill_tray(spool, v)
    }

    fn set_ams(&mut self, v: &Value, limits: &ReportLimits) -> bool {
        if !matches!(v, Value::Obj(_)) {
            return false;
        }
        let mut ok = true;
        if let Some(units) = v.get("ams") {
            match units.as_array() {
                Some(items) => {
                    for item in items {
                        if !self.set_unit(item, limits) {
                            ok = false;
                        }
                    }
                }
                None => ok = false,
            }
        }
        if let Some(now) = v.get("tray_now") {
            match whole(now, 0.0, 255.0) {
                Some(255) => self.active_tray = Some(ActiveTray::None),
                Some(254) => self.active_tray = Some(ActiveTray::External),
                Some(n) if n < 16 => {
                    self.active_tray = Some(ActiveTray::Slot {
                        unit: (n / 4) as u8,
                        slot: (n % 4) as u8,
                    });
                }
                _ => ok = false,
            }
        }
        ok
    }

    fn set_unit(&mut self, item: &Value, limits: &ReportLimits) -> bool {
        let Some(id) = item.get("id").and_then(|i| whole(i, 0.0, 255.0)) else {
            return false;
        };
        let id = id as u8;
        let at = match self.ams.iter().position(|u| u.id == id) {
            Some(at) => at,
            None => {
                if self.ams.len() >= limits.max_ams_units {
                    return false;
                }
                self.ams.push(AmsUnit {
                    id,
                    humidity_level: None,
                    humidity_pct: None,
                    temp_c: None,
                    trays: Vec::new(),
                });
                self.ams.len() - 1
            }
        };
        let mut ok = true;
        if let Some(h) = item.get("humidity") {
            match whole(h, 1.0, 5.0) {
                Some(n) => self.ams[at].humidity_level = Some(n as u8),
                None => ok = false,
            }
        }
        if let Some(h) = item.get("humidity_raw") {
            if !set_ranged(&mut self.ams[at].humidity_pct, h, 0.0, 100.0) {
                ok = false;
            }
        }
        if let Some(t) = item.get("temp") {
            if !set_ranged(&mut self.ams[at].temp_c, t, TEMP_MIN, TEMP_MAX) {
                ok = false;
            }
        }
        if let Some(trays) = item.get("tray") {
            match trays.as_array() {
                Some(list) => {
                    for tray in list {
                        if !set_tray(&mut self.ams[at], tray, limits) {
                            ok = false;
                        }
                    }
                }
                None => ok = false,
            }
        }
        ok
    }

    /// The state in the normalized form that every driver gives: what the printer is doing, its temperatures, the job and the alerts (the error of the print and the entries of the
    /// HMS list, by code).
    pub fn to_printer_state(&self) -> PrinterState {
        let state = self.state.unwrap_or(JobState::Offline);
        let mut temperatures = Vec::new();
        for (zone, heater) in [
            (Zone::Nozzle, &self.nozzle),
            (Zone::Bed, &self.bed),
            (Zone::Chamber, &self.chamber),
        ] {
            if let Some(actual) = heater.actual {
                temperatures.push(Temperature {
                    zone,
                    actual,
                    target: heater.target.unwrap_or(0.0).max(0.0),
                });
            }
        }
        let job = if state.is_active() || self.file.is_some() {
            Some(JobInfo {
                file: self.file.clone().unwrap_or_default(),
                progress_pct: self.progress_pct.unwrap_or(0.0),
                elapsed_s: None,
                remaining_s: self.remaining_s,
            })
        } else {
            None
        };
        let mut alerts = Vec::new();
        if let Some(code) = self.print_error.filter(|c| *c > 0) {
            alerts.push(format!("print_error {code:08X}"));
        }
        for h in &self.hms {
            alerts.push(h.code_text());
        }
        PrinterState {
            family: Family::Bambu,
            state,
            raw_state: self.raw_state.clone().unwrap_or_default(),
            temperatures,
            job,
            alerts,
        }
    }
}

/// What happened to one field of a message.
enum Field {
    Applied,
    Ignored,
    Rejected,
}

fn set_fan(slot: &mut Option<u8>, v: &Value) -> bool {
    match fan_pct(v) {
        Some(p) => {
            *slot = Some(p);
            true
        }
        None => false,
    }
}

fn set_tray(unit: &mut AmsUnit, tray: &Value, limits: &ReportLimits) -> bool {
    let max_id = (limits.max_trays.max(1) - 1) as f64;
    let Some(id) = tray.get("id").and_then(|i| whole(i, 0.0, max_id)) else {
        return false;
    };
    let id = id as u8;
    let at = match unit.trays.iter().position(|t| t.id == id) {
        Some(at) => at,
        None => {
            unit.trays.push(empty_tray(id));
            unit.trays.len() - 1
        }
    };
    fill_tray(&mut unit.trays[at], tray)
}

fn empty_tray(id: u8) -> Tray {
    Tray {
        id,
        material: None,
        color: None,
        remain_pct: None,
        brand: None,
    }
}

/// Reads what a message says of a spool into a tray; `false` when a value was dropped.
fn fill_tray(t: &mut Tray, tray: &Value) -> bool {
    let mut ok = true;
    if let Some(m) = tray.get("tray_type") {
        match text(m, 32) {
            Some(s) => t.material = if s.is_empty() { None } else { Some(s) },
            None => ok = false,
        }
    }
    if let Some(b) = tray.get("tray_sub_brands") {
        match text(b, 48) {
            Some(s) => t.brand = if s.is_empty() { None } else { Some(s) },
            None => ok = false,
        }
    }
    if let Some(c) = tray.get("tray_color") {
        match colour(c) {
            Some(s) => t.color = Some(s),
            None => ok = false,
        }
    }
    if let Some(r) = tray.get("remain") {
        match ranged(r, -1.0, 100.0).filter(|n| n.fract() == 0.0) {
            Some(n) if n < 0.0 => t.remain_pct = None,
            Some(n) => t.remain_pct = Some(n as u8),
            None => ok = false,
        }
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3dp_core::rng::Rng;

    /// A complete report as the printer sends it after `pushall`, written by hand.
    const FULL: &str = r#"{"print":{"command":"push_status","msg":0,"sequence_id":"2014",
        "gcode_state":"RUNNING","subtask_name":"cube_20mm","mc_percent":42,"mc_remaining_time":37,
        "layer_num":120,"total_layer_num":300,"nozzle_temper":219.8,"nozzle_target_temper":220,
        "bed_temper":59.9,"bed_target_temper":60,"chamber_temper":31,"nozzle_diameter":"0.4",
        "spd_lvl":2,"cooling_fan_speed":"15","big_fan1_speed":"7","big_fan2_speed":"0",
        "wifi_signal":"-52dBm","print_error":0,
        "lights_report":[{"node":"chamber_light","mode":"on"},{"node":"work_light","mode":"flashing"}],
        "hms":[{"attr":201327360,"code":196609}],
        "ams":{"ams":[{"id":"0","humidity":"4","temp":"24.5","tray":[
            {"id":"0","tray_type":"PLA","tray_color":"ff8800ff","remain":80,"tray_sub_brands":"PLA Basic"},
            {"id":"1","tray_type":"PETG","tray_color":"00FF00","remain":-1},
            {"id":"2"},{"id":"3","tray_type":"","remain":0}]}],"tray_now":"1"},
        "some_new_field":{"deep":[1,2,3]},"another":true}}"#;

    fn limits() -> ReportLimits {
        ReportLimits::default()
    }

    fn apply(state: &mut BambuState, text: &str) -> ApplyOutcome {
        state.apply_text(text, &limits()).unwrap()
    }

    #[test]
    fn a_complete_report_fills_the_whole_state() {
        let mut s = BambuState::new();
        let out = apply(&mut s, FULL);
        assert_eq!(out.kind, MessageKind::Status);
        assert_eq!(out.rejected_count, 0, "{:?}", out.rejected);
        // command, msg, sequence_id, some_new_field and another are not part of the model
        assert_eq!(out.ignored, 5);
        assert_eq!(s.state, Some(JobState::Printing));
        assert_eq!(s.raw_state.as_deref(), Some("RUNNING"));
        assert_eq!(s.file.as_deref(), Some("cube_20mm"));
        assert_eq!(s.progress_pct, Some(42.0));
        assert_eq!(s.remaining_s, Some(37 * 60));
        assert_eq!((s.layer, s.total_layers), (Some(120), Some(300)));
        assert_eq!(s.nozzle.actual, Some(219.8));
        assert_eq!(s.nozzle.target, Some(220.0));
        assert_eq!(s.bed.target, Some(60.0));
        assert_eq!(s.chamber.actual, Some(31.0));
        assert_eq!(s.nozzle_diameter_mm, Some(0.4));
        assert_eq!(s.speed_level, Some(2));
        assert_eq!(s.part_fan_pct, Some(100));
        assert_eq!(s.aux_fan_pct, Some(47));
        assert_eq!(s.chamber_fan_pct, Some(0));
        assert_eq!(s.wifi_dbm, Some(-52));
        assert_eq!(s.print_error, Some(0));
        assert_eq!(s.lights.len(), 2);
        assert_eq!(s.lights[0].mode, LightMode::On);
        assert_eq!(s.lights[1].mode, LightMode::Flashing);
        assert_eq!(s.hms.len(), 1);
        assert_eq!(s.hms[0].code_text(), "HMS_0C00_0300_0003_0001");
        assert_eq!(s.hms[0].severity(), HmsSeverity::Common);
        assert_eq!(s.reports, 1);
    }

    #[test]
    fn the_ams_units_trays_and_the_active_tray_are_read() {
        let mut s = BambuState::new();
        apply(&mut s, FULL);
        assert_eq!(s.ams.len(), 1);
        let u = &s.ams[0];
        assert_eq!(u.id, 0);
        assert_eq!(u.humidity_level, Some(4));
        assert_eq!(u.temp_c, Some(24.5));
        assert_eq!(u.trays.len(), 4);
        assert_eq!(u.trays[0].material.as_deref(), Some("PLA"));
        assert_eq!(u.trays[0].color.as_deref(), Some("FF8800FF"));
        assert_eq!(u.trays[0].remain_pct, Some(80));
        assert_eq!(u.trays[0].brand.as_deref(), Some("PLA Basic"));
        // -1 means that the printer does not know what is left
        assert_eq!(u.trays[1].remain_pct, None);
        assert_eq!(u.trays[1].material.as_deref(), Some("PETG"));
        assert!(u.trays[2].is_empty());
        // an empty text is no material
        assert_eq!(u.trays[3].material, None);
        assert_eq!(s.active_tray, Some(ActiveTray::Slot { unit: 0, slot: 1 }));
        for (raw, want) in [
            ("255", ActiveTray::None),
            ("254", ActiveTray::External),
            ("6", ActiveTray::Slot { unit: 1, slot: 2 }),
        ] {
            apply(
                &mut s,
                &format!(r#"{{"print":{{"ams":{{"tray_now":"{raw}"}}}}}}"#),
            );
            assert_eq!(s.active_tray, Some(want), "{raw}");
        }
    }

    #[test]
    fn a_partial_message_changes_only_what_it_says() {
        let mut s = BambuState::new();
        apply(&mut s, FULL);
        let before = s.clone();
        let out = apply(
            &mut s,
            r#"{"print":{"mc_percent":43,"layer_num":124,"nozzle_temper":220.1,
                "ams":{"ams":[{"id":"0","tray":[{"id":"0","remain":79}]}]}}}"#,
        );
        assert_eq!((out.applied, out.rejected_count), (4, 0));
        assert_eq!(s.progress_pct, Some(43.0));
        assert_eq!(s.layer, Some(124));
        assert_eq!(s.nozzle.actual, Some(220.1));
        assert_eq!(s.ams[0].trays[0].remain_pct, Some(79));
        // the rest is what it was
        assert_eq!(s.total_layers, before.total_layers);
        assert_eq!(s.ams[0].trays[0].material.as_deref(), Some("PLA"));
        assert_eq!(s.ams[0].humidity_level, Some(4));
        assert_eq!(s.hms, before.hms);
        assert_eq!(s.file, before.file);
        assert_eq!(s.reports, 2);
        // an empty list of errors clears the errors
        apply(&mut s, r#"{"print":{"hms":[]}}"#);
        assert!(s.hms.is_empty());
    }

    #[test]
    fn what_is_not_a_report_changes_nothing() {
        let mut s = BambuState::new();
        apply(&mut s, FULL);
        let before = s.clone();
        let out = apply(&mut s, r#"{"info":{"command":"get_version","module":[]}}"#);
        assert_eq!(out.kind, MessageKind::Other);
        assert_eq!(s, before);
        let out = apply(&mut s, "{}");
        assert_eq!(out.kind, MessageKind::Other);
        assert_eq!(s, before);
    }

    #[test]
    fn values_out_of_range_or_of_the_wrong_kind_are_dropped_and_named() {
        let mut s = BambuState::new();
        apply(&mut s, FULL);
        let before = s.clone();
        let out = apply(
            &mut s,
            r#"{"print":{"nozzle_temper":1e300,"bed_temper":-500,"mc_percent":101,
                "layer_num":-1,"total_layer_num":2.5,"mc_remaining_time":"soon",
                "spd_lvl":9,"cooling_fan_speed":16,"wifi_signal":12,"print_error":-3,
                "nozzle_diameter":0,"gcode_state":"","subtask_name":7,"hms":{"a":1},
                "lights_report":"on","ams":[1,2]}}"#,
        );
        assert_eq!(out.applied, 0);
        assert_eq!(out.rejected_count, 16, "{:?}", out.rejected);
        assert_eq!(out.rejected.len(), 16);
        assert!(out.rejected.contains(&"nozzle_temper".to_string()));
        // nothing of the state moved
        assert_eq!(s.nozzle, before.nozzle);
        assert_eq!(s.bed, before.bed);
        assert_eq!(s.progress_pct, before.progress_pct);
        assert_eq!(s.layer, before.layer);
        assert_eq!(s.state, before.state);
        assert_eq!(s.file, before.file);
        assert_eq!(s.hms, before.hms);
        assert_eq!(s.lights, before.lights);
        assert_eq!(s.ams, before.ams);
        for bad in [
            r#"{"print":{"nozzle_temper":null}}"#,
            r#"{"print":{"nozzle_temper":true}}"#,
            r#"{"print":{"nozzle_temper":[1]}}"#,
            r#"{"print":{"nozzle_temper":"NaN"}}"#,
            r#"{"print":{"nozzle_temper":"inf"}}"#,
            r#"{"print":{"nozzle_temper":{"a":1}}}"#,
        ] {
            let out = apply(&mut s, bad);
            assert_eq!(out.rejected, ["nozzle_temper"], "{bad}");
            assert_eq!(s.nozzle, before.nozzle, "{bad}");
        }
    }

    #[test]
    fn the_edges_of_every_range_are_in_and_just_past_them_are_out() {
        let mut s = BambuState::new();
        for (key, ok, bad) in [
            ("nozzle_temper", "700", "700.5"),
            ("bed_temper", "-50", "-50.5"),
            ("nozzle_target_temper", "0", "-1"),
            ("mc_percent", "100", "100.01"),
            ("layer_num", "1000000", "1000001"),
            ("mc_remaining_time", "525600", "525601"),
            ("spd_lvl", "4", "5"),
            ("cooling_fan_speed", "15", "15.6"),
            ("wifi_signal", "0", "1"),
            ("print_error", "4294967295", "4294967296"),
            ("nozzle_diameter", "2", "2.1"),
        ] {
            let good = apply(&mut s, &format!(r#"{{"print":{{"{key}":{ok}}}}}"#));
            assert_eq!(good.rejected_count, 0, "{key} {ok}");
            let out = apply(&mut s, &format!(r#"{{"print":{{"{key}":{bad}}}}}"#));
            assert_eq!(out.rejected_count, 1, "{key} {bad}");
        }
    }

    #[test]
    fn numbers_as_text_are_read_and_the_text_around_them_is_not() {
        let mut s = BambuState::new();
        apply(
            &mut s,
            r#"{"print":{"nozzle_temper":"215.5","wifi_signal":"-70dBm","layer_num":"12"}}"#,
        );
        assert_eq!(s.nozzle.actual, Some(215.5));
        assert_eq!(s.wifi_dbm, Some(-70));
        assert_eq!(s.layer, Some(12));
        let out = apply(&mut s, r#"{"print":{"nozzle_temper":"215 degrees"}}"#);
        assert_eq!(out.rejected_count, 1);
        assert_eq!(s.nozzle.actual, Some(215.5));
    }

    #[test]
    fn every_failure_has_its_stable_code_and_changes_nothing() {
        let mut s = BambuState::new();
        apply(&mut s, FULL);
        let before = s.clone();
        let lim = limits();
        let cases: [(Vec<u8>, &str); 12] = [
            (
                vec![b' '; lim.max_message_bytes + 1],
                "bambu-report-too-large",
            ),
            (vec![0xff, 0xfe, b'{'], "bambu-report-not-text"),
            (b"{\"print\":".to_vec(), "bambu-report-not-json"),
            (b"".to_vec(), "bambu-report-not-json"),
            (b"[1,2]".to_vec(), "bambu-report-not-object"),
            (b"42".to_vec(), "bambu-report-not-object"),
            (b"\"text\"".to_vec(), "bambu-report-not-object"),
            (b"null".to_vec(), "bambu-report-not-object"),
            (b"{\"print\":[1]}".to_vec(), "bambu-report-bad-print"),
            (b"{\"print\":\"x\"}".to_vec(), "bambu-report-bad-print"),
            (b"{\"a\":1e999}".to_vec(), "bambu-report-not-json"),
            (b"{\"a\":1} {\"b\":2}".to_vec(), "bambu-report-not-json"),
        ];
        for (bytes, code) in cases {
            let e = s.apply_bytes(&bytes, &lim).unwrap_err();
            assert_eq!(e.code(), code, "{e}");
            assert!(e.to_string().starts_with(code), "{e}");
            assert_eq!(s, before, "{code}");
        }
    }

    #[test]
    fn a_message_at_the_size_limit_is_read_and_one_byte_more_is_not() {
        let mut s = BambuState::new();
        let lim = ReportLimits {
            max_message_bytes: 64,
            ..limits()
        };
        let mut text = String::from(r#"{"print":{"mc_percent":5}}"#);
        while text.len() < 64 {
            text.push(' ');
        }
        assert_eq!(text.len(), 64);
        assert!(s.apply_text(&text, &lim).is_ok());
        text.push(' ');
        let e = s.apply_text(&text, &lim).unwrap_err();
        assert_eq!(e, ReportError::TooLarge { bytes: 65, max: 64 });
    }

    #[test]
    fn a_bomb_of_depth_or_of_width_is_refused_before_it_costs_anything() {
        let mut s = BambuState::new();
        let lim = limits();
        // deeper than the reader of the program allows
        let deep = format!("{{\"a\":{}1{}}}", "[".repeat(10_000), "]".repeat(10_000));
        assert_eq!(
            s.apply_text(&deep, &lim).unwrap_err().code(),
            "bambu-report-not-json"
        );
        // deeper than the limit of the report but not than the reader
        let deep = format!("{{\"a\":{}1{}}}", "[".repeat(30), "]".repeat(30));
        assert_eq!(
            s.apply_text(&deep, &lim).unwrap_err(),
            ReportError::TooDeep { max: 12 }
        );
        // at the limit of depth it is read
        let level = format!("{{\"a\":{}1{}}}", "[".repeat(10), "]".repeat(10));
        assert!(s.apply_text(&level, &lim).is_ok());
        // too many values, in an array and in an object
        let wide = format!("{{\"a\":[{}0]}}", "0,".repeat(5_000));
        assert_eq!(
            s.apply_text(&wide, &lim).unwrap_err(),
            ReportError::TooManyValues { max: 4096 }
        );
        let mut many = String::from("{");
        for i in 0..5_000 {
            many.push_str(&format!("\"k{i}\":1,"));
        }
        many.push_str("\"z\":1}");
        assert_eq!(
            s.apply_text(&many, &lim).unwrap_err().code(),
            "bambu-report-too-many-values"
        );
        assert_eq!(s, BambuState::new());
    }

    #[test]
    fn the_lists_that_are_too_long_are_dropped_whole() {
        let mut s = BambuState::new();
        let lim = limits();
        let hms: Vec<String> = (0..33)
            .map(|i| format!(r#"{{"attr":{i},"code":{i}}}"#))
            .collect();
        let out = s
            .apply_text(
                &format!(r#"{{"print":{{"hms":[{}]}}}}"#, hms.join(",")),
                &lim,
            )
            .unwrap();
        assert_eq!(out.rejected, ["hms"]);
        assert!(s.hms.is_empty());
        let units: Vec<String> = (0..9).map(|i| format!(r#"{{"id":{i}}}"#)).collect();
        let out = s
            .apply_text(
                &format!(r#"{{"print":{{"ams":{{"ams":[{}]}}}}}}"#, units.join(",")),
                &lim,
            )
            .unwrap();
        // the ninth unit does not fit, the first eight are kept
        assert_eq!(s.ams.len(), 8);
        assert_eq!(out.rejected, ["ams"]);
        let lights: Vec<String> = (0..9)
            .map(|i| format!(r#"{{"node":"l{i}","mode":"on"}}"#))
            .collect();
        let out = s
            .apply_text(
                &format!(r#"{{"print":{{"lights_report":[{}]}}}}"#, lights.join(",")),
                &lim,
            )
            .unwrap();
        assert_eq!(out.rejected, ["lights_report"]);
        assert!(s.lights.is_empty());
        // a fifth tray does not fit
        let out = s
            .apply_text(
                r#"{"print":{"ams":{"ams":[{"id":0,"tray":[{"id":4,"remain":1}]}]}}}"#,
                &lim,
            )
            .unwrap();
        assert_eq!(out.rejected, ["ams"]);
        assert!(s.ams[0].trays.is_empty());
    }

    #[test]
    fn long_texts_are_refused_and_control_characters_never_reach_the_state() {
        let mut s = BambuState::new();
        let long = "x".repeat(129);
        let out = apply(
            &mut s,
            &format!(r#"{{"print":{{"subtask_name":"{long}"}}}}"#),
        );
        assert_eq!(out.rejected, ["subtask_name"]);
        assert_eq!(s.file, None);
        let exact = "y".repeat(128);
        apply(
            &mut s,
            &format!(r#"{{"print":{{"subtask_name":"{exact}"}}}}"#),
        );
        assert_eq!(s.file.as_deref(), Some(exact.as_str()));
        // an escape sequence of a terminal in a name is taken out
        apply(
            &mut s,
            r#"{"print":{"subtask_name":"a\u001b[31mred\u0007\nb"}}"#,
        );
        assert_eq!(s.file.as_deref(), Some("a[31mredb"));
        // a text that is not a number for a number
        let key = "k".repeat(200);
        let out = apply(&mut s, &format!(r#"{{"print":{{"mc_percent":"{key}"}}}}"#));
        assert_eq!(out.rejected, ["mc_percent"]);
    }

    #[test]
    fn the_named_fields_that_were_dropped_are_counted_but_only_sixteen_are_kept() {
        let mut s = BambuState::new();
        let members: Vec<String> = (0..40).map(|_| r#""mc_percent":"x""#.to_string()).collect();
        let out = apply(&mut s, &format!(r#"{{"print":{{{}}}}}"#, members.join(",")));
        assert_eq!(out.rejected_count, 40);
        assert_eq!(out.rejected.len(), 16);
    }

    #[test]
    fn an_error_code_of_the_hms_list_is_written_the_way_the_printer_shows_it() {
        let h = Hms {
            attr: 0x0700_2000,
            code: 0x0002_0001,
        };
        assert_eq!(h.code_text(), "HMS_0700_2000_0002_0001");
        assert_eq!(h.severity(), HmsSeverity::Serious);
        for (high, want) in [
            (1u32, HmsSeverity::Fatal),
            (2, HmsSeverity::Serious),
            (3, HmsSeverity::Common),
            (4, HmsSeverity::Info),
            (0, HmsSeverity::Unknown),
            (9, HmsSeverity::Unknown),
        ] {
            let h = Hms {
                attr: 0,
                code: high << 16,
            };
            assert_eq!(h.severity(), want);
            assert!(!want.key().is_empty());
        }
        // an entry that cannot be read does not take the others with it
        let mut s = BambuState::new();
        let out = apply(
            &mut s,
            r#"{"print":{"hms":[{"attr":1,"code":2},{"attr":"x","code":2},{"attr":3}]}}"#,
        );
        assert_eq!(out.rejected, ["hms"]);
        assert_eq!(s.hms, [Hms { attr: 1, code: 2 }]);
    }

    #[test]
    fn the_state_becomes_the_normalized_one_with_the_alerts_by_code() {
        let mut s = BambuState::new();
        let none = s.to_printer_state();
        assert_eq!(none.state, JobState::Offline);
        assert!(none.temperatures.is_empty() && none.job.is_none());
        apply(&mut s, FULL);
        apply(&mut s, r#"{"print":{"print_error":50348044}}"#);
        let p = s.to_printer_state();
        assert_eq!(p.family, Family::Bambu);
        assert_eq!(p.state, JobState::Printing);
        assert_eq!(p.raw_state, "RUNNING");
        let nozzle = p.temp(Zone::Nozzle).unwrap();
        assert_eq!((nozzle.actual, nozzle.target), (219.8, 220.0));
        assert!(p.temp(Zone::Chamber).is_some());
        let job = p.job.unwrap();
        assert_eq!(job.file, "cube_20mm");
        assert_eq!(job.progress_pct, 42.0);
        assert_eq!(job.remaining_s, Some(2220));
        assert_eq!(
            p.alerts,
            ["print_error 0300400C", "HMS_0C00_0300_0003_0001"]
        );
        // the print error that is zero is no alert
        apply(&mut s, r#"{"print":{"print_error":0,"hms":[]}}"#);
        assert!(s.to_printer_state().alerts.is_empty());
    }

    #[test]
    fn the_states_of_the_printer_map_to_the_normalized_ones_and_an_unknown_one_is_kept() {
        let mut s = BambuState::new();
        for (raw, want) in [
            ("idle", JobState::Idle),
            ("PREPARE", JobState::Preparing),
            ("Running", JobState::Printing),
            ("PAUSE", JobState::Paused),
            ("FINISH", JobState::Finished),
            ("FAILED", JobState::Failed),
            ("SLICING", JobState::Busy),
        ] {
            apply(&mut s, &format!(r#"{{"print":{{"gcode_state":"{raw}"}}}}"#));
            assert_eq!(s.state, Some(want), "{raw}");
            assert_eq!(
                s.raw_state.as_deref(),
                Some(raw.to_ascii_uppercase().as_str())
            );
        }
    }

    #[test]
    fn random_damage_to_a_good_message_never_panics_and_never_leaves_a_figure_out_of_range() {
        let mut rng = Rng::new(0xB4B4_2026);
        let lim = limits();
        let base = FULL.as_bytes();
        for round in 0..3000 {
            let mut bytes = base.to_vec();
            match round % 4 {
                0 => {
                    // cut short
                    bytes.truncate(rng.below(bytes.len() as u64) as usize);
                }
                1 => {
                    // a few bytes changed
                    for _ in 0..1 + rng.below(6) {
                        let at = rng.below(bytes.len() as u64) as usize;
                        bytes[at] = (rng.next_u64() >> 32) as u8;
                    }
                }
                2 => {
                    // a piece taken out
                    let a = rng.below(bytes.len() as u64) as usize;
                    let b = (a + rng.below(40) as usize).min(bytes.len());
                    bytes.drain(a..b);
                }
                _ => {
                    // garbage with the shape of a message
                    let n = rng.below(300) as usize;
                    bytes = rng.bytes(n);
                }
            }
            let mut s = BambuState::new();
            if let Ok(out) = s.apply_bytes(&bytes, &lim) {
                assert!(out.rejected.len() <= 16);
            }
            for t in [s.nozzle.actual, s.bed.actual, s.chamber.actual]
                .into_iter()
                .flatten()
            {
                assert!((TEMP_MIN..=TEMP_MAX).contains(&t), "{t}");
            }
            if let Some(p) = s.progress_pct {
                assert!((0.0..=100.0).contains(&p), "{p}");
            }
            if let Some(p) = s.part_fan_pct {
                assert!(p <= 100);
            }
            assert!(s.ams.len() <= lim.max_ams_units);
            assert!(s.hms.len() <= lim.max_hms);
            let _ = s.to_printer_state();
        }
    }

    #[test]
    fn a_stream_of_random_messages_keeps_the_limits_of_the_state() {
        let mut rng = Rng::new(7);
        let lim = limits();
        let keys = [
            "nozzle_temper",
            "bed_temper",
            "mc_percent",
            "layer_num",
            "spd_lvl",
            "cooling_fan_speed",
            "wifi_signal",
            "mc_remaining_time",
        ];
        let mut s = BambuState::new();
        for _ in 0..2000 {
            let key = keys[rng.below(keys.len() as u64) as usize];
            let value = rng.range(-2000.0, 2000.0);
            let msg = format!(r#"{{"print":{{"{key}":{value}}}}}"#);
            s.apply_text(&msg, &lim).unwrap();
            if let Some(p) = s.progress_pct {
                assert!((0.0..=100.0).contains(&p));
            }
            if let Some(w) = s.wifi_dbm {
                assert!((-127..=0).contains(&w));
            }
            if let Some(l) = s.speed_level {
                assert!((1..=4).contains(&l));
            }
        }
        assert_eq!(s.reports, 2000);
    }

    /// Messages written by hand with the keys and the kinds a real printer sends; every value is made up.
    const SHAPE_PRINT: &str = r#"{"print":{"command":"push_status","msg":0,"sequence_id":"7",
        "gcode_state":"IDLE","nozzle_temper":25.5,"nozzle_target_temper":0,"bed_temper":24.25,
        "cooling_fan_speed":"6","big_fan1_speed":"0","big_fan2_speed":"0","heatbreak_fan_speed":"15",
        "fan_gear":102,"wifi_signal":"-51dBm","stg_cur":0,"stg":[],"print_error":0,"hms":[],
        "nozzle_type":"hardened_steel","sdcard":true,"lights_report":[{"node":"chamber_light","mode":"on"}],
        "ams":{"ams":[],"ams_exist_bits":"0","tray_exist_bits":"0","tray_now":"255","version":1},
        "vt_tray":{"id":"254","tray_type":"PLA","tray_color":"112233FF","remain":0,"tray_sub_brands":"",
            "tag_uid":"0000000000000000","k":0.02,"n":1}}}"#;

    const SHAPE_VERSIONS: &str = r#"{"info":{"command":"get_version","sequence_id":"8","result":"success","reason":"",
        "module":[{"name":"ota","hw_ver":"OTA","sw_ver":"01.00.00.00","loader_ver":"00.00.00.00","flag":0,"sn":"MADE-UP","visible":true},
            {"hw_ver":"TH01","sw_ver":"00.00.01.00","flag":3},{"flag":0}]}}"#;

    #[test]
    fn the_shape_of_a_real_report_is_read_with_the_fans_in_steps_and_the_packed_pwm() {
        let mut s = BambuState::new();
        let out = apply(&mut s, SHAPE_PRINT);
        assert_eq!(out.rejected_count, 0, "{:?}", out.rejected);
        // command, msg, sequence_id, stg and sdcard are not part of the model
        assert_eq!(out.ignored, 5);
        assert_eq!(s.part_fan_pct, Some(40));
        assert_eq!(s.heatbreak_fan_pct, Some(100));
        assert_eq!(
            s.fan_pwm,
            Some(FanPwm {
                part: 102,
                aux: 0,
                chamber: 0
            })
        );
        assert_eq!(s.wifi_dbm, Some(-51));
        assert_eq!(s.stage_code, Some(0));
        assert_eq!(s.nozzle_type.as_deref(), Some("hardened_steel"));
        assert_eq!(s.active_tray, Some(ActiveTray::None));
        assert!(s.ams.is_empty());
        let spool = s.external_spool.as_ref().unwrap();
        assert_eq!(spool.material.as_deref(), Some("PLA"));
        assert_eq!(spool.color.as_deref(), Some("112233FF"));
        assert_eq!(spool.brand, None);
        apply(&mut s, r#"{"print":{"fan_gear":197121,"stg_cur":-1}}"#);
        assert_eq!(
            s.fan_pwm,
            Some(FanPwm {
                part: 1,
                aux: 2,
                chamber: 3
            })
        );
        assert_eq!(s.stage_code, Some(-1));
        let out = apply(
            &mut s,
            r#"{"print":{"fan_gear":16777216,"stg_cur":1.5,"heatbreak_fan_speed":"16","vt_tray":[]}}"#,
        );
        assert_eq!(out.rejected_count, 4, "{:?}", out.rejected);
    }

    #[test]
    fn the_versions_give_the_modules_and_never_a_serial_number() {
        let mut s = BambuState::new();
        let out = apply(&mut s, SHAPE_VERSIONS);
        assert_eq!(out.kind, MessageKind::Versions);
        assert_eq!((out.applied, out.rejected_count), (2, 1));
        assert_eq!(s.modules.len(), 2);
        assert_eq!(s.modules[0].name, "ota");
        assert_eq!(s.modules[0].sw_ver.as_deref(), Some("01.00.00.00"));
        assert_eq!(s.modules[1].name, "TH01");
        assert!(!format!("{s:?}").contains("MADE-UP"));
        assert_eq!(s.reports, 0);
        let many = vec![r#"{"name":"m"}"#; MAX_MODULES + 1].join(",");
        let out = apply(
            &mut s,
            &format!(r#"{{"info":{{"command":"get_version","module":[{many}]}}}}"#),
        );
        assert_eq!(out.rejected, ["info.module"]);
        assert_eq!(s.modules.len(), 2);
    }

    /// Walks the `.json` files of the private folder, at most three folders deep.
    fn private_captures(dir: &std::path::Path, depth: usize, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && depth < 3 {
                private_captures(&path, depth + 1, out);
            } else if path.extension().is_some_and(|e| e == "json") {
                out.push(path);
            }
        }
    }

    #[test]
    #[ignore = "needs EH3D_CORPUS"]
    fn the_private_captures_are_read_and_only_counts_and_a_short_hash_are_shown() {
        use crate::bambu_feed::{CaptureLimits, CaptureTransport, ReportTransport};
        let Some(root) = std::env::var_os("EH3D_CORPUS") else {
            // the workflow of the private samples sets EH3D_CORPUS_REQUIRED: there a missing folder is a failure
            assert!(
                std::env::var_os("EH3D_CORPUS_REQUIRED").is_none(),
                "EH3D_CORPUS is not set and EH3D_CORPUS_REQUIRED is"
            );
            println!("SKIPPED: EH3D_CORPUS is not set");
            return;
        };
        let mut files = Vec::new();
        private_captures(std::path::Path::new(&root), 0, &mut files);
        for path in files {
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            if !content.contains("\"print\"") && !content.contains("\"get_version\"") {
                continue;
            }
            let Ok(mut capture) = CaptureTransport::from_text(&content, &CaptureLimits::default())
            else {
                continue;
            };
            // FNV-1a of the content: tells two files apart without naming either
            let hash = content.bytes().fold(0x811C_9DC5_u32, |h, b| {
                (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
            });
            let mut s = BambuState::new();
            let (mut read, mut failed, mut unknown, mut dropped) = (0, 0, 0, 0);
            while let Ok(Some(bytes)) = capture.next_message() {
                match s.apply_bytes(&bytes, &limits()) {
                    Ok(out) => {
                        read += 1;
                        unknown += out.ignored;
                        dropped += out.rejected_count;
                    }
                    Err(_) => failed += 1,
                }
            }
            println!(
                "{hash:08x}: read {read}, failed {failed}, unknown {unknown}, dropped {dropped}"
            );
        }
    }

    #[test]
    fn the_limits_have_conservative_defaults() {
        let l = ReportLimits::default();
        assert_eq!(l.max_message_bytes, 262_144);
        assert!(l.max_depth < json::MAX_DEPTH);
        assert!(l.max_values >= 1024 && l.max_ams_units >= 4 && l.max_trays == 4);
    }
}
