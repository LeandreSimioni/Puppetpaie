//! LES LOIS DE LA PAIE (`calcul::lois`) SUR DES MILLIERS DE PAIES INVENTEES : chaque nature de contrat, artiste,
//! technicien, cadre ou domicilie hors de France, au bareme livre, avec des salaires, des heures, des jours, des frais et une annee tires au sort. Le tirage est le meme a
//! chaque fois : une paie qui casse une loi se retrouve par son numero.

use calcul::cotisation::ALLEGEMENTS;
use calcul::deduction::DfsDuSalarie;
use calcul::entrees::{Apprenti, DeductionDuSalarie, DejaDansLeMois, Entrees, HeuresEnPlus, Remuneration, SalarieDeLaPaie};
use calcul::lois::{fausses, BaremeJuge, Loi, PaieFinie};
use calcul::{calculer, Chiffres};
use droit::contexte::{Contexte, IdSalarie, LuDeLaCompagnie};
use droit::fiche::{DomicileFiscal, FicheDatee, FicheSalarie, RetenueALaSource, SalarieDuContrat, Statut};
use droit::forme_bareme::Pile;
use droit::natures::{natures, Nature, NatureDeContrat};
use droit::plafond::{AnneeAnterieure, CumulDeLaPrevoyance, Plafonnement, PorteesParLaPaie, Regularisees, RemunerationsRegularisees};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{lu, Coefficient, Grandeur, Heures, Jours, Montant, MontantUnitaire};
use std::sync::Arc;

/// Un tirage au sort qui se rejoue (xorshift).
struct Tirage(u64);

impl Tirage {
    fn jusqu_a(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    fn une_fois_sur(&mut self, n: u64) -> bool {
        self.jusqu_a(n) == 0
    }

    /// Un nombre a deux decimales, de zero a `n`.
    fn au_centieme<G: Grandeur>(&mut self, n: u64) -> G {
        let x = self.jusqu_a(n * 100 + 1);
        lit(&format!("{}.{:02}", x / 100, x % 100))
    }
}

fn lit<G: Grandeur>(t: &str) -> G {
    lu::en_texte(t).unwrap()
}

fn texte<T: serde::de::DeserializeOwned>(t: &str) -> T {
    socle::forme::lire_texte(t, "Le texte du test ne se lit pas.").unwrap_or_else(|e| panic!("{}", e.phrase))
}

/// La compagnie inventee, de la convention `idcc`, `effectif` salaries, au 31 decembre 2026.
fn compagnie(idcc: &str, effectif: u32) -> Contexte {
    let racine = std::path::PathBuf::from("compagnie-inventee");
    let entreprise = droit::fiche::FicheEntrepriseDatee::neuve(&texte(&format!(
        r#"{{"raison_sociale": "CIE INVENTEE", "idcc": "{idcc}", "premiere_embauche": "2024-01-01", "taux_atmp": {{"valeur": 1.25, "code_risque": "923AD", "depuis": "2026-01-01"}}, "representation_personnel": "csec", "sante_permanents": {{"taux_contrat": 1.5, "part_patronale": 50}}}}"#
    )));
    let effectifs = format!(r#"{{"quoi": "essai", "annees": {{"2025": {{"A01": {{"valeur": {effectif}.0, "dit_le": "2026-01-05"}}}}}}}}"#);
    let lue = LuDeLaCompagnie {
        catalogues: droit::catalogue::Catalogues::de(&racine, None).map(Arc::new),
        racine,
        entreprise: Arc::new(entreprise),
        salaries: Arc::default(),
        spectacles: Arc::default(),
        effectifs: Ok(Some(texte(&effectifs))),
        surcouches: Default::default(),
        metiers_crees: Ok(Arc::default()),
    };
    Contexte::de(Arc::new(lue), jour("2026-12-31"), jour("2026-12-31"))
}

fn jour(j: &str) -> Jour {
    texte(&format!("\"{j}\""))
}

/// Qui est le salarie : sa categorie et son domicile changent sa pile.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Profil {
    Ordinaire,
    Cadre,
    HorsDeFrance,
}

/// Les salaries inventes ; un artiste n'est pas cadre.
const SALARIES: [(Statut, Profil); 5] = [
    (Statut::Artiste, Profil::Ordinaire),
    (Statut::Artiste, Profil::HorsDeFrance),
    (Statut::Technicien, Profil::Ordinaire),
    (Statut::Technicien, Profil::Cadre),
    (Statut::Technicien, Profil::HorsDeFrance),
];

/// La pile de la paie d'un contrat, comme `engagement::calcul` l'empile.
fn bareme(ctx: &Contexte, nature: &Nature, statut: Statut, profil: Profil) -> R<Pile> {
    let fin = jour("2026-12-31");
    let emploi = if statut == Statut::Artiste { "COMEDIEN" } else { "REGISSEUR" };
    let champs = texte(&format!(r#"{{"nom": "ESSAI", "prenom": "PAIE", "emploi": "{emploi}", "statut": "{}", "statut_categoriel_rc": "{}"{}, "statut_conventionnel": "04", "prevoyance_branche_depuis": "2020-01-01", "sante_svp": {{"niveau": "1", "conjoint": false, "enfants": 1}}}}"#, if statut == Statut::Artiste { "artiste" } else { "technicien" },
        if profil == Profil::Cadre { "01" } else { "04" },
        if profil == Profil::HorsDeFrance { r#", "residence_a_l_etranger": {"pays": "PT", "code_distribution": "1100-148"}"# } else { "" }
    ));
    let salarie = SalarieDuContrat::sans_carte(FicheSalarie { id: IdSalarie::lire("ESSAI").unwrap(), champs });
    let ent = ctx.entreprise_lue(&fin)?;
    let apprenti = nature.cle == NatureDeContrat::Apprentissage;
    droit::bareme::bareme_applique(&*ctx.bareme_lu(&fin, &ent)?, &ent, &salarie, nature, &jour("2026-12-01"), &fin, droit::caisse_conges::par_defaut(nature), false, false, apprenti)
}

fn ligne(montant: Montant, heures_annexes: Heures, soumis: bool) -> Remuneration {
    Remuneration {
        montant,
        heures_annexes,
        soumis,
        imposable: soumis,
        conges_spectacles: soumis,
        salaire_de_base: soumis,
        retabli: false,
        prime_declaree: false,
        en_nature: false,
        revenu_hors_du_brut: false,
        gratification: false,
        ij_subrogees: None,
    }
}

/// Les lignes d'une paie : un a trois salaires, parfois une absence, un avantage en nature, un defraiement, un acompte, une
/// indemnite imposable.
fn remuneration(t: &mut Tirage, mensuelle: bool, stage: bool) -> Vec<Remuneration> {
    let mut l: Vec<Remuneration> = (0..=t.jusqu_a(3)).map(|_| ligne(t.au_centieme(3000), t.au_centieme(60), true)).collect();
    if mensuelle && t.une_fois_sur(4) {
        l.push(Remuneration { retabli: true, salaire_de_base: false, ..ligne(-t.au_centieme::<Montant>(300), -t.au_centieme::<Heures>(20), true) });
    }
    if t.une_fois_sur(5) {
        l.push(Remuneration { en_nature: true, salaire_de_base: false, ..ligne(t.au_centieme(80), Heures::ZERO, true) });
    }
    if t.une_fois_sur(3) {
        l.push(ligne(t.au_centieme(200), Heures::ZERO, false));
    }
    if t.une_fois_sur(6) {
        l.push(ligne(-t.au_centieme::<Montant>(100), Heures::ZERO, false));
    }
    // Des indemnites journalieres que la compagnie avance, la gratification d'un stagiaire.
    if mensuelle && t.une_fois_sur(8) {
        let ij = t.au_centieme(600);
        l.push(Remuneration { ij_subrogees: Some(ij), ..ligne(ij, Heures::ZERO, false) });
    }
    if stage && t.une_fois_sur(2) {
        l.push(Remuneration { gratification: true, ..ligne(t.au_centieme(600), Heures::ZERO, false) });
    }
    if t.une_fois_sur(8) {
        l.push(Remuneration { imposable: true, revenu_hors_du_brut: true, ..ligne(t.au_centieme(500), Heures::ZERO, false) });
    }
    l
}

/// Une annee deja commencee, au plafond mensuel `plafond` : jusqu'a onze paies d'avant.
fn annee(t: &mut Tirage, plafond: Montant) -> AnneeAnterieure {
    let mut a = AnneeAnterieure::debut();
    for _ in 0..t.jusqu_a(12) {
        let x: Montant = t.au_centieme(9000);
        let t1 = x.min(plafond);
        let appliquees = Regularisees { t1, t2: x - t1, t2_conventionnelle: x - t1, t1_t2: x, cet: if x > plafond { x } else { Montant::ZERO }, abattue_csg: x };
        a.ajouter(PorteesParLaPaie::Toutes, RemunerationsRegularisees { cotisations: x, brut: x }, plafond, appliquees);
    }
    a
}

/// La deduction forfaitaire specifique d'une profession tiree au sort parmi celles du bareme.
fn deduction(t: &mut Tirage, bareme: &Pile) -> DeductionDuSalarie {
    let d = bareme.deduction_forfaitaire.as_ref().unwrap();
    let (profession, regle) = d.professions.iter().nth(t.jusqu_a(d.professions.len() as u64) as usize).unwrap();
    DeductionDuSalarie {
        dfs: DfsDuSalarie {
            profession: *profession,
            categorie: regle.categorie.clone(),
            taux: d.taux_de(regle).unwrap(),
            rubriques: d.rubriques_abattues.clone(),
            plafond_annuel: d.plafond_annuel,
            frais_hors_assiette: regle.frais_hors_assiette.clone(),
            avantages_hors_assiette: d.avantages_hors_assiette.clone(),
        },
        reintegres: t.au_centieme(150),
        deja: t.au_centieme(7600),
    }
}

fn finie<'a>(remuneration: &'a [Remuneration], c: &'a Chiffres) -> PaieFinie<'a> {
    PaieFinie {
        remuneration,
        lignes: &c.lignes,
        bases: &c.bases,
        deduction_forfaitaire: c.deduction_forfaitaire.as_ref(),
        brut: c.brut,
        total_sal: c.total_sal,
        total_pat: c.total_pat,
        net_a_payer: c.net_a_payer,
        net_imposable: c.net_imposable,
    }
}

/// TOUTE LOI EST VRAIE DE TOUTE PAIE.
#[test]
fn aucune_paie_inventee_ne_casse_une_loi() {
    let mut t = Tirage(20261222);
    let smic: MontantUnitaire = lit("12.02");
    let mut essayees = 0;
    let compagnies = [compagnie("3090", 4), compagnie("3090", 15), compagnie("1285", 4), compagnie("1285", 15)];
    let toutes = natures().unwrap();
    for (ctx, nature) in compagnies.iter().flat_map(|c| toutes.iter().map(move |n| (c, n))) {
        for (statut, profil) in SALARIES {
            // Un apprenti artiste n'existe pas : le logiciel invite a ecrire a l'editeur.
            if statut == Statut::Artiste && matches!(nature.cle, NatureDeContrat::Apprentissage | NatureDeContrat::Professionnalisation | NatureDeContrat::Stage) {
                continue;
            }
            let bareme = bareme(ctx, nature, statut, profil).unwrap_or_else(|x| panic!("{} {:?} {:?} : {}", nature.cle.cle(), statut, profil, x.en_lignes()));
            let plafonds = bareme.plafond_securite_sociale.as_ref().unwrap();
            for _ in 0..80 {
                let remuneration = remuneration(&mut t, nature.mensuelle(), nature.stage());
                let brut = calcul::entrees::brut(&remuneration);
                let jours = Jours::de_dates(1 + t.jusqu_a(20) as usize);
                let apprenti = (nature.cle == NatureDeContrat::Apprentissage)
                    .then(|| Apprenti { exoneration: droit::contrat_d_apprentissage::Exoneration { plafond: t.au_centieme(1500), csg_au_dela: t.une_fois_sur(2) }, moins_de_onze: t.une_fois_sur(2) });
                // La deduction forfaitaire specifique ne se porte que sur un contrat d'usage (`engagement::calcul`).
                let deduction = (!nature.mensuelle() && t.une_fois_sur(3)).then(|| deduction(&mut t, &bareme));
                let premiere = remuneration.first().unwrap();
                let heures_en_plus = (nature.mensuelle() && brut > premiere.montant && premiere.montant > Montant::ZERO && t.une_fois_sur(3)).then(|| HeuresEnPlus {
                    remuneration: premiere.montant,
                    heures: premiere.heures_annexes,
                    supplementaires: premiere.heures_annexes,
                    au_moins_vingt: t.une_fois_sur(2),
                    deja: t.au_centieme(9000),
                });
                let deja: Montant = t.au_centieme(300);
                let e = Entrees {
                    qui: "une paie inventee".into(),
                    nature,
                    jours,
                    caisse_des_conges: !nature.mensuelle(),
                    salarie: SalarieDeLaPaie {
                        statut: Some(statut),
                        domicile: if profil == Profil::HorsDeFrance { DomicileFiscal::HorsDeFrance(RetenueALaSource::Due) } else { DomicileFiscal::EnFrance },
                        cadre: profil == Profil::Cadre,
                    },
                    remuneration: &remuneration,
                    bareme: &bareme,
                    smic,
                    plafond_urssaf: if nature.mensuelle() { plafonds.mensuel } else { plafonds.mensuel * Coefficient::centiemes(5 * (1 + t.jusqu_a(20) as u32)) },
                    plafond_sante: nature.mensuelle().then_some(plafonds.mensuel),
                    plafond_des_conges: t.une_fois_sur(4).then(|| t.au_centieme(400)),
                    plafonnement: if statut == Statut::Artiste { Plafonnement::ParPaie } else { Plafonnement::Regularise(annee(&mut t, plafonds.mensuel)) },
                    deja_dans_le_mois: if nature.mensuelle() || t.une_fois_sur(2) { DejaDansLeMois::RIEN } else { DejaDansLeMois { t1: deja, t1_et_t2: deja, apec: deja, t1_et_tranche_b: deja } },
                    prevoyance_d_avant: Ok(CumulDeLaPrevoyance { contributions: t.au_centieme(9000), remunerations: t.au_centieme(40000), reintegree: t.au_centieme(500) }),
                    retraite_d_avant: calcul::assiettes::retraite_sur_l_annee(&bareme).then(|| AnneeAnterieure::sous_le_plafond_annuel(plafonds.annuel)),
                    deduction,
                    apprenti,
                    heures_en_plus,
                    reste_non_imposable: apprenti.map(|_| Ok(t.au_centieme(2000))),
                };
                essayees += 1;
                let c = calculer(&e).unwrap_or_else(|x| panic!("paie {} ({}) : {}", essayees, nature.cle.cle(), x.en_lignes()));
                let trouvees = fausses(&finie(&remuneration, &c), Some(BaremeJuge::DuCalcul(&bareme))).unwrap();
                assert!(trouvees.is_empty(), "paie {} ({}, {:?}, {:?}, brut {:?}) : {:#?}", essayees, nature.cle.cle(), statut, profil, c.brut, trouvees);
            }
        }
    }
    assert!(essayees >= 5000);
}

/// CHAQUE LOI VOIT LA FAUTE QU'ELLE GARDE : une paie juste, un de ses chiffres change, et la loi le dit. Une loi que rien ne
/// casse ne garderait rien.
#[test]
fn chaque_loi_voit_sa_faute() {
    let toutes = natures().unwrap();
    let nature = toutes.iter().find(|n| n.cle == NatureDeContrat::Cdi).unwrap();
    let bareme = bareme(&compagnie("3090", 4), nature, Statut::Technicien, Profil::Ordinaire).unwrap();
    let plafonds = bareme.plafond_securite_sociale.as_ref().unwrap();
    let remuneration = [ligne(lit("2000"), lit("151.67"), true), ligne(lit("50"), Heures::ZERO, false)];
    let e = Entrees {
        qui: "une paie inventee".into(),
        nature,
        jours: Jours::de_dates(22),
        caisse_des_conges: false,
        salarie: SalarieDeLaPaie { statut: Some(Statut::Technicien), domicile: DomicileFiscal::EnFrance, cadre: false },
        remuneration: &remuneration,
        bareme: &bareme,
        smic: lit("12.02"),
        plafond_urssaf: plafonds.mensuel,
        plafond_sante: Some(plafonds.mensuel),
        plafond_des_conges: None,
        plafonnement: Plafonnement::ParPaie,
        deja_dans_le_mois: DejaDansLeMois::RIEN,
        prevoyance_d_avant: Ok(CumulDeLaPrevoyance::RIEN),
        retraite_d_avant: None,
        deduction: None,
        apprenti: None,
        heures_en_plus: None,
        reste_non_imposable: None,
    };
    let juste = || calculer(&e).unwrap();
    let vues = |c: &Chiffres| fausses(&finie(&remuneration, c), Some(BaremeJuge::DuCalcul(&bareme))).unwrap().into_iter().map(|f| f.loi).collect::<Vec<_>>();
    assert_eq!(vues(&juste()), []);
    let un: Montant = lit("0.01");
    let beaucoup: Montant = lit("5000");
    for loi in Loi::TOUTES {
        let mut c = juste();
        // Une cotisation qui a une base et un taux, et n'est pas un allegement.
        let i = c.lignes.iter().position(|l| l.taux_pat.is_some_and(|t| !t.est_nul()) && !l.montant_pat.est_nul() && !ALLEGEMENTS.contains(&l.id)).unwrap();
        match loi {
            Loi::Brut => c.brut += un,
            Loi::Totaux => c.total_sal += un,
            Loi::Net => c.net_a_payer += un,
            Loi::NetImposable => c.net_imposable += un,
            Loi::Cotisations => c.lignes[i].montant_pat += lit::<Montant>("1"),
            Loi::Bases => c.lignes[i].base = calcul::cotisation::BaseDeCotisation::Montant(un),
            Loi::Reductions => {
                let r = c.lignes.iter_mut().find(|l| ALLEGEMENTS.contains(&l.id)).unwrap();
                r.montant_pat -= beaucoup;
            }
        }
        assert!(vues(&c).contains(&loi), "{:?} n'a pas vu sa faute", loi);
    }
}
