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
que le texte n'est pas dans le dossier, et l'ouverture suivante le remplace.

## Qui le prend

GitHub le sert brut, depuis `main`, à l'adresse
`https://raw.githubusercontent.com/LeandreSimioni/PuppetPaie/main/conventions/<forme>/<IDCC>.json`
(`droit::texte_de_convention::adresse_servie`, le seul endroit où elle s'écrit) :

- **le logiciel**, à son ouverture (la route `ouverture`, pas les tours de la veille ; une compagnie du monde réel
  seulement, jamais une fictive ni la démo), prend le fichier de **sa** convention et le pose dans
  `config/conventions/<IDCC>.json` de la compagnie s'il y manque ou s'il a changé (`routes::convention::tenir_a_jour`),
  en 30 secondes au plus. Une convention que ce dossier ne sert pas (404) n'a rien à prendre. La route `convention` le
  montre ;
- **la page de puppetpaie.fr** `/convention/` (`atelier/site/convention/`) le prend à l'adresse que la route
  `convention` lui rend (`servi`) et le montre par la même route, dans le moteur du navigateur.

Un fichier changé ici est servi dès qu'il est sur `main` ; les compagnies le prennent à leur ouverture suivante.

## Comment les refaire

Depuis `atelier/sources` (le réseau de la DILA est nécessaire ; la base entière, 180 Mo, et ses livraisons se lisent
une fois pour toutes les conventions) :

```
atelier/bin/linux/moteur-atelier releve-conventions fichier ../../conventions
```

La commande écrit dans `../../conventions/<forme>/`. Sans IDCC, elle fabrique le fichier de chaque convention que cite
`logiciel/donnees/sources.json` (et de celles mises de côté pour être relevées) ; avec des IDCC (`… fichier
../../conventions 1285 3090`), de celles-là seulement. Une convention qui n'est pas suivie, qui ne s'assemble pas ou ne
s'écrit pas n'arrête pas les autres : la commande la nomme et refuse à la fin.
