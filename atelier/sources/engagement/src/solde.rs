//! Le solde de tout compte :
//! ce qui est du au salarie quand son contrat se termine -- conges non pris,
//! precarite, preavis, indemnite de rupture -- et les phrases qui le disent.

use crate::variables::VariablesDeLaCompagnie;
use droit::fiche::Lue;
use droit::emplois::EmploiEngagement;
use droit::clauses;
use droit::conges::jours_ouvrables;
use crate::conges::{
    avertir, brut_non_dit, debut_de, en_jours, info, jours_dits, jours_ouvrables_de, qui,
    salarie_de, taux_au_montant,
};
use crate::saisie::Carte;
use crate::ligne::PaiementDeLigne;
use crate::LignePaie;
use droit::contexte::Contexte;
use droit::natures::{AuMois, MotifDeRupture, Nature};
use socle::mois::Mois;
use crate::Avis;
use socle::texte::euros;
use socle::echec::R;
use socle::grandeurs::{courte, Coefficient, Jours, Montant, MontantUnitaire, NonNul};
use socle::grandeurs::ecrit::texte;
use droit::permanents::{self, jours_acquis, IndemniteDePreavis};
use socle::date::{Anciennete, Periode};

/// Les lignes et les avertissements du solde.
#[derive(Default)]
struct Solde {
    lignes: Vec<LignePaie>,
    avertissements: Vec<Avis>,
    /// La ligne de l'indemnite compensatrice de conges payes (son rang dans `lignes`), ses jours et son montant.
    conges_payes: Option<(usize, Jours, Montant)>,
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

/// L'article de la convention qui donne une indemnite ; la convention elle-meme quand son releve ne dit pas l'article.
fn l_article(article: Option<&str>, idcc: Option<&droit::fiche::Idcc>) -> String {
    match article.filter(|a| !a.is_empty()) {
        Some(a) => a.to_string(),
        None => clauses::nom(idcc),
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
            .refus(socle::echec::Classe::Manque, format!("Le calcul de l'indemnité a besoin de l'annexe de la convention : {}.", pourquoi))),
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
/// qui le dit en mots.
pub struct PreavisCompte {
    /// Sa duree et d'ou elle vient ; aucune quand elle ne se compte pas (`pourquoi` le dit).
    pub duree: Option<DureeDuPreavis>,
    /// Ce que la loi en donne, et la convention, en mois de salaire.
    pub legal: Option<Coefficient>,
    pub convention: Option<Coefficient>,
    pub dit: String,
    pub pourquoi: Option<String>,
}

/// LA DUREE D'UN PREAVIS QUI SE COMPTE, en mois de salaire (ce que paie son indemnite compensatrice : une fraction de mois
/// quand la convention le dit en jours), et d'ou elle vient : l'une ne va pas sans l'autre.
///
/// Durée d'un préavis : une durée qui se compte, en mois, avec sa source, l'une n'allant pas sans l'autre
/// (`PreavisCompte.duree` ; aucune quand elle ne se compte pas, `PreavisCompte.pourquoi` le dit). Ses mois sont des
/// mois de salaire, ce que paie son indemnité compensatrice : un `Coefficient` (la part du mois que sa ligne paie), de
/// la loi (`permanents::preavis_mois`, des mois entiers ; zéro : le motif n'en ouvre pas), de la convention
/// (`clauses::PreavisDit.mois`, une fraction quand elle le dit en jours, rendus en mois de trente jours,
/// `Jours::en_mois_de_trente_jours`, au dix-millième), ou de la carte (`preavis_mois`) ; son terme ne se compte que de
/// mois entiers (`Coefficient::en_mois_entiers`, qui dit sinon pourquoi : `socle::grandeurs::MoisNonEntiers`, une
/// fraction, qui n'a pas de terme, ou hors du calendrier, qui se refuse).
pub struct DureeDuPreavis {
    pub mois: Coefficient,
    pub source: SourceDuPreavis,
}

/// D'OU VIENT LA DUREE D'UN PREAVIS : le motif de la rupture (il n'en donne aucun), la loi (L1234-1), ou l'article de la
/// convention qui en donne plus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceDuPreavis {
    MotifDeRupture,
    Loi,
    Convention(String),
}

impl DureeDuPreavis {
    /// Qui donne la duree, en mots (« la loi (L1234-1) », l'article de la convention).
    pub fn qui(&self) -> &str {
        match &self.source {
            SourceDuPreavis::MotifDeRupture => "le motif de rupture",
            SourceDuPreavis::Loi => "la loi (L1234-1)",
            SourceDuPreavis::Convention(article) => article,
        }
    }
}

/// LE TERME D'UN PREAVIS DE `mois` MOIS ENTIERS qui suit la fin `fin` du travail : le meme quantieme `mois` mois plus tard,
/// le dernier jour du mois quand ce quantieme n'existe pas. Lecture : le preavis court du lendemain de la fin saisie (le
/// texte, L1234-3, le fait courir de la presentation de la lettre, que le moteur ne connait pas). `None` : une duree
/// qui n'est pas en mois entiers.
fn terme_du_preavis(fin: &socle::date::Jour, mois: Coefficient) -> R<Option<socle::date::Jour>> {
    match mois.en_mois_entiers() {
        Ok(n) => fin.apres(n).map(Some),
        Err(socle::grandeurs::MoisNonEntiers::Fraction) => Ok(None),
        Err(socle::grandeurs::MoisNonEntiers::HorsDuCalendrier) => Err(socle::refus!("préavis hors du calendrier : {} mois", texte::dit(mois))),
    }
}

/// `age` : celui du salarie au dernier jour ecrit du contrat (`age`).
/// `emploi` : celui que l'engagement resout (`emploi_de_la_carte`).
pub(crate) fn duree_du_preavis(ctx: &Contexte, e: &Carte, emploi: &EmploiEngagement, anciennete: Anciennete, motif: Option<MotifDeRupture>, age: Option<Anciennete>) -> R<PreavisCompte> {
    let idcc = idcc(ctx);
    let cdd =!e.nature_lue()?.duree_indeterminee;
    let legal = permanents::preavis_mois(anciennete, motif, cdd)?;
    let prof = profil(ctx, e, emploi)?;
    let categorie = prof.categorie.as_ref();
    let conv = clauses::preavis_mois(idcc, categorie, anciennete, motif, age)?;
    let conv_mois = conv.mois;
    // Une convention qui ne donne pas de duree dit pourquoi ; une qui en donne une dit son article (`clauses::preavis_mois`).
    let conv_pourquoi = || conv.pourquoi.as_deref().ok_or_else(|| socle::echec::refus("le préavis de la convention ne donne pas de durée et ne dit pas pourquoi"));
    let conv_article = || conv.article.as_deref().ok_or_else(|| socle::echec::refus("le préavis de la convention donne une durée sans dire son article"));
    let categorie_dite: String = categorie.map(clauses::categorie_en_mots).into_iter().collect();
    let mut out = PreavisCompte { duree: None, legal, convention: conv_mois, dit: String::new(), pourquoi: None };
    let rel = clauses::releve(idcc)?;
    let releve = rel.as_ref().is_some_and(|r| r.loi_seule(clauses::Section::Preavis).is_none());
    // La rupture anticipee d'un CDD par le salarie qui part pour un CDI (L1243-2), ou d'un apprentissage par l'apprenti
    // (L6222-18) : un preavis que ni la loi du licenciement ni la convention ne disent, et que le moteur ne compte pas.
    if let Some(regle) = permanents::regle_du_preavis(motif, cdd)? {
        out.convention = None;
        out.pourquoi = Some(format!("{} Dites sa durée sur la carte (« durée du préavis, en mois »).", regle));
        return Ok(out);
    }
    let nul = |m: Option<Coefficient>| m.is_some_and(Coefficient::est_nul);
    if nul(legal) || nul(conv_mois) {
        out.duree = Some(DureeDuPreavis { mois: Coefficient::ZERO, source: SourceDuPreavis::MotifDeRupture });
        out.pourquoi = if nul(conv_mois) { conv.pourquoi.clone() } else { None };
        return Ok(out);
    }
    if releve && conv_mois.is_none() && categorie.is_some() {
        out.pourquoi = Some(format!("{}. Dites sa durée sur la carte (« durée du préavis, en mois »).", conv_pourquoi()?));
        return Ok(out);
    }
    if releve && conv_mois.is_none() {
        let article = rel.as_ref().and_then(|r| r.preavis.as_ref()).map(|p| p.article.clone()).ok_or_else(|| socle::echec::livree(&droit::clauses::FICHIER, "preavis.article"))?;
        out.pourquoi = Some(format!(
            "la durée du préavis dépend de la catégorie du salarié dans {} \
             (art. {}), et {} ; ou dites sa durée sur la carte \
             (« durée du préavis, en mois »).",
            clauses::nom(idcc),
            article,
            prof.source
        ));
        return Ok(out);
    }
    let candidats: Vec<Coefficient> = [legal, conv_mois].into_iter().flatten().collect();
    if candidats.is_empty() {
        out.pourquoi = Some(format!(
            "la loi ne dit pas sa durée en dessous de six mois d'ancienneté \
             (L1234-1, 1° : « la convention ou l'accord collectif de travail \
             ou, à défaut, les usages ») et {}. Dites-la sur la carte \
             (« durée du préavis, en mois »).",
            conv_pourquoi()?
        ));
        return Ok(out);
    }
    let mois = candidats.iter().copied().fold(candidats[0], plus_grand);
    // La categorie entre parentheses, quand le preavis de la convention en depend.
    let pour_la_categorie = if categorie_dite.is_empty() { String::new() } else { format!(" ({})", categorie_dite) };
    if conv_mois.is_none() {
        out.duree = Some(DureeDuPreavis { mois, source: SourceDuPreavis::Loi });
        out.dit = format!("L1234-1 ; {} : seule la loi est calculée", conv_pourquoi()?);
    } else if legal.is_none() || conv_mois > legal {
        out.duree = Some(DureeDuPreavis { mois, source: SourceDuPreavis::Convention(conv_article()?.to_string()) });
        out.dit = format!(
            "{}{} ; {}",
            conv_article()?,
            pour_la_categorie,
            match legal {
                None => "la loi n'en donne pas sous six mois".to_string(),
                Some(l) => format!("la loi en donne {}", texte::dit(l)),
            }
        );
    } else {
        out.duree = Some(DureeDuPreavis { mois, source: SourceDuPreavis::Loi });
        out.dit = format!(
            "L1234-1 ; {} en donne {}{}",
            conv_article()?,
            conv.mois.iter().map(|m| texte::dit(*m)).collect::<String>(),
            pour_la_categorie
        );
    }
    Ok(out)
}

// ------------------------------------------------------ le solde lui-meme

/// LES RELATIONS DE TRAVAIL QUI SE POURSUIVENT PAR UN CDI : l'indemnite de fin de contrat est due « lorsque, a l'issue
/// d'un contrat de travail a duree determinee, les relations contractuelles de travail ne se poursuivent pas par un
/// contrat a duree indeterminee » (C. trav. L1243-8, `atelier/reference/sources/code-du-travail/articles-20261102.md`).
/// Le debut du CDI valide du meme salarie qui commence apres le debut du CDD `e` et au plus tard le premier jour de
/// semaine qui suit son terme `fin`, ou `None`. INFERENCE : « a l'issue » se lit sans jour de semaine entre les deux (un
/// CDD qui finit le vendredi, un CDI qui commence le lundi) ; un jour ferie entre eux n'est pas compte.
pub(crate) fn cdi_a_l_issue(stock: &crate::stock::Stock, e: &Carte, fin: &socle::date::Jour) -> R<Option<socle::date::Jour>> {
    let salarie = salarie_de(e)?;
    let debut = debut_de(e)?;
    let reprise = a_l_issue(fin)?;
    let mut mois = vec![fin.mois_civil()];
    if reprise.mois_civil() != fin.mois_civil() {
        mois.push(reprise.mois_civil());
    }
    let mut trouve = None;
    for m in mois {
        let Some(s) = stock.vue_lue(m)? else { continue };
        for x in &s.engagements {
            let sien = x.valide.is_some() && x.salarie.as_ref() == Some(salarie);
            if !sien || !x.nature_lue()?.duree_indeterminee {
                continue;
            }
            let Some(j) = x.debut else { continue };
            if j > debut && j <= reprise {
                trouve = Some(j);
            }
        }
    }
    Ok(trouve)
}

/// LE DERNIER JOUR OU UN CONTRAT COMMENCE « A L'ISSUE » D'UN CDD DONT LE TERME EST `fin` (`cdi_a_l_issue`) : le premier
/// jour de semaine (du lundi au vendredi) apres le terme.
pub(crate) fn a_l_issue(fin: &socle::date::Jour) -> R<socle::date::Jour> {
    let mut reprise = fin.apres(socle::date::Duree::jours(1))?;
    while !socle::date::Semaine::DuLundiAuVendredi.contient(reprise.jour_de_la_semaine()) {
        reprise = reprise.apres(socle::date::Duree::jours(1))?;
    }
    Ok(reprise)
}

/// LE DEBUT DU SERVICE QUE COMPTENT L'ANCIENNETE D'UNE FIN DE CONTRAT (le preavis, l'indemnite de rupture : R1234-1, « par
/// annee de service dans l'entreprise ») ET LE SALAIRE DE REFERENCE (R1234-4, la « duree de service ») : le debut du
/// contrat de la carte `e` ; pour un CDI qui poursuit a son issue un contrat a duree determinee du meme salarie, valide
/// ici ou repris en entier d'un ancien logiciel, le debut de ce contrat : « Le salarie conserve l'anciennete qu'il avait
/// acquise au terme du contrat de travail a duree determinee » (C. trav. L1243-11,
/// `atelier/reference/sources/legifrance-20261105/legifrance-code-travail-L1243-5-a-L1243-12-20261105.txt`, l. 96-102).
/// L1243-11 ne vise que ce passage : seul compte le CDD qui precede immediatement le CDI, et non un CDD plus ancien que
/// d'autres ont suivi. « A l'issue » se lit comme pour l'indemnite de fin de contrat (`cdi_a_l_issue`, `a_l_issue` :
/// INFERENCE, sans jour de semaine entre les deux). Un engagement en saisie n'y est pas, ni un contrat repris d'un ancien
/// logiciel qui continue ici en saisie : ce qui n'est pas valide n'existe pas, et seuls ses mois repris sont des faits,
/// pas le terme que sa saisie dit (`Objet::importe_seul`).
pub(crate) fn debut_du_service(objets: &[crate::stock::Objet], e: &Carte, nat: &Nature) -> R<socle::date::Jour> {
    let debut = debut_de(e)?;
    if !nat.duree_indeterminee {
        return Ok(debut);
    }
    let salarie = salarie_de(e)?;
    let mut service = debut;
    for o in objets {
        let c = o.carte();
        if c.salarie.as_ref() != Some(salarie) || o.est_non_actif() || !(o.est_valide() || o.importe_seul()) {
            continue;
        }
        let (Some(d), Some(f)) = (c.debut_lu(), c.fin_lue()) else { continue };
        if f >= debut || debut > a_l_issue(&f)? || c.nature_lue()?.duree_indeterminee {
            continue;
        }
        service = service.min(d);
    }
    Ok(service)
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

    // --- l'indemnite compensatrice de conges payes (L3141-28 ; L1242-16 pour un CDD), quelle que soit la cause de la
    // rupture. L3141-28 « [n'est pas applicable] lorsque l'employeur est tenu d'adherer a une caisse de conges » (L3141-30) :
    // la caisse des Conges Spectacles « assure le service des conges » (D7121-38) du salarie que l'employeur lui declare
    // (D7121-41 ; `caisse_conges::affilie`, le meme que la paie lit). Ce salarie n'a pas d'indemnite de l'employeur.
    if crate::calcul::saisie_declaree_a_la_caisse_des_conges(ctx, e, emploi, &fin)? {
        stc.avertissements.push(info(format!(
            "{} : ses congés sont payés par la caisse des Congés Spectacles, pas d'indemnité compensatrice (L3141-30).",
            qui
        )));
    } else {
        let salarie = salarie_de(e)?;
        let avant = crate::conges::avant_le_mois(ctx, compagnie, au, salarie, &fin, mois)?;
        let cpt = avant.compteur;
        // L'indemnite paie le solde du compteur : un compteur qui ignore les mois d'avant PuppetPaie la sous-paierait.
        // Sa periode la plus ancienne : celle du report, s'il y en a un, sinon la periode en cours.
        let depuis = match cpt.report {
            Some(report) => report.debut(),
            None => cpt.periode.debut(),
        };
        // Le contrat de cette paie, s'il est paye au mois : sa paie se calcule ici, elle n'est pas encore ecrite.
        let la_sienne = match e.mensuelle()? {
            true => Some(e.contrat()?.ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Debut))?.debut()),
            false => None,
        };
        if let Some((debut, premier)) = crate::conges::compte_sans_la_reprise(ctx, compagnie, au, &salarie, &depuis, mois, avant.premier, la_sienne)? {
            stc.avertissements.push(avertir(format!(
                "{} : son contrat a commencé le {}, avant {}, premier mois payé ici ; ses congés acquis avant ne sont pas \
                 comptés dans l'indemnité de ses congés non pris (L3141-28). Saisissez dans sa fiche « Congés payés à la \
                 reprise », recopiés du dernier bulletin de l'ancien logiciel.",
                qui,
                debut.jj_mm_aaaa(),
                premier.libelle(socle::mois::Graphie::Accentuee),
            )));
        }
        let mut pris_ce_mois = Jours::ZERO;
        for c in e.conges_pris.iter().flatten() {
            pris_ce_mois += jours_ouvrables_de(c, mois, chomes)?;
        }
        let contrat = e.contrat()?.ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Debut))?;
        let dans_le_mois = crate::contrat_dans_le_mois(&contrat, mois, &qui)?;
        let acquis_ce_mois = jours_acquis(&dans_le_mois)?;
        let solde = cpt.solde() + acquis_ce_mois - pris_ce_mois;
        if solde > Jours::ZERO {
            // Le maintien (L3141-24, II, `atelier/reference/sources/code-du-travail/xml/L3141-24.xml`) : ce que le salarie
            // aurait percu s'il avait travaille ces jours, le salaire du mois entier reparti sur les jours ouvrables du
            // mois entier, comme les conges pris (`conges::lignes_du_mois`), quel que soit le jour ou le contrat finit.
            let maintien = (solde * salaire_d_un_jour_ouvrable(salaire, mois, chomes)?).au_centime();
            // Les jours pris ce mois-ci ont deja consomme le report d'abord :
            // le reste du report est ce qui se paie au dixieme d'avant.
            let entame = plus_petit(pris_ce_mois, cpt.report_restant());
            let mut cpt2 = cpt.clone();
            cpt2.reports = cpt.reports - entame;
            let ind = cpt2.indemnite_des_jours(solde, maintien)?;
            stc.conges_payes = Some((stc.lignes.len(), solde, ind.retenu));
            stc.lignes.push(ligne(&permanents::regles()?.conges_payes.indemnite_compensatrice.rubrique, PaiementDeLigne::Jours(solde, taux_au_montant(ind.retenu, solde)?)));
            stc.avertissements.push(info(format!(
                "{} : congés acquis et non pris, {}, payés {} (le dixième donnait {}, le maintien {} ; L3141-24 et L3141-28).",
                qui,
                en_jours(solde),
                euros(ind.retenu),
                euros(ind.dixieme),
                euros(ind.maintien)
            )));
        } else if solde < Jours::ZERO {
            stc.avertissements.push(avertir(format!(
                "{} : le compteur de congés est négatif ({} jours) : le salarié \
                 a pris plus que ce qu'il a acquis. La retenue sur le solde de \
                 tout compte n'est pas calculée : elle se décide, et elle est \
                 encadrée. À régler à la main.",
                qui,
                jours_dits(solde)
            )));
        }
    }

    // --- l'indemnite de fin de CDD (L1243-8)
    let cdi = if nat.duree_indeterminee { None } else { compagnie.cdi_a_l_issue(e, &fin)? };
    match permanents::precarite_due(&nat, motif)? {
        None if cdi.is_some() => {
            stc.avertissements.push(info(format!(
                "{} : pas d'indemnité de fin de contrat : les relations de travail se poursuivent par un CDI, à compter du {} (L1243-8).",
                qui,
                cdi.iter().map(|j| j.jj_mm_aaaa()).collect::<String>()
            )));
        }
        None => {
            if e.precarite_due == Some(false) {
                stc.avertissements.push(info(format!(
                    "{} : indemnité de précarité écartée à la main{}.",
                    qui,
                    e.precarite_pourquoi.as_deref().filter(|p| !p.is_empty()).map(|p| format!(" ({})", p)).into_iter().collect::<String>()
                )));
            } else {
                let total = remuneration_du_contrat(ctx, compagnie, e, mois, brut_des_lignes(ctx, deja)?)?;
                // Le taux de la loi : la fiche Employeur ne porte aucun accord qui le change.
                let montant = permanents::indemnite_precarite(total)?;
                if montant > Montant::ZERO {
                    // Une ligne en pourcentage : sa base, la remuneration totale, et le taux de la loi en pourcentage ; elle
                    // paie le montant de `indemnite_precarite`.
                    let pourcentage = permanents::regles()?.indemnite_precarite.taux.en_taux();
                    stc.lignes.push(LignePaie::en_pourcentage(
                        permanents::regles()?.indemnite_precarite.rubrique.clone(),
                        courte(total),
                        courte(pourcentage),
                    ));
                    let pour_cent = socle::texte::virgule(pourcentage);
                    stc.avertissements.push(info(format!(
                        "{} : indemnité de fin de contrat {} % sur {} de \
                         rémunération totale = {} (L1243-8).",
                        qui, pour_cent, euros(total), euros(montant)
                    )));
                } else {
                    // Une indemnite nulle ne s'ecrit pas : la norme refuse `0.00`.
                    stc.avertissements.push(avertir(format!(
                        "{} : indemnité de fin de contrat nulle : la \
                         rémunération totale du contrat, chacun de ses mois \
                         payé, est de {} (L1243-8).",
                        qui, euros(total)
                    )));
                }
            }
        }
        Some(pourquoi) => {
            if !nat.duree_indeterminee {
                stc.avertissements.push(info(format!(
                    "{} : pas d'indemnité de fin de contrat : {}",
                    qui, pourquoi
                )));
            }
        }
    }

    // --- le preavis non effectue : L1234-5 pour un licenciement ; les autres fins de contrat ont leurs articles
    // (`preavis.indemnite_compensatrice`), et certaines n'ouvrent aucune indemnite (037, 059, 039, 091).
    let contrat = Periode::du_au(compagnie.debut_du_service(e)?, fin)?;
    let anciennete = contrat.anciennete();
    let mut anciennete_de_l_indemnite = anciennete;
    let indemnite = if e.preavis_non_effectue == Some(true) {
        Some(permanents::indemnite_de_preavis(motif)?)
    } else {
        None
    };
    if let Some(IndemniteDePreavis::Aucune(texte)) = &indemnite {
        let saisi = if e.preavis_mois.is_some() {
            " La durée du préavis saisie n'y change rien."
        } else {
            ""
        };
        stc.avertissements.push(avertir(format!(
            "{} : préavis déclaré non effectué, et aucune indemnité compensatrice de préavis n'est due pour ce motif : \
             le logiciel n'écrit pas de ligne.{} {}",
            qui, saisi, texte
        )));
    } else if let Some(indemnite) = &indemnite {
        let duree = duree_du_preavis(ctx, e, emploi, anciennete, motif, age(ctx, e)?)?;
        let mut mois_preavis = duree.duree.as_ref().map(|d| d.mois);
        if let Some(saisi) = e.preavis_mois {
            if let Some(d) = &duree.duree {
                if saisi < d.mois {
                    stc.avertissements.push(avertir(format!(
                        "{} : préavis de {} mois saisi, et {} en donne {}. Un contrat peut accorder plus que la loi et la \
                         convention, jamais moins (code du travail, art. L1234-1).",
                        qui, texte::dit(saisi), d.qui(), texte::dit(d.mois)
                    )));
                }
            }
            mois_preavis = Some(saisi);
        } else if mois_preavis.is_none() {
            let pourquoi = match &duree.pourquoi {
                Some(p) => p.clone(),
                None => "la durée du préavis ne se lit ni de la loi ni de la convention : saisissez-la (préavis, en mois)".to_string(),
            };
            return Err(socle::refus!("{} : préavis non effectué, et {}", qui, pourquoi));
        }
        match mois_preavis.filter(|m| !m.est_nul()) {
            Some(m) => {
                // « L'inexécution du préavis de licenciement n'a pas pour conséquence d'avancer la date à laquelle le
                // contrat prend fin » (C. trav. L1234-4, `code-du-travail/xml/L1234-4.xml`) : l'ancienneté que
                // l'indemnité de licenciement compte (R1234-1, « par année de service dans l'entreprise ») court
                // jusqu'au terme du préavis.
                if matches!(indemnite, IndemniteDePreavis::Licenciement) {
                    if let Some(terme) = terme_du_preavis(&fin, m)? {
                        anciennete_de_l_indemnite = Anciennete::entre(&contrat.debut(), &terme);
                        stc.avertissements.push(info(format!(
                            "{} : le préavis non effectué ne fait pas finir le contrat plus tôt (code du travail, L1234-4) : \
                             l'ancienneté de l'indemnité de licenciement se compte jusqu'au {}, terme du préavis (lecture : il court du lendemain de la fin du travail).",
                            qui,
                            terme.jj_mm_aaaa()
                        )));
                    }
                }
                // La rubrique, et avec elle le code du bloc 52, suit le motif : 023, ou 032 pour le 092 (L1226-14).
                let rubrique = permanents::rubrique_de_l_indemnite_de_preavis(motif)?;
                // Les mois du preavis sont la part du mois que la ligne paie (sa rubrique compte des mois).
                // L1226-16 : « Les indemnités prévues aux articles L. 1226-14 et L. 1226-15 sont calculées sur la base du
                // salaire moyen qui aurait été perçu » ; celle du preavis du 092 en est (`salaire_reconstitue`).
                let par_mois = if motif == Some(MotifDeRupture::InaptitudeProfessionnelle) { salaire_reconstitue(ctx, e)? } else { salaire };
                stc.lignes.push(LignePaie::composee(rubrique, PaiementDeLigne::PartDuMois(courte(m), courte(par_mois))));
                let article = match indemnite {
                    IndemniteDePreavis::AutreArticle(t) => format!(" Pour ce motif, l'indemnité vient d'un autre article : {}", t),
                    IndemniteDePreavis::ATrancher(t) => format!(
                        " Pour ce motif, aucun texte déposé ne dit si L1234-5 s'applique, ni qu'il ne s'applique pas : {} \
                         A trancher.",
                        t
                    ),
                    IndemniteDePreavis::Licenciement | IndemniteDePreavis::Aucune(_) => String::new(),
                };
                // L1234-5 : « indemnité de congés payés comprise » ; un mois de travail acquiert ses jours (L3141-3).
                let jours = permanents::regles()?.conges_payes.acquisition.jours_par_mois * m;
                let paye = m * salaire;
                let conges = conges_non_effectues(ctx, e, emploi, mois, &fin, jours, salaire, paye.au_centime(), &mut stc)?;
                stc.avertissements.push(avertir(format!(
                    "{} : {} mois de préavis non effectué, payés {} \
                     (L1234-5){}. L'article le veut « indemnité de congés payés comprise » : {}{}",
                    qui,
                    socle::texte::virgule(m),
                    euros(paye),
                    if duree.dit.is_empty() { String::new() } else { format!(" ; {}", duree.dit) },
                    conges,
                    article
                )));
            }
            None => {
                // Un preavis a zero n'est pas un preavis de zero mois : il n'y en a pas.
                let sans = permanents::raison_sans_preavis(motif, !nat.duree_indeterminee)?;
                let raison = match sans.or(duree.pourquoi.filter(|p| !p.is_empty())) {
                    Some(r) => r,
                    None => "aucun préavis pour ce motif.".to_string(),
                };
                stc.avertissements.push(info(format!(
                    "{} : préavis déclaré non effectué, et il n'y a pas de \
                     préavis à payer : {}",
                    qui, raison
                )));
            }
        }
    }

    // --- le delai de prevenance d'une fin d'essai a l'initiative de l'employeur (L1221-25)
    delai_de_prevenance(ctx, au, e, emploi, mois, deja, &fin, salaire, motif, &nat, &qui, compagnie.premier_engagement(salarie_de(e)?), &mut stc)?;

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
            stc.avertissements.push(avertir(format!(
                "{} : {} Le signalement de fin de contrat le refusera tel quel.",
                qui, pourquoi
            )));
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
    ctx: &Contexte, au: &AuMois, e: &Carte, emploi: &EmploiEngagement, mois: Mois, deja: &[LignePaie], fin: &socle::date::Jour, salaire: MontantUnitaire, motif: Option<MotifDeRupture>, nat: &Nature,
    qui: &str, premier: R<Option<socle::date::Jour>>, stc: &mut Solde,
) -> R<()> {
    let Some(regle) = permanents::regle_du_delai_de_prevenance(motif)? else {
        return Ok(());
    };
    // Un CDD : seulement s'il stipule une periode d'essai d'au moins une semaine (L1221-25, renvoi a L1242-10).
    if !nat.duree_indeterminee {
        let minimum = regle.cdd_essai_minimum_jours;
        let Some(essai) = e.periode_essai_jours else {
            return Err(socle::echec::cle(format!(
                "{} : fin de période d'essai à l'initiative de l'employeur (034) d'un contrat à durée déterminée : L1221-25 \
                 ne donne un délai de prévenance que si le contrat stipule une période d'essai d'au moins une semaine. \
                 La saisie ne dit pas celle du contrat, en jours ; le moteur ne la devine pas.",
                qui
            ), "periode_essai_jours"));
        };
        if essai < minimum {
            stc.avertissements.push(info(format!(
                "{} : période d'essai stipulée de {}, moins d'une semaine : pas de délai de prévenance (L1221-25), \
                 rien à payer.",
                qui,
                essai
            )));
            return Ok(());
        }
    }
    if e.faute_grave == Some(true) {
        stc.avertissements.push(info(format!(
            "{} : fin de période d'essai pour faute grave : pas d'indemnité du délai de prévenance (L1221-25, « sauf s'il a \
             commis une faute grave »).",
            qui
        )));
        return Ok(());
    }
    let Some(notification) = e.notification_rupture else {
        return Err(socle::echec::cle(format!(
            "{} : fin de période d'essai à l'initiative de l'employeur (034) : la date de notification de la rupture n'est \
             pas dite (« Notifiée le »). Le délai de prévenance de L1221-25 se compte depuis elle, selon la présence \
             du salarié ; le moteur ne la devine pas.",
            qui
        ), "notification_rupture"));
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
    let dit = format!(
        "fin de période d'essai notifiée le {} après {} de présence : délai de prévenance de {}, jusqu'au {}",
        notification.jj_mm_aaaa(),
        delai.presence_jours,
        delai.texte,
        delai.expiration.jj_mm_aaaa()
    );
    if delai.expiration <= *fin {
        stc.avertissements.push(info(format!(
            "{} : {} ; le contrat finit le {} : délai respecté, rien à payer.",
            qui,
            dit,
            fin.jj_mm_aaaa()
        )));
        return Ok(());
    }
    // La part non effectuee : du lendemain de la fin au dernier jour du delai, le salaire de chaque mois traverse pour ses
    // heures (`droit::periodes::part_du_mois`, l'horaire reel du mois).
    let non_effectue = Periode::du_au(fin.apres(socle::date::Duree::jours(1))?, delai.expiration)?;
    let (mut fraction, mut jours) = (Coefficient::ZERO, Jours::ZERO);
    for mois_de_j in non_effectue.mois() {
        let Some(dans_le_mois) = non_effectue.croise(&Periode::du_mois(mois_de_j)) else { continue };
        let horaire = crate::conges::horaire_du_mois(ctx, au, salarie_de(e)?, &debut, premier.clone(), mois_de_j)?;
        let part = droit::periodes::part_du_mois(&dans_le_mois, mois_de_j, droit::periodes::RegleDuMoisIncomplet::HoraireReel, &horaire)?;
        fraction += part.fraction;
        jours += part.jours;
    }
    stc.lignes.push(ligne(&regle.rubrique, PaiementDeLigne::PartDuMois(fraction, salaire)));
    let montant = (fraction * salaire).au_centime();
    let conges = conges_non_effectues(ctx, e, emploi, mois, fin, jours_acquis(&non_effectue)?, salaire, montant, stc)?;
    let avantages = avantages_du_mois(ctx, deja)?;
    let avantages = if avantages.is_empty() {
        "Les avantages : le bulletin de ce mois n'en porte aucun, il n'y a rien à ajouter.".to_string()
    } else {
        format!(
            "Les avantages : le bulletin de ce mois porte {} ; la part qui en revient aux jours du délai n'est pas ajoutée \
             (le logiciel ne sait pas la compter) : l'ajouter à la main.",
            avantages.join(", ")
        )
    };
    stc.avertissements.push(avertir(format!(
        "{} : {} ; le contrat finit le {} : délai non effectué, {} de travail, payé {} au salaire mensuel, pour \
         leurs heures (L1221-25, indemnité compensatrice ; DSN 52 : 017). L1221-25 la veut « indemnité compensatrice de congés \
         payés comprise » : {} {} Le décompte de la présence et du délai est une lecture (permanents-base.json, \
         `preavis.delai_de_prevenance.note`).",
        qui,
        dit,
        fin.jj_mm_aaaa(),
        en_jours(jours),
        euros(montant),
        conges,
        avantages
    )));
    Ok(())
}

/// LE SALAIRE D'UN JOUR OUVRABLE au maintien (L3141-24, II) : le salaire mensuel `salaire` reparti sur les jours
/// ouvrables du mois entier `mois` (`droit::conges::jours_ouvrables`). Un mois en compte toujours (six jours par semaine,
/// hors les feries chomes) : aucun est un defaut du calendrier, qui remonte.
pub(crate) fn salaire_d_un_jour_ouvrable(salaire: MontantUnitaire, mois: Mois, chomes: Option<droit::fiche::JoursFeriesChomes>) -> R<MontantUnitaire> {
    let jours = NonNul::de(jours_ouvrables(&Periode::du_mois(mois), chomes)?).ok_or_else(|| socle::refus!(socle::du_logiciel!("Le mois {} n'a aucun jour ouvrable."), mois))?;
    Ok(salaire.par_jour(jours))
}

/// LES CONGES D'UN TEMPS PAYE SANS ETRE EFFECTUE : le delai de prevenance (L1221-25) et le preavis (L1234-5) sont payes
/// « indemnité compensatrice de congés payés comprise ». Les `jours` que ce temps aurait acquis (L3141-3), payes au plus
/// favorable du dixieme de ce qu'il paie (`montant`, sa remuneration) et du maintien (le salaire du mois `mois` sur ses
/// jours ouvrables, comme le solde ; L3141-24), s'ajoutent a la ligne de l'indemnite compensatrice de conges payes du
/// solde, ou en font une. Un salarie dont la caisse des Conges Spectacles paie les conges n'en a pas chez l'employeur
/// (L3141-30). Rend la phrase qui le dit.
fn conges_non_effectues(
    ctx: &Contexte, e: &Carte, emploi: &EmploiEngagement, mois: Mois, fin: &socle::date::Jour, jours: Jours, salaire: MontantUnitaire, montant: Montant,
    stc: &mut Solde,
) -> R<String> {
    if crate::calcul::saisie_declaree_a_la_caisse_des_conges(ctx, e, emploi, fin)? {
        return Ok("ses congés sont payés par la caisse des Congés Spectacles (L3141-30), rien à ajouter.".to_string());
    }
    if jours.est_nul() {
        return Ok("ce temps n'acquiert aucun jour de congé.".to_string());
    }
    let par_jour = salaire_d_un_jour_ouvrable(salaire, mois, ctx.entreprise.feries_chomes())?;
    let ind = permanents::indemnite_conges(jours, montant, jours, (jours * par_jour).au_centime())?;
    let rubrique = permanents::regles()?.conges_payes.indemnite_compensatrice.rubrique.clone();
    let (rang, total_jours, total) = match stc.conges_payes {
        Some((rang, j, m)) => (rang, j + jours, m + ind.retenu),
        None => (stc.lignes.len(), jours, ind.retenu),
    };
    let l = ligne(&rubrique, PaiementDeLigne::Jours(total_jours, taux_au_montant(total, total_jours)?));
    match stc.lignes.get_mut(rang) {
        Some(x) => *x = l,
        None => stc.lignes.push(l),
    }
    stc.conges_payes = Some((rang, total_jours, total));
    Ok(format!(
        "ces jours acquièrent {} de congé (L3141-3), payés {} (L3141-24), ajoutés à l'indemnité compensatrice de \
         congés payés.",
        en_jours(jours),
        euros(ind.retenu)
    ))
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
/// qu'une lecture), son article, ce qui manque pour le dire, et le delai de prevenance d'une retraite.
struct Conventionnelle {
    releve: bool,
    article: Option<String>,
    bas: Option<Montant>,
    haut: Option<Montant>,
    pourquoi: Option<String>,
    prevenance_mois: Option<socle::date::Duree<socle::date::EnMois>>,
}

impl Conventionnelle {
    fn de_la_retraite(r: clauses::Retraite) -> Conventionnelle {
        Conventionnelle { releve: r.releve, article: r.article, bas: r.montant, haut: r.montant, pourquoi: r.pourquoi, prevenance_mois: r.prevenance_mois }
    }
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
    let mut conv_article: Option<String> = None;
    let mut conv_releve = false;
    let mut supplement_rub = format!("{}_conventionnelle", rubrique_sec);
    // Le palier de la loi (en annees) et ses mois de salaire, au depart a la retraite.
    let mut palier: Option<(Anciennete, socle::grandeurs::MoisDeSalaire)> = None;
    let (legale, article, quoi, c): (permanents::IndemniteLegale, &str, &str, Conventionnelle);

    if fin_cdi == permanents::FinDeCdi::DepartALaRetraite {
        let depart = permanents::indemnite_depart_retraite(anciennete, &mut retenu)?;
        palier = depart.palier.filter(|p| *p != Anciennete::ZERO).map(|p| (p, depart.mois));
        legale = permanents::IndemniteLegale { montant: depart.montant, du: depart.du, pourquoi: depart.pourquoi, annees: None };
        article = "L1237-9 et D1237-1";
        quoi = "départ à la retraite";
        c = Conventionnelle::de_la_retraite(clauses::indemnite_depart_retraite(idcc, anciennete, &mut retenu)?);
    } else if fin_cdi == permanents::FinDeCdi::MiseALaRetraite {
        legale = permanents::indemnite_mise_a_la_retraite(anciennete, &mut retenu)?;
        article = "L1237-7";
        quoi = "mise à la retraite";
        stc.avertissements.push(avertir(format!(
            "{} : mise à la retraite : la condition d'âge n'est pas \
             vérifiée par le logiciel (L1237-5 renvoie à L351-8 du code de la \
             sécurité sociale). Si elle n'est pas remplie, « la rupture du \
             contrat de travail par l'employeur constitue un licenciement » \
             (L1237-8), et ce qui est déclaré ici serait faux.",
            qui
        )));
        annexe_dite(&prof)?;
        let mise = clauses::indemnite_mise_a_la_retraite(idcc, anciennete, &mut retenu)?;
        let vise = prof.categorie == Some(droit::fiche::CategorieConventionnelle::CadreDeDirection) && ctx.entreprise.annexe_convention.dite() == Some(&droit::fiche::AnnexeConvention::A1) && anciennete > Anciennete::ans(10);
        if let Some(cdd) = mise.cadre_de_direction.as_ref().filter(|_| vise) {
            stc.avertissements.push(avertir(format!(
                "{} : mise à la retraite d'un cadre de direction de plus de dix ans d'ancienneté : {} ({}) fixe l'indemnité à « 6 mois de \
                 salaires minimum », et le texte ne dit pas quel salaire. Le logiciel compte ce que la loi donne ; si la convention \
                 donne plus, écrivez le montant dans la case « {} ».",
                qui,
                clauses::nom(idcc),
                cdd,
                crate::carte::libelle(LA_CASE)
            )));
            dite_par_la_compagnie = true;
        }
        c = Conventionnelle::de_la_retraite(mise);
    } else {
        let rc = permanents::indemnite_rupture_conventionnelle(anciennete, &mut retenu)?;
        if let (Some(_), Some(pourquoi)) = (rc.plancher, rc.pourquoi.as_deref().filter(|p| !p.is_empty())) {
            stc.avertissements.push(info(format!("{} : {}", qui, pourquoi)));
        }
        legale = permanents::IndemniteLegale { montant: du_ou_rien(rc.plancher), du: rc.plancher.is_some(), pourquoi: rc.pourquoi, annees: None };
        article = "L1237-13";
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
        let mut cc = Conventionnelle { releve: lic.releve, article: lic.article.clone(), bas: None, haut: None, pourquoi: lic.pourquoi.clone(), prevenance_mois: None };
        if let (true, Some(rc_sec)) = (lic.du, rc_sec) {
            cc.bas = lic.bas;
            cc.haut = lic.haut;
            let renvoi = lic.article.as_deref().ok_or_else(|| socle::echec::refus("l'indemnité conventionnelle de licenciement est due sans dire son article"))?;
            cc.article = Some(format!("{} (art. {}, qui renvoie à {})", clauses::nom(idcc), rc_sec.article, renvoi));
        }
        c = cc;
    }
    if c.releve {
        conv_releve = true;
        conv_article = c.article.clone();
        conv_bas = c.bas;
        conv_haut = c.haut;
    }
    let conv_pourquoi = c.pourquoi.clone();
    // Une indemnite legale qui n'est pas due dit pourquoi (`permanents`).
    let pourquoi_legal = || legale.pourquoi.as_deref().ok_or_else(|| socle::refus!("{} : l'indemnité légale de {} n'est pas due et ne dit pas pourquoi", qui, quoi));

    let du_legal = legale.du;
    let m_legal = if du_legal { legale.montant } else { Montant::ZERO };
    let bas = plus_grand(m_legal, du_ou_rien(conv_bas.filter(|b| !b.est_nul())));
    let mut haut = plus_grand(m_legal, du_ou_rien(conv_haut.filter(|b| !b.est_nul())));
    // La convention donne un montant que le logiciel ne sait pas compter : ce que la case dit est du.
    if let (true, Some(saisi)) = (dite_par_la_compagnie, saisi) {
        haut = plus_grand(haut, saisi);
    }
    let du = du_legal || bas > Montant::ZERO;
    let phrase = phrase_de_la_convention(conv_releve, conv_article.as_deref(), conv_bas, conv_haut, m_legal, conv_pourquoi.as_deref(), idcc);

    if fin_cdi == permanents::FinDeCdi::MiseALaRetraite {
        impot = Exoneration::DansLaLimite { au_moins: haut, alinea: Alinea::MiseALaRetraite };
    }
    let montant = match saisi {
        Some(saisi) => saisi,
        None => bas,
    };
    if saisi.is_some() {
        if montant < bas {
            stc.avertissements.push(avertir(format!(
                "{} : indemnité de {} de {}, inférieure au minimum de {} (loi, {} : {} ; {}).",
                qui, quoi, euros(montant), euros(bas), article, euros(m_legal), phrase
            )));
        }
    } else if let (Some(cb), Some(ch)) = (conv_bas, conv_haut) {
        if cb != ch && ch > m_legal && fin_cdi != permanents::FinDeCdi::RuptureConventionnelle {
            stc.avertissements.push(avertir(format!(
                "{} : {} se lit de deux façons, de {} à {} ; la loi donne {}. Le logiciel verse {} ; pour en verser plus, écrivez le \
                 montant dans la case « {} ».",
                qui,
                l_article(conv_article.as_deref(), idcc),
                euros(cb),
                euros(ch),
                euros(m_legal),
                euros(bas),
                crate::carte::libelle(LA_CASE)
            )));
        }
    }

    if !du && saisi.is_none() {
        stc.avertissements.push(info(format!(
            "{} : pas d'indemnité légale de {} : {} Et {}.",
            qui,
            quoi,
            pourquoi_legal()?,
            phrase
        )));
        return Ok(());
    }
    if fin_cdi == permanents::FinDeCdi::RuptureConventionnelle && saisi.is_none() {
        // Le montant est celui de la convention signee, que le moteur n'a pas.
        stc.avertissements.push(avertir(format!(
            "{} : rupture conventionnelle : l'indemnité spécifique est due, \
             et son montant est celui de la convention \
             signée, que le logiciel n'a pas. Le plancher légal est de {} \
             ({}) ; {}. Écrivez le montant convenu dans la case « {} ».",
            qui,
            euros(m_legal),
            article,
            phrase,
            crate::carte::libelle(LA_CASE)
        )));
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
        stc.avertissements.push(info(format!(
            "{} : pas d'indemnité de {} : {} Et {}.",
            qui,
            quoi,
            pourquoi_legal()?,
            phrase
        )));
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
        let avis = if conv_releve { Vec::new() } else { vec![CONVENTION_INCONNUE.to_string()] };
        partager(ctx, compagnie, au, e, mois, Versee { quoi, total: montant, m_legal, du: due, csg_laisse: plus_grand(due, plus_petit(montant, csg_laisse)), impot, imposable, avis }, &rubriques, stc)?
    };
    if !du {
        // Ni la loi ni la convention n'en doivent : pas de salaire de reference a dire.
        return Ok(());
    }
    let reference = salaire_de_reference(&mut lue, ctx, compagnie, e, mois, absence)?;
    let detail = match palier {
        Some((ans, mois)) => format!(", palier de {} ans de la loi, {} mois de salaire", ans.ans_revolus_dits(), mois.ecrits_sans_zero()),
        None => String::new(),
    };
    stc.avertissements.push(info(format!(
        "{} : indemnité de {} {} ({} mois d'ancienneté{}, salaire de \
         référence {}, {}). Loi ({}) : {} ; {}.{}",
        qui,
        quoi,
        euros(montant),
        anciennete.au_demi_mois_superieur().mois_dits(),
        detail,
        euros(reference.retenu),
        reference.regle,
        article,
        euros(m_legal),
        phrase,
        if supplement > Montant::ZERO {
            format!(" Le supplément de {} se déclare à part, sous son code conventionnel.", euros(supplement))
        } else {
            String::new()
        }
    )));
    if let Some(prevenance) = c.prevenance_mois.filter(|m| !m.nulle() && fin_cdi != permanents::FinDeCdi::RuptureConventionnelle) {
        stc.avertissements.push(avertir(format!(
            "{} : {} impose un délai de prévenance de {}, par lettre \
             recommandée, à qui prend l'initiative du départ à la retraite. \
             Le logiciel ne le vérifie pas.",
            qui,
            l_article(conv_article.as_deref(), idcc),
            prevenance
        )));
    }
    Ok(())
}

/// Ce que la convention a dit d'une indemnite de rupture, en une phrase.
fn phrase_de_la_convention(
    releve: bool,
    article: Option<&str>,
    bas: Option<Montant>,
    haut: Option<Montant>,
    m_legal: Montant,
    pourquoi: Option<&str>,
    idcc: Option<&droit::fiche::Idcc>,
) -> String {
    if !releve {
        return format!("les clauses de {} ne sont pas relevées : seule la loi est calculée", clauses::nom(idcc));
    }
    let article = l_article(article, idcc);
    let Some(bas) = bas else {
        return format!(
            "{} n'ouvre rien ici{}",
            article,
            pourquoi.filter(|p| !p.is_empty()).map(|p| format!(" ({})", p)).into_iter().collect::<String>()
        );
    };
    if let Some(haut) = haut.filter(|h| *h != bas) {
        format!("{} donne de {} à {} selon la lecture", article, euros(bas), euros(haut))
    } else if bas == m_legal {
        format!("{} donne la même chose", article)
    } else if bas > m_legal {
        format!("{} donne {}, et c'est elle qui s'applique", article, euros(bas))
    } else {
        format!("{} donne moins ({}) : la loi s'applique", article, euros(bas))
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

const CONVENTION_INCONNUE: &str = "Le logiciel ne connaît pas l'indemnité de votre convention : si elle donne plus que la loi, la CSG ne porte pas sur ce qu'elle ajoute, et le logiciel la compte. Envoyez-nous son texte par « Un problème, une idée ? ».";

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
    fn nom(self) -> &'static str {
        match self {
            Alinea::Licenciement => "3°",
            Alinea::MiseALaRetraite => "4°",
            Alinea::RuptureConventionnelle => "6°",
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
    /// Ce que l'avis dit en plus, quand elle passe le du.
    avis: Vec<String>,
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
    let limites = &permanents::regles()?.regime_des_indemnites_de_rupture.plafonds;
    let annuel = ctx.plafond_securite_sociale(mois.annee())?.mensuel().fois(12);
    let deux_plafonds = annuel * limites.cotisations_exoneration_pass;
    let entiere = v.total > annuel * limites.cotisations_au_premier_euro_pass;
    let avant = socle::mois::Annee::du_mois(mois).precedente()?;
    let mut lu = None;
    let hors_impot = match v.impot {
        Exoneration::LeDu => v.du,
        Exoneration::DansLaLimite { au_moins, .. } if v.total <= au_moins => v.total,
        Exoneration::DansLaLimite { au_moins, alinea } => {
            let annee = lu.insert(brut_de_l_annee(ctx, compagnie, e, avant)?);
            let limite = plus_grand((v.total * limites.impot_part_de_l_indemnite).au_centime(), (annee.brut * limites.impot_annees_de_brut).au_centime());
            let plafonds = if alinea == Alinea::MiseALaRetraite { limites.impot_exoneration_pass_mise_a_la_retraite } else { limites.impot_exoneration_pass };
            plus_petit(v.total, plus_grand(au_moins, plus_petit(limite, annuel * plafonds)))
        }
    };
    let hors_cotisations = if entiere { Montant::ZERO } else { plus_petit(hors_impot, deux_plafonds) };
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
    let mut phrases = vec![match v.total - v.du {
        plus if plus > Montant::ZERO => format!("{} : l'indemnité de {} est de {}, soit {} de plus que ce qui est dû ({}).", qui(ctx, e), v.quoi, euros(v.total), euros(plus), euros(v.du)),
        _ => format!("{} : l'indemnité de {} est de {}.", qui(ctx, e), v.quoi, euros(v.total)),
    }];
    phrases.extend(v.avis);
    if sans_csg > Montant::ZERO && v.du > Montant::ZERO {
        phrases.push(format!(
            "{} ne paient rien, pas même la CSG : votre convention ne fixe pas d'indemnité de rupture conventionnelle, c'est ce qu'un licenciement aurait donné (code de la sécurité sociale, art. L136-1-1, III, 5°, a ; BOSS, Indemnités de rupture, § 970).",
            euros(sans_csg)
        ));
    } else if sans_csg > Montant::ZERO {
        phrases.push(format!(
            "{} ne paient rien, pas même la CSG : c'est ce qu'un licenciement ordinaire aurait donné, ou deux dixièmes d'un mois de salaire avant huit mois d'ancienneté (code de la sécurité sociale, art. L136-1-1, III, 5°, a ; BOSS, Indemnités de rupture, § 410).",
            euros(sans_csg)
        ));
    }
    let alinea = match v.impot {
        Exoneration::LeDu => None,
        Exoneration::DansLaLimite { alinea, .. } => Some(alinea),
    };
    let texte = alinea.into_iter().map(|a| format!("code général des impôts, art. 80 duodecies, 1, {}", a.nom())).collect::<String>();
    if csg_seule > Montant::ZERO && v.imposable {
        phrases.push(format!(
            "{} ne paient pas de cotisations (code de la sécurité sociale, art. L242-1, II, 7°), mais s'imposent, parce que la personne a droit à une pension de retraite ({}), et paient la CSG et la CRDS, sans abattement (code de la sécurité sociale, art. L136-1-1, III, 5°, a).",
            euros(csg_seule),
            texte
        ));
    } else if csg_seule > Montant::ZERO {
        phrases.push(format!(
            "{} ne paient ni impôt ni cotisations ({} ; code de la sécurité sociale, art. L242-1, II, 7°), mais la CSG et la CRDS, sans abattement (même code, art. L136-1-1, III, 5°, a).",
            euros(csg_seule),
            texte
        ));
    }
    if entiere {
        phrases.push(format!(
            "Elle dépasse {} plafonds annuels de la Sécurité sociale ({}) : elle cotise entière (code de la sécurité sociale, art. L242-1, II, 7°).",
            socle::grandeurs::ecrit::sans_zero::dit(limites.cotisations_au_premier_euro_pass),
            euros(annuel * limites.cotisations_au_premier_euro_pass)
        ));
    } else if hors_impot > deux_plafonds {
        phrases.push(format!(
            "Les cotisations n'exonèrent pas plus de {} plafonds annuels de la Sécurité sociale ({}) : code de la sécurité sociale, art. L242-1, II, 7°.",
            socle::grandeurs::ecrit::sans_zero::dit(limites.cotisations_exoneration_pass),
            euros(deux_plafonds)
        ));
    }
    if cotise_sans_s_imposer > Montant::ZERO {
        phrases.push(format!("{} cotisent sans s'imposer.", euros(cotise_sans_s_imposer)));
    }
    match (alinea, lu) {
        _ if soumise <= Montant::ZERO => {}
        (None, _) => phrases.push(format!(
            "{} cotisent et s'imposent comme un salaire : cette fin de contrat n'est pas un licenciement (code général des impôts, art. 80 duodecies, 1).",
            euros(soumise)
        )),
        (Some(a), Some(annee)) => {
            phrases.push(format!(
                "{} cotisent et s'imposent comme un salaire : la loi exonère au plus la moitié de l'indemnité, ou deux fois le brut de {} ({}), ou {} ({}).",
                euros(soumise),
                avant,
                euros(annee.brut),
                if a == Alinea::RuptureConventionnelle { "ce qu'un licenciement aurait donné" } else { "ce qui est dû" },
                texte
            ));
            if !annee.inconnus.is_empty() {
                let noms: Vec<String> = annee.inconnus.iter().map(|m| m.libelle(socle::mois::Graphie::Accentuee)).collect();
                phrases.push(format!("Le logiciel ne connaît pas ses paies de {} : importez-les, ce montant peut baisser.", noms.join(", ")));
            }
            phrases.extend(annee.illisibles);
        }
        (Some(_), None) => phrases.push(format!("{} cotisent et s'imposent comme un salaire.", euros(soumise))),
    }
    stc.avertissements.push(avertir(phrases.join(" ")));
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
    let service = compagnie.debut_du_service(e)?;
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
        if m >= service && (paies.is_empty() || paies.iter().any(|p| p.brut().is_none())) {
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
    let qui = qui(ctx, e);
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
    // occupait » : ce salaire remplace celui de référence (R1234-4), la loi compte le double, la convention son
    // indemnité sur le même salaire (INFERENCE : « sauf dispositions conventionnelles plus favorables » compare les deux
    // sur la base que L1226-16 donne aux indemnités de L1226-14).
    let speciale = motif == Some(MotifDeRupture::InaptitudeProfessionnelle);
    let mut lue = None;
    let legale = if speciale {
        permanents::indemnite_speciale_licenciement(anciennete, &mut || reference_de_l_indemnite(speciale, &mut lue, ctx, compagnie, e, mois, absence))?
    } else {
        permanents::indemnite_licenciement(anciennete, &mut || reference_de_l_indemnite(speciale, &mut lue, ctx, compagnie, e, mois, absence), motif)?
    };
    let conv = indemnite_conventionnelle(ctx, e, emploi, anciennete, &mut || reference_de_l_indemnite(speciale, &mut lue, ctx, compagnie, e, mois, absence), motif)?;
    let m_legal = if legale.du { legale.montant } else { Montant::ZERO };
    let conv_du = conv.du;
    let (conv_bas, conv_haut) = (conv.bas, conv.haut);
    let bas = plus_grand(m_legal, if conv_du { du_ou_rien(conv_bas) } else { Montant::ZERO });
    let haut = plus_grand(m_legal, if conv_du { du_ou_rien(conv_haut) } else { Montant::ZERO });

    let montant;
    if let Some(saisi) = saisi {
        montant = saisi;
        if montant < bas {
            stc.avertissements.push(avertir(format!(
                "{} : indemnité de licenciement de {}, inférieure à ce qui est dû ({} : code du travail, art. L1234-9, {}{}).",
                qui,
                euros(montant),
                euros(bas),
                euros(m_legal),
                dit_conventionnel(&conv)?
            )));
        }
    } else {
        if conv_du && conv_bas != conv_haut && conv_haut.is_some_and(|h| h > m_legal) {
            stc.avertissements.push(avertir(format!(
                "{} : {} se lit de deux façons, qui ne donnent pas le même montant : {}. La loi donne {}. Le logiciel verse {} ; pour en \
                 verser plus, écrivez le montant dans la case « {} », jusqu'à {}.",
                qui,
                article_de(&conv)?,
                lectures(&conv)?,
                euros(m_legal),
                euros(bas),
                crate::carte::libelle(LA_CASE),
                euros(haut)
            )));
        }
        montant = bas;
    }
    if montant <= Montant::ZERO {
        let pourquoi = legale.pourquoi.clone().filter(|p| !p.is_empty()).or_else(|| conv.pourquoi.clone().filter(|p| !p.is_empty()));
        if let Some(pourquoi) = pourquoi {
            stc.avertissements.push(info(format!("{} : pas d'indemnité de licenciement : {}", qui, pourquoi)));
        }
        return Ok(());
    }
    let du = plus_petit(montant, haut);
    // L'indemnite speciale se declare sous son code (S21.G00.52.001 « 009 - Indemnité légale spéciale de licenciement »),
    // l'indemnite simple sous le sien ; ce que la convention donne de plus, en 021.
    let rubrique_legale = if speciale {
        const { droit::catalogue::CodeDeRubrique::du_moteur("indemnite_speciale_licenciement") }
    } else {
        permanents::regles()?.indemnite_licenciement.rubrique.clone()
    };
    let rubriques = RubriquesDuDu { legale: rubrique_legale, supplement: const { droit::catalogue::CodeDeRubrique::du_moteur("indemnite_licenciement_conventionnelle") } };
    // Un contrat qui va a son terme ne dit pas son motif : sa nature le donne.
    let motif_de_la_fin = motif.or(nat.motif_rupture_par_defaut());
    let licenciement = est_un_licenciement(motif_de_la_fin)?;
    let csg_laisse = if du > Montant::ZERO || !licenciement {
        du
    } else {
        let loi = permanents::indemnite_que_la_csg_laisse(anciennete, crate::conges::salaire_mensuel(ctx, e)?.fois(1), &mut || reference_de_l_indemnite(speciale, &mut lue, ctx, compagnie, e, mois, absence))?;
        let sans_faute = indemnite_conventionnelle(ctx, e, emploi, anciennete, &mut || reference_de_l_indemnite(speciale, &mut lue, ctx, compagnie, e, mois, absence), None)?;
        plus_grand(loi, if sans_faute.du { du_ou_rien(sans_faute.haut) } else { Montant::ZERO })
    };
    let mut avis = Vec::new();
    if !conv.releve {
        avis.push(CONVENTION_INCONNUE.to_string());
    }
    if motif_de_la_fin.is_none() {
        avis.push("Le motif de la fin n'est pas dit : elle est comptée comme celle d'un licenciement.".to_string());
    }
    let impot = if licenciement { Exoneration::DansLaLimite { au_moins: du, alinea: Alinea::Licenciement } } else { Exoneration::LeDu };
    let v = Versee { quoi: "licenciement", total: montant, m_legal, du, csg_laisse, impot, imposable: false, avis };
    let supplement = partager(ctx, compagnie, au, e, mois, v, &rubriques, stc)?;
    // Rien n'est du : pas de salaire de reference a dire, ni a lire.
    if du <= Montant::ZERO {
        return Ok(());
    }
    let (quoi, base, loi) = match speciale {
        true => ("indemnité spéciale de licenciement", format!("salaire reconstitué {}", euros(salaire_reconstitue(ctx, e)?.fois(1))), "Le double de l'indemnité légale (L1226-14)"),
        false => {
            let reference = salaire_de_reference(&mut lue, ctx, compagnie, e, mois, absence)?;
            ("indemnité de licenciement", format!("salaire de référence {}, {}", euros(reference.retenu), reference.regle), "Loi (L1234-9 et R1234-2)")
        }
    };
    stc.avertissements.push(info(format!(
        "{} : {} {} ({} mois d'ancienneté, {}). {} : {} ; {}.{}",
        qui,
        quoi,
        euros(montant),
        anciennete.au_demi_mois_superieur().mois_dits(),
        base,
        loi,
        euros(m_legal),
        phrase_conventionnelle(&conv, m_legal)?,
        if supplement > Montant::ZERO {
            format!(" Le supplément de {} se déclare à part, en 021.", euros(supplement))
        } else {
            String::new()
        }
    )));
    if conv.hors_primes && supplement > Montant::ZERO {
        let pris = if speciale { "le salaire reconstitué" } else { "les bruts des derniers mois" };
        stc.avertissements.push(avertir(format!(
            "{} : l'assiette de {} est le salaire de base, hors primes ; le \
             logiciel a pris {}. Si ce salaire compte des primes, écrivez dans \
             la case « {} » le montant recalculé sans elles.",
            qui,
            article_de(&conv)?,
            pris,
            crate::carte::libelle(LA_CASE)
        )));
    }
    Ok(())
}

/// L'article d'une indemnite que la convention releve (`clauses::indemnite_licenciement`) : une convention relevee le dit.
fn article_de(conv: &clauses::Indemnite) -> R<&str> {
    conv.article.as_deref().ok_or_else(|| socle::echec::livree(&droit::clauses::FICHIER, "indemnite_licenciement.article"))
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

fn lectures(conv: &clauses::Indemnite) -> R<String> {
    let l: Vec<String> = conv.lectures.iter().map(|(n, v)| format!("{} {}", n.replace('_', " "), euros(*v))).collect();
    Ok(l.join(" ; "))
}

/// Les montants d'une indemnite que la convention doit (`du`).
fn bas_et_haut(conv: &clauses::Indemnite) -> R<(Montant, Montant)> {
    let manque = || socle::echec::livree(&droit::clauses::FICHIER, "indemnite_licenciement");
    Ok((conv.bas.ok_or_else(manque)?, conv.haut.ok_or_else(manque)?))
}

fn dit_conventionnel(conv: &clauses::Indemnite) -> R<String> {
    if !conv.releve {
        return Ok(String::new());
    }
    let article = article_de(conv)?;
    if !conv.du {
        return Ok(format!(" et rien par {}", article));
    }
    let (bas, haut) = bas_et_haut(conv)?;
    Ok(if bas == haut {
        format!(" et {} par {}", euros(bas), article)
    } else {
        format!(" et de {} à {} par {}", euros(bas), euros(haut), article)
    })
}

/// Ce que la convention a dit, pour l'avertissement.
fn phrase_conventionnelle(conv: &clauses::Indemnite, m_legal: Montant) -> R<String> {
    if !conv.releve {
        let pourquoi = match &conv.pourquoi {
            Some(p) => p.clone(),
            None => "les clauses de la convention ne sont pas relevées".to_string(),
        };
        return Ok(format!("{} : seule la loi est calculée", pourquoi));
    }
    let article = article_de(conv)?;
    if !conv.du {
        let pourquoi = conv.pourquoi.as_deref().ok_or_else(|| socle::echec::livree(&droit::clauses::FICHIER, "indemnite_licenciement.pourquoi"))?;
        return Ok(format!("{} n'ouvre rien ici ({})", article, pourquoi));
    }
    let bas = bas_et_haut(conv)?.0;
    Ok(if bas == m_legal {
        format!("{} donne la même chose", article)
    } else if bas > m_legal {
        format!("{} donne {}, et c'est elle qui s'applique", article, euros(bas))
    } else {
        format!("{} donne moins ({}) : la loi s'applique", article, euros(bas))
    })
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
        true => Ok(salaire_reconstitue(ctx, e)?.fois(1)),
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
/// salarie, douze au plus avant `mois` : sa « duree de service » part du debut de son service (`debut_du_service`), comme
/// l'anciennete de l'indemnite elle-meme (`contrat.anciennete()`, plus haut) : les deux lisent la meme notion par le meme
/// jour, et un contrat a duree determinee que le CDI poursuit a son issue y entre (L1243-11). Un mois d'avant ce jour ne
/// compte pas, que d'autres salaries y soient payes ou non. Un salarie en arret pour sa sante a la fin du contrat prend
/// les mois d'avant cet arret ; une autre suspension sans salaire ne deplace rien, et ses mois comptent pour ce qu'ils
/// ont verse, zero s'ils n'ont rien verse (`droit::permanents::mois_du_salaire_de_reference`, qui cite les textes). Chaque
/// mois se lit par `brut_d_un_mois_de_service`, du plus recent au plus ancien : les trois premiers sont les trois derniers
/// mois ; son brut se range en ses deux parts (`parts_du_mois_de_reference`).
fn bruts_precedents(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, e: &Carte, mois: Mois, arret: Option<socle::date::Jour>) -> R<Vec<permanents::BrutDuMoisDeReference>> {
    let salarie = salarie_de(e)?;
    let depuis = compagnie.debut_du_service(e)?;
    let refus = |pourquoi: String| {
        socle::refus!(
            "Le salaire de référence de l'indemnité de fin de contrat (R1234-4) se calcule sur les bruts des douze et des trois \
             derniers mois : {}, puis refaire la fin du contrat.",
            pourquoi
        )
    };
    let mut bruts = Vec::new();
    let lus = permanents::mois_du_salaire_de_reference(mois, &depuis, arret.as_ref())?;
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
            format!(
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
    let refus = |pourquoi: String| {
        socle::refus!("L'indemnité de fin de contrat (L1243-8) se calcule sur la rémunération totale brute du contrat : {}, puis refaire la fin du contrat.", pourquoi)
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
