# La loi de finances pour 2027 : articles 2, 86 et 87

Relevé le 31/12/2026 dans la base JORF de la DILA (livraison `JORF_20261231-051558`) : loi n° 2026-1330 du 30 décembre 2026, JORF n° 0305 du 31/12/2026, NOR CPPX2622903L.
Le texte sur Légifrance : https://www.legifrance.gouv.fr/eli/loi/2026/12/30/CPPX2622903L/jo/texte

Les `.xml` sont les articles tels que servis ; le `.txt` est leur transcription.

**Où le moteur s'en sert.** `logiciel/donnees/vocabulaire.json`, `mesures.prelevement_sans_taux_transmis` : les trois grilles du taux non
personnalisé, au premier jour du troisième mois suivant la loi (art. 2). `logiciel/donnees/vocabulaire.json`,
`taxe_sur_les_salaires` : le relèvement de la première tranche de l'impôt (art. 2, I, H), dont se relèvent les limites de la
taxe sur les salaires et le tarif de la retenue à la source d'un non-résident (`droit/src/grammaire/mesures/relevements.rs`) ;
`atelier/sources/equivalence/regles/loi-de-finances-2027-*.txt` : la même tranche, dont se relève l'abattement des associations. `revenus_de_remplacement` : la
CSG des indemnités journalières de maladie, d'accident du travail et de maladie professionnelle (art. 2, II et IV, B), lue par `mesures/revenus_de_remplacement.rs`.

`permanents-base.json` : l'impôt des indemnités de rupture (art. 2, I, B) et des indemnités journalières d'accident (art. 2,
I, C). L'article 2, I ne dit pas sa date d'effet : c'est le lendemain de la publication (Code civil, art. 1), soit le 1er janvier
2027 ; `fin_de_contrat.rs` et `indemnites_journalieres.rs` la lisent.

**Lu, sans calcul qui le prenne** : la prime de carburant (art. 2, III), que le logiciel n'a pas de rubrique pour verser ; le
forfait mobilités durables garde sa limite de 600 €. Le versement mobilité (art. 86 et 87) : ses dates d'effet et le taux des
syndicats, que la table de l'Urssaf porte.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `dila-jorf-loi-2026-1330-20261231-article-2.xml` : `aae51ac9880f36f2851c73785d5648474eec39514c63cf66cb0cddd10022cd43`
- `dila-jorf-loi-2026-1330-20261231-article-86.xml` : `5c787c8ac85bb2531110abe7e87ded58935f8010ecbfdc1895847bab85f5716e`
- `dila-jorf-loi-2026-1330-20261231-article-87.xml` : `f0cd6a355c75c42d8a13dfb88f9e1d01070b861049ca6d61f047f15b6e40218a`
- `dila-jorf-loi-2026-1330-20261231-texte.xml` : `81fde3a537e4d74a9d420fe213e3bc1b1aef69a2883d1ecb096139582758e07d`
- `dila-jorf-loi-2026-1330-20261231.txt` : `c2004e7af05946aed464ba53f40f75350d377b617ecbb8a5a586a025e5008046`
