//! Les corrections des mois deja declares : la liste des corrections (`corrections_par_mois`, route `regularisations`) ;
//! et ce que la saisie d'un mois declare en dit (`modification_de_l_engagement`). Rien n'est ecrit.
//!
//! Corriger, c'est modifier l'engagement et le revalider. Ce qui est a corriger se tire de la comparaison entre la
//! version presente de l'engagement valide et celle sur laquelle la DSN est partie
//! (`engagement::etats::corrections_dues`).

use serde::Serialize;

use socle::date::{Jour, PeriodeOuverte};
use socle::echec::Classe;

use engagement::calcul::Paie;
use engagement::numeros::NumeroContrat;
use droit::avis::Avis;
use droit::contexte::Contexte;
use socle::echec::R;
use socle::grandeurs::{ecrit, Cachets, Heures, Jours, Montant};
use socle::mois::{Graphie, Mois};
use crate::etapes::Moteur;

// ------------------------------------------------------------------ le mois d'origine

/// Le resume d'une paie, comme la DSN la declare : ses montants au centime, son activite.
#[derive(Debug, Serialize)]
pub(crate) struct Resume {
    #[serde(serialize_with = "ecrit::centimes::serialize")]
    brut: Montant,
    #[serde(serialize_with = "ecrit::centimes::serialize")]
    net_a_payer: Montant,
    #[serde(serialize_with = "ecrit::centimes::serialize")]
    net_imposable: Montant,
    #[serde(serialize_with = "ecrit::centimes::serialize")]
    cotisations_salariales: Montant,
    #[serde(serialize_with = "ecrit::centimes::serialize")]
    cotisations_patronales: Montant,
    #[serde(serialize_with = "ecrit::centimes::serialize")]
    cout_employeur: Montant,
    #[serde(serialize_with = "ecrit::entier::serialize")]
    cachets: Cachets,
    /// Les heures au centieme ; `None` : un engagement qui ne compte pas d'heures.
    #[serde(serialize_with = "ecrit::sans_zero::option::serialize")]
    heures: Option<Heures>,
    #[serde(serialize_with = "ecrit::entier::serialize")]
    jours: Jours,
    remuneration: Vec<String>,
}

/// Ce que la correction declare : l'ecart de chaque montant et de l'activite, de la paie declaree a la presente.
#[derive(Debug, Serialize)]
pub(crate) struct Ecart {
    #[serde(serialize_with = "ecrit::texte::serialize")]
    brut: Montant,
    #[serde(serialize_with = "ecrit::texte::serialize")]
    net_a_payer: Montant,
    #[serde(serialize_with = "ecrit::texte::serialize")]
    net_imposable: Montant,
    #[serde(serialize_with = "ecrit::texte::serialize")]
    cotisations_salariales: Montant,
    #[serde(serialize_with = "ecrit::texte::serialize")]
    cotisations_patronales: Montant,
    #[serde(serialize_with = "ecrit::texte::serialize")]
    cout_employeur: Montant,
    #[serde(serialize_with = "ecrit::entier::serialize")]
    cachets: Cachets,
    /// `None` : l'une des deux paies ne compte pas d'heures.
    #[serde(serialize_with = "ecrit::sans_zero::option::serialize")]
    heures: Option<Heures>,
}

/// Les montants d'une paie au centime, dans l'ordre de `Resume`.
fn montants(p: &Paie) -> [Montant; 6] {
    [p.brut, p.net_a_payer, p.net_imposable, p.total_sal, p.total_pat, p.cout_employeur].map(Montant::au_centime)
}

/// Les heures d'une paie au centieme : la somme flottante des lignes (151,67 - 63) ne se montre pas avec ses residus.
fn heures(p: &Paie) -> Option<Heures> {
    p.engagement.heures.map(Heures::a_deux_decimales)
}

fn resume(p: &Paie) -> Resume {
    let [brut, net_a_payer, net_imposable, cotisations_salariales, cotisations_patronales, cout_employeur] = montants(p);
    Resume {
        brut,
        net_a_payer,
        net_imposable,
        cotisations_salariales,
        cotisations_patronales,
        cout_employeur,
        cachets: p.engagement.cachets,
        heures: heures(p),
        jours: p.engagement.jours,
        remuneration: p.remuneration.iter().map(|l| l.designation()).collect(),
    }
}

/// L'ecart de `avant` a `apres` : la page le montre sans le calculer (regle 2).
fn ecart(avant: &Paie, apres: &Paie) -> Ecart {
    let (a, b) = (montants(avant), montants(apres));
    let [brut, net_a_payer, net_imposable, cotisations_salariales, cotisations_patronales, cout_employeur] = std::array::from_fn(|i| b[i] - a[i]);
    let heures = match (heures(avant), heures(apres)) {
        (Some(x), Some(y)) => Some(y - x),
        _ => None,
    };
    Ecart { brut, net_a_payer, net_imposable, cotisations_salariales, cotisations_patronales, cout_employeur, cachets: apres.engagement.cachets - avant.engagement.cachets, heures }
}

/// Ce que la page dit d'une correction qui change les dates du contrat : les dates declarees, les corrigees, ce que la
/// DSN suivante en declare (`les_dates_d_un_contrat_declare`), et, quand le contrat court sur d'autres mois, que chacun
/// se corrige pour lui-meme.
fn phrase_des_dates(mois: Mois, declarees: &PeriodeOuverte, corrigees: &PeriodeOuverte) -> String {
    let mut quoi = Vec::new();
    if declarees.debut() != corrigees.debut() {
        quoi.push("la nouvelle date de début avec l'ancienne, dans un bloc « Changements contrat » (S21.G00.41.021, fiche net-entreprises 1952)");
    }
    if declarees.fin() != corrigees.fin() {
        quoi.push("la nouvelle fin dans un bloc « Fin du contrat » (S21.G00.62, fiche net-entreprises 1722) quand le contrat a fini");
    }
    let mut phrase = format!(
        "Dates corrigées : {} (déclaré : {}). La DSN suivante déclare {}.",
        bornes_en_clair(corrigees),
        bornes_en_clair(declarees),
        quoi.join(", et ")
    );
    let autres: Vec<Mois> = mois_des_bornes(corrigees).into_iter().chain(mois_des_bornes(declarees)).filter(|&m| m != mois).fold(Vec::new(), |mut v, m| {
        if !v.contains(&m) {
            v.push(m);
        }
        v
    });
    if !autres.is_empty() {
        phrase.push_str(&format!(
            " Le contrat court aussi sur {} : chaque mois se corrige pour lui-même, et la DSN suivante porte un versement par mois civil.",
            autres.iter().map(|m| m.libelle(Graphie::Accentuee)).collect::<Vec<_>>().join(" et ")
        ));
    }
    phrase
}

/// Les mois que couvre un contrat ; sans fin, le seul premier mois.
fn mois_des_bornes(b: &PeriodeOuverte) -> Vec<Mois> {
    match b.fermee() {
        Some(p) => p.mois(),
        None => vec![b.debut().mois_civil()],
    }
}

// ------------------------------------------------- modifier la paie d'un mois deja declare

/// `de septembre 2026`, `d'octobre 2026`.
pub(crate) fn de_mois_en_clair(mois: Mois) -> String {
    socle::texte::de(&mois.libelle(Graphie::Accentuee))
}

/// Ce qui arrive a la DSN reelle deposee de `mois` quand « Modifier l'engagement » le touche (`modifier-engagement`) ;
/// `None` quand aucune DSN reelle acceptee n'est partie. Tant que l'annule-et-remplace est admis (jusqu'a la veille de
/// l'echeance, minuit), elle se remplace ; apres, la DSN deposee ne change plus et la correction se declare dans la DSN
/// qui porte (`dsn_qui_porte` : la premiere d'un mois suivant qui n'est pas partie), des que l'engagement modifie est
/// revalide (`produire_regularisations::regularisations_pour`). Celle que l'ancien logiciel a deposee ne se remplace
/// jamais ici (regle 4, `import::mois::dsn_de_l_ancien_logiciel`).
pub(crate) fn modification_de_l_engagement(m: &mut Moteur, ctx: &Contexte, mois: socle::mois::Mois) -> R<Option<DsnDeposee>> {
    if let Some(porteur) = import::mois::dsn_de_l_ancien_logiciel(ctx, mois)?.map(|d| d.porteur) {
        return Ok(Some(DsnDeposee::Corrigee { porteur }));
    }
    let dsn = compagnie::etat_dsn::du_mois(ctx, mois, None)?;
    if !dsn.deposee() || dsn.refusee() {
        return Ok(None);
    }
    // LA FRONTIERE EST LA VEILLE A MINUIT, pas le jour de l'echeance.
    let veille = m.limite(mois)?;
    if ctx.aujourdhui <= veille {
        return Ok(Some(DsnDeposee::Remplacee { limite: veille }));
    }
    Ok(Some(DsnDeposee::Corrigee { porteur: compagnie::etat_dsn::dsn_qui_porte(ctx, mois)? }))
}

/// Ce qui arrive a la DSN deposee d'un mois quand une modification la touche (`modification_de_l_engagement`).
pub(crate) enum DsnDeposee {
    /// Un annule-et-remplace, admis jusqu'a la veille de l'echeance, minuit (`limite`).
    Remplacee { limite: socle::date::Jour },
    /// Elle ne se remplace plus (sa limite passee, ou deposee par l'ancien logiciel) : la correction se declare dans
    /// la DSN du mois `porteur` (`dsn_qui_porte`).
    Corrigee { porteur: Mois },
}

/// « du 02/07/2026 au 25/07/2026 ».
fn bornes_en_clair(b: &PeriodeOuverte) -> String {
    match b.fin() {
        Some(f) => format!("du {} au {}", b.debut().jj_mm_aaaa(), f.jj_mm_aaaa()),
        None => format!("à partir du {}, sans fin", b.debut().jj_mm_aaaa()),
    }
}

/// UN CONTRAT DECLARE NE CHANGE NI DE SALARIE NI DE MOIS DANS UN MOIS DONT LA DSN NE SE REMPLACE PLUS. Passe la date
/// d'exigibilite, une DSN ne se remplace plus : « il convient de corriger les informations erronees dans la DSN du mois
/// suivant » (fiche net-entreprises 1722, `atelier/reference/sources/net-entreprises-base-connaissances/
/// net-entreprises-fiche1722-annulation-fin-de-contrat-transmise-a-tort-20250326.txt`).
///
/// Un contrat declare a tort (« saisi d'un nouveau contrat affecte a tort a un individu alors qu'il s'agit du contrat
/// d'un autre ») s'y corrige ainsi (fiche 898, `net-entreprises-fiche898-individu-contrat-declare-a-tort-20250703.txt`) :
/// un bloc S21.G00.41 et un bloc S21.G00.40 qui lui donnent une nature autre que CDD ou CDI (« 90 - Autre nature de
/// contrat »), un bloc S21.G00.62 « dont la date de fin [est] egale a la date de debut », au motif accorde a cette
/// nature (999, le seul que la CCH-11 de S21.G00.62.002 autorise pour la 90), sans signalement ; ses montants annules en
/// negatif, dates du mois de l'erreur ; sa RNF et son PAS par un bloc S21.G00.56 de type 01 (fiche 1821). Le logiciel
/// n'ecrit pas les blocs 41, 40 et 62 de cette correction : la norme dit la date de S21.G00.41.001 (« la date de
/// survenance du changement de caractéristique du Contrat », `norme-dsn/texte/bloc-S21.G00.41.txt` l. 112), mais aucun
/// texte depose ne dit ce que porte le bloc 40 d'un contrat de nature 90, que `contrats-base.json` ne decrit pas ; il ne
/// le choisit pas (regle 1). Ce qu'il fait d'un contrat qui n'a pas eu lieu, c'est « Retirer cet engagement »
/// (`produire_regularisations::annulations`) : la DSN suivante porte un versement de correction date de la fin de son
/// propre mois (S21.G00.50.001), la difference de RNF en S21.G00.50.002, ses remunerations et ses bases declarees reprises
/// en negatif a leurs periodes, et un bloc 56 de type 03 pour un indu seulement (`declarations::dsn`,
/// `bloc_regularisation`) -- pas la forme que la fiche 898 demande.
///
/// Un contrat dont seules les dates changent : sa fin corrigee se declare « par l'émission d'un bloc " Fin du contrat -
/// S21.G00.62 " dans la DSN mensuelle suivante portant les informations correctes » (fiche 1722), ce que la correction
/// ecrit (`declarations::dsn`, « UNE FIN CORRIGEE »). Mais la DSN suivante n'annule ce qu'une DSN a declare pour un mois
/// qu'a un engagement non actif (`annulations`) : un contrat qui garde son engagement et quitte un mois declare y
/// laisserait ses montants. Le refus le dit, et ce qui le fait : le retirer, puis l'engager sur ses vraies dates.
///
/// `avant` : l'engagement tel qu'il est ecrit ; `apres` : ce qu'il devient. Refus : un mois que sa DSN a declare pour
/// lui (`departs`) et dont la DSN ne se remplace plus (`modification_de_l_engagement`, `DsnDeposee::Corrigee`), qu'il ne couvre plus --
/// ou tous, quand le contrat change de salarie. Le refus nomme la DSN qui a declare le contrat pour ce mois : la sienne,
/// ou celle d'un mois suivant qui a porte sa correction (`Depart::par`). `Ok(None)` : rien d'indeclarable.
pub(crate) fn refus_non_declarable(
    m: &mut Moteur,
    ctx: &Contexte,
    avant: &engagement::stock::Objet,
    apres: &engagement::stock::Objet,
    departs: &engagement::departs::Departs,
) -> R<Option<String>> {
    let brut = |o: &engagement::stock::Objet| o.brut.clone();
    let (b_avant, b_apres) = (brut(avant), brut(apres));
    let (Some(cle), Some(numero)) = (b_avant.saisie.carte.salarie.clone(), b_avant.saisie.carte.numero.clone()) else {
        return Ok(None);
    };
    let meme_salarie = b_apres.saisie.carte.salarie.as_ref() == Some(&cle);
    for d in departs.de(&cle, &numero).iter().filter(|d| d.envoi == engagement::departs::Envoi::Dsn) {
        let Some(lu) = d.mois else { continue };
        if meme_salarie && apres.couvre(lu)? {
            continue;
        }
        if !matches!(modification_de_l_engagement(m, ctx, lu)?, Some(DsnDeposee::Corrigee { .. })) {
            continue;
        }
        let nom = cle.to_string();
        let debut = engagement::debut_brut(&b_avant).ok_or_else(|| socle::fichiers::absent("debut").reclasser(Classe::Illisible))?.jj_mm_aaaa();
        let dsn = match departs.de(&cle, &numero).iter().find(|x| x.envoi == engagement::departs::Envoi::Dsn && x.mois == Some(lu)).and_then(|x| x.par) {
            Some(par) => format!("dans la DSN {}, qui a porté la correction {}", de_mois_en_clair(par), de_mois_en_clair(lu)),
            None => format!("dans la DSN {}, qui ne se remplace plus", de_mois_en_clair(lu)),
        };
        let que_faire = if meme_salarie {
            "Une fin corrigée se déclare par un bloc « Fin du contrat » dans la DSN suivante (fiche net-entreprises 1722), et le logiciel l'écrit ; mais il n'annule ce qu'une DSN a déclaré pour un mois qu'à un engagement retiré, et ces dates laisseraient déclarés les montants de ce mois. Ce qu'il fait : « Retirer cet engagement » (la DSN suivante porte un versement de correction qui reprend en négatif ses rémunérations et ses bases déclarées ; le contrat reste déclaré, à zéro), puis engager le salarié sur ses vraies dates (la DSN suivante déclarera ce contrat en entier)."
        } else {
            "La fiche net-entreprises 898 corrige un contrat affecté au mauvais salarié dans la DSN suivante (sa nature changée par un bloc « Changement de contrat », sa fin le jour de son début), et le logiciel n'écrit pas cette correction. Ce qu'il fait : « Retirer cet engagement » (la DSN suivante porte un versement de correction qui reprend en négatif ses rémunérations et ses bases déclarées ; le contrat reste déclaré, à zéro), puis engager l'autre salarié sur ces dates (la DSN suivante déclarera ce contrat en entier)."
        };
        return Ok(Some(format!("Le contrat de {} du {} est déclaré {}. {} Rien n'est enregistré.", nom, debut, dsn, que_faire)));
    }
    Ok(None)
}


/// La DPAE d'un contrat dont la date d'embauche a change (`crate::etapes::debut_declare`), deposee pour l'ancienne date `avant` :
/// vaut-elle pour la nouvelle `apres`, et la phrase qui le dit. Code du travail, `atelier/reference/sources/code-du-travail/`
/// (`xml/L1221-10.xml`, `xml/R1221-1.xml`, `xml/R1221-4.xml`) : « L'embauche d'un salarie ne peut intervenir qu'apres
/// declaration nominative » (L. 1221-10) ; la DPAE porte la « Date et heure d'embauche » (R. 1221-1, 3°) et part au plus
/// tot huit jours avant « la date previsible de l'embauche » (R. 1221-4). Reculee, l'embauche a eu lieu apres
/// la declaration, qui portait sa date previsible : elle vaut ; avancee, l'embauche a precede la declaration -- une DPAE
/// a la date vraie est a deposer. La DPAE n'a pas d'annule-et-remplace (guide de l'API DPAE de l'Urssaf,
/// `atelier/reference/norme-dpae/5491-API-DPAE-Fonctionnement.pdf`, p. 3) et ne s'annule pas : une correction est une
/// nouvelle declaration (fiche net-entreprises 3300, `atelier/reference/sources/net-entreprises-base-connaissances/
/// net-entreprises-fiche3300-dpae-en-dsn-20261015.txt`, l. 451).
pub(crate) fn dpae_d_une_date_changee(avant: Jour, apres: Jour) -> R<(bool, Avis)> {
    let textes = droit::avis::textes()?;
    let (a, b) = (avant.jj_mm_aaaa(), apres.jj_mm_aaaa());
    Ok(if avant < apres {
        (
            true,
            Avis::info(droit::dit!("Embauche reportée du {} au {} : la DPAE déposée reste valable.", a, b), &droit::regles::regles()?.declaration_avant_l_embauche.source)
                .en_detail(droit::detail!("Elle a précédé l'embauche, et portait sa date prévisible. Vous pouvez en déposer une à la nouvelle date.")),
        )
    } else {
        (
            false,
            Avis::avertir(droit::dit!("Embauche avancée du {} au {} : une DPAE au {} est à déposer.", a, b, b), &textes.embauche_avancee)
                .en_detail(droit::detail!("Celle du {} n'a pas précédé l'embauche et porte une autre date. Une DPAE ne se remplace pas : on en dépose une neuve.", a)),
        )
    })
}


// ------------------------------------------------------------- les corrections d'un mois

/// Le nom d'un salarie tel que la page le montre : « NOM Prenom ».
fn nom_de(p: &Paie) -> String {
    super::nom_a_l_ecran(&p.salarie, &p.salarie.id)
}

/// AVANT, APRES, DIFFERENCE : deux paies ecrites d'un contrat (`avant` : la derniere declaree, `None` pour un contrat
/// qu'aucune DSN n'a declare ; `apres` : celle de la version presente), resumees comme la DSN les declare, et ce que la
/// correction en declare.
fn avant_apres(mois: Mois, avant: Option<&Paie>, apres: &Paie) -> R<Correction> {
    let r_avant = avant.map(resume);
    let r_apres = resume(apres);
    let ecart = avant.map(|a| ecart(a, apres));
    let corrigees = apres.engagement.contrat();
    let dates = match avant.map(|a| a.engagement.contrat()) {
        Some(declarees) if declarees != corrigees => Some(phrase_des_dates(mois, &declarees, &corrigees)),
        _ => None,
    };
    let contrat = match &apres.engagement.numero {
        Some(n) => format!("contrat {}, {}", n, apres.engagement.contrat().debut().jj_mm_aaaa()),
        None => format!("contrat du {}", apres.engagement.contrat().debut().jj_mm_aaaa()),
    };
    let dit = socle::texte::euros::<Montant>;
    let montants = match &r_avant {
        Some(a) => format!("brut {} → {}, net {} → {}", dit(a.brut), dit(r_apres.brut), dit(a.net_a_payer), dit(r_apres.net_a_payer)),
        None => format!("ajouté : brut {}, net {}", dit(r_apres.brut), dit(r_apres.net_a_payer)),
    };
    Ok(Correction {
        infos_dit: format!("{} — {}", contrat, montants),
        portee_dit: "prochaine DSN".to_string(),
        salarie: apres.salarie.id.clone(),
        contrat: apres.engagement.contrat(),
        nom: nom_de(apres),
        spectacle: apres.titre()?,
        numero: apres.engagement.numero.clone(),
        ajout: avant.is_none(),
        avant: r_avant,
        apres: r_apres,
        delta: ecart,
        dates_dites: dates,
        portee_par: None,
        portee_par_dit: None,
    })
}

/// UNE CORRECTION D'UN MOIS DECLARE, telle que la page la montre : le contrat (`infos_dit` : son numero, ses montants
/// declares et presents), la DSN qui la porte (`portee_dit`), la paie declaree (`avant`, `None` pour un contrat
/// qu'aucune DSN n'a declare : `ajout`), la presente (`apres`), l'ecart (`delta`), ses dates changees (`dates`) ; deja
/// portee, le mois de la DSN qui l'a portee (`portee_par`).
#[derive(Debug, Serialize)]
pub(crate) struct Correction {
    infos_dit: String,
    portee_dit: String,
    pub(crate) salarie: droit::contexte::IdSalarie,
    /// La periode du contrat corrige.
    contrat: PeriodeOuverte,
    nom: String,
    spectacle: String,
    numero: Option<NumeroContrat>,
    avant: Option<Resume>,
    apres: Resume,
    delta: Option<Ecart>,
    /// Ses dates changees, en une phrase.
    #[serde(rename = "dates")]
    dates_dites: Option<String>,
    ajout: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) portee_par: Option<Mois>,
    #[serde(skip_serializing_if = "Option::is_none")]
    portee_par_dit: Option<String>,
}

impl Correction {
    /// Ce que l'Historique en dit : le salarie, puis ce qui change, ses dates changees et ou elle est portee.
    pub(crate) fn dite(&self) -> (String, String) {
        let ce_qui_change = match &self.dates_dites {
            Some(dates) => format!("{} {}", self.infos_dit, dates),
            None => self.infos_dit.clone(),
        };
        (self.nom.clone(), format!("{} · {}", ce_qui_change, self.portee_dit))
    }
}

/// LES CORRECTIONS D'UN MOIS (`corrections_du_mois`) : celles a porter, celles deja portees, et le refus de chaque salarie
/// dont la correction ne se lit pas (`attend`) : il ne ferme pas celles des autres.
#[derive(Default)]
pub(crate) struct CorrectionsDuMois {
    pub(crate) a_porter: Vec<Correction>,
    pub(crate) portees: Vec<Correction>,
    pub(crate) attendent: Vec<(Option<droit::contexte::IdSalarie>, socle::echec::Echec)>,
}

/// LE REFUS `e` D'UNE CORRECTION DE L'ENGAGEMENT `o` : il reste sur elle, une fois (`CorrectionsDuMois::attendent`), quand il
/// dit un manque (`Echec::dit_un_manque`), et nomme le contrat, sauf d'une valeur a saisir de nouveau, que sa phrase situe
/// deja, ou d'un refus qui le nomme lui-meme ; une panne remonte telle quelle.
fn attend(ctx: &Contexte, o: &engagement::stock::Objet, e: socle::echec::Echec, attendent: &mut Vec<(Option<droit::contexte::IdSalarie>, socle::echec::Echec)>) -> R<()> {
    let e = match e.classe {
        Some(Classe::ValeurARedire) => e,
        _ if e.dit_un_manque() => {
            let qui = engagement::etats::qui_de(ctx, o);
            e.reformuler(|p| if p.starts_with(&qui) { p.to_string() } else { format!("{} : {}", qui, p) })
        }
        _ => return Err(e),
    };
    if !attendent.iter().any(|(_, x)| x.phrase == e.phrase) {
        attendent.push((o.carte().salarie.clone(), e));
    }
    Ok(())
}

/// Ce que la page montre des corrections de `mois` : celles a porter (la paie presente de chaque contrat dont la DSN
/// partie ne declare plus la paie, `engagement::etats::corrections_dues`, comparee a la derniere declaree ; et
/// chaque engagement retire que la DSN declare encore, sa paie declaree annulee) et celles deja portees par la DSN d'un
/// mois suivant (chaque paie declaree par une correction, comparee a celle qu'elle corrigeait, retraits compris). Vide quand le mois ne se corrige pas ailleurs que dans sa DSN (`se_corrige_ailleurs`).
pub(crate) fn corrections_du_mois(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, mois: Mois) -> R<CorrectionsDuMois> {
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    if !declarations::produire_regularisations::se_corrige_ailleurs(ctx, &departs, mois)? {
        return Ok(CorrectionsDuMois::default());
    }
    let Some(data) = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.vue_du_mois(mois)? else { return Ok(CorrectionsDuMois::default()) };
    let (mut a_porter, mut attendent) = (Vec::new(), Vec::new());
    for c in engagement::etats::corrections_dues(ctx, compagnie, mois, None, &departs, engagement::etats::tout_le_mois)? {
        let c = c?;
        let declarees = match c.due {
            Ok(Some(declarees)) => declarees,
            Ok(None) => continue,
            Err(e) => {
                attend(ctx, c.valide.objet(), e, &mut attendent)?;
                continue;
            }
        };
        match c.valide.paie(ctx, compagnie, &data, c.rang).and_then(|apres| avant_apres(mois, declarees.last().map(|x| &x.paie), &apres)) {
            Ok(correction) => a_porter.push(correction),
            Err(e) => attend(ctx, c.valide.objet(), e, &mut attendent)?,
        }
    }
    // UN ENGAGEMENT RETIRE que la derniere DSN de ce mois a declare actif : la DSN qui porte annule ce qui a ete declare
    // pour lui, et rien ne le remplace (`engagement::etats::annulations_dues`, la meme selection que la DSN).
    // Lus une fois : pour leurs annulations, puis pour ce qui a deja ete porte pour eux. La DSN qui porte ne se cherche
    // que s'il y en a.
    let non_actifs = engagement::etats::non_actifs_du_mois(ctx, mois)?;
    if !non_actifs.is_empty() {
        let porteur = compagnie::etat_dsn::dsn_qui_porte(ctx, mois)?;
        for a in engagement::etats::annulations_dues(ctx, compagnie, mois, &non_actifs, porteur, &departs, engagement::etats::tout_le_mois) {
            let a = a?;
            let declarees = match a.due {
                Ok(Some(declarees)) => declarees,
                Ok(None) => continue,
                Err(e) => {
                    attend(ctx, a.non_actif.objet(), e, &mut attendent)?;
                    continue;
                }
            };
            let Some(avant) = declarees.last().map(|x| &x.paie) else { continue };
            match avant_apres(mois, Some(avant), &avant.annulee()) {
                Ok(correction) => a_porter.push(correction),
                Err(e) => attend(ctx, a.non_actif.objet(), e, &mut attendent)?,
            }
        }
    }
    let mut portees = Vec::new();
    let valides = engagement::etats::tels_qu_ecrits(ctx, mois, &departs)?;
    let objets = valides.iter().filter_map(|e| e.valide().map(|v| v.objet())).chain(non_actifs.iter().map(|n| n.objet()));
    for objet in objets {
        let declarees = match engagement::etats::paies_declarees(ctx, compagnie, objet, &departs, mois, None) {
            Ok(d) => d,
            Err(e) => {
                attend(ctx, objet, e, &mut attendent)?;
                continue;
            }
        };
        for (i, x) in declarees.iter().enumerate() {
            let Some(par) = x.par else { continue };
            let mut c = match avant_apres(mois, i.checked_sub(1).map(|j| &declarees[j].paie), &x.paie) {
                Ok(correction) => correction,
                Err(e) => {
                    attend(ctx, objet, e, &mut attendent)?;
                    continue;
                }
            };
            c.portee_par = Some(par);
            c.portee_par_dit = Some(de_mois_en_clair(par));
            c.portee_dit = format!("portée par la DSN {}", de_mois_en_clair(par));
            portees.push(c);
        }
    }
    Ok(CorrectionsDuMois { a_porter, portees, attendent })
}
