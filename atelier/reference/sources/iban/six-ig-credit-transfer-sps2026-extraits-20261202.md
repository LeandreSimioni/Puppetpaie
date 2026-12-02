# SIX — Swiss Payment Standards, *Implementation Guidelines* suisses pour les virements (`pain.001`), SPS 2026 version 2.3 : extraits

**Transcription** (extraits, mot pour mot, `pdftotext -layout`) du PDF que sert SIX (l'opérateur de l'infrastructure des
paiements suisses, qui publie les Swiss Payment Standards), relevé le 02/12/2026 depuis le conteneur :
https://www.six-group.com/dam/download/banking-services/standardization/sps/ig-credit-transfer-sps-2026-fr.pdf (HTTP
200, 4 382 167 octets, sha256 `66cf3bacf7407217f3f32926650282e8fced70dcb6ce5416c25c08aa6d907462`), « SPS 2026 Version
2.3, valable à partir du 14 novembre 2026 », « Version 2.3 – 20.02.2026 ».

Document d'un organisme privé : l'original va dans `reference-privee/sources/iban/` du privé ; ici n'est que sa
transcription (l'apostrophe typographique du texte y est droite ; « […] » marque ce qui est sauté). Ce sont les règles suisses du même message ISO 20022 : elles ne lient pas une banque française. On en
retient ce qu'elles disent du motif non structuré (`Ustrd`), en convergence avec le guide du CFONB
(`cfonb-guide-pain001-v2.1-extraits-20261202.md`).

## Page 16, § 3.1 « Jeu de caractères » (début)

```
3.1      Jeu de caractères
         Dans les messages ISO 20022 XML, seuls les caractères du jeu de caractères Unicode UTF-8
         (format de transformation Unicode 8 bits) doivent être utilisés (le message doit être codé en UTF-
         8, sans BOM – byte order mark, marque d'ordre des bytes).

         Dans les messages XML conformément aux Swiss Payment Standards (SPS), seul un sous-
         ensemble de caractères y est autorisé. Il inclut les caractères imprimables des blocs Unicode
         suivants:

         •       Latin de base (points Unicode U+0020 – U+007E)

         •       Supplément Latin-1 (points Unicode U+00A0 – U+00FF)

         •       Latin étendu A (points Unicode U+0100 – U+017F)
[…]
         Si des caractères non autorisés sont transmis, le message est rejeté. Pour la transmission dans le
         domaine interbancaire (p. ex. SEPA, Swift, etc.), certains caractères doivent être convertis par les
         banques conformément à la table de conversion des caractères externes.
```

## Page 17, § 3.2 « Jeu de caractères pour les éléments de référence »

```
3.2      Jeu de caractères pour les éléments de référence
         Seul un jeu de caractères restreint est admis pour les éléments de référence suivants:

         •   «Message Identification» (A-Level)

         •   «Payment Information Identification» (B-Level)

         •   «Instruction Identification» (C-Level)

         •   «End To End Identification» (C-Level)

         Les caractères admis pour ces éléments sont les suivants:

         •   ABCDEFGHIJKLMNOPQRSTUVWXYZ

         •   abcdefghijklmnopqrstuvwxyz

         •   1234567890

         •   Espaces

         •   Les caractères spéciaux suivants:

          Character Description             Code
              '     Apostrophe              U+0027
              (     Left parenthesis        U+0028
              )     Right parenthesis       U+0029
              +     Plus sign               U+002B
              ,     Comma                   U+002C
              -     Hyphen-minus            U+002D
              .     Full stop               U+002E
              /     Slash (Solidus)         U+002F
              :     Colon                   U+003A
              ?     Question mark           U+003F
         Tableau 6:     Caractères spéciaux pour les éléments de référence

         Les éléments de référence ne doivent pas débuter par un espace ou un «/», ne doivent pas se
         terminer par un «/» et ne doivent pas contenir, nulle part, de «//».
```

## Page 34, « Référence client non structurée en tant que «Remittance Information» »

```
         Référence client non structurée en tant que «Remittance Information» 3

         Il est également possible, en lieu et place d'une référence structurée, d'inclure une référence client
         sous une forme non structurée d'une longueur maximale de 140 caractères.
```

## Page 71, `pain.001: C-level (CdtTrfTxInf)`, « Remittance Information »

```
Credit Transfer Transaction Information   RmtInf        0..1    O Soit structuré, soit non structuré.
+Remittance Information
Credit Transfer Transaction Information   Ustrd         0..n    D Ne doit être présent qu'une seule fois, 140 caractères maximum.
+Remittance Information
++Unstructured
```
