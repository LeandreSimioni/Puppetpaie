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
    (Assistant) => { "Configuration › Assistant" };
    (Drive) => { "Configuration › Le Drive" };
    (Taille) => { "Configuration › Taille du texte" };
}

/// UNE PAGE DE LA CONFIGURATION : ou une case se remplit (`fiche::OuRemplir`), ou une route se voit
/// (`routes::catalogue::Place`), ou un message envoie la personne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageDeLaConfiguration {
    Employeur,
    Salaries,
    Spectacles,
    Metiers,
    Organismes,
    ModelesContrat,
    Rubriques,
    PlanComptable,
    Identite,
    MotsDePasse,
    Assistant,
    Drive,
    /// Le confort de la main, que la page garde sur ce poste (`js/montrer.js`) : aucune route.
    Taille,
    Import,
}

/// UN GROUPE DU MENU DE LA CONFIGURATION : son titre, au-dessus de ses pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupeDuMenu {
    VotreCompagnie,
    ReglagesDeLaPaie,
    CePosteEtVosAcces,
}

impl GroupeDuMenu {
    pub const TOUS: &'static [GroupeDuMenu] = &[GroupeDuMenu::VotreCompagnie, GroupeDuMenu::ReglagesDeLaPaie, GroupeDuMenu::CePosteEtVosAcces];

    pub fn titre(self) -> &'static str {
        match self {
            GroupeDuMenu::VotreCompagnie => "Votre compagnie",
            GroupeDuMenu::ReglagesDeLaPaie => "Réglages de la paie",
            GroupeDuMenu::CePosteEtVosAcces => "Ce poste et vos accès",
        }
    }

    /// Ses pages, dans l'ordre du menu.
    pub fn pages(self) -> impl Iterator<Item = PageDeLaConfiguration> {
        PageDeLaConfiguration::TOUTES.iter().copied().filter(move |p| p.groupe() == self)
    }
}

impl PageDeLaConfiguration {
    /// Toutes, dans l'ordre du menu.
    pub const TOUTES: &'static [PageDeLaConfiguration] = &[
        PageDeLaConfiguration::Employeur,
        PageDeLaConfiguration::Salaries,
        PageDeLaConfiguration::Spectacles,
        PageDeLaConfiguration::Metiers,
        PageDeLaConfiguration::Organismes,
        PageDeLaConfiguration::ModelesContrat,
        PageDeLaConfiguration::Rubriques,
        PageDeLaConfiguration::PlanComptable,
        PageDeLaConfiguration::Identite,
        PageDeLaConfiguration::MotsDePasse,
        PageDeLaConfiguration::Assistant,
        PageDeLaConfiguration::Drive,
        PageDeLaConfiguration::Taille,
        PageDeLaConfiguration::Import,
    ];

    /// Le groupe du menu qui la porte.
    pub fn groupe(self) -> GroupeDuMenu {
        match self {
            PageDeLaConfiguration::Employeur | PageDeLaConfiguration::Salaries | PageDeLaConfiguration::Spectacles => GroupeDuMenu::VotreCompagnie,
            PageDeLaConfiguration::Metiers
            | PageDeLaConfiguration::Organismes
            | PageDeLaConfiguration::ModelesContrat
            | PageDeLaConfiguration::Rubriques
            | PageDeLaConfiguration::PlanComptable => GroupeDuMenu::ReglagesDeLaPaie,
            PageDeLaConfiguration::Identite
            | PageDeLaConfiguration::MotsDePasse
            | PageDeLaConfiguration::Assistant
            | PageDeLaConfiguration::Drive
            | PageDeLaConfiguration::Taille
            | PageDeLaConfiguration::Import => GroupeDuMenu::CePosteEtVosAcces,
        }
    }

    /// Son nom, tel que l'ecran le montre (`page!`).
    pub fn nom(self) -> &'static str {
        match self {
            PageDeLaConfiguration::Employeur => page!(Employeur),
            PageDeLaConfiguration::Salaries => page!(Salaries),
            PageDeLaConfiguration::Spectacles => page!(Spectacles),
            PageDeLaConfiguration::Metiers => page!(Metiers),
            PageDeLaConfiguration::Organismes => page!(Organismes),
            PageDeLaConfiguration::ModelesContrat => page!(ModelesContrat),
            PageDeLaConfiguration::Rubriques => page!(Rubriques),
            PageDeLaConfiguration::PlanComptable => page!(PlanComptable),
            PageDeLaConfiguration::Import => page!(Import),
            PageDeLaConfiguration::Identite => page!(Identite),
            PageDeLaConfiguration::MotsDePasse => page!(MotsDePasse),
            PageDeLaConfiguration::Assistant => page!(Assistant),
            PageDeLaConfiguration::Drive => page!(Drive),
            PageDeLaConfiguration::Taille => page!(Taille),
        }
    }

    /// Les noms qu'une phrase lui donne : chacun devient un lien vers elle (`enPhrase`, `js/montrer.js`). La fiche de
    /// l'employeur est une page a elle seule : « la fiche Employeur » la nomme aussi.
    pub fn noms(self) -> Vec<&'static str> {
        match self {
            PageDeLaConfiguration::Employeur => vec![self.nom(), socle::texte::FICHE_EMPLOYEUR],
            _ => vec![self.nom()],
        }
    }

    /// Son titre, dans le menu et en tete de la page : son nom, sans l'onglet qui la porte.
    pub fn titre(self) -> &'static str {
        match self.nom().split_once(" › ") {
            Some((_, titre)) => titre,
            None => self.nom(),
        }
    }

    /// La cle de l'onglet qui l'ouvre (`data-fiche`, que la page pose d'apres le menu de `plan-des-routes`).
    pub fn onglet(self) -> &'static str {
        match self {
            PageDeLaConfiguration::Employeur => "entreprise",
            PageDeLaConfiguration::Salaries => "salarie",
            PageDeLaConfiguration::Spectacles => "spectacle",
            PageDeLaConfiguration::Metiers => "metiers",
            PageDeLaConfiguration::Organismes => "organismes",
            PageDeLaConfiguration::ModelesContrat => "contrats",
            PageDeLaConfiguration::Rubriques => "rubriques",
            PageDeLaConfiguration::PlanComptable => "plan-comptable",
            PageDeLaConfiguration::Import => "importer",
            PageDeLaConfiguration::Identite => "identite",
            PageDeLaConfiguration::MotsDePasse => "coffre",
            PageDeLaConfiguration::Assistant => "assistant",
            PageDeLaConfiguration::Drive => "drive",
            PageDeLaConfiguration::Taille => "taille",
        }
    }

    /// La page que la cle d'onglet `cle` ouvre.
    pub fn de_l_onglet(cle: &str) -> R<PageDeLaConfiguration> {
        PageDeLaConfiguration::TOUTES.iter().copied().find(|p| p.onglet() == cle).ok_or_else(|| socle::refus!("« {} » n'est pas une page de la Configuration.", cle))
    }
}

impl std::fmt::Display for PageDeLaConfiguration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.nom())
    }
}
