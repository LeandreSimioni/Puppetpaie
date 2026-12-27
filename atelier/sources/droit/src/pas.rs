//! Le prelevement a la source : le taux et son identifiant, tels que la DGFiP les donne (les taux recus, dans la fiche du
//! salarie, `taux_pas`, un taux recu par valeur datee du jour ou il commence de valoir), et la grille de l'article 204 H du CGI quand aucun ne vaut. Ce que le calcul d'un engagement et la
//! DSN lisent.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize, Serializer};

use crate::contexte::{Contexte, IdSalarie};
use crate::fiche::Lue;
use crate::forme_bareme::{GrillePas, PasParDefaut, Pile};
use crate::type_taux_pas::TypeDeTauxPas;
use socle::date::{Duree, EnMois, Jour};
use socle::mois::Mois;
use socle::fichiers::repr;
use socle::echec::{Echec, R};
use socle::grandeurs::{Montant, Taux};

/// Un refus du module. `SansGrille` : un bareme sans la grille de l'article 204 H (le prelevement ne se devine pas, le
/// calcul refuse).
#[derive(Debug)]
pub enum ErreurPas {
    SansGrille(Echec),
    Autre(Echec),
}

impl From<Echec> for ErreurPas {
    fn from(e: Echec) -> ErreurPas {
        ErreurPas::Autre(e)
    }
}

impl From<ErreurPas> for Echec {
    fn from(e: ErreurPas) -> Echec {
        match e {
            ErreurPas::SansGrille(e) | ErreurPas::Autre(e) => e,
        }
    }
}

type RPas<T> = Result<T, ErreurPas>;

/// UN TAUX DE PAS, dans la forme de la norme (S21.G00.50.006 : un ou deux chiffres, un point, deux chiffres,
/// `[0-9]{1,2}\.[0-9]{2}`, `formats-dsn-*-base.json` ; `atelier/reference/norme-dsn/texte/bloc-S21.G00.50.txt`). Il se lit
/// et s'ecrit dans cette forme, octet pour octet ; un autre texte n'est pas un taux de PAS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TauxDePas(Taux);

impl TauxDePas {
    /// Le taux ecrit `texte`, s'il a la forme de la norme ; `None` sinon.
    pub fn lire(texte: &str) -> Option<TauxDePas> {
        let (entier, decimales) = texte.split_once('.')?;
        let chiffres = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
        if !(1..=2).contains(&entier.len()) || decimales.len() != 2 || !chiffres(entier) || !chiffres(decimales) {
            return None;
        }
        socle::grandeurs::lu::norme(texte).map(TauxDePas)
    }

    /// Le taux nul, ses deux decimales ecrites (`0.00`).
    pub const ZERO: TauxDePas = TauxDePas(Taux::ZERO);

    /// Le taux `t` (la grille du bareme, une DSN lue, une paie importee, une description de l'atelier), ses deux
    /// decimales ecrites, s'il a la forme de la norme : deux decimales au plus, de 0 a moins de 100 (un ou deux chiffres
    /// avant le point) ; `None` sinon. Le seul chemin d'un taux a un taux de PAS ; un texte entre par `lire`.
    pub fn du_taux(t: Taux) -> Option<TauxDePas> {
        let t = socle::grandeurs::aux_centiemes(t)?;
        (Taux::ZERO..Taux::CENT_POUR_CENT).contains(&t).then_some(TauxDePas(t))
    }

    /// Le taux, en pourcent, ses deux decimales ecrites : ce qu'un document en imprime.
    pub fn taux(self) -> Taux {
        self.0
    }

    /// Le prelevement que ce taux prend sur le montant soumis `soumis`, exact (`Montant::au_centime` le fixe).
    pub fn prelevement(self, soumis: Montant) -> Montant {
        soumis.fois_taux(self.0)
    }
}

impl std::fmt::Display for TauxDePas {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match socle::grandeurs::ecrit::texte::texte(self.0) {
            Ok(t) => f.write_str(&t),
            Err(_) => Err(std::fmt::Error),
        }
    }
}

impl Serialize for TauxDePas {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for TauxDePas {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<TauxDePas, D::Error> {
        let t = String::deserialize(d)?;
        TauxDePas::lire(&t).ok_or_else(|| serde::de::Error::custom(format!("{} n'est pas un taux de PAS (deux chiffres au plus, un point, deux chiffres)", repr(&t))))
    }
}

// Le fichier le garde tel que la DGFiP le transmet (« 1.90 », `TauxDePas::lire`) ; l'ecran le montre a la francaise.
impl crate::fiche::FormeDeCase for TauxDePas {
    const SORTE: crate::fiche::SorteDeCase = crate::fiche::SorteDeCase::Taux;
}

/// L'IDENTIFIANT DU TAUX DE PAS (S21.G00.50.008) : « Identifiant du taux porté par le CRM PAS [...] transmis par la
/// DGFIP. En cas de contrat à durée déterminée dont le terme initial n'excède pas deux mois ou dont le terme est imprécis
/// cette rubrique doit être valorisée à « -1 » » ; `N [1,18]`, « CSL 00 : -1|0|[1-9][0-9]{0,17} »
/// (`atelier/reference/norme-dsn/texte/bloc-S21.G00.50.txt`, l. 165-178). `SansCrm` (« -1 ») ou le numero que la DGFiP
/// donne, garde tel que lu ; il s'ecrit comme il a ete lu. Que portent un taux recu de la fiche, ce qu'un compte rendu PAS
/// releve, le taux qui vaut, le prelevement d'un versement, la paie versee d'un engagement importe et la DSN lue.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IdentifiantDuTauxPas {
    SansCrm,
    Numero(String),
}

impl IdentifiantDuTauxPas {
    /// L'identifiant ecrit `texte`, ou la phrase qui le refuse (la CSL 00 de la norme).
    pub fn lire(texte: &str) -> R<IdentifiantDuTauxPas> {
        if texte == "-1" {
            return Ok(IdentifiantDuTauxPas::SansCrm);
        }
        let chiffres = !texte.is_empty() && texte.len() <= 18 && texte.bytes().all(|b| b.is_ascii_digit());
        if chiffres && (texte == "0" || !texte.starts_with('0')) {
            return Ok(IdentifiantDuTauxPas::Numero(texte.to_string()));
        }
        Err(socle::refus!(
            "Identifiant du taux de PAS {} : -1, 0, ou un nombre de 1 à 18 chiffres qui ne commence pas par 0 (S21.G00.50.008).",
            repr(texte)
        ))
    }

    /// « -1 » : le contrat court ou au terme imprecis, sans compte rendu de la DGFiP.
    pub fn sans_crm(&self) -> bool {
        *self == IdentifiantDuTauxPas::SansCrm
    }

    pub fn as_str(&self) -> &str {
        match self {
            IdentifiantDuTauxPas::SansCrm => "-1",
            IdentifiantDuTauxPas::Numero(n) => n,
        }
    }
}

impl std::fmt::Display for IdentifiantDuTauxPas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Serialize for IdentifiantDuTauxPas {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for IdentifiantDuTauxPas {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = String::deserialize(d)?;
        IdentifiantDuTauxPas::lire(&t).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}

impl crate::fiche::FormeDeCase for IdentifiantDuTauxPas {
    const SORTE: crate::fiche::SorteDeCase = crate::fiche::SorteDeCase::Texte;
}

/// UN TAUX DE PAS RECU : le taux, toujours ecrit (un compte rendu sans taux lisible n'en pose aucun), son type (que le
/// compte rendu peut taire), l'identifiant et l'instant de sa mise a disposition (AAAAMMJJHHMMSS), et le mois de la DSN
/// a laquelle il repond. Il vient d'un compte rendu de la DGFiP (`routes::gestes::suites`) ou d'une DSN deja deposee
/// (`compagnie::taux_pas::derniers_taux_des_dsn`), s'ecrit dans la fiche de son salarie (`taux_pas`, une valeur datee du
/// jour ou il commence de valoir, `date_d_effet`), qui ne le saisit pas, et la paie applique celui en vigueur
/// (`taux_dgfip`).
///
/// Taux de PAS reçu : son taux, son type, son identifiant, l'instant de sa mise à disposition, la DSN mensuelle à
/// laquelle il répond ; la case `taux_pas` de la fiche d'un salarié le porte, qui ne se saisit pas ; il se reçoit pour
/// un salarié, la clé de sa fiche à côté ; la paie applique celui en vigueur, `taux_dgfip`. Ses formes, à leur porte :
/// ce qu'un compte rendu de nature 94 dit, `envois::retours::ReleveTauxPas` ; ce qu'un scénario du banc annonce,
/// `envois::organismes_simules::TauxPasAnnonce` ; la situation du taux d'un salarié, `Situation`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TauxRecu {
    pub taux: TauxDePas,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<TypeDeTauxPas>,
    pub identifiant: IdentifiantDuTauxPas,
    #[serde(with = "socle::paris::ecrit::compacte")]
    pub mis_a_disposition: socle::paris::Moment,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub en_retour_de: Option<Mois>,
}

// ------------------------------------------------------------- peremption

/// Un taux transmis par la DGFiP vaut jusqu'a la fin du deuxieme mois suivant
/// celui de sa mise a disposition : le debiteur « applique le taux calculé par
/// l'administration fiscale, au plus tard le deuxième mois suivant sa
/// transmission » (CGI, art. 1671, 2, `atelier/reference/sources/
/// code-general-des-impots/articles-20261021.md`) ; « le taux de prélèvement est
/// applicable jusqu'à la fin du deuxième mois qui suit sa mise à disposition » :
/// mis a disposition le 10 fevrier, il est « valide jusqu'au 30 avril »
/// (BOI-IR-PAS-30-10-20, § 70, `atelier/reference/sources/bofip/
/// BOI-IR-PAS-30-10-20-20181203.html`).
pub const VALIDITE: Duree<EnMois> = Duree::mois(2);

impl TauxRecu {
    /// Le jour de sa mise a disposition : d'ou court sa validite.
    pub fn mise_a_disposition(&self) -> Jour {
        self.mis_a_disposition.jour_de_paris()
    }
}

/// Dernier jour ou ce taux est celui du salarie ; `None` au-dela de 9999.
pub fn fin_de_validite(e: &TauxRecu) -> Option<Jour> {
    match e.mise_a_disposition().mois_civil().apres(VALIDITE) {
        Ok(m) => Some(m.dernier_jour()),
        Err(_) => None,
    }
}

/// Un taux dont la fin de validite ne se sait pas est traite comme perime ; le bareme (tout type autre que 01) ne se
/// perime pas.
pub fn est_perime(e: &TauxRecu, le: Jour) -> bool {
    if !e.r#type.is_some_and(TypeDeTauxPas::transmis) {
        return false;
    }
    fin_de_validite(e).is_none_or(|fin| le > fin)
}

// ------------------------------------------------------------------ lecture

/// Vrai seulement si la fiche est la ET qu'elle n'a pas de NIR.
pub fn sans_nir(ctx: &Contexte, cle: &IdSalarie) -> bool {
    ctx.salaries.get(cle).is_some_and(|f| f.nir.portee().is_none())
}

/// Le jour auquel on demande si un taux vaut encore : celui du contexte.
pub fn le_jour(ctx: &Contexte, le: Option<Jour>) -> Jour {
    match le {
        Some(j) => j,
        None => ctx.date,
    }
}

/// LES TAUX RECUS POUR LE SALARIE `cle`, du premier mis a disposition au dernier (a instant egal, dans l'ordre ou ils
/// se sont ecrits), ceux de sa fiche s'il en a une. Une valeur de la fiche qui n'est pas un taux (la case vide d'avant le
/// premier) n'en est pas un.
pub fn recus(ctx: &Contexte, cle: &IdSalarie) -> R<Vec<TauxRecu>> {
    let mut ecrits: Vec<_> = ctx.salarie_brut(cle).into_iter().flat_map(|fiche| fiche.taux_pas.iter().flatten()).collect();
    ecrits.sort_by_key(|e| e.depuis);
    let mut r: Vec<TauxRecu> =ecrits.into_iter().filter_map(|e| e.valeur.dite()).cloned().collect();
    r.sort_by_key(|v| v.mis_a_disposition);
    Ok(r)
}


/// LE TAUX EN RETOUR DE LA DSN D'UN MOIS VAUT POUR LES MOIS QUI SUIVENT, JAMAIS POUR CELUI QU'ELLE DECLARE. Le compte
/// rendu est « établi par l'administration fiscale en retour de chaque déclaration sociale nominative » (BOI-IR-PAS-30-10-20,
/// § 20, `atelier/reference/sources/bofip/BOI-IR-PAS-30-10-20-extrait-taux.md`) ; le taux de celui qui repond a la DSN de
/// janvier sert a « précompter la retenue à la source sur les revenus versés au titre des mois de février, mars et avril »
/// (§ 70, exemple 1). La DSN d'un mois a deja declare le taux « précompté appliqué » a chacun de ses versements
/// (S21.G00.50.006, `atelier/reference/norme-dsn/texte/bloc-S21.G00.50.txt`) ; le compte rendu qui lui repond porte « un
/// identifiant propre » (CSS, art. R. 133-13, V, 1°, `atelier/reference/sources/code-de-la-securite-sociale/
/// articles-20261030.md`) : s'il valait pour les versements qu'elle declare, chaque DSN deposee avant eux serait a
/// refaire par sa propre reponse, et son annule-et-remplace par la sienne. INFERENCE (les textes supposent la DSN deposee
/// apres le versement) : un taux en retour de la DSN du mois `M` ne vaut pas pour la paie de `M`, ni d'un mois d'avant.
fn en_retour_d_un_mois_qui_n_est_pas_avant(e: &TauxRecu, mois: Option<Mois>) -> bool {
    mois.zip(e.en_retour_de.dite()).is_some_and(|(m, retour)| *retour >= m)
}

/// Le jour ou un taux recu commence de valoir dans la fiche (`depuis` de sa valeur datee) : le jour de sa mise a
/// disposition `mad`, et, en retour de la DSN du mois `en_retour_de`, pas avant le premier jour du mois qui suit
/// (`en_retour_d_un_mois_qui_n_est_pas_avant`). Deux comptes rendus du meme jour, l'un pour le mois, l'autre en retour
/// de sa DSN, ne s'ecrasent donc pas.
pub fn date_d_effet(mad: Jour, en_retour_de: Option<Mois>) -> Jour {
    match en_retour_de {
        Some(m) => m.suivant().premier_jour().max(mad),
        None => mad,
    }
}

/// LE TAUX DU SALARIE AU JOUR `le`, pour la paie du mois `mois` : de ceux qu'il a recus, le dernier mis a disposition au
/// plus tard ce jour-la, hors ceux qui repondent a la DSN de ce mois ou d'un mois d'apres
/// (`en_retour_d_un_mois_qui_n_est_pas_avant`). Le debiteur « applique le taux calculé par l'administration fiscale, au
/// plus tard le deuxième mois suivant sa transmission » (CGI, art. 1671, 2, `atelier/reference/sources/
/// code-general-des-impots/articles-20261021.md`) : un taux vaut des sa mise a disposition (BOI-IR-PAS-30-10-20, § 70 et
/// 80, `atelier/reference/sources/bofip/BOI-IR-PAS-30-10-20-extrait-taux.md`), pour toute retenue faite a partir de ce
/// jour ; la retenue est « effectuée par le débiteur lors du paiement » (CGI, art. 1671, 1, meme fichier) : un taux
/// transmis apres le paiement d'un salaire ne vaut pas pour lui. Aucun taux recu avant ce jour : aucun (la grille de
/// l'article 204 H s'applique).
fn en_vigueur<'a>(recus: &'a [TauxRecu], le: Jour, mois: Option<Mois>) -> Option<&'a TauxRecu> {
    let mis_a_disposition: Vec<&TauxRecu> = recus.iter().filter(|e| e.mise_a_disposition() <= le && !en_retour_d_un_mois_qui_n_est_pas_avant(e, mois)).collect();
    let transmis = |e: &&TauxRecu| e.r#type.is_some_and(TypeDeTauxPas::transmis);
    // Un compte rendu sans taux transmis ne fait pas oublier un taux transmis encore valide : la DGFiP releve comme une
    // erreur l'« utilisation d'un taux par defaut alors meme que le collecteur dispose d'un taux transmis par la DGFiP qui
    // est encore valide » (DGFiP, « Les comptes rendus metier (CRM) pour le PAS »,
    // `atelier/reference/sources/dgfip-pas/dgfip-comptes-rendus-metier-pas-20261111.pdf`).
    match mis_a_disposition.last() {
        Some(dernier) if !transmis(dernier) => match mis_a_disposition.iter().rev().find(|e| transmis(e) && !est_perime(e, le)) {
            Some(valide) => Some(*valide),
            None => Some(*dernier),
        },
        dernier => dernier.copied(),
    }
}

// ------------------------------------------ la grille de l'article 204 H du CGI

pub const ZONE_DEFAUT: &str = "metropole";

/// La section des taux par defaut du bareme (`pas_taux_par_defaut`).
fn section(bareme: &Pile) -> RPas<&PasParDefaut> {
    bareme.pas_taux_par_defaut.as_ref().ok_or_else(|| {
        ErreurPas::SansGrille(socle::refus!("Le barème ne donne pas les taux par défaut du prélèvement à la \
             source : sans eux, le moteur ne sait pas quel taux appliquer à qui \
             n'a pas de taux de la DGFiP. Le barème livré de l'année en cours \
             les donne : mettre le logiciel à jour."))
    })
}

/// L'abattement contrats courts en vigueur : la moitie du SMIC net imposable (le bareme le porte a sa date).
pub fn abattement(bareme: &Pile) -> RPas<Montant> {
    section(bareme)?.abattement_contrats_courts.map(|n| n.0).ok_or_else(|| ErreurPas::Autre(socle::fichiers::absent("abattement_contrats_courts")))
}

/// La grille en vigueur a cette date pour cette zone (elles changent au 1er mai).
pub fn grille<'a>(bareme: &'a Pile, le: Option<Jour>, zone: &str) -> RPas<&'a GrillePas> {
    let grilles = &section(bareme)?.grilles;
    let mut meilleure: Option<&GrillePas> = None;
    for g in grilles.iter().filter(|g| g.zone == zone) {
        if let Some(l) = le {
            if g.depuis > l {
                continue;
            }
        }
        // `max` garde la premiere des egales.
        if meilleure.is_none_or(|m| g.depuis > m.depuis) {
            meilleure = Some(g);
        }
    }
    meilleure.ok_or_else(|| {
        let connues: BTreeSet<&str> = grilles.iter().map(|g| g.zone.as_str()).collect();
        ErreurPas::SansGrille(socle::refus!(
            "Aucune grille de taux par défaut pour la zone {}{}. Zones \
             connues du barème : {}.",
            repr(zone),
            match le {
                Some(j) => format!(" au {}", j.iso()),
                None => String::new(),
            },
            connues.into_iter().collect::<Vec<_>>().join(", ")
        ))
    })
}

/// `(taux, type de taux)` pour un montant DEJA abattu.
pub fn taux_par_defaut(bareme: &Pile, montant: Montant, le: Option<Jour>, zone: &str) -> RPas<(TauxDePas, TypeDeTauxPas)> {
    let g = grille(bareme, le, zone)?;
    for t in &g.tranches {
        // La derniere tranche n'a pas de haut.
        if montant >= t.bas && t.haut.is_none_or(|h| montant < h) {
            // Le taux de la grille (CGI 204 H, III) a deux decimales au plus : il s'ecrit avec ses deux decimales.
            let taux = t.taux.a_deux_decimales();
            return match TauxDePas::du_taux(taux) {
                Some(t) => Ok((t, g.genre)),
                None => Err(ErreurPas::Autre(socle::refus!(socle::du_logiciel!("La grille du PAS porte le taux {} : un taux de PAS s'écrit en un ou deux chiffres et deux décimales."), socle::grandeurs::ecrit::sans_zero::dit(taux)))),
            };
        }
    }
    // Seul un montant negatif tombe ici : taux zero.
    Ok((TauxDePas::ZERO, g.genre))
}

/// LE PRELEVEMENT D'UN VERSEMENT, par l'un des deux chemins : tel que la paie l'ecrit et le relit (les montants en
/// texte, `socle::num::nombre`).
///
/// Prélèvement d'un versement : le taux appliqué, son type et son identifiant, l'abattement, le montant soumis, l'impôt
/// prélevé : S21.G00.50.006 à .013, et la retenue d'un salarié domicilié hors de France, sa cotisation 077 ; ce que les
/// pièces d'une paie importée en disent, sans abattement ni montant soumis, `engagement::importe::PasImporte`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Versement {
    pub taux: TauxDePas,
    #[serde(rename = "type")]
    pub type_taux: Option<TypeDeTauxPas>,
    pub identifiant: Option<IdentifiantDuTauxPas>,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub abattement: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub montant_soumis: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub prelevement: Montant,
    /// LA RETENUE A LA SOURCE d'un salarie domicilie hors de France (CGI 182 A et 182 A bis), a la place du
    /// prelevement (`non_resident`) : retenue sur la paie, elle se declare en cotisation 077 (S21.G00.81) et se verse au
    /// Tresor, pas a la DGFiP du prelevement. Vide pour un salarie domicilie en France, et pour celui dont une convention
    /// reserve l'impot a son pays.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "socle::grandeurs::ecrit::nombre::option")]
    pub retenue_non_resident: Option<Montant>,
}

impl Versement {
    /// L'impot que la paie retient au salarie : le prelevement, ou la retenue d'un salarie domicilie hors de France.
    pub fn impot_retenu(&self) -> Montant {
        match self.retenue_non_resident {
            Some(r) => self.prelevement + r,
            None => self.prelevement,
        }
    }
}

/// Tout le bloc 50 cote PAS quand aucun taux DGFiP ne s'applique ; pas
/// d'identifiant (S21.G00.50.008 est interdite hors taux DGFiP).
pub fn rubriques_par_defaut(
    bareme: &Pile,
    remuneration_nette_fiscale: Montant,
    le: Option<Jour>,
    contrat_court: bool,
    zone: &str,
) -> RPas<Versement> {
    let rnf = remuneration_nette_fiscale.au_centime();
    let abat = if contrat_court { abattement(bareme)? } else { Montant::ZERO };
    // L'abattement ne creuse pas : il se limite a ce qu'il y a a abattre.
    let abat = abat.min(plancher(rnf)).au_centime();
    let soumis = plancher(rnf - abat).au_centime();
    let (taux, type_taux) = taux_par_defaut(bareme, soumis, le, zone)?;
    let prelevement = taux.prelevement(soumis).au_centime();
    Ok(Versement {
        taux,
        type_taux: Some(type_taux),
        identifiant: None,
        abattement: abat,
        montant_soumis: soumis,
        prelevement,
        retenue_non_resident: None,
    })
}

// ------------------------------------------- lequel des deux chemins, et pour
//                                              quel versement

/// Le taux recu qui s'applique a un versement du jour `le` de la paie du mois `mois`, ou `None` : pas de taux DGFiP
/// applicable, c'est la grille. Un taux perime compte pour rien : seul vaut le taux en vigueur quand sa situation est
/// `Valide` (`situation_et_taux`).
pub fn taux_dgfip(ctx: &Contexte, cle: &IdSalarie, le: Option<Jour>, mois: Option<Mois>) -> R<Option<TauxRecu>> {
    let (s, e) = situation_et_taux(ctx, cle, le, mois)?;
    match s.situation {
        SituationDuTaux::Valide => Ok(e),
        SituationDuTaux::Perime | SituationDuTaux::Bareme | SituationDuTaux::Inconnu | SituationDuTaux::SansNir => Ok(None),
    }
}

/// La fiche d'un salarie sans ses taux recus : ce qu'une paie lit de la fiche hors du taux, qu'elle lit au jour de son
/// versement (`taux_dgfip`).
pub fn sans_taux_recus(fiche: &crate::fiche::ChampsSalarie) -> crate::fiche::ChampsSalarie {
    crate::fiche::ChampsSalarie { taux_pas: None, ..fiche.clone() }
}

/// Le prelevement d'UN versement. Un taux recu s'applique tel quel, sur la
/// remuneration nette fiscale entiere, sans abattement.
pub fn du_versement(
    taux: Option<&TauxRecu>,
    bareme: &Pile,
    remuneration_nette_fiscale: Montant,
    le: Option<Jour>,
    contrat_court: bool,
    zone: &str,
) -> RPas<Versement> {
    let Some(t) = taux else {
        return rubriques_par_defaut(bareme, remuneration_nette_fiscale, le, contrat_court, zone);
    };
    let taux = t.taux;
    let (soumis, prelevement) = au_taux_transmis(taux, remuneration_nette_fiscale);
    Ok(Versement {
        taux,
        type_taux: t.r#type,
        identifiant: Some(t.identifiant.clone()),
        abattement: Montant::ZERO,
        montant_soumis: soumis,
        prelevement,
        retenue_non_resident: None,
    })
}

/// LE PRELEVEMENT D'UN VERSEMENT AU TAUX QUE LA DGFiP A TRANSMIS `taux` : le montant soumis (la remuneration nette fiscale
/// au centime, sans abattement) et l'impot preleve au centime. Le chemin d'un taux recu (`du_versement`), et celui d'un
/// taux qu'une paie importee imprime (`engagement::etats::pas_au_taux_imprime`).
pub fn au_taux_transmis(taux: TauxDePas, remuneration_nette_fiscale: Montant) -> (Montant, Montant) {
    // UNE REMUNERATION NETTE FISCALE NEGATIVE N'EST PAS UNE ASSIETTE NEGATIVE. Fiche DSN 1810 « Remuneration nette fiscale
    // negative » (`atelier/reference/sources/suspension-non-remuneree/net-entreprises-fiche1810-rnf-negative-pas-20250322.txt`) :
    // « La rubrique « Montant soumis au PAS - S21.G00.50.013 » ne peut pas etre renseignee avec une valeur negative. Il
    // convient alors de renseigner [...] a 0.00 » (l'exemple : 50.002 = -180.00, 50.009 = 0.00, 50.013 = 0.00) ; le cahier
    // technique refuse le signe moins en 50.009 et 50.013 et l'accepte en 50.002 (`norme-dsn/texte/bloc-S21.G00.50.txt`).
    // La grille (`rubriques_par_defaut`) plancher deja a zero ; le taux DGFiP aussi. Le cas : un mois sans salaire ou la
    // part patronale de sante reste due et se reintegre (CGI 83, 1° quater, meme dossier, `legi-extrait-code-general-des-
    // impots-20261015.md`).
    let soumis = plancher(remuneration_nette_fiscale.au_centime());
    (soumis, taux.prelevement(soumis).au_centime())
}

/// Le montant `x`, ou zero s'il est negatif (a zero, `x` lui-meme).
fn plancher(x: Montant) -> Montant {
    if Montant::ZERO > x {
        Montant::ZERO
    } else {
        x
    }
}

// ------------------------------------------- le salarie domicilie hors de France

/// CE QUE LES PAIES D'UN MOIS D'UN SALARIE DOMICILIE HORS DE FRANCE APPORTENT A SA RETENUE : les salaires (CGI 182 A :
/// leur net imposable) et les remunerations d'artiste (CGI 182 A bis : le brut moins les cotisations sociales, BOFiP,
/// BOI-IR-DOMIC-10-20-20-20, § 140). Les deux se retiennent chacun a son tarif.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BaseDeLaRetenue {
    pub salaires: Montant,
    pub artistes: Montant,
}

impl BaseDeLaRetenue {
    /// Rien : un mois sans paie.
    pub const RIEN: BaseDeLaRetenue = BaseDeLaRetenue { salaires: Montant::ZERO, artistes: Montant::ZERO };
}

impl std::ops::Add for BaseDeLaRetenue {
    type Output = BaseDeLaRetenue;
    fn add(self, b: BaseDeLaRetenue) -> BaseDeLaRetenue {
        BaseDeLaRetenue { salaires: self.salaires + b.salaires, artistes: self.artistes + b.artistes }
    }
}

/// LA RETENUE DU MOIS d'un salarie domicilie hors de France, sur ce que ses paies du mois apportent (`base`), au bareme
/// `bar` du mois :
/// - les salaires (CGI 182 A, II et III ; fiche net-entreprises 2981, l. 27 : « la base de calcul est égale à la
///   rémunération nette fiscale après application d'un abattement de 10 % ») : abattus de 10 %, puis le tarif progressif
///   de l'annee par mois (`Pile::tranches_de_la_retenue` ; l'exemple de la fiche, l. 194-195 : 2 000 € donnent 1 800 €,
///   puis 12 % de 360 €, soit 43,20 €) ;
/// - les remunerations d'artiste (CGI 182 A bis) : abattues de 10 %, puis 15 % ;
/// - aucune retenue quand elle n'excede pas 8 € par mois pour un meme salarie (CGI 1671 A).
///
/// Textes : `atelier/reference/sources/net-entreprises-base-connaissances/`, `net-entreprises-actualites/` et le CGI.
pub fn retenue_du_mois(bar: &Pile, base: BaseDeLaRetenue) -> R<Montant> {
    let Some(nr) = bar.non_residents.as_ref() else {
        return Err(socle::refus!(socle::du_logiciel!("Le barème du mois ne porte pas la retenue à la source d'un salarié domicilié hors de France.")));
    };
    let abattu = |m: Montant, t: Taux| plancher(m - m * t.en_coefficient());
    let mut retenue = Montant::ZERO;
    let salaires = abattu(base.salaires, nr.abattement_des_salaires).au_centime();
    if salaires > Montant::ZERO {
        let Some(tarif) = bar.tranches_de_la_retenue.as_ref() else {
            return Err(socle::refus!(socle::du_logiciel!("Le barème du mois ne porte pas les tranches de la retenue à la source des salariés domiciliés hors de France, que la loi de finances revoit chaque année.")));
        };
        let mut bas = Montant::ZERO;
        for t in &tarif.tranches {
            // La derniere tranche n'a pas de limite : elle va jusqu'au salaire.
            let haut = match t.jusqu_a {
                Some(h) => h.min(salaires),
                None => salaires,
            };
            if haut > bas {
                retenue += (haut - bas) * t.taux.en_coefficient();
            }
            match t.jusqu_a {
                Some(h) if h < salaires => bas = h,
                _ => break,
            }
        }
    }
    let artistes = abattu(base.artistes, nr.retenue_des_artistes.abattement).au_centime();
    retenue += artistes * nr.retenue_des_artistes.taux.en_coefficient();
    let retenue = retenue.au_centime();
    Ok(if retenue > nr.seuil_par_mois { retenue } else { Montant::ZERO })
}

/// LE VERSEMENT D'UNE PAIE D'UN SALARIE DOMICILIE HORS DE FRANCE : ni taux ni prelevement (CGI 204 D ; fiche
/// net-entreprises 2981, l. 82-96 : 50.006, 50.009 et 50.013 a 0.00, 50.007 « 13 - Barème mensuel métropole ») ; sa
/// retenue (`retenue_du_mois`), sauf si une convention reserve l'impot a son pays (`retenue` vide).
pub fn non_resident(retenue: Option<Montant>) -> Versement {
    Versement {
        taux: TauxDePas::ZERO,
        type_taux: Some(TypeDeTauxPas::BaremeMensuelMetropole),
        identifiant: None,
        abattement: Montant::ZERO,
        montant_soumis: Montant::ZERO,
        prelevement: Montant::ZERO,
        retenue_non_resident: retenue,
    }
}

// ------------------------------------------------------------- diagnostic

/// OU EN EST LE TAUX D'UN SALARIE.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SituationDuTaux {
    /// Un taux transmis par la DGFiP, en cours de validite.
    Valide,
    /// Un taux transmis par la DGFiP, perime.
    Perime,
    /// Un taux recu d'un autre type que 01 : la grille s'applique.
    Bareme,
    /// Aucun taux recu.
    Inconnu,
    /// Pas de NIR dans la fiche.
    SansNir,
}

impl SituationDuTaux {
    pub fn libelle(self) -> &'static str {
        match self {
            SituationDuTaux::Valide => "taux transmis par les impôts, en cours de validité",
            SituationDuTaux::Perime => "taux transmis par les impôts, périmé : ce n'est plus le taux du salarié",
            SituationDuTaux::Bareme => "aucun taux personnalisé : c'est le barème qui s'applique",
            SituationDuTaux::Inconnu => "aucun taux connu",
            SituationDuTaux::SansNir => "pas de numéro de sécurité sociale : les impôts ne donnent pas de taux sans lui",
        }
    }
}

/// OU EN EST LE TAUX D'UN SALARIE : sa situation, le taux en vigueur tel qu'il est ecrit, et ce qu'il faudrait demander.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Situation {
    pub salarie: IdSalarie,
    pub situation: SituationDuTaux,
    pub libelle: &'static str,
    pub taux: Option<TauxDePas>,
    #[serde(rename = "type")]
    pub type_taux: Option<TypeDeTauxPas>,
    pub identifiant: Option<IdentifiantDuTauxPas>,
    pub valable_jusqu_a: Option<Jour>,
    pub a_demander: bool,
    #[serde(with = "socle::paris::ecrit::compacte::option")]
    pub dernier_recu: Option<socle::paris::Moment>,
}

/// Ou en est le taux d'un salarie au jour `le`, pour la paie du mois `mois` (`en_vigueur`). Ne refuse que si sa fiche est
/// illisible.
pub fn situation(ctx: &Contexte, cle: &IdSalarie, le: Option<Jour>, mois: Option<Mois>) -> R<Situation> {
    situation_et_taux(ctx, cle, le, mois).map(|(s, _)| s)
}

/// La situation du taux, et le taux recu en vigueur qu'elle juge.
fn situation_et_taux(ctx: &Contexte, cle: &IdSalarie, le: Option<Jour>, mois: Option<Mois>) -> R<(Situation, Option<TauxRecu>)> {
    let le = le_jour(ctx, le);
    let recus = recus(ctx, cle)?;
    let e = en_vigueur(&recus, le, mois);
    let quoi = match e {
        None if sans_nir(ctx, cle) => SituationDuTaux::SansNir,
        None => SituationDuTaux::Inconnu,
        Some(e) if !e.r#type.is_some_and(TypeDeTauxPas::transmis) => {
            if sans_nir(ctx, cle) {
                SituationDuTaux::SansNir
            } else {
                SituationDuTaux::Bareme
            }
        }
        Some(e) => {
            if est_perime(e, le) {
                SituationDuTaux::Perime
            } else {
                SituationDuTaux::Valide
            }
        }
    };
    // Sans taux, ses cases ne disent rien.
    let s = Situation {
        salarie: cle.clone(),
        situation: quoi,
        libelle: quoi.libelle(),
        taux: e.map(|e| e.taux),
        type_taux: e.and_then(|e| e.r#type),
        identifiant: e.map(|e| e.identifiant.clone()),
        valable_jusqu_a: e.and_then(fin_de_validite),
        a_demander: match quoi {
            SituationDuTaux::Perime | SituationDuTaux::Bareme | SituationDuTaux::Inconnu => true,
            SituationDuTaux::Valide | SituationDuTaux::SansNir => false,
        },
        dernier_recu: recus.last().map(|r| r.mis_a_disposition),
    };
    Ok((s, e.cloned()))
}

fn archive(ctx: &Contexte, cle: &IdSalarie) -> bool {
    ctx.salaries.get(cle).is_some_and(|f| f.archivee())
}

/// Le meme tableau pour plusieurs salaries, dans l'ordre alphabetique. Sans liste : ceux des fiches, moins les archives.
pub fn diagnostic(ctx: &Contexte, cles: Option<&[IdSalarie]>, le: Option<Jour>, mois: Option<Mois>) -> R<Vec<Situation>> {
    let cles: BTreeSet<IdSalarie> = match cles {
        Some(c) => c.iter().cloned().collect(),
        None => ctx.salaries.keys().filter(|c| !archive(ctx, c)).cloned().collect(),
    };
    cles.iter().map(|c| situation(ctx, c, le, mois)).collect()
}

/// Les phrases a dire au depot de la DSN et a la production des bulletins (`depart::sans_taux_recu`), une par salarie
/// dont la paie prendrait la grille de l'article 204 H, III (CGI, art. 1671, 2 : « A défaut de taux transmis par
/// l'administration ») : ce que sa fiche sait des taux recus. Vide si tout va bien.
pub fn avertissements(ctx: &Contexte, cles: Option<&[IdSalarie]>, le: Option<Jour>, mois: Option<Mois>) -> R<Vec<String>> {
    let mut lignes = Vec::new();
    for s in diagnostic(ctx, cles, le, mois)? {
        let mut ligne = format!("{} : ", ctx.nomme(&s.salarie));
        ligne += &match s.situation {
            SituationDuTaux::Valide => continue,
            SituationDuTaux::Perime => {
                let taux = match s.taux {
                    Some(t) => format!(" ({} %)", socle::texte::a_virgule(t.taux())),
                    None => String::new(),
                };
                match s.valable_jusqu_a {
                    Some(j) => format!("le dernier taux transmis par la DGFiP{} valait jusqu'au {}", taux, j.jj_mm_aaaa()),
                    None => format!("le dernier taux transmis par la DGFiP{} n'est plus valable", taux),
                }
            }
            SituationDuTaux::SansNir => concat!("sans NIR sur sa fiche (", crate::page!(Salaries), "), la DGFiP ne peut transmettre aucun taux").into(),
            SituationDuTaux::Bareme | SituationDuTaux::Inconnu => "aucun taux transmis par la DGFiP".into(),
        };
        lignes.push(ligne);
    }
    Ok(lignes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un taux recu, ecrit en texte et lu par la porte du socle.
    fn lu(texte: &str) -> TauxRecu {
        socle::forme::lire_texte(texte, "le taux").unwrap()
    }

    /// Le jour que le test ecrit (`AAAA-MM-JJ`), lu par sa forme.
    fn jour(ecrit: &str) -> Jour {
        socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le jour du test").unwrap()
    }

    /// Le mois que le test ecrit (`AAAA-MM`), lu par sa forme.
    fn mois(ecrit: &str) -> Mois {
        socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le mois du test").unwrap()
    }

    fn recu(taux: &str, id: &str, le: &str, retour: Option<&str>) -> TauxRecu {
        let retour = match retour {
            Some(m) => format!(r#", "en_retour_de": "{}""#, m),
            None => String::new(),
        };
        lu(&format!(r#"{{"taux": "{}", "type": "01", "identifiant": "{}", "mis_a_disposition": "{}"{}}}"#, taux, id, le, retour))
    }

    /// LA DATE D'EFFET D'UN TAUX TRANSMIS. Le debiteur « applique le taux calculé par l'administration fiscale, au plus
    /// tard le deuxième mois suivant sa transmission » (CGI, art. 1671, 2, `atelier/reference/sources/code-general-des-
    /// impots/articles-20261021.md`, l. 135) ; la retenue « est effectuée par le débiteur lors du paiement » (meme
    /// article, 1, l. 132) ; le taux est « applicable jusqu'à la fin du deuxième mois qui suit sa mise à disposition »
    /// (BOI-IR-PAS-30-10-20, § 70, `atelier/reference/sources/bofip/BOI-IR-PAS-30-10-20-extrait-taux.md`, l. 23-24). Un
    /// taux vaut donc pour tout paiement fait a partir du jour de sa mise a disposition, et pour aucun avant : mis a
    /// disposition le 13/03, il vaut pour le salaire paye le 14/03 ; celui du 15/04 ne vaut pas pour lui, il vaut pour
    /// celui paye le 15/04. Sans taux recu avant le paiement : aucun, la grille s'applique.
    #[test]
    fn un_taux_vaut_pour_tout_paiement_a_partir_de_sa_mise_a_disposition() {
        let taux = |id: &str, le: &str| recu("9.40", id, le, None);
        let recus = vec![taux("480747943", "20260313070000"), taux("985249073", "20260415100000")];
        let id = |le: Jour| en_vigueur(&recus, le, None).map(|e| e.identifiant.to_string());
        assert_eq!(id(jour("2026-03-12")), None);
        assert_eq!(id(jour("2026-03-13")), Some("480747943".to_string()));
        assert_eq!(id(jour("2026-03-14")), Some("480747943".to_string()));
        assert_eq!(id(jour("2026-04-14")), Some("480747943".to_string()));
        assert_eq!(id(jour("2026-04-15")), Some("985249073".to_string()));
        assert_eq!(id(jour("2024-12-31")), None);
    }

    /// BOI-IR-PAS-30-10-20, § 70, exemple 1 (`atelier/reference/sources/bofip/BOI-IR-PAS-30-10-20-20181203.html`) :
    /// un taux mis a disposition le 10 fevrier « est valide jusqu'au 30 avril ».
    #[test]
    fn un_taux_vaut_jusqu_a_la_fin_du_deuxieme_mois_qui_suit_sa_mise_a_disposition() {
        let e = recu("5.00", "1", "20260210120000", None);
        assert_eq!(fin_de_validite(&e), Some(jour("2026-04-30")));
        assert!(!est_perime(&e, jour("2026-04-30")));
        assert!(est_perime(&e, jour("2026-05-01")));
    }

    /// LE TAUX EN RETOUR DE LA DSN D'UN MOIS VAUT POUR LES MOIS QUI SUIVENT (BOI-IR-PAS-30-10-20, § 20 et § 70, exemple 1 :
    /// le compte rendu de la DSN de janvier sert aux revenus de « février, mars et avril », `atelier/reference/sources/
    /// bofip/BOI-IR-PAS-30-10-20-extrait-taux.md`). La DSN de decembre, deposee le 21/12 pour un versement du 31/12 au
    /// taux du compte rendu du 05/10 (valide jusqu'au 31/12) : son compte rendu du 21/12 ne vaut pas pour la paie de
    /// decembre, il vaut pour celle de janvier, et s'ecrit dans la fiche a partir du 01/01. La reponse a une demande de
    /// taux (sans DSN mensuelle) vaut des sa mise a disposition.
    #[test]
    fn le_taux_en_retour_de_la_dsn_d_un_mois_vaut_pour_les_mois_qui_suivent() {
        let taux = |id: &str, le: &str, retour: Option<&str>| recu("2.30", id, le, retour);
        let recus = vec![taux("157352475", "20261005194311", Some("2026-09")), taux("713288315", "20261221184328", Some("2026-12"))];
        let id = |le: Jour, mois: Mois| en_vigueur(&recus, le, Some(mois)).map(|e| e.identifiant.to_string());
        let decembre = mois("2026-12");
        assert_eq!(id(jour("2026-12-31"), decembre), Some("157352475".to_string()));
        assert_eq!(id(jour("2027-01-05"), decembre), Some("157352475".to_string()));
        assert_eq!(id(jour("2027-01-31"), mois("2027-01")), Some("713288315".to_string()));
        let demande = vec![taux("480747943", "20261221184328", None)];
        assert!(en_vigueur(&demande, jour("2026-12-31"), Some(decembre)).is_some());
        let mad = jour("2026-12-21");
        assert_eq!(date_d_effet(mad, Some(decembre)), jour("2027-01-01"));
        assert_eq!(date_d_effet(mad, Some(decembre.precedent())), mad);
        assert_eq!(date_d_effet(mad, None), mad);
    }
}
