//! OU VIVENT LES ENGAGEMENTS : `engagements/AAAA-MM.json`, le fichier du mois ou chaque engagement commence. Un
//! engagement est UN objet, qu'il dure un jour ou six mois ; il n'est ecrit que la. Ses paies n'y sont pas : chacune vit dans le
//! fichier de son mois (`paies`).
//!
//! Le fichier d'un mois (`FichierDuMois`) : le mois, le cachet par defaut du mois, que le calcul lit pour chaque
//! engagement du mois, et ses engagements ; le mois ne porte rien d'autre.
//!
//! UN ENGAGEMENT ECRIT (`Ecrit`) porte sa saisie (`Saisie`) et ce que le moteur tient seul : sa validation, celle
//! qu'une modification va remplacer, ses versions passees (`etats`), pour qui son numero de contrat a ete donne
//! (`numeros`), qu'il n'est plus actif, ce que l'import a lu de lui (`importe`). SA SAISIE est la carte de son premier
//! mois, telle que l'ecran l'ecrit ; ses avenants : ce qui definit le contrat (ses termes, `saisie::Groupe::Terme`) vaut
//! jusqu'a ce qu'il change, et un changement s'ecrit date (`Avenant`), valant de son jour au changement suivant ; et les
//! faits de chaque mois d'apres le premier (ses lignes, ses conges pris, ses primes). Ce que l'engagement dit d'un mois,
//! sa VUE (`Objet::vue`), se lit a la date : chaque terme a la fin du mois, les faits du mois ; un mois sans faits d'un
//! contrat d'usage prend les jours que son planning y met. Le salarie, les bornes et le numero du contrat sont ceux de
//! l'engagement (`saisie::Groupe::Partage`), dans tous ses mois.
//!
//! LE MOIS DE L'ECRAN (`vue_du_mois`) montre les engagements qui le touchent : ceux de son fichier, et ceux des fichiers
//! d'avant qui courent encore : ce que les calculs lisent. Une carte de l'ecran ecrit son engagement, et lui seul
//! (`ecrire_la_carte`).
//!
//! Une carte designe son engagement par son adresse (`AdresseDeLaCarte`) : le numero de l'engagement
//! (`numero_d_engagement::NumeroDEngagement`) et le mois de son ecran. Un contrat au mois n'a qu'un engagement par
//! salarie et par jour (`refuser_un_second_contrat_au_mois`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use socle::grandeurs::{Cachets, Heures, Jours, Montant, Par, ParUnite};
use socle::fichiers::{EmpreinteDeSaisie, NomDeFichier};

use droit::contexte::{Contexte, IdSalarie};
use crate::numero_d_engagement::NumeroDEngagement;
use crate::saisie::{Avant, Carte, Champ, Groupe, RangDansLeMois, VueDuMois};
use socle::date::Jour;
use socle::mois::{Graphie, Mois};
use socle::paris::Moment;
use socle::echec::{refus, R};
use socle::forme::ValeurIllisible;

/// Le dossier des engagements, sous les donnees de la compagnie : seul le stock le nomme.
pub(crate) const DOSSIER: NomDeFichier = NomDeFichier::du_moteur("engagements");

/// La phrase d'un fichier d'engagements qui n'a pas sa forme.
const ABIME: &str = "Un mois d'engagements ne se relit pas : il est abîmé.";

/// Les trois dossiers que le stock tient, un fichier par mois : les engagements (`DOSSIER`), les paies du mois
/// (`paies::DOSSIER`) et ce qu'elles apportent a l'annee (`paies::APPORTS`), que seul `paies` lit et ecrit. Un brouillon
/// (`Brouillon`) les tient tous les trois.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Dossier {
    Engagements,
    Paies,
    Apports,
}

impl Dossier {
    pub(crate) fn nom(self) -> NomDeFichier {
        match self {
            Dossier::Engagements => DOSSIER,
            Dossier::Paies => crate::paies::DOSSIER,
            Dossier::Apports => crate::paies::APPORTS,
        }
    }
}

// ------------------------------------------------------------------ les formes

/// LE FICHIER D'ENGAGEMENTS D'UN MOIS.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FichierDuMois {
    pub mois: Mois,
    pub taux_cachet: Option<Par<Montant, Cachets>>,
    pub engagements: Vec<Ecrit>,
    /// Ceux du fichier dont rien ne se lit plus, gardes tels qu'ecrits : ils se reecrivent a la suite des autres.
    #[serde(skip)]
    pub abimes: Vec<EngagementAbime>,
}

impl FichierDuMois {
    /// Le fichier de `mois`, sans un engagement.
    pub(crate) fn vide(mois: Mois, taux_cachet: Option<Par<Montant, Cachets>>) -> FichierDuMois {
        FichierDuMois { mois, taux_cachet, engagements: Vec::new(), abimes: Vec::new() }
    }

    /// Ne porte-t-il plus rien ?
    pub(crate) fn est_vide(&self) -> bool {
        self.engagements.is_empty() && self.abimes.is_empty() && self.taux_cachet.is_none()
    }
}

impl Serialize for FichierDuMois {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        #[serde(untagged)]
        enum UnEngagement<'a> {
            Lu(&'a Ecrit),
            Abime(&'a ValeurIllisible),
        }
        #[derive(Serialize)]
        struct Forme<'a> {
            mois: Mois,
            #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
            taux_cachet: Option<Par<Montant, Cachets>>,
            engagements: Vec<UnEngagement<'a>>,
        }
        let engagements = self.engagements.iter().map(UnEngagement::Lu).chain(self.abimes.iter().map(|a| UnEngagement::Abime(&a.0))).collect();
        Forme { mois: self.mois, taux_cachet: self.taux_cachet, engagements }.serialize(s)
    }
}

/// UN ENGAGEMENT ECRIT DONT RIEN NE SE LIT PLUS (`Ecrit::sauve`), tel que son fichier le porte : il se garde, et n'attendent
/// que lui, son salarie s'il le dit encore, et ce qui declare tout le mois.
#[derive(Debug, Clone, PartialEq)]
pub struct EngagementAbime(ValeurIllisible);

impl EngagementAbime {
    /// Ce que chacune de ses cartes dit de la case `case`, si elle s'y lit encore.
    fn dit<T: serde::de::DeserializeOwned>(&self, case: Champ) -> Vec<T> {
        let cartes = [self.0.sous("saisie"), self.0.sous("valide").and_then(|v| v.sous("saisie")), self.0.sous("precedente").and_then(|v| v.sous("saisie"))];
        cartes.into_iter().flatten().filter_map(|s| s.sous("carte")?.sous(case.nom())?.lue()).collect()
    }

    /// Son salarie, s'il se lit encore : sur une de ses cartes, ou la ou son numero de contrat dit pour qui il a ete donne.
    pub fn salarie(&self) -> Option<IdSalarie> {
        self.dit(Champ::Salarie).into_iter().chain(self.0.sous("numero_pour").and_then(|n| n.sous("salarie")?.lue())).next()
    }

    /// Son premier jour, s'il se lit encore.
    pub fn debut(&self) -> Option<Jour> {
        self.dit(Champ::Debut).into_iter().next()
    }

    /// Les numeros de contrat qu'il porte : ils sont pris.
    pub fn numeros(&self) -> Vec<crate::numeros::NumeroContrat> {
        self.dit(Champ::Numero)
    }

    /// Son numero d'engagement, s'il se lit encore.
    pub(crate) fn numero_d_engagement(&self) -> Option<NumeroDEngagement> {
        self.0.sous("numero_d_engagement")?.lue()
    }

    /// Est-il valide, ou l'etait-il avant qu'on le modifie (`Objet::carte_validee`) ? Sinon, il n'existe pas encore pour une
    /// paie ni une declaration.
    pub fn est_valide(&self) -> bool {
        self.0.sous("valide").is_some() || self.0.sous("precedente").is_some()
    }

    /// Un ancien logiciel l'a-t-il paye (`Ecrit::importe`) ?
    pub(crate) fn est_importe(&self) -> bool {
        self.0.sous("importe").is_some()
    }

    /// Peut-il avoir sa paie en `mois`, lui que porte le fichier de `fichier` ? Jusqu'a la fin de ses chapitres, tant qu'elle
    /// se lit.
    fn peut_payer(&self, fichier: Mois, mois: Mois) -> bool {
        let jusqu_a: Option<Mois> = self.0.sous("valide").and_then(|v| v.sous("chapitres_jusqu_a")?.lue());
        self.est_valide() && fichier <= mois && jusqu_a.is_none_or(|d| mois <= d)
    }

    /// Les numeros des bulletins que l'ancien logiciel lui a imprimes, tels qu'ecrits : ils sont pris.
    pub(crate) fn bulletins_importes(&self) -> Vec<String> {
        let Some(pieces) = self.0.sous("importe") else { return Vec::new() };
        let du_contrat = pieces.sous("contrat").and_then(|c| c.sous("numero_bulletin"));
        let des_paies = pieces.sous("paies").and_then(|p| p.cases()).into_iter().flatten().filter_map(|(_, p)| p.sous("bulletin")?.sous("numero"));
        du_contrat.into_iter().chain(des_paies).filter_map(|n| n.lue()).collect()
    }

    /// Lui, dans une phrase ; `mois` : celui de son fichier.
    pub fn qui(&self, mois: Mois) -> String {
        let de_qui = match self.salarie() {
            Some(s) => format!(" de {}", s),
            None => String::new(),
        };
        format!("Un engagement{} ({})", de_qui, mois.libelle(Graphie::Accentuee))
    }

    /// Le refus de ce qui l'attend ; `mois` : celui de son fichier.
    pub fn refus(&self, mois: Mois) -> socle::echec::Echec {
        socle::echec::erreur(socle::echec::Classe::Abime, socle::mots!("{} ne se lit pas : il est gardé tel quel, et les autres se lisent. Dites-le à l'éditeur par « Un problème, une idée ? ».", self.qui(mois)))
    }
}

/// UN ENGAGEMENT ECRIT : sa saisie, et ce que le moteur tient seul.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ecrit {
    /// SON NUMERO D'ENGAGEMENT (`numero_d_engagement`), donne a sa premiere ecriture et qui ne change plus. Absent : un
    /// engagement qu'une installation a ecrit avant lui, que la route `ouverture` numerote
    /// (`numero_d_engagement::numeroter_les_engagements`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numero_d_engagement: Option<crate::numero_d_engagement::NumeroDEngagement>,
    pub saisie: Saisie,
    /// Sa validation (`etats`).
    pub valide: Option<Validation>,
    /// La validation qu'une modification va remplacer (`etats::modifier`).
    pub precedente: Option<Validation>,
    /// Ses versions passees, de la plus ancienne a la plus recente (`etats`).
    pub versions: Vec<VersionPassee>,
    /// Pour qui son numero de contrat a ete donne (`numeros`).
    pub numero_pour: Option<crate::numeros::NumeroPour>,
    /// Il n'est plus actif (`etats::desactiver`) : il ne touche plus aucun mois (`Objet::couvre`), ne se calcule plus,
    /// n'entre dans aucun document ni aucune declaration ; il se lit (`non_actifs_du_mois`).
    pub non_actif: Option<NonActif>,
    /// Ce que l'import a lu de lui (`importe::Pieces`).
    pub importe: Option<crate::importe::Pieces>,
    /// VALIDE, LA CARTE QU'ON MODIFIE, PAS ENCORE ECRITE (Leandre, 11/12/2026 : « Quand une carte elle est déjà validée,
    /// elle reste validée. Le brouillon, il se rajoute par-dessus. De toute façon, il compte pour rien, à part pour ce
    /// qui est affiché ») : un brouillon comme un autre, que `enregistrer-saisie` ecrit, que l'ecran montre a la place de
    /// la carte validee, et qu'aucun calcul ne lit. « Modifier l'engagement » le pose sur la saisie et le revalide
    /// (`etats::modifier` le retire), « Annuler » l'efface. Absent : rien ne se modifie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brouillon: Option<CarteEnBrouillon>,
    /// CE QUI NE SE LIT PLUS DE LUI (`ARefaire`), jusqu'a la validation qui le refait. Absent : tout se lit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub a_refaire: Option<ARefaire>,
}

/// UNE CARTE A REFAIRE (Leandre, 22/12/2026 : « si on peut en dire un peu, on peut toujours refaire la carte ») : le
/// fichier portait d'elle une partie qui ne se lit plus, et qu'aucune copie n'a gardee. Ce qui se lit reste sur la carte.
/// Validee, elle le reste, et se refait par « Modifier l'engagement » ; d'ici la, ce qui a besoin de sa saisie l'attend
/// (`Stock::attendues_du_mois`). Chaque carte de mois validee rend ce que ce mois avait perdu ; tout rendu, ses paies se
/// recalculent des que les autres cartes du salarie sont completes aussi (`etats::valider`), et la marque s'efface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ARefaire {
    /// Ce qui ne se lit plus, chacun une fois ; vide : tout est complete, ses paies restent a recalculer.
    perdu: Vec<CasePerdue>,
    /// Est-ce la carte validee qui a perdu une case ? Non : une carte en saisie, ou la modification en cours d'une validee.
    pub validee: bool,
    /// Ses dates ou ses jours ne se lisent plus tous : elle peut toucher chaque mois d'apres.
    bornes_perdues: bool,
    /// L'engagement tel que le fichier le portait, pour que rien ne se perde.
    tel_quel: ValeurIllisible,
}

/// CE QU'UNE CARTE A REFAIRE A PERDU : en mots (« la ligne 2 »), et le mois de la carte ou le ressaisir.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CasePerdue {
    dit: String,
    /// Le mois d'apres le premier qui le porte ; absent : la carte du premier mois.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mois: Option<Mois>,
}

impl ARefaire {
    /// Rien ne manque plus a la carte : ses paies attendent leur calcul.
    pub fn complete(&self) -> bool {
        self.perdu.is_empty()
    }

    /// La case `c` en mots, avec son mois des que la carte en a perdu dans plusieurs.
    fn en_mots(&self, c: &CasePerdue) -> String {
        match c.mois {
            Some(m) => format!("{} {}", c.dit, socle::texte::de(&m.libelle(Graphie::Accentuee))),
            None if self.perdu.iter().any(|x| x.mois.is_some()) => format!("{} du premier mois", c.dit),
            None => c.dit.clone(),
        }
    }

    /// LA CARTE DE `mois` DE L'ENGAGEMENT `o` REND CE QUE CE MOIS AVAIT PERDU : ce qui manque encore apres elle. Un mois
    /// que l'engagement ne touche plus ne manque plus.
    pub(crate) fn sans_le_mois(&self, o: &Objet, mois: Mois) -> R<ARefaire> {
        let mut perdu = Vec::new();
        for c in &self.perdu {
            let manque = match c.mois {
                Some(m) => m != mois && o.couvre(m)?,
                None => mois != o.premier_mois(),
            };
            if manque {
                perdu.push(c.clone());
            }
        }
        Ok(ARefaire { perdu, ..self.clone() })
    }

    /// La saisie de sa validation telle que le fichier la portait, si elle ne se lit plus.
    pub(crate) fn saisie_validee_illisible(&self) -> Option<ValeurIllisible> {
        let v = self.tel_quel.sous("valide").or_else(|| self.tel_quel.sous("precedente"))?.sous("saisie")?;
        v.lue::<Saisie>().is_none().then_some(v)
    }

    /// Ce qui ne se lit plus, en mots, et quoi faire.
    pub fn dit(&self) -> String {
        let mots: Vec<String> = self.perdu.iter().map(|c| self.en_mots(c)).collect();
        let quoi = match mots.as_slice() {
            [] => return "carte complétée. « Modifier l'engagement » recalcule ses paies, dès que les autres cartes à compléter de ce salarié le sont.".to_string(),
            [seul] => format!("{} ne se lit plus", seul),
            plusieurs => format!("{} ne se lisent plus", plusieurs.join(", ")),
        };
        match self.validee {
            true => format!("{}. « Modifier l'engagement », compléter la carte, puis valider.", quoi),
            false => format!("{}. Compléter la carte.", quoi),
        }
    }

    /// Ce que la carte de `mois` de l'engagement `o`, validee, demande de confirmer ; `None` : ce mois n'avait rien perdu.
    pub fn a_confirmer(&self, o: &Objet, mois: Mois) -> R<Option<String>> {
        let reste = self.sans_le_mois(o, mois)?;
        let mots: Vec<String> = self.perdu.iter().filter(|c| !reste.perdu.contains(c)).map(|c| self.en_mots(c)).collect();
        Ok((!mots.is_empty()).then(|| format!("ce qui ne se lisait plus est à ressaisir avant de confirmer : {}", mots.join(", "))))
    }
}

/// Ce qui ne se lit plus de la carte au bout du chemin `chemin` (sa case, puis ce qu'elle porte), en mots.
fn case_perdue(chemin: &[String], ecrit: &ValeurIllisible) -> String {
    match chemin {
        [cle, rang, ..] if cle == Champ::Lignes.nom() => match rang.parse::<usize>() {
            Ok(i) => format!("la ligne {}", i + 1),
            Err(_) => "une ligne".to_string(),
        },
        [cle, ..] => {
            let nom = match crate::carte::libelle_de_la_case(cle) {
                Some(l) => format!("« {} »", l),
                None => "une case".to_string(),
            };
            match ecrit.elements().is_none() && !ecrit.est_un_objet() && chemin.len() == 1 {
                true => format!("{} ({})", nom, ecrit.ecrite()),
                false => nom,
            }
        }
        [] => "une case".to_string(),
    }
}

impl Ecrit {
    /// L'ENGAGEMENT ECRIT `v`, LU EN GARDANT CE QUI SE LIT. Un engagement valide porte sa saisie deux fois, sur sa carte et
    /// sur sa validation : ce que l'une a perdu se reprend de l'autre, et rien ne manque. Perdu des deux, il est a refaire
    /// (`ARefaire`). `None` : ce qui ne se lit pas ne se resaisit pas sur une carte (ce qu'un import a lu, la date d'une
    /// validation, sa nature, son salarie, le numero d'un contrat valide), et le fichier se refuse.
    fn sauve(v: &ValeurIllisible) -> Option<Ecrit> {
        if let Some(e) = v.lue() {
            return Some(e);
        }
        let (mut e, perdus) = v.sauvee::<Ecrit>()?;
        let ancien = e.a_refaire.take();
        let mut perdu: Vec<CasePerdue> = ancien.iter().flat_map(|a| a.perdu.iter().cloned()).collect();
        let deja = perdu.len();
        let mut dire = |dit: String, mois: Option<Mois>| {
            let c = CasePerdue { dit, mois };
            if !perdu.contains(&c) {
                perdu.push(c);
            }
        };
        let (mut carte, mut validation, mut brouillon, mut bornes, mut marque) = (false, false, false, false, false);
        for p in &perdus {
            let chemin: Vec<&str> = p.chemin.iter().map(String::as_str).collect();
            match chemin.as_slice() {
                ["saisie", ..] => carte = true,
                ["valide" | "precedente", "saisie", ..] => validation = true,
                ["brouillon", ..] => brouillon = true,
                // La saisie d'une version passee se garde telle quelle : elle ne se compare plus, et ne manque qu'a cela.
                ["versions", rang, "saisie", ..] => {
                    let i: usize = rang.parse().ok()?;
                    let ecrite = v.sous("versions")?.liste()?.into_iter().nth(i)?.sous("saisie");
                    let passee = e.versions.get_mut(i)?;
                    (passee.saisie, passee.illisible) = (None, ecrite);
                }
                ["a_refaire", ..] => marque = true,
                ["numero_pour", ..] | ["numero_d_engagement"] => {}
                _ => return None,
            }
        }
        if (carte || validation) && (e.importe.is_some() || e.non_actif.is_some()) {
            return None;
        }
        match e.valide.as_mut() {
            Some(x) if carte && !validation => {
                if let Some(s) = &x.saisie {
                    e.saisie = s.clone();
                    carte = false;
                }
            }
            Some(x) if validation && !carte => x.saisie = Some(e.saisie.clone()),
            _ => {}
        }
        if carte {
            for p in &perdus {
                let chemin: Vec<&str> = p.chemin.iter().map(String::as_str).collect();
                match chemin.as_slice() {
                    ["saisie", "carte", cle, ..] => {
                        bornes |= [Champ::Debut, Champ::Fin].iter().any(|c| c.nom() == *cle) || Champ::Lignes.nom() == *cle && e.saisie.carte.fin.is_none();
                        dire(case_perdue(&p.chemin[2..], &p.ecrit), None);
                    }
                    ["saisie", "faits", mois, reste @ ..] => {
                        bornes |= e.saisie.carte.fin.is_none();
                        let dit = case_perdue(&p.chemin[p.chemin.len() - reste.len()..], &p.ecrit);
                        match Mois::deserialize(serde::de::value::StrDeserializer::<serde::de::value::Error>::new(mois)) {
                            Ok(m) => dire(dit, Some(m)),
                            Err(_) => dire(format!("{} de {}", dit, mois), None),
                        }
                    }
                    ["saisie", "metiers_crees", ..] => dire("le métier créé".to_string(), None),
                    ["saisie", quoi, reste @ ..] => {
                        bornes |= e.saisie.carte.fin.is_none();
                        // Le mois du changement, quand sa date se lit encore.
                        let rang = reste.first().and_then(|r| r.parse::<usize>().ok());
                        let ecrits = v.sous("saisie").and_then(|s| s.sous(quoi)).and_then(|l| l.liste());
                        let depuis = rang.and_then(|i| ecrits?.into_iter().nth(i)).and_then(|a| a.sous("depuis")).and_then(|d| d.lue::<Jour>());
                        dire("un changement de ses termes".to_string(), depuis.map(|j| j.mois_civil()));
                    }
                    _ => {}
                }
            }
            let gardee = e.valide.as_ref().or(e.precedente.as_ref()).and_then(|x| x.saisie.as_ref()).map(|s| s.carte.clone());
            let c = &mut e.saisie.carte;
            if let Some(g) = &gardee {
                c.numero = c.numero.clone().or_else(|| g.numero.clone());
                c.nature = c.nature.or(g.nature);
                c.salarie = c.salarie.clone().or_else(|| g.salarie.clone());
            }
            let perdue = |cle: Champ| perdus.iter().any(|p| matches!(p.chemin.as_slice(), [a, b, c, ..] if a == "saisie" && b == "carte" && c == cle.nom()));
            if perdue(Champ::Nature) && c.nature.is_none() || gardee.is_some() && (c.salarie.is_none() || perdue(Champ::Numero) && c.numero.is_none()) {
                return None;
            }
        }
        // La carte validee telle qu'elle etait, quand seule la carte en saisie s'en lit encore : sa version se garde telle quelle.
        if validation && e.valide.is_none() && e.precedente.is_some() {
            dire("la carte telle qu'elle était validée".to_string(), None);
        }
        // La marque elle-meme ne se lit plus : ce qu'elle disait manque encore, sans qu'on sache quoi.
        if marque {
            dire("une case".to_string(), None);
        }
        let validee = (carte || marque) && e.valide.is_some() || ancien.as_ref().is_some_and(|a| a.validee);
        if brouillon && !validee {
            dire("la modification en cours".to_string(), None);
        }
        if perdu.len() == deja {
            e.a_refaire = ancien;
            return Some(e);
        }
        e.a_refaire = Some(ARefaire {
            perdu,
            validee,
            bornes_perdues: bornes || ancien.as_ref().is_some_and(|a| a.bornes_perdues),
            tel_quel: match ancien {
                Some(a) => a.tel_quel,
                None => v.clone(),
            },
        });
        Some(e)
    }
}

/// LE BROUILLON D'UNE CARTE VALIDEE (`Ecrit::brouillon`, `rappel::Versement::brouillon`) : la carte de l'ecran de `mois`,
/// telle qu'on l'a changee, case par case.
///
/// Carte d'un engagement validé qu'on modifie, pas encore écrite : son mois et sa carte, posés par-dessus l'engagement
/// (ou le versement de rappels) qui reste validé ; l'écran la montre et la calcule à sa place, dans le mois tel qu'elle
/// le voit, et les totaux du mois la comptent ; les autres cartes, ce qui s'écrit et ce qui part comptent l'engagement
/// validé ; « Modifier l'engagement » l'écrit, « Annuler » l'efface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarteEnBrouillon {
    pub mois: Mois,
    pub carte: Carte,
    /// L'ancien montant de cette paie n'est pas encore verse (`trop-percu-pas-verse`) : la carte ne le demande plus, et la
    /// validation ne le garde pas (`trop_percu::garder_les_baisses`). La reponse vit et s'efface avec ce brouillon.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pas_verse: bool,
}

/// LA SAISIE D'UN ENGAGEMENT : la carte de son premier mois, ses avenants dates, les faits de ses mois d'apres. C'est
/// aussi ce qu'une validation garde (`Validation::saisie`). Elle se lit par sa forme ecrite (`SaisieEcrite`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "SaisieEcrite")]
pub struct Saisie {
    pub carte: Carte,
    /// Les termes qui changent apres le premier mois, du plus ancien au plus recent.
    pub avenants: Vec<Avenant>,
    /// Ce que chaque mois d'apres le premier dit de lui seul (`Groupe::Fait`, `Groupe::Fin`).
    pub faits: BTreeMap<Mois, Carte>,
    /// LES METIERS CREES QUE SES CARTES CHOISISSENT, TELS QU'ELLES LES ONT CHOISIS (Leandre, 01/12/2026 : « le métier
    /// appartient à l'engagement ») : la ligne de Configuration › Métiers de chaque code cree que nomment sa carte et
    /// ses avenants, prise quand sa carte choisit le code (`figer_les_metiers`), et gardee tant qu'elle le nomme ; une
    /// ligne modifiee dans la liste ne change que les cartes qui la choisissent ensuite. Une validation garde la saisie
    /// telle qu'elle est, ses lignes comprises, et rien ne les reecrit ensuite. Vide, il ne s'ecrit pas : une saisie
    /// ecrite avant lit la liste telle qu'elle est pour un code qu'elle nommait deja.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub metiers_crees: Vec<droit::emplois::MetierCree>,
}

/// LA FORME ECRITE D'UNE SAISIE, telle qu'une installation l'a ecrite : une case qu'aucune nature de l'engagement n'a
/// plus (le lieu, les primes, la faute grave d'un CDDU ecrit avant que sa carte les perde) se lit et ne dit rien
/// (`carte::sans_les_cases_retirees`), dans sa carte, ses avenants et ses faits ; la saisie se reecrit sans elle au
/// premier enregistrement. Ce qu'une carte d'aujourd'hui ecrit se refuse toujours (`Brouillon::de_la_carte`,
/// `CarteValide::depuis`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaisieEcrite {
    carte: Carte,
    avenants: Vec<Avenant>,
    faits: BTreeMap<Mois, Carte>,
    #[serde(default)]
    metiers_crees: Vec<droit::emplois::MetierCree>,
}

impl From<SaisieEcrite> for Saisie {
    fn from(e: SaisieEcrite) -> Saisie {
        let natures: Vec<droit::natures::NatureDeContrat> = std::iter::once(&e.carte).chain(e.avenants.iter().map(|a| &a.termes)).filter_map(|c| c.nature).collect();
        let mut s = Saisie { carte: e.carte, avenants: e.avenants, faits: e.faits, metiers_crees: e.metiers_crees };
        for c in std::iter::once(&mut s.carte).chain(s.avenants.iter_mut().map(|a| &mut a.termes)).chain(s.faits.values_mut()) {
            crate::carte::sans_les_cases_retirees(c, &natures);
        }
        s
    }
}

impl Saisie {
    /// Deux saisies du meme engagement comparent-elles leur emploi (`versions::termes_changes`) :
    /// toutes deux l'ont ecrit tel que la case « Métier » le montrait (`saisie::Carte::emploi_fige`, un contrat d'usage,
    /// d'un seul tenant), ou aucune. Sinon l'emploi ecrit de l'une est la fiche que l'autre lisait : il ne se compare
    /// pas, et chacune se lit sans lui (`sans_l_emploi`).
    pub fn emploi_comparable(a: &Saisie, b: &Saisie) -> bool {
        a.carte.emploi_fige() == b.carte.emploi_fige()
    }

    /// La saisie sans les cases de son emploi (`saisie::Carte::sans_l_emploi`), dans sa carte, ses avenants et ses
    /// faits ; un avenant qui ne changeait que lui s'en va.
    pub fn sans_l_emploi(&self) -> Saisie {
        let emploi = Carte::CHAMPS_DE_L_EMPLOI;
        let avenants = self
            .avenants
            .iter()
            .map(|a| Avenant { termes: a.termes.sans_l_emploi(), retires: a.retires.iter().copied().filter(|c| !emploi.contains(c)).collect(), ..a.clone() })
            .filter(|a| !a.vide())
            .collect();
        Saisie {
            carte: self.carte.sans_l_emploi(),
            avenants,
            faits: self.faits.iter().map(|(m, f)| (*m, f.sans_l_emploi())).collect(),
            metiers_crees: self.metiers_crees.clone(),
        }
    }

    /// LA LIGNE CHOISIE DU METIER `code`, s'il est un metier cree que cette saisie porte.
    pub fn ligne_choisie(&self, code: &droit::emplois::CodeEmploi) -> Option<&droit::emplois::MetierCree> {
        self.metiers_crees.iter().find(|m| m.code == *code)
    }

    /// Les codes des metiers crees que nomment sa carte et ses avenants, chacun une fois, dans leur ordre.
    fn codes_crees(&self) -> Vec<droit::emplois::CodeEmploi> {
        let mut codes: Vec<droit::emplois::CodeEmploi> = Vec::new();
        for c in std::iter::once(&self.carte).chain(self.avenants.iter().map(|a| &a.termes)).filter_map(|c| c.metier.as_ref()) {
            if c.numero_cree().is_some() && !codes.contains(c) {
                codes.push(c.clone());
            }
        }
        codes
    }
}

/// LA LIGNE D'UN METIER CREE SE PREND QUAND LA CARTE LE CHOISIT, ET SE GARDE TANT QU'ELLE LE NOMME (`Saisie::metiers_crees`) :
/// a l'ecriture de sa carte (`poser_sur`, `ecrire_la_carte`), la saisie `s` de l'engagement qui etait `avant` garde la
/// ligne de chaque code cree qu'elle nomme encore ; un code qu'elle nomme et que l'engagement nomme deja (sa saisie
/// d'avant, sa validation mise de cote `precedente`, sa validation `valide`) reprend la ligne de la premiere qui le nomme :
/// revenir au metier signe ne change rien ; seul un code que rien de l'engagement ne nomme prend la ligne de la liste
/// telle qu'elle est ; une ligne qu'elle ne nomme plus s'en va. Rien d'autre ne touche ces lignes : ni l'ecriture d'un
/// autre engagement du fichier, ni une validation, qui garde la saisie telle qu'elle est, ni une version passee. Un code
/// que l'engagement nommait sans sa ligne (une carte ecrite avant qu'elles s'ecrivent) n'est pas choisi a l'instant : il
/// reste sans ligne et se lit dans la liste (`CodeEmploi::metier_tel_que_choisi`) ; de meme un code que la liste n'a pas,
/// que sa lecture refuse en disant ou le creer. La liste ne se lit que pour un code choisi a l'instant : si elle ne se
/// lit pas, c'est cette carte seule qui ne s'ecrit pas.
fn figer_les_metiers(s: &mut Saisie, avant: &Ecrit, lu: &droit::contexte::LuDeLaCompagnie) -> R<()> {
    let nommees: Vec<&Saisie> = std::iter::once(&avant.saisie)
        .chain([&avant.precedente, &avant.valide].into_iter().flatten().filter_map(|v| v.saisie.as_ref()))
        .collect();
    let mut liste: Option<&[droit::emplois::MetierCree]> = None;
    let mut figes = Vec::new();
    for code in s.codes_crees() {
        if let Some(m) = s.ligne_choisie(&code) {
            figes.push(m.clone());
            continue;
        }
        if let Some(n) = nommees.iter().find(|n| n.codes_crees().contains(&code)) {
            figes.extend(n.ligne_choisie(&code).cloned());
            continue;
        }
        if liste.is_none() {
            liste = Some(lu.metiers_crees()?);
        }
        if let Some(m) = liste.into_iter().flatten().find(|m| m.code == code) {
            figes.push(m.clone());
        }
    }
    s.metiers_crees = figes;
    Ok(())
}

/// UN AVENANT : les termes qui changent a partir du jour `depuis`, et ceux qui se retirent. Ecrit par sa forme
/// (`AvenantEcrit`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "AvenantEcrit", into = "AvenantEcrit")]
pub struct Avenant {
    pub depuis: Jour,
    pub termes: Carte,
    pub retires: Vec<Champ>,
    /// La cle gardee `cadre` (`saisie::Carte.cadre`) retiree ce jour-la : par l'avenant qui change le metier (`dater`), ou
    /// par un avenant ecrit quand elle etait une case, qui se relit tel qu'il est ecrit.
    pub retire_le_cadre: bool,
}

/// LA FORME ECRITE D'UN AVENANT : ses retires, chacun un champ de la carte ou la cle gardee `cadre`, dans l'ordre des
/// champs ou elle etait une case (apres le metier).
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AvenantEcrit {
    depuis: Jour,
    termes: Carte,
    retires: Vec<Retire>,
}

/// Un retire tel qu'ecrit : un champ de la carte, ou la cle gardee `cadre`.
#[derive(Clone, Copy, PartialEq)]
enum Retire {
    Champ(Champ),
    Cadre,
}

/// Le nom ecrit de la cle gardee `cadre`.
const CADRE: &str = "cadre";

impl Serialize for Retire {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Retire::Champ(c) => c.serialize(s),
            Retire::Cadre => s.serialize_str(CADRE),
        }
    }
}

impl<'de> Deserialize<'de> for Retire {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Retire, D::Error> {
        let nom = String::deserialize(d)?;
        if nom == CADRE {
            return Ok(Retire::Cadre);
        }
        Champ::TOUS.iter().copied().find(|c| c.nom() == nom).map(Retire::Champ).ok_or_else(|| serde::de::Error::custom(format!("« {} » n'est pas un champ d'une carte", nom)))
    }
}

impl From<AvenantEcrit> for Avenant {
    fn from(a: AvenantEcrit) -> Avenant {
        let retires = a
            .retires
            .iter()
            .filter_map(|r| match r {
                Retire::Champ(c) => Some(*c),
                Retire::Cadre => None,
            })
            .collect();
        Avenant { depuis: a.depuis, termes: a.termes, retires, retire_le_cadre: a.retires.contains(&Retire::Cadre) }
    }
}

impl From<Avenant> for AvenantEcrit {
    fn from(a: Avenant) -> AvenantEcrit {
        let mut retires: Vec<Retire> = a.retires.iter().copied().map(Retire::Champ).collect();
        if a.retire_le_cadre {
            let ou = match a.retires.iter().position(|c| *c > Champ::Metier) {
                Some(i) => i,
                None => a.retires.len(),
            };
            retires.insert(ou, Retire::Cadre);
        }
        AvenantEcrit { depuis: a.depuis, termes: a.termes, retires }
    }
}

impl Avenant {
    /// Il ne change rien.
    fn vide(&self) -> bool {
        self.retires.is_empty() && !self.retire_le_cadre && self.termes.muette()
    }
}

/// LA VERSION D'UN ENGAGEMENT : la premiere a sa premiere validation, la suivante quand une validation change ce qu'un
/// envoi a emporte (`etats::nouvelle_version`) ou qu'il cesse d'etre actif (`etats::desactiver`). Ecrite et lue comme un
/// nombre (l'engagement, ses paies gardees, le journal des envois) ; elle se compare, se dit (`Display`), et ne s'ouvre
/// pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VersionDeLEngagement(u64);

impl VersionDeLEngagement {
    /// La version de la premiere validation.
    pub fn premiere() -> VersionDeLEngagement {
        VersionDeLEngagement(1)
    }

    /// La version qui la suit.
    pub fn suivante(self) -> VersionDeLEngagement {
        VersionDeLEngagement(self.0 + 1)
    }
}

impl std::fmt::Display for VersionDeLEngagement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

/// UNE VALIDATION : quand, sa version, la saisie validee (`None` : comptee comme valide par le calcul qui l'ecrit,
/// `etats::calculer_les_rangs`), et le dernier mois qui a son chapitre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validation {
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub le: Moment,
    pub version: Option<VersionDeLEngagement>,
    pub saisie: Option<Saisie>,
    /// LE DERNIER MOIS QUI A SON CHAPITRE (Leandre, 08/12/2026 : « quand on fabrique un bulletin, on écrit les 12 mois
    /// suivants s'ils ne sont pas écrits ») : douze mois apres le mois valide (`etats::valider`), prolonge a douze mois
    /// apres chaque mois dont les bulletins se fabriquent (`etats::prolonger_les_chapitres`). Au-dela, l'engagement ne
    /// touche aucun mois (`Objet::couvre`). Absent : une validation ecrite avant que ses chapitres aient une limite ; elle
    /// couvrait tous les mois de l'engagement, et se lit ainsi, jusqu'a la validation suivante, qui l'ecrit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapitres_jusqu_a: Option<Mois>,
    /// LES MOIS D'APRES ATTENDENT LEUR QUANTITE (Leandre, 18/12/2026 : on tape les heures d'un mois dans la carte de ce
    /// mois) : une ligne qu'un mois sans faits prend au planning sans quantite (des heures, des repas) est a completer.
    /// Absent : une validation ecrite avant ces mois a completer, quand son fichier effacait les faits egaux au planning
    /// et qu'une telle ligne valait zero ; elle se lit ainsi, et la validation qui la remplace le garde
    /// (`Objet::mois_a_completer`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mois_a_completer: bool,
}

/// UNE VERSION PASSEE : son numero, quand elle avait ete validee et quand elle a ete remplacee, sa saisie.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionPassee {
    pub version: VersionDeLEngagement,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub valide_le: Moment,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub remplacee_le: Moment,
    pub saisie: Option<Saisie>,
    /// Sa saisie qui ne se lit plus, telle que le fichier la portait : ce qui la compare refuse (`etats::version_du_papier`).
    /// Absente : `saisie` dit tout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub illisible: Option<ValeurIllisible>,
    /// RIEN N'ETAIT PARTI SUR ELLE quand la suivante l'a remplacee : l'historique la montre, et elle n'engage personne.
    /// Absent : quelque chose l'etait ; un fichier ecrit sans lui ne gardait une version que pour cela.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rien_n_est_parti: bool,
}

/// UNE VERSION DE L'ENGAGEMENT, telle qu'il l'ecrit : la presente (sa validation, ou celle qu'une modification va
/// remplacer) ou une passee.
#[derive(Debug, Clone, Copy)]
pub enum Version<'a> {
    Presente(&'a Validation),
    Passee(&'a VersionPassee),
}

impl<'a> Version<'a> {
    /// Son numero ; `None` pour une validation qui ne le porte pas (`etats::a_revalider`).
    pub fn numero(&self) -> Option<VersionDeLEngagement> {
        match self {
            Version::Presente(v) => v.version,
            Version::Passee(v) => Some(v.version),
        }
    }

    /// Quand elle a ete validee.
    pub fn valide_le(&self) -> Option<Moment> {
        match self {
            Version::Presente(v) => Some(v.le),
            Version::Passee(v) => Some(v.valide_le),
        }
    }

    /// La saisie qu'elle a validee.
    pub fn saisie(&self) -> Option<&'a Saisie> {
        match self {
            Version::Presente(v) => v.saisie.as_ref(),
            Version::Passee(v) => v.saisie.as_ref(),
        }
    }

    /// Sa saisie ne se lit-elle plus (`VersionPassee::illisible`) ?
    pub fn est_illisible(&self) -> bool {
        matches!(self, Version::Passee(v) if v.illisible.is_some())
    }
}

impl Ecrit {
    /// Toutes ses versions ecrites : la validation, celle qu'une modification va remplacer, puis les passees.
    pub fn toutes_les_versions(&self) -> impl Iterator<Item = Version<'_>> {
        self.valide.iter().chain(self.precedente.iter()).map(Version::Presente).chain(self.versions.iter().map(Version::Passee))
    }

    /// L'HISTORIQUE DE SES VALIDATIONS (Leandre, 27/12/2026 : « c'est quand il a validé »), de la plus ancienne a la
    /// presente. Un recalcul qui refait les paies d'une version partie sans toucher a la carte n'est pas une validation :
    /// sa saisie est celle d'avant.
    pub fn validations(&self) -> Vec<Version<'_>> {
        let mut out: Vec<Version> = Vec::new();
        for v in self.versions.iter().map(Version::Passee).chain(self.precedente.iter().chain(self.valide.iter()).map(Version::Presente)) {
            let recalcul = out.last().is_some_and(|x| x.saisie().is_some() && x.saisie() == v.saisie());
            if !recalcul {
                out.push(v);
            }
        }
        out
    }

    /// Une de ses versions passees est-elle partie, dans un envoi (`VersionPassee::rien_n_est_parti`) ?
    pub fn une_version_est_partie(&self) -> bool {
        self.versions.iter().any(|v| !v.rien_n_est_parti)
    }

    /// La version `n`, presente ou passee.
    pub fn version(&self, n: VersionDeLEngagement) -> Option<Version<'_>> {
        self.toutes_les_versions().find(|v| v.numero() == Some(n))
    }
}

/// UN ENGAGEMENT QUI N'EST PLUS ACTIF : quand, et sa version (celle qui suit la derniere validee : rien de paye).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NonActif {
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub le: Moment,
    pub version: VersionDeLEngagement,
}

// ------------------------------------------------------------------ les fichiers

/// Le fichier des engagements qui commencent en `mois`.
fn chemin(racine: &Path, mois: Mois) -> PathBuf {
    chemin_dans(racine, Dossier::Engagements, mois)
}

/// Le fichier de `mois` dans le dossier `d`.
pub(crate) fn chemin_dans(racine: &Path, d: Dossier, mois: Mois) -> PathBuf {
    racine.join(d.nom()).join(format!("{}.json", mois))
}

/// UN FICHIER DU STOCK TEL QU'IL EST SUR LE DISQUE, pour qui le garde sans le lire (l'archive de l'exercice) : son nom
/// sous la racine, ses octets et ce que le disque en dit.
pub struct TelQuel {
    pub nom: String,
    pub octets: Vec<u8>,
    pub meta: std::fs::Metadata,
}

/// Le fichier des engagements qui commencent en `mois`, tel quel ; `None` s'il n'est pas sur le disque.
pub fn tel_quel(racine: &Path, mois: Mois) -> R<Option<TelQuel>> {
    tel_quel_dans(racine, Dossier::Engagements, mois)
}

/// Le fichier de `mois` dans le dossier `d`, tel quel ; `None` s'il n'est pas sur le disque.
pub(crate) fn tel_quel_dans(racine: &Path, d: Dossier, mois: Mois) -> R<Option<TelQuel>> {
    let p = chemin_dans(racine, d, mois);
    let disque = |e: &std::io::Error| socle::echec::du_disque(&p, e).reclasser(socle::echec::Classe::Disque);
    let octets = match disque::fichiers::octets(&p) {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(disque(&e)),
    };
    let meta = std::fs::metadata(&p).map_err(|e| disque(&e))?;
    Ok(Some(TelQuel { nom: format!("{}/{}.json", d.nom(), mois), octets, meta }))
}

/// Les mois qui ont un fichier d'engagements, du plus ancien au plus recent, ceux du brouillon ouvert compris.
pub fn fichiers(racine: &Path) -> R<Vec<Mois>> {
    fichiers_dans(racine, Dossier::Engagements)
}

/// Les mois qui ont un fichier dans le dossier `d`, du plus ancien au plus recent, ceux du brouillon ouvert compris. Un
/// dossier absent n'en a aucun ; un disque qui refuse de le lire se dit (`disque::fichiers::nommes_d_un_mois`). Le dossier
/// se liste une fois par geste (`disque::forme::une_fois_par_geste` : ce que le geste y ecrit ou efface le fait relister).
pub(crate) fn fichiers_dans(racine: &Path, d: Dossier) -> R<Vec<Mois>> {
    let dossier = racine.join(d.nom());
    let listes = disque::forme::une_fois_par_geste(&dossier, || disque::fichiers::nommes_d_un_mois(&dossier, Some("json")))?;
    let mut v: Vec<Mois> = listes.iter().map(|n| n.mois).collect();
    BROUILLON.with(|b| v.extend(b.borrow().iter().filter(|(r, _)| r == racine).flat_map(|(_, f)| f.keys().filter(|(x, _)| *x == d).map(|(_, m)| *m))));
    v.sort();
    v.dedup();
    Ok(v)
}

/// LA SEULE LECTURE D'UN FICHIER D'ENGAGEMENTS, par sa forme ; `None` s'il n'existe pas.
pub fn lire_fichier(racine: &Path, mois: Mois) -> R<Option<FichierDuMois>> {
    Ok(lire_partage(racine, mois)?.map(|f| (*f).clone()))
}

/// UN FICHIER DU STOCK, l'un des deux dossiers qu'il tient (`Dossier`) : sa forme, que le brouillon tient telle quelle
/// (`Tenu`), et la phrase du refus d'un fichier qui ne l'a pas.
pub(crate) trait FichierDuStock: Clone + Serialize + serde::de::DeserializeOwned + Send + Sync + 'static {
    const DOSSIER: Dossier;
    const ILLISIBLE: &'static str;
    fn tenu(f: std::sync::Arc<Self>) -> Tenu;
    fn de(t: &Tenu) -> Option<std::sync::Arc<Self>>;
    /// Ce qui se lit encore du fichier `v`, qui n'a plus sa forme entiere ; `None` : il se refuse.
    fn sauver(_v: &ValeurIllisible) -> Option<Self> {
        None
    }
}

/// Un fichier que le brouillon tient, en sa forme.
#[derive(Clone)]
pub(crate) enum Tenu {
    Engagements(std::sync::Arc<FichierDuMois>),
    Paies(std::sync::Arc<crate::paies::FichierDesPaies>),
    Apports(std::sync::Arc<crate::paies::FichierDesApports>),
}

impl FichierDuStock for FichierDuMois {
    const DOSSIER: Dossier = Dossier::Engagements;
    const ILLISIBLE: &'static str = ABIME;
    fn tenu(f: std::sync::Arc<Self>) -> Tenu {
        Tenu::Engagements(f)
    }
    fn de(t: &Tenu) -> Option<std::sync::Arc<Self>> {
        match t {
            Tenu::Engagements(f) => Some(f.clone()),
            Tenu::Paies(_) | Tenu::Apports(_) => None,
        }
    }
    /// Chaque engagement a part (`Ecrit::sauve`) : celui qui a perdu une case ne ferme pas les autres, celui dont rien ne se
    /// lit plus non plus (`abimes`).
    fn sauver(v: &ValeurIllisible) -> Option<FichierDuMois> {
        if !v.n_a_que(&["mois", "taux_cachet", "engagements"]) {
            return None;
        }
        let taux_cachet = match v.sous("taux_cachet") {
            Some(t) => Some(t.lue()?),
            None => None,
        };
        let mut out = FichierDuMois::vide(v.sous("mois")?.lue()?, taux_cachet);
        for e in v.sous("engagements")?.liste()? {
            match Ecrit::sauve(&e) {
                Some(lu) => out.engagements.push(lu),
                None => out.abimes.push(EngagementAbime(e)),
            }
        }
        Some(out)
    }
}

thread_local! {
    /// Les fichiers ecrits dans le brouillon ouvert (`Brouillon`), pour sa racine : chacun par son dossier et son mois.
    static BROUILLON: std::cell::RefCell<Option<(PathBuf, BTreeMap<(Dossier, Mois), Tenu>)>> = const { std::cell::RefCell::new(None) };
}

/// UN BROUILLON : tant qu'il est ouvert, ce qui s'ecrit dans les engagements de `racine` et dans leurs paies
/// (`ecrire_a_sa_place`, `paies`) reste en memoire, et toute lecture le voit. `ecrire` le pose sur le disque ; tombe sans, il n'a rien ecrit.
/// Comme une ecriture sur le disque, ce qu'il tient de plus ou de moins defait ce que le geste avait lu de ce fichier
/// (`disque::forme::change_pendant_le_geste`) : une lecture faite avant ne se sert pas apres.
pub struct Brouillon(PathBuf);

/// Le brouillon ouvert devient `neuf` : ce que l'ancien tenait ne se lit plus, et ce que le geste en avait lu se defait.
fn changer_de_brouillon(neuf: Option<(PathBuf, BTreeMap<(Dossier, Mois), Tenu>)>) -> Option<(PathBuf, BTreeMap<(Dossier, Mois), Tenu>)> {
    let ancien = BROUILLON.with(|b| std::mem::replace(&mut *b.borrow_mut(), neuf));
    if let Some((racine, f)) = &ancien {
        for (d, mois) in f.keys() {
            disque::forme::change_pendant_le_geste(&chemin_dans(racine, *d, *mois));
        }
    }
    ancien
}

impl Brouillon {
    pub fn ouvrir(racine: &Path) -> Brouillon {
        changer_de_brouillon(Some((racine.to_path_buf(), BTreeMap::new())));
        Brouillon(racine.to_path_buf())
    }

    /// Un brouillon pour `racine`, s'il n'y en a pas deja un d'ouvert pour elle : `None`, celui qui l'a ouvert l'ecrit ou
    /// le laisse tomber.
    pub fn au_besoin(racine: &Path) -> Option<Brouillon> {
        let ouvert = BROUILLON.with(|b| b.borrow().as_ref().is_some_and(|(r, _)| r == racine));
        (!ouvert).then(|| Brouillon::ouvrir(racine))
    }

    /// TOUT CE QUE FAIT `marche` SUR LE BROUILLON OUVERT, OU RIEN : si elle refuse, il reprend ce qu'il tenait avant elle.
    pub(crate) fn tout_ou_rien<T>(marche: impl FnOnce() -> R<T>) -> R<T> {
        let avant = BROUILLON.with(|b| b.borrow().clone());
        let fait = marche();
        if fait.is_err() {
            changer_de_brouillon(avant);
        }
        fait
    }

    /// Ce que le brouillon tient s'ecrit sur le disque.
    pub fn ecrire(self) -> R<()> {
        // Un brouillon deja ecrit ne tient plus rien.
        let fichiers = changer_de_brouillon(None).into_iter().flat_map(|(_, f)| f);
        for ((_, mois), contenu) in fichiers {
            match contenu {
                Tenu::Engagements(f) => poser_dans(&self.0, mois, &*f)?,
                Tenu::Paies(f) => poser_dans(&self.0, mois, &*f)?,
                Tenu::Apports(f) => poser_dans(&self.0, mois, &*f)?,
            };
        }
        Ok(())
    }

    /// Le fichier de `mois` de la forme `T` tel que le brouillon ouvert pour `racine` le tient.
    fn lu<T: FichierDuStock>(racine: &Path, mois: Mois) -> Option<std::sync::Arc<T>> {
        BROUILLON.with(|b| b.borrow().as_ref().filter(|(r, _)| r == racine).and_then(|(_, f)| f.get(&(T::DOSSIER, mois)).and_then(T::de)))
    }

    /// Ecrit `contenu` comme fichier de `mois` dans le brouillon ouvert pour `racine`, tel que le disque le relirait (ce
    /// que sa forme n'ecrit pas, il ne le tient pas) ; faux : aucun ne l'est.
    fn tient<T: FichierDuStock>(racine: &Path, mois: Mois, contenu: &T) -> R<bool> {
        if !BROUILLON.with(|b| b.borrow().as_ref().is_some_and(|(r, _)| r == racine)) {
            return Ok(false);
        }
        let ecrit = socle::ecriture::json_en_ligne(contenu);
        let relu: T = match socle::forme::lire_texte(&ecrit, T::ILLISIBLE) {
            Ok(t) => t,
            Err(e) => ValeurIllisible::des_octets(ecrit.as_bytes()).and_then(|v| T::sauver(&v)).ok_or(e)?,
        };
        BROUILLON.with(|b| {
            if let Some((_, f)) = b.borrow_mut().as_mut() {
                f.insert((T::DOSSIER, mois), T::tenu(std::sync::Arc::new(relu)));
            }
        });
        disque::forme::change_pendant_le_geste(&chemin_dans(racine, T::DOSSIER, mois));
        Ok(true)
    }
}

impl Drop for Brouillon {
    fn drop(&mut self) {
        changer_de_brouillon(None);
    }
}

/// LA SEULE ECRITURE D'UN FICHIER D'ENGAGEMENTS : `contenu` devient le fichier de son mois (`poser_dans`), tel qu'il
/// est.
pub(crate) fn poser(racine: &Path, contenu: &FichierDuMois) -> R<PathBuf> {
    poser_dans(racine, contenu.mois, contenu)
}

/// LE SEUL ENDROIT QUI ECRIT UN FICHIER D'ENGAGEMENTS OU DE PAIES : `contenu` devient le fichier de `mois` de son dossier,
/// dans le brouillon ouvert pour `racine` s'il y en a un (`Brouillon`), sinon sur le disque. Rend son chemin.
pub(crate) fn poser_dans<T: FichierDuStock>(racine: &Path, mois: Mois, contenu: &T) -> R<PathBuf> {
    let p = chemin_dans(racine, T::DOSSIER, mois);
    if Brouillon::tient(racine, mois, contenu)? {
        return Ok(p);
    }
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| socle::fichiers::panne(&e, dir))?;
    }
    disque::ecriture::ecrire_forme(&p, std::sync::Arc::new(contenu.clone()), 2)?;
    Ok(p)
}

/// LE FICHIER D'ENGAGEMENTS DE `mois` QUI N'A PLUS RIEN (un fichier que l'import avait pose) s'en va : un mois sans
/// fichier ni engagement n'a pas de saisie. Dans un brouillon, il s'ecrit vide.
pub(crate) fn retirer(racine: &Path, mois: Mois) -> R<PathBuf> {
    let vide = FichierDuMois::vide(mois, None);
    if Brouillon::tient(racine, mois, &vide)? {
        return Ok(chemin(racine, mois));
    }
    let p = chemin(racine, mois);
    disque::ecriture::effacer(&p)?;
    Ok(p)
}

/// Le fichier d'engagements d'un mois (`lire_dans`) ; un refus dit son chemin.
fn lire_partage(racine: &Path, mois: Mois) -> R<Option<std::sync::Arc<FichierDuMois>>> {
    lire_dans(racine, mois).map_err(|m| m.au_fichier(Path::new(&format!("{}/{}.json", DOSSIER, mois))))
}

/// Le fichier de `mois` de la forme `T` tel que le geste l'a lu ou ecrit (`disque::forme::partagee`), ou tel que le
/// brouillon ouvert le tient : chaque lecture des engagements et des paies passe par lui. `None` s'il n'existe pas.
pub(crate) fn lire_dans<T: FichierDuStock>(racine: &Path, mois: Mois) -> R<Option<std::sync::Arc<T>>> {
    if let Some(f) = Brouillon::lu::<T>(racine, mois) {
        return Ok(Some(f));
    }
    disque::forme::partagee_ou_sauvee(&chemin_dans(racine, T::DOSSIER, mois), T::ILLISIBLE, T::sauver)
}

// ------------------------------------------------------------------ l'objet

/// LA PLACE OU UN ENGAGEMENT EST ECRIT : le mois du fichier qui le porte, et son rang dans ce fichier. Elle le designe le
/// temps d'un geste. C'est le fichier de son premier mois (`Objet::fichier`), sauf pour l'engagement qu'un moteur d'avant
/// laissait dans le fichier de son ancien mois quand ses dates le faisaient commencer plus tard : il se lit au mois de
/// ses dates (`tous`), et y passe a sa premiere ecriture (`ecrire_a_sa_place`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceEcrite {
    pub fichier: Mois,
    pub rang: usize,
}

/// Un engagement tel qu'il est ecrit : son premier mois, la place ou il est ecrit, et l'engagement lui-meme, partage :
/// le copier ne recopie pas ce qu'il porte (ses versions) ; on ne recopie que ce qu'on change (`brut_mut`).
#[derive(Debug, Clone)]
pub struct Objet {
    /// Son premier mois, celui de ses dates : le mois du fichier qui le porte (`place`), ou celui ou il se lit
    /// (`PlaceEcrite`).
    pub fichier: Mois,
    pub place: PlaceEcrite,
    /// L'engagement ecrit. TRAVAIL A FAIRE (chaine A) : il se nomme `ecrit` quand `conges.rs` (l. 468-469) ne le lit
    /// plus sous ce nom.
    pub brut: std::sync::Arc<Ecrit>,
    /// L'engagement tel que sa place le porte, lu : ce qu'un retrait de cette place verifie (`effacer`,
    /// `ecrire_a_sa_place`).
    lu: std::sync::Arc<Ecrit>,
}

impl Objet {
    /// La carte de son premier mois.
    pub fn carte(&self) -> &Carte {
        &self.brut.saisie.carte
    }

    /// L'engagement a changer : recopie s'il est partage.
    pub fn brut_mut(&mut self) -> &mut Ecrit {
        std::sync::Arc::make_mut(&mut self.brut)
    }

    /// LE METIER `code` QUE CET ENGAGEMENT CHOISIT, lu tel qu'il l'a choisi (`CodeEmploi::metier_tel_que_choisi`,
    /// `Saisie::metiers_crees`).
    pub fn metier_choisi(&self, code: &droit::emplois::CodeEmploi, lu: &droit::contexte::LuDeLaCompagnie) -> R<droit::emplois::Metier> {
        code.metier_tel_que_choisi(self.brut.saisie.ligne_choisie(code), lu)
    }

    /// Ce que l'import a lu de lui, s'il est importe.
    pub fn pieces(&self) -> Option<&crate::importe::Pieces> {
        self.brut.importe.as_ref()
    }

    /// Le premier mois de l'engagement : celui de son fichier.
    pub fn premier_mois(&self) -> Mois {
        self.fichier
    }

    /// Le dernier mois d'un engagement borne (celui de sa fin) ; `None` pour un contrat sans terme.
    pub fn dernier_mois(&self) -> R<Option<Mois>> {
        let mensuel = self.mensuel()?;
        // La fin de son contrat (`Carte::fin_lue` : un contrat d'usage sans fin dite finit a son dernier jour joue ou
        // planifie) ; sans jour encore, son premier mois : seul un contrat paye au mois court sans terme.
        match self.carte().fin_lue() {
            Some(f) => Ok(Some(f.mois_civil().max(self.fichier))),
            None if !mensuel => Ok(Some(self.fichier)),
            None => Ok(None),
        }
    }

    /// Un contrat paye au mois ?
    pub fn mensuel(&self) -> R<bool> {
        Ok(self.carte().mensuelle()?)
    }

    /// Les mois que la saisie a touches : le premier, ceux qui ont des faits, et ceux ou un terme change.
    pub fn mois_saisis(&self) -> Vec<Mois> {
        let premier = self.fichier;
        let mut v = vec![premier];
        v.extend(self.brut.saisie.faits.keys().copied().filter(|m| *m > premier));
        v.extend(self.avenants().iter().map(|a| Mois::du_jour(&a.depuis)).filter(|m| *m > premier));
        v.sort();
        v.dedup();
        v
    }

    /// L'engagement touche-t-il `mois` ? Du premier mois a celui de sa fin ; sans terme, de son premier mois a toujours.
    /// Valide, il ne touche que ses chapitres (`a_son_chapitre`). Un engagement non actif ne touche plus aucun mois ; un
    /// engagement importe seul (`importe_seul`) n'en touche aucun de la saisie : il se lit (`importe`), rien ne le calcule.
    pub fn couvre(&self, mois: Mois) -> R<bool> {
        Ok(!self.est_non_actif() && !self.importe_seul() && self.a_son_chapitre(mois) && self.dans_ses_bornes(mois)?)
    }

    /// `mois` est-il avant la fin de ses chapitres (`Validation::chapitres_jusqu_a`) ? Vrai pour un engagement qui n'est
    /// pas valide, et pour une validation ecrite sans cette limite.
    pub(crate) fn a_son_chapitre(&self, mois: Mois) -> bool {
        match self.brut.valide.as_ref().and_then(|v| v.chapitres_jusqu_a) {
            Some(dernier) => mois <= dernier,
            None => true,
        }
    }

    /// SA VALIDATION EST-ELLE DE LA FORME NEUVE, celle qui ecrit la page de chacun de ses chapitres : elle porte la fin de
    /// ses chapitres (`Validation::chapitres_jusqu_a`) ; une validation ecrite sans elle est de l'ancienne forme, qui
    /// n'ecrivait ses pages que jusqu'au present. Faux en saisie.
    pub(crate) fn valide_par_chapitres(&self) -> bool {
        self.brut.valide.as_ref().is_some_and(|v| v.chapitres_jusqu_a.is_some())
    }

    /// Est-il importe ? Ses mois repris le sont ; il peut continuer ici (`importe_seul`).
    pub fn est_importe(&self) -> bool {
        self.brut.importe.is_some()
    }

    /// N'est-il qu'importe : tous ses mois sont repris d'un ancien logiciel, et il ne touche aucun mois d'ici. Un contrat
    /// de permanent qui continue ici vit dans le fichier de son premier mois neuf, apres tous ses mois verses
    /// (`importe::ecrire_tous`) : ce mois et les suivants sont de la saisie.
    pub fn importe_seul(&self) -> bool {
        self.pieces().is_some_and(|p| p.paies.keys().max().is_none_or(|m| *m >= self.fichier))
    }

    /// N'est-il plus actif ?
    pub fn est_non_actif(&self) -> bool {
        self.brut.non_actif.is_some()
    }

    /// `mois` est-il entre son premier mois et celui de sa fin, qu'il soit actif ou non ?
    pub(crate) fn dans_ses_bornes(&self, mois: Mois) -> R<bool> {
        if mois < self.fichier {
            return Ok(false);
        }
        Ok(self.dernier_mois()?.is_none_or(|d| mois <= d))
    }

    /// Les mois de l'engagement jusqu'a `jusqu_a` : un engagement borne les a tous ; un contrat sans terme, ceux que la
    /// saisie a touches et ceux qui vont jusqu'a `jusqu_a`.
    pub fn mois_couverts(&self, jusqu_a: Mois) -> R<Vec<Mois>> {
        let fin = match self.dernier_mois()? {
            Some(d) => d,
            None => self.mois_saisis().last().copied().into_iter().fold(jusqu_a.max(self.fichier), Mois::max),
        };
        Ok(self.fichier.jusqu_a(fin))
    }

    /// Valide ?
    pub fn est_valide(&self) -> bool {
        self.brut.valide.is_some()
    }

    /// LA CARTE DE SA DERNIERE VALIDATION : la sienne s'il est valide ; celle que sa modification va remplacer s'il est
    /// rouvert (`etats::modifier`) ; `None` s'il n'a jamais ete valide. Ce qui n'est pas valide n'existe pas : c'est ce
    /// que les autres engagements lisent de lui. Une validation qui ne garde pas sa saisie (`Validation::saisie`) est
    /// comptee comme valide telle que l'engagement est ecrit.
    pub(crate) fn carte_validee(&self) -> Option<&Carte> {
        let v = self.brut.valide.as_ref().or(self.brut.precedente.as_ref())?;
        Some(match &v.saisie {
            Some(s) => &s.carte,
            None => &self.brut.saisie.carte,
        })
    }

    /// Sa carte telle qu'elle etait validee a la fin du `jour` ; `None` : elle ne l'etait pas encore. Une version d'avant qui ne garde
    /// pas sa saisie se lit comme la presente (`carte_validee`).
    pub(crate) fn carte_validee_au(&self, jour: &socle::date::Jour) -> Option<&Carte> {
        let v = self.brut.toutes_les_versions().filter(|v| v.valide_le().is_some_and(|le| le.jour_de_paris() <= *jour)).max_by_key(|v| v.valide_le())?;
        match v.saisie() {
            Some(s) => Some(&s.carte),
            None => self.carte_validee(),
        }
    }

    /// Le jour de sa premiere validation ; `None` : jamais valide ici (un contrat repris).
    pub(crate) fn valide_depuis(&self) -> Option<socle::date::Jour> {
        self.brut.toutes_les_versions().filter_map(|v| v.valide_le()).min().map(|le| le.jour_de_paris())
    }

    /// Ce que l'engagement dit de `mois` : la saisie de ce mois-la, telle que l'ecran la montre et que le calcul la lit
    /// (`None` s'il ne le touche pas). Un engagement non actif dit encore ce qu'il etait, pour qu'il se lise. Elle se lit a
    /// la date, sans relire les mois d'entre-deux : la carte du premier mois, ou, apres lui, ses termes et les faits du
    /// mois ; chaque terme y prend sa valeur au dernier jour du mois (`termes_au`).
    ///
    /// Un contrat paye au mois dont un terme change dans `mois` y porte la date de l'avenant (`date_modification`) : le
    /// document qui dit la modification la date de sa prise d'effet (code du travail R1221-40,
    /// `atelier/reference/sources/code-du-travail/articles-20261029.md`, l. 856), et la DSN date de meme le bloc
    /// S21.G00.41 (41.001). Un changement en cours de mois y porte aussi les termes de la veille (`avant` : le salaire et
    /// la duree du travail, `saisie::Avant`), qui paient ses jours d'avant (`periodes::bornes`, chaque part par
    /// `droit::periodes::part_du_mois`).
    ///
    /// `catalogues` : le catalogue des rubriques de la compagnie, tel que le mur l'a lu (`LuDeLaCompagnie::catalogues`) ;
    /// seule une ligne qui a besoin de sa rubrique le lit, et son refus ne ferme qu'elle.
    pub fn vue(&self, mois: Mois, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<Option<Carte>> {
        if !self.dans_ses_bornes(mois)? {
            return Ok(None);
        }
        let premiere = self.carte();
        let mensuel = self.mensuel()?;
        let mut v = if mois == self.fichier {
            premiere.clone()
        } else {
            let mut v = premiere.du_groupe(&[Groupe::Terme, Groupe::Partage]);
            if mensuel {
                v.recouvrir(&self.lignes_qui_reviennent(mois, catalogues)?);
            }
            match self.faits_de(mois) {
                Some(f) => v.recouvrir(f),
                None if !mensuel => v.lignes = Some(self.lignes_du_planning(mois, catalogues)?),
                None => {}
            }
            v
        };
        self.termes_au(&mut v, &mois.dernier_jour());
        v.cadre = self.cadre_garde(&mois.dernier_jour());
        v.metier_cree = v.metier.as_ref().and_then(|c| self.brut.saisie.ligne_choisie(c)).cloned();
        v.place = Some(self.place);
        if mois > self.fichier && mensuel {
            self.avenant_du_mois(&mut v, mois)?;
        }
        for k in Champ::des(&[Groupe::Partage]) {
            v.prendre(premiere, k);
        }
        if mois > self.fichier && !mensuel {
            // Un contrat d'usage qui ne dit pas son debut commence a son premier jour joue, celui de son premier mois :
            // les mois suivants le declarent (S21.G00.40.001) et ne le prennent pas pour une embauche.
            if v.debut.is_none() {
                v.debut = crate::debut_brut(&self.brut);
            }
            v.jours_contrat = Some(Jours::du_compte(premiere.jours_du_contrat()));
        }
        if let Some(lignes) = v.lignes.take() {
            // Seule une ligne d'unites et d'heures lit sa rubrique.
            v.lignes = Some(lignes.into_iter().map(|l| Self::heures_lues(catalogues, l, mois)).collect::<R<Vec<_>>>()?);
        }
        Ok(Some(v))
    }

    /// La vue de `mois` (`vue`), avec la validation de l'engagement.
    fn vue_validee(&self, mois: Mois, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<Option<Carte>> {
        let valide = self.brut.valide.as_ref().map(|x| crate::saisie::Validee { le: Some(x.le.clone()), paie_ecrite: None });
        Ok(self.vue(mois, catalogues)?.map(|v| Carte { valide, ..v }))
    }

    /// LES RAPPELS DE SALAIRE QUI CORRIGENT `mois` ET SONT VERSES AVANT `verse` (`ligne::RappelDeSalaire`) : les lignes de
    /// rappel que les cartes des mois d'entre les deux disent pour lui, dans l'ordre de ces mois et de leurs lignes. Le
    /// rappel verse en `verse` se cotise sur la paie de `mois` qui les compte deja (`etats::rappels_verses`). Seules
    /// comptent les cartes d'un mois que l'engagement touche (`dans_ses_bornes`) : un contrat raccourci apres la saisie
    /// garde dans son fichier les faits des mois qu'il a quittes, qu'aucune carte ne montre plus, et ce qui n'est sur
    /// aucune carte ne s'est pas verse.
    pub fn rappels_verses_avant(&self, mois: Mois, verse: Mois) -> R<Vec<crate::LignePaie>> {
        let s = &self.brut.saisie;
        let mut out = Vec::new();
        for (v, carte) in std::iter::once((self.fichier, &s.carte)).chain(s.faits.iter().map(|(m, f)| (*m, f))) {
            if v <= mois || v >= verse || !self.dans_ses_bornes(v)? {
                continue;
            }
            out.extend(carte.lignes().iter().filter(|l| self.rappelle(l, mois)).cloned());
        }
        Ok(out)
    }

    /// LA LIGNE `l` EST-ELLE UN RAPPEL DE SALAIRE DE `mois` DE CE CONTRAT : son mois rappele est `mois`, et son contrat est
    /// le sien, qu'elle le nomme ou non (`ligne::MoisRappele::contrat_vise`, sur une carte de ce contrat).
    pub fn rappelle(&self, l: &crate::LignePaie, mois: Mois) -> bool {
        let numero = self.carte().numero.as_ref();
        l.rappel().and_then(|r| r.mois_rappele.as_ref()).is_some_and(|m| m.mois == mois && m.contrat_vise(numero) == numero)
    }

    /// LA LIGNE `l` DE `mois`, SES HEURES LUES A LEUR PLACE (`LignePaie::heures_tenues`, dans l'unite de sa rubrique) : une
    /// ligne ecrite avant que ses jours disent leurs heures les porte sur ses jours du mois, la ou la route les montre et
    /// ou la page les renvoie, et le calcul les lit de meme. Seule sa rubrique dit ou elles vont : une ligne dont la
    /// rubrique ne se lit pas (absente du catalogue, ou un catalogue de la compagnie mal decrit) reste telle qu'elle est
    /// ecrite, et la carte qui en a besoin dit pourquoi, elle seule : son calcul et le Detail de la route du mois lisent
    /// la meme rubrique (`Catalogues::rubrique`) et refusent avec sa phrase. La vue du mois ne ferme rien
    /// pour elle (« Le logiciel est doux ») ; seul le disque qui refuse remonte (`socle::echec::de_cote`). `catalogues` :
    /// celui de la compagnie, que seule une ligne d'unites et d'heures lit.
    pub(crate) fn heures_lues(catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>, l: crate::LignePaie, mois: Mois) -> R<crate::LignePaie> {
        let crate::LignePaie::UnitesEtHeures(_) = &l else {
            return Ok(l);
        };
        let lue = socle::echec::de_cote(catalogues.clone().and_then(|c| c.rubrique_du_code(l.rubrique(), &l.jour_de_sa_rubrique(mois))))?;
        Ok(match lue.flatten() {
            Some(r) => l.heures_tenues(&r)?,
            None => l,
        })
    }

    /// LES JOURS JOUES QU'IL ECRIT APRES `mois` : ceux du premier mois d'apres dont les faits ont des lignes qui en ont
    /// (des jours payes ce mois-la, que `garder_les_bornes` garde), et ce mois ; `None` : apres `mois`, il n'a que son
    /// planning.
    pub fn joue_apres(&self, mois: Mois) -> Option<(Mois, Vec<Jour>)> {
        self.brut.saisie.faits.range(mois.suivant()..).find_map(|(m, f)| {
            let jours: Vec<Jour> = f.dates().iter().map(crate::DateDeLigne::jour).collect();
            (!jours.is_empty()).then_some((*m, jours))
        })
    }

    /// SON DERNIER JOUR JOUE, tous mois compris (sa premiere carte et les faits de chaque mois d'apres) ; `None` : aucun.
    pub fn dernier_jour_joue(&self) -> Option<Jour> {
        std::iter::once(self.carte()).chain(self.brut.saisie.faits.values()).flat_map(|c| c.dates()).map(|d| d.jour()).max()
    }

    /// Les faits que `mois` (apres le premier) dit de lui seul, s'il en dit.
    fn faits_de(&self, mois: Mois) -> Option<&Carte> {
        self.brut.saisie.faits.get(&mois)
    }

    /// Ses avenants, du plus ancien au plus recent.
    pub fn avenants(&self) -> &[Avenant] {
        &self.brut.saisie.avenants
    }

    /// Pose dans `v` chaque avenant venu au plus tard le `jour`.
    fn termes_au(&self, v: &mut Carte, jour: &Jour) {
        for a in self.avenants().iter().filter(|a| a.depuis <= *jour) {
            v.recouvrir(&a.termes);
            for c in &a.retires {
                v.ote(*c);
            }
        }
    }

    /// LA CLE GARDEE `cadre` AU `jour` (`saisie::Carte.cadre`) : celle du premier mois, puis chaque avenant venu qui la
    /// redit ou la retire, comme un terme (`termes_au`), quel que soit le metier : une carte ecrite quand elle etait une
    /// case se calcule comme alors. Un avenant neuf qui change le metier la retire (`dater`).
    fn cadre_garde(&self, jour: &Jour) -> Option<bool> {
        let mut cadre = self.carte().cadre;
        for a in self.avenants().iter().filter(|a| a.depuis <= *jour) {
            if a.retire_le_cadre {
                cadre = None;
            } else if a.termes.cadre.is_some() {
                cadre = a.termes.cadre;
            }
        }
        cadre
    }

    /// LES TERMES DU CONTRAT A SON DERNIER AVENANT : ceux du premier mois, et chacun de ses avenants, du plus ancien au plus
    /// recent. Un contrat sans avenant a les termes de son premier mois.
    pub fn derniers_termes(&self) -> Carte {
        let mut v = self.carte().du_groupe(&[Groupe::Terme]);
        for a in self.avenants() {
            v.recouvrir(&a.termes);
            for c in &a.retires {
                v.ote(*c);
            }
        }
        v
    }

    /// Les termes du contrat au `jour` : ceux du premier mois, et chaque avenant venu jusqu'a lui.
    fn termes_a(&self, jour: &Jour) -> Carte {
        let mut v = self.carte().du_groupe(&[Groupe::Terme]);
        self.termes_au(&mut v, jour);
        v
    }

    /// L'avenant de `mois` dans sa vue `v` (voir `vue`) : le dernier jour du mois ou un terme change, et, s'il n'est pas
    /// le 1er, les termes de la veille quand le salaire ou la duree du travail changent (l'avenant change autre chose :
    /// il se date, rien ne se coupe).
    fn avenant_du_mois(&self, v: &mut Carte, mois: Mois) -> R<()> {
        let Some(j) = self.avenants().iter().map(|a| a.depuis).filter(|j| mois.contient(j)).max() else { return Ok(()) };
        v.date_modification = Some(j);
        if j.premier_du_mois() {
            return Ok(());
        }
        let a = self.termes_a(&j.veille()?);
        let quotite = |x: &Carte| -> R<Option<Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>>> {
            Ok(match x.quotite_contrat {
                Some(q) => Some(q),
                None => x.nature_lue()?.quotite_reference_defaut().map(socle::grandeurs::courte),
            })
        };
        let avant = Avant { salaire_mensuel: a.salaire_mensuel.clone(), quotite_contrat: quotite(&a)? };
        let apres = Avant { salaire_mensuel: v.salaire_mensuel.clone(), quotite_contrat: quotite(v)? };
        if socle::ecriture::canonique(&avant) != socle::ecriture::canonique(&apres) {
            v.avant = Some(avant);
        }
        Ok(())
    }

    /// LES LIGNES D'UN MOIS SANS FAITS d'un contrat d'usage : les jours que les lignes du dernier mois qui en dit (le
    /// premier, ou un mois qui a ses faits) ont mis au planning de `mois` ; une ligne par ligne qui en a, a la meme
    /// rubrique, au meme taux et au meme lieu, ses jours de `mois` en dates et ceux d'apres au planning ; une par date
    /// quand l'unite se compte ainsi (`QuantiteDeLigne::par_dates` : un cachet, une journee, un service, une nuitee...) ;
    /// une autre (des heures, des repas) ne se deduit pas d'un nombre de jours : sans quantite, a completer
    /// (`mois_a_completer`) ; sous une validation d'avant ces mois a completer, nulle, comme son fichier l'a ecrite
    /// (`crate::lignes_du_planning`). Sans planning, aucune ligne.
    fn lignes_du_planning(&self, mois: Mois, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<Vec<crate::LignePaie>> {
        let faits = &self.brut.saisie.faits;
        let dit = faits.keys().filter(|m| **m < mois && **m > self.fichier).max();
        let source = match dit {
            Some(m) => faits[m].lignes(),
            None => self.carte().lignes(),
        };
        crate::lignes_du_planning(catalogues, source, mois, !self.mois_a_completer())
    }

    /// LES MOIS SANS FAITS ATTENDENT LEUR QUANTITE (`Validation::mois_a_completer`) comme la validation de l'engagement
    /// (la sienne, ou celle que sa modification remplacera) les a ecrits, et la validation qui vient le garde ; un
    /// engagement jamais valide les attend.
    pub(crate) fn mois_a_completer(&self) -> bool {
        match self.brut.valide.as_ref().or(self.brut.precedente.as_ref()) {
            Some(v) => v.mois_a_completer,
            None => true,
        }
    }

    /// LES LIGNES QUI REVIENNENT CHAQUE MOIS D'UN CONTRAT PAYE AU MOIS, telles que `mois` les tient sans rien dire (Leandre,
    /// 02/12/2026 : « ça se reproduit tous les mois, c'est toujours le même remboursement, à moins qu'on change le
    /// truc ») : celles de l'abonnement de transport (`crate::ABONNEMENT_TRANSPORT`, une ligne pour le mois, sans jour :
    /// `ligne::FormeSaisie::Abonnement`) et celles d'un avantage en nature qui vaut pour le mois (un logement, un vehicule :
    /// `crate::avantage_du_mois`) du dernier mois avant lui qui dit ses lignes (un mois qui a ses faits, ou le premier),
    /// telles qu'il les dit. Un mois qui dit ses lignes sans elles les arrete, un mois qui les change les change pour la
    /// suite. Les autres lignes d'un mois (un repas, fourni ou de frais, une nuitee) sont ses faits : elles ne reviennent
    /// pas. Rendues en carte (`Carte::default()` quand aucune ne revient), ce que le mois tient seul (`vue`,
    /// `poser_le_mois`). Seul un mois qui a des lignes lit le catalogue.
    fn lignes_qui_reviennent(&self, mois: Mois, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<Carte> {
        let dites = self.brut.saisie.faits.range(..mois).rev().find_map(|(_, f)| f.lignes.as_deref());
        let source = match dites {
            Some(l) => l,
            None => self.carte().lignes(),
        };
        if source.is_empty() {
            return Ok(Carte::default());
        }
        let catalogues = catalogues.as_deref().map_err(Clone::clone)?;
        let regles = catalogues.regles();
        let mut reviennent: Vec<crate::LignePaie> = Vec::new();
        for l in source {
            let revient = regles.de(l.rubrique()) == crate::ABONNEMENT_TRANSPORT
                || crate::avantage_du_mois(&catalogues.rubrique(l.rubrique(), &mois.dernier_jour())?, l);
            if revient {
                reviennent.push(l.clone());
            }
        }
        if reviennent.is_empty() {
            return Ok(Carte::default());
        }
        Ok(Carte { lignes: Some(reviennent), ..Carte::default() })
    }
}

/// LE DERNIER JOUR OU UN SPECTACLE EST ENGAGE : la fin la plus tardive de ses engagements (`Le`), ou un engagement
/// paye au mois qui n'a pas encore de fin et le tient en cours (`SansFin`), ou un engagement qui le nomme et dont la fin
/// ne se lit pas (sa nature n'est pas une que le moteur connait) : rien ne se decide de lui (`Indecis`).
///
/// Dernier jour engagé d'un spectacle : la fin la plus tardive des engagements actifs qui le nomment, importés compris,
/// ou un contrat payé au mois sans fin qui le tient en cours, ou indécis quand un engagement qui le nomme ne dit pas sa
/// fin lisible ; seul le rangement des spectacles endormis le lit, `derniers_jours_engages`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DernierJourEngage {
    Le(Jour),
    SansFin,
    Indecis,
}

/// Les fichiers des engagements d'une compagnie tels qu'ils viennent d'etre lus : chaque mois, et ce que son fichier
/// contient (`disque::forme::partagee` : la meme forme tant que les octets sont les memes).
type Lus = Vec<(Mois, std::sync::Arc<FichierDuMois>)>;

/// Le stock qu'un geste a deja tire (`Stock::du_dossier`) : un geste demande le stock des milliers de fois, et ne
/// relit ses fichiers qu'apres y avoir ecrit.
#[derive(Default)]
struct StockDuGeste(std::sync::Mutex<Option<std::sync::Arc<Stock>>>);

/// Deux lectures ont-elles trouve exactement les memes fichiers, aux memes octets ?
fn memes(a: &Lus, b: &Lus) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|((m, x), (n, y))| m == n && std::sync::Arc::ptr_eq(x, y))
}

/// Les fichiers des engagements d'une compagnie qui ne se lisent pas : chaque mois, et le refus de sa lecture.
type Illisibles = Vec<(Mois, socle::echec::Echec)>;

/// LES FICHIERS DES ENGAGEMENTS, LUS CHACUN A PART (« Vide et illisible ») : un fichier qui ne se lit pas ne se prend
/// pas pour vide ; il se met de cote avec son refus, qui dit quoi faire (`illisible`), et les autres se lisent. Une panne
/// du disque remonte.
fn lus(racine: &Path) -> R<(Lus, Illisibles)> {
    let mut out = Vec::new();
    let mut illisibles = Vec::new();
    for f in fichiers(racine)? {
        match lire_partage(racine, f) {
            Ok(Some(v)) => out.push((f, v)),
            Ok(None) => {}
            Err(e) if e.vient_du_disque() => return Err(e),
            Err(e) => illisibles.push((f, illisible(f, e))),
        }
    }
    Ok((out, illisibles))
}

/// LE REFUS D'UN FICHIER D'ENGAGEMENTS QUI NE SE LIT PAS (celui de `mois`) : ce qui ne s'y lit pas, quoi faire, et ce qui
/// l'attend. Ses cartes ne se montrent pas et rien de ce mois ne se calcule tant qu'il ne se lit pas ; ce qui a besoin
/// de ses engagements attend aussi (`Stock::les_fichiers_se_lisent_jusqu_a`, `Stock::tous_les_fichiers_se_lisent`) : les
/// mois d'apres, ou un de ses engagements peut courir, comme ce qui lit tous les engagements ; les mois d'avant se
/// lisent. Remis, il se relit au geste suivant.
fn illisible(mois: Mois, e: socle::echec::Echec) -> socle::echec::Echec {
    e.reformuler(|p| {
        format!(
            "{} : le fichier de ses engagements ({}/{}.json) ne se lit pas : {} Le remettre tel qu'il était, d'une sauvegarde. D'ici là, ce mois et les mois d'après, où un de ses engagements peut courir, attendent ce fichier, comme un numéro de contrat à donner et l'historique d'un salarié. Les mois d'avant se lisent.",
            mois.libelle(Graphie::Accentuee),
            DOSSIER.texte(),
            mois,
            p
        )
    })
}

/// Deux lectures ont-elles trouve les memes fichiers illisibles, pour la meme raison ?
fn memes_illisibles(a: &Illisibles, b: &Illisibles) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|((m, x), (n, y))| m == n && x.phrase == y.phrase)
}

/// L'OBJET `i` TOUCHE-T-IL UN MOIS (`Stock::touche`) : non ; oui, et il s'y lit ; oui, mais ses bornes ne se
/// calculent pas (le refus, pour lui seul).
enum Touche {
    Non,
    Oui,
    Refuse(socle::echec::Echec),
}

/// LA FIN DE L'ENGAGEMENT `o` POUR LES MOIS QU'IL TOUCHE (`Objet::dernier_mois`) : `None` court sans terme. Des bornes
/// qui ne se calculent pas ne disent pas ou il s'arrete : valide, il court (`Stock::touche` le montre en refus chaque
/// mois d'apres) ; en saisie, il n'a que son mois.
fn fin_ou_sans_terme(o: &Objet) -> Option<Mois> {
    match o.dernier_mois() {
        Ok(f) => f,
        Err(_) if o.carte_validee().is_some() => None,
        Err(_) => Some(o.fichier),
    }
}

/// UNE CARTE DU MOIS QUI NE SE LIT PAS : son engagement, l'adresse de sa carte (`None` : il n'a pas de numero, ou le
/// partage avec un autre ; la route `ouverture` lui en donne un), et le refus de sa lecture (ses bornes ou sa saisie
/// de ce mois ne se calculent pas). Elle reste une carte : son adresse se connait sans calcul, ses gestes avec, et elle
/// ne ferme que ce qui a besoin d'elle (`Stock::toutes_les_validees_se_lisent`).
#[derive(Debug, Clone)]
pub struct CarteRefusee {
    pub objet: Objet,
    pub adresse: Option<AdresseDeLaCarte>,
    pub refus: socle::echec::Echec,
    /// Elle n'a pas encore de numero (`AVANT_LES_NUMEROS`) : rien d'elle n'est faux, l'ouverture le lui donne.
    pub attend_son_numero: bool,
}

impl CarteRefusee {
    /// Son salarie et son contrat, tels que l'ecran les nomme (son nom, comme `etats::qui_de`), pour un refus.
    pub fn qui(&self, lu: &droit::contexte::LuDeLaCompagnie) -> String {
        qui_de_l_objet(&self.objet, lu)
    }

    /// Est-elle validee (ou modifiee depuis sa validation) ? Ce qui lit les paies validees a besoin d'elle.
    pub fn est_validee(&self) -> bool {
        self.objet.carte_validee().is_some()
    }

    /// Sa validation, telle que la carte fermee la montre (`None` : elle est en saisie).
    pub fn validee(&self) -> Option<crate::saisie::Validee> {
        self.objet.brut.valide.as_ref().map(|x| crate::saisie::Validee { le: Some(x.le.clone()), paie_ecrite: None })
    }

    /// LE REFUS DE CE QUI A BESOIN D'ELLE dans `mois` (une declaration, un document, un total, le bilan du mois) : il la
    /// nomme et dit le sien. Celle qui attend son numero (`AVANT_LES_NUMEROS`) se lit bien : son refus se dit seul.
    pub fn refus_pour(&self, lu: &droit::contexte::LuDeLaCompagnie, mois: Mois) -> socle::echec::Echec {
        if self.attend_son_numero {
            return self.refus.clone();
        }
        refus_d_une_carte(mois, self.est_validee(), &self.qui(lu), &self.refus)
    }
}

/// LE REFUS DE CE QUI A BESOIN D'UNE CARTE QUI NE SE LIT PAS dans `mois` : il nomme la carte (`qui`, validee ou non) et
/// dit le sien (`refus`).
pub fn refus_d_une_carte(mois: Mois, validee: bool, qui: &str, refus: &socle::echec::Echec) -> socle::echec::Echec {
    let sorte = if validee { "la carte validée" } else { "la carte" };
    refus.clone().reformuler(|p| format!("{} : {} de {} ne se lit pas : {}", mois.libelle(Graphie::Accentuee), sorte, qui, p))
}

/// L'ENGAGEMENT `o` NOMME POUR UN REFUS : son salarie et son contrat, tels que l'ecran les nomme (son nom, comme
/// `etats::qui_de`), sans calcul.
pub fn qui_de_l_objet(o: &Objet, lu: &droit::contexte::LuDeLaCompagnie) -> String {
    let debut = crate::debut_brut(&o.brut);
    // Sa fiche, telle qu'elle est au premier jour du contrat ; sans nom, ou sans ce jour, sa cle.
    let nom = match &o.carte().salarie {
        Some(c) => match debut.and_then(|d| lu.salaries.fiches.get(c).and_then(|f| f.au(&d).nomme())) {
            Some(nom) => nom,
            None => c.to_string(),
        },
        None => "Cet engagement".to_string(),
    };
    match debut {
        Some(d) => format!("{} (contrat du {})", nom, d.jj_mm_aaaa()),
        None => nom,
    }
}

/// LE MOIS TEL QUE LE STOCK LE LIT (`Stock::lu_du_mois`) : chaque engagement qui le touche s'y lit (`objets`, au meme
/// rang que les cartes de `vue` et que leurs `adresses`) ou y est refuse, pour lui seul (`refusees`).
struct MoisLu {
    vue: Option<std::sync::Arc<VueDuMois>>,
    objets: Vec<Objet>,
    adresses: Vec<AdresseDeLaCarte>,
    refusees: Vec<CarteRefusee>,
}

/// LES NUMEROS D'ENGAGEMENT QUE PORTENT PLUS D'UN ENGAGEMENT des objets `objets` (`Stock::du_numero`).
fn doublons(objets: &[Objet]) -> std::collections::BTreeSet<NumeroDEngagement> {
    let mut vus = std::collections::BTreeSet::new();
    objets.iter().filter_map(|o| o.brut.numero_d_engagement).filter(|n| !vus.insert(*n)).collect()
}

/// LE STOCK DES ENGAGEMENTS D'UNE COMPAGNIE : ses fichiers d'engagements tels qu'ils sont lus, les engagements qu'on en
/// tire (chacun au mois de ses dates, `au_mois_de_ses_dates`) et les bornes de chacun (son dernier mois), tirees avec
/// lui, et le catalogue des rubriques avec lequel ils se lisent (`Objet::vue`). Une valeur, tiree purement de ses
/// fichiers et du catalogue (`Stock::tirer`) ; tout ce qu'on lit des engagements se lit sur elle. Ce qu'on en a deja vu
/// (la saisie d'un mois, l'historique d'un salarie) se garde avec elle : un autre stock, d'autres fichiers ou un autre
/// catalogue, le refait.
pub struct Stock {
    fichiers: Lus,
    /// Les fichiers qui ne se lisent pas (`lus`) : leur mois refuse (`lu_du_mois`), les autres se lisent.
    illisibles: Illisibles,
    objets: Vec<Objet>,
    derniers: Vec<R<Option<Mois>>>,
    /// Les numeros d'engagement que plus d'un engagement porte (`doublons`).
    doublons: std::collections::BTreeSet<NumeroDEngagement>,
    catalogues: R<std::sync::Arc<droit::catalogue::Catalogues>>,
    /// Chaque mois deja lu (`lu_du_mois`).
    vues: std::sync::Mutex<BTreeMap<Mois, std::sync::Arc<MoisLu>>>,
    /// L'historique des engagements valides d'un salarie jusqu'a un mois, deja tire (`mois_valides`).
    historiques: std::sync::Mutex<BTreeMap<(IdSalarie, Mois), std::sync::Arc<Vec<MoisValide>>>>,
}

impl Stock {
    /// LE STOCK TIRE DES FICHIERS `fichiers` ET DU CATALOGUE `catalogues` : chaque engagement de chaque fichier, au mois
    /// de ses dates. Les engagements d'un fichier que le stock `avant` a tires des memes octets (`Arc::ptr_eq`) avec le
    /// meme catalogue sont ceux qu'il a tires. Il ne lit rien.
    fn tirer((fichiers, illisibles): (Lus, Illisibles), catalogues: R<std::sync::Arc<droit::catalogue::Catalogues>>, avant: Option<&Stock>) -> Stock {
        let mut tires: Vec<(Objet, R<Option<Mois>>)> = Vec::new();
        for (f, m) in &fichiers {
            let inchange = avant.filter(|v| v.fichiers.iter().any(|(n, y)| n == f && std::sync::Arc::ptr_eq(m, y)));
            if let Some(v) = inchange {
                tires.extend(v.objets.iter().zip(&v.derniers).filter(|(o, _)| o.place.fichier == *f).map(|(o, d)| (o.clone(), d.clone())));
                continue;
            }
            for (rang, e) in m.engagements.iter().enumerate() {
                let e = std::sync::Arc::new(e.clone());
                let mut o = Objet { fichier: *f, place: PlaceEcrite { fichier: *f, rang }, brut: e.clone(), lu: e };
                au_mois_de_ses_dates(&mut o, &catalogues);
                let dernier = o.dernier_mois();
                tires.push((o, dernier));
            }
        }
        tires.sort_by_key(|(o, _)| (o.fichier, o.place));
        let (objets, derniers): (Vec<Objet>, _) = tires.into_iter().unzip();
        let doublons = doublons(&objets);
        Stock { fichiers, illisibles, objets, derniers, doublons, catalogues, vues: Default::default(), historiques: Default::default() }
    }

    /// LE STOCK DE LA COMPAGNIE `racine`, tire de ses fichiers d'engagements tels que le geste les lit (`lus`), ceux du
    /// brouillon ouvert compris, et du catalogue des rubriques `catalogues` tel que le mur l'a lu (`mur::catalogues`) ;
    /// un catalogue illisible ne refuse que ce qui lit une ligne par lui (`Objet::vue`). Il ne se retire que si ses
    /// fichiers ont change depuis le dernier tire (`memes`), ou si `catalogues` ne dit pas les memes rubriques que celui
    /// du dernier tire (`Catalogues::dit_les_memes`) ; sinon c'est le meme. Partage : on n'y touche pas.
    pub fn du_dossier(racine: &Path, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<std::sync::Arc<Stock>> {
        type Gardes = std::sync::Mutex<std::collections::HashMap<PathBuf, std::sync::Arc<Stock>>>;
        static GARDES: std::sync::OnceLock<Gardes> = std::sync::OnceLock::new();
        let meme_catalogue = |s: &Stock| matches!((&s.catalogues, catalogues), (Ok(a), Ok(b)) if a.dit_les_memes(b));
        // Le stock du geste : ce que le geste ecrit sous le dossier des engagements le defait (`une_fois_par_geste`).
        let du_geste = disque::forme::une_fois_par_geste(&racine.join(Dossier::Engagements.nom()), || Ok(StockDuGeste::default()))?;
        if let Some(s) = verrouille(&du_geste.0).as_ref().filter(|s| meme_catalogue(s)) {
            return Ok(s.clone());
        }
        let gardes = GARDES.get_or_init(Default::default);
        let fichiers = lus(racine)?;
        let avant = verrouille(gardes).get(racine).cloned().filter(|s| meme_catalogue(s));
        let out = match avant.as_ref().filter(|s| memes(&s.fichiers, &fichiers.0) && memes_illisibles(&s.illisibles, &fichiers.1)) {
            Some(s) => s.clone(),
            None => {
                let out = std::sync::Arc::new(Stock::tirer(fichiers, catalogues.clone(), avant.as_deref()));
                socle::fichiers::ranger(gardes, racine.to_path_buf(), out.clone());
                out
            }
        };
        *verrouille(&du_geste.0) = Some(out.clone());
        Ok(out)
    }

    /// TOUS LES ENGAGEMENTS, fichier par fichier, du plus ancien au plus recent, dans l'ordre de chaque fichier. Refus :
    /// un fichier ne se lit pas (`tous_les_fichiers_se_lisent`) ; ce qu'il porte ne se prend pas pour rien.
    pub fn objets(&self) -> R<Vec<Objet>> {
        self.tous_les_fichiers_se_lisent()?;
        Ok(self.objets.clone())
    }

    /// Les engagements des fichiers qui se lisent, pour qui juge lui-meme son horizon : le releve des importes
    /// (`importe::releves`), dont chaque lecture refuse quand un fichier de son horizon ne se lit pas ; la ligne du
    /// temps de l'Historique, qui montre ce qui se lit.
    pub fn objets_des_fichiers_lus(&self) -> &[Objet] {
        &self.objets
    }

    /// CE QUI LIT LES ENGAGEMENTS DE TOUS LES MOIS (un numero de contrat a donner, un contrat a trouver par son numero,
    /// l'anciennete d'un salarie) refuse tant qu'un fichier d'engagements ne se lit pas : ce qu'il porte ne se devine pas,
    /// et un numero de contrat qu'il porte ne se redonne pas (regle 4). Le refus nomme le premier (`illisible`).
    pub fn tous_les_fichiers_se_lisent(&self) -> R<()> {
        match self.illisibles.first() {
            Some((_, e)) => Err(e.clone()),
            None => Ok(()),
        }
    }

    /// LE DERNIER JOUR OU CHAQUE SPECTACLE EST ENGAGE, par les engagements actifs qui le nomment (leur carte, leurs
    /// avenants), importes compris. La fin d'un engagement est celle de son contrat (`Carte::fin_lue` : un contrat
    /// d'usage sans fin dite finit a son dernier jour joue ou planifie) ; un contrat paye au mois sans fin le tient en
    /// cours ; une carte qui n'a encore aucun jour n'engage pas le spectacle. Un spectacle absent n'est engage par rien.
    /// Un engagement dont la nature ne se lit pas laisse indecis les spectacles qu'il nomme (`Indecis`), et eux seuls.
    /// Refus : un fichier d'engagements ne se lit pas (`tous_les_fichiers_se_lisent`) : il peut engager tout spectacle.
    pub fn derniers_jours_engages(&self) -> R<BTreeMap<droit::contexte::IdSpectacle, DernierJourEngage>> {
        self.tous_les_fichiers_se_lisent()?;
        let mut out: BTreeMap<droit::contexte::IdSpectacle, DernierJourEngage> = BTreeMap::new();
        for o in self.objets.iter().filter(|o| !o.est_non_actif()) {
            // Sans fin lue : un contrat au mois qui court tient le spectacle ; une carte sans jour, ou dont la nature
            // n'est pas encore dite (une saisie commencee), ne l'engage pas encore.
            let dernier = match (o.carte().fin_lue(), o.carte().nature) {
                (Some(f), _) => DernierJourEngage::Le(f),
                (None, Some(n)) => match n.proprietes() {
                    Ok(p) if p.mensuelle() => DernierJourEngage::SansFin,
                    Ok(_) => continue,
                    Err(e) if e.vient_du_disque() => return Err(e),
                    Err(_) => DernierJourEngage::Indecis,
                },
                (None, None) => continue,
            };
            let nommes = std::iter::once(&o.carte().spectacle).chain(o.avenants().iter().map(|a| &a.termes.spectacle)).flatten();
            for s in nommes {
                let plus_tard = match (out.get(s), dernier) {
                    (None, d) => d,
                    (Some(DernierJourEngage::Indecis), _) | (_, DernierJourEngage::Indecis) => DernierJourEngage::Indecis,
                    (Some(DernierJourEngage::SansFin), _) | (_, DernierJourEngage::SansFin) => DernierJourEngage::SansFin,
                    (Some(DernierJourEngage::Le(a)), DernierJourEngage::Le(b)) => DernierJourEngage::Le((*a).max(b)),
                };
                out.insert(s.clone(), plus_tard);
            }
        }
        // Un engagement dont rien ne se lit plus : ce qu'il nomme encore reste indecis.
        for s in self.abimes().flat_map(|(_, a)| a.dit(Champ::Spectacle)) {
            out.insert(s, DernierJourEngage::Indecis);
        }
        Ok(out)
    }

    /// `mois` est-il entre le premier et le dernier mois de l'objet de rang `i` ?
    fn dans_ses_bornes(&self, i: usize, mois: Mois) -> R<bool> {
        let o = &self.objets[i];
        if mois < o.fichier {
            return Ok(false);
        }
        Ok(match &self.derniers[i] {
            Ok(Some(d)) => mois <= *d,
            Ok(None) => true,
            Err(e) => return Err(e.clone()),
        })
    }

    /// L'OBJET DE RANG `i` TOUCHE-T-IL `mois` (`Touche`) ? Du premier mois a celui de sa fin (`derniers`), dans ses
    /// chapitres s'il est valide ; jamais s'il n'est plus actif ou n'est qu'importe. Ses bornes qui ne se calculent pas ne
    /// ferment que lui : il touche alors son propre mois, et, valide, chacun d'apres (sa paie peut y etre), en refus.
    fn touche(&self, i: usize, mois: Mois) -> Touche {
        let o = &self.objets[i];
        if o.fichier > mois || o.est_non_actif() || o.importe_seul() || !o.a_son_chapitre(mois) {
            return Touche::Non;
        }
        match &self.derniers[i] {
            Ok(Some(d)) if mois > *d => Touche::Non,
            Ok(_) => Touche::Oui,
            Err(e) if o.fichier == mois || o.carte_validee().is_some() => Touche::Refuse(e.clone()),
            Err(_) => Touche::Non,
        }
    }

    /// L'objet de rang `i` touche-t-il `mois`, lu ou en refus (`touche`) ?
    fn couvre(&self, i: usize, mois: Mois) -> bool {
        !matches!(self.touche(i, mois), Touche::Non)
    }

    /// LES ENGAGEMENTS QUI SE LISENT DANS `mois`, dans l'ordre de l'ecran : ceux des fichiers d'avant qui courent encore,
    /// puis ceux du mois (`MoisLu::objets`). Une carte qui ne se lit pas n'y est pas : elle est a part, avec son refus
    /// (`refusees_du_mois`), et ne ferme pas les autres. Refus : le fichier du mois ne se lit pas (`illisible`).
    pub fn du_mois(&self, mois: Mois) -> R<Vec<Objet>> {
        Ok(self.lu_du_mois(mois)?.objets.clone())
    }

    /// L'ADRESSE DE LA CARTE DE CHAQUE ENGAGEMENT QUI SE LIT DANS `mois`, au meme rang que `du_mois`.
    pub fn adresses_du_mois(&self, mois: Mois) -> R<Vec<AdresseDeLaCarte>> {
        Ok(self.lu_du_mois(mois)?.adresses.clone())
    }

    /// LES CARTES DE `mois` QUI NE SE LISENT PAS (`CarteRefusee`), chacune avec son refus : ce que l'ecran montre d'elles.
    pub fn refusees_du_mois(&self, mois: Mois) -> R<Vec<CarteRefusee>> {
        Ok(self.lu_du_mois(mois)?.refusees.clone())
    }

    /// LES CARTES VALIDEES DE `mois` QUI MANQUENT A CE QUI LES VEUT TOUTES (une declaration, un document) : celles qui ne se
    /// lisent pas (`refusees_du_mois`), et celles a refaire (`ARefaire`), que l'ecran montre avec ce
    /// qui s'en lit. Une dont les dates ou les jours ne se lisent plus manque aussi a chaque mois d'apres,
    /// jusqu'a la fin de ses chapitres.
    pub fn attendues_du_mois(&self, mois: Mois) -> R<Vec<CarteRefusee>> {
        self.attendues(mois, &|_| true)
    }

    /// `attendues_du_mois`, parmi les cartes a refaire que `garder` retient.
    fn attendues(&self, mois: Mois, garder: &dyn Fn(&ARefaire) -> bool) -> R<Vec<CarteRefusee>> {
        let mut out = self.refusees_du_mois(mois)?;
        for (i, o) in self.objets.iter().enumerate() {
            let Some(a) = o.brut.a_refaire.as_ref().filter(|a| garder(a) && a.validee && o.est_valide() && !o.est_non_actif() && out.iter().all(|c| c.objet.place != o.place)) else { continue };
            let jusque_la = o.brut.valide.as_ref().and_then(|v| v.chapitres_jusqu_a).is_none_or(|d| mois <= d);
            if !self.couvre(i, mois) && !(a.bornes_perdues && o.fichier <= mois && jusque_la) {
                continue;
            }
            let adresse = AdresseDeLaCarte::de_l_engagement(o, mois).ok();
            out.push(CarteRefusee { objet: o.clone(), adresse, refus: refus(a.dit()), attend_son_numero: false });
        }
        Ok(out)
    }

    /// Chaque carte a refaire (`ARefaire`) de la compagnie, et ce qui ne s'en lit plus : ce que l'ouverture dit.
    pub fn a_refaire(&self) -> impl Iterator<Item = (&Objet, &ARefaire)> {
        self.objets.iter().filter_map(|o| Some((o, o.brut.a_refaire.as_ref()?)))
    }

    /// CE QUI A BESOIN DE TOUTES LES PAIES VALIDEES DE `mois` (une declaration, un document, un total) refuse si l'une
    /// d'elles ne se lit pas : une carte validee de ce mois en refus ou a refaire (`attendues_du_mois`), un engagement
    /// abime (`abimes`) ou le fichier d'un mois jusqu'a lui qui ne se lit pas (ses engagements peuvent courir jusqu'ici). Le refus nomme la carte et dit le sien.
    pub fn toutes_les_validees_se_lisent(&self, lu: &droit::contexte::LuDeLaCompagnie, mois: Mois) -> R<()> {
        self.les_fichiers_se_lisent_jusqu_a(mois)?;
        self.aucun_abime(mois, None)?;
        match self.attendues_du_mois(mois)?.iter().find(|c| c.est_validee()) {
            Some(c) => Err(c.refus_pour(lu, mois)),
            None => Ok(()),
        }
    }

    /// CE QUI A BESOIN DES PAIES VALIDEES DE `mois` D'UN SALARIE (`salarie` ; `None` : de tous) refuse si une carte
    /// validee de ce salarie ne s'y lit pas ; celle d'un autre ne le regarde pas. Une carte completee, dont seules les paies
    /// restent a recalculer (`ARefaire::complete`), se lit. Le refus nomme la carte et dit le sien.
    pub fn les_validees_de_se_lisent(&self, lu: &droit::contexte::LuDeLaCompagnie, mois: Mois, salarie: Option<&IdSalarie>) -> R<()> {
        self.aucun_abime(mois, salarie.map(|s| move |x: &IdSalarie| x == s).as_ref().map(|f| f as &dyn Fn(&IdSalarie) -> bool))?;
        let de_lui = |c: &&CarteRefusee| salarie.is_none_or(|s| c.objet.carte().salarie.as_ref() == Some(s));
        match self.attendues(mois, &|a| !a.complete())?.iter().filter(de_lui).find(|c| c.est_validee()) {
            Some(c) => Err(c.refus_pour(lu, mois)),
            None => Ok(()),
        }
    }

    /// AUCUN ENGAGEMENT ABIME NE PEUT AVOIR SA PAIE EN `mois` (`abimes_du_mois`), parmi ceux des salaries que `de` retient
    /// (`None` : de tous) : une paie qui manque ne se tait pas. Refus : le sien.
    pub(crate) fn aucun_abime(&self, mois: Mois, de: Option<&dyn Fn(&IdSalarie) -> bool>) -> R<()> {
        match self.abimes_du_mois(mois).find(|(_, a)| de.is_none_or(|de| a.salarie().as_ref().is_some_and(de))) {
            Some((m, a)) => Err(a.refus(m)),
            None => Ok(()),
        }
    }

    /// AUCUN ENGAGEMENT DE `salarie` QUI A PU LE PAYER N'EST ABIME (`abimes`), valide ici ou paye par un ancien logiciel, dans
    /// un fichier jusqu'a `jusqu_a` (`None` : dans tous). Celui dont le salarie ne se lit plus n'est celui de personne :
    /// l'ouverture et son mois le disent.
    pub(crate) fn les_siens_se_lisent(&self, salarie: &IdSalarie, jusqu_a: Option<Mois>) -> R<()> {
        match self.abimes().find(|(m, a)| jusqu_a.is_none_or(|j| *m <= j) && (a.est_valide() || a.est_importe()) && a.salarie().as_ref() == Some(salarie)) {
            Some((m, a)) => Err(a.refus(m)),
            None => Ok(()),
        }
    }

    /// Les engagements dont rien ne se lit plus (`EngagementAbime`), chacun et le mois de son fichier.
    pub fn abimes(&self) -> impl Iterator<Item = (Mois, &EngagementAbime)> {
        self.fichiers.iter().flat_map(|(m, f)| f.abimes.iter().map(|a| (*m, a)))
    }

    /// Ceux qui peuvent avoir leur paie en `mois` (`EngagementAbime::peut_payer`).
    pub fn abimes_du_mois(&self, mois: Mois) -> impl Iterator<Item = (Mois, &EngagementAbime)> {
        self.abimes().filter(move |(m, a)| a.peut_payer(*m, mois))
    }

    /// Le refus de chaque fichier d'engagements qui ne se lit pas (`illisible`), mois par mois : ce que l'ouverture dit.
    pub fn fichiers_illisibles(&self) -> impl Iterator<Item = (Mois, &socle::echec::Echec)> {
        self.illisibles.iter().map(|(m, e)| (*m, e))
    }

    /// LE FICHIER DE CHAQUE MOIS JUSQU'A `mois` SE LIT : un engagement d'un fichier qui ne se lit pas peut courir jusqu'a
    /// lui et y avoir sa paie, que ce qui fabrique les paies de `mois` ne peut taire. Refus : le premier qui ne se lit pas.
    pub fn les_fichiers_se_lisent_jusqu_a(&self, mois: Mois) -> R<()> {
        match self.illisibles.iter().find(|(m, _)| *m <= mois) {
            Some((m, e)) if *m == mois => Err(e.clone()),
            Some((m, e)) => Err(e.clone().reformuler(|p| format!("{} : un engagement {} peut y avoir sa paie. {}", mois.libelle(Graphie::Accentuee), socle::texte::de(&m.libelle(Graphie::Accentuee)), p))),
            None => Ok(()),
        }
    }

    /// L'engagement que designe, dans le mois `mois`, le rang `rang` de son ecran.
    pub fn objet_du_mois(&self, mois: Mois, rang: RangDansLeMois) -> R<Option<Objet>> {
        Ok(rang.pris(self.du_mois(mois)?))
    }

    /// L'ENGAGEMENT QUI PORTE LE NUMERO `n` (`NumeroDEngagement`), et son rang dans le stock ; `None` : aucun (il a ete
    /// efface). Seul lui se lit : aucun autre engagement n'est regarde. Deux engagements qui le portent (un dossier
    /// recopie a la main, une sauvegarde remise en partie) : refus, pour cette adresse seule, sans en prendre un
    /// (`deux_fois`).
    pub(crate) fn du_numero(&self, mois: Mois, n: &NumeroDEngagement) -> R<Option<(usize, &Objet)>> {
        if self.doublons.contains(n) {
            return Err(deux_fois(mois));
        }
        Ok(self.objets.iter().enumerate().find(|(_, o)| o.brut.numero_d_engagement.as_ref() == Some(n)))
    }

    /// L'ENGAGEMENT DE LA CARTE D'ADRESSE `a` (`AdresseDeLaCarte`), lu a son numero, seul : il touche le mois de son ecran
    /// (`couvre`, de lui seul, lu ou en refus : son adresse se connait sans calcul). Pour un versement de rappels,
    /// l'engagement de son contrat fini, tel quel (le versement se lit a part, `etats::versement_a_l_adresse`). Refus,
    /// pour cette carte seule : une adresse d'un autre ecran que `mois`, un numero que deux engagements portent, un
    /// engagement qui n'y est plus ; aucun autre engagement ne se cherche a sa place.
    pub fn a_l_adresse(&self, mois: Mois, a: &AdresseDeLaCarte) -> R<Objet> {
        let n = a.numero(mois)?;
        let (i, o) = self.du_numero(mois, n)?.ok_or_else(|| plus_la(mois))?;
        if a.sorte == SorteDeCarte::Engagement && !self.couvre(i, mois) {
            return Err(plus_la(mois));
        }
        Ok(o.clone())
    }

    /// LES ENGAGEMENTS NON ACTIFS QUI TOUCHERAIENT `mois` s'ils l'etaient encore : ce qui se lit d'eux. Comme une carte du
    /// mois, un engagement dont les bornes ne se calculent pas est refuse, pour lui seul (`CarteRefusee`, sans adresse :
    /// il n'a plus de carte). Refus : le fichier d'un mois jusqu'a `mois` ne se lit pas (un engagement retire peut y etre).
    pub fn non_actifs_du_mois(&self, mois: Mois) -> R<Vec<Result<Objet, CarteRefusee>>> {
        self.les_fichiers_se_lisent_jusqu_a(mois)?;
        let mut out = Vec::new();
        for (i, o) in self.objets.iter().enumerate() {
            if !o.est_non_actif() || o.fichier > mois {
                continue;
            }
            match self.dans_ses_bornes(i, mois) {
                Ok(true) => out.push(Ok(o.clone())),
                Ok(false) => {}
                Err(e) if e.vient_du_disque() => return Err(e),
                Err(refus) => out.push(Err(CarteRefusee { objet: o.clone(), adresse: None, refus, attend_son_numero: false })),
            }
        }
        Ok(out)
    }

    /// L'ENGAGEMENT DU CONTRAT `numero` DE `salarie`, actif ou non, ou qu'il soit ecrit maintenant : ce qui est parti (une
    /// DSN, un contrat, un avenant, un bulletin) le nomme par ce numero (regle 4 : un numero de contrat ne se recalcule
    /// pas, il se lit), et ses dates ont pu le faire passer depuis dans le fichier d'un autre mois (`ou_s_ecrit`). Seul un
    /// engagement qui a une version (valide, en modification, ou non actif) a pu partir : une copie en saisie qui porte
    /// encore le numero de son original n'est pas ce contrat (`numeros::a_la_validation`), un contrat seulement importe
    /// non plus (rien n'en part d'ici). `None` : aucun. Refus : il ne se trouve pas, et un fichier qui ne se lit pas
    /// peut le porter (`tous_les_fichiers_se_lisent`).
    pub fn du_contrat(&self, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat) -> R<Option<Objet>> {
        match self.objets.iter().find(|o| o.carte().salarie.as_ref() == Some(salarie) && o.carte().numero.as_ref() == Some(numero) && !o.importe_seul() && o.porte_son_numero()) {
            Some(o) => Ok(Some(o.clone())),
            None => self.tous_les_fichiers_se_lisent().map(|()| None),
        }
    }

    /// LES CONTRATS DU SALARIE `salarie` qui ont pu partir, chacun tel que `du_contrat` le trouve par son numero. Refus :
    /// un fichier ne se lit pas (`tous_les_fichiers_se_lisent`), ou un engagement valide du salarie (`les_siens_se_lisent`).
    pub fn contrats_du_salarie(&self, salarie: &IdSalarie) -> R<Vec<Objet>> {
        self.tous_les_fichiers_se_lisent()?;
        self.les_siens_se_lisent(salarie, None)?;
        Ok(self.objets.iter().filter(|o| o.carte().salarie.as_ref() == Some(salarie) && o.carte().numero.is_some() && !o.importe_seul() && o.porte_son_numero()).cloned().collect())
    }

    /// Le fichier de `mois` ne porte-t-il que des engagements importes seuls (`Objet::importe_seul`) ? Un tel mois n'a
    /// pas de saisie : il se lit. Un fichier sans engagement n'est pas de l'import.
    fn importes_seuls(&self, mois: Mois) -> bool {
        let mut es = self.objets.iter().filter(|o| o.place.fichier == mois).peekable();
        es.peek().is_some() && es.all(Objet::importe_seul)
    }

    /// Le mois a-t-il une saisie : un fichier (lu, ou qui ne se lit pas), ou un engagement qui le touche, lu ou en refus ?
    pub fn a_une_saisie(&self, mois: Mois) -> R<bool> {
        if self.illisibles.iter().any(|(m, _)| *m == mois) || (self.fichiers.iter().any(|(m, _)| *m == mois) && !self.importes_seuls(mois)) {
            return Ok(true);
        }
        Ok((0..self.objets.len()).any(|i| self.couvre(i, mois)))
    }

    /// LES MOIS QUE LA SAISIE A TOUCHES : les fichiers, et les mois que chaque engagement a saisis ou couvre jusqu'a sa
    /// fin (valide, jusqu'a la fin de ses chapitres) ; un contrat sans terme, jusqu'au dernier mois ecrit ou jusqu'au mois `courant` (celui du jour du contexte)
    /// s'il est plus loin : un CDI de janvier que rien n'a saisi depuis a une paie, une DSN et des documents chaque mois
    /// qu'il court.
    pub fn mois_saisis(&self, courant: Mois) -> R<Vec<Mois>> {
        let mut v: Vec<Mois> = self.fichiers.iter().map(|(m, _)| *m).filter(|m| !self.importes_seuls(*m)).chain(self.illisibles.iter().map(|(m, _)| *m)).collect();
        let horizon = v.iter().max().copied().map(|h| h.max(courant));
        for o in self.objets.iter().filter(|o| !o.importe_seul()) {
            v.extend(o.mois_saisis());
            let premier = o.fichier;
            let fin = fin_ou_sans_terme(o).or(horizon.filter(|h| *h >= premier));
            // Un engagement valide ne couvre que ses chapitres (`Objet::a_son_chapitre`).
            let fin = match (fin, o.brut.valide.as_ref().and_then(|v| v.chapitres_jusqu_a)) {
                (Some(d), Some(c)) => Some(d.min(c)),
                (fin, _) => fin,
            };
            if let Some(d) = fin {
                v.extend(premier.jusqu_a(d));
            }
        }
        v.sort();
        v.dedup();
        Ok(v)
    }

    /// LES MOIS QUE TOUCHENT LES ENGAGEMENTS QUI EXISTENT (`existe`) : ceux que chacun a saisis ou couvre jusqu'a sa fin
    /// (valide, jusqu'a la fin de ses chapitres) ; un contrat sans terme, jusqu'au plus loin de ces mois ou jusqu'au mois
    /// `courant`. Ce qui n'est pas valide n'existe pas : une carte en saisie d'un autre engagement n'y ajoute rien.
    pub(crate) fn mois_des_existants(&self, courant: Mois, existe: impl Fn(&Objet) -> bool) -> R<Vec<Mois>> {
        let existants: Vec<&Objet> = self.objets.iter().filter(|o| !o.importe_seul() && existe(o)).collect();
        let mut v: Vec<Mois> = existants.iter().flat_map(|o| o.mois_saisis()).collect();
        let horizon = v.iter().max().copied().map(|h| h.max(courant));
        for o in existants {
            let premier = o.fichier;
            let fin = fin_ou_sans_terme(o).or(horizon.filter(|h| *h >= premier));
            // Un engagement valide ne couvre que ses chapitres (`Objet::a_son_chapitre`).
            let fin = match (fin, o.brut.valide.as_ref().and_then(|v| v.chapitres_jusqu_a)) {
                (Some(d), Some(c)) => Some(d.min(c)),
                (fin, _) => fin,
            };
            if let Some(d) = fin {
                v.extend(premier.jusqu_a(d));
            }
        }
        v.sort();
        v.dedup();
        Ok(v)
    }

    /// LE MOIS D'ENTREE DE LA COMPAGNIE DANS LE LOGICIEL : le premier mois qu'elle y paie, celui du plus ancien fichier
    /// qui porte un engagement d'ici (qui n'est pas qu'importe, ni plus actif), ou `mois` s'il vient avant (la carte d'un
    /// premier mois, pas encore ecrite). Les mois repris d'un ancien logiciel (`importe`) sont d'avant lui.
    pub fn mois_d_entree(&self, mois: Mois) -> Mois {
        let premier = self.objets.iter().find(|o| !o.importe_seul() && !o.est_non_actif()).map(|o| o.fichier);
        premier.into_iter().fold(mois, Mois::min)
    }

    /// UN CONTRAT COMMENCE AVANT LE LOGICIEL : son debut (`AAAA-MM-JJ`) precede le mois d'entree de la compagnie
    /// (`mois_d_entree`, vu du mois `mois`). Il a commence ailleurs : sa DPAE et son contrat se sont faits avant (rien a
    /// declarer ni a signer ici), son numero se dit s'il a deja ete declare en DSN, et ses conges acquis avant se
    /// reprennent de l'ancien bulletin (la fiche, `conges_reprise`).
    /// Sa date de debut se declare telle quelle : S21.G00.40.001 est « la date du premier jour d'applicabilité du
    /// contrat », identifiante, sans autre borne que le dernier jour du mois declare (cahier technique DSN 2026.1,
    /// § 4.4.12, `atelier/reference/norme-dsn/texte/chapitre-4-controles.txt` ; bloc S21.G00.40,
    /// `texte-2027/bloc-S21.G00.40.txt`) ; son numero, identifiant aussi, se reporte a l'identique d'une DSN a la suivante
    /// (§ 2.1.2, `chapitre-2-principes-de-constitution.txt`).
    pub fn commence_avant_le_logiciel(&self, debut: Jour, mois: Mois) -> bool {
        debut.mois_civil() < self.mois_d_entree(mois)
    }

    /// LE MOIS DE L'ECRAN (`VueDuMois`) : le mois, ce que son fichier dit par defaut, et la vue de chaque engagement qui
    /// le touche ; `None` quand aucun engagement ne le touche et qu'il n'a pas de fichier. Un engagement valide y dit quand
    /// (`valide` : `{"le"}`).
    pub fn vue_du_mois(&self, mois: Mois) -> R<Option<VueDuMois>> {
        Ok(self.vue_lue(mois)?.map(|s| (*s).clone()))
    }

    /// L'empreinte de la saisie de `mois` (`empreinte_de_saisie`), faite a la demande ; `None` sans saisie.
    pub fn empreinte_de_la_saisie_du_mois(&self, mois: Mois) -> R<Option<EmpreinteDeSaisie>> {
        Ok(self.vue_lue(mois)?.map(|s| empreinte_de_saisie(&s)))
    }

    /// La vue de `mois` : ses cartes qui se lisent (`lu_du_mois`).
    pub(crate) fn vue_lue(&self, mois: Mois) -> R<Option<std::sync::Arc<VueDuMois>>> {
        Ok(self.lu_du_mois(mois)?.vue.clone())
    }

    /// LE MOIS TEL QUE CE STOCK LE LIT (`MoisLu`), fait une fois : chaque engagement qui le touche (`touche`) s'y lit, ou
    /// y est refuse pour lui seul (ses bornes ou sa saisie du mois ne se calculent pas ; il n'a pas de numero, ou le
    /// partage). Ce que le fichier du mois pose pour tous ; ses engagements, la vue les refait (ceux des mois d'avant qui
    /// courent). La vue est absente quand rien ne touche le mois et qu'il n'a pas de fichier. Refus : le fichier du mois ne
    /// se lit pas (`illisibles`) ; ce qu'il porte ne se devine pas.
    fn lu_du_mois(&self, mois: Mois) -> R<std::sync::Arc<MoisLu>> {
        if let Some((_, e)) = self.illisibles.iter().find(|(m, _)| *m == mois) {
            return Err(e.clone());
        }
        if let Some(s) = verrouille(&self.vues).get(&mois) {
            return Ok(s.clone());
        }
        let fichier = self.fichiers.iter().find(|(m, _)| *m == mois).map(|(_, f)| f);
        let mut lu = MoisLu { vue: None, objets: Vec::new(), adresses: Vec::new(), refusees: Vec::new() };
        let mut cartes = Vec::new();
        for (i, o) in self.objets.iter().enumerate() {
            let mut attend_son_numero = false;
            let refus = match self.touche(i, mois) {
                Touche::Non => continue,
                Touche::Refuse(e) => e,
                Touche::Oui => match (AdresseDeLaCarte::de_l_engagement(o, mois), o.vue_validee(mois, &self.catalogues)) {
                    (Ok(a), Ok(Some(v))) if !self.doublons.contains(&a.engagement) => {
                        cartes.push(v);
                        lu.objets.push(o.clone());
                        lu.adresses.push(a);
                        continue;
                    }
                    (_, Ok(None)) => continue,
                    // Un vrai refus de sa lecture se dit d'abord ; seule une carte qui se lit attend son numero.
                    (_, Err(e)) => e,
                    (Err(e), _) => {
                        attend_son_numero = true;
                        e
                    }
                    (Ok(_), Ok(Some(_))) => deux_fois(mois),
                },
            };
            let adresse = AdresseDeLaCarte::de_l_engagement(o, mois).ok().filter(|a| !self.doublons.contains(&a.engagement));
            lu.refusees.push(CarteRefusee { objet: o.clone(), adresse, refus, attend_son_numero });
        }
        if fichier.is_some_and(|_| !self.importes_seuls(mois)) || !lu.objets.is_empty() || !lu.refusees.is_empty() {
            lu.vue = Some(std::sync::Arc::new(VueDuMois { mois, taux_cachet: fichier.and_then(|f| f.taux_cachet.clone()), engagements: cartes }));
        }
        let lu = std::sync::Arc::new(lu);
        verrouille(&self.vues).insert(mois, lu.clone());
        Ok(lu)
    }

    /// L'HISTORIQUE DES ENGAGEMENTS VALIDES DE `salarie` JUSQU'AU MOIS `jusqu_a`, mois par mois : ceux qui touchent un
    /// mois de la saisie (`Objet::couvre`), comme la vue du mois les montre. Il se tire une fois pour ce stock : une autre
    /// carte du meme salarie le reprend sans relire ses mois. Refus : le fichier d'un mois jusqu'a `jusqu_a` ne se lit pas
    /// (`les_fichiers_se_lisent_jusqu_a`) : son historique ne se compte pas sans lui.
    pub(crate) fn mois_valides(&self, salarie: &IdSalarie, jusqu_a: Mois) -> R<std::sync::Arc<Vec<MoisValide>>> {
        self.les_fichiers_se_lisent_jusqu_a(jusqu_a)?;
        self.les_siens_se_lisent(salarie, Some(jusqu_a))?;
        let cle = (salarie.clone(), jusqu_a);
        if let Some(h) = verrouille(&self.historiques).get(&cle) {
            return Ok(h.clone());
        }
        let mut out = Vec::new();
        for (i, o) in self.objets.iter().enumerate() {
            if !o.est_valide() || o.carte().salarie.as_ref() != Some(salarie) || o.fichier > jusqu_a {
                continue;
            }
            for m in o.mois_couverts(jusqu_a)?.into_iter().filter(|m| *m <= jusqu_a) {
                if !self.couvre(i, m) {
                    continue;
                }
                if let Some(carte) = o.vue(m, &self.catalogues)? {
                    out.push(MoisValide { numero: o.carte().numero.clone(), mois: m, carte });
                }
            }
        }
        let out = std::sync::Arc::new(out);
        verrouille(&self.historiques).insert(cle, out.clone());
        Ok(out)
    }

    /// LE MOIS QUE DISENT SES DATES : un engagement vit au mois de son debut (`Carte::debut_lu`), brouillon ou valide.
    /// Reste au mois `sinon` (le fichier ou il est ; pour une carte neuve, le mois de l'ecran) : un engagement sans debut ;
    /// un contrat commence avant le logiciel (`commence_avant_le_logiciel`), qui vit au premier mois ou il est saisi ; un
    /// contrat importe (`importe`), qui vit apres ses mois verses (`Objet::importe_seul`).
    fn mois_de_ses_dates(&self, debut: Option<Jour>, importe: bool, sinon: Mois) -> Mois {
        match debut {
            Some(d) if !importe && !self.commence_avant_le_logiciel(d, sinon) => d.mois_civil(),
            _ => sinon,
        }
    }

    /// LE MOIS OU SE RANGENT LES JOURS DES LIGNES `lignes` D'UNE CARTE DE L'ECRAN DE `mois` (`ligne::ranger_a_leur_mois`),
    /// qui dit `debut` : ceux de ce mois et d'avant sont ses jours joues, ceux d'apres son planning
    /// (`LignePaie::jours_ranges`). C'est `mois`, sauf quand ses dates la font vivre plus tard (`mois_de_ses_dates`, du
    /// debut qu'elle dit, sinon du premier de tous ses jours, joues ou au planning) : une carte qui n'a aucun jour dans ce
    /// mois ni avant, et des jours dans un mois suivant, commence au premier de ces jours (ce sont des jours que la
    /// personne a coches, rien n'est devine) ; elle vit dans ce mois-la, ou ces jours sont ses jours joues. Les dates
    /// rangees la, son debut (`Carte::debut_lu`) dit ce meme mois.
    pub(crate) fn mois_des_jours(&self, mois: Mois, debut: Option<Jour>, lignes: &[crate::LignePaie]) -> Mois {
        let tous = || crate::jours_des_lignes(lignes, false).into_iter().chain(crate::jours_des_lignes(lignes, true)).map(|d| d.jour()).min();
        let premier = debut.or_else(tous);
        self.mois_de_ses_dates(premier, false, mois).max(mois)
    }

    /// LE MOIS OU VIT LA CARTE `carte` QUE MONTRE L'ECRAN DE `mois` (`mois_des_jours`, du debut qu'elle dit) : celui ou
    /// ses heures se tiennent et ou la route montre leur place (`LignePaie::heures_au_detail`), quel que soit l'ecran.
    pub fn mois_ou_vit(&self, mois: Mois, carte: &Carte) -> Mois {
        self.mois_des_jours(mois, carte.debut, carte.lignes())
    }

    /// LE MOIS DU FICHIER OU S'ECRIT LA CARTE `saisie` de l'ecran de `mois` : celui que ses dates disent
    /// (`mois_de_ses_dates`), pour un engagement neuf (`o` absent) comme pour l'engagement `o` que la carte designe
    /// (`ou_vit`), brouillon ou valide.
    pub fn ou_s_ecrit(&self, mois: Mois, o: Option<&Objet>, saisie: &Carte) -> Mois {
        match o {
            None => self.mois_de_ses_dates(saisie.debut_lu(), false, mois),
            Some(o) => self.ou_vit(o, mois, saisie),
        }
    }

    /// Le mois que disent les dates de l'engagement `o` quand la carte de `mois` lui pose `saisie` (`mois_de_ses_dates`) :
    /// son debut est celui de la carte (le debut et la fin vont a l'engagement, `Groupe::Partage`), ou, sans debut dit,
    /// son premier jour joue, sur la carte de son premier mois.
    pub fn ou_vit(&self, o: &Objet, mois: Mois, saisie: &Carte) -> Mois {
        let debut = if mois == o.fichier { saisie.debut_lu() } else { crate::debut_de(saisie.debut, o.carte().lignes()) };
        self.mois_de_ses_dates(debut, o.est_importe(), o.fichier)
    }

    /// L'ECRAN QUI MONTRE L'ENGAGEMENT ECRIT a la place `place` : celui de `mois` s'il le montre encore, sinon celui de
    /// son fichier, ou ses dates l'ont place (`ou_s_ecrit`). Rend ce mois et l'engagement, lu seul (`couvre`, de lui seul).
    pub fn ecran_qui_le_montre(&self, mois: Mois, place: PlaceEcrite) -> R<(Mois, Objet)> {
        let absent = || socle::refus!("{} : l'engagement écrit ne s'y lit pas.", place.fichier.libelle(Graphie::Accentuee));
        let (i, o) = self.objets.iter().enumerate().find(|(_, o)| o.place == place).ok_or_else(absent)?;
        for ecran in [mois, place.fichier] {
            if self.couvre(i, ecran) {
                return Ok((ecran, o.clone()));
            }
        }
        Err(absent())
    }

    /// UN CONTRAT AU MOIS DU SALARIE `cle` COMMENCE LE `debut`, actif et pas seulement importe, autre que `soi` (sa place) :
    /// celui que `refuser_un_second_contrat_au_mois` nomme.
    fn contrat_au_mois_du_meme_jour(&self, cle: &IdSalarie, debut: Jour, soi: Option<PlaceEcrite>) -> R<Option<&Objet>> {
        for o in &self.objets {
            // Seuls les engagements de ce salarie se lisent : la carte d'un autre ne fait pas refuser celle-ci.
            if o.carte().salarie.as_ref() == Some(cle) && soi != Some(o.place) && !o.est_non_actif() && !o.importe_seul() && crate::debut_brut(&o.brut) == Some(debut) && o.mensuel()? {
                return Ok(Some(o));
            }
        }
        Ok(None)
    }
}

/// Un verrou qu'un fil a lache en tombant se reprend tel qu'il est : ce qu'il garde n'est qu'une lecture deja faite.
fn verrouille<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match m.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    }
}

/// UN ENGAGEMENT SE LIT AU MOIS DE SES DATES (`ou_s_ecrit`) : celui qu'un moteur d'avant laissait dans le fichier de son
/// ancien mois quand ses dates le faisaient commencer plus tard (un engagement valide ne quittait pas son fichier) se lit
/// comme s'il etait passe au mois de son debut (`demenager`), et garde sa place (`PlaceEcrite`) : sa premiere ecriture
/// l'ecrit au fichier de ce mois (`ecrire_a_sa_place`). Les saisies que ses versions gardent (`Validation::saisie`,
/// `VersionPassee::saisie`) etaient ecrites comme lui, au fichier ou il est : chacune dont le debut tombe apres ce fichier
/// passe de meme au mois du sien, pour se lire comme il la lit (`Objet::d_apres_la_saisie`). Seul un debut plus tard se
/// regarde ; un engagement importe vit apres ses mois verses (`Objet::importe_seul`) et ne bouge pas.
///
/// Seul un engagement ecrit avant que l'ecriture ne le mette au mois de ses dates se lit ainsi (son debut tombe apres
/// son fichier) : une version gardee d'un engagement ecrit a sa place est deja ecrite au mois de ses propres dates.
///
/// Des dates qui ne le placent dans aucun mois (`demenager` refuse) : il se lit tel qu'il s'ecrivait, ou il est ecrit,
/// et les autres engagements et les autres mois se lisent ; le refus est celui du geste qui ecrit sa carte, a lui seul
/// (`ou_vit`, `poser_a_sa_place`).
fn au_mois_de_ses_dates(o: &mut Objet, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) {
    if o.est_importe() {
        return;
    }
    let ecrit_a = o.place.fichier;
    let Some(d) = o.carte().debut_lu().map(|j| j.mois_civil()).filter(|d| *d > ecrit_a) else { return };
    let mut lu = o.clone();
    let gardees = {
        let e = lu.brut_mut();
        e.valide.iter_mut().chain(e.precedente.iter_mut()).filter_map(|v| v.saisie.as_mut()).chain(e.versions.iter_mut().filter_map(|v| v.saisie.as_mut())).try_for_each(|s| saisie_au_mois_de_ses_dates(ecrit_a, s, catalogues))
    };
    if gardees.is_ok() && demenager(&mut lu, d, catalogues).is_ok() {
        *o = lu;
    }
}

/// La saisie gardee `s` d'un engagement ecrit au fichier de `ecrit_a`, passee au mois de son debut s'il tombe apres
/// (`au_mois_de_ses_dates`).
fn saisie_au_mois_de_ses_dates(ecrit_a: Mois, s: &mut Saisie, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<()> {
    let Some(d) = s.carte.debut_lu().map(|j| j.mois_civil()).filter(|d| *d > ecrit_a) else { return Ok(()) };
    let e = std::sync::Arc::new(Ecrit { saisie: s.clone(), ..Ecrit::default() });
    let mut x = Objet { fichier: ecrit_a, place: PlaceEcrite { fichier: ecrit_a, rang: 0 }, brut: e.clone(), lu: e };
    demenager(&mut x, d, catalogues)?;
    *s = x.brut.saisie.clone();
    Ok(())
}

/// LE MOIS A RELIRE, que porte a part le refus d'un geste qui designe ce que l'ecran de `mois` montrait et que le mois
/// n'a plus tel quel (une carte effacee, une ligne retiree, un engagement qui ne touche plus ce mois) : la route en
/// fait le geste qui relit ce mois (`saisie`), sous la phrase (`routes::enveloppe::APart::relire`).
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct MoisARelire {
    pub mois: Mois,
}

/// LE REFUS QUI RENVOIE AU MOIS `mois` TEL QU'IL EST : sa phrase, « rien n'est écrit », et le mois a relire a part
/// (`MoisARelire`).
#[track_caller]
pub fn a_relire(mois: Mois, phrase: impl std::fmt::Display) -> socle::echec::Echec {
    socle::echec::refus_avec(socle::mots!("{}. Rien n'est écrit.", phrase), socle::echec::APart::forme(MoisARelire { mois }))
}

/// LE REFUS D'UNE CARTE DONT L'ADRESSE NE DESIGNE PLUS RIEN A L'ECRAN DE `mois` (son engagement a ete efface, ou ne
/// touche plus ce mois) : le mois a relire.
#[track_caller]
pub fn plus_la(mois: Mois) -> socle::echec::Echec {
    a_relire(mois, format_args!("{} : cette carte n'y est plus", mois.libelle(Graphie::Accentuee)))
}

/// LE REFUS D'UN ENGAGEMENT `qui` (`etats::qui_de`) QUI NE TOUCHE PAS LE MOIS `mois` : le mois a relire.
#[track_caller]
pub fn hors_de_ce_mois(mois: Mois, qui: &str) -> socle::echec::Echec {
    a_relire(mois, format_args!("{} : cet engagement ne touche pas {}", qui, mois.libelle(Graphie::Accentuee)))
}

/// Ce qu'on dit des cartes dont l'engagement n'a pas encore de numero (`NumeroDEngagement`) : la route `ouverture` les
/// donne (`numero_d_engagement::numeroter_les_engagements`), la page relit alors le mois (`Trace::engagements_reecrits`),
/// et le mois relu les montre a leur adresse. Rien n'y est faux ni a faire : une phrase pour toutes, dite une fois.
const AVANT_LES_NUMEROS: &str = "ces cartes se rangent après la mise à jour du logiciel.";

/// LA SORTE D'UNE CARTE : celle d'un engagement, ou celle du versement de rappels de salaire d'un contrat fini de cet
/// engagement, au mois de son ecran (`etats::CarteDeVersement`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SorteDeCarte {
    Engagement,
    Versement,
}

/// L'ADRESSE D'UNE CARTE, ce par quoi chaque geste d'une carte la designe : le numero de son engagement
/// (`NumeroDEngagement`, celui du contrat fini pour un versement de rappels), le mois de son ecran, et sa sorte. Le
/// moteur la rend avec chaque carte ; la page la renvoie telle quelle. Une carte neuve n'en a pas. Elle ne s'ecrit dans
/// aucun fichier de la compagnie.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdresseDeLaCarte {
    pub engagement: NumeroDEngagement,
    pub mois: Mois,
    pub sorte: SorteDeCarte,
}

impl AdresseDeLaCarte {
    /// L'adresse de la carte de l'engagement `o` a l'ecran de `mois`. Refus : un engagement ecrit avant que les numeros
    /// ne se donnent, que la route `ouverture` n'a pas encore numerote (`AVANT_LES_NUMEROS`) : sa carte n'a pas
    /// d'adresse, et aucune carte ne partage la sienne.
    pub fn de_l_engagement(o: &Objet, mois: Mois) -> R<AdresseDeLaCarte> {
        Ok(AdresseDeLaCarte { engagement: numero_porte(o, mois)?, mois, sorte: SorteDeCarte::Engagement })
    }

    /// L'adresse de la carte du versement de rappels du contrat fini de l'engagement `contrat` a l'ecran de `mois` ; refus
    /// comme `de_l_engagement`.
    pub fn du_versement(contrat: &Objet, mois: Mois) -> R<AdresseDeLaCarte> {
        Ok(AdresseDeLaCarte { engagement: numero_porte(contrat, mois)?, mois, sorte: SorteDeCarte::Versement })
    }

    /// LE NUMERO QUE L'ADRESSE DESIGNE, pour un geste de l'ecran de `mois`. Refus, pour cette carte seule : une adresse
    /// d'un autre ecran.
    pub fn numero(&self, mois: Mois) -> R<&NumeroDEngagement> {
        if self.mois != mois {
            return Err(a_relire(mois, format_args!("{} : cette carte est celle d'un autre mois ({})", mois.libelle(Graphie::Accentuee), self.mois.libelle(Graphie::Accentuee))));
        }
        Ok(&self.engagement)
    }
}

/// Le numero d'engagement que porte `o`, a l'ecran de `mois` ; refus : il n'en a pas encore (`AVANT_LES_NUMEROS`).
fn numero_porte(o: &Objet, mois: Mois) -> R<NumeroDEngagement> {
    o.brut.numero_d_engagement.ok_or_else(|| socle::echec::refus_avec(socle::mots!("{} : {}", mois.libelle(Graphie::Accentuee), AVANT_LES_NUMEROS), socle::echec::APart::forme(MoisARelire { mois })))
}

/// LE REFUS D'UN NUMERO D'ENGAGEMENT QUE DEUX ENGAGEMENTS PORTENT, a l'ecran de `mois` (un dossier recopie a la main,
/// une sauvegarde remise en partie) : aucun des deux ne se prend pour l'autre ; la route `ouverture` donne un numero neuf
/// au second (`numero_d_engagement::numeroter_les_engagements`).
fn deux_fois(mois: Mois) -> socle::echec::Echec {
    socle::refus!("{} : deux cartes se confondent ; rouvrir la compagnie les sépare. Rien n'est écrit.", mois.libelle(Graphie::Accentuee))
}

/// L'ENGAGEMENT DE LA CARTE D'ADRESSE `a` A L'ECRAN DE `mois` (`Stock::a_l_adresse`), dans le stock que le geste lit.
pub fn a_l_adresse(ctx: &Contexte, mois: Mois, a: &AdresseDeLaCarte) -> R<Objet> {
    Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.a_l_adresse(mois, a)
}

impl Objet {
    /// PORTE-T-IL SON NUMERO DE CONTRAT EN PROPRE : il a une version (valide, en modification, ou passee), ou n'est plus
    /// actif. Une copie en saisie qui porte encore le numero de son original ne le porte pas (`numeros::a_la_validation`).
    pub fn porte_son_numero(&self) -> bool {
        self.est_non_actif() || self.brut.toutes_les_versions().next().is_some()
    }
}

/// Le fichier ou l'objet `o` est ecrit (`PlaceEcrite`), relu ; refus s'il a disparu.
fn fichier_de(racine: &Path, o: &Objet) -> R<FichierDuMois> {
    lire_fichier(racine, o.place.fichier)?.ok_or_else(|| socle::refus!("{} : le fichier de l'engagement a disparu", o.place.fichier))
}

/// LE FICHIER OU L'OBJET `o` EST ECRIT, ET SON RANG DANS CE FICHIER : celui de sa place s'il y est tel qu'il a ete lu ;
/// sinon le seul rang de ce fichier qui le porte tel qu'il a ete lu (un engagement ecrit avant lui dans le meme geste a
/// quitte ce fichier, `ecrire_a_sa_place`). Refus : le fichier ne le porte plus tel qu'il a ete lu (un autre geste l'a
/// change), ou le porte deux fois.
fn sa_place(racine: &Path, o: &Objet) -> R<(FichierDuMois, usize)> {
    let contenu = fichier_de(racine, o)?;
    let rang = if contenu.engagements.get(o.place.rang) == Some(&*o.lu) {
        Some(o.place.rang)
    } else {
        let mut tels = contenu.engagements.iter().enumerate().filter(|(_, e)| **e == *o.lu).map(|(i, _)| i);
        match (tels.next(), tels.next()) {
            (Some(i), None) => Some(i),
            _ => None,
        }
    };
    let rang = rang.ok_or_else(|| socle::refus!("{} : l'engagement {} a changé sur le disque ; rien n'est écrit", o.place.fichier, o.place.rang + 1))?;
    Ok((contenu, rang))
}

/// LE FICHIER OU L'OBJET `o` EST ECRIT, SANS LUI, en memoire (`sa_place`).
fn sans_lui(racine: &Path, o: &Objet) -> R<FichierDuMois> {
    let (mut contenu, rang) = sa_place(racine, o)?;
    contenu.engagements.remove(rang);
    Ok(contenu)
}

/// Efface l'objet `o` de sa place (`sans_lui`).
pub fn effacer(racine: &Path, o: &Objet) -> R<()> {
    poser(racine, &sans_lui(racine, o)?)?;
    Ok(())
}

/// UN MOIS D'UN ENGAGEMENT VALIDE : le numero de son contrat (`numeros`, ecrit a la validation), le mois, et sa carte de
/// ce mois (`Objet::vue`).
#[derive(Debug, Clone)]
pub(crate) struct MoisValide {
    pub numero: Option<crate::numeros::NumeroContrat>,
    pub mois: Mois,
    pub carte: Carte,
}

/// L'empreinte de la saisie d'un mois : ce qu'elle dit, sans ce que le moteur tient seul (la validation) ni le numero du
/// contrat (pose a l'envoi, il ne change aucun montant), sous sa forme canonique (`socle::ecriture::canonique`). Deux
/// parts, `<le mois>:<ses engagements>` : ce que le mois pose pour tous (le taux du cachet), et ses
/// engagements. Seuls les engagements valides comptent : une paie ecrite ne lit que ceux-la
/// (`etats::calculer_les_rangs`).
fn empreinte_de_saisie(vue: &VueDuMois) -> EmpreinteDeSaisie {
    #[derive(Serialize)]
    struct Tete<'a> {
        mois: &'a Mois,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        taux_cachet: &'a Option<Par<Montant, Cachets>>,
    }
    /// Une carte telle que l'empreinte la lit : ce qu'elle ecrit, et la ligne du metier cree qu'elle porte
    /// (`Carte::metier_cree`, une cle portee qui ne s'ecrit pas avec elle), que le calcul lit ; sans ligne, rien de plus :
    /// une carte sans metier cree se lit de meme empreinte.
    #[derive(Serialize)]
    struct Lue {
        #[serde(flatten)]
        carte: Carte,
        #[serde(skip_serializing_if = "Option::is_none")]
        metier_cree: Option<droit::emplois::MetierCree>,
    }
    let engagements: Vec<Lue> = vue
        .engagements
        .iter()
        .filter(|e| e.valide.is_some())
        .map(|e| Lue { metier_cree: e.metier_cree.clone(), carte: Carte { valide: None, numero: None, ..e.clone() } })
        .collect();
    let tete = Tete { mois: &vue.mois, taux_cachet: &vue.taux_cachet };
    let h = |x: String| socle::fichiers::Empreinte::des_octets(x.as_bytes());
    EmpreinteDeSaisie { mois: h(socle::ecriture::canonique(&tete)), engagements: h(socle::ecriture::canonique(&engagements)) }
}

/// CE QU'UN MOIS NEUF DIT PAR DEFAUT : il s'ouvre VIDE, avec le dernier taux saisi (`dernier_taux`) -- `null` quand le
/// dossier n'a encore aucun cachet (R12 : aucun texte ne fixe un taux de cachet, la compagnie le saisit). Le fichier d'un
/// mois se cree avec lui (`ecrire_la_carte`, `ecrire_a_sa_place`).
pub fn squelette(ctx: &Contexte, mois: Mois) -> R<VueDuMois> {
    Ok(VueDuMois { taux_cachet: dernier_taux(ctx)?.map(socle::grandeurs::courte), ..VueDuMois::vide(mois) })
}

/// Le taux du cachet le plus recemment saisi : une ligne de cachet d'abord, le `taux_cachet` du mois a defaut ; `None` si
/// aucun mois n'en dit rien -- aucun texte ne fixe un taux de cachet (regle 1, R12), la compagnie saisit le sien.
/// Il se lit une fois par geste, dans la lecture du geste (`disque::forme::une_fois_par_geste`, sur le dossier de la
/// compagnie) : le geste qui ecrit une carte le refait.
pub fn dernier_taux(ctx: &Contexte) -> R<Option<Par<Montant, Cachets>>> {
    /// Le dernier taux de cachet du dossier, tel que le geste l'a lu.
    struct DernierTaux(Option<Par<Montant, Cachets>>);
    let lu = disque::forme::une_fois_par_geste(&ctx.racine, || -> R<DernierTaux> {
        let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
        let mut mois = stock.mois_saisis(Mois::du_jour(&ctx.aujourdhui))?;
        mois.reverse();
        for m in mois {
            let Some(data) = stock.vue_du_mois(m)? else { continue };
            if let Some(t) = taux_du_mois(ctx, &data)? {
                return Ok(DernierTaux(Some(t)));
            }
        }
        Ok(DernierTaux(None))
    })?;
    Ok(lu.0)
}

/// Le taux du dernier cachet de la saisie `data`, sinon son `taux_cachet` (un taux nul ne dit rien).
pub fn taux_du_mois(ctx: &Contexte, data: &VueDuMois) -> R<Option<Par<Montant, Cachets>>> {
    for e in data.engagements.iter().rev() {
        for l in e.lignes().iter().rev() {
            if let Some(t) = taux_d_une_ligne(ctx, l)? {
                return Ok(Some(t));
            }
        }
    }
    Ok(data.taux_cachet.filter(|t| !t.est_nul()))
}

/// LE TAUX DE L'HEURE DE TRAVAIL LE PLUS RECEMMENT SAISI, comme celui du cachet (`taux_du_mois`, `dernier_taux`) : celui
/// de la derniere ligne d'heures de la saisie `data` (l'heure de travail et ses copies, `droit::catalogue::HEURE`), sinon
/// celui du dernier mois du dossier qui en a une ; `None` quand aucune n'en dit : la compagnie saisit le sien. Ce n'est
/// pas un minimum : c'est ce que la compagnie a paye la derniere fois. Le dossier se lit une fois par geste.
pub fn dernier_taux_horaire(ctx: &Contexte, data: &VueDuMois) -> R<Option<Par<Montant, Heures>>> {
    if let Some(t) = taux_horaire_du_mois(ctx, data)? {
        return Ok(Some(t));
    }
    /// Le dernier taux horaire du dossier, tel que le geste l'a lu.
    struct DernierTauxHoraire(Option<Par<Montant, Heures>>);
    let lu = disque::forme::une_fois_par_geste(&ctx.racine, || -> R<DernierTauxHoraire> {
        let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
        let mut mois = stock.mois_saisis(Mois::du_jour(&ctx.aujourdhui))?;
        mois.reverse();
        for m in mois {
            let Some(data) = stock.vue_du_mois(m)? else { continue };
            if let Some(t) = taux_horaire_du_mois(ctx, &data)? {
                return Ok(DernierTauxHoraire(Some(t)));
            }
        }
        Ok(DernierTauxHoraire(None))
    })?;
    Ok(lu.0)
}

/// Le taux de la derniere ligne d'heures de travail de la saisie `data` (un taux nul ne dit rien).
fn taux_horaire_du_mois(ctx: &Contexte, data: &VueDuMois) -> R<Option<Par<Montant, Heures>>> {
    for e in data.engagements.iter().rev() {
        for l in e.lignes().iter().rev() {
            let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
            if r.regle() != droit::catalogue::HEURE {
                continue;
            }
            if let Some(t) = l.taux(r.unite).and_then(crate::ligne::TauxDeLigne::par_unite).and_then(ParUnite::par_heure).filter(|t| !t.est_nul()) {
                return Ok(Some(t));
            }
        }
    }
    Ok(None)
}

/// Le taux d'une ligne de cachet ; rien pour une autre ligne, ou un cachet sans taux.
fn taux_d_une_ligne(ctx: &Contexte, l: &crate::LignePaie) -> R<Option<Par<Montant, Cachets>>> {
    let unite = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?.unite;
    Ok(l.taux(unite).and_then(crate::ligne::TauxDeLigne::par_unite).and_then(ParUnite::par_cachet).filter(|t| !t.est_nul()))
}

// ------------------------------------------------------------------ l'ecriture

/// L'ECRITURE D'UNE CARTE : l'engagement en saisie de la carte d'adresse `adresse` a l'ecran de `mois`
/// (`Stock::a_l_adresse`) prend `saisie`, ce que sa carte ecrit pour `mois` ; sans adresse, l'engagement est neuf, recoit
/// son numero (`numero_d_engagement::donner`) et s'ajoute au fichier du mois que ses dates disent (le fichier se cree
/// avec ce que ce mois dit par defaut, `squelette`). C'est la seule ecriture qui cree un engagement. Rend l'adresse de
/// la carte de l'engagement ecrit.
///
/// Ce que le moteur tient seul ne se prend pas de la saisie ; le numero du contrat ecrit se garde (`poser_sur`). Refus, et rien n'est ecrit : un engagement valide (il se modifie d'un geste,
/// `etats::modifier`), une adresse qui ne designe plus rien, un engagement du salarie et du premier jour d'un engagement
/// importe, des bornes qui laisseraient hors du contrat un mois ou il a des jours payes.
///
/// L'engagement s'ecrit au mois que ses dates disent (`ou_s_ecrit`) et y passe quand elles changent. Rend aussi l'ecran
/// qui le montre (`ecran_qui_le_montre`) : celui de `mois`, ou celui de son mois quand ses dates l'en ont fait sortir.
pub fn ecrire_la_carte(ctx: &Contexte, mois: Mois, adresse: Option<&AdresseDeLaCarte>, saisie: &Carte) -> R<(Mois, AdresseDeLaCarte)> {
    let racine = &ctx.racine;
    if let Some(cle) = &saisie.salarie {
        if let Some(debut) = saisie.debut_lu() {
            if crate::importe::celui_de(&ctx.lu, mois, cle, debut)?.is_some() {
                return Err(refus(crate::importe::refus(cle.as_str(), debut)));
            }
        }
    }
    // Un engagement vit au mois que ses dates disent (`ou_s_ecrit`) : il s'y ecrit, et y passe quand ses dates changent.
    let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    // Le palier d'affectation de chaque jour d'un grand deplacement se compte ici, sur le stock deja lu
    // (`crate::proposer_les_paliers`), et s'ecrit avec la carte.
    let saisie = &crate::proposer_les_paliers(&stock, &ctx.lu.regles()?, saisie, mois)?;
    let designe_ici = adresse.map(|a| stock.a_l_adresse(mois, a)).transpose()?;
    let place = match designe_ici {
        Some(mut o) => {
            if o.est_valide() {
                return Err(socle::refus!("{} : cet engagement est validé, il se modifie d'un geste. Rien n'est écrit.", mois.libelle(Graphie::Accentuee)));
            }
            // Un mois rappele ne se rappelle qu'une fois dans le mois (`paies::refuser_un_mois_rappele_deux_fois`).
            let avant: Vec<crate::LignePaie> = o.vue(mois, &ctx.lu.catalogues)?.into_iter().flat_map(|c| c.lignes().to_vec()).collect();
            let numero = saisie.numero.as_ref().or(o.carte().numero.as_ref());
            let ici = crate::paies::PorteurDeRappels::Engagement(Some(o.place));
            crate::paies::refuser_un_mois_rappele_deux_fois(&ctx.lu, saisie.salarie.as_ref(), numero, mois, saisie.lignes(), &avant, ici)?;
            let vers = stock.ou_vit(&o, mois, saisie);
            if mois == o.fichier || vers != o.fichier {
                refuser_un_second_contrat_au_mois(ctx, &stock, saisie, Some(&o))?;
            }
            poser_a_sa_place(&mut o, mois, saisie, None, vers, &ctx.lu)?;
            ecrire_a_sa_place(ctx, &mut o)?;
            o.place
        }
        None => {
            crate::paies::refuser_un_mois_rappele_deux_fois(
                &ctx.lu,
                saisie.salarie.as_ref(),
                saisie.numero.as_ref(),
                mois,
                saisie.lignes(),
                &[],
                crate::paies::PorteurDeRappels::Engagement(None),
            )?;
            refuser_un_second_contrat_au_mois(ctx, &stock, saisie, None)?;
            let fichier = stock.ou_s_ecrit(mois, None, saisie);
            let avant = std::sync::Arc::new(Ecrit::default());
            let mut saisie = Saisie { carte: en_forme(saisie)?, ..Saisie::default() };
            figer_les_metiers(&mut saisie, &avant, &ctx.lu)?;
            let neuf = Ecrit { numero_d_engagement: Some(crate::numero_d_engagement::donner(racine, &ctx.aujourdhui)?), saisie, ..Ecrit::default() };
            let mut contenu = match lire_fichier(racine, fichier)? {
                Some(c) => c,
                None => FichierDuMois::vide(fichier, squelette(ctx, fichier)?.taux_cachet),
            };
            let rang = contenu.engagements.len();
            contenu.engagements.push(neuf);
            poser(racine, &contenu)?;
            PlaceEcrite { fichier, rang }
        }
    };
    let (ecran, o) = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.ecran_qui_le_montre(mois, place)?;
    Ok((ecran, AdresseDeLaCarte::de_l_engagement(&o, ecran)?))
}

/// LE BROUILLON DE L'ENGAGEMENT VALIDE DE LA CARTE D'ADRESSE `adresse` A L'ECRAN DE `mois` (`Ecrit::brouillon`)
/// devient `brouillon` (`None` : il s'efface) ; rien d'autre de l'engagement ne change. Refus : un engagement qui n'est
/// pas valide (sa carte est deja un brouillon, `ecrire_la_carte`).
pub fn poser_le_brouillon(ctx: &Contexte, mois: Mois, adresse: &AdresseDeLaCarte, brouillon: Option<CarteEnBrouillon>) -> R<()> {
    let mut o = a_l_adresse(ctx, mois, adresse)?;
    if !o.est_valide() {
        return Err(socle::refus!("{} : cet engagement n'est pas validé ; sa carte s'écrit telle qu'elle est. Rien n'est écrit.", mois.libelle(Graphie::Accentuee)));
    }
    // La carte se reecrit a chaque touche : ce qu'on a repondu de l'ancien montant reste.
    let deja_repondu = o.brut.brouillon.as_ref().is_some_and(|b| b.mois == mois && b.pas_verse);
    let brouillon = brouillon.map(|b| CarteEnBrouillon { pas_verse: b.pas_verse || deja_repondu, ..b });
    if o.brut.brouillon == brouillon {
        return Ok(());
    }
    let e = o.brut_mut();
    // La modification a completer s'en va avec ce qui en manquait ; ce que la carte validee a perdu manque encore.
    if brouillon.is_none() && e.a_refaire.as_ref().is_some_and(|a| !a.validee) {
        e.a_refaire = None;
    }
    e.brouillon = brouillon;
    ecrire_a_sa_place(ctx, &mut o)
}

/// LA CARTE DE `mois` POSEE SUR L'ENGAGEMENT `o`, QUI VIT AU MOIS `vers` QUE SES DATES DISENT (`ou_vit`), en memoire : la
/// carte se pose sur lui, quel que soit son mois, puis il passe a ce mois (`demenager`). Les bornes ne laissent pas hors
/// du contrat un mois ou il a des jours payes.
fn poser_a_sa_place(o: &mut Objet, mois: Mois, saisie: &Carte, le: Option<Jour>, vers: Mois, lu: &droit::contexte::LuDeLaCompagnie) -> R<()> {
    poser_sur(o, mois, saisie, le, lu)?;
    if vers == o.fichier {
        return Ok(());
    }
    demenager(o, vers, &lu.catalogues)
}

/// L'ENGAGEMENT `o` PASSE AU MOIS `vers`, en memoire. Plus tard : ce mois devient son premier, sa carte est ce que ce mois
/// disait de lui (`Objet::vue`), ou sa carte elle-meme quand ses jours joues y sont deja ranges. Plus tot : son ancien premier mois devient un mois d'apres, et ce que sa carte en disait
/// d'un seul mois (`Groupe::Fait`, `Groupe::Fin`) devient le fait de ce mois.
fn demenager(o: &mut Objet, vers: Mois, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<()> {
    let ancien = o.fichier;
    if vers > ancien {
        // Une carte dont les jours se sont ranges au mois ou elle vit (`mois_des_jours`) porte deja ses jours joues de ce
        // mois : quand ce mois n'a pas de faits a lui, elle est sa carte.
        let deja = !o.brut.saisie.faits.contains_key(&vers) && o.carte().dates().iter().any(|d| d.jour().mois_civil() == vers);
        let carte = if deja {
            o.carte().clone()
        } else {
            let vue = o.vue(vers, catalogues)?.ok_or_else(|| {
                socle::refus!(
                    "Le contrat commencerait en {} et finirait avant : corriger sa fin. Rien n'est écrit.",
                    vers.libelle(Graphie::Accentuee)
                )
            })?;
            let mut carte = en_forme(&vue)?;
            carte.reprendre_le_cadre(o.carte());
            carte
        };
        o.fichier = vers;
        let s = &mut o.brut_mut().saisie;
        s.faits.remove(&vers);
        s.carte = carte;
    } else {
        let carte = o.carte().clone();
        let faits = carte.du_groupe(&[Groupe::Fait, Groupe::Fin]);
        o.fichier = vers;
        let s = &mut o.brut_mut().saisie;
        s.carte = carte.sans(&[Groupe::Fait, Groupe::Fin]);
        if socle::ecriture::comparable(&faits) != socle::ecriture::comparable(&Carte::default()) {
            s.faits.insert(ancien, faits);
        }
    }
    garder_les_bornes(o)
}

/// LA SEULE ECRITURE D'UN ENGAGEMENT QUI EXISTE : `o`, tel qu'il est maintenant, s'ecrit a sa place, celle du fichier de
/// son premier mois (`o.fichier`) : a la meme place s'il y est ecrit (`sa_place` : refus s'il y a change) ; sinon il
/// quitte sa place et s'ajoute au fichier de son mois, qui se cree avec ce que ce mois dit par defaut (`squelette`).
/// Son numero, sa validation, ses versions le suivent : ce qui est parti se lit par son numero (`departs`, `paies`).
/// `o` prend la place ou il est ecrit, et s'y lit tel qu'il est.
pub fn ecrire_a_sa_place(ctx: &Contexte, o: &mut Objet) -> R<()> {
    let racine = &ctx.racine;
    let (mut ici, rang) = sa_place(racine, o)?;
    if o.fichier == o.place.fichier {
        ici.engagements[rang] = (*o.brut).clone();
        poser(racine, &ici)?;
        o.place.rang = rang;
    } else {
        ici.engagements.remove(rang);
        let mut contenu = match lire_fichier(racine, o.fichier)? {
            Some(c) => c,
            None => FichierDuMois::vide(o.fichier, squelette(ctx, o.fichier)?.taux_cachet),
        };
        o.place = PlaceEcrite { fichier: o.fichier, rang: contenu.engagements.len() };
        contenu.engagements.push((*o.brut).clone());
        poser(racine, &ici)?;
        poser(racine, &contenu)?;
    }
    o.lu = o.brut.clone();
    Ok(())
}

/// UNE RUPTURE NE FINIT PAS UN CONTRAT AUX CACHETS OU A L'HEURE AVANT LES JOURS JOUES D'UN AUTRE MOIS : la carte `saisie`
/// de `mois` qui dit un motif de rupture et une fin, sur l'engagement `o` qui ecrit apres ce mois des jours joues
/// (`Objet::joue_apres`) posterieurs a cette fin, se refuse en les nommant, et rien n'est ecrit. Sa rupture se dit le
/// mois de ces jours, le dernier ou il est joue (`carte::la_rupture_se_dit_le_mois_de_sa_fin`). Le seul chemin qui
/// l'appelle est celui de toute carte qui change (`carte::Changements::appliquer`) : l'ecriture et l'apercu des
/// modifications en cours refusent de meme.
pub(crate) fn refuser_une_rupture_avant_des_jours_joues(ctx: &Contexte, o: &Objet, mois: Mois, saisie: &Carte) -> R<()> {
    if o.mensuel()? {
        return Ok(());
    }
    let (Some(_), Some(fin)) = (saisie.motif_rupture, saisie.fin) else { return Ok(()) };
    let Some((apres, jours)) = o.joue_apres(mois) else { return Ok(()) };
    let jours: Vec<String> = jours.iter().filter(|j| **j > fin).map(Jour::jj_mm_aaaa).collect();
    if jours.is_empty() {
        return Ok(());
    }
    let apres = apres.libelle(Graphie::Accentuee);
    Err(socle::refus!(
        "{} : la fin au {} tombe avant des jours joués en {} (le {}) : dire la rupture sur la carte de {}, ou retirer d'abord ces jours. Rien n'est écrit.",
        crate::salarie_nomme(ctx, o.carte().salarie.as_ref()),
        fin.jj_mm_aaaa(),
        apres,
        jours.join(", le "),
        apres
    ))
}

/// UN CONTRAT AU MOIS N'A QU'UN ENGAGEMENT : la carte d'un contrat paye au mois (CDI, CDD), neuve ou en saisie dans son
/// premier mois (`soi`, l'engagement qu'elle ecrit), dont le salarie a deja un autre contrat au mois commence le meme jour
/// (actif, et qui n'est pas qu'importe : `importe::refus` dit le sien) ne le refait pas, elle refuse et n'ecrit rien ;
/// cet engagement se designe et se modifie depuis sa carte. Deux contrats au mois du meme salarie commencent deux jours
/// differents (ils se suivent).
fn refuser_un_second_contrat_au_mois(ctx: &Contexte, stock: &Stock, e: &Carte, soi: Option<&Objet>) -> R<()> {
    if !e.mensuelle()? {
        return Ok(());
    }
    let (Some(cle), Some(debut)) = (&e.salarie, e.debut_lu()) else { return Ok(()) };
    let Some(o) = stock.contrat_au_mois_du_meme_jour(cle, debut, soi.map(|s| s.place))? else {
        return Ok(());
    };
    let nature = o.carte().nature_lue()?;
    let numero = crate::numeros::numero_dit(o.carte().numero.as_ref(), " (n° ", ")", "");
    let debut_dit = debut.jj_mm_aaaa();
    Err(socle::refus!(
        "{} : son {} commencé le {}{} a déjà son engagement ; une carte neuve ne le refait pas, il se modifie depuis sa \
         carte. Un nouveau contrat commence un autre jour. Rien n'est écrit.",
        ctx.nomme(cle),
        nature.libelle,
        debut_dit,
        numero
    ))
}

/// LA SAISIE D'UN ENGAGEMENT VALIDE ROUVERT, POSEE SUR SON MOIS : l'engagement `o` de l'ecran de `mois`, remis en saisie
/// (`etats::modifier`), prend `saisie` (`poser_sur`) ; un terme qui y change vaut a partir du `jour` de ce mois quand il
/// est dit, du 1er sinon. Refus : un engagement valide, un jour qui n'est pas un jour du contrat dans ce mois, ou des
/// bornes qui laisseraient hors du contrat un mois ou il a des jours payes ; rien n'est ecrit. L'engagement vit au mois
/// que ses dates disent, et y passe quand elles changent (`poser_a_sa_place`) : rend l'ecran qui le montre et
/// l'engagement tel qu'il s'y lit (`ecran_qui_le_montre`).
pub fn poser_la_saisie(ctx: &Contexte, mois: Mois, mut o: Objet, saisie: &Carte, jour: Option<socle::date::Jour>) -> R<(Mois, Objet)> {
    let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    // Le palier d'affectation de chaque jour d'un grand deplacement (`crate::proposer_les_paliers`), comme
    // `ecrire_la_carte`.
    let saisie = &crate::proposer_les_paliers(&stock, &ctx.lu.regles()?, saisie, mois)?;
    if o.est_valide() {
        return Err(socle::refus!("{} : {} est validé, il ne prend pas de saisie", mois, crate::etats::qui_de(ctx, &o)));
    }
    // Un mois rappele ne se rappelle qu'une fois dans le mois (`paies::refuser_un_mois_rappele_deux_fois`).
    let numero = saisie.numero.as_ref().or(o.carte().numero.as_ref());
    let avant: Vec<crate::LignePaie> = o.vue(mois, &ctx.lu.catalogues)?.into_iter().flat_map(|c| c.lignes().to_vec()).collect();
    crate::paies::refuser_un_mois_rappele_deux_fois(
        &ctx.lu,
        saisie.salarie.as_ref(),
        numero,
        mois,
        saisie.lignes(),
        &avant,
        crate::paies::PorteurDeRappels::Engagement(Some(o.place)),
    )?;
    let le = match jour {
        None => None,
        Some(j) => {
            let qui = crate::salarie_nomme(ctx, o.carte().salarie.as_ref());
            // AU PREMIER MOIS DE L'ENGAGEMENT, ses termes valent de son debut : un jour n'a rien a dater.
            if mois == o.fichier {
                return Err(socle::refus!(
                    "{} : {} est le premier mois de cet engagement, ce qu'il dit vaut depuis le début du contrat ; un jour \
                     n'y date rien. Pour que le contrat commence un autre jour, changez son début (« Début du contrat »). Rien n'est écrit.",
                    qui,
                    mois.libelle(Graphie::Accentuee)
                ));
            }
            let debut = o.carte().debut.ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Debut))?;
            let fin = o.carte().fin;
            if j < debut || fin.is_some_and(|f| j > f) {
                return Err(socle::refus!(
                    "{} : le contrat court du {}{} ; un changement au {} n'en est pas un jour. Rien n'est écrit.",
                    qui,
                    debut.jj_mm_aaaa(),
                    fin.map(|f| format!(" au {}", f.jj_mm_aaaa())).into_iter().collect::<String>(),
                    j.jj_mm_aaaa()
                ));
            }
            // Le premier jour du contrat dans le mois : le changement couvre tout ce que le mois en paie.
            (j > debut).then_some(j)
        }
    };
    let vers = stock.ou_vit(&o, mois, saisie);
    poser_a_sa_place(&mut o, mois, saisie, le, vers, &ctx.lu)?;
    // UN AVENANT QUI FAIT PASSER LE CONTRAT AU MOIS est un contrat paye au mois qui commence ce jour-la : il se refuse
    // quand la compagnie ne dit pas employer des permanents ce jour-la, comme une premiere carte (`engagements`).
    if !o.mensuel()? {
        if let Some((depuis, nature)) = o.au_mois_depuis()? {
            if !ctx.emploie_des_permanents_pendant(&socle::date::Periode::du_jour(depuis)) {
                return Err(socle::refus!(
                    concat!("{} : à partir du {}, ce contrat deviendrait un contrat payé au mois ({}), et la compagnie ne dit pas \
                     qu'elle emploie des salariés au mois ce jour-là. À faire : cocher « La compagnie emploie aussi des \
                     salariés au mois » dans ", droit::page!(Employeur), ", à cette date ; sinon garder sa nature. Rien n'est écrit."),
                    crate::salarie_nomme(ctx, o.carte().salarie.as_ref()),
                    depuis.jj_mm_aaaa(),
                    nature.libelle
                ));
            }
        }
    }
    ecrire_a_sa_place(ctx, &mut o)?;
    Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.ecran_qui_le_montre(mois, o.place)
}

/// Ce que la carte ecrit pour `mois`, pose sur l'objet `o` : ce que le moteur tient seul ne se prend pas de la saisie,
/// le numero du contrat ecrit se garde.
fn poser_sur(o: &mut Objet, mois: Mois, saisie: &Carte, le: Option<Jour>, lu: &droit::contexte::LuDeLaCompagnie) -> R<()> {
    let mut saisie = en_forme(saisie)?;
    if saisie.numero.is_none() {
        saisie.numero = o.carte().numero.clone();
    }
    let vue = o.vue(mois, &lu.catalogues)?;
    // Le debut qu'un mois suivant d'un contrat d'usage deduit de son premier jour (`Objet::vue`) n'est pas une saisie.
    if mois != o.fichier && o.carte().debut.is_none() && saisie.debut.is_some() && vue.as_ref().is_some_and(|v| v.debut == saisie.debut) {
        saisie.debut = None;
    }
    let avant = o.brut.clone();
    poser_le_mois(o, mois, &saisie, le, &lu.catalogues)?;
    figer_les_metiers(&mut o.brut_mut().saisie, &avant, lu)
}

/// LA CARTE TELLE QU'ELLE EST ECRITE, la seule que les routes `saisie` et `apercu` montrent : elle ne se fabrique qu'ici, en la lisant (son
/// engagement, son versement, ou le brouillon de l'un d'eux), et rien ne la change ensuite. Ce que le calcul prend pour une
/// case vide se dit a cote d'elle, jamais dedans : la case montree est la case ecrite.
#[derive(Debug, Clone)]
pub struct CarteMontree(Carte);

impl std::ops::Deref for CarteMontree {
    type Target = Carte;
    fn deref(&self) -> &Carte {
        &self.0
    }
}

impl CarteMontree {
    /// Celle que l'ecran de `mois` montre pour l'engagement `o` : valide et modifie, son brouillon de ce mois, a sa place
    /// (rendu aussi) ; sinon ce que l'engagement dit du mois (`Objet::vue`) ; `None` : il ne le touche pas. `qui` : le
    /// salarie qu'un refus nomme.
    pub fn de_l_engagement(o: &Objet, mois: Mois, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>, qui: &str) -> R<Option<(CarteMontree, Option<crate::carte::Brouillon>)>> {
        let Some(ecrite) = o.vue_validee(mois, catalogues)? else { return Ok(None) };
        Ok(Some(match Self::sous_le_brouillon(o, mois, &ecrite, catalogues, qui)? {
            Some((carte, b)) => (carte, Some(b)),
            None => (CarteMontree(ecrite), None),
        }))
    }

    /// Le brouillon de `mois` de l'engagement valide `o`, et la carte qu'il montre a la place de `ecrite` ; `None` : il n'en
    /// a pas. L'avenant du mois se deduit des termes dates de l'engagement ecrit (`Objet::vue`) : le brouillon ne le porte
    /// pas ; ses cles portees (la ligne du metier cree, la place de l'engagement) ne s'ecrivent pas (`en_forme`) : la carte
    /// changee reste celle de son engagement, quel que soit le debut qu'elle dit. Ses lignes se lisent comme celles de la
    /// carte ecrite (`Objet::heures_lues`) : les heures que font leurs jours ne s'ecrivent pas sur elles.
    pub fn sous_le_brouillon(o: &Objet, mois: Mois, ecrite: &Carte, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>, qui: &str) -> R<Option<(CarteMontree, crate::carte::Brouillon)>> {
        let Some(m) = o.brut.brouillon.as_ref().filter(|m| m.mois == mois && o.est_valide()) else { return Ok(None) };
        let mut changee = m.carte.clone();
        if let Some(lignes) = changee.lignes.take() {
            changee.lignes = Some(lignes.into_iter().map(|l| Objet::heures_lues(catalogues, l, mois)).collect::<R<Vec<_>>>()?);
        }
        let b = crate::carte::Brouillon::de_la_carte(&changee, qui)?;
        let carte = Carte {
            date_modification: ecrite.date_modification.clone(),
            avant: ecrite.avant.clone(),
            metier_cree: ecrite.metier_cree.clone(),
            place: ecrite.place,
            ..en_forme(&b.en_carte())?
        };
        Ok(Some((CarteMontree(carte), b)))
    }

    /// Celle que l'ecran de `mois` montre pour le versement `v` : valide et modifie, son brouillon de ce mois, a sa place
    /// (rendu aussi), avec la validation de la carte ecrite ; sinon sa carte.
    pub fn du_versement(v: &crate::etats::CarteDeVersement, mois: Mois, qui: &str) -> R<(CarteMontree, Option<crate::carte::Brouillon>)> {
        let Some(m) = v.versement.brouillon.as_ref().filter(|m| m.mois == mois && v.versement.valide.is_some()) else {
            return Ok((CarteMontree(v.carte.clone()), None));
        };
        let b = crate::carte::Brouillon::de_la_carte(&m.carte, qui)?;
        Ok((CarteMontree(Carte { valide: v.carte.valide.clone(), ..b.en_carte() }), Some(b)))
    }
}

/// CE QU'UNE CARTE ECRIT, DANS LA FORME ECRITE : ni ce que le moteur tient seul ni ce qu'il deduit ; sa nature, toujours.
/// Une carte ecrite deux fois a l'identique s'ecrit donc de meme, et sa relecture ne voit aucun changement.
/// L'apercu lit chaque carte dans cette forme aussi.
pub fn en_forme(saisie: &Carte) -> R<Carte> {
    // Ce que le moteur deduit, ou tient seul.
    let mut saisie = saisie.sans(&[Groupe::Deduit, Groupe::Vue]);
    // Ses cles portees non plus : la ligne du metier cree s'ecrit dans la saisie (`Saisie::metiers_crees`) ; la place
    // est celle de l'engagement ecrit.
    saisie.metier_cree = None;
    saisie.place = None;
    if !saisie.nature_lue()?.mensuelle() && saisie.lignes.is_none() && saisie.debut.is_some() && saisie.fin.is_some() {
        // UN MOIS DU CONTRAT SANS CACHET : un contrat aux bornes dites, sans ligne, s'ecrit `lignes: []` -- la DSN porte
        // le contrat avec un versement a zero, sans bulletin.
        saisie.lignes = Some(Vec::new());
    }
    Ok(saisie)
}

/// Pose la saisie que l'ecran montre pour `mois` sur l'objet `o` : son premier mois s'il commence en `mois` ; sinon,
/// LE MOIS DE LA CARTE EST LE « A PARTIR DE » : chaque terme qu'elle dit autrement que l'engagement a la fin du mois
/// change a partir du `le` dit, du 1er du mois sinon (`dater`), et vaut jusqu'au changement suivant ; ce qu'elle dit
/// d'autre (ses lignes, ses conges, ses primes, sa rupture) est le fait du mois, qui ne s'ecrit que s'il dit autre chose
/// que ce que le mois tient seul (les jours que le planning y met). Ce que tous les mois partagent (`Groupe::Partage`)
/// va a l'engagement. Les bornes ne laissent pas hors du contrat un mois ou il a des jours payes.
fn poser_le_mois(o: &mut Objet, mois: Mois, saisie: &Carte, le: Option<Jour>, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<()> {
    let fin_du_mois = mois.dernier_jour();
    let actuels = o.termes_a(&fin_du_mois);
    {
        let carte = &mut o.brut_mut().saisie.carte;
        for k in Champ::des(&[Groupe::Partage]) {
            if saisie.dit(k) || k != Champ::Numero {
                carte.prendre(saisie, k);
            }
        }
    }
    // La fin que la carte dit d'un autre mois que le sien va au mois ou le contrat finit (`Groupe::Fin`).
    let dernier = o.dernier_mois()?.filter(|d| *d != mois);
    let (reste, de_la_fin) = match &dernier {
        Some(_) => (saisie.sans(&[Groupe::Fin]), saisie.du_groupe(&[Groupe::Fin])),
        None => (saisie.clone(), Carte::default()),
    };
    if mois == o.fichier {
        let mut neuf = reste.clone();
        for k in Champ::des(&[Groupe::Partage]) {
            neuf.prendre(o.carte(), k);
        }
        neuf.reprendre_le_cadre(o.carte());
        o.brut_mut().saisie.carte = neuf;
    } else {
        let depuis = match le {
            Some(j) => j,
            None => mois.premier_jour(),
        };
        for k in Champ::des(&[Groupe::Terme]) {
            if actuels.comparable_du(k) != reste.comparable_du(k) {
                dater(o, k, mois, depuis, &reste)?;
            }
        }
        let faits = reste.du_groupe(&[Groupe::Fait, Groupe::Fin]);
        let seul = if o.mensuel()? { o.lignes_qui_reviennent(mois, catalogues)? } else { Carte { lignes: Some(o.lignes_du_planning(mois, catalogues)?), ..Carte::default() } };
        if socle::ecriture::comparable(&faits) == socle::ecriture::comparable(&seul) {
            o.brut_mut().saisie.faits.remove(&mois);
        } else {
            o.brut_mut().saisie.faits.insert(mois, faits);
        }
    }
    if let Some(d) = dernier.filter(|_| Champ::des(&[Groupe::Fin]).any(|c| de_la_fin.dit(c))) {
        poser_la_fin(o, d, &de_la_fin, catalogues)?;
    }
    garder_les_bornes(o)
}

/// LES BORNES NE LAISSENT PAS HORS DU CONTRAT UN MOIS OU IL A DES JOURS PAYES : refus, et rien n'est ecrit ; le fait d'un
/// mois hors des bornes qui n'en paie aucun s'efface.
fn garder_les_bornes(o: &mut Objet) -> R<()> {
    let mois_des_faits: Vec<Mois> = o.brut.saisie.faits.keys().copied().collect();
    for m in mois_des_faits {
        if o.dans_ses_bornes(m)? {
            continue;
        }
        if o.brut.saisie.faits.get(&m).is_some_and(|f| !f.lignes().is_empty()) {
            let bornes = match (o.carte().debut.map(|j| j.iso()), o.carte().fin.map(|j| j.iso())) {
                (Some(d), Some(f)) => format!("du {} au {}", d, f),
                (Some(d), None) => format!("du {}, sans fin", d),
                (None, Some(f)) => format!("jusqu'au {}, sans début", f),
                (None, None) => "sans début ni fin".to_string(),
            };
            return Err(socle::refus!(
                "Le contrat irait {}, et {} y porte des jours payés : un mois de paie ne tient pas un contrat \
                 qui ne le couvre pas. Rien n'est écrit. Retirer d'abord les lignes {}, ou garder des bornes qui le \
                 couvrent.",
                bornes,
                m.libelle(Graphie::Accentuee),
                socle::texte::de(&m.libelle(Graphie::Accentuee))
            ));
        }
        o.brut_mut().saisie.faits.remove(&m);
    }
    Ok(())
}

/// LA FIN DITE SUR LA CARTE D'UN AUTRE MOIS s'ecrit au mois `dernier`, celui ou le contrat finit (`Groupe::Fin`) : au
/// premier mois s'il finit dans celui-ci, sinon parmi ses faits ; un contrat d'usage dont ce mois n'avait pas de faits
/// y garde les jours que son planning y met.
fn poser_la_fin(o: &mut Objet, dernier: Mois, de_la_fin: &Carte, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<()> {
    if dernier == o.fichier {
        o.brut_mut().saisie.carte.recouvrir(de_la_fin);
        return Ok(());
    }
    let mensuel = o.mensuel()?;
    let mut faits = match o.faits_de(dernier) {
        Some(f) => f.clone(),
        None if mensuel => Carte::default(),
        None => Carte { lignes: Some(o.lignes_du_planning(dernier, catalogues)?), ..Carte::default() },
    };
    faits.recouvrir(de_la_fin);
    o.brut_mut().saisie.faits.insert(dernier, faits);
    Ok(())
}

/// UN TERME CHANGE A PARTIR DU `depuis` de `mois` : ce que les avenants du mois disaient de lui s'efface (la carte du
/// mois le redit), et sa nouvelle valeur, celle que dit `saisie` (rien : il se retire), s'ecrit a ce jour, sauf si c'est
/// deja la sienne la veille. Ce qui precede et les avenants des mois d'apres restent ce qu'ils sont. Un contrat jamais
/// valide qui ne disait rien de ce terme ne change pas : la carte le remplit, depuis son debut.
fn dater(o: &mut Objet, terme: Champ, mois: Mois, depuis: Jour, saisie: &Carte) -> R<()> {
    {
        let s = &mut o.brut_mut().saisie;
        for a in s.avenants.iter_mut().filter(|a| mois.contient(&a.depuis)) {
            a.termes.ote(terme);
            a.retires.retain(|c| *c != terme);
            if terme == Champ::Metier {
                a.retire_le_cadre = false;
            }
        }
        s.avenants.retain(|a| !a.vide());
    }
    let la_veille = depuis.veille()?;
    let veille = o.termes_a(&la_veille);
    if veille.comparable_du(terme) == saisie.comparable_du(terme) {
        return Ok(());
    }
    let jamais_dit = !o.carte().dit(terme) && o.avenants().iter().all(|a| !a.termes.dit(terme));
    if jamais_dit && o.carte_validee().is_none() {
        o.brut_mut().saisie.carte.prendre(saisie, terme);
        return Ok(());
    }
    // La cle gardee `cadre` disait le cadre du metier qu'elle accompagnait : sous un autre metier, le cadre se lit de lui
    // seul, et l'avenant qui change le metier la retire (`Objet::cadre_garde`).
    let retire_le_cadre = terme == Champ::Metier && o.cadre_garde(&la_veille).is_some();
    let s = &mut o.brut_mut().saisie;
    let i = match s.avenants.iter().position(|a| a.depuis == depuis) {
        Some(i) => i,
        None => {
            s.avenants.push(Avenant { depuis, termes: Carte::default(), retires: Vec::new(), retire_le_cadre: false });
            s.avenants.sort_by_key(|a| a.depuis);
            s.avenants.iter().position(|a| a.depuis == depuis).expect("l'avenant vient d'être posé")
        }
    };
    let a = &mut s.avenants[i];
    a.retire_le_cadre |= retire_le_cadre;
    if saisie.dit(terme) {
        a.termes.prendre(saisie, terme);
    } else {
        a.retires.push(terme);
        a.retires.sort();
    }
    Ok(())
}

impl Objet {
    /// L'engagement tel qu'une saisie gardee (`saisie`, celle d'une validation) le disait, au meme rang. Un engagement
    /// qui vit au mois de son debut (`ou_s_ecrit`) vivait alors au mois du debut que cette saisie disait ; sinon (un
    /// contrat commence avant le logiciel, ou importe), au meme fichier.
    pub fn d_apres_la_saisie(&self, saisie: &Saisie) -> Objet {
        let a_ses_dates = !self.est_importe() && crate::debut_brut(&self.brut).map(|d| d.mois_civil()) == Some(self.fichier);
        let fichier = match saisie.carte.debut_lu() {
            Some(d) if a_ses_dates => d.mois_civil(),
            _ => self.fichier,
        };
        Objet {
            fichier,
            place: self.place,
            brut: std::sync::Arc::new(Ecrit { saisie: saisie.clone(), ..Ecrit::default() }),
            lu: self.lu.clone(),
        }
    }
}

