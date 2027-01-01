<!-- =============================================================================
EH3D-PHOENIX-3DP
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_PHOENIX_3DP_BANNER.svg" alt="EH3D-PHOENIX-3DP banner" width="100%">
</p>

# <img src="images/brand/icon-64.png" alt="" width="40" height="40" align="absmiddle"> EH3D-PHOENIX-3DP
<p align="center">🇺🇸 <b>English</b> | <a href="README_spa.md">🇪🇸 Español</a> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | <a href="README_deu.md">🇩🇪 Deutsch</a> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### Prepare and send 3D prints: models, printer profiles, safe G-code and the link to your printers and to the EH3D server

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.3-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
  <img src="https://img.shields.io/badge/Tests-1861-4CAF50.svg" alt="Tests">
</p>

---

**Honesty check - what actually runs today:** a Rust workspace of nine libraries and a command line program (`phoenix-3dp`) with 1861 tests that run on a computer. It reads STL, OBJ and 3MF models and checks them, holds a catalog of 120 printer profiles built from public data (none of them tried on a machine), writes G-code for the Marlin, Klipper, RepRapFirmware and Bambu dialects with temperature limits that refuse a value instead of cutting it down, and drives Moonraker and OctoPrint printers and the EH3D server, but only against simulators (in memory, and on a socket of this computer). It slices a closed model into flat layers with perimeters, a rectilinear infill and solid skins (a small slicer with grid and gyroid infill, bridges, plain supports, seams, variable width, a lift on travel, a skirt, a brim or a raft, a vase mode, slower short layers, retraction that follows the travel and an estimate of the time with acceleration; several materials divided by height with a purge tower, ironing of the top, pressure advance, layers that follow the shape, a first layer drawn in against the flared foot and a limit of the flow, but no painting of colours yet); the window, the docking frame of the suite with five workspaces (built with `--features gui`), has not been looked at on a screen by a person; nothing has run on a real printer.

---

> **Safety and security status:** this program does not control a machine by itself and is not a safety system. What it produces must be checked by a person before anything is run on a printer; nothing here has run on real hardware.

> **Names of third parties:** the names of printer makers, models and protocols (Bambu Lab, Prusa, Creality, Klipper, Moonraker, OctoPrint, Marlin and others) belong to their owners and are used only to say which machine or protocol is meant; this program is not made, approved or sponsored by them. It is written from public documentation and facts, not from the code, the texts, the icons or the profile files of any other slicer; its name, art and texts are its own.


## 📋 At a glance

| | |
|---|---|
| Version | `0.2.3` |
| Maturity | Functional |
| Tests | 1861 |
| Stack | Rust |
| On real hardware | Not tried: nothing here has run on a printer, not even on a Bambu Lab A1 or a P1S. |

**Jump to:** [Overview](#-overview) · [Architecture](#-architecture) · [Quick start](#-quick-start) · [Testing](#-testing) · [Structure](#-repository-structure) · [Related](#-related-projects)

## 🚦 Project status

Each line is one part of this repository and the light says how far it is today. It is written from what the repository can show (tests, builds, runs), not from what is planned.

🟢 Done and verified · 🟡 Works, with known limits · 🟠 Partly done or not verified yet · 🔴 Not done or not working

| Area | State | What it means here |
|---|---|---|
| Core | 🟡 | units in nanometres, the mesh and its checks, the limits of the readers, a small JSON reader and a secret that never prints itself; tested on a computer with normal and damaged input. |
| Models and files | 🟡 | STL (text and binary), OBJ and basic 3MF are read with size limits and refusals that name what they found; the own 3MF package, binary STL, OBJ and the G-code file are written; the objects, plates and a few settings of the 3MF projects of other programs are read (read only); checked with fuzz tests, not with a collection of real files from other programs. |
| Printer profiles | 🟠 | 120 models from public data (volume, nozzles, dialect, ways of connecting, limits of the maker for the first 46, among them the Bambu Lab A1 and P1S, and the conservative limits of the program for the rest, which say so; the filaments of the database of printing materials of the suite (477, the generic profiles and the ones makers publish) checked against the printer and the nozzle, seven resins from the same database, and edits of a profile that say what changed); every one says `verified = false`, because none has been tried on a machine. |
| G-code | 🟡 | writers for the four dialects with a safe start and end; a temperature over the limit is refused and nothing is written; a checker finds the lines of a program that go past a limit; never run on a printer. |
| Printer drivers | 🟠 | Moonraker and OctoPrint over a transport, tried only against simulators of their protocols; a direct link to a Bambu Lab printer in LAN mode (MQTT over TLS to a pinned certificate, off by default) reads the state and sends orders, tried only against a simulated printer on the same computer. The same five panels show a made-up printer or a capture file (`bambu-state`). No real printer has been read or told anything by this program. |
| Server link | 🟠 | the settings of the link and a client of the printer plugin of the server over the common client of the suite (login, renewal, retries, errors in eight languages), tried against a server in memory; never against the real server. |
| Slicer | 🟡 | flat layers of a closed mesh, perimeters, rectilinear, grid or gyroid infill, solid skins, bridges, plain supports, seams, variable width, G-code per dialect, a preview by layers as data and an estimate of the time with acceleration; checked with properties on shapes from a fixed seed (the plastic laid down is the volume of the part, nothing leaves the bed, no temperature goes past a limit); no print has come out of it on a printer. |
| Command line | 🟡 | `phoenix-3dp` (`printers`, `info`, `check-profile`, `convert`, `filaments`, `resins`, `slice`, `project`, `version`) runs the functions of the libraries and prints the result; every error comes back as a message and a non-zero exit code. |
| Tests | 🟡 | 1861 tests pass (`cargo test --workspace` + `cargo test --features gui`), with normal cases, edge cases, damaged input and a fixed seed wherever they are random. |
| Security | 🟡 | Plain safe Rust (`forbid(unsafe_code)`): a limit is a refusal and never a trim; the token never prints; nothing panics on the files it is given; no independent review. |
| Window | 🟠 | Written with `--features gui` as the docking frame of the suite, with five workspaces (Prepare, Review, Run, Setup and Compact) whose panels can be taken away, put back, moved, tabbed, floated and folded, and a menu bar: lists of printers and filaments with filters, the plan by layers with a slider, the queue of the server with a start that needs a confirmation, an emergency stop, shortcuts that can be changed, a picture mode (`--shot`), a 3D view of the bed with the parts as shaded solids, a panel of the parts with auto-orient and arrange, slicing in the background with the estimates, temperature limits that can be edited and a dark and a light look; the arrangement is kept in the settings file; the logic is tested without a screen and the README shows photographs of the window, taken by the program itself on a virtual screen, and drawings of the workspaces made from the model; no person has used the window on a real screen. A ribbon with four views sits under the menu bar, with the stop always first. |
| Real hardware | 🔴 | Not tried: nothing here has run on a printer, not even on a Bambu Lab A1 or a P1S. |
| Documentation | 🟡 | README in eight languages, the changelog, the `docs/` folder (architecture, roadmap, what is not done yet, the server) and the two pictures drawn from `docs/`. |

## 🎯 Overview

* **The idea:** PHOENIX-3DP is the 3D printing program of the PHOENIX family. The EH3D server and its clients are the centre of the suite: this program is one more client of the server, and the stand-alone mode that talks straight to a printer is an option that is off by default.
* **The models** (`p3dp-formats`): STL (text and binary), OBJ and basic 3MF are read with limits on the size, the number of triangles and the contents of a ZIP package; what cannot be read is refused with the name of what was found. It writes binary STL, OBJ, its own 3MF package and G-code files. The projects saved as 3MF by other programs are read for their objects, plates and a few settings (read only, with limits against packages made to hurt).
* **The profiles** (`p3dp-profiles`): a catalog of 120 printer models, FDM and resin, written from public facts: volume, nozzles, dialect, ways of connecting, multi-material system and the highest temperatures (the figure of the maker for the first 46 models, the conservative limits of the program for the others, and each profile says which). The filaments (477: the generic profiles, which keep their old identifiers such as `generic-pla`, and the ones makers publish) come from the database of printing materials of the suite (`eh3d-printmaterials`), are searched by maker, material or name, and are checked against the printer and the nozzle: a pair that does not fit is refused with the reasons. Seven generic resins of the same database (standard, water-washable, tough, flexible, castable, clear and high-detail) come with the exposures and the lift of their kind as starting points. A profile can be edited from the command line: the result is checked as a whole, an edited profile is no longer `verified`, and a temperature limit raised past the figure of the maker (the bed of a Bambu Lab A1 mini, 80 C, raised by hand to 100 C) is allowed and told. Every profile says whether it has been tried on a machine; none has.
* **Printers of the suite and your own files:** `machines` and `machine` show the catalog of printers of EH3D-COMMON (Bambu Lab A1, P1P and P1S, three Creality and two Artillery models), each figure with the page of its maker, with the filaments and processes to start from; its figures win over the table for those models and the two Artillery ones are added, so the program offers 122 printers. `import` brings the settings of a 3MF project or of a JSON or INI profile of yours and tells every key it applied, did not apply, did not use or did not read; the value of a key it does not use is never printed. Nothing is sent to a printer.
* **The machine is kept to:** `slice` takes `--process draft|standard|fine|strong` for the nozzle, keeps to the highest speed, acceleration and flow that the maker states (a speed over it is refused and named, never cut down; the flow slows a line without thinning it) and adds your own start and end G-code with `--start-gcode` and `--end-gcode`, checked line by line against the temperatures and the build volume. `fit` tells, without slicing, whether the part with its brim or raft fits (also turned), what is over the limits and what is still to be checked on the maker's page. None of it has been tried on a printer.
* **The G-code** (`p3dp-gcode`): writers for Marlin, Klipper, RepRapFirmware and Bambu, each with a header, a start and an end that are safe; a temperature or a move that is not allowed is refused, never cut down. A checker reads any program and finds the lines that go past the limits of a model.
* **The link** (`p3dp-link`): one driver trait, one normalized state (fifteen states, temperatures, job, alerts) and one list of commands; Moonraker and OctoPrint are implemented over a transport (a plain HTTP one written with the standard library, with limits of time and size, tried against a socket of this computer) and tested against an in-memory simulator of each protocol. Bambu LAN also has a direct link of its own (`p3dp-tls`), off by default. It can also upload a `.3mf` or a `.gcode` to the printer by FTP over TLS (off by default, confirmed each time, refused while a job is under way, limited in size and in time), start a project that is already on the printer and read its camera, tried only against a simulator.
* **The server** (`p3dp-server-bridge`): the settings `server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries` and `server_mdns`, and a client of the `printer3d` plugin of the server over the common client of the suite (`eh3d-serverclient`): jobs join the queue and wait for a person to start them, the limits of temperature are checked before anything is sent, and there is the stop; tested against a server in memory.
* **The slicer** (`p3dp-slicer`): flat layers of a closed mesh, perimeters, rectilinear, grid or gyroid infill with solid skins, bridges, plain supports, seams, variable width, a lift on travel, ironing of the top, pressure advance, layers that follow the shape, a first layer drawn in against the flared foot, a limit of the flow, several materials by height with a purge tower, G-code for the dialects of the program through its writer and the preview by layers as data, with an estimate of the time that uses the acceleration; it refuses, never cuts down, what does not fit the bed, goes past a limit of temperature or is not a closed mesh.
* **The viewer** (`p3dp-viewer`): the model of the 3D viewer with no graphics code: an orbit camera with perspective, picking and a selection box on the plate, the range of layers and the lines of a plan for a graphics card. The drawing with wgpu is built with the window (`--features gui`) and used with `canvas = wgpu`, off by default; it has not been tried on a screen.
* **Other files:** binary G-code (`bgcode`) and open packages of resin layers (`.sl1`) are read by their headers only, with an estimate of the time to expose; the binary files of resin printers (`.goo`, and `.cbddlp` and `.ctb` of version 2) are read from the public descriptions of their formats with hard limits: the header, the size of a pixel, the layers and the exposures, after the runs of every layer were counted and the checksum or the cipher of the description was applied; a `.ctb` of version 3, with or without a key, is read the same way but is NOT TESTED on real files, and says so; `.ctb` of the versions 4 and 5, `.photon`, `.pwmx`, `.phz`, `.fdg` and `.lys` are refused with `unsupported format (version)` or `unsupported format (type)`. The thumbnails of a binary G-code file are listed and the largest can be taken out (`project FILE --thumbnail OUT`), and the figures and thumbnails in the comments of a plain G-code file (the filament used, the time, the layer height) are read the same way, from its start and its end only. The G-code inside a binary G-code file can be unpacked to text (`project FILE --extract-gcode OUT`), and `check-profile --gcode` judges it like a plain one.
* **Not done yet:** a try of the 3D drawing of the layers on a screen, painting of colours, a live view of the camera of the direct Bambu link (the window takes one picture at a time), and the other transports. The roadmap is in `docs/ROADMAP.md` and what is missing in `docs/NOT_YET.md`.

## 🧩 Role in EH3D

EH3D-PHOENIX-3DP is the 3D printing program of the PHOENIX family of the EH3D Fabrication Suite. Today it is a set of libraries and a command line; the window is built with `--features gui`. The server `eh3d-server` and its clients are the centre of the suite: the printers, the queue and the permissions are meant to live in the server (the `printer3d` plugin of the server handles them), and this program talks to it with the common settings of the suite. See [docs/SERVER.md](docs/SERVER.md).

## 🏛️ Architecture

<p align="center">
  <img src="images/architecture.svg" alt="EH3D-PHOENIX-3DP architecture: who uses it, what it holds and what it depends on" width="100%">
</p>


How the parts of this repository fit together: who uses it, what it holds and what it depends on. The picture is drawn from `docs/architecture.json` and checked against the code.

## 🖼️ Screenshots

Photographs of the window, taken by the program itself with its picture mode (`--shot --demo`: a model and a server made in memory, so nothing reaches a printer):

<p align="center">
  <img src="images/screenshots/prepare.png" alt="Prepare: the print settings with the starting process, your own start and end G-code and what was held, the model on the bed and the objects" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/preview.png" alt="Preview: the sliced model, the legend of the G-code, the print settings and the time, filament, cost and layers" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/device.png" alt="Device: the machines of the server, the state of the simulated machine and the queue" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/project.png" alt="Project: save, open and export, the settings of the window and the keyboard shortcuts" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/attachments.png" alt="Attachments: a project of the suite open, with the list of its attachments, a document with macros marked as dangerous and the project in sight under the top bar" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/program.png" alt="Project of the suite: its G-code, with the lines counted, the temperatures and the moves checked against the printer, a command that acts on the machine told and one layer drawn from above" width="100%">
</p>

<p align="center">
  <img src="images/layouts/prepare.svg" alt="Prepare workspace: the menu bar on top; the print settings and the materials as tabs on the left, the 3D view in the middle above the console and the G-code tabs, and the objects and the printer as tabs on the right." width="100%">
</p>

<p align="center">
  <img src="images/layouts/review.svg" alt="Review workspace: the 3D view and the layer preview as tabs, with the G-code legend above the print settings on the right." width="100%">
</p>

<p align="center">
  <img src="images/layouts/run.svg" alt="Run workspace: the device (the server and its machines), the state of the machine and the queue side by side." width="100%">
</p>

<p align="center">
  <img src="images/layouts/setup.svg" alt="Setup workspace: the project and the settings of the window with the attachments as a second tab, and the console below." width="100%">
</p>

<p align="center">
  <img src="images/layouts/compact.svg" alt="Compact workspace: one group of tabs, the 3D view and the print settings." width="100%">
</p>

Drawings of the factory arrangement of each workspace, made from the model of the window (`cargo run --example workspace_pictures`): the menu bar and the groups of panels with their tabs. The photographs and the drawings are renewed by the workflow `Window pictures`.

## ✨ Features

* **A limit is a refusal:** a temperature or a move that is not allowed is an error that names the value and the limit, never a value cut down to fit; the writers, the drivers and the checker all follow it.
* **Nothing starts by itself:** the requests to the queue of the server say `auto_start: false` and ask for confirmation; raw G-code is off by default and, when on, is one line at a time under the same limits.
* **One state for every protocol:** fifteen normalized states, temperatures, job and alerts, with the raw text of the printer kept apart, so the rest of the program speaks one language.
* **Simulators for the tests:** each protocol has an in-memory simulator with faults on demand (no connection, time-out, 503), so retries, refusals and shutdowns are tested without a network.
* **A window like a slicer's:** five workspaces (Prepare, Review, Run, Setup and Compact) in the docking frame of the suite; panels for the printer, the filament and the process; a 3D view of the bed with the parts as shaded solids; the numbers of each part (place, turn, size), auto-orient and arrange; slicing in the background with the estimates at the bottom; a dark and a light look. The panels can be taken away, put back, moved, tabbed, floated and folded, the arrangement is kept in the settings file and a menu bar has File, Edit, View, Tools, Window and Help. The logic is tested without a screen; the window itself has not been looked at on a screen by a person.
* **Clean room and own art:** written from public protocols, manuals and facts; no code, texts, icons or profile files of another slicer; every profile says `verified = false` until it has been tried.
* **Eight languages:** the texts of the program and the documentation exist in English, Spanish, German, French, Italian, Japanese, Chinese and European Portuguese.
* **No unsafe code:** `#![forbid(unsafe_code)]` in every crate.
* **From the model to the file of the printer:** the part can be turned, sized and copied on the bed, single settings changed, a starting process chosen and your own start and end G-code added; what is held to the printer is told with its reason. For a Bambu printer a name ending in `.gcode.3mf` writes the package (G-code, checksum, picture, figures), which `project` checks and opens. No printer has been given one: the maker does not publish its whole layout.
* **Project of the suite (`.eh3d`) with attachments:** one file with a branch for each program of the suite, of which this program writes `3dp/` only: the parts with their placement, the settings of the slice, the printer, the filament and the G-code of the slice. It is in File > Suite project and in the command `project`: open, save, save as, import a model or a program keeping the original with a report, take a model of another branch with a reference that tells when its source changes, extract a branch; a write that would remove a signature or change what was not read here is asked about first, and a project that another program saved meanwhile is not written over. The panel «Attachments» keeps data sheets, manuals, documents and other projects inside the file and shows them (PDF pages with the PDFium library of the package, pictures, text and the text of office documents); programs, scripts, files with macros, archives and unknown kinds ask before they leave the project, nothing is run and nothing is downloaded. The project also keeps your own start and end G-code and your process profile: the window shows what they change next to what you have and uses them only when you agree; `slice` uses them and prints the differences (`--no-project-extras` leaves them out). The G-code of a project is shown, with its temperatures compared with the limits of the printer (the command `project open` does the same), and is not loaded into the plan; nothing is sent to a printer. Not tried on a screen by a person. Its layers can be drawn one by one, every move is checked against the build volume and the commands that act on the machine itself are listed (`project layers` and `check-profile --gcode` too). A project can keep your printer profile, which only ever lowers the limits and the volume.
* **Finer quality settings:** slower and cooled walls where they hang, support interface layers, temperatures of the first layer, an overlap of the infill, the outer wall first, a seam in the sharpest corner, retraction only across walls, a wipe while retracting, pauses before chosen layers, progress marks and a least length of the skirt; they are in the settings file and in the section «Quality» of the window. All are off unless you ask, but the progress marks, and no print has been made with any of them.
* **A Bambu Lab printer without a server:** with `bambu_direct = on`, the address and the serial number, the program talks to the printer in LAN mode. The certificate is pinned by its fingerprint (or remembered at the first connection, when you switch that on) and the access code lives in the keychain of the system. Stop, pause and the light are always there; heating, movement, extrusion and starting a job are switched off until you switch each one on, and every such order is confirmed and refused while a job is under way (turning a heater off is not refused). Tried only against a simulator, never against a real printer. The window and the command line also upload a file and take a picture of the camera; the upload is off until you switch it on and asks each time, and after sending a `.3mf` the window offers the plates that carry G-code.
* **A ribbon for the tasks:** four views (Prepare, Preview, Printer and Project) with words on every button and drawings of its own; a button appears only when it can be used, what does not exist yet is listed apart and turned off, and the stop is always the first thing in it.
* **Several materials, collisions by shape and other programs:** `slice --tools` slices with one filament of the catalog for each tool, a purge tower and, for a toolchanger, the offsets of the heads (the same four lines are in the Materials panel of the window), and the package lists one filament per tool; `check-sequence` puts the head and the gantry against the heights of the parts already finished; `export-project` writes the model with the settings of the job as a project of the Prusa or the Orca family. None of it has been tried on a printer or opened in those programs.
* **Your own printers in one view:** name your Moonraker, OctoPrint, PrusaLink (Digest or API key) and Duet printers in the settings file and `my-printers status`, or the Device tab of the window, shows them together with the machines of the server. From the command line `status` ends with 1 when no printer of the list answers. It is off until `myprinters_network = on`; the orders of the command line (pause, resume, cancel, stop, start, send a checked G-code file) are off until `myprinters_orders = on` and each one needs `--yes`. Keys stay in the keychain of the system or in `EH3D_PRINTER_KEY_N`, never in a file. Tried only against servers made for tests, never on a real printer. An `https://` address is read only with `myprinters_tls = on` (off by default) and only to the certificate written in `myprinter_N_fingerprint`; `my-printers fingerprint N` shows it for you to compare. The Device tab can also keep following a printer over the secure WebSocket, the direct link to a Bambu printer lists the files on it and reads the plates of a package (`bambu_allow_files_read`, off by default, read only), the multi-material section takes a paint file of the model, and a project keeps your own filament and process profiles. When a project brings a filament with the name of one of the database and other values, the differences are shown and you choose which one is used (in the window, or `project open --filament-choice database|project`); with no question the one of the database is used and it is said. `slice` also takes a project (`slice FILE.eh3d`) and uses its filament by the same rule. Your choice is kept in the project and you are asked again only if the values change.

## 🔒 Security & Safety

| Threat | Defense |
|---|---|
| A damaged, cut or hostile model file | sizes are checked before anything is allocated; the triangles, the vertices, the extent, the entries of a ZIP package and what they inflate to are limited, and a bomb is refused; fuzz tests cut valid files at every position and feed garbage, and none may panic |
| A package with a surprise inside (a negative part, an object that contains itself, too many components, declared entities) | it is named and refused, never skipped; a declared XML entity is an error |
| A temperature past what the model allows | refused with the value and the limit; never cut down to the limit; the same rule in the writers, the drivers and the checker |
| A line of raw G-code that skips the limits | off by default; one line at a time; checked against the same limits as everything else |
| A file name or an id that goes into a path or a command | no folders, no `..`, no control characters, only known extensions, percent-encoding of what goes into a path |
| The token of the server or the key of a printer in a log or on a screen | held in a type that prints `***`; the settings are shown with the token hidden |
| A queue that starts a job by itself | the requests say `auto_start: false` and ask for confirmation; whether the server may start jobs on its own is the policy of the server |
| A flaky network | retries only where nothing could happen twice: a refused connection is tried again for any request, a time-out only for the requests that can be sent again, never for a POST |
| Unsafe memory use | plain safe Rust with `forbid(unsafe_code)` |
| An order to one of your own printers that nobody meant to give, or its key in a file or going to another address | reading is off and orders are off by default; each order needs `--yes` and a state that takes it; a sent file is checked against the limits of the profile; no order sets a temperature or moves an axis by itself; the key is never in a file and is kept in the keychain for one family and address. The link is plain HTTP: anyone on the same network can read and change it |
| An order to a printer that nobody meant to give, or somebody else answering at its address | the direct link is off; the certificate is pinned and another one gets not one byte; heating, movement, extrusion and starting are switched off, confirmed one by one and checked against the state of the printer; the access code stays in the keychain |

**What is not defended:** a program that was written cleanly is not a program that is safe to run. The limits are the ones that the makers state and have not been checked on a machine; the drivers have only met simulators; there has been no independent review. Report a vulnerability privately (see [SECURITY.md](SECURITY.md)).

## 🔌 Interfaces

The libraries are `p3dp_core`, `p3dp_formats`, `p3dp_profiles`, `p3dp_gcode`, `p3dp_link`, `p3dp_server_bridge`, `p3dp_slicer` and `p3dp_viewer`; the program is the library `eh3d_phoenix_3dp` and the command line `phoenix-3dp`. Each command prints its result on the standard output and reports an error on the standard error with a non-zero exit code (1 for a failure of what was asked, 2 for a mistake in the command). The only network access is the transport of the drivers and of the link to the server, and only to an address that is given.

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

## ⚙️ Configuration

The settings are one file of `key = value` lines (`--config FILE`): the limits of the readers (`limit_*`), the link to the server (`server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries`, `server_mdns`, `server_max_answer_mib`), `direct_mode` (stand-alone, off by default), `lang` and `default_printer`, the prices (`price_filament_per_kg`, `price_resin_per_litre`, `resin_waste_percent`), the report (`report_slowest_layers`, `report_short_layer_s`), the queue (`queue_refuse_duplicates`, `queue_max_waiting`) and how far a plain G-code file is searched (`limit_gcode_head_kib`, `limit_gcode_tail_kib`, `limit_gcode_thumbnails`), the limits of the map of the bed that `mesh` judges (`mesh_max_range_mm`, `mesh_max_step_mm`, `mesh_limits_<printer id> = RANGE,STEP` for one printer, and `mesh_strict`: off, going past a limit is a warning; on, a failure). A printer profile is another file of the same kind (`examples/my-printer.cfg`). A key that is not known or a value out of range is an error that names its line; every default is conservative. See `examples/phoenix-3dp.cfg`. The window keeps its own choices in the same file: `theme` (`dark` or `light`), `grid_mm`, `arrange_gap_mm`, `arrange_on_add`, `ui_hints`, `canvas` (`lines` or `wgpu`: what draws the layers of the preview, from the next start), `peek_wall_alpha` (how opaque the walls of the preview are when you look inside), the arrangement of the panels in lines that start with `dock.` and, for each printer whose temperature limits were changed, `printer_limits_<id>`. The limits of the attachments of a project are `attachments.max_mb` (the largest file attached or taken out, 1024) and `viewer.max_attachment_mb`, `viewer.max_pdf_mb`, `viewer.max_image_mb`, `viewer.max_text_mb`, `viewer.max_office_mb` and `viewer.max_preview_mb` (what is shown inside), each a whole number from 1 to 4096. The key of this station (`server_station_key`, write-only, in the Server section) goes with the login so the server counts it as made at the workshop; an `https://` address is reached only with the certificate of the server pinned by its fingerprint (`server_tls_pin`; `server_tls_pinning = off` takes any certificate, for a bench only). The token of the server is kept in the keychain of the system (Windows Credential Manager, the macOS keychain or the Secret Service), not in the settings file; a token found in the file is moved there the first time. Without a keychain it stays in the file, readable only by its owner, with a warning (`server_token_keychain = off` keeps it in the file). The direct link to a Bambu Lab printer has its own keys, all of them off or conservative by default: `bambu_direct`, `bambu_host`, `bambu_serial`, `bambu_port`, `bambu_fingerprint`, `bambu_remember_certificate`, `bambu_timeout_s`, `bambu_refresh_s`, `bambu_allow_heat`, `bambu_allow_motion`, `bambu_allow_extrusion`, `bambu_allow_start`, `bambu_max_move_mm`, `bambu_max_extrude_mm`, `bambu_max_nozzle_c`, `bambu_max_bed_c`, `bambu_min_extrude_c`, `bambu_allow_upload`, `bambu_ftps_port`, `bambu_upload_timeout_s`, `bambu_max_upload_mb`, `bambu_camera_port`. The access code is never one of them.  The secure WebSocket (`wss://`) to a Moonraker or OctoPrint printer has `wss_link`, `wss_family`, `wss_host`, `wss_port`, `wss_path`, `wss_fingerprint` and `wss_timeout_s`: off by default, it connects only to the certificate whose fingerprint is written, and never without one. The command `wss` and the section «Secure link» of the Device tab use it: the certificate of a first use is shown and remembered only when you give back its fingerprint (or tick that you compared it), another one is never put over it, and the API key comes from the variable `EH3D_WSS_API_KEY` or is typed for that run, never written. The guided calibrations have their own keys, with careful figures for a 0.4 mm nozzle and PLA: `calibration_nozzle_mm`, `calibration_layer_mm`, `calibration_filament_mm`, `calibration_nozzle_c`, `calibration_bed_c`, `calibration_speed_mm_s`, `calibration_fan_pct`, `calibration_max_flow_mm3_s`, `calibration_max_retract_mm`, `calibration_max_accel_mm_s2` and `calibration_tower_mm`; `toolset_max_offset_mm` is the largest offset of a head of a toolchanger that is accepted (40). `collision_settings` names the settings file of the check of the print order of the parts (the figures of the head and the gantry; empty: careful defaults that are not from a maker). The printers you read yourself have their own keys: `myprinters_network` and `myprinters_orders`, `myprinters_tls` (both off), and for each printer N from 1 to 32 `myprinter_N_name`, `myprinter_N_family` (`moonraker`, `octoprint`, `prusalink` or `duet`), `myprinter_N_address`, `myprinter_N_fingerprint`, `myprinter_N_profile` (needed to send files) and, for PrusaLink, `myprinter_N_auth` (`digest` or `key`) and `myprinter_N_user`.

Closing the window (close box or Quit) while the nozzle or the bed of the printer of the direct link is on asks first: stop and leave (both heaters are turned off and the window closes once the printer confirms it, waited for `leave_stop_wait` seconds, 10 unless written, from 1 to 600) or keep working; without that confirmation it offers to retry, to keep working or to leave without it. With a print under way on the printer (preparing, printing or paused) the window says that the print goes on in the printer when it closes: close it or keep working; nothing is stopped and no stop is offered. A job on the EH3D server goes on and is not asked about. Tried against the simulated printer only.

## 🚀 Quick start

You need a stable Rust toolchain (1.88 or newer). Clone EH3D-COMMON beside this repository first: the common client of the server is taken from there.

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

In the window, the menu entries without a `key_` line take their keys from lines `key.<entry> = <shortcut>` or `none` of the settings file, for example `key.edit.orient = Ctrl+F5`; a line that takes a key already in use, could be typed into a text box or uses Escape, Enter or Ctrl+A is refused and the status line says why. A 3MF project or a G-code file written by the window and changed since by another program is not written over without a second order. **Tools > Tell me about new versions** (off until you turn it on) asks GitHub at most once a day for the latest release and checks its signed record; it downloads and installs nothing and sends nothing about you or your files.

## 🧪 Testing

The suite has 1861 tests (`cargo test --workspace` + `cargo test --features gui`, run on Windows and Linux in the CI), with a fixed seed wherever they are random. They check the normal cases, the edge cases and damaged input: cut files, garbage and hostile headers never panic, and no temperature of any printer of the catalog goes past its limit. The CI also runs `cargo fmt --all --check`, `cargo clippy` with warnings as errors and `python -I tools/ci_validate.py`.

## 🏗️ Build & Release

The version lives in `Cargo.toml` and in `eh3d.project.json`; each version has its entry in [CHANGELOG.md](CHANGELOG.md). `build.bat` / `build.sh` build the program, `test.bat` / `test.sh` run the tests and `run.bat` / `run.sh` run it with a sample. Releases are published on GitHub with ready-made programs for Windows (64 and 32 bits), Linux (64 bits) and macOS (Apple silicon and Intel): each package, `phoenix-3dp-<version>-<system>.zip` or `.tar.gz`, comes with its `.sha256` and `.sig` files. The packages carry the PDF library of the viewer of attachments (PDFium) with its licences beside the program, and its notices.

## 📂 Repository Structure

<p align="center">
  <img src="images/repository-structure.svg" alt="Repository structure of EH3D-PHOENIX-3DP" width="100%">
</p>

<details>
<summary>Text version of the tree</summary>

```text
EH3D-PHOENIX-3DP/
├── crates/
│   ├── p3dp-core/                               units, mesh and its checks, limits, JSON, settings
│   ├── p3dp-formats/                            STL, OBJ, 3MF, projects, bgcode, G-code comments, resin; writers, ZIP, PNG
│   ├── p3dp-profiles/                           printers from public facts, filaments, resins, the profile file and its edits
│   ├── p3dp-gcode/                              G-code writers for four dialects, the program checker
│   ├── p3dp-link/                               drivers, normalized state, TCP, simulators, Bambu LAN and its orders
│   ├── p3dp-tls/                                the TLS of the direct link to a printer
│   ├── p3dp-server-bridge/                      settings of the server link, client of the printer plugin, rules and board of the queue
│   ├── p3dp-slicer/                             the slicer: layers, perimeters, infill, bridges, supports, skirt, brim, raft, G-code
│   └── p3dp-viewer/                             the model of the 3D viewer: camera, picking, layers, travel moves
├── src/
│   ├── lib.rs                                   the library of the program: what the command line and the window use
│   ├── main.rs                                  the command line and the start of the window
│   ├── cli.rs                                   the commands: printers, info, check-profile, convert, filaments, resins, slice, project, version
│   ├── eh3dfile.rs                              the branch 3dp/ of a project of the suite
│   ├── eh3dcli.rs                               the commands of a project of the suite
│   ├── gui/suite.rs                             the window of the project of the suite
│   ├── app_state.rs                             the state of the window without a window: tabs, printer, model, reports, simulated device
│   ├── bambu_view.rs                            the read-only Bambu Lab panels as data: state, temperatures, AMS, errors
│   ├── hms_plain.rs                             the health codes of a Bambu Lab printer in plain words
│   ├── bambu_files.rs                           the upload and the camera of the direct link for the window, each in its own thread
│   ├── wss_link.rs                              the settings of the secure WebSocket and the first use of a certificate
│   ├── wss_cli.rs                               the command wss
│   ├── wss_view.rs                              what the window does with the secure link
│   ├── wss_words.rs                             the words of the secure link in eight languages
│   ├── my_printers.rs                           your own printers: their settings, keys, one view and confirmed orders
│   ├── mine_cli.rs                              the command my-printers
│   ├── mine_words.rs                            the words of your own printers in eight languages
│   ├── gui/fleet.rs                             the single view of all the printers in the window
│   ├── ribbon.rs                                what the ribbon of the window holds
│   ├── glyphs.rs                                the drawings of the buttons
│   ├── config.rs                                the settings file: limits, server link, language, default printer, prices, report and queue
│   ├── demo.rs                                  the demonstration model for the pictures: a goblet turned from a few radii
│   ├── device.rs                                the printers of the server, the queue and its rules, a confirmed start, the emergency stop
│   ├── i18n.rs                                  the texts of the program in the eight languages
│   ├── keys.rs                                  the keyboard shortcuts: the scheme of the family, an own scheme and the changes
│   ├── lists.rs                                 the lists of printers and of filaments with their filters
│   ├── limits_ui.rs                             editing and keeping the temperature limits of a printer, with the warnings of an edit
│   ├── look.rs                                  the colours, the mark and the drawings of the window and its layout by size
│   ├── objects.rs                               the parts on the bed: place, turn, scale, auto-orient, arrange, overlaps
│   ├── outside.rs                               the files the window wrote and another program changed
│   ├── panels.rs                                the panels, workspaces and menus of the window as data, and the saving
│   ├── preflight.rs                             what to look at before printing, from the materials database
│   ├── preview.rs                               slicing from the window, the slider of layers, the plan on screen, the report
│   ├── project.rs                               the project: a model and its printer in the own 3MF package
│   ├── report.rs                                the words of the reports: slice, resin, thumbnails and profile edits, in the eight languages
│   ├── server_ui.rs                             the settings of the server, the state of the link and the login, over the panel of the suite
│   ├── shade.rs                                 the solid look of the 3D view: shaded polygons, the bed, the standard views and picking
│   ├── shot.rs                                  the picture mode of the window (--shot) and the PNG file it writes
│   ├── slice_job.rs                             slicing in the background and the estimate of the progress bar
│   ├── studio.rs                                the work table of the Prepare tab: parts, camera, background slice, estimates
│   ├── userkeys.rs                              the keys a person gives to the other menu entries
│   ├── view.rs                                  the orbit camera that turns a mesh into lines for the preview
│   └── gui.rs                                   the window (egui, gui feature): bars, panels and 3D view; passes on what the person does
├── tests/
│   ├── end_to_end.rs                            tests from a model to a program to a simulated printer
│   ├── bambu_direct.rs                          the direct link against a simulated printer over TLS
│   ├── bambu_upload.rs                          the upload, the start of a project and the camera against a simulated printer over TLS
│   ├── wss_link.rs                              the secure link against a server over TLS on this computer
│   ├── my_printers.rs                           your own printers against servers made for the test on this computer
│   ├── eh3dfile.rs                              tests of the project of the suite
│   ├── examples.rs                              tests that the files of examples/ work with the commands
│   ├── fuzz.rs                                  fuzz tests with a fixed seed: cut, damaged and hostile files
│   ├── readme.rs                                tests that the READMEs tell the truth: the number of tests and the commands
│   ├── safety.rs                                tests that no temperature of any printer of the catalog goes past its limit
│   └── reqs.rs                                  tests of the register of requirements
├── examples/
│   ├── cube-20mm.stl                            a 20 mm cube as a text STL
│   ├── cube-20mm.obj                            the same cube as an OBJ
│   ├── phoenix-3dp.cfg                          the settings file with every key and its default
│   ├── my-printer.cfg                           a printer profile written by hand (a Klipper machine)
│   ├── job-safe.gcode                           a program that keeps to the limits of that profile
│   ├── job-too-hot.gcode                        a program that goes past them on two lines
│   ├── start-prime-line.gcode                   an example of your own start lines
│   ├── end-park.gcode                           an example of your own end lines
│   └── bambu-capture.json                       a capture of the messages of a Bambu Lab printer, written by hand
├── docs/
│   ├── REQUIREMENTS.md                          the register of requirements: state, evidence and the test of each
│   ├── SCOPE.md                                 what the program is for, what it will not do and what it never decides
│   ├── STATUS.md                                what exists, what is missing and what is still open
│   ├── THREAT_MODEL.md                          the threat model: what is protected, what is not trusted
│   ├── ARCHITECTURE.md                          the program crate by crate
│   ├── ROADMAP.md                               the nine steps from the base to a complete program
│   ├── NOT_YET.md                               what is not done yet and what each part needs
│   ├── SERVER.md                                how the program fits with the EH3D server
│   ├── architecture.json                        data of the Architecture picture
│   └── structure.json                           data of the Repository Structure picture
├── tools/                                       CI check, README check and the picture tools
├── images/                                      icon and logos, banner, the two diagrams and the pictures of the workspaces
├── .github/                                     CI and release workflows, issue and pull-request templates
├── eh3d.project.json                            manifest: version, role, maturity and build command
├── Cargo.toml                                   the workspace and its crates
├── rust-toolchain.toml                          the pinned Rust toolchain
├── CHANGELOG.md                                 what changed in each version
├── AGENTS.md                                    the rules for anyone who changes the repository
├── SECURITY.md SUPPORT.md                       how to report a vulnerability and where to ask
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   how to contribute, the code of conduct and the licence
```

</details>

## 🗺️ Roadmap & Known limits

**Known limits today**

* The slicer is small: the supports are simple (plain, or tree branches with `support_style = tree`, never printed; the interface layers are only lines laid closer), the bridges are not tuned, several materials go by height only (no painting of colours on a surface), and no print has come out of it on a printer.
* No printer has been connected, not even the Bambu Lab A1 or P1S; every profile says `verified = false`.
* The 3MF reader takes the mesh, the components and the production extension, the whole-triangle paint and the filament slots; regions such as modifiers and support blockers are left out, and nothing painted inside a triangle is read. The projects of other programs are never changed.
* The drivers of Moonraker and OctoPrint have a plain HTTP transport, tried only against a socket of this computer and the simulators; TLS only for an `https://` address with a pinned certificate (`myprinters_tls`, off by default); the WebSocket push of Moonraker, the SockJS push of OctoPrint and the stream of events of the server have only met servers in memory. The Bambu link, direct or through the server, has only met simulators: no real printer has been read or told anything, its upload of files and its camera have only met that simulator too, and the cloud of Bambu is not part of it.
* The window (five workspaces in the docking frame of the suite) has not been looked at on a screen by a person; the pictures of the README are drawings made from its model.

**Next**

* H1: trying the wgpu drawing of the 3D viewer on a screen (it is built, off by default) and the repair of meshes.
* H2: a calibration cube printed on a real machine (the grid and gyroid infill, the seams, the variable width, the bridges and the plain supports are written and tested on shapes from a fixed seed).
* H3: the editor of profiles with inheritance and the sync of profiles with the server.
* H4 to H6: adaptive layer height and the rest of the quality settings, advanced infill, painting of supports, a printed try of the tree supports (sliced with `support_style = tree`, off by default), and the painting of colours.
* H7: the WebSocket push on a real printer (written, tried only against servers in memory), the first real printer on the direct Bambu link, with its upload of files and its camera (both written and tried only against the simulator). The PrusaLink and Duet drivers are written and have only met a printer in memory that is written in this repository.
* H8: profiles with evidence from real machines (a Bambu Lab A1 and a P1S are the first planned), the guided calibrations printed on a real machine (the command `calibrate` writes them and none has been printed) and a simulation of collisions that looks at the shapes and not only at the boxes of the parts (plates and the order of printing one part after another exist for the boxes). The whole plan is in `docs/ROADMAP.md`.

## 🌍 Languages

README and texts exist in English, Spanish, French, Italian, German, Chinese, Japanese and European Portuguese.

## 🔗 Related Projects

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON): the shared crates, among them the common client of the server
* [EH3D-SERVER](https://github.com/JuanenRac/EH3D-SERVER): the server of the suite, where the printers, the queue and the permissions are meant to live
* [EH3D-STUDIO](https://github.com/JuanenRac/EH3D-STUDIO): the configuration panel of the suite
* [EH3D-PHOENIX-LASER](https://github.com/JuanenRac/EH3D-PHOENIX-LASER): laser engraving and cutting, the sibling program of the same family
* [EH3D-PHOENIX-PNP](https://github.com/JuanenRac/EH3D-PHOENIX-PNP): pick and place, the sibling program of the same family
* [EH3D-SUITE-LAUNCHER](https://github.com/JuanenRac/EH3D-SUITE-LAUNCHER): the hub that finds and starts the programs of the suite

## 📚 Documentation

* [Changelog](CHANGELOG.md)
* [Scope](docs/SCOPE.md): what the program is for, what it will not do and what it never decides.
* [Requirements](docs/REQUIREMENTS.md): the register of capabilities, the state of each and the test that shows it.
* [Status](docs/STATUS.md): what exists, what is missing and what is still open.
* [Threat model](docs/THREAT_MODEL.md): what the program protects, what it does not trust and what stays open.
* [Not yet](docs/NOT_YET.md): good ideas that are left out of this version.
* [Rules for changing the repository](AGENTS.md): the rules for anyone who changes the repository.
* [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): Architecture of the program, crate by crate
* [docs/ROADMAP.md](docs/ROADMAP.md): Roadmap: the nine steps from the base to a complete program
* [docs/SERVER.md](docs/SERVER.md): How the program fits with the EH3D server
* [docs/architecture.json](docs/architecture.json): Data of the two pictures

## 🤝 Contributing & Community

* Before a pull request run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `python -I tools/ci_validate.py`: all must pass. See [CONTRIBUTING.md](CONTRIBUTING.md) and the [code of conduct](CODE_OF_CONDUCT.md).
* The README exists in eight languages: a change to the text is made in all eight files, and the two pictures are drawn from `docs/architecture.json` and `docs/structure.json` by `tools/make_architecture.py` and `tools/make_structure.py`.
* Report a vulnerability privately: [SECURITY.md](SECURITY.md). Questions, ideas and reports: electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTHOR

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LICENSE

Software: GPL-3.0-or-later. See [LICENSE](LICENSE). Hardware designs of the suite use CERN OHL-S.
