# Code du travail -- extrait de l'entrepot LEGI (17/12/2026, le contrat d'un mannequin mis a disposition)

| | |
|---|---|
| source | base LEGI de la DILA, open data (`https://echanges.dila.gouv.fr/OPENDATA/LEGI/`), par l'entrepot local `atelier/reference/sources/legi-entrepot/` (`articles.jsonl.gz`, mis a jour le 2026-12-12, voir `etat.json`) |
| texte | Code du travail (`LEGITEXT000006072050`) |
| comment | **lu dans l'entrepot, PAS ecrit par `moteur-atelier releve-codes moissonner`** : ces articles sont dans `atelier/sources/atelier/src/releve/codes/textes.rs` (domaine `mannequins`), mais le binaire de l'atelier du depot date d'avant et ne les suit pas. Chaque article est la version `en_vigueur` de l'entrepot (`<ETAT>` VIGUEUR, `<DATE_FIN>` 2999-01-01), texte de la balise `BLOC_TEXTUEL/CONTENU`, mise en forme retiree, un alinea par ligne. Le prochain `moissonner`, avec le binaire refait, les ecrit dans `../code-du-travail/xml/`. |

---

### R7123-1 (`LEGIARTI000037584116`, en vigueur depuis le 2018-11-07, <ETAT> VIGUEUR, <DATE_FIN> 2999-01-01)

> Le contrat de travail conclu entre une agence de mannequins et chaque mannequin mis à la disposition d'un utilisateur est remis au mannequin, ou à ses représentants légaux, au plus tard dans les deux jours ouvrables suivant sa mise à disposition.
> Ce contrat comporte :
> 1° La date de la délivrance du contrat de mise à disposition prévu à l'article L. 7123-17 ;
> 2° La qualification du mannequin au regard des conventions et accords collectifs de travail applicables ;
> 3° Le montant, ou le cas échéant le taux horaire, et les modalités de fixation et de versement des salaires et rémunérations dus au mannequin ;
> 4° Une clause de rapatriement du mannequin à la charge de l'agence de mannequins lorsque la mission est réalisée hors du territoire métropolitain ou du lieu d'établissement de l'agence de mannequin lorsque celle-ci est établie dans le ressort d'une collectivité ultramarine. Cette clause n'est pas applicable en cas de rupture du contrat à l'initiative du mannequin, sauf si celui-ci est mineur ;
> 5° Le nom et l'adresse de la caisse de retraite complémentaire et, le cas échéant, de l'organisme de prévoyance dont relève l'agence de mannequins ;
> 6° Une clause précisant les conditions dans lesquelles est autorisée par le mannequin, ou ses représentants légaux, et rémunérée la vente ou l'exploitation de l'enregistrement de sa présentation, au sens de l'article L. 7123-6.

### R7123-2 (`LEGIARTI000018521645`, en vigueur depuis le 2008-05-01, <ETAT> VIGUEUR, <DATE_FIN> 2999-01-01)

> Le contrat de travail conclu entre une agence de mannequins et chaque mannequin mis à la disposition d'un utilisateur est signé par les représentants légaux du mannequin lorsque celui-ci est mineur. Celui-ci peut y apposer sa signature.
