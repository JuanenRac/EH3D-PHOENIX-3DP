// =============================================================================
// EH3D-PHOENIX-3DP - src/bambu_files.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The upload of a file, the list of the files of the printer with their plates and the picture of the camera for the window: each runs in a thread of its own, so the window keeps answering while it lasts, and goes through the same gate
//! as the command `bambu-direct` (the switch, the pinned certificate, the limits and the state of the printer). There is no window in this file. Tried only against a simulated
//! printer.

use crate::bambu_direct::{Connectors, DirectConfig, Problem};
use crate::bambu_directcli::{files_gate, upload_file};
use crate::bambu_words::D;
use crate::i18n::{fill, Lang};
use p3dp_core::{Limits, Secret};
use p3dp_formats::gcode3mf;
use p3dp_link::bambu_camera;
use p3dp_link::bambu_ftps::{self, StorageList};
use p3dp_link::bambu_orders::MAX_PLATE;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

/// A piece of work in a thread of its own.
pub struct Job<T> {
    rx: Receiver<T>,
}

/// Where a job stands.
#[derive(Debug)]
pub enum Progress<T> {
    Running,
    Done(T),
    /// The thread ended with nothing to say, or what it said was already taken.
    Lost,
}

impl<T: Send + 'static> Job<T> {
    pub(crate) fn start(work: impl FnOnce() -> T + Send + 'static) -> Job<T> {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            // nobody may be left to hear it: the window was closed
            let _ = tx.send(work());
        });
        Job { rx }
    }

    /// Looks without waiting.
    pub fn poll(&self) -> Progress<T> {
        match self.rx.try_recv() {
            Ok(done) => Progress::Done(done),
            Err(TryRecvError::Empty) => Progress::Running,
            Err(TryRecvError::Disconnected) => Progress::Lost,
        }
    }
}

/// A file that was written to the printer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uploaded {
    /// Its name on the printer.
    pub name: String,
    /// What to tell the person.
    pub told: String,
    /// For a `.3mf` that could be read, the plates that carry G-code and can be asked to start (empty when it carries none); `None` for any other file.
    pub plates: Option<Vec<u8>>,
    /// Whether the package prints with more than one filament: it is not started from here.
    pub several: bool,
}

/// The plates of the package that was sent that an order can name.
fn plates_of(name: &str, data: &[u8], limits: &Limits) -> Option<Vec<u8>> {
    if !name.to_ascii_lowercase().ends_with(".3mf") {
        return None;
    }
    let numbers = gcode3mf::plate_numbers(data, limits).ok()?;
    Some(
        numbers
            .into_iter()
            .filter_map(|n| u8::try_from(n).ok())
            .filter(|n| (1..=MAX_PLATE).contains(n))
            .collect(),
    )
}

/// Uploads the file `path` of this computer. The person said yes before this is called. The error is the line to show.
pub fn start_upload(
    config: DirectConfig,
    path: String,
    code: Option<Secret>,
    connectors: Connectors,
    limits: Limits,
    lang: Lang,
) -> Job<Result<Uploaded, String>> {
    Job::start(
        move || match upload_file(&config, &path, true, code, &connectors, lang) {
            Ok(sent) => Ok(Uploaded {
                plates: plates_of(&sent.name, &sent.data, &limits),
                several: sent.several,
                name: sent.name,
                told: sent.told,
            }),
            Err(outcome) => Err(outcome
                .err
                .trim_start_matches("error: ")
                .trim_end()
                .to_string()),
        },
    )
}

/// The error of a read of the storage as the line to show.
fn files_failed(e: &p3dp_link::LinkError, lang: Lang) -> String {
    fill(
        D::FilesFailed.tr(lang),
        &[bambu_ftps::error_code(e), &e.to_string()],
    )
}

/// The gate and the address of a read of the storage: the switch `bambu_allow_files_read` first, before the network is touched.
fn files_target(
    config: &DirectConfig,
    code: Option<Secret>,
    lang: Lang,
) -> Result<bambu_ftps::UploadTarget, String> {
    // the person asked by pressing the button, which is the yes of the gate
    files_gate(config, "files", true, lang)
        .map_err(|o| o.err.trim_start_matches("error: ").trim_end().to_string())?;
    config.upload_target(code).map_err(|p| p.text(lang))
}

/// The `.3mf` and `.gcode` files on the printer. Only reads: nothing is written to the printer.
pub fn start_list(
    config: DirectConfig,
    code: Option<Secret>,
    connectors: Connectors,
    lang: Lang,
) -> Job<Result<StorageList, String>> {
    Job::start(move || {
        let target = files_target(&config, code, lang)?;
        bambu_ftps::list(&mut *connectors(), &target, &config.read_limits())
            .map_err(|e| files_failed(&e, lang))
    })
}

/// The plates of a `.3mf` on the printer that carry G-code. The file is brought into memory, looked at and forgotten: nothing is written on either side.
pub fn start_plates(
    config: DirectConfig,
    name: String,
    code: Option<Secret>,
    connectors: Connectors,
    limits: Limits,
    lang: Lang,
) -> Job<Result<(String, Vec<u8>), String>> {
    Job::start(move || {
        let target = files_target(&config, code, lang)?;
        let (data, _) =
            bambu_ftps::download(&mut *connectors(), &target, &name, &config.read_limits())
                .map_err(|e| files_failed(&e, lang))?;
        // a file that is not a readable package has no plate to offer
        let plates = plates_of(&name, &data, &limits).unwrap_or_default();
        Ok((name, plates))
    })
}

/// Takes one picture of the camera (the bytes of a JPEG). Only reads: nothing is written to the printer after the greeting.
pub fn start_picture(
    config: DirectConfig,
    code: Option<Secret>,
    connectors: Connectors,
    lang: Lang,
) -> Job<Result<Vec<u8>, String>> {
    Job::start(move || {
        let target = config.camera_target(code).map_err(|p| p.text(lang))?;
        let patience = Duration::from_secs(config.timeout_s);
        bambu_camera::grab(&mut *connectors(), &target, 1, patience)
            .map_err(|e| {
                fill(
                    D::CameraFailed.tr(lang),
                    &[bambu_camera::error_code(&e), &e.to_string()],
                )
            })?
            .pop()
            .ok_or_else(|| Problem::Unreachable.text(lang))
    })
}

/// The largest width and height of a picture of the camera that is decoded.
#[cfg(feature = "gui")]
pub const MAX_PICTURE_SIDE: usize = 4096;

/// A decoded picture: three bytes for each point, red, green and blue, row after row.
#[cfg(feature = "gui")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

/// Decodes a JPEG of the camera. A damaged one and one larger than `MAX_PICTURE_SIDE` are errors.
#[cfg(feature = "gui")]
pub fn decode_picture(jpeg: &[u8]) -> Result<Picture, String> {
    use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace};
    use zune_jpeg::{zune_core::options::DecoderOptions, JpegDecoder};

    let options = DecoderOptions::default()
        .set_max_width(MAX_PICTURE_SIDE)
        .set_max_height(MAX_PICTURE_SIDE)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(jpeg), options);
    let rgb = decoder.decode().map_err(|e| e.to_string())?;
    let info = decoder.info().ok_or("the picture has no size")?;
    let (width, height) = (usize::from(info.width), usize::from(info.height));
    if width == 0 || height == 0 || rgb.len() != width * height * 3 {
        return Err("the picture is not whole".to_string());
    }
    Ok(Picture { width, height, rgb })
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3dp_formats::zip::Writer;

    #[test]
    fn only_a_package_gives_plates_and_only_those_an_order_can_name() {
        let mut z = Writer::new();
        for plate in [0u32, 1, 3, 64, 65, 300] {
            z.add(&format!("Metadata/plate_{plate}.gcode"), b"G28\n")
                .unwrap();
        }
        let package = z.finish();
        let limits = Limits::default();
        assert_eq!(
            plates_of("a.GCODE.3MF", &package, &limits),
            Some(vec![1, 3, 64])
        );
        assert_eq!(plates_of("a.gcode", &package, &limits), None);
        assert_eq!(plates_of("a.3mf", b"PK and nothing else", &limits), None);
        let mut model = Writer::new();
        model.add("3D/3dmodel.model", b"<model/>").unwrap();
        assert_eq!(
            plates_of("a.3mf", &model.finish(), &limits),
            Some(Vec::new())
        );
    }

    #[test]
    fn a_job_says_what_it_did_once() {
        let job = Job::start(|| 7);
        let mut got = None;
        for _ in 0..5000 {
            match job.poll() {
                Progress::Running => thread::sleep(Duration::from_millis(1)),
                Progress::Done(n) => {
                    got = Some(n);
                    break;
                }
                Progress::Lost => break,
            }
        }
        assert_eq!(got, Some(7));
        // the thread has ended or is ending: there is nothing more to take
        assert!(!matches!(job.poll(), Progress::Done(_)));
    }

    #[cfg(feature = "gui")]
    #[test]
    fn a_picture_of_the_camera_is_decoded_and_a_damaged_one_is_refused() {
        let mut jpeg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpeg, 90)
            .encode(&[200u8; 8 * 6 * 3], 8, 6, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        let picture = decode_picture(&jpeg).unwrap();
        assert_eq!((picture.width, picture.height), (8, 6));
        assert_eq!(picture.rgb.len(), 8 * 6 * 3);
        assert!(picture.rgb.iter().all(|v| v.abs_diff(200) < 4));
        for bad in [
            &b""[..],
            b"not a picture",
            &[0xFF, 0xD8, 0xFF, 0xD9],
            &jpeg[..20],
        ] {
            assert!(decode_picture(bad).is_err(), "{bad:?}");
        }
        let mut wide = Vec::new();
        let side = (MAX_PICTURE_SIDE + 8) as u16;
        jpeg_encoder::Encoder::new(&mut wide, 50)
            .encode(
                &vec![0u8; usize::from(side) * 8],
                side,
                8,
                jpeg_encoder::ColorType::Luma,
            )
            .unwrap();
        assert!(decode_picture(&wide).is_err());
    }
}
