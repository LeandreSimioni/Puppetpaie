# La loi de financement de la sécurité sociale pour 2027 : articles 8, 9 et 20

Relevé le 31/12/2026 dans la base JORF de la DILA (livraison `JORF_20261231-051558`) : loi n° 2026-1331 du 30 décembre 2026, JORF n° 0305 du 31/12/2026, NOR CPPX2620963L.
Le texte sur Légifrance : https://www.legifrance.gouv.fr/eli/loi/2026/12/30/CPPX2620963L/jo/texte

Les `.xml` sont les articles tels que servis ; le `.txt` est leur transcription.

**Où le moteur s'en sert.** `logiciel/donnees/vocabulaire.json`, `revenus_de_remplacement` : la CSG des allocations de
chômage, au taux des salaires (art. 20, I et II), lue par `droit/src/grammaire/mesures/revenus_de_remplacement.rs`.
L'indemnité d'activité partielle garde 6,2 % : L5122-4 du code du travail renvoie au 1° de L136-8, II, que la loi laisse en
place, et la loi n'en abroge que le a ; la table des codes types de l'Urssaf du 21/12/2026 garde le CTP 060 à 6,7 %.

`permanents-base.json`, `au_plafond` : les indemnités d'une rupture qui prend effet à compter du 1er janvier 2027 (art. 8, I
et II), exonérées de cotisations, de CSG et de CRDS dans la limite du plafond annuel, lues par
`droit/src/grammaire/mesures/fin_de_contrat.rs`. La contribution patronale de L137-12 se prend désormais sur ce que l'article
L136-1-1 exclut (art. 8, I, 2°) : c'est la même somme que ce qui ne cotise pas.

**Lu, sans calcul qui le prenne** : le plan de sauvegarde de l'emploi (art. 8, III) ; la prime de partage de la valeur,
l'épargne salariale et le rachat de jours de repos (art. 9), que le logiciel n'a pas de rubrique pour verser. Sans eux, la
réduction générale et la déduction des heures supplémentaires se calculent comme avant.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `dila-jorf-loi-2026-1331-20261231-article-20.xml` : `a7a362a6bc0c5f2fddeddb9588189ec0eaebb657bd0520cef58d01358204a8fa`
- `dila-jorf-loi-2026-1331-20261231-article-8.xml` : `815a7addbcdc81e190cf84ea969f3dae2ad110333a8817e90f042a83ec828e77`
- `dila-jorf-loi-2026-1331-20261231-article-9.xml` : `60c95c4320e64d825e5a7e8353014c127fefa507ee8688ca1dc5016cb9ea30e4`
- `dila-jorf-loi-2026-1331-20261231-texte.xml` : `a873755af3b97f6de57fe64a63c659a1740e6a946acdc57c9fac7ec9d5943430`
- `dila-jorf-loi-2026-1331-20261231.txt` : `08e65b70388d0d7ae359f2a7af9b0ac9932c235989a2aaa9a4b36da66b45feab`
