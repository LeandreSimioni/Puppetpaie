# Les indemnités journalières de maladie et de maternité des intermittents (professions à caractère saisonnier ou discontinu)

Déposé le 27/11/2026, apporté par Léandre, pour le ticket 728 du privé (estimer l'indemnité journalière de maternité
d'une intermittente, sur la page publique des droits, ticket 724) et le ticket 727 (la maternité dans le calcul des
507 heures).

**Où le moteur s'en sert** (ticket 728) : `logiciel/donnees/maternite-intermittents.json`, lu par
`droit::maternite` (`atelier/sources/droit/src/maternite.rs`), que la route `droits-des-pieces` dit sous
« Mes indemnités maladie ou maternité ». Ce fichier cite `legi-css-20261204.md` (R. 313-3, 1°, a et b ; R. 313-7, a et b ;
L. 331-3), l'arrêté du 4 mai 2017 (art. 1, a et f), la circulaire de 2017 (16 heures par cachet ; le diviseur « par
mesure de commodité »), la page du SNAM-CGT (D = 365 – JIPE – JISS), l'arrêté du 22 décembre 1955 (le minimum), la page
d'Ameli sur les pensions d'invalidité (338,31 € par mois en 2026) et celle sur le congé de paternité (le maximum de
104,02 €) ; R. 323-4, 3°, et R. 331-5 dans `../code-de-la-securite-sociale/articles-20261203.md`. Le taux forfaitaire de
21 % (arrêté du 28 mars 2013) se lit dans `permanents-base.json`, qui cite déjà l'arrêté (`../arrete-2013-taux-forfaitaire-r331-5/`).
Les lectures retenues, et ce que le calcul ne fait pas :

- Point 1 (le diviseur) : 365 moins les jours payés par France Travail (une case de la page) et les jours de congé
  maternité, paternité ou d'adoption saisis dans les arrêts et congés. Les jours d'une maladie, d'une affection de
  longue durée ou d'un accident du travail ne s'en retirent pas : leurs jours indemnisés ne se lisent pas de leurs dates
  (le délai de carence) ; la page dit que l'indemnité peut alors être un peu plus haute.
- Point 2 (le plafond) : chaque paie au plafond mensuel en vigueur le dernier jour du mois qui précède le congé ; au
  plus douze plafonds diminués de 21 % sur 365 jours par jour (le maximum d'Ameli). Avant ou après la reconstitution :
  non tranché ; le calcul plafonne avant de diviser.
- Point 3 : l'arrêté de 2017 compte les cachets (9, 36) ; les heures comptent chaque cachet pour 16 heures (circulaire).
- Point 4 : la période des 9 cachets est celle de R. 313-3, 1°, b (trois mois civils ou 90 jours).
- Point 5 : les six mois d'affiliation ne se lisent pas des paies ; la page dit qu'ils sont exigés.
- Les jours assimilés de R. 313-8 ne se comptent pas (ceux d'un maintien de droits, L. 161-8 et L. 311-5, en sont
  exclus, et rien ne dit lesquels le sont) ; les congés payés de la caisse des Congés Spectacles non plus (ils ne sont
  pas sur les bulletins) ; le minimum porté aux 4/3 avec trois enfants à charge non plus (la page le dit).
- Inférences : une paie compte dans le mois de sa fin ; la condition de montant compare le brut au salaire de référence
  (des cotisations aux mêmes taux) ; le salaire journalier moyen du trimestre civil précédent se compte sur ses jours de
  calendrier.

## La maladie

**Où le moteur s'en sert** (ticket 843, 26/12/2026) : `droit::maladie` (`atelier/sources/droit/src/maladie.rs`), que la même
route dit dans le même bloc. L'ouverture du droit, les douze mois et le diviseur sont ceux de la maternité (R. 313-3, 1°,
R. 313-7 et R. 323-4, 3°, valent pour les deux ; la circulaire de 2017, annexe 1, I, II et IV, traite les deux ensemble).
Le reste se lit dans `../code-de-la-securite-sociale/xml/`, en vigueur au 26/12/2026 : R. 323-1 (le quatrième jour, 360
indemnités sur trois ans), R. 323-4, al. 5 (chaque mois au plus 1,4 SMIC ; la circulaire dit encore 1,8, l'ancien plafond),
R. 323-5 (la moitié), R. 323-9 (au plus 1/730 du plafond annuel), R. 313-3, 2° (les conditions de l'année au-delà du
sixième mois), L. 136-8 (la CSG). Les lectures retenues, et ce que le calcul ne fait pas :

- Le plafond de 1,4 SMIC se compte sur le total du mois, tous employeurs ensemble (« calculé pour un mois sur l'ensemble
  des revenus »).
- Un arrêt pendant un contrat se compte comme une maladie, et la page le dit : la saisie ne dit pas sa cause. Un accident
  du travail (R. 433-1 et suivants), une paternité et une adoption ne se calculent pas.
- Ne se comptent pas, et la page ne le dit pas : le minimum de l'arrêté du 22 décembre 1955, qui ne vaut pour une maladie
  qu'après le sixième mois ; les indemnités déjà reçues sur les trois ans ; la fin d'une affection de longue durée (trois
  ans, ou un an quand la participation de l'assuré n'est pas supprimée, R. 323-1, 2°) ; les douze mois d'affiliation exigés
  au-delà du sixième mois.
- Une paie qui couvre plusieurs mois se range au mois de sa fin, et n'y compte qu'un plafond : à une compagnie du spectacle,
  une paie est d'un mois.
- Le maintien des droits de qui est indemnisé par France Travail (L. 311-5) ne se lit pas des paies : quand elles n'ouvrent
  pas le droit, la page renvoie à la caisse.

## Les fichiers

| Fichier | Ce que c'est | Provenance |
|---|---|---|
| `dss-circulaire-2017-126-prestations-saisonniers-discontinus-20170419` (.pdf, .txt) | Circulaire interministérielle n° DSS/2A/5B/2017/126 du 19 avril 2017 « précisant certaines règles applicables aux prestations en espèces servies au titre de la maladie et de la maternité aux personnes exerçant une profession à caractère saisonnier ou discontinu » (NOR AFSS1711508C, date d'application 1er juin 2017, publiée au BO). Transcription `pdftotext -layout`. | Le PDF apporté par Léandre s'appelle `cir_42175.pdf`, le nom des circulaires de circulaire.legifrance.gouv.fr ; **inférence** : `https://circulaire.legifrance.gouv.fr/pdf/2017/04/cir_42175.pdf` (non relevé depuis le conteneur). |
| `snam-cgt-conge-maternite-paternite-20261127.txt` | « Le congé maternité et paternité », page du SNAM-CGT (syndicat national des artistes musiciens) : les conditions (9 cachets sur un trimestre civil, 36 sur quatre), le calcul de l'indemnité (12 mois civils, plafond mensuel de la Sécurité sociale, abattement de 21 %, diviseur 365 − jours indemnisés par France Travail − jours indemnisés par la Sécurité sociale), un exemple chiffré, et l'incidence sur les droits de l'annexe 10. Transcription `pdftotext -layout` d'une impression de la page faite le 27/11/2026. | Document d'un organisme privé : l'original (PDF) est dans `reference-privee/ij-maternite-intermittents/` du privé. URL de la page : **à relever** (l'impression ne la porte pas). |

| `ameli-conge-paternite-accueil-enfant-ij-20260601` (.pdf, .txt) | « Paternité et accueil de l'enfant : vos indemnités journalières », ameli.fr (Assurance maladie), article daté du 01/06/2026 : conditions (6 mois d'affiliation ; 150 h sur 3 mois civils ou 90 jours, ou 1 015 SMIC horaires sur 6 mois ; en activité saisonnière ou discontinue 600 h ou 2 030 SMIC horaires sur l'année) ; pour l'intermittent, « un cachet équivaut à 16 heures de travail » ; gain journalier de base sur 3 mois (12 en activité discontinue) dans la limite du plafond mensuel (4 005 € au 01/01/2026), abattement forfaitaire de 21 %, maximum 104,02 € par jour au 01/01/2026 ; CSG 6,2 %, CRDS 0,5 %. Transcription `pdftotext -layout` d'une impression faite le 27/11/2026. | Apporté par Léandre le 27/11/2026 ; **inférence** sur l'URL (celle que la page du SNAM-CGT donne pour ce sujet) : `https://www.ameli.fr/assure/remboursements/indemnites-journalieres/conge-paternite-accueil-enfant`. |

Déposés le 28/12/2026, le site signalé par Léandre (le collectif Les Matermittentes ; la page servie, son texte seul) :

| Fichier | Ce que c'est | Provenance |
|---|---|---|
| `matermittentes-erreurs-cpam-20261228.txt` | « Que faire en cas d'erreur ? » : recopie la circulaire DGR n° 21/94, p. 20 et 21 (les périodes indemnisées « sont soustraites du diviseur ») | https://www.matermittentes.com/about |
| `matermittentes-conge-maternite-cpam-20261228.txt` | « Congé maternité Côté CPAM » : la même formule, en clair (« 365 - nombre de jours indemnisés par FT ») | https://www.matermittentes.com/copie-de-cong%C3%A9-maternit%C3%A9-c%C3%B4t%C3%A9-cpam |

La circulaire DGR n° 21/94 elle-même n'est pas déposée : le collectif la recopie.

Déposés le 01/12/2026, apportés par Léandre (impressions de Légifrance faites le 01/12/2026, et le Bulletin officiel) :

| Fichier | Ce que c'est | Provenance |
|---|---|---|
| `legifrance-arrete-2017-05-04-cachets-artistes-prestations-maladie-20261201` (.pdf, .txt) | Arrêté du 4 mai 2017 « précisant les conditions d'ouverture de droit des prestations maladie, maternité, invalidité, décès pour les artistes et musiciens du spectacle rémunérés au cachet » (NOR AFSS1713716A, JORF du 6 mai 2017), art. 1 : 9 cachets (R. 313-3, 1° ; R. 313-4), 36 cachets (R. 313-3, 2° ; R. 313-5 ; R. 313-7), 4, 8 ou 24 cachets (R. 313-6) ; applicable au 1er juin 2017 (art. 3). Version initiale. Transcription `pdftotext -layout`. | `https://www.legifrance.gouv.fr/eli/arrete/2017/5/4/AFSS1713716A/jo/texte` |
| `legifrance-arrete-2013-03-28-taux-forfaitaire-r331-5-20261201` (.pdf, .txt) | Arrêté du 28 mars 2013 « fixant le taux forfaitaire mentionné à l'article R. 331-5 du code de la sécurité sociale » (NOR BUDS1304319A), art. 1 : « est fixé à 21 % ». Version en vigueur au 01/12/2026. Transcription `pdftotext -layout`. | Légifrance, JORF n° 0076 du 30 mars 2013 |
| `legifrance-decret-2013-266-dsn-20261201` (.pdf, .txt) | Décret n° 2013-266 du 28 mars 2013 relatif à la DSN, dont l'art. 8 (indemnités journalières maladie, maternité, paternité ; arrêts à compter du 1er juillet 2013). Version initiale. Transcription `pdftotext -layout`. | `https://www.legifrance.gouv.fr/eli/decret/2013/3/28/BUDS1240161D/jo/texte` |
| `dss-circulaire-2013-163-professions-discontinues-20130416` (.pdf, .txt) | Circulaire DSS/2A n° 2013-163 du 16 avril 2013 « relative au régime juridique applicable aux personnes exerçant une profession discontinue pour l'accès aux prestations en espèces servies au titre de la maladie et de la maternité » (NOR AFSS1309923C). Transcription `pdftotext -layout`. | Bulletin officiel Santé, protection sociale, solidarité (le PDF apporté s'appelle `ste_20130005_0000_0095.pdf`) |

Déposés le 04/12/2026, apportés par Léandre (impressions de Légifrance faites le 04/12/2026) :

| Fichier | Ce que c'est | Provenance |
|---|---|---|
| `legifrance-arrete-1955-12-22-minimum-ij-20261204` (.pdf, .txt) | Arrêté du 22 décembre 1955 « relatif au montant minimum des indemnités journalières des assurances maladie et maternité », en vigueur (dernière mise à jour des données : 21/01/1986) : art. 1, le minimum est « 1/365 du montant minimum de la pension d'invalidité », porté aux 4/3 avec trois enfants à charge, et ne peut « dépasser le salaire journalier moyen résultant des cotisations versées […] au cours du trimestre civil précédant l'arrêt du travail » ; art. 2, applicable à l'assurance maternité. Transcription `pdftotext -layout`. | Légifrance |
| `legifrance-css-r341-1-a-r341-24-invalidite-20261204` (.pdf, .txt) | Code de la sécurité sociale, R. 341-1 à R. 341-24 (assurance invalidité, droits propres), version en vigueur au 04/12/2026. Ne donne pas le montant du minimum de la pension d'invalidité (fixé par décret, L. 341-5). Transcription `pdftotext -layout`. | Légifrance |
| `ameli-pensions-invalidite-montants-20260331` (.pdf, .txt) | « Les pensions d'invalidité : catégories et montants », ameli.fr (Assurance maladie, espace Entreprise), article du 31/03/2026 : montants au 1er janvier 2026, minimum « 338,31 € » par mois pour les trois catégories (« Les montants plancher et plafond sont révisés chaque année par décret »). Le décret lui-même n'est pas déposé. Transcription `pdftotext -layout`. | ameli.fr, impression faite par Léandre le 04/12/2026 |

L'arrêté du 4 mai 2017, réimprimé de Légifrance le 04/12/2026, n'y a toujours que sa « version initiale » : il n'a jamais
été modifié, son texte est celui déjà déposé (comparé ligne à ligne, la mise en page seule diffère).

## Ce qu'il faut savoir avant de s'en servir

- **Les cachets** : l'arrêté du 4 mai 2017 (déposé) dit les seuils d'un artiste ou musicien rémunéré au cachet : 9
  cachets sur la période du R. 313-3, 1°, 36 sur celle du 2° ; la circulaire de 2017 et le SNAM-CGT convergent. La
  page d'Ameli (un cachet valant 16 heures) parle de l'intermittent en général ; les articles R. 313-3 à R. 313-7 se
  relèvent dans leur version en vigueur avant tout code (point suivant).

- La circulaire date de 2017 et cite le Code de la sécurité sociale (L. 313-1, R. 313-1 et suivants, R. 313-3, R. 313-7,
  R. 323-1 et suivants, R. 331-5 et suivants) et des arrêtés (4 mai 2017 pour les cachets ; 28 mars 2013 pour
  l'abattement de 21 %). **Avant tout code, ces articles se relèvent dans leur version en vigueur**
  (`textes releve-codes`, l'entrepôt `../legi-entrepot/`) : un seuil ou un taux a pu changer depuis. **Fait le
  04/12/2026** : section suivante.
- La page du SNAM-CGT parle encore de « Pôle Emploi » : elle n'est pas datée, et ne fonde rien seule ; elle converge
  avec la circulaire (deux émetteurs distincts) sur les 9 et 36 cachets et l'abattement de 21 %.

## Les articles du Code de la sécurité sociale, en vigueur au 04/12/2026 (relevé du 04/12/2026, ticket 728)

| Fichier | Ce que c'est | Provenance |
|---|---|---|
| `legi-css-20261204/` | Les XML, tels que la DILA les sert, de la version en vigueur de L. 161-8, L. 241-3, L. 311-5, L. 313-1, L. 331-3, L. 331-4, L. 331-5, R. 161-3, R. 311-1, R. 313-1, R. 313-3 à R. 313-9, R. 323-7, R. 323-8, R. 331-6 et R. 331-7 (un fichier par article, `<numéro>.xml`). | Base LEGI de la DILA (open data, `https://echanges.dila.gouv.fr/OPENDATA/LEGI/`), code LEGITEXT000006073189 ; lus dans l'entrepôt `../legi-entrepot/` (qui garde tous les articles en vigueur du code ; à jour de la livraison du 02/12/2026), octet pour octet (le champ `xml` de l'article, comme `releve-codes moissonner` l'écrit). La livraison du 03/12/2026 (`LEGI_20261203-215001.tar.gz`, relue le 04/12/2026) ne touche à aucun d'eux. |
| `legi-css-20261204.md` | Leur transcription (texte et nota de chaque article). | Les XML ci-dessus. |

**R. 331-5 et R. 323-4** étaient déjà relevés : `../code-de-la-securite-sociale/xml/R331-5.xml` (`LEGIARTI000054167779`,
depuis le 01/07/2026) et `xml/R323-4.xml` (`LEGIARTI000051226486`, depuis le 22/02/2025), texte dans
`../code-de-la-securite-sociale/articles-20261203.md`, l. 960-966 et 1024-1029 ; ce sont encore les versions en vigueur.

**`releve-codes` les suit depuis le 04/12/2026** (ticket 728 : `atelier/sources/textes/src/releve/codes/textes.rs`, le
domaine `maternite_intermittents` du Code de la sécurité sociale ; L. 241-3, R. 323-4 et R. 331-5 sont dans d'autres
domaines) : `moissonner` les écrit dans `../code-de-la-securite-sociale/xml/`, une fois le binaire de l'atelier refait.
Le moteur cite ici les copies de ce dossier (`legi-css-20261204.md`).

## Ce que les textes disent, pour le calcul

Les citations renvoient aux lignes de `legi-css-20261204.md` (« css »), de `../code-de-la-securite-sociale/articles-20261203.md`
(« relevé CSS ») et des transcriptions de ce dossier.

### Ouvrir le droit

- **Quand** : les conditions s'apprécient « au début du 9e mois avant la date présumée de l'accouchement ou à la date du
  début du repos prénatal » (R. 313-1, 3°, css l. 59).
- **Droit commun** (R. 313-3, 1°, css l. 69-72) : soit des cotisations maladie-maternité sur les rémunérations « des six
  mois civils précédents » au moins égales à celles dues sur « 1 015 fois la valeur du salaire minimum de croissance au
  premier jour de la période de référence » ; soit « au moins 150 heures de travail salarié ou assimilé au cours des
  trois mois civils ou des quatre-vingt-dix jours précédents » ; et en outre « six mois d'affiliation à la date présumée
  de l'accouchement ».
- **Activité discontinue** (R. 313-7, css l. 110-114) : qui ne remplit pas R. 313-3 a droit s'il justifie, « au cours
  des douze mois civils », de cotisations au moins égales à celles dues sur « 2 030 fois la valeur du salaire minimum de
  croissance au 1er janvier qui précède immédiatement le début de cette période », ou d'« au moins 600 heures de travail
  salarié ou assimilé au cours de douze mois civils ou de 365 jours consécutifs ». Son dernier alinéa renvoie à un arrêté
  pour « la rémunération de certaines activités ».
- **Les cachets** : c'est l'arrêté du 4 mai 2017 (`legifrance-arrete-2017-05-04-…txt`, l. 30-46) : un artiste ou musicien
  remplit la condition de durée du 1° de R. 313-3 avec « neuf cachets au cours de la période mentionnée au b de ce 1° »
  (trois mois civils ou 90 jours), et celle de R. 313-7 avec « trente-six cachets au cours de la période mentionnée au b
  de cet article » (douze mois civils ou 365 jours consécutifs).
- **Jours assimilés** (R. 313-8, css l. 120-126) : chaque journée indemnisée au titre de la maladie, de la maternité, de
  la paternité ou de l'invalidité vaut « six fois la valeur du salaire minimum de croissance […] ou […] six heures de
  travail salarié », « à l'exclusion des journées indemnisées en application des articles L. 161-8 et L. 311-5 ». Le
  chômage n'en est pas (la circulaire de 2013 le dit aussi : `dss-circulaire-2013-163-…txt`, l. 208).
- **Le maintien des droits** (L. 311-5, css l. 29 ; R. 311-1, css l. 50) : qui perçoit un revenu de remplacement de
  L. 5421-2 du code du travail (l'allocation chômage, annexes 8 et 10 comprises) « conserve la qualité d'assuré et
  bénéficie du maintien de ses droits aux prestations en espèces […] maternité » ; à la reprise d'une activité
  insuffisante, « douze mois à compter de la date de cette reprise d'activité ». L. 161-8 et R. 161-3 (css l. 38, 46) :
  douze mois après la fin des conditions d'activité.

### Le gain journalier de base, le plafond, le taux

- **La période et le diviseur** : R. 331-5, al. 1, renvoie aux « modalités prévues aux articles R. 323-4 et R. 323-8 »
  (relevé CSS l. 1026) ; R. 323-4, 3° : « 1/365 du montant du revenu d'activité antérieur des douze mois civils
  antérieurs à la date de l'interruption de travail, lorsque le travail n'est pas continu ou présente un caractère
  saisonnier » (relevé CSS l. 965). La circulaire de 2017 le dit pour les professions discontinues
  (`dss-circulaire-2017-126-…txt`, l. 374).
- **L'assiette** : R. 331-5, al. 2 : « le salaire servant de base, lors de chaque paie, au calcul de la cotisation due
  pour les risques maladie, maternité, invalidité et décès dans la limite du plafond mentionné à l'article L. 241-3 en
  vigueur le dernier jour du mois civil précédant celui de l'interruption de travail » (relevé CSS l. 1027). Le plafond
  de L. 241-3 (css l. 13) est celui de la sécurité sociale : 4 005 € par mois en 2026
  (`../legifrance-versions-datees/legifrance-arrete-20251222-plafond-securite-sociale-20260101.txt`). Le plafond de
  1,4 SMIC de R. 323-4 (indemnités de maladie) ne s'applique pas : R. 331-5 met « toutefois » le sien à la place.
- **Le taux** : il n'y a pas de fraction. R. 331-5 ne renvoie pas à R. 323-5 (la moitié, propre à la maladie) ;
  l'indemnité est le gain journalier, « diminué par application d'un taux forfaitaire représentatif de la part salariale
  des cotisations » (relevé CSS l. 1027), fixé à 21 % par l'arrêté du 28 mars 2013
  (`legifrance-arrete-2013-03-28-…txt`). Convergence : circulaire de 2017, l. 562 (« l'indemnité journalière maternité
  est égale au gain journalier de base ») ; SNAM-CGT, l. 41 et 52 ; Ameli, l. 91-97 (maximum de 104,02 € par jour en
  2026, soit 4 005 × 12 × 0,79 / 365 = 104,02 : le plafond s'applique mois par mois).
- **Le minimum** : R. 331-5, al. 3 : « ne peut être inférieure à un minimum fixé par arrêté » (relevé CSS l. 1028) ;
  la circulaire de 2017 (l. 580-588) le dit égal à 1/365 du minimum de la pension d'invalidité (L. 341-5), « arrêté du
  22 décembre 1955 », et plafonné au salaire journalier moyen du trimestre civil précédent. L'arrêté (déposé) le dit,
  art. 1 et 2. La circulaire ajoute (l. 581-590) : « si le gain journalier de base est inférieur au montant de
  l'indemnité journalière minimale, le montant de l'indemnité journalière versée est ramené au montant du gain
  journalier ». L'indemnité étant déjà le gain journalier, ce minimum ne la change jamais : le moteur ne le compte pas.
- **La reconstitution** : R. 323-8 (css l. 136-151) : un mois de la période où l'assurée « n'a pas travaillé […] par
  suite de maladie, accident, maternité, chômage involontaire total ou partiel » a son revenu « calculé pour l'ensemble
  de ce ou ces mois concernés […] à partir du revenu d'activité journalier effectivement perçu ».

### La durée

- L. 331-3 (css l. 155-158) : de « six semaines avant la date présumée de l'accouchement » à « dix semaines après »,
  « à condition de cesser tout travail salarié durant la période d'indemnisation et au moins pendant huit semaines » ;
  naissances multiples : 12 semaines avant (24 au-delà de deux enfants) et 22 après ; un accouchement avant la date
  présumée ne réduit pas la période.
- L. 331-4 (css l. 164-165) : 8 semaines avant et 18 après dès le troisième enfant (deux à charge ou deux nés viables).
- L. 331-5, al. 3 (css l. 171), et R. 331-6, al. 4 (css l. 180) : deux semaines de plus sur prescription, en cas
  d'état pathologique résultant de la grossesse, pendant la période prénatale.

### Ce qui reste à trancher entre deux textes

1. **Le diviseur d'une intermittente indemnisée par France Travail.** Le SNAM-CGT (l. 43-45) divise par
   « D = 365 – JIPE – JISS » (jours indemnisés par France Travail et par la sécurité sociale) ; la circulaire de 2017
   (l. 409-438) reconstitue « comme si l'assuré avait travaillé de façon complète » et, « par mesure de commodité »,
   divise « les salaires de la période de référence par le nombre de jours ouvrables ou non auxquels correspondent les
   salaires » ; R. 323-8 (css l. 141-151) reconstitue **mois par mois**, pour un mois où l'on « n'a pas travaillé ».
   **Tranché le 28/12/2026** par la circulaire DGR n° 21/94, que Les Matermittentes recopient :
   « quelle que soit la période retenue, […] pour l'application de la règle d'assimilation prévue à l'art. R 323.8 2°, les
   périodes indemnisées par les organismes d'assurance maladie et les Assedic sont soustraites du diviseur ». C'est la
   formule du SNAM-CGT ; son exemple (48 cachets, 73,60 €) en dépend entièrement (sans elle : 6 256,80 / 365 = 17,14 €).
2. **Le plafond sur douze mois** : R. 331-5, al. 2, plafonne « lors de chaque paie » ; le SNAM-CGT (l. 40-41) écrit
   « le total des ER est pris en compte dans la limite du plafond mensuel ». Lecture des textes : chaque paie, au
   plafond du mois ; le maximum d'Ameli (104,02 €) y converge. Avec la reconstitution du point 1, on ne sait pas si
   le plafond s'applique avant ou après.
3. **Un cachet en heures** : Ameli (l. 79) : « un cachet équivaut à 16 heures de travail » (9 cachets = 144 heures, sous
   les 150 de R. 313-3) ; l'arrêté du 4 mai 2017 compte en cachets (9 et 36). L'arrêté, pris en application de
   R. 313-7, est le texte ; la page d'Ameli parle du congé de paternité et des intermittents en général.
4. **La période des 9 cachets** : l'arrêté renvoie au « b de ce 1° » (trois mois civils ou 90 jours) ; la circulaire de
   2017 (l. 227-229) et le SNAM-CGT (l. 29-30) disent « le trimestre civil précédant ». L'arrêté et R. 313-3 sont le
   texte ; les deux lectures coïncident quand le trimestre civil et les trois mois civils sont les mêmes.
5. **Les six mois d'affiliation** : R. 313-3, 1°, les exige « en outre » ; R. 313-7 n'en dit rien. Lecture : R. 313-7
   remplace les conditions « de montant de cotisations ou de durée de travail » seulement, l'affiliation reste exigée.

### Ce qui manque, et que le nuage n'atteint pas

- **Le décret qui fixe le minimum de la pension d'invalidité** (L. 341-5) : son montant 2026, 338,31 € par mois, se lit
  sur ameli.fr (déposé) ; le décret lui-même n'est pas déposé. Aucun calcul ne le lit.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `ameli-conge-paternite-accueil-enfant-ij-20260601.pdf` : `8c1441dbe4c0d1f88d907c4b751466bb251a9695d4d837fa049964fd52403a63`
- `ameli-conge-paternite-accueil-enfant-ij-20260601.txt` : `1ee27c24556c2ff42df7b9eead6655052b9b2c3ab45c3b7754084592dd8b5287`
- `ameli-pensions-invalidite-montants-20260331.pdf` : `8437fa8c1be5bfaf2da978ed3b512c9929c92ffdb1eb3d5ecde294c649ebced3`
- `ameli-pensions-invalidite-montants-20260331.txt` : `5d9d803039c360e6d3db8c324bbaf79beb4762b8128e6f174e1623c508bf982f`
- `dss-circulaire-2013-163-professions-discontinues-20130416.pdf` : `5e393e9ff32b9573bfe5322bb78f23f00d70cf1d3ec48c9650b82317de3a4066`
- `dss-circulaire-2013-163-professions-discontinues-20130416.txt` : `c5ac86c7d27283b0f3e8a9bd6fbb3b4f16287c71eb3cea474c25aafb099bdfb9`
- `dss-circulaire-2017-126-prestations-saisonniers-discontinus-20170419.pdf` : `a268f9e361148cb4979ca8ed3960c1e8ac1a08038a60d137ead98966bb138007`
- `dss-circulaire-2017-126-prestations-saisonniers-discontinus-20170419.txt` : `8a4e463d0345f2cfdd93f9f318df8961bbf843d2a81f1f6121af10bffe6db49c`
- `legi-css-20261204/L161-8.xml` : `dc6793d359383d482299a976d722e6c39d2062d15675b91e5670c732dae85bd7`
- `legi-css-20261204/L241-3.xml` : `f3672c3928ed068694c4524d0f80e8012d7f78042071ba0984c1379524036ca3`
- `legi-css-20261204/L311-5.xml` : `24ee66929e130ad6b5a0f4ba4ec9333b05fbe7ba3d1f6e0e3d376a37a95e9d68`
- `legi-css-20261204/L313-1.xml` : `712c2c849a5e2b186975e0d7fc1c9f98973b8562900008fae5dd43ca860d646f`
- `legi-css-20261204/L331-3.xml` : `eb393d5684e1c35c81fb9dcafe0c08c8a7d66cc48358defe825fb4cd81015151`
- `legi-css-20261204/L331-4.xml` : `d65b9a253e2bc9a0d140cd05621cefcfd5a436d1b76d08d6c1156abfef6bbd8b`
- `legi-css-20261204/L331-5.xml` : `81cc839307f679916eb252f8d89f32e03d28ffc83457d36b49647f1cd9b94ab7`
- `legi-css-20261204/R161-3.xml` : `4b4daa8d1c63f875489b8f792c68e4ae937af4ad6fad0dad4094918910ac2498`
- `legi-css-20261204/R311-1.xml` : `dcc0f69e82f06db3a628e026b0ce46ac2fb50978b3616f0d612813ad0e25ff99`
- `legi-css-20261204/R313-1.xml` : `602c8c40e762f0e4b04990249eec0567885bab84996feec327a6e8538f3cbb04`
- `legi-css-20261204/R313-3.xml` : `41ad8e9789d1ad8810eb67c953b1670f8e9abe3e2ab65a409042af585ba70c86`
- `legi-css-20261204/R313-4.xml` : `59741674c9924e939a13baa346dccaf187984756d6dbaa8cab4916b0b59d00e5`
- `legi-css-20261204/R313-5.xml` : `fb78cb0392b149ab95855f5bb5835341c45b4c2bc405e57665aeb4d69409a285`
- `legi-css-20261204/R313-6.xml` : `b5f3d792c1c4dc03c33bd3e45e5e28285463ff71451b9e90c6b80c4be0e2f563`
- `legi-css-20261204/R313-7.xml` : `41779b6da6e48260589cbc4746613d1e8f89731c1949e7ebdb41285dba7f9029`
- `legi-css-20261204/R313-8.xml` : `2883bddc6c79cb841386de9c0480dc51491a11436120382e45a5a79691599903`
- `legi-css-20261204/R313-9.xml` : `f115657ae7b931d9fc981972dafeb4bd441ed8cb7dae16891a020c3057d49e8e`
- `legi-css-20261204/R323-7.xml` : `a72f24c771012e2b9ad692e607ebd5720bb1ab116480cd1417619421981ba61d`
- `legi-css-20261204/R323-8.xml` : `3c30775f2af612b28b18ae702266c2ed7de194cd5e655d745fbb2e4da83ad2fe`
- `legi-css-20261204/R331-6.xml` : `b060911bd0a97a4b3c1ef4a2fafd038dbf65bdba771f655d3c6f63c51e548397`
- `legi-css-20261204/R331-7.xml` : `fd9f7cda5a6770a78edfe499595cba0c44387e5b26a006d659e09c0a4e921cdb`
- `legi-css-20261204.md` : `e28022d9c2f02e9f13e7e10bb752a2d8378eaa7429a48ce85adb4bdcaa7b0ecf`
- `legifrance-arrete-1955-12-22-minimum-ij-20261204.pdf` : `fe94a02b0fa79e94e580640ac5bdb1ee0ab06110afde5ff6dc1690612bc509dc`
- `legifrance-arrete-1955-12-22-minimum-ij-20261204.txt` : `5083b0ba9652f9d69ba2847dee81b61fa95e7e951f8847728c818917a3a6c90a`
- `legifrance-arrete-2013-03-28-taux-forfaitaire-r331-5-20261201.pdf` : `2438513cdc618f09c1541e4067070166f2b4f20cfee72def42e658b2313a2912`
- `legifrance-arrete-2013-03-28-taux-forfaitaire-r331-5-20261201.txt` : `af9d3962739a269fd081bc8eb0c75e704adbf6b14f889805309f3e64a5f9a8ea`
- `legifrance-arrete-2017-05-04-cachets-artistes-prestations-maladie-20261201.pdf` : `1d64c9afa4d24664051d2e8a1114f9d0f72e24e1c3abc1936a2daa660232ce89`
- `legifrance-arrete-2017-05-04-cachets-artistes-prestations-maladie-20261201.txt` : `dd0cbced23e221a38d0506e30bdf940c1d1e1334ab8cd4aeacb3aa5bd0ff3eb4`
- `legifrance-css-r341-1-a-r341-24-invalidite-20261204.pdf` : `574b4cb55f888a00dc05043deb8fbfb8ad816fdc911b4f7338af7f3d6376a643`
- `legifrance-css-r341-1-a-r341-24-invalidite-20261204.txt` : `7f8083c4a9546e4fc06151e22a0569ddcffd92bac1d084c4e1694332ebe1174f`
- `legifrance-decret-2013-266-dsn-20261201.pdf` : `63d9fff4a78bc7e228a8474446063160ee28560756e569af54343f294e22d112`
- `legifrance-decret-2013-266-dsn-20261201.txt` : `f338a4f5ee6009885eef8348fcfc791d1d0773bbd330a6bcad753bda959ed59d`
- `matermittentes-erreurs-cpam-20261228.txt` : `629c71aa676af74d306142f6f890e195322db6783f7ef099b3206ab6324a418d`
- `matermittentes-conge-maternite-cpam-20261228.txt` : `7c8ab8c488b52f381a08fec51a2151e413fc1411ac6c6b7358992ae3daaf3485`
- `snam-cgt-conge-maternite-paternite-20261127.txt` : `e320623ea96cf22d2a789eef8405ddef7dac4ec576d5405d649cdc927318a22c`
