// =============================================================================
// EH3D-PHOENIX-3DP - src/wss_words.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The words of the secure link to a Moonraker or OctoPrint printer, in the eight languages (the Portuguese of Portugal). The translations have not been reviewed by a native speaker.

use crate::i18n::Lang;

macro_rules! words {
    ($($name:ident => [$en:expr, $es:expr, $de:expr, $fr:expr, $it:expr, $ja:expr, $zh:expr, $pt:expr $(,)?],)*) => {
        /// The words of the secure link.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum W {
            $($name,)*
        }

        impl W {
            /// Every word.
            pub const ALL: &'static [W] = &[$(W::$name,)*];

            // en, es, de, fr, it, ja, zh, pt
            fn texts(self) -> [&'static str; 8] {
                match self {
                    $(W::$name => [$en, $es, $de, $fr, $it, $ja, $zh, $pt],)*
                }
            }
        }
    };
}

words! {
    Title => ["Secure link (wss)", "Enlace seguro (wss)", "Sichere Verbindung (wss)", "Liaison sécurisée (wss)", "Collegamento sicuro (wss)", "安全な接続（wss）", "安全连接（wss）", "Ligação segura (wss)"],
    Notice => [
        "Moonraker or OctoPrint over wss, only to a certificate you have confirmed. Tried only against a server made for tests, never against a real printer.",
        "Moonraker u OctoPrint por wss, solo hacia un certificado que usted haya confirmado. Probado solo contra un servidor de pruebas, nunca contra una impresora real.",
        "Moonraker oder OctoPrint über wss, nur zu einem von Ihnen bestätigten Zertifikat. Nur mit einem Testserver erprobt, nie mit einem echten Drucker.",
        "Moonraker ou OctoPrint en wss, uniquement vers un certificat que vous avez confirmé. Essayé seulement avec un serveur de test, jamais avec une vraie imprimante.",
        "Moonraker o OctoPrint in wss, solo verso un certificato che ha confermato. Provato solo con un server di prova, mai con una stampante vera.",
        "Moonraker または OctoPrint への wss 接続。確認済みの証明書にのみ接続します。テスト用サーバーでのみ試験し、実機では試していません。",
        "通过 wss 连接 Moonraker 或 OctoPrint，仅连接您确认过的证书。仅在测试服务器上测试过，从未连接过真实打印机。",
        "Moonraker ou OctoPrint por wss, apenas para um certificado que tenha confirmado. Experimentado só com um servidor de testes, nunca com uma impressora real.",
    ],
    Off => [
        "The secure link is switched off (wss_link = on in the settings file switches it on).",
        "El enlace seguro está apagado (wss_link = on en el archivo de ajustes lo enciende).",
        "Die sichere Verbindung ist ausgeschaltet (wss_link = on in der Einstellungsdatei schaltet sie ein).",
        "La liaison sécurisée est désactivée (wss_link = on dans le fichier de réglages l'active).",
        "Il collegamento sicuro è spento (wss_link = on nel file delle impostazioni lo accende).",
        "安全な接続はオフです（設定ファイルの wss_link = on でオンになります）。",
        "安全连接已关闭（在设置文件中写 wss_link = on 可开启）。",
        "A ligação segura está desligada (wss_link = on no ficheiro de definições liga-a).",
    ],
    NoHost => [
        "Write the address of the printer (wss_host).",
        "Escriba la dirección de la impresora (wss_host).",
        "Geben Sie die Adresse des Druckers ein (wss_host).",
        "Saisissez l'adresse de l'imprimante (wss_host).",
        "Scriva l'indirizzo della stampante (wss_host).",
        "プリンターのアドレスを入力してください（wss_host）。",
        "请填写打印机地址（wss_host）。",
        "Escreva o endereço da impressora (wss_host).",
    ],
    Follow => ["Keep following", "Seguir en continuo", "Fortlaufend verfolgen", "Suivre en continu", "Segui di continuo", "追跡を続ける", "持续跟踪", "Acompanhar em contínuo"],
    StopFollowing => ["Stop following", "Dejar de seguir", "Verfolgen beenden", "Arrêter le suivi", "Interrompi il seguito", "追跡をやめる", "停止跟踪", "Parar de acompanhar"],
    Following => [
        "Following the printer (read only).",
        "Siguiendo la impresora (solo lectura).",
        "Der Drucker wird verfolgt (nur Lesen).",
        "Suivi de l'imprimante (lecture seule).",
        "Si sta seguendo la stampante (sola lettura).",
        "プリンターを追跡中（読み取り専用）。",
        "正在跟踪打印机（只读）。",
        "A acompanhar a impressora (só leitura).",
    ],
    Ended => [
        "The printer closed the connection, so it is not followed any more.",
        "La impresora cerró la conexión, así que ya no se sigue.",
        "Der Drucker hat die Verbindung geschlossen und wird nicht mehr verfolgt.",
        "L'imprimante a fermé la connexion : elle n'est plus suivie.",
        "La stampante ha chiuso la connessione, quindi non viene più seguita.",
        "プリンターが接続を閉じたため、追跡を終了しました。",
        "打印机关闭了连接，因此不再跟踪。",
        "A impressora fechou a ligação, por isso deixou de ser acompanhada.",
    ],
    NoFingerprint => [
        "No certificate is remembered for this printer, so nothing is connected: look at its fingerprint first and confirm it.",
        "No hay ningún certificado recordado para esta impresora, así que no se conecta nada: mire primero su huella y confírmela.",
        "Für diesen Drucker ist kein Zertifikat gespeichert, daher wird nichts verbunden: Sehen Sie sich zuerst seinen Fingerabdruck an und bestätigen Sie ihn.",
        "Aucun certificat n'est mémorisé pour cette imprimante, donc rien n'est connecté : regardez d'abord son empreinte et confirmez-la.",
        "Nessun certificato è memorizzato per questa stampante, quindi non si collega nulla: guardi prima la sua impronta e la confermi.",
        "このプリンターの証明書は記憶されていないため、接続しません。まずフィンガープリントを表示して確認してください。",
        "尚未记住此打印机的证书，因此不会建立任何连接：请先查看其指纹并确认。",
        "Não há nenhum certificado guardado para esta impressora, por isso nada é ligado: veja primeiro a sua impressão digital e confirme-a.",
    ],
    Unreachable => [
        "Nothing answered with TLS at that address.",
        "Nada respondió con TLS en esa dirección.",
        "Unter dieser Adresse hat nichts mit TLS geantwortet.",
        "Rien n'a répondu en TLS à cette adresse.",
        "A quell'indirizzo non ha risposto nulla con TLS.",
        "そのアドレスからは TLS の応答がありませんでした。",
        "该地址没有任何 TLS 响应。",
        "Nada respondeu com TLS nesse endereço.",
    ],
    Shown => [
        "The certificate at {} has this SHA-256 fingerprint:\n{}\nNothing was sent to it and nothing was remembered. Compare it with the one the printer itself shows, by another way.",
        "El certificado de {} tiene esta huella SHA-256:\n{}\nNo se le ha enviado nada y no se ha recordado nada. Compárela con la que muestra la propia impresora, por otra vía.",
        "Das Zertifikat unter {} hat diesen SHA-256-Fingerabdruck:\n{}\nEs wurde nichts dorthin gesendet und nichts gespeichert. Vergleichen Sie ihn auf anderem Weg mit dem, den der Drucker selbst anzeigt.",
        "Le certificat de {} a cette empreinte SHA-256 :\n{}\nRien ne lui a été envoyé et rien n'a été mémorisé. Comparez-la, par un autre moyen, avec celle que montre l'imprimante elle-même.",
        "Il certificato di {} ha questa impronta SHA-256:\n{}\nNon gli è stato inviato nulla e nulla è stato memorizzato. La confronti, per un'altra via, con quella mostrata dalla stampante stessa.",
        "{} の証明書の SHA-256 フィンガープリント:\n{}\n何も送信せず、何も記憶していません。別の方法で、プリンター自体が示すものと比べてください。",
        "{} 处证书的 SHA-256 指纹：\n{}\n未向其发送任何内容，也未记住任何内容。请通过其他途径与打印机自身显示的指纹核对。",
        "O certificado de {} tem esta impressão digital SHA-256:\n{}\nNada lhe foi enviado e nada foi guardado. Compare-a, por outra via, com a que a própria impressora mostra.",
    ],
    SameAsPinned => [
        "It is the certificate that is remembered.",
        "Es el certificado que está recordado.",
        "Es ist das gespeicherte Zertifikat.",
        "C'est le certificat mémorisé.",
        "È il certificato memorizzato.",
        "記憶されている証明書と同じです。",
        "这就是已记住的证书。",
        "É o certificado guardado.",
    ],
    NotPinned => [
        "It is NOT the certificate that is remembered: do not trust it unless you know the printer changed it.",
        "NO es el certificado que está recordado: no se fíe salvo que sepa que la impresora lo ha cambiado.",
        "Es ist NICHT das gespeicherte Zertifikat: Trauen Sie ihm nicht, außer Sie wissen, dass der Drucker es geändert hat.",
        "Ce n'est PAS le certificat mémorisé : ne vous y fiez pas, sauf si vous savez que l'imprimante l'a changé.",
        "NON è il certificato memorizzato: non si fidi, a meno che sappia che la stampante lo ha cambiato.",
        "記憶されている証明書とは異なります。プリンター側で変更したと分かっていない限り信用しないでください。",
        "这不是已记住的证书：除非您确知打印机更换过证书，否则不要信任它。",
        "NÃO é o certificado guardado: não confie nele, a menos que saiba que a impressora o mudou.",
    ],
    HowToRemember => [
        "To remember it, once you have compared it: phoenix-3dp wss remember {} --config FILE",
        "Para recordarla, después de compararla: phoenix-3dp wss remember {} --config FILE",
        "Zum Speichern, nachdem Sie ihn verglichen haben: phoenix-3dp wss remember {} --config FILE",
        "Pour la mémoriser, après l'avoir comparée : phoenix-3dp wss remember {} --config FILE",
        "Per memorizzarla, dopo averla confrontata: phoenix-3dp wss remember {} --config FILE",
        "比較したうえで記憶するには: phoenix-3dp wss remember {} --config FILE",
        "核对无误后记住它：phoenix-3dp wss remember {} --config FILE",
        "Para a guardar, depois de a comparar: phoenix-3dp wss remember {} --config FILE",
    ],
    Remembered => [
        "Remembered in the settings file: {}",
        "Recordado en el archivo de ajustes: {}",
        "In der Einstellungsdatei gespeichert: {}",
        "Mémorisé dans le fichier de réglages : {}",
        "Memorizzato nel file delle impostazioni: {}",
        "設定ファイルに記憶しました: {}",
        "已记入设置文件：{}",
        "Guardado no ficheiro de definições: {}",
    ],
    Mismatch => [
        "The certificate shown now is {}, not the one you gave: nothing was remembered.",
        "El certificado que se muestra ahora es {}, no el que usted ha dado: no se ha recordado nada.",
        "Das jetzt gezeigte Zertifikat ist {}, nicht das von Ihnen angegebene: Es wurde nichts gespeichert.",
        "Le certificat présenté maintenant est {}, pas celui que vous avez donné : rien n'a été mémorisé.",
        "Il certificato mostrato ora è {}, non quello da lei indicato: non è stato memorizzato nulla.",
        "現在示されている証明書は {} で、指定されたものと異なります。何も記憶していません。",
        "当前出示的证书是 {}，与您给出的不一致：未记住任何内容。",
        "O certificado mostrado agora é {}, não o que indicou: nada foi guardado.",
    ],
    AlreadyPinned => [
        "Another certificate is remembered already: forget it first, and only then remember the new one.",
        "Ya hay otro certificado recordado: olvídelo primero y solo entonces recuerde el nuevo.",
        "Es ist bereits ein anderes Zertifikat gespeichert: Vergessen Sie es zuerst und speichern Sie erst dann das neue.",
        "Un autre certificat est déjà mémorisé : oubliez-le d'abord, puis seulement mémorisez le nouveau.",
        "È già memorizzato un altro certificato: lo dimentichi prima e solo dopo memorizzi quello nuovo.",
        "別の証明書がすでに記憶されています。先にそれを消去してから、新しいものを記憶してください。",
        "已记住另一个证书：请先忘记它，然后再记住新的证书。",
        "Já há outro certificado guardado: esqueça-o primeiro e só depois guarde o novo.",
    ],
    Moved => [
        "The address changed since the certificate was shown: look at it again.",
        "La dirección ha cambiado desde que se mostró el certificado: mírelo otra vez.",
        "Die Adresse hat sich seit dem Anzeigen des Zertifikats geändert: Sehen Sie es sich erneut an.",
        "L'adresse a changé depuis l'affichage du certificat : regardez-le à nouveau.",
        "L'indirizzo è cambiato da quando il certificato è stato mostrato: lo guardi di nuovo.",
        "証明書を表示した後にアドレスが変わりました。もう一度表示してください。",
        "出示证书之后地址已更改：请重新查看。",
        "O endereço mudou desde que o certificado foi mostrado: veja-o outra vez.",
    ],
    BadFingerprint => [
        "That is not a fingerprint (64 hexadecimal digits): {}",
        "Eso no es una huella (64 cifras hexadecimales): {}",
        "Das ist kein Fingerabdruck (64 Hexadezimalziffern): {}",
        "Ceci n'est pas une empreinte (64 chiffres hexadécimaux) : {}",
        "Questa non è un'impronta (64 cifre esadecimali): {}",
        "フィンガープリント（16 進数 64 桁）ではありません: {}",
        "这不是指纹（64 位十六进制数字）：{}",
        "Isso não é uma impressão digital (64 algarismos hexadecimais): {}",
    ],
    Forgotten => [
        "The remembered certificate was taken out of the settings file.",
        "El certificado recordado se ha quitado del archivo de ajustes.",
        "Das gespeicherte Zertifikat wurde aus der Einstellungsdatei entfernt.",
        "Le certificat mémorisé a été retiré du fichier de réglages.",
        "Il certificato memorizzato è stato tolto dal file delle impostazioni.",
        "記憶していた証明書を設定ファイルから削除しました。",
        "已从设置文件中删除记住的证书。",
        "O certificado guardado foi retirado do ficheiro de definições.",
    ],
    Failed => [
        "The printer could not be followed: {}",
        "No se ha podido seguir la impresora: {}",
        "Der Drucker konnte nicht verfolgt werden: {}",
        "Impossible de suivre l'imprimante : {}",
        "Impossibile seguire la stampante: {}",
        "プリンターの状態を取得できませんでした: {}",
        "无法跟踪打印机：{}",
        "Não foi possível acompanhar a impressora: {}",
    ],
    NoState => [
        "The server closed without telling any state.",
        "El servidor cerró sin decir ningún estado.",
        "Der Server hat geschlossen, ohne einen Zustand zu melden.",
        "Le serveur a fermé sans indiquer d'état.",
        "Il server ha chiuso senza comunicare alcuno stato.",
        "サーバーは状態を伝えずに接続を閉じました。",
        "服务器未给出任何状态就关闭了连接。",
        "O servidor fechou sem indicar nenhum estado.",
    ],
    Address => [
        "Address: {}", "Dirección: {}", "Adresse: {}", "Adresse : {}", "Indirizzo: {}", "アドレス: {}", "地址：{}", "Endereço: {}",
    ],
    Pinned => [
        "Remembered certificate: {}",
        "Certificado recordado: {}",
        "Gespeichertes Zertifikat: {}",
        "Certificat mémorisé : {}",
        "Certificato memorizzato: {}",
        "記憶している証明書: {}",
        "已记住的证书：{}",
        "Certificado guardado: {}",
    ],
    ShowCertificate => [
        "Show the certificate", "Mostrar el certificado", "Zertifikat anzeigen", "Afficher le certificat", "Mostra il certificato", "証明書を表示", "查看证书", "Mostrar o certificado",
    ],
    Compared => [
        "I compared this fingerprint with the one of the printer",
        "He comparado esta huella con la de la impresora",
        "Ich habe diesen Fingerabdruck mit dem des Druckers verglichen",
        "J'ai comparé cette empreinte avec celle de l'imprimante",
        "Ho confrontato questa impronta con quella della stampante",
        "このフィンガープリントをプリンターのものと比較しました",
        "我已将此指纹与打印机的指纹核对",
        "Comparei esta impressão digital com a da impressora",
    ],
    Remember => [
        "Remember it", "Recordarlo", "Speichern", "Mémoriser", "Memorizza", "記憶する", "记住", "Guardar",
    ],
    Forget => [
        "Forget the certificate", "Olvidar el certificado", "Zertifikat vergessen", "Oublier le certificat", "Dimentica il certificato", "証明書を消去", "忘记证书", "Esquecer o certificado",
    ],
    ReadState => [
        "Read the state", "Leer el estado", "Zustand lesen", "Lire l'état", "Leggi lo stato", "状態を読み取る", "读取状态", "Ler o estado",
    ],
    ApiKey => [
        "API key (kept only while the program is open)",
        "Clave de API (se guarda solo mientras el programa está abierto)",
        "API-Schlüssel (nur solange das Programm offen ist)",
        "Clé d'API (conservée seulement tant que le programme est ouvert)",
        "Chiave API (conservata solo finché il programma è aperto)",
        "API キー（プログラムを開いている間だけ保持）",
        "API 密钥（仅在程序打开期间保留）",
        "Chave de API (mantida apenas enquanto o programa está aberto)",
    ],
    Working => [
        "Connecting...", "Conectando...", "Verbindung wird aufgebaut...", "Connexion...", "Connessione...", "接続中...", "正在连接...", "A ligar...",
    ],
    ThisRunOnly => [
        "No settings file was given, so this is kept only until the program is closed.",
        "No se ha indicado archivo de ajustes, así que esto solo dura hasta que se cierre el programa.",
        "Es wurde keine Einstellungsdatei angegeben, daher gilt dies nur bis zum Schließen des Programms.",
        "Aucun fichier de réglages n'a été indiqué : ceci ne dure que jusqu'à la fermeture du programme.",
        "Non è stato indicato un file delle impostazioni, quindi vale solo fino alla chiusura del programma.",
        "設定ファイルが指定されていないため、プログラムを閉じるまでしか保持されません。",
        "未指定设置文件，因此仅保留到程序关闭为止。",
        "Não foi indicado um ficheiro de definições, por isso só dura até fechar o programa.",
    ],
}

impl W {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_of_the_secure_link_exists_in_the_eight_languages_with_the_same_places() {
        for w in W::ALL {
            let places = w.tr(Lang::En).matches("{}").count();
            for lang in Lang::ALL {
                let t = w.tr(lang);
                assert!(!t.trim().is_empty(), "{w:?} {lang:?}");
                assert_eq!(t.matches("{}").count(), places, "{w:?} {lang:?}");
            }
        }
    }
}
