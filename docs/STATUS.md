# EH3D-PHOENIX-3DP: status

## Current state

EH3D-PHOENIX-3DP works on a computer against simulators: the command line reads, checks, converts and slices models, writes and checks G-code, and drives simulated Moonraker and OctoPrint printers and a double of the server; a docking window with five workspaces does the same with panels. The window has not been looked at on a screen by a person, the direct Bambu link (off by default) has only talked to a simulated printer on the same computer, and nothing has run on a real printer.

## Recent work

The window became the docking frame of the suite with five workspaces for tasks, the filaments and the resins now come from the database of printing materials of the suite, a check before printing compares the temperatures and the flow with what the database says of the chosen filament, and the READMEs show drawings of the five workspaces made from the model of the window. The slicer can change tool between layers with a purge tower, iron the top and write the pressure advance, lay layers whose height follows the shape, draw in the first layer against the flared foot and hold every line to a limit of the flow (also the one the maker gives for the filament), and tell where the time goes; the Bambu link is made through the server with the certificate pinned, and a stand-alone driver reads the state and pauses, resumes and stops a print over a pinned secure channel, against a printer made in memory. A job is now checked against the printer: the highest speed, acceleration and flow its maker states are kept to, a starting process can be chosen when slicing, and the start and end G-code of the person is added only when every line of it is allowed. A slice of a printer of the Bambu family can be written as a `.gcode.3mf` package, which no printer has been given yet; the part can be turned, sized and copied on the bed; and the window chooses a starting process, takes the start and end G-code of the person and shows what was held to the printer and why. The work can be kept in a project of the suite (`.eh3d`), of which this program writes the branch `3dp/` only, and the panel of the attachments of that project is in the window. A key that this version does not know in the settings or the printer profile of a project is told and kept, not refused; in a file of yours on disk it is refused. The project also keeps the start and end G-code of the person, and the temperatures of the G-code it holds are compared with the limits of the printer; the checker, the relative moves of the blocks and the tools of RepRapFirmware were corrected. The slicer gained slower walls where they hang, support interface layers, temperatures of the first layer, an overlap of the infill, the order of the walls, a seam in the sharpest corner, retraction only across walls, a wipe, pauses at layers and progress marks, none of them printed; the G-code of a project is drawn by layers and its moves and the commands that act on the machine are checked; a project keeps a printer profile that can only lower limits; the start of a Klipper job, the change of tool and the lift over a raft were corrected. The program gained drivers for PrusaLink and Duet, guided calibrations (the command `calibrate`), the export of a printer for other slicers (the command `export-profile`), the sharing of parts among plates and the order of printing one part after another, the offsets of the heads of a toolchanger with the grouping of filaments by nozzle, and the skeleton of tree supports, all of them written and tested on a computer and none of them tried on a printer; of the last two, the tree supports are now sliced when `support_style = tree` (off by default) and the grouping by nozzle is not used by the slicer yet. The roadmap of the repository (`ROADMAP.md`) ties the work to the steps H0 to H9.

## Capabilities

The official state of each capability is in `REQUIREMENTS.md`. The register has 270 requirements: 236 implemented, 29 prototype, 5 planned and 0 validated. By progress: 236 done, 29 partial, 0 pending and 5 blocked. This page never states a state that `REQUIREMENTS.md` does not.

## Open questions

* Which printers are the first to be verified on hardware (a Bambu Lab A1 and a P1S are planned).
* The first reading of a real printer by the direct link, with a person beside the printer.
* Whether slicing may also run in the server.

## What it needs from other repositories

* EH3D-COMMON: the docking frame, the server client, the database of printing materials, the project of the suite and the panel of its attachments with its viewer.
* EH3D-SERVER: the `printer3d` plugin whose routes the client speaks.
* A real printer, a real server and a person at them, for every proof that a simulator cannot give.

## Known technical debt and omitted tests

* 1861 tests (`#[test]` lines of `src/`, `tests/` and `crates/`, the method of `tests/readme.rs`; nine of them keep this register true), all on a computer, with fixed seeds where chance is involved.
* No driver has spoken to a real printer or a real server; the simulators are written in this repository and prove the logic, not that a real printer answers the same way.
* The window has not been looked at on a screen by a person.
* The temperature limits of the catalog are the ones that the makers state and have not been compared with a printer.
