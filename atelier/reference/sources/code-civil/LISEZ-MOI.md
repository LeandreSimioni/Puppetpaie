# Le code civil

Relevé par `moteur-atelier releve-codes` (`atelier/src/releve/codes/textes.rs`, texte `civil`, `LEGITEXT000006070721`),
dans la base LEGI de la DILA, comme les autres codes : `releve.json` (la version de chaque article et son identifiant),
`xml/` (le XML de chaque article) et `articles-<date>.md` (le document lisible, `rapport`). Son LEGITEXT se lit dans les
liens des articles du code du travail déposés qui le citent (« Code civil - art. 2377 », `../code-du-travail/xml/`).

| article | domaine | ce qu'on en lit |
|---|---|---|
| 1193 | `force_obligatoire` | la force obligatoire du contrat |
| 1218 | `force_majeure` | la force majeure en matière contractuelle |
| 1351, 1351-1 | `force_majeure` | ce que devient l'obligation quand la force majeure la rend impossible ; 1218 y renvoie |

## La force obligatoire : 1193

« Les contrats ne peuvent être modifiés ou révoqués que du consentement mutuel des parties, ou pour les causes que la loi
autorise. »

**Où le moteur s'en sert** : avec L1221-1 du code du travail (le contrat de travail est soumis au droit commun,
`../code-du-travail/LISEZ-MOI.md`), il fonde l'avenant qu'un changement d'un terme du contrat (salaire, durée du travail,
emploi) fait signer au salarié : `engagement::signe_ailleurs`, `documents::avenant`, et les contrats faits dans le logiciel.

## La force majeure : 1218, 1351 et 1351-1

- **La force majeure a trois conditions, toutes à la fois** (1218) : un événement « échappant au contrôle du débiteur », qui
  « ne pouvait être raisonnablement prévu lors de la conclusion du contrat » et dont « les effets ne peuvent être évités par
  des mesures appropriées ». Empêchement temporaire : l'exécution est suspendue ; définitif : le contrat est résolu de plein
  droit et les parties sont libérées « dans les conditions prévues aux articles 1351 et 1351-1 ».
- C'est la « force majeure » que nomment L. 1243-1 et L. 1243-4 du code du travail (`../code-du-travail/`) pour la rupture
  anticipée d'un CDD, et le motif 083 de S21.G00.62.002 (« Rupture pour force majeure ou fait du prince »). Une
  représentation que la compagnie annule n'en est pas une d'elle-même : c'est la compagnie, débitrice du contrat, qui
  décide, et le salaire se doit (décision de Léandre du 30/10/2026, que ce texte appuie : inférence, la jurisprudence n'est
  pas déposée).

**Où le moteur s'en sert** :

- `logiciel/donnees/contrats-base.json` : les motifs de rupture 036 (sa phrase « hors faute grave, force majeure ou
  inaptitude », L. 1243-4) et 083 ; la phrase « rupture » du contrat d'usage.
- `routes/src/ouverture.rs` (« LES DATES ET LA TRANSACTION SELON LE MOTIF ») : la date de notification que la norme
  exige pour le motif 083.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).
