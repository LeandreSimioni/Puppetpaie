# Code des impositions sur les biens et services : les plafonds de la franchise de TVA à partir de 2027

Relevé par Léandre sur Légifrance le 28/12/2026 (Légifrance refuse le conteneur), « à venir, version du 01 janv. 2027 ».

| fichier | ce que c'est |
|---|---|
| `legifrance-cibs-L233-9-20270101.pdf` | l'article L233-9, imprimé de Légifrance (https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000054518717) |
| `legifrance-cibs-L233-10-20270101.pdf` | l'article L233-10, imprimé de Légifrance (https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000054518719) |
| `legifrance-cibs-L233-9-L233-10-20270101.md` | leur transcription, mot pour mot ; une cellule qui vaut pour deux lignes y est répétée |

Les identifiants viennent des liens du CGI, art. 231, version du 1er janvier 2027
(`../code-general-des-impots/xml-versions/231-LEGIARTI000054567303.xml`), qui renvoie à ces deux articles.

## Ce qu'on en lit

Au 1er janvier 2027, ces articles prennent la place du CGI, art. 293 B, I et I bis. Les montants d'une compagnie ne changent
pas : 85 000 € pour toutes les opérations et 37 500 € pour les prestations de services, l'année civile d'avant. L'article
L233-10 (avocat, auteur, artiste-interprète) ne vise pas une compagnie employeur.

## Où le moteur s'en sert

Les plafonds sous lesquels une compagnie ne doit pas la taxe sur les salaires, à partir de 2027
(`taxe_sur_les_salaires.plafonds_franchise`, `logiciel/donnees/bareme.json`), et leurs avis (`avis-base.json`,
`franchise_de_tva` ; `champs-base.json`, `sous_franchise`).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `legifrance-cibs-L233-10-20270101.pdf` : `93ba4fa9753c7a51b35a8114cf71d9ad5ba1a40858f79fe3335c1c50889d9e54`
- `legifrance-cibs-L233-9-20270101.pdf` : `100316a2592f545cc3c5f6368f71be7c3ca3aaabb014ddf478025995032e5a71`
- `legifrance-cibs-L233-9-L233-10-20270101.md` : `f0f7ae7268675bde9b0c54da43c9af50f301d78dfd72316c15bdc75de21f0d96`
