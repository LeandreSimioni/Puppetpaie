//! Les ecritures comptables d'un mois : le journal de paie en ecritures (`ecritures_du_mois`, le plan comptable livre
//! recouvert par `config/plan-comptable.json`) et leur CSV (`Compta_AAAA.csv`) : point-virgule, virgule decimale,
//! UTF-8 avec BOM, fins de ligne CRLF. Tout part de ce que le mois verse et declare (`engagement::etats::verses_du_mois` : les paies ecrites ou
//! importees, et les ecarts que sa DSN porte).

use droit::fiche::Lue as _;
use std::collections::BTreeMap;

use droit::catalogue::{self, HorsAssiette};
use droit::contexte::Contexte;
use engagement::ecarts::RegroupementDeComparaison;
use engagement::encaissements::Encaisseur;
use engagement::etats::RemunerationDuMois;
use socle::echec::{erreur, Classe, Echec, R};
use socle::mois::Mois;
use socle::grandeurs::ecrit::texte;
use socle::grandeurs::Montant;

use crate::plan_comptable::{compte_du_salarie, Plan, Refus};

fn refus(m: String) -> Echec {
    erreur(Classe::Refuse, m)
}

/// Un compte qui manque au plan comptable de la compagnie : le fichier et la cle a remplir vont a part.
fn manque_au_plan(m: String, cle: String) -> Echec {
    socle::echec::refus_avec(m, socle::echec::Lieu { fichier: Some(crate::plan_comptable::PLAN_COMPTABLE), cle: Some(cle), ..Default::default() })
        .reclasser(Classe::Refuse)
}

droit::cle_opaque! {
    /// LE CODE D'UN JOURNAL COMPTABLE (`journal` du plan comptable : « OD ») : celui de chaque ligne d'ecriture. Sa largeur
    /// et ses lettres, chaque logiciel du comptable les borne a l'ecriture (`plan_comptable::controler_plan`).
    pub struct CodeJournal, "code journal";
}

droit::cle_opaque! {
    /// LE NUMERO D'UN COMPTE du plan comptable (« 641100 », un sous-compte individuel « 421001 ») : ceux du brut, du net,
    /// des frais, du prelevement a la source, des retenues, des lignes, des tiers et de la provision de conges, celui de
    /// chaque ligne d'ecriture. Sa largeur et ses chiffres, chaque logiciel du comptable les borne a l'ecriture.
    pub struct NumeroDeCompte, "numéro de compte";
}

droit::cle_opaque! {
    /// LE POSTE ANALYTIQUE d'Oxygene (`poste_analytique` du plan comptable, la zone CODAGE) : celui des lignes ventilees,
    /// que seule la compagnie dit.
    pub struct PosteAnalytique, "poste analytique";
}

/// Une ligne du journal de paie : date, journal, compte, libelle, debit, credit, analytique, auxiliaire.
pub struct Ecriture {
    pub journal: CodeJournal,
    pub date: socle::date::Jour,
    pub compte: NumeroDeCompte,
    pub libelle: String,
    pub debit: Montant,
    pub credit: Montant,
    /// Le spectacle (le brut, les frais) ou le salarie (le net, une retenue) que la ligne porte ; aucun pour une charge,
    /// un tiers ou le prelevement a la source.
    pub analytique: Option<String>,
    pub mois: Mois,
    /// Le sous-compte individuel du salarie, quand le plan en tient un (`net.par_salarie`).
    pub auxiliaire: Option<NumeroDeCompte>,
    /// Le libelle du sous-compte : le salarie.
    pub auxiliaire_libelle: Option<String>,
}

impl Ecriture {
    /// Sa piece, celle de son mois : une ecriture (une piece) par mois (« PAIE-AAAA-MM »).
    pub fn piece(&self) -> String {
        format!("PAIE-{}", self.mois)
    }
}

/// La date de l'ecriture d'un mois (son dernier jour) et son libelle (« Decembre 2026 »).
fn date_et_libelle(mois: Mois) -> (socle::date::Jour, String) {
    (mois.dernier_jour(), mois.libelle(socle::mois::Graphie::Titre))
}

/// Une ecriture pour le mois, depuis les paies validees.
/// Le brut par spectacle, la charge patronale par ligne de bulletin et, a l'organisme qui l'encaisse, ce qu'elle doit
/// (`engagement::encaissements` : chaque part d'une ligne a son organisme), le prelevement a la source retenu
/// (une dette envers l'Etat, au compte `pas` du plan), le net par salarie -- le net PAYE, apres l'impot, celui du
/// bulletin. On ne devine pas un compte : une paie dont une ligne manque au plan, ou dont les ecritures ne se font pas
/// pour une autre raison (un montant que ses pieces taisent), reste hors du journal, et le journal s'equilibre sans
/// elle : le mois rassemble et ne refuse jamais en bloc (`atelier/AGENTS.md`), comme l'etat des organismes. Rend aussi
/// ce qu'elle ne porte pas : une phrase par paie mise de cote (`engagement::etats::PaieDeCote`), par paie restee hors
/// du journal, et par montant au compte d'attente, que l'export dit sans refuser le reste.
///
/// CE QUE LE MOIS VERSE ET DECLARE (`engagement::etats::verses_du_mois`) : un mois deja declare garde ses ecritures ; un
/// ecart que la DSN de ce mois porte d'un mois d'avant (`engagement::etats::EcartDeclare`) s'ecrit dans ce mois, a part,
/// chacune de ses lignes nommant son mois d'origine et son salarie (« écart — septembre 2026, MARCHETOT ») : la
/// difference de ses charges, de ses cotisations, de son prelevement et de son net. Un ecart qui est un trop-verse
/// (`engagement::etats::EcartDeclare::indu`) ne se paie pas a rebours : son net est une creance sur le salarie, au debit du compte `a_recuperer` du
/// plan (`Plan::a_recuperer`).
pub fn ecritures_du_mois(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, mois: Mois, plan: &Plan, departs: &engagement::departs::Departs, porteurs: &engagement::etats::PorteursDesCorrections) -> R<(Vec<Ecriture>, Vec<String>)> {
    let engagement::etats::VersesDuMois { paies, de_cote: a_dire } = engagement::etats::verses_du_mois(ctx, compagnie, mois, departs, porteurs).map_err(socle::echec::Echec::refus_du_mois)?;
    let (_, lib_mois) = date_et_libelle(mois);
    // LE PRELEVEMENT A LA SOURCE : celui du bulletin (`prelevement::des_paies`, la meme lecture, la meme position), retenu sur
    // le net et du a la DGFiP (compte 4421 « Prelevements a la source (Impot sur le revenu) » du plan
    // comptable general, atelier/reference/sources/plan-comptable-general/LISEZ-MOI.md), tel que la paie le porte. Le PAS d'un
    // mois declare est celui que la DSN du mois a declare (`engagement::etats::verses_du_mois` le porte sur sa paie), lu
    // et non recalcule au taux du jour (CGI art. 1671 : `prelevement::du_mois`) ; celui d'un ecart, celui que la DSN qui
    // le porte declare.
    let pas_des_paies = crate::prelevement::du_mois(&paies).map_err(socle::echec::Echec::refus_du_mois)?;
    // L'ORGANISME DE CHAQUE MONTANT : celui que la DSN lui donne (`engagement::encaissements`). Ce dont rien ne dit
    // l'organisme, et ce qu'encaisse un organisme sans compte de tiers, va au compte d'attente (`Plan::a_repartir`), et
    // se dit.
    let orgs = mur::organismes(ctx).map_err(socle::echec::Echec::refus_du_mois)?;
    let mut a_repartir: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut out: Vec<Ecriture> = Vec::new();
    // Les paies du mois ensemble, puis chaque ecart a part, avec ce que ses lignes disent de lui.
    let mut groupes: Vec<(Option<String>, Vec<(&engagement::etats::PaieDuMois, &Option<crate::prelevement::Prelevement>)>)> = vec![(None, Vec::new())];
    for (p, pas) in paies.iter().zip(&pas_des_paies) {
        match p.ecart() {
            None => groupes[0].1.push((p, pas)),
            Some(e) => groupes.push((
                Some(format!("écart — {}, {}", e.mois_origine.libelle(socle::mois::Graphie::Accentuee), crate::tableaux_export::qui(p.salarie())?)),
                vec![(p, pas)],
            )),
        }
    }
    // Les paies dont les ecritures ne se font pas : chacune reste hors du journal, dite par sa phrase.
    let mut dehors: Vec<String> = Vec::new();
    for (etiquette, membres) in &groupes {
        ecritures_du_groupe(ctx, plan, mois, etiquette.as_deref(), &lib_mois, membres, &orgs, &mut a_repartir, &mut dehors, &mut out)?;
    }
    // L'ecriture du mois s'equilibre : chaque paie qui y entre s'equilibre seule (`de_la_paie`), et ses montants, au
    // centime, s'y ajoutent sans arrondi.
    Ok((out, a_dire.iter().map(engagement::etats::PaieDeCote::phrase).chain(dehors).chain(a_repartir).collect()))
}

/// LES LIGNES D'UN GROUPE DE PAIES DU MOIS `mois` (ses paies ensemble, ou un ecart `etiquette`), chacune nommee par le
/// mois `lib_mois`, ou par l'ecart : `ecritures_du_mois`. Le net d'un ecart qui est un trop-verse (`EcartDeclare::indu`)
/// est a recuperer sur le salarie. Une paie dont les ecritures ne se font pas reste hors du groupe, dite dans `dehors` ;
/// seul un defaut du disque remonte, comme dans l'etat des organismes.
#[allow(clippy::too_many_arguments)]
fn ecritures_du_groupe(
    ctx: &Contexte,
    plan: &Plan,
    mois: Mois,
    etiquette: Option<&str>,
    lib_mois: &str,
    membres: &[(&engagement::etats::PaieDuMois, &Option<crate::prelevement::Prelevement>)],
    orgs: &droit::organismes::Organismes,
    a_repartir: &mut std::collections::BTreeSet<String>,
    dehors: &mut Vec<String>,
    out: &mut Vec<Ecriture>,
) -> R<()> {
    let (date, _) = date_et_libelle(mois);
    let jrn = plan.journal.clone();
    let zero = Montant::ZERO;
    // Chaque ligne dit son mois, ou l'ecart qu'elle porte.
    let nomme = match etiquette {
        Some(e) => e,
        None => lib_mois,
    };
    let mut cumuls = Cumuls::vide();
    for &(p, pas) in membres {
        let qui = crate::tableaux_export::qui(p.salarie())?;
        match de_la_paie(ctx, plan, p, pas, orgs, &qui) {
            Ok(c) => cumuls.fondre(c),
            Err(e) if e.vient_du_disque() => return Err(e),
            Err(e) => dehors.push(match etiquette {
                Some(ecart) => format!("{} : {} Ses écritures restent hors du journal.", ecart, e.phrase),
                None => format!("{}, {} : {} Ses écritures restent hors du journal.", lib_mois, qui, e.phrase),
            }),
        }
    }
    let Cumuls {
        brut_par_spectacle,
        net_par_salarie,
        compte_de,
        frais_par_spectacle,
        avantages_par_spectacle,
        charge,
        tiers,
        pas_du_mois,
        indus,
        retenues,
        a_repartir: a_repartir_du_groupe,
    } = cumuls;
    a_repartir.extend(a_repartir_du_groupe);
    let mut ligne = |compte: &NumeroDeCompte, libelle: &str, debit: Montant, credit: Montant, analytique: Option<&str>, auxiliaire: Option<&NumeroDeCompte>| {
        if debit.est_nul() && credit.est_nul() {
            return;
        }
        // Un montant negatif change de colonne plutot que de signe : un logiciel de compta n'aime pas un debit negatif.
        let (mut debit, mut credit) = (debit, credit);
        if debit < zero {
            credit = -debit;
            debit = zero;
        }
        if credit < zero {
            debit = -credit;
            credit = zero;
        }
        out.push(Ecriture {
            journal: jrn.clone(),
            date,
            compte: compte.clone(),
            libelle: format!("{} -- {}", libelle, nomme),
            debit: debit.au_centime(),
            credit: credit.au_centime(),
            analytique: analytique.map(str::to_string),
            mois,
            auxiliaire: auxiliaire.cloned(),
            auxiliaire_libelle: auxiliaire.and(analytique).map(str::to_string),
        });
    };
    for (titre, m) in &brut_par_spectacle {
        ligne(&plan.brut.compte, &plan.brut.libelle, *m, zero, Some(titre), None);
    }
    for (titre, m) in &frais_par_spectacle {
        ligne(&plan.frais.compte, &plan.frais.libelle, *m, zero, Some(titre), None);
    }
    // Au credit : la valeur fournie en nature, que le brut porte et que le net ne paie pas.
    for (titre, m) in &avantages_par_spectacle {
        ligne(&plan.avantages_en_nature.compte, &plan.avantages_en_nature.libelle, zero, *m, Some(titre), None);
    }
    // Les charges dans l'ordre du plan (un compte, un libelle), puis les tiers.
    for ((c, lib), m) in &charge {
        ligne(c, lib, *m, zero, None, None);
    }
    for (c, m) in &tiers {
        let nom = plan.nom_du_compte_d_organismes(c).ok_or_else(|| socle::fichiers::manque(c.as_str()))?;
        ligne(c, &nom, zero, *m, None, None);
    }
    // Au credit, une ligne pour le mois : la dette envers la DGFiP, qui la preleve sur la declaration du mois.
    if !pas_du_mois.est_nul() {
        ligne(&plan.pas.compte, &plan.pas.libelle, zero, pas_du_mois, None, None);
    }
    // Une retenue est negative sur le bulletin : elle passe au credit (un acompte retenu solde l'avance).
    for ((c, lib, qui), m) in &retenues {
        ligne(c, lib, *m, zero, Some(qui), None);
    }
    for (qui, m) in &net_par_salarie {
        // Le trop-verse d'un ecart ne se paie pas a rebours : il est a recuperer sur le salarie, au debit.
        if indus.contains(qui) {
            ligne(&plan.a_recuperer.compte, &plan.a_recuperer.libelle, -*m, zero, Some(qui), None);
            continue;
        }
        let aux = compte_de.get(qui).and_then(Option::as_ref);
        ligne(&plan.net.compte, &plan.net.libelle, zero, *m, Some(qui), aux);
    }
    Ok(())
}

/// CE QU'UN GROUPE DE PAIES PORTE AU JOURNAL, compte par compte, avant d'en faire les lignes : `ecritures_du_groupe`.
/// Chaque paie fait le sien (`de_la_paie`) ; il ne rejoint celui du groupe (`fondre`) que si toutes ses ecritures se
/// font, de sorte qu'une paie restee dehors n'y laisse rien et que le groupe s'equilibre sans elle.
struct Cumuls {
    brut_par_spectacle: BTreeMap<String, Montant>,
    net_par_salarie: BTreeMap<String, Montant>,
    compte_de: BTreeMap<String, Option<NumeroDeCompte>>,
    frais_par_spectacle: BTreeMap<String, Montant>,
    avantages_par_spectacle: BTreeMap<String, Montant>,
    charge: BTreeMap<(NumeroDeCompte, String), Montant>,
    tiers: BTreeMap<NumeroDeCompte, Montant>,
    pas_du_mois: Montant,
    /// Les salaries a qui un ecart reprend un trop-verse (`EcartDeclare::indu`).
    indus: std::collections::BTreeSet<String>,
    retenues: BTreeMap<(NumeroDeCompte, String, String), Montant>,
    /// Ce qui va au compte d'attente, une phrase chacun.
    a_repartir: std::collections::BTreeSet<String>,
}

impl Cumuls {
    /// Un groupe qui ne porte encore rien.
    fn vide() -> Cumuls {
        Cumuls {
            brut_par_spectacle: BTreeMap::new(),
            net_par_salarie: BTreeMap::new(),
            compte_de: BTreeMap::new(),
            frais_par_spectacle: BTreeMap::new(),
            avantages_par_spectacle: BTreeMap::new(),
            charge: BTreeMap::new(),
            tiers: BTreeMap::new(),
            pas_du_mois: Montant::ZERO,
            indus: std::collections::BTreeSet::new(),
            retenues: BTreeMap::new(),
            a_repartir: std::collections::BTreeSet::new(),
        }
    }

    /// Ajoute ce qu'une paie porte a ce que porte le groupe.
    fn fondre(&mut self, de: Cumuls) {
        fn sommer<K: Ord>(dans: &mut BTreeMap<K, Montant>, de: BTreeMap<K, Montant>) {
            for (k, v) in de {
                *dans.entry(k).or_insert(Montant::ZERO) += v;
            }
        }
        sommer(&mut self.brut_par_spectacle, de.brut_par_spectacle);
        sommer(&mut self.net_par_salarie, de.net_par_salarie);
        self.compte_de.extend(de.compte_de);
        sommer(&mut self.frais_par_spectacle, de.frais_par_spectacle);
        sommer(&mut self.avantages_par_spectacle, de.avantages_par_spectacle);
        sommer(&mut self.charge, de.charge);
        sommer(&mut self.tiers, de.tiers);
        self.pas_du_mois += de.pas_du_mois;
        self.indus.extend(de.indus);
        sommer(&mut self.retenues, de.retenues);
        self.a_repartir.extend(de.a_repartir);
    }
}

/// CE QU'UNE PAIE DU MOIS PORTE AU JOURNAL (`Cumuls`), ou le refus qui la laisse hors du journal, avec sa phrase.
/// `qui` est le salarie, tel que ses lignes le nomment.
fn de_la_paie(
    ctx: &Contexte,
    plan: &Plan,
    p: &engagement::etats::PaieDuMois,
    pas: &Option<crate::prelevement::Prelevement>,
    orgs: &droit::organismes::Organismes,
    qui: &str,
) -> R<Cumuls> {
    let zero = Montant::ZERO;
    let qui = qui.to_string();
    let mut brut_par_spectacle: BTreeMap<String, Montant> = BTreeMap::new();
    let mut net_par_salarie: BTreeMap<String, Montant> = BTreeMap::new();
    let mut compte_de: BTreeMap<String, Option<NumeroDeCompte>> = BTreeMap::new();
    let mut frais_par_spectacle: BTreeMap<String, Montant> = BTreeMap::new();
    let mut avantages_par_spectacle: BTreeMap<String, Montant> = BTreeMap::new();
    let mut charge: BTreeMap<(NumeroDeCompte, String), Montant> = BTreeMap::new();
    let mut tiers: BTreeMap<NumeroDeCompte, Montant> = BTreeMap::new();
    let mut pas_du_mois = zero;
    // Les salaries a qui un ecart reprend un trop-verse (`EcartDeclare::indu`).
    let mut indus: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    // LES RETENUES (une ligne hors assiette de nature `retenue` : acompte, avance, saisie) ne sont pas une charge : un
    // acompte solde une avance deja versee (425 « Personnel - Avances et acomptes et autres comptes debiteurs »), une
    // saisie est due a un tiers (427 « Personnel - Oppositions »), plan de comptes de l'ANC (meme LISEZ-MOI). Le plan
    // dit le compte de chaque rubrique (`retenues`) ; une retenue qu'il ne nomme pas laisse la paie dehors. Par (compte,
    // libelle, salarie).
    let mut retenues: BTreeMap<(NumeroDeCompte, String, String), Montant> = BTreeMap::new();
    let ajouter = |m: &mut BTreeMap<String, Montant>, k: String, v: Montant| {
        let e = m.entry(k).or_insert(zero);
        *e += v;
    };
    let mut a_repartir: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    {
        let lignes = p.encaissements(ctx, orgs).map_err(socle::echec::Echec::refus_du_mois)?;
        // UN PERMANENT N'A PAS DE SPECTACLE : son brut va a sa propre section.
        let titre = match p.spectacle().and_then(|s| s.titre.dite()).filter(|t| !t.is_empty()) {
            Some(t) => t.clone(),
            None => match p.engagement().spectacle.as_deref().filter(|s| !s.is_empty()) {
                Some(s) => s.to_string(),
                None => "Salariés au mois".to_string(),
            },
        };
        // Une ecriture ne s'equilibre qu'avec chacun de ses montants : celui que les pieces d'une paie importee taisent
        // ne s'invente pas, la paie reste hors du journal en le nommant.
        let dit = |m: Option<Montant>, quoi: &str| -> R<Montant> {
            m.map(Montant::au_centime).ok_or_else(|| refus(format!("les pièces importées ne disent pas {}.", quoi)))
        };
        let brut = dit(p.brut(), "le brut")?;
        ajouter(&mut brut_par_spectacle, titre.clone(), brut);
        // LES AVANTAGES EN NATURE : du salaire, dans le brut (au compte `brut`), que le net ne paie pas (`engagement::calcul`,
        // 7.10) ; leur valeur va au credit de leur compte (`avantages_en_nature` du plan), par spectacle, et ne se compense
        // pas avec les frais. Une ligne qu'un bulletin importe imprime sans rattachement ne dit pas sa rubrique : elle reste
        // ou les pieces la mettent.
        let mut en_nature = zero;
        for r in p.remuneration() {
            let (code, montant) = match r {
                RemunerationDuMois::Calculee(l) if l.soumis => (&l.code, l.montant),
                RemunerationDuMois::Rattachee(l) if l.soumis => (&l.code, l.montant),
                _ => continue,
            };
            if ctx.lu.catalogues().and_then(|c| c.rubrique(code, &ctx.lue_au)).map_err(|m| m.reclasser(Classe::Refuse))?.nature == catalogue::NatureDeRubrique::AvantageNature {
                en_nature += montant.au_centime();
            }
        }
        if !en_nature.est_nul() {
            ajouter(&mut avantages_par_spectacle, titre.clone(), en_nature);
        }
        let mut retenu = zero;
        for r in p.remuneration() {
            let (code, l_libelle, l_montant) = match r {
                RemunerationDuMois::Calculee(l) if !l.soumis => (&l.code, &l.libelle, l.montant),
                RemunerationDuMois::Rattachee(l) if !l.soumis => (&l.code, &l.libelle, l.montant),
                RemunerationDuMois::Calculee(_) | RemunerationDuMois::Rattachee(_) => continue,
                // Une ligne que l'import n'a pas rattachee : sans rubrique, ou sans montant.
                RemunerationDuMois::Imprimee(i) if !i.soumis => {
                    let manque = match i.rubrique {
                        Some(_) => "son montant : rien ne dit ce qu'elle retient",
                        None => "sa rubrique : rien ne dit si c'est une retenue",
                    };
                    return Err(refus(format!("La ligne de bulletin « {} » ne dit pas {}, elle n'a pas de compte dans le plan comptable.", i.libelle, manque)));
                }
                RemunerationDuMois::Imprimee(_) => continue,
            };
            let rubrique = ctx.lu.catalogues().and_then(|c| c.rubrique(code, &ctx.lue_au)).map_err(|m| m.reclasser(Classe::Refuse))?;
            if rubrique.hors_assiette().map_err(|m| m.reclasser(Classe::Refuse))? != HorsAssiette::Mouvement {
                continue;
            }
            // Une copie va au compte de son originale.
            let Some(regle) = plan.retenues.get(&rubrique.regle()) else {
                return Err(manque_au_plan(
                    format!(
                        "La retenue « {} » ({}) n'a pas de compte dans le plan comptable. L'y ajouter parmi les retenues : un compte 425 pour un acompte ou une avance, 427 pour une saisie ou une opposition.",
                        code, l_libelle
                    ),
                    format!("retenues.{}", rubrique.regle()),
                ));
            };
            // Le libelle du plan, sinon celui de la rubrique.
            let libelle = match &regle.libelle {
                Some(x) => x.clone(),
                None => l_libelle.clone(),
            };
            let montant = l_montant.au_centime();
            *retenues.entry((regle.compte.clone(), libelle, qui.clone())).or_insert(zero) += montant;
            retenu += montant;
        }
        // CE QUE LE NET PORTE EN PLUS DU BRUT : les indemnites non soumises (repas, defraiements) sont payees
        // sans etre du brut ; sans leur ligne au debit, l'ecriture ne s'equilibrerait pas. Les retenues en sont
        // otees : elles ont leur compte ; les avantages en nature, que le net ne paie pas, y sont rendus : ils ont le leur.
        // Le net paye est le net a payer moins l'impot retenu (le « MONTANT NET À PAYER » du bulletin) ; l'impot va
        // a l'Etat. Une paie sans prelevement ne retient rien. Un ecart verse ce que son calcul dit
        // (`EcartDeclare::a_verser`, le meme que le bulletin rectificatif) et retient son prelevement
        // (`EcartDeclare::pas`) : son net a payer est leur somme, et l'ecriture s'equilibre par construction.
        let (net_a_payer, net) = match p.ecart() {
            Some(e) => {
                let prelevement = e.pas().impot_retenu().au_centime();
                let net = e.a_verser().au_centime();
                pas_du_mois += prelevement;
                if e.indu() {
                    indus.insert(qui.clone());
                }
                (net + prelevement, net)
            }
            None => {
                let net_a_payer = dit(p.net_a_payer(), "le net à payer")?;
                let prelevement = match pas {
                    Some(v) => v.impot_retenu().au_centime(),
                    None => zero,
                };
                pas_du_mois += prelevement;
                (net_a_payer, net_a_payer - prelevement)
            }
        };
        let hors_brut = net_a_payer - (brut - dit(p.total_sal(), "les cotisations salariales")?) - retenu + en_nature;
        if !hors_brut.est_nul() {
            ajouter(&mut frais_par_spectacle, titre.clone(), hors_brut);
        }
        ajouter(&mut net_par_salarie, qui.clone(), net);
        let compte = compte_du_salarie(plan, p.salarie(), &p.salarie().id).map_err(|r| match r {
            Refus::Operation(m) => refus(m),
            Refus::Autre(e) => e,
        })?;
        compte_de.insert(qui.clone(), compte);
        // Les lignes de la paie, avec la ventilation de sa reduction generale ; puis celles de ses rappels de salaire (en
        // difference, `engagement::rappel::RappelCotise`), que son brut et ses nets comptent deja : sans elles,
        // l'ecriture ne s'equilibrerait pas. Le rappel ne porte pas de ventilation. Chaque ligne credite l'organisme qui
        // l'encaisse, et chacune de ses parts le sien (`engagement::encaissements`).
        for e in lignes {
            let l = &e.ligne;
            // Le compte de charge de la ligne : celui de sa cotisation ou de son regroupement. Une ligne d'un bulletin
            // importe que rien ne qualifie (ou qu'il range parmi ses totaux) est une charge sociale que le bulletin ne
            // ventile pas : elle prend celle des autres contributions ; seul son tiers attend d'etre reparti
            // (`Encaisseur::ARepartir`, plus bas).
            let id = match &e.cle {
                Some(RegroupementDeComparaison::Total(_)) | None => RegroupementDeComparaison::Autres,
                Some(id) => id.clone(),
            };
            let Some(regle) = plan.regle(&id) else {
                let parmi = match id {
                    RegroupementDeComparaison::Cotisation(_) => "les lignes",
                    _ => "les regroupements",
                };
                return Err(manque_au_plan(
                    format!(
                        "La ligne de bulletin « {} » ({}) n'a pas de compte dans le plan comptable. L'y ajouter parmi {}, avec son compte de charge.",
                        id, l.libelle(), parmi
                    ),
                    crate::plan_comptable::cle_dans_le_plan(&id),
                ));
            };
            // Le libelle du plan, sinon celui du bulletin.
            let libelle = match &regle.libelle {
                Some(x) => x.clone(),
                None => l.libelle().to_string(),
            };
            let compte_de_charge = regle.charge.clone();
            // La part patronale de la ligne est une charge (la reduction generale, une charge negative) ; la colonne
            // qu'un bulletin importe laisse vide n'en porte pas.
            if let Some(pat) = l.montant_employeur().map(Montant::au_centime).filter(|x| !x.est_nul()) {
                *charge.entry((compte_de_charge, libelle)).or_insert(zero) += pat;
            }
            for e in &e.parts {
                let du = [e.salarie, e.employeur].into_iter().flatten().filter(|x| !x.est_nul()).fold(zero, |a, x| a + x);
                if du.est_nul() {
                    continue;
                }
                let compte = match &e.organisme {
                    Encaisseur::Organisme(o) => match plan.organisme(o) {
                        Some(c) => c.compte.clone(),
                        None => {
                            a_repartir.insert(format!(
                                "{} ({}) n'a pas de compte de tiers : ses montants vont au compte {} ; donnez-lui le sien parmi les organismes du plan comptable.",
                                orgs.nom(o),
                                o,
                                plan.a_repartir.compte
                            ));
                            plan.a_repartir.compte.clone()
                        }
                    },
                    Encaisseur::ARepartir(phrase) => {
                        a_repartir.insert(format!("{} Le montant va au compte {}.", phrase, plan.a_repartir.compte));
                        plan.a_repartir.compte.clone()
                    }
                };
                *tiers.entry(compte).or_insert(zero) += du;
            }
        }
    }
    // Par construction brut + frais + charges + retenues = tiers + prelevement + avantages en nature + net ; si ca ne
    // tombe pas, une ligne du bulletin manque au plan ou a change de nature. On ne livre pas une ecriture desequilibree :
    // la paie reste dehors, et le journal du mois s'equilibre sans elle.
    fn total<K>(m: &BTreeMap<K, Montant>) -> Montant {
        m.values().fold(Montant::ZERO, |a, v| a + *v)
    }
    let debit = total(&brut_par_spectacle) + total(&frais_par_spectacle) + total(&charge) + total(&retenues);
    let credit = total(&tiers) + pas_du_mois + total(&avantages_par_spectacle) + total(&net_par_salarie);
    if debit != credit {
        return Err(refus(format!(
            "ses écritures ne sont pas équilibrées (débit {}, crédit {}) : une ligne de son bulletin n'est pas portée comme il faut par le plan comptable.",
            texte::dit(debit),
            texte::dit(credit)
        )));
    }
    Ok(Cumuls {
        brut_par_spectacle,
        net_par_salarie,
        compte_de,
        frais_par_spectacle,
        avantages_par_spectacle,
        charge,
        tiers,
        pas_du_mois,
        indus,
        retenues,
        a_repartir,
    })
}

/// Un champ qui porte le delimiteur, un guillemet ou un
/// saut de ligne se met entre guillemets, les guillemets doublés.
fn champ_csv(t: &str) -> String {
    if t.contains([';', '"', '\r', '\n']) {
        format!("\"{}\"", t.replace('"', "\"\""))
    } else {
        t.to_string()
    }
}

/// Point-virgule, virgule decimale, UTF-8 avec BOM ; une case vide ne porte rien.
pub fn csv_compta(ecritures: &[Ecriture]) -> Vec<u8> {
    let mut t = String::from("\u{feff}");
    let mut rang = |champs: &[Option<String>]| {
        t.push_str(&champs.iter().map(|c| c.as_deref().map(champ_csv).into_iter().collect::<String>()).collect::<Vec<_>>().join(";"));
        t.push_str("\r\n");
    };
    rang(&["Journal", "Date", "Compte", "Libelle", "Debit", "Credit", "Analytique"].map(|c| Some(c.to_string())));
    for e in ecritures {
        let date = e.date.jj_mm_aaaa();
        let compte = match &e.auxiliaire {
            Some(a) => a.to_string(),
            None => e.compte.to_string(),
        };
        let montant = |m: Montant| (!m.est_nul()).then(|| socle::texte::a_virgule(m));
        rang(&[Some(e.journal.to_string()), Some(date), Some(compte), Some(e.libelle.clone()), montant(e.debit), montant(e.credit), e.analytique.clone()]);
    }
    t.into_bytes()
}
