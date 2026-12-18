# Compta ASL

Application de bureau pour tenir les comptes d'une **association syndicale libre** (ASL) : route, assurance, déneigement, égouts… Elle remplace un tableur partagé par des règles écrites, testées et identiques d'un exercice à l'autre.

Pensée pour des trésoriers bénévoles : une seule application à installer (Windows, macOS, Linux), les comptes sont de simples fichiers dans un dossier, sans serveur ni compte en ligne.

## Fonctionnalités

- **Budget** voté en assemblée générale, et **appels de charges** répartis selon une clé (millièmes calculés à partir des tronçons de route et des logements desservis).
- **Opérations bancaires** importées depuis un fichier CSV ou saisies à la main, avec **suggestions d'affectation** (propriétaire, poste de dépense, règlement de dette).
- **Dettes fournisseurs** (factures attendues, estimation du déneigement de l'hiver) reportées jusqu'à leur règlement ; un paiement peut régler plusieurs dettes.
- **Contrôle** permanent : banque − soldes des propriétaires − dettes doit rester constant.
- **Clôture** d'exercice, réouverture, préparation de l'exercice suivant ; chaque exercice garde ses propres règles.
- **Documents PDF** : appels de charges et arrêtés des comptes par propriétaire, situation des propriétaires à envoyer avant l'AG.
- **Export XLSX** de l'exercice.
- **Graphiques** : évolution sur plusieurs exercices, répartition des dépenses.
- **Annuler** les dernières actions (Ctrl+Z).
- **Aide** intégrée ([`app/ui/public/aide.md`](app/ui/public/aide.md)).

Les montants sont répartis au centime près : la somme des parts est toujours exactement égale au total.

## Installation

Télécharger l'installateur de la dernière version dans les [Releases](../../releases) :

| Système | Fichier |
|---|---|
| Windows | `.msi` ou `-setup.exe` |
| macOS (Intel et Apple Silicon) | `.dmg` |
| Linux | `.AppImage`, `.deb` ou `.rpm` |

Les installateurs ne sont pas signés :

- **macOS** : au premier lancement, clic droit sur l'application puis « Ouvrir ».
- **Windows** : si SmartScreen s'affiche, « Informations complémentaires » puis « Exécuter quand même ».

## Le dossier de l'association

L'application ouvre un dossier qui contient un sous-dossier par exercice :

```
ASL/
├── 2025/
│   ├── association.toml   règles : propriétaires, clé de répartition, postes, textes des courriers
│   ├── exercice.json      comptes : budget, date de l'AG, soldes d'ouverture, opérations, dettes
│   ├── appels/            appels de charges (PDF)
│   └── arretes/           arrêtés des comptes (PDF)
├── 2026/
│   └── …
└── .historique/           étapes pour « Annuler »
```

Ce sont des fichiers texte : on peut les sauvegarder, les copier pour transmettre la trésorerie, ou suivre leurs modifications avec un outil de versionnement.

## Développement

### Prérequis

- [Rust](https://rustup.rs) (stable).
- Les dépendances système de [Tauri 2](https://tauri.app/start/prerequisites/). Sous Debian/Ubuntu :

  ```sh
  sudo apt install libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf
  ```

- [Node.js](https://nodejs.org) 22 ou plus, et `cargo install tauri-cli`.

L'interface est écrite en Vue 3 et [Quasar](https://quasar.dev) (TypeScript), dans `app/ui/`. Une fois : `npm install` dans `app/ui/`.

### Organisation

| Dossier | Contenu |
|---|---|
| `core/` | bibliothèque `compta-asl-core` : modèle, règles de calcul (`compta.rs`), import CSV, suggestions, PDF (Typst), export XLSX, annulation |
| `core/templates/` | mise en page des PDF (Typst) |
| `core/fonts/` | police Carlito, embarquée dans les PDF (licence OFL) |
| `app/` | application Tauri : commandes (`src/main.rs`) |
| `app/ui/` | interface Vue 3 + Quasar : pages (`src/pages/`), mise en page (`src/layouts/`), aide (`public/aide.md`) |
| `.github/workflows/` | intégration continue et construction des installateurs |

Toutes les règles de calcul sont dans `core/src/compta.rs` ; l'interface ne fait qu'afficher les chiffres qu'elle reçoit.

### Commandes

```sh
cd app && cargo tauri dev                # lancer l'application (l'interface se recharge à chaque modification)
cargo test --workspace                   # tests
cargo clippy --workspace --all-targets   # vérifications
cd app/ui && npm run check               # vérification des types de l'interface
```

Les tests qui portent sur de vrais comptes lisent `data/asl/` s'il existe. Ce dossier n'est pas versionné (données personnelles) : sans lui, ces tests sont ignorés.

Pour construire un installateur localement : `cargo tauri build` dans `app/`.

### Publier une version

```sh
make patch    # 0.1.0 → 0.1.1   (ou make minor, make major)
git push origin main v0.1.1
```

`make` met à jour la version, crée le commit et le tag. Le tag lance la construction des installateurs pour Windows, macOS et Linux ; ils sont joints à une release en brouillon, à vérifier puis publier sur GitHub.

## Licence

Le code est publié sous licence [MIT](LICENSE). La police Carlito embarquée dans les PDF est sous licence [SIL Open Font License 1.1](core/fonts/OFL.txt).
