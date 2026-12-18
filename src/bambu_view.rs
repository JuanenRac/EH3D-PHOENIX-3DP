// =============================================================================
// EH3D-PHOENIX-3DP - src/bambu_view.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the program shows of a Bambu Lab printer: the lines of the five panels (state, temperatures, progress, AMS and errors), the same lines as a text for the command
//! `bambu-state`, their words in the eight languages and the session that feeds them without a printer (a made-up one, or a capture of messages). There is no window in this file:
//! the window only draws the lines, and nothing here reads from a printer or sends anything to one (the direct link, `bambu_direct`, does, and its figures are drawn by the same lines).

use crate::bambu_words::D;
use crate::i18n::{fill, state_text, Lang};
use eh3d_dock::texts::Text8;
use p3dp_link::bambu_feed::{
    drain, drain_up_to, CaptureLimits, CaptureTransport, Drained, Evidence, FakeTransport,
    ReportTransport,
};
use p3dp_link::bambu_report::{ActiveTray, BambuState, HmsSeverity, LightMode, ReportLimits};
use p3dp_link::JobState;

/// The words of this file, in the eight languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum W {
    TitleStatus,
    TitleTemps,
    TitleProgress,
    TitleAms,
    TitleErrors,
    ReadOnly,
    Source,
    SourceSimulator,
    SourceCapture,
    NoReport,
    Unknown,
    MessagesRead,
    Skipped,
    LblState,
    LblFile,
    LblSpeed,
    SpeedSilent,
    SpeedStandard,
    SpeedSport,
    SpeedLudicrous,
    LblFans,
    FanPart,
    FanAux,
    FanChamber,
    LblWifi,
    LblLights,
    LightOn,
    LightOff,
    LightFlashing,
    LightChamber,
    LightWork,
    LblNozzle,
    LblBed,
    LblChamber,
    LblTarget,
    NozzleDiameter,
    LblProgress,
    LayerOf,
    LayerOnly,
    TimeLeft,
    AmsUnit,
    Humidity,
    Slot,
    Empty,
    Left,
    InUse,
    ExternalSpool,
    NoFilament,
    NoAms,
    NoErrors,
    PrintError,
    SevFatal,
    SevSerious,
    SevCommon,
    SevInfo,
    BtnStep,
    BtnRestart,
    BtnCapture,
    HintCapturePath,
    NoMoreMessages,
    CaptureFailed,
    FanHeatbreak,
    LblStage,
    LblNozzleType,
    LblFirmware,
    LblExternal,
}

impl W {
    /// Every word, in the order of the enum.
    pub const ALL: [W; 66] = [
        W::TitleStatus,
        W::TitleTemps,
        W::TitleProgress,
        W::TitleAms,
        W::TitleErrors,
        W::ReadOnly,
        W::Source,
        W::SourceSimulator,
        W::SourceCapture,
        W::NoReport,
        W::Unknown,
        W::MessagesRead,
        W::Skipped,
        W::LblState,
        W::LblFile,
        W::LblSpeed,
        W::SpeedSilent,
        W::SpeedStandard,
        W::SpeedSport,
        W::SpeedLudicrous,
        W::LblFans,
        W::FanPart,
        W::FanAux,
        W::FanChamber,
        W::LblWifi,
        W::LblLights,
        W::LightOn,
        W::LightOff,
        W::LightFlashing,
        W::LightChamber,
        W::LightWork,
        W::LblNozzle,
        W::LblBed,
        W::LblChamber,
        W::LblTarget,
        W::NozzleDiameter,
        W::LblProgress,
        W::LayerOf,
        W::LayerOnly,
        W::TimeLeft,
        W::AmsUnit,
        W::Humidity,
        W::Slot,
        W::Empty,
        W::Left,
        W::InUse,
        W::ExternalSpool,
        W::NoFilament,
        W::NoAms,
        W::NoErrors,
        W::PrintError,
        W::SevFatal,
        W::SevSerious,
        W::SevCommon,
        W::SevInfo,
        W::BtnStep,
        W::BtnRestart,
        W::BtnCapture,
        W::HintCapturePath,
        W::NoMoreMessages,
        W::CaptureFailed,
        W::FanHeatbreak,
        W::LblStage,
        W::LblNozzleType,
        W::LblFirmware,
        W::LblExternal,
    ];

    /// The number of `{}` the word has places for.
    pub fn places(self) -> usize {
        match self {
            W::Source
            | W::MessagesRead
            | W::Skipped
            | W::NozzleDiameter
            | W::LblProgress
            | W::LayerOnly
            | W::TimeLeft
            | W::AmsUnit
            | W::Humidity
            | W::Slot
            | W::Left
            | W::PrintError
            | W::CaptureFailed => 1,
            W::LayerOf => 2,
            _ => 0,
        }
    }

    fn texts(self) -> [&'static str; 8] {
        // en, es, de, fr, it, ja, zh, pt
        match self {
            W::TitleStatus => ["Bambu: status", "Bambu: estado", "Bambu: Status", "Bambu : état", "Bambu: stato", "Bambu：状態", "Bambu：状态", "Bambu: estado"],
            W::TitleTemps => ["Bambu: temperatures", "Bambu: temperaturas", "Bambu: Temperaturen", "Bambu : températures", "Bambu: temperature", "Bambu：温度", "Bambu：温度", "Bambu: temperaturas"],
            W::TitleProgress => ["Bambu: print", "Bambu: impresión", "Bambu: Druck", "Bambu : impression", "Bambu: stampa", "Bambu：印刷", "Bambu：打印", "Bambu: impressão"],
            W::TitleAms => ["Bambu: AMS", "Bambu: AMS", "Bambu: AMS", "Bambu : AMS", "Bambu: AMS", "Bambu：AMS", "Bambu：AMS", "Bambu: AMS"],
            W::TitleErrors => ["Bambu: errors", "Bambu: errores", "Bambu: Fehler", "Bambu : erreurs", "Bambu: errori", "Bambu：エラー", "Bambu：错误", "Bambu: erros"],
            W::ReadOnly => [
                "Read only: the figures come from a simulator or from a capture of messages. Nothing is read from a printer and nothing is sent to it.",
                "Solo lectura: las cifras vienen de un simulador o de una captura de mensajes. No se lee nada de una impresora ni se le envía nada.",
                "Nur Lesen: Die Werte stammen aus einem Simulator oder aus einer Aufzeichnung von Nachrichten. Von einem Drucker wird nichts gelesen und nichts an ihn gesendet.",
                "Lecture seule : les valeurs viennent d'un simulateur ou d'une capture de messages. Rien n'est lu sur une imprimante et rien ne lui est envoyé.",
                "Sola lettura: i valori vengono da un simulatore o da una cattura di messaggi. Non si legge nulla da una stampante e non le si invia nulla.",
                "読み取り専用：値はシミュレーターまたはメッセージの記録から来ています。プリンターからは何も読み取らず、何も送信しません。",
                "只读：数字来自模拟器或消息记录。不会从打印机读取任何内容，也不会向其发送任何内容。",
                "Só de leitura: os valores vêm de um simulador ou de uma captura de mensagens. Não se lê nada de uma impressora nem se lhe envia nada.",
            ],
            W::Source => ["Source: {}", "Origen: {}", "Quelle: {}", "Source : {}", "Origine: {}", "ソース：{}", "来源：{}", "Origem: {}"],
            W::SourceSimulator => ["simulator", "simulador", "Simulator", "simulateur", "simulatore", "シミュレーター", "模拟器", "simulador"],
            W::SourceCapture => ["capture of messages", "captura de mensajes", "Nachrichtenaufzeichnung", "capture de messages", "cattura di messaggi", "メッセージの記録", "消息记录", "captura de mensagens"],
            W::NoReport => ["No report has been read yet.", "Todavía no se ha leído ningún informe.", "Es wurde noch kein Bericht gelesen.", "Aucun rapport n'a encore été lu.", "Nessun rapporto è stato ancora letto.", "まだレポートを読み取っていません。", "尚未读取任何报告。", "Ainda não foi lido nenhum relatório."],
            W::Unknown => ["unknown", "desconocido", "unbekannt", "inconnu", "sconosciuto", "不明", "未知", "desconhecido"],
            W::MessagesRead => ["{} messages read", "{} mensajes leídos", "{} Nachrichten gelesen", "{} messages lus", "{} messaggi letti", "{} 件のメッセージを読み取りました", "已读取 {} 条消息", "{} mensagens lidas"],
            W::Skipped => ["{} could not be read", "{} no se pudieron leer", "{} konnten nicht gelesen werden", "{} n'ont pas pu être lus", "{} non è stato possibile leggerli", "{} 件は読み取れませんでした", "{} 条无法读取", "{} não puderam ser lidos"],
            W::LblState => ["State", "Estado", "Status", "État", "Stato", "状態", "状态", "Estado"],
            W::LblFile => ["File", "Archivo", "Datei", "Fichier", "File", "ファイル", "文件", "Ficheiro"],
            W::LblSpeed => ["Speed", "Velocidad", "Geschwindigkeit", "Vitesse", "Velocità", "速度", "速度", "Velocidade"],
            W::SpeedSilent => ["silent", "silencioso", "leise", "silencieux", "silenzioso", "サイレント", "静音", "silencioso"],
            W::SpeedStandard => ["standard", "estándar", "Standard", "standard", "standard", "標準", "标准", "padrão"],
            W::SpeedSport => ["sport", "deportivo", "Sport", "sport", "sport", "スポーツ", "运动", "desportivo"],
            W::SpeedLudicrous => ["ludicrous", "extremo", "Extrem", "extrême", "estremo", "ルディクラス", "疯狂", "extremo"],
            W::LblFans => ["Fans", "Ventiladores", "Lüfter", "Ventilateurs", "Ventole", "ファン", "风扇", "Ventoinhas"],
            W::FanPart => ["part", "pieza", "Bauteil", "pièce", "pezzo", "パーツ", "模型", "peça"],
            W::FanAux => ["auxiliary", "auxiliar", "Zusatz", "auxiliaire", "ausiliaria", "補助", "辅助", "auxiliar"],
            W::FanChamber => ["chamber", "cámara", "Kammer", "chambre", "camera", "チャンバー", "腔体", "câmara"],
            W::LblWifi => ["Wi-Fi", "Wi-Fi", "WLAN", "Wi-Fi", "Wi-Fi", "Wi-Fi", "Wi-Fi", "Wi-Fi"],
            W::LblLights => ["Lights", "Luces", "Lichter", "Lumières", "Luci", "ライト", "灯光", "Luzes"],
            W::LightOn => ["on", "encendida", "an", "allumée", "accesa", "オン", "开", "acesa"],
            W::LightOff => ["off", "apagada", "aus", "éteinte", "spenta", "オフ", "关", "apagada"],
            W::LightFlashing => ["flashing", "parpadeando", "blinkt", "clignotante", "lampeggiante", "点滅", "闪烁", "intermitente"],
            W::LightChamber => ["chamber light", "luz de la cámara", "Kammerlicht", "éclairage de la chambre", "luce della camera", "チャンバーライト", "腔体灯", "luz da câmara"],
            W::LightWork => ["work light", "luz de trabajo", "Arbeitslicht", "éclairage de travail", "luce di lavoro", "作業ライト", "工作灯", "luz de trabalho"],
            W::LblNozzle => ["Nozzle", "Boquilla", "Düse", "Buse", "Ugello", "ノズル", "喷嘴", "Bico"],
            W::LblBed => ["Bed", "Cama", "Druckbett", "Plateau", "Piano", "ベッド", "热床", "Mesa"],
            W::LblChamber => ["Chamber", "Cámara", "Kammer", "Chambre", "Camera", "チャンバー", "腔体", "Câmara"],
            W::LblTarget => ["target", "objetivo", "Ziel", "cible", "obiettivo", "目標", "目标", "alvo"],
            W::NozzleDiameter => ["Nozzle diameter: {} mm", "Diámetro de la boquilla: {} mm", "Düsendurchmesser: {} mm", "Diamètre de la buse : {} mm", "Diametro dell'ugello: {} mm", "ノズル径：{} mm", "喷嘴直径：{} mm", "Diâmetro do bico: {} mm"],
            W::LblProgress => ["Progress: {} %", "Progreso: {} %", "Fortschritt: {} %", "Progression : {} %", "Avanzamento: {} %", "進捗：{} %", "进度：{} %", "Progresso: {} %"],
            W::LayerOf => ["Layer {} of {}", "Capa {} de {}", "Schicht {} von {}", "Couche {} sur {}", "Strato {} di {}", "レイヤー {} / {}", "第 {} 层，共 {} 层", "Camada {} de {}"],
            W::LayerOnly => ["Layer {}", "Capa {}", "Schicht {}", "Couche {}", "Strato {}", "レイヤー {}", "第 {} 层", "Camada {}"],
            W::TimeLeft => ["Time left: {}", "Tiempo restante: {}", "Restzeit: {}", "Temps restant : {}", "Tempo rimanente: {}", "残り時間：{}", "剩余时间：{}", "Tempo restante: {}"],
            W::AmsUnit => ["AMS unit {}", "Unidad AMS {}", "AMS-Einheit {}", "Unité AMS {}", "Unità AMS {}", "AMS ユニット {}", "AMS 单元 {}", "Unidade AMS {}"],
            W::Humidity => ["Humidity level {} of 5", "Nivel de humedad {} de 5", "Feuchtigkeitsstufe {} von 5", "Niveau d'humidité {} sur 5", "Livello di umidità {} su 5", "湿度レベル {} / 5", "湿度等级 {} / 5", "Nível de humidade {} de 5"],
            W::Slot => ["Slot {}", "Ranura {}", "Fach {}", "Emplacement {}", "Slot {}", "スロット {}", "槽位 {}", "Ranhura {}"],
            W::Empty => ["empty", "vacía", "leer", "vide", "vuota", "空", "空", "vazia"],
            W::Left => ["{} % left", "{} % restante", "{} % übrig", "{} % restant", "{} % rimanente", "残り {} %", "剩余 {} %", "{} % restante"],
            W::InUse => ["in use", "en uso", "in Benutzung", "en cours d'utilisation", "in uso", "使用中", "使用中", "em utilização"],
            W::ExternalSpool => ["The external spool is in use", "La bobina externa está en uso", "Die externe Spule ist in Benutzung", "La bobine externe est en cours d'utilisation", "La bobina esterna è in uso", "外部スプールを使用中です", "正在使用外挂料盘", "A bobina externa está em utilização"],
            W::NoFilament => ["No filament is loaded", "No hay filamento cargado", "Es ist kein Filament geladen", "Aucun filament n'est chargé", "Nessun filamento caricato", "フィラメントはロードされていません", "未装载耗材", "Não há filamento carregado"],
            W::NoAms => ["No AMS unit has been reported.", "No se ha informado de ninguna unidad AMS.", "Es wurde keine AMS-Einheit gemeldet.", "Aucune unité AMS n'a été signalée.", "Non è stata segnalata alcuna unità AMS.", "AMS ユニットは報告されていません。", "未报告任何 AMS 单元。", "Não foi comunicada nenhuma unidade AMS."],
            W::NoErrors => ["No errors reported.", "Sin errores informados.", "Keine Fehler gemeldet.", "Aucune erreur signalée.", "Nessun errore segnalato.", "報告されたエラーはありません。", "未报告错误。", "Sem erros comunicados."],
            W::PrintError => ["Error of the print: {}", "Error de la impresión: {}", "Fehler beim Druck: {}", "Erreur de l'impression : {}", "Errore della stampa: {}", "印刷のエラー：{}", "打印错误：{}", "Erro da impressão: {}"],
            W::SevFatal => ["fatal", "fatal", "fatal", "fatale", "fatale", "致命的", "致命", "fatal"],
            W::SevSerious => ["serious", "grave", "schwerwiegend", "grave", "grave", "重大", "严重", "grave"],
            W::SevCommon => ["common", "común", "allgemein", "courante", "comune", "一般", "一般", "comum"],
            W::SevInfo => ["information", "información", "Information", "information", "informazione", "情報", "信息", "informação"],
            W::BtnStep => ["Simulator: next message", "Simulador: siguiente mensaje", "Simulator: nächste Nachricht", "Simulateur : message suivant", "Simulatore: messaggio successivo", "シミュレーター：次のメッセージ", "模拟器：下一条消息", "Simulador: mensagem seguinte"],
            W::BtnRestart => ["Simulator: start again", "Simulador: empezar de nuevo", "Simulator: von vorn beginnen", "Simulateur : recommencer", "Simulatore: ricominciare", "シミュレーター：最初から", "模拟器：重新开始", "Simulador: recomeçar"],
            W::BtnCapture => ["Read capture", "Leer captura", "Aufzeichnung lesen", "Lire la capture", "Leggi la cattura", "記録を読み込む", "读取记录", "Ler captura"],
            W::HintCapturePath => ["Path of a capture file", "Ruta de un archivo de captura", "Pfad einer Aufzeichnungsdatei", "Chemin d'un fichier de capture", "Percorso di un file di cattura", "記録ファイルのパス", "记录文件的路径", "Caminho de um ficheiro de captura"],
            W::NoMoreMessages => ["No more messages.", "No hay más mensajes.", "Keine weiteren Nachrichten.", "Plus aucun message.", "Nessun altro messaggio.", "これ以上メッセージはありません。", "没有更多消息。", "Não há mais mensagens."],
            W::CaptureFailed => ["The capture could not be read: {}", "No se pudo leer la captura: {}", "Die Aufzeichnung konnte nicht gelesen werden: {}", "La capture n'a pas pu être lue : {}", "Non è stato possibile leggere la cattura: {}", "記録を読み取れませんでした：{}", "无法读取记录：{}", "Não foi possível ler a captura: {}"],
            W::FanHeatbreak => ["heat sink", "disipador", "Kühlkörper", "dissipateur", "dissipatore", "ヒートシンク", "散热器", "dissipador"],
            W::LblStage => ["Stage code", "Código de fase", "Phasencode", "Code de phase", "Codice di fase", "段階コード", "阶段代码", "Código de fase"],
            W::LblNozzleType => ["Nozzle type", "Tipo de boquilla", "Düsentyp", "Type de buse", "Tipo di ugello", "ノズルの種類", "喷嘴类型", "Tipo de bico"],
            W::LblFirmware => ["Firmware", "Firmware", "Firmware", "Micrologiciel", "Firmware", "ファームウェア", "固件", "Firmware"],
            W::LblExternal => ["External spool", "Bobina externa", "Externe Spule", "Bobine externe", "Bobina esterna", "外部スプール", "外挂料盘", "Bobina externa"],
        }
    }

    /// The word in a language.
    pub fn tr(self, lang: Lang) -> &'static str {
        let i = match lang {
            Lang::En => 0,
            Lang::Es => 1,
            Lang::De => 2,
            Lang::Fr => 3,
            Lang::It => 4,
            Lang::Ja => 5,
            Lang::Zh => 6,
            Lang::Pt => 7,
        };
        self.texts()[i]
    }

    /// The word as the text of the frame of the suite, whose order of the languages is another (English, Spanish, Italian, German, French, Portuguese, Chinese, Japanese).
    pub fn text8(self) -> Text8 {
        Text8([
            self.tr(Lang::En),
            self.tr(Lang::Es),
            self.tr(Lang::It),
            self.tr(Lang::De),
            self.tr(Lang::Fr),
            self.tr(Lang::Pt),
            self.tr(Lang::Zh),
            self.tr(Lang::Ja),
        ])
    }
}

/// How a line should look: the window chooses the colour, the command line ignores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Dim,
    Good,
    Warn,
    Bad,
}

/// One line of a panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub tone: Tone,
}

impl Line {
    fn new(text: String, tone: Tone) -> Line {
        Line { text, tone }
    }
}

/// The five panels of the Bambu printer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Status,
    Temperatures,
    Progress,
    Ams,
    Errors,
}

impl Panel {
    pub const ALL: [Panel; 5] = [
        Panel::Status,
        Panel::Temperatures,
        Panel::Progress,
        Panel::Ams,
        Panel::Errors,
    ];

    /// The title of the panel.
    pub fn title(self) -> W {
        match self {
            Panel::Status => W::TitleStatus,
            Panel::Temperatures => W::TitleTemps,
            Panel::Progress => W::TitleProgress,
            Panel::Ams => W::TitleAms,
            Panel::Errors => W::TitleErrors,
        }
    }
}

/// A number with one decimal and no `.0`: `219.8`, `220`.
fn num(x: f64) -> String {
    let s = format!("{x:.1}");
    match s.strip_suffix(".0") {
        Some(whole) => whole.to_string(),
        None => s,
    }
}

/// A time as hours and minutes: `1 h 05 min`, `37 min`, `45 s`.
pub fn duration_text(secs: u64) -> String {
    if secs >= 3600 {
        format!("{} h {:02} min", secs / 3600, (secs % 3600) / 60)
    } else if secs >= 60 {
        format!("{} min", secs / 60)
    } else {
        format!("{secs} s")
    }
}

/// The name of a source of messages, in a language.
pub fn source_text(e: Evidence, lang: Lang) -> &'static str {
    match e {
        Evidence::Simulator => W::SourceSimulator.tr(lang),
        Evidence::Capture => W::SourceCapture.tr(lang),
        Evidence::Printer => D::SourcePrinter.tr(lang),
    }
}

fn state_tone(s: JobState) -> Tone {
    if s.needs_attention() {
        Tone::Bad
    } else if matches!(
        s,
        JobState::Paused | JobState::Pausing | JobState::Cancelling
    ) {
        Tone::Warn
    } else if matches!(s, JobState::Printing | JobState::Finished) {
        Tone::Good
    } else {
        Tone::Normal
    }
}

fn severity_word(s: HmsSeverity, lang: Lang) -> &'static str {
    match s {
        HmsSeverity::Fatal => W::SevFatal.tr(lang),
        HmsSeverity::Serious => W::SevSerious.tr(lang),
        HmsSeverity::Common => W::SevCommon.tr(lang),
        HmsSeverity::Info => W::SevInfo.tr(lang),
        HmsSeverity::Unknown => W::Unknown.tr(lang),
    }
}

fn severity_tone(s: HmsSeverity) -> Tone {
    match s {
        HmsSeverity::Fatal | HmsSeverity::Serious => Tone::Bad,
        HmsSeverity::Common => Tone::Warn,
        HmsSeverity::Info | HmsSeverity::Unknown => Tone::Dim,
    }
}

fn heater_line(label: W, actual: Option<f64>, target: Option<f64>, lang: Lang) -> Option<Line> {
    let actual = actual?;
    let mut text = format!("{}: {} °C", label.tr(lang), num(actual));
    if let Some(t) = target.filter(|t| *t > 0.0) {
        text.push_str(&format!(" ({} {} °C)", W::LblTarget.tr(lang), num(t)));
    }
    Some(Line::new(text, Tone::Normal))
}

/// The lines of one panel for a state. A state that no report has touched says so in every panel.
pub fn lines(panel: Panel, s: &BambuState, source: Option<Evidence>, lang: Lang) -> Vec<Line> {
    if s.reports == 0 {
        return vec![Line::new(W::NoReport.tr(lang).to_string(), Tone::Dim)];
    }
    match panel {
        Panel::Status => status_lines(s, source, lang),
        Panel::Temperatures => temperature_lines(s, lang),
        Panel::Progress => progress_lines(s, lang),
        Panel::Ams => ams_lines(s, lang),
        Panel::Errors => error_lines(s, lang),
    }
}

fn status_lines(s: &BambuState, source: Option<Evidence>, lang: Lang) -> Vec<Line> {
    let mut v = Vec::new();
    if let Some(e) = source {
        v.push(Line::new(
            fill(W::Source.tr(lang), &[source_text(e, lang)]),
            Tone::Dim,
        ));
    }
    let state_label = W::LblState.tr(lang);
    match s.state {
        Some(st) => v.push(Line::new(
            format!("{state_label}: {}", state_text(st, lang)),
            state_tone(st),
        )),
        None => v.push(Line::new(
            format!("{state_label}: {}", W::Unknown.tr(lang)),
            Tone::Dim,
        )),
    }
    if let Some(f) = &s.file {
        v.push(Line::new(
            format!("{}: {f}", W::LblFile.tr(lang)),
            Tone::Normal,
        ));
    }
    if let Some(level) = s.speed_level {
        let word = match level {
            1 => W::SpeedSilent,
            2 => W::SpeedStandard,
            3 => W::SpeedSport,
            4 => W::SpeedLudicrous,
            _ => W::Unknown,
        };
        v.push(Line::new(
            format!("{}: {}", W::LblSpeed.tr(lang), word.tr(lang)),
            Tone::Normal,
        ));
    }
    let fans: Vec<String> = [
        (W::FanPart, s.part_fan_pct),
        (W::FanAux, s.aux_fan_pct),
        (W::FanChamber, s.chamber_fan_pct),
        (W::FanHeatbreak, s.heatbreak_fan_pct),
    ]
    .into_iter()
    .filter_map(|(w, p)| p.map(|p| format!("{} {p} %", w.tr(lang))))
    .collect();
    if !fans.is_empty() {
        v.push(Line::new(
            format!("{}: {}", W::LblFans.tr(lang), fans.join(", ")),
            Tone::Normal,
        ));
    }
    if let Some(dbm) = s.wifi_dbm {
        v.push(Line::new(
            format!("{}: {dbm} dBm", W::LblWifi.tr(lang)),
            Tone::Normal,
        ));
    }
    for l in &s.lights {
        let name = match l.node.as_str() {
            "chamber_light" => W::LightChamber.tr(lang).to_string(),
            "work_light" => W::LightWork.tr(lang).to_string(),
            other => other.to_string(),
        };
        let mode = match l.mode {
            LightMode::On => W::LightOn,
            LightMode::Off => W::LightOff,
            LightMode::Flashing => W::LightFlashing,
            LightMode::Other => W::Unknown,
        };
        v.push(Line::new(
            format!("{}: {name}, {}", W::LblLights.tr(lang), mode.tr(lang)),
            Tone::Normal,
        ));
    }
    if let Some(code) = s.stage_code {
        v.push(Line::new(
            format!("{}: {code}", W::LblStage.tr(lang)),
            Tone::Dim,
        ));
    }
    for m in &s.modules {
        let version = m.sw_ver.as_deref().unwrap_or(W::Unknown.tr(lang));
        v.push(Line::new(
            format!("{}: {} {version}", W::LblFirmware.tr(lang), m.name),
            Tone::Dim,
        ));
    }
    v
}

fn temperature_lines(s: &BambuState, lang: Lang) -> Vec<Line> {
    let mut v = Vec::new();
    for (label, h) in [
        (W::LblNozzle, &s.nozzle),
        (W::LblBed, &s.bed),
        (W::LblChamber, &s.chamber),
    ] {
        if let Some(line) = heater_line(label, h.actual, h.target, lang) {
            v.push(line);
        }
    }
    if let Some(d) = s.nozzle_diameter_mm {
        v.push(Line::new(
            fill(W::NozzleDiameter.tr(lang), &[&num(d)]),
            Tone::Normal,
        ));
    }
    if let Some(kind) = &s.nozzle_type {
        v.push(Line::new(
            format!("{}: {kind}", W::LblNozzleType.tr(lang)),
            Tone::Dim,
        ));
    }
    if v.is_empty() {
        v.push(Line::new(W::Unknown.tr(lang).to_string(), Tone::Dim));
    }
    v
}

fn progress_lines(s: &BambuState, lang: Lang) -> Vec<Line> {
    let mut v = Vec::new();
    if let Some(p) = s.progress_pct {
        v.push(Line::new(
            fill(W::LblProgress.tr(lang), &[&num(p)]),
            Tone::Normal,
        ));
    }
    match (s.layer, s.total_layers) {
        (Some(l), Some(t)) => v.push(Line::new(
            fill(W::LayerOf.tr(lang), &[&l.to_string(), &t.to_string()]),
            Tone::Normal,
        )),
        (Some(l), None) => v.push(Line::new(
            fill(W::LayerOnly.tr(lang), &[&l.to_string()]),
            Tone::Normal,
        )),
        _ => {}
    }
    if let Some(r) = s.remaining_s {
        v.push(Line::new(
            fill(W::TimeLeft.tr(lang), &[&duration_text(r)]),
            Tone::Normal,
        ));
    }
    if v.is_empty() {
        v.push(Line::new(W::Unknown.tr(lang).to_string(), Tone::Dim));
    }
    v
}

fn ams_lines(s: &BambuState, lang: Lang) -> Vec<Line> {
    let mut v = Vec::new();
    if s.ams.is_empty() {
        v.push(Line::new(W::NoAms.tr(lang).to_string(), Tone::Dim));
    }
    // the units and the slots are numbered from 1 for the person; the printer numbers them from 0
    for u in &s.ams {
        v.push(Line::new(
            fill(W::AmsUnit.tr(lang), &[&(u32::from(u.id) + 1).to_string()]),
            Tone::Normal,
        ));
        let mut facts = Vec::new();
        if let Some(h) = u.humidity_level {
            facts.push(fill(W::Humidity.tr(lang), &[&h.to_string()]));
        }
        if let Some(t) = u.temp_c {
            facts.push(format!("{} °C", num(t)));
        }
        if !facts.is_empty() {
            v.push(Line::new(format!("  {}", facts.join(", ")), Tone::Dim));
        }
        for t in &u.trays {
            let label = fill(W::Slot.tr(lang), &[&(u32::from(t.id) + 1).to_string()]);
            let active = s.active_tray
                == Some(ActiveTray::Slot {
                    unit: u.id,
                    slot: t.id,
                });
            if t.is_empty() {
                v.push(Line::new(
                    format!("  {label}: {}", W::Empty.tr(lang)),
                    Tone::Dim,
                ));
                continue;
            }
            let mut parts = Vec::new();
            if let Some(m) = &t.material {
                parts.push(m.clone());
            }
            if let Some(c) = &t.color {
                parts.push(format!("#{c}"));
            }
            if let Some(r) = t.remain_pct {
                parts.push(fill(W::Left.tr(lang), &[&r.to_string()]));
            }
            if active {
                parts.push(W::InUse.tr(lang).to_string());
            }
            v.push(Line::new(
                format!("  {label}: {}", parts.join(", ")),
                if active { Tone::Good } else { Tone::Normal },
            ));
        }
    }
    match s.active_tray {
        Some(ActiveTray::External) => {
            v.push(Line::new(W::ExternalSpool.tr(lang).to_string(), Tone::Good))
        }
        Some(ActiveTray::None) => v.push(Line::new(W::NoFilament.tr(lang).to_string(), Tone::Dim)),
        _ => {}
    }
    // a spool outside the AMS is shown only when the printer says what it is made of
    if let Some(t) = &s.external_spool {
        if let Some(material) = &t.material {
            let mut parts = vec![material.clone()];
            if let Some(c) = &t.color {
                parts.push(format!("#{c}"));
            }
            v.push(Line::new(
                format!("{}: {}", W::LblExternal.tr(lang), parts.join(", ")),
                Tone::Normal,
            ));
        }
    }
    v
}

fn error_lines(s: &BambuState, lang: Lang) -> Vec<Line> {
    let mut v = Vec::new();
    if let Some(code) = s.print_error.filter(|c| *c > 0) {
        v.push(Line::new(
            fill(W::PrintError.tr(lang), &[&format!("{code:08X}")]),
            Tone::Bad,
        ));
    }
    for h in &s.hms {
        let sev = h.severity();
        let mut text = format!("{} ({})", h.code_text(), severity_word(sev, lang));
        // in plain words, for a person who needs it clear; a code of an unknown severity is only named
        if let Some(plain) = crate::hms_plain::plain(h, lang) {
            text.push_str(": ");
            text.push_str(&plain);
        }
        v.push(Line::new(text, severity_tone(sev)));
    }
    if v.is_empty() {
        v.push(Line::new(W::NoErrors.tr(lang).to_string(), Tone::Good));
    }
    v
}

/// The five panels as a text: the line that says it is read only, an optional summary, and each panel under its title.
pub fn render(
    s: &BambuState,
    source: Option<Evidence>,
    lang: Lang,
    summary: Option<&str>,
) -> String {
    let mut out = String::new();
    // what is read from the direct link is not a made-up figure: its line says what the link is
    out.push_str(match source {
        Some(Evidence::Printer) => D::Notice.tr(lang),
        _ => W::ReadOnly.tr(lang),
    });
    out.push('\n');
    if let Some(sum) = summary {
        out.push_str(sum);
        out.push('\n');
    }
    for p in Panel::ALL {
        out.push('\n');
        out.push_str(p.title().tr(lang));
        out.push('\n');
        for l in lines(p, s, source, lang) {
            out.push_str("  ");
            out.push_str(&l.text);
            out.push('\n');
        }
    }
    out
}

/// The summary line of a reading: how many messages were read and how many could not be.
pub fn summary_text(d: &Drained, lang: Lang) -> String {
    let mut text = fill(W::MessagesRead.tr(lang), &[&d.messages.to_string()]);
    if d.failure_count > 0 {
        text.push_str(", ");
        text.push_str(&fill(W::Skipped.tr(lang), &[&d.failure_count.to_string()]));
    }
    text
}

/// A capture from the bytes of a file: text, and one of the shapes the reader takes.
pub fn capture_from_bytes(bytes: &[u8]) -> Result<CaptureTransport, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "the file is not text".to_string())?;
    CaptureTransport::from_text(text, &CaptureLimits::default()).map_err(|e| e.to_string())
}

/// The largest capture file the window and the command read, in bytes.
pub const MAX_CAPTURE_FILE: u64 = 8 << 20;

/// What the last action of the session has to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    NoMore,
    CaptureFailed(String),
    CaptureRead { messages: usize, skipped: usize },
}

impl Note {
    /// The note in a language.
    pub fn text(&self, lang: Lang) -> String {
        match self {
            Note::NoMore => W::NoMoreMessages.tr(lang).to_string(),
            Note::CaptureFailed(why) => fill(W::CaptureFailed.tr(lang), &[why]),
            Note::CaptureRead { messages, skipped } => {
                let mut t = fill(W::MessagesRead.tr(lang), &[&messages.to_string()]);
                if *skipped > 0 {
                    t.push_str(", ");
                    t.push_str(&fill(W::Skipped.tr(lang), &[&skipped.to_string()]));
                }
                t
            }
        }
    }
}

/// The state of the Bambu panels of the window: what was read so far, from where, and the made-up printer that gives the next message. It reads and never writes.
pub struct Session {
    pub state: BambuState,
    pub source: Option<Evidence>,
    pub note: Option<Note>,
    transport: Option<Box<dyn ReportTransport>>,
    limits: ReportLimits,
    seed: u64,
}

impl Default for Session {
    fn default() -> Session {
        Session::new()
    }
}

impl Session {
    /// A session that has read nothing.
    pub fn new() -> Session {
        Session {
            state: BambuState::new(),
            source: None,
            note: None,
            transport: None,
            limits: ReportLimits::default(),
            seed: 1,
        }
    }

    /// Starts a made-up print from its first message; the state is empty until `step` is called.
    pub fn start_simulator(&mut self) {
        self.state = BambuState::new();
        self.transport = Some(Box::new(FakeTransport::print_job(self.seed, 40)));
        self.source = Some(Evidence::Simulator);
        self.note = None;
        self.seed = self.seed.wrapping_add(1);
    }

    /// Reads the next message of the made-up printer (starting it when it was not); `false` when there is none.
    pub fn step(&mut self) -> bool {
        if self.source != Some(Evidence::Simulator) || self.transport.is_none() {
            self.start_simulator();
        }
        let Some(t) = self.transport.as_mut() else {
            return false;
        };
        match t.next_message() {
            Ok(Some(bytes)) => {
                if let Err(e) = self.state.apply_bytes(&bytes, &self.limits) {
                    self.note = Some(Note::CaptureFailed(e.to_string()));
                }
                true
            }
            Ok(None) => {
                self.note = Some(Note::NoMore);
                false
            }
            Err(e) => {
                self.note = Some(Note::CaptureFailed(e.to_string()));
                false
            }
        }
    }

    /// Reads a capture file whole into a new state.
    pub fn read_capture(&mut self, path: &str) {
        let read = std::fs::metadata(path)
            .map_err(|e| e.to_string())
            .and_then(|m| {
                if m.len() > MAX_CAPTURE_FILE {
                    Err(format!(
                        "the file is {} bytes, more than the limit",
                        m.len()
                    ))
                } else {
                    std::fs::read(path).map_err(|e| e.to_string())
                }
            })
            .and_then(|bytes| capture_from_bytes(&bytes));
        match read {
            Ok(mut t) => {
                let mut state = BambuState::new();
                let d = drain(&mut t, &mut state, &self.limits);
                self.state = state;
                self.source = Some(Evidence::Capture);
                self.transport = None;
                self.note = Some(Note::CaptureRead {
                    messages: d.messages,
                    skipped: d.failure_count,
                });
            }
            Err(why) => self.note = Some(Note::CaptureFailed(why)),
        }
    }
}

/// Reads the first `upto` messages (all when `None`) of a transport into a new state, for the command line.
pub fn read_transport(
    transport: &mut dyn ReportTransport,
    upto: Option<usize>,
) -> (BambuState, Drained) {
    let mut state = BambuState::new();
    let limits = ReportLimits::default();
    let d = match upto {
        Some(n) => drain_up_to(transport, &mut state, &limits, n),
        None => drain(transport, &mut state, &limits),
    };
    (state, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simulated(steps: usize, upto: Option<usize>) -> (BambuState, Drained) {
        let mut t = FakeTransport::print_job(4, steps);
        read_transport(&mut t, upto)
    }

    #[test]
    fn every_word_has_its_text_in_the_eight_languages_with_the_same_places() {
        for w in W::ALL {
            for l in Lang::ALL {
                let t = w.tr(l);
                assert!(!t.trim().is_empty(), "{w:?} in {}", l.code());
                assert_eq!(t.matches("{}").count(), w.places(), "{w:?} in {}", l.code());
                assert!(!t.contains('\n'), "{w:?}");
            }
            assert_eq!(w.text8().0.len(), 8);
        }
        // the list is the whole enum: the match of the texts has an arm for each of the 66 words
        assert_eq!(W::ALL.len(), 66);
    }

    #[test]
    fn the_firmware_the_stage_and_the_external_spool_are_shown() {
        let mut s = BambuState::new();
        let limits = ReportLimits::default();
        s.apply_text(
            r#"{"print":{"stg_cur":2,"heatbreak_fan_speed":"15","nozzle_type":"brass","vt_tray":{"tray_type":"PETG","tray_color":"010203"}}}"#,
            &limits,
        )
        .unwrap();
        s.apply_text(
            r#"{"info":{"command":"get_version","module":[{"name":"ota","sw_ver":"09.08"}]}}"#,
            &limits,
        )
        .unwrap();
        let text = render(&s, None, Lang::En, None);
        for want in [
            "Fans: heat sink 100 %",
            "Stage code: 2",
            "Firmware: ota 09.08",
            "Nozzle type: brass",
            "External spool: PETG, #010203",
        ] {
            assert!(text.contains(want), "{want} in {text}");
        }
    }

    #[test]
    fn the_words_of_portugal_and_the_formal_register_hold() {
        for w in W::ALL {
            let t = w.tr(Lang::Pt).to_lowercase();
            for brazilian in [
                "você", "arquivo", "tela", "mouse", "usuário", "baixar", "ônibus",
            ] {
                assert!(!t.contains(brazilian), "{w:?}: {t}");
            }
        }
        assert_eq!(W::LblFile.tr(Lang::Pt), "Ficheiro");
        assert!(W::TimeLeft.tr(Lang::Pt).starts_with("Tempo"));
        // a text that is the same in more than four languages was left in English by mistake
        for w in [
            W::ReadOnly,
            W::NoReport,
            W::NoErrors,
            W::NoAms,
            W::BtnStep,
            W::BtnRestart,
            W::HintCapturePath,
            W::CaptureFailed,
            W::NoFilament,
            W::ExternalSpool,
        ] {
            let en = w.tr(Lang::En);
            let same = Lang::ALL.iter().filter(|l| w.tr(**l) == en).count();
            assert!(same <= 1, "{w:?} is the same text in {same} languages");
        }
    }

    #[test]
    fn the_text_of_the_frame_has_the_languages_in_its_own_order() {
        let t = W::LblFile.text8();
        assert_eq!(t.0[0], "File");
        assert_eq!(t.0[1], "Archivo");
        assert_eq!(t.0[2], "File");
        assert_eq!(t.0[3], "Datei");
        assert_eq!(t.0[4], "Fichier");
        assert_eq!(t.0[5], "Ficheiro");
        assert_eq!(t.0[6], "文件");
        assert_eq!(t.0[7], "ファイル");
    }

    #[test]
    fn before_any_report_every_panel_says_so() {
        let s = BambuState::new();
        for p in Panel::ALL {
            for l in Lang::ALL {
                let v = lines(p, &s, None, l);
                assert_eq!(v.len(), 1);
                assert_eq!(v[0].text, W::NoReport.tr(l));
                assert_eq!(v[0].tone, Tone::Dim);
            }
        }
    }

    #[test]
    fn a_print_half_way_shows_in_the_five_panels() {
        // 5 of 10 steps: the whole report and half the print, with an error on the way
        let (s, d) = simulated(10, Some(6));
        assert_eq!(d.messages, 6);
        let en = |p| {
            lines(p, &s, Some(Evidence::Simulator), Lang::En)
                .into_iter()
                .map(|l| l.text)
                .collect::<Vec<_>>()
        };
        let status = en(Panel::Status);
        assert_eq!(status[0], "Source: simulator");
        assert_eq!(status[1], "State: Printing");
        assert_eq!(status[2], "File: simulated_part");
        assert!(status.contains(&"Speed: standard".to_string()));
        assert!(status.contains(&"Wi-Fi: -48 dBm".to_string()));
        assert!(status.contains(&"Lights: chamber light, on".to_string()));
        let temps = en(Panel::Temperatures);
        assert!(temps[0].starts_with("Nozzle: ") && temps[0].contains("(target 220 °C)"));
        assert!(temps[1].starts_with("Bed: ") && temps[1].ends_with("(target 60 °C)"));
        assert!(temps.contains(&"Nozzle diameter: 0.4 mm".to_string()));
        let progress = en(Panel::Progress);
        assert_eq!(
            progress,
            ["Progress: 50 %", "Layer 100 of 200", "Time left: 45 min"]
        );
        let ams = en(Panel::Ams);
        assert_eq!(ams[0], "AMS unit 1");
        assert_eq!(ams[1], "  Humidity level 4 of 5, 25 °C");
        assert_eq!(ams[2], "  Slot 1: PLA, #FFFFFFFF, 90 % left, in use");
        assert_eq!(ams[3], "  Slot 2: PETG, #1E90FFFF, 55 % left");
        assert_eq!(ams[4], "  Slot 3: empty");
        let errors = lines(Panel::Errors, &s, None, Lang::En);
        assert_eq!(errors.len(), 1);
        assert!(
            errors[0].text.starts_with(
                "HMS_0C00_0300_0003_0001 (common): The camera system gives a warning."
            ),
            "{}",
            errors[0].text
        );
        assert_eq!(errors[0].tone, Tone::Warn);
    }

    #[test]
    fn at_the_end_the_print_is_finished_and_the_errors_are_gone() {
        let (s, _) = simulated(10, None);
        let status = lines(Panel::Status, &s, None, Lang::En);
        assert_eq!(status[0].text, "State: Finished");
        assert_eq!(status[0].tone, Tone::Good);
        let errors = lines(Panel::Errors, &s, None, Lang::En);
        assert_eq!(errors[0].text, "No errors reported.");
        assert_eq!(errors[0].tone, Tone::Good);
        assert_eq!(
            lines(Panel::Progress, &s, None, Lang::En)[2].text,
            "Time left: 0 s"
        );
    }

    #[test]
    fn the_panels_speak_every_language_and_leave_no_place_empty() {
        let (s, _) = simulated(10, Some(6));
        for l in Lang::ALL {
            for p in Panel::ALL {
                let v = lines(p, &s, Some(Evidence::Capture), l);
                assert!(!v.is_empty());
                for line in v {
                    assert!(!line.text.trim().is_empty(), "{p:?} {}", l.code());
                    assert!(
                        !line.text.contains("{}"),
                        "{p:?} {}: {}",
                        l.code(),
                        line.text
                    );
                }
            }
        }
        let es = lines(Panel::Progress, &s, None, Lang::Es);
        assert_eq!(es[1].text, "Capa 100 de 200");
        let pt = lines(Panel::Progress, &s, None, Lang::Pt);
        assert_eq!(pt[2].text, "Tempo restante: 45 min");
        let zh = lines(Panel::Progress, &s, None, Lang::Zh);
        assert_eq!(zh[1].text, "第 100 层，共 200 层");
    }

    #[test]
    fn the_error_of_the_print_and_a_loaded_external_spool_are_told() {
        let mut s = BambuState::new();
        s.apply_text(
            r#"{"print":{"print_error":50348044,"hms":[{"attr":1,"code":65538},{"attr":2,"code":0}],
                "ams":{"tray_now":"254"}}}"#,
            &ReportLimits::default(),
        )
        .unwrap();
        let e = lines(Panel::Errors, &s, None, Lang::En);
        assert_eq!(e[0].text, "Error of the print: 0300400C");
        assert_eq!(e[0].tone, Tone::Bad);
        assert!(
            e[1].text.starts_with(
                "HMS_0000_0001_0001_0002 (fatal): A part of the printer reports a very serious problem."
            ),
            "{}",
            e[1].text
        );
        assert_eq!(e[1].tone, Tone::Bad);
        assert_eq!(e[2].text, "HMS_0000_0002_0000_0000 (unknown)");
        assert_eq!(e[2].tone, Tone::Dim);
        let a = lines(Panel::Ams, &s, None, Lang::En);
        assert_eq!(a[0].text, "No AMS unit has been reported.");
        assert_eq!(a[1].text, "The external spool is in use");
        s.apply_text(
            r#"{"print":{"ams":{"tray_now":"255"}}}"#,
            &ReportLimits::default(),
        )
        .unwrap();
        let a = lines(Panel::Ams, &s, None, Lang::En);
        assert_eq!(a.last().unwrap().text, "No filament is loaded");
    }

    #[test]
    fn the_unknown_is_told_and_never_shown_as_zero() {
        let mut s = BambuState::new();
        s.apply_text(
            r#"{"print":{"gcode_state":"IDLE"}}"#,
            &ReportLimits::default(),
        )
        .unwrap();
        assert_eq!(
            lines(Panel::Temperatures, &s, None, Lang::En)[0].text,
            "unknown"
        );
        assert_eq!(
            lines(Panel::Progress, &s, None, Lang::En)[0].text,
            "unknown"
        );
        assert_eq!(
            lines(Panel::Status, &s, None, Lang::En)[0].text,
            "State: Idle"
        );
        // a heater with no target says only its temperature
        s.apply_text(
            r#"{"print":{"nozzle_temper":21.04,"bed_temper":22,"bed_target_temper":0}}"#,
            &ReportLimits::default(),
        )
        .unwrap();
        let t = lines(Panel::Temperatures, &s, None, Lang::En);
        assert_eq!(t[0].text, "Nozzle: 21 °C");
        assert_eq!(t[1].text, "Bed: 22 °C");
    }

    #[test]
    fn a_duration_is_told_in_hours_minutes_and_seconds() {
        for (secs, want) in [
            (0, "0 s"),
            (59, "59 s"),
            (60, "1 min"),
            (2220, "37 min"),
            (3599, "59 min"),
            (3600, "1 h 00 min"),
            (3900, "1 h 05 min"),
            (90_000, "25 h 00 min"),
        ] {
            assert_eq!(duration_text(secs), want);
        }
    }

    #[test]
    fn the_text_has_the_read_only_line_the_summary_and_the_five_panels() {
        let mut t = FakeTransport::print_job(4, 10);
        let (s, d) = read_transport(&mut t, Some(6));
        let text = render(
            &s,
            Some(Evidence::Simulator),
            Lang::En,
            Some(&summary_text(&d, Lang::En)),
        );
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("Read only: "));
        assert_eq!(lines[1], "6 messages read");
        for title in [
            "Bambu: status",
            "Bambu: temperatures",
            "Bambu: print",
            "Bambu: AMS",
            "Bambu: errors",
        ] {
            assert!(lines.contains(&title), "{title}");
        }
        assert!(text.contains("  State: Printing\n"));
        // the summary tells what could not be read
        let bad = Drained {
            messages: 9,
            failure_count: 2,
            ..Drained::default()
        };
        assert_eq!(
            summary_text(&bad, Lang::En),
            "9 messages read, 2 could not be read"
        );
        assert_eq!(
            summary_text(&bad, Lang::Pt),
            "9 mensagens lidas, 2 não puderam ser lidos"
        );
    }

    #[test]
    fn the_session_steps_through_a_made_up_print_and_starts_it_again() {
        let mut s = Session::new();
        assert_eq!(s.source, None);
        assert!(s.step());
        assert_eq!(s.source, Some(Evidence::Simulator));
        assert_eq!(s.state.reports, 1);
        let mut more = 0;
        while s.step() {
            more += 1;
            assert!(more <= 100);
        }
        // the whole report and forty steps
        assert_eq!(s.state.reports, 41);
        assert_eq!(s.note, Some(Note::NoMore));
        assert_eq!(s.note.as_ref().unwrap().text(Lang::En), "No more messages.");
        assert_eq!(s.state.state, Some(JobState::Finished));
        s.start_simulator();
        assert_eq!(s.state, BambuState::new());
        assert!(s.note.is_none());
        assert!(s.step());
        assert_eq!(s.state.reports, 1);
    }

    fn temp_file(name: &str, text: &str) -> String {
        let mut p = std::env::temp_dir();
        p.push(format!("p3dp-bambu-view-{}-{name}", std::process::id()));
        std::fs::write(&p, text).unwrap();
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn the_session_reads_a_capture_file_and_tells_what_went_wrong() {
        let mut s = Session::new();
        let good = temp_file(
            "good.json",
            r#"[{"print":{"gcode_state":"RUNNING","mc_percent":12}},"junk"]"#,
        );
        s.read_capture(&good);
        assert_eq!(s.source, Some(Evidence::Capture));
        assert_eq!(s.state.progress_pct, Some(12.0));
        assert_eq!(
            s.note,
            Some(Note::CaptureRead {
                messages: 2,
                skipped: 1
            })
        );
        assert_eq!(
            s.note.as_ref().unwrap().text(Lang::En),
            "2 messages read, 1 could not be read"
        );
        // a file that is not there, one that is not text and one with nothing in it leave the state as it was
        let before = s.state.clone();
        let binary = {
            let mut p = std::env::temp_dir();
            p.push(format!("p3dp-bambu-view-{}-bin.json", std::process::id()));
            std::fs::write(&p, [0xff, 0xfe, 0x00]).unwrap();
            p.to_string_lossy().into_owned()
        };
        let empty = temp_file("empty.json", "[]");
        for path in [
            "this-file-does-not-exist.json".to_string(),
            binary.clone(),
            empty.clone(),
        ] {
            s.read_capture(&path);
            assert!(matches!(s.note, Some(Note::CaptureFailed(_))), "{path}");
            assert_eq!(s.state, before, "{path}");
        }
        assert!(matches!(
            s.note,
            Some(Note::CaptureFailed(ref w)) if w.starts_with("bambu-capture-empty")
        ));
        for p in [good, binary, empty] {
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn a_capture_from_bytes_refuses_what_is_not_text() {
        assert_eq!(
            capture_from_bytes(&[0xff, 0xfe]).unwrap_err(),
            "the file is not text"
        );
        assert!(capture_from_bytes(b"{}").is_ok());
        assert!(capture_from_bytes(b"")
            .unwrap_err()
            .starts_with("bambu-capture-empty"));
    }
}
