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
use droit::avis::Avis;
use droit::contexte::Contexte;
use droit::natures::NatureDeContrat;
use droit::{detail, dit};
use socle::echec::R;
use socle::grandeurs::Montant;
use socle::mois::{Graphie, Mois};

use crate::calcul::Paie;
use crate::etats::RepriseDeLAnnee;
use crate::variables::{variables_de_la_compagnie, VariablesDeLaCompagnie};

/// L'EXONERATION DE LA TAXE D'APPRENTISSAGE, mois par mois, chacun decide une fois par geste (`exoneree`).
pub struct MoisExoneresDeTaxe<'c> {
    ctx: &'c Contexte,
    compagnie: VariablesDeLaCompagnie,
    decides: RefCell<BTreeMap<Mois, TaxeDuMois>>,
}

/// LA TAXE D'APPRENTISSAGE D'UN MOIS, telle que les paies du mois d'avant la decident.
#[derive(Debug, Clone, PartialEq)]
pub enum TaxeDuMois {
    Exoneree,
    Due,
    /// Sa fiche la dit non assujettie (`droit::apprentissage::taxe_apprentissage_non_due_au_mois`).
    NonAssujettie,
    /// La compagnie forme un apprenti, et une paie du mois d'avant ne se lit pas : la taxe est comptee, et cet avis le dit.
    PasEtablie(Avis),
}

impl<'c> MoisExoneresDeTaxe<'c> {
    pub fn nouveau(ctx: &'c Contexte) -> MoisExoneresDeTaxe<'c> {
        MoisExoneresDeTaxe { ctx, compagnie: variables_de_la_compagnie(&ctx.lu), decides: RefCell::default() }
    }

    /// La taxe d'apprentissage de `mois`.
    pub fn taxe(&self, mois: Mois) -> R<TaxeDuMois> {
        if let Some(d) = self.decides.borrow().get(&mois) {
            return Ok(d.clone());
        }
        if droit::apprentissage::taxe_apprentissage_non_due_au_mois(&self.ctx.entreprise_lue(&mois.dernier_jour())?.fiche, mois)? {
            self.decides.borrow_mut().insert(mois, TaxeDuMois::NonAssujettie);
            return Ok(TaxeDuMois::NonAssujettie);
        }
        let avant = mois.precedent();
        let pas_etablie = |pourquoi: &str| -> R<TaxeDuMois> {
            Ok(TaxeDuMois::PasEtablie(
                Avis::avertir(
                    dit!(
                        "La taxe d'apprentissage {} est comptée, peut-être à tort : une paie {} ne se lit pas.",
                        socle::texte::de(&mois.libelle(Graphie::Accentuee)),
                        socle::texte::de(&avant.libelle(Graphie::Accentuee))
                    ),
                    &droit::avis::textes()?.taxe_d_apprentissage_et_apprenti,
                )
                .en_detail(detail!(
                    "Une compagnie qui forme un apprenti n'en doit pas quand ses salaires du mois d'avant ne dépassent pas {} Smic. {}",
                    socle::texte::virgule(droit::regles::regles()?.exoneration_de_la_taxe_d_apprentissage.smic_mensuels.nombre()),
                    socle::texte::avec_son_point(pourquoi)
                )),
            ))
        };
        let d = match self.decider(avant) {
            Ok(Decision::Exoneree) => TaxeDuMois::Exoneree,
            Ok(Decision::Due) => TaxeDuMois::Due,
            Ok(Decision::Inconnue(pourquoi)) => pas_etablie(&pourquoi)?,
            Err(e) if e.dit_un_manque() => pas_etablie(&e.phrase)?,
            Err(e) => return Err(e),
        };
        self.decides.borrow_mut().insert(mois, d.clone());
        Ok(d)
    }

    /// La compagnie est-elle exoneree de la taxe d'apprentissage pour `mois` ?
    pub fn exoneree(&self, mois: Mois) -> R<bool> {
        Ok(self.taxe(mois)? == TaxeDuMois::Exoneree)
    }

    /// Le mois `mois` ne doit-il pas la taxe, exonere ou non assujetti ?
    pub fn non_due(&self, mois: Mois) -> R<bool> {
        Ok(match self.taxe(mois)? {
            TaxeDuMois::Exoneree | TaxeDuMois::NonAssujettie => true,
            TaxeDuMois::Due | TaxeDuMois::PasEtablie(_) => false,
        })
    }

    fn decider(&self, avant: Mois) -> R<Decision> {
        let ctx = self.ctx;
        let apprenti = |n: Option<NatureDeContrat>| n == Some(NatureDeContrat::Apprentissage);
        // Un contrat d'apprentissage, ou un CDI que sa carte dit commencer par une periode d'apprentissage.
        let d_ici = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_mois(avant)?.iter().any(|o| apprenti(o.carte().nature) || o.carte().fin_d_apprentissage.is_some_and(|f| f >= avant.premier_jour()));
        // Un contrat repris qui ne se lit pas le dit la ou il se corrige : il ne fait pas croire a un apprenti.
        if !d_ici && !crate::importe::du_mois_un_a_un(&ctx.lu, avant)?.iter().flatten().any(|i| apprenti(i.nature())) {
            return Ok(Decision::Due);
        }
        // Les departs ne changent ni quels engagements sont valides, ni leur paie ecrite : aucun n'est lu.
        let departs = crate::departs::Departs::default();
        let (mut ici, de_cote) = match crate::etats::validees_du_mois_et_de_cote(ctx, &self.compagnie, avant, &departs, &|_| true)? {
            Some((_, paies, de_cote)) => (paies, de_cote),
            None => (Vec::new(), Vec::new()),
        };
        if let Some(p) = de_cote.first() {
            return Ok(Decision::Inconnue(p.phrase()));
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
            let Some(m) = r.chiffres.assiette_securite_sociale() else {
                return Ok(Decision::Inconnue(format!("Donner le salaire brut de {} : {}", r.qui, crate::importe::OU_DONNER_LE_BRUT)));
            };
            masse += m;
        }
        if !occupe {
            return Ok(Decision::Due);
        }
        let smic = droit::contrat_d_apprentissage::smic_mensuel(ctx.smic(&avant.dernier_jour())?)?;
        Ok(match droit::regles::regles()?.exoneration_de_la_taxe_d_apprentissage.smic_mensuels.reportee(|fois| smic * fois).retient(masse) {
            true => Decision::Exoneree,
            false => Decision::Due,
        })
    }
}

/// Ce que les paies du mois d'avant decident (`MoisExoneresDeTaxe::decider`) ; `Inconnue` dit la paie qui manque.
enum Decision {
    Exoneree,
    Due,
    Inconnue(String),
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
