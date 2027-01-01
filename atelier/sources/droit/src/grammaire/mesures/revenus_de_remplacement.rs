//! LA CSG ET LA CRDS D'UN REVENU DE REMPLACEMENT : ceux que la loi preleve a un taux a part, et jusqu'a quand.

use super::notion;
use crate::grammaire::remplacements::{lettre_de_l_alinea, ModificationDUnTexte};
use crate::grammaire::seuils::Effet;
use crate::grammaire::{est_de_l_article, Calculs, Lecteur, Lu, PartDesignee, Regle, Sur, CSG};
use crate::maintien::Origine;
use crate::mots::{NomDeCotisation, NomDeDefinition, TextesDesRevenusDeRemplacement};
use crate::source::{Fondement, Source};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Jours, Montant, Par, Taux};

const CRDS: NomDeCotisation = NomDeCotisation::du_moteur("remboursement_de_la_dette_sociale");
const PLEIN: NomDeDefinition = NomDeDefinition::du_moteur("plein");
const PART_DEDUCTIBLE: NomDeDefinition = NomDeDefinition::du_moteur("part_deductible");

/// CE QUI REMPLACE UN SALAIRE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevenuDeRemplacement {
    Chomage,
    ActivitePartielle,
    Maladie,
    Maternite,
    Accident,
}

impl RevenuDeRemplacement {
    /// Ceux qu'un alinea nomme.
    const NOMMES: [RevenuDeRemplacement; 4] = [RevenuDeRemplacement::Chomage, RevenuDeRemplacement::Maladie, RevenuDeRemplacement::Maternite, RevenuDeRemplacement::Accident];

    pub fn d_un_arret(origine: Origine) -> RevenuDeRemplacement {
        match origine {
            Origine::Maladie => RevenuDeRemplacement::Maladie,
            Origine::Maternite | Origine::Adoption | Origine::DeuilDEnfant => RevenuDeRemplacement::Maternite,
            Origine::AccidentDuTravail | Origine::MaladieProfessionnelle | Origine::Trajet => RevenuDeRemplacement::Accident,
        }
    }

    /// Le mot qui le nomme dans les textes.
    fn mot(self) -> Lu {
        notion(match self {
            RevenuDeRemplacement::Chomage => "chomage",
            RevenuDeRemplacement::ActivitePartielle => "activite_partielle",
            RevenuDeRemplacement::Maladie => "maladie",
            RevenuDeRemplacement::Maternite => "maternite",
            RevenuDeRemplacement::Accident => "accident",
        })
    }
}

/// CEUX QUE LA LOI PRELEVE A UN TAUX A PART, chacun jusqu'au jour ou une autre loi l'en retire.
#[derive(Debug, Clone)]
pub struct RevenusDeRemplacement {
    pub(super) taux: Taux,
    a_part: Vec<(RevenuDeRemplacement, Option<Jour>)>,
    source: Fondement,
    activite_partielle: Fondement,
}

impl RevenusDeRemplacement {
    /// Le taux a part de ce revenu verse ce jour-la ; aucun quand il paie celui des salaires.
    fn a_part(&self, revenu: RevenuDeRemplacement, verse_le: Jour) -> Option<Taux> {
        self.a_part.iter().any(|(r, jusqu_a)| *r == revenu && jusqu_a.is_none_or(|j| verse_le < j)).then_some(self.taux)
    }

    fn formules(&self) -> Vec<String> {
        let une = |(revenu, jusqu_a): &(RevenuDeRemplacement, Option<Jour>)| {
            let avant = jusqu_a.map(|j| format!(", versé avant le {}", j.jj_mm_aaaa())).into_iter().collect::<String>();
            format!("[CSG d'un revenu de remplacement] {:?}{} : {} %", revenu, avant, socle::texte::virgule(self.taux))
        };
        self.a_part.iter().map(une).collect()
    }
}

/// CE QUI SE RETIENT D'UN REVENU DE REMPLACEMENT verse un jour donne.
#[derive(Debug, Clone)]
pub struct RetenuesDUnRevenuDeRemplacement {
    pub csg: Taux,
    pub crds: Taux,
    /// La part de la CSG que l'impot ne compte pas.
    pub csg_deductible: Taux,
    pub source: Fondement,
}

impl RetenuesDUnRevenuDeRemplacement {
    pub fn total(&self) -> Taux {
        self.csg + self.crds
    }

    /// Ce que l'impot compte : la CRDS et le reste de la CSG.
    pub fn non_deductible(&self) -> Taux {
        self.total() - self.csg_deductible
    }

    pub fn nette(&self, brute: Par<Montant, Jours>) -> Par<Montant, Jours> {
        (brute - brute.fois_taux(self.total())).au_centime()
    }
}

impl Calculs {
    pub fn formules_des_revenus_de_remplacement(&self) -> Vec<String> {
        self.revenus_de_remplacement.formules()
    }

    pub fn retenues_d_un_revenu_de_remplacement(&self, revenu: RevenuDeRemplacement, verse_le: Jour) -> R<RetenuesDUnRevenuDeRemplacement> {
        let (tous, la_crds, plein_taux, part_deductible, la_csg) = (&self.revenus_de_remplacement, CRDS, PLEIN, PART_DEDUCTIBLE, CSG);
        let part = |sur, prelevee_au| PartDesignee { pour: None, colonne: None, sur, qui: None, prelevee_au };
        let lu = |cotisation: &NomDeCotisation, definition: &NomDeDefinition, part| self.taux(cotisation, definition, part, verse_le)?.ok_or_else(|| socle::fichiers::absent("ce qui se retient d'un revenu de remplacement"));
        let crds = lu(&la_crds, &plein_taux, part(Some(Sur::TouteLaRemuneration), None))?;
        let plein = lu(&la_csg, &plein_taux, part(None, None))?;
        let a_part = tous.a_part(revenu, verse_le);
        let deductible = lu(&la_csg, &part_deductible, part(None, a_part))?;
        let mut fondent = vec![&tous.source, plein.source(), deductible.source(), crds.source()];
        if revenu == RevenuDeRemplacement::ActivitePartielle {
            fondent.push(&tous.activite_partielle);
        }
        Ok(RetenuesDUnRevenuDeRemplacement {
            csg: match a_part {
                Some(taux) => taux,
                None => plein.taux(),
            },
            crds: crds.taux(),
            csg_deductible: deductible.taux(),
            source: Fondement::reunis(fondent).ok_or_else(|| socle::fichiers::absent("les textes d'un revenu de remplacement"))?,
        })
    }
}

impl Lecteur<'_> {
    pub(in crate::grammaire) fn revenus_de_remplacement(&self, t: &TextesDesRevenusDeRemplacement) -> R<RevenusDeRemplacement> {
        let textes = self.modifies(&t.contribution)?;
        let mut alineas = Vec::new();
        for s in &textes.dits {
            alineas.push((*s, self.revenus_a_part(s)?));
        }
        let taux = match alineas.iter().map(|(_, (_, taux, _))| *taux).collect::<Vec<_>>()[..] {
            [premier, ref autres @ ..] if autres.iter().all(|t| *t == premier) => premier,
            _ => return Err(socle::refus!("Les revenus de remplacement n'ont pas un seul taux à part.")),
        };
        let mut a_part = Vec::new();
        for revenu in RevenuDeRemplacement::NOMMES {
            let Some((s, (alinea, ..))) = alineas.iter().find(|(_, (.., mots))| mots.contains(&revenu.mot())) else {
                return Err(socle::fichiers::absent("la CSG d'un revenu de remplacement"));
            };
            let retire = |m: &ModificationDUnTexte| match m {
                ModificationDUnTexte::Retire(r) => est_de_l_article(s, &r.article) && r.alinea == *alinea && r.mots.as_ref().is_none_or(|m| m.contains(&revenu.mot())),
                ModificationDUnTexte::Remplace(_) => false,
            };
            a_part.push((revenu, textes.modifications.iter().find(|(m, ..)| retire(m)).map(|(_, jour, _)| *jour)));
        }
        // Rien ne se retire qui n'y etait pas.
        for (m, _, [s, _]) in &textes.modifications {
            let ModificationDUnTexte::Retire(r) = m else { return Err(self.faute(s, "elle remplace, et ne retire pas")) };
            let y_est = alineas.iter().any(|(d, (alinea, _, mots))| est_de_l_article(d, &r.article) && *alinea == r.alinea && r.mots.iter().flatten().all(|m| mots.contains(m)));
            if !y_est {
                return Err(self.faute(s, "elle retire ce que l'article ne dit pas"));
            }
        }
        let n = notion;
        let sujets = [n("indemnite"), n("activite_partielle"), n("revenu_de_remplacement"), Lu::Regle(Regle::Effet(Effet::Assujetti)), n("loi"), n("codes")];
        self.selon(&t.activite_partielle, &sujets, &mut Vec::new(), |_| Ok(()))?;
        // L'indemnite d'activite partielle renvoie au taux a part, et a aucun de ses alineas.
        for s in t.activite_partielle.sources() {
            let renvoie = |l: &Lu| matches!(l, Lu::Article(a) if alineas.iter().any(|(d, _)| est_de_l_article(d, a)));
            if !self.lire(s)?.iter().any(renvoie) {
                return Err(self.faute(s, "elle ne renvoie pas au taux des revenus de remplacement"));
            }
        }
        a_part.push((RevenuDeRemplacement::ActivitePartielle, None));
        Ok(RevenusDeRemplacement { taux, a_part, source: t.contribution.clone(), activite_partielle: t.activite_partielle.clone() })
    }

    /// « Sont assujettis a la contribution au taux de tant : a) ... » : la lettre de l'alinea, le taux, ses revenus.
    fn revenus_a_part(&self, s: &Source) -> R<(char, Taux, Vec<Lu>)> {
        let faute = || self.faute(s, "elle ne dit pas quels revenus paient un taux à part");
        let alinea = lettre_de_l_alinea(&s.citation).ok_or_else(faute)?;
        let lus = self.lire(s)?;
        match lus.split_at_checked(3) {
            Some(([Lu::Regle(Regle::Effet(Effet::Assujetti)), contribution, Lu::Taux(taux)], revenus)) if *contribution == notion("contribution_au_taux_de") => Ok((alinea, *taux, revenus.to_vec())),
            _ => Err(faute()),
        }
    }
}

