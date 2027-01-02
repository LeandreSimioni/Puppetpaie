//! LES FRAIS D'UN DEPLACEMENT HORS DE LA METROPOLE : les limites d'un repas et d'une nuit, par territoire.

use super::loi::LORSQUE;
use super::{notion, FaconDeFaire, Fautes, Rapport};
use crate::grammaire::frais::{Depense, Fait, MotDesFrais};
use crate::grammaire::{Lecteur, LimiteDUnFrais, Lu, Regle};
use crate::mots::TextesDesFraisHorsMetropole;
use crate::source::Fondement;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Jours, Montant, Par, Repas};

/// CE QU'UN TERRITOIRE HORS DE LA METROPOLE LAISSE HORS DES COTISATIONS, par repas et par jour.
#[derive(Debug, Clone)]
pub struct LimitesDUnTerritoire {
    pub repas: LimiteDUnFrais<Repas>,
    pub logement: LimiteDUnFrais<Jours>,
}

/// LES FRAIS HORS DE LA METROPOLE ; dans les terres australes, ce que le salarie a paye, justifie.
#[derive(Debug, Clone)]
pub struct FraisHorsMetropole {
    pub dom: LimitesDUnTerritoire,
    pub pacifique: LimitesDUnTerritoire,
    pub monaco: LimitesDUnTerritoire,
    pub terres_australes: FaconDeFaire,
}

const REPAS: Lu = Lu::DesFrais(MotDesFrais::Depense(Depense::Repas));
const LOGEMENT: Lu = Lu::DesFrais(MotDesFrais::Depense(Depense::Logement));
const EXONERE: Lu = Lu::DesFrais(MotDesFrais::Exoneration);

impl Lecteur<'_> {
    pub(super) fn frais_hors_metropole(&self, t: &TextesDesFraisHorsMetropole, formules: &mut Vec<String>) -> R<FraisHorsMetropole> {
        let n = notion;
        let mut f = Fautes::default();
        let par_jour = [n("deplacements"), n("outre_mer"), REPAS, n("hebergement"), n("petit_dejeuner"), Lu::Regle(Regle::ParJour)];
        let par_jour = f.note(self.facon(&t.par_jour, &par_jour, formules));
        let en_deplacement = [LORSQUE, Lu::DesFrais(MotDesFrais::Fait(Fait::EnDeplacement)), EXONERE];
        let indemnites = [&en_deplacement[..], &[Lu::DesFrais(MotDesFrais::Indemnite), REPAS, LOGEMENT, Lu::Regle(Regle::AHauteurDe)]].concat();
        let dom = f.note(self.selon(&t.dom, &[&indemnites[..], &[n("departement_d_outre_mer"), n("mayotte")]].concat(), formules, |x| {
            Ok::<(Montant, Montant), _>((x.posee(Rapport::Vaut)?, x.posee(Rapport::AuPlus)?))
        }));
        let pacifique = f.note(self.selon(&t.pacifique, &[&indemnites[..], &[n("iles_du_pacifique"), n("frais")]].concat(), formules, |x| {
            Ok::<(Montant, Montant), _>((x.posee(Rapport::AuPlus)?, x.posee(Rapport::Vaut)?))
        }));
        let sujets = [n("remboursement"), n("forfaitaire"), n("frais"), Lu::Regle(Regle::ParRepas), n("hebergement")];
        let monaco = f.note(self.selon(&t.monaco, &sujets, formules, |x| {
            let _jour_de_l_arrete: Jour = x.posee(Rapport::Vaut)?;
            Ok::<(Montant, Montant), _>((x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?))
        }));
        let exonere = f.note(self.facon(&t.exoneration_a_monaco, &[REPAS, n("hebergement"), n("monaco"), EXONERE], formules));
        let sujets = [&en_deplacement[..], &[n("terres_australes"), n("frais"), n("realite"), n("nourriture"), LOGEMENT, Lu::Regle(Regle::SousReserveQue), n("justifie")]].concat();
        let terres_australes = f.note(self.facon(&t.terres_australes, &sujets, formules));
        let du_territoire = |du_repas: &[&Fondement], du_logement: &[&Fondement], (repas, logement): (Montant, Montant)| {
            Some(LimitesDUnTerritoire {
                repas: LimiteDUnFrais::de(Par::pour_un(repas), Fondement::reunis(du_repas.to_vec())?),
                logement: LimiteDUnFrais::de(Par::pour_un(logement), Fondement::reunis(du_logement.to_vec())?),
            })
        };
        f.sinon((|| {
            par_jour?;
            exonere?;
            Some(FraisHorsMetropole {
                dom: du_territoire(&[&t.dom, &t.monaco], &[&t.dom, &t.par_jour], dom?)?,
                pacifique: du_territoire(&[&t.pacifique, &t.monaco], &[&t.pacifique, &t.par_jour], pacifique?)?,
                monaco: du_territoire(&[&t.monaco, &t.exoneration_a_monaco], &[&t.monaco, &t.exoneration_a_monaco], monaco?)?,
                terres_australes: terres_australes?,
            })
        })())
    }
}
