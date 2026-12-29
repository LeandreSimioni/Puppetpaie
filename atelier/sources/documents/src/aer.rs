//! AER Cinema Spectacle : la section 5, celle qui est a notre charge.
//!
//! France Travail edite l'attestation a partir de notre DSN et nous la renvoie
//! (retour de nature 46, `retours/`). Elle arrive PRE-REMPLIE des
//! faits -- salarie, contrats, cachets, brut -- et VIDE de son authentification :
//! 158 champs sur 217 sont a blanc, dont le cadre 5.
//!
//! ```text
//!     Je soussigne(e), (Nom) ... (Prenom) ... agissant en qualite de ...
//!     certifie que les renseignements indiques sur la presente attestation
//!     sont exacts ...
//!     Toute fausse declaration est passible de deux ans d'emprisonnement
//!     et d'une amende pouvant aller jusqu'a 30 000 euros (art. L. 5429-1).
//! ```
//!
//! C'est donc le seul endroit du logiciel ou l'on appose une signature sur une
//! declaration de veracite. Deux consequences tenues ici :
//!
//! 1. ON NE REMPLIT QUE LA SECTION 5. Les chiffres de France Travail ne sont
//!    jamais retouches : ce sont eux qui font foi, et les corriger nous-memes
//!    reviendrait a maquiller un document officiel. Si un chiffre est faux,
//!    c'est la DSN qu'on corrige, et France Travail reedite l'attestation.
//!
//! 2. ON REFUSE DE SIGNER UNE ATTESTATION QU'ON SAIT FAUSSE. `verifier` compare
//!    les quantites imprimees sur l'attestation a la saisie de paie du mois. Un
//!    ecart n'est pas une erreur d'affichage : c'est un renseignement inexact au
//!    sens de l'article L. 5429-1, et il vaut refus.
//!
//! Le cas qui a fait ecrire ce module : aout 2026, deux contrats d'une compagnie
//! reelle, un cachet plus douze heures de masterclass. Les douze heures ne
//! sont pas parties dans la DSN ; l'attestation les affiche a blanc. Signer
//! aurait certifie exact un document amputant chaque salarie de douze heures
//! sur les 507 des annexes 8 et 10.
//!
//! Le cachet de l'entreprise (EMPLOYEUR_CACHET) est DESSINE depuis
//! `entreprise.json` (voir `cachet.rs`). Le cachet de l'entreprise et la signature sont deux cases distinctes du
//! formulaire : le formulaire n'exige ni l'un ni l'autre, et le moteur les distingue.
//!
//! La lecture des champs et l'ecriture du formulaire sont celles de la
//! fabrique de PDF, appelee dans le meme processus (`fabrique_pdf::formulaire`).
//! Le jour de la signature vient de l'appelant (le jour du logiciel, celui de
//! Paris) : ce module ne lit jamais l'horloge.

use droit::fiche::Lue as _;
use std::path::Path;

use std::collections::BTreeMap;

use fabrique_pdf::forme::{ImagePosee, Mesure, Remplissage};
use fabrique_pdf::mesure;
use fabrique_pdf::formulaire::ChampLu;

use crate::cachet;
use socle::date::{Jour, Periode};
use socle::echec::refus;
use socle::mois::Mois;
use socle::grandeurs::{Cachets, Heures, Jours, Montant};
use engagement::calcul::Paie;

/// Les champs du cadre 5, et rien d'autre.
pub const CHAMPS_TEXTE: [&str; 10] = [
    "EMPLOYEUR_NOM",
    "EMPLOYEUR_PRENOM",
    "EMPLOYEUR_QUALITE_LIB",
    "EMPLOYEUR_LIEU_SIGN",
    "EMPLOYEUR_DATE_SIGN_J",
    "EMPLOYEUR_DATE_SIGN_M",
    "EMPLOYEUR_DATE_SIGN_A",
    "EMPLOYEUR_CORRES_NOM",
    "EMPLOYEUR_CORRES_TEL",
    "EMPLOYEUR_CORRES_EMAIL",
];
pub const CHAMP_SIGNATURE: &str = "EMPLOYEUR_SIGNATURE";
/// LA CASE D'A COTE de la signature : elle porte le cachet (voir `cachet.rs`) ; le tampon ne se pose pas
/// dans la case SIGNATURE. Chacun chez soi.
pub const CHAMP_CACHET: &str = "EMPLOYEUR_CACHET";

// Quantites imprimees par France Travail, par rang de contrat (01 a 05).
const QUANTITES: [(&str, &str); 2] = [("cachets", "SAL_NB_CACHET_"), ("heures", "SAL_NB_HEURES_")];

// LA CLE DE RAPPROCHEMENT : LE NUMERO DE CONTRAT ET LA PERIODE. Le cadre 4 de l'attestation a une colonne
// par PERIODE d'emploi -- un mois d'un contrat --, et le numero du contrat (`CON_NUMERO_nn`, avec ses dates
// `CON_NUM_DT_DEB/FIN_nn`) n'est imprime que dans la colonne de sa premiere periode ; les colonnes suivantes du meme
// contrat le laissent a blanc (releve le 23/10/2026 sur une vraie AER d'octobre 2026, un contrat du 29/09 au 16/10 :
// une colonne 29/09-30/09 numerotee, puis 01/10-16/10 sans numero ; la piece reelle est au depot prive,
// `reference-privee/exemples/`). Une colonne se rapproche donc de la paie DU MOIS de sa periode, sous le numero de
// contrat que la DSN a declare (regle 4 : il se lit -- `apercu_dsn::paies_aux_numeros_declares`, jamais le compteur
// d'aujourd'hui). Le rapprochement par les seules dates du contrat laissait passer sans rien dire un contrat sur
// plusieurs mois : aucune de ses colonnes n'avait les dates du contrat.
const DEBUT: &str = "SAL_DT_DEB_";
const FIN: &str = "SAL_DT_FIN_";
const NUM_CONTRAT: &str = "CON_NUMERO_";
// Le numero d'objet du contrat, imprime dans la colonne de sa premiere periode, comme son numero.
const OBJET: &str = "CON_OBJET_";
// « Nombre de jours travaillés » et « Salaire brut servant aux calculs des droits de l'assurance chômage (non plafonné) »,
// les lignes du cadre 4 sous les heures et les cachets (relevé le 05/12/2026 sur une vraie AER de novembre 2026, au
// depot prive).
const JOURS: &str = "SAL_TPS_TRA_";
const BRUT: &str = "SAL_MONTANT_";

/// QUAND UNE AER CINEMA SPECTACLE EST DUE : au contrat d'un intermittent (`droit::caisse_conges::intermittent` : un CDD
/// d'usage, le CDD d'un artiste ou d'un technicien de la liste ; annexes 8 et 10), le mois ou il FINIT -- une par emploi
/// occupe dans l'etablissement (« autant d'AER CDDU que d'emplois différents occupés dans l'établissement »,
/// `net-entreprises-base-connaissances/net-entreprises-fiche1903-retours-france-travail-cddu-d-20250603.html`), et pour un contrat sur plusieurs mois,
/// « 1 AE CS éditée à la fin du dernier mois concerné par le contrat »
/// (`atelier/reference/sources/francetravail-100-dsn/movinmotion-fin-des-aem-20260601.txt`, l. 152-166 ;
/// `mescachets-aem-aer-cs-20260903.txt`, l. 47 et 69 : « salariés intermittents du spectacle relevant des annexes 8 et
/// 10 », « l'attestation est produite à la fin du dernier mois concerné » ; `comenolo-aer-cs.txt`, l. 37). France Travail
/// l'edite depuis la DSN mensuelle qui porte la fin du contrat (son bloc 62 ; `francetravail-100-dsn/LISEZMOI.md`,
/// « Ce qu'on en conclut », point 1), pour un contrat dont le code emploi (S21.G00.40.005) est de la nomenclature du
/// spectacle et non « 999SPT » (`net-entreprises-base-connaissances/net-entreprises-de-la-dsn-a-l-attestation-employeur-
/// v3-2-20230328.txt`, l. 500-510) : le contrat d'un intermittent (`droit::caisse_conges::intermittent`). Un permanent n'en a
/// pas : sa fin de contrat est un signalement (`contrats-base.json`, `cdd.fin_de_contrat.signalement_fctu`), et
/// l'attestation de droit commun qui en revient n'est pas celle-ci.
///
/// LE CONTRAT D'USAGE DEJA DECLARE ARRIVE A SON TERME (`Nature::a_son_terme_hors_du_circuit` : 031, commence un mois
/// d'avant, au calendrier : `ConnuDeLaDsn::du_contrat`) n'attend pas cette AER : une attestation attendue, celle du signalement
/// (`attestation_fctu`). Le contrat d'usage qu'un signalement reprend y a son attestation : « En application de la cinématique
/// standard, une AER est produite pour chaque contrat ainsi corrigé » (fiche 1902). Celle d'un contrat a cheval :
/// `droit::en_attente::FinDUnContratACheval`. Ce qui la porte : l'archive des AER de la mensuelle est celle des contrats en circuit derogatoire (fiche 1902 : « cette DSN mensuelle donne lieu à une archive de l'ensemble des AER
/// correspondant aux CDD d'usage en circuit dérogatoire » ; « il n'y aura pas d'AER pour ce contrat d'usage en circuit
/// dérogatoire corrigé dans l'archive des AER de la DSN mensuelle suivante (le contrat n'est plus infra-DSN) »,
/// `net-entreprises-base-connaissances/net-entreprises-fiche1902-circuit-derogatoire-cddu-d-20250512.txt`), et ce contrat
/// ecrit 62.017 = 02. Ce qui s'y oppose : cette phrase de la fiche 1902 vise un CDDU-D corrige, pas un contrat a cheval ;
/// les pages relevees disent l'AE CS « éditée à la fin du dernier mois concerné par le contrat » sans distinguer le
/// circuit. Tout autre contrat d'intermittent qui finit dans le mois a son AER, qu'il soit
/// rompu ou qu'il soit un CDD d'artiste : « 1 AE CS éditée à la fin du dernier mois concerné par le contrat »
/// (`movinmotion-fin-des-aem-20260601.txt`, plus haut).
pub fn due(p: &engagement::calcul::Paie) -> socle::echec::R<bool> {
    let e = &p.engagement;
    let nat = e.nat()?;
    let connu = droit::natures::ConnuDeLaDsn::du_contrat(e.contrat().debut(), e.mois);
    if !droit::caisse_conges::intermittent(&nat, &p.salarie, &e.contrat().debut())? {
        return Ok(false);
    }
    if nat.a_son_terme_hors_du_circuit(e.motif_rupture, connu) {
        return Ok(droit::regles::regles()?.en_attente.fin_d_un_contrat_a_cheval.attestation.fait(|c| match c {
            droit::en_attente::AttestationDUnContratACheval::ParLeSignalement => false,
        }));
    }
    Ok(e.contrat().fin().is_some_and(|f| Periode::du_mois(e.mois).contient(&f)))
}

/// LA FIN DE CONTRAT QUI SE SIGNALE (CDD et CDI de droit commun, CDDU rompu avant son terme ou deja declare par une DSN
/// precedente : `Nature::signalement_fctu`)
/// dans le mois : France Travail en edite l'attestation employeur rematerialisee (AER) en retour du signalement FCTU
/// (nature 44 : « AER » en PDF quand le signalement passe, compte rendu metier quand il est refuse -- guide
/// d'implementation de l'API DSN v6.8, §5.7.4 a 5.7.6 et tableau des formats,
/// `atelier/reference/sources/gip-mds-api-dsn/gip-mds-guide-implementation-api-dsn-v6.8-20260706.txt`), et l'employeur
/// doit la remettre au salarie (fiche net-entreprises 3037,
/// `net-entreprises-base-connaissances/net-entreprises-fiche3037-attestation-employeur-aed-fctu-20250323.txt`). Le moteur
/// ne la range pas pour l'envoi : la forme de ce PDF (ses champs, son cadre d'authentification) n'est relevee sur
/// aucune piece deposee. Le courriel des documents le dit (`envoi::NOTE_SANS_ATTESTATION_FCTU`), sans rien promettre.
pub fn attestation_fctu(e: &engagement::Engagement) -> socle::echec::R<bool> {
    let nat = e.nat()?;
    if !nat.signalement_fctu(e.motif_rupture, droit::natures::ConnuDeLaDsn::du_contrat(e.contrat().debut(), e.mois)) {
        return Ok(false);
    }
    Ok(e.contrat().fin().is_some_and(|f| Periode::du_mois(e.mois).contient(&f)))
}

/// Pourquoi une attestation n'est pas rendue.
#[derive(Debug, Clone)]
pub enum Echec {
    /// `AttestationInexacte` : un chiffre ne correspond pas a la paie du mois.
    Ecarts(Vec<String>),
    /// La fabrique de PDF refuse : son refus, dans sa classe (`fabrique::echec`).
    Fabrique(socle::echec::Echec),
    /// Tout autre refus (une cle absente de la fiche, un jour illisible...).
    Autre(socle::echec::Echec),
}

impl From<socle::echec::Echec> for Echec {
    fn from(e: socle::echec::Echec) -> Echec {
        Echec::Autre(e)
    }
}

type R<T> = Result<T, Echec>;

fn fabrique<T>(r: Result<T, fabrique_pdf::Refus>) -> R<T> {
    r.map_err(|e| Echec::Fabrique(crate::fabrique::echec(e)))
}

/// Ce qu'on appose. Rien n'est invente : tout vient d'entreprise.json.
#[derive(Debug, Clone, PartialEq)]
pub struct Cadre5 {
    pub nom: String,
    pub prenom: String,
    pub qualite: String,
    pub lieu: String,
    /// Le jour de la signature, imprime en trois cases (jour, mois, annee).
    pub le: Jour,
    pub correspondant: String,
    pub telephone: droit::fiche::Telephone,
    pub courriel: droit::fiche::Courriel,
}

impl Cadre5 {
    pub fn depuis(ent: &droit::fiche::ChampsEntreprise, aujourdhui: &Jour) -> socle::echec::R<Cadre5> {
        let sig = ent.signataire.exigee(&ent, droit::fiche::CaseEntreprise::Signataire)?;
        let dec = ent.declarant_dsn.exigee(&ent, droit::fiche::CaseEntreprise::DeclarantDsn)?;
        // Le lieu de signature est le siege, pas le lieu du spectacle.
        let lieu = match ent.commune_affichage.remplie() {
            Some(v) => v.to_string(),
            None => ent.commune.ecrite(&ent, droit::fiche::CaseEntreprise::Commune).map(str::to_string)?,
        };
        Ok(Cadre5 {
            nom: sig.nom.ecrite(&droit::fiche::LeSignataire, droit::fiche::CaseSignataire::Nom).map(str::to_string)?,
            prenom: sig.prenom.ecrite(&droit::fiche::LeSignataire, droit::fiche::CaseSignataire::Prenom).map(str::to_string)?,
            qualite: sig.fonction.ecrite(&droit::fiche::LeSignataire, droit::fiche::CaseSignataire::Fonction).map(str::to_string)?,
            lieu,
            le: *aujourdhui,
            // << Personne a joindre concernant cette attestation >> : c'est le
            // declarant DSN, pas le signataire. France Travail rappelle pour
            // une question de declaration, et c'est l'employeur qui les depose.
            correspondant: dec.nom_prenom.ecrite(&droit::fiche::LeContactDsn, droit::fiche::CaseDeclarantDsn::NomPrenom).map(str::to_string)?,
            telephone: dec.tel.exigee(&droit::fiche::LeContactDsn, droit::fiche::CaseDeclarantDsn::Tel)?.clone(),
            // L'AER imprime l'adresse en minuscules.
            courriel: droit::fiche::Courriel::lire(&dec.email.ecrite(&droit::fiche::LeContactDsn, droit::fiche::CaseDeclarantDsn::Email)?.to_lowercase())?,
        })
    }

    pub fn valeurs(&self) -> Vec<(&'static str, String)> {
        let [jj, mm, aaaa] = self.le.cases();
        let v = [
            self.nom.clone(),
            self.prenom.clone(),
            self.qualite.clone(),
            self.lieu.clone(),
            jj,
            mm,
            aaaa,
            self.correspondant.clone(),
            self.telephone.to_string(),
            self.courriel.to_string(),
        ];
        CHAMPS_TEXTE.iter().copied().zip(v).collect()
    }
}

/// Une quantite du formulaire, en sa grandeur (la porte de l'attestation), sans zero inutile ; une case vide (ou
/// absente) ne dit aucune quantite (`None`). Un nombre a virgule se lit tel qu'il est ecrit (« 151,67 » : cent
/// cinquante et une heures soixante-sept), le separateur des milliers (espace) s'ote ; tout autre texte refuse : une
/// quantite qu'on ne sait pas lire ne se compare pas.
fn quantite<G: socle::grandeurs::Grandeur>(v: Option<&str>) -> socle::echec::R<Option<G>> {
    let Some(v) = v else { return Ok(None) };
    let t: String = v.chars().filter(|c| !c.is_whitespace() && *c != '\u{a0}').collect();
    if t.is_empty() {
        return Ok(None);
    }
    if !t.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') {
        return Err(socle::refus!("quantite illisible : {}", socle::fichiers::repr(&t)));
    }
    socle::grandeurs::lu::texte(&t).map(|g| Some(socle::grandeurs::sans_zero(g))).ok_or_else(|| socle::refus!("quantite illisible : {}", socle::fichiers::repr(&t)))
}

/// Deux quantites concordent-elles ? Une quantite que rien ne dit (une case vide de l'attestation, des heures que
/// l'engagement ne dit pas) concorde avec zero, et avec elle seule.
fn concordent<G: socle::grandeurs::Grandeur + PartialEq>(a: Option<G>, b: Option<G>, nul: fn(G) -> bool) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x == y,
        (Some(x), None) | (None, Some(x)) => nul(x),
        (None, None) => true,
    }
}

/// << 23/08/2026 >> -> date. None si ce n'est pas une date ; une date qui
/// n'existe pas (31/02) se refuse.
pub fn jour(t: &str) -> socle::echec::R<Option<Jour>> {
    use socle::piece::{format, DateMalEcrite, Zone};
    match Zone::lue(t.trim(), format::JjMmAaaa).valeur() {
        None => Ok(None),
        Some(Ok(j)) => Ok(Some(j)),
        Some(Err(DateMalEcrite::Impossible(p) | DateMalEcrite::Illisible(p))) => Err(refus(p)),
    }
}

/// Une colonne du cadre 4 telle qu'IMPRIMEE sur l'attestation : la periode, le numero du contrat et son numero d'objet
/// (repris de la colonne precedente quand celle-ci ne l'imprime pas : la suite du meme contrat), les quantites, les jours
/// et le brut (`None` : la case est vide), et la page ou elle s'imprime.
#[derive(Debug, Clone, PartialEq)]
pub struct Ligne {
    pub debut: Option<Jour>,
    pub fin: Option<Jour>,
    pub numero: Option<engagement::numeros::NumeroContrat>,
    pub cachets: Option<Cachets>,
    pub heures: Option<Heures>,
    /// Le numero d'objet du contrat ; hors de sa forme, aucun (`NumeroObjetSpectacle::d_une_piece`).
    pub objet: Option<droit::fiche::NumeroObjetSpectacle>,
    pub jours: Option<Jours>,
    pub brut: Option<Montant>,
    /// La page de la case du debut de la periode ; aucune quand le formulaire ne la pose sur aucune page.
    pub page: Option<usize>,
}

impl Ligne {
    /// La colonne imprime-t-elle les dates de `periode` ?
    fn porte(&self, periode: &Periode) -> bool {
        self.debut == Some(periode.debut()) && self.fin == Some(periode.fin())
    }
}

/// LE NUMERO D'OBJET QU'UNE AEM OU UNE AER IMPRIME (`NumeroObjetSpectacle::d_une_piece`) : a blanc ou hors de sa forme, la
/// case reste vide sans refuser la piece (#439) ; la faute d'un numero hors de sa forme ne se note pas ici, la piece n'a
/// pas de case du spectacle ou la dire.
pub fn objet_de_la_piece(texte: Option<&str>) -> Option<droit::fiche::NumeroObjetSpectacle> {
    match texte.map(droit::fiche::NumeroObjetSpectacle::d_une_piece) {
        Some(Ok(n)) => n,
        Some(Err(_)) | None => None,
    }
}

fn valeur(champs: &[ChampLu], nom: &str) -> Option<String> {
    champ(champs, nom).and_then(|c| c.valeur.texte()).map(str::to_string)
}

/// Les colonnes imprimees, dans l'ordre. Une colonne sans dates de periode n'en est pas une ; une colonne sans numero
/// prend celui de la colonne precedente (la suite du meme contrat). Deux colonnes de meme cle (numero, periode) : la
/// derniere l'emporte, a la place de la premiere.
pub fn lire_quantites(champs: &[ChampLu]) -> socle::echec::R<Vec<Ligne>> {
    let mut out: Vec<Ligne> = Vec::new();
    let mut numero_courant = None;
    let mut objet_courant = None;
    for rang in 1..=5 {
        let nom = |p: &str| format!("{}{:02}", p, rang);
        // L'attestation imprime le numero que notre DSN a declare : un numero qui ne se lit pas se refuse en se nommant,
        // il ne laisse pas la colonne prendre celui d'un autre contrat. A blanc : la suite du meme contrat, et son numero
        // d'objet avec lui.
        if let Some(n) = valeur(champs, &nom(NUM_CONTRAT)).filter(|n| !n.trim().is_empty()) {
            numero_courant = Some(engagement::numeros::NumeroContrat::lire(n.trim())?);
            objet_courant = objet_de_la_piece(valeur(champs, &nom(OBJET)).as_deref());
        }
        let (deb, fin) = (valeur(champs, &nom(DEBUT)), valeur(champs, &nom(FIN)));
        let (deb, fin) = match (deb.filter(|v| !v.is_empty()), fin.filter(|v| !v.is_empty())) {
            (Some(d), Some(f)) => (d, f),
            _ => continue,
        };
        let (debut, fin) = (jour(&deb)?, jour(&fin)?);
        if debut.is_none() && fin.is_none() {
            continue;
        }
        let q = |i: usize| valeur(champs, &nom(QUANTITES[i].1));
        let ligne = Ligne {
            debut,
            fin,
            cachets: quantite(q(0).as_deref())?,
            heures: quantite(q(1).as_deref())?,
            numero: numero_courant.clone(),
            objet: objet_courant.clone(),
            jours: quantite(valeur(champs, &nom(JOURS)).as_deref())?,
            brut: quantite(valeur(champs, &nom(BRUT)).as_deref())?,
            page: champ(champs, &nom(DEBUT)).and_then(|c| c.page),
        };
        match out.iter_mut().find(|l| l.debut == debut && l.fin == fin && l.numero == ligne.numero) {
            Some(l) => *l = ligne,
            None => out.push(ligne),
        }
    }
    Ok(out)
}

/// Le numero de contrat DECLARE d'une paie, sous lequel l'attestation l'imprime ; une paie sans numero ne se rapproche
/// de rien.
fn numero_de(p: &Paie) -> socle::echec::R<&engagement::numeros::NumeroContrat> {
    let e = &p.engagement;
    e.numero.as_ref().ok_or_else(|| socle::refus!("La paie de {} n'a pas de numéro de contrat : l'attestation ne se rapproche que d'un contrat validé.", e.mois))
}

/// CE QUE L'ATTESTATION COMPARE D'UNE PAIE : son numero de contrat declare (`numero_de`), sa periode payee
/// (`Engagement::periode_payee`, le contrat borne au mois de la paie), ses cachets (`Engagement::cachets`) et ses heures :
/// celles de l'engagement (`Engagement::heures`, sans les cachets), ou les heures travaillees d'un contrat paye au mois
/// (`Paie::heures_travaillees`). Ce ne sont pas les mesures d'activite que la DSN du mois declare au bloc 53
/// (`declarations::dsn::mesures_d_activite`). France Travail compte les heures de l'artiste qui n'est pas au
/// cachet (annexe 10, art. 3 : « Lorsque l'activite des artistes est declaree sous la forme de cachets, chaque cachet est
/// converti en heures » ; `plafond-intermittents/unedic-annexe10-convention-20241115.txt`). Un contrat sans fin n'a pas
/// d'attestation.
fn comparee(p: &Paie) -> socle::echec::R<(&engagement::numeros::NumeroContrat, Periode, Cachets, Option<Heures>)> {
    let e = &p.engagement;
    let numero = numero_de(p)?;
    if e.contrat().fin().is_none() {
        return Err(socle::refus!("contrat {} sans fin", numero));
    }
    let heures = if e.nat()?.mensuelle() { Some(p.heures_travaillees) } else { e.heures };
    Ok((numero, e.periode_payee()?, e.cachets, heures.map(socle::grandeurs::sans_zero)))
}

fn periode(debut: Option<Jour>, fin: Option<Jour>) -> String {
    // Une date que l'attestation n'imprime pas lisiblement se dit telle.
    let j = |x: Option<Jour>| match x {
        Some(j) => j.iso(),
        None => "(date illisible)".to_string(),
    };
    format!("{} au {}", j(debut), j(fin))
}

/// Une quantite telle qu'on l'ecrit en francais : « 151,67 », « 12 » ; « aucun » quand rien ne la dit.
fn nombre<G: socle::grandeurs::Grandeur>(g: Option<G>) -> String {
    match g {
        Some(g) => socle::texte::virgule(g),
        None => "aucun".to_string(),
    }
}

fn nom_du_contrat(numero: Option<&engagement::numeros::NumeroContrat>) -> String {
    engagement::numeros::numero_dit(numero, "", "", "contrat")
}

/// Les ecarts entre l'attestation et la paie. Liste vide = concordance. `paies` : TOUTES les periodes que l'attestation
/// doit porter pour ce salarie (les paies des contrats dont l'AER est due, mois par mois).
///
/// Chaque colonne se rapproche de la paie de meme numero et de meme periode : ses cachets et ses heures doivent etre
/// ceux de la paie (ce qui se perd en silence ; un ecart de brut se verrait au premier coup d'oeil sur le bulletin). Une
/// colonne qu'aucune paie n'explique est un ecart ; une periode de la paie qu'aucune colonne ne porte aussi : signer,
/// ce serait certifier exacte une attestation qui ajoute ou retire une periode d'emploi.
pub fn ecarts(imprime: &[Ligne], paies: &[Paie]) -> socle::echec::R<Vec<String>> {
    let paies = paies.iter().map(comparee).collect::<socle::echec::R<Vec<_>>>()?;
    let mut ecarts = Vec::new();
    for ligne in imprime {
        let p = paies.iter().find(|(numero, periode, _, _)| Some(*numero) == ligne.numero.as_ref() && ligne.porte(periode));
        let Some((_, _, cachets, heures)) = p else {
            ecarts.push(format!(
                "{} ({}) : une période sur l'attestation qu'aucune paie n'explique ({} cachets, {} heures)",
                nom_du_contrat(ligne.numero.as_ref()),
                periode(ligne.debut, ligne.fin),
                nombre(ligne.cachets),
                nombre(ligne.heures)
            ));
            continue;
        };
        let ecart = |quoi: &str, vu: String, n: String| {
            format!("{} ({}) : {} {} sur l'attestation, {} dans la paie", nom_du_contrat(ligne.numero.as_ref()), periode(ligne.debut, ligne.fin), vu, quoi, n)
        };
        if !concordent(ligne.cachets, Some(*cachets), Cachets::est_nul) {
            ecarts.push(ecart("cachets", nombre(ligne.cachets), nombre(Some(*cachets))));
        }
        if !concordent(ligne.heures, *heures, Heures::est_nul) {
            ecarts.push(ecart("heures", nombre(ligne.heures), nombre(*heures)));
        }
    }
    for (numero, p, cachets, heures) in &paies {
        if !imprime.iter().any(|l| l.numero.as_ref() == Some(*numero) && l.porte(p)) {
            ecarts.push(format!(
                "{} ({}) : une période de la paie ({} cachets, {} heures) que l'attestation ne porte pas",
                nom_du_contrat(Some(*numero)),
                periode(Some(p.debut()), Some(p.fin())),
                nombre(Some(*cachets)),
                nombre(*heures)
            ));
        }
    }
    Ok(ecarts)
}

/// Les champs du formulaire, lus par la fabrique.
pub fn champs(donnees: &[u8]) -> R<Vec<ChampLu>> {
    fabrique(fabrique_pdf::formulaire::champs(donnees))
}

/// `verifier` : les ecarts entre l'attestation `donnees` et ces paies.
pub fn verifier(donnees: &[u8], paies: &[Paie]) -> R<Vec<String>> {
    let lues = lire_quantites(&champs(donnees)?)?;
    Ok(ecarts(&lues, paies)?)
}

/// La largeur des cases « Signature de l'employeur » et « Cachet de l'entreprise » du cadre 5 de l'attestation, en
/// points : celles du formulaire de France Travail (relevées sur une vraie attestation, le gabarit de la fictive les
/// reprend : `envois::aer_fictive`). Ce qu'il faut de pixels à une image posée là (`crate::SorteDImage::largeur_imprimee`).
pub const CASE_SIGNATURE: Mesure = mesure!("121");
pub const CASE_CACHET: Mesure = mesure!("161");

/// La signature occupe le haut de la case, sur 80 % de sa largeur.
///
/// Meme parti que pour le certificat Conges Spectacles : un tampon pose en
/// travers, pas une image etiree aux dimensions de la case. `rect` :
/// [x0, y0, x1, y1] en points, l'origine en haut a gauche de la page.
pub fn cadre_signature(rect: [Mesure; 4]) -> [Mesure; 4] {
    let [x0, y0, x1, y1] = rect;
    let largeur = (x1 - x0) * mesure!("0.8");
    let hauteur = (y1 - y0) * mesure!("0.55");
    let quatre = mesure!("4");
    [x0 + quatre, y0 + quatre, x0 + quatre + largeur, y0 + quatre + hauteur]
}

/// Le champ `nom` du formulaire, s'il en a un.
fn champ<'a>(champs: &'a [ChampLu], nom: &str) -> Option<&'a ChampLu> {
    champs.iter().find(|c| c.nom == nom)
}

/// La page et le rectangle du champ `nom`, s'il est sur une page.
fn case(champs: &[ChampLu], nom: &str) -> Option<(usize, [Mesure; 4])> {
    let c = champ(champs, nom)?;
    Some((c.page?, c.rect?))
}

/// Ce que `authentifier` recoit, en dehors du PDF lui-meme.
pub struct Authentification<'a> {
    pub ent: &'a droit::fiche::ChampsEntreprise,
    /// Le jour de la signature : celui du logiciel (Paris), donne par l'appelant.
    pub aujourdhui: Jour,
    /// La signature de la compagnie (PNG, JPEG ou SVG), si elle en a une.
    pub signature: Option<&'a str>,
    /// Les paies du mois, pour la verification. Les omettre, c'est signer sans
    /// regarder -- possible, mais il faut le vouloir.
    pub paies: Option<&'a [Paie]>,
    /// Signer malgre un ecart. Reserve au cas ou l'ecart est explique et
    /// accepte ; il laisse une trace dans le journal de la commande.
    pub forcer: bool,
    /// Le tampon de la compagnie, si elle en a pose un. Sans lui, le cachet est
    /// DESSINE depuis `entreprise.json`.
    pub cachet_fichier: Option<&'a Path>,
}

/// L'attestation, cadre 5 rempli et signee. Rend les octets du PDF.
pub fn authentifier(donnees: &[u8], a: &Authentification) -> R<Vec<u8>> {
    // L'ordre des refus : l'ecart d'abord (il lit le
    // formulaire), puis les cles de la fiche, puis la lecture du formulaire.
    if let Some(paies) = a.paies {
        let ecarts = ecarts(&lire_quantites(&champs(donnees)?)?, paies)?;
        if !ecarts.is_empty() && !a.forcer {
            return Err(Echec::Ecarts(ecarts));
        }
    }

    let cadre = Cadre5::depuis(a.ent, &a.aujourdhui)?;
    // Les champs du cadre 5 que CE formulaire porte, et rien d'autre : la
    // fabrique refuse d'ecrire dans un champ en lecture seule -- ceux de France
    // Travail le sont tous --, et l'apparence de chaque champ est regeneree,
    // pour qu'il se lise pareil dans tous les lecteurs.
    let champs = champs(donnees)?;
    let mut valeurs = BTreeMap::new();
    for (nom, v) in cadre.valeurs() {
        if champ(&champs, nom).is_some() {
            valeurs.insert(nom.to_string(), v);
        }
    }
    let mut images: Vec<ImagePosee> = Vec::new();
    if let Some((page, r)) = case(&champs, CHAMP_SIGNATURE) {
        if let Some(sig) = a.signature.filter(|s| Path::new(s).exists()) {
            // La signature est posee PAR-DESSUS la page, en travers de la case,
            // comme une signature manuscrite. Le champ lui-meme reste vide : on
            // ne tape pas son nom a la place. PNG, JPEG ou SVG.
            images.push(image_fichier(page, cadre_signature(r), Path::new(sig)));
        }
    }
    if let Some((page, rect)) = case(&champs, CHAMP_CACHET) {
        // LE SIEN S'IL EN A UN, LE NOTRE SINON. Le dessin est le defaut et non
        // une obligation : tout ce qu'un cachet porte est deja dans
        // `entreprise.json`, donc une compagnie qui installe le logiciel n'a
        // RIEN a fournir (regle 0). Mais celle qui a deja son tampon le pose
        // dans Configuration, et c'est lui qui part ; qu'elle le retire, et le
        // dessin reprend la main.
        if let Some(tampon) = image(page, rect, a.ent, a.cachet_fichier)? {
            images.push(tampon);
        }
    }
    remplir(donnees, valeurs, images)
}

/// Les champs texte `valeurs` ecrits (apparence regeneree)
/// et les `images` posees, par la fabrique du meme processus. Un texte trop long
/// se reduit, une image qui ne se lit pas s'omet (l'ecran l'a dit avant :
/// `bulletin::identite_lisible`) ; elle refuse un champ inconnu, en lecture
/// seule, ou une page qui n'existe pas.
pub fn remplir(donnees: &[u8], valeurs: BTreeMap<String, String>, images: Vec<ImagePosee>) -> R<Vec<u8>> {
    let remplissage = Remplissage { format: fabrique_pdf::FORMAT, champs: Some(valeurs), images: Some(images) };
    fabrique(fabrique_pdf::formulaire::remplir(donnees, &remplissage))
}

/// Toutes les periodes que l'AER de `cle` pour `periode` doit porter (`ecarts`) : chaque contrat dont l'AER est due ce
/// mois-ci (`due`), mois par mois depuis son debut, chacun lu dans la paie de son mois (`paies_du_mois`).
pub fn periodes_attendues(periode: Mois, cle: &droit::contexte::IdSalarie, paies_du_mois: &mut dyn FnMut(Mois) -> Vec<Paie>) -> socle::echec::R<Vec<Paie>> {
    let de_lui = |p: &Paie| p.salarie.id == *cle;
    let mut out = Vec::new();
    for p in paies_du_mois(periode).into_iter().filter(|p| de_lui(p)) {
        if !due(&p)? {
            continue;
        }
        let numero = numero_de(&p)?.clone();
        let mut m = p.engagement.contrat().debut().mois_civil();
        while m < periode {
            out.extend(paies_du_mois(m).into_iter().filter(|q| de_lui(q) && q.engagement.numero.as_ref() == Some(&numero) && !q.engagement.sans_paie()));
            m = m.suivant();
        }
        if !p.engagement.sans_paie() {
            out.push(p);
        }
    }
    Ok(out)
}

/// Une image (PNG, JPEG ou SVG) a poser dans `rect`, a `cachet::MARGE` du bord.
///
/// C'est la fabrique qui la pose (`fabrique::remplir`) : le plus grand
/// rectangle aux proportions de l'image qui tient dans la case, centre -- un
/// tampon 2:1 pose dans une case presque carree ne sort pas ovale. Un SVG y
/// reste VECTORIEL, net quelle que soit la taille de la case, la ou un PNG
/// agrandi bave. L'attestation sort sans un fichier qui ne se lit pas : l'ecran
/// l'a dit avant (`bulletin::identite_lisible`), et l'alerte part.
fn image_fichier(page: usize, rect: [Mesure; 4], fichier: &Path) -> ImagePosee {
    ImagePosee { page, rect, marge: cachet::MARGE, fichier: Some(fichier.to_path_buf()), svg: None }
}

/// Le cachet a poser dans `rect` de la page `page` : celui de la compagnie
/// s'il est pose, sinon le notre. C'est le SEUL endroit ou l'on choisit entre
/// les deux. Rend l'image telle que la fabrique la prend, ou None s'il n'y a
/// rien a dessiner.
///
/// Le dessin n'est pas un pis-aller : il porte les memes faits, tires de la
/// fiche, et il suit la fiche quand elle change. Un fichier pose l'emporte
/// simplement parce qu'une compagnie qui prend la peine d'apporter son tampon
/// veut le sien.
fn image(page: usize, rect: [Mesure; 4], ent: &droit::fiche::ChampsEntreprise, fichier: Option<&Path>) -> R<Option<ImagePosee>> {
    if let Some(f) = fichier {
        if f.exists() {
            return Ok(Some(image_fichier(page, rect, f)));
        }
    }
    Ok(cachet::svg(ent)?.map(|dessin| ImagePosee { page, rect, marge: cachet::MARGE, fichier: None, svg: Some(dessin) }))
}
