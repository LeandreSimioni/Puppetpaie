# Code du travail, articles servis par le Code du travail numérique

Les articles L. 7123-2 à L. 7123-12 (les mannequins) ne sont pas dans le relevé LEGI de `../code-du-travail/` et
Légifrance refuse le nuage (HTTP 403). Ils ont été pris le 17/12/2026 sur le Code du travail numérique, service public
du ministère du Travail, qui les sert avec leur identifiant LEGIARTI : `ctn-<article>-20261217.html` est la page telle
que servie par `https://code.travail.gouv.fr/code-du-travail/<article en minuscules>` (par exemple
`https://code.travail.gouv.fr/code-du-travail/l7123-10`), `ctn-<article>-20261217.txt` sa transcription (l'en-tête :
l'article, son LEGIARTI, la date « Mis à jour le » de la page ; puis le texte de l'article, tel qu'il est servi).

## Ce qu'on en lit

- **L7123-2** : ce qu'est l'activité de mannequin (présenter un produit, un service ou un message publicitaire ; poser
  comme modèle). **L7123-3 et L7123-4** : le contrat par lequel on s'assure le concours d'un mannequin est présumé
  être un contrat de travail. **L7123-5** : le contrat d'une agence de mannequins avec chacun de ses mannequins
  « est établi par écrit et comporte la définition précise de son objet ». **L7123-6** : ce qui est payé pour
  l'exploitation de l'enregistrement, quand la présence du mannequin n'est plus requise, n'est pas du salaire.
  **L7123-7** : le salaire minimum en pourcentage de ce que paie l'utilisateur, fixé par accord collectif.
  **L7123-9** : le remboursement des frais avancés par l'agence. **L7123-12** : ce qu'est une agence de mannequins.
- **L7123-10** : « Le salarié lié à l'agence de mannequins par un contrat de travail a droit à une indemnité
  compensatrice de congé payé pour chaque prestation, quelle que soit la durée de celle-ci. Le montant de
  l'indemnité, calculé en fonction de cette durée, ne peut être inférieur au dixième de la rémunération totale due au
  salarié. L'indemnité est versée à la fin de la prestation. » La convention 3252 y renvoie (annexe V, 3.4 : la
  rémunération est « majorée des congés payés conformément à l'article L. 7123-10 »).

## Où le moteur s'en sert

- `logiciel/donnees/contrats-base.json`, la nature `mannequin` : sa note cite L7123-5 (le contrat écrit et son objet).
- L'indemnité de congé payé de L7123-10 : voir la nature `mannequin` (`contrats-base.json`) et ce que la passation du
  lot en dit.

## Empreintes

- `ctn-L7123-10-20261217.html` : `5d14aed0a4fa30025780287dfd463f955244114e5d8094419742fdd06f5f3bf5`
- `ctn-L7123-10-20261217.txt` : `8db48d9628a3472bf0c909531b55936ad8c7b73db534d743eef06219c03bb348`
- `ctn-L7123-12-20261217.html` : `fc565984ec5f1ab8371aa52265aeced30a1e3cfdeedf573e976cc36f96ec33c6`
- `ctn-L7123-12-20261217.txt` : `2275ad60e1b08fe1678acf432d0d78e2131870f437b1eff042fbb8b47a0632cb`
- `ctn-L7123-2-20261217.html` : `c1edeb8b97b86d497693eccf64c8f4d805a6c2d7d5103985148379bc99623422`
- `ctn-L7123-2-20261217.txt` : `452e82d9442ac8025fd7894124f2afdcf26bb4c76b89bd173f36d0ec6244a2d2`
- `ctn-L7123-3-20261217.html` : `10c915371b691d04a8c7c8b249bf77b6ff7c4e69dcf253f7619121d03efdd656`
- `ctn-L7123-3-20261217.txt` : `2be35f99ea1833ce12ec0125291a729c5825ec87848ddc339206f2008024186f`
- `ctn-L7123-4-20261217.html` : `1b161fcb2883ed8f2690d755e75778ea81e9f11314008cb1f0698c20739d4478`
- `ctn-L7123-4-20261217.txt` : `9f0e4bbeaf5b805349fbec26005a641be192c68df3bf43b108d91e7361df329e`
- `ctn-L7123-5-20261217.html` : `8efd4d85870b206e5f9cb821ee130cb2816028e11663bd06e3a31e1cb4f88152`
- `ctn-L7123-5-20261217.txt` : `2a8102ccf29bb551735e37601c41779d6f7bda9f1ceb0bace4291ca48414a024`
- `ctn-L7123-6-20261217.html` : `5a8c8cd94e1a456b8322e38e02eedc94a82668fef7156aa2332b3660d5b410aa`
- `ctn-L7123-6-20261217.txt` : `810699a6f3c422face3c96b92d6d1c77bf4cf61ce9625fd5462f068ba7f70077`
- `ctn-L7123-7-20261217.html` : `ff3cbbae03eac1c5503ff2cfd75eca26fcd41e3aec1fd394f0a2c1ae3048af6a`
- `ctn-L7123-7-20261217.txt` : `9880ab979ff0eae1c5b5895f140230b108466e2f32a2a2a91fdd19231956a231`
- `ctn-L7123-9-20261217.html` : `ffc11d263ebe76a444d7bbd83e33c9faa961e506e40890e2ea12a612f3db480e`
- `ctn-L7123-9-20261217.txt` : `223a6a12c66e5975751d6d4b4ac257de780f028b0f041c02f55ea6ead7db8047`
