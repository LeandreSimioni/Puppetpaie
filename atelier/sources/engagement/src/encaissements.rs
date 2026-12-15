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
//! contributions de branche du mois qui la somment ; une ligne du bordereau de l'Urssaf
//! (`Organismes::lignes_au_bordereau_urssaf`), a l'Urssaf. Une ligne que plusieurs organismes encaissent
//! (`Rubrique::composants_encaisses`) donne a chacun la part de ses composants.
//!
//! Ce que rien ne dit va a repartir (`Encaisseur::ARepartir`), dit en une phrase, et la paie reste comptee : une ligne
//! d'un bulletin importe dont le bulletin ne dit pas la part de chaque organisme (une ligne que plusieurs encaissent, la
//! reduction generale), une paie importee d'une annee dont le logiciel n'a pas le bareme, une contribution que la
//! compagnie n'a pas d'adhesion pour verser. Rien ne s'y reconstruit avec nos taux.

use droit::assiette::Assiette;
use droit::contexte::Contexte;
use droit::fiche::Lue as _;
use droit::forme_bareme::{ComposantEncaisse, CotisationDsn, IdDeCotisation, Pile, REDUCTION_GENERALE};
use droit::organismes::{CleDOrganisme, Organismes};
use droit::reduction::ReductionGenerale;
use socle::echec::{erreur, Classe, R};
use socle::grandeurs::{Montant, Taux};
use socle::mois::Mois;

use crate::calcul::Paie;
use crate::ecarts::RegroupementDeComparaison;
use crate::etats::{CotisationDuMois, PaieDuMois};

/// QUI ENCAISSE UNE PART D'UNE LIGNE DE COTISATION : un organisme, ou personne de dit (a repartir, au compte d'attente
/// du plan), avec la phrase qui dit la paie, la ligne et pourquoi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Encaisseur {
    Organisme(CleDOrganisme),
    ARepartir(String),
}

/// CE QU'UN ORGANISME ENCAISSE D'UNE LIGNE DE COTISATION : la ligne entiere, ou une de ses parts.
#[derive(Debug, Clone, PartialEq)]
pub struct PartEncaissee {
    pub organisme: Encaisseur,
    /// Ce que dit la part (une part de la reduction generale, une cotisation de la DSN) ; `None` : la ligne elle-meme,
    /// ou la part de ses composants que l'organisme encaisse.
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
/// `cle` : `None`, une ligne d'un bulletin importe que l'import n'a pas qualifiee.
#[derive(Debug, Clone)]
pub struct LigneEncaissee<'a> {
    pub cle: Option<RegroupementDeComparaison>,
    pub ligne: CotisationDuMois<'a>,
    pub parts: Vec<PartEncaissee>,
}

impl PaieDuMois {
    /// CE QUE CHAQUE ORGANISME ENCAISSE DE CHACUNE DE SES LIGNES DE COTISATION, puis de celles de ses rappels de salaire.
    /// La pile d'une paie validee est celle de son calcul (`calcul::pile_de_la_paie`) ; celle d'une paie importee, celle
    /// qui a range ses bases (`PaieImportee::pile`). Un ecart encaisse ce que la paie que sa DSN declare encaisse, moins ce
    /// que la precedente declaree encaissait (`de_l_ecart`).
    pub fn encaissements(&self, ctx: &Contexte, orgs: &Organismes) -> R<Vec<LigneEncaissee<'_>>> {
        let e = self.engagement();
        let pile = match self {
            PaieDuMois::Validee(v) => Some(crate::calcul::pile_de_la_paie(ctx, v)?),
            PaieDuMois::Importee(i) => i.pile.clone(),
            PaieDuMois::Ecart(x) => return de_l_ecart(ctx, orgs, self, x),
        };
        let lecture = Lecture {
            ctx,
            orgs,
            paie: self,
            contrat: crate::numeros::le_contrat(e.numero.as_ref(), &e.salarie),
            mois: e.mois,
            periode: e.periode_payee()?,
        };
        let rg = self.validee().and_then(|v| v.reduction_generale.as_ref());
        let mut out = Vec::new();
        for (l, rg) in self.cotisations().into_iter().map(|l| (l, rg)).chain(self.cotisations_des_rappels().into_iter().map(|l| (l, None))) {
            let cle = l.cotisation();
            let parts = match (&pile, &cle) {
                (Some(pile), Some(cle)) => lecture.de_la_ligne(pile, cle, &l, rg)?,
                (None, _) => lecture.entiere(&l, lecture.a_repartir(&l, "le logiciel n'a pas le barème de sa période, qui dit à quel organisme va chacune de ses lignes.")),
                (_, None) => lecture.entiere(&l, lecture.a_repartir(&l, "les pièces importées ne disent pas sa cotisation.")),
            };
            out.push(LigneEncaissee { cle, ligne: l, parts });
        }
        Ok(out)
    }
}

/// CE QU'UN ECART ENCAISSE (`PaieDuMois::Ecart`, lu par `paie`) : ce que chaque organisme encaisse de la paie que sa DSN
/// declare (`apres`), moins ce qu'il encaissait de la precedente declaree (`avant`), chaque paie ventilee comme une paie
/// validee de son mois (sa pile, ses adhesions, sa reduction generale en ses parts), reuni par cotisation, puis par
/// organisme et par part. La DSN qui porte l'ecart declare de meme les deux paies (cahier technique DSN 2027.1, §2.1.2.1,
/// `atelier/reference/norme-dsn/texte-2027/chapitre-2-principes-de-constitution.txt` p. 19 : la correction annule ce qui a
/// ete declare et le remplace). La difference d'une cotisation se pose sur la premiere ligne de l'ecart qui la porte ; une
/// part dont la difference est nulle ne se dit pas.
fn de_l_ecart<'a>(ctx: &Contexte, orgs: &Organismes, paie: &'a PaieDuMois, x: &crate::etats::EcartDeclare) -> R<Vec<LigneEncaissee<'a>>> {
    let mut par_cle: Vec<(Option<RegroupementDeComparaison>, Vec<PartEncaissee>)> = Vec::new();
    for (p, moins) in [(&x.apres, false), (&x.avant, true)] {
        let validee = PaieDuMois::Validee(p.clone());
        for l in validee.encaissements(ctx, orgs)? {
            let i = match par_cle.iter().position(|(c, _)| *c == l.cle) {
                Some(i) => i,
                None => {
                    par_cle.push((l.cle.clone(), Vec::new()));
                    par_cle.len() - 1
                }
            };
            for part in l.parts {
                reunir(&mut par_cle[i].1, part, moins);
            }
        }
    }
    let mut out = Vec::new();
    for l in paie.cotisations() {
        let cle = l.cotisation();
        let parts = match par_cle.iter_mut().find(|(c, _)| *c == cle) {
            Some((_, parts)) => std::mem::take(parts),
            None => Vec::new(),
        };
        let parts = parts.into_iter().filter(non_nulle).collect();
        out.push(LigneEncaissee { cle, ligne: l, parts });
    }
    // Une part dont la difference n'est pas nulle et que l'ecart n'a pas de ligne pour porter (`rappel::lignes_en_difference`
    // retire une ligne sans base ni montant, quand ses parts par organisme different pourtant) serait perdue : un defaut,
    // qui dit a la personne de le signaler ; la cotisation (ou la ligne importee sans cotisation) va a part.
    if let Some((cle, _)) = par_cle.iter().find(|(_, parts)| parts.iter().any(non_nulle)) {
        let detail = match cle {
            Some(c) => format!("parts de la cotisation {} sans ligne de l'écart pour les porter", c),
            None => "parts d'une ligne importée sans cotisation, sans ligne de l'écart pour les porter".to_string(),
        };
        return Err(socle::echec::refus_avec(
            format!("{} : l'écart de {} ne se compte pas. Le signaler au développeur.", ctx.nomme(&paie.engagement().salarie), x.mois_origine),
            socle::echec::Lieu { detail: Some(detail), ..socle::echec::Lieu::default() },
        )
        .reclasser(Classe::DefautDuLogiciel));
    }
    Ok(out)
}

/// Une part qui encaisse quelque chose, d'un cote au moins.
fn non_nulle(p: &PartEncaissee) -> bool {
    [p.salarie, p.employeur].into_iter().flatten().any(|m| !m.au_centime().est_nul())
}

/// La part `p` reunie a celle du meme organisme et de la meme part dans `dans`, de son signe (`moins` : retranchee). Un
/// cote qu'une part n'a pas (`None`) n'ajoute rien a l'autre.
fn reunir(dans: &mut Vec<PartEncaissee>, p: PartEncaissee, moins: bool) {
    let signe = |m: Option<Montant>| m.map(|x| if moins { Montant::ZERO - x } else { x });
    let somme = |a: Option<Montant>, b: Option<Montant>| match (a, b) {
        (Some(a), Some(b)) => Some(a + b),
        (Some(a), None) | (None, Some(a)) => Some(a),
        (None, None) => None,
    };
    let (salarie, employeur) = (signe(p.salarie), signe(p.employeur));
    match dans.iter_mut().find(|d| d.organisme == p.organisme && d.part == p.part) {
        Some(d) => {
            d.salarie = somme(d.salarie, salarie);
            d.employeur = somme(d.employeur, employeur);
        }
        None => dans.push(PartEncaissee { organisme: p.organisme, part: p.part, taux: None, base: None, salarie, employeur }),
    }
}

/// CE QUE LIT LA VENTILATION D'UNE PAIE : les organismes de la compagnie, la paie, son contrat, son mois et sa periode.
struct Lecture<'a> {
    ctx: &'a Contexte,
    orgs: &'a Organismes,
    paie: &'a PaieDuMois,
    contrat: String,
    mois: Mois,
    periode: socle::date::Periode,
}

impl Lecture<'_> {
    /// A repartir : la phrase qui dit la paie, la ligne `l`, et `pourquoi`.
    fn a_repartir(&self, l: &CotisationDuMois, pourquoi: &str) -> Encaisseur {
        Encaisseur::ARepartir(format!("{}, {}, « {} » : à répartir : {}", self.contrat, self.mois.libelle(socle::mois::Graphie::Accentuee), l.libelle(), pourquoi))
    }

    /// La ligne `l` entiere, a `qui`.
    fn entiere(&self, l: &CotisationDuMois, qui: Encaisseur) -> Vec<PartEncaissee> {
        vec![PartEncaissee {
            organisme: qui,
            part: None,
            taux: None,
            base: None,
            salarie: l.montant_salarie().map(Montant::au_centime),
            employeur: l.montant_employeur().map(Montant::au_centime),
        }]
    }

    /// L'ORGANISME QUI ENCAISSE LA COTISATION `c` DE LA DSN (le module, en tete) ; `Err` : ce qui manque pour le dire.
    fn de_la_cotisation(&self, c: &CotisationDsn) -> Result<CleDOrganisme, String> {
        if let Some(a) = &c.adhesion {
            return self
                .orgs
                .adhesions_prevoyance
                .iter()
                .find(|x| x.en_vigueur(&self.periode) && self.orgs.est_de(&x.reference, a))
                .map(|x| CleDOrganisme::Dsn(x.delegataire.clone()))
                .ok_or_else(|| "aucune adhésion de la compagnie ne porte sa cotisation (Configuration › Organismes et contrats).".to_string());
        }
        let cle = c.cle_total.or(c.code81.map(Into::into));
        if let Some(v) = cle.and_then(|k| self.orgs.versement_de_la_cle(&k)) {
            return Ok(CleDOrganisme::Dsn(v.siret.clone()));
        }
        c.org.clone().map(CleDOrganisme::Dsn).ok_or_else(|| "le barème ne dit pas l'organisme de sa cotisation.".to_string())
    }

    /// L'ORGANISME QUI ENCAISSE LA LIGNE `id` DE LA PILE `pile` : celui des cotisations et des contributions du mois qui la
    /// nomment, sinon l'Urssaf pour une ligne de son bordereau. `Err` : ce qui manque pour le dire. Deux organismes pour
    /// une ligne : un defaut du bareme.
    fn de_la_ligne_du_bareme(&self, pile: &Pile, id: &IdDeCotisation) -> R<Result<CleDOrganisme, String>> {
        let mut nommes: Vec<Result<CleDOrganisme, String>> = Vec::new();
        for c in &pile.cotisations_dsn {
            if c.lignes.iter().flatten().any(|l| l == id) || c.paie_la_ligne.as_ref() == Some(id) {
                nommes.push(self.de_la_cotisation(c));
            }
        }
        // La CASC-SVP de la 3090 et les contributions de branche que la DSN declare ce mois-la, sous leur adhesion. Une
        // contribution que la DSN ne declare pas encore reste due a l'organisme que son conseil de gestion designe, qu'aucun
        // texte depose ne nomme (CCNEAC III.3.1 pour le FNAS) : a repartir.
        let casc = droit::adhesions::casc_svp_base()?;
        if self.ctx.entreprise.idcc.dite() == Some(&casc.idcc) && self.mois >= casc.depuis && casc.dsn.lignes_bulletin.contains(id) {
            nommes.push(
                self.orgs
                    .adhesion_du_contrat(&casc.dsn.contrat)
                    .map(|a| CleDOrganisme::Dsn(a.delegataire.clone()))
                    .ok_or_else(|| format!("la compagnie n'a pas l'adhésion {} de la CASC-SVP (Configuration › Organismes et contrats).", casc.dsn.contrat)),
            );
        }
        for spec in pile.contributions_dsn.iter().flatten().filter(|s| s.lignes.contains(id)) {
            nommes.push(if self.mois < spec.en_dsn_depuis {
                Err(format!("le {} ne se déclare en DSN que depuis {} ; il se verse à l'organisme que désigne son conseil de gestion.", spec.contribution, spec.en_dsn_depuis))
            } else {
                self.orgs
                    .adhesion_de_la_contribution(&spec.contribution)
                    .map(|a| CleDOrganisme::Dsn(a.delegataire.clone()))
                    .ok_or_else(|| format!("la compagnie n'a pas l'adhésion du {} (Configuration › Organismes et contrats).", spec.contribution))
            });
        }
        let Some(premier) = nommes.first().cloned() else {
            if self.orgs.lignes_au_bordereau_urssaf().contains(id) {
                return Ok(Ok(CleDOrganisme::Dsn(self.orgs.urssaf()?.siret.clone())));
            }
            return Ok(Err("rien ne dit à quel organisme elle va.".to_string()));
        };
        let premier = match premier {
            Ok(o) => o,
            Err(pourquoi) => return Ok(Err(pourquoi)),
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
                Err(pourquoi) => return Ok(Err(pourquoi.clone())),
            }
        }
        Ok(Ok(premier))
    }

    /// CE QUE CHAQUE ORGANISME ENCAISSE DE LA LIGNE `l`, de cle `cle`, dans la pile `pile`. La reduction generale d'une
    /// paie validee (`rg`) se ventile en ses parts, telles que la paie les a calculees, aux organismes des cles que la DSN
    /// leur donne. Une ligne que plusieurs organismes encaissent se ventile en ses composants. La somme des parts est la
    /// ligne du bulletin, au centime.
    fn de_la_ligne(&self, pile: &Pile, cle: &RegroupementDeComparaison, l: &CotisationDuMois, rg: Option<&ReductionGenerale>) -> R<Vec<PartEncaissee>> {
        const PAR_ORGANISME: &str = "le bulletin ne dit pas la part de chaque organisme.";
        let id = match cle {
            RegroupementDeComparaison::Cotisation(id) => id.clone(),
            RegroupementDeComparaison::Total(t) => return Ok(self.entiere(l, self.a_repartir(l, &format!("les pièces importées rangent {} parmi ses cotisations.", t.dit())))),
            regroupement => {
                // Un regroupement qu'un bulletin importe imprime sur une ligne : ses cotisations au bareme vont toutes au
                // meme organisme, sans composants, ou la ligne est a repartir.
                let ids: &[IdDeCotisation] = match regroupement {
                    RegroupementDeComparaison::Autres => &RegroupementDeComparaison::DE_L_EMPLOYEUR_SEUL,
                    RegroupementDeComparaison::Convention => &RegroupementDeComparaison::DE_LA_CONVENTION,
                    _ => &RegroupementDeComparaison::DE_L_APEC,
                };
                let mut seul: Option<CleDOrganisme> = None;
                for id in ids.iter() {
                    let Some(r) = pile.rubrique(id) else { continue };
                    if r.composants_encaisses.is_some() {
                        return Ok(self.entiere(l, self.a_repartir(l, PAR_ORGANISME)));
                    }
                    let o = match self.de_la_ligne_du_bareme(pile, id)? {
                        Ok(o) => o,
                        Err(pourquoi) => return Ok(self.entiere(l, self.a_repartir(l, &pourquoi))),
                    };
                    if seul.as_ref().is_some_and(|s| *s != o) {
                        return Ok(self.entiere(l, self.a_repartir(l, PAR_ORGANISME)));
                    }
                    seul = Some(o);
                }
                return Ok(match seul {
                    Some(o) => self.entiere(l, Encaisseur::Organisme(o)),
                    None => self.entiere(l, self.a_repartir(l, "aucune des cotisations de la ligne n'est au barème de la paie.")),
                });
            }
        };
        let validee = self.paie.validee();
        if id == REDUCTION_GENERALE {
            let (Some(rg), Some(_)) = (rg, validee) else {
                return Ok(self.entiere(l, self.a_repartir(l, PAR_ORGANISME)));
            };
            let d = pile.dsn_de_la_reduction()?;
            let mut parts = Vec::new();
            for (montant, cle, quoi) in [(rg.urssaf, d.cle_total_urssaf, "part Urssaf"), (rg.chomage, d.cle_total_chomage, "part chômage"), (rg.agirc_arrco, d.code81_retraite.into(), "part retraite")] {
                if montant.est_nul() {
                    continue;
                }
                let organisme = match self.orgs.versement_de_la_cle(&cle) {
                    Some(v) => Encaisseur::Organisme(CleDOrganisme::Dsn(v.siret.clone())),
                    None => self.a_repartir(l, &format!("aucun organisme ne reçoit la {} de la réduction générale ({}).", quoi, cle)),
                };
                parts.push(PartEncaissee { organisme, part: Some(quoi.to_string()), taux: None, base: None, salarie: None, employeur: Some(-montant.au_centime()) });
            }
            return Ok(parts);
        }
        // La reduction salariale et la deduction patronale des heures en plus : a l'organisme de l'assurance maladie, ou
        // la DSN les declare (114, 021).
        if [crate::heures_en_plus::REDUCTION, crate::heures_en_plus::DEDUCTION].contains(&id) {
            let code = droit::code_cotisation::CodeCotisation81::AssuranceMaladie;
            let qui = match pile.cotisations_dsn.iter().find(|c| c.code81 == Some(code)) {
                Some(c) => match self.de_la_cotisation(c) {
                    Ok(o) => Encaisseur::Organisme(o),
                    Err(pourquoi) => self.a_repartir(l, &pourquoi),
                },
                None => self.a_repartir(l, &format!("le barème de la paie n'a pas de cotisation {}.", code)),
            };
            return Ok(self.entiere(l, qui));
        }
        if let Some(composants) = pile.rubrique(&id).and_then(|r| r.composants_encaisses.as_ref()) {
            return match validee {
                Some(v) => self.des_composants(pile, &id, composants, l, v),
                None => Ok(self.entiere(l, self.a_repartir(l, PAR_ORGANISME))),
            };
        }
        let qui = match self.de_la_ligne_du_bareme(pile, &id)? {
            Ok(o) => Encaisseur::Organisme(o),
            Err(pourquoi) => self.a_repartir(l, &pourquoi),
        };
        Ok(self.entiere(l, qui))
    }

    /// LA LIGNE `l` D'UNE PAIE VALIDEE `v` QUE PLUSIEURS ORGANISMES ENCAISSENT, ventilee en ses composants : chaque
    /// organisme encaisse la somme de ses taux sur la base de la ligne, une cotisation de la DSN le montant que la DSN
    /// declare (`CotisationDsn::montant_au_taux`). Le premier organisme prend ce qui reste, pour que la somme des parts
    /// soit la ligne au centime.
    fn des_composants(&self, pile: &Pile, id: &IdDeCotisation, composants: &[ComposantEncaisse], l: &CotisationDuMois, v: &Paie) -> R<Vec<PartEncaissee>> {
        let assiette_de_la_ligne = pile.rubrique(id).and_then(|r| r.base).ok_or_else(|| socle::fichiers::absent("rubriques_bulletin.base"))?;
        let base = match l.base() {
            Some(b) => b.en_euros(assiette_de_la_ligne)?,
            None => return Err(socle::echec::paie_illisible("base")),
        };
        let mut parts: Vec<PartEncaissee> = Vec::new();
        for c in composants {
            let (organisme, part, taux, b, montant) = match c {
                ComposantEncaisse::AUnOrganisme(c) => (Encaisseur::Organisme(c.organisme.clone()), None, c.taux, base, base.fois_taux(c.taux)),
                ComposantEncaisse::DeclareEnDsn(c) => {
                    let d = pile
                        .cotisations_dsn
                        .iter()
                        .find(|d| c.cotisation.nomme(d))
                        .ok_or_else(|| erreur(Classe::DefautDuLogiciel, format!("La ligne « {} » a un composant que la pile ne déclare pas ({}) : le signaler au développeur.", id, c.cotisation)))?;
                    let organisme = match self.de_la_cotisation(d) {
                        Ok(o) => Encaisseur::Organisme(o),
                        Err(pourquoi) => self.a_repartir(l, &pourquoi),
                    };
                    if v.deduction_forfaitaire.is_some() && d.bloc78.abattue_par_la_dfs() {
                        return Err(erreur(Classe::DefautDuLogiciel, format!("Un composant de la ligne « {} » se déclare sous une base que la déduction forfaitaire abat : le signaler au développeur.", id)));
                    }
                    let b = assiette_de(v, d.base.ok_or_else(|| socle::fichiers::absent("cotisations_dsn.base"))?)?;
                    let montant = d.montant_au_taux(b).ok_or_else(|| socle::fichiers::absent("cotisations_dsn.taux"))?;
                    let taux = d.taux.ok_or_else(|| socle::fichiers::absent("cotisations_dsn.taux"))?.0;
                    (organisme, Some(format!("cotisation {}", c.cotisation.code)), taux, b, montant)
                }
            };
            match parts.iter_mut().find(|p| p.organisme == organisme && p.part == part && p.base == Some(b)) {
                Some(p) => {
                    p.taux = p.taux.map(|t| t + taux);
                    p.employeur = p.employeur.map(|m| m + montant);
                }
                None => parts.push(PartEncaissee { organisme, part, taux: Some(taux), base: Some(b), salarie: None, employeur: Some(montant) }),
            }
        }
        for p in parts.iter_mut() {
            p.employeur = p.employeur.map(Montant::au_centime);
        }
        let pat = l.montant_employeur().map(Montant::au_centime).ok_or_else(|| socle::echec::paie_illisible("montant_pat"))?;
        let des_autres: Montant = parts.iter().skip(1).filter_map(|p| p.employeur).sum();
        if let Some(premier) = parts.first_mut() {
            premier.employeur = Some(pat - des_autres);
            premier.salarie = l.montant_salarie().map(Montant::au_centime);
        }
        Ok(parts)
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
