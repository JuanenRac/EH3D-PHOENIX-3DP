// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/lib.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! PHOENIX-3DP link: how the program talks to a printer. A driver turns the normalized commands into the requests of one protocol and the answers into one normalized
//! state. The protocol logic runs over a `HttpTransport`; the tests give it an in-memory simulator of the server instead of a network, so nothing here has spoken to a real printer.
#![forbid(unsafe_code)]

pub mod backoff;
pub mod bambu;
pub mod bambu_camera;
pub mod bambu_feed;
pub mod bambu_ftps;
pub mod bambu_lan;
pub mod bambu_orders;
pub mod bambu_report;
pub mod bambu_session;
pub mod digest;
pub mod driver;
pub mod duet;
pub mod error;
pub mod ftps;
pub mod https;
pub mod live;
pub mod moonraker;
pub mod mqtt;
pub mod octoprint;
pub mod pin;
pub mod prusalink;
pub mod resin_link;
pub mod retry;
pub mod sim;
pub mod sim_other;
pub mod sim_ws;
pub mod sockjs;
pub mod state_map;
pub mod tcp;
pub mod tls;
pub mod transport;
pub mod types;
pub mod ws;

pub use driver::PrinterDriver;
pub use error::LinkError;
pub use tcp::{TcpLimits, TcpTransport};
pub use transport::{HttpRequest, HttpResponse, HttpTransport, Method};
pub use types::{Caps, Command, Family, JobInfo, JobState, PrinterState, Temperature};
