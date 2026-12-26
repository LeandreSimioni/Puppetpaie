# CCN du spectacle vivant privé (IDCC 3090) : l'avenant de salaires du 23 juillet 2026 et son extension

Relevé le 2026-12-26 dans les données ouvertes de la DILA, chaque fichier tel que l'archive le livre (octet pour octet) :

| fichiers | archive (données ouvertes DILA) |
|---|---|
| `kali-3090-avenant-salaires-2026-texte-KALITEXT000055221771-version-20261210.xml` : l'avenant (version) | https://echanges.dila.gouv.fr/OPENDATA/KALI/KALI_20261210-221953.tar.gz |
| `jorf-3090-arrete-extension-*-20261124.xml` : l'arrêté du 23 novembre 2026 (JORFTEXT000055129965) et son article 1er (JORFARTI000055129969) | https://echanges.dila.gouv.fr/OPENDATA/JORF/JORF_20261124-002557.tar.gz |
| `bocc-2026-42-avenant-3090-salaires-2026.pdf` : l'avenant au Bulletin officiel des conventions collectives n° 2026/42 (brochure 3372, NOR ASET2650916M) | https://echanges.dila.gouv.fr/OPENDATA/BOCC/FluxAnneeCourante/CCO20260042.complet.taz |

`bocc-2026-42-avenant-3090-salaires-2026.txt` est le texte du PDF (`pdftotext -layout`). Les articles de l'avenant se
lisent dans le texte de la convention que le logiciel envoie (`conventions/2/3090.json`, KALITEXT000055221771).

## Ce qu'on en lit

- L'avenant est **étendu, sans réserve** : arrêté du 23 novembre 2026, NOR TRST2629418A, JORF n° 0274 du 24 novembre
  2026. Il s'applique **au 01/09/2026** pour les adhérentes de ses signataires (SMA, FSICPA, Ekhoscènes ;
  C. trav. L2262-1), et **au 24/11/2026** pour toute compagnie de la convention.
- L'indemnité de déplacement : 18,12 € chaque repas principal, 71,33 € chambre et petit déjeuner.
- **Une rangée que la base KALI a perdue** : à l'annexe 2, les musiciens dans une salle de 300 places au plus. Le
  Bulletin officiel la porte (p. 85-86 : 122,25 €, 106,59 €, 2 022,72 €) : c'est lui que cite la donnée. Ailleurs, les
  deux textes concordent.

## Où le moteur s'en sert

- `logiciel/donnees/minima-conventionnels.json`, `3090.accords` : chaque montant de la grille de 2026, à côté de celui de
  l'avenant de 2025 ; la grille se choisit par la date et l'adhésion (`droit::minima::grille_au`).
- `logiciel/donnees/bareme.json` (depuis le 2026-01-01), `par_convention."3090".bareme.tarifs_conventionnels` : `repas` et
  `nuitee`, listes datées dont la valeur de 2026 porte `accord` (`droit::minima::lie_depuis`).
- `logiciel/donnees/sources.json`, source `kali-3090-avenant-salaires-20260723`.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `bocc-2026-42-avenant-3090-salaires-2026.pdf` : `a9ed3e2e0c5cbae2303a1e0c8eb01fbdb22e2d98eb47399e7bd92e5329bf92f4`
- `bocc-2026-42-avenant-3090-salaires-2026.txt` : `d8ffd4cab3195dd1535e705a6ae9a466b2fbf335193a58dce6a29c58773f00d7`
- `jorf-3090-arrete-extension-JORFTEXT000055129965-20261124.xml` : `4e0cac2210f6d100d04d388641055708e83b8da745eb89e05e527847b7dc7761`
- `jorf-3090-arrete-extension-art1-JORFARTI000055129969-20261124.xml` : `fca6cee224acefd7ec9b96d116882df2ba8980ffe20c82cf71affcf02d095fa4`
- `kali-3090-avenant-salaires-2026-texte-KALITEXT000055221771-version-20261210.xml` : `c7e6a006988ae0d8251f4099ec522932105a78d11d00dfa47ba37c67a2dd686b`
