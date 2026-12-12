// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/bambu_orders.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The orders of the direct link to a Bambu Lab printer, and the gate every one of them goes through. Stop, pause and the light are always allowed. Everything that heats, moves
//! the machine, pushes filament or starts a job belongs to a group that is **switched off** until the person switches it on, has to be confirmed each time, and is checked against
//! what the printer last reported: nothing moves while a job is under way or while the state is unknown, filament is not pushed through a cold nozzle, and a figure over a limit is
//! refused, never cut down.
//!
//! The shape of the messages is the public description of the local protocol. They have been tried against a simulated printer only.

use crate::bambu::control_payload;
use crate::bambu_report::BambuState;
use crate::error::LinkError;
use crate::types::JobState;
use p3dp_core::json::Value;

/// An axis of the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub fn letter(self) -> char {
        match self {
            Axis::X => 'X',
            Axis::Y => 'Y',
            Axis::Z => 'Z',
        }
    }

    /// The speed of a move of this axis, in millimetres a minute.
    fn feed(self) -> u32 {
        match self {
            Axis::X | Axis::Y => 3000,
            Axis::Z => 600,
        }
    }
}

/// One order to the printer.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    Stop,
    Pause,
    Resume,
    /// The light of the chamber, on or off.
    Light(bool),
    /// Takes every axis home.
    Home,
    /// Moves one axis by a distance, in millimetres.
    Move {
        axis: Axis,
        mm: f64,
    },
    /// Pushes filament (a negative length pulls it back), in millimetres.
    Extrude {
        mm: f64,
    },
    /// The target of the nozzle, in degrees (0: off).
    Nozzle(u16),
    /// The target of the bed, in degrees (0: off).
    Bed(u16),
    /// The fan of the part, in percent.
    PartFan(u8),
    /// Starts a G-code file that is already on the printer.
    StartFile(String),
}

/// The switch an order belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Always allowed and never asked about: stop, pause and the light.
    Free,
    /// Temperatures and the fan.
    Heat,
    /// Moving the axes.
    Motion,
    /// Pushing or pulling filament.
    Extrusion,
    /// Starting or resuming a job.
    Job,
}

impl Order {
    pub fn group(&self) -> Group {
        match self {
            Order::Stop | Order::Pause | Order::Light(_) => Group::Free,
            Order::Nozzle(_) | Order::Bed(_) | Order::PartFan(_) => Group::Heat,
            Order::Home | Order::Move { .. } => Group::Motion,
            Order::Extrude { .. } => Group::Extrusion,
            Order::Resume | Order::StartFile(_) => Group::Job,
        }
    }

    /// Whether a person has to say yes before it is sent.
    pub fn needs_confirmation(&self) -> bool {
        self.group() != Group::Free
    }

    /// The order in a few plain words, for the confirmation and the log; the same in every language.
    pub fn short(&self) -> String {
        match self {
            Order::Stop => "stop".to_string(),
            Order::Pause => "pause".to_string(),
            Order::Resume => "resume".to_string(),
            Order::Light(on) => format!("light {}", if *on { "on" } else { "off" }),
            Order::Home => "G28".to_string(),
            Order::Move { axis, mm } => format!("{} {mm:+} mm", axis.letter()),
            Order::Extrude { mm } => format!("E {mm:+} mm"),
            Order::Nozzle(c) => format!("M104 S{c}"),
            Order::Bed(c) => format!("M140 S{c}"),
            Order::PartFan(p) => format!("fan {p} %"),
            Order::StartFile(f) => f.clone(),
        }
    }
}

/// Which groups of orders the person switched on. All are off by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Switches {
    pub heat: bool,
    pub motion: bool,
    pub extrusion: bool,
    pub job: bool,
}

impl Switches {
    pub fn allows(&self, group: Group) -> bool {
        match group {
            Group::Free => true,
            Group::Heat => self.heat,
            Group::Motion => self.motion,
            Group::Extrusion => self.extrusion,
            Group::Job => self.job,
        }
    }
}

/// The limits of the orders.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrderLimits {
    /// The longest single move, in millimetres.
    pub max_move_mm: f64,
    /// The longest single push or pull of filament, in millimetres.
    pub max_extrude_mm: f64,
    pub max_nozzle_c: u16,
    pub max_bed_c: u16,
    /// Filament is moved only when the nozzle reports at least this temperature.
    pub min_extrude_c: u16,
}

impl Default for OrderLimits {
    fn default() -> OrderLimits {
        OrderLimits {
            max_move_mm: 10.0,
            max_extrude_mm: 10.0,
            max_nozzle_c: 260,
            max_bed_c: 80,
            min_extrude_c: 170,
        }
    }
}

/// Why an order was not sent.
#[derive(Debug, Clone, PartialEq)]
pub enum Refusal {
    /// The switch of its group is off.
    SwitchedOff(Group),
    /// The person did not say yes.
    NotConfirmed,
    /// There is no link to the printer.
    NotConnected,
    /// The printer has not said what it is doing.
    UnknownState,
    /// A job is under way (or paused).
    Busy,
    /// There is no paused job to resume.
    NotPaused,
    /// The distance or the length is zero, not a number or over the limit.
    TooFar { max_mm: f64 },
    /// The temperature is over the limit.
    TooHot { max_c: u16 },
    /// The nozzle is colder than filament needs.
    TooCold { min_c: u16 },
    /// A fan over 100 percent.
    BadFan,
    /// Not the path of a G-code file that can be sent.
    BadFile,
}

impl Refusal {
    /// The stable code of the refusal.
    pub fn code(&self) -> &'static str {
        match self {
            Refusal::SwitchedOff(_) => "bambu-order-switched-off",
            Refusal::NotConfirmed => "bambu-order-not-confirmed",
            Refusal::NotConnected => "bambu-order-not-connected",
            Refusal::UnknownState => "bambu-order-unknown-state",
            Refusal::Busy => "bambu-order-busy",
            Refusal::NotPaused => "bambu-order-not-paused",
            Refusal::TooFar { .. } => "bambu-order-too-far",
            Refusal::TooHot { .. } => "bambu-order-too-hot",
            Refusal::TooCold { .. } => "bambu-order-too-cold",
            Refusal::BadFan => "bambu-order-bad-fan",
            Refusal::BadFile => "bambu-order-bad-file",
        }
    }
}

/// Whether a text is the path of a G-code file on the printer that may be put in a message: it begins with `/`, ends with `.gcode`, has no `..` and only plain characters.
pub fn valid_print_path(path: &str) -> bool {
    path.starts_with('/')
        && path.len() <= 200
        && path.to_ascii_lowercase().ends_with(".gcode")
        && !path.contains("..")
        && !path.contains("//")
        && path
            .chars()
            .all(|c| c.is_alphanumeric() || " ._-/()+,".contains(c))
}

fn length_ok(mm: f64, max: f64) -> bool {
    mm.is_finite() && mm != 0.0 && mm.abs() <= max
}

/// The gate: whether an order may be sent with these switches and limits to a printer that last reported `state`. It does not ask about the confirmation (the caller does).
pub fn check(
    order: &Order,
    switches: &Switches,
    limits: &OrderLimits,
    state: &BambuState,
) -> Result<(), Refusal> {
    let group = order.group();
    if !switches.allows(group) {
        return Err(Refusal::SwitchedOff(group));
    }
    let idle = || match state.state {
        None => Err(Refusal::UnknownState),
        Some(JobState::Idle | JobState::Finished | JobState::Failed) => Ok(()),
        Some(_) => Err(Refusal::Busy),
    };
    match order {
        Order::Stop | Order::Pause | Order::Light(_) => Ok(()),
        Order::Resume => match state.state {
            None => Err(Refusal::UnknownState),
            Some(JobState::Paused) => Ok(()),
            Some(_) => Err(Refusal::NotPaused),
        },
        Order::Home => idle(),
        Order::Move { mm, .. } => {
            if !length_ok(*mm, limits.max_move_mm) {
                return Err(Refusal::TooFar {
                    max_mm: limits.max_move_mm,
                });
            }
            idle()
        }
        Order::Extrude { mm } => {
            if !length_ok(*mm, limits.max_extrude_mm) {
                return Err(Refusal::TooFar {
                    max_mm: limits.max_extrude_mm,
                });
            }
            idle()?;
            match state.nozzle.actual {
                Some(t) if t >= f64::from(limits.min_extrude_c) => Ok(()),
                _ => Err(Refusal::TooCold {
                    min_c: limits.min_extrude_c,
                }),
            }
        }
        Order::Nozzle(c) => {
            if *c > limits.max_nozzle_c {
                return Err(Refusal::TooHot {
                    max_c: limits.max_nozzle_c,
                });
            }
            idle()
        }
        Order::Bed(c) => {
            if *c > limits.max_bed_c {
                return Err(Refusal::TooHot {
                    max_c: limits.max_bed_c,
                });
            }
            idle()
        }
        Order::PartFan(p) => {
            if *p > 100 {
                return Err(Refusal::BadFan);
            }
            idle()
        }
        Order::StartFile(path) => {
            if !valid_print_path(path) {
                return Err(Refusal::BadFile);
            }
            idle()
        }
    }
}

fn text(s: impl Into<String>) -> Value {
    Value::Str(s.into())
}

fn gcode_line(sequence: u32, program: String) -> String {
    Value::object(vec![(
        "print",
        Value::object(vec![
            ("sequence_id", text(sequence.to_string())),
            ("command", text("gcode_line")),
            ("param", text(program)),
        ]),
    )])
    .to_json()
}

/// The message of an order, as it is published on the request topic. The values are taken as they are: `check` comes first.
pub fn payload(sequence: u32, order: &Order) -> Result<String, LinkError> {
    Ok(match order {
        Order::Stop => control_payload(sequence, "stop")?,
        Order::Pause => control_payload(sequence, "pause")?,
        Order::Resume => control_payload(sequence, "resume")?,
        Order::Light(on) => Value::object(vec![(
            "system",
            Value::object(vec![
                ("sequence_id", text(sequence.to_string())),
                ("command", text("ledctrl")),
                ("led_node", text("chamber_light")),
                ("led_mode", text(if *on { "on" } else { "off" })),
                ("led_on_time", Value::Num(500.0)),
                ("led_off_time", Value::Num(500.0)),
                ("loop_times", Value::Num(0.0)),
                ("interval_time", Value::Num(0.0)),
            ]),
        )])
        .to_json(),
        Order::Home => gcode_line(sequence, "G28\n".to_string()),
        Order::Move { axis, mm } => gcode_line(
            sequence,
            format!("G91\nG1 {}{mm:.2} F{}\nG90\n", axis.letter(), axis.feed()),
        ),
        Order::Extrude { mm } => gcode_line(sequence, format!("M83\nG1 E{mm:.2} F300\nM82\n")),
        Order::Nozzle(c) => gcode_line(sequence, format!("M104 S{c}\n")),
        Order::Bed(c) => gcode_line(sequence, format!("M140 S{c}\n")),
        Order::PartFan(p) => {
            let pwm = (u32::from(*p.min(&100)) * 255 + 50) / 100;
            gcode_line(sequence, format!("M106 P1 S{pwm}\n"))
        }
        Order::StartFile(path) => {
            if !valid_print_path(path) {
                return Err(LinkError::Invalid(
                    "the path of the file to print is not one that can be sent".to_string(),
                ));
            }
            Value::object(vec![(
                "print",
                Value::object(vec![
                    ("sequence_id", text(sequence.to_string())),
                    ("command", text("gcode_file")),
                    ("param", text(path.clone())),
                ]),
            )])
            .to_json()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3dp_core::json;

    fn all_on() -> Switches {
        Switches {
            heat: true,
            motion: true,
            extrusion: true,
            job: true,
        }
    }

    fn state(s: Option<JobState>, nozzle: f64) -> BambuState {
        let mut b = BambuState::new();
        b.state = s;
        b.nozzle.actual = Some(nozzle);
        b
    }

    fn risky() -> Vec<Order> {
        vec![
            Order::Resume,
            Order::Home,
            Order::Move {
                axis: Axis::X,
                mm: 5.0,
            },
            Order::Extrude { mm: 5.0 },
            Order::Nozzle(200),
            Order::Bed(60),
            Order::PartFan(40),
            Order::StartFile("/cache/cube.gcode".to_string()),
        ]
    }

    #[test]
    fn everything_that_heats_moves_extrudes_or_starts_is_off_by_default_and_asks() {
        let off = Switches::default();
        for o in risky() {
            assert!(o.needs_confirmation(), "{o:?}");
            let e = check(
                &o,
                &off,
                &OrderLimits::default(),
                &state(Some(JobState::Idle), 220.0),
            )
            .unwrap_err();
            assert_eq!(e, Refusal::SwitchedOff(o.group()), "{o:?}");
        }
        // stop, pause and the light need no switch, no question and no known state
        for o in [Order::Stop, Order::Pause, Order::Light(true)] {
            assert!(!o.needs_confirmation());
            assert!(check(&o, &off, &OrderLimits::default(), &BambuState::new()).is_ok());
        }
    }

    #[test]
    fn one_switch_opens_only_its_own_group() {
        let motion = Switches {
            motion: true,
            ..Switches::default()
        };
        let idle = state(Some(JobState::Idle), 220.0);
        for o in risky() {
            let allowed = check(&o, &motion, &OrderLimits::default(), &idle).is_ok();
            assert_eq!(allowed, o.group() == Group::Motion, "{o:?}");
        }
    }

    #[test]
    fn nothing_moves_while_a_job_is_under_way_or_the_state_is_unknown() {
        for o in risky() {
            let l = OrderLimits::default();
            let unknown = check(&o, &all_on(), &l, &state(None, 220.0));
            assert_eq!(unknown, Err(Refusal::UnknownState), "{o:?}");
            let printing = check(&o, &all_on(), &l, &state(Some(JobState::Printing), 220.0));
            match o {
                Order::Resume => assert_eq!(printing, Err(Refusal::NotPaused)),
                _ => assert_eq!(printing, Err(Refusal::Busy), "{o:?}"),
            }
        }
        let paused = state(Some(JobState::Paused), 220.0);
        assert!(check(&Order::Resume, &all_on(), &OrderLimits::default(), &paused).is_ok());
        assert_eq!(
            check(&Order::Home, &all_on(), &OrderLimits::default(), &paused),
            Err(Refusal::Busy)
        );
    }

    #[test]
    fn a_figure_over_a_limit_is_refused_and_never_cut_down() {
        let l = OrderLimits::default();
        let idle = state(Some(JobState::Idle), 220.0);
        for mm in [0.0, 10.01, -11.0, f64::NAN, f64::INFINITY] {
            let o = Order::Move { axis: Axis::Z, mm };
            assert_eq!(
                check(&o, &all_on(), &l, &idle),
                Err(Refusal::TooFar { max_mm: 10.0 }),
                "{mm}"
            );
            assert!(check(&Order::Extrude { mm }, &all_on(), &l, &idle).is_err());
        }
        assert_eq!(
            check(&Order::Nozzle(261), &all_on(), &l, &idle),
            Err(Refusal::TooHot { max_c: 260 })
        );
        assert_eq!(
            check(&Order::Bed(81), &all_on(), &l, &idle),
            Err(Refusal::TooHot { max_c: 80 })
        );
        assert_eq!(
            check(&Order::PartFan(101), &all_on(), &l, &idle),
            Err(Refusal::BadFan)
        );
        assert!(check(&Order::Nozzle(0), &all_on(), &l, &idle).is_ok());
    }

    #[test]
    fn filament_is_not_pushed_through_a_cold_nozzle() {
        let l = OrderLimits::default();
        let o = Order::Extrude { mm: 5.0 };
        let cold = state(Some(JobState::Idle), 169.0);
        assert_eq!(
            check(&o, &all_on(), &l, &cold),
            Err(Refusal::TooCold { min_c: 170 })
        );
        let mut silent = state(Some(JobState::Idle), 0.0);
        silent.nozzle.actual = None;
        assert!(check(&o, &all_on(), &l, &silent).is_err());
        assert!(check(&o, &all_on(), &l, &state(Some(JobState::Idle), 170.0)).is_ok());
    }

    #[test]
    fn a_path_to_print_is_plain_or_it_is_not_sent() {
        for good in ["/cache/cube.gcode", "/a b (2)+x,y.GCODE", "/x.gcode"] {
            assert!(valid_print_path(good), "{good}");
        }
        for bad in [
            "",
            "cube.gcode",
            "/cube.3mf",
            "/../x.gcode",
            "//x.gcode",
            "/a\"b.gcode",
            "/a\nM112.gcode",
            "/a\\b.gcode",
        ] {
            assert!(!valid_print_path(bad), "{bad:?}");
            assert!(payload(1, &Order::StartFile(bad.to_string())).is_err());
        }
    }

    #[test]
    fn the_messages_say_what_the_protocol_says() {
        let param = |o: Order| {
            let v = json::parse(&payload(3, &o).unwrap()).unwrap();
            assert_eq!(
                v.path(&["print", "sequence_id"]).and_then(Value::as_str),
                Some("3")
            );
            (
                v.path(&["print", "command"])
                    .and_then(Value::as_str)
                    .unwrap()
                    .to_string(),
                v.path(&["print", "param"])
                    .and_then(Value::as_str)
                    .unwrap()
                    .to_string(),
            )
        };
        assert_eq!(param(Order::Home), ("gcode_line".into(), "G28\n".into()));
        assert_eq!(
            param(Order::Move {
                axis: Axis::Z,
                mm: -2.5
            })
            .1,
            "G91\nG1 Z-2.50 F600\nG90\n"
        );
        assert_eq!(
            param(Order::Extrude { mm: 5.0 }).1,
            "M83\nG1 E5.00 F300\nM82\n"
        );
        assert_eq!(param(Order::Nozzle(200)).1, "M104 S200\n");
        assert_eq!(param(Order::Bed(60)).1, "M140 S60\n");
        assert_eq!(param(Order::PartFan(40)).1, "M106 P1 S102\n");
        assert_eq!(
            param(Order::StartFile("/cache/cube.gcode".into())),
            ("gcode_file".into(), "/cache/cube.gcode".into())
        );
        assert_eq!(param(Order::Stop).0, "stop");
        let light = json::parse(&payload(1, &Order::Light(false)).unwrap()).unwrap();
        assert_eq!(
            light.path(&["system", "led_mode"]).and_then(Value::as_str),
            Some("off")
        );
    }
}
