//! LES ECARTS DE CALCUL DE L'IMPORT : a la fin de chaque import, et a l'ouverture de la compagnie, chaque paie importee
//! pas encore comparee se compare a ce que ce moteur aurait calcule de la meme saisie (`engagement::ecarts`), et les
//! ecarts partent chez l'editeur, pour voir ou deux logiciels lisent les textes autrement. Les engagements importes
//! restent tels que l'autre logiciel les a ecrits ; rien ne s'ecrit dans la compagnie que la ligne du journal des
//! incidents et le registre des paies comparees (`journal/ecarts-import.json`, leurs empreintes).
//!
//! UN INCIDENT DE FONCTIONNEMENT COMME LES AUTRES : rien ne s'affiche ni ne se demande. Nature `logiciel`, `ou` =
//! `ecarts_import`, un incident par sorte d'ecart (la cotisation, la grandeur, le logiciel d'origine) ; une paie qui ne
//! se compare pas en fait un par raison, et les libelles de cotisation que la table de lecture ne rattache a rien, un
//! par logiciel. LE GENRE NOMME LA CAUSE, JAMAIS LE CAS : des codes du logiciel (la cotisation, la grandeur et le
//! logiciel d'un ecart ; la sorte de raison d'une paie non comparee, `engagement::ecarts::SorteDeNonComparaison` ; le
//! logiciel des lignes non rattachees), sans aucune valeur de la compagnie, pour que le serveur range sous un meme ticket
//! une cause, d'une compagnie a l'autre ; ce qui distingue deux rapports d'une cause est dans leur detail, signe
//! (`noter`). Puis l'envoi ordinaire
//! (`incidents::envoyer`), qui ne part que si l'envoi a l'editeur est actif sur ce poste.
//!
//! CE QUI PART NE DESIGNE PERSONNE : ni nom, prenom, NIR, naissance ou adresse, ni salaire, brut, net ou montant d'une
//! paie. Seulement la cotisation et les libelles du bulletin, la grandeur, notre taux et le leur, l'ecart RELATIF d'une
//! base ou d'un montant, le mois, l'IDCC et l'annexe de la convention, l'organisation patronale de la compagnie (elle
//! change le taux de la retraite complementaire), la nature, le statut et la qualite de cadre,
//! d'ou vient le taux AT/MP du calcul (la compagnie ou le bulletin), le logiciel reconnu.
//! Sans le fil ni les ecritures du diagnostic (`Note::sans_contexte`) : leurs charges de routes portent des montants.
//! Le texte passe quand meme par le caviardage (`caviardage`, les fiches de la compagnie connues), et un montant ecrit
//! dans une raison (un refus du calcul) devient `<MONTANT>`.
//!
//! UNE PAIE SE COMPARE UNE FOIS, sauf quand le calcul l'a refusee (une configuration a completer) ou que le logiciel ne
//! livre pas de quoi la calculer : elle se compare de nouveau a l'ouverture suivante. Une paie d'avant
//! `engagement::ecarts::COMPAREE_TOUJOURS_DES` que le logiciel ne sait pas calculer n'est pas une comparaison : ni
//! incident, ni registre. UN RAPPORT DEJA NOTE NE SE NOTE PAS DEUX FOIS (meme resume, meme detail : sa
//! signature, que garde `journal/ecarts-import-notes.json`) : un import rejoue ne renvoie rien.

use droit::fiche::Lue as _;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;
use serde::Serialize;

use compagnie::incidents;
use droit::contexte::Contexte;
use droit::fiche::AnnexeConvention;
use engagement::ecarts::{CeQuiDiffere, Comparaison, MesureDeLEcart, OrigineDuTauxAtmp, RegroupementDeComparaison, SorteDeNonComparaison};
use engagement::ecarts_connus::EcartConnuConstate;
use engagement::importe::LogicielDUnBulletin;
use socle::echec::R;
use socle::fichiers::{Empreinte, EmpreinteCourte};
use socle::forme::{Mot, PhraseMasquee};
use socle::masque::DetailMasque;

/// L'endroit, dans le journal des incidents.
pub const OU: &str = "ecarts_import";

/// Un incident a noter : son genre (ce qui le regroupe), son resume, son detail.
#[derive(Debug, Clone, PartialEq)]
pub struct Rapport {
    pub genre: String,
    pub resume: PhraseMasquee,
    pub detail: Detail,
}

/// LE DETAIL D'UN RAPPORT : un ecart de calcul (une cotisation, une grandeur, un logiciel, et chaque paie), une paie qui
/// ne se compare pas (sa raison), des lignes de cotisation que la table ne rattache a rien.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Detail {
    Ecart {
        cotisation: RegroupementDeComparaison,
        libelles: Vec<PhraseMasquee>,
        /// Le code de ce qui differe, un mot du logiciel.
        #[serde(serialize_with = "socle::masque::en_clair")]
        grandeur: &'static str,
        logiciel: LogicielDuRapport,
        idcc: Option<droit::fiche::Idcc>,
        annexe: Option<AnnexeConvention>,
        /// L'organisation patronale de la compagnie, masquee : un texte du rapport, plus une organisation.
        organisation_patronale: Option<PhraseMasquee>,
        cas: Vec<Cas>,
    },
    NonComparee {
        sorte: SorteDeNonComparaison,
        raison: PhraseMasquee,
        idcc: Option<droit::fiche::Idcc>,
        annexe: Option<AnnexeConvention>,
        cas: Vec<Cas>,
    },
    NonRattachees {
        logiciel: LogicielDuRapport,
        libelles: Vec<PhraseMasquee>,
        idcc: Option<droit::fiche::Idcc>,
    },
}

/// LE LOGICIEL QU'UN RAPPORT NOMME : celui que le lecteur a reconnu au bulletin, sinon « autre ». Il s'ecrit et se trie
/// comme ce texte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicielDuRapport(Option<LogicielDUnBulletin>);

impl LogicielDuRapport {
    fn dit(&self) -> &str {
        match &self.0 {
            Some(l) => l.as_str(),
            None => "autre",
        }
    }
}

impl Ord for LogicielDuRapport {
    fn cmp(&self, autre: &Self) -> std::cmp::Ordering {
        self.dit().cmp(autre.dit())
    }
}

impl PartialOrd for LogicielDuRapport {
    fn partial_cmp(&self, autre: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(autre))
    }
}

impl std::fmt::Display for LogicielDuRapport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.dit())
    }
}

/// Une cle de la table de lecture livree, ou « autre » : elle ne designe personne, en clair.
impl Serialize for LogicielDuRapport {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        socle::masque::en_clair(self.dit(), s)
    }
}

impl socle::forme::Citable for LogicielDuRapport {
    fn citation(&self) -> socle::forme::Citation {
        socle::forme::Citation::en_clair(self.dit())
    }
}

/// Une paie d'un rapport : son mois, ce qui la range (le logiciel d'une paie non comparee ; la nature, le statut, la
/// qualite de cadre, d'ou vient le taux AT/MP), et pour un ecart, notre taux, le leur et l'ecart relatif.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cas {
    mois: socle::mois::Mois,
    #[serde(skip_serializing_if = "Option::is_none")]
    logiciel: Option<LogicielDUnBulletin>,
    nature: droit::natures::NatureDeContrat,
    statut: Option<droit::fiche::Statut>,
    cadre: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    taux_atmp: Option<OrigineDuTauxAtmp>,
    /// Ecrits dans leur forme la plus courte ; « -0 » est 0 (`ecrit::sans_zero`).
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::sans_zero::option::serialize")]
    notre_taux: Option<socle::grandeurs::Taux>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::sans_zero::option::serialize")]
    leur_taux: Option<socle::grandeurs::Taux>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::sans_zero::option::serialize")]
    ecart_relatif: Option<socle::grandeurs::Coefficient>,
    /// Les annees dont le calcul a pris l'effectif que les paies reprises proposent (`Comparaison::effectif_propose`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    effectif_propose: Vec<socle::mois::Annee>,
}

fn montant() -> &'static Regex {
    static M: OnceLock<Regex> = OnceLock::new();
    M.get_or_init(|| Regex::new(r"\d[\d\u{a0}\u{202f} .]*[,.]\d{2}\b").expect("motif d'un montant"))
}

/// LE MASQUE DES TEXTES D'UN RAPPORT (un libelle lu sur un bulletin, l'organisation patronale) : un texte d'une piece, qui
/// ne garde que les mots du vocabulaire des pieces (`bulletin_lu::vocabulaire`) ; tout autre mot n'y garde que sa forme.
struct Propre {
    vocabulaire: &'static std::collections::HashSet<String>,
}

impl Propre {
    fn texte(&self, texte: &str) -> PhraseMasquee {
        PhraseMasquee::avec_vocabulaire(texte, self.vocabulaire)
    }

    fn textes(&self, l: &[String]) -> Vec<PhraseMasquee> {
        l.iter().map(|x| self.texte(x)).collect()
    }

    /// L'organisation patronale, masquee comme tout texte du rapport : le texte masque n'est pas une organisation, il
    /// reste texte.
    fn organisation(&self, x: Option<&droit::forme_bareme::OrganisationPatronale>) -> Option<PhraseMasquee> {
        x.map(|o| self.texte(o.as_str()))
    }
}

/// Le registre des paies importees deja comparees (leurs empreintes, `engagement::ecarts::empreinte`).
fn registre(racine: &Path) -> PathBuf {
    racine.join(envois::journal::JOURNAL).join("ecarts-import.json")
}

/// Les empreintes des paies deja comparees ; aucune tant que le registre n'existe pas.
fn comparees(racine: &Path) -> R<BTreeSet<EmpreinteCourte>> {
    let p = registre(racine);
    if !socle::fichiers::existe(&p) {
        return Ok(BTreeSet::new());
    }
    let lues: Vec<EmpreinteCourte> =socle::forme::lire_fichier(&p, "Le registre des paies importées comparées ne se lit pas : le signaler au développeur.")?;
    Ok(lues.into_iter().collect())
}

/// Le registre des rapports deja notes au journal des incidents (leurs signatures : `noter`).
fn registre_des_notes(racine: &Path) -> PathBuf {
    racine.join(envois::journal::JOURNAL).join("ecarts-import-notes.json")
}

/// Les signatures des rapports deja notes ; aucune tant que leur registre n'existe pas.
fn signatures_notees(racine: &Path) -> R<BTreeSet<EmpreinteCourte>> {
    let p = registre_des_notes(racine);
    if !socle::fichiers::existe(&p) {
        return Ok(BTreeSet::new());
    }
    let lues: Vec<EmpreinteCourte> = socle::forme::lire_fichier(&p, "Le registre des écarts d'import notés ne se lit pas : le signaler au développeur.")?;
    Ok(lues.into_iter().collect())
}

/// Le detail d'un rapport tel qu'il se note : sa signature (ce qui le distingue d'un autre rapport de la meme cause), et
/// ce qu'il dit.
#[derive(Serialize)]
struct DetailSigne<'a> {
    #[serde(serialize_with = "socle::masque::en_clair")]
    signature: EmpreinteCourte,
    #[serde(flatten)]
    detail: &'a Detail,
}

/// Le registre des ecarts connus constates sur les paies importees (`EcartConnuConstate`), ranges sous l'empreinte de
/// leur paie (`engagement::ecarts::empreinte`) : ceux de la derniere comparaison de chaque paie, que la carte de la paie
/// importee explique a la compagnie (`mois`).
fn registre_des_connus(racine: &Path) -> PathBuf {
    racine.join(envois::journal::JOURNAL).join("ecarts-connus.json")
}

/// LES ECARTS CONNUS CONSTATES SUR LES PAIES IMPORTEES (`EcartConnuConstate`), par paie, la seule lecture de leur
/// registre ; aucun tant qu'il n'existe pas.
pub fn ecarts_connus_notes(racine: &Path) -> R<BTreeMap<EmpreinteCourte, Vec<EcartConnuConstate>>> {
    let p = registre_des_connus(racine);
    if !socle::fichiers::existe(&p) {
        return Ok(BTreeMap::new());
    }
    socle::forme::lire_fichier(&p, "Le registre des écarts connus des paies importées ne se lit pas : le signaler au développeur.")
}

/// UN REGISTRE DES ECARTS D'IMPORT TEL QU'IL SE LIT (`journal/ecarts-import.json`, `ecarts-import-notes.json`,
/// `ecarts-connus.json`) : ce qu'il garde (`Lu` ; absent, il ne garde rien), ou un registre qui ne se lit pas et dont on
/// ne sait rien (`Illisible`), qui n'est pas un registre vide : ce qui le lit le dit, ne le reecrit pas (ce qu'il garde
/// se perdrait), et ne ferme rien d'autre (« Le logiciel est doux »).
pub enum RegistreLu<T> {
    Lu(T),
    Illisible(socle::echec::Echec),
}

impl<T> RegistreLu<T> {
    fn de(lu: R<T>) -> RegistreLu<T> {
        match lu {
            Ok(v) => RegistreLu::Lu(v),
            Err(e) => RegistreLu::Illisible(e),
        }
    }

    /// Le meme registre, illisible : un incident le dit a l'editeur (`noter_registre_illisible`, nomme par `registre`).
    fn dit_a_l_editeur(self, racine: &Path, registre: &'static str) -> RegistreLu<T> {
        if let RegistreLu::Illisible(e) = &self {
            noter_registre_illisible(racine, registre, e);
        }
        self
    }
}

/// LES ECARTS CONNUS CONSTATES SUR LES PAIES IMPORTEES, tels que leur registre se lit (`ecarts_connus_notes`), pour la
/// carte d'une paie importee (`mois`) : l'incident d'un registre illisible se note une fois, a l'ouverture (`noter`).
pub fn ecarts_connus_lus(racine: &Path) -> RegistreLu<BTreeMap<EmpreinteCourte, Vec<EcartConnuConstate>>> {
    RegistreLu::de(ecarts_connus_notes(racine))
}

/// UN REGISTRE DES ECARTS D'IMPORT QUI NE SE LIT PAS (`RegistreLu::Illisible`) : l'editeur le sait par un incident de
/// fonctionnement, dont le genre nomme le registre et rien de la compagnie. Un incident qui ne se note pas se dit sur la
/// sortie d'erreur.
fn noter_registre_illisible(racine: &Path, registre: &'static str, e: &socle::echec::Echec) {
    #[derive(Serialize)]
    struct Illisible {
        #[serde(serialize_with = "socle::masque::en_clair")]
        registre: &'static str,
        raison: PhraseMasquee,
    }
    let quoi = format!("registre illisible · {}", registre);
    let resume = socle::cite!("Le registre {} ne se lit pas : {}", Mot(registre), e.phrase).masquee();
    let trace = compagnie::diagnostic::trace_du_refus(racine, Some(&e.ne), None);
    let detail = DetailMasque::de(&Illisible { registre, raison: e.phrase.masquee() });
    let note = incidents::Note { nature: incidents::LOGICIEL, resume: &resume, ou: OU, quoi: &quoi, detail, charge: None, trace: trace.as_deref(), sans_contexte: true };
    if let Err(x) = incidents::noter(racine, &note) {
        eprintln!("Un registre des écarts d'import illisible ne se note pas au journal des incidents : {}", x.phrase.dite_ici());
    }
}

/// Le nom du registre des ecarts connus, tel que l'incident qui le dit illisible le nomme.
const REGISTRE_DES_CONNUS: &str = "journal/ecarts-connus.json";
/// Le nom du registre des rapports notes, de meme.
const REGISTRE_DES_NOTES: &str = "journal/ecarts-import-notes.json";
/// Le nom du registre des paies comparees, de meme.
const REGISTRE_DES_COMPAREES: &str = "journal/ecarts-import.json";

/// LA REVUE DES PAIES IMPORTEES PAS ENCORE COMPAREES (`rapports`), ce que `noter` ecrit : les rapports a noter au journal
/// des incidents, les empreintes des paies qui ne sont plus a comparer (le registre des paies comparees), et les ecarts
/// connus de chaque paie qui s'est comparee (leur registre), aucun si elle n'en constate pas : ils remplacent les siens.
pub struct Revue {
    pub rapports: Vec<Rapport>,
    pub faites: Vec<EmpreinteCourte>,
    pub connus: BTreeMap<EmpreinteCourte, Vec<EcartConnuConstate>>,
}

/// Les rapports des paies importees de la compagnie que le registre `deja` ne dit pas deja comparees, les empreintes des
/// paies qui ne sont plus a comparer : comparees, ou que leurs pieces empechent de comparer (une paie que le calcul a
/// refusee se compare de nouveau la fois suivante), et les ecarts connus constates. UN REGISTRE ILLISIBLE ne dit
/// d'aucune paie qu'elle est deja comparee : toutes se comparent.
fn rapports(ctx: &Contexte, deja: &RegistreLu<BTreeSet<EmpreinteCourte>>, rien_n_attend: droit::contexte::RienNAttend) -> R<Revue> {
    let importes = engagement::importe::tous(&ctx.lu)?;
    let comparee = |e: &EmpreinteCourte| match deja {
        RegistreLu::Lu(s) => s.contains(e),
        RegistreLu::Illisible(_) => false,
    };
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let comparaisons: Vec<Comparaison> = importes.iter().flat_map(|i| engagement::ecarts::comparer(&ctx.lu, ctx.aujourdhui, compagnie, i, &comparee, rien_n_attend)).collect();
    // UNE PAIE COMPAREE AVEC CE QUI N'EST QUE PROPOSE (l'effectif d'une annee que la compagnie n'a pas dit :
    // `Comparaison::effectif_propose`) n'entre pas au registre pour de bon : elle se compare de nouveau tant que la
    // compagnie n'a pas ecrit sa valeur, et ses rapports deja notes ne se notent pas deux fois (leur registre).
    let pour_de_bon = |c: &&Comparaison| !c.a_refaire() && c.effectif_propose.is_empty();
    let faites: Vec<EmpreinteCourte> = comparaisons.iter().filter(pour_de_bon).map(|c| c.empreinte.clone()).collect();
    // LES ECARTS CONNUS D'UNE PAIE sont ceux de sa derniere comparaison, la paie fut-elle comparee avec ce qui n'est que
    // propose : leur registre est a part de celui des paies comparees, et la carte de la paie les montre. Une comparaison
    // qui echoue n'en constate aucun (`comparer` les vide) : elle retire ceux qu'une comparaison d'avant avait notes.
    let connus = comparaisons.iter().map(|c| (c.empreinte.clone(), c.connus.clone())).collect();
    Ok(Revue { rapports: rapports_de(ctx, &comparaisons)?, faites, connus })
}

fn rapports_de(ctx: &Contexte, comparaisons: &[Comparaison]) -> R<Vec<Rapport>> {
    let e = &ctx.entreprise;
    let (idcc, annexe, organisation) =
        (e.idcc.dite().cloned(), e.annexe_convention.dite().copied(), e.organisation_patronale.dite().cloned());
    let propre = Propre { vocabulaire: crate::bulletin_lu::vocabulaire()? };
    // Le logiciel que le lecteur a reconnu au bulletin ; un autre se dit « autre ».
    let logiciel = |c: &Comparaison| LogicielDuRapport(c.logiciel.clone());
    let cas = |c: &Comparaison| Cas {
        mois: c.mois,
        logiciel: None,
        nature: c.nature,
        statut: c.statut,
        cadre: c.cadre,
        taux_atmp: c.taux_atmp,
        notre_taux: None,
        leur_taux: None,
        ecart_relatif: None,
        effectif_propose: c.effectif_propose.clone(),
    };

    let mut ecarts: BTreeMap<(RegroupementDeComparaison, CeQuiDiffere, LogicielDuRapport), (Vec<String>, Vec<Cas>)> = BTreeMap::new();
    let mut refus: BTreeMap<(SorteDeNonComparaison, String), (PhraseMasquee, Vec<Cas>)> = BTreeMap::new();
    let mut seules: BTreeMap<LogicielDuRapport, Vec<String>> = BTreeMap::new();
    for c in comparaisons {
        match &c.ecarts {
            // Une case que la compagnie remplira : elle le voit (« Pour démarrer », la fiche), rien ne part.
            Err(non) if !non.sorte.dite_a_l_editeur() => {}
            Err(non) => {
                // La raison masquee par ses types ; ses montants, en clair, deviennent un mot : deux paies refusees pour
                // la meme raison font un seul rapport.
                let raison = non.raison.phrase.masquee().remplacee(montant(), "<MONTANT>");
                let x = Cas { logiciel: c.logiciel.clone(), taux_atmp: None, ..cas(c) };
                refus.entry((non.sorte, raison.texte().to_string())).or_insert_with(|| (raison, Vec::new())).1.push(x);
            }
            Ok(liste) => {
                for e in liste {
                    // Ce que l'ecart mesure, ecrit dans le rapport.
                    let (notre_taux, leur_taux, ecart_relatif) = match e.mesure {
                        MesureDeLEcart::TauxSalarie { notre, leur } | MesureDeLEcart::TauxEmployeur { notre, leur } => (Some(notre), Some(leur), None),
                        MesureDeLEcart::Base(r) | MesureDeLEcart::MontantSalarie(r) | MesureDeLEcart::MontantEmployeur(r) => (None, None, r),
                        MesureDeLEcart::AbsenteDuBulletin | MesureDeLEcart::AbsenteDuCalcul => (None, None, None),
                    };
                    let x = Cas { notre_taux, leur_taux, ecart_relatif, ..cas(c) };
                    let (libelles, v) = ecarts.entry((e.cotisation.clone(), e.mesure.ce_qui_differe(), logiciel(c))).or_default();
                    for l in &e.libelles {
                        if !libelles.contains(l) {
                            libelles.push(l.clone());
                        }
                    }
                    v.push(x);
                }
            }
        }
        for l in &c.non_rattachees {
            let v = seules.entry(logiciel(c)).or_default();
            if !v.contains(l) {
                v.push(l.clone());
            }
        }
    }
    let mut sortie = Vec::new();
    for ((cotisation, grandeur, logiciel), (libelles, cas)) in ecarts {
        // CE QUE LE RESUME DIT SE LIT EN MOTS (il se montre a l'ecran, `diagnostic-etat`) : les libelles que le bulletin
        // imprime, ou le nom du total ; la cle de la cotisation reste dans le genre et le detail.
        // Les libelles sont un texte de la piece (`Propre`) ; le reste, des mots du logiciel et des valeurs en clair.
        let nommee = match (&cotisation, libelles.is_empty()) {
            (RegroupementDeComparaison::Total(t), _) => PhraseMasquee::mots(t.dit()),
            (_, false) => propre.texte(&libelles.join(" ; ")),
            (RegroupementDeComparaison::Autres, true) => PhraseMasquee::mots("les autres contributions dues par l'employeur"),
            (RegroupementDeComparaison::Convention, true) => PhraseMasquee::mots("les cotisations de la convention collective"),
            (RegroupementDeComparaison::Apec, true) => PhraseMasquee::mots("l'Apec"),
            (RegroupementDeComparaison::Cotisation(_), true) => PhraseMasquee::mots("une cotisation que le bulletin ne nomme pas"),
        };
        let resume = PhraseMasquee::mots("Écart de calcul à l'import : ")
            .puis(nommee)
            .puis(socle::cite!(", {}, bulletin {} ; {} paie(s).", Mot(grandeur.dite()), logiciel, cas.len()).masquee());
        let genre = genre_d_un_ecart(&cotisation, grandeur, &logiciel);
        let detail = Detail::Ecart {
            cotisation,
            libelles: propre.textes(&libelles),
            grandeur: grandeur.code(),
            logiciel,
            idcc: idcc.clone(),
            annexe,
            organisation_patronale: propre.organisation(organisation.as_ref()),
            cas,
        };
        sortie.push(Rapport { genre, resume, detail });
    }
    for ((sorte, _), (raison, cas)) in refus {
        let resume = PhraseMasquee::mots("Paie importée non comparée : ").puis(raison.clone()).puis(socle::cite!(" ; {} paie(s).", cas.len()).masquee());
        let genre = format!("non comparée · {}", sorte.code());
        let detail = Detail::NonComparee { sorte, raison, idcc: idcc.clone(), annexe, cas };
        sortie.push(Rapport { genre, resume, detail });
    }
    for (logiciel, libelles) in seules {
        let resume = socle::cite!("Lignes de cotisation non comparées (bulletin {}) : la table de lecture ne les rattache à aucune cotisation : ", logiciel)
            .masquee()
            .puis(propre.texte(&libelles.join(" ; ")))
            .puis_mots(".");
        let genre = format!("cotisation non rattachée · {}", logiciel);
        let detail = Detail::NonRattachees { logiciel, libelles: propre.textes(&libelles), idcc: idcc.clone() };
        sortie.push(Rapport { genre, resume, detail });
    }
    Ok(sortie)
}

/// LE GENRE D'UN ECART, sa cause et rien de son cas : la cotisation (du bareme, ou le regroupement que le modele du
/// bulletin imprime), ce qui differe, le logiciel reconnu (une cle de la table de lecture, ou « autre »).
fn genre_d_un_ecart(cotisation: &RegroupementDeComparaison, grandeur: CeQuiDiffere, logiciel: &LogicielDuRapport) -> String {
    format!("{} · {} · {}", cotisation, grandeur.code(), logiciel)
}

/// A la fin d'un import : les rapports notes, puis l'envoi ordinaire. Ne dit rien a l'ecran : rend le nombre de rapports
/// notes.
pub fn rapporter(ctx: &Contexte, rien_n_attend: droit::contexte::RienNAttend) -> R<usize> {
    let notes = noter(ctx, rien_n_attend)?;
    if notes > 0 {
        incidents::envoyer(&ctx.racine);
    }
    Ok(notes)
}

/// Les paies importees pas encore comparees se comparent, leurs rapports se notent au journal des incidents (sauf ceux
/// qui y sont deja), et le registre retient celles qui ne sont plus a comparer. A l'ouverture de la compagnie comme a
/// la fin d'un import : une paie qu'une configuration incomplete empechait de calculer (l'effectif de l'entreprise...)
/// se compare des que la compagnie est complete. Rend le nombre de rapports notes ; un incident qui ne s'ecrit pas ne se
/// compte pas.
pub fn noter(ctx: &Contexte, rien_n_attend: droit::contexte::RienNAttend) -> R<usize> {
    let racine = &ctx.racine;
    if engagement::importe::tous(&ctx.lu)?.is_empty() {
        return Ok(0);
    }
    // LES TROIS REGISTRES, lus une fois : un registre illisible (`RegistreLu::Illisible`) ne ferme rien, ne se reecrit
    // pas, et un incident le dit, une fois par ouverture.
    let comparees = RegistreLu::de(comparees(racine)).dit_a_l_editeur(racine, REGISTRE_DES_COMPAREES);
    let signees = RegistreLu::de(signatures_notees(racine)).dit_a_l_editeur(racine, REGISTRE_DES_NOTES);
    let connus_notes = ecarts_connus_lus(racine).dit_a_l_editeur(racine, REGISTRE_DES_CONNUS);
    let Revue { rapports, mut faites, connus } = rapports(ctx, &comparees, rien_n_attend)?;
    // Les signatures des rapports notes ici. UN REGISTRE DES RAPPORTS NOTES ILLISIBLE ne dit d'aucun rapport qu'il est
    // deja note : tous se notent (le journal des incidents compte ses doublons).
    let mut neuves: BTreeSet<EmpreinteCourte> = BTreeSet::new();
    let mut notes = 0;
    for r in rapports {
        // CE QUI RECONNAIT UN RAPPORT DEJA NOTE : la signature de ce qu'il dit en entier (son resume et son detail), que
        // le registre des rapports notes garde ; le genre ne dit que la cause, pour que le serveur regroupe sous un meme
        // ticket tous les rapports d'une cause, d'une compagnie a l'autre.
        let signature = Empreinte::des_octets(format!("{}|{}", r.resume.texte(), socle::ecriture::json_en_ligne(&r.detail)).as_bytes()).courte();
        let deja_notee = match &signees {
            RegistreLu::Lu(s) => s.contains(&signature),
            RegistreLu::Illisible(_) => false,
        };
        if deja_notee || neuves.contains(&signature) {
            continue;
        }
        let detail = DetailSigne { signature: signature.clone(), detail: &r.detail };
        let note = incidents::Note { nature: incidents::LOGICIEL, resume: &r.resume, ou: OU, quoi: &r.genre, detail: DetailMasque::de(&detail), charge: None, trace: None, sans_contexte: true };
        match incidents::noter(racine, &note) {
            Ok(Some(_)) => {
                notes += 1;
                neuves.insert(signature);
            }
            Ok(None) => {}
            Err(e) => eprintln!("Un écart d'import ne se note pas au journal des incidents : {}", e.phrase.dite_ici()),
        }
    }
    if let (RegistreLu::Lu(mut s), false) = (signees, neuves.is_empty()) {
        s.extend(neuves);
        socle::ecriture::ecrire_json(&registre_des_notes(racine), &s, 0)?;
    }
    // Les ecarts connus de chaque paie comparee remplacent les siens, avant le registre qui dit leurs paies comparees :
    // une paie comparee pour de bon ne se compare plus, ils se gardent. Leur registre illisible : les paies qui en ont
    // constate restent a comparer.
    match connus_notes {
        RegistreLu::Lu(notes_connus) => {
            let mut neuf = notes_connus.clone();
            for (paie, siens) in connus {
                match siens.is_empty() {
                    true => neuf.remove(&paie),
                    false => neuf.insert(paie, siens),
                };
            }
            if neuf != notes_connus {
                socle::ecriture::ecrire_json(&registre_des_connus(racine), &neuf, 2)?;
            }
        }
        RegistreLu::Illisible(_) => faites.retain(|f| connus.get(f).is_none_or(|siens| siens.is_empty())),
    }
    if let (RegistreLu::Lu(mut toutes), false) = (comparees, faites.is_empty()) {
        toutes.extend(faites);
        socle::ecriture::ecrire_json(&registre(racine), &toutes, 0)?;
    }
    Ok(notes)
}

