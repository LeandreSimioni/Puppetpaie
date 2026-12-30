//! LA DUREE MAXIMALE DE LA PERIODE D'ESSAI d'un contrat, et l'avis sur ce qui la depasse. La periode d'essai se dit en
//! jours (`periode_essai_jours`, S21.G00.40.082 « Nombre de jours de période d'essai »), des jours calendaires
//! (convention 3090, art. 7.4 et 7.5 : « Toute période d'essai exprimée en jours se décompte en jours calendaires »).
//!
//! Les durees et leurs textes : `regles::PeriodeDEssai`.
//!
//! - Un contrat a duree determinee, contrat d'usage compris (L. 1242-2, 3°). Sans terme precis, l'essai se compte sur la
//!   duree minimale du contrat (L. 1242-10), que la saisie ne dit pas : rien ne se juge alors. Rompu avant son terme, le
//!   contrat ne dit plus « la durée initialement prévue », sur laquelle la loi compte : rien ne se juge non plus
//!   (`Nature::rompu_avant_terme`, l'affaire de l'appelant).
//! - Un contrat a duree indeterminee : durees imperatives, sauf plus courtes par un accord collectif posterieur au
//!   25/06/2008 ou par le contrat (L. 1221-22, `atelier/reference/sources/code-du-travail/xml/L1221-22.xml`). La categorie
//!   se lit dans le classement conventionnel du salarie (S21.G00.40.002 : 03 cadre dirigeant et 04 cadre, 05 profession
//!   intermediaire, 06 employe, 07 ouvrier ; `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`) ; 01 et 02
//!   (l'exploitant ou l'artisan salarie de son entreprise) ne sont dans aucune des trois : rien ne se juge. La convention
//!   3090 (art. 7.4, du 2020-03-01) en fixe une pour les artistes interpretes, et reprend la loi pour les autres.
//!
//! « Un jour par semaine » : une semaine entiere en donne un, un contrat de moins d'une semaine n'en a pas (Léandre,
//! 28/12/2026 : « S'il n'y a pas de semaine, il n'y a pas de jour ») ; la 2642 l'ecrit pour le contrat d'usage (art. V.2.3, KALIARTI000033669824 :
//! « En deçà de 1 semaine travaillée, il est convenu entre les partenaires sociaux de ne pas prévoir de période d'essai »).
//! UNE DUREE EN MOIS se compte du premier jour du contrat a la veille du meme jour (du 15 janvier au 14 fevrier), et
//! l'avis dit ces deux jours ; le meme jour d'un mois qui ne l'a pas est son dernier jour.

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
}

/// LE PLAFOND DE L'ESSAI d'un contrat de nature `nat`, de periode `contrat` (sans fin pour un CDI) : `classement` est le
/// classement conventionnel du salarie (S21.G00.40.002), `artiste` dit s'il est artiste du spectacle, `idcc` la
/// convention de la compagnie. `None` quand le texte ne permet pas de le dire (un CDD sans terme, un CDI d'une
/// categorie que la loi ne nomme pas, ou sans classement).
pub fn plafond(nat: &Nature, contrat: &PeriodeOuverte, classement: Option<crate::fiche::StatutConventionnel>, artiste: bool, idcc: Option<&crate::fiche::Idcc>) -> R<Option<Plafond>> {
    let debut = &contrat.debut();
    let regles = crate::regles::regles()?;
    let essai = &regles.periode_d_essai;
    if !nat.duree_indeterminee {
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
        }));
    }
    if artiste && idcc == Some(&crate::fiche::IDCC_3090) {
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
    }))
}

/// « du 15/01/2027 au 14/02/2027 » : le premier et le dernier jour d'un essai de `mois` mois.
fn du_au(debut: &Jour, mois: Duree<EnMois>) -> R<String> {
    Ok(format!("du {} au {}", debut.jj_mm_aaaa(), debut.apres(mois)?.veille()?.jj_mm_aaaa()))
}

/// LE CONTRAT `contrat`, a duree determinee, PEUT-IL AVOIR UN ESSAI : il dure au moins une semaine, ou n'a pas de terme.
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
