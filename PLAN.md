# ZeroTorrent — plan de développement

Client BitTorrent léger pour la CardputerZero (CM0, 512 Mo, écran 320×170, clavier). Rust uniquement.
Rédigé le 24 décembre 2026 à partir du cahier des charges et du debrief du même jour.
Références de plateforme : `../AUDIT-PLATEFORME-2026-12-09.md`, `../NOTES-2026-12-19.md`, `../AUDIT-GH0ST-2026-12-03.md`.

## 1. Décisions prises (debrief du 24 décembre)

| # | Sujet | Décision |
|---|---|---|
| 1 | Interface | `ratatui` pour la mise en page et les widgets, **sans terminal** : un backend maison dessine la grille sur le `Canvas` de la famille, envoyé au framebuffer. Clavier par evdev (`zerostack-platform::input`). Pas de `crossterm`. |
| 2 | Cible | `aarch64-unknown-linux-musl`, statique (le DNS d'un binaire glibc statique est peu fiable sur l'appareil). |
| 3 | Arrière-plan | L'écran peut s'éteindre, le téléchargement continue : reprendre la méthode de `zerokiwix` (lien shell, `X-Gh0st-Background=true`). |
| 4 | Arrêt | SIGTERM : sortie en moins de 3 s, état de reprise enregistré. À mesurer. |
| 5 | Dossier | `$HOME/Downloads/torrents` par défaut, réglable. |
| 6 | Langage et build | Rust uniquement ; aarch64 seulement (pas d'armv7, pas de `cross`). |
| 7 | Structure | Celle de la famille : crates `-core` / `-ui` / `-app`, `packaging/build-deb.sh`, `app-builder.json`, `--demo --png`, journal, `deny.toml`, CI. |
| 8 | Ajout de torrents | v1 : **saisie d'un magnet + fichiers `.torrent`** (dossier surveillé `~/Downloads/torrents/watch`, décidé le 24 déc.). **LocalSend demandé** (24 déc.) pour recevoir des `.torrent` depuis un téléphone ou un PC : reprendre `zerocart/crates/zerocart-send` (LocalSend v2, réception incluse, rustls). Ce crate est en GPL-3.0 (licence de tout zerocart) mais écrit d'après le protocole ouvert et ZeroSend (MIT) : **le propriétaire a accepté le 24 déc. de le republier en MIT** pour ZeroTorrent (créditer ZeroSend dans `THIRD_PARTY.md`). Un `.torrent` reçu est déposé dans le dossier surveillé. API HTTP plus tard. |
| 9 | Mémoire | Pairs limités, tokio sobre, mesures sur l'appareil. |
| 10 | Store | Quatre langues (fr, en, ja, zh), permissions `network` et `background_service`, vérifier que le Store accepte un client BitTorrent. `share_code` **`ZTOR`** (décidé le 24 déc., à revérifier libre dans `CardputerZero/packages` avant publication). |
| 11 | Licence | MIT ; librqbit est Apache-2.0 (compatible). |

## 2. Environnement (état au 24 décembre)

- Fait : `rustc` 1.100.1 (paquet Arch), cibles `aarch64-unknown-linux-musl` et `-gnu`, `aarch64-linux-gnu-gcc` 16.2, `dpkg-deb`, `cargo-deny`, qemu-user (binfmt) ; un binaire Rust pur musl statique se lance sous qemu.
- Fait : dépendances téléchargées (`cargo fetch`), `zerotorrent-core` avec librqbit **compile** pour aarch64-musl.
- ~~Bloquant~~ (réglé le 24 déc. avec zig) : l'édition de liens d'un binaire échouait. librqbit (`rust-tls`) tire `aws-lc-sys`, du C compilé ici avec les en-têtes **glibc** de `aarch64-linux-gnu-gcc` (GCC 16, C23) : symboles `__isoc23_strtol`/`__isoc23_sscanf` absents de musl.
  Correctif retenu : compiler le C avec **zig** (en-têtes musl) via `cargo zigbuild`. Ajouté à `../install-dev-env.sh` (`zig`, `cargo-zigbuild`) ; **à relancer avec sudo**, puis refaire l'essai (binaire qui ouvre une session librqbit, résout un nom DNS, s'arrête).
- Absent : `~/AppBuilder/czdev` (publication Store), à réinstaller avant la première publication.
- Copie de `zerostack` terminée le 24 déc. : `ZeroTivi` fournit `deny.toml`, `rustfmt.toml`, `check-version.sh` et la CI à reprendre en M6.

## 3. Architecture

```
ZeroTorrent/
  Cargo.toml                 workspace, version, profil release (lto, codegen-units=1, strip)
  .cargo/config.toml         cible musl par défaut, statique
  crates/zerotorrent-core    sans écran : réglages, session librqbit, modèle de la liste, dossier surveillé
  crates/zerotorrent-ui      écrans ratatui, backend Canvas, police, i18n, scènes de démo
  crates/zerotorrent-app     binaire : framebuffer, clavier, Gh0st, boucle, journal
  crates/zerostack-platform  copie sans modification depuis ZeroAIComposer (canvas, fb, gh0st, input, screenshot)
  packaging/build-deb.sh, icon.png
  app-builder.json, CHANGELOG.md, CLAUDE.md, README.md, THIRD_PARTY.md, LICENSE, deny.toml, rustfmt.toml
```

Flux :

```
clavier (evdev) ─► App (état, écran courant) ─► commandes ─► core::Engine (tokio, librqbit)
                         ▲                                         │
                         └──── instantané de la liste (canal) ◄────┘   toutes les ~500 ms
App ─► ui::draw(ratatui Buffer) ─► backend Canvas ─► fb (seulement les lignes changées)
```

- **Deux mondes séparés** : la boucle de l'app reste celle de la famille (`poll` avec échéance, `Shell::frame`, rien dessiné quand l'app est derrière). Le moteur vit dans un runtime tokio à part (`worker_threads = 1` ou 2) et ne parle à l'app que par canaux : commandes vers le moteur, instantanés vers l'app. Un tube de réveil réveille le `poll` quand un instantané arrive.
- **Backend ratatui** : chaque cellule = un glyphe d'une police pixel ; grille visée environ 53×17 (police 6×10) ou 40×14 (8×12). Choix de la police à trancher (voir §6). Couleurs ratatui mappées sur la palette de la famille.
- **Modèle testable** : `core` expose un trait `Engine` (vrai librqbit / faux moteur de démo), comme `zerotier` (`Demo`). Les écrans et les captures `--demo` utilisent le faux.

## 4. Écrans et touches (v1)

| Écran | Contenu | Touches |
|---|---|---|
| Liste | une ligne par torrent : nom tronqué, barre compacte, %, ↓ vitesse, statut (▶ ⏸ ✓ !) ; pied de page : ↓/↑ total, espace disque libre | ↑/↓ choisir, `a` ajouter, `p` pause/reprise, `d` supprimer, `Entrée` détail, `s` réglages, `h` aide, `q` quitter |
| Saisie | boîte modale, champ magnet sur plusieurs lignes, coller impossible (pas de presse-papiers) | texte, `Entrée` valider, `Esc` annuler |
| Suppression | « Retirer de la liste » / « Retirer et effacer les fichiers » | `1`/`2`, `Esc` |
| Détail | taille, reçu/envoyé, pairs, ETA, dossier | `Esc` |
| Réglages | dossier, limites ↓/↑, pairs par torrent, port, UPnP, langue | ↑/↓, `Entrée`/←→ changer, `Esc` |
| Aide | démo demoscene (Cardputer 3D, effets, musique) qui montre les touches et les usages ; l'aide texte actuelle reste en page de fin | `Esc` |

Les flèches de la CardputerZero sont sur Fn + `;` `.` `,` `/` : vérifier ce que renvoie `input.rs`. Esc long est réservé à l'OS.

## 5. Moteur et mémoire

- Session librqbit : dossier de sortie, persistance (fastresume) dans `~/.local/share/zerotorrent/`, DHT conservée, UPnP à évaluer (désactivé par défaut ?), limites de vitesse réglables, nombre de pairs par torrent modéré (ex. 30), nombre de torrents actifs limité (ex. 3, le reste en file).
- tokio : runtime multi-thread à 1–2 fils, ou `current_thread` si librqbit le supporte bien. À mesurer.
- Les noms exacts des options (`SessionOptions`, `PeerConnectionOptions`, limites) sont **à relire dans librqbit 9.1** avant de coder.
- Budget visé : moins de 100 Mo de RSS avec 3 torrents actifs. À mesurer sur l'appareil (environ 350 Mo disponibles).
- Disque : vérifier l'espace libre avant d'ajouter ; message clair si plein.

## 6. Points à trancher

1. ~~Voies d'ajout~~ **réglé** : magnet + `.torrent`.
2. ~~Police~~ **réglé : Noto** via `ab_glyph` + `memmap2` (jamais lue en entier, cf. NOTES §5), quatre langues. Mettre en cache les glyphes rendus.
3. ~~Écran éteint~~ **réglé** (lu dans `zerokiwix`, 24 déc.) : `X-Gh0st-Background=true` dans le `.desktop` ; sur `pause`, l'app cesse de dessiner, ferme le clavier, répond `paused` et laisse tourner le moteur ; sur `resume`, tout est redessiné. `awake 1` seulement pour l'aide animée, **jamais** pendant un téléchargement (l'écran doit pouvoir s'éteindre). Store : `background_service: true` (aucun service installé, mais le travail continue hors de l'app).
4. ~~Envoi~~ **réglé : seed après 100 %** par défaut. Garder une limite d'envoi réglable et la pause par torrent.
5. Réseau : n'utiliser que le Wi-Fi/Ethernet existants ; port d'écoute fixe ou aléatoire ; UPnP.
6. `share_code` `ZTOR` retenu ; reste l'acceptation d'un client BitTorrent par le Store.

## 7. Étapes

| Étape | Contenu | Preuve attendue |
|---|---|---|
| M0 | Environnement : zig + cargo-zigbuild, essai de liaison et de session librqbit sous qemu | binaire statique qui ouvre une session et résout un nom |
| M1 | Socle : copie de `zerostack-platform`, police, i18n, backend ratatui → Canvas, `--demo <scène> --png`, journal `~/.local/share/zerotorrent/zerotorrent.log` | captures PNG déterministes, tests |
| M2 | Moteur : trait `Engine`, librqbit réel et faux, réglages TOML (`~/.config/zerotorrent/zerotorrent.toml`), instantanés | tests du core ; essai PC avec un torrent libre (ex. image Debian) |
| M3 | Écrans v1 (§4) + **écran Réglages** (demandé le 24 déc.) : dossier de téléchargement, limites ↓/↑, pairs par torrent, port, UPnP, langue ; enregistrés dans le TOML, appliqués au moteur (limites à chaud si librqbit le permet, sinon au prochain démarrage, dit à l'écran) | captures des 4 langues |
| M3b | **Aide en démo façon demoscene** (demandé le 24 déc.), comme le reste de la famille : CardputerZero en 3D, effets et musique de `zerostack-cardputer3d` (timeline en mesures, starfield, copper bars, tunnel, scrollers, chiptune), qui racontent les touches, le dossier surveillé, LocalSend, l'écran qui s'éteint pendant que ça télécharge. Dessinée directement sur le canvas (hors grille ratatui). `awake 1` **seulement pendant l'aide** (comme zerokiwix), à 20 images/s, fermée par une touche ; son coupable. Modèle à lire : `ZeroAIComposer/crates/zeroaicomposer-ui/src/demo.rs` | captures `--png --scene help --at <s>`, mesure du temps de dessin |
| M4 | Gh0st : SIGTERM < 3 s, lien shell, `X-Gh0st-Background`, `poll` | mesure du temps de sortie ; essai sur l'appareil écran éteint |
| M5 | Dossier surveillé (feature `watch` de librqbit ou scrutation simple) ; réception LocalSend des `.torrent` (zerocart-send, republié en MIT) | tests ; envoi depuis l'appli LocalSend d'un téléphone |
| M6 | Paquet : `build-deb.sh` (avec `cargo zigbuild`), `app-builder.json`, `deny.toml`, `check-version.sh`, CI | `.deb` installable ; `cargo deny check` |
| M7 | Essais sur l'appareil par le propriétaire : mémoire, débit, écran éteint, fermeture, DNS | notes de ce qui a été vu et de ce qui n'a pas été essayé |
| M8 | Plus tard : API HTTP pour ajouter depuis un téléphone | — |

Rien n'est publié (tag, push, Store) sans décision explicite du propriétaire.

## 8. Avancement

**M1 fait le 24 décembre (sur PC, rien sur l'appareil).**

- `crates/zerostack-platform` copié sans modification depuis `ZeroAIComposer` (identique, vérifié par `diff`).
- `zerotorrent-ui` : police Noto (`font.rs` copié de ZeroAIComposer), quatre langues (`i18n.rs`, tailles `1,8 Mo` / `1.8 MB`, temps restant), palette sarcelle (`style.rs`), **grille ratatui peinte sur le canvas** (`grid.rs` : 53×14 cellules de 6×12 px, fonds, traits et blocs dessinés en géométrie, texte Noto par « runs » proportionnels), écrans liste / vide / ajout de magnet / suppression / aide (`screens.rs`).
- `zerotorrent-core` : modèle de la liste (`model.rs`), liste de démo (`demo.rs`), dossiers (`paths.rs` : `~/.local/share/zerotorrent`, `~/.config/zerotorrent`, `~/Downloads/torrents`, `…/watch`).
- `zerotorrent-app` : ligne de commande (`--png --scene --lang`), journal `~/.local/share/zerotorrent/zerotorrent.log`, boucle Gh0st de la famille (`Shell`, `poll`, rien dessiné derrière, jamais `awake`), touches `↑↓ a p d h q`, `F2` langue, `Impr` capture. Les commandes (ajout, pause, suppression) sont journalisées en attendant le moteur.
- Contrôles : `cargo fmt`, `cargo clippy --all-targets -D warnings`, `cargo doc -D warnings`, **52 tests** verts. Captures déterministes (même PNG à chaque fois) dans `screenshot/`.
- Choix faits en route : fenêtres pleine largeur (un texte proportionnel coupé par une fenêtre étroite laissait des morceaux) ; `q` quitter est dans l'aide, pas dans le pied de page (manque de place) ; modificateur ratatui `RAPID_BLINK` réutilisé pour aligner un texte à droite (`grid::RIGHT`).
- Limites connues : espacement de 1 px parfois irrégulier dans Noto à 10 px (code de police de la famille, non modifié) ; les flèches ↑↓ sont pleine largeur dans Noto CJK.
- **Pas encore fait** : binaire pour l'appareil (attend `zig` + `cargo-zigbuild`), essai sur l'appareil, clavier réel (Fn + flèches).

**M0 fait le 24 décembre** : `cargo zigbuild --release --target aarch64-unknown-linux-musl -p zerotorrent-app` produit un binaire statique de 8,6 Mo. Sous qemu : `--version`, capture `--png` identique au pixel à celle du PC, et un binaire d'essai résout un nom DNS puis ouvre et ferme une session librqbit (DHT active).

**M2 en cours (24 décembre, sur PC)** :
- `core/settings.rs` : `~/.config/zerotorrent/zerotorrent.toml` (dossier, limites ↓/↑ en ko/s, 30 pairs par torrent, port, UPnP désactivé, langue), écriture atomique ; fichier cassé = valeurs par défaut + ligne dans le journal.
- `core/engine.rs` : session librqbit sur son propre fil (tokio 2 fils, 4 fils bloquants, une vérification de torrent à la fois), fastresume et liste dans `~/.local/share/zerotorrent/session`, DHT dans `dht.json`, dossier surveillé `~/Downloads/torrents/watch` (scruté par ZeroTorrent, donc M5 en partie fait), magnet ajouté sur une tâche à part avec une ligne « métadonnées » en attendant, instantané chaque seconde, espace libre par `statvfs`.
- App : commandes vers le moteur, événements en bandeau (ajouté, déjà présent, erreur), langue F2 enregistrée, arrêt du moteur borné à 2,5 s.
- Test : une vraie session démarre, donne une liste et s'arrête à temps (PC).
- **Essai réseau sur PC (24 déc., 90 s)** avec `examples/fetch.rs` et le `.torrent` officiel Debian 13.8.0 arm64 netinst (737 Mo) déposé dans le dossier surveillé : ajouté seul par la surveillance, 73 % en 90 s, 5 à 6 Mo/s en moyenne (pointes 10,8 Mo/s), pairs montés jusqu'à la limite de 30 et pas au-delà, **RSS du processus 14 à 16 Mo** (x86_64, à remesurer sur le CM0), suppression avec effacement des fichiers faite, **arrêt du moteur en 1,0 s** (limite 2,5 s). Envoi resté à 0 : normal en début de téléchargement derrière un NAT sans port ouvert, à revoir quand il sera complet (seed).
- **Défaut trouvé puis corrigé** : la surveillance de librqbit laissait le `.torrent` dans `watch/` (il serait revenu au démarrage suivant après une suppression). ZeroTorrent regarde maintenant le dossier lui-même toutes les 3 s, ajoute, puis renomme en `.torrent.added` (ou `.torrent.failed` pour un fichier illisible de plus d'une minute) ; la feature `watch` de librqbit est retirée. Revérifié sur le réseau (16 s : ajouté, renommé, 7 Mo/s, arrêt en 1,0 s).
- **Reste** : écran détail ; réglages à l'écran (M3) ; mesure de la mémoire sur l'appareil.
- Avertissement connu : `libc::time_t` déprécié sous musl dans `zerostack-platform/screenshot.rs` (fichier commun copié tel quel).

**M3 en grande partie fait (24 décembre, soir)** :
- Écran **Réglages** (`s`) : langue, limites ↓/↑ (choix 0, 50, 100, 250, 500 ko/s, 1, 2, 5, 10 Mo/s), pairs par torrent (10 à 120), port (saisi), UPnP, dossier (saisi, `~/` accepté). ←→ change, `Entrée` saisit les champs texte. Limites appliquées **à chaud** (`session.ratelimits`) ; les champs marqués `*` au prochain démarrage (bandeau). Enregistré dans le TOML par la boucle (`app.settings_changed`). Logique testée dans `core/settings.rs` (`Field`, `step`, `set_text`).
- Écran **Détail** (`Entrée` sur la liste) : état, pairs, taille et reçu, envoyé et ratio, vitesses, reste, erreur, dossier ; `p`, `d`, ↑↓ y marchent.
- Pied de page de la liste : `a ajout`, `p pause`, `d suppr.`, `s réglages`, `h aide` (53 cellules pile en français, pas de marge à gauche).
- Captures : `--scene detail` et `--scene settings` ajoutées. 66 tests verts et clippy propre après le raccourcissement du pied de page. Pied vérifié à l'œil sur les captures dans les 4 langues : il tient.

**M3b fait (24 décembre, nuit ; sur PC, rien sur l'appareil)** :
- `ui/demo.rs` : l'aide est une démo dessinée sur le canvas (hors grille), calée sur le morceau `chiptune::Track::Demo` de `zerostack-cardputer3d` (32 mesures à 150 bpm, 51,2 s) avec 5 scènes de 4/8/8/8/4 mesures : **titre** (CardputerZero 3D qui tombe en place, morceaux de torrent qui volent dans son écran), **touches** (une de plus à chaque temps, 2 colonnes), **essaim** (pairs autour de vous, morceaux qui voyagent au rythme, carte des pièces qui se remplit dans le désordre, dossier surveillé), **écran éteint** (l'écran du modèle 3D s'éteint, la LED clignote, « zZ », la barre monte jusqu'à « partage »), **crédits** (tesseract : librqbit Apache-2.0, Noto OFL, zerostack-cardputer3d MIT). Copper bars, scroller ondulé, fondu à chaque scène, pied « Esc retour ←→ scène m son ».
- Touches dans l'aide : `←→` scène précédente/suivante (`Timeline::jump`), `m` coupe/remet le son (pour la session), `Esc`/`Entrée`/`h`/`q` ferment (q ne quitte pas l'app depuis l'aide). F2 change la langue.
- Boucle : `awake` **seulement** tant que l'aide est ouverte et l'app devant ; 20 images/s (`HELP_FRAME` 50 ms) ; musique par `Music::start(Track::Demo, t)` relancée à chaque « cue » (ouverture, saut, son remis), coupée en arrière-plan ou à la fermeture ; sans `pw-cat`/`aplay` l'aide reste muette sans réessayer.
- `--png --scene help --at <s>` (2 s par défaut). Captures `screenshot/help-{title,keys,swarm,dark,credits}-fr.png`, `help-keys-ja.png`, vérifiées à l'œil dans les 4 langues ; déterministes ; le binaire aarch64 donne le même PNG sous qemu.
- Mesure du dessin (`cargo run --release -p zerotorrent-ui --example help_bench [lang]`) : **0,4 à 1,7 ms par image sur PC** (x86_64). À remesurer sur le CM0 (budget 50 ms).
- Mémoire : le morceau est calculé à la première ouverture de l'aide et gardé (≈ 2,3 Mo en PCM 22 050 Hz mono), plus une copie le temps de la lecture. À surveiller sur l'appareil ; à libérer si besoin.
- LocalSend **pas encore** raconté dans l'aide : à ajouter quand M5 (réception) sera fait, pour ne pas promettre ce qui n'existe pas.
- Contrôles : fmt, clippy `-D warnings`, doc, **69 tests** verts ; binaire appareil 8,6 Mo statique.

**M6 en partie fait (24 décembre, 23 h)** : `packaging/build-deb.sh` (`cargo zigbuild`, refuse un binaire dynamique), `.desktop` avec `X-Gh0st-Permissions=network` et `X-Gh0st-Background=true`, `Depends: fonts-noto-cjk`, `Recommends: pipewire-bin | alsa-utils` ; icône de la famille (`tools/make_icon.py` → `assets/logo/zerotorrent.svg`, `packaging/icon.png` 260 px, `assets/images/zerotorrent.png` 100 px) ; `app-builder.json` (ZTOR, network + background_service) ; `README.md`, `THIRD_PARTY.md`. Paquet `dist/ZeroTorrent_0.1.0_rev1_arm64.deb` : 3,0 Mo, 8,5 Mo installés. **Reste pour M6** : `deny.toml`, `check-version.sh`, CI.

**M5 fait (24 décembre, nuit)** : `crates/zerotorrent-send` = copie de `zerocart-send` (republiée MIT par son auteur pour ZeroTorrent), passée de ring à **aws-lc-rs** (la crypto que librqbit apporte déjà : une seule pile TLS, et rustls n'a jamais deux fournisseurs à choisir) ; ses 51 tests passent. `app/share.rs` : serveur LocalSend (port 53317, découverte multicast, nom « ZeroTorrent », certificat gardé dans `~/.local/share/zerotorrent/localsend`) qui écrit dans le **dossier surveillé** : pas de seconde voie d'ajout. Seuls les `.torrent` ≤ 8 Mo sont proposés ; le reste est refusé sans question (bandeau). Fenêtre « Réception LocalSend » : `1`/Entrée accepte, Échap refuse, refus au bout de 60 s sans réponse (écran éteint). Une seule à la fois. Réglage « Recevoir par LocalSend » (oui par défaut, au prochain démarrage). La surveillance accepte maintenant `.TORRENT`. **Pas encore essayé avec un vrai téléphone.**

**M8 fait (24 décembre, nuit)** : `app/web.rs` + `web.html` (page autonome en 4 langues) : liste toutes les 2 s, ajout d'un magnet, envoi de `.torrent` (écrit dans le dossier surveillé par un fichier caché renommé), pause, suppression avec ou sans fichiers. Port 8090, **désactivée par défaut** (réglage « Page web (téléphone) », au prochain démarrage). Code à 6 chiffres tiré à chaque démarrage, affiché sous la ligne du réglage avec l'adresse (jamais dans le journal) ; en-tête `X-Code` ; 10 codes faux = API fermée 60 s. HTTP simple : le code écarte les téléphones des voisins, pas quelqu'un qui lit le Wi-Fi. Le serveur parle au moteur par `Engine::remote()` : ça marche écran éteint. **Pas encore essayé depuis un téléphone.**

**Clavier (demande du propriétaire, 24 déc.)** : les flèches du CardputerZero sont Fn + `f` (↑), `z` (←), `x` (↓), `c` (→). Ces lettres seules déplacent aussi partout où rien n'est tapé (liste, réglages hors saisie, détail, aide) ; elles restent des lettres dans la fenêtre magnet et un champ en saisie.

**M7, premier essai sur l'appareil (24 déc., 23 h 30 ; Debian 13, aarch64, 414 Mo de RAM)** : paquet installé par le propriétaire ; lancé depuis le lanceur ; LocalSend démarré ; `.torrent` Debian 13.8.0 arm64 netinst déposé par SSH dans le dossier surveillé → ajouté seul (renommé `.added`). **~2,8 Mo/s**, **RSS 15,7 à 16,0 Mo**, 10 fils, 16 % de CPU, 234 Mo encore libres. **Écran éteint** (« paused by the shell ») : processus en état `S` (pas `T`, donc pas gelé), le fichier continue de grossir (+24 Mo en 10 s). Reste à voir : clavier réel, aide (fluidité, son), fermeture < 3 s, reprise après relance, LocalSend et page web depuis un téléphone.

**Essais LocalSend sur l'appareil (24 déc., 23 h 50)**, depuis le PC avec `cargo run --release -p zerotorrent-send --example send -- <ip> <fichier | magnet>` : un `.torrent` → question arrivée écran éteint, acceptée, écrit dans le dossier surveillé, pris 2 s après (« déjà dans la liste », renommé `.added`). **Magnet envoyé comme texte** (idée du propriétaire) → question avec le nom du `dn=`, acceptée, ajouté. **Page web : essayée par le propriétaire depuis son téléphone, fonctionnelle** (24 déc.). **LocalSend depuis l'appli d'un vrai téléphone : essayé par le propriétaire, fonctionnel.** La question LocalSend est maintenant une scène de démo au milieu de l'écran (rev3).

Tests : 130 verts (dont 51 de zerotorrent-send), clippy propre. Paquet de l'essai : `--revision rev2`.

**Soumission au Store (25 déc., soir)** : `czdev publish` du paquet rev3 → PR https://github.com/CardputerZero/packages/pull/1968, validation CI verte. Le contrôle du Store a demandé un résumé ≤ 80 caractères et des catégories de sa liste (Media, System Tools) : `app-builder.json` corrigé. Vidéo de l'appareil (23 s, sans métadonnées ni GPS) : `dist/video/zerotorrent-demo.mp4`, postée le 25 déc. en commentaire de la PR (lien vers la release `v0.1.0-rev3`, où elle est jointe). Pour publier à nouveau : `czdev publish` a besoin de `GIT_AUTHOR_NAME/EMAIL` et `GIT_COMMITTER_NAME/EMAIL` (pas d'identité git globale sur ce PC). **Prochaine étape** : attendre la relecture du mainteneur ; ensuite 0.1.1 (LocalSend raconté dans la démo d'aide).

## 9. Risques

- `aws-lc-sys` (C) en cross musl : bloquant tant que zig n'est pas en place ; sinon chercher une voie sans aws-lc (aucune trouvée dans librqbit 9.1 : `sha1w` exige `crypto-hash`/OpenSSL ou `aws-lc-rs`).
- Mémoire et CPU du CM0 sous plusieurs torrents (hachage SHA-1 des pièces, DHT).
- Usure et vitesse de la microSD : écritures de pièces, préallocation.
- Gel par SIGSTOP si l'arrière-plan n'est pas bien déclaré.
- Taille du binaire (librqbit, reqwest, axum non inclus) : à surveiller.
