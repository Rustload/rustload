# Extension de navigateur de Rustload

Envoyez des liens, des magnets et des pages entières de votre navigateur à votre
[Rustload](../README.fr.md), et suivez les transferts en direct depuis la barre d’outils.

Une seule extension pour **Chrome, Edge, Brave** (Chromium 121 ou plus récent) et **Firefox 128 ou
plus récent**.

## Installer

Chaque [version](https://github.com/rustload/rustload/releases/latest) contient l’extension.

### Chrome, Edge, Brave

1. Téléchargez [rustload-extension.zip](https://github.com/rustload/rustload/releases/latest/download/rustload-extension.zip)
   et décompressez-le dans un dossier que vous garderez : le navigateur charge l’extension depuis là.
2. Ouvrez `chrome://extensions` (Edge : `edge://extensions`, Brave : `brave://extensions`) et activez
   le **mode développeur**.
3. Cliquez sur **Charger l’extension non empaquetée** et choisissez ce dossier (celui qui contient
   `manifest.json`).
4. Épinglez Rustload à la barre d’outils depuis le menu en forme de pièce de puzzle.

La page de paramètres s’ouvre d’elle-même après l’installation. Ces navigateurs n’installent les
extensions empaquetées que depuis leur boutique : chargée ainsi, l’extension fonctionne pareil mais ne
se met pas à jour toute seule. Pour la mettre à jour, décompressez une version plus récente dans le
même dossier et cliquez sur la flèche d’actualisation de sa carte, dans la page des extensions.

### Firefox

Ouvrez [rustload-firefox.xpi](https://github.com/rustload/rustload/releases/latest/download/rustload-firefox.xpi)
avec Firefox (ou déposez-le sur une de ses fenêtres) et confirmez : l’extension est signée par
Mozilla, s’installe en un clic et se met à jour toute seule. Elle n’est pas listée sur
addons.mozilla.org.

## Ce qu’elle fait

- **Fenêtre de la barre d’outils** : la vitesse totale, ce qui est en cours (une ligne par transfert,
  qui se remplit au fil du téléchargement), un champ pour coller des liens et des magnets, *Tout
  mettre en pause* / *Tout reprendre*, et un lien pour ouvrir Rustload.
- **Cette page**, dans la même fenêtre : sur la page d’un hébergeur, d’une vidéo ou d’un fichier, elle
  se télécharge en un clic, avec la vérification du serveur (en ligne ou non, vrai nom, taille, compte
  utilisé). Ailleurs, elle propose d’abord de choisir des liens dans la page.
- **Menus du clic droit**
  - *Envoyer le lien à Rustload*, sur n’importe quel lien (http, https ou magnet).
  - *Envoyer les liens sélectionnés à Rustload* : les liens de la sélection et les adresses écrites
    dans le texte sélectionné.
  - *Envoyer les liens de cette page…* : ouvre une fenêtre avec tous les liens de la page, coche ceux
    qui ressemblent à des téléchargements (archives, vidéos, hébergeurs connus, magnets) et permet de
    filtrer par nom, extension ou hébergeur. Les liens morts sont décochés.
  - *Envoyer cette page à Rustload* : envoie l’adresse de la page (utile pour les vidéos).
- **Pastille** : le nombre de téléchargements inachevés, actualisé chaque minute et après chaque
  envoi. Elle devient orange quand quelque chose se télécharge. `!` signifie que le serveur est
  injoignable (survolez-la pour savoir pourquoi).
- **Liens magnet dans Firefox** : au premier clic sur un lien magnet, Firefox demande quelle
  application utiliser ; choisissez *Rustload*.

## Configurer

Ouvrez les paramètres de l’extension (l’engrenage de sa fenêtre, ou clic droit sur son icône) et
choisissez comment vous connecter :

- **L’app Rustload sur cet ordinateur** : cliquez sur **Se connecter à l’app** et autorisez la
  connexion dans l’app (lancée sur cet ordinateur, en mode « Sur cet ordinateur »). L’extension la
  trouve, lui demande son adresse et sa clé d’API et les enregistre ; le navigateur demande une seule
  fois l’accès à `127.0.0.1`. Quand l’app pilote un serveur, choisissez plutôt le serveur.
- **Un serveur Rustload** : saisissez son adresse et sa clé d’API.

| Réglage | |
|---|---|
| **Adresse du serveur** | Celle avec laquelle vous ouvrez Rustload, avec son port, par exemple `http://nas:8800`. Un chemin de reverse proxy comme `https://maison.example/rustload` convient aussi. |
| **Clé d’API** | Dans Rustload : **Paramètres › Connexions › Clé d’API**. En générer une nouvelle déconnecte l’extension jusqu’à ce que vous la colliez ici. |
| **Tester la connexion** | Affiche la version de Rustload, ou ce qui ne va pas exactement : serveur injoignable, pas de réponse, clé incorrecte, ou adresse qui répond sans être Rustload. |
| **Ajouter en pause** | Les envois du navigateur attendent dans la liste que vous les démarriez. |
| **Catégorie** | Le dossier de destination ; *Automatique* laisse Rustload choisir. |
| **Confirmer par une notification** | Une courte notification après un envoi depuis un menu. Les erreurs sont toujours signalées. |

À l’enregistrement, le navigateur demande une fois l’autorisation de joindre l’adresse de ce serveur.
Rien ne marche sans elle, et l’accès à aucun autre site n’est demandé.

## Autorisations

| Autorisation | Pourquoi |
|---|---|
| Accès à votre serveur (demandé pour cette seule adresse) | Envoyer les liens et lire la liste par l’API de Rustload. |
| `activeTab` et `scripting` | Lire les liens de la page ouverte, seulement quand vous le demandez. Quand vous ouvrez la fenêtre de l’extension, l’adresse de la page (pas son contenu) est envoyée à votre serveur, qui dit s’il sait la télécharger. |
| `contextMenus` | Les entrées du clic droit. |
| `storage` | Garder les réglages sur cet appareil, sans synchronisation. |
| `alarms` | Actualiser la pastille chaque minute. |
| `notifications` | Confirmer les envois et signaler les erreurs. |

La clé d’API reste sur cet appareil et n’est envoyée qu’à votre serveur. Elle n’est jamais écrite dans
un journal.

## Limites connues

- Firefox n’accorde l’accès au serveur que sur un clic : si vous l’avez retiré dans les réglages du
  navigateur, ouvrez les paramètres de l’extension et enregistrez à nouveau.
- Les pages protégées par le navigateur (les siennes, les boutiques d’extensions, le lecteur de PDF)
  ne peuvent pas être lues.
- Les clics sur les liens `magnet:` ne sont pris en charge que dans Firefox ; ailleurs, passez par le
  clic droit ou collez le lien.

Pour empaqueter l’extension ou la modifier, voir le [guide en anglais](README.md#package-a-zip).
