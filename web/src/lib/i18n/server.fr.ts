/**
 * What the server says, in French: it writes its messages in English, for the logs and the API.
 * `{}` stands for a value, itself translated when it is one of these messages. `pnpm lint` checks
 * that the server still says each of them (scripts/check-phrases.mjs).
 */
export const phrases: Record<string, string> = {
  // ---- downloads ----
  'network error: {}': 'erreur réseau : {}',
  'link unavailable: {}': 'lien indisponible : {}',
  'file not available: {}': 'fichier indisponible : {}',
  'debrid account error: {}': 'erreur du compte débrideur : {}',
  'authentication failed: {}': 'connexion refusée : {}',
  'host not supported': 'hébergeur non pris en charge',
  'no debrid account supports this host': 'aucun compte débrideur ne prend en charge cet hébergeur',
  'the debrid account holding this file is disabled or deleted':
    'le compte débrideur qui détient ce fichier est désactivé ou retiré',
  'the provider took too long to prepare the link': 'le débrideur a mis trop de temps à préparer le lien',
  '{} answered HTTP {}': '{} a répondu HTTP {}',
  'connection keeps dropping': 'la connexion se coupe sans arrêt',
  'read timeout': 'le serveur n’envoie plus rien',
  'the server did not answer in time': 'le serveur n’a pas répondu à temps',
  'the server is busy (HTTP {})': 'le serveur est occupé (HTTP {})',
  'server error (HTTP {})': 'erreur du serveur (HTTP {})',
  'access denied by the server (HTTP {})': 'accès refusé par le serveur (HTTP {})',
  'file not found on the server (HTTP {})': 'fichier introuvable sur le serveur (HTTP {})',
  'unexpected server response (HTTP {})': 'réponse inattendue du serveur (HTTP {})',
  'the file changed on the server during the download': 'le fichier a changé sur le serveur pendant le téléchargement',
  'the server stopped honouring range requests': 'le serveur n’accepte plus les téléchargements en plusieurs parties',
  'the server sent the whole file instead of the requested part':
    'le serveur a envoyé tout le fichier au lieu de la partie demandée',
  'connection lost and the server does not support resuming':
    'connexion perdue, et le serveur ne permet pas de reprendre',
  'incomplete download ({} bytes expected)': 'téléchargement incomplet ({} octets attendus)',
  '{} returned a web page instead of the file': '{} a renvoyé une page web au lieu du fichier',
  'the link leads to a web page, not a file: this host needs a debrid account that supports it':
    'le lien mène à une page web, pas à un fichier : cet hébergeur demande un compte débrideur qui le prend en charge',
  'this link leads to a web page, not a file': 'ce lien mène à une page web, pas à un fichier',
  'too many redirects': 'trop de redirections',
  'the link redirects to a private address': 'le lien redirige vers une adresse privée',
  'checksum mismatch ({})': 'somme de contrôle différente ({}), le fichier est corrompu',
  'cannot read the file to verify its checksum: {}':
    'impossible de lire le fichier pour vérifier sa somme de contrôle : {}',

  // ---- files ----
  '{} is not in one of your folders': '{} n’est pas dans l’un de vos dossiers',
  'the name is empty': 'le nom est vide',
  '`{}` already exists': '« {} » existe déjà',
  'the download `{}` still needs it': 'le téléchargement « {} » en a encore besoin',
  'Sonarr or Radarr sent this download and looks for it under its name':
    'Sonarr ou Radarr a envoyé ce téléchargement et le cherche sous son nom',
  'the parts of an archive keep their name until they are extracted':
    'les parties d’une archive gardent leur nom jusqu’à leur extraction',
  'one of your folders cannot be renamed, moved or deleted here':
    'un de vos dossiers ne peut pas être renommé, déplacé ou supprimé ici',
  'a folder cannot go into itself': 'un dossier ne peut pas aller dans lui-même',
  'files not found': 'fichiers introuvables',
  'download not found': 'téléchargement introuvable',

  // ---- disk and folders ----
  'disk full: {}': 'disque plein : {}',
  'disk error: {}': 'erreur du disque : {}',
  'not enough disk space: {}': 'pas assez de place sur le disque : {}',
  'not enough disk space in {}: {}': 'pas assez de place dans {} : {}',
  '{} needed, {} free{}': '{} nécessaires, {} libres{}',
  ' of which {} are kept free': ' dont {} à garder libres',
  'stopped with {} free, {} are kept free': 'arrêté avec {} libres, {} sont gardés libres',
  'cannot create folder {}: {}': 'impossible de créer le dossier {} : {}',
  'cannot create a folder in {}: {}': 'impossible de créer un dossier dans {} : {}',
  'cannot move the file into place: {}': 'impossible de mettre le fichier à sa place : {}',
  'the folder {} of the category {} does not exist: {}, then retry':
    'le dossier {} de {} n’existe pas : {}, puis réessayez',
  'create it or connect the drive it is on': 'créez-le ou branchez le disque où il se trouve',
  'mount it in the container or create it': 'montez-le dans le conteneur ou créez-le',
  "the folder {} is inside Rustload's config folder: choose another one":
    'le dossier {} est dans le dossier de configuration de Rustload : choisissez-en un autre',

  // ---- archives ----
  'wrong password': 'mot de passe incorrect',
  'not an archive': 'ce n’est pas une archive',
  'missing volume: {}': 'partie manquante : {}',
  '7-Zip is required to extract {} archives': '7-Zip est nécessaire pour extraire les archives {}',
  'the archive is incomplete or a volume is missing': 'l’archive est incomplète ou une partie manque',

  // ---- hosters ----
  'file not found': 'fichier introuvable',
  'the file was removed': 'le fichier a été supprimé',
  'file not found or removed': 'fichier introuvable ou supprimé',
  'the folder is empty': 'le dossier est vide',
  'the folder is empty or not shared publicly': 'le dossier est vide ou n’est pas partagé publiquement',
  'folder not found': 'dossier introuvable',
  'this folder is password protected': 'ce dossier est protégé par un mot de passe',
  'this share is password protected': 'ce partage est protégé par un mot de passe',
  'this transfer is password protected': 'ce transfert est protégé par un mot de passe',
  'the file is password protected ({})': 'le fichier est protégé par un mot de passe ({})',
  'this share does not exist or has expired': 'ce partage n’existe pas ou a expiré',
  'file not found in this share': 'fichier introuvable dans ce partage',
  'the server refuses access to this share': 'le serveur refuse l’accès à ce partage',
  'the server is in maintenance': 'le serveur est en maintenance',
  'public links of {} servers are not supported': 'les liens publics des serveurs {} ne sont pas pris en charge',
  'transfer not found': 'transfert introuvable',
  'this transfer has expired': 'ce transfert a expiré',
  'this transfer reached its download limit': 'ce transfert a atteint sa limite de téléchargements',
  'this transfer was cancelled by its sender': 'ce transfert a été annulé par son expéditeur',
  'the owner of this share does not allow downloads': 'le propriétaire de ce partage n’autorise pas le téléchargement',
  'the owner of this link does not allow downloads': 'le propriétaire de ce lien n’autorise pas le téléchargement',
  'item not found': 'élément introuvable',
  'this item has no public file': 'cet élément n’a aucun fichier public',
  'this is a collection: add the links of its items instead':
    'c’est une collection : ajoutez plutôt les liens de ses éléments',
  'release not found': 'version introuvable',
  'no file is attached to this release': 'aucun fichier n’est joint à cette version',
  'invalid MEGA link (the key after # is required)': 'lien MEGA invalide (la clé après # est nécessaire)',
  'MEGA is busy or over quota (error {})': 'MEGA est occupé ou le quota est dépassé (erreur {})',
  'MEGA error {} (removed or blocked)': 'erreur MEGA {} (supprimé ou bloqué)',

  // ---- links and accounts ----
  'no link found': 'aucun lien trouvé',
  'at most {} links can be checked at once': '{} liens au plus peuvent être vérifiés en une fois',
  'magnets and torrents need an enabled debrid account that supports them':
    'les magnets et les torrents demandent un compte débrideur activé qui les accepte',
  'the original .torrent file is no longer available': 'le fichier .torrent d’origine n’est plus disponible',
  'live streams are not supported': 'les directs ne sont pas pris en charge',
  'the playlist lists no links': 'la playlist ne contient aucun lien',
  'the API key is required': 'la clé d’API est nécessaire',
  'the username and password are required': 'l’identifiant et le mot de passe sont nécessaires',
  '{} (a captcha is required: log in once on the website from this network, then check the account again)':
    '{} (un captcha est demandé : connectez-vous une fois sur le site depuis ce réseau, puis vérifiez à nouveau le compte)',
  '{} (the account is not premium)': '{} (le compte n’est pas premium)',

  // ---- video sites ----
  'yt-dlp is not installed: install it in Settings › Video sites, or set its path':
    'yt-dlp n’est pas installé : installez-le dans Paramètres › Sites vidéo, ou indiquez son chemin',
  'media sites are disabled in the settings': 'les sites vidéo sont désactivés dans les paramètres',
  'yt-dlp did not answer within {} s': 'yt-dlp n’a pas répondu en {} s',
  'yt-dlp finished without producing a file': 'yt-dlp s’est terminé sans produire de fichier',
  'cookies file not found: {}': 'fichier de cookies introuvable : {}',
  '{} (a cookies file can be set in Settings › Video sites)':
    '{} (un fichier de cookies s’indique dans Paramètres › Sites vidéo)',
  'cannot reach GitHub: {}': 'GitHub est injoignable : {}',
  'an installation is already running': 'une installation est déjà en cours',

  // ---- settings ----
  'invalid username or password': 'identifiant ou mot de passe incorrect',
  'too many failed attempts, try again later': 'trop d’essais ratés, réessayez plus tard',
  'the password must contain at least {} characters': 'le mot de passe doit contenir au moins {} caractères',
  'the username must contain 1 to 64 characters': 'le nom d’utilisateur doit contenir de 1 à 64 caractères',
  'the current password is incorrect': 'le mot de passe actuel est incorrect',
  'an administrator account already exists': 'un compte administrateur existe déjà',
  'the category name is required': 'le nom du dossier est nécessaire',
  'the default category cannot be deleted': 'le dossier par défaut ne peut pas être supprimé',
  'the rule is too long': 'la règle est trop longue',
  'invalid rule: {}': 'règle non valide : {}',
  'the folder layout is too long': 'le modèle de sous-dossiers est trop long',
  'the folder layout must stay inside the folder': 'les sous-dossiers doivent rester dans le dossier',
  'the folder layout can use {title}, {year}, {season} and {name}':
    'les sous-dossiers peuvent contenir {title}, {year}, {season} et {name}',
  'this file is not a Rustload backup': 'ce fichier n’est pas une sauvegarde de Rustload',
  'the destination cannot change once a file has started':
    'la destination ne peut plus changer une fois qu’un fichier a commencé',
  'the package still has files to download': 'il reste des fichiers à télécharger',

  // ---- plugins ----
  'Connected to {}': 'Connecté à {}',
  '{} refused the key': '{} a refusé la clé',
  '{} refused the password': '{} a refusé le mot de passe',
  '{} needs the key of an administrator': 'il faut à {} la clé d’un administrateur',
  '{} needs the account of an administrator': 'il faut à {} le compte d’un administrateur',
  '{} refused the API key': '{} a refusé la clé d’API',
  '{} refused the token': '{} a refusé le jeton',
  'cannot reach {}: {}': '{} est injoignable : {}',
  '{}: a value is required': '{} : une valeur est nécessaire',
  '{}: the address must start with http:// or https://': '{} : l’adresse doit commencer par http:// ou https://',
  'cannot download the plugin: {}': 'impossible de télécharger le plugin : {}',
  'this is a web page, use the address of the file itself (on GitHub: Raw)':
    'c’est une page web : utilisez l’adresse du fichier lui-même (sur GitHub : Raw)',
  'the catalogue is unavailable: {}': 'le catalogue est injoignable : {}',
  'the file of {} is not the expected one, try again in a few minutes':
    'le fichier de {} n’est pas celui attendu, réessayez dans quelques minutes',
  'the plugin has no `export default { … }`': 'le plugin n’a pas de `export default { … }`',
  '{} is a built-in plugin': '{} est un plugin déjà inclus',

  // ---- diagnostics ----
  'The check did not finish in time.': 'La vérification n’a pas fini à temps.',
  '{} is writable.': '{} est accessible en écriture.',
  'Cannot write to {}: {}.': 'Impossible d’écrire dans {} : {}.',
  'The folder must exist and be writable by the user Rustload runs as (PUID/PGID with Docker).':
    'Le dossier doit exister et l’utilisateur de Rustload doit pouvoir y écrire (PUID/PGID avec Docker).',
  'The folder must exist and your user account must be able to write to it.':
    'Le dossier doit exister et votre compte utilisateur doit pouvoir y écrire.',
  'Mount these folders in the container (volumes of docker-compose.yml) or create them, writable by the user Rustload runs as: the packages sent there fail until then.':
    'Montez ces dossiers dans le conteneur (volumes de docker-compose.yml) ou créez-les, accessibles en écriture à l’utilisateur de Rustload : les téléchargements qui y sont envoyés échouent d’ici là.',
  'Create these folders or connect the drives they are on: the packages sent there fail until then.':
    'Créez ces dossiers ou branchez les disques où ils se trouvent : les téléchargements qui y sont envoyés échouent d’ici là.',
  '{} ({}) does not exist.': '{} ({}) n’existe pas.',
  '{} ({}) is not writable.': '{} ({}) n’est pas accessible en écriture.',
  'Every category is inside the download folder.': 'Tous les dossiers sont dans le dossier principal.',
  '{} folder(s) outside the download folder, all writable.':
    'Dossiers en dehors du dossier principal, tous accessibles en écriture : {}.',
  '{} free of {} ({}).': '{} libres sur {} ({}).',
  '{} The queue still needs {}.': '{} La file demande encore {}.',
  'Free some space: downloads fail when the disk is full.':
    'Libérez de la place : les téléchargements échouent quand le disque est plein.',
  'Free some space or remove packages from the queue.':
    'Libérez de la place ou retirez des téléchargements de la file.',
  'The disk is almost full.': 'Le disque est presque plein.',
  '7-Zip was not found: only ZIP archives can be extracted.':
    '7-Zip est introuvable : seules les archives ZIP peuvent être extraites.',
  'Install it from Settings › Downloads to extract RAR and 7z archives.':
    'Installez-le depuis Paramètres › Téléchargements pour extraire les archives RAR et 7z.',
  'Install 7-Zip with your package manager (for example `brew install sevenzip` or `apt install 7zip`) to extract RAR and 7z archives.':
    'Installez 7-Zip avec votre gestionnaire de paquets (par exemple `brew install sevenzip` ou `apt install 7zip`) pour extraire les archives RAR et 7z.',
  'Install 7-Zip (`7zz` or `7z` in the PATH) to extract RAR and 7z archives. The Docker image includes it.':
    'Installez 7-Zip (`7zz` ou `7z` dans le PATH) pour extraire les archives RAR et 7z. L’image Docker l’inclut.',
  '7-Zip was found at {} but does not run.': '7-Zip est présent dans {} mais ne se lance pas.',
  'Check that the 7-Zip binary is executable and matches the system architecture.':
    'Vérifiez que le programme 7-Zip est exécutable et correspond à l’architecture du système.',
  'Video sites are turned off in Settings › Video sites.':
    'Les sites vidéo sont désactivés dans Paramètres › Sites vidéo.',
  'Still looking for yt-dlp and ffmpeg: run the diagnostics again in a few seconds.':
    'yt-dlp et ffmpeg sont encore recherchés : relancez le diagnostic dans quelques secondes.',
  'yt-dlp was not found: links of video sites cannot be downloaded.':
    'yt-dlp est introuvable : les liens des sites vidéo ne peuvent pas être téléchargés.',
  'Install it from Settings › Video sites, or set its path there.':
    'Installez-le depuis Paramètres › Sites vidéo, ou indiquez-y son chemin.',
  'Install it from Settings › Video sites, or set its path there. The Docker image includes it.':
    'Installez-le depuis Paramètres › Sites vidéo, ou indiquez-y son chemin. L’image Docker l’inclut.',
  'yt-dlp {} found, ffmpeg missing.': 'yt-dlp {} est présent, mais pas ffmpeg.',
  'Without ffmpeg, videos are limited to formats that need no merging and audio is not converted.':
    'Sans ffmpeg, les vidéos se limitent aux formats qui n’ont pas besoin d’être assemblés et l’audio n’est pas converti.',
  'Running as uid {}, gid {}, umask {}.': 'Utilisateur {}, groupe {}, umask {}.',
  '{} PUID/PGID are applied.': '{} PUID et PGID sont appliqués.',
  '{} PUID/PGID are ignored: the container was started as this user.':
    '{} PUID et PGID sont ignorés : le conteneur a été lancé avec cet utilisateur.',
  'Files are created as root. Set PUID and PGID (the output of “id” on the host) so that they belong to your user.':
    'Les fichiers sont créés par root. Indiquez PUID et PGID (la commande « id » les affiche sur l’hôte) pour qu’ils appartiennent à votre utilisateur.',
  'File ownership is managed by the operating system (PUID/PGID/UMASK only apply on Linux).':
    'Le système d’exploitation gère le propriétaire des fichiers (PUID, PGID et UMASK ne servent que sous Linux).',
  "Local time: {} (the computer's time zone).": 'Heure locale : {} (fuseau horaire de l’ordinateur).',
  'Local time: {}.': 'Heure locale : {}.',
  'TZ={}. Local time: {}.': 'TZ={}. Heure locale : {}.',
  'TZ is not set. Local time: {}.': 'TZ n’est pas défini. Heure locale : {}.',
  'Unknown time zone TZ={}: UTC is used. Local time: {}.':
    'Fuseau horaire TZ={} inconnu : UTC est utilisé. Heure locale : {}.',
  'Use a name of the tz database, such as Europe/Paris or America/New_York.':
    'Utilisez un nom comme Europe/Paris ou America/New_York.',
  'The download schedule follows this time. Set the TZ environment variable (e.g. Europe/Paris) if it should follow your local time.':
    'Les horaires de téléchargement suivent cette heure. Pour qu’ils suivent la vôtre, définissez la variable d’environnement TZ (par exemple Europe/Paris).',
  'No debrid account enabled: links are downloaded directly or with the built-in plugins.':
    'Aucun compte activé : les liens sont téléchargés directement.',
  '{} account(s) enabled, no error at the last check.': 'Comptes activés : {}, sans erreur à la dernière vérification.',
  'Check the account in Settings › Accounts (API key, subscription). Some providers refuse VPN and data-centre addresses.':
    'Vérifiez le compte dans Paramètres › Comptes (clé d’API, abonnement). Certains débrideurs refusent les adresses de VPN et de centres de données.',
  'Authentication is enabled.': 'La connexion est demandée.',
  'Authentication is disabled (RUSTLOAD_AUTH=false): the reverse proxy in front of Rustload must authenticate users.':
    'La connexion est désactivée (RUSTLOAD_AUTH=false) : c’est au reverse proxy placé devant Rustload d’identifier les visiteurs.',
  'Authentication is disabled (RUSTLOAD_AUTH=false) and requests do not come through a reverse proxy: anyone who can reach this address controls Rustload.':
    'La connexion est désactivée (RUSTLOAD_AUTH=false) et les requêtes ne passent pas par un reverse proxy : quiconque atteint cette adresse contrôle Rustload.',
  'Remove RUSTLOAD_AUTH=false, or only expose Rustload through a reverse proxy that authenticates users.':
    'Retirez RUSTLOAD_AUTH=false, ou n’exposez Rustload que derrière un reverse proxy qui identifie les visiteurs.',
  'Authentication is enabled, but the session cookie is not marked Secure although the site is served over HTTPS.':
    'La connexion est demandée, mais le cookie de session n’est pas marqué Secure alors que le site est servi en HTTPS.',
  'Set RUSTLOAD_SECURE_COOKIES=true.': 'Définissez RUSTLOAD_SECURE_COOKIES=true.',
  'Rustload can reach the internet.': 'Rustload accède à internet.',
  'Cannot reach the internet: {}.': 'Internet est injoignable : {}.',
  'Check the network, DNS and proxy settings of the host or container: downloads and debrid accounts need internet access.':
    'Vérifiez le réseau, le DNS et le proxy de l’hôte ou du conteneur : les téléchargements et les comptes ont besoin d’internet.',
  "Check this computer's network connection, VPN or proxy: downloads and debrid accounts need internet access.":
    'Vérifiez la connexion, le VPN ou le proxy de cet ordinateur : les téléchargements et les comptes ont besoin d’internet.',
  'The system clock is on time.': 'L’horloge du système est à l’heure.',
  'Not checked: the internet time could not be read.': 'Non vérifié : l’heure d’internet n’a pas pu être lue.',
  'The system clock is {} s ahead of the internet time.': 'L’horloge du système avance de {} s.',
  'The system clock is {} s behind the internet time.': 'L’horloge du système retarde de {} s.',
  'Synchronise the clock of the host (NTP): a wrong clock breaks HTTPS connections and debrid logins.':
    'Synchronisez l’horloge de l’hôte (NTP) : une horloge fausse bloque les connexions HTTPS et les débrideurs.',
  'Turn on automatic time in the system settings: a wrong clock breaks HTTPS connections and debrid logins.':
    'Activez l’heure automatique dans les réglages du système : une horloge fausse bloque les connexions HTTPS et les débrideurs.',
}
