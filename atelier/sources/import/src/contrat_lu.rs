//! LE LECTEUR DES CONTRATS : ce qu'un contrat de travail deposé imprime, lu dans le texte de son PDF, le seul lecteur
//! de contrats du moteur. Un contrat a duree determinee ecrit ce qu'il engage (code du travail, art. L1242-12,
//! `atelier/reference/sources/code-du-travail/xml/L1242-12.xml`) : son terme (2°), l'emploi occupe (4°), l'intitule de
//! la convention collective (5°), le montant de la remuneration et ses composantes (7°). Le lecteur y cherche chaque
//! chose par ce qui l'annonce, dans la table livree `contrats-lecture-base.json` (sa `note` dit d'ou viennent ses
//! mots), et le travail par les libelles des lignes de paie (`bulletin_lu::Table::ligne_nommee`) :
//!
//! - l'employeur, apres « L'employeur : », jusqu'a la virgule ou la fin de la ligne ;
//! - la marque d'un contrat : un de ses titres (« Contrat d'engagement ») en tete d'une ligne, et aucune mention que seul
//!   un bulletin de paie imprime (« Total versé par l'employeur », code du travail, art. R3243-1, 14°) ;
//! - le Siret de l'employeur, apres « SIRET », comme celui d'un bulletin, sa cle juste ;
//! - le numero d'objet du spectacle, apres « Numéro d'objet … : », comme celui d'une AEM ;
//! - le numero de securite sociale du salarie, apres « Sécurité Sociale : », comme celui d'un bulletin ;
//! - l'emploi, apres « engagé(e) en qualité de », jusqu'a la ponctuation ou la fin de la ligne, tel qu'il s'imprime ;
//!   a cote, le metier du catalogue qu'il nomme, et lui seul (`droit::emplois::par_intitule`), le plus long debut qui
//!   en nomme un ;
//! - la convention, dans la phrase qui la nomme, ou apres « IDCC » (`droit::clauses::idcc_imprime`) ;
//! - le debut et la fin, apres « prend effet le » et « prend fin le », ou dans « du … au … » (« du 23 au 25 janvier
//!   2026 », « du 23/01/2026 au 25/01/2026 ») ;
//! - le travail : un nombre (ou « un », « une ») suivi du libelle d'une ligne de salaire (« 3 cachets de
//!   représentation »), et son prix quand il le suit (« à 150,00 € ») ; un nombre que la table dit un delai (« dans un
//!   délai de 24 heures ») n'est pas du travail ; une ligne de cachets a virgule (« 1,5 cachet ») reste une ligne,
//!   dont la quantite ne se lit pas ;
//! - le prix d'une unite ailleurs dans le texte : un montant que suivent « par » et une unite (« 150 € par cachet ») est
//!   le prix de la seule ligne de cette unite qui n'imprime pas le sien ;
//! - le brut total : un montant en euros que « brut » qualifie, juste apres lui (« 600 euros bruts ») ou le plus pres
//!   de lui avant lui dans sa phrase, qui n'est pas le prix d'une unite.
//!
//! Deux valeurs distinctes pour une meme chose n'en font aucune : rien ne se devine (regle 1), et la route la demande.

use droit::catalogue::{CodeDeRubrique, RegleDeRubrique, Unite};
use droit::emplois::Metier;
use droit::fiche::{Idcc, Nir, NumeroObjetSpectacle, Siret};
use engagement::ligne::QuantiteDeLigne;
use engagement::minima::ManqueAuMinimum;
use socle::date::Jour;
use socle::echec::R;
use socle::forme::Nombre;
use socle::grandeurs::{Montant, MontantUnitaire};

use crate::bulletin_lu::{self, jetons, lire_date, lire_nombre};

/// La table de lecture des contrats, livree.
pub const FICHIER_TABLE: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("contrats-lecture-base.json");

socle::donnee_livree! {
    /// LA TABLE TELLE QU'ELLE S'ECRIT (`contrats-lecture-base.json`) : chaque chose et les libelles qui l'annoncent.
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct TableEcrite {
        /// Les notes du fichier, pour qui le lit : le lecteur ne s'en sert pas.
        #[serde(rename = "quoi")]
        _quoi: String,
        #[serde(rename = "note")]
        _note: String,
        employeur: Vec<String>,
        titre: Vec<String>,
        bulletin: Vec<String>,
        siret: Vec<String>,
        objet: Vec<String>,
        nir: Vec<String>,
        emploi: Vec<String>,
        apres_emploi: Vec<String>,
        convention: Vec<String>,
        idcc: Vec<String>,
        debut: Vec<String>,
        fin: Vec<String>,
        apres_date: Vec<String>,
        du: Vec<String>,
        au: Vec<String>,
        prix: Vec<String>,
        euros: Vec<String>,
        brut: Vec<String>,
        net: Vec<String>,
        delai: Vec<String>,
        un: Vec<String>,
        par: Vec<String>,
        unites: UnitesEcrites,
    }
}

socle::donnee_livree! {
    /// LES MOTS QUI NOMMENT UNE UNITE DE TRAVAIL apres « par » (« 150 € par cachet »), unite par unite.
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct UnitesEcrites {
        cachet: Vec<String>,
        heure: Vec<String>,
        jour: Vec<String>,
        service: Vec<String>,
        semaine: Vec<String>,
        mois: Vec<String>,
    }
}

/// Des libelles, chacun en ses mots canoniques.
type Libelles = Vec<Vec<String>>;

/// LE LECTEUR : la table des contrats, celle des lignes de paie, et le catalogue livre (l'unite de chaque rubrique).
pub struct LecteurDeContrats {
    employeur: Libelles,
    /// Les titres d'un contrat (« Contrat d'engagement »), en tete d'une ligne.
    titre: Libelles,
    /// Les mentions que seul un bulletin de paie imprime (« Total versé par l'employeur »).
    bulletin: Libelles,
    /// Ce qui annonce le Siret de l'employeur (« SIRET »).
    siret: Libelles,
    /// Ce qui annonce le numero d'objet du spectacle (« Numéro d'objet France Travail du spectacle : »).
    objet: Libelles,
    /// Ce qui annonce le numero de securite sociale du salarie (« Sécurité Sociale : »).
    nir: Libelles,
    emploi: Libelles,
    /// Ce qui se passe entre le libelle de l'emploi et sa valeur (« de », « d' »).
    apres_emploi: Libelles,
    convention: Libelles,
    idcc: Libelles,
    debut: Libelles,
    fin: Libelles,
    /// Ce qui se passe entre le libelle d'une date et la date (« le »).
    apres_date: Libelles,
    du: Libelles,
    au: Libelles,
    prix: Libelles,
    euros: Libelles,
    brut: Libelles,
    net: Libelles,
    /// Ce qui dit que le nombre qui suit est une duree, pas du travail (« délai de »).
    delai: Libelles,
    /// Le nombre un, ecrit en lettres (« une prime »).
    un: Libelles,
    /// Ce qui dit qu'un montant est le prix d'une unite (« par »), et les mots de chaque unite qui le suivent.
    par: Libelles,
    unites: Vec<(Unite, Libelles)>,
    lignes: bulletin_lu::Table,
    rubriques: Vec<droit::catalogue::Rubrique>,
}

/// CE QU'UN CONTRAT IMPRIME, tel que le lecteur le lit : chaque chose absente quand elle ne se lit pas, ou se lit deux
/// fois differemment.
#[derive(Debug, Clone)]
pub struct ContratImprime {
    /// L'employeur, tel qu'il s'imprime.
    pub employeur: Option<String>,
    /// Il porte la marque d'un contrat : un de ses titres en tete d'une ligne, et aucune mention que seul un bulletin
    /// imprime.
    pub marque: bool,
    /// Le Siret de l'employeur, sa cle juste.
    pub siret: Option<Siret>,
    /// Le numero d'objet du spectacle.
    pub numero_objet: Option<NumeroObjetSpectacle>,
    /// Le numero de securite sociale du salarie, lu comme celui d'un bulletin (`bulletin_lu::nir_imprime` : sa cle,
    /// quand il l'imprime, verifiee) ; aucun : il ne l'imprime pas ; la faute : il l'imprime et il ne se lit pas.
    pub nir: Option<R<Nir>>,
    /// L'emploi, tel qu'il s'imprime (« Comédien »).
    pub emploi: Option<String>,
    /// Le metier du catalogue que l'emploi nomme, lui seul.
    pub metier: Option<Metier>,
    pub idcc: Option<Idcc>,
    /// Le premier jour, et le dernier : chacun absent quand il ne se lit pas, ou se lit deux fois differemment.
    pub debut: Option<Jour>,
    pub fin: Option<Jour>,
    /// Le travail, dans l'ordre du contrat : chaque ligne de salaire qu'il imprime, primes comprises.
    pub travail: Vec<TravailImprime>,
    /// Le brut total.
    pub brut: Option<Montant>,
}

/// UNE SORTE DE TRAVAIL QU'UN CONTRAT IMPRIME (« 3 cachets de représentation à 150,00 € ») : la rubrique dont il est
/// une ligne, sa quantite, et son prix d'une unite quand il l'imprime.
#[derive(Debug, Clone, PartialEq)]
pub struct TravailImprime {
    pub rubrique: CodeDeRubrique,
    /// Le libelle de la rubrique au catalogue.
    pub libelle: String,
    pub unite: Unite,
    pub regle: RegleDeRubrique,
    /// Son travail se declare en heures ou en cachets (`droit::catalogue::Rubrique::declaree_en`) : la ligne que le
    /// minimum d'une convention regarde.
    pub declaree: bool,
    /// La quantite ; ce qui empeche de la lire dans l'unite de la rubrique (des cachets a virgule,
    /// `ManqueAuMinimum::CachetsAVirgule`) : la ligne reste celle du contrat, et ne se compare pas.
    pub quantite: Result<QuantiteDeLigne, ManqueAuMinimum>,
    /// La quantite, telle qu'elle s'imprime : ce qui partage le brut quand le prix ne s'imprime pas.
    pub nombre: Nombre,
    pub prix: Option<MontantUnitaire>,
}

/// Un mot du contrat : tel qu'il s'imprime, canonique (`bulletin_lu::jetons`), colle au precedent (apres une
/// apostrophe), et premier de sa ligne.
#[derive(Debug, Clone)]
struct Mot {
    ecrit: String,
    canon: String,
    colle: bool,
    ligne_neuve: bool,
}

/// Ce qui se detache d'un mot : la ponctuation, et l'euro colle a son montant ; une virgule ou un point entre deux
/// chiffres reste dans le nombre (« 150,00 »).
const PONCTUATION: &[char] = &[',', ';', ':', '.', '(', ')', '«', '»', '"', '!', '?', '€', '*', '[', ']'];

/// Les morceaux d'un mot ecrit, chacun dit colle au precedent quand une apostrophe les separe (« d'Accordéoniste »).
fn morceaux(piece: &str) -> Vec<(String, bool)> {
    let cs: Vec<char> = piece.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut colle = false;
    for (i, &c) in cs.iter().enumerate() {
        let entre_chiffres = i > 0 && i + 1 < cs.len() && cs[i - 1].is_ascii_digit() && cs[i + 1].is_ascii_digit();
        if PONCTUATION.contains(&c) && !(entre_chiffres && matches!(c, ',' | '.')) {
            if !cur.is_empty() {
                out.push((std::mem::take(&mut cur), colle));
            }
            colle = false;
            out.push((c.to_string(), false));
        } else if matches!(c, '\'' | '\u{2019}' | '\u{2018}') {
            cur.push('\'');
            out.push((std::mem::take(&mut cur), colle));
            colle = true;
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push((cur, colle));
    }
    out
}

/// Les mots d'un texte, ligne par ligne.
/// Un mot d'un contrat en image : ce qui a une lettre ou un chiffre (`bulletin_lu::a_une_lettre_ou_un_chiffre`), et
/// l'euro que la reconnaissance detache de son montant (« 150,00 € ») : le prix d'un travail se lit par lui
/// (`LecteurDeContrats::en_euros`).
fn est_un_mot_du_contrat(texte: &str) -> bool {
    bulletin_lu::a_une_lettre_ou_un_chiffre(texte) || texte.contains('€')
}

/// LES LIGNES DE TEXTE D'UNE PAGE DE CONTRAT EN IMAGE, telles qu'on les lit : ses mots (`bulletin_lu::mots_de_l_image`),
/// ranges de haut en bas puis de gauche a droite. Une photo est souvent un peu penchee : un mot rejoint, parmi les
/// rangees deja ouvertes, celle dont la bande (du haut au bas de tous ses mots) recouvre le plus sa hauteur, quand elle
/// en recouvre plus de la moitie ; sinon il en ouvre une.
fn lignes_de_l_image(mots: &[bulletin_lu::MotSurImage<'_>]) -> Vec<String> {
    let mut mots = bulletin_lu::mots_de_l_image(mots, est_un_mot_du_contrat);
    mots.sort_by_key(|(_, b)| (b[1], b[0]));
    let mut rangees: Vec<([u32; 2], Vec<(String, [u32; 4])>)> = Vec::new();
    for (texte, b) in mots {
        let hauteur = b[3].saturating_sub(b[1]);
        let recouvre = |[haut, bas]: [u32; 2]| bas.min(b[3]).saturating_sub(haut.max(b[1]));
        let la_plus_proche = rangees.iter().enumerate().map(|(k, (bande, _))| (recouvre(*bande), k)).filter(|&(r, _)| 2 * r > hauteur).max_by_key(|&(r, k)| (r, std::cmp::Reverse(k)));
        match la_plus_proche {
            Some((_, k)) => {
                let (bande, r) = &mut rangees[k];
                *bande = [bande[0].min(b[1]), bande[1].max(b[3])];
                r.push((texte, b));
            }
            None => rangees.push(([b[1], b[3]], vec![(texte, b)])),
        }
    }
    rangees
        .into_iter()
        .map(|(_, mut r)| {
            r.sort_by_key(|(_, b)| b[0]);
            r.into_iter().map(|(t, _)| t).collect::<Vec<_>>().join(" ")
        })
        .collect()
}

fn mots_des_lignes<'a>(lignes: impl IntoIterator<Item = &'a str>) -> Vec<Mot> {
    let mut mots: Vec<Mot> = Vec::new();
    for ligne in lignes {
        let mut neuve = true;
        for piece in ligne.split(socle::texte::blanc).filter(|p| !p.is_empty()) {
            for (ecrit, colle) in morceaux(piece) {
                let canon = jetons(&ecrit).join(" ");
                let canon = if canon.is_empty() { ecrit.clone() } else { canon };
                if canon.trim().is_empty() {
                    continue;
                }
                mots.push(Mot { ecrit, canon, colle, ligne_neuve: neuve });
                neuve = false;
            }
        }
    }
    // Les milliers ecrits a part (« 1 200,00 ») ne font qu'un nombre.
    let mut i = 0;
    while i + 1 < mots.len() {
        let (a, b) = (&mots[i], &mots[i + 1]);
        let groupe = |t: &str| t.len() <= 3 && !t.is_empty() && t.chars().all(|c| c.is_ascii_digit());
        // Trois chiffres, et ses decimales quand il en a.
        let milliers = |t: &str| {
            let (ent, dec) = match t.split_once([',', '.']) {
                Some(deux) => deux,
                None => (t, ""),
            };
            ent.len() == 3 && ent.chars().all(|c| c.is_ascii_digit()) && dec.chars().all(|c| c.is_ascii_digit())
        };
        if groupe(&a.ecrit) && milliers(&b.ecrit) && !b.ligne_neuve {
            let ecrit = format!("{} {}", a.ecrit, b.ecrit);
            mots[i].canon = ecrit.clone();
            mots[i].ecrit = ecrit;
            mots.remove(i + 1);
        } else {
            i += 1;
        }
    }
    mots
}

/// Les mots canoniques d'un libelle de la table ; un libelle vide se refuse.
fn libelles(l: &[String], ou: &str) -> R<Libelles> {
    l.iter()
        .map(|x| {
            let m: Vec<String> = mots_des_lignes([x.as_str()]).into_iter().map(|m| m.canon).collect();
            if m.is_empty() {
                Err(socle::refus!("{} : {} : un libellé vide", FICHIER_TABLE, ou))
            } else {
                Ok(m)
            }
        })
        .collect()
}

/// Les mots `mots` a partir de `i` portent-ils le libelle `l` ?
fn porte(mots: &[Mot], i: usize, l: &[String]) -> bool {
    i + l.len() <= mots.len() && l.iter().enumerate().all(|(k, x)| mots[i + k].canon == *x)
}

/// Le plus long des libelles `ls` que portent les mots a partir de `i` : sa longueur.
fn porte_l_un(mots: &[Mot], i: usize, ls: &Libelles) -> Option<usize> {
    ls.iter().filter(|l| porte(mots, i, l)).map(Vec::len).max()
}

/// Les mots `de..a`, tels qu'ils s'impriment, un blanc entre deux sauf apres une apostrophe.
fn ecrits(mots: &[Mot]) -> String {
    let mut t = String::new();
    for m in mots {
        if !t.is_empty() && !m.colle {
            t.push(' ');
        }
        t.push_str(&m.ecrit);
    }
    t
}

/// Le rang du premier mot de `de..` qui finit ce qu'on lit (`finit`), ou la fin du texte quand aucun ne le finit.
fn jusqu_a(mots: &[Mot], de: usize, finit: impl Fn(usize) -> bool) -> usize {
    let mut k = de;
    while k < mots.len() && !finit(k) {
        k += 1;
    }
    k
}

/// Le rang du premier mot apres `i` qui ne porte aucun des libelles `ls` (« de », « le ») : ce qui se passe entre un
/// libelle et sa valeur.
fn passe(mots: &[Mot], i: usize, ls: &Libelles) -> usize {
    let mut k = i;
    while let Some(n) = porte_l_un(mots, k, ls) {
        k += n;
    }
    k
}

/// Le mot est-il une ponctuation qui clot ce qui le precede (une valeur, une phrase) ?
fn clot(m: &Mot) -> bool {
    matches!(m.ecrit.as_str(), "," | ";" | "." | "(" | ")" | "«" | "»" | "!" | "?" | "[" | "]")
}

/// LES VALEURS QU'ANNONCENT LES LIBELLES `ls` (un numero : de securite sociale, un Siret, un numero d'objet) : apres
/// chacun, les groupes qui le suivent sur sa ligne, colles, au plus `max` caracteres ; un groupe a un chiffre et n'a que
/// des lettres ou des chiffres ASCII (« 2A »), une ponctuation le finit. Un libelle qu'aucun groupe ne suit (« régime
/// général de la Sécurité Sociale ») n'annonce rien.
fn groupes_apres(mots: &[Mot], ls: &Libelles, max: usize) -> Vec<String> {
    let mut lus = Vec::new();
    for i in 0..mots.len() {
        let Some(n) = porte_l_un(mots, i, ls) else { continue };
        let mut ecrit = String::new();
        for (k, m) in mots.iter().enumerate().skip(i + n) {
            let groupe: String = m.ecrit.chars().filter(|c| !c.is_whitespace()).collect();
            let en_est = (k == i + n || !m.ligne_neuve) && groupe.chars().any(|c| c.is_ascii_digit()) && groupe.chars().all(|c| c.is_ascii_alphanumeric());
            if !en_est || ecrit.len() + groupe.len() > max {
                break;
            }
            ecrit.push_str(&groupe);
        }
        if !ecrit.is_empty() {
            lus.push(ecrit);
        }
    }
    lus
}

/// La premiere valeur de `valeurs` si toutes sont egales ; rien sinon, ou sans valeur.
fn une_seule<T: PartialEq>(valeurs: Vec<T>) -> Option<T> {
    let mut it = valeurs.into_iter();
    let premiere = it.next()?;
    let mut reste = it;
    reste.all(|x| x == premiere).then_some(premiere)
}

impl LecteurDeContrats {
    /// Le lecteur livre (`logiciel/donnees/contrats-lecture-base.json`, la table de lecture des bulletins, le catalogue).
    pub fn livre() -> R<LecteurDeContrats> {
        static CACHE: std::sync::OnceLock<std::sync::Arc<TableEcrite>> = std::sync::OnceLock::new();
        let t = socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/contrats-lecture-base.json"), socle::du_logiciel!("La table de lecture des contrats ne se lit pas."), Ok)?;
        Ok(LecteurDeContrats {
            employeur: libelles(&t.employeur, "employeur")?,
            titre: libelles(&t.titre, "titre")?,
            bulletin: libelles(&t.bulletin, "bulletin")?,
            siret: libelles(&t.siret, "siret")?,
            objet: libelles(&t.objet, "objet")?,
            nir: libelles(&t.nir, "nir")?,
            emploi: libelles(&t.emploi, "emploi")?,
            apres_emploi: libelles(&t.apres_emploi, "apres_emploi")?,
            convention: libelles(&t.convention, "convention")?,
            idcc: libelles(&t.idcc, "idcc")?,
            debut: libelles(&t.debut, "debut")?,
            fin: libelles(&t.fin, "fin")?,
            apres_date: libelles(&t.apres_date, "apres_date")?,
            du: libelles(&t.du, "du")?,
            au: libelles(&t.au, "au")?,
            prix: libelles(&t.prix, "prix")?,
            euros: libelles(&t.euros, "euros")?,
            brut: libelles(&t.brut, "brut")?,
            net: libelles(&t.net, "net")?,
            delai: libelles(&t.delai, "delai")?,
            un: libelles(&t.un, "un")?,
            par: libelles(&t.par, "par")?,
            unites: vec![
                (Unite::Cachet, libelles(&t.unites.cachet, "unites.cachet")?),
                (Unite::Heure, libelles(&t.unites.heure, "unites.heure")?),
                (Unite::Jour, libelles(&t.unites.jour, "unites.jour")?),
                (Unite::Service, libelles(&t.unites.service, "unites.service")?),
                (Unite::Semaine, libelles(&t.unites.semaine, "unites.semaine")?),
                (Unite::Mois, libelles(&t.unites.mois, "unites.mois")?),
            ],
            lignes: bulletin_lu::Table::livree()?,
            rubriques: droit::catalogue::livrees()?,
        })
    }

    /// LE CONTRAT QU'UN PDF IMPRIME, de son releve (`releve::du_pdf`, qui dit d'un PDF qu'il ne s'ouvre pas) ; rien : le
    /// PDF n'a pas de texte (un scan, une photo).
    pub fn lire_le_releve(&self, releve: &crate::releve::Releve) -> R<Option<ContratImprime>> {
        let mut lignes: Vec<String> = Vec::new();
        for page in &releve.releve.pages {
            let mut derniere: Option<usize> = None;
            for m in &page.mots {
                if derniere != Some(m.ligne) || lignes.is_empty() {
                    lignes.push(String::new());
                }
                let l = lignes.last_mut().expect("une ligne vient d'être ouverte");
                if !l.is_empty() {
                    l.push(' ');
                }
                l.push_str(&m.texte);
                derniere = Some(m.ligne);
            }
        }
        if lignes.iter().all(|l| l.trim().is_empty()) {
            return Ok(None);
        }
        self.lire_le_texte(lignes.iter().map(String::as_str)).map(Some)
    }

    /// LE CONTRAT QU'IMPRIME UNE IMAGE (une photo, un scan, un PDF sans texte), par les mots qu'on a reconnus sur ses
    /// pages (`pages`, page apres page), ranges en lignes (`lignes_de_l_image`) et lus comme le texte d'un PDF ; rien :
    /// aucun mot ne s'y lit.
    pub fn lire_sur_image(&self, pages: &[Vec<bulletin_lu::MotSurImage<'_>>]) -> R<Option<ContratImprime>> {
        let lignes: Vec<String> = pages.iter().flat_map(|p| lignes_de_l_image(p)).collect();
        if lignes.iter().all(|l| l.trim().is_empty()) {
            return Ok(None);
        }
        self.lire_le_texte(lignes.iter().map(String::as_str)).map(Some)
    }

    /// LE CONTRAT QUE CES LIGNES DE TEXTE IMPRIMENT.
    pub fn lire_le_texte<'a>(&self, lignes: impl IntoIterator<Item = &'a str>) -> R<ContratImprime> {
        let mots = mots_des_lignes(lignes);
        let (travail, mut prix_lus) = self.travail(&mots)?;
        let mut uniques: Vec<TravailImprime> = Vec::new();
        for t in travail {
            if !uniques.contains(&t) {
                uniques.push(t);
            }
        }
        // Un prix d'une unite (« 150 € par cachet ») est celui de la seule ligne de cette unite qui n'imprime pas le
        // sien ; plusieurs lignes de cette unite, ou deux prix distincts : aucune ne le prend, et le prix se demande.
        let par_unite = self.prix_par_unite(&mots, &prix_lus);
        for (unite, _) in &self.unites {
            let prix = une_seule(par_unite.iter().filter(|(_, u, _)| u == unite).map(|(_, _, p)| *p).collect());
            let mut sans_prix = uniques.iter_mut().filter(|t| t.unite == *unite && t.prix.is_none());
            if let (Some(p), Some(t), None) = (prix, sans_prix.next(), sans_prix.next()) {
                t.prix = Some(p);
            }
        }
        prix_lus.extend(par_unite.iter().map(|(i, _, _)| *i));
        let (emploi, metier) = self.emploi(&mots)?;
        let (debut, fin) = self.periode(&mots);
        Ok(ContratImprime {
            employeur: self.employeur(&mots),
            marque: self.marque(&mots),
            siret: self.siret(&mots),
            numero_objet: self.numero_objet(&mots),
            nir: self.nir(&mots),
            emploi,
            metier,
            idcc: self.convention(&mots)?,
            debut,
            fin,
            travail: uniques,
            brut: self.brut(&mots, &prix_lus),
        })
    }

    /// L'employeur : apres son libelle, jusqu'a la virgule ou la fin de la ligne.
    fn employeur(&self, mots: &[Mot]) -> Option<String> {
        let mut lus = Vec::new();
        for i in 0..mots.len() {
            let Some(n) = porte_l_un(mots, i, &self.employeur) else { continue };
            let debut = i + n;
            let fin = jusqu_a(mots, debut, |k| (k > debut && mots[k].ligne_neuve) || matches!(mots[k].ecrit.as_str(), "," | ";" | "." | "(" | "—" | "–"));
            if fin > debut {
                lus.push(ecrits(&mots[debut..fin]));
            }
        }
        une_seule(lus)
    }

    /// LE NIR DU SALARIE, lu comme celui d'un bulletin (`bulletin_lu::nir_imprime` : treize caracteres, ou quinze dont la
    /// cle, verifiee) apres son libelle (`groupes_apres`) ; aucun : il ne l'imprime pas ; la faute : il l'imprime et il
    /// ne se lit pas, ou il en imprime deux distincts.
    fn nir(&self, mots: &[Mot]) -> Option<R<Nir>> {
        let lus: Vec<R<Nir>> = groupes_apres(mots, &self.nir, 15).iter().map(|e| bulletin_lu::nir_imprime(e).map(|(nir, _)| nir)).collect();
        if lus.is_empty() {
            return None;
        }
        let lus: R<Vec<Nir>> = lus.into_iter().collect();
        Some(lus.and_then(|l| une_seule(l).ok_or_else(|| socle::refus!("il imprime deux numéros de sécurité sociale différents"))))
    }

    /// LE SIRET DE L'EMPLOYEUR apres son libelle (`groupes_apres`), lu comme celui d'un bulletin
    /// (`bulletin_lu::siret_imprime`), et sa cle de Luhn juste (`Siret::cle_juste`) ; un Siret qui ne se lit pas n'en est
    /// pas un, deux Siret distincts n'en font aucun.
    fn siret(&self, mots: &[Mot]) -> Option<Siret> {
        une_seule(groupes_apres(mots, &self.siret, Siret::LONGUEUR).iter().filter_map(|e| bulletin_lu::siret_imprime(e).ok().filter(Siret::cle_juste)).collect())
    }

    /// LE NUMERO D'OBJET apres son libelle (`groupes_apres`), lu comme celui d'une AEM (`documents::aer::objet_de_la_piece`) ;
    /// un numero hors de sa forme n'en est pas un, deux numeros distincts n'en font aucun.
    fn numero_objet(&self, mots: &[Mot]) -> Option<NumeroObjetSpectacle> {
        une_seule(groupes_apres(mots, &self.objet, NumeroObjetSpectacle::LONGUEUR).iter().filter_map(|e| documents::aer::objet_de_la_piece(Some(e))).collect())
    }

    /// LA MARQUE D'UN CONTRAT : une ligne qui commence par un de ses titres (`titre`), et aucune mention que seul un
    /// bulletin de paie imprime (`bulletin`).
    fn marque(&self, mots: &[Mot]) -> bool {
        let titre = (0..mots.len()).any(|i| mots[i].ligne_neuve && porte_l_un(mots, i, &self.titre).is_some());
        let bulletin = (0..mots.len()).any(|i| porte_l_un(mots, i, &self.bulletin).is_some());
        titre && !bulletin
    }

    /// L'emploi et le metier qu'il nomme : apres son libelle (et « de », « d' »), le plus long debut de sa valeur qui
    /// nomme un seul metier du catalogue ; plusieurs metiers distincts dans le contrat n'en font aucun.
    fn emploi(&self, mots: &[Mot]) -> R<(Option<String>, Option<Metier>)> {
        let mut lus: Vec<(String, Option<Metier>)> = Vec::new();
        for i in 0..mots.len() {
            let Some(n) = porte_l_un(mots, i, &self.emploi) else { continue };
            let debut = passe(mots, i + n, &self.apres_emploi);
            let fin = jusqu_a(mots, debut, |k| (k > debut && mots[k].ligne_neuve) || clot(&mots[k]) || mots[k].ecrit == ":");
            if fin <= debut {
                continue;
            }
            // Le plus long debut de la valeur qui nomme un metier ; aucun : la valeur entiere, sans metier.
            let mut trouve = None;
            for f in (debut + 1..=fin).rev() {
                let texte = ecrits(&mots[debut..f]);
                if let Some((m, _)) = droit::emplois::par_intitule(&texte)? {
                    trouve = Some((texte, Some(m)));
                    break;
                }
            }
            lus.push(match trouve {
                Some(lu) => lu,
                None => (ecrits(&mots[debut..fin]), None),
            });
        }
        // L'emploi tel qu'il s'imprime : celui qui nomme le metier trouve, sinon le seul qui s'imprime.
        let metiers: Vec<_> = lus.iter().filter_map(|(_, m)| m.as_ref().map(|m| m.code.clone())).collect();
        let ecrits_lus: Vec<String> = lus.iter().map(|(e, _)| e.clone()).collect();
        match une_seule(metiers) {
            Some(code) => Ok(lus.into_iter().find_map(|(e, m)| m.filter(|m| m.code == code).map(|m| (Some(e), Some(m)))).ok_or_else(|| socle::refus!("{} : le métier lu ne se retrouve pas", FICHIER_TABLE).reclasser(socle::echec::Classe::DefautDuLogiciel))?),
            None => Ok((une_seule(ecrits_lus), None)),
        }
    }

    /// La convention : dans chaque phrase qui la nomme (son IDCC, sinon son nom entre guillemets, sinon la suite de la
    /// phrase), et apres chaque « IDCC ».
    fn convention(&self, mots: &[Mot]) -> R<Option<Idcc>> {
        let mut lues = Vec::new();
        for i in 0..mots.len() {
            if let Some(n) = porte_l_un(mots, i, &self.convention) {
                let fin = jusqu_a(mots, i + n, |k| mots[k].ecrit == ".");
                let phrase = &mots[i + n..fin];
                let entre = phrase.iter().position(|m| m.ecrit == "«").and_then(|a| phrase[a..].iter().position(|m| m.ecrit == "»").map(|b| &phrase[a + 1..a + b]));
                let lue = match droit::clauses::idcc_imprime(&ecrits(phrase))? {
                    Some(x) => Some(x),
                    None => match entre {
                        Some(nom) => droit::clauses::idcc_nomme(&ecrits(nom))?,
                        None => None,
                    },
                };
                lues.extend(lue);
            } else if porte_l_un(mots, i, &self.idcc).is_some() {
                let fin = (i + 4).min(mots.len());
                lues.extend(droit::clauses::idcc_imprime(&ecrits(&mots[i..fin]))?);
            }
        }
        Ok(une_seule(lues))
    }

    /// Une date a partir du mot `i` : « 23/01/2026 », ou « 23 janvier 2026 » (« 1er ») ; avec ce qu'elle prend de mots.
    /// `partielle` : le seul numero du jour (« du 23 au 25 janvier 2026 »).
    fn date(mots: &[Mot], i: usize) -> Option<(DateLue, usize)> {
        let m = mots.get(i)?;
        if let Some(j) = lire_date(&m.ecrit) {
            return Some((DateLue::Entiere(j), 1));
        }
        // « 1er » : le numero du jour, sans son suffixe.
        let chiffres = match m.canon.strip_suffix("er") {
            Some(c) => c,
            None => m.canon.as_str(),
        };
        let jour: u32 = chiffres.parse().ok().filter(|j| (1..=31).contains(j))?;
        let mois = mots.get(i + 1).and_then(|x| socle::mois::MoisDeLAnnee::TOUS.iter().find(|n| jetons(n.nom(socle::mois::Graphie::Accentuee)).concat() == x.canon));
        match mois {
            Some(mois) => {
                let an = mots.get(i + 2)?;
                if an.ecrit.len() != 4 || !an.ecrit.chars().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                let j = lire_date(&format!("{:02}/{:02}/{}", jour, mois.numero(), an.ecrit))?;
                Some((DateLue::Entiere(j), 3))
            }
            None => Some((DateLue::Partielle(jour), 1)),
        }
    }

    /// Le debut et la fin, dits par leurs libelles ou par « du … au … » : deux debuts (ou deux fins) distincts n'en font
    /// aucun, et la route le demande.
    fn periode(&self, mots: &[Mot]) -> (Option<Jour>, Option<Jour>) {
        let (mut debuts, mut fins): (Vec<Jour>, Vec<Jour>) = (Vec::new(), Vec::new());
        let apres = |i: usize| passe(mots, i, &self.apres_date);
        for i in 0..mots.len() {
            if let Some(n) = porte_l_un(mots, i, &self.debut) {
                if let Some((DateLue::Entiere(j), _)) = Self::date(mots, apres(i + n)) {
                    debuts.push(j);
                }
            } else if let Some(n) = porte_l_un(mots, i, &self.fin) {
                if let Some((DateLue::Entiere(j), _)) = Self::date(mots, apres(i + n)) {
                    fins.push(j);
                }
            } else if let Some(n) = porte_l_un(mots, i, &self.du) {
                let Some((d, nd)) = Self::date(mots, i + n) else { continue };
                let Some(na) = porte_l_un(mots, i + n + nd, &self.au) else { continue };
                let Some((DateLue::Entiere(f), _)) = Self::date(mots, i + n + nd + na) else { continue };
                let d = match d {
                    DateLue::Entiere(d) => Some(d),
                    DateLue::Partielle(jour) => lire_date(&format!("{:02}{}", jour, &f.jj_mm_aaaa()[2..])),
                };
                if let Some(d) = d {
                    debuts.push(d);
                    fins.push(f);
                }
            }
        }
        (une_seule(debuts), une_seule(fins))
    }

    /// Un montant en euros a partir du mot `i` : le nombre, et ce qu'il prend de mots avec son euro.
    fn en_euros(&self, mots: &[Mot], i: usize) -> Option<(Nombre, usize)> {
        let n = lire_nombre(&mots.get(i)?.ecrit)?;
        let e = porte_l_un(mots, i + 1, &self.euros)?;
        Some((n, 1 + e))
    }

    /// LE TRAVAIL : chaque nombre suivi du libelle d'une ligne de salaire ; et les rangs des montants qui en sont le prix.
    fn travail(&self, mots: &[Mot]) -> R<(Vec<TravailImprime>, Vec<usize>)> {
        let mut travail = Vec::new();
        let mut prix_lus = Vec::new();
        let mut i = 0;
        while i < mots.len() {
            // Un nombre en chiffres, ou le nombre un en lettres (« une prime ») ; qu'un delai annonce (« délai de 24
            // heures ») n'est pas du travail.
            let nombre = match (lire_nombre(&mots[i].ecrit), porte_l_un(mots, i, &self.un)) {
                (Some(n), _) => Some(n),
                (None, Some(1)) => lire_nombre("1"),
                (None, _) => None,
            };
            let annonce_un_delai = self.delai.iter().any(|l| l.len() <= i && porte(mots, i - l.len(), l));
            let Some(nombre) = nombre.filter(|_| !annonce_un_delai) else {
                i += 1;
                continue;
            };
            // Le plus long libelle qui suit, jusqu'a la ponctuation.
            let borne = jusqu_a(mots, i + 1, |k| clot(&mots[k]) || mots[k].ecrit == ":" || mots[k].ecrit == "€").min(i + 9);
            let mut lue = None;
            for f in (i + 2..=borne).rev() {
                if let Some(code) = self.lignes.ligne_nommee(&ecrits(&mots[i + 1..f])).and_then(|l| l.rubrique.clone()) {
                    lue = Some((code, f));
                    break;
                }
            }
            let Some((code, f)) = lue else {
                i += 1;
                continue;
            };
            // Une rubrique que la table des lignes rend et que le catalogue livre ignore : les deux fichiers livres ne
            // s'accordent pas.
            let Some(r) = self.rubriques.iter().find(|r| r.code == code) else {
                return Err(socle::refus!(socle::du_logiciel!("La table de lecture des lignes rend la rubrique {}, que le catalogue livré n'a pas."), code).reclasser(socle::echec::Classe::DefautDuLogiciel));
            };
            // Une ligne de salaire : ni un defraiement, ni un pourcentage.
            if !r.soumis {
                i = f;
                continue;
            }
            let quantite = match QuantiteDeLigne::imprimee(r.unite, nombre) {
                Ok(Some(q)) => Ok(q),
                Ok(None) => {
                    i = f;
                    continue;
                }
                // Le seul refus de la lecture : des cachets a virgule, qui ne sont pas un nombre de cachets.
                Err(_) => Err(ManqueAuMinimum::CachetsAVirgule),
            };
            let mut prix = None;
            let mut suite = f;
            if let Some(n) = porte_l_un(mots, f, &self.prix) {
                if let Some((p, e)) = self.en_euros(mots, f + n) {
                    prix = Some(p.grandeur::<MontantUnitaire>());
                    prix_lus.push(f + n);
                    suite = f + n + e;
                }
            }
            travail.push(TravailImprime { rubrique: code, libelle: r.libelle.clone(), unite: r.unite, regle: r.regle(), declaree: r.declaree_en().is_some(), quantite, nombre, prix });
            i = suite;
        }
        Ok((travail, prix_lus))
    }

    /// LES PRIX D'UNE UNITE : chaque montant en euros que « par » et le nom d'une unite suivent (« 150 € par
    /// cachet », « 150 € bruts par cachet »), qui n'est pas deja le prix d'une ligne (`prix_lus`) : son rang, l'unite,
    /// et le prix. Un montant que « net » qualifie n'est pas un prix brut : il n'en donne aucun, et le prix se demande.
    fn prix_par_unite(&self, mots: &[Mot], prix_lus: &[usize]) -> Vec<(usize, Unite, MontantUnitaire)> {
        let mut lus = Vec::new();
        for i in (0..mots.len()).filter(|i| !prix_lus.contains(i)) {
            let Some((n, pris)) = self.en_euros(mots, i) else { continue };
            let (qualifie, apres) = self.qualifie_brut(mots, i, pris);
            if qualifie == Some(false) {
                continue;
            }
            let Some(p) = porte_l_un(mots, apres, &self.par) else { continue };
            if let Some(u) = self.unites.iter().find(|(_, ls)| porte_l_un(mots, apres + p, ls).is_some()).map(|(u, _)| *u) {
                lus.push((i, u, n.grandeur::<MontantUnitaire>()));
            }
        }
        lus
    }

    /// CE QUI QUALIFIE LE MONTANT AU RANG `i` (de `pris` mots) : brut (oui), net (non), ou rien, lu dans le mot qui le
    /// suit (« 600 euros bruts ») puis, a defaut, le plus pres avant lui dans sa phrase ; et le rang qui suit le montant
    /// et le mot qui le qualifie apres lui.
    fn qualifie_brut(&self, mots: &[Mot], i: usize, pris: usize) -> (Option<bool>, usize) {
        let apres = i + pris;
        match (porte_l_un(mots, apres, &self.brut), porte_l_un(mots, apres, &self.net)) {
            (Some(b), _) => return (Some(true), apres + b),
            (None, Some(n)) => return (Some(false), apres + n),
            (None, None) => {}
        }
        for k in (i.saturating_sub(8)..i).rev() {
            if mots[k].ecrit == "." {
                break;
            }
            if porte_l_un(mots, k, &self.brut).is_some() {
                // « S'y ajoutent, hors brut, 80,00 € de repas » : ce qui est hors du brut n'en est pas.
                let hors = k.checked_sub(1).is_some_and(|h| mots[h].canon == "hors");
                return (if hors { None } else { Some(true) }, apres);
            }
            if porte_l_un(mots, k, &self.net).is_some() {
                return (Some(false), apres);
            }
        }
        (None, apres)
    }

    /// LE BRUT TOTAL : chaque montant en euros que « brut » qualifie (`qualifie_brut`) et qui n'est pas un prix ; deux
    /// montants distincts n'en font aucun.
    fn brut(&self, mots: &[Mot], prix_lus: &[usize]) -> Option<Montant> {
        let mut lus = Vec::new();
        for i in 0..mots.len() {
            if prix_lus.contains(&i) {
                continue;
            }
            let Some((n, pris)) = self.en_euros(mots, i) else { continue };
            if self.qualifie_brut(mots, i, pris).0 == Some(true) {
                lus.push(n.grandeur::<Montant>());
            }
        }
        une_seule(lus)
    }
}

/// Une date lue : entiere, ou le seul numero de son jour, que la date qui la suit complete.
enum DateLue {
    Entiere(Jour),
    Partielle(u32),
}
