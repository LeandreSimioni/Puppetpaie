# La page d'une convention collective

`https://puppetpaie.fr/convention/?idcc=<IDCC>[&article=<KALIARTI>][&passage=<texte>]` montre le texte d'une convention
collective tel que le logiciel le montre : le plan à gauche, l'article ouvert au centre, le passage surligné. Les
paramètres de l'adresse sont la charge de la route `convention` : la page passe ceux que la fiche de la route déclare
(lus au catalogue du moteur, la route `routes` ; la page n'en écrit aucun), un autre (`?fbclid=…`, qu'un réseau social
ajoute) ne part pas. Une adresse sans convention (`/convention/`, le lien de la page « Premier employeur ») montre celles que
le logiciel vise (la route `conventions-prises`), et on choisit la sienne. L'adresse qu'un lien du logiciel porte (`/convention?…`) ouvre ici la même page.

La page ne décide rien et n'écrit aucune adresse : elle démarre le moteur de la démo dans un worker (`/demo/moteur.js`,
comme `/droits/`), ouvre la compagnie fictive de la démo (la route `compagnies` ; si sa tuile dit `a_telecharger`, la route
`fictives-telecharger`, relue jusqu'à `fini`, la pose ; puis le geste `choisir`) et demande la
route `convention`. La route rend toujours `servi` : l'adresse où GitHub le sert, au tag de la version de la démo
(`routes::convention::adresse_servie`, la même que le logiciel prend à son ouverture : `conventions/LISEZ-MOI.md`), le
dossier et le nom où il se pose. À la première ouverture de chaque convention dans l'onglet, la page le télécharge, le
pose (le message `poser` du worker), à la place de celui que la fictive porterait, et redemande la route : elle montre
toujours le texte servi à la version publiée qu'elle fait tourner. Le logiciel ne lit pas `servi`. Le dessin est celui du logiciel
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
