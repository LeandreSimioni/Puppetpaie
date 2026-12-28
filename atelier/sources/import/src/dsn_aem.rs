//! Lire ce que l'ancien logiciel a depose (DSN et AEM), pour ne pas le ressaisir.
//!
//! Ce module LIT et rend des donnees: il n'ecrit rien. Chaque DSN se lit une fois, en sa forme
//! (`declarations::dsn_lue::DsnLue`) ; les AEM par positions fixes (1000 caracteres, latin-1). La fiche qu'une DSN
//! remplit n'est ecrite qu'a la fin (`EntrepriseDeclaree`, `SalarieDeclare::fiche`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use serde::Serialize;

use declarations::dsn_lue::{Adhesion, ContratDeclare, DsnLue, EmploiDeclare, EntrepriseDeclaree, IndividuDeclare, PaieDuContrat};
use declarations::ntt::IdentifiantDIndividu;
use droit::fiche::{ChampsEntreprise, ChampsSalarie, FauteDeCase, Nir, NumeroObjetSpectacle};
use crate::reponse::Sort;
use socle::date::Jour;
use socle::echec::Echec;
use socle::fichiers::NomDeFichier;
use socle::grandeurs::{Cachets, Heures, Jours};
use socle::mois::{Graphie, Mois};
use socle::piece::format::Aaaammjj;
use socle::piece::Zone;
use socle::texte::{blanc, lignes_du_texte, texte_latin1};

// ------------------------------------------------------------------ toutes les DSN d'un dossier

/// QUI LES DSN DECLARENT, D'UNE DSN A L'AUTRE (`lire_dsn`) : un individu par son identifiant (`IdentifiantDIndividu` :
/// son NIR, a defaut son NTT, « En l'absence de NIR ou de NIA, il est obligatoire de remplir la rubrique »,
/// `norme-dsn/texte/bloc-S21.G00.30.txt` l. 348-354) ; sans l'un ni l'autre (un NIR que la DSN ecrit hors de sa forme,
/// et pas de NTT), il reste a part, a sa place : sa DSN (son rang parmi celles lues) et son rang dans elle. Deux
/// individus sans identifiant ne se fondent jamais : deux pieces justes ne s'effacent pas l'une l'autre.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IndividuDesDsn {
    Identifie(IdentifiantDIndividu),
    APart { dsn: usize, rang: usize },
}

impl IndividuDesDsn {
    /// L'individu de rang `rang` dans `info`, la DSN de rang `dsn` parmi celles lues.
    fn de(info: &DsnLue, dsn: usize, rang: usize) -> IndividuDesDsn {
        match info.individus.get(rang).and_then(|i| i.identite.identifiant()) {
            Some(id) => IndividuDesDsn::Identifie(id),
            None => IndividuDesDsn::APart { dsn, rang },
        }
    }

    /// Celui que les DSN declarent sous ce NIR.
    pub fn du_nir(nir: Nir) -> IndividuDesDsn {
        IndividuDesDsn::Identifie(IdentifiantDIndividu::Nir(nir))
    }

    /// Son NIR ; aucun pour un individu que les DSN declarent sans lui.
    pub fn nir(&self) -> Option<&Nir> {
        match self {
            IndividuDesDsn::Identifie(IdentifiantDIndividu::Nir(n)) => Some(n),
            _ => None,
        }
    }
}

/// Ce qu'une DSN dit d'un salarie.
pub struct SalarieDeclare {
    /// Qui il est d'une DSN a l'autre.
    pub qui: IndividuDesDsn,
    /// Son identite : aucun NIR pour un individu que la DSN declare sans lui.
    pub individu: IndividuDeclare,
    /// L'emploi de son dernier contrat de la DSN ; rien quand la DSN ne lui declare aucun contrat.
    pub emploi: Option<EmploiDeclare>,
    pub mois: Mois,
    pub initiales: String,
    pub premier_contrat: Option<Jour>,
    /// La derniere fois que les DSN le portent : le mois de la derniere qui le declare, et la fin de ses contrats quand
    /// une DSN la dit (S21.G00.62.001, a defaut .40.010).
    pub derniere_piece: crate::derniere_piece::DernierePiece,
}

impl SalarieDeclare {
    /// La fiche salarie que la DSN remplit : son identite, puis son emploi ; et la faute de chaque case que la DSN porte
    /// hors de son type (la case reste vide).
    pub fn fiche(&self) -> socle::echec::R<(ChampsSalarie, Vec<FauteDeCase>)> {
        #[derive(Serialize)]
        struct Fiche<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            nom: Option<&'a String>,
            #[serde(skip_serializing_if = "Option::is_none")]
            prenom: Option<&'a String>,
            #[serde(skip_serializing_if = "Option::is_none")]
            date_naissance: Option<&'a declarations::identite::NaissanceDeclaree>,
            #[serde(flatten)]
            individu: &'a IndividuDeclare,
            #[serde(flatten)]
            emploi: &'a Option<EmploiDeclare>,
        }
        let identite = &self.individu.identite;
        crate::proposee::de(&Fiche { nom: identite.nom.as_ref(), prenom: identite.prenoms.as_ref(), date_naissance: identite.naissance.as_ref(), individu: &self.individu, emploi: &self.emploi })
    }
}

/// La fiche Employeur que la DSN remplit (`champs-base.json`), telle que les fiches la lisent, et la faute de chaque case
/// qu'elle porte hors de son type.
pub fn fiche_entreprise(e: &EntrepriseDeclaree) -> socle::echec::R<(ChampsEntreprise, Vec<FauteDeCase>)> {
    crate::proposee::de(e)
}

/// Un numero d'objet spectacle, vu dans une DSN ou dans une AEM.
pub struct ObjetDeclare {
    pub numero: droit::fiche::NumeroObjetSpectacle,
    pub premier_mois: Mois,
    pub dernier_mois: Mois,
    pub contrats: usize,
    /// La piece qui le declare.
    pub source: crate::reponse::Source,
}

/// UN CONTRAT QU'UN VERSEMENT DE LA DSN PAIE, avec ce que la DSN lui attribue (`PaieDuContrat` : son brut, son salaire
/// habituel et ses bases par son numero ; ses nets et son prelevement seulement si un versement ne paie que lui) et le
/// contrat que la DSN declare sous ce numero. Ce qu'elle n'attribue a aucun contrat, ce sont les bulletins qui l'apportent.
#[derive(Clone, Debug)]
pub struct PaieDeclaree {
    pub paie: PaieDuContrat,
    pub contrat: Option<ContratDeclare>,
    pub depot: Option<Jour>,
    pub fichier: Option<NomDeFichier>,
    /// L'etablissement que la DSN declare (S21.G00.11.001 : une DSN par etablissement), dont elle declare la paie.
    pub etablissement: Option<droit::fiche::Nic>,
}

/// Les listes gardent l'ordre ou les cles sont apparues.
pub struct LectureDsn {
    pub fichiers: usize,
    pub salaries: Vec<SalarieDeclare>,
    pub objets: Vec<ObjetDeclare>,
    pub entreprise: EntrepriseDeclaree,
    pub licences: Vec<(Mois, String)>,
    /// Le premier et le dernier mois declares ; aucun sans DSN.
    pub premier_mois: Option<Mois>,
    pub dernier_mois: Option<Mois>,
    /// Les DSN qui ne disent pas leur mois, par leur nom.
    pub illisibles: Vec<NomDeFichier>,
    /// Les etablissements declares (S21.G00.11.001), et le NIC du siege (S21.G00.06.002), d'une DSN a l'autre.
    pub etablissements: BTreeSet<droit::fiche::Nic>,
    pub nics_siege: BTreeSet<droit::fiche::Nic>,
    /// Par (mois, individu, numero du contrat).
    pub paies: BTreeMap<(Mois, IndividuDesDsn, engagement::numeros::NumeroContrat), PaieDeclaree>,
    /// Le code risque et le taux AT/MP que les contrats declarent (S21.G00.40.040, .043), par annee : ceux de la derniere DSN
    /// de l'annee (son mois, le code, le taux ; aucun taux pour 999ZZ), quand tous ses contrats disent le meme.
    pub atmp: BTreeMap<socle::mois::Annee, (Mois, droit::bareme::CodeRisqueAt, Option<socle::grandeurs::Taux>)>,
    /// Les adhesions prevoyance de la derniere DSN qui en declare.
    pub adhesions: Vec<Adhesion>,
    /// Les conventions collectives que chaque DSN declare, dans l'ordre des mois (`conventions_divergentes`).
    pub(crate) conventions: Vec<ConventionsDuMois>,
}

/// LES CONVENTIONS COLLECTIVES QU'UNE DSN DECLARE : celle de l'etablissement (S21.G00.11.022 ; a defaut, celle du premier
/// contrat : `declarations::dsn_lue`, `EntrepriseDeclaree`), et celles de ses contrats (S21.G00.40.017). Les deux
/// rubriques sont obligatoires en mensuelle (`norme-dsn/texte/tableaux-des-usages.txt`).
#[derive(Clone, Debug)]
pub(crate) struct ConventionsDuMois {
    pub(crate) mois: Mois,
    pub(crate) etablissement: Option<droit::fiche::Idcc>,
    pub(crate) contrats: BTreeSet<droit::fiche::Idcc>,
}

impl LectureDsn {
    /// Aucune DSN lue : le dossier n'en a pas.
    pub fn aucune() -> LectureDsn {
        LectureDsn {
            fichiers: 0,
            salaries: Vec::new(),
            objets: Vec::new(),
            entreprise: EntrepriseDeclaree::default(),
            licences: Vec::new(),
            premier_mois: None,
            dernier_mois: None,
            illisibles: Vec::new(),
            etablissements: BTreeSet::new(),
            nics_siege: BTreeSet::new(),
            paies: BTreeMap::new(),
            atmp: BTreeMap::new(),
            adhesions: Vec::new(),
            conventions: Vec::new(),
        }
    }

    /// La paie que les DSN declarent pour le mois `mois`, le contrat `numero` de l'individu du NIR `nir`.
    pub fn paie_de(&self, mois: Mois, nir: &Nir, numero: &engagement::numeros::NumeroContrat) -> Option<&PaieDeclaree> {
        self.paies.get(&(mois, IndividuDesDsn::du_nir(nir.clone()), numero.clone()))
    }

    /// LES CONVENTIONS QUI DIVERGENT, dites : des contrats d'une meme DSN qui declarent d'autres conventions que
    /// l'etablissement ou entre eux, une convention de l'etablissement qui change d'une DSN a l'autre. La fiche
    /// Employeur n'en porte qu'une, celle de la DSN la plus recente (`EntrepriseDeclaree::suivre`) : l'ecart se dit, rien
    /// ne se choisit en silence -- une convention etendue oblige tout employeur de son champ (C. trav. L2261-15,
    /// `atelier/reference/sources/conventions-champ-d-application/LISEZ-MOI.md`).
    pub fn conventions_divergentes(&self) -> Vec<String> {
        let mut out = Vec::new();
        for c in &self.conventions {
            let autres: Vec<&str> = c.contrats.iter().map(|i| &**i).filter(|x| Some(*x) != c.etablissement.as_deref()).collect();
            if autres.is_empty() {
                continue;
            }
            let etablissement: String = c.etablissement.iter().map(|e| format!("l'établissement relève de la convention {} (S21.G00.11.022), ", e)).collect();
            out.push(format!(
                "la DSN {} déclare plusieurs conventions collectives : {}des contrats de la convention {} (S21.G00.40.017) ; la fiche Employeur n'en porte qu'une, à vérifier",
                socle::texte::de(&c.mois.libelle(Graphie::Accentuee)),
                etablissement,
                autres.join(", ")
            ));
        }
        let mut avant: Option<(&str, Mois)> = None;
        for c in &self.conventions {
            let Some(i) = c.etablissement.as_deref() else { continue };
            if let Some((a, m)) = avant.filter(|(a, _)| *a != i) {
                out.push(format!(
                    "la convention collective déclarée change d'une DSN à l'autre : {} dans la DSN {}, {} dans celle {} ; la fiche Employeur prend la plus récente, à vérifier",
                    a,
                    socle::texte::de(&m.libelle(Graphie::Accentuee)),
                    i,
                    socle::texte::de(&c.mois.libelle(Graphie::Accentuee))
                ));
            }
            avant = Some((i, c.mois));
        }
        out
    }
}

/// Les noms du dossier, tries. Un dossier ou une entree qui ne se lisent pas se refusent.
fn noms_tries(dossier: &Path) -> Result<Vec<String>, Echec> {
    let disque = |e: std::io::Error| socle::echec::du_disque(dossier, &e).reclasser(socle::echec::Classe::Disque);
    let mut v: Vec<String> = Vec::new();
    for e in std::fs::read_dir(dossier).map_err(disque)? {
        v.push(e.map_err(disque)?.file_name().to_string_lossy().into_owned());
    }
    v.sort();
    Ok(v)
}

/// Toutes les DSN d'un dossier, la plus recente faisant foi par salarie, chacune lue au mieux
/// (`declarations::dsn_lue::lire` : une valeur qui ne se lit pas laisse sa case vide).
pub fn lire_dsn(dossier: &Path) -> Result<LectureDsn, Echec> {
    let mut out = LectureDsn::aucune();
    let mut lues: Vec<(Mois, DsnLue)> = Vec::new();
    for f in declarations::dsn_lue::fichiers(dossier)? {
        // Une DSN sans mois principal (S20.G00.05.005) ne dit pas quel mois elle declare : elle est ignoree, en le disant.
        match declarations::dsn_lue::lire_une_dsn(&f)?.and_then(|i| Some((i.mois?, i))) {
            Some(lue) => lues.push(lue),
            _ => out.illisibles.push(NomDeFichier::du(&f)?),
        }
    }
    // Par mois declare, puis par date de depot : un annule-et-remplace depose apres l'original fait foi.
    lues.sort_by(|(ma, a), (mb, b)| (ma, a.depot, &a.fichier).cmp(&(mb, b.depot, &b.fichier)));
    out.fichiers = lues.len();
    (out.premier_mois, out.dernier_mois) = (lues.first().map(|p| p.0), lues.last().map(|d| d.0));
    let mut index_salaries: HashMap<IndividuDesDsn, usize> = HashMap::new();
    let mut index_objets: HashMap<droit::fiche::NumeroObjetSpectacle, usize> = HashMap::new();
    // La fin de chaque contrat (son salarie, son numero, son debut), telle que la plus recente DSN qui le declare la dit.
    let mut fins: BTreeMap<(IndividuDesDsn, Option<engagement::numeros::NumeroContrat>, Jour), Option<Jour>> = BTreeMap::new();
    for (dsn, &(mois, ref info)) in lues.iter().enumerate() {
        out.etablissements.extend(info.etablissements.iter().cloned());
        out.nics_siege.extend(info.nic_siege.clone());
        out.entreprise.suivre(&info.entreprise);
        out.conventions.push(ConventionsDuMois {
            mois,
            etablissement: info.entreprise.idcc.clone(),
            contrats: info.contrats.iter().filter_map(|c| c.idcc.clone()).collect(),
        });
        if let Some(l) = &info.entreprise.licence {
            if out.licences.last().is_none_or(|x| x.1 != *l) {
                out.licences.push((mois, l.clone()));
            }
        }
        // Le code risque de la DSN : un seul pour tous ses contrats, sinon rien (on ne choisit pas). Un code ou un taux
        // qui ne se lit pas (`dsn_lue::NonLue`) ne dit pas « sans taux » : la DSN ne dit rien de l'AT/MP, et
        // « Pour démarrer » le demande.
        let risques: BTreeSet<(droit::bareme::CodeRisqueAt, Option<socle::grandeurs::Taux>)> =
            info.contrats.iter().filter_map(|c| c.code_risque.clone().map(|r| (r, c.taux_at))).collect();
        let atmp_non_lu = info.non_lues.iter().any(|n| {
            matches!(n, declarations::dsn_lue::NonLue::Valeur { rubrique, .. } if *rubrique == droit::rubrique!("S21.G00.40.040") || *rubrique == droit::rubrique!("S21.G00.40.043"))
        });
        if risques.len() == 1 && !atmp_non_lu {
            if let Some((code, taux)) = risques.into_iter().next() {
                out.atmp.insert(mois.annee(), (mois, code, taux));
            }
        }
        if !info.adhesions.is_empty() {
            out.adhesions = info.adhesions.clone();
        }
        // Le dernier contrat de chaque individu de la DSN, par son rang.
        let mut dernier_contrat: HashMap<usize, &ContratDeclare> = HashMap::new();
        for c in &info.contrats {
            dernier_contrat.insert(c.individu, c);
            // La fin d'un contrat qu'une DSN a dite reste dite : une DSN suivante qui le redeclare sans sa fin (un rappel
            // apres la rupture) ne le fait pas courir de nouveau.
            let fin = c.fin_declaree.or(c.periode.fin());
            let dite = fins.entry((IndividuDesDsn::de(info, dsn, c.individu), c.numero.clone(), c.periode.debut())).or_insert(fin);
            if fin.is_some() {
                *dite = fin;
            }
            if let Some(objet) = &c.objet {
                let i = *index_objets.entry(objet.clone()).or_insert_with(|| {
                    out.objets.push(ObjetDeclare {
                        numero: objet.clone(),
                        premier_mois: mois,
                        dernier_mois: mois,
                        contrats: 0,
                        source: crate::reponse::Source::Dsn,
                    });
                    out.objets.len() - 1
                });
                out.objets[i].dernier_mois = mois;
                out.objets[i].contrats += 1;
            }
        }
        for paie in info.paies() {
            let contrat = info.contrats_de(paie.individu).filter(|x| x.numero.as_ref() == Some(&paie.numero)).last().cloned();
            let cle = (mois, IndividuDesDsn::de(info, dsn, paie.individu), paie.numero.clone());
            out.paies.insert(cle, PaieDeclaree { paie, contrat, depot: info.depot, fichier: info.fichier.clone(), etablissement: info.etablissement().cloned() });
        }
        for (rang, ind) in info.individus.iter().enumerate() {
            let qui = IndividuDesDsn::de(info, dsn, rang);
            let c = dernier_contrat.get(&rang).copied();
            // Les initiales du numero de son dernier contrat (avant le premier point) ; aucune sans numero.
            let initiales: String =
                c.and_then(|c| c.numero.as_ref()).map(engagement::numeros::NumeroContrat::as_str).and_then(|n| n.split('.').next()).into_iter().flat_map(str::chars).filter(|ch| ch.is_alphabetic()).take(2).collect();
            let avant = index_salaries.get(&qui).and_then(|&i| out.salaries[i].premier_contrat);
            let premier = info.contrats_de(rang).map(|x| x.periode.debut()).chain(avant).min();
            let decl = SalarieDeclare {
                qui: qui.clone(),
                individu: ind.clone(),
                emploi: c.map(|c| c.emploi.du_salarie()).transpose()?,
                mois,
                initiales,
                premier_contrat: premier,
                derniere_piece: crate::derniere_piece::DernierePiece::Aucune,
            };
            match index_salaries.get(&qui) {
                Some(&i) => out.salaries[i] = decl,
                None => {
                    out.salaries.push(decl);
                    index_salaries.insert(qui, out.salaries.len() - 1);
                }
            }
        }
    }
    for ((qui, _, _), fin) in fins {
        if let Some(&i) = index_salaries.get(&qui) {
            if let Some(f) = fin {
                out.salaries[i].derniere_piece.contrat(f);
            }
        }
    }
    // Le mois de la derniere DSN qui declare le salarie le date aussi : elle le paie, quelle que soit la fin de ses contrats.
    for s in out.salaries.iter_mut() {
        s.derniere_piece.porte(s.mois);
    }
    Ok(out)
}

// ------------------------------------------------------------------ les AEM

/// Nom -> (debut, fin), en caracteres.
/// `ligne[a:b]` : une ligne plus courte rend ce qu'elle a.
fn tranche(ligne: &[char], a: usize, b: usize) -> String {
    ligne.iter().skip(a).take(b.saturating_sub(a)).collect()
}

fn champ(ligne: &[char], a: usize, b: usize) -> String {
    ligne[a..b].iter().collect()
}

/// Un enregistrement AEM, un contrat tel qu'il a ete atteste.
pub struct ContratAtteste {
    pub nir: Nir,
    /// Ses dates (zones 618..626 et 627..635).
    pub periode: socle::date::Periode,
    /// Le numero d'objet de la zone 638..650 : a blanc ou hors de sa forme, aucun (`NumeroObjetSpectacle::d_une_piece` ; hors
    /// de sa forme, sa faute est une anomalie de la lecture, `lire_aem`).
    pub numero_objet: Option<NumeroObjetSpectacle>,
    pub(crate) heures: Heures,
    /// Les cachets, et les cachets « groupes » (la case que le gabarit garde a 00).
    pub(crate) cachets: Cachets,
    pub(crate) jours: Jours,
    /// Le brut en euros, deux décimales.
    pub(crate) brut: socle::grandeurs::Montant,
    /// Le numero de l'attestation (zone 36..42), et sa date de signature (858..866, AAAA-MM-JJ si c'en est une).
    pub(crate) numero_attestation: String,
    pub(crate) date_attestation: Option<socle::date::Jour>,
    pub fichier: NomDeFichier,
}

/// Le contrat atteste, tel qu'un engagement importe le porte (`salarie` : la cle de sa fiche, `None` tant qu'elle
/// n'existe pas).
pub fn ligne_du_contrat(c: &ContratAtteste, salarie: Option<droit::contexte::IdSalarie>) -> engagement::importe::ContratLu {
    use engagement::importe::{Attestation, ContratAtteste as Atteste, ContratLu};
    let plein = |s: &str| Some(s.to_string()).filter(|s| !s.trim().is_empty());
    // L'AEM est l'attestation des annexes 8 et 10, celle d'un contrat d'usage du spectacle (Unédic, circulaire 2018-04,
    // `atelier/reference/sources/unedic-circulaire-2018-04-annexes-8-10.txt`).
    let mut a = Atteste::vide(Attestation::Aem, Some(droit::natures::NatureDeContrat::CdduSpectacle));
    a.numero_objet.clone_from(&c.numero_objet);
    (a.heures, a.cachets, a.jours) = (Some(c.heures), Some(c.cachets), Some(c.jours));
    a.brut = Some(c.brut);
    a.numero_attestation = plein(&c.numero_attestation);
    a.atteste_le = c.date_attestation;
    a.fichier = Some(c.fichier.clone());
    ContratLu { salarie, periode: Some(c.periode.into()), numero: None, contrat: a }
}

/// CE QUE LE LECTEUR DES AEM DIT D'UN FICHIER du dossier lu : son nom, et pourquoi (un enregistrement illisible, et ce
/// qui ne s'y lit pas ; une case laissee vide). Ecrite, « fichier : phrase ».
#[derive(Debug, Clone)]
pub struct NoteDUneAem {
    pub fichier: String,
    pub pourquoi: PourquoiUneAem,
}

/// CE QUI NE SE LIT PAS DANS UNE AEM DEPOSEE : le fichier lui-meme (ce que le disque en dit) ; dans un enregistrement,
/// le numero de securite sociale, une date du contrat, un contrat qui finit avant son debut, la date de l'attestation,
/// ses heures, ses cachets ou ses jours (l'enregistrement est ignore) ; ou le numero d'objet, hors de sa forme (la case
/// reste vide, le contrat se reprend sans lui : ce que la faute dit).
#[derive(Debug, Clone)]
pub enum PourquoiUneAem {
    Fichier(String),
    Nir,
    Dates,
    FinAvantDebut,
    DateDAttestation,
    Compteurs,
    NumeroObjet(String),
}

impl std::fmt::Display for NoteDUneAem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let phrase = match &self.pourquoi {
            PourquoiUneAem::Fichier(e) => e.clone(),
            PourquoiUneAem::Nir => "un enregistrement illisible (son NIR)".to_string(),
            PourquoiUneAem::Dates => "un enregistrement illisible (ses dates)".to_string(),
            PourquoiUneAem::FinAvantDebut => "un enregistrement illisible (sa fin avant son début)".to_string(),
            PourquoiUneAem::DateDAttestation => "un enregistrement illisible (sa date d'attestation)".to_string(),
            PourquoiUneAem::Compteurs => "un enregistrement illisible (ses heures, cachets ou jours)".to_string(),
            PourquoiUneAem::NumeroObjet(faute) => format!("{} ; le contrat se reprend sans lui.", faute),
        };
        write!(f, "{} : {}", self.fichier, phrase)
    }
}

/// Tous les contrats attestes d'un dossier AEM_EDI, dedoublonnes, les fichiers ou enregistrements illisibles (ignores),
/// et les fautes des cases laissees vides d'un enregistrement repris (un numero d'objet hors de sa forme), chacun sous
/// son fichier. Un `CalculImpossible` (un brut qui n'est pas un nombre) n'est pas rattrape.
pub fn lire_aem(dossier: &Path) -> Result<(Vec<ContratAtteste>, Vec<NoteDUneAem>, Vec<NoteDUneAem>), socle::echec::Echec> {
    use socle::grandeurs::ecrit::sans_zero::dit;
    use socle::grandeurs::lu::texte_entier;
    let mut vus: Vec<(Vec<String>, ContratAtteste)> = Vec::new();
    let mut connus: std::collections::HashSet<Vec<String>> = std::collections::HashSet::new();
    let mut illisibles = Vec::new();
    let mut fautes = Vec::new();
    // `glob.glob(".../*.txt")` : pas de fichier cache, ordre des chaines.
    let noms: Vec<String> = noms_tries(dossier)?.into_iter().filter(|n| !n.starts_with('.') && n.ends_with(".txt")).collect();
    for nom in noms {
        let f = dossier.join(&nom);
        let octets = match disque::fichiers::octets(&f) {
            Ok(o) => o,
            Err(e) => {
                illisibles.push(NoteDUneAem { fichier: nom.clone(), pourquoi: PourquoiUneAem::Fichier(e.to_string()) });
                continue;
            }
        };
        for ligne in lignes_du_texte(&texte_latin1(&octets)) {
            let l: Vec<char> = ligne.chars().collect();
            if l.len() < 700 {
                continue;
            }
            let illisible = |illisibles: &mut Vec<NoteDUneAem>, pourquoi: PourquoiUneAem| illisibles.push(NoteDUneAem { fichier: nom.clone(), pourquoi });
            let nir_ecrit: String = champ(&l, 375, 390).chars().take(13).collect();
            let Ok(nir) = Nir::lire(&nir_ecrit) else {
                illisible(&mut illisibles, PourquoiUneAem::Nir);
                continue;
            };
            let (Some(debut), Some(fin)) =
                (Zone::lue(&champ(&l, 618, 626), Aaaammjj).valeur(), Zone::lue(&champ(&l, 627, 635), Aaaammjj).valeur())
            else {
                illisible(&mut illisibles, PourquoiUneAem::Dates);
                continue;
            };
            // Un contrat qui finirait avant son debut ne se lit pas.
            let Ok(periode) = socle::date::Periode::du_au(debut, fin) else {
                illisible(&mut illisibles, PourquoiUneAem::FinAvantDebut);
                continue;
            };
            // La signature de l'attestation (`AAAAMMJJ`), quand l'AEM en porte une.
            let signee = tranche(&l, 858, 866);
            let date_attestation = match Zone::lue(&signee, Aaaammjj).valeur() {
                Some(j) => Some(j),
                None if signee.trim().is_empty() => None,
                None => {
                    illisible(&mut illisibles, PourquoiUneAem::DateDAttestation);
                    continue;
                }
            };
            let objet_ecrit = champ(&l, 638, 650).trim_matches(blanc).to_string();
            // Hors de sa forme, la case reste vide sans refuser l'enregistrement (#439), et sa faute est une anomalie de
            // l'import.
            let numero_objet = match NumeroObjetSpectacle::d_une_piece(&objet_ecrit) {
                Ok(n) => n,
                Err(e) => {
                    fautes.push(NoteDUneAem { fichier: nom.clone(), pourquoi: PourquoiUneAem::NumeroObjet(e.phrase) });
                    None
                }
            };
            // Les positions 650-659 de l'AEM, des entiers, en leurs grandeurs : leur porte.
            let zone = |a: usize, b: usize| champ(&l, a, b);
            let (heures, c1, c2, jours) = (
                texte_entier::<Heures>(&zone(650, 653)),
                texte_entier::<Cachets>(&zone(653, 655)),
                texte_entier::<Cachets>(&zone(655, 657)),
                texte_entier::<Jours>(&zone(657, 659)),
            );
            let (Some(heures), Some(c1), Some(c2), Some(jours)) = (heures, c1, c2, jours) else {
                illisible(&mut illisibles, PourquoiUneAem::Compteurs);
                continue;
            };
            let brut_texte = champ(&l, 659, 668);
            // La zone ecrit le brut en centimes, un entier : il se lit en euros a sa porte.
            let Some(brut) = socle::grandeurs::lu::en_centimes(&brut_texte) else {
                return Err(socle::echec::Echec { classe: Some(socle::echec::Classe::CalculImpossible), phrase: socle::forme::illisible(&brut_texte), a_part: None, selon: None });
            };
            let cle = vec![
                nir_ecrit,
                debut.iso(),
                fin.iso(),
                objet_ecrit,
                dit(heures),
                dit(c1 + c2),
                dit(jours),
                socle::grandeurs::ecrit::norme::montant(brut),
            ];
            if connus.insert(cle.clone()) {
                vus.push((cle, ContratAtteste {
                    nir,
                    periode,
                    numero_objet,
                    heures,
                    cachets: c1 + c2,
                    jours,
                    brut,
                    numero_attestation: tranche(&l, 36, 42).trim_matches(blanc).to_string(),
                    date_attestation,
                    fichier: NomDeFichier::lire(&nom)?,
                }));
            }
        }
    }
    let mut contrats: Vec<ContratAtteste> = vus.into_iter().map(|(_, c)| c).collect();
    contrats.sort_by(|a, b| (a.periode, &a.nir).cmp(&(b.periode, &b.nir)));
    Ok((contrats, illisibles, fautes))
}

// ------------------------------------------------------------------ l'entreprise de chaque piece

/// Ou l'AEM porte le Siret de l'employeur : `ligne[50:64]`, 14 chiffres. `CHAMPS` ne
/// nomme pas cette zone (elle est figee dans le gabarit, comme tout ce que l'AEM ne change pas d'un contrat a
/// l'autre) : elle a ete relevee sur 190 enregistrements AEM produits par CoolPaie de 2021 a 2026, ou le Siret de la
/// fiche de la compagnie se lit a cette place dans tous. Un Siret ne se tient pour lu que s'il a ses 14 chiffres et sa
/// cle de Luhn ; sinon l'AEM passe, avec un avertissement nomme (`AEM_SANS_SIRET`) -- on ne refuse pas au hasard.
pub(crate) const AEM_SIRET: (usize, usize) = (50, 64);

/// LES SIREN QU'UNE PIECE (DSN, AEM) PORTE, pour trier ce qui est de la compagnie (`siren_de_reference`), chacun avec ce
/// qu'elle dit de cet employeur (`declarations::identite::EmployeurLu` : sa raison sociale, son SIRET, quand elle les
/// declare), pour le nommer quand la compagnie dit laquelle elle est.
#[derive(Clone)]
pub struct Employeur {
    /// Les Siren qu'elle porte (un, d'ordinaire ; une AEM en porte un par enregistrement), et ce qu'elle en dit.
    pub sirens: BTreeMap<droit::fiche::Siren, declarations::identite::EmployeurLu>,
    /// Les enregistrements (AEM) ou l'identifiant de l'employeur ne se lit pas.
    pub(crate) illisibles: usize,
}

/// Une DSN : le Siren de l'ENTREPRISE (`S21.G00.06.001`), pas celui de l'emetteur (`S10.G00.01.001`), qui est celui
/// du cabinet quand un tiers depose (`EntrepriseDeclaree`), avec sa raison sociale et le SIRET de son etablissement
/// (`S21.G00.11.001`) quand elle les declare et qu'ils se lisent (`declarations::dsn_lue::lire`).
pub fn employeur_dsn(chemin: &Path) -> Result<Employeur, Echec> {
    let mut sirens = BTreeMap::new();
    if let Some(e) = declarations::dsn_lue::lire_une_dsn(chemin)?.map(|d| d.entreprise) {
        if let Some(siren) = e.siren {
            let siret = e.nic.as_ref().map(|nic| droit::fiche::Siret::de(&siren, nic));
            sirens.insert(siren, declarations::identite::EmployeurLu { raison_sociale: e.raison_sociale, siret });
        }
    }
    Ok(Employeur { sirens, illisibles: 0 })
}

/// Une AEM : le Siret de chaque enregistrement (`AEM_SIRET`), ramene a son Siren. Un fichier que le tri a lu et qui ne
/// se lit plus se refuse.
pub fn employeur_aem(chemin: &Path) -> Result<Employeur, Echec> {
    let mut e = Employeur { sirens: BTreeMap::new(), illisibles: 0 };
    let octets = disque::fichiers::octets(chemin).map_err(|x| socle::echec::du_disque(chemin, &x).reclasser(socle::echec::Classe::Disque))?;
    for ligne in lignes_du_texte(&texte_latin1(&octets)) {
        let l: Vec<char> = ligne.chars().collect();
        // Les enregistrements que `lire_aem` lit.
        if l.len() < 700 {
            continue;
        }
        match droit::fiche::Siret::lire(&tranche(&l, AEM_SIRET.0, AEM_SIRET.1)) {
            Ok(siret) if siret.cle_juste() => {
                e.sirens.entry(siret.siren()).or_insert(declarations::identite::EmployeurLu { raison_sociale: None, siret: Some(siret) });
            }
            Ok(_) | Err(_) => e.illisibles += 1,
        }
    }
    Ok(e)
}

/// LE SIREN DE LA COMPAGNIE, pour tout ce que l'import lit (DSN, AEM, bulletins) : celui de la fiche Employeur ;
/// sinon celui des DSN, si elles n'en portent qu'un (plusieurs : aucune reference) ; sinon, sans DSN qui le dise, celui
/// des autres pieces (bulletins, AEM) si elles n'en portent qu'un. `None` : rien ne dit laquelle est la compagnie.
pub fn siren_de_reference(
    fiche: &droit::fiche::ChampsEntreprise,
    dsn: &std::collections::BTreeSet<droit::fiche::Siren>,
    autres: &std::collections::BTreeSet<droit::fiche::Siren>,
) -> Option<droit::fiche::Siren> {
    if let Some(s) = &fiche.siren {
        return Some(s.clone());
    }
    let seul = |e: &std::collections::BTreeSet<droit::fiche::Siren>| (e.len() == 1).then(|| e.iter().next().cloned()).flatten();
    if !dsn.is_empty() {
        return seul(dsn);
    }
    seul(autres)
}

/// Une piece d'une des entreprises du dossier, quand il en porte plusieurs et que rien ne dit laquelle est la
/// compagnie : c'est a elle de le dire (le geste « Importer » le demande, `routes::import`), pas un defaut de lecture.
pub const PLUSIEURS_ENTREPRISES: &str = "les pièces viennent de plusieurs entreprises et la compagnie n'a pas encore dit laquelle elle est : non repris";
pub(crate) const DSN_AUTRE: &str = "DSN d'une autre entreprise : son Siren n'est pas celui de la compagnie, non reprise";
pub(crate) const DSN_SANS_SIREN: &str = "DSN sans Siren lisible (S21.G00.06.001) : rien ne dit de quelle entreprise elle vient, non reprise";
pub(crate) const AEM_AUTRE: &str = "AEM d'une autre entreprise : son Siren n'est pas celui de la compagnie, non reprise";
pub(crate) const AEM_SANS_SIRET: &str =
    "son Siret ne se lit pas (caractères 51 à 64 de l'enregistrement) : l'entreprise n'est pas contrôlée";

/// Le sort d'une DSN ou d'une AEM devant la reference (`verdict_entreprise`) : ecartee, avec son sort (`autre_entreprise` ;
/// `entreprise_a_dire` quand la compagnie n'a pas dit laquelle des entreprises du dossier elle est ; `incoherent` quand
/// rien ne dit son entreprise) et sa raison -- elle n'est pas reprise et RIEN n'en est lu --, reprise
/// avec un avertissement -- son entreprise ne se controle pas --, ou reprise.
pub enum Verdict {
    Ecartee(Sort, &'static str),
    Avertie(&'static str),
    Reprise,
}

/// Le sort d'une DSN (`aem` faux) ou d'une AEM devant la reference.
pub fn verdict_entreprise(aem: bool, e: &Employeur, reference: Option<&droit::fiche::Siren>) -> Verdict {
    let lisible = if e.illisibles > 0 { Verdict::Avertie(AEM_SANS_SIRET) } else { Verdict::Reprise };
    if e.sirens.is_empty() {
        // Une AEM sans enregistrement lisible ne rend rien a `lire_aem` : rien a controler.
        return if aem { lisible } else { Verdict::Ecartee(Sort::Incoherent, DSN_SANS_SIREN) };
    }
    let Some(r) = reference else { return Verdict::Ecartee(Sort::EntrepriseADire, PLUSIEURS_ENTREPRISES) };
    if e.sirens.keys().any(|s| s != r) {
        return Verdict::Ecartee(Sort::AutreEntreprise, if aem { AEM_AUTRE } else { DSN_AUTRE });
    }
    lisible
}


#[cfg(test)]
mod tests_parametrage {
    /// Ce que l'import lit d'une DSN pour la configuration : le contact chez le declare, « nom et prenom » en une rubrique
    /// (S20.G00.07.001 a .004, `norme-dsn/texte/bloc-S20.G00.07.txt` l. 63-84), sa civilite par le contact de l'emetteur
    /// quand l'emetteur est l'entreprise et le nom le meme (S10.G00.02.001-002) ; le code risque et le taux AT/MP du contrat
    /// (S21.G00.40.040, .043, `bloc-S21.G00.40.txt` l. 1224-1315) ; les adhesions prevoyance (S21.G00.15.001, .002, .005).
    #[test]
    fn la_dsn_dit_son_contact_son_code_risque_et_ses_adhesions() {
        let d = std::env::temp_dir().join(format!("puppetpaie-dsn-parametrage-{}", socle::processus::numero()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("essai.dsn");
        let lignes = [
            "S10.G00.00.001,'PuppetPaie'", "S10.G00.01.001,'123456873'", "S10.G00.01.003,'COMPAGNIE DU FIL DE FER'",
            "S10.G00.02.001,'02'", "S10.G00.02.002,'FONTAINE CLAIRE'",
            "S20.G00.05.001,'01'", "S20.G00.05.005,'01122025'", "S20.G00.07.001,'FONTAINE CLAIRE'", "S20.G00.07.002,'0478000000'",
            "S20.G00.07.003,'contact@exemple.invalid'", "S20.G00.07.004,'04'",
            "S21.G00.06.001,'123456873'", "S21.G00.11.001,'00017'",
            "S21.G00.15.001,'PREV SPECT VIVANT PRIV'", "S21.G00.15.002,'P0983'", "S21.G00.15.005,'104'",
            "S21.G00.30.001,'2930899999999'", "S21.G00.40.001,'01012025'", "S21.G00.40.040,'923AD'", "S21.G00.40.043,'1.65'",
        ];
        std::fs::write(&f, lignes.join("\n")).unwrap();
        let lu = super::lire_dsn(&d).unwrap();
        std::fs::remove_dir_all(&d).ok();
        let c = lu.entreprise.declarant_dsn.clone().unwrap();
        assert_eq!((c.nom_prenom.as_str(), c.tel.as_deref(), c.civilite.map(|c| c.as_str())), ("FONTAINE CLAIRE", Some("0478000000"), Some("02")));
        let a2025: socle::mois::Annee = socle::forme::lire_texte("2025", "l'annee du test").unwrap();
        assert_eq!(lu.atmp.get(&a2025), Some(&(a2025.decembre(),droit::bareme::CodeRisqueAt::lire("923AD").unwrap(), socle::grandeurs::lu::norme::<socle::grandeurs::Taux>("1.65"))));
        assert_eq!(lu.adhesions[0].libelle, "PREV SPECT VIVANT PRIV");
        assert_eq!(lu.adhesions[0].organisme, droit::organismes::base().unwrap().versements.prevoyance.organisme.identifie().cloned());
    }
}
