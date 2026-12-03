# La prime d'ancienneté pendant une absence non rémunérée — les textes

Relevé le **03/12/2026** pour #816 (point 2) : la prime d'ancienneté d'un technicien de l'annexe I de la 3090 est-elle due,
ou réduite, un mois sans salaire (congé sans solde, absence non payée, grève, mise à pied) ? Et la 1285 en a-t-elle une ?

## Les conventions, lues dans le texte livré

Lues par `moteur-atelier releve-conventions article|chercher conventions <IDCC> …` dans
`logiciel/donnees/conventions/3090.json.gz` et `1285.json.gz` (le texte envoyé avec le logiciel).

- **3090, annexe I, titre III, art. 3.11** (`KALIARTI000028157577`, VIGUEUR_ETEN depuis le 01/07/2013) : « Après 3 ans de
  présence, il est attribué à chaque technicien une prime d'ancienneté de 1 % du salaire conventionnel, versée
  mensuellement et calculée de la façon suivante : 4e année : 1 % ; 5e année : 2 % ; 6e année : 3 % et ainsi de suite
  jusqu'au plafond de 10 % après 13 années de présence. » L'article donne l'**assiette** (le salaire conventionnel, et
  non le salaire réel), le **rythme** (« versée mensuellement ») et le **taux** (les années de présence). Il ne dit rien
  d'une absence, ni pour la réduire, ni pour la maintenir. Aucun autre article de la 3090 ne nomme une prime d'ancienneté
  (`chercher conventions 3090 "prime d'ancienneté"` : ce seul article).
- **1285** : aucune prime d'ancienneté (`chercher conventions 1285 "prime d'ancienneté"` : aucun article). L'ancienneté y
  joue autrement :
  - **X.4.2** (`KALIARTI000026922483`, VIGUEUR_ETEN du 24/07/2012 au 01/09/2026, et `KALIARTI000055063052`,
    VIGUEUR_NON_ETEN depuis le 01/09/2026, même phrase) : « Jusqu'à l'échelon 7, une progression à l'ancienneté se
    fera au minimum d'un échelon tous les 2 ans » : un échelon, donc un salaire minimum, pas une prime ;
  - **X.2** (`KALIARTI000020810282`, VIGUEUR_ETEN depuis le 20/02/2009), la progression de 1,5 % du salaire réel tous les
    36 mois : « Les périodes de suspension du contrat de travail ne sont pas décomptées des 36 mois sauf lorsqu'elles
    résultent de congés pour convenance personnelle (1). » (note (1) : alinéa étendu sous réserve de L1225-54, L3142-12,
    L3142-37, L3142-44, L3142-56, L6322-13, L6322-46, L6322-59). C'est la seule règle des deux conventions qui dise ce
    qu'une suspension fait à un droit d'ancienneté ; elle compte du **temps**, pas un montant d'un mois.

## La Cour de cassation (base CASS de la DILA)

Archive `https://echanges.dila.gouv.fr/OPENDATA/CASS/Freemium_cass_global_20261108-140000.tar.gz` (263 702 285 octets,
SHA-256 `313d5d9e69a35f55d02eca7b521c4c8d2be0e194cb5121a492702bbad6409262`), relevée le 03/12/2026 ; chaque arrêt tel que
la DILA le livre (XML), membre `cass/global/sociale/JURI/TEXT/…/<JURITEXT>.xml`. Trouvés en cherchant, dans les 36 774
décisions de la chambre sociale, les sommaires qui parlent de prime d'ancienneté et d'absence, de suspension ou de grève
(47 arrêts lus).

| fichier | l'arrêt | ce qu'il dit (sommaire ou motifs) |
|---|---|---|
| `cass-soc-19800512-79-40306-transcription.txt` (JURITEXT000007005873 ; la DILA livre ce XML avec le nom du salarié en clair : sa transcription le remplace par « X... », l'original est gardé hors du dépôt public) | Cass. soc., **12 mai 1980, n° 79-40.306**, publié au bulletin | Une clause selon laquelle la prime d'ancienneté est calculée « sur le salaire minimum conventionnel de la catégorie de l'intéressé et sur une base de 174 heures par mois, quel que soit l'horaire effectif du salarié, concerne uniquement le mode de calcul de la prime, indépendant du salaire réel, sans pour autant reconnaître au salarié le droit de la percevoir même en cas de suspension de son contrat de son chef. » La réduction proportionnelle de la prime pendant une grève est légitime, « aucun salaire n'étant dû pendant la suspension de l'exécution du contrat de ce fait et les retenues sur le salaire devant être proportionnelles à la durée de la grève ». |
| `cass-soc-20250402-23-22190-JURITEXT000051464760.xml` | Cass. soc., **2 avril 2025, n° 23-22.190**, publié au bulletin | Motifs, point 7 : « S'il ne résulte pas de ces dispositions que la prime d'ancienneté puisse être réduite voire supprimée en cas d'absence du salarié, ce dernier ne peut toutefois pas prétendre au versement de cette prime pendant son absence pour maladie non rémunérée. » Point 8 : le salarié qui « n'avait perçu aucune rémunération due par l'employeur pendant son absence » n'avait « pas droit au paiement de la prime d'ancienneté pendant cette période ». (Métallurgie de la région parisienne, prime qui « s'ajoute au salaire réel ».) |
| `cass-soc-19820317-80-40167-JURITEXT000007010395.xml` | Cass. soc., **17 mars 1982, n° 80-40.167**, publié au bulletin | Pour **compter** l'ancienneté : quand le texte la compte par « la présence continue dans l'entreprise […] sans que soient exclues les périodes pendant lesquelles le contrat a été suspendu », et que la prime dépend de cette ancienneté, « qui est distincte de l'assiduité, il ne saurait être tenu compte des absences pour l'attribution de la prime d'ancienneté ». |
| `cass-soc-20090623-07-42677-JURITEXT000020801203.xml` | Cass. soc., **23 juin 2009, n° 07-42.677**, publié au bulletin (avec le n° 08-42.154) | « Si l'employeur peut tenir compte des absences, même motivées par la grève, pour le paiement d'une prime, c'est à la condition que toutes les absences, hormis celles qui sont légalement assimilées à un temps de travail effectif, entraînent les mêmes conséquences sur son attribution » ; une entreprise qui ne réduit pas la prime d'ancienneté pour la maladie ne peut la réduire pour la grève. |

## Ce qu'on en lit

- Pour la **3090** : l'art. 3.11 a la forme de la clause jugée en 1980 (un pourcentage d'un salaire conventionnel, et non
  du salaire réel). La Cour juge qu'une telle clause dit **comment** la prime se calcule, non qu'elle est due quand le
  contrat est suspendu sans salaire : un mois sans salaire (de son chef : congé sans solde, absence non payée, grève)
  ne la doit pas, et un mois en partie suspendu la réduit au prorata, comme le salaire. L'arrêt de 2025 dit la même chose
  pour la maladie non rémunérée. **Lecture, écrite comme telle** : la 3090 n'a pas d'alinéa propre ; c'est la
  jurisprudence sur des clauses de même forme qui tranche.
- Le **nombre d'années** de présence qui fixe le taux : aucun texte déposé ne le tranche pour la 3090. L'art. 3.11 dit
  « années de présence », sans définition ; l'arrêt de 1982 jugeait un accord qui définissait lui-même l'ancienneté
  « sans que soient exclues les périodes pendant lesquelles le contrat a été suspendu », ce que la 3090 ne fait pas
  (celui de la coiffure du 28/06/2018, n° 16-28.511, n'est pas déposé). Seul le congé parental à temps plein a sa règle,
  pour moitié par la loi (L1225-54, `../code-du-travail/`).
- La règle d'égalité de 2009 : si la prime suit le salaire, toutes les absences non assimilées à du travail effectif la
  font suivre de la même façon ; une absence qu'un texte assimile à du travail effectif, ou que la compagnie paie
  (maintien de salaire), garde la prime.
- Pour la **1285** : la question ne se pose pas (pas de prime). Un mois sans salaire ne change pas l'échelon (X.4.2 ne
  dit rien des suspensions) ; pour la progression de 1,5 % (X.2), un congé pour convenance personnelle (congé sans solde)
  ne compte pas dans les 36 mois, les autres suspensions y comptent.

## Où le moteur s'en sert

- Le montant du mois (1980, 2025, 2009) : `engagement::conges::lignes_du_mois`, la prime d'ancienneté perd la part
  que perd le salaire pour les jours sans rémunération (`imprevus::MoisDuContrat::part_remuneree`) : rien un mois
  entier sans salaire, entière quand l'absence est payée.
- Le nombre d'années : aucun de ces arrêts ne sert. Celui de 1982 jugeait un accord qui définissait lui-même
  l'ancienneté « sans que soient exclues les périodes pendant lesquelles le contrat a été suspendu » ; l'art. 3.11 ne
  dit que « années de présence », sans définition. Les années se comptent comme l'ancienneté du maintien de salaire
  (`engagement::imprevus::anciennete_depuis` : le congé parental à temps plein pour moitié, L1225-54 ; une autre
  suspension non rémunérée retranchée, en l'avertissant). TEXTE MANQUANT : ce que comptent les « années de présence »
  de l'art. 3.11 quand le contrat a été suspendu.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `cass-soc-19800512-79-40306-transcription.txt` : `9ad07b8957d82356d23a9a9b2fb30b6e3370572e0a477836b8d865a0da975f73`
- `cass-soc-19820317-80-40167-JURITEXT000007010395.xml` : `28c70476b87a7e3497dc7b1cda6014f68da398b369c850ef72e16b3e3ba52351`
- `cass-soc-20090623-07-42677-JURITEXT000020801203.xml` : `a354ef91f184183e88a87a99a8fdc259028e62b7d53f4d03e91594aa7770246c`
- `cass-soc-20250402-23-22190-JURITEXT000051464760.xml` : `8005a17a749cec8bb2ef788830a81af1eca310c2819855f8995dafa445b36783`
