//! LE LECTEUR DES AEM EN PDF. L'attestation d'employeur mensuelle des annexes 8 et 10 que l'employeur remet a
//! l'intermittent pour chaque mois (« les attestations mensuelles nominatives afférentes à chaque salarié intermittent
//! rémunéré au cours du mois écoulé » : Unédic, circulaire 2018-04,
//! `atelier/reference/sources/unedic-circulaire-2018-04-annexes-8-10.txt`, l. 4449-4450) a la mise en page du
//! formulaire d'Unédic, quel que soit le logiciel qui l'edite.
//!
//! ELLE SE LIT PAR SES RUBRIQUES, PAS PAR DES POSITIONS SUR LA PAGE. Une rubrique (« N° SIRET », « Raison sociale »,
//! « Nom de famille », « NIR », « Date d'embauche »...) est une suite de mots sur une meme ligne ; sa valeur est ce qui
//! la suit a droite sur sa ligne, jusqu'a la rubrique suivante. Les cases cochees s'impriment par une marque (`MARQUES`)
//! juste a droite de leur libelle (« Artiste Ñ », « Non cadre Ñ », « AEM INITIALE Ñ »). LES NOMBRES DU MOIS se lisent
//! PAR COLONNE : les heures, les cachets isoles et groupes, les jours sont sous leurs en-tetes, sur deux rangs ; un
//! nombre va a l'en-tete dont il est le plus proche, a l'aplomb. Le brut est le nombre sous « SALAIRES BRUTS ».
//!
//! Ce que l'AEM porte et que l'import reprend :
//! - l'employeur : Siret, code APE, IDCC, raison sociale, code postal et commune, numero d'affiliation a la caisse des
//!   Congés Spectacles (dix chiffres et une lettre, `documents::conges_spectacles::faute_adherent`) ;
//! - le salarie : nom de famille, prenom, NIR et sa cle (verifiee), date de naissance, adresse, emploi, cadre ou non,
//!   artiste ou technicien (« Les salariés intermittents de l'annexe VIII sont les ouvriers et techniciens », l. 783 ;
//!   « Les salariés intermittents de l'annexe X sont les artistes du spectacle », l. 1846 : la case « Technicien » ou
//!   « Ouvrier » est l'annexe 8, la case « Artiste » l'annexe 10 ; la case « Réalisateur » ne dit pas de statut ici) ;
//! - le mois, le numero de l'attestation, le numero d'objet, la date d'embauche et la date de fin du contrat, les
//!   heures, les cachets, les jours travailles et le salaire brut du mois.
//!
//! UNE AEM DIT UN MOIS. Ses nombres et son brut sont ceux du mois de l'attestation (« RÉMUNERATION VERSÉES AU COURS DU
//! MOIS ») ; la periode qu'elle atteste est celle du contrat bornee a ce mois (un contrat « en cours » va jusqu'au
//! dernier jour du mois). C'est une inference, tiree du formulaire lui-meme.
//!
//! RIEN NE SE DEVINE (regle 1) : une AEM complementaire ou rectificative ne se reprend pas (elle corrige une attestation
//! que l'import ne voit pas) ; une AEM sans NIR, sans dates, sans ses colonnes de nombres ou sans brut n'est pas
//! reprise, et le refus dit ce qui manque. UN FORMULAIRE DONT LES LIBELLES NE SE LISENT PAS (polices sans table de
//! caracteres : les mots sortent en « � », ou en caracteres que rien ne dit) ne se lit pas : aucune rubrique n'ancre
//! ses valeurs, et une grille de positions relevee sur un exemplaire serait une position devinee ; l'import le dit et
//! demande la piece du meme mois qui se lit. Une case lue (sa valeur, une colonne du mois, le brut, une case a cocher)
//! qui porte un caractere que rien ne dit ne se lit pas : l'AEM le dit, en nommant la page, la police, le code et la
//! case.

use std::path::Path;

use droit::fiche::{NumeroObjetSpectacle, Statut};
use socle::date::{Jour, Periode};
use socle::echec::{refus, R};
use socle::grandeurs::{Cachets, Heures, Jours};
use socle::mois::Mois;
use socle::piece::{format, EntierDUneZone, Zone};
use fabrique_pdf::mesure;
use crate::releve::Mesure;

use crate::certificat_lu::{date_en_tete, jetons, nir_en_tete, Certificat};
use declarations::identite::{EmployeurLu, IdentiteDeclaree, NaissanceDeclaree};

/// Ce qui marque une case cochee, a droite de son libelle (« Ñ » : la coche d'une police sans table).
const MARQUES: [&str; 5] = ["Ñ", "✔", "✓", "☒", "X"];

/// Ce que dit une AEM qui ne se lit pas.
pub const ILLISIBLE: &str = "cette AEM ne se lit pas : ses libellés s'impriment en signes sans lettres (police sans table de caractères), rien ne dit quelle case porte quelle valeur ; déposez le bulletin ou le certificat Congés Spectacles du même mois";

/// Un mot de la page et sa boite (sa ligne de base si sa police ne dit pas sa hauteur : `hauteur_connue` faux).
#[derive(Clone, Debug)]
struct Mot {
    texte: String,
    x0: Mesure,
    x1: Mesure,
    y0: Mesure,
    y1: Mesure,
    hauteur_connue: bool,
}

impl Mot {
    fn cy(&self) -> Mesure {
        (self.y0 + self.y1) * mesure!("0.5")
    }
    fn cx(&self) -> Mesure {
        (self.x0 + self.x1) * mesure!("0.5")
    }
}

/// Une rubrique trouvee : les mots qui la font (rangs dans la page) et sa boite.
#[derive(Clone, Debug)]
struct Rubrique {
    cle: &'static str,
    mots: Vec<usize>,
    x0: Mesure,
    x1: Mesure,
    y0: Mesure,
    y1: Mesure,
    /// Chacun de ses mots a sa hauteur : sa ligne se borne par elle.
    hauteur_connue: bool,
}

impl Rubrique {
    fn cy(&self) -> Mesure {
        (self.y0 + self.y1) * mesure!("0.5")
    }
}

/// Les rubriques du formulaire : (cle, jetons). Les plus longues d'abord : « N° d'affiliation à la caisse » n'est pas
/// « N° d'affiliation ». Celles qui ne se lisent pas ici bornent la valeur de leur voisine de ligne.
const RUBRIQUES: [(&str, &str); 37] = [
    ("fin", "date de fin du contrat de travail"),
    ("adherent", "n d affiliation a la caisse"),
    ("licence", "licence de spectacle n"),
    ("prestation", "4 prestation de travail"),
    ("authentification", "5 authentification"),
    ("idcc_prestation", "si different n idcc"),
    ("embauche", "date d embauche"),
    ("naissance", "date de naissance"),
    ("attestation_initiale", "n de l attestation initiale"),
    ("organisateur", "organisateur occasionnel"),
    ("ape", "code ape naf"),
    ("affiliation", "n d affiliation"),
    ("attestation", "attestation n"),
    ("nom", "nom de famille"),
    ("usage", "nom d usage"),
    ("emploi", "emploi occupe"),
    ("objet", "numero objet"),
    ("en_cours", "contrat en cours"),
    ("raison", "raison sociale"),
    ("code_postal", "code postal"),
    ("employeur", "2 employeur"),
    ("salarie", "3 salarie"),
    ("siret", "n siret"),
    ("idcc", "n idcc"),
    ("brut", "salaires bruts"),
    ("retraite", "regime de"),
    ("motif", "motif de"),
    ("prenom", "prenom"),
    ("nir", "nir"),
    ("adresse", "adresse"),
    ("commune", "commune"),
    ("telephone", "telephone"),
    ("courriel", "courriel"),
    ("mois", "mois"),
    ("sinon", "sinon"),
    ("cadre", "cadre"),
    ("heures", "heures"),
];

/// Les en-tetes des colonnes de nombres du mois.
const COLONNES: [(&str, &str); 4] = [("heures", "heures"), ("isoles", "isoles"), ("groupes", "groupes"), ("jours", "jours")];

/// Deux mots sont sur la meme ligne quand leurs milieux verticaux sont a moins de cela.
const LIGNE: Mesure = mesure!("3.5");

/// Ce qu'une AEM en PDF dit, page par page.
#[derive(Clone, Debug, PartialEq)]
pub struct Aem {
    pub page: usize,
    /// Le mois de l'attestation.
    pub mois: Option<Mois>,
    pub numero: Option<String>,
    /// La raison sociale et le SIRET.
    pub employeur: EmployeurLu,
    pub ape: Option<String>,
    pub idcc: Option<droit::fiche::Idcc>,
    pub employeur_code_postal: Option<String>,
    pub employeur_commune: Option<String>,
    /// Le numero d'adherent a la caisse des Congés Spectacles, ecrit comme la fiche le garde.
    pub adherent: Option<String>,
    /// Le nom, les prenoms, la date de naissance et le NIR imprimes, sans sa cle ; aucun NIR hors de sa forme
    /// (`droit::fiche::Nir::d_une_piece`).
    pub identite: IdentiteDeclaree,
    pub cle_nir: Option<droit::fiche::CleNir>,
    pub nom_usage: Option<String>,
    pub rue: Option<String>,
    pub code_postal: Option<String>,
    pub commune: Option<String>,
    pub emploi: Option<String>,
    /// Le numero d'objet imprime ; aucun hors de sa forme (`NumeroObjetSpectacle::d_une_piece`).
    pub numero_objet: Option<NumeroObjetSpectacle>,
    pub cadre: Option<bool>,
    /// Artiste (annexe 10) ou technicien (annexe 8).
    pub statut: Option<Statut>,
    /// La date d'embauche et la date de fin du contrat, telles qu'imprimees.
    pub embauche: Option<Jour>,
    pub fin_contrat: Option<Jour>,
    pub en_cours: bool,
    /// La periode que l'AEM atteste, lue avec elle (`periode_attestee`) ; aucune quand ses dates ne la disent pas.
    pub periode: Option<Periode>,
    pub heures: Option<Heures>,
    pub cachets_isoles: Option<Cachets>,
    pub cachets_groupes: Option<Cachets>,
    pub jours: Option<Jours>,
    pub brut: Option<socle::grandeurs::Montant>,
    /// Complementaire ou rectificative quand la case est cochee.
    pub corrige: Option<NatureDUneAem>,
    /// Le formulaire qu'elle est : tous attestent au meme rang.
    pub formulaire: Formulaire,
    /// Ce que la page dit d'elle-meme qui ne tient pas (une cle de NIR fausse, un nombre hors colonne).
    pub faute: Option<String>,
}

/// LE FORMULAIRE QUI ATTESTE UN EMPLOI D'INTERMITTENT : l'AEM ; l'AER Cinéma Spectacle de France Travail (`periodes_d_aer`) ;
/// le feuillet du GUSO (`feuillet_guso`), la « déclaration unique et simplifiée » d'un employeur occasionnel, que l'emploi
/// n'atteste par aucune autre piece (C. trav. L. 7122-24).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formulaire {
    Aem,
    Aer,
    Guso,
}

impl Formulaire {
    /// Son nom, dans une phrase du compte rendu.
    pub fn nom(self) -> &'static str {
        match self {
            Formulaire::Aem => "AEM",
            Formulaire::Aer => "AER Cinéma Spectacle",
            Formulaire::Guso => "Feuillet GUSO",
        }
    }
}

/// CE QUI MANQUE A UNE AEM LUE POUR ATTESTER UN CONTRAT (`Aem::ce_qui_manque`) : elle en corrige une autre ; ce qu'elle
/// dit d'elle-meme ne tient pas (la faute, en une phrase) ; ou ses cases qui ne se lisent pas.
#[derive(Clone, Debug)]
pub enum ManqueDUneAem {
    Corrige(NatureDUneAem),
    Faute(String),
    Cases(Vec<CaseDUneAem>),
}

/// UNE CASE D'UNE AEM QUI NE SE LIT PAS : le numero de securite sociale, le mois, les dates du contrat, ses heures,
/// cachets et jours, son salaire brut, ou, tout le reste lu, une periode dans le mois de l'attestation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseDUneAem {
    Nir,
    Mois,
    Dates,
    Compteurs,
    Brut,
    Periode,
}

/// CE QU'EST UNE AEM QUI CORRIGE : complementaire (sa case cochee), ou rectificative (« positive » ou « negative »).
///
/// Nature d'une AEM qui corrige : complémentaire ou rectificative (sa case cochée) ; une telle AEM ne se reprend pas
/// seule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NatureDUneAem {
    Complementaire,
    Rectificative,
}

impl NatureDUneAem {
    /// Son mot, dans la phrase qui la refuse.
    pub fn en_mots(self) -> &'static str {
        match self {
            NatureDUneAem::Complementaire => "complémentaire",
            NatureDUneAem::Rectificative => "rectificative",
        }
    }
}

/// La periode qu'une AEM atteste, lue avec elle : le contrat imprime (son embauche, sa fin, ou « en cours » jusqu'au mois)
/// borne au mois de l'attestation. Un contrat qui ne finit pas apres son embauche n'en atteste aucune (`Aem::manque` le
/// dit).
fn periode_attestee(mois: Option<Mois>, embauche: Option<Jour>, fin_contrat: Option<Jour>, en_cours: bool) -> Option<Periode> {
    let mois = mois?;
    let fin = match (fin_contrat, en_cours) {
        (Some(f), _) => f,
        (None, true) => mois.dernier_jour(),
        (None, false) => return None,
    };
    Periode::du_au(embauche?, fin).ok()?.croise(&Periode::du_mois(mois))
}

impl Aem {

    /// Les cachets du mois : isoles et groupes.
    pub fn cachets(&self) -> Cachets {
        self.cachets_isoles.into_iter().chain(self.cachets_groupes).sum()
    }

    /// Ce qui manque pour que l'AEM atteste un contrat ; `None` : rien.
    pub fn ce_qui_manque(&self) -> Option<ManqueDUneAem> {
        if let Some(c) = self.corrige {
            return Some(ManqueDUneAem::Corrige(c));
        }
        if let Some(f) = &self.faute {
            return Some(ManqueDUneAem::Faute(f.clone()));
        }
        let mut m: Vec<CaseDUneAem> = Vec::new();
        if self.identite.nir.is_none() {
            m.push(CaseDUneAem::Nir);
        }
        // Un feuillet du GUSO n'imprime pas de mois : il se lit de la fin du contrat (`feuillet_guso`).
        if self.mois.is_none() && self.formulaire != Formulaire::Guso {
            m.push(CaseDUneAem::Mois);
        }
        if self.embauche.is_none() || (self.fin_contrat.is_none() && !self.en_cours) {
            m.push(CaseDUneAem::Dates);
        }
        if self.heures.is_none() && self.cachets_isoles.is_none() && self.cachets_groupes.is_none() && self.jours.is_none() {
            m.push(CaseDUneAem::Compteurs);
        }
        if self.brut.is_none() {
            m.push(CaseDUneAem::Brut);
        }
        if m.is_empty() && self.periode.is_none() {
            m.push(CaseDUneAem::Periode);
        }
        (!m.is_empty()).then_some(ManqueDUneAem::Cases(m))
    }

    /// Ce qui manque, en une phrase (`ce_qui_manque`) ; `None` : rien.
    pub fn manque(&self) -> Option<String> {
        Some(match self.ce_qui_manque()? {
            ManqueDUneAem::Corrige(c) => {
                format!("AEM {} : elle corrige une attestation initiale que l'import ne lit pas, elle ne se reprend pas seule ; déposez le bulletin du même mois", c.en_mots())
            }
            ManqueDUneAem::Faute(f) => format!("{} : {}", self.formulaire.nom(), f),
            ManqueDUneAem::Cases(m) => {
                let dits: Vec<&str> = m
                    .iter()
                    .map(|c| match c {
                        CaseDUneAem::Nir => "le NIR",
                        CaseDUneAem::Mois => "le mois",
                        CaseDUneAem::Dates => "les dates du contrat",
                        CaseDUneAem::Compteurs => "les heures, cachets et jours",
                        CaseDUneAem::Brut => "le salaire brut",
                        CaseDUneAem::Periode => "une période dans le mois de l'attestation",
                    })
                    .collect();
                format!("{} dont {} ne se lit pas", self.formulaire.nom(), dits.join(", "))
            }
        })
    }

    /// Ce que l'AEM dit en commun avec un certificat d'emploi : l'employeur, le salarie, le contrat du mois.
    pub fn commun(&self) -> Certificat {
        let periode = self.periode;
        let mut adresse: Vec<String> = self.rue.iter().cloned().collect();
        if let (Some(cp), Some(c)) = (&self.code_postal, &self.commune) {
            adresse.push(format!("{} {}", cp, c));
        }
        Certificat {
            page: self.page,
            employeur: self.employeur.clone(),
            compte: self.adherent.clone(),
            numero: self.numero.clone(),
            identite: self.identite.clone(),
            cle_nir: self.cle_nir.clone(),
            nom_usage: self.nom_usage.clone(),
            pseudonyme: None,
            nom_complet: match (&self.identite.prenoms, &self.identite.nom) {
                (Some(p), Some(n)) => Some(format!("{} {}", p, n)),
                _ => None,
            },
            adresse,
            emploi: self.emploi.clone(),
            cadre: self.cadre,
            periode,
            nombre: None,
            base_conge: None,
            brut: self.brut,
            signe_le: None,
        }
    }
}

/// Une page d'AEM : lue, refusee (et ce qui s'en est lu), ou la notice du formulaire.
#[derive(Clone, Debug)]
pub enum Lecture {
    Lue(Aem),
    Refusee { sort: crate::reponse::Sort, raison: String, partiel: Option<Aem> },
    Notice,
}

impl Lecture {
    /// La piece lue `a`, ou refusee avec ce qui lui manque (`Aem::manque`).
    fn de(a: Aem) -> Lecture {
        match a.manque() {
            Some(raison) => Lecture::Refusee { sort: crate::reponse::Sort::Incomplet, raison, partiel: Some(a) },
            None => Lecture::Lue(a),
        }
    }
}

#[derive(Clone, Debug)]
pub struct PageAem {
    pub page: usize,
    pub lecture: Lecture,
}

/// Les pages du PDF qui sont des AEM (ou leur notice), lues. Les autres pages n'y sont pas.
pub fn lire(chemin: &Path) -> R<Vec<PageAem>> {
    let r = crate::releve::du_pdf(chemin).map_err(crate::releve::Refus::en_echec)?;
    let pages: Vec<Vec<Mot>> = r.releve.pages.iter().map(mots_de).collect();
    let inconnus: Vec<Vec<Inconnu>> = r.releve.pages.iter().map(|p| p.inconnus.iter().map(Inconnu::de).collect()).collect();
    let notices: Vec<bool> = pages.iter().map(|m| est_notice(m)).collect();
    let mut out = Vec::new();
    for (i, mots) in pages.iter().enumerate() {
        let page = i + 1;
        if notices[i] {
            out.push(PageAem { page, lecture: Lecture::Notice });
        } else if notices.iter().any(|n| *n) && illisible(mots, &inconnus[i]) {
            out.push(PageAem { page, lecture: Lecture::Refusee { sort: crate::reponse::Sort::SansTexte, raison: ILLISIBLE.into(), partiel: None } });
        } else if let Some(a) = lire_page(mots, &inconnus[i], page) {
            out.push(PageAem { page, lecture: Lecture::de(a) });
        }
    }
    Ok(out)
}

/// UN FORMULAIRE A CASES (AcroForm) QUI ATTESTE DES EMPLOIS : l'AER Cinéma Spectacle ou le feuillet du GUSO, lu par ses
/// cases ; `None` : ce PDF n'est ni l'un ni l'autre. Un formulaire que la fabrique ne lit pas se refuse, avec sa raison.
pub fn lire_un_formulaire(octets: &[u8]) -> R<Option<(Formulaire, Vec<PageAem>)>> {
    let champs = match documents::aer::champs(octets) {
        Ok(c) => c,
        Err(documents::aer::Echec::Fabrique(e) | documents::aer::Echec::Autre(e)) => return Err(e),
        Err(documents::aer::Echec::Ecarts(l)) => return Err(refus(l.join(" ; "))),
    };
    Ok(match periodes_d_aer(&champs)? {
        Some(periodes) => Some((Formulaire::Aer, periodes)),
        None => feuillet_guso(&champs).map(|p| (Formulaire::Guso, vec![p])),
    })
}

/// LES NUMEROS QU'UN FORMULAIRE IMPRIME : le SIRET, le NIR et sa cle, l'IDCC. Celui qui n'a pas sa forme se dit (`faute`), et
/// la page se refuse (`Aem::manque`).
struct Numeros {
    siret: Option<droit::fiche::Siret>,
    nir: Option<droit::fiche::Nir>,
    cle: Option<droit::fiche::CleNir>,
    idcc: Option<droit::fiche::Idcc>,
    faute: Option<String>,
}

impl Numeros {
    /// `nir` : le numero, suivi de sa cle quand elle s'imprime. La cle se garde quand c'est celle du NIR
    /// (`CleNir::du_nir`), comme sur une AEM (`lire_page`).
    fn lus(siret: Option<String>, nir: Option<String>, idcc: Option<String>) -> Numeros {
        let mut fautes: Vec<String> = Vec::new();
        let siret = match siret.map(|s| droit::fiche::Siret::lire(&s)).transpose() {
            Ok(s) => s,
            Err(e) => {
                fautes.push(e.phrase);
                None
            }
        };
        let nir = nir.map(|n| n.replace(' ', ""));
        // Le NIR imprime, coupe en treize caracteres et sa cle (`Nir::et_sa_cle`) ; d'une autre longueur, aucun.
        let coupe = nir.as_deref().and_then(droit::fiche::Nir::et_sa_cle);
        // Un NIR hors de sa forme se dit (sans lui, la piece manque de son NIR) ; sa cle ne se compare alors a rien.
        let nir_lu = match coupe.map(|(n, _)| droit::fiche::Nir::d_une_piece(n)) {
            Some(Ok(n)) => Some(n),
            Some(Err(e)) => {
                fautes.push(e.phrase);
                None
            }
            None => None,
        };
        let cle = match coupe.and_then(|(_, k)| k).map(droit::fiche::CleNir::lire).transpose() {
            Ok(Some(k)) => match nir_lu.as_ref().map(droit::fiche::CleNir::du_nir) {
                Some(Some(c)) if c == k => Some(c),
                Some(Some(_)) => {
                    fautes.push("la clé du NIR imprimé ne correspond pas à son numéro".to_string());
                    None
                }
                Some(None) => {
                    fautes.push("le NIR imprimé n'a pas la forme d'un numéro de sécurité sociale".to_string());
                    None
                }
                None => None,
            },
            Ok(None) => None,
            Err(e) => {
                fautes.push(e.phrase);
                None
            }
        };
        let idcc = match idcc.map(|i| droit::fiche::Idcc::lire(&i)).transpose() {
            Ok(i) => i,
            Err(e) => {
                fautes.push(e.phrase);
                None
            }
        };
        Numeros { siret, nir: nir_lu, cle, idcc, faute: (!fautes.is_empty()).then(|| fautes.join(" ; ")) }
    }
}

/// L'AER CINEMA SPECTACLE, le formulaire que France Travail edite depuis la DSN (retour de nature 46, rangé par
/// `routes::documents::ranger_aer`), se lit PAR SES CHAMPS (`documents::aer::champs`), aux noms que porte le
/// formulaire (`envois::aer_fictive`, en tete) : l'employeur (`EMP_*`, `ENSEIGNE`), le salarie (`SALARIE_*`), l'emploi
/// (`CON_LIB_EMPLOI`), et au cadre 4, par colonne `nn`, une periode d'emploi dans un mois (`SAL_DT_DEB_nn`,
/// `SAL_DT_FIN_nn`, `SAL_NB_HEURES_nn`, `SAL_NB_CACHET_nn`, `SAL_MONTANT_nn`) et son contrat (`CON_NUMERO_nn`,
/// `CON_OBJET_nn`, dans la colonne de sa premiere periode). Chaque colonne atteste ce qu'une AEM du meme mois
/// attesterait : elle se lit en `Aem`, et prend le meme chemin (le registre des contrats attestes, le bulletin qui
/// l'emporte). `None` : ce PDF n'est pas une AER Cinéma Spectacle (un autre formulaire, l'AER du regime general
/// comprise, n'a pas ces champs).
///
/// Le cadre 4 se lit par le lecteur des cases de l'AER (`documents::aer::lire_quantites`) : une date qui n'existe pas,
/// un numero de contrat hors de la norme ou une quantite qui n'est pas un nombre refusent l'attestation, en se nommant.
/// Une case vide ne dit rien : l'AEM qu'elle fait dit alors ce qui lui manque (`Aem::manque`).
fn periodes_d_aer(champs: &[fabrique_pdf::formulaire::ChampLu]) -> R<Option<Vec<PageAem>>> {
    let champ = |nom: &str| champs.iter().find(|c| c.nom == nom);
    let v = |nom: &str| champ(nom).and_then(|c| c.valeur.texte()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    if champ("SALARIE_NIR").is_none() || champ("SAL_DT_DEB_01").is_none() {
        return Ok(None);
    }
    // La date de naissance, imprimee case a case : l'annee, le mois, puis le jour dans ce mois.
    let annee = v("SALARIE_DT_NAISSANCE_A").and_then(|t| Zone::lue(&t, format::AnneeEnChiffres).valeur()).and_then(Result::ok);
    let mois = v("SALARIE_DT_NAISSANCE_M").and_then(|t| Zone::lue(&t, format::MoisEnChiffres).valeur());
    let naissance = annee.zip(mois).and_then(|(a, m)| v("SALARIE_DT_NAISSANCE_J").and_then(|t| Zone::lue(&t, format::JourDuMois(a.mois(m))).valeur()));
    let Numeros { siret, nir, cle, idcc, faute } = Numeros::lus(v("EMP_SIRET"), v("SALARIE_NIR"), v("EMP_IDCC"));
    let mut out = Vec::new();
    // Les colonnes du cadre 4, par le lecteur des cases de l'AER (`documents::aer::lire_quantites`), le meme qui la
    // verifie avant de la signer.
    for colonne in documents::aer::lire_quantites(champs)? {
        let (Some(debut), Some(fin)) = (colonne.debut, colonne.fin) else { continue };
        let page = colonne.page.ok_or_else(|| socle::refus!("une période de l'AER, du {} au {}, n'est sur aucune page", debut.jj_mm_aaaa(), fin.jj_mm_aaaa()))?;
        let a = Aem {
            page,
            mois: Some(debut.mois_civil()),
            numero: None,
            employeur: EmployeurLu { raison_sociale: v("ENSEIGNE"), siret: siret.clone() },
            ape: v("EMP_APE"),
            idcc: idcc.clone(),
            employeur_code_postal: v("ADR_EMP_CP"),
            employeur_commune: v("ADR_EMP_LOCALITE"),
            adherent: None,
            cle_nir: cle.clone(),
            identite: IdentiteDeclaree {
                nom: v("SALARIE_NOM_FAMILLE"),
                prenoms: v("SALARIE_PRENOMS"),
                naissance: naissance.map(NaissanceDeclaree::du_jour),
                nir: nir.clone(),
                ntt: None,
            },
            nom_usage: None,
            rue: v("SALARIE_ADRESSE"),
            code_postal: v("SALARIE_CP"),
            commune: v("SALARIE_ADR_LOCALITE"),
            emploi: v("CON_LIB_EMPLOI"),
            numero_objet: colonne.objet,
            cadre: None,
            statut: None,
            embauche: Some(debut),
            fin_contrat: Some(fin),
            en_cours: false,
            periode: periode_attestee(Some(debut.mois_civil()), Some(debut), Some(fin), false),
            heures: colonne.heures,
            cachets_isoles: colonne.cachets,
            cachets_groupes: None,
            jours: colonne.jours,
            brut: colonne.brut,
            corrige: None,
            formulaire: Formulaire::Aer,
            faute: faute.clone(),
        };
        out.push(PageAem { page, lecture: Lecture::de(a) });
    }
    Ok(Some(out))
}

/// LE FEUILLET DU GUSO, la « déclaration unique et simplifiée des cotisations sociales et contrat de travail » de l'imprime
/// DAJ 4117, se lit PAR SES CASES, que le formulaire nomme lui-meme (l'infobulle de chacune) : « SIRET » (`CDSRT`), « base
/// NIR salarié » et sa clef (`ISNIR_S_B`, `ISNIR_S_C`), « date de début de période » (`DDPEL`), « nombre de cachets »
/// (`PSCFE`), « nombre de jours travaillés » (`PJNOUT`), « nombre d'heures effectuées » d'un artiste ou d'un technicien
/// (`PSHAR_A`, `PSHAR_T`), « salaire brut avant abattement » (`QMBRG_ENT`, `QMBRG_DEC`)... Relevé le 26/12/2026 sur un vrai
/// feuillet, garde dans le depot prive (`reference-privee/`, une piece reelle : regle 9). Ses quatre exemplaires portent les
/// memes cases : il se lit une fois.
///
/// Un feuillet declare un contrat entier, ses dates comprises (il peut finir le mois d'apres) : sa periode est celle du
/// contrat, comme celle d'un certificat. `None` : ce PDF n'est pas un feuillet du GUSO.
fn feuillet_guso(champs: &[fabrique_pdf::formulaire::ChampLu]) -> Option<PageAem> {
    let champ = |nom: &str| champs.iter().find(|c| c.nom == nom);
    let (debut_dit, brut_dit) = (champ("DDPEL")?, champ("QMBRG_ENT")?);
    let v = |nom: &str| champ(nom).and_then(|c| c.valeur.texte()).and_then(sans_peigne);
    let chiffres = |nom: &str| v(nom).map(|t| t.chars().filter(|c| !c.is_whitespace()).collect::<String>()).filter(|t| !t.is_empty());
    // Une case a cocher vaut « O » (cochee) ou « N ».
    let cochee = |nom: &str| v(nom).as_deref() == Some("O");
    let nir = chiffres("ISNIR_S_B").map(|n| format!("{}{}", n, chiffres("ISNIR_S_C").into_iter().collect::<String>()));
    let Numeros { siret, nir, cle, idcc, faute } = Numeros::lus(chiffres("CDSRT"), nir, chiffres("NSCOC"));
    let mut fautes: Vec<String> = faute.into_iter().collect();
    let naissance = chiffres("DDNAI").and_then(|t| Zone::lue(&t, format::Jjmmaaaa).valeur());
    let (debut, fin) = (jour_du_feuillet(chiffres("DDPEL")), jour_du_feuillet(chiffres("DFPEL")));
    let periode = debut.zip(fin).and_then(|(d, f)| Periode::du_au(d, f).ok());
    // Un nombre qui ne se lit pas se dit ; une case vide ne dit rien.
    fn nombre<G: socle::grandeurs::Grandeur>(ecrit: Option<String>, quoi: &str, fautes: &mut Vec<String>) -> Option<G> {
        let lu = socle::grandeurs::lu::texte(&ecrit?);
        if lu.is_none() {
            fautes.push(format!("{} ne se lit pas", quoi));
        }
        lu
    }
    let mut heures: Option<Heures> = None;
    for h in ["PSHAR_A", "PSHAR_T"] {
        if let Some(n) = nombre::<Heures>(chiffres(h), "le nombre d'heures", &mut fautes) {
            heures = Some(heures.into_iter().chain([n]).sum());
        }
    }
    let cachets = nombre(chiffres("PSCFE"), "le nombre de cachets", &mut fautes);
    let jours = nombre(chiffres("PJNOUT"), "le nombre de jours", &mut fautes);
    let brut = chiffres("QMBRG_ENT").map(|e| match chiffres("QMBRG_DEC") {
        Some(d) => format!("{}.{}", e, d),
        None => e,
    });
    let brut = nombre(brut, "le salaire brut", &mut fautes);
    let page = debut_dit.page.or(brut_dit.page)?;
    let a = Aem {
        page,
        mois: fin.map(|f| f.mois_civil()),
        numero: chiffres("NIFEU"),
        employeur: EmployeurLu { raison_sociale: v("LNRS1").or_else(|| v("nomComplet")), siret },
        ape: chiffres("CDAPE"),
        idcc,
        employeur_code_postal: chiffres("AOPOS"),
        employeur_commune: v("ADBDIS"),
        adherent: None,
        cle_nir: cle,
        identite: IdentiteDeclaree { nom: v("LNIND1_S"), prenoms: v("LNPIN_S"), naissance: naissance.map(NaissanceDeclaree::du_jour), nir, ntt: None },
        nom_usage: v("LNIND2_S"),
        rue: {
            let voie: Vec<String> = ["AHNRU_S", "CXVOI_S", "AVRUE_S"].into_iter().filter_map(v).collect();
            (!voie.is_empty()).then(|| voie.join(" "))
        },
        code_postal: chiffres("AOPOS_S"),
        commune: v("ADBDIS_S"),
        emploi: v("CSNLC6"),
        numero_objet: documents::aer::objet_de_la_piece(chiffres("LZOBJ").as_deref()),
        cadre: None,
        statut: match (cochee("CSQCG_A"), cochee("CSQCG_T")) {
            (true, false) => Some(Statut::Artiste),
            (false, true) => Some(Statut::Technicien),
            (true, true) | (false, false) => None,
        },
        embauche: debut,
        fin_contrat: fin,
        en_cours: false,
        periode,
        heures,
        cachets_isoles: cachets,
        cachets_groupes: None,
        jours,
        brut,
        corrige: None,
        formulaire: Formulaire::Guso,
        faute: (!fautes.is_empty()).then(|| fautes.join(" ; ")),
    };
    Some(PageAem { page, lecture: Lecture::de(a) })
}

/// UN JOUR DU FEUILLET, « 11 12 14 » : l'annee y a deux chiffres, du siecle du GUSO (cree en 1999). INFERENCE : 14 est 2014.
fn jour_du_feuillet(chiffres: Option<String>) -> Option<Jour> {
    let t = chiffres.filter(|t| t.is_ascii())?;
    let entier = match t.len() {
        6 => format!("{}20{}", &t[..4], &t[4..]),
        _ => t,
    };
    Zone::lue(&entier, format::Jjmmaaaa).valeur()
}

/// UN TEXTE ECRIT UNE LETTRE PAR CASE (« D E   G E R G O V I E ») : ses lettres, sans les blancs qui les separent
/// (« DE GERGOVIE ») ; un texte ordinaire, tel quel. Vide : rien.
fn sans_peigne(t: &str) -> Option<String> {
    let cs: Vec<char> = t.chars().collect();
    let peigne = cs.len() > 2 && cs.iter().skip(1).step_by(2).all(|c| c.is_whitespace());
    let t: String = if peigne { cs.into_iter().step_by(2).collect() } else { t.to_string() };
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    (!t.is_empty()).then_some(t)
}

fn mots_de(p: &crate::releve::PageRelevee) -> Vec<Mot> {
    let mut mots = Vec::new();
    for m in &p.mots {
        let texte = m.texte.trim().to_string();
        if texte.is_empty() {
            continue;
        }
        let [x0, y0, x1, y1] = m.rect.connue();
        mots.push(Mot { texte, x0, y0, x1, y1, hauteur_connue: m.rect.boite().is_some() });
    }
    mots
}

/// Les jetons de la page, a la suite (dans l'ordre de lecture), pour reconnaitre ce qu'elle est.
fn texte_en_jetons(mots: &[Mot]) -> String {
    let mut m: Vec<&Mot> = mots.iter().collect();
    m.sort_by(|a, b| a.y0.cmp(&b.y0).then(a.x0.cmp(&b.x0)));
    format!(" {} ", m.iter().flat_map(|w| jetons(&w.texte)).collect::<Vec<_>>().join(" "))
}

/// La notice du formulaire (« RAPPEL DES OBLIGATIONS DU SALARIE », « l'attestation mensuelle ») : rien a reprendre.
fn est_notice(mots: &[Mot]) -> bool {
    let t = texte_en_jetons(mots);
    t.contains(" rappel des obligations du salarie ") && t.contains(" attestation mensuelle ")
}

/// Une page dont la moitie des mots au moins sortent en signes sans lettres (U+FFFD, ou un caractere que rien ne dit,
/// qui borne un mot : chacun compte pour un).
fn illisible(mots: &[Mot], inconnus: &[Inconnu]) -> bool {
    let sans_lettres = mots.iter().filter(|m| m.texte.contains('\u{FFFD}')).count() + inconnus.len();
    sans_lettres > 0 && sans_lettres * 2 >= mots.len() + inconnus.len()
}

/// Un caractere que rien ne dit, et sa boite.
struct Inconnu {
    releve: crate::releve::InconnuReleve,
    x0: Mesure,
    x1: Mesure,
    y0: Mesure,
    y1: Mesure,
}

impl Inconnu {
    fn de(u: &crate::releve::InconnuReleve) -> Inconnu {
        let [x0, y0, x1, y1] = u.rect.connue();
        Inconnu { releve: u.clone(), x0, x1, y0, y1 }
    }
    fn cy(&self) -> Mesure {
        (self.y0 + self.y1) * mesure!("0.5")
    }
    fn cx(&self) -> Mesure {
        (self.x0 + self.x1) * mesure!("0.5")
    }
}

/// Les mots sur la ligne de `m`, a sa droite, de gauche a droite (lui compris).
fn ligne_depuis(mots: &[Mot], m: usize) -> Vec<usize> {
    let cy = mots[m].cy();
    let mut v: Vec<usize> = (0..mots.len()).filter(|&k| (mots[k].cy() - cy).abs() <= LIGNE && mots[k].x0 >= mots[m].x0).collect();
    v.sort_by(|a, b| mots[*a].x0.cmp(&mots[*b].x0));
    v
}

/// Les rubriques de la page. Un mot ne sert qu'a une rubrique ; les plus longues se cherchent d'abord.
fn rubriques(mots: &[Mot]) -> Vec<Rubrique> {
    let mut prises = vec![false; mots.len()];
    let mut out: Vec<Rubrique> = Vec::new();
    let mut ordre: Vec<usize> = (0..mots.len()).collect();
    ordre.sort_by(|a, b| mots[*a].y0.cmp(&mots[*b].y0).then(mots[*a].x0.cmp(&mots[*b].x0)));
    for (cle, phrase) in RUBRIQUES {
        let p: Vec<&str> = phrase.split(' ').collect();
        for &m in &ordre {
            if prises[m] || jetons(&mots[m].texte).first().map(String::as_str) != Some(p[0]) {
                continue;
            }
            // Les jetons de la ligne, chacun avec son mot ; la rubrique commence au premier jeton du mot.
            let ligne = ligne_depuis(mots, m);
            let js: Vec<(String, usize)> = ligne.iter().flat_map(|&k| jetons(&mots[k].texte).into_iter().map(move |j| (j, k))).collect();
            if js.len() < p.len() || !p.iter().enumerate().all(|(i, x)| js[i].0 == *x) {
                continue;
            }
            let mut faits: Vec<usize> = js[..p.len()].iter().map(|j| j.1).collect();
            faits.dedup();
            // Les mots d'une rubrique se suivent (pas de valeur entre eux), et ne finissent pas au milieu d'un mot.
            let fin_dans_le_mot = js.get(p.len()).is_some_and(|j| j.1 == *faits.last().unwrap());
            let serres = faits.windows(2).all(|w| mots[w[1]].x0 - mots[w[0]].x1 < mesure!("15"));
            if fin_dans_le_mot || !serres || faits.iter().any(|k| prises[*k]) {
                continue;
            }
            for k in &faits {
                prises[*k] = true;
            }
            let b = |f: fn(&Mot) -> Mesure, min: bool| faits.iter().map(|k| f(&mots[*k])).fold(if min { Mesure::MAX } else { Mesure::MIN }, |a, x| if min { a.min(x) } else { a.max(x) });
            out.push(Rubrique { cle, x0: b(|w| w.x0, true), x1: b(|w| w.x1, false), y0: b(|w| w.y0, true), y1: b(|w| w.y1, false), hauteur_connue: faits.iter().all(|k| mots[*k].hauteur_connue), mots: faits });
        }
    }
    out
}

/// La page : `None` si ce n'est pas une AEM (son titre, les annexes 8 et 10, ses rubriques de contrat).
fn lire_page(mots: &[Mot], inconnus: &[Inconnu], page: usize) -> Option<Aem> {
    let t = texte_en_jetons(mots);
    let titre = t.contains(" attestation aem ") || t.contains(" attestation d employeur mensuelle ") || t.contains(" attestation employeur mensuelle ");
    let annexes = t.contains(" annexes 8 et 10 ") || t.contains(" annexes viii et x ");
    if !titre || !annexes || !t.contains(" salaires bruts ") || !t.contains(" date d embauche ") {
        return None;
    }
    let rs = rubriques(mots);
    let pris: std::collections::HashSet<usize> = rs.iter().flat_map(|r| r.mots.iter().copied()).collect();
    let marques: Vec<usize> = (0..mots.len()).filter(|&k| MARQUES.contains(&mots[k].texte.as_str())).collect();
    // Les sections du formulaire, par leur titre : 2 EMPLOYEUR, 3 SALARIE, 4 PRESTATION DE TRAVAIL, 5 AUTHENTIFICATION.
    let haut_de = |cle: &str| rs.iter().find(|r| r.cle == cle).map(|r| r.y0);
    let bornes = [haut_de("employeur"), haut_de("salarie"), haut_de("prestation"), haut_de("authentification")];
    let section = |y: Mesure| -> usize { bornes.iter().filter(|b| b.is_some_and(|b| y >= b - mesure!("1"))).count() };

    // Le premier caractere que rien ne dit d'une case lue : la case ne se lit pas, l'AEM le dit (ISO 32000-1, 9.10.2).
    // Une case dont la rubrique n'a pas de hauteur (sa police ne la dit pas) ne se lit pas non plus : sa ligne se borne
    // par cette hauteur.
    let inconnu: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
    let noter_phrase = |phrase: String| {
        let mut i = inconnu.borrow_mut();
        if i.is_none() {
            *i = Some(phrase);
        }
    };
    let noter = |u: &Inconnu, case: &str| noter_phrase(u.releve.phrase(page, case));
    // La valeur d'une rubrique : les mots a sa droite, sur sa ligne, jusqu'a la rubrique suivante de la ligne.
    let valeur_de = |r: &Rubrique| -> Vec<String> {
        if !r.hauteur_connue {
            noter_phrase(format!(
                "page {} : la case « {} » est écrite dans une police qui ne dit pas la hauteur de ses glyphes (ni son programme, ni ses métriques, ni son descripteur : ISO 32000-1, table 122) : sa ligne ne se borne pas",
                page, r.cle
            ));
            return Vec::new();
        }
        let tol = (r.y1 - r.y0).max(mesure!("4")) * mesure!("0.6");
        let suivante = rs.iter().filter(|o| o.x0 > r.x1 && (o.cy() - r.cy()).abs() <= tol).map(|o| o.x0).fold(Mesure::MAX, Mesure::min);
        if let Some(u) = inconnus.iter().find(|u| u.x1 >= r.x0 && u.x0 < suivante && (u.cy() - r.cy()).abs() <= tol) {
            noter(u, r.cle);
        }
        let mut v: Vec<usize> = (0..mots.len())
            .filter(|&k| !pris.contains(&k) && !marques.contains(&k) && mots[k].x0 >= r.x1 - mesure!("1") && mots[k].x0 < suivante && (mots[k].cy() - r.cy()).abs() <= tol)
            .collect();
        v.sort_by(|a, b| mots[*a].x0.cmp(&mots[*b].x0));
        v.into_iter().map(|k| mots[k].texte.clone()).collect()
    };
    // Les mots de la premiere rubrique `cle` de la section `s` (toutes si `None`) qui a une valeur ; aucun s'il n'y en a pas.
    let lu = |cle: &str, s: Option<usize>| -> Vec<String> {
        rs.iter().filter(|r| r.cle == cle && s.is_none_or(|s| section(r.y0) == s)).map(&valeur_de).find(|v| !v.is_empty()).into_iter().flatten().collect()
    };
    let texte = |v: Vec<String>| -> Option<String> {
        let t = v.join(" ").trim().to_string();
        (!t.is_empty()).then_some(t)
    };

    // Une AEM (pas une AER) dont chaque case se lit ci-dessous ; la case « en cours » n'est cochee que lue.
    let mut a = Aem {
        page,
        mois: None,
        numero: None,
        employeur: EmployeurLu::default(),
        ape: None,
        idcc: None,
        employeur_code_postal: None,
        employeur_commune: None,
        adherent: None,
        identite: IdentiteDeclaree::default(),
        cle_nir: None,
        nom_usage: None,
        rue: None,
        code_postal: None,
        commune: None,
        emploi: None,
        numero_objet: None,
        cadre: None,
        statut: None,
        embauche: None,
        fin_contrat: None,
        en_cours: false,
        periode: None,
        heures: None,
        cachets_isoles: None,
        cachets_groupes: None,
        jours: None,
        brut: None,
        corrige: None,
        formulaire: Formulaire::Aem,
        faute: None,
    };
    // Le mois : ses chiffres, imprimes case a case (« 0 4 20 2 3 ») : MM puis AAAA.
    let chiffres: String = lu("mois", Some(0)).iter().take_while(|m| m.chars().all(|c| c.is_ascii_digit())).map(String::as_str).collect();
    a.mois = socle::piece::Zone::lue(&chiffres, socle::piece::format::Mmaaaa).valeur();
    a.numero = lu("attestation", Some(0)).first().cloned();
    let siret: String = lu("siret", Some(1)).concat().chars().filter(char::is_ascii_digit).collect();
    // Un SIRET ou un IDCC imprimés qui n'ont pas leur forme se disent (`a.faute`), comme la clé du NIR plus bas.
    let mut fautes_d_identite: Vec<String> = Vec::new();
    a.employeur.siret = match (!siret.is_empty()).then(|| droit::fiche::Siret::lire(&siret)).transpose() {
        Ok(s) => s,
        Err(e) => {
            fautes_d_identite.push(e.phrase);
            None
        }
    };
    a.ape = lu("ape", Some(1)).first().cloned();
    a.idcc = match lu("idcc", Some(1)).first().map(|x| droit::fiche::Idcc::lire(x)).transpose() {
        Ok(i) => i,
        Err(e) => {
            fautes_d_identite.push(e.phrase);
            None
        }
    };
    a.employeur.raison_sociale = texte(lu("raison", Some(1)));
    a.employeur_code_postal = lu("code_postal", Some(1)).first().filter(|x| x.len() == 5 && x.chars().all(|c| c.is_ascii_digit())).cloned();
    a.employeur_commune = texte(lu("commune", Some(1)));
    a.adherent = lu("adherent", Some(1))
        .iter()
        .map(|x| documents::conges_spectacles::forme_adherent(x))
        .find(|x| documents::conges_spectacles::faute_adherent(x).is_none());

    a.identite.nom = texte(lu("nom", Some(2)));
    a.identite.prenoms = texte(lu("prenom", Some(2)));
    a.nom_usage = texte(lu("usage", Some(2)));
    let mut fautes: Vec<&str> = Vec::new();
    if let Some((nir, cle, _)) = nir_en_tete(&lu("nir", Some(2))) {
        // La cle imprimee, quand c'est celle du NIR (`CleNir::du_nir`).
        match &cle {
            Some(k) => match droit::fiche::CleNir::du_nir(&nir).filter(|c| **c == **k) {
                Some(c) => {
                    a.identite.nir = Some(nir);
                    a.cle_nir = Some(c);
                }
                None => fautes.push("la clé du NIR imprimé ne correspond pas à son numéro"),
            },
            None => a.identite.nir = Some(nir),
        }
    }
    a.identite.naissance = date_en_tete(&lu("naissance", Some(2))).map(|d| NaissanceDeclaree::du_jour(d.0));
    a.rue = texte(lu("adresse", Some(2)));
    a.code_postal = lu("code_postal", Some(2)).first().filter(|x| x.len() == 5 && x.chars().all(|c| c.is_ascii_digit())).cloned();
    a.commune = texte(lu("commune", Some(2)));

    a.emploi = texte(lu("emploi", Some(3)));
    a.numero_objet = documents::aer::objet_de_la_piece(lu("objet", Some(3)).first().map(String::as_str));
    a.embauche = date_en_tete(&lu("embauche", Some(3))).map(|d| d.0);
    a.fin_contrat = date_en_tete(&lu("fin", Some(3))).map(|d| d.0);

    // Les cases cochees : le mot dont la marque suit le bord droit.
    for &k in &marques {
        let m = &mots[k];
        let Some(l) = (0..mots.len())
            .filter(|&j| j != k && mots[j].x1 <= m.x0 + mesure!("1") && m.x0 - mots[j].x1 <= mesure!("12") && (mots[j].cy() - m.cy()).abs() <= mesure!("5"))
            .min_by(|a, b| (m.x0 - mots[*a].x1).cmp(&(m.x0 - mots[*b].x1)))
        else {
            continue;
        };
        let Some(lib) = jetons(&mots[l].texte).last().cloned() else { continue };
        let s = section(mots[l].y0);
        match (s, lib.as_str()) {
            (0, "complementaire") => a.corrige = Some(NatureDUneAem::Complementaire),
            (0, "positive" | "negative") => a.corrige = Some(NatureDUneAem::Rectificative),
            (3, "artiste") => a.statut = Some(Statut::Artiste),
            (3, "technicien" | "ouvrier") => a.statut = Some(Statut::Technicien),
            (3, "cours") => a.en_cours = true,
            (3, "cadre") => {
                // « Non cadre » : « Non » juste avant, ou juste au-dessus (le libelle sur deux rangs).
                let w = &mots[l];
                let non = mots.iter().any(|o| {
                    jetons(&o.texte) == ["non"]
                        && (((o.cy() - w.cy()).abs() <= LIGNE && w.x0 - o.x1 >= Mesure::ZERO && w.x0 - o.x1 < mesure!("8"))
                            || ((o.x0 - w.x0).abs() <= mesure!("3") && w.cy() - o.cy() > mesure!("2") && w.cy() - o.cy() < mesure!("12")))
                });
                a.cadre = Some(!non);
            }
            _ => {}
        }
    }

    // Une case a cocher dont la marque est un caractere que rien ne dit (une marque d'une police de symboles) : cochee
    // ou non, rien ne le dit.
    for u in inconnus {
        let l = (0..mots.len())
            .filter(|&j| mots[j].x1 <= u.x0 + mesure!("1") && u.x0 - mots[j].x1 <= mesure!("12") && (mots[j].cy() - u.cy()).abs() <= mesure!("5"))
            .min_by(|a, b| (u.x0 - mots[*a].x1).cmp(&(u.x0 - mots[*b].x1)));
        if let Some(lib) = l.and_then(|l| jetons(&mots[l].texte).last().cloned()) {
            if matches!(lib.as_str(), "complementaire" | "positive" | "negative" | "artiste" | "technicien" | "ouvrier" | "cours" | "cadre") {
                noter(u, &lib);
            }
        }
    }

    // Les nombres du mois, par colonne : sous les en-tetes, au-dessus de « SALAIRES BRUTS ».
    let en_tetes: Vec<(&str, &Mot)> = COLONNES
        .iter()
        .filter_map(|(c, j)| mots.iter().find(|m| section(m.y0) == 3 && jetons(&m.texte).first().map(String::as_str) == Some(*j)).map(|m| (*c, m)))
        .collect();
    let brut_tete = rs.iter().filter(|r| r.cle == "brut" && section(r.y0) == 3).min_by(|a, b| a.x0.cmp(&b.x0));
    if !en_tetes.is_empty() {
        let haut = en_tetes.iter().map(|(_, m)| m.y1).fold(Mesure::MIN, Mesure::max);
        let mut par_colonne: std::collections::BTreeMap<&str, Vec<EntierDUneZone>> = std::collections::BTreeMap::new();
        let mut ambigu = false;
        for u in inconnus.iter().filter(|u| u.y0 >= haut && !brut_tete.is_some_and(|r| u.y1 > r.y0) && section(u.y0) == 3) {
            if let Some((c, _)) = en_tetes.iter().map(|(c, t)| (*c, (t.cx() - u.cx()).abs())).filter(|x| x.1 <= mesure!("45")).min_by(|a, b| a.1.cmp(&b.1)) {
                noter(u, c);
            }
        }
        for (k, m) in mots.iter().enumerate() {
            if pris.contains(&k) || m.y0 < haut || brut_tete.is_some_and(|r| m.y1 > r.y0) {
                continue;
            }
            let Some(n) = entier(&m.texte) else { continue };
            match en_tetes.iter().map(|(c, t)| (*c, (t.cx() - m.cx()).abs())).filter(|x| x.1 <= mesure!("45")).min_by(|a, b| a.1.cmp(&b.1)) {
                Some((c, _)) => par_colonne.entry(c).or_default().push(n),
                None => ambigu = true,
            }
        }
        if ambigu || par_colonne.values().any(|v| v.len() > 1) {
            fautes.push("un nombre du mois ne tombe sous aucune colonne, ou une colonne en porte deux");
        } else {
            // Une colonne du formulaire sans nombre ne compte rien : son total est la somme de ce qu'elle porte (aucun
            // nombre, zero). C'est une inference, tiree du formulaire lui-meme.
            fn somme<G: socle::grandeurs::Grandeur + std::iter::Sum>(nombres: Option<&Vec<EntierDUneZone>>) -> G {
                nombres.into_iter().flatten().map(|n| n.en::<G>()).sum()
            }
            let a_l_en_tete = |c: &str| en_tetes.iter().any(|x| x.0 == c);
            if a_l_en_tete("heures") && a_l_en_tete("jours") && (a_l_en_tete("isoles") || a_l_en_tete("groupes")) {
                (a.heures, a.cachets_isoles, a.cachets_groupes, a.jours) =
                    (Some(somme(par_colonne.get("heures"))), Some(somme(par_colonne.get("isoles"))), Some(somme(par_colonne.get("groupes"))), Some(somme(par_colonne.get("jours"))));
            }
        }
    }
    // Le brut : le nombre sous « SALAIRES BRUTS », a son aplomb.
    if let Some(r) = brut_tete {
        let cx = (r.x0 + r.x1) * mesure!("0.5");
        if let Some(u) = inconnus.iter().find(|u| u.y0 > r.y1 && u.y0 < r.y1 + mesure!("40") && (u.cx() - cx).abs() <= (r.x1 - r.x0) * mesure!("0.5") + mesure!("10")) {
            noter(u, "salaires bruts");
        }
        a.brut = mots
            .iter()
            .filter(|m| m.y0 > r.y1 && m.y0 < r.y1 + mesure!("40") && (m.cx() - cx).abs() <= (r.x1 - r.x0) * mesure!("0.5") + mesure!("10"))
            .filter_map(|m| crate::bulletin_lu::lire_montant(&m.texte).filter(|_| m.texte.chars().any(|c| c.is_ascii_digit())).map(|n| (m.y0, n)))
            .min_by(|a, b| a.0.cmp(&b.0))
            .map(|x| x.1);
    }
    a.faute = match inconnu.into_inner() {
        Some(i) => Some(i),
        // Toutes les fautes de la page, comme l'AER (`Numeros::lus`) : aucune n'en cache une autre.
        None => {
            let toutes: Vec<String> = fautes_d_identite.into_iter().chain(fautes.iter().map(|f| f.to_string())).collect();
            (!toutes.is_empty()).then(|| toutes.join(" ; "))
        }
    };
    a.periode = periode_attestee(a.mois, a.embauche, a.fin_contrat, a.en_cours);
    Some(a)
}

/// Un nombre entier du formulaire, ecrit en chiffres seuls, des decimales nulles permises (`12`, `12,00`) : lu une fois,
/// sa colonne dit sa grandeur (`EntierDUneZone::en`).
fn entier(t: &str) -> Option<EntierDUneZone> {
    if !t.chars().all(|c| c.is_ascii_digit() || c == ',') || !t.chars().next()?.is_ascii_digit() {
        return None;
    }
    let chiffres = match t.split_once(',') {
        Some((e, d)) if d.chars().all(|c| c == '0') => e,
        Some(_) => return None,
        None => t,
    };
    Zone::lue(chiffres, format::Chiffres).valeur()
}

// ------------------------------------------------------------------ une AEM lue sur une image

/// Les intitules du formulaire que la lecture sur une image cherche : (cle, leurs lettres, sans accents ni blancs).
/// Ceux qui ne se lisent pas ici bornent la valeur de leur voisin de ligne (« Code APE/NAF » finit le Siret, « Date de
/// naissance » le NIR, « Numéro d'objet » l'emploi, « Taux » le brut soumis).
const INTITULES_SUR_IMAGE: [(&str, &str); 18] = [
    ("taux", "taux"),
    ("fin", "datedefinducontratdetravail"),
    ("naissance", "datedenaissance"),
    ("embauche", "datedembauche"),
    ("raison", "raisonsociale"),
    ("brut", "salairesbruts"),
    ("nom", "nomdefamille"),
    ("emploi", "emploioccupe"),
    ("affiliation", "ndaffiliation"),
    ("objet", "numerodobjet"),
    ("en_cours", "contratencours"),
    ("attestation", "attestationn"),
    ("ape", "codeapenaf"),
    ("siret", "nsiret"),
    ("prenom", "prenom"),
    ("sinon", "sinon"),
    ("mois", "mois"),
    ("nir", "nir"),
];

/// Un mot reconnu sur l'image : son texte, ses lettres (minuscules, sans accents) et sa boite en pixels.
struct MotDImage {
    texte: String,
    lettres: String,
    b: [u32; 4],
}

impl MotDImage {
    fn cy(&self) -> u32 {
        self.b[1] / 2 + self.b[3] / 2
    }
    fn cx(&self) -> u32 {
        self.b[0] / 2 + self.b[2] / 2
    }
    fn h(&self) -> u32 {
        self.b[3].saturating_sub(self.b[1]).max(1)
    }
}

/// Un intitule trouve sur l'image : sa cle, les mots qui le font, sa boite, et celle de son premier mot, qui dit sa ligne
/// (la boite entiere prend les mots que la reconnaissance fait deborder sur la ligne du dessous, `meme_ligne`).
struct IntituleSurImage {
    cle: &'static str,
    mots: Vec<usize>,
    b: [u32; 4],
    ligne: [u32; 4],
}

/// La distance d'edition de deux suites de lettres (insertions, suppressions, substitutions).
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prec: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cour = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            cour[j + 1] = (prec[j] + usize::from(ca != *cb)).min(prec[j + 1] + 1).min(cour[j] + 1);
        }
        prec = cour;
    }
    prec[b.len()]
}

/// Deux boites sont sur la meme ligne quand leurs milieux verticaux s'ecartent de moins de six dixiemes de la moins
/// haute. La reconnaissance donne a certains mots une boite qui deborde sur la ligne voisine (sur l'AEM, « de », « du »,
/// « contrat » de « Date de fin du contrat de travail » debordent sur la ligne du dessous) : mesuree a la plus haute, la ligne
/// prendrait le mot du dessous (« travail » de « Motif de cessation du contrat de travail »), qui se lirait dans la date.
/// Un mot du texte place sur sa seule ligne de base (sa police ne dit pas la hauteur de ses glyphes) n'a pas de hauteur :
/// la ligne se mesure alors a l'autre.
fn meme_ligne(a: [u32; 4], b: [u32; 4]) -> bool {
    let (ca, cb) = (a[1] / 2 + a[3] / 2, b[1] / 2 + b[3] / 2);
    let h = match (a[3].saturating_sub(a[1]), b[3].saturating_sub(b[1])) {
        (0, h) | (h, 0) => h,
        (ha, hb) => ha.min(hb),
    }
    .max(1);
    u64::from(ca.abs_diff(cb)) * 10 <= u64::from(h) * 6
}

fn union(a: [u32; 4], b: [u32; 4]) -> [u32; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// `lire_sur_image(largeur, mots, page)` : UNE AEM LUE SUR UNE IMAGE (un scan, une photo, ou une AEM en PDF dont le
/// texte ne porte que les valeurs, ses intitules etant dans l'image du formulaire vierge), sur les mots qu'on y a
/// reconnus (par OCR, hors du moteur) et leurs boites en pixels. `None` : la page n'est pas le formulaire de l'AEM
/// (« annexes 8 et 10 », « Date d'embauche », « Salaires bruts » ne s'y lisent pas).
///
/// CHAQUE VALEUR SE LIT PAR L'INTITULE DU FORMULAIRE QUI LA PORTE, comme sur une AEM a texte (`lire_page`), jamais par
/// une position sur la page : a sa droite, sur sa ligne, jusqu'a l'intitule suivant (le Siret, la raison sociale, le nom
/// et le prenom, le NIR, l'emploi, les dates du contrat, le mois) ; sous lui, dans sa case (les nombres du mois sous
/// leur en-tete « heures », « cachets », « jours », le plus proche a l'aplomb ; le brut sous « Salaires bruts », de son
/// bord gauche a l'intitule suivant). Un intitule se reconnait a ses lettres, a une faute de lecture pres par six
/// lettres (la reconnaissance lit « N°sieT » pour « N° SIRET ») ; une valeur, elle, se lit telle quelle : une lettre
/// dans un nombre ne fait pas un chiffre. Les cases cochees, par leur marque juste a droite de leur libelle (`MARQUES`).
///
/// L'AEM rendue a la forme d'une AEM lue par le texte (`Aem`), ses valeurs du mois telles que `ValeursDUneImage` les dit,
/// chacune sure, a verifier ou absente (une lettre mal reconnue ne fait jamais une valeur sure) :
/// - LA PERIODE : sure quand le mois de l'attestation se lit et que les dates du contrat y tombent ; a verifier quand le
///   mois ne se lit pas et que l'embauche et la fin tombent dans un meme mois (c'est alors celui de l'attestation :
///   inference, tiree du formulaire) ; absente sinon.
/// - LE BRUT : sur quand les « Salaires bruts » et les « Salaires bruts soumis » disent le meme montant ; a verifier
///   quand un seul se lit, ou que le soumis est plus bas (il s'arrete a quatre plafonds) ; absent quand le soumis est
///   plus haut, ou qu'aucun ne se lit.
/// - LES HEURES ET LES CACHETS (isoles et groupes ensemble) : a verifier, rien ne les recoupe (une colonne sans nombre
///   compte zero, comme sur une AEM a texte) ; absents quand leur en-tete ne se lit pas, ou que deux nombres tombent
///   sous lui.
/// - LES JOURS : surs quand ils sont les jours de la periode, absents quand ils les depassent, a verifier sinon.
///
/// Le NIR ne se garde qu'avec sa cle juste ; le Siret, tel qu'il se lit (la route ne prend qu'un Siret dont la cle est
/// juste). Une AEM complementaire ou rectificative se dit (`Aem::corrige`).
pub fn lire_sur_image(largeur: u32, mots: &[crate::bulletin_lu::MotSurImage<'_>], page: usize) -> Option<(Aem, crate::bulletin_lu::ValeursDUneImage)> {
    use crate::bulletin_lu::{OuElleSeLit, ValeurDUneImage, ValeursDUneImage};
    use ValeurDUneImage::{AVerifier, Absente, Sure};
    let largeur = largeur.max(1);
    // Des points de la page A4 (595 points de large) en pixels de l'image.
    let pt = |n: u32| n.saturating_mul(largeur) / 595;
    let mots: Vec<MotDImage> = mots
        .iter()
        .filter(|m| m.texte.chars().any(char::is_alphanumeric))
        .map(|m| MotDImage {
            texte: m.texte.trim().to_string(),
            lettres: socle::texte::ascii_nfkd(m.texte).to_lowercase().chars().filter(char::is_ascii_alphabetic).collect(),
            b: m.boite,
        })
        .collect();
    let tout: String = mots.iter().flat_map(|m| socle::texte::ascii_nfkd(&m.texte).to_lowercase().chars().filter(char::is_ascii_alphanumeric).collect::<Vec<_>>()).collect();
    if !tout.contains("annexes8et10") || !tout.contains("datedembauche") || !tout.contains("salairesbruts") {
        return None;
    }

    // LES INTITULES : les plus longs d'abord ; un mot ne sert qu'a un intitule ; les mots d'un intitule se suivent sur sa
    // ligne, chacun entier.
    let mut ordre: Vec<usize> = (0..mots.len()).collect();
    ordre.sort_by_key(|&k| (mots[k].b[1], mots[k].b[0]));
    let mut pris = vec![false; mots.len()];
    let mut intitules: Vec<IntituleSurImage> = Vec::new();
    let mut cherches: Vec<(&'static str, &'static str)> = INTITULES_SUR_IMAGE.to_vec();
    cherches.sort_by_key(|(_, l)| std::cmp::Reverse(l.len()));
    for (cle, lettres) in cherches {
        let tolere = lettres.len() / 6;
        for &i in &ordre {
            if pris[i] || mots[i].lettres.is_empty() {
                continue;
            }
            let mut ligne: Vec<usize> = (0..mots.len()).filter(|&k| k != i && !pris[k] && mots[k].b[0] >= mots[i].b[0] && meme_ligne(mots[k].b, mots[i].b)).collect();
            ligne.sort_by_key(|&k| mots[k].b[0]);
            let mut suite = vec![i];
            let mut lu = mots[i].lettres.clone();
            let mut trouve: Option<(usize, usize)> = None;
            loop {
                let d = distance(&lu, lettres);
                if d <= tolere && trouve.is_none_or(|(_, x)| d < x) {
                    trouve = Some((suite.len(), d));
                }
                if lu.len() > lettres.len() + tolere {
                    break;
                }
                let Some(dernier) = suite.last().map(|&d| &mots[d]) else { break };
                let Some(&k) = ligne.iter().find(|&&k| !suite.contains(&k) && mots[k].b[0] >= dernier.b[0] && mots[k].b[0].saturating_sub(dernier.b[2]) <= 2 * dernier.h()) else { break };
                suite.push(k);
                lu.push_str(&mots[k].lettres);
            }
            let Some((n, _)) = trouve else { continue };
            let faits: Vec<usize> = suite[..n].to_vec();
            for k in &faits {
                pris[*k] = true;
            }
            // `faits` commence par le mot `i`.
            let b = faits.iter().fold(mots[i].b, |b, k| union(b, mots[*k].b));
            intitules.push(IntituleSurImage { cle, mots: faits, b, ligne: mots[i].b });
        }
    }
    let marque = |m: &MotDImage| MARQUES.contains(&m.texte.as_str());
    // La valeur d'un intitule : les mots a sa droite, sur sa ligne, jusqu'a l'intitule suivant ; et leur boite.
    let a_droite = |r: &IntituleSurImage| -> (Vec<String>, Option<[u32; 4]>) {
        // L'intitule suivant sur la ligne ; aucun : jusqu'au bout de la ligne.
        let suivant = intitules.iter().filter(|o| o.b[0] > r.b[2] && meme_ligne(o.ligne, r.ligne)).map(|o| o.b[0]).min();
        let mut v: Vec<usize> = (0..mots.len())
            .filter(|&k| !pris[k] && !marque(&mots[k]) && mots[k].b[0] + pt(1) >= r.b[2] && suivant.is_none_or(|s| mots[k].b[0] < s) && meme_ligne(mots[k].b, r.ligne))
            .collect();
        v.sort_by_key(|&k| mots[k].b[0]);
        let b = v.iter().map(|k| mots[*k].b).reduce(union);
        (v.into_iter().map(|k| mots[k].texte.clone()).collect(), b)
    };
    // La valeur de l'intitule `cle` : celle de chacune de ses lectures qui en a une ; deux lectures qui se contredisent
    // n'en font aucune.
    let lu = |cle: &str| -> Option<(Vec<String>, [u32; 4])> {
        let mut vs = intitules.iter().filter(|r| r.cle == cle).map(&a_droite).filter_map(|(v, b)| b.map(|b| (v, b)));
        let premiere = vs.next()?;
        vs.all(|(v, _)| v == premiere.0).then_some(premiere)
    };
    let texte = |v: Option<(Vec<String>, [u32; 4])>| v.map(|(v, _)| v.join(" ").trim().to_string()).filter(|t| !t.is_empty());
    let un = |cle: &str| intitules.iter().find(|r| r.cle == cle);
    // Une case cochee : la marque juste a droite d'un mot dont les lettres sont `libelle`.
    let coche = |libelle: &str| {
        mots.iter().enumerate().any(|(j, w)| {
            (w.lettres == libelle || intitules.iter().any(|r| r.cle == libelle && r.mots.contains(&j)))
                && mots.iter().any(|m| marque(m) && m.b[0] + pt(1) >= w.b[2] && m.b[0].saturating_sub(w.b[2]) <= pt(12) && m.cy().abs_diff(w.cy()) <= pt(5))
        })
    };

    let mut a = Aem {
        page,
        mois: None,
        numero: None,
        employeur: EmployeurLu::default(),
        ape: None,
        idcc: None,
        employeur_code_postal: None,
        employeur_commune: None,
        adherent: None,
        identite: IdentiteDeclaree::default(),
        cle_nir: None,
        nom_usage: None,
        rue: None,
        code_postal: None,
        commune: None,
        emploi: None,
        numero_objet: None,
        cadre: None,
        statut: None,
        embauche: None,
        fin_contrat: None,
        en_cours: false,
        periode: None,
        heures: None,
        cachets_isoles: None,
        cachets_groupes: None,
        jours: None,
        brut: None,
        corrige: None,
        formulaire: Formulaire::Aem,
        faute: None,
    };
    // L'EMPLOYEUR : le Siret, ses chiffres seuls (un mot qui n'en est pas fait un Siret illisible), et la raison sociale.
    a.employeur.siret = lu("siret")
        .map(|(v, _)| v)
        .filter(|v| v.iter().all(|m| m.chars().all(|c| c.is_ascii_digit())))
        .and_then(|v| droit::fiche::Siret::lire(&v.concat()).ok());
    a.employeur.raison_sociale = texte(lu("raison"));
    // LE SALARIE : son nom, son prenom (celui de sa ligne : le signataire en a un autre), son NIR avec sa cle juste.
    a.identite.nom = texte(lu("nom"));
    a.identite.prenoms = un("nom").and_then(|n| intitules.iter().find(|r| r.cle == "prenom" && meme_ligne(r.ligne, n.ligne))).map(&a_droite).map(|(v, _)| v.join(" ").trim().to_string()).filter(|t| !t.is_empty());
    // Le NIR se lit a droite de son intitule ; quand l'intitule ne se reconnait pas (imprime en blanc sur fond sombre),
    // le NIR est le seul mot de quinze chiffres de la page dont la cle est celle du NIR : la cle (son reste par 97) le
    // designe, aucun autre numero de l'AEM n'a cette forme.
    let nir_et_cle = |v: &[String]| -> Option<(droit::fiche::Nir, droit::fiche::CleNir)> {
        let (nir, cle, _) = nir_en_tete(v)?;
        let c = droit::fiche::CleNir::du_nir(&nir).filter(|c| cle.as_deref().is_some_and(|k| **c == *k))?;
        Some((nir, c))
    };
    let seul = |v: Vec<(droit::fiche::Nir, droit::fiche::CleNir)>| -> Option<(droit::fiche::Nir, droit::fiche::CleNir)> {
        let mut v = v.into_iter();
        let un = v.next()?;
        v.next().is_none().then_some(un)
    };
    let nir = match lu("nir") {
        Some((v, _)) => nir_et_cle(&v),
        None => seul(mots.iter().filter(|m| m.texte.len() == 15).filter_map(|m| nir_et_cle(std::slice::from_ref(&m.texte))).collect()),
    };
    if let Some((nir, c)) = nir {
        a.identite.nir = Some(nir);
        a.cle_nir = Some(c);
    }
    a.identite.naissance = lu("naissance").and_then(|(v, _)| date_en_tete(&v)).map(|d| NaissanceDeclaree::du_jour(d.0));
    // LE CONTRAT : l'emploi, le numero d'objet, artiste ou technicien, les dates, en cours ou non.
    a.emploi = texte(lu("emploi"));
    a.numero_objet = documents::aer::objet_de_la_piece(lu("objet").and_then(|(v, _)| v.first().cloned()).as_deref());
    a.statut = match (coche("artiste"), coche("technicien") || coche("ouvrier")) {
        (true, false) => Some(Statut::Artiste),
        (false, true) => Some(Statut::Technicien),
        _ => None,
    };
    let embauche = lu("embauche").and_then(|(v, b)| date_en_tete(&v).map(|d| (d.0, b)));
    let fin = lu("fin").and_then(|(v, b)| date_en_tete(&v).map(|d| (d.0, b)));
    a.embauche = embauche.map(|d| d.0);
    a.fin_contrat = fin.map(|d| d.0);
    a.en_cours = coche("en_cours");
    // Le mois, ses chiffres imprimes case a case (« 0 4 20 2 3 ») : MM puis AAAA. Le formulaire imprime lui-meme le « 20 »
    // du siecle entre le mois et les deux derniers chiffres de l'annee : quatre chiffres seuls (« 0 4 2 3 », le texte
    // d'une AEM imprimee ne portant que les cases saisies) sont MM et AA, le « 20 » est celui du formulaire (inference,
    // tiree du formulaire).
    let chiffres: String = lu("mois").map(|(v, _)| v).into_iter().flatten().take_while(|m| m.chars().all(|c| c.is_ascii_digit())).collect();
    let chiffres = match chiffres.len() {
        4 => format!("{}20{}", &chiffres[..2], &chiffres[2..]),
        _ => chiffres,
    };
    a.mois = Zone::lue(&chiffres, format::Mmaaaa).valeur();
    a.corrige = match (coche("complementaire"), coche("positive") || coche("negative")) {
        (true, _) => Some(NatureDUneAem::Complementaire),
        (false, true) => Some(NatureDUneAem::Rectificative),
        (false, false) => None,
    };

    // LA PERIODE.
    let ou_dates = embauche.map(|d| d.1).into_iter().chain(fin.map(|d| d.1)).reduce(union).map(OuElleSeLit::Ici);
    let periode: ValeurDUneImage<Periode> = match (a.embauche, a.fin_contrat, a.mois) {
        (None, _, _) => Absente("la date d'embauche ne se lit pas".into()),
        (Some(_), None, _) if !a.en_cours => Absente("la date de fin du contrat ne se lit pas".into()),
        (Some(_), _, Some(_)) => match periode_attestee(a.mois, a.embauche, a.fin_contrat, a.en_cours) {
            Some(p) => Sure(p),
            None => Absente("les dates du contrat ne tombent pas dans le mois de l'attestation".into()),
        },
        (Some(d), Some(f), None) if d.mois_civil() == f.mois_civil() => match (Periode::du_au(d, f), ou_dates.clone()) {
            (Ok(p), Some(ou)) => AVerifier(p, "le mois de l'attestation ne se lit pas : la période est celle des dates du contrat".into(), ou),
            _ => Absente("la date d'embauche vient après la fin du contrat".into()),
        },
        (Some(_), _, None) => Absente("le mois de l'attestation ne se lit pas, et le contrat court sur plusieurs mois".into()),
    };

    // LES NOMBRES DU MOIS, sous leur en-tete, entre les dates du contrat et les salaires bruts.
    // Sous les dates du contrat ; sans elles, depuis le haut de la page.
    let haut = un("embauche").map(|r| r.b[3]);
    let bas = intitules.iter().filter(|r| r.cle == "brut").map(|r| r.b[1]).min();
    let en_tetes: Vec<(&str, &MotDImage)> = match bas {
        Some(bas) => mots
            .iter()
            .enumerate()
            .filter(|(k, m)| !pris[*k] && haut.is_none_or(|h| m.b[1] > h) && m.b[3] < bas)
            .filter_map(|(_, m)| {
                [("heures", "heures"), ("cachets", "cachets"), ("cachets", "isoles"), ("cachets", "groupes"), ("jours", "jours")]
                    .into_iter()
                    .find(|(_, l)| distance(&m.lettres, l) <= l.len() / 6)
                    .map(|(c, _)| (c, m))
            })
            .collect(),
        None => Vec::new(),
    };
    let mut par_colonne: std::collections::BTreeMap<&str, Vec<(EntierDUneZone, [u32; 4])>> = std::collections::BTreeMap::new();
    if let Some(bas) = bas {
        for (k, m) in mots.iter().enumerate() {
            if pris[k] || haut.is_some_and(|h| m.b[1] <= h) || m.b[3] >= bas {
                continue;
            }
            let Some(n) = entier(&m.texte) else { continue };
            // L'en-tete le plus proche a l'aplomb, au-dessus du nombre ; aucun : le nombre n'est pas dans une colonne.
            if let Some((c, _)) = en_tetes.iter().filter(|(_, t)| t.b[3] <= m.b[1]).map(|(c, t)| (*c, t.cx().abs_diff(m.cx()))).filter(|x| x.1 <= pt(45)).min_by_key(|x| x.1) {
                par_colonne.entry(c).or_default().push((n, m.b));
            }
        }
    }
    fn colonne<G: socle::grandeurs::Grandeur>(
        c: &str,
        nom: &str,
        zero: G,
        en_tetes: &[(&str, &MotDImage)],
        par_colonne: &std::collections::BTreeMap<&str, Vec<(EntierDUneZone, [u32; 4])>>,
    ) -> crate::bulletin_lu::ValeurDUneImage<G> {
        use crate::bulletin_lu::{OuElleSeLit, ValeurDUneImage};
        let tetes: Vec<[u32; 4]> = en_tetes.iter().filter(|(x, _)| *x == c).map(|(_, t)| t.b).collect();
        let Some(tete) = tetes.into_iter().reduce(union) else {
            return ValeurDUneImage::Absente(format!("l'en-tête « {} » ne se lit pas", nom));
        };
        match par_colonne.get(c).map(Vec::as_slice) {
            None | Some([]) => ValeurDUneImage::AVerifier(zero, format!("aucun nombre ne se lit sous « {} » : rien n'y est compté", nom), OuElleSeLit::Ici(tete)),
            Some([(n, b)]) => ValeurDUneImage::AVerifier(n.en::<G>(), format!("se lit seul sous « {} », rien ne le recoupe", nom), OuElleSeLit::Ici(union(*b, tete))),
            Some(_) => ValeurDUneImage::Absente(format!("plusieurs nombres se lisent sous « {} »", nom)),
        }
    }
    let heures = colonne("heures", "Nombre d'heures", Heures::ZERO, &en_tetes, &par_colonne);
    let cachets = colonne("cachets", "Nombre de cachets", Cachets::ZERO, &en_tetes, &par_colonne);
    let jours = match (colonne("jours", "Nombre de jours", Jours::ZERO, &en_tetes, &par_colonne), periode.valeur()) {
        (AVerifier(j, _, _), Some(p)) if j == Jours::du_compte(socle::compte::Compte::de(p.jours())) => Sure(j),
        (AVerifier(j, _, _), Some(p)) if j > Jours::du_compte(socle::compte::Compte::de(p.jours())) => {
            Absente(format!("{} jour(s) se lisent, plus que les {} jour(s) de la période", socle::grandeurs::ecrit::sans_zero::dit(j), p.jours().count()))
        }
        (v, _) => v,
    };

    // LE BRUT : sous « Salaires bruts », de son bord gauche a l'intitule suivant ; puis le soumis, a sa droite.
    let mut bruts: Vec<&IntituleSurImage> = intitules.iter().filter(|r| r.cle == "brut").collect();
    bruts.sort_by_key(|r| r.b[0]);
    let sous = |r: &IntituleSurImage| -> Option<(socle::grandeurs::Montant, [u32; 4])> {
        let suivant = intitules.iter().filter(|o| o.b[0] > r.b[2] && meme_ligne(o.ligne, r.ligne)).map(|o| o.b[0]).min();
        mots.iter()
            .enumerate()
            .filter(|(k, m)| !pris[*k] && m.b[1] > r.b[3] && m.b[1] < r.b[3] + pt(40) && m.b[0] + pt(2) >= r.b[0] && suivant.is_none_or(|s| m.b[0] < s))
            .filter_map(|(_, m)| crate::bulletin_lu::lire_montant(&m.texte).filter(|_| m.texte.chars().any(|c| c.is_ascii_digit())).map(|n| (m.b[1], n, m.b)))
            .min_by_key(|x| x.0)
            .map(|x| (x.1, x.2))
    };
    let premier = bruts.first().copied();
    let soumis = premier.and_then(|p| bruts.iter().find(|r| r.b[0] > p.b[2] && meme_ligne(r.ligne, p.ligne))).copied();
    let brut = match (premier.and_then(sous), soumis.and_then(sous)) {
        (Some((b, _)), Some((s, _))) if s == b => Sure(b),
        (Some((b, bb)), Some((s, _))) if s < b => AVerifier(b, "les salaires bruts soumis à contributions sont plus bas que les salaires bruts".into(), OuElleSeLit::Ici(bb)),
        (Some(_), Some(_)) => Absente("les salaires bruts soumis à contributions sont plus hauts que les salaires bruts".into()),
        (Some((b, bb)), None) => AVerifier(b, "les salaires bruts se lisent seuls, les salaires soumis à contributions ne les recoupent pas".into(), OuElleSeLit::Ici(bb)),
        (None, _) => Absente("les salaires bruts ne se lisent pas".into()),
    };

    a.periode = periode.valeur();
    a.heures = heures.valeur();
    a.cachets_isoles = cachets.valeur();
    a.jours = jours.valeur();
    a.brut = brut.valeur();
    let v = ValeursDUneImage { periode, brut, cachets, heures, heures_enseignement: None, jours };
    Some((a, v))
}
