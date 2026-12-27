//! Les etats des cotisations et des organismes : les cotisations par organisme,
//! les versements aux organismes (bloc 20), le bordereau Urssaf (blocs 22 et 23), le FCAP-SVP de la 3090, les
//! contributions Afdas, le paritarisme de branche.
//!
//! L'ARGENT QUI A BOUGE se tire de chaque DSN telle qu'elle est partie (`depart::dsn_du_mois` : ses paies et les
//! corrections d'autres mois qu'elle portait, des versions qu'elle a emportees, par la fonction qui l'a fabriquee), ou
//! telle qu'elle partirait : les versements (bloc 20) et le bordereau Urssaf (blocs 22 et 23). CE QUE LE MOIS COUTE se
//! tire des paies de chaque mois (`engagement::etats::verses_du_mois`, ecrites, importees ou ecarts portes) : la tranche A
//! (`dsn::base_declaree`).
//! Les montants annuels hors DSN (FCAP-SVP, Afdas, paritarisme) se calculent sur le brut du livre de paie ou sur la
//! tranche A declaree, avec les taux du bareme.

use droit::fiche::Lue as _;
use droit::fiche::{Idcc, IDCC_1790, IDCC_2642, IDCC_3097};
use std::collections::BTreeSet;

use droit::avis::Selon;
use droit::contexte::Contexte;
use droit::detail;
use engagement::calcul::BaseDeCotisation;
use engagement::encaissements::Encaisseur;
use engagement::etats::CotisationDuMois;
use droit::organismes::QualifiantDAssiette;
use socle::echec::Classe;
use socle::mois::Annee;
use socle::mois::{Graphie, Mois};
use documents::etats_paie::{cumul_de, cumuls_par, finir, lignes_livre, Demande, Lecture, Periode};
use documents::plan_comptable::{EtatDExport, RegroupementDEtat};
use socle::grandeurs::{Montant, Taux};
use documents::tableaux_export::{AvertissementSitue, libelle_mois, qui, refus, section_du_mois, sections_de, colonne as C, Ligne, Section, SourcesDeLEtat, Tableau, R};

// ------------------------------------------------------------------ outils

/// `min(a, b)` : le premier des deux quand ils sont egaux.
fn plus_petit<G: PartialOrd>(a: G, b: G) -> G {
    if b < a {
        b
    } else {
        a
    }
}

/// `max(a, b)` : le premier des deux quand ils sont egaux.
fn plus_grand<G: PartialOrd>(a: G, b: G) -> G {
    if b > a {
        b
    } else {
        a
    }
}


/// Ce que la convention `idcc` fait payer hors du bulletin (`hors_bulletin`) sur la masse de l'annee `an`, dans le
/// bareme livre en vigueur au 1er janvier de cette annee. `Ok(Err)` : le bareme n'a pas encore de valeur ce jour-la
/// (`ligne_sans_valeur`).
fn hors_bulletin(an: Annee, idcc: &Idcc) -> R<Result<Option<droit::forme_bareme::HorsBulletin>, droit::contexte::SansValeur>> {
    Ok(droit::contexte::socle_livre_au(&an.premier_jour())?.map(|socle| socle.par_convention.get(idcc).and_then(|c| c.hors_bulletin.clone())))
}

/// UNE CONTRIBUTION QUE LA CONVENTION FAIT PAYER UNE FOIS L'AN, hors DSN : celle qu'une echeance de l'annee rappelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContributionAnnuelle {
    FcapSvp,
    Afdas,
    Paritarisme,
}

impl ContributionAnnuelle {
    /// Les textes de son taux pour la convention `idcc`, sur la masse de l'annee `an` : ceux de la donnee que son etat
    /// calcule. Aucun : la convention n'en a pas, ou le bareme livre ne couvre pas cette annee.
    pub fn textes(self, an: Annee, idcc: &Idcc) -> R<Option<Selon>> {
        let fondements: Vec<Option<droit::source::Fondement>> = match self {
            ContributionAnnuelle::FcapSvp => droit::bareme::prevoyance::financement(idcc)?.map(|f| f.source).into_iter().collect(),
            ContributionAnnuelle::Afdas | ContributionAnnuelle::Paritarisme => match hors_bulletin(an, idcc)? {
                Err(_) | Ok(None) => Vec::new(),
                Ok(Some(hb)) if self == ContributionAnnuelle::Paritarisme => hb.financement_paritarisme.map(|p| p.source).into_iter().collect(),
                Ok(Some(hb)) => hb.cpnef_dialogue_social.map(|c| c.source).into_iter().chain(hb.contribution_conventionnelle_permanents.map(|c| c.source)).collect(),
            },
        };
        Ok(fondements.iter().flatten().map(Selon::from).reduce(Selon::avec))
    }
}

/// LA LIGNE D'UNE ANNEE QUE LE BAREME LIVRE NE COUVRE PAS ENCORE (`hors_bulletin`) : son annee, sa masse, et, a la place
/// de ce qui se paie, ce qui lui manque ; les autres annees se rendent.
fn ligne_sans_valeur(an: Annee, masse: Montant, sans_valeur: droit::contexte::SansValeur) -> Ligne {
    let mut l = Ligne::nouvelle();
    l.t(C::Annee, an.to_string()).montant(C::Masse, masse).t(C::APayer, socle::echec::Echec::from(sans_valeur).phrase);
    l
}

/// L'IDCC de la fiche Employeur, que chacun de ces etats exige.
fn idcc_de(ctx: &Contexte) -> R<Idcc> {
    ctx.entreprise.idcc.exigee(&ctx.entreprise, droit::fiche::CaseEntreprise::Idcc).cloned().map_err(|e| e.reclasser(Classe::Refuse))
}

// ===================================== 6. les cotisations par organisme

/// Une ligne de cumul : un organisme, une cotisation, ses taux -- dans l'ordre ou on l'a vue.
struct Cumul {
    cle: (Option<Mois>, String, String, String, Option<Taux>, Option<Taux>),
    mois: Mois,
    organisme: String,
    code: String,
    libelle: String,
    taux_sal: Option<Taux>,
    taux_pat: Option<Taux>,
    /// La somme des bases : aucune tant qu'aucune ligne n'en porte.
    base: Option<BaseDeCotisation>,
    part_sal: Montant,
    part_pat: Montant,
}

/// Ce qui est du a chaque organisme, rubrique par rubrique, chacune sous son nom d'aujourd'hui (`LigneEncaissee::nom`).
pub fn cotisations_par_organisme(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    let regroupement = match d.regroupement {
        Some(r @ (RegroupementDEtat::Organisme | RegroupementDEtat::Mois)) => r,
        autre => {
            let ecrit = match autre {
                Some(r) => r.as_str(),
                None => "",
            };
            return Err(socle::refus!("Regroupement inconnu pour les cotisations : « {} » (organisme ou mois).", ecrit));
        }
    };
    let par_mois = regroupement == RegroupementDEtat::Mois;
    let p = Periode::de(ctx, d, true)?;
    let mut avert: Vec<String> = Vec::new();
    let mut a_part: Vec<AvertissementSitue> = Vec::new();
    // L'organisme de chaque montant est celui que la DSN lui donne (`engagement::encaissements`), le meme que le journal
    // comptable credite ; son nom est celui de la DSN (`Organismes::nom`).
    // Des organismes qui ne se lisent pas ne ferment pas l'etat : il le dit, et ne ventile rien.
    let orgs = match mur::organismes(ctx) {
        Ok(o) => Some(o),
        // Une panne (le disque, un defaut du logiciel, une forme que le moteur ne porte pas) remonte avec sa classe.
        Err(e) if !e.dit_un_manque() => return Err(e),
        Err(e) => {
            avert.push(format!(concat!("Les organismes de la compagnie ne se lisent pas (", droit::page!(Organismes), ") : {} Aucune cotisation n'est ventilée."), socle::texte::avec_son_point(&e.phrase)));
            None
        }
    };
    let mut a_repartir = engagement::encaissements::ARepartirDeLaPeriode::default();
    let exoneres = engagement::taxe_apprentissage::MoisExoneresDeTaxe::nouveau(ctx);
    let mut lecture = Lecture::nouvelle(ctx, &d.departs, &d.porteurs);
    let mut cumul: Vec<Cumul> = Vec::new();
    let mut partagees: BTreeSet<String> = BTreeSet::new();
    let mut ajouter = |m: Mois, org: &str, code: &str, libelle: &str, base: Option<BaseDeCotisation>, ts: Option<Taux>, ms: Option<Montant>, tp: Option<Taux>, mp: Option<Montant>| -> R<()> {
        let cle = (par_mois.then_some(m), org.to_string(), code.to_string(), libelle.to_string(), ts, tp);
        let i = match cumul.iter().position(|c| c.cle == cle) {
            Some(i) => i,
            None => {
                cumul.push(Cumul {
                    cle,
                    mois: m,
                    organisme: org.to_string(),
                    code: code.to_string(),
                    libelle: libelle.to_string(),
                    taux_sal: ts,
                    taux_pat: tp,
                    base: None,
                    part_sal: Montant::ZERO,
                    part_pat: Montant::ZERO,
                });
                cumul.len() - 1
            }
        };
        let c = &mut cumul[i];
        if let Some(b) = base.filter(|b| !b.est_nulle()) {
            c.base = Some(match c.base {
                Some(deja) => deja.plus(b)?,
                None => b,
            });
        }
        // Une part que la ligne ne porte pas (la colonne qu'un bulletin importe laisse vide) n'ajoute rien.
        if let Some(ms) = ms.filter(|x| !x.est_nul()) {
            c.part_sal += ms;
        }
        if let Some(mp) = mp.filter(|x| !x.est_nul()) {
            c.part_pat += mp;
        }
        Ok(())
    };
    // CE QUE LES PIECES IMPORTEES NE VENTILENT PAS : une paie reprise de la seule DSN (ses lignes de cotisation sont sur
    // un bulletin qu'on n'a pas) ; une ligne dont rien ne dit l'organisme va sous « À répartir », dite par la meme phrase
    // que le journal comptable. Son organisme ne se devine pas (regle 1). Une paie dont la ventilation se refuse se dit,
    // et l'etat rend les autres.
    let mut sans_bulletin: BTreeSet<Mois> = BTreeSet::new();
    for m in p.mois.clone() {
        let Some(orgs) = &orgs else { break };
        if let engagement::taxe_apprentissage::TaxeDuMois::PasEtablie(a) = exoneres.taxe(m)? {
            a_part.push(AvertissementSitue::de_l_avis(&a));
        }
        for paie in lecture.paies(m)?.iter() {
            if paie.importee().is_some() && paie.cotisations().is_empty() {
                sans_bulletin.insert(m);
                continue;
            }
            // Chaque ligne va a l'organisme qui l'encaisse, chacune de ses parts au sien ; les lignes de ses rappels de
            // salaire suivent celles de la paie.
            let lignes = match paie.encaissements(ctx, orgs, &exoneres) {
                Ok(l) => l,
                // Une panne n'est pas le refus d'une paie : elle remonte avec sa classe.
                Err(e) if !e.dit_un_manque() => return Err(e),
                Err(e) => {
                    avert.push(format!("{}, {} : {}", libelle_mois(m), qui(paie.salarie())?, e.phrase));
                    continue;
                }
            };
            let rg_de_la_paie = paie.validee().and_then(|v| v.reduction_generale.as_ref());
            for enc_ligne in &lignes {
                let (c, nom_dit, parts) = (&enc_ligne.ligne, &enc_ligne.nom, &enc_ligne.parts);
                // Une ligne d'un bulletin importe que l'import n'a pas qualifiee n'a pas de code.
                let id = match &enc_ligne.cle {
                    Some(k) => k.as_str(),
                    None => "",
                };
                // La reduction generale d'une paie validee se ventile en ses parts, telles que la paie les a calculees :
                // leur somme est la ligne du bulletin.
                if let (CotisationDuMois::Calculee(l), Some(_)) = (c, rg_de_la_paie) {
                    if l.est(&droit::forme_bareme::REDUCTION_GENERALE) {
                        let reparti = parts.iter().filter_map(|e| e.employeur).fold(Montant::ZERO, |a, x| a + x);
                        let calculee = l.montant_pat.au_centime();
                        if reparti != calculee {
                            avert.push(format!(
                                "{}, {} : la réduction générale ({}) ne tombe pas sur la somme de ses parts ({}).",
                                libelle_mois(m),
                                qui(paie.salarie())?,
                                socle::grandeurs::ecrit::texte::dit(calculee),
                                socle::grandeurs::ecrit::texte::dit(reparti)
                            ));
                        }
                    }
                }
                for e in parts {
                    let nom = match &e.organisme {
                        Encaisseur::Organisme(o) => orgs.nom(o),
                        Encaisseur::ARepartir(a) => {
                            let du = [e.salarie, e.employeur].into_iter().flatten().fold(socle::grandeurs::Montant::ZERO, |s, x| s + x);
                            // Comme le journal : une part nulle n'est pas une ligne a repartir.
                            if !du.est_nul() {
                                a_repartir.ajouter(a, du);
                            }
                            "À répartir".to_string()
                        }
                    };
                    match &e.part {
                        // La ligne entiere : ses taux et sa base sont les siens. La part de ses composants qu'un
                        // organisme encaisse : son taux et sa base (base × taux tombe sur ce qu'il encaisse), et le
                        // taux salarial de la ligne pour celui qui en porte la part salariale.
                        None => {
                            if parts.len() > 1 && e.taux.is_some() {
                                partagees.insert(nom_dit.clone());
                            }
                            let base = match e.base {
                                Some(b) => Some(BaseDeCotisation::Montant(b)),
                                None => c.base().map(BaseDeCotisation::au_centime),
                            };
                            let taux_pat = match e.taux {
                                Some(t) => Some(t),
                                None => c.taux_employeur(),
                            };
                            let taux_sal = match e.taux {
                                None => c.taux_salarie(),
                                Some(_) => e.salarie.and(c.taux_salarie()),
                            };
                            ajouter(m, &nom, id, nom_dit, base, taux_sal, e.salarie, taux_pat, e.employeur)?
                        }
                        Some(quoi) => {
                            // Une part d'une ligne (pas celle de la reduction generale, qui a sa propre phrase).
                            if e.taux.is_some() {
                                partagees.insert(nom_dit.clone());
                            }
                            ajouter(m, &nom, id, &format!("{} — {}", nom_dit, quoi), e.base.map(BaseDeCotisation::Montant), None, e.salarie, e.taux, e.employeur)?
                        }
                    }
                }
            }
        }
    }
    let mois_dits = |s: &BTreeSet<Mois>| s.iter().map(|m| m.libelle(Graphie::Accentuee)).collect::<Vec<_>>().join(", ");
    if !sans_bulletin.is_empty() {
        avert.push(format!("Paies reprises de la seule DSN, sans leur bulletin, hors de l'état : {}.", mois_dits(&sans_bulletin)));
    }
    avert.extend(lecture.avertissements());
    avert.extend(a_repartir.phrases("reste « À répartir » dans cet état"));
    let mut lignes = Vec::new();
    for c in cumul {
        let mut l = Ligne::nouvelle();
        l.m(C::Mois, c.mois).t(C::Organisme, c.organisme).t(C::Code, c.code).t(C::Libelle, c.libelle).taux(C::TauxSal, c.taux_sal).taux(C::TauxPat, c.taux_pat);
        l.base(C::Base, c.base.filter(|b| !b.est_nulle()))
            .montant(C::PartSal, c.part_sal)
            .montant(C::PartPat, c.part_pat)
            .montant(C::Total, c.part_sal + c.part_pat);
        lignes.push(l);
    }
    let tri = |l: &Ligne| vec![l.texte(C::Code), l.texte(C::Libelle)];
    let mut t = Tableau::nouveau(EtatDExport::CotisationsParOrganisme, "Cotisations par organisme", p.libelle.clone());
    t.mois = p.mois.clone();
    t.sections = if par_mois {
        sections_de(lignes, |l| (l.mois(C::Mois), l.texte(C::Organisme)), |k| Ok(format!("{} — {}", section_du_mois(&k.0)?, k.1)), Some(&tri))?
    } else {
        sections_de(lignes, |l| l.texte(C::Organisme), |k| Ok(k.clone()), Some(&tri))?
    };
    // Par organisme, la section porte deja son nom : une colonne qui le repeterait ne dirait rien de plus.
    let mut cols = if par_mois { vec![C::Mois.colonne(), C::Organisme.colonne()] } else { Vec::new() };
    cols.extend([
        C::Libelle.titree("Cotisation"),
        C::Code.colonne(),
        // La base ne se totalise pas : deux assiettes differentes ne s'additionnent pas.
        C::Base.colonne(),
        C::TauxSal.colonne(),
        C::PartSal.colonne(),
        C::TauxPat.titree("Taux pat. %"),
        C::PartPat.colonne(),
        C::Total.colonne(),
    ]);
    t.colonnes = cols;
    t.sources = SourcesDeLEtat::de(detail!("Les lignes de cotisation des bulletins, chaque part à l'organisme que lui donne la DSN (« {} »), sous le nom qu'il y porte.", droit::page!(Organismes)))
        .et_de(detail!("Une base additionnée sur plusieurs bulletins est la somme de leurs assiettes, pas une assiette déclarée."));
    if !partagees.is_empty() {
        avert.push(format!(
            "Plusieurs organismes encaissent une même ligne du bulletin ({}) : elle figure sous chacun, pour sa part.",
            partagees.into_iter().map(|l| format!("« {} »", l)).collect::<Vec<_>>().join(", ")
        ));
    }
    t.avertissements = avert;
    t.a_completer = a_part;
    finir(ctx, &mut t, Some(&p), &format!("cotisations-par-organisme-{}", regroupement), d.format,d.ecrire)?;
    Ok(t)
}

// ===================================== 7. les versements aux organismes (bloc 20)

/// Ce que chaque mois de la periode verse et declare (`engagement::etats::verses_du_mois` : les paies ecrites ou
/// importees, et les ecarts que sa DSN porte), tous etablissements, et les paies qui ne se rangent pas
/// (`engagement::etats::PaieDeCote`, dites dans `avert`). Un mois sans paie est dit ; un mois dont les paies ne se
/// rangent pas encore n'en est pas un. L'etat repond tant qu'une paie existe, rangee ou non.
fn paies_des_mois(
    ctx: &Contexte, p: &Periode, avert: &mut Vec<String>, d: &Demande,
) -> R<(Vec<(Mois, Vec<engagement::etats::PaieDuMois>)>, Vec<engagement::etats::PaieDeCote>)> {
    let (mut out, mut sans, mut non_rangees) = (Vec::new(), Vec::new(), Vec::new());
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    for &m in &p.mois {
        let engagement::etats::VersesDuMois { paies, de_cote: a_dire } = engagement::etats::verses_du_mois(ctx, compagnie, m, &d.departs, &d.porteurs).map_err(socle::echec::Echec::refus_du_mois)?;
        avert.extend(a_dire.iter().map(engagement::etats::PaieDeCote::phrase));
        match (paies.is_empty(), a_dire.is_empty()) {
            (true, true) => sans.push(m.to_string()),
            (true, false) => {}
            (false, _) => out.push((m, paies)),
        }
        non_rangees.extend(a_dire);
    }
    if !sans.is_empty() {
        avert.push(format!("Aucune paie pour {} : ces mois ne sont pas dans l'état.", sans.join(", ")));
    }
    if out.is_empty() && non_rangees.is_empty() {
        return Err(socle::refus!("Aucune paie sur la période ({}) : il n'y a rien à lire.", p.libelle));
    }
    Ok((out, non_rangees))
}

/// La DSN d'un mois et d'un etablissement (`None` : le principal) : celle qui est partie, telle qu'elle est partie, ou
/// celle qui partirait, et si elle est partie. La fournit qui lit le journal des envois (`routes::gestes::depart::dsn_du_mois`).
pub type DsnDuMois<'a> = &'a dyn Fn(&Contexte, &engagement::variables::VariablesDeLaCompagnie, Mois, Option<&droit::fiche::Nic>) -> socle::echec::R<Option<(crate::dsn::Fabriquee, bool)>>;

/// LA DSN DE CHAQUE MOIS DE LA PERIODE, par etablissement (le principal d'abord) : celle qui est partie telle qu'elle est
/// partie, ou celle qui partirait (`dsn_du_mois`) : `(mois, nic, la DSN, partie)`. Un mois sans DSN est dit.
fn dsn_des_mois(ctx: &Contexte, p: &Periode, avert: &mut Vec<String>, dsn_du_mois: DsnDuMois) -> R<Vec<(Mois, droit::fiche::Nic, crate::dsn::Fabriquee, bool)>> {
    let (mut out, mut sans) = (Vec::new(), Vec::new());
    // UN MOIS REPRIS D'UN ANCIEN LOGICIEL n'a pas de DSN de ce logiciel : ses versements se composent sur les bases du
    // calcul de chaque paie (`engagement::calcul`, les bases globales : assiettes majorees de 15 et 10 %, plafonnees,
    // abattues), que ses bulletins n'impriment pas.
    let importes = p.importes();
    if !importes.is_empty() {
        let quand = if importes.len() == p.mois.len() { format!("Les paies {}", socle::texte::de(&p.libelle)) } else { format!("Les paies {}", socle::texte::de(&importes.iter().map(|m| m.libelle(Graphie::Accentuee)).collect::<Vec<_>>().join(", "))) };
        avert.push(format!(
            "{} sont reprises d'un ancien logiciel : leurs versements ne se composent pas ici. La DSN se compose sur les assiettes que ce logiciel calcule (majorées, plafonnées), et leurs bulletins ne les impriment pas.",
            quand
        ));
    }
    let principal = ctx.entreprise.nic_principal();
    // Un mois dont la DSN ne se fait pas (une case que la compagnie n'a pas dite) ne coupe pas l'etat : il est dit, les
    // autres mois se rendent ; une panne remonte.
    let mut a_dire: Vec<String> = Vec::new();
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    for &m in p.mois.iter().filter(|m| !importes.contains(m)) {
        let (mut une, mut refusee) = (false, false);
        for nic in ctx.entreprise.nics().map_err(|e| e.reclasser(Classe::Refuse))? {
            let etablissement = if Some(&nic) == principal { None } else { Some(&nic) };
            match dsn_du_mois(ctx, compagnie, m, etablissement) {
                Ok(Some((f, partie))) => {
                    out.push((m, nic, f, partie));
                    une = true;
                }
                Ok(None) => {}
                Err(e) if e.dit_un_manque() => {
                    a_dire.push(format!("La DSN {} ne se fait pas, et ce mois n'est pas dans l'état : {}", socle::texte::de(&m.libelle(Graphie::Accentuee)), e.phrase));
                    refusee = true;
                }
                Err(e) => return Err(e),
            }
        }
        if !une && !refusee {
            sans.push(m.to_string());
        }
    }
    let refusees = !a_dire.is_empty();
    avert.extend(a_dire);
    if !sans.is_empty() {
        avert.push(format!("Aucune DSN partie ni paie validée pour {} : ces mois ne sont pas dans l'état.", sans.join(", ")));
    }
    if out.is_empty() {
        // Seuls des mois repris, ou dont la DSN ne se fait pas : la raison qu'ils n'y sont pas est la reponse.
        if sans.is_empty() && refusees {
            return Err(refus(avert.join(" ")));
        }
        if sans.is_empty() {
            if let Some(repris) = avert.pop() {
                return Err(refus(repris));
            }
        }
        return Err(socle::refus!("Aucune DSN partie ni paie validée sur la période ({}) : il n'y a rien à lire.", p.libelle));
    }
    Ok(out)
}

/// Le nom de la DSN d'un mois dans un etat : partie, ou a deposer.
fn nom_de_la_dsn(m: Mois, partie: bool) -> String {
    format!("DSN {}{}", socle::texte::de(&m.libelle(Graphie::Accentuee)), if partie { "" } else { " (à déposer)" })
}

/// SIRET -> libelle, lu dans les organismes de la compagnie (`mur::organismes`).
fn libelles_organismes(ctx: &Contexte) -> R<Vec<(droit::organismes::IdentifiantDOrganisme, String)>> {
    let mut out: Vec<(droit::organismes::IdentifiantDOrganisme, String)> = Vec::new();
    for v in mur::organismes(ctx)?.versements() {
        match out.iter_mut().find(|(c, _)| *c == v.siret) {
            Some(x) => x.1 = v.libelle.clone(),
            None => out.push((v.siret.clone(), v.libelle.clone())),
        }
    }
    Ok(out)
}

/// Chaque versement que la DSN de chaque mois ordonne (bloc S21.G00.20), partie
/// ou a deposer (`dsn_des_mois`).
pub fn versements_organismes(ctx: &Contexte, d: &Demande, dsn_du_mois: DsnDuMois) -> R<Tableau> {
    let p = Periode::de(ctx, d, true)?;
    let mut avert = Vec::new();
    let noms = libelles_organismes(ctx)?;
    let mut lignes = Vec::new();
    for (m, _nic, f, partie) in dsn_des_mois(ctx, &p, &mut avert, dsn_du_mois)? {
        for o in &f.ordres {
            let organisme = match noms.iter().find(|(k, _)| *k == o.organisme).map(|(_, v)| v.clone()).filter(|v| !v.is_empty()) {
                Some(n) => n,
                None => o.organisme.to_string(),
            };
            let mut l = Ligne::nouvelle();
            l.m(C::Mois, m).t(C::Organisme, organisme).t(C::Identifiant, o.organisme.to_string()).ot(C::Reference, o.reference.clone());
            l.t(C::Du, o.periode.debut().jj_mm_aaaa()).t(C::Au, o.periode.fin().jj_mm_aaaa()).montant(C::Montant, o.montant);
            l.t(C::Mode, "prélèvement SEPA");
            l.ot(C::Date, o.date_paiement.map(|j| j.jj_mm_aaaa())).t(C::Fichier, nom_de_la_dsn(m, partie));
            lignes.push(l);
        }
    }
    if lignes.iter().any(|l| l.texte(C::Date).is_empty()) {
        avert.push("Un versement sans date de paiement est prélevé à l'échéance légale de l'organisme.".to_string());
    }
    let mut t = Tableau::nouveau(EtatDExport::VersementsOrganismes, "Versements aux organismes (DSN)", p.libelle.clone());
    t.mois = p.mois.clone();
    t.avertissements = avert;
    t.sections = sections_de(lignes, |l| l.mois(C::Mois), section_du_mois, None)?;
    t.colonnes = vec![
        C::Mois.colonne(),
        C::Organisme.colonne(),
        C::Identifiant.colonne(),
        C::Reference.colonne(),
        C::Du.colonne(),
        C::Au.colonne(),
        C::Montant.colonne(),
        C::Mode.colonne(),
        C::Date.titree("Date de paiement"),
        C::Fichier.titree("DSN"),
    ];
    t.sources = SourcesDeLEtat::de(detail!("Les versements que porte chaque DSN, partie (dans les versions qu'elle a emportées) ou à déposer.")).selon(&droit::avis::textes()?.versement_a_un_organisme);
    finir(ctx, &mut t, Some(&p), "versements-organismes", d.format,d.ecrire)?;
    Ok(t)
}

// ===================================== 8. le bordereau Urssaf (blocs 22 et 23)

/// Le bordereau Urssaf de chaque mois, CTP par CTP, tel que la DSN le porte, partie ou a deposer (`dsn_des_mois`), avec ceux des mois que ses corrections regularisent. Les taux ne sont
/// pas appliques ici : c'est l'Urssaf qui calcule depuis les assiettes, et un export ne calcule pas.
pub fn bordereau_urssaf(ctx: &Contexte, d: &Demande, dsn_du_mois: DsnDuMois) -> R<Tableau> {
    let p = Periode::de(ctx, d, true)?;
    let mut avert = Vec::new();
    let mut lignes = Vec::new();
    for (m, _nic, f, partie) in dsn_des_mois(ctx, &p, &mut avert, dsn_du_mois)? {
        for bordereau in f.bordereaux {
            let mut l = Ligne::nouvelle();
            l.m(C::Mois, m).t(C::Ctp, "").t(C::Libelle, format!("Total dû à l'Urssaf (bloc 22), {}", nom_de_la_dsn(m, partie)));
            l.t(C::Periode, format!("{} au {}", bordereau.periode.debut().jj_mm_aaaa(), bordereau.periode.fin().jj_mm_aaaa())).montant(C::Total, bordereau.total);
            lignes.push(l);
            for b in bordereau.lignes {
                let mut l = Ligne::nouvelle();
                // Le libelle, dans la table des CTP que lit le bordereau (`documents::bordereau`, sa seule lecture).
                l.m(C::Mois, m).t(C::Ctp, b.code.as_str()).ot(C::Libelle, documents::bordereau::libelle_du_ctp(&b.code)?);
                l.t(C::Qualifiant, match b.qualifiant {
                    // Les libelles de la norme (S21.G00.23.002, `bloc-S21.G00.23.txt` l. 35-36).
                    QualifiantDAssiette::AutreAssiette => "920 — autre assiette",
                    QualifiantDAssiette::AssiettePlafonnee => "921 — assiette plafonnée",
                });
                let taux_at = b.taux_at.map(documents::bordereau::TauxDeLaLigne::taux);
                l.taux(C::TauxAt, taux_at.map(|t| socle::grandeurs::decimales_ecrites(t, 2))).om(C::AssietteDeclaree, if b.montant.is_some() { None } else { b.assiette }).om(C::Montant, b.montant);
                lignes.push(l);
            }
        }
    }
    let mut t = Tableau::nouveau(EtatDExport::BordereauUrssaf, "Bordereau Urssaf (DSN)", p.libelle.clone());
    t.mois = p.mois.clone();
    t.avertissements = avert;
    t.sections = sections_de(lignes, |l| l.mois(C::Mois), section_du_mois, None)?;
    t.colonnes = vec![
        C::Mois.colonne(),
        C::Ctp.colonne(),
        C::Libelle.colonne(),
        C::Qualifiant.colonne(),
        C::TauxAt.colonne(),
        C::AssietteDeclaree.colonne(),
        C::Montant.titree("Montant forfaitaire"),
        C::Periode.colonne(),
        C::Total.colonne(),
    ];
    let textes = droit::avis::textes()?;
    t.sources = SourcesDeLEtat::de(detail!("Les cotisations que porte chaque DSN, partie (dans les versions qu'elle a emportées) ou à déposer."))
        .selon(&textes.cotisations_dues)
        .selon(&textes.codes_types_de_personnel);
    finir(ctx, &mut t, Some(&p), "bordereau-urssaf", d.format,d.ecrire)?;
    Ok(t)
}

// ================================================== le FCAP-SVP (3090, titre V)

fn refuse_un_mois(quoi: &str, d: &Demande) -> R<()> {
    if d.mois.is_some() {
        return Err(refus(quoi));
    }
    Ok(())
}

/// 0,1 % de la tranche A de l'annee, plancher 80 EUR, plafond 300 EUR, paye HORS
/// DSN en debut d'annee. La tranche A est la base 02 (S21.G00.78) de chaque paie du mois, ecrite ou importee
/// (`dsn::base_declaree`) ; une annee que le logiciel ne tient pas depuis janvier se dit partielle.
pub fn fcap_svp(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    refuse_un_mois("Le FCAP-SVP est une contribution annuelle : il se demande pour une année, ou pour toutes les années.", d)?;
    let idcc = idcc_de(ctx)?;
    let Some(fp) = droit::bareme::prevoyance::financement(&idcc).map_err(|e| e.reclasser(Classe::Refuse))? else {
        return Err(socle::refus!(
            "Le FCAP-SVP est la contribution de la convention 3090 ; la fiche Employeur dit IDCC {}. Il n'y a rien à calculer.",
            idcc
        ));
    };
    let p = Periode::nouvelle(ctx, d, None, d.annee, d.toutes, true)?;
    let mut avert = Vec::new();
    let (taux, plancher, plafond) = (fp.taux, fp.plancher, fp.plafond);
    let mut par_an: Vec<(Annee, usize, Montant)> = Vec::new();
    let exoneres = engagement::taxe_apprentissage::MoisExoneresDeTaxe::nouveau(ctx);
    let orgs = mur::organismes(ctx).map_err(|e| e.reclasser(Classe::Refuse))?;
    let (des_mois, non_rangees) = paies_des_mois(ctx, &p, &mut avert, d)?;
    // UNE ANNEE DONT UNE PAIE EST MISE DE COTE (`engagement::etats::PaieDeCote`, dite dans `avert`) : sa tranche A ne se
    // somme pas sans elle ; sa contribution ne se calcule pas, et se dit. Les autres annees se calculent.
    let incompletes: BTreeSet<Annee> = non_rangees.iter().map(|a| a.mois.annee()).collect();
    for an in &incompletes {
        avert.push(format!("{} : une paie de cette année n'est pas comptée (dite plus haut) : sa tranche A ne se somme pas sans elle, sa contribution ne se calcule pas.", an));
    }
    for (m, paies) in des_mois.into_iter().filter(|(m, _)| !incompletes.contains(&m.annee())) {
        // La tranche A : la base 02 (« assiette brute plafonnee ») de chaque paie (`dsn::base_declaree`).
        let mut ta = Montant::ZERO;
        // La compagnie du mois : l'etablissement de chaque paie et son bareme (`dsn::bar_du`) lisent la meme fiche.
        let ctx_m = ctx.du_mois(m).map_err(|e| e.reclasser(Classe::Refuse))?;
        for q in &paies {
            // Le bareme de la periode de la paie : celui du mois, ou, d'un ecart que la DSN du mois porte, celui de son
            // mois d'origine (le plafond de la tranche A est celui de la paie, pas du mois qui porte l'ecart).
            let periode = match q.ecart() {
                Some(x) => x.mois_origine,
                None => m,
            };
            let ctx_d_origine;
            let ctx_p = if periode == m {
                &ctx_m
            } else {
                ctx_d_origine = ctx.du_mois(periode).map_err(|e| e.reclasser(Classe::Refuse))?;
                &ctx_d_origine
            };
            let nic = droit::bareme::etablissement_de(&ctx_p.entreprise, q.salarie()).map_err(|e| e.reclasser(Classe::Refuse))?;
            let bar = crate::dsn::bar_du(ctx_p, &orgs, &nic, periode, &exoneres).map_err(|e| e.reclasser(Classe::Refuse))?;
            let plafonnee = droit::base_assujettie::BaseAssujettie::BrutePlafonnee;
            match q {
                engagement::etats::PaieDuMois::Validee(v) => {
                    for e in v.elementaires() {
                        ta += crate::dsn::base_declaree(e, &bar, plafonnee).map_err(|e| e.reclasser(Classe::Refuse))?;
                    }
                }
                engagement::etats::PaieDuMois::Importee(i) => {
                    let Some(base) = crate::dsn::base_declaree_importee(i, &bar, plafonnee).map_err(|e| e.reclasser(Classe::Refuse))? else {
                        return Err(socle::refus!(
                            "{}, {} : les pièces importées ne disent pas son assiette brute plafonnée ; la tranche A de l'année ne se calcule pas sans elle.",
                            qui(q.salarie())?,
                            libelle_mois(m)
                        ));
                    };
                    ta += base;
                }
                // Un ecart : la base de la paie que la DSN declare, moins celle de la precedente, toutes deux au bareme de
                // leur mois d'origine ; la difference compte dans le mois porteur.
                engagement::etats::PaieDuMois::Ecart(x) => {
                    for e in x.apres.elementaires() {
                        ta += crate::dsn::base_declaree(e, &bar, plafonnee).map_err(|e| e.reclasser(Classe::Refuse))?;
                    }
                    for e in x.avant.elementaires() {
                        ta -= crate::dsn::base_declaree(e, &bar, plafonnee).map_err(|e| e.reclasser(Classe::Refuse))?;
                    }
                }
            }
        }
        let an = m.annee();
        match par_an.iter_mut().find(|(a, _, _)| *a == an) {
            Some(x) => {
                x.1 += 1;
                x.2 += ta;
            }
            None => par_an.push((an, 1, Montant::ZERO + ta)),
        }
    }
    par_an.sort_by(|a, b| a.0.cmp(&b.0));
    let mut lignes = Vec::new();
    for (an, mois, tranche_a) in par_an {
        let calcule = tranche_a.fois_taux(taux).au_centime();
        let du = plus_grand(plancher, plus_petit(plafond, calcule));
        let regle = if du == plancher && calcule < plancher {
            "plancher"
        } else if du == plafond && calcule > plafond {
            "plafond"
        } else {
            "0,1 % de la tranche A"
        };
        // UNE ANNEE QUE LE LOGICIEL NE TIENT PAS EN ENTIER : la compagnie n'y a de paies (ecrites ou importees) qu'a
        // partir d'un mois apres janvier ; les mois d'avant manquent, la tranche A et la contribution sont partielles.
        let premier = p.dispo.keys().next().copied().filter(|m| m.annee() == an);
        let regle = if let Some(premier) = premier.filter(|m| m.numero() > 1) {
            let titre = |m: socle::mois::Mois| m.libelle(socle::mois::Graphie::Accentuee);
            let (janvier, avant) = (premier.annee().janvier(), premier.precedent());
            let manquent = if avant == janvier { titre(avant) } else { format!("{} à {}", titre(janvier), titre(avant)) };
            avert.push(format!(
                "{} est partielle : le logiciel n'a de paies qu'à partir de {} ; {} manquent. La tranche A et la contribution de {} sont celles des mois lus, pas de l'année.",
                an,
                titre(premier),
                manquent,
                an
            ));
            format!("{} ; année partielle", regle)
        } else {
            regle.to_string()
        };
        let mut l = Ligne::nouvelle();
        l.t(C::Annee, an.to_string()).compte(C::NombreDeMois, mois).montant(C::TrancheA, tranche_a).taux(C::Taux, Some(taux)).montant(C::Calcule, calcule).montant(C::ContributionDue, du).t(C::Regle, regle);
        l.t(C::APayer, format!("début {} (inférence : le texte ne dit pas l'année de masse)", an.suivante()?));
        lignes.push(l);
    }
    avert.push("Le FCAP-SVP se paie hors DSN, au FCAP-SVP (ou à l'organisme à qui il délègue la collecte), en début d'année civile. Que la tranche A soit celle de l'année écoulée est une inférence, à confirmer sur un appel du FCAP-SVP.".to_string());
    let mut t = Tableau::nouveau(EtatDExport::FcapSvp, "FCAP-SVP — financement du paritarisme (IDCC 3090)", p.libelle.clone());
    t.mois = p.mois.clone();
    t.avertissements = avert;
    t.avec_total = false;
    t.sections = vec![Section::nouvelle("", lignes)];
    t.colonnes = vec![
        C::Annee.colonne(),
        C::NombreDeMois.titree("Mois lus"),
        C::TrancheA.colonne(),
        C::Taux.colonne(),
        C::Calcule.colonne(),
        C::ContributionDue.colonne(),
        C::Regle.colonne(),
        C::APayer.colonne(),
    ];
    t.sources = SourcesDeLEtat::de(detail!("La tranche A est l'assiette brute plafonnée que la DSN déclare de chaque paie, écrite ou importée."))
        .selon(droit::avis::texte_de(&fp.source, &droit::bareme::prevoyance::CATALOGUE, "financement_paritarisme")?);
    finir(ctx, &mut t, Some(&p), "fcap-svp", d.format,d.ecrire)?;
    Ok(t)
}

// ================================================================ l'Afdas

/// Ce que la production audiovisuelle (2642) paie une fois l'an a l'Afdas, hors DSN,
/// avant le 28 fevrier. La production cinematographique (3097) paie les memes, aux memes taux ; les espaces de
/// loisirs (1790) la formation conventionnelle de leurs permanents. La masse se lit dans le livre de paie,
/// bulletin par bulletin, avec la nature du contrat : un CDDU est un intermittent.
pub fn afdas_2642(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    refuse_un_mois("Les contributions Afdas de la 2642 sont annuelles : elles se demandent pour une année, ou pour toutes.", d)?;
    let idcc = idcc_de(ctx)?;
    let branche = if idcc == IDCC_2642 {
        "la production audiovisuelle (IDCC 2642)"
    } else if idcc == IDCC_3097 {
        "la production cinématographique (IDCC 3097)"
    } else if idcc == IDCC_1790 {
        "les espaces de loisirs, d'attractions et culturels (IDCC 1790)"
    } else {
        return Err(socle::refus!(
            "Les contributions Afdas de cet état sont celles de la production audiovisuelle (IDCC 2642), de la production cinématographique (IDCC 3097) et des espaces de loisirs (IDCC 1790) ; la fiche Employeur dit IDCC {}.",
            idcc
        ));
    };
    let p = Periode::de(ctx, d, true)?;
    let mut avert = Vec::new();
    // Un permanent est une nature MENSUELLE du catalogue des contrats.
    let mensuelles: Vec<String> = droit::natures::natures().map_err(|e| e.reclasser(Classe::Refuse))?.iter().filter(|n| n.mensuelle()).map(|n| n.libelle.clone()).collect();
    let livre = lignes_livre(ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), &p, &mut avert, d)?;
    // La masse de chaque annee ou un bulletin dit son brut, et celle de ses permanents.
    let mut par_an = cumuls_par(&livre, |l| l.brut.map(|_| l.mois.annee()));
    par_an.sort_by(|a, b| a.0.cmp(&b.0));
    let des_permanents = cumuls_par(livre.iter().filter(|l| mensuelles.contains(&l.libelle_nature)), |l| l.brut.map(|_| l.mois.annee()));
    let mut lignes = Vec::new();
    // Les textes qui fondent les taux de chaque annee, ceux de la donnee qui les porte.
    let mut fondements: Vec<Selon> = Vec::new();
    for (an, c) in par_an {
        let (masse, masse_permanents) = (c.brut.montant, cumul_de(&des_permanents, &an).brut.montant);
        let hb = match hors_bulletin(an, &idcc)? {
            Ok(hb) => hb,
            Err(sans_valeur) => {
                lignes.push(ligne_sans_valeur(an, masse, sans_valeur));
                continue;
            }
        };
        let Some(hb) = hb else {
            return Err(socle::echec::cle(socle::mots!("Le barème {} ne porte pas les contributions Afdas de la {}.", an, idcc), &format!("par_convention.{}.hors_bulletin", idcc))
                .reclasser(Classe::Refuse));
        };
        let mut cpnef = Montant::ZERO;
        if let Some(c) = &hb.cpnef_dialogue_social {
            fondements.push(droit::avis::texte_de(&c.source, &droit::contexte::BAREME, "cpnef_dialogue_social")?.into());
            let brut_cpnef = masse.fois_taux(c.taux).au_centime();
            // Le socle livre (`hors_bulletin`) qui ne porte pas sa borne : un defaut du logiciel, rien que la compagnie dise.
            let borne = |b: Option<Montant>, cle: &str| b.ok_or_else(|| socle::fichiers::absent(cle).reclasser(Classe::DefautDuLogiciel));
            cpnef = plus_grand(borne(c.plancher, "plancher")?, plus_petit(borne(c.plafond, "plafond")?, brut_cpnef));
        }
        let permanente = hb
            .contribution_conventionnelle_permanents
            .as_ref()
            .ok_or_else(|| socle::fichiers::absent("contribution_conventionnelle_permanents").reclasser(Classe::DefautDuLogiciel))?;
        fondements.push(droit::avis::texte_de(&permanente.source, &droit::contexte::BAREME, "contribution_conventionnelle_permanents")?.into());
        let tranches = &permanente.par_effectif;
        // LE TAUX DES PERMANENTS SE LIT A L'EFFECTIF DE L'ANNEE (`EffectifsParAnnee::valeur`). UN EFFECTIF INCONNU COMPTE
        // SOUS LE SEUIL (Léandre, 20/12/2026 : « Je voulais que l'on suppose de base moins de 11 », « Pour justement éviter
        // de bloquer ») : la premiere tranche. Sans masse de permanents, il n'y a rien a calculer.
        let tranche = |eff: Option<socle::grandeurs::Effectif>| {
            tranches
                .iter()
                .find(|x| eff.is_none_or(|e| x.jusqu_a.is_none_or(|j| e <= j)))
                .ok_or_else(|| socle::echec::cle(socle::du_logiciel!("Le barème de l'année est incomplet."), "tranches").reclasser(Classe::DefautDuLogiciel))
                .map(|x| x.taux)
        };
        let taux_p = match masse_permanents.est_nul() {
            true => None,
            false => Some(tranche(ctx.effectif()?.valeur(an))?),
        };
        let permanents = match taux_p {
            Some(t) => masse_permanents.fois_taux(t).au_centime(),
            None => Montant::ZERO,
        };
        let mut l = Ligne::nouvelle();
        l.t(C::Annee, an.to_string())
            .montant(C::Masse, masse)
            .montant(C::MassePermanents, masse_permanents)
            .montant(C::Cpnef, cpnef)
            .taux(C::TauxPermanents, taux_p)
            .montant(C::Permanents, permanents);
        l.montant(C::TotalHt, cpnef + permanents);
        l.t(C::APayer, format!("avant le 28/02/{}, à l'Afdas (Globaldec')", an.suivante()?));
        lignes.push(l);
    }
    if idcc == IDCC_1790 {
        avert.push("Montants hors taxes : l'Afdas facture la TVA en plus. Le taux : 0,35 % sous 11 salariés, 0,30 % à partir de 11, sur les salaires des CDI et des CDD.".to_string());
    } else {
        avert.push("Montants hors taxes : l'Afdas facture la TVA en plus. Le taux du dialogue social est celui de l'Afdas, qui le collecte (0,004 %, de 15 à 2 000 € HT) ; Audiens annonce l'inverse : à confirmer sur le premier appel de l'Afdas.".to_string());
    }
    avert.push("La contribution conventionnelle des intermittents (0,10 % et un forfait) n'est pas ici : elle est traitée comme sous la 3090.".to_string());
    let mut t = Tableau::nouveau(EtatDExport::Afdas2642, format!("Contributions Afdas de {}", branche), p.libelle.clone());
    t.mois = p.mois.clone();
    t.avertissements = avert;
    t.avec_total = false;
    t.sections = vec![Section::nouvelle("", lignes)];
    let mut cols = vec![C::Annee.colonne(), C::Masse.colonne()];
    if idcc != IDCC_1790 {
        cols.push(C::Cpnef.colonne());
    }
    cols.extend([
        C::MassePermanents.colonne(),
        C::TauxPermanents.colonne(),
        C::Permanents.colonne(),
        C::TotalHt.colonne(),
        C::APayer.colonne(),
    ]);
    t.colonnes = cols;
    t.sources = fondements.into_iter().fold(SourcesDeLEtat::de(detail!("La masse salariale est celle du livre de paie, bulletin par bulletin.")), SourcesDeLEtat::selon);
    finir(ctx, &mut t, Some(&p), "afdas-2642", d.format,d.ecrire)?;
    Ok(t)
}

// ===================================================== le paritarisme de branche

/// Le financement du paritarisme d'une branche qui le collecte une fois
/// l'an, hors DSN, sur la masse salariale de l'annee ecoulee (3252, 3241, et toute couche qui porte
/// `hors_bulletin.financement_paritarisme`). La masse se lit dans le livre de paie.
pub fn paritarisme_branche(ctx: &Contexte, d: &Demande) -> R<Tableau> {
    refuse_un_mois("Le paritarisme de branche est annuel : il se demande pour une année, ou pour toutes.", d)?;
    let idcc = idcc_de(ctx)?;
    let p = Periode::de(ctx, d, true)?;
    let mut avert: Vec<String> = Vec::new();
    // La masse de chaque annee ou un bulletin dit son brut : la somme de ses bruts.
    let livre = lignes_livre(ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), &p, &mut avert, d)?;
    let mut par_an = cumuls_par(&livre, |l| l.brut.map(|_| l.mois.annee()));
    par_an.sort_by(|a, b| a.0.cmp(&b.0));
    let mut lignes = Vec::new();
    let mut fondements: Vec<Selon> = Vec::new();
    for (an, c) in par_an {
        let masse = c.brut.montant;
        let f = match hors_bulletin(an, &idcc)? {
            Ok(hb) => hb.and_then(|h| h.financement_paritarisme),
            Err(sans_valeur) => {
                lignes.push(ligne_sans_valeur(an, masse, sans_valeur));
                continue;
            }
        };
        let Some(f) = f else {
            return Err(socle::echec::cle(
                socle::mots!("La convention {} n'a pas de paritarisme annuel hors DSN dans le barème {}.", idcc, an),
                &format!("par_convention.{}.hors_bulletin.financement_paritarisme", idcc),
            )
            .reclasser(Classe::Refuse));
        };
        fondements.push(droit::avis::texte_de(&f.source, &droit::contexte::BAREME, "financement_paritarisme")?.into());
        let taux = f.taux;
        let mut m = masse.fois_taux(taux).au_centime();
        if let Some(pl) = f.plancher {
            m = plus_grand(m, pl);
        }
        if let Some(pl) = f.plafond {
            m = plus_petit(m, pl);
        }
        // A qui payer, si la couche le dit.
        let a_payer: String = std::iter::once(format!("en {}", an.suivante()?))
            .chain(f.collecteur.iter().filter(|c| !c.is_empty()).map(|c| format!(", à {}", c)))
            .collect();
        if let Some(a) = f.avertissement.clone().filter(|a| !a.is_empty()) {
            if !avert.contains(&a) {
                avert.push(a);
            }
        }
        let mut l = Ligne::nouvelle();
        l.t(C::Annee, an.to_string()).montant(C::Masse, masse).taux(C::Taux, Some(taux)).montant(C::Montant, m).t(C::APayer, a_payer);
        lignes.push(l);
    }
    avert.push("Assiette : le brut du livre de paie, tous salariés. Le texte parle de masse salariale ou de masse déclarée en retraite complémentaire : pour une compagnie du spectacle, c'est le même brut.".to_string());
    let mut t = Tableau::nouveau(EtatDExport::ParitarismeBranche, format!("Financement du paritarisme de la convention {}", idcc), p.libelle.clone());
    t.mois = p.mois.clone();
    t.avertissements = avert;
    t.avec_total = false;
    t.sections = vec![Section::nouvelle("", lignes)];
    t.colonnes = vec![C::Annee.titree("Année de la masse"), C::Masse.colonne(), C::Taux.colonne(), C::Montant.titree("Contribution"), C::APayer.colonne()];
    t.sources = fondements.into_iter().fold(SourcesDeLEtat::de(detail!("La masse salariale est celle du livre de paie, bulletin par bulletin.")), SourcesDeLEtat::selon);
    finir(ctx, &mut t, Some(&p), "paritarisme-branche", d.format,d.ecrire)?;
    Ok(t)
}
