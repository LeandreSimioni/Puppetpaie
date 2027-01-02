//! LE LECTEUR DES CERTIFICATS D'EMPLOI CONGES SPECTACLES. Le certificat que l'employeur remet a l'intermittent a la fin
//! de son contrat (« Le certificat d'emploi est remis au salarié à l'issue de son contrat de travail », article 4 du
//! reglement du regime ; « Les certificats d'emploi à remettre aux salariés sont établis sur papier blanc et édités
//! automatiquement par votre logiciel » : Audiens, « Congés Spectacles employeur -- Mode d'emploi », avril 2023,
//! `atelier/reference/sources/audiens-dsn/audiens-conges-spectacles-mode-emploi-employeur-20261030.txt`, l. 187-195)
//! porte la mise en page de la Caisse, quel que soit le logiciel qui l'edite.
//!
//! IL SE LIT COMME UN TEXTE A RUBRIQUES, PAS COMME DES POSITIONS SUR LA PAGE : chaque rubrique (« N° SIRET »,
//! « COMPTE », « NIR », « NOM DE NAISSANCE », « PRENOM », « EMPLOI », « CADRE », « DEBUT », « FIN », « BASE CONGE »,
//! « SALAIRE BRUT »...) ouvre un rang, et sa valeur est ce qui la suit sur ce rang, jusqu'a la rubrique suivante que ce
//! rang peut porter (`RANGS`). Un rang se fait des mots dont le milieu vertical est a moins de `TOLERANCE` du premier.
//! Les dates s'ecrivent `JJ MM AAAA` ou `JJ/MM/AAAA` selon le logiciel ; les deux se lisent.
//!
//! Ce que le certificat porte et que l'import reprend :
//! - le N° SIRET de l'employeur, son numero d'adherent a la Caisse (« COMPTE » : dix chiffres et une lettre,
//!   `documents::conges_spectacles::CLE_ADHERENT`), sa raison sociale (imprimee sur le rang du NIR, sans rubrique) ;
//! - le NIR du salarie (treize caracteres, puis sa cle, verifiee), ses nom de naissance, prenom, adresse (le bloc
//!   au-dessus du titre : son nom, puis ses rangs d'adresse jusqu'au code postal), son emploi, cadre ou non ;
//! - le contrat : DEBUT, FIN, le « NB JOURS OU CACHETS », la base congé et le salaire brut, tous deux « arrondi[s] à
//!   l'euro le plus proche » (la mention est sur le certificat) ;
//! - le N° CE (le numero du certificat), la date de signature.
//!
//! RIEN NE SE DEVINE (regle 1) : une rubrique qui ne se lit pas reste vide ; un certificat sans NIR, sans dates, sans
//! nombre de jours ou cachets ou sans salaire brut n'est pas repris, et le refus dit ce qui manque.

use std::path::Path;

use declarations::identite::{EmployeurLu, IdentiteDeclaree};
use droit::fiche::Nir;
use socle::conditions::Cadre;
use socle::date::{Jour, Periode};
use socle::grandeurs::{Brut, Montant};
use crate::releve::Mesure;

/// Deux mots sont sur le meme rang quand leurs milieux verticaux sont a moins de cela.
const TOLERANCE: Mesure = fabrique_pdf::mesure!("4");

/// Un mot de la page et sa boite.
#[derive(Clone, Debug)]
struct Mot {
    texte: String,
    x0: Mesure,
    cy: Mesure,
    y0: Mesure,
}

/// Les jetons d'une rubrique : minuscules, sans accents, tout ce qui n'est ni lettre ni chiffre lu comme un blanc
/// (« N° », « D'USAGE », « d’agrément » se lisent pareil sur les deux logiciels).
pub(crate) fn jetons(t: &str) -> Vec<String> {
    socle::texte::ascii_nfkd(&t.replace(['\u{2019}', '\u{2018}'], "'"))
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .map(String::from)
        .collect()
}

/// Les rubriques : (cle, jetons, celles qui peuvent la suivre sur son rang).
const RANGS: [(&str, &str, &[&str]); 13] = [
    ("siret", "n siret", &["compte", "ce"]),
    ("compte", "compte", &["ce"]),
    ("ce", "n ce", &[]),
    ("nir", "nir", &[]),
    ("nom", "nom de naissance", &["prenom"]),
    ("prenom", "prenom", &[]),
    ("usage", "nom d usage", &["pseudonyme"]),
    ("pseudonyme", "pseudonyme", &[]),
    ("emploi", "emploi", &[]),
    ("cadre", "cadre", &[]),
    ("debut", "debut", &["fin"]),
    ("base", "base conge", &["brut"]),
    ("date", "date", &[]),
];

/// Les rubriques qui ne commencent pas un rang : (cle, jetons).
const SUIVANTES: [(&str, &str); 2] = [("fin", "fin"), ("brut", "salaire brut")];

/// LA CASE « NB JOURS OU CACHETS » D'UN CERTIFICAT LU : ses chiffres, lus une fois dans les deux grandeurs qu'ils
/// peuvent dire, puisque la case ne dit pas laquelle. Les jours d'un technicien (`jours_du_statut`) ; ceux d'un
/// artiste peuvent etre des cachets ou des jours, et rien ne dit lesquels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JoursOuCachetsLus {
    pub cachets: socle::grandeurs::Cachets,
    pub jours: socle::grandeurs::Jours,
}

impl JoursOuCachetsLus {
    /// La case `t`, des chiffres seuls ; `None` : elle n'en est pas.
    fn lus(t: &str) -> Option<JoursOuCachetsLus> {
        let n = socle::piece::Zone::lue(t, socle::piece::format::Chiffres).valeur()?;
        Some(JoursOuCachetsLus { cachets: n.en(), jours: n.en() })
    }

    /// Les jours que dit la case pour un salarie de ce statut : ceux d'un technicien, qui n'a pas de cachet. `None` :
    /// un artiste, dont la case compte des cachets ou des jours sans dire lesquels (le certificat que le logiciel fait y
    /// porte ses jours quand il n'a pas de cachet, `documents::conges_spectacles::NombreDuCertificat::de`).
    pub fn jours_du_statut(self, statut: droit::fiche::Statut) -> Option<socle::grandeurs::Jours> {
        match statut {
            droit::fiche::Statut::Artiste => None,
            droit::fiche::Statut::Technicien => Some(self.jours),
        }
    }

    /// Tel que sa case l'imprime (`2`).
    pub fn dit(self) -> String {
        socle::grandeurs::ecrit::sans_zero::dit(self.cachets)
    }
}

/// Un certificat d'emploi lu.
#[derive(Clone, Debug, PartialEq)]
pub struct Certificat {
    pub page: usize,
    /// Le SIRET, et la raison sociale, imprimee sur le rang du NIR.
    pub employeur: EmployeurLu,
    /// Le numero d'adherent de l'employeur, ecrit comme la fiche le garde (`documents::conges_spectacles::forme_adherent`).
    pub compte: Option<String>,
    /// Le N° CE.
    pub numero: Option<String>,
    /// Le nom, les prenoms et les treize caracteres du NIR ; sa cle s'il l'imprime.
    pub identite: IdentiteDeclaree,
    pub cle_nir: Option<droit::fiche::CleNir>,
    pub nom_usage: Option<String>,
    pub pseudonyme: Option<String>,
    /// Le nom tel que le bloc d'adresse l'ecrit, puis les rangs de l'adresse.
    pub nom_complet: Option<String>,
    pub adresse: Vec<String>,
    pub emploi: Option<String>,
    /// « OUI » ou « NON ».
    pub cadre: Option<Cadre>,
    /// Les dates de travail (« DEBUT », « FIN »), quand la page dit l'une et l'autre, la fin pas avant le debut.
    pub periode: Option<Periode>,
    /// Le « NB JOURS OU CACHETS » (des chiffres seuls), lu une fois, a la lecture de la piece.
    pub nombre: Option<JoursOuCachetsLus>,
    pub base_conge: Option<Montant>,
    pub brut: Option<Brut>,
    /// La date de signature.
    pub signe_le: Option<Jour>,
}

impl Certificat {
    /// Ce qui manque pour que le certificat atteste un contrat ; `None` : rien.
    pub fn manque(&self) -> Option<String> {
        let mut m: Vec<&str> = Vec::new();
        if self.identite.nir.is_none() {
            m.push("le NIR");
        }
        if self.periode.is_none() {
            m.push("les dates de travail");
        }
        if self.nombre.is_none() {
            m.push("le nombre de jours ou cachets");
        }
        if self.brut.is_none() {
            m.push("le salaire brut");
        }
        (!m.is_empty()).then(|| format!("certificat Congés Spectacles dont {} ne se lit pas", m.join(", ")))
    }
}

/// Une page de certificat : ce qui s'en lit, ou pourquoi ce n'est pas repris (et ce qui s'en est lu quand meme).
#[derive(Clone, Debug)]
pub struct PageCertificat {
    pub page: usize,
    pub resultat: Result<Certificat, (String, Certificat)>,
}

/// Les pages du PDF qui sont des certificats d'emploi Congés Spectacles, lues. Les autres pages n'y sont pas.
pub fn lire(chemin: &Path) -> socle::echec::R<Vec<PageCertificat>> {
    let r = crate::releve::du_pdf(chemin).map_err(crate::releve::Refus::en_echec)?;
    Ok(r.releve.pages.iter().enumerate().filter_map(|(i, p)| lire_page(p, i + 1)).collect())
}

fn mots_de(p: &crate::releve::PageRelevee) -> Vec<Mot> {
    let mut mots = Vec::new();
    for m in &p.mots {
        let texte = m.texte.trim().to_string();
        if texte.is_empty() {
            continue;
        }
        let [x0, y0, _, y1] = m.rect.connue();
        mots.push(Mot { texte, x0, cy: (y0 + y1) * fabrique_pdf::mesure!("0.5"), y0 });
    }
    mots
}

/// Les mots en rangs, de haut en bas, chaque rang de gauche a droite.
fn en_rangs(mut mots: Vec<Mot>) -> Vec<Vec<Mot>> {
    mots.sort_by(|a, b| a.cy.cmp(&b.cy).then(a.x0.cmp(&b.x0)));
    let mut rangs: Vec<Vec<Mot>> = Vec::new();
    for m in mots {
        match rangs.last_mut() {
            Some(r) if (m.cy - r[0].cy).abs() <= TOLERANCE => r.push(m),
            _ => rangs.push(vec![m]),
        }
    }
    for r in rangs.iter_mut() {
        r.sort_by(|a, b| a.x0.cmp(&b.x0));
    }
    rangs
}

/// Un rang en jetons, chacun avec le mot d'ou il vient.
fn jetons_du_rang(r: &[Mot]) -> Vec<(String, usize)> {
    r.iter().enumerate().flat_map(|(i, m)| jetons(&m.texte).into_iter().map(move |j| (j, i))).collect()
}

/// La rubrique `phrase` commence-t-elle au jeton `k` ?
fn rubrique_en(js: &[(String, usize)], k: usize, phrase: &str) -> Option<usize> {
    let p: Vec<&str> = phrase.split(' ').collect();
    (k + p.len() <= js.len() && p.iter().enumerate().all(|(i, x)| js[k + i].0 == *x)).then_some(p.len())
}

/// Le rang contient-il ces jetons a la suite ?
fn contient(js: &[(String, usize)], phrase: &str) -> bool {
    (0..js.len()).any(|k| rubrique_en(js, k, phrase).is_some())
}

/// Les valeurs des rubriques d'un rang : la premiere rubrique qui commence un rang, puis celles qui peuvent la suivre.
/// Une valeur : les mots entre sa rubrique et la suivante, tels qu'imprimes.
fn valeurs(r: &[Mot]) -> Vec<(&'static str, Vec<String>)> {
    let js = jetons_du_rang(r);
    let mut out: Vec<(&'static str, Vec<String>)> = Vec::new();
    // (cle, premier jeton de la valeur, premier jeton de la rubrique)
    let mut bornes: Vec<(&'static str, usize, usize)> = Vec::new();
    let mut k = 0;
    let mut suivantes: Vec<&str> = Vec::new();
    while k < js.len() {
        let trouve = if bornes.is_empty() {
            RANGS.iter().find_map(|(c, p, s)| rubrique_en(&js, k, p).map(|n| (*c, n, s.to_vec())))
        } else {
            RANGS
                .iter()
                .map(|(c, p, s)| (*c, *p, s.to_vec()))
                .chain(SUIVANTES.iter().map(|(c, p)| (*c, *p, Vec::new())))
                .filter(|(c, _, _)| suivantes.contains(c))
                .find_map(|(c, p, s)| rubrique_en(&js, k, p).map(|n| (c, n, s)))
        };
        match trouve {
            // Une rubrique commence un mot : « FIN » ne se lit pas dans la valeur « 14/03/2025 », ni au milieu d'un mot.
            Some((c, n, s)) if k == 0 || js[k - 1].1 != js[k].1 => {
                bornes.push((c, k + n, k));
                suivantes = s;
                k += n;
            }
            _ => k += 1,
        }
    }
    for (i, (c, debut, _)) in bornes.iter().enumerate() {
        // La valeur va jusqu'a la rubrique suivante du rang, ou jusqu'au bout du rang.
        let fin_jeton = match bornes.get(i + 1) {
            Some(b) => b.2,
            None => js.len(),
        };
        let premier = js.get(*debut).map(|j| j.1);
        let dernier = if fin_jeton > *debut { js.get(fin_jeton - 1).map(|j| j.1) } else { None };
        // Les mots du premier au dernier jeton de la case ; une case sans jeton n'en a aucun.
        let mots: Vec<String> = premier.zip(dernier).filter(|(a, b)| b >= a).into_iter().flat_map(|(a, b)| r[a..=b].iter().map(|m| m.texte.clone())).collect();
        out.push((c, mots));
    }
    out
}

/// Une date `JJ/MM/AAAA` (un mot) ou `JJ MM AAAA` (trois), en tete de `mots` : la date, et le nombre de mots pris.
pub(crate) fn date_en_tete(mots: &[String]) -> Option<(Jour, usize)> {
    if let Some(d) = mots.first().and_then(|m| crate::bulletin_lu::lire_date(m)) {
        return Some((d, 1));
    }
    let [j, m, a, ..] = mots else { return None };
    let ok = |t: &str, n: usize| t.len() == n && t.chars().all(|c| c.is_ascii_digit());
    if !(ok(j, 2) || ok(j, 1)) || !(ok(m, 2) || ok(m, 1)) || !ok(a, 4) {
        return None;
    }
    // Chaque nombre lu par sa zone (`socle::piece`).
    use socle::piece::{format, Zone};
    let annee = Zone::lue(a, format::AnneeEnChiffres).valeur()?.ok()?;
    let mois = Zone::lue(m, format::MoisEnChiffres).valeur()?;
    Zone::lue(j, format::JourDuMois(annee.mois(mois))).valeur().map(|d| (d, 3))
}

fn texte(mots: &[String]) -> Option<String> {
    let t = mots.join(" ").trim().to_string();
    (!t.is_empty()).then_some(t)
}

/// Un montant arrondi a l'euro (« 1 234 », « 480 ») : des chiffres, des blancs de milliers.
fn montant(mots: &[String]) -> Option<Montant> {
    let t: String = mots.concat();
    (!t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.')).then(|| crate::bulletin_lu::lire_montant(&t)).flatten()
}

/// Le NIR imprime en tete du rang : treize caracteres (chiffres, et 2A ou 2B pour un ne en Corse), puis sa cle de deux
/// chiffres ; la suite du rang est la raison sociale de l'employeur. (NIR, cle, nombre de mots pris.)
pub(crate) fn nir_en_tete(mots: &[String]) -> Option<(Nir, Option<String>, usize)> {
    let mut tout = String::new();
    let mut pris = 0;
    for m in mots {
        let t: String = m.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase();
        let chiffres = t.chars().all(|c| c.is_ascii_digit());
        let corse = t.chars().any(|c| c.is_ascii_digit()) && t.chars().all(|c| c.is_ascii_digit() || c == 'A' || c == 'B');
        if t.is_empty() || !(chiffres || corse) || tout.len() + t.len() > 15 {
            break;
        }
        tout.push_str(&t);
        pris += 1;
        if tout.len() == 15 {
            break;
        }
    }
    let (nir, cle) = Nir::et_sa_cle(&tout)?;
    // Ce qui n'est pas un NIR n'en ouvre pas le rang : le rang n'a pas de NIR en tete.
    match Nir::d_une_piece(nir) {
        Ok(n) => Some((n, cle.map(str::to_string), pris)),
        Err(_) => None,
    }
}

/// Une page : `None` si ce n'est pas un certificat d'emploi Congés Spectacles (son titre, la Caisse, ses rubriques de
/// contrat).
fn lire_page(p: &crate::releve::PageRelevee, page: usize) -> Option<PageCertificat> {
    let rangs = en_rangs(mots_de(p));
    let js: Vec<Vec<(String, usize)>> = rangs.iter().map(|r| jetons_du_rang(r)).collect();
    let titre = js.iter().position(|j| contient(j, "certificat d emploi"))?;
    if !js.iter().any(|j| contient(j, "conges spectacles")) || !js.iter().any(|j| contient(j, "nb jours ou cachets")) || !js.iter().any(|j| contient(j, "salaire brut")) {
        return None;
    }
    let mut c = Certificat {
        page,
        employeur: EmployeurLu::default(),
        compte: None,
        numero: None,
        identite: IdentiteDeclaree::default(),
        cle_nir: None,
        nom_usage: None,
        pseudonyme: None,
        nom_complet: None,
        adresse: Vec::new(),
        emploi: None,
        cadre: None,
        periode: None,
        nombre: None,
        base_conge: None,
        brut: None,
        signe_le: None,
    };
    let mut fautes: Vec<String> = Vec::new();
    // Le bloc d'adresse : les rangs au-dessus du titre, le premier est le nom.
    let titre_y = rangs[titre].iter().map(|m| m.y0).fold(Mesure::MAX, Mesure::min);
    let bloc: Vec<String> = rangs[..titre].iter().filter(|r| r.iter().all(|m| m.y0 < titre_y)).map(|r| r.iter().map(|m| m.texte.as_str()).collect::<Vec<_>>().join(" ")).collect();
    if let Some((nom, reste)) = bloc.split_first() {
        c.nom_complet = Some(nom.clone());
        c.adresse = reste.to_vec();
    }
    // Une case lue qui porte un caractere que rien ne dit ne se lit pas (ISO 32000-1, 9.10.2) : le bloc d'adresse, ou
    // les rubriques d'un rang.
    let cy_de = |u: &crate::releve::InconnuReleve| (u.rect.connue()[1] + u.rect.connue()[3]) * fabrique_pdf::mesure!("0.5");
    if let Some(u) = p.inconnus.iter().find(|u| u.rect.connue()[3] < titre_y) {
        fautes.push(u.phrase(page, "nom et adresse du salarié"));
    }
    for r in &rangs[titre..] {
        let lues: Vec<&str> = valeurs(r).iter().map(|(cle, _)| *cle).collect();
        if let (false, Some(u)) = (lues.is_empty(), p.inconnus.iter().find(|u| (cy_de(u) - r[0].cy).abs() <= TOLERANCE)) {
            fautes.push(u.phrase(page, &lues.join(", ")));
        }
    }
    let (mut debut, mut fin) = (None, None);
    for r in &rangs[titre..] {
        for (cle, v) in valeurs(r) {
            match cle {
                "siret" => {
                    let s: String = v.concat().chars().filter(char::is_ascii_digit).collect();
                    // Des chiffres qui ne font pas un SIRET : une faute de lecture, qui met la piece de cote.
                    c.employeur.siret = match (!s.is_empty()).then(|| droit::fiche::Siret::lire(&s)).transpose() {
                        Ok(s) => s,
                        Err(e) => {
                            fautes.push(e.phrase);
                            None
                        }
                    };
                }
                "compte" => c.compte = texte(&v).map(|t| documents::conges_spectacles::forme_adherent(&t)),
                "ce" => c.numero = texte(&v),
                "nir" => match nir_en_tete(&v) {
                    Some((nir, cle, pris)) => {
                        // La cle imprimee, quand c'est celle du NIR (`CleNir::du_nir`).
                        let cle = match &cle {
                            Some(k) => match droit::fiche::CleNir::du_nir(&nir).filter(|a| **a == **k) {
                                Some(a) => Some(a),
                                None => {
                                    fautes.push("la clé du NIR imprimé ne correspond pas à son numéro".into());
                                    continue;
                                }
                            },
                            None => None,
                        };
                        c.identite.nir = Some(nir);
                        c.cle_nir = cle;
                        c.employeur.raison_sociale = texte(&v[pris..]);
                    }
                    None => c.employeur.raison_sociale = texte(&v),
                },
                "nom" => c.identite.nom = texte(&v),
                "prenom" => c.identite.prenoms = texte(&v),
                "usage" => c.nom_usage = texte(&v),
                "pseudonyme" => c.pseudonyme = texte(&v),
                "emploi" => c.emploi = texte(&v),
                "cadre" => {
                    c.cadre = match jetons(&v.join(" ")).first().map(String::as_str) {
                        Some("oui") => Some(Cadre::si(true)),
                        Some("non") => Some(Cadre::si(false)),
                        _ => None,
                    }
                }
                "debut" => debut = date_en_tete(&v).map(|x| x.0),
                "fin" => {
                    if let Some((d, n)) = date_en_tete(&v) {
                        fin = Some(d);
                        let reste = &v[n..];
                        if let [x] = reste {
                            c.nombre = JoursOuCachetsLus::lus(x);
                        }
                    }
                }
                "base" => c.base_conge = montant(&v),
                "brut" => c.brut = montant(&v).map(Brut::dit),
                "date" => c.signe_le = v.first().and_then(|m| crate::bulletin_lu::lire_date(m)),
                _ => {}
            }
        }
    }
    if let (Some(d), Some(f)) = (debut, fin) {
        match Periode::du_au(d, f) {
            Ok(p) => c.periode = Some(p),
            Err(_) => fautes.push("la fin du travail précède son début".into()),
        }
    }
    let resultat = match (fautes.first(), c.manque()) {
        (Some(f), _) => Err((format!("certificat Congés Spectacles : {}", f), c)),
        (None, Some(m)) => Err((m, c)),
        (None, None) => Ok(c),
    };
    Some(PageCertificat { page, resultat })
}
