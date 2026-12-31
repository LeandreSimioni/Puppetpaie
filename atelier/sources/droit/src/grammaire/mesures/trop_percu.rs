//! LA RETENUE D'UN TROP-PERCU : ce que ses textes en disent.

use super::fin_de_contrat::{Fautes, ANNUEL, DANS_LA_LIMITE_DE};
use super::paquet::Paquet;
use super::{notion, Dite, Rapport, NIE, REMUNERATION, SI};
use crate::grammaire::arrondis::MotDesArrondis;
use crate::grammaire::seuils::MotDesSeuils;
use crate::grammaire::{Lecteur, Lu, Regle};
use crate::source::Fondement;
use crate::trop_percu::*;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Effectif, Montant, NombreDeMois, NonNul};
use socle::mois::MoisDeLAnnee;
use socle::valeur_de_texte::{Borne, FractionDeTexte, Revision};

const SEUIL: Lu = Lu::DesSeuils(MotDesSeuils::Seuil);

fn part(x: &mut Dite<'_, '_>) -> R<FractionDeTexte> {
    x.posee(Rapport::Vaut)
}

fn au_plus(x: &mut Dite<'_, '_>) -> R<FractionDeTexte> {
    x.posee(Rapport::AuPlus)
}

/// Des tranches qui se suivent : chacune commence ou finit celle d'avant, et la derniere ne finit pas.
fn tranches(x: &mut Dite<'_, '_>) -> R<Vec<TrancheSaisissable>> {
    let mut lues = Vec::new();
    let mut fin = None::<Montant>;
    while x.valeurs.len() > 0 {
        let part = part(x)?;
        if let Some(fin) = fin {
            if x.posee::<Montant>(Rapport::AuDela)? != fin {
                return Err(x.faute("une tranche ne commence pas où finit celle d'avant"));
            }
        }
        let borne = match (fin, x.valeurs.len()) {
            (Some(bas), 0) => Borne::au_dela(bas),
            _ => {
                let haut = x.posee::<Montant>(Rapport::AuPlus)?;
                fin = Some(haut);
                Borne::au_plus(haut)
            }
        };
        lues.push(TrancheSaisissable { part, borne });
    }
    Ok(lues)
}

impl Lecteur<'_> {
    pub(super) fn trop_percu(&self, t: &TextesDuTropPercu, formules: &mut Vec<String>) -> R<LimitesDuTropPercu> {
        let n = notion;
        let mut fautes = Fautes::default();
        macro_rules! paquet {
            ($textes:expr) => {
                Paquet::de(self, $textes, &mut fautes, &mut *formules)
            };
        }

        let mut p = paquet!(&t.la_plus_petite);
        let sujets = [n("erreur"), Lu::DesSeuils(MotDesSeuils::Paie), DANS_LA_LIMITE_DE, n("plus_petit_des_montants"), REMUNERATION, n("saisissable")];
        let de_la_decision = p.dit(&sujets, part);
        let decision = p.source();

        let mut p = paquet!(&t.avance);
        let de_la_loi = p.dit(&[n("hors_des_cas"), NIE, n("pouvoir"), REMUNERATION, n("avance_en_especes"), SI, n("successif"), n("exigible")], au_plus);
        let du_trop_percu = p.dit(&[n("trop_percu"), n("regularisation"), ANNUEL, REMUNERATION, n("avance_en_especes"), n("pouvoir"), n("lieu"), n("exigible")], au_plus);
        let dixieme = (|| {
            let (lu, juge, decide) = (de_la_loi?, du_trop_percu?, de_la_decision?);
            p.accord(lu == juge && lu == decide, "la loi, le juge et la décision ne disent plus la même part")?;
            Some((lu, p.source()?))
        })();

        let mut p = paquet!(&t.indu);
        let sujets = [
            Lu::Regle(Regle::Effectue), n("decision_infirmee"), n("indu"), Lu::Regle(Regle::Consequence), NIE, n("avance_en_especes"), n("successif"), REMUNERATION, n("exigible"),
            Lu::Regle(Regle::EtQue), n("compensation"), n("pouvoir"), DANS_LA_LIMITE_DE, n("saisissable"),
        ];
        let d_une_avance = p.dit(&sujets, au_plus);
        p.accord(d_une_avance.is_none() || d_une_avance == dixieme.as_ref().map(|(d, _)| *d), "le juge ne dit plus la même part d'une avance que la loi");
        let indu = p.source();

        let mut baremes = Vec::new();
        for b in &t.baremes {
            baremes.push(self.saisissable(b, &mut fautes, formules));
        }
        let mut p = paquet!(&t.par_mois);
        let sujets = [n("saisissable"), n("tranche"), n("ressources_mensuelles"), n("augmente"), n("personne_a_charge")];
        let d_un_mois = p.dit(&sujets, |x| x.posee::<Montant>(Rapport::Vaut));
        let d_une_annee = |b: &BaremeSaisissable, m: Montant| b.par_personne_a_charge * NonNul::<Effectif>::une().grandeur() == m.par(NonNul::<NombreDeMois>::une()) * NombreDeMois::D_UNE_ANNEE;
        p.accord(d_un_mois.is_none_or(|m| baremes.iter().flatten().any(|b| d_une_annee(b, m))), "aucun barème n'est celui de douze de ses mois");
        let mois = p.source().map(|source| MoisDUnBareme { mois: NombreDeMois::D_UNE_ANNEE, source });
        let mut toujours_laisse = Vec::new();
        for s in &t.toujours_laisse {
            toujours_laisse.push(self.toujours_laisse(s, &mut fautes, formules));
        }
        fautes.sinon((|| {
            let (dixieme, de_l_avance) = dixieme?;
            Some(LimitesDuTropPercu {
                dixieme,
                la_plus_petite: Fondement::reunis([&decision?, &de_l_avance, &indu?].to_vec())?,
                mois: mois?,
                baremes: baremes.into_iter().collect::<Option<_>>()?,
                toujours_laisse: toujours_laisse.into_iter().collect::<Option<_>>()?,
            })
        })())
    }

    fn saisissable(&self, t: &TextesDUnBareme, fautes: &mut Fautes, formules: &mut Vec<String>) -> Option<BaremeSaisissable> {
        let n = notion;
        let mut p = Paquet::de(self, &t.entree_en_vigueur, fautes, formules);
        let depuis = p.dit(&[n("entree_en_vigueur")], |x| x.posee::<Jour>(Rapport::Vaut));
        p.source();

        let mut p = Paquet::de(self, &t.revision, fautes, formules);
        let revise = p.dit(&[SEUIL, n("correctif"), n("revision_annuelle"), n("indice_des_prix"), n("annee_precedente")], |x| x.posee::<MoisDeLAnnee>(Rapport::Vaut).map(|_| Revision::CHAQUE_ANNEE));
        let revision = p.source();

        let mut p = Paquet::de(self, &t.saisissable, fautes, formules);
        let tranches = p.dit(&[REMUNERATION, n("saisissable"), n("tranche")], tranches);
        let source = p.source();

        let mut p = Paquet::de(self, &t.par_personne_a_charge, fautes, formules);
        let par_personne = p.dit(&[SEUIL, n("augmente"), n("personne_a_charge"), n("saisi"), n("sur_justification")], |x| x.posee::<Montant>(Rapport::Vaut));
        p.source();

        Some(BaremeSaisissable {
            depuis: depuis?,
            revision: RevisionAnnuelle { tous_les: revise?, source: revision? },
            tranches: tranches?,
            par_personne_a_charge: par_personne?.par(NonNul::<Effectif>::une()),
            source: source?,
        })
    }

    fn toujours_laisse(&self, t: &TextesDeLaSommeLaissee, fautes: &mut Fautes, formules: &mut Vec<String>) -> Option<SommeLaissee> {
        let n = notion;
        let d_une_personne_seule = [n("forfaitaire"), n("foyer"), n("personne_seule")];
        let mut p = Paquet::de(self, &t.principe, fautes, formules);
        p.dit(&[&d_une_personne_seule[..], &[Lu::Regle(Regle::DesArrondis(MotDesArrondis::TenuCompte)), n("insaisissable"), Lu::Regle(Regle::Vaut)]].concat(), |_| Ok(()));
        let principe = p.source();

        let mut p = Paquet::de(self, &t.somme, fautes, formules);
        let somme = p.dit(&[&d_une_personne_seule[..], &[n("mensuel"), n("revenu_de_solidarite_active")]].concat(), |x| Ok((x.posee::<Montant>(Rapport::Vaut)?, x.posee::<Jour>(Rapport::Vaut)?)));
        let source = p.source();

        let mut p = Paquet::de(self, &t.revision, fautes, formules);
        let sujets = [&d_une_personne_seule[..], &[n("personne_a_charge"), n("conjoint"), n("ressources_personnelles"), Lu::Regle(Regle::InferieurA), n("revenu_de_solidarite_active"), n("fixe_chaque_annee")]].concat();
        let revise = p.dit(&sujets, |_| Ok(Revision::CHAQUE_ANNEE));
        let revision = p.source();

        let (montant, depuis) = somme?;
        Some(SommeLaissee { depuis, montant, revision: RevisionAnnuelle { tous_les: revise?, source: revision? }, source: Fondement::reunis([&principe?, &source?].to_vec())? })
    }
}
