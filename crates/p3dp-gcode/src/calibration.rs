// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-gcode/src/calibration.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Guided calibrations: small programs that print a test piece in which one setting changes from step to step, so a person can look at the piece and pick the step that
//! is best. A temperature tower, a tower of pressure advance, a pair of posts for the retraction, a tower of speeds that grows the flow, a row of boxes with different flow
//! factors, a first layer of squares for the level of the bed, a tower of accelerations for the ringing of the walls and a tower of fan speeds for the cooling. Every program goes through the [`Writer`], so a temperature above the limit of the model, a point outside the
//! build volume or a feed that makes no sense is an error and nothing is written. The settings are conservative and live in the settings file (the keys `calibration_*`).
//! Nothing here has been printed on a real printer.

use crate::writer::{num, GcodeError, JobParams, Writer};
use p3dp_core::kv;
use p3dp_core::{Dialect, TempLimits};
use std::f64::consts::PI;

/// The prefix of the keys of the settings file that hold these settings.
pub const KEY_PREFIX: &str = "calibration_";

/// The nozzle is never asked to extrude colder than this.
pub const MIN_EXTRUDE_C: f64 = 150.0;

/// The most layers of one calibration.
pub const MAX_LAYERS: u32 = 2000;

/// The most steps of one calibration.
pub const MAX_STEPS: u32 = 20;

/// The speed of a move that does not print, in mm/min.
const TRAVEL_FEED: f64 = 6000.0;
/// The speed of the move of the extruder when it retracts or pushes back, in mm/min.
const RETRACT_FEED: f64 = 2400.0;
/// How high the nozzle lifts for a travel between two posts, in mm.
const HOP_MM: f64 = 0.4;
/// The speed of the first layer, in mm/s (it never prints faster than this).
const FIRST_LAYER_MM_S: f64 = 20.0;
/// How high the nozzle is when it goes from the start of the job to the piece, in mm.
const APPROACH_MM: f64 = 5.0;
/// The line that purges the nozzle before the piece: where it starts and how long it is, in mm.
const PURGE_X: f64 = 10.0;
const PURGE_Y: f64 = 10.0;
const PURGE_MM: f64 = 60.0;
/// How far above the piece the nozzle is lifted at the end, and how far from the back of the bed it waits, in mm.
const END_LIFT_MM: f64 = 10.0;
const PARK_MARGIN_MM: f64 = 5.0;

/// What a calibration tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A tower whose nozzle temperature changes at each step.
    TemperatureTower,
    /// A tower whose pressure advance changes at each step.
    PressureAdvance,
    /// Two posts and a travel between them for each layer, with a longer retraction at each step.
    Retraction,
    /// A tower whose speed grows at each step, the step given as a flow in mm3/s.
    MaxFlow,
    /// A row of boxes, each printed with its own flow factor.
    Flow,
    /// A single layer of squares over the bed.
    FirstLayer,
    /// A tower whose acceleration grows at each step, to see where the walls begin to ring.
    Acceleration,
    /// A tower whose part fan changes at each step.
    Fan,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::TemperatureTower,
        Kind::PressureAdvance,
        Kind::Retraction,
        Kind::MaxFlow,
        Kind::Flow,
        Kind::FirstLayer,
        Kind::Acceleration,
        Kind::Fan,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::TemperatureTower => "temperature-tower",
            Kind::PressureAdvance => "pressure-advance",
            Kind::Retraction => "retraction",
            Kind::MaxFlow => "max-flow",
            Kind::Flow => "flow",
            Kind::FirstLayer => "first-layer",
            Kind::Acceleration => "acceleration",
            Kind::Fan => "fan",
        }
    }

    pub fn from_name(name: &str) -> Option<Kind> {
        let n = name.trim().to_ascii_lowercase();
        Kind::ALL.into_iter().find(|k| k.name() == n)
    }

    /// What the number of a step means.
    pub fn unit(self) -> &'static str {
        match self {
            Kind::TemperatureTower => "C",
            Kind::PressureAdvance => "pressure advance",
            Kind::Retraction => "mm of retraction",
            Kind::MaxFlow => "mm3/s",
            Kind::Flow => "flow factor",
            Kind::FirstLayer => "squares on a side",
            Kind::Acceleration => "mm/s2",
            Kind::Fan => "per cent of fan",
        }
    }

    /// The setting of the slicer that the chosen step is written to; the level of the bed has none.
    pub fn setting(self) -> Option<&'static str> {
        match self {
            Kind::TemperatureTower => Some("nozzle_c"),
            Kind::PressureAdvance => Some("pressure_advance"),
            Kind::Retraction => Some("retract_mm"),
            Kind::MaxFlow => Some("max_volumetric_flow_mm3_s"),
            Kind::Flow => Some("extrusion_multiplier"),
            Kind::FirstLayer => None,
            Kind::Acceleration => Some("accel_mm_s2"),
            Kind::Fan => Some("fan_percent"),
        }
    }
}

/// The settings of the calibrations: every one of them can be changed in the settings file, and the defaults are the careful ones for a 0.4 mm nozzle and PLA.
#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationSettings {
    pub nozzle_mm: f64,
    pub layer_mm: f64,
    pub filament_mm: f64,
    /// The temperature of the nozzle the calibrations start from, in degrees.
    pub nozzle_c: f64,
    pub bed_c: f64,
    /// The speed of the walls, in mm/s.
    pub speed_mm_s: f64,
    /// The part fan from the second layer, 0 to 100.
    pub fan_pct: f64,
    /// The flow a step of the flow tower may ask for, in mm3/s.
    pub max_flow_mm3_s: f64,
    /// The longest retraction a step may ask for, in mm.
    pub max_retract_mm: f64,
    /// The side of the tower, in mm.
    pub tower_mm: f64,
    /// The highest acceleration a step of the tower of accelerations may ask for, in mm/s2.
    pub max_accel_mm_s2: f64,
}

impl Default for CalibrationSettings {
    fn default() -> CalibrationSettings {
        CalibrationSettings {
            nozzle_mm: 0.4,
            layer_mm: 0.2,
            filament_mm: 1.75,
            nozzle_c: 200.0,
            bed_c: 60.0,
            speed_mm_s: 40.0,
            fan_pct: 100.0,
            max_flow_mm3_s: 12.0,
            max_retract_mm: 6.0,
            tower_mm: 20.0,
            max_accel_mm_s2: 6000.0,
        }
    }
}

impl CalibrationSettings {
    /// Takes one key of the settings file. `Ok(false)` is a key that is not one of these; a key of these with a value that is not allowed is an error.
    pub fn set(&mut self, key: &str, value: &str) -> Result<bool, String> {
        let Some(name) = key.strip_prefix(KEY_PREFIX) else {
            return Ok(false);
        };
        let float =
            |min: f64, max: f64| kv::float_in(key, value, min, max).map_err(|e| e.to_string());
        match name {
            "nozzle_mm" => self.nozzle_mm = float(0.1, 2.0)?,
            "layer_mm" => self.layer_mm = float(0.05, 1.0)?,
            "filament_mm" => self.filament_mm = float(1.0, 3.0)?,
            "nozzle_c" => self.nozzle_c = float(MIN_EXTRUDE_C, 400.0)?,
            "bed_c" => self.bed_c = float(0.0, 150.0)?,
            "speed_mm_s" => self.speed_mm_s = float(5.0, 300.0)?,
            "fan_pct" => self.fan_pct = float(0.0, 100.0)?,
            "max_flow_mm3_s" => self.max_flow_mm3_s = float(1.0, 40.0)?,
            "max_retract_mm" => self.max_retract_mm = float(0.0, 15.0)?,
            "tower_mm" => self.tower_mm = float(10.0, 100.0)?,
            "max_accel_mm_s2" => self.max_accel_mm_s2 = float(100.0, 100_000.0)?,
            _ => return Err(format!("{key}: not a setting of the calibrations")),
        }
        Ok(true)
    }

    /// The settings as lines of the settings file (`set` reads them back).
    pub fn to_text(&self) -> String {
        format!(
            "{p}nozzle_mm = {}\n{p}layer_mm = {}\n{p}filament_mm = {}\n{p}nozzle_c = {}\n{p}bed_c = {}\n{p}speed_mm_s = {}\n{p}fan_pct = {}\n{p}max_flow_mm3_s = {}\n{p}max_retract_mm = {}\n{p}tower_mm = {}\n{p}max_accel_mm_s2 = {}\n",
            self.nozzle_mm,
            self.layer_mm,
            self.filament_mm,
            self.nozzle_c,
            self.bed_c,
            self.speed_mm_s,
            self.fan_pct,
            self.max_flow_mm3_s,
            self.max_retract_mm,
            self.tower_mm,
            self.max_accel_mm_s2,
            p = KEY_PREFIX
        )
    }

    /// The width of a line the nozzle lays down, in mm.
    pub fn line_width_mm(&self) -> f64 {
        self.nozzle_mm * 1.2
    }

    /// The filament that goes in for each millimetre of line, in mm.
    pub fn e_per_mm(&self) -> f64 {
        let area = PI * (self.filament_mm / 2.0).powi(2);
        self.line_width_mm() * self.layer_mm / area
    }

    /// Checks that the settings go together (the layer is not thicker than most of the nozzle).
    pub fn validate(&self) -> Result<(), GcodeError> {
        if self.layer_mm > self.nozzle_mm * 0.8 {
            return Err(GcodeError::Value(format!(
                "the layer of {} mm is thicker than 80 per cent of the nozzle of {} mm",
                num(self.layer_mm),
                num(self.nozzle_mm)
            )));
        }
        Ok(())
    }
}

/// The values a calibration goes through: from `start` to `end` in `steps` equal steps, each one printed for `layers_per_step` layers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sweep {
    pub start: f64,
    pub end: f64,
    pub steps: u32,
    pub layers_per_step: u32,
}

impl Sweep {
    /// The value of each step. One step is the start alone.
    pub fn values(&self) -> Result<Vec<f64>, GcodeError> {
        let bad = |m: String| Err(GcodeError::Value(m));
        if !self.start.is_finite() || !self.end.is_finite() {
            return bad("the values of a calibration must be numbers".to_string());
        }
        if self.steps == 0 || self.steps > MAX_STEPS {
            return bad(format!("the steps must be from 1 to {MAX_STEPS}"));
        }
        if self.layers_per_step == 0 || self.layers_per_step > 200 {
            return bad("the layers of a step must be from 1 to 200".to_string());
        }
        if self.steps.saturating_mul(self.layers_per_step) > MAX_LAYERS {
            return bad(format!("more than {MAX_LAYERS} layers"));
        }
        if self.steps == 1 {
            return Ok(vec![self.start]);
        }
        let last = f64::from(self.steps - 1);
        Ok((0..self.steps)
            .map(|i| self.start + (self.end - self.start) * f64::from(i) / last)
            .collect())
    }
}

/// The usual sweep of a calibration with these settings.
pub fn default_sweep(kind: Kind, s: &CalibrationSettings) -> Sweep {
    match kind {
        Kind::TemperatureTower => Sweep {
            start: s.nozzle_c + 10.0,
            end: s.nozzle_c - 10.0,
            steps: 5,
            layers_per_step: 20,
        },
        Kind::PressureAdvance => Sweep {
            start: 0.0,
            end: 0.08,
            steps: 5,
            layers_per_step: 10,
        },
        Kind::Retraction => Sweep {
            start: 0.0,
            end: 2.0,
            steps: 5,
            layers_per_step: 10,
        },
        Kind::MaxFlow => Sweep {
            start: 4.0,
            end: s.max_flow_mm3_s,
            steps: 5,
            layers_per_step: 10,
        },
        Kind::Flow => Sweep {
            start: 0.9,
            end: 1.1,
            steps: 5,
            layers_per_step: 8,
        },
        Kind::FirstLayer => Sweep {
            start: 3.0,
            end: 3.0,
            steps: 1,
            layers_per_step: 1,
        },
        Kind::Acceleration => Sweep {
            start: 1000.0,
            end: s.max_accel_mm_s2.min(5000.0),
            steps: 5,
            layers_per_step: 15,
        },
        Kind::Fan => Sweep {
            start: 0.0,
            end: 100.0,
            steps: 5,
            layers_per_step: 15,
        },
    }
}

/// A calibration that was written.
#[derive(Debug, Clone, PartialEq)]
pub struct Calibration {
    pub kind: Kind,
    /// The value of each step, in the unit of the kind.
    pub values: Vec<f64>,
    pub layers: u32,
    pub gcode: String,
}

/// Prints a square wall from the corner `o`, going round once. The nozzle is at the corner when it starts and when it ends.
fn wall(
    w: &mut Writer,
    o: (f64, f64),
    side: f64,
    e_per_mm: f64,
    feed: f64,
) -> Result<(), GcodeError> {
    let e = side * e_per_mm;
    for (x, y) in [
        (o.0 + side, o.1),
        (o.0 + side, o.1 + side),
        (o.0, o.1 + side),
        (o.0, o.1),
    ] {
        w.linear_move(Some(x), Some(y), None, Some(e), Some(feed))?;
    }
    Ok(())
}

/// A move that does not print.
fn travel(w: &mut Writer, to: (f64, f64)) -> Result<(), GcodeError> {
    w.linear_move(Some(to.0), Some(to.1), None, None, Some(TRAVEL_FEED))
}

/// A move between two places: the filament goes back by `retract` mm, the nozzle lifts a little above the height it is at (`from_z`), goes, comes down to `to_z`, and the filament
/// goes forward again. The nozzle never goes down before it has left the place where it was.
fn lift_travel(
    w: &mut Writer,
    to: (f64, f64),
    retract: f64,
    from_z: f64,
    to_z: f64,
    z_max: f64,
) -> Result<(), GcodeError> {
    if retract > 0.0 {
        w.linear_move(None, None, None, Some(-retract), Some(RETRACT_FEED))?;
    }
    let up = (from_z.max(to_z) + HOP_MM).min(z_max);
    w.linear_move(None, None, Some(up), None, Some(1000.0))?;
    travel(w, to)?;
    w.linear_move(None, None, Some(to_z), None, Some(1000.0))?;
    if retract > 0.0 {
        w.linear_move(None, None, None, Some(retract), Some(RETRACT_FEED))?;
    }
    Ok(())
}

/// [`lift_travel`] at one height.
fn hop_travel(
    w: &mut Writer,
    to: (f64, f64),
    retract: f64,
    z: f64,
    z_max: f64,
) -> Result<(), GcodeError> {
    lift_travel(w, to, retract, z, z, z_max)
}

/// A move to a place high above the bed and then down to `z`: nothing is dragged across the bed or its clips.
fn approach(w: &mut Writer, to: (f64, f64), z: f64, z_max: f64) -> Result<(), GcodeError> {
    let up = APPROACH_MM.max(z).min(z_max);
    w.linear_move(None, None, Some(up), None, Some(1000.0))?;
    travel(w, to)?;
    w.linear_move(None, None, Some(z), None, Some(1000.0))
}

/// A line along the front of the bed, so the nozzle is full when the piece begins. A Klipper printer does its own in `PRINT_START`, and a bed too small for it gets none.
fn purge(w: &mut Writer, s: &CalibrationSettings, feed: f64) -> Result<(), GcodeError> {
    let volume = w.volume_mm();
    if w.dialect() == Dialect::Klipper || volume[0] < PURGE_X + PURGE_MM + 10.0 || volume[1] < 100.0
    {
        return Ok(());
    }
    w.comment("purge line")?;
    approach(w, (PURGE_X, PURGE_Y), s.layer_mm, volume[2])?;
    w.linear_move(
        Some(PURGE_X + PURGE_MM),
        Some(PURGE_Y),
        None,
        Some(PURGE_MM * s.e_per_mm()),
        Some(feed),
    )
}

/// The header and the heating.
fn start(
    w: &mut Writer,
    s: &CalibrationSettings,
    kind: Kind,
    nozzle_c: f64,
) -> Result<(), GcodeError> {
    w.header("PHOENIX-3DP", env!("CARGO_PKG_VERSION"), "");
    w.comment(&format!("calibration: {}", kind.name()))?;
    w.preamble(&JobParams {
        nozzle_c,
        bed_c: s.bed_c,
        chamber_c: None,
        fan_pct: s.fan_pct,
        estimated_minutes: None,
    })
}

/// Writes a calibration for a printer of a dialect with the limits and the volume of its model.
pub fn generate(
    kind: Kind,
    sweep: &Sweep,
    s: &CalibrationSettings,
    dialect: Dialect,
    limits: TempLimits,
    volume_mm: [f64; 3],
) -> Result<Calibration, GcodeError> {
    s.validate()?;
    let values = sweep.values()?;
    for v in &values {
        let wrong = match kind {
            Kind::TemperatureTower => !(MIN_EXTRUDE_C..=limits.nozzle_c).contains(v),
            Kind::PressureAdvance => !(0.0..=2.0).contains(v),
            Kind::Retraction => !(0.0..=s.max_retract_mm).contains(v),
            Kind::MaxFlow => !(*v > 0.0 && *v <= s.max_flow_mm3_s),
            Kind::Flow => !(0.8..=1.2).contains(v),
            Kind::FirstLayer => v.fract() != 0.0 || !(1.0..=5.0).contains(v),
            Kind::Acceleration => !(100.0..=s.max_accel_mm_s2).contains(v),
            Kind::Fan => !(0.0..=100.0).contains(v),
        };
        if wrong {
            return Err(GcodeError::Value(format!(
                "the value {} is not allowed for {} ({})",
                num(*v),
                kind.name(),
                kind.unit()
            )));
        }
    }
    let mut w = Writer::new(dialect, limits, volume_mm)?;
    let first_nozzle = if kind == Kind::TemperatureTower {
        values[0]
    } else {
        s.nozzle_c
    };
    start(&mut w, s, kind, first_nozzle)?;
    let feed = s.speed_mm_s * 60.0;
    let first_feed = s.speed_mm_s.min(FIRST_LAYER_MM_S) * 60.0;
    let (cx, cy) = (volume_mm[0] / 2.0, volume_mm[1] / 2.0);
    purge(&mut w, s, first_feed)?;
    let layers = match kind {
        Kind::FirstLayer => first_layer(&mut w, s, values[0] as u32, (cx, cy), first_feed)?,
        Kind::Flow => flow_boxes(&mut w, s, sweep, &values, (cx, cy), feed, first_feed)?,
        _ => tower(&mut w, s, kind, sweep, &values, (cx, cy), feed, first_feed)?,
    };
    // the nozzle leaves the piece upwards before it goes anywhere
    let top = s.layer_mm * f64::from(layers);
    w.linear_move(
        None,
        None,
        Some((top + END_LIFT_MM).min(volume_mm[2])),
        None,
        Some(1000.0),
    )?;
    travel(&mut w, (cx, volume_mm[1] - PARK_MARGIN_MM))?;
    // the last step of these two stays in the printer until it is restarted: it is left at the lowest value that was tried
    let lowest = values.iter().copied().fold(f64::INFINITY, f64::min);
    match kind {
        Kind::PressureAdvance => {
            w.comment("pressure advance left at the lowest value tried")?;
            w.set_pressure_advance(lowest)?;
        }
        Kind::Acceleration => {
            w.comment("acceleration left at the lowest value tried")?;
            w.set_acceleration(lowest)?;
        }
        _ => {}
    }
    w.end_safe()?;
    Ok(Calibration {
        kind,
        values,
        layers,
        gcode: w.finish()?,
    })
}

/// The towers: one wall that grows layer by layer (two posts for the retraction), the setting changing at the first layer of each step.
#[allow(clippy::too_many_arguments)]
fn tower(
    w: &mut Writer,
    s: &CalibrationSettings,
    kind: Kind,
    sweep: &Sweep,
    values: &[f64],
    centre: (f64, f64),
    feed: f64,
    first_feed: f64,
) -> Result<u32, GcodeError> {
    let z_max = w.volume_mm()[2];
    let width = s.line_width_mm();
    let e_mm = s.e_per_mm();
    let total = sweep.steps * sweep.layers_per_step;
    // where the walls are: one tower in the middle, or two posts with 20 mm between them
    let side = if kind == Kind::Retraction {
        (s.tower_mm * 0.4).max(6.0)
    } else {
        s.tower_mm
    };
    let origins: Vec<(f64, f64)> = if kind == Kind::Retraction {
        vec![
            (centre.0 - 10.0 - side, centre.1 - side / 2.0),
            (centre.0 + 10.0, centre.1 - side / 2.0),
        ]
    } else {
        vec![(centre.0 - side / 2.0, centre.1 - side / 2.0)]
    };
    let mut retract = 0.0;
    let mut wall_feed = feed;
    let mut fan = None;
    for layer in 0..total {
        let step = (layer / sweep.layers_per_step) as usize;
        let z = s.layer_mm * f64::from(layer + 1);
        w.layer(layer, z)?;
        if layer > 0 {
            w.linear_move(None, None, Some(z), None, Some(1000.0))?;
        }
        if layer.is_multiple_of(sweep.layers_per_step) {
            let v = values[step];
            w.comment(&format!(
                "step {} of {}: {} {}",
                step + 1,
                sweep.steps,
                num(v),
                kind.unit()
            ))?;
            match kind {
                Kind::TemperatureTower if step > 0 && v < values[step - 1] => {
                    w.cool_nozzle_to(v)?;
                }
                Kind::TemperatureTower => w.set_nozzle(v, true)?,
                Kind::PressureAdvance => w.set_pressure_advance(v)?,
                Kind::Retraction => retract = v,
                Kind::MaxFlow => wall_feed = v / (width * s.layer_mm) * 60.0,
                Kind::Acceleration => w.set_acceleration(v)?,
                Kind::Fan => fan = Some(v),
                Kind::Flow | Kind::FirstLayer => {}
            }
        }
        // the first layer is printed with no fan; the tower of the fan then keeps to its own steps
        if kind == Kind::Fan {
            if let Some(v) = fan.filter(|_| layer > 0) {
                if layer == 1 || layer.is_multiple_of(sweep.layers_per_step) {
                    w.set_fan(v)?;
                }
            }
        } else if layer == 1 {
            w.set_fan(s.fan_pct)?;
        }
        let this_feed = if layer == 0 {
            wall_feed.min(first_feed)
        } else {
            wall_feed
        };
        for (i, o) in origins.iter().enumerate() {
            if layer == 0 && i == 0 {
                approach(w, *o, z, z_max)?;
            } else if kind == Kind::Retraction {
                hop_travel(w, *o, retract, z, z_max)?;
            } else {
                travel(w, *o)?;
            }
            wall(w, *o, side, e_mm, this_feed)?;
        }
    }
    Ok(total)
}

/// A row of boxes, each with its own flow factor: the filament that goes in is the usual amount times the factor.
fn flow_boxes(
    w: &mut Writer,
    s: &CalibrationSettings,
    sweep: &Sweep,
    values: &[f64],
    centre: (f64, f64),
    feed: f64,
    first_feed: f64,
) -> Result<u32, GcodeError> {
    let z_max = w.volume_mm()[2];
    let e_mm = s.e_per_mm();
    let side = (s.tower_mm * 0.5).max(8.0);
    let gap = 6.0;
    let count = f64::from(sweep.steps);
    let row = count * side + (count - 1.0) * gap;
    let x0 = centre.0 - row / 2.0;
    // all the boxes grow together, a layer at a time: the head never has to come down beside a finished one
    for layer in 0..sweep.layers_per_step {
        let z = s.layer_mm * f64::from(layer + 1);
        w.layer(layer, z)?;
        if layer > 0 {
            w.linear_move(None, None, Some(z), None, Some(1000.0))?;
        }
        if layer == 1 {
            w.set_fan(s.fan_pct)?;
        }
        let f = if layer == 0 {
            feed.min(first_feed)
        } else {
            feed
        };
        for (i, factor) in values.iter().enumerate() {
            let o = (x0 + (i as f64) * (side + gap), centre.1 - side / 2.0);
            if layer == 0 {
                w.comment(&format!(
                    "box {} of {}: flow factor {}",
                    i + 1,
                    sweep.steps,
                    num(*factor)
                ))?;
            }
            if layer == 0 && i == 0 {
                approach(w, o, z, z_max)?;
            } else {
                lift_travel(w, o, 1.0, z, z, z_max)?;
            }
            wall(w, o, side, e_mm * factor, f)?;
        }
    }
    Ok(sweep.layers_per_step)
}

/// One layer of filled squares in a grid of `n` by `n`, to look at the level of the bed and the first layer.
fn first_layer(
    w: &mut Writer,
    s: &CalibrationSettings,
    n: u32,
    centre: (f64, f64),
    feed: f64,
) -> Result<u32, GcodeError> {
    let z_max = w.volume_mm()[2];
    let side = s.tower_mm;
    let gap = 10.0;
    let width = s.line_width_mm();
    let e_mm = s.e_per_mm();
    let count = f64::from(n);
    let total = count * side + (count - 1.0) * gap;
    let (x0, y0) = (centre.0 - total / 2.0, centre.1 - total / 2.0);
    let lines = (side / width).floor() as u32;
    let z = s.layer_mm;
    w.layer(0, z)?;
    let mut first = true;
    for row in 0..n {
        for col in 0..n {
            let ox = x0 + f64::from(col) * (side + gap);
            let oy = y0 + f64::from(row) * (side + gap);
            if first {
                approach(w, (ox, oy + 0.5 * width), z, z_max)?;
            } else {
                hop_travel(w, (ox, oy + 0.5 * width), 1.0, z, z_max)?;
            }
            first = false;
            for i in 0..lines {
                let y = oy + (f64::from(i) + 0.5) * width;
                let (from, to) = if i.is_multiple_of(2) {
                    (ox, ox + side)
                } else {
                    (ox + side, ox)
                };
                if i > 0 {
                    // the short step from one line to the next
                    w.linear_move(Some(from), Some(y), None, None, Some(feed))?;
                }
                w.linear_move(Some(to), Some(y), None, Some(side * e_mm), Some(feed))?;
            }
        }
    }
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::check_program;

    const L: TempLimits = TempLimits {
        nozzle_c: 300.0,
        bed_c: 100.0,
        chamber_c: None,
    };
    const VOL: [f64; 3] = [250.0, 250.0, 250.0];

    fn make(kind: Kind, dialect: Dialect) -> Calibration {
        let s = CalibrationSettings::default();
        generate(kind, &default_sweep(kind, &s), &s, dialect, L, VOL).unwrap()
    }

    /// The filament of the purge line.
    fn purged() -> f64 {
        PURGE_MM * CalibrationSettings::default().e_per_mm()
    }

    /// The sum of the filament that the lines push forward.
    fn pushed(text: &str) -> f64 {
        text.lines()
            .filter(|l| l.starts_with("G1 "))
            .flat_map(|l| l.split_whitespace())
            .filter_map(|w| w.strip_prefix('E'))
            .filter_map(|v| v.parse::<f64>().ok())
            .filter(|e| *e > 0.0)
            .sum()
    }

    #[test]
    fn every_calibration_is_written_for_every_dialect_and_passes_the_checker() {
        for kind in Kind::ALL {
            for dialect in [
                Dialect::Marlin,
                Dialect::Klipper,
                Dialect::Rrf,
                Dialect::Bambu,
            ] {
                let c = make(kind, dialect);
                assert!(c.gcode.lines().count() > 20, "{kind:?} {dialect:?}");
                assert!(c.layers >= 1);
                assert!(
                    check_program(&c.gcode, &L).is_empty(),
                    "{kind:?} {dialect:?}: {:?}",
                    check_program(&c.gcode, &L)
                );
                assert!(c.gcode.contains("calibration: "), "{kind:?}");
            }
        }
    }

    #[test]
    fn a_calibration_purges_approaches_from_above_and_leaves_the_piece_upwards() {
        let c = make(Kind::Acceleration, Dialect::Marlin);
        let lines: Vec<&str> = c.gcode.lines().collect();
        let purge = lines.iter().position(|l| *l == "; purge line").unwrap();
        assert_eq!(lines[purge + 1], "G1 Z5 F1000");
        assert!(c.gcode.contains("G1 X115 Y115 F6000\nG1 Z0.2 F1000\n"));
        // 75 layers of 0.2 mm: the piece is 15 mm high
        assert!(c.gcode.contains("G1 Z25 F1000\nG1 X125 Y245 F6000\n"));
        let end = c.gcode.rfind("M204 S").unwrap();
        assert!(c.gcode[end..].starts_with("M204 S1000\n"));
        let pa = make(Kind::PressureAdvance, Dialect::Marlin);
        let end = pa.gcode.rfind("M900 K").unwrap();
        assert!(pa.gcode[end..].starts_with("M900 K0\n"));
        assert!(!make(Kind::Fan, Dialect::Klipper)
            .gcode
            .contains("; purge line"));
    }

    #[test]
    fn a_resin_printer_is_refused() {
        let s = CalibrationSettings::default();
        let k = Kind::TemperatureTower;
        let e = generate(k, &default_sweep(k, &s), &s, Dialect::Msla, L, VOL);
        assert!(matches!(e, Err(GcodeError::Dialect(_))));
    }

    #[test]
    fn the_temperature_tower_changes_the_nozzle_at_each_step() {
        let c = make(Kind::TemperatureTower, Dialect::Marlin);
        assert_eq!(c.values, [210.0, 205.0, 200.0, 195.0, 190.0]);
        assert_eq!(c.layers, 100);
        // the first step heats, the others cool down to their temperature
        for code in [
            "M109 S210",
            "M109 R205",
            "M109 R200",
            "M109 R195",
            "M109 R190",
        ] {
            assert!(c.gcode.contains(&format!("{code}\n")), "{code}");
        }
        // the first heating is the one of the first step
        let first = c.gcode.lines().find(|l| l.starts_with("M109")).unwrap();
        assert_eq!(first, "M109 S210");
        // the walls: 100 layers of 4 sides of 20 mm
        let s = CalibrationSettings::default();
        let want = 100.0 * 4.0 * 20.0 * s.e_per_mm();
        let got = pushed(&c.gcode) - purged();
        assert!((got - want).abs() < want * 0.02, "{got} {want}");
    }

    #[test]
    fn the_pressure_advance_tower_uses_the_command_of_the_firmware() {
        let k = make(Kind::PressureAdvance, Dialect::Klipper);
        assert!(k.gcode.contains("SET_PRESSURE_ADVANCE ADVANCE=0.02\n"));
        assert!(k.gcode.contains("SET_PRESSURE_ADVANCE ADVANCE=0.08\n"));
        let m = make(Kind::PressureAdvance, Dialect::Marlin);
        assert!(m.gcode.contains("M900 K0.04\n"));
        let r = make(Kind::PressureAdvance, Dialect::Rrf);
        assert!(r.gcode.contains("M572 D0 S0.06\n"));
    }

    #[test]
    fn the_retraction_posts_retract_and_hop_at_every_travel() {
        let c = make(Kind::Retraction, Dialect::Marlin);
        assert_eq!(c.values, [0.0, 0.5, 1.0, 1.5, 2.0]);
        // from the second step on, every layer retracts twice by the length of its step
        assert!(c.gcode.contains("G1 E-0.5 F2400\n"));
        assert!(c.gcode.contains("G1 E-2 F2400\n"));
        assert!(c.gcode.contains("G1 E2 F2400\n"));
        let retractions = c.gcode.lines().filter(|l| *l == "G1 E-2 F2400").count();
        assert_eq!(retractions, 20, "two a layer for ten layers");
        // the nozzle lifts above the layer for the travel
        assert!(c.gcode.contains("G1 Z0.6 F1000\n"));
    }

    #[test]
    fn the_flow_tower_runs_faster_at_each_step() {
        let c = make(Kind::MaxFlow, Dialect::Marlin);
        assert_eq!(c.values, [4.0, 6.0, 8.0, 10.0, 12.0]);
        // 12 mm3/s through a line of 0.48 by 0.2 mm is 125 mm/s
        assert!(c.gcode.contains(" F7500\n"));
        // 4 mm3/s is 41.7 mm/s
        assert!(c.gcode.contains(" F2500\n"));
    }

    #[test]
    fn the_boxes_of_the_flow_test_get_the_filament_of_their_factor() {
        let c = make(Kind::Flow, Dialect::Marlin);
        assert_eq!(c.values.len(), 5);
        let s = CalibrationSettings::default();
        let side = 10.0;
        let want: f64 = c
            .values
            .iter()
            .map(|f| 8.0 * 4.0 * side * s.e_per_mm() * f)
            .sum();
        let got = pushed(&c.gcode) - purged();
        // the filament that goes back in after a retraction is also pushed forward: before every box of every layer but the very first
        let back: f64 = (5.0 * 8.0 - 1.0) * 1.0;
        assert!(
            (got - back - want).abs() < want * 0.02,
            "{got} {back} {want}"
        );
    }

    #[test]
    fn tall_flow_boxes_grow_together_and_no_travel_goes_below_what_is_printed() {
        let s = CalibrationSettings::default();
        let sweep = Sweep {
            start: 0.9,
            end: 1.1,
            steps: 5,
            layers_per_step: 200,
        };
        let c = generate(Kind::Flow, &sweep, &s, Dialect::Marlin, L, VOL).unwrap();
        let (mut z, mut printed) = (0.0_f64, 0.0_f64);
        for line in c.gcode.lines().filter(|l| l.starts_with("G1 ")) {
            let word = |letter: char| {
                line.split_whitespace()
                    .find_map(|w| w.strip_prefix(letter)?.parse::<f64>().ok())
            };
            z = word('Z').unwrap_or(z);
            if word('X').is_some() {
                assert!(
                    z >= printed - 1e-9,
                    "{line} at {z}, printed up to {printed}"
                );
                if word('E').is_some_and(|e| e > 0.0) {
                    printed = printed.max(z);
                }
            }
        }
        assert!(printed > 39.0, "{printed}");
    }

    #[test]
    fn a_marlin_tower_that_cools_waits_for_each_fall() {
        let c = make(Kind::TemperatureTower, Dialect::Marlin);
        let waits: Vec<&str> = c
            .gcode
            .lines()
            .filter(|l| l.starts_with("M109 R"))
            .collect();
        assert_eq!(waits, ["M109 R205", "M109 R200", "M109 R195", "M109 R190"]);
    }

    #[test]
    fn the_first_layer_is_one_layer_of_squares_inside_the_bed() {
        let c = make(Kind::FirstLayer, Dialect::Marlin);
        assert_eq!(c.layers, 1);
        assert_eq!(c.gcode.matches(";LAYER:").count(), 1);
        // 9 squares of 20 by 20 mm: the lines are 0.48 mm apart
        let s = CalibrationSettings::default();
        let lines = (20.0 / s.line_width_mm()).floor();
        let want = 9.0 * lines * 20.0 * s.e_per_mm();
        let got = pushed(&c.gcode) - purged();
        // the first square has no retraction; each of the other eight gives back one millimetre
        assert!((got - 8.0 - want).abs() < want * 0.02, "{got} {want}");
    }

    #[test]
    fn what_is_not_allowed_is_refused_and_nothing_is_written() {
        let s = CalibrationSettings::default();
        let run = |kind: Kind, sweep: Sweep, s: &CalibrationSettings, vol: [f64; 3]| {
            generate(kind, &sweep, s, Dialect::Marlin, L, vol)
        };
        let sw = |start: f64, end: f64, steps: u32, lps: u32| Sweep {
            start,
            end,
            steps,
            layers_per_step: lps,
        };
        let t = Kind::TemperatureTower;
        assert!(
            run(t, sw(310.0, 200.0, 3, 5), &s, VOL).is_err(),
            "above the limit"
        );
        assert!(
            run(t, sw(200.0, 100.0, 3, 5), &s, VOL).is_err(),
            "cold extrusion"
        );
        assert!(run(t, sw(f64::NAN, 200.0, 3, 5), &s, VOL).is_err());
        assert!(run(t, sw(200.0, 190.0, 0, 5), &s, VOL).is_err());
        assert!(run(t, sw(200.0, 190.0, 21, 5), &s, VOL).is_err());
        assert!(
            run(t, sw(200.0, 190.0, 20, 150), &s, VOL).is_err(),
            "too many layers"
        );
        assert!(run(Kind::Retraction, sw(0.0, 7.0, 3, 5), &s, VOL).is_err());
        assert!(run(Kind::MaxFlow, sw(4.0, 13.0, 3, 5), &s, VOL).is_err());
        assert!(run(Kind::Flow, sw(0.5, 1.0, 3, 5), &s, VOL).is_err());
        assert!(run(Kind::PressureAdvance, sw(0.0, 3.0, 3, 5), &s, VOL).is_err());
        assert!(run(Kind::FirstLayer, sw(2.5, 2.5, 1, 1), &s, VOL).is_err());
        assert!(run(Kind::FirstLayer, sw(6.0, 6.0, 1, 1), &s, VOL).is_err());
        // a bed that is too small for the piece, and a printer that is too low for the tower
        assert!(run(t, default_sweep(t, &s), &s, [15.0, 15.0, 250.0]).is_err());
        assert!(run(t, default_sweep(t, &s), &s, [250.0, 250.0, 10.0]).is_err());
        let thick = CalibrationSettings {
            layer_mm: 0.4,
            ..CalibrationSettings::default()
        };
        assert!(run(t, default_sweep(t, &thick), &thick, VOL).is_err());
    }

    #[test]
    fn a_sweep_goes_in_equal_steps() {
        let s = Sweep {
            start: 1.0,
            end: 2.0,
            steps: 5,
            layers_per_step: 1,
        };
        assert_eq!(s.values().unwrap(), [1.0, 1.25, 1.5, 1.75, 2.0]);
        let one = Sweep { steps: 1, ..s };
        assert_eq!(one.values().unwrap(), [1.0]);
        let down = Sweep {
            start: 2.0,
            end: 1.0,
            steps: 3,
            layers_per_step: 1,
        };
        assert_eq!(down.values().unwrap(), [2.0, 1.5, 1.0]);
    }

    #[test]
    fn the_names_of_the_kinds_round_trip() {
        for k in Kind::ALL {
            assert_eq!(Kind::from_name(k.name()), Some(k));
            assert!(!k.unit().is_empty());
        }
        assert_eq!(Kind::from_name(" Max-Flow "), Some(Kind::MaxFlow));
        assert_eq!(Kind::from_name("benchy"), None);
    }

    #[test]
    fn the_settings_are_read_checked_and_written_back() {
        let mut s = CalibrationSettings::default();
        assert_eq!(s.set("lang", "en"), Ok(false));
        assert_eq!(s.set("calibration_nozzle_c", "215"), Ok(true));
        assert_eq!(s.set("calibration_max_flow_mm3_s", "9.5"), Ok(true));
        assert_eq!(s.nozzle_c, 215.0);
        for (k, v) in [
            ("calibration_nozzle_c", "100"),
            ("calibration_nozzle_c", "hot"),
            ("calibration_fan_pct", "101"),
            ("calibration_speed_mm_s", "NaN"),
            ("calibration_nothing", "1"),
        ] {
            assert!(s.set(k, v).is_err(), "{k} = {v}");
        }
        let mut back = CalibrationSettings::default();
        for line in s.to_text().lines() {
            let (k, v) = line.split_once(" = ").unwrap();
            assert_eq!(back.set(k, v), Ok(true), "{line}");
        }
        assert_eq!(back, s);
        assert!(s.validate().is_ok());
    }

    #[test]
    fn the_defaults_are_careful() {
        let s = CalibrationSettings::default();
        assert!(s.nozzle_c <= 210.0 && s.bed_c <= 60.0 && s.speed_mm_s <= 40.0);
        assert!(s.max_flow_mm3_s <= 12.0 && s.max_retract_mm <= 6.0);
        assert!(s.e_per_mm() > 0.0 && s.e_per_mm() < 0.1);
    }
}
