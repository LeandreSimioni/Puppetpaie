use socle::date::{Duree, EnJours, EnMois, Jour, PeriodeOuverte};
use socle::echec::R;

use crate::avis::{Avis, Detail, Selon};
use crate::dit;
use crate::natures::Nature;

/// La duree maximale de l'essai d'un contrat, en jours, comment elle se compte (`pourquoi`, le « i » de l'avis) et le texte
/// qui la fixe.
#[derive(Debug, Clone, PartialEq)]
pub struct Plafond {
    pub jours: Duree<EnJours>,
    pub pourquoi: Detail,
    pub selon: Selon,
    /// Le texte laisse une convention, une annexe ou un usage dire moins.
    pub peut_etre_moindre: bool,
}

/// LE PLAFOND DE L'ESSAI d'un contrat de nature `nat`, de periode `contrat` (sans fin pour un CDI) : `classement` est le
/// classement conventionnel du salarie (S21.G00.40.002), `artiste` dit s'il est artiste du spectacle, `idcc` la
/// convention de la compagnie. `None` quand le texte ne permet pas de le dire (un CDD sans terme, un CDI d'une
/// categorie que la loi ne nomme pas, ou sans classement).
pub fn plafond(nat: &Nature, contrat: &PeriodeOuverte, classement: Option<crate::fiche::StatutConventionnel>, statut: crate::fiche::Statut, idcc: Option<&crate::fiche::Idcc>) -> R<Option<Plafond>> {
    let debut = &contrat.debut();
    let calculs = crate::grammaire::calculs()?;
    let essai = &calculs.mesures.essai;
    if !nat.duree_indeterminee.vraie() {
        let Some(ferme) = contrat.fermee() else { return Ok(None) };
        let fin = &ferme.fin();
        let r = &essai.cdd;
        let par_semaine = r.par_semaine.fois(ferme.duree().en_semaines());
        let (limite, borne) = if r.contrat.retient_du_au(debut, fin)? {
            (r.limite, format!("{} au plus, le contrat durant {} au plus", r.limite, r.contrat.nombre()))
        } else {
            let jours = r.limite_sinon.en_jours_depuis(debut)?;
            (jours, format!("{} au plus ({}), le contrat durant plus de {}", r.limite_sinon, du_au(debut, r.limite_sinon)?, r.contrat.nombre()))
        };
        let jours = par_semaine.min(limite);
        return Ok(Some(Plafond {
            jours,
            pourquoi: crate::detail!(
                "Un jour par semaine entière de contrat, du {} au {} ({}), {} : {}.",
                debut.jj_mm_aaaa(),
                fin.jj_mm_aaaa(),
                par_semaine,
                borne,
                jours
            ),
            selon: (&r.source).into(),
            peut_etre_moindre: true,
        }));
    }
    if statut == crate::fiche::Statut::Artiste && idcc == Some(&crate::fiche::IDCC_3090) {
        let duree = essai.artistes_3090.duree;
        let jours = duree.en_jours_depuis(debut)?;
        return Ok(Some(Plafond {
            jours,
            pourquoi: crate::detail!(
                "{} pour un artiste interprète, {}, soit {}.",
                duree,
                du_au(debut, duree)?,
                jours
            ),
            selon: (&essai.artistes_3090.source).into(),
            peut_etre_moindre: true,
        }));
    }
    use crate::fiche::StatutConventionnel::{AgentDeMaitrise, Cadre03, Cadre04, Employe06, Employe07};
    let (r, qui) = match classement {
        Some(Cadre03 | Cadre04) => (&essai.cadres, "un cadre"),
        Some(AgentDeMaitrise) => (&essai.maitrise_et_techniciens, "un agent de maîtrise ou un technicien"),
        Some(Employe06 | Employe07) => (&essai.ouvriers_et_employes, "un ouvrier ou un employé"),
        None => return Ok(None),
    };
    let jours = r.duree.en_jours_depuis(debut)?;
    Ok(Some(Plafond {
        jours,
        pourquoi: crate::detail!(
            "{} pour {}, {}, soit {}.",
            r.duree,
            qui,
            du_au(debut, r.duree)?,
            jours
        ),
        selon: (&r.source).into(),
        peut_etre_moindre: false,
    }))
}

fn du_au(debut: &Jour, mois: Duree<EnMois>) -> R<String> {
    Ok(format!("du {} au {}", debut.jj_mm_aaaa(), debut.apres(mois)?.veille()?.jj_mm_aaaa()))
}

pub fn possible(contrat: &PeriodeOuverte) -> bool {
    contrat.fermee().is_none_or(|p| !p.duree().en_semaines().est_nul())
}

/// UN ESSAI PLUS LONG QUE CE QUE LE TEXTE PERMET : `jours` stipules au-dela du `plafond` du contrat, dit avec son texte ; la
/// personne decide.
pub fn au_dela(jours: Duree<EnJours>, plafond: Option<&Plafond>) -> Option<Avis> {
    plafond.filter(|p| jours > p.jours).map(|p| {
        let phrase = match p.jours.nulle() {
            true => dit!("Ce contrat dure moins d'une semaine : il ne peut pas avoir de période d'essai."),
            false => dit!("La période d'essai est de {}, et ce contrat en permet {} au plus.", jours, p.jours),
        };
        Avis::avertir(phrase, p.selon.clone()).en_detail(p.pourquoi.clone())
    })
}

/// UN ESSAI QU'UN AUTRE TEXTE PEUT RACCOURCIR : la personne le verifie.
pub fn a_verifier(plafond: &Plafond) -> Option<Avis> {
    plafond.peut_etre_moindre.then(|| Avis::info(dit!("Vérifiez votre convention et ses annexes : elles peuvent prévoir un essai plus court."), plafond.selon.clone()))
}
