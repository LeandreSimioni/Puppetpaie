# Le site puppetpaie.fr

Ce dossier **est** puppetpaie.fr : ce qui est ici, sur `main`, est ce que le site sert. Sa racine est la racine du
domaine (`index.html` est la page d'accueil, `utilisation/`, `confidentialite/` et `limites/` ses pages (`limites/`,
ce que le logiciel ne fait pas, que demande la charte éditeurs DSN, art. 3), `fiche/` la page où
un salarié prépare sa réponse à « Remplir ma fiche », `demo/` la démo du logiciel dans le navigateur, qui a sa propre
politique de sécurité : `demo/LISEZ-MOI.md` ; `droits/` la page où un intermittent voit ses droits depuis ses
bulletins, par le moteur de la démo, qui a aussi la sienne : `droits/LISEZ-MOI.md` ; `contrat/` la page où un artiste ou un technicien voit si
son contrat est au minimum de sa convention, par le même moteur, qui a la même : `contrat/LISEZ-MOI.md` ; `convention/` le texte d'une
convention collective, par la route `convention` du même moteur, qui a la sienne : `convention/LISEZ-MOI.md` ; `simulateur/` la
simulation de la paie d'un intermittent, par la route `simuler-une-paie` du même moteur, qui a la sienne :
`simulateur/LISEZ-MOI.md` ; `questions/` des questions de paie et leur réponse, dans le HTML, avec une recherche et une boîte qui envoie une
question au serveur du filet (un ticket `question` du privé ; une par jour et par adresse IP) ; `textes.json` relie
chaque bloc de `questions/`, `limites/` et `premier-employeur/` aux textes que cite le moteur, et un texte qui change le nomme
(`textes releve-codes verifier`) ; leurs mots et leur lien (`details.textes`) s'écrivent dans la page par le test
`une_page_du_site_montre_ses_textes`, avec `PUPPETPAIE_REECRIRE_ORACLES=1`, jamais à la main ; un montant calculé y porte sa charge
(`data-simuler`), que `moteur/tests/routes/simulation.rs` rejoue ; `premier-employeur/` les démarches d'une première embauche).

**Les conditions d'utilisation sont un seul texte** : `utilisation/index.html` est aussi ce que le logiciel montre à
la première ouverture de son accueil, avec « J'accepte » (la démo en ligne ne les montre pas) ; le moteur prend ce fichier à sa compilation
(`routes/src/accueil/conditions.rs`) et en lit le `<main>` : son `h1`, puis ses `h2` et leurs `p` (le `p class="pied"`
n'en est pas). Changer un mot des conditions fait dire à chaque installation, à sa version suivante, ce qui a changé
(« Voir ce qui change »), sans les redemander ; changer la mise en page seule ne dit rien.

## Comment il part en ligne

Le serveur est celui de la compagnie UEUEUE ; c'est le déploiement de son dépôt (`ueueue-site`,
`.github/workflows/deploy.yml`) qui prend ce dossier sur `main` de PuppetPaie et le pose tel quel sous
`dist/puppetpaie/`, que nginx sert pour puppetpaie.fr. Il y joint le logo animé, `/logo-anime.svg`, pris dans
`logiciel/interface/` (l'accueil du logiciel le joue aussi, pendant qu'une fictive se télécharge), et, sous `demo/`,
les archives que la Release publie (le moteur, l'installation de démo, une archive par fictive du catalogue). Il passe à la fin de chaque « Publier » (`prevenir-le-site`), chaque jour à 6 h (heure de Paris), ou quand Léandre
lance « Run workflow ». Rien ne se pose à la main sur le serveur : le déploiement suivant l'effacerait. Si la prise
échoue, le site déjà en ligne est gardé.

**Une page paraît quand elle est prête** (Léandre, 27/12/2026 : « La page elle devrait s'afficher quand elle est prête »).
D'ici là, elle ne montre que le signe d'attente, `/attente.svg`, celui du logiciel (`logiciel/interface/js/montrer.js`), et
seulement si cela dure ; rien ne s'y déplace ensuite de soi-même. Tout ce qui se charge ou se calcule prend ce signe, sauf
ce qui se télécharge avec son avancement, dont la démo : le logo animé et sa barre.

**Le compteur des postes.** La ligne `<!--COMPTEUR-->` d'`index.html` est la place du nombre de postes qui se sont
servis du logiciel dans les trente derniers jours : le déploiement le demande au serveur du filet (`GET /compte`) et
y écrit « PuppetPaie est utilisé par N employeurs. » (Léandre, 26/11/2026 : sur trente jours, ce sont les
utilisateurs actifs). Le filet injoignable, ou aucun poste, la ligne s'efface : on n'écrit pas un
chiffre qu'on n'a pas lu. La politique de sécurité interdit à la page d'aller le chercher elle-même.

**Les conventions prises en charge.** La ligne `<!--CONVENTIONS-->` d'`index.html` est la place du tableau des
conventions (le titre de sa section et sa liste). Personne ne l'écrit : à chaque « Publier », le logiciel publié le
fabrique depuis sa route `conventions-prises` (`moteur maj --conventions-accueil`) et la Release le joint sous le nom
`conventions-accueil.html` ; le déploiement le prend dans la dernière Release et le pose à la place de la ligne, sans
script. L'accueil dit ainsi ce que la dernière version publiée prend en charge. Si la Release ne le porte pas, le
déploiement reprend le tableau déjà en ligne. La liste des conventions se déclare dans
`logiciel/donnees/conventions-visees.json` ; une convention est cochée quand le logiciel envoie son texte. Cette marque
ne s'écrit nulle part ailleurs dans la page : le déploiement remplace toute ligne qui la porte.

Ce `LISEZ-MOI.md` n'est pas mis en ligne.

## Ce que le site admet

La politique de sécurité de puppetpaie.fr (`ueueue-site`, `infra/nginx.conf`) : `default-src 'none'`,
`script-src 'self'`, `style-src 'unsafe-inline'`, `font-src 'self'`, `img-src 'self'`, `form-action 'none'`. Donc :

- le style est dans la page (`<style>`), jamais dans une feuille à part ;
- un script est un fichier du site, jamais en ligne ;
- aucune requête (`fetch`), aucune ressource d'un autre domaine, aucun formulaire envoyé ;
- les polices et les favicons communs se prennent sous `/assets/`, que le serveur sert depuis le site de la compagnie.

Rien n'est gardé en cache (`expires -1`) : un fichier changé ici est servi dès le déploiement suivant.
