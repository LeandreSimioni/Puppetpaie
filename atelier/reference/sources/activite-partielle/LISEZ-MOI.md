# L'activité partielle (chômage partiel)

Relevé le 26/12/2026 par `curl`, depuis le conteneur. Chaque page : le brut (`.html`) et sa transcription (`.txt`). Le nom porte la
date de modification que la page affiche.

| fichier | URL | ce qu'on en lit |
|---|---|---|
| `net-entreprises-fiche2309-…` | https://net-entreprises.custhelp.com/app/answers/detail_dsn/a_id/2309/ | le bloc 65 motif 602, la rémunération 019 (heures et indemnité légale seule), l'activité 02, le plafond réduit, le complément traité comme un salaire depuis 2023 |
| `net-entreprises-fiche2315-…` | https://net-entreprises.custhelp.com/app/answers/detail_dsn/a_id/2315/ | trois exemples chiffrés : horaire réduit, fermeture, fermeture sur deux mois ; la base 04 = (salaire + indemnité) × 98,25 % |
| `service-public-F13898-…` | https://www.service-public.gouv.fr/particuliers/vosdroits/F13898 | l'indemnité de décembre 2026 : 60 % du brut, 9,90 € au moins et 33,78 € au plus par heure |

Les règles elles-mêmes sont dans le code du travail (L. 5122-1 à -5, R. 5122-11, -18 et -19, D. 5122-13 et -15, L. 3232-5) et le code de la
sécurité sociale (L. 136-8, II, 1° : CSG à 6,2 %), que garde l'entrepôt LEGI.

**Les cachets** : D. 5122-15, II, 4° ne compte 7 heures par cachet annulé que pour une annulation « liée à l'épidémie de covid-19 ».
Aucun texte relevé ici ne convertit un cachet en heures dans un autre cas.

**Où le moteur s'en sert** : la rémunération de type 019, ses heures et son montant (`declarations::dsn::remunerations`, fiche 2309) ;
la suspension de motif 602 (`permanents-base.json`, fiche 2315) ; le minimum d'une heure depuis le 01/12/2026
(`bareme.json`, `activite_partielle`, service-public).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `net-entreprises-fiche2309-activite-partielle-20250627.html` : `e614618bece9b79d3ab855b2d76670ef5be95f33579d118c10d787cbf2819f1d`
- `net-entreprises-fiche2309-activite-partielle-20250627.txt` : `f53fadccf4a1f3ea6990e66a294c0681842781b7200c2c7d55ac1cf7ef5eb298`
- `net-entreprises-fiche2315-chomage-sans-rupture-20250701.html` : `c4076bb9b0089e9f6fd6409200d9c43452ebfe29b221023ae75a57885aaed6a7`
- `net-entreprises-fiche2315-chomage-sans-rupture-20250701.txt` : `17140fe18fadc47c51592e8e1624c921dd8cf66a39318e21d6bdc71500717e38`
- `service-public-F13898-remuneration-activite-partielle-20261201.html` : `d4ef2f962bb5ac38ad84232673d46feed03afdb9612e3ba512eefe99ff716c85`
- `service-public-F13898-remuneration-activite-partielle-20261201.txt` : `dac170a5fa3687d8b8d3bae64c5209c9996d42e1659933e51182676db814914c`
