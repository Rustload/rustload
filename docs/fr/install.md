# Guide d’installation

| Vous voulez… | Prenez |
|---|---|
| Rustload sur cet ordinateur, avec une fenêtre et une icône | [l’app de bureau](#app-de-bureau) |
| Rustload toujours allumé, sur un serveur ou un NAS | [Docker](#docker) |
| La même chose sans Docker | [le programme serveur](#sans-docker) |
| Modifier le code | [les sources](#compiler-depuis-les-sources) |

L’interface est la même partout, et l’app de bureau peut aussi piloter le Rustload d’un serveur.

## Docker

[docker-compose.yml](../../docker-compose.yml) est un exemple commenté : modifiez les volumes, lancez
`docker compose up -d`, ouvrez `http://<serveur>:8800` et créez votre compte. Les images existent
pour `linux/amd64` et `linux/arm64`. Pour mettre à jour : `docker compose pull && docker compose up -d`.

Les fichiers sont créés au nom de l’utilisateur `PUID` et du groupe `PGID` (la commande `id` les
affiche sur l’hôte). [Configuration](configuration.md) détaille chaque option : variables
d’environnement, dossiers, horaires et règles de vitesse, comptes, sites vidéo, dossier surveillé,
Click'n'Load, bot Telegram, Prometheus, scripts et reverse proxy.

## App de bureau

Rustload existe en app pour Windows, macOS et Linux (AppImage, .deb), sur la
[page de téléchargement](https://rustload.github.io/rustload/) : sa propre fenêtre, et une icône dans
la zone de notification qui affiche la vitesse, met tout en pause et continue une fois la fenêtre
fermée. Au premier démarrage, elle demande comment vous voulez l’utiliser :

- **Sur cet ordinateur** : Rustload télécharge dans *Téléchargements › Rustload*, s’ouvre sans mot de
  passe et peut démarrer avec l’ordinateur. Sous Windows, 7-Zip et ffmpeg s’installent en un clic
  depuis les paramètres.
- **Avec mon serveur Rustload** : l’app pilote le Rustload de votre NAS ou de votre serveur Docker,
  avec son adresse et sa clé d’API (*Paramètres › Connexions*), sans ouvrir de navigateur.

L’extension de navigateur se connecte en un clic à l’app du même ordinateur : choisissez *L’app
Rustload sur cet ordinateur* dans ses paramètres, puis autorisez-la dans l’app.

Dans les deux cas, l’app ouvre les liens magnet, affiche une notification quand un téléchargement se
termine ou échoue, et se met à jour toute seule (mises à jour signées, installées quand vous ne vous
en servez pas). Sous Windows, la version portable (`…portable.zip`) fonctionne sans installation :
décompressez-le où vous voulez, même sur une clé USB ; son dossier `data` garde tout ce que l’app
écrit. Les installateurs ne sont pas encore
signés, alors les deux systèmes demandent une fois votre accord :

- **Windows** (SmartScreen) : *Informations complémentaires › Exécuter quand même*.
- **macOS** : ouvrez l’app une fois, puis *Réglages Système › Confidentialité et sécurité › Ouvrir quand
  même*. S’il annonce que l’app est endommagée, lancez plutôt
  `xattr -dr com.apple.quarantine /Applications/Rustload.app` dans le Terminal.

## Sans Docker

Chaque [version](https://github.com/rustload/rustload/releases/latest) contient le serveur en un seul
programme prêt à lancer pour Linux (x86-64 et ARM64, statique : toutes les
distributions), Windows (x86-64) et macOS (Apple silicon et Intel) : ce sont les
archives `.tar.gz` ou `.zip` qui portent le nom d’un système. Décompressez la vôtre et lancez le programme :

```sh
tar -xzf rustload-*.tar.gz && cd rustload-*/
./rustload        # rustload.exe sous Windows
```

Rustload écoute sur le port 8800. Il garde ses réglages dans `./config` et ses téléchargements dans
`./downloads`, là où il est lancé ; `RUSTLOAD_PORT`, `RUSTLOAD_CONFIG_DIR` et `RUSTLOAD_DOWNLOAD_DIR`
changent cela. Il installe lui-même yt-dlp depuis *Paramètres › Sites vidéo* ; sous Windows, il
installe de la même façon 7-Zip (archives RAR et 7z) et ffmpeg (sites vidéo). Ailleurs, ils viennent
de votre gestionnaire de paquets. Le programme macOS n’est pas notarié : autorisez-le une fois avec
`xattr -d com.apple.quarantine rustload`.

## Compiler depuis les sources

Il faut Rust 1.94 ou plus récent et Node.js 22.12 ou plus récent avec pnpm. Facultatifs à
l’utilisation : 7-Zip (`7zz`, `7z` ou `7za`) pour les archives RAR et 7z, yt-dlp et ffmpeg pour les
sites vidéo (Rustload peut installer yt-dlp lui-même).

```sh
cd web && pnpm install && pnpm build && cd ..   # l'interface est incluse dans le programme
cargo build --release
RUSTLOAD_CONFIG_DIR=./config RUSTLOAD_DOWNLOAD_DIR=./downloads ./target/release/rustload
```

Pour l’image Docker : `docker buildx build --platform linux/amd64,linux/arm64 -t rustload .`
[CONTRIBUTING.md](../../CONTRIBUTING.md) décrit le travail sur le code (en anglais).
