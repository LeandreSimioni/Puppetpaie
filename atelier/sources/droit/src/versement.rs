use serde::{Deserialize, Deserializer, Serialize};
use socle::date::Jour;
use socle::mois::Mois;
use socle::echec::R;

use crate::avis::Avis;
use crate::dit;
use crate::fiche::{CaseDuVersement, ChoixDuVersement, VersementEcrit};
use crate::natures::Nature;

/// Le jour du versement que la compagnie a choisi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Versement {
    FinDuMois,
    FinDuContrat,
    /// Le quantieme, dans le mois de la paie ou le suivant.
    Fixe { quantieme: Quantieme, mois_suivant: bool },
}

/// LE NUMERO D'UN JOUR DU MOIS, de 1 a 31.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Quantieme(u32);

impl Quantieme {
    fn lire(n: u32) -> Result<Quantieme, String> {
        match n {
            1..=31 => Ok(Quantieme(n)),
            _ => Err(format!("Le {} n'est pas un jour du mois ; dire un numéro de 1 à 31.", n)),
        }
    }
}

impl<'de> Deserialize<'de> for Quantieme {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let n = socle::grandeurs::lu::entier(d, "un jour du mois, de 1 à 31")?;
        Quantieme::lire(u32::try_from(n).map_err(serde::de::Error::custom)?).map_err(serde::de::Error::custom)
    }
}

impl crate::fiche::FormeDeCase for Quantieme {
    const SORTE: crate::fiche::SorteDeCase = crate::fiche::SorteDeCase::Nombre;
}

/// Chaque salaire se verse-t-il le mois qui suit le travail ? Une case vide ne le dit pas.
pub fn toujours_le_mois_suivant(ent: &crate::fiche::ChampsEntreprise) -> R<bool> {
    let natures = crate::natures::natures()?;
    let au_mois = natures.iter().find_map(|n| n.au_mois()).filter(|_| ent.avec_permanents().is_some());
    let piece = au_mois.map(|cle| ent.permanent.ouvrir(&cle));
    let permanents = piece.as_ref().map(|p| p.date_de_versement_permanents.as_ref());
    if permanents == Some(None) {
        return Ok(false);
    }
    let dits: Vec<&ChoixDuVersement> = permanents.flatten().into_iter().chain(ent.date_de_versement_intermittents.as_ref()).collect();
    Ok(!dits.is_empty() && dits.iter().all(|d| matches!(d, ChoixDuVersement::JourDuMoisSuivant { .. })))
}

impl Versement {
    /// La case de la fiche Employeur `ent` qui dit le jour d'un contrat de nature `nat`. Aucun texte ne fixe ce jour :
    /// seule la compagnie le connait, et le calcul refuse en nommant la case quand elle est vide.
    pub fn de_la_fiche(ent: &crate::fiche::ChampsEntreprise, nat: &Nature) -> R<Versement> {
        let (dit, case, qui): (_, crate::fiche::CaseDeFiche, _) = match nat.au_mois() {
            Some(au_mois) => (&ent.permanent.ouvrir(&au_mois).date_de_versement_permanents, crate::fiche::CasePieceEntreprise::DateDeVersementPermanents.into(), "permanents"),
            None => (&ent.date_de_versement_intermittents, crate::fiche::CaseEntreprise::DateDeVersementIntermittents.into(), "intermittents"),
        };
        match dit {
            Some(ChoixDuVersement::FinDuMois {}) => Ok(Versement::FinDuMois),
            Some(ChoixDuVersement::FinDuContrat {}) => Ok(Versement::FinDuContrat),
            Some(ChoixDuVersement::JourDuMois { jour: Some(quantieme) }) => Ok(Versement::Fixe { quantieme: *quantieme, mois_suivant: false }),
            Some(ChoixDuVersement::JourDuMoisSuivant { jour: Some(quantieme) }) => Ok(Versement::Fixe { quantieme: *quantieme, mois_suivant: true }),
            Some(ChoixDuVersement::JourDuMois { jour: None } | ChoixDuVersement::JourDuMoisSuivant { jour: None }) => {
                Err(crate::fiche::CaseARemplir::de_l_entreprise(case).a_la_case(CaseDuVersement::Jour).refus(
                    socle::echec::Classe::Manque,
                    socle::mots!("Il manque le numéro du jour où les salaires des {qui} sont versés."),
                ))
            }
            None => Err(crate::fiche::CaseARemplir::de_l_entreprise(case).refus(
                socle::echec::Classe::Manque,
                socle::mots!("Il manque le jour du versement des salaires des {qui}."),
            )),
        }
    }

    /// Le jour du versement de la paie du mois `mois` dont la periode finit le `fin_periode`.
    pub fn jour(&self, mois: Mois, fin_periode: Jour) -> R<Jour> {
        match *self {
            Versement::FinDuMois => Ok(mois.dernier_jour()),
            Versement::FinDuContrat => Ok(fin_periode),
            Versement::Fixe { quantieme, mois_suivant } => {
                let m = if mois_suivant { mois.suivant() } else { mois };
                let jour = quantieme.0.min(m.jours());
                m.jour(jour).ok_or_else(|| socle::refus!("Le {} du mois n'existe pas.", jour))
            }
        }
    }
}

impl<'de> Deserialize<'de> for ChoixDuVersement {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(Lecteur)
    }
}

/// La case se lit dans sa forme ecrite (`VersementEcrit`). Une installation posee avant la liste a choix l'a ecrite en
/// texte (« fin du contrat », « le 5 du mois suivant ») : ce texte se lit encore DANS SON FICHIER
/// (`socle::forme::en_fichier_pose`), tel qu'il s'ecrivait alors et rien d'autre, pour que la compagnie s'ouvre apres sa
/// mise a jour ; il se recrit dans la forme neuve au premier enregistrement de la fiche. Une charge, elle, ne dit que
/// la forme neuve. Un texte d'avant que ce lecteur ne connait pas est une valeur illisible de la case
/// (`fiche::Datee::illisible`).
struct Lecteur;

impl<'de> serde::de::Visitor<'de> for Lecteur {
    type Value = ChoixDuVersement;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("le jour du versement : un choix (quand) et, pour un jour du mois ou du mois suivant, son numéro (jour)")
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, m: A) -> Result<ChoixDuVersement, A::Error> {
        let ecrit = VersementEcrit::deserialize(serde::de::value::MapAccessDeserializer::new(m))?;
        ChoixDuVersement::de_l_ecrit(ecrit).map_err(serde::de::Error::custom)
    }

    fn visit_str<E: serde::de::Error>(self, texte: &str) -> Result<ChoixDuVersement, E> {
        if !socle::forme::en_fichier_pose() {
            return Err(E::custom(format!("« {} » n'est pas un des choix du jour du versement : en choisir un dans la liste", texte)));
        }
        du_texte_d_avant(texte)
            .ok_or_else(|| E::custom(format!("Le jour du versement « {} » ne se lit pas : le choisir de nouveau.", texte)))
    }
}

/// Le texte qu'une installation ecrivait avant la liste a choix : « fin du mois », « fin du contrat », « le 25 »
/// (« le 1er »), « le 5 du mois suivant ». `None` : ce n'est pas l'un d'eux.
fn du_texte_d_avant(texte: &str) -> Option<ChoixDuVersement> {
    match texte {
        "fin du mois" => return Some(ChoixDuVersement::FinDuMois {}),
        "fin du contrat" => return Some(ChoixDuVersement::FinDuContrat {}),
        _ => {}
    }
    let (n, mois_suivant) = match texte.strip_prefix("le ")?.strip_suffix(" du mois suivant") {
        Some(n) => (n, true),
        None => (texte.strip_prefix("le ")?, false),
    };
    let n: u32 = if n == "1er" { 1 } else { n.parse().ok()? };
    let jour = Some(Quantieme::lire(n).ok()?);
    Some(if mois_suivant { ChoixDuVersement::JourDuMoisSuivant { jour } } else { ChoixDuVersement::JourDuMois { jour } })
}

/// Le dernier jour ou peut etre verse ce que declare la DSN du mois principal `mois` : le dernier jour du
/// mois suivant (CCH-13 de S21.G00.50.001, `atelier/reference/norme-dsn/texte/bloc-S21.G00.50.txt`, l. 61-62).
pub fn au_plus_tard_en_dsn(mois: Mois) -> Jour {
    mois.suivant().dernier_jour()
}

pub fn au_plus_tard_cirque_1285(fin: &Jour) -> R<Jour> {
    let cirque = &crate::grammaire::calculs()?.mesures.salaire_du_cirque;
    fin.mois_civil().suivant().premier_jour().apres(cirque.jusqu_a_la_fin_de.duree())?.veille()
}

/// CE QUE LES TEXTES DISENT D'UN VERSEMENT TROP TARDIF, le `verse` pour `qui`, paye au titre du mois `mois` ; `fin_cirque` :
/// la fin du contrat a duree determinee d'un artiste de cirque en convention 1285, quand elle tombe dans ce mois. `None` :
/// ils l'admettent. La paie se calcule au jour dit, et le dit : la personne decide.
pub fn trop_tard(verse: &Jour, mois: Mois, fin_cirque: Option<&Jour>) -> R<Option<Avis>> {
    let limite = au_plus_tard_en_dsn(mois);
    if *verse > limite {
        return Ok(Some(Avis::avertir(
            dit!("Versé le {} : la DSN de ce mois ne peut plus le déclarer après le {}.", verse.jj_mm_aaaa(), limite.jj_mm_aaaa()),
            &crate::avis::textes()?.versement_trop_tard,
        )));
    }
    if let Some(fin) = fin_cirque {
        if *verse > au_plus_tard_cirque_1285(fin)? {
            return Ok(Some(Avis::avertir(
                dit!("Versé le {} : votre convention veut ce salaire réglé au plus tard la première semaine du mois suivant la fin du contrat.", verse.jj_mm_aaaa()),
                &crate::grammaire::calculs()?.mesures.salaire_du_cirque.source,
            )));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le jour que le test ecrit (`AAAA-MM-JJ`), lu par sa forme.
    fn j(ecrit: &str) -> Jour {
        socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le jour du test").unwrap()
    }

    /// CCH-13 de S21.G00.50.001 : au plus tard le dernier jour du mois qui suit le mois principal declare ; le 5 du mois
    /// suivant (le decalage de paie, BOI-IR-PAS-30-10-30-20, § 50) passe.
    #[test]
    fn un_versement_apres_le_mois_qui_suit_se_dit() {
        let decembre: Mois = socle::forme::lire_texte("\"2026-12\"", "le mois du test").unwrap();
        let cinq = Versement::Fixe { quantieme: Quantieme(5), mois_suivant: true }.jour(decembre, j("2026-12-31")).unwrap();
        assert_eq!(cinq, j("2027-01-05"));
        assert_eq!(trop_tard(&cinq, decembre, None).unwrap(), None);
        assert_eq!(trop_tard(&j("2027-01-31"), decembre, None).unwrap(), None);
        assert!(trop_tard(&j("2027-02-01"), decembre, None).unwrap().is_some_and(|m| m.detail().contains("CCH-13")));
    }

    /// CCNEAC, art. X.3.5.4 : le salaire d'un artiste de cirque en CDD se regle au plus tard la premiere semaine du mois
    /// qui suit la fin du contrat.
    #[test]
    fn un_artiste_de_cirque_de_la_1285_est_paye_la_premiere_semaine_qui_suit_son_contrat() {
        let fin = j("2026-10-28");
        let octobre = fin.mois_civil();
        assert_eq!(trop_tard(&j("2026-11-07"), octobre, Some(&fin)).unwrap(), None);
        assert!(trop_tard(&j("2026-11-10"), octobre, Some(&fin)).unwrap().is_some());
        // Hors du cirque de la 1285, le 10 du mois suivant passe.
        assert_eq!(trop_tard(&j("2026-11-10"), octobre, None).unwrap(), None);
    }
}
