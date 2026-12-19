# L'IBAN et le BIC : la forme, la clé, ce qui est exigé

Relevé le 29/10/2026 depuis le conteneur, pour le compte bancaire d'un salarié (sa fiche, et la fiche qu'on lui demande
par courriel) et celui de la compagnie. La norme ISO 13616 (l'IBAN) et ISO 7064 (sa clé) sont payantes ; le site de
l'EPC (European Payments Council), celui de SWIFT (registre IBAN) et celui de l'ISO 20022 répondent 403 au conteneur.
La clé se lit donc dans le texte d'une banque centrale qui transpose ISO 13616 et en écrit l'algorithme pas à pas.

| fichier | d'où | ce qu'on en lit |
|---|---|---|
| `tcmb-communique-iban-20261029.html` / `.txt` | https://www.tcmb.gov.tr/wps/wcm/connect/EN/TCMB%2BEN/Bottom%2BMenu/IBAN/Communique (Banque centrale de la République de Turquie, *Communiqué on the Implementation of the International Bank Account Number*, version anglaise) | Art. 3 c) : l'IBAN est « generated according to the standard ISO 13616 » ; art. 4 (7) : « The calculation and validation of check digits shall be made by using the MOD 97-10 method developed according to the ISO 7064 » ; **annexe 3, « Validation of the IBAN Check Digits »** (`.txt`, l. 189-213) : les blancs et les caractères non alphanumériques s'ôtent ; les quatre premiers caractères passent à droite ; chaque lettre devient un nombre selon la table de l'annexe 2 (A = 10 … Z = 35, l. 175-184) ; **le reste de la division par 97 doit être 1** ; l. 219-227 : le calcul peut se faire par morceaux. Les annexes 1 et 2 (la structure turque, TR et 26 caractères) ne valent que pour la Turquie. |
| `cfonb-guide-pain001-v2.1-extraits-20261202.md` | **transcription** (extraits) du guide du CFONB, *Guide d'utilisation du standard ISO 20022 pour des remises informatisées d'ordres de paiement*, `pain.001.001.03`, V2.1, décembre 2013, servi dans une archive par https://www.cfonb.org (adresse, taille et empreintes dans le fichier ; la V2.3 de 2019 répond 404) ; document d'un organisme privé : l'original va dans `reference-privee/sources/iban/` du privé. Relevé le 02/12/2026 | § 1.10 (p. 10) : « les banques françaises se limitent au jeu de caractères latins », les lettres sans accent, les chiffres, `/-?:().,’+` et l'espace ; un autre caractère « peut amener des rejets des messages » ; index 2.98-2.99 (p. 39-40), virement SEPA : le motif du paiement non structuré, `Unstructured` (`<Ustrd>`, AT-05), `Max140Text`, une seule occurrence. |
| `cfonb-guide-pain001-03-09-v2.6-extraits-20261030.md` | **transcription** (extraits) du même guide du CFONB, V2.6, janvier 2023 (`pain.001.001.03` et `pain.001.001.09`), relevé par Léandre le 30/10/2026 sur https://www.cfonb.org (page « Virement ») et coupé en cinq PDF (empreintes dans le fichier) ; document d'un organisme privé : l'original va dans `reference-privee/sources/iban/` du privé | § 1.10 à 1.12 (p. 12-13) : les caractères, les montants (point décimal, deux décimales pour la somme d'un message SEPA) ; § 3.2.1 (p. 32-39) : le virement SEPA, ses éléments et leur statut (M, R, A, O, D), le BIC du PSP du payeur remplacé par « NOTPROVIDED » quand il n'est pas dit, celui du bénéficiaire omis (§ 3.2.1.2), le niveau de service « SEPA » au niveau du lot (§ 3.2.1.3), la date d'exécution du lot (index 2.17), le nom limité à 70 caractères (index 1.8) ; § 4, exemple 1 (p. 101-103) : un message entier. |
| `iso20022-pain.001.001.03-20261219.xsd` | le schéma XML officiel du message `pain.001.001.03`, tiré de l'archive https://www.iso20022.org/sites/default/files/documents/messages/pain/schemas/pain.001.001.03.zip (ISO 20022), relevé le 19/12/2026 | La forme exacte du message : ses éléments, leur ordre, leurs types (`Max35Text`, `Max140Text`, `ISODate`, `ISODateTime`, `ActiveOrHistoricCurrencyAndAmount`…). Il ne sert pas au moteur : on y valide un fichier écrit par l'état des virements (`xmllint --noout --schema`), comme le fichier du Fil de Fer de mars 2026 le 19/12/2026. |
| `six-ig-credit-transfer-sps2026-extraits-20261202.md` | **transcription** (extraits) des *Implementation Guidelines* suisses pour les virements (`pain.001`), Swiss Payment Standards 2026, version 2.3 du 20/02/2026, https://www.six-group.com/dam/download/banking-services/standardization/sps/ig-credit-transfer-sps-2026-fr.pdf ; document d'un organisme privé : l'original va dans `reference-privee/sources/iban/` du privé. Relevé le 02/12/2026 | p. 34 : une référence client « sous une forme non structurée d'une longueur maximale de 140 caractères » ; p. 71 : `Ustrd`, « 140 caractères maximum » ; p. 17 (§ 3.2) : le jeu restreint des éléments de référence, le même que celui du CFONB. Des règles suisses : elles ne lient pas une banque française, et ne servent ici qu'à la convergence sur les 140 caractères. |
| `eurlex-reglement-260-2012-sepa-20261029.xhtml` / `.txt` | Règlement (UE) n° 260/2012 du 14 mars 2012 (virements et prélèvements en euros, SEPA), JO L 94 du 30/03/2012, p. 22, servi par l'Office des publications (`https://publications.europa.eu/resource/celex/32012R0260`, EUR-Lex renvoyant un défi anti-robots) ; version d'origine, non consolidée | Art. 2, 15) : l'IBAN, « dont les éléments sont spécifiés par l'Organisation internationale de normalisation (ISO) » (`.txt`, l. 282) ; 16) le BIC (l. 286) ; 17) la norme ISO 20022 XML (l. 290) ; **art. 5, 7** (l. 459) : depuis le 1er février 2016, les prestataires « n'exigent pas des utilisateurs de services de paiement qu'ils indiquent le code BIC » ; annexe, 1 a) (l. 725) : l'identifiant du compte est l'IBAN ; 1 b) (l. 729) : le format des messages est ISO 20022 XML. |

La norme DSN (déjà déposée) dit la forme que la DSN accepte : IBAN de 15 à 34 caractères `[A-Z0-9]+`, « s'appuie sur la
norme ISO 13616:2007 », contrôle CSL-11 « vérification de la clé IBAN » (`../../norme-dsn/texte/bloc-S21.G00.20.txt`,
l. 146-160) ; BIC de 8 ou 11 caractères `[A-Z]{4}[A-Z]{2}[A-Z0-9]{2}([A-Z0-9]{3})?` (même bloc, l. 140-144).

## Ce que le moteur en retient

- `declarations/src/champs.rs`, `faute_iban` : l'IBAN saisi perd ses blancs et passe en majuscules ; il a de 15 à 34
  caractères, des lettres et des chiffres seulement, deux lettres de pays et deux chiffres de clé en tête ; sa clé se
  vérifie par l'annexe 3 du communiqué (reste 1 modulo 97). `faute_bic` : 8 ou 11 caractères de la forme de la DSN.
  Les deux s'appliquent au compte de la fiche Entreprise et à celui d'un salarié (`banque`).
- Le BIC d'un salarié est **facultatif** (art. 5, 7 du règlement) ; celui de la compagnie reste demandé par
  « Pour démarrer », parce que la DSN le déclare (S21.G00.20.003).
- **Le motif d'un virement de salaire** (`documents/src/motif_de_virement.rs`, `MotifDeVirement`, que montre l'état
  des virements, `documents/src/etats_paie.rs`, `etat_des_virements`) : 140 caractères au plus (le `Max140Text` du
  CFONB, index 2.99, nom d'un type ISO 20022 dont le guide ne donne pas la définition : **inférence**, que les
  *Implementation Guidelines* suisses disent en toutes lettres, « 140 caractères maximum ») ; ses caractères sont pris
  dans le jeu latin du CFONB (§ 1.10) : le motif n'en garde que les lettres sans accent, les chiffres, l'espace, le
  point et le tiret (et la virgule de sa forme courte, `<compagnie> <mois>, <n> contrats`). Ce sous-ensemble est le
  **choix de l'éditeur** (Léandre, 02/12/2026), pas une règle du CFONB, qui admet aussi `/?:()’+`.
- **Le fichier de virements pour la banque** (`documents/src/virement_sepa.rs`, `RemiseDeVirements`, que l'état des
  virements écrit à côté de son PDF, `documents/src/etats_paie.rs`, `etat_des_virements`) : le message
  `pain.001.001.03` du virement SEPA tel que le décrit le guide V2.6 du CFONB (§ 3.2.1 et son exemple 1), le format
  XML ISO 20022 qu'impose le règlement (annexe, 1 b). Il n'écrit que les éléments obligatoires ou requis du virement
  SEPA, le niveau de service « SEPA » et les frais `SLEV` au niveau du lot (que l'exemple porte), et le motif (`Ustrd`) ;
  un lot par date de paiement. Un nom passe par le jeu latin du motif, et se refuse au-delà de 70 caractères. Sans
  l'IBAN de la compagnie ou d'un salarié, le fichier ne s'écrit pas et l'état le dit ; le PDF s'écrit toujours. Le
  code « Purpose » ou « CategoryPurpose » (salaire) n'est pas écrit : le guide n'en dit que des exemples, et renvoie la
  liste au site de l'ISO, qui répond 403 au conteneur.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `cfonb-guide-pain001-03-09-v2.6-extraits-20261030.md` : `d4024830b88b666e550cd9ff2b05db54c5692c875704a91b16510f58d2ffa37c`
- `cfonb-guide-pain001-v2.1-extraits-20261202.md` : `e567e90c2bfabedacc1ab3bab1a1f3b1988d945d4abe8faa5f9fc63681570c24`
- `eurlex-reglement-260-2012-sepa-20261029.txt` : `fed231cc3607319d603c16f83c361df44c89e706bf137c65408f5c929af0fa39`
- `eurlex-reglement-260-2012-sepa-20261029.xhtml` : `1db65d6af148473b38b7e2070b7ff78dd5e496e1db41742836e2f0378c2f8cce`
- `iso20022-pain.001.001.03-20261219.xsd` : `6bb5c6f24250ab807f31f6164142bafd6d43bad8d162a926e258ff4c11e128af`
- `six-ig-credit-transfer-sps2026-extraits-20261202.md` : `05297fd12cdc67db54c5791784ca8b5bc44ebaf47a8c2642254ef9fa6d1e614f`
- `tcmb-communique-iban-20261029.html` : `37cc5a32f215286ab08417f4bdff3bdace2c634568e955cd5a9d7ee5b2300f98`
- `tcmb-communique-iban-20261029.txt` : `f80f0818f89484efdda5a966bf7fc723da2d94cc3693abe6f406b0d68eb8ac82`
