// =============================================================================
// EH3D-PHOENIX-3DP - src/config.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The settings file of the program: the limits of the readers, the link to the server and the language, in one file of `key = value` lines.
//! A key that no part knows is an error that names the line, so a typo is not silently ignored.

use crate::bambu_direct::{DirectConfig, KEY_PREFIX as BAMBU_KEY_PREFIX};
use crate::i18n::Lang;
use crate::keys::{Action, Scheme, SchemeId};
use crate::look::Theme;
use crate::my_printers::{MyPrinters, KEY_PREFIX as MINE_KEY_PREFIX};
use crate::wss_link::{WssConfig, KEY_PREFIX as WSS_KEY_PREFIX};
use eh3d_attachpanel::PanelLimits;
use p3dp_core::kv;
use p3dp_core::Limits;
use p3dp_formats::gcode_meta::ScanLimits;
use p3dp_gcode::calibration::{CalibrationSettings, KEY_PREFIX as CALIBRATION_KEY_PREFIX};
use p3dp_profiles::toolset::DEFAULT_MAX_OFFSET_MM;
use p3dp_server_bridge::{QueuePolicy, Settings};

/// The settings.
#[derive(Debug, Clone, PartialEq)]
pub struct AppConfig {
    pub limits: Limits,
    pub server: Settings,
    /// The direct link to a Bambu Lab printer (the keys `bambu_*`). Off by default.
    pub bambu: DirectConfig,
    /// The secure WebSocket to a Moonraker or OctoPrint printer, pinned by the fingerprint of its certificate (the keys `wss_*`). Off by default.
    pub wss: WssConfig,
    /// The printers of the person that the program reads itself (the keys `myprinter_*` and `myprinters_*`). Off by default.
    pub mine: MyPrinters,
    /// The settings of the guided calibrations (the keys `calibration_*`): conservative figures for a 0.4 mm nozzle and PLA.
    pub calibration: CalibrationSettings,
    /// The largest offset of a head of a toolchanger that is accepted, in millimetres (the offsets themselves are the owner's).
    pub toolset_max_offset_mm: f64,
    /// The settings file of the check of the print order (the head and the gantry against the parts already finished); empty: the careful defaults.
    pub collision_settings: String,
    pub lang: Option<Lang>,
    /// How long the window waits, when it is closed with a heater on, for the printer to confirm that it is off, in seconds (`leave_stop_wait`).
    pub leave_wait_s: f64,
    /// The id of the printer profile to start with (empty: none).
    pub default_printer: String,
    /// The scheme of keyboard shortcuts the window starts with.
    pub scheme: SchemeId,
    /// The changes to the scheme, as the file has them: the name of an action after `key_` and a chord or `none`.
    pub key_changes: Vec<(String, String)>,
    /// The keys of the other entries of the menus, as the file has them: the name of an entry after `key.` and a shortcut or `none`.
    pub entry_keys: Vec<(String, String)>,
    /// What a kilogram of filament costs, in the currency of the person (0: no cost is shown).
    pub price_filament_per_kg: f64,
    /// What a litre of resin costs.
    pub price_resin_per_litre: f64,
    /// How much more resin than the part has, in percent, for supports, raft and drips.
    pub resin_waste_percent: f64,
    /// How many of the slowest layers a report lists.
    pub report_slowest_layers: usize,
    /// A layer that takes less than this many seconds is listed as a short one in a report (0: none).
    pub report_short_layer_s: f64,
    /// Refuse a job whose name repeats one that still waits on the same machine.
    pub queue_refuse_duplicates: bool,
    /// The most jobs that may wait on one machine.
    pub queue_max_waiting: usize,
    /// How much of the start of a G-code file is searched for thumbnails, in KiB.
    pub limit_gcode_head_kib: usize,
    /// How much of the end of a G-code file is read for the figures of the print, in KiB.
    pub limit_gcode_tail_kib: usize,
    /// The most thumbnails taken from one G-code file.
    pub limit_gcode_thumbnails: usize,
    /// The look of the window: `dark` or `light`.
    pub theme: Theme,
    /// The distance between the lines of the grid of the bed in the 3D view, in millimetres.
    pub grid_mm: f64,
    /// The gap that "arrange" leaves between the parts on the bed, in millimetres.
    pub arrange_gap_mm: f64,
    /// Arrange the parts by themselves each time one is added.
    pub arrange_on_add: bool,
    /// Show the short hints that explain each panel of the window.
    pub ui_hints: bool,
    /// Draw the layers of the preview with the graphics card (`canvas = wgpu`) and not as lines of the toolkit (`canvas = lines`).
    pub canvas_wgpu: bool,
    /// How opaque the walls of the preview are when the person looks inside, from 0.05 (almost gone) to 1 (solid).
    pub peek_wall_alpha: f32,
    /// The temperature limits a person set for a printer of the catalog; they replace the figures of the catalog and make the limits the person's.
    pub limit_overrides: Vec<LimitOverride>,
    /// The most the bed may vary from its lowest point to its highest before `mesh` tells it, in millimetres (`mesh_max_range_mm`).
    pub mesh_max_range_mm: f64,
    /// The largest step between two neighbouring points of the map of the bed before `mesh` tells it, in millimetres (`mesh_max_step_mm`).
    pub mesh_max_step_mm: f64,
    /// Whether going past those limits fails (exit code 1) instead of being a warning (`mesh_strict`).
    pub mesh_strict: bool,
    /// The limits of the bed set for one printer (`mesh_limits_<id> = RANGE,STEP`); they win over the two figures above.
    pub mesh_overrides: Vec<MeshOverride>,
    /// The lines of the frame of the window (`dock.*`): the arrangement of the panels, the workspaces, the shortcuts of the frame and the recent files. The program keeps them as they are and the
    /// frame reads and writes them.
    pub dock_lines: Vec<(String, String)>,
    /// The limits of the panel of the attachments (`attachments.max_mb`, `viewer.max_*_mb`) that the file gives.
    pub panel_lines: Vec<(String, String)>,
}

/// The limits of one printer set by the person.
#[derive(Debug, Clone, PartialEq)]
pub struct LimitOverride {
    pub printer_id: String,
    pub nozzle_c: f64,
    pub bed_c: f64,
    pub chamber_c: Option<f64>,
}

/// The limits of the map of the bed of one printer set by the person.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshOverride {
    pub printer_id: String,
    pub range_mm: f64,
    pub step_mm: f64,
}

/// The most that a limit of the bed may be set to, in millimetres.
pub const MESH_LIMIT_MAX_MM: f64 = 50.0;

impl MeshOverride {
    /// Reads `RANGE,STEP`, both in millimetres from 0 to 50.
    pub fn parse(printer_id: &str, value: &str) -> Result<MeshOverride, String> {
        let parts: Vec<&str> = value.split(',').map(str::trim).collect();
        if parts.len() != 2 {
            return Err("two values are needed: range,step (in millimetres)".into());
        }
        let num = |t: &str, what: &str| -> Result<f64, String> {
            let v: f64 = t
                .parse()
                .map_err(|_| format!("{what}: {t:?} is not a number"))?;
            if v.is_finite() && (0.0..=MESH_LIMIT_MAX_MM).contains(&v) {
                Ok(v)
            } else {
                Err(format!("{what}: from 0 to {MESH_LIMIT_MAX_MM} mm"))
            }
        };
        Ok(MeshOverride {
            printer_id: printer_id.to_string(),
            range_mm: num(parts[0], "range")?,
            step_mm: num(parts[1], "step")?,
        })
    }

    pub fn value_text(&self) -> String {
        format!("{},{}", self.range_mm, self.step_mm)
    }
}

impl LimitOverride {
    /// Reads `NOZZLE,BED,CHAMBER` where the chamber is a number or `none`.
    pub fn parse(printer_id: &str, value: &str) -> Result<LimitOverride, String> {
        let parts: Vec<&str> = value.split(',').map(str::trim).collect();
        if parts.len() != 3 {
            return Err(
                "three values are needed: nozzle,bed,chamber (the chamber may be none)".into(),
            );
        }
        let num = |t: &str, what: &str, max: f64| -> Result<f64, String> {
            let v: f64 = t
                .parse()
                .map_err(|_| format!("{what}: {t:?} is not a number"))?;
            if v.is_finite() && v > 0.0 && v <= max {
                Ok(v)
            } else {
                Err(format!("{what}: from above 0 to {max} C"))
            }
        };
        let chamber = if parts[2].eq_ignore_ascii_case("none") {
            None
        } else {
            Some(num(parts[2], "chamber", 200.0)?)
        };
        Ok(LimitOverride {
            printer_id: printer_id.to_string(),
            nozzle_c: num(parts[0], "nozzle", 600.0)?,
            bed_c: num(parts[1], "bed", 200.0)?,
            chamber_c: chamber,
        })
    }

    pub fn value_text(&self) -> String {
        let chamber = self.chamber_c.map_or("none".to_string(), |c| c.to_string());
        format!("{},{},{chamber}", self.nozzle_c, self.bed_c)
    }
}

/// How opaque the walls of the preview are when the person looks inside, by default.
pub const PEEK_WALL_ALPHA_DEFAULT: f32 = 0.22;

/// The prefix of the keys the frame of the window keeps in the file.
pub const DOCK_KEY_PREFIX: &str = "dock.";

/// The longest value of a line of the frame (a layout is a tree on one line; the frame itself refuses more than 64 KiB).
pub const DOCK_VALUE_MAX: usize = 65_536;

/// The prefix of the keys that hold the limits of a printer.
pub const LIMITS_KEY_PREFIX: &str = "printer_limits_";

/// The prefix of the keys that hold the limits of the map of the bed of a printer.
pub const MESH_KEY_PREFIX: &str = "mesh_limits_";

impl Default for AppConfig {
    fn default() -> AppConfig {
        AppConfig {
            limits: Limits::default(),
            server: Settings::default(),
            bambu: DirectConfig::default(),
            wss: WssConfig::default(),
            mine: MyPrinters::default(),
            calibration: CalibrationSettings::default(),
            toolset_max_offset_mm: DEFAULT_MAX_OFFSET_MM,
            collision_settings: String::new(),
            lang: None,
            default_printer: String::new(),
            scheme: SchemeId::default(),
            key_changes: Vec::new(),
            entry_keys: Vec::new(),
            price_filament_per_kg: 20.0,
            price_resin_per_litre: 40.0,
            resin_waste_percent: 20.0,
            report_slowest_layers: 5,
            report_short_layer_s: 5.0,
            queue_refuse_duplicates: true,
            queue_max_waiting: 20,
            limit_gcode_head_kib: 1024,
            limit_gcode_tail_kib: 64,
            limit_gcode_thumbnails: 8,
            theme: Theme::default(),
            grid_mm: 10.0,
            arrange_gap_mm: 5.0,
            arrange_on_add: true,
            ui_hints: true,
            canvas_wgpu: false,
            peek_wall_alpha: PEEK_WALL_ALPHA_DEFAULT,
            leave_wait_s: 10.0,
            limit_overrides: Vec::new(),
            mesh_max_range_mm: 1.0,
            mesh_max_step_mm: 0.3,
            mesh_strict: false,
            mesh_overrides: Vec::new(),
            dock_lines: Vec::new(),
            panel_lines: Vec::new(),
        }
    }
}

impl AppConfig {
    /// Reads the text of a settings file.
    pub fn from_text(text: &str) -> Result<AppConfig, String> {
        let mut c = AppConfig::default();
        for e in kv::parse(text).map_err(|e| e.to_string())? {
            let at = |m: String| format!("line {}: {m}", e.line);
            if c.limits
                .set(&e.key, &e.value)
                .map_err(|x| at(x.to_string()))?
            {
                continue;
            }
            if c.server
                .set(&e.key, &e.value)
                .map_err(|x| at(x.to_string()))?
            {
                continue;
            }
            if e.key.starts_with(BAMBU_KEY_PREFIX) && c.bambu.set(&e.key, &e.value).map_err(at)? {
                continue;
            }
            if e.key.starts_with(WSS_KEY_PREFIX) && c.wss.set(&e.key, &e.value).map_err(at)? {
                continue;
            }
            if e.key.starts_with(MINE_KEY_PREFIX) && c.mine.set(&e.key, &e.value).map_err(at)? {
                continue;
            }
            if e.key.starts_with(CALIBRATION_KEY_PREFIX)
                && c.calibration.set(&e.key, &e.value).map_err(at)?
            {
                continue;
            }
            match e.key.as_str() {
                "lang" => {
                    c.lang = Some(Lang::from_code(&e.value).ok_or_else(|| {
                        at(format!(
                            "lang: {:?} is not one of en, es, de, fr, it, ja, zh, pt",
                            e.value
                        ))
                    })?)
                }
                "default_printer" => {
                    if !e
                        .value
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    {
                        return Err(at(
                            "default_printer: lower case letters, digits and hyphens".to_string(),
                        ));
                    }
                    c.default_printer = e.value.clone();
                }
                "shortcut_scheme" => {
                    c.scheme = SchemeId::from_name(&e.value)
                        .ok_or_else(|| at("shortcut_scheme: family or own".to_string()))?
                }
                "price_filament_per_kg" => {
                    c.price_filament_per_kg = kv::float_in(&e.key, &e.value, 0.0, 100_000.0)
                        .map_err(|x| at(x.to_string()))?
                }
                "price_resin_per_litre" => {
                    c.price_resin_per_litre = kv::float_in(&e.key, &e.value, 0.0, 100_000.0)
                        .map_err(|x| at(x.to_string()))?
                }
                "resin_waste_percent" => {
                    c.resin_waste_percent =
                        kv::float_in(&e.key, &e.value, 0.0, 500.0).map_err(|x| at(x.to_string()))?
                }
                "report_slowest_layers" => {
                    c.report_slowest_layers =
                        kv::int_in(&e.key, &e.value, 0, 50).map_err(|x| at(x.to_string()))? as usize
                }
                "report_short_layer_s" => {
                    c.report_short_layer_s =
                        kv::float_in(&e.key, &e.value, 0.0, 600.0).map_err(|x| at(x.to_string()))?
                }
                "leave_stop_wait" => {
                    c.leave_wait_s =
                        kv::float_in(&e.key, &e.value, 1.0, 600.0).map_err(|x| at(x.to_string()))?
                }
                "queue_refuse_duplicates" => {
                    c.queue_refuse_duplicates =
                        kv::on_off(&e.key, &e.value).map_err(|x| at(x.to_string()))?
                }
                "queue_max_waiting" => {
                    c.queue_max_waiting = kv::int_in(&e.key, &e.value, 1, 1000)
                        .map_err(|x| at(x.to_string()))?
                        as usize
                }
                "limit_gcode_head_kib" => {
                    c.limit_gcode_head_kib = kv::int_in(&e.key, &e.value, 1, 65_536)
                        .map_err(|x| at(x.to_string()))?
                        as usize
                }
                "limit_gcode_tail_kib" => {
                    c.limit_gcode_tail_kib = kv::int_in(&e.key, &e.value, 1, 4096)
                        .map_err(|x| at(x.to_string()))?
                        as usize
                }
                "limit_gcode_thumbnails" => {
                    c.limit_gcode_thumbnails =
                        kv::int_in(&e.key, &e.value, 0, 64).map_err(|x| at(x.to_string()))? as usize
                }
                "toolset_max_offset_mm" => {
                    c.toolset_max_offset_mm =
                        kv::float_in(&e.key, &e.value, 0.0, 500.0).map_err(|x| at(x.to_string()))?
                }
                "collision_settings" => {
                    if e.value.chars().count() > 512 || e.value.chars().any(char::is_control) {
                        return Err(at(
                            "collision_settings: a path of up to 512 characters".to_string()
                        ));
                    }
                    c.collision_settings = e.value.clone();
                }
                "theme" => {
                    c.theme = Theme::from_name(&e.value)
                        .ok_or_else(|| at("theme: dark or light".to_string()))?
                }
                "grid_mm" => {
                    c.grid_mm =
                        kv::float_in(&e.key, &e.value, 1.0, 100.0).map_err(|x| at(x.to_string()))?
                }
                "arrange_gap_mm" => {
                    c.arrange_gap_mm =
                        kv::float_in(&e.key, &e.value, 0.0, 100.0).map_err(|x| at(x.to_string()))?
                }
                "arrange_on_add" => {
                    c.arrange_on_add =
                        kv::on_off(&e.key, &e.value).map_err(|x| at(x.to_string()))?
                }
                "canvas" => {
                    c.canvas_wgpu = match e.value.as_str() {
                        "lines" => false,
                        "wgpu" => true,
                        _ => return Err(at("canvas: lines or wgpu".to_string())),
                    }
                }
                "ui_hints" => {
                    c.ui_hints = kv::on_off(&e.key, &e.value).map_err(|x| at(x.to_string()))?
                }
                other if other.starts_with(LIMITS_KEY_PREFIX) => {
                    let id = &other[LIMITS_KEY_PREFIX.len()..];
                    if id.is_empty()
                        || !id
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    {
                        return Err(at(format!(
                            "{other}: the printer id is lower case letters, digits and hyphens"
                        )));
                    }
                    let o = LimitOverride::parse(id, &e.value)
                        .map_err(|m| at(format!("{other}: {m}")))?;
                    c.limit_overrides.retain(|x| x.printer_id != id);
                    c.limit_overrides.push(o);
                }
                "mesh_max_range_mm" => {
                    c.mesh_max_range_mm = kv::float_in(&e.key, &e.value, 0.0, MESH_LIMIT_MAX_MM)
                        .map_err(|x| at(x.to_string()))?
                }
                "mesh_max_step_mm" => {
                    c.mesh_max_step_mm = kv::float_in(&e.key, &e.value, 0.0, MESH_LIMIT_MAX_MM)
                        .map_err(|x| at(x.to_string()))?
                }
                "mesh_strict" => {
                    c.mesh_strict = kv::on_off(&e.key, &e.value).map_err(|x| at(x.to_string()))?
                }
                other if other.starts_with(MESH_KEY_PREFIX) => {
                    let id = &other[MESH_KEY_PREFIX.len()..];
                    if id.is_empty()
                        || !id
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    {
                        return Err(at(format!(
                            "{other}: the printer id is lower case letters, digits and hyphens"
                        )));
                    }
                    let o = MeshOverride::parse(id, &e.value)
                        .map_err(|m| at(format!("{other}: {m}")))?;
                    c.mesh_overrides.retain(|x| x.printer_id != id);
                    c.mesh_overrides.push(o);
                }
                "peek_wall_alpha" => {
                    c.peek_wall_alpha = e
                        .value
                        .parse::<f32>()
                        .ok()
                        .filter(|v| v.is_finite() && (0.05..=1.0).contains(v))
                        .ok_or_else(|| {
                            at(format!(
                                "peek_wall_alpha: {:?} is not a number from 0.05 to 1",
                                e.value
                            ))
                        })?;
                }
                other if other.starts_with(DOCK_KEY_PREFIX) => {
                    if e.value.len() > DOCK_VALUE_MAX {
                        return Err(at(format!("{other}: more than {DOCK_VALUE_MAX} bytes")));
                    }
                    c.dock_lines.retain(|(k, _)| k != other);
                    c.dock_lines.push((other.to_string(), e.value.clone()));
                }
                other if PanelLimits::is_key(other) => {
                    if !PanelLimits::default().apply(other, &e.value) {
                        return Err(at(format!(
                            "{other}: not a limit of the attachments, or not a whole number from 1 to 4096"
                        )));
                    }
                    c.panel_lines.retain(|(k, _)| k != other);
                    c.panel_lines.push((other.to_string(), e.value.clone()));
                }
                other if other.starts_with("key_") => {
                    let name = &other[4..];
                    if Action::from_name(name).is_none() {
                        return Err(at(format!("{other}: no such action")));
                    }
                    c.key_changes.retain(|(n, _)| n != name);
                    c.key_changes.push((name.to_string(), e.value.clone()));
                }
                other if other.starts_with(crate::userkeys::PREFIX) => {
                    let name = &other[crate::userkeys::PREFIX.len()..];
                    c.entry_keys.retain(|(n, _)| n != name);
                    c.entry_keys.push((name.to_string(), e.value.clone()));
                }
                other => return Err(at(format!("the key {other} is not known"))),
            }
        }
        c.shortcuts()?;
        Ok(c)
    }

    /// The shortcuts in force: the scheme with the changes of the file. Two actions on one chord, or a chord that cannot be read, is an error.
    pub fn shortcuts(&self) -> Result<Scheme, String> {
        Scheme::with_changes(self.scheme, &self.key_changes)
    }

    /// The rules for putting a job in the queue of the server.
    pub fn queue_policy(&self) -> QueuePolicy {
        QueuePolicy {
            refuse_duplicates: self.queue_refuse_duplicates,
            max_waiting: self.queue_max_waiting,
        }
    }

    /// How far a search of a G-code file for thumbnails and figures goes.
    pub fn scan_limits(&self) -> ScanLimits {
        ScanLimits {
            head_bytes: self.limit_gcode_head_kib.saturating_mul(1024),
            tail_bytes: self.limit_gcode_tail_kib.saturating_mul(1024),
            max_thumbnails: self.limit_gcode_thumbnails,
            ..ScanLimits::default()
        }
    }

    /// The settings as text (the token is `***` unless `reveal`).
    pub fn to_text(&self, reveal: bool) -> String {
        let mut s = String::new();
        if let Some(l) = self.lang {
            s.push_str(&format!("lang = {}\n", l.code()));
        }
        s.push_str(&format!("default_printer = {}\n", self.default_printer));
        s.push_str(&format!("shortcut_scheme = {}\n", self.scheme.name()));
        for (name, value) in &self.key_changes {
            s.push_str(&format!("key_{name} = {value}\n"));
        }
        for (name, value) in &self.entry_keys {
            s.push_str(&format!("{}{name} = {value}\n", crate::userkeys::PREFIX));
        }
        s.push_str(&format!("leave_stop_wait = {}\n", self.leave_wait_s));
        s.push_str(&format!(
            "price_filament_per_kg = {}\nprice_resin_per_litre = {}\nresin_waste_percent = {}\nreport_slowest_layers = {}\nreport_short_layer_s = {}\nqueue_refuse_duplicates = {}\nqueue_max_waiting = {}\nlimit_gcode_head_kib = {}\nlimit_gcode_tail_kib = {}\nlimit_gcode_thumbnails = {}\n",
            self.price_filament_per_kg,
            self.price_resin_per_litre,
            self.resin_waste_percent,
            self.report_slowest_layers,
            self.report_short_layer_s,
            if self.queue_refuse_duplicates { "on" } else { "off" },
            self.queue_max_waiting,
            self.limit_gcode_head_kib,
            self.limit_gcode_tail_kib,
            self.limit_gcode_thumbnails
        ));
        s.push_str(&format!(
            "theme = {}\ngrid_mm = {}\narrange_gap_mm = {}\narrange_on_add = {}\nui_hints = {}\npeek_wall_alpha = {}\ncanvas = {}\n",
            self.theme.name(),
            self.grid_mm,
            self.arrange_gap_mm,
            if self.arrange_on_add { "on" } else { "off" },
            if self.ui_hints { "on" } else { "off" },
            self.peek_wall_alpha,
            if self.canvas_wgpu { "wgpu" } else { "lines" },
        ));
        s.push_str(&self.bambu.to_text());
        s.push_str(&self.wss.to_text());
        s.push_str(&self.calibration.to_text());
        s.push_str(&self.mine.to_text());
        s.push_str(&format!(
            "toolset_max_offset_mm = {}\ncollision_settings = {}\n",
            self.toolset_max_offset_mm, self.collision_settings
        ));
        for o in &self.limit_overrides {
            s.push_str(&format!(
                "{LIMITS_KEY_PREFIX}{} = {}\n",
                o.printer_id,
                o.value_text()
            ));
        }
        s.push_str(&format!(
            "mesh_max_range_mm = {}\nmesh_max_step_mm = {}\nmesh_strict = {}\n",
            self.mesh_max_range_mm,
            self.mesh_max_step_mm,
            if self.mesh_strict { "on" } else { "off" }
        ));
        for o in &self.mesh_overrides {
            s.push_str(&format!(
                "{MESH_KEY_PREFIX}{} = {}\n",
                o.printer_id,
                o.value_text()
            ));
        }
        for (k, v) in self.dock_lines.iter().chain(&self.panel_lines) {
            s.push_str(&format!("{k} = {v}\n"));
        }
        s.push_str(&self.limits.to_text());
        s.push_str(&self.server.to_text(reveal));
        s
    }

    /// The limits of attaching and of showing an attachment: the ones of the file over the usual ones.
    pub fn panel_limits(&self) -> PanelLimits {
        let mut limits = PanelLimits::default();
        for (key, value) in &self.panel_lines {
            limits.apply(key, value);
        }
        limits
    }

    /// The lines of the frame as the text of a settings file (what the frame reads at start).
    pub fn dock_text(&self) -> String {
        self.dock_lines
            .iter()
            .map(|(k, v)| format!("{k} = {v}\n"))
            .collect()
    }

    /// Takes the lines the frame wrote (only the ones of the frame are kept).
    pub fn set_dock(&mut self, pairs: &[(String, String)]) {
        self.dock_lines = pairs
            .iter()
            .filter(|(k, _)| k.starts_with(DOCK_KEY_PREFIX))
            .cloned()
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_of_the_attachments_are_read_checked_and_written_back() {
        let c = AppConfig::from_text(
            "attachments.max_mb = 16\nviewer.max_pdf_mb = 4\nviewer.max_pdf_mb = 8\n",
        )
        .unwrap();
        let limits = c.panel_limits();
        assert_eq!(limits.attachments.max_attachment_bytes, 16 << 20);
        assert_eq!(limits.viewer.max_pdf_bytes, 8 << 20);
        assert_eq!(AppConfig::from_text(&c.to_text(true)).unwrap(), c);
        assert_eq!(AppConfig::default().panel_limits(), PanelLimits::default());
        for text in ["attachments.max_mb = 0\n", "viewer.other_mb = 4\n"] {
            let e = AppConfig::from_text(text).unwrap_err();
            assert!(e.contains("line 1"), "{text:?} -> {e}");
        }
    }

    #[test]
    fn the_limits_of_the_bed_are_read_checked_and_written_back() {
        let d = AppConfig::default();
        assert_eq!(
            (d.mesh_max_range_mm, d.mesh_max_step_mm, d.mesh_strict),
            (1.0, 0.3, false)
        );
        assert!(d.mesh_overrides.is_empty());
        let c = AppConfig::from_text(
            "mesh_max_range_mm = 0.6\nmesh_max_step_mm = 0.2\nmesh_strict = on\nmesh_limits_prusa-mk4s = 0.4, 0.15\nmesh_limits_x = 2,1\nmesh_limits_x = 3,1\n",
        )
        .unwrap();
        assert_eq!(
            (c.mesh_max_range_mm, c.mesh_max_step_mm, c.mesh_strict),
            (0.6, 0.2, true)
        );
        assert_eq!(
            c.mesh_overrides.len(),
            2,
            "a second line of the same printer wins"
        );
        let mk4 = c
            .mesh_overrides
            .iter()
            .find(|o| o.printer_id == "prusa-mk4s")
            .unwrap();
        assert_eq!((mk4.range_mm, mk4.step_mm), (0.4, 0.15));
        let x = c
            .mesh_overrides
            .iter()
            .find(|o| o.printer_id == "x")
            .unwrap();
        assert_eq!(x.range_mm, 3.0);
        assert_eq!(AppConfig::from_text(&c.to_text(true)).unwrap(), c);
        for (text, want) in [
            ("mesh_max_range_mm = -1\n", "mesh_max_range_mm"),
            ("mesh_max_range_mm = 51\n", "mesh_max_range_mm"),
            ("mesh_max_step_mm = far\n", "mesh_max_step_mm"),
            ("mesh_max_step_mm = nan\n", "mesh_max_step_mm"),
            ("mesh_strict = perhaps\n", "mesh_strict"),
            ("mesh_limits_ = 1,1\n", "printer id"),
            ("mesh_limits_BadId = 1,1\n", "printer id"),
            ("mesh_limits_x = 1\n", "two values"),
            ("mesh_limits_x = 1,2,3\n", "two values"),
            ("mesh_limits_x = wide,1\n", "range"),
            ("mesh_limits_x = 1,-0.1\n", "step"),
            ("mesh_limits_x = 1,99\n", "step"),
        ] {
            let e = AppConfig::from_text(text).unwrap_err();
            assert!(e.contains(want) && e.contains("line 1"), "{text:?} -> {e}");
        }
    }

    #[test]
    fn the_default_round_trips() {
        let c = AppConfig::default();
        assert_eq!(AppConfig::from_text(&c.to_text(true)).unwrap(), c);
    }

    #[test]
    fn keys_of_every_part_are_read() {
        let c = AppConfig::from_text("lang = pt-PT\ndefault_printer = bambu-lab-a1\nlimit_max_triangles = 1000\nserver_address = 10.0.0.2:18200\nserver_retries = 1\n").unwrap();
        assert_eq!(c.lang, Some(Lang::Pt));
        assert_eq!(c.default_printer, "bambu-lab-a1");
        assert_eq!(c.limits.max_triangles, 1000);
        assert_eq!(c.server.server_retries, 1);
    }

    #[test]
    fn the_keys_of_the_calibrations_are_read_checked_and_written_back() {
        let d = AppConfig::default();
        assert_eq!(d.calibration, CalibrationSettings::default());
        assert!(d.calibration.nozzle_c <= 210.0 && d.calibration.speed_mm_s <= 40.0);
        let c = AppConfig::from_text(
            "calibration_nozzle_c = 215\ncalibration_max_flow_mm3_s = 9\ncalibration_tower_mm = 30\n",
        )
        .unwrap();
        assert_eq!(c.calibration.nozzle_c, 215.0);
        assert_eq!(c.calibration.max_flow_mm3_s, 9.0);
        assert_eq!(c.calibration.tower_mm, 30.0);
        assert_eq!(AppConfig::from_text(&c.to_text(true)).unwrap(), c);
        assert_eq!(d.toolset_max_offset_mm, 40.0);
        let t = AppConfig::from_text("toolset_max_offset_mm = 25\n").unwrap();
        assert_eq!(t.toolset_max_offset_mm, 25.0);
        assert_eq!(AppConfig::from_text(&t.to_text(true)).unwrap(), t);
        assert!(AppConfig::from_text("toolset_max_offset_mm = 501\n").is_err());
        assert_eq!(d.collision_settings, "");
        let k = AppConfig::from_text("collision_settings = C:/printers/collide.cfg\n").unwrap();
        assert_eq!(k.collision_settings, "C:/printers/collide.cfg");
        assert_eq!(AppConfig::from_text(&k.to_text(true)).unwrap(), k);
        assert!(
            AppConfig::from_text(&format!("collision_settings = {}\n", "a".repeat(513))).is_err()
        );
        for text in [
            "calibration_nozzle_c = 100\n",
            "calibration_fan_pct = 101\n",
            "calibration_speed_mm_s = fast\n",
            "calibration_colour = red\n",
        ] {
            let e = AppConfig::from_text(text).unwrap_err();
            assert!(
                e.contains("line 1") && e.contains("calibration_"),
                "{text:?} -> {e}"
            );
        }
    }

    #[test]
    fn the_scheme_of_shortcuts_and_the_changes_are_read_checked_and_written_back() {
        let c = AppConfig::from_text(
            "shortcut_scheme = own\nkey_open = Ctrl+Alt+O\nkey_refresh = none\nkey_open = Ctrl+Alt+P\n",
        )
        .unwrap();
        assert_eq!(c.scheme, SchemeId::Own);
        assert_eq!(
            c.key_changes.len(),
            2,
            "a second line of the same action wins"
        );
        let s = c.shortcuts().unwrap();
        assert_eq!(s.chord(Action::Open).unwrap().to_string(), "Ctrl+Alt+P");
        assert!(s.chord(Action::Refresh).is_none());
        assert_eq!(AppConfig::from_text(&c.to_text(true)).unwrap(), c);
        for (text, want) in [
            ("shortcut_scheme = qwerty\n", "family or own"),
            ("key_fly = Ctrl+F\n", "no such action"),
            ("key_open = Ctrl+\n", "key_open"),
            ("key_open = Ctrl+S\n", "both"),
        ] {
            let e = AppConfig::from_text(text).unwrap_err();
            assert!(e.contains(want), "{text:?} -> {e}");
        }
    }

    #[test]
    fn the_report_the_queue_and_the_scan_keys_have_conservative_defaults_are_read_and_written_back()
    {
        let d = AppConfig::default();
        assert_eq!(
            (
                d.price_filament_per_kg,
                d.price_resin_per_litre,
                d.resin_waste_percent
            ),
            (20.0, 40.0, 20.0)
        );
        assert_eq!((d.report_slowest_layers, d.report_short_layer_s), (5, 5.0));
        assert!(
            d.queue_refuse_duplicates,
            "a repeated job is refused unless the person turns it off"
        );
        assert_eq!(
            d.queue_policy(),
            QueuePolicy {
                refuse_duplicates: true,
                max_waiting: 20
            }
        );
        assert_eq!(d.scan_limits(), ScanLimits::default());
        let c = AppConfig::from_text("price_filament_per_kg = 27.5\nprice_resin_per_litre = 55\nresin_waste_percent = 35\nreport_slowest_layers = 9\nreport_short_layer_s = 0\nqueue_refuse_duplicates = off\nqueue_max_waiting = 3\nlimit_gcode_head_kib = 512\nlimit_gcode_tail_kib = 8\nlimit_gcode_thumbnails = 2\n").unwrap();
        assert_eq!(c.price_filament_per_kg, 27.5);
        assert_eq!(
            c.queue_policy(),
            QueuePolicy {
                refuse_duplicates: false,
                max_waiting: 3
            }
        );
        let l = c.scan_limits();
        assert_eq!(
            (l.head_bytes, l.tail_bytes, l.max_thumbnails),
            (512 * 1024, 8 * 1024, 2)
        );
        assert_eq!(AppConfig::from_text(&c.to_text(true)).unwrap(), c);
        for (text, want) in [
            ("price_filament_per_kg = -1\n", "price_filament_per_kg"),
            ("price_resin_per_litre = cheap\n", "price_resin_per_litre"),
            ("resin_waste_percent = 900\n", "resin_waste_percent"),
            ("report_slowest_layers = 51\n", "report_slowest_layers"),
            ("report_short_layer_s = 601\n", "report_short_layer_s"),
            (
                "queue_refuse_duplicates = maybe\n",
                "queue_refuse_duplicates",
            ),
            ("queue_max_waiting = 0\n", "queue_max_waiting"),
            ("limit_gcode_head_kib = 0\n", "limit_gcode_head_kib"),
            ("limit_gcode_tail_kib = 5000\n", "limit_gcode_tail_kib"),
            ("limit_gcode_thumbnails = 65\n", "limit_gcode_thumbnails"),
        ] {
            let e = AppConfig::from_text(text).unwrap_err();
            assert!(e.contains(want) && e.contains("line 1"), "{text:?} -> {e}");
        }
    }

    #[test]
    fn the_look_the_grid_the_arrangement_and_the_limits_of_a_printer_are_read_checked_and_written_back(
    ) {
        let d = AppConfig::default();
        assert_eq!(
            (
                d.theme,
                d.grid_mm,
                d.arrange_gap_mm,
                d.arrange_on_add,
                d.ui_hints
            ),
            (Theme::Dark, 10.0, 5.0, true, true)
        );
        assert!(d.limit_overrides.is_empty());
        let c = AppConfig::from_text(
            "theme = light\ngrid_mm = 20\narrange_gap_mm = 0\narrange_on_add = off\nui_hints = off\nprinter_limits_prusa-mk4s = 290, 110, none\nprinter_limits_qidi-plus4 = 300,120,65\nprinter_limits_prusa-mk4s = 280,100,none\n",
        )
        .unwrap();
        assert_eq!(c.theme, Theme::Light);
        assert_eq!((c.grid_mm, c.arrange_gap_mm), (20.0, 0.0));
        assert!(!c.arrange_on_add && !c.ui_hints);
        assert_eq!(
            c.limit_overrides.len(),
            2,
            "a second line of the same printer wins"
        );
        let mk4 = c
            .limit_overrides
            .iter()
            .find(|o| o.printer_id == "prusa-mk4s")
            .unwrap();
        assert_eq!(
            (mk4.nozzle_c, mk4.bed_c, mk4.chamber_c),
            (280.0, 100.0, None)
        );
        assert_eq!(AppConfig::from_text(&c.to_text(true)).unwrap(), c);
        for (text, want) in [
            ("theme = sepia\n", "dark or light"),
            ("grid_mm = 0\n", "grid_mm"),
            ("grid_mm = 101\n", "grid_mm"),
            ("arrange_gap_mm = -1\n", "arrange_gap_mm"),
            ("arrange_on_add = perhaps\n", "arrange_on_add"),
            ("ui_hints = 2\n", "ui_hints"),
            ("canvas = vulkan\n", "canvas"),
            ("printer_limits_ = 1,2,none\n", "printer id"),
            ("printer_limits_BadId = 1,2,none\n", "printer id"),
            ("printer_limits_x = 1,2\n", "three values"),
            ("printer_limits_x = hot,2,none\n", "nozzle"),
            ("printer_limits_x = 300,0,none\n", "bed"),
            ("printer_limits_x = 300,100,250\n", "chamber"),
            ("printer_limits_x = 700,100,none\n", "nozzle"),
        ] {
            let e = AppConfig::from_text(text).unwrap_err();
            assert!(e.contains(want) && e.contains("line 1"), "{text:?} -> {e}");
        }
    }

    #[test]
    fn mistakes_name_the_line() {
        for (text, want) in [
            ("lang = xx\n", "line 1"),
            ("\nlimit_max_triangles = 0\n", "line 2"),
            ("server_timeout_s = 999\n", "line 1"),
            ("surprise = 1\n", "surprise"),
            ("default_printer = Bad Id\n", "default_printer"),
            ("no equals sign\n", "line 1"),
        ] {
            let e = AppConfig::from_text(text).unwrap_err();
            assert!(e.contains(want), "{text:?} -> {e}");
        }
    }

    #[test]
    fn the_token_is_hidden_when_written_for_a_screen() {
        let c = AppConfig::from_text("server_token = topsecret\nserver_address = a:1\n").unwrap();
        let printers = AppConfig::from_text(
            "myprinters_network = on\nmyprinter_2_name = Shop\nmyprinter_2_family = duet\nmyprinter_2_address = 192.168.1.9:80\n",
        )
        .unwrap();
        assert!(printers
            .to_text(false)
            .contains("myprinter_2_name = Shop\n"));
        assert_eq!(
            AppConfig::from_text(&printers.to_text(true)).unwrap(),
            printers
        );
        assert!(!c.to_text(false).contains("topsecret"));
        assert!(c.to_text(true).contains("topsecret"));
        assert!(!format!("{c:?}").contains("topsecret"));
    }

    #[test]
    fn garbage_in_the_new_keys_never_panics_and_always_names_the_line_or_is_read() {
        let mut rng = p3dp_core::rng::Rng::new(77);
        let keys = [
            "theme",
            "grid_mm",
            "arrange_gap_mm",
            "arrange_on_add",
            "ui_hints",
            "printer_limits_prusa-mk4s",
            "printer_limits_x",
        ];
        for _ in 0..500 {
            let key = keys[rng.below(keys.len() as u64) as usize];
            let junk: String = (0..rng.below(14))
                .map(|_| {
                    let pool = "0123456789.,-+ eEnNoOfFdDlLtT_xX";
                    pool.chars()
                        .nth(rng.below(pool.chars().count() as u64) as usize)
                        .unwrap()
                })
                .collect();
            let text = format!(
                "{key} = {junk}
"
            );
            match AppConfig::from_text(&text) {
                Ok(c) => assert_eq!(
                    AppConfig::from_text(&c.to_text(true)).unwrap(),
                    c,
                    "{text:?}"
                ),
                Err(e) => assert!(e.contains("line 1") || e.contains("key"), "{text:?} -> {e}"),
            }
        }
    }

    #[test]
    fn the_lines_of_the_frame_of_the_window_are_kept_and_written_back_as_they_are() {
        let text = "theme = light\ndock.version = 1\ndock.current = 2\ndock.ws.1.tree = H220(T0(a,b),T0(c))\ndock.ws.1.tree = H300(T0(a),T0(c))\n";
        let c = AppConfig::from_text(text).unwrap();
        // the last line of a key wins, the order of the others is kept
        assert_eq!(
            c.dock_lines,
            vec![
                ("dock.version".to_string(), "1".to_string()),
                ("dock.current".to_string(), "2".to_string()),
                (
                    "dock.ws.1.tree".to_string(),
                    "H300(T0(a),T0(c))".to_string()
                ),
            ]
        );
        assert_eq!(AppConfig::from_text(&c.to_text(true)).unwrap(), c);
        assert!(c.dock_text().contains("dock.current = 2\n"));
        // the frame hands its pairs back: only its own keys are taken
        let mut d = AppConfig::default();
        d.set_dock(&[
            ("dock.current".to_string(), "0".to_string()),
            ("theme".to_string(), "dark".to_string()),
        ]);
        assert_eq!(
            d.dock_lines,
            vec![("dock.current".to_string(), "0".to_string())]
        );
        assert!(d.to_text(false).contains("dock.current = 0\n"));
        // a value too long is refused with its line, and a key of the frame never reaches the key of another part
        let long = format!("dock.ws.1.tree = {}\n", "x".repeat(DOCK_VALUE_MAX + 1));
        let e = AppConfig::from_text(&long).unwrap_err();
        assert!(e.contains("line 1") && e.contains("dock.ws.1.tree"), "{e}");
        assert!(AppConfig::from_text("docks = 1\n").is_err());
    }

    #[test]
    fn the_opacity_of_the_walls_of_the_preview_is_read_checked_and_written_back() {
        assert_eq!(
            AppConfig::default().peek_wall_alpha,
            PEEK_WALL_ALPHA_DEFAULT
        );
        let c = AppConfig::from_text("peek_wall_alpha = 0.5\n").unwrap();
        assert_eq!(c.peek_wall_alpha, 0.5);
        assert_eq!(AppConfig::from_text(&c.to_text(true)).unwrap(), c);
        for bad in ["0", "0.01", "1.5", "NaN", "inf", "dark", ""] {
            let e = AppConfig::from_text(&format!("peek_wall_alpha = {bad}\n")).unwrap_err();
            assert!(
                e.contains("line 1") && e.contains("peek_wall_alpha"),
                "{bad} -> {e}"
            );
        }
    }
}
