# Le guide des obligations sociales du spectacle (ministère de la Culture, juillet 2013)

## Ce qui est déposé ici

- **`culture-guide-obligations-sociales-spectacle-20130701.pdf`** : « Guide des obligations sociales liées à l'emploi
  d'artistes et de techniciens dans les secteurs du spectacle vivant et enregistré », Direction générale de la création
  artistique, avec le concours de la Direction générale du travail et de la Direction de la sécurité sociale, juillet
  2013, tel que servi.
  - D'où : `https://www.culture.gouv.fr/content/download/99123/file/Guide_des_obligations_sociales_du_spectacle_vivant_et_enregistre.pdf`
    (HTTP 200, `application/pdf`, 398 866 octets), relevé le 22/11/2026.
- **`culture-guide-obligations-sociales-spectacle-20130701.txt`** : sa transcription (`pdftotext -layout`), que le
  code cite par ses lignes.

Le guide date de 2013 : **ses chiffres et ses taux ne valent plus** (il le dit lui-même et renvoie à l'Urssaf) ; on
n'en lit aucun. On n'en lit que ce qui suit, qui ne dépend d'aucun taux.

## Ce qu'on en lit

- **Fiche sur la déduction forfaitaire spécifique, « Nota »** (lignes 1508-1511 du `.txt`) : « les prestations sociales
  servies au salarié seront calculées sur l'assiette des cotisations prise en compte. La déduction effectuée sur
  l'assiette des cotisations entraîne donc une diminution des prestations associées au versement des cotisations (par
  exemple, droit à retraite). »

C'est ce que le BOSS appelle, sans le détailler, les « conséquences sur la validation de ses droits aux assurances
sociales » dont le salarié doit être informé (`boss/boss-frais-professionnels-20261013.txt`, § 2190).

## Où le moteur s'en sert

- `logiciel/donnees/organismes-base.json`, `versements.retraite` : le nom de l'institution de retraite du spectacle,
  « Audiens Retraite ».
- `atelier/sources/documents/src/fiche_questionnaire.rs`, l'explication « En savoir plus » de la question sur la
  déduction forfaitaire spécifique (la page `puppetpaie.fr/fiche/` et le courriel de la demande de fiche).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `culture-guide-obligations-sociales-spectacle-20130701.pdf` : `e770c3799baa6dea53438826ddb01815c431c408e318d269f9d3f2b5d53787c0`
- `culture-guide-obligations-sociales-spectacle-20130701.txt` : `dfaa5b1132fd6fb0d4b2a55021b6da116804b5e7c22d9ecc977ffcad5528ee33`
