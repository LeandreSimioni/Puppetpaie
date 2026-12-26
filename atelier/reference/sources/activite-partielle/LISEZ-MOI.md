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
