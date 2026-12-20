# CFONB — Guide d'utilisation du standard ISO 20022 pour des remises informatisées d'ordres de paiement (`pain.001.001.03` et `pain.001.001.09`), V2.6, janvier 2023 : extraits

**Transcription** (extraits, mot pour mot, `pdftotext -layout`) du guide du CFONB (Comité français d'organisation et de
normalisation bancaires), « 10. Remises informatisées d'ordres de paiement - pain.001.001.03 & 09 - Guide V2.6 -
Janvier 2023.pdf », relevé par Léandre le 30/10/2026 depuis https://www.cfonb.org (page « Virement ») et coupé en
cinq PDF de 30, 30, 30, 30 et 20 pages, dans l'ordre (sha256) :

```
4d17a3b03aa3dd95759a714d8dd9b338b07823babd8fcaa10775df37d8eb24d0  cfonb-guide-virement-pain001-03-09-v2.6-partie-1-20261030.pdf
9552e2c2f9d1b5b8888e341312820284327212059e3761227f1e20704d04805d  cfonb-guide-virement-pain001-03-09-v2.6-partie-2-20261030.pdf
12c67b2eb1df7429ff3df8c67ef259b341ffe690774b31ee51c8766f9c59f483  cfonb-guide-virement-pain001-03-09-v2.6-partie-3-20261030.pdf
be2f28aface623764b00c7729fb3acd078a9f5bcabd398b4380ab4fa6d2971af  cfonb-guide-virement-pain001-03-09-v2.6-partie-4-20261030.pdf
48770686f21a3132b6ac106782d4831bff6894d662afb2952668c4d7013df5ad  cfonb-guide-virement-pain001-03-09-v2.6-partie-5-20261030.pdf
```

Document d'un organisme privé : l'original va dans `reference-privee/sources/iban/` du privé ; ici n'est que sa
transcription. Elle remplace, pour le virement, les extraits de la V2.1 (`cfonb-guide-pain001-v2.1-extraits-20261202.md`),
qui gardent le motif. Les tableaux du guide ont de longues colonnes : `pdftotext` les rend sur plusieurs lignes ; les
lignes de la description du virement SEPA (§ 3.2.1) sont celles que le fichier de virements écrit.

## § 1.9 à 1.13 (p. 12-13, partie 1)

```
    1.9. Règles générales de troncature
Si les données d’éléments de messages au standard ISO 20022 doivent être exploitées par d’autres
standards, les règles habituelles de cadrage à appliquer sont :
    • de cadrer à gauche les zones alphanumériques et de les compléter à droite par des blancs si besoin,
    • de cadrer à droite les zones numériques et de les compléter à gauche par des zéros si besoin.
Quand la zone émettrice est de taille supérieure à celle de la zone réceptrice, les zones alphanumériques
sont tronquées à droite et les zones numériques sont tronquées à gauche.
Les exceptions à ces règles, si elles existent, sont précisées dans la description détaillée (chapitre 3).
    1.10. Caractères autorisés
Les caractères autorisés dans les messages ISO 20022 sont ceux de la norme UTF8. Cependant, les banques
françaises se limitent au jeu de caractères latins, composé de :
abcdefghijklmnopqrstuvwxyz
ABCDEFGHIJKLMNOPQRSTUVWXYZ
0123456789
/-?:().,’+
Espace
Pour les références et identifiants fournis dans les virements SEPA, l’European Payment Council a rajouté
des restrictions :
    • Leur contenu est restreint au jeu de caractères latins décrit ci-dessus,
    • Leur contenu ne doit pas commencer ou finir par un ‘/’,
    • Leur contenu ne doit pas comporter de ‘//’.
Néanmoins, d’autres caractères comme les caractères accentués (é, è, ê, â...) ou des caractères particuliers
(@) peuvent être échangés sous réserve d’accord bilatéral entre le PSP et son PSU. Ces caractères
spécifiques peuvent faire l’objet d’une convention par l’établissement d’exécution avant l’échange inter-
PSP.
Par contre, les caractères qui ne font partie ni des caractères latins cités ci-dessus ni d’une convention avec
l’établissement d’exécution sont des caractères interdits. Il est recommandé de ne pas utiliser des
caractères tels que le « & » de « Père & Fils » ou « < » ou « > ». L’utilisation de tels caractères peut amener
des rejets des messages.
IMPORTANT :
Il faut respecter la nomenclature des « Data Type » :
     - Mettre des majuscules pour les codes, exemple « SEPA » dans l’élément ServiceLevel.
     - Mettre des minuscules pour les Indicators, exemple « false » pour BatchBooking.
    1.11. Format des montants
    -   Le montant est exprimé en chiffres sans virgule, espace, autre signe ou lettre.
    -   Le séparateur des décimales est représenté par un point.
Guide d’utilisation du CustomerCreditTransferInitiation – V2.6 – 01/2023                                 Page 12
    -   Il n’est pas obligatoire de renseigner les décimales non significatives (par exemple ‘100000.00’
        peut être renseigné par ‘100000’)
   - 5 décimales maximum après le point
   - La longueur maximale d’un montant est de 18 caractères (séparateur de décimale compris)
   - Le nombre de décimale doit être compatible avec la norme ISO 4217 relative aux devises.
Pour les montants d’une longueur supérieure à 14 caractères avant le séparateur de décimale, le client devra
impérativement vérifier auprès de sa banque s’il peut être traité.
    1.12. Cumul arithmétique des montants
    Une somme arithmétique des montants, sans notion de devise, permet d’opérer un contrôle de cohérence
    des montants présents dans un message.
    Préconisations d’expression de cette somme dans le cas spécifique d’un message composé
    exclusivement de flux SEPA :
    - 2 décimales maximum après le point.
    - Il n’est pas obligatoire de renseigner les décimales non significatives (par exemple ‘100000.00’
        peut être renseigné par ‘100000’).
    1.13. Fichier et message
Les échanges électroniques entre l’entreprise et la banque sont effectués sous forme de fichier.
Le fichier est utilisé pour tout transfert suivant un protocole de transfert de fichier. Il correspond à une entité
physique regroupant un ou plusieurs messages.
Compte tenu des différentes combinaisons possibles, chaque banque, au travers d’un contrat
bilatéral, aura préalablement convenu avec son client des caractéristiques de regroupement des
opérations par nature, service et autre afin de garantir une homogénéité de traitement par message
ou par fichier.
Guide d’utilisation du CustomerCreditTransferInitiation – V2.6 – 01/2023                             Page 13
```

## § 3.2.1, Guides Virement SEPA et Virement SEPA Instantané : généralités (p. 32-34, partie 2)

```
         3.2.1.       Guides Virement SEPA et Virement SEPA Instantané
                  3.2.1.1. Généralités
                        3.2.1.1.1. Périmètre des guides
Ces guides s’appuient sur la version 2021 v1.1 et, uniquement pour l’emploi du terme PSU, sur la version
2023 v1.1 des « Rulebooks » et des « Implementation Guidelines » de l’EPC (les éléments retenus par
l’EPC comme éléments du « SEPA Core » sont sur fond jaune).
Ils couvrent les ordres de virement en euro au débit d’un compte.
Ces ordres sont à destination de bénéficiaires dont le PSP est situé dans un des pays de la zone SEPA et est
accessible au virement SEPA / au virement SEPA Instantané.
Depuis le 1er Février 2014, pour les clients donneurs d’ordre d’établissements français, ce guide couvre
également les ordres en euros (virement SEPA exclusivement) à destination de bénéficiaires dont les
comptes sont situés dans les Collectivités d’Outre-Mer (Nouvelle-Calédonie, Polynésie Française et Wallis-
et-Futuna).
                        3.2.1.1.2. Précisions sur certains index
Dans les éléments « Debtor » et « Creditor » l’adresse n’a pas été retenue au profit des seuls nom et
identifiant.
Pour mémoire, l’adresse du donneur d’ordre doit être utilisée dans les virements SEPA à destination de
pays SEPA hors Espace Economique Européen.
La date d’exécution demandée par l’émetteur et renseignée dans l’élément « RequestedExecutionDate »
(index 2.17) correspond à la date de débit souhaitée par le PSU. Si toutes les conditions sont réunies
(provision, cut-off, ...), elle correspond à la date d’acceptation par le PSP et donc au débit en compte.
                  3.2.1.2. Contenu des éléments « DebtorAgent » et « CreditorAgent »
L'émetteur de virements SEPA peut ne plus fournir de BIC. Dans le message de virement SEPA, ceci se
traduit différemment pour le PSP de l'émetteur et celui du bénéficiaire :
    •    PSP de l'émetteur du virement (index 2.21) :
         L'élément Debtor Agent <DbtrAgt> étant obligatoire dans le format ISO (Mult. [1..1]), si le BIC
         n’est pas communiqué, l’émetteur est contraint d’utiliser le sous-élément Other pour y faire figurer
         la mention "NOTPROVIDED".
                 <DbtrAgt>
                      <FinInstnId>
                               <Othr>
                                     <Id>NOTPROVIDED</Id>
                               </Othr>
                       </FinInstnId>
                 </DbtrAgt>
     •   PSP du bénéficiaire du virement (index 2.77) :
         L'élément Creditor Agent <CdtrAgt> étant optionnel en format ISO (Mult. [0..1]), en cas d’absence
         de BIC, il convient de ne pas mentionner dans le message, l’élément <CdtrAgt> dans son ensemble.
Guide d’utilisation du CustomerCreditTransferInitiation – V2.6 – 01/2023                        Page 33
                3.2.1.3. L’identification     du      type      de service    associé      au     paiement
                - « PaymentTypeInformation »
Le « PaymentTypeInformation » (index 2.6 au niveau « Lot » / 2.31 au niveau « Transaction ») est un
ensemble de données à destination des PSP intervenant dans le circuit. Il permet, en particulier au premier
PSP du circuit, d’identifier le type de service qu’il doit offrir.
Ces données doivent être soit renseignées au niveau « Lot » soit au niveau « Transaction » mais pas
aux deux niveaux.
Il est recommandé de renseigner ces données au niveau « Lot » (et non au niveau « Transaction »).
Son utilisation est définie de manière bilatérale entre le PSU et le premier PSP du circuit.
Dans le standard ISO, cette donnée est constituée des éléments suivants :
                                   Index                       Composant ISO
                            Lot      Transaction
                            2.7          2.32         InstructionPriority
                            2.8          2.33         ServiceLevel
                            2.9          2.34                               Code
                                                               Ou
                            2.10         2.35                               Proprietary
                            2.11         2.36         LocalInstrument
                            2.12         2.37                               Code
                                                               Ou
                            2.13         2.38                               Proprietary
                            2.14         2.39         CategoryPurpose
                            2.15         2.40                               Code
                                                               Ou
                            2.16         2.41                               Proprietary
La donnée 2.7 au niveau Lot / 2.32 au niveau Transaction « InstructionPriority » permet de préciser un
niveau de priorité pour un paiement qui n’est pas prioritaire par nature. Cette donnée ne sera utilisée que
dans le cas d’un accord bilatéral.
La donnée 2.8 au niveau Lot / 2.33 au niveau Transaction « ServiceLevel » permettant d’identifier le niveau
de service est facultative. Néanmoins, elle permet de définir un « Scheme » complet ou une pratique
bancaire, décrits par ailleurs pour préciser les conditions de traitement d’une opération de bout en bout. Elle
peut être utilisée sous la forme de codes prédéfinis au niveau d’une communauté (index 2.9 au niveau Lot
/ 2.34 au niveau Transaction) ou de manière négociée entre le PSP et son PSU (index 2.10 au niveau Lot /
2.35 au niveau Transaction).
L’utilisation des codes prédéfinis (2.9 au niveau Lot / 2.34 au niveau Transaction) doit en général faire
l’objet d’un accord bilatéral. Ces niveaux de service seront respectés pour autant que les contraintes
horaires et de données de la transaction permettent leur réalisation.
La donnée 2.11 au niveau Lot / 2.36 au niveau Transaction « LocalInstrument » est destinée à une utilisation
spécifique par une communauté d’utilisateurs.
Elle doit être utilisée pour spécifier un type particulier d'opération tel que « INST » pour identifier un
virement SEPA instantané.
Elle peut être utilisée sous la forme de codes prédéfinis au niveau d’une communauté (« Code » - index
2.12 au niveau Lot / 2.37 au niveau Transaction) ou de manière négociée entre le PSP et son PSU
(« Proprietary » - index 2.13 au niveau Lot / 2.38 au niveau Transaction).
La donnée 2.14 au niveau Lot / 2.39 au niveau Transaction « CategoryPurpose » est une donnée facultative.
Elle peut être transportée tout au long de la chaîne par les PSP successifs, sauf au destinataire qui
dispose du code Purpose (2.86) pour identifier la nature de la transaction.
Chaque acteur de la chaîne (généralement les PSP) peut, en fonction des accords passés avec le client
donneur d’ordre ou avec le bénéficiaire, associer à ce code un service spécifique.
Guide d’utilisation du CustomerCreditTransferInitiation – V2.6 – 01/2023                          Page 34
```

## § 3.2.1, le guide du Virement SEPA : ses lignes (p. 35-39, partie 2)

```
         "pain.001.001.03" CustomerCreditTransferInitiation                                                                                                                Virement SEPA
                                                                                    Format ISO                                                                                                                                      Exigences SEPA                                                                      Recommandations Françaises
                                                                                                                                                                                               Index
Index    Or        Level→                 Message Item                       <XML Tag>           Mult          Data Type                              Definition                                       SEPA Mult                             SEPA Core Requirements                                 S*                                 Commentaires
                                                                                                                                                                                               SEPA
                                                                                                                           Set of characteristics shared by all individual transactions
 1.0                        GroupHeader                                 <GrpHdr>                 [1..1] Composed                                                                               1.0       [1..1]                                                                                     M    En-tête de Groupe
                                                                                                                           included in the message.
                                                                                                                           Point to point reference, as assigned by the instructing party,                                                                                                               Référence du message qui n'est pas utilisée comme référence
 1.1          →                MessageIdentification                    <MsgId>                  [1..1]   Max35Text        and sent to the next party in the chain to unambiguously            1.1       [1..1]                                                                                     M    fonctionnelle.
                                                                                                                           identify the message.                                                                                                                                                         cf § 2.9 “Principes de référencement ”.
 1.2          →                CreationDateTime                         <CreDtTm>                [1..1]   DateTime         Date and time at which the message was created.                     1.2       [1..1]                                                                                     M    Date et heure de création du message
                                                                                                          Max15Numeric                                                                                             SEPA Usage Rule: The validation of this data element depends on pre-agreed            Nombre de transactions
 1.6          →                NumberOfTransactions                     <NbOfTxs>                [1..1]                    Number of individual transactions contained in the message.         1.4       [1..1]                                                                                     M
                                                                                                          Text                                                                                                     customer-to-bank conditions.                                                          Ce nombre permet au PSP d'effectuer un contrôle de cohérence.
                                                                                                                                                                                                                   SEPA Usage Rule:                                                                      Utilisé pour permettre un contrôle de cohérence. Ce total est une somme
                                                                                                                                                                                                                   Mandatory                                                                             arithmétique des montants présents au niveau de chaque transaction.
                                                                                                                                                                                                                   The validation of this data element depends on pre-agreed customer-to-bank
                                                                                                                           Total of all individual amounts included in the message,
 1.7          →                ControlSum                               <CtrlSum>                [0..1]   DecimalNumber                                                                        1.5       [1..1]    conditions.                                                                      M    Préconisation : 2 chiffres au maximum après le point pour les décimales
                                                                                                                           irrespective of currencies.
                                                                                                                                                                                                                                                                                                         significatives, dans le cas d’un message composé exclusivement de flux
                                                                                                                                                                                                                   SEPA Format Rule :                                                                    SEPA.
                                                                                                                                                                                                                   The fractional part has a maximum of two digits                                       cf. paragraphe 2.12 « cumul arithmétique des montants ».
                                                                                                                                                                                                                                                                                                         Emetteur du message.
 1.8          →                InitiatingParty                          <InitgPty>               [1..1]   Composed         Party that initiates the payment.                                   1.6       [1..1]                                                                                     M    Si équivalent au payeur, seul le nom doit être renseigné.
                                                                                                                                                                                                                                                                                                         cf §2.7 "Les différents intervenants dans l'ordre de paiement".
                                                                                                                                                                                                                                                                                                         Le nom de l'émetteur est recommandé.
                                                                                                                           Name by which a party is known and which is usually used to                                                                                                                   Pour les virements multi-ordonnateurs, nom du tuteur
1.8           →→                  Name                                  <Nm>                     [0..1]   Max140Text                                                                           1.7      [0..1]     SEPA Usage Rule: ‘Name’ is limited to 70 characters in length.                   A
                                                                                                                           identify that party.                                                                                                                                                          ( cf. § 3.2.1.5 "Virement multi-ordonnateurs" )
                                                                                                                                                                                                                                                                                                         Limité à 70 car.
1.8           →→                  Identification                        <Id>                     [0..1]   Composed         Unique and unambiguous identification of a party.                   1.9      [0..1]                                                                                      O    Identification de l'émetteur (recommandé si différent du payeur).
                                                                                                                                                                                                                                                                                                         Un seul sous element de "OrganisationIdentification" est autorisé.
1.8     {Or   →→→                     OrganisationIdentification        <OrgId>                  [1..1]   Composed         Unique and unambiguous way to identifying an organisation.          1.10     [1..1]     SEPA Usage Rule: Either ‘BIC or BEI’ or one occurrence of ‘Other’ is allowed.    O
                                                                                                                                                                                                                                                                                                         Recommandé pour l'utilisation du SIRET.
                                                                                                                           Code allocated to organisations by the ISO 9362 Registration
                                                                                                                           Authority, under an international identification scheme, as
1.8           →→→→                       BICOrBEI                       <BICOrBEI>               [0..1]   BICIdentifier    described in the last version of the standard ISO 9362              1.10                                                                                                 D
                                                                                                                           Banking (Banking telecommunication messages, Bank
                                                                                                                           Identifier Codes)
                                                                                                                           Unique identification of an agent, as assigned by an
1.8           →→→→                       Other                          <Othr>                   [0..n]   Composed                                                                             1.10                                                                                                 D
                                                                                                                           institution, using an identification scheme.
1.8           →→→→→                         Identification                <Id>                   [1..1]   Max35Text        Unique and unambiguous identification of a party.                   1.10                                                                                                 M
                                                                                                                                                                                                                                                                                                         Un seul sous élément de "PrivateIdentification" est autorisé.
                                                                                                                           Unique and unambiguous identification of a person, eg,                                  SEPA Usage Rule:Either ‘Date and Place of Birth’ or one occurrence of ‘Other’
1.8     Or}   →→→                     PrivateIdentification             <PrvtId>                 [1..1]   Composed                                                                             1.11     [1..1]                                                                                      O    Dans le cas de virements multi-ordonnateurs, il contiendra l'identifiant
                                                                                                                           passport.                                                                               is allowed
                                                                                                                                                                                                                                                                                                         personnel du tuteur ( cf. § 3.2.1.5 ."Virement multi-ordonnateurs" )
                                                                                                                           Unique identification of an agent, as assigned by an
1.8           →→→→                       Other                          <Othr>                   [0..n]   Composed                                                                             1.11                                                                                                 R
                                                                                                                           institution, using an identification scheme.
1.8           →→→→→                         Identification                <Id>                   [1..1]   Max35Text        Unique and unambiguous identification of a party.                   1.11                                                                                                 M
                                                                                                                           Set of characteristics that applies to the debit side of the
 2.0                        PaymentInformation                          <PmtInf>                 [1..n]   Composed         payment transactions included in the credit transfer                2.0       [1..n]                                                                                     M    Niveau Lot
                                                                                                                           initiation.
                                                                                                                           Unique identification, as assigned by a sending party, to                                                                                                                     Référence du lot.
 2.1          →                PaymentInformationIdentification         <PmtInfId>               [1..1]   Max35Text        unambiguously identify the payment information group within         2.1       [1..1]                                                                                     M    Elle est restituée sur le relevé de compte en cas de comptabilisation par
                                                                                                                           the message.                                                                                                                                                                  lot.
                                                                                                                           Specifies the means of payment that will be used to move the
 2.2          →                PaymentMethod                            <PmtMtd>                 [1..1]   Code                                                                                 2.2       [1..1]    SEPA Usage Rule:Only ‘TRF’ is allowed.                                           M    La valeur "TRF" (pour Credit Transfer) est obligatoire
                                                                                                                           amount of money.
                                                                                                                                                                                                                                                                                                         Indicateur permettant de savoir quel type de comptabilisation appliquer.
                                                                                                                                                                                                                   SEPA Usage Rule:If present and contains ‘true’, batch booking is requested. If        "true" implique une comptabilisation globale,
                                                                                                                           Identifies whether a single entry per individual transaction or a
                                                                                                          TrueFalse                                                                                                present and contains ‘false’, booking per transaction is requested.                   "false" une comptabilisation unitaire.
 2.3          →                BatchBooking                             <BtchBookg>              [0..1]                    batch entry for the sum of the amounts of all                       2.3       [0..1]                                                                                     O
                                                                                                          Indicator                                                                                                Usage Rule : If element is not present, pre-agreed customer-to-bank conditions        Si l'indicateur n'est pas renseigné, les conditions définies dans l'accord
                                                                                                                           transactions within the group of a message is requested.
                                                                                                                                                                                                                   apply.                                                                                bilatéral s'appliquent.
                                                                                                                                                                                                                                                                                                         cf § 2.6 “Modes de comptabilisation des opérations"
                                                                                                                                                                                                                   SEPA Usage Rule: Mandatory
                                                                                                          Max15Numeric     Number of individual transactions contained in the payment                                                                                                                    Nombre de transactions du lot
 2.4          →                NumberOfTransactions                     <NbOfTxs>                [0..1]                                                                                        2.4       [1..1]    The validation of this data element depends on pre-agreed customer-to-bank       M
                                                                                                          Text             information group.                                                                                                                                                            Ce nombre permet au PSP d'effectuer un contrôle de cohérence.
                                                                                                                                                                                                                   conditions.
                                                                                                                                                                                                                   SEPA Usage Rule:                                                                      Utilisé pour permettre un contrôle de cohérence. Ce total correspond au
                                                                                                                                                                                                                   Mandatory                                                                             montant du lot.
                                                                                                                           Total of all individual amounts included in the group,                                  The validation of this data element depends on pre-agreed customer-to-bank
 2.5          →                ControlSum                               <CtrlSum>                [0..1]   DecimalNumber                                                                        2.5       [1..1]                                                                                     M
                                                                                                                           irrespective of currencies.                                                             conditions.                                                                           Préconisation : 2 chiffres au maximum après le point pour les décimales
                                                                                                                                                                                                                   SEPA Format Rule :                                                                    significatives.
                                                                                                                                                                                                                   The fractional part has a maximum of two digits                                       cf. paragraphe 2.12 « cumul arithmétique des montants ».
                                                                                                                                                                                                                                                                                                         Cet élément doit être renseigné soit au niveau lot soit au niveau
                                                                                                                                                                                                                   SEPA Usage Rule: ‘Payment Type Information’ must be present                           Transaction mais pas aux deux niveaux.
 2.6          →                PaymentTypeInformation                   <PmtTpInf>               [0..1]   Composed         Set of elements that further specifies the type of transaction.     2.6       [0..1]                                                                                     D
                                                                                                                                                                                                                   either here or under ‘Credit Transfer Transaction Information’.                       Il est recommandé de renseigner la donnée à ce niveau (et non au
                                                                                                                                                                                                                                                                                                         niveau Transaction).
         Guide d’utilisation du CustomerCreditTransferInitiation - V2.6 - 01/2023                                                                                                                                                                                                                                                                                 Page 36
         "pain.001.001.03" CustomerCreditTransferInitiation                                                                                                                    Virement SEPA
                                                                                    Format ISO                                                                                                                                         Exigences SEPA                                                                      Recommandations Françaises
                                                                                                                                                                                                  Index
Index    Or        Level→                  Message Item                      <XML Tag>           Mult          Data Type                                 Definition                                       SEPA Mult                              SEPA Core Requirements                                S*                                 Commentaires
                                                                                                                                                                                                  SEPA
                                                                                                                             Indicator of the urgency or order of importance that the                                                                                                                       Permet de préciser un niveau de priorité pour un paiement qui n'est pas
 2.7          →→                  InstructionPriority                   <InstrPrty>              [0..1]   Code               instructing party would like the instructed party to apply to the    2.7       [0..1]    SEPA Usage Rule:If present, pre-agreed customer-tobank conditions apply.         O    prioritaire par nature (nature définie en Category Purpose). Cette donnée
                                                                                                                             processing of the instruction.                                                                                                                                                 est soumise à un accord bilatéral.
                                                                                                                             Agreement under which or rules under which the transaction
 2.8          →→                  ServiceLevel                          <SvcLvl>                 [0..1]   Composed                                                                                2.8       [0..1]    SEPA Usage Rule:Usage is recommended.                                            O    Permet de définir un scheme complet ou une pratique bancaire.
                                                                                                                             should be processed.
                                                                                                          ExternalService    Specifies a pre-agreed service or level of service between the                           (AT-40 Identification code of the Scheme)
 2.9    {Or   →→→                       Code                            <Cd>                     [1..1]                                                                                           2.9       [1..1]                                                                                     R    Seule la valeur "SEPA" est autorisée.
                                                                                                          Level1Code         parties, as published in an external service level code list.                            SEPA Usage Rule:Only ‘SEPA’ is allowed.
                                                                                                                                                                                                                                                                                                            Code permettant d'identifier un type de service.
                                                                                                                                                                                                                      (AT-45 Category purpose of the Credit transfer)
                                                                                                                             Specifies the high level purpose of the instruction based on a                                                                                                                 cf § 2.10.1 “L'identification du type de service associé au paiement -
2.14          →→                  CategoryPurpose                       <CtgyPurp>               [0..1]   Composed                                                                                2.14      [0..1]    SEPA Usage Rule:Depending on the agreement between the Originator and the        O
                                                                                                                             set of pre-defined categories.                                                                                                                                                 "PaymentTypeInformation".
                                                                                                                                                                                                                      Originator Bank, ‘Category Purpose’ may be forwarded to the Beneficiarfy Bank.
                                                                                                                                                                                                                                                                                                            Cette donnée est soumise à un accord bilatéral.
                                                                                                          ExternalCategory   Category purpose, as published in an external category
2.15    {Or   →→→                       Code                            <Cd>                     [1..1]                                                                                           2.14                                                                                                 R
                                                                                                          Purpose1Code       purpose code list.
                                                                                                                                                                                                                                                                                                            Les ordres de paiement peuvent être donnés au PSP pour une exécution
                                                                                                                             Date at which the initiating party requests the clearing agent to                                                                                                              immédiate ou à une date ultérieure. Cette date correspond à la date
2.17          →                RequestedExecutionDate                   <ReqdExctnDt>            [1..1]   ISODate                                                                                 2.15      [1..1]    SEPA Usage Rule: AT-07 The Requested Execution Date of the instruction.          M
                                                                                                                             process the payment.                                                                                                                                                           d'exécution par le PSP et à sa date de comptabilisation au compte du
                                                                                                                                                                                                                                                                                                            payeur.
                                                                                                                                                                                                                                                                                                            Il s'agit du titulaire du compte à débiter. En raison des contraintes du
                                                                                                                                                                                                                                                                                                            règlement européen UE 2015/847, le PSP remplacera cette information
2.19          →                Debtor                                   <Dbtr>                   [1..1]   Composed           Party that owes an amount of money to the (ultimate) creditor        2.17      [1..1]                                                                                     M    par celle en provenance de sa base clients.
                                                                                                                                                                                                                                                                                                            Seul le nom est requis, sauf accord bilatéral. cf §2.7 "Les différents
                                                                                                                                                                                                                                                                                                            intervenants dans l'ordre de paiement".
                                                                                                                                                                                                                      Mandatory
                                                                                                                             Name by which a party is known and which is usually used to                                                                                                                    Le nom du payeur est requis.
2.19          →→                  Name                                  <Nm>                     [0..1]   Max140Text                                                                              2.18     [1..1]     (AT-02 Name of the Originator)                                                   M
                                                                                                                             identify that party.                                                                                                                                                           Limité à 70 car.
                                                                                                                                                                                                                      SEPA Usage Rule:‘Name’ is limited to 70 characters in length.
                                                                                                                             Information that locates and identifies a specific address, as                                                                                                                 Obligatoire uniquement lorsque le PSP du bénéficiaire est situé dans un
2.19          →→                  PostalAddress                           <PstlAdr>              [0..1]   Composed                                                                                2.19     [0..1]     (AT-03 Address of the Originator)                                                D
                                                                                                                             defined by postal services                                                                                                                                                     pays ou un territoire de la zone SEPA hors EEE (par exemple la Suisse).
2.19          →→                  Identification                          <Id>                   [0..1]   Composed           Unique and unambiguous identification of a party.                    2.30     [0..1]     (AT-10 Originator Identification Code)                                           O
2.19    {Or   →→→                       OrganisationIdentification        <OrgId>                [1..1]   Composed           Unique and unambiguous way to identifying an organisation.           2.31     [1..1]     SEPA Usage Rule:Either ‘BIC or BEI’ or one occurrence of ‘Other’ is allowed.     R
                                                                                                                             Code allocated to organisations by the ISO 9362 Registration
                                                                                                                             Authority, under an international identification scheme, as
2.19          →→→→                        BICOrBEI                      <BICOrBEI>               [0..1]   BICIdentifier      described in the last version of the standard ISO 9362               2.31                                                                                                 D
                                                                                                                             Banking (Banking telecommunication messages, Bank
                                                                                                                             Identifier Codes)
                                                                                                                             Unique identification of an agent, as assigned by an
2.19          →→→→                        Other                         <Othr>                   [0..n]   Composed                                                                                2.31                                                                                                 D
                                                                                                                             institution, using an identification scheme.
2.19          →→→→→                         Identification                <Id>                   [1..1]   Max35Text          Unique and unambiguous identification of a party.                    2.31                                                                                                 M
                                                                                                                             Unambiguous identification of the account of the debtor to
2.20          →                DebtorAccount                            <DbtrAcct>               [1..1]   Composed                                                                                2.35      [1..1]    (AT-01 The IBAN of the account of the Originatorr)                               M    Numéro de compte du payeur.
                                                                                                                             which a debit entry will be posted as a result of the transaction.
                                                                                                                             Unique and unambiguous identification of the account
2.20          →→                  Identification                          <Id>                   [1..1]   Composed                                                                                2.36     [1..1]     SEPA Usage Rule:Only IBAN is allowed.                                            M
                                                                                                                             between the account owner and the account servicer.
                                                                                                                             International Bank Account Number (IBAN) - identifier used
                                                                                                          IBANIdentifier
2.20    {Or   →→→                       IBAN                            <IBAN>                   [1..1]                      internationally by financial institutions to uniquely identify the   2.36                                                                                                 R    IBAN obligatoire
                                                                                                          Max34Text
                                                                                                                             account of a customer.
2.20          →→                  Currency                              <Ccy>                    [0..1]   CurrencyCode       Identification of the currency in which the account is held          2.38     [0..1]                                                                                      O    Devise du compte
                                                                                                                                                                                                                                                                                                            PSP du payeur.
2.21          →                DebtorAgent                              <DbtrAgt>                [1..1]   Composed           Financial institution servicing an account for the debtor.           2.40      [1..1]                                                                                     M
                                                                                                                                                                                                                                                                                                            Son identification par un BIC est conseillée.
                                                                                                                             Unique and unambiguous identifier of a financial institution, as
2.21          →→                        FinancialInstitutionIdentification <FinInstnId>          [1..1]   Composed           assigned under an internationally recognised or proprietary          2.41     [1..1]     SEPA Usage Rule:Either BIC or ‘Other/Identification’ must be used.               M
                                                                                                                             identification scheme.
                                                                                                                                                                                                                                                                                                            cf.§ 3.2.1.2."Contenu des éléments « DebtorAgent » et
2.21          →→→                          BIC                          <BIC>                    [0..1]   BICIdentifier      Bank Identifier Code.                                                2.42     [0..1]     (AT-06 BIC code of the Originator Bank)                                          A
                                                                                                                                                                                                                                                                                                            « CreditorAgent »"
                                                                                                                             Unique identification of an agent, as assigned by an
2.21          →→→                          Other                        <Othr>                   [0..1]   Composed                                                                                2.46     [0..1]                                                                                      D    Utilisé obligatoirement lorsque l'élément BIC n'est pas renseigné
                                                                                                                             institution, using an identification scheme.
2.21          →→→→                             Identification           <Id>                     [1..1]   Max35Text          Unique and unambiguous identification of a person                    2.47     [1..1]     SEPA Usage Rule:Only ‘NOTPROVIDED’ is allowed.                                   M
                                                                                                                                                                                                                                                                                                            Il s'agit du donneur d'ordre initial. Il est recommandé de l'utiliser à ce
                                                                                                                             Ultimate party that owes an amount of money to the (ultimate)                                                                                                                  niveau quand cela est possible (plutôt qu'au niveau Transaction) pour
2.23          →                UltimateDebtor                           <UltmtDbtr>              [0..1]   Composed                                                                                2.52      [0..1]                                                                                     O
                                                                                                                             creditor                                                                                                                                                                       qu'il soit restitué sur le relevé de compte dans le cas d'un débit global. cf
                                                                                                                                                                                                                                                                                                            §2.7 “Les différents intervenants dans l’ordre de paiement”.
                                                                                                                             Name by which a party is known and which is usually used to                              (AT-08 Name of the Originator Reference Party)                                        Nom du payeur d'origine est recommandé.
2.23          →→                  Name                                  <Nm>                     [0..1]   Max140Text                                                                              2.53     [0..1]                                                                                      A
                                                                                                                             identify that party.                                                                     SEPA Usage Rule:‘Name’ is limited to 70 characters in length.                         Limité à 70 car.
                                                                                                                                                                                                                      SEPA Usage Rule:Only ‘SLEV’ is allowed.
                                                                                                          ChargeBearer       Specifies which party/parties will bear the charges associated                                                                                                                 Répartition des frais
2.24          →                ChargeBearer                             <ChrgBr>                 [0..1]                                                                                           2.60      [0..1]    SEPA Usage Rule:It is recommended that this element be specified at ‘Payment     O
                                                                                                          Type1Code          with the processing of the payment transaction.                                                                                                                                Seule la valeur "SLEV" est autorisée
                                                                                                                                                                                                                      Information’ level.
         Guide d’utilisation du CustomerCreditTransferInitiation - V2.6 - 01/2023                                                                                                                                                                                                                                                                                    Page 37
         "pain.001.001.03" CustomerCreditTransferInitiation                                                                                                                  Virement SEPA
                                                                                    Format ISO                                                                                                                                          Exigences SEPA                                                                     Recommandations Françaises
                                                                                                                                                                                                 Index
Index    Or        Level→                 Message Item                       <XML Tag>           Mult          Data Type                                 Definition                                       SEPA Mult                               SEPA Core Requirements                               S*                                  Commentaires
                                                                                                                                                                                                 SEPA
                               CreditTransfer                                                                                Set of elements used to provide information on the
2.27          →                                                         <CdtTrfTxInf>            [1..n] Composed                                                                                 2.63      [1..n]                                                                                      M    Niveau Transaction
                               TransactionInformation                                                                        individual transaction(s) included in the message.
2.28          →→                  PaymentIdentification                 <PmtId>                  [1..1]   Composed           Set of elements used to reference a payment instruction.            2.64       [1..1]                                                                                     M    Références de l'opération
                                                                                                                                                                                                                                                                                                            Référence de l'opération
                                                                                                                                                                                                                                                                                                            Si cette référence est présente, c'est elle qui est prioritairement restituée
                                                                                                                             Unique identification as assigned by an instructing party for an
2.29          →→→                     InstructionIdentification         <InstrId>                [0..1]   Max35Text                                                                              2.65       [0..1]                                                                                     O    au donneur d'ordre sur le relevé de compte en cas de comptabilisation
                                                                                                                             instructed party to unambiguously identify the instruction.
                                                                                                                                                                                                                                                                                                            unitaire. Si elle est absente, c'est la référence EndToEnd qui est
                                                                                                                                                                                                                                                                                                            restituée.
                                                                                                                             Unique identification assigned by the initiating party to
                                                                                                                             unumbiguously identify the transaction. This identification is
2.30          →→→                     EndToEndIdentification            <EndToEndId>             [1..1]   Max35Text                                                                              2.66       [1..1]    (AT-41 Originator’s Reference to the Credit transfer)                            M    Référence de bout-en-bout qui est restituée au bénéficiaire.
                                                                                                                             passed on, unchanged, throughout the entire end-to-end
                                                                                                                             chain.
                                                                                                                                                                                                                      SEPA Usage Rule: 'Payment Type Information' must be present either here or            Cet élément doit être renseigné soit au niveau lot soit au niveau
2.31          →→                  PaymentTypeInformation                <PmtTpInf>               [0..1]   Compsoed           Set of elements used to further specify the type of transaction.    2.67       [0..1]    directly under ‘Payment Information’.                                            D    Transaction mais pas aux deux niveaux.
                                                                                                                                                                                                                                                                                                            Il est recommandé de renseigner la donnée au niveau lot.
                                                                                                                             Indicator of the urgency or order of importance that the                                                                                                                       Permet de préciser un niveau de priorité pour un paiement qui n'est pas
2.32          →→→                     InstructionPriority               <InstrPrty>              [0..1]   Priority2Code      instructing party would like the instructed party to apply to the   2.68       [0..1]                                                                                     O    prioritaire par nature (nature définie en Category Purpose). Cette donnée
                                                                                                                             processing of the instruction.                                                                                                                                                 est soumise à un accord bilatéral.
                                                                                                                             Agreement under which or rules under which the transaction
2.33          →→→                     ServiceLevel                      <SvcLvl>                 [0..1]   Composed                                                                               2.69       [0..1]    SEPA Usage Rule:Usage is recommended.                                            O    Permet de définir un scheme complet ou une pratique bancaire.
                                                                                                                             should be processed.
                                                                                                          ExternalService    Specifies a pre-agreed service or level of service between the                           (AT-40 Identification code of the Scheme). SEPA Usage Rule:Only ‘SEPA’ is
2.34    {Or   →→→→                        Code                          <Cd>                     [1..1]                                                                                          2.70       [1..1]                                                                                     R    Seule la valeur "SEPA" est autorisée.
                                                                                                          Level1Code         parties, as published in an external service level code list.                            allowed.
                                                                                                                                                                                                                                                                                                            Code permettant d'identifier un type de service.
                                                                                                                                                                                                                      (AT-45 Category purpose of the Credit transfer)
                                                                                                                             Specifies the high level purpose of the instruction based on a                                                                                                                 cf § 2.10.1 “L'identification du type de service associé au paiement -
2.39          →→→                     CategoryPurpose                   <CtgyPurp>               [0..1]   Composed                                                                               2.75       [0..1]    SEPA Usage Rule:Depending on the agreement between the Originator and the        O
                                                                                                                             set of pre-defined categories.                                                                                                                                                 "PaymentTypeInformation".
                                                                                                                                                                                                                      Originator Bank, ‘Category Purpose’ may be forwarded to the Beneficiarfy Bank.
                                                                                                                                                                                                                                                                                                            Cette donnée est soumise à un accord bilatéral.
                                                                                                          ExternalCategory   Category purpose, as published in an external category
2.40    {Or   →→→→                        Code                          <Cd>                     [1..1]                                                                                          2.75.1                                                                                                R
                                                                                                          Purpose1Code       purpose code list.
                                                                                                                             Amount of money to be moved between the debtor and
                                                                        <Amt>                             CurrencyAnd
2.42          →→                  Amount                                                         [1..1]                      creditor, before deduction of charges, expressed in the             2.76       [1..1]                                                                                     M    cf §2.11 “les montants”.
                                                                                                          Amount
                                                                                                                             currency as ordered by the initiating party.
                                                                                                                                                                                                                      (AT-04 Amount of the Credit Transfer in Euro)
                                                                                                                             Amount of money to be moved between the debtor and
                                                                                                          CurrencyAnd                                                                                                 SEPA Usage Rule:Only ‘EUR’ is allowed.                                                Pour les virements SEPA, ”EUR” obligatoire, le montant doit être de 0.01
2.43    {Or   →→→                   InstructedAmount                    <InstdAmt>               [1..1]                      creditor, before deduction of charges, expressed in the             2.77       [1..1]                                                                                     R
                                                                                                          Amount                                                                                                      SEPA Usage Rule:Amount must be 0.01 or more and 999999999.99 or less.                 au minimum et de 999999999.99 au maximum
                                                                                                                             currency as ordered by the initiating party.
                                                                                                                                                                                                                      Format Rule: The fractional part has a maximum of two digits.
                                                                                                                                                                                                                                                                                                            Il s'agit du donneur d'ordre initial. Il est recommandé de ne pas l'utiliser à
                                                                                                                             Ultimate party that owes an amount of money to the (ultimate)                                                                                                                  ce niveau mais au niveau Lot (Index 2.23) pour qu'il soit restitué sur le
2.70          →→                  UltimateDebtor                        <UltmtDbtr>              [0..1]   Composed                                                                               2,82       [0..1]                                                                                     O
                                                                                                                             creditor.                                                                                                                                                                      relevé de compte dans le cas d'un débit global. cf §2.7 “Les différents
                                                                                                                                                                                                                                                                                                            intervenants dans l’ordre de paiement” .
                                                                                                                             Name by which a party is known and which is usually used to                              (AT-08 Name of the Originator Reference Party)                                        Nom du payeur d'origine
2.70          →→→                     Name                              <Nm>                     [0..1]   Max140Text                                                                             2.83      [0..1]                                                                                      A
                                                                                                                             identify that party.                                                                     SEPA Usage Rule:‘Name’ is limited to 70 characters in length.                         Limité à 70 car.
                                                                                                                                                                                                                                                                                                            Si utilisé, seul le BIC doit être renseigné et le PSP du donneur d'ordre
                                                                                                                                                                                                                      (AT-23 BIC of the beneficiary Bank)
                                                                                                                                                                                                                                                                                                            peut explicitement en demander la fourniture quand au moins un des
2.77          →→                  CreditorAgent                         <CdtrAgt>                [0..1]   Composed           Financial institution servicing an account for the creditor.        2.96       [0..1]                                                                                     O    deux PSP est situé en dehors de l'Espace Economique Européen.
                                                                                                                                                                                                                      SEPA Usage Rule:Only BIC is allowed.
                                                                                                                                                                                                                                                                                                            cf §2.7 “Les différents intervenants dans l’ordre de paiement”.
                                                                                                                                                                                                                      If the BIC is not indicated 'Creditor Agent' structure is not to be used.
                                                                                                                             Unique and unambiguous identifier of a financial institution, as
2.77          →→→                     FinancialInstitutionIdentification <FinInstnId>            [1..1]   Composed           assigned under an internationally recognised or proprietary         2.96                                                                                                  M    Identifiant du PSP du bénéficiaire
                                                                                                                             identification scheme.
2.77          →→→→                        BIC                           <BIC>                    [0..1]   BICIdentifier      Bank Identifier Code.                                               2.96                                                                                                  R    BIC du PSP du bénéficiaire
2.79          →→                  Creditor                              <Cdtr>                   [0..1]   Composed           Party to which an amount of money is due.                           2.98       [1..1]    Mandatory                                                                        R    Obligatoire. cf §2.7 “Les différents intervenants dans l’ordre de paiement”.
                                                                                                                                                                                                                      Mandatory
                                                                                                                             Name by which a party is known and which is usually used to                                                                                                                    Nom du bénéficiaire (obligatoire).
2.79          →→→                     Name                              <Nm>                     [0..1]   Max140Text                                                                             2.99      [1..1]     (AT-21 Name of the Beneficiary                                                   M
                                                                                                                             identify that party.                                                                                                                                                           Limité à 70 car.
                                                                                                                                                                                                                      SEPA Usage Rule:‘Name’ is limited to 70 characters in length.
2.79          →→→                     Identification                    <Id>                     [0..1]   Composed           Unique and unambiguous identification of a party.                   2.111     [0..1]     (AT-24 Beneficiary Identification Code)                                          O
2.79    {Or   →→→→                       OrganisationIdentification     <OrgId>                  [1..1]   Composed           Unique and unambiguous way to identify an organisation.             2.112     [1..1]     SEPA Usage Rule:Either ‘BIC or BEI’ or one occurrence of ‘Other’ is allowed.     R    Un seul sous element de "OrganisationIdentification" est autorisé.
                                                                                                                             Code allocated to organisations by the ISO 9362 Registration
                                                                                                                             Authority, under an international identification scheme, as
2.79          →→→→→→                     BICOrBEI                       <BICOrBEI>               [0..1]   BICIdentifier      described in the last version of the standard ISO 9362              2.112                                                                                                 D
                                                                                                                             Banking (Banking telecommunication messages, Bank
                                                                                                                             Identifier Codes)
                                                                                                                             Unique identification of an agent, as assigned by an
2.79          →→→→→                      Other                          <Othr>                   [0..n]   Composed                                                                               2.112                                                                                                 D
                                                                                                                             institution, using an identification scheme.
2.79          →→→→→→                         Identification               <Id>                   [1..1]   Max35Text          Unique and unambiguous identification of a party.                   2.112                                                                                                 M
         Guide d’utilisation du CustomerCreditTransferInitiation - V2.6 - 01/2023                                                                                                                                                                                                                                                                                     Page 38
         "pain.001.001.03" CustomerCreditTransferInitiation                                                                                                                   Virement SEPA
                                                                                    Format ISO                                                                                                                                        Exigences SEPA                                                                     Recommandations Françaises
                                                                                                                                                                                                 Index
Index    Or         Level→                Message Item                       <XML Tag>            Mult         Data Type                                Definition                                       SEPA Mult                             SEPA Core Requirements                                 S*                                Commentaires
                                                                                                                                                                                                 SEPA
                                                                                                                            Unambiguous identification of the account of the creditor to                             Mandatory.
                                                                                                                                                                                                                                                                                                           Obligatoire. Numéro du compte du bénéficiaire
2.80           →→                 CreditorAccount                       <CdtrAcct>               [0..1]   Composed          which a credit entry will be posted as a result of the payment       2.116     [1..1]    (AT-20 AT-20 The IBAN of the account of the Beneficiary).                        R
                                                                                                                                                                                                                                                                                                           Seul l'IBAN est autorisé.
                                                                                                                            transaction.                                                                             SEPA Usage Rule:Only IBAN is allowed.
                                                                                                                            Unique and unambiguous identification of the account
2.80           →→→                    Identification                      <Id>                   [1..1]          Composed                                                                        2.116                                                                                                M
                                                                                                                            between the account owner and the account servicer.
                                                                                                                            International Bank Account Number (IBAN) - identifier used
2.80    {Or    →→→→                       IBAN                          <IBAN>                   [1..1] IBANIdentifier      internationally by financial institutions to uniquely identify the   2.116                                                                                                R    IBAN du compte du bénéficiaire
                                                                                                                            account of a customer.
                                                                                                                                                                                                                                                                                                           Recommandée si différente du creditor.
2.81           →→                 UltimateCreditor                      <UltmtCdtr>              [0..1]   Composed          Ultimate party to which an amount of money is due.                   2.117     [0..1]                                                                                     O
                                                                                                                                                                                                                                                                                                           cf §2.7 “Les différents intervenants dans l’ordre de paiement”.
                                                                                                                            Name by which a party is known and which is usually used to                              (AT-28 Name of the Beneficiary Reference Party)                                       Nom du bénéficiaire final.
2.81           →→→                    Name                              <Nm>                     [0..1]   Max140Text                                                                             2.118    [0..1]                                                                                      A
                                                                                                                            identify that party.                                                                     SEPA Usage Rule:‘Name’ is limited to 70 characters in length.                         Limité à 70 car.
2.81           →→→                    Identification                    <Id>                     [0..1]   Composed          Unique and unambiguous identification of a party.                    2.120    [0..1]     (AT-29 Identification code of the beneficiary Reference Party)                   O    Identification du bénéficiaire final
2.81     {Or   →→→→                      OrganisationIdentification     <OrgId>                  [1..1]   Composed          Unique and unambiguous way to identify an organisation.              2.121    [1..1]     SEPA Usage Rule: Either ‘BIC or BEI’ or one occurrence of ‘Other’ is allowed.    R    Un seul sous element de "OrganisationIdentification" est autorisé.
                                                                                                                            Code allocated to organisations by the ISO 9362 Registration
                                                                                                                            Authority, under an international identification scheme, as
2.81           →→→→→→                    BICOrBEI                       <BICOrBEI>               [0..1]   BICIdentifier     described in the last version of the standard ISO 9362               2.121                                                                                                D
                                                                                                                            Banking (Banking telecommunication messages, Bank
                                                                                                                            Identifier Codes)
                                                                                                                            Unique identification of an agent, as assigned by an
2.81           →→→→→                     Other                          <Othr>                   [0..n]   Composed                                                                               2.121                                                                                                D
                                                                                                                            institution, using an identification scheme.
2.81           →→→→→→                        Identification               <Id>                   [1..1]   Max35Text         Unique and unambiguous identification of a party.                    2.121                                                                                                M
                                                                                                                            Underlying reason for the payment transaction.
                                                                                                                            Usage: Purpose is used by the end-customers, that is initiating
                                                                                                                            party, (ultimate) debtor, (ultimate) creditor to provide                                                                                                                       Nature du paiement transmise jusqu'au bénéficiaire final.
2.86           →→                 Purpose                               <Purp>                   [0..1]   Composed                                                                               2.127     [0..1]    (AT-44 Purpose of the Credit Transfer)                                           O
                                                                                                                            information concerning the nature of the payment. Purpose is                                                                                                                   cf §2.10.2 “Identification de la nature du paiement - "Purpose".
                                                                                                                            a content element, which is not used for processing by any of
                                                                                                                            the agents involved in the payment chain.
                                                                                                          External          Underlying reason for the payment transaction, as published in
2.87    {Or    →→→                    Code                              <Cd>                     [1..1]                                                                                          2.128     [1..1]                                                                                     R
                                                                                                          Purpose1Code      an external purpose code list.
                                                                                                                            Information needed due to regulatory and statutory                                                                                                                             Limité à une seule occurrence.
2.89           →→                 RegulatoryReporting                   <RgltryRptg>             [0..10] Composed                                                                                2.130    [0..10]                                                                                     D
                                                                                                                            requirements.                                                                                                                                                                  cf § 2.13 "Déclaration à la balance des paiements"
                                                                                                                            Set of elements used to provide details on the regulatory
2.89           →→→                    Details                           <Dtls>                   [0..n]   Composed                                                                               2.130                                                                                                R
                                                                                                                            reporting information.
                                                                                                                            Specifies the nature, purpose, and reason for the transaction
2.89           →→→→                       Code                          <Cd>                     [0..1]   Max10Text         to be reported for regulatory and statutory requirements in a        2.130                                                                                                R    Code économique
                                                                                                                            coded form.
                                                                                                                            Information supplied to enable the matching of an entry with                             (AT-05 The Remittance Information sent by the Originator to the Beneficiary in        Motif de paiement
2.98           →→                 RemittanceInformation                 <RmtInf>                 [0..1]   Composed          the items that the transfer is intended to settle, such as           2.133     [0..1]    the Credit Transfer Instruction)                                                 O    Un seul des deux éléments "Unstructured" ou "Structured" peut être
                                                                                                                            commercial invoices in an accounts' receivable system.                                   SEPA Usage Rule:Either ‘Structured’ or ‘Unstructured’, may be present.                renseigné.
                                                                                                                            Information supplied to enable the matching/reconciliation of                                                                                                                  Motif du paiement non structuré
                                                                                                                                                                                                                     SEPA Usage Rule:‘Unstructured’ may carry structured remittance information, as
                                                                                                                            an entry with the items that the payment is intended to settle,                                                                                                                Sauf en cas d'usage d'une référence structurée la forme non structurée
2.99           →→→                    Unstructured                      <Ustrd>                  [0..n]   Max140Text                                                                             2.134     [0..1]    agreed between the Originator and the beneficiary                                A
                                                                                                                            such as commercial invoices in an accounts' receivable                                                                                                                         est recommandée
                                                                                                                                                                                                                     Format Rule: Only one occurrence of ‘Unstructured’ is allowed.
                                                                                                                            system, in an unstructured form.                                                                                                                                               Une seule occurrence est autorisée
                                                                                                                                                                                                                                                                                                           Motif du paiement structuré
                                                                                                                            Information supplied to enable the matching/reconciliation of
                                                                                                                                                                                                                     SEPA Usage Rule:‘Structured’ can be used, provided the tags and the data              Une seule occurrence est autorisée.
                                                                                                                            an entry with the items that the payment is intended to settle,
2.100          →→→                    Structured                        <Strd>                   [0..n]   Composed                                                                               2.135     [0..1]    within the ‘Structured’ element do not exceed 140 characters in length.          D
                                                                                                                            such as commercial invoices in an accounts' receivable
                                                                                                                                                                                                                     Format Rule: Only one occurrence of ‘Structured’ is allowed.                          A renseigner uniquement si "Unstructured" n'est pas renseignée
                                                                                                                            system, in a structured form.
                                                                                                                                                                                                                     SEPA Usage Rule:When present, the Debtor Bank is not obliged to validate the          Référence donnée par le bénéficiaire
                                          CreditorReferenceInformatio <CdtrRefInf>                                          Reference information provided by the creditor to allow the
2.120          →→→→                                                                              [0..1]   Composed                                                                               2.138     [0..1]    reference information.                                                           O    En cas d'utilisation de cette donnée, les éléments "Type" et "Reference"
                                          n                                                                                 identification of the underlying documents.
                                                                                                                                                                                                                     SEPA Usage Rule:When used, both ‘Type’ and ‘Reference’ must be present.               doivent être présents.
2.121          →→→→→                            Type                    <Tp>                     [0..1]   Composed          Specifies the type of creditor reference.                            2.139     [1..1]    SEPA Usage Rule:Mandatory if 'Creditor Reference Information' is used.           R    Type de référence
2.122          →→→→→→                              CodeOrProprietary    <CdOrPrtry>              [1..1]   Composed          Coded or proprietary format creditor reference type.                 2.140     [1..1]                                                                                     M
                                                                                                          Document                                                                                                                                                                                         La valeur 'SCOR' est obligatoire
2.123   {Or    →→→→→→→                                 Code             <Cd>                     [1..1]                     Type of creditor reference, in a coded form.                         2.141     [1..1]    Usage Rule :Only ‘SCOR’ is allowed.                                              R
                                                                                                          Type3Code                                                                                                                                                                                        (StructuredCOmmunicationReference)
         Guide d’utilisation du CustomerCreditTransferInitiation - V2.6 - 01/2023                                                                                                                                                                                                                                                                                 Page 39
          "pain.001.001.03" CustomerCreditTransferInitiation                                                                                                              Virement SEPA
                                                                                     Format ISO                                                                                                                                     Exigences SEPA                                                                        Recommandations Françaises
                                                                                                                                                                                               Index
 Index    Or     Level→                    Message Item                       <XML Tag>           Mult         Data Type                              Definition                                       SEPA Mult                              SEPA Core Requirements                                    S*                              Commentaires
                                                                                                                                                                                               SEPA
                                                                                                                           Unique reference, as assigned by the creditor, to
                                                                                                                           unambiguously refer to the payment transaction.
                                                                                                                           Usage: If available, the initiating party should provide this                           SEPA Usage Rule:Mandatory if 'Creditor Reference Information' is used.
                                                                                                                           reference in the structured remittance information, to enable                           SEPA Usage Rule:If a Creditor Reference contains a check digit, the receiving
                                                                                                                           reconciliation by the creditor upon receipt of the amount of                            bank is not required to validate this.
                                                                                                                                                                                                                                                                                                             Référence du virement SEPA donné par le bénéficiaire.
 2.126         →→→→→                          Reference                  <Ref>                    [0..1]   Max35Text       money.                                                              2.144     [1..1]    SEPA Usage Rule:If the receiving bank validates the check digit and if this          R
                                                                                                                                                                                                                                                                                                             Il n'y a pas de controle de la clé
                                                                                                                           If the business context requires the use of a creditor reference                        validation fails, the bank may continue its processing and send the transaction to
                                                                                                                           or a payment remit identification, and only one identifier can be                       the next party in the chain.
                                                                                                                           passed through the end-to-end chain, the creditor's reference                           SEPA Usage Rule:RF Creditor Reference may be used (ISO 11649)
                                                                                                                           or payment remittance identification should be quoted in the
                                                                                                                           end-to-end transaction identification.
* S pour STATUT : M = Mandatory (Obligatoire), R = Requis (rendu obligatoire), O = Optionnel, D = Dépendant, A = Advised (Recommandé), N = Non utilisé, N' = Non traité mais véhiculé si les systèmes le permettent
          Guide d’utilisation du CustomerCreditTransferInitiation - V2.6 - 01/2023                                                                                                                                                                                                                                                                              Page 40
```

## § 4, 1. Exemple de Virement Eligible SEPA (p. 101-103, partie 4)

```
    1. Exemple de Virement Eligible SEPA
A noter :
Dans cet exemple, la colonne « Index » fait référence aux index ISO et la colonne « SEPA Mult. » reprend
la multiplicité des Implementation Guidelines de l’EPC.
Exemple d'une remise de 187 654,32 EUR composée de trois virements éligibles SEPA :
   • Un virement de 70 000 EUR à destination de l’Italie,
   • Un virement de 30 000 EUR à destination de la Belgique,
   • Et un virement de 87 654,32 EUR à destination de la France.
                                                                                 SEPA          Exemple Virement
 Index   Or                         Message Item                  <XML Tag>               S*
                                                                                 Mult.         Eligible SEPA
  1.0                 GroupHeader                                <GrpHdr>        [1..1]   M
  1.1          →          MessageIdentification                  <MsgId>         [1..1]   M    ABC/060928/CCT001
  1.2          →          CreationDateTime                       <CreDtTm>       [1..1]   M    2006-09-28T14:07:00
  1.6          →          NumberOfTransactions                   <NbOfTxs>       [1..1]   M    3
  1.7          →          ControlSum                             <CtrlSum>       [1..1]   R    187654.32
  1.8          →          InitiatingParty                        <InitgPty>      [1..1]   M
  1.8          →→           Name                                 <Nm>            [0..1]   A    Franz Holzapfel SARL
  2.0                 PaymentInformation                         <PmtInf>        [1..n]   M
  2.1          →          PaymentInformationIdentification       <PmtInfId>      [1..1]   M    abcdef 12345
  2.2          →          PaymentMethod                          <PmtMtd>        [1..1]   M    TRF
  2.3          →          BatchBooking                           <BtchBookg>     [0..1]   O    false
  2.4          →          NumberOfTransactions                   <NbOfTxs>       [1..1]   M    3
  2.5          →          ControlSum                             <CtrlSum>       [1..1]   R    187654.32
  2.6          →          PaymentTypeInformation                 <PmtTpInf>      [0..1]   R
  2.8          →→           ServiceLevel                         <SvcLvl>        [0..1]   O
  2.9    {Or   →→→             Code                              <Cd>            [1..1]   R    SEPA
  2.17         →          RequestedExecutionDate                 <ReqdExctnDt>   [1..1]   M    2007-09-29
  2.19         →          Debtor                                 <Dbtr>          [1..1]   M
  2.19         →→           Name                                 <Nm>            [1..1]   R    Franz Holzapfel SARL
  2.20         →          DebtorAccount                          <DbtrAcct>      [1..1]   M
  2.20         →→           Identification                       <Id>            [1..1]   M
                                                                                               FR76300213621000123
  2.20   {Or   →→→             IBAN                              <IBAN>          [1..1]   M
                                                                                               45678247
  2.21         →          DebtorAgent                            <DbtrAgt>       [1..1]   M
                            FinancialInstitutionIdentificatio
  2.21         →→                                                <FinInstnId>    [1..1]   M
                      n
  2.21   {Or   →→→             BIC                               <BIC>           [0..1]   A    BKFRFRPP
  2.24         →          ChargeBearer                           <ChrgBr>        [0..1]   O    SLEV
                       CreditTransferTransactionInfor
  2.27         →                                                 <CdtTrfTxInf>   [1..n]   M
                      mation
  2.28         →→           PaymentIdentification                <PmtId>         [1..1]   M
                                                                                                                      ABC/060928/CCT00   ABC/060928/CCT001/
  2.29         →→→             InstructionIdentification         <InstrId>       [0..1]   O    ABC/060928/CCT001/1
                                                                                                                      1/2                3
                                                                                                                      ABC/ABC-           ABC/987-AC/2006-09-
  2.30         →→→             EndToEndIdentification            <EndToEndId>    [1..1]   M    ABC/4562/2006-09-08
                                                                                                                      13679/2006-09-15   27
  2.42         →→           Amount                               <Amt>           [1..1]   M
  2.43   {Or   →→→             InstructedAmount                  <InstdAmt>      [1..1]   R    EUR 70000              EUR 30000          EUR 87654.32
  2.77         →→           CreditorAgent                        <CdtrAgt>       [0..1]   O
                               FinancialInstitutionIdentificat
  2.77         →→→                                               <FinInstnId>    [1..1]   M
                      ion
  2.77   {Or   →→→→                BIC                           <BIC>           [1..1]   R
  2.79         →→           Creditor                             <Cdtr>          [1..1]   R
Guide d’utilisation du CustomerCreditTransferInitiation – V2.6 – 01/2023                                                            Page 101
                                                              SEPA           Exemple Virement
 Index   Or                   Message Item      <XML Tag>               S*
                                                              Mult.          Eligible SEPA
  2.79         →→→     Name                    <Nm>           [1..1]    R    DEF Electronics         GHI Semiconductors   ABC Corporation
  2.80         →→      CreditorAccount         <CdtrAcct>     [1..1]    M
  2.80         →→→       Identification        <Id>           [1..1]    M
                                                                             IT60X05428111010000
                                                                                                                          FR14200410100505000
  2.80   {Or   →→→→        IBAN                <IBAN>         [1..1]    R    00123456                BE30001216371411
                                                                                                                          13M02606
  2,89         →→      RegulatoryReporting     <RgltryRptg>   [0..10]   D
  2.89         →→→       Details               <Dtls>         [0..1]    R
  2.89         →→→→        Code                <Cd>           [0..1]    R    E01
  2.98         →→      RemittanceInformation   <RmtInf>       [0..1]    O
                                                                                                     Commercial invoice   Commercial invoice
                                                                             Commercial invoice
  2.99         →→→       Unstructured          <Ustrd>        [0..1]    O                            ABC-13679 dated      987-AC dated 2006-09-
                                                                             4562 dated 2006-09-08
                                                                                                     2006-09-15           27
<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<Document xmlns="urn:iso:std:iso:20022:tech:xsd:pain.001.001.03">
<CstmrCdtTrfInitn>
    <GrpHdr>
      <MsgId>ABC/060928/CCT001</MsgId>
      <CreDtTm>2006-09-28T14:07:00</CreDtTm>
      <NbOfTxs>3</NbOfTxs>
      <CtrlSum>187654.32</CtrlSum>
      <InitgPty>
        <Nm>Franz Holzapfel SARL</Nm>
      </InitgPty>
    </GrpHdr>
    <PmtInf>
      <PmtInfId>abcdef 12345</PmtInfId>
      <PmtMtd>TRF</PmtMtd>
      <BtchBookg>false</BtchBookg>
      <NbOfTxs>3</NbOfTxs>
      <CtrlSum>187654.32</CtrlSum>
      <PmtTpInf>
        <SvcLvl>
          <Cd>SEPA</Cd>
        </SvcLvl>
      </PmtTpInf>
      <ReqdExctnDt>2007-09-29</ReqdExctnDt>
      <Dbtr>
        <Nm>Franz Holzapfel SARL</Nm>
      </Dbtr>
      <DbtrAcct>
        <Id>
          <IBAN>FR7630021362100012345678247</IBAN>
        </Id>
      </DbtrAcct>
      <DbtrAgt>
        <FinInstnId>
          <BIC>BKFRFRPP</BIC>
        </FinInstnId>
      </DbtrAgt>
      <ChrgBr>SLEV</ChrgBr>
      <CdtTrfTxInf>
        <PmtId>
          <InstrId>ABC/060928/CCT001/1</InstrId>
          <EndToEndId>ABC/4562/2006-09-08</EndToEndId>
        </PmtId>
        <Amt>
          <InstdAmt Ccy="EUR">70000</InstdAmt>
        </Amt>
        <Cdtr>
          <Nm>DEF Electronics</Nm>
Guide d’utilisation du CustomerCreditTransferInitiation – V2.6 – 01/2023                                             Page 102
        </Cdtr>
        <CdtrAcct>
          <Id>
            <IBAN>IT60X0542811101000000123456</IBAN>
          </Id>
        </CdtrAcct>
        <RgltryRptg>
          <Dtls>
            <Cd>E01</Cd>
          </Dtls>
        </RgltryRptg>
        <RmtInf>
          <Ustrd>Commercial invoice 4562 dated 2006-09-08</Ustrd>
        </RmtInf>
      </CdtTrfTxInf>
      <CdtTrfTxInf>
        <PmtId>
          <InstrId>ABC/060928/CCT001/2</InstrId>
          <EndToEndId>ABC/ABC-13679/2006-09-15</EndToEndId>
        </PmtId>
        <Amt>
          <InstdAmt Ccy="EUR">30000</InstdAmt>
        </Amt>
        <Cdtr>
          <Nm>GHI Semiconductors</Nm>
        </Cdtr>
        <CdtrAcct>
          <Id>
            <IBAN>BE30001216371411</IBAN>
          </Id>
        </CdtrAcct>
        <RmtInf>
          <Ustrd>Commercial invoice ABC-13679 dated 2006-09-15</Ustrd>
        </RmtInf>
      </CdtTrfTxInf>
      <CdtTrfTxInf>
        <PmtId>
          <InstrId>ABC/060928/CCT001/3</InstrId>
          <EndToEndId>ABC/987-AC/2006-09-27</EndToEndId>
        </PmtId>
        <Amt>
          <InstdAmt Ccy="EUR">87654.32</InstdAmt>
        </Amt>
        <Cdtr>
          <Nm>ABC Corporation</Nm>
        </Cdtr>
        <CdtrAcct>
          <Id>
            <IBAN>FR1420041010050500013M02606</IBAN>
          </Id>
        </CdtrAcct>
        <RmtInf>
          <Ustrd>Commercial invoice 987-AC dated 2006-09-27</Ustrd>
        </RmtInf>
      </CdtTrfTxInf>
    </PmtInf>
  </CstmrCdtTrfInitn>
</Document>
```
