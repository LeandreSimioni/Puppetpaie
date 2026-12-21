# L'API DSN de net-entreprises (GIP-MDS) : ce que la plate-forme rend d'un dépôt

Déposé le 14/10/2026 par le lot O1 (l'ordre des signalements, la plate-forme faisant foi).

## D'où ça vient

Le **brut** est déjà déposé : `atelier/reference/norme-dsn/dsn-guide-implementation-API-v6.8.zip` (relevé le 03/09/2026,
SHA-256 `36e54492b89f2740dfeeddeeb8c8f3b0d4477715ca4577fd2c874672be690ecb`, voir `norme-dsn/LISEZMOI.md`). Ce dossier
en garde les **transcriptions**, parce que le PDF et le DOCX ne se lisent pas tels quels, et, relevés le 20/10/2026, le
brut de ce que l'archive ne contient pas (la fiche 692, deux pages de net-entreprises) :

| fichier | transcription de | comment |
|---|---|---|
| `gip-mds-guide-implementation-api-dsn-v6.8-20260706.txt` | `DSN_Guide-implementation-API_v6-8_2026-07-06.pdf` (dans l'archive) | `pdftotext -layout`, entier |
| `gip-mds-guide-implementation-api-dsn-v6.9-20260904.txt` | `DSN_Guide-implementation-API_v6-9_2026-09-04.pdf` (dans l'archive v6.9, `atelier/reference/norme-dsn/dsn-guide-implementation-API-v6.9.zip`, relevée le 19/11/2026 par Léandre) | `pdftotext -layout`, entier ; pas encore lu contre la v6.8. Ses documents de référence nomment `dsn_bilans_v02r02.xsd` (l. 530), que l'archive ne contient pas : le schéma v02r02 n'est toujours pas déposé |
| `gip-mds-specifications-schema-bilans-vt2.2-20201118.txt` | `DSN-NormalisationBilans-Spécifications du schéma-VT2.2.docx` (dans l'archive) | le texte de `word/document.xml`, lignes vides retirées ; les schémas (images) n'y sont pas |
| `ctip-crm-dsn-oc-p3-v1.1.4-20250617.txt` | `CRM-DSN-OC-P3-V1.1.4-17062025.pdf` (dans l'archive) : la spécification des comptes rendus métier des organismes complémentaires (CTIP, France Assureurs, Mutualité française), onglets Règles, Versions, Données, Schéma, codes retour | `pdftotext -layout`, entier ; le schéma (p. 9) est une image |
| `ctip-crm-dsn-oc-p3-v1.1.3-20250617.txt` | `CRM-DSN-OC-P3-V1.1.3-17062025.pdf` (dans l'archive), la version 1.1.3 | `pdftotext -layout` |
| `ctip-crm-oc-presentation-v1.1.3-v1.1.4-20200130.txt` | `CRM-OC-1.1.3_v2020_CRM-OC-1.1.4_vDef.pdf` (dans l'archive) : ce que 1.1.4 ajoute (criticité, nombre d'erreurs critiques, nature de l'événement) | `pdftotext -layout` |
| `ctip-crm-oc-modifications-v1.1.3-20180801.txt` | `CRM-OC-1.1.3 - 1er août 2018-V0.pdf` (dans l'archive) | `pdftotext -layout` |
| `ctip-dsn-crm-oc-phases-2-3-20160601.txt` | `DSN-CRM-OC-Phase2-3-02-06-2016.pdf` (dans l'archive) : la présentation du modèle (éléments `Fichier`, `Declaration`, `RetourMetier`, `ContexteRetourMetier`, `MandatNetE`, `MandatProp` et leurs attributs) | `pdftotext -layout` ; les attributs de `RetourMetier` et `ContexteRetourMetier` sont dans les diagrammes des p. 11 et 17 (images), lus à l'écran et recopiés ci-dessous |
| `net-entreprises-fiche692-crm-oc-p2-p3-20231116.zip` | **brut** : l'archive que sert la fiche 692 de la base de connaissances (`https://net-entreprises.custhelp.com/app/answers/detail_dsn/a_id/692/`, redirigée vers `https://www.net-entreprises.fr/media/documentation/compte-rendu-metier-p2-p3.zip`, Last-Modified 16/11/2023, SHA-256 `fa888c6db2ad66b0287f02064d57e4a7323c0ac1c434d8b90902ca97d501fb41`), relevée le 20/10/2026 ; la FAQ des OC y renvoie (`../faq-dsn-organismes-complementaires/`, § 12). Deux archives : « CRM V.1.1.4 du 15 septembre 2023 » et « CRM V1.1.3 du 15 septembre 2023 » (chacune : la spécification en `.xlsx`, le schéma `.xsd`, trois exemples XML) | telle que servie |
| `ctip-crm-dsn-oc-p3-v1.1.4-schema-20230915.xsd` | `CRM-DSN-OC-P3-V1.1.4-15092023.xsd`, déplié de l'archive de la fiche 692 | tel quel (ISO-8859-1, CRLF) |
| `net-entreprises-page-comptes-rendus-metiers-dsn-20211130.html` (+ `.txt`, le texte des balises) | la page « Les Comptes Rendus Métiers DSN » (`https://www.net-entreprises.fr/declaration/comptes-rendus-metiers-dsn/`, « Modifié le 30 novembre 2021 »), relevée le 20/10/2026 | telle que servie |
| `net-entreprises-page-api-dsn-20261020.html` | la page « API DSN » (`https://www.net-entreprises.fr/declaration/api-dsn/`), relevée le 20/10/2026 : son seul document est l'archive du guide | telle que servie |
| `gip-mds-specifications-schema-bilans-vt2.2-declaration-resultat-type-20201118.png` | l'image `word/media/image12.png` de `DSN-NormalisationBilans-Spécifications du schéma-VT2.2.docx` (dans l'archive du guide v6.8 déposée ; la même, octet pour octet, dans l'archive v6.9 servie le 30/10/2026 par `https://www.net-entreprises.fr/media/documentation/dsn-guide-implementation-API.zip`, Last-Modified 04/09/2026), SHA-256 `fe301f07…aee498` : le diagramme XMLSpy de `declaration_resultat_type`, avec `taux_AT` et son type `taux_AT_identification_type` | extraite telle quelle, le 30/10/2026 |
| `gip-mds-specifications-schema-bilans-vt2.2-communication-type-20201118.png`, `…-information-diff-type-20201118.png` | les images `image18.png` et `image19.png` du même document (§2.6, `communication_type`, `information_diff_type`) | extraites telles quelles, le 30/10/2026 |
| `net-entreprises-dsn-bilans-v02r01-20230703.xsd` | **brut** : le schéma des bilans harmonisés que sert la page de documentation de net-entreprises (`https://www.net-entreprises.fr/documentation-net-entreprises-fr/`, lien `https://www.net-entreprises.fr/media/documentation/pasrau/dsn_bilans_v02r01.xsd`, Last-Modified 03/07/2023, SHA-256 `f1badf1d…a955ae`), relevé le 11/11/2026. Il dit `date_reception` de type `date` et `heure_reception` de type `time` (XML Schema), l. 318-327. **Inférence** : la spécification des bilans déposée cite la version `v02r02` (§ 2.6), que le nuage n'atteint pas ; ces deux rubriques y sont tenues pour les mêmes. Le moteur s'en sert pour lire l'heure de réception d'un bilan (`envois::retours`) | tel que servi |

## Ce qu'on en lit

**Le guide (v6.8 du 06/07/2026).**
- §3.3 « Service de consultation des dépôts » (p. 24-25) : `lister-depots` rend, par dépôt, l'identifiant du flux, sa
  date et son statut (OK, KO). Rien de la déclaration.
- §3.4.2 « Recherche par déclarant et plage horaire » (p. 28) et §3.4.4 « Réponse du service » (p. 30) :
  `lister-retours-declarant` rend, par flux, son identifiant, et par retour la publication, la production, l'OPS, la
  **nature**, le **statut** (OK, KO, ANO, EN COURS) et l'adresse du document. Le contenu de la déclaration n'est que
  dans le document.
- §5.2 « Suivi du traitement technique par le SI DSN » (p. 68-69) : nature 10, l'accusé (AEE) ou l'avis de rejet ;
  nature 11, le certificat de conformité ou le bilan d'anomalies (KO : « vous devez analyser les raisons et corriger »).
- §8.2 « Période de rétention des retours » (p. 93) : « Les données de suivi des retours sont disponibles via le service
  de consultation selon les mêmes règles d'historique que le tableau de bord (13 mois). Les retours disponibles au
  téléchargement ont une période de rétention de 3 mois par le SI DSN. Au-delà, les retours sont purgés et ne sont pas
  archivés par le SI DSN. » Le relevé complet remonte au plus quatre-vingt-dix jours
  (`envois::releve_retours::HORIZON_DU_RELEVE_COMPLET`), et un retour qu'il a retenu à reprendre, publié depuis plus
  longtemps, en sort, noté vu, chez l'éditeur comme un retour retiré (`envois::releve_retours::hors_de_l_horizon`).
- §8.3 « Contraintes de polling » (p. 93-94) : l'intervalle entre deux recherches (en-tête `Expires`) et l'étendue
  d'une plage (en-tête `Accept-Ranges`) ; 429 quand on ne les respecte pas (§9.1.1, p. 95). Le relevé des retours lit
  les deux sur chaque recherche en succès (`envois::releve_retours::Cadence`, v6.9 l. 5134-5164) : le relevé complet
  n'appelle pas avant l'heure d'`Expires`, et ses tranches prennent l'étendue maximum d'`Accept-Ranges`. Avant la
  première réponse, une tranche est d'une journée : aucun texte ne la fixe pour les retours, le seul « 24h » écrit est
  celui de la consultation des **dépôts** (§3.3.1, « La plage de recherche est limitée à 24h », v6.9 l. 1393).
  INFERENCE : une journée est l'étendue que le service accepte de fait, les relevés réels passent ainsi.
- §3.4.2 « Recherche par déclarant et plage horaire » (v6.9 l. 1608-1619) : le début et la fin de la plage sont
  « comparé[s] avec la date de publication d'un retour par un OPS (c'est-à-dire l'horodatage de son enregistrement sur
  le SI DSN) » ; §3.4.4 (l. 1694-1695) : la publication est la « Date à laquelle le SI DSN a mis le retour à
  disposition des services de recherche », obligatoire. Un retour publié tard tombe donc dans la plage qui suit sa
  publication : le relevé complet repart de là où le précédent s'est arrêté, moins une journée de recouvrement
  (`envois::releve_retours::ReleveComplet`, `RECOUVREMENT`).
- §3.4.4 (v6.9 l. 1756-1771) : l'identifiant d'un retour n'est là « Pour rétrocompatibilité uniquement » ; son URL de
  téléchargement l'identifie (`compagnie::incidents::noter_retour_retire`).
- §9.1.7 « Codes HTTP standard » (v6.9 l. 5413-5416) : « 410 : Gone […] la ressource n'est plus disponible ». Un retour
  dont le téléchargement rend 410 se note vu et chez l'éditeur (`compagnie::incidents::noter_retour_retire`). Pour la
  DPAE, aucun texte de l'Urssaf ne dit le 410 : le moteur le traite de même, par inférence.
- La liste des retours (v6.9 l. 615-764, colonne « Format phase 3 ») et §5.17.1 « Mandats SEPA à acquitter » (v6.9
  l. 4383-4392) : une nature au format « Aucun » n'a pas de document, et le mandat à acquitter (nature 90, l. 715-719)
  porte une URL qui est « celle d'acquittement du mandat », une page pour le déclarant. Le relevé ne télécharge ni l'une
  ni l'autre ; leur annonce va au journal des vus (`envois::releve_retours::piece_a_telecharger`).

**La spécification du schéma des bilans (VT2.2, 18/11/2020).** Une déclaration d'un bilan porte son identification
(rang, nature S20.G00.05.001, type .002, fraction .003, ordre .004, mois .005, id_annulation .006, SIREN, NIC du siège,
NIC d'affectation) et son bilan (état, nombre de salariés et de contrats, conformité, compteurs). Les éléments `contrat`
(depuis `v01r09`) et la liste des salariés de `declaration_bilan` (`v02r01`) existent dans les versions récentes du
schéma ; **les bilans que la plate-forme nous a rendus sont en `v01r08`** et ne les portent pas (un certificat de nature 11 reçu le 24/09/2026 par une compagnie réelle ; pièce hors du dépôt public : dépôt privé). Une anomalie peut porter l'environnement d'un
salarié (NIR, nom…) quand elle s'y rattache.

**Les comptes rendus des organismes complémentaires (nature 51 ; CTIP, France Assureurs, Mutualité française).**
- Spécification V1.1.4 du 17/06/2025 (`ctip-crm-dsn-oc-p3-v1.1.4-20250617.txt`), « Règles » : un CRM par déclaration,
  en XML, schéma commun, **ISO-8859-1** ; CRT (type 2 : niveaux fichier et déclaration, code retour global et
  complément) puis CRC (type 3 : le détail des retours métier) ; un CRM remplace le précédent du même organisme (FAQ des OC,
  § 12).
- « Données », niveau 2 : **code retour global** 0 DSN acceptée, 1 acceptée avec corrections à apporter, 2 partiellement
  prise en compte, 3 non prise en compte ; son complément explicatif ; le producteur (code, raison sociale), le contact
  (nom, courriel, téléphone), les nombres de salariés, d'erreurs, d'erreurs critiques, d'affiliations et de radiations.
  Niveau 3 : les mandats SEPA à créer (Net-Entreprises ou propriétaire : BIC, IBAN, ICS, URL) et les retours métier
  (code « SXXXnn », E erreur ou I information ; libellé imposé ; message complémentaire ; criticité C critique « à
  corriger impérativement dans la DSN suivante », P passable ; rubrique ou bloc à l'origine, sa valeur et son libellé ;
  valeur corrigée ou attendue ; date de l'événement ; nombre d'erreurs similaires). Niveau 4 : le contexte (rubrique,
  libellé, valeur, libellé de la valeur), « a minima les noms, prénoms, NIR et matricule du salarié »
  (`ctip-dsn-crm-oc-phases-2-3-20160601.txt`, p. 17).
- Les noms XML viennent du **schéma** de la fiche 692 (`ctip-crm-dsn-oc-p3-v1.1.4-schema-20230915.xsd`) : `Fichier`
  (`TypCRM`, `CodeEnvoi`, `VersionCRM`…), `Declaration` (`NatureDecla`, `TypeDecla`, `NoOrdreDecla`, `DateMoisDec`,
  `CodeOC`, `CodeProducteurCRM`, `NomProducteurCRM`, `NomContact`, `MailContact`, `TelContact`, `CodeRetourDecla` l. 1001,
  `ComplementRetourDecla`, `NbreErreur`, `NbreCritique`, `NbreAff`, `NbreRad`, `NbreSal`), `MandatNetE` / `MandatProp`
  (`BIC`, `IBAN`, `ICS`, `URLMandatProp`), `RetourMetier` (`CodeRetourMetier`, `LibelCodeRetourMetier`,
  `DescriptionRetour`, `CriticiteRetour` l. 514, `RubriqueBlocRetour`, `LibelRubBlocRetour`, `ValeurRubriqueErreur`,
  `LibelValRubriqueErreur`, `ValeurCorrigeeAjoutee`, `LibelValCorrigeeAjoutee`, `DateEvt`, `NbErreursSimilaires`),
  `ContexteRetourMetier` (`Rubrique`, `Libelle`, `Valeur`, `LibelVal`). Les mêmes noms sont dans les diagrammes de la
  présentation de 2016 (p. 5, 11, 17, 18). Le schéma de la fiche est daté du 15/09/2023 ; la spécification déposée,
  du 17/06/2025, ne change que des valeurs permises (versions de norme, libellés de codes retour), pas les noms.

**Les comptes rendus de l'AGIRC-ARRCO (nature 71).** Le guide (« Documents de référence », [7] ; tableau des retours,
note (*) : « le format harmonisé n'a pu être respecté pour les CRM AGIRC-ARRCO. Un format temporaire est utilisé ») les
dit au format `Schéma XSD RC V07.xsd`, `accuseReceptionDSNDTO.xsd`, `notificationCcmdDSNDTO.xsd` ; §5.8.2 : « CR métier
(CRE) » et « CR métier (NOT) » ; la page des CRM de net-entreprises : « le compte rendu métier de type synthèse ; le CRM
de type notification ». **Ces schémas ne sont publiés nulle part où le conteneur a cherché, le 20/10/2026** : l'archive
du guide (v6.8 déposée ; v6.9 servie ce jour, même liste de documents d'organismes), les pages net-entreprises « API
DSN », « Comptes rendus métiers DSN », « Norme et documentation NEOReS », « Norme et documentation DSN », le tableau de
bord éditeurs, la recherche du site ; la base de connaissances (les fiches 1 à 3500 parcourues : aucune ne redirige vers
un document CRM AGIRC-ARRCO) ; agirc-arrco.fr (« Documentation technique DSN » : des FAQ et cahiers de codification,
pas de format de CRM ; DSN-FIAB) ; le kit `ArchitectureDSN/dsn-api` sur GitHub ; des adresses devinées
(`/media/documentation/RC_V07.xsd`, `…/accuseReceptionDSNDTO.xsd`, `…/crm-agirc-arrco.zip` : 404). Le CTIP
(`ctip.asso.fr`) ne présente pas de certificat valide pour son nom. Ces comptes rendus gardent donc leur statut et leur
pièce brute.

**La notification du taux AT/MP (nature 34, la CNAM ; relu le 30/10/2026).**
- Le guide v6.8, §5.26.1 « Communication de nouveaux taux ATMP » (`gip-mds-guide-implementation-api-dsn-v6.8-20260706.txt`
  l. 4589-4596) : nature **34**, « CR métier taux AT », OPS non renseigné, statut OK, URL renseignée ; « Ce
  compte-rendu est rattaché à la dernière déclaration mensuelle disponible. » Tableau des retours (p. 11-13, l. 625) :
  « Compte-rendu métier AT », CNAM, **format DSN harmonisé**. §6.5 « Comptes-Rendus Métier CNAM » (l. 4902-4911) nomme
  deux exemples, `exemple_retour_34_CRM_CNAM.xml` et `exemple_retour_34_CRM_CNAM_taux_multiples.xml`, **qu'aucune archive
  servie ne contient** (ni la v6.8 déposée ni la v6.9 du 04/09/2026 ; la page « API DSN » n'a pas d'autre document).
- La spécification du schéma des bilans (VT2.2), version 1.9 (20/12/2019, `dsn_bilans_v01r09.xsd`) : « Ajout du taux_AT
  à l'élément déclaration » ; le groupe « Bilan » : « **taux_AT** — Code CTN, Section, Code risque, Témoin bureau, Taux,
  Date effet, Date calcul. A terme ces informations seront remontées dans le bloc communication »
  (`gip-mds-specifications-schema-bilans-vt2.2-20201118.txt` l. 228-229). Le diagramme
  (`…-declaration-resultat-type-20201118.png`) donne les noms : `declaration_bilan` (type `declaration_resultat_type`)
  porte de 0 à n `taux_AT` (type `taux_AT_identification_type`), chacun : `code_ctn` (« Code CTN sur 2 caractères
  maximum »), `section` (« Section sur 2 caractères maximum »), `code_risque` (« Code risque sur 5 caractères
  maximum »), `temoin_bureau` (« Témoin de modulation bureau sur 1 caractère maximum, optionnel » : le seul en
  pointillés), `taux` (« Taux AT »), `date_effet` (« Date d'effet du taux AT, au format YYYYMMDD »), `date_calcul`
  (« Date de calcul du taux AT, au format YYYYMMDD »). L'établissement est celui de la déclaration :
  `declaration_identification` (`declaration_identification_type`, image `image11.png` du même document), `SIREN`
  (S21.G00.06.001) et `nic_affectation` (S21.G00.11.001).
- Le §2.6 (version 2.1, `dsn_bilans_v02r02.xsd`) ajoute le bloc `communication` « pour les remontées d'information
  comme pour le taux BM contribution chômage ou le taux AT » : `information_collective` (attribut `type` : « atmp »),
  `calcul` (`date_calcul`, `phase`), `information` (`donnees_clefs`, `donnees_paie` avec `taux`, `donnees_declaration`,
  `donnees_complement`), chacun de `rubriques` génériques (`rubrique_string`, `rubrique_decimal`… à attribut `name`).
  **Les valeurs de `name` d'une notification AT/MP ne sont écrites nulle part** (elles seraient dans les deux exemples
  absents) : une notification qui ne porterait que ce bloc ne se lit pas (règle 1), elle se dit.
- **Inférences**, à éprouver sur une vraie notification : `taux` est en pourcentage, comme S21.G00.40.043 (1.50 pour
  1,50 %), avec un point ou une virgule ; `temoin_bureau` vaut « B » quand le taux est celui des fonctions support (la
  norme : le « B » s'ajoute au code risque S21.G00.40.040, `norme-dsn/texte/bloc-S21.G00.40.txt` l. 1229-1240) ; une
  autre valeur ne se lit pas.

## Où le moteur s'en sert

- `paie/src/retours.rs`, `declarations_du_bilan` : ce qu'un nature 11 identifie d'une déclaration (nature, type, ordre,
  SIREN, NIC, état, essai ou réel, codes d'anomalies) — et rien d'autre, puisque rien d'autre n'y est.
- `paie/src/ordre_signalements.rs` : la relève des trois derniers mois (§8.2) avant d'écrire un signalement, et
  l'ordre suivant du plus grand que la plate-forme (ses bilans) et le journal connaissent.
- `prive/journal/archives/2026-10-13-finitions/PASSATION-O1.md`, point 1 : la réponse « ce que la plate-forme donne et ne donne pas ».
- `paie/src/retours.rs`, `lire_rapport` : un rapport au format DSN harmonisé (la spécification VT2.2 : type, message,
  `envoi_etat`, déclarations, anomalies avec code, catégorie, message, rubrique déclenchante, ligne, nombre et salarié,
  informations collectives) lu pour l'Historique.
- `paie/src/historique_mois.rs` (route `historique-mois`, 20/10/2026) : l'organisme et le format de chaque nature de
  retour (guide, §1.3, tableau p. 11-13), ce que dit un statut (§3.4.4, `flux.retour.statut` : OK, KO, ANO, EN COURS).
  Les comptes rendus NEOReS (118 à 121, 124…) se lisent par `retours::lire_neores` (`../neores/`), ceux des organismes
  complémentaires (51) par `retours::lire_crm_oc` (ci-dessus) ; ceux de l'AGIRC-ARRCO (71), dont le format n'est pas
  publié, disent leur statut et ouvrent la pièce.
  Le format de la nature 93, laissé vide par le tableau, est lu comme harmonisé : une inférence (la 95 de la DGFiP a son
  exemple sous « Format DSN harmonisé », §6.3).
- `paie/src/retours.rs`, `lire_crm_oc` (20/10/2026) : un CRM d'organisme complémentaire lu d'après le schéma V1.1.4 et
  sa spécification (tables `RETOURS_GLOBAUX_OC`, `CRITICITES_OC`) ; `paie/src/historique_mois.rs`, `lire_crm_oc` : dit en
  phrases (organisme producteur, code retour global, complément, mandats SEPA à créer, contact) et en anomalies (chaque
  retour métier, son salarié lu dans le contexte). Test : `paie/tests/routes/historique_mois.rs`,
  `les_comptes_rendus_neores_et_des_organismes_complementaires_se_traduisent` (un CRC fabriqué en fictif).
- `envois/src/retours.rs`, `taux_atmp_d_octets` (30/10/2026) : la notification de nature 34 lue d'après `taux_AT` (ci-dessus,
  « La notification du taux AT/MP ») ; `routes/src/gestes/suites.rs`, `appliquer_taux_atmp`, et
  `routes/src/atmp.rs`, `recue` : le code risque et le taux de l'établissement de la compagnie s'inscrivent dans
  la case de la fiche entreprise à leur date d'effet (`config/entreprise.json`, `taux_atmp`), avec la notification pour
  source, s'ils en diffèrent ; un autre établissement, une notification illisible ou à plusieurs codes se disent, sans
  rien poser.
  `envois/src/organismes_simules.rs`, `crm_atmp` : la même pièce, jouée pour une compagnie fictive (annonce `taux_atmp`).
- `envois/src/transport.rs`, `panne_dite` et `CeQuOnFaisait` (21/11/2026) : la phrase d'un statut d'erreur suit le
  service appelé, d'après le tableau du guide v6.9, §9.1.1 « Dépôt et retours » (l. 5191-5232 : à l'authentification,
  401 erreur d'authentification, 403 compte bloqué, 422 paramètres invalides ; à la consultation et au téléchargement,
  401 jeton invalide ou déclarant pas encore inscrit, « attendre J+1 », 403 une DSN que ce compte n'a pas déposée ; au
  dépôt, 422 l'avis de rejet). Le corps d'un 422 au dépôt est l'avis de rejet (§3.2.2, l. 1336-1365), dont les
  messages d'anomalie (spécification VT2.2, l. 251-252) passent dans la phrase (`motifs_du_rejet`) ; sans motif lisible,
  la phrase dit que l'avis « est téléchargeable à nouveau par les services de gestion des retours » (l. 1338-1340). Un
  dépôt sans réponse claire (délai, réponse coupée, 5xx) dit que la déclaration a peut-être été reçue et d'attendre le
  relevé : ce que le guide ne dit pas d'un dépôt sans réponse, c'est une **inférence**, de ce que l'accusé et l'avis se
  relisent.

**Un courrier réel de notification** (celui d'une compagnie, daté du 01/01/2026, dans `reference-privee/atmp/` du dépôt
privé ; le public n'en garde que la forme, sans identifiant) confirme deux des inférences ci-dessus pour les **valeurs** :
le taux s'écrit en pourcentage à deux décimales (« 1,50 % »), le code risque sans point (« 923AD »), avec une date
d'effet, pour « la section 01 » d'un établissement ; sans témoin bureau pour un risque collectif. Les noms des éléments
du fichier de nature 34 restent à éprouver sur un vrai retour.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `ctip-crm-dsn-oc-p3-v1.1.3-20250617.txt` : `a3f4f2d539d0e28cda4171961749a3d073e7cc763838ed475d1ea2b02f4d13e0`
- `ctip-crm-dsn-oc-p3-v1.1.4-20250617.txt` : `6bb2e284c1bd3a72a5ff85e67ce5c626d1387733bf5ef9fe04b0b1b8435c16b3`
- `ctip-crm-dsn-oc-p3-v1.1.4-schema-20230915.xsd` : `8e332f5bca267217ddb0ddf56d8571374c9c9a982f7578190b9b238c3c183171`
- `ctip-crm-oc-modifications-v1.1.3-20180801.txt` : `b4df164f800f4a3c8a64c9c8c8862496db4b3b09eec57ee726df88b5067bc2fd`
- `ctip-crm-oc-presentation-v1.1.3-v1.1.4-20200130.txt` : `1946e40ba836e14d0d48b0b9b75c594bfafae09abbda8270545f6b82e5dc6820`
- `ctip-dsn-crm-oc-phases-2-3-20160601.txt` : `3ab132e729e17b8bccb62a04450fa09ce158600815da93453bddb7790e9fc97f`
- `gip-mds-guide-implementation-api-dsn-v6.8-20260706.txt` : `09bbdeba2887a55d287b56a581aff168683213e680387b2cd126bb629731cedb`
- `gip-mds-guide-implementation-api-dsn-v6.9-20260904.txt` : `5429a12d55a44c42f2f081f17781ef914e12cc171a880283c3993a25d10b7955`
- `gip-mds-specifications-schema-bilans-vt2.2-20201118.txt` : `5403e712f68b2166051eac9770a233ed3d16d0dd85ca078b521f5829fe0a8861`
- `gip-mds-specifications-schema-bilans-vt2.2-communication-type-20201118.png` : `3491da3cf56ec142b90ae3d65e43a743e4aeebeceea83a5043e76a221267d9f6`
- `gip-mds-specifications-schema-bilans-vt2.2-declaration-resultat-type-20201118.png` : `fe301f0787da98f5d5379377ddd523967124efe00df709b7ad800d7cfeaee498`
- `gip-mds-specifications-schema-bilans-vt2.2-information-diff-type-20201118.png` : `9c49c6930198b58fad020430e2645bf6d2251c4d2b4a6f04d58b4032321ba2f7`
- `net-entreprises-dsn-bilans-v02r01-20230703.xsd` : `f1badf1dd13817d2f9897e0e096f6db8bfe555b0c08df869ae7bc75a1ea955ae`
- `net-entreprises-fiche692-crm-oc-p2-p3-20231116.zip` : `fa888c6db2ad66b0287f02064d57e4a7323c0ac1c434d8b90902ca97d501fb41`
- `net-entreprises-page-api-dsn-20261020.html` : `f181e3775fa098b40dedc3e10e01a68d94df9c0a4944e876d2b18b12ce94c516`
- `net-entreprises-page-comptes-rendus-metiers-dsn-20211130.html` : `11a7696af2e43dd1199182a9aff60d024a1d670cae2a89ae5a923ff56fcdcee7`
- `net-entreprises-page-comptes-rendus-metiers-dsn-20211130.txt` : `4d21f9c0e9c41baf5f2bc3185e2aa3b37046353b75b99e041cb8226d08f9e19c`
