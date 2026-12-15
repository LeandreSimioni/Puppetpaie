//! A QUI VA CHAQUE LIGNE DE COTISATION D'UNE PAIE DU MOIS : l'organisme que sa rubrique du bareme nomme
//! (`droit::forme_bareme::Rubrique::organisme`), et les parts qu'un autre organisme encaisse (`Rubrique::parts`), lus
//! dans la pile du bareme de la paie, celle ou la DSN lit les siens. Le journal comptable et l'etat des cotisations par
//! organisme les lisent ici, et nulle part ailleurs : le plan comptable ne dit que le compte de chaque organisme.

use std::collections::BTreeMap;
use std::sync::Arc;

use droit::assiette::Assiette;
use droit::contexte::Contexte;
use droit::forme_bareme::{IdDeCotisation, Pile, Rubrique, AUTRES_1, MALADIE, REDUCTION_GENERALE};
use droit::organismes::OrganismeQuiEncaisse;
use droit::reduction::ReductionGenerale;
use socle::echec::{refus, R};
use socle::grandeurs::{Montant, Taux};

use crate::calcul::BaseDeCotisation;
use crate::ecarts::RegroupementDeComparaison;
use crate::etats::{CotisationDuMois, PaieDuMois};

/// CE QU'UN ORGANISME ENCAISSE D'UNE LIGNE DE COTISATION : la ligne entiere, ce qu'elle garde apres ses parts, ou une de
/// ses parts.
#[derive(Debug, Clone, PartialEq)]
pub struct PartEncaissee {
    pub organisme: OrganismeQuiEncaisse,
    /// Le libelle de la part (`PartDUnOrganisme::libelle`, ou la part de la reduction generale) ; `None` : la ligne
    /// elle-meme, ou ce qu'elle garde apres ses parts.
    pub part: Option<String>,
    /// Le taux patronal de la part, et sa base ; `None` pour la ligne elle-meme (ses taux et sa base sont les siens).
    pub taux: Option<Taux>,
    pub base: Option<Montant>,
    /// Ce que l'organisme encaisse de chaque cote ; `None` : la colonne qu'un bulletin importe laisse vide.
    pub salarie: Option<Montant>,
    pub employeur: Option<Montant>,
}

/// LES ORGANISMES D'UNE PAIE DU MOIS : la pile de son bareme, et les assiettes qu'elle porte (la base d'une part qu'une
/// ligne importee n'imprime pas).
pub struct OrganismesDeLaPaie<'a> {
    pile: Arc<Pile>,
    bases: &'a BTreeMap<Assiette, BaseDeCotisation>,
}

impl PaieDuMois {
    /// Les organismes de ses lignes (`OrganismesDeLaPaie`), lus dans la pile de son bareme. Refus : une paie importee
    /// d'une annee dont le logiciel ne livre pas le bareme (ni l'organisme de ses lignes).
    pub fn organismes(&self, ctx: &Contexte) -> R<OrganismesDeLaPaie<'_>> {
        let pile = match self {
            PaieDuMois::Validee(p) => crate::calcul::pile_de_la_paie(ctx, p)?,
            PaieDuMois::Importee(p) => {
                let fin = p.engagement.periode_payee()?.fin();
                crate::importe::pile_de_la_paie_importee(&ctx.au(&fin)?, &p.engagement, &p.salarie, &*p.engagement.nat()?)?.ok_or_else(|| {
                    refus(format!(
                        "Une paie importée de {} : le logiciel n'a pas le barème de sa période, qui dit à quel organisme va chacune de ses lignes.",
                        p.engagement.mois
                    ))
                })?
            }
        };
        Ok(OrganismesDeLaPaie { pile, bases: self.bases() })
    }
}

impl OrganismesDeLaPaie<'_> {
    /// La rubrique du bareme qui dit l'organisme de la cotisation `id`. La reduction generale, la reduction salariale et
    /// la deduction patronale des heures en plus vont a l'organisme de l'assurance maladie, comme la DSN les y declare
    /// (`declarations::dsn`, `org_de` du code 81 de l'assurance maladie).
    fn rubrique(&self, id: &IdDeCotisation) -> R<&Rubrique> {
        let id = if [REDUCTION_GENERALE, crate::heures_en_plus::REDUCTION, crate::heures_en_plus::DEDUCTION].contains(id) { &MALADIE } else { id };
        self.pile.rubrique(id).ok_or_else(|| refus(format!("La ligne « {} » n'est pas au barème de la paie : rien ne dit à quel organisme elle est due.", id)))
    }

    /// L'organisme qui encaisse la cotisation `id` (ce que ses parts n'envoient pas ailleurs).
    pub fn organisme(&self, id: &IdDeCotisation) -> R<OrganismeQuiEncaisse> {
        let r = self.rubrique(id)?;
        r.organisme.ok_or_else(|| refus(format!("La ligne « {} » du barème ne dit pas à quel organisme elle est due.", r.id)))
    }

    /// La rubrique qui dit l'organisme d'une ligne : celle de sa cotisation ; d'un regroupement qu'un bulletin importe
    /// imprime sur une ligne, celle de sa premiere cotisation au bareme (`autres_1` pour les contributions de l'employeur
    /// seul, la premiere de la convention, la tranche A de l'Apec). Un total du bulletin n'est pas une ligne de cotisation.
    fn rubrique_de(&self, cle: &RegroupementDeComparaison) -> R<&Rubrique> {
        let premiere = |ids: &[IdDeCotisation], quoi: &str| {
            ids.iter().find_map(|id| self.pile.rubrique(id)).ok_or_else(|| refus(format!("La ligne « {} » des bulletins importés : aucune de ses cotisations n'est au barème de la paie, rien ne dit à quel organisme elle est due.", quoi)))
        };
        match cle {
            RegroupementDeComparaison::Cotisation(id) => self.rubrique(id),
            RegroupementDeComparaison::Autres => premiere(&[AUTRES_1], "autres"),
            RegroupementDeComparaison::Convention => premiere(&RegroupementDeComparaison::DE_LA_CONVENTION, "convention"),
            RegroupementDeComparaison::Apec => premiere(&RegroupementDeComparaison::DE_L_APEC, "apec"),
            RegroupementDeComparaison::Total(t) => Err(refus(format!("Les bulletins importés rangent {} parmi les lignes de cotisation : ce n'est pas une cotisation due à un organisme.", t.dit()))),
        }
    }

    /// CE QUE CHAQUE ORGANISME ENCAISSE DE LA LIGNE `l`, de cle `cle` (`CotisationDuMois::cotisation`). La reduction
    /// generale d'une paie validee (`rg`) se ventile en ses parts, telles que la paie les a calculees : a l'organisme de
    /// l'assurance maladie, du chomage et de la retraite complementaire. Une ligne qui a des parts (`Rubrique::parts`)
    /// en donne chacune a son organisme, au centime sur sa base, et garde le reste de sa part patronale : la somme des
    /// parts est la ligne du bulletin, au centime. Refus : une part dont ni la ligne ni la paie ne disent la base.
    pub fn de_la_ligne(&self, cle: &RegroupementDeComparaison, l: &CotisationDuMois, rg: Option<&ReductionGenerale>) -> R<Vec<PartEncaissee>> {
        let (sal, pat) = (l.montant_salarie().map(Montant::au_centime), l.montant_employeur().map(Montant::au_centime));
        if let (RegroupementDeComparaison::Cotisation(id), Some(rg)) = (cle, rg) {
            if *id == REDUCTION_GENERALE {
                let mut parts = Vec::new();
                for (part, de, quoi) in [(rg.urssaf, MALADIE, "part Urssaf"), (rg.chomage, droit::forme_bareme::CHOMAGE, "part chômage"), (rg.agirc_arrco, droit::forme_bareme::RETRAITE_T1, "part retraite")] {
                    if !part.est_nul() {
                        parts.push(PartEncaissee { organisme: self.organisme(&de)?, part: Some(quoi.to_string()), taux: None, base: None, salarie: None, employeur: Some(-part.au_centime()) });
                    }
                }
                return Ok(parts);
            }
        }
        let r = self.rubrique_de(cle)?;
        let organisme = r.organisme.ok_or_else(|| refus(format!("La ligne « {} » du barème ne dit pas à quel organisme elle est due.", r.id)))?;
        let mut out = Vec::new();
        let mut garde = pat;
        if let (Some(parts), Some(p)) = (r.parts.as_ref().filter(|v| !v.is_empty()), pat.filter(|x| !x.est_nul())) {
            let base = self.base_des_parts(r, l)?;
            let mut reste = p;
            for part in parts {
                let montant = base.fois_taux(part.taux).au_centime();
                reste -= montant;
                out.push(PartEncaissee { organisme: part.organisme, part: Some(part.libelle.clone()), taux: Some(part.taux), base: Some(base), salarie: None, employeur: Some(montant) });
            }
            garde = Some(reste);
        }
        out.insert(0, PartEncaissee { organisme, part: None, taux: None, base: None, salarie: sal, employeur: garde });
        Ok(out)
    }

    /// La base des parts de la ligne `l` de la rubrique `r` : celle que la ligne porte, sinon l'assiette de sa rubrique
    /// que la paie porte (une ligne importee qui ne l'imprime pas, un regroupement), en euros.
    fn base_des_parts(&self, r: &Rubrique, l: &CotisationDuMois) -> R<Montant> {
        let assiette = r.base.ok_or_else(|| refus(format!("La ligne « {} » du barème n'a pas d'assiette : ses parts ne se calculent pas.", r.id)))?;
        let base = match l {
            CotisationDuMois::Calculee(c) => Some(c.base),
            CotisationDuMois::Imprimee(i) => i.base.filter(|_| i.cotisation == Some(RegroupementDeComparaison::Cotisation(r.id.clone()))).or_else(|| self.bases.get(&assiette).copied()),
        };
        base.ok_or_else(|| {
            refus(format!(
                "La ligne « {} » : ni elle ni les pièces importées ne disent sa base, et ce qu'elle doit à chaque organisme ne se calcule pas sans elle.",
                l.libelle()
            ))
        })?
        .en_euros(assiette)
    }
}
