# Les frais de mission des personnels de l'État : deux documents d'application

Deux documents publics, lus le 01/12/2026 pour savoir de quel jour est le taux de chancellerie qui convertit en euros
l'indemnité journalière de mission d'un pays (`droit::missions`). Ni l'un ni l'autre n'est un texte réglementaire :
ce sont des guides d'administrations qui appliquent le décret n° 2006-781 et l'arrêté du 3 juillet 2006 à leurs agents.

| fichier | d'où | ce qu'il dit |
|---|---|---|
| `ubfc-procedures-frais-de-mission-20261201.pdf` (`.txt` : sa transcription, `pdftotext -layout`) | <https://www.ubfc.fr/wp-content/uploads/2019/06/RAPPORT_N%C2%B06_Mise_%C3%A0_jour_proc%C3%A9dures_remboursement_frais_missions_corrig%C3%A9.pdf> (Université Bourgogne Franche-Comté, rapport n° 6 au conseil d'administration du 23/05/2019) | l. 356-358 : « Cette indemnité journalière est calculée sur la base d'une nuitée (65 % IJM) et deux repas (35 % IJM). La conversion en € de l'IJM définie en monnaie locale se calcule à partir du taux de chancellerie en application au moment de la mission. » |
| `dgafp-guide-frais-de-mission-2019-20261201.pdf` (`.txt` : sa transcription) | <https://www.fonction-publique.gouv.fr/files/files/publications/publications-dgafp/guide_frais_de_mission_2019.pdf> (DGAFP, « Les déplacements temporaires des personnels civils de l'État », édition 2019) | il reproduit l'annexe de l'arrêté du 3 juillet 2006 (pays, monnaie, montant) et **ne dit rien** du change ni du taux de chancellerie |

**Ce qu'on en lit.**
- Le guide de l'UBFC dit ce que fait le moteur (le taux de chancellerie en vigueur au moment de la mission), mais c'est
  la procédure d'un établissement pour ses agents, et un seul émetteur : il ne fonde pas la règle (une convergence demande
  deux émetteurs distincts). Il la rend vraisemblable ; l'inférence reste une inférence.
- Il découpe l'indemnité journalière en 65 % pour la nuitée et 35 % pour deux repas : la même chose que les réductions de
  l'art. 2 de l'arrêté du 3 juillet 2006 (65 %, 17,5 %, 35 %, `../arrete-2006-indemnites-de-mission/`). L'art. 2
  ne dit pas comment ces réductions se combinent ; le moteur les compte toutes sur l'indemnité du pays et les ajoute
  (logé et nourri aux deux repas : rien ne reste exonéré par elle). INFÉRENCE : ce guide est le seul émetteur à le dire
  de l'étranger ; la DGFiP dit le même découpage de l'indemnité des DOM, pas de celle de l'étranger
  (`../dgfip-frais-de-mission/dgfip-frais-deplacement-temporaire-etranger-outre-mer-20261201.txt`).
- Une recherche a fait voir un arrêté du 12 septembre 2019 (juridictions financières, `JORFTEXT000039095422`) qui
  convertirait des montants en dollars « aux taux de chancellerie en vigueur au jour du départ en mission » : non lu
  (Légifrance refuse le conteneur), il vise d'autres montants et un autre jour que le guide de l'UBFC ; il ne converge pas.

**Où le moteur s'en sert.** Nulle part comme fondement : `droit::missions` les cite à côté de son inférence sur le change,
et à côté des réductions de l'art. 2 (`droit::missions::RepasOfferts`, `droit::missions::reduite`).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `dgafp-guide-frais-de-mission-2019-20261201.pdf` : `ce84b9e5766db4ffb52cc10d8db6f381abf849a48169a4d71bac88f595f895aa`
- `dgafp-guide-frais-de-mission-2019-20261201.txt` : `25ccece207130e80ce5c46d72e8e834cce1bb6c7ed28297c291530ee46760239`
- `ubfc-procedures-frais-de-mission-20261201.pdf` : `79cd24fe0c19f9c8803067f24bcd8cdd28319a445906817c5afc04123e4a7996`
- `ubfc-procedures-frais-de-mission-20261201.txt` : `f24fa754f627e955eca7e85633721ebd4085333acb798c9a0a86aca6a6f30994`
