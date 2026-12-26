# L'annuaire de nos déductions

Une **déduction**, c'est ce que le logiciel fait là où **aucun texte ne le dit mot pour mot**. Elles sont toutes ici, pour y revenir, en
discuter, ou les faire relire par un juriste ou par un modèle plus fort.

- **Chaque point a un numéro, qui ne change plus.** On en parle ainsi : « D7, tu en penses quoi ? »
- **Un autre logiciel donne un autre résultat ?** On cherche ici d'abord.
- **Un avis reçu s'écrit sous son point** : de qui, quel jour, avec quel texte. Un point qu'un texte tranche garde son numéro et le dit.
- **« On pourrait »** est une piste de discussion, pas une règle lue quelque part.
- Une déduction neuve dans le code prend ici le numéro suivant.

**La liste se réduit au fur et à mesure** : un point qu'un texte tranche passe dans « Tranchés », avec sa preuve. Le tri entre les deux
premières parties est un jugement du 26/12/2026, pas une preuve : un point de la deuxième peut remonter dans la première.

## 1. À discuter : un vrai doute, une situation ordinaire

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
- **On pourrait** : le demander sur la prime.
- **Avis du 26/12/2026** : le texte tranche, **c'est à corriger**. Son propre exemple : 15 € de l'heure et 200 € de prime de technicité
  donnent 20,40 € l'heure supplémentaire ; nous en paierions 18,75 €. Seules sortent les primes d'ancienneté et d'assiduité.
- **Où** : `engagement/src/heures_en_plus.rs`

### D8 · La mutuelle quand le contrat ne couvre pas tout le mois
- **Le texte** : les accords de branche donnent un forfait par mois et ne parlent pas d'un mois entamé.
- **On fait** : au nombre de jours.
- **Pourquoi** : on ne paie que les jours couverts.
- **On pourrait** : le forfait entier dès le premier jour.
- **Où** : `engagement/src/calcul.rs`

### D11 · Un CDD ordinaire sur un métier du spectacle : qui paie les congés ?
- **Le texte** : la compagnie affilie à la caisse son « personnel artistique et technique » ([D. 7121-40](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000018521823)), sans le définir.
- **On fait** : la caisse, si le métier est dans la liste des emplois du spectacle ; sinon la compagnie.
- **Pourquoi** : cette liste est la seule qui dise ce qu'est un métier du spectacle.
- **On pourrait** : la caisse pour les seuls intermittents.
- **Où** : `droit/src/caisse_conges.rs`

### D15 · Le FCAP-SVP : sur les salaires de quelle année ?
- **Le texte** : il est payé « chaque année, en début d'année civile » ([3090, art. 5.3](https://www.legifrance.gouv.fr/conv_coll/id/KALIARTI000028157350)), sans dire l'année des salaires.
- **On fait** : l'année qui vient de finir.
- **Pourquoi** : en janvier, c'est la seule année connue.
- **On pourrait** : lire un vrai appel du FCAP-SVP, qui tranchera.
- **Où** : `prevoyance-conventionnelle-base.json` ; `declarations/src/etats_organismes.rs`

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
| D1 | Un cadre intermittent, plusieurs contrats dans le mois | un seul plafond mensuel, pas un par contrat | `calcul/src/plafonds.rs` |
| D4 | Combien d'heures vaut un cachet, face au SMIC | 7 par jour, comme le [BOSS, § 840](https://boss.gouv.fr/portail/sites/siteboss/accueil/exonerations/allegements-generaux.html) pour la réduction générale ; ne joue qu'avec la déduction pour frais, sous 107 € le cachet | `calcul/src/deduction.rs` |
| D9 | Reprendre un salaire versé en trop | la plus petite des deux limites, le dixième ou la part saisissable | `droit/src/trop_percu.rs` |
| D10 | Le jour où un avenant est « convenu » | celui où l'engagement changé est validé | `droit/src/echeances.rs` |
| D80 | Arrêt de travail en CDDU | pas le maintien de la loi, qui écarte les « intermittents » et demande un an d'ancienneté | `droit/src/permanents.rs` |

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
| D79 | Compagnie à 39 h : la référence passe de 169 à 151,67 h en norme 2027 | pas déclaré comme un changement du contrat | `declarations/src/dsn.rs` |

### Les droits des intermittents

| N° | Le cas | On fait | Où |
|---|---|---|---|
| D75 | Réadmission : la fin du contrat précédent | la date anniversaire moins douze mois | `droit/src/allocation.rs` |
| D76 | Salaires retenus jusqu'à quatre plafonds | paie par paie | `allocation-intermittents.json` |
| D77 | Mois plafonné où tombe aussi une franchise | jours payés fois l'allocation | `droit/src/annee_de_chomage.rs` |
| D78 | Maternité : le mois d'une paie | celui où elle finit | `droit/src/maternite.rs` |
| D16 | Un mois d'artiste et de technicien au-delà de la limite d'heures | on retire d'abord les heures de technicien : un minimum | `droit/src/cumul.rs` |

## 3. Tranchés

Un texte répond : ce ne sont plus des déductions.

| N° | Le cas | La réponse | La preuve |
|---|---|---|---|
| D5 | Déduction pour frais : CSG sur les frais remboursés ? | non | un remboursement de frais n'est pas un revenu pour la CSG ([L. 136-1-1](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000055004433)) |
| D12 | La DSN tombe un vendredi férié | lundi | un délai qui finit un jour « non ouvré » se reporte ([R. 133-14](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000054167679)) : le samedi en est un. Prochaine fois : le 15 août 2031 |
| D13 | Un signalement de janvier 2027 | en norme 2026 jusqu'au 31 janvier. **Nous faisions faux** : corrigé le 26/12/2026 | [net-entreprises, 08/10/2026](https://www.net-entreprises.fr/nouvelle-nomenclature-naf-a-compter-de-janvier-2027/) ; la norme n'ouvre que vers le 20 janvier |
| D14 | La fin d'un contrat d'usage qui doit se signaler | 5 jours ouvrés | [R. 133-14](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000054167679) n'en dispense que selon les « modalités mises en œuvre » : celles de la [fiche 2062](https://net-entreprises.custhelp.com/app/answers/detail_dsn/a_id/2062) |

## Ce qui n'y est pas

Les lectures purement techniques (le format d'un fichier reçu, une clé du logiciel) : elles ne touchent ni une paie, ni une date, ni un
droit. Le code les dit toutes : `grep -rniP "inf[ée]rence" atelier/sources logiciel/donnees`. Une petite a pu nous échapper.

Les fichiers `.json` sont dans `logiciel/donnees/`, les autres dans `atelier/sources/`.
