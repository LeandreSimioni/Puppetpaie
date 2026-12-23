//! Les pages de la Configuration : une liste fermee, et leur nom, ecrit ici seul.

use socle::echec::R;

/// LE NOM D'UNE PAGE DE LA CONFIGURATION, tel que l'ecran le montre, en texte fixe : une phrase qui envoie la personne sur
/// une page le prend ici (`concat!("Le poser dans ", droit::page!(MotsDePasse), ".")`), et la page en fait un lien
/// (`enPhrase`, `js/avance.js`). Une page qui n'existe pas ne compile pas.
#[macro_export]
macro_rules! page {
    (Employeur) => { "Configuration › Employeur" };
    (Salaries) => { "Configuration › Salariés" };
    (Spectacles) => { "Configuration › Spectacles" };
    (Metiers) => { "Configuration › Métiers" };
    (Organismes) => { "Configuration › Organismes et contrats" };
    (ModelesContrat) => { "Configuration › Modèles de contrat" };
    (Rubriques) => { "Configuration › Rubriques" };
    (PlanComptable) => { "Configuration › Plan comptable" };
    (Import) => { "Configuration › Reprendre l'historique" };
    (Identite) => { "Configuration › Signature & tampon" };
    (MotsDePasse) => { "Configuration › Mots de passe" };
    (Drive) => { "Configuration › Le Drive" };
}

/// UNE PAGE DE LA CONFIGURATION : ou une case se remplit (`fiche::OuRemplir`), ou une route se voit
/// (`routes::catalogue::Place`), ou un message envoie la personne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Employeur,
    Salaries,
    Spectacles,
    Metiers,
    Organismes,
    ModelesContrat,
    Rubriques,
    PlanComptable,
    Import,
    Identite,
    MotsDePasse,
    Drive,
}

impl Page {
    pub const TOUTES: &'static [Page] = &[
        Page::Employeur,
        Page::Salaries,
        Page::Spectacles,
        Page::Metiers,
        Page::Organismes,
        Page::ModelesContrat,
        Page::Rubriques,
        Page::PlanComptable,
        Page::Import,
        Page::Identite,
        Page::MotsDePasse,
        Page::Drive,
    ];

    /// Son nom, tel que l'ecran le montre (`page!`).
    pub fn nom(self) -> &'static str {
        match self {
            Page::Employeur => page!(Employeur),
            Page::Salaries => page!(Salaries),
            Page::Spectacles => page!(Spectacles),
            Page::Metiers => page!(Metiers),
            Page::Organismes => page!(Organismes),
            Page::ModelesContrat => page!(ModelesContrat),
            Page::Rubriques => page!(Rubriques),
            Page::PlanComptable => page!(PlanComptable),
            Page::Import => page!(Import),
            Page::Identite => page!(Identite),
            Page::MotsDePasse => page!(MotsDePasse),
            Page::Drive => page!(Drive),
        }
    }

    /// La cle de l'onglet qui l'ouvre (`data-fiche`, `index.html`).
    pub fn onglet(self) -> &'static str {
        match self {
            Page::Employeur => "entreprise",
            Page::Salaries => "salarie",
            Page::Spectacles => "spectacle",
            Page::Metiers => "metiers",
            Page::Organismes => "organismes",
            Page::ModelesContrat => "contrats",
            Page::Rubriques => "rubriques",
            Page::PlanComptable => "plan-comptable",
            Page::Import => "importer",
            Page::Identite => "identite",
            Page::MotsDePasse => "coffre",
            Page::Drive => "drive",
        }
    }

    /// La page que la cle d'onglet `cle` ouvre.
    pub fn de_l_onglet(cle: &str) -> R<Page> {
        Page::TOUTES.iter().copied().find(|p| p.onglet() == cle).ok_or_else(|| socle::echec::refus(format!("« {} » n'est pas une page de la Configuration.", cle)))
    }
}

impl std::fmt::Display for Page {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.nom())
    }
}
