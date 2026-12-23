// =============================================================================
// EH3D-PHOENIX-3DP - src/calibration_guide.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The words of a guided calibration, in the eight languages: what to look at in each test piece, and what a chosen step is written as.

use crate::i18n::Lang;
use p3dp_gcode::calibration::Kind;

/// A sentence of a guided calibration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    Head,
    Look(Kind),
    Picked,
    NoSetting,
}

const fn row(say: Say) -> [&'static str; 8] {
    match say {
        Say::Head => [
            "What to look at:",
            "Qué mirar:",
            "Worauf achten:",
            "Ce qu'il faut regarder :",
            "Cosa guardare:",
            "見るポイント:",
            "观察要点：",
            "O que observar:",
        ],
        Say::Look(Kind::TemperatureTower) => [
            "pick the step with the best surface, no strings, and layers that do not break apart by hand",
            "elige el paso con mejor superficie, sin hilos y cuyas capas no se separen con la mano",
            "wählen Sie die Stufe mit der besten Oberfläche, ohne Fäden, deren Schichten sich nicht von Hand trennen lassen",
            "choisissez l'étape à la plus belle surface, sans fils, dont les couches ne se séparent pas à la main",
            "scegli il passo con la superficie migliore, senza filamenti, con strati che non si staccano a mano",
            "表面がきれいで糸引きがなく、手で層がはがれない段を選んでください",
            "选择表面最好、没有拉丝、用手掰不开层的那一段",
            "escolha o passo com a melhor superfície, sem fios e cujas camadas não se separam à mão",
        ],
        Say::Look(Kind::PressureAdvance) => [
            "pick the step whose corners are sharp, neither swollen nor gapped",
            "elige el paso con las esquinas nítidas, ni hinchadas ni con huecos",
            "wählen Sie die Stufe mit scharfen Ecken, weder aufgequollen noch mit Lücken",
            "choisissez l'étape aux angles nets, ni gonflés ni troués",
            "scegli il passo con gli angoli netti, né gonfi né con vuoti",
            "角がふくらまず隙間もなく、くっきりしている段を選んでください",
            "选择拐角清晰、既不鼓包也没有缺口的那一段",
            "escolha o passo com os cantos nítidos, sem inchaço nem falhas",
        ],
        Say::Look(Kind::Retraction) => [
            "pick the shortest step with no strings or blobs between the two posts",
            "elige el paso más corto sin hilos ni gotas entre los dos postes",
            "wählen Sie die kürzeste Stufe ohne Fäden oder Kleckse zwischen den beiden Säulen",
            "choisissez l'étape la plus courte sans fils ni gouttes entre les deux colonnes",
            "scegli il passo più corto senza filamenti né gocce tra le due colonne",
            "2本の柱の間に糸引きやダマが出ない、いちばん短い段を選んでください",
            "选择两根立柱之间没有拉丝和凸点的最短那一段",
            "escolha o passo mais curto sem fios nem pingos entre os dois postes",
        ],
        Say::Look(Kind::MaxFlow) => [
            "pick the last step whose walls are still full and matte; after it they thin out or the extruder clicks",
            "elige el último paso cuyas paredes siguen llenas y uniformes; después adelgazan o el extrusor salta",
            "wählen Sie die letzte Stufe mit noch vollen, gleichmäßigen Wänden; danach werden sie dünn oder der Extruder klackt",
            "choisissez la dernière étape aux parois encore pleines et régulières ; ensuite elles s'affinent ou l'extrudeur claque",
            "scegli l'ultimo passo con pareti ancora piene e uniformi; dopo si assottigliano o l'estrusore scatta",
            "壁がまだ詰まって均一な最後の段を選んでください。それ以降は細くなるか押出機が鳴ります",
            "选择壁面仍然饱满均匀的最后一段；之后会变薄或挤出机发出咔哒声",
            "escolha o último passo com paredes ainda cheias e uniformes; depois ficam finas ou o extrusor estala",
        ],
        Say::Look(Kind::Flow) => [
            "pick the box whose walls measure closest to the line width and whose top is smooth with no ridges",
            "elige la caja cuyas paredes miden más cerca del ancho de línea y con la cara superior lisa, sin crestas",
            "wählen Sie den Kasten, dessen Wände der Linienbreite am nächsten kommen und dessen Oberseite glatt ohne Grate ist",
            "choisissez la boîte dont les parois mesurent au plus près la largeur de ligne et dont le dessus est lisse, sans crêtes",
            "scegli la scatola con pareti più vicine alla larghezza di linea e la parte superiore liscia, senza creste",
            "壁の厚みが線幅にいちばん近く、上面に盛り上がりがなく滑らかな箱を選んでください",
            "选择壁厚最接近线宽、顶面平滑无凸棱的那个方盒",
            "escolha a caixa cujas paredes medem mais perto da largura de linha e com o topo liso, sem cristas",
        ],
        Say::Look(Kind::FirstLayer) => [
            "every square should be a continuous sheet: gaps mean the nozzle is too high, ridges or a torn sheet mean too low",
            "cada cuadrado debe ser una lámina continua: huecos = boquilla demasiado alta; crestas o lámina rota = demasiado baja",
            "jedes Quadrat soll eine durchgehende Fläche sein: Lücken heißen Düse zu hoch, Grate oder Risse heißen zu tief",
            "chaque carré doit former une nappe continue : des vides signifient buse trop haute, des crêtes ou des déchirures trop basse",
            "ogni quadrato deve essere una lastra continua: vuoti = ugello troppo alto; creste o strappi = troppo basso",
            "どの四角も切れ目のない面になるはずです。隙間があればノズルが高すぎ、盛り上がりや破れがあれば低すぎます",
            "每个方块都应是连续的薄片：有缝隙说明喷嘴太高，有凸棱或撕裂说明太低",
            "cada quadrado deve ser uma folha contínua: falhas significam bico demasiado alto; cristas ou rasgos, demasiado baixo",
        ],
        Say::Look(Kind::Acceleration) => [
            "pick the highest step before the walls show ripples after the corners",
            "elige el paso más alto antes de que las paredes muestren ondas tras las esquinas",
            "wählen Sie die höchste Stufe, bevor die Wände hinter den Ecken Wellen zeigen",
            "choisissez l'étape la plus haute avant que les parois n'ondulent après les angles",
            "scegli il passo più alto prima che le pareti mostrino onde dopo gli angoli",
            "角の後の壁に波模様が出る手前の、いちばん高い段を選んでください",
            "选择拐角后壁面出现波纹之前的最高一段",
            "escolha o passo mais alto antes de as paredes mostrarem ondas depois dos cantos",
        ],
        Say::Look(Kind::Fan) => [
            "pick the step with the cleanest walls that still sticks firmly to the layer below",
            "elige el paso con las paredes más limpias que siga bien pegado a la capa inferior",
            "wählen Sie die Stufe mit den saubersten Wänden, die noch fest an der Schicht darunter haftet",
            "choisissez l'étape aux parois les plus nettes qui adhère encore bien à la couche du dessous",
            "scegli il passo con le pareti più pulite che resta ben aderente allo strato inferiore",
            "壁がきれいで、下の層にしっかり接着している段を選んでください",
            "选择壁面最干净且与下层仍牢固粘合的那一段",
            "escolha o passo com as paredes mais limpas que continua bem colado à camada de baixo",
        ],
        Say::Picked => [
            "your choice, step {}:",
            "tu elección, paso {}:",
            "Ihre Wahl, Stufe {}:",
            "votre choix, étape {} :",
            "la tua scelta, passo {}:",
            "選んだ段 {}:",
            "你选择的第 {} 段：",
            "a sua escolha, passo {}:",
        ],
        Say::NoSetting => [
            "the level of the bed gives no setting: level it and print the squares again",
            "la nivelación de la cama no da ningún ajuste: nivela y vuelve a imprimir los cuadrados",
            "die Bettnivellierung ergibt keine Einstellung: nivellieren und die Quadrate erneut drucken",
            "le niveau du plateau ne donne aucun réglage : réglez-le et réimprimez les carrés",
            "il livellamento del piano non dà alcuna impostazione: livellalo e ristampa i quadrati",
            "ベッドの水平調整は設定値になりません。調整してからもう一度四角を印刷してください",
            "调平热床不产生设置项：调平后重新打印方块",
            "o nivelamento da mesa não dá nenhuma definição: nivele e imprima os quadrados outra vez",
        ],
    }
}

impl Say {
    /// The sentence in a language.
    pub fn tr(self, lang: Lang) -> &'static str {
        let at = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
        row(self)[at]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sentence_is_in_every_language_and_not_left_in_english() {
        let mut all = vec![Say::Head, Say::Picked, Say::NoSetting];
        all.extend(Kind::ALL.map(Say::Look));
        for say in all {
            let english = say.tr(Lang::En);
            for lang in Lang::ALL {
                let text = say.tr(lang);
                assert!(!text.trim().is_empty(), "{say:?} {lang:?}");
                assert!(lang == Lang::En || text != english, "{say:?} {lang:?}");
                assert_eq!(
                    text.matches("{}").count(),
                    english.matches("{}").count(),
                    "{say:?} {lang:?}"
                );
            }
        }
    }
}
