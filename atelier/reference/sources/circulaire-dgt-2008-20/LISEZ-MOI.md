# Circulaire DGT n° 20 du 13 novembre 2008 (loi n° 2008-789 du 20 août 2008)

`travail-circulaire-dgt-2008-20-20081113.pdf` : la circulaire telle que la base des circulaires de Légifrance la sert
(`cir_2422.pdf` ; l'ancienne adresse https://circulaires.legifrance.gouv.fr/pdf/2009/04/cir_2422.pdf renvoie à
https://www.legifrance.gouv.fr/download/pdf/circ?id=2422, qui répond 403 depuis le conteneur), envoyée par Léandre le
03/12/2026. 96 pages. `travail-circulaire-dgt-2008-20-20081113.txt` : son texte, extrait par `pdftotext -layout`, sans
retouche.

Les pages 1 à 6 sont une image (la lettre du ministre, scannée) : le `.txt` n'en a rien. La page 1 porte l'objet, lu sur
l'image : « Objet : Circulaire DGT n° 20 du 13 novembre 2008 relative à la loi du 20 août 2008 portant rénovation de la
démocratie sociale et réforme du temps de travail. » Les fiches 1 à 14 suivent, en texte ; le PDF les porte deux fois
(`.txt` l. 1 à 2070, puis de nouveau à partir de la l. 2075).

## Ce qu'on en lit

**Fiche n° 10, « Le contingent d'heures supplémentaires et les contreparties »** (`.txt` l. 1198 à 1358) :

- § 1.1 (l. 1220-1223) : « Pour les entreprises hors champ conventionnel, c'est-à-dire qui n'ont pas conclu de convention
  ou d'accord collectif d'entreprise ou d'établissement en matière de contingent d'heures supplémentaires et qui ne sont
  pas couvertes par un accord de branche, le contingent est fixé à 220 heures en vertu du nouvel article D. 3121-14-1
  créé par le décret intervenant à titre supplétif. »
- § 2.1 (l. 1294-1296) : « En l'absence d'accord applicable à l'entreprise, le contingent annuel d'heures
  supplémentaires est fixé par décret aux termes du troisième alinéa de l'article L. 3121-11. Il est fixé à 220 heures
  aux termes de l'article D. 3121-14-1. »
- § 2.3 (l. 1324-1327) : « à défaut de détermination du contingent annuel d'heures supplémentaires par voie
  conventionnelle, les modalités de son utilisation et de son éventuel dépassement donnent lieu au moins une fois par an
  à une consultation du comité d'entreprise ou des délégués du personnel ».

D. 3121-14-1 est devenu D3121-24 à la recodification de 2016 (« A défaut d'accord prévu au I de l'article L. 3121-33, le
contingent annuel d'heures supplémentaires est fixé à deux cent vingt heures par salarié »,
`../code-du-travail/`).

**Ce qu'elle ne dit pas** : sur quelle année le contingent se compte. Ni la fiche 10, ni le reste de la circulaire
(recherche de « année civile », « période de référence » et « 1er janvier » dans le `.txt`) ne fixent la période
quand aucun accord ne la fixe. Le moteur compte le contingent sur l'année civile par inférence
(`../code-du-travail/LISEZ-MOI.md`, « Les heures supplémentaires et complémentaires d'un salarié au mois ») ; ce texte
ne la fonde pas et ne la contredit pas.

**Le texte qui la fonderait, non atteint** : des documents de branche (UIMM Ille-et-Vilaine, webinaire du 14/04/2023,
diapositive 19 : « Le caractère annuel s'apprécie dans le cadre de l'année civile sauf accord collectif déterminant une
période différente », avec le renvoi « Circulaire DRT 4 du 21 avril 1994 ») attribuent la règle de l'année civile à la
**circulaire DRT n° 94-4 du 21 avril 1994** (loi quinquennale du 20/12/1993 ; BOMT 94/9 selon les mêmes documents).
Elle n'est ni sur Légifrance ni sur le site du ministère depuis le conteneur (le site du ministère refuse la
requête) ; un document de branche ne fonde rien. Non déposée.

## Où le moteur s'en sert

Nulle part encore : déposée pour #817 (la période du contingent). Le contingent de 220 heures que le moteur applique
à défaut d'accord vient de D3121-24 (`logiciel/donnees/permanents-base.json`, `heures_en_plus`) ; la circulaire le
redit pour le texte de 2008.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `travail-circulaire-dgt-2008-20-20081113.pdf` : `f46f80dba0123d58fa5ba8a3226ff075eb0e1a257005a9c1647ad2b6ca8288b5`
- `travail-circulaire-dgt-2008-20-20081113.txt` : `546159eb61f60104ec8b62e46adeded312ddbfa03b6a4d5b749dd314123aa8bd`
