<!-- =============================================================================
EH3D-PHOENIX-3DP
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_PHOENIX_3DP_BANNER.svg" alt="EH3D-PHOENIX-3DP banner" width="100%">
</p>

# <img src="images/brand/icon-64.png" alt="" width="40" height="40" align="absmiddle"> EH3D-PHOENIX-3DP
<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | 🇫🇷 <b>Français</b> | <a href="README_ita.md">🇮🇹 Italiano</a> | <a href="README_deu.md">🇩🇪 Deutsch</a> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### Préparer et envoyer des impressions 3D : modèles, profils d'imprimante, G-code sûr et la liaison avec vos imprimantes et le serveur EH3D

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.3-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
  <img src="https://img.shields.io/badge/Tests-1861-4CAF50.svg" alt="Tests">
</p>

---

**Contrôle d'honnêteté - ce qui fonctionne vraiment aujourd'hui :** un espace de travail Rust de neuf bibliothèques et un programme en ligne de commande (`phoenix-3dp`) avec 1861 tests qui s'exécutent sur un ordinateur. Il lit et vérifie des modèles STL, OBJ et 3MF, contient un catalogue de 120 profils d'imprimante construits à partir de données publiques (aucun essayé sur une machine), écrit du G-code pour les dialectes Marlin, Klipper, RepRapFirmware et Bambu avec des limites de température qui refusent une valeur au lieu de la rogner, et pilote des imprimantes Moonraker et OctoPrint et le serveur EH3D, mais seulement contre des simulateurs (en mémoire et sur un socket de cet ordinateur). Il découpe un modèle fermé en couches planes avec des périmètres, un remplissage rectiligne et des peaux pleines (un petit trancheur avec remplissage en grille et en gyroïde, ponts, supports simples, coutures, largeur variable, levée en déplacement, jupe, bordure ou radeau, mode vase, couches courtes ralenties, rétraction qui suit le déplacement et une estimation du temps avec accélération ; plusieurs matériaux par hauteur avec une tour de purge, le lissage du dessus, l'avance de pression, des couches dont la hauteur suit la forme, une première couche rentrée contre le pied d'éléphant et une limite du débit, mais pas encore de peinture des couleurs) ; la fenêtre, le cadre ancrable de la suite avec cinq espaces de travail (compilée avec `--features gui`), n'a pas été vue sur un écran par une personne ; rien n'a tourné sur une vraie imprimante.

---

> **État de sécurité :** ce programme ne commande pas une machine à lui seul et n'est pas un système de sécurité. Ce qu'il produit doit être vérifié par une personne avant tout lancement sur une imprimante ; rien de tout cela n'a tourné sur du vrai matériel.

> **Noms de tiers :** les noms de fabricants, de modèles et de protocoles d'imprimantes (Bambu Lab, Prusa, Creality, Klipper, Moonraker, OctoPrint, Marlin et d'autres) appartiennent à leurs propriétaires et ne servent qu'à dire de quelle machine ou de quel protocole il s'agit ; ce programme n'est ni fait, ni approuvé, ni parrainé par eux. Il est écrit à partir de documentation publique et de faits, pas à partir du code, des textes, des icônes ni des fichiers de profil d'un autre trancheur ; son nom, son graphisme et ses textes lui sont propres.


## 📋 En un coup d'œil

| | |
|---|---|
| Version | `0.2.3` |
| Maturité | Fonctionnel |
| Tests | 1861 |
| Pile technique | Rust |
| Sur du matériel réel | Pas essayé : rien de tout cela n'a tourné sur une imprimante, pas même sur une Bambu Lab A1 ou une P1S. |

**Aller à  :** [Présentation](#-présentation) · [Architecture](#-architecture) · [Démarrage rapide](#-démarrage-rapide) · [Tests](#-tests) · [Structure](#-structure-du-dépôt) · [Liés](#-projets-liés)

## 🚦 État du projet

Chaque ligne est une partie de ce dépôt et le feu dit où elle en est aujourd'hui. Elle est écrite d'après ce que le dépôt peut montrer (tests, compilations, exécutions), pas d'après ce qui est prévu.

🟢 Fait et vérifié · 🟡 Fonctionne, avec des limites connues · 🟠 À moitié fait ou pas encore vérifié · 🔴 Pas fait ou ne fonctionne pas

| Domaine | État | Ce que cela veut dire ici |
|---|---|---|
| Cœur | 🟡 | unités en nanomètres, le maillage et ses vérifications, les limites des lecteurs, un petit lecteur JSON et un secret qui ne s'affiche jamais ; testé sur ordinateur avec des entrées normales et abîmées. |
| Modèles et fichiers | 🟡 | STL (texte et binaire), OBJ et 3MF de base sont lus avec des limites de taille et des refus qui disent ce qu'ils ont trouvé ; le paquet 3MF propre, le STL binaire, l'OBJ et le fichier de G-code sont écrits ; des projets 3MF d'autres programmes on lit les objets, les plateaux et quelques réglages (lecture seule) ; vérifié avec des tests de fuzzing, pas avec une collection de vrais fichiers d'autres programmes. |
| Profils d'imprimante | 🟠 | 120 modèles à partir de données publiques (volume, buses, dialecte, modes de connexion, limites du fabricant pour les 46 premiers, dont les Bambu Lab A1 et P1S, et limites prudentes du programme pour les autres, qui le disent ; les filaments de la base de données des matériaux d'impression de la suite (477, les profils génériques et ceux que publient les fabricants) vérifiés contre l'imprimante et la buse, sept résines de la même base et des modifications d'un profil qui disent ce qui a changé) ; tous disent `verified = false`, car aucun n'a été essayé sur une machine. |
| G-code | 🟡 | écrivains pour les quatre dialectes avec un début et une fin sûrs ; une température au-dessus de la limite est refusée et rien n'est écrit ; un vérificateur trouve les lignes d'un programme qui dépassent une limite ; jamais exécuté sur une imprimante. |
| Pilotes d'imprimante | 🟠 | Moonraker et OctoPrint sur un transport, essayés seulement avec des simulateurs de leurs protocoles ; une liaison directe avec une imprimante Bambu Lab en mode LAN (MQTT sur TLS vers un certificat épinglé, désactivée par défaut) lit l'état et envoie des ordres, essayée seulement avec une imprimante simulée sur le même ordinateur. Les mêmes cinq panneaux montrent une imprimante inventée ou un fichier de capture (`bambu-state`). Ce programme n'a lu ni commandé aucune imprimante réelle. |
| Liaison avec le serveur | 🟠 | les réglages de la liaison et un client du greffon d'imprimantes du serveur au-dessus du client commun de la suite (connexion, renouvellement, nouvelles tentatives, erreurs en huit langues), essayé contre un serveur en mémoire ; jamais contre le vrai serveur. |
| Trancheur | 🟡 | couches planes d'un maillage fermé, périmètres, remplissage rectiligne, en grille ou en gyroïde, peaux pleines, ponts, supports simples, coutures, largeur variable, G-code par dialecte, un aperçu par couches sous forme de données et une estimation du temps avec accélération ; vérifié par des propriétés sur des formes à graine fixe (le plastique déposé est le volume de la pièce, rien ne sort du plateau, aucune température ne dépasse une limite) ; aucune impression n'en est sortie sur une imprimante. |
| Ligne de commande | 🟡 | `phoenix-3dp` (`printers`, `info`, `check-profile`, `convert`, `filaments`, `resins`, `slice`, `project`, `version`) exécute les fonctions des bibliothèques et affiche le résultat ; chaque erreur revient sous forme de message et d'un code de sortie non nul. |
| Tests | 🟡 | 1861 tests réussissent (`cargo test --workspace` + `cargo test --features gui`), avec des cas normaux, des cas limites, des entrées abîmées et une graine fixe là où il y a du hasard. |
| Sécurité | 🟡 | Rust sûr et simple (`forbid(unsafe_code)`) : une limite est un refus et jamais une coupe ; le jeton ne s'affiche jamais ; rien ne panique sur les fichiers reçus ; pas de revue indépendante. |
| Fenêtre | 🟠 | Écrite avec `--features gui` comme le cadre ancrable de la suite, avec cinq espaces de travail (Préparer, Réviser, Exécuter, Configurer et Compact) dont les panneaux peuvent être retirés, remis, déplacés, groupés en onglets, flottants et repliés, et une barre de menus : listes d'imprimantes et de filaments avec filtres, le plan par couches avec un curseur, la file du serveur avec un démarrage qui demande une confirmation, un arrêt d'urgence, des raccourcis modifiables, un mode image (`--shot`), une vue 3D du plateau avec les pièces en volumes ombrés, un panneau de pièces avec orienter auto et disposer, la découpe en arrière-plan avec estimations, des limites de température modifiables et un aspect sombre et un aspect clair ; la disposition est gardée dans le fichier de réglages ; la logique est testée sans écran et le README montre des photos de la fenêtre, prises par le programme lui-même sur un écran virtuel, et des dessins des espaces de travail faits à partir du modèle ; personne n'a utilisé la fenêtre sur un écran réel. Sous la barre de menus se trouve un ruban à quatre vues, l'arrêt toujours en premier. |
| Matériel réel | 🔴 | Pas essayé : rien de tout cela n'a tourné sur une imprimante, pas même sur une Bambu Lab A1 ou une P1S. |
| Documentation | 🟡 | README en huit langues, le journal des modifications, le dossier `docs/` (architecture, feuille de route, ce qui n'est pas encore fait, le serveur) et les deux images dessinées depuis `docs/`. |

## 🎯 Présentation

* **L'idée :** PHOENIX-3DP est le programme d'impression 3D de la famille PHOENIX. Le serveur EH3D et ses clients sont le centre de la suite : ce programme est un client de plus du serveur, et le mode autonome qui parle directement à une imprimante est une option désactivée par défaut.
* **Les modèles** (`p3dp-formats`) : STL (texte et binaire), OBJ et 3MF de base sont lus avec des limites de taille, de nombre de triangles et de contenu d'un paquet ZIP ; ce qui ne peut pas être lu est refusé avec le nom de ce qui a été trouvé. Il écrit du STL binaire, de l'OBJ, son propre paquet 3MF et des fichiers de G-code. Les projets enregistrés en 3MF par d'autres programmes sont lus pour leurs objets, plateaux et quelques réglages (lecture seule, avec des limites contre les paquets conçus pour nuire).
* **Les profils** (`p3dp-profiles`) : un catalogue de 120 modèles d'imprimante, FDM et résine, écrit à partir de faits publics : volume, buses, dialecte, modes de connexion, système multi-matériaux et températures maximales (le chiffre du fabricant pour les 46 premiers modèles, les limites prudentes du programme pour les autres, et chaque profil dit lesquelles). Les filaments (477 : les profils génériques, qui gardent leurs anciens identifiants comme `generic-pla`, et ceux que publient les fabricants) viennent de la base de données des matériaux d'impression de la suite (`eh3d-printmaterials`), se cherchent par fabricant, matière ou nom et sont vérifiés contre l'imprimante et la buse : un couple qui ne convient pas est refusé avec les raisons. Sept résines génériques de la même base (standard, lavable à l'eau, tenace, flexible, calcinable, transparente et haute définition) viennent avec les expositions et la levée de leur type comme points de départ. Un profil peut être modifié depuis la ligne de commande : le résultat est vérifié en entier, un profil modifié n'est plus `verified`, et une limite de température relevée au-delà du chiffre du fabricant (le plateau d'une Bambu Lab A1 mini, 80 C, relevé à la main à 100 C) est permise et signalée. Chaque profil dit s'il a été essayé sur une machine ; aucun ne l'a été.
* **Les imprimantes de la suite et vos fichiers :** `machines` et `machine` affichent le catalogue d'imprimantes d'EH3D-COMMON (Bambu Lab A1, P1P et P1S, trois modèles Creality et deux Artillery), chaque chiffre avec la page de son fabricant, avec les filaments et procédés de départ ; ses chiffres priment sur le tableau pour ces modèles et les deux Artillery sont ajoutés, le programme propose donc 122 imprimantes. `import` reprend les réglages d'un projet 3MF ou d'un profil JSON ou INI à vous et indique chaque clé appliquée, non appliquée, non utilisée ou non lue ; la valeur d'une clé non utilisée n'est jamais affichée. Rien n'est envoyé à une imprimante.
* **La machine est respectée :** `slice` accepte `--process draft|standard|fine|strong` pour la buse, respecte la vitesse, l'accélération et le débit maximaux annoncés par le fabricant (une vitesse supérieure est refusée et nommée, jamais rabotée ; le débit ralentit une ligne sans l'amincir) et ajoute votre propre G-code de début et de fin avec `--start-gcode` et `--end-gcode`, vérifié ligne par ligne contre les températures et le volume. `fit` indique, sans trancher, si la pièce avec sa bordure ou son radeau tient (aussi tournée), ce qui dépasse les limites et ce qui reste à vérifier sur la page du fabricant. Rien de cela n'a été essayé sur une imprimante.
* **Le G-code** (`p3dp-gcode`) : des écrivains pour Marlin, Klipper, RepRapFirmware et Bambu, chacun avec un en-tête, un début et une fin sûrs ; une température ou un mouvement non permis est refusé, jamais rogné. Un vérificateur lit n'importe quel programme et trouve les lignes qui dépassent les limites d'un modèle.
* **La liaison** (`p3dp-link`) : un trait de pilote, un état normalisé (quinze états, températures, travail, alertes) et une liste de commandes ; Moonraker et OctoPrint sont implémentés sur un transport (un HTTP simple écrit avec la bibliothèque standard, avec des limites de temps et de taille, essayé sur un socket de cet ordinateur) et testés contre un simulateur en mémoire de chaque protocole. Bambu LAN dispose aussi de sa propre liaison directe (`p3dp-tls`), désactivée par défaut. Elle peut aussi téléverser un `.3mf` ou un `.gcode` vers l'imprimante par FTP sur TLS (désactivé par défaut, confirmé à chaque fois, refusé pendant un travail, avec des limites de taille et de durée), lancer un projet déjà présent sur l'imprimante et lire sa caméra ; essayée seulement avec un simulateur.
* **Le serveur** (`p3dp-server-bridge`) : les réglages `server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries` et `server_mdns`, et un client du greffon `printer3d` du serveur au-dessus du client commun de la suite (`eh3d-serverclient`) : les travaux entrent dans la file et attendent qu'une personne les lance, les limites de température sont vérifiées avant tout envoi, et il y a l'arrêt ; testé contre un serveur en mémoire.
* **Le trancheur** (`p3dp-slicer`) : couches planes d'un maillage fermé, périmètres, remplissage rectiligne, en grille ou en gyroïde avec peaux pleines, ponts, supports simples, coutures, largeur variable, levée en déplacement, lissage du dessus, avance de pression, couches dont la hauteur suit la forme, première couche rentrée contre le pied d'éléphant, limite du débit, plusieurs matériaux par hauteur avec une tour de purge, G-code pour les dialectes du programme via son écrivain et l'aperçu par couches sous forme de données, avec une estimation du temps qui utilise l'accélération ; il refuse, sans jamais rogner, ce qui ne tient pas sur le plateau, dépasse une limite de température ou n'est pas un maillage fermé.
* **Le visualiseur** (`p3dp-viewer`) : le modèle du visualiseur 3D sans code graphique : une caméra orbitale en perspective, la sélection au clic et par cadre sur le plateau, la plage de couches et les lignes d'un plan pour une carte graphique. Le dessin avec wgpu est compilé avec la fenêtre (`--features gui`) et utilisé avec `canvas = wgpu`, désactivé par défaut ; il n'a pas été essayé sur un écran.
* **Autres fichiers :** le G-code binaire (`bgcode`) et les paquets ouverts de couches de résine (`.sl1`) sont lus par leurs seuls en-têtes, avec une estimation du temps d'exposition ; les fichiers binaires des imprimantes à résine (`.goo`, et `.cbddlp` et `.ctb` de version 2) sont lus d'après les descriptions publiques de leurs formats avec des limites strictes : l'en-tête, la taille du pixel, les couches et les expositions, après avoir compté les séquences de chaque couche et appliqué la somme de contrôle ou le chiffrement de la description ; un `.ctb` de version 3, avec ou sans clé, est lu de la même façon mais n'est PAS VÉRIFIÉ avec de vrais fichiers, et le dit ; `.ctb` des versions 4 et 5, `.photon`, `.pwmx`, `.phz`, `.fdg` et `.lys` sont refusés avec `unsupported format (version)` ou `unsupported format (type)`. Les vignettes d'un G-code binaire sont listées et la plus grande peut être extraite (`project FICHIER --thumbnail SORTIE`), et les chiffres et vignettes des commentaires d'un G-code simple (le filament utilisé, la durée, la hauteur de couche) sont lus de la même façon, seulement depuis son début et sa fin. Le G-code d'un fichier de G-code binaire peut être décompressé en texte (`project FICHIER --extract-gcode SORTIE`), et `check-profile --gcode` le juge comme un G-code simple.
* **Pas encore fait :** l'essai sur un écran du dessin 3D des couches, la peinture des couleurs, la vue en direct de la caméra de la liaison directe Bambu (la fenêtre prend une image à la fois), et les autres transports. La feuille de route est dans `docs/ROADMAP.md` et ce qui manque dans `docs/NOT_YET.md`.

## 🧩 Rôle dans EH3D

EH3D-PHOENIX-3DP est le programme d'impression 3D de la famille PHOENIX de la EH3D Fabrication Suite. Aujourd'hui c'est un ensemble de bibliothèques et une ligne de commande ; la fenêtre se compile avec `--features gui`. Le serveur `eh3d-server` et ses clients sont le centre de la suite : les imprimantes, la file et les permissions sont destinées à vivre dans le serveur (le greffon `printer3d` l'y sert), et ce programme lui parle avec les réglages communs de la suite. Voir [docs/SERVER.md](docs/SERVER.md).

## 🏛️ Architecture

<p align="center">
  <img src="images/architecture.svg" alt="Architecture de EH3D-PHOENIX-3DP : qui l'utilise, ce qu'il contient et de quoi il dépend" width="100%">
</p>


Comment les parties de ce dépôt s'articulent : qui l'utilise, ce qu'il contient et de quoi il dépend. L'image est dessinée depuis `docs/architecture.json` et vérifiée avec le code.

## 🖼️ Captures d'écran

Photographies de la fenêtre, prises par le programme lui-même avec son mode image (`--shot --demo` : un modèle et un serveur créés en mémoire, donc rien n'atteint une imprimante) :

<p align="center">
  <img src="images/screenshots/prepare.png" alt="Préparer : les réglages d'impression avec le processus de départ, votre G-code de début et de fin et ce qui a été limité, le modèle sur le plateau et les objets" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/preview.png" alt="Aperçu : le modèle tranché, la légende du G-code, les réglages d'impression et le temps, le filament, le coût et les couches" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/device.png" alt="Appareil : les machines du serveur, l'état de la machine simulée et la file d'attente" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/project.png" alt="Projet : enregistrer, ouvrir et exporter, les réglages de la fenêtre et les raccourcis clavier" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/attachments.png" alt="Pièces jointes : un projet de la suite ouvert, avec la liste de ses pièces jointes, un document avec macros marqué comme dangereux et le projet visible sous la barre supérieure" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/program.png" alt="Projet de la suite : son G-code, avec les lignes comptées, les températures et les mouvements vérifiés par rapport à l'imprimante, une commande qui agit sur la machine signalée et une couche dessinée vue de dessus" width="100%">
</p>

<p align="center">
  <img src="images/layouts/prepare.svg" alt="Espace Préparer : la barre de menus en haut ; les réglages d'impression et les matériaux en onglets à gauche, la vue 3D au centre au-dessus de la console et du G-code, et les objets et l'imprimante en onglets à droite." width="100%">
</p>

<p align="center">
  <img src="images/layouts/review.svg" alt="Espace Réviser : la vue 3D et l'aperçu des couches en onglets, avec la légende du G-code au-dessus des réglages d'impression à droite." width="100%">
</p>

<p align="center">
  <img src="images/layouts/run.svg" alt="Espace Exécuter : l'appareil (le serveur et ses machines), l'état de la machine et la file côte à côte." width="100%">
</p>

<p align="center">
  <img src="images/layouts/setup.svg" alt="Espace Réglages : le projet et les réglages de la fenêtre avec les pièces jointes en deuxième onglet, et la console en dessous." width="100%">
</p>

<p align="center">
  <img src="images/layouts/compact.svg" alt="Espace Compact : un seul groupe d'onglets, la vue 3D et les réglages d'impression." width="100%">
</p>

Schémas de la disposition d'usine de chaque espace de travail, faits à partir du modèle de la fenêtre (`cargo run --example workspace_pictures`) : la barre de menus et les groupes de panneaux avec leurs onglets. Les photographies et les schémas sont renouvelés par le workflow `Window pictures`.

## ✨ Fonctionnalités

* **Une limite est un refus :** une température ou un mouvement non permis est une erreur qui nomme la valeur et la limite, jamais une valeur rognée pour entrer ; les écrivains, les pilotes et le vérificateur la respectent.
* **Rien ne démarre seul :** les demandes à la file du serveur disent `auto_start: false` et demandent une confirmation ; le G-code brut est désactivé par défaut et, activé, passe ligne par ligne sous les mêmes limites.
* **Un état pour tous les protocoles :** quinze états normalisés, températures, travail et alertes, avec le texte d'origine de l'imprimante à part, de sorte que le reste du programme parle une seule langue.
* **Des simulateurs pour les tests :** chaque protocole a un simulateur en mémoire avec des pannes à la demande (pas de connexion, délai dépassé, 503), si bien que reprises, refus et arrêts sont testés sans réseau.
* **Une fenêtre à la manière d'un trancheur :** cinq espaces de travail (Préparer, Réviser, Exécuter, Configurer et Compact) dans le cadre ancrable de la suite ; des panneaux pour l'imprimante, le filament et le procédé ; une vue 3D du plateau avec les pièces en volumes ombrés ; les chiffres de chaque pièce (placer, tourner, taille), orienter auto et disposer ; la découpe en arrière-plan avec les estimations en bas ; un aspect sombre et un aspect clair. Les panneaux peuvent être retirés, remis, déplacés, groupés en onglets, flottants et repliés, la disposition est gardée dans le fichier de réglages et une barre de menus offre Fichier, Édition, Affichage, Outils, Fenêtre et Aide. La logique est testée sans écran ; la fenêtre elle-même n'a pas été vue sur un écran par une personne.
* **Salle blanche et graphisme propre :** écrit à partir de protocoles publics, de manuels et de faits ; aucun code, texte, icône ni fichier de profil d'un autre trancheur ; chaque profil dit `verified = false` tant qu'il n'a pas été essayé.
* **Huit langues :** les textes du programme et la documentation existent en anglais, espagnol, allemand, français, italien, japonais, chinois et portugais du Portugal.
* **Pas de code `unsafe` :** `#![forbid(unsafe_code)]` dans chaque crate.
* **Du modèle au fichier de l'imprimante :** la pièce peut être tournée, mise à l'échelle et copiée sur le plateau, des réglages isolés changés, un procédé de départ choisi et votre G-code de début et de fin ajouté ; ce qui est limité par l'imprimante est dit avec sa raison. Pour une imprimante Bambu, un nom finissant par `.gcode.3mf` écrit le paquet (G-code, somme de contrôle, image, chiffres), que `project` vérifie et ouvre. Aucune imprimante n'en a reçu : le fabricant n'en publie pas toute la structure.
* **Projet de la suite (`.eh3d`) avec pièces jointes :** un seul fichier avec une branche par programme de la suite, dont ce programme n'écrit que `3dp/` : les pièces avec leur placement, les réglages de découpe, l'imprimante, le filament et le G-code de la découpe. Il se trouve dans Fichier > Projet de la suite et dans la commande `project` : ouvrir, enregistrer, enregistrer sous, importer un modèle ou un programme en conservant l'original avec un rapport, prendre un modèle d'une autre branche avec une référence qui signale quand sa source change, et extraire une branche ; une écriture qui retirerait une signature ou changerait ce qui n'a pas été lu ici est d'abord demandée, et un projet qu'un autre programme a enregistré entre-temps n'est pas écrasé. Le panneau « Pièces jointes » garde dans le fichier fiches techniques, manuels, documents et autres projets et les affiche (pages PDF avec la bibliothèque PDFium du paquet, images, texte et texte des documents bureautiques) ; les programmes, scripts, fichiers avec macros, archives et types inconnus demandent confirmation avant de sortir du projet, rien n'est exécuté ni téléchargé. Le projet garde aussi votre G-code de début et de fin et votre profil de procédé : la fenêtre montre ce qu'ils changent par rapport aux vôtres et ne les utilise que si vous acceptez ; `slice` les utilise et affiche les différences (`--no-project-extras` les laisse de côté). Le G-code d'un projet est affiché, avec ses températures comparées aux limites de l'imprimante (la commande `project open` fait de même), et n'est pas chargé dans le plan ; rien n'est envoyé à une imprimante. Non essayé à l'écran par une personne. Ses couches peuvent être dessinées une à une, chaque mouvement est vérifié par rapport au volume d'impression et les commandes qui agissent sur la machine elle-même sont listées (aussi `project layers` et `check-profile --gcode`). Un projet peut garder votre profil d'imprimante, qui ne peut qu'abaisser les limites et le volume.
* **Réglages de qualité plus fins :** parois plus lentes et ventilées en surplomb, couches d'interface des supports, températures de la première couche, recouvrement du remplissage, paroi extérieure d'abord, couture dans l'angle le plus vif, rétraction seulement en traversant une paroi, essuyage à la rétraction, pauses avant les couches choisies, repères de progression et longueur minimale de la jupe ; ils sont dans le fichier de réglages et dans la section « Qualité » de la fenêtre. Tous sont désactivés tant qu'on ne les demande pas, sauf les repères de progression, et rien n'a été imprimé avec eux.
* **Une imprimante Bambu Lab sans serveur :** avec `bambu_direct = on`, l'adresse et le numéro de série, le programme parle à l'imprimante en mode LAN. Le certificat est épinglé par son empreinte (ou mémorisé à la première connexion, si vous l'activez) et le code d'accès reste dans le trousseau du système. L'arrêt, la pause et la lumière sont toujours là ; la chauffe, le mouvement, l'extrusion et le lancement d'un travail sont désactivés tant que vous ne les activez pas un par un, et chacun de ces ordres est confirmé et refusé pendant qu'un travail est en cours (éteindre un chauffage n'est pas refusé). Essayé seulement avec un simulateur, jamais avec une imprimante réelle. La fenêtre et la ligne de commande envoient aussi un fichier et prennent une image de la caméra ; l'envoi est désactivé tant que vous ne l'activez pas et demande confirmation à chaque fois, et après l'envoi d'un `.3mf` la fenêtre propose les plaques qui portent du G-code.
* **Un ruban par tâches :** quatre vues (Préparer, Aperçu, Imprimante et Projet) avec du texte sur chaque bouton et des dessins propres ; un bouton n'apparaît que lorsqu'il peut servir, ce qui n'existe pas encore est listé à part et désactivé, et l'arrêt vient toujours en premier.
* **Plusieurs matières, collisions par la forme et autres programmes :** `slice --tools` découpe avec un filament du catalogue par outil, une tour de purge et, pour un changeur d'outils, les décalages des têtes (les mêmes quatre lignes sont dans le panneau Matières de la fenêtre), et le paquet liste un filament par outil ; `check-sequence` met la tête et le portique face aux hauteurs des pièces déjà terminées ; `export-project` écrit le modèle avec les réglages du travail comme projet de la famille Prusa ou Orca. Rien de cela n'a été essayé sur une imprimante ni ouvert dans ces programmes.
* **Vos imprimantes dans une seule vue :** nommez vos imprimantes Moonraker, OctoPrint, PrusaLink (Digest ou clé d'API) et Duet dans le fichier de réglages, et `my-printers status`, ou l'onglet Appareil de la fenêtre, les affiche avec les machines du serveur. En ligne de commande, `status` se termine avec 1 quand aucune imprimante de la liste ne répond. Désactivé tant que `myprinters_network = on` n'est pas écrit ; les ordres en ligne de commande (pause, reprise, annulation, arrêt, démarrage, envoi d'un G-code vérifié) sont désactivés tant que `myprinters_orders = on` n'est pas écrit, et chacun exige `--yes`. Les clés restent dans le trousseau du système ou dans `EH3D_PRINTER_KEY_N`, jamais dans un fichier. Essayé seulement avec des serveurs de test, jamais sur une vraie imprimante. Une adresse `https://` n'est lue qu'avec `myprinters_tls = on` (désactivé par défaut) et seulement vers le certificat écrit dans `myprinter_N_fingerprint` ; `my-printers fingerprint N` le montre pour que vous le compariez. L'onglet Appareil peut aussi suivre en continu une imprimante par le WebSocket sécurisé, la liaison directe avec une Bambu liste ses fichiers et lit les plaques d'un paquet (`bambu_allow_files_read`, désactivé par défaut, lecture seule), la section multi-matériaux accepte un fichier de peinture du modèle et un projet conserve vos propres profils de filament et de procédé. Quand un projet apporte un filament portant le nom d'un filament de la base avec d'autres valeurs, les différences sont affichées et vous choisissez lequel utiliser (dans la fenêtre, ou `project open --filament-choice database|project`) ; sans question, celui de la base est utilisé et c'est signalé. `slice` accepte aussi un projet (`slice FILE.eh3d`) et utilise son filament selon la même règle. Votre choix est enregistré dans le projet et la question ne revient que si les valeurs changent.

## 🔒 Sécurité et protection

| Menace | Défense |
|---|---|
| Un fichier de modèle abîmé, coupé ou hostile | les tailles sont vérifiées avant toute allocation ; les triangles, les sommets, l'étendue, les entrées d'un paquet ZIP et ce qu'elles décompressent sont limités, et une bombe est refusée ; les tests de fuzzing coupent des fichiers valides à chaque position et injectent du bruit, et rien ne doit paniquer |
| Un paquet avec une surprise dedans (une pièce négative, un objet qui se contient lui-même, trop de composants, entités déclarées) | elle est nommée et refusée, jamais ignorée ; une entité XML déclarée est une erreur |
| Une température au-dessus de ce que permet le modèle | refusée avec la valeur et la limite ; jamais rognée à la limite ; la même règle dans les écrivains, les pilotes et le vérificateur |
| Une ligne de G-code brut qui contourne les limites | désactivé par défaut ; ligne par ligne ; vérifié avec les mêmes limites que tout le reste |
| Un nom de fichier ou un identifiant qui entre dans un chemin ou une commande | pas de dossiers, pas de `..`, pas de caractères de contrôle, seulement des extensions connues, encodage pourcent de ce qui va dans un chemin |
| Le jeton du serveur ou la clé d'une imprimante dans un journal ou sur un écran | conservé dans un type qui affiche `***` ; les réglages sont montrés avec le jeton masqué |
| Une file qui démarre un travail toute seule | les demandes disent `auto_start: false` et demandent confirmation ; que le serveur puisse démarrer des travaux seul est la politique du serveur |
| Un réseau capricieux | on ne réessaie que là où rien ne pourrait se produire deux fois : une connexion refusée est retentée pour toute demande, un délai dépassé seulement pour celles qui peuvent être renvoyées, jamais pour un POST |
| Usage non sûr de la mémoire | Rust sûr et simple avec `forbid(unsafe_code)` |
| Un ordre à l'une de vos imprimantes que personne ne voulait donner, ou sa clé dans un fichier ou envoyée à une autre adresse | la lecture et les ordres sont désactivés par défaut ; chaque ordre exige `--yes` et un état qui l'accepte ; le fichier envoyé est vérifié contre les limites du profil ; aucun ordre ne fixe une température ni ne déplace un axe de lui-même ; la clé n'est jamais dans un fichier et reste dans le trousseau pour une famille et une adresse. La liaison est en HTTP non chiffré : quiconque sur le même réseau peut la lire et la modifier |
| Un ordre à l'imprimante que personne ne voulait donner, ou un autre qui répond à son adresse | la liaison directe est désactivée ; le certificat est épinglé et un autre ne reçoit pas un octet ; chauffe, mouvement, extrusion et lancement sont désactivés, confirmés un par un et confrontés à l'état de l'imprimante ; le code d'accès reste dans le trousseau |

**Ce qui n'est pas défendu :** un programme écrit proprement n'est pas un programme sûr à exécuter. Les limites sont celles que les fabricants annoncent et n'ont pas été vérifiées sur une machine ; les pilotes n'ont connu que des simulateurs ; il n'y a pas eu de revue indépendante. Signalez une vulnérabilité en privé (voir [SECURITY.md](SECURITY.md)).

## 🔌 Interfaces

Les bibliothèques sont `p3dp_core`, `p3dp_formats`, `p3dp_profiles`, `p3dp_gcode`, `p3dp_link`, `p3dp_server_bridge`, `p3dp_slicer` et `p3dp_viewer` ; le programme est la bibliothèque `eh3d_phoenix_3dp` et la ligne de commande `phoenix-3dp`. Chaque commande affiche son résultat sur la sortie standard et signale une erreur sur la sortie d'erreur avec un code de sortie non nul (1 pour un échec de ce qui était demandé, 2 pour une faute dans la commande). Le seul accès au réseau est le transport des pilotes et de la liaison avec le serveur, et seulement vers une adresse donnée.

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

Les réglages sont un fichier de lignes `clé = valeur` (`--config FICHIER`) : les limites des lecteurs (`limit_*`), la liaison avec le serveur (`server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries`, `server_mdns`, `server_max_answer_mib`), `direct_mode` (autonome, désactivé par défaut), `lang` et `default_printer`, les prix (`price_filament_per_kg`, `price_resin_per_litre`, `resin_waste_percent`), le rapport (`report_slowest_layers`, `report_short_layer_s`), la file (`queue_refuse_duplicates`, `queue_max_waiting`) et jusqu'où un G-code simple est parcouru (`limit_gcode_head_kib`, `limit_gcode_tail_kib`, `limit_gcode_thumbnails`), les limites de la carte du plateau que juge `mesh` (`mesh_max_range_mm`, `mesh_max_step_mm`, `mesh_limits_<id d'imprimante> = PLAGE,SAUT` pour une imprimante, et `mesh_strict` : désactivé, dépasser une limite est un avertissement ; activé, un échec). Un profil d'imprimante est un autre fichier du même genre (`examples/my-printer.cfg`). Une clé inconnue ou une valeur hors plage est une erreur qui nomme sa ligne ; toutes les valeurs par défaut sont prudentes. Voir `examples/phoenix-3dp.cfg`. La fenêtre garde ses propres choix dans le même fichier : `theme` (`dark` ou `light`), `grid_mm`, `arrange_gap_mm`, `arrange_on_add`, `ui_hints`, `canvas` (`lines` ou `wgpu` : ce qui dessine les couches de l'aperçu, dès le prochain démarrage), `peek_wall_alpha` (l'opacité des parois de l'aperçu quand on regarde à l'intérieur), la disposition des panneaux dans des lignes qui commencent par `dock.` et, pour chaque imprimante dont les limites de température ont été changées, `printer_limits_<id>`. Les limites des pièces jointes d'un projet sont `attachments.max_mb` (le plus grand fichier joint ou sorti, 1024) et `viewer.max_attachment_mb`, `viewer.max_pdf_mb`, `viewer.max_image_mb`, `viewer.max_text_mb`, `viewer.max_office_mb` et `viewer.max_preview_mb` (ce qui est affiché dans le programme), chacune un nombre entier de 1 à 4096. La clé de ce poste (`server_station_key`, en écriture seule, dans la section Serveur) accompagne la connexion pour que le serveur la compte comme faite à l'atelier ; une adresse `https://` n'est jointe qu'avec le certificat du serveur épinglé par son empreinte (`server_tls_pin` ; `server_tls_pinning = off` accepte n'importe quel certificat, pour un banc d'essai seulement). Le jeton du serveur est gardé dans le trousseau du système (Gestionnaire d'identification de Windows, trousseau de macOS ou Secret Service), pas dans le fichier de réglages ; un jeton trouvé dans le fichier y est déplacé la première fois. Sans trousseau il reste dans le fichier, lisible par son seul propriétaire, avec un avertissement (`server_token_keychain = off` le laisse dans le fichier). La liaison directe avec une imprimante Bambu Lab a ses propres clés, toutes désactivées ou prudentes par défaut : `bambu_direct`, `bambu_host`, `bambu_serial`, `bambu_port`, `bambu_fingerprint`, `bambu_remember_certificate`, `bambu_timeout_s`, `bambu_refresh_s`, `bambu_allow_heat`, `bambu_allow_motion`, `bambu_allow_extrusion`, `bambu_allow_start`, `bambu_max_move_mm`, `bambu_max_extrude_mm`, `bambu_max_nozzle_c`, `bambu_max_bed_c`, `bambu_min_extrude_c`, `bambu_allow_upload`, `bambu_ftps_port`, `bambu_upload_timeout_s`, `bambu_max_upload_mb`, `bambu_camera_port`. Le code d'accès n'en fait jamais partie.  Le WebSocket sécurisé (`wss://`) vers une imprimante Moonraker ou OctoPrint a `wss_link`, `wss_family`, `wss_host`, `wss_port`, `wss_path`, `wss_fingerprint` et `wss_timeout_s` : désactivé par défaut, il ne se connecte qu'au certificat dont l'empreinte est écrite, et jamais sans elle. La commande `wss` et la section «Liaison sécurisée» de l'onglet Appareil l'utilisent : le certificat d'une première utilisation est affiché et n'est mémorisé que lorsque vous redonnez son empreinte (ou cochez l'avoir comparée), un autre n'est jamais écrit par-dessus, et la clé d'API vient de la variable `EH3D_WSS_API_KEY` ou est saisie pour cette exécution, jamais enregistrée. Les étalonnages guidés ont leurs propres clés, avec des valeurs prudentes pour une buse de 0,4 mm et du PLA : `calibration_nozzle_mm`, `calibration_layer_mm`, `calibration_filament_mm`, `calibration_nozzle_c`, `calibration_bed_c`, `calibration_speed_mm_s`, `calibration_fan_pct`, `calibration_max_flow_mm3_s`, `calibration_max_retract_mm`, `calibration_max_accel_mm_s2`, `calibration_tower_mm` ; `toolset_max_offset_mm` est le plus grand décalage d'une tête d'un changeur d'outils qui est accepté (40). `collision_settings` nomme le fichier de réglages de la vérification de l'ordre d'impression des pièces (les cotes de la tête et du portique ; vide : valeurs prudentes qui ne viennent pas d'un fabricant). Les imprimantes que vous lisez vous-même ont leurs clés : `myprinters_network` et `myprinters_orders`, `myprinters_tls` (désactivées toutes deux) et, pour chaque imprimante N de 1 à 32, `myprinter_N_name`, `myprinter_N_family` (`moonraker`, `octoprint`, `prusalink` ou `duet`), `myprinter_N_address`, `myprinter_N_fingerprint`, `myprinter_N_profile` (nécessaire pour envoyer des fichiers) et, pour PrusaLink, `myprinter_N_auth` (`digest` ou `key`) et `myprinter_N_user`.

Fermer la fenêtre (la croix ou Quitter) alors que la buse ou le plateau de l'imprimante de la liaison directe est allumé demande d'abord : arrêter et quitter (les deux chauffages sont éteints et la fenêtre se ferme quand l'imprimante le confirme, avec une attente de `leave_stop_wait` secondes, 10 par défaut, de 1 à 600) ou continuer à travailler ; sans cette confirmation, elle propose de réessayer, de continuer ou de quitter sans elle. Avec une impression en cours sur l'imprimante (préparation, impression ou pause), la fenêtre dit que l'impression continue sur l'imprimante quand elle se ferme : la fermer ou continuer à travailler ; rien n'est arrêté et aucun arrêt n'est proposé. Un travail du serveur EH3D continue sans question. Essayé seulement avec l'imprimante simulée.

## 🚀 Démarrage rapide

Il vous faut une chaîne d'outils Rust stable (1.88 ou plus récente). Clonez d'abord EH3D-COMMON à côté de ce dépôt : le client commun du serveur en vient.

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

Dans la fenêtre, les entrées des menus sans ligne `key_` prennent leurs touches des lignes `key.<entrée> = <raccourci>` ou `none` du fichier de réglages, par exemple `key.edit.orient = Ctrl+F5` ; une ligne qui prend une touche déjà utilisée, qui pourrait être tapée dans une zone de texte ou qui utilise Échap, Entrée ou Ctrl+A est refusée et la barre d'état dit pourquoi. Un projet 3MF ou un fichier G-code écrit par la fenêtre et modifié depuis par un autre programme n'est pas écrasé sans un second ordre. **Outils > M'informer des nouvelles versions** (désactivé tant que vous ne l'activez pas) demande à GitHub, au plus une fois par jour, la dernière publication et vérifie son enregistrement signé ; rien n'est téléchargé ni installé et rien sur vous ni sur vos fichiers n'est envoyé.

## 🧪 Tests

La suite compte 1861 tests (`cargo test --workspace` + `cargo test --features gui`, exécutés sous Windows et Linux dans la CI), avec une graine fixe là où il y a du hasard. Ils vérifient les cas normaux, les cas limites et les entrées abîmées : des fichiers coupés, du bruit et des en-têtes hostiles ne font jamais paniquer, et aucune température d'aucune imprimante du catalogue ne dépasse sa limite. La CI exécute aussi `cargo fmt --all --check`, `cargo clippy` avec les avertissements en erreurs et `python -I tools/ci_validate.py`.

## 🏗️ Compilation et publication

La version vit dans `Cargo.toml` et dans `eh3d.project.json` ; chaque version a son entrée dans [CHANGELOG.md](CHANGELOG.md). `build.bat` / `build.sh` compilent le programme, `test.bat` / `test.sh` lancent les tests et `run.bat` / `run.sh` l'exécutent avec un exemple. Les versions sont publiées sur GitHub avec des programmes prêts à l'emploi pour Windows (64 et 32 bits), Linux (64 bits) et macOS (Apple silicon et Intel) : chaque paquet, `phoenix-3dp-<version>-<système>.zip` ou `.tar.gz`, est fourni avec ses fichiers `.sha256` et `.sig`. Les paquets contiennent à côté du programme la bibliothèque PDF de la visionneuse de pièces jointes (PDFium) avec ses licences et ses mentions.

## 📂 Structure du dépôt

<p align="center">
  <img src="images/repository-structure.svg" alt="Structure du dépôt EH3D-PHOENIX-3DP" width="100%">
</p>

<details>
<summary>Version texte de l'arborescence</summary>

```text
EH3D-PHOENIX-3DP/
├── crates/
│   ├── p3dp-core/                               unités, maillage et vérifications, limites, JSON, réglages
│   ├── p3dp-formats/                            lecteurs de STL, OBJ, 3MF, projets, bgcode, commentaires de G-code et résine ; écrivains, ZIP, PNG
│   ├── p3dp-profiles/                           imprimantes à partir de faits publics, filaments, résines, le fichier de profil et ses modifications
│   ├── p3dp-gcode/                              écrivains de G-code pour quatre dialectes, le vérificateur
│   ├── p3dp-link/                               pilotes, état normalisé, TCP, simulateurs, Bambu LAN et ses ordres
│   ├── p3dp-tls/                                le TLS de la liaison directe avec l'imprimante
│   ├── p3dp-server-bridge/                      réglages de la liaison au serveur, client du greffon, règles et tableau de la file
│   ├── p3dp-slicer/                             le trancheur : couches, périmètres, remplissage, ponts, supports, jupe, bordure, radeau, G-code
│   └── p3dp-viewer/                             le modèle du visualiseur 3D : caméra, sélection, couches, déplacements
├── src/
│   ├── lib.rs                                   la bibliothèque du programme : ce qu'utilisent la ligne de commande et la fenêtre
│   ├── main.rs                                  la ligne de commande et le démarrage de la fenêtre
│   ├── cli.rs                                   les commandes : printers, info, check-profile, convert, filaments, resins, slice, project, version
│   ├── eh3dfile.rs                              la branche 3dp/ d'un projet de la suite
│   ├── eh3dcli.rs                               les commandes d'un projet de la suite
│   ├── gui/suite.rs                             la fenêtre du projet de la suite
│   ├── app_state.rs                             l'état de la fenêtre sans fenêtre : onglets, imprimante, modèle, rapports, appareil simulé
│   ├── bambu_view.rs                            panneaux Bambu Lab en lecture seule : état, températures, AMS, erreurs
│   ├── hms_plain.rs                             les codes de santé d'une Bambu Lab en mots simples
│   ├── bambu_files.rs                           l'envoi et la caméra de la liaison directe pour la fenêtre, chacun dans son fil
│   ├── wss_link.rs                              réglages du WebSocket sécurisé et première utilisation d'un certificat
│   ├── wss_cli.rs                               la commande wss
│   ├── wss_view.rs                              ce que la fenêtre fait de la liaison sécurisée
│   ├── wss_words.rs                             textes de la liaison sécurisée en huit langues
│   ├── my_printers.rs                           vos imprimantes : réglages, clés, vue unique et ordres confirmés
│   ├── mine_cli.rs                              la commande my-printers
│   ├── mine_words.rs                            les textes de vos imprimantes en huit langues
│   ├── gui/fleet.rs                             la vue unique de toutes les imprimantes dans la fenêtre
│   ├── ribbon.rs                                ce que contient le ruban de la fenêtre
│   ├── glyphs.rs                                les dessins des boutons
│   ├── config.rs                                le fichier de réglages : limites, liaison serveur, langue, imprimante par défaut, prix, rapport et file
│   ├── demo.rs                                  le modèle de démonstration pour les images : une coupe tournée à partir de quelques rayons
│   ├── device.rs                                les imprimantes du serveur, la file et ses règles, un démarrage confirmé, l'arrêt d'urgence
│   ├── i18n.rs                                  les textes du programme dans les huit langues
│   ├── keys.rs                                  les raccourcis clavier : le schéma de la famille, un schéma propre et les changements
│   ├── lists.rs                                 les listes d'imprimantes et de filaments avec leurs filtres
│   ├── limits_ui.rs                             modifier et conserver les limites de température d'une imprimante, avec les avertissements d'une modification
│   ├── look.rs                                  les couleurs, la marque et les dessins de la fenêtre et sa disposition selon la taille
│   ├── objects.rs                               les pièces sur le plateau : placer, tourner, échelle, orienter auto, disposer
│   ├── outside.rs                               les fichiers écrits par la fenêtre et modifiés par un autre programme
│   ├── panels.rs                                les panneaux, espaces de travail et menus de la fenêtre comme données
│   ├── preflight.rs                             quoi vérifier avant d'imprimer, d'après la base de matériaux
│   ├── preview.rs                               découper depuis la fenêtre, le curseur de couches, le plan à l'écran, le rapport
│   ├── project.rs                               le projet : un modèle et son imprimante dans le paquet 3MF propre
│   ├── report.rs                                les mots des rapports : découpe, résine, vignettes et modifications de profil, en huit langues
│   ├── server_ui.rs                             les réglages du serveur, l'état du lien et la connexion, sur le panneau de la suite
│   ├── shade.rs                                 l'aspect plein de la vue 3D : polygones ombrés, le plateau, les vues standard et la sélection
│   ├── shot.rs                                  le mode image de la fenêtre (--shot) et le fichier PNG qu'il écrit
│   ├── slice_job.rs                             la découpe en arrière-plan et l'estimation de la barre de progression
│   ├── studio.rs                                la table de travail de Préparer : pièces, caméra, découpe en arrière-plan, estimations
│   ├── userkeys.rs                              les touches que l'utilisateur donne aux autres entrées des menus
│   ├── view.rs                                  la caméra orbitale qui transforme un maillage en lignes pour l'aperçu
│   └── gui.rs                                   la fenêtre (egui, fonction gui) : barres, panneaux et vue 3D ; transmet ce que fait la personne
├── tests/
│   ├── end_to_end.rs                            tests d'un modèle à un programme à une imprimante simulée
│   ├── bambu_direct.rs                          la liaison directe avec une imprimante simulée en TLS
│   ├── bambu_upload.rs                          le téléversement, le lancement d'un projet et la caméra avec une imprimante simulée en TLS
│   ├── wss_link.rs                              la liaison sécurisée face à un serveur TLS sur cet ordinateur
│   ├── my_printers.rs                           vos imprimantes face à des serveurs de test sur cet ordinateur
│   ├── eh3dfile.rs                              tests du projet de la suite
│   ├── examples.rs                              tests que les fichiers de examples/ fonctionnent avec les commandes
│   ├── fuzz.rs                                  tests de fuzzing à graine fixe : fichiers coupés, abîmés et hostiles
│   ├── readme.rs                                tests que les README disent la vérité : le nombre de tests et les commandes
│   ├── safety.rs                                tests qu'aucune température d'aucune imprimante du catalogue ne dépasse sa limite
│   └── reqs.rs                                  tests du registre des exigences
├── examples/
│   ├── cube-20mm.stl                            un cube de 20 mm en STL texte
│   ├── cube-20mm.obj                            le même cube en OBJ
│   ├── phoenix-3dp.cfg                          le fichier de réglages avec chaque clé et sa valeur par défaut
│   ├── my-printer.cfg                           un profil d'imprimante écrit à la main (une machine Klipper)
│   ├── job-safe.gcode                           un programme qui respecte les limites de ce profil
│   ├── job-too-hot.gcode                        un programme qui les dépasse sur deux lignes
│   ├── start-prime-line.gcode                   un exemple de vos lignes de début
│   ├── end-park.gcode                           un exemple de vos lignes de fin
│   └── bambu-capture.json                       une capture de messages d'une Bambu Lab, écrite à la main
├── docs/
│   ├── REQUIREMENTS.md                          le registre des exigences : état, preuve et test de chacune
│   ├── SCOPE.md                                 à quoi il sert, ce qu'il ne fera pas et ce qu'il ne décide jamais
│   ├── STATUS.md                                ce qui existe, ce qui manque et ce qui reste ouvert
│   ├── THREAT_MODEL.md                          le modèle de menaces : ce qui est protégé, ce dont on se méfie
│   ├── ARCHITECTURE.md                          le programme crate par crate
│   ├── ROADMAP.md                               les neuf étapes de la base à un programme complet
│   ├── NOT_YET.md                               ce qui n'est pas encore fait et ce dont chaque partie a besoin
│   ├── SERVER.md                                comment le programme s'accorde avec le serveur EH3D
│   ├── architecture.json                        données de l'image d'Architecture
│   └── structure.json                           données de l'image de Structure
├── tools/                                       vérification de la CI et du README et outils d'images
├── images/                                      icône et logos, bannière, les deux schémas et les images des espaces de travail
├── .github/                                     workflows de CI et de publication, modèles de tickets et de pull requests
├── eh3d.project.json                            manifeste : version, rôle, maturité et commande de compilation
├── Cargo.toml                                   l'espace de travail et ses crates
├── rust-toolchain.toml                          la chaîne d'outils Rust épinglée
├── CHANGELOG.md                                 ce qui a changé dans chaque version
├── AGENTS.md                                    les règles pour qui modifie le dépôt
├── SECURITY.md SUPPORT.md                       comment signaler une vulnérabilité et où demander
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   comment contribuer, le code de conduite et la licence
```

</details>

## 🗺️ Feuille de route et limites connues

**Limites connues aujourd'hui**

* Le trancheur est petit : les supports sont simples (droits, ou branches en arbre avec `support_style = tree`, jamais imprimés ; les couches d'interface ne sont que des lignes plus serrées), les ponts ne sont pas affinés, plusieurs matériaux seulement par hauteur (pas de peinture des couleurs sur une surface), et aucune impression n'en est sortie sur une imprimante.
* Aucune imprimante n'a été connectée, pas même la Bambu Lab A1 ou la P1S ; chaque profil dit `verified = false`.
* Le lecteur 3MF prend le maillage, les composants et l'extension de production, la peinture de triangles entiers et les emplacements de filament ; les régions comme les modificateurs et les bloqueurs de supports sont écartées, et une peinture partielle d'un triangle n'est pas lue. Les projets d'autres programmes ne sont jamais modifiés.
* Les pilotes Moonraker et OctoPrint ont un transport HTTP simple, essayé seulement avec un port de cet ordinateur et les simulateurs ; TLS seulement pour une adresse `https://` au certificat épinglé (`myprinters_tls`, désactivé par défaut) ; la poussée par WebSocket de Moonraker, celle par SockJS d'OctoPrint et le flux d'événements du serveur n'ont rencontré que des serveurs en mémoire. La liaison Bambu, directe ou par le serveur, n'a rencontré que des simulateurs : aucune imprimante réelle n'a été lue ni commandée, son envoi de fichiers et sa caméra n'ont eux aussi rencontré que ce simulateur, et le cloud de Bambu n'en fait pas partie.
* La fenêtre (cinq espaces de travail dans le cadre ancrable de la suite) n'a pas été vue sur un écran par une personne ; les images du README sont des dessins faits à partir de son modèle.

**Ensuite**

* H1 : essayer sur un écran le dessin avec wgpu du visualiseur 3D (il est compilé, désactivé par défaut) et la réparation des maillages.
* H2 : un cube d'étalonnage imprimé sur une vraie machine (le remplissage en grille et en gyroïde, les coutures, la largeur variable, les ponts et les supports simples sont écrits et testés sur des formes à graine fixe).
* H3 : l'éditeur de profils avec héritage et la synchronisation des profils avec le serveur.
* H4 à H6 : la hauteur de couche adaptative, le reste des réglages de qualité, le remplissage avancé, la peinture des supports, l'essai imprimé des supports en arbre (tranchés avec `support_style = tree`, désactivé par défaut), et la peinture des couleurs.
* H7 : la poussée par WebSocket sur une imprimante réelle (écrite, essayée seulement avec des serveurs en mémoire), la première imprimante réelle sur la liaison directe Bambu, avec son envoi de fichiers et sa caméra (tous deux écrits et essayés seulement avec le simulateur). Les pilotes PrusaLink et Duet sont écrits et n'ont rencontré qu'une imprimante en mémoire écrite dans ce dépôt.
* H8 : des profils avec preuve de vraies machines (une Bambu Lab A1 et une P1S sont les premières prévues), les étalonnages guidés imprimés sur une vraie machine (la commande `calibrate` les écrit et aucun n'a été imprimé) et une simulation des collisions qui regarde les formes et pas seulement les boîtes des pièces (les plateaux et l'ordre d'impression d'une pièce après l'autre existent pour les boîtes). Tout le plan est dans `docs/ROADMAP.md`.

## 🌍 Langues

Le README et les textes existent en anglais, espagnol, français, italien, allemand, chinois, japonais et portugais européen.

## 🔗 Projets liés

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON): les crates partagés, dont le client commun du serveur
* [EH3D-SERVER](https://github.com/JuanenRac/EH3D-SERVER): le serveur de la suite, où doivent vivre les imprimantes, la file et les permissions
* [EH3D-STUDIO](https://github.com/JuanenRac/EH3D-STUDIO): le panneau de configuration de la suite
* [EH3D-PHOENIX-LASER](https://github.com/JuanenRac/EH3D-PHOENIX-LASER): gravure et découpe laser, le programme frère de la même famille
* [EH3D-PHOENIX-PNP](https://github.com/JuanenRac/EH3D-PHOENIX-PNP): pick and place, le programme frère de la même famille
* [EH3D-SUITE-LAUNCHER](https://github.com/JuanenRac/EH3D-SUITE-LAUNCHER): le hub qui trouve et lance les programmes de la suite

## 📚 Documentation

* [Journal des modifications](CHANGELOG.md)
* [Périmètre](docs/SCOPE.md): à quoi sert le programme, ce qu'il ne fera pas et ce qu'il ne décide jamais.
* [Exigences](docs/REQUIREMENTS.md): le registre des capacités, l'état de chacune et le test qui la montre.
* [État](docs/STATUS.md): ce qui existe, ce qui manque et ce qui reste ouvert.
* [Modèle de menaces](docs/THREAT_MODEL.md) : ce que le programme protège, ce dont il se méfie et ce qui reste ouvert.
* [Pas encore](docs/NOT_YET.md): de bonnes idées laissées de côté dans cette version.
* [Règles pour modifier le dépôt](AGENTS.md): les règles pour qui modifie le dépôt.
* [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): Architecture du programme, crate par crate
* [docs/ROADMAP.md](docs/ROADMAP.md): Feuille de route : les neuf étapes de la base à un programme complet
* [docs/SERVER.md](docs/SERVER.md): Comment le programme s'accorde avec le serveur EH3D
* [docs/architecture.json](docs/architecture.json): Données des deux images

## 🤝 Contribuer et communauté

* Avant une pull request, lancez `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` et `python -I tools/ci_validate.py` : tout doit passer. Voir [CONTRIBUTING.md](CONTRIBUTING.md) et le [code de conduite](CODE_OF_CONDUCT.md).
* Le README existe en huit langues : un changement de texte se fait dans les huit fichiers, et les deux images sont dessinées depuis `docs/architecture.json` et `docs/structure.json` par `tools/make_architecture.py` et `tools/make_structure.py`.
* Signalez une vulnérabilité en privé : [SECURITY.md](SECURITY.md). Questions, idées et rapports : electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTEUR

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LICENCE

Logiciel : GPL-3.0-or-later. Voir [LICENSE](LICENSE). Les conceptions matérielles de la suite utilisent la CERN OHL-S.
