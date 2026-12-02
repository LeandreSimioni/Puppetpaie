# Les indemnités journalières de maladie et de maternité des intermittents (professions à caractère saisonnier ou discontinu)

Déposé le 27/11/2026, apporté par Léandre, pour le ticket 728 du privé (estimer l'indemnité journalière de maternité
d'une intermittente, sur la page publique des droits, ticket 724) et le ticket 727 (la maternité dans le calcul des
507 heures). **Le moteur ne s'en sert pas encore.**

## Les fichiers

| Fichier | Ce que c'est | Provenance |
|---|---|---|
| `dss-circulaire-2017-126-prestations-saisonniers-discontinus-20170419` (.pdf, .txt) | Circulaire interministérielle n° DSS/2A/5B/2017/126 du 19 avril 2017 « précisant certaines règles applicables aux prestations en espèces servies au titre de la maladie et de la maternité aux personnes exerçant une profession à caractère saisonnier ou discontinu » (NOR AFSS1711508C, date d'application 1er juin 2017, publiée au BO). Transcription `pdftotext -layout`. | Le PDF apporté par Léandre s'appelle `cir_42175.pdf`, le nom des circulaires de circulaire.legifrance.gouv.fr ; **inférence** : `https://circulaire.legifrance.gouv.fr/pdf/2017/04/cir_42175.pdf` (non relevé depuis le conteneur). |
| `snam-cgt-conge-maternite-paternite-20261127.txt` | « Le congé maternité et paternité », page du SNAM-CGT (syndicat national des artistes musiciens) : les conditions (9 cachets sur un trimestre civil, 36 sur quatre), le calcul de l'indemnité (12 mois civils, plafond mensuel de la Sécurité sociale, abattement de 21 %, diviseur 365 − jours indemnisés par France Travail − jours indemnisés par la Sécurité sociale), un exemple chiffré, et l'incidence sur les droits de l'annexe 10. Transcription `pdftotext -layout` d'une impression de la page faite le 27/11/2026. | Document d'un organisme privé : l'original (PDF) est dans `reference-privee/ij-maternite-intermittents/` du privé. URL de la page : **à relever** (l'impression ne la porte pas). |

| `ameli-conge-paternite-accueil-enfant-ij-20260601` (.pdf, .txt) | « Paternité et accueil de l'enfant : vos indemnités journalières », ameli.fr (Assurance maladie), article daté du 01/06/2026 : conditions (6 mois d'affiliation ; 150 h sur 3 mois civils ou 90 jours, ou 1 015 SMIC horaires sur 6 mois ; en activité saisonnière ou discontinue 600 h ou 2 030 SMIC horaires sur l'année) ; pour l'intermittent, « un cachet équivaut à 16 heures de travail » ; gain journalier de base sur 3 mois (12 en activité discontinue) dans la limite du plafond mensuel (4 005 € au 01/01/2026), abattement forfaitaire de 21 %, maximum 104,02 € par jour au 01/01/2026 ; CSG 6,2 %, CRDS 0,5 %. Transcription `pdftotext -layout` d'une impression faite le 27/11/2026. | Apporté par Léandre le 27/11/2026 ; **inférence** sur l'URL (celle que la page du SNAM-CGT donne pour ce sujet) : `https://www.ameli.fr/assure/remboursements/indemnites-journalieres/conge-paternite-accueil-enfant`. |

Déposés le 01/12/2026, apportés par Léandre (impressions de Légifrance faites le 01/12/2026, et le Bulletin officiel) :

| Fichier | Ce que c'est | Provenance |
|---|---|---|
| `legifrance-arrete-2017-05-04-cachets-artistes-prestations-maladie-20261201` (.pdf, .txt) | Arrêté du 4 mai 2017 « précisant les conditions d'ouverture de droit des prestations maladie, maternité, invalidité, décès pour les artistes et musiciens du spectacle rémunérés au cachet » (NOR AFSS1713716A, JORF du 6 mai 2017), art. 1 : 9 cachets (R. 313-3, 1° ; R. 313-4), 36 cachets (R. 313-3, 2° ; R. 313-5 ; R. 313-7), 4, 8 ou 24 cachets (R. 313-6) ; applicable au 1er juin 2017 (art. 3). Version initiale. Transcription `pdftotext -layout`. | `https://www.legifrance.gouv.fr/eli/arrete/2017/5/4/AFSS1713716A/jo/texte` |
| `legifrance-arrete-2013-03-28-taux-forfaitaire-r331-5-20261201` (.pdf, .txt) | Arrêté du 28 mars 2013 « fixant le taux forfaitaire mentionné à l'article R. 331-5 du code de la sécurité sociale » (NOR BUDS1304319A), art. 1 : « est fixé à 21 % ». Version en vigueur au 01/12/2026. Transcription `pdftotext -layout`. | Légifrance, JORF n° 0076 du 30 mars 2013 |
| `legifrance-decret-2013-266-dsn-20261201` (.pdf, .txt) | Décret n° 2013-266 du 28 mars 2013 relatif à la DSN, dont l'art. 8 (indemnités journalières maladie, maternité, paternité ; arrêts à compter du 1er juillet 2013). Version initiale. Transcription `pdftotext -layout`. | `https://www.legifrance.gouv.fr/eli/decret/2013/3/28/BUDS1240161D/jo/texte` |
| `dss-circulaire-2013-163-professions-discontinues-20130416` (.pdf, .txt) | Circulaire DSS/2A n° 2013-163 du 16 avril 2013 « relative au régime juridique applicable aux personnes exerçant une profession discontinue pour l'accès aux prestations en espèces servies au titre de la maladie et de la maternité » (NOR AFSS1309923C). Transcription `pdftotext -layout`. | Bulletin officiel Santé, protection sociale, solidarité (le PDF apporté s'appelle `ste_20130005_0000_0095.pdf`) |

## Ce qu'il faut savoir avant de s'en servir

- **Les cachets** : l'arrêté du 4 mai 2017 (déposé) dit les seuils d'un artiste ou musicien rémunéré au cachet : 9
  cachets sur la période du R. 313-3, 1°, 36 sur celle du 2° ; la circulaire de 2017 et le SNAM-CGT convergent. La
  page d'Ameli (un cachet valant 16 heures) parle de l'intermittent en général ; les articles R. 313-3 à R. 313-7 se
  relèvent dans leur version en vigueur avant tout code (point suivant).

- La circulaire date de 2017 et cite le Code de la sécurité sociale (L. 313-1, R. 313-1 et suivants, R. 313-3, R. 313-7,
  R. 323-1 et suivants, R. 331-5 et suivants) et des arrêtés (4 mai 2017 pour les cachets ; 28 mars 2013 pour
  l'abattement de 21 %). **Avant tout code, ces articles se relèvent dans leur version en vigueur**
  (`moteur-atelier releve-codes`, l'entrepôt `../legi-entrepot/`) : un seuil ou un taux a pu changer depuis.
- La page du SNAM-CGT parle encore de « Pôle Emploi » : elle n'est pas datée, et ne fonde rien seule ; elle converge
  avec la circulaire (deux émetteurs distincts) sur les 9 et 36 cachets et l'abattement de 21 %.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `ameli-conge-paternite-accueil-enfant-ij-20260601.pdf` : `8c1441dbe4c0d1f88d907c4b751466bb251a9695d4d837fa049964fd52403a63`
- `ameli-conge-paternite-accueil-enfant-ij-20260601.txt` : `1ee27c24556c2ff42df7b9eead6655052b9b2c3ab45c3b7754084592dd8b5287`
- `dss-circulaire-2013-163-professions-discontinues-20130416.pdf` : `5e393e9ff32b9573bfe5322bb78f23f00d70cf1d3ec48c9650b82317de3a4066`
- `dss-circulaire-2013-163-professions-discontinues-20130416.txt` : `c5ac86c7d27283b0f3e8a9bd6fbb3b4f16287c71eb3cea474c25aafb099bdfb9`
- `dss-circulaire-2017-126-prestations-saisonniers-discontinus-20170419.pdf` : `a268f9e361148cb4979ca8ed3960c1e8ac1a08038a60d137ead98966bb138007`
- `dss-circulaire-2017-126-prestations-saisonniers-discontinus-20170419.txt` : `8a4e463d0345f2cfdd93f9f318df8961bbf843d2a81f1f6121af10bffe6db49c`
- `legifrance-arrete-2013-03-28-taux-forfaitaire-r331-5-20261201.pdf` : `2438513cdc618f09c1541e4067070166f2b4f20cfee72def42e658b2313a2912`
- `legifrance-arrete-2013-03-28-taux-forfaitaire-r331-5-20261201.txt` : `af9d3962739a269fd081bc8eb0c75e704adbf6b14f889805309f3e64a5f9a8ea`
- `legifrance-arrete-2017-05-04-cachets-artistes-prestations-maladie-20261201.pdf` : `1d64c9afa4d24664051d2e8a1114f9d0f72e24e1c3abc1936a2daa660232ce89`
- `legifrance-arrete-2017-05-04-cachets-artistes-prestations-maladie-20261201.txt` : `dd0cbced23e221a38d0506e30bdf940c1d1e1334ab8cd4aeacb3aa5bd0ff3eb4`
- `legifrance-decret-2013-266-dsn-20261201.pdf` : `63d9fff4a78bc7e228a8474446063160ee28560756e569af54343f294e22d112`
- `legifrance-decret-2013-266-dsn-20261201.txt` : `f338a4f5ee6009885eef8348fcfc791d1d0773bbd330a6bcad753bda959ed59d`
- `snam-cgt-conge-maternite-paternite-20261127.txt` : `e320623ea96cf22d2a789eef8405ddef7dac4ec576d5405d649cdc927318a22c`
