# L'apprentissage et les stages

Cinq pages relevées par Léandre le 22/12/2026 (ticket #804), en PDF tel que servi, et leur texte (`pdftotext -layout`).

| Fichier | Émetteur, URL | Ce qu'il dit |
|---|---|---|
| `boss-exoneration-contrat-d-apprentissage-20261201` | BOSS, `boss.gouv.fr/portail/accueil/exonerations/exoneration-contrat-dapprentissa.html`, version en vigueur au 01/12/2026 | l'exonération des cotisations salariales et de la CSG-CRDS jusqu'à 50 % du SMIC (79 %, et CSG-CRDS sur rien, pour un contrat exécuté avant le 01/03/2025), son plafond par mois, ses prorata, la réduction générale |
| `urssaf-embaucher-en-contrat-d-apprentissage-20260703` | Urssaf, `urssaf.fr/accueil/employeur/`, page « Embaucher un alternant en contrat d'apprentissage », à jour du 03/07/2026 | les codes types de personnel (726, 727, 423, 100, 772, 260, 236, 332, 668), les formalités (cerfa FA13, DPAE, Opco) |
| `urssaf-accueillir-un-stagiaire-etudiant-20260612` | Urssaf, `urssaf.fr/accueil/employeur/`, page « Accueillir un stagiaire étudiant », à jour du 12/06/2026 | la gratification et sa franchise (15 % du plafond horaire), ce qui est dû au-delà, quand le stage se déclare en DSN, ses codes |
| `net-entreprises-fiche1332-declarer-un-stagiaire-20250322` | net-entreprises, base de connaissances DSN, fiche 1332, `net-entreprises.custhelp.com/app/answers/detail_dsn/a_id/1332`, modifiée le 22/03/2025 | la déclaration d'un stagiaire, bloc par bloc : 40, 51 (001, 002, 003, 010), 62, 71, 78, 81 (022), les CTP 100, 260, 900 et 901 ; il ne compte pas dans l'effectif. L'impression du téléphone coupe la fin de quelques lignes |
| `legifrance-code-de-l-education-l124-1-a-l124-20-20261222` | Légifrance, code de l'éducation, articles L124-1 à L124-20 | la convention de stage, sa durée, la gratification |
| `legi-apprentissage-et-professionnalisation-20261222` | entrepôt LEGI de la DILA (`../legi-entrepot/`), relevé le 22/12/2026 | le salaire minimum des apprentis (D. 6222-26 à D. 6222-34) et des contrats de professionnalisation (D. 6325-14 à D. 6325-18), l'exonération (L. 6243-2, D. 6243-5), la taxe d'apprentissage (L. 6241-1, L. 6241-1-1, D. 6241-8) et la formation (L. 6331-1) |

## Où le moteur s'en sert

- `logiciel/donnees/contrat-d-apprentissage-base.json` cite les plafonds, les minimums et l'impôt ; `droit::contrat_d_apprentissage`
  en a les formules, `engagement::apprentissage` la ligne du bulletin, `engagement::minima` l'avertissement sous le minimum.
- `declarations::dsn` écrit le dispositif 64 ou 65, le diplôme préparé, les codes 001, 002 et 109, et les CTP 726, 727 et 423
  (`organismes-base.json`).
- `logiciel/donnees/stage-base.json` cite la franchise, le temps de présence et la durée d'un stage (`droit::stage`) ; `engagement::stage` en
  fait la gratification du mois, et y compte les avantages en nature quand elle n'est pas obligatoire, `droit::bareme::bareme_du_stage` ses cotisations, `declarations::dsn` le code 022 et les rémunérations du bloc 51 (fiche 1332). `documents::fin_de_contrat` écrit
  l'attestation de stage : ses deux mentions sont celles de la page de l'Urssaf.
  La page de l'Urssaf dit la CSG du stagiaire sur « 97% » de l'excédent ; le moteur applique 98,25 %, l'abattement de 1,75 % de la
  loi (CSS L. 136-2, I, 1°, `../code-de-la-securite-sociale/articles-20261102.md`).
- Sous onze salariés, la rémunération d'un apprenti n'est soumise ni à la taxe d'apprentissage, ni à la contribution à la
  formation, ni à la taxe sur les salaires (`bareme::bareme_apprenti`, `Assiette::ApprentiSansTaxes`).
- L'exonération mensuelle de toute la taxe d'apprentissage (L. 6241-1, IV ; D. 6241-8) se décide sur les paies du mois d'avant
  (`engagement::taxe_apprentissage`) ; la DSN, l'export comptable et l'état des organismes la lisent.
