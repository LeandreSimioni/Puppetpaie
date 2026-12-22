//! LES MOIS OU LA COMPAGNIE NE DOIT PAS LA TAXE D'APPRENTISSAGE PARCE QU'ELLE FORME UN APPRENTI. « Sont exonérés mensuellement
//! de la taxe d'apprentissage les employeurs [...] occupant un ou plusieurs apprentis [...] lorsque les rémunérations
//! mensuellement dues par ces employeurs [...] n'excèdent pas six fois le montant du salaire minimum de croissance mensuel »
//! (C. trav. L. 6241-1, IV), et « pour un mois considéré, l'entreprise doit satisfaire le mois précédent » aux deux conditions
//! (D. 6241-8 ; `atelier/reference/sources/apprentissage-et-stages/legi-apprentissage-et-professionnalisation-20261222.txt` ;
//! l'exemple de l'Urssaf : `atelier/reference/sources/majoration-caisses-conges/
//! urssaf-guide-contributions-formation-apprentissage-20260312.txt`, l. 1361-1403).
//!
//! La decision tient aux paies de toute la compagnie le mois d'avant : aucune paie ne la porte, le bulletin du mois peut
//! etre ecrit avant que ce mois d'avant soit fini. La DSN (`declarations::dsn` : ni cotisation 130, ni CTP 992 ou 993, le code
//! 074 de l'etablissement), l'export comptable et l'etat des organismes (`encaissements`) la lisent ici.

use std::cell::RefCell;
use std::collections::BTreeMap;

use droit::assiette::Assiette;
use droit::contexte::Contexte;
use droit::natures::NatureDeContrat;
use socle::echec::R;
use socle::grandeurs::Montant;
use socle::mois::Mois;

use crate::calcul::Paie;
use crate::etats::RepriseDeLAnnee;
use crate::variables::{variables_de_la_compagnie, VariablesDeLaCompagnie};

/// « six fois le montant du salaire minimum de croissance mensuel » (C. trav. L. 6241-1, IV).
const SMIC_MENSUELS: usize = 6;

/// L'EXONERATION DE LA TAXE D'APPRENTISSAGE, mois par mois, chacun decide une fois par geste (`exoneree`).
pub struct MoisExoneresDeTaxe<'c> {
    ctx: &'c Contexte,
    compagnie: VariablesDeLaCompagnie,
    decides: RefCell<BTreeMap<Mois, bool>>,
}

impl<'c> MoisExoneresDeTaxe<'c> {
    pub fn nouveau(ctx: &'c Contexte) -> MoisExoneresDeTaxe<'c> {
        MoisExoneresDeTaxe { ctx, compagnie: variables_de_la_compagnie(&ctx.lu), decides: RefCell::default() }
    }

    /// La compagnie est-elle exoneree de la taxe d'apprentissage pour `mois` ? Une paie du mois d'avant qui ne se lit pas, ou
    /// dont les pieces reprises taisent le brut, laisse la masse salariale inconnue : l'exoneration n'est pas etablie, la
    /// taxe reste due.
    pub fn exoneree(&self, mois: Mois) -> R<bool> {
        if let Some(d) = self.decides.borrow().get(&mois) {
            return Ok(*d);
        }
        let d = self.decider(mois.precedent())?;
        self.decides.borrow_mut().insert(mois, d);
        Ok(d)
    }

    fn decider(&self, avant: Mois) -> R<bool> {
        let ctx = self.ctx;
        let apprenti = |n: Option<NatureDeContrat>| n == Some(NatureDeContrat::Apprentissage);
        // Un contrat d'apprentissage, ou un CDI que sa carte dit commencer par une periode d'apprentissage.
        let d_ici = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_mois(avant)?.iter().any(|o| apprenti(o.carte().nature) || o.carte().fin_d_apprentissage.is_some());
        if !d_ici && !crate::importe::du_mois(&ctx.lu, avant)?.iter().any(|i| apprenti(i.nature())) {
            return Ok(false);
        }
        // Les departs ne changent ni quels engagements sont valides, ni leur paie ecrite : aucun n'est lu.
        let departs = crate::departs::Departs::default();
        let (mut ici, de_cote) = match crate::etats::validees_du_mois_et_de_cote(ctx, &self.compagnie, avant, &departs, &|_| true)? {
            Some((_, paies, de_cote)) => (paies, de_cote),
            None => (Vec::new(), Vec::new()),
        };
        if !de_cote.is_empty() {
            return Ok(false);
        }
        ici.extend(crate::etats::versements_valides_du_mois(ctx, &self.compagnie, avant)?);
        let (ici, reprises, _) = crate::etats::paies_du_mois_de(ctx, avant, None, (ici, Vec::new()), &|i, p| Ok(Ok(RepriseDeLAnnee::lue(ctx, avant, i, p)?)))?;
        let mut occupe = reprises.iter().any(|r| apprenti(r.nature));
        let mut masse = Montant::ZERO;
        for p in &ici {
            for e in p.elementaires() {
                occupe |= e.engagement.en_apprentissage()?;
                masse += remuneration_cotisee(e)?;
            }
            for r in &p.rappels {
                masse += remuneration_cotisee(&r.en_paie(p))?;
            }
        }
        for r in &reprises {
            let Some(m) = r.chiffres.assiette_securite_sociale() else { return Ok(false) };
            masse += m;
        }
        if !occupe {
            return Ok(false);
        }
        let smic = droit::contrat_d_apprentissage::smic_mensuel(ctx.smic(&avant.dernier_jour())?);
        Ok(masse <= smic.fois(SMIC_MENSUELS))
    }
}

/// La remuneration de la paie `p` « telle qu'elle est prise en compte pour la détermination de l'assiette des cotisations
/// définie à l'article L. 242-1 du code de la sécurité sociale » : sa base des cotisations, deduction forfaitaire specifique
/// faite.
fn remuneration_cotisee(p: &Paie) -> R<Montant> {
    match (&p.deduction_forfaitaire, p.bases.get(&Assiette::BrutDfs)) {
        (Some(_), Some(b)) => b.en_euros(Assiette::BrutDfs),
        _ => p.base_des_cotisations(),
    }
}
