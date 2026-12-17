# Les accords auxquels renvoie l'annexe I de la convention 3252

La convention 3252 (entreprises au service de la création et de l'événement) renvoie, à son annexe I, à deux accords
que son fichier KALI (`conventions/<forme>/3252.json`) ne porte pas. Léandre les a relevés les 03 et 04/12/2026.

| Fichier | Ce que c'est | D'où | Ce qu'il dit, et ce qu'il ne dit pas |
|---|---|---|---|
| `accord-doublage-artistes-interpretes-20261203.pdf` | « Accord national professionnel sur les conditions particulières de travail et les conditions d'engagement des artistes interprètes du doublage », 9 pages, sans date ni signataires lisibles dans le texte (le PDF date d'avril 2007 ; « conclu jusqu'au 31 décembre 2008 ») | fourni par Léandre, adresse d'origine non notée | L'annexe I, art. 6.3 (KALIARTI000050299542), y renvoie comme « l'accord national professionnel du 3 août 2006 ». *Inférence* : c'est bien ce texte : l'art. 6.3 en donne le titre exact, et son objet et sa date de fabrication concordent. Le « art. 5 de l'accord du 3 août 2006 » (et « art. 6 ») des grilles des narrateurs de l'accord de salaires du 05/02/2013 (KALIARTI000027715082, KALIARTI000027715085) ne le contredit pas : il renvoie à un autre accord du même jour, « l'accord national professionnel de salaires du doublage du 3 août 2006 », que l'accord de 2013 remplace (titre Ier, art. 1er, KALIARTI000027715070), et auquel le texte déposé renvoie lui-même pour ses montants (art. 7, 16, 17, 18). (Vérifié le 17/12/2026.) |
| `legifrance-accord-laboratoires-20080221-20261204.pdf` | L'accord du 21 février 2008 portant diverses dispositions d'ordre social spécifiques aux laboratoires cinématographiques, texte de base, étendu par arrêté du 21/10/2008, JORF du 01/11/2008 | Légifrance, page du texte de base, fournie par Léandre le 04/12/2026 | Neuf articles : champ, volontariat, travail de nuit (majoration de 25 %), dimanche, gratification annuelle, jours fériés, indemnité de licenciement, activités sociales, avantages spécifiques. Aucune grille de fonctions ni de salaires. *Inférence* : les fonctions des laboratoires sont dans la grille de l'annexe I (art. 2.2, par exemple « Opérateur scanner », « Étalonneur »), et l'accord n'ajoute que des règles. |
| `legifrance-accord-laboratoires-avenant-1-2009-20261203.pdf` | L'avenant n° 1 du 30 juin 2009 à l'accord du 21 février 2008 portant diverses dispositions d'ordre social spécifiques aux laboratoires cinématographiques (volontariat, travail de nuit), étendu par arrêté du 23/12/2009, JORF du 29/12/2009 | Légifrance, page de l'accord, imprimée le 03/12/2026 | Seul l'avenant ; le texte de base de l'accord, auquel renvoie l'annexe I, art. 7 (KALIARTI000050299543), est déposé à part (ligne précédente). Son art. 3.2 y est dans la version du texte de base, identique. |

Chaque PDF a sa transcription à côté, du même nom en `.txt` (`pdftotext -layout`, 17/12/2026) : c'est elle que les
citations lisent.

**Où le moteur s'en sert.** Dans `logiciel/donnees/minima-conventionnels.json`, convention 3252, annexe I,
`a_tout_un_personnel` : les règles des laboratoires (accord du 21/02/2008, art. 3 à 7, et l'avenant n° 1, art. 2),
chacune avec `si_entreprise` : `laboratoire_3252`. Seule une compagnie dont la fiche Employeur coche « Laboratoire
cinématographique » (`champs-base.json`, `laboratoire_3252`) les voit dans l'aide de chaque métier de l'annexe I, sous
« Dans un laboratoire cinématographique », et leurs rubriques au-dessus de la barre ; elle ne voit plus les règles de la
convention que l'accord remplace (la nuit, art. 3), qui porte `laboratoire_3252: false`. Les majorations d'un jour férié travaillé (convention 6.2.2, annexe I art. 3.4) restent : l'art. 6 de l'accord ne règle que le chômage des jours fériés, et l'annexe I, art. 7, dit ses règles « en substitution ou complément ».
Dans `logiciel/donnees/clauses-conventionnelles-base.json`, convention 3252, `indemnite_licenciement.variante` : l'art. 7
(barème, majoration d'âge, plafond), que le solde de tout compte calcule pour cette compagnie à la place de 4.1.3 B
(`droit::clauses::indemnite_licenciement`). Dans `minima-conventionnels.json`, annexe I, le genre `doublage` : les
règles de l'accord sur les conditions de travail des artistes interprètes du doublage (art. 6, 7, 9 à 12, 14, 16), que
l'aide de l'artiste dramatique, du comédien et du chanteur dit dans l'annexe I.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `accord-doublage-artistes-interpretes-20261203.pdf` : `c1e958826972feb899807fbcdf5d22d40d9521be1963fc5f04838d92d30fb36d`
- `accord-doublage-artistes-interpretes-20261203.txt` : `142793aea6050e099e44fd9546dcdc3b989e9567820450ee99417059c933e5ca`
- `legifrance-accord-laboratoires-20080221-20261204.pdf` : `b19b87453579f9d4d883682c9e34ba0b00ae0cea2520a28c0bd4782bee693acf`
- `legifrance-accord-laboratoires-20080221-20261204.txt` : `6f6b6d5c2884c619a298a32bb30abd455867d33c6da62f70419a661c284547d6`
- `legifrance-accord-laboratoires-avenant-1-2009-20261203.pdf` : `483ca7b4a59374991fe2b192fde353309345cf993add193f3a1632d342ec4222`
- `legifrance-accord-laboratoires-avenant-1-2009-20261203.txt` : `ed0d45e579d55a5faa6b08f74f735bf6c56fc8d5f7eabbb66b0cb62dcceaa4c2`
