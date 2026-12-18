//! L'ENVELOPPE D'UNE ROUTE : la forme, declaree une fois, de ce qu'une route recoit (`Demande`, `Charge`), de ce qu'elle
//! rend (`Rendu`, que sa forme `Dite` ecrit) et de ce qu'elle refuse (`Refus`), et la reponse que l'ecran
//! (`/api/<route>`) et le LLM (`moteur route`) lisent, la meme (`Reponse`).
//!
//! A la porte : la demande se lit en sa forme, la charge en celle de sa route (`Charge::lire`), ce que la route rend
//! s'ecrit une fois (`Rendu::de`), la reponse une fois (`Reponse::en_json`).
//!
//! LA REPONSE :
//! - rendue : `{"ok": true, "relire": …, "resultat": {"phrase": "…", …}}` ;
//! - refusee : `{"ok": false, "relire": …, "refus": {"classe": "Manque", "phrase": "…", "corriger": "…", "a_part": {…}}}`.
//!
//! `relire` dit que la route a pu changer la compagnie, et que ce qu'on en a lu avant elle se relit : toute route dont
//! la fiche ecrit ou engage, quelle que soit son issue (un refus, un apercu, un enregistrement qui ne change rien n'ont
//! rien ecrit, mais la route aurait pu) ; et une lecture qui a ecrit au journal des envois (un releve qui range des
//! retours). Ce qui s'est ecrit, la phrase le dit. L'ecran oublie alors ce qu'il a lu. La `classe` d'un refus est un mot du logiciel (`socle::echec::Classe`), absente pour un refus ordinaire ;
//! `corriger`, ce que la fiche de la route dit de corriger pour cette classe, quand elle le dit ; `a_part`, ce que le
//! refus porte hors de sa phrase (un chemin, une cle, l'etat d'un mois, les anomalies d'une fiche, et `redire`, le geste
//! qui ouvre la demande quand une valeur d'une fiche attend d'etre saisie de nouveau : `socle::echec::APart`,
//! `redire::refus_d_attente`).
//!
//! LA PORTE DU MOTEUR, SANS JSON A ELLE : la demande, la charge et le rendu passent la porte en objets du socle
//! (`socle::forme::Objet`), qui ne se lisent qu'en une forme ; ce que l'enveloppe en lit a cote de la forme de la route
//! (le mot de passe et le mois d'une charge, la phrase d'un rendu et les phrases qu'il porte, pour les controler a la
//! porte : `Rendu::phrases`) se lit aussi en sa forme. Une route lit sa charge en sa forme et rend la sienne.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use socle::echec::{erreur, Classe, Echec, Lieu, R};
use socle::forme::{Masque, Objet, PhrasesRendues};
pub use socle::texte::Phrase;

use super::catalogue::{self, Route};

/// La cle de la charge ou la page et le LLM portent le mot de passe du logiciel tape pour la route. Il est a
/// l'enveloppe, pas a la route : la route le lit par `Charge::mot_de_passe`, sa structure ne le porte pas ; sa
/// declaration le dit (`charge! { motdepasse = … ; … }`).
pub(crate) const MOT_DE_PASSE: &str = "motdepasse";

/// Le mot de passe tape, tel que l'enveloppe le lit : un texte, ou rien.
pub(crate) type MotDePasseTape = Option<socle::secret::Secret>;

// ------------------------------------------------------------------------------------------------- la demande

/// LA DEMANDE DE `moteur route`, sur l'entree standard : la route, par son nom, et sa charge (un objet, `{}` pour une
/// route qui ne prend rien). La page, elle, nomme la route dans l'adresse (`/api/<route>`) et envoie la charge seule.
pub struct Demande {
    pub route: Route,
    pub charge: Charge,
}

/// La demande telle qu'elle s'ecrit : la route en texte, lue ensuite (`Route::lire`), pour que son refus soit le sien.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct DemandeEcrite {
    route: String,
    charge: Charge,
}

impl Demande {
    /// La demande ecrite `texte` : un refus si ce n'est pas du JSON (`DemandeIllisible`), si elle n'a pas sa forme
    /// (`MalFormee`), ou si elle nomme une route qui n'existe pas (`RouteInconnue`, le nom a part).
    pub fn lire(texte: &str) -> R<Demande> {
        const MAL_FORMEE: &str = "La demande est mal formée : elle porte sa route et sa charge.";
        let o = Objet::du_texte(texte, "La demande ne se lit pas : ce n'est pas du JSON.", MAL_FORMEE)?;
        let d: DemandeEcrite = o.lire(&[], MAL_FORMEE).map_err(|m| m.reclasser(Classe::MalFormee))?;
        Ok(Demande { route: route_nommee(&d.route)?, charge: d.charge })
    }
}

/// La route nommee `nom`, ou le refus d'un nom qui n'est celui d'aucune route (`route_inconnue`).
pub fn route_nommee(nom: &str) -> R<Route> {
    Route::lire(nom).ok_or_else(|| route_inconnue(nom))
}

/// Le refus d'une demande qui n'est pas du JSON : ce que le lecteur a dit va a part.
#[track_caller]
fn illisible(detail: String) -> Echec {
    Echec { a_part: Some(Lieu { detail: Some(detail), ..Lieu::default() }.into()), ..erreur(Classe::DemandeIllisible, "La demande ne se lit pas : ce n'est pas du JSON.") }
}

/// Le refus d'un nom qui n'est celui d'aucune route servie ici : le nom va a part.
pub fn route_inconnue(nom: &str) -> Echec {
    APart { route: Some(nom.to_string()), ..APart::default() }.refus(erreur(Classe::RouteInconnue, catalogue::ROUTE_INCONNUE))
}

// ------------------------------------------------------------------------------------------------- la charge

/// LA CHARGE D'UNE ROUTE, telle qu'elle arrive a la porte : un objet, qui ne se lit qu'en la forme de sa route
/// (`lire`). Le mot de passe du logiciel qu'elle porte est a l'enveloppe (`mot_de_passe`). Elle s'ecrit telle qu'elle
/// est arrivee (l'exemple d'une fiche, au catalogue).
#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct Charge {
    objet: Objet,
    /// Le mot de passe que l'objet porte, lu une fois en sa forme a l'entree (`MotDePasseDeLaCharge`).
    #[serde(skip)]
    mot_de_passe: Option<socle::secret::Secret>,
}

/// LE MOT DE PASSE DE L'ENVELOPPE, seul, lu en sa forme : un texte, ou rien. Un texte vide n'est pas un mot de passe : la
/// boite de la page l'envoie vide quand personne n'a tape.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MotDePasseDeLaCharge {
    motdepasse: MotDePasseTape,
}

impl<'de> Deserialize<'de> for Charge {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Charge, D::Error> {
        Charge::de_l_objet(Objet::deserialize(d)?).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}

/// Le refus d'une charge qui n'est pas un objet.
const CHARGE_MAL_FORMEE: &str = "La demande est mal formée : sa charge est un objet {…}.";

impl Charge {
    /// LA CHARGE QU'EST L'OBJET `objet` : son mot de passe lu en sa forme (`MotDePasseDeLaCharge`), puis retire de l'objet
    /// (la charge s'ecrit et se montre sans lui : il ne vit plus que dans `mot_de_passe`) ; une autre valeur
    /// qu'un texte a `motdepasse` la refuse (`MalFormee`).
    #[track_caller]
    fn de_l_objet(mut objet: Objet) -> R<Charge> {
        let lu: MotDePasseDeLaCharge = objet.lire_cles(&[MOT_DE_PASSE], "La demande est mal formée : le mot de passe est un texte.").map_err(|m| m.reclasser(Classe::MalFormee))?;
        objet.retirer(MOT_DE_PASSE);
        Ok(Charge { objet, mot_de_passe: lu.motdepasse.filter(|m| !m.devoiler().is_empty()) })
    }

    /// La charge d'une route qui ne prend rien : `{}`.
    pub fn vide() -> Charge {
        Charge { objet: Objet::sans_cle(), mot_de_passe: None }
    }

    /// La charge ecrite depuis sa forme `t` : ce qu'une route du moteur demande a une autre (la veille a l'ouverture).
    pub fn de_forme<T: Serialize>(t: &T) -> R<Charge> {
        Charge::de_l_objet(socle::ecriture::en_objet(t).ok_or_else(|| erreur(Classe::MalFormee, CHARGE_MAL_FORMEE))?)
    }

    /// La charge ecrite en texte (le corps d'une demande de la page ; vide : `{}`), ou le refus de la demande illisible.
    pub fn du_texte(corps: &[u8]) -> R<Charge> {
        if corps.is_empty() {
            return Ok(Charge::vide());
        }
        let texte = std::str::from_utf8(corps).map_err(|e| illisible(e.to_string()))?;
        Charge::de_l_objet(Objet::du_texte(texte, "La demande ne se lit pas : ce n'est pas du JSON.", CHARGE_MAL_FORMEE)?)
    }

    /// LA CHARGE LUE EN SA FORME `T` (`serde`, `deny_unknown_fields`), sans le mot de passe de l'enveloppe : une cle que
    /// la forme ne connait pas, une cle qui manque, une valeur qui ne se lit pas la refusent (`MalFormee`), la cle
    /// fautive a part ; une valeur qui ne se lit pas porte sa case et la raison (`socle::echec::CaseRefusee`), dont la
    /// route fait sa phrase (`case_nommee`) ; rien ne s'ecrit. Une charge est une saisie : le texte de chaque notion se
    /// range d'abord dans sa forme, comme la saisie d'une fiche (`socle::forme::lire_saisie`).
    pub fn lire<T: DeserializeOwned>(&self) -> R<T> {
        self.objet.lire_saisie(&[MOT_DE_PASSE], "La demande est mal formée.").map_err(|m| self.a_la_porte(m))
    }

    /// UNE FAUTE A LA PORTE DE LA CHARGE : une demande mal formee (`MalFormee`). La case que la charge ecrit vide (nulle,
    /// un texte blanc : `socle::forme::Objet::ecrite_vide`) le dit a part (`CaseRefusee::ecrite_vide`) : si la charge de
    /// la route l'exige (son type n'est pas `Option`), la route en fait une saisie a finir (`crate::case_nommee`).
    fn a_la_porte(&self, m: Echec) -> Echec {
        use socle::echec::{APart, CaseDeLaSaisie};
        let m = m.reclasser(Classe::MalFormee);
        match m.a_part {
            Some(APart::Case(mut c)) => {
                c.ecrite_vide = matches!(&c.case, CaseDeLaSaisie::Cle(k) if self.objet.ecrite_vide(k));
                Echec { a_part: Some(APart::Case(c)), ..m }
            }
            _ => m,
        }
    }

    /// LA CHARGE LUE EN SA FORME `T` comme `lire`, mais en douceur pour ses cases tapees, `douces` (d'une seule valeur)
    /// et `en_rangees` (des listes de rangees) : une valeur qui ne s'y lit pas s'ecarte seule, avec sa rangee, et le
    /// reste se lit (`socle::forme::Objet::lire_saisie_en_ecartant`) ; la route dit sous la case quoi corriger. Une page
    /// ou l'on tape tout en continu ne se vide pas pour une case ; une charge mal formee refuse comme `lire`.
    pub fn lire_en_ecartant<T: DeserializeOwned>(&self, douces: &[&str], en_rangees: &[socle::forme::RangeesDouces<'_>]) -> R<socle::forme::SaisieDouce<T>> {
        self.objet.lire_saisie_en_ecartant(&[MOT_DE_PASSE], douces, en_rangees, "La demande est mal formée.").map_err(|m| self.a_la_porte(m))
    }

    /// LA CHARGE LUE EN SA FORME `T` comme `lire`, sauf sa cle `cle_du_jour`, et le jour du mois que celle-ci dit, lu une
    /// fois dans le mois que la forme porte (`mois_de`) : le numero d'un jour n'existe qu'ecrit
    /// (`socle::forme::Objet::jour_du_mois`). Absent ou nul, aucun jour ; un jour qui n'est pas de ce mois se refuse a sa
    /// case, comme toute valeur qui ne se lit pas.
    pub fn lire_avec_le_jour<T: DeserializeOwned>(&self, cle_du_jour: &str, mois_de: impl Fn(&T) -> socle::mois::Mois) -> R<(T, Option<socle::date::Jour>)> {
        let t: T = self.objet.lire_saisie(&[MOT_DE_PASSE, cle_du_jour], "La demande est mal formée.").map_err(|m| self.a_la_porte(m))?;
        let jour = self.objet.jour_du_mois(cle_du_jour, mois_de(&t), "La demande est mal formée.").map_err(|m| m.reclasser(Classe::MalFormee))?;
        Ok((t, jour))
    }

    /// Le mot de passe du logiciel tape pour cette route, s'il est donne (un texte non vide).
    pub fn mot_de_passe(&self) -> Option<&socle::secret::Secret> {
        self.mot_de_passe.as_ref()
    }

    /// LE MOIS DE LA CHARGE, s'il est donne : une route qui porte un mois se sert sous la configuration de ce mois
    /// (`Contexte::du_mois`). Un mois qui ne se lit pas refuse la route (`Illisible`), rien ne s'ecrit.
    pub fn mois(&self) -> R<Option<socle::mois::Mois>> {
        /// Le mois de la charge, seul, lu par sa forme : absent ou `null`, la charge n'en porte pas.
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct MoisDeLaCharge {
            mois: Option<socle::mois::Mois>,
        }
        self.objet
            .lire_cles::<MoisDeLaCharge>(&["mois"], "Le mois de la demande ne se lit pas : il s'écrit AAAA-MM, de 01 à 12.")
            .map(|l| l.mois)
            .map_err(|e| e.reclasser(Classe::Illisible))
    }

    /// LES SEULES CLES `cles` DE LA CHARGE, LUES EN LEUR FORME `T` (`socle::forme::Objet::lire_cles`) : ce que le banc
    /// d'essai lit d'une charge, quelle que soit sa route (les pieces qu'elle nomme, `scenario`).
    #[cfg(feature = "atelier")]
    pub(crate) fn lire_cles<T: DeserializeOwned>(&self, cles: &[&str]) -> R<T> {
        self.objet.lire_cles(cles, "La demande est mal formée.").map_err(|m| m.reclasser(Classe::MalFormee))
    }

    /// La charge qui porte le texte `texte` a `cle` (le rejeu d'un scenario y nomme la piece qu'il a posee).
    pub(crate) fn poser_texte(&mut self, cle: &str, texte: String) {
        self.objet.poser_texte(cle, texte);
    }

    /// LA CHARGE SANS AUCUN MOT DE PASSE TAPE : la valeur de toute cle `motdepasse…` qui porte un texte, a toute
    /// profondeur, et celle de chaque case que la charge de `route` declare mot de passe (`cases_secretes`), vides. Un
    /// scenario du banc la garde ainsi (l'enregistreur, dans l'atelier seulement).
    #[cfg(feature = "atelier")]
    pub(crate) fn sans_les_mots_de_passe(&self, route: Route) -> Charge {
        let mut objet = self.objet.vider_les_textes(MOT_DE_PASSE);
        for s in cases_secretes(route) {
            if objet.cles().contains(&s) {
                objet.poser_texte(s, String::new());
            }
        }
        Charge { objet, mot_de_passe: None }
    }

    /// LA CHARGE D'UN PROGRAMME (`moteur route` : un LLM, un script) SANS SES SECRETS : aucun secret ne s'y lit. Le mot
    /// de passe du logiciel de toute route, et chaque case que la charge de `route` declare mot de passe
    /// (`cases_secretes`), en sont retires ; la route les demande alors elle-meme a un humain.
    pub(crate) fn sans_les_secrets(&mut self, route: Route) {
        self.mot_de_passe = None;
        for s in cases_secretes(route) {
            self.objet.retirer(s);
        }
    }

    /// LA CHARGE TELLE QU'ELLE SE NOTE (le fil, l'incident d'un refus : ce qui part a l'editeur ; ni nom, ni NIR, ni
    /// IBAN, ni courriel) : chaque case que la charge de `route` declare mot de passe (`cases_secretes`) y est masquee,
    /// quel que soit son nom ; le mot de passe du logiciel n'y est deja pas (`mot_de_passe`, que la charge n'ecrit pas).
    /// Chaque autre cle ne garde que sa forme (`masque::masquer` : lettres en `X`, chiffres en `9`, la ponctuation et la
    /// longueur) la ou elle peut designer une personne, par le meme masque que la valeur illisible d'une fiche
    /// (`routes::non_lus`). Une valeur que son type refuse peut tout porter, et part entiere, quelle que soit sa forme ;
    /// une valeur qu'il lit, selon son type : les changements d'une fiche, chacun lu dans le type de la fiche, valeur par
    /// valeur selon sa case (`fiches::masque_du_changement` : un code en clair, sinon la sorte de la case) ; ceux d'une
    /// carte, chacun lu dans le type d'un changement, selon le type de leur case (`Forme::masque_de_la_case`) ; un autre
    /// champ, lu dans son type (`ChampDuType::lu`), selon ce qu'il declare (`declaration::MasqueDuType` : un code en
    /// clair, un objet cle par cle, sinon sa forme). Une cle que la charge ne declare pas se masque entiere. C'est le seul
    /// masque d'une charge : ce qui en part (`socle::forme::ObjetMasque`) ne repasse pas par le nom de ses cles a la
    /// frontiere. La table des fiches qui ne dit pas une case refuse : la panne remonte, rien ne part a moitie masque.
    /// Un texte qu'un type ouvert lit (la cle d'un spectacle, un code de rubrique, un numero de contrat) part en clair si la
    /// compagnie `racine` l'a deja sous ce nom (`masque::connue`), entier sinon. Elle se masque une fois, sous le geste de
    /// la route, et voyage dans sa reponse (`Reponse::charge_notee`).
    pub(crate) fn a_noter(&self, route: Route, racine: &std::path::Path) -> R<socle::forme::ObjetMasque> {
        let champs: Vec<&'static crate::declaration::ChampDuType> = catalogue::FICHES.iter().flat_map(|l| l.iter()).filter(|f| f.route == route).flat_map(|f| f.charge.champs.iter()).collect();
        // La fiche que la charge nomme : ses changements se lisent dans sa table. Un nom qui ne se lit pas (`Err`) ou qu'elle
        // ne donne pas ne dit aucune table : chaque valeur qui en depend se masque entiere (ci-dessous) ; la route, elle,
        // refuse ce nom.
        let fiche: R<Option<droit::fiche::NomDeFiche>> = self.objet.lire_une("nom", "la fiche");
        let de_la_cle = |cle: &str| -> R<Masque> {
            let Some(c) = champs.iter().find(|c| c.champ.nom == cle) else { return Ok(Masque::Entier) };
            Ok(match c.champ.forme {
                // Deja masquee, par son nom (ci-dessous).
                catalogue::Forme::MotDePasse => Masque::Clair,
                _ if c.fiche => match &fiche {
                    Ok(Some(f)) => Masque::ParCase {
                        lu: crate::fiches::changement_lu(*f),
                        connue: |case| droit::fiche::CaseDeFiche::lire(case).is_some(),
                        de_la_case: {
                            let f = *f;
                            Box::new(move |case| match droit::fiche::CaseDeFiche::lire(case) {
                                Some(case) => crate::fiches::masque_du_changement(f, case),
                                None => Ok(Masque::Entier),
                            })
                        },
                    },
                    Ok(None) | Err(_) => Masque::Entier,
                },
                // La cle d'une fiche : celle d'un spectacle, lue comme telle, en clair si la compagnie a ce spectacle ;
                // toute autre (un salarie, une fiche que la charge ne nomme pas lisiblement), entiere.
                _ if matches!(c.masque, crate::declaration::MasqueDuType::CleDeLaFiche) => match &fiche {
                    Ok(Some(droit::fiche::NomDeFiche::Spectacle)) => Masque::SiLisible {
                        lu: socle::forme::se_lit::<Option<droit::contexte::IdSpectacle>>,
                        si_lue: Box::new(Masque::SiConnue(socle::forme::Connue::Spectacle)),
                    },
                    Ok(Some(droit::fiche::NomDeFiche::Salarie | droit::fiche::NomDeFiche::Entreprise) | None) | Err(_) => Masque::Entier,
                },
                _ if c.carte => Masque::ParCase {
                    lu: engagement::carte::Changements::UN_SE_LIT,
                    connue: |case| engagement::saisie::Champ::TOUS.iter().any(|c| c.nom() == case),
                    de_la_case: Box::new(|case| {
                        Ok(engagement::saisie::Champ::TOUS.iter().find(|c| c.nom() == case).map_or(Masque::Entier, |c| catalogue::Forme::masque_de_la_case(*c).masque()))
                    }),
                },
                _ => Masque::SiLisible { lu: c.lu, si_lue: Box::new(c.masque.masque()) },
            })
        };
        let mut objet = self.objet.masquer(&de_la_cle, &crate::masque::masquer, &|c, nom| crate::masque::connue(racine, c, nom))?;
        for s in cases_secretes(route) {
            objet.taire(s, SECRET_MASQUE);
        }
        Ok(objet)
    }
}

/// Ce qu'une case mot de passe devient dans ce qui se note.
const SECRET_MASQUE: &str = "(masqué)";

/// LES CASES SECRETES DE LA CHARGE DE `route` : celles que sa declaration dit mot de passe (`Forme::MotDePasse`, le
/// type `socle::secret::Secret`).
fn cases_secretes(route: Route) -> impl Iterator<Item = &'static str> {
    catalogue::FICHES
        .iter()
        .flat_map(|l| l.iter())
        .filter(move |f| f.route == route)
        .flat_map(|f| f.charge.champs.iter())
        .filter(|c| c.champ.forme == catalogue::Forme::MotDePasse)
        .map(|c| c.champ.nom)
}

// ------------------------------------------------------------------------------------------------- la porte

/// CE QU'UNE ROUTE BRANCHEE RECOIT DE LA PORTE, a cote de sa charge : la route servie, la compagnie sous la
/// configuration du mois de la charge (`Charge::mois`), et les options de la commande (`--racine`, `--date`).
pub struct Porte<'a> {
    pub route: Route,
    pub ctx: &'a droit::contexte::Contexte,
    pub options: &'a Options,
}

/// LES OPTIONS D'UNE COMMANDE, a cote de sa demande : la compagnie (`--racine`) et l'aujourd'hui de la route (`--date`).
/// La fenetre pose toujours la compagnie ; `moteur route` les lit de sa ligne de commande (`service::options`).
#[derive(Clone, Debug)]
pub struct Options {
    /// La compagnie nommee. Sans elle, `PUPPETPAIE_DONNEES` (`moteur route` lance a la main ou par un test), sinon le
    /// dossier du code (`service::racine_de`) ; une route de l'installation se sert alors sur celle du programme.
    pub racine: Option<std::path::PathBuf>,
    /// Le jour de la route : celui du contexte, et celui de l'horloge qui date ce qu'elle ecrit. Sans lui, aujourd'hui.
    pub date: Option<socle::date::Jour>,
    /// Ce qui tient la compagnie et la lache quand la route va remplacer son dossier (`LacherLaCompagnie`) : la fenetre
    /// seule le pose ; en ligne de commande, rien ne la tient.
    pub lacher: Option<LacherLaCompagnie>,
    /// La route est servie par `moteur route` (`service::commande`) : rien ne la relit apres elle, un geste qui dure (une
    /// fictive qui se telecharge) s'y attend jusqu'a sa fin ; la fenetre, elle, relit la route jusqu'a `fini`.
    pub au_terminal: bool,
}

impl Options {
    /// Les options d'une route servie sans compagnie (l'accueil, un message au developpeur depuis l'accueil).
    pub fn sans_compagnie() -> Options {
        Options { racine: None, date: None, lacher: None, au_terminal: false }
    }

    /// Les options d'une route servie sur la compagnie `racine`, au jour de l'horloge.
    pub fn de_la_compagnie(racine: &std::path::Path) -> Options {
        Options { racine: Some(racine.to_path_buf()), date: None, lacher: None, au_terminal: false }
    }
}

/// CE QUI TIENT UNE COMPAGNIE OUVERTE ET LA LACHE (la fenetre : sa veille, ses envois en fond, son
/// journal), passe a la route par ses options, quand la route remplace le dossier de la compagnie sous elle
/// (`drive-prendre-la-main`, `compagnie::recuperation::recuperer`). La route l'appelle une fois tout pret, juste avant ;
/// qui l'a pose sait ainsi qu'il doit rouvrir la compagnie.
#[derive(Clone)]
pub struct LacherLaCompagnie(std::sync::Arc<dyn Fn(&std::path::Path) -> R<()> + Send + Sync>);

impl LacherLaCompagnie {
    pub fn nouveau(f: impl Fn(&std::path::Path) -> R<()> + Send + Sync + 'static) -> LacherLaCompagnie {
        LacherLaCompagnie(std::sync::Arc::new(f))
    }

    /// Lache la compagnie `racine` ; un refus remonte, et rien n'a ete remplace.
    pub fn lacher(&self, racine: &std::path::Path) -> R<()> {
        (self.0)(racine)
    }
}

impl std::fmt::Debug for LacherLaCompagnie {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LacherLaCompagnie")
    }
}

// ------------------------------------------------------------------------------------------------- ce qu'une route rend

/// Ce qu'une route qui enregistre ne refuse jamais : enregistrer sans rien changer, qui n'ecrit rien.
pub(crate) const RIEN_N_A_CHANGE: &str = "Rien n'a changé : rien n'est écrit.";

/// LA NOTE D'UN ENREGISTREMENT (`enregistre_dit` d'`enregistrer-saisie` et d'`enregistrer-fiche`), que la page montre
/// telle quelle sous « Enregistrer » : l'heure du moteur quand il a ecrit (`enregistre_a`), pas celle du navigateur (au
/// banc, le temps est simule) ; sinon que rien n'a change.
pub(crate) fn enregistre_dit(enregistre_a: Option<socle::paris::Moment>) -> String {
    match enregistre_a {
        Some(a) => format!("Enregistré à {}", socle::paris::ecrit::heure_minute(a, ":")),
        None => RIEN_N_A_CHANGE.to_string(),
    }
}

/// CE QU'UNE ROUTE BRANCHEE REND : une forme `serde`, qui porte la phrase que l'ecran affiche et que
/// `moteur route --texte` imprime. Chaque reponse en a une ; la forme la dit (`phrase`), l'enveloppe la verifie.
pub trait Dite: Serialize {
    fn phrase(&self) -> &Phrase;
}

/// LE RENDU D'UNE ROUTE, ecrit en JSON une fois, a la porte : un objet dont la `phrase` est en tete, et les phrases
/// qu'il porte, lues une fois en leur forme (`PhrasesRendues`).
#[derive(Clone, Debug)]
pub struct Rendu {
    objet: Objet,
    phrase: Phrase,
    phrases: PhrasesRendues,
}

/// La phrase d'un rendu, seule, lue en sa forme : un texte, exige.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PhraseDuRendu {
    phrase: Phrase,
}

impl Rendu {
    /// Ce qu'une route branchee rend (`Dite`), ecrit, puis relu : sa `phrase` (un texte non vide) et les phrases qu'il
    /// porte (`PhrasesRendues`). Une phrase vide ou absente, une phrase qui n'a pas sa forme sont un defaut du logiciel :
    /// la route le refuse.
    pub fn de<T: Dite>(t: &T) -> R<Rendu> {
        const SANS_PHRASE: &str = "Défaut du logiciel : la route n'a pas rendu de phrase.";
        if t.phrase().est_vide() {
            return Err(erreur(Classe::DefautDuLogiciel, SANS_PHRASE));
        }
        let objet = socle::ecriture::en_objet(t).ok_or_else(|| erreur(Classe::DefautDuLogiciel, "Défaut du logiciel : la route a rendu autre chose qu'un objet."))?;
        let ecrite: PhraseDuRendu = objet.lire_cles(&["phrase"], SANS_PHRASE).map_err(|m| m.reclasser(Classe::DefautDuLogiciel))?;
        if ecrite.phrase.est_vide() {
            return Err(erreur(Classe::DefautDuLogiciel, SANS_PHRASE));
        }
        let phrases = objet.lire(&[], "Défaut du logiciel : une phrase que la route rend n'est pas un texte.").map_err(|m| m.reclasser(Classe::DefautDuLogiciel))?;
        Ok(Rendu { objet, phrase: ecrite.phrase, phrases })
    }

    /// Les phrases qu'il porte, a toute profondeur (`PhrasesRendues`).
    pub fn phrases(&self) -> &PhrasesRendues {
        &self.phrases
    }

    /// Sa phrase (celle que la reponse porte).
    pub fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Ce qu'une route branchee rend, ecrit (`Rendu::de`) : la fin de chaque bras de son module.
pub fn en_json<T: Dite>(t: T) -> R<Rendu> {
    Rendu::de(&t)
}

// ------------------------------------------------------------------------------------------------- ce qu'elle refuse

/// LE REFUS D'UNE ROUTE, tel que l'ecran et le LLM le lisent : sa classe (absente pour un refus ordinaire), sa phrase
/// en mots, ce que la fiche de la route dit de corriger pour cette classe, et ce qu'il porte a part.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refus {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub classe: Option<Classe>,
    pub phrase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corriger: Option<String>,
    /// Absent quand le refus ne porte rien a part.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub a_part: Option<APart>,
    /// OU SON ECHEC EST NE (`socle::echec::Naissance`), pour l'incident qui le note (`filet::noter_le_refus`) ; ni la page
    /// ni le LLM ne le lisent. Aucun : un refus de la fenetre, qui n'est pas ne d'un echec (`Refus::nouveau`), ou relu.
    #[serde(skip)]
    pub ne: Option<socle::echec::Naissance>,
    /// LA PANNE D'UN TIERS QU'IL EST (`socle::echec::PanneDUnTiers`), prise a son echec : le journal des incidents la
    /// juge (`filet::RefusANoter`) ; ni la page ni le LLM ne la lisent (son statut est aussi a part). Aucune : il n'est
    /// pas la panne d'un tiers.
    #[serde(skip)]
    pub tiers: Option<socle::echec::PanneDUnTiers>,
    /// LA CASE TAPEE QU'IL REFUSE (`socle::echec::CaseRefusee`), prise a son echec : ce qui part a l'editeur refait sa
    /// phrase et sa raison, ce qui a ete tape masque (`pour_l_editeur`) ; ni la page ni le LLM ne la lisent. Aucune : il
    /// ne refuse pas une case tapee, ou il est relu.
    #[serde(skip)]
    pub case: Option<socle::echec::CaseRefusee>,
    /// SA PHRASE, QUAND ELLE CITE CE QUI A ETE TAPE (`APart::refus_qui_cite`, prise a ce qu'il porte a part) : ce qui
    /// part a l'editeur la redit valeur masquee (`pour_l_editeur`) ; ni la page ni le LLM ne la lisent.
    #[serde(skip)]
    pub citee: Option<socle::forme::PhraseQuiCite>,
}

/// CE QU'UN REFUS PORTE A PART : ce que la couche qui refuse a mis hors de la phrase, porte par le refus
/// (`socle::echec::APart`), en sa forme : celle du socle (`socle::echec::Lieu` : un chemin, un fichier, une cle, un
/// detail), ou celle de la couche qui refuse. Cette forme-ci les reunit toutes, chaque case une fois : la porte la lit
/// entiere, la rend, la fenetre l'ouvre, le LLM la lit. Une cle qu'aucune couche n'ecrit la refuse : c'est un defaut du
/// logiciel (`Refus::de`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct APart {
    /// Un chemin : un fichier ou un dossier de la compagnie ou du poste (le socle, `engagement::stock`,
    /// le modele d'un contrat).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) chemin: Option<String>,
    /// Un fichier livre, ou celui que le refus vise (le socle, la mise a jour, le plan comptable, les natures).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fichier: Option<String>,
    /// La cle d'une donnee (le socle, le calcul d'un engagement).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) cle: Option<String>,
    /// Ce qui a ete lu, ou ce que le systeme a dit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) detail: Option<String>,
    /// Le statut HTTP d'un tiers qui a repondu en panne (`socle::echec::PanneDUnTiers`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) statut: Option<u16>,
    /// Le nom d'une route qu'aucune fiche ne porte (`route_inconnue`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) route: Option<String>,
    /// Le geste qui ouvre la demande, quand le refus attend une valeur a saisir de nouveau (`redire::la_demande`) : ce
    /// qui le dit, sa route (`valeurs-illisibles`) et sa charge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) redire: Option<crate::ecran::AOuvrir<crate::SansCharge>>,
    /// Le rang d'un engagement dans son fichier (`engagement::stock`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) rang: Option<usize>,
    /// Le condensat d'une archive alteree, et celui qu'annonce la version publiee (`compagnie::maj`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) condensat: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) attendu: Option<String>,
    /// La zone d'un export comptable trop longue (`documents::etats_compta`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) zone: Option<String>,
    /// Le format des libelles courts a poser, et combien (`documents::etats_compta`) : la page y mene.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) libelles_courts: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) nombre: Option<usize>,
    /// Le marqueur d'un modele de contrat en cause, ce qu'il faut ecrire, ou apres quoi (`documents::contrat`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) marqueur: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) a_ecrire: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) apres: Option<String>,
    /// Les anomalies d'une fiche refusee, ses erreurs et leur nombre en mots, si elles se forcent et pourquoi
    /// (`routes::fiches::ecriture::fiche_refusee`) : la boite du refus les montre.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) anomalies: Option<Vec<declarations::champs::Anomalie>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) erreurs: Option<Vec<declarations::champs::Anomalie>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) erreurs_dit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) forcable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pourquoi: Option<Vec<String>>,
    /// LA PHRASE DU REFUS, QUAND ELLE CITE CE QUI A ETE TAPE (`APart::refus_qui_cite`) : le refus de la route la prend
    /// (`Refus::citee`) ; ni la page ni le LLM ne la lisent.
    #[serde(skip)]
    pub(crate) phrase_citee: Option<socle::forme::PhraseQuiCite>,
    /// La boite d'un envoi refuse : son titre et le bouton qui la ferme (`envois::branchement::BoiteDuRefus`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) titre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fermer: Option<String>,
    /// La boite qui confirme le geste refuse, et « oui » le refait (la DSN deja partie, `gestes::depot_acte`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) confirmer: Option<crate::ecran::ConfirmerLeGeste>,
    /// Le modele de contrat dont un marqueur est en cause (`documents::contrat`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) modele: Option<String>,
    /// Le dossier ou la compagnie devait revenir, et les fichiers qui y sont deja (`compagnie::restauration`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) dossier: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fichiers: Option<Vec<String>>,
    /// Ou en est ce qui refuse un depot (`gestes::depot_acte`) : la DSN du mois, ou le test du fichier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) etat: Option<EtatAPart>,
    /// La case d'une fiche ou la page de la Configuration a remplir, quand le refus manque d'elle
    /// (`droit::fiche::CaseARemplir`), avec l'endroit en mots et le lien qui y mene.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) remplir: Option<crate::fiches::CaseARemplirVue>,
    /// Ce qu'un refus `ChapitreARecalculer` vise : le mois entier, ou la paie du mois d'un contrat
    /// (`engagement::etats::PaieARecalculer`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) paie: Option<engagement::etats::PaieARecalculer>,
}

/// L'ETAT QU'UN REFUS DE DEPOT PORTE A PART : celui de la DSN du mois (une seconde DSN normale), ou celui du test du
/// fichier (un depot reel sans test conforme). Chacun se reconnait a ses cases.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum EtatAPart {
    Dsn(compagnie::etat_dsn::EtatDsn),
    Test(Box<envois::etats::Repetition>),
}

impl APart {
    /// LE REFUS `e` QUI PORTE CECI A PART : un refus des routes porte cette forme-ci, la meme qui le relit
    /// (`APart::de`) ; ce qu'il ecrit se relit donc par construction.
    pub(crate) fn refus(self, e: Echec) -> Echec {
        Echec { a_part: Some(socle::echec::APart::forme(self)), ..e }
    }

    /// LE REFUS DE CLASSE `classe` DONT LA PHRASE `p` CITE CE QUI A ETE TAPE, et qui porte ceci a part : la personne la lit
    /// entiere ; la memoire des echecs, qui part a l'editeur avec un incident, la garde valeur masquee, comme ce que le
    /// refus de la route envoie a l'editeur (`Refus::pour_l_editeur`).
    #[track_caller]
    pub(crate) fn refus_qui_cite(self, classe: Option<Classe>, p: socle::forme::PhraseQuiCite) -> Echec {
        let e = Echec { phrase: p.dite(), ..socle::echec::noter_et(classe, p.sans_la_valeur(&crate::masque::masquer)) };
        APart { phrase_citee: Some(p), ..self }.refus(e)
    }

    /// Le refus ne porte-t-il rien a part ?
    pub(crate) fn est_vide(&self) -> bool {
        socle::ecriture::json_en_ligne(self) == "{}"
    }

    /// CE QUE LE REFUS PORTE A PART, `a` (un `Lieu`, ou la forme de la couche qui refuse), lu en cette forme-ci : ecrit
    /// une fois, relu strict. Ce qui ne s'y lit pas est refuse. La case a remplir (`droit::fiche::CaseARemplir`) se
    /// reprend typee et se rend avec son endroit (`fiches::CaseARemplirVue`) ; la paie a recalculer
    /// (`engagement::etats::PaieARecalculer`) se reprend typee ; celle-ci aussi, ce qui n'est que pour l'editeur
    /// compris (`phrase_citee`, `declarations::champs::Anomalie::citee`), que l'ecriture ne garde pas.
    fn de(e: &Echec, a: &socle::echec::APart) -> R<APart> {
        if let Some(a) = e.forme_a_part::<APart>() {
            return Ok(a.clone());
        }
        if let Some(paie) = e.forme_a_part::<engagement::etats::PaieARecalculer>() {
            return Ok(APart { paie: Some(paie.clone()), ..APart::default() });
        }
        match crate::fiches::CaseARemplirVue::du_refus(e)? {
            Some(remplir) => Ok(APart { remplir: Some(remplir), ..APart::default() }),
            None => socle::forme::relire(a, "Ce qu'un refus porte à part ne se lit pas."),
        }
    }
}

impl Refus {
    /// LE REFUS D'UNE ROUTE APPELEE DE L'INTERIEUR (la fenetre qui sert un fichier, le banc), REDEVENU L'ECHEC de qui l'a
    /// appelee : sa classe, sa phrase, ce qu'il porte a part, et l'endroit ou son echec est ne ; un refus qui n'est pas ne
    /// d'un echec (`Refus::nouveau`) nait ici. Le refus qui est la panne d'un tiers (`tiers`) la porte a part, telle que
    /// son echec la portait : `Echec::statut_du_tiers` la retrouve.
    #[track_caller]
    pub fn en_echec(self) -> Echec {
        let a_part = match (self.tiers, self.citee) {
            (Some(panne), _) => Some(socle::echec::APart::forme(panne)),
            // La phrase qui cite revient a ce qu'il porte a part, d'ou le refus suivant la reprend.
            (None, Some(p)) => Some(socle::echec::APart::forme(APart { phrase_citee: Some(p), ..self.a_part.unwrap_or_default() })),
            (None, None) => self.a_part.map(socle::echec::APart::forme),
        };
        match self.ne {
            Some(ne) => Echec { classe: self.classe, phrase: self.phrase, a_part, ne },
            None => Echec { classe: self.classe, a_part, ..socle::echec::refus(self.phrase) },
        }
    }

    /// Le refus `e` de la route `route` (aucune : la demande ne s'est pas lue) : sa phrase, ce qu'il porte a part, lu en
    /// sa forme (`APart::de`), et ce que la fiche de la route dit de corriger pour sa classe.
    ///
    /// Ce qu'il porte a part et qui ne se lit pas en sa forme (`APart`) est un defaut du logiciel : le refus le dit, sa
    /// phrase gardee, la raison a part.
    pub fn de(route: Option<Route>, e: Echec) -> Refus {
        let ne = Some(e.ne.clone());
        let tiers = e.forme_a_part::<socle::echec::PanneDUnTiers>().cloned();
        let case = e.case_refusee().cloned();
        let mut citee = None;
        let (classe, phrase, a_part) = match e.a_part.as_ref().map(|a| APart::de(&e, a)) {
            None => (e.classe, e.phrase, None),
            Some(Ok(mut a)) => {
                citee = a.phrase_citee.take();
                (e.classe, e.phrase, Some(a).filter(|a| !a.est_vide()))
            }
            Some(Err(illisible)) => (
                Some(Classe::DefautDuLogiciel),
                format!("Défaut du logiciel : ce que ce refus porte à part ne se lit pas. {}", e.phrase),
                Some(APart { detail: Some(illisible.phrase), ..APart::default() }),
            ),
        };
        let corriger = match (route, classe) {
            (Some(r), Some(c)) => catalogue::catalogue().iter().filter(|f| f.route == r).flat_map(|f| f.tous_les_refus()).find(|x| x.classe == c).map(|x| x.corriger.to_string()),
            _ => None,
        };
        Refus { classe, phrase, corriger, a_part, ne, tiers, case, citee }
    }

    /// Un refus de classe `classe`, en une phrase, sans rien a part : celui de la fenetre, avant ou autour d'une route.
    pub fn nouveau(classe: Classe, phrase: impl Into<String>) -> Refus {
        Refus { classe: Some(classe), phrase: phrase.into(), corriger: None, a_part: None, ne: None, tiers: None, case: None, citee: None }
    }

    /// SA PHRASE ET CE QU'IL PORTE A PART, TELS QU'ILS PARTENT A L'EDITEUR (l'incident, le fil) : ceux de l'ecran, ce qui a
    /// ete tape masque comme la charge (`socle::forme::PhraseQuiCite::sans_la_valeur`), la ou ils le citent : le refus
    /// d'une case tapee (sa phrase, la case nommee par la route, `case_nommee`, et sa raison a part), et celui d'une fiche
    /// (sa phrase, `citee`, et ses anomalies, `declarations::champs::Anomalie::citee`).
    pub fn pour_l_editeur(&self) -> (String, Option<APart>) {
        let Some(c) = &self.case else {
            let phrase = match &self.citee {
                Some(p) => p.sans_la_valeur(&crate::masque::masquer),
                None => self.phrase.clone(),
            };
            let masquees = |l: &Option<Vec<declarations::champs::Anomalie>>| l.as_ref().map(|l| l.iter().map(|x| x.pour_l_editeur(&crate::masque::masquer)).collect());
            let a_part = self.a_part.as_ref().map(|a| APart { anomalies: masquees(&a.anomalies), erreurs: masquees(&a.erreurs), ..a.clone() });
            return (phrase, a_part);
        };
        let raison = c.detail.sans_la_valeur(&crate::masque::masquer);
        let phrase = match &c.libelle {
            Some(l) => socle::forme::case_refusee(l, &raison),
            // La route n'a pas nomme la case : la phrase est celle de l'appel, qui ne cite rien.
            None => self.phrase.clone(),
        };
        let a_part = match &self.a_part {
            Some(a) => APart { detail: Some(raison), ..a.clone() },
            None => APart { detail: Some(raison), ..APart::default() },
        };
        (phrase, Some(a_part))
    }
}

// ------------------------------------------------------------------------------------------------- la reponse

/// LA REPONSE D'UNE ROUTE, la meme pour l'ecran et le LLM : son rendu ou son refus, et si ce qu'on avait lu de la
/// compagnie se relit.
#[derive(Clone, Debug)]
pub struct Reponse {
    relire: bool,
    issue: Result<Rendue, Refus>,
    /// SA CHARGE TELLE QU'ELLE SE NOTE (`Charge::a_noter`), masquee dans la marche de la route, sous son geste : ce que le
    /// geste a lu de la compagnie y dit les noms qu'elle connait (`masque::connue`). Ni la page ni le LLM ne la lisent ;
    /// elle ne s'ecrit pas (`ReponseEcrite`). Aucune : une reponse que la route n'a pas faite sous son geste
    /// (`charge_notee`).
    charge_notee: Option<R<socle::forme::ObjetMasque>>,
}

/// CE QU'UNE REPONSE RENDUE PORTE : l'objet de la route, et sa phrase, lue une fois a la porte (`Rendu::de`, ou la
/// relecture d'une reponse gardee) ; on ne la relit plus ensuite.
#[derive(Clone, Debug)]
struct Rendue {
    objet: Objet,
    phrase: Phrase,
}

/// La reponse telle qu'elle s'ecrit (`Reponse::en_json`).
#[derive(Serialize)]
struct ReponseEcrite<'a> {
    ok: bool,
    relire: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    resultat: Option<&'a Objet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refus: Option<&'a Refus>,
}

impl Serialize for Reponse {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        ReponseEcrite { ok: self.est_rendue(), relire: self.relire, resultat: self.resultat(), refus: self.issue.as_ref().err() }.serialize(s)
    }
}

/// La reponse telle qu'elle se relit (une lecture de l'ecran, faite par sa route : `etat_garde`) : rendue, elle porte son resultat ; refusee, son
/// refus ; jamais les deux.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReponseLue {
    ok: bool,
    relire: bool,
    resultat: Option<Objet>,
    refus: Option<Refus>,
}

impl<'de> Deserialize<'de> for Reponse {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Reponse, D::Error> {
        let r = ReponseLue::deserialize(d)?;
        let issue = match (r.ok, r.resultat, r.refus) {
            (true, Some(objet), None) => {
                let lue: PhraseDuRendu = objet.lire_cles(&["phrase"], "Une réponse rendue porte sa phrase.").map_err(|e| serde::de::Error::custom(e.phrase))?;
                Ok(Rendue { objet, phrase: lue.phrase })
            }
            (false, None, Some(refus)) => Err(refus),
            _ => return Err(serde::de::Error::custom("une réponse rendue porte son résultat (un objet), une réponse refusée son refus, et rien d'autre")),
        };
        Ok(Reponse { relire: r.relire, issue, charge_notee: None })
    }
}

impl Reponse {
    /// La reponse de la route `route` : ce qu'elle a rendu, ou son refus, sans compter le journal des envois (une
    /// lecture que le moteur garde, une route tombee).
    pub fn de(route: Route, rendu: R<Rendu>) -> Reponse {
        Reponse::du_geste(route, rendu, false)
    }

    /// La reponse de la route `route` servie : ce qu'elle a rendu, ou son refus ; `au_journal`, si elle a ecrit au
    /// journal des envois (`envois::journal::ecritures_du_fil`).
    pub fn du_geste(route: Route, rendu: R<Rendu>, au_journal: bool) -> Reponse {
        Reponse::issue_de(route, rendu.map(|r| Rendue { objet: r.objet, phrase: r.phrase }).map_err(|e| Refus::de(Some(route), e)), au_journal)
    }

    /// L'issue `issue` de la route `route`, et si elle a pu ecrire (`relire`) : la page oublie alors ce qu'elle garde de
    /// la compagnie, et c'est tout ce que cela coute. Toute route dont la fiche ecrit ou engage, quelle que soit son
    /// issue (elle a pu ecrire avant de refuser, ou de tomber) ; et une lecture qui a ecrit au journal des envois
    /// (`au_journal` : un releve qui range des retours).
    fn issue_de(route: Route, issue: Result<Rendue, Refus>, au_journal: bool) -> Reponse {
        Reponse { relire: au_journal || super::est_une_ecriture(route), issue, charge_notee: None }
    }

    /// Le refus d'une demande qui n'a pas atteint de route (illisible, mal formee, une route inconnue) : rien ne s'est
    /// ecrit.
    pub fn refusee(refus: Refus) -> Reponse {
        Reponse { relire: false, issue: Err(refus), charge_notee: None }
    }

    /// LA MEME REPONSE, QUI PORTE SA CHARGE `charge` TELLE QU'ELLE SE NOTE, masquee maintenant : dans la marche de la route
    /// `route`, sous son geste (`servir_la_route`), seul endroit qui l'appelle.
    pub(crate) fn avec_sa_charge_notee(self, route: Route, charge: &Charge, racine: &std::path::Path) -> Reponse {
        Reponse { charge_notee: Some(charge.a_noter(route, racine)), ..self }
    }

    /// LA CHARGE `charge` DE LA ROUTE `route` TELLE QU'ELLE PART A L'EDITEUR (le fil, l'incident d'un refus) : celle que la
    /// route a masquee sous son geste ; une route qui a refuse avant d'ouvrir le sien (une demande qui ne se lit pas, le
    /// logiciel qui se deplace, une route tombee) n'en porte aucune, et sa charge se masque ici, hors de tout geste : rien
    /// n'y est lu de la compagnie, aucun nom n'y est connu, et chaque texte d'un type ouvert part masque entier.
    pub fn charge_notee(&self, route: Route, charge: &Charge, racine: &std::path::Path) -> R<socle::forme::ObjetMasque> {
        match &self.charge_notee {
            Some(notee) => notee.clone(),
            None => charge.a_noter(route, racine),
        }
    }

    /// Le refus `refus` de la route `route`, deja dit (la fenetre autour de la route, un refus qu'elle rend tel quel) :
    /// `relire` suit la fiche de la route, comme pour tout refus.
    pub fn refusee_par(route: Route, refus: Refus) -> Reponse {
        Reponse::issue_de(route, Err(refus), false)
    }

    /// La route a-t-elle rendu (et non refuse) ?
    pub fn est_rendue(&self) -> bool {
        self.refus().is_none()
    }

    /// Ce que la route a rendu, s'il y a lieu.
    fn resultat(&self) -> Option<&Objet> {
        match &self.issue {
            Ok(v) => Some(&v.objet),
            Err(Refus { .. }) => None,
        }
    }

    /// Le refus, s'il y a lieu.
    pub fn refus(&self) -> Option<&Refus> {
        self.issue.as_ref().err()
    }

    /// CE QUE LA REPONSE DIT, en une phrase : celle du rendu, ou le refus ; sans rien relire.
    pub(crate) fn issue_dite(&self) -> Result<&Phrase, &Refus> {
        self.issue.as_ref().map(|r| &r.phrase)
    }

    /// LE RENDU LU EN SA FORME `T` (ce qu'une route rend, relu par le moteur qui l'a demandee : la fenetre, le banc), ou
    /// le refus. Un rendu qui n'a pas la forme attendue est un defaut du logiciel.
    pub fn lire<T: DeserializeOwned>(&self) -> Result<T, Refus> {
        match &self.issue {
            Ok(o) => o.objet.lire(&[],"Défaut du logiciel : la réponse d'une route ne se relit pas.").map_err(|m| Refus::de(None, m.reclasser(Classe::DefautDuLogiciel))),
            Err(r) => Err(r.clone()),
        }
    }

    /// LES SEULES CLES `cles` DU RENDU, LUES EN LEUR FORME `T` (`socle::forme::Objet::lire_cles`), ou le refus : ce que
    /// le banc lit d'un rendu dont la forme entiere ne se relit pas (les pas que l'horloge d'une fictive a joues). Un
    /// rendu qui ne les porte pas en leur forme est un defaut du logiciel.
    pub(crate) fn lire_cles<T: DeserializeOwned>(&self, cles: &[&str]) -> Result<T, Refus> {
        match &self.issue {
            Ok(o) => o.objet.lire_cles(cles,"Défaut du logiciel : la réponse d'une route ne se relit pas.").map_err(|m| Refus::de(None, m.reclasser(Classe::DefautDuLogiciel))),
            Err(r) => Err(r.clone()),
        }
    }

    /// Le refus, s'il y a lieu, pris ; le rendu ne se lit pas ici (`lire`).
    pub fn en_refus(self) -> Result<(), Refus> {
        match self.issue {
            Ok(_) => Ok(()),
            Err(r) => Err(r),
        }
    }

    /// La reponse en JSON, sur une ligne : ce que `moteur route` imprime et ce que `/api/<route>` rend. Un rendu et un
    /// refus sont des objets et des textes : leur ecriture ne refuse pas.
    pub fn en_json(&self) -> String {
        socle::ecriture::json_en_ligne(self)
    }

    /// `moteur route --texte` : ce que l'ecran lit de la reponse, sans la composer, et jamais du JSON. Rendue : la phrase de
    /// la route, puis les lignes de sa liste `phrases` ; refusee : sa phrase, et ce qu'il faut corriger.
    pub fn en_texte(&self, route: &str) -> String {
        let r = match &self.issue {
            Err(r) => {
                return match &r.corriger {
                    Some(c) => format!("Refus : {}\nÀ corriger : {}\n", r.phrase, c),
                    None => format!("Refus : {}\n", r.phrase),
                };
            }
            Ok(r) => &r.objet,
        };
        /// Ce que `--texte` lit d'un rendu : sa phrase, et les lignes de sa liste `phrases` quand il en porte une.
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct EnTexte {
            phrase: String,
            phrases: Option<Vec<String>>,
            ensuite: Option<crate::veille::SauvegardeQuiSuit>,
        }
        match r.lire_cles::<EnTexte>(&["phrase", "phrases", "ensuite"], "Défaut du logiciel : la réponse d'une route ne se relit pas.") {
            Ok(t) => {
                // Ce que la reponse dit suivre, que la fenetre fait d'elle-meme : en texte, la route a appeler.
                let ensuite = t.ensuite.map(|s| format!("Ensuite : la route {}.", s.route().nom()));
                std::iter::once(t.phrase).chain(t.phrases.into_iter().flatten()).chain(ensuite).map(|p| format!("{}\n", p)).collect()
            }
            Err(e) => format!("Refus : {} (route {})\n", e.phrase, route),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CHAQUE FORME QU'UNE COUCHE AU-DESSOUS DES ROUTES MET A PART D'UN REFUS SE RELIT DANS `APart` : un refus des routes
    /// porte `APart` meme (`APart::refus`), qui se relit par construction ; une couche au-dessous ne connait pas ce type
    /// et ecrit le sien, que ce test relit. Le lieu du socle (`Lieu`) et la case a remplir (`CaseARemplir`) ont leur
    /// propre lecture (`APart::de`).
    #[test]
    fn chaque_forme_a_part_des_couches_se_relit() {
        let formes = [
            socle::echec::APart::forme(envois::branchement::BoiteDuRefus { titre: "Envoi refusé", fermer: "Fermer" }),
            socle::echec::APart::forme(compagnie::restauration::FichiersDejaLa { dossier: std::path::PathBuf::from("compagnie"), fichiers: vec!["a.json".into()] }),
            socle::echec::APart::forme(compagnie::maj::Alteree { fichier: "f".into(), condensat: "c".into(), attendu: "a".into() }),
            socle::echec::APart::forme(documents::etats_paie::RienSurLaPeriode {}),
            socle::echec::APart::forme(documents::etats_compta::Zone { zone: "compte".into(), fichier: documents::plan_comptable::PLAN_COMPTABLE }),
            socle::echec::APart::forme(documents::etats_compta::APoser { libelles_courts: documents::plan_comptable::FormatDExport::Csv, nombre: 2 }),
            socle::echec::APart::forme(documents::contrat::MarqueurAPart { modele: "m".into(), marqueur: "k".into(), a_ecrire: Some("e".into()) }),
        ];
        for f in formes {
            let refus = Refus::de(None, Echec { a_part: Some(f), ..erreur(Classe::Refuse, "Refusé.") });
            assert!(refus.classe != Some(Classe::DefautDuLogiciel), "{} : {:?}", refus.phrase, refus.a_part);
        }
    }
}
