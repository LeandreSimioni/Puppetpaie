//! L'IMPORT AU NIVEAU DES ROUTES : ce que l'import compose et ecrit pour les routes de « Reprendre l'historique »
//! (`routes::import`, `routes::archives`), sur ce que l'import lit des pieces (la crate `import`). L'apercu du dossier
//! (`bulletins`), ce qui s'ecrit (`ecrite` : les engagements importes ; `fiches` : les fiches creees ou completees par
//! le chemin des fiches ; `completer` : ce qu'une fiche qui existe recoit), la nature des contrats que les bulletins
//! n'ont pas dite (`nature`), le salaire brut d'une paie reprise que ses pieces taisent (`brut`), la question d'identite qu'une DSN pose sur une fiche sans NIR (`identite`), le matricule qu'une DSN qui arrive
//! declare (`matricules`), ce que les DSN reprises disent de la configuration (`parametrage`), la regularisation
//! CASC-SVP des mois importes (`casc`), l'incident d'un document accepte sans etre lu (`incident`) et la relecture du
//! dossier apres une mise a jour (`relecture`). La reponse de
//! l'import (`import::reponse::Importation`) se dit dans celle des routes (`routes::import`, `CompteRenduDeLImport`).

pub mod brut;
pub mod bulletins;
pub mod casc;
pub mod completer;
pub mod ecrite;
pub mod fiches;
pub mod franchis;
pub mod identite;
pub mod lecteur;
pub mod lecture;
pub mod incident;
pub mod matricules;
pub mod nature;
pub mod parametrage;
pub mod relecture;
