<!-- =============================================================================
EH3D-PHOENIX-3DP
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_PHOENIX_3DP_BANNER.svg" alt="EH3D-PHOENIX-3DP banner" width="100%">
</p>

# <img src="images/brand/icon-64.png" alt="" width="40" height="40" align="absmiddle"> EH3D-PHOENIX-3DP
<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | <a href="README_deu.md">🇩🇪 Deutsch</a> | <a href="README_zho.md">🇨🇳 中文</a> | 🇯🇵 <b>日本語</b> | <a href="README_por.md">🇵🇹 Português</a></p>

### 3D プリントの準備と送信：モデル、プリンター プロファイル、安全な G コード、プリンターおよび EH3D サーバーとの接続

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.3-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
  <img src="https://img.shields.io/badge/Tests-1861-4CAF50.svg" alt="Tests">
</p>

---

**正直さの確認 - 現在実際に動くもの：** 9 つのライブラリと、コマンドライン プログラム（`phoenix-3dp`）からなる Rust ワークスペースで、コンピューター上で動くテストが 1861 本あります。STL・OBJ・3MF のモデルを読み込んで検査し、公開情報から作った 120 件のプリンター プロファイル（実機で試したものはありません）を持ち、Marlin・Klipper・RepRapFirmware・Bambu の方言の G コードを、値を切り詰めずに拒否する温度上限付きで書き出し、Moonraker と OctoPrint のプリンターおよび EH3D サーバーを操作しますが、相手はシミュレーター（メモリ上と、このコンピューターのソケット）だけです。閉じたモデルを平らな層に切り、外周・直線インフィル・ソリッド スキンを作る最初の最小限のスライサーがあります（グリッドとジャイロイドのインフィル、ブリッジ、簡易サポート、シーム、可変幅、移動時の持ち上げ、スカート・ブリム・ラフト、花瓶モード、短い層の減速、移動量に応じたリトラクト、加速度を考慮した時間の見積もりがあり、高さで分ける複数素材（パージタワー付き）、上面のアイロニング、プレッシャーアドバンス、形に沿って高さが変わるレイヤー、象の足を抑えるために内側へ寄せた最初のレイヤー、流量の上限はありますが、色の塗り分けはまだありません）。ウィンドウ（スイートのドッキング枠、5 つのワークスペース、`--features gui` でビルド）は、人が画面で確認したことがなく、実際のプリンターでは何も動かしていません。

---

> **安全性の状況：** このプログラムは単独で機械を制御せず、安全装置でもありません。出力は、プリンターで何かを実行する前に人が確認してください。ここにあるものは実際のハードウェアでは動かしていません。

> **第三者の名称：** プリンターのメーカー名、機種名、プロトコル名（Bambu Lab、Prusa、Creality、Klipper、Moonraker、OctoPrint、Marlin など）はそれぞれの所有者のものであり、どの機械やプロトコルを指すかを示すためだけに使っています。このプログラムはそれらによる製作・承認・後援を受けていません。公開されている文書と事実から書かれており、他のスライサーのコード、文言、アイコン、プロファイル ファイルは使っていません。名称、画像、文言は独自のものです。


## 📋 ひと目で

| | |
|---|---|
| バージョン | `0.2.3` |
| 成熟度 | 機能する |
| テスト | 1861 |
| 技術スタック | Rust |
| 実機での動作 | 未試験：ここにあるものはプリンターでは一度も動かしておらず、Bambu Lab A1 や P1S でも試していません。 |

**移動先：** [概要](#-概要) · [アーキテクチャ](#-アーキテクチャ) · [クイックスタート](#-クイックスタート) · [テスト](#-テスト) · [構成](#-リポジトリの構成) · [関連](#-関連プロジェクト)

## 🚦 プロジェクトの状況

各行はこのリポジトリの一部分で、信号は今日どこまで進んでいるかを示します。計画ではなく、リポジトリが示せるもの（テスト、ビルド、実行）に基づいて書かれています。

🟢 完了・検証済み · 🟡 動作する（既知の制限あり） · 🟠 一部のみ、または未検証 · 🔴 未実装または動作しない

| 領域 | 状態 | ここでの意味 |
|---|---|---|
| コア | 🟡 | ナノメートル単位の長さ、メッシュとその検査、読み込みの上限、小さな JSON リーダー、決して表示されない秘密値。通常の入力と壊れた入力でコンピューター上でテスト済みです。 |
| モデルとファイル | 🟡 | STL（テキストとバイナリ）、OBJ、基本的な 3MF を、サイズ上限と、見つけたものを示す拒否付きで読み込みます。独自の 3MF パッケージ、バイナリ STL、OBJ、G コード ファイルを書き出します。他のプログラムの 3MF プロジェクトからはオブジェクト、プレート、いくつかの設定を読み取ります（読み取り専用）。ファズ テストで確認済みで、他のプログラムの実ファイルのコレクションでは確認していません。 |
| プリンター プロファイル | 🟠 | 公開情報から作った 120 モデル（造形範囲、ノズル、方言、接続方法、最初の 46 機種はメーカー公称の上限（Bambu Lab A1 と P1S を含む）、残りはプログラムの安全側の上限で、各プロファイルがそのどちらかを示します。スイートの印刷材料データベースのフィラメント（477 種、汎用プロファイルとメーカーが公開しているもの）をプリンターとノズルに照らして検査し、同じデータベースのレジン 7 種を持ち、プロファイルの編集では何が変わったかを示します）。実機で試したものはないので、すべて `verified = false` です。 |
| G コード | 🟡 | 4 つの方言それぞれの書き出し（安全な開始と終了付き）。上限を超える温度は拒否され、何も書かれません。チェッカーはプログラム内で上限を超える行を見つけます。プリンターでは一度も実行していません。 |
| プリンター ドライバー | 🟠 | Moonraker と OctoPrint はトランスポート経由で、各プロトコルのシミュレーターのみで試験。LAN モードの Bambu Lab プリンターへの直接接続（固定した証明書への TLS 上の MQTT、初期状態はオフ）は状態を読み取り命令を送信しますが、同じコンピューター上の模擬プリンターのみで試験。同じ 5 つのパネルは架空のプリンターや記録ファイル（`bambu-state`）も表示します。実機のプリンターを読み取ったことも命令したこともありません。 |
| サーバー接続 | 🟠 | 接続の設定と、スイート共通のクライアント（ログイン、更新、再試行、8 言語のエラー）の上に載せたサーバーのプリンター プラグイン用クライアント。メモリ上のサーバーに対して試しました。実際のサーバーに対しては試していません。 |
| スライサー | 🟡 | 閉じたメッシュの平らな層、外周、直線・グリッド・ジャイロイドのインフィル、ソリッド スキン、ブリッジ、簡易サポート、シーム、可変幅、方言ごとの G コード、データとしての層ごとのプレビューと、加速度を考慮した時間の見積もり。固定シードの形状に対する性質テストで確認済み（積層される樹脂量は部品の体積に等しく、ベッドの外に出ず、どの温度も上限を超えません）。実際のプリンターで印刷したことはありません。 |
| コマンドライン | 🟡 | `phoenix-3dp`（`printers`、`info`、`check-profile`、`convert`、`filaments`、`resins`、`slice`、`project`、`version`）はライブラリの関数を実行して結果を表示します。エラーはすべてメッセージと 0 以外の終了コードで返ります。 |
| テスト | 🟡 | 1861 本のテストが通ります（`cargo test --workspace` + `cargo test --features gui`）。通常のケース、境界ケース、壊れた入力を含み、乱数を使う箇所は固定シードです。 |
| セキュリティ | 🟡 | 安全な Rust のみ（`forbid(unsafe_code)`）。上限は拒否であり切り詰めではありません。トークンは決して表示されず、渡されたファイルでパニックしません。独立したレビューは受けていません。 |
| ウィンドウ | 🟠 | `--features gui` でスイートのドッキング枠として書かれており、5 つのワークスペース（準備・確認・実行・設定・コンパクト）のパネルは取り外し、戻し、移動、タブ化、フロート、折りたたみができ、メニューバーもあります：フィルター付きのプリンターとフィラメントの一覧、スライダー付きの層ごとのプラン、確認が必要な開始を備えたサーバーのキュー、非常停止、変更できるショートカット、画像モード（`--shot`）、部品を陰影付きの立体で表示するベッドの 3D ビュー、自動の向き決めと整列を備えた部品パネル、見積もり付きのバックグラウンドスライス、編集できる温度上限、ダークとライトの外観。配置は設定ファイルに保存されます。ロジックは画面なしでテスト済みで、README にはプログラム自身が仮想画面で撮影したウィンドウの写真と、モデルから作ったワークスペースの図があります。実際の画面でウィンドウを使った人はいません。メニューバーの下に 4 つのビューを持つリボンがあり、停止が常に先頭です。 |
| 実機 | 🔴 | 未試験：ここにあるものはプリンターでは一度も動かしておらず、Bambu Lab A1 や P1S でも試していません。 |
| ドキュメント | 🟡 | 8 言語の README、変更履歴、`docs/` フォルダー（アーキテクチャ、ロードマップ、未実装の内容、サーバー）、そして `docs/` から描かれる 2 枚の図。 |

## 🎯 概要

* **考え方：** PHOENIX-3DP は PHOENIX ファミリーの 3D プリント用プログラムです。EH3D サーバーとそのクライアントがスイートの中心であり、このプログラムはサーバーの一つのクライアントです。プリンターに直接話しかけるスタンドアロン モードは、既定ではオフのオプションです。
* **モデル**（`p3dp-formats`）：STL（テキストとバイナリ）、OBJ、基本的な 3MF を、サイズ、三角形の数、ZIP パッケージの内容に上限を設けて読み込みます。読めないものは、見つけたものの名前を添えて拒否します。バイナリ STL、OBJ、独自の 3MF パッケージ、G コード ファイルを書き出します。他のプログラムが 3MF として保存したプロジェクトは、オブジェクト、プレート、いくつかの設定を読み取り専用で読み込みます（悪意あるパッケージに対する上限付き）。
* **プロファイル**（`p3dp-profiles`）：FDM と光造形を含む 120 機種のカタログで、公開情報から作られています。造形範囲、ノズル、方言、接続方法、マルチマテリアル方式、最高温度（最初の 46 機種はメーカー公称、残りはプログラムの安全側の上限で、各プロファイルがどちらかを示します）を持ちます。フィラメント（477 種：`generic-pla` のような従来の識別子をそのまま使える汎用プロファイルと、メーカーが公開しているもの）はスイートの印刷材料データベース（`eh3d-printmaterials`）から読み込まれ、メーカー・材質・名前で検索でき、プリンターとノズルに照らして検査され、合わない組み合わせは理由を添えて拒否されます。同じデータベースの汎用レジン 7 種（標準、水洗い、強靭、柔軟、鋳造用、クリア、高精細）は、種類ごとの露光とリフトを出発点として持ちます。プロファイルはコマンドラインから編集でき、結果は全体として検査され、編集したプロファイルは `verified` ではなくなり、メーカー公称を超えて引き上げた温度上限（Bambu Lab A1 mini のベッド 80 C を手動で 100 C に）は許可され、その旨が表示されます。各プロファイルは実機で試したかどうかを示しますが、試したものはありません。
* **スイートのプリンターと自分のファイル：** `machines` と `machine` は EH3D-COMMON のプリンターカタログ（Bambu Lab A1、P1P、P1S、Creality 3 機種、Artillery 2 機種）を、各数値のメーカーページと出発点のフィラメント・プロセスとともに表示します。これらの機種ではカタログの数値が表より優先され、Artillery の 2 機種が追加されるため、プログラムは 122 機種を扱います。`import` は 3MF プロジェクトや自分の JSON・INI プロファイルの設定を取り込み、適用した・適用しなかった・使わない・読まなかったキーをすべて示します。使わないキーの値は表示しません。プリンターには何も送信しません。
* **機体の上限を守ります：** `slice` はノズルに合わせた `--process draft|standard|fine|strong` を受け付け、メーカー公称の最大速度・最大加速度・最大流量を守ります（超える速度は削らずに名前を挙げて拒否し、流量は線を細くせず遅くします）。`--start-gcode` と `--end-gcode` で自分の開始・終了 G-code を追加でき、温度と造形範囲に対して 1 行ずつ確認します。`fit` はスライスせずに、ブリムやラフトを含めて部品が収まるか（回転した場合も）、上限を超えるもの、メーカーのページで未確認のものを示します。いずれも実機では試していません。
* **G コード**（`p3dp-gcode`）：Marlin、Klipper、RepRapFirmware、Bambu 用の書き出し。それぞれ安全なヘッダー・開始・終了を持ち、許可されない温度や動きは切り詰めず拒否します。チェッカーは任意のプログラムを読み、機種の上限を超える行を見つけます。
* **接続**（`p3dp-link`）：ドライバーのトレイト、正規化された状態（15 の状態、温度、ジョブ、警告）、コマンドの一覧。Moonraker と OctoPrint はトランスポート上に実装し（標準ライブラリだけで書いた素の HTTP で、時間とサイズの上限付き、このコンピューターのソケットで試験）、各プロトコルのメモリ上シミュレーターでテストしています。Bambu LAN には独自の直接接続（`p3dp-tls`、初期状態はオフ）もあります。さらに、FTP over TLS で `.3mf` または `.gcode` をプリンターへアップロードし（初期状態はオフ、毎回確認、ジョブ実行中は拒否、サイズと時間に上限あり）、プリンター上のプロジェクトを開始し、そのカメラを読み取れます。シミュレーターでのみ試験しています。
* **サーバー**（`p3dp-server-bridge`）：設定 `server_address`、`server_token`、`server_machine`、`server_timeout_s`、`server_retries`、`server_mdns`、およびスイート共通のクライアント（`eh3d-serverclient`）の上に載せた、サーバーの `printer3d` プラグイン用クライアント。ジョブはキューに入って人が開始するのを待ち、温度上限は何かを送る前に確認され、停止も備えています。メモリ上のサーバーでテストしています。
* **スライサー**（`p3dp-slicer`）：閉じたメッシュの平らな層、外周、ソリッド スキン付きの直線・グリッド・ジャイロイドのインフィル、ブリッジ、簡易サポート、シーム、可変幅、移動時の持ち上げ、上面のアイロニング、プレッシャーアドバンス、形に沿って高さが変わるレイヤー、象の足を抑える最初のレイヤー、流量の上限、高さで分ける複数素材（パージタワー付き）、プログラムの書き出し機能を通した各方言の G コード、データとしての層ごとのプレビューと、加速度を考慮した時間の見積もり。ベッドに収まらないもの、温度上限を超えるもの、閉じていないメッシュは、切り詰めずに拒否します。
* **ビューアー**（`p3dp-viewer`）：グラフィックスのコードを含まない 3D ビューアーのモデル。遠近法の周回カメラ、ベッド上でのクリックと範囲選択、層の範囲、グラフィックスカード向けのプランの線を備えます。wgpu による描画はウィンドウと一緒にビルドされ（`--features gui`）、`canvas = wgpu` で使います（既定はオフ）。画面ではまだ試していません。
* **その他のファイル：** バイナリ G コード（`bgcode`）と公開仕様のレジン層パッケージ（`.sl1`）はヘッダーだけを読み、露光時間の見積もりを出します。レジン プリンターのバイナリ ファイル（`.goo`、およびバージョン 2 の `.cbddlp` と `.ctb`）は、各形式の公開されている仕様に従い厳しい上限を設けて読み取ります。ヘッダー、ピクセルの大きさ、層と露光時間を読み、その前に各層の連長を数え、仕様にあるチェックサムまたは暗号を適用します。バージョン 3 の `.ctb` も、鍵の有無にかかわらず同じ方法で読みますが、実際のファイルでは未検証で、その旨を表示します。バージョン 4・5 の `.ctb`、`.photon`、`.pwmx`、`.phz`、`.fdg`、`.lys` は `unsupported format (version)` または `unsupported format (type)` で拒否します。バイナリ G コードのサムネイルは一覧表示され、最大のものは取り出せます（`project FILE --thumbnail OUT`）。通常の G コードのコメントにある数値とサムネイル（使用フィラメント量、時間、積層ピッチ）も、先頭と末尾だけを同じ方法で読みます。バイナリ G コードの中の G コードはテキストに展開でき（`project FILE --extract-gcode OUT`）、`check-profile --gcode` は通常の G コードと同じように検査します。
* **未完了：** レイヤーの 3D 描画の画面での確認、色の塗り分け、Bambu 直接接続のカメラのライブ表示（ウィンドウは一度に 1 枚撮影します）、その他のトランスポート。計画は `docs/ROADMAP.md`、不足は `docs/NOT_YET.md` にあります。

## 🧩 EH3D での役割

EH3D-PHOENIX-3DP は EH3D Fabrication Suite の PHOENIX ファミリーに属する 3D プリント用プログラムです。現在はライブラリ群とコマンドラインで、ウィンドウは `--features gui` でビルドします。サーバー `eh3d-server` とそのクライアントがスイートの中心で、プリンター、キュー、権限はサーバーに置く想定です（そこでは `printer3d` プラグインが受け持ちます）。このプログラムはスイート共通の設定でサーバーと通信します。[docs/SERVER.md](docs/SERVER.md) を参照してください。

## 🏛️ アーキテクチャ

<p align="center">
  <img src="images/architecture.svg" alt="EH3D-PHOENIX-3DP のアーキテクチャ：誰が使い、何を持ち、何に依存するか" width="100%">
</p>


このリポジトリの各部分の関係：誰が使い、何を持ち、何に依存するか。図は `docs/architecture.json` から描かれ、コードと照合されます。

## 🖼️ スクリーンショット

プログラム自身の画像モードで撮影したウィンドウの写真です（`--shot --demo`、モデルとサーバーはメモリ上で作られるためプリンターには届きません）。

<p align="center">
  <img src="images/screenshots/prepare.png" alt="準備：開始プロセス、独自の開始・終了 G-code、制限された内容を含む印刷設定と、ベッド上のモデルとオブジェクト" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/preview.png" alt="プレビュー：スライスしたモデル、G-code の凡例、印刷設定、時間・フィラメント・費用・層数" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/device.png" alt="デバイス：サーバーの機械、シミュレートされた機械の状態、キュー" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/project.png" alt="プロジェクト：保存、開く、書き出し、ウィンドウの設定、キーボードショートカット" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/attachments.png" alt="添付ファイル：開いているスイートプロジェクトの添付一覧。マクロ付き文書は危険として表示され、上部バーの下にプロジェクトが表示される" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/program.png" alt="スイートプロジェクト：行数を数え、温度と移動をプリンターと照合し、機械を操作する指令を知らせ、一層を真上から描いた G コード" width="100%">
</p>

<p align="center">
  <img src="images/layouts/prepare.svg" alt="「準備」ワークスペース：上にメニューバー。左に印刷設定と材料をタブで、中央にコンソールとG-codeの上の3Dビュー、右にオブジェクトとプリンターをタブで配置。" width="100%">
</p>

<p align="center">
  <img src="images/layouts/review.svg" alt="「確認」ワークスペース：3Dビューとレイヤープレビューをタブで、右に印刷設定の上のG-code凡例。" width="100%">
</p>

<p align="center">
  <img src="images/layouts/run.svg" alt="「実行」ワークスペース：デバイス（サーバーとその機械）、機械の状態、キューを横に並べて配置。" width="100%">
</p>

<p align="center">
  <img src="images/layouts/setup.svg" alt="「設定」ワークスペース：プロジェクトとウィンドウの設定（2 番目のタブは添付ファイル）、その下にコンソール。" width="100%">
</p>

<p align="center">
  <img src="images/layouts/compact.svg" alt="「コンパクト」ワークスペース：3Dビューと印刷設定を1つのタブグループにまとめた配置。" width="100%">
</p>

各ワークスペースの初期配置を、ウィンドウのモデルから描いた図です（`cargo run --example workspace_pictures`）。メニューバーと、タブ付きのパネルのグループを示します。写真と図はワークフロー `Window pictures` で更新します。

## ✨ 機能

* **上限は拒否：** 許可されない温度や動きは、値と上限を示すエラーになり、収まるように切り詰められることはありません。書き出し、ドライバー、チェッカーのすべてがこれに従います。
* **勝手には始まらない：** サーバーのキューへの要求は `auto_start: false` で確認を求めます。生の G コードは既定でオフで、オンにしても同じ上限のもとで 1 行ずつ処理します。
* **全プロトコルで一つの状態：** 15 の正規化された状態、温度、ジョブ、警告があり、プリンター元のテキストは別に保持するので、プログラムの他の部分は一つの言語で話せます。
* **テスト用シミュレーター：** 各プロトコルに、要求に応じて障害（接続なし、タイムアウト、503）を起こせるメモリ上のシミュレーターがあり、再試行・拒否・停止をネットワークなしでテストします。
* **スライサーのようなウィンドウ：** スイートのドッキング枠に収まる 5 つのワークスペース（準備・確認・実行・設定・コンパクト）、プリンター・フィラメント・プロセスのパネル、部品を陰影付きの立体で表示するベッドの 3D ビュー、各部品の数値（配置・回転・サイズ）、自動の向き決めと整列、下部の見積もりを備えたバックグラウンドのスライス、ダークとライトの外観。パネルは取り外し、戻し、移動、タブ化、フロート、折りたたみができ、配置は設定ファイルに保存され、メニューバーにはファイル・編集・表示・ツール・ウィンドウ・ヘルプがあります。ロジックは画面なしでテスト済みですが、ウィンドウ自体は人が画面で確認したことがありません。
* **クリーンルームと独自の画像：** 公開されたプロトコル、マニュアル、事実から書かれています。他のスライサーのコード、文言、アイコン、プロファイル ファイルは使いません。試すまで各プロファイルは `verified = false` です。
* **8 言語：** プログラムの文言とドキュメントは、英語、スペイン語、ドイツ語、フランス語、イタリア語、日本語、中国語、ポルトガル（ポルトガル）語で提供されます。
* **unsafe コードなし：** すべてのクレートで `#![forbid(unsafe_code)]`。
* **モデルからプリンター用ファイルまで：** 部品はベッド上で回転・拡大縮小・複製でき、個々の設定の変更、開始プロセスの選択、独自の開始・終了 G-code の追加ができます。プリンターによる制限は理由とともに表示します。Bambu プリンターでは `.gcode.3mf` で終わる名前でパッケージ（G-code、チェックサム、画像、数値）を書き出し、`project` が検査して中身を取り出します。実機に渡したことはありません。メーカーは構成をすべては公開していません。
* **添付ファイル付きのスイートプロジェクト（`.eh3d`）：** スイートの各プログラム用ブランチを持つ 1 つのファイルで、このプログラムは `3dp/` だけを書き込みます。配置を含むパーツ、スライス設定、プリンター、フィラメント、スライスした G コードが入ります。ファイル > スイートプロジェクトと `project` コマンドから、開く、保存、名前を付けて保存、原本と報告を残したモデルやプログラムの取り込み、元の変更を知らせる参照を付けた他ブランチのモデルの取り込み、ブランチの展開ができます。署名を外したり、ここで読んでいない内容を変えたりする書き込みは先に確認し、その間に別のプログラムが保存したプロジェクトは上書きしません。「添付ファイル」パネルはデータシート、マニュアル、文書、他のプロジェクトをファイル内に保持して表示します（同梱の PDFium ライブラリによる PDF ページ、画像、テキスト、オフィス文書の本文）。プログラム、スクリプト、マクロ付きファイル、圧縮ファイル、不明な種類はプロジェクトの外へ出す前に確認し、何も実行せず何もダウンロードしません。プロジェクトには独自の開始・終了 G コードとプロセスプロファイルも保存されます。ウィンドウは現在の値との違いを表示し、同意した場合にのみ使います。`slice` はそれらを使って違いを出力します（`--no-project-extras` で除外）。プロジェクトの G コードは表示され、温度はプリンターの上限と照合されます（`project open` コマンドも同様です）。計画には読み込まれず、プリンターには何も送られません。人が画面で試したことはありません。 層を一枚ずつ描画でき、すべての移動を造形範囲と照合し、機械そのものを操作する指令を一覧にします（`project layers` と `check-profile --gcode` も同様）。プロジェクトにはプリンタープロファイルを保存でき、上限と造形範囲は下げることしかできません。
* **より細かな品質設定：** 張り出す外壁の低速化と冷却、サポートの界面層、初層の温度、インフィルの重なり、外壁を先に印刷、最も鋭い角のシーム、壁を越える時だけの引き戻し、引き戻し時のワイプ、指定した層の前での一時停止、進捗マーク、スカートの最小長。設定ファイルとウィンドウの「品質」欄にあります。進捗マーク以外は指定しない限り無効で、いずれも実機で印刷したことはありません。
* **サーバーなしの Bambu Lab プリンター：** `bambu_direct = on` とアドレス、シリアル番号を設定すると、LAN モードのプリンターと直接通信します。証明書はフィンガープリントで固定し（設定すれば初回接続時に記憶）、アクセスコードはシステムのキーチェーンに保存します。停止・一時停止・ライトは常に使えます。加熱・移動・押し出し・ジョブ開始は個別にオンにするまで無効で、各命令は確認を求め、ジョブ実行中は拒否します（ヒーターをオフにする命令は拒否しません）。シミュレーターのみで試験し、実機では試していません。ウィンドウとコマンドラインからはファイルの送信とカメラの撮影もできます。送信はオンにするまで無効で、毎回確認します。`.3mf` を送信すると、ウィンドウは G-code のあるプレートを提示します。
* **作業ごとのリボン：** 4 つのビュー（準備、プレビュー、プリンター、プロジェクト）。すべてのボタンに文字と独自のアイコンがあり、使えるときだけ表示します。未実装の機能は別の一覧に無効状態で示し、停止ボタンは常に先頭にあります。
* **複数の材料、形状による衝突、他のプログラム：** `slice --tools` はツールごとにカタログのフィラメントを 1 つ使い、パージタワーと、ツールチェンジャーの場合はヘッドのオフセットを加えてスライスします（同じ 4 行がウィンドウの「材料」パネルにあります）。パッケージにはツールごとに 1 本のフィラメントが並びます。`check-sequence` はヘッドとガントリーを、すでに完成したパーツの高さと突き合わせます。`export-project` はモデルとジョブの設定を Prusa 系または Orca 系のプロジェクトとして書き出します。いずれもプリンターで試しておらず、それらのプログラムで開いてもいません。
* **自分のプリンターを一つの画面に:** 設定ファイルに Moonraker、OctoPrint、PrusaLink（Digest または API キー）、Duet のプリンターを登録すると、`my-printers status` またはウィンドウのデバイスタブがサーバーの機械と一緒に表示します。コマンドラインの `status` は、一覧のどのプリンターも応答しない場合に 1 で終了します。`myprinters_network = on` にするまでオフです。コマンドラインの命令（一時停止、再開、キャンセル、停止、開始、検査済み G-code の送信）は `myprinters_orders = on` にするまでオフで、毎回 `--yes` が必要です。キーはシステムのキーチェーンか `EH3D_PRINTER_KEY_N` に置き、ファイルには書きません。テスト用サーバーでのみ試験し、実機では試していません。 `https://` のアドレスは `myprinters_tls = on`（初期状態はオフ）のときだけ、`myprinter_N_fingerprint` に書いた証明書に対してのみ読み取ります。`my-printers fingerprint N` で表示して比較できます。「デバイス」タブでは安全な WebSocket でプリンターを追跡し続けることもでき、Bambu への直接接続はプリンター内のファイルを一覧してパッケージのプレートを読み取り（`bambu_allow_files_read`、初期状態はオフ、読み取り専用）、複数材料の欄はモデルの塗装ファイルを受け付け、プロジェクトは自分のフィラメントとプロセスのプロファイルを保持します。プロジェクトがデータベースと同じ名前で値の異なるフィラメントを持つ場合は、違いを表示してどちらを使うかを選びます（ウィンドウ、または `project open --filament-choice database|project`）。質問しない場合はデータベースの方を使い、その旨を知らせます。`slice` はプロジェクト（`slice FILE.eh3d`）も受け付け、同じルールでそのフィラメントを使います。選択はプロジェクトに保存され、値が変わったときだけ再び尋ねます。

## 🔒 セキュリティと安全

| 脅威 | 対策 |
|---|---|
| 壊れた・途中で切れた・悪意のあるモデル ファイル | 何かを確保する前にサイズを確認します。三角形、頂点、範囲、ZIP パッケージの項目数と展開後のサイズに上限があり、爆弾は拒否します。ファズ テストは有効なファイルをあらゆる位置で切り、ゴミを与えますが、パニックしてはいけません |
| 中に仕掛けのあるパッケージ（ネガティブパーツ、自分自身を含むオブジェクト、多すぎるコンポーネント、宣言されたエンティティ） | 名前を示して拒否し、読み飛ばしません。宣言された XML エンティティはエラーです |
| 機種が許す温度を超える温度 | 値と上限を示して拒否します。上限に切り詰めることはなく、書き出し・ドライバー・チェッカーで同じルールです |
| 上限を回避する生の G コードの行 | 既定ではオフ。1 行ずつ。他のすべてと同じ上限で検査します |
| パスやコマンドに入るファイル名や ID | フォルダー、`..`、制御文字は不可で、既知の拡張子のみ。パスに入るものはパーセントエンコードします |
| ログや画面に出るサーバーのトークンやプリンターのキー | `***` と表示する型で保持し、設定はトークンを隠して表示します |
| ジョブを勝手に開始するキュー | 要求は `auto_start: false` で確認を求めます。サーバーが自動で開始してよいかはサーバーの方針です |
| 不安定なネットワーク | 二重に実行されない場所でのみ再試行します。接続できなかった場合はどの要求も、タイムアウトは再送してよい要求だけ、POST は決して再試行しません |
| 安全でないメモリ使用 | `forbid(unsafe_code)` による安全な Rust のみ |
| 自分のプリンターへの意図しない命令、キーがファイルに残ること、別のアドレスへ送られること | 読み取りも命令も既定ではオフ。命令ごとに `--yes` と受け付けられる状態が必要。送るファイルはプロファイルの上限で検査。命令そのものが温度を設定したり軸を動かしたりすることはない。キーはファイルに書かず、種類とアドレスごとにキーチェーンに保存。接続は暗号化されない HTTP で、同じネットワークの誰でも読み書きできる |
| 意図しない命令の送信や、プリンターのアドレスで別の相手が応答すること | 直接接続はオフ。証明書を固定し、別の証明書には 1 バイトも送らない。加熱・移動・押し出し・開始はオフで、1 件ずつ確認し、プリンターの状態と照合する。アクセスコードはキーチェーンに残る |

**守られていないもの：** きれいに書かれたプログラムが、安全に実行できるプログラムとは限りません。上限はメーカーが公表している値で、実機では確認していません。ドライバーが接したのはシミュレーターだけで、独立したレビューも受けていません。脆弱性は非公開で報告してください（[SECURITY.md](SECURITY.md) を参照）。

## 🔌 インターフェース

ライブラリは `p3dp_core`、`p3dp_formats`、`p3dp_profiles`、`p3dp_gcode`、`p3dp_link`、`p3dp_server_bridge`、`p3dp_slicer`、`p3dp_viewer`、プログラムはライブラリ `eh3d_phoenix_3dp` とコマンドライン `phoenix-3dp` です。各コマンドは結果を標準出力に表示し、エラーは標準エラー出力へ 0 以外の終了コードで報告します（依頼内容の失敗は 1、コマンドの誤りは 2）。ネットワークにアクセスするのはドライバーとサーバー接続のトランスポートだけで、指定されたアドレスに対してのみです。

```text
phoenix-3dp printers [--vendor NAME] [--tech fdm|msla] [--search TEXT]
phoenix-3dp machines [--search TEXT]
phoenix-3dp machine ID [--nozzle MM] [--process draft|standard|fine|strong [--out FILE] [--force]]
phoenix-3dp import FILE.3mf|FILE.json|FILE.ini [--out SETTINGS] [--force]
phoenix-3dp info MODEL [--printer ID]
phoenix-3dp check-profile ID [--gcode FILE]
phoenix-3dp check-profile --file PROFILE [--gcode FILE]
phoenix-3dp check-profile ID|--file PROFILE --set "key=value;key=value" [--save FILE] [--force]
phoenix-3dp mesh FILE [--max-range MM] [--max-step MM] [--printer ID] [--strict] [--config FILE]
phoenix-3dp calibrate temperature-tower|pressure-advance|retraction|max-flow|flow|first-layer|acceleration|fan --printer ID [--start N] [--end N] [--steps N] [--layers N] [--out FILE.gcode] [--force] [--pick STEP [--save SETTINGS]] [--config FILE]
phoenix-3dp export-profile ID|FILE --target prusa-ini|orca-json [--kind printer|filament|process] [--out FILE] [--force]
phoenix-3dp export-project MODEL --target prusa-ini|orca-json --printer ID --out FILE.3mf [--filament ID] [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--name NAME] [--force]
phoenix-3dp link-state --family moonraker|octoprint|prusalink|duet --simulate [--live] [--steps N] [--lang CODE] [--config FILE]
phoenix-3dp server-events --simulate [--events N] [--lang CODE] [--config FILE]
phoenix-3dp my-printers list|status --config FILE [--lang CODE]
phoenix-3dp my-printers set-key|forget-key|fingerprint PRINTER --config FILE [--lang CODE]
phoenix-3dp my-printers pause|resume|cancel|stop PRINTER --config FILE [--yes]
phoenix-3dp my-printers start PRINTER FILE --config FILE [--yes]
phoenix-3dp my-printers upload PRINTER FILE.gcode [--start] --config FILE [--yes]
phoenix-3dp check-sequence MODEL --printer ID --copies N [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--turn DEG] [--scale PERCENT] [--collision-settings FILE] [--collision-set "key=value;key=value"] [--gap MM] [--find-gap]
phoenix-3dp bambu-state FILE|--simulate [--seed N] [--steps N] [--upto N] [--lang CODE] [--config FILE]
phoenix-3dp bambu-direct status|fingerprint|set-code|forget-code|forget-certificate --config FILE [--lang CODE]
phoenix-3dp bambu-direct stop|pause|resume|home|light on|off|move X|Y|Z MM|extrude MM|nozzle C|bed C|fan PERCENT|start PATH|start-project NAME [PLATE] --config FILE [--yes]
phoenix-3dp bambu-direct upload FILE.3mf|FILE.gcode --config FILE [--yes]
phoenix-3dp bambu-direct files|fetch NAME.3mf|NAME.gcode FILE --config FILE [--yes]
phoenix-3dp bambu-direct camera PICTURE.jpg [COUNT] --config FILE
phoenix-3dp wss fingerprint|forget --config FILE [--lang CODE]
phoenix-3dp wss remember FINGERPRINT --config FILE [--lang CODE]
phoenix-3dp wss follow [--updates N] --config FILE [--lang CODE]
phoenix-3dp convert IN OUT [--printer ID] [--plate N] [--force]
phoenix-3dp filaments [--printer ID] [--nozzle MM] [--hardened]
phoenix-3dp resins [--kind KIND] [--printer ID] [--part-ml ML]
phoenix-3dp fit MODEL --printer ID [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--filament ID] [--nozzle MM] [--hardened] [--turn DEG] [--scale PERCENT] [--copies N] [--gap MM] [--start-gcode FILE] [--end-gcode FILE]
phoenix-3dp slice MODEL|FILE.eh3d --printer ID [--filament-choice database|project] [--no-ask] [--no-project-extras] [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--filament ID] [--nozzle MM] [--hardened] [--turn DEG] [--scale PERCENT] [--copies N] [--gap MM] [--start-gcode FILE] [--end-gcode FILE] [--tools ID[:RRGGBB],... [--changes LAYER:TOOL,HEIGHTmm:TOOL] [--multi-settings FILE] [--multi-set "key=value;key=value"] [--head-offsets "tool_1 = X, Y, Z"] [--paint FILE]] [--report] [--out FILE.gcode|FILE.gcode.3mf] [--save-settings FILE] [--force]
phoenix-3dp project FILE.3mf|FILE.bgcode|FILE.gcode|FILE.sl1|FILE.goo|FILE.cbddlp|FILE.ctb [--thumbnail FILE] [--extract-gcode FILE] [--paint FILE [--plate N]] [--force] [--bottom-layers N] [--lift MM] [--light-power MW]
phoenix-3dp project list FILE.eh3d [--json]
phoenix-3dp project save FILE.eh3d [--model MODEL] [--settings FILE] [--printer ID] [--filament ID] [--gcode FILE.gcode] [--start-gcode FILE] [--end-gcode FILE] [--printer-file PROFILE] [--filament-file PROFILE] [--process-file SETTINGS] [--name NAME] [--id ID]
phoenix-3dp project layers FILE.eh3d [--layer N] [--printer ID]
phoenix-3dp project import FILE.eh3d MODEL|FILE.gcode [--printer ID] [--name NAME] [--id ID] [--strict]
phoenix-3dp project open FILE.eh3d [--into DIR] [--printer ID] [--filament-choice database|project] [--no-ask] [--strict] | take FILE.eh3d BRANCH NAME [--printer ID] [--strict] | extract FILE.eh3d BRANCH DIR
phoenix-3dp settings [--search TEXT] [--settings FILE]
phoenix-3dp help [COMMAND]
phoenix-3dp version
phoenix-3dp gui [SETTINGS] [--open MODEL] [--printer ID] [--shot FILE.png [--window TAB] [--size WxH] [--slice] [--demo] [--peek]]  the window (a build with --features gui)
```

## ⚙️ 設定

設定は `キー = 値` の行からなる 1 つのファイル（`--config FILE`）です。読み込みの上限（`limit_*`）、サーバーへの接続（`server_address`、`server_token`、`server_machine`、`server_timeout_s`、`server_retries`、`server_mdns`、`server_max_answer_mib`）、`direct_mode`（スタンドアロン、既定ではオフ）、`lang`、`default_printer`、価格(`price_filament_per_kg`, `price_resin_per_litre`, `resin_waste_percent`)、レポート(`report_slowest_layers`, `report_short_layer_s`)、キュー(`queue_refuse_duplicates`, `queue_max_waiting`)、通常の G コードをどこまで調べるか(`limit_gcode_head_kib`, `limit_gcode_tail_kib`, `limit_gcode_thumbnails`)と、`mesh` が判定するベッド マップの上限（`mesh_max_range_mm`、`mesh_max_step_mm`、プリンター別の `mesh_limits_<プリンター ID> = RANGE,STEP`、および `mesh_strict`：オフなら上限超過は警告、オンなら失敗）です。プリンター プロファイルも同じ形式の別ファイルです（`examples/my-printer.cfg`）。未知のキーや範囲外の値は、その行を示すエラーになります。既定値はすべて控えめです。`examples/phoenix-3dp.cfg` を参照してください。ウィンドウは自身の選択を同じファイルに保存します：`theme`（`dark` または `light`）、`grid_mm`、`arrange_gap_mm`、`arrange_on_add`、`ui_hints`、`canvas`（`lines` または `wgpu`：プレビューのレイヤーを何で描くか。次回の起動から）、`peek_wall_alpha`（内部を見るときのプレビューの壁の不透明度）、`dock.` で始まる行に保存されるパネルの配置、そして温度上限を変更したプリンターごとの `printer_limits_<id>`。 プロジェクトの添付ファイルの上限は `attachments.max_mb`（添付または取り出せる最大ファイル、1024）と、`viewer.max_attachment_mb`、`viewer.max_pdf_mb`、`viewer.max_image_mb`、`viewer.max_text_mb`、`viewer.max_office_mb`、`viewer.max_preview_mb`（プログラム内で表示する範囲）で、それぞれ 1 から 4096 の整数です。 この端末のキー（`server_station_key`、書き込み専用、サーバーの項目）はログインと一緒に送られ、サーバーは作業場からのログインとして扱います。`https://` のアドレスには、指紋で固定したサーバー証明書でのみ接続します（`server_tls_pin`。`server_tls_pinning = off` は任意の証明書を受け入れます。試験台専用）。 サーバーのトークンは設定ファイルではなくシステムのキーチェーン（Windows 資格情報マネージャー、macOS のキーチェーン、Secret Service）に保存されます。ファイルにあるトークンは初回にそこへ移されます。キーチェーンがない場合はファイルに残り、所有者だけが読めるようにして警告を出します（`server_token_keychain = off` でファイルに残します）。 Bambu Lab プリンターへの直接接続には専用のキーがあり、初期状態はすべてオフか控えめな値です：`bambu_direct`, `bambu_host`, `bambu_serial`, `bambu_port`, `bambu_fingerprint`, `bambu_remember_certificate`, `bambu_timeout_s`, `bambu_refresh_s`, `bambu_allow_heat`, `bambu_allow_motion`, `bambu_allow_extrusion`, `bambu_allow_start`, `bambu_max_move_mm`, `bambu_max_extrude_mm`, `bambu_max_nozzle_c`, `bambu_max_bed_c`, `bambu_min_extrude_c`, `bambu_allow_upload`, `bambu_ftps_port`, `bambu_upload_timeout_s`, `bambu_max_upload_mb`, `bambu_camera_port`。アクセスコードを書くキーはありません。 MoonrakerまたはOctoPrintプリンターへのセキュアWebSocket（`wss://`）には `wss_link`、`wss_family`、`wss_host`、`wss_port`、`wss_path`、`wss_fingerprint`、`wss_timeout_s` があります。初期状態はオフで、フィンガープリントが書かれた証明書にだけ接続し、書かれていなければ接続しません。コマンド `wss` とデバイスタブの「安全な接続」欄がこれを使います。初回の証明書は表示されるだけで、そのフィンガープリントを入力し直す（または比較したとチェックする）と記憶されます。別の証明書で上書きすることはなく、API キーは変数 `EH3D_WSS_API_KEY` から読むか、その実行中だけ入力し、保存しません。ガイド付きキャリブレーションには専用のキーがあり、0.4 mm ノズルと PLA 向けの控えめな値です：`calibration_nozzle_mm`, `calibration_layer_mm`, `calibration_filament_mm`, `calibration_nozzle_c`, `calibration_bed_c`, `calibration_speed_mm_s`, `calibration_fan_pct`, `calibration_max_flow_mm3_s`, `calibration_max_retract_mm`, `calibration_max_accel_mm_s2`, `calibration_tower_mm`。`toolset_max_offset_mm` はツールチェンジャーのヘッドのオフセットとして受け付ける最大値です（40）。 `collision_settings` は、パーツの印刷順序の確認に使う設定ファイル（ヘッドとガントリーの寸法。空の場合はメーカー由来ではない慎重な既定値）を指定します。 自分で読み取るプリンターには専用のキーがあります: `myprinters_network` と `myprinters_orders`, `myprinters_tls`（どちらもオフ）、および 1〜32 の各プリンター N について `myprinter_N_name`、`myprinter_N_family`（`moonraker`、`octoprint`、`prusalink`、`duet`）、`myprinter_N_address`, `myprinter_N_fingerprint`、`myprinter_N_profile`（ファイル送信に必要）、PrusaLink では `myprinter_N_auth`（`digest` または `key`）と `myprinter_N_user`。

直接接続のプリンターのノズルまたはベッドが加熱中にウィンドウを閉じる（閉じるボタンまたは終了）と、先に確認します。「停止して終了」では両方のヒーターを切り、プリンターが確認した時点で閉じます（待ち時間は `leave_stop_wait` 秒。指定がなければ 10、範囲は 1 から 600）。「作業を続ける」も選べます。確認が得られない場合は、再試行、続行、確認なしで終了を選べます。プリンターで印刷が進行中（準備中、印刷中、一時停止中）の場合は、ウィンドウを閉じても印刷がプリンターで続くことを知らせます。閉じるか作業を続けるかを選べます。何も停止せず、停止も提案しません。EH3D サーバーのジョブは継続し、確認しません。シミュレーターのプリンターでのみ試験しています。

## 🚀 クイックスタート

安定版の Rust ツールチェーン（1.88 以降）が必要です。先にこのリポジトリの隣へ EH3D-COMMON をクローンしてください。サーバーの共通クライアントはそこから取り込みます。

```bash
cargo build --release
cargo test --workspace
cargo test --features gui
cargo run --release -- printers --search bambu
cargo run --release -- info examples/cube-20mm.stl --printer bambu-lab-a1
cargo run --release -- check-profile --file examples/my-printer.cfg --gcode examples/job-too-hot.gcode
cargo run --release -- convert examples/cube-20mm.stl cube.3mf --printer prusa-mk4s
cargo run --release --features gui -- gui   # the window
```

ウィンドウでは、`key_` の行がないメニュー項目のキーを、設定ファイルの `key.<項目> = <ショートカット>` または `none` の行で指定します（例：`key.edit.orient = Ctrl+F5`）。使用中のキーを取る行、テキスト欄に入力されうる行、Escape・Enter・Ctrl+A を使う行は拒否され、ステータス行に理由が表示されます。ウィンドウが書き出した後に別のプログラムが変更した 3MF プロジェクトや G コードファイルは、もう一度指示するまで上書きしません。**ツール > 新しいバージョンを知らせる**（有効にするまで無効）は、多くても 1 日 1 回 GitHub に最新リリースを問い合わせて署名付き記録を確認します。ダウンロードもインストールもせず、利用者やファイルに関する情報は送信しません。

## 🧪 テスト

スイートには 1861 本のテストがあります（`cargo test --workspace` + `cargo test --features gui`。CI では Windows と Linux で実行）。乱数を使う箇所は固定シードです。通常のケース、境界ケース、壊れた入力を確認し、切れたファイル、ゴミ、悪意あるヘッダーでパニックせず、カタログのどのプリンターの温度も上限を超えないことを検証します。CI では `cargo fmt --all --check`、警告をエラーとする `cargo clippy`、`python -I tools/ci_validate.py` も実行します。

## 🏗️ ビルドとリリース

バージョンは `Cargo.toml` と `eh3d.project.json` にあり、各バージョンには [CHANGELOG.md](CHANGELOG.md) に項目があります。`build.bat` / `build.sh` でビルド、`test.bat` / `test.sh` でテスト、`run.bat` / `run.sh` でサンプル付き実行をします。リリースは GitHub で公開され、Windows（64 ビットと 32 ビット）、Linux（64 ビット）、macOS（Apple シリコンと Intel）向けのビルド済みプログラムがあります。各パッケージ `phoenix-3dp-<バージョン>-<システム>.zip` または `.tar.gz` には `.sha256` と `.sig` のファイルが付きます。 パッケージには、添付ファイルビューアーの PDF ライブラリ（PDFium）とそのライセンスおよび告知がプログラムと並んで入っています。

## 📂 リポジトリの構成

<p align="center">
  <img src="images/repository-structure.svg" alt="EH3D-PHOENIX-3DP のリポジトリ構成" width="100%">
</p>

<details>
<summary>ツリーのテキスト版</summary>

```text
EH3D-PHOENIX-3DP/
├── crates/
│   ├── p3dp-core/                               単位、メッシュと検査、上限、JSON、設定
│   ├── p3dp-formats/                            STL・OBJ・3MF・プロジェクト・bgcode・G-code コメント・レジンの読み込み、書き出し、ZIP、PNG
│   ├── p3dp-profiles/                           公開情報によるプリンター、フィラメント、レジン、プロファイル ファイルとその編集
│   ├── p3dp-gcode/                              4 方言の G コード書き出しとチェッカー
│   ├── p3dp-link/                               ドライバー、正規化された状態、TCP、シミュレーター、Bambu LAN とその命令
│   ├── p3dp-tls/                                プリンター直接接続の TLS
│   ├── p3dp-server-bridge/                      サーバー接続の設定、プラグインのクライアント、キューの規則と一覧
│   ├── p3dp-slicer/                             スライサー：層、外周、インフィル、ブリッジ、サポート、スカート、ブリム、ラフト、G-code
│   └── p3dp-viewer/                             3D ビューアーのモデル：カメラ、選択、層、移動
├── src/
│   ├── lib.rs                                   プログラムのライブラリ：コマンドラインとウィンドウが使うもの
│   ├── main.rs                                  コマンドラインとウィンドウの起動
│   ├── cli.rs                                   コマンド：printers、info、check-profile、convert、filaments、resins、slice、project、version
│   ├── eh3dfile.rs                              スイートプロジェクトの 3dp/ ブランチ
│   ├── eh3dcli.rs                               スイートプロジェクトのコマンド
│   ├── gui/suite.rs                             スイートプロジェクトのウィンドウ
│   ├── app_state.rs                             ウィンドウなしのウィンドウ状態：タブ、プリンター、モデル、レポート、模擬デバイス
│   ├── bambu_view.rs                            Bambu Lab の読み取り専用パネル：状態、温度、AMS、エラー
│   ├── hms_plain.rs                             Bambu Lab のヘルスコードを平易な言葉で
│   ├── bambu_files.rs                           ウィンドウ用の直接接続のファイル送信とカメラ（それぞれ別スレッド）
│   ├── wss_link.rs                              安全な WebSocket の設定と証明書の初回利用
│   ├── wss_cli.rs                               wss コマンド
│   ├── wss_view.rs                              安全な接続に関するウィンドウの動作
│   ├── wss_words.rs                             安全な接続の文言（8 言語）
│   ├── my_printers.rs                           自分のプリンター: 設定、キー、一覧表示、確認付きの命令
│   ├── mine_cli.rs                              my-printers コマンド
│   ├── mine_words.rs                            自分のプリンターの文言（8 言語）
│   ├── gui/fleet.rs                             ウィンドウの全プリンター一覧
│   ├── ribbon.rs                                リボンの内容
│   ├── glyphs.rs                                ボタンのアイコン
│   ├── config.rs                                設定ファイル：上限、サーバー接続、言語、既定のプリンター、価格、レポート、キュー
│   ├── demo.rs                                  画像用のデモモデル：いくつかの半径から回転成形した杯
│   ├── device.rs                                サーバーのプリンター、キューとその規則、確認付きの開始、非常停止
│   ├── i18n.rs                                  8 言語のプログラムの文言
│   ├── keys.rs                                  キーボードショートカット：ファミリー共通の割り当て、独自の割り当て、変更
│   ├── lists.rs                                 プリンターとフィラメントの一覧とそのフィルター
│   ├── limits_ui.rs                             プリンターの温度上限の編集と保存、編集時の警告
│   ├── look.rs                                  ウィンドウの色、マーク、図柄、サイズに応じた配置
│   ├── objects.rs                               ベッド上の部品：配置、回転、拡大縮小、自動の向き決め、整列、重なり
│   ├── outside.rs                               ウィンドウが書き出し、別のプログラムが変更したファイル
│   ├── panels.rs                                ウィンドウのパネル・ワークスペース・メニューをデータとして持つ
│   ├── preflight.rs                             印刷前に確認すること（材料データベースから）
│   ├── preview.rs                               ウィンドウからのスライス、層のスライダー、画面上のプラン、レポート
│   ├── project.rs                               プロジェクト：モデルとそのプリンターを独自の 3MF パッケージに保存
│   ├── report.rs                                レポートの文言：スライス、レジン、サムネイル、プロファイル編集（8 言語）
│   ├── server_ui.rs                             サーバーの設定、接続の状態、ログイン（スイート共通のパネル上）
│   ├── shade.rs                                 3D ビューの立体表示：陰影付きポリゴン、ベッド、標準ビュー、選択
│   ├── shot.rs                                  ウィンドウの画像モード（--shot）と書き出す PNG ファイル
│   ├── slice_job.rs                             バックグラウンドでのスライスと進捗バーの推定
│   ├── studio.rs                                「準備」タブの作業台：部品、カメラ、バックグラウンドのスライス、警告、見積もり
│   ├── userkeys.rs                              利用者がその他のメニュー項目に割り当てるキー
│   ├── view.rs                                  メッシュをプレビュー用の線に変換する周回カメラ
│   └── gui.rs                                   ウィンドウ（egui、gui 機能）：バー、パネル、3D ビューと操作の伝達
├── tests/
│   ├── end_to_end.rs                            モデルからプログラム、模擬プリンターまでのテスト
│   ├── bambu_direct.rs                          TLS の模擬プリンターに対する直接接続
│   ├── bambu_upload.rs                          TLS の模擬プリンターに対するアップロード、プロジェクト開始、カメラ
│   ├── wss_link.rs                              このコンピューター上の TLS サーバーで安全な接続を試験
│   ├── my_printers.rs                           このコンピューター上のテストサーバーを使った自分のプリンターのテスト
│   ├── eh3dfile.rs                              スイートプロジェクトのテスト
│   ├── examples.rs                              examples/ のファイルがコマンドで動くことのテスト
│   ├── fuzz.rs                                  固定シードのファズ テスト：切れた、壊れた、悪意あるファイル
│   ├── readme.rs                                README が事実を述べていることのテスト：テスト数とコマンド
│   ├── safety.rs                                カタログのどのプリンターの温度も上限を超えないことのテスト
│   └── reqs.rs                                  要件一覧のテスト
├── examples/
│   ├── cube-20mm.stl                            20 mm の立方体（テキスト STL）
│   ├── cube-20mm.obj                            同じ立方体（OBJ）
│   ├── phoenix-3dp.cfg                          すべてのキーと既定値を含む設定ファイル
│   ├── my-printer.cfg                           手書きのプリンター プロファイル（Klipper 機）
│   ├── job-safe.gcode                           そのプロファイルの上限を守るプログラム
│   ├── job-too-hot.gcode                        2 行で上限を超えるプログラム
│   ├── start-prime-line.gcode                   自分の開始行の例
│   ├── end-park.gcode                           自分の終了行の例
│   └── bambu-capture.json                       手書きの Bambu Lab メッセージ記録
├── docs/
│   ├── REQUIREMENTS.md                          要件の一覧：それぞれの状態、証拠、テスト
│   ├── SCOPE.md                                 目的、行わないこと、決して判断しないこと
│   ├── STATUS.md                                存在するもの、足りないもの、未決のこと
│   ├── THREAT_MODEL.md                          脅威モデル：守るものと信頼しないもの
│   ├── ARCHITECTURE.md                          プログラムのクレートごとの説明
│   ├── ROADMAP.md                               基盤から完成までの 9 段階
│   ├── NOT_YET.md                               未実装の内容と各部分に必要なもの
│   ├── SERVER.md                                プログラムと EH3D サーバーの関係
│   ├── architecture.json                        アーキテクチャ図のデータ
│   └── structure.json                           構成図のデータ
├── tools/                                       CI チェック、README チェック、図のツール
├── images/                                      アイコンとロゴ、バナー、2 枚の図、ワークスペースの画像
├── .github/                                     CI とリリースのワークフロー、Issue と PR のテンプレート
├── eh3d.project.json                            マニフェスト：バージョン、役割、成熟度、ビルド コマンド
├── Cargo.toml                                   ワークスペースとそのクレート
├── rust-toolchain.toml                          固定された Rust ツールチェーン
├── CHANGELOG.md                                 各バージョンの変更点
├── AGENTS.md                                    リポジトリを変更する人のための規則
├── SECURITY.md SUPPORT.md                       脆弱性の報告方法と問い合わせ先
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   貢献方法、行動規範、ライセンス
```

</details>

## 🗺️ ロードマップと既知の制限

**現時点で分かっている制限**

* スライサーは小さなものです。サポートは簡易的（直線型、または `support_style = tree` のツリー型で未印刷。界面層は線を密にしただけ）で、ブリッジの調整はしておらず、複数素材は高さによる切り替えのみで（面への色の塗り分けはなく）、実際のプリンターで印刷したこともありません。
* プリンターは一台も接続していません（Bambu Lab A1 や P1S も同様）。すべてのプロファイルは `verified = false` です。
* 3MF リーダーはメッシュ、コンポーネント、プロダクション拡張、三角形全体の塗り分け、フィラメントのスロットを取り込みます。モディファイアやサポートブロッカーなどの領域は除外し、三角形の一部だけの塗りは読みません。他のプログラムのプロジェクトは変更しません。
* Moonraker と OctoPrint のドライバーは平文の HTTP トランスポートで、このコンピューターのポートとシミュレーターのみで試験しています。TLS は証明書を固定した `https://` アドレスのみです（`myprinters_tls`、既定ではオフ）。Moonraker の WebSocket プッシュ、OctoPrint の SockJS プッシュ、サーバーのイベントストリームはメモリ上のサーバーにしか触れていません。Bambu 接続は直接でもサーバー経由でもシミュレーターのみです。実機を読み取ったことも命令したこともなく、ファイル送信とカメラもそのシミュレーターのみで、Bambu のクラウドは対象外です。
* ウィンドウ（スイートのドッキング枠の 5 つのワークスペース）は人が画面で確認したことがなく、README の画像はそのモデルから作った図です。

**次のステップ**

* H1：3D ビューアーの wgpu 描画を画面で試すこと（ビルドされます。既定はオフ）とメッシュの修復。
* H2：実機で印刷した校正キューブ（グリッドとジャイロイドのインフィル、シーム、可変幅、ブリッジ、簡易サポートは実装済みで、固定シードの形状でテストしています）。
* H3：継承付きのプロファイル エディターと、プロファイルのサーバーとの同期。
* H4 から H6：適応レイヤー高さ、品質設定の残り、高度なインフィル、サポートの塗り分け、ツリーサポートの印刷試験（`support_style = tree` でスライスします。既定はオフ）、色の塗り分け。
* H7：実機での WebSocket プッシュ（実装済みで、メモリ上のサーバーのみで試験）、Bambu 直接接続での最初の実機（ファイル送信とカメラを含みます。どちらも実装済みで、シミュレーターのみで試験）。PrusaLink と Duet のドライバーは書かれていますが、このリポジトリで書いたメモリ上のプリンターにしか触れていません。
* H8：実機の裏付けのあるプロファイル（Bambu Lab A1 と P1S が最初の予定）、実機で印刷したガイド付きキャリブレーション（コマンド `calibrate` が書き出しますが、まだ印刷されたものはありません）、部品の箱だけでなく形を見る衝突のシミュレーション（プレートと一つずつ印刷する順序は箱に対しては存在します）。全体の計画は `docs/ROADMAP.md` にあります。

## 🌍 言語

README とテキストは、英語、スペイン語、フランス語、イタリア語、ドイツ語、中国語、日本語、ヨーロッパポルトガル語で提供されています。

## 🔗 関連プロジェクト

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON): 共有クレート（サーバーの共通クライアントを含む）
* [EH3D-SERVER](https://github.com/JuanenRac/EH3D-SERVER): スイートのサーバー（プリンター、キュー、権限を置く想定）
* [EH3D-STUDIO](https://github.com/JuanenRac/EH3D-STUDIO): スイートの設定パネル
* [EH3D-PHOENIX-LASER](https://github.com/JuanenRac/EH3D-PHOENIX-LASER): レーザー彫刻と切断（同じファミリーの姉妹プログラム）
* [EH3D-PHOENIX-PNP](https://github.com/JuanenRac/EH3D-PHOENIX-PNP): ピック＆プレース（同じファミリーの姉妹プログラム）
* [EH3D-SUITE-LAUNCHER](https://github.com/JuanenRac/EH3D-SUITE-LAUNCHER): スイートのプログラムを見つけて起動するハブ

## 📚 ドキュメント

* [変更履歴](CHANGELOG.md)
* [スコープ](docs/SCOPE.md)： このプログラムの目的、行わないこと、決して判断しないこと。
* [要件](docs/REQUIREMENTS.md)： 機能の一覧、それぞれの状態、それを示すテスト。
* [状況](docs/STATUS.md)： 存在するもの、足りないもの、まだ未決のこと。
* [脅威モデル](docs/THREAT_MODEL.md)： プログラムが守るもの、信頼しないもの、未解決の点。
* [まだ対象外](docs/NOT_YET.md)： このバージョンに含めなかった良いアイデア。
* [リポジトリ変更の規則](AGENTS.md)： リポジトリを変更する人のための規則。
* [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): プログラムのアーキテクチャ（クレートごと）
* [docs/ROADMAP.md](docs/ROADMAP.md): ロードマップ：基盤から完成までの 9 段階
* [docs/SERVER.md](docs/SERVER.md): プログラムと EH3D サーバーの関係
* [docs/architecture.json](docs/architecture.json): 2 枚の図のデータ

## 🤝 コントリビュートとコミュニティ

* プルリクエストの前に `cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、`python -I tools/ci_validate.py` を実行し、すべて通してください。[CONTRIBUTING.md](CONTRIBUTING.md) と[行動規範](CODE_OF_CONDUCT.md)を参照。
* README は 8 言語あります。文章の変更は 8 ファイルすべてで行い、2 枚の図は `tools/make_architecture.py` と `tools/make_structure.py` が `docs/architecture.json` と `docs/structure.json` から描きます。
* 脆弱性は非公開で報告してください：[SECURITY.md](SECURITY.md)。質問・提案・報告：electrohobby3d@gmail.com（[SUPPORT.md](SUPPORT.md)）。

## 👤 作者

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 ライセンス

ソフトウェア：GPL-3.0-or-later。[LICENSE](LICENSE) を参照。スイートのハードウェア設計には CERN OHL-S を使います。
