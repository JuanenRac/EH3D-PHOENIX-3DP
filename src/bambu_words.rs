// =============================================================================
// EH3D-PHOENIX-3DP - src/bambu_words.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The words of the direct link to a Bambu Lab printer, in the eight languages (the Portuguese of Portugal). The translations have not been reviewed by a native speaker.

use crate::i18n::Lang;
use eh3d_dock::texts::Text8;

macro_rules! words {
    ($($name:ident => [$en:expr, $es:expr, $de:expr, $fr:expr, $it:expr, $ja:expr, $zh:expr, $pt:expr $(,)?],)*) => {
        /// The words of the direct link.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum D {
            $($name,)*
        }

        impl D {
            /// Every word.
            pub const ALL: &'static [D] = &[$(D::$name,)*];

            // en, es, de, fr, it, ja, zh, pt
            fn texts(self) -> [&'static str; 8] {
                match self {
                    $(D::$name => [$en, $es, $de, $fr, $it, $ja, $zh, $pt],)*
                }
            }
        }
    };
}

words! {
    Title => ["Direct link", "Enlace directo", "Direkte Verbindung", "Liaison directe", "Collegamento diretto", "直接接続", "直接连接", "Ligação direta"],
    Notice => [
        "Bambu Lab in LAN mode, with no server. Tried only against a simulator, never against a real printer.",
        "Bambu Lab en modo LAN, sin servidor. Probado solo contra un simulador, nunca contra una impresora real.",
        "Bambu Lab im LAN-Modus, ohne Server. Nur mit einem Simulator erprobt, nie mit einem echten Drucker.",
        "Bambu Lab en mode LAN, sans serveur. Essayé seulement avec un simulateur, jamais avec une vraie imprimante.",
        "Bambu Lab in modalità LAN, senza server. Provato solo con un simulatore, mai con una stampante vera.",
        "Bambu Lab の LAN モード（サーバーなし）。シミュレーターでのみ試験し、実機では試していません。",
        "Bambu Lab 局域网模式，不经服务器。仅在模拟器上测试过，从未连接过真实打印机。",
        "Bambu Lab em modo LAN, sem servidor. Experimentado só com um simulador, nunca com uma impressora real.",
    ],
    Off => [
        "The direct link is switched off (bambu_direct = on switches it on).",
        "El enlace directo está apagado (bambu_direct = on lo enciende).",
        "Die direkte Verbindung ist ausgeschaltet (bambu_direct = on schaltet sie ein).",
        "La liaison directe est désactivée (bambu_direct = on l'active).",
        "Il collegamento diretto è spento (bambu_direct = on lo accende).",
        "直接接続はオフです（bambu_direct = on でオンになります）。",
        "直接连接已关闭（bambu_direct = on 可开启）。",
        "A ligação direta está desligada (bambu_direct = on liga-a).",
    ],
    NoAddress => [
        "Write the address of the printer (bambu_host).",
        "Escriba la dirección de la impresora (bambu_host).",
        "Geben Sie die Adresse des Druckers ein (bambu_host).",
        "Saisissez l'adresse de l'imprimante (bambu_host).",
        "Scriva l'indirizzo della stampante (bambu_host).",
        "プリンターのアドレスを入力してください（bambu_host）。",
        "请填写打印机地址（bambu_host）。",
        "Escreva o endereço da impressora (bambu_host).",
    ],
    NoSerial => [
        "Write the serial number of the printer (bambu_serial): 8 to 20 letters and digits.",
        "Escriba el número de serie de la impresora (bambu_serial): de 8 a 20 letras y cifras.",
        "Geben Sie die Seriennummer des Druckers ein (bambu_serial): 8 bis 20 Buchstaben und Ziffern.",
        "Saisissez le numéro de série de l'imprimante (bambu_serial) : 8 à 20 lettres et chiffres.",
        "Scriva il numero di serie della stampante (bambu_serial): da 8 a 20 lettere e cifre.",
        "プリンターのシリアル番号を入力してください（bambu_serial）：英数字 8～20 文字。",
        "请填写打印机序列号（bambu_serial）：8 至 20 个字母和数字。",
        "Escreva o número de série da impressora (bambu_serial): de 8 a 20 letras e algarismos.",
    ],
    NoCode => [
        "No access code is kept for this printer yet.",
        "Todavía no hay un código de acceso guardado para esta impresora.",
        "Für diesen Drucker ist noch kein Zugangscode gespeichert.",
        "Aucun code d'accès n'est encore enregistré pour cette imprimante.",
        "Per questa stampante non c'è ancora un codice di accesso salvato.",
        "このプリンターのアクセスコードはまだ保存されていません。",
        "尚未为此打印机保存访问码。",
        "Ainda não há um código de acesso guardado para esta impressora.",
    ],
    NoCertificate => [
        "The certificate of the printer is not known: write its fingerprint, or switch on remembering it at the first connection.",
        "No se conoce el certificado de la impresora: escriba su huella, o active recordarlo en la primera conexión.",
        "Das Zertifikat des Druckers ist unbekannt: Geben Sie seinen Fingerabdruck ein oder schalten Sie das Merken bei der ersten Verbindung ein.",
        "Le certificat de l'imprimante est inconnu : saisissez son empreinte, ou activez sa mémorisation à la première connexion.",
        "Il certificato della stampante non è noto: scriva la sua impronta, o attivi la memorizzazione alla prima connessione.",
        "プリンターの証明書が不明です。フィンガープリントを入力するか、初回接続時に記憶する設定をオンにしてください。",
        "未知打印机证书：请填写其指纹，或开启首次连接时记住证书。",
        "O certificado da impressora não é conhecido: escreva a sua impressão digital, ou ligue a opção de o memorizar na primeira ligação.",
    ],
    WrongCertificate => [
        "Another certificate answered ({}). Nothing was sent to it.",
        "Ha respondido otro certificado ({}). No se le ha enviado nada.",
        "Ein anderes Zertifikat hat geantwortet ({}). Es wurde nichts gesendet.",
        "Un autre certificat a répondu ({}). Rien ne lui a été envoyé.",
        "Ha risposto un altro certificato ({}). Non gli è stato inviato nulla.",
        "別の証明書が応答しました（{}）。何も送信していません。",
        "回应的是另一张证书（{}）。未向其发送任何内容。",
        "Respondeu outro certificado ({}). Nada lhe foi enviado.",
    ],
    BadCode => [
        "The printer refused the access code.",
        "La impresora ha rechazado el código de acceso.",
        "Der Drucker hat den Zugangscode abgelehnt.",
        "L'imprimante a refusé le code d'accès.",
        "La stampante ha rifiutato il codice di accesso.",
        "プリンターがアクセスコードを拒否しました。",
        "打印机拒绝了访问码。",
        "A impressora recusou o código de acesso.",
    ],
    Unreachable => [
        "The printer does not answer.",
        "La impresora no responde.",
        "Der Drucker antwortet nicht.",
        "L'imprimante ne répond pas.",
        "La stampante non risponde.",
        "プリンターが応答しません。",
        "打印机没有响应。",
        "A impressora não responde.",
    ],
    BadSettings => [
        "A setting of the link is not right: {}",
        "Un ajuste del enlace no es correcto: {}",
        "Eine Einstellung der Verbindung ist falsch: {}",
        "Un réglage de la liaison est incorrect : {}",
        "Un'impostazione del collegamento non è corretta: {}",
        "接続の設定に誤りがあります：{}",
        "连接设置有误：{}",
        "Uma definição da ligação não está correta: {}",
    ],
    CodeShape => [
        "The access code is the 8 letters and digits that the screen of the printer shows.",
        "El código de acceso son las 8 letras y cifras que muestra la pantalla de la impresora.",
        "Der Zugangscode besteht aus den 8 Buchstaben und Ziffern auf dem Bildschirm des Druckers.",
        "Le code d'accès se compose des 8 lettres et chiffres affichés sur l'écran de l'imprimante.",
        "Il codice di accesso sono le 8 lettere e cifre mostrate sullo schermo della stampante.",
        "アクセスコードはプリンターの画面に表示される英数字 8 文字です。",
        "访问码是打印机屏幕上显示的 8 个字母和数字。",
        "O código de acesso são as 8 letras e algarismos que o ecrã da impressora mostra.",
    ],
    NoKeychain => [
        "There is no keychain on this computer: the code is not written anywhere.",
        "En este equipo no hay llavero: el código no se escribe en ningún sitio.",
        "Auf diesem Rechner gibt es keinen Schlüsselbund: Der Code wird nirgends gespeichert.",
        "Cet ordinateur n'a pas de trousseau : le code n'est écrit nulle part.",
        "Su questo computer non c'è un portachiavi: il codice non viene scritto da nessuna parte.",
        "このコンピューターにはキーチェーンがないため、コードはどこにも保存されません。",
        "此计算机没有钥匙串：访问码不会写入任何位置。",
        "Este computador não tem porta-chaves: o código não é escrito em lado nenhum.",
    ],
    KeychainRefused => [
        "The keychain of the system refused: {}",
        "El llavero del sistema lo ha rechazado: {}",
        "Der Schlüsselbund des Systems hat abgelehnt: {}",
        "Le trousseau du système a refusé : {}",
        "Il portachiavi del sistema ha rifiutato: {}",
        "システムのキーチェーンが拒否しました：{}",
        "系统钥匙串拒绝了请求：{}",
        "O porta-chaves do sistema recusou: {}",
    ],
    CodeKept => [
        "The access code is kept in the keychain of the system.",
        "El código de acceso queda guardado en el llavero del sistema.",
        "Der Zugangscode ist im Schlüsselbund des Systems gespeichert.",
        "Le code d'accès est enregistré dans le trousseau du système.",
        "Il codice di accesso è salvato nel portachiavi del sistema.",
        "アクセスコードをシステムのキーチェーンに保存しました。",
        "访问码已保存到系统钥匙串。",
        "O código de acesso ficou guardado no porta-chaves do sistema.",
    ],
    CodeForgotten => [
        "The access code was forgotten.",
        "Se ha olvidado el código de acceso.",
        "Der Zugangscode wurde gelöscht.",
        "Le code d'accès a été oublié.",
        "Il codice di accesso è stato dimenticato.",
        "アクセスコードを削除しました。",
        "已删除访问码。",
        "O código de acesso foi esquecido.",
    ],
    CertRemembered => [
        "Certificate remembered: {}",
        "Certificado recordado: {}",
        "Zertifikat gemerkt: {}",
        "Certificat mémorisé : {}",
        "Certificato memorizzato: {}",
        "証明書を記憶しました：{}",
        "已记住证书：{}",
        "Certificado memorizado: {}",
    ],
    CertForgotten => [
        "The remembered certificate was forgotten.",
        "Se ha olvidado el certificado recordado.",
        "Das gemerkte Zertifikat wurde gelöscht.",
        "Le certificat mémorisé a été oublié.",
        "Il certificato memorizzato è stato dimenticato.",
        "記憶した証明書を削除しました。",
        "已删除记住的证书。",
        "O certificado memorizado foi esquecido.",
    ],
    CertShown => [
        "Certificate shown at that address: {} (nothing was sent). Compare it before you write it down.",
        "Certificado que muestra esa dirección: {} (no se ha enviado nada). Compárelo antes de anotarlo.",
        "Zertifikat unter dieser Adresse: {} (nichts gesendet). Vergleichen Sie es, bevor Sie es eintragen.",
        "Certificat présenté à cette adresse : {} (rien n'a été envoyé). Comparez-le avant de le noter.",
        "Certificato mostrato a quell'indirizzo: {} (non è stato inviato nulla). Lo confronti prima di annotarlo.",
        "そのアドレスの証明書：{}（何も送信していません）。記録する前に照合してください。",
        "该地址出示的证书：{}（未发送任何内容）。记录前请先核对。",
        "Certificado apresentado nesse endereço: {} (nada foi enviado). Compare-o antes de o anotar.",
    ],
    Sent => [
        "Sent: {}. The printer does not confirm it: watch the printer.",
        "Enviado: {}. La impresora no lo confirma: mire la impresora.",
        "Gesendet: {}. Der Drucker bestätigt es nicht: Beobachten Sie den Drucker.",
        "Envoyé : {}. L'imprimante ne le confirme pas : surveillez l'imprimante.",
        "Inviato: {}. La stampante non lo conferma: guardi la stampante.",
        "送信しました：{}。プリンターからの確認はありません。実機を確認してください。",
        "已发送：{}。打印机不会确认：请观察打印机。",
        "Enviado: {}. A impressora não o confirma: vigie a impressora.",
    ],
    SendFailed => [
        "It could not be sent: {}",
        "No se ha podido enviar: {}",
        "Konnte nicht gesendet werden: {}",
        "Envoi impossible : {}",
        "Non è stato possibile inviare: {}",
        "送信できませんでした：{}",
        "无法发送：{}",
        "Não foi possível enviar: {}",
    ],
    NeedsYes => [
        "Not sent: \"{}\" heats, moves or starts the printer. Add --yes to confirm it.",
        "No enviado: «{}» calienta, mueve o pone en marcha la impresora. Añada --yes para confirmarlo.",
        "Nicht gesendet: „{}“ heizt, bewegt oder startet den Drucker. Zum Bestätigen --yes anfügen.",
        "Non envoyé : « {} » chauffe, déplace ou démarre l'imprimante. Ajoutez --yes pour confirmer.",
        "Non inviato: «{}» riscalda, muove o avvia la stampante. Aggiunga --yes per confermare.",
        "未送信：「{}」はプリンターを加熱・移動・開始します。確認するには --yes を追加してください。",
        "未发送：“{}”会使打印机加热、移动或开始工作。请添加 --yes 确认。",
        "Não enviado: «{}» aquece, move ou inicia a impressora. Acrescente --yes para confirmar.",
    ],
    RefSwitchedOff => [
        "Not sent: this kind of order is switched off ({}).",
        "No enviado: este tipo de orden está apagado ({}).",
        "Nicht gesendet: Diese Art von Befehl ist ausgeschaltet ({}).",
        "Non envoyé : ce type d'ordre est désactivé ({}).",
        "Non inviato: questo tipo di comando è spento ({}).",
        "未送信：この種類の命令はオフです（{}）。",
        "未发送：此类指令已关闭（{}）。",
        "Não enviado: este tipo de ordem está desligado ({}).",
    ],
    RefNotConfirmed => [
        "Not sent: it was not confirmed.",
        "No enviado: no se ha confirmado.",
        "Nicht gesendet: nicht bestätigt.",
        "Non envoyé : non confirmé.",
        "Non inviato: non confermato.",
        "未送信：確認されていません。",
        "未发送：未经确认。",
        "Não enviado: não foi confirmado.",
    ],
    RefNotConnected => [
        "Not sent: there is no connection with the printer.",
        "No enviado: no hay conexión con la impresora.",
        "Nicht gesendet: keine Verbindung zum Drucker.",
        "Non envoyé : pas de connexion avec l'imprimante.",
        "Non inviato: non c'è connessione con la stampante.",
        "未送信：プリンターと接続されていません。",
        "未发送：未与打印机连接。",
        "Não enviado: não há ligação à impressora.",
    ],
    RefUnknownState => [
        "Not sent: the printer has not said what it is doing.",
        "No enviado: la impresora aún no ha dicho qué está haciendo.",
        "Nicht gesendet: Der Drucker hat seinen Zustand noch nicht gemeldet.",
        "Non envoyé : l'imprimante n'a pas encore dit ce qu'elle fait.",
        "Non inviato: la stampante non ha ancora detto cosa sta facendo.",
        "未送信：プリンターの状態がまだ分かりません。",
        "未发送：打印机尚未报告其状态。",
        "Não enviado: a impressora ainda não disse o que está a fazer.",
    ],
    RefBusy => [
        "Not sent: a job is under way.",
        "No enviado: hay un trabajo en marcha.",
        "Nicht gesendet: Ein Auftrag läuft.",
        "Non envoyé : un travail est en cours.",
        "Non inviato: c'è un lavoro in corso.",
        "未送信：ジョブの実行中です。",
        "未发送：有任务正在进行。",
        "Não enviado: há um trabalho em curso.",
    ],
    RefNotPaused => [
        "Not sent: there is no paused job.",
        "No enviado: no hay ningún trabajo en pausa.",
        "Nicht gesendet: Es gibt keinen pausierten Auftrag.",
        "Non envoyé : aucun travail n'est en pause.",
        "Non inviato: non c'è nessun lavoro in pausa.",
        "未送信：一時停止中のジョブはありません。",
        "未发送：没有暂停的任务。",
        "Não enviado: não há nenhum trabalho em pausa.",
    ],
    RefTooFar => [
        "Not sent: the length is zero or more than {} mm.",
        "No enviado: la longitud es cero o pasa de {} mm.",
        "Nicht gesendet: Die Länge ist null oder größer als {} mm.",
        "Non envoyé : la longueur est nulle ou dépasse {} mm.",
        "Non inviato: la lunghezza è zero o supera {} mm.",
        "未送信：長さがゼロか、{} mm を超えています。",
        "未发送：长度为零或超过 {} mm。",
        "Não enviado: o comprimento é zero ou ultrapassa {} mm.",
    ],
    RefTooHot => [
        "Not sent: more than the limit of {} °C.",
        "No enviado: pasa del límite de {} °C.",
        "Nicht gesendet: über der Grenze von {} °C.",
        "Non envoyé : au-delà de la limite de {} °C.",
        "Non inviato: oltre il limite di {} °C.",
        "未送信：上限 {} °C を超えています。",
        "未发送：超过上限 {} °C。",
        "Não enviado: ultrapassa o limite de {} °C.",
    ],
    RefTooCold => [
        "Not sent: the nozzle is below {} °C.",
        "No enviado: la boquilla está por debajo de {} °C.",
        "Nicht gesendet: Die Düse ist kälter als {} °C.",
        "Non envoyé : la buse est sous {} °C.",
        "Non inviato: l'ugello è sotto {} °C.",
        "未送信：ノズルが {} °C 未満です。",
        "未发送：喷嘴低于 {} °C。",
        "Não enviado: o bico está abaixo de {} °C.",
    ],
    RefBadFan => [
        "Not sent: the fan goes from 0 to 100 %.",
        "No enviado: el ventilador va de 0 a 100 %.",
        "Nicht gesendet: Der Lüfter geht von 0 bis 100 %.",
        "Non envoyé : le ventilateur va de 0 à 100 %.",
        "Non inviato: la ventola va da 0 a 100 %.",
        "未送信：ファンは 0～100 % です。",
        "未发送：风扇范围为 0 至 100 %。",
        "Não enviado: a ventoinha vai de 0 a 100 %.",
    ],
    RefBadFile => [
        "Not sent: write the path of a .gcode file of the printer, like /cache/part.gcode.",
        "No enviado: escriba la ruta de un archivo .gcode de la impresora, como /cache/pieza.gcode.",
        "Nicht gesendet: Geben Sie den Pfad einer .gcode-Datei des Druckers an, z. B. /cache/teil.gcode.",
        "Non envoyé : saisissez le chemin d'un fichier .gcode de l'imprimante, par exemple /cache/piece.gcode.",
        "Non inviato: scriva il percorso di un file .gcode della stampante, come /cache/pezzo.gcode.",
        "未送信：プリンター内の .gcode ファイルのパスを入力してください（例：/cache/part.gcode）。",
        "未发送：请填写打印机上 .gcode 文件的路径，例如 /cache/part.gcode。",
        "Não enviado: escreva o caminho de um ficheiro .gcode da impressora, como /cache/peca.gcode.",
    ],
    RefTooBig => [
        "Not sent: the file is bigger than the limit of {} MB (bambu_max_upload_mb).",
        "No enviado: el archivo supera el límite de {} MB (bambu_max_upload_mb).",
        "Nicht gesendet: Die Datei ist größer als das Limit von {} MB (bambu_max_upload_mb).",
        "Non envoyé : le fichier dépasse la limite de {} Mo (bambu_max_upload_mb).",
        "Non inviato: il file supera il limite di {} MB (bambu_max_upload_mb).",
        "未送信：ファイルが上限の {} MB を超えています（bambu_max_upload_mb）。",
        "未发送：文件超过 {} MB 的上限（bambu_max_upload_mb）。",
        "Não enviado: o ficheiro excede o limite de {} MB (bambu_max_upload_mb).",
    ],
    RefBadUpload => [
        "Not sent: the file must be a .3mf project or a .gcode file with a plain name (letters, digits, spaces and . _ - ( ) + ,), not empty, and a .3mf must be a real project.",
        "No enviado: el archivo debe ser un proyecto .3mf o un archivo .gcode con un nombre sencillo (letras, cifras, espacios y . _ - ( ) + ,), no vacío, y un .3mf debe ser un proyecto de verdad.",
        "Nicht gesendet: Die Datei muss ein .3mf-Projekt oder eine .gcode-Datei mit einfachem Namen sein (Buchstaben, Ziffern, Leerzeichen und . _ - ( ) + ,), nicht leer, und eine .3mf muss ein echtes Projekt sein.",
        "Non envoyé : le fichier doit être un projet .3mf ou un fichier .gcode au nom simple (lettres, chiffres, espaces et . _ - ( ) + ,), non vide, et un .3mf doit être un vrai projet.",
        "Non inviato: il file deve essere un progetto .3mf o un file .gcode con un nome semplice (lettere, cifre, spazi e . _ - ( ) + ,), non vuoto, e un .3mf deve essere un vero progetto.",
        "未送信：ファイルは、単純な名前（英数字、空白、. _ - ( ) + ,）の .3mf プロジェクトまたは .gcode ファイルで、空でなく、.3mf は実際のプロジェクトである必要があります。",
        "未发送：文件必须是名称简单（字母、数字、空格及 . _ - ( ) + ,）的 .3mf 项目或 .gcode 文件，不能为空，且 .3mf 必须是真正的项目。",
        "Não enviado: o ficheiro tem de ser um projeto .3mf ou um ficheiro .gcode com um nome simples (letras, algarismos, espaços e . _ - ( ) + ,), não vazio, e um .3mf tem de ser um projeto verdadeiro.",
    ],
    RefBadProject => [
        "Not sent: write the name of a .3mf project that is on the printer, like part.3mf, and a plate from 1 to 64.",
        "No enviado: escriba el nombre de un proyecto .3mf que esté en la impresora, como pieza.3mf, y una placa del 1 al 64.",
        "Nicht gesendet: Geben Sie den Namen eines .3mf-Projekts auf dem Drucker an, z. B. teil.3mf, und eine Platte von 1 bis 64.",
        "Non envoyé : saisissez le nom d'un projet .3mf présent sur l'imprimante, par exemple piece.3mf, et une plaque de 1 à 64.",
        "Non inviato: scriva il nome di un progetto .3mf presente sulla stampante, come pezzo.3mf, e un piatto da 1 a 64.",
        "未送信：プリンター内の .3mf プロジェクト名（例：part.3mf）と、1～64 のプレート番号を入力してください。",
        "未发送：请填写打印机上 .3mf 项目的名称（例如 part.3mf）和 1 至 64 的盘号。",
        "Não enviado: escreva o nome de um projeto .3mf que esteja na impressora, como peca.3mf, e uma placa de 1 a 64.",
    ],
    UploadDone => [
        "Uploaded {} ({} bytes). The printer said the transfer is complete.",
        "Subido {} ({} bytes). La impresora dijo que la transferencia está completa.",
        "Hochgeladen: {} ({} Bytes). Der Drucker meldet die Übertragung als abgeschlossen.",
        "Téléversé : {} ({} octets). L'imprimante indique que le transfert est terminé.",
        "Caricato: {} ({} byte). La stampante ha detto che il trasferimento è completo.",
        "アップロードしました：{}（{} バイト）。プリンターは転送完了と応答しました。",
        "已上传：{}（{} 字节）。打印机回复传输已完成。",
        "Carregado: {} ({} bytes). A impressora disse que a transferência está completa.",
    ],
    UploadFailed => [
        "The upload failed [{}]: {}",
        "La subida ha fallado [{}]: {}",
        "Der Upload ist fehlgeschlagen [{}]: {}",
        "Le téléversement a échoué [{}] : {}",
        "Il caricamento non è riuscito [{}]: {}",
        "アップロードに失敗しました [{}]：{}",
        "上传失败 [{}]：{}",
        "O carregamento falhou [{}]: {}",
    ],
    NeedsYesUpload => [
        "Not uploaded: writing \"{}\" to the printer needs your yes. Add --yes to confirm it.",
        "No subido: escribir «{}» en la impresora necesita su confirmación. Añada --yes para confirmarlo.",
        "Nicht hochgeladen: Das Schreiben von „{}“ auf den Drucker braucht Ihre Bestätigung. Zum Bestätigen --yes anfügen.",
        "Non téléversé : l'écriture de « {} » sur l'imprimante demande votre accord. Ajoutez --yes pour confirmer.",
        "Non caricato: scrivere «{}» sulla stampante richiede il suo consenso. Aggiunga --yes per confermare.",
        "アップロードしていません：「{}」をプリンターに書き込むには確認が必要です。確認するには --yes を追加してください。",
        "未上传：向打印机写入“{}”需要您的确认。请添加 --yes 确认。",
        "Não carregado: escrever «{}» na impressora precisa da sua confirmação. Acrescente --yes para confirmar.",
    ],
    CameraSaved => ["Picture saved: {}", "Imagen guardada: {}", "Bild gespeichert: {}", "Image enregistrée : {}", "Immagine salvata: {}", "画像を保存しました：{}", "已保存图像：{}", "Imagem guardada: {}"],
    CameraFailed => [
        "The camera could not be read [{}]: {}",
        "No se ha podido leer la cámara [{}]: {}",
        "Die Kamera konnte nicht gelesen werden [{}]: {}",
        "La caméra n'a pas pu être lue [{}] : {}",
        "Non è stato possibile leggere la telecamera [{}]: {}",
        "カメラを読み取れませんでした [{}]：{}",
        "无法读取摄像头 [{}]：{}",
        "Não foi possível ler a câmara [{}]: {}",
    ],
    AllowUpload => ["Upload files", "Subir archivos", "Dateien hochladen", "Téléverser des fichiers", "Carica file", "ファイルのアップロード", "上传文件", "Carregar ficheiros"],
    StartProject => ["Start project", "Iniciar proyecto", "Projekt starten", "Lancer le projet", "Avvia progetto", "プロジェクトを開始", "开始项目", "Iniciar projeto"],
    ProjectOnPrinter => ["Project (.3mf) on the printer", "Proyecto (.3mf) en la impresora", "Projekt (.3mf) auf dem Drucker", "Projet (.3mf) sur l'imprimante", "Progetto (.3mf) sulla stampante", "プリンター内のプロジェクト（.3mf）", "打印机上的项目（.3mf）", "Projeto (.3mf) na impressora"],
    Plate => ["Plate", "Placa", "Platte", "Plaque", "Piatto", "プレート", "盘", "Placa"],
    Connecting => ["Connecting...", "Conectando...", "Verbinden...", "Connexion...", "Connessione...", "接続中...", "正在连接...", "A ligar..."],
    Connected => ["Connected", "Conectado", "Verbunden", "Connecté", "Connesso", "接続済み", "已连接", "Ligado"],
    Waiting => ["No answer, trying again", "Sin respuesta, reintentando", "Keine Antwort, neuer Versuch", "Pas de réponse, nouvel essai", "Nessuna risposta, nuovo tentativo", "応答なし、再試行します", "无响应，正在重试", "Sem resposta, a tentar de novo"],
    Disconnected => ["Not connected", "Sin conexión", "Nicht verbunden", "Non connecté", "Non connesso", "未接続", "未连接", "Sem ligação"],
    Connect => ["Connect", "Conectar", "Verbinden", "Connecter", "Connetti", "接続", "连接", "Ligar"],
    Disconnect => ["Disconnect", "Desconectar", "Trennen", "Déconnecter", "Disconnetti", "切断", "断开", "Desligar"],
    DirectOn => ["Allow the direct link", "Permitir el enlace directo", "Direkte Verbindung erlauben", "Autoriser la liaison directe", "Consenti il collegamento diretto", "直接接続を許可", "允许直接连接", "Permitir a ligação direta"],
    Address => ["Address", "Dirección", "Adresse", "Adresse", "Indirizzo", "アドレス", "地址", "Endereço"],
    Serial => ["Serial number", "Número de serie", "Seriennummer", "Numéro de série", "Numero di serie", "シリアル番号", "序列号", "Número de série"],
    AccessCode => ["Access code", "Código de acceso", "Zugangscode", "Code d'accès", "Codice di accesso", "アクセスコード", "访问码", "Código de acesso"],
    Fingerprint => ["Certificate fingerprint", "Huella del certificado", "Fingerabdruck des Zertifikats", "Empreinte du certificat", "Impronta del certificato", "証明書のフィンガープリント", "证书指纹", "Impressão digital do certificado"],
    RememberCert => [
        "Remember the certificate at the first connection",
        "Recordar el certificado en la primera conexión",
        "Zertifikat bei der ersten Verbindung merken",
        "Mémoriser le certificat à la première connexion",
        "Memorizza il certificato alla prima connessione",
        "初回接続時に証明書を記憶する",
        "首次连接时记住证书",
        "Memorizar o certificado na primeira ligação",
    ],
    RememberRisk => [
        "The first connection checks nothing: whoever answers then is remembered.",
        "La primera conexión no comprueba nada: queda recordado quien responda.",
        "Die erste Verbindung prüft nichts: Gemerkt wird, wer dann antwortet.",
        "La première connexion ne vérifie rien : celui qui répond est mémorisé.",
        "La prima connessione non controlla nulla: viene memorizzato chi risponde.",
        "初回接続では何も確認しません。その時に応答した相手が記憶されます。",
        "首次连接不做任何校验：届时回应者即被记住。",
        "A primeira ligação não verifica nada: fica memorizado quem responder.",
    ],
    StoreCode => ["Store the code", "Guardar el código", "Code speichern", "Enregistrer le code", "Salva il codice", "コードを保存", "保存访问码", "Guardar o código"],
    ForgetCode => ["Forget the code", "Olvidar el código", "Code löschen", "Oublier le code", "Dimentica il codice", "コードを削除", "删除访问码", "Esquecer o código"],
    ForgetCert => ["Forget the certificate", "Olvidar el certificado", "Zertifikat vergessen", "Oublier le certificat", "Dimentica il certificato", "証明書を削除", "删除证书", "Esquecer o certificado"],
    CodeIsKept => ["A code is kept", "Hay un código guardado", "Ein Code ist gespeichert", "Un code est enregistré", "C'è un codice salvato", "コードは保存済み", "已保存访问码", "Há um código guardado"],
    SwitchesTitle => ["Orders allowed", "Órdenes permitidas", "Erlaubte Befehle", "Ordres autorisés", "Comandi consentiti", "許可する命令", "允许的指令", "Ordens permitidas"],
    AllowHeat => ["Heat and fan", "Calentar y ventilador", "Heizen und Lüfter", "Chauffe et ventilateur", "Riscaldamento e ventola", "加熱とファン", "加热和风扇", "Aquecimento e ventoinha"],
    AllowMotion => ["Movement", "Movimiento", "Bewegung", "Mouvement", "Movimento", "移動", "运动", "Movimento"],
    AllowExtrusion => ["Extrusion", "Extrusión", "Extrusion", "Extrusion", "Estrusione", "押し出し", "挤出", "Extrusão"],
    AllowStart => ["Start and resume jobs", "Iniciar y reanudar trabajos", "Aufträge starten und fortsetzen", "Démarrer et reprendre des travaux", "Avvia e riprendi i lavori", "ジョブの開始と再開", "开始和继续任务", "Iniciar e retomar trabalhos"],
    Orders => ["Orders", "Órdenes", "Befehle", "Ordres", "Comandi", "命令", "指令", "Ordens"],
    Stop => ["Stop", "Parar", "Stopp", "Arrêter", "Ferma", "停止", "停止", "Parar"],
    Pause => ["Pause", "Pausar", "Pause", "Pause", "Pausa", "一時停止", "暂停", "Pausar"],
    Resume => ["Resume", "Reanudar", "Fortsetzen", "Reprendre", "Riprendi", "再開", "继续", "Retomar"],
    LightOnOrder => ["Light on", "Encender luz", "Licht an", "Allumer", "Accendi luce", "ライト点灯", "开灯", "Acender luz"],
    LightOffOrder => ["Light off", "Apagar luz", "Licht aus", "Éteindre", "Spegni luce", "ライト消灯", "关灯", "Apagar luz"],
    Home => ["Home", "Origen", "Referenzfahrt", "Origine", "Origine", "原点復帰", "回原点", "Origem"],
    Extrude => ["Extrude", "Extruir", "Extrudieren", "Extruder", "Estrudi", "押し出す", "挤出", "Extrudir"],
    Retract => ["Retract", "Retraer", "Zurückziehen", "Rétracter", "Ritrai", "引き戻す", "回抽", "Retrair"],
    SetNozzle => ["Set nozzle", "Fijar boquilla", "Düse setzen", "Régler la buse", "Imposta ugello", "ノズル設定", "设置喷嘴", "Definir bico"],
    SetBed => ["Set bed", "Fijar cama", "Bett setzen", "Régler le plateau", "Imposta piano", "ベッド設定", "设置热床", "Definir mesa"],
    SetFan => ["Set fan", "Fijar ventilador", "Lüfter setzen", "Régler la ventilation", "Imposta ventola", "ファン設定", "设置风扇", "Definir ventoinha"],
    StartFile => ["Start file", "Iniciar archivo", "Datei starten", "Lancer le fichier", "Avvia file", "ファイルを開始", "开始打印文件", "Iniciar ficheiro"],
    FileOnPrinter => ["File on the printer", "Archivo en la impresora", "Datei auf dem Drucker", "Fichier sur l'imprimante", "File sulla stampante", "プリンター内のファイル", "打印机上的文件", "Ficheiro na impressora"],
    ConfirmTitle => ["Send this order to the printer?", "¿Enviar esta orden a la impresora?", "Diesen Befehl an den Drucker senden?", "Envoyer cet ordre à l'imprimante ?", "Inviare questo comando alla stampante?", "この命令をプリンターに送信しますか？", "向打印机发送此指令？", "Enviar esta ordem para a impressora?"],
    ConfirmCare => [
        "Check that nobody is touching the printer and that the bed is clear.",
        "Compruebe que nadie esté tocando la impresora y que la cama esté despejada.",
        "Prüfen Sie, dass niemand den Drucker berührt und das Druckbett frei ist.",
        "Vérifiez que personne ne touche l'imprimante et que le plateau est libre.",
        "Controlli che nessuno stia toccando la stampante e che il piano sia libero.",
        "誰もプリンターに触れていないこと、ベッドに何もないことを確認してください。",
        "请确认无人触碰打印机且热床上没有杂物。",
        "Confirme que ninguém está a tocar na impressora e que a mesa está livre.",
    ],
    Send => ["Send", "Enviar", "Senden", "Envoyer", "Invia", "送信", "发送", "Enviar"],
    Cancel => ["Cancel", "Cancelar", "Abbrechen", "Annuler", "Annulla", "キャンセル", "取消", "Cancelar"],
    UploadTitle => ["Upload a file", "Subir un archivo", "Datei hochladen", "Téléverser un fichier", "Carica un file", "ファイルをアップロード", "上传文件", "Carregar um ficheiro"],
    UploadPathLabel => ["File on this computer (.3mf or .gcode)", "Archivo de este ordenador (.3mf o .gcode)", "Datei auf diesem Computer (.3mf oder .gcode)", "Fichier de cet ordinateur (.3mf ou .gcode)", "File di questo computer (.3mf o .gcode)", "このコンピューターのファイル（.3mf または .gcode）", "本机文件（.3mf 或 .gcode）", "Ficheiro deste computador (.3mf ou .gcode)"],
    UploadButton => ["Upload", "Subir", "Hochladen", "Téléverser", "Carica", "アップロード", "上传", "Carregar"],
    UploadAsk => ["Upload \"{}\" to the printer? A file there with the same name is written over.", "¿Subir «{}» a la impresora? Un archivo con el mismo nombre se sobrescribe.", "„{}“ auf den Drucker hochladen? Eine gleichnamige Datei dort wird überschrieben.", "Téléverser « {} » sur l'imprimante ? Un fichier du même nom y est écrasé.", "Caricare «{}» sulla stampante? Un file con lo stesso nome viene sovrascritto.", "「{}」をプリンターにアップロードしますか？同じ名前のファイルは上書きされます。", "将“{}”上传到打印机？同名文件会被覆盖。", "Carregar «{}» na impressora? Um ficheiro com o mesmo nome é substituído."],
    Uploading => ["Uploading...", "Subiendo...", "Wird hochgeladen...", "Téléversement...", "Caricamento in corso...", "アップロード中...", "正在上传...", "A carregar..."],
    PlatesWithGcode => ["Plates with G-code: {}", "Placas con G-code: {}", "Platten mit G-Code: {}", "Plaques avec G-code : {}", "Piatti con G-code: {}", "G-code のあるプレート：{}", "带 G-code 的盘：{}", "Placas com G-code: {}"],
    NoPlateGcode => ["This package has no G-code of a plate, so it cannot be started.", "Este paquete no tiene G-code de ninguna placa, así que no se puede iniciar.", "Dieses Paket enthält keinen G-Code einer Platte und kann nicht gestartet werden.", "Ce paquet ne contient le G-code d'aucune plaque : il ne peut pas être lancé.", "Questo pacchetto non contiene il G-code di nessun piatto e non può essere avviato.", "このパッケージにはプレートの G-code がないため、開始できません。", "此文件包不含任何盘的 G-code，无法开始打印。", "Este pacote não tem G-code de nenhuma placa, por isso não pode ser iniciado."],
    CameraTitle => ["Camera", "Cámara", "Kamera", "Caméra", "Telecamera", "カメラ", "摄像头", "Câmara"],
    TakePicture => ["Take a picture", "Tomar una imagen", "Bild aufnehmen", "Prendre une image", "Scatta un'immagine", "画像を撮影", "拍摄图像", "Tirar uma imagem"],
    TakingPicture => ["Reading the camera...", "Leyendo la cámara...", "Kamera wird gelesen...", "Lecture de la caméra...", "Lettura della telecamera...", "カメラを読み取り中...", "正在读取摄像头...", "A ler a câmara..."],
    PictureUnreadable => ["The picture could not be shown: {}", "No se ha podido mostrar la imagen: {}", "Das Bild konnte nicht angezeigt werden: {}", "L'image n'a pas pu être affichée : {}", "Non è stato possibile mostrare l'immagine: {}", "画像を表示できませんでした：{}", "无法显示图像：{}", "Não foi possível mostrar a imagem: {}"],
    SourcePrinter => ["the printer, direct link", "la impresora, enlace directo", "der Drucker, direkte Verbindung", "l'imprimante, liaison directe", "la stampante, collegamento diretto", "プリンター（直接接続）", "打印机（直接连接）", "a impressora, ligação direta"],
}

impl D {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_of_the_direct_link_has_eight_texts_with_the_same_places() {
        for &w in D::ALL {
            let places = w.tr(Lang::En).matches("{}").count();
            for l in [
                Lang::En,
                Lang::Es,
                Lang::De,
                Lang::Fr,
                Lang::It,
                Lang::Ja,
                Lang::Zh,
                Lang::Pt,
            ] {
                assert!(!w.tr(l).trim().is_empty(), "{w:?} {l:?}");
                assert_eq!(w.tr(l).matches("{}").count(), places, "{w:?} {l:?}");
            }
        }
        // the Portuguese of Portugal
        for &w in D::ALL {
            let pt = w.tr(Lang::Pt).to_lowercase();
            for brazil in ["arquivo", "tela", "usuário", "salvar"] {
                assert!(
                    !pt.split(|c: char| !c.is_alphabetic()).any(|t| t == brazil),
                    "{w:?}: {brazil}"
                );
            }
        }
    }
}
