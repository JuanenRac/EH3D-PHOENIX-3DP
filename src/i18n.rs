// =============================================================================
// EH3D-PHOENIX-3DP - src/i18n.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The texts of the program in the eight languages (English, Spanish, German, French, Italian, Japanese, Chinese and European Portuguese). A text with `{}` has the
//! value put in its place by `fill`. The codes of error and the keys of the settings are never translated.

use p3dp_link::JobState;

/// The languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    En,
    Es,
    De,
    Fr,
    It,
    Ja,
    Zh,
    Pt,
}

impl Lang {
    pub const ALL: [Lang; 8] = [
        Lang::En,
        Lang::Es,
        Lang::De,
        Lang::Fr,
        Lang::It,
        Lang::Ja,
        Lang::Zh,
        Lang::Pt,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Es => "es",
            Lang::De => "de",
            Lang::Fr => "fr",
            Lang::It => "it",
            Lang::Ja => "ja",
            Lang::Zh => "zh",
            Lang::Pt => "pt",
        }
    }

    /// The name of the language in itself.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Es => "Español",
            Lang::De => "Deutsch",
            Lang::Fr => "Français",
            Lang::It => "Italiano",
            Lang::Ja => "日本語",
            Lang::Zh => "中文",
            Lang::Pt => "Português",
        }
    }

    /// The language of a code such as `es`, `pt-PT` or `zh_CN` (anything after the first two letters is ignored).
    pub fn from_code(code: &str) -> Option<Lang> {
        let c = code.trim().to_ascii_lowercase();
        let two: String = c.chars().take(2).collect();
        Lang::ALL.into_iter().find(|l| l.code() == two)
    }

    /// The language to start in: the code given, else the one of the environment variables, else English.
    pub fn detect(given: Option<&str>, env_value: Option<&str>) -> Lang {
        given
            .and_then(Lang::from_code)
            .or_else(|| env_value.and_then(Lang::from_code))
            .unwrap_or(Lang::En)
    }
}

/// The messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Msg {
    TabPrepare,
    TabPreview,
    TabDevice,
    TabProject,
    Printer,
    Model,
    Open,
    Save,
    Path,
    Triangles,
    Volume,
    Size,
    FitsYes,
    FitsNo,
    NotWatertight,
    Degenerate,
    Inverted,
    VerifiedNo,
    VerifiedYes,
    Limits,
    Nozzle,
    Bed,
    Chamber,
    NoChamber,
    SimulatorOnly,
    BambuExperimental,
    ModeServer,
    ModeStandalone,
    ModeNotConfigured,
    Language,
    State,
    Progress,
    NoModel,
    Loaded,
    Saved,
    Problem,
    Safety,
    PanelFilament,
    PanelInfill,
    PanelSupports,
    PanelSeam,
    PanelBridges,
    PanelLayers,
    PanelEstimate,
    PanelResin,
    PanelGcodeFile,
    PatternRectilinear,
    PatternGrid,
    PatternGyroid,
    SeamNearest,
    SeamAligned,
    SeamRear,
    SupportsOff,
    SupportsBed,
    SupportsEverywhere,
    BridgeTooLong,
    ZHop,
    FanRamp,
    WidthVariation,
    EstimateAbout,
    ResinExposure,
    ResinLayers,
    ClosedFormat,
    LimitsFromMaker,
    LimitsConservative,
    LimitsOwner,
    ViewOrbit,
    ViewPan,
    ViewZoom,
    ViewSelectBox,
    ViewLayerRange,
    ViewReset,
    ViewFit,
    FilterSearch,
    FilterTechnology,
    TechFdm,
    TechResin,
    FilterAll,
    FilamentMaterial,
    FilamentCompatible,
    PrintersShown,
    SliceNow,
    SliceSummary,
    KindPerimeters,
    KindInfill,
    KindSolid,
    KindAdhesion,
    LayerOnlyOne,
    LayerAll,
    ServerPanelTitle,
    QueueTitle,
    QueueEmpty,
    JobStart,
    JobConfirmStart,
    Confirm,
    CancelAction,
    JobPause,
    JobResume,
    JobCancel,
    EmergencyStop,
    Refresh,
    NoServerSet,
    MachinesTitle,
    ProjectObjects,
    ProjectPlates,
    ProjectMadeBy,
    ShortcutsTitle,
    SchemeFamily,
    SchemeOwn,
    ReportMaterial,
    ReportCost,
    ReportTime,
    ReportShortLayers,
    ReportSlowestLayers,
    ReportTravel,
    ReportResin,
    ReportNone,
    ThumbnailLine,
    NoticeLimitRaised,
    NoticeAboveMaker,
    NoticeVerificationCleared,
    ProgressAtLayer,
    ViewTravel,
    PanelProcess,
    PanelObjects,
    ObjectPlacement,
    ObjectRotation,
    ObjectScale,
    SizeMm,
    KeepProportions,
    AutoOrient,
    Arrange,
    Duplicate,
    Remove,
    ResetObject,
    ViewCorner,
    ViewTop,
    ViewBottom,
    ViewFront,
    ViewBack,
    ViewLeft,
    ViewRight,
    WarnOutOfBed,
    WarnOverlap,
    WarnLeftOut,
    Slicing,
    SliceFinished,
    NoPlanYet,
    EstTime,
    EstMaterial,
    EstCost,
    EstLayers,
    ThemeName,
    ThemeDark,
    ThemeLight,
    HelpTitle,
    HintPrepare,
    HintPreview,
    HintDevice,
    ShowHints,
    PanelLimits,
    LimitNozzle,
    LimitBed,
    LimitChamber,
    ApplyLimits,
    BackToCatalog,
    LimitsMine,
    LimitsSaved,
    SessionOnly,
    SimBanner,
    MachineGone,
    DiscardTitle,
    DiscardText,
    DiscardSave,
    DiscardDont,
    PlanStale,
    WrongMachine,
    AutoStartOff,
    AutoStartOn,
    QueueRules,
    RuleRefused,
    RuleAllowed,
    LoadDemo,
    EmptyBedHint,
    BedSize,
    GridSpacing,
    ArrangeGap,
    ArrangeOnAdd,
    NoFilamentChosen,
    NothingSelected,
    PartsCount,
    StalePlan,
    SettingsTitle,
    NextTab,
    PreviousTab,
    LayerUp,
    LayerDown,
    SearchHint,
    OpenModelHint,
    SaveToLabel,
    OpenFromLabel,
    SavePathHint,
    OpenPathHint,
    EstimatesPending,
    ViewPeekInside,
    DeviceTemperatures,
    DevicePrintTitle,
    DeviceNoPrint,
    DeviceNoHeaters,
    DeviceReadAgo,
    DeviceTimeLeft,
    DevicePower,
    SettingsFileTitle,
    PanelStatus,
    SendToQueue,
    ExportGcode,
    ExportToLabel,
    ExportPathHint,
    Exported,
    NothingToExport,
    UpdatesViaUpdater,
    OpenTypePath,
    SaveTypePath,
    FilamentSearchHint,
    FilamentMaker,
    FilamentsShown,
    PfTitle,
    PfNoFilament,
    PfClear,
    PfNozzleTemp,
    PfBedTemp,
    PfFlow,
    PfDry,
    PfHardened,
    PfEnclosure,
    PfDirectDrive,
    NozzleHardened,
    ReportTimeByKind,
    KindOther,
    FitSize,
    FitYes,
    FitNo,
    FitTurned,
    FitDefaultHeight,
    FitSpeed,
    FitAccel,
    FitFlow,
    FitNozzle,
    FitFilamentDiameter,
    FitNoFigures,
    FitUnchecked,
    NoteFilament,
    NoteFilamentFlow,
    HeldMachineFlow,
    HeldOwnGcode,
    WarnThin,
    ColdNozzle,
    WarnBodies,
    MultiChange,
    MultiTool,
    MultiTitle,
    MultiToolsHint,
    MultiChangesHint,
    MultiSettingsHint,
    MultiOffsetsHint,
    MultiPaintHint,
    SuiteFilamentFromProject,
    SuiteFilamentKept,
    SuiteFilamentProjectUsed,
    SuiteFilamentChooseTitle,
    SuiteFilamentColSetting,
    SuiteFilamentColDatabase,
    SuiteFilamentColProject,
    SuiteFilamentUseDatabase,
    SuiteFilamentUseProject,
    SeqOrder,
    SeqClear,
    SeqHit,
    SeqStepHead,
    SeqStepGantry,
    OutNotBambu,
    OutOther3mf,
    PackageNotTried,
    PackageLoose,
    PackageSumOk,
    PackageSumBad,
    PackageSumMissing,
    CopiesNoRoom,
    BlockAllowed,
    HeldTitle,
    HeldNothing,
    LblProcess,
    ProcessAsTyped,
    ProcessDraft,
    ProcessStandard,
    ProcessFine,
    ProcessStrong,
    LblStartGcode,
    LblEndGcode,
    ExportKinds,
    SuiteSliceAgain,
    SuiteFilePath,
    SuiteFolderPath,
    SuitePrinterUnknown,
    SuiteFilamentUnknown,
    SuiteSaveFirst,
    ProjectProgramTitle,
    ProjectProgramReadOnly,
    ProjectProgramLines,
    ProjectProgramHeatOk,
    ProjectProgramHeatBad,
    ProjectProgramLine,
    ProjectProgramNoPrinter,
    ProjectProgramNotText,
    ProjectBlocksUse,
    ProjectBlocksRemove,
    ProjectBlocksLines,
    ProjectBlocksNote,
    ProjectProgramMovesOk,
    ProjectProgramMovesBad,
    ProjectProgramMoveLine,
    ProjectProgramUnfollowed,
    ProjectProgramRisks,
    RiskProtection,
    RiskPosition,
    RiskSettings,
    RiskFirmware,
    ProjectProgramShowLayers,
    ProjectProgramLayer,
    ProjectProgramNoLayers,
    SuiteProfileLowered,
    SuiteProfileNotRaised,
    SuiteProfileOther,
    QualityTitle,
    SeamCorner,
    QualityOuterFirst,
    QualityOverhang,
    QualityOverlap,
    QualityInterface,
    QualityWipe,
    QualityCrossing,
    QualityFirstNozzle,
    QualityFirstBed,
    QualitySkirt,
    QualityMarks,
    QualityPauses,
    QualityPausesBad,
    ProjectProgramSpeedOk,
    ProjectProgramSpeedBad,
    ProjectProgramNoTopSpeed,
    ProjectProgramAccelOk,
    ProjectProgramAccelBad,
    ProjectProgramNoAccel,
    ProjectProgramFilamentBad,
    ProjectProgramPauses,
    ReadMissingEndsolid,
    ReadLeftOut,
    ReadPaintedPartly,
    ResinNotTested,
    DeviceLivePushed,
    DeviceLiveEvents,
    DeviceLiveEnded,
    DeviceLivePolling,
    SeqCheckTitle,
    SeqCheckNeedParts,
    FleetTitle,
    FleetSummary,
    FleetBusy,
    FleetIdle,
    FleetOffline,
    FleetLatched,
    FleetPrinting,
    SuiteFilamentChoiceKept,
    SuiteFilamentChoiceLater,
    ChangedOutside,
    KeyUnknown,
    KeyUnreadable,
    KeyAlone,
    KeyReserved,
    KeyTaken,
    KeyOwnLine,
    ProjectUseTitle,
    ProjectUseHint,
    ProjectUseProcess,
    ProjectUseYours,
    ProjectUseKeep,
    ProjectUseTaken,
    BrowseButton,
    BrowseTitle,
    BrowseUp,
    BrowseFolder,
    BrowseName,
    BrowseAll,
    BrowseChoose,
    BrowseEmpty,
    BrowseUnreadable,
    BrowseCut,
    CanvasCard,
}

impl Msg {
    pub const ALL: [Msg; 398] = [
        Msg::TabPrepare,
        Msg::TabPreview,
        Msg::TabDevice,
        Msg::TabProject,
        Msg::Printer,
        Msg::Model,
        Msg::Open,
        Msg::Save,
        Msg::Path,
        Msg::Triangles,
        Msg::Volume,
        Msg::Size,
        Msg::FitsYes,
        Msg::FitsNo,
        Msg::NotWatertight,
        Msg::Degenerate,
        Msg::Inverted,
        Msg::VerifiedNo,
        Msg::VerifiedYes,
        Msg::Limits,
        Msg::Nozzle,
        Msg::Bed,
        Msg::Chamber,
        Msg::NoChamber,
        Msg::SimulatorOnly,
        Msg::BambuExperimental,
        Msg::ModeServer,
        Msg::ModeStandalone,
        Msg::ModeNotConfigured,
        Msg::Language,
        Msg::State,
        Msg::Progress,
        Msg::NoModel,
        Msg::Loaded,
        Msg::Saved,
        Msg::Problem,
        Msg::Safety,
        Msg::PanelFilament,
        Msg::PanelInfill,
        Msg::PanelSupports,
        Msg::PanelSeam,
        Msg::PanelBridges,
        Msg::PanelLayers,
        Msg::PanelEstimate,
        Msg::PanelResin,
        Msg::PanelGcodeFile,
        Msg::PatternRectilinear,
        Msg::PatternGrid,
        Msg::PatternGyroid,
        Msg::SeamNearest,
        Msg::SeamAligned,
        Msg::SeamRear,
        Msg::SupportsOff,
        Msg::SupportsBed,
        Msg::SupportsEverywhere,
        Msg::BridgeTooLong,
        Msg::ZHop,
        Msg::FanRamp,
        Msg::WidthVariation,
        Msg::EstimateAbout,
        Msg::ResinExposure,
        Msg::ResinLayers,
        Msg::ClosedFormat,
        Msg::LimitsFromMaker,
        Msg::LimitsConservative,
        Msg::LimitsOwner,
        Msg::ViewOrbit,
        Msg::ViewPan,
        Msg::ViewZoom,
        Msg::ViewSelectBox,
        Msg::ViewLayerRange,
        Msg::ViewReset,
        Msg::ViewFit,
        Msg::FilterSearch,
        Msg::FilterTechnology,
        Msg::TechFdm,
        Msg::TechResin,
        Msg::FilterAll,
        Msg::FilamentMaterial,
        Msg::FilamentCompatible,
        Msg::PrintersShown,
        Msg::SliceNow,
        Msg::SliceSummary,
        Msg::KindPerimeters,
        Msg::KindInfill,
        Msg::KindSolid,
        Msg::KindAdhesion,
        Msg::LayerOnlyOne,
        Msg::LayerAll,
        Msg::ServerPanelTitle,
        Msg::QueueTitle,
        Msg::QueueEmpty,
        Msg::JobStart,
        Msg::JobConfirmStart,
        Msg::Confirm,
        Msg::CancelAction,
        Msg::JobPause,
        Msg::JobResume,
        Msg::JobCancel,
        Msg::EmergencyStop,
        Msg::Refresh,
        Msg::NoServerSet,
        Msg::MachinesTitle,
        Msg::ProjectObjects,
        Msg::ProjectPlates,
        Msg::ProjectMadeBy,
        Msg::ShortcutsTitle,
        Msg::SchemeFamily,
        Msg::SchemeOwn,
        Msg::ReportMaterial,
        Msg::ReportCost,
        Msg::ReportTime,
        Msg::ReportShortLayers,
        Msg::ReportSlowestLayers,
        Msg::ReportTravel,
        Msg::ReportResin,
        Msg::ReportNone,
        Msg::ThumbnailLine,
        Msg::NoticeLimitRaised,
        Msg::NoticeAboveMaker,
        Msg::NoticeVerificationCleared,
        Msg::ProgressAtLayer,
        Msg::ViewTravel,
        Msg::PanelProcess,
        Msg::PanelObjects,
        Msg::ObjectPlacement,
        Msg::ObjectRotation,
        Msg::ObjectScale,
        Msg::SizeMm,
        Msg::KeepProportions,
        Msg::AutoOrient,
        Msg::Arrange,
        Msg::Duplicate,
        Msg::Remove,
        Msg::ResetObject,
        Msg::ViewCorner,
        Msg::ViewTop,
        Msg::ViewBottom,
        Msg::ViewFront,
        Msg::ViewBack,
        Msg::ViewLeft,
        Msg::ViewRight,
        Msg::WarnOutOfBed,
        Msg::WarnOverlap,
        Msg::WarnLeftOut,
        Msg::Slicing,
        Msg::SliceFinished,
        Msg::NoPlanYet,
        Msg::EstTime,
        Msg::EstMaterial,
        Msg::EstCost,
        Msg::EstLayers,
        Msg::ThemeName,
        Msg::ThemeDark,
        Msg::ThemeLight,
        Msg::HelpTitle,
        Msg::HintPrepare,
        Msg::HintPreview,
        Msg::HintDevice,
        Msg::ShowHints,
        Msg::PanelLimits,
        Msg::LimitNozzle,
        Msg::LimitBed,
        Msg::LimitChamber,
        Msg::ApplyLimits,
        Msg::BackToCatalog,
        Msg::LimitsMine,
        Msg::LimitsSaved,
        Msg::SessionOnly,
        Msg::SimBanner,
        Msg::AutoStartOff,
        Msg::AutoStartOn,
        Msg::QueueRules,
        Msg::RuleRefused,
        Msg::RuleAllowed,
        Msg::LoadDemo,
        Msg::EmptyBedHint,
        Msg::BedSize,
        Msg::GridSpacing,
        Msg::ArrangeGap,
        Msg::ArrangeOnAdd,
        Msg::NoFilamentChosen,
        Msg::NothingSelected,
        Msg::PartsCount,
        Msg::StalePlan,
        Msg::SettingsTitle,
        Msg::NextTab,
        Msg::PreviousTab,
        Msg::LayerUp,
        Msg::LayerDown,
        Msg::SearchHint,
        Msg::OpenModelHint,
        Msg::SaveToLabel,
        Msg::OpenFromLabel,
        Msg::SavePathHint,
        Msg::OpenPathHint,
        Msg::EstimatesPending,
        Msg::ViewPeekInside,
        Msg::DeviceTemperatures,
        Msg::DevicePrintTitle,
        Msg::DeviceNoPrint,
        Msg::DeviceNoHeaters,
        Msg::DeviceReadAgo,
        Msg::DeviceTimeLeft,
        Msg::DevicePower,
        Msg::SettingsFileTitle,
        Msg::PanelStatus,
        Msg::SendToQueue,
        Msg::ExportGcode,
        Msg::ExportToLabel,
        Msg::ExportPathHint,
        Msg::Exported,
        Msg::NothingToExport,
        Msg::UpdatesViaUpdater,
        Msg::OpenTypePath,
        Msg::SaveTypePath,
        Msg::FilamentSearchHint,
        Msg::FilamentMaker,
        Msg::FilamentsShown,
        Msg::PfTitle,
        Msg::PfNoFilament,
        Msg::PfClear,
        Msg::PfNozzleTemp,
        Msg::PfBedTemp,
        Msg::PfFlow,
        Msg::PfDry,
        Msg::PfHardened,
        Msg::PfEnclosure,
        Msg::PfDirectDrive,
        Msg::NozzleHardened,
        Msg::ReportTimeByKind,
        Msg::KindOther,
        Msg::FitSize,
        Msg::FitYes,
        Msg::FitNo,
        Msg::FitTurned,
        Msg::FitDefaultHeight,
        Msg::FitSpeed,
        Msg::FitAccel,
        Msg::FitFlow,
        Msg::FitNozzle,
        Msg::FitFilamentDiameter,
        Msg::FitNoFigures,
        Msg::FitUnchecked,
        Msg::NoteFilament,
        Msg::NoteFilamentFlow,
        Msg::HeldMachineFlow,
        Msg::HeldOwnGcode,
        Msg::WarnThin,
        Msg::MultiChange,
        Msg::MultiTool,
        Msg::MultiTitle,
        Msg::MultiToolsHint,
        Msg::MultiChangesHint,
        Msg::MultiSettingsHint,
        Msg::MultiOffsetsHint,
        Msg::MultiPaintHint,
        Msg::SuiteFilamentFromProject,
        Msg::SuiteFilamentKept,
        Msg::SuiteFilamentProjectUsed,
        Msg::SuiteFilamentChooseTitle,
        Msg::SuiteFilamentColSetting,
        Msg::SuiteFilamentColDatabase,
        Msg::SuiteFilamentColProject,
        Msg::SuiteFilamentUseDatabase,
        Msg::SuiteFilamentUseProject,
        Msg::SeqOrder,
        Msg::SeqClear,
        Msg::SeqHit,
        Msg::SeqStepHead,
        Msg::SeqStepGantry,
        Msg::OutNotBambu,
        Msg::OutOther3mf,
        Msg::PackageNotTried,
        Msg::PackageLoose,
        Msg::PackageSumOk,
        Msg::PackageSumBad,
        Msg::PackageSumMissing,
        Msg::CopiesNoRoom,
        Msg::BlockAllowed,
        Msg::HeldTitle,
        Msg::HeldNothing,
        Msg::LblProcess,
        Msg::ProcessAsTyped,
        Msg::ProcessDraft,
        Msg::ProcessStandard,
        Msg::ProcessFine,
        Msg::ProcessStrong,
        Msg::LblStartGcode,
        Msg::LblEndGcode,
        Msg::ExportKinds,
        Msg::SuiteSliceAgain,
        Msg::SuiteFilePath,
        Msg::SuiteFolderPath,
        Msg::SuitePrinterUnknown,
        Msg::SuiteFilamentUnknown,
        Msg::SuiteSaveFirst,
        Msg::ProjectProgramTitle,
        Msg::ProjectProgramReadOnly,
        Msg::ProjectProgramLines,
        Msg::ProjectProgramHeatOk,
        Msg::ProjectProgramHeatBad,
        Msg::ProjectProgramLine,
        Msg::ProjectProgramNoPrinter,
        Msg::ProjectProgramNotText,
        Msg::ProjectBlocksUse,
        Msg::ProjectBlocksRemove,
        Msg::ProjectBlocksLines,
        Msg::ProjectBlocksNote,
        Msg::ProjectProgramMovesOk,
        Msg::ProjectProgramMovesBad,
        Msg::ProjectProgramMoveLine,
        Msg::ProjectProgramUnfollowed,
        Msg::ProjectProgramRisks,
        Msg::RiskProtection,
        Msg::RiskPosition,
        Msg::RiskSettings,
        Msg::RiskFirmware,
        Msg::ProjectProgramShowLayers,
        Msg::ProjectProgramLayer,
        Msg::ProjectProgramNoLayers,
        Msg::SuiteProfileLowered,
        Msg::SuiteProfileNotRaised,
        Msg::SuiteProfileOther,
        Msg::QualityTitle,
        Msg::SeamCorner,
        Msg::QualityOuterFirst,
        Msg::QualityOverhang,
        Msg::QualityOverlap,
        Msg::QualityInterface,
        Msg::QualityWipe,
        Msg::QualityCrossing,
        Msg::QualityFirstNozzle,
        Msg::QualityFirstBed,
        Msg::QualitySkirt,
        Msg::QualityMarks,
        Msg::QualityPauses,
        Msg::QualityPausesBad,
        Msg::ProjectProgramSpeedOk,
        Msg::ProjectProgramSpeedBad,
        Msg::ProjectProgramNoTopSpeed,
        Msg::ProjectProgramAccelOk,
        Msg::ProjectProgramAccelBad,
        Msg::ProjectProgramNoAccel,
        Msg::ProjectProgramFilamentBad,
        Msg::ProjectProgramPauses,
        Msg::ReadMissingEndsolid,
        Msg::ResinNotTested,
        Msg::DeviceLivePushed,
        Msg::DeviceLiveEvents,
        Msg::DeviceLiveEnded,
        Msg::DeviceLivePolling,
        Msg::SeqCheckTitle,
        Msg::SeqCheckNeedParts,
        Msg::FleetTitle,
        Msg::FleetSummary,
        Msg::FleetBusy,
        Msg::FleetIdle,
        Msg::FleetOffline,
        Msg::FleetLatched,
        Msg::FleetPrinting,
        Msg::SuiteFilamentChoiceKept,
        Msg::SuiteFilamentChoiceLater,
        Msg::ChangedOutside,
        Msg::KeyUnknown,
        Msg::KeyUnreadable,
        Msg::KeyAlone,
        Msg::KeyReserved,
        Msg::KeyTaken,
        Msg::KeyOwnLine,
        Msg::ProjectUseTitle,
        Msg::ProjectUseHint,
        Msg::ProjectUseProcess,
        Msg::ProjectUseYours,
        Msg::ProjectUseKeep,
        Msg::ProjectUseTaken,
        Msg::BrowseButton,
        Msg::BrowseTitle,
        Msg::BrowseUp,
        Msg::BrowseFolder,
        Msg::BrowseName,
        Msg::BrowseAll,
        Msg::BrowseChoose,
        Msg::BrowseEmpty,
        Msg::BrowseUnreadable,
        Msg::BrowseCut,
        Msg::CanvasCard,
        Msg::MachineGone,
        Msg::DiscardTitle,
        Msg::DiscardText,
        Msg::DiscardSave,
        Msg::DiscardDont,
        Msg::PlanStale,
        Msg::WrongMachine,
        Msg::ReadLeftOut,
        Msg::ReadPaintedPartly,
        Msg::WarnBodies,
        Msg::ColdNozzle,
    ];

    /// The texts in the order English, Spanish, German, French, Italian, Japanese, Chinese, Portuguese (Portugal).
    fn texts(self) -> [&'static str; 8] {
        match self {
            Msg::TabPrepare => ["Prepare", "Preparar", "Vorbereiten", "Préparer", "Prepara", "準備", "准备", "Preparar"],
            Msg::TabPreview => ["Preview", "Vista previa", "Vorschau", "Aperçu", "Anteprima", "プレビュー", "预览", "Pré-visualização"],
            Msg::TabDevice => ["Device", "Dispositivo", "Gerät", "Appareil", "Dispositivo", "デバイス", "设备", "Dispositivo"],
            Msg::TabProject => ["Project", "Proyecto", "Projekt", "Projet", "Progetto", "プロジェクト", "项目", "Projeto"],
            Msg::Printer => ["Printer", "Impresora", "Drucker", "Imprimante", "Stampante", "プリンター", "打印机", "Impressora"],
            Msg::Model => ["Model", "Modelo", "Modell", "Modèle", "Modello", "モデル", "模型", "Modelo"],
            Msg::Open => ["Open", "Abrir", "Öffnen", "Ouvrir", "Apri", "開く", "打开", "Abrir"],
            Msg::Save => ["Save", "Guardar", "Speichern", "Enregistrer", "Salva", "保存", "保存", "Guardar"],
            Msg::Path => ["File", "Archivo", "Datei", "Fichier", "File", "ファイル", "文件", "Ficheiro"],
            Msg::Triangles => ["Triangles: {}", "Triángulos: {}", "Dreiecke: {}", "Triangles : {}", "Triangoli: {}", "三角形: {}", "三角形: {}", "Triângulos: {}"],
            Msg::Volume => ["Volume: {} cm³", "Volumen: {} cm³", "Volumen: {} cm³", "Volume : {} cm³", "Volume: {} cm³", "体積: {} cm³", "体积: {} cm³", "Volume: {} cm³"],
            Msg::Size => ["Size: {} mm", "Tamaño: {} mm", "Größe: {} mm", "Taille : {} mm", "Dimensioni: {} mm", "サイズ: {} mm", "尺寸: {} mm", "Tamanho: {} mm"],
            Msg::FitsYes => ["It fits in the build volume", "Cabe en el volumen de impresión", "Es passt in den Bauraum", "Il tient dans le volume d'impression", "Entra nel volume di stampa", "造形範囲に収まります", "可放入打印空间", "Cabe no volume de impressão"],
            Msg::FitsNo => ["It does NOT fit in the build volume", "NO cabe en el volumen de impresión", "Es passt NICHT in den Bauraum", "Il ne tient PAS dans le volume d'impression", "NON entra nel volume di stampa", "造形範囲に収まりません", "无法放入打印空间", "NÃO cabe no volume de impressão"],
            Msg::NotWatertight => ["The mesh is not watertight ({} open edges)", "La malla no es estanca ({} aristas abiertas)", "Das Netz ist nicht wasserdicht ({} offene Kanten)", "Le maillage n'est pas étanche ({} arêtes ouvertes)", "La mesh non è chiusa ({} bordi aperti)", "メッシュが閉じていません（開いた辺 {}）", "网格不封闭（{} 条开放边）", "A malha não é estanque ({} arestas abertas)"],
            Msg::Degenerate => ["{} triangles have no area", "{} triángulos no tienen área", "{} Dreiecke haben keine Fläche", "{} triangles n'ont pas de surface", "{} triangoli non hanno area", "面積のない三角形が {} 個あります", "{} 个三角形没有面积", "{} triângulos não têm área"],
            Msg::Inverted => ["The triangles face inwards", "Los triángulos miran hacia dentro", "Die Dreiecke zeigen nach innen", "Les triangles sont tournés vers l'intérieur", "I triangoli sono rivolti verso l'interno", "三角形が内向きです", "三角形朝向内侧", "Os triângulos estão virados para dentro"],
            Msg::VerifiedNo => ["This profile has not been tried on a machine", "Este perfil no se ha probado en una máquina", "Dieses Profil wurde an keiner Maschine getestet", "Ce profil n'a pas été essayé sur une machine", "Questo profilo non è stato provato su una macchina", "このプロファイルは実機で試されていません", "此配置尚未在机器上试过", "Este perfil não foi testado numa máquina"],
            Msg::VerifiedYes => ["This profile has been tried on a machine", "Este perfil se ha probado en una máquina", "Dieses Profil wurde an einer Maschine getestet", "Ce profil a été essayé sur une machine", "Questo profilo è stato provato su una macchina", "このプロファイルは実機で試されています", "此配置已在机器上试过", "Este perfil foi testado numa máquina"],
            Msg::Limits => ["Temperature limits of the model", "Límites de temperatura del modelo", "Temperaturgrenzen des Modells", "Limites de température du modèle", "Limiti di temperatura del modello", "モデルの温度上限", "型号的温度上限", "Limites de temperatura do modelo"],
            Msg::Nozzle => ["Nozzle", "Boquilla", "Düse", "Buse", "Ugello", "ノズル", "喷嘴", "Bico"],
            Msg::Bed => ["Bed", "Cama", "Druckbett", "Plateau", "Piatto", "ベッド", "热床", "Mesa"],
            Msg::Chamber => ["Chamber", "Cámara", "Kammer", "Enceinte", "Camera", "チャンバー", "腔体", "Câmara"],
            Msg::NoChamber => ["no heated chamber", "sin cámara calefactada", "keine beheizte Kammer", "pas d'enceinte chauffée", "nessuna camera riscaldata", "加熱チャンバーなし", "无加热腔体", "sem câmara aquecida"],
            Msg::SimulatorOnly => ["Simulator only: nothing here has run on a real printer", "Solo simulador: nada de esto se ha ejecutado en una impresora real", "Nur Simulator: nichts davon lief auf einem echten Drucker", "Simulateur seulement : rien n'a tourné sur une vraie imprimante", "Solo simulatore: nulla è stato eseguito su una stampante reale", "シミュレーターのみ：実機では動かしていません", "仅模拟器：尚未在真实打印机上运行", "Apenas simulador: nada disto correu numa impressora real"],
            Msg::BambuExperimental => ["Bambu LAN is experimental and does not connect yet", "Bambu LAN es experimental y todavía no se conecta", "Bambu LAN ist experimentell und verbindet noch nicht", "Bambu LAN est expérimental et ne se connecte pas encore", "Bambu LAN è sperimentale e non si collega ancora", "Bambu LAN は実験的で、まだ接続できません", "Bambu LAN 为实验性功能，尚不能连接", "O Bambu LAN é experimental e ainda não liga"],
            Msg::ModeServer => ["Through the server: {}", "A través del servidor: {}", "Über den Server: {}", "Via le serveur : {}", "Tramite il server: {}", "サーバー経由: {}", "通过服务器: {}", "Através do servidor: {}"],
            Msg::ModeStandalone => ["Stand-alone: straight to a printer, no shared queue", "Autónomo: directo a una impresora, sin cola compartida", "Eigenständig: direkt zum Drucker, ohne gemeinsame Warteschlange", "Autonome : directement vers l'imprimante, sans file partagée", "Autonomo: direttamente alla stampante, senza coda condivisa", "スタンドアロン：プリンターへ直接、共有キューなし", "独立模式：直连打印机，无共享队列", "Autónomo: diretamente para a impressora, sem fila partilhada"],
            Msg::ModeNotConfigured => ["No server and no stand-alone mode: nothing is sent anywhere", "Sin servidor ni modo autónomo: no se envía nada a ningún sitio", "Kein Server und kein eigenständiger Modus: nichts wird gesendet", "Pas de serveur ni de mode autonome : rien n'est envoyé", "Nessun server e nessuna modalità autonoma: non viene inviato nulla", "サーバーもスタンドアロンも未設定：何も送信されません", "未配置服务器或独立模式：不会发送任何内容", "Sem servidor nem modo autónomo: nada é enviado"],
            Msg::Language => ["Language", "Idioma", "Sprache", "Langue", "Lingua", "言語", "语言", "Idioma"],
            Msg::State => ["State: {}", "Estado: {}", "Zustand: {}", "État : {}", "Stato: {}", "状態: {}", "状态: {}", "Estado: {}"],
            Msg::Progress => ["Progress: {} %", "Progreso: {} %", "Fortschritt: {} %", "Progression : {} %", "Avanzamento: {} %", "進捗: {} %", "进度: {} %", "Progresso: {} %"],
            Msg::NoModel => ["No model loaded", "Ningún modelo cargado", "Kein Modell geladen", "Aucun modèle chargé", "Nessun modello caricato", "モデルが読み込まれていません", "未加载模型", "Nenhum modelo carregado"],
            Msg::Loaded => ["Loaded {}", "Cargado {}", "{} geladen", "{} chargé", "Caricato {}", "{} を読み込みました", "已加载 {}", "Carregado {}"],
            Msg::Saved => ["Saved {}", "Guardado {}", "{} gespeichert", "{} enregistré", "Salvato {}", "{} を保存しました", "已保存 {}", "Guardado {}"],
            Msg::Problem => ["Problem: {}", "Problema: {}", "Problem: {}", "Problème : {}", "Problema: {}", "問題: {}", "问题: {}", "Problema: {}"],
            Msg::Safety => [
                "This program does not control a machine by itself and is not a safety system: check what it produces before anything is run",
                "Este programa no controla una máquina por sí solo y no es un sistema de seguridad: revisa lo que produce antes de ejecutar nada",
                "Dieses Programm steuert keine Maschine selbst und ist kein Sicherheitssystem: prüfe das Ergebnis, bevor etwas ausgeführt wird",
                "Ce programme ne commande pas une machine à lui seul et n'est pas un système de sécurité : vérifiez ce qu'il produit avant tout lancement",
                "Questo programma non controlla da solo una macchina e non è un sistema di sicurezza: controlla ciò che produce prima di eseguire qualsiasi cosa",
                "このプログラムは単独で機械を制御せず、安全装置でもありません。実行する前に出力を確認してください",
                "本程序不会单独控制机器，也不是安全系统：运行任何内容之前请先检查其输出",
                "Este programa não controla uma máquina sozinho e não é um sistema de segurança: verifique o que produz antes de executar seja o que for",
            ],
            Msg::PanelFilament => ["Filament", "Filamento", "Filament", "Filament", "Filamento", "フィラメント", "耗材", "Filamento"],
            Msg::PanelInfill => ["Infill", "Relleno", "Füllung", "Remplissage", "Riempimento", "インフィル", "填充", "Preenchimento"],
            Msg::PanelSupports => ["Supports", "Soportes", "Stützen", "Supports", "Supporti", "サポート", "支撑", "Suportes"],
            Msg::PanelSeam => ["Seam", "Costura", "Naht", "Couture", "Cucitura", "シーム", "接缝", "Costura"],
            Msg::PanelBridges => ["Bridges", "Puentes", "Brücken", "Ponts", "Ponti", "ブリッジ", "桥接", "Pontes"],
            Msg::PanelLayers => ["Layers", "Capas", "Schichten", "Couches", "Strati", "レイヤー", "层", "Camadas"],
            Msg::PanelEstimate => ["Time estimate", "Estimación del tiempo", "Zeitschätzung", "Estimation du temps", "Stima del tempo", "時間の見積もり", "时间估算", "Estimativa do tempo"],
            Msg::PanelResin => ["Resin", "Resina", "Harz", "Résine", "Resina", "レジン", "树脂", "Resina"],
            Msg::PanelGcodeFile => ["G-code file", "Archivo G-code", "G-Code-Datei", "Fichier G-code", "File G-code", "G-code ファイル", "G-code 文件", "Ficheiro G-code"],
            Msg::PatternRectilinear => ["Lines", "Líneas", "Linien", "Lignes", "Linee", "直線", "直线", "Linhas"],
            Msg::PatternGrid => ["Grid", "Rejilla", "Gitter", "Grille", "Griglia", "グリッド", "网格", "Grelha"],
            Msg::PatternGyroid => ["Gyroid", "Giroide", "Gyroid", "Gyroïde", "Giroide", "ジャイロイド", "螺旋体", "Giroide"],
            Msg::SeamNearest => ["Nearest", "Más cercana", "Nächste", "La plus proche", "Più vicina", "最寄り", "最近处", "Mais próxima"],
            Msg::SeamAligned => ["Aligned", "Alineada", "Ausgerichtet", "Alignée", "Allineata", "整列", "对齐", "Alinhada"],
            Msg::SeamRear => ["Rear", "Trasera", "Hinten", "Arrière", "Posteriore", "背面", "后方", "Traseira"],
            Msg::SupportsOff => ["No supports", "Sin soportes", "Keine Stützen", "Sans supports", "Senza supporti", "サポートなし", "无支撑", "Sem suportes"],
            Msg::SupportsBed => ["Only from the bed", "Solo desde la cama", "Nur vom Druckbett", "Seulement depuis le plateau", "Solo dal piano", "ベッドからのみ", "仅从热床", "Só a partir da base"],
            Msg::SupportsEverywhere => ["Everywhere", "En todas partes", "Überall", "Partout", "Ovunque", "どこでも", "所有位置", "Em todo o lado"],
            Msg::BridgeTooLong => ["A bridge of {} mm is longer than the limit", "Un puente de {} mm supera el límite", "Eine Brücke von {} mm ist länger als die Grenze", "Un pont de {} mm dépasse la limite", "Un ponte di {} mm supera il limite", "{} mm のブリッジは上限を超えています", "{} mm 的桥接超过了上限", "Uma ponte de {} mm excede o limite"],
            Msg::ZHop => ["Lift on travel", "Elevar al desplazarse", "Anheben beim Verfahren", "Lever en déplacement", "Solleva negli spostamenti", "移動時に持ち上げ", "移动时抬升", "Elevar nas deslocações"],
            Msg::FanRamp => ["Fan ramp", "Rampa del ventilador", "Lüfterrampe", "Rampe du ventilateur", "Rampa della ventola", "ファンの段階変化", "风扇渐变", "Rampa da ventoinha"],
            Msg::WidthVariation => ["Variable width", "Ancho variable", "Variable Breite", "Largeur variable", "Larghezza variabile", "可変幅", "可变线宽", "Largura variável"],
            Msg::EstimateAbout => ["About {}", "Aprox. {}", "Etwa {}", "Environ {}", "Circa {}", "約 {}", "约 {}", "Cerca de {}"],
            Msg::ResinExposure => ["Exposure: {} s ({} s at the bottom)", "Exposición: {} s ({} s en la base)", "Belichtung: {} s ({} s unten)", "Exposition : {} s ({} s en bas)", "Esposizione: {} s ({} s alla base)", "露光: {} 秒（底面 {} 秒）", "曝光：{} 秒（底层 {} 秒）", "Exposição: {} s ({} s na base)"],
            Msg::ResinLayers => ["{} layers of {} mm", "{} capas de {} mm", "{} Schichten zu {} mm", "{} couches de {} mm", "{} strati da {} mm", "{} 層（{} mm）", "{} 层，每层 {} mm", "{} camadas de {} mm"],
            Msg::ClosedFormat => ["This resin format is closed and is not read", "Este formato de resina es cerrado y no se lee", "Dieses Harzformat ist geschlossen und wird nicht gelesen", "Ce format de résine est fermé et n'est pas lu", "Questo formato per resina è chiuso e non viene letto", "このレジン形式は非公開のため読み込みません", "此树脂格式不公开，不予读取", "Este formato de resina é fechado e não é lido"],
            Msg::LimitsFromMaker => ["Limits stated by the maker", "Límites que indica el fabricante", "Vom Hersteller angegebene Grenzen", "Limites indiquées par le fabricant", "Limiti dichiarati dal produttore", "メーカー公表の上限", "制造商标明的上限", "Limites indicados pelo fabricante"],
            Msg::LimitsConservative => ["Conservative limits of the program (not the maker's figure)", "Límites prudentes del programa (no son los del fabricante)", "Vorsichtige Grenzen des Programms (nicht die des Herstellers)", "Limites prudentes du programme (pas celles du fabricant)", "Limiti prudenti del programma (non quelli del produttore)", "プログラムの安全側の上限（メーカー値ではありません）", "程序的保守上限（并非制造商数值）", "Limites prudentes do programa (não são as do fabricante)"],
            Msg::LimitsOwner => ["Limits written by the owner", "Límites escritos por el dueño", "Vom Besitzer festgelegte Grenzen", "Limites écrites par le propriétaire", "Limiti scritti dal proprietario", "所有者が設定した上限", "由所有者设定的上限", "Limites escritos pelo dono"],
            Msg::ViewOrbit => ["Orbit", "Orbitar", "Drehen", "Orbiter", "Orbita", "回転", "旋转", "Orbitar"],
            Msg::ViewPan => ["Pan", "Desplazar", "Verschieben", "Déplacer", "Sposta", "移動", "平移", "Deslocar"],
            Msg::ViewZoom => ["Zoom", "Zoom", "Zoom", "Zoom", "Zoom", "ズーム", "缩放", "Zoom"],
            Msg::ViewSelectBox => ["Selection box", "Caja de selección", "Auswahlrahmen", "Cadre de sélection", "Riquadro di selezione", "選択ボックス", "选择框", "Caixa de seleção"],
            Msg::ViewLayerRange => ["Layers {} to {} of {}", "Capas {} a {} de {}", "Schichten {} bis {} von {}", "Couches {} à {} sur {}", "Strati da {} a {} di {}", "レイヤー {}〜{}（全 {}）", "第 {} 至 {} 层，共 {} 层", "Camadas {} a {} de {}"],
            Msg::ViewReset => ["Reset view", "Restablecer vista", "Ansicht zurücksetzen", "Réinitialiser la vue", "Ripristina vista", "表示をリセット", "重置视图", "Repor vista"],
            Msg::ViewFit => ["Fit to bed", "Ajustar a la cama", "An Druckbett anpassen", "Ajuster au plateau", "Adatta al piano", "ベッドに合わせる", "适合热床", "Ajustar à base"],
            Msg::FilterSearch => ["Search", "Buscar", "Suchen", "Rechercher", "Cerca", "検索", "搜索", "Pesquisar"],
            Msg::FilterTechnology => ["Technology", "Tecnología", "Technik", "Technologie", "Tecnologia", "方式", "技术", "Tecnologia"],
            Msg::TechFdm => ["Filament (FDM)", "Filamento (FDM)", "Filament (FDM)", "Filament (FDM)", "Filamento (FDM)", "フィラメント（FDM）", "熔丝（FDM）", "Filamento (FDM)"],
            Msg::TechResin => ["Resin (mSLA)", "Resina (mSLA)", "Harz (mSLA)", "Résine (mSLA)", "Resina (mSLA)", "レジン（mSLA）", "树脂（mSLA）", "Resina (mSLA)"],
            Msg::FilterAll => ["Show all", "Mostrar todo", "Alle anzeigen", "Tout afficher", "Mostra tutto", "すべて表示", "显示全部", "Mostrar tudo"],
            Msg::FilamentMaterial => ["Material", "Material", "Material", "Matériau", "Materiale", "素材", "材料", "Material"],
            Msg::FilamentCompatible => ["Only those the printer can use", "Solo los que la impresora puede usar", "Nur die, die der Drucker verwenden kann", "Seulement ceux que l'imprimante peut utiliser", "Solo quelli che la stampante può usare", "プリンターで使えるものだけ", "仅显示打印机可用的", "Só os que a impressora pode usar"],
            Msg::PrintersShown => ["{} of {} printers", "{} de {} impresoras", "{} von {} Druckern", "{} imprimantes sur {}", "{} stampanti su {}", "プリンター {} / {} 台", "打印机 {} / {} 台", "{} de {} impressoras"],
            Msg::SliceNow => ["Slice", "Laminar", "Slicen", "Découper", "Elabora", "スライス", "切片", "Fatiar"],
            Msg::SliceSummary => ["{} layers, about {}", "{} capas, aprox. {}", "{} Schichten, etwa {}", "{} couches, environ {}", "{} strati, circa {}", "{} 層、約 {}", "{} 层，约 {}", "{} camadas, cerca de {}"],
            Msg::KindPerimeters => ["Perimeters", "Perímetros", "Umfänge", "Périmètres", "Perimetri", "外周", "外壁", "Perímetros"],
            Msg::KindInfill => ["Sparse infill", "Relleno parcial", "Teilfüllung", "Remplissage partiel", "Riempimento parziale", "まばらな充填", "稀疏填充", "Preenchimento parcial"],
            Msg::KindSolid => ["Solid skins", "Pieles sólidas", "Feste Deckflächen", "Peaux pleines", "Pelli piene", "ソリッド面", "实心表层", "Peles sólidas"],
            Msg::KindAdhesion => ["Skirt, brim and raft", "Falda, borde y balsa", "Skirt, Brim und Raft", "Jupe, bordure et radeau", "Skirt, brim e raft", "スカート・ブリム・ラフト", "裙边、帽檐和筏板", "Skirt, brim e raft"],
            Msg::LayerOnlyOne => ["Only this layer", "Solo esta capa", "Nur diese Schicht", "Seulement cette couche", "Solo questo strato", "このレイヤーのみ", "仅此层", "Só esta camada"],
            Msg::LayerAll => ["All layers", "Todas las capas", "Alle Schichten", "Toutes les couches", "Tutti gli strati", "すべてのレイヤー", "所有层", "Todas as camadas"],
            Msg::ServerPanelTitle => ["EH3D server", "Servidor EH3D", "EH3D-Server", "Serveur EH3D", "Server EH3D", "EH3D サーバー", "EH3D 服务器", "Servidor EH3D"],
            Msg::QueueTitle => ["Queue", "Cola", "Warteschlange", "File d'attente", "Coda", "キュー", "队列", "Fila"],
            Msg::QueueEmpty => ["No jobs in the queue", "No hay trabajos en la cola", "Keine Aufträge in der Warteschlange", "Aucun travail dans la file", "Nessun lavoro in coda", "キューにジョブはありません", "队列中没有任务", "Não há trabalhos na fila"],
            Msg::JobStart => ["Start", "Iniciar", "Starten", "Démarrer", "Avvia", "開始", "开始", "Iniciar"],
            Msg::JobConfirmStart => ["Start \"{}\" on {}? Nothing starts without this confirmation", "¿Iniciar «{}» en {}? Nada empieza sin esta confirmación", "»{}« auf {} starten? Ohne diese Bestätigung startet nichts", "Démarrer « {} » sur {} ? Rien ne démarre sans cette confirmation", "Avviare «{}» su {}? Nulla parte senza questa conferma", "「{}」を {} で開始しますか？この確認なしには何も始まりません", "开始任务“{}”（打印机 {}）吗？没有此确认不会开始任何任务", "Iniciar «{}» em {}? Nenhum trabalho arranca sem esta confirmação"],
            Msg::Confirm => ["Confirm", "Confirmar", "Bestätigen", "Confirmer", "Conferma", "確認", "确认", "Confirmar"],
            Msg::CancelAction => ["Cancel", "Cancelar", "Abbrechen", "Annuler", "Annulla", "キャンセル", "取消", "Cancelar"],
            Msg::JobPause => ["Pause", "Pausar", "Pausieren", "Pause", "Pausa", "一時停止", "暂停", "Pausar"],
            Msg::JobResume => ["Resume", "Reanudar", "Fortsetzen", "Reprendre", "Riprendi", "再開", "继续", "Retomar"],
            Msg::JobCancel => ["Cancel job", "Cancelar trabajo", "Auftrag abbrechen", "Annuler le travail", "Annulla lavoro", "ジョブを取り消す", "取消任务", "Cancelar trabalho"],
            Msg::EmergencyStop => ["EMERGENCY STOP", "PARADA DE EMERGENCIA", "NOT-HALT", "ARRÊT D'URGENCE", "ARRESTO DI EMERGENZA", "非常停止", "紧急停止", "PARAGEM DE EMERGÊNCIA"],
            Msg::Refresh => ["Refresh", "Actualizar", "Aktualisieren", "Actualiser", "Aggiorna", "更新", "刷新", "Atualizar"],
            Msg::NoServerSet => ["No server is set: the queue and the machines are not available", "No hay servidor configurado: la cola y las máquinas no están disponibles", "Kein Server eingestellt: Warteschlange und Maschinen sind nicht verfügbar", "Aucun serveur configuré : la file et les machines ne sont pas disponibles", "Nessun server impostato: coda e macchine non sono disponibili", "サーバー未設定：キューと機械は利用できません", "未设置服务器：队列和设备不可用", "Sem servidor definido: a fila e as máquinas não estão disponíveis"],
            Msg::MachinesTitle => ["Machines on the server", "Máquinas del servidor", "Maschinen am Server", "Machines du serveur", "Macchine sul server", "サーバー上の機械", "服务器上的设备", "Máquinas no servidor"],
            Msg::FleetTitle => ["All printers", "Todas las impresoras", "Alle Drucker", "Toutes les imprimantes", "Tutte le stampanti", "すべてのプリンター", "所有打印机", "Todas as impressoras"],
            Msg::FleetSummary => ["{} printers: {} printing, {} idle, {} offline, {} stopped", "{} impresoras: {} imprimiendo, {} libres, {} sin conexión, {} detenidas", "{} Drucker: {} drucken, {} frei, {} nicht erreichbar, {} gestoppt", "{} imprimantes : {} impriment, {} libres, {} hors ligne, {} arrêtées", "{} stampanti: {} stampano, {} libere, {} non raggiungibili, {} ferme", "{}台: 印刷中{}、待機{}、オフライン{}、停止{}", "共 {} 台：{} 台打印中，{} 台空闲，{} 台离线，{} 台已停止", "{} impressoras: {} a imprimir, {} livres, {} sem ligação, {} paradas"],
            Msg::FleetBusy => ["Busy", "Ocupada", "Beschäftigt", "Occupée", "Occupata", "使用中", "忙碌", "Ocupada"],
            Msg::FleetIdle => ["Idle", "Libre", "Bereit", "Disponible", "Libera", "待機中", "空闲", "Livre"],
            Msg::FleetOffline => ["Offline", "Sin conexión", "Nicht erreichbar", "Hors ligne", "Non raggiungibile", "オフライン", "离线", "Sem ligação"],
            Msg::FleetLatched => ["Stopped (latched)", "Detenida (bloqueada)", "Gestoppt (gesperrt)", "Arrêtée (verrouillée)", "Ferma (bloccata)", "停止中（ロック）", "已停止（锁定）", "Parada (bloqueada)"],
            Msg::FleetPrinting => ["Printing {}%", "Imprimiendo {}%", "Druckt {}%", "Impression {}%", "In stampa {}%", "印刷中 {}%", "打印中 {}%", "A imprimir {}%"],
            Msg::ProjectObjects => ["Objects: {}", "Objetos: {}", "Objekte: {}", "Objets : {}", "Oggetti: {}", "オブジェクト: {}", "对象: {}", "Objetos: {}"],
            Msg::ProjectPlates => ["Plates: {}", "Placas: {}", "Platten: {}", "Plateaux : {}", "Piatti: {}", "プレート: {}", "构建板: {}", "Placas: {}"],
            Msg::ProjectMadeBy => ["Made by: {}", "Creado con: {}", "Erstellt mit: {}", "Créé avec : {}", "Creato con: {}", "作成元: {}", "创建自: {}", "Criado com: {}"],
            Msg::ShortcutsTitle => ["Keyboard shortcuts", "Atajos de teclado", "Tastenkürzel", "Raccourcis clavier", "Scorciatoie da tastiera", "キーボードショートカット", "键盘快捷键", "Atalhos de teclado"],
            Msg::SchemeFamily => ["Family scheme", "Esquema de la familia", "Schema der Familie", "Schéma de la famille", "Schema della famiglia", "ファミリー共通の割り当て", "系列通用方案", "Esquema da família"],
            Msg::SchemeOwn => ["Own scheme", "Esquema propio", "Eigenes Schema", "Schéma propre", "Schema proprio", "独自の割り当て", "自定义方案", "Esquema próprio"],
            Msg::ReportMaterial => ["Material: {} m of filament, {} cm3, {} g", "Material: {} m de filamento, {} cm3, {} g", "Material: {} m Filament, {} cm3, {} g", "Matière : {} m de filament, {} cm3, {} g", "Materiale: {} m di filamento, {} cm3, {} g", "材料: フィラメント {} m、{} cm3、{} g", "耗材：耗丝 {} m，{} cm3，{} g", "Material: {} m de filamento, {} cm3, {} g"],
            Msg::ReportCost => ["Cost of the filament: {}", "Coste del filamento: {}", "Kosten des Filaments: {}", "Coût du filament : {}", "Costo del filamento: {}", "フィラメントの費用: {}", "耗材成本：{}", "Custo do filamento: {}"],
            Msg::ReportTime => ["Time: {} (an estimate, not the planner of the printer)", "Tiempo: {} (una estimación, no el planificador de la impresora)", "Zeit: {} (eine Schätzung, nicht die Bewegungsplanung des Druckers)", "Durée : {} (une estimation, pas le planificateur de l'imprimante)", "Tempo: {} (una stima, non il pianificatore della stampante)", "時間: {}（推定値であり、プリンターのプランナーとは異なります）", "时间：{}（估算值，并非打印机规划器的结果）", "Tempo: {} (uma estimativa, não o planeador da impressora)"],
            Msg::ReportShortLayers => ["Layers under {} s: {}", "Capas de menos de {} s: {}", "Schichten unter {} s: {}", "Couches de moins de {} s : {}", "Strati sotto {} s: {}", "{} 秒未満のレイヤー: {}", "不足 {} 秒的层：{}", "Camadas com menos de {} s: {}"],
            Msg::ReportSlowestLayers => ["Slowest layers: {}", "Capas más lentas: {}", "Langsamste Schichten: {}", "Couches les plus lentes : {}", "Strati più lenti: {}", "最も遅いレイヤー: {}", "最慢的层：{}", "Camadas mais lentas: {}"],
            Msg::ReportTravel => ["Travel without printing: {} m", "Desplazamientos sin imprimir: {} m", "Leerfahrten ohne Druck: {} m", "Déplacements sans imprimer : {} m", "Spostamenti senza stampare: {} m", "印刷しない移動: {} m", "不打印的空走：{} m", "Deslocações sem imprimir: {} m"],
            Msg::ReportResin => ["Resin: {} ml in the part, {} ml with the waste, {} g, cost {}", "Resina: {} ml en la pieza, {} ml con el desperdicio, {} g, coste {}", "Harz: {} ml im Teil, {} ml mit Verschnitt, {} g, Kosten {}", "Résine : {} ml dans la pièce, {} ml avec les pertes, {} g, coût {}", "Resina: {} ml nel pezzo, {} ml con lo scarto, {} g, costo {}", "レジン: 造形物 {} ml、ロス込み {} ml、{} g、費用 {}", "树脂：零件 {} ml，含损耗 {} ml，{} g，成本 {}", "Resina: {} ml na peça, {} ml com o desperdício, {} g, custo {}"],
            Msg::ReportNone => ["none", "ninguna", "keine", "aucune", "nessuno", "なし", "无", "nenhuma"],
            Msg::ThumbnailLine => ["Thumbnail {}: {} x {} {}, {} bytes", "Miniatura {}: {} x {} {}, {} bytes", "Vorschaubild {}: {} x {} {}, {} Bytes", "Vignette {} : {} x {} {}, {} octets", "Miniatura {}: {} x {} {}, {} byte", "サムネイル {}: {} x {} {}、{} バイト", "缩略图 {}：{} x {} {}，{} 字节", "Miniatura {}: {} x {} {}, {} bytes"],
            Msg::NoticeLimitRaised => ["{} raised from {} C to {} C", "{} subido de {} C a {} C", "{} von {} C auf {} C erhöht", "{} relevé de {} C à {} C", "{} alzato da {} C a {} C", "{} を {} C から {} C に引き上げました", "{} 已从 {} C 提高到 {} C", "{} aumentado de {} C para {} C"],
            Msg::NoticeAboveMaker => ["This is above what the maker states for the model: the decision is the owner's, and nothing has been tried at that temperature", "Esto supera lo que indica el fabricante para el modelo: la decisión es del propietario y nada se ha probado a esa temperatura", "Das liegt über der Herstellerangabe für das Modell: die Entscheidung liegt beim Besitzer, und bei dieser Temperatur wurde nichts erprobt", "C'est au-dessus de ce que le fabricant indique pour le modèle : la décision revient au propriétaire et rien n'a été essayé à cette température", "È sopra quanto dichiara il produttore per il modello: la decisione spetta al proprietario e nulla è stato provato a quella temperatura", "メーカーがこのモデルに示す値を超えています。判断は所有者に委ねられ、この温度では何も試されていません", "这高于制造商对该型号给出的数值：由所有者自行决定，且从未在该温度下试验过", "Isto está acima do que o fabricante indica para o modelo: a decisão é do proprietário e nada foi testado a essa temperatura"],
            Msg::NoticeVerificationCleared => ["An edited profile has not been tried: it says verified = off", "Un perfil editado no se ha probado: dice verified = off", "Ein bearbeitetes Profil wurde nicht erprobt: es steht auf verified = off", "Un profil modifié n'a pas été essayé : il indique verified = off", "Un profilo modificato non è stato provato: dice verified = off", "編集したプロファイルは試されていません: verified = off になります", "编辑后的配置从未试用过：verified = off", "Um perfil editado não foi testado: indica verified = off"],
            Msg::ProgressAtLayer => ["After this layer: {} gone, {} left ({} %)", "Tras esta capa: {} transcurridos, {} restantes ({} %)", "Nach dieser Schicht: {} vergangen, {} verbleibend ({} %)", "Après cette couche : {} écoulées, {} restantes ({} %)", "Dopo questo strato: {} trascorsi, {} rimanenti ({} %)", "このレイヤーの後: 経過 {}、残り {}（{} %）", "此层之后：已用 {}，剩余 {}（{} %）", "Depois desta camada: {} decorridos, {} em falta ({} %)"],
            Msg::ViewTravel => ["Travel moves", "Desplazamientos", "Leerfahrten", "Déplacements", "Spostamenti", "移動", "空走", "Deslocações"],
            Msg::PanelProcess => ["Process", "Proceso", "Prozess", "Procédé", "Processo", "プロセス", "工艺", "Processo"],
            Msg::PanelObjects => ["Objects", "Objetos", "Objekte", "Objets", "Oggetti", "オブジェクト", "对象", "Objetos"],
            Msg::ObjectPlacement => ["Placement", "Colocación", "Platzierung", "Placement", "Posizionamento", "配置", "位置", "Posicionamento"],
            Msg::ObjectRotation => ["Rotation", "Rotación", "Drehung", "Rotation", "Rotazione", "回転", "旋转", "Rotação"],
            Msg::ObjectScale => ["Scale", "Escala", "Skalierung", "Échelle", "Scala", "拡大縮小", "缩放", "Escala"],
            Msg::SizeMm => ["Size (mm)", "Tamaño (mm)", "Größe (mm)", "Taille (mm)", "Dimensione (mm)", "サイズ (mm)", "尺寸 (mm)", "Tamanho (mm)"],
            Msg::KeepProportions => ["Keep proportions", "Mantener proporciones", "Proportionen beibehalten", "Garder les proportions", "Mantieni le proporzioni", "比率を保つ", "保持比例", "Manter proporções"],
            Msg::AutoOrient => ["Auto-orient", "Orientar solo", "Automatisch ausrichten", "Orienter auto", "Orienta in automatico", "自動で向きを決める", "自动摆放方向", "Orientar automaticamente"],
            Msg::Arrange => ["Arrange", "Organizar", "Anordnen", "Disposer", "Disponi", "整列", "排列", "Organizar"],
            Msg::Duplicate => ["Duplicate", "Duplicar", "Duplizieren", "Dupliquer", "Duplica", "複製", "复制", "Duplicar"],
            Msg::Remove => ["Remove", "Quitar", "Entfernen", "Retirer", "Rimuovi", "削除", "移除", "Remover"],
            Msg::ResetObject => ["Reset turn and scale", "Restablecer giro y escala", "Drehung und Skalierung zurücksetzen", "Réinitialiser rotation et échelle", "Ripristina rotazione e scala", "回転と拡大縮小をリセット", "重置旋转和缩放", "Repor rotação e escala"],
            Msg::ViewCorner => ["Corner", "Esquina", "Ecke", "Coin", "Angolo", "斜め", "斜角", "Canto"],
            Msg::ViewTop => ["Top", "Arriba", "Oben", "Dessus", "Alto", "上", "顶部", "Topo"],
            Msg::ViewBottom => ["Bottom", "Abajo", "Unten", "Dessous", "Basso", "下", "底部", "Fundo"],
            Msg::ViewFront => ["Front", "Frente", "Vorne", "Face", "Fronte", "前", "正面", "Frente"],
            Msg::ViewBack => ["Back", "Atrás", "Hinten", "Arrière", "Retro", "後", "背面", "Trás"],
            Msg::ViewLeft => ["Left", "Izquierda", "Links", "Gauche", "Sinistra", "左", "左侧", "Esquerda"],
            Msg::ViewRight => ["Right", "Derecha", "Rechts", "Droite", "Destra", "右", "右侧", "Direita"],
            Msg::WarnOutOfBed => ["{} part(s) go past the edge of the bed", "{} pieza(s) sobresalen del borde de la cama", "{} Teil(e) ragen über den Rand des Druckbetts", "{} pièce(s) dépassent du bord du plateau", "{} pezzo/i oltre il bordo del piano", "{} 個の部品がベッドの端を越えています", "{} 个零件超出了热床边缘", "{} peça(s) passam o limite da mesa"],
            Msg::WarnOverlap => ["{} pair(s) of parts overlap", "{} par(es) de piezas se solapan", "{} Paar(e) von Teilen überlappen sich", "{} paire(s) de pièces se chevauchent", "{} coppia/e di pezzi si sovrappongono", "{} 組の部品が重なっています", "{} 对零件重叠", "{} par(es) de peças sobrepõem-se"],
            Msg::WarnLeftOut => ["{} part(s) do not fit on the bed", "{} pieza(s) no caben en la cama", "{} Teil(e) passen nicht auf das Druckbett", "{} pièce(s) ne tiennent pas sur le plateau", "{} pezzo/i non entrano sul piano", "{} 個の部品はベッドに収まりません", "{} 个零件放不进热床", "{} peça(s) não cabem na mesa"],
            Msg::Slicing => ["Slicing...", "Laminando...", "Slicing läuft ...", "Découpe en cours...", "Elaborazione...", "スライス中...", "切片中...", "A fatiar..."],
            Msg::SliceFinished => ["Sliced in {} s", "Laminado en {} s", "In {} s geslict", "Découpé en {} s", "Elaborato in {} s", "{} 秒でスライスしました", "切片用时 {} 秒", "Fatiado em {} s"],
            Msg::NoPlanYet => ["Slice the model to see its layers here", "Lamina el modelo para ver sus capas aquí", "Slicen Sie das Modell, um die Schichten hier zu sehen", "Découpez le modèle pour voir ses couches ici", "Elabora il modello per vedere qui i suoi strati", "モデルをスライスするとレイヤーがここに表示されます", "切片后可在此查看各层", "Fatie o modelo para ver aqui as camadas"],
            Msg::EstTime => ["Time", "Tiempo", "Zeit", "Durée", "Tempo", "時間", "时间", "Tempo"],
            Msg::EstMaterial => ["Filament used", "Filamento usado", "Filamentverbrauch", "Filament utilisé", "Filamento usato", "使用量", "耗材用量", "Filamento usado"],
            Msg::EstCost => ["Cost", "Coste", "Kosten", "Coût", "Costo", "費用", "成本", "Custo"],
            Msg::EstLayers => ["Layers", "Capas", "Schichten", "Couches", "Strati", "レイヤー", "层数", "Camadas"],
            Msg::ThemeName => ["Theme", "Tema", "Design", "Thème", "Tema", "テーマ", "主题", "Aspeto"],
            Msg::ThemeDark => ["Dark", "Oscuro", "Dunkel", "Sombre", "Scuro", "ダーク", "深色", "Escuro"],
            Msg::ThemeLight => ["Light", "Claro", "Hell", "Clair", "Chiaro", "ライト", "浅色", "Claro"],
            Msg::HelpTitle => ["Help", "Ayuda", "Hilfe", "Aide", "Aiuto", "ヘルプ", "帮助", "Ajuda"],
            Msg::HintPrepare => ["1. Choose the printer, the filament and the process at the left. 2. Open a model (STL, 3MF or OBJ) or load the demo. 3. Move, turn and scale it at the right, or use auto-orient and arrange. 4. Slice at the bottom.", "1. Elige impresora, filamento y proceso a la izquierda. 2. Abre un modelo (STL, 3MF u OBJ) o carga la demostración. 3. Muévelo, gíralo y escálalo a la derecha, o usa orientar solo y organizar. 4. Lamina abajo.", "1. Wählen Sie links Drucker, Filament und Prozess. 2. Öffnen Sie ein Modell (STL, 3MF oder OBJ) oder laden Sie die Demo. 3. Verschieben, drehen und skalieren Sie es rechts oder nutzen Sie automatisch ausrichten und anordnen. 4. Unten slicen.", "1. Choisissez l'imprimante, le filament et le procédé à gauche. 2. Ouvrez un modèle (STL, 3MF ou OBJ) ou chargez la démo. 3. Déplacez-le, tournez-le et mettez-le à l'échelle à droite, ou utilisez orienter auto et disposer. 4. Découpez en bas.", "1. Scegli stampante, filamento e processo a sinistra. 2. Apri un modello (STL, 3MF o OBJ) o carica la demo. 3. Spostalo, ruotalo e scalalo a destra, oppure usa orienta in automatico e disponi. 4. Elabora in basso.", "1. 左でプリンター、フィラメント、プロセスを選びます。2. モデル (STL、3MF、OBJ) を開くか、デモを読み込みます。3. 右で移動・回転・拡大縮小するか、自動で向きを決める／整列を使います。4. 下でスライスします。", "1. 在左侧选择打印机、耗材和工艺。2. 打开模型（STL、3MF 或 OBJ）或加载演示模型。3. 在右侧移动、旋转、缩放，或使用自动摆放方向和排列。4. 在底部切片。", "1. Escolha a impressora, o filamento e o processo à esquerda. 2. Abra um modelo (STL, 3MF ou OBJ) ou carregue a demonstração. 3. Mova-o, rode-o e dimensione-o à direita, ou use orientar automaticamente e organizar. 4. Fatie em baixo."],
            Msg::HintPreview => ["Drag the slider to walk through the layers. The colours tell the kinds of line; the estimates are at the bottom. Nothing here is sent to a printer.", "Arrastra el deslizador para recorrer las capas. Los colores indican el tipo de línea; las estimaciones están abajo. Nada de esto se envía a una impresora.", "Ziehen Sie den Regler, um die Schichten durchzugehen. Die Farben zeigen die Linienarten; die Schätzungen stehen unten. Nichts davon wird an einen Drucker gesendet.", "Faites glisser le curseur pour parcourir les couches. Les couleurs indiquent le type de ligne ; les estimations sont en bas. Rien n'est envoyé à une imprimante.", "Trascina il cursore per scorrere gli strati. I colori indicano il tipo di linea; le stime sono in basso. Nulla viene inviato a una stampante.", "スライダーを動かしてレイヤーを順に見ます。色は線の種類を表し、見積もりは下にあります。ここからプリンターには何も送られません。", "拖动滑块逐层查看。颜色表示线条类型，预估值在底部。此处不会向打印机发送任何内容。", "Arraste o cursor para percorrer as camadas. As cores indicam o tipo de linha; as estimativas estão em baixo. Nada daqui é enviado para uma impressora."],
            Msg::HintDevice => ["The machines come from the EH3D server. Everything here runs against a simulator: no job starts by itself, and a start always asks first.", "Las máquinas vienen del servidor EH3D. Todo aquí funciona contra un simulador: ningún trabajo arranca solo y un inicio siempre pregunta antes.", "Die Maschinen kommen vom EH3D-Server. Alles hier läuft gegen einen Simulator: kein Auftrag startet von selbst, und ein Start fragt immer vorher.", "Les machines viennent du serveur EH3D. Tout ici tourne sur un simulateur : aucune tâche ne démarre seule et un démarrage demande toujours confirmation.", "Le macchine arrivano dal server EH3D. Tutto qui funziona su un simulatore: nessun lavoro parte da solo e un avvio chiede sempre conferma.", "機械は EH3D サーバーから取得します。ここはすべてシミュレーター上で動き、ジョブは自動では始まらず、開始の前に必ず確認します。", "设备来自 EH3D 服务器。此处全部在模拟器上运行：任务不会自动开始，开始前一定会先询问。", "As máquinas vêm do servidor EH3D. Tudo aqui corre contra um simulador: nenhum trabalho arranca sozinho e um arranque pergunta sempre primeiro."],
            Msg::ShowHints => ["Show hints", "Mostrar consejos", "Hinweise anzeigen", "Afficher les conseils", "Mostra suggerimenti", "ヒントを表示", "显示提示", "Mostrar sugestões"],
            Msg::PanelLimits => ["Temperature limits", "Límites de temperatura", "Temperaturgrenzen", "Limites de température", "Limiti di temperatura", "温度の上限", "温度上限", "Limites de temperatura"],
            Msg::LimitNozzle => ["Nozzle limit (C)", "Límite de boquilla (C)", "Düsengrenze (C)", "Limite de buse (C)", "Limite ugello (C)", "ノズル上限 (C)", "喷嘴上限 (C)", "Limite do bico (C)"],
            Msg::LimitBed => ["Bed limit (C)", "Límite de cama (C)", "Druckbettgrenze (C)", "Limite de plateau (C)", "Limite piano (C)", "ベッド上限 (C)", "热床上限 (C)", "Limite da mesa (C)"],
            Msg::LimitChamber => ["Chamber limit (C), 0 = none", "Límite de cámara (C), 0 = ninguna", "Kammergrenze (C), 0 = keine", "Limite de caisson (C), 0 = aucun", "Limite camera (C), 0 = nessuna", "チャンバー上限 (C)、0 = なし", "腔体上限 (C)，0 = 无", "Limite da câmara (C), 0 = nenhuma"],
            Msg::ApplyLimits => ["Apply", "Aplicar", "Anwenden", "Appliquer", "Applica", "適用", "应用", "Aplicar"],
            Msg::BackToCatalog => ["Back to the catalog's figures", "Volver a las cifras del catálogo", "Zurück zu den Werten des Katalogs", "Revenir aux valeurs du catalogue", "Torna ai valori del catalogo", "カタログの値に戻す", "恢复为目录数值", "Voltar aos valores do catálogo"],
            Msg::LimitsMine => ["These limits are yours, not the maker's", "Estos límites son tuyos, no del fabricante", "Diese Grenzen sind Ihre, nicht die des Herstellers", "Ces limites sont les vôtres, pas celles du fabricant", "Questi limiti sono tuoi, non del produttore", "この上限はメーカーの値ではなく、あなたの設定です", "这些上限是你自己设定的，不是制造商的", "Estes limites são seus, não do fabricante"],
            Msg::LimitsSaved => ["Limits saved", "Límites guardados", "Grenzen gespeichert", "Limites enregistrées", "Limiti salvati", "上限を保存しました", "上限已保存", "Limites guardados"],
            Msg::SessionOnly => ["Applied until the program closes: this is not written to a settings file", "Aplicado hasta que se cierre el programa: no se escribe en ningún archivo de ajustes", "Gilt nur bis zum Beenden des Programms: es wird in keine Einstellungsdatei geschrieben", "Appliqué jusqu'à la fermeture du programme : rien n'est écrit dans un fichier de réglages", "Applicato fino alla chiusura del programma: non viene scritto in nessun file di impostazioni", "プログラムを終了するまで有効です。設定ファイルには書き込まれません", "仅在程序关闭前有效：不会写入任何设置文件", "Aplicado até o programa fechar: não é escrito em nenhum ficheiro de definições"],
            Msg::MachineGone => ["The server does not list the machine {}: choose one before sending anything", "El servidor no lista la máquina {}: elija una antes de enviar nada", "Der Server führt die Maschine {} nicht auf: Wählen Sie eine, bevor Sie etwas senden", "Le serveur ne liste pas la machine {} : choisissez-en une avant d'envoyer quoi que ce soit", "Il server non elenca la macchina {}: scegline una prima di inviare qualcosa", "サーバーの一覧にマシン {} がありません。送る前にマシンを選んでください", "服务器未列出机器 {}:发送任何内容前请先选择一台", "O servidor não lista a máquina {}: escolha uma antes de enviar seja o que for"],
            Msg::DiscardTitle => ["Work that is not saved", "Trabajo sin guardar", "Nicht gespeicherte Arbeit", "Travail non enregistré", "Lavoro non salvato", "保存されていない作業", "未保存的工作", "Trabalho por guardar"],
            Msg::DiscardText => ["The bed or its settings have changes that are not saved. Save them first?", "La cama o sus ajustes tienen cambios sin guardar. ¿Guardarlos antes?", "Das Bett oder seine Einstellungen haben nicht gespeicherte Änderungen. Vorher speichern?", "Le plateau ou ses réglages ont des modifications non enregistrées. Les enregistrer d'abord ?", "Il piano o le sue impostazioni hanno modifiche non salvate. Salvarle prima?", "ベッドまたはその設定に保存されていない変更があります。先に保存しますか？", "打印床或其设置有未保存的更改。要先保存吗？", "A mesa ou as suas definições têm alterações por guardar. Guardar primeiro?"],
            Msg::DiscardSave => ["Save", "Guardar", "Speichern", "Enregistrer", "Salva", "保存", "保存", "Guardar"],
            Msg::DiscardDont => ["Do not save", "No guardar", "Nicht speichern", "Ne pas enregistrer", "Non salvare", "保存しない", "不保存", "Não guardar"],
            Msg::PlanStale => ["The bed or the settings changed after the slice: slice again first", "La cama o los ajustes han cambiado desde el laminado: vuelva a laminar", "Das Bett oder die Einstellungen haben sich seit dem Slicen geändert: Bitte zuerst neu slicen", "Le plateau ou les réglages ont changé depuis le découpage : découpez à nouveau d'abord", "Il piano o le impostazioni sono cambiati dopo lo slicing: esegui di nuovo lo slicing", "スライス後にベッドまたは設定が変わりました。もう一度スライスしてください", "切片之后打印床或设置已更改:请先重新切片", "A mesa ou as definições mudaram depois do fatiamento: volte a fatiar primeiro"],
            Msg::WrongMachine => ["Not sent: this G-code was sliced for {} and the machine {} is a {}", "No se envía: este G-code se laminó para {} y la máquina {} es una {}", "Nicht gesendet: Dieser G-Code wurde für {} erzeugt, und die Maschine {} ist eine {}", "Non envoyé : ce G-code a été découpé pour {} et la machine {} est une {}", "Non inviato: questo G-code è stato generato per {} e la macchina {} è una {}", "送信しません: この G-code は {} 向けで、マシン {} は {} です", "未发送:此 G-code 是为 {} 切片的,而机器 {} 是 {}", "Não enviado: este G-code foi fatiado para {} e a máquina {} é uma {}"],
            Msg::SimBanner => ["SIMULATED PRINTER: this one is made up, so nothing here reaches a real printer", "IMPRESORA SIMULADA: esta es inventada, así que nada de esto llega a una impresora real", "SIMULIERTER DRUCKER: Dieser ist nur nachgebildet, daher erreicht nichts davon einen echten Drucker", "IMPRIMANTE SIMULÉE : celle-ci est fictive, donc rien ici n'atteint une vraie imprimante", "STAMPANTE SIMULATA: questa è fittizia, quindi nulla qui raggiunge una stampante reale", "シミュレーションのプリンター：これは仮想のため、ここから実機には何も届きません", "模拟打印机：这台是虚拟的，因此这里的任何操作都不会到达真实打印机", "IMPRESSORA SIMULADA: esta é fictícia, por isso nada daqui chega a uma impressora real"],
            Msg::AutoStartOff => ["Server auto-start: off", "Arranque automático del servidor: apagado", "Autostart des Servers: aus", "Démarrage auto du serveur : désactivé", "Avvio automatico del server: spento", "サーバーの自動開始：オフ", "服务器自动开始：关", "Arranque automático do servidor: desligado"],
            Msg::AutoStartOn => ["Server auto-start: ON (a policy of the server)", "Arranque automático del servidor: ACTIVO (política del servidor)", "Autostart des Servers: AN (Richtlinie des Servers)", "Démarrage auto du serveur : ACTIF (politique du serveur)", "Avvio automatico del server: ATTIVO (criterio del server)", "サーバーの自動開始：オン（サーバーのポリシー）", "服务器自动开始：开（服务器策略）", "Arranque automático do servidor: LIGADO (política do servidor)"],
            Msg::QueueRules => ["Queue rules: duplicates {}, at most {} waiting", "Reglas de la cola: duplicados {}, máximo {} en espera", "Regeln der Warteschlange: Duplikate {}, höchstens {} wartend", "Règles de la file : doublons {}, au plus {} en attente", "Regole della coda: duplicati {}, al massimo {} in attesa", "キューの規則: 重複 {}、待機は最大 {} 件", "队列规则：重复任务 {}，最多 {} 个等待", "Regras da fila: duplicados {}, no máximo {} em espera"],
            Msg::RuleRefused => ["refused", "rechazados", "abgelehnt", "refusés", "rifiutati", "拒否", "拒绝", "recusados"],
            Msg::RuleAllowed => ["allowed", "permitidos", "erlaubt", "autorisés", "consentiti", "許可", "允许", "permitidos"],
            Msg::LoadDemo => ["Load demo model", "Cargar modelo de demostración", "Demomodell laden", "Charger le modèle de démo", "Carica modello demo", "デモモデルを読み込む", "加载演示模型", "Carregar modelo de demonstração"],
            Msg::EmptyBedHint => ["Type the path of a model (STL, 3MF or OBJ) and press Open, or load the demo", "Escribe la ruta de un modelo (STL, 3MF u OBJ) y pulsa Abrir, o carga la demostración", "Geben Sie den Pfad eines Modells (STL, 3MF oder OBJ) ein und drücken Sie Öffnen, oder laden Sie die Demo", "Saisissez le chemin d'un modèle (STL, 3MF ou OBJ) et appuyez sur Ouvrir, ou chargez la démo", "Digita il percorso di un modello (STL, 3MF o OBJ) e premi Apri, oppure carica la demo", "モデル (STL、3MF、OBJ) のパスを入力して「開く」を押すか、デモを読み込みます", "输入模型（STL、3MF 或 OBJ）的路径并点击“打开”，或加载演示模型", "Escreva o caminho de um modelo (STL, 3MF ou OBJ) e prima Abrir, ou carregue a demonstração"],
            Msg::BedSize => ["Bed {} x {} x {} mm", "Cama {} x {} x {} mm", "Druckbett {} x {} x {} mm", "Plateau {} x {} x {} mm", "Piano {} x {} x {} mm", "ベッド {} x {} x {} mm", "热床 {} x {} x {} mm", "Mesa {} x {} x {} mm"],
            Msg::GridSpacing => ["Grid (mm)", "Rejilla (mm)", "Raster (mm)", "Grille (mm)", "Griglia (mm)", "グリッド (mm)", "网格 (mm)", "Grelha (mm)"],
            Msg::ArrangeGap => ["Gap between parts (mm)", "Separación entre piezas (mm)", "Abstand zwischen Teilen (mm)", "Espace entre pièces (mm)", "Distanza tra i pezzi (mm)", "部品の間隔 (mm)", "零件间距 (mm)", "Espaço entre peças (mm)"],
            Msg::ArrangeOnAdd => ["Arrange when adding", "Organizar al añadir", "Beim Hinzufügen anordnen", "Disposer à l'ajout", "Disponi all'aggiunta", "追加時に整列", "添加时自动排列", "Organizar ao adicionar"],
            Msg::NoFilamentChosen => ["No filament chosen: a generic PLA is assumed for the estimates", "Sin filamento elegido: se supone un PLA genérico para las estimaciones", "Kein Filament gewählt: für die Schätzungen wird ein generisches PLA angenommen", "Aucun filament choisi : un PLA générique sert aux estimations", "Nessun filamento scelto: per le stime si usa un PLA generico", "フィラメント未選択：見積もりには汎用 PLA を使います", "未选择耗材：预估按通用 PLA 计算", "Nenhum filamento escolhido: assume-se um PLA genérico nas estimativas"],
            Msg::NothingSelected => ["Nothing selected", "Nada seleccionado", "Nichts ausgewählt", "Rien de sélectionné", "Nulla di selezionato", "選択なし", "未选择", "Nada selecionado"],
            Msg::PartsCount => ["Parts: {}", "Piezas: {}", "Teile: {}", "Pièces : {}", "Pezzi: {}", "部品: {}", "零件：{}", "Peças: {}"],
            Msg::StalePlan => ["The bed changed after this slice: slice again", "La cama cambió después de este laminado: lamina de nuevo", "Das Druckbett wurde nach diesem Slicing geändert: erneut slicen", "Le plateau a changé après cette découpe : découpez à nouveau", "Il piano è cambiato dopo questa elaborazione: elabora di nuovo", "このスライスの後にベッドが変更されました。もう一度スライスしてください", "此次切片之后热床已更改：请重新切片", "A mesa mudou depois desta fatiagem: fatie de novo"],
            Msg::SettingsTitle => ["Window settings", "Ajustes de la ventana", "Fenstereinstellungen", "Réglages de la fenêtre", "Impostazioni della finestra", "ウィンドウの設定", "窗口设置", "Definições da janela"],
            Msg::NextTab => ["Next tab", "Pestaña siguiente", "Nächster Tab", "Onglet suivant", "Scheda successiva", "次のタブ", "下一个标签页", "Separador seguinte"],
            Msg::PreviousTab => ["Previous tab", "Pestaña anterior", "Vorheriger Tab", "Onglet précédent", "Scheda precedente", "前のタブ", "上一个标签页", "Separador anterior"],
            Msg::LayerUp => ["Layer up", "Capa arriba", "Schicht nach oben", "Couche au-dessus", "Strato su", "上のレイヤー", "上一层", "Camada acima"],
            Msg::LayerDown => ["Layer down", "Capa abajo", "Schicht nach unten", "Couche en dessous", "Strato giù", "下のレイヤー", "下一层", "Camada abaixo"],
            Msg::SearchHint => ["Part of a printer name", "Parte del nombre de la impresora", "Teil eines Druckernamens", "Partie du nom d'une imprimante", "Parte del nome di una stampante", "プリンター名の一部", "打印机名称的一部分", "Parte do nome de uma impressora"],
            Msg::OpenModelHint => ["Path of a model file (STL, OBJ or 3MF)", "Ruta de un archivo de modelo (STL, OBJ o 3MF)", "Pfad einer Modelldatei (STL, OBJ oder 3MF)", "Chemin d'un fichier de modèle (STL, OBJ ou 3MF)", "Percorso di un file di modello (STL, OBJ o 3MF)", "モデルファイルのパス(STL、OBJ、3MF)", "模型文件路径(STL、OBJ 或 3MF)", "Caminho de um ficheiro de modelo (STL, OBJ ou 3MF)"],
            Msg::SaveToLabel => ["Save the project to", "Guardar el proyecto en", "Projekt speichern unter", "Enregistrer le projet dans", "Salva il progetto in", "プロジェクトの保存先", "项目保存到", "Guardar o projeto em"],
            Msg::OpenFromLabel => ["Open a project from", "Abrir un proyecto desde", "Projekt öffnen aus", "Ouvrir un projet depuis", "Apri un progetto da", "プロジェクトを開く場所", "从此处打开项目", "Abrir um projeto de"],
            Msg::SavePathHint => ["Name of the file to write, as project.3mf", "Nombre del archivo que se escribe, como proyecto.3mf", "Name der zu schreibenden Datei, etwa projekt.3mf", "Nom du fichier à écrire, comme projet.3mf", "Nome del file da scrivere, come progetto.3mf", "書き込むファイル名(例: project.3mf)", "要写入的文件名,例如 project.3mf", "Nome do ficheiro a escrever, como projeto.3mf"],
            Msg::OpenPathHint => ["Path of a project file to read", "Ruta de un archivo de proyecto que leer", "Pfad einer Projektdatei zum Lesen", "Chemin d'un fichier de projet à lire", "Percorso di un file di progetto da leggere", "読み込むプロジェクトファイルのパス", "要读取的项目文件路径", "Caminho de um ficheiro de projeto a ler"],
            Msg::EstimatesPending => ["Slice to see the time and the material", "Lamina para ver el tiempo y el material", "Slicen Sie, um Zeit und Material zu sehen", "Découpez pour voir la durée et la matière", "Elabora per vedere tempo e materiale", "スライスすると時間と材料が表示されます", "切片后可查看时间与耗材", "Fatie para ver o tempo e o material"],
            Msg::ViewPeekInside => ["See inside (hide the skins)", "Ver el interior (ocultar las cubiertas)", "Innen ansehen (Außenhaut ausblenden)", "Voir l'intérieur (masquer les peaux)", "Vedi l'interno (nascondi le pelli)", "内部を見る(外殻を隠す)", "查看内部(隐藏表层)", "Ver o interior (ocultar as coberturas)"],
            Msg::DeviceTemperatures => ["Temperatures", "Temperaturas", "Temperaturen", "Températures", "Temperature", "温度", "温度", "Temperaturas"],
            Msg::DevicePrintTitle => ["Print", "Impresión", "Druck", "Impression", "Stampa", "印刷", "打印", "Impressão"],
            Msg::DeviceNoPrint => ["Nothing is printing now", "No se está imprimiendo nada", "Es wird gerade nichts gedruckt", "Aucune impression en cours", "Nessuna stampa in corso", "現在印刷中のジョブはありません", "当前没有在打印", "Não está a imprimir nada neste momento"],
            Msg::DeviceNoHeaters => ["No temperatures reported (the machine may be offline)", "No hay temperaturas (la máquina puede estar sin conexión)", "Keine Temperaturen gemeldet (die Maschine ist evtl. offline)", "Aucune température reçue (la machine est peut-être hors ligne)", "Nessuna temperatura ricevuta (la macchina potrebbe essere offline)", "温度の報告がありません(機械がオフラインの可能性があります)", "未收到温度数据(设备可能已离线)", "Sem temperaturas (a máquina pode estar sem ligação)"],
            Msg::DeviceReadAgo => ["Last reading: {} ago", "Última lectura: hace {}", "Letzte Messung: vor {}", "Dernière lecture : il y a {}", "Ultima lettura: {} fa", "最終読み取り: {}前", "上次读取:{}前", "Última leitura: há {}"],
            Msg::DeviceTimeLeft => ["Time left: {}", "Tiempo restante: {}", "Verbleibende Zeit: {}", "Temps restant : {}", "Tempo rimanente: {}", "残り時間: {}", "剩余时间:{}", "Tempo restante: {}"],
            Msg::DevicePower => ["Power: {} %", "Potencia: {} %", "Leistung: {} %", "Puissance : {} %", "Potenza: {} %", "出力: {} %", "功率:{} %", "Potência: {} %"],
            Msg::SettingsFileTitle => ["Settings file (read only)", "Archivo de ajustes (solo lectura)", "Einstellungsdatei (nur lesen)", "Fichier de réglages (lecture seule)", "File delle impostazioni (sola lettura)", "設定ファイル(読み取り専用)", "设置文件(只读)", "Ficheiro de definições (só de leitura)"],
            Msg::PanelStatus => ["Machine status", "Estado de la máquina", "Maschinenstatus", "État de la machine", "Stato della macchina", "機械の状態", "设备状态", "Estado da máquina"],
            Msg::SendToQueue => ["Send to the queue", "Enviar a la cola", "An die Warteschlange senden", "Envoyer à la file d'attente", "Invia alla coda", "キューに送る", "发送到队列", "Enviar para a fila"],
            Msg::ExportGcode => ["Export G-code", "Exportar G-code", "G-Code exportieren", "Exporter le G-code", "Esporta il G-code", "Gコードを書き出す", "导出 G 代码", "Exportar o G-code"],
            Msg::ExportToLabel => ["Export to", "Exportar a", "Exportieren nach", "Exporter vers", "Esporta in", "書き出し先", "导出到", "Exportar para"],
            Msg::ExportPathHint => ["Name of the .gcode file to write", "Nombre del archivo .gcode que se escribe", "Name der zu schreibenden .gcode-Datei", "Nom du fichier .gcode à écrire", "Nome del file .gcode da scrivere", "書き込む .gcode ファイル名", "要写入的 .gcode 文件名", "Nome do ficheiro .gcode a escrever"],
            Msg::Exported => ["G-code written to {}", "G-code escrito en {}", "G-Code nach {} geschrieben", "G-code écrit dans {}", "G-code scritto in {}", "G コードを {} に書き込みました", "G 代码已写入 {}", "G-code escrito em {}"],
            Msg::NothingToExport => ["Slice first: there is no G-code to write yet", "Lamine primero: todavía no hay G-code que escribir", "Zuerst slicen: Es gibt noch keinen G-Code zum Schreiben", "Découpez d'abord : il n'y a pas encore de G-code à écrire", "Elabora prima: non c'è ancora G-code da scrivere", "先にスライスしてください。書き出す G コードがまだありません", "请先切片:还没有可写入的 G 代码", "Fatie primeiro: ainda não há G-code para escrever"],
            Msg::UpdatesViaUpdater => ["Updates are looked for with the Electro Hobby 3D updater: open it to see if there is a newer version", "Las actualizaciones se buscan con el actualizador de Electro Hobby 3D: ábralo para ver si hay una versión más nueva", "Aktualisierungen sucht der Electro-Hobby-3D-Updater: Öffnen Sie ihn, um zu sehen, ob es eine neuere Version gibt", "Les mises à jour se cherchent avec l'outil de mise à jour d'Electro Hobby 3D : ouvrez-le pour voir s'il existe une version plus récente", "Gli aggiornamenti si cercano con l'updater di Electro Hobby 3D: aprilo per vedere se c'è una versione più recente", "更新は Electro Hobby 3D のアップデーターで確認します。開いて新しいバージョンがあるか確かめてください", "更新通过 Electro Hobby 3D 更新程序查找:打开它即可查看是否有新版本", "As atualizações procuram-se com o atualizador da Electro Hobby 3D: abra-o para ver se há uma versão mais recente"],
            Msg::OpenTypePath => ["Type the path of a model in the Objects panel and press Open", "Escriba la ruta de un modelo en el panel de objetos y pulse Abrir", "Geben Sie im Objektbereich den Pfad eines Modells ein und drücken Sie Öffnen", "Saisissez le chemin d'un modèle dans le panneau des objets, puis appuyez sur Ouvrir", "Digita il percorso di un modello nel pannello degli oggetti e premi Apri", "オブジェクトパネルにモデルのパスを入力して「開く」を押してください", "请在对象面板中输入模型路径,然后点击“打开”", "Escreva o caminho de um modelo no painel de objetos e prima Abrir"],
            Msg::SaveTypePath => ["Type the name of the project in the Project panel and press Save", "Escriba el nombre del proyecto en el panel de proyecto y pulse Guardar", "Geben Sie im Projektbereich den Namen des Projekts ein und drücken Sie Speichern", "Saisissez le nom du projet dans le panneau du projet, puis appuyez sur Enregistrer", "Digita il nome del progetto nel pannello del progetto e premi Salva", "プロジェクトパネルにプロジェクト名を入力して「保存」を押してください", "请在项目面板中输入项目名称,然后点击“保存”", "Escreva o nome do projeto no painel do projeto e prima Guardar"],
            Msg::FilamentSearchHint => ["Maker, material or name", "Fabricante, material o nombre", "Hersteller, Material oder Name", "Fabricant, matière ou nom", "Produttore, materiale o nome", "メーカー、素材、名前", "品牌、材料或名称", "Fabricante, material ou nome"],
            Msg::FilamentMaker => ["Maker", "Fabricante", "Hersteller", "Fabricant", "Produttore", "メーカー", "品牌", "Fabricante"],
            Msg::FilamentsShown => ["{} of {} filaments", "{} de {} filamentos", "{} von {} Filamenten", "{} filaments sur {}", "{} filamenti su {}", "{} / {} 件のフィラメント", "{} / {} 种耗材", "{} de {} filamentos"],
            Msg::PfTitle => ["Before printing", "Antes de imprimir", "Vor dem Drucken", "Avant d'imprimer", "Prima di stampare", "印刷の前に", "打印前", "Antes de imprimir"],
            Msg::PfNoFilament => ["Choose a filament to check it before printing", "Elija un filamento para comprobarlo antes de imprimir", "Wählen Sie ein Filament, um es vor dem Drucken zu prüfen", "Choisissez un filament pour le vérifier avant d'imprimer", "Scegli un filamento per controllarlo prima di stampare", "印刷前に確認するフィラメントを選んでください", "请选择一种耗材,以便在打印前检查", "Escolha um filamento para o verificar antes de imprimir"],
            Msg::PfClear => ["Nothing to warn about for this filament", "Nada que advertir para este filamento", "Für dieses Filament gibt es keine Warnung", "Rien à signaler pour ce filament", "Niente da segnalare per questo filamento", "このフィラメントについて警告はありません", "这种耗材没有需要提醒的事项", "Nada a avisar para este filamento"],
            Msg::PfNozzleTemp => ["The nozzle is set to {} C, outside the {} to {} C of this filament", "La boquilla está a {} C, fuera de los {} a {} C de este filamento", "Die Düse ist auf {} C eingestellt, außerhalb der {} bis {} C dieses Filaments", "La buse est réglée à {} C, hors des {} à {} C de ce filament", "L'ugello è a {} C, fuori dai {} - {} C di questo filamento", "ノズルは {} C に設定されていますが、このフィラメントの {} ~ {} C の範囲外です", "喷嘴设为 {} C,超出此耗材的 {} 至 {} C 范围", "O bico está a {} C, fora dos {} a {} C deste filamento"],
            Msg::PfBedTemp => ["The bed is set to {} C, outside the {} to {} C of this filament", "La cama está a {} C, fuera de los {} a {} C de este filamento", "Das Bett ist auf {} C eingestellt, außerhalb der {} bis {} C dieses Filaments", "Le plateau est réglé à {} C, hors des {} à {} C de ce filament", "Il piano è a {} C, fuori dai {} - {} C di questo filamento", "ベッドは {} C に設定されていますが、このフィラメントの {} ~ {} C の範囲外です", "热床设为 {} C,超出此耗材的 {} 至 {} C 范围", "A mesa está a {} C, fora dos {} a {} C deste filamento"],
            Msg::PfFlow => ["The flow of {} mm3/s is over the {} mm3/s this filament takes: slow the print down", "El caudal de {} mm3/s supera los {} mm3/s que admite este filamento: reduzca la velocidad", "Der Durchfluss von {} mm3/s liegt über den {} mm3/s dieses Filaments: Drucken Sie langsamer", "Le débit de {} mm3/s dépasse les {} mm3/s que ce filament supporte : ralentissez l'impression", "Il flusso di {} mm3/s supera i {} mm3/s di questo filamento: rallenta la stampa", "流量 {} mm3/s がこのフィラメントの上限 {} mm3/s を超えています。速度を下げてください", "流量 {} mm3/s 超过此耗材可承受的 {} mm3/s:请降低打印速度", "O caudal de {} mm3/s excede os {} mm3/s que este filamento aceita: reduza a velocidade"],
            Msg::PfDry => ["Dry the filament before printing: {} C for {} h", "Seque el filamento antes de imprimir: {} C durante {} h", "Trocknen Sie das Filament vor dem Drucken: {} C für {} h", "Séchez le filament avant d'imprimer : {} C pendant {} h", "Asciuga il filamento prima di stampare: {} C per {} h", "印刷前にフィラメントを乾燥してください: {} C で {} 時間", "打印前请先烘干耗材:{} C,{} 小时", "Seque o filamento antes de imprimir: {} C durante {} h"],
            Msg::PfHardened => ["This filament wears a brass nozzle: use a hardened one", "Este filamento desgasta una boquilla de latón: use una endurecida", "Dieses Filament verschleißt eine Messingdüse: Verwenden Sie eine gehärtete", "Ce filament use une buse en laiton : utilisez une buse durcie", "Questo filamento consuma un ugello in ottone: usa uno temprato", "このフィラメントは真鍮ノズルを摩耗させます。硬化ノズルを使ってください", "此耗材会磨损黄铜喷嘴:请使用硬化喷嘴", "Este filamento desgasta um bico de latão: use um endurecido"],
            Msg::PfEnclosure => ["A closed printer is advised for this filament", "Se aconseja una impresora cerrada para este filamento", "Für dieses Filament wird ein geschlossener Drucker empfohlen", "Une imprimante fermée est conseillée pour ce filament", "Per questo filamento è consigliata una stampante chiusa", "このフィラメントには密閉型プリンターをお勧めします", "此耗材建议使用封闭式打印机", "Aconselha-se uma impressora fechada para este filamento"],
            Msg::PfDirectDrive => ["A direct drive extruder is advised for this filament", "Se aconseja un extrusor de accionamiento directo para este filamento", "Für dieses Filament wird ein Direktantrieb empfohlen", "Une extrusion directe est conseillée pour ce filament", "Per questo filamento è consigliato un estrusore diretto", "このフィラメントにはダイレクトドライブのエクストルーダーをお勧めします", "此耗材建议使用直驱挤出机", "Aconselha-se um extrusor de acionamento direto para este filamento"],
            Msg::NozzleHardened => ["Hardened nozzle", "Boquilla endurecida", "Gehärtete Düse", "Buse durcie", "Ugello temprato", "硬化ノズル", "硬化喷嘴", "Bico endurecido"],
            Msg::ReportTimeByKind => ["Where the time goes: {}", "Adónde va el tiempo: {}", "Wohin die Zeit geht: {}", "Où va le temps : {}", "Dove va il tempo: {}", "時間の内訳: {}", "时间花在哪里：{}", "Para onde vai o tempo: {}"],
            Msg::KindOther => ["Travel and the rest", "Desplazamientos y el resto", "Leerfahrten und der Rest", "Déplacements et le reste", "Spostamenti e il resto", "移動とその他", "空走及其他", "Deslocações e o resto"],
            Msg::FitSize => ["The job takes {} x {} x {} mm and the printer has {} x {} x {} mm", "El trabajo ocupa {} x {} x {} mm y la impresora tiene {} x {} x {} mm", "Der Auftrag braucht {} x {} x {} mm und der Drucker hat {} x {} x {} mm", "La pièce demande {} x {} x {} mm et l'imprimante offre {} x {} x {} mm", "Il lavoro occupa {} x {} x {} mm e la stampante ha {} x {} x {} mm", "必要な大きさは {} x {} x {} mm、プリンターは {} x {} x {} mm です", "任务需要 {} x {} x {} mm，打印机为 {} x {} x {} mm", "O trabalho ocupa {} x {} x {} mm e a impressora tem {} x {} x {} mm"],
            Msg::FitYes => ["It fits", "Cabe", "Es passt", "La pièce tient", "Ci sta", "収まります", "放得下", "Cabe"],
            Msg::FitNo => ["It does not fit: {} mm too much along {}", "No cabe: sobran {} mm en {}", "Es passt nicht: {} mm zu viel entlang {}", "La pièce ne tient pas : {} mm de trop selon {}", "Non ci sta: {} mm di troppo lungo {}", "収まりません。{} mm 超過（{} 方向）", "放不下：超出 {} mm（{} 方向）", "Não cabe: {} mm a mais em {}"],
            Msg::FitTurned => ["It fits if it is turned by 90 degrees about the vertical", "Cabe si se gira 90 grados sobre el eje vertical", "Es passt, wenn es um 90 Grad um die Senkrechte gedreht wird", "La pièce tient si on la tourne de 90 degrés autour de la verticale", "Ci sta se ruotato di 90 gradi attorno alla verticale", "垂直軸まわりに 90 度回せば収まります", "绕竖直轴旋转 90 度即可放下", "Cabe se for rodado 90 graus em torno da vertical"],
            Msg::FitDefaultHeight => ["It is {} mm high, over the {} mm the maker uses by default: check the machine before printing the last part", "Mide {} mm de alto, más que los {} mm que el fabricante usa por defecto: revise la máquina antes de imprimir la parte final", "Es ist {} mm hoch, mehr als die {} mm, die der Hersteller standardmäßig nutzt: prüfen Sie die Maschine, bevor Sie den letzten Teil drucken", "La hauteur est de {} mm, au-delà des {} mm utilisés par défaut par le fabricant : vérifiez la machine avant d'imprimer la dernière partie", "È alto {} mm, oltre i {} mm che il produttore usa di default: controllare la macchina prima di stampare l'ultima parte", "高さ {} mm は、メーカーが標準で使う {} mm を超えています。最後の部分を印刷する前に機体を確認してください", "高度 {} mm 超过厂商默认使用的 {} mm：打印最后部分前请检查机器", "Tem {} mm de altura, acima dos {} mm que o fabricante usa por predefinição: verifique a máquina antes de imprimir a parte final"],
            Msg::FitSpeed => ["{} is {} mm/s, over the {} mm/s the maker states", "{} es {} mm/s, más que los {} mm/s que declara el fabricante", "{} ist {} mm/s, mehr als die {} mm/s des Herstellers", "{} vaut {} mm/s, au-delà des {} mm/s annoncés par le fabricant", "{} è {} mm/s, oltre i {} mm/s dichiarati dal produttore", "{} は {} mm/s で、メーカー公称の {} mm/s を超えています", "{} 为 {} mm/s，超过厂商标称的 {} mm/s", "{} é {} mm/s, acima dos {} mm/s declarados pelo fabricante"],
            Msg::FitAccel => ["The time is worked out with {} mm/s2, the most the maker states", "El tiempo se calcula con {} mm/s2, lo máximo que declara el fabricante", "Die Zeit wird mit {} mm/s2 berechnet, dem Höchstwert des Herstellers", "La durée est calculée avec {} mm/s2, le maximum annoncé par le fabricant", "Il tempo è calcolato con {} mm/s2, il massimo dichiarato dal produttore", "時間はメーカー公称の上限 {} mm/s2 で計算します", "时间按厂商标称上限 {} mm/s2 计算", "O tempo é calculado com {} mm/s2, o máximo declarado pelo fabricante"],
            Msg::FitFlow => ["The flow is held to {} mm3/s: a faster line is slowed down, never thinned", "El caudal se limita a {} mm3/s: una línea más rápida se frena, nunca se adelgaza", "Der Durchfluss wird auf {} mm3/s begrenzt: eine schnellere Bahn wird verlangsamt, nie dünner", "Le débit est limité à {} mm3/s : une ligne trop rapide est ralentie, jamais amincie", "La portata è limitata a {} mm3/s: una linea più veloce viene rallentata, mai assottigliata", "流量は {} mm3/s に抑えます。速すぎる線は遅くし、細くはしません", "流量限制为 {} mm3/s：过快的线条会减速，不会变细", "O caudal é limitado a {} mm3/s: uma linha mais rápida é abrandada, nunca afinada"],
            Msg::FitNozzle => ["The printer does not name a {} mm nozzle", "La impresora no incluye una boquilla de {} mm", "Der Drucker nennt keine Düse von {} mm", "L'imprimante ne propose pas de buse de {} mm", "La stampante non prevede un ugello da {} mm", "このプリンターには {} mm ノズルの記載がありません", "该打印机未列出 {} mm 喷嘴", "A impressora não indica um bico de {} mm"],
            Msg::FitFilamentDiameter => ["The printer takes {} mm filament and the settings say {} mm", "La impresora usa filamento de {} mm y los ajustes dicen {} mm", "Der Drucker nimmt {}-mm-Filament, die Einstellungen sagen {} mm", "L'imprimante prend du filament de {} mm et les réglages indiquent {} mm", "La stampante usa filamento da {} mm e le impostazioni dicono {} mm", "プリンターは {} mm フィラメントですが、設定は {} mm です", "打印机使用 {} mm 耗材，而设置为 {} mm", "A impressora usa filamento de {} mm e as definições indicam {} mm"],
            Msg::FitNoFigures => ["The highest speed and flow of this printer are not known here, so they are not checked", "Aquí no se conocen la velocidad ni el caudal máximos de esta impresora, así que no se comprueban", "Höchstgeschwindigkeit und maximaler Durchfluss dieses Druckers sind hier nicht bekannt und werden nicht geprüft", "La vitesse et le débit maximaux de cette imprimante ne sont pas connus ici, ils ne sont donc pas vérifiés", "Qui non si conoscono velocità e portata massime di questa stampante, quindi non vengono controllate", "このプリンターの最大速度と最大流量は不明のため、確認しません", "此处不知道该打印机的最大速度和流量，因此不检查", "Aqui não se conhecem a velocidade nem o caudal máximos desta impressora, por isso não são verificados"],
            Msg::FitUnchecked => ["Still to be checked on the maker's page: {}", "Falta comprobar en la página del fabricante: {}", "Auf der Seite des Herstellers noch zu prüfen: {}", "Reste à vérifier sur la page du fabricant : {}", "Da controllare ancora sulla pagina del produttore: {}", "メーカーのページで未確認: {}", "仍需在厂商页面核实：{}", "Falta confirmar na página do fabricante: {}"],
            Msg::NoteFilament => ["filament {}: nozzle {} C, bed {} C, fan {} %", "filamento {}: boquilla {} C, cama {} C, ventilador {} %", "Filament {}: Düse {} C, Bett {} C, Lüfter {} %", "filament {} : buse {} C, plateau {} C, ventilateur {} %", "filamento {}: ugello {} C, piano {} C, ventola {} %", "フィラメント {}：ノズル {} C、ベッド {} C、ファン {} %", "耗材 {}：喷嘴 {} C，热床 {} C，风扇 {} %", "filamento {}: bico {} C, mesa {} C, ventoinha {} %"],
            Msg::NoteFilamentFlow => ["flow: held to {} mm3/s, what the maker gives for the filament", "caudal: limitado a {} mm3/s, lo que indica el fabricante del filamento", "Durchfluss: auf {} mm3/s begrenzt, so gibt es der Hersteller des Filaments an", "débit : limité à {} mm3/s, la valeur du fabricant du filament", "portata: limitata a {} mm3/s, quanto indica il produttore del filamento", "流量：フィラメントメーカーの値 {} mm3/s に制限", "流量：限制为 {} mm3/s，即耗材厂商给出的数值", "caudal: limitado a {} mm3/s, o que o fabricante do filamento indica"],
            Msg::HeldMachineFlow => ["flow: held to {} mm3/s, the most the maker states for the printer", "caudal: limitado a {} mm3/s, el máximo que declara el fabricante de la impresora", "Durchfluss: auf {} mm3/s begrenzt, das Höchste laut Hersteller des Druckers", "débit : limité à {} mm3/s, le maximum annoncé par le fabricant de l'imprimante", "portata: limitata a {} mm3/s, il massimo dichiarato dal produttore della stampante", "流量：プリンターメーカー公称の上限 {} mm3/s に制限", "流量：限制为 {} mm3/s，即打印机厂商标称的上限", "caudal: limitado a {} mm3/s, o máximo declarado pelo fabricante da impressora"],
            Msg::HeldOwnGcode => ["your own start or end G-code is in the file, checked line by line", "su G-code de inicio o de fin está en el archivo, comprobado línea por línea", "Ihr eigener Start- oder End-G-Code steht in der Datei, Zeile für Zeile geprüft", "votre G-code de début ou de fin est dans le fichier, vérifié ligne par ligne", "il suo G-code iniziale o finale è nel file, controllato riga per riga", "独自の開始・終了 G-code を 1 行ずつ確認してファイルに入れました", "您自己的起始或结束 G-code 已逐行检查并写入文件", "o seu G-code de início ou de fim está no ficheiro, verificado linha a linha"],
            Msg::MultiChange => ["change at layer {}: tool {} to tool {}, purge asked {} mm3, laid in the tower {} mm3", "cambio en la capa {}: herramienta {} a herramienta {}, purga pedida {} mm3, depositada en la torre {} mm3", "Wechsel bei Schicht {}: Werkzeug {} zu Werkzeug {}, Spülung {} mm3 verlangt, {} mm3 im Turm abgelegt", "changement à la couche {} : outil {} vers outil {}, purge demandée {} mm3, déposée dans la tour {} mm3", "cambio allo strato {}: utensile {} a utensile {}, spurgo richiesto {} mm3, depositato nella torre {} mm3", "レイヤー {} で交換：ツール {} からツール {} へ、パージ要求 {} mm3、タワーに出した量 {} mm3", "第 {} 层换料：工具 {} 换为工具 {}，要求冲洗 {} mm3，塔内实际排出 {} mm3", "mudança na camada {}: ferramenta {} para ferramenta {}, purga pedida {} mm3, depositada na torre {} mm3"],
            Msg::MultiTool => ["tool {} ({}): {} m of filament, {} g", "herramienta {} ({}): {} m de filamento, {} g", "Werkzeug {} ({}): {} m Filament, {} g", "outil {} ({}) : {} m de filament, {} g", "utensile {} ({}): {} m di filamento, {} g", "ツール {}（{}）：フィラメント {} m、{} g", "工具 {}（{}）：耗材 {} m，{} g", "ferramenta {} ({}): {} m de filamento, {} g"],
            Msg::MultiTitle => ["Several materials (off while there are no tools)", "Varios materiales (apagado mientras no haya herramientas)", "Mehrere Materialien (aus, solange keine Werkzeuge angegeben sind)", "Plusieurs matières (désactivé tant qu'il n'y a pas d'outils)", "Più materiali (spento finché non ci sono utensili)", "複数の材料（ツールがない間はオフ）", "多种材料（未填写工具时关闭）", "Vários materiais (desligado enquanto não houver ferramentas)"],
            Msg::MultiToolsHint => ["tools: filament:RRGGBB, filament:RRGGBB", "herramientas: filamento:RRGGBB, filamento:RRGGBB", "Werkzeuge: Filament:RRGGBB, Filament:RRGGBB", "outils : filament:RRGGBB, filament:RRGGBB", "utensili: filamento:RRGGBB, filamento:RRGGBB", "ツール：フィラメント:RRGGBB, フィラメント:RRGGBB", "工具：耗材:RRGGBB, 耗材:RRGGBB", "ferramentas: filamento:RRGGBB, filamento:RRGGBB"],
            Msg::MultiChangesHint => ["changes: layer:tool or heightmm:tool, ...", "cambios: capa:herramienta o alturamm:herramienta, ...", "Wechsel: Schicht:Werkzeug oder Höhemm:Werkzeug, ...", "changements : couche:outil ou hauteurmm:outil, ...", "cambi: strato:utensile o altezzamm:utensile, ...", "交換：レイヤー:ツール または 高さmm:ツール, ...", "换料：层:工具 或 高度mm:工具, ...", "mudanças: camada:ferramenta ou alturamm:ferramenta, ..."],
            Msg::MultiSettingsHint => ["tower and purge: key=value; key=value", "torre y purga: clave=valor; clave=valor", "Turm und Spülung: Schlüssel=Wert; Schlüssel=Wert", "tour et purge : clé=valeur ; clé=valeur", "torre e spurgo: chiave=valore; chiave=valore", "タワーとパージ：キー=値; キー=値", "擦料塔与冲洗：键=值; 键=值", "torre e purga: chave=valor; chave=valor"],
            Msg::MultiOffsetsHint => ["head offsets: tool_1 = X, Y, Z; tool_2 = X, Y, Z", "desplazamientos de cabezales: tool_1 = X, Y, Z; tool_2 = X, Y, Z", "Kopfversätze: tool_1 = X, Y, Z; tool_2 = X, Y, Z", "décalages des têtes : tool_1 = X, Y, Z ; tool_2 = X, Y, Z", "scostamenti delle teste: tool_1 = X, Y, Z; tool_2 = X, Y, Z", "ヘッドのオフセット：tool_1 = X, Y, Z; tool_2 = X, Y, Z", "喷头偏移：tool_1 = X, Y, Z; tool_2 = X, Y, Z", "deslocamentos das cabeças: tool_1 = X, Y, Z; tool_2 = X, Y, Z"],
            Msg::MultiPaintHint => ["paint file of the model (COUNT:TOOL), instead of the changes", "archivo de pintura del modelo (CUENTA:HERRAMIENTA), en vez de los cambios", "Bemalungsdatei des Modells (ANZAHL:WERKZEUG), statt der Wechsel", "fichier de peinture du modèle (NOMBRE:OUTIL), à la place des changements", "file di pittura del modello (NUMERO:UTENSILE), al posto dei cambi", "モデルの塗装ファイル（個数:ツール）。切り替えの代わりに指定", "模型的涂色文件（数量:工具），用于代替换料设置", "ficheiro de pintura do modelo (CONTAGEM:FERRAMENTA), em vez das trocas"],
            Msg::SuiteFilamentFromProject => ["The filament {} comes from the project and is not in the database: check its temperatures before printing", "El filamento {} viene del proyecto y no está en la base de datos: compruebe sus temperaturas antes de imprimir", "Das Filament {} stammt aus dem Projekt und steht nicht in der Datenbank: prüfen Sie vor dem Druck seine Temperaturen", "Le filament {} vient du projet et n'est pas dans la base de données : vérifiez ses températures avant d'imprimer", "Il filamento {} viene dal progetto e non è nella base di dati: controlli le sue temperature prima di stampare", "フィラメント {} はプロジェクト由来で、データベースにありません。印刷前に温度を確認してください", "耗材 {} 来自项目，数据库中没有：打印前请核对其温度", "O filamento {} vem do projeto e não está na base de dados: verifique as suas temperaturas antes de imprimir"],
            Msg::SuiteFilamentKept => ["The project has its own profile of the filament {} that differs from the database: the one of the database is used", "El proyecto trae su propio perfil del filamento {}, distinto del de la base de datos: se usa el de la base de datos", "Das Projekt hat ein eigenes Profil des Filaments {}, das von der Datenbank abweicht: Es gilt das der Datenbank", "Le projet a son propre profil du filament {}, différent de la base de données : celui de la base est utilisé", "Il progetto ha un proprio profilo del filamento {} diverso dalla base di dati: si usa quello della base", "プロジェクトのフィラメント {} の設定はデータベースと異なります。データベースの方を使います", "项目中耗材 {} 的配置与数据库不同：使用数据库中的配置", "O projeto traz um perfil próprio do filamento {}, diferente da base de dados: usa-se o da base de dados"],
            Msg::SuiteFilamentProjectUsed => ["The profile of the project of the filament {} is used in this window: the database is not changed", "En esta ventana se usa el perfil del proyecto del filamento {}: la base de datos no cambia", "In diesem Fenster gilt das Profil des Projekts für das Filament {}: Die Datenbank bleibt unverändert", "Cette fenêtre utilise le profil du projet pour le filament {} : la base de données ne change pas", "In questa finestra si usa il profilo del progetto per il filamento {}: la base di dati non cambia", "このウィンドウではフィラメント {} にプロジェクトの設定を使います。データベースは変わりません", "此窗口中耗材 {} 使用项目的配置：数据库不会改变", "Nesta janela usa-se o perfil do projeto para o filamento {}: a base de dados não muda"],
            Msg::SuiteFilamentChoiceKept => ["Your choice of filament is kept in the project: you are asked again only if the values change", "Su elección de filamento queda guardada en el proyecto: solo se le vuelve a preguntar si los valores cambian", "Ihre Filamentwahl ist im Projekt gespeichert: Gefragt wird nur wieder, wenn sich die Werte ändern", "Votre choix de filament est enregistré dans le projet : la question ne revient que si les valeurs changent", "La sua scelta del filamento è salvata nel progetto: la domanda torna solo se i valori cambiano", "フィラメントの選択はプロジェクトに保存されました。値が変わらない限り再び尋ねません", "您的耗材选择已保存到项目中：只有数值改变时才会再次询问", "A sua escolha de filamento fica guardada no projeto: só volta a ser perguntada se os valores mudarem"],
            Msg::SuiteFilamentChoiceLater => ["Your choice of filament is not in the project yet: it is written with the next save", "Su elección de filamento aún no está en el proyecto: se escribe al guardar", "Ihre Filamentwahl ist noch nicht im Projekt: Sie wird beim nächsten Speichern geschrieben", "Votre choix de filament n'est pas encore dans le projet : il sera écrit au prochain enregistrement", "La sua scelta del filamento non è ancora nel progetto: viene scritta al prossimo salvataggio", "フィラメントの選択はまだプロジェクトにありません。次の保存で書き込みます", "您的耗材选择尚未写入项目：下次保存时写入", "A sua escolha de filamento ainda não está no projeto: é escrita na próxima gravação"],
            Msg::SuiteFilamentChooseTitle => ["Which filament is used", "Qué filamento se usa", "Welches Filament gilt", "Quel filament utiliser", "Quale filamento usare", "どのフィラメントを使うか", "使用哪一个耗材", "Que filamento se usa"],
            Msg::SuiteFilamentColSetting => ["Setting", "Ajuste", "Einstellung", "Réglage", "Impostazione", "設定項目", "参数", "Definição"],
            Msg::SuiteFilamentColDatabase => ["Database", "Base de datos", "Datenbank", "Base de données", "Base di dati", "データベース", "数据库", "Base de dados"],
            Msg::SuiteFilamentColProject => ["Project", "Proyecto", "Projekt", "Projet", "Progetto", "プロジェクト", "项目", "Projeto"],
            Msg::SuiteFilamentUseDatabase => ["Use the database's", "Usar el de la base de datos", "Das der Datenbank verwenden", "Utiliser celui de la base", "Usare quello della base", "データベースの方を使う", "使用数据库的", "Usar o da base de dados"],
            Msg::SuiteFilamentUseProject => ["Use the project's", "Usar el del proyecto", "Das des Projekts verwenden", "Utiliser celui du projet", "Usare quello del progetto", "プロジェクトの方を使う", "使用项目的", "Usar o do projeto"],
            Msg::SeqOrder => ["printing order, the lowest first: parts {}", "orden de impresión, de la más baja a la más alta: piezas {}", "Druckreihenfolge, die niedrigste zuerst: Teile {}", "ordre d'impression, de la plus basse à la plus haute : pièces {}", "ordine di stampa, dalla più bassa: pezzi {}", "印刷順（低いものから）：パーツ {}", "打印顺序（从低到高）：零件 {}", "ordem de impressão, da mais baixa para a mais alta: peças {}"],
            Msg::SeqClear => ["no collision between the parts, by shape (the moves between lines are not looked at)", "ninguna colisión entre las piezas, por forma (no se miran los desplazamientos entre líneas)", "keine Kollision zwischen den Teilen, nach Form (die Fahrten zwischen den Linien werden nicht geprüft)", "aucune collision entre les pièces, d'après leur forme (les déplacements entre les lignes ne sont pas examinés)", "nessuna collisione tra i pezzi, in base alla forma (gli spostamenti tra le linee non sono esaminati)", "形状によるパーツ間の衝突はありません（線と線の間の移動は調べていません）", "按形状判断，零件之间没有碰撞（线与线之间的移动未检查）", "nenhuma colisão entre as peças, pela forma (os movimentos entre linhas não são examinados)"],
            Msg::SeqHit => ["part {} would hit part {}: layer {}, nozzle at z {} mm, at ({}, {}) mm; the finished part reaches {} mm over {}", "la pieza {} chocaría con la pieza {}: capa {}, boquilla a z {} mm, en ({}, {}) mm; la pieza terminada llega a {} mm sobre {}", "Teil {} würde Teil {} treffen: Schicht {}, Düse bei z {} mm, an ({}, {}) mm; das fertige Teil reicht {} mm hoch über {}", "la pièce {} heurterait la pièce {} : couche {}, buse à z {} mm, en ({}, {}) mm ; la pièce terminée monte à {} mm au-dessus de {}", "il pezzo {} urterebbe il pezzo {}: strato {}, ugello a z {} mm, in ({}, {}) mm; il pezzo finito arriva a {} mm sopra {}", "パーツ {} がパーツ {} に衝突します：レイヤー {}、ノズル z {} mm、({}, {}) mm。完成済みのパーツは {} mm の高さで、当たる部分は {}", "零件 {} 会撞到零件 {}：第 {} 层，喷嘴 z {} mm，位于 ({}, {}) mm；已完成的零件高 {} mm，撞到 {}", "a peça {} chocaria com a peça {}: camada {}, bico a z {} mm, em ({}, {}) mm; a peça terminada chega a {} mm sobre {}"],
            Msg::SeqStepHead => ["step {} of the head", "el escalón {} del cabezal", "Stufe {} des Kopfes", "le palier {} de la tête", "il gradino {} della testa", "ヘッドの段 {}", "喷头的第 {} 级", "o degrau {} da cabeça"],
            Msg::SeqStepGantry => ["the gantry", "el pórtico", "die Portalbrücke", "le portique", "il portale", "ガントリー", "龙门架", "o pórtico"],
            Msg::WarnThin => ["warning: layer {} has a part thinner than the perimeters; it has fewer of them or none", "aviso: la capa {} tiene una parte más fina que los perímetros; lleva menos o ninguno", "Warnung: Schicht {} hat eine Stelle, die dünner als die Wände ist; dort sind es weniger oder keine", "attention : la couche {} a une partie plus fine que les parois ; elle en a moins ou aucune", "avviso: lo strato {} ha una parte più sottile delle pareti; ne ha meno o nessuna", "警告：レイヤー {} に外周より薄い部分があります。外周は少なくなるか、なくなります", "警告：第 {} 层有比外墙更薄的部分，该处外墙减少或没有", "aviso: a camada {} tem uma parte mais fina do que os perímetros; fica com menos ou nenhum"],
            Msg::WarnBodies => ["warning: from layer {} two bodies of the model lie over each other; what they share is left empty", "aviso: desde la capa {} dos cuerpos del modelo se solapan; lo que comparten queda vacío", "Warnung: ab Schicht {} überlappen sich zwei Körper des Modells; der gemeinsame Teil bleibt leer", "attention : à partir de la couche {}, deux corps du modèle se chevauchent ; la partie commune reste vide", "avviso: dallo strato {} due corpi del modello si sovrappongono; la parte comune resta vuota", "警告：レイヤー {} からモデルの 2 つの立体が重なっています。重なる部分は空になります", "警告：从第 {} 层起模型的两个实体相互重叠，重叠部分会留空", "aviso: a partir da camada {} dois corpos do modelo sobrepõem-se; a parte comum fica vazia"],
            Msg::ColdNozzle => ["The nozzle is set to {} °C: too cold to push filament", "La boquilla está a {} °C: demasiado fría para empujar filamento", "Die Düse steht auf {} °C: zu kalt, um Filament zu fördern", "La buse est réglée à {} °C : trop froide pour pousser du filament", "L'ugello è impostato a {} °C: troppo freddo per spingere il filamento", "ノズルの設定は {} °C です。フィラメントを押し出すには低すぎます", "喷嘴设定为 {} °C：温度过低，无法挤出耗材", "O bico está a {} °C: demasiado frio para empurrar filamento"],
            Msg::OutNotBambu => ["The .gcode.3mf package is only for printers of the Bambu family: write a .gcode file for this one", "El paquete .gcode.3mf es solo para impresoras de la familia Bambu: para esta escriba un archivo .gcode", "Das Paket .gcode.3mf ist nur für Drucker der Bambu-Familie: für diesen eine .gcode-Datei schreiben", "Le paquet .gcode.3mf ne vaut que pour les imprimantes de la famille Bambu : pour celle-ci, écrivez un fichier .gcode", "Il pacchetto .gcode.3mf è solo per le stampanti della famiglia Bambu: per questa scriva un file .gcode", ".gcode.3mf パッケージは Bambu 系プリンター専用です。このプリンターには .gcode を書き出してください", ".gcode.3mf 打包文件仅用于 Bambu 系列打印机：本打印机请写出 .gcode 文件", "O pacote .gcode.3mf é só para impressoras da família Bambu: para esta, escreva um ficheiro .gcode"],
            Msg::OutOther3mf => ["A .3mf name here must end in .gcode.3mf: G-code is not written into another .3mf file", "Un nombre .3mf aquí debe terminar en .gcode.3mf: no se escribe G-code en otro archivo .3mf", "Ein .3mf-Name muss hier auf .gcode.3mf enden: G-Code wird in keine andere .3mf-Datei geschrieben", "Ici, un nom .3mf doit finir par .gcode.3mf : aucun G-code n'est écrit dans un autre fichier .3mf", "Qui un nome .3mf deve finire in .gcode.3mf: il G-code non viene scritto in un altro file .3mf", "ここで .3mf を使う場合は .gcode.3mf で終わる必要があります。他の .3mf には G-code を書きません", "此处的 .3mf 名称必须以 .gcode.3mf 结尾：不会把 G-code 写入其他 .3mf 文件", "Aqui, um nome .3mf tem de terminar em .gcode.3mf: não se escreve G-code noutro ficheiro .3mf"],
            Msg::PackageNotTried => ["Package written. The maker does not publish its whole layout and no printer has been given one: try it with a person at the printer", "Paquete escrito. El fabricante no publica todo su formato y ninguna impresora ha recibido uno: pruébelo con una persona junto a la impresora", "Paket geschrieben. Der Hersteller veröffentlicht den Aufbau nicht vollständig und kein Drucker hat bisher eines erhalten: nur mit einer Person am Drucker testen", "Paquet écrit. Le fabricant n'en publie pas toute la structure et aucune imprimante n'en a reçu : essayez-le avec une personne près de l'imprimante", "Pacchetto scritto. Il produttore non ne pubblica tutta la struttura e nessuna stampante ne ha ricevuto uno: lo provi con una persona alla stampante", "パッケージを書き出しました。メーカーは構成をすべては公開しておらず、実機に渡したことはありません。プリンターのそばで試してください", "已写出打包文件。厂商未公开其完整结构，也尚未交给任何打印机：请有人在打印机旁时再试", "Pacote escrito. O fabricante não publica toda a sua estrutura e nenhuma impressora recebeu um: experimente com uma pessoa junto da impressora"],
            Msg::PackageLoose => ["This printer takes the package: use a name ending in .gcode.3mf", "Esta impresora usa el paquete: use un nombre terminado en .gcode.3mf", "Dieser Drucker nimmt das Paket: einen Namen mit der Endung .gcode.3mf verwenden", "Cette imprimante prend le paquet : utilisez un nom finissant par .gcode.3mf", "Questa stampante usa il pacchetto: usi un nome che finisce in .gcode.3mf", "このプリンターはパッケージを使います。.gcode.3mf で終わる名前にしてください", "本打印机使用打包文件：请使用以 .gcode.3mf 结尾的名称", "Esta impressora usa o pacote: use um nome terminado em .gcode.3mf"],
            Msg::PackageSumOk => ["the checksum of {} agrees", "la suma de comprobación de {} coincide", "die Prüfsumme von {} stimmt", "la somme de contrôle de {} concorde", "il checksum di {} coincide", "{} のチェックサムは一致します", "{} 的校验和一致", "a soma de verificação de {} coincide"],
            Msg::PackageSumBad => ["the checksum of {} does NOT agree: the file is damaged or was changed", "la suma de comprobación de {} NO coincide: el archivo está dañado o se ha cambiado", "die Prüfsumme von {} stimmt NICHT: die Datei ist beschädigt oder wurde geändert", "la somme de contrôle de {} NE concorde PAS : le fichier est abîmé ou a été modifié", "il checksum di {} NON coincide: il file è danneggiato o è stato modificato", "{} のチェックサムが一致しません。ファイルが壊れているか変更されています", "{} 的校验和不一致：文件已损坏或被改动", "a soma de verificação de {} NÃO coincide: o ficheiro está danificado ou foi alterado"],
            Msg::PackageSumMissing => ["{} has no checksum file beside it", "{} no tiene al lado el archivo de suma de comprobación", "neben {} liegt keine Prüfsummendatei", "{} n'a pas de fichier de somme de contrôle à côté", "{} non ha accanto il file del checksum", "{} にはチェックサムファイルがありません", "{} 旁边没有校验和文件", "{} não tem ao lado o ficheiro da soma de verificação"],
            Msg::CopiesNoRoom => ["{} of the {} copies do not fit on the bed: nothing is sliced", "{} de las {} copias no caben en la cama: no se lamina nada", "{} von {} Kopien passen nicht auf das Bett: nichts wird geschnitten", "{} des {} copies ne tiennent pas sur le plateau : rien n'est découpé", "{} delle {} copie non stanno sul piano: non viene sezionato nulla", "{} 個（全 {} 個中）がベッドに収まりません。スライスしません", "有 {} 个副本（共 {} 个）放不下热床：不进行切片", "{} das {} cópias não cabem na mesa: nada é fatiado"],
            Msg::BlockAllowed => ["{}: every line is allowed on this printer", "{}: todas las líneas están permitidas en esta impresora", "{}: jede Zeile ist auf diesem Drucker erlaubt", "{} : chaque ligne est permise sur cette imprimante", "{}: ogni riga è consentita su questa stampante", "{}：すべての行がこのプリンターで許可されます", "{}：每一行都可在本打印机上使用", "{}: todas as linhas são permitidas nesta impressora"],
            Msg::HeldTitle => ["What was held, and why", "Qué se ha limitado, y por qué", "Was begrenzt wurde und warum", "Ce qui a été limité, et pourquoi", "Cosa è stato limitato, e perché", "制限した内容とその理由", "限制了什么，以及原因", "O que foi limitado, e porquê"],
            Msg::HeldNothing => ["Slice to see what is held to the printer and to the filament", "Lamine para ver qué se limita según la impresora y el filamento", "Schneiden Sie, um zu sehen, was nach Drucker und Filament begrenzt wird", "Découpez pour voir ce qui est limité selon l'imprimante et le filament", "Esegua lo slicing per vedere cosa viene limitato da stampante e filamento", "スライスすると、プリンターとフィラメントによる制限が表示されます", "切片后即可查看按打印机和耗材限制的内容", "Fatie para ver o que é limitado pela impressora e pelo filamento"],
            Msg::LblProcess => ["Starting process", "Proceso de partida", "Ausgangsprozess", "Procédé de départ", "Processo di partenza", "開始プロセス", "起始工艺", "Processo inicial"],
            Msg::ProcessAsTyped => ["As typed", "Como está escrito", "Wie eingegeben", "Tel que saisi", "Come digitato", "入力どおり", "按输入值", "Como está escrito"],
            Msg::ProcessDraft => ["Draft", "Borrador", "Entwurf", "Brouillon", "Bozza", "下書き", "草稿", "Rascunho"],
            Msg::ProcessStandard => ["Standard", "Estándar", "Normal", "Normal", "Normale", "標準", "标准", "Normal"],
            Msg::ProcessFine => ["Fine", "Fino", "Fein", "Fin", "Fine", "高精細", "精细", "Fino"],
            Msg::ProcessStrong => ["Strong", "Resistente", "Stabil", "Solide", "Robusto", "強度重視", "高强度", "Resistente"],
            Msg::LblStartGcode => ["Your start G-code (file)", "Su G-code de inicio (archivo)", "Ihr Start-G-Code (Datei)", "Votre G-code de début (fichier)", "Il suo G-code iniziale (file)", "独自の開始 G-code（ファイル）", "您的起始 G-code（文件）", "O seu G-code de início (ficheiro)"],
            Msg::LblEndGcode => ["Your end G-code (file)", "Su G-code de fin (archivo)", "Ihr End-G-Code (Datei)", "Votre G-code de fin (fichier)", "Il suo G-code finale (file)", "独自の終了 G-code（ファイル）", "您的结束 G-code（文件）", "O seu G-code de fim (ficheiro)"],
            Msg::ExportKinds => ["A name ending in .gcode.3mf writes the package of a Bambu printer", "Un nombre terminado en .gcode.3mf escribe el paquete de una impresora Bambu", "Ein Name auf .gcode.3mf schreibt das Paket eines Bambu-Druckers", "Un nom finissant par .gcode.3mf écrit le paquet d'une imprimante Bambu", "Un nome che finisce in .gcode.3mf scrive il pacchetto di una stampante Bambu", ".gcode.3mf で終わる名前は Bambu プリンター用のパッケージを書き出します", "以 .gcode.3mf 结尾的名称会写出 Bambu 打印机的打包文件", "Um nome terminado em .gcode.3mf escreve o pacote de uma impressora Bambu"],
            Msg::SuiteSliceAgain => ["The G-code of the project is not loaded into the plan: the Project tab shows it; slice again to see and export one", "El G-code del proyecto no se carga en el plan: se muestra en la pestaña Proyecto; vuelva a laminar para ver y exportar uno", "Der G-Code des Projekts wird nicht in den Plan geladen: der Reiter Projekt zeigt ihn; erneut slicen, um einen anzusehen und zu exportieren", "Le G-code du projet n'est pas chargé dans le plan : l'onglet Projet l'affiche ; découpez de nouveau pour en voir et exporter un", "Il G-code del progetto non viene caricato nel piano: la scheda Progetto lo mostra; elabori di nuovo per vederne ed esportarne uno", "プロジェクトの G コードは計画に読み込まれません。「プロジェクト」タブで表示します。表示と書き出しには再スライスしてください", "项目的 G 代码不会载入切片计划:可在“项目”选项卡中查看;请重新切片以查看和导出", "O G-code do projeto não é carregado no plano: o separador Projeto mostra-o; volte a fatiar para ver e exportar um"],
            Msg::SuiteFilePath => ["Path of the file", "Ruta del archivo", "Pfad der Datei", "Chemin du fichier", "Percorso del file", "ファイルのパス", "文件路径", "Caminho do ficheiro"],
            Msg::SuiteFolderPath => ["Path of the folder", "Ruta de la carpeta", "Pfad des Ordners", "Chemin du dossier", "Percorso della cartella", "フォルダーのパス", "文件夹路径", "Caminho da pasta"],
            Msg::SuitePrinterUnknown => ["The printer of the project, {}, is not in the catalog: the chosen one stays", "La impresora del proyecto, {}, no está en el catálogo: se mantiene la elegida", "Der Drucker des Projekts, {}, ist nicht im Katalog: der gewählte bleibt", "L'imprimante du projet, {}, n'est pas au catalogue : celle qui est choisie reste", "La stampante del progetto, {}, non è nel catalogo: resta quella scelta", "プロジェクトのプリンター {} はカタログにありません。選択中のプリンターのままです", "项目的打印机 {} 不在目录中:保留当前所选", "A impressora do projeto, {}, não está no catálogo: mantém-se a escolhida"],
            Msg::SuiteFilamentUnknown => ["The filament of the project, {}, is not in the database: none is chosen", "El filamento del proyecto, {}, no está en la base de datos: no se elige ninguno", "Das Filament des Projekts, {}, ist nicht in der Datenbank: keines ist gewählt", "Le filament du projet, {}, n'est pas dans la base : aucun n'est choisi", "Il filamento del progetto, {}, non è nella base dati: nessuno è scelto", "プロジェクトのフィラメント {} はデータベースにありません。何も選択されていません", "项目的耗材 {} 不在数据库中:未选择任何耗材", "O filamento do projeto, {}, não está na base de dados: nenhum fica escolhido"],
            Msg::SuiteSaveFirst => ["The bed has changes that are not in the project: save it first", "La cama tiene cambios que no están en el proyecto: guarde antes", "Das Druckbett hat Änderungen, die nicht im Projekt sind: zuerst speichern", "Le plateau a des changements qui ne sont pas dans le projet : enregistrez d'abord", "Il piano ha modifiche che non sono nel progetto: salvi prima", "ベッドにプロジェクトへ未保存の変更があります。先に保存してください", "打印床上有尚未存入项目的更改:请先保存", "A mesa tem alterações que não estão no projeto: guarde primeiro"],
            Msg::ProjectProgramTitle => ["G-code of the project", "G-code del proyecto", "G-Code des Projekts", "G-code du projet", "G-code del progetto", "プロジェクトの G コード", "项目的 G 代码", "G-code do projeto"],
            Msg::ProjectProgramReadOnly => ["Shown only: it is not sent to a printer, and slicing makes its own", "Solo se muestra: no se envía a ninguna impresora, y al laminar se crea otro", "Nur Anzeige: er wird an keinen Drucker gesendet, und das Slicen erzeugt einen eigenen", "Affiché seulement : il n'est envoyé à aucune imprimante, et la découpe crée le sien", "Solo mostrato: non viene inviato a nessuna stampante, e l'elaborazione ne crea uno proprio", "表示のみです。プリンターには送信せず、スライスすると新しく作られます", "仅供查看:不会发送到打印机,切片会生成新的", "Apenas mostrado: não é enviado para nenhuma impressora, e o fatiamento cria o seu"],
            Msg::ProjectProgramLines => ["{}: {} lines", "{}: {} líneas", "{}: {} Zeilen", "{} : {} lignes", "{}: {} righe", "{}：{} 行", "{}：{} 行", "{}: {} linhas"],
            Msg::ProjectProgramHeatOk => ["No temperature command goes past the limits of {}", "Ninguna orden de temperatura supera los límites de {}", "Kein Temperaturbefehl überschreitet die Grenzen von {}", "Aucune commande de température ne dépasse les limites de {}", "Nessun comando di temperatura supera i limiti di {}", "{} の上限を超える温度指令はありません", "没有温度指令超过 {} 的上限", "Nenhum comando de temperatura ultrapassa os limites de {}"],
            Msg::ProjectProgramHeatBad => ["{} lines go past the limits of {}", "{} líneas superan los límites de {}", "{} Zeilen überschreiten die Grenzen von {}", "{} lignes dépassent les limites de {}", "{} righe superano i limiti di {}", "{} 行が {} の上限を超えています", "有 {} 行超过 {} 的上限", "{} linhas ultrapassam os limites de {}"],
            Msg::ProjectProgramLine => ["Line {}: {}", "Línea {}: {}", "Zeile {}: {}", "Ligne {} : {}", "Riga {}: {}", "{} 行目：{}", "第 {} 行：{}", "Linha {}: {}"],
            Msg::ProjectProgramNoPrinter => ["Temperatures not checked: choose a filament printer", "Temperaturas sin comprobar: elija una impresora de filamento", "Temperaturen nicht geprüft: wählen Sie einen Filamentdrucker", "Températures non vérifiées : choisissez une imprimante à filament", "Temperature non controllate: scelga una stampante a filamento", "温度は未確認です。フィラメント式プリンターを選択してください", "未检查温度:请选择一台耗材打印机", "Temperaturas não verificadas: escolha uma impressora de filamento"],
            Msg::ProjectProgramNotText => ["Temperatures not checked: it is not a text file", "Temperaturas sin comprobar: no es un archivo de texto", "Temperaturen nicht geprüft: keine Textdatei", "Températures non vérifiées : ce n'est pas un fichier texte", "Temperature non controllate: non è un file di testo", "テキストファイルではないため温度は未確認です", "不是文本文件,未检查温度", "Temperaturas não verificadas: não é um ficheiro de texto"],
            Msg::ProjectBlocksUse => ["Use the start and end G-code of the project", "Usar el G-code de inicio y fin del proyecto", "Start- und End-G-Code des Projekts verwenden", "Utiliser le G-code de début et de fin du projet", "Usa il G-code iniziale e finale del progetto", "プロジェクトの開始・終了 G コードを使う", "使用项目的起始和结束 G 代码", "Usar o G-code de início e fim do projeto"],
            Msg::ProjectBlocksRemove => ["Take them out of the project", "Quitarlos del proyecto", "Aus dem Projekt entfernen", "Les retirer du projet", "Toglili dal progetto", "プロジェクトから削除", "从项目中移除", "Retirá-los do projeto"],
            Msg::ProjectBlocksLines => ["Start: {} lines, end: {} lines", "Inicio: {} líneas, fin: {} líneas", "Start: {} Zeilen, Ende: {} Zeilen", "Début : {} lignes, fin : {} lignes", "Inizio: {} righe, fine: {} righe", "開始：{} 行、終了：{} 行", "起始：{} 行，结束：{} 行", "Início: {} linhas, fim: {} linhas"],
            Msg::ProjectBlocksNote => ["The project carries its own start or end G-code: the tick in the slice settings says whether the slice uses it", "El proyecto trae su propio G-code de inicio o fin: la casilla de los ajustes de laminado dice si se usa", "Das Projekt bringt eigenen Start- oder End-G-Code mit: das Häkchen in den Slice-Einstellungen sagt, ob er verwendet wird", "Le projet apporte son propre G-code de début ou de fin : la case des réglages de découpe dit s'il est utilisé", "Il progetto ha un proprio G-code iniziale o finale: la casella nelle impostazioni di elaborazione dice se si usa", "プロジェクトには独自の開始・終了 G コードがあります。使うかどうかはスライス設定のチェックで決まります", "项目带有自己的起始或结束 G 代码：切片设置中的勾选决定是否使用", "O projeto traz o seu próprio G-code de início ou fim: a caixa nas definições de fatiamento diz se é usado"],
            Msg::ProjectProgramMovesOk => ["No move goes past the build volume of {}", "Ningún movimiento sale del volumen de {}", "Keine Bewegung verlässt den Bauraum von {}", "Aucun mouvement ne sort du volume de {}", "Nessun movimento esce dal volume di {}", "{} の造形範囲を超える移動はありません", "没有移动超出 {} 的打印空间", "Nenhum movimento sai do volume de {}"],
            Msg::ProjectProgramMovesBad => ["Past the build volume of {}, lines: {}", "Fuera del volumen de {}, líneas: {}", "Außerhalb des Bauraums von {}, Zeilen: {}", "Hors du volume de {}, lignes : {}", "Fuori dal volume di {}, righe: {}", "{} の造形範囲外の行数：{}", "超出 {} 打印空间的行数：{}", "Fora do volume de {}, linhas: {}"],
            Msg::ProjectProgramMoveLine => ["Line {}: {} at {} mm", "Línea {}: {} en {} mm", "Zeile {}: {} bei {} mm", "Ligne {} : {} à {} mm", "Riga {}: {} a {} mm", "{} 行目：{} が {} mm", "第 {} 行：{} 位于 {} mm", "Linha {}: {} em {} mm"],
            Msg::ProjectProgramUnfollowed => ["Moves not followed, and so not checked: {}", "Movimientos no seguidos y por tanto sin comprobar: {}", "Nicht verfolgte und daher ungeprüfte Bewegungen: {}", "Mouvements non suivis, donc non vérifiés : {}", "Movimenti non seguiti e quindi non controllati: {}", "追跡できず未確認の移動数：{}", "无法跟踪、未作检查的移动数：{}", "Movimentos não seguidos e por isso não verificados: {}"],
            Msg::ProjectProgramRisks => ["Lines that act on the machine itself: {}", "Líneas que actúan sobre la propia máquina: {}", "Zeilen, die in die Maschine selbst eingreifen: {}", "Lignes qui agissent sur la machine elle-même : {}", "Righe che agiscono sulla macchina stessa: {}", "機械そのものを操作する行数：{}", "直接改动机器本身的行数：{}", "Linhas que atuam sobre a própria máquina: {}"],
            Msg::RiskProtection => ["turns off or raises a protection", "desactiva o sube una protección", "schaltet einen Schutz ab oder hebt ihn an", "désactive ou relève une protection", "disattiva o alza una protezione", "保護を無効にするか引き上げます", "关闭或提高保护限值", "desativa ou sobe uma proteção"],
            Msg::RiskPosition => ["changes where the machine takes itself to be", "cambia dónde cree estar la máquina", "ändert die angenommene Position der Maschine", "change la position que la machine croit occuper", "cambia la posizione che la macchina crede di avere", "機械が認識している位置を変えます", "改变机器认定的位置", "muda o sítio onde a máquina julga estar"],
            Msg::RiskSettings => ["changes or stores figures of the machine", "cambia o guarda cifras de la máquina", "ändert oder speichert Werte der Maschine", "modifie ou enregistre des valeurs de la machine", "modifica o salva valori della macchina", "機械の設定値を変更または保存します", "更改或保存机器参数", "altera ou guarda valores da máquina"],
            Msg::RiskFirmware => ["restarts or writes the firmware", "reinicia o escribe el firmware", "startet oder beschreibt die Firmware neu", "redémarre ou écrit le micrologiciel", "riavvia o scrive il firmware", "ファームウェアを再起動または書き換えます", "重启或写入固件", "reinicia ou grava o firmware"],
            Msg::ProjectProgramShowLayers => ["Show its layers", "Ver sus capas", "Schichten anzeigen", "Voir ses couches", "Mostra gli strati", "層を表示", "显示各层", "Ver as camadas"],
            Msg::ProjectProgramLayer => ["Layer {} of {}: Z {} mm", "Capa {} de {}: Z {} mm", "Schicht {} von {}: Z {} mm", "Couche {} sur {} : Z {} mm", "Strato {} di {}: Z {} mm", "層 {} / {}：Z {} mm", "第 {} 层，共 {} 层：Z {} mm", "Camada {} de {}: Z {} mm"],
            Msg::ProjectProgramNoLayers => ["It has no line that lays plastic", "No tiene ninguna línea que deposite plástico", "Er hat keine Linie, die Material aufträgt", "Il n'a aucune ligne qui dépose du plastique", "Non ha linee che depositano plastica", "材料を吐出する線がありません", "没有任何挤出线条", "Não tem nenhuma linha que deposite plástico"],
            Msg::SuiteProfileLowered => ["The printer profile of the project lowers these limits for this session: {}", "El perfil de impresora del proyecto baja estos límites en esta sesión: {}", "Das Druckerprofil des Projekts senkt diese Grenzen für diese Sitzung: {}", "Le profil d'imprimante du projet abaisse ces limites pour cette session : {}", "Il profilo stampante del progetto abbassa questi limiti per questa sessione: {}", "プロジェクトのプリンタープロファイルにより、このセッションでは次の上限が下がります：{}", "项目的打印机配置在本次会话中降低了这些限值：{}", "O perfil de impressora do projeto baixa estes limites nesta sessão: {}"],
            Msg::SuiteProfileNotRaised => ["The project asks for more than your printer allows; yours is kept: {}", "El proyecto pide más de lo que permite su impresora; se mantiene lo suyo: {}", "Das Projekt verlangt mehr, als Ihr Drucker erlaubt; Ihre Werte bleiben: {}", "Le projet demande plus que ce que permet votre imprimante ; vos valeurs sont conservées : {}", "Il progetto chiede più di quanto consente la sua stampante; restano i suoi valori: {}", "プロジェクトはお使いのプリンターの許容値を超えています。ご自身の値を保ちます：{}", "项目要求超过了您打印机的允许值，保留您的设置：{}", "O projeto pede mais do que a sua impressora permite; mantêm-se os seus valores: {}"],
            Msg::SuiteProfileOther => ["The printer profile of the project is of another printer and is not used: {}", "El perfil de impresora del proyecto es de otra impresora y no se usa: {}", "Das Druckerprofil des Projekts gehört zu einem anderen Drucker und wird nicht verwendet: {}", "Le profil d'imprimante du projet concerne une autre imprimante et n'est pas utilisé : {}", "Il profilo stampante del progetto è di un'altra stampante e non viene usato: {}", "プロジェクトのプリンタープロファイルは別の機種のため使いません：{}", "项目的打印机配置属于另一台打印机，未使用：{}", "O perfil de impressora do projeto é de outra impressora e não é usado: {}"],
            Msg::QualityTitle => ["Quality", "Calidad", "Qualität", "Qualité", "Qualità", "品質", "质量", "Qualidade"],
            Msg::SeamCorner => ["Sharpest corner", "Esquina más viva", "Schärfste Ecke", "Angle le plus vif", "Spigolo più vivo", "最も鋭い角", "最尖的角", "Canto mais vivo"],
            Msg::QualityOuterFirst => ["Outer wall first", "Pared exterior primero", "Außenwand zuerst", "Paroi extérieure d'abord", "Prima la parete esterna", "外壁を先に", "先打印外壁", "Parede exterior primeiro"],
            Msg::QualityOverhang => ["Hanging walls", "Paredes en voladizo", "Überhängende Wände", "Parois en surplomb", "Pareti a sbalzo", "張り出し壁", "悬垂外壁", "Paredes em consola"],
            Msg::QualityOverlap => ["Infill overlap", "Solape del relleno", "Füllungsüberlappung", "Recouvrement du remplissage", "Sovrapposizione riempimento", "インフィルの重なり", "填充重叠", "Sobreposição do enchimento"],
            Msg::QualityInterface => ["Support interface layers", "Capas de interfaz de soporte", "Stützen-Trennschichten", "Couches d'interface des supports", "Strati di interfaccia supporti", "サポート接触層", "支撑界面层数", "Camadas de interface do suporte"],
            Msg::QualityWipe => ["Wipe on retract", "Limpiar al retraer", "Wischen beim Rückzug", "Essuyage à la rétraction", "Pulizia in retrazione", "引き戻し時のワイプ", "回抽时擦嘴", "Limpar ao retrair"],
            Msg::QualityCrossing => ["Retract only across walls", "Retraer solo al cruzar paredes", "Rückzug nur über Wände", "Rétracter seulement en traversant", "Retrai solo attraversando pareti", "壁を越える時だけ引き戻す", "仅跨越外壁时回抽", "Retrair só ao cruzar paredes"],
            Msg::QualityFirstNozzle => ["First layer nozzle (0: same)", "Boquilla 1.ª capa (0: igual)", "Düse 1. Schicht (0: gleich)", "Buse 1re couche (0 : idem)", "Ugello 1° strato (0: uguale)", "初層ノズル（0：同じ）", "首层喷嘴（0：相同）", "Bico 1.ª camada (0: igual)"],
            Msg::QualityFirstBed => ["First layer bed (0: same)", "Cama 1.ª capa (0: igual)", "Bett 1. Schicht (0: gleich)", "Plateau 1re couche (0 : idem)", "Piatto 1° strato (0: uguale)", "初層ベッド（0：同じ）", "首层热床（0：相同）", "Base 1.ª camada (0: igual)"],
            Msg::QualitySkirt => ["Least skirt length", "Longitud mínima de falda", "Mindestlänge der Schürze", "Longueur minimale de la jupe", "Lunghezza minima dello skirt", "スカートの最小長", "裙边最小长度", "Comprimento mínimo da saia"],
            Msg::QualityMarks => ["Progress marks (M73)", "Marcas de progreso (M73)", "Fortschrittsmarken (M73)", "Repères de progression (M73)", "Segni di avanzamento (M73)", "進捗マーク（M73）", "进度标记（M73）", "Marcas de progresso (M73)"],
            Msg::QualityPauses => ["Pause before layers (10,25)", "Pausa antes de capas (10,25)", "Pause vor Schichten (10,25)", "Pause avant les couches (10,25)", "Pausa prima degli strati (10,25)", "一時停止する層（10,25）", "在这些层前暂停（10,25）", "Pausa antes das camadas (10,25)"],
            Msg::QualityPausesBad => ["The layers rise, from 2, separated by commas", "Las capas van en aumento, desde la 2, separadas por comas", "Schichten aufsteigend ab 2, durch Kommas getrennt", "Couches croissantes à partir de 2, séparées par des virgules", "Strati crescenti da 2, separati da virgole", "2 以上の層を昇順でカンマ区切り", "层号从 2 起递增，用逗号分隔", "As camadas sobem, a partir da 2, separadas por vírgulas"],
            Msg::ProjectProgramSpeedOk => ["No feed rate goes past {} mm/s, the top speed of {}", "Ninguna velocidad de avance supera {} mm/s, la máxima de {}", "Kein Vorschub überschreitet {} mm/s, die Höchstgeschwindigkeit von {}", "Aucune vitesse d'avance ne dépasse {} mm/s, la vitesse maximale de {}", "Nessuna velocità di avanzamento supera {} mm/s, il massimo di {}", "送り速度は {} mm/s（{} の最高速度）を超えていません", "没有进给速度超过 {} mm/s（{} 的最高速度）", "Nenhuma velocidade de avanço ultrapassa {} mm/s, o máximo de {}"],
            Msg::ProjectProgramSpeedBad => ["{} lines go faster than {} mm/s, the top speed of {}", "{} líneas superan los {} mm/s, la velocidad máxima de {}", "{} Zeilen sind schneller als {} mm/s, die Höchstgeschwindigkeit von {}", "{} lignes dépassent {} mm/s, la vitesse maximale de {}", "{} righe superano {} mm/s, la velocità massima di {}", "{} 行が {} mm/s（{} の最高速度）を超えています", "有 {} 行超过 {} mm/s（{} 的最高速度）", "{} linhas ultrapassam {} mm/s, a velocidade máxima de {}"],
            Msg::ProjectProgramNoTopSpeed => ["Speeds not checked: the maker states no top speed for {}", "Velocidades sin comprobar: el fabricante no indica velocidad máxima para {}", "Geschwindigkeiten nicht geprüft: Der Hersteller nennt für {} keine Höchstgeschwindigkeit", "Vitesses non vérifiées : le fabricant n'indique pas de vitesse maximale pour {}", "Velocità non controllate: il produttore non indica una velocità massima per {}", "速度は未確認：メーカーは {} の最高速度を示していません", "未检查速度：制造商未给出 {} 的最高速度", "Velocidades não verificadas: o fabricante não indica velocidade máxima para {}"],
            Msg::ProjectProgramAccelOk => ["No acceleration goes past {} mm/s2, the limit of {}", "Ninguna aceleración supera {} mm/s2, el límite de {}", "Keine Beschleunigung überschreitet {} mm/s2, die Grenze von {}", "Aucune accélération ne dépasse {} mm/s2, la limite de {}", "Nessuna accelerazione supera {} mm/s2, il limite di {}", "加速度は {} mm/s2（{} の上限）を超えていません", "没有加速度超过 {} mm/s2（{} 的上限）", "Nenhuma aceleração ultrapassa {} mm/s2, o limite de {}"],
            Msg::ProjectProgramAccelBad => ["{} lines ask for more than {} mm/s2, the limit of {}", "{} líneas piden más de {} mm/s2, el límite de {}", "{} Zeilen verlangen mehr als {} mm/s2, die Grenze von {}", "{} lignes demandent plus de {} mm/s2, la limite de {}", "{} righe chiedono più di {} mm/s2, il limite di {}", "{} 行が {} mm/s2（{} の上限）を超える加速度を指定しています", "有 {} 行要求超过 {} mm/s2（{} 的上限）", "{} linhas pedem mais de {} mm/s2, o limite de {}"],
            Msg::ProjectProgramNoAccel => ["Accelerations not checked: the maker states no acceleration for {}", "Aceleraciones sin comprobar: el fabricante no indica aceleración para {}", "Beschleunigungen nicht geprüft: Der Hersteller nennt für {} keine Beschleunigung", "Accélérations non vérifiées : le fabricant n'indique pas d'accélération pour {}", "Accelerazioni non controllate: il produttore non indica un'accelerazione per {}", "加速度は未確認：メーカーは {} の加速度を示していません", "未检查加速度：制造商未给出 {} 的加速度", "Acelerações não verificadas: o fabricante não indica aceleração para {}"],
            Msg::ProjectProgramFilamentBad => ["{} lines push or pull an absurd length of filament", "{} líneas empujan o recogen una longitud absurda de filamento", "{} Zeilen schieben oder ziehen eine absurde Länge Filament", "{} lignes poussent ou retirent une longueur de filament absurde", "{} righe spingono o ritraggono una lunghezza assurda di filamento", "{} 行が非常識な長さのフィラメントを送り出す、または引き戻しています", "有 {} 行推出或回抽的耗材长度不合理", "{} linhas empurram ou recolhem um comprimento absurdo de filamento"],
            Msg::ProjectProgramPauses => ["{} lines stop the print and wait for a person (change of filament or pause)", "{} líneas detienen la impresión y esperan a una persona (cambio de filamento o pausa)", "{} Zeilen halten den Druck an und warten auf eine Person (Filamentwechsel oder Pause)", "{} lignes arrêtent l'impression et attendent une personne (changement de filament ou pause)", "{} righe fermano la stampa e attendono una persona (cambio di filamento o pausa)", "{} 行が印刷を止めて人を待ちます（フィラメント交換または一時停止）", "有 {} 行会停止打印并等待人工操作（更换耗材或暂停）", "{} linhas param a impressão e esperam por uma pessoa (troca de filamento ou pausa)"],
            Msg::ReadMissingEndsolid => ["`endsolid` is missing: the file may be incomplete", "falta `endsolid`: el archivo puede estar incompleto", "`endsolid` fehlt: die Datei ist möglicherweise unvollständig", "`endsolid` est absent : le fichier est peut-être incomplet", "manca `endsolid`: il file potrebbe essere incompleto", "`endsolid` がありません。ファイルが不完全な可能性があります", "缺少 `endsolid`：文件可能不完整", "falta `endsolid`: o ficheiro pode estar incompleto"],
            Msg::ReadLeftOut => ["{} regions or items that are not to be printed were left out", "se han dejado fuera {} regiones o elementos que no se imprimen", "{} Bereiche oder Elemente, die nicht gedruckt werden, wurden weggelassen", "{} zones ou éléments non imprimables ont été laissés de côté", "{} regioni o elementi da non stampare sono stati esclusi", "印刷しない領域や項目を {} 件除外しました", "已忽略 {} 个不打印的区域或项目", "foram deixadas de fora {} regiões ou elementos que não se imprimem"],
            Msg::ReadPaintedPartly => ["{} triangles painted only in part keep the filament of their object", "{} triángulos pintados solo en parte conservan el filamento de su objeto", "{} nur teilweise bemalte Dreiecke behalten das Filament ihres Objekts", "{} triangles peints en partie seulement gardent le filament de leur objet", "{} triangoli colorati solo in parte mantengono il filamento del loro oggetto", "一部だけ塗られた {} 個の三角形は、オブジェクトのフィラメントのままです", "{} 个仅部分涂色的三角形保留其对象的耗材", "{} triângulos pintados só em parte mantêm o filamento do seu objeto"],
            Msg::ResinNotTested => ["NOT TESTED: version 3 of .ctb has not been checked against real files; do not trust these figures", "SIN COMPROBAR: la versión 3 de .ctb no se ha comprobado con archivos reales; no se fíe de estas cifras", "NICHT GEPRÜFT: Version 3 von .ctb wurde nicht mit echten Dateien geprüft; verlassen Sie sich nicht auf diese Werte", "NON VÉRIFIÉ : la version 3 de .ctb n'a pas été vérifiée avec de vrais fichiers ; ne vous fiez pas à ces valeurs", "NON VERIFICATO: la versione 3 di .ctb non è stata verificata con file reali; non si fidi di questi valori", "未検証：.ctb のバージョン 3 は実際のファイルで確認していません。これらの数値を信用しないでください", "未经验证：.ctb 版本 3 尚未用真实文件核对，请勿信赖这些数值", "NÃO COMPROVADO: a versão 3 de .ctb não foi comprovada com ficheiros reais; não confie nestes valores"],
            Msg::DeviceLivePushed => ["Live: the state is pushed over a WebSocket, not asked for again and again", "En vivo: el estado llega empujado por un WebSocket, sin preguntarlo una y otra vez", "Live: Der Zustand kommt per WebSocket vom Gerät, ohne ständiges Nachfragen", "En direct : l'état arrive poussé par un WebSocket, sans le redemander sans cesse", "In diretta: lo stato arriva spinto da un WebSocket, senza richiederlo di continuo", "ライブ：状態は WebSocket で送られてきます。何度も問い合わせることはしません", "实时：状态通过 WebSocket 推送，不再反复查询", "Em direto: o estado chega empurrado por um WebSocket, sem o pedir vezes sem conta"],
            Msg::DeviceLiveEvents => ["Live: the stream of events of the server, opened with a ticket (the token is not in the address)", "En vivo: el flujo de eventos del servidor, abierto con un ticket (el token no va en la dirección)", "Live: der Ereignisstrom des Servers, mit einem Ticket geöffnet (das Token steht nicht in der Adresse)", "En direct : le flux d'événements du serveur, ouvert avec un ticket (le jeton n'est pas dans l'adresse)", "In diretta: il flusso di eventi del server, aperto con un ticket (il token non è nell'indirizzo)", "ライブ：サーバーのイベントストリームをチケットで開いています（トークンはアドレスに含まれません）", "实时：服务器的事件流，使用票据打开（令牌不在地址中）", "Em direto: o fluxo de eventos do servidor, aberto com um bilhete (o token não vai no endereço)"],
            Msg::DeviceLiveEnded => ["The live stream has ended: the last state is shown", "El flujo en vivo ha terminado: se muestra el último estado", "Der Live-Strom ist zu Ende: der letzte Zustand wird gezeigt", "Le flux en direct est terminé : le dernier état est affiché", "Il flusso in diretta è terminato: viene mostrato l'ultimo stato", "ライブストリームが終了しました。最後の状態を表示しています", "实时流已结束：显示的是最后的状态", "O fluxo em direto terminou: mostra-se o último estado"],
            Msg::DeviceLivePolling => ["No live stream is open for this server: press Refresh to read it again", "No hay flujo en vivo abierto para este servidor: pulse Actualizar para leerlo de nuevo", "Für diesen Server ist kein Live-Strom offen: Aktualisieren drücken, um neu zu lesen", "Aucun flux en direct n'est ouvert pour ce serveur : appuyez sur Actualiser pour relire", "Nessun flusso in diretta è aperto per questo server: prema Aggiorna per rileggere", "このサーバーにはライブストリームがありません。「更新」を押すと読み直します", "此服务器没有打开实时流：点击“刷新”重新读取", "Não há fluxo em direto aberto para este servidor: carregue em Atualizar para ler de novo"],
            Msg::SeqCheckTitle => ["Check the print order", "Comprobar el orden de impresión", "Druckreihenfolge prüfen", "Vérifier l'ordre d'impression", "Verifica l'ordine di stampa", "印刷順序を確認", "检查打印顺序", "Verificar a ordem de impressão"],
            Msg::SeqCheckNeedParts => ["Put at least two parts on the bed to check the order they are printed in", "Ponga al menos dos piezas en la cama para comprobar el orden en que se imprimen", "Legen Sie mindestens zwei Teile auf das Bett, um die Reihenfolge zu prüfen", "Placez au moins deux pièces sur le plateau pour vérifier l'ordre d'impression", "Metta almeno due pezzi sul piano per verificare l'ordine di stampa", "印刷順序を確認するには、ベッドにパーツを2つ以上置いてください", "请在热床上放置至少两个零件，以检查打印顺序", "Ponha pelo menos duas peças na mesa para verificar a ordem de impressão"],
            Msg::ChangedOutside => ["{}: another program changed this file; save again to write over it", "{}: otro programa ha cambiado este archivo; guarde otra vez para escribir encima", "{}: ein anderes Programm hat diese Datei geändert; erneut speichern, um sie zu überschreiben", "{} : un autre programme a modifié ce fichier ; enregistrez de nouveau pour l'écraser", "{}: un altro programma ha modificato questo file; salva di nuovo per sovrascriverlo", "{}：別のプログラムがこのファイルを変更しました。上書きするにはもう一度保存してください", "{}：其他程序已修改此文件；再次保存即可覆盖", "{}: outro programa alterou este ficheiro; guarde novamente para escrever por cima"],
            Msg::KeyUnknown => ["Key not changed ({}): no menu entry has that name", "Tecla no cambiada ({}): ninguna entrada de menú tiene ese nombre", "Taste nicht geändert ({}): kein Menüeintrag hat diesen Namen", "Touche non modifiée ({}) : aucune entrée de menu ne porte ce nom", "Tasto non cambiato ({}): nessuna voce di menu ha quel nome", "キーは変更されていません（{}）：その名前のメニュー項目はありません", "按键未更改（{}）：没有该名称的菜单项", "Tecla não alterada ({}): nenhuma entrada de menu tem esse nome"],
            Msg::KeyUnreadable => ["Key not changed ({}): this is not a shortcut", "Tecla no cambiada ({}): esto no es un atajo", "Taste nicht geändert ({}): das ist kein Tastenkürzel", "Touche non modifiée ({}) : ce n'est pas un raccourci", "Tasto non cambiato ({}): non è una scorciatoia", "キーは変更されていません（{}）：ショートカットではありません", "按键未更改（{}）：这不是快捷键", "Tecla não alterada ({}): isto não é um atalho"],
            Msg::KeyAlone => ["Key not changed ({}): it needs Ctrl or Alt, or it must be a function key", "Tecla no cambiada ({}): necesita Ctrl o Alt, o ser una tecla de función", "Taste nicht geändert ({}): Strg oder Alt ist nötig, oder es muss eine Funktionstaste sein", "Touche non modifiée ({}) : il faut Ctrl ou Alt, ou une touche de fonction", "Tasto non cambiato ({}): serve Ctrl o Alt, oppure un tasto funzione", "キーは変更されていません（{}）：Ctrl または Alt が必要か、ファンクションキーにしてください", "按键未更改（{}）：需要 Ctrl 或 Alt，或者使用功能键", "Tecla não alterada ({}): precisa de Ctrl ou Alt, ou de ser uma tecla de função"],
            Msg::KeyReserved => ["Key not changed ({}): the window uses that key itself", "Tecla no cambiada ({}): la ventana usa esa tecla", "Taste nicht geändert ({}): das Fenster verwendet diese Taste selbst", "Touche non modifiée ({}) : la fenêtre utilise déjà cette touche", "Tasto non cambiato ({}): la finestra usa già quel tasto", "キーは変更されていません（{}）：そのキーはウィンドウが使用しています", "按键未更改（{}）：窗口自身使用该键", "Tecla não alterada ({}): a janela já usa essa tecla"],
            Msg::KeyTaken => ["Key not changed ({}): another entry already has that shortcut", "Tecla no cambiada ({}): otra entrada ya tiene ese atajo", "Taste nicht geändert ({}): ein anderer Eintrag hat dieses Kürzel bereits", "Touche non modifiée ({}) : une autre entrée a déjà ce raccourci", "Tasto non cambiato ({}): un'altra voce ha già quella scorciatoia", "キーは変更されていません（{}）：別の項目がそのショートカットを使っています", "按键未更改（{}）：另一个菜单项已使用该快捷键", "Tecla não alterada ({}): outra entrada já tem esse atalho"],
            Msg::KeyOwnLine => ["Key not changed ({}): this entry is changed with its key_ line", "Tecla no cambiada ({}): esta entrada se cambia con su línea key_", "Taste nicht geändert ({}): dieser Eintrag wird mit seiner key_-Zeile geändert", "Touche non modifiée ({}) : cette entrée se modifie avec sa ligne key_", "Tasto non cambiato ({}): questa voce si cambia con la sua riga key_", "キーは変更されていません（{}）：この項目は key_ の行で変更します", "按键未更改（{}）：此项要用其 key_ 行更改", "Tecla não alterada ({}): esta entrada muda-se com a sua linha key_"],
            Msg::ProjectUseTitle => ["The project brings its own process and G-code", "El proyecto trae su propio proceso y G-code", "Das Projekt bringt eigenen Prozess und G-Code mit", "Le projet apporte son propre procédé et G-code", "Il progetto ha un proprio processo e G-code", "プロジェクトには独自のプロセスと G コードがあります", "项目带有自己的工艺和 G 代码", "O projeto traz o seu próprio processo e G-code"],
            Msg::ProjectUseHint => ["This is what they change. A line with + comes from the project, a line with - is yours and goes.", "Esto es lo que cambian. Una línea con + viene del proyecto; una línea con - es suya y desaparece.", "Das ändert sich. Eine Zeile mit + kommt aus dem Projekt, eine mit - ist Ihre und entfällt.", "Voici ce que cela change. Une ligne avec + vient du projet, une ligne avec - est la vôtre et disparaît.", "Ecco cosa cambia. Una riga con + viene dal progetto, una con - è sua e viene tolta.", "変わる内容は次のとおりです。+ の行はプロジェクトのもの、- の行はあなたのもので外れます。", "以下是变化内容。带 + 的行来自项目，带 - 的行是您的，将被去掉。", "Isto é o que muda. Uma linha com + vem do projeto, uma linha com - é sua e sai."],
            Msg::ProjectUseProcess => ["Process profile of the project", "Perfil de proceso del proyecto", "Prozessprofil des Projekts", "Profil de procédé du projet", "Profilo di processo del progetto", "プロジェクトのプロセスプロファイル", "项目的工艺配置", "Perfil de processo do projeto"],
            Msg::ProjectUseYours => ["Yours", "El suyo", "Ihres", "Le vôtre", "Il suo", "あなたの値", "您的值", "O seu"],
            Msg::ProjectUseKeep => ["Keep mine", "Conservar lo mío", "Meines behalten", "Garder le mien", "Tieni il mio", "自分の設定を使う", "保留我的", "Manter o meu"],
            Msg::ProjectUseTaken => ["The process profile and the G-code of the project are used in the slice", "El perfil de proceso y el G-code del proyecto se usan en el laminado", "Prozessprofil und G-Code des Projekts werden beim Slicen verwendet", "Le profil de procédé et le G-code du projet sont utilisés à la découpe", "Il profilo di processo e il G-code del progetto sono usati nell'elaborazione", "プロジェクトのプロセスプロファイルと G コードをスライスに使います", "切片时使用项目的工艺配置和 G 代码", "O perfil de processo e o G-code do projeto são usados no fatiamento"],
            Msg::BrowseButton => ["Browse…", "Examinar…", "Durchsuchen…", "Parcourir…", "Sfoglia…", "参照…", "浏览…", "Procurar…"],
            Msg::BrowseTitle => ["Choose a file", "Elegir un archivo", "Datei wählen", "Choisir un fichier", "Scegli un file", "ファイルを選ぶ", "选择文件", "Escolher um ficheiro"],
            Msg::BrowseUp => ["Up", "Subir", "Nach oben", "Remonter", "Su", "上へ", "上一级", "Subir"],
            Msg::BrowseFolder => ["Folder", "Carpeta", "Ordner", "Dossier", "Cartella", "フォルダー", "文件夹", "Pasta"],
            Msg::BrowseName => ["File name", "Nombre del archivo", "Dateiname", "Nom du fichier", "Nome del file", "ファイル名", "文件名", "Nome do ficheiro"],
            Msg::BrowseAll => ["Show all files", "Mostrar todos los archivos", "Alle Dateien anzeigen", "Afficher tous les fichiers", "Mostra tutti i file", "すべてのファイルを表示", "显示所有文件", "Mostrar todos os ficheiros"],
            Msg::BrowseChoose => ["Choose", "Elegir", "Wählen", "Choisir", "Scegli", "選択", "选择", "Escolher"],
            Msg::BrowseEmpty => ["No files to show here.", "No hay archivos que mostrar aquí.", "Hier gibt es keine Dateien anzuzeigen.", "Aucun fichier à afficher ici.", "Nessun file da mostrare qui.", "ここに表示できるファイルはありません。", "此处没有可显示的文件。", "Não há ficheiros para mostrar aqui."],
            Msg::BrowseUnreadable => ["This folder cannot be read.", "No se puede leer esta carpeta.", "Dieser Ordner kann nicht gelesen werden.", "Ce dossier ne peut pas être lu.", "Impossibile leggere questa cartella.", "このフォルダーは読み取れません。", "无法读取此文件夹。", "Não é possível ler esta pasta."],
            Msg::BrowseCut => ["Only the first {} entries are shown.", "Solo se muestran las primeras {} entradas.", "Nur die ersten {} Einträge werden angezeigt.", "Seules les {} premières entrées sont affichées.", "Sono mostrate solo le prime {} voci.", "最初の {} 件のみ表示しています。", "仅显示前 {} 项。", "Só são mostradas as primeiras {} entradas."],
            Msg::CanvasCard => ["Draw the layers with the graphics card (wgpu), from the next start", "Dibujar las capas con la tarjeta gráfica (wgpu), desde el próximo arranque", "Schichten mit der Grafikkarte zeichnen (wgpu), ab dem nächsten Start", "Dessiner les couches avec la carte graphique (wgpu), dès le prochain démarrage", "Disegna gli strati con la scheda grafica (wgpu), dal prossimo avvio", "レイヤーをグラフィックカードで描く (wgpu)。次回の起動から", "用显卡绘制各层 (wgpu)，下次启动生效", "Desenhar as camadas com a placa gráfica (wgpu), a partir do próximo arranque"],
        }
    }

    /// The text in a language.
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
}

/// The name of a state of a printer in a language. The fifteen states are the ones every protocol is mapped onto (`p3dp_link::JobState`); the raw text a printer sends is never shown
/// as a state, because it is in the language of its firmware.
pub fn state_text(state: JobState, lang: Lang) -> &'static str {
    let texts: [&'static str; 8] = match state {
        JobState::Offline => [
            "Offline",
            "Sin conexión",
            "Offline",
            "Hors ligne",
            "Non in linea",
            "オフライン",
            "离线",
            "Sem ligação",
        ],
        JobState::Idle => [
            "Idle",
            "En reposo",
            "Bereit",
            "Au repos",
            "Inattiva",
            "待機中",
            "空闲",
            "Em repouso",
        ],
        JobState::Preparing => [
            "Preparing",
            "Preparando",
            "Wird vorbereitet",
            "Préparation",
            "In preparazione",
            "準備中",
            "准备中",
            "A preparar",
        ],
        JobState::Printing => [
            "Printing",
            "Imprimiendo",
            "Druckt",
            "Impression en cours",
            "In stampa",
            "印刷中",
            "打印中",
            "A imprimir",
        ],
        JobState::Pausing => [
            "Pausing",
            "Pausando",
            "Wird pausiert",
            "Mise en pause",
            "Messa in pausa",
            "一時停止しています",
            "正在暂停",
            "A pausar",
        ],
        JobState::Paused => [
            "Paused",
            "En pausa",
            "Pausiert",
            "En pause",
            "In pausa",
            "一時停止中",
            "已暂停",
            "Em pausa",
        ],
        JobState::Finishing => [
            "Finishing",
            "Terminando",
            "Wird abgeschlossen",
            "Finalisation",
            "Completamento",
            "終了処理中",
            "正在完成",
            "A concluir",
        ],
        JobState::Finished => [
            "Finished",
            "Terminado",
            "Fertig",
            "Terminé",
            "Completato",
            "完了",
            "已完成",
            "Concluída",
        ],
        JobState::Failed => [
            "Failed",
            "Fallido",
            "Fehlgeschlagen",
            "Échec",
            "Non riuscito",
            "失敗",
            "失败",
            "Falhou",
        ],
        JobState::Cancelling => [
            "Cancelling",
            "Cancelando",
            "Wird abgebrochen",
            "Annulation",
            "Annullamento",
            "キャンセルしています",
            "正在取消",
            "A cancelar",
        ],
        JobState::Cancelled => [
            "Cancelled",
            "Cancelado",
            "Abgebrochen",
            "Annulé",
            "Annullato",
            "キャンセル済み",
            "已取消",
            "Cancelado",
        ],
        JobState::Error => [
            "Error",
            "Error",
            "Fehler",
            "Erreur",
            "Errore",
            "エラー",
            "错误",
            "Erro",
        ],
        JobState::Emergency => [
            "Emergency stop",
            "Parada de emergencia",
            "Not-Halt",
            "Arrêt d'urgence",
            "Arresto di emergenza",
            "非常停止",
            "紧急停止",
            "Paragem de emergência",
        ],
        JobState::Updating => [
            "Updating",
            "Actualizando",
            "Wird aktualisiert",
            "Mise à jour",
            "Aggiornamento",
            "更新中",
            "正在更新",
            "A atualizar",
        ],
        JobState::Busy => [
            "Busy",
            "Ocupada",
            "Beschäftigt",
            "Occupée",
            "Occupata",
            "ビジー",
            "忙碌",
            "Ocupada",
        ],
    };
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
    texts[i]
}

/// Puts the values in place of the `{}` of a text, in order. A value with `{}` in it is not read again.
pub fn fill(text: &str, values: &[&str]) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut it = values.iter();
    let mut rest = text;
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        out.push_str(it.next().copied().unwrap_or(""));
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_has_all_eight_texts() {
        for m in Msg::ALL {
            for l in Lang::ALL {
                assert!(!m.tr(l).trim().is_empty(), "{m:?} in {}", l.code());
            }
        }
    }

    #[test]
    fn the_list_of_messages_is_complete_and_has_no_repeats() {
        let mut seen = Msg::ALL.to_vec();
        seen.sort_by_key(|m| format!("{m:?}"));
        seen.dedup();
        assert_eq!(seen.len(), Msg::ALL.len());
        assert_eq!(Msg::ALL.len(), 397);
    }

    #[test]
    fn every_language_has_the_same_places_for_values() {
        for m in Msg::ALL {
            let n = m.tr(Lang::En).matches("{}").count();
            for l in Lang::ALL {
                assert_eq!(m.tr(l).matches("{}").count(), n, "{m:?} in {}", l.code());
            }
        }
    }

    #[test]
    fn translations_are_really_different_from_english_where_they_should_be() {
        // a message left in English by mistake in the other languages would be the same text eight times
        for m in Msg::ALL {
            if matches!(
                m,
                Msg::Save
                    | Msg::Path
                    | Msg::Volume
                    | Msg::ViewZoom
                    | Msg::PanelFilament
                    | Msg::TechFdm
                    | Msg::FilamentMaterial
            ) {
                continue;
            }
            let en = m.tr(Lang::En);
            let same = Lang::ALL.iter().filter(|l| m.tr(**l) == en).count();
            assert!(same <= 2, "{m:?} is the same text in {same} languages");
        }
    }

    #[test]
    fn the_panels_and_the_controls_of_the_new_parts_have_their_eight_values_and_the_words_of_portugal(
    ) {
        let new = &Msg::ALL[37..73];
        assert_eq!(new.len(), 36);
        let mut values = 0;
        for m in new {
            for l in Lang::ALL {
                assert!(!m.tr(l).trim().is_empty(), "{m:?} in {}", l.code());
                values += 1;
            }
        }
        assert_eq!(values, 36 * 8);
        assert_eq!(Msg::SupportsEverywhere.tr(Lang::Pt), "Em todo o lado");
        assert_eq!(Msg::ViewSelectBox.tr(Lang::Pt), "Caixa de seleção");
        assert_eq!(Msg::PanelGcodeFile.tr(Lang::Pt), "Ficheiro G-code");
        assert!(Msg::ZHop.tr(Lang::Pt).contains("deslocações"));
        // the places for values: the layer range has three, the exposure and the size of a resin job two
        for l in Lang::ALL {
            assert_eq!(
                fill(Msg::ViewLayerRange.tr(l), &["1", "2", "3"])
                    .matches(|c: char| c.is_ascii_digit())
                    .count(),
                3
            );
            assert_eq!(
                fill(Msg::ResinExposure.tr(l), &["7", "8"])
                    .matches(['7', '8'])
                    .count(),
                2
            );
        }
    }

    #[test]
    fn the_texts_of_the_tabs_and_the_lists_have_their_eight_values_and_keep_the_order_of_their_places(
    ) {
        let new = &Msg::ALL[73..109];
        assert_eq!(new.len(), 36);
        let mut values = 0;
        for m in new {
            for l in Lang::ALL {
                assert!(!m.tr(l).trim().is_empty(), "{m:?} in {}", l.code());
                values += 1;
            }
        }
        assert_eq!(values, 36 * 8);
        // the question about a job holds the job first and the machine second in every language, so that the values go to their places
        for l in Lang::ALL {
            let q = fill(Msg::JobConfirmStart.tr(l), &["JOB", "MACHINE"]);
            let (j, m) = (q.find("JOB"), q.find("MACHINE"));
            assert!(j.is_some() && m.is_some() && j < m, "{}: {q}", l.code());
        }
        assert_eq!(Msg::EmergencyStop.tr(Lang::Pt), "PARAGEM DE EMERGÊNCIA");
        assert_eq!(Msg::SliceNow.tr(Lang::Pt), "Fatiar");
        assert_eq!(Msg::Refresh.tr(Lang::Pt), "Atualizar");
        assert!(Msg::NoServerSet.tr(Lang::Pt).contains("definido"));
        // the emergency stop is shouted in the languages that write capitals
        for l in [Lang::En, Lang::Es, Lang::De, Lang::Fr, Lang::It, Lang::Pt] {
            let s = Msg::EmergencyStop.tr(l);
            assert_eq!(s, s.to_uppercase(), "{}", l.code());
        }
    }

    #[test]
    fn the_words_of_the_report_the_thumbnails_and_the_edits_keep_the_order_of_their_places() {
        let new = &Msg::ALL[109..121];
        assert_eq!(new.len(), 12);
        for m in new {
            for l in Lang::ALL {
                assert!(!m.tr(l).trim().is_empty(), "{m:?} in {}", l.code());
            }
        }
        // the places are filled in order: the values of the material keep their order in every language
        for l in Lang::ALL {
            let s = fill(Msg::ReportMaterial.tr(l), &["M1", "V2", "G3"]);
            let at = |x: &str| s.find(x).unwrap_or_else(|| panic!("{}: {s}", l.code()));
            assert!(
                at("M1") < at("V2") && at("V2") < at("G3"),
                "{}: {s}",
                l.code()
            );
            let t = fill(Msg::ThumbnailLine.tr(l), &["N1", "W2", "H3", "F4", "B5"]);
            let order: Vec<usize> = ["N1", "W2", "H3", "F4", "B5"]
                .iter()
                .map(|x| t.find(x).unwrap())
                .collect();
            assert!(order.windows(2).all(|w| w[0] < w[1]), "{}: {t}", l.code());
            let r = fill(Msg::NoticeLimitRaised.tr(l), &["KEY", "FROM", "TO"]);
            assert!(
                r.contains("KEY") && r.find("FROM") < r.find("TO"),
                "{}: {r}",
                l.code()
            );
        }
        // portuguese of Portugal, and the plain word for an empty list
        assert!(Msg::ReportTime.tr(Lang::Pt).contains("planeador"));
        assert!(Msg::ReportTravel.tr(Lang::Pt).contains("Deslocações"));
        assert!(Msg::NoticeAboveMaker.tr(Lang::Pt).contains("proprietário"));
        assert_eq!(Msg::ReportNone.tr(Lang::En), "none");
        // every notice about a profile names the key it is about, so a person can find the line
        assert!(Msg::NoticeVerificationCleared
            .tr(Lang::De)
            .contains("verified"));
    }

    #[test]
    fn the_texts_of_the_studio_window_have_their_places_in_every_language_and_the_words_of_portugal(
    ) {
        let new = &Msg::ALL[123..205];
        assert_eq!(new.len(), 82);
        let places = |m: Msg| match m {
            Msg::WarnOutOfBed
            | Msg::WarnOverlap
            | Msg::WarnLeftOut
            | Msg::SliceFinished
            | Msg::PartsCount => 1,
            Msg::DeviceReadAgo | Msg::DeviceTimeLeft | Msg::DevicePower => 1,
            Msg::QueueRules => 2,
            Msg::BedSize => 3,
            _ => 0,
        };
        for m in new {
            for l in Lang::ALL {
                assert_eq!(
                    m.tr(l).matches("{}").count(),
                    places(*m),
                    "{m:?} in {}",
                    l.code()
                );
            }
        }
        for l in Lang::ALL {
            let s = fill(Msg::BedSize.tr(l), &["B1", "B2", "B3"]);
            let order: Vec<usize> = ["B1", "B2", "B3"]
                .iter()
                .map(|x| s.find(x).unwrap())
                .collect();
            assert!(order.windows(2).all(|w| w[0] < w[1]), "{}: {s}", l.code());
        }
        // the Portuguese of Portugal, not the Brazilian one
        for m in new {
            let t = m.tr(Lang::Pt);
            for brazilian in ["você", "arquivo", "tela", "mouse", "usuário", "baixar"] {
                assert!(!t.to_lowercase().contains(brazilian), "{m:?}: {t}");
            }
        }
        assert_eq!(Msg::ViewRight.tr(Lang::Pt), "Direita");
        assert!(Msg::HintPreview.tr(Lang::Pt).contains("estão em baixo"));
        assert!(Msg::Slicing.tr(Lang::Pt).starts_with("A "));
        // the three hints and the banner say that nothing reaches a real printer
        for l in Lang::ALL {
            assert!(Msg::SimBanner.tr(l).len() > 40);
        }
    }

    #[test]
    fn the_progress_and_travel_words_keep_the_order_of_their_places_and_the_words_of_portugal() {
        let new = &Msg::ALL[121..123];
        assert_eq!(new.len(), 2);
        for l in Lang::ALL {
            let s = fill(Msg::ProgressAtLayer.tr(l), &["T1", "R2", "P3"]);
            let order: Vec<usize> = ["T1", "R2", "P3"]
                .iter()
                .map(|x| s.find(x).unwrap())
                .collect();
            assert!(order.windows(2).all(|w| w[0] < w[1]), "{}: {s}", l.code());
            assert!(!Msg::ViewTravel.tr(l).trim().is_empty());
        }
        assert!(Msg::ProgressAtLayer.tr(Lang::Pt).contains("camada"));
        assert_eq!(Msg::ViewTravel.tr(Lang::Pt), "Deslocações");
    }

    #[test]
    fn portuguese_is_the_one_of_portugal() {
        assert_eq!(Msg::Path.tr(Lang::Pt), "Ficheiro");
        assert!(Msg::VerifiedNo.tr(Lang::Pt).contains("testado"));
        assert!(!Msg::Path.tr(Lang::Pt).contains("Arquivo"));
        assert!(Msg::TabPreview.tr(Lang::Pt).contains("Pré-visualização"));
    }

    #[test]
    fn codes() {
        assert_eq!(Lang::from_code("pt-PT"), Some(Lang::Pt));
        assert_eq!(Lang::from_code("zh_CN.UTF-8"), Some(Lang::Zh));
        assert_eq!(Lang::from_code("ES"), Some(Lang::Es));
        assert_eq!(Lang::from_code("xx"), None);
        assert_eq!(Lang::from_code(""), None);
        assert_eq!(Lang::detect(Some("de"), Some("fr_FR")), Lang::De);
        assert_eq!(Lang::detect(None, Some("fr_FR.UTF-8")), Lang::Fr);
        assert_eq!(Lang::detect(Some("nonsense"), None), Lang::En);
        for l in Lang::ALL {
            assert_eq!(Lang::from_code(l.code()), Some(l));
            assert!(!l.native_name().is_empty());
        }
    }

    #[test]
    fn fill_replaces_in_order() {
        assert_eq!(fill("a {} b {}", &["1", "2"]), "a 1 b 2");
        assert_eq!(fill("a {} b {}", &["{}"]), "a {} b ");
        assert_eq!(fill("none", &["x"]), "none");
        assert_eq!(fill("{}", &[]), "");
    }
    #[test]
    fn every_state_of_a_printer_has_its_name_in_the_eight_languages() {
        let mut values = 0;
        for st in JobState::ALL {
            for l in Lang::ALL {
                assert!(
                    !state_text(st, l).trim().is_empty(),
                    "{st:?} in {}",
                    l.code()
                );
                values += 1;
            }
        }
        assert_eq!(values, 15 * 8);
        // two states never share a name in a language
        for l in Lang::ALL {
            let mut names: Vec<&str> = JobState::ALL.iter().map(|s| state_text(*s, l)).collect();
            names.sort_unstable();
            let before = names.len();
            names.dedup();
            assert_eq!(
                names.len(),
                before,
                "two states have the same name in {}",
                l.code()
            );
        }
        // a name left in English by mistake would be the same text in many languages
        for st in JobState::ALL {
            let en = state_text(st, Lang::En);
            let same = Lang::ALL
                .iter()
                .filter(|l| state_text(st, **l) == en)
                .count();
            assert!(same <= 4, "{st:?} is the same text in {same} languages");
        }
        assert_eq!(state_text(JobState::Printing, Lang::Pt), "A imprimir");
        assert_eq!(
            state_text(JobState::Emergency, Lang::Pt),
            "Paragem de emergência"
        );
        assert!(!state_text(JobState::Offline, Lang::Pt).contains("Desconectado"));
    }

    #[test]
    fn the_texts_of_the_panels_the_menus_and_the_check_before_printing_have_their_places_and_the_words_of_portugal(
    ) {
        let new = &Msg::ALL[205..229];
        assert_eq!(new.len(), 24);
        let places = |m: Msg| match m {
            Msg::Exported => 1,
            Msg::FilamentsShown | Msg::PfDry | Msg::PfFlow => 2,
            Msg::PfNozzleTemp | Msg::PfBedTemp => 3,
            _ => 0,
        };
        for m in new {
            for l in Lang::ALL {
                assert_eq!(
                    m.tr(l).matches("{}").count(),
                    places(*m),
                    "{m:?} in {}",
                    l.code()
                );
            }
        }
        // the words of Portugal, and the formal register in the languages that have one
        assert!(Msg::PanelStatus.tr(Lang::Pt).contains("máquina"));
        assert!(Msg::NothingToExport.tr(Lang::Pt).starts_with("Fatie"));
        assert!(Msg::UpdatesViaUpdater.tr(Lang::Pt).contains("atualizador"));
        assert!(
            Msg::OpenTypePath.tr(Lang::Pt).contains("ficheiro")
                || Msg::OpenTypePath.tr(Lang::Pt).contains("caminho")
        );
        assert!(Msg::ExportPathHint.tr(Lang::Pt).contains("ficheiro"));
        assert!(Msg::SaveTypePath.tr(Lang::De).contains("Sie"));
        assert!(Msg::PfNoFilament.tr(Lang::Fr).starts_with("Choisissez"));
        assert!(Msg::PfDry.tr(Lang::Es).starts_with("Seque"));
        let both = |m: Msg, l: Lang| fill(m.tr(l), &["a", "b"]);
        assert!(
            both(Msg::FilamentsShown, Lang::En).contains('a')
                && both(Msg::FilamentsShown, Lang::En).contains('b')
        );
    }

    #[test]
    fn the_texts_of_the_live_device_and_of_the_check_of_the_order_have_their_places() {
        let new = &Msg::ALL[347..353];
        assert_eq!(new.len(), 6);
        for m in new {
            let en = m.tr(Lang::En);
            for l in Lang::ALL {
                let t = m.tr(l);
                assert_eq!(t.matches("{}").count(), 0, "{m:?} in {}", l.code());
                assert!(!t.trim().is_empty(), "{m:?} in {}", l.code());
                if l != Lang::En {
                    assert_ne!(t, en, "{m:?} is left in English in {}", l.code());
                }
            }
        }
        assert!(Msg::SeqCheckNeedParts.tr(Lang::Pt).contains("mesa"));
        assert!(Msg::DeviceLivePolling.tr(Lang::Pt).contains("Atualizar"));
        assert!(Msg::DeviceLiveEvents.tr(Lang::It).contains("ticket"));
    }
}
