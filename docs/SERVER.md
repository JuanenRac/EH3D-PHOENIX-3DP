# How the program fits with the EH3D server

The EH3D server (`eh3d-server`) and the programs around it are the centre of the suite: the machines, the jobs and the permissions live in the server, and the programs are clients of it. PHOENIX-3DP is one more client. It can also work on its own, talking straight to a printer, but that stand-alone mode is an option that is off by default and has no shared queue and no permissions.

## The settings of the link

They are the same keys, with the same ranges and defaults, as the common client of the suite (`eh3d-serverclient`, which this program uses: `p3dp-server-bridge` hands every key to it, so a value the suite refuses is refused here too). They are read from the settings file (`--config FILE`, see `examples/phoenix-3dp.cfg`).

| Key | Range | Default | Meaning |
|---|---|---|---|
| `server_address` | `host:port`, or empty | empty | the server; empty means there is none and nothing is sent |
| `server_token` | text without spaces | empty | the token of the program; never shown, never logged. With the keychain on, the window moves it there under the address of the server, so another address does not get it |
| `server_token_keychain` | `on` or `off` | `on` | keeps the token in the keychain of the system; off keeps it in the settings file |
| `server_machine` | text | empty | the machine the jobs are for |
| `server_timeout_s` | 1 to 120 | 15 | how long one try may take |
| `server_retries` | 0 to 5 | 2 | how many more tries after a failure on the network |
| `server_mdns` | `on` or `off` | `off` | look for the server on the local network (nothing announces it yet) |
| `server_max_answer_mib` | 1 to 256 | 8 | the most MiB read from one answer |
| `server_station_key` | the key of a station (`eh3dst_...`), or empty | empty | write-only: the key of this station on the server; the login sends it, so the server counts the login as made at the workshop and not on a phone |
| `server_plain_any_host` | `on` or `off` | `off` | plain HTTP also to an address outside the local network, where anybody on the way can read the token |
| `server_tls_pin` | SHA-256 fingerprints (64 hexadecimal digits, colons allowed), up to 4, comma-separated, or empty | empty | with an `https://` address only a certificate with one of these fingerprints is taken; with none, nothing is sent |
| `server_tls_pinning` | `on` or `off` | `on` | off takes any certificate of an `https://` address (still encrypted, but whoever answers is believed): a bench only |
| `direct_mode` | `on` or `off` | `off` | the stand-alone mode: straight to a printer when there is no server |

A value out of its range is an error that names the key and the line, and changes nothing. With no address, no discovery and no stand-alone mode, nothing is sent anywhere. A warning is given when the token would travel without encryption to an address outside the local network.

## The retry rules

A connection that could not be made is tried again for any request, because nothing was sent. A time-out, a broken connection or a 502, 503 or 504 is tried again only for GET, PUT and DELETE; a POST (a job) is never sent twice by the client. The pauses double up to two seconds. For the server they are the rules of the common client; for a printer reached straight (Moonraker, OctoPrint) they are in `p3dp-link/src/retry.rs`, over `TcpTransport` (plain HTTP/1.1, no TLS, a limit of time to connect and to each read, a limit on the head and the body of an answer, and no byte that could start another request), and tested with a fixed seed against a socket of the same computer.

## The printer plugin

The server serves a plugin for 3D printers (`printer3d`) under the generic routes of its machines and jobs. The client of `p3dp-server-bridge` speaks these routes; it has been tried against a double of them in memory, never against a running server.

| Route | Use |
|---|---|
| `GET /api/v1/health` | is the server there (no token is sent) |
| `POST /api/v1/auth/login`, `refresh`, `logout` | the login of the program, with the application `phoenix-3dp` (the server needs that name in `auth_extra_apps`, or a token of a program) |
| `GET /api/v1/work/machines` | the machines of every plugin; the client keeps the ones whose plugin is `printer3d`, with their model, connection, limits of temperature and whether they are latched |
| `GET /api/v1/work/machines/{id}/temperatures`, `.../layer` | the heaters with their limits, and the layer a print is at |
| `POST /api/v1/work/machines` | an administrator makes a machine for a profile of the catalog (the model that the server knows, or `generic`, the conservative limits) |
| `POST /api/v1/work/jobs` | puts a program in the queue; the program is read first and a temperature over the limit is refused with its line and nothing is sent |
| `GET /api/v1/work/jobs`, `GET /api/v1/work/jobs/{id}` | the queue and one job |
| `POST /api/v1/work/jobs/{id}/start`, `pause`, `resume`, `cancel` | what a person does to a job |
| `PUT /api/v1/work/machines/{id}/temperatures` | a target for one heater (`hotend`, `bed` or `chamber`); checked here against the stricter limits first, and again by the server (`422 temperature_over_limit`, `422 bad_heater`) |
| `GET /api/v1/work/machines/{id}/compat/moonraker`, `.../compat/octoprint` | the state in the shape of another program's answer; the server gives it only when the machine has the setting `compat` (otherwise `501 not_supported`) |
| `POST /api/v1/work/machines/{id}/emergency-stop` | heaters off and motors released at once; the machine stays latched until an administrator calls `.../release` |

The limits of temperature are checked twice: by the program with the stricter of its own profile and the limits the server reports for the machine, and by the server, which refuses a program over its limits whoever sends it (`422 program_over_limit`).

## The queue never starts a job by itself

The program only ever *queues* a job. Starting it is a separate call that needs a `Confirmation`, a value that only the call standing for a person's click can make, so code that has the id of a job cannot move a printer. Whether the server starts queued jobs by itself (`auto_start_queue` of the machine) is the policy of the server, off by default, and the program never asks for it.

## What the server will own

The connection to each printer (one owner per printer, so the clients never open their own), the credentials of the printers (encrypted at rest; the clients only see identifiers), the queue, the history, the camera relay and the permissions per user and per printer. Slicing may also run in the server, as an option. The queue, the plugin and the limits are in the server; the credentials of the printers and the camera relay are still to come.

## The Bambu local link and its TLS

A Bambu Lab printer in LAN mode can be reached through the server or by the program itself (the direct link at the end of this section). Through the server, it is reached by the server (MQTT on TLS, with the user and the access code of the printer), which compares the SHA-256 fingerprint of the certificate that the printer shows with the one pinned on the machine, in constant time, before anything is written to it. The client of this program makes the machine (`MachineConnection::BambuLan`: the address, the serial number, the fingerprint and the access code); it sends nothing without a fingerprint of 64 hexadecimal digits, takes out the colons and the capitals, writes the access code once and never prints it, and tells the three troubles of the link by their codes, which the common client of the suite has in eight languages:

| Code | Status | What it means |
|---|---|---|
| `bambu_lan_off` | 409 | the switch `bambu_lan_enabled` of the server is off, so only the simulated printer (the address `sim`) is reached |
| `printer_untrusted` | 502 | no fingerprint is pinned, or the certificate of the printer is not the pinned one |
| `printer_disconnected` | 502 | the printer does not answer |

The switch is read from the light list of values that any login may read (`GET /api/v1/settings/values?keys=bambu_lan_enabled`), which has an `ETag`; asked again with `If-None-Match`, the server answers `304` while nothing has changed. It is off in a server as it is made, so a real address is refused until its owner turns it on.

### The two ways to reach a Bambu Lab printer with TLS

* **A. Through the server (chosen).** Nothing to add: the server already holds the TLS, the pinned fingerprint and the check in constant time.
* **B. The direct link of the program.** Written: `p3dp-tls` is a connector over rustls behind the seam of `p3dp-link`, and `bambu_session` keeps the conversation. The certificate is the one of `bambu_fingerprint`, or the one remembered at the first connection when `bambu_remember_certificate` is on; another one gets not one byte. The access code lives in the keychain of the system and never in the settings file. It is off until `bambu_direct = on`, and every order that heats, moves, pushes filament or starts a job has its own switch, off by default, and a confirmation.

## The settings of the direct link

| Key | Default | What it is |
|---|---|---|
| `bambu_direct` | off | whether the program may talk to the printer at all |
| `bambu_host`, `bambu_serial` | empty | the address and the serial number of the printer |
| `bambu_port` | 8883 | the port of MQTT on TLS |
| `bambu_fingerprint` | empty | the SHA-256 of the certificate; it wins over a remembered one |
| `bambu_remember_certificate` | off | take the certificate of the first connection and require it afterwards |
| `bambu_remembered_certificate` | empty | written by the program |
| `bambu_timeout_s` | 10 | how long to wait for the printer (2 to 60) |
| `bambu_refresh_s` | 300 | how often the whole state is asked for again (5 to 3600) |
| `bambu_allow_heat`, `bambu_allow_motion`, `bambu_allow_extrusion`, `bambu_allow_start` | off | the switches of the orders |
| `bambu_max_move_mm`, `bambu_max_extrude_mm` | 10 | the longest single move and push of filament (0.1 to 50) |
| `bambu_max_nozzle_c`, `bambu_max_bed_c` | 260, 80 | the highest temperatures that are sent (up to 300 and 120) |
| `bambu_min_extrude_c` | 170 | filament moves only with the nozzle at least this hot |
| `bambu_allow_upload` | off | the switch of writing a file to the storage of the printer (the switch of the jobs does not open it) |
| `bambu_allow_files_read` | off | the switch of listing and reading the files of the storage of the printer (`bambu-direct files` and `fetch`); it never writes, and the switch of the upload does not open it |
| `bambu_ftps_port` | 990 | the port of the FTP over TLS of the printer |
| `bambu_upload_timeout_s` | 300 | the most time the whole upload may take (10 to 3600) |
| `bambu_max_upload_mb` | 100 | the largest file that is uploaded, in megabytes (1 to 2048); a larger file is refused, never cut |
| `bambu_camera_port` | 6000 | the port of the camera |

## The settings of the secure WebSocket (Moonraker and OctoPrint)

The live state of a Moonraker or OctoPrint printer can also be followed over `wss://` (`p3dp-tls`, the `tungstenite` library over the same pinned TLS channel as the direct link to a Bambu Lab printer). The certificate of such a printer is its own, so it is known only by its fingerprint: the SHA-256 written in `wss_fingerprint` is compared with the certificate that is shown before the handshake of the WebSocket and the API key are sent, and another certificate gets nothing. With no fingerprint nothing is connected, and no setting takes any certificate. The API key is not a setting. The plain `ws://` link is unchanged.

| Key | Default | What it is |
|---|---|---|
| `wss_link` | off | whether the program may open the secure WebSocket at all |
| `wss_family` | moonraker | `moonraker` or `octoprint` |
| `wss_host` | empty | the name or address of the printer or of its proxy |
| `wss_port` | 443 | the port (1 to 65535) |
| `wss_path` | empty | empty: `/websocket` (Moonraker) or `/sockjs/websocket` (OctoPrint); or a path that starts with `/` |
| `wss_fingerprint` | empty | the SHA-256 of the certificate; required |
| `wss_timeout_s` | 10 | how long to wait for the connection and for the next message (2 to 60) |

### Upload, start of a project and camera of the direct link

* **Upload** (`phoenix-3dp bambu-direct upload FILE --yes`): a `.3mf` or a `.gcode` with a plain name goes by FTP over TLS (implicit, port 990) to the storage of the printer. It needs `bambu_allow_upload = on` (off by default) and `--yes` each time, is refused while a job is under way or the state is unknown, is refused when it is over `bambu_max_upload_mb` (before the file is read) or when a `.3mf` is not a zip, and stops after `bambu_upload_timeout_s`. Both connections (the control one and the one of the data) are opened only to the pinned certificate, and the address in the answer to PASV must be the one of the printer; a certificate that is only remembered at a first use is never taken for an upload. A file that was cut by an error stays cut on the printer, and a file with the same name is written over. Failures carry a code: `bambu-upload-bad-code`, `-timeout`, `-no-connection`, `-refused` (with the code of the FTP), `-bad-reply`, `-wrong-certificate`, `-invalid`.
* **Files of the printer** (`bambu-direct files --yes` and `bambu-direct fetch NAME FILE --yes`): the names and sizes of the `.3mf` and `.gcode` files on the storage, and one of them into a file of this computer that did not exist. It goes through the same FTP over TLS to the pinned certificate as the upload (`LIST` and `RETR` are the only commands that read; the client has none that writes, deletes or renames), needs `bambu_allow_files_read = on` (off by default) and `--yes` each time, takes only plain names that end in `.3mf` or `.gcode`, cuts and refuses a file over `bambu_max_upload_mb` and stops after `bambu_upload_timeout_s`. Tried only against printers made in memory and a simulator on a socket of the same computer.
* **Start of a project** (`bambu-direct start-project NAME [PLATE] --yes`): the `.3mf` that is on the printer (for instance one just uploaded) is started with the message `project_file`, with the switch `bambu_allow_start`, the yes, and only when the printer reports that it is idle. The shape of the message is the public description of the protocol; where the printer keeps the file (`file:///sdcard/NAME`) has not been seen on a printer.
* **Camera** (`bambu-direct camera PICTURE.jpg [COUNT]`): reads one to 600 pictures of the camera into new files (a file is never written over). It only reads, needs `bambu_direct = on` and a pinned certificate, and fails with `bambu-camera-bad-picture` (a size that lies, not a JPEG, the line closed: a wrong access code or a camera that is off), `-timeout`, `-no-connection` or `-wrong-certificate`. The window does not show the picture yet.

The tests run a simulated printer over TLS on a socket of the same computer (`tests/bambu_direct.rs`, and `tests/bambu_upload.rs` for the FTP, the camera and the start of a project). No real printer has been reached by this program.
