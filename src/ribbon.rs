// =============================================================================
// EH3D-PHOENIX-3DP - src/ribbon.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the ribbon of the window holds, without the window. The ribbon has four views, one for each task (prepare, preview, printer and project); each one shows its own captioned
//! groups of buttons, every button with its words, and only what can be done at that moment: a button that would do nothing is not there. The stop is not part of this list: the
//! window draws it first in every view. What does not exist yet is not in the ribbon either; `NOT_YET` lists it for a window of its own, where nothing can be pressed.

use crate::app_state::Tab;
use crate::bambu_view::Panel;
use crate::bambu_words::D;
use crate::glyphs::Glyph;
use crate::i18n::{Lang, Msg};
use crate::panels::{self, id as pid, Cmd};
use crate::suitetext::S;
use eh3d_dock::menu::StdAction;

/// A word of the ribbon in the eight languages, in the order of `Lang::ALL`: en es de fr it ja zh pt.
pub type Word = [&'static str; 8];

/// The word in a language.
pub fn say(word: &Word, lang: Lang) -> &'static str {
    let i = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
    word[i]
}

/// What the direct link to the printer is asked for from the ribbon. The window asks for a confirmation of the ones that need it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BambuAct {
    Connect,
    Disconnect,
    Pause,
    Resume,
    LightOn,
    LightOff,
    Home,
    /// The next message of the made-up printer.
    SimStep,
}

/// What a button does.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// Change the view.
    Show(Tab),
    /// An action of the menus.
    Cmd(Cmd),
    /// Show a panel and bring it to the front.
    Panel(&'static str),
    Bambu(BambuAct),
    ToggleTheme,
    Help,
    Language(Lang),
    /// The window with what does not exist yet.
    NotYet,
}

/// The colour of the drawing of a button: each family has its own, so that it is found at a glance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Plain,
    Accent,
    Amber,
    Green,
    Blue,
    Violet,
    Red,
}

/// A tall button with the words under the drawing, or a short one with the words beside it (two of them make a column).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Big,
    Small,
}

/// The words of a button: a word of the ribbon, or one the program already has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Label {
    Word(&'static Word),
    Msg(Msg),
    Link(D),
    Suite(S),
    /// The title of one of the panels of the Bambu Lab printer.
    Bambu(Panel),
    /// A text that is the same in every language (the name of a language).
    Same(&'static str),
}

impl Label {
    pub fn get(self, lang: Lang) -> &'static str {
        match self {
            Label::Word(w) => say(w, lang),
            Label::Msg(m) => m.tr(lang),
            Label::Link(d) => d.tr(lang),
            Label::Suite(s) => {
                let i = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
                s.words()[i]
            }
            Label::Bambu(p) => p.title().tr(lang),
            Label::Same(t) => t,
        }
    }
}

/// A button of the ribbon. One with entries in `menu` opens a list; the others do `act`.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub label: Label,
    /// The longer words shown under the pointer.
    pub hint: Option<Label>,
    pub glyph: Glyph,
    pub tint: Tint,
    pub size: Size,
    pub act: Option<Act>,
    pub menu: Vec<(Label, Act)>,
    /// The main action of the view.
    pub primary: bool,
    /// In use now.
    pub on: bool,
}

/// A captioned group of buttons.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub caption: &'static Word,
    pub items: Vec<Item>,
}

/// What decides which buttons are there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Facts {
    pub view: Tab,
    pub has_parts: bool,
    pub has_selection: bool,
    pub several_parts: bool,
    pub slicing: bool,
    pub has_plan: bool,
    pub has_server: bool,
    /// The settings allow the direct link to the printer.
    pub link_allowed: bool,
    /// The direct link is open or trying to open.
    pub link_active: bool,
    /// A job is under way on the printer of the direct link.
    pub link_printing: bool,
    /// The direct link reaches the printer.
    pub link_connected: bool,
    /// The switches and the state of the printer let a paused job go on.
    pub link_may_resume: bool,
    /// The switches and the state of the printer let it go home.
    pub link_may_home: bool,
    pub light: bool,
}

impl Default for Facts {
    fn default() -> Facts {
        Facts {
            view: Tab::Prepare,
            has_parts: false,
            has_selection: false,
            several_parts: false,
            slicing: false,
            has_plan: false,
            has_server: false,
            link_allowed: false,
            link_active: false,
            link_printing: false,
            link_connected: false,
            link_may_resume: false,
            link_may_home: false,
            light: false,
        }
    }
}

fn big(label: Label, glyph: Glyph, tint: Tint, act: Act) -> Item {
    Item {
        label,
        hint: None,
        glyph,
        tint,
        size: Size::Big,
        act: Some(act),
        menu: Vec::new(),
        primary: false,
        on: false,
    }
}

fn small(label: Label, glyph: Glyph, tint: Tint, act: Act) -> Item {
    Item {
        size: Size::Small,
        ..big(label, glyph, tint, act)
    }
}

impl Item {
    fn hint(mut self, label: Label) -> Item {
        self.hint = Some(label);
        self
    }

    fn primary(mut self) -> Item {
        self.primary = true;
        self
    }

    fn on(mut self, on: bool) -> Item {
        self.on = on;
        self
    }

    fn list(mut self, entries: Vec<(Label, Act)>) -> Item {
        self.act = None;
        self.menu = entries;
        self
    }
}

fn group(caption: &'static Word, items: Vec<Item>) -> Group {
    Group { caption, items }
}

fn panel(label: &'static Word, glyph: Glyph, tint: Tint, id: &'static str) -> Item {
    small(Label::Word(label), glyph, tint, Act::Panel(id))
}

/// The drawing of a view.
pub fn view_glyph(tab: Tab) -> Glyph {
    match tab {
        Tab::Prepare => Glyph::Cube,
        Tab::Preview => Glyph::Layers,
        Tab::Device => Glyph::Printer,
        Tab::Project => Glyph::Folder,
    }
}

/// The name of a view: the one of its tab, and "Printer" for the one of the machine.
fn view_label(tab: Tab) -> Label {
    match tab {
        Tab::Device => Label::Word(&W_PRINTER),
        _ => Label::Msg(tab.msg()),
    }
}

fn views(now: Tab) -> Group {
    group(
        &C_VIEWS,
        Tab::ALL
            .into_iter()
            .map(|t| {
                let tint = if t == now { Tint::Accent } else { Tint::Plain };
                big(view_label(t), view_glyph(t), tint, Act::Show(t)).on(t == now)
            })
            .collect(),
    )
}

fn slice_item(f: &Facts) -> Option<Item> {
    (f.has_parts && !f.slicing).then(|| {
        big(
            Label::Word(&W_SLICE),
            Glyph::Slice,
            Tint::Accent,
            Act::Cmd(Cmd::Slice),
        )
        .hint(Label::Msg(Msg::SliceNow))
        .primary()
    })
}

fn export_item(f: &Facts) -> Option<Item> {
    f.has_plan.then(|| {
        big(
            Label::Word(&W_EXPORT),
            Glyph::Export,
            Tint::Blue,
            Act::Cmd(Cmd::ExportGcode),
        )
        .hint(Label::Msg(Msg::ExportGcode))
    })
}

fn send_item(f: &Facts) -> Option<Item> {
    (f.has_plan && f.has_server).then(|| {
        big(
            Label::Word(&W_SEND),
            Glyph::Send,
            Tint::Green,
            Act::Cmd(Cmd::SendToQueue),
        )
        .hint(Label::Msg(Msg::SendToQueue))
    })
}

fn prepare_groups(f: &Facts) -> Vec<Group> {
    let mut files = vec![big(
        Label::Word(&W_OPEN),
        Glyph::OpenFiles,
        Tint::Amber,
        Act::Cmd(Cmd::Std(StdAction::Open)),
    )];
    files.push(
        big(
            Label::Word(&W_EXAMPLE),
            Glyph::Goblet,
            Tint::Green,
            Act::Cmd(Cmd::LoadDemo),
        )
        .hint(Label::Msg(Msg::LoadDemo)),
    );
    if f.has_parts {
        files.push(big(
            Label::Word(&W_SAVE),
            Glyph::SaveOut,
            Tint::Blue,
            Act::Cmd(Cmd::Std(StdAction::Save)),
        ));
    }
    let part = |msg: Msg, word: &'static Word, glyph, cmd| {
        big(Label::Word(word), glyph, Tint::Violet, Act::Cmd(cmd)).hint(Label::Msg(msg))
    };
    let mut parts = Vec::new();
    if f.several_parts {
        parts.push(part(Msg::Arrange, &W_ARRANGE, Glyph::Arrange, Cmd::Arrange));
    }
    if f.has_selection {
        parts.push(part(
            Msg::AutoOrient,
            &W_ORIENT,
            Glyph::Orient,
            Cmd::AutoOrient,
        ));
        parts.push(part(
            Msg::Duplicate,
            &W_DUPLICATE,
            Glyph::Duplicate,
            Cmd::Duplicate,
        ));
        parts.push(big(
            Label::Word(&W_REMOVE),
            Glyph::Remove,
            Tint::Red,
            Act::Cmd(Cmd::Remove),
        ));
    }
    let setup = vec![
        panel(&W_OBJECTS, Glyph::List, Tint::Violet, pid::OBJECTS),
        panel(&W_PRINTER, Glyph::Printer, Tint::Blue, pid::PRINTER),
        panel(&W_MATERIAL, Glyph::Spool, Tint::Green, pid::MATERIALS),
        panel(
            &W_SETTINGS,
            Glyph::Sliders,
            Tint::Plain,
            pid::PRINT_SETTINGS,
        ),
    ];
    vec![
        group(&C_FILES, files),
        group(&C_PARTS, parts),
        group(&C_SETUP, setup),
        group(&C_SLICE, slice_item(f).into_iter().collect()),
    ]
}

fn preview_groups(f: &Facts) -> Vec<Group> {
    let mut layers = Vec::new();
    if f.has_plan {
        layers.push(
            big(
                Label::Word(&W_LAYER_UP),
                Glyph::LayerUp,
                Tint::Blue,
                Act::Cmd(Cmd::LayerUp),
            )
            .hint(Label::Msg(Msg::LayerUp)),
        );
        layers.push(
            big(
                Label::Word(&W_LAYER_DOWN),
                Glyph::LayerDown,
                Tint::Blue,
                Act::Cmd(Cmd::LayerDown),
            )
            .hint(Label::Msg(Msg::LayerDown)),
        );
    }
    let show = vec![
        panel(&W_LAYERS, Glyph::Layers, Tint::Blue, pid::PREVIEW),
        panel(&W_FIGURES, Glyph::List, Tint::Violet, pid::GCODE),
        panel(&W_VIEW3D, Glyph::Cube, Tint::Green, pid::VIEW3D),
        panel(&W_CONSOLE, Glyph::Terminal, Tint::Plain, pid::CONSOLE),
    ];
    let output = export_item(f).into_iter().chain(send_item(f)).collect();
    vec![
        group(&C_SLICE, slice_item(f).into_iter().collect()),
        group(&C_LAYERS, layers),
        group(&C_OUTPUT, output),
        group(&C_SHOW, show),
    ]
}

fn printer_groups(f: &Facts) -> Vec<Group> {
    let mut server = Vec::new();
    if f.has_server {
        server.push(
            big(
                Label::Word(&W_REFRESH),
                Glyph::Refresh,
                Tint::Blue,
                Act::Cmd(Cmd::Refresh),
            )
            .hint(Label::Msg(Msg::Refresh)),
        );
    }
    server.extend(send_item(f));
    server.push(panel(&W_MACHINES, Glyph::Server, Tint::Green, pid::DEVICE));
    server.push(panel(&W_STATE, Glyph::Pulse, Tint::Blue, pid::STATUS));
    server.push(panel(&W_QUEUE, Glyph::Queue, Tint::Violet, pid::QUEUE));

    let bambu = |act, word: Label, glyph, tint| big(word, glyph, tint, Act::Bambu(act));
    let mut link = vec![big(
        Label::Link(D::Title),
        Glyph::Sliders,
        Tint::Plain,
        Act::Panel(pid::BAMBU_LINK),
    )];
    if f.link_allowed && !f.link_active {
        link.push(
            bambu(
                BambuAct::Connect,
                Label::Link(D::Connect),
                Glyph::Plug,
                Tint::Green,
            )
            .primary(),
        );
    }
    if f.link_active {
        link.push(bambu(
            BambuAct::Disconnect,
            Label::Link(D::Disconnect),
            Glyph::Unplug,
            Tint::Plain,
        ));
    }
    let mut orders = Vec::new();
    if f.link_connected {
        if f.link_printing {
            orders.push(bambu(
                BambuAct::Pause,
                Label::Link(D::Pause),
                Glyph::Pause,
                Tint::Amber,
            ));
        }
        if f.link_may_resume {
            orders.push(bambu(
                BambuAct::Resume,
                Label::Link(D::Resume),
                Glyph::Play,
                Tint::Green,
            ));
        }
        if f.link_may_home {
            orders.push(bambu(
                BambuAct::Home,
                Label::Link(D::Home),
                Glyph::HomeAxes,
                Tint::Amber,
            ));
        }
        orders.push(small(
            Label::Link(D::LightOnOrder),
            Glyph::LampOn,
            Tint::Amber,
            Act::Bambu(BambuAct::LightOn),
        ));
        orders.push(small(
            Label::Link(D::LightOffOrder),
            Glyph::LampOff,
            Tint::Plain,
            Act::Bambu(BambuAct::LightOff),
        ));
    }
    let views = [
        (Panel::Status, Glyph::Pulse, Tint::Green),
        (Panel::Temperatures, Glyph::Thermometer, Tint::Red),
        (Panel::Progress, Glyph::Progress, Tint::Blue),
        (Panel::Ams, Glyph::Trays, Tint::Violet),
        (Panel::Errors, Glyph::Alert, Tint::Amber),
    ];
    let mut watch = vec![big(
        Label::Word(&W_BAMBU_VIEWS),
        Glyph::Eye,
        Tint::Blue,
        Act::NotYet,
    )
    .list(
        views
            .iter()
            .map(|(p, _, _)| (Label::Bambu(*p), Act::Panel(panels::bambu_panel_id(*p))))
            .collect(),
    )];
    // the made-up printer feeds the same panels while no printer is linked
    if !f.link_active {
        watch.push(
            big(
                Label::Word(&W_SIMULATE),
                Glyph::Next,
                Tint::Plain,
                Act::Bambu(BambuAct::SimStep),
            )
            .hint(Label::Bambu(Panel::Status)),
        );
    }
    vec![
        group(&C_SERVER, server),
        group(&C_LINK, link),
        group(&C_ORDERS, orders),
        group(&C_WATCH, watch),
    ]
}

fn project_groups() -> Vec<Group> {
    let entry = |word: &'static Word, hint: S, glyph, tint, cmd| {
        big(Label::Word(word), glyph, tint, Act::Cmd(cmd)).hint(Label::Suite(hint))
    };
    let project = vec![
        entry(
            &W_OPEN,
            S::MenuOpen,
            Glyph::OpenFiles,
            Tint::Amber,
            Cmd::SuiteOpen,
        ),
        entry(
            &W_SAVE,
            S::MenuSave,
            Glyph::SaveOut,
            Tint::Blue,
            Cmd::SuiteSave,
        ),
        entry(
            &W_SAVE_AS,
            S::MenuSaveAs,
            Glyph::Suite,
            Tint::Blue,
            Cmd::SuiteSaveAs,
        ),
    ];
    let files = vec![
        entry(
            &W_IMPORT,
            S::MenuImport,
            Glyph::Import,
            Tint::Green,
            Cmd::SuiteImport,
        ),
        entry(
            &W_TAKE,
            S::MenuTake,
            Glyph::Take,
            Tint::Violet,
            Cmd::SuiteTake,
        ),
        entry(
            &W_EXTRACT,
            S::MenuExtract,
            Glyph::Extract,
            Tint::Violet,
            Cmd::SuiteExtract,
        ),
        entry(
            &W_BRANCHES,
            S::MenuBranches,
            Glyph::Branches,
            Tint::Plain,
            Cmd::SuiteBranches,
        ),
    ];
    let show = vec![
        panel(&W_PROJECT, Glyph::Folder, Tint::Blue, pid::PROJECT),
        panel(&W_ATTACHMENTS, Glyph::Clip, Tint::Plain, pid::ATTACHMENTS),
        panel(&W_CONSOLE, Glyph::Terminal, Tint::Plain, pid::CONSOLE),
    ];
    vec![
        group(&C_PROJECT, project),
        group(&C_BRANCH_FILES, files),
        group(&C_SHOW, show),
    ]
}

/// The groups of the ribbon for what is going on: the four views, those of the view in use and the window. A group with nothing in it is left out.
pub fn groups(f: &Facts) -> Vec<Group> {
    let mut out = vec![views(f.view)];
    out.extend(match f.view {
        Tab::Prepare => prepare_groups(f),
        Tab::Preview => preview_groups(f),
        Tab::Device => printer_groups(f),
        Tab::Project => project_groups(),
    });
    let mut window = Vec::new();
    if matches!(f.view, Tab::Prepare | Tab::Preview) {
        window.push(
            small(
                Label::Word(&W_FIT),
                Glyph::FitScreen,
                Tint::Blue,
                Act::Cmd(Cmd::FitView),
            )
            .hint(Label::Msg(Msg::ViewFit)),
        );
        window.push(
            small(
                Label::Word(&W_RESET_VIEW),
                Glyph::Eye,
                Tint::Plain,
                Act::Cmd(Cmd::ResetView),
            )
            .hint(Label::Msg(Msg::ViewReset)),
        );
    }
    let (word, glyph) = if f.light {
        (&W_DARK, Glyph::Moon)
    } else {
        (&W_LIGHT, Glyph::Sun)
    };
    window.push(small(
        Label::Word(word),
        glyph,
        Tint::Plain,
        Act::ToggleTheme,
    ));
    window.push(
        small(
            Label::Word(&W_LANGUAGE),
            Glyph::Globe,
            Tint::Blue,
            Act::Help,
        )
        .list(
            Lang::ALL
                .into_iter()
                .map(|l| (Label::Same(l.native_name()), Act::Language(l)))
                .collect(),
        ),
    );
    window.push(small(
        Label::Word(&W_HELP),
        Glyph::Question,
        Tint::Plain,
        Act::Help,
    ));
    window.push(small(
        Label::Word(&W_LATER),
        Glyph::Later,
        Tint::Plain,
        Act::NotYet,
    ));
    out.push(group(&C_WINDOW, window));
    out.retain(|g| !g.items.is_empty());
    out
}

macro_rules! words {
    ($($name:ident => [$($text:expr),+ $(,)?],)+) => {
        $(pub const $name: Word = [$($text),+];)+
        /// Every word and caption of the ribbon, for the tests.
        pub const ALL_WORDS: &[&Word] = &[$(&$name),+];
    };
}

// en, es, de, fr, it, ja, zh, pt (of Portugal)
words! {
    C_VIEWS => ["Views", "Vistas", "Ansichten", "Vues", "Viste", "ビュー", "视图", "Vistas"],
    C_FILES => ["Files", "Archivos", "Dateien", "Fichiers", "File", "ファイル", "文件", "Ficheiros"],
    C_PARTS => ["Parts", "Piezas", "Teile", "Pièces", "Pezzi", "パーツ", "零件", "Peças"],
    C_SETUP => ["Job setup", "Preparación", "Einrichtung", "Réglage", "Impostazione", "設定", "作业设置", "Preparação"],
    C_SLICE => ["Slice", "Laminado", "Slicen", "Découpe", "Slicing", "スライス", "切片", "Fatiamento"],
    C_LAYERS => ["Layers", "Capas", "Schichten", "Couches", "Strati", "レイヤー", "层", "Camadas"],
    C_OUTPUT => ["Output", "Salida", "Ausgabe", "Sortie", "Uscita", "出力", "输出", "Saída"],
    C_SHOW => ["Show", "Mostrar", "Anzeigen", "Afficher", "Mostra", "表示", "显示", "Mostrar"],
    C_SERVER => ["Server", "Servidor", "Server", "Serveur", "Server", "サーバー", "服务器", "Servidor"],
    C_LINK => ["Bambu, direct", "Bambu directo", "Bambu direkt", "Bambu direct", "Bambu diretto", "Bambu 直接", "Bambu 直连", "Bambu direto"],
    C_ORDERS => ["Printer", "Impresora", "Drucker", "Imprimante", "Stampante", "プリンター", "打印机", "Impressora"],
    C_WATCH => ["Watch", "Observar", "Beobachten", "Suivi", "Controllo", "監視", "监视", "Vigiar"],
    C_PROJECT => ["Suite project", "Proyecto", "Projekt", "Projet", "Progetto", "プロジェクト", "项目", "Projeto"],
    C_BRANCH_FILES => ["Branches", "Ramas", "Zweige", "Branches", "Rami", "ブランチ", "分支", "Ramos"],
    C_WINDOW => ["Window", "Ventana", "Fenster", "Fenêtre", "Finestra", "ウィンドウ", "窗口", "Janela"],
    W_OPEN => ["Open", "Abrir", "Öffnen", "Ouvrir", "Apri", "開く", "打开", "Abrir"],
    W_EXAMPLE => ["Example", "Ejemplo", "Beispiel", "Exemple", "Esempio", "サンプル", "示例", "Exemplo"],
    W_SAVE => ["Save", "Guardar", "Speichern", "Enregistrer", "Salva", "保存", "保存", "Guardar"],
    W_SAVE_AS => ["Save as", "Guardar como", "Speichern unter", "Enregistrer sous", "Salva come", "別名で保存", "另存为", "Guardar como"],
    W_ARRANGE => ["Arrange", "Ordenar", "Anordnen", "Disposer", "Disponi", "整列", "排列", "Dispor"],
    W_ORIENT => ["Orient", "Orientar", "Ausrichten", "Orienter", "Orienta", "向き調整", "定向", "Orientar"],
    W_DUPLICATE => ["Duplicate", "Duplicar", "Duplizieren", "Dupliquer", "Duplica", "複製", "复制", "Duplicar"],
    W_REMOVE => ["Remove", "Quitar", "Entfernen", "Retirer", "Rimuovi", "削除", "移除", "Remover"],
    W_OBJECTS => ["Objects", "Objetos", "Objekte", "Objets", "Oggetti", "オブジェクト", "对象", "Objetos"],
    W_PRINTER => ["Printer", "Impresora", "Drucker", "Imprimante", "Stampante", "プリンター", "打印机", "Impressora"],
    W_MATERIAL => ["Material", "Material", "Material", "Matériau", "Materiale", "材料", "材料", "Material"],
    W_SETTINGS => ["Settings", "Ajustes", "Einstellungen", "Réglages", "Impostazioni", "設定", "设置", "Definições"],
    W_SLICE => ["Slice", "Laminar", "Slicen", "Découper", "Elabora", "スライス", "切片", "Fatiar"],
    W_LAYER_UP => ["Layer up", "Subir capa", "Schicht hoch", "Couche haut", "Strato su", "上の層", "上一层", "Subir camada"],
    W_LAYER_DOWN => ["Layer down", "Bajar capa", "Schicht runter", "Couche bas", "Strato giù", "下の層", "下一层", "Descer camada"],
    W_EXPORT => ["Export", "Exportar", "Exportieren", "Exporter", "Esporta", "書き出し", "导出", "Exportar"],
    W_SEND => ["Send to queue", "Enviar a cola", "An Warteschlange", "Mettre en file", "Metti in coda", "キューへ送る", "发送到队列", "Enviar à fila"],
    W_LAYERS => ["Layers", "Capas", "Schichten", "Couches", "Strati", "レイヤー", "层", "Camadas"],
    W_FIGURES => ["Figures", "Cifras", "Kennzahlen", "Chiffres", "Dati", "数値", "数据", "Valores"],
    W_VIEW3D => ["3D view", "Vista 3D", "3D-Ansicht", "Vue 3D", "Vista 3D", "3D表示", "3D视图", "Vista 3D"],
    W_CONSOLE => ["Console", "Consola", "Konsole", "Console", "Console", "コンソール", "控制台", "Consola"],
    W_REFRESH => ["Refresh", "Actualizar", "Aktualisieren", "Actualiser", "Aggiorna", "更新", "刷新", "Atualizar"],
    W_MACHINES => ["Machines", "Máquinas", "Maschinen", "Machines", "Macchine", "機器", "机器", "Máquinas"],
    W_STATE => ["State", "Estado", "Status", "État", "Stato", "状態", "状态", "Estado"],
    W_QUEUE => ["Queue", "Cola", "Warteschlange", "File", "Coda", "キュー", "队列", "Fila"],
    W_BAMBU_VIEWS => ["Panels", "Paneles", "Ansichten", "Panneaux", "Pannelli", "パネル", "面板", "Painéis"],
    W_SIMULATE => ["Simulator step", "Paso simulado", "Simulatorschritt", "Pas simulé", "Passo simulato", "模擬を進める", "模拟一步", "Passo simulado"],
    W_IMPORT => ["Import", "Importar", "Importieren", "Importer", "Importa", "取り込み", "导入", "Importar"],
    W_TAKE => ["Take file", "Tomar archivo", "Datei holen", "Prendre", "Preleva", "取得", "取用", "Obter ficheiro"],
    W_EXTRACT => ["Extract", "Extraer", "Entpacken", "Extraire", "Estrai", "展開", "提取", "Extrair"],
    W_BRANCHES => ["Branches", "Ramas", "Zweige", "Branches", "Rami", "ブランチ", "分支", "Ramos"],
    W_PROJECT => ["Project", "Proyecto", "Projekt", "Projet", "Progetto", "プロジェクト", "项目", "Projeto"],
    W_ATTACHMENTS => ["Attachments", "Adjuntos", "Anhänge", "Pièces jointes", "Allegati", "添付", "附件", "Anexos"],
    W_FIT => ["Fit view", "Ajustar vista", "Einpassen", "Ajuster vue", "Adatta vista", "全体表示", "适应窗口", "Ajustar vista"],
    W_RESET_VIEW => ["Reset view", "Vista inicial", "Ansicht zurück", "Vue initiale", "Vista iniziale", "表示を戻す", "重置视图", "Repor vista"],
    W_LIGHT => ["Light theme", "Tema claro", "Helles Design", "Thème clair", "Tema chiaro", "明るい表示", "浅色主题", "Tema claro"],
    W_DARK => ["Dark theme", "Tema oscuro", "Dunkles Design", "Thème sombre", "Tema scuro", "暗い表示", "深色主题", "Tema escuro"],
    W_LANGUAGE => ["Language", "Idioma", "Sprache", "Langue", "Lingua", "言語", "语言", "Idioma"],
    W_HELP => ["Help", "Ayuda", "Hilfe", "Aide", "Guida", "ヘルプ", "帮助", "Ajuda"],
    W_LATER => ["Not yet", "Aún no", "Noch nicht", "Pas encore", "Non ancora", "未対応", "尚未提供", "Ainda não"],
    W_NOT_YET_TITLE => ["Not available yet", "Aún no disponible", "Noch nicht verfügbar", "Pas encore disponible", "Non ancora disponibile", "まだ利用できません", "尚未提供", "Ainda não disponível"],
    W_NOT_YET_HINT => ["Planned and not in this version. Nothing here can be pressed.", "Previsto y todavía no incluido en esta versión. Nada de aquí se puede pulsar.", "Geplant, aber nicht in dieser Version. Nichts davon lässt sich anklicken.", "Prévu mais absent de cette version. Rien ici ne peut être activé.", "Previsto ma non presente in questa versione. Nulla qui si può premere.", "予定されていますが、この版にはありません。ここは押せません。", "已列入计划，本版本尚未提供。此处内容无法点击。", "Previsto mas ainda não incluído nesta versão. Nada aqui pode ser premido."],
    W_ALWAYS => ["Always at hand", "Siempre a mano", "Immer griffbereit", "Toujours à portée", "Sempre a portata", "常時使用可能", "随时可用", "Sempre à mão"],
    W_STOP => ["STOP", "PARAR", "STOPP", "ARRÊT", "STOP", "停止", "急停", "PARAR"],
    W_NOTHING_TO_STOP => ["No machine is connected: there is nothing to stop from here.", "No hay ninguna máquina conectada: desde aquí no hay nada que parar.", "Keine Maschine verbunden: Von hier aus gibt es nichts zu stoppen.", "Aucune machine connectée : il n'y a rien à arrêter d'ici.", "Nessuna macchina collegata: da qui non c'è nulla da fermare.", "接続された機器がないため、ここから停止するものはありません。", "未连接任何机器：此处没有可停止的对象。", "Não há nenhuma máquina ligada: não há nada para parar a partir daqui."],
    W_STOP_SERVER_SENDING => ["Server: sending the stop, no answer yet. If the printer goes on, use its own stop.", "Servidor: enviando la parada, sin respuesta todavía. Si la impresora sigue, use su propia parada.", "Server: Stopp wird gesendet, noch keine Antwort. Läuft der Drucker weiter, seinen eigenen Stopp benutzen.", "Serveur : envoi de l'arrêt, pas encore de réponse. Si l'imprimante continue, utilisez son propre arrêt.", "Server: invio dell'arresto, ancora nessuna risposta. Se la stampante continua, usare il suo arresto.", "サーバー：停止を送信中で、まだ応答がありません。プリンターが動き続ける場合は本体の停止を使ってください。", "服务器：正在发送停止指令，尚无回应。如果打印机仍在运行，请使用打印机自身的急停。", "Servidor: a enviar a paragem, ainda sem resposta. Se a impressora continuar, use a paragem dela."],
    W_STOP_SERVER_CONFIRMED => ["Server: stop confirmed at the printer.", "Servidor: parada confirmada en la impresora.", "Server: Stopp am Drucker bestätigt.", "Serveur : arrêt confirmé sur l'imprimante.", "Server: arresto confermato sulla stampante.", "サーバー：プリンターで停止が確認されました。", "服务器：打印机已确认停止。", "Servidor: paragem confirmada na impressora."],
    W_STOP_SERVER_FAILED => ["Server: the stop has NOT been confirmed at the printer. Use the printer's own stop.", "Servidor: la parada NO se ha confirmado en la impresora. Use la parada de la máquina.", "Server: Der Stopp ist am Drucker NICHT bestätigt. Benutzen Sie den Stopp der Maschine.", "Serveur : l'arrêt n'est PAS confirmé sur l'imprimante. Utilisez l'arrêt de la machine.", "Server: l'arresto NON è confermato sulla stampante. Usare l'arresto della macchina.", "サーバー：プリンターでの停止は確認できていません。本体の停止を使ってください。", "服务器：未能确认打印机已停止。请使用打印机自身的急停。", "Servidor: a paragem NÃO foi confirmada na impressora. Use a paragem da máquina."],
    W_STOP_SERVER_NO_PRINTER => ["Server: it lists no 3D printer, so no stop was sent through it.", "Servidor: no tiene ninguna impresora 3D, así que no se ha enviado ninguna parada por él.", "Server: Er führt keinen 3D-Drucker, es wurde kein Stopp darüber gesendet.", "Serveur : aucune imprimante 3D dans sa liste, aucun arrêt n'a été envoyé par lui.", "Server: non elenca alcuna stampante 3D, nessun arresto è stato inviato tramite esso.", "サーバー：3Dプリンターが登録されていないため、停止は送信されていません。", "服务器：未列出任何3D打印机，未经由它发送停止指令。", "Servidor: não tem nenhuma impressora 3D, pelo que não foi enviada nenhuma paragem por ele."],
    W_STOP_DIRECT_SENDING => ["Direct link: sending the stop.", "Enlace directo: enviando la parada.", "Direktverbindung: Stopp wird gesendet.", "Liaison directe : envoi de l'arrêt.", "Collegamento diretto: invio dell'arresto.", "直接接続：停止を送信中です。", "直连：正在发送停止指令。", "Ligação direta: a enviar a paragem."],
    W_STOP_DIRECT_SENT => ["Direct link: stop sent; the printer does not confirm it.", "Enlace directo: parada enviada; la impresora no la confirma.", "Direktverbindung: Stopp gesendet; der Drucker bestätigt ihn nicht.", "Liaison directe : arrêt envoyé ; l'imprimante ne le confirme pas.", "Collegamento diretto: arresto inviato; la stampante non lo conferma.", "直接接続：停止を送信しました。プリンターは確認を返しません。", "直连：停止指令已发送；打印机不会确认。", "Ligação direta: paragem enviada; a impressora não a confirma."],
    W_STOP_DIRECT_FAILED => ["Direct link: the stop has NOT arrived. Use the printer's own stop.", "Enlace directo: la parada NO ha llegado. Use la parada de la máquina.", "Direktverbindung: Der Stopp ist NICHT angekommen. Benutzen Sie den Stopp der Maschine.", "Liaison directe : l'arrêt n'est PAS arrivé. Utilisez l'arrêt de la machine.", "Collegamento diretto: l'arresto NON è arrivato. Usare l'arresto della macchina.", "直接接続：停止は届いていません。本体の停止を使ってください。", "直连：停止指令未送达。请使用打印机自身的急停。", "Ligação direta: a paragem NÃO chegou. Use a paragem da máquina."],
}

/// What is not in the program yet (`docs/NOT_YET.md`), in short words: it is listed in a window of its own, turned off.
pub const NOT_YET: [Word; 5] = [
    [
        "Tree supports",
        "Soportes en árbol",
        "Baumstützen",
        "Supports arborescents",
        "Supporti ad albero",
        "ツリーサポート",
        "树状支撑",
        "Suportes em árvore",
    ],
    [
        "Paint colours on a surface",
        "Pintar colores sobre una superficie",
        "Farben auf eine Fläche malen",
        "Peindre des couleurs sur une surface",
        "Dipingere colori su una superficie",
        "表面への色の塗り分け",
        "在表面上涂色",
        "Pintar cores numa superfície",
    ],
    [
        "Several plates in one project",
        "Varias bandejas en un proyecto",
        "Mehrere Platten in einem Projekt",
        "Plusieurs plateaux dans un projet",
        "Più piatti in un progetto",
        "1つのプロジェクトに複数プレート",
        "一个项目中的多个构建板",
        "Várias bandejas num projeto",
    ],
    [
        "PrusaLink, Duet and resin printers",
        "Impresoras PrusaLink, Duet y de resina",
        "PrusaLink-, Duet- und Harzdrucker",
        "Imprimantes PrusaLink, Duet et à résine",
        "Stampanti PrusaLink, Duet e a resina",
        "PrusaLink・Duet・光造形プリンター",
        "PrusaLink、Duet 和光固化打印机",
        "Impressoras PrusaLink, Duet e de resina",
    ],
    [
        "Guided calibrations",
        "Calibraciones guiadas",
        "Geführte Kalibrierungen",
        "Calibrations guidées",
        "Calibrazioni guidate",
        "ガイド付きキャリブレーション",
        "引导式校准",
        "Calibrações guiadas",
    ],
];

#[cfg(test)]
mod tests {
    use super::*;

    fn acts(f: &Facts) -> Vec<Act> {
        groups(f)
            .iter()
            .flat_map(|g| &g.items)
            .flat_map(|i| {
                i.act
                    .iter()
                    .cloned()
                    .chain(i.menu.iter().map(|(_, a)| a.clone()))
            })
            .collect()
    }

    fn everything(view: Tab) -> Facts {
        Facts {
            view,
            has_parts: true,
            has_selection: true,
            several_parts: true,
            has_plan: true,
            has_server: true,
            link_allowed: true,
            link_active: true,
            link_printing: true,
            link_connected: true,
            link_may_resume: true,
            link_may_home: true,
            ..Facts::default()
        }
    }

    #[test]
    fn every_word_is_written_in_the_eight_languages() {
        for word in ALL_WORDS.iter().copied().chain(NOT_YET.iter()) {
            for lang in Lang::ALL {
                assert!(!say(word, lang).trim().is_empty(), "{lang:?} {word:?}");
            }
        }
        assert_eq!(say(&W_OPEN, Lang::Pt), "Abrir");
        assert_eq!(say(&C_FILES, Lang::Pt), "Ficheiros");
        assert_eq!(say(&C_FILES, Lang::Ja), "ファイル");
    }

    #[test]
    fn every_button_of_every_view_has_its_words_and_does_something() {
        for view in Tab::ALL {
            for facts in [
                everything(view),
                Facts {
                    view,
                    ..Facts::default()
                },
            ] {
                for g in groups(&facts) {
                    assert!(!g.items.is_empty(), "{view:?}");
                    for item in &g.items {
                        for lang in Lang::ALL {
                            assert!(!item.label.get(lang).is_empty(), "{view:?} {item:?}");
                        }
                        assert_ne!(item.act.is_some(), !item.menu.is_empty(), "{item:?}");
                    }
                }
            }
        }
    }

    /// A button that would do nothing is not in the ribbon: it appears when it can be used.
    #[test]
    fn a_button_is_there_only_when_it_can_be_used() {
        let nothing = acts(&Facts::default());
        for cmd in [
            Cmd::Slice,
            Cmd::Arrange,
            Cmd::AutoOrient,
            Cmd::Duplicate,
            Cmd::Remove,
            Cmd::Std(StdAction::Save),
        ] {
            assert!(!nothing.contains(&Act::Cmd(cmd.clone())), "{cmd:?}");
            assert!(
                acts(&everything(Tab::Prepare)).contains(&Act::Cmd(cmd.clone())),
                "{cmd:?}"
            );
        }
        let empty = acts(&Facts {
            view: Tab::Preview,
            ..Facts::default()
        });
        for cmd in [Cmd::LayerUp, Cmd::ExportGcode, Cmd::SendToQueue] {
            assert!(!empty.contains(&Act::Cmd(cmd.clone())), "{cmd:?}");
            assert!(acts(&everything(Tab::Preview)).contains(&Act::Cmd(cmd)));
        }
    }

    #[test]
    fn the_orders_of_the_printer_appear_only_with_a_link_that_can_take_them() {
        let printer = |f: Facts| {
            acts(&Facts {
                view: Tab::Device,
                ..f
            })
        };
        let off = printer(Facts::default());
        for a in [
            BambuAct::Connect,
            BambuAct::Disconnect,
            BambuAct::Pause,
            BambuAct::Resume,
            BambuAct::Home,
            BambuAct::LightOn,
        ] {
            assert!(!off.contains(&Act::Bambu(a)), "{a:?}");
        }
        // the panel of the link is always there: it is how the link is set up
        assert!(off.contains(&Act::Panel(pid::BAMBU_LINK)));
        assert!(off.contains(&Act::Bambu(BambuAct::SimStep)));
        let allowed = printer(Facts {
            link_allowed: true,
            ..Facts::default()
        });
        assert!(allowed.contains(&Act::Bambu(BambuAct::Connect)));
        let idle = printer(Facts {
            link_allowed: true,
            link_active: true,
            link_connected: true,
            ..Facts::default()
        });
        assert!(idle.contains(&Act::Bambu(BambuAct::Disconnect)));
        assert!(idle.contains(&Act::Bambu(BambuAct::LightOn)));
        for a in [
            BambuAct::Connect,
            BambuAct::Pause,
            BambuAct::Resume,
            BambuAct::Home,
            BambuAct::SimStep,
        ] {
            assert!(!idle.contains(&Act::Bambu(a)), "{a:?}");
        }
    }

    /// Every panel of the program that the ribbon names exists, and the stop is not one of its buttons (the window draws it first, in every view).
    #[test]
    fn the_views_name_panels_that_exist_and_the_stop_is_apart() {
        let defined: Vec<String> = panels::defs().into_iter().map(|d| d.id).collect();
        let mut reached = Vec::new();
        for view in Tab::ALL {
            for act in acts(&everything(view)) {
                assert_ne!(act, Act::Cmd(Cmd::EmergencyStop));
                if let Act::Panel(id) = act {
                    assert!(defined.iter().any(|p| p == id), "{id}");
                    reached.push(id);
                }
            }
        }
        for id in pid::ALL {
            assert!(reached.contains(&id), "no button reaches the panel {id}");
        }
    }
}
