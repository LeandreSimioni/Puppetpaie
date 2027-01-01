# Les taux de versement mobilité par commune

| fichier | ce que c'est | relevé |
|---|---|---|
| `urssaf-table-taux-vm-vma-vmrr-20261030.csv` (SHA-256 `5771b850d455efed86b5498e952d0ac2457c67fe2e8f89368240fac6cc5532df` ; UTF-8 avec BOM, fins de ligne CRLF, gardées telles quelles) | **la table de l'Urssaf Caisse nationale « Table_Taux_VM_VMA_VMRR »** (open.urssaf.fr, **licence ODbL**), exportée en CSV | transmis par Léandre le 30/10/2026 |
| `urssaf-table-taux-vm-vma-vmrr-20261211.csv` (UTF-8 avec BOM, fins de ligne CRLF, gardées telles quelles) | la même table, exportée en CSV par l'API d'open.urssaf.fr (`/api/explore/v2.1/catalog/datasets/table_taux_vmrr/exports/csv`), modifiée le 11/12/2026 : 70 064 lignes | relevé le 21/12/2026 |
| `datagouv-taux-versement-mobilite-par-commune-20261030.csv` (SHA-256 `cc63227d0530e41f662c216468eefc51fcc7f664087d50b2ee9552ec2bde17c6`) | « Taux de versement mobilité en vigueur par commune, avec la zone de versement et l'AOM », jeu de data.gouv.fr (producteur Emet Expertise, **licence ODbL**), dérivé de la table de l'Urssaf (« fichier Urssaf modifié le 09/09/2026 », relevé du 22/09/2026) ; sa page : `datagouv-page-jeu-versement-mobilite-20261030.md` (et le PDF) | transmis par Léandre le 30/10/2026 |
| `economie-gouv-versement-mobilite-20260622.pdf` (sa transcription : `economie-gouv-versement-mobilite-20260622.txt`, par `pdftotext -layout`) | « Versement mobilité : êtes-vous concerné ? », Bercy infos Entreprises (economie.gouv.fr), écrite le 22/06/2026 : qui le paie, à partir de quel effectif, comment il se déclare (CTP 900, 901, 820 et 822) | transmis par Léandre le 21/12/2026 (le site refuse le nuage) |
| `urssaf-versement-mobilite-20261231.pdf` (sa transcription : `urssaf-versement-mobilite-20261231.txt`, par `pdftotext -layout`) | « Le versement mobilité et le versement mobilité additionnel », Urssaf (https://www.urssaf.fr/accueil/employeur/cotisations/liste-cotisations/versement-mobilite.html), mise à jour le 29/05/2026 : qui le paie, qui peut en être exonéré et par quelle démarche, l'effectif, l'assiette | transmis par Léandre le 31/12/2026 |

Données sous licence Open Database License (ODbL) : republiées ici telles quelles, avec leur source.

## Ce qu'on en lit

- **La table de l'Urssaf fait foi.** Une ligne par commune et par période (69 330 lignes) : `code_commune`,
  `nom_commune`, `region`, `date_debut`, `date_fin` (vide : en vigueur ; 20 555 lignes), `taux_vm` (versement mobilité,
  en %), `taux_vma` (additionnel), `taux_vmr` (régional et rural), `code_partenaire_vm`, `code_partenaire_vma`,
  `code_partenaire_vmr` (l'organisme percepteur). Exemple : Nantes (44109) a ses taux depuis le 01/01/1992 (1,7 %), puis
  1,8 % du 01/01/2005 au 30/06/2011, etc.
- **La table de data.gouv.fr** n'en est qu'un dérivé : le seul taux en vigueur au 09/09/2026, sans date d'effet, avec en plus
  le nom de l'autorité organisatrice de la mobilité (`aom`), tiré de la liste du Cerema.

## Où le moteur s'en sert

- `logiciel/donnees/versement-mobilite.csv` est ce qu'une paie lit de la table du 11/12/2026 (`sources.json`, `urssaf-taux-versement-mobilite`) : les périodes encore en vigueur depuis la plus ancienne valeur du barème livré, et les seules colonnes de la commune, des dates et des taux (`textes reduire-tables`, `droit::mobilite::pour_les_paies` ; la table déposée reste entière, et le test `referentiels` vérifie l'une par l'autre). `droit::mobilite` la lit : à la commune du siège ou d'un établissement, que son adresse dit (code INSEE) et au dernier jour de la période de la paie, le taux du versement mobilité (`taux_vm`), de l'additionnel (`taux_vma`) et du régional et rural (`taux_vmr`) ; une commune que la table n'a pas n'en a aucun.
- La fiche de Bercy infos dit les codes types de personnel du bordereau (`declarations::dsn`, `lignes_bordereau` ; `droit::bareme::SorteDeMobilite::ctp`) : le versement mobilité sur le CTP 900, l'additionnel sur le 901, le régional et rural sur le 820, et sur le 822 « en cas d'application de taux réduits » (l. 170-173 de la transcription). **Inférence** : ces « taux réduits » sont ceux des artistes, que l'Urssaf dit réduits de 30 % pour le versement mobilité (`../urssaf-taux-reduits-artistes/urssaf-taux-reduits-cas-particuliers-20261123.txt`, l. 40-53), et non le taux qu'une région baisse sur certains EPCI (le taux de la commune dans la table de l'Urssaf, sous le 820) : le VMRR d'un artiste va donc au 822, « VM REGIONAL ET RURAL-TX MINO » dans la table des CTP, comme son versement mobilité au 921 « TX MINORE 30% ».
- **Inférence** : la table recense les communes où un versement est institué ; une commune absente n'en doit pas. Une période se lit du `date_debut` au `date_fin` compris (vide : en vigueur).
- La page de l'Urssaf dit de qui vient l'exonération d'une association reconnue d'utilité publique (l'autorité organisatrice de la mobilité) : le « i » des cases `versement_mobilite_exonere` et `siege_exonere_du_versement_mobilite` de `champs-base.json`.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `datagouv-page-jeu-versement-mobilite-20261030.md` : `07673002203cb79254c212dff181b772d54a0471bebde0d91bead5c0161a2f6d`
- `datagouv-page-jeu-versement-mobilite-20261030.pdf` : `4a096eebef3426c9b0ff416da08a7ccaa0eadb20574271397efc76f80c813a6f`
- `datagouv-taux-versement-mobilite-par-commune-20261030.csv` : `cc63227d0530e41f662c216468eefc51fcc7f664087d50b2ee9552ec2bde17c6`
- `economie-gouv-versement-mobilite-20260622.pdf` : `ffb7e09ec726e6c041a4280db90dce8bd1cd08e17e640d9bec4165d02db5392b`
- `economie-gouv-versement-mobilite-20260622.txt` : `dc083a398c7762e15ed1ca04eff2c571f32cb7a081be0a3924bb600848b16e7d`
- `urssaf-table-taux-vm-vma-vmrr-20261030.csv` : `5771b850d455efed86b5498e952d0ac2457c67fe2e8f89368240fac6cc5532df`
- `urssaf-table-taux-vm-vma-vmrr-20261211.csv` : `c68600d8d94960ca62fa2ee59239e3b838406933e98dce40a9dd321905ca8616`
- `urssaf-versement-mobilite-20261231.pdf` : `b7cb31a299d394fd7a39cdee3e9a9df6402f5e91491adcf6c46bc45202b05fee`
- `urssaf-versement-mobilite-20261231.txt` : `71c2a656eaee0a7a4fea13d6d539b62732811636e73f771e10a473e75470e462`
