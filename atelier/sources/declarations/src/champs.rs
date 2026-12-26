//! Ce qu'est une fiche : les champs, leur forme, et ce qui
//! les rend valides. Seule la part que l'accueil lit est portee : la
//! description des champs, la forme lisible comblee et les anomalies d'une
//! fiche (`verifier_fiche`).
//!
//! La table des champs est `donnees/champs-base.json` : une seule source, lue dans sa forme (`Table`). Chaque champ y
//! porte, en `note`, son commentaire. Elle juge une fiche typee (`droit::fiche::FicheSaisie`), telle que sa porte l'a lue
//! (`lire_cases`) : ce que chaque case ecrit (`MotEcrit`) ; les fautes de ses cases, que leur type a refusees a la porte,
//! se disent a cote (`des_fautes`). Aucun texte tape ne se relit apres la porte.
//!
//! **Les majuscules sans accents ne se saisissent PAS.** Les formats
//! declaratifs (AEM, DPAE, DSN) sont a largeur fixe et n'acceptent pas les
//! accents : `salaries.json` porte `MARTIN CLAIRE`, `AVALLON`. Mais un
//! contrat imprime « 2 rue des Lilas ». L'humain ecrit « Béjart Duparc » ;
//! c'est le programme qui fabrique `BEJART DUPARC`. Ce module ne corrige rien
//! en silence : il montre la forme declaree a cote de la forme lisible.


use serde::{Deserialize, Serialize};

use droit::fiche::{
    dit, CaseDeFiche, CaseEntreprise, CasePieceSalarie, CaseSalarie, CaseSpectacle, ChampsEntreprise, ChampsSalarie, ChampsSpectacle, FicheSaisie,
    Lue as _, MotEcrit, NomDeCase, NomDeFiche, SorteDeCase,
};
use droit::natures::RubriqueDeLaNorme;
use socle::date::{Jour, JourDeLaSemaine};
use socle::echec::Echec;
use socle::texte::sans_accent;

use droit::cases_des_fiches::{table, Champ, FicheAJuger};

type R<T> = Result<T, Echec>;

// ------------------------------------------------------- les outils de texte

pub(crate) use socle::texte::{blanc as espace, strip};

/// Les chiffres, et ceux que Unicode range avec eux.
pub fn est_chiffre(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '\u{b2}' | '\u{b3}' | '\u{b9}') || (c.is_numeric() && !c.is_alphabetic() && !matches!(c, '\u{bc}'..='\u{be}' | '\u{2150}'..='\u{218f}'))
}

pub fn tous_chiffres(s: &str) -> bool {
    !s.is_empty() && s.chars().all(est_chiffre)
}

/// Chaque mot avec sa première lettre en capitale, le reste en minuscules.
pub fn titre(s: &str) -> String {
    let mut out = String::new();
    let mut precedent_cased = false;
    for c in s.chars() {
        let cased = c.is_lowercase() || c.is_uppercase();
        if cased {
            if precedent_cased {
                out.extend(c.to_lowercase());
            } else {
                out.extend(c.to_uppercase());
            }
        } else {
            out.push(c);
        }
        precedent_cased = cased;
    }
    out
}

/// Les mots-outils d'un nom de lieu, qui s'ecrivent en minuscules hors de la tete (« rue des Tisserands »,
/// « Saint-Didier-au-Mont-d'Or ») ; les pieces declarees l'ecrivent en capitales.
const MOTS_OUTILS: &[&str] = &["de", "des", "du", "la", "le", "les", "et", "en", "au", "aux", "sur", "sous", "lès", "lez"];

/// Un nom de lieu (adresse, commune) ecrit en capitales, en lisible : `titre`, puis les mots-outils en minuscules sauf
/// le premier, et l'elision (« d' », « l' ») de meme.
pub fn lieu_lisible(s: &str) -> String {
    let t = titre(s);
    let mut out = String::new();
    let mut mot = String::new();
    let mut premier = true;
    let pousser = |mot: &mut String, out: &mut String, premier: &mut bool| {
        if mot.is_empty() {
            return;
        }
        let bas = mot.to_lowercase();
        if !*premier && MOTS_OUTILS.contains(&bas.as_str()) {
            out.push_str(&bas);
        } else if !*premier && (bas.starts_with("d'") || bas.starts_with("l'")) && mot.chars().count() > 2 {
            let mut c = mot.chars();
            out.extend(c.next().into_iter().flat_map(char::to_lowercase));
            out.extend(c);
        } else {
            out.push_str(mot);
        }
        *premier = false;
        mot.clear();
    };
    for c in t.chars() {
        if c == ' ' || c == '-' {
            pousser(&mut mot, &mut out, &mut premier);
            out.push(c);
        } else {
            mot.push(c);
        }
    }
    pousser(&mut mot, &mut out, &mut premier);
    out
}

/// `sans_accents` : NFD, marques retirees.
pub fn sans_accents(s: &str) -> String {
    sans_accent(s)
}

/// `texte[a:b]`, sur les caracteres.
fn tranche(s: &str, a: usize, b: usize) -> String {
    s.chars().skip(a).take(b.saturating_sub(a)).collect()
}


/// Une date ISO : AAAA-MM-JJ, AAAAMMJJ, et les semaines ISO.
fn date_iso(s: &str) -> Option<Jour> {
    if !s.is_ascii() {
        return None;
    }
    let b = s.as_bytes();
    let chiffres = |a: usize, n: usize| -> Option<u32> {
        let x = b.get(a..a + n)?;
        if x.iter().all(u8::is_ascii_digit) {
            x.iter().try_fold(0u32, |n, c| n.checked_mul(10)?.checked_add(u32::from(c - b'0')))
        } else {
            None
        }
    };
    // L'annee, le mois et le jour, chacun lu par sa zone (`socle::piece`).
    use socle::piece::{format, Zone};
    let zone = |a: usize| s.get(a..a + 2);
    let annee = Zone::lue(s.get(0..4)?, format::AnneeEnChiffres).valeur()?.ok()?;
    let mut p = 4;
    let sep = b.get(p) == Some(&b'-');
    if sep {
        p += 1;
    }
    if b.get(p) == Some(&b'W') {
        p += 1;
        let semaine = chiffres(p, 2)?;
        p += 2;
        let jour = if p == b.len() {
            1
        } else {
            if sep {
                if b.get(p) != Some(&b'-') {
                    return None;
                }
                p += 1;
            }
            let j = chiffres(p, 1)?;
            p += 1;
            j
        };
        if p != b.len() || semaine < 1 || !(1..=7).contains(&jour) {
            return None;
        }
        // Le lundi de la semaine 1 est celui de la semaine du 4 janvier.
        use socle::date::Duree;
        let quatre = annee.janvier().jour(4)?;
        let lundi1 = (0..7).filter_map(|k| quatre.avant(Duree::jours(k)).ok()).find(|j| j.jour_de_la_semaine() == JourDeLaSemaine::Lundi)?;
        // Une annee compte 53 semaines si elle commence un jeudi, ou un
        // mercredi quand elle est bissextile ; 52 sinon.
        let premier = annee.premier_jour().jour_de_la_semaine();
        let semaines = if premier == JourDeLaSemaine::Jeudi || (premier == JourDeLaSemaine::Mercredi && annee.bissextile()) { 53 } else { 52 };
        if semaine > semaines {
            return None;
        }
        return lundi1.apres(Duree::jours((semaine - 1) * 7 + jour - 1)).ok();
    }
    let mois = Zone::lue(zone(p)?, format::MoisEnChiffres).valeur()?;
    p += 2;
    if sep {
        if b.get(p) != Some(&b'-') {
            return None;
        }
        p += 1;
    }
    let jour = Zone::lue(zone(p)?, format::JourDuMois(annee.mois(mois))).valeur()?;
    p += 2;
    if p != b.len() {
        return None;
    }
    Some(jour)
}

// ------------------------------------------------------------ normalisation

const SEPARATEURS: &str = " -'.";
const CIVILITES: [&str; 6] = ["MONSIEUR ", "M ", "MADAME ", "MME ", "MLLE ", "MR "];

/// `EQUIVALENTS` : ce que l'on tape n'est pas ce que la norme lit.
fn equivalent(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{2019}' | '\u{2018}' | '\u{02bc}' | '\u{0060}' | '\u{00b4}' | '\u{2032}' => "'",
        '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2212}' => "-",
        '\u{00c6}' | '\u{00e6}' => "AE",
        '\u{0152}' | '\u{0153}' => "OE",
        '\u{00df}' => "SS",
        '\u{00d8}' | '\u{00f8}' => "O",
        '\u{00a0}' | '\u{202f}' | '\u{00b0}' => " ",
        _ => return None,
    })
}

/// Capitales sans accents, signes ramenes a l'ASCII,
/// separateurs isoles.
fn ponctuation_propre(texte: &str, identite: bool) -> String {
    let mut v: String = String::new();
    for c in texte.chars() {
        match equivalent(c) {
            Some(e) => v.push_str(e),
            None => v.push(c),
        }
    }
    let v: String = sans_accents(&v).chars().flat_map(char::to_uppercase).collect();
    // Ce qui reste hors de l'ASCII imprimable ne se declare pas : une espace.
    let v: String = v.chars().map(|c| if (' '..='~').contains(&c) { c } else { ' ' }).collect();
    // `\s+` -> une espace, puis strip.
    let mut compact = String::new();
    let mut dans_espace = false;
    for c in v.chars() {
        if espace(c) {
            dans_espace = true;
        } else {
            if dans_espace {
                compact.push(' ');
            }
            dans_espace = false;
            compact.push(c);
        }
    }
    let v = strip(&compact).to_string();
    // Pas d'espace contre un trait d'union ni une apostrophe : ` ?([-']) ?`.
    let c: Vec<char> = v.chars().collect();
    let mut sans: Vec<char> = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == ' ' && i + 1 < c.len() && (c[i + 1] == '-' || c[i + 1] == '\'') {
            // l'espace avant le signe
            i += 1;
            continue;
        }
        sans.push(c[i]);
        if (c[i] == '-' || c[i] == '\'') && i + 1 < c.len() && c[i + 1] == ' ' {
            // l'espace apres le signe
            i += 2;
            continue;
        }
        i += 1;
    }
    // Deux separateurs accoles : on garde le premier -- sauf le double trait
    // d'union des noms doubles (une fois) et le point suivi d'une espace.
    let mut sortie: Vec<char> = Vec::new();
    let mut doubles = 0;
    for c in sans {
        let a = sortie.last().copied();
        if let Some(a) = a {
            if SEPARATEURS.contains(a) && SEPARATEURS.contains(c) {
                let avant = sortie.len().checked_sub(2).map(|k| sortie[k]);
                if a == c && a == '-' && doubles == 0 && avant != Some('-') {
                    doubles += 1;
                } else if !(a == '.' && c == ' ') {
                    continue;
                }
            }
        }
        sortie.push(c);
    }
    let mut v: String = sortie.into_iter().collect();
    // Une civilite n'a rien a faire dans un nom : le sexe a sa rubrique.
    if identite {
        for civilite in CIVILITES {
            if v.starts_with(civilite) && v.chars().count() > civilite.chars().count() {
                v = v[civilite.len()..].to_string();
                break;
            }
        }
    }
    strip(&v).to_string()
}

/// Retire de la forme declaree ce que SA rubrique
/// n'admet pas -- par une espace d'abord, par rien ensuite -- et rend la forme
/// naive si rien ne passe.
fn sans_caracteres_refuses(c: &Champ, v: String) -> R<String> {
    let Some(rubrique) = c.rubrique else { return Ok(v) };
    if v.is_empty() {
        return Ok(v);
    }
    let refuses = crate::formats::caracteres_refuses(rubrique, &v)?;
    if refuses.is_empty() {
        return Ok(v);
    }
    for remplacant in [" ", ""] {
        let mut essai = v.clone();
        for r in &refuses {
            essai = essai.replace(*r, remplacant);
        }
        let essai = essai.split(espace).filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" ");
        if !essai.is_empty() && crate::formats::mauvaise(rubrique, &essai)?.is_none() {
            return Ok(essai);
        }
    }
    Ok(v)
}

/// `normaliser(champ, texte)` : la forme que le champ DEVRAIT avoir.
pub fn normaliser(c: &Champ, texte: &str) -> R<String> {
    let v = strip(texte).to_string();
    Ok(match c.sorte() {
        Some(SorteDeCase::Officiel) => {
            let v = ponctuation_propre(&v, [CaseSalarie::Nom, CaseSalarie::Prenom].map(CaseDeFiche::from).contains(&c.cle));
            let v = sans_caracteres_refuses(c, v)?;
            let v = v.trim_matches(|x| " '.-".contains(x));
            if c.cle == CaseSalarie::LieuNaissance.into() {
                droit::fiche::LieuNaissance::tenu_dans(v, droit::fiche::LieuNaissance::LONGUEUR)
            } else {
                v.to_string()
            }
        }
        Some(SorteDeCase::Chiffres) => v.chars().filter(|x| !espace(*x)).collect(),
        // Un pays se garde par son code ISO, en capitales.
        Some(SorteDeCase::Pays) => v.to_uppercase(),
        _ => v,
    })
}

// Plus de defauts : `statut_conventionnel` et `statut_categoriel_rc` se montraient a 05 et
// 04 sur une fiche qui ne les portait pas, et l'import les ecrivait ainsi. Ils se lisent du metier ou se saisissent ;
// la DSN refuse ce qui ne se lit pas (`dsn::statuts_du_contrat`).

/// LES PERSONNES DE LA FICHE ENTREPRISE : le signataire, le contact DSN et celui de la sante au travail, avec leurs cases
/// declarees et la forme lisible de chacune.
pub fn personnes() -> [(NomDeCase, Vec<(NomDeCase, NomDeCase)>); 3] {
    use droit::fiche::{CaseContactSanteTravail, CaseDeclarantDsn, CaseSignataire};
    [
        (
            CaseEntreprise::Signataire.into(),
            vec![(CaseSignataire::Nom.into(), CaseSignataire::NomAffichage.into()), (CaseSignataire::Prenom.into(), CaseSignataire::PrenomAffichage.into())],
        ),
        (CaseEntreprise::DeclarantDsn.into(), vec![(CaseDeclarantDsn::NomPrenom.into(), CaseDeclarantDsn::NomPrenomAffichage.into())]),
        (
            CaseEntreprise::ContactSanteTravail.into(),
            vec![(CaseContactSanteTravail::NomPrenom.into(), CaseContactSanteTravail::NomPrenomAffichage.into())],
        ),
    ]
}

/// UNE FORME LISIBLE A DONNER a une saisie qui n'en a pas : la case `cle` (d'un bloc, `bloc`), son texte.
#[derive(Debug, Clone, PartialEq)]
pub struct Comble {
    pub bloc: Option<NomDeCase>,
    pub cle: CaseDeFiche,
    pub texte: String,
}

/// `a_combler` : la forme lisible de depart des fiches qui n'en ont pas, tiree de leur forme declaree. Rien n'est ecrit :
/// c'est une vue, pas une migration.
pub fn a_combler<F: FicheSaisie>(donnees: &F) -> R<Vec<Comble>> {
    let lieux = [CaseSalarie::Adresse, CaseSalarie::Commune, CaseSalarie::LieuNaissance].map(CaseDeFiche::from);
    let mut out: Vec<Comble> = Vec::new();
    for c in table()?.de(F::NOM) {
        let Some(source) = c.derive_de else { continue };
        if donnees.dite(source) || out.iter().any(|x| x.bloc.is_none() && x.cle == source) {
            continue;
        }
        let MotEcrit::Mot(officiel) = donnees.ecrite(c.cle) else { continue };
        if officiel.is_empty() {
            continue;
        }
        let t = if lieux.contains(&c.cle) { lieu_lisible(&officiel) } else { titre(&officiel) };
        out.push(Comble { bloc: None, cle: source, texte: t });
    }
    if F::NOM == NomDeFiche::Entreprise {
        for (cle, officiels) in personnes() {
            for (k, lisible) in officiels {
                if dit(&donnees.ecrite_au_chemin(cle.into(), &[lisible.nom()])) {
                    continue;
                }
                if let MotEcrit::Mot(o) = donnees.ecrite_au_chemin(cle.into(), &[k.nom()]) {
                    out.push(Comble { bloc: Some(cle), cle: lisible.into(), texte: titre(&o) });
                }
            }
        }
    }
    Ok(out)
}

// ------------------------------------------------------------- verification

/// `MORCEAUX_NIR` : ce que vaut chaque morceau d'un NIR (cahier technique
/// NEODeS 2026.1, definition de S21.G00.30.001) : SAAMMDDCCCNNN.
const MORCEAUX_NIR: [(usize, usize, &str, &str, &str); 6] = [
    (0, 1, "le sexe", "1 (homme) ou 2 (femme)", "sexe"),
    (1, 3, "l'année de naissance", "00 à 99, les deux derniers chiffres", "annee"),
    (3, 5, "le mois de naissance", "01 à 12 — ou 20, 30 à 42, 50 à 99 pour une immatriculation particulière", "mois"),
    (5, 7, "le département de naissance", "01 à 99, ou 2A ou 2B", "departement"),
    (7, 10, "la commune de naissance", "001 à 999", "commune"),
    (10, 13, "le numéro d'ordre à l'état civil", "001 à 999", "ordre à l'état civil"),
];

/// Des chiffres ASCII seuls ; un autre caractere n'en ecrit pas.
fn chiffres_ascii(morceau: &str) -> bool {
    !morceau.is_empty() && morceau.bytes().all(|b| b.is_ascii_digit())
}

/// Les bornes du cahier technique, morceau par morceau. Chaque morceau a la longueur que sa place fixe (le NIR en a
/// treize) : ses chiffres se comparent dans l'ordre de leur texte comme le nombre qu'ils ecrivent.
fn morceau_de_nir_va(debut: usize, morceau: &str) -> bool {
    match debut {
        0 => morceau == "1" || morceau == "2",
        1 => tous_chiffres(morceau),
        3 => chiffres_ascii(morceau) && (("01"..="12").contains(&morceau) || morceau == "20" || ("30"..="42").contains(&morceau) || ("50"..="99").contains(&morceau)),
        5 => morceau == "2A" || morceau == "2B" || (chiffres_ascii(morceau) && morceau != "00"),
        _ => chiffres_ascii(morceau) && morceau.bytes().any(|b| b != b'0'),
    }
}

/// `[0-9]{5}(2A|2B)[0-9]{6}`, en entier.
fn nir_de_corse(v: &str) -> bool {
    let c: Vec<char> = v.chars().collect();
    c.len() == 13
        && c[..5].iter().all(char::is_ascii_digit)
        && c[5] == '2'
        && (c[6] == 'A' || c[6] == 'B')
        && c[7..].iter().all(char::is_ascii_digit)
}

/// `explication_nir` : pourquoi ce NIR ne peut pas en etre un -- en francais.
fn explication_nir(nir: &str) -> R<Option<Faute>> {
    let v = strip(nir);
    if v.is_empty() {
        return Ok(None);
    }
    if !tous_chiffres(v) && !nir_de_corse(v) {
        return Ok(Some("un NIR ne porte que des chiffres (le département de Corse excepté : 2A ou 2B)".into()));
    }
    let n = v.chars().count();
    if n != 13 {
        let morceaux: Vec<String> = MORCEAUX_NIR.iter().map(|(deb, fin, _, _, court)| format!("{} ({})", court, fin - deb)).collect();
        return Ok(Some(format!(
            "{} chiffres saisis, 13 attendus : il en {}. Un NIR se compose de {} ; sa clé, 2 chiffres de plus, se saisit dans la case d'à côté.",
            n,
            if n < 13 { format!("manque {}", 13 - n) } else { format!("a {} de trop", n - 13) },
            morceaux.join(", ")
        ).into()));
    }
    if v.starts_with(['7', '8']) {
        return Ok(Some(
            Faute::from("le premier chiffre dit le sexe, 1 ou 2 ; un numéro provisoire en 7 ou 8 ne se déclare pas. Laissez cette case vide et dites le sexe : le logiciel fabrique le numéro d'attente")
                .selon(&droit::avis::textes()?.numero_d_attente),
        ));
    }
    if v == "1999999999999" || v == "2999999999999" {
        return Ok(Some(
            Faute::from("ce numéro de remplissage ne se déclare pas. Sans numéro, laissez cette case vide et dites le sexe : le logiciel fabrique le numéro d'attente")
                .selon(&droit::avis::textes()?.numero_de_remplissage),
        ));
    }
    if v.len() >= 6 && v.chars().rev().take_while(|c| *c == '9').count() >= 6 {
        return Ok(Some(
            Faute::from("plus de cinq « 9 » à la suite en fin de numéro : c'est un numéro complété au hasard, il ne se déclare pas")
                .selon(&droit::avis::textes()?.numero_de_remplissage),
        ));
    }
    if crate::formats::mauvaise(crate::ntt::RUBRIQUE_NIR, v)?.is_none() {
        return Ok(None);
    }
    for (deb, fin, nom, attendu, _) in MORCEAUX_NIR {
        let morceau = tranche(v, deb, fin);
        if morceau_de_nir_va(deb, &morceau) {
            continue;
        }
        return Ok(Some(format!(
            "{} (caractère{} {}{}) vaut {} : la norme attend {}",
            nom,
            if fin - deb > 1 { "s" } else { "" },
            deb + 1,
            if fin - deb > 1 { format!(" a {}", fin) } else { String::new() },
            morceau,
            attendu
        ).into()));
    }
    Ok(None)
}

/// LE DEPARTEMENT DE NAISSANCE QUE LE NIR DIT : ses 6e et 7e caracteres (`SAAMMDDCCCNNN`, DD « département de naissance »,
/// 01 a 99, 2A ou 2B ; 99 pour une personne nee a l'etranger : S21.G00.30.001 et .014,
/// `atelier/reference/norme-dsn/texte-2027/bloc-S21.G00.30.txt`). `None` pour un NIR qui n'a pas cette forme.
pub fn departement_du_nir(nir: &str) -> Option<String> {
    let n = strip(nir).to_uppercase();
    if n.chars().count() != 13 || !matches!(tranche(&n, 0, 1).as_str(), "1" | "2") {
        return None;
    }
    let dd = tranche(&n, 5, 7);
    let autres = format!("{}{}", tranche(&n, 0, 5), tranche(&n, 7, 13));
    let lisible = (dd.chars().all(|c| c.is_ascii_digit()) && dd != "00") || dd == "2A" || dd == "2B";
    (lisible && autres.chars().all(|c| c.is_ascii_digit())).then_some(dd)
}

/// LE CODE DE LA COMMUNE DE NAISSANCE QU'UN NIR PORTE (`nir`, saisie en cours) : ses caracteres 6 a 10, le departement
/// (`departement_du_nir`) et les trois chiffres de la commune (INSEE, schema NIR :
/// `atelier/reference/sources/insee-nir-siret/`) ; pour une personne nee a l'etranger (99), ceux de son pays. Aucun : le
/// numero ne se lit pas.
pub fn commune_du_nir(nir: &str) -> Option<String> {
    departement_du_nir(nir)?;
    Some(tranche(&strip(nir).to_uppercase(), 5, 10))
}

/// LA CLE DU NIR QU'UNE SAISIE EN COURS ECRIT (`nir`, ses blancs de bord otes, en capitales) : celle de ses treize
/// caracteres (`droit::fiche::CleNir::des_treize`) ; une autre longueur, aucune. Un `Nir` lu dit la sienne par
/// `CleNir::du_nir`.
pub fn cle_nir(nir: &str) -> Option<droit::fiche::CleNir> {
    let n = strip(nir).to_uppercase();
    if n.chars().count() != 13 {
        return None;
    }
    droit::fiche::CleNir::des_treize(&n)
}

/// LES JOURS TRAVAILLES D'UN PERMANENT : ceux que le calcul lira (`droit::conges::JoursTravailles`) ; la faute, dite sans
/// le nom du salarie que la fiche montre deja.
/// Un mot qui n'est pas un jour de la semaine s'est refuse a la porte (`FauteDeCase`) : reste la liste qui n'en coche aucun.
fn faute_des_jours(v: &MotEcrit) -> Option<String> {
    use droit::conges::JoursTravailles;
    let MotEcrit::StructureVide = v else { return None };
    let faute = match JoursTravailles::de_la_case(&Some(Vec::new()), "le salarié") {
        Ok(_) => return None,
        Err(e) => e.phrase,
    };
    Some(match faute.split_once(" : ") {
        Some((_, m)) => m.to_string(),
        None => faute.clone(),
    })
}

/// `forme_declarative` : la valeur telle qu'elle PARTIRA. Une date se saisit
/// en AAAA-MM-JJ et se declare en JJMMAAAA ; une date impossible ne part pas.
fn forme_declarative(sorte: Option<SorteDeCase>, valeur: &str) -> Option<String> {
    match sorte {
        Some(SorteDeCase::Jour) => date_iso(valeur).map(|j| j.jjmmaaaa()),
        _ => Some(valeur.to_string()),
    }
}

/// `faute_de_norme` : ce que la norme reproche a cette valeur du champ `c` -- `None` si elle passe.
pub fn faute_de_norme(c: &Champ, valeur: &str) -> R<Option<Faute>> {
    let r = Regle::du_champ(c);
    faute_de_rubrique(r.sorte, r.rubrique, valeur)
}

fn faute_de_rubrique(forme: Option<SorteDeCase>, rubrique: Option<RubriqueDeLaNorme>, valeur: &str) -> R<Option<Faute>> {
    let Some(rubrique) = rubrique else { return Ok(None) };
    if valeur.is_empty() {
        return Ok(None);
    }
    let Some(v) = forme_declarative(forme, valeur).filter(|v| !v.is_empty()) else { return Ok(None) };
    let Some(mut pourquoi) = crate::formats::mauvaise(rubrique, &v)? else {
        return Ok(None);
    };
    let refuses = crate::formats::caracteres_refuses(rubrique, &v)?;
    if !refuses.is_empty() {
        let liste: Vec<String> = refuses.iter().map(|c| format!("\u{ab} {} \u{bb}", c)).collect();
        pourquoi = format!("{} n'y {} pas admis", liste.join(", "), if refuses.len() > 1 { "sont" } else { "est" });
    }
    Ok(Some(Faute::from(format!("{} : la déclaration serait refusée", pourquoi)).selon(&droit::avis::textes()?.format_d_une_rubrique)))
}

/// Les regles de position du cahier technique
/// DSN, section 4.
fn faute_de_forme_officielle(v: &str) -> R<Option<Faute>> {
    let c: Vec<char> = v.chars().collect();
    if c.is_empty() {
        return Ok(None);
    }
    let textes = droit::avis::textes()?;
    let selon_la_norme = |dit: String| Ok(Some(Faute::from(dit).selon(&textes.ecriture_d_un_nom)));
    if c[0] == '-' || c[0] == ' ' {
        return selon_la_norme("ne peut pas commencer par un trait d'union ni un espace".into());
    }
    if SEPARATEURS.contains(c[c.len() - 1]) {
        return selon_la_norme("ne peut pas finir par un espace, un trait d'union, une apostrophe ou un point".into());
    }
    for w in c.windows(2) {
        let (a, b) = (w[0], w[1]);
        if SEPARATEURS.contains(a) && SEPARATEURS.contains(b) {
            // Deux exceptions prevues : le double trait d'union des noms
            // doubles, et le point suivi d'un espace.
            if (a == b && a == '-') || (a == '.' && b == ' ') {
                continue;
            }
            return selon_la_norme(format!(
                "\u{ab} {}{} \u{bb} : espace, trait d'union, apostrophe et point s'emploient isolés, jamais l'un à côté de l'autre",
                a, b
            ));
        }
    }
    if v.matches("--").count() > 1 {
        return selon_la_norme("le double trait d'union ne peut apparaître qu'une fois, entre le premier et le second nom".into());
    }
    let haut = v.to_uppercase();
    if CIVILITES.iter().any(|civ| haut.starts_with(civ)) {
        return Ok(Some(Faute::from("ne porte pas de civilité : le sexe a sa propre case").selon(&textes.civilite_dans_un_nom)));
    }
    Ok(None)
}

/// CE QU'UNE CASE EXIGE D'UNE VALEUR SAISIE : sa ligne de la table (un champ de la fiche, ou une case d'une structure).
#[derive(Clone, Copy)]
struct Regle<'a> {
    cle: CaseDeFiche,
    libelle: &'a str,
    sorte: Option<SorteDeCase>,
    rubrique: Option<RubriqueDeLaNorme>,
    longueur: Option<usize>,
}

impl<'a> Regle<'a> {
    /// Ce que la valeur saisie du champ `c` doit respecter.
    fn du_champ(c: &'a Champ) -> Regle<'a> {
        Regle { cle: c.cle, libelle: &c.libelle, sorte: c.sorte(), rubrique: c.rubrique, longueur: c.longueur.filter(|l| *l != 0) }
    }
}

/// CE QUI NE VA PAS DANS UNE VALEUR SAISIE : ce qui se lit sous sa case, et les textes qui le veulent. Aucun pour une
/// simple forme (treize chiffres, une date) : elle se voit sur la valeur.
#[derive(Debug, Clone, PartialEq)]
pub struct Faute {
    dit: String,
    lire: Vec<droit::source::TexteALire>,
}

impl<T: Into<String>> From<T> for Faute {
    fn from(dit: T) -> Faute {
        Faute { dit: dit.into(), lire: Vec::new() }
    }
}

impl Faute {
    /// La meme faute, avec les textes qui la fondent.
    pub fn selon(self, selon: impl Into<droit::avis::Selon>) -> Faute {
        Faute { lire: selon.into().liens(), ..self }
    }
}

/// `verifier_champ` : un message si la valeur saisie est fautive, sinon `None`. Une case vide n'est pas une faute : ce
/// qu'un acte exige, il le dit a son heure (`exige_par`, `refus_des_manques`).
fn verifier_champ(c: Regle<'_>, valeur: MotEcrit) -> R<Option<Faute>> {
    let est = |k: CaseDeFiche| c.cle == k;
    if est(CasePieceSalarie::JoursTravailles.into()) {
        return Ok(faute_des_jours(&valeur).map(Faute::from));
    }
    let MotEcrit::Mot(brut) = valeur else { return Ok(None) };
    if strip(&brut).is_empty() {
        return Ok(None);
    }
    let brut = brut.as_str();
    // Du HTML colle (la signature des courriels) : sa seule regle est son poids (150 Ko, images comprises).
    if c.sorte == Some(SorteDeCase::Html) {
        return Ok(trop_lourde(brut).map(Faute::from));
    }
    let v = strip(brut);
    if c.sorte == Some(SorteDeCase::Officiel) {
        if let Some(faute) = faute_de_forme_officielle(v)? {
            return Ok(Some(faute));
        }
        let attendu: String = sans_accents(v).chars().flat_map(char::to_uppercase).collect();
        if v != attendu {
            return Ok(Some(format!(
                "doit être en MAJUSCULES SANS ACCENTS : ce champ part dans un format à largeur fixe (AEM, DPAE, DSN). Forme attendue : {}",
                attendu
            ).into()));
        }
    }
    // LE NIR A SON EXPLICATION A LUI, et elle passe devant tout le reste.
    if c.rubrique == Some(crate::ntt::RUBRIQUE_NIR) {
        if let Some(explique) = explication_nir(v)? {
            return Ok(Some(explique));
        }
    }
    // UNE CASE DE CHIFFRES OU UN JOUR : un texte libre dont la table dit des chiffres (`SorteDeTexte::Chiffres`) n'a pas
    // de type qui tienne la regle, qui se dit ici. Une case typee (un SIRET, un jour) l'a deja tenue a la porte.
    if c.sorte == Some(SorteDeCase::Chiffres) && !tous_chiffres(v) {
        return Ok(Some("chiffres uniquement".into()));
    }
    if c.sorte == Some(SorteDeCase::Jour) && date_iso(v).is_none() {
        return Ok(Some("date attendue au format AAAA-MM-JJ".into()));
    }
    // UN PAYS SE CHOISIT DANS LA LISTE LIVREE (`pays.rs`) : un code qu'elle ne connait pas refuse (le type `CodePays`
    // n'en tient que la forme). Hors de la liste : un pays de nationalite s'ecrit a part. Le pays de naissance se lit dans
    // la table « Pays » de la DSN (`pays::de_la_table_dsn`), le Kosovo et les Etats disparus compris.
    if c.sorte == Some(SorteDeCase::Pays) {
        let naissance = est(CaseSalarie::PaysNaissance.into());
        let connu = if naissance { socle::pays::de_la_table_dsn(v)?.is_some() } else { socle::pays::du_code(v)?.is_some() };
        if !connu {
            let quoi = format!("Le {}", c.libelle.to_lowercase());
            return Ok(Some(Faute::from(if naissance {
                socle::pays::inconnu_naissance(&quoi, v)
            } else if est(CaseSalarie::PaysNationalite.into()) {
                socle::pays::inconnu_nationalite("Le pays de nationalité", v)
            } else {
                socle::pays::inconnu(&quoi, v)
            })));
        }
    }
    // LE NUMERO D'ADHERENT CONGES SPECTACLES : dix chiffres et une lettre, dont la DSN tire S21.G00.40.022 (97 + ce
    // numero) ; la forme et sa source sont a un seul endroit, `conges_spectacles::faute_adherent`.
    if est(documents::conges_spectacles::CLE_ADHERENT.into()) {
        if let Some(faute) = documents::conges_spectacles::faute_adherent(&documents::conges_spectacles::forme_adherent(v)) {
            return Ok(Some(faute.into()));
        }
    }
    // LE CODE APE SE RECONNAIT DANS LA NAF REV. 2 OU LA NAF 2025 (`naf.rs`) : les deux sont admises a la saisie,
    // un code qu'aucune ne connait refuse.
    if est(CaseEntreprise::Naf.into()) {
        if let Some(faute) = crate::naf::faute_de_saisie(v)? {
            return Ok(Some(faute.into()));
        }
    }
    if let Some(l) = c.longueur {
        let n = v.chars().count();
        if n != l {
            return Ok(Some(format!("{} caractères attendus, {} saisis", l, n).into()));
        }
    }
    // EN DERNIER : la norme ne parle que de ce qui a deja la bonne forme generale.
    faute_de_rubrique(c.sorte, c.rubrique, v)
}

/// La gravite d'une anomalie : « erreur » quand la donnee est certainement fausse, « avertissement » quand elle est
/// seulement suspecte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gravite {
    Erreur,
    Avertissement,
}

/// UNE ANOMALIE D'UNE FICHE : la case (`champ`), sa gravite, ce qui ne va pas ; si l'ecran peut passer outre (`forcable`)
/// et pourquoi ; le libelle de la case, que le moteur pose quand la page le montre (`libelle`). Elle se relit avec la
/// reponse qui la porte (le refus d'une fiche, `routes::enveloppe::APart`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anomalie {
    pub champ: CaseDeFiche,
    pub gravite: Gravite,
    pub message: String,
    /// Les textes qui le veulent, ouverts sur leur passage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lire: Vec<droit::source::TexteALire>,
    pub forcable: bool,
    pub pourquoi: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub libelle: Option<String>,
}

/// Ce qu'une verification constate, avant de dire si l'ecran peut passer outre.
struct Constat {
    champ: CaseDeFiche,
    gravite: Gravite,
    faute: Faute,
}

fn constat(champ: impl Into<CaseDeFiche>, gravite: Gravite, faute: impl Into<Faute>) -> Constat {
    Constat { champ: champ.into(), gravite, faute: faute.into() }
}

impl Constat {
    fn dit(self, forcable: bool, pourquoi: impl Into<String>) -> Anomalie {
        Anomalie { champ: self.champ, gravite: self.gravite, message: self.faute.dit, lire: self.faute.lire, forcable, pourquoi: pourquoi.into(), libelle: None }
    }
}

/// LES FAUTES DES CASES TAPEES (`droit::fiche::FauteDeCase`, ce que le type de chaque case refuse a la porte) EN
/// ANOMALIES de la fiche `nom` : chacune sur sa case (une forme declaree, sur la forme lisible dont elle se deduit, qui est
/// ce qu'on corrige), une erreur qui ne se passe pas outre.
pub fn des_fautes(nom: NomDeFiche, fautes: &[droit::fiche::FauteDeCase]) -> R<Vec<Anomalie>> {
    let t = table()?;
    let champs = t.de(nom);
    Ok(fautes
        .iter()
        .map(|f| {
            let champ = champs.iter().find(|c| c.cle == f.case);
            let case = match champ {
                Some(c) => c.a_l_ecran(),
                None => f.case,
            };
            // Une case d'une structure se nomme par son libelle, quand la table le porte (`champs`).
            let sous_case = |chemin: &str| champ.and_then(|c| c.champs.as_ref()).and_then(|l| l.iter().find(|s| s.cle.to_string() == chemin)).map(|s| s.libelle.clone());
            let message = match &f.chemin {
                Some(chemin) => match sous_case(chemin) {
                    Some(libelle) => socle::forme::case_refusee(&libelle, &f.phrase),
                    None => socle::forme::case_refusee(&format!("« {} »", chemin), &f.phrase),
                },
                None => f.phrase.clone(),
            };
            constat(case, Gravite::Erreur, message).dit(false, "La fiche ne se relirait pas : la valeur se corrige.")
        })
        .collect())
}

/// Le texte d'une case texte, sans ses blancs de bord, s'il en reste.
fn texte_dit(t: &Option<String>) -> Option<String> {
    t.portee().map(|t| strip(t).to_string()).filter(|t| !t.is_empty())
}

/// CE QU'AUCUN CHAMP DE L'ENTREPRISE NE PEUT VERIFIER SEUL.
fn croises_entreprise(d: &ChampsEntreprise) -> R<Vec<Constat>> {
    use CaseEntreprise as E;
    let mut out = Vec::new();

    // UNE AUTRE URSSAF QUE CELLE DE L'ADRESSE : permis, mais dit, et par le moteur, pour que la
    // ligne de commande l'entende comme la fenetre. C'est l'Urssaf du territoire qui recoit DPAE et DSN.
    {
        if let Some(choisi) = texte_dit(&d.code_urssaf) {
            let deduit = match d.code_postal.dite() {
                Some(cp) => crate::urssaf::base()?.du_code_postal(cp.as_ref()),
                None => None,
            };
            if let Some(deduit) = deduit.filter(|d| d.as_str() != choisi) {
                out.push(constat(
                    E::CodeUrssaf,
                    Gravite::Avertissement,
                    format!(
                        "l'Urssaf de votre adresse est la {} ; c'est elle qui reçoit normalement vos DPAE et DSN. Une Urssaf qui ne vous gère pas peut les faire rejeter.",
                        deduit
                    ),
                ));
            }
        }
    }

    if let (Some(siret), Some(siren), Some(nic)) = (d.siret.dite(), d.siren.dite(), d.nic.dite()) {
        let somme = format!("{}{}", siren, nic);
        if *siret.as_ref() != somme {
            out.push(constat(E::Siret, Gravite::Erreur, format!("SIRET != SIREN + NIC ({})", somme)));
        }
    }
    // La cle de Luhn (`droit::fiche::Siret::cle_juste`) se dit sans refuser la fiche : le texte ne l'impose pas.
    if d.siret.dite().is_some_and(|s| !s.cle_juste()) {
        out.push(constat(E::Siret, Gravite::Erreur, "ce numéro ne peut pas être un SIRET : un chiffre est probablement mal tapé"));
    }
    Ok(out)
}

/// CE QU'AUCUN CHAMP D'UN SPECTACLE NE PEUT VERIFIER SEUL.
fn croises_spectacle(d: &ChampsSpectacle) -> Vec<Constat> {
    use CaseSpectacle as P;
    let mut out = Vec::new();
    {
        // LE TITRE QUE L'IMPORT N'A PAS TROUVE : un numero d'objet seul (la DSN ne porte pas le titre) recoit « A COMPLETER ».
        // Ce n'est pas un titre : le contrat et le bulletin l'imprimeraient tel quel.
        if texte_dit(&d.titre).is_some_and(|t| t.eq_ignore_ascii_case("A COMPLETER")) {
            let message = match d.titre_propose.remplie() {
                Some(t) => format!("à valider : les bulletins repris proposent « {} », et le contrat imprimé le titre.", t),
                None => "à compléter : aucune pièce reprise ne porte le titre de ce spectacle, et le contrat l'imprime.".to_string(),
            };
            out.push(constat(P::Titre, Gravite::Avertissement, message));
        }
        if let Some(code) = d.code_analytique.dite() {
            if !code.as_str().chars().all(|c| c.is_ascii() && (c.is_alphanumeric() || c == '-' || c == '_')) {
                out.push(constat(
                    P::CodeAnalytique,
                    Gravite::Erreur,
                    "lettres sans accent, chiffres, tiret ou souligné seulement : les fichiers des logiciels de comptabilité coupent sur une espace, une virgule ou un point-virgule.",
                ));
            }
        }
    }
    out
}

/// CE QU'AUCUN CHAMP D'UN SALARIE NE PEUT VERIFIER SEUL, sur ses valeurs typees (chacune telle qu'elle s'ecrit).
fn croises_salarie(d: &ChampsSalarie) -> R<Vec<Constat>> {
    use CaseSalarie as S;
    let mut out = Vec::new();
    {
        let nir: Option<String> = d.nir.en_texte();
        let cle: Option<String> = d.nir_cle.en_texte();
        // SANS NIR, LA FICHE N'EST PAS INCOMPLETE : elle est celle d'un salarie
        // pas encore immatricule, sous son numero technique temporaire, qui
        // commence par le sexe.
        // Le sexe qu'il faut alors, la DPAE et la DSN l'exigent a leur heure (`exige_par`, `exige_si` du champ `sexe`).
        // Avec un NIR, elles prennent celui du NIR (`ChampsSalarie::sexe`) : la case ne s'ouvre pas, et rien ne la
        // compare au NIR.
        if nir.is_none() {
            out.push(constat(
                S::Nir,
                Gravite::Avertissement,
                "sans lui, le salarié est déclaré sous un numéro temporaire, qui l'identifie dans la DSN mais ne lui ouvre aucun droit. Dès que la caisse lui donne son numéro, saisissez-le ici : la déclaration suivante portera les deux, pour faire le lien.",
            ));
        }
        // La cle attendue ne se dit pas : quand c'est le numero qui est mal tape, elle serait fausse elle aussi.
        if let (Some(attendue), Some(cle)) = (nir.as_deref().and_then(cle_nir), &cle) {
            if *attendue != **cle {
                out.push(constat(
                    S::NirCle,
                    Gravite::Erreur,
                    "la clé ne correspond pas au numéro : vérifiez le numéro et la clé sur la carte Vitale ou l'attestation de sécurité sociale.".to_string(),
                ));
            }
        }
        match (&nir, &cle) {
            (None, Some(_)) => out.push(constat(
                S::Nir,
                Gravite::Erreur,
                "le NIR et sa clé vont ensemble : une clé sans NIR ne vérifie rien ; si le salarié n'est pas immatriculé, effacer aussi la clé",
            )),
            (Some(_), None) => out.push(constat(S::NirCle, Gravite::Erreur, "le NIR et sa clé vont ensemble : il manque la clé, les deux chiffres qui le suivent")),
            _ => {}
        }
        if let (Some(nee), Some(nir)) = (d.date_naissance.dite(), &nir) {
            if nir.chars().count() == 13 && tous_chiffres(&tranche(nir, 1, 5)) {
                let (an, mo) = (tranche(nir, 1, 3), tranche(nir, 3, 5));
                let (n24, n57) = (nee.annee().aa(), nee.mois_civil().mm());
                if n24 != an || (mo != "00" && n57 != mo) {
                    out.push(constat(S::Nir, Gravite::Avertissement, format!("le NIR annonce {}/{}, la date de naissance dit {}/{}", mo, an, n57, n24)));
                }
            }
        }
        // LE LIEU DE NAISSANCE ET LE NIR SE CONTREDISENT : le departement de naissance est celui que le NIR porte, et 99
        // veut dire « ne a l'etranger » (S21.G00.30.001 et .014, `atelier/reference/norme-dsn/texte-2027/bloc-S21.G00.30.txt`).
        // La DPAE et la DSN declarent les deux ; ce qui ne va pas ensemble se dit, sans rien remplacer.
        let dep = d.departement_naissance.en_texte().map(|t| t.to_uppercase());
        let pays = d.pays_naissance.dite();
        let france = socle::pays::CodePays::france();
        let du_nir = nir.as_deref().and_then(departement_du_nir);
        if let (Some(lu), Some(dep)) = (&du_nir, &dep) {
            if lu != dep {
                out.push(constat(
                    S::DepartementNaissance,
                    Gravite::Avertissement,
                    format!("le NIR dit né dans le département {}, cette case dit {}. Les deux partent dans la DPAE et la DSN : l'un des deux est faux.", lu, dep),
                ));
            }
        }
        if let Some(dep_vu) = dep.or(du_nir) {
            if dep_vu == "99" && pays == Some(&france) {
                out.push(constat(
                    S::PaysNaissance,
                    Gravite::Avertissement,
                    "le département de naissance 99 veut dire « né à l'étranger », et le pays de naissance dit la France. Si la personne est née en France, son NIR ou son département est faux ; sinon, choisir son pays de naissance.",
                ));
            } else if !["97", "98", "99"].contains(&dep_vu.as_str()) && pays.is_some_and(|p| *p != france) {
                out.push(constat(
                    S::PaysNaissance,
                    Gravite::Avertissement,
                    format!("le département de naissance {} veut dire « né en France métropolitaine », et le pays de naissance dit un autre pays. Une personne née à l'étranger a le département 99.", dep_vu),
                ));
            }
        }
        // LA CODIFICATION UE (S21.G00.30.013) : un ancien 03 sans pays de nationalite, ou un pays qui contredit
        // la case, se dit ici, avant la DSN qui le refuserait. La regle est dans `droit::nationalite`, pas ici.
        // Un pays de nationalite hors de la liste se dit sur sa propre case (forme « pays »), pas deux fois.
        // Un pays ecrit « hors de la liste » qui n'en est pas un, ou a cote d'un pays de la liste, se dit sur
        // sa case a lui ; sinon c'est la nationalite choisie qui manque ou qui ne va pas, sur la sienne.
        // Un code ou un pays hors de sa forme s'est refuse a la porte (`FauteDeCase`) ; un pays hors de la liste se dit sur
        // sa propre case (forme « pays ») : il ne compte pas ici.
        let fiche = d.nationalite();
        let pays_inconnu = match d.pays_nationalite.dite() {
            Some(p) => socle::pays::du_code(p.as_ref())?.is_none(),
            None => false,
        };
        let hors_liste = d.pays_nationalite_hors_liste.remplie().is_some();
        if let Some(m) = droit::nationalite::faute_hors_liste(&fiche)? {
            out.push(constat(S::PaysNationaliteHorsListe, Gravite::Erreur, m));
        } else if !pays_inconnu && (hors_liste || d.code_nationalite_dsn.est_dite() || d.pays_nationalite.est_dite()) {
            // Elle se dit sur la case qu'on saisit : la nationalite DSN choisie pour un pays hors de la liste, sinon le pays.
            // Une fiche plus ancienne, ou ecrite par l'import d'une DSN, qui ne dit que la nationalite DSN d'un autre pays
            // que la France : elle se declare telle quelle, et le pays se demande.
            match droit::nationalite::codification_ue(&fiche) {
                Err(m) => out.push(constat(if hors_liste { S::CodeNationaliteDsn } else { S::PaysNationalite }, Gravite::Erreur, m.phrase)),
                Ok(Some(code)) if fiche.pays.is_none() && !hors_liste && code != droit::fiche::CodeNationalite::Francaise => {
                    out.push(constat(S::PaysNationalite, Gravite::Avertissement, format!("choisir le pays de nationalité de {}", fiche.qui)))
                }
                Ok(_) => {}
            }
        }
        // LES BORNES D'UNE DISPENSE DE SANTE (Q13) : elles bornent un motif, et la fin ne precede pas le debut. Ce que
        // le mois en fait est dans `calcul::dispense_de_la_periode`. Ce sont des cases d'une piece : leur jour ecrit.
        let mot = |p: CasePieceSalarie| d.ecrite(p.into()).mot().map(str::to_string);
        let (depuis, jusqu_au) = (mot(CasePieceSalarie::SanteDispenseDepuis), mot(CasePieceSalarie::SanteDispenseJusquAu));
        if (depuis.is_some() || jusqu_au.is_some()) && !d.dite(CasePieceSalarie::SanteDispense.into()) {
            out.push(constat(
                CasePieceSalarie::SanteDispense,
                Gravite::Erreur,
                "la dispense a des dates mais pas de motif : écrire le motif de la dispense (la demande écrite du salarié), ou retirer ses dates".to_string(),
            ));
        }
        if let (Some(a), Some(b)) = (&depuis, &jusqu_au) {
            if date_iso(a).is_some() && date_iso(b).is_some() && b < a {
                out.push(constat(CasePieceSalarie::SanteDispenseJusquAu, Gravite::Erreur, format!("la dispense finirait ({}) avant de commencer ({})", b, a)));
            }
        }
        // Le code emploi, le statut et le PCS de la fiche, confrontes au catalogue des metiers. Avertissements, pas
        // erreurs. Le catalogue lit un texte vide comme une case que la fiche ne dit pas : les textes dits, bout a bout. Un
        // code emploi hors de sa forme s'est refuse a la porte : seul un code lu arrive ici.
        if let Some(code_emploi) = d.code_emploi_ft.dite() {
            let statut: String = d.statut.code().into_iter().collect();
            let pcs: String = d.pcs_ese.en_texte().into_iter().collect();
            let emploi: String = d.emploi.en_texte().into_iter().collect();
            for msg in droit::emplois::controler_fiche(code_emploi, &emploi, &statut, &pcs)? {
                out.push(constat(S::CodeEmploiFt, Gravite::Avertissement, msg));
            }
        }
    }
    Ok(out)
}

/// `verifier_fiche` : toutes les anomalies d'une fiche, champ par champ, puis
/// les croisees.
pub fn verifier_fiche(fiche: FicheAJuger<'_>) -> R<Vec<Anomalie>> {
    match fiche {
        FicheAJuger::Entreprise(f) => verifier(f, croises_entreprise(f)?, false),
        FicheAJuger::Salarie(f) => verifier(f, croises_salarie(f)?, f.archivee()),
        FicheAJuger::Spectacle(f) => verifier(f, croises_spectacle(f), f.archivee()),
    }
}

/// Les anomalies de la fiche `donnees`, telle qu'elle est (sa forme lisible n'est pas comblee : elle n'est qu'un depart
/// pour l'ecran), ses controles croises `croises`, et si elle est mise de cote (`inactive`).
fn verifier<F: FicheSaisie>(donnees: &F, croises: Vec<Constat>, inactive: bool) -> R<Vec<Anomalie>> {
    let t = table()?;
    let champs = t.de(F::NOM);
    let mut constats: Vec<Constat> = Vec::new();
    for c in champs {
        let Some(msg) = verifier_champ(Regle::du_champ(c), donnees.ecrite(c.cle))? else { continue };
        // Un champ derive n'est pas saisi : le signaler a l'humain reviendrait
        // a lui reprocher le travail de la machine. On pointe la forme
        // lisible, qui est ce qu'il peut corriger.
        match c.derive_de {
            Some(source) => constats.push(constat(source, Gravite::Erreur, Faute { dit: format!("{} (la forme déclarée, « {} », s'en déduit)", msg.dit, c.libelle), ..msg })),
            None => constats.push(constat(c.cle, Gravite::Erreur, msg)),
        }
    }
    constats.extend(croises);
    // UNE REGLE DE FORME PEUT SE TROMPER et la valeur etre juste : son erreur se passe outre a l'ecran (`forcable`).
    // CE QUE L'ECRAN DIT D'UNE ERREUR, d'apres le champ : s'il part dans une declaration (`declare` ; un champ lisible,
    // par la forme declaree qui s'en deduit).
    let declare = |cle: CaseDeFiche| champs.iter().any(|c| c.declare && (c.cle == cle || c.derive_de == Some(cle)));
    // Une fiche mise de cote ne doit pas crier. Ses fautes restent visibles --
    // et redeviennent des erreurs a la reactivation, ce que le message dit.
    let anomalies: Vec<Anomalie> = constats
        .into_iter()
        .map(|mut c| {
            let pourquoi = if declare(c.champ) {
                "Ces champs partent dans des déclarations. Si la règle se trompe et que la valeur est juste, on peut passer outre — mais il faut le vouloir."
            } else {
                "Si la règle se trompe et que la valeur est juste, on peut passer outre — mais il faut le vouloir."
            };
            if inactive && c.gravite == Gravite::Erreur {
                c.gravite = Gravite::Avertissement;
                c.faute.dit = format!("{} (fiche inactive : à corriger avant toute paie)", c.faute.dit);
            }
            c.dit(true, pourquoi)
        })
        .collect();
    Ok(anomalies)
}

/// La signature des courriels de la fiche Employeur (`courriel_signature`) : du HTML colle, dont la seule regle est le
/// poids : 150 Ko, tout le HTML compris.
pub const LIMITE_OCTETS: socle::grandeurs::Octets = socle::grandeurs::Octets::en_ko(150);

/// La phrase d'une signature trop lourde, ou rien.
pub fn trop_lourde(html: &str) -> Option<String> {
    let n = socle::grandeurs::Octets::de(html.as_bytes());
    if n > LIMITE_OCTETS {
        Some(format!(
            "la signature pèse {}, {} au plus, images comprises. Une image collee dans la signature pèse tout son poids ; un lien vers une image en ligne presque rien",
            n, LIMITE_OCTETS
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les anomalies d'une fiche tapee d'une seule case texte, lue par sa porte (`lire_cases`) : les fautes de ses cases,
    /// puis ce que la table en dit.
    fn anomalies_d_une_case<F: FicheSaisie>(cle: &str, valeur: &str, juger: impl Fn(&F) -> Vec<Anomalie>) -> Vec<Anomalie> {
        let o = socle::forme::Objet::du_texte(&socle::ecriture::json_en_ligne(&std::collections::BTreeMap::from([(cle, valeur)])), "illisible", "pas un objet").unwrap();
        let (fiche, fautes) = F::lire_cases(&o).unwrap();
        let mut anomalies = des_fautes(F::NOM, &fautes).unwrap();
        anomalies.extend(juger(&fiche));
        anomalies
    }

    /// La fiche offre ce que la norme 2026.1 admet : 40.003, 01, 02, 04, 98, 99, pas 03 ; 40.002, 03 « cadre dirigeant »,
    /// que la CCH-11 de 40.003 admet pour un cadre (cahier technique 2026.1, p. 182-183, `bloc-S21.G00.40.txt` l. 133-196).
    /// La fiche Employeur admet un code de la NAF rev. 2 ou de la NAF 2025 (decret n° 2025-736), et refuse le reste
    /// (`atelier/reference/sources/insee-naf-2025/legifrance-decret-2025-736-naf-2025-20250731.txt`).
    #[test]
    fn la_fiche_entreprise_admet_un_code_des_deux_nomenclatures() {
        let faute_naf = |code: &str| -> Option<String> {
            anomalies_d_une_case::<ChampsEntreprise>("naf", code, |f| verifier_fiche(FicheAJuger::Entreprise(f)).unwrap()).into_iter().find(|a| a.champ == CaseEntreprise::Naf.into()).map(|a| a.message)
        };
        assert_eq!(faute_naf("9001Z"), None, "NAF rév. 2");
        assert_eq!(faute_naf("9020Y"), None, "NAF 2025");
        assert_eq!(faute_naf("9039G"), None, "NAF 2025");
        let e = faute_naf("9099Z").expect("un code qu'aucune nomenclature ne connait refuse");
        assert!(e.contains("ni de la NAF rév. 2 ni de la NAF 2025"), "{}", e);
    }

    #[test]
    fn la_fiche_offre_les_statuts_que_la_norme_admet() {
        let erreur_sur = |champ: CaseSalarie, valeur: &str| -> bool {
            let champ = CaseDeFiche::from(champ);
            anomalies_d_une_case::<ChampsSalarie>(champ.nom(), valeur, |f| verifier_fiche(FicheAJuger::Salarie(f)).unwrap()).iter().any(|a| a.champ == champ && a.gravite == Gravite::Erreur)
        };
        assert!(erreur_sur(CaseSalarie::StatutCategorielRc, "03"), "03 n'est pas un statut categoriel de retraite complementaire en 2026.1");
        for rc in ["01", "02", "04"] {
            assert!(!erreur_sur(CaseSalarie::StatutCategorielRc, rc), "{}", rc);
        }
        assert!(!erreur_sur(CaseSalarie::StatutConventionnel, "03"), "03 cadre dirigeant est un classement conventionnel");
    }

    #[test]
    fn la_cle_du_nir_et_celle_de_la_corse() {
        // insee-nir-siret : le complement a 97, 2A et 2B retranches de 1 000 000 et 2 000 000.
        assert_eq!(cle_nir("1850578999048").as_deref(), Some("19"));
        assert!(cle_nir("185057899904").is_none());
        // 2A vaut 19 et 2B vaut 18 : un NIR corse a sa cle.
        assert_eq!(cle_nir("185052A999048").as_deref(), Some("60"));
        assert_eq!(cle_nir("185052B999048").as_deref(), Some("87"));
        assert!(explication_nir("185052A999048").unwrap().is_none());
        assert!(cle_nir("18505ZZ999048").is_none());
    }
}
