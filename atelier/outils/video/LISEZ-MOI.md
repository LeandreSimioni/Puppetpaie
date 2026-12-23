# Les vidéos de PuppetPaie

De courtes vidéos verticales (1080 × 1920) pour Instagram, faites des vrais écrans du logiciel publié.

- `filmer.js` ouvre la démo de la dernière Release (compagnies fictives, rien ne part) : le mois de l'Hôtel de Bourgogne et sa configuration, avec ses
  permanents, les rubriques en gros plan, et un engagement fait au Fil de Fer comme une personne. Il garde chaque écran, avec la place de ce qui s'y clique.
- `photographier-le-site.js` prend les pages de puppetpaie.fr telles qu'elles sont en ligne.
- `films/<nom>.js` est un film : ses phrases, leur durée, et ce que la caméra et la souris font pendant chacune.
- `film.html` est la scène, dans la charte du logiciel (page blanche, Arial, ses bleus et son trait), avec le logo animé.
- `monter.js` rend le `.mp4`, avec le bruit des clics, et les sous-titres en `.srt`.

```bash
# les archives : onglet.wasm.gz, demo.tar.gz, fictive-fil-de-fer.tar.gz et fictive-hotel-de-bourgogne.tar.gz de la dernière Release, dans <archives>
node atelier/outils/video/filmer.js <archives> <images>
node atelier/outils/video/photographier-le-site.js <images>
node atelier/outils/video/monter.js gratuit <images> <sortie.mp4>
```

**Poser une voix** : relever la durée de chaque phrase dite, l'écrire dans un JSON (`{"accroche": 2.9, "presente": 3.4, …}`,
les noms de `PHRASES`), et relancer `monter.js` avec `--durees durees.json --voix voix.m4a` : les images suivent la voix.
**Regarder sans tout rendre** : `--a 3.2,8` ne rend que ces instants.

Une vidéo ne dit que ce que le logiciel fait aujourd'hui ; les conventions qu'elle cite sont celles que
`conventions-prises` donne.
