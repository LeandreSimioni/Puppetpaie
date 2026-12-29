//! Les jours qui comptent pour les conges payes et les absences d'un permanent : ouvrables (L3141-3, du lundi au
//! samedi), travailles (la fiche du salarie, `JoursTravailles`), et l'indemnite retenue entre le dixieme et le maintien
//! (L3141-24). Le compteur d'un salarie, qui se derive de ses paies, est l'affaire de l'engagement (`engagement::conges`).


use crate::fiche::Lue;
use socle::date::{Jour, JourDeLaSemaine, Periode};
use crate::feries;
use socle::echec::R;
use socle::grandeurs::{Heures, Jours, JoursOuvrables, Montant, NonNul, Par};

/// Le nombre de jours ouvrables entre deux dates, bornes incluses : du lundi
/// au samedi, moins les feries que l'entreprise chome (`chomes` : ce que sa fiche en dit, `ChampsEntreprise::feries_chomes`).
pub fn jours_ouvrables(periode: &Periode, chomes: Option<crate::fiche::JoursFeriesChomes>) -> R<JoursOuvrables> {
    let chomes = feries::chomes_entre(periode, chomes)?;
    Ok(JoursOuvrables::d_une_periode(periode, |jour| chomes.iter().any(|(j, _)| j == jour)))
}

/// LES JOURS TRAVAILLES D'UN PERMANENT : les jours de la semaine que son horaire programme, lus sur sa fiche
/// (`jours_travailles`, datee comme toute la fiche). Aucun texte ne les fixe : seule la compagnie les connait, et une
/// fiche qui ne les dit pas refuse en nommant la case. C'est l'horaire de l'entreprise pour ce salarie : les
/// heures du mois s'y comptent (`jours_entre`, `periodes::part_du_mois`), et les heures d'un jour sont la duree
/// hebdomadaire sur leur nombre (`heures_par_jour`). Fiche DSN 2640 (`atelier/reference/sources/suspension-non-remuneree/
/// net-entreprises-fiche2640-volumes-activite-s21g00-53-20260929.txt`, « Le decompte et calcul des absences au reel ») :
/// « Nombre d'heures d'absence = Nb d'heures travaillees/jours oeuvres x Nb de jours theoriquement oeuvres sur la
/// periode ».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoursTravailles {
    /// Les jours de la semaine travailles, dans l'ordre de la semaine, chacun une fois ; jamais vide.
    jours: Vec<JourDeLaSemaine>,
}

impl JoursTravailles {
    /// Les jours que dit la fiche `fiche` (sa valeur au jour lu), d'un salarie au mois. Aucun : la case manque, et se
    /// remplit la ou le refus se lit.
    pub fn de_la_fiche(fiche: &crate::fiche::FicheSalarie, au_mois: &crate::natures::AuMois) -> R<Self> {
        let qui = match fiche.nomme() {
            Some(nom) => nom,
            None => fiche.id.to_string(),
        };
        Self::de_la_case(&fiche.permanent.ouvrir(au_mois).jours_travailles, &qui)
            .map_err(|e| crate::fiche::CaseARemplir::du_salarie(&fiche.id, &qui, crate::fiche::CasePieceSalarie::JoursTravailles).refus(socle::echec::Classe::Manque, e.phrase))
    }

    /// Ce qu'une fiche qui ne coche aucun jour demande : les heures du mois se comptent sur les jours que l'horaire programme
    /// (Cass. soc., 20/01/1999).
    fn a_cocher(qui: &str) -> String {
        format!("Fiche de {} : cocher les « Jours travaillés » de sa semaine, ceux de son contrat.", qui)
    }

    /// Les jours que dit la case `jours_travailles` d'une fiche (`qui` : le nom du salarie). Refus : une case que la fiche
    /// ne dit pas, une liste vide.
    pub fn de_la_case(case: &Option<Vec<JourDeLaSemaine>>, qui: &str) -> R<Self> {
        let Some(liste) = case.dite() else {
            return Err(socle::refus!("{}", Self::a_cocher(qui)));
        };
        let mut jours = liste.clone();
        jours.sort();
        jours.dedup();
        if jours.is_empty() {
            return Err(socle::refus!("{}", Self::a_cocher(qui)));
        }
        Ok(JoursTravailles { jours })
    }

    /// Le jour `j` est-il travaille ?
    pub fn travaille(&self, j: &Jour) -> bool {
        self.jours.contains(&j.jour_de_la_semaine())
    }

    /// LES JOURS TRAVAILLES entre deux dates, bornes incluses, jours feries compris -- les jours que l'horaire programme
    /// dans le mois, un ferie chome etant paye comme un jour de travail a qui a trois mois d'anciennete (L3133-3 ;
    /// `feries_non_payes` pour les autres). Fiche DSN 2693, exemple 4 (`atelier/reference/sources/suspension-non-remuneree/
    /// net-entreprises-fiche2693-volumes-activite-exemples-20260929.txt`, l. 509) : janvier 2024 entier, « nombre de jours
    /// ouvres du mois [...] 161 heures (23 jours x 7 heures) », le lundi 1er janvier compte parmi les 23.
    pub fn jours_entre(&self, periode: &Periode) -> socle::grandeurs::Jours {
        socle::grandeurs::Jours::du_compte(socle::compte::Compte::de(periode.jours().filter(|j| self.travaille(j))))
    }

    /// Les jours, en mots : « du lundi au vendredi » pour une suite, « le lundi, le mardi et le jeudi » sinon.
    pub fn en_mots(&self) -> String {
        // Une suite : chaque jour de la semaine entre le premier et le dernier est travaille.
        let suite = |premier: &JourDeLaSemaine, dernier: &JourDeLaSemaine| {
            JourDeLaSemaine::TOUS.iter().filter(|j| *j >= premier && *j <= dernier).count() == self.jours.len()
        };
        match self.jours.as_slice() {
            [seul] => format!("le {}", seul.nom()),
            [premier, .., dernier] if suite(premier, dernier) => {
                format!("du {} au {}", premier.nom(), dernier.nom())
            }
            _ => {
                let noms: Vec<String> = self.jours.iter().map(|j| format!("le {}", j.nom())).collect();
                let (dernier, tete) = noms.split_last().expect("au moins un jour");
                format!("{} et {}", tete.join(", "), dernier)
            }
        }
    }
}

/// UN FERIE CHOME QUE LE SALARIE N'A PAS PAYE : « Le chomage des jours feries ne peut entrainer aucune perte de salaire
/// pour les salaries totalisant au moins trois mois d'anciennete dans l'entreprise » (L3133-3,
/// `atelier/reference/sources/code-du-travail/articles-20261029.md`, l. 113) ; a qui ne les totalise pas, le ferie chome
/// n'est pas du. Le 1er mai fait exception : « Le chomage du 1er mai ne peut etre une cause de reduction de salaire »
/// (L3133-5, meme fichier, l. 123), quelle que soit l'anciennete. Seuls comptent les feries que l'entreprise chome
/// (`feries::chomes_entre`) et qui tombent un jour travaille du salarie : un ferie travaille est un jour de travail.
/// L'anciennete se compte depuis `depuis` (la fiche, « Dans la compagnie depuis » : les contrats successifs s'y
/// cumulent, L3133-3, al. 2), au jour du ferie (`Anciennete::entre`).
pub fn feries_non_payes(
    periode: &Periode,
    chomes: Option<crate::fiche::JoursFeriesChomes>,
    jours: &JoursTravailles,
    depuis: &Jour,
) -> R<Vec<(Jour, String)>> {
    let assez = crate::regles::regles()?.ferie_chome.anciennete.reportee(socle::date::Anciennete::from);
    let mut out = Vec::new();
    for (j, nom) in feries::chomes_entre(periode, chomes)? {
        let premier_mai = feries::chomes_de_droit(j.annee())?.iter().any(|(x, _)| *x == j);
        if jours.travaille(&j) && !premier_mai && !assez.retient(socle::date::Anciennete::entre(depuis, &j)) {
            out.push((j, nom));
        }
    }
    Ok(out)
}

/// LES HEURES D'UN JOUR TRAVAILLE d'un contrat paye au mois de quotite `quotite` (heures par mois) : la duree
/// hebdomadaire (`crate::natures::heures_par_semaine` : 151,67 h font 35,00 h) sur les jours travailles de la semaine
/// -- 7 h pour un temps plein sur cinq jours (`regles::HeuresDUnJour`). La fiche du
/// salarie ne dit pas les heures de chaque jour : la duree se repartit egalement, comme la fiche 2640 le fait « dans
/// le cas où cette précision n'est pas connue ».
pub fn heures_par_jour(quotite: socle::grandeurs::Par<Heures, socle::grandeurs::NombreDeMois>, jours: &JoursTravailles) -> R<Par<Heures, Jours>> {
    let d_une_semaine = crate::natures::heures_par_semaine(quotite)? * socle::grandeurs::Semaines::UNE;
    let oeuvres = Jours::du_compte(socle::compte::Compte::de(jours.jours.iter()));
    crate::regles::regles()?.heures_d_un_jour.reparties.fait(|c| match c {
        crate::regles::HeuresReparties::SurLesJoursOeuvres => NonNul::de(oeuvres).map(|n| d_une_semaine.par(n)).ok_or_else(|| socle::fichiers::absent("jours_travailles")),
    })
}

/// L'indemnite de conges : le dixieme, le maintien, et celui qui gagne.
#[derive(Debug, Clone)]
pub struct IndemniteDesJours {
    pub dixieme: Montant,
    pub maintien: Montant,
    pub retenu: Montant,
    pub regle: &'static str,
}

/// L'indemnite retenue (L3141-24) : la plus forte du dixieme et du maintien de salaire ; a egalite, le maintien.
pub fn la_plus_forte(dixieme: Montant, maintien: Montant) -> IndemniteDesJours {
    let maintien = maintien.au_centime();
    IndemniteDesJours {
        dixieme,
        maintien,
        retenu: if maintien > dixieme { maintien } else { dixieme },
        regle: if dixieme > maintien { "dixieme" } else { "maintien" },
    }
}
