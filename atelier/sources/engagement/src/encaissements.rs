//! A QUI VA CHAQUE MONTANT DE COTISATION D'UNE PAIE DU MOIS : a l'organisme que la DSN lui donne. Le journal comptable et
//! l'etat des cotisations par organisme le lisent ici, et nulle part ailleurs ; le plan comptable ne dit que le compte de
//! chaque organisme (`droit::organismes::CleDOrganisme`).
//!
//! L'organisme se lit dans la pile du bareme de la paie, celle ou la DSN lit ses cotisations (`cotisations_dsn`), et
//! dans les adhesions de la compagnie, comme la DSN les resout :
//! - une cotisation sous une adhesion va a son delegataire (S21.G00.15.002, le versement d'un organisme complementaire) ;
//! - une cotisation dont la cle de totalisation va a un versement (`Organismes::versement_de_la_cle`, ou la DSN fait le
//!   montant de ce versement) va a cet organisme ;
//! - une autre va a l'organisme qu'elle nomme (S21.G00.81.002 : l'Urssaf, dont le bordereau la porte par ses CTP).
//!
//! Une ligne du bulletin va a l'organisme des cotisations qui la somment (`lignes`), la paient (`paie_la_ligne`) ou des
//! contributions de branche du mois qui la somment ; une ligne du bareme qu'aucune ne nomme est au bordereau de
//! l'Urssaf, qui recouvre tout ce que la DSN ne verse pas a un autre organisme. Une cotisation qui est une part d'une
//! ligne (`part_de_la_ligne`) en donne a son organisme le montant que la DSN declare, et un organisme que la DSN ne paie
//! pas la sienne (`Organismes::hors_dsn`) ; le reste de la ligne va a l'organisme de la ligne.
//!
//! Une paie importee garde les montants de ses pieces : une ligne n'y est jamais coupee a nos taux. Une ligne dont rien
//! ne dit l'organisme (ou que nos taux devraient couper) met la paie de cote, dite en une phrase
//! (`PaieSansOrganismes`), et le reste se compte.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use droit::assiette::Assiette;
use droit::contexte::Contexte;
use droit::fiche::Lue as _;
use droit::forme_bareme::{CotisationDsn, IdDeCotisation, Pile, REDUCTION_GENERALE};
use droit::organismes::{CleDOrganisme, Organismes};
use droit::reduction::ReductionGenerale;
use socle::echec::{erreur, Classe, R};
use socle::grandeurs::{Montant, Taux};
use socle::mois::Mois;

use crate::calcul::Paie;
use crate::ecarts::RegroupementDeComparaison;
use crate::etats::{CotisationDuMois, PaieDuMois};

/// CE QU'UN ORGANISME ENCAISSE D'UNE LIGNE DE COTISATION : la ligne entiere, ce qu'elle garde apres ses parts, ou une de
/// ses parts.
#[derive(Debug, Clone, PartialEq)]
pub struct PartEncaissee {
    pub organisme: CleDOrganisme,
    /// Ce que dit la part (une part de la reduction generale, l'objet d'un organisme) ; `None` : la ligne elle-meme, ou
    /// ce qu'elle garde apres ses parts.
    pub part: Option<String>,
    /// Le taux patronal de ce qu'il encaisse, et sa base ; `None` : ceux de la ligne (la ligne entiere), ou une part que
    /// la DSN declare sans taux (une part de la reduction generale).
    pub taux: Option<Taux>,
    pub base: Option<Montant>,
    /// Ce qu'il encaisse de chaque cote ; `None` : la colonne qu'un bulletin importe laisse vide.
    pub salarie: Option<Montant>,
    pub employeur: Option<Montant>,
}

/// UNE LIGNE DE COTISATION D'UNE PAIE DU MOIS (ou de ses rappels), sa cle, et ce que chaque organisme en encaisse.
#[derive(Debug, Clone)]
pub struct LigneEncaissee<'a> {
    pub cle: RegroupementDeComparaison,
    pub ligne: CotisationDuMois<'a>,
    pub parts: Vec<PartEncaissee>,
}

/// UNE PAIE DU MOIS DONT UNE LIGNE NE DIT PAS SON ORGANISME : ni le journal comptable ni l'etat des cotisations par
/// organisme ne la comptent, et chacun la dit par la meme phrase (`phrase`).
#[derive(Debug, Clone)]
pub struct PaieSansOrganismes {
    contrat: String,
    mois: Mois,
    pourquoi: String,
}

impl PaieSansOrganismes {
    /// Ce que le journal et l'etat en disent.
    pub fn phrase(&self) -> String {
        format!("{}, {} : {} Ses cotisations ne sont comptées chez aucun organisme.", self.contrat, self.mois.libelle(socle::mois::Graphie::Accentuee), self.pourquoi)
    }
}

/// LES ORGANISMES DES PAIES D'UN GESTE : ceux de la compagnie, et les piles du bareme deja empilees, une par contrat
/// semblable (la meme fin de periode, la meme nature, la meme fiche, la meme pile), comme la DSN les garde.
pub struct Encaisseurs<'a> {
    orgs: &'a Organismes,
    piles: RefCell<HashMap<String, Option<Arc<Pile>>>>,
}

impl<'a> Encaisseurs<'a> {
    pub fn de(orgs: &'a Organismes) -> Encaisseurs<'a> {
        Encaisseurs { orgs, piles: RefCell::new(HashMap::new()) }
    }

    /// Les organismes de la compagnie.
    pub fn organismes(&self) -> &Organismes {
        self.orgs
    }

    /// La pile du bareme de la paie `p`, deja empilee pour un contrat semblable ou empilee ici ; `None` : une paie importee
    /// d'une annee dont le logiciel ne livre pas le bareme.
    fn pile(&self, ctx: &Contexte, p: &PaieDuMois) -> R<Option<Arc<Pile>>> {
        let e = p.engagement();
        let nat = e.nat()?;
        let fin = e.periode_payee()?.fin();
        let cle = format!("{}|{}|{:?}|{:?}|{:?}|{:?}|{}", fin.iso(), nat.cle, p.salarie(), e.nature, e.motif_recours, e.contrat(), p.importee().is_some());
        if let Some(pile) = self.piles.borrow().get(&cle) {
            return Ok(pile.clone());
        }
        let pile = match p {
            PaieDuMois::Validee(v) => Some(crate::calcul::pile_de_la_paie(ctx, v)?),
            PaieDuMois::Importee(i) => crate::importe::pile_de_la_paie_importee(&ctx.au(&fin)?, &i.engagement, &i.salarie, &nat)?,
        };
        self.piles.borrow_mut().insert(cle, pile.clone());
        Ok(pile)
    }
}

impl PaieDuMois {
    /// CE QUE CHAQUE ORGANISME ENCAISSE DE CHACUNE DE SES LIGNES DE COTISATION, puis de celles de ses rappels de salaire ;
    /// `Err` : une ligne ne dit pas son organisme, et la paie se met de cote.
    pub fn encaissements(&self, ctx: &Contexte, enc: &Encaisseurs) -> R<Result<Vec<LigneEncaissee<'_>>, PaieSansOrganismes>> {
        let e = self.engagement();
        let de_cote = |pourquoi: String| PaieSansOrganismes { contrat: crate::numeros::le_contrat(e.numero.as_ref(), &e.salarie), mois: e.mois, pourquoi };
        let Some(pile) = enc.pile(ctx, self)? else {
            return Ok(Err(de_cote("le logiciel n'a pas le barème de sa période, qui dit à quel organisme va chacune de ses lignes.".to_string())));
        };
        let lecture = Lecture { ctx, orgs: enc.orgs, pile: &pile, paie: self, mois: e.mois, periode: e.periode_payee()?, population: e.nat()?.section_des_organismes() };
        let rg = self.validee().and_then(|v| v.reduction_generale.as_ref());
        let mut out = Vec::new();
        for (l, rg) in self.cotisations().into_iter().map(|l| (l, rg)).chain(self.cotisations_des_rappels().into_iter().map(|l| (l, None))) {
            let Some(cle) = l.cotisation() else {
                return Ok(Err(de_cote(format!("la ligne « {} » des pièces importées ne dit pas sa cotisation.", l.libelle()))));
            };
            match lecture.de_la_ligne(&cle, &l, rg)? {
                Ok(parts) => out.push(LigneEncaissee { cle, ligne: l, parts }),
                Err(pourquoi) => return Ok(Err(de_cote(pourquoi))),
            }
        }
        Ok(Ok(out))
    }
}

/// CE QUE LIT LA VENTILATION D'UNE PAIE : sa pile, les organismes de la compagnie, son mois, sa periode et sa population.
struct Lecture<'a> {
    ctx: &'a Contexte,
    orgs: &'a Organismes,
    pile: &'a Pile,
    paie: &'a PaieDuMois,
    mois: Mois,
    periode: socle::date::Periode,
    population: droit::natures::Paie,
}

impl Lecture<'_> {
    /// L'ORGANISME QUI ENCAISSE LA COTISATION `c` DE LA DSN (le module, en tete) ; `Err` : ce qui manque pour le dire.
    fn de_la_cotisation(&self, c: &CotisationDsn) -> Result<CleDOrganisme, String> {
        if let Some(a) = &c.adhesion {
            return self
                .orgs
                .adhesions_prevoyance
                .iter()
                .find(|x| x.en_vigueur(&self.periode) && self.orgs.est_de(&x.reference, a))
                .map(|x| CleDOrganisme::from(&x.delegataire))
                .ok_or_else(|| "aucune adhésion de la compagnie ne porte sa cotisation (Configuration › Organismes et contrats).".to_string());
        }
        let cle = c.cle_total.or(c.code81.map(Into::into));
        if let Some(v) = cle.and_then(|k| self.orgs.versement_de_la_cle(&k)) {
            return Ok(CleDOrganisme::from(&v.siret));
        }
        c.org.as_ref().map(CleDOrganisme::from).ok_or_else(|| "le barème ne dit pas l'organisme de sa cotisation.".to_string())
    }

    /// L'organisme de la premiere cotisation de code `code` de la pile (ou la DSN declare une ligne qu'elle compose).
    fn du_code(&self, code: droit::code_cotisation::CodeCotisation81) -> R<Result<CleDOrganisme, String>> {
        Ok(match self.pile.cotisations_dsn.iter().find(|c| c.code81 == Some(code)) {
            Some(c) => self.de_la_cotisation(c),
            None => Err(format!("le barème de la paie n'a pas de cotisation {}.", code)),
        })
    }

    /// L'ORGANISME QUI ENCAISSE LA LIGNE `id` (ce que ses parts n'envoient pas ailleurs) : celui des cotisations et des
    /// contributions du mois qui la nomment ; une ligne du bareme qu'aucune ne nomme, l'Urssaf. Deux organismes pour une
    /// ligne : un defaut du bareme.
    fn de_la_ligne_du_bareme(&self, id: &IdDeCotisation) -> R<Result<CleDOrganisme, String>> {
        let mut nommes: Vec<Result<CleDOrganisme, String>> = Vec::new();
        for c in &self.pile.cotisations_dsn {
            if c.lignes.iter().flatten().any(|l| l == id) || c.paie_la_ligne.as_ref() == Some(id) {
                nommes.push(self.de_la_cotisation(c));
            }
        }
        // La CASC-SVP de la 3090 et les contributions de branche que la DSN declare ce mois-la, sous leur adhesion.
        let casc = droit::adhesions::casc_svp_base()?;
        if self.ctx.entreprise.idcc.dite() == Some(&casc.idcc) && self.mois >= casc.depuis && casc.dsn.lignes_bulletin.contains(id) {
            nommes.push(self.orgs.adhesion_du_contrat(&casc.dsn.contrat).map(|a| CleDOrganisme::from(&a.delegataire)).ok_or_else(|| format!("la compagnie n'a pas l'adhésion {} de la CASC-SVP.", casc.dsn.contrat)));
        }
        for spec in self.pile.contributions_dsn.iter().flatten().filter(|s| s.lignes.contains(id)) {
            nommes.push(if self.mois < spec.en_dsn_depuis {
                Err(format!("le {} ne se déclare en DSN que depuis {}.", spec.contribution, spec.en_dsn_depuis))
            } else {
                self.orgs.adhesion_de_la_contribution(&spec.contribution).map(|a| CleDOrganisme::from(&a.delegataire)).ok_or_else(|| format!("la compagnie n'a pas l'adhésion du {}.", spec.contribution))
            });
        }
        let Some(premier) = nommes.first().cloned() else {
            if self.pile.rubrique(id).is_none() {
                return Ok(Err(format!("la ligne « {} » n'est pas au barème de la paie.", id)));
            }
            return Ok(Ok(CleDOrganisme::from(&self.orgs.urssaf()?.siret)));
        };
        let premier = match premier {
            Ok(o) => o,
            Err(pourquoi) => return Ok(Err(format!("rien ne dit à quel organisme va la ligne « {} » : {}", id, pourquoi))),
        };
        for n in &nommes {
            match n {
                Ok(o) if *o == premier => {}
                Ok(o) => {
                    return Err(erreur(
                        Classe::DefautDuLogiciel,
                        format!("Le barème donne la ligne « {} » à deux organismes ({} et {}) : le signaler au développeur.", id, premier, o),
                    ))
                }
                Err(pourquoi) => return Ok(Err(format!("rien ne dit à quel organisme va la ligne « {} » : {}", id, pourquoi))),
            }
        }
        Ok(Ok(premier))
    }

    /// CE QUE CHAQUE ORGANISME ENCAISSE DE LA LIGNE `l`, de cle `cle`. La reduction generale d'une paie validee (`rg`) se
    /// ventile en ses parts, telles que la paie les a calculees, aux organismes des cles que la DSN leur donne. Une ligne
    /// qui a des parts en donne chacune a son organisme et garde le reste de sa part patronale : la somme des parts est la
    /// ligne du bulletin, au centime. `Err` : ce qui ne se dit pas.
    fn de_la_ligne(&self, cle: &RegroupementDeComparaison, l: &CotisationDuMois, rg: Option<&ReductionGenerale>) -> R<Result<Vec<PartEncaissee>, String>> {
        let (sal, pat) = (l.montant_salarie().map(Montant::au_centime), l.montant_employeur().map(Montant::au_centime));
        let entiere = |organisme: CleDOrganisme| vec![PartEncaissee { organisme, part: None, taux: None, base: None, salarie: sal, employeur: pat }];
        let id = match cle {
            RegroupementDeComparaison::Cotisation(id) => id.clone(),
            RegroupementDeComparaison::Total(t) => return Ok(Err(format!("les pièces importées rangent {} parmi ses cotisations.", t.dit()))),
            regroupement => {
                // Un regroupement qu'un bulletin importe imprime sur une ligne : ses cotisations au bareme vont toutes au
                // meme organisme, sans part, ou la ligne ne se dit pas.
                let ids: &[IdDeCotisation] = match regroupement {
                    RegroupementDeComparaison::Autres => &RegroupementDeComparaison::DE_L_EMPLOYEUR_SEUL,
                    RegroupementDeComparaison::Convention => &RegroupementDeComparaison::DE_LA_CONVENTION,
                    _ => &RegroupementDeComparaison::DE_L_APEC,
                };
                let mut seul: Option<CleDOrganisme> = None;
                for id in ids.iter().filter(|id| self.pile.rubrique(id).is_some()) {
                    if self.a_des_parts(id) {
                        return Ok(Err(format!("la ligne « {} » réunit des cotisations dont une part va à un autre organisme.", l.libelle())));
                    }
                    let o = match self.de_la_ligne_du_bareme(id)? {
                        Ok(o) => o,
                        Err(pourquoi) => return Ok(Err(pourquoi)),
                    };
                    if seul.as_ref().is_some_and(|s| *s != o) {
                        return Ok(Err(format!("la ligne « {} » réunit des cotisations dues à plusieurs organismes.", l.libelle())));
                    }
                    seul = Some(o);
                }
                return Ok(match seul {
                    Some(o) => Ok(entiere(o)),
                    None => Err(format!("aucune des cotisations de la ligne « {} » n'est au barème de la paie.", l.libelle())),
                });
            }
        };
        let validee = self.paie.validee();
        if id == REDUCTION_GENERALE {
            let (Some(rg), Some(_)) = (rg, validee) else {
                return Ok(Err(format!("la ligne « {} » des pièces importées ne dit pas ses parts (Urssaf, chômage, retraite).", l.libelle())));
            };
            let d = self.pile.dsn_de_la_reduction()?;
            let mut parts = Vec::new();
            for (montant, cle, quoi) in [(rg.urssaf, d.cle_total_urssaf, "part Urssaf"), (rg.chomage, d.cle_total_chomage, "part chômage"), (rg.agirc_arrco, d.code81_retraite.into(), "part retraite")] {
                if montant.est_nul() {
                    continue;
                }
                let Some(v) = self.orgs.versement_de_la_cle(&cle) else {
                    return Ok(Err(format!("aucun organisme ne reçoit la {} de la réduction générale ({}).", quoi, cle)));
                };
                parts.push(PartEncaissee { organisme: CleDOrganisme::from(&v.siret), part: Some(quoi.to_string()), taux: None, base: None, salarie: None, employeur: Some(-montant.au_centime()) });
            }
            return Ok(Ok(parts));
        }
        // La reduction salariale et la deduction patronale des heures en plus : a l'organisme de l'assurance maladie, ou
        // la DSN les declare (114, 021).
        if [crate::heures_en_plus::REDUCTION, crate::heures_en_plus::DEDUCTION].contains(&id) {
            return Ok(self.du_code(droit::code_cotisation::CodeCotisation81::AssuranceMaladie)?.map(entiere));
        }
        let titulaire = match self.de_la_ligne_du_bareme(&id)? {
            Ok(o) => o,
            Err(pourquoi) => return Ok(Err(pourquoi)),
        };
        let Some(p) = pat.filter(|x| !x.est_nul()).filter(|_| self.a_des_parts(&id)) else {
            return Ok(Ok(entiere(titulaire)));
        };
        let Some(v) = validee else {
            return Ok(Err(format!("une part de la ligne « {} » va à un autre organisme, et les pièces importées ne la disent pas.", l.libelle())));
        };
        let assiette_de_la_ligne = self.pile.rubrique(&id).and_then(|r| r.base).ok_or_else(|| socle::fichiers::absent("rubriques_bulletin.base"))?;
        let base = match l.base() {
            Some(b) => b.en_euros(assiette_de_la_ligne)?,
            None => return Ok(Err(format!("la ligne « {} » ne dit pas sa base.", l.libelle()))),
        };
        let mut parts = Vec::new();
        let mut reste = p;
        for c in self.pile.cotisations_dsn.iter().filter(|c| c.part_de_la_ligne.as_ref() == Some(&id)) {
            let organisme = match self.de_la_cotisation(c) {
                Ok(o) => o,
                Err(pourquoi) => return Ok(Err(format!("rien ne dit à quel organisme va une part de la ligne « {} » : {}", id, pourquoi))),
            };
            let assiette = c.base.ok_or_else(|| socle::fichiers::absent("cotisations_dsn.base"))?;
            if v.deduction_forfaitaire.is_some() && c.bloc78.abattue_par_la_dfs() {
                return Err(erreur(Classe::DefautDuLogiciel, format!("La part de la ligne « {} » se déclare sous une base que la déduction forfaitaire abat : le signaler au développeur.", id)));
            }
            let b = assiette_de(v, assiette)?;
            let montant = c.montant_au_taux(b).ok_or_else(|| socle::fichiers::absent("cotisations_dsn.taux"))?;
            let taux = c.taux.ok_or_else(|| socle::fichiers::absent("cotisations_dsn.taux"))?.0;
            let code = c.code81.ok_or_else(|| socle::fichiers::absent("cotisations_dsn.code81"))?;
            reste -= montant;
            parts.push(PartEncaissee { organisme, part: Some(format!("cotisation {}", code)), taux: Some(taux), base: Some(b), salarie: None, employeur: Some(montant) });
        }
        for h in self.hors_dsn(&id) {
            let montant = base.fois_taux(h.taux).au_centime();
            reste -= montant;
            parts.push(PartEncaissee { organisme: h.cle.clone(), part: Some(h.objet.clone()), taux: Some(h.taux), base: Some(base), salarie: None, employeur: Some(montant) });
        }
        let taux_reste = l.taux_employeur().map(|t| parts.iter().filter_map(|x| x.taux).fold(t, |r, x| r - x));
        parts.insert(0, PartEncaissee { organisme: titulaire, part: None, taux: taux_reste, base: Some(base), salarie: sal, employeur: Some(reste) });
        Ok(Ok(parts))
    }

    /// Les organismes hors DSN qui prennent une part de la ligne `id` pour cette paie (sa population, sa periode).
    fn hors_dsn<'b>(&'b self, id: &'b IdDeCotisation) -> impl Iterator<Item = &'b droit::organismes::OrganismeHorsDsn> {
        let (population, fin) = (self.population, self.periode.fin());
        self.orgs.hors_dsn().iter().filter(move |h| h.part_de_la_ligne == *id && h.population == population && h.depuis <= fin)
    }

    /// La ligne `id` a-t-elle une part qu'un autre organisme encaisse ?
    fn a_des_parts(&self, id: &IdDeCotisation) -> bool {
        self.pile.cotisations_dsn.iter().any(|c| c.part_de_la_ligne.as_ref() == Some(id)) || self.hors_dsn(id).next().is_some()
    }
}

/// L'assiette `a` que la paie `p` porte, en euros, telle que le calcul l'a ecrite (`Paie::bases`) : rien ne se recalcule.
fn assiette_de(p: &Paie, a: Assiette) -> R<Montant> {
    Ok(match a {
        Assiette::Brut => p.brut,
        Assiette::Csg => p.base_csg,
        k => match p.bases.get(&k) {
            Some(b) => b.en_euros(k)?,
            None => return Err(socle::echec::paie_illisible(k.nom())),
        },
    })
}
