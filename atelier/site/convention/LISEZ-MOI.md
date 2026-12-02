# La page d'une convention collective

`https://puppetpaie.fr/convention/?idcc=<IDCC>[&article=<KALIARTI>][&passage=<texte>]` montre le texte d'une convention
collective tel que le logiciel le montre : le plan à gauche, l'article ouvert au centre, le passage surligné. Les clés
de l'adresse sont celles de la route `convention` (`droit::texte_de_convention::CLES_DE_L_ADRESSE`) : l'adresse qu'un
lien du logiciel porte (`/convention?…`) ouvre ici la même page.

La page ne décide rien : elle prend le fichier de la convention là où GitHub le sert (`conventions/<IDCC>.json` du
dépôt, `droit::texte_de_convention::TEXTES_SERVIS`, la même adresse que le logiciel prend à son ouverture :
`conventions/LISEZ-MOI.md`), démarre le moteur de la démo dans un worker (`/demo/moteur.js`, comme `/droits/`), ouvre
la compagnie fictive de la démo (la route `compagnies`, puis le geste `choisir`), pose le fichier dans sa
`config/conventions/` (le message `poser` du worker) et demande la route `convention`. Le dessin est celui du logiciel
(`logiciel/interface/js/convention.js`, `convention.html` et `.convention` d'`interface.css`), recopié ici : la page du
site est un programme à part. Un lien du plan ou de l'article redemande la route, sans recharger le moteur ; le lien
Légifrance s'ouvre dans un autre onglet.

## Les fichiers

- `index.html` (le style y est : la politique du site n'admet que les styles en ligne), `convention.js` : la page.

## Ce que le serveur doit servir sous `/convention/`

La politique de `/convention/` : celle du site, plus `'wasm-unsafe-eval'` (le moteur), et `connect-src` pour
télécharger le texte chez GitHub (`https://raw.githubusercontent.com`) et laisser partir les incidents du moteur au
filet. Ni cadre, ni service worker.

```
default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'unsafe-inline'; font-src 'self'; img-src 'self'; connect-src 'self' https://raw.githubusercontent.com https://filet.puppetpaie.fr; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
```

Le cache : comme le site (`expires -1`). Un `add_header` posé dans un `location /convention/` de nginx annule ceux du
`server` : ce bloc redit les en-têtes de sécurité du site, comme ceux de `/demo/` et de `/droits/`.
