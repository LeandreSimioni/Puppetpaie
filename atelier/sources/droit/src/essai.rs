//! LA DUREE MAXIMALE DE LA PERIODE D'ESSAI d'un contrat, et le refus de ce qui la depasse. La periode d'essai se dit en
//! jours (`periode_essai_jours`, S21.G00.40.082 « Nombre de jours de période d'essai »), des jours calendaires
//! (convention 3090, art. 7.4 et 7.5 : « Toute période d'essai exprimée en jours se décompte en jours calendaires »).
//!
//! - Un contrat a duree determinee, contrat d'usage compris (L. 1242-2, 3°) : « un jour par semaine, dans la limite de
//!   deux semaines lorsque la durée initialement prévue au contrat est au plus égale à six mois et d'un mois dans les
//!   autres cas » (C. trav., art. L. 1242-10, `atelier/reference/sources/code-du-travail/xml/L1242-10.xml`). Sans terme
//!   precis, elle se compte sur la duree minimale du contrat, que la saisie ne dit pas : rien ne se juge alors.
//! - Un contrat a duree indeterminee : deux mois pour les ouvriers et les employes, trois pour les agents de maitrise et
//!   les techniciens, quatre pour les cadres (L. 1221-19, `xml/L1221-19.xml`) ; durees imperatives, sauf plus courtes
//!   par un accord collectif posterieur au 25/06/2008 ou par le contrat (L. 1221-22, `xml/L1221-22.xml`). La categorie
//!   se lit dans le classement conventionnel du salarie (S21.G00.40.002 : 03 cadre dirigeant et 04 cadre, 05 profession
//!   intermediaire, 06 employe, 07 ouvrier ; `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`) ; 01 et 02
//!   (l'exploitant ou l'artisan salarie de son entreprise) ne sont dans aucune des trois : rien ne se juge.
//!   La convention 3090 (art. 7.4, du 2020-03-01 : `atelier/reference/sources/kali-3090-titres-vii-x-xi-annexes-20260924.md`)
//!   fixe pour les artistes interpretes « 2 mois de travail effectif », et pour les autres categories les durees de la
//!   loi.
//!
//! INFERENCES, ecrites comme telles : une semaine commencee compte pour un jour (le plafond le plus large que la phrase
//! permet ; un controle faux refuserait du licite) ; « six mois », « un mois », « n mois » se comptent du premier jour du
//! contrat au meme quantieme (le dernier jour du mois s'il ne l'a pas), ce jour exclu.

use socle::date::{Duree, EnJours, EnMois, PeriodeOuverte};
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

/// « dans la limite de deux semaines » (L. 1242-10).
const DEUX_SEMAINES: Duree<EnJours> = Duree::jours(14);
/// « au plus égale à six mois », « d'un mois dans les autres cas » (L. 1242-10).
const SIX_MOIS: Duree<EnMois> = Duree::mois(6);
const UN_MOIS: Duree<EnMois> = Duree::mois(1);
/// « 2 mois de travail effectif » (3090, art. 7.4).
const ESSAI_D_UN_ARTISTE_3090: Duree<EnMois> = Duree::mois(2);

/// LE PLAFOND DE L'ESSAI d'un contrat de nature `nat`, de periode `contrat` (sans fin pour un CDI) : `classement` est le
/// classement conventionnel du salarie (S21.G00.40.002), `artiste` dit s'il est artiste du spectacle, `idcc` la
/// convention de la compagnie. `None` quand le texte ne permet pas de le dire (un CDD sans terme, un CDI d'une
/// categorie que la loi ne nomme pas, ou sans classement).
pub fn plafond(nat: &Nature, contrat: &PeriodeOuverte, classement: Option<crate::fiche::StatutConventionnel>, artiste: bool, idcc: Option<&crate::fiche::Idcc>) -> R<Option<Plafond>> {
    let debut = &contrat.debut();
    let textes = crate::avis::textes()?;
    if !nat.duree_indeterminee {
        let Some(ferme) = contrat.fermee() else { return Ok(None) };
        let fin = &ferme.fin();
        let par_semaine = ferme.duree().un_jour_par_semaine_commencee();
        let six_mois = *fin < debut.apres(SIX_MOIS)?;
        let (limite, borne) = if six_mois { (DEUX_SEMAINES, "deux semaines au plus, le contrat durant six mois au plus".to_string()) } else {
            (UN_MOIS.en_jours_depuis(debut)?, "un mois au plus, le contrat durant plus de six mois".to_string())
        };
        let jours = par_semaine.min(limite);
        return Ok(Some(Plafond {
            jours,
            pourquoi: crate::detail!(
                "Un jour par semaine de contrat commencée du {} au {} ({}), {} : {}.",
                debut.jj_mm_aaaa(),
                fin.jj_mm_aaaa(),
                par_semaine,
                borne,
                jours
            ),
            selon: (&textes.essai_d_un_cdd).into(),
        }));
    }
    if artiste && idcc == Some(&crate::fiche::IDCC_3090) {
        let jours = ESSAI_D_UN_ARTISTE_3090.en_jours_depuis(debut)?;
        return Ok(Some(Plafond {
            jours,
            pourquoi: crate::detail!(
                "Deux mois pour un artiste interprète, soit {} à partir du {}.",
                jours,
                debut.jj_mm_aaaa()
            ),
            selon: (&textes.essai_d_un_artiste_3090).into(),
        }));
    }
    use crate::fiche::StatutConventionnel::{AgentDeMaitrise, Cadre03, Cadre04, Employe06, Employe07};
    let (mois, qui) = match classement {
        Some(Cadre03 | Cadre04) => (Duree::mois(4), "un cadre"),
        Some(AgentDeMaitrise) => (Duree::mois(3), "un agent de maîtrise ou un technicien"),
        Some(Employe06 | Employe07) => (Duree::mois(2), "un ouvrier ou un employé"),
        None => return Ok(None),
    };
    let jours = mois.en_jours_depuis(debut)?;
    Ok(Some(Plafond {
        jours,
        pourquoi: crate::detail!(
            "{} pour {}, soit {} à partir du {}.",
            mois,
            qui,
            jours,
            debut.jj_mm_aaaa()
        ),
        selon: (&textes.essai_d_un_cdi).into(),
    }))
}

/// UN ESSAI PLUS LONG QUE CE QUE LE TEXTE PERMET : `jours` stipules au-dela du `plafond` du contrat, dit avec son texte ; la
/// personne decide.
pub fn au_dela(jours: Duree<EnJours>, plafond: Option<&Plafond>) -> Option<Avis> {
    plafond.filter(|p| jours > p.jours).map(|p| Avis::avertir(dit!("La période d'essai est de {}, et ce contrat en permet {} au plus.", jours, p.jours), p.selon.clone()).en_detail(p.pourquoi.clone()))
}
