//! LA DSN ET LE BULLETIN D'UNE MEME PAIE REPRISE COMPTENT AUTREMENT ses heures, ses cachets ou ses jours : la compagnie
//! retient l'un ou l'autre. La DSN l'est tant qu'elle n'a rien choisi : c'est ce qui est declare
//! (`engagement::importe::activite_du_mois`). Rien ne se perd du cote qui n'est pas retenu, et le choix se reprend.
//!
//! - `a_choisir` : une ligne par paie dont les deux different, ce que chacun compte, lequel est retenu, pourquoi, et le
//!   geste qui prend l'autre ; `importation-etat` les rend (Configuration, « Reprendre l'historique ») ;
//! - la route `importation-activite` `{"salarie", "mois", "paie", "bulletin"}` ecrit le choix
//!   (`engagement::importe::retenir_l_activite`).

use droit::contexte::{Contexte, IdSalarie};
use engagement::importe::{ActiviteDuBulletin, CleDePaieVersee, PaieVersee};
use socle::echec::R;
use socle::mois::{Graphie, Mois};

use crate::declaration::{charge, dit, legendes};

charge! {
    /// La charge d'`importation-activite` : la paie reprise (son salarie, son mois, ce qui la reconnait), et qui est retenu.
    #[derive(Debug, serde::Serialize)]
    pub(crate) struct ChargeActivite {
        pub(crate) salarie: IdSalarie = legendes::SALARIE,
        pub(crate) mois: Mois = legendes::MOIS,
        pub(crate) paie: CleDePaieVersee = dit("Paie reprise", "ce qui la reconnaît, tel que le geste de sa ligne le porte"),
        pub(crate) bulletin: bool = dit("Retenir le bulletin", "vrai : les heures, cachets et jours du bulletin ; faux : ceux de la DSN"),
    }
}

/// LE GESTE QUI PREND L'AUTRE PIECE : sa charge dit tout, il n'a pas de case.
pub(crate) type GesteDeLActivite = crate::imprevus::GesteDeRoute<ChargeActivite>;

const PRENDRE_LE_BULLETIN: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Prendre le bulletin");
const PRENDRE_LA_DSN: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Prendre la DSN");

/// Une paie dont la DSN et le bulletin comptent autrement, et ce que la page en dit.
#[derive(Debug, serde::Serialize)]
pub(crate) struct ActiviteAChoisir {
    pub(crate) nom: String,
    /// « Octobre 2026 : 20 heures et 5 jours sur la DSN, 10 heures et 4 jours sur le bulletin. », puis qui est retenu.
    pub(crate) dit: Vec<String>,
    /// « DSN retenue », « bulletin retenu ».
    pub(crate) retenu: &'static str,
    pub(crate) prendre: GesteDeLActivite,
}

/// Les mesures qui different, telles que `du_bulletin` les compte, ou telles que la paie les declare.
fn en_mots(b: &ActiviteDuBulletin, p: &PaieVersee, du_bulletin: bool) -> String {
    fn compte<G: socle::grandeurs::Grandeur>(du_bulletin: Option<G>, declaree: Option<G>, prendre: bool, mot: &str) -> Option<String> {
        let n = du_bulletin.and(if prendre { du_bulletin } else { declaree })?;
        let dit = socle::grandeurs::ecrit::sans_zero::dit(n);
        // Le pluriel commence a deux : « 1,5 heure ».
        let s = if ["0", "1"].contains(&dit.split([',', '.']).next()?) { "" } else { "s" };
        Some(format!("{} {}{}", dit, mot, s))
    }
    let mots: Vec<String> = [compte(b.cachets, p.cachets, du_bulletin, "cachet"), compte(b.heures, p.heures, du_bulletin, "heure"), compte(b.jours, p.jours, du_bulletin, "jour")].into_iter().flatten().collect();
    match mots.split_last() {
        Some((dernier, avant)) if !avant.is_empty() => format!("{} et {}", avant.join(", "), dernier),
        _ => mots.concat(),
    }
}

/// Qui est retenu, et pourquoi.
fn retenue_dite(b: &ActiviteDuBulletin) -> &'static str {
    match b.retenue {
        true => "Le bulletin est retenu : vous l'avez choisi. La DSN déposée, elle, ne change pas.",
        false => "La DSN est retenue : c'est ce que vous avez déclaré.",
    }
}

/// LES PAIES REPRISES DONT LA DSN ET LE BULLETIN COMPTENT AUTREMENT, une ligne chacune, dans l'ordre des engagements
/// importes puis des mois.
pub(crate) fn a_choisir(ctx: &Contexte) -> R<Vec<ActiviteAChoisir>> {
    let mut out = Vec::new();
    for i in engagement::importe::tous(&ctx.lu)? {
        // Un engagement importe porte toujours son salarie.
        let Some(salarie) = i.objet().carte().salarie.clone() else { continue };
        for (mois, p) in i.paies() {
            let Some(b) = p.activite_du_bulletin else { continue };
            let charge = ChargeActivite { salarie: salarie.clone(), mois: *mois, paie: p.contrat.clone(), bulletin: !b.retenue };
            let bouton = if b.retenue { PRENDRE_LA_DSN } else { PRENDRE_LE_BULLETIN };
            out.push(ActiviteAChoisir {
                nom: super::nature::nom_du_salarie(&ctx.racine, &salarie)?,
                dit: vec![
                    format!("Paie {} : {} sur la DSN, {} sur le bulletin.", socle::texte::de(&mois.libelle(Graphie::Accentuee)), en_mots(&b, p, false), en_mots(&b, p, true)),
                    retenue_dite(&b).to_string(),
                ],
                retenu: if b.retenue { "bulletin retenu" } else { "DSN retenue" },
                prendre: GesteDeLActivite::de(crate::catalogue::Route::ImportationActivite, charge, bouton),
            });
        }
    }
    Ok(out)
}

/// Ce qu'`importation-activite` rend.
#[derive(Debug, serde::Serialize)]
pub(crate) struct ActiviteRetenue {
    pub(crate) phrase: socle::texte::Phrase,
    pub(crate) couleur: &'static str,
}

impl crate::enveloppe::Dite for ActiviteRetenue {
    fn phrase(&self) -> Option<&socle::texte::Phrase> {
        Some(&self.phrase)
    }
}

/// `importation-activite` : la compagnie retient le bulletin, ou la DSN, pour la paie que la charge designe.
pub(crate) fn retenir(ctx: &Contexte, charge: &ChargeActivite) -> R<ActiviteRetenue> {
    let p = engagement::importe::retenir_l_activite(&ctx.lu, &charge.salarie, charge.mois, &charge.paie, charge.bulletin)?;
    let nom = super::nature::nom_du_salarie(&ctx.racine, &charge.salarie)?;
    let mois = charge.mois.libelle(Graphie::Accentuee);
    let phrase = match p.activite_du_bulletin {
        None => socle::phrase!("Rien à choisir : la DSN et le bulletin de la paie {} de {} comptent pareil.", socle::texte::de(&mois), nom),
        Some(b) => socle::phrase!("Paie {} de {}, {} : {}", socle::texte::de(&mois), nom, en_mots(&b, &p, b.retenue), retenue_dite(&b)),
    };
    Ok(ActiviteRetenue { phrase, couleur: socle::ecran::couleur_de_l_etat(socle::ecran::EtatDEcran::Fait) })
}
