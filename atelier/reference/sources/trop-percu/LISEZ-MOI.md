# Le trop-perçu d'un salarié : combien se retient sur la paie suivante

Relevé le **22/12/2026** pour #814. Une paie corrigée à la baisse après son versement laisse un trop-perçu : la compagnie
peut-elle le retenir sur une paie suivante, et de combien ?

## Les fichiers

| fichier | ce que c'est | d'où |
|---|---|---|
| `dila-cass-soc-20111103-10-16660-20261222.xml` | Cass. soc., 3 novembre 2011, n° 10-16.660, publié au bulletin | `JURITEXT000024763696`, données ouvertes de la DILA (base CASS, `https://echanges.dila.gouv.fr/OPENDATA/CASS/`) |
| `dila-cass-soc-20171019-16-11617-20261222.xml` | Cass. soc., 19 octobre 2017, n° 16-11.617, publié au bulletin | `JURITEXT000035851563`, même base |
| `dila-cass-soc-20000321-99-40003-20261222.xml` | Cass. soc., 21 mars 2000, n° 99-40.003, publié au bulletin | `JURITEXT000007042710`, même base |
| `dila-cass-civ2-20061109-05-14535-20261222.xml` | Cass. 2e civ., 9 novembre 2006, n° 05-14.535, publié au bulletin | `JURITEXT000007055890`, même base |
| `code-du-travail-retenues-et-saisie-20261222.txt` | transcription des articles L3243-3, L3245-1, L3251-1 à L3251-4, L3252-1, -2, -3, -5 et R3252-1 à R3252-5 | `https://code.travail.gouv.fr/code-du-travail/<article>`, une page par article, son adresse au-dessus de chacun |
| `jorf-decret-2026-220-rsa-20260331.pdf`, `.txt` | le décret n° 2026-220 du 30 mars 2026, tel que publié, et sa transcription : le RSA d'une personne seule, 651,69 € (relevé par Léandre) | `https://www.legifrance.gouv.fr/eli/decret/2026/3/30/2026-220/jo/texte` |
| `service-public-saisie-sur-salaire-20260401.pdf`, `.txt` | la fiche « Saisie sur salaire » de Service Public, vérifiée le 1er avril 2026, et sa transcription (relevée par Léandre le 31/12/2026) | `https://www.service-public.gouv.fr/particuliers/vosdroits/F115` |

## Ce qu'on en lit

- **Une avance se retient par dixièmes** (L3251-3) : « retenues successives ne dépassant pas le dixième du montant des
  salaires exigibles ». Le trop-perçu d'une régularisation annuelle, sous un salaire lissé, « s'analyse en une avance en
  espèces » et suit ce dixième (Cass. 2011).
- **Une somme versée à tort n'est pas une avance** : « la compensation peut s'opérer dans la limite de la fraction
  saisissable du salaire en application de l'article L. 3252-2 » (Cass. 2017, sur une décision de justice infirmée). La
  même limite vaut pour toute dette du salarié envers l'employeur (Cass. 2000 et 2006).
- **La fraction saisissable** se compte sur le net après cotisations et prélèvement à la source, sans les
  remboursements de frais (L3252-3), par tranches relevées chaque année (R3252-2, R3252-4), augmentées par
  personne à charge (R3252-3), et laisse toujours au salarié le montant du RSA d'une personne seule (L3252-3, alinéa 2). Ces
  tranches sont celles d'une année : Service Public donne les mêmes pour un mois (373,33 €, 145,00 € par personne à charge), le
  douzième de celles de la loi (4 480 €, 1 740 €).
- **La demande se prescrit par trois ans** (L3245-1).
- L3251-4 interdit aux entreprises de spectacle les retenues « à l'occasion de l'exercice normal de leur travail ».
  **Inférence** : il vise des frais mis à la charge du salarié, non la restitution d'une somme qui ne lui était pas due ; aucun
  des quatre arrêts ne le cite.

**Ce que les textes ne tranchent pas** : l'erreur de paie ordinaire est-elle une avance (2011) ou un indu (2017) ? Retenir
la plus petite des deux limites les respecte toutes les deux (décision D12 de l'éditeur).

**La DSN n'en dit rien** : le net versé se calcule depuis la rémunération nette fiscale (S21.G00.50.004,
`atelier/reference/norme-dsn/texte/bloc-S21.G00.50.txt`), et une retenue sur le net à payer n'y entre pas.

**La somme toujours laissée** est le RSA d'une personne seule : 651,69 € depuis le 1er avril 2026 (décret n° 2026-220, art. 1er).
Mayotte en est exclue (art. 2) : son montant n'est pas déposé.
Le barème se révise chaque 1er janvier (R3252-4), le RSA chaque 1er avril : passé leur date, le moteur garde la dernière limite
et le dit (décision D18), tant que le nouveau texte n'est pas déposé.

**Où le moteur s'en sert** : `logiciel/donnees/trop-percu-base.json` cite les textes du barème, de la somme laissée et du dixième,
que la grammaire lit (`droit/src/grammaire/mesures/trop_percu.rs`) ;
`atelier/sources/droit/src/trop_percu.rs` en fait la limite d'une paie : au-delà, la rubrique « Trop-perçu retenu » avertit et cite ses textes, sans rien refuser
(`atelier/sources/engagement/src/trop_percu.rs`). Chaque paie se juge seule, sur son net : plusieurs petits contrats d'un
même mois retiennent donc moins que ne le permettrait leur total (inférence, au profit du salarié). Le logiciel
ne connaît pas les personnes à charge, qui baissent la part saisissable « sur justification présentée par l'intéressé »
(R3252-3) : la carte dit le montant à ne pas dépasser selon leur nombre.

**Le barème de 2027** : R3252-2 et R3252-3 dans leur version du 01/01/2027 (`../code-du-travail/xml-versions/`), et le décret
qui les change (`../decret-2026-1240-saisies-2027/`).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `code-du-travail-retenues-et-saisie-20261222.txt` : `62ce7afe4da286d973bd9aa6a45960f95b5bb3f7b1fbd0a185530c2b6c077b1a`
- `dila-cass-civ2-20061109-05-14535-20261222.xml` : `45481d5cbfbd0f029a2479305021dfba51e924429ff7f6dacd789af369424f0e`
- `dila-cass-soc-20000321-99-40003-20261222.xml` : `df8caeed283a57c99d6e67214fa034b2572fc465ccd24f3e51dc00875c44769c`
- `dila-cass-soc-20111103-10-16660-20261222.xml` : `3477d4c3039c21487cf8d7a93b80571276870a5e84ebcf999ce1bcadd7fecd7f`
- `dila-cass-soc-20171019-16-11617-20261222.xml` : `a189e68ffa7f87d6f4f45dbf6ec5e067ddf60f04de9ccf644ff819b50eb63537`
- `jorf-decret-2026-220-rsa-20260331.pdf` : `78dddd967556f5a5d101305ecd1f3f520f0509cb732391f06d5a38e49be073d6`
- `jorf-decret-2026-220-rsa-20260331.txt` : `6b4b6c021ccedc6f1e37dc8c741ac882ab30e51ff722992657a988b2eec8e301`
- `service-public-saisie-sur-salaire-20260401.pdf` : `70f59070623981512e51c779fe6f294e1f0b4e69e7505ddbe34ee284ebe8eef6`
- `service-public-saisie-sur-salaire-20260401.txt` : `fea04eb668494959070ce59243eefd16e37f8df4d6d32c8bb9ace5bf8b2862b6`
