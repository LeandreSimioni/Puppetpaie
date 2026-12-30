# Audiens, « Paramètres 2027 » (fiche technique, 4 pages)

Relevée le 22/12/2026 à
https://www.audiens.org/files/live/sites/siteAudiens/files/03_documents/entreprise/Fiches-techniques/Parametres-et-taux-2027.pdf
(le PDF dit avoir été fabriqué le 01/12/2026 ; SHA-256 de l'original :
`e9853147440b52c45d5480b85d04c564df4db7047a96afee18d15a4a0c10e438`, gardé dans le dépôt privé,
`reference-privee/sources/audiens-parametres-2027/`). Ici, sa transcription (`textes lire-pdf`, tableaux en rangées).

## Ce qu'on en lit

- **p. 1** : T1 = 48 900 € l'année, 4 075 € le mois, 224 € la journée ; T2 = 342 300 €, 28 525 €, 1 568 €.
- **p. 3** : les taux de retraite complémentaire, de CEG, de CET et d'Apec, population par population.
- **p. 4** : prévoyance des intermittents : 0,265 % salarial ; 0,485 % patronal (non cadres), 1,025 % (cadres) ; fonds
  collectif 0,77 % et 0,81 % ; « la CCN des entreprises artistiques et culturelles prévoit un taux spécifique en
  prévoyance pour les intermittents cadres ».
- **p. 4** : Congés Spectacles, « Pour la période du 1er janvier 2027 au 31 mars 2028 : 15,50% ».

## Où le moteur s'en sert

`logiciel/donnees/bareme.json`, depuis le 01/01/2027 : le plafond journalier (224 €) et la prévoyance des intermittents et
des cadres (p. 4). `logiciel/donnees/vocabulaire.json` : la retraite, l'Apec (p. 3), et les Congés Spectacles (p. 4), aux taux de 2026.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `audiens-parametres-et-taux-2027-20261222.txt` : `6bcaa4ab9812c93dbba4a0a4f0bea1cc994b362752bffa717bd4af8127e8af30`
