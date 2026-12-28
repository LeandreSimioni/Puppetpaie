# Les décisions de l'éditeur

L'éditeur est Léandre. **Une règle du logiciel vient d'un texte officiel, cité et vérifié, ou d'une décision signée ici. Rien
d'autre.** Cette page est courte, publique, et chacun peut la discuter.

- **Rien n'y entre sans les mots de Léandre et sa confirmation.** Un agent n'y écrit ni son choix, ni sa lecture d'un texte.
- **Une décision n'est pas une sortie de secours** : on cherche d'abord le texte, et on montre où on l'a cherché.
- **Une décision qu'un texte tranche sort de la page** : la règle cite alors le texte.
- Chaque ligne a un numéro, qui ne change plus et ne ressert jamais.

## Quand aucun texte ne tranche tout à fait

Léandre a choisi le 26/12/2026 ; un texte ou un vrai bulletin peut faire rouvrir le point.

| N° | Le cas | On fait | Pourquoi | Où |
|---|---|---|---|---|
| D2 | La même personne est artiste et technicienne dans l'année : le plafond | ses paies de technicien se régularisent entre elles, sans ses paies d'artiste | le texte additionne tous les contrats, mais en sort l'artiste ([BOSS, assiette générale, § 1230 et 1250](https://boss.gouv.fr/portail/sites/siteboss/accueil/regles-dassujettissement/assiette-generale.html)) | `droit/src/plafond.rs` |
| D3 | La première année, après un autre logiciel : le plafond | on compte depuis le premier mois payé ici, et la paie le dit quand cela peut changer quelque chose | les pièces de l'ancien logiciel ne disent pas quel plafond il a appliqué ([R. 242-2](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000039222466)) | `engagement/src/calcul.rs` |
| D6 | La majoration de 11,5 % (Congés Spectacles) sur les frais remboursés, avec la déduction pour frais | on la compte aussi sur les frais. À comparer avec les bulletins d'autres logiciels, quand il en arrivera | elle porte sur la base des cotisations, et le texte n'en retire rien ([Acoss, circulaire 2013-019](https://beymedias.brightspotcdn.com/8f/e3/d29f18bcafbbfe30444cd9347d36/90718328-lettrecirculaire.pdf)) | `calcul/src/deduction.rs` |
| D15 | Le FCAP-SVP : sur les salaires de quelle année ? | l'année qui vient de finir. Un vrai appel du FCAP-SVP le confirmera | il se paie « chaque année, en début d'année civile » ([3090, art. 5.3](https://www.legifrance.gouv.fr/conv_coll/id/KALIARTI000028157350)) : en janvier, c'est la seule année connue | `declarations/src/etats_organismes.rs` |

## Les nombres qu'aucun texte ne fixe

**Un nombre entre dans le logiciel par deux portes, et par elles seules : un texte officiel relevé, ou une décision de Léandre.** Ici sont
les siennes, et rien d'autre : ce qu'un agent choisirait n'y entre pas, il le demande. Chaque ligne porte ses mots, leur date, et le jour
où il a confirmé la phrase « On fait ». La règle qui en vient (`logiciel/donnees/regles-base.json`, `decisions`) cite sa ligne ; s'il
manque ses mots, sa confirmation, ou si le nombre n'est pas celui de la phrase, le logiciel ne se fabrique pas.

| N° | Le cas | On fait | Les mots de Léandre | Confirmé le |
|---|---|---|---|---|
| D85 | Une personne ou un spectacle que rien ne nomme plus | aucune pièce depuis 24 mois : la fiche se range aux archives | Léandre, 23/11/2026 : « 24 mois », pour les spectacles, puis « 24 mois salariés aussi » | 27/12/2026 |
| D86 | Des séjours espacés sur un même lieu, pour les limites du grand déplacement | plus de 3 mois sans y revenir : le compte repart à zéro | Léandre, 30/11/2026 : « 3 mois c'est bien » | 27/12/2026 |
| D87 | Un engagement qui dure : ses mois à venir | les 12 mois suivants s'écrivent d'avance | Léandre, 08/12/2026 : « quand on fabrique un bulletin, on écrit les 12 mois suivants s'ils ne sont pas écrits » | 27/12/2026 |
| D88 | Les échéances à venir | l'agenda va jusqu'à 12 mois devant | Léandre, 27/12/2026 : « Agenda : 12 mois » | 27/12/2026 |
| D89 | Un article de convention qui n'est plus en vigueur | il se montre encore 12 mois | Léandre, 27/12/2026 : « Article abrogé : 12 mois » | 27/12/2026 |

## Quand un texte se lit de deux façons

Le texte est cité avec son lien ; Léandre dit la lecture que le logiciel suit. Les colonnes se lisent comme au-dessus.

| N° | Le cas | On fait | Les mots de Léandre | Confirmé le |
|---|---|---|---|---|
| D90 | La prévoyance d'un non-cadre au mois, à la 3090 : « à compter de 1 an d'ancienneté dans une entreprise de la branche » ([art. 12.3](https://www.legifrance.gouv.fr/conv_coll/id/KALIARTI000028157443)). Une même compagnie, ou toutes ? Audiens, que la convention désigne, écrit « un an d'ancienneté dans la branche » ([dispositions communes 2021](https://www.audiens.org/files/live/sites/siteAudiens/files/03_documents/entreprise/CCN/SVP/FPDT-Secteur-prive-spectacle-vivant-Dispo-communes-2021.pdf)) | un an d'ancienneté dans la branche, toutes compagnies comprises : qui l'a déjà en arrivant est couvert dès son premier jour | Léandre, 28/12/2026 : « Je lirai comme maintenant mets ça comme choix d'éditeur » | 28/12/2026 |
| D91 | Le préavis d'un cadre licencié, à la 1285 : 2 mois de plus « si le licencié est âgé de 50 à 60 ans » ([art. V.8](https://www.legifrance.gouv.fr/conv_coll/id/KALIARTI000020810194)). À 60 ans, les a-t-il encore ? | 60 ans compris : à 60 ans, le cadre a encore les 2 mois de plus, jusqu'à la veille de ses 61 ans | Léandre, 28/12/2026 : « Oui, on protège et on assume » | 28/12/2026 |
| D92 | La déduction pour frais d'un artiste de cinéma : à quel rythme baisse-t-elle ? L'arrêté du 4 septembre 2025 ([art. 9](https://www.legifrance.gouv.fr/eli/arrete/2025/9/4/TSSS2523915A/jo/texte)) règle à part le « spectacle vivant », sans nommer le cinéma, et donne aux professions « autres que celles mentionnées au II » 15 % de leur taux en moins chaque année, soit 21 % en 2026 et 18 % en 2027 ; le BOSS ([frais professionnels, § 2300](https://boss.gouv.fr/portail/sites/siteboss/accueil/autres-elements-de-remuneration/frais-professionnels.html)) dit « le spectacle vivant et le spectacle enregistré », et la [fiche d'Audiens](https://www.audiens.org/files/live/sites/siteAudiens/files/03_documents/entreprise/Fiches-techniques/FP-DFS.pdf) met les « cinématographiques » avec les dramatiques, à 18 % en 2026 | comme le spectacle vivant : 21 % en 2025, 18 % en 2026, 15 % en 2027 | Léandre, 28/12/2026 : « On suit le BOSS et Audiens » | 28/12/2026 |
| D93 | L'arrondi des taux réduits d'un artiste : « fixés à raison de 70 % des taux du régime général des salariés » ([arrêté du 24 janvier 1975, art. 1er](https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000310494)), sans arrondi : 70 % de 1,50 % font 1,05 %. L'[Urssaf](https://www.urssaf.fr/accueil/employeur/cotisations/liste-cotisations/taux-reduits-cas-particuliers.html) publie « 5,99 % dans la limite du plafond », où 70 % de 8,55 % font 5,985 %. La même page dit le taux d'accident du travail « abattu et arrondi à la décimale la plus proche », et son guide de la DSN part d'un « taux d'accident de travail à deux décimales » : aucun ne dit laquelle, et c'est ici la deuxième | ils s'arrondissent à deux décimales, sur le bulletin comme dans la DSN ; juste au milieu, on monte | Léandre, 28/12/2026 : « On dit bien 2 décimales ? Je pencherais pour ça », « Moi, je mettrais le texte à côté, tu vois, qui justifie ma décision. », puis « la décimal ça peut être là deuxième ! » | 28/12/2026 |
| D94 | Combien retenir par paie d'une erreur de paie : la Cour de cassation juge qu'un trop-perçu trouvé à la régularisation annuelle « s'analyse en une avance en espèces », qui se retient par dixièmes ([3 novembre 2011, n° 10-16.660](https://www.legifrance.gouv.fr/juri/id/JURITEXT000024763696)), et qu'une somme versée par un jugement ensuite infirmé a « un caractère indu » et se retient « dans la limite de la fraction saisissable du salaire » ([19 octobre 2017, n° 16-11.617](https://www.legifrance.gouv.fr/juri/id/JURITEXT000035851563)). Aucun ne parle d'une simple erreur de paie. Contre : une erreur ressemble plus à une somme indue, et la compagnie récupère plus lentement | pour une erreur de paie, la limite est la plus petite des deux : le dixième du salaire, ou la part saisissable | Léandre, 28/12/2026 : « Ça me va très bien, et tu mets l'arrêt en citation. C'est pas vraiment un choix d'éditeur, ça. Enfin, si, c'en est un, mais avec sa citation. » | 28/12/2026 |
| D95 | Quand la loi n'est pas claire sur une cotisation et que le BOSS, la lecture publiée par l'administration, répond. L'Urssaf ne peut « procéder à aucun redressement […] en soutenant une interprétation différente de celle admise par l'administration » ([CSS, L. 243-6-2](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000051285480)) | on suit le BOSS et on le cite ; la convention l'emporte quand elle dit autre chose | Léandre, 28/12/2026 : « On s'appuie sur des textes, on ne prend pas une décision contre des textes qui sont censés clarifier la loi. » « Sauf si après la convention est faite différemment. » | 28/12/2026 |

Les fichiers `.json` sont dans `logiciel/donnees/`, les autres dans `atelier/sources/`.
