//! Le solde de tout compte :
//! ce qui est du au salarie quand son contrat se termine -- conges non pris,
//! precarite, preavis, indemnite de rupture -- et les phrases qui le disent.

use crate::variables::VariablesDeLaCompagnie;
use droit::fiche::Lue;
use droit::emplois::EmploiEngagement;
use droit::clauses::{self, TempsDePreavis};
use droit::conges::jours_ouvrables;
use crate::conges::{brut_non_dit, debut_de, en_jours, jours_dits, jours_ouvrables_de, qui, salarie_de, taux_au_montant};
use crate::saisie::Carte;
use crate::ligne::PaiementDeLigne;
use crate::LignePaie;
use droit::contexte::Contexte;
use droit::natures::{AuMois, MotifDeRupture, Nature};
use socle::mois::Mois;
use crate::Avis;
use socle::texte::euros;
use socle::echec::R;
use socle::grandeurs::{courte, Coefficient, Jours, JoursOuvrables, Montant, MontantUnitaire, NombreDeMois, NonNul, Par};
use socle::grandeurs::ecrit::texte;
use droit::avis::{textes, Detail, Raison, Selon};
use droit::permanents::{self, jours_acquis, IndemniteDePreavis};
use droit::{detail, dit};
use socle::date::{Anciennete, Periode};

/// Les lignes et les avertissements du solde.
#[derive(Default)]
struct Solde {
    lignes: Vec<LignePaie>,
    avertissements: Vec<Avis>,
    /// Les conges qu'il paie ; aucun quand la caisse les paie, ou qu'un CDI les garde.
    conges: Option<CongesDuSolde>,
}

/// LES CONGES QUE PAIE UN SOLDE, EN UN SEUL COMPTE (L3141-28) : tous les jours gagnes, ceux d'un preavis ou d'un delai paye sans
/// etre effectue compris (`conges_non_effectues`), en font une seule duree, a l'entier superieur (L3141-7), payee au plus
/// favorable du dixieme de toute la remuneration et du maintien (L3141-24).
struct CongesDuSolde {
    /// Le compteur a la fin du contrat : ses jours exacts, avant l'arrondi, et la remuneration entiere de la periode, le
    /// dernier mois compris (L3141-24, I : « la rémunération brute totale perçue par le salarié au cours de la période de référence »).
    compteur: crate::conges::CompteurConges,
    /// Ce que sa periode a fait gagner, dont ces jours sortent.
    gagnes: crate::conges::CongesGagnes,
    /// Les jours pris le dernier mois, que le compteur ne retire pas encore.
    pris_ce_mois: JoursOuvrables,
    /// Le maintien d'un jour (`salaire_d_un_jour_ouvrable`).
    par_jour: Par<Montant, JoursOuvrables>,
    /// Le rang de sa ligne parmi celles du solde, une fois ecrite.
    rang: Option<usize>,
    /// Le rang de ce qui le dit parmi les avertissements du solde : il se dit une fois le solde entier fait (`avis`).
    rang_de_son_avis: usize,
}

impl CongesDuSolde {
    /// Les jours a payer (negatifs : pris en trop) et, s'il y en a, leur indemnite.
    fn dus(&self) -> R<(JoursOuvrables, Option<droit::conges::IndemniteDesJours>)> {
        let mut cpt = crate::conges::CompteurConges { acquis: permanents::duree_du_conge(self.compteur.acquis)?, ..self.compteur.clone() };
        let solde = cpt.solde() - self.pris_ce_mois;
        if solde <= JoursOuvrables::ZERO {
            return Ok((solde, None));
        }
        // Les jours pris ce mois-ci ont deja consomme le report d'abord : le reste du report est ce qui se paie au
        // dixieme d'avant.
        cpt.reports -= plus_petit(self.pris_ce_mois, cpt.report_restant());
        Ok((solde, Some(cpt.indemnite_des_jours(solde, (self.par_jour * solde).au_centime())?)))
    }

    /// Ce qu'il y a a en dire ; rien quand il n'y a ni jour a payer, ni jour pris en trop.
    fn avis(&self) -> R<Option<Avis>> {
        let (solde, indemnite) = self.dus()?;
        let conges = &permanents::regles()?.conges_payes;
        Ok(match indemnite {
            Some(ind) => Some(
                Avis::info(dit!("{} de congés non pris, payés {}.", en_jours(solde), euros(ind.retenu)), &conges.indemnite_compensatrice.source)
                    .et_selon(&conges.indemnisation.source)
                    .en_detail(detail!("Le dixième de sa rémunération donne {}, le maintien de son salaire {} : le plus haut se paie.", euros(ind.dixieme), euros(ind.maintien))),
            ),
            None if solde < JoursOuvrables::ZERO => Some(Avis::avertir(
                dit!("Il a pris plus de congés qu'il n'en a gagné ({} jours) : réglez-le à la main, rien n'est retenu.", jours_dits(solde)),
                &textes()?.conges_par_anticipation,
            )),
            None => None,
        })
    }

    /// Sa ligne dans `lignes`, ecrite ou refaite, de ce qu'il doit (`dus`).
    fn poser(&mut self, lignes: &mut Vec<LignePaie>) -> R<(JoursOuvrables, Option<droit::conges::IndemniteDesJours>)> {
        let (solde, indemnite) = self.dus()?;
        if let Some(ind) = &indemnite {
            let l = ligne(&permanents::regles()?.conges_payes.indemnite_compensatrice.rubrique, PaiementDeLigne::Jours(solde.sur_une_ligne(), taux_au_montant(ind.retenu, solde)?));
            match self.rang.and_then(|r| lignes.get_mut(r)) {
                Some(x) => *x = l,
                None => {
                    self.rang = Some(lignes.len());
                    lignes.push(l);
                }
            }
        }
        Ok((solde, indemnite))
    }
}

/// La ligne de `rubrique` qui paie `paiement`, telle que le solde l'ecrit, sa quantite et son taux dans leur forme la plus
/// courte.
fn ligne(rubrique: &droit::catalogue::CodeDeRubrique, paiement: PaiementDeLigne) -> LignePaie {
    LignePaie::composee(rubrique.clone(), paiement.courte())
}

/// La ligne d'une indemnite de `rubrique` qui verse `montant` en une fois, dans l'unite de sa rubrique
/// (`PaiementDeLigne::une_fois`).
fn ligne_unique(ctx: &Contexte, rubrique: &droit::catalogue::CodeDeRubrique, montant: Montant) -> R<LignePaie> {
    let unite = ctx.lu.catalogues()?.rubrique(rubrique, &ctx.lue_au)?.unite;
    Ok(LignePaie::composee(rubrique.clone(), PaiementDeLigne::une_fois(unite, courte(montant))))
}

/// Le plus grand de `a` et `b` : `a` a egalite (son ecriture gardee).
fn plus_grand<T: PartialOrd>(a: T, b: T) -> T {
    if b > a {
        b
    } else {
        a
    }
}

/// Le plus petit de `a` et `b` : `a` a egalite (son ecriture gardee).
fn plus_petit<T: PartialOrd>(a: T, b: T) -> T {
    if b < a {
        b
    } else {
        a
    }
}

/// Un montant d'indemnite qu'un texte donne, ou zero (au centime) quand il n'en donne pas : rien n'est du.
fn du_ou_rien(v: Option<Montant>) -> Montant {
    match v {
        Some(x) => x,
        None => Montant::ZERO,
    }
}

/// L'IDCC de la fiche, tel que les clauses le lisent (`None` : la compagnie n'en dit pas).
fn idcc(ctx: &Contexte) -> Option<&droit::fiche::Idcc> {
    ctx.entreprise.idcc.dite()
}

// ------------------------------------------------------------ le profil

/// Le profil du salarie de `e` sur sa fiche telle que l'engagement la voit : son emploi `emploi`, que l'engagement
/// resout (`emploi_de_la_carte`), l'emporte (`emplois::emploi_de`), comme pour sa paie et sa DSN
/// (`calcul::fiche_de_l_engagement`).
fn profil(ctx: &Contexte, e: &Carte, emploi: &EmploiEngagement) -> R<clauses::Profil> {
    let fiche = crate::fiche_du_salarie(ctx, e.salarie.as_ref().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?)?;
    let fiche = droit::emplois::emploi_de(&fiche, emploi)?.champs;
    clauses::profil(idcc(ctx), ctx.entreprise.annexe_convention.dite().copied(), &fiche, &dit_par(&ctx.lu, e, emploi)?)
}

/// L'ANNEXE DE LA CONVENTION, QUAND CE QUI SE CALCULE EN A BESOIN : un metier de direction dont la fiche Employeur ne
/// dit pas l'annexe (`clauses::Profil::annexe_a_dire`) ne se devine pas cadre de direction (regle 1) : l'indemnite de
/// licenciement et la mise a la retraite refusent en nommant la case.
fn annexe_dite(prof: &clauses::Profil) -> R<()> {
    match &prof.annexe_a_dire {
        Some(pourquoi) => Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::AnnexeConvention)
            .refus(socle::echec::Classe::Manque, socle::mots!("Le calcul de l'indemnité a besoin de l'annexe de la convention : {}.", pourquoi))),
        None => Ok(()),
    }
}

/// CE QUE L'ENGAGEMENT `e` DIT DU SALARIE la ou la fiche le dit aussi (`clauses::DitParLEngagement`), de son emploi
/// `emploi` tel qu'il le fait declarer, resolu dans la convention du contrat (`emploi_de_la_carte`), comme le bulletin
/// le lit de l'engagement valide (`documents::bulletin::classification`) : le statut de l'emploi, le metier (lu tel que
/// l'engagement l'a choisi, `Carte::metier_lu`), son niveau et son debut. Une case vide ne dit rien ; cadre ou non et la
/// categorie dans la convention, son metier les dit (`clauses::profil`).
pub(crate) fn dit_par(lu: &droit::contexte::LuDeLaCompagnie, e: &Carte, emploi: &EmploiEngagement) -> R<clauses::DitParLEngagement> {
    let metier = e.metier_lu(lu)?;
    Ok(clauses::DitParLEngagement { statut: emploi.ecrit.statut, metier, debut: e.debut, niveau: e.niveau.clone() })
}

/// L'age du salarie de `e` au dernier jour ecrit du contrat (ou aujourd'hui), en annees revolues ; `None` quand sa
/// fiche ne dit pas sa naissance.
pub(crate) fn age(ctx: &Contexte, e: &Carte) -> R<Option<Anciennete>> {
    let fiche = e.salarie.as_ref().map(|s| crate::fiche_du_salarie(ctx, s)).transpose()?;
    let Some(naissance) = fiche.and_then(|f| f.date_naissance.dite().copied()) else {
        return Ok(None);
    };
    let jour = match e.fin {
        Some(f) => f,
        None => ctx.aujourdhui_lu(),
    };
    Ok(Some(Anciennete::age(&naissance, &jour)))
}

// ------------------------------------------------------------ le preavis

/// LE PREAVIS QUE LE SOLDE COMPTE pour une fin de contrat : sa duree, ce qu'en donnent la loi et la convention, et ce
/// qui le dit en mots, avec ses textes.
pub struct PreavisCompte {
    /// Sa duree et d'ou elle vient ; aucune quand elle ne se compte pas (`pourquoi` le dit).
    pub duree: Option<DureeDuPreavis>,
    /// Ce que la loi en donne, en mois, et la convention.
    pub legal: Option<NombreDeMois>,
    pub convention: Option<TempsDePreavis>,
    pub dit: Detail,
    pub pourquoi: Option<Detail>,
    pub selon: Selon,
}

/// LA DUREE D'UN PREAVIS QUI SE COMPTE, et d'ou elle vient : l'une ne va pas sans l'autre.
///
/// Durée d'un préavis : une durée qui se compte, en mois ou en jours (`clauses::TempsDePreavis`), avec sa source, l'une
/// n'allant pas sans l'autre (`PreavisCompte.duree` ; aucune quand elle ne se compte pas, `PreavisCompte.pourquoi` le dit) :
/// de la loi (`permanents::preavis_mois`, des mois entiers ; zéro : le motif n'en ouvre pas), de la convention
/// (`clauses::PreavisDit.duree`), ou de la carte (`preavis_mois`).
pub struct DureeDuPreavis {
    pub temps: TempsDePreavis,
    pub source: SourceDuPreavis,
}

/// D'OU VIENT LA DUREE D'UN PREAVIS : le motif de la rupture (il n'en donne aucun), la loi (L1234-1), ou la convention qui
/// en donne plus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceDuPreavis {
    MotifDeRupture,
    Loi,
    Convention,
}

impl DureeDuPreavis {
    /// Qui donne la duree, en mots.
    pub fn qui(&self) -> &'static str {
        match self.source {
            SourceDuPreavis::MotifDeRupture => "le motif de rupture",
            SourceDuPreavis::Loi => "la loi",
            SourceDuPreavis::Convention => "votre convention",
        }
    }
}

/// LE TERME D'UN PREAVIS qui suit la fin `fin` du travail : autant de jours plus tard, ou le meme quantieme autant de mois
/// entiers plus tard, le dernier jour du mois quand ce quantieme n'existe pas. Lecture : le preavis court du lendemain de la
/// fin saisie (le texte, L1234-3, le fait courir de la presentation de la lettre, que le moteur ne connait pas). `None` :
/// une fraction de mois.
fn terme_du_preavis(fin: &socle::date::Jour, temps: TempsDePreavis) -> R<Option<socle::date::Jour>> {
    let mois = match temps {
        TempsDePreavis::Jours(n) => return fin.apres(n).map(Some),
        TempsDePreavis::Mois(m) => m,
    };
    match mois.en_mois_entiers() {
        Ok(n) => fin.apres(n).map(Some),
        Err(socle::grandeurs::MoisNonEntiers::Fraction) => Ok(None),
        Err(socle::grandeurs::MoisNonEntiers::HorsDuCalendrier) => Err(socle::refus!("préavis hors du calendrier : {} mois", texte::dit(mois))),
    }
}

/// `age` : celui du salarie au dernier jour ecrit du contrat (`age`).
/// `emploi` : celui que l'engagement resout (`emploi_de_la_carte`).
pub(crate) fn duree_du_preavis(ctx: &Contexte, e: &Carte, emploi: &EmploiEngagement, contrat: &Periode, motif: Option<MotifDeRupture>, age: Option<Anciennete>) -> R<PreavisCompte> {
    let anciennete = contrat.anciennete();
    let idcc = idcc(ctx);
    let cdd =!e.nature_lue()?.duree_indeterminee;
    let legal = permanents::preavis_mois(anciennete, motif, cdd)?;
    let prof = profil(ctx, e, emploi)?;
    let categorie = prof.categorie.as_ref();
    let conv = clauses::preavis(idcc, categorie, contrat, motif, age)?;
    let conv_duree = conv.duree;
    // Une convention qui ne donne pas de duree dit pourquoi ; une qui en donne une dit son article (`clauses::preavis`).
    let conv_pourquoi = || conv.pourquoi.as_ref().ok_or_else(|| socle::refus!("le préavis de la convention ne donne pas de durée et ne dit pas pourquoi"));
    let categorie_dite: String = categorie.map(clauses::categorie_en_mots).into_iter().collect();
    let selon = permanents::textes_du_preavis(motif)?.avec(&conv.selon);
    let mut out = PreavisCompte { duree: None, legal, convention: conv_duree, dit: detail!(""), pourquoi: None, selon };
    let releve = conv.releve;
    // La rupture anticipee d'un CDD par le salarie qui part pour un CDI (L1243-2), ou d'un apprentissage par l'apprenti
    // (L6222-18) : un preavis que ni la loi du licenciement ni la convention ne disent, et que le moteur ne compte pas.
    if let Some(regle) = permanents::regle_du_preavis(motif, cdd)? {
        out.convention = None;
        out.pourquoi = Some(detail!("{}. Dites sa durée sur la carte (« durée du préavis, en mois »).", regle.dit()));
        out.selon = Selon::from(&regle);
        return Ok(out);
    }
    let nul = |t: Option<TempsDePreavis>| t == Some(TempsDePreavis::AUCUN);
    let legale = legal.map(TempsDePreavis::Mois);
    if nul(legale) || nul(conv_duree) {
        out.duree = Some(DureeDuPreavis { temps: TempsDePreavis::AUCUN, source: SourceDuPreavis::MotifDeRupture });
        out.pourquoi = if nul(conv_duree) { conv.pourquoi.clone() } else { None };
        return Ok(out);
    }
    if releve && conv_duree.is_none() && categorie.is_some() {
        out.pourquoi = Some(detail!("{}. Dites sa durée sur la carte (« durée du préavis, en mois »).", conv_pourquoi()?));
        return Ok(out);
    }
    if releve && conv_duree.is_none() {
        out.pourquoi = Some(detail!(
            "la durée du préavis dépend de la catégorie du salarié dans {}, et {} ; ou dites sa durée sur la carte (« durée du préavis, en mois »).",
            clauses::nom(idcc),
            prof.source
        ));
        return Ok(out);
    }
    // La plus longue des deux : des mois se comparent entre eux, des jours a des mois par le jour ou chacun finit.
    let la_convention = match (legal, conv_duree) {
        (_, None) => None,
        (None, Some(c)) => Some(c),
        (Some(l), Some(TempsDePreavis::Mois(c))) => (c > l).then_some(TempsDePreavis::Mois(c)),
        (Some(l), Some(c @ TempsDePreavis::Jours(_))) => (terme_du_preavis(&contrat.fin(), c)? > terme_du_preavis(&contrat.fin(), TempsDePreavis::Mois(l))?).then_some(c),
    };
    let Some(temps) = la_convention.or(legale) else {
        out.pourquoi = Some(detail!(
            "la loi ne dit pas sa durée en dessous de {} mois d'ancienneté, et {}. Dites-la sur la carte (« durée du préavis, en mois »).",
            permanents::anciennete_du_premier_preavis()?.mois_dits(),
            conv_pourquoi()?
        ));
        return Ok(out);
    };
    // La categorie entre parentheses, quand le preavis de la convention en depend.
    let pour_la_categorie = if categorie_dite.is_empty() { String::new() } else { format!(" ({})", categorie_dite) };
    if conv_duree.is_none() {
        out.duree = Some(DureeDuPreavis { temps, source: SourceDuPreavis::Loi });
        out.dit = detail!("Seule la loi est calculée : {}.", conv_pourquoi()?);
    } else if la_convention.is_some() {
        out.duree = Some(DureeDuPreavis { temps, source: SourceDuPreavis::Convention });
        out.dit = detail!(
            "Votre convention en donne {}{} ; {}.",
            temps,
            pour_la_categorie,
            match legal {
                None => format!("la loi n'en donne pas sous {} mois d'ancienneté", permanents::anciennete_du_premier_preavis()?.mois_dits()),
                Some(l) => format!("la loi en donne {}", TempsDePreavis::Mois(l)),
            }
        );
    } else {
        out.duree = Some(DureeDuPreavis { temps, source: SourceDuPreavis::Loi });
        out.dit = detail!(
            "La loi en donne {} ; votre convention, {}{}.",
            temps,
            conv_duree.iter().map(|d| d.to_string()).collect::<String>(),
            pour_la_categorie
        );
    }
    Ok(out)
}

// ------------------------------------------------------ le solde lui-meme

/// UN CDI COMMENCE LE `debut` CONTINUE-T-IL LE CDD FINI LE `fin`, quand sa carte ne le dit pas : moins de trois mois les
/// separent (`droit::regles::SuiteDUnCdd`).
fn suite_proposee(fin: &socle::date::Jour, debut: &socle::date::Jour) -> R<bool> {
    droit::regles::regles()?.suite_d_un_cdd.interruption.retient_depuis(&fin.lendemain()?, debut)
}

/// Les contrats qui existent du salarie, tels que leur validation les dit (`stock::Objet::carte_validee`), ou
/// repris en entier d'un ancien logiciel : ce qui n'est pas valide n'existe pas, ni un contrat repris qui continue ici en
/// saisie (seuls ses mois repris sont des faits, `Objet::importe_seul`).
pub(crate) fn contrats_du_salarie<'o>(objets: &'o [crate::stock::Objet], salarie: &'o droit::contexte::IdSalarie) -> impl Iterator<Item = ContratDuSalarie<'o>> {
    objets
        .iter()
        .filter(|o| !o.est_non_actif())
        .filter_map(|o| o.carte_validee().or_else(|| o.importe_seul().then(|| o.carte())).map(|carte| ContratDuSalarie { carte, objet: Some(o) }))
        .filter(move |c| c.carte.salarie.as_ref() == Some(salarie))
}

/// UN CONTRAT D'UN SALARIE, vu d'un autre : sa carte, et l'engagement ecrit qui la porte (`None` : la carte que le calcul tient, ou une version
/// passee d'un contrat valide). La carte d'un
/// contrat repris ne dit pas toujours sa nature, que ses pieces attestent (`importe::nature_de`) : elle se lit d'ici (`nature`), jamais
/// de la carte seule.
#[derive(Clone, Copy)]
pub(crate) struct ContratDuSalarie<'o> {
    pub(crate) carte: &'o Carte,
    objet: Option<&'o crate::stock::Objet>,
}

impl<'o> ContratDuSalarie<'o> {
    /// Celui de la carte `carte`, qui dit sa nature.
    pub(crate) fn de_la_carte(carte: &'o Carte) -> ContratDuSalarie<'o> {
        ContratDuSalarie { carte, objet: None }
    }

    /// Sa nature ; `None` : elle reste a dire (l'ecran de l'import la demande), et la paie d'un autre contrat n'attend pas apres elle.
    pub(crate) fn nature(&self) -> R<Option<std::sync::Arc<Nature>>> {
        match self.objet.and_then(crate::stock::Objet::pieces) {
            Some(pieces) => crate::importe::nature_de(self.carte, pieces).map(|n| n.proprietes()).transpose(),
            None => self.carte.nature_lue().map(Some),
        }
    }

    /// Son dernier jour connu : celui de sa carte, sinon, repris en entier d'un ancien logiciel, celui du dernier mois qu'il a paye (un
    /// bulletin ne dit pas quand le contrat finit). `None` : il court.
    pub(crate) fn fin(&self) -> Option<socle::date::Jour> {
        let du_dernier_mois_paye = || Some(self.objet.filter(|o| o.importe_seul())?.pieces()?.paies.keys().next_back()?.dernier_jour());
        self.carte.fin_lue().or_else(du_dernier_mois_paye)
    }
}

/// CE QUI PRECEDE UN CDI, de son debut a sa fin : un CDD, un contrat repris dont la nature reste a dire (CDD ou CDI, personne ne le
/// sait encore), ou rien qu'il puisse continuer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum AvantLeCdi {
    Rien,
    Cdd(Periode),
    ADire(Periode),
}

impl AvantLeCdi {
    pub(crate) fn cdd(self) -> Option<Periode> {
        match self {
            AvantLeCdi::Cdd(p) => Some(p),
            AvantLeCdi::Rien | AvantLeCdi::ADire(_) => None,
        }
    }
}

/// CE QUI PRECEDE UN CDI COMMENCE LE `debut` parmi les `contrats` du salarie : le dernier contrat fini
/// avant lui ; de deux qui finissent ensemble, le premier commence. `Rien` : aucun, ou ce dernier contrat est un CDI (L1243-11 ne
/// vise que le passage d'un CDD a un CDI). Un stage n'est pas un contrat de travail.
fn cdd_precedent<'c>(contrats: impl Iterator<Item = ContratDuSalarie<'c>>, debut: &socle::date::Jour) -> R<AvantLeCdi> {
    let mut dernier: Option<(Periode, AvantLeCdi)> = None;
    for c in contrats {
        let (Some(d), Some(f)) = (c.carte.debut_lu(), c.fin()) else { continue };
        if f < d || f >= *debut || dernier.is_some_and(|(p, _)| (f, p.debut()) <= (p.fin(), d)) {
            continue;
        }
        let p = Periode::du_au(d, f)?;
        dernier = Some((
            p,
            match c.nature()? {
                Some(n) if n.stage() => continue,
                Some(n) if n.duree_indeterminee => AvantLeCdi::Rien,
                Some(_) => AvantLeCdi::Cdd(p),
                None => AvantLeCdi::ADire(p),
            },
        ));
    }
    Ok(match dernier {
        Some((_, avant)) => avant,
        None => AvantLeCdi::Rien,
    })
}

/// LE CDD QUE LE CDI DE LA CARTE `c` CONTINUE, de son debut a sa fin, parmi les `contrats` du salarie : celui qui le precede
/// (`cdd_precedent`), si sa carte le dit (`Carte::suite_du_cdd`) ou, vide, si la regle le propose (`suite_proposee`). L'indemnite de fin
/// de contrat (L1243-8), les conges (L1242-16) et l'anciennete (L1243-11) du CDD le suivent ensemble. Un contrat repris qu'il continuerait, sa nature
/// dite CDD, se rend tel quel (`AvantLeCdi::ADire`) : rien n'en est compte, et cela se dit.
fn cdd_continue<'c>(contrats: impl Iterator<Item = ContratDuSalarie<'c>>, c: ContratDuSalarie<'_>) -> R<AvantLeCdi> {
    let (Some(true), Some(debut)) = (c.nature()?.map(|n| n.duree_indeterminee), c.carte.debut_lu()) else { return Ok(AvantLeCdi::Rien) };
    let avant = cdd_precedent(contrats, &debut)?;
    let (AvantLeCdi::Cdd(cdd) | AvantLeCdi::ADire(cdd)) = avant else { return Ok(AvantLeCdi::Rien) };
    let il_le_continue = match c.carte.suite_du_cdd {
        Some(dit) => dit,
        None => suite_proposee(&cdd.fin(), &debut)?,
    };
    Ok(if il_le_continue { avant } else { AvantLeCdi::Rien })
}

/// Les contrats du salarie de la carte `e` (`contrats_du_salarie`), sans le sien.
pub(crate) fn autres_contrats<'o>(objets: &'o [crate::stock::Objet], e: &'o Carte) -> R<impl Iterator<Item = ContratDuSalarie<'o>>> {
    Ok(contrats_du_salarie(objets, salarie_de(e)?).filter(move |c| c.carte.numero.is_none() || c.carte.numero != e.numero))
}

/// LE DEBUT DU CDI QUI CONTINUE LE CONTRAT `contrat`, fini le `fin`, parmi les contrats qui existent de son salarie : celui dont
/// il est le CDD (`cdd_continue`) ; `None` : aucun. Une fois sa fin payee, l'indemnite et les conges verses le restent : le CDI doit
/// l'avoir continue ce jour-la aussi, tel qu'il etait valide alors (`Objet::carte_validee_au`). Sa fin est payee quand son jour est venu
/// (`paye`) et qu'il est valide. INFERENCE : L1243-8 juge « a l'issue » du contrat, donc avec ce que la compagnie a decide ce jour-la.
pub(crate) fn cdi_a_l_issue(
    objets: &[crate::stock::Objet], contrat: ContratDuSalarie<'_>, fin: &socle::date::Jour, paye: impl Fn(&crate::stock::Objet) -> R<socle::date::Jour>,
) -> R<Option<socle::date::Jour>> {
    let e = contrat.carte;
    let sien = Periode::du_au(debut_de(e)?, *fin)?;
    let salarie = salarie_de(e)?;
    let le_continue = |c: ContratDuSalarie<'_>| -> R<bool> { Ok(cdd_continue(autres_contrats(objets, e)?.chain([contrat]), c)? == AvantLeCdi::Cdd(sien)) };
    for c in contrats_du_salarie(objets, salarie) {
        let Some(debut) = c.carte.debut_lu().filter(|d| d > fin) else { continue };
        if !le_continue(c)? {
            continue;
        }
        let lui = contrats_du_salarie(objets, salarie).find(|c| c.carte.numero.is_some() && c.carte.numero == e.numero);
        let decide = match lui.and_then(|c| c.objet).and_then(|o| Some((o, o.valide_depuis()?))) {
            Some((o, valide)) => Some(paye(o)?.max(valide)),
            None => None,
        };
        let alors = match (decide, c.objet.filter(|o| o.valide_depuis().is_some())) {
            (Some(jour), Some(o)) => o.carte_validee_au(&jour).map(|c| le_continue(ContratDuSalarie::de_la_carte(c))).transpose()? == Some(true),
            (Some(_), None) | (None, _) => true,
        };
        if alors {
            return Ok(Some(debut));
        }
    }
    Ok(None)
}

/// LE CDD QUE LE CDI DE LA CARTE `e` CONTINUE (`cdd_continue`), de son debut a sa fin, parmi les contrats qui existent de son salarie.
pub(crate) fn cdd_poursuivi(objets: &[crate::stock::Objet], e: &Carte) -> R<AvantLeCdi> {
    cdd_continue(autres_contrats(objets, e)?, ContratDuSalarie::de_la_carte(e))
}

/// CE QUE PROPOSE LA CASE « SUITE DU CDD » de la carte `e`, quoi qu'elle dise : le CDI continue-t-il le CDD qui le precede
/// (`suite_proposee`) ? `None` : aucun CDD ne le precede, ou `e` n'est pas un CDI, et la case ne s'ouvre pas. Un contrat
/// repris qu'il continuerait, sa nature a dire : le refus la demande, et la carte le montre a la place de la case.
pub(crate) fn suite_d_un_cdd(objets: &[crate::stock::Objet], e: &Carte) -> R<Option<bool>> {
    let (Some(_), Some(debut), true) = (&e.salarie, e.debut_lu(), e.nature_lue()?.duree_indeterminee) else { return Ok(None) };
    match cdd_precedent(autres_contrats(objets, e)?, &debut)? {
        AvantLeCdi::Cdd(cdd) => suite_proposee(&cdd.fin(), &debut).map(Some),
        AvantLeCdi::ADire(p) if suite_proposee(&p.fin(), &debut)? => {
            Err(socle::refus!("la nature de son contrat du {} au {} reste à dire ({}).", p.debut().jj_mm_aaaa(), p.fin().jj_mm_aaaa(), crate::importe::OU_DIRE_LE_CONTRAT))
        }
        AvantLeCdi::ADire(_) | AvantLeCdi::Rien => Ok(None),
    }
}

/// LE CDI QUI POURSUIT LE CONTRAT DE LA CARTE `e`, fini le `fin` (`cdi_a_l_issue`) ; un CDI n'en a pas.
pub(crate) fn cdi_qui_poursuit(compagnie: &VariablesDeLaCompagnie, e: &Carte, fin: &socle::date::Jour) -> R<Option<socle::date::Jour>> {
    if e.nature_lue()?.duree_indeterminee {
        return Ok(None);
    }
    compagnie.cdi_a_l_issue(e, fin)
}

/// Les lignes du dernier bulletin : conges non pris, precarite, preavis,
/// indemnite de rupture. `deja` : les lignes de CE mois deja construites ; `emploi` : l'emploi que l'engagement resout
/// (`emploi_de_la_carte`), resolu une fois pour tout le solde.
pub(crate) fn solde_de_tout_compte(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, au: &AuMois, e: &Carte, emploi: &EmploiEngagement, mois: Mois, deja: &[LignePaie],
) -> R<(Vec<LignePaie>, Vec<Avis>)> {
    let nat = e.nature_lue()?;
    let mut stc = Solde::default();
    let Some(fin) = e.fin else {
        return Ok((stc.lignes, stc.avertissements));
    };
    let salaire = crate::conges::salaire_mensuel(ctx, e)?;
    let qui = qui(ctx, e);
    let motif = e.motif_rupture;
    let chomes = ctx.entreprise.feries_chomes();
    let cdi = cdi_qui_poursuit(compagnie, e, &fin)?;

    // --- l'indemnite compensatrice de conges payes (L3141-28 ; L1242-16 pour un CDD), quelle que soit la cause de la
    // rupture. L3141-28 « [n'est pas applicable] lorsque l'employeur est tenu d'adherer a une caisse de conges » (L3141-30) :
    // la caisse des Conges Spectacles « assure le service des conges » (D7121-38) du salarie que l'employeur lui declare
    // (D7121-41 ; `caisse_conges::affilie`, le meme que la paie lit). Ce salarie n'a pas d'indemnite de l'employeur.
    if crate::calcul::saisie_declaree_a_la_caisse_des_conges(ctx, e, emploi, &fin)? {
        stc.avertissements.push(Avis::info(dit!("Pas d'indemnité de congés : la caisse des Congés Spectacles les paie."), &textes()?.conges_par_la_caisse));
    } else if let Some(cdi) = cdi {
        stc.avertissements.push(Avis::info(
            dit!("Pas d'indemnité de congés : un CDI suit, à compter du {}, et garde ses jours.", cdi.jj_mm_aaaa()),
            &textes()?.conges_d_un_cdd_suivi_d_un_cdi,
        ));
    } else {
        let compte = crate::conges::CompteDuContrat::de(ctx, compagnie, au, e)?;
        let (cpt, gagnes, avant) = crate::conges::avant_la_paie(ctx, compagnie, &compte, &fin, mois)?;
        // L'indemnite paie le solde du compteur : un compteur qui ignore les mois d'avant PuppetPaie la sous-paierait.
        // Sa periode la plus ancienne : celle du report, s'il y en a un, sinon la periode en cours.
        let depuis = match cpt.report {
            Some(report) => report.debut(),
            None => cpt.periode.debut(),
        };
        if let Some((debut, premier)) = compte.sans_la_reprise(&depuis, mois, avant.premier) {
            stc.avertissements.push(
                Avis::avertir(
                    dit!("Ses congés gagnés avant {} manquent à l'indemnité : recopiez-les sur sa fiche ({}), « Congés payés à la reprise ».", premier.libelle(socle::mois::Graphie::Accentuee), droit::page!(Salaries)),
                    &permanents::regles()?.conges_payes.indemnite_compensatrice.source,
                )
                .en_detail(detail!("Son travail a commencé le {}, avant le premier mois payé ici. Ils se lisent sur le dernier bulletin de l'ancien logiciel.", debut.jj_mm_aaaa())),
            );
        }
        let mut pris_ce_mois = JoursOuvrables::ZERO;
        for c in e.conges_pris.iter().flatten() {
            pris_ce_mois += jours_ouvrables_de(c, mois, chomes)?;
        }
        let contrat = e.contrat()?.ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Debut))?;
        let dans_le_mois = crate::contrat_dans_le_mois(&contrat, mois, &qui)?;
        // Les jours du dernier mois, moins les suspensions qui n'en font pas gagner.
        let du_mois = crate::conges::gagnes(&compagnie.imprevus_lus(Ok(compte.cle().clone())), compte.cle(), e.numero.as_ref(), &contrat.debut(), &dans_le_mois)?;
        // Le maintien (L3141-24, II, `atelier/reference/sources/code-du-travail/xml/L3141-24.xml`) : ce que le salarie aurait percu
        // s'il avait travaille ces jours, le salaire du mois entier reparti sur les jours ouvrables du mois entier, comme les
        // conges pris (`conges::lignes_du_mois`), quel que soit le jour ou le contrat finit.
        let gagnes = gagnes.et(du_mois);
        let conges = stc.conges.insert(CongesDuSolde {
            compteur: crate::conges::CompteurConges {
                acquis: gagnes.jours()?,
                remuneration_periode: cpt.remuneration_periode + brut_des_lignes(ctx, deja)?,
                ..cpt
            },
            gagnes,
            pris_ce_mois,
            par_jour: salaire_d_un_jour_ouvrable(salaire, mois, chomes)?,
            rang: None,
            rang_de_son_avis: stc.avertissements.len(),
        });
        conges.poser(&mut stc.lignes)?;
    }

    // --- l'indemnite de fin de CDD (L1243-8)
    let regles = permanents::regles()?;
    let fin_de_cdd = &regles.indemnite_precarite.indemnite.source;
    match permanents::precarite_due(&nat, motif)? {
        None if cdi.is_some() => {
            stc.avertissements.push(Avis::info(dit!("Pas d'indemnité de fin de contrat : un CDI suit, à compter du {}.", cdi.iter().map(|j| j.jj_mm_aaaa()).collect::<String>()), fin_de_cdd));
        }
        None => {
            if e.precarite_due == Some(false) {
                let avis = Avis::info(dit!("Indemnité de fin de contrat écartée à la main."), fin_de_cdd);
                stc.avertissements.push(match e.precarite_pourquoi.as_deref().filter(|p| !p.is_empty()) {
                    Some(pourquoi) => avis.en_detail(detail!("{}", pourquoi)),
                    None => avis,
                });
            } else {
                let total = remuneration_du_contrat(ctx, compagnie, e, mois, brut_des_lignes(ctx, deja)?)?;
                // Le taux de la loi : la fiche Employeur ne porte aucun accord qui le change.
                let montant = permanents::indemnite_precarite(total)?;
                if montant > Montant::ZERO {
                    // Une ligne en pourcentage : sa base, la remuneration totale, et le taux de la loi en pourcentage ; elle
                    // paie le montant de `indemnite_precarite`.
                    let pourcentage = regles.indemnite_precarite.indemnite.taux;
                    stc.lignes.push(LignePaie::en_pourcentage(
                        regles.indemnite_precarite.indemnite.rubrique.clone(),
                        courte(total),
                        courte(pourcentage),
                    ));
                    let pour_cent = socle::texte::virgule(pourcentage);
                    stc.avertissements.push(Avis::info(dit!("Indemnité de fin de contrat : {}, {} % de {}.", euros(montant), pour_cent, euros(total)), fin_de_cdd));
                } else {
                    // Une indemnite nulle ne s'ecrit pas : la norme refuse `0.00`.
                    stc.avertissements.push(Avis::avertir(dit!("Indemnité de fin de contrat nulle : le contrat a payé {} en tout.", euros(total)), fin_de_cdd));
                }
            }
        }
        Some(pourquoi) => {
            if !nat.duree_indeterminee {
                stc.avertissements.push(Avis::info(dit!("Pas d'indemnité de fin de contrat : {}.", pourquoi.dit()), &pourquoi));
            }
        }
    }

    // --- le preavis non effectue : L1234-5 pour un licenciement ; les autres fins de contrat ont leurs articles
    // (`preavis.indemnite_compensatrice`), et certaines n'ouvrent aucune indemnite (037, 059, 039, 091).
    let contrat = Periode::du_au(compagnie.debut_du_service(e)?, fin)?;
    if let AvantLeCdi::ADire(p) = compagnie.cdd_poursuivi(e)? {
        stc.avertissements.push(
            Avis::avertir(
                dit!("Ancienneté à vérifier : la nature de son contrat du {} au {} reste à dire.", p.debut().jj_mm_aaaa(), p.fin().jj_mm_aaaa()),
                &droit::regles::regles()?.suite_d_un_cdd.source,
            )
            .en_detail(detail!("Si c'est un CDD, ce CDI le continue : son ancienneté et ses congés s'ajoutent. Dites-le dans {}.", crate::importe::OU_DIRE_LE_CONTRAT)),
        );
    }
    let anciennete = contrat.anciennete();
    let mut anciennete_de_l_indemnite = anciennete;
    let indemnite = if e.preavis_non_effectue == Some(true) {
        Some(permanents::indemnite_de_preavis(motif)?)
    } else {
        None
    };
    if let Some(IndemniteDePreavis::Aucune(raison)) = &indemnite {
        let avis = Avis::avertir(dit!("Pas d'indemnité de préavis : {}.", raison.dit()), raison);
        stc.avertissements.push(match e.preavis_mois {
            Some(_) => avis.en_detail(detail!("La durée du préavis saisie n'y change rien.")),
            None => avis,
        });
    } else if let Some(indemnite) = &indemnite {
        let duree = duree_du_preavis(ctx, e, emploi, &contrat, motif, age(ctx, e)?)?;
        let part_des_jours = |n| salaire_apres_la_fin(ctx, au, e, &Periode::du_au(fin.lendemain()?, fin.apres(n)?)?, compagnie.premier_engagement(salarie_de(e)?));
        let mut temps = duree.duree.as_ref().map(|d| d.temps);
        if let Some(saisi) = e.preavis_mois {
            if let Some(d) = &duree.duree {
                let du = match d.temps {
                    TempsDePreavis::Mois(m) => m,
                    t if t.est_nul() => NombreDeMois::ZERO,
                    TempsDePreavis::Jours(n) => NombreDeMois::d_une_part(part_des_jours(n)?.0),
                };
                if saisi < du {
                    stc.avertissements.push(Avis::avertir(
                        dit!("Préavis de {} saisi, et {} en donne {} : un contrat peut accorder plus, jamais moins.", TempsDePreavis::Mois(saisi), d.qui(), d.temps),
                        &duree.selon,
                    ));
                }
            }
            temps = Some(TempsDePreavis::Mois(saisi));
        } else if temps.is_none() {
            let pourquoi = match &duree.pourquoi {
                Some(p) => p.to_string(),
                None => "la durée du préavis ne se lit ni de la loi ni de la convention : saisissez-la (préavis, en mois)".to_string(),
            };
            return Err(socle::refus!("{} : préavis non effectué, et {}", qui, pourquoi));
        }
        match temps.filter(|t| !t.est_nul()) {
            Some(temps) => {
                // La part du salaire d'un mois que ce temps aurait payee, et les jours de conges qu'il aurait acquis (L3141-3).
                let non_effectue = terme_du_preavis(&fin, temps)?.map(|terme| Periode::du_au(fin.lendemain()?, terme)).transpose()?;
                let (m, jours) = match temps {
                    TempsDePreavis::Mois(m) => (m.en_part(), permanents::regles()?.conges_payes.acquisition.jours_par_mois * m),
                    TempsDePreavis::Jours(n) => (part_des_jours(n)?.0, jours_acquis(&Periode::du_au(fin.lendemain()?, fin.apres(n)?)?)?),
                };
                // « L'inexécution du préavis de licenciement n'a pas pour conséquence d'avancer la date à laquelle le
                // contrat prend fin » (C. trav. L1234-4, `code-du-travail/xml/L1234-4.xml`) : l'ancienneté que
                // l'indemnité de licenciement compte (R1234-1, « par année de service dans l'entreprise ») court
                // jusqu'au terme du préavis.
                if matches!(indemnite, IndemniteDePreavis::Licenciement) {
                    if let Some(terme) = terme_du_preavis(&fin, temps)? {
                        anciennete_de_l_indemnite = Anciennete::entre(&contrat.debut(), &terme);
                        stc.avertissements.push(
                            Avis::info(dit!("L'ancienneté de l'indemnité de licenciement se compte jusqu'à la fin du préavis, le {}.", terme.jj_mm_aaaa()), &textes()?.preavis_et_fin_du_contrat)
                                .en_detail(detail!("Le préavis se compte du lendemain de la fin du travail : c'est une lecture.")),
                        );
                    }
                }
                // La rubrique, et avec elle le code du bloc 52, suit le motif : 023, ou 032 pour le 092 (L1226-14).
                let rubrique = permanents::rubrique_de_l_indemnite_de_preavis(motif)?;
                // Les mois du preavis sont la part du mois que la ligne paie (sa rubrique compte des mois).
                // L1226-16 : « Les indemnités prévues aux articles L. 1226-14 et L. 1226-15 sont calculées sur la base du
                // salaire moyen qui aurait été perçu » ; celle du preavis du 092 en est (`salaire_reconstitue`).
                let par_mois = if motif == Some(MotifDeRupture::InaptitudeProfessionnelle) { salaire_reconstitue(ctx, e)? } else { salaire };
                stc.lignes.push(LignePaie::composee(rubrique, PaiementDeLigne::PartDuMois(courte(m), courte(par_mois))));
                let (cas, raison) = match indemnite {
                    IndemniteDePreavis::AutreArticle(r) => (detail!(" Pour ce motif, {}.", r.dit()), Some(r)),
                    IndemniteDePreavis::ATrancher(r) => (detail!(" À vérifier avant de payer : {}.", r.dit()), Some(r)),
                    IndemniteDePreavis::Licenciement | IndemniteDePreavis::Aucune(_) => (detail!(""), None),
                };
                // L1234-5 : « indemnité de congés payés comprise ».
                let paye = m * salaire;
                let conges = conges_non_effectues(ctx, e, emploi, &fin, (jours, non_effectue.as_ref()), paye.au_centime(), &mut stc)?;
                let indemnite = &regles.preavis.indemnite_compensatrice.principe.source;
                let selon = raison.into_iter().fold(Selon::from(indemnite), |s, r| s.avec(r)).avec(&duree.selon).avec(&conges);
                stc.avertissements.push(
                    Avis::avertir(dit!("Préavis non effectué : {}, payés {}.", temps, euros(paye)), selon)
                        .en_detail(detail!("{} Ses congés : {}.{}", duree.dit, conges.dit(), cas)),
                );
            }
            None => {
                // Un preavis a zero n'est pas un preavis de zero mois : il n'y en a pas.
                let sans = permanents::raison_sans_preavis(motif, !nat.duree_indeterminee)?;
                stc.avertissements.push(match (sans, duree.pourquoi) {
                    (Some(r), _) => Avis::info(dit!("Pas de préavis à payer : {}.", r.dit()), &r),
                    (None, None) if matches!(temps, Some(TempsDePreavis::Jours(_))) => {
                        Avis::info(dit!("Pas de préavis à payer : l'ancienneté du salarié n'en donne encore aucun jour."), &duree.selon).en_detail(duree.dit)
                    }
                    (None, pourquoi) => {
                        let avis = Avis::info(dit!("Pas de préavis à payer pour ce motif."), &duree.selon);
                        match pourquoi {
                            Some(p) => avis.en_detail(p),
                            None => avis,
                        }
                    }
                });
            }
        }
    }

    // --- le delai de prevenance d'une fin d'essai a l'initiative de l'employeur (L1221-25)
    delai_de_prevenance(ctx, au, e, emploi, deja, &fin, salaire, motif, &nat, &qui, compagnie.premier_engagement(salarie_de(e)?), &mut stc)?;

    // --- l'indemnite de rupture, et laquelle depend du motif
    let absence = || absence_qui_deplace_la_reference(ctx, compagnie, au, e, &fin);
    indemnite_de_rupture(ctx, compagnie, au, e, emploi, mois, &absence, anciennete_de_l_indemnite, motif, &nat, &mut stc)?;

    // --- le type de preavis que le signalement declarera (S21.G00.63.001) et ce que ce solde verse : le
    // signalement refuse un desaccord (`fctu::generer`) ; le solde le dit des la saisie.
    if let Some(type_preavis) = e.preavis.as_ref().map(|p| p.genre) {
        let codes = droit::preavis::codes_52_de_l_indemnite_de_preavis()?;
        let mut versees = Vec::new();
        for l in &stc.lignes {
            let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
            if let Some(c) = r.dsn_bloc52.filter(|c| codes.contains(c)) {
                versees.push((c, r.libelle));
            }
        }
        if let Some(pourquoi) = droit::preavis::desaccord_du_preavis(type_preavis, &versees)? {
            stc.avertissements.push(Avis::avertir(dit!("Type de préavis : {}.", pourquoi.dit()), &pourquoi));
        }
    }
    if let Some(c) = &stc.conges {
        if let Some(avis) = c.avis()? {
            stc.avertissements.insert(c.rang_de_son_avis, avis);
        }
    }
    Ok((stc.lignes, stc.avertissements))
}

/// L1221-25 : l'employeur qui met fin a l'essai (034) previent le salarie dans un delai qui depend de sa presence ; s'il
/// ne l'a pas respecte, le salarie a droit, sauf faute grave, a une indemnite egale aux salaires qu'il aurait percus
/// jusqu'a l'expiration du delai, « indemnité compensatrice de congés payés comprise » (`preavis.delai_de_prevenance`).
/// La ligne : la part du delai apres la fin du contrat, le salaire de chaque mois pour ses heures
/// (`droit::periodes::part_du_mois`) ; DSN 52 « 017 ». Les conges que ces jours acquierent (`conges_du_delai`) s'ajoutent
/// a l'indemnite compensatrice de conges payes du solde.
fn delai_de_prevenance(
    ctx: &Contexte, au: &AuMois, e: &Carte, emploi: &EmploiEngagement, deja: &[LignePaie], fin: &socle::date::Jour, salaire: MontantUnitaire, motif: Option<MotifDeRupture>, nat: &Nature,
    qui: &str, premier: R<Option<socle::date::Jour>>, stc: &mut Solde,
) -> R<()> {
    let Some(regle) = permanents::regle_du_delai_de_prevenance(motif)? else {
        return Ok(());
    };
    let texte = &regle.indemnite.source;
    // Un CDD : seulement s'il stipule une periode d'essai d'au moins une semaine (L1221-25, renvoi a L1242-10).
    if !nat.duree_indeterminee {
        let minimum = &regle.essai_d_un_cdd;
        let Some(essai) = e.periode_essai_jours else {
            return Err(socle::echec::cle(socle::mots!(
                "{} : la compagnie met fin à la période d'essai de ce CDD. Dites combien de jours elle dure : à partir de {}, \
                 la compagnie doit prévenir le salarié à l'avance.",
                qui,
                minimum.duree.nombre()
            ), "periode_essai_jours").selon(droit::avis::Selon::from(&minimum.source)));
        };
        if !minimum.duree.retient(essai) {
            stc.avertissements.push(Avis::info(dit!("Période d'essai de {}, moins de {} : pas de délai de prévenance.", essai, minimum.duree.nombre()), &minimum.source));
            return Ok(());
        }
    }
    if e.faute_grave == Some(true) {
        stc.avertissements.push(Avis::info(dit!("Fin de période d'essai pour faute grave : pas d'indemnité du délai de prévenance."), texte));
        return Ok(());
    }
    let Some(notification) = e.notification_rupture else {
        return Err(socle::echec::cle(socle::mots!(
            "{} : la compagnie met fin à sa période d'essai. Dites quel jour elle l'a prévenu (« Notifiée le ») : le délai \
             de prévenance se compte depuis ce jour.",
            qui
        ), "notification_rupture").selon(droit::avis::Selon::from(texte)));
    };
    let debut = debut_de(e)?;
    if notification < debut || notification > *fin {
        return Err(socle::refus!(
            "{} : la notification de la rupture ({}) doit tomber entre le début ({}) et la fin ({}) du contrat.",
            qui,
            notification.iso(),
            debut.iso(),
            fin.iso()
        ));
    }
    let delai = permanents::delai_de_prevenance(&debut, &notification)?;
    let compte = detail!(
        "Fin de période d'essai notifiée le {}, après {} de présence : le délai de prévenance est de {}, jusqu'au {}.",
        notification.jj_mm_aaaa(),
        delai.presence_jours,
        delai.texte,
        delai.expiration.jj_mm_aaaa()
    );
    if delai.expiration <= *fin {
        stc.avertissements.push(Avis::info(dit!("Délai de prévenance respecté : le contrat finit le {}, rien à payer.", fin.jj_mm_aaaa()), texte).en_detail(compte));
        return Ok(());
    }
    // La part non effectuee : du lendemain de la fin au dernier jour du delai.
    let non_effectue = Periode::du_au(fin.lendemain()?, delai.expiration)?;
    let (fraction, jours) = salaire_apres_la_fin(ctx, au, e, &non_effectue, premier)?;
    stc.lignes.push(ligne(&regle.indemnite.rubrique, PaiementDeLigne::PartDuMois(fraction, salaire)));
    let montant = (fraction * salaire).au_centime();
    let conges = conges_non_effectues(ctx, e, emploi, fin, (jours_acquis(&non_effectue)?, Some(&non_effectue)), montant, stc)?;
    let avantages = avantages_du_mois(ctx, deja)?;
    let avantages = if avantages.is_empty() {
        detail!("")
    } else {
        detail!(" Le bulletin de ce mois porte {} : ajoutez à la main la part qui revient aux jours du délai.", avantages.join(", "))
    };
    stc.avertissements.push(
        Avis::avertir(dit!("Délai de prévenance non effectué : {} de travail, payés {}.", en_jours(jours), euros(montant)), Selon::from(texte).avec(&conges)).en_detail(detail!(
            "{} Le contrat finit le {}. Ses congés : {}.{} Le décompte de la présence et du délai est une lecture.",
            compte,
            fin.jj_mm_aaaa(),
            conges.dit(),
            avantages
        )),
    );
    Ok(())
}

/// CE QUE LE SALARIE AURAIT GAGNE PENDANT `periode`, des jours qui suivent la fin de son contrat : la part de son salaire
/// mensuel, et les jours travailles. Le salaire de chaque mois traverse, pour ses heures (`droit::periodes::part_du_mois`,
/// l'horaire reel du mois) : les « salaires et avantages que le salarié aurait perçus s'il avait accompli son travail »
/// (L1221-25, L1234-5).
fn salaire_apres_la_fin(ctx: &Contexte, au: &AuMois, e: &Carte, periode: &Periode, premier: R<Option<socle::date::Jour>>) -> R<(Coefficient, Jours)> {
    let debut = debut_de(e)?;
    let (mut fraction, mut jours) = (Coefficient::ZERO, Jours::ZERO);
    for mois_de_j in periode.mois() {
        let Some(dans_le_mois) = periode.croise(&Periode::du_mois(mois_de_j)) else { continue };
        let horaire = crate::conges::horaire_du_mois(ctx, au, salarie_de(e)?, &debut, premier.clone(), mois_de_j)?;
        let part = droit::periodes::part_du_mois(&dans_le_mois, mois_de_j, droit::periodes::RegleDuMoisIncomplet::HoraireReel, &horaire)?;
        fraction += part.fraction;
        jours += part.jours;
    }
    Ok((fraction, jours))
}

/// LE SALAIRE D'UN JOUR OUVRABLE au maintien (L3141-24, II) : le salaire mensuel `salaire` reparti sur les jours
/// ouvrables du mois entier `mois` (`droit::conges::jours_ouvrables`). Un mois en compte toujours (six jours par semaine,
/// hors les feries chomes) : aucun est un defaut du calendrier, qui remonte.
pub(crate) fn salaire_d_un_jour_ouvrable(salaire: MontantUnitaire, mois: Mois, chomes: Option<droit::fiche::JoursFeriesChomes>) -> R<Par<Montant, JoursOuvrables>> {
    let jours = NonNul::de(jours_ouvrables(&Periode::du_mois(mois), chomes)?).ok_or_else(|| socle::refus!(socle::du_logiciel!("Le mois {} n'a aucun jour ouvrable."), mois))?;
    Ok(salaire.d_une_unite().par(jours))
}

/// LES CONGES D'UN TEMPS PAYE SANS ETRE EFFECTUE : le delai de prevenance (L1221-25) et le preavis (L1234-5) sont payes
/// « indemnité compensatrice de congés payés comprise ». Les `jours` que ce temps aurait acquis (L3141-3), du lendemain de la
/// fin a son terme (`None` : une fraction de mois), et ce qu'il paie (`montant`) entrent dans le seul compte du solde
/// (`CongesDuSolde`), dont la ligne se refait. Un salarie dont la caisse des Conges Spectacles paie les conges n'en a pas chez l'employeur (L3141-30). Rend ce qui le dit, avec ses textes.
fn conges_non_effectues(ctx: &Contexte, e: &Carte, emploi: &EmploiEngagement, fin: &socle::date::Jour, (jours, periode): (JoursOuvrables, Option<&Periode>), montant: Montant, stc: &mut Solde) -> R<Raison> {
    if crate::calcul::saisie_declaree_a_la_caisse_des_conges(ctx, e, emploi, fin)? {
        return Ok(Raison::de(dit!("la caisse des Congés Spectacles les paie"), &textes()?.conges_par_la_caisse));
    }
    let Some(conges) = &mut stc.conges else {
        return Ok(Raison::de(dit!("un CDI suit et garde ses jours"), &textes()?.conges_d_un_cdd_suivi_d_un_cdi));
    };
    let retenu = |i: &Option<droit::conges::IndemniteDesJours>| -> Montant { i.iter().map(|x| x.retenu).sum() };
    let (jours_d_avant, d_avant) = conges.dus()?;
    // Dans la periode de reference du contrat, ces semaines s'ajoutent aux siennes (L3141-4) ; passe sa fin, une autre s'ouvre, avec
    // son propre maximum.
    match periode.filter(|p| p.fin() <= conges.compteur.periode.fin()) {
        Some(p) => {
            conges.gagnes = conges.gagnes.et(crate::conges::CongesGagnes::sans_travail(jours, p));
            conges.compteur.acquis = conges.gagnes.jours()?;
        }
        None => conges.compteur.acquis += jours,
    }
    conges.compteur.remuneration_periode += montant;
    let (jours_dus, dus) = conges.poser(&mut stc.lignes)?;
    let (jours, montant) = (jours_dus - jours_d_avant, retenu(&dus) - retenu(&d_avant));
    let regles = permanents::regles()?;
    let selon = Selon::from(&regles.conges_payes.acquisition.source).avec(&regles.conges_payes.indemnisation.source);
    Ok(match (jours.est_nul(), montant.est_nul()) {
        (_, true) => Raison::de(dit!("ce temps n'ajoute rien à l'indemnité de ses congés"), selon.avec(&regles.conges_payes.arrondi.source)),
        (true, false) => Raison::de(dit!("ce temps ajoute {} à l'indemnité de ses congés", euros(montant)), selon),
        (false, false) => Raison::de(dit!("ce temps fait gagner {}, payés {} avec ses congés non pris", en_jours(jours), euros(montant)), selon),
    })
}

/// Les avantages en nature que les lignes du mois `deja` portent (leur libelle).
fn avantages_du_mois(ctx: &Contexte, deja: &[LignePaie]) -> R<Vec<String>> {
    let mut out = Vec::new();
    for l in deja {
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        if r.nature == droit::catalogue::NatureDeRubrique::AvantageNature {
            out.push(r.libelle);
        }
    }
    Ok(out)
}

/// Ce que la convention donne pour une rupture qui n'est pas un licenciement : de `bas` a `haut` (egaux quand le texte n'a
/// qu'une lecture), pourquoi elle n'en donne pas, ses textes, et le delai de prevenance d'une retraite.
struct Conventionnelle {
    releve: bool,
    bas: Option<Montant>,
    haut: Option<Montant>,
    pourquoi: Option<Detail>,
    prevenance: Option<socle::date::Duree<socle::date::EnMois>>,
    selon: Selon,
}

impl Conventionnelle {
    fn de_la_retraite(r: clauses::Retraite) -> Conventionnelle {
        Conventionnelle { releve: r.releve, bas: r.bas, haut: r.haut, pourquoi: r.pourquoi, prevenance: r.prevenance, selon: r.selon }
    }
}

/// Les textes de l'indemnite que la loi donne a cette fin de contrat.
fn textes_de_la_fin(fin: permanents::FinDeCdi) -> R<Selon> {
    let regles = permanents::regles()?;
    Ok(match fin {
        permanents::FinDeCdi::RuptureConventionnelle => Selon::from(&regles.rupture_conventionnelle.indemnite.source),
        permanents::FinDeCdi::MiseALaRetraite => Selon::from(&regles.mise_a_la_retraite.indemnite.source).avec(textes_du_licenciement(false)?),
        permanents::FinDeCdi::DepartALaRetraite => {
            let depart = &regles.depart_a_la_retraite;
            let selon = Selon::from(&depart.indemnite.source).avec(&depart.salaire_de_reference.source);
            depart.paliers.iter().fold(selon, |s, palier| s.avec(&palier.source))
        }
    })
}

/// Les textes `selon` d'une indemnite, avec ceux qui prennent le salaire d'avant l'absence quand une `absence` en cours a la
/// fin deplace le salaire de reference.
fn avec_l_absence(selon: &Selon, absence: &dyn Fn() -> R<Option<socle::date::Jour>>) -> R<Selon> {
    Ok(match absence()? {
        Some(_) => selon.clone().avec(&textes()?.salaire_d_avant_une_absence),
        None => selon.clone(),
    })
}

/// Les textes de l'indemnite de licenciement que la loi donne, ou de l'indemnite speciale de l'inaptitude (`speciale`).
fn textes_du_licenciement(speciale: bool) -> R<Selon> {
    let licenciement = &permanents::regles()?.indemnite_licenciement;
    let selon = licenciement.tranches.iter().fold(Selon::from(&licenciement.droit.source), |s, tranche| s.avec(&tranche.source));
    Ok(match speciale {
        true => Selon::from(&textes()?.indemnite_speciale_d_inaptitude).avec(selon),
        false => selon.avec(&licenciement.salaire_de_reference.source),
    })
}

/// Ce que la fin d'un contrat ouvre au salarie, selon sa cause : licenciement,
/// rupture conventionnelle (043), mise a la retraite (038), depart (039).
/// `absence` : le premier jour de l'absence en cours a la fin qui deplace le salaire de reference (arret pour sa sante,
/// conge parental a temps plein, conge parental a temps partiel que la carte dit : `absence_qui_deplace_la_reference`), que le salaire de reference lit quand il est demande.
fn indemnite_de_rupture(
    ctx: &Contexte,
    compagnie: &VariablesDeLaCompagnie,
    au: &AuMois,
    e: &Carte,
    emploi: &EmploiEngagement,
    mois: Mois,
    absence: &dyn Fn() -> R<Option<socle::date::Jour>>,
    anciennete: Anciennete,
    motif: Option<MotifDeRupture>,
    nat: &Nature,
    stc: &mut Solde,
) -> R<()> {
    let qui = qui(ctx, e);
    let Some((fin_cdi, rubrique_sec)) = permanents::rupture(motif)? else {
        return indemnite_de_licenciement(ctx, compagnie, au, e, emploi, mois, absence, anciennete, motif, nat, stc);
    };
    if !nat.duree_indeterminee {
        return Err(socle::refus!(
            "{} : motif de rupture {} ({}) sur un {}. Ces ruptures-là sont \
             celles d'un contrat à durée INDETERMINEE -- leurs articles sont \
             au titre III du livre II, qui ne traite que de lui.",
            qui,
            match motif {
                Some(m) => m.to_string(),
                None => "non dit".to_string(),
            },
            fin_cdi.cle().replace('_', " "),
            nat.libelle
        ));
    }
    // Le depart a la retraite prend ses mois a la lettre de D1237-2 ; la rupture conventionnelle et la mise a la
    // retraite renvoient a l'indemnite de licenciement, arret compris (`permanents::mois_du_salaire_de_reference`).
    let a_la_lettre = || -> R<Option<socle::date::Jour>> { Ok(None) };
    let absence: &dyn Fn() -> R<Option<socle::date::Jour>> =
        if fin_cdi == permanents::FinDeCdi::DepartALaRetraite { &a_la_lettre } else { absence };
    let mut lue = None;
    let mut retenu = || -> R<Montant> { Ok(salaire_de_reference(&mut lue, ctx, compagnie, e, mois, absence)?.retenu) };
    let mut rubrique = rubrique_sec.clone();
    // Le montant verse, que la case dit : celui de la convention signee, pour une rupture conventionnelle.
    let saisi = e.indemnite_licenciement;
    let mut impot = Exoneration::LeDu;
    // Ce que la CSG laisse, quand c'est plus que le du.
    let mut csg_laisse = Montant::ZERO;
    let mut dite_par_la_compagnie = false;
    let idcc = idcc(ctx);
    let prof = profil(ctx, e, emploi)?;
    let (mut conv_bas, mut conv_haut): (Option<Montant>, Option<Montant>) = (None, None);
    let selon_la_loi = textes_de_la_fin(fin_cdi)?;
    let mut supplement_rub = format!("{}_conventionnelle", rubrique_sec);
    // Le palier de la loi (en annees) et ses mois de salaire, au depart a la retraite.
    let mut palier: Option<(Anciennete, socle::grandeurs::MoisDeSalaire)> = None;
    let (legale, quoi, c): (permanents::IndemniteLegale, &str, Conventionnelle);

    if fin_cdi == permanents::FinDeCdi::DepartALaRetraite {
        let depart = permanents::indemnite_depart_retraite(anciennete, &mut retenu)?;
        palier = depart.palier.filter(|p| *p != Anciennete::ZERO).map(|p| (p, depart.mois));
        legale = permanents::IndemniteLegale { montant: depart.montant, du: depart.du, pourquoi: depart.pourquoi, annees: None };
        quoi = "départ à la retraite";
        c = Conventionnelle::de_la_retraite(clauses::indemnite_de_retraite(idcc, clauses::Section::DepartALaRetraite, anciennete, age(ctx, e)?, &mut retenu)?);
    } else if fin_cdi == permanents::FinDeCdi::MiseALaRetraite {
        legale = permanents::indemnite_mise_a_la_retraite(anciennete, &mut retenu)?;
        quoi = "mise à la retraite";
        stc.avertissements.push(
            Avis::avertir(dit!("Mise à la retraite : vérifiez la condition d'âge, sinon c'est un licenciement."), &textes()?.mise_a_la_retraite_sans_l_age)
                .et_selon(&permanents::regles()?.mise_a_la_retraite.age.source)
                .en_detail(detail!("Le logiciel ne la vérifie pas.")),
        );
        annexe_dite(&prof)?;
        let mise = clauses::indemnite_de_retraite(idcc, clauses::Section::MiseALaRetraite, anciennete, age(ctx, e)?, &mut retenu)?;
        let vise = prof.categorie == Some(droit::fiche::CategorieConventionnelle::CadreDeDirection) && ctx.entreprise.annexe_convention.dite() == Some(&droit::fiche::AnnexeConvention::A1);
        if vise && mise.cadre_de_direction.is_some_and(|demande| demande.atteintes(anciennete)) {
            stc.avertissements.push(
                Avis::avertir(
                    dit!("Cadre de direction : si l'indemnité de votre convention, en mois de salaire minimum, dépasse celle de la loi, écrivez-la dans « {} ».", crate::carte::libelle(LA_CASE)),
                    &mise.selon,
                )
                .en_detail(detail!("Votre convention ne dit pas de quel salaire minimum il s'agit : le logiciel compte ce que la loi donne.")),
            );
            dite_par_la_compagnie = true;
        }
        c = Conventionnelle::de_la_retraite(mise);
    } else {
        let rc = permanents::indemnite_rupture_conventionnelle(anciennete, &mut retenu)?;
        if let (Some(_), Some(pourquoi)) = (rc.plancher, &rc.pourquoi) {
            stc.avertissements.push(Avis::info(dit!("Rupture conventionnelle : {}.", pourquoi.dit()), pourquoi));
        }
        legale = permanents::IndemniteLegale { montant: du_ou_rien(rc.plancher), du: rc.plancher.is_some(), pourquoi: rc.pourquoi, annees: None };
        quoi = "rupture conventionnelle";
        supplement_rub = "indemnite_rupture_conventionnelle_supplement".into();
        // 3090, art. 7.6 : le plancher est l'indemnite CONVENTIONNELLE de
        // licenciement, et non celle du code du travail.
        let lic = indemnite_conventionnelle(ctx, e, emploi, anciennete, &mut retenu, motif)?;
        let licenciement = permanents::indemnite_licenciement(anciennete, &mut retenu, motif)?;
        let au_moins = plus_grand(if licenciement.du { licenciement.montant } else { Montant::ZERO }, if lic.du { du_ou_rien(lic.haut) } else { Montant::ZERO });
        impot = Exoneration::DansLaLimite { au_moins, alinea: Alinea::RuptureConventionnelle };
        let rc_sec = clauses::releve(idcc)?.and_then(|r| r.rupture_conventionnelle);
        // Une convention sans montant propre a la rupture conventionnelle : « on retient par défaut [...] le montant de l'indemnité
        // conventionnelle de licenciement » (BOSS, Indemnites de rupture, § 990, exemple 2).
        if rc_sec.is_none() {
            csg_laisse = au_moins;
        }
        let mut cc = Conventionnelle { releve: lic.releve, bas: None, haut: None, pourquoi: lic.pourquoi, prevenance: None, selon: lic.selon };
        if lic.du && rc_sec.is_some() {
            cc.bas = lic.bas;
            cc.haut = lic.haut;
        }
        c = cc;
    }
    if c.releve {
        conv_bas = c.bas;
        conv_haut = c.haut;
    }
    let selon_les_deux = selon_la_loi.avec(&c.selon);
    // Une indemnite legale qui n'est pas due dit pourquoi (`permanents`).
    let pourquoi_legal = || legale.pourquoi.as_ref().ok_or_else(|| socle::refus!("{} : l'indemnité légale de {} n'est pas due et ne dit pas pourquoi", qui, quoi));

    let du_legal = legale.du;
    let m_legal = if du_legal { legale.montant } else { Montant::ZERO };
    let bas = plus_grand(m_legal, du_ou_rien(conv_bas.filter(|b| !b.est_nul())));
    let mut haut = plus_grand(m_legal, du_ou_rien(conv_haut.filter(|b| !b.est_nul())));
    // La convention donne un montant que le logiciel ne sait pas compter : ce que la case dit est du.
    if let (true, Some(saisi)) = (dite_par_la_compagnie, saisi) {
        haut = plus_grand(haut, saisi);
    }
    let du = du_legal || bas > Montant::ZERO;
    let convention = ce_que_dit_la_convention(c.releve, conv_bas, conv_haut, m_legal, c.pourquoi.as_ref());

    if fin_cdi == permanents::FinDeCdi::MiseALaRetraite {
        impot = Exoneration::DansLaLimite { au_moins: haut, alinea: Alinea::MiseALaRetraite };
    }
    let montant = match saisi {
        Some(saisi) => saisi,
        None => bas,
    };
    if saisi.is_some() {
        if montant < bas {
            stc.avertissements.push(
                Avis::avertir(dit!("Indemnité de {} : {} saisis, le minimum est de {}.", quoi, euros(montant), euros(bas)), &selon_les_deux)
                    .en_detail(detail!("La loi donne {}. {}", euros(m_legal), convention)),
            );
        }
    } else if let (Some(cb), Some(ch)) = (conv_bas, conv_haut) {
        if cb != ch && ch > m_legal && fin_cdi != permanents::FinDeCdi::RuptureConventionnelle {
            stc.avertissements.push(deux_lectures(cb, ch, bas, &c.selon).en_detail(detail!("La loi donne {}.", euros(m_legal))));
        }
    }

    if !du && saisi.is_none() {
        stc.avertissements.push(Avis::info(dit!("Pas d'indemnité de {} : {}.", quoi, pourquoi_legal()?.dit()), pourquoi_legal()?).et_selon(&c.selon).en_detail(convention));
        return Ok(());
    }
    if fin_cdi == permanents::FinDeCdi::RuptureConventionnelle && saisi.is_none() {
        // Le montant est celui de la convention signee, que le moteur n'a pas.
        stc.avertissements.push(
            Avis::avertir(dit!("Rupture conventionnelle : écrivez le montant convenu dans « {} », {} au moins.", crate::carte::libelle(LA_CASE), euros(bas)), &selon_les_deux)
                .en_detail(detail!("La loi donne {}. {}", euros(m_legal), convention)),
        );
        return Ok(());
    }
    let mut imposable = false;
    if fin_cdi == permanents::FinDeCdi::RuptureConventionnelle {
        // Deux rubriques pour une seule indemnite : l'impot depend d'un fait du salarie.
        // « En droit à la retraite » est une case a cocher : decochee, il ne l'est pas, et l'indemnite n'est pas
        // imposable (CGI 80 duodecies 6°) ; cochee, elle l'est.
        imposable = droit::fiche::cochee(e.en_droit_a_la_retraite);
        if imposable {
            rubrique = const { droit::catalogue::CodeDeRubrique::du_moteur("indemnite_rupture_conventionnelle_imposable") };
            supplement_rub = "indemnite_rupture_conventionnelle_supplement_imposable".into();
        }
    }
    if montant <= Montant::ZERO {
        // Zero, ecrit dans la case : rien n'est verse, et l'avis ci-dessus dit ce qui est du.
        if saisi.is_some() {
            return Ok(());
        }
        stc.avertissements.push(Avis::info(dit!("Pas d'indemnité de {} : {}.", quoi, pourquoi_legal()?.dit()), pourquoi_legal()?).et_selon(&c.selon).en_detail(convention));
        return Ok(());
    }
    let rubriques = RubriquesDuDu { legale: rubrique, supplement: droit::catalogue::CodeDeRubrique::lire(&supplement_rub)? };
    let due = plus_petit(montant, haut);
    let supplement = if fin_cdi == permanents::FinDeCdi::DepartALaRetraite {
        // Une indemnite de depart cotise et s'impose entiere, comme ce que la compagnie verse au-dela.
        let au_dela = montant - due;
        if au_dela > Montant::ZERO {
            stc.lignes.push(LignePaie::du_mois(au, droit::catalogue::RubriqueDuMois::IndemniteAuDelaDuDuSoumise, PaiementDeLigne::une_fois(droit::catalogue::Unite::Forfait, courte(au_dela))));
        }
        rubriques.verser(ctx, due, m_legal, stc)?
    } else {
        let avis = if c.releve { Vec::new() } else { vec![convention_inconnue()?] };
        partager(ctx, compagnie, au, e, mois, Versee { quoi, total: montant, m_legal, du: due, csg_laisse: plus_grand(due, plus_petit(montant, csg_laisse)), impot, imposable, avis }, &rubriques, stc)?
    };
    if !du {
        // Ni la loi ni la convention n'en doivent : pas de salaire de reference a dire.
        return Ok(());
    }
    let reference = salaire_de_reference(&mut lue, ctx, compagnie, e, mois, absence)?;
    let palier = match palier {
        Some((ans, mois)) => format!(", palier de {} ans de la loi, {} mois de salaire", ans.ans_revolus_dits(), mois.ecrits_sans_zero()),
        None => String::new(),
    };
    let selon = avec_l_absence(&selon_les_deux, absence)?;
    stc.avertissements.push(Avis::info(dit!("Indemnité de {} : {}.", quoi, euros(montant)), selon).en_detail(detail!(
        "{} mois d'ancienneté{}, salaire de référence {} ({}). La loi donne {}. {}{}",
        anciennete.au_demi_mois_superieur().mois_dits(),
        palier,
        euros(reference.retenu),
        reference.regle,
        euros(m_legal),
        convention,
        supplement_dit(supplement)
    )));
    if let Some(prevenance) = c.prevenance.filter(|_| fin_cdi != permanents::FinDeCdi::RuptureConventionnelle) {
        stc.avertissements.push(
            Avis::avertir(dit!("Votre convention demande de prévenir {} avant le départ à la retraite, par lettre recommandée.", prevenance), &c.selon)
                .en_detail(detail!("Le logiciel ne le vérifie pas.")),
        );
    }
    Ok(())
}

/// Ce que la convention dit d'une indemnite de fin de contrat, a cote des `m_legal` de la loi ; `bas` vide, elle n'en doit pas.
fn ce_que_dit_la_convention(releve: bool, bas: Option<Montant>, haut: Option<Montant>, m_legal: Montant, pourquoi: Option<&Detail>) -> Detail {
    match (releve, bas, pourquoi) {
        (false, _, Some(p)) => detail!("Seule la loi est calculée : {}.", p),
        (false, _, None) => detail!("Seule la loi est calculée."),
        (true, None, Some(p)) => detail!("Votre convention n'ouvre rien ici : {}.", p),
        (true, None, None) => detail!("Votre convention n'ouvre rien ici."),
        (true, Some(bas), _) => match haut.filter(|h| *h != bas) {
            Some(haut) => detail!("Votre convention donne de {} à {} selon la lecture.", euros(bas), euros(haut)),
            None if bas == m_legal => detail!("Votre convention donne la même chose."),
            None if bas > m_legal => detail!("Votre convention donne {}, et c'est elle qui s'applique.", euros(bas)),
            None => detail!("Votre convention donne moins ({}) : la loi s'applique.", euros(bas)),
        },
    }
}

/// Une clause qui se lit de deux facons, de `bas` a `haut` : le logiciel verse `verse`, et dit ou ecrire plus.
fn deux_lectures(bas: Montant, haut: Montant, verse: Montant, selon: &Selon) -> Avis {
    Avis::avertir(
        dit!(
            "Votre convention se lit de deux façons, de {} à {} : {} sont versés. Pour verser plus, écrivez-le dans « {} ».",
            euros(bas),
            euros(haut),
            euros(verse),
            crate::carte::libelle(LA_CASE)
        ),
        selon,
    )
}

fn supplement_dit(supplement: Montant) -> String {
    match supplement > Montant::ZERO {
        true => format!(" Le supplément de {} se déclare à part, sous son code conventionnel.", euros(supplement)),
        false => String::new(),
    }
}

/// Le motif `motif` est-il celui d'un licenciement : ceux que la norme admet avec son indemnite (CCH-24 de S21.G00.52.001),
/// et la faute lourde, qui n'en donne pas. Vide, la carte ne dit pas le contraire de sa case « Indemnité de rupture ».
fn est_un_licenciement(motif: Option<MotifDeRupture>) -> R<bool> {
    Ok(motif == Some(MotifDeRupture::LicenciementFauteLourde)
        || permanents::code_52_permis(Some(droit::type_de_prime::TypeDePrime::LicenciementLegal), motif)?.is_none())
}

/// La case de la carte ou s'ecrit l'indemnite versee, quelle que soit la fin du contrat.
const LA_CASE: crate::saisie::Champ = crate::saisie::Champ::IndemniteLicenciement;

fn convention_inconnue() -> R<Avis> {
    Ok(Avis::avertir(dit!("L'indemnité de votre convention n'est pas connue ici : envoyez-nous son texte, la CSG peut baisser."), &textes()?.clauses_de_la_convention)
        .en_detail(detail!("Si elle donne plus que la loi, la CSG ne porte pas sur ce qu'elle ajoute, et le logiciel la compte. « Un problème, une idée ? » nous l'envoie.")))
}

/// CE QUE L'IMPOT EXONERE D'UNE INDEMNITE DE FIN DE CONTRAT (CGI, art. 80 duodecies, 1).
#[derive(Clone, Copy)]
enum Exoneration {
    /// Une fin de contrat que la loi ne nomme pas (la demission : BOSS, Indemnites de rupture, § 1790) : le du seul.
    LeDu,
    /// Une indemnite que la loi nomme : le plus haut de trois montants, `au_moins` (ce que la loi ou la convention donne), la moitie
    /// de l'indemnite, deux fois le brut de l'annee civile d'avant ; ces deux derniers dans la limite de six plafonds annuels, de
    /// cinq pour une mise a la retraite.
    DansLaLimite { au_moins: Montant, alinea: Alinea },
}

/// L'alinea de l'article 80 duodecies, 1, qui exonere une indemnite.
#[derive(Clone, Copy, PartialEq)]
enum Alinea {
    Licenciement,
    MiseALaRetraite,
    RuptureConventionnelle,
}

impl Alinea {
    /// Les textes de ce qu'il exonere.
    fn textes(self, r: &permanents::Regime) -> Selon {
        let limites = Selon::from(&r.impot.source);
        match self {
            Alinea::Licenciement => limites,
            Alinea::MiseALaRetraite => Selon::from(&r.mise_a_la_retraite.source).avec(&r.impot_mise_a_la_retraite.source).avec(limites),
            Alinea::RuptureConventionnelle => Selon::from(&r.rupture_conventionnelle.source).avec(limites),
        }
    }

    /// Les plafonds annuels que cette limite ne passe pas.
    fn plafonds(self, r: &permanents::Regime) -> socle::valeur_de_texte::Fois {
        match self {
            Alinea::Licenciement | Alinea::RuptureConventionnelle => r.impot.plafonds,
            Alinea::MiseALaRetraite => r.impot_mise_a_la_retraite.plafonds,
        }
    }
}

/// Les rubriques ou se verse ce qui est du : la loi, et ce que la convention donne de plus.
struct RubriquesDuDu {
    legale: droit::catalogue::CodeDeRubrique,
    supplement: droit::catalogue::CodeDeRubrique,
}

impl RubriquesDuDu {
    /// Les lignes de `montant`, la loi jusqu'a `m_legal` puis la convention ; rend ce que celle-ci ajoute.
    fn verser(&self, ctx: &Contexte, montant: Montant, m_legal: Montant, stc: &mut Solde) -> R<Montant> {
        let legale = plus_petit(montant, m_legal);
        let supplement = montant - legale;
        for (rubrique, part) in [(&self.legale, legale), (&self.supplement, supplement)] {
            if part > Montant::ZERO {
                stc.lignes.push(ligne_unique(ctx, rubrique, part)?);
            }
        }
        Ok(supplement)
    }
}

/// Une indemnite de fin de contrat a partager (`partager`).
struct Versee<'a> {
    /// Son nom, apres « indemnité de ».
    quoi: &'a str,
    total: Montant,
    m_legal: Montant,
    /// Ce que la loi ou la convention en doivent.
    du: Montant,
    /// Ce que la CSG en laisse : le du, ou, quand rien n'est du, `permanents::indemnite_que_la_csg_laisse` ; pour une rupture
    /// conventionnelle, ce qu'un licenciement aurait donne quand la convention n'a pas de montant propre a elle.
    csg_laisse: Montant,
    impot: Exoneration,
    /// Imposable entiere : la rupture conventionnelle de qui a droit a une pension de retraite.
    imposable: bool,
    /// Ce qui se dit en plus, quand elle passe le du.
    avis: Vec<Avis>,
}

/// CE QUE PAIE UNE INDEMNITE DE FIN DE CONTRAT, de son premier euro au dernier. Jusqu'a ce que la CSG laisse, rien ; puis la CSG
/// et la CRDS seules, sans abattement (CSS L136-1-1, III, 5°, a), jusqu'a ce que les cotisations exonerent : ce que l'impot
/// exonere (`Exoneration`), dans la limite de deux plafonds annuels, et rien quand elle en depasse dix (CSS L242-1, II, 7°) ;
/// puis les cotisations sans l'impot, tant qu'il exonere ; le reste cotise et s'impose (BOSS, Indemnites de rupture,
/// § 60 a 100, 300 a 410 et 940 a 1030, `atelier/reference/sources/boss/boss-indemnites-de-rupture-20260601.txt`). Une faute
/// grave ou lourde n'en prive pas (§ 1710 a 1750). Rend ce que la convention ajoute a la loi dans la part qui ne paie rien.
///
/// Un mois de l'annee d'avant dont la paie n'est pas connue, ou ne se lit pas, ne ferme pas la paie : la limite se compte
/// sur ce qui est connu, et l'avis nomme ce qui manque quand elle fait cotiser quelque chose.
#[allow(clippy::too_many_arguments)]
fn partager(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, au: &AuMois, e: &Carte, mois: Mois, v: Versee, rubriques: &RubriquesDuDu, stc: &mut Solde,
) -> R<Montant> {
    use droit::catalogue::RubriqueDuMois;
    let regles = permanents::regles()?;
    let limites = &regles.regime_des_indemnites_de_rupture;
    let annuel = ctx.plafond_securite_sociale(mois.annee())?.mensuel().sur_l_annee();
    let des_cotisations = limites.cotisations.plafonds.le_montant(annuel);
    let entiere = limites.cotisations_au_premier_euro.plafonds.reportee(|f| f.le_montant(annuel)).retient(v.total);
    let avant = socle::mois::Annee::du_mois(mois).precedente()?;
    let mut lu = None;
    let hors_impot = match v.impot {
        Exoneration::LeDu => v.du,
        Exoneration::DansLaLimite { au_moins, .. } if v.total <= au_moins => v.total,
        Exoneration::DansLaLimite { au_moins, alinea } => {
            let annee = lu.insert(brut_de_l_annee(ctx, compagnie, e, avant)?);
            let limite = plus_grand(v.total.fois_taux(limites.impot.part_de_l_indemnite).au_centime(), limites.impot.annees_de_brut.le_montant(annee.brut).au_centime());
            plus_petit(v.total, plus_grand(au_moins, plus_petit(limite, alinea.plafonds(limites).le_montant(annuel))))
        }
    };
    let hors_cotisations = if entiere { Montant::ZERO } else { plus_petit(hors_impot, des_cotisations) };
    let hors_csg = plus_petit(v.csg_laisse, hors_cotisations);
    let csg_seule = hors_cotisations - hors_csg;
    // Ou commence ce qui cotise et s'impose.
    let debut = if v.imposable { hors_cotisations } else { hors_impot };
    let cotise_sans_s_imposer = debut - hors_cotisations;
    let soumise = v.total - debut;
    // Avant huit mois d'anciennete, une rupture conventionnelle doit une indemnite que rien n'exonere en entier.
    let due_et_soumise = match v.impot {
        Exoneration::DansLaLimite { alinea: Alinea::RuptureConventionnelle, .. } => plus_grand(Montant::ZERO, v.du - debut),
        _ => Montant::ZERO,
    };
    // Ce qui ne paie rien : le du sous ses rubriques, et ce que personne ne doit sous la sienne (imposable, elle n'a que celle
    // du supplement conventionnel).
    let du_sans_csg = if v.imposable { hors_csg } else { plus_petit(hors_csg, v.du) };
    let sans_csg = hors_csg - du_sans_csg;
    let supplement = rubriques.verser(ctx, du_sans_csg, v.m_legal, stc)?;
    // Ce que la loi ou la convention doit se declare sous le code de l'indemnite due, meme quand il cotise (fiche net-entreprises
    // 2698, exemple 2 : 97 333 € dus, entiers en 007, 008 et 021).
    let due_et_cotise = match v.impot {
        Exoneration::DansLaLimite { alinea: Alinea::MiseALaRetraite, .. } => Montant::ZERO,
        _ => plus_petit(cotise_sans_s_imposer, plus_grand(Montant::ZERO, v.du - hors_cotisations)),
    };
    let au_dela = if v.imposable { RubriqueDuMois::IndemniteAuDelaImposable } else { RubriqueDuMois::IndemniteAuDelaDuDu };
    for (rubrique, montant) in [
        (RubriqueDuMois::IndemniteSansCsg, sans_csg),
        (au_dela, csg_seule),
        (RubriqueDuMois::IndemniteDueAuDelaDesPlafonds, due_et_cotise),
        (RubriqueDuMois::IndemniteAuDelaDesPlafonds, cotise_sans_s_imposer - due_et_cotise),
        (RubriqueDuMois::RuptureConventionnelleSoumise, due_et_soumise),
        (RubriqueDuMois::IndemniteAuDelaDuDuSoumise, soumise - due_et_soumise),
    ] {
        if montant > Montant::ZERO {
            stc.lignes.push(LignePaie::du_mois(au, rubrique, PaiementDeLigne::une_fois(droit::catalogue::Unite::Forfait, courte(montant))));
        }
    }
    if hors_csg == v.total && v.du == v.total {
        return Ok(supplement);
    }
    let alinea = match v.impot {
        Exoneration::LeDu => None,
        Exoneration::DansLaLimite { alinea, .. } => Some(alinea),
    };
    let mut selon = Selon::from(&limites.licenciement_sans_csg.source).avec(&limites.cotisations.source).avec(&limites.cotisations_au_premier_euro.source).avec(match alinea {
        Some(a) => a.textes(limites),
        None => Selon::from(&limites.licenciement_au_dela_soumise.source),
    });
    let mut phrases = vec![match v.total - v.du {
        plus if plus > Montant::ZERO => format!("Elle est de {}, soit {} de plus que ce qui est dû ({}).", euros(v.total), euros(plus), euros(v.du)),
        _ => format!("Elle est de {}.", euros(v.total)),
    }];
    if sans_csg > Montant::ZERO && v.du > Montant::ZERO {
        selon = selon.avec(&textes()?.csg_d_une_rupture_conventionnelle);
        phrases.push(format!(
            "{} ne paient rien, pas même la CSG : votre convention ne fixe pas d'indemnité de rupture conventionnelle, c'est ce qu'un licenciement aurait donné.",
            euros(sans_csg)
        ));
    } else if sans_csg > Montant::ZERO {
        selon = selon.avec(&limites.csg_sans_l_anciennete.source);
        phrases.push(format!(
            "{} ne paient rien, pas même la CSG : c'est ce qu'un licenciement ordinaire aurait donné, ou {} d'un mois de salaire avant {} d'ancienneté.",
            euros(sans_csg),
            limites.csg_sans_l_anciennete.part,
            regles.indemnite_licenciement.droit.anciennete.nombre()
        ));
    }
    if csg_seule > Montant::ZERO && v.imposable {
        selon = selon.avec(&limites.rupture_conventionnelle_en_droit_a_la_retraite.source);
        phrases.push(format!(
            "{} ne paient pas de cotisations, mais s'imposent, parce que la personne a droit à une pension de retraite, et paient la CSG et la CRDS, sans abattement.",
            euros(csg_seule)
        ));
    } else if csg_seule > Montant::ZERO {
        phrases.push(format!("{} ne paient ni impôt ni cotisations, mais la CSG et la CRDS, sans abattement.", euros(csg_seule)));
    }
    if entiere {
        phrases.push(format!(
            "Elle dépasse {} plafonds annuels de la Sécurité sociale ({}) : elle cotise entière.",
            limites.cotisations_au_premier_euro.plafonds.nombre(),
            euros(limites.cotisations_au_premier_euro.plafonds.nombre().le_montant(annuel))
        ));
    } else if hors_impot > des_cotisations {
        phrases.push(format!(
            "Les cotisations n'exonèrent pas plus de {} plafonds annuels de la Sécurité sociale ({}).",
            limites.cotisations.plafonds,
            euros(des_cotisations)
        ));
    }
    if cotise_sans_s_imposer > Montant::ZERO {
        phrases.push(format!("{} cotisent sans s'imposer.", euros(cotise_sans_s_imposer)));
    }
    let mut avis = v.avis;
    match (alinea, lu) {
        _ if soumise <= Montant::ZERO => {}
        (None, _) => phrases.push(format!("{} cotisent et s'imposent comme un salaire : cette fin de contrat n'est pas un licenciement.", euros(soumise))),
        (Some(a), Some(annee)) => {
            phrases.push(format!(
                "{} cotisent et s'imposent comme un salaire : la loi exonère au plus {} % de l'indemnité, ou {} fois le brut de {} ({}), ou {}.",
                euros(soumise),
                socle::texte::virgule(limites.impot.part_de_l_indemnite),
                limites.impot.annees_de_brut,
                avant,
                euros(annee.brut),
                if a == Alinea::RuptureConventionnelle { "ce qu'un licenciement aurait donné" } else { "ce qui est dû" }
            ));
            if !annee.inconnus.is_empty() {
                let noms: Vec<String> = annee.inconnus.iter().map(|m| m.libelle(socle::mois::Graphie::Accentuee)).collect();
                avis.push(Avis::avertir(dit!("Importez ses paies de {} : ce qui s'impose peut baisser.", noms.join(", ")), a.textes(limites)));
            }
            phrases.extend(annee.illisibles);
        }
        (Some(_), None) => phrases.push(format!("{} cotisent et s'imposent comme un salaire.", euros(soumise))),
    }
    let phrase = if soumise > Montant::ZERO {
        dit!("Indemnité de {} : {} cotisent et s'imposent.", v.quoi, euros(soumise))
    } else if cotise_sans_s_imposer > Montant::ZERO {
        dit!("Indemnité de {} : {} cotisent sans s'imposer.", v.quoi, euros(cotise_sans_s_imposer))
    } else if csg_seule > Montant::ZERO && v.imposable {
        dit!("Indemnité de {} : {} s'imposent et paient la CSG, sans cotiser.", v.quoi, euros(csg_seule))
    } else if csg_seule > Montant::ZERO {
        dit!("Indemnité de {} : {} paient la CSG, sans cotiser ni s'imposer.", v.quoi, euros(csg_seule))
    } else {
        dit!("Indemnité de {} : {} ne paient rien, pas même la CSG.", v.quoi, euros(sans_csg))
    };
    stc.avertissements.push(Avis::avertir(phrase, selon).en_detail(detail!("{}", phrases.join(" "))));
    stc.avertissements.extend(avis);
    Ok(supplement)
}

/// Ce que le salarie a recu pendant une annee civile (`brut_de_l_annee`).
struct BrutDeLAnnee {
    brut: Montant,
    /// Les mois ou il etait dans la compagnie, dont aucune paie, ou aucun brut, n'est connu.
    inconnus: Vec<Mois>,
    /// Ce que disent les mois qui ne se lisent pas.
    illisibles: Vec<String>,
}

/// LE BRUT VERSE AU SALARIE DE LA CARTE `e` PENDANT L'ANNEE CIVILE `annee` (« la rémunération annuelle brute perçue par le
/// salarié », CGI, art. 80 duodecies, 1, 3°, a). Il est dans la compagnie depuis le jour que sa fiche dit, ou depuis le debut
/// du service de son contrat s'il est plus ancien.
fn brut_de_l_annee(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, e: &Carte, annee: socle::mois::Annee) -> R<BrutDeLAnnee> {
    let fiche = ctx.fiche_lue(salarie_de(e)?)?;
    let (service, sans_contrat) = compagnie.mois_de_service(e)?;
    let service = fiche.date_anciennete.dite().copied().into_iter().fold(service, std::cmp::min).mois_civil();
    let mois = annee.les_mois();
    let v = crate::variables::panier(ctx, compagnie, &fiche.id, mois.iter().copied().collect());
    let (mut brut, mut inconnus, mut illisibles) = (Montant::ZERO, Vec::new(), Vec::new());
    for m in mois {
        let paies = match v.versees(m) {
            Ok(paies) => paies,
            Err(e) => {
                illisibles.push(e.phrase);
                continue;
            }
        };
        brut += paies.iter().filter_map(crate::etats::PaieAnterieure::brut).sum::<Montant>();
        if m >= service && !sans_contrat.contains(&m) && (paies.is_empty() || paies.iter().any(|p| p.brut().is_none())) {
            inconnus.push(m);
        }
    }
    Ok(BrutDeLAnnee { brut, inconnus, illisibles })
}

/// L'indemnite de licenciement (L1234-9, R1234-2) : la loi sous 007, ce que la
/// convention donne de plus sous 021, ce que la compagnie verse au-dela sous 022 (`partager`).
fn indemnite_de_licenciement(
    ctx: &Contexte,
    compagnie: &VariablesDeLaCompagnie,
    au: &AuMois,
    e: &Carte,
    emploi: &EmploiEngagement,
    mois: Mois,
    absence: &dyn Fn() -> R<Option<socle::date::Jour>>,
    anciennete: Anciennete,
    motif: Option<MotifDeRupture>,
    nat: &Nature,
    stc: &mut Solde,
) -> R<()> {
    let saisi = e.indemnite_licenciement;
    if saisi.is_none() && !(nat.duree_indeterminee && motif.is_some()) {
        return Ok(());
    }
    // La rupture de l'apprentissage par lequel commence un CDI n'est pas un licenciement : ni la loi ni la convention ne lui
    // donnent son indemnite (L. 6222-7 et L. 6222-18).
    if saisi.is_none() && motif.is_some_and(|m| nat.rompt_l_apprentissage(m)) {
        return Ok(());
    }
    // L1226-14, al. 1 (atelier/reference/sources/code-du-travail/xml/L1226-14.xml) : l'inaptitude d'origine
    // professionnelle ouvre « une indemnité spéciale de licenciement qui, sauf dispositions conventionnelles plus
    // favorables, est égale au double de l'indemnité prévue par l'article L. 1234-9 », et L1226-16
    // (atelier/reference/sources/code-du-travail/xml/L1226-16.xml) la calcule « sur la base du salaire moyen qui aurait
    // été perçu par l'intéressé au cours des trois derniers mois s'il avait continué à travailler au poste qu'il
    // occupait » : ce salaire remplace celui de référence (R1234-4), la loi compte le double. La convention compte la
    // sienne sur le salaire qu'elle dit, celui des douze ou des trois derniers mois (`salaire_de_reference`) : la plus
    // favorable des deux l'emporte.
    let speciale = motif == Some(MotifDeRupture::InaptitudeProfessionnelle);
    let mut lue = None;
    let legale = if speciale {
        permanents::indemnite_speciale_licenciement(anciennete, &mut || reference_de_l_indemnite(speciale, &mut lue, ctx, compagnie, e, mois, absence))?
    } else {
        permanents::indemnite_licenciement(anciennete, &mut || reference_de_l_indemnite(speciale, &mut lue, ctx, compagnie, e, mois, absence), motif)?
    };
    let conv = indemnite_conventionnelle(ctx, e, emploi, anciennete, &mut || Ok(salaire_de_reference(&mut lue, ctx, compagnie, e, mois, absence)?.retenu), motif);
    let (conv, comptee) = comptee_ou_de_cote(speciale, conv)?;
    let m_legal = if legale.du { legale.montant } else { Montant::ZERO };
    if !comptee {
        stc.avertissements.push(
            Avis::avertir(dit!("Votre convention n'est pas comparée : si elle donne plus que {}, écrivez-le dans « {} ».", euros(m_legal), crate::carte::libelle(LA_CASE)), &conv.selon)
                .en_detail(detail!("Son indemnité se compte sur les derniers mois de salaire, et il en manque.")),
        );
    }
    let conv_du = conv.du;
    let (conv_bas, conv_haut) = (conv.bas, conv.haut);
    let bas = plus_grand(m_legal, if conv_du { du_ou_rien(conv_bas) } else { Montant::ZERO });
    let haut = plus_grand(m_legal, if conv_du { du_ou_rien(conv_haut) } else { Montant::ZERO });

    let convention = ce_que_dit_la_convention(conv.releve, conv_bas.filter(|_| conv_du), conv_haut, m_legal, conv.pourquoi.as_ref());
    let selon_les_deux = textes_du_licenciement(speciale)?.avec(&conv.selon);

    let montant;
    if let Some(saisi) = saisi {
        montant = saisi;
        if montant < bas {
            stc.avertissements.push(
                Avis::avertir(dit!("Indemnité de licenciement : {} saisis, le minimum est de {}.", euros(montant), euros(bas)), &selon_les_deux)
                    .en_detail(detail!("La loi donne {}. {}", euros(m_legal), convention)),
            );
        }
    } else {
        if let (true, Some(cb), Some(ch)) = (conv_du && conv_bas != conv_haut, conv_bas, conv_haut.filter(|h| *h > m_legal)) {
            let lectures: Vec<String> = conv.lectures.iter().map(|(n, v)| format!("{} {}", n.nom().replace('_', " "), euros(*v))).collect();
            stc.avertissements.push(deux_lectures(cb, ch, bas, &conv.selon).en_detail(detail!("{}. La loi donne {}.", lectures.join(" ; "), euros(m_legal))));
        }
        montant = bas;
    }
    if montant <= Montant::ZERO {
        match (&legale.pourquoi, conv.pourquoi) {
            (Some(raison), _) => stc.avertissements.push(Avis::info(dit!("Pas d'indemnité de licenciement : {}.", raison.dit()), raison)),
            (None, Some(pourquoi)) => stc.avertissements.push(Avis::info(dit!("Pas d'indemnité de licenciement."), &conv.selon).en_detail(pourquoi)),
            (None, None) => {}
        }
        return Ok(());
    }
    let du = plus_petit(montant, haut);
    // L'indemnite speciale se declare sous son code (S21.G00.52.001 « 009 - Indemnité légale spéciale de licenciement »),
    // l'indemnite simple sous le sien ; ce que la convention donne de plus, en 021.
    let rubrique_legale = if speciale {
        const { droit::catalogue::CodeDeRubrique::du_moteur("indemnite_speciale_licenciement") }
    } else {
        permanents::regles()?.indemnite_licenciement.droit.rubrique.clone()
    };
    let rubriques = RubriquesDuDu { legale: rubrique_legale, supplement: const { droit::catalogue::CodeDeRubrique::du_moteur("indemnite_licenciement_conventionnelle") } };
    // Un contrat qui va a son terme ne dit pas son motif : sa nature le donne.
    let motif_de_la_fin = motif.or(nat.motif_rupture_par_defaut());
    let licenciement = est_un_licenciement(motif_de_la_fin)?;
    let csg_laisse = if du > Montant::ZERO || !licenciement {
        du
    } else {
        let loi = permanents::indemnite_que_la_csg_laisse(anciennete, crate::conges::salaire_mensuel(ctx, e)?.d_une_unite(), &mut || reference_de_l_indemnite(speciale, &mut lue, ctx, compagnie, e, mois, absence))?;
        let sans_faute = indemnite_conventionnelle(ctx, e, emploi, anciennete, &mut || Ok(salaire_de_reference(&mut lue, ctx, compagnie, e, mois, absence)?.retenu), None);
        let (sans_faute, _) = comptee_ou_de_cote(speciale, sans_faute)?;
        plus_grand(loi, if sans_faute.du { du_ou_rien(sans_faute.haut) } else { Montant::ZERO })
    };
    let mut avis = Vec::new();
    if !conv.releve && comptee {
        avis.push(convention_inconnue()?);
    }
    if motif_de_la_fin.is_none() {
        avis.push(Avis::avertir(dit!("Dites le motif de la fin : l'indemnité est comptée comme celle d'un licenciement."), Alinea::Licenciement.textes(&permanents::regles()?.regime_des_indemnites_de_rupture)));
    }
    let impot = if licenciement { Exoneration::DansLaLimite { au_moins: du, alinea: Alinea::Licenciement } } else { Exoneration::LeDu };
    let v = Versee { quoi: "licenciement", total: montant, m_legal, du, csg_laisse, impot, imposable: false, avis };
    let supplement = partager(ctx, compagnie, au, e, mois, v, &rubriques, stc)?;
    // Rien n'est du : pas de salaire de reference a dire, ni a lire.
    if du <= Montant::ZERO {
        return Ok(());
    }
    let (phrase, base, selon) = match speciale {
        true => (
            dit!("Indemnité spéciale de licenciement : {}.", euros(montant)),
            format!("salaire reconstitué {}. La loi donne le double de l'indemnité légale", euros(salaire_reconstitue(ctx, e)?.d_une_unite())),
            selon_les_deux.clone(),
        ),
        false => {
            let reference = salaire_de_reference(&mut lue, ctx, compagnie, e, mois, absence)?;
            (dit!("Indemnité de licenciement : {}.", euros(montant)), format!("salaire de référence {} ({}). La loi donne", euros(reference.retenu), reference.regle), avec_l_absence(&selon_les_deux, absence)?)
        }
    };
    stc.avertissements.push(Avis::info(phrase, selon).en_detail(detail!(
        "{} mois d'ancienneté, {} {}. {}{}",
        anciennete.au_demi_mois_superieur().mois_dits(),
        base,
        euros(m_legal),
        convention,
        supplement_dit(supplement)
    )));
    if conv.hors_primes && supplement > Montant::ZERO {
        stc.avertissements.push(
            Avis::avertir(dit!("Votre convention compte cette indemnité hors primes : s'il en a reçu, écrivez le montant sans elles dans « {} ».", crate::carte::libelle(LA_CASE)), &conv.selon)
                .en_detail(detail!("Le logiciel a pris les bruts des derniers mois.")),
        );
    }
    Ok(())
}

/// L'INDEMNITE DE LA CONVENTION `conv`, et si elle est comptee : elle l'est sur les derniers mois de salaire. L'indemnite
/// speciale (`speciale`) n'en a pas besoin : quand ils manquent (un accident le mois de l'embauche), la convention se met de
/// cote, et le double de la loi se paie.
fn comptee_ou_de_cote(speciale: bool, conv: R<clauses::Indemnite>) -> R<(clauses::Indemnite, bool)> {
    if !speciale {
        return Ok((conv?, true));
    }
    match socle::echec::ou_son_refus(conv)? {
        Ok(c) => Ok((c, true)),
        Err(_) => Ok((clauses::Indemnite::pas_comptee(detail!("il manque des mois de salaire pour compter votre convention"))?, false)),
    }
}

/// L'indemnite de licenciement de la convention de la compagnie.
fn indemnite_conventionnelle(
    ctx: &Contexte,
    e: &Carte,
    emploi: &EmploiEngagement,
    anciennete: Anciennete,
    reference: &mut dyn FnMut() -> R<Montant>,
    motif: Option<MotifDeRupture>,
) -> R<clauses::Indemnite> {
    let prof = profil(ctx, e, emploi)?;
    annexe_dite(&prof)?;
    clauses::indemnite_licenciement(
        idcc(ctx),
        ctx.entreprise.annexe_convention.dite().copied(),
        &prof,
        anciennete,
        reference,
        motif,
        age(ctx, e)?,
    )
}

/// LE SALAIRE RECONSTITUE QUE LE MOTEUR PROPOSE pour l'indemnite speciale de la carte `e` (L1226-16, « le salaire moyen
/// qui aurait été perçu par l'intéressé au cours des trois derniers mois s'il avait continué à travailler au poste qu'il
/// occupait avant la suspension ») : le salaire mensuel que dit son contrat. Seule la compagnie connait les primes et
/// avantages qu'il aurait recus ; elle les ajoute dans la case « Salaire reconstitué » (choix de l'editeur, Leandre,
/// 21/12/2026 : « Proposé, puis validé »). La case le montre vide (`prerempli`) ; le calcul le prend tant qu'elle ne dit
/// rien d'autre (`salaire_reconstitue`).
pub fn salaire_reconstitue_propose(e: &Carte) -> Option<MontantUnitaire> {
    e.salaire_mensuel
}

/// Le salaire reconstitue de la carte `e` : celui que sa case dit, sinon celui que le moteur propose
/// (`salaire_reconstitue_propose`), que le calcul demande quand le contrat ne dit pas son salaire.
fn salaire_reconstitue(ctx: &Contexte, e: &Carte) -> R<MontantUnitaire> {
    match e.salaire_reconstitue {
        Some(s) => Ok(s),
        None => crate::conges::salaire_mensuel(ctx, e),
    }
}

/// Le salaire sur lequel l'indemnite de licenciement se compte : le salaire reconstitue de l'indemnite speciale
/// (`speciale`, L1226-16), sinon le salaire de reference (R1234-4). Chacun ne se lit que quand l'indemnite le demande.
fn reference_de_l_indemnite(
    speciale: bool,
    lue: &mut Option<permanents::SalaireDeReference>,
    ctx: &Contexte,
    compagnie: &VariablesDeLaCompagnie,
    e: &Carte,
    mois: Mois,
    absence: &dyn Fn() -> R<Option<socle::date::Jour>>,
) -> R<Montant> {
    match speciale {
        true => Ok(salaire_reconstitue(ctx, e)?.d_une_unite()),
        false => Ok(salaire_de_reference(lue, ctx, compagnie, e, mois, absence)?.retenu),
    }
}

/// Le salaire de reference des indemnites de fin de contrat (R1234-4), sur les bruts des derniers mois. Il se lit une
/// fois, et seulement quand une indemnite le demande (`lue` le garde) : sans paies precedentes il refuse, et une
/// indemnite qui n'est pas due ne doit pas refuser pour lui.
fn salaire_de_reference(
    lue: &mut Option<permanents::SalaireDeReference>,
    ctx: &Contexte,
    compagnie: &VariablesDeLaCompagnie,
    e: &Carte,
    mois: Mois,
    absence: &dyn Fn() -> R<Option<socle::date::Jour>>,
) -> R<permanents::SalaireDeReference> {
    if let Some(r) = lue {
        return Ok(r.clone());
    }
    let r = permanents::salaire_de_reference(&bruts_precedents(ctx, compagnie, e, mois, absence()?)?)?;
    *lue = Some(r.clone());
    Ok(r)
}

/// Les bruts mensuels des douze et des trois derniers mois (R1234-4, `atelier/reference/sources/code-du-travail/
/// articles-20261110.md` : « la moyenne mensuelle des douze derniers mois précédant le licenciement, ou lorsque la durée
/// de service du salarié est inférieure à douze mois, la moyenne mensuelle de la rémunération de l'ensemble des mois
/// précédant le licenciement » ; « le tiers des trois derniers mois »). Les mois qui comptent sont ceux du service du
/// salarie, douze au plus avant `mois` : sa « duree de service » part du debut de son service, et saute
/// les mois sans contrat (`VariablesDeLaCompagnie::mois_de_service`) : un contrat a duree determinee que le CDI continue y entre (L1243-11).
/// Un mois d'avant ce jour ne compte pas, que d'autres salaries y soient payes ou non. Un salarie en arret pour sa sante a la fin du contrat prend
/// les mois d'avant cet arret ; une autre suspension sans salaire ne deplace rien, et ses mois comptent pour ce qu'ils
/// ont verse, zero s'ils n'ont rien verse (`droit::permanents::mois_du_salaire_de_reference`, qui cite les textes). Chaque
/// mois se lit par `brut_d_un_mois_de_service`, du plus recent au plus ancien : les trois premiers sont les trois derniers
/// mois ; son brut se range en ses deux parts (`parts_du_mois_de_reference`).
fn bruts_precedents(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, e: &Carte, mois: Mois, arret: Option<socle::date::Jour>) -> R<Vec<permanents::BrutDuMoisDeReference>> {
    let salarie = salarie_de(e)?;
    let (depuis, sans_contrat) = compagnie.mois_de_service(e)?;
    let regles = permanents::regles()?;
    let refus = |pourquoi: String| {
        socle::refus!("L'indemnité de rupture du contrat se calcule sur les bruts des {} derniers mois : {}, puis refaites la fin du contrat.", Anciennete::from(regles.indemnite_licenciement.salaire_de_reference.derniers_mois).mois_dits(), pourquoi)
            .selon(&regles.indemnite_licenciement.salaire_de_reference.source)
    };
    let mut bruts = Vec::new();
    let mut lus = permanents::mois_du_salaire_de_reference(mois, &depuis, arret.as_ref())?;
    lus.retain(|m| !sans_contrat.contains(m));
    if !lus.is_empty() {
        let v = crate::variables::panier(ctx, compagnie, &ctx.fiche_de(salarie)?.id, lus.iter().copied().collect());
        for m in lus {
            let (paies, brut) = brut_d_un_mois_de_service(ctx, &v, e, m, depuis)?.map_err(refus)?;
            bruts.push(parts_du_mois_de_reference(ctx, &paies, brut)?);
        }
    }
    Ok(bruts)
}

/// LE PREMIER JOUR DE L'ABSENCE EN COURS A LA FIN `fin` du contrat de la carte `e` QUI DEPLACE LE SALAIRE DE REFERENCE
/// (`imprevus::debut_de_l_absence_qui_deplace_la_reference`), sur l'horaire du salarie (ses jours travailles, les feries que
/// l'entreprise chome), qui dit ce qu'est une reprise. Le conge parental a temps partiel que la carte dit
/// (`conge_parental_partiel`) la deplace aussi, a son premier jour : l'indemnite se compte « entièrement sur la base de sa
/// rémunération à temps complet » (Cass. soc. 18/03/2020, n° 16-27.825, apres CJUE 08/05/2019, C-486/18,
/// atelier/reference/sources/salaire-de-reference-suspension/), celle des mois d'avant ce conge ; une absence qui
/// commence plus tot l'emporte, ses mois d'avant etant aussi a temps complet.
fn absence_qui_deplace_la_reference(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, au: &AuMois, e: &Carte, fin: &socle::date::Jour) -> R<Option<socle::date::Jour>> {
    let salarie = salarie_de(e)?;
    let jours = droit::conges::JoursTravailles::de_la_fiche(&ctx.fiche_de(salarie)?, au)?;
    let absence = crate::imprevus::debut_de_l_absence_qui_deplace_la_reference(compagnie, salarie, fin, &jours, ctx.entreprise.feries_chomes())?;
    // Un conge en cours a la fin commence avant elle ; un mois du salaire de reference commence avant le sien
    // (`permanents::mois_du_salaire_de_reference`) : une date au mois de la fin, ou apres, ne deplacerait rien.
    if let Some(c) = e.conge_parental_partiel.filter(|c| socle::mois::Mois::du_jour(c) >= socle::mois::Mois::du_jour(fin)) {
        return Err(socle::echec::cle(
            socle::mots!(
                "{} : le congé parental à temps partiel commence le {}, le mois de la fin du contrat ou après : dites le jour où il a commencé, avant le mois de la fin.",
                qui(ctx, e),
                c.jj_mm_aaaa()
            ),
            "conge_parental_partiel",
        ));
    }
    Ok(match (absence, e.conge_parental_partiel) {
        (Some(a), Some(c)) => Some(a.min(c)),
        (a, c) => a.or(c),
    })
}

/// Le brut que portent des lignes deja construites, sans les charger : la
/// meme somme que `calcul.calculer`.
fn brut_des_lignes(ctx: &Contexte, lignes: &[LignePaie]) -> R<Montant> {
    let mut total = Montant::ZERO;
    for l in lignes {
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        if !r.soumis {
            continue;
        }
        total += r.sens.de(l.paiement(r.unite)?.montant().au_centime());
    }
    Ok(total)
}

/// La remuneration totale brute versee pendant le contrat (L1243-8, « la rémunération totale brute versée au salarié »,
/// que l'employeur l'ait payee ici ou dans l'ancien logiciel) : le brut verse chaque mois d'avant depuis le debut du
/// contrat (`brut_d_un_mois_de_service`), plus le mois courant, dont le brut arrive tout calcule.
fn remuneration_du_contrat(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, e: &Carte, mois: Mois, ce_mois: Montant) -> R<Montant> {
    let salarie = salarie_de(e)?;
    let mut total = ce_mois;
    let debut = debut_de(e)?;
    let textes = droit::avis::textes()?;
    let refus = |pourquoi: String| {
        socle::refus!("L'indemnité de fin de contrat se calcule sur la rémunération totale brute du contrat : {}, puis refaites la fin du contrat.", pourquoi)
            .selon(&textes.indemnite_de_fin_de_cdd)
    };
    let lus: Vec<Mois> = debut.mois_civil().jusqu_a(mois).into_iter().filter(|m| *m != mois).collect();
    if !lus.is_empty() {
        let v = crate::variables::panier(ctx, compagnie, &ctx.fiche_de(salarie)?.id, lus.iter().copied().collect());
        for m in lus {
            total += brut_d_un_mois_de_service(ctx, &v, e, m, debut)?.map_err(refus)?.1;
        }
    }
    Ok(total)
}

/// LE BRUT VERSE AU SALARIE `salarie` DE LA CARTE `e` EN `m`, UN MOIS QUE LE DEBUT `debut` DE SON CONTRAT FAIT COMPTER : la somme des bruts de
/// ses paies telles qu'un calcul d'un autre mois les lit (`variables::VariablesDUnePaie::versees`, le seul chemin) -- validees ici, ou
/// calculees comme leur validation les calculera pour la carte d'un engagement en saisie, et pour elle seule
/// (`etats::CommeLeurValidation`, que calcule `charger_donnees`) ou en cours de validation ses mois deja calcules), et reprises de l'ancien logiciel. Le salaire de
/// reference et la remuneration du contrat le lisent, et lui seul.
///
/// `Err(pourquoi)`, que le calcul qui le lit refuse avec sa raison : aucune paie de ce mois n'est connue (une absence
/// n'est pas un zero), et le refus dit les trois gestes qui la font connaitre (valider l'engagement d'ici qui le paie,
/// importer la paie de l'ancien logiciel, ou corriger le debut du contrat) ; ou une paie reprise ne dit pas
/// son brut. Rend les paies du mois et leur brut : la remuneration du contrat ne prend que le brut, le salaire de
/// reference le range en ses deux parts (`parts_du_mois_de_reference`).
fn brut_d_un_mois_de_service(
    ctx: &Contexte,
    v: &crate::variables::VariablesDUnePaie,
    e: &Carte,
    m: Mois,
    debut: socle::date::Jour,
) -> R<Result<(Vec<crate::etats::PaieAnterieure>, Montant), String>> {
    let paies = v.versees(m)?;
    if paies.is_empty() {
        return Ok(Err(format!(
            "{} compte pour {} (le début du contrat : le {}), et aucune paie de ce mois n'est connue, ni validée ici ni reprise de \
             l'ancien logiciel ; si un engagement d'ici le paie, le valider ; si l'ancien logiciel l'a payé, importer \
             cette paie ; sinon, corriger le début du contrat",
            m.libelle(socle::mois::Graphie::Accentuee),
            qui(ctx, e),
            debut.jj_mm_aaaa()
        )));
    }
    let Some(brut) = paies.iter().map(crate::etats::PaieAnterieure::brut).sum::<Option<Montant>>() else {
        return Ok(Err(brut_non_dit(m)));
    };
    Ok(Ok((paies, brut)))
}

/// LE BRUT `brut` DES PAIES `paies` D'UN MOIS DU SALAIRE DE REFERENCE, EN SES DEUX PARTS
/// (`permanents::BrutDuMoisDeReference`) : ce que les lignes soumises d'une paie validee paient sous une rubrique de prime
/// annuelle (`Rubrique::prime_annuelle`) est sa part de primes annuelles, le reste du brut est ordinaire. La paie reprise,
/// telle que l'import la rend au solde (`importe::PaieReprise`), ne garde pas ses lignes : son brut entier est ordinaire.
fn parts_du_mois_de_reference(ctx: &Contexte, paies: &[crate::etats::PaieAnterieure], brut: Montant) -> R<permanents::BrutDuMoisDeReference> {
    let catalogues = ctx.lu.catalogues()?;
    let mut primes_annuelles = Montant::ZERO;
    for p in paies {
        let p = match p {
            crate::etats::PaieAnterieure::Validee(p) => p,
            crate::etats::PaieAnterieure::Reprise(_) => continue,
        };
        for l in p.remuneration.iter().filter(|l| l.soumis) {
            if catalogues.rubrique(&l.code, &ctx.lue_au)?.prime_annuelle {
                primes_annuelles += l.montant;
            }
        }
    }
    Ok(permanents::BrutDuMoisDeReference { ordinaire: brut - primes_annuelles, primes_annuelles })
}
