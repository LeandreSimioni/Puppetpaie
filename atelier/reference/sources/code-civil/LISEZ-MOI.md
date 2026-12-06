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
Inférence : un avenant modifie un contrat conclu ; un contrat parti et pas signé n'a pas de consentement à modifier, il se
refait et le nouveau annule et remplace l'ancien (`engagement::etats::ARefaire::Contrat`, `contrat_a_refaire`).

## La force majeure : 1218, 1351 et 1351-1

- **La force majeure a trois conditions, toutes à la fois** (1218) : un événement « échappant au contrôle du débiteur », qui
  « ne pouvait être raisonnablement prévu lors de la conclusion du contrat » et dont « les effets ne peuvent être évités par
  des mesures appropriées ». Empêchement temporaire : l'exécution est suspendue ; définitif : le contrat est résolu de plein
  droit et les parties sont libérées « dans les conditions prévues aux articles 1351 et 1351-1 ».
- **1351** : « L'impossibilité d'exécuter la prestation libère le débiteur à due concurrence lorsqu'elle procède d'un cas
  de force majeure et qu'elle est définitive, à moins qu'il n'ait convenu de s'en charger ou qu'il ait été préalablement
  mis en demeure. » **1351-1** : la perte de la chose due ; il ne concerne pas un contrat de travail.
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

- `articles-20261202.md` : `c5ccf7a21abf79155c16db4a9e5dacfeaed11a330d3bf1b843965f9ccc7efe8f`
- `articles-20261203.md` : `839a476c29be48e8241f7f51f5fed96e0551b882575cc2c443c776028508dbd9`
- `releve.json` : `93a73564648a2d89fd26545db9fbc12f60b024216beecce2ca467b6409f4617b`
- `xml/1193.xml` : `7ff365498f9a5bd515998288cff3d76a50d490f94b044e798fd3c9d0a595a159`
- `xml/1218.xml` : `458257748af183dd2fe44649ebc806d63143db987e3f75ff17725697347476af`
- `xml/1351-1.xml` : `25990afef12ea1fb0650d345305eba586e5e46db87d2ab53eed624d620c7cd13`
- `xml/1351.xml` : `b4b68448b9770c3f6432270e6a6b71804d6dafcb5b7e2ef61e64ee814d58a6ca`
- `xml-versions/1193-20161001.xml` : `7ff365498f9a5bd515998288cff3d76a50d490f94b044e798fd3c9d0a595a159`
- `xml-versions/1218-20161001.xml` : `458257748af183dd2fe44649ebc806d63143db987e3f75ff17725697347476af`
- `xml-versions/1351-1-20161001.xml` : `25990afef12ea1fb0650d345305eba586e5e46db87d2ab53eed624d620c7cd13`
- `xml-versions/1351-20161001.xml` : `b4b68448b9770c3f6432270e6a6b71804d6dafcb5b7e2ef61e64ee814d58a6ca`
