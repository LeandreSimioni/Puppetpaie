# Le service civique : ce que fait la structure qui accueille

Relevé le 23/12/2026, pour la réponse « J'accueille un service civique » de puppetpaie.fr (`atelier/site/questions/`).
Un volontaire n'est pas un salarié : le logiciel ne lui fait ni paie ni déclaration. La fiche Employeur le nomme (« Services
civiques »), l'état des virements lui vire sa prestation (`droit::service_civique`, `service-civique-base.json`) et le
registre du personnel l'inscrit dans une partie à part (`documents::etats_personnel`).

| fichier | ce que c'est |
|---|---|
| `service-civique-guide-des-organismes-2019.pdf`, `.txt` | le guide des organismes de l'Agence du Service Civique (https://www.service-civique.gouv.fr/api/media/assets/document/asc-guide-organisme-2019-web1-1-.pdf) ; ses montants sont ceux de 2018 |
| `service-civique-livret-d-accueil-20260715.pdf`, `.txt` | le livret du volontaire, version du 15/07/2026 (https://www.service-civique.gouv.fr/api/media/assets/document/livret-d-accueil-service-civique.pdf) |
| `service-public-f31706-extrait-20260717.md` | extraits de la page de Service Public, qui portent les montants exacts de 2026 |

## Ce qu'on en lit

- Pas de DPAE : « il n'est pas nécessaire d'établir une déclaration unique d'embauche (DUE), les volontaires n'étant pas des
  salariés et ne relevant pas du droit du travail » (guide, 4) ; le contrat se saisit dans ELISA.
- L'indemnité « est directement versée au volontaire par l'Agence de Services et de Paiement » (guide, 4.1) ; 504,98 € en 2026.
- La prestation de subsistance, 114,85 € au moins en 2026, en nature ou en espèces : au montant fixé, pas de cotisation et
  « aucune formalité particulière déclarative n'est imposée » (guide, 4.3, 1er cas). Au-dessus : en espèces, seulement des
  dépenses réellement engagées ; en nature, « la totalité » est requalifiée en rémunération et cotise (2e cas).
- Le registre du personnel : une « partie spécifique » (code du travail, art. L. 1221-13,
  `../code-du-travail/xml/L1221-13.xml`).
- Pas de bulletin de paie : une **inférence**, aucun de ces textes ne nomme le bulletin ; elle suit de ce que le volontaire
  n'est pas un salarié.

SHA-256 :

- `service-civique-guide-des-organismes-2019.pdf` : `806950c2694637cb4966a99209aa9998890289bd26a4756279713bfc4b36b5d3`
- `service-civique-livret-d-accueil-20260715.pdf` : `16f371aaf0b4882f86fd49df29c16f1685f55d7cbdc5e51ff3d994241d14f95c`
- `service-civique-guide-des-organismes-2019.txt` : `6f45cadad9086d4b1bf13f157b23313ae2b60f110f9e5cea47f277dbfb4ccf16`
- `service-civique-livret-d-accueil-20260715.txt` : `0c3a50f1f9f1be6faf165412e8e5b48e370e27452365623bbb8c5a0b32a1884a`
- `service-public-f31706-extrait-20260717.md` : `5caca4d42e0c5fb3a292ecede7f51fe7eb6fc7d81b1a1e63d1dc39a4ea49e1a7`

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `service-civique-guide-des-organismes-2019.pdf` : `806950c2694637cb4966a99209aa9998890289bd26a4756279713bfc4b36b5d3`
- `service-civique-guide-des-organismes-2019.txt` : `6f45cadad9086d4b1bf13f157b23313ae2b60f110f9e5cea47f277dbfb4ccf16`
- `service-civique-livret-d-accueil-20260715.pdf` : `16f371aaf0b4882f86fd49df29c16f1685f55d7cbdc5e51ff3d994241d14f95c`
- `service-civique-livret-d-accueil-20260715.txt` : `0c3a50f1f9f1be6faf165412e8e5b48e370e27452365623bbb8c5a0b32a1884a`
- `service-public-f31706-extrait-20260717.md` : `5caca4d42e0c5fb3a292ecede7f51fe7eb6fc7d81b1a1e63d1dc39a4ea49e1a7`
