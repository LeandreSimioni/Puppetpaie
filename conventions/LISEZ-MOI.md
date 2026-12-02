# Le texte des conventions collectives, servi par GitHub

Un fichier par convention suivie, `<forme>/<IDCC>.json` : le texte de la convention tel que la base KALI de la DILA le
livre (le plan, et chaque article en blocs, ceux en vigueur et ceux qui l'ont été dans les douze mois avant sa
fabrication), dans la forme que la compagnie garde (`droit::texte_de_convention::TexteDeLaConvention`). Ce dossier est
hors de `logiciel/` : il ne part pas avec la mise à jour.

## La forme est dans l'adresse

`<forme>` est le numéro de la forme du fichier (`droit::texte_de_convention::FORME_SERVIE`, aujourd'hui `1`). Une
installation lit le fichier dans la forme de sa version, en strict. Quand `TexteDeLaConvention` change (une clé de plus,
une clé retirée, un type autre), `FORME_SERVIE` prend le numéro suivant et les fichiers s'écrivent dans un dossier neuf
(`2/`) ; **l'ancien dossier reste tel quel** : les installations qui ne sont pas à jour continuent d'y prendre leur
texte. Une installation à jour qui garde un fichier d'une ancienne forme ne le lit plus : la route `convention` répond
que le texte ne se lit pas dans cette version, et l'ouverture suivante d'une compagnie du monde réel le remplace.

## Qui le prend

GitHub le sert brut, depuis `main`, à l'adresse
`https://raw.githubusercontent.com/LeandreSimioni/PuppetPaie/main/conventions/<forme>/<IDCC>.json`
(`droit::texte_de_convention::adresse_servie`, le seul endroit où elle s'écrit) :

- **le logiciel**, à son ouverture (la route `ouverture`, pas les tours de la veille ; une compagnie du monde réel
  seulement, jamais une fictive ni la démo), prend le fichier de **sa** convention et le pose dans
  `config/conventions/<IDCC>.json` de la compagnie s'il y manque ou s'il a changé (`routes::convention::tenir_a_jour`),
  sans attendre plus que `routes::convention::DUREE_DU_TEXTE_SERVI`. Une convention que ce dossier ne sert pas (404)
  n'a rien à prendre ; une panne du réseau (tout autre statut, un corps qui n'est pas du JSON) se dit avec ce qui n'a
  pas répondu ; seul un JSON reçu qui n'est pas le texte de cette convention fait un incident, et ne remplace rien. La
  route `convention` le montre ;
- **la page de puppetpaie.fr** `/convention/` (`atelier/site/convention/`) le prend à l'adresse que la route
  `convention` lui rend toujours (`servi`), à la première ouverture de chaque convention dans l'onglet, et le montre par
  la même route, dans le moteur du navigateur : elle montre toujours le texte servi sur `main`.

Un fichier changé ici est servi dès qu'il est sur `main` ; les compagnies le prennent à leur ouverture suivante.

**Les fictives livrées** (le Fil de Fer, l'Hôtel de Bourgogne, et la démo, qui prend le Fil de Fer) ne vont pas au
réseau : leur livraison (`routes::scenario::livrer`, que « Publier » appelle) prend ici, dans le dépôt, le fichier de la
convention que dit leur fiche Entreprise et le pose dans leur `config/conventions/<IDCC>.json`. Le fichier manque : la
livraison refuse en le nommant.

## Comment les refaire

**Chaque semaine, tout seul** : le flux « Conventions » (`.github/workflows/conventions.yml`, le dimanche à 3 h 17 UTC,
ou à la main depuis l'onglet Actions) tient l'entrepôt KALI à jour (`releve-conventions mettre-a-jour`, puis
`empreintes`), refait le fichier de chaque convention suivie, et, si un texte a changé, pousse la branche fixe
`conventions` (à la place de la précédente) et met à jour sa PR en brouillon vers `main`, ou l'ouvre, en nommant les
conventions changées. Rien de changé : pas de PR. Une PR ouverte par le jeton de GitHub ne lance pas « Tests » : son
texte dit comment le lancer à la main.

**Un fichier ne change que si son texte change** : la commande laisse tel quel le fichier qui dit déjà la même chose
(la même convention, le même titre, le même plan, article par article) ; `source`, `fabrique_le` et `depuis` disent
alors le jour où il a changé pour la dernière fois. Le texte change quand la DILA livre un article ou un texte neuf,
modifié ou abrogé, et quand un article fini sort de la période gardée (douze mois après sa fin) : il quitte le fichier
au premier passage qui suit.

**À la main**, depuis `atelier/sources` (le réseau de la DILA est nécessaire ; la base entière, 180 Mo, et ses
livraisons se lisent une fois pour toutes les conventions) :

```
atelier/bin/linux/moteur-atelier releve-conventions fichier ../../conventions
```

La commande écrit dans `../../conventions/<forme>/`. Sans IDCC, elle fabrique le fichier de chaque convention que cite
`logiciel/donnees/sources.json` (et de celles mises de côté pour être relevées) ; avec des IDCC (`… fichier
../../conventions 1285 3090`), de celles-là seulement. Une convention qui n'est pas suivie, qui ne s'assemble pas ou ne
s'écrit pas n'arrête pas les autres : la commande la nomme et refuse à la fin.
