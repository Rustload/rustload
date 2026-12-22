// The menu of the documentation. A page is a whole file, or some sections of one (`sections`: its
// "##" headings). The build fails when a section of a split file belongs to no page.
//
// Titles and descriptions are [English, French]. The French text of `docs/x.md` is `docs/fr/x.md`, and
// the one of `x.md` elsewhere is `x.fr.md`, with the same sections in the same order.
const config = (slug, title, about, ...sections) => ({ slug, title, about, file: 'docs/configuration.md', sections })

/** Sections of a split file that only sum up another page: links to them go there. */
export const summaries = {
  'Sonarr, Radarr, Lidarr and Prowlarr': 'sonarr-radarr',
}

export const groups = [
  {
    title: ['Start', 'Commencer'],
    pages: [
      { slug: 'install', title: ['Install', 'Installer'], about: ['Docker, the desktop app or a single program.', 'Docker, l’app de bureau ou un simple programme.'], file: 'docs/install.md' },
      config(
        'environment',
        ['First start', 'Premier démarrage'],
        ['Environment variables, the setup code, file permissions and what is read at startup.', 'Les variables d’environnement, le code d’installation, les permissions et ce qui est lu au démarrage.'],
        'Environment variables',
      ),
    ],
  },
  {
    title: ['Use', 'Utiliser'],
    pages: [
      config(
        'adding',
        ['Adding links', 'Ajouter des liens'],
        ['Pasting, watch folder, Click’n’Load.', 'Coller, dossier surveillé, Click’n’Load.'],
        'Adding downloads',
        'Watch folder',
        "Click'n'Load",
      ),
      {
        slug: 'extension',
        title: ['Browser extension', 'Extension navigateur'],
        about: ['Send a link or a whole page from Chrome, Edge, Brave or Firefox.', 'Envoyer un lien ou une page entière depuis Chrome, Edge, Brave ou Firefox.'],
        file: 'extension/README.md',
      },
      config('folders', ['Folders and sorting', 'Dossiers et rangement'], ['Where each download goes, series and movies included.', 'Où va chaque téléchargement, séries et films compris.'], 'Folders and categories'),
      config(
        'downloads',
        ['Speed and archives', 'Vitesse et archives'],
        ['Limits, hours, disk space, checksums and archives.', 'Limites, heures, espace disque, vérification et extraction.'],
        'Downloads',
        'Checksum verification',
        'Extraction',
      ),
      config('accounts', ['Accounts', 'Comptes'], ['Debrid services and premium hosters, and which one is used first.', 'Débrideurs et hébergeurs premium, et lequel passe en premier.'], 'Accounts'),
      config('video', ['Video sites', 'Sites vidéo'], ['yt-dlp, quality, subtitles and streams.', 'yt-dlp, qualité, sous-titres et flux.'], 'Media sites (yt-dlp)'),
    ],
  },
  {
    title: ['Connect', 'Connecter'],
    pages: [
      {
        slug: 'sonarr-radarr',
        title: ['Sonarr and Radarr', 'Sonarr et Radarr'],
        about: ['They choose, Rustload downloads.', 'Ils choisissent, Rustload télécharge.'],
        file: 'docs/sonarr-radarr.md',
      },
      {
        slug: 'plugins',
        title: ['Plugins', 'Plugins'],
        about: ['Jellyfin, Audiobookshelf, Home Assistant and others in one click, or your own.', 'Jellyfin, Audiobookshelf, Home Assistant et d’autres en un clic, ou le vôtre.'],
        file: 'docs/plugins.md',
      },
      config(
        'assistants',
        ['AI assistants', 'Assistants IA'],
        ['Let Claude or another assistant follow your downloads and add some.', 'Laisser Claude ou un autre assistant suivre vos téléchargements et en ajouter.'],
        'AI assistants',
      ),
      config(
        'notifications',
        ['Notifications', 'Notifications'],
        ['Telegram, notifications and scripts, when a download ends.', 'Telegram, notifications et scripts, à la fin d’un téléchargement.'],
        'Telegram bot',
        'Notifications',
        'Hooks',
      ),
    ],
  },
  {
    title: ['Run', 'Héberger'],
    pages: [
      config(
        'proxy',
        ['Reverse proxy and access', 'Reverse proxy et accès'],
        ['HTTPS, a domain name, a login of your own.', 'HTTPS, nom de domaine, votre propre connexion.'],
        'Reverse proxy',
        'Links to the local network',
      ),
      config(
        'backups',
        ['Backups and monitoring', 'Sauvegardes et suivi'],
        ['Move to another machine, watch it with Prometheus.', 'Changer de machine, surveiller avec Prometheus.'],
        'Backups',
        'Monitoring',
        'API and integrations',
        'Desktop app',
      ),
    ],
  },
  {
    title: ['Develop', 'Développer'],
    pages: [
      { slug: 'api', title: ['HTTP API', 'API HTTP'], about: ['Everything the interface does, from a script.', 'Tout ce que fait l’interface, depuis un script.'], file: 'docs/API.md' },
      { slug: 'architecture', title: ['Architecture', 'Architecture'], about: ['How Rustload is made.', 'Comment Rustload est construit.'], file: 'docs/architecture.md' },
      { slug: 'contributing', title: ['Contributing', 'Contribuer'], about: ['Set up the project and send a change.', 'Installer le projet et proposer un changement.'], file: 'CONTRIBUTING.md' },
    ],
  },
]
