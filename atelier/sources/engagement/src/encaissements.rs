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
//! Ce que rien ne dit va a repartir (`Encaisseur::ARepartir`), et la paie reste comptee ; une periode le dit en une phrase
//! par origine de la paie et par raison (`ARepartirDeLaPeriode`). Ce sont : une ligne
//! d'un bulletin importe dont le bulletin ne dit pas la part de chaque organisme (une ligne que plusieurs encaissent, la
//! reduction generale), une ligne d'une paie validee sur d'autres taux que ceux de ses composants au bareme
//! d'aujourd'hui, une paie importee d'une annee dont le logiciel n'a pas le bareme, une contribution que la compagnie
//! n'a pas d'adhesion pour verser. Rien ne s'y reconstruit avec nos taux.

use droit::assiette::Assiette;
use droit::contexte::Contexte;
use droit::fiche::Lue as _;
use droit::forme_bareme::{ComposantAUnOrganisme, CotisationDsn, IdDeCotisation, Pile, REDUCTION_GENERALE};
use droit::organismes::{CleDOrganisme, OrganismeDeLaDsn, Organismes};
use droit::reduction::ReductionGenerale;
use socle::echec::{erreur, Classe, R};
use socle::grandeurs::{Montant, Taux};
use socle::mois::Mois;

use crate::calcul::Paie;
use droit::bulletins::RegroupementDeComparaison;
use crate::etats::{CotisationDuMois, PaieDuMois};

/// QUI ENCAISSE UNE PART D'UNE LIGNE DE COTISATION : un organisme, ou personne de dit (a repartir, au compte d'attente
/// du plan), avec ce qui dit la paie et pourquoi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Encaisseur {
    Organisme(CleDOrganisme),
    ARepartir(ARepartir),
}

/// D'OU VIENT UNE PAIE dont une ligne est a repartir : importee d'un autre logiciel, ou faite ici.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OrigineDeLaPaie {
    Importee,
    DuLogiciel,
}

/// UNE LIGNE QUE PERSONNE NE DIT ENCAISSER : la paie d'ou elle vient, son mois, et pourquoi (une phrase, son point
/// compris).
///
/// Ce qui est à répartir sur une période, dit en peu de phrases : une par origine de la paie (importée, faite dans le
/// logiciel) et par raison, avec ses mois, son nombre de lignes de bulletin et leur montant ; le journal comptable et
/// les cotisations par organisme le disent ainsi ; `engagement::encaissements::OrigineDeLaPaie` ;
/// `engagement::encaissements::ARepartirDeLaPeriode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ARepartir {
    pub origine: OrigineDeLaPaie,
    pub mois: Mois,
    pub pourquoi: String,
}

/// CE QUI EST A REPARTIR SUR UNE PERIODE, dit en peu de phrases (Léandre, 17/12/2026 : « que pour les gens, il n'y ait
/// pas autant de lignes là, qu'on comprenne plus simplement, synthétiquement ») : une par origine de la paie et par
/// raison, avec ses mois, son nombre de lignes de bulletin et leur montant, plutot qu'une par contrat, mois et ligne.
#[derive(Debug, Default)]
pub struct ARepartirDeLaPeriode(std::collections::BTreeMap<(OrigineDeLaPaie, String), GroupeARepartir>);

/// Les lignes d'une meme origine et d'une meme raison : du premier au dernier mois, combien, et leur montant.
#[derive(Debug)]
struct GroupeARepartir {
    premier: Mois,
    dernier: Mois,
    lignes: usize,
    montant: Montant,
}

impl ARepartirDeLaPeriode {
    /// La ligne `a`, de montant `montant`.
    pub fn ajouter(&mut self, a: &ARepartir, montant: Montant) {
        let g = self.0.entry((a.origine, a.pourquoi.clone())).or_insert(GroupeARepartir { premier: a.mois, dernier: a.mois, lignes: 0, montant: Montant::ZERO });
        g.premier = g.premier.min(a.mois);
        g.dernier = g.dernier.max(a.mois);
        g.lignes += 1;
        g.montant += montant;
    }

    /// Ce que `autre` porte en plus (un autre mois).
    pub fn joindre(&mut self, autre: ARepartirDeLaPeriode) {
        for (cle, g) in autre.0 {
            match self.0.get_mut(&cle) {
                Some(d) => {
                    d.premier = d.premier.min(g.premier);
                    d.dernier = d.dernier.max(g.dernier);
                    d.lignes += g.lignes;
                    d.montant += g.montant;
                }
                None => {
                    self.0.insert(cle, g);
                }
            }
        }
    }

    /// Une phrase par origine et par raison ; `ou_va` dit ou va leur montant (« va au compte d'attente 471000 »).
    pub fn phrases(&self, ou_va: &str) -> Vec<String> {
        use socle::mois::Graphie::Accentuee;
        self.0
            .iter()
            .map(|((origine, pourquoi), g)| {
                let paies = match origine {
                    OrigineDeLaPaie::Importee => "Paies importées de l'ancien logiciel",
                    OrigineDeLaPaie::DuLogiciel => "Paies faites dans le logiciel",
                };
                let quand = if g.premier == g.dernier {
                    format!("en {}", g.premier.libelle(Accentuee))
                } else {
                    format!("{} à {}", socle::texte::de(&g.premier.libelle(Accentuee)), g.dernier.libelle(Accentuee))
                };
                let (s, leur) = if g.lignes > 1 { ("s", "Leur") } else { ("", "Son") };
                // La raison commence la phrase : sa premiere lettre seule s'eleve (un sigle qu'elle cite reste tel quel).
                let mut c = pourquoi.chars();
                let raison: String = c.next().into_iter().flat_map(char::to_uppercase).chain(c).collect();
                let raison = socle::texte::avec_son_point(&raison);
                format!(
                    "{}, {} : {} ligne{} de bulletin à répartir. {} {} montant, {}, {}.",
                    paies,
                    quand,
                    g.lignes,
                    s,
                    raison,
                    leur,
                    socle::texte::euros(g.montant),
                    ou_va
                )
            })
            .collect()
    }
}

/// CE QU'UN ORGANISME ENCAISSE D'UNE LIGNE DE COTISATION : la ligne entiere, ou une de ses parts.
///
/// Ce qu'un organisme encaisse d'une ligne d'une paie : qui l'encaisse : un organisme, ou à répartir, avec l'origine de
/// la paie, son mois et pourquoi ; sa part, son taux et sa base, ses montants salarial et patronal), chaque ligne avec
/// ses parts : le journal comptable et les cotisations par organisme le lisent, seul chemin d'une ligne vers son
/// organisme, celui de la DSN ; ce qui est à répartir va au compte d'attente du plan ;
/// `engagement::encaissements::LigneEncaissee` ; `engagement::encaissements::Encaisseur`.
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
    /// Le nom de la cotisation : celui que le bareme lui donne aujourd'hui, le meme d'une paie partie sous un nom d'avant a
    /// une paie neuve ; celui de la ligne, quand le bareme ne la porte pas ou que son bulletin est importe.
    pub nom: String,
    pub ligne: CotisationDuMois<'a>,
    pub parts: Vec<PartEncaissee>,
}

impl PaieDuMois {
    /// CE QUE CHAQUE ORGANISME ENCAISSE DE CHACUNE DE SES LIGNES DE COTISATION, puis de celles de ses rappels de salaire.
    /// La pile d'une paie validee est celle de son calcul (`calcul::pile_de_la_paie`) ; celle d'une paie importee, celle
    /// qui a range ses bases (`PaieImportee::pile`). Un ecart encaisse ce que la paie que sa DSN declare encaisse, moins ce
    /// que la precedente declaree encaissait (`de_l_ecart`).
    ///
    /// La taxe d'apprentissage d'un mois exonere (`exoneres`) ne s'encaisse pas : sa ligne n'y est pas, l'Urssaf ne la recoit pas.
    pub fn encaissements(&self, ctx: &Contexte, orgs: &Organismes, exoneres: &crate::taxe_apprentissage::MoisExoneresDeTaxe) -> R<Vec<LigneEncaissee<'_>>> {
        let e = self.engagement();
        let pile = match self {
            PaieDuMois::Validee(v) => Some(crate::calcul::pile_de_la_paie(ctx, v)?),
            PaieDuMois::Importee(i) => i.pile.clone(),
            PaieDuMois::Ecart(x) => return de_l_ecart(ctx, orgs, self, x, exoneres),
        };
        let lecture = Lecture {
            ctx,
            orgs,
            paie: self,
            mois: e.mois,
            periode: e.periode_payee()?,
        };
        let rg = self.validee().and_then(|v| v.reduction_generale.as_ref());
        let mut out = Vec::new();
        // Un rappel de salaire cotise au mois qu'il corrige : c'est ce mois-la qui est exonere, comme dans la DSN.
        let des_rappels = self.rappels().iter().flat_map(|r| r.lignes.iter().map(|l| (CotisationDuMois::Calculee(l), None, r.mois_rappele)));
        for (l, rg, mois) in self.cotisations().into_iter().map(|l| (l, rg, e.mois)).chain(des_rappels) {
            let cle = l.cotisation();
            if let (Some(_), Some(pile), Some(RegroupementDeComparaison::Cotisation(id))) = (self.validee(), &pile, &cle) {
                if pile.rubrique(id).is_some_and(|r| r.taxe_apprentissage == Some(true)) && exoneres.exoneree(mois)? {
                    continue;
                }
            }
            let parts = match (&pile, &cle) {
                (Some(pile), Some(cle)) => lecture.de_la_ligne(pile, cle, &l, rg)?,
                (None, _) => lecture.entiere(&l, lecture.a_repartir("le logiciel n'a pas le barème de leur période, qui dit à quel organisme va chacune.")),
                (_, None) => lecture.entiere(&l, lecture.a_repartir("les pièces importées ne disent pas leur cotisation.")),
            };
            let au_bareme = match (&pile, &cle, &l) {
                (Some(pile), Some(RegroupementDeComparaison::Cotisation(id)), CotisationDuMois::Calculee(_)) => pile.rubrique(id).and_then(|r| r.libelle.clone()),
                _ => None,
            };
            let nom = match au_bareme {
                Some(nom) => nom.to_string(),
                None => l.libelle().to_string(),
            };
            out.push(LigneEncaissee { cle, nom, ligne: l, parts });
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
fn de_l_ecart<'a>(ctx: &Contexte, orgs: &Organismes, paie: &'a PaieDuMois, x: &crate::etats::EcartDeclare, exoneres: &crate::taxe_apprentissage::MoisExoneresDeTaxe) -> R<Vec<LigneEncaissee<'a>>> {
    let mut par_cle: Vec<(Option<RegroupementDeComparaison>, String, Vec<PartEncaissee>)> = Vec::new();
    for (p, moins) in [(&x.apres, false), (&x.avant, true)] {
        let validee = PaieDuMois::Validee(p.clone());
        for l in validee.encaissements(ctx, orgs, exoneres)? {
            let i = match par_cle.iter().position(|(c, _, _)| *c == l.cle) {
                Some(i) => i,
                None => {
                    par_cle.push((l.cle.clone(), l.nom, Vec::new()));
                    par_cle.len() - 1
                }
            };
            for part in l.parts {
                reunir(&mut par_cle[i].2, part, moins);
            }
        }
    }
    let mut out = Vec::new();
    for l in paie.cotisations() {
        let cle = l.cotisation();
        let (nom, parts) = match par_cle.iter_mut().find(|(c, _, _)| *c == cle) {
            Some((_, nom, parts)) => (nom.clone(), std::mem::take(parts)),
            None => (l.libelle().to_string(), Vec::new()),
        };
        let parts = parts.into_iter().filter(non_nulle).collect();
        out.push(LigneEncaissee { cle, nom, ligne: l, parts });
    }
    // Une part dont la difference n'est pas nulle et que l'ecart n'a pas de ligne pour porter (`rappel::lignes_en_difference`
    // retire une ligne sans base ni montant, quand ses parts par organisme different pourtant) serait perdue : un defaut,
    // qui dit a la personne de le signaler ; la cotisation (ou la ligne importee sans cotisation) va a part.
    if let Some((cle, _, _)) = par_cle.iter().find(|(_, _, parts)| parts.iter().any(non_nulle)) {
        let detail = match cle {
            Some(c) => format!("parts de la cotisation {} sans ligne de l'écart pour les porter", c),
            None => "parts d'une ligne importée sans cotisation, sans ligne de l'écart pour les porter".to_string(),
        };
        return Err(socle::echec::refus_avec(
            format!(socle::du_logiciel!("{} : l'écart de {} ne se compte pas."), ctx.nomme(&paie.engagement().salarie), x.mois_origine),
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

/// CE QUE LIT LA VENTILATION D'UNE PAIE : les organismes de la compagnie, la paie, son mois et sa periode.
struct Lecture<'a> {
    ctx: &'a Contexte,
    orgs: &'a Organismes,
    paie: &'a PaieDuMois,
    mois: Mois,
    periode: socle::date::Periode,
}

impl Lecture<'_> {
    /// A repartir : une ligne de cette paie, et `pourquoi`.
    fn a_repartir(&self, pourquoi: &str) -> Encaisseur {
        let origine = match self.paie {
            PaieDuMois::Importee(_) => OrigineDeLaPaie::Importee,
            PaieDuMois::Validee(_) | PaieDuMois::Ecart(_) => OrigineDeLaPaie::DuLogiciel,
        };
        Encaisseur::ARepartir(ARepartir { origine, mois: self.mois, pourquoi: pourquoi.to_string() })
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
                .map(|x| CleDOrganisme::Dsn(OrganismeDeLaDsn::Identifie(x.delegataire.clone())))
                .ok_or_else(|| concat!("aucune adhésion de la compagnie ne porte sa cotisation (", droit::page!(Organismes), ").").to_string());
        }
        let cle = c.cle_total.or(c.code81.map(Into::into));
        if let Some(v) = cle.and_then(|k| self.orgs.versement_de_la_cle(&k)) {
            return Ok(CleDOrganisme::Dsn(v.organisme.clone()));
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
        if self.ctx.entreprise.idcc.dite() == Some(&casc.idcc) && self.mois >= casc.dsn.depuis.mois_civil() && casc.dsn.lignes_bulletin.contains(id) {
            nommes.push(
                self.orgs
                    .adhesion_du_contrat(&casc.dsn.contrat)
                    .map(|a| CleDOrganisme::Dsn(OrganismeDeLaDsn::Identifie(a.delegataire.clone())))
                    .ok_or_else(|| format!(concat!("la compagnie n'a pas l'adhésion {} de la CASC-SVP (", droit::page!(Organismes), ")."), casc.dsn.contrat)),
            );
        }
        for spec in pile.contributions_dsn.iter().flatten().filter(|s| s.lignes.contains(id)) {
            nommes.push(if self.mois < spec.en_dsn_depuis {
                Err(format!("le {} ne se déclare en DSN que depuis {} ; il se verse à l'organisme que désigne son conseil de gestion.", spec.contribution, spec.en_dsn_depuis))
            } else {
                self.orgs
                    .adhesion_de_la_contribution(&spec.contribution)
                    .map(|a| CleDOrganisme::Dsn(OrganismeDeLaDsn::Identifie(a.delegataire.clone())))
                    .ok_or_else(|| format!(concat!("la compagnie n'a pas l'adhésion du {} (", droit::page!(Organismes), ")."), spec.contribution))
            });
        }
        let Some(premier) = nommes.first().cloned() else {
            if self.orgs.lignes_au_bordereau_urssaf().contains(id) {
                return Ok(Ok(CleDOrganisme::Dsn(OrganismeDeLaDsn::Urssaf)));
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
                        format!(socle::du_logiciel!("Le barème donne la ligne « {} » à deux organismes ({} et {})."), id, premier, o),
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
            RegroupementDeComparaison::Total(t) => return Ok(self.entiere(l, self.a_repartir(&format!("les pièces importées rangent {} parmi les cotisations.", t.dit())))),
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
                        return Ok(self.entiere(l, self.a_repartir(PAR_ORGANISME)));
                    }
                    let o = match self.de_la_ligne_du_bareme(pile, id)? {
                        Ok(o) => o,
                        Err(pourquoi) => return Ok(self.entiere(l, self.a_repartir(&pourquoi))),
                    };
                    if seul.as_ref().is_some_and(|s| *s != o) {
                        return Ok(self.entiere(l, self.a_repartir(PAR_ORGANISME)));
                    }
                    seul = Some(o);
                }
                return Ok(match seul {
                    Some(o) => self.entiere(l, Encaisseur::Organisme(o)),
                    None => self.entiere(l, self.a_repartir("aucune des cotisations de la ligne n'est au barème de la paie.")),
                });
            }
        };
        let validee = self.paie.validee();
        if id == REDUCTION_GENERALE {
            let (Some(rg), Some(_)) = (rg, validee) else {
                return Ok(self.entiere(l, self.a_repartir(PAR_ORGANISME)));
            };
            let d = pile.dsn_de_la_reduction()?;
            let mut parts = Vec::new();
            for (montant, cle, quoi) in [(rg.urssaf, d.cle_total_urssaf, "part Urssaf"), (rg.chomage, d.cle_total_chomage, "part chômage"), (rg.agirc_arrco, d.code81_retraite.into(), "part retraite")] {
                if montant.est_nul() {
                    continue;
                }
                let organisme = match self.orgs.versement_de_la_cle(&cle) {
                    Some(v) => Encaisseur::Organisme(CleDOrganisme::Dsn(v.organisme.clone())),
                    None => self.a_repartir(&format!("aucun organisme ne reçoit la {} de la réduction générale ({}).", quoi, cle)),
                };
                parts.push(PartEncaissee { organisme, part: Some(quoi.to_string()), taux: None, base: None, salarie: None, employeur: Some(-montant.au_centime()) });
            }
            return Ok(parts);
        }
        // L'exoneration de l'apprenti : chaque organisme encaisse d'autant moins de la cotisation qu'elle allege.
        if id == crate::apprentissage::EXONERATION {
            let Some(p) = validee else { return Ok(self.entiere(l, self.a_repartir(PAR_ORGANISME))) };
            return self.de_l_exoneration(pile, p, l);
        }
        // La reduction salariale et la deduction patronale des heures en plus : a l'organisme de l'assurance maladie, ou
        // la DSN les declare (114, 021).
        if [crate::heures_en_plus::REDUCTION, crate::heures_en_plus::DEDUCTION].contains(&id) {
            let code = droit::code_cotisation::CodeCotisation81::AssuranceMaladie;
            let qui = match pile.cotisations_dsn.iter().find(|c| c.code81 == Some(code)) {
                Some(c) => match self.de_la_cotisation(c) {
                    Ok(o) => Encaisseur::Organisme(o),
                    Err(pourquoi) => self.a_repartir(&pourquoi),
                },
                None => self.a_repartir(&format!("le barème de la paie n'a pas de cotisation {}.", code)),
            };
            return Ok(self.entiere(l, qui));
        }
        if let Some(composants) = pile.rubrique(&id).and_then(|r| r.composants_encaisses.as_ref()) {
            return match validee {
                Some(_) => self.des_composants(pile, &id, composants, l),
                None => Ok(self.entiere(l, self.a_repartir(PAR_ORGANISME))),
            };
        }
        let qui = match self.de_la_ligne_du_bareme(pile, &id)? {
            Ok(o) => Encaisseur::Organisme(o),
            Err(pourquoi) => self.a_repartir(&pourquoi),
        };
        Ok(self.entiere(l, qui))
    }

    /// L'EXONERATION D'UN APPRENTI de la paie `p`, sa ligne `l`, ventilee entre les organismes des cotisations qu'elle allege
    /// (`apprentissage::parts_exonerees`). La ligne d'un rappel de salaire n'est pas celle de la paie : elle est a repartir.
    fn de_l_exoneration(&self, pile: &Pile, p: &Paie, l: &CotisationDuMois) -> R<Vec<PartEncaissee>> {
        // Un mois coupe (la fin d'une periode d'apprentissage) : chaque periode arrondit les siennes.
        let mut siennes = Vec::new();
        for e in p.elementaires().into_iter().filter(|e| e.ligne(&crate::apprentissage::EXONERATION).is_some()) {
            let Some(b) = e.bases.get(&Assiette::ApprentiExonere) else { return Err(socle::echec::paie_illisible(Assiette::ApprentiExonere.nom())) };
            siennes.extend(crate::apprentissage::parts_exonerees(&e.lignes, b.en_euros(Assiette::ApprentiExonere)?)?);
        }
        if l.montant_salarie() != Some(-siennes.iter().map(|(_, m)| *m).sum::<Montant>()) {
            return Ok(self.entiere(l, self.a_repartir("le bulletin ne dit pas la part de chaque organisme.")));
        }
        let mut parts: Vec<PartEncaissee> = Vec::new();
        for (id, montant) in siennes.into_iter().filter(|(_, m)| !m.est_nul()) {
            let organisme = match self.de_la_ligne_du_bareme(pile, &id)? {
                Ok(o) => Encaisseur::Organisme(o),
                Err(pourquoi) => self.a_repartir(&pourquoi),
            };
            match parts.iter_mut().find(|p| p.organisme == organisme) {
                Some(p) => p.salarie = p.salarie.map(|m| m - montant),
                None => parts.push(PartEncaissee { organisme, part: None, taux: None, base: None, salarie: Some(-montant), employeur: None }),
            }
        }
        Ok(parts)
    }

    /// LA LIGNE `l` D'UNE PAIE VALIDEE QUE PLUSIEURS ORGANISMES ENCAISSENT, ventilee en ses composants : chaque organisme
    /// encaisse la somme de ses composants (`montants_des_composants`). Une paie
    /// dont le taux de la ligne n'est pas la somme des taux de ses composants a ete validee sur un bareme qui composait
    /// la ligne autrement (une page partie avant la mise a jour, que `etats::apres_une_mise_a_jour` ne recalcule pas) :
    /// le bareme d'aujourd'hui ne dit plus la part de chacun, et la ligne entiere est a repartir.
    fn des_composants(&self, pile: &Pile, id: &IdDeCotisation, composants: &[ComposantAUnOrganisme], l: &CotisationDuMois) -> R<Vec<PartEncaissee>> {
        if l.taux_employeur() != Some(taux_des_composants(composants)) {
            return Ok(self.entiere(
                l,
                self.a_repartir("les paies ont été validées avec d'autres taux que ceux du barème d'aujourd'hui, qui ne disent donc pas la part de chaque organisme."),
            ));
        }
        let assiette_de_la_ligne = pile.rubrique(id).and_then(|r| r.base).ok_or_else(|| socle::fichiers::absent("rubriques_bulletin.base"))?;
        let base = match l.base() {
            Some(b) => b.en_euros(assiette_de_la_ligne)?,
            None => return Err(socle::echec::paie_illisible("base")),
        };
        let pat = l.montant_employeur().map(Montant::au_centime).ok_or_else(|| socle::echec::paie_illisible("montant_pat"))?;
        let mut parts: Vec<PartEncaissee> = Vec::new();
        for (c, montant) in composants.iter().zip(montants_des_composants(composants, base, pat)) {
            let organisme = Encaisseur::Organisme(c.organisme.clone());
            match parts.iter_mut().find(|p| p.organisme == organisme) {
                Some(p) => {
                    p.taux = p.taux.map(|t| t + c.taux.taux());
                    p.employeur = p.employeur.map(|m| m + montant);
                }
                None => parts.push(PartEncaissee { organisme, part: None, taux: Some(c.taux.taux()), base: Some(base), salarie: None, employeur: Some(montant) }),
            }
        }
        if let Some(premier) = parts.first_mut() {
            premier.salarie = l.montant_salarie().map(Montant::au_centime);
        }
        Ok(parts)
    }
}

/// Le taux que font ensemble les composants d'une ligne.
fn taux_des_composants(composants: &[ComposantAUnOrganisme]) -> Taux {
    composants.iter().fold(Taux::ZERO, |s, c| s + c.taux.taux())
}

/// CE QUE FAIT CHAQUE COMPOSANT D'UNE LIGNE de base `base` et de montant `ligne` : son taux sur la base, au centime. La
/// ligne s'arrondit une fois, chaque composant aussi : le premier prend l'ecart de ces arrondis, pour que leur somme soit
/// la ligne.
fn montants_des_composants(composants: &[ComposantAUnOrganisme], base: Montant, ligne: Montant) -> Vec<Montant> {
    let mut montants: Vec<Montant> = composants.iter().map(|c| c.taux.montant(base)).collect();
    let des_autres: Montant = montants.iter().skip(1).copied().sum();
    if let Some(premier) = montants.first_mut() {
        *premier = ligne - des_autres;
    }
    montants
}

/// UNE CONTRIBUTION QU'UNE LIGNE DU BULLETIN REGROUPE (`Rubrique::composants_encaisses`) : son nom, son taux, le texte
/// qui le fonde, et ce qu'elle fait de la ligne.
#[derive(Debug, Clone)]
pub struct ContributionDeLaLigne {
    pub libelle: String,
    pub taux: Taux,
    pub source: Option<droit::source::Fondement>,
    pub montant: Montant,
}

impl ContributionDeLaLigne {
    /// Son nom sous la ligne qui la regroupe : son montant y est deja.
    pub fn dite(&self) -> String {
        format!("dont {}", self.libelle)
    }
}

/// LES CONTRIBUTIONS QUE REGROUPE LA LIGNE `l` d'une paie calculee sur la pile `pile`, aux montants que ses organismes
/// encaissent. Aucune : la ligne n'en regroupe pas (une ligne que le calcul
/// compose hors du bareme, la reduction generale, n'a pas de rubrique), ou la paie a ete validee sur d'autres taux que ceux du bareme
/// d'aujourd'hui, qui ne dit donc plus la part de chacune (voir `des_composants`).
pub fn contributions_de_la_ligne(pile: &Pile, l: &crate::calcul::LigneCotisation) -> R<Vec<ContributionDeLaLigne>> {
    let Some(r) = pile.rubrique(&l.id) else { return Ok(Vec::new()) };
    let Some(composants) = &r.composants_encaisses else { return Ok(Vec::new()) };
    if l.taux_pat != Some(taux_des_composants(composants)) {
        return Ok(Vec::new());
    }
    let base = l.base.en_euros(r.base.ok_or_else(|| socle::fichiers::absent("rubriques_bulletin.base"))?)?;
    Ok(composants
        .iter()
        .zip(montants_des_composants(composants, base, l.montant_pat.au_centime()))
        .map(|(c, montant)| ContributionDeLaLigne { libelle: c.libelle.to_string(), taux: c.taux.taux(), source: c.taux.dit_par(), montant })
        .collect())
}
