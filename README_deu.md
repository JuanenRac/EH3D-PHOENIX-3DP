<!-- =============================================================================
EH3D-PHOENIX-3DP
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_PHOENIX_3DP_BANNER.svg" alt="EH3D-PHOENIX-3DP banner" width="100%">
</p>

# <img src="images/brand/icon-64.png" alt="" width="40" height="40" align="absmiddle"> EH3D-PHOENIX-3DP
<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | 🇩🇪 <b>Deutsch</b> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### 3D-Drucke vorbereiten und senden: Modelle, Druckerprofile, sicherer G-Code und die Verbindung zu deinen Druckern und zum EH3D-Server

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.3-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
  <img src="https://img.shields.io/badge/Tests-1861-4CAF50.svg" alt="Tests">
</p>

---

**Ehrlichkeitscheck - was heute wirklich läuft:** ein Rust-Workspace mit neun Bibliotheken und einem Kommandozeilenprogramm (`phoenix-3dp`) mit 1861 Tests, die auf einem Computer laufen. Es liest und prüft STL-, OBJ- und 3MF-Modelle, enthält einen Katalog von 120 Druckerprofilen aus öffentlichen Daten (keines an einer Maschine getestet), schreibt G-Code für die Dialekte Marlin, Klipper, RepRapFirmware und Bambu mit Temperaturgrenzen, die einen Wert ablehnen, statt ihn zu kappen, und steuert Moonraker- und OctoPrint-Drucker sowie den EH3D-Server, aber nur gegen Simulatoren (im Speicher und an einem Socket dieses Computers). Es zerlegt ein geschlossenes Modell in ebene Schichten mit Perimetern, geradliniger Füllung und massiven Außenhäuten (ein kleiner Slicer mit Gitter- und Gyroid-Füllung, Brücken, einfachen Stützen, Nähten, variabler Breite, Anheben beim Verfahren, Skirt, Brim oder Raft, einem Vasenmodus, langsameren kurzen Schichten, einem Rückzug nach der Länge der Fahrt und einer Zeitschätzung mit Beschleunigung; mehrere Materialien nach Höhe mit Reinigungsturm, Glätten der Oberseite, Pressure Advance, Schichten, deren Höhe der Form folgt, eine nach innen versetzte erste Schicht gegen den Elefantenfuß und eine Begrenzung des Durchflusses, aber noch kein Bemalen von Farben); das Fenster, der andockbare Rahmen der Suite mit fünf Arbeitsbereichen (mit `--features gui` gebaut), wurde von keiner Person auf einem Bildschirm angesehen; nichts lief an einem echten Drucker.

---

> **Sicherheitsstatus:** Dieses Programm steuert keine Maschine selbst und ist kein Sicherheitssystem. Was es erzeugt, muss ein Mensch prüfen, bevor etwas auf einem Drucker ausgeführt wird; nichts davon lief auf echter Hardware.

> **Namen Dritter:** Die Namen von Druckerherstellern, Modellen und Protokollen (Bambu Lab, Prusa, Creality, Klipper, Moonraker, OctoPrint, Marlin und andere) gehören ihren Inhabern und werden nur verwendet, um zu sagen, welche Maschine oder welches Protokoll gemeint ist; dieses Programm wurde nicht von ihnen hergestellt, genehmigt oder gesponsert. Es entsteht aus öffentlicher Dokumentation und Fakten, nicht aus Code, Texten, Symbolen oder Profildateien eines anderen Slicers; Name, Grafik und Texte sind eigen.


## 📋 Auf einen Blick

| | |
|---|---|
| Version | `0.2.3` |
| Reifegrad | Funktionsfähig |
| Tests | 1861 |
| Technologie-Stack | Rust |
| Auf echter Hardware | Nicht getestet: nichts davon lief an einem Drucker, nicht einmal an einem Bambu Lab A1 oder P1S. |

**Springe zu:** [Überblick](#-überblick) · [Architektur](#-architektur) · [Schnellstart](#-schnellstart) · [Tests](#-tests) · [Struktur](#-struktur-des-repositorys) · [Verwandte](#-verwandte-projekte)

## 🚦 Projektstatus

Jede Zeile ist ein Teil dieses Repositorys, und die Ampel sagt, wie weit er heute ist. Sie beruht auf dem, was das Repository zeigen kann (Tests, Builds, Läufe), nicht auf dem, was geplant ist.

🟢 Fertig und überprüft · 🟡 Funktioniert, mit bekannten Grenzen · 🟠 Teilweise fertig oder noch nicht überprüft · 🔴 Nicht gemacht oder funktioniert nicht

| Bereich | Stand | Was das hier bedeutet |
|---|---|---|
| Kern | 🟡 | Einheiten in Nanometern, das Netz und seine Prüfungen, die Grenzen der Leser, ein kleiner JSON-Leser und ein Geheimnis, das sich nie ausgibt; am Computer mit normalen und beschädigten Eingaben getestet. |
| Modelle und Dateien | 🟡 | STL (Text und binär), OBJ und einfaches 3MF werden mit Größengrenzen und Ablehnungen gelesen, die nennen, was sie gefunden haben; das eigene 3MF-Paket, binäres STL, OBJ und die G-Code-Datei werden geschrieben; von den 3MF-Projekten anderer Programme werden Objekte, Platten und einige Einstellungen gelesen (nur lesend); mit Fuzz-Tests geprüft, nicht mit einer Sammlung echter Dateien anderer Programme. |
| Druckerprofile | 🟠 | 120 Modelle aus öffentlichen Daten (Bauraum, Düsen, Dialekt, Anbindungsarten, Grenzen des Herstellers bei den ersten 46, darunter Bambu Lab A1 und P1S, und die vorsichtigen Grenzen des Programms bei den übrigen, die das sagen; die Filamente der Datenbank der Druckmaterialien der Suite (477, die generischen Profile und die, die Hersteller veröffentlichen), gegen Drucker und Düse geprüft, sieben Harze derselben Datenbank und Änderungen eines Profils, die sagen, was sich geändert hat); alle sagen `verified = false`, weil keines an einer Maschine getestet wurde. |
| G-Code | 🟡 | Schreiber für die vier Dialekte mit sicherem Start und Ende; eine Temperatur über der Grenze wird abgelehnt und nichts geschrieben; eine Prüfung findet die Zeilen eines Programms, die eine Grenze überschreiten; nie an einem Drucker ausgeführt. |
| Druckertreiber | 🟠 | Moonraker und OctoPrint über einen Transport, nur gegen Simulatoren ihrer Protokolle erprobt; eine direkte Verbindung zu einem Bambu-Lab-Drucker im LAN-Modus (MQTT über TLS zu einem festgelegten Zertifikat, ab Werk aus) liest den Status und sendet Befehle, nur gegen einen simulierten Drucker auf demselben Rechner erprobt. Dieselben fünf Ansichten zeigen einen erfundenen Drucker oder eine Aufzeichnung (`bambu-state`). Dieses Programm hat noch keinen echten Drucker gelesen oder ihm etwas befohlen. |
| Serververbindung | 🟠 | die Einstellungen der Verbindung und ein Client des Druckerplugins des Servers über den gemeinsamen Client der Suite (Anmeldung, Erneuerung, Wiederholungen, Fehler in acht Sprachen), gegen einen Server im Speicher getestet; nie gegen den echten Server. |
| Slicer | 🟡 | ebene Schichten eines geschlossenen Netzes, Perimeter, geradlinige, Gitter- oder Gyroid-Füllung, massive Außenhäute, Brücken, einfache Stützen, Nähte, variable Breite, G-Code je Dialekt, eine Vorschau nach Schichten als Daten und eine Zeitschätzung mit Beschleunigung; mit Eigenschaftstests an Formen aus festem Seed geprüft (das abgelegte Material entspricht dem Volumen des Teils, nichts verlässt das Bett, keine Temperatur überschreitet eine Grenze); noch kein Druck daraus auf einem Drucker. |
| Kommandozeile | 🟡 | `phoenix-3dp` (`printers`, `info`, `check-profile`, `convert`, `filaments`, `resins`, `slice`, `project`, `version`) führt die Funktionen der Bibliotheken aus und gibt das Ergebnis aus; jeder Fehler kommt als Meldung und mit einem Exit-Code ungleich null zurück. |
| Tests | 🟡 | 1861 Tests bestehen (`cargo test --workspace` + `cargo test --features gui`), mit Normalfällen, Grenzfällen, beschädigten Eingaben und festem Seed, wo Zufall im Spiel ist. |
| Sicherheit | 🟡 | Schlichtes sicheres Rust (`forbid(unsafe_code)`): eine Grenze ist eine Ablehnung und nie eine Kappung; das Token wird nie ausgegeben; nichts gerät bei den Dateien in Panik; keine unabhängige Prüfung. |
| Fenster | 🟠 | Mit `--features gui` geschrieben als andockbarer Rahmen der Suite, mit fünf Arbeitsbereichen (Vorbereiten, Prüfen, Ausführen, Einrichten und Kompakt), deren Bereiche sich entfernen, zurückholen, verschieben, als Reiter gruppieren, schweben lassen und einklappen lassen, und einer Menüleiste: Listen von Druckern und Filamenten mit Filtern, der Plan nach Schichten mit Schieberegler, die Warteschlange des Servers mit einem Start, der eine Bestätigung braucht, ein Not-Halt, änderbare Tastenkürzel, ein Bildmodus (`--shot`), eine 3D-Ansicht des Druckbetts mit schattierten Teilen, ein Teilebereich mit automatischem Ausrichten und Anordnen, Slicen im Hintergrund mit Schätzungen, bearbeitbare Temperaturgrenzen und ein dunkles und ein helles Aussehen; die Anordnung bleibt in der Einstellungsdatei; die Logik wird ohne Bildschirm getestet und das README zeigt Fotos des Fensters, die das Programm selbst auf einem virtuellen Bildschirm aufnimmt, sowie aus dem Modell gezeichnete Bilder der Arbeitsbereiche; keine Person hat das Fenster an einem echten Bildschirm benutzt. Unter der Menüleiste liegt ein Menüband mit vier Ansichten, der Stopp immer zuerst. |
| Echte Hardware | 🔴 | Nicht getestet: nichts davon lief an einem Drucker, nicht einmal an einem Bambu Lab A1 oder P1S. |
| Dokumentation | 🟡 | README in acht Sprachen, das Änderungsprotokoll, der Ordner `docs/` (Architektur, Roadmap, was noch nicht fertig ist, der Server) und die zwei aus `docs/` gezeichneten Bilder. |

## 🎯 Überblick

* **Die Idee:** PHOENIX-3DP ist das 3D-Druck-Programm der PHOENIX-Familie. Der EH3D-Server und seine Clients sind das Zentrum der Suite: Dieses Programm ist ein weiterer Client des Servers, und der eigenständige Modus, der direkt mit einem Drucker spricht, ist eine Option, die standardmäßig aus ist.
* **Die Modelle** (`p3dp-formats`): STL (Text und binär), OBJ und einfaches 3MF werden mit Grenzen für Größe, Dreiecksanzahl und Inhalt eines ZIP-Pakets gelesen; was sich nicht lesen lässt, wird mit dem Namen des Gefundenen abgelehnt. Geschrieben werden binäres STL, OBJ, das eigene 3MF-Paket und G-Code-Dateien. Als 3MF gespeicherte Projekte anderer Programme werden auf Objekte, Platten und einige Einstellungen gelesen (nur lesend, mit Grenzen gegen böswillige Pakete).
* **Die Profile** (`p3dp-profiles`): ein Katalog von 120 Druckermodellen, FDM und Resin, aus öffentlichen Fakten: Bauraum, Düsen, Dialekt, Anbindungsarten, Multimaterial-System und die höchsten Temperaturen (bei den ersten 46 Modellen die Angabe des Herstellers, bei den übrigen die vorsichtigen Grenzen des Programms, und jedes Profil sagt welche). Die Filamente (477: die generischen Profile, die ihre alten Kennungen wie `generic-pla` behalten, und die, die Hersteller veröffentlichen) kommen aus der Datenbank der Druckmaterialien der Suite (`eh3d-printmaterials`), lassen sich nach Hersteller, Material oder Name suchen und werden gegen Drucker und Düse geprüft: ein Paar, das nicht passt, wird mit den Gründen abgelehnt. Sieben generische Harze derselben Datenbank (Standard, wasserwaschbar, zäh, flexibel, gießbar, klar und hochdetailliert) bringen die Belichtungen und den Hub ihrer Art als Ausgangswerte mit. Ein Profil lässt sich über die Kommandozeile bearbeiten: das Ergebnis wird als Ganzes geprüft, ein bearbeitetes Profil ist nicht mehr `verified`, und eine über die Herstellerangabe hinaus angehobene Temperaturgrenze (das Bett eines Bambu Lab A1 mini, 80 C, von Hand auf 100 C) ist erlaubt und wird gemeldet. Jedes Profil sagt, ob es an einer Maschine getestet wurde; keines wurde es.
* **Drucker der Suite und eigene Dateien:** `machines` und `machine` zeigen den Druckerkatalog von EH3D-COMMON (Bambu Lab A1, P1P und P1S, drei Modelle von Creality und zwei von Artillery), jede Angabe mit der Seite des Herstellers, samt Filamenten und Prozessen für den Anfang; seine Angaben gelten bei diesen Modellen vor der Tabelle und die beiden von Artillery kommen hinzu, das Programm bietet also 122 Drucker. `import` übernimmt die Einstellungen eines 3MF-Projekts oder eines eigenen JSON- oder INI-Profils und nennt jeden Schlüssel, den es übernommen, nicht übernommen, nicht verwendet oder nicht gelesen hat; der Wert eines nicht verwendeten Schlüssels wird nie ausgegeben. Nichts wird an einen Drucker gesendet.
* **Die Maschine wird eingehalten:** `slice` nimmt `--process draft|standard|fine|strong` für die Düse, hält Höchstgeschwindigkeit, Höchstbeschleunigung und maximalen Durchfluss des Herstellers ein (eine höhere Geschwindigkeit wird abgelehnt und genannt, nie gekürzt; der Durchfluss verlangsamt eine Bahn, ohne sie dünner zu machen) und fügt Ihren eigenen Start- und End-G-Code mit `--start-gcode` und `--end-gcode` hinzu, Zeile für Zeile gegen Temperaturen und Bauraum geprüft. `fit` sagt ohne Slicen, ob das Teil mit Brim oder Raft passt (auch gedreht), was die Grenzen überschreitet und was auf der Seite des Herstellers noch zu prüfen ist. Nichts davon wurde an einem Drucker erprobt.
* **Der G-Code** (`p3dp-gcode`): Schreiber für Marlin, Klipper, RepRapFirmware und Bambu, jeweils mit sicherem Kopf, Start und Ende; eine nicht erlaubte Temperatur oder Bewegung wird abgelehnt, nie gekappt. Eine Prüfung liest jedes Programm und findet die Zeilen, die die Grenzen eines Modells überschreiten.
* **Die Verbindung** (`p3dp-link`): ein Treiber-Trait, ein normalisierter Zustand (fünfzehn Zustände, Temperaturen, Auftrag, Warnungen) und eine Liste von Befehlen; Moonraker und OctoPrint sind über einen Transport umgesetzt (ein einfacher HTTP-Transport mit der Standardbibliothek und mit Zeit- und Größengrenzen, an einem Socket dieses Computers erprobt) und gegen einen Speicher-Simulator jedes Protokolls getestet. Für Bambu LAN gibt es außerdem eine eigene direkte Verbindung (`p3dp-tls`), ab Werk aus. Außerdem kann sie eine `.3mf`- oder `.gcode`-Datei per FTP über TLS auf den Drucker hochladen (ab Werk aus, jedes Mal bestätigt, bei laufendem Auftrag abgelehnt, mit Grenzen für Größe und Zeit), ein Projekt starten, das schon auf dem Drucker liegt, und seine Kamera lesen; nur gegen einen Simulator erprobt.
* **Der Server** (`p3dp-server-bridge`): die Einstellungen `server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries` und `server_mdns` und ein Client des Plugins `printer3d` des Servers über den gemeinsamen Client der Suite (`eh3d-serverclient`): Aufträge kommen in die Warteschlange und warten, bis eine Person sie startet, die Temperaturgrenzen werden vor dem Senden geprüft, und es gibt den Stopp; gegen einen Server im Speicher getestet.
* **Der Slicer** (`p3dp-slicer`): ebene Schichten eines geschlossenen Netzes, Perimeter, geradlinige, Gitter- oder Gyroid-Füllung mit massiven Außenhäuten, Brücken, einfache Stützen, Nähte, variable Breite, Anheben beim Verfahren, Glätten der Oberseite, Pressure Advance, Schichten, deren Höhe der Form folgt, eine nach innen versetzte erste Schicht gegen den Elefantenfuß, eine Begrenzung des Durchflusses, mehrere Materialien nach Höhe mit Reinigungsturm, G-Code für die Dialekte des Programms über dessen Schreiber und die Vorschau nach Schichten als Daten, mit einer Zeitschätzung, die die Beschleunigung nutzt; er lehnt ab, kappt nie, was nicht aufs Bett passt, eine Temperaturgrenze überschreitet oder kein geschlossenes Netz ist.
* **Der Betrachter** (`p3dp-viewer`): das Modell des 3D-Betrachters ohne Grafikcode: eine Orbit-Kamera mit Perspektive, Auswahl per Klick und per Rahmen auf dem Bett, der Bereich der Schichten und die Linien eines Plans für eine Grafikkarte. Das Zeichnen mit wgpu wird mit dem Fenster gebaut (`--features gui`) und mit `canvas = wgpu` genutzt, standardmäßig aus; auf einem Bildschirm wurde es nicht erprobt.
* **Andere Dateien:** binärer G-Code (`bgcode`) und offene Pakete mit Harzschichten (`.sl1`) werden nur anhand ihrer Köpfe gelesen, mit einer Schätzung der Belichtungszeit; die binären Dateien von Harzdruckern (`.goo` sowie `.cbddlp` und `.ctb` der Version 2) werden nach den öffentlichen Beschreibungen ihrer Formate mit harten Grenzen gelesen: der Kopf, die Pixelgröße, die Schichten und die Belichtungen, nachdem die Läufe jeder Schicht gezählt und die Prüfsumme oder die Verschlüsselung der Beschreibung angewendet wurden; eine `.ctb` der Version 3, mit oder ohne Schlüssel, wird ebenso gelesen, ist aber NICHT an echten Dateien GEPRÜFT und sagt das; `.ctb` der Versionen 4 und 5, `.photon`, `.pwmx`, `.phz`, `.fdg` und `.lys` werden mit `unsupported format (version)` oder `unsupported format (type)` abgelehnt. Die Vorschaubilder einer binären G-Code-Datei werden aufgelistet und das größte kann herausgeholt werden (`project DATEI --thumbnail AUSGABE`); die Werte und Vorschaubilder in den Kommentaren einer einfachen G-Code-Datei (verbrauchtes Filament, Zeit, Schichthöhe) werden genauso gelesen, nur von ihrem Anfang und ihrem Ende. Der G-Code in einer binären G-Code-Datei kann als Text entpackt werden (`project DATEI --extract-gcode AUSGABE`), und `check-profile --gcode` beurteilt ihn wie einen einfachen.
* **Noch nicht fertig:** die Erprobung der 3D-Darstellung der Schichten auf einem Bildschirm, das Bemalen mit Farben, das Live-Bild der Kamera der direkten Bambu-Verbindung (das Fenster nimmt ein Bild nach dem anderen auf) sowie die übrigen Transporte. Der Fahrplan steht in `docs/ROADMAP.md`, das Fehlende in `docs/NOT_YET.md`.

## 🧩 Rolle in EH3D

EH3D-PHOENIX-3DP ist das 3D-Druck-Programm der PHOENIX-Familie der EH3D Fabrication Suite. Heute ist es eine Reihe von Bibliotheken und eine Kommandozeile; das Fenster wird mit `--features gui` gebaut. Der Server `eh3d-server` und seine Clients sind das Zentrum der Suite: Drucker, Warteschlange und Berechtigungen sollen im Server leben (dort bedient es das Plugin `printer3d`), und dieses Programm spricht mit ihm über die gemeinsamen Einstellungen der Suite. Siehe [docs/SERVER.md](docs/SERVER.md).

## 🏛️ Architektur

<p align="center">
  <img src="images/architecture.svg" alt="Architektur von EH3D-PHOENIX-3DP: wer es nutzt, was es enthält und wovon es abhängt" width="100%">
</p>


Wie die Teile dieses Repositorys zusammenpassen: wer es nutzt, was es enthält und wovon es abhängt. Das Bild wird aus `docs/architecture.json` gezeichnet und gegen den Code geprüft.

## 🖼️ Screenshots

Fotos des Fensters, vom Programm selbst mit seinem Bildmodus aufgenommen (`--shot --demo`: ein Modell und ein Server aus dem Speicher, sodass nichts einen Drucker erreicht):

<p align="center">
  <img src="images/screenshots/prepare.png" alt="Vorbereiten: die Druckeinstellungen mit dem Ausgangsprozess, eigenem Start- und End-G-Code und dem, was begrenzt wurde, das Modell auf dem Bett und die Objekte" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/preview.png" alt="Vorschau: das geslicte Modell, die Legende des G-Codes, die Druckeinstellungen sowie Zeit, Filament, Kosten und Schichten" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/device.png" alt="Gerät: die Maschinen des Servers, der Zustand der simulierten Maschine und die Warteschlange" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/project.png" alt="Projekt: Speichern, Öffnen und Exportieren, die Einstellungen des Fensters und die Tastenkürzel" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/attachments.png" alt="Anhänge: ein geöffnetes Suite-Projekt mit der Liste seiner Anhänge, ein als gefährlich markiertes Dokument mit Makros und das Projekt sichtbar unter der oberen Leiste" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/program.png" alt="Suite-Projekt: sein G-Code mit gezählten Zeilen, gegen den Drucker geprüften Temperaturen und Bewegungen, einem gemeldeten Befehl, der in die Maschine eingreift, und einer von oben gezeichneten Schicht" width="100%">
</p>

<p align="center">
  <img src="images/layouts/prepare.svg" alt="Arbeitsbereich Vorbereiten: oben die Menüleiste; links Druckeinstellungen und Materialien als Reiter, in der Mitte die 3D-Ansicht über der Konsole und dem G-Code, rechts Objekte und Drucker als Reiter." width="100%">
</p>

<p align="center">
  <img src="images/layouts/review.svg" alt="Arbeitsbereich Prüfen: die 3D-Ansicht und die Schichtvorschau als Reiter, rechts die G-Code-Legende über den Druckeinstellungen." width="100%">
</p>

<p align="center">
  <img src="images/layouts/run.svg" alt="Arbeitsbereich Ausführen: das Gerät (der Server und seine Maschinen), der Zustand der Maschine und die Warteschlange nebeneinander." width="100%">
</p>

<p align="center">
  <img src="images/layouts/setup.svg" alt="Arbeitsbereich Einstellungen: das Projekt und die Fenstereinstellungen mit den Anhängen als zweitem Reiter, darunter die Konsole." width="100%">
</p>

<p align="center">
  <img src="images/layouts/compact.svg" alt="Arbeitsbereich Kompakt: eine einzige Reitergruppe mit der 3D-Ansicht und den Druckeinstellungen." width="100%">
</p>

Zeichnungen der Werksanordnung jedes Arbeitsbereichs, aus dem Modell des Fensters erzeugt (`cargo run --example workspace_pictures`): die Menüleiste und die Gruppen der Panels mit ihren Reitern. Fotos und Zeichnungen werden vom Workflow `Window pictures` erneuert.

## ✨ Funktionen

* **Eine Grenze ist eine Ablehnung:** eine nicht erlaubte Temperatur oder Bewegung ist ein Fehler, der Wert und Grenze nennt, nie ein zurechtgekappter Wert; Schreiber, Treiber und Prüfung halten sich daran.
* **Nichts startet von selbst:** die Anfragen an die Warteschlange des Servers sagen `auto_start: false` und verlangen eine Bestätigung; rohes G-Code ist standardmäßig aus und läuft, wenn an, Zeile für Zeile unter denselben Grenzen.
* **Ein Zustand für alle Protokolle:** fünfzehn normalisierte Zustände, Temperaturen, Auftrag und Warnungen, mit dem Originaltext des Druckers getrennt, sodass der Rest des Programms eine Sprache spricht.
* **Simulatoren für die Tests:** jedes Protokoll hat einen Speicher-Simulator mit Fehlern auf Abruf (keine Verbindung, Zeitüberschreitung, 503); so werden Wiederholungen, Ablehnungen und Abschaltungen ohne Netzwerk getestet.
* **Ein Fenster wie bei einem Slicer:** fünf Arbeitsbereiche (Vorbereiten, Prüfen, Ausführen, Einrichten und Kompakt) im andockbaren Rahmen der Suite; Bereiche für Drucker, Filament und Prozess; eine 3D-Ansicht des Druckbetts mit den Teilen als schattierten Körpern; die Zahlen jedes Teils (Platz, Drehung, Größe), automatisch ausrichten und anordnen; Slicen im Hintergrund mit den Schätzungen unten; ein dunkles und ein helles Aussehen. Die Bereiche lassen sich entfernen, zurückholen, verschieben, als Reiter gruppieren, schweben lassen und einklappen, die Anordnung steht in der Einstellungsdatei, und eine Menüleiste hat Datei, Bearbeiten, Ansicht, Werkzeuge, Fenster und Hilfe. Die Logik wird ohne Bildschirm getestet; das Fenster selbst wurde von keiner Person auf einem Bildschirm angesehen.
* **Clean Room und eigene Grafik:** aus öffentlichen Protokollen, Handbüchern und Fakten geschrieben; kein Code, Text, Symbol oder Profildatei eines anderen Slicers; jedes Profil sagt `verified = false`, bis es getestet wurde.
* **Acht Sprachen:** die Texte des Programms und die Dokumentation gibt es auf Englisch, Spanisch, Deutsch, Französisch, Italienisch, Japanisch, Chinesisch und europäischem Portugiesisch.
* **Kein unsicherer Code:** `#![forbid(unsafe_code)]` in jedem Crate.
* **Vom Modell zur Datei des Druckers:** das Teil kann auf dem Bett gedreht, skaliert und kopiert werden, einzelne Einstellungen lassen sich ändern, ein Ausgangsprozess wählen und eigener Start- und End-G-Code hinzufügen; was nach dem Drucker begrenzt wird, wird mit Grund gesagt. Für einen Bambu-Drucker schreibt ein Name auf `.gcode.3mf` das Paket (G-Code, Prüfsumme, Bild, Kennzahlen), das `project` prüft und öffnet. Kein Drucker hat bisher eines erhalten: der Hersteller veröffentlicht den Aufbau nicht vollständig.
* **Suite-Projekt (`.eh3d`) mit Anhängen:** eine Datei mit einem Zweig je Programm der Suite, von dem dieses Programm nur `3dp/` schreibt: die Teile mit ihrer Lage, die Slice-Einstellungen, Drucker, Filament und den G-Code des Slicens. Es steht unter Datei > Suite-Projekt und im Befehl `project`: öffnen, speichern, speichern unter, ein Modell oder Programm mit erhaltenem Original und Bericht importieren, ein Modell aus einem anderen Zweig mit einer Referenz übernehmen, die Änderungen der Quelle meldet, und einen Zweig entpacken; vor einem Schreiben, das eine Signatur entfernen oder hier nicht Gelesenes ändern würde, wird gefragt, und ein inzwischen von einem anderen Programm gespeichertes Projekt wird nicht überschrieben. Das Panel «Anhänge» hält Datenblätter, Handbücher, Dokumente und andere Projekte in der Datei und zeigt sie an (PDF-Seiten mit der PDFium-Bibliothek des Pakets, Bilder, Text und den Text von Office-Dokumenten); Programme, Skripte, Dateien mit Makros, Archive und unbekannte Typen fragen nach, bevor sie das Projekt verlassen, nichts wird ausgeführt und nichts heruntergeladen. Das Projekt behält auch Ihren Start- und End-G-Code und Ihr Prozessprofil: Das Fenster zeigt, was sie gegenüber Ihren Werten ändern, und verwendet sie nur, wenn Sie zustimmen; `slice` verwendet sie und gibt die Unterschiede aus (`--no-project-extras` lässt sie weg). Der G-Code eines Projekts wird angezeigt, seine Temperaturen mit den Grenzen des Druckers verglichen (der Befehl `project open` tut dasselbe), und nicht in den Plan geladen; nichts wird an einen Drucker gesendet. Nicht von einer Person am Bildschirm erprobt. Seine Schichten lassen sich einzeln zeichnen, jede Bewegung wird gegen den Bauraum geprüft, und Befehle, die in die Maschine selbst eingreifen, werden aufgelistet (auch `project layers` und `check-profile --gcode`). Ein Projekt kann Ihr Druckerprofil mitführen, das Grenzen und Bauraum nur senken kann.
* **Feinere Qualitätseinstellungen:** langsamere und gekühlte Wände, wo sie überhängen, Trennschichten der Stützen, Temperaturen der ersten Schicht, Überlappung der Füllung, Außenwand zuerst, Naht in der schärfsten Ecke, Rückzug nur über Wände, Wischen beim Rückzug, Pausen vor gewählten Schichten, Fortschrittsmarken und eine Mindestlänge der Schürze; sie stehen in der Einstellungsdatei und im Abschnitt «Qualität» des Fensters. Alle sind aus, solange man sie nicht verlangt, außer den Fortschrittsmarken, und mit keiner wurde gedruckt.
* **Ein Bambu-Lab-Drucker ohne Server:** Mit `bambu_direct = on`, Adresse und Seriennummer spricht das Programm im LAN-Modus mit dem Drucker. Das Zertifikat ist über seinen Fingerabdruck festgelegt (oder wird bei der ersten Verbindung gemerkt, wenn Sie das einschalten), der Zugangscode liegt im Schlüsselbund des Systems. Stopp, Pause und Licht gibt es immer; Heizen, Bewegen, Extrudieren und das Starten eines Auftrags sind aus, bis Sie jedes einzeln einschalten, und jeder solche Befehl wird bestätigt und während eines laufenden Auftrags abgelehnt (das Ausschalten einer Heizung wird nicht abgelehnt). Nur gegen einen Simulator erprobt, nie gegen einen echten Drucker. Fenster und Kommandozeile laden auch eine Datei hoch und nehmen ein Bild der Kamera auf; das Hochladen ist aus, bis Sie es einschalten, und fragt jedes Mal nach, und nach dem Senden einer `.3mf` bietet das Fenster die Platten mit G-Code an.
* **Ein Menüband nach Aufgaben:** vier Ansichten (Vorbereiten, Vorschau, Drucker und Projekt) mit Text auf jeder Schaltfläche und eigenen Zeichnungen; eine Schaltfläche erscheint nur, wenn sie benutzbar ist, Fehlendes steht gesondert und deaktiviert, und der Stopp steht immer an erster Stelle.
* **Mehrere Materialien, Kollisionen nach Form und andere Programme:** `slice --tools` schneidet mit je einem Filament des Katalogs pro Werkzeug, einem Reinigungsturm und, bei einem Werkzeugwechsler, den Versätzen der Köpfe (dieselben vier Zeilen stehen im Materialfenster), und das Paket listet ein Filament pro Werkzeug; `check-sequence` hält Kopf und Portal gegen die Höhen der schon fertigen Teile; `export-project` schreibt das Modell mit den Einstellungen des Auftrags als Projekt der Prusa- oder der Orca-Familie. Nichts davon wurde an einem Drucker erprobt oder in jenen Programmen geöffnet.
* **Eigene Drucker in einer Ansicht:** Tragen Sie Ihre Moonraker-, OctoPrint-, PrusaLink- (Digest oder API-Schlüssel) und Duet-Drucker in die Einstellungsdatei ein, und `my-printers status` oder der Reiter Gerät des Fensters zeigt sie zusammen mit den Maschinen des Servers. Auf der Kommandozeile endet `status` mit 1, wenn kein Drucker der Liste antwortet. Aus, bis `myprinters_network = on` gesetzt ist; die Befehle der Kommandozeile (Pause, Fortsetzen, Abbrechen, Stopp, Start, geprüfte G-Code-Datei senden) sind aus bis `myprinters_orders = on`, und jeder braucht `--yes`. Schlüssel bleiben im Schlüsselbund des Systems oder in `EH3D_PRINTER_KEY_N`, nie in einer Datei. Nur mit Testservern erprobt, nie an einem echten Drucker. Eine `https://`-Adresse wird nur mit `myprinters_tls = on` (ab Werk aus) und nur zu dem in `myprinter_N_fingerprint` eingetragenen Zertifikat gelesen; `my-printers fingerprint N` zeigt es zum Vergleichen. Der Reiter Gerät kann einen Drucker außerdem fortlaufend über den sicheren WebSocket verfolgen, die Direktverbindung zu einem Bambu listet dessen Dateien und liest die Platten eines Pakets (`bambu_allow_files_read`, ab Werk aus, nur Lesen), der Abschnitt für mehrere Materialien nimmt eine Bemalungsdatei des Modells an, und ein Projekt bewahrt eigene Filament- und Prozessprofile auf. Bringt ein Projekt ein Filament mit dem Namen eines der Datenbank und anderen Werten mit, werden die Unterschiede gezeigt und Sie wählen, welches gilt (im Fenster oder mit `project open --filament-choice database|project`); ohne Rückfrage gilt das der Datenbank, und es wird gesagt. `slice` nimmt auch ein Projekt (`slice FILE.eh3d`) und verwendet dessen Filament nach derselben Regel. Ihre Wahl wird im Projekt gespeichert, und gefragt wird nur wieder, wenn sich die Werte ändern.

## 🔒 Sicherheit und Schutz

| Bedrohung | Schutz |
|---|---|
| Eine beschädigte, abgeschnittene oder feindliche Modelldatei | Größen werden vor jeder Zuweisung geprüft; Dreiecke, Eckpunkte, Ausdehnung, Einträge eines ZIP-Pakets und ihre entpackte Größe sind begrenzt, eine Bombe wird abgelehnt; Fuzz-Tests schneiden gültige Dateien an jeder Stelle ab und füttern Müll, und nichts darf in Panik geraten |
| Ein Paket mit einer Überraschung (ein negatives Teil, ein Objekt, das sich selbst enthält, zu viele Komponenten, deklarierte Entitäten) | es wird benannt und abgelehnt, nie übersprungen; eine deklarierte XML-Entität ist ein Fehler |
| Eine Temperatur über dem, was das Modell erlaubt | wird mit Wert und Grenze abgelehnt; nie auf die Grenze gekappt; dieselbe Regel in Schreibern, Treibern und Prüfung |
| Eine Zeile rohes G-Code, die die Grenzen umgeht | standardmäßig aus; Zeile für Zeile; gegen dieselben Grenzen wie alles andere geprüft |
| Ein Dateiname oder eine Kennung, die in einen Pfad oder Befehl gelangt | keine Ordner, kein `..`, keine Steuerzeichen, nur bekannte Endungen, Prozentkodierung dessen, was in einen Pfad kommt |
| Das Token des Servers oder der Schlüssel eines Druckers in einem Log oder auf einem Bildschirm | in einem Typ gehalten, der `***` ausgibt; die Einstellungen werden mit verborgenem Token gezeigt |
| Eine Warteschlange, die einen Auftrag von selbst startet | die Anfragen sagen `auto_start: false` und verlangen Bestätigung; ob der Server Aufträge selbst starten darf, ist seine Richtlinie |
| Ein wackeliges Netzwerk | Wiederholung nur, wo nichts doppelt geschehen könnte: eine abgelehnte Verbindung wird für jede Anfrage wiederholt, eine Zeitüberschreitung nur bei Anfragen, die erneut gesendet werden dürfen, nie bei einem POST |
| Unsichere Speichernutzung | schlichtes sicheres Rust mit `forbid(unsafe_code)` |
| Ein ungewollter Befehl an einen eigenen Drucker, oder sein Schlüssel in einer Datei oder an eine andere Adresse gesendet | Lesen und Befehle sind standardmäßig aus; jeder Befehl braucht `--yes` und einen passenden Zustand; eine gesendete Datei wird gegen die Grenzen des Profils geprüft; kein Befehl setzt selbst eine Temperatur oder bewegt eine Achse; der Schlüssel steht nie in einer Datei und wird im Schlüsselbund für eine Familie und Adresse gespeichert. Die Verbindung ist unverschlüsseltes HTTP: Wer im selben Netz ist, kann sie lesen und ändern |
| Ein Befehl an den Drucker, den niemand geben wollte, oder jemand anderes unter seiner Adresse | die direkte Verbindung ist aus; das Zertifikat ist festgelegt, ein anderes erhält kein einziges Byte; Heizen, Bewegen, Extrudieren und Starten sind aus, werden einzeln bestätigt und mit dem Zustand des Druckers abgeglichen; der Zugangscode bleibt im Schlüsselbund |

**Was nicht verteidigt wird:** ein sauber geschriebenes Programm ist noch kein Programm, das sicher auszuführen ist. Die Grenzen sind die, die die Hersteller nennen, und wurden an keiner Maschine geprüft; die Treiber kennen nur Simulatoren; es gab keine unabhängige Prüfung. Melde eine Schwachstelle privat (siehe [SECURITY.md](SECURITY.md)).

## 🔌 Schnittstellen

Die Bibliotheken sind `p3dp_core`, `p3dp_formats`, `p3dp_profiles`, `p3dp_gcode`, `p3dp_link`, `p3dp_server_bridge`, `p3dp_slicer` und `p3dp_viewer`; das Programm ist die Bibliothek `eh3d_phoenix_3dp` und die Kommandozeile `phoenix-3dp`. Jeder Befehl gibt sein Ergebnis auf der Standardausgabe aus und meldet einen Fehler auf der Fehlerausgabe mit einem Exit-Code ungleich null (1 bei Misserfolg des Gewünschten, 2 bei einem Fehler im Befehl). Der einzige Netzwerkzugriff ist der Transport der Treiber und der Serververbindung, und nur auf eine angegebene Adresse.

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

## ⚙️ Konfiguration

Die Einstellungen sind eine Datei mit Zeilen `Schlüssel = Wert` (`--config DATEI`): die Grenzen der Leser (`limit_*`), die Verbindung zum Server (`server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries`, `server_mdns`, `server_max_answer_mib`), `direct_mode` (eigenständig, standardmäßig aus), `lang` und `default_printer`, die Preise (`price_filament_per_kg`, `price_resin_per_litre`, `resin_waste_percent`), der Bericht (`report_slowest_layers`, `report_short_layer_s`), die Warteschlange (`queue_refuse_duplicates`, `queue_max_waiting`) und wie weit eine einfache G-Code-Datei durchsucht wird (`limit_gcode_head_kib`, `limit_gcode_tail_kib`, `limit_gcode_thumbnails`), die Grenzen der Karte des Druckbetts, die `mesh` beurteilt (`mesh_max_range_mm`, `mesh_max_step_mm`, `mesh_limits_<Drucker-ID> = BEREICH,SPRUNG` für einen Drucker, und `mesh_strict`: aus, eine Überschreitung ist eine Warnung; ein, ein Fehler). Ein Druckerprofil ist eine weitere Datei derselben Art (`examples/my-printer.cfg`). Ein unbekannter Schlüssel oder ein Wert außerhalb des Bereichs ist ein Fehler, der seine Zeile nennt; alle Vorgaben sind vorsichtig. Siehe `examples/phoenix-3dp.cfg`. Das Fenster hält seine eigenen Entscheidungen in derselben Datei fest: `theme` (`dark` oder `light`), `grid_mm`, `arrange_gap_mm`, `arrange_on_add`, `ui_hints`, `canvas` (`lines` oder `wgpu`: womit die Schichten der Vorschau gezeichnet werden, ab dem nächsten Start), `peek_wall_alpha` (wie undurchsichtig die Wände der Vorschau sind, wenn man hineinsieht), die Anordnung der Bereiche in Zeilen, die mit `dock.` beginnen, und für jeden Drucker, dessen Temperaturgrenzen geändert wurden, `printer_limits_<id>`. Die Grenzen der Anhänge eines Projekts sind `attachments.max_mb` (die größte Datei, die angehängt oder entnommen wird, 1024) sowie `viewer.max_attachment_mb`, `viewer.max_pdf_mb`, `viewer.max_image_mb`, `viewer.max_text_mb`, `viewer.max_office_mb` und `viewer.max_preview_mb` (was im Programm angezeigt wird), jeweils eine ganze Zahl von 1 bis 4096. Der Schlüssel dieses Arbeitsplatzes (`server_station_key`, nur schreibbar, im Abschnitt Server) wird mit der Anmeldung gesendet, damit der Server sie als in der Werkstatt erfolgt zählt; eine `https://`-Adresse wird nur mit dem per Fingerabdruck verankerten Zertifikat des Servers erreicht (`server_tls_pin`; `server_tls_pinning = off` nimmt jedes Zertifikat, nur für einen Prüfstand). Der Token des Servers wird im Schlüsselbund des Systems aufbewahrt (Windows-Anmeldeinformationsverwaltung, macOS-Schlüsselbund oder Secret Service), nicht in der Einstellungsdatei; ein Token in der Datei wird beim ersten Mal dorthin verschoben. Ohne Schlüsselbund bleibt er in der Datei, nur für ihren Besitzer lesbar, mit einer Warnung (`server_token_keychain = off` lässt ihn in der Datei). Die direkte Verbindung zu einem Bambu-Lab-Drucker hat eigene Schlüssel, ab Werk alle aus oder vorsichtig: `bambu_direct`, `bambu_host`, `bambu_serial`, `bambu_port`, `bambu_fingerprint`, `bambu_remember_certificate`, `bambu_timeout_s`, `bambu_refresh_s`, `bambu_allow_heat`, `bambu_allow_motion`, `bambu_allow_extrusion`, `bambu_allow_start`, `bambu_max_move_mm`, `bambu_max_extrude_mm`, `bambu_max_nozzle_c`, `bambu_max_bed_c`, `bambu_min_extrude_c`, `bambu_allow_upload`, `bambu_ftps_port`, `bambu_upload_timeout_s`, `bambu_max_upload_mb`, `bambu_camera_port`. Der Zugangscode gehört nie dazu.  Der sichere WebSocket (`wss://`) zu einem Moonraker- oder OctoPrint-Drucker hat `wss_link`, `wss_family`, `wss_host`, `wss_port`, `wss_path`, `wss_fingerprint` und `wss_timeout_s`: standardmäßig aus, er verbindet sich nur mit dem Zertifikat, dessen Fingerabdruck eingetragen ist, und nie ohne einen. Der Befehl `wss` und der Abschnitt «Sichere Verbindung» des Geräte-Reiters nutzen ihn: Das Zertifikat einer ersten Nutzung wird angezeigt und erst gespeichert, wenn Sie seinen Fingerabdruck zurückgeben (oder ankreuzen, dass Sie ihn verglichen haben), ein anderes wird nie darübergeschrieben, und der API-Schlüssel kommt aus der Variablen `EH3D_WSS_API_KEY` oder wird für diesen Lauf eingetippt und nie gespeichert. Die geführten Kalibrierungen haben eigene Schlüssel mit vorsichtigen Werten für eine 0,4-mm-Düse und PLA: `calibration_nozzle_mm`, `calibration_layer_mm`, `calibration_filament_mm`, `calibration_nozzle_c`, `calibration_bed_c`, `calibration_speed_mm_s`, `calibration_fan_pct`, `calibration_max_flow_mm3_s`, `calibration_max_retract_mm`, `calibration_max_accel_mm_s2`, `calibration_tower_mm`; `toolset_max_offset_mm` ist der größte Versatz eines Kopfes eines Werkzeugwechslers, der angenommen wird (40). `collision_settings` nennt die Einstellungsdatei der Prüfung der Druckreihenfolge der Teile (die Maße von Kopf und Portalbrücke; leer: vorsichtige Werte, die nicht von einem Hersteller stammen). Die selbst gelesenen Drucker haben eigene Schlüssel: `myprinters_network` und `myprinters_orders`, `myprinters_tls` (beide aus) und für jeden Drucker N von 1 bis 32 `myprinter_N_name`, `myprinter_N_family` (`moonraker`, `octoprint`, `prusalink` oder `duet`), `myprinter_N_address`, `myprinter_N_fingerprint`, `myprinter_N_profile` (nötig zum Senden von Dateien) und für PrusaLink `myprinter_N_auth` (`digest` oder `key`) und `myprinter_N_user`.

Wird das Fenster (Schließfeld oder Beenden) geschlossen, während Düse oder Druckbett des Druckers der direkten Verbindung eingeschaltet sind, wird zuerst gefragt: stoppen und beenden (beide Heizungen werden ausgeschaltet und das Fenster schließt, sobald der Drucker es bestätigt; gewartet wird `leave_stop_wait` Sekunden, ohne Angabe 10, von 1 bis 600) oder weiterarbeiten; ohne diese Bestätigung werden ein neuer Versuch, Weiterarbeiten oder Beenden ohne sie angeboten. Läuft auf dem Drucker ein Druck (Vorbereitung, Druck oder Pause), sagt das Fenster, dass der Druck beim Schließen auf dem Drucker weiterläuft: schließen oder weiterarbeiten; nichts wird gestoppt und kein Stopp angeboten. Ein Auftrag auf dem EH3D-Server läuft weiter und wird nicht erfragt. Nur mit dem simulierten Drucker erprobt.

## 🚀 Schnellstart

Du brauchst eine stabile Rust-Toolchain (1.88 oder neuer). Klone zuerst EH3D-COMMON neben dieses Repository: von dort kommt der gemeinsame Client des Servers.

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

Im Fenster erhalten die Menüeinträge ohne `key_`-Zeile ihre Tasten aus Zeilen `key.<Eintrag> = <Kürzel>` oder `none` der Einstellungsdatei, zum Beispiel `key.edit.orient = Ctrl+F5`; eine Zeile, die eine bereits belegte Taste nimmt, in ein Textfeld getippt werden könnte oder Escape, Enter oder Strg+A verwendet, wird abgelehnt und die Statuszeile sagt warum. Ein vom Fenster geschriebenes 3MF-Projekt oder eine G-Code-Datei, die ein anderes Programm seitdem geändert hat, wird nicht ohne zweiten Befehl überschrieben. **Werkzeuge > Über neue Versionen informieren** (aus, bis Sie es einschalten) fragt höchstens einmal am Tag bei GitHub nach der neuesten Veröffentlichung und prüft deren signierten Datensatz; es lädt und installiert nichts und sendet nichts über Sie oder Ihre Dateien.

## 🧪 Tests

Die Suite hat 1861 Tests (`cargo test --workspace` + `cargo test --features gui`, in der CI unter Windows und Linux ausgeführt), mit festem Seed, wo Zufall im Spiel ist. Sie prüfen die Normalfälle, die Grenzfälle und beschädigte Eingaben: abgeschnittene Dateien, Müll und feindliche Header lösen nie eine Panik aus, und keine Temperatur eines Druckers des Katalogs überschreitet ihre Grenze. Die CI führt außerdem `cargo fmt --all --check`, `cargo clippy` mit Warnungen als Fehler und `python -I tools/ci_validate.py` aus.

## 🏗️ Build und Veröffentlichung

Die Version steht in `Cargo.toml` und in `eh3d.project.json`; jede Version hat ihren Eintrag in [CHANGELOG.md](CHANGELOG.md). `build.bat` / `build.sh` bauen das Programm, `test.bat` / `test.sh` führen die Tests aus und `run.bat` / `run.sh` starten es mit einem Beispiel. Veröffentlichungen erscheinen auf GitHub mit fertigen Programmen für Windows (64 und 32 Bit), Linux (64 Bit) und macOS (Apple Silicon und Intel): jedes Paket, `phoenix-3dp-<Version>-<System>.zip` oder `.tar.gz`, kommt mit seinen Dateien `.sha256` und `.sig`. Die Pakete enthalten neben dem Programm die PDF-Bibliothek des Anhang-Betrachters (PDFium) mit ihren Lizenzen und Hinweisen.

## 📂 Struktur des Repositorys

<p align="center">
  <img src="images/repository-structure.svg" alt="Struktur des Repositorys EH3D-PHOENIX-3DP" width="100%">
</p>

<details>
<summary>Textversion des Baums</summary>

```text
EH3D-PHOENIX-3DP/
├── crates/
│   ├── p3dp-core/                               Einheiten, Netz und Prüfungen, Grenzen, JSON, Einstellungen
│   ├── p3dp-formats/                            Leser für STL, OBJ, 3MF, Projekte, bgcode, G-Code-Kommentare und Harz; Schreiber, ZIP, PNG
│   ├── p3dp-profiles/                           Drucker aus öffentlichen Fakten, Filamente, Harze, die Profildatei und ihre Änderungen
│   ├── p3dp-gcode/                              G-Code-Schreiber für vier Dialekte, die Programmprüfung
│   ├── p3dp-link/                               Treiber, normierter Zustand, TCP, Simulatoren, Bambu LAN und seine Befehle
│   ├── p3dp-tls/                                das TLS der direkten Druckerverbindung
│   ├── p3dp-server-bridge/                      Einstellungen der Serververbindung, Client des Plugins, Regeln und Übersicht der Warteschlange
│   ├── p3dp-slicer/                             der Slicer: Schichten, Umfänge, Füllung, Brücken, Stützen, Skirt, Brim, Raft, G-Code
│   └── p3dp-viewer/                             das Modell des 3D-Betrachters: Kamera, Auswahl, Schichten, Leerfahrten
├── src/
│   ├── lib.rs                                   die Bibliothek des Programms: was Kommandozeile und Fenster nutzen
│   ├── main.rs                                  die Kommandozeile und der Start des Fensters
│   ├── cli.rs                                   die Befehle: printers, info, check-profile, convert, filaments, resins, slice, project, version
│   ├── eh3dfile.rs                              der Zweig 3dp/ eines Suite-Projekts
│   ├── eh3dcli.rs                               die Befehle eines Suite-Projekts
│   ├── gui/suite.rs                             das Fenster des Suite-Projekts
│   ├── app_state.rs                             der Zustand des Fensters ohne Fenster: Reiter, Drucker, Modell, Berichte, simuliertes Gerät
│   ├── bambu_view.rs                            Bambu-Lab-Panels nur lesend: Status, Temperaturen, AMS, Fehler
│   ├── hms_plain.rs                             die Gesundheitscodes eines Bambu-Lab-Druckers in einfachen Worten
│   ├── bambu_files.rs                           Hochladen und Kamera der direkten Verbindung für das Fenster, jeweils in eigenem Thread
│   ├── wss_link.rs                              Einstellungen des sicheren WebSocket und erste Nutzung eines Zertifikats
│   ├── wss_cli.rs                               der Befehl wss
│   ├── wss_view.rs                              was das Fenster mit der sicheren Verbindung tut
│   ├── wss_words.rs                             Texte der sicheren Verbindung in acht Sprachen
│   ├── my_printers.rs                           eigene Drucker: Einstellungen, Schlüssel, eine Ansicht und bestätigte Befehle
│   ├── mine_cli.rs                              der Befehl my-printers
│   ├── mine_words.rs                            die Texte zu den eigenen Druckern in acht Sprachen
│   ├── gui/fleet.rs                             die gemeinsame Ansicht aller Drucker im Fenster
│   ├── ribbon.rs                                was das Menüband des Fensters enthält
│   ├── glyphs.rs                                die Zeichnungen der Schaltflächen
│   ├── config.rs                                die Einstellungsdatei: Grenzen, Serververbindung, Sprache, Standarddrucker, Preise, Bericht und Warteschlange
│   ├── demo.rs                                  das Demomodell für die Bilder: ein aus wenigen Radien gedrehter Pokal
│   ├── device.rs                                die Drucker des Servers, die Warteschlange und ihre Regeln, ein bestätigter Start, der Not-Halt
│   ├── i18n.rs                                  die Texte des Programms in den acht Sprachen
│   ├── keys.rs                                  die Tastenkürzel: das Schema der Familie, ein eigenes und die Änderungen
│   ├── lists.rs                                 die Listen der Drucker und der Filamente mit ihren Filtern
│   ├── limits_ui.rs                             die Temperaturgrenzen eines Druckers bearbeiten und behalten, mit den Hinweisen zu einer Änderung
│   ├── look.rs                                  die Farben, das Zeichen und die Zeichnungen des Fensters und seine Anordnung nach Größe
│   ├── objects.rs                               die Teile auf dem Druckbett: platzieren, drehen, skalieren, ausrichten, anordnen
│   ├── outside.rs                               vom Fenster geschriebene Dateien, die ein anderes Programm geändert hat
│   ├── panels.rs                                die Bereiche, Arbeitsbereiche und Menüs des Fensters als Daten
│   ├── preflight.rs                             was vor dem Drucken zu prüfen ist, aus der Materialdatenbank
│   ├── preview.rs                               Slicen im Fenster, der Schichtenregler, der Plan auf dem Bildschirm, der Bericht
│   ├── project.rs                               das Projekt: ein Modell und sein Drucker im eigenen 3MF-Paket
│   ├── report.rs                                die Worte der Berichte: Slicing, Harz, Vorschaubilder und Profiländerungen, in den acht Sprachen
│   ├── server_ui.rs                             die Einstellungen des Servers, der Zustand der Verbindung und die Anmeldung über das Panel der Suite
│   ├── shade.rs                                 das massive Aussehen der 3D-Ansicht: schattierte Polygone, das Druckbett, die Standardansichten und das Auswählen
│   ├── shot.rs                                  der Bildmodus des Fensters (--shot) und die PNG-Datei, die er schreibt
│   ├── slice_job.rs                             Slicen im Hintergrund und die Schätzung des Fortschrittsbalkens
│   ├── studio.rs                                der Arbeitstisch von Vorbereiten: Teile, Kamera, Slicen im Hintergrund, Schätzungen
│   ├── userkeys.rs                              die Tasten, die der Benutzer den übrigen Menüeinträgen gibt
│   ├── view.rs                                  die Orbit-Kamera, die ein Netz in Linien für die Vorschau umwandelt
│   └── gui.rs                                   das Fenster (egui, Feature gui): Leisten, Bereiche und 3D-Ansicht; gibt weiter, was die Person tut
├── tests/
│   ├── end_to_end.rs                            Tests von einem Modell über ein Programm zu einem simulierten Drucker
│   ├── bambu_direct.rs                          die direkte Verbindung gegen einen simulierten Drucker über TLS
│   ├── bambu_upload.rs                          Hochladen, Projektstart und Kamera gegen einen simulierten Drucker über TLS
│   ├── wss_link.rs                              die sichere Verbindung gegen einen TLS-Server auf diesem Rechner
│   ├── my_printers.rs                           eigene Drucker gegen Testserver auf diesem Rechner
│   ├── eh3dfile.rs                              Tests des Suite-Projekts
│   ├── examples.rs                              Tests, dass die Dateien in examples/ mit den Befehlen funktionieren
│   ├── fuzz.rs                                  Fuzz-Tests mit festem Seed: abgeschnittene, beschädigte und feindliche Dateien
│   ├── readme.rs                                Tests, dass die READMEs die Wahrheit sagen: Zahl der Tests und Befehle
│   ├── safety.rs                                Tests, dass keine Temperatur eines Druckers des Katalogs ihre Grenze überschreitet
│   └── reqs.rs                                  Tests des Anforderungsregisters
├── examples/
│   ├── cube-20mm.stl                            ein 20-mm-Würfel als Text-STL
│   ├── cube-20mm.obj                            derselbe Würfel als OBJ
│   ├── phoenix-3dp.cfg                          die Einstellungsdatei mit allen Schlüsseln und Vorgaben
│   ├── my-printer.cfg                           ein von Hand geschriebenes Druckerprofil (eine Klipper-Maschine)
│   ├── job-safe.gcode                           ein Programm, das die Grenzen dieses Profils einhält
│   ├── job-too-hot.gcode                        ein Programm, das sie in zwei Zeilen überschreitet
│   ├── start-prime-line.gcode                   ein Beispiel für eigene Startzeilen
│   ├── end-park.gcode                           ein Beispiel für eigene Endzeilen
│   └── bambu-capture.json                       von Hand geschriebene Aufzeichnung von Bambu-Lab-Nachrichten
├── docs/
│   ├── REQUIREMENTS.md                          das Register der Anforderungen: Stand, Nachweis und Test jeder einzelnen
│   ├── SCOPE.md                                 wofür es da ist, was es nicht tut und was es nie entscheidet
│   ├── STATUS.md                                was es gibt, was fehlt und was offen ist
│   ├── THREAT_MODEL.md                          das Bedrohungsmodell: was geschützt wird, wem nicht getraut wird
│   ├── ARCHITECTURE.md                          das Programm Crate für Crate
│   ├── ROADMAP.md                               die neun Schritte von der Basis zum vollständigen Programm
│   ├── NOT_YET.md                               was noch nicht gemacht ist und was jeder Teil braucht
│   ├── SERVER.md                                wie das Programm zum EH3D-Server passt
│   ├── architecture.json                        Daten des Architektur-Bildes
│   └── structure.json                           Daten des Struktur-Bildes
├── tools/                                       CI-Prüfung, README-Prüfung und die Bildwerkzeuge
├── images/                                      Symbol und Logos, Banner, die zwei Diagramme und die Bilder der Arbeitsbereiche
├── .github/                                     CI- und Release-Workflows, Vorlagen für Issues und Pull Requests
├── eh3d.project.json                            Manifest: Version, Rolle, Reifegrad und Build-Befehl
├── Cargo.toml                                   der Workspace und seine Crates
├── rust-toolchain.toml                          die festgelegte Rust-Toolchain
├── CHANGELOG.md                                 was sich in jeder Version geändert hat
├── AGENTS.md                                    die Regeln für alle, die das Repository ändern
├── SECURITY.md SUPPORT.md                       wie man eine Schwachstelle meldet und wo man fragt
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   wie man beiträgt, der Verhaltenskodex und die Lizenz
```

</details>

## 🗺️ Roadmap und bekannte Grenzen

**Bekannte Grenzen heute**

* Der Slicer ist klein: die Stützen sind einfach (gerade, oder Baumäste mit `support_style = tree`, nie gedruckt; die Trennschichten sind nur enger gelegte Linien), die Brücken sind nicht feinabgestimmt, mehrere Materialien nur nach Höhe (kein Bemalen von Farben auf einer Oberfläche), und es ist noch kein Druck daraus auf einem Drucker entstanden.
* Es wurde kein Drucker angeschlossen, nicht einmal der Bambu Lab A1 oder P1S; jedes Profil sagt `verified = false`.
* Der 3MF-Leser nimmt das Netz, die Komponenten und die Produktionserweiterung, die Bemalung ganzer Dreiecke und die Filamentfächer; Bereiche wie Modifikatoren und Stützblocker bleiben weg, und eine Bemalung innerhalb eines Dreiecks wird nicht gelesen. Projekte anderer Programme werden nie verändert.
* Die Treiber für Moonraker und OctoPrint haben einen einfachen HTTP-Transport, nur gegen einen Port dieses Rechners und die Simulatoren erprobt; TLS nur für eine `https://`-Adresse mit festgelegtem Zertifikat (`myprinters_tls`, standardmäßig aus); der WebSocket-Push von Moonraker, der SockJS-Push von OctoPrint und der Ereignisstrom des Servers kennen nur Server im Speicher. Die Bambu-Verbindung, direkt oder über den Server, hat nur Simulatoren gesehen: Kein echter Drucker wurde gelesen oder befehligt, ihr Hochladen und ihre Kamera kennen ebenfalls nur diesen Simulator, und die Bambu-Cloud gehört nicht dazu.
* Das Fenster (fünf Arbeitsbereiche im andockbaren Rahmen der Suite) wurde von keiner Person auf einem Bildschirm angesehen; die Bilder im README sind aus seinem Modell gezeichnet.

**Als Nächstes**

* H1: die wgpu-Darstellung des 3D-Betrachters auf einem Bildschirm erproben (sie wird gebaut, standardmäßig aus) und die Reparatur von Netzen.
* H2: ein Kalibrierwürfel, auf einer echten Maschine gedruckt (Gitter- und Gyroid-Füllung, Nähte, variable Breite, Brücken und einfache Stützen sind geschrieben und an Formen aus festem Seed getestet).
* H3: der Profileditor mit Vererbung und der Abgleich der Profile mit dem Server.
* H4 bis H6: adaptive Schichthöhe, der Rest der Qualitätseinstellungen, fortgeschrittene Füllung, das Aufmalen von Stützen, ein gedruckter Versuch der Baumstützen (geslict mit `support_style = tree`, standardmäßig aus) sowie das Bemalen von Farben.
* H7: der WebSocket-Push an einem echten Drucker (geschrieben, nur mit Servern im Speicher erprobt), der erste echte Drucker an der direkten Bambu-Verbindung mit dem Hochladen von Dateien und der Kamera (beides geschrieben und nur mit dem Simulator erprobt). Die Treiber für PrusaLink und Duet sind geschrieben und kennen nur einen Drucker im Speicher, der in diesem Repository geschrieben ist.
* H8: Profile mit Nachweis von echten Maschinen (ein Bambu Lab A1 und ein P1S sind die ersten geplanten), die geführten Kalibrierungen auf einer echten Maschine gedruckt (der Befehl `calibrate` schreibt sie, gedruckt wurde keine) und eine Kollisionssimulation, die die Formen betrachtet und nicht nur die Boxen der Teile (Platten und die Druckreihenfolge Teil für Teil gibt es für die Boxen). Der ganze Plan steht in `docs/ROADMAP.md`.

## 🌍 Sprachen

README und Texte gibt es auf Englisch, Spanisch, Französisch, Italienisch, Deutsch, Chinesisch, Japanisch und europäischem Portugiesisch.

## 🔗 Verwandte Projekte

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON): die gemeinsamen Crates, darunter der gemeinsame Client des Servers
* [EH3D-SERVER](https://github.com/JuanenRac/EH3D-SERVER): der Server der Suite, in dem Drucker, Warteschlange und Berechtigungen leben sollen
* [EH3D-STUDIO](https://github.com/JuanenRac/EH3D-STUDIO): das Konfigurationspanel der Suite
* [EH3D-PHOENIX-LASER](https://github.com/JuanenRac/EH3D-PHOENIX-LASER): Lasergravur und -schnitt, das Schwesterprogramm derselben Familie
* [EH3D-PHOENIX-PNP](https://github.com/JuanenRac/EH3D-PHOENIX-PNP): Bestückung (Pick and Place), das Schwesterprogramm derselben Familie
* [EH3D-SUITE-LAUNCHER](https://github.com/JuanenRac/EH3D-SUITE-LAUNCHER): der Hub, der die Programme der Suite findet und startet

## 📚 Dokumentation

* [Änderungsprotokoll](CHANGELOG.md)
* [Umfang](docs/SCOPE.md): wofür das Programm da ist, was es nicht tut und was es nie entscheidet.
* [Anforderungen](docs/REQUIREMENTS.md): das Register der Fähigkeiten, der Stand jeder einzelnen und der Test, der sie zeigt.
* [Stand](docs/STATUS.md): was es gibt, was fehlt und was noch offen ist.
* [Bedrohungsmodell](docs/THREAT_MODEL.md): was das Programm schützt, wem es nicht traut und was offen bleibt.
* [Noch nicht](docs/NOT_YET.md): gute Ideen, die in dieser Version fehlen.
* [Regeln für Änderungen am Repository](AGENTS.md): die Regeln für alle, die das Repository ändern.
* [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): Architektur des Programms, Crate für Crate
* [docs/ROADMAP.md](docs/ROADMAP.md): Roadmap: die neun Schritte von der Basis zum vollständigen Programm
* [docs/SERVER.md](docs/SERVER.md): Wie das Programm zum EH3D-Server passt
* [docs/architecture.json](docs/architecture.json): Daten der beiden Bilder

## 🤝 Mitwirken und Community

* Vor einem Pull Request `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` und `python -I tools/ci_validate.py` ausführen: alles muss bestehen. Siehe [CONTRIBUTING.md](CONTRIBUTING.md) und den [Verhaltenskodex](CODE_OF_CONDUCT.md).
* Die README gibt es in acht Sprachen: Eine Textänderung erfolgt in allen acht Dateien, und die zwei Bilder werden aus `docs/architecture.json` und `docs/structure.json` mit `tools/make_architecture.py` und `tools/make_structure.py` gezeichnet.
* Eine Schwachstelle privat melden: [SECURITY.md](SECURITY.md). Fragen, Ideen und Berichte: electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTOR

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LIZENZ

Software: GPL-3.0-or-later. Siehe [LICENSE](LICENSE). Die Hardware-Entwürfe der Suite verwenden die CERN OHL-S.
