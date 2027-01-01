# Urssaf — « Les frais professionnels » (les montants de l'année)

Relevée par Léandre depuis son poste le 03/11/2026 (urssaf.fr refuse le conteneur) : la page « Les frais professionnels »
d'urssaf.fr, « mis à jour le 30 octobre 2026 », imprimée en PDF.

| fichier | ce que c'est | SHA-256 |
|---|---|---|
| `urssaf-frais-professionnels-20261030.pdf` | la page, imprimée | `80d60c58…49ecb2bd` |
| `urssaf-frais-professionnels-20261030.txt` | sa transcription (`pdftotext -layout`) | `c56bf4dd…edb54d79` |

## La page de 2027

`urssaf-frais-professionnels-20270101.pdf`, relevée par Léandre le 31/12/2026, « mis à jour le 01 janvier 2027 » ; sa transcription
(`textes lire-pdf`, tableaux en rangées) porte le même nom. La grammaire y lit les limites de 2027 (`vocabulaire.json`,
`limites_des_frais`) : repas, grand déplacement en métropole, hébergement provisoire. Lu, sans lecteur dans le moteur : le petit
déplacement (encore ceux de 2026), l'installation dans un nouveau logement, le télétravail, les mobilités durables.

## Ce qu'on en lit

L'arrêté du 4 septembre 2025 (`../dfs/arrete-2025-frais-professionnels/`) fixe les montants en vigueur le 07/09/2025 et
les revalorise chaque 1er janvier (art. 10) ; cette page publie les montants revalorisés.

- **Repas, montants pour 2026** (l. 120-135) : 7,50 € sur le lieu de travail ; 21,40 € en déplacement, contraint de
  prendre son repas au restaurant ; 10,40 € en déplacement, non contraint.
- **Grand déplacement en métropole, montants pour 2026** (l. 772-820) : repas 21,40 € les trois premiers mois (18,20 €
  du 4e au 24e mois, 15,00 € du 24e au 72e) ; logement et petit déjeuner à Paris et dans les Hauts-de-Seine, la
  Seine-Saint-Denis et le Val-de-Marne 76,60 € (65,10 €, 53,60 €), dans les autres départements 56,80 € (48,30 €,
  39,80 €). L. 761-769 : les montants valent pour trois mois de déplacement, continus ou discontinus ; réduits de 15 % à
  compter du 4e mois, de 30 % à compter du 25e, et rien au-delà de six ans. **L'arrêté du 4 septembre 2025 dit autre
  chose au-delà de deux ans** (art. 5, II : 70 % « jusqu'au soixantième mois », rien au-delà) : la page reprend la durée
  de l'arrêté de 2002 (quatre années supplémentaires). Le moteur suit l'arrêté (rien d'exonéré au-delà du 60e mois) et
  calcule les montants réduits depuis la limite des trois premiers mois (85 % puis 70 %, à la dizaine de centimes la plus
  proche, `engagement::ligne::PalierDAffectation::limite`) : il ne les recopie pas. Ceux de cette page en sont le
  contrôle, et ils tombent juste (76,60 → 65,10 et 53,60 ; 56,80 → 48,30 et 39,80 ; 21,40 → 18,20 et 15,00).
- **Outre-mer, montants depuis le 22 septembre 2023** (l. 827-887) : Martinique, Guadeloupe, Guyane, La Réunion, Mayotte,
  Saint-Pierre-et-Miquelon, Saint-Barthélemy, Saint-Martin : hébergement 120 € (102 €, 84 €), repas 20 € (17 €, 14 €) ;
  Nouvelle-Calédonie, Wallis-et-Futuna, Polynésie française : hébergement 120 € (102 €, 84 €), repas 24 € (20,40 €,
  16,80 €). Le moteur lit ceux des trois premiers mois au barème (`frais_hors_metropole`, l'arrêté du 3 juillet 2006),
  pour une ligne qui dit son territoire, et en calcule les réduits comme en métropole ; ils tombent juste (120 → 102 et
  84 ; 20 → 17 et 14 ; 24 → 20,40 et 16,80).
- **Étranger** (l. 899-921) : l'indemnité de mission du pays, « consultables sur le site du ministère de l'Économie »
  (les taux de chancellerie), réduite de 65 % si le salarié est logé, de 17,5 % ou 35 % s'il est nourri. Le moteur ne les
  applique pas.

## Où le moteur s'en sert

Les limites de 2026 du barème : `logiciel/donnees/vocabulaire.json`,
(`engagement::frais_au_dela`). Les montants réduits au-delà de trois mois sur un même lieu : aucun n'est recopié, ils
servent de contrôle du calcul (`engagement::ligne::PalierDAffectation::limite`, et le palier que le moteur compte,
`engagement::affectation`).

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `urssaf-frais-professionnels-20261030.pdf` : `80d60c58343f964cd708e100e5fc9336a15f3868b288b4ec167d1e3e49ecb2bd`
- `urssaf-frais-professionnels-20261030.txt` : `c56bf4dd1b8a15fb606caa70facae08e8dfa1aa7b47d2c08bbce2222edb54d79`
- `urssaf-frais-professionnels-20270101.pdf` : `40e3c257de2cb270a27f9252ce6579e66773ccd744771f9db0bc14a027717aef`
- `urssaf-frais-professionnels-20270101.txt` : `92a81fd22897a984b3060d20bd7a5f7e5784470b284f25f0179aa68c23de13e9`
