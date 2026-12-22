# Contribuer

Merci de votre intérêt pour Rustload ! Signalements, idées et pull requests sont les bienvenus, en français
comme en anglais. Le code, les commentaires et les messages de commit sont en anglais.

## Préparer son poste

Il faut Rust (stable, 1.94 ou plus récent), Node.js 22.12+ avec pnpm, et si vous voulez tester l’extraction
RAR/7z, 7-Zip dans le `PATH`.

```sh
# Serveur, sur http://127.0.0.1:8800 (données dans ./config et ./downloads)
cargo run

# Interface rechargée à chaque modification, sur http://127.0.0.1:5173, qui transmet /api au serveur
cd web
pnpm install
pnpm dev
```

`pnpm dev:mock` lance l’interface avec un faux serveur dans le navigateur (mot de passe `password`), pratique
pour travailler l’interface sans rien télécharger. En version de développement, le serveur lit `web/dist` sur le
disque : lancez `pnpm build` pour voir vos changements d’interface sur le port 8800.

## Vérifications

À lancer avant d’ouvrir une pull request ; la CI lance les mêmes commandes :

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

cd web
pnpm lint      # Prettier + svelte-check
pnpm build
```

Le [site](https://rustload.github.io/rustload/) est dans `site/` : la page d’accueil, et la documentation
construite à partir des fichiers Markdown de `docs/`, dont la version française est dans `docs/fr/` (et dans
`CONTRIBUTING.fr.md`). Changez les deux : `docs/fr/configuration.md` a les mêmes sections, dans le même ordre. Une
nouvelle section doit être placée sur une page dans `site/pages.mjs`. `cd site && pnpm install && pnpm build` écrit
le site dans `site/dist` et échoue sur un lien cassé.

`cargo test` comprend des tests complets du moteur de transfert avec un serveur HTTP local (connexions multiples,
serveurs sans plages, limites de connexions, reprise).

Quand `Cargo.lock` change (et avant chaque version), régénérez les textes de licence des dépendances avec
[cargo-about](https://github.com/EmbarkStudios/cargo-about) (`cargo install cargo-about --locked --features cli`) :

```sh
cargo about generate --fail --locked about.hbs -o THIRD-PARTY-LICENSES.md
```

Une nouvelle dépendance doit avoir l’une des licences acceptées dans `about.toml` ; les paquets inclus dans
l’interface et la police sont écrits dans `about.hbs`. La CI ne vérifie pas ce fichier, pour ne pas bloquer les
mises à jour de Dependabot.

## Principes

- Gardez le programme petit et sans allocation là où passent les données ; préférez la bibliothèque standard et les
  dépendances déjà là.
- Une erreur montrée à l’utilisateur doit l’aider à agir (« not enough disk space: 4.2 GiB needed, 1.1 GiB free »),
  un journal ne doit jamais contenir de secret (clés d’API, jetons, mots de passe).
- Un nouveau paramètre demande une valeur par défaut, une validation dans `Settings::validate`, une entrée dans
  `docs/API.md` et `docs/configuration.md` et dans leur version française, et ses textes dans
  `web/src/lib/i18n/en.ts` et `fr.ts`.
- Interface : réutilisez les éléments de `web/src/lib/components/ui/` et suivez `web/DESIGN.md`.
- Un commentaire explique *pourquoi*, pas *quoi*.

## Extension de navigateur

`extension/` est une extension Manifest V3 sans étape de construction : chargez le dossier tel quel dans Chrome
(*chrome://extensions*, mode développeur) ou comme module temporaire dans Firefox (*about:debugging*). Elle parle à
l’API avec la clé d’API et suit les mêmes règles visuelles que l’interface. La CI lance
`npx web-ext lint --self-hosted --source-dir extension` (l’extension est distribuée par le projet). Voir
[son guide](extension/README.fr.md).

## App de bureau

`desktop/` est une app [Tauri](https://tauri.app) dans son propre espace de travail Cargo : lancez ses vérifications
sur place (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`). Elle contient l’interface
de `web/dist` : construisez-la d’abord. Sous Linux, il lui faut les en-têtes de WebKitGTK
(`libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev`).

```sh
cd web && pnpm build && cd ../desktop
cargo run                                         # l’app, avec une console pour son journal
npx @tauri-apps/cli@2.13.1 build --bundles nsis --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

La publication signe les fichiers de mise à jour avec la clé dédiée (secret `TAURI_SIGNING_PRIVATE_KEY`) ; un
installeur local s’en passe, comme ci-dessus. Pour essayer une mise à jour, indiquez un `latest.json` local à une
version de développement avec `RUSTLOAD_UPDATE_URL=http://127.0.0.1:…/latest.json` (écrit par
`.github/scripts/release_files.py` à partir de fichiers signés).

Ses données sont dans le dossier des applications du système (`%LOCALAPPDATA%\io.github.rustload`,
`~/Library/Application Support/io.github.rustload`, `~/.local/share/io.github.rustload`) : supprimez-y
`desktop.json` pour revoir la page du premier démarrage. Les licences de ses dépendances vont dans
`desktop/THIRD-PARTY-LICENSES.md`, avec la même commande lancée dans `desktop/` :
`cargo about generate --fail --locked -c ../about.toml ../about.hbs -o THIRD-PARTY-LICENSES.md`.

## Ajouter un service ou un plugin

Voir [l’architecture](docs/fr/architecture.md#ajouter-un-débrideur) pour les débrideurs et les plugins
d’hébergeurs. Ajoutez des tests unitaires pour la lecture des réponses et la traduction des erreurs (voir les
modules `tests` existants).

Un plugin JavaScript peut rejoindre le catalogue que chaque Rustload propose : voir
[docs/fr/plugins.md](docs/fr/plugins.md#proposer-un-plugin-pour-le-catalogue).

## Signaler un problème

Ouvrez un ticket avec la version de Rustload (*Paramètres › Système*), la façon dont vous le lancez (Docker, app,
programme), ce que vous attendiez et ce qui s’est passé. Le journal aide (*Paramètres › Système › Journaux*) :
relisez-le d’abord pour en retirer ce qui est privé.

Les questions et les idées sont les bienvenues dans les
[Discussions](https://github.com/rustload/rustload/discussions). Pour un problème de sécurité, suivez
[SECURITY.md](SECURITY.md) au lieu d’ouvrir un ticket public.
