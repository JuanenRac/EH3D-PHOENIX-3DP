// =============================================================================
// EH3D-PHOENIX-3DP - src/mine_words.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The words of the person's own printers, in the eight languages (the Portuguese of Portugal). The translations have not been reviewed by a native speaker.

use crate::i18n::Lang;

macro_rules! words {
    ($($name:ident => [$en:expr, $es:expr, $de:expr, $fr:expr, $it:expr, $ja:expr, $zh:expr, $pt:expr $(,)?],)*) => {
        /// The words of the person's printers.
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
    Title => ["My printers (direct)", "Mis impresoras (directas)", "Meine Drucker (direkt)", "Mes imprimantes (directes)", "Le mie stampanti (dirette)", "自分のプリンター（直接）", "我的打印机（直连）", "As minhas impressoras (diretas)"],
    Attention => ["Needs attention", "Requiere atención", "Braucht Aufmerksamkeit", "Demande votre attention", "Richiede attenzione", "要確認", "需要处理", "Requer atenção"],
    Notice => [
        "Plain HTTP on the local network, or HTTPS to a certificate you have written down (myprinters_tls, off by default). Tried only against servers made for tests, never against a real printer.",
        "HTTP sin cifrar en la red local, o HTTPS hacia un certificado que usted haya anotado (myprinters_tls, apagado de serie). Probado solo contra servidores de pruebas, nunca contra una impresora real.",
        "Unverschlüsseltes HTTP im lokalen Netz oder HTTPS zu einem von Ihnen notierten Zertifikat (myprinters_tls, ab Werk aus). Nur mit Testservern erprobt, nie mit einem echten Drucker.",
        "HTTP non chiffré sur le réseau local, ou HTTPS vers un certificat que vous avez noté (myprinters_tls, désactivé par défaut). Essayé seulement avec des serveurs de test, jamais avec une vraie imprimante.",
        "HTTP non cifrato sulla rete locale, o HTTPS verso un certificato che ha annotato (myprinters_tls, spento di serie). Provato solo con server di prova, mai con una stampante vera.",
        "ローカルネットワーク上の暗号化されない HTTP、または書き留めた証明書への HTTPS（myprinters_tls、初期状態はオフ）。テスト用サーバーでのみ試験し、実機では試していません。",
        "本地网络上的未加密 HTTP，或连接到您记录下证书的 HTTPS（myprinters_tls，默认关闭）。仅在测试服务器上测试过，从未连接过真实打印机。",
        "HTTP sem cifra na rede local, ou HTTPS para um certificado que tenha anotado (myprinters_tls, desligado de origem). Experimentado só com servidores de testes, nunca com uma impressora real.",
    ],
    TlsOff => [
        "https:// addresses are switched off (myprinters_tls = on in the settings file switches them on).",
        "Las direcciones https:// están apagadas (myprinters_tls = on en el archivo de ajustes las enciende).",
        "https://-Adressen sind ausgeschaltet (myprinters_tls = on in der Einstellungsdatei schaltet sie ein).",
        "Les adresses https:// sont désactivées (myprinters_tls = on dans le fichier de réglages les active).",
        "Gli indirizzi https:// sono spenti (myprinters_tls = on nel file delle impostazioni li accende).",
        "https:// のアドレスはオフです（設定ファイルの myprinters_tls = on でオンになります）。",
        "https:// 地址已关闭（在设置文件中写 myprinters_tls = on 可开启）。",
        "Os endereços https:// estão desligados (myprinters_tls = on no ficheiro de definições liga-os).",
    ],
    NoPin => [
        "No certificate is written down for this https:// printer, so nothing is connected: see it with my-printers fingerprint PRINTER, compare it and write it in myprinter_N_fingerprint.",
        "No hay ningún certificado anotado para esta impresora https://, así que no se conecta nada: véalo con my-printers fingerprint IMPRESORA, compárelo y escríbalo en myprinter_N_fingerprint.",
        "Für diesen https://-Drucker ist kein Zertifikat notiert, daher wird nichts verbunden: Sehen Sie es mit my-printers fingerprint DRUCKER an, vergleichen Sie es und tragen Sie es in myprinter_N_fingerprint ein.",
        "Aucun certificat n'est noté pour cette imprimante https://, donc rien n'est connecté : affichez-le avec my-printers fingerprint IMPRIMANTE, comparez-le et écrivez-le dans myprinter_N_fingerprint.",
        "Per questa stampante https:// non è annotato nessun certificato, quindi non si collega nulla: lo guardi con my-printers fingerprint STAMPANTE, lo confronti e lo scriva in myprinter_N_fingerprint.",
        "この https:// プリンターの証明書が書かれていないため、接続しません。my-printers fingerprint プリンター で表示し、比較してから myprinter_N_fingerprint に書いてください。",
        "尚未为此 https:// 打印机记录证书，因此不会建立任何连接：请用 my-printers fingerprint 打印机 查看，核对后写入 myprinter_N_fingerprint。",
        "Não há nenhum certificado anotado para esta impressora https://, por isso nada é ligado: veja-o com my-printers fingerprint IMPRESSORA, compare-o e escreva-o em myprinter_N_fingerprint.",
    ],
    PlainAddress => [
        "The address of this printer is not an https:// one, so there is no certificate to look at.",
        "La dirección de esta impresora no es https://, así que no hay ningún certificado que mirar.",
        "Die Adresse dieses Druckers ist keine https://-Adresse, daher gibt es kein Zertifikat anzusehen.",
        "L'adresse de cette imprimante n'est pas en https://, il n'y a donc aucun certificat à regarder.",
        "L'indirizzo di questa stampante non è https://, quindi non c'è nessun certificato da guardare.",
        "このプリンターのアドレスは https:// ではないため、表示する証明書はありません。",
        "此打印机的地址不是 https://，因此没有可查看的证书。",
        "O endereço desta impressora não é https://, por isso não há nenhum certificado para ver.",
    ],
    CertificateShown => [
        "The certificate of {} has the SHA-256 fingerprint {}. Nothing was sent to it and nothing was written. Compare it with what the printer itself shows, by another way, and then write it in myprinter_{}_fingerprint.",
        "El certificado de {} tiene la huella SHA-256 {}. No se le ha enviado nada ni se ha escrito nada. Compárela con la que muestra la propia impresora, por otra vía, y escríbala en myprinter_{}_fingerprint.",
        "Das Zertifikat von {} hat den SHA-256-Fingerabdruck {}. Es wurde nichts dorthin gesendet und nichts geschrieben. Vergleichen Sie ihn auf anderem Weg mit dem, den der Drucker selbst anzeigt, und tragen Sie ihn dann in myprinter_{}_fingerprint ein.",
        "Le certificat de {} a l'empreinte SHA-256 {}. Rien ne lui a été envoyé et rien n'a été écrit. Comparez-la, par un autre moyen, avec celle que montre l'imprimante, puis écrivez-la dans myprinter_{}_fingerprint.",
        "Il certificato di {} ha l'impronta SHA-256 {}. Non gli è stato inviato nulla e nulla è stato scritto. La confronti, per un'altra via, con quella mostrata dalla stampante e poi la scriva in myprinter_{}_fingerprint.",
        "{} の証明書の SHA-256 フィンガープリントは {} です。何も送信せず、何も書き込んでいません。別の方法でプリンター自体の表示と比べてから、myprinter_{}_fingerprint に書いてください。",
        "{} 的证书 SHA-256 指纹为 {}。未向其发送任何内容，也未写入任何内容。请通过其他途径与打印机自身显示的指纹核对，然后写入 myprinter_{}_fingerprint。",
        "O certificado de {} tem a impressão digital SHA-256 {}. Nada lhe foi enviado e nada foi escrito. Compare-a, por outra via, com a que a própria impressora mostra e depois escreva-a em myprinter_{}_fingerprint.",
    ],
    NoTlsAnswer => [
        "Nothing answered with TLS at that address.",
        "Nada respondió con TLS en esa dirección.",
        "Unter dieser Adresse hat nichts mit TLS geantwortet.",
        "Rien n'a répondu en TLS à cette adresse.",
        "A quell'indirizzo non ha risposto nulla con TLS.",
        "そのアドレスからは TLS の応答がありませんでした。",
        "该地址没有任何 TLS 响应。",
        "Nada respondeu com TLS nesse endereço.",
    ],
    NoneListed => [
        "No printer is listed (myprinter_1_name, myprinter_1_family and myprinter_1_address in the settings file).",
        "No hay ninguna impresora en la lista (myprinter_1_name, myprinter_1_family y myprinter_1_address en el archivo de ajustes).",
        "Kein Drucker eingetragen (myprinter_1_name, myprinter_1_family und myprinter_1_address in der Einstellungsdatei).",
        "Aucune imprimante n'est listée (myprinter_1_name, myprinter_1_family et myprinter_1_address dans le fichier de réglages).",
        "Nessuna stampante in elenco (myprinter_1_name, myprinter_1_family e myprinter_1_address nel file delle impostazioni).",
        "プリンターが登録されていません（設定ファイルの myprinter_1_name、myprinter_1_family、myprinter_1_address）。",
        "列表中没有打印机（在设置文件中填写 myprinter_1_name、myprinter_1_family 和 myprinter_1_address）。",
        "Não há nenhuma impressora na lista (myprinter_1_name, myprinter_1_family e myprinter_1_address no ficheiro de definições).",
    ],
    NoneAnswered => [
        "No printer answered.",
        "No ha contestado ninguna impresora.",
        "Kein Drucker hat geantwortet.",
        "Aucune imprimante n'a répondu.",
        "Nessuna stampante ha risposto.",
        "応答したプリンターはありません。",
        "没有任何打印机应答。",
        "Nenhuma impressora respondeu.",
    ],
    NetworkOff => [
        "Reading your printers is switched off (myprinters_network = on in the settings file switches it on).",
        "La lectura de sus impresoras está apagada (myprinters_network = on en el archivo de ajustes la enciende).",
        "Das Lesen Ihrer Drucker ist ausgeschaltet (myprinters_network = on in der Einstellungsdatei schaltet es ein).",
        "La lecture de vos imprimantes est désactivée (myprinters_network = on dans le fichier de réglages l'active).",
        "La lettura delle stampanti è spenta (myprinters_network = on nel file delle impostazioni la accende).",
        "プリンターの読み取りはオフです（設定ファイルの myprinters_network = on でオンになります）。",
        "读取打印机的功能已关闭（在设置文件中写 myprinters_network = on 可开启）。",
        "A leitura das suas impressoras está desligada (myprinters_network = on no ficheiro de definições liga-a).",
    ],
    OrdersOff => [
        "Orders are switched off (myprinters_orders = on in the settings file switches them on).",
        "Las órdenes están apagadas (myprinters_orders = on en el archivo de ajustes las enciende).",
        "Befehle sind ausgeschaltet (myprinters_orders = on in der Einstellungsdatei schaltet sie ein).",
        "Les ordres sont désactivés (myprinters_orders = on dans le fichier de réglages les active).",
        "Gli ordini sono spenti (myprinters_orders = on nel file delle impostazioni li accende).",
        "操作命令はオフです（設定ファイルの myprinters_orders = on でオンになります）。",
        "指令功能已关闭（在设置文件中写 myprinters_orders = on 可开启）。",
        "As ordens estão desligadas (myprinters_orders = on no ficheiro de definições liga-as).",
    ],
    Confirm => [
        "Nothing was sent: add --yes to confirm this order. No order has been tried on a real printer.",
        "No se ha enviado nada: añada --yes para confirmar esta orden. Ninguna orden se ha probado en una impresora real.",
        "Es wurde nichts gesendet: Fügen Sie --yes hinzu, um diesen Befehl zu bestätigen. Kein Befehl wurde an einem echten Drucker erprobt.",
        "Rien n'a été envoyé : ajoutez --yes pour confirmer cet ordre. Aucun ordre n'a été essayé sur une vraie imprimante.",
        "Non è stato inviato nulla: aggiunga --yes per confermare l'ordine. Nessun ordine è stato provato su una stampante vera.",
        "何も送信していません。この命令を確定するには --yes を付けてください。どの命令も実機では試していません。",
        "未发送任何内容：请添加 --yes 确认此指令。所有指令都未在真实打印机上测试过。",
        "Nada foi enviado: acrescente --yes para confirmar esta ordem. Nenhuma ordem foi experimentada numa impressora real.",
    ],
    Unknown => ["No printer is called {}.", "No hay ninguna impresora llamada {}.", "Kein Drucker heißt {}.", "Aucune imprimante ne s'appelle {}.", "Nessuna stampante si chiama {}.", "「{}」というプリンターはありません。", "没有名为 {} 的打印机。", "Não há nenhuma impressora chamada {}."],
    Incomplete => [
        "The family or the address is missing in the settings file.",
        "Falta la familia o la dirección en el archivo de ajustes.",
        "In der Einstellungsdatei fehlt die Familie oder die Adresse.",
        "La famille ou l'adresse manque dans le fichier de réglages.",
        "Nel file delle impostazioni manca la famiglia o l'indirizzo.",
        "設定ファイルに種類またはアドレスがありません。",
        "设置文件中缺少类型或地址。",
        "Falta a família ou o endereço no ficheiro de definições.",
    ],
    NoProfile => [
        "A file is sent only when the printer has a profile with temperature limits (myprinter_N_profile).",
        "Solo se envía un archivo si la impresora tiene un perfil con límites de temperatura (myprinter_N_profile).",
        "Eine Datei wird nur gesendet, wenn der Drucker ein Profil mit Temperaturgrenzen hat (myprinter_N_profile).",
        "Un fichier n'est envoyé que si l'imprimante a un profil avec des limites de température (myprinter_N_profile).",
        "Un file viene inviato solo se la stampante ha un profilo con limiti di temperatura (myprinter_N_profile).",
        "温度上限のあるプロファイル（myprinter_N_profile）がある場合にのみファイルを送ります。",
        "仅当打印机有带温度上限的配置（myprinter_N_profile）时才发送文件。",
        "Só se envia um ficheiro se a impressora tiver um perfil com limites de temperatura (myprinter_N_profile).",
    ],
    OnlyText => [
        "Only .gcode and .gco files of plain text are sent, because only those can be checked here.",
        "Solo se envían archivos .gcode y .gco de texto, porque solo esos se pueden comprobar aquí.",
        "Nur .gcode- und .gco-Textdateien werden gesendet, weil nur diese hier geprüft werden können.",
        "Seuls les fichiers texte .gcode et .gco sont envoyés, car eux seuls peuvent être vérifiés ici.",
        "Si inviano solo file di testo .gcode e .gco, perché solo quelli si possono controllare qui.",
        "ここで検査できるのはテキストの .gcode と .gco だけなので、それ以外は送りません。",
        "只发送纯文本的 .gcode 和 .gco 文件，因为只有它们能在此检查。",
        "Só se enviam ficheiros de texto .gcode e .gco, porque só esses podem ser verificados aqui.",
    ],
    WrongState => [
        "Not sent: the printer is {}.", "No enviado: la impresora está en estado {}.", "Nicht gesendet: Der Drucker ist im Zustand {}.", "Non envoyé : l'imprimante est à l'état {}.", "Non inviato: la stampante è nello stato {}.", "送信していません。プリンターの状態: {}。", "未发送：打印机状态为 {}。", "Não enviado: a impressora está no estado {}.",
    ],
    Sent => [
        "The order was sent. Look at the printer to see what it did.",
        "La orden se ha enviado. Mire la impresora para ver lo que ha hecho.",
        "Der Befehl wurde gesendet. Sehen Sie am Drucker nach, was er getan hat.",
        "L'ordre a été envoyé. Regardez l'imprimante pour voir ce qu'elle a fait.",
        "L'ordine è stato inviato. Guardi la stampante per vedere che cosa ha fatto.",
        "命令を送信しました。プリンター本体で動作を確認してください。",
        "指令已发送。请查看打印机实际执行了什么。",
        "A ordem foi enviada. Olhe para a impressora para ver o que fez.",
    ],
    KeyShape => [
        "A key is 1 to 256 printable characters.", "Una clave tiene de 1 a 256 caracteres imprimibles.", "Ein Schlüssel hat 1 bis 256 druckbare Zeichen.", "Une clé compte de 1 à 256 caractères imprimables.", "Una chiave ha da 1 a 256 caratteri stampabili.", "キーは 1〜256 文字の印字可能な文字です。", "密钥为 1 到 256 个可打印字符。", "Uma chave tem de 1 a 256 caracteres imprimíveis.",
    ],
    NoKeychain => [
        "There is no keychain here, so nothing was written; give the key in the variable EH3D_PRINTER_KEY_N.",
        "Aquí no hay llavero, así que no se ha escrito nada; dé la clave en la variable EH3D_PRINTER_KEY_N.",
        "Hier gibt es keinen Schlüsselbund, daher wurde nichts geschrieben; übergeben Sie den Schlüssel in der Variablen EH3D_PRINTER_KEY_N.",
        "Il n'y a pas de trousseau ici, rien n'a été écrit ; donnez la clé dans la variable EH3D_PRINTER_KEY_N.",
        "Qui non c'è un portachiavi, quindi non è stato scritto nulla; indichi la chiave nella variabile EH3D_PRINTER_KEY_N.",
        "キーチェーンがないため何も保存していません。変数 EH3D_PRINTER_KEY_N でキーを渡してください。",
        "此处没有钥匙串，因此未写入任何内容；请用变量 EH3D_PRINTER_KEY_N 提供密钥。",
        "Não há porta-chaves aqui, por isso nada foi escrito; dê a chave na variável EH3D_PRINTER_KEY_N.",
    ],
    KeyKept => ["The key is kept in the keychain.", "La clave queda guardada en el llavero.", "Der Schlüssel ist im Schlüsselbund gespeichert.", "La clé est conservée dans le trousseau.", "La chiave è conservata nel portachiavi.", "キーをキーチェーンに保存しました。", "密钥已保存到钥匙串。", "A chave fica guardada no porta-chaves."],
    KeyForgotten => ["The key was forgotten.", "La clave se ha olvidado.", "Der Schlüssel wurde gelöscht.", "La clé a été oubliée.", "La chiave è stata dimenticata.", "キーを消去しました。", "密钥已删除。", "A chave foi esquecida."],
    Read => ["Read now", "Leer ahora", "Jetzt lesen", "Lire maintenant", "Leggi ora", "今すぐ読み取る", "立即读取", "Ler agora"],
    Reading => ["Reading...", "Leyendo...", "Wird gelesen...", "Lecture...", "Lettura...", "読み取り中...", "正在读取...", "A ler..."],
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
