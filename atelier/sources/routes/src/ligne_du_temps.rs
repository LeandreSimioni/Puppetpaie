//! LA LIGNE DU TEMPS DE L'HISTORIQUE (Leandre, 24/12/2026 : « peut être en gardant que la ligne temporelle simple et
//! complète ») : tout ce que le journal des envois dit s'etre passe, chaque chose dite une fois, au jour et a l'heure ou
//! elle s'est passee, la plus recente d'abord. Un depart est un fait ; ce qui en revient (un retour d'organisme, un contrat
//! signe, une fiche remplie) en est un autre, a sa propre heure.
//!
//! LES MOIS SONT CEUX DU CALENDRIER : la DSN de septembre, partie le 2 octobre, se lit en octobre.
//!
//! Chaque fait est d'une categorie (`CategorieDeFait`). Qui lit l'ecran choisit celles qu'il montre et leur ordre : la
//! charge de la route le dit, la page comme la ligne de commande.
//!
//! La liste se fait du journal, lu une fois, et, quand on les montre, des validations que chaque engagement garde. La
//! piece d'un retour, le numero d'un depot, les papiers de chacun se lisent quand on ouvre le fait (`ouvert`).

use documents::{ModeDeRemise, SorteDePieceProduite};
use engagement::stock::{Objet, Stock, Version};
use droit::contexte::Contexte;
use droit::nature_declaration::NatureDeLaDeclaration;
use droit::type_declaration::TypeDeLaDeclaration;
use envois::journal::{Ligne, PieceDuContrat, RetourContrat, RetourOrganisme};
use envois::releve_retours::CanalDesRetours;
use envois::retours::{NatureDuRetour, StatutDuRetour, Verdict};
use socle::date::Jour;
use socle::echec::R;
use socle::ecran::{EtatDEcran, Pastille};
use socle::fichiers::NomDeFichier;
use socle::liste::ListeFermee;
use socle::mode::Mode;
use socle::mois::{Annee, Graphie, Mois};
use socle::paris::{HeureDuJour, InstantOuJour};

use crate::catalogue::Route;
use crate::ecran::{CeQueLeRangOuvre, RangDeLEcran};
use crate::etapes::Action;
use crate::historique::{ChargeDeLEcran, ChargeDeLHistorique, RangDeLHistorique};
use crate::partis_et_revenus::{nom_lisible, piece_partie, qui_du_contrat, retour_lu};

socle::noms_fermes! {
    /// LA CATEGORIE D'UN FAIT DE L'HISTORIQUE : ce qu'il est pour qui le cherche. Dans l'ordre ou l'ecran les propose d'abord.
    CategorieDeFait, "la catégorie d'un fait de l'Historique" {
        Contrats = "contrats" : "Contrats",
        Bulletins = "bulletins" : "Bulletins",
        DpaeEtDsn = "dpae-et-dsn" : "DPAE et DSN",
        Retours = "retours" : "Retours des organismes",
        /// Chaque engagement valide, tel qu'il l'etait (Leandre, 27/12/2026 : « c'est bien que les gens puissent voir
        /// tout ce qui a été fait »).
        Validations = "validations" : "Validations",
        /// Un depot de test et ce qui en est revenu : il n'a rien declare.
        Essais = "essais" : "Essais",
    }
}

/// UNE CATEGORIE TELLE QUE L'ECRAN LA PROPOSE : son libelle, et si ses faits se montrent.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct CategorieAuChoix {
    pub(crate) categorie: CategorieDeFait,
    libelle: &'static str,
    pub(crate) montree: bool,
}

/// Les categories dans l'ordre `ordre`, celles qu'il ne nomme pas apres ; montrees : celles de `montrees` ; quand rien
/// n'est choisi, toutes sauf les validations (Leandre, 27/12/2026 : « c'est comme la case test, elle est décochée par
/// défaut ») et les essais.
pub(crate) fn au_choix(ordre: Option<&[CategorieDeFait]>, montrees: Option<&[CategorieDeFait]>) -> R<Vec<CategorieAuChoix>> {
    let mut rangees: Vec<CategorieDeFait> = Vec::new();
    for c in ordre.into_iter().flatten().chain(CategorieDeFait::TOUTES) {
        if !rangees.contains(c) {
            rangees.push(*c);
        }
    }
    rangees
        .into_iter()
        .map(|categorie| {
            let montree = match montrees {
                Some(m) => m.contains(&categorie),
                None => !matches!(categorie, CategorieDeFait::Validations | CategorieDeFait::Essais),
            };
            Ok(CategorieAuChoix { categorie, libelle: categorie.libelle()?, montree })
        })
        .collect()
}

/// CE QUI REPERE UN FAIT DANS LA LIGNE DU TEMPS, sur son rang : son jour (« 01/12 »), s'il est le meme que celui du rang du
/// dessus (`meme_jour`), son heure quand le journal la dit, sa categorie, et les noms de ceux qu'il concerne.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct ReperesDuFait {
    jour: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    meme_jour: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    heure: Option<HeureDuJour>,
    categorie: CategorieDeFait,
    #[serde(skip_serializing_if = "Option::is_none")]
    qui: Option<String>,
}

/// D'OU VIENT UN FAIT : le rang de sa ligne au journal, et, pour ce qui en est revenu, le rang de ce retour sur elle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Origine {
    ligne: usize,
    retour: Option<usize>,
}

/// Le genre du nom qu'une pastille suit : « envoyée » sur une DSN, « envoyé » sur un contrat ; et son nombre, quand le nom
/// est toujours au pluriel (« les attestations employeur » d'un retour de France Travail).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Genre {
    Masculin,
    Feminin,
    MasculinPluriel,
    FemininPluriel,
}

/// CE QUI EST ARRIVE, en mots : ceux qui s'accordent (« envoyé », et ce qui les suit : « à signer »), ou une phrase qui ne
/// s'accorde pas (« aucune anomalie »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mots {
    Accorde(&'static str, &'static str),
    /// Deux mots qui s'accordent tous les deux : « renvoyés contresignés ».
    Deux(&'static str, &'static str),
    TelQuel(&'static str),
}

impl Mots {
    fn dits(self, genre: Genre, plusieurs: bool) -> String {
        let feminin = matches!(genre, Genre::Feminin | Genre::FemininPluriel);
        let pluriel = plusieurs || matches!(genre, Genre::MasculinPluriel | Genre::FemininPluriel);
        let accorde = |m: &str| format!("{}{}{}", m, if feminin { "e" } else { "" }, if pluriel { "s" } else { "" });
        match self {
            Mots::Accorde(m, "") => accorde(m),
            Mots::Accorde(m, suite) => format!("{} {}", accorde(m), suite),
            Mots::Deux(a, b) => format!("{} {}", accorde(a), accorde(b)),
            Mots::TelQuel(m) => m.to_string(),
        }
    }
}

/// UN FAIT : quand, sa categorie, ce qui est parti ou revenu (au singulier et au pluriel), ce qui lui est arrive, qui il
/// concerne, et d'ou il vient. Les faits pareils d'une meme minute n'en font qu'un (`reunir`) ; une validation
/// (`validee` : ce qu'elle a valide, que son rang dit) reste seule. Elle ne vient pas du journal des envois : `de` est
/// vide.
struct Fait<'a> {
    quand: InstantOuJour,
    categorie: CategorieDeFait,
    un: String,
    plusieurs: String,
    genre: Genre,
    etat: EtatDEcran,
    mots: Mots,
    qui: Vec<String>,
    de: Vec<Origine>,
    validee: Option<Version<'a>>,
}

/// Ce qu'une ligne ou un retour dit de lui-meme, avant sa date et sa categorie.
struct Dit {
    un: String,
    plusieurs: String,
    genre: Genre,
    etat: EtatDEcran,
    mots: Mots,
    qui: Vec<String>,
}

impl Dit {
    fn de(un: &str, plusieurs: &str, genre: Genre, etat: EtatDEcran, mots: Mots) -> Dit {
        Dit { un: un.to_string(), plusieurs: plusieurs.to_string(), genre, etat, mots, qui: Vec::new() }
    }

    /// Un nom qui ne change pas de nombre.
    fn seul(nom: String, genre: Genre, etat: EtatDEcran, mots: Mots) -> Dit {
        Dit { un: nom.clone(), plusieurs: nom, genre, etat, mots, qui: Vec::new() }
    }

    fn pour(self, qui: Vec<String>) -> Dit {
        Dit { qui, ..self }
    }
}

impl Fait<'_> {
    fn jour(&self) -> Jour {
        self.quand.jour()
    }

    fn mois(&self) -> Mois {
        Mois::du_jour(&self.jour())
    }

    fn heure(&self) -> Option<HeureDuJour> {
        match self.quand {
            InstantOuJour::Instant(m) => Some(m.heure_de_paris()),
            InstantOuJour::Jour(_) => None,
        }
    }

    /// Le meme fait que `autre`, a la meme minute, pour quelqu'un d'autre.
    fn pareil(&self, autre: &Fait) -> bool {
        self.validee.is_none() && self.categorie == autre.categorie && self.un == autre.un && self.mots == autre.mots && self.etat == autre.etat && self.jour() == autre.jour() && self.heure() == autre.heure()
    }

    fn plusieurs(&self) -> bool {
        self.qui.len() > 1
    }
}

// ------------------------------------------------------------------ ce que le journal dit

/// Le nom d'une chose, suivi du mois de la ligne `l` quand elle en a un : « DSN de novembre ».
fn nom_et_mois(nom: &str, l: &Ligne) -> String {
    match l.mois() {
        Some(m) => format!("{} {}", nom, du_mois(m, &l.quand().jour())),
        None => nom.to_string(),
    }
}

/// « de novembre », « d'octobre » ; avec l'annee quand ce n'est pas celle du jour ou cela s'est passe.
fn du_mois(mois: Mois, vu_le: &Jour) -> String {
    let nom = if mois.annee() == Annee::du_jour(vu_le) { mois.nom(Graphie::Accentuee).to_string() } else { mois.libelle(Graphie::Accentuee) };
    socle::texte::de(&nom)
}

/// CE QU'EST LA DSN DE CETTE LIGNE, et son genre : « DSN de novembre » (et si elle annule ou remplace la precedente) ; un
/// signalement par son nom, il n'est pas celle d'un mois.
fn dsn_dite(l: &Ligne) -> (String, Genre) {
    let (nature, type_) = match l.dsn() {
        Some(e) => (e.detail.nature_declaration, e.detail.type_declaration),
        None => (None, None),
    };
    let (nom, genre) = match nature {
        None | Some(NatureDeLaDeclaration::Mensuelle | NatureDeLaDeclaration::Substitution) => {
            let base = match nature {
                Some(n @ NatureDeLaDeclaration::Substitution) => n.libelle(),
                _ => "DSN",
            };
            (nom_et_mois(base, l), Genre::Feminin)
        }
        Some(n @ NatureDeLaDeclaration::SignalementAmorcage) => (n.libelle().to_string(), Genre::Feminin),
        Some(n) => (n.libelle().to_string(), Genre::Masculin),
    };
    let suite = match type_ {
        Some(t) if t.remplace() => " (annule et remplace)",
        Some(TypeDeLaDeclaration::Annule) => " (annulation)",
        _ => "",
    };
    (format!("{}{}", nom, suite), genre)
}

/// « de la DSN de novembre », « du signalement arrêt de travail ».
fn de_la_dsn(l: &Ligne) -> String {
    let (nom, genre) = dsn_dite(l);
    match genre {
        _ if nom.starts_with("DSN") => format!("de la {}", nom),
        Genre::Feminin => format!("de la {}", minuscule(&nom)),
        Genre::Masculin => format!("du {}", minuscule(&nom)),
        Genre::FemininPluriel | Genre::MasculinPluriel => format!("des {}", minuscule(&nom)),
    }
}

/// La premiere lettre en minuscule, le reste tel quel.
fn minuscule(t: &str) -> String {
    let mut c = t.chars();
    c.next().into_iter().flat_map(char::to_lowercase).chain(c).collect()
}

const DPAE: &str = "DPAE";

/// Un envoi parti, ou le refus qui l'a arrete : un courriel coupe en route a servi des adresses (`partis`) avant d'echouer.
fn parti_ou_pas(accepte: bool, partis: usize, mots: Mots) -> (EtatDEcran, Mots) {
    match (accepte, partis) {
        (true, _) => (EtatDEcran::Fait, mots),
        (false, 0) => (EtatDEcran::Refuse, Mots::Accorde("pas envoyé", "")),
        (false, _) => (EtatDEcran::Refuse, Mots::TelQuel("envoi interrompu")),
    }
}

fn combien<T>(partis: &Option<Vec<T>>) -> usize {
    partis.iter().flatten().count()
}

/// Un depot accepte par l'organisme qui le recoit, ou refuse a sa porte ; le bilan est un autre fait. Un refus revenu sans
/// date n'a pas de ligne a lui : son depart le dit.
fn depose(l: &Ligne) -> (EtatDEcran, Mots) {
    let refus_sans_date = l.retours_organisme().iter().any(|r| {
        let du_depot = matches!(r.nature_retour, NatureDuRetour::AccuseDEnregistrement | NatureDuRetour::CertificatDeConformite | NatureDuRetour::CertificatDpae);
        r.publication.is_none() && du_depot && verdict_de(r) == Some(Verdict::Ko)
    });
    match l.accepte() && !refus_sans_date {
        true => (EtatDEcran::Fait, Mots::Accorde("envoyé", "")),
        false => (EtatDEcran::Refuse, Mots::Accorde("refusé", "")),
    }
}

/// Le verdict d'un retour : le sien, ou celui que dit son statut.
fn verdict_de(r: &RetourOrganisme) -> Option<Verdict> {
    r.verdict().or(r.statut.and_then(StatutDuRetour::verdict))
}

/// LE DEPART QUE DIT LA LIGNE `l`, et sa categorie hors essai.
fn depart(ctx: &Contexte, l: &Ligne) -> (CategorieDeFait, Dit) {
    use CategorieDeFait as C;
    use Genre::{Feminin, Masculin};
    match l {
        Ligne::Dsn(_) => {
            let (nom, genre) = dsn_dite(l);
            let (etat, mots) = depose(l);
            (C::DpaeEtDsn, Dit::seul(nom, genre, etat, mots))
        }
        Ligne::Dpae(_) => {
            let (etat, mots) = depose(l);
            (C::DpaeEtDsn, Dit::seul(DPAE.to_string(), Feminin, etat, mots))
        }
        Ligne::Documents(e) => {
            let sorte = |s: &[SorteDePieceProduite]| e.detail.salaries.iter().flat_map(|x| &x.pieces).any(|p| SorteDePieceProduite::du_nom(p.texte()).is_some_and(|(x, _)| s.contains(&x)));
            let (un, plusieurs, genre) = if sorte(&[SorteDePieceProduite::Bulletin, SorteDePieceProduite::Bulletins]) {
                ("Bulletin", "Bulletins", Masculin)
            } else if sorte(&[SorteDePieceProduite::CertificatCs, SorteDePieceProduite::CertificatsCs]) {
                ("Certificat Congés Spectacles", "Certificats Congés Spectacles", Masculin)
            } else if sorte(&[SorteDePieceProduite::Aer]) {
                ("Attestation employeur (AER)", "Attestations employeur (AER)", Feminin)
            } else {
                ("Document", "Documents", Masculin)
            };
            let renvoi = !e.detail.salaries.is_empty() && e.detail.salaries.iter().all(|s| s.renvoi);
            let mots = Mots::Accorde(
                match (e.detail.remise, renvoi) {
                    (ModeDeRemise::Courriel, false) => "envoyé",
                    (ModeDeRemise::Courriel, true) => "renvoyé",
                    (ModeDeRemise::Imprime, false) => "imprimé",
                    (ModeDeRemise::Imprime, true) => "réimprimé",
                },
                "",
            );
            let (etat, mots) = parti_ou_pas(e.accepte, combien(&e.detail.partis), mots);
            let nomme = |n: &str| nom_et_mois(n, l);
            let qui = e.detail.salaries.iter().map(|s| ctx.nomme(&s.cle)).collect();
            (C::Bulletins, Dit::de(&nomme(un), &nomme(plusieurs), genre, etat, mots).pour(qui))
        }
        Ligne::ContratSignature(e) => {
            let mots = match (e.detail.relance == Some(true), e.detail.remise) {
                (true, _) => Mots::Accorde("relancé", ""),
                (false, ModeDeRemise::Courriel) => Mots::Accorde("envoyé", "à signer"),
                (false, ModeDeRemise::Imprime) => Mots::Accorde("imprimé", "à signer"),
            };
            let (etat, mots) = parti_ou_pas(e.accepte, combien(&e.detail.partis), mots);
            let avenants = e.detail.contrats.iter().filter(|c| c.piece() != PieceDuContrat::Contrat).count();
            let qui = e.detail.contrats.iter().map(|c| ctx.nomme(&c.salarie)).collect();
            (C::Contrats, papiers_du_contrat(avenants, e.detail.contrats.len(), etat, mots).pour(qui))
        }
        Ligne::ContratContresigne(e) => {
            let (etat, mots) = parti_ou_pas(e.accepte, 0, Mots::Deux("renvoyé", "contresigné"));
            let avenants = e.detail.contrats.iter().filter(|c| c.avenant.is_some()).count();
            (C::Contrats, papiers_du_contrat(avenants, e.detail.contrats.len(), etat, mots).pour(vec![qui_du_contrat(ctx, &e.detail.nom, &e.detail.salarie)]))
        }
        Ligne::RegularisationCasc(e) => {
            let (etat, mots) = parti_ou_pas(e.accepte, combien(&e.detail.partis), Mots::Accorde("envoyé", ""));
            (C::DpaeEtDsn, Dit::seul("Régularisation de la CASC-SVP".to_string(), Feminin, etat, mots))
        }
        Ligne::DossierSalarie(e) => {
            let (etat, mots) = parti_ou_pas(e.accepte, combien(&e.detail.partis), Mots::Accorde("envoyé", ""));
            let mut qui: Vec<String> = e.detail.salaries.iter().map(|s| ctx.nomme(&s.cle)).collect();
            qui.dedup();
            if e.detail.des_papiers_en_copie() {
                let (etat, mots) = parti_ou_pas(e.accepte, combien(&e.detail.partis), Mots::Accorde("renvoyé", "en copie"));
                return (C::Contrats, Dit::de("Contrat", "Contrats", Masculin, etat, mots).pour(qui));
            }
            (C::Bulletins, Dit::de("Dossier de documents", "Dossiers de documents", Masculin, etat, mots).pour(qui))
        }
        Ligne::FicheDemande(e) => {
            let (etat, mots) = parti_ou_pas(e.accepte, 0, Mots::Accorde("demandé", ""));
            (C::Contrats, fiche_d_un_salarie(etat, mots).pour(e.detail.prenom.iter().cloned().collect()))
        }
    }
}

/// Des contrats, des avenants, ou les deux.
fn papiers_du_contrat(avenants: usize, tous: usize, etat: EtatDEcran, mots: Mots) -> Dit {
    match avenants {
        0 => Dit::de("Contrat", "Contrats", Genre::Masculin, etat, mots),
        n if n == tous => Dit::de("Avenant", "Avenants", Genre::Masculin, etat, mots),
        _ => Dit::seul("Contrats et avenants".to_string(), Genre::Masculin, etat, mots),
    }
}

fn fiche_d_un_salarie(etat: EtatDEcran, mots: Mots) -> Dit {
    Dit::de("Fiche de salarié", "Fiches de salariés", Genre::Feminin, etat, mots)
}

/// UN CONTRAT REVENU SIGNE, ou la mention « signé » qu'on lui a retiree.
fn contrat_revenu(ctx: &Contexte, r: &RetourContrat) -> Dit {
    let (etat, mots) = match r.recu {
        true => (EtatDEcran::Fait, Mots::Accorde("signé", "")),
        false => (EtatDEcran::Information, Mots::TelQuel("mention « signé » retirée")),
    };
    papiers_du_contrat(usize::from(r.avenant.is_some()), 1, etat, mots).pour(vec![qui_du_contrat(ctx, &r.nom, &r.salarie)])
}

/// CE QUE LE RETOUR `r` DE LA LIGNE `l` DIT, tel que le journal l'a releve : ce qu'il est, et son verdict. Un mandat a
/// acquitter porte un KO qui veut dire « à acquitter » (guide de l'API DSN v6.9, § 5.17.1).
fn retour_dit(l: &Ligne, r: &RetourOrganisme) -> Dit {
    use NatureDuRetour as N;
    let verdict = verdict_de(r);
    let selon = |bon: Mots| match (verdict, r.statut) {
        (Some(v @ Verdict::Ko), _) => (v.a_l_ecran(), Mots::Accorde("refusé", "")),
        (Some(v @ Verdict::Ano), _) => (v.a_l_ecran(), Mots::TelQuel("anomalies")),
        (Some(v @ Verdict::Ok), _) => (v.a_l_ecran(), bon),
        (None, Some(StatutDuRetour::EnCours)) => (EtatDEcran::Information, Mots::TelQuel("en cours")),
        (None, _) => (EtatDEcran::Information, Mots::Accorde("reçu", "")),
    };
    let recu = Mots::Accorde("reçu", "");
    let libelle = || match r.libelle.trim() {
        "" => r.nature_retour.libelle_dit(),
        t => socle::texte::majuscule(t),
    };
    match (CanalDesRetours::de_l_acte(l.acte()), r.nature_retour) {
        (CanalDesRetours::Dpae, N::CertificatDpae | N::CertificatDeConformite | N::AccuseDEnregistrement) => {
            let (etat, mots) = selon(Mots::Accorde("accepté", ""));
            Dit::seul(DPAE.to_string(), Genre::Feminin, etat, mots)
        }
        (CanalDesRetours::Dsn, N::AccuseDEnregistrement) => {
            let (etat, mots) = selon(recu);
            Dit::seul(format!("Accusé de réception {}", de_la_dsn(l)), Genre::Masculin, etat, mots)
        }
        (CanalDesRetours::Dsn, N::CertificatDeConformite) => {
            let (etat, mots) = selon(Mots::TelQuel("aucune anomalie"));
            Dit::seul(format!("Bilan {}", de_la_dsn(l)), Genre::Masculin, etat, mots)
        }
        (CanalDesRetours::Dsn, N::MandatAAcquitter) => {
            let (etat, mots) = match verdict {
                Some(Verdict::Ko) => (EtatDEcran::AFaire, Mots::TelQuel("à acquitter")),
                _ => selon(recu),
            };
            Dit::seul("Mandat de prélèvement SEPA".to_string(), Genre::Masculin, etat, mots)
        }
        (CanalDesRetours::Dsn, N::TauxPas) => {
            let (etat, mots) = selon(recu);
            Dit::seul("DGFiP, taux de prélèvement à la source".to_string(), Genre::MasculinPluriel, etat, mots)
        }
        (CanalDesRetours::Dsn, N::AerSpectacle | N::AerCdduD) => {
            let (etat, mots) = selon(recu);
            Dit::seul("France Travail, attestations employeur (AER)".to_string(), Genre::FemininPluriel, etat, mots)
        }
        (_, _) => {
            let (etat, mots) = selon(recu);
            Dit::seul(libelle(), Genre::Masculin, etat, mots)
        }
    }
}

/// TOUS LES FAITS DU JOURNAL : le depart de chaque ligne, puis ce qui en est revenu. Un retour
/// dont l'organisme n'a pas dit quand il l'a publie n'a pas de jour : il se lit sous son depart (`ouvert`).
fn faits(ctx: &Contexte, lignes: &[Ligne]) -> Vec<Fait<'static>> {
    let mut tous: Vec<Fait<'static>> = Vec::new();
    for (i, l) in lignes.iter().enumerate() {
        let mut noter = |quand: InstantOuJour, categorie: CategorieDeFait, d: Dit, retour: Option<usize>| {
            let categorie = if l.mode() == Mode::Test { CategorieDeFait::Essais } else { categorie };
            tous.push(Fait { quand, categorie, un: d.un, plusieurs: d.plusieurs, genre: d.genre, etat: d.etat, mots: d.mots, qui: d.qui, de: vec![Origine { ligne: i, retour }], validee: None });
        };
        let (categorie, d) = depart(ctx, l);
        noter(l.quand(), categorie, d, None);
        match l {
            Ligne::ContratSignature(e) => {
                for (j, r) in e.retours.iter().enumerate() {
                    noter(r.quand.into(), CategorieDeFait::Contrats, contrat_revenu(ctx, r), Some(j));
                }
            }
            Ligne::FicheDemande(e) => {
                for (j, r) in e.retours.iter().enumerate() {
                    let (etat, mots) = match r.abandon {
                        true => (EtatDEcran::Information, Mots::TelQuel("demande abandonnée")),
                        false => (EtatDEcran::Fait, Mots::Accorde("rempli", "")),
                    };
                    let qui = match &r.salarie {
                        Some(cle) => vec![ctx.nomme(cle)],
                        None => e.detail.prenom.iter().cloned().collect(),
                    };
                    noter(r.quand.into(), CategorieDeFait::Contrats, fiche_d_un_salarie(etat, mots).pour(qui), Some(j));
                }
            }
            Ligne::Dsn(_) | Ligne::Dpae(_) => {
                for (j, r) in l.retours_organisme().iter().enumerate() {
                    if let Some(p) = r.publication {
                        noter(p.into(), CategorieDeFait::Retours, retour_dit(l, r), Some(j));
                    }
                }
            }
            Ligne::Documents(_) | Ligne::ContratContresigne(_) | Ligne::RegularisationCasc(_) | Ligne::DossierSalarie(_) => {}
        }
    }
    tous
}

/// CHAQUE VALIDATION DE CHAQUE ENGAGEMENT (`stock::Ecrit::validations`), ceux qui se lisent.
fn validations<'a>(ctx: &Contexte, objets: &'a [Objet]) -> Vec<Fait<'a>> {
    let mut out = Vec::new();
    for o in objets.iter().filter(|o| !o.est_importe()) {
        for v in o.brut.validations() {
            let Some(le) = v.valide_le() else { continue };
            let qui = o.carte().salarie.iter().map(|cle| ctx.nomme(cle)).collect();
            let d = Dit::seul("Engagement".to_string(), Genre::Masculin, EtatDEcran::Fait, Mots::Accorde("validé", ""));
            let categorie = CategorieDeFait::Validations;
            out.push(Fait { quand: le.into(), categorie, un: d.un, plusieurs: d.plusieurs, genre: d.genre, etat: d.etat, mots: d.mots, qui, de: Vec::new(), validee: Some(v) });
        }
    }
    out
}

/// Les faits du plus recent au plus ancien, les pareils reunis.
fn ranges(mut tous: Vec<Fait<'_>>) -> Vec<Fait<'_>> {
    tous.sort_by(|a, b| (b.quand, &b.de).cmp(&(a.quand, &a.de)));
    reunir(tous)
}

/// LES FAITS PAREILS D'UNE MEME MINUTE N'EN FONT QU'UN, avec les noms de tous : trois contrats signes ensemble se disent sur
/// une ligne.
fn reunir(tous: Vec<Fait<'_>>) -> Vec<Fait<'_>> {
    let mut out: Vec<Fait<'_>> = Vec::new();
    for f in tous {
        let voisin = out.iter_mut().rev().take_while(|x| x.jour() == f.jour() && x.heure() == f.heure()).find(|x| x.pareil(&f));
        match voisin {
            Some(v) => {
                v.qui.extend(f.qui);
                v.de.extend(f.de);
            }
            None => out.push(f),
        }
    }
    for f in out.iter_mut() {
        let mut vus = std::collections::BTreeSet::new();
        f.qui.retain(|q| vus.insert(q.clone()));
    }
    out
}

// ------------------------------------------------------------------ l'ecran

/// Combien de mois du calendrier se lisent d'emblee, les plus recents ou il s'est passe quelque chose ; les autres se deplient.
const MOIS_OUVERTS: usize = 2;
const RIEN_N_EST_PARTI: &str = "Rien n'est encore parti";
const RIEN_A_MONTRER: &str = "Rien à montrer";

/// LA LIGNE DU TEMPS : les faits des categories montrees, mois par mois ; ceux d'avant les `MOIS_OUVERTS` plus recents, une
/// ligne par annee qui se deplie sur eux. Avec `annee` : ces mois-la, seuls.
pub(crate) fn rangs(ctx: &Contexte, c: &ChargeDeLEcran, categories: &[CategorieAuChoix]) -> R<Vec<RangDeLHistorique>> {
    let journal = envois::journal::lu(&ctx.racine)?;
    let montree = |c: CategorieDeFait| categories.iter().any(|x| x.montree && x.categorie == c);
    // Les engagements ne se lisent que si leurs validations se montrent.
    let stock = montree(CategorieDeFait::Validations).then(|| Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)).transpose()?;
    let des_engagements = stock.iter().flat_map(|s| validations(ctx, s.objets_des_fichiers_lus()));
    let tous = ranges(faits(ctx, &journal.lignes).into_iter().chain(des_engagements).collect());
    if tous.is_empty() {
        return Ok(vec![RangDeLEcran::dit(RIEN_N_EST_PARTI.to_string(), Vec::new())]);
    }
    let montres: Vec<&Fait> = tous.iter().filter(|f| montree(f.categorie)).collect();
    if montres.is_empty() {
        return Ok(vec![RangDeLEcran::dit(RIEN_A_MONTRER.to_string(), Vec::new())]);
    }
    let mut mois: Vec<Mois> = montres.iter().map(|f| f.mois()).collect();
    mois.dedup();
    let replies = mois.split_off(MOIS_OUVERTS.min(mois.len()));
    if let Some(annee) = c.annee {
        return des_mois(ctx, &journal.lignes, &montres, &replies.into_iter().filter(|m| m.annee() == annee).collect::<Vec<_>>());
    }
    let mut out = des_mois(ctx, &journal.lignes, &montres, &mois)?;
    let mut annees: Vec<Annee> = replies.iter().map(|m| m.annee()).collect();
    annees.dedup();
    for annee in annees {
        let siens: Vec<Mois> = replies.iter().copied().filter(|m| m.annee() == annee).collect();
        let titre = titre_des_mois(annee, &siens, !mois.iter().any(|m| m.annee() == annee));
        let charge = ChargeDeLEcran { annee: Some(annee), ordre: c.ordre.clone(), montrees: c.montrees.clone(), ..ChargeDeLEcran::default() };
        out.push(RangDeLEcran::qui_deplie(titre, Vec::new(), Route::HistoriqueEcran, ChargeDeLHistorique::Ecran(charge)));
    }
    Ok(out)
}

/// « Janvier à août 2026 » : des mois d'une meme annee, du plus recent au plus ancien ; l'annee par son nombre quand aucun
/// de ses mois n'est montre a part (`entiere`).
fn titre_des_mois(annee: Annee, mois: &[Mois], entiere: bool) -> String {
    use Graphie::Accentuee;
    match (mois.last(), mois.first()) {
        (Some(premier), Some(dernier)) if !entiere && premier != dernier => socle::texte::majuscule(&format!("{} à {}", premier.nom(Accentuee), dernier.libelle(Accentuee))),
        (Some(seul), Some(_)) if !entiere => socle::texte::majuscule(&seul.libelle(Accentuee)),
        _ => annee.to_string(),
    }
}

/// Les faits de `mois`, un rang chacun, sous le nom de son mois.
fn des_mois(ctx: &Contexte, lignes: &[Ligne], montres: &[&Fait], mois: &[Mois]) -> R<Vec<RangDeLHistorique>> {
    let mut out = Vec::new();
    let mut dernier: Option<Jour> = None;
    for f in montres.iter().filter(|f| mois.contains(&f.mois())) {
        let titre = socle::texte::majuscule(&f.mois().libelle(Graphie::Accentuee));
        out.push(en_rang(ctx, lignes, f, dernier == Some(f.jour()))?.dans(&titre));
        dernier = Some(f.jour());
    }
    Ok(out)
}

/// LE RANG D'UN FAIT : ses reperes, ce qu'il est, sa pastille. Un clic ouvre son papier quand il n'en a qu'un ; sinon le
/// rang se deplie sur ce qu'il porte (`ouvert`). Un fait qui n'a rien de plus a montrer ne s'ouvre pas.
fn en_rang(ctx: &Contexte, lignes: &[Ligne], f: &Fait, meme_jour: bool) -> R<RangDeLHistorique> {
    let titre = if f.plusieurs() { &f.plusieurs } else { &f.un }.clone();
    let papiers = papiers_du_fait(ctx, lignes, f);
    let etat = match &f.validee {
        Some(v) => crate::contrats::etat_de_la_validation(ctx, v.saisie())?,
        None => Vec::new(),
    };
    let nu = match (&papiers, f.de.first()) {
        (Papiers::Aucun, _) | (_, None) => RangDeLEcran::dit(titre, etat),
        (Papiers::Un(p), _) => RangDeLEcran { ouvre: ouvrir(ctx, p)?.map(CeQueLeRangOuvre::OuvreLePapier), ..RangDeLEcran::dit(titre, Vec::new()) },
        (Papiers::Dessous, Some(o)) => {
            let charge = ChargeDeLEcran { ligne: Some(o.ligne), retour: o.retour, ..ChargeDeLEcran::default() };
            RangDeLEcran::qui_deplie(titre, Vec::new(), Route::HistoriqueEcran, ChargeDeLHistorique::Ecran(charge))
        }
    };
    let qui = (!f.qui.is_empty()).then(|| f.qui.join(", "));
    Ok(RangDeLEcran {
        fait: Some(ReperesDuFait { jour: f.jour().jj_mm(), meme_jour, heure: f.heure(), categorie: f.categorie, qui }),
        pastille: Some(Pastille::de(f.etat, &f.mots.dits(f.genre, f.plusieurs()))),
        ..nu
    })
}

// ------------------------------------------------------------------ ce qu'un fait ouvre

/// UN PAPIER D'UN FAIT : de qui, ce qu'il est, et son fichier (son mois, son nom) quand le journal le nomme.
struct Papier {
    qui: String,
    quoi: String,
    fichier: Option<(Mois, NomDeFichier)>,
}

/// CE QU'UN FAIT PORTE : rien a ouvrir, un seul papier, ou plusieurs choses a lire dessous.
enum Papiers {
    Aucun,
    Un(Papier),
    Dessous,
}

/// Ce que le rang de `f` ouvre. Un depot se lit dessous (son numero, son fichier, ce qui en est revenu sans date), un retour
/// d'organisme aussi (ce que dit sa piece), et un envoi refuse, qui dit pourquoi.
fn papiers_du_fait(ctx: &Contexte, lignes: &[Ligne], f: &Fait) -> Papiers {
    let mut siens = Vec::new();
    for o in &f.de {
        let Some(l) = lignes.get(o.ligne) else { continue };
        match l {
            Ligne::Dsn(_) | Ligne::Dpae(_) => return Papiers::Dessous,
            _ if o.retour.is_none() && !l.accepte() => return Papiers::Dessous,
            _ => siens.extend(papiers_de(ctx, l, o.retour)),
        }
    }
    siens.retain(|p| p.fichier.is_some());
    match siens.pop() {
        None => Papiers::Aucun,
        Some(seul) if siens.is_empty() => Papiers::Un(seul),
        Some(_) => Papiers::Dessous,
    }
}

/// LES PAPIERS D'UN DEPART (sans `retour`) OU DE CE QUI EN EST REVENU, tels que la ligne les nomme.
fn papiers_de(ctx: &Contexte, l: &Ligne, retour: Option<usize>) -> Vec<Papier> {
    let papier = |qui: String, mois: Option<Mois>, f: &NomDeFichier| Papier { qui, quoi: nom_du_papier(ctx, f), fichier: mois.map(|m| (m, f.clone())) };
    match (l, retour) {
        (Ligne::ContratSignature(e), Some(j)) => e.retours.get(j).and_then(|r| r.fichier_signe.as_ref().map(|f| papier(qui_du_contrat(ctx, &r.nom, &r.salarie), l.mois(), f))).into_iter().collect(),
        (_, Some(_)) => Vec::new(),
        (Ligne::Documents(e), None) => e.detail.salaries.iter().flat_map(|s| s.pieces.iter().map(|p| papier(ctx.nomme(&s.cle), l.mois(), p))).collect(),
        (Ligne::ContratSignature(e), None) => e.detail.contrats.iter().map(|c| papier(ctx.nomme(&c.salarie), Some(c.mois), &c.fichier)).collect(),
        (Ligne::ContratContresigne(e), None) => {
            let qui = || qui_du_contrat(ctx, &e.detail.nom, &e.detail.salarie);
            match e.detail.fichiers.is_empty() {
                false => e.detail.fichiers.iter().map(|f| papier(qui(), l.mois(), f)).collect(),
                true => e.detail.contrats.iter().map(|c| papier(qui(), Some(c.mois), &c.fichier)).collect(),
            }
        }
        (Ligne::Dsn(_) | Ligne::Dpae(_), None) => l.fichier().map(|f| papier(String::new(), l.mois(), f)).into_iter().collect(),
        (Ligne::DossierSalarie(e), None) if e.detail.des_papiers_en_copie() => e.detail.salaries.iter().filter_map(|s| s.piece.as_ref().map(|p| papier(ctx.nomme(&s.cle), s.mois, p))).collect(),
        (Ligne::RegularisationCasc(_) | Ligne::DossierSalarie(_) | Ligne::FicheDemande(_), None) => Vec::new(),
    }
}

/// Ce qu'est le papier `f`, en mots ; un fichier qu'aucune sorte ne nomme se dit par son nom.
fn nom_du_papier(ctx: &Contexte, f: &NomDeFichier) -> String {
    match SorteDePieceProduite::du_nom(f.texte()) {
        Some((SorteDePieceProduite::Bulletin | SorteDePieceProduite::Bulletins, _)) => "Bulletin".to_string(),
        Some((SorteDePieceProduite::CertificatCs | SorteDePieceProduite::CertificatsCs, _)) => "Certificat Congés Spectacles".to_string(),
        Some((SorteDePieceProduite::Aer, _)) => "Attestation employeur (AER)".to_string(),
        Some((SorteDePieceProduite::Contrat, _)) => "Contrat".to_string(),
        Some((SorteDePieceProduite::Avenant, _)) => "Avenant".to_string(),
        Some((s, _)) if s.est_une_declaration() && s != SorteDePieceProduite::Amorcage => "Le fichier envoyé".to_string(),
        _ => nom_lisible(ctx, f.texte()),
    }
}

/// Le geste qui ouvre le papier `p`, la declaration en clair ou la piece telle qu'elle est partie.
fn ouvrir(ctx: &Contexte, p: &Papier) -> R<Option<Action>> {
    match &p.fichier {
        Some((mois, f)) => Ok(piece_partie(&ctx.racine, None, *mois, f)?.ouvrir),
        None => Ok(None),
    }
}

/// CE QUE PORTE LE FAIT QUI VIENT DE LA LIGNE `ligne` DU JOURNAL (et de son retour `retour`) : les papiers, une ligne par
/// personne ; d'un depot, son numero, son fichier et ce qui en est revenu sans date ; d'un retour, ce que dit sa piece. Et
/// l'annee ou il s'est passe.
pub(crate) fn ouvert(ctx: &Contexte, ligne: usize, retour: Option<usize>) -> R<(Annee, Vec<RangDeLHistorique>)> {
    let journal = envois::journal::lu(&ctx.racine)?;
    let origine = Origine { ligne, retour };
    let Some(f) = ranges(faits(ctx, &journal.lignes)).into_iter().find(|f| f.de.contains(&origine)) else {
        return Err(socle::refus!("Ce fait n'est plus au journal des envois. Rouvrez l'Historique."));
    };
    let mut out = Vec::new();
    let mut papiers: Vec<Papier> = Vec::new();
    for o in &f.de {
        let Some(l) = journal.lignes.get(o.ligne) else { continue };
        match (l, o.retour) {
            (Ligne::Dsn(_) | Ligne::Dpae(_), Some(j)) => {
                if let Some(r) = l.retours_organisme().get(j) {
                    out.push(retour_lu(&ctx.racine, l, r)?.en_rang());
                }
            }
            (Ligne::Dsn(_) | Ligne::Dpae(_), None) => out.extend(depot_ouvert(ctx, l)?),
            (_, None) if !l.accepte() => {
                out.push(RangDeLEcran::dit(envois::etats::resume(Some(l)), Vec::new()));
                papiers.extend(papiers_de(ctx, l, None));
            }
            (_, r) => papiers.extend(papiers_de(ctx, l, r)),
        }
    }
    out.extend(par_personne(ctx, papiers)?);
    Ok((f.mois().annee(), out))
}

/// UN DEPOT OUVERT : le numero que la plate-forme lui a donne, son fichier, et les retours dont elle n'a pas dit la date.
fn depot_ouvert(ctx: &Contexte, l: &Ligne) -> R<Vec<RangDeLHistorique>> {
    let mut out = Vec::new();
    if !l.accepte() {
        out.push(RangDeLEcran::dit(envois::etats::resume(Some(l)), Vec::new()));
    }
    let numero: Vec<String> = l.flux().map(|f| format!("Numéro de dépôt {}", f)).into_iter().collect();
    match papiers_de(ctx, l, None).pop() {
        Some(p) => out.push(RangDeLEcran { ouvre: ouvrir(ctx, &p)?.map(CeQueLeRangOuvre::OuvreLePapier), ..RangDeLEcran::dit(p.quoi, numero) }),
        None => out.extend(numero.into_iter().map(|n| RangDeLEcran::dit(n, Vec::new()))),
    }
    for r in l.retours_organisme().iter().filter(|r| r.publication.is_none()) {
        out.push(retour_lu(&ctx.racine, l, r)?.en_rang());
    }
    Ok(out)
}

/// UNE LIGNE PAR PERSONNE : la sienne s'ouvre d'un clic quand elle n'a qu'un papier, sinon chacun de ses papiers.
fn par_personne(ctx: &Contexte, papiers: Vec<Papier>) -> R<Vec<RangDeLHistorique>> {
    let mut gens: Vec<(String, Vec<Papier>)> = Vec::new();
    for p in papiers {
        match gens.iter_mut().find(|(q, _)| *q == p.qui) {
            Some((_, siens)) => siens.push(p),
            None => gens.push((p.qui.clone(), vec![p])),
        }
    }
    gens.into_iter()
        .map(|(qui, siens)| match siens.as_slice() {
            [seul] => Ok(RangDeLEcran { ouvre: ouvrir(ctx, seul)?.map(CeQueLeRangOuvre::OuvreLePapier), ..RangDeLEcran::dit(qui, vec![seul.quoi.clone()]) }),
            _ => {
                let papiers = siens
                    .iter()
                    .map(|p| Ok(crate::ecran::PapierDuRang { dit: p.quoi.clone(), ouvre: ouvrir(ctx, p)?, pastille: None, etat: None, change: None, coche: None }))
                    .collect::<R<Vec<_>>>()?;
                Ok(RangDeLEcran { papiers, ..RangDeLEcran::dit(qui, Vec::new()) })
            }
        })
        .collect()
}
