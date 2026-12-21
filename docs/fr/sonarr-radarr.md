# Sonarr, Radarr, Lidarr et Prowlarr

Rustload peut être le client de téléchargement de ces applications : elles choisissent une release,
envoient son magnet ou son fichier `.torrent` à Rustload, votre débrideur récupère les fichiers,
Rustload les télécharge et les extrait, puis l’application range le résultat dans votre médiathèque et
retire le téléchargement.

Rustload leur répond comme le ferait un serveur qBittorrent : vous choisissez donc **qBittorrent**
comme type de client. Aucun qBittorrent n’est nécessaire.

Il vous faut un compte de débrideur qui accepte les magnets et les torrents (*Paramètres ›
Comptes*). Usenet (`.nzb`) n’est pas pris en charge.

## 1. Donner les mêmes dossiers à chaque conteneur

Rustload indique à l’application où sont les fichiers, par exemple
`/downloads/tv-sonarr/Show.S01E01.1080p`. L’application ouvre exactement ce chemin : **les
téléchargements doivent avoir le même chemin dans les deux conteneurs**, et les deux doivent tourner
avec le même utilisateur.

```yaml
services:
  rustload:
    image: ghcr.io/rustload/rustload:latest
    environment:
      PUID: "1000"
      PGID: "1000"
    ports:
      - "8800:8800"
    volumes:
      - ./rustload:/config
      - /srv/downloads:/downloads       # la même ligne...

  sonarr:
    image: lscr.io/linuxserver/sonarr:latest
    environment:
      PUID: "1000"                      # même utilisateur que Rustload
      PGID: "1000"
    ports:
      - "8989:8989"
    volumes:
      - ./sonarr:/config
      - /srv/downloads:/downloads       # ...qu'ici
      - /srv/series:/tv                 # votre médiathèque

  radarr:
    image: lscr.io/linuxserver/radarr:latest
    environment:
      PUID: "1000"
      PGID: "1000"
    ports:
      - "7878:7878"
    volumes:
      - ./radarr:/config
      - /srv/downloads:/downloads
      - /srv/films:/movies
```

Les services d’un même fichier Compose se joignent par leur nom : Sonarr trouve Rustload à l’adresse
`rustload`, port `8800`. Avec des conteneurs dans des fichiers séparés, utilisez l’adresse IP du
serveur.

Avec deux volumes comme ci-dessus, l’import copie le fichier puis supprime l’original. Pour qu’il soit
instantané, montez un seul dossier commun partout (`/srv/data:/data`), donnez
`RUSTLOAD_DOWNLOAD_DIR=/data/downloads` à Rustload et utilisez `/data/series` comme médiathèque.

## 2. L’activer dans Rustload

1. Ouvrez *Paramètres › Connexions* et activez *Sonarr et Radarr*.
   C’est désactivé par défaut.
2. Copiez la **clé d’API** affichée sur la même page.

## 3. Ajouter le client de téléchargement

Dans Sonarr : *Settings › Download Clients › +*, puis **qBittorrent** dans la liste *Torrents*.

| Champ | Valeur |
|---|---|
| Name | `Rustload` |
| Host | `rustload` (ou l’adresse IP du serveur) |
| Port | `8800` |
| Use SSL | seulement si vous passez par un reverse proxy en HTTPS |
| URL Base | vide, ou le chemin donné à Rustload par votre reverse proxy |
| API Key | vide (voir plus bas) |
| Username | n’importe quoi, par exemple `sonarr`, mais pas vide |
| Password | la clé d’API de Rustload |
| Category | `tv-sonarr` dans Sonarr, `radarr` dans Radarr, `lidarr` dans Lidarr |
| Remove Completed | activé (en bas de la fenêtre) |

Cliquez sur **Test**, puis sur **Save**. Faites de même dans Radarr et Lidarr, avec une catégorie
différente à chaque fois.

Les versions récentes ont un champ *API Key* : vous pouvez y mettre la clé de Rustload et laisser
*Username* et *Password* vides. Les autres champs peuvent garder leur valeur par défaut.

C’est tout : cherchez un épisode, et il apparaît dans Rustload. Les téléchargements que vous ajoutez
vous-même à Rustload ne sont pas montrés à ces applications.

### Prowlarr

Prowlarr transmet vos indexeurs à Sonarr et Radarr, qui utilisent ensuite le client ci-dessus.
N’ajoutez Rustload à Prowlarr (*Settings › Download Clients*, mêmes champs, catégorie `prowlarr`) que
si vous téléchargez depuis la page de recherche de Prowlarr. Rien n’importe ces fichiers : ils restent
dans `/downloads/prowlarr`.

## Où vont les fichiers

- Chaque téléchargement a son propre dossier, `<téléchargements>/<catégorie>/<release>`, par exemple
  `/downloads/tv-sonarr/Show.S01E01.1080p`. Un numéro est ajouté si le dossier existe déjà.
- Si Rustload a un dossier du même nom que la catégorie (*Paramètres › Dossiers*), c’est lui qui est
  utilisé. Si son chemin est absolu, montez-le aussi dans l’autre conteneur.
- Rustload ne renomme pas et ne range pas ces téléchargements : c’est l’application qui le fait.
- Les archives sont toujours extraites, quels que soient les paramètres, et le téléchargement n’est
  annoncé comme terminé qu’après.
- Quand l’application retire un téléchargement avec ses données, tout le dossier est supprimé,
  fichiers extraits compris.

## Quand un téléchargement échoue

Un torrent que le débrideur refuse tout de suite est refusé à l’application, qui essaie d’elle-même la
release suivante.

Un torrent qui échoue plus tard (sans sources, archive abîmée…) affiche un avertissement dans la file
de l’application, « qBittorrent is reporting an error », et la raison est dans Rustload. Ces
applications n’abandonnent jamais d’elles-mêmes un téléchargement qBittorrent : la dernière étape vous
revient. Dans *Activity › Queue*, retirez le téléchargement et choisissez de **le bloquer et de
relancer une recherche** (*blocklist and search*).

## Limites

- Rien n’est repartagé : le ratio et la durée de partage sont ignorés, et un téléchargement terminé
  peut être retiré aussitôt.
- Magnets et fichiers `.torrent` uniquement, avec un hash BitTorrent v1 (ou hybride).
- La progression va de 0 à 50 % pendant que le débrideur télécharge, puis jusqu’à 100 % pendant que
  Rustload télécharge.
- Mettre en pause un téléchargement pendant que le débrideur y travaille n’arrête pas le débrideur ;
  Rustload attend avant de télécharger les fichiers.
- *Vider la liste* dans Rustload garde les téléchargements que ces applications n’ont pas encore
  retirés. En retirer un à la main le leur cache.
- Restaurer une sauvegarde ajoute à nouveau les téléchargements inachevés comme des téléchargements
  ordinaires : les applications ne les suivent plus.

## Problèmes

| Message | À vérifier |
|---|---|
| *Unable to connect* | L’hôte et le port ; l’interrupteur est activé dans Rustload ; les deux conteneurs partagent un réseau (`localhost` désigne le conteneur lui-même). |
| *Authentication Failure* | Le mot de passe est la clé d’API, pas celui de votre compte Rustload. Après 20 essais ratés, attendez 15 minutes. |
| *This directory does not appear to exist inside the container* | Les téléchargements ont un chemin différent dans les deux conteneurs, voir l’étape 1. |
| *Download client failed to add torrent* | Le journal de Rustload dit pourquoi : le plus souvent, aucun compte de débrideur n’accepte les magnets. |
| L’import échoue avec *Access denied* | `PUID` et `PGID` sont différents. |

## Sécurité

La clé d’API donne à une application les appels décrits dans
[API.md](../API.md#sonarr-radarr-lidarr-and-prowlarr--apiv2), et elle permet déjà d’ajouter des
téléchargements par le reste de l’API. La session ouverte avec elle ne donne accès ni à l’interface ni
aux autres appels, et se ferme quand la clé est remplacée. La clé est demandée même avec
`RUSTLOAD_AUTH=false`.
