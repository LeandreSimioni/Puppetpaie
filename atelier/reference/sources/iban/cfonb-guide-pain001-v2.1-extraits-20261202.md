# CFONB — Guide d'utilisation du standard ISO 20022 pour des remises informatisées d'ordres de paiement (`pain.001.001.03`), V2.1, décembre 2013 : extraits

**Transcription** (extraits, mot pour mot, `pdftotext -layout` puis `-raw` pour le tableau de la page 40) du PDF que sert
le CFONB (Comité français d'organisation et de normalisation bancaires), relevé le 02/12/2026 depuis le conteneur :

- servi dans l'archive https://www.cfonb.org/files/fichiers/20131224092447_Guide_utilisation_ISO20022_remises_informatis%C3%83%C2%A9es_dordres_de_paiement__pain.001.001.03__V2.1__2013_12.zip
  (HTTP 200, 2 762 660 octets, sha256 `aca9f8d57e6e7aee8089f804bfb1581fc5ab370b7f368b404ed5aaae87c885b2`), lien de la page
  https://www.cfonb.org/instruments-de-paiement/virement-0 ;
- le PDF qu'elle contient : « Guide utilisation ISO20022 remises informatisées d'ordres de paiement - pain.001.001.03 -
  V2.1 - 2013-12.pdf » (3 891 217 octets, sha256 `295f617db07b2bd9130c76bb7ceaf53e82ac287f3cddd6a6c3cbaff29ae593a8`).

Document d'un organisme privé : l'original (l'archive et le PDF) va dans `reference-privee/sources/iban/` du privé ;
ici n'est que sa transcription (l'apostrophe typographique du texte y est droite, sauf dans la liste des caractères
du § 1.10, où elle est telle que le PDF l'imprime). La version 2.3 (juillet 2019) de ce guide, que nomment les moteurs de recherche, répond
404 au conteneur à ses deux adresses (`/fichiers/…V2.3…pdf`, `/sites/www.cfonb.org/files/documents/…V2.3…pdf`) : la
V2.1 est la dernière que le CFONB serve.

## Page 1

```
             Guide d'utilisation du standard
                       ISO 20022
 POUR DES REMISES INFORMATISEES D'ORDRES
               DE PAIEMENT


           Message « Customer Credit Transfer Initiation »
                        <pain.001.001.03>


Ce guide comprend l'acquisition :
- du virement SEPA
- du virement international ou non SEPA
- du virement de Trésorerie
- du virement Déplacé
- des informations commerciales du service de Factures Acceptées
à Echéance

                                                                           Version : 2.1
                                                                           Date : Décembre 2013
                                                                           Statut : Validé
```

## Page 10, § 1.10 « Caractères autorisés »

```
    1.10.   Caractères autorisés

Les caractères autorisés dans les messages ISO 20022 sont ceux de la norme UTF8. Cependant, les
banques françaises se limitent au jeu de caractères latins, composé de :
abcdefghijklmnopqrstuvwxyz
ABCDEFGHIJKLMNOPQRSTUVWXYZ
0123456789
/-?:().,’+
Espace

Néanmoins, d'autres caractères comme les caractères accentués (é, è, ê, â...) ou des caractères particuliers
(@) peuvent être échangés sous réserve d'accord bilatéral entre la banque et son client. Ces caractères
spécifiques peuvent faire l'objet d'une convention par la banque d'exécution avant l'échange
interbancaire.
Par contre, les caractères qui ne font partie ni des caractères latins cités ci-dessus ni d'une convention
avec la banque d'exécution sont des caractères interdits. Il est recommandé de ne pas utiliser des
caractères tels que le « & » de « Père & Fils » ou « < » ou « > ». L'utilisation de tels caractères peut
amener des rejets des messages.
```

## Page 12, § 2.3 « Rappel sur les caractères autorisés »

```
    2.3.    Rappel sur les caractères autorisés

Les caractères autorisés dans les messages sont définis au chapitre « 1.10 Caractères autorisés » ci-avant.
```

## Pages 39-40, « "pain.001.001.03" CustomerCreditTransferInitiation — Virements SEPA », index 2.98 et 2.99

Colonnes : Index, Message Item, XML Tag, Mult, Data Type, Definition, S*, SEPA Core Requirements, Commentaires.

```
2.98 RemittanceInformation <RmtInf> [0..1] Composed
Information supplied to enable the matching/reconciliation of an entry with the items that the payment is intended to
settle, such as commercial invoices in an accounts' receivable system.
O
(AT-05 Remittance Information)
Usage Rule: Either 'Structured' or 'Unstructured', may be present.
Motif de paiement
Un seul des deux éléments "Unstructured" ou "Structured" peut être
renseigné.

2.99  Unstructured <Ustrd> [0..n] Max140Text
Information supplied to
enable the
matching/reconciliation of an
entry with the items that the
payment is intended to
settle, such as commercial
invoices in an accounts'
receivable system, in an
unstructured form.
A
Usage Rule: 'Unstructured' may carry structured remittance
information, as agreed between the Originator and the beneficiary
Format Rule: Only one occurrence of 'Unstructured' is allowed.
Motif du paiement non structuré
Sauf en cas d'usage d'une référence structurée la forme non structurée
est recommandée
Une seule occurrence est autorisée
```

Le type `Max140Text` est le texte de 140 caractères au plus de la norme ISO 20022 (son nom le dit ; le guide n'en
donne pas la définition : **inférence**, que les *Implementation Guidelines* suisses, `six-ig-credit-transfer-sps2026-extraits-20261202.md`,
disent en toutes lettres : « 140 caractères maximum »).
