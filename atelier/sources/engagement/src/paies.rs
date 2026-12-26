//! OU VIVENT LES PAIES : `paies/AAAA-MM.json`, le fichier du mois paye (`FichierDesPaies` : `{"mois", "paies": [...]}`). Une
//! entree par engagement valide qui touche le mois, designee par son salarie et le numero de son contrat (`salarie`,
//! `numero`, tels que l'engagement les porte) : son chapitre (`presente`, `Chapitre` : sa page, une `paie_ecrite::PaieEcrite`, ou le
//! refus de son calcul), et, sous
//! `versions`, la paie de ce mois que chaque version passee de l'engagement avait ecrite, la seulement ou la version suivante
//! l'a changee (`{"<n>": <paie ecrite>}`, `sans` : elle n'en avait pas ; ailleurs, c'est celle de la suivante) : ce qui est parti sur elle
//! s'y relit. L'engagement ne porte que ses termes ; un mois se lit dans son seul fichier.
//!
//! UNE SEULE FONCTION LIT UN FICHIER DE PAIES (`fichier`), UNE SEULE L'ECRIT (`ecrire`), par le stock et son brouillon
//! (`stock::Brouillon`) : un engagement et ses paies s'ecrivent dans la meme ecriture.
//!
//! CE QUE LES PAIES DU MOIS APPORTENT A L'ANNEE (`annee::ApportALAnnee`) a son propre fichier, `apports/AAAA-MM.json`
//! (`FichierDesApports`), petit, que lisent les cumuls de l'annee (`apport`) sans relire une paie. Il n'est que la copie
//! de ce que les pages presentes du mois portent, et c'est la meme ecriture (`ecrire`) qui le refait, avec elles.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::paie_ecrite::PaieEcrite;
use crate::stock::{self, Dossier, FichierDuStock, Objet, Tenu, VersionDeLEngagement};
use socle::mois::Mois;
use socle::echec::R;
use socle::forme::ValeurIllisible;
use std::borrow::Cow;

/// Le dossier des paies, sous les donnees de la compagnie.
pub(crate) const DOSSIER: socle::fichiers::NomDeFichier = socle::fichiers::NomDeFichier::du_moteur("paies");

/// LE FICHIER DES PAIES D'UN MOIS.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FichierDesPaies {
    mois: Mois,
    paies: Vec<Entree>,
}

impl FichierDuStock for FichierDesPaies {
    const DOSSIER: Dossier = Dossier::Paies;
    const ILLISIBLE: &'static str = socle::echec::PAIE_ILLISIBLE;
    fn tenu(f: Arc<Self>) -> Tenu {
        Tenu::Paies(f)
    }
    fn de(t: &Tenu) -> Option<Arc<Self>> {
        match t {
            Tenu::Paies(f) => Some(f.clone()),
            Tenu::Engagements(_) | Tenu::Apports(_) => None,
        }
    }
    /// Chaque entree a part (`Entree::sauvee`) : une page qui ne se lit plus ne ferme pas les autres paies du mois.
    fn sauver(v: &ValeurIllisible) -> Option<FichierDesPaies> {
        if !v.n_a_que(&["mois", "paies"]) {
            return None;
        }
        Some(FichierDesPaies { mois: v.sous("mois")?.lue()?, paies: v.sous("paies")?.liste()?.iter().map(Entree::sauvee).collect::<Option<_>>()? })
    }
}

/// Le dossier de ce que les paies apportent a l'annee, sous les donnees de la compagnie.
pub(crate) const APPORTS: socle::fichiers::NomDeFichier = socle::fichiers::NomDeFichier::du_moteur("apports");

/// LE FICHIER DE CE QUE LES PAIES D'UN MOIS APPORTENT A L'ANNEE : une entree par engagement dont le chapitre present du
/// mois est ecrit, page qui porte son apport ou refus.
///
/// Le fichier des apports d'un mois : `apports/AAAA-MM.json`), tiré du fichier de ses paies par la seule fonction qui
/// l'écrit (`paies::ecrire`) : pour chaque contrat, l'apport de sa page présente ou le refus de son chapitre, et son
/// versement de rappels ; un mois payé sans lui (une compagnie d'avant) s'écrit à la marche d'après la mise à jour
/// (`etats::donner_leur_apport_aux_pages`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FichierDesApports {
    mois: Mois,
    apports: Vec<EntreeDApport>,
}

impl FichierDuStock for FichierDesApports {
    const DOSSIER: Dossier = Dossier::Apports;
    const ILLISIBLE: &'static str = socle::echec::PAIE_ILLISIBLE;
    fn tenu(f: Arc<Self>) -> Tenu {
        Tenu::Apports(f)
    }
    fn de(t: &Tenu) -> Option<Arc<Self>> {
        match t {
            Tenu::Apports(f) => Some(f.clone()),
            Tenu::Engagements(_) | Tenu::Paies(_) => None,
        }
    }
}

/// L'apport de l'engagement de ce salarie a ce numero de contrat : celui de sa page (`PaieEcrite::annee`), ou le refus
/// de son chapitre (une page ecrite avant que son apport s'ecrive n'en a pas) ; et le versement de rappels du mois apres
/// la fin de son contrat (`Entree::versement`), tel quel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EntreeDApport {
    salarie: droit::contexte::IdSalarie,
    numero: crate::numeros::NumeroContrat,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    chapitre: Option<ApportDuChapitre>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    versement: Option<crate::rappel::Versement>,
}

/// Ce qu'un chapitre apporte : l'apport de sa page, ou son refus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum ApportDuChapitre {
    #[serde(rename = "apport")]
    Page(crate::annee::ApportALAnnee),
    #[serde(rename = "refus")]
    Refus(RefusDuChapitre),
}

/// L'entree d'un engagement : qui elle est, son chapitre present (sa page, ou son refus), et les paies des versions passees.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entree {
    salarie: droit::contexte::IdSalarie,
    numero: crate::numeros::NumeroContrat,
    presente: Option<Chapitre>,
    versions: BTreeMap<VersionDeLEngagement, PaieEcrite>,
    /// LES VERSIONS PASSEES QUI N'AVAIENT PAS DE PAIE CE MOIS quand la suivante en a une (`garder_la_version`). Un
    /// fichier ecrit sans elle se lit vide.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    sans: BTreeSet<VersionDeLEngagement>,
    /// LES PAIES DES VERSIONS PASSEES QUI NE SE LISENT PLUS, telles que le fichier les portait : ce qui en a besoin refuse,
    /// pour cette version seule. Vide, il ne s'ecrit pas.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    illisibles: BTreeMap<VersionDeLEngagement, ValeurIllisible>,
    /// LE VERSEMENT DE RAPPELS DE CE MOIS, apres la fin du contrat (`rappel::Versement`) : une entree qui l'a n'a pas de
    /// paie du mois. Un fichier ecrit sans elle se lit vide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    versement: Option<crate::rappel::Versement>,
}

impl Entree {
    /// LA PAIE DES VERSIONS `dans` : celle de la premiere d'entre elles qui a garde la sienne ou n'en avait pas (`sans`),
    /// sinon la page presente. Une version passee ne garde sa paie que la ou la version suivante la change
    /// (`garder_la_version`) : ailleurs, sa paie est celle de la suivante. Refus : celle-la ne se lit plus (`plus_lisible`).
    fn paie_des_versions(&self, dans: impl std::ops::RangeBounds<VersionDeLEngagement> + Clone) -> R<Option<Cow<'_, PaieEcrite>>> {
        let gardee = self.versions.range(dans.clone()).next().map(|(v, p)| (*v, Ok(Some(Cow::Borrowed(p)))));
        let sans = self.sans.range(dans.clone()).next().map(|v| (*v, Ok(None)));
        // Une page qu'une version du logiciel ne lisait plus, celle-ci la lit peut-etre.
        let illisible = self.illisibles.range(dans).next().map(|(v, x)| {
            let lue = x.lue::<PaieEcrite>().ok_or_else(|| {
                socle::echec::erreur(socle::echec::Classe::PaiePartieIllisible, socle::mots!("la paie d'une version déjà partie ne se lit plus. Écrire à l'éditeur, « Un problème, une idée ? » : elle est gardée telle quelle dans le fichier."))
            });
            (*v, lue.map(|p| Some(Cow::Owned(p))))
        });
        match [gardee, sans, illisible].into_iter().flatten().min_by_key(|(v, _)| *v) {
            Some((_, p)) => p,
            None => match &self.presente {
                Some(Chapitre::Refus { refus }) if refus.page.is_some() => Err(refus.echec()),
                c => Ok(c.as_ref().and_then(Chapitre::ecrite).map(Cow::Borrowed)),
            },
        }
    }

    /// La paie de ce mois de la version passee `n`.
    fn de_la_version(&self, n: VersionDeLEngagement) -> R<Option<Cow<'_, PaieEcrite>>> {
        self.paie_des_versions(n..)
    }

    /// La version passee `n` a-t-elle deja garde sa paie de ce mois, ou garde qu'elle n'en avait pas ?
    fn garde_la_sienne(&self, n: VersionDeLEngagement) -> bool {
        self.versions.contains_key(&n) || self.sans.contains(&n) || self.illisibles.contains_key(&n)
    }

    /// La paie de ce mois des versions d'apres `n` : celle que `n` aurait si elle n'avait pas garde la sienne.
    fn apres_la_version(&self, n: VersionDeLEngagement) -> R<Option<Cow<'_, PaieEcrite>>> {
        self.paie_des_versions((std::ops::Bound::Excluded(n), std::ops::Bound::Unbounded))
    }

    /// L'ENTREE ECRITE `v`, dont une paie ne se lit plus : sa page presente devient le refus qui la garde telle quelle
    /// (`RefusDuChapitre::page`), celle d'une version passee se met a part (`illisibles`). `None` : le reste ne se lit pas
    /// (son salarie, son numero, un versement de rappels), et le fichier se refuse.
    fn sauvee(v: &ValeurIllisible) -> Option<Entree> {
        if let Some(e) = v.lue() {
            return Some(e);
        }
        if !v.n_a_que(&["salarie", "numero", "presente", "versions", "sans", "illisibles", "versement"]) {
            return None;
        }
        fn ou_rien<T: serde::de::DeserializeOwned>(v: Option<ValeurIllisible>, rien: T) -> Option<T> {
            match v {
                Some(x) => x.lue(),
                None => Some(rien),
            }
        }
        let presente = v.sous("presente").map(|p| match p.lue::<Chapitre>() {
            Some(c) => c,
            None => Chapitre::Refus { refus: RefusDuChapitre { page: Some(p), ..RefusDuChapitre::sans_lieu(plus_lisible()) } },
        });
        let mut illisibles: BTreeMap<VersionDeLEngagement, ValeurIllisible> = ou_rien(v.sous("illisibles"), BTreeMap::new())?;
        let mut versions = BTreeMap::new();
        for (n, p) in ou_rien::<BTreeMap<VersionDeLEngagement, ValeurIllisible>>(v.sous("versions"), BTreeMap::new())? {
            match p.lue::<PaieEcrite>() {
                Some(lue) => {
                    versions.insert(n, lue);
                }
                None => {
                    illisibles.insert(n, p);
                }
            }
        }
        Some(Entree {
            salarie: v.sous("salarie")?.lue()?,
            numero: v.sous("numero")?.lue()?,
            presente,
            versions,
            sans: ou_rien(v.sous("sans"), BTreeSet::new())?,
            illisibles,
            versement: ou_rien(v.sous("versement"), None)?,
        })
    }
}

/// LA PAIE ECRITE QUI NE SE LIT PLUS : l'ouverture du logiciel la refait de sa carte (`etats::refaire_les_pages`).
fn plus_lisible() -> socle::echec::Echec {
    socle::echec::erreur(socle::echec::Classe::ChapitreARecalculer, socle::mots!("la paie écrite ne se lit plus. Fermer et rouvrir le logiciel : il la refait depuis la carte."))
}

/// LA PAIE ECRITE QUI NE SE REFAIT PAS A L'IDENTIQUE : le calcul d'aujourd'hui ne redonne pas ce qui s'en lit encore. Elle
/// reste telle quelle ; la recalculer change peut-etre ce qui est parti, et c'est la personne qui le dit.
pub(crate) fn ne_se_refait_pas() -> socle::echec::Echec {
    socle::echec::erreur(
        socle::echec::Classe::ChapitreARecalculer,
        socle::mots!("la paie écrite ne se lit plus en entier, et le calcul d'aujourd'hui ne la redonne pas. « Modifier l'engagement » la recalcule, et dit ce qui se refait de ce qui est parti."),
    )
}

/// UN CHAPITRE ECRIT (un mois de l'engagement) : sa page, la paie calculee et ecrite ; ou le refus de son calcul, ecrit a
/// sa place (Leandre, 08/12/2026), que la lecture du mois rend sur sa carte et que la fabrication d'un document de ce mois
/// rend en refusant (`presente`). Une page s'ecrit telle quelle, `{"refus": ...}` pour un refus : une entree ecrite avant
/// que le refus s'ecrive est une page et se lit telle qu'elle s'ecrivait.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Chapitre {
    Refus { refus: RefusDuChapitre },
    Page(PaieEcrite),
}

/// LE REFUS DU CALCUL D'UN CHAPITRE, tel qu'il s'ecrit a la place de sa page : sa phrase, sa classe, ce qu'il met a part
/// (`socle::echec::Lieu`) et le jour ou il s'est ecrit. Seul un refus d'une case ou du bareme livre
/// (`Echec::refuse_un_chapitre`) s'ecrit ainsi ; le reste remonte. Il se recalcule quand ce qui le touche change, comme une page.
///
/// Le refus du calcul d'un chapitre, écrit à la place de sa page : sa phrase, sa classe, son lieu et le jour où il
/// s'est écrit ; la lecture du mois le dit sur la carte de ce chapitre, un document de ce mois refuse en le nommant
/// (`Chapitre::page`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefusDuChapitre {
    phrase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    classe: Option<socle::echec::Classe>,
    /// Le texte qui le fonde (`Echec::selon`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    selon: Option<Box<socle::echec::TexteDuRefus>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lieu: Option<socle::echec::Lieu>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    case: Option<droit::fiche::CaseARemplir>,
    /// Absent : le refus d'une page qui ne se lit plus, qu'une lecture rend.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ecrit_le: Option<socle::date::Jour>,
    /// LA PAGE QUI NE SE LIT PLUS, telle que le fichier la portait ; absente : le refus d'un calcul.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    page: Option<ValeurIllisible>,
}

impl Chapitre {
    /// LE CHAPITRE QUE REND LE CALCUL `calcul` d'un mois, ecrit le `jour` : sa page, ou le refus d'une case que la
    /// compagnie n'a pas dite ou d'une valeur que le bareme livre n'a pas encore (`Echec::refuse_un_chapitre`) ; le reste
    /// remonte.
    pub(crate) fn du_calcul(calcul: R<PaieEcrite>, jour: socle::date::Jour) -> R<Chapitre> {
        match calcul {
            Ok(p) => Ok(Chapitre::Page(p)),
            Err(e) if e.refuse_un_chapitre() => RefusDuChapitre::de(e, jour).map(|refus| Chapitre::Refus { refus }),
            Err(e) => Err(e),
        }
    }

    /// Sa page qui ne se lit plus, telle que le fichier la porte ; `None` : elle se lit, ou son calcul a refuse.
    pub(crate) fn illisible(&self) -> Option<&ValeurIllisible> {
        match self {
            Chapitre::Refus { refus } => refus.page.as_ref(),
            Chapitre::Page(_) => None,
        }
    }

    /// LA PAGE `page` QUI NE SE LIT PLUS, REFAITE PAR LE CALCUL `p` DE SON MOIS : ce qui s'en lit reste tel qu'il est ecrit,
    /// ses numeros compris, et seul ce qui ne se lit plus prend la valeur du calcul (`ValeurIllisible::completee`). `None` :
    /// rien ne s'en lit, ou un de ses numeros est perdu, que le calcul ne sait pas.
    pub(crate) fn page_refaite(page: &ValeurIllisible, p: &PaieEcrite) -> Option<PaieEcrite> {
        let f = page.completee(p)?;
        let ecrit = |cle: &str| page.sous(cle).is_some();
        (f.bulletin.is_some() == ecrit("bulletin") && f.ce.is_some() == ecrit("ce") && f.rectifie.is_some() == ecrit("rectifie")).then_some(f)
    }

    /// Le bulletin parti que porte la page `page` qui ne se lit plus, si son numero se lit.
    pub(crate) fn bulletin_de(page: &ValeurIllisible) -> Option<crate::numeros::NumeroDeBulletin> {
        ["bulletin", "rectifie"].iter().find_map(|cle| page.sous(cle)?.lue())
    }

    /// Le refus d'un calcul garde la page `page` qui ne se lit plus : le calcul suivant la refera.
    pub(crate) fn gardant(self, page: &ValeurIllisible) -> Chapitre {
        match self {
            Chapitre::Refus { refus } => Chapitre::Refus { refus: RefusDuChapitre { page: Some(page.clone()), ..refus } },
            c => c,
        }
    }

    /// Sa page ; `None` pour un refus.
    pub fn ecrite(&self) -> Option<&PaieEcrite> {
        match self {
            Chapitre::Page(p) => Some(p),
            Chapitre::Refus { .. } => None,
        }
    }

    /// Sa page, ou le refus de son calcul, rendu tel qu'il s'est ecrit.
    pub fn page(&self) -> R<&PaieEcrite> {
        match self {
            Chapitre::Page(p) => Ok(p),
            Chapitre::Refus { refus } => Err(refus.echec()),
        }
    }
}

impl RefusDuChapitre {
    /// LE REFUS `e`, TEL QU'IL S'ECRIT le `jour` : sa phrase, sa classe et ce qu'il met a part, un lieu ou la case a remplir
    /// (`droit::fiche::CaseARemplir`). Un refus qui met a part une autre forme ne s'ecrit pas : il se rend tel quel.
    pub(crate) fn de(e: socle::echec::Echec, jour: socle::date::Jour) -> Result<RefusDuChapitre, socle::echec::Echec> {
        use socle::echec::APart;
        let (lieu, case) = match &e.a_part {
            None => (None, None),
            Some(APart::Lieu(l)) => (Some(l.clone()), None),
            Some(APart::Forme(_)) => match e.forme_a_part::<droit::fiche::CaseARemplir>() {
                Some(c) => (None, Some(c.clone())),
                None => return Err(e),
            },
            Some(APart::Case(_)) => return Err(e),
        };
        Ok(RefusDuChapitre { lieu, case, ecrit_le: Some(jour), ..RefusDuChapitre::sans_lieu(e) })
    }

    /// Le refus `e`, sa phrase et sa classe seules.
    fn sans_lieu(e: socle::echec::Echec) -> RefusDuChapitre {
        RefusDuChapitre { phrase: e.phrase, classe: e.classe, selon: e.selon, lieu: None, case: None, ecrit_le: None, page: None }
    }

    /// Le refus, rendu tel qu'il s'est ecrit.
    pub(crate) fn echec(&self) -> socle::echec::Echec {
        let a_part = match (&self.lieu, &self.case) {
            (Some(l), _) => Some(socle::echec::APart::Lieu(l.clone())),
            (None, Some(c)) => Some(socle::echec::APart::forme(c.clone())),
            (None, None) => None,
        };
        socle::echec::Echec { classe: self.classe, phrase: self.phrase.clone(), a_part, selon: self.selon.clone() }
    }
}

/// Le fichier des paies de `mois` tel qu'il est sur le disque (l'archive de l'exercice) ; `None` s'il n'y est pas.
pub fn tel_quel(racine: &std::path::Path, mois: Mois) -> R<Option<stock::TelQuel>> {
    stock::tel_quel_dans(racine, Dossier::Paies, mois)
}

/// Le salarie et le numero du contrat de l'engagement `o` ; `None` sans numero ni salarie (un engagement que rien n'a valide).
fn cle(o: &Objet) -> Option<(droit::contexte::IdSalarie, crate::numeros::NumeroContrat)> {
    let numero = o.carte().numero.clone()?;
    Some((o.carte().salarie.clone()?, numero))
}

/// LA LECTURE D'UN FICHIER DE PAIES : celui de `mois`, en sa forme, tel que le geste l'a lu ou que le brouillon le tient
/// (`stock::lire_dans` : la meme forme tant que ses octets sont les memes).
fn fichier(racine: &std::path::Path, mois: Mois) -> R<Option<Arc<FichierDesPaies>>> {
    stock::lire_dans(racine, mois)
}

/// L'entree de l'engagement `o` dans le fichier de `mois`, telle qu'elle est ecrite.
fn entree(racine: &std::path::Path, o: &Objet, mois: Mois) -> R<Option<Entree>> {
    dans_l_entree(racine, o, mois, |e| e.clone())
}

/// Ce que `prendre` tire de l'entree de l'engagement `o` dans le fichier de `mois`, sans la recopier entiere.
fn dans_l_entree<T>(racine: &std::path::Path, o: &Objet, mois: Mois, prendre: impl FnOnce(&Entree) -> T) -> R<Option<T>> {
    let Some(cle) = cle(o) else { return Ok(None) };
    Ok(fichier(racine, mois)?.and_then(|f| f.paies.iter().find(|e| (&e.salarie, &e.numero) == (&cle.0, &cle.1)).map(prendre)))
}

/// L'ECRITURE D'UNE PAIE : l'entree de `o` dans le fichier de `mois` (neuve s'il n'en a pas) passe par `change` ; une
/// entree qui ne porte plus rien s'en va. Le fichier ne s'ecrit que s'il change. Refus : un engagement sans numero de
/// contrat.
fn ecrire(racine: &std::path::Path, o: &Objet, mois: Mois, change: impl FnOnce(&mut Entree)) -> R<()> {
    let (salarie, numero) = cle(o).ok_or_else(|| socle::refus!("{} : un engagement sans numéro de contrat n'a pas de paie", mois))?;
    let lu = fichier(racine, mois)?;
    let mut f = match &lu {
        Some(f) => (**f).clone(),
        None => FichierDesPaies { mois, paies: Vec::new() },
    };
    let place = f.paies.iter().position(|e| e.salarie == salarie && e.numero == numero);
    let mut e = match place {
        Some(i) => f.paies[i].clone(),
        None => Entree { salarie, numero, presente: None, versions: BTreeMap::new(), sans: BTreeSet::new(), illisibles: BTreeMap::new(), versement: None },
    };
    change(&mut e);
    let vide = e.presente.is_none() && e.versions.is_empty() && e.sans.is_empty() && e.illisibles.is_empty() && e.versement.is_none();
    match (place, vide) {
        (Some(i), true) => {
            f.paies.remove(i);
        }
        (Some(i), false) => f.paies[i] = e,
        (None, false) => f.paies.push(e),
        (None, true) => return Ok(()),
    }
    if lu.as_deref() == Some(&f) {
        return Ok(());
    }
    stock::poser_dans(racine, mois, &f)?;
    ecrire_les_apports(racine, &f)
}

/// CE QUE LES PAIES DU FICHIER `f` APPORTENT A L'ANNEE devient le fichier des apports de son mois (`FichierDesApports`),
/// copie de chaque chapitre present (l'apport de sa page, ou son refus ; une page sans apport n'en a pas) et de chaque
/// versement de rappels. Il ne s'ecrit que s'il change, ou s'il ne se lit plus : tout ce qu'il dit vient des paies.
fn ecrire_les_apports(racine: &std::path::Path, f: &FichierDesPaies) -> R<()> {
    let apports = f
        .paies
        .iter()
        .filter_map(|e| {
            let chapitre = match e.presente.as_ref() {
                Some(Chapitre::Page(p)) => p.annee.clone().map(ApportDuChapitre::Page),
                Some(Chapitre::Refus { refus }) => Some(ApportDuChapitre::Refus(RefusDuChapitre { page: None, ..refus.clone() })),
                None => None,
            };
            (chapitre.is_some() || e.versement.is_some()).then(|| EntreeDApport { salarie: e.salarie.clone(), numero: e.numero.clone(), chapitre, versement: e.versement.clone() })
        })
        .collect();
    let neuf = FichierDesApports { mois: f.mois, apports };
    match stock::lire_dans::<FichierDesApports>(racine, f.mois) {
        Ok(lu) if lu.as_deref() == Some(&neuf) => return Ok(()),
        Err(e) if e.vient_du_disque() => return Err(e),
        Ok(_) | Err(_) => {}
    }
    stock::poser_dans(racine, f.mois, &neuf)?;
    Ok(())
}

/// CE QUE LA PAIE PRESENTE DE `mois` DE L'ENGAGEMENT `o` APPORTE A L'ANNEE, lu dans le fichier des apports du mois, sans
/// relire sa page : `None`, rien n'y est ecrit pour lui (pas de chapitre, ou une page ecrite avant que son apport
/// s'ecrive) ; un chapitre refuse rend son refus, comme `presente`.
pub(crate) fn apport(racine: &std::path::Path, o: &Objet, mois: Mois) -> R<Option<crate::annee::ApportALAnnee>> {
    let Some((salarie, numero)) = cle(o) else { return Ok(None) };
    let Some(f) = stock::lire_dans::<FichierDesApports>(racine, mois)? else { return Ok(None) };
    match f.apports.iter().find(|e| e.salarie == salarie && e.numero == numero).and_then(|e| e.chapitre.as_ref()) {
        None => Ok(None),
        Some(ApportDuChapitre::Page(a)) => Ok(Some(a.clone())),
        Some(ApportDuChapitre::Refus(r)) => Err(r.echec().reformuler(|p| format!("Paie {} : {}", socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee)), p))),
    }
}

/// La paie ecrite de `mois` de l'engagement `o`, celle de sa version presente ; `None` s'il n'en a pas. Un chapitre
/// refuse rend son refus, qui nomme son mois.
pub fn presente(racine: &std::path::Path, o: &Objet, mois: Mois) -> R<Option<Arc<PaieEcrite>>> {
    let page = dans_l_entree(racine, o, mois, |e| e.presente.as_ref().map(|c| c.page().map(|p| Arc::new(p.clone()))))?.flatten();
    match page {
        None => Ok(None),
        Some(Ok(p)) => Ok(Some(p)),
        Some(Err(e)) => Err(e.reformuler(|p| format!("Paie {} : {}", socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee)), p))),
    }
}

/// Le chapitre de `mois` de l'engagement `o` tel qu'il est ecrit, page ou refus ; `None` : rien n'y est ecrit.
pub fn chapitre(racine: &std::path::Path, o: &Objet, mois: Mois) -> R<Option<Chapitre>> {
    Ok(dans_l_entree(racine, o, mois, |e| e.presente.clone())?.flatten())
}

/// La paie de `mois` que la version passee `n` de l'engagement `o` avait ecrite ; `None` si elle n'en a pas.
pub fn de_la_version(racine: &std::path::Path, o: &Objet, n: VersionDeLEngagement, mois: Mois) -> R<Option<PaieEcrite>> {
    match dans_l_entree(racine, o, mois, |e| e.de_la_version(n).map(|p| p.map(Cow::into_owned)))? {
        None => Ok(None),
        Some(Ok(p)) => Ok(p),
        Some(Err(e)) => Err(e.reformuler(|p| format!("Paie {} : {}", socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee)), p))),
    }
}

/// Toutes les paies ecrites de `mois` de l'engagement `o` : la page presente, puis celles des versions passees.
pub fn ecrites(racine: &std::path::Path, o: &Objet, mois: Mois) -> R<Vec<PaieEcrite>> {
    Ok(entree(racine, o, mois)?.into_iter().flat_map(|e| e.presente.as_ref().and_then(Chapitre::ecrite).cloned().into_iter().chain(e.versions.into_values())).collect())
}

/// Les mois qui ont un fichier de paies, du plus ancien au plus recent.
pub fn mois_payes(racine: &std::path::Path) -> R<Vec<Mois>> {
    stock::fichiers_dans(racine, Dossier::Paies)
}

/// Les mois ou l'engagement `o` a une paie ecrite (presente ou d'une version passee), du premier au dernier. Tous les
/// mois payes se lisent, d'avant son fichier compris : une version passee vivait au mois de ses dates, qu'il a quitte
/// quand elles ont change (`Stock::ou_s_ecrit`), et la paie qu'elle y a ecrite se lit par son numero.
pub fn mois_ecrits(racine: &std::path::Path, o: &Objet) -> R<Vec<Mois>> {
    let mut out = Vec::new();
    for m in stock::fichiers_dans(racine, Dossier::Paies)? {
        if dans_l_entree(racine, o, m, |_| ())?.is_some() {
            out.push(m);
        }
    }
    Ok(out)
}

/// LES MOIS QU'UN RAPPEL DE SALAIRE VERSE EN `mois` PEUT CORRIGER (`ligne::RappelDeSalaire`) : ceux d'avant `mois` ou
/// l'engagement `o` a une paie, celle que sa version presente a ecrite ou celle que l'import a lue (`importe::Pieces`) :
/// ses cotisations se calculent sur l'une ou l'autre (`etats::paie_rappelee`). Un rappel corrige « une paie antérieure »
/// (BOSS, assiette generale, § 920, atelier/reference/sources/boss/boss-assiette-generale-20260801.txt l. 1229) : un mois
/// sans paie n'a rien a corriger.
/// Aucun mois n'est retire par son anciennete : la prescription borne l'action du salarie, pas ce que l'employeur verse
/// (« L'action en paiement ou en répétition du salaire se prescrit par trois ans à compter du jour où celui qui l'exerce
/// a connu ou aurait dû connaître les faits lui permettant de l'exercer », C. trav. L3245-1,
/// `atelier/reference/sources/legi-entrepot/articles.jsonl.gz`, cle `travail` `L3245-1`) ; et son point de depart, le
/// jour ou le salarie a connu les faits, ne se lit nulle part dans le logiciel.
pub fn mois_rappelables(racine: &std::path::Path, o: &Objet, mois: Mois) -> R<Vec<Mois>> {
    let mut out = std::collections::BTreeSet::new();
    for m in mois_ecrits(racine, o)? {
        if m < mois && chapitre(racine, o, m)?.is_some_and(|c| c.ecrite().is_some()) {
            out.insert(m);
        }
    }
    if let Some(p) = o.pieces() {
        out.extend(p.paies.keys().copied().filter(|m| *m < mois));
    }
    Ok(out.into_iter().collect())
}

/// LES MOIS QU'UN RAPPEL DE SALAIRE D'UNE CARTE DU SALARIE `salarie` DE `mois` PEUT CORRIGER, ce que la case « Mois
/// rappelé » propose : ceux de chacun de ses contrats (`mois_rappelables`), celui de la carte (`de_la_carte`) compris,
/// les contrats finis aussi (Leandre, 03/12/2026 : « à l'intérieur, on a les mois passés, puisque c'est un rappel de
/// paye »). Le mois d'un autre contrat que celui de la carte le nomme (`ligne::MoisRappele::contrat`). Chacun rend la
/// periode de son contrat dans ce mois, qui le distingue d'un autre contrat du salarie le meme mois ; du plus ancien au
/// plus recent.
pub fn mois_rappelables_du_salarie(
    lu: &droit::contexte::LuDeLaCompagnie, salarie: &droit::contexte::IdSalarie, de_la_carte: Option<&Objet>, mois: Mois,
) -> R<Vec<(crate::ligne::MoisRappele, Option<socle::date::Periode>)>> {
    let racine = &lu.racine;
    let du_porteur = de_la_carte.and_then(|o| o.carte().numero.clone());
    let mut contrats: Vec<Objet> = de_la_carte.cloned().into_iter().collect();
    for o in stock::Stock::du_dossier(&lu.racine, &lu.catalogues)?.contrats_du_salarie(salarie)? {
        if o.carte().numero != du_porteur {
            contrats.push(o);
        }
    }
    let mut out = Vec::new();
    for o in &contrats {
        let numero = o.carte().numero.clone().filter(|n| Some(n) != du_porteur.as_ref());
        let contrat = o.carte().contrat()?;
        for m in mois_rappelables(racine, o, mois)? {
            let periode = contrat.as_ref().and_then(|c| c.croise(&socle::date::Periode::du_mois(m)));
            out.push((crate::ligne::MoisRappele { mois: m, contrat: numero.clone() }, periode));
        }
    }
    out.sort_by_key(|(m, p)| (m.mois, p.map(|p| p.debut())));
    Ok(out)
}

/// CE QUI PORTE DES RAPPELS DE SALAIRE DANS UN MOIS, et qu'une lecture met a part : la carte d'un engagement (sa place),
/// ou le versement de rappels d'un contrat fini (son numero).
///
/// Porteur de rappels de salaire d'un mois : la carte d'un engagement, par sa place, ou le versement de rappels d'un
/// contrat fini, par son numéro : ce qu'une lecture des mois que les rappels du mois visent met à part, un mois rappelé
/// ne se rappelant qu'une fois par mois, `paies::rappels_vises_ailleurs`, `paies::refuser_un_mois_rappele_deux_fois`.
#[derive(Debug, Clone, Copy)]
pub enum PorteurDeRappels<'a> {
    Engagement(Option<stock::PlaceEcrite>),
    Versement(&'a crate::numeros::NumeroContrat),
}

/// LES MOIS QUE LES RAPPELS DE SALAIRE DU SALARIE `salarie` VISENT DANS `mois`, chacun avec son contrat
/// (`ligne::MoisRappele::contrat_vise`), sur les cartes de ses engagements de ce mois et ses versements de rappels,
/// hors de `hors`. Un mois rappele ne se rappelle qu'une fois par mois (Leandre, 03/12/2026 : « on interdit plus d'un
/// rappel par mois pour un mois particulier, quand oct 26 existe en dec 26, on peut plus faire un oct 26, il disparaît de
/// la liste ») : ce que la case « Mois rappelé » des autres lignes ne propose plus, et ce qu'un enregistrement refuse
/// (`refuser_un_mois_rappele_deux_fois`). Chacun avec la carte qui le porte, dite pour un refus (« la carte du contrat
/// n° … »).
pub fn rappels_vises_ailleurs(
    lu: &droit::contexte::LuDeLaCompagnie, salarie: &droit::contexte::IdSalarie, mois: Mois, hors: PorteurDeRappels,
) -> R<Vec<(Mois, crate::numeros::NumeroContrat, String)>> {
    let stock = stock::Stock::du_dossier(&lu.racine, &lu.catalogues)?;
    let mut out = Vec::new();
    let mut ajouter = |lignes: &[crate::LignePaie], de_la_carte: Option<&crate::numeros::NumeroContrat>, carte: &str| {
        for m in lignes.iter().filter_map(|l| l.rappel()?.mois_rappele.as_ref()) {
            if let Some(n) = m.contrat_vise(de_la_carte) {
                out.push((m.mois, n.clone(), carte.to_string()));
            }
        }
    };
    // Une autre carte du salarie qui ne se lit pas peut viser un mois : ce qui en a besoin refuse en la nommant. Celle
    // d'un autre salarie ne le regarde pas.
    if let Some(c) = stock.attendues_du_mois(mois)?.into_iter().find(|c| c.objet.carte().salarie.as_ref() == Some(salarie) && !matches!(hors, PorteurDeRappels::Engagement(Some(p)) if p == c.objet.place)) {
        return Err(c.refus_pour(lu, mois));
    }
    for o in stock.du_mois(mois)? {
        if o.carte().salarie.as_ref() != Some(salarie) || matches!(hors, PorteurDeRappels::Engagement(Some(p)) if p == o.place) {
            continue;
        }
        if let Some(carte) = o.vue(mois, &lu.catalogues)? {
            let dite = match (&o.carte().numero, o.carte().debut_lu()) {
                (Some(n), _) => format!("la carte du contrat n° {}", n),
                (None, Some(d)) => format!("la carte du contrat commencé le {}", d.jj_mm_aaaa()),
                (None, None) => "une autre de ses cartes".to_string(),
            };
            ajouter(carte.lignes(), o.carte().numero.as_ref(), &dite);
        }
    }
    for (s, n, v) in versements_du_mois(&lu.racine, mois)? {
        if &s != salarie || matches!(hors, PorteurDeRappels::Versement(h) if *h == n) {
            continue;
        }
        ajouter(&v.lignes, Some(&n), &format!("la carte des rappels du contrat fini n° {}", n));
    }
    Ok(out)
}

/// Les mois que visent les rappels de `lignes`, chacun avec son contrat (`ligne::MoisRappele::contrat_vise`, `numero` :
/// celui de la carte qui les porte).
fn mois_vises<'a>(lignes: &'a [crate::LignePaie], numero: Option<&'a crate::numeros::NumeroContrat>) -> Vec<(Mois, Option<&'a crate::numeros::NumeroContrat>)> {
    lignes.iter().filter_map(|l| l.rappel()?.mois_rappele.as_ref()).map(|m| (m.mois, m.contrat_vise(numero))).collect()
}

/// DEUX RAPPELS VISENT-ILS LE MEME MOIS DU MEME CONTRAT ? Un rappel dont le contrat ne se sait pas (sur une carte sans
/// numero, un rappel qui n'en nomme pas) peut viser chaque contrat de ce mois : une seule cle pour une meme chose.
fn meme_mois_vise(a: (Mois, Option<&crate::numeros::NumeroContrat>), b: (Mois, Option<&crate::numeros::NumeroContrat>)) -> bool {
    a.0 == b.0 && (a.1.is_none() || b.1.is_none() || a.1 == b.1)
}

/// UN ENREGISTREMENT QUI AJOUTE UN MOIS RAPPELE DEJA VISE DANS `mois` SE REFUSE, en nommant le mois, et la carte qui le
/// porte deja quand c'est une autre (`rappels_vises_ailleurs`) : les lignes `lignes` de ce que `porteur` ecrit pour le
/// salarie `salarie` (`numero` : le contrat qu'elles visent sans le nommer), entre elles et avec les autres rappels du
/// mois. Ce que `porteur` portait deja (`avant`) ne se refuse pas : enregistrer sans rien changer n'est jamais une faute
/// (AGENTS.md). Rien n'est ecrit.
pub fn refuser_un_mois_rappele_deux_fois(
    lu: &droit::contexte::LuDeLaCompagnie, salarie: Option<&droit::contexte::IdSalarie>, numero: Option<&crate::numeros::NumeroContrat>, mois: Mois,
    lignes: &[crate::LignePaie], avant: &[crate::LignePaie], porteur: PorteurDeRappels,
) -> R<()> {
    let neufs = mois_vises(lignes, numero);
    if neufs.is_empty() {
        return Ok(());
    }
    let anciens = mois_vises(avant, numero);
    let ailleurs = match salarie {
        Some(s) => rappels_vises_ailleurs(lu, s, mois, porteur)?,
        None => Vec::new(),
    };
    let dans = socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee));
    for k in &neufs {
        let ici = neufs.iter().filter(|x| meme_mois_vise(**x, *k)).count();
        if ici <= anciens.iter().filter(|x| meme_mois_vise(**x, *k)).count() {
            continue;
        }
        let rappele = k.0.libelle(socle::mois::Graphie::Accentuee);
        if ici > 1 {
            return Err(socle::refus!(
                "Le rappel de salaire pour {} est déjà sur une autre ligne de cette carte : un mois ne se rappelle qu'une fois par mois. Rien n'est écrit.",
                rappele
            ));
        }
        if let Some((_, _, carte)) = ailleurs.iter().find(|(m, n, _)| meme_mois_vise((*m, Some(n)), *k)) {
            return Err(socle::refus!(
                "Le rappel de salaire pour {} est déjà sur {} {} : un mois ne se rappelle qu'une fois par mois. Rien n'est écrit.",
                rappele,
                carte,
                dans
            ));
        }
    }
    Ok(())
}

/// Les chapitres ecrits de la version presente de l'engagement `o`, pages et refus, par mois (`mois_ecrits`).
pub fn presentes(racine: &std::path::Path, o: &Objet) -> R<BTreeMap<Mois, Chapitre>> {
    let mut out = BTreeMap::new();
    for m in mois_ecrits(racine, o)? {
        if let Some(c) = chapitre(racine, o, m)? {
            out.insert(m, c);
        }
    }
    Ok(out)
}

/// COMBIEN DE LIGNES DES PAIES ECRITES DE LA COMPAGNIE PORTENT CHAQUE RUBRIQUE : chaque mois paye, la paie presente de
/// chaque engagement (une paie en saisie n'est pas ecrite), ses lignes (`FormeDEngagement::lignes`), comptees dans
/// `compte`. Un fichier de paies qui ne se relit pas (son JSON abime, ou une forme que son type refuse : `Classe::Abime`,
/// `disque::forme::partagee`) ne compte rien ici, l'ordre d'une liste seul en depend : la route de son mois
/// le dit quand elle le lit. Une panne du disque, un defaut du logiciel remontent.
pub(crate) fn compter_les_lignes(racine: &std::path::Path, compte: &mut BTreeMap<droit::catalogue::CodeDeRubrique, usize>) -> R<()> {
    for m in mois_payes(racine)? {
        let f = match fichier(racine, m) {
            Ok(f) => f,
            Err(abime) if abime.classe == Some(socle::echec::Classe::Abime) => continue,
            Err(e) => return Err(e),
        };
        for p in f.iter().flat_map(|f| &f.paies).filter_map(|e| e.presente.as_ref()?.ecrite()) {
            for l in &p.paie.engagement.lignes {
                *compte.entry(l.rubrique().clone()).or_insert(0) += 1;
            }
        }
    }
    Ok(())
}

/// CHAQUE PAIE ECRITE DE `mois`, telle qu'elle est ecrite : par salarie et numero de contrat, la presente (`None`) et
/// celles des versions passees (leur version). Ce que deux installations comparent paie par paie
/// (`routes::scenario::comparer`).
pub fn ecrites_du_mois(racine: &std::path::Path, mois: Mois) -> R<BTreeMap<(droit::contexte::IdSalarie, crate::numeros::NumeroContrat, Option<VersionDeLEngagement>), PaieEcrite>> {
    let mut out = BTreeMap::new();
    for e in fichier(racine, mois)?.iter().flat_map(|f| &f.paies) {
        let cle = |v: Option<VersionDeLEngagement>| (e.salarie.clone(), e.numero.clone(), v);
        if let Some(p) = e.presente.as_ref().and_then(Chapitre::ecrite) {
            out.insert(cle(None), p.clone());
        }
        // Une version qui garde la paie que la suivante a aussi ne la change pas : elle ne compte pas (un fichier ecrit
        // quand chaque version gardait chacun de ses mois).
        for (v, p) in e.versions.iter().filter(|(v, p)| !matches!(e.apres_la_version(**v), Ok(Some(q)) if *q == **p)) {
            out.insert(cle(Some(*v)), p.clone());
        }
    }
    Ok(out)
}

/// UN MOIS PAYE A-T-IL A SE REFAIRE : une page presente qui ne se lit plus (`Chapitre::illisible`), ou un fichier des
/// apports qui ne se lit plus ? Un fichier de paies entier qui ne se lit pas se dit ailleurs, il ne se refait pas.
pub fn a_refaire(racine: &std::path::Path, mois: Mois) -> R<bool> {
    let f = match fichier(racine, mois) {
        Ok(f) => f,
        Err(e) if e.vient_du_disque() => return Err(e),
        Err(_) => return Ok(false),
    };
    if f.iter().flat_map(|f| &f.paies).any(|e| e.presente.as_ref().is_some_and(|c| c.illisible().is_some())) {
        return Ok(true);
    }
    match stock::lire_dans::<FichierDesApports>(racine, mois) {
        Ok(_) => Ok(false),
        Err(e) if e.vient_du_disque() => Err(e),
        Err(_) => Ok(f.is_some()),
    }
}

/// Le nombre de paies ecrites de `mois`, celles des versions presentes des engagements.
pub fn nombre(racine: &std::path::Path, mois: Mois) -> R<usize> {
    Ok(fichier(racine, mois)?.iter().flat_map(|f| &f.paies).filter(|e| e.presente.as_ref().is_some_and(|c| c.ecrite().is_some())).count())
}

/// Le chapitre de `mois` de l'engagement `o` devient `chapitre`, page ou refus ; `None` le retire (les versions passees
/// restent).
pub(crate) fn poser(racine: &std::path::Path, o: &Objet, mois: Mois, chapitre: Option<Chapitre>) -> R<()> {
    ecrire(racine, o, mois, |e| e.presente = chapitre)
}

/// LE MOIS `mois` A-T-IL DES PAIES SANS LEUR FICHIER DES APPORTS ? Celui d'une compagnie dont les paies se sont ecrites
/// avant qu'il s'ecrive, jusqu'a ce que la marche d'apres la mise a jour l'ecrive (`completer_les_apports`) : ce que ses
/// paies apportent a l'annee ne se lit pas encore.
pub(crate) fn sans_apports(racine: &std::path::Path, mois: Mois) -> R<bool> {
    Ok(stock::fichiers_dans(racine, Dossier::Paies)?.contains(&mois) && !stock::fichiers_dans(racine, Dossier::Apports)?.contains(&mois))
}

/// LE FICHIER DES APPORTS DE `mois` S'ECRIT depuis ses paies telles qu'elles sont ecrites (`ecrire_les_apports`), s'il
/// a des paies : la marche d'apres la mise a jour (`etats::apres_une_mise_a_jour`), apres avoir donne son apport a
/// chaque page qui n'en avait pas.
pub(crate) fn completer_les_apports(racine: &std::path::Path, mois: Mois) -> R<()> {
    match fichier(racine, mois)? {
        Some(f) => ecrire_les_apports(racine, &f),
        None => Ok(()),
    }
}

/// LES VERSEMENTS DE RAPPELS DE `mois` DU SALARIE `salarie`, lus dans le fichier des apports (`FichierDesApports`), sans
/// relire les paies du mois : le numero du contrat de chacun et son versement, dans l'ordre du fichier.
pub(crate) fn versements_du_salarie(racine: &std::path::Path, mois: Mois, salarie: &droit::contexte::IdSalarie) -> R<Vec<(crate::numeros::NumeroContrat, crate::rappel::Versement)>> {
    Ok(stock::lire_dans::<FichierDesApports>(racine, mois)?
        .iter()
        .flat_map(|f| f.apports.iter())
        .filter(|e| e.salarie == *salarie)
        .filter_map(|e| e.versement.clone().map(|v| (e.numero.clone(), v)))
        .collect())
}

/// LE VERSEMENT DE RAPPELS DE `mois` DU CONTRAT DE `o` (`rappel::Versement`), s'il en a un.
pub fn versement(racine: &std::path::Path, o: &Objet, mois: Mois) -> R<Option<crate::rappel::Versement>> {
    Ok(dans_l_entree(racine, o, mois, |e| e.versement.clone())?.flatten())
}

/// L'ECRITURE DU VERSEMENT DE RAPPELS de `mois` du contrat de `o` (`None` : il s'efface).
pub(crate) fn poser_le_versement(racine: &std::path::Path, o: &Objet, mois: Mois, v: Option<crate::rappel::Versement>) -> R<()> {
    ecrire(racine, o, mois, |e| e.versement = v)
}

/// LES VERSEMENTS DE RAPPELS DE `mois` (`rappel::Versement`) : le salarie et le numero du contrat de chacun, dans l'ordre
/// du fichier.
pub fn versements_du_mois(racine: &std::path::Path, mois: Mois) -> R<Vec<(droit::contexte::IdSalarie, crate::numeros::NumeroContrat, crate::rappel::Versement)>> {
    Ok(fichier(racine, mois)?
        .iter()
        .flat_map(|f| f.paies.iter())
        .filter_map(|e| e.versement.clone().map(|v| (e.salarie.clone(), e.numero.clone(), v)))
        .collect())
}

/// LA VERSION `n` DE L'ENGAGEMENT `o` DEVIENT PASSEE, remplacee par les chapitres `nouveaux` : elle ne garde sa paie que
/// dans les mois ou elle change, sous son numero (`versions`), ou qu'elle n'en avait pas la ou la suivante en a une
/// (`sans`). Ailleurs, rien ne s'ecrit : sa paie est celle de la suivante (`de_la_version`). Un mois dont elle garde deja
/// la sienne ne change pas.
pub(crate) fn garder_la_version(racine: &std::path::Path, o: &Objet, n: VersionDeLEngagement, nouveaux: &BTreeMap<Mois, Chapitre>) -> R<()> {
    let mois: BTreeSet<Mois> = mois_ecrits(racine, o)?.into_iter().chain(nouveaux.keys().copied()).collect();
    for m in mois {
        if dans_l_entree(racine, o, m, |e| e.garde_la_sienne(n))? == Some(true) {
            continue;
        }
        let avant = chapitre(racine, o, m)?;
        // Une page qui ne se lit plus, et que son calcul n'a pas refaite, reste a sa version telle quelle.
        if let Some(page) = avant.as_ref().and_then(Chapitre::illisible) {
            ecrire(racine, o, m, |e| {
                e.illisibles.insert(n, page.clone());
            })?;
            continue;
        }
        let avant = avant.as_ref().and_then(Chapitre::ecrite);
        if avant == nouveaux.get(&m).and_then(Chapitre::ecrite) {
            continue;
        }
        let avant = avant.cloned();
        ecrire(racine, o, m, |e| match avant {
            Some(p) => {
                e.versions.insert(n, p);
            }
            None => {
                e.sans.insert(n);
            }
        })?;
    }
    Ok(())
}

/// Les paies de l'engagement `o`, presentes et passees, s'effacent de tous ses mois.
pub(crate) fn effacer(racine: &std::path::Path, o: &Objet) -> R<()> {
    for m in mois_ecrits(racine, o)? {
        ecrire(racine, o, m, |e| {
            e.presente = None;
            e.versions.clear();
            e.illisibles.clear();
        })?;
    }
    Ok(())
}
