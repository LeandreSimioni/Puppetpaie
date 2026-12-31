# Les actualités de net-entreprises.fr (pages déposées)

Capturées depuis le poste par Léandre (`.mht`, Chrome), transcription à côté (le corps de l'article seul, extrait du
HTML ; la page complète reste dans le `.mht`). Nom : `net-entreprises-actualite-<objet>-<date de publication>`.

## `net-entreprises-actualite-naf-2025-en-dsn-janvier-2027-20261008.mht` — « Nouvelle nomenclature NAF à compter de janvier 2027 ! »

URL : `https://www.net-entreprises.fr/nouvelle-nomenclature-naf-a-compter-de-janvier-2027/`, **publié et modifié le
08/10/2026**, capturé le 11/10/2026. Empreinte SHA-256 (16 premiers caractères) : `edf313e615f317b4`, fichier déposé tel quel.

Ce qu'elle dit (transcription, 14 lignes) :
- la **NAF 2025** entre en vigueur en **janvier 2027** (décret n° 2025-736 du 31/07/2025) ;
- « Par simplification, **le code NAF n'est plus à renseigner en DSN** » : en P27V01, suppression de `S21.G00.06.003`
  (APEN) et `S21.G00.11.002` (APET) ; le système DSN les récupère lui-même pour les partenaires ;
- bloc 85 (lieu de travail) : plus de code APE si le lieu est SIRETisé ; sinon, « continuer à le renseigner dès janvier
  2027 avec la nouvelle codification NAF » ;
- **bascule** : « A compter de la mise en production DSN de janvier 2027, il est prévu que la nomenclature NAF 2025
  s'applique quelle que soit la version de norme (P27 et P26). »

Ce que ça confirme et ce que ça change :
- **V4a** a déjà retiré `06.003` et `11.002` des DSN P27V01 (`logiciel/donnees/norme-dsn-base.json`, relevé sur le
  cahier 2027.1.1) : la page le dit en clair, c'est sa source de doctrine.
- **D1** (la règle de bascule, `prive/journal/archives/2026-10-08-lots/norme/corrections/A-RECUPERER-ET-A-TRANCHER.md`) : le **schéma « Pour
  résumer »** (image de la page, transcrit dans le `.txt` depuis la capture de Léandre, 11/10/2026) dessine janvier
  2027 coupé par la **« MEP P27 »** (mise en production) : avant elle, **seule la norme P26** se déclare, en NAF 2008 ;
  après elle, **P26 et P27 sont toutes deux déclarables**, en NAF 2025, P26 avec `06.003`/`11.002`/`85.002`, P27 sans
  `06.003` ni `11.002`. Ce qu'on en tient : **une DSN P26V01 se dépose encore en janvier 2027 après la mise en
  production** ; la DSN de décembre 2026 déposée en janvier 2027 peut donc partir en P26V01, et en P27V01 après la MEP.
  Ce que la page ne dit pas : le jour de la MEP, et jusqu'à quand P26V01 reste accepté au-delà de janvier (le schéma
  s'arrête au 31/01/2027). Une DSN P26V01 déposée après la MEP écrit `06.003`/`11.002` **en NAF 2025** (le moteur
  écrit le code de la fiche entreprise tel quel : c'est la fiche qu'il faudra mettre à jour).
- **Hors DSN, le code NAF reste imprimé** : sur le bulletin (`paie/src/bulletin.rs`, `naf` de la fiche entreprise),
  le contrat (`avenant.rs`, `cachet.rs`), l'amorçage (`amorcage.rs`, `11.002` selon l'usage). Au 01/01/2027, la fiche
  entreprise de chaque compagnie passe en NAF 2025 : **le code 90.01Z de la compagnie du poste a-t-il un nouveau
  code ?** La table de passage NAF 2008 → NAF 2025 (INSEE) n'est pas déposée ; la table NAF du fichier des
  nomenclatures (`../dsn-nomenclatures/`, 732 lignes, non transcrite) est à confronter.

Le **décret n° 2025-736 du 31/07/2025** (JORF) est déposé depuis le 11/10/2026 (page Légifrance capturée par Léandre,
`../insee-naf-2025/legifrance-decret-2025-736-naf-2025-20250731.{mht,txt}` ; le 13/10/2026 (lot T1), le JORF du 01/08/2025 de
l'open data DILA, `JORFTEXT000052019213`, art. 1 à 7 + annexe, confirme les articles 1er et 2 : NAF 2025 approuvée, en vigueur le
01/01/2027). La structure
NAF 2025 et la table de correspondance de l'INSEE sont déposées (11/10/2026) : `../insee-naf-2025/` (`90.01Z` →
`90.20Y` ou `90.39G`, selon l'INSEE).

Où le moteur s'en sert : nulle part dans une déclaration depuis le 16/12/2026 (ticket #937). L'actualité dit « Il
convient néanmoins de s'assurer que le code NAF soit modifié en adéquation avec cette nouvelle nomenclature » : c'est
la fiche Employeur qui le demande (`declarations/src/naf.rs`, `a_changer`, à partir de décembre 2026, avec le lien vers
`https://sirene.gouv.fr/`, `../insee-naf-2025/`). Aucun fichier DSN ne refuse un code NAF rév. 2 : la norme P27V01 ne
porte plus le code APE (S21.G00.06.003 et S21.G00.11.002 retirés des usages), et le logiciel n'écrit pas le bloc
S21.G00.85. Ce que l'actualité dit d'un fichier P26V01 déposé après la mise en production (« la nomenclature NAF 2025
s'applique quelle que soit la version de norme ») n'est pas contrôlé : la date de la mise en production n'est pas
publiée, et la DSN de décembre 2026 écrit le code que la fiche porte au 31/12/2026.

## `net-entreprises-actualite-ouverture-norme-2026-20260107.html` et `…-2025-20250106.html` — l'ouverture d'une norme en production

URL : `https://www.net-entreprises.fr/dsn-ouverture-de-la-norme-2026-1-a-compter-du-21-01-2026/` (publié le 07/01/2026) et
`https://www.net-entreprises.fr/dsn-ouverture-de-la-norme-2025-1-a-compter-du-22-01-2025/` (publié le 06/01/2025), relevées le
26/12/2026 ; le corps de l'article dans le `.txt`.

Ce qu'elles disent : une norme ne se dépose en production que vers le **20 janvier** (« à compter du 21 janvier 2026 », « à compter
du 22 janvier 2025 »). La page de l'année 2027 n'est pas publiée au 26/12/2026. Avec le schéma de l'actualité du 08/10/2026
(ci-dessus : avant la « MEP P27 », la norme P26 seule ; après, P26 et P27 toutes deux, jusqu'au 31/01/2027), c'est ce qui fonde la
version d'un signalement de janvier 2027. Où le moteur s'en sert : `logiciel/donnees/norme-dsn-base.json`, `signalements`.

## `net-entreprises-actualite-bareme-ras-non-residents-2026-20260311.html` — le barème de la retenue à la source des non-résidents de 2026

Où le moteur s'en sert : `retenue_des_non_residents` de `logiciel/donnees/vocabulaire.json`, le tarif de 2026, que la loi relève
ensuite chaque année (CGI 182 A, IV ; `droit/src/grammaire/mesures/relevements.rs`).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `net-entreprises-actualite-bareme-ras-non-residents-2026-20260311.html` : `c8c801250eec006aac04dff9523fcceae687b09f6706c5b41e3bd18899d59004`
- `net-entreprises-actualite-bareme-ras-non-residents-2026-20260311.txt` : `596e68218aa6b94a2c7f1265615858b23ed3f088014b86361300f72949f0031d`
- `net-entreprises-actualite-naf-2025-en-dsn-janvier-2027-20261008.mht` : `edf313e615f317b4b4890f99f357fb92b99ab79a49bdd76af58b57bfcac6244c`
- `net-entreprises-actualite-naf-2025-en-dsn-janvier-2027-20261008.txt` : `f9d2bb74cc09ed3838ddf67ed75cd0c89967234ff5d01837d6d41aaebb9518e8`
- `net-entreprises-actualite-ouverture-norme-2025-20250106.html` : `6f2fe17d61ad21585273c30a74ead546afe2581a4a4fc95400d4537e270d3337`
- `net-entreprises-actualite-ouverture-norme-2025-20250106.txt` : `c0b0134a577589ad8232c939f7aa7c1ceea3a5decaa402f89807ca665e444d80`
- `net-entreprises-actualite-ouverture-norme-2026-20260107.html` : `9aaf15ae3f9711d737a45193aed6e12b3dde260ff6b1c6f1f9294d6802dc9b49`
- `net-entreprises-actualite-ouverture-norme-2026-20260107.txt` : `c31a00ab0138d888d214216779a8446368d098dc0a0c80d00ec7a642d2bd24c3`
