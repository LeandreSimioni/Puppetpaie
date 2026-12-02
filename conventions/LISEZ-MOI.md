# Le texte des conventions collectives, servi par GitHub

Un fichier par convention suivie, `<IDCC>.json` : le texte de la convention tel que la base KALI de la DILA le livre
(le plan, et chaque article en blocs, ceux en vigueur et ceux qui l'ont été dans les douze mois avant sa fabrication),
dans la forme que la compagnie garde (`droit::texte_de_convention::TexteDeLaConvention`). Ce dossier est hors de
`logiciel/` : il ne part pas avec la mise à jour.

## Qui le prend

GitHub le sert brut, depuis `main`, à l'adresse
`https://raw.githubusercontent.com/LeandreSimioni/PuppetPaie/main/conventions/<IDCC>.json`
(`droit::texte_de_convention::TEXTES_SERVIS`) :

- **le logiciel**, à son ouverture (la route `ouverture`, pas les tours de la veille) et quand la fiche Entreprise change
  de convention, prend le fichier de **sa** convention et le pose dans `config/conventions/<IDCC>.json` de la compagnie
  s'il y manque ou s'il a changé (`routes::convention::tenir_a_jour`). La route `convention` le montre ;
- **la page de puppetpaie.fr** `/convention/` (`atelier/site/convention/`) le prend à la même adresse et le montre par
  la même route, dans le moteur du navigateur.

Un fichier changé ici est servi dès qu'il est sur `main` ; les compagnies le prennent à leur ouverture suivante.

## Comment les refaire

Depuis `atelier/sources` (le réseau de la DILA est nécessaire ; la base entière, 180 Mo, et ses livraisons se lisent
une fois pour toutes les conventions) :

```
atelier/bin/linux/moteur-atelier releve-conventions fichier ../../conventions
```

Sans IDCC, la commande fabrique le fichier de chaque convention que cite `logiciel/donnees/sources.json` (et de celles
mises de côté pour être relevées) ; avec des IDCC (`… fichier ../../conventions 1285 3090`), de celles-là seulement. Une
convention qui ne s'assemble pas n'arrête pas les autres : la commande la nomme et refuse à la fin.
