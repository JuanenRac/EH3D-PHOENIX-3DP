// =============================================================================
// EH3D-PHOENIX-3DP - src/hms_plain.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The health codes (HMS) of a Bambu Lab printer in plain words, in the eight languages (the Portuguese of Portugal; no native speaker has reviewed the translations).
//! The explanation is general: it names the part of the printer the code points at and how serious it is, never a cause, and it sends the person to the screen of the
//! printer for the exact message. The numbers of the parts come from public descriptions of the codes and were not checked on a printer. A code whose severity is not
//! known gets no explanation. Pure and read-only.

use crate::i18n::Lang;
use p3dp_link::bambu_report::{Hms, HmsSeverity};

fn index(lang: Lang) -> usize {
    match lang {
        Lang::En => 0,
        Lang::Es => 1,
        Lang::De => 2,
        Lang::Fr => 3,
        Lang::It => 4,
        Lang::Ja => 5,
        Lang::Zh => 6,
        Lang::Pt => 7,
    }
}

/// The part of the printer a code names: the high byte of its first number. Any other byte is "a part of the printer".
const AREAS: [(u32, [&str; 8]); 6] = [
    (
        0x03,
        [
            "The motion control",
            "El control de movimiento",
            "Die Bewegungssteuerung",
            "Le contrôle des mouvements",
            "Il controllo del movimento",
            "動作制御",
            "运动控制",
            "O controlo de movimento",
        ],
    ),
    (
        0x05,
        [
            "The main board",
            "La placa principal",
            "Die Hauptplatine",
            "La carte principale",
            "La scheda principale",
            "メインボード",
            "主板",
            "A placa principal",
        ],
    ),
    (
        0x07,
        [
            "The filament changer (AMS)",
            "El cambiador de filamento (AMS)",
            "Der Filamentwechsler (AMS)",
            "Le changeur de filament (AMS)",
            "Il cambio filamento (AMS)",
            "フィラメントチェンジャー (AMS)",
            "换料器 (AMS)",
            "O trocador de filamento (AMS)",
        ],
    ),
    (
        0x08,
        [
            "The print head",
            "El cabezal de impresión",
            "Der Druckkopf",
            "La tête d'impression",
            "La testina di stampa",
            "プリントヘッド",
            "打印头",
            "O cabeçote de impressão",
        ],
    ),
    (
        0x0C,
        [
            "The camera system",
            "El sistema de cámara",
            "Das Kamerasystem",
            "Le système de caméra",
            "Il sistema della telecamera",
            "カメラシステム",
            "摄像头系统",
            "O sistema de câmara",
        ],
    ),
    (
        0xFFFF_FFFF,
        [
            "A part of the printer",
            "Una parte de la impresora",
            "Ein Teil des Druckers",
            "Une partie de l'imprimante",
            "Una parte della stampante",
            "プリンターの一部",
            "打印机的某个部分",
            "Uma parte da impressora",
        ],
    ),
];

fn area(h: &Hms, lang: Lang) -> &'static str {
    let module = h.attr >> 24;
    let found = AREAS.iter().find(|(m, _)| *m == module);
    let (_, texts) = found.unwrap_or(&AREAS[AREAS.len() - 1]);
    texts[index(lang)]
}

/// What follows the part, for each severity: fatal, serious, common and information.
const ENDINGS: [[&str; 8]; 4] = [
    [
        "reports a very serious problem. Stop and look at the printer now; its screen gives the exact message.",
        "indica un problema muy grave. Pare y mire la impresora ahora; su pantalla da el mensaje exacto.",
        "meldet ein sehr ernstes Problem. Jetzt anhalten und den Drucker ansehen; sein Bildschirm zeigt die genaue Meldung.",
        "signale un problème très grave. Arrêtez et regardez l'imprimante maintenant ; son écran donne le message exact.",
        "segnala un problema molto grave. Fermarsi e guardare ora la stampante; il suo schermo mostra il messaggio esatto.",
        "で非常に重大な問題が報告されています。今すぐ止めてプリンターを確認してください。画面に正確なメッセージが出ます。",
        "报告了非常严重的问题。请立即停下并查看打印机，屏幕上有确切的提示。",
        "indica um problema muito grave. Pare e olhe para a impressora agora; o ecrã mostra a mensagem exata.",
    ],
    [
        "reports a problem and the print may have stopped. Look at the printer; its screen gives the exact message.",
        "indica un problema y la impresión puede haberse detenido. Mire la impresora; su pantalla da el mensaje exacto.",
        "meldet ein Problem, der Druck kann angehalten haben. Sehen Sie am Drucker nach; sein Bildschirm zeigt die genaue Meldung.",
        "signale un problème et l'impression a pu s'arrêter. Regardez l'imprimante ; son écran donne le message exact.",
        "segnala un problema e la stampa potrebbe essersi fermata. Guardare la stampante; il suo schermo mostra il messaggio esatto.",
        "で問題が報告されており、印刷が止まった可能性があります。プリンターを確認してください。画面に正確なメッセージが出ます。",
        "报告了问题，打印可能已经停止。请查看打印机，屏幕上有确切的提示。",
        "indica um problema e a impressão pode ter parado. Veja a impressora; o ecrã mostra a mensagem exata.",
    ],
    [
        "gives a warning. The print can go on, but look at the printer when you can.",
        "da un aviso. La impresión puede seguir, pero mire la impresora cuando pueda.",
        "gibt eine Warnung. Der Druck kann weitergehen, sehen Sie aber bald am Drucker nach.",
        "donne un avertissement. L'impression peut continuer, mais regardez l'imprimante dès que possible.",
        "dà un avviso. La stampa può continuare, ma guardare la stampante appena possibile.",
        "から警告が出ています。印刷は続けられますが、時間のあるときにプリンターを確認してください。",
        "发出了警告。打印可以继续，但请尽快查看打印机。",
        "dá um aviso. A impressão pode continuar, mas veja a impressora quando puder.",
    ],
    [
        "has a note for you; it needs no action now.",
        "tiene una nota para usted; no hace falta actuar ahora.",
        "hat einen Hinweis für Sie; jetzt ist nichts zu tun.",
        "a une note pour vous ; aucune action n'est nécessaire maintenant.",
        "ha una nota per lei; non serve fare nulla ora.",
        "からのお知らせです。今すぐの対応は不要です。",
        "有一条提示，现在无需操作。",
        "tem uma nota para si; não é preciso agir agora.",
    ],
];

/// The code in plain words, or `None` when its severity is not known (nothing is said that is not known).
pub fn plain(h: &Hms, lang: Lang) -> Option<String> {
    let ending = match h.severity() {
        HmsSeverity::Fatal => 0,
        HmsSeverity::Serious => 1,
        HmsSeverity::Common => 2,
        HmsSeverity::Info => 3,
        HmsSeverity::Unknown => return None,
    };
    let i = index(lang);
    let area = area(h, lang);
    // the languages without spaces between the words put the part and the ending together
    let glue = if matches!(lang, Lang::Ja | Lang::Zh) {
        ""
    } else {
        " "
    };
    Some(format!("{area}{glue}{}", ENDINGS[ending][i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hms(attr: u32, code: u32) -> Hms {
        Hms { attr, code }
    }

    #[test]
    fn a_code_is_explained_by_its_part_and_its_severity() {
        let fatal = plain(&hms(0x0C00_0300, 0x0001_0001), Lang::En).unwrap();
        assert!(
            fatal.starts_with("The camera system reports a very serious problem"),
            "{fatal}"
        );
        let serious = plain(&hms(0x0700_0100, 0x0002_0001), Lang::En).unwrap();
        assert!(
            serious.starts_with("The filament changer (AMS) reports a problem"),
            "{serious}"
        );
        let common = plain(&hms(0x0800_0100, 0x0003_0001), Lang::En).unwrap();
        assert!(
            common.starts_with("The print head gives a warning"),
            "{common}"
        );
        let info = plain(&hms(0x0500_0100, 0x0004_0001), Lang::En).unwrap();
        assert!(info.starts_with("The main board has a note"), "{info}");
        let motion = plain(&hms(0x0300_0100, 0x0003_0001), Lang::Es).unwrap();
        assert!(
            motion.starts_with("El control de movimiento da un aviso"),
            "{motion}"
        );
    }

    #[test]
    fn an_unknown_part_is_a_part_of_the_printer_and_an_unknown_severity_says_nothing() {
        for attr in [0u32, 0x0100_0000, 0xFF00_0000, 0xFFFF_FFFF] {
            let text = plain(&hms(attr, 0x0003_0001), Lang::En).unwrap();
            assert!(
                text.starts_with("A part of the printer"),
                "{attr:x}: {text}"
            );
        }
        for code in [0u32, 5, 0x0005_0000, u32::MAX] {
            assert_eq!(plain(&hms(0x0700_0000, code), Lang::En), None, "{code:x}");
        }
    }

    #[test]
    fn every_language_has_every_text_and_the_asian_ones_join_the_words() {
        for lang in Lang::ALL {
            for (attr, code) in [
                (0x0300_0000u32, 0x0001_0000u32),
                (0x0500_0000, 0x0002_0000),
                (0x0700_0000, 0x0003_0000),
                (0x0800_0000, 0x0004_0000),
                (0x0C00_0000, 0x0003_0000),
                (0x6300_0000, 0x0003_0000),
            ] {
                let text = plain(&hms(attr, code), lang).unwrap();
                assert!(text.chars().count() > 12, "{lang:?}: {text}");
            }
        }
        let ja = plain(&hms(0x0800_0000, 0x0003_0000), Lang::Ja).unwrap();
        assert!(ja.starts_with("プリントヘッドから警告"), "{ja}");
        let zh = plain(&hms(0x0800_0000, 0x0003_0000), Lang::Zh).unwrap();
        assert!(zh.starts_with("打印头发出了警告"), "{zh}");
        let pt = plain(&hms(0x0800_0000, 0x0003_0000), Lang::Pt).unwrap();
        assert!(
            pt.starts_with("O cabeçote de impressão dá um aviso"),
            "{pt}"
        );
    }

    #[test]
    fn the_explanations_of_the_eight_languages_are_all_different() {
        let all: std::collections::BTreeSet<String> = Lang::ALL
            .iter()
            .map(|l| plain(&hms(0x0700_0000, 0x0003_0000), *l).unwrap())
            .collect();
        assert_eq!(all.len(), 8);
    }
}
