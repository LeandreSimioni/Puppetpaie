# L'annuaire de nos déductions

Une **déduction**, c'est ce que le logiciel fait là où **aucun texte ne le dit mot pour mot**. Elles sont toutes ici, pour y revenir, en
discuter, ou les faire relire par un juriste ou par un modèle plus fort.

- **Chaque point a un numéro, qui ne change plus.** On en parle ainsi : « D10, tu en penses quoi ? »
- **Un autre logiciel donne un autre résultat ?** On cherche ici d'abord.
- **Un avis reçu s'écrit sous son point** : de qui, quel jour, avec quel texte. Un point qu'un texte tranche garde son numéro et le dit.
- **« On pourrait »** est une piste de discussion, pas une règle lue quelque part.
- Une déduction neuve dans le code prend ici le numéro suivant.

Le tri entre les deux parties est un jugement du 26/12/2026, pas une preuve : un point de la deuxième peut remonter dans la première.

## 1. À discuter : un vrai doute, une situation ordinaire

### D1 · Un cadre intermittent a plusieurs contrats dans le mois
- **Le texte** : les cotisations du cadre se comptent par jour, « dans la limite du plafond mensuel » ([Audiens, paramètres 2026](https://www.audiens.org/files/live/sites/siteAudiens/files/03_documents/entreprise/Fiches-techniques/Parametres-et-taux-2026.pdf)).
- **On fait** : un seul plafond pour tout le mois. Deux contrats de 10 jours à 400 € : 4 005 € en tranche 1.
- **Pourquoi** : « mensuel » parle du mois, et un mois n'a qu'un plafond.
- **On pourrait** : un plafond par contrat, donc 4 400 € en tranche 1.
- **Où** : `bareme.json`, `limite_du_plafond_journalier` ; `calcul/src/plafonds.rs`

### D2 · La même personne est artiste et technicienne dans l'année
- **Le texte** : on additionne tous les contrats pour régulariser le plafond, mais on en sort l'artiste ([BOSS, assiette générale, § 1230 et 1250](https://boss.gouv.fr/portail/sites/siteboss/accueil/regles-dassujettissement/assiette-generale.html)). Il ne dit rien de quelqu'un qui est les deux.
- **On fait** : ses paies de technicien se régularisent entre elles, sans ses paies d'artiste (choix de Léandre, 19/11/2026).
- **Pourquoi** : c'est la seule façon de suivre les deux phrases à la fois.
- **On pourrait** : tout additionner.
- **Où** : `droit/src/plafond.rs`

### D3 · La première année, après un autre logiciel
- **Le texte** : le plafond se régularise depuis janvier ou depuis l'embauche ([R. 242-2](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000039222466)).
- **On fait** : on commence au premier mois payé dans PuppetPaie.
- **Pourquoi** : les pièces de l'ancien logiciel ne disent pas quel plafond il a appliqué, et on n'invente pas.
- **On pourrait** : demander ce chiffre à la compagnie.
- **Où** : `engagement/src/conges.rs`

### D4 · Combien d'heures vaut un cachet, pour les seuils au SMIC
- **Le texte** : certains taux et la déduction pour frais se comparent au SMIC des heures travaillées. Aucun ne dit les heures d'un cachet.
- **On fait** : 12 heures par cachet.
- **Pourquoi** : c'est ce que la DSN déclare.
- **On pourrait** : les heures vraiment travaillées ; le seuil serait souvent plus bas.
- **Où** : `bareme.json`, `maladie` et `famille` ; `calcul/src/deduction.rs`

### D5 · Déduction pour frais : les frais remboursés comptent-ils pour la CSG ?
- **Le texte** : avec la déduction, les frais remboursés rentrent dans la base des cotisations ([arrêté du 4 septembre 2025, art. 9](https://www.legifrance.gouv.fr/eli/arrete/2025/9/4/TSSS2523915A/jo/texte)). Il ne parle pas de la CSG.
- **On fait** : pas de CSG sur ces frais.
- **Pourquoi** : un remboursement n'est pas un revenu, et cette déduction ne s'applique pas à la CSG.
- **On pourrait** : les y mettre aussi ; le salarié paierait un peu plus de CSG.
- **Où** : `calcul/src/assiettes.rs`

### D6 · La majoration de 11,5 % (Congés Spectacles) sur ces mêmes frais
- **Le texte** : elle porte sur la base des cotisations ([Acoss, circulaire 2013-019](https://beymedias.brightspotcdn.com/8f/e3/d29f18bcafbbfe30444cd9347d36/90718328-lettrecirculaire.pdf)).
- **On fait** : sur toute la base, frais compris.
- **Pourquoi** : le texte ne retire rien.
- **On pourrait** : en retirer les frais, puisque la caisse ne paiera pas de congés dessus.
- **Où** : `calcul/src/deduction.rs`

### D7 · Le prix d'une heure supplémentaire d'un salarié au mois
- **Le texte** : on compte le salaire et les primes liées au travail ([BOSS, heures supplémentaires, § 310](https://boss.gouv.fr/portail/sites/siteboss/accueil/exonerations/exonerations-heures-supplementai.html)).
- **On fait** : le salaire seul, divisé par les heures du mois.
- **Pourquoi** : la carte ne dit pas quelles primes sont liées au travail.
- **On pourrait** : le demander sur la prime. **Ici, le texte va plus loin que nous** : le salarié peut y perdre.
- **Où** : `engagement/src/heures_en_plus.rs`

### D8 · La mutuelle quand le contrat ne couvre pas tout le mois
- **Le texte** : les accords de branche donnent un forfait par mois et ne parlent pas d'un mois entamé.
- **On fait** : au nombre de jours.
- **Pourquoi** : on ne paie que les jours couverts.
- **On pourrait** : le forfait entier dès le premier jour.
- **Où** : `engagement/src/calcul.rs`

### D9 · Reprendre un salaire versé en trop
- **Le texte** : une avance se reprend par dixièmes ([L. 3251-3](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000006902875)) ; une somme versée par erreur, dans la limite de la [part saisissable](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000006902878). Aucun ne dit ce qu'est une erreur de paie.
- **On fait** : la plus petite des deux limites.
- **Pourquoi** : elle respecte les deux, et protège le salarié.
- **On pourrait** : choisir l'une des deux et reprendre plus vite.
- **Où** : `droit/src/trop_percu.rs`

### D10 · Quel jour l'avenant est-il « convenu » ?
- **Le texte** : l'avenant s'écrit dans les 15 jours qui suivent l'accord oral ([1285, V.3](https://www.legifrance.gouv.fr/conv_coll/id/KALIARTI000026922512) ; [3090, art. 7.1](https://www.legifrance.gouv.fr/conv_coll/id/KALIARTI000028157363)).
- **On fait** : l'accord date du jour où l'engagement changé est validé dans le logiciel.
- **Pourquoi** : c'est la seule date que le logiciel connaisse.
- **On pourrait** : demander la vraie date.
- **Où** : `droit/src/echeances.rs`

### D11 · Un CDD ordinaire sur un métier du spectacle : qui paie les congés ?
- **Le texte** : la compagnie affilie à la caisse son « personnel artistique et technique » ([D. 7121-40](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000018521823)), sans le définir.
- **On fait** : la caisse, si le métier est dans la liste des emplois du spectacle ; sinon la compagnie.
- **Pourquoi** : cette liste est la seule qui dise ce qu'est un métier du spectacle.
- **On pourrait** : la caisse pour les seuls intermittents.
- **Où** : `droit/src/caisse_conges.rs`

### D12 · La DSN tombe un vendredi férié
- **Le texte** : elle est reportée au « jour ouvrable suivant » ([R. 133-14](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000054167679)). Au sens strict, le samedi est ouvrable.
- **On fait** : lundi.
- **Pourquoi** : le même texte reporte déjà une échéance qui tombe un samedi.
- **On pourrait** : samedi, par prudence. **Ici, se tromper, c'est être en retard.**
- **Où** : `declarations/src/echeance_dsn.rs`

### D13 · À partir de quand la norme 2027 ?
- **Le texte** : [le cahier 2027](https://www.net-entreprises.fr/media/documentation/dsn-cahier-technique-2027.1.pdf) donne la nouvelle version, sans dire de quel jour elle vaut.
- **On fait** : pour la DSN du mois, selon le mois déclaré (décembre 2026 reste en 2026) ; pour un signalement, selon le jour où il est fait.
- **Pourquoi** : une déclaration suit les règles du mois dont elle parle.
- **On pourrait** : selon le jour du dépôt. À confirmer auprès de net-entreprises.
- **Où** : `norme-dsn-base.json`

### D14 · Signaler la fin d'un contrat d'usage : quel délai ?
- **Le texte** : [R. 133-14](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000054167679) semble laisser jusqu'à la DSN du mois ; [la fiche 2062](https://net-entreprises.custhelp.com/app/answers/detail_dsn/a_id/2062) dit 5 jours.
- **On fait** : 5 jours ouvrés, quand le contrat doit se signaler.
- **Pourquoi** : le plus court des deux ne met jamais en retard.
- **On pourrait** : attendre la DSN du mois.
- **Où** : `obligations-base.json`, `signalement_fin_contrat`

### D15 · Le FCAP-SVP : sur les salaires de quelle année ?
- **Le texte** : il est payé « chaque année, en début d'année civile » ([3090, art. 5.3](https://www.legifrance.gouv.fr/conv_coll/id/KALIARTI000028157350)), sans dire l'année des salaires.
- **On fait** : l'année qui vient de finir.
- **Pourquoi** : en janvier, c'est la seule année connue.
- **On pourrait** : lire un vrai appel du FCAP-SVP, qui tranchera.
- **Où** : `prevoyance-conventionnelle-base.json` ; `declarations/src/etats_organismes.rs`

### D16 · Un mois d'artiste et de technicien : quelles heures dépassent la limite ?
- **Le texte** : il y a une limite d'heures par mois ([annexe 8, art. 3](https://unedic.org/ged/documents/regulatory_texts/pdf/TXT-ANX-RG-Annexe_8_2024.pdf)), sans dire lesquelles on retire.
- **On fait** : on retire d'abord les heures de technicien.
- **Pourquoi** : le résultat est un minimum ; France Travail ne peut pas compter moins.
- **On pourrait** : retirer des deux, en proportion.
- **Où** : `droit/src/cumul.rs`

## 2. Peu de doute, ou rare

Le texte le dit presque, ou le cas est peu courant. « On fait » suffit ; le détail et les textes sont dans le fichier.

### La paie

| N° | Le cas | On fait | Où |
|---|---|---|---|
| D17 | Tranches de prévoyance sur l'année | régularisées comme la retraite | `droit/src/plafond.rs` |
| D18 | Déduction pour frais et prévoyance payée par l'employeur | la déduction ne la réduit pas | `calcul/src/assiettes.rs` |
| D19 | Limite de 7 600 € par an de la déduction | année de la période de paie, dans l'ordre de la saisie | `engagement/src/calcul.rs` |
| D20 | Journée de tournée à l'étranger d'un artiste, avec la déduction | traitée comme un défraiement de tournée | `bareme.json` |
| D21 | Heures supplémentaires sans impôt : limite de 7 500 € | comptée en net, toutes cotisations salariales retirées | `calcul/src/heures_en_plus.rs` |
| D22 | Plusieurs taux horaires le même jour | on majore le plus haut | `engagement/src/heures_en_plus.rs` |
| D23 | Activité partielle : la CSG ne doit pas faire passer sous le SMIC | SMIC brut du mois entier | `calcul/src/remplacement.rs` |
| D24 | Indemnité de rupture sans impôt mais avec CSG | cette CSG ne se déduit pas | `calcul/src/net.rs` |
| D25 | Indemnité spéciale d'inaptitude | imposée comme un licenciement | `permanents-base.json` |
| D26 | Mois entier sans salaire (convention 3090) | ni mutuelle ni prévoyance | `engagement/src/calcul.rs` |
| D27 | Mois coupé en périodes : la réduction générale | partagée selon le brut | `engagement/src/periodes.rs` |
| D28 | Forfait de transport, puis abonnement dans l'année | on ne revient pas sur le forfait passé | `engagement/src/lib.rs` |
| D29 | Mission à l'étranger, repas offerts | les réductions s'ajoutent ; change du jour | `droit/src/missions.rs` |
| D30 | Changement de voiture dans l'année | kilomètres comptés par véhicule | `droit/src/kilometrique.rs` |
| D31 | Commune absente de la table du versement mobilité | rien à payer | `droit/src/mobilite.rs` |
| D32 | Taux accidents du travail pas encore reçu | celui de l'an passé, pour un an au plus | `droit/src/bareme.rs` |
| D33 | Contribution CPF de 1 % sur un CDD d'usage | non due : c'est un intermittent | `droit/src/cpf_cdd.rs` |

### Le contrat, les congés, les arrêts

| N° | Le cas | On fait | Où |
|---|---|---|---|
| D34 | Artiste au mois, mois incomplet (convention 1285) | 1/21 par jour prévu, même si cela dépasse le mois | `droit/src/periodes.rs` |
| D35 | Essai d'un CDD | une semaine commencée donne un jour | `droit/src/essai.rs` |
| D36 | Remettre le contrat sous deux jours ouvrables | du lundi au samedi, sauf fériés chômés | `droit/src/echeances.rs` |
| D37 | Prime ajoutée en cours de contrat | pas d'avenant | `engagement/src/etats.rs` |
| D38 | CDI « à l'issue » d'un CDD | le jour ouvré suivant au plus tard | `engagement/src/solde.rs` |
| D39 | Mutuelle gardée après le départ : contrats « consécutifs » | sans un jour entre eux | `engagement/src/portabilite.rs` |
| D40 | Prime annuelle dans le salaire de référence | 3/12 pour trois mois | `droit/src/permanents.rs` |
| D41 | Licenciement après un arrêt | le mois où l'arrêt commence ne compte pas | `droit/src/permanents.rs` |
| D42 | Mois en partie suspendu : congés gagnés | selon les jours de calendrier | `engagement/src/imprevus.rs` |
| D43 | Maintien de salaire : l'indemnité de la Sécurité sociale | déduite en brut | `engagement/src/maintien.rs` |
| D44 | Maintien : « les douze mois d'avant » | comptés au premier jour de l'arrêt | `engagement/src/maintien.rs` |
| D45 | Deux arrêts séparés par un week-end | un seul arrêt | `engagement/src/imprevus.rs` |
| D46 | Maternité, paternité, deuil | pas le maintien prévu pour la maladie | `arrets-base.json` |
| D47 | Salarié jamais vu avant dans la compagnie | ancienneté depuis ce contrat | `engagement/src/calcul.rs` |
| D48 | Plus de trois mois au même lieu, et repas fournis | on réduit pour la durée, puis pour les repas | `engagement/src/lib.rs` |

### Les conventions et les métiers

| N° | Le cas | On fait | Où |
|---|---|---|---|
| D49 | Arrangeur, artiste de rue, mime, métiers du cirque (1285) | rangés dans le groupe le plus proche | `minima-conventionnels.json` |
| D50 | Moins de 6 h par semaine, grille qui commence à 6 h | le taux des 6 h | `minima-conventionnels.json` |
| D51 | Réalisateur hors catégorie : ancienneté | celle du niveau 10 | `minima-conventionnels.json` |
| D52 | Deux renvois faux dans la convention 1285 | lus comme ils devraient être | `minima-conventionnels.json` |
| D53 | Heures d'équivalence en DSN | type 012 | `minima-conventionnels.json` |
| D54 | Artiste non cadre en DSN | code 05 | `droit/src/emplois.rs` |
| D55 | Métier que l'Insee ne nomme pas | le code du métier le plus proche | `emplois-base.json` |
| D56 | Une compagnie est-elle dans le domaine de l'annexe 8 ? | sa convention suffit, sans regarder son code APE | `droit/src/caisse_conges.rs` |
| D57 | Liste des métiers changée le 7 décembre 2026 | celle du premier jour du contrat | `droit/src/emplois.rs` |

### Les déclarations

| N° | Le cas | On fait | Où |
|---|---|---|---|
| D58 | « Jour non ouvré » pour la DSN | samedi, dimanche et fériés légaux, pour tout le monde | `declarations/src/echeance_dsn.rs` |
| D59 | Remplacer une DSN quand l'échéance est reportée | jusqu'à la veille du nouveau jour | `declarations/src/echeance_dsn.rs` |
| D60 | Déposer « un mois avant, trois mois en retard » | avant : depuis la date normale ; retard : depuis la date reportée | `declarations/src/echeance_dsn.rs` |
| D61 | Attestation de salaire « dès réception » de l'arrêt | le jour même | `obligations-base.json` |
| D62 | Subrogation prolongée, sans délai chiffré | 5 jours ouvrés | `obligations-base.json` |
| D63 | Accident du travail : 48 h | d'heure à heure, sans dimanches ni fériés ; le samedi compte | `obligations-base.json` |
| D64 | Réserves sur un accident : dix jours francs | le dixième jour | `obligations-base.json` |
| D65 | Médecine du travail en DSN 2027 | le même code que dans la DPAE | `declarations/src/dsn.rs` |
| D66 | « Emplois multiples » | deux métiers différents dans le mois | `declarations/src/dsn.rs` |
| D67 | Artiste à temps partiel : plafond réduit ? | on déclare « non » | `declarations/src/dsn.rs` |
| D68 | Cotisation CET de 2026 corrigée en 2027 | sous le nouveau code, 148 | `declarations/src/dsn.rs` |
| D69 | Activité partielle : la CSG que le SMIC efface | dite au bordereau seulement | `declarations/src/dsn.rs` |
| D70 | Impôt versé à la DGFiP | arrondi à l'euro | `declarations/src/dsn.rs` |
| D71 | Association et taxe d'apprentissage en 2026 | redevable, malgré la loi changée en février | `droit/src/apprentissage.rs` |
| D72 | Effectif : contrats aidés et de professionnalisation | pas comptés, tout le contrat | `droit/src/effectif.rs` |
| D73 | Effectif : un mois où personne ne se compte | zéro | `droit/src/effectif.rs` |
| D74 | Effectif : un CDDU | n'est pas un temps partiel | `engagement/src/effectif_repris.rs` |

### Les droits des intermittents

| N° | Le cas | On fait | Où |
|---|---|---|---|
| D75 | Réadmission : la fin du contrat précédent | la date anniversaire moins douze mois | `droit/src/allocation.rs` |
| D76 | Salaires retenus jusqu'à quatre plafonds | paie par paie | `allocation-intermittents.json` |
| D77 | Mois plafonné où tombe aussi une franchise | jours payés fois l'allocation | `droit/src/annee_de_chomage.rs` |
| D78 | Maternité : le mois d'une paie | celui où elle finit | `droit/src/maternite.rs` |

## Ce qui n'y est pas

Les lectures purement techniques (le format d'un fichier reçu, une clé du logiciel) : elles ne touchent ni une paie, ni une date, ni un
droit. Le code les dit toutes : `grep -rniP "inf[ée]rence" atelier/sources logiciel/donnees`. Une petite a pu nous échapper.

Les fichiers `.json` sont dans `logiciel/donnees/`, les autres dans `atelier/sources/`.
