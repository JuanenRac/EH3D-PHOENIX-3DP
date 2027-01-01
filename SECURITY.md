# Security policy

EH3D-PHOENIX-3DP reads files that other people may send (models, packages, settings, profiles) and answers of printers and servers. It never panics on them and refuses a value that makes no sense, but it has had no independent review.

What it does **not** do: it does not know the real limits of your machine, and it does not decide whether what it produces is safe to run. The temperature limits of the profiles are the ones that the makers state for each model; every profile says `verified = false` until someone has tried it on a machine. A result that was produced without errors is not a verified result: a person must check it before anything is run on a printer.

What it enforces: a temperature above the limit of the model is refused (never cut down), in the writers of G-code, in the drivers and in the checker of programs; raw G-code is switched off by default and, when on, is one line at a time and keeps to the same limits; a job put in the queue of the server never asks to start by itself.

Secrets: the token of the server and the keys of the printers are held in a type that prints `***`; the settings are shown with the token hidden.

Network: the program speaks over the network only to what you set up, and every one of these is off or empty until then.

* The EH3D server, when you give its address and token.
* Your own printers over HTTP or HTTPS (`myprinters_network`; their orders need `myprinters_orders` too). An `https://` address needs `myprinters_tls` and the certificate written in the settings.
* The direct link to a Bambu Lab printer (`bambu_direct`): TLS to the pinned certificate, with the access code in the keychain of the system. Upload and reading of its files have their own switches.
* The secure WebSocket that follows a printer, when you switch it on.
* The notice of new versions, when you switch it on: it asks where the releases are published and checks the signature of the answer.

All of these have been tried only against simulators and servers made for tests, never against a real printer.

Please report a vulnerability privately to **electrohobby3d@gmail.com**, with the file or the steps that show it. Do not open a public issue for it.
