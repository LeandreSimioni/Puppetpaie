//! LA CARTE VALIDE : ce qu'un engagement dit, une variante par nature de contrat (`logiciel/donnees/contrats-base.json`,
//! `natures` : `cddu_spectacle`, `cdi`, `cdd`). Chaque variante ne porte que ses cases : une case obligatoire y est une
//! valeur, une case facultative un `Option` (absent ou `null`, il est vide) ; ce
//! qui n'appartient pas a une nature n'existe pas dans sa variante. Le motif de recours d'un CDD est une enum, et seul
//! un motif de remplacement porte la personne remplacee (L. 1242-12, 1°).
//!
//! LE BROUILLON (`Brouillon`) est ce que la page enregistre tant que l'engagement n'est pas valide, ou par-dessus un
//! engagement valide qu'on modifie (`crate::stock::CarteEnBrouillon`) : une variante par nature aussi, chacune de ses
//! cases un `Option` ecrit `null` tant qu'elle n'est pas remplie. Il change par une liste de changements de case, tout ou
//! rien (`Changements`, route `enregistrer-saisie`), et s'ecrit entier. La carte qu'il ecrit (`saisie::Carte`) se lit en
//! carte valide (`CarteValide::depuis`) : il lui manque une case obligatoire, ou elle porte une case que sa nature n'a
//! pas, le refus nomme chacune et rien ne s'ecrit. Seule une carte valide entre dans les calculs (`crate::engagements`).
//!
//! Ce qui fonde l'obligation de chaque case : le salarie (R. 1221-34, 1°) ; le spectacle d'un CDDU (son numero d'objet,
//! S21.G00.40.050) ; ses lignes (les dates jouees, R. 1221-34, 12°, et la remuneration, L. 1242-12, 7°) ; le debut d'un
//! contrat paye au mois (R. 1221-34, 4°, S21.G00.40.001), son salaire (L. 1242-12, 7°) et ses heures par mois
//! (S21.G00.40.013) ; la fin d'un CDD (L. 1242-12, 2°, S21.G00.40.010 CCH-12) et son motif (S21.G00.40.021, SIG-11,
//! `cdd.champs."S21.G00.40.021".obligatoire`). Le reste est facultatif : aucun fait ne l'exige.

use serde::{Deserialize, Serialize};

use droit::contexte::{IdSalarie, IdSpectacle};
use droit::contrat_d_apprentissage::{AnneeDApprentissage, DiplomePrepare};
use droit::natures::{ModaliteDuTempsDeTravail, MotifDeRecours, MotifDeRupture, NatureDeContrat};
use socle::date::{Duree, EnJours, Jour};
use socle::grandeurs::{Heures, HeuresComplementaires, HeuresSupplementaires, Jours, Montant, MontantUnitaire, NombreDeMois, Par};
use socle::echec::R;

use crate::ligne::{LigneDonnee, LignePaie};
use crate::saisie::{Carte, Champ, CongePris, Groupe, Preavis, Prime, Valeur};

/// UN MODELE DE CONTRAT PROPRE A LA COMPAGNIE, qu'une carte choisit (`modele_contrat`) : `m` et un entier, l'id que la
/// compagnie lui donne a sa creation (`routes::modeles_contrat`, son seul ecrivain, par `de`), garde tel qu'ecrit ; aucun
/// choisi : le defaut de sa nature. Un autre texte se refuse a la lecture.
///
/// Modèle de contrat choisi : un modèle de contrat propre à la compagnie, qu'une carte choisit (`modele_contrat`) ;
/// aucun : le défaut de sa nature. `m` et un entier, gardé tel qu'écrit ; seul `IdDeModele::de` en fait un neuf (la
/// copie d'une base, `routes::modeles_contrat`). Que portent la carte, le contrat écrit d'un engagement, un modèle
/// spécial, le défaut d'une nature, les supprimés (`gabarits/contrats/modeles.json`), et les charges des routes de
/// modèles, lues à leur porte. Le modèle du bulletin (« simplifié », « complet ») est une autre notion.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct IdDeModele {
    texte: String,
    numero: u32,
}

impl IdDeModele {
    /// Le numero de l'id `texte`, s'il a la forme d'un id (`m` et un entier).
    fn numero_de(texte: &str) -> Option<u32> {
        match texte.strip_prefix('m').map(str::parse::<u32>) {
            Some(Ok(numero)) => Some(numero),
            Some(Err(_)) | None => None,
        }
    }

    /// L'id `texte` qu'un fichier ecrit (les modeles, une carte), ou ce qui le refuse.
    pub fn lire(texte: &str) -> R<IdDeModele> {
        match IdDeModele::numero_de(texte) {
            Some(numero) => Ok(IdDeModele { texte: texte.to_string(), numero }),
            None => Err(socle::refus!("Le modèle de contrat « {} » a un identifiant mal formé : le corriger dans le fichier des modèles.", texte)),
        }
    }

    /// L'id `texte` que nomme la charge d'une route (`id_de_la_charge`), ou ce qui le refuse : la phrase d'un modele
    /// qu'on ne connait pas, qui dit ou le choisir.
    pub fn de_la_charge(texte: &str) -> R<IdDeModele> {
        match IdDeModele::numero_de(texte) {
            Some(numero) => Ok(IdDeModele { texte: texte.to_string(), numero }),
            None => Err(IdDeModele::aucun(texte)),
        }
    }

    /// Le refus d'un modele `id` qu'on ne connait pas, qui dit ou le choisir : la seule phrase, que la charge et la
    /// recherche dans les modeles disent.
    pub fn aucun(id: impl std::fmt::Display) -> socle::echec::Echec {
        socle::refus!("Aucun modèle de contrat {} : en choisir un de la liste (modeles-contrat).", id)
    }

    /// L'id du modele de numero `numero`.
    pub fn de(numero: u32) -> IdDeModele {
        IdDeModele { texte: format!("m{}", numero), numero }
    }

    /// Son numero.
    pub fn numero(&self) -> u32 {
        self.numero
    }

    /// L'id tel qu'ecrit.
    pub fn texte(&self) -> &str {
        &self.texte
    }
}

impl std::fmt::Display for IdDeModele {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.texte)
    }
}

impl TryFrom<String> for IdDeModele {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<IdDeModele> {
        IdDeModele::lire(&s)
    }
}

/// LA LECTURE D'UN ID DANS LA CHARGE D'UNE ROUTE (`#[serde(deserialize_with = "engagement::carte::id_de_la_charge::deserialize")]`) :
/// un id mal forme s'y refuse par la phrase d'une charge (`IdDeModele::de_la_charge`), pas par celle du fichier.
pub mod id_de_la_charge {
    use super::IdDeModele;
    use serde::Deserialize;

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<IdDeModele, D::Error> {
        IdDeModele::de_la_charge(&String::deserialize(d)?).map_err(|e| serde::de::Error::custom(e.phrase))
    }

    /// Un id facultatif (`#[serde(default, deserialize_with = "…::option::deserialize")]`) : absent ou nul, aucun.
    pub mod option {
        use super::IdDeModele;
        use serde::Deserialize;

        pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<IdDeModele>, D::Error> {
            match Option::<String>::deserialize(d)? {
                Some(t) => IdDeModele::de_la_charge(&t).map(Some).map_err(|e| serde::de::Error::custom(e.phrase)),
                None => Ok(None),
            }
        }
    }
}

impl From<IdDeModele> for String {
    fn from(i: IdDeModele) -> String {
        i.texte
    }
}

/// Ce qu'une case de la carte est pour sa nature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Exige {
    Obligatoire,
    Facultatif,
}

/// LE FAIT QUI OUVRE UNE CASE DE LA CARTE : la case n'existe pour un engagement que si ce fait est vrai pour lui. Le
/// moteur le sait (la route qui rend la carte le lit : `routes::mois`, les cases ouvertes de chaque paie) ; aucun ne
/// se devine de l'ecran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FaitQuiOuvre {
    /// La compagnie a plus d'un etablissement (sinon le contrat est au siege).
    PlusieursEtablissements,
    /// Le contrat se fait signer ici, depuis son modele (`contrat.ecrits` de l'apercu appelle ses clauses particulieres).
    ContratEcrit,
    /// Le contrat peut avoir une periode d'essai, ou la carte en porte une (`essai_possible`).
    EssaiPossible,
    /// L'un et l'autre : le contrat se fait signer ici, et il peut avoir une periode d'essai.
    EssaiAEcrire,
    /// La compagnie a des modeles de contrat au choix pour cette nature (`routes::modeles_contrat::au_choix`).
    ModelesAuChoix,
    /// Le contrat a commence avant le logiciel, et aucune DSN importee ne dit deja son numero (regle 4).
    NumeroADire,
    /// La fin du contrat se dit ce mois (la porte « Imprévu… ») : un contrat paye au mois, le mois ou elle a lieu ; un
    /// contrat aux cachets, le dernier mois ou il est joue, que son planning continue apres ou non (son motif et le bloc
    /// S21.G00.62 sont de ce mois).
    FinCeMois,
    /// Le contrat finit ce mois sur un motif autre que celui d'une fin a son terme (le motif par defaut de la nature).
    MotifAvantTerme,
    /// Le motif de la fin appelle ce fait (`droit::permanents::faits_de_rupture`).
    DuMotif(droit::permanents::FaitDeRupture),
    /// Le preavis de la fin n'est pas effectue (`declarations::fctu::preavis_non_effectue`) : le dernier jour paye
    /// precede la fin.
    PreavisNonEffectue,
    /// Un contrat paye au mois a temps plein : ses heures supplementaires du mois (L. 3121-28).
    TempsPlein,
    /// Un contrat paye au mois a temps plein, sous une convention qui ne fixe pas les paliers des heures supplementaires :
    /// la loi les decompte par semaine (L. 3121-29 et L. 3121-36), celles qui passent la huitieme se disent a part
    /// (`engagement::heures_en_plus::decomptees_par_semaine`).
    HeuresDecompteesParSemaine,
    /// Un CDD du salarie, valide, finit avant ce CDI (`crate::solde::suite_d_un_cdd`) : la carte dit s'il le continue.
    ApresUnCdd,
    /// La convention doit une prime d'anciennete a ce contrat d'usage (`crate::presence::prime_due`), ou la carte dit qu'elle ne la
    /// paie pas : la carte l'enleve ou la remet.
    PrimeDAnciennete,
    /// Un contrat paye au mois a temps partiel (modalite 20 de S21.G00.40.014) : ses heures complementaires (L. 3123-20) et
    /// la repartition de ses horaires (L. 3123-6, 1°).
    TempsPartiel,
    /// Le contrat paye au mois change en cours de ce mois (`conges::a_temps_plein_avant_le_changement`) : ses heures en plus
    /// d'avant le changement se disent a part, elles ne se paient ni ne cotisent pareil.
    ChangeCeMois,
    /// Ce contrat etait a temps plein avant le changement, sous une convention qui laisse la loi decompter ses heures
    /// supplementaires par semaine (`HeuresDecompteesParSemaine`).
    ChangeCeMoisParSemaine,
    /// La convention du contrat range ses techniciens par niveau (`droit::minima::Convention::niveaux_de_la_grille`), et le
    /// catalogue ne sait pas sans hesiter celui du metier de la carte (`droit::emplois::Metier::niveau_a_dire`), et la
    /// prime d'anciennete ou le statut DSN le lisent sur la carte (`crate::minima::niveaux_a_dire`).
    NiveauADire,
    /// La carte nomme son salarie, ou porte deja des lignes (une copie) : une carte de CDDU neuve n'a pas de ligne avant
    /// son salarie, et sa premiere ligne nait quand elle le nomme (Leandre, 04/12/2026 : « pas de ligne avant le
    /// salarié ») ; une carte au mois garde ses lignes ouvertes (elles sont sous « Avancé », son salaire se calcule).
    LignesASaisir,
    /// La carte d'un contrat paye au mois porte des primes, telles qu'une installation les ecrivait avant que les primes
    /// soient des lignes de leur rubrique (AGENTS, regle de travail 2) : elles se lisent, se montrent et se paient
    /// (`conges::lignes_du_mois`), et aucune carte n'en ouvre la case sans en porter.
    PrimesEcrites,
    /// La carte garde le cout employeur qu'elle vise (`saisie::Carte::cout_vise`).
    CoutVise,
    /// Un arret de travail traverse ce mois du contrat d'usage, ou la carte dit deja le salaire qu'il fait perdre
    /// (`imprevus::perd_du_salaire`).
    ArretDuContrat,
    /// La carte d'un CDI dit la fin de la periode d'apprentissage par laquelle il commence (C. trav. L. 6222-7) : l'annee et
    /// le diplome se disent alors.
    PeriodeDApprentissage,
    /// La carte d'un CDI dit la fin de l'action de professionnalisation par laquelle il commence (L. 6325-11) : le diplome
    /// qu'a deja le salarie se dit alors.
    PeriodeDeProfessionnalisation,
}

/// QUAND UNE CASE EXISTE POUR UN ENGAGEMENT : toujours, ou si un fait est vrai pour lui.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ouverture {
    Toujours,
    Si(FaitQuiOuvre),
}

/// Une case de toute carte de sa nature.
const TOUJOURS: Ouverture = Ouverture::Toujours;

/// LES LIGNES DE LA CARTE `c` SE SAISISSENT-ELLES (`FaitQuiOuvre::LignesASaisir`) : elle nomme son salarie, ou elle porte
/// deja des lignes.
pub fn lignes_a_saisir(c: &Carte) -> bool {
    c.salarie.is_some() || c.lignes.as_ref().is_some_and(|l| !l.is_empty())
}

/// LA CARTE `c` PORTE-T-ELLE UNE PERIODE D'ESSAI, qui se montre et se vide.
fn essai_ecrit(c: &Carte) -> bool {
    c.periode_essai_jours.is_some_and(|j| !j.nulle())
}

/// LE CONTRAT DE LA CARTE `c`, de nature `nat`, PEUT-IL AVOIR UNE PERIODE D'ESSAI (`FaitQuiOuvre::EssaiPossible`) : oui, sauf
/// quand ses dates disent qu'il est trop court (`droit::essai::possible`) et que la carte n'en porte pas deja une. Des dates
/// qui manquent, ou qui se contredisent le temps d'en changer une, ne le disent pas ; ni la fin d'un contrat rompu avant
/// son terme, qui n'est plus celle qu'il prevoyait.
pub fn essai_possible(c: &Carte, nat: &droit::natures::Nature) -> R<bool> {
    if essai_ecrit(c) || nat.duree_indeterminee || nat.rompu_avant_terme(c.motif_rupture) {
        return Ok(true);
    }
    Ok(socle::echec::de_cote(c.contrat())?.flatten().is_none_or(|p| droit::essai::possible(&p)))
}

/// LA CARTE `c` PORTE-T-ELLE DES PRIMES ECRITES AVANT (`FaitQuiOuvre::PrimesEcrites`).
pub fn primes_ecrites(c: &Carte) -> bool {
    c.primes.as_ref().is_some_and(|p| !p.is_empty())
}

use droit::permanents::FaitDeRupture as D;
use FaitQuiOuvre as F;

/// LA PLACE D'UNE CASE OUVERTE SUR LA CARTE : de base (sur la carte), sous « Avancé », derriere la porte « Imprévu… »
/// (la fin du contrat), ou rendue (le moteur la tire d'autre chose et la montre, elle ne se saisit pas ; une cle d'une
/// ligne de paie rendue, le lieu, les heures, n'a pas de colonne : la route la rend ligne par ligne, avec chaque jour de
/// la ligne ou au pied de son « Détail », ou elle se saisit, `engagement::ligne::Cle::place`), ou au pied du « Détail » de
/// sa ligne, repliee (le territoire et le palier d'un frais de deplacement) ou visible (`PiedDuDetailVisible` : le pays d'une journee a l'etranger), ou
/// en tete de son « Détail », visible, avant les jours (`TeteDuDetailVisible` : les heures d'une semaine, d'un mois ou
/// d'une ligne sans jour du mois, « une des premières infos dont on a besoin », maquette validee par Leandre le
/// 02/12/2026, « Heures par semaine * »), ou
/// sur la ligne, dans les colonnes qu'elle laisse vides, son nom devant (`SurLaLigne` : le genre d'un avantage en
/// nature, la seule case de plus d'une ligne sans jours, sans quantite et sans taux ; maquette validee par Leandre le
/// 02/12/2026 : « Genre (i) : [autres ▾] »).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceDeLaCase {
    Base,
    Avance,
    Imprevu,
    Rendue,
    PiedDuDetail,
    PiedDuDetailVisible,
    TeteDuDetailVisible,
    SurLaLigne,
}

/// UNE NATURE DE CONTRAT ET SES CASES, declarees une fois : la structure (chaque case obligatoire une valeur, chaque case
/// facultative un `Option` present), la liste de ses cases (`CASES`), et sa lecture depuis la carte du mois, case par
/// case de meme nom. Chaque case dit le fait qui l'ouvre et sa place (`si Ouverture => Place`, `OUVERTES`) : une case
/// qui ne le dit pas ne compile pas ; une case facultative qui passe a une autre place quand un fait est vrai le dit a la
/// suite, et la case qu'elle y suit (`=> Rendue puis Imprevu apres MotifRupture si F::FinCeMois`, `DEPLACEES`). Ce que porte un motif de recours (`du_motif`, `DU_MOTIF`) est facultatif, et le
/// motif dit s'il le porte (`Proprietes::motif_de_remplacement`). Une case faite de plusieurs champs de la carte (l'emploi)
/// les nomme chacun (`emploi: … = Emploi + PcsEse + …`), et tous ont son ouverture et sa place.
///
/// Elle declare aussi SON BROUILLON (`$brouillon`) : les memes cases, chacune un `Option` lu present (une case pas encore
/// remplie s'ecrit `null`).
macro_rules! nature {
    (
        $(#[$a:meta])*
        $nom:ident / $brouillon:ident {
            obligatoire { $( $o:ident : $to:ty = $co:ident $( ecrite($eo:literal, $eoo:literal) )? si $oo:expr => $po:ident ),* $(,)? }
            facultatif { $( $f:ident : $tf:ty = $cf:ident $( + $cfx:ident )* $( ecrite($ef:literal) )? $( lue($lf:literal) )? si $of:expr => $pf:ident $( puis $pd:ident apres $pa:ident si $od:expr )? ),* $(,)? }
            du_motif { $( $m:ident : $tm:ty = $cm:ident ),* $(,)? }
        }
    ) => {
        /// LE BROUILLON de cette nature : chacune de ses cases, remplie ou non. Une case qui dit son ecriture
        /// (`ecrite(..)` : une grandeur, une duree) s'ecrit par elle, et se lit par sa lecture quand elle la dit (`lue(..)`).
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $brouillon {
            $( $( #[serde(serialize_with = $eoo)] )? pub $o: Option<$to>, )*
            $( $( #[serde(serialize_with = $ef)] )? $( #[serde(default, deserialize_with = $lf)] )? pub $f: Option<$tf>, )*
            $( pub $m: Option<$tm>, )*
            /// La cle portee de sa carte (`saisie::Carte::metier_cree`) : la ligne du metier cree que l'engagement ecrit
            /// garde, que le brouillon rend a sa carte (`Brouillon::en_carte`) ; ni case, ni ecrite, ni rendue.
            #[serde(skip)]
            pub metier_cree: Option<droit::emplois::MetierCree>,
        }

        impl $brouillon {
            /// Ses cases, dans l'ordre de la structure.
            pub const CASES: &'static [Champ] = &[ $( Champ::$co, )* $( Champ::$cf, $( Champ::$cfx, )* )* $( Champ::$cm, )* ];

            /// Aucune case remplie.
            fn vide() -> $brouillon {
                $brouillon { $( $o: None, )* $( $f: None, )* $( $m: None, )* metier_cree: None }
            }

            /// Ses cases, telles que la carte `c` les dit, et sa cle portee.
            fn de_la_carte(c: &Carte) -> $brouillon {
                $brouillon { $( $o: c.$o.clone(), )* $( $f: c.$f.clone(), )* $( $m: c.$m.clone(), )* metier_cree: c.metier_cree.clone() }
            }

            /// Ses cases, et sa cle portee, posees sur la carte `c`.
            fn sur_la_carte(&self, c: &mut Carte) {
                $( c.$o = self.$o.clone(); )*
                $( c.$f = self.$f.clone(); )*
                $( c.$m = self.$m.clone(); )*
                c.metier_cree = self.metier_cree.clone();
            }
        }

        $(#[$a])*
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $nom {
            $( $( #[serde(serialize_with = $eo)] )? pub $o: $to, )*
            $( $( #[serde(serialize_with = $ef)] )? $( #[serde(default, deserialize_with = $lf)] )? pub $f: Option<$tf>, )*
            $( pub $m: Option<$tm>, )*
        }

        impl $nom {
            /// Ses cases, dans l'ordre de la structure.
            pub const CASES: &'static [(Champ, Exige)] = &[ $( (Champ::$co, Exige::Obligatoire), )* $( (Champ::$cf, Exige::Facultatif), $( (Champ::$cfx, Exige::Facultatif), )* )* ];

            /// Le fait qui ouvre chacune de ses cases, et sa place, dans l'ordre de `CASES`.
            pub const OUVERTES: &'static [(Champ, Ouverture, PlaceDeLaCase)] = &[
                $( (Champ::$co, $oo, PlaceDeLaCase::$po), )*
                $( (Champ::$cf, $of, PlaceDeLaCase::$pf), $( (Champ::$cfx, $of, PlaceDeLaCase::$pf), )* )*
            ];

            /// Les cases qu'un motif de recours porte en plus des siennes.
            pub const DU_MOTIF: &'static [Champ] = &[ $( Champ::$cm, )* ];

            /// Les cases qui passent a une autre place quand un fait est vrai pour l'engagement, chacune juste apres une
            /// case de cette place (`puis Place apres Case si fait`).
            pub const DEPLACEES: &'static [(Champ, FaitQuiOuvre, PlaceDeLaCase, Champ)] = &[ $( $( (Champ::$cf, $od, PlaceDeLaCase::$pd, Champ::$pa), )? )* ];

            /// Ce que la carte `c` dit de cette nature ; `None` s'il lui manque une case obligatoire (`manques` les nomme).
            fn tiree(c: &Carte) -> Option<$nom> {
                Some($nom {
                    $( $o: c.$o.clone()?, )*
                    $( $f: c.$f.clone(), )*
                    $( $m: c.$m.clone(), )*
                })
            }
        }
    };
}

nature! {
    /// UN CDDU DU SPECTACLE (L. 1242-2, 3°) : l'artiste ou le technicien engage pour un spectacle, paye a ses lignes
    /// (cachets, heures). Son debut, sa fin et ses jours travailles se tirent de ses jours coches (les jours coches sont
    /// les jours travailles) : la carte les rend, elle ne les fait pas saisir ; un mois du contrat sans cachet
    /// (`lignes: []`) et un contrat repris d'un ancien logiciel les ecrivent. Le metier est toujours sur la carte (il est
    /// lie a l'engagement, pas a la personne : une carte qui nomme son salarie l'ecrit, celui de son dernier contrat ou de
    /// sa fiche, et il se change) ; la PCS-ESE, le code France Travail, les statuts et le cadre se lisent du metier
    /// (`droit::emplois::resoudre`) : la carte n'a pas de case « Cadre », un metier cadre se cree dans Configuration ›
    /// Métiers (`droit::emplois::MetierCree`). L'emploi ecrit et son libelle (`emploi_affichage`) sont rendus : ceux du
    /// bulletin d'une paie importee (`ecarts::refaire`), ou ceux que la case « Métier » montrait quand la carte s'est
    /// validee sans metier choisi (Leandre, 16/12/2026 : « ce qu'on voit dans la case est ce qui est enregistré »,
    /// `engagement::emploi_montre`) : la carte ne relit plus la fiche de son salarie. La fin d'un contrat qui se rompt passe par la porte « Imprévu… » : son motif, la fin du
    /// contrat (le dernier jour d'appartenance a l'entreprise, S21.G00.62.001 ; le motif ecrit le dernier jour joue, `la_fin_que_le_motif_ecrit`),
    /// puis ce que le motif appelle. Ce que rien ne lit pour un CDDU n'est pas sur sa carte : ni lieu (celui des lignes le dit), ni
    /// taux du cachet (celui de sa ligne), ni primes (une ligne de rubrique `prime`), ni ce que seul le solde de tout
    /// compte d'un contrat paye au mois lit (indemnite de licenciement, preavis non effectue, precarite : L. 1243-10, 1°,
    /// la faute grave qui prive du delai de prevenance d'une fin d'essai : L. 1221-25), ni ce que seule la rupture
    /// conventionnelle appelle.
    Cddu / BrouillonCddu {
        obligatoire {
            salarie: IdSalarie = Salarie si TOUJOURS => Base,
            spectacle: IdSpectacle = Spectacle si TOUJOURS => Base,
            lignes: Vec<LignePaie> = Lignes si Ouverture::Si(F::LignesASaisir) => Base,
        }
        facultatif {
            debut: Jour = Debut si TOUJOURS => Rendue,
            fin: Jour = Fin si TOUJOURS => Rendue puis Imprevu apres MotifRupture si F::FinCeMois,
            numero: crate::numeros::NumeroContrat = Numero si Ouverture::Si(F::NumeroADire) => Base,
            etablissement: droit::fiche::Nic = Etablissement si Ouverture::Si(F::PlusieursEtablissements) => Base,
            metier: droit::emplois::CodeEmploi = Metier si TOUJOURS => Base,
            niveau: droit::minima::CleDeGrille = Niveau si Ouverture::Si(F::NiveauADire) => Base,
            emploi: droit::emplois::EmploiEcrit = Emploi + PcsEse + CodeEmploiFt + Statut + StatutConventionnel + StatutCategorielRc lue("droit::emplois::EmploiEcrit::dit") si TOUJOURS => Rendue,
            emploi_affichage: String = EmploiAffichage si TOUJOURS => Rendue,
            periode_essai_jours: Duree<EnJours> = PeriodeEssaiJours ecrite("socle::date::Duree::ecrite_en_jours_opt") lue("socle::date::Duree::en_jours_opt") si Ouverture::Si(F::EssaiAEcrire) => Avance,
            prime_anciennete: bool = PrimeAnciennete si Ouverture::Si(F::PrimeDAnciennete) => Base,
            clauses_particulieres: String = ClausesParticulieres si Ouverture::Si(F::ContratEcrit) => Avance,
            modele_contrat: IdDeModele = ModeleContrat si Ouverture::Si(F::ModelesAuChoix) => Base,
            date_paiement: Jour = DatePaiement si TOUJOURS => Avance,
            cout_vise: Montant = CoutVise ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::CoutVise) => Rendue,
            salaire_perdu: Montant = SalairePerdu ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::ArretDuContrat) => Base,
            jours: Jours = Jours ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Rendue,
            motif_rupture: MotifDeRupture = MotifRupture si Ouverture::Si(F::FinCeMois) => Imprevu,
            notification_rupture: Jour = NotificationRupture si Ouverture::Si(F::DuMotif(D::NotificationRupture)) => Imprevu,
            engagement_licenciement: Jour = EngagementLicenciement si Ouverture::Si(F::DuMotif(D::EngagementLicenciement)) => Imprevu,
            preavis: Preavis = Preavis si Ouverture::Si(F::MotifAvantTerme) => Imprevu,
            transaction: droit::preavis::TransactionEnCours = Transaction si Ouverture::Si(F::DuMotif(D::Transaction)) => Imprevu,
            dernier_jour_paye: Jour = DernierJourPaye si Ouverture::Si(F::PreavisNonEffectue) => Imprevu,
        }
        du_motif {}
    }
}

nature! {
    /// UN CDI, paye au mois : son debut, son salaire et ses heures par mois. Sa fin est sa rupture.
    Cdi / BrouillonCdi {
        obligatoire {
            salarie: IdSalarie = Salarie si TOUJOURS => Base,
            debut: Jour = Debut si TOUJOURS => Base,
            salaire_mensuel: Par<Montant, NombreDeMois> = SalaireMensuel ecrite("socle::grandeurs::ecrit::nombre_json::serialize", "socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Base,
            quotite_contrat: Par<Heures, NombreDeMois> = QuotiteContrat ecrite("socle::grandeurs::ecrit::nombre_json::serialize", "socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Base,
        }
        facultatif {
            fin: Jour = Fin si TOUJOURS => Imprevu,
            numero: crate::numeros::NumeroContrat = Numero si Ouverture::Si(F::NumeroADire) => Base,
            etablissement: droit::fiche::Nic = Etablissement si Ouverture::Si(F::PlusieursEtablissements) => Base,
            metier: droit::emplois::CodeEmploi = Metier si TOUJOURS => Base,
            niveau: droit::minima::CleDeGrille = Niveau si Ouverture::Si(F::NiveauADire) => Base,
            suite_du_cdd: bool = SuiteDuCdd si Ouverture::Si(F::ApresUnCdd) => Base,
            lieu: String = Lieu si TOUJOURS => Avance,
            quotite_reference: Par<Heures, NombreDeMois> = QuotiteReference ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Avance,
            modalite_temps_travail: ModaliteDuTempsDeTravail = ModaliteTempsTravail si TOUJOURS => Avance,
            emploi: droit::emplois::EmploiEcrit = Emploi + PcsEse + CodeEmploiFt + Statut + StatutConventionnel + StatutCategorielRc lue("droit::emplois::EmploiEcrit::dit") si TOUJOURS => Rendue,
            periode_essai_jours: Duree<EnJours> = PeriodeEssaiJours ecrite("socle::date::Duree::ecrite_en_jours_opt") lue("socle::date::Duree::en_jours_opt") si TOUJOURS => Avance,
            repartition_horaire: String = RepartitionHoraire si Ouverture::Si(F::TempsPartiel) => Avance,
            clauses_particulieres: String = ClausesParticulieres si TOUJOURS => Avance,
            modele_contrat: IdDeModele = ModeleContrat si Ouverture::Si(F::ModelesAuChoix) => Base,
            lignes: Vec<LignePaie> = Lignes si TOUJOURS => Avance,
            conges_pris: Vec<CongePris> = CongesPris si TOUJOURS => Avance,
            primes: Vec<Prime> = Primes si Ouverture::Si(F::PrimesEcrites) => Avance,
            date_paiement: Jour = DatePaiement si TOUJOURS => Avance,
            cout_vise: Montant = CoutVise ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::CoutVise) => Rendue,
            jours: Jours = Jours ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Avance,
            heures_supplementaires: HeuresSupplementaires = HeuresSupplementaires ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::TempsPlein) => Avance,
            heures_supplementaires_a_50: HeuresSupplementaires = HeuresSupplementairesA50 ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::HeuresDecompteesParSemaine) => Avance,
            heures_complementaires: HeuresComplementaires = HeuresComplementaires ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::TempsPartiel) => Avance,
            heures_en_plus_avant: Heures = HeuresEnPlusAvant ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::ChangeCeMois) => Avance,
            heures_en_plus_avant_a_50: HeuresSupplementaires = HeuresEnPlusAvantA50 ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::ChangeCeMoisParSemaine) => Avance,
            indemnite_licenciement: Montant = IndemniteLicenciement ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::FinCeMois) => Imprevu,
            faute_grave: bool = FauteGrave si Ouverture::Si(F::FinCeMois) => Imprevu,
            motif_rupture: MotifDeRupture = MotifRupture si Ouverture::Si(F::FinCeMois) => Imprevu,
            notification_rupture: Jour = NotificationRupture si Ouverture::Si(F::DuMotif(D::NotificationRupture)) => Imprevu,
            engagement_licenciement: Jour = EngagementLicenciement si Ouverture::Si(F::DuMotif(D::EngagementLicenciement)) => Imprevu,
            signature_convention: Jour = SignatureConvention si Ouverture::Si(F::DuMotif(D::SignatureConvention)) => Imprevu,
            preavis: Preavis = Preavis si Ouverture::Si(F::MotifAvantTerme) => Imprevu,
            transaction: droit::preavis::TransactionEnCours = Transaction si Ouverture::Si(F::DuMotif(D::Transaction)) => Imprevu,
            dernier_jour_paye: Jour = DernierJourPaye si Ouverture::Si(F::PreavisNonEffectue) => Imprevu,
            en_droit_a_la_retraite: bool = EnDroitALaRetraite si Ouverture::Si(F::DuMotif(D::EnDroitALaRetraite)) => Imprevu,
            preavis_non_effectue: bool = PreavisNonEffectue si Ouverture::Si(F::DuMotif(D::PreavisNonEffectue)) => Imprevu,
            preavis_mois: NombreDeMois = PreavisMois ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::DuMotif(D::PreavisNonEffectue)) => Imprevu,
            precarite_due: bool = PrecariteDue si Ouverture::Si(F::DuMotif(D::PrecariteDue)) => Imprevu,
            precarite_pourquoi: String = PrecaritePourquoi si Ouverture::Si(F::DuMotif(D::PrecariteDue)) => Imprevu,
            salaire_reconstitue: Par<Montant, NombreDeMois> = SalaireReconstitue ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::DuMotif(D::SalaireReconstitue)) => Imprevu,
            conge_parental_partiel: Jour = CongeParentalPartiel si Ouverture::Si(F::DuMotif(D::CongeParentalPartiel)) => Imprevu,
            fin_d_apprentissage: Jour = FinDApprentissage si TOUJOURS => Avance,
            annee_d_apprentissage: AnneeDApprentissage = AnneeDApprentissage si Ouverture::Si(F::PeriodeDApprentissage) => Avance,
            diplome_prepare: DiplomePrepare = DiplomePrepare si Ouverture::Si(F::PeriodeDApprentissage) => Avance,
            deja_ce_niveau: bool = DejaCeNiveau si Ouverture::Si(F::PeriodeDApprentissage) => Avance,
            fin_de_professionnalisation: Jour = FinDeProfessionnalisation si TOUJOURS => Avance,
            bac_pro: bool = BacPro si Ouverture::Si(F::PeriodeDeProfessionnalisation) => Avance,
        }
        du_motif {}
    }
}

nature! {
    /// UN CDD ORDINAIRE (L. 1242-2, hors 3°), paye au mois : son debut et sa fin, son motif, son salaire et ses heures
    /// par mois.
    Cdd / BrouillonCdd {
        obligatoire {
            salarie: IdSalarie = Salarie si TOUJOURS => Base,
            debut: Jour = Debut si TOUJOURS => Base,
            fin: Jour = Fin si TOUJOURS => Base,
            motif_recours: MotifDeRecours = MotifRecours si TOUJOURS => Base,
            salaire_mensuel: Par<Montant, NombreDeMois> = SalaireMensuel ecrite("socle::grandeurs::ecrit::nombre_json::serialize", "socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Base,
            quotite_contrat: Par<Heures, NombreDeMois> = QuotiteContrat ecrite("socle::grandeurs::ecrit::nombre_json::serialize", "socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Base,
        }
        facultatif {
            numero: crate::numeros::NumeroContrat = Numero si Ouverture::Si(F::NumeroADire) => Base,
            etablissement: droit::fiche::Nic = Etablissement si Ouverture::Si(F::PlusieursEtablissements) => Base,
            metier: droit::emplois::CodeEmploi = Metier si TOUJOURS => Base,
            niveau: droit::minima::CleDeGrille = Niveau si Ouverture::Si(F::NiveauADire) => Base,
            lieu: String = Lieu si TOUJOURS => Avance,
            quotite_reference: Par<Heures, NombreDeMois> = QuotiteReference ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Avance,
            modalite_temps_travail: ModaliteDuTempsDeTravail = ModaliteTempsTravail si TOUJOURS => Avance,
            emploi: droit::emplois::EmploiEcrit = Emploi + PcsEse + CodeEmploiFt + Statut + StatutConventionnel + StatutCategorielRc lue("droit::emplois::EmploiEcrit::dit") si TOUJOURS => Rendue,
            periode_essai_jours: Duree<EnJours> = PeriodeEssaiJours ecrite("socle::date::Duree::ecrite_en_jours_opt") lue("socle::date::Duree::en_jours_opt") si Ouverture::Si(F::EssaiPossible) => Avance,
            repartition_horaire: String = RepartitionHoraire si Ouverture::Si(F::TempsPartiel) => Avance,
            clauses_particulieres: String = ClausesParticulieres si TOUJOURS => Avance,
            modele_contrat: IdDeModele = ModeleContrat si Ouverture::Si(F::ModelesAuChoix) => Base,
            lignes: Vec<LignePaie> = Lignes si TOUJOURS => Avance,
            conges_pris: Vec<CongePris> = CongesPris si TOUJOURS => Avance,
            primes: Vec<Prime> = Primes si Ouverture::Si(F::PrimesEcrites) => Avance,
            date_paiement: Jour = DatePaiement si TOUJOURS => Avance,
            cout_vise: Montant = CoutVise ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::CoutVise) => Rendue,
            jours: Jours = Jours ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Avance,
            heures_supplementaires: HeuresSupplementaires = HeuresSupplementaires ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::TempsPlein) => Avance,
            heures_supplementaires_a_50: HeuresSupplementaires = HeuresSupplementairesA50 ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::HeuresDecompteesParSemaine) => Avance,
            heures_complementaires: HeuresComplementaires = HeuresComplementaires ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::TempsPartiel) => Avance,
            heures_en_plus_avant: Heures = HeuresEnPlusAvant ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::ChangeCeMois) => Avance,
            heures_en_plus_avant_a_50: HeuresSupplementaires = HeuresEnPlusAvantA50 ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::ChangeCeMoisParSemaine) => Avance,
            indemnite_licenciement: Montant = IndemniteLicenciement ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::FinCeMois) => Imprevu,
            faute_grave: bool = FauteGrave si Ouverture::Si(F::FinCeMois) => Imprevu,
            motif_rupture: MotifDeRupture = MotifRupture si Ouverture::Si(F::FinCeMois) => Imprevu,
            notification_rupture: Jour = NotificationRupture si Ouverture::Si(F::DuMotif(D::NotificationRupture)) => Imprevu,
            engagement_licenciement: Jour = EngagementLicenciement si Ouverture::Si(F::DuMotif(D::EngagementLicenciement)) => Imprevu,
            signature_convention: Jour = SignatureConvention si Ouverture::Si(F::DuMotif(D::SignatureConvention)) => Imprevu,
            preavis: Preavis = Preavis si Ouverture::Si(F::MotifAvantTerme) => Imprevu,
            transaction: droit::preavis::TransactionEnCours = Transaction si Ouverture::Si(F::DuMotif(D::Transaction)) => Imprevu,
            dernier_jour_paye: Jour = DernierJourPaye si Ouverture::Si(F::PreavisNonEffectue) => Imprevu,
            en_droit_a_la_retraite: bool = EnDroitALaRetraite si Ouverture::Si(F::DuMotif(D::EnDroitALaRetraite)) => Imprevu,
            preavis_non_effectue: bool = PreavisNonEffectue si Ouverture::Si(F::DuMotif(D::PreavisNonEffectue)) => Imprevu,
            preavis_mois: NombreDeMois = PreavisMois ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::DuMotif(D::PreavisNonEffectue)) => Imprevu,
            precarite_due: bool = PrecariteDue si Ouverture::Si(F::DuMotif(D::PrecariteDue)) => Imprevu,
            precarite_pourquoi: String = PrecaritePourquoi si Ouverture::Si(F::DuMotif(D::PrecariteDue)) => Imprevu,
        }
        du_motif {
            personne_remplacee: String = PersonneRemplacee,
        }
    }
}

nature! {
    /// UN CONTRAT D'APPRENTISSAGE A DUREE LIMITEE (C. trav. L. 6222-7), paye au mois : son debut et sa fin, l'annee de
    /// formation et le diplome prepare, son salaire et ses heures par mois. Le contrat est un formulaire que le logiciel
    /// n'ecrit pas : aucune case ne sert qu'a lui.
    Apprentissage / BrouillonApprentissage {
        obligatoire {
            salarie: IdSalarie = Salarie si TOUJOURS => Base,
            debut: Jour = Debut si TOUJOURS => Base,
            fin: Jour = Fin si TOUJOURS => Base,
            annee_d_apprentissage: AnneeDApprentissage = AnneeDApprentissage si TOUJOURS => Base,
            diplome_prepare: DiplomePrepare = DiplomePrepare si TOUJOURS => Base,
            salaire_mensuel: Par<Montant, NombreDeMois> = SalaireMensuel ecrite("socle::grandeurs::ecrit::nombre_json::serialize", "socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Base,
            quotite_contrat: Par<Heures, NombreDeMois> = QuotiteContrat ecrite("socle::grandeurs::ecrit::nombre_json::serialize", "socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Base,
        }
        facultatif {
            deja_ce_niveau: bool = DejaCeNiveau si TOUJOURS => Avance,
            numero: crate::numeros::NumeroContrat = Numero si Ouverture::Si(F::NumeroADire) => Base,
            etablissement: droit::fiche::Nic = Etablissement si Ouverture::Si(F::PlusieursEtablissements) => Base,
            metier: droit::emplois::CodeEmploi = Metier si TOUJOURS => Base,
            niveau: droit::minima::CleDeGrille = Niveau si Ouverture::Si(F::NiveauADire) => Base,
            lieu: String = Lieu si TOUJOURS => Avance,
            quotite_reference: Par<Heures, NombreDeMois> = QuotiteReference ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Avance,
            modalite_temps_travail: ModaliteDuTempsDeTravail = ModaliteTempsTravail si TOUJOURS => Avance,
            emploi: droit::emplois::EmploiEcrit = Emploi + PcsEse + CodeEmploiFt + Statut + StatutConventionnel + StatutCategorielRc lue("droit::emplois::EmploiEcrit::dit") si TOUJOURS => Rendue,
            lignes: Vec<LignePaie> = Lignes si TOUJOURS => Avance,
            conges_pris: Vec<CongePris> = CongesPris si TOUJOURS => Avance,
            primes: Vec<Prime> = Primes si Ouverture::Si(F::PrimesEcrites) => Avance,
            date_paiement: Jour = DatePaiement si TOUJOURS => Avance,
            cout_vise: Montant = CoutVise ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::CoutVise) => Rendue,
            jours: Jours = Jours ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Avance,
            heures_supplementaires: HeuresSupplementaires = HeuresSupplementaires ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::TempsPlein) => Avance,
            heures_supplementaires_a_50: HeuresSupplementaires = HeuresSupplementairesA50 ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::HeuresDecompteesParSemaine) => Avance,
            heures_complementaires: HeuresComplementaires = HeuresComplementaires ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::TempsPartiel) => Avance,
            heures_en_plus_avant: Heures = HeuresEnPlusAvant ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::ChangeCeMois) => Avance,
            heures_en_plus_avant_a_50: HeuresSupplementaires = HeuresEnPlusAvantA50 ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::ChangeCeMoisParSemaine) => Avance,
            indemnite_licenciement: Montant = IndemniteLicenciement ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::FinCeMois) => Imprevu,
            faute_grave: bool = FauteGrave si Ouverture::Si(F::FinCeMois) => Imprevu,
            motif_rupture: MotifDeRupture = MotifRupture si Ouverture::Si(F::FinCeMois) => Imprevu,
            notification_rupture: Jour = NotificationRupture si Ouverture::Si(F::DuMotif(D::NotificationRupture)) => Imprevu,
            engagement_licenciement: Jour = EngagementLicenciement si Ouverture::Si(F::DuMotif(D::EngagementLicenciement)) => Imprevu,
            signature_convention: Jour = SignatureConvention si Ouverture::Si(F::DuMotif(D::SignatureConvention)) => Imprevu,
            preavis: Preavis = Preavis si Ouverture::Si(F::MotifAvantTerme) => Imprevu,
            transaction: droit::preavis::TransactionEnCours = Transaction si Ouverture::Si(F::DuMotif(D::Transaction)) => Imprevu,
            dernier_jour_paye: Jour = DernierJourPaye si Ouverture::Si(F::PreavisNonEffectue) => Imprevu,
            en_droit_a_la_retraite: bool = EnDroitALaRetraite si Ouverture::Si(F::DuMotif(D::EnDroitALaRetraite)) => Imprevu,
            preavis_non_effectue: bool = PreavisNonEffectue si Ouverture::Si(F::DuMotif(D::PreavisNonEffectue)) => Imprevu,
            preavis_mois: NombreDeMois = PreavisMois ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::DuMotif(D::PreavisNonEffectue)) => Imprevu,
        }
        du_motif {}
    }
}

nature! {
    /// UN CONTRAT DE PROFESSIONNALISATION A DUREE DETERMINEE (C. trav. L. 6325-5), paye au mois : son debut et sa fin, le
    /// diplome qu'a deja le salarie, son salaire et ses heures par mois. Le contrat est un formulaire que le logiciel n'ecrit
    /// pas : aucune case ne sert qu'a lui.
    Professionnalisation / BrouillonProfessionnalisation {
        obligatoire {
            salarie: IdSalarie = Salarie si TOUJOURS => Base,
            debut: Jour = Debut si TOUJOURS => Base,
            fin: Jour = Fin si TOUJOURS => Base,
            salaire_mensuel: Par<Montant, NombreDeMois> = SalaireMensuel ecrite("socle::grandeurs::ecrit::nombre_json::serialize", "socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Base,
            quotite_contrat: Par<Heures, NombreDeMois> = QuotiteContrat ecrite("socle::grandeurs::ecrit::nombre_json::serialize", "socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Base,
        }
        facultatif {
            bac_pro: bool = BacPro si TOUJOURS => Base,
            numero: crate::numeros::NumeroContrat = Numero si Ouverture::Si(F::NumeroADire) => Base,
            etablissement: droit::fiche::Nic = Etablissement si Ouverture::Si(F::PlusieursEtablissements) => Base,
            metier: droit::emplois::CodeEmploi = Metier si TOUJOURS => Base,
            niveau: droit::minima::CleDeGrille = Niveau si Ouverture::Si(F::NiveauADire) => Base,
            lieu: String = Lieu si TOUJOURS => Avance,
            quotite_reference: Par<Heures, NombreDeMois> = QuotiteReference ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Avance,
            modalite_temps_travail: ModaliteDuTempsDeTravail = ModaliteTempsTravail si TOUJOURS => Avance,
            emploi: droit::emplois::EmploiEcrit = Emploi + PcsEse + CodeEmploiFt + Statut + StatutConventionnel + StatutCategorielRc lue("droit::emplois::EmploiEcrit::dit") si TOUJOURS => Rendue,
            lignes: Vec<LignePaie> = Lignes si TOUJOURS => Avance,
            conges_pris: Vec<CongePris> = CongesPris si TOUJOURS => Avance,
            primes: Vec<Prime> = Primes si Ouverture::Si(F::PrimesEcrites) => Avance,
            date_paiement: Jour = DatePaiement si TOUJOURS => Avance,
            cout_vise: Montant = CoutVise ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::CoutVise) => Rendue,
            jours: Jours = Jours ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Avance,
            heures_supplementaires: HeuresSupplementaires = HeuresSupplementaires ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::TempsPlein) => Avance,
            heures_supplementaires_a_50: HeuresSupplementaires = HeuresSupplementairesA50 ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::HeuresDecompteesParSemaine) => Avance,
            heures_complementaires: HeuresComplementaires = HeuresComplementaires ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::TempsPartiel) => Avance,
            heures_en_plus_avant: Heures = HeuresEnPlusAvant ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::ChangeCeMois) => Avance,
            heures_en_plus_avant_a_50: HeuresSupplementaires = HeuresEnPlusAvantA50 ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::ChangeCeMoisParSemaine) => Avance,
            indemnite_licenciement: Montant = IndemniteLicenciement ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::FinCeMois) => Imprevu,
            faute_grave: bool = FauteGrave si Ouverture::Si(F::FinCeMois) => Imprevu,
            motif_rupture: MotifDeRupture = MotifRupture si Ouverture::Si(F::FinCeMois) => Imprevu,
            notification_rupture: Jour = NotificationRupture si Ouverture::Si(F::DuMotif(D::NotificationRupture)) => Imprevu,
            engagement_licenciement: Jour = EngagementLicenciement si Ouverture::Si(F::DuMotif(D::EngagementLicenciement)) => Imprevu,
            signature_convention: Jour = SignatureConvention si Ouverture::Si(F::DuMotif(D::SignatureConvention)) => Imprevu,
            preavis: Preavis = Preavis si Ouverture::Si(F::MotifAvantTerme) => Imprevu,
            transaction: droit::preavis::TransactionEnCours = Transaction si Ouverture::Si(F::DuMotif(D::Transaction)) => Imprevu,
            dernier_jour_paye: Jour = DernierJourPaye si Ouverture::Si(F::PreavisNonEffectue) => Imprevu,
            en_droit_a_la_retraite: bool = EnDroitALaRetraite si Ouverture::Si(F::DuMotif(D::EnDroitALaRetraite)) => Imprevu,
            preavis_non_effectue: bool = PreavisNonEffectue si Ouverture::Si(F::DuMotif(D::PreavisNonEffectue)) => Imprevu,
            preavis_mois: NombreDeMois = PreavisMois ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si Ouverture::Si(F::DuMotif(D::PreavisNonEffectue)) => Imprevu,
        }
        du_motif {}
    }
}

nature! {
    /// UN STAGE (la convention d'un etudiant, C. educ. L. 124-1 ; `droit::stage`), paye au mois : sa gratification par heure
    /// de presence. La convention est celle de l'etablissement d'enseignement : le logiciel ne l'ecrit pas. Ni conges, ni
    /// primes, ni heures en plus : ce qu'il recoit est `presence * gratification`.
    Stage / BrouillonStage {
        obligatoire {
            salarie: IdSalarie = Salarie si TOUJOURS => Base,
            debut: Jour = Debut si TOUJOURS => Base,
            fin: Jour = Fin si TOUJOURS => Base,
            gratification_horaire: Par<Montant, Heures> = GratificationHoraire ecrite("socle::grandeurs::ecrit::nombre_json::serialize", "socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Base,
        }
        facultatif {
            heures_de_presence: Heures = HeuresDePresence ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Base,
            numero: crate::numeros::NumeroContrat = Numero si Ouverture::Si(F::NumeroADire) => Base,
            etablissement: droit::fiche::Nic = Etablissement si Ouverture::Si(F::PlusieursEtablissements) => Base,
            metier: droit::emplois::CodeEmploi = Metier si TOUJOURS => Base,
            niveau: droit::minima::CleDeGrille = Niveau si Ouverture::Si(F::NiveauADire) => Base,
            lieu: String = Lieu si TOUJOURS => Avance,
            emploi: droit::emplois::EmploiEcrit = Emploi + PcsEse + CodeEmploiFt + Statut + StatutConventionnel + StatutCategorielRc lue("droit::emplois::EmploiEcrit::dit") si TOUJOURS => Rendue,
            lignes: Vec<LignePaie> = Lignes si TOUJOURS => Avance,
            date_paiement: Jour = DatePaiement si TOUJOURS => Avance,
            jours: Jours = Jours ecrite("socle::grandeurs::ecrit::nombre_json::option::serialize") si TOUJOURS => Avance,
            motif_rupture: MotifDeRupture = MotifRupture si Ouverture::Si(F::FinCeMois) => Imprevu,
        }
        du_motif {}
    }
}

/// LA CARTE VALIDE : une variante par nature de contrat, du nom de la sienne (`NatureDeContrat`), la nature dite
/// (`nature`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "nature", rename_all = "snake_case", deny_unknown_fields)]
pub enum CarteValide {
    CdduSpectacle(Cddu),
    Cdi(Cdi),
    Cdd(Cdd),
    Apprentissage(Apprentissage),
    Professionnalisation(Professionnalisation),
    Stage(Stage),
}

/// LE GESTE QUI OUVRE LE REPLI « AVANCÉ » D'UNE CARTE, parmi ses autres gestes, quand une de ses cases `cases` y est
/// (maquette validée le 10/12/2026 : le mot court, ses cases disent le reste une fois ouvertes). Les lignes de paie ont
/// leur rangee et n'y sont pas. `None` : rien n'y est.
pub fn titre_de_l_avance(cases: impl IntoIterator<Item = (Champ, PlaceDeLaCase)>) -> Option<String> {
    cases.into_iter().any(|(c, place)| place == PlaceDeLaCase::Avance && c != Champ::Lignes).then(|| "Avancé…".to_string())
}

/// UNE CASE OUVERTE POUR UN ENGAGEMENT (`CarteValide::cases_ouvertes`) : sa cle et sa place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CaseOuverte {
    pub cle: Champ,
    pub place: PlaceDeLaCase,
}

impl CarteValide {
    /// Les cases de la nature `n`.
    pub fn cases_de(n: NatureDeContrat) -> &'static [(Champ, Exige)] {
        match n {
            NatureDeContrat::CdduSpectacle => Cddu::CASES,
            NatureDeContrat::Cdi => Cdi::CASES,
            NatureDeContrat::Cdd => Cdd::CASES,
            NatureDeContrat::Apprentissage => Apprentissage::CASES,
            NatureDeContrat::Professionnalisation => Professionnalisation::CASES,
            NatureDeContrat::Stage => Stage::CASES,
        }
    }

    /// Le fait qui ouvre chaque case de la nature `n`, et sa place.
    pub fn ouvertures_de(n: NatureDeContrat) -> &'static [(Champ, Ouverture, PlaceDeLaCase)] {
        match n {
            NatureDeContrat::CdduSpectacle => Cddu::OUVERTES,
            NatureDeContrat::Cdi => Cdi::OUVERTES,
            NatureDeContrat::Cdd => Cdd::OUVERTES,
            NatureDeContrat::Apprentissage => Apprentissage::OUVERTES,
            NatureDeContrat::Professionnalisation => Professionnalisation::OUVERTES,
            NatureDeContrat::Stage => Stage::OUVERTES,
        }
    }

    /// Les cases de la nature `n` qui passent a une autre place quand un fait est vrai pour l'engagement.
    fn deplacees_de(n: NatureDeContrat) -> &'static [(Champ, FaitQuiOuvre, PlaceDeLaCase, Champ)] {
        match n {
            NatureDeContrat::CdduSpectacle => Cddu::DEPLACEES,
            NatureDeContrat::Cdi => Cdi::DEPLACEES,
            NatureDeContrat::Cdd => Cdd::DEPLACEES,
            NatureDeContrat::Apprentissage => Apprentissage::DEPLACEES,
            NatureDeContrat::Professionnalisation => Professionnalisation::DEPLACEES,
            NatureDeContrat::Stage => Stage::DEPLACEES,
        }
    }

    /// LE BLOC DE LA FIN S'OUVRE DE LUI-MEME (« Imprévu… », sans qu'on choisisse la porte) quand une de ses cases `cases`
    /// est dite sur la carte `c` de nature `n` : son motif, ce que le motif appelle, la fin d'un contrat paye au mois.
    /// Une case qui n'y vient que par un fait (`DEPLACEES` : la fin d'un CDDU) ne l'ouvre pas : une fin ecrite hors de
    /// toute rupture (un contrat repris d'un ancien logiciel) ne fait pas d'une carte une rupture.
    pub fn fin_ouverte(n: NatureDeContrat, cases: &[CaseOuverte], c: &Carte) -> bool {
        let deplacee = |x: Champ| CarteValide::deplacees_de(n).iter().any(|(d, _, _, _)| *d == x);
        cases.iter().any(|x| x.place == PlaceDeLaCase::Imprevu && !deplacee(x.cle) && c.dit(x.cle))
    }

    /// LES CASES OUVERTES D'UNE CARTE DE NATURE `n`, chacune sa place, dans l'ordre de la nature : celles de toute carte,
    /// et celles dont le fait est vrai pour elle (`vrai`, que la route qui rend la carte lit du moteur). Une case qu'aucun
    /// fait n'ouvre n'est pas rendue. Une case qui passe a une autre place quand un fait est vrai (`DEPLACEES` : la fin
    /// d'un CDDU, rendue, se dit dans sa rupture) y est quand il l'est, juste apres la case qu'elle y suit (le motif de la
    /// fin, avant ce que le motif appelle), ou apres les cases de cette place si celle-la n'est pas ouverte.
    pub fn cases_ouvertes(n: NatureDeContrat, vrai: &dyn Fn(FaitQuiOuvre) -> R<bool>) -> R<Vec<CaseOuverte>> {
        let mut out: Vec<CaseOuverte> = Vec::new();
        let mut deplacees = Vec::new();
        for (c, o, place) in CarteValide::ouvertures_de(n) {
            let ouverte = match o {
                Ouverture::Toujours => true,
                Ouverture::Si(f) => vrai(*f)?,
            };
            if !ouverte {
                continue;
            }
            match CarteValide::deplacees_de(n).iter().find(|(x, _, _, _)| x == c) {
                Some((_, f, ailleurs, apres)) if vrai(*f)? => deplacees.push((CaseOuverte { cle: *c, place: *ailleurs }, *apres)),
                _ => out.push(CaseOuverte { cle: *c, place: *place }),
            }
        }
        for (d, apres) in deplacees {
            match out.iter().position(|x| x.cle == apres && x.place == d.place) {
                Some(i) => out.insert(i + 1, d),
                None => out.push(d),
            }
        }
        Ok(out)
    }

    /// LES CASES QUE LA CARTE `c` DE NATURE `n` OUVRE SANS RIEN LIRE DU MOTEUR : celles de toute carte
    /// (`Ouverture::Toujours`), ses lignes quand elle nomme son salarie ou en porte (`lignes_a_saisir`), sa periode
    /// d'essai quand ses dates le permettent (`essai_possible` ; celle qu'un contrat d'usage ecrit, quand la carte en porte
    /// une : le reste dit s'il se fait signer ici), et ses primes ecrites avant quand elle en porte (`primes_ecrites`). Ce que rend une carte qui n'a pas encore de paie (une carte
    /// neuve, une copie), ou dont un fait ne se lit pas.
    pub fn cases_de_la_saisie(n: NatureDeContrat, c: &Carte) -> R<Vec<CaseOuverte>> {
        let nat = n.proprietes()?;
        CarteValide::cases_ouvertes(n, &|f| match f {
            FaitQuiOuvre::LignesASaisir => Ok(lignes_a_saisir(c)),
            FaitQuiOuvre::PrimesEcrites => Ok(primes_ecrites(c)),
            FaitQuiOuvre::EssaiPossible => essai_possible(c, &nat),
            FaitQuiOuvre::EssaiAEcrire => Ok(essai_ecrit(c)),
            _ => Ok(false),
        })
    }

    /// LES CASES QUE LE MOTIF DE RECOURS `motif` OUVRE sur une carte de nature `n`, en plus des siennes : de base, sur la
    /// carte qui le choisit (`Proprietes::motif_de_remplacement`) ; aucune pour un autre motif, ou aucun.
    pub fn cases_du_motif(n: NatureDeContrat, motif: Option<MotifDeRecours>) -> R<Vec<CaseOuverte>> {
        let nat = n.proprietes()?;
        Ok(match motif {
            Some(m) if nat.motif_de_remplacement(m) => CarteValide::du_motif_de(n).iter().map(|c| CaseOuverte { cle: *c, place: PlaceDeLaCase::Base }).collect(),
            _ => Vec::new(),
        })
    }

    /// Les cases qu'un motif de recours de la nature `n` porte en plus des siennes.
    pub fn du_motif_de(n: NatureDeContrat) -> &'static [Champ] {
        match n {
            NatureDeContrat::CdduSpectacle => Cddu::DU_MOTIF,
            NatureDeContrat::Cdi => Cdi::DU_MOTIF,
            NatureDeContrat::Cdd => Cdd::DU_MOTIF,
            NatureDeContrat::Apprentissage => Apprentissage::DU_MOTIF,
            NatureDeContrat::Professionnalisation => Professionnalisation::DU_MOTIF,
            NatureDeContrat::Stage => Stage::DU_MOTIF,
        }
    }

    /// LA NATURE `n` A-T-ELLE LA CASE `x` ? Sa nature, ses cases, et ce que porte un de ses motifs de recours (son motif
    /// dit ensuite s'il la porte).
    fn a_la_case(n: NatureDeContrat, x: Champ) -> bool {
        x == Champ::Nature || CarteValide::du_motif_de(n).contains(&x) || CarteValide::cases_de(n).iter().any(|(k, _)| *k == x)
    }

    /// LA CARTE DU MOIS `c`, VALIDE : sa nature dite, chaque case obligatoire remplie, aucune case que sa nature n'a pas.
    /// Le refus nomme chaque case a remplir (`A_REMPLIR`), ou chaque case a retirer ; `qui` : le salarie qu'il nomme. Ce
    /// que la vue deduit (`Groupe::Deduit`) et ce qu'elle dit de l'engagement ecrit (`Groupe::Vue`) ne sont pas des cases.
    pub fn depuis(c: &Carte, qui: &str) -> R<CarteValide> {
        let nature = CarteValide::verifiee(c, qui, None)?;
        let nat = nature.proprietes()?;
        let manquante = || crate::a_finir(format!("{}{}({})", qui, A_REMPLIR, nat.libelle));
        Ok(match nature {
            NatureDeContrat::CdduSpectacle => CarteValide::CdduSpectacle(Cddu::tiree(c).ok_or_else(manquante)?),
            NatureDeContrat::Cdi => CarteValide::Cdi(Cdi::tiree(c).ok_or_else(manquante)?),
            NatureDeContrat::Cdd => {
                let v = Cdd::tiree(c).ok_or_else(manquante)?;
                if v.personne_remplacee.is_some() && !nat.motif_de_remplacement(v.motif_recours) {
                    return Err(socle::refus!(
                        "{} : {} n'est pas une case d'un CDD conclu pour ce motif ({}) ; retirez-la de sa carte. Rien n'est écrit.",
                        qui,
                        guillemets(&[libelle(Champ::PersonneRemplacee)]),
                        v.motif_recours
                    ));
                }
                CarteValide::Cdd(v)
            }
            NatureDeContrat::Apprentissage => CarteValide::Apprentissage(Apprentissage::tiree(c).ok_or_else(manquante)?),
            NatureDeContrat::Professionnalisation => CarteValide::Professionnalisation(Professionnalisation::tiree(c).ok_or_else(manquante)?),
            NatureDeContrat::Stage => CarteValide::Stage(Stage::tiree(c).ok_or_else(manquante)?),
        })
    }

    /// LA NATURE DE LA CARTE `c`, CONTROLEE : sa nature dite, son motif de recours un de ceux qu'elle offre, aucune case
    /// que sa nature n'a pas, chaque case obligatoire remplie, sauf `sauf` (la seule que la comparaison d'une paie
    /// importee laisse vide : `CarteLue::depuis`). Le refus nomme chaque case a remplir ou a retirer.
    fn verifiee(c: &Carte, qui: &str, sauf: Option<Champ>) -> R<NatureDeContrat> {
        let Some(nature) = c.nature else {
            return Err(crate::a_finir(format!("{}{}", qui, crate::PAS_DE_NATURE)));
        };
        let cases = CarteValide::cases_de(nature);
        let nat = nature.proprietes()?;
        let libelle_nature = nat.libelle.clone();
        // Un motif que la nature n'offre pas se refuse en disant ceux qu'elle offre (`contrats-base.json`).
        if let Some(m) = c.motif_recours {
            if let Some(refus) = nat.motif_recours_refuse(m, qui)? {
                return Err(refus);
            }
        }
        let de_trop: Vec<&str> = Champ::TOUS
            .iter()
            .copied()
            .filter(|x| !matches!(x.groupe(), Groupe::Deduit | Groupe::Vue) && c.dit(*x) && !CarteValide::a_la_case(nature, *x))
            .map(libelle)
            .collect();
        if !de_trop.is_empty() {
            return Err(socle::refus!(
                "{} : {} {} pas une case d'un {} ; retirez-{} de sa carte. Rien n'est écrit.",
                qui,
                guillemets(&de_trop),
                if de_trop.len() > 1 { "ne sont" } else { "n'est" },
                libelle_nature,
                if de_trop.len() > 1 { "les" } else { "la" }
            ));
        }
        let manques: Vec<&str> = cases.iter().filter(|(x, e)| *e == Exige::Obligatoire && Some(*x) != sauf && !remplie(c, *x)).map(|(x, _)| libelle(*x)).collect();
        if !manques.is_empty() {
            return Err(crate::a_finir(format!("{}{}{} ({}).", qui, A_REMPLIR, guillemets(&manques), libelle_nature)));
        }
        Ok(nature)
    }

    /// Sa nature.
    pub fn nature(&self) -> NatureDeContrat {
        match self {
            CarteValide::CdduSpectacle(_) => NatureDeContrat::CdduSpectacle,
            CarteValide::Cdi(_) => NatureDeContrat::Cdi,
            CarteValide::Cdd(_) => NatureDeContrat::Cdd,
            CarteValide::Apprentissage(_) => NatureDeContrat::Apprentissage,
            CarteValide::Professionnalisation(_) => NatureDeContrat::Professionnalisation,
            CarteValide::Stage(_) => NatureDeContrat::Stage,
        }
    }
}

/// UNE CARTE ECRITE PAR UNE INSTALLATION, LUE : chaque case qu'aucune des natures `natures` de son engagement n'a se lit
/// et ne dit rien (une case qu'une nature a perdue, que sa carte portait quand elle s'ecrivait : le lieu, les primes ou
/// la faute grave d'un CDDU). Seule la lecture d'une saisie ecrite la fait (`stock::SaisieEcrite`) : une lecture ne
/// refuse jamais une carte d'avant, et ce qu'une carte d'aujourd'hui ecrit se refuse toujours (`CarteValide::verifiee`,
/// `Brouillon::de_la_carte`). Sans nature dite, rien ne s'ote. Ce que la vue deduit ou dit n'est pas une case.
pub(crate) fn sans_les_cases_retirees(c: &mut Carte, natures: &[NatureDeContrat]) {
    if natures.is_empty() {
        return;
    }
    for x in Champ::TOUS.iter().copied().filter(|x| !matches!(x.groupe(), Groupe::Deduit | Groupe::Vue)) {
        if !natures.iter().any(|n| CarteValide::a_la_case(*n, x)) {
            c.ote(x);
        }
    }
}

/// LA CARTE QUE LE CALCUL LIT (`crate::engagements`). Ce qui se saisit, se valide, se montre ou se declare ne lit qu'une
/// carte valide (`CarteValide`, `crate::LectureDesCartes::Saisie`) : un CDDU y joue toujours son spectacle. La comparaison d'une
/// paie importee (`crate::LectureDesCartes::Comparaison`, que seule `ecarts::refaire` fabrique) refait la paie que ses pieces
/// disent, pour l'historique et non pour declarer (Leandre, 30/11/2026 : « L'import, ça ne sert pas à faire des DSN, ça
/// sert à l'historique ») : un CDDU dont les pieces ne designent aucun spectacle (`importe::spectacle_de_la_paie` rend
/// `None`) s'y lit sans lui, ses autres cases obligatoires remplies.
pub(crate) enum CarteLue {
    Valide(CarteValide),
    CdduSansSpectacle(crate::ecarts::PourLaComparaison),
}

impl CarteLue {
    /// La carte `c` telle que `lecture` la lit ; `qui` : le salarie que le refus nomme.
    pub(crate) fn depuis(c: &Carte, qui: &str, lecture: crate::LectureDesCartes<'_>) -> R<CarteLue> {
        match lecture {
            crate::LectureDesCartes::Comparaison(preuve) if c.nature == Some(NatureDeContrat::CdduSpectacle) && c.spectacle.is_none() => {
                CarteValide::verifiee(c, qui, Some(Champ::Spectacle))?;
                Ok(CarteLue::CdduSansSpectacle(preuve))
            }
            crate::LectureDesCartes::Comparaison(_) | crate::LectureDesCartes::Saisie | crate::LectureDesCartes::Relecture(_) =>Ok(CarteLue::Valide(CarteValide::depuis(c, qui)?)),
        }
    }

    /// Sa nature.
    pub(crate) fn nature(&self) -> NatureDeContrat {
        match self {
            CarteLue::Valide(v) => v.nature(),
            CarteLue::CdduSansSpectacle(_) => NatureDeContrat::CdduSpectacle,
        }
    }
}

/// LE BROUILLON D'UNE CARTE : ce que la page enregistre tant que l'engagement n'est pas valide, peut-etre incomplet. Il
/// nait avec sa nature (une carte neuve s'ouvre dans celle que dit la route saisie du mois, `nouvelle_carte`) et n'existe jamais
/// sans elle ; chacune des cases de sa nature y est, remplie ou `null`. Il change d'une case a la fois (`Changement`) ;
/// changer de nature le fait changer de variante. Valider, c'est le lire en carte valide (`CarteValide::depuis`). Comme
/// la carte valide, une variante par nature, du nom de la sienne.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "nature", rename_all = "snake_case", deny_unknown_fields)]
pub enum Brouillon {
    CdduSpectacle(BrouillonCddu),
    Cdi(BrouillonCdi),
    Cdd(BrouillonCdd),
    Apprentissage(BrouillonApprentissage),
    Professionnalisation(BrouillonProfessionnalisation),
    Stage(BrouillonStage),
}

impl Brouillon {
    /// Un brouillon neuf de la nature `n` : aucune case remplie.
    pub fn neuf(n: NatureDeContrat) -> Brouillon {
        match n {
            NatureDeContrat::CdduSpectacle => Brouillon::CdduSpectacle(BrouillonCddu::vide()),
            NatureDeContrat::Cdi => Brouillon::Cdi(BrouillonCdi::vide()),
            NatureDeContrat::Cdd => Brouillon::Cdd(BrouillonCdd::vide()),
            NatureDeContrat::Apprentissage => Brouillon::Apprentissage(BrouillonApprentissage::vide()),
            NatureDeContrat::Professionnalisation => Brouillon::Professionnalisation(BrouillonProfessionnalisation::vide()),
            NatureDeContrat::Stage => Brouillon::Stage(BrouillonStage::vide()),
        }
    }

    /// Sa nature.
    pub fn nature(&self) -> NatureDeContrat {
        match self {
            Brouillon::CdduSpectacle(_) => NatureDeContrat::CdduSpectacle,
            Brouillon::Cdi(_) => NatureDeContrat::Cdi,
            Brouillon::Cdd(_) => NatureDeContrat::Cdd,
            Brouillon::Apprentissage(_) => NatureDeContrat::Apprentissage,
            Brouillon::Professionnalisation(_) => NatureDeContrat::Professionnalisation,
            Brouillon::Stage(_) => NatureDeContrat::Stage,
        }
    }

    /// Les cases de sa nature (et, pour un CDD, ce que porte un motif).
    pub fn cases(n: NatureDeContrat) -> &'static [Champ] {
        match n {
            NatureDeContrat::CdduSpectacle => BrouillonCddu::CASES,
            NatureDeContrat::Cdi => BrouillonCdi::CASES,
            NatureDeContrat::Cdd => BrouillonCdd::CASES,
            NatureDeContrat::Apprentissage => BrouillonApprentissage::CASES,
            NatureDeContrat::Professionnalisation => BrouillonProfessionnalisation::CASES,
            NatureDeContrat::Stage => BrouillonStage::CASES,
        }
    }

    /// LE BROUILLON QUE LA CARTE `c` ECRIT (la vue d'un mois d'un engagement en saisie, `stock::Objet::vue`) : sa nature
    /// dite, et aucune case que sa nature n'a pas (le refus les nomme). Ce que la vue deduit (`Groupe::Deduit`) et ce
    /// qu'elle dit de l'engagement ecrit (`Groupe::Vue`) ne sont pas des cases. `qui` : le salarie que le refus nomme.
    pub fn de_la_carte(c: &Carte, qui: &str) -> R<Brouillon> {
        let Some(n) = c.nature else {
            return Err(crate::a_finir(format!("{}{}", qui, crate::PAS_DE_NATURE)));
        };
        let cases = Brouillon::cases(n);
        let de_trop: Vec<&str> = Champ::TOUS
            .iter()
            .copied()
            .filter(|x| !matches!(x.groupe(), Groupe::Deduit | Groupe::Vue) && *x != Champ::Nature && c.dit(*x) && !cases.contains(x))
            .map(libelle)
            .collect();
        if !de_trop.is_empty() {
            return Err(socle::refus!(
                "{} : {} {} pas une case d'un {}. Rien n'est écrit.",
                qui,
                guillemets(&de_trop),
                if de_trop.len() > 1 { "ne sont" } else { "n'est" },
                n.proprietes()?.libelle
            ));
        }
        Ok(match n {
            NatureDeContrat::CdduSpectacle => Brouillon::CdduSpectacle(BrouillonCddu::de_la_carte(c)),
            NatureDeContrat::Cdi => Brouillon::Cdi(BrouillonCdi::de_la_carte(c)),
            NatureDeContrat::Cdd => Brouillon::Cdd(BrouillonCdd::de_la_carte(c)),
            NatureDeContrat::Apprentissage => Brouillon::Apprentissage(BrouillonApprentissage::de_la_carte(c)),
            NatureDeContrat::Professionnalisation => Brouillon::Professionnalisation(BrouillonProfessionnalisation::de_la_carte(c)),
            NatureDeContrat::Stage => Brouillon::Stage(BrouillonStage::de_la_carte(c)),
        })
    }

    /// La carte qu'il ecrit : sa nature et ses cases remplies.
    pub fn en_carte(&self) -> Carte {
        let mut c = Carte { nature: Some(self.nature()), ..Carte::default() };
        match self {
            Brouillon::CdduSpectacle(b) => b.sur_la_carte(&mut c),
            Brouillon::Cdi(b) => b.sur_la_carte(&mut c),
            Brouillon::Cdd(b) => b.sur_la_carte(&mut c),
            Brouillon::Apprentissage(b) => b.sur_la_carte(&mut c),
            Brouillon::Professionnalisation(b) => b.sur_la_carte(&mut c),
            Brouillon::Stage(b) => b.sur_la_carte(&mut c),
        }
        c
    }

    /// LE CHANGEMENT D'UNE CASE `ch`, applique. Changer de nature change le brouillon de variante : les cases propres a
    /// l'ancienne disparaissent, celles propres a la nouvelle naissent vides, et une case des deux (le salarie, le metier,
    /// les bornes, les lignes...) garde ce qu'elle dit : c'est la meme case, et l'ecran la montre telle quelle. Refus :
    /// une case que sa nature n'a pas, un motif de recours que sa nature n'offre pas ; rien ne change.
    pub fn changer(&mut self, ch: Changement, qui: &str) -> R<()> {
        let mut c = self.en_carte();
        if let Changement::Nature(n) = ch {
            let mut neuve = Carte { nature: Some(n), metier_cree: c.metier_cree.clone(), ..Carte::default() };
            for x in Brouillon::cases(n) {
                neuve.prendre(&c, *x);
            }
            *self = Brouillon::de_la_carte(&neuve, qui)?;
            return Ok(());
        }
        let x = ch.champ();
        if !Brouillon::cases(self.nature()).contains(&x) {
            let nat = self.nature().proprietes()?;
            return Err(socle::refus!("{} : {} n'est pas une case d'un {}. Rien n'est écrit.", qui, guillemets(&[libelle(x)]), nat.libelle));
        }
        if let Changement::MotifRecours(Some(m)) = &ch {
            let nat = self.nature().proprietes()?;
            if let Some(refus) = nat.motif_recours_refuse(*m, qui)? {
                return Err(refus);
            }
        }
        // L'EMPLOI QUE LA CARTE REND SANS LE FAIRE SAISIR (celui d'un contrat d'usage, `PlaceDeLaCase::Rendue`) et son
        // libelle sont ceux que sa case « Métier » montrait a sa validation (`etats::avec_l_emploi_montre`), jamais ceux
        // d'une charge. Renvoyer ceux qu'elle porte ne dit rien. Les bornes et les jours, rendus aussi, s'ecrivent par
        // leurs gestes.
        let change_l_emploi = match &ch {
            Changement::Emploi(e) => Some(*e != c.emploi),
            Changement::EmploiAffichage(a) => Some(*a != c.emploi_affichage),
            _ => None,
        };
        if change_l_emploi == Some(true) && CarteValide::ouvertures_de(self.nature()).iter().any(|(k, _, p)| *k == x && *p == PlaceDeLaCase::Rendue) {
            return Err(socle::refus!("{} : l'emploi se choisit par la case « Métier ». Rien n'est écrit.", qui));
        }
        ch.poser(&mut c);
        *self = Brouillon::de_la_carte(&c, qui)?;
        Ok(())
    }
}

impl Brouillon {
    /// LA CARTE D'UN SALARIE EN ALTERNANCE SANS SALAIRE PREND SON MINIMUM (`apprentissage::salaire_minimum`), des que sa carte et sa fiche
    /// le disent, et celle d'un stage la gratification minimale (`stage::gratification_minimale`) : une case comme une
    /// autre, que la personne monte.
    pub fn preremplir_le_minimum(&mut self, ctx: &droit::contexte::Contexte, mois: socle::mois::Mois) -> R<()> {
        let carte = self.en_carte();
        let salaire = match self {
            Brouillon::Apprentissage(b) => &mut b.salaire_mensuel,
            Brouillon::Professionnalisation(b) => &mut b.salaire_mensuel,
            Brouillon::Cdi(b) => &mut b.salaire_mensuel,
            Brouillon::Stage(b) => {
                if b.gratification_horaire.is_none() {
                    b.gratification_horaire = Some(crate::stage::gratification_minimale(ctx, &mois.premier_jour())?);
                }
                return Ok(());
            }
            Brouillon::CdduSpectacle(_) | Brouillon::Cdd(_) => return Ok(()),
        };
        if salaire.is_none() {
            *salaire = crate::apprentissage::salaire_minimum(ctx, &carte, mois)?;
        }
        Ok(())
    }

    /// LA CARTE PROPOSEE A UN AUTRE SALARIE, copiee de ce brouillon (Leandre, 24/11/2026 : « copier l'engagement pour
    /// proposer à un autre salarié, c'est hyper courant ») : les changements qui la font d'une carte neuve de sa nature
    /// (`Changement::qui_font`), chaque case qui se copie (`se_copie`) telle qu'elle est ; les autres restent vides, le
    /// salarie le premier. Ce sont ceux qu'`enregistrer-saisie` ecrit, par le chemin d'une carte neuve. Les lignes se
    /// copient entieres, frais compris, sauf la retenue d'un trop-percu (Leandre, 24/11/2026 : « copie c'est copie, c'est plus facile de supprimer ») :
    /// la carte neuve les montre, et la personne retire ce qui n'est pas vrai du nouveau salarie.
    pub fn proposee_a_un_autre_salarie(&self, regles: &droit::catalogue::Regles) -> Changements {
        let n = self.nature();
        let de = self.en_carte();
        let mut c = Carte { nature: Some(n), ..Carte::default() };
        for x in Brouillon::cases(n).iter().copied().filter(|x| se_copie(n, *x)) {
            c.prendre(&de, x);
        }
        // Un trop-percu est la dette du salarie copie, pas du nouveau.
        if let Some(lignes) = c.lignes.as_mut() {
            lignes.retain(|l| regles.de(l.rubrique()) != droit::catalogue::TROP_PERCU);
        }
        Changements(Changement::qui_font(&c, regles).into_iter().map(Changement::en_charge).collect())
    }
}

/// UNE CASE D'UNE CARTE DE NATURE `n` QUI SE COPIE POUR UN AUTRE SALARIE (`Brouillon::proposee_a_un_autre_salarie`) :
/// ce que l'engagement fait faire (le spectacle, les lignes, leurs rubriques et leurs dates, les termes du contrat, la
/// date du paiement). Ne se copie pas ce qui appartient au salarie ou a un acte : le salarie, son metier et son niveau
/// (Leandre, 04/12/2026 : « tu copies tout sauf le salarié et son métier et ce qui est attaché », « oui pour le
/// niveau » ; la carte qui nomme le nouveau salarie prend ceux de son dernier contrat, `routes::mois`) ; le numero
/// (celui d'un contrat deja declare), le CDD qu'il continue, la prime d'anciennete qu'elle enleve ; ce que la carte rend sans le faire saisir (`PlaceDeLaCase::Rendue` : les bornes, les jours et
/// l'emploi d'un CDDU, tires de ses lignes ou d'une piece) ; ce que le salarie a fait ou pris ce mois (ses conges, ses
/// primes, ses jours, ses heures en plus) ; la fin de son contrat et ce qu'elle appelle (le groupe `Fin`, l'indemnite de
/// licenciement, la faute grave) ; ce que la vue deduit ou dit de l'engagement ecrit.
fn se_copie(n: NatureDeContrat, x: Champ) -> bool {
    let rendue = CarteValide::ouvertures_de(n).iter().any(|(c, _, p)| *c == x && *p == PlaceDeLaCase::Rendue);
    !rendue
        && match x {
            Champ::Spectacle
            | Champ::Nature
            | Champ::Debut
            | Champ::Fin
            | Champ::Etablissement
            | Champ::Lieu
            | Champ::MotifRecours
            | Champ::AnneeDApprentissage
            | Champ::DiplomePrepare
            | Champ::DejaCeNiveau
            | Champ::FinDApprentissage
            | Champ::FinDeProfessionnalisation
            | Champ::BacPro
            | Champ::QuotiteContrat
            | Champ::QuotiteReference
            | Champ::ModaliteTempsTravail
            | Champ::SalaireMensuel
            | Champ::GratificationHoraire
            | Champ::Emploi
            | Champ::PcsEse
            | Champ::CodeEmploiFt
            | Champ::Statut
            | Champ::StatutConventionnel
            | Champ::StatutCategorielRc
            | Champ::PeriodeEssaiJours
            | Champ::PersonneRemplacee
            | Champ::RepartitionHoraire
            | Champ::ClausesParticulieres
            | Champ::ModeleContrat
            | Champ::Lignes
            | Champ::DatePaiement => true,
            Champ::Salarie
            | Champ::SuiteDuCdd
            | Champ::PrimeAnciennete
            | Champ::Metier
            | Champ::EmploiAffichage
            | Champ::Niveau
            | Champ::Numero
            | Champ::CongesPris
            | Champ::Primes
            | Champ::Jours
            | Champ::HeuresDePresence
            | Champ::HeuresSupplementaires
            | Champ::HeuresSupplementairesA50
            | Champ::HeuresComplementaires
            | Champ::HeuresEnPlusAvant
            | Champ::HeuresEnPlusAvantA50
            | Champ::CoutVise
            | Champ::SalairePerdu
            | Champ::IndemniteLicenciement
            | Champ::FauteGrave
            | Champ::MotifRupture
            | Champ::NotificationRupture
            | Champ::EngagementLicenciement
            | Champ::SignatureConvention
            | Champ::Preavis
            | Champ::Transaction
            | Champ::DernierJourPaye
            | Champ::EnDroitALaRetraite
            | Champ::PreavisNonEffectue
            | Champ::PreavisMois
            | Champ::PrecariteDue
            | Champ::PrecaritePourquoi
            | Champ::SalaireReconstitue
            | Champ::CongeParentalPartiel
            | Champ::JoursContrat
            | Champ::DateModification
            | Champ::Avant
            | Champ::Valide
            | Champ::Importe => false,
        }
}

impl Brouillon {
    /// Le salarie d'une carte de CDDU qui ne dit pas son metier : celle dont le metier se pre-remplit
    /// (`preremplir_le_metier`).
    pub fn salarie_sans_metier(&self) -> Option<&IdSalarie> {
        match self {
            Brouillon::CdduSpectacle(b) if b.metier.is_none() => b.salarie.as_ref(),
            _ => None,
        }
    }

    /// LE METIER ET LE NIVEAU D'UNE CARTE DE CDDU QUI VIENT DE NOMMER SON SALARIE, PRE-REMPLIS ET ECRITS AVEC ELLE, quand
    /// elle ne dit pas de metier : `metier`, celui que la route a trouve pour ce salarie (celui de son dernier contrat,
    /// `dernier_contrat`, `metier_de`) ; `niveau`, celui de ce meme contrat (`niveau_de`), quand la carte n'en dit pas et
    /// qu'il est l'un des choix de ce metier aujourd'hui (`niveau_parmi_les_choix`, sur la carte de `mois`) : le niveau est
    /// celui du metier dans sa grille (Leandre, 04/12/2026 : « oui pour le niveau »). Le metier est lie a l'engagement, pas
    /// a la personne : il se change sur la carte. Un pre-remplissage ne refuse rien : un niveau qui n'est plus un choix
    /// laisse la case vide ; seul le disque qui refuse remonte. `qui` : le salarie que la carte nomme.
    pub fn preremplir_le_metier(&mut self, ctx: &droit::contexte::Contexte, mois: socle::mois::Mois, metier: droit::emplois::CodeEmploi, niveau: Option<droit::minima::CleDeGrille>, qui: &str) -> R<()> {
        let nature = self.nature();
        let Brouillon::CdduSpectacle(b) = self else { return Ok(()) };
        if b.salarie.is_none() || b.metier.is_some() {
            return Ok(());
        }
        b.metier = Some(metier);
        if b.niveau.is_none() {
            if let Some(n) = niveau {
                let mut c = self.en_carte();
                c.niveau = Some(n.clone());
                if socle::echec::de_cote(niveau_parmi_les_choix(ctx, mois, nature, &c, qui, false))? == Some(true) {
                    if let Brouillon::CdduSpectacle(b) = self {
                        b.niveau = Some(n);
                    }
                }
            }
        }
        Ok(())
    }

    /// LES LIGNES DONT PERSONNE N'A CHOISI LA RUBRIQUE SUIVENT CELLE QUE LA CARTE PROPOSE
    /// (`proposees::par_defaut_de_la_carte`), le brouillon rendu (rien ne s'ecrit ici) : `avant`, la carte telle qu'elle etait avant ses
    /// changements, et le brouillon, telle qu'elle est apres : une carte deja ecrite (la premiere ecriture d'une carte,
    /// une copie, garde ses lignes telles qu'elle les porte). Quand ce qu'elle
    /// propose change (un metier dit : sa convention prevoit d'autres rubriques en tete, `minima::rubriques_prevues`),
    /// une ligne qui porte encore la rubrique proposee avant, et rien d'autre que ses jours, prend la rubrique proposee
    /// apres, avec ses jours. Une ligne dont on a choisi la rubrique (une autre que celle proposee), ou dans laquelle on a
    /// saisi autre chose que ses jours, ne bouge pas. `qui` : le salarie que le refus nomme.
    pub fn avec_les_lignes_qui_suivent(&self, ctx: &droit::contexte::Contexte, mois: socle::mois::Mois, avant: &Carte, qui: &str) -> R<Brouillon> {
        let jour = mois.premier_jour();
        let mut carte = self.en_carte();
        let Some(lignes) = carte.lignes.take() else { return Ok(self.clone()) };
        let ancienne = crate::proposees::par_defaut_de_la_carte(ctx, avant, &jour)?;
        let nouvelle = crate::proposees::par_defaut_de_la_carte(ctx, &carte, &jour)?;
        let (Some(ancienne), Some(nouvelle)) = (ancienne, nouvelle) else { return Ok(self.clone()) };
        if ancienne == nouvelle {
            return Ok(self.clone());
        }
        // Ses jours sont ranges au mois ou elle vit (`Changements::appliquer`) : la ligne qui suit s'y range aussi.
        let au_mois = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.mois_des_jours(mois, carte.debut, &lignes);
        let mut suivies = Vec::new();
        for l in lignes {
            suivies.push(match ligne_qui_suit(ctx.lu.catalogues()?, au_mois, &l, &ancienne, &nouvelle, qui)? {
                Some(suivie) => suivie,
                None => l,
            });
        }
        carte.lignes = Some(suivies);
        Brouillon::de_la_carte(&carte, qui)
    }
}

/// LA LIGNE `l` D'UNE CARTE DE `mois`, QUAND PERSONNE N'EN A CHOISI LA RUBRIQUE (`Brouillon::avec_les_lignes_qui_suivent`)
/// : celle de la rubrique `nouvelle`, avec les jours de `l`. Personne ne l'a choisie quand `l` est la ligne neuve de la
/// rubrique `ancienne` (`LigneDonnee::neuve`) portant ses seuls jours, sans quantite (rangee comme toute ligne,
/// `ligne::ranger`) ; sinon `None`, et `l` reste telle qu'elle est. Une rubrique `nouvelle` qui ne compte pas de jours ne
/// prend pas une ligne qui en a : `None`.
fn ligne_qui_suit(catalogues: &droit::catalogue::Catalogues, mois: socle::mois::Mois, l: &LignePaie, ancienne: &droit::catalogue::CodeDeRubrique, nouvelle: &droit::catalogue::CodeDeRubrique, qui: &str) -> R<Option<LignePaie>> {
    if l.rubrique() != ancienne {
        return Ok(None);
    }
    let Some(donnee) = l.donnee(&catalogues.regles().de(l.rubrique())) else { return Ok(None) };
    let jour = donnee.jour(mois);
    let sans_quantite = |x: &Option<Vec<crate::ligne::DateDeLigne>>| x.iter().flatten().map(|d| d.portant(None)).collect::<Vec<_>>();
    let (dates, planning) = (sans_quantite(&donnee.dates), sans_quantite(&donnee.planning));
    // La ligne neuve de la rubrique `code`, avec ces jours ; `None` : sa forme ne compte pas de jours, et il y en a.
    let neuve_avec_les_jours = |code: &droit::catalogue::CodeDeRubrique| -> R<Option<LigneDonnee>> {
        let mut x = LigneDonnee::neuve(&catalogues.rubrique_a_saisir(code, &jour)?)?;
        match (x.dates.is_some(), x.planning.is_some()) {
            (true, true) => (x.dates, x.planning) = (Some(dates.clone()), Some(planning.clone())),
            (true, false) if planning.is_empty() => x.dates = Some(dates.clone()),
            _ if dates.is_empty() && planning.is_empty() => {}
            _ => return Ok(None),
        }
        Ok(Some(x))
    };
    let Some(telle_qu_elle_s_ouvre) = neuve_avec_les_jours(ancienne)? else { return Ok(None) };
    if crate::ligne::ranger(catalogues, mois, vec![telle_qu_elle_s_ouvre], qui)?.first() != Some(l) {
        return Ok(None);
    }
    let Some(suivie) = neuve_avec_les_jours(nouvelle)? else { return Ok(None) };
    Ok(crate::ligne::ranger(catalogues, mois, vec![suivie], qui)?.into_iter().next())
}

/// LE DERNIER CONTRAT DU SALARIE `s`, d'ici ou repris d'un ancien logiciel (l'historique du salarie est d'un seul
/// tenant) : le contrat actif de debut le plus tard (`sauf` mis a part : l'engagement de la carte elle-meme) ; a debut
/// egal, celui du fichier du mois le plus tard, puis du rang le plus haut dans ce fichier (le dernier ecrit). `None` sans
/// aucun contrat. C'est la seule lecture de ce qu'une carte qui nomme son salarie en prend : son metier (`metier_de`),
/// son niveau (`niveau_de`) et la rubrique de ses lignes de travail (`rubriques_du_contrat`).
pub fn dernier_contrat(stock: &crate::stock::Stock, s: &IdSalarie, sauf: Option<&crate::stock::Objet>) -> R<Option<crate::stock::Objet>> {
    let mut dernier: Option<((Jour, socle::mois::Mois, crate::stock::PlaceEcrite), crate::stock::Objet)> = None;
    for o in stock.objets()? {
        let c = o.carte();
        if c.salarie.as_ref() != Some(s) || o.est_non_actif() {
            continue;
        }
        if sauf.is_some_and(|x| x.place == o.place) {
            continue;
        }
        let Some(debut) = c.debut_lu() else { continue };
        let cle = (debut, o.premier_mois(), o.place);
        if dernier.as_ref().is_some_and(|(d, _)| cle <= *d) {
            continue;
        }
        dernier = Some((cle, o));
    }
    Ok(dernier.map(|(_, o)| o))
}

/// LE METIER DU CONTRAT `o` a son dernier avenant (`dernier_contrat`) : le metier et l'emploi sont des termes du contrat
/// (`saisie::Groupe::Terme`), qui valent jusqu'a ce qu'un avenant les change (`stock::Objet::derniers_termes`). Celui
/// d'un contrat repris, qui n'ecrit pas de metier, est celui que nomme le code emploi que son bulletin imprime
/// (`CodeEmploi::du_code_declare`), quand il en nomme un. L'emploi qu'un contrat sans metier choisi a ecrit a sa
/// validation (`saisie::Carte::emploi_fige`) est celui de la fiche de son salarie, pas un metier choisi : il n'en dit
/// pas. `None` s'il ne dit pas de metier. Le metier qui ne se lit pas est une erreur : elle dit pourquoi rien ne se
/// pre-remplit (l'appelant ne refuse rien pour elle), et un contrat plus ancien n'est pas lu a sa place.
pub fn metier_de(o: &crate::stock::Objet) -> R<Option<droit::emplois::CodeEmploi>> {
    let v = o.derniers_termes();
    let ecrit = if v.emploi_fige() { None } else { v.emploi.and_then(|e| e.code_emploi_ft) };
    Ok(match (v.metier, ecrit) {
        (Some(m), _) => Some(m),
        (None, Some(ft)) => droit::emplois::CodeEmploi::du_code_declare(&ft)?,
        (None, None) => None,
    })
}

/// Le niveau du contrat `o` a son dernier avenant (`dernier_contrat`), un terme comme son metier ; `None` s'il n'en dit
/// pas.
pub fn niveau_de(o: &crate::stock::Objet) -> Option<droit::minima::CleDeGrille> {
    o.derniers_termes().niveau
}

/// LES RUBRIQUES DES LIGNES DU CONTRAT `o` (`dernier_contrat`), sur chacun des mois que sa saisie touche
/// (`stock::Objet::mois_saisis`, chacun tel que sa vue le montre), chacune une fois, dans l'ordre ou elles viennent ;
/// celles de ses lignes de travail se reconnaissent au catalogue (`proposees::de_la_premiere_ligne`).
pub fn rubriques_du_contrat(o: &crate::stock::Objet, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<Vec<droit::catalogue::CodeDeRubrique>> {
    let mut codes: Vec<droit::catalogue::CodeDeRubrique> = Vec::new();
    for m in o.mois_saisis() {
        let Some(v) = o.vue(m, catalogues)? else { continue };
        for l in v.lignes.iter().flatten() {
            if !codes.contains(l.rubrique()) {
                codes.push(l.rubrique().clone());
            }
        }
    }
    Ok(codes)
}

/// UN GESTE SUR LES LIGNES D'UNE CARTE (le changement `{"case": "ligne", "valeur": {"geste": …}}`) : le moteur le fait
/// sur les lignes telles qu'elles sont a ce moment de l'appel (`Changements::appliquer`, chacun dans l'ordre), et ce
/// qu'il en fait s'ecrit comme le changement de la case `lignes`. La route rend chacun la ou il se fait (« + une ligne »,
/// la croix d'une ligne, celle d'un jour) ; qui ecrit toutes ses lignes d'un coup donne la case `lignes`. Une ligne se
/// nomme par son rang (`ligne::RangDeLigne`, celui que la route rend), les lignes que le moteur pose comprises.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "geste", rename_all = "snake_case", deny_unknown_fields)]
pub enum GesteDeLigne {
    /// UNE LIGNE NEUVE, au bout, telle qu'une ligne neuve de la carte la prend (`LignesNeuves`) : de `rubrique`, sinon
    /// de celle qu'une ligne neuve de la carte prend, lue comme la paie la lira
    /// (`proposees::par_defaut_de_la_carte`) ; une carte qui n'en propose aucune prend une ligne vide.
    Ajouter {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rubrique: Option<droit::catalogue::CodeDeRubrique>,
    },
    /// La ligne `ligne` s'en va.
    Retirer { ligne: crate::ligne::RangDeLigne },
    /// LA LIGNE `ligne` PREND LA RUBRIQUE `rubrique` : elle devient la ligne neuve de cette rubrique (`LignesNeuves`), sans
    /// rien garder de ce qu'elle disait, ses jours compris (Leandre, 24/12/2026 : « changer de rubrique doit tout supprimer »).
    Rubrique { ligne: crate::ligne::RangDeLigne, rubrique: droit::catalogue::CodeDeRubrique },
    /// LA LIGNE `ligne` PREND LE TAUX `taux` (`null` : sa case se vide) : celui que le montant vise a trouve (la route
    /// `ajuster` le rend dans les changements qui l'ecrivent).
    Taux {
        ligne: crate::ligne::RangDeLigne,
        #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
        taux: Option<MontantUnitaire>,
    },
    /// LA LIGNE `ligne` PREND LA QUANTITE `quantite` (`null` : sa case se vide), comme si on la tapait dans sa case :
    /// une ligne qui se compte jour par jour la repartit sur ses jours (`LigneDonnee::ranger`).
    Quantite { ligne: crate::ligne::RangDeLigne, quantite: Option<crate::ligne::QuantiteDeLigne> },
    /// LA LIGNE `ligne` PREND LES JOURS `jours`, tels que son calendrier les coche, et aucun autre : la seule facon dont
    /// ses jours changent, un jour ajoute ou retire compris. Un jour qu'elle a deja garde tout ce qu'il dit ; sa quantite
    /// suit ses jours (`poser_les_jours`).
    Jours { ligne: crate::ligne::RangDeLigne, jours: Vec<Jour> },
    /// LE JOUR `jour` S'AJOUTE A LA LIGNE `ligne`, comme une case qu'on coche dans son calendrier : un jour d'un mois
    /// suivant va a son planning (`LigneDonnee::ranger`) ; un jour qu'elle a deja ne change rien ; une ligne qui n'a pas
    /// de jours se refuse en le disant.
    AjouterUnJour { ligne: crate::ligne::RangDeLigne, jour: Jour },
    /// Le jour `jour` quitte la ligne `ligne`, avec tout ce qu'il y dit (sa quantite, ses heures, son lieu).
    RetirerUnJour { ligne: crate::ligne::RangDeLigne, jour: Jour },
    /// LE JOUR `jour` DE LA LIGNE `ligne` (sans jour : chacun) QUI NE DIT PAS SA FACTURE PREND CELLE DE `montant`, le taux
    /// qu'elle paie : la compagnie a la facture, d'au moins ce montant (Leandre, 27/12/2026 : « une date où j'ai la
    /// facture, une date où j'ai pas ») ; un montant deja tape reste. `null` : il n'en dit plus.
    Factures {
        ligne: crate::ligne::RangDeLigne,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        jour: Option<Jour>,
        #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
        montant: Option<MontantUnitaire>,
    },
    /// La ligne `ligne` passe au rang `vers` (compte sans elle).
    Deplacer { ligne: crate::ligne::RangDeLigne, vers: crate::ligne::RangDeLigne },
    /// La ligne `ligne`, telle qu'elle se donne (une ligne copiee d'une carte), se pose au rang `rang` ; sans rang, au
    /// bout.
    Poser { ligne: LigneDonnee, rang: Option<crate::ligne::RangDeLigne> },
}

/// AUCUN GESTE DE LIGNE : un changement que le moteur pose sur une carte n'en porte plus (`Changement::sans_geste`) ; le
/// compilateur le tient, aucun ne se pose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AucunGeste {}

impl Serialize for AucunGeste {
    fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        match *self {}
    }
}

/// CE QU'UNE LIGNE NEUVE DE LA RUBRIQUE PREND SUR UNE CARTE (`GesteDeLigne::Ajouter`, `GesteDeLigne::Rubrique`) : la
/// route le dit (le taux du cachet du mois, le pourcentage que la convention fixe au metier).
pub type LignesNeuves<'a> = dyn Fn(&Carte, &droit::catalogue::CodeDeRubrique) -> R<LigneDonnee> + 'a;

/// La ligne `l` (de la carte du salarie `qui`, au `mois`) se compte-t-elle jour par jour (`QuantiteDeLigne::se_compte_par_jour`) ?
fn par_jour(ctx: &droit::contexte::Contexte, mois: socle::mois::Mois, l: &LigneDonnee, qui: &str) -> R<bool> {
    let code = l.rubrique.as_ref().ok_or_else(|| socle::refus!("{} : cette ligne n'a pas de rubrique.", qui))?;
    Ok(crate::ligne::QuantiteDeLigne::se_compte_par_jour(ctx.lu.catalogues()?.rubrique(code, &mois.premier_jour())?.unite))
}

/// CHACUN DES JOURS DE LA LIGNE `l` DIT LA QUANTITE QU'IL PORTE, comme la page les envoie quand on coche ou qu'on vide
/// une case (le « Détail » montre la part de chaque jour) : des jours nus prennent leur part de sa quantite
/// (`QuantiteDeLigne::repartie`) ; des jours qui disent deja la leur ne changent pas.
fn jours_dits(l: &mut LigneDonnee) {
    let Some(q) = l.quantite.flatten() else { return };
    if let Some(dates) = l.dates.as_mut().filter(|d| !d.is_empty() && d.iter().all(|x| x.quantite().is_none())) {
        let parts = q.repartie(socle::compte::Compte::de(dates.iter()));
        *dates = dates.iter().zip(parts).map(|(d, p)| d.portant(Some(p))).collect();
    }
}

/// Les jours de la ligne `l`, ceux du mois et ceux du planning.
fn ses_jours(l: &LigneDonnee) -> impl Iterator<Item = Jour> + '_ {
    [&l.dates, &l.planning].into_iter().flatten().flatten().map(|d| d.jour())
}

/// LA LIGNE `l` (de la carte du salarie `qui`, au `mois`) PREND LES JOURS `jours`, et sa quantite les suit : une ligne qui
/// se compte jour par jour ne la dit plus, chaque jour garde ce qu'il portait et un jour neuf arrive sans la sienne
/// (`LignePaie::jours_tenus` : 4 · 3 · 3 puis un jour ajoute, 4 · 3 · 3 · vide, 10 heures, un jour retire, 4 · 3, 7 heures ;
/// un cachet par jour coche, 2 cachets pour 2 jours). Aucun de ses jours du mois ne reste : une quantite qui ne se deduit
/// pas d'un nombre de jours (des heures) passe aux nouveaux (35 heures d'une semaine deplacee a la suivante). Sans jour du
/// mois avant, sa quantite est celle qu'on a tapee : elle reste. Une ligne qui n'a pas de jours les refuse.
fn poser_les_jours(ctx: &droit::contexte::Contexte, mois: socle::mois::Mois, l: &mut LigneDonnee, jours: &[Jour], qui: &str) -> R<()> {
    use crate::ligne::{DateDeLigne, QuantiteDeLigne};
    let r = ctx.lu.catalogues()?.rubrique(l.rubrique.as_ref().ok_or_else(|| socle::refus!("{} : cette ligne n'a pas de rubrique.", qui))?, &mois.premier_jour())?;
    if !crate::ligne::FormeSaisie::de(&r)?.is_some_and(|f| f.cles().contains(&crate::ligne::Cle::Dates)) {
        return Err(socle::refus!("{} : la ligne « {} » ne se compte pas en jours, elle n'en prend aucun. Rien n'est écrit.", qui, r.libelle));
    }
    let mut voulus = jours.to_vec();
    voulus.sort();
    voulus.dedup();
    let mut deja: Vec<Jour> = ses_jours(l).collect();
    deja.sort();
    deja.dedup();
    if voulus == deja {
        return Ok(());
    }
    if QuantiteDeLigne::se_compte_par_jour(r.unite) && l.dates.as_ref().is_some_and(|d| !d.is_empty()) {
        // Un jour coche, un forfait : le nombre de ses jours la refait.
        if !QuantiteDeLigne::compte_ses_jours(&r) {
            jours_dits(l);
        }
        let reste = l.dates.iter().flatten().any(|d| voulus.contains(&d.jour()));
        let au_mois = voulus.iter().any(|j| j.mois_civil() <= mois);
        if reste || !au_mois || QuantiteDeLigne::par_dates(&r, socle::compte::Compte::UN)?.is_some() {
            l.quantite = None;
        }
    }
    let avant: Vec<DateDeLigne> = l.dates.iter().flatten().chain(l.planning.iter().flatten()).cloned().collect();
    // Tous dans une seule cle : la ligne les range a leur mois (`LigneDonnee::ranger`).
    l.dates = Some(voulus.into_iter().map(|j| match avant.iter().find(|d| d.jour() == j) {
        Some(d) => d.clone(),
        None => DateDeLigne::Nue(j),
    }).collect());
    if let Some(p) = l.planning.as_mut() {
        p.clear();
    }
    Ok(())
}

impl GesteDeLigne {
    /// Les lignes de la carte `c` une fois ce geste fait, telles qu'elles se donnent (`LignePaie::donnee`) ; `neuve` :
    /// ce qu'une ligne neuve prend. Un rang que la carte n'a pas se refuse en le disant ; `qui` : le salarie qu'il nomme.
    fn faire(self, ctx: &droit::contexte::Contexte, mois: socle::mois::Mois, c: &Carte, neuve: &LignesNeuves, qui: &str) -> R<Vec<LigneDonnee>> {
        let regles = ctx.lu.regles()?;
        let mut lignes: Vec<Option<LigneDonnee>> = c.lignes.iter().flatten().map(|l| l.donnee(&regles.de(l.rubrique()))).collect();
        let rang = |r: crate::ligne::RangDeLigne, n: usize| -> R<usize> {
            match r.place_parmi(n) {
                Some(i) => Ok(i),
                None => Err(crate::stock::a_relire(mois, format_args!("{} : la carte n'a pas cette ligne", qui))),
            }
        };
        match self {
            GesteDeLigne::Ajouter { rubrique } => {
                let code = match rubrique {
                    Some(code) => Some(code),
                    None => crate::proposees::par_defaut_de_la_carte(ctx, c, &mois.premier_jour())?,
                };
                lignes.push(Some(match code {
                    Some(code) => neuve(c, &code)?,
                    None => LigneDonnee::default(),
                }));
            }
            GesteDeLigne::Retirer { ligne } => {
                lignes.remove(rang(ligne, lignes.len())?);
            }
            GesteDeLigne::Rubrique { ligne, rubrique } => {
                let i = rang(ligne, lignes.len())?;
                // La rubrique qu'elle a deja, choisie de nouveau, ne change rien.
                if lignes[i].as_ref().is_none_or(|l| l.rubrique.as_ref() != Some(&rubrique)) {
                    lignes[i] = Some(neuve(c, &rubrique)?);
                }
            }
            GesteDeLigne::Taux { ligne, taux } => {
                let i = rang(ligne, lignes.len())?;
                if let Some(l) = lignes[i].as_mut() {
                    l.taux = Some(taux);
                }
            }
            GesteDeLigne::Quantite { ligne, quantite } => {
                let i = rang(ligne, lignes.len())?;
                if let Some(l) = lignes[i].as_mut() {
                    // Vider la case, comme la page : ses jours disent chacun ce qu'ils portaient, et la quantite videe a la
                    // main reste vide (`LignePaie::jours_tenus`, une quantite tapee).
                    if quantite.is_none() && par_jour(ctx, mois, l, qui)? {
                        jours_dits(l);
                    }
                    l.quantite = Some(quantite);
                }
            }
            GesteDeLigne::Jours { ligne, jours } => {
                let i = rang(ligne, lignes.len())?;
                if let Some(l) = lignes[i].as_mut() {
                    poser_les_jours(ctx, mois, l, &jours, qui)?;
                }
            }
            GesteDeLigne::AjouterUnJour { ligne, jour } => {
                let i = rang(ligne, lignes.len())?;
                if let Some(l) = lignes[i].as_mut() {
                    let jours: Vec<Jour> = ses_jours(l).chain([jour]).collect();
                    poser_les_jours(ctx, mois, l, &jours, qui)?;
                }
            }
            GesteDeLigne::RetirerUnJour { ligne, jour } => {
                let i = rang(ligne, lignes.len())?;
                if let Some(l) = lignes[i].as_mut() {
                    let jours: Vec<Jour> = ses_jours(l).filter(|j| *j != jour).collect();
                    poser_les_jours(ctx, mois, l, &jours, qui)?;
                }
            }
            GesteDeLigne::Factures { ligne, jour, montant } => {
                let i = rang(ligne, lignes.len())?;
                for d in lignes[i].iter_mut().flat_map(|l| l.dates.iter_mut().flatten()).filter(|d| jour.is_none_or(|j| d.jour() == j)) {
                    *d = d.avec_la_facture(montant.map(|m| match d.facture() {
                        Some(tapee) => tapee,
                        None => m,
                    }));
                }
            }
            GesteDeLigne::Deplacer { ligne, vers } => {
                let x = lignes.remove(rang(ligne, lignes.len())?);
                lignes.insert(rang(vers, lignes.len() + 1)?, x);
            }
            GesteDeLigne::Poser { ligne, rang: r } => {
                let i = match r {
                    Some(r) => rang(r, lignes.len() + 1)?,
                    None => lignes.len(),
                };
                lignes.insert(i, Some(ligne));
            }
        }
        Ok(lignes.into_iter().flatten().collect())
    }
}
/// LES CHANGEMENTS D'UNE CASE, declares une fois : chaque case qui se saisit (ni ce que la vue deduit, ni ce qu'elle dit
/// de l'engagement ecrit), sa cle, son type (`null` : la case se vide) et son champ de la carte. Les lignes de paie
/// arrivent telles que l'appelant les donne (`L` : `LigneDonnee`), et se rangent a la porte (`Changement::ranger`) avant
/// d'etre posees (`LignePaie`).
macro_rules! changements {
    ( $( $(#[$va:meta])* $v:ident ( $t:ty ) = $cle:tt => $champ:ident ),* $(,)? ) => {
        /// UN CHANGEMENT D'UNE CASE DU BROUILLON : `{"case": "salarie", "valeur": "FULLER"}` ; `{"case": "nature",
        /// "valeur": "cdi"}` change sa nature, qui ne se vide jamais. Il s'ecrit comme il se lit (une route le rend
        /// quand elle rend la charge d'`enregistrer-saisie`, `Changement::qui_font`) : chaque valeur dans l'ecriture
        /// de sa case (`socle::ecriture::CaseEcrite` : une grandeur en nombre JSON).
        #[derive(Debug, Clone, PartialEq, Deserialize)]
        #[serde(tag = "case", content = "valeur", deny_unknown_fields)]
        pub enum Changement<L = LignePaie, N = IdSalarie, P = IdSpectacle, M = IdDeModele, G = AucunGeste> {
            #[serde(rename = "nature")]
            Nature(NatureDeContrat),
            #[serde(rename = "salarie")]
            Salarie(Option<N>),
            #[serde(rename = "spectacle")]
            Spectacle(Option<P>),
            #[serde(rename = "lignes")]
            Lignes(Option<Vec<L>>),
            /// Le modele que la carte choisit.
            #[serde(rename = "modele_contrat")]
            ModeleContrat(Option<M>),
            /// Un geste sur ses lignes (`GesteDeLigne`), que le moteur fait sur elles telles qu'elles sont.
            #[serde(rename = "ligne")]
            Ligne(G),
            $( $(#[$va])* #[serde(rename = $cle)] $v(Option<$t>), )*
        }

        impl<L: Serialize, N: Serialize, P: Serialize, M: Serialize, G: Serialize> Serialize for Changement<L, N, P, M, G> {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                use serde::ser::SerializeStruct;
                use socle::ecriture::CaseEcrite;
                let mut m = s.serialize_struct("Changement", 2)?;
                match self {
                    Changement::Nature(x) => {
                        m.serialize_field("case", "nature")?;
                        m.serialize_field("valeur", x)?;
                    }
                    Changement::Salarie(x) => {
                        m.serialize_field("case", "salarie")?;
                        m.serialize_field("valeur", x)?;
                    }
                    Changement::Spectacle(x) => {
                        m.serialize_field("case", "spectacle")?;
                        m.serialize_field("valeur", x)?;
                    }
                    Changement::Lignes(x) => {
                        m.serialize_field("case", "lignes")?;
                        m.serialize_field("valeur", x)?;
                    }
                    Changement::ModeleContrat(x) => {
                        m.serialize_field("case", "modele_contrat")?;
                        m.serialize_field("valeur", x)?;
                    }
                    Changement::Ligne(x) => {
                        m.serialize_field("case", "ligne")?;
                        m.serialize_field("valeur", x)?;
                    }
                    $( Changement::$v(x) => {
                        m.serialize_field("case", $cle)?;
                        m.serialize_field("valeur", &CaseEcrite(x))?;
                    } )*
                }
                m.end()
            }
        }

        impl<L, N, P, M, G> Changement<L, N, P, M, G> {
            /// La case qu'il change.
            pub fn champ(&self) -> Champ {
                match self {
                    Changement::Nature(_) => Champ::Nature,
                    Changement::Salarie(_) => Champ::Salarie,
                    Changement::Spectacle(_) => Champ::Spectacle,
                    Changement::Lignes(_) | Changement::Ligne(_) => Champ::Lignes,
                    Changement::ModeleContrat(_) => Champ::ModeleContrat,
                    $( Changement::$v(_) => Champ::$v, )*
                }
            }

            /// Le meme changement, quand il n'est pas un geste sur les lignes ; un geste, tel quel (`Err`).
            fn sans_geste<H>(self) -> Result<Changement<L, N, P, M, H>, G> {
                Ok(match self {
                    Changement::Nature(x) => Changement::Nature(x),
                    Changement::Salarie(x) => Changement::Salarie(x),
                    Changement::Spectacle(x) => Changement::Spectacle(x),
                    Changement::Lignes(x) => Changement::Lignes(x),
                    Changement::ModeleContrat(x) => Changement::ModeleContrat(x),
                    Changement::Ligne(g) => return Err(g),
                    $( Changement::$v(x) => Changement::$v(x), )*
                })
            }
        }

        impl Changement<LigneDonnee, String, String, String> {
            /// Ses lignes rangees (`ranger`, `ligne::ranger`), le salarie et le spectacle qu'il nomme retrouves
            /// (`salarie`, `spectacle`), l'id du modele qu'il choisit lu (un id mal forme s'y refuse par la phrase d'une
            /// charge, `IdDeModele::de_la_charge`) ; une autre case telle quelle.
            pub fn ranger(
                self,
                ranger: &dyn Fn(Vec<LigneDonnee>) -> R<Vec<LignePaie>>,
                salarie: &dyn Fn(&str) -> R<IdSalarie>,
                spectacle: &dyn Fn(&str) -> R<IdSpectacle>,
            ) -> R<Changement> {
                Ok(match self {
                    Changement::Nature(n) => Changement::Nature(n),
                    Changement::Salarie(x) => Changement::Salarie(x.map(|nom| salarie(&nom)).transpose()?),
                    Changement::Spectacle(x) => Changement::Spectacle(x.map(|nom| spectacle(&nom)).transpose()?),
                    Changement::Lignes(l) => Changement::Lignes(l.map(ranger).transpose()?),
                    Changement::ModeleContrat(x) => Changement::ModeleContrat(x.map(|id| IdDeModele::de_la_charge(&id)).transpose()?),
                    Changement::Ligne(aucun) => match aucun {},
                    $( Changement::$v(x) => Changement::$v(x), )*
                })
            }

            /// Le meme, dans une charge (qui peut porter des gestes de ligne, `Changements`).
            fn en_charge(self) -> Changement<LigneDonnee, String, String, String, GesteDeLigne> {
                match self.sans_geste() {
                    Ok(ch) => ch,
                    Err(aucun) => match aucun {},
                }
            }

            /// LES CHANGEMENTS QUI FONT LA CARTE `c` D'UNE CARTE NEUVE DE SA NATURE, tels qu'un appelant les donne : un
            /// par case remplie, sa nature exceptee (la carte neuve la porte) ; le salarie, le spectacle et le modele par
            /// leur cle, chaque ligne telle qu'elle se donne (`LignePaie::donnee` : une ligne que le moteur pose ne se
            /// donne pas, il la pose de nouveau).
            fn qui_font(c: &Carte, regles: &droit::catalogue::Regles) -> Vec<Self> {
                let mut out = Vec::new();
                if let Some(x) = &c.salarie {
                    out.push(Changement::Salarie(Some(x.clone().into())));
                }
                if let Some(x) = &c.spectacle {
                    out.push(Changement::Spectacle(Some(x.clone().into())));
                }
                if let Some(x) = &c.lignes {
                    out.push(Changement::Lignes(Some(x.iter().filter_map(|l| l.donnee(&regles.de(l.rubrique()))).collect())));
                }
                if let Some(x) = &c.modele_contrat {
                    out.push(Changement::ModeleContrat(Some(x.clone().into())));
                }
                $( if let Some(x) = &c.$champ {
                    out.push(Changement::$v(Some(x.clone())));
                } )*
                out
            }
        }

        impl Changement {
            /// Pose sur la carte `c` la valeur qu'il dit.
            fn poser(self, c: &mut Carte) {
                match self {
                    Changement::Nature(n) => c.nature = Some(n),
                    Changement::Salarie(x) => c.salarie = x,
                    Changement::Spectacle(x) => c.spectacle = x,
                    Changement::Lignes(x) => c.lignes = x,
                    Changement::ModeleContrat(x) => c.modele_contrat = x,
                    Changement::Ligne(aucun) => match aucun {},
                    $( Changement::$v(x) => c.$champ = x, )*
                }
            }
        }
    };
}

changements! {
    Debut(Jour) = "debut" => debut,
    Fin(Jour) = "fin" => fin,
    Numero(crate::numeros::NumeroContrat) = "numero" => numero,
    Etablissement(droit::fiche::Nic) = "etablissement" => etablissement,
    Metier(droit::emplois::CodeEmploi) = "metier" => metier,
    Niveau(droit::minima::CleDeGrille) = "niveau" => niveau,
    Lieu(String) = "lieu" => lieu,
    MotifRecours(MotifDeRecours) = "motif_recours" => motif_recours,
    AnneeDApprentissage(AnneeDApprentissage) = "annee_d_apprentissage" => annee_d_apprentissage,
    FinDApprentissage(Jour) = "fin_d_apprentissage" => fin_d_apprentissage,
    FinDeProfessionnalisation(Jour) = "fin_de_professionnalisation" => fin_de_professionnalisation,
    SuiteDuCdd(bool) = "suite_du_cdd" => suite_du_cdd,
    PrimeAnciennete(bool) = "prime_anciennete" => prime_anciennete,
    BacPro(bool) = "bac_pro" => bac_pro,
    DejaCeNiveau(bool) = "deja_ce_niveau" => deja_ce_niveau,
    DiplomePrepare(DiplomePrepare) = "diplome_prepare" => diplome_prepare,
    QuotiteContrat(Par<Heures, NombreDeMois>) = "quotite_contrat" => quotite_contrat,
    QuotiteReference(Par<Heures, NombreDeMois>) = "quotite_reference" => quotite_reference,
    ModaliteTempsTravail(ModaliteDuTempsDeTravail) = "modalite_temps_travail" => modalite_temps_travail,
    SalaireMensuel(Par<Montant, NombreDeMois>) ="salaire_mensuel" => salaire_mensuel,
    GratificationHoraire(Par<Montant, Heures>) = "gratification_horaire" => gratification_horaire,
    /// L'emploi entier, chacun de ses sous-champs dit ou non (`droit::emplois::EmploiEcrit`) ; un objet qui n'en dit
    /// aucun vide la case.
    #[serde(deserialize_with = "droit::emplois::EmploiEcrit::dit")]
    Emploi(droit::emplois::EmploiEcrit) = "emploi" => emploi,
    /// Le libelle de l'emploi qu'une carte rend avec lui (`Carte::emploi_affichage`) : une carte lue se renvoie telle
    /// quelle ; seule la validation l'ecrit (`Brouillon::changer` refuse de le changer).
    EmploiAffichage(String) = "emploi_affichage" => emploi_affichage,
    #[serde(deserialize_with = "socle::date::Duree::en_jours_opt")]
    PeriodeEssaiJours(Duree<EnJours>) ="periode_essai_jours" => periode_essai_jours,
    PersonneRemplacee(String) = "personne_remplacee" => personne_remplacee,
    RepartitionHoraire(String) = "repartition_horaire" => repartition_horaire,
    ClausesParticulieres(String) = "clauses_particulieres" => clauses_particulieres,
    CongesPris(Vec<CongePris>) = "conges_pris" => conges_pris,
    Primes(Vec<Prime>) = "primes" => primes,
    DatePaiement(Jour) = "date_paiement" => date_paiement,
    Jours(Jours) = "jours" => jours,
    HeuresDePresence(Heures) = "heures_de_presence" => heures_de_presence,
    HeuresSupplementaires(HeuresSupplementaires) = "heures_supplementaires" => heures_supplementaires,
    HeuresSupplementairesA50(HeuresSupplementaires) = "heures_supplementaires_a_50" => heures_supplementaires_a_50,
    HeuresComplementaires(HeuresComplementaires) ="heures_complementaires" => heures_complementaires,
    HeuresEnPlusAvant(Heures) = "heures_en_plus_avant" => heures_en_plus_avant,
    HeuresEnPlusAvantA50(HeuresSupplementaires) = "heures_en_plus_avant_a_50" => heures_en_plus_avant_a_50,
    CoutVise(Montant) = "cout_vise" => cout_vise,
    SalairePerdu(Montant) = "salaire_perdu" => salaire_perdu,
    IndemniteLicenciement(Montant) = "indemnite_licenciement" => indemnite_licenciement,
    FauteGrave(bool) = "faute_grave" => faute_grave,
    MotifRupture(MotifDeRupture) = "motif_rupture" => motif_rupture,
    NotificationRupture(Jour) = "notification_rupture" => notification_rupture,
    EngagementLicenciement(Jour) = "engagement_licenciement" => engagement_licenciement,
    SignatureConvention(Jour) = "signature_convention" => signature_convention,
    Preavis(Preavis) = "preavis" => preavis,
    Transaction(droit::preavis::TransactionEnCours) = "transaction" => transaction,
    DernierJourPaye(Jour) = "dernier_jour_paye" => dernier_jour_paye,
    EnDroitALaRetraite(bool) = "en_droit_a_la_retraite" => en_droit_a_la_retraite,
    PreavisNonEffectue(bool) = "preavis_non_effectue" => preavis_non_effectue,
    PreavisMois(NombreDeMois) = "preavis_mois" => preavis_mois,
    PrecariteDue(bool) = "precarite_due" => precarite_due,
    PrecaritePourquoi(String) = "precarite_pourquoi" => precarite_pourquoi,
    SalaireReconstitue(Par<Montant, NombreDeMois>) = "salaire_reconstitue" => salaire_reconstitue,
    CongeParentalPartiel(Jour) = "conge_parental_partiel" => conge_parental_partiel,
}

/// LES CHANGEMENTS D'UN APPEL (`changements` de la route `enregistrer-saisie`), appliques dans
/// l'ordre, tout ou rien. La page en envoie ce qui a change depuis sa derniere ecriture (une case, le plus souvent) ; un
/// appelant en ligne de commande, toutes les cases d'une carte d'un coup. Aucun : la carte s'enregistre telle qu'elle est
/// (Leandre, 16/11 : « on peut appuyer sur enregistrer comme on veut »).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Changements(Vec<Changement<LigneDonnee, String, String, String, GesteDeLigne>>);

/// LES METIERS DE LA COMPAGNIE, ceux qu'une carte choisit (Configuration › Métiers) : lus la premiere fois qu'une carte en
/// choisit un autre que le sien (`Changements::appliquer`), et une fois seulement.
pub struct MetiersDeLaCompagnie<'a> {
    lire: Box<dyn Fn() -> R<Vec<droit::emplois::CodeEmploi>> + 'a>,
    lus: std::sync::OnceLock<Vec<droit::emplois::CodeEmploi>>,
}

impl<'a> MetiersDeLaCompagnie<'a> {
    /// Ceux que `lire` rend.
    pub fn par(lire: impl Fn() -> R<Vec<droit::emplois::CodeEmploi>> + 'a) -> Self {
        MetiersDeLaCompagnie { lire: Box::new(lire), lus: std::sync::OnceLock::new() }
    }

    /// `m` est-il un metier de la compagnie ?
    pub fn contient(&self, m: &droit::emplois::CodeEmploi) -> R<bool> {
        if let Some(l) = self.lus.get() {
            return Ok(l.contains(m));
        }
        let l = (self.lire)()?;
        Ok(self.lus.get_or_init(|| l).contains(m))
    }
}

impl Changements {
    /// Ceux-ci, dans l'ordre (une route qui rend le geste qui les ecrit).
    pub fn de(changements: Vec<Changement<LigneDonnee, String, String, String, GesteDeLigne>>) -> Changements {
        Changements(changements)
    }

    /// Aucun changement : une carte telle qu'elle s'ouvre, avant qu'une case change.
    pub fn aucun() -> Changements {
        Changements(Vec::new())
    }

    /// LES JOURS DONT CES CHANGEMENTS DISENT LES HEURES, du mois ou a venir, dans celles de leurs lignes qui disent leurs
    /// heures (`ligne::FormeSaisie::UnitesEtHeures`, sa rubrique lue au catalogue de la compagnie, `catalogues`, au jour
    /// de la ligne sur une carte de `mois`, comme `ligne::ranger`) : une autre ligne (un cachet) ne lit pas les heures
    /// d'un jour. Celles d'un jour d'un mois suivant celui ou la carte vit ne s'ecrivent pas
    /// (`ligne::UnitesEtHeures::tenue`) : la reponse qui ecrit la carte le dit (`ligne::heures_qui_ne_s_ecrivent_pas`).
    /// Une ligne qui ne dit pas sa rubrique n'en dit aucune : `appliquer` la refuse.
    pub fn jours_aux_heures(&self, catalogues: &droit::catalogue::Catalogues, mois: socle::mois::Mois) -> R<Vec<Jour>> {
        let lignes = self
            .0
            .iter()
            .filter_map(|ch| match ch {
                Changement::Lignes(Some(l)) => Some(l),
                _ => None,
            })
            .flatten();
        let mut jours = Vec::new();
        for l in lignes {
            let dits: Vec<Jour> = l.dates.iter().flatten().chain(l.planning.iter().flatten()).filter(|d| d.heures().is_some()).map(crate::DateDeLigne::jour).collect();
            let Some(code) = l.rubrique.as_ref().filter(|_| !dits.is_empty()) else { continue };
            let r = catalogues.rubrique_a_saisir(code, &l.jour(mois))?;
            if crate::ligne::FormeSaisie::de(&r)? == Some(crate::ligne::FormeSaisie::UnitesEtHeures) {
                jours.extend(dits);
            }
        }
        Ok(jours)
    }

    /// LA LIGNE D'UNE CARTE NEUVE : une ligne de la rubrique `rubrique`, ses autres cles vides (Leandre, 30/11/2026 :
    /// « on n'ouvre jamais une carte si c'est pas pour ouvrir une ligne »). La carte neuve s'ouvre avec elle, comme si
    /// l'on avait demande « + une ligne ».
    pub fn d_une_ligne(rubrique: &droit::catalogue::Rubrique) -> R<Changements> {
        Ok(Changements(vec![Changement::Lignes(Some(vec![LigneDonnee::neuve(rubrique)?]))]))
    }

    /// CHAQUE CHANGEMENT APPLIQUE AU BROUILLON `b` d'une carte de `mois`, dans l'ordre (`Brouillon::changer`), tout ou
    /// rien : ses lignes se rangent d'abord, chacune lue au catalogue de la compagnie (`racine`, `ligne::ranger`) ; le
    /// premier refus (il nomme sa case, ou sa ligne) laisse `b` tel qu'il etait. `qui` : le salarie que le refus nomme,
    /// tel que le brouillon le dit au moment du changement.
    ///
    /// UNE CASE QUE LE MOTIF N'A PAS N'EXISTE PAS, et c'est ici, le seul endroit ou une carte change, qu'elle se vide :
    /// chaque fait de la fin que le motif de rupture n'appelle pas (`droit::permanents::faits_de_rupture` ; sans motif dit,
    /// ceux du motif par defaut de la nature) s'en va. Il ne reste pas ecrit sans se voir, et rien ne le controle (une date
    /// de notification posee sous un 034, puis le motif devient 031 : elle s'en va).
    ///
    /// UN METIER SE CHOISIT DANS CEUX DE LA COMPAGNIE (`metiers` : ceux de Configuration › Métiers, la liste que la route
    /// etat rend) : un autre se refuse en disant d'aller l'y ajouter ; celui que la carte porte deja ne se refuse pas,
    /// meme retire depuis de la liste (enregistrer sans rien changer n'est jamais une faute). UN NIVEAU DIT SE CHOISIT DANS CEUX DE SON METIER
    /// (`niveau_parmi_les_choix`) : quand il se dit, et quand ce dont ses choix dependent change sur une carte qui en dit
    /// un (le metier, le salarie, le spectacle, la nature) ; son metier lu tel que l'engagement l'a choisi (la cle portee
    /// du brouillon, `saisie::Carte::metier_cree`).
    ///
    /// SES JOURS SE RANGENT AU MOIS OU LA CARTE VIT (`ligne::ranger_a_leur_mois`), du debut qu'elle dira une fois changee :
    /// une carte dont tous les jours passent dans un mois suivant y passe, et ces jours y sont ses jours joues. Une carte
    /// ecrite que ses jours font vivre dans un autre mois que celui de l'ecran, sans changement de ses lignes, les y range
    /// aussi, telles qu'elles sont ecrites (`LignePaie::donnee`).
    ///
    /// `ecrit` : l'engagement dont `b` est la carte de `mois` (`None` : une carte neuve) ; ce qu'il ecrit des autres mois
    /// juge sa rupture (`la_fin_que_le_motif_ecrit`, `stock::refuser_une_rupture_avant_des_jours_joues`).
    #[allow(clippy::too_many_arguments)]
    pub fn appliquer(
        self,
        ctx: &droit::contexte::Contexte,
        mois: socle::mois::Mois,
        ecrit: Option<&crate::stock::Objet>,
        b: &mut Brouillon,
        metiers: &MetiersDeLaCompagnie,
        neuve: &LignesNeuves,
        qui: impl Fn(&Brouillon) -> String,
    ) -> R<()> {
        let avant = b.en_carte();
        let debut = self.debut_une_fois_changee(&avant);
        let mut changements = self.0;
        let stock = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
        if !changements.iter().any(|ch| matches!(ch, Changement::Lignes(_) | Changement::Ligne(_))) && stock.mois_des_jours(mois, debut, avant.lignes()) != mois {
            if let Some(l) = &avant.lignes {
                let regles = ctx.lu.regles()?;
                changements.push(Changement::Lignes(Some(l.iter().filter_map(|x| x.donnee(&regles.de(x.rubrique()))).collect())));
            }
        }
        let ranger = |l: Vec<LigneDonnee>, q: &str| ctx.lu.catalogues().and_then(|c| crate::ligne::ranger_a_leur_mois(c, &stock, mois, debut, l, q));
        Changements(changements).appliquer_par(ctx, mois, ecrit, b, metiers, neuve, qui, &ranger)
    }

    /// LE DEBUT QUE LA CARTE `avant` DIRA UNE FOIS CHANGEE : le dernier que ces changements disent, sinon celui qu'elle a.
    fn debut_une_fois_changee(&self, avant: &Carte) -> Option<socle::date::Jour> {
        match self.0.iter().rev().find_map(|ch| match ch {
            Changement::Debut(x) => Some(*x),
            _ => None,
        }) {
            Some(dit) => dit,
            None => avant.debut,
        }
    }

    /// `appliquer`, ses lignes rangees par `ranger` (les lignes donnees, le salarie que le refus nomme).
    #[allow(clippy::too_many_arguments)]
    fn appliquer_par(
        self,
        ctx: &droit::contexte::Contexte,
        mois: socle::mois::Mois,
        ecrit: Option<&crate::stock::Objet>,
        b: &mut Brouillon,
        metiers: &MetiersDeLaCompagnie,
        neuve: &LignesNeuves,
        qui: impl Fn(&Brouillon) -> String,
        ranger: &dyn Fn(Vec<LigneDonnee>, &str) -> R<Vec<LignePaie>>,
    ) -> R<()> {
        let mut essai = b.clone();
        let avant = b.en_carte();
        let nature_avant = b.nature();
        let niveau_envoye = self.0.iter().any(|ch| matches!(ch, Changement::Niveau(Some(_))));
        let fin_envoyee = self.0.iter().any(|ch| matches!(ch, Changement::Fin(_)));
        let cout_envoye = self.0.iter().any(|ch| matches!(ch, Changement::CoutVise(_)));
        let numero_envoye = self.0.iter().any(|ch| matches!(ch, Changement::Numero(Some(_))));
        for ch in self.0 {
            let q = qui(&essai);
            // Un geste sur les lignes se fait sur elles telles que les changements d'avant les ont laissees.
            let ch = match ch.sans_geste() {
                Ok(ch) => ch,
                Err(g) => Changement::Lignes(Some(g.faire(ctx, mois, &essai.en_carte(), neuve, &q)?)),
            };
            if let Changement::Metier(Some(m)) = &ch {
                if avant.metier.as_ref() != Some(m) && !metiers.contient(m)? {
                    return Err(droit::fiche::CaseARemplir::page(droit::page::PageDeLaConfiguration::Metiers).refus(
                        socle::echec::Classe::Refuse,
                        socle::mots!("{} : le métier {} n'est pas dans les métiers de la compagnie : ajoutez-le d'abord. Rien n'est écrit.", q, m),
                    ));
                }
            }
            let ch = ch.ranger(&|l| ranger(l, &q),&|nom| salarie_nomme(ctx, nom), &|nom| Ok(ctx.spectacle(nom)?.cle))?;
            essai.changer(ch, &q)?;
        }
        let mut carte = essai.en_carte();
        // LE COUT VISE NE VAUT QUE POUR LA PAIE QUI L'ATTEINT : tout ce qui la change l'efface, un salaire, une prime, un metier.
        // Seul ce qui ne va que dans le contrat ecrit le laisse.
        let meme_paie = Carte {
            cout_vise: carte.cout_vise,
            numero: carte.numero.clone(),
            motif_recours: carte.motif_recours,
            periode_essai_jours: carte.periode_essai_jours,
            personne_remplacee: carte.personne_remplacee.clone(),
            repartition_horaire: carte.repartition_horaire.clone(),
            clauses_particulieres: carte.clauses_particulieres.clone(),
            ..avant.clone()
        } == carte;
        if carte.cout_vise.is_some() && !cout_envoye && !meme_paie {
            essai.changer(Changement::CoutVise(None), &qui(&essai))?;
            carte.cout_vise = None;
        }
        // UN NUMERO DIT QUI EST DEJA CELUI D'UN AUTRE CONTRAT se refuse ici (`numeros::porteur`) : la validation ne le
        // remplacerait pas en silence (regle 4). Renvoyer celui que la carte porte ne dit rien.
        if let Some(n) = carte.numero.as_ref().filter(|n| numero_envoye && avant.numero.as_ref() != Some(*n)) {
            if let Some(autre) = crate::numeros::porteur(ctx, ecrit.map(|o| o.place), &carte, n)? {
                return Err(crate::numeros::deja_pris(ctx, &qui(&essai), n, &autre));
            }
        }
        // Un niveau dit a l'instant : envoye, et autre que celui de la carte avant (renvoyer le meme ne dit rien).
        let niveau_dit = niveau_envoye && carte.niveau != avant.niveau;
        // Ce dont ses choix dependent : le metier de la carte, sinon celui de la fiche de son salarie, la convention du
        // contrat (son spectacle), la nature.
        let choix_changes = carte.metier != avant.metier || carte.salarie != avant.salarie || carte.spectacle != avant.spectacle || essai.nature() != nature_avant;
        if niveau_dit || (carte.niveau.is_some() && choix_changes) {
            // Un niveau que la carte, changee, n'ouvre plus n'a plus de case : il s'efface, comme les faits que le motif
            // n'appelle pas ; un niveau dit a l'instant se refuse.
            if !niveau_parmi_les_choix(ctx, mois, essai.nature(), &carte, &qui(&essai), niveau_dit)? {
                carte.niveau = None;
                essai = Brouillon::de_la_carte(&carte, &qui(&essai))?;
            }
        }
        sans_les_faits_que_le_motif_n_a_pas(&mut essai, &qui)?;
        la_fin_que_le_motif_ecrit(&mut essai, &avant, fin_envoyee, mois, ecrit, &qui)?;
        la_rupture_se_dit_le_mois_de_sa_fin(&essai, &avant, mois, &qui)?;
        if let Some(o) = ecrit {
            crate::stock::refuser_une_rupture_avant_des_jours_joues(ctx, o, mois, &essai.en_carte())?;
        }
        sans_le_planning_d_apres_la_rupture(&mut essai, &avant, &qui)?;
        *b = essai;
        Ok(())
    }
}

/// LA FIN D'UNE RUPTURE AVANT TERME S'ECRIT AVEC SON MOTIF, pour un contrat aux cachets ou a l'heure (un contrat paye au
/// mois dit sa fin dans sa case) : quand ce changement dit un motif de rupture a une carte qui n'en disait pas (`avant` :
/// la carte avant lui) et qui ne dit pas de fin, la fin vaut le dernier jour joue (`saisie::Carte::fin_de_la_rupture`,
/// Leandre, 01/12/2026) ; une fin envoyee dans le meme changement (`fin_envoyee`) l'emporte, et changer le motif d'une
/// rupture deja dite n'ecrit pas de fin. C'est le seul endroit ou elle s'ecrit d'elle-meme : la route montre cette fin
/// dans sa case avant qu'un motif soit dit (`prerempli`), et rien d'autre ne l'ecrit.
///
/// RETIRER LE MOTIF RETIRE LA FIN QU'IL PORTAIT, comme les faits que le motif n'a pas
/// (`sans_les_faits_que_le_motif_n_a_pas`) : sa case est dans le bloc de la rupture, qui se ferme ; rien ne reste ecrit
/// sans se voir. Une fin envoyee dans le meme changement reste. Le planning que la rupture a retire
/// (`sans_le_planning_d_apres_la_rupture`) ne revient pas.
///
/// UN MOTIF DIT SUR UNE CARTE SANS JOUR JOUE, sans fin, se refuse : la rupture se dit le mois du dernier jour joue
/// (`la_rupture_se_dit_le_mois_de_sa_fin`) ; le refus nomme ce mois, celui de l'engagement `ecrit`
/// (`stock::Objet::dernier_jour_joue`), et rien n'est ecrit.
fn la_fin_que_le_motif_ecrit(
    b: &mut Brouillon,
    avant: &Carte,
    fin_envoyee: bool,
    mois: socle::mois::Mois,
    ecrit: Option<&crate::stock::Objet>,
    qui: &impl Fn(&Brouillon) -> String,
) -> R<()> {
    let nat = b.nature().proprietes()?;
    if nat.duree_indeterminee || nat.mensuelle() || fin_envoyee {
        return Ok(());
    }
    let mut c = b.en_carte();
    if avant.motif_rupture.is_some() && c.motif_rupture.is_none() && c.fin.is_some() {
        c.fin = None;
        *b = Brouillon::de_la_carte(&c, &qui(b))?;
        return Ok(());
    }
    if c.motif_rupture.is_none() || avant.motif_rupture.is_some() || c.fin.is_some() {
        return Ok(());
    }
    let Some(fin) = c.fin_de_la_rupture() else {
        use socle::mois::Graphie;
        return Err(match ecrit.and_then(crate::stock::Objet::dernier_jour_joue) {
            Some(dernier) => socle::refus!(
                "{} : aucun jour joué en {} : dire la rupture sur la carte {}, le mois de son dernier jour joué (le {}). Rien n'est écrit.",
                qui(b),
                mois.libelle(Graphie::Accentuee),
                socle::texte::de(&dernier.mois_civil().libelle(Graphie::Accentuee)),
                dernier.jj_mm_aaaa()
            ),
            None => socle::refus!("{} : aucun jour joué : cocher d'abord ses jours joués. Rien n'est écrit.", qui(b)),
        });
    };
    c.fin = Some(fin);
    *b = Brouillon::de_la_carte(&c, &qui(b))?;
    Ok(())
}

/// LA RUPTURE D'UN CONTRAT AUX CACHETS OU A L'HEURE SE DIT LE MOIS DE SA FIN : son motif est un fait du mois de la carte
/// (`saisie::Groupe::Fin`), et le bloc S21.G00.62 s'ecrit le mois ou le contrat se termine, et lui seul (fiche
/// net-entreprises n° 3344, `fin_de_contrat` de `contrats-base.json`) : les deux sont du meme mois. Une fin de rupture
/// que ce changement ecrit (la fin ou le motif changent, `avant` : la carte avant lui) apres le mois `mois` de la carte se
/// refuse en la nommant, et rien n'est ecrit. Les jours joues d'un autre mois apres elle se refusent juste apres, sur
/// l'engagement ecrit (`stock::refuser_une_rupture_avant_des_jours_joues`).
fn la_rupture_se_dit_le_mois_de_sa_fin(b: &Brouillon, avant: &Carte, mois: socle::mois::Mois, qui: &impl Fn(&Brouillon) -> String) -> R<()> {
    let nat = b.nature().proprietes()?;
    if nat.duree_indeterminee || nat.mensuelle() {
        return Ok(());
    }
    let c = b.en_carte();
    let (Some(_), Some(fin)) = (c.motif_rupture, c.fin) else { return Ok(()) };
    if (c.fin == avant.fin && c.motif_rupture == avant.motif_rupture) || fin <= mois.dernier_jour() {
        return Ok(());
    }
    use socle::mois::Graphie;
    Err(socle::refus!(
        "{} : la fin au {} tombe en {} : choisir une fin en {} au plus tard, ou dire la rupture sur la carte {}. Rien n'est écrit.",
        qui(b),
        fin.jj_mm_aaaa(),
        fin.mois_civil().libelle(Graphie::Accentuee),
        mois.libelle(Graphie::Accentuee),
        socle::texte::de(&fin.mois_civil().libelle(Graphie::Accentuee))
    ))
}

/// UNE RUPTURE AVANT TERME ARRETE LE CONTRAT : les jours au planning apres la fin qu'elle ecrit ne sont plus du contrat,
/// et quittent ses lignes dans la meme ecriture (une ligne qui n'avait que ceux-la s'en va). Vaut quand la carte dit un
/// motif de rupture et une fin, et que ce changement ecrit l'un ou l'autre (`avant` : la carte avant lui) ; une fin tapee
/// sans motif garde le planning, et l'engagement refuse un planning qui depasse sa fin. Les jours joues ne bougent
/// jamais : une fin avant un jour joue se refuse en le nommant (`Engagement::nouveau`).
fn sans_le_planning_d_apres_la_rupture(b: &mut Brouillon, avant: &Carte, qui: &impl Fn(&Brouillon) -> String) -> R<()> {
    let mut c = b.en_carte();
    let (Some(_), Some(fin)) = (c.motif_rupture, c.fin) else { return Ok(()) };
    if c.fin == avant.fin && c.motif_rupture == avant.motif_rupture {
        return Ok(());
    }
    let Some(lignes) = &c.lignes else { return Ok(()) };
    let mut gardees = Vec::with_capacity(lignes.len());
    let mut coupe = false;
    for l in lignes {
        let planning: Vec<crate::DateDeLigne> = l.planning().iter().filter(|j| j.jour() <= fin).cloned().collect();
        if planning.len() == l.planning().len() {
            gardees.push(l.clone());
            continue;
        }
        coupe = true;
        if !(l.dates().is_empty() && planning.is_empty()) {
            gardees.push(l.avec_les_jours(l.dates().to_vec(), planning));
        }
    }
    if coupe {
        c.lignes = Some(gardees);
        *b = Brouillon::de_la_carte(&c, &qui(b))?;
    }
    Ok(())
}

/// LE NIVEAU QUE LA CARTE `c` DU MOIS `mois` DIT EST UN DE SES CHOIX : ceux que la carte rendue offre
/// (`minima::niveaux_a_dire`), pour son metier, sinon celui de la fiche de son salarie, comme la carte rendue le lit. Un
/// autre se refuse en nommant la case et ses choix ; `qui` : le salarie que le refus nomme, `nature` : celle de la carte.
/// `false` : la carte n'ouvre plus la case (aucun choix) et le niveau n'est pas `dit` a l'instant ; il est a effacer.
fn niveau_parmi_les_choix(ctx: &droit::contexte::Contexte, mois: socle::mois::Mois, nature: NatureDeContrat, c: &Carte, qui: &str, dit: bool) -> R<bool> {
    let Some(niveau) = &c.niveau else { return Ok(true) };
    let salarie = c.salarie.as_ref().map(|s| ctx.fiche_de(s)).transpose()?;
    // Le metier de la carte tel que l'engagement l'a choisi (`Carte::metier_lu`), sinon celui que nomme le code declare
    // de la fiche.
    let metier = match (c.metier_lu(&ctx.lu)?, &salarie) {
        (Some(m), _) => Some(m),
        (None, Some(s)) => match droit::fiche::Lue::dite(&s.champs.code_emploi_ft) {
            Some(code) => droit::emplois::CodeEmploi::du_code_declare(code)?.map(|m| m.metier(&ctx.lu)).transpose()?,
            None => None,
        },
        (None, None) => None,
    };
    let choix = match &metier {
        Some(m) => {
            let spectacle = c.spectacle.as_ref().map(|s| crate::fiche_du_spectacle(ctx, s)).transpose()?;
            crate::minima::niveaux_a_dire(ctx, m, nature, mois, salarie.as_ref().map(|s| (spectacle.as_ref(), &s.champs)))?
        }
        None => Vec::new(),
    };
    if choix.iter().any(|(n, _)| n == niveau) {
        return Ok(true);
    }
    if choix.is_empty() && !dit {
        return Ok(false);
    }
    let case = guillemets(&[libelle(Champ::Niveau)]);
    if choix.is_empty() {
        return Err(socle::refus!("{} : {} ne se dit pas pour le métier de cette carte ; videz-la. Rien n'est écrit.", qui, case));
    }
    let noms: Vec<&str> = choix.iter().map(|(_, nom)| nom.as_str()).collect();
    Err(socle::refus!("{} : {} se choisit parmi {}. Rien n'est écrit.", qui, case, noms.join(", ")))
}

/// Le brouillon `b`, sans les faits de la fin que son motif n'appelle pas (`Changements::appliquer`). `qui` : le salarie
/// que le refus nomme.
fn sans_les_faits_que_le_motif_n_a_pas(b: &mut Brouillon, qui: &impl Fn(&Brouillon) -> String) -> R<()> {
    let nat = b.nature().proprietes()?;
    let mut c = b.en_carte();
    let faits = droit::permanents::faits_de_rupture(&nat, c.motif_rupture)?;
    let garde = |f: D| faits.contains(&f);
    let mut vide = false;
    if !garde(D::NotificationRupture) {
        vide |= c.notification_rupture.take().is_some();
    }
    if !garde(D::EngagementLicenciement) {
        vide |= c.engagement_licenciement.take().is_some();
    }
    if !garde(D::SignatureConvention) {
        vide |= c.signature_convention.take().is_some();
    }
    if !garde(D::Transaction) {
        vide |= c.transaction.take().is_some();
    }
    if !garde(D::EnDroitALaRetraite) {
        vide |= c.en_droit_a_la_retraite.take().is_some();
    }
    // La duree du preavis non effectue, et le pourquoi de l'indemnite ecartee, suivent leur case (la carte les ouvre
    // avec elle).
    if !garde(D::PreavisNonEffectue) {
        vide |= c.preavis_non_effectue.take().is_some();
        vide |= c.preavis_mois.take().is_some();
    }
    if !garde(D::PrecariteDue) {
        vide |= c.precarite_due.take().is_some();
        vide |= c.precarite_pourquoi.take().is_some();
    }
    if !garde(D::SalaireReconstitue) {
        vide |= c.salaire_reconstitue.take().is_some();
    }
    if !garde(D::CongeParentalPartiel) {
        vide |= c.conge_parental_partiel.take().is_some();
    }
    if vide {
        *b = Brouillon::de_la_carte(&c, &qui(b))?;
    }
    Ok(())
}

/// LE SALARIE QU'UN NOM TAPE DESIGNE, retrouve une fois a la porte (`Contexte::cle_du_salarie`) : la carte ne porte
/// que sa cle. Un nom vide ne designe personne ; aucun salarie, ou plusieurs, se refuse en disant quoi corriger.
pub fn salarie_nomme(ctx: &droit::contexte::Contexte, nom: &str) -> R<IdSalarie> {
    if nom.trim().is_empty() {
        return Err(socle::refus!("Le nom du salarié est vide : écrire son nom, ou vider la case. Rien n'est écrit."));
    }
    ctx.cle_du_salarie(&droit::contexte::SalarieDesigne::lire(nom)?)
}

/// Le debut du refus d'une carte a qui il manque des cases (`crate::SAISIE_INCOMPLETE`).
pub const A_REMPLIR: &str = " : à remplir sur sa carte avant de valider : ";

/// Une case obligatoire est remplie : dite, et un texte n'y est pas vide.
fn remplie(c: &Carte, x: Champ) -> bool {
    match c.valeur_du(x) {
        Some(Valeur::Texte(t)) => !t.trim().is_empty(),
        _ => c.dit(x),
    }
}

/// « a », « b » et « c ».
fn guillemets(noms: &[&str]) -> String {
    let g: Vec<String> = noms.iter().map(|n| format!("« {} »", n)).collect();
    match g.as_slice() {
        [] => String::new(),
        [seul] => seul.clone(),
        [reste @ .., dernier] => format!("{} et {}", reste.join(", "), dernier),
    }
}

/// Le libelle de la case de la carte dont la cle est `cle` (`Champ::nom`) ; aucun pour une cle qui n'en est pas une.
pub fn libelle_de_la_case(cle: &str) -> Option<&'static str> {
    Champ::TOUS.iter().find(|c| c.nom() == cle).map(|c| libelle(*c))
}

/// LA CASE `c` DE LA CARTE EST VIDE, ET CE QUI LA LIT L'EXIGE : le refus la nomme comme l'ecran l'ecrit. La seule fabrique
/// d'un manque de carte qui n'a pas de phrase a lui.
#[track_caller]
pub fn manque(c: Champ) -> socle::echec::Echec {
    socle::echec::erreur(socle::echec::Classe::Manque, socle::mots!("Il manque « {} » à la carte de l'engagement.", libelle(c)))
}

/// LE LIBELLE D'UNE CASE DE LA CARTE, tel que l'ecran l'ecrit.
pub fn libelle(c: Champ) -> &'static str {
    match c {
        Champ::Salarie => "Salarié",
        Champ::Spectacle => "Spectacle",
        Champ::Nature => "Nature",
        Champ::Debut => "Début",
        Champ::Fin => "Fin",
        Champ::Numero => "Numéro du contrat",
        Champ::Etablissement => "Établissement",
        Champ::Metier => "Métier",
        Champ::Niveau => "Niveau dans la grille",
        Champ::Lieu => "Lieu",
        Champ::MotifRecours => "Motif du CDD",
        Champ::AnneeDApprentissage => "Année d'apprentissage au début",
        Champ::DiplomePrepare => "Diplôme préparé",
        Champ::FinDApprentissage => "Fin de la période d'apprentissage",
        Champ::FinDeProfessionnalisation => "Fin de la professionnalisation",
        Champ::SuiteDuCdd => "Suite du CDD",
        Champ::PrimeAnciennete => "Prime d'ancienneté",
        Champ::BacPro => "A déjà un bac pro, ou plus",
        Champ::DejaCeNiveau => "A déjà un diplôme de ce niveau",
        Champ::QuotiteContrat => "Heures par mois",
        Champ::QuotiteReference => "Heures d'un temps plein, par mois",
        Champ::ModaliteTempsTravail => "Temps de travail",
        Champ::SalaireMensuel => "Salaire mensuel brut",
        Champ::GratificationHoraire => "Gratification par heure",
        Champ::HeuresDePresence => "Heures de présence ce mois",
        Champ::Emploi => "Emploi",
        Champ::PcsEse => "PCS-ESE",
        Champ::CodeEmploiFt => "Code emploi France Travail",
        Champ::Statut => "Statut",
        Champ::StatutConventionnel => "Statut conventionnel",
        Champ::StatutCategorielRc => "Statut catégoriel",
        Champ::EmploiAffichage => "Libellé du métier",
        Champ::PeriodeEssaiJours => "Période d'essai",
        Champ::PersonneRemplacee => "Personne remplacée",
        Champ::RepartitionHoraire => "Répartition des horaires",
        Champ::ClausesParticulieres => "Clauses particulières",
        Champ::ModeleContrat => "Modèle de contrat",
        Champ::Lignes => "Lignes de paie",
        Champ::CongesPris => "Congés pris",
        Champ::Primes => "Primes",
        Champ::DatePaiement => "Date de paiement",
        Champ::Jours => "Jours travaillés ce mois",
        Champ::HeuresSupplementaires => "Heures supplémentaires",
        Champ::HeuresSupplementairesA50 => "Dont à 50 %",
        Champ::HeuresComplementaires => "Heures complémentaires",
        Champ::HeuresEnPlusAvant => "Heures en plus d'avant le changement",
        Champ::HeuresEnPlusAvantA50 => "Dont à 50 %",
        Champ::CoutVise => "Coût employeur visé",
        Champ::SalairePerdu => "Salaire perdu pendant l'arrêt",
        Champ::IndemniteLicenciement => "Indemnité de rupture",
        Champ::FauteGrave => "Faute grave",
        Champ::MotifRupture => "Motif de la fin",
        Champ::NotificationRupture => "Notifiée le",
        Champ::EngagementLicenciement => "Procédure engagée le",
        Champ::SignatureConvention => "Convention signée le",
        Champ::Preavis => "Préavis",
        Champ::Transaction => "Transaction",
        Champ::DernierJourPaye => "Dernier jour payé",
        Champ::EnDroitALaRetraite => "En droit à la retraite",
        Champ::PreavisNonEffectue => "Préavis non effectué",
        Champ::PreavisMois => "Mois de préavis",
        Champ::PrecariteDue => "Indemnité de fin de contrat",
        Champ::PrecaritePourquoi => "Pourquoi elle n'est pas due",
        Champ::SalaireReconstitue => "Salaire reconstitué",
        Champ::CongeParentalPartiel => "Congé parental partiel depuis",
        Champ::JoursContrat => "Jours du contrat",
        Champ::DateModification => "Date de la modification",
        Champ::Avant => "Termes d'avant",
        Champ::Valide => "Validé",
        Champ::Importe => "Importé",
    }
}
