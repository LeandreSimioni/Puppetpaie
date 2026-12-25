//! Le type d'un taux de prelevement a la source (S21.G00.50.007) : la liste entiere de la norme.

use crate::natures::codes_fermes;

codes_fermes! {
    /// LE TYPE D'UN TAUX DE PAS (S21.G00.50.007), la liste entiere de la norme (cahier technique DSN 2026.1,
    /// `atelier/reference/norme-dsn/texte/bloc-S21.G00.50.txt` ; relevee dans `formats-dsn-*-base.json`). 01 est le taux
    /// que la DGFiP transmet ; les autres, la grille de l'article 204 H du CGI, ou l'indu d'un exercice anterieur.
    TypeDeTauxPas, "Type de taux de PAS", "S21.G00.50.007" {
        TransmisParLaDgfip = "01",
        BaremeMensuelMetropole = "13",
        BaremeMathematiqueMetropole = "17",
        BaremeMensuelGuadeloupeReunionMartinique = "23",
        BaremeMathematiqueGuadeloupeReunionMartinique = "27",
        BaremeMensuelGuyaneMayotte = "33",
        BaremeMathematiqueGuyaneMayotte = "37",
        InduDUnExerciceAnterieur = "99",
    }
}

impl TypeDeTauxPas {
    /// Le type en clair, tel que l'etat du prelevement l'ecrit.
    pub fn libelle(self) -> &'static str {
        match self {
            TypeDeTauxPas::TransmisParLaDgfip => "Taux transmis par la DGFIP",
            TypeDeTauxPas::BaremeMensuelMetropole => "Barème mensuel métropole",
            TypeDeTauxPas::BaremeMathematiqueMetropole => "Barème mathématique sur base mensuelle métropole",
            TypeDeTauxPas::BaremeMensuelGuadeloupeReunionMartinique => "Barème mensuel Guadeloupe, Réunion et Martinique",
            TypeDeTauxPas::BaremeMathematiqueGuadeloupeReunionMartinique => "Barème mathématique sur base mensuelle Guadeloupe, Réunion, Martinique",
            TypeDeTauxPas::BaremeMensuelGuyaneMayotte => "Barème mensuel Guyane et Mayotte",
            TypeDeTauxPas::BaremeMathematiqueGuyaneMayotte => "Barème mathématique sur base mensuelle Guyane et Mayotte",
            TypeDeTauxPas::InduDUnExerciceAnterieur => "Indu relatif à un exercice antérieur - pas de taux de PAS",
        }
    }

    /// Le taux que la DGFiP a transmis (01) : lui seul a un identifiant et se perime.
    pub fn transmis(self) -> bool {
        self == TypeDeTauxPas::TransmisParLaDgfip
    }
}

impl crate::fiche::FormeDeCase for TypeDeTauxPas {
    const SORTE: crate::fiche::SorteDeCase = crate::fiche::SorteDeCase::Choix;
    const VALEURS: &'static [&'static str] = TypeDeTauxPas::CODES;
}
