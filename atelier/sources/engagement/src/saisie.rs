//! LA CARTE D'UN ENGAGEMENT : ce que la personne tape pour un mois, et ce que l'engagement dit de ce mois (sa vue,
//! `stock::Objet::vue`). Une seule forme, declaree ici : la charge d'une route qui ecrit ou calcule une carte, la vue que
//! l'ecran ouvre et que le calcul lit, chacune lue par `socle::forme` ; une cle inconnue refuse en se nommant.
//!
//! Chaque champ appartient a un groupe (`Groupe`) : ce que tous les mois de l'engagement partagent, ses termes, les faits
//! d'un mois, sa fin, ce que la vue deduit, ce que la vue dit de lui. Le stock compose et ecrit les cartes par leurs
//! groupes et par leurs champs (`Champ`), jamais par le nom d'une cle.

use serde::{Deserialize, Serialize};
use socle::date::{Jour, PeriodeOuverte};
use socle::echec::R;
use socle::grandeurs::{Cachets, Heures, HeuresComplementaires, HeuresSupplementaires, Jours, Montant, NombreDeMois, Par};

use crate::ligne::{DateDeLigne, LignePaie};

/// LES GROUPES DES CHAMPS D'UNE CARTE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Groupe {
    /// Ce que tous les mois de l'engagement partagent : le salarie, les bornes du contrat, son numero, le CDD qu'il
    /// continue, sa prime d'anciennete.
    Partage,
    /// LES TERMES DU CONTRAT, qui valent jusqu'a ce qu'ils changent (`stock::Avenant`) : sa nature, son motif, sa duree du
    /// travail, son salaire, son emploi, ce que son contrat ecrit dit en plus (`ContratEcrit`), son
    /// spectacle, son lieu, son etablissement et son metier.
    Terme,
    /// Ce qui n'appartient qu'a un mois : ses lignes (celles d'un contrat paye au mois se composent chaque mois), ses
    /// conges pris, ses primes, ses heures en plus, la date de son paiement.
    Fait,
    /// CE QUE LA FIN DU CONTRAT DIT D'ELLE : son motif, ses dates (notifiee, engagee, signee), son preavis, la
    /// transaction, le dernier jour paye, et ce que le motif appelle. Ce sont les faits du mois ou le contrat finit : la
    /// paie de ce mois-la et le signalement de fin de contrat les lisent (S21.G00.62, S21.G00.63), aucun autre mois.
    Fin,
    /// Ce que la vue d'un mois porte et que le moteur deduit, qui ne s'ecrit pas : les jours du contrat entier, que la DSN
    /// declare chaque mois (S21.G00.40.013) ; la date de l'avenant du mois et les termes d'avant (`stock::Objet::vue`).
    Deduit,
    /// Ce que la vue dit de l'engagement ecrit : qu'il est valide, qu'il est importe.
    Vue,
}

/// LA CARTE ET SES CHAMPS, declares une fois : la structure telle qu'elle s'ecrit, et, de chaque champ marque
/// `#[champ(Groupe, Champ)]`, son nom (`Champ`), son groupe, et ce qui le lit et l'ecrit sans passer par son nom de cle.
/// Une case faite de plusieurs champs (l'emploi, `droit::emplois::EmploiEcrit`) se marque
/// `#[champs(Groupe Champ => sous_champ, …)]` : chacun de ses sous-champs est un champ, de son nom, qu'un avenant change
/// et retire seul ; la case se vide quand plus aucun ne dit rien. Une cle marquee `#[garde]` n'est pas un champ : la
/// carte la lit et l'ecrit telle qu'elle est ecrite, aucune case ne la montre ni ne la saisit, et rien ne la compose.
/// Une cle marquee `#[portee]` n'est ni un champ ni une cle gardee : la vue d'un engagement ecrit la pose pour le moteur
/// (`stock::Objet::vue`), et elle ne s'ecrit, ne se lit ni ne se rend jamais (la marque la fait sauter par `serde`).
macro_rules! carte {
    (@nom (champ $f:ident)) => { stringify!($f) };
    (@nom (sous $f:ident $s:ident)) => { stringify!($s) };
    (@prendre $moi:tt $de:tt (champ $f:ident)) => { $moi.$f = $de.$f.clone() };
    (@prendre $moi:tt $de:tt (sous $f:ident $s:ident)) => {
        match $de.$f.as_ref().and_then(|e| e.$s.clone()) {
            Some(x) => $moi.$f.get_or_insert_with(Default::default).$s = Some(x),
            None => carte!(@ote $moi (sous $f $s)),
        }
    };
    (@ote $moi:tt (champ $f:ident)) => { $moi.$f = None };
    (@ote $moi:tt (sous $f:ident $s:ident)) => {
        if let Some(e) = $moi.$f.as_mut() {
            e.$s = None;
            if *e == Default::default() {
                $moi.$f = None;
            }
        }
    };
    (@dit $moi:tt (champ $f:ident)) => { $moi.$f.is_some() };
    (@dit $moi:tt (sous $f:ident $s:ident)) => { $moi.$f.as_ref().is_some_and(|e| e.$s.is_some()) };
    (@valeur $moi:tt (champ $f:ident)) => { $moi.$f.as_ref().and_then(Simple::simple) };
    (@valeur $moi:tt (sous $f:ident $s:ident)) => { $moi.$f.as_ref().and_then(|e| e.$s.as_ref()).and_then(Simple::simple) };
    (@lire $tete:tt {$($s:tt)*} {$($c:tt)*} #[champ($g:ident, $v:ident)] $(#[$attr:meta])* pub $f:ident : Option<$t:ty>, $($reste:tt)*) => {
        carte!(@lire $tete {$($s)* $(#[$attr])* pub $f: Option<$t>,} {$($c)* [$g $v (champ $f)]} $($reste)*);
    };
    (@lire $tete:tt {$($s:tt)*} {$($c:tt)*} #[champs($($g:ident $v:ident => $sf:ident),* $(,)?)] $(#[$attr:meta])* pub $f:ident : Option<$t:ty>, $($reste:tt)*) => {
        carte!(@lire $tete {$($s)* $(#[$attr])* pub $f: Option<$t>,} {$($c)* $([$g $v (sous $f $sf)])*} $($reste)*);
    };
    (@lire $tete:tt {$($s:tt)*} {$($c:tt)*} #[garde] $(#[$attr:meta])* pub $f:ident : Option<$t:ty>, $($reste:tt)*) => {
        carte!(@lire $tete {$($s)* $(#[$attr])* pub $f: Option<$t>,} {$($c)*} $($reste)*);
    };
    (@lire $tete:tt {$($s:tt)*} {$($c:tt)*} #[portee] $(#[$attr:meta])* pub $f:ident : Option<$t:ty>, $($reste:tt)*) => {
        carte!(@lire $tete {$($s)* $(#[$attr])* #[serde(skip)] pub $f: Option<$t>,} {$($c)*} $($reste)*);
    };
    (@lire [$(#[$sattr:meta])* $carte:ident] {$($s:tt)*} {$([$groupe:ident $variante:ident $acces:tt])*}) => {
        $(#[$sattr])*
        pub struct $carte {
            $($s)*
        }

        /// UN CHAMP DE LA CARTE, tel qu'un avenant le retire (`stock::Avenant::retires`) ; il s'ecrit par son nom de cle.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Champ { $( $variante, )* }

        impl Champ {
            /// Tous les champs, dans l'ordre de la carte.
            pub const TOUS: &'static [Champ] = &[ $( Champ::$variante, )* ];

            /// Son nom de cle (celui d'un sous-champ : `statut` de l'emploi).
            pub const fn nom(self) -> &'static str {
                match self { $( Champ::$variante => carte!(@nom $acces), )* }
            }

            /// Son groupe.
            pub fn groupe(self) -> Groupe {
                match self { $( Champ::$variante => Groupe::$groupe, )* }
            }
        }

        impl $carte {
            /// Le champ `c` de `de` pose sur la carte, tel quel (dit ou non).
            pub fn prendre(&mut self, de: &$carte, c: Champ) {
                match c { $( Champ::$variante => carte!(@prendre self de $acces), )* }
            }

            /// Le champ `c` ote.
            pub fn ote(&mut self, c: Champ) {
                match c { $( Champ::$variante => carte!(@ote self $acces), )* }
            }

            /// Le champ `c` est-il dit ?
            pub fn dit(&self, c: Champ) -> bool {
                match c { $( Champ::$variante => carte!(@dit self $acces), )* }
            }

            /// Le champ `c` tel qu'il se compare (`socle::ecriture::comparable`) : la carte qui ne dit que lui, ecrite
            /// comme la carte s'ecrit.
            pub fn comparable_du(&self, c: Champ) -> String {
                let mut seul = $carte::default();
                seul.prendre(self, c);
                socle::ecriture::comparable(&seul)
            }

            /// La valeur du champ `c` quand elle est un texte, un nombre ou un oui-non (un terme, une clause) ; `None`
            /// sinon, ou s'il n'est pas dit.
            pub fn valeur_du(&self, c: Champ) -> Option<Valeur> {
                match c { $( Champ::$variante => carte!(@valeur self $acces), )* }
            }
        }
    };
    (
        $(#[$sattr:meta])*
        pub struct $carte:ident { $($corps:tt)* }
    ) => {
        carte!(@lire [$(#[$sattr])* $carte] {} {} $($corps)*);
    };
}

carte! {
    /// UNE CARTE. Absent et `null` se confondent : rien n'est dit. Chaque champ dit son groupe et son nom de champ
    /// (`#[champ(Groupe, Champ)]`).
    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Carte {
        #[champ(Partage, Salarie)]
        pub salarie: Option<droit::contexte::IdSalarie>,
        #[champ(Terme, Spectacle)]
        pub spectacle: Option<droit::contexte::IdSpectacle>,
        #[champ(Terme, Nature)]
        pub nature: Option<droit::natures::NatureDeContrat>,
        #[champ(Partage, Debut)]
        pub debut: Option<Jour>,
        #[champ(Partage, Fin)]
        pub fin: Option<Jour>,
        #[champ(Partage, Numero)]
        pub numero: Option<crate::numeros::NumeroContrat>,
        #[champ(Terme, Etablissement)]
        pub etablissement: Option<droit::fiche::Nic>,
        #[champ(Terme, Metier)]
        pub metier: Option<droit::emplois::CodeEmploi>,
        #[champ(Terme, Niveau)]
        /// LE NIVEAU DE SON METIER dans la grille de fonctions de la convention, que la carte dit quand le catalogue ne
        /// le sait pas (`droit::emplois::Metier::niveau_a_dire`) : la base de la prime d'anciennete, le cadre et le statut
        /// conventionnel que la DSN declare (`droit::emplois::resoudre`), et le minimum de l'aide et de l'avertissement
        /// le lisent. Une carte ecrite avant ne le dit pas : vide ; vide, il ne s'ecrit pas, et
        /// une carte ecrite avant se relit de meme empreinte (`stock::empreinte_de_saisie`).
        #[serde(skip_serializing_if = "Option::is_none")]
        pub niveau: Option<droit::minima::CleDeGrille>,
        #[garde]
        /// UNE CLE GARDEE, QUI N'EST PAS UNE CASE : cadre ou non, ce que la carte disait de son metier quand une case le
        /// disait. Le cadre d'un engagement se lit de son metier (Leandre, 20/11/2026 : « J'enlève la case cadre. Si
        /// quelqu'un un jour veut créer un marionnettiste cadre, il peut toujours le créer dans le métier ») ; toute carte
        /// ecrite porte la cle (`null`), et une carte ecrite se relit telle quelle, de meme empreinte
        /// (`stock::empreinte_de_saisie`). Le calcul la lit encore (`emplois::resoudre`), et chaque mois la porte comme
        /// un terme (`stock::Objet::vue`) : une carte qui la dit garde son calcul. Le metier qui change la retire
        /// (`Carte::reprendre_le_cadre`, `stock::dater`).
        pub cadre: Option<bool>,
        #[portee]
        /// LA LIGNE DU METIER CREE QUE LA CARTE CHOISIT (`metier`), telle que l'engagement l'a choisie : une cle portee,
        /// que la vue d'un engagement ecrit pose (`stock::Objet::vue`, de `stock::Saisie::metiers_crees`, seul endroit ou
        /// elle s'ecrit) et que son brouillon porte (`carte::Brouillon`) ; elle ne s'ecrit ni ne se lit avec la carte (la
        /// route rend le code du metier, et le libelle de la ligne dans les choix de sa case ; `stock::en_forme` l'ote). Le metier de la carte se lit par elle (`metier_lu`) : une ligne de
        /// Configuration › Métiers modifiee apres ne change pas l'engagement.
        pub metier_cree: Option<droit::emplois::MetierCree>,
        #[portee]
        /// LES RAPPELS DE SALAIRE QUI CORRIGENT CE MOIS, saisis sur la carte d'un mois d'apres du meme engagement
        /// (`ligne::RappelDeSalaire`, sa case « Mois rappelé ») : une cle portee, que seul le calcul des cotisations
        /// d'un rappel pose (`etats::paie_rappelee`, `ecarts::calculee`), `None` partout ailleurs. Le calcul du mois
        /// les ajoute a ses lignes (`crate::lignes_du_calcul`) : la paie qu'il rend est celle du mois avec ces rappels,
        /// dont un rappel prend la difference (`rappel::RappelCotise`). Rien ne l'ecrit.
        pub rappels_recus: Option<Vec<LignePaie>>,
        #[portee]
        /// L'ENGAGEMENT ECRIT DONT LA CARTE EST LA VUE (sa place, `stock::PlaceEcrite`) : une cle portee, que la vue d'un
        /// engagement ecrit pose (`stock::Objet::vue`) et que la carte garde dans toute saisie qui la reprend, entiere
        /// ou en partie, et quand l'ecran la change sans l'ecrire (`stock::en_forme` l'ote). Le calcul d'une saisie y
        /// lit l'engagement de chaque carte (`etats::CommeLeurValidation`), jamais sa place dans
        /// la saisie. `None` : une carte qu'aucun engagement ecrit ne porte (une carte neuve, une paie fictive).
        pub place: Option<crate::stock::PlaceEcrite>,
        #[champ(Terme, Lieu)]
        pub lieu: Option<String>,
        #[champ(Terme, MotifRecours)]
        pub motif_recours: Option<droit::natures::MotifDeRecours>,
        #[champ(Terme, AnneeDApprentissage)]
        pub annee_d_apprentissage: Option<droit::contrat_d_apprentissage::AnneeDApprentissage>,
        #[champ(Terme, FinDApprentissage)]
        /// Le dernier jour de la periode d'apprentissage par laquelle commence un CDI (C. trav. L. 6222-7).
        pub fin_d_apprentissage: Option<Jour>,
        #[champ(Terme, FinDeProfessionnalisation)]
        /// Le dernier jour de l'action de professionnalisation par laquelle commence un CDI (C. trav. L. 6325-11).
        pub fin_de_professionnalisation: Option<Jour>,
        #[champ(Partage, SuiteDuCdd)]
        /// LE CDI CONTINUE-T-IL LE CDD QUI LE PRECEDE : son anciennete, ses conges et l'indemnite de fin de contrat suivent
        /// ensemble, pour tout le contrat. Vide : moins de trois mois apres (`droit::regles::SuiteDUnCdd`).
        #[serde(skip_serializing_if = "Option::is_none")]
        pub suite_du_cdd: Option<bool>,
        #[champ(Partage, PrimeAnciennete)]
        /// LA PRIME D'ANCIENNETE DE LA CONVENTION, due a ce contrat d'usage (`crate::presence`) : `Some(false)`, la compagnie ne la
        /// paie pas sur ce contrat ; sinon la ligne se met d'elle-meme.
        #[serde(skip_serializing_if = "Option::is_none")]
        pub prime_anciennete: Option<bool>,
        #[champ(Terme, BacPro)]
        /// Le salarie en professionnalisation a deja un baccalaureat professionnel ou plus (C. trav. D. 6325-15).
        pub bac_pro: Option<bool>,
        #[champ(Terme, DiplomePrepare)]
        pub diplome_prepare: Option<droit::contrat_d_apprentissage::DiplomePrepare>,
        #[champ(Terme, DejaCeNiveau)]
        /// L'apprenti a deja un diplome du niveau qu'il prepare, en rapport direct (C. trav. D. 6222-30).
        #[serde(skip_serializing_if = "Option::is_none")]
        pub deja_ce_niveau: Option<bool>,
        #[champ(Terme, QuotiteContrat)]
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub quotite_contrat: Option<Par<Heures, NombreDeMois>>,
        #[champ(Terme, QuotiteReference)]
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub quotite_reference: Option<Par<Heures, NombreDeMois>>,
        #[champ(Terme, ModaliteTempsTravail)]
        pub modalite_temps_travail: Option<droit::natures::ModaliteDuTempsDeTravail>,
        #[champ(Terme, SalaireMensuel)]
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub salaire_mensuel: Option<Par<Montant, NombreDeMois>>,
        #[champ(Terme, GratificationHoraire)]
        /// La gratification d'un stagiaire par heure de presence (C. educ. L. 124-6).
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub gratification_horaire: Option<Par<Montant, Heures>>,
        #[champs(
            Terme Emploi => emploi,
            Terme PcsEse => pcs_ese,
            Terme CodeEmploiFt => code_emploi_ft,
            Terme Statut => statut,
            Terme StatutConventionnel => statut_conventionnel,
            Terme StatutCategorielRc => statut_categoriel_rc,
        )]
        /// L'emploi que la carte ecrit a la main (`droit::emplois::EmploiEcrit`), chaque sous-champ seulement quand
        /// il est dit ; l'engagement le resout sous son metier, avec son libelle lisible (`Engagement::nouveau`).
        #[serde(default, deserialize_with = "droit::emplois::EmploiEcrit::dit")]
        pub emploi: Option<droit::emplois::EmploiEcrit>,
        #[champ(Terme, EmploiAffichage)]
        /// LE LIBELLE DU METIER QUE LA CASE « Métier » D'UN CONTRAT D'USAGE MONTRAIT quand sa validation a ecrit son emploi
        /// (`etats::avec_l_emploi_montre`) : une carte qui le porte a son emploi entier (`emploi`, ce qu'il ne dit pas reste
        /// vide), et ne relit plus la fiche de son salarie pour lui (`droit::emplois::EmploiEngagement::entier`). Une
        /// carte ecrite avant ne le dit pas : vide, il ne s'ecrit pas, et elle se relit de meme empreinte.
        #[serde(skip_serializing_if = "Option::is_none")]
        pub emploi_affichage: Option<String>,
        #[champ(Terme, PeriodeEssaiJours)]
        #[serde(default, serialize_with = "socle::date::Duree::ecrite_en_jours_opt", deserialize_with = "socle::date::Duree::en_jours_opt")]
        pub periode_essai_jours: Option<socle::date::Duree<socle::date::EnJours>>,
        #[champ(Terme, PersonneRemplacee)]
        pub personne_remplacee: Option<String>,
        #[champ(Terme, RepartitionHoraire)]
        pub repartition_horaire: Option<String>,
        #[champ(Terme, ClausesParticulieres)]
        pub clauses_particulieres: Option<String>,
        #[champ(Terme, ModeleContrat)]
        pub modele_contrat: Option<crate::carte::IdDeModele>,
        #[champ(Fait, Lignes)]
        /// Les lignes de paie de la carte (`ligne::LignePaie`).
        pub lignes: Option<Vec<LignePaie>>,
        #[champ(Fait, CongesPris)]
        pub conges_pris: Option<Vec<CongePris>>,
        #[champ(Fait, Primes)]
        pub primes: Option<Vec<Prime>>,
        #[champ(Fait, DatePaiement)]
        pub date_paiement: Option<Jour>,
        #[champ(Fait, Jours)]
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub jours: Option<Jours>,
        #[champ(Fait, HeuresDePresence)]
        /// Les heures ou un stagiaire a ete present ce mois ; vide : ses jours travailles, sept heures par jour (`crate::stage`).
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub heures_de_presence: Option<Heures>,
        #[garde]
        /// UNE CLE GARDEE, QUI N'EST PAS UNE CASE : le taux du cachet que la carte d'un CDDU disait quand aucune ligne de
        /// cachet ne le disait. Aucune case ne le montre ni ne le saisit plus (le taux d'un cachet est celui de sa ligne) ;
        /// toute carte ecrite le porte (`null`), et une carte ecrite se relit telle quelle, de meme empreinte
        /// (`stock::empreinte_de_saisie`). Le calcul le lit encore (`Termes::de`) : une carte qui le dit garde son calcul.
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub taux_cachet: Option<Par<Montant, Cachets>>,
        #[champ(Fait, HeuresSupplementaires)]
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub heures_supplementaires: Option<HeuresSupplementaires>,
        #[champ(Fait, HeuresSupplementairesA50)]
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub heures_supplementaires_a_50: Option<HeuresSupplementaires>,
        #[champ(Fait, HeuresComplementaires)]
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub heures_complementaires: Option<HeuresComplementaires>,
        #[champ(Fait, HeuresEnPlusAvant)]
        /// LE MOIS OU LE CONTRAT CHANGE : ses heures en plus faites avant le changement, supplementaires ou complementaires
        /// selon le contrat d'alors (`heures_en_plus::lignes`) ; les autres cases sont pour celles d'apres. Vide, elle ne
        /// s'ecrit pas : une carte ecrite avant elle se relit de meme empreinte.
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize", skip_serializing_if = "Option::is_none")]
        pub heures_en_plus_avant: Option<Heures>,
        #[champ(Fait, CoutVise)]
        /// LE COUT EMPLOYEUR QUE LA CARTE VISE (`viser`), tant que ses salaires sont ceux qui l'atteignent : les changer
        /// l'efface (`carte::Changements::appliquer_par`). Le calcul fait tomber le cout pile
        /// (`calcul::calculer_du_mois`). Vide, il ne s'ecrit pas : une carte ecrite avant lui se relit de meme empreinte.
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize", skip_serializing_if = "Option::is_none")]
        pub cout_vise: Option<Montant>,
        #[champ(Fait, SalairePerdu)]
        /// LE SALAIRE QU'UN ARRET FAIT PERDRE A UN CONTRAT D'USAGE ce mois-ci, tel que la personne le dit
        /// (`imprevus::salaire_perdu`). Vide, il ne s'ecrit pas : une carte ecrite avant lui se relit de meme empreinte.
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize", skip_serializing_if = "Option::is_none")]
        pub salaire_perdu: Option<Montant>,
        #[champ(Fait, HeuresEnPlusAvantA50)]
        /// Celles d'entre elles qui passent la huitieme d'une semaine, comme `heures_supplementaires_a_50`.
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize", skip_serializing_if = "Option::is_none")]
        pub heures_en_plus_avant_a_50: Option<HeuresSupplementaires>,
        #[champ(Fait, IndemniteLicenciement)]
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub indemnite_licenciement: Option<Montant>,
        #[champ(Fait, FauteGrave)]
        pub faute_grave: Option<bool>,
        #[champ(Fin, MotifRupture)]
        pub motif_rupture: Option<droit::natures::MotifDeRupture>,
        #[champ(Fin, NotificationRupture)]
        pub notification_rupture: Option<Jour>,
        #[champ(Fin, EngagementLicenciement)]
        pub engagement_licenciement: Option<Jour>,
        #[champ(Fin, SignatureConvention)]
        pub signature_convention: Option<Jour>,
        #[champ(Fin, Preavis)]
        pub preavis: Option<Preavis>,
        #[champ(Fin, Transaction)]
        pub transaction: Option<droit::preavis::TransactionEnCours>,
        #[champ(Fin, DernierJourPaye)]
        pub dernier_jour_paye: Option<Jour>,
        #[champ(Fin, EnDroitALaRetraite)]
        pub en_droit_a_la_retraite: Option<bool>,
        #[champ(Fin, PreavisNonEffectue)]
        pub preavis_non_effectue: Option<bool>,
        #[champ(Fin, PreavisMois)]
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub preavis_mois: Option<socle::grandeurs::NombreDeMois>,
        #[champ(Fin, PrecariteDue)]
        pub precarite_due: Option<bool>,
        #[champ(Fin, PrecaritePourquoi)]
        pub precarite_pourquoi: Option<String>,
        #[champ(Fin, SalaireReconstitue)]
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub salaire_reconstitue: Option<Par<Montant, NombreDeMois>>,
        #[champ(Fin, CongeParentalPartiel)]
        pub conge_parental_partiel: Option<Jour>,
        #[champ(Deduit, JoursContrat)]
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub jours_contrat: Option<Jours>,
        #[champ(Deduit, DateModification)]
        pub date_modification: Option<Jour>,
        #[champ(Deduit, Avant)]
        pub avant: Option<Avant>,
        #[champ(Vue, Valide)]
        /// Dans la vue : l'engagement est valide, et depuis quand.
        pub valide: Option<Validee>,
        #[champ(Vue, Importe)]
        /// La paie d'un bulletin de l'ancien logiciel, recalculee pour s'y comparer (`ecarts`) : ce qu'il a verse est un fait,
        /// rien ne s'y juge (le jour du versement, les unites du statut).
        pub importe: Option<bool>,
    }
}

impl Champ {
    /// Les champs des groupes `g`, dans l'ordre de la carte.
    pub fn des(g: &[Groupe]) -> impl Iterator<Item = Champ> + '_ {
        Champ::TOUS.iter().copied().filter(move |c| g.contains(&c.groupe()))
    }
}

/// LA VALEUR SIMPLE D'UN CHAMP (`Carte::valeur_du`) : un texte, un nombre, un oui-non ; elle s'ecrit telle quelle.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Valeur {
    Nature(droit::natures::NatureDeContrat),
    Jour(Jour),
    Texte(String),
    /// Des mois (la duree d'un preavis).
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    Mois(socle::grandeurs::NombreDeMois),
    /// Des heures (les heures supplémentaires du mois).
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    Heures(Heures),
    /// Des heures par mois (la duree du travail).
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    HeuresParMois(Par<Heures, NombreDeMois>),
    /// Un montant (l'indemnite de licenciement retenue).
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    Montant(Montant),
    /// Des euros par mois (le salaire mensuel).
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    ParMois(Par<Montant, NombreDeMois>),
    /// Des euros par heure (la gratification d'un stage).
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    ParHeure(Par<Montant, Heures>),
    /// Des jours (les jours du mois).
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    Jours(Jours),
    /// Une duree de droit en jours (la periode d'essai).
    #[serde(serialize_with = "socle::date::Duree::ecrite_en_jours")]
    Duree(socle::date::Duree<socle::date::EnJours>),
    Oui(bool),
}

/// Ce qu'un champ a de simple (`Valeur`).
trait Simple {
    fn simple(&self) -> Option<Valeur>;
}

impl Simple for String {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Texte(self.clone()))
    }
}

impl Simple for Jour {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Jour(*self))
    }
}

impl Simple for droit::contexte::IdSalarie {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Texte(self.to_string()))
    }
}

impl Simple for droit::contexte::IdSpectacle {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Texte(self.to_string()))
    }
}

impl Simple for droit::natures::NatureDeContrat {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Nature(*self))
    }
}

macro_rules! choix_simple {
    ($($t:ty),*) => { $( impl Simple for $t { fn simple(&self) -> Option<Valeur> { Some(Valeur::Texte(self.as_str().to_string())) } } )* };
}
choix_simple!(droit::fiche::Statut, droit::fiche::StatutConventionnel, droit::fiche::StatutCategorielRc, crate::numeros::NumeroContrat, droit::emplois::CodeEmploi, droit::minima::CleDeGrille);

impl Simple for droit::fiche::CodePcsEse {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Texte(self.to_string()))
    }
}

impl Simple for droit::fiche::CodeEmploiFt {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Texte(self.to_string()))
    }
}

impl Simple for droit::fiche::Nic {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Texte(self.to_string()))
    }
}

impl Simple for crate::carte::IdDeModele {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Texte(self.texte().to_string()))
    }
}

macro_rules! code_simple {
    ($($t:ty),*) => { $( impl Simple for $t { fn simple(&self) -> Option<Valeur> { Some(Valeur::Texte(self.code().to_string())) } } )* };
}
code_simple!(droit::natures::MotifDeRecours, droit::natures::MotifDeRupture, droit::natures::ModaliteDuTempsDeTravail, droit::preavis::TransactionEnCours, droit::contrat_d_apprentissage::DiplomePrepare);

impl Simple for droit::contrat_d_apprentissage::AnneeDApprentissage {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Texte(self.nom().to_string()))
    }
}

impl Simple for socle::grandeurs::NombreDeMois {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Mois(*self))
    }
}

impl Simple for Heures {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Heures(*self))
    }
}

impl Simple for Par<Heures, NombreDeMois> {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::HeuresParMois(*self))
    }
}

impl Simple for HeuresSupplementaires {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Heures(socle::grandeurs::SorteDHeures::en_heures(*self)))
    }
}

impl Simple for HeuresComplementaires {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Heures(socle::grandeurs::SorteDHeures::en_heures(*self)))
    }
}

impl Simple for Montant {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Montant(*self))
    }
}

impl Simple for Par<Montant, Heures> {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::ParHeure(*self))
    }
}

impl Simple for Par<Montant, NombreDeMois> {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::ParMois(*self))
    }
}

impl Simple for Jours {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Jours(*self))
    }
}

impl Simple for socle::date::Duree<socle::date::EnJours> {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Duree(*self))
    }
}

impl Simple for bool {
    fn simple(&self) -> Option<Valeur> {
        Some(Valeur::Oui(*self))
    }
}

macro_rules! rien_de_simple {
    ($($t:ty),*) => { $( impl Simple for $t { fn simple(&self) -> Option<Valeur> { None } } )* };
}
rien_de_simple!(Vec<LignePaie>, Vec<CongePris>, Vec<Prime>, Preavis, Avant, Validee);

impl Serialize for Champ {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.nom())
    }
}

impl<'de> Deserialize<'de> for Champ {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Champ, D::Error> {
        let nom = String::deserialize(d)?;
        Champ::TOUS.iter().copied().find(|c| c.nom() == nom).ok_or_else(|| serde::de::Error::custom(format!("« {} » n'est pas un champ d'une carte", nom)))
    }
}

impl Carte {
    /// Un CDI qui commence par un apprentissage ou une professionnalisation : la carte en dit la fin.
    pub fn commence_par_une_alternance(&self) -> bool {
        self.fin_d_apprentissage.is_some() || self.fin_de_professionnalisation.is_some()
    }

    /// Est-elle en apprentissage ou en professionnalisation le `jour` : sa nature `nat`, ou l'alternance par laquelle son CDI
    /// commence ?
    pub fn en_alternance_le(&self, nat: &droit::natures::Nature, jour: &Jour) -> bool {
        use droit::natures::NatureDeContrat as N;
        matches!(nat.cle, N::Apprentissage | N::Professionnalisation)
            || [self.fin_d_apprentissage, self.fin_de_professionnalisation].into_iter().flatten().any(|fin| *jour <= fin)
    }

    /// Le contrat de cette carte, un CDI, finit-il pendant l'apprentissage par lequel il commence ?
    pub fn finit_en_apprentissage(&self) -> bool {
        matches!((self.fin, self.fin_d_apprentissage), (Some(fin), Some(a)) if fin <= a)
    }

    /// La carte des seuls champs des groupes `g`.
    pub fn du_groupe(&self, g: &[Groupe]) -> Carte {
        let mut c = Carte::default();
        for x in Champ::des(g) {
            c.prendre(self, x);
        }
        c
    }

    /// La carte sans les champs des groupes `g`.
    pub fn sans(&self, g: &[Groupe]) -> Carte {
        let mut c = self.clone();
        for x in Champ::des(g) {
            c.ote(x);
        }
        c
    }

    /// LA CLE GARDEE `cadre` de la carte ecrite `ecrite`, reprise sur celle-ci, qui la recrit (aucune case ne la saisit,
    /// le brouillon ne la porte pas) : elle ne vaut qu'avec le metier qu'elle accompagnait ; sous un autre metier, le
    /// cadre se lit de lui seul.
    pub fn reprendre_le_cadre(&mut self, ecrite: &Carte) {
        if self.cadre.is_none() && self.metier == ecrite.metier {
            self.cadre = ecrite.cadre;
        }
    }

    /// LE METIER QUE LA CARTE CHOISIT, lu parmi ce que sa compagnie a ecrit (`droit::emplois::CodeEmploi::metier_tel_que_choisi`) :
    /// la ligne du metier cree que l'engagement a choisie (`metier_cree`), sinon ce que son code nomme ; `None` : elle
    /// n'en choisit pas.
    pub(crate) fn metier_lu(&self, lu: &droit::contexte::LuDeLaCompagnie) -> R<Option<droit::emplois::Metier>> {
        self.metier.as_ref().map(|c| c.metier_tel_que_choisi(self.metier_cree.as_ref(), lu)).transpose()
    }

    /// Chaque champ que `de` dit se pose sur la carte ; les autres restent ce qu'ils sont.
    pub fn recouvrir(&mut self, de: &Carte) {
        for x in Champ::TOUS.iter().copied().filter(|x| de.dit(*x)) {
            self.prendre(de, x);
        }
    }

    /// Les cases de l'emploi que la carte ecrit (`emploi`, ses six champs) et de son libelle (`emploi_affichage`).
    pub const CHAMPS_DE_L_EMPLOI: [Champ; 7] =
        [Champ::Emploi, Champ::PcsEse, Champ::CodeEmploiFt, Champ::Statut, Champ::StatutConventionnel, Champ::StatutCategorielRc, Champ::EmploiAffichage];

    /// LA CARTE A-T-ELLE ECRIT L'EMPLOI QUE SA CASE « Métier » MONTRAIT (`engagement::emploi_montre`) : son libelle le
    /// dit. Une carte ecrite avant lui lit la fiche de son salarie.
    pub fn emploi_fige(&self) -> bool {
        self.emploi_affichage.is_some()
    }

    /// La carte sans les cases de son emploi (`CHAMPS_DE_L_EMPLOI`) : ce que deux formes de la meme carte, l'une qui lit
    /// la fiche de son salarie, l'autre qui a ecrit l'emploi que sa case montrait, comparent (`versions::termes_changes`).
    pub fn sans_l_emploi(&self) -> Carte {
        let mut out = self.clone();
        for k in Self::CHAMPS_DE_L_EMPLOI {
            out.ote(k);
        }
        out
    }

    /// Une carte qui ne dit rien (une liste vide ne dit rien : `socle::ecriture::comparable`) ?
    pub fn muette(&self) -> bool {
        socle::ecriture::comparable(self) == socle::ecriture::comparable(&Carte::default())
    }

    /// Les lignes de la carte (aucune si elle n'en dit pas).
    pub fn lignes(&self) -> &[LignePaie] {
        match &self.lignes {
            Some(l) => l,
            None => &[],
        }
    }

    /// Le debut, comme `Engagement` le deduirait : celui qu'elle dit, sinon son premier jour joue ; `None` sans aucun.
    pub fn debut_lu(&self) -> Option<Jour> {
        crate::debut_de(self.debut, self.lignes())
    }

    /// LA PERIODE DE SON CONTRAT, comme `Engagement::nouveau` la deduit : son debut (`debut_lu`) ; sa fin ecrite, sinon le
    /// dernier de ses jours joues et de son planning ; `None` sans debut ; refus d'une fin avant le debut.
    pub fn contrat(&self) -> R<Option<PeriodeOuverte>> {
        self.debut_lu().map(|d| PeriodeOuverte::du(d, self.fin_lue())).transpose()
    }

    /// La fin de son contrat (`contrat`), lue sans son debut : sa fin ecrite, sinon le dernier de ses jours joues et de
    /// son planning ; `None` sans aucun. Une carte qu'on saisit peut ecrire une fin avant son debut : son dernier mois se
    /// lit encore (`stock::Objet::dernier_mois`), pour qu'elle se montre et se corrige.
    pub fn fin_lue(&self) -> Option<Jour> {
        self.fin.or_else(|| self.dates().iter().chain(self.planning().iter()).map(DateDeLigne::jour).max())
    }

    /// LA FIN QU'ECRIT LA RUPTURE AVANT TERME D'UN CONTRAT AUX CACHETS OU A L'HEURE dont la carte ne dit pas de fin : son
    /// dernier jour joue (Leandre, 01/12/2026), celui des jours joues de la carte (`dates`) ; `None` sans aucun. La fin que
    /// portent l'engagement et la DSN est le dernier jour d'appartenance a l'entreprise (S21.G00.62.001, cahier technique
    /// DSN 2026.1, `atelier/reference/norme-dsn/dsn-cahier-technique-2026.1-formats.txt`).
    pub fn fin_de_la_rupture(&self) -> Option<Jour> {
        self.dates().iter().map(DateDeLigne::jour).max()
    }

    /// LA FIN QUE PREND LA RUPTURE D'UN CONTRAT AUX CACHETS OU A L'HEURE, telle que sa case la montre : la fin dite ;
    /// sans elle, un motif deja dit prend la fin du contrat (`fin_lue`) ; avant tout motif, celle que le motif ecrira
    /// (`fin_de_la_rupture`, `carte::Changements::appliquer`).
    pub fn fin_que_la_rupture_prend(&self) -> Option<Jour> {
        match (self.fin, self.motif_rupture) {
            (Some(f), _) => Some(f),
            (None, Some(_)) => self.fin_lue(),
            (None, None) => self.fin_de_la_rupture(),
        }
    }

    /// Les jours joues de ses lignes de travail (`crate::jours_des_lignes`).
    pub fn dates(&self) -> Vec<DateDeLigne> {
        crate::jours_des_lignes(self.lignes(), false)
    }

    /// Les jours que ses lignes de travail mettent au planning.
    pub fn planning(&self) -> Vec<DateDeLigne> {
        crate::jours_des_lignes(self.lignes(), true)
    }

    /// Les jours du contrat entier que la carte connait.
    pub fn jours_du_contrat(&self) -> socle::compte::Compte {
        crate::jours_de_lignes(self.lignes())
    }

    /// La nature de son contrat ; une carte qui ne la dit pas se refuse (`crate::PAS_DE_NATURE`).
    pub fn nature_lue(&self) -> R<std::sync::Arc<droit::natures::Nature>> {
        match self.nature {
            Some(n) => n.proprietes(),
            None => Err(match &self.salarie {
                Some(s) => crate::a_finir(format!("{}{}", s, crate::PAS_DE_NATURE)),
                None => crate::a_finir(format!("Cet engagement{}", crate::PAS_DE_NATURE)),
            }),
        }
    }

    /// Valide, dans la vue de son mois (un engagement que le calcul compte seulement comme valide ne l'est pas).
    pub fn est_validee(&self) -> bool {
        self.valide.as_ref().is_some_and(|v| v.le.is_some())
    }

    /// Un contrat paye au mois ?
    pub fn mensuelle(&self) -> R<bool> {
        Ok(self.nature_lue()?.mensuelle())
    }
}

/// Des conges pris dans le mois, d'un jour a l'autre (AAAA-MM-JJ). La page envoie une ligne commencee telle quelle, le
/// jour qu'elle ne dit pas encore `null` : le calcul refuse un conge sans ses deux jours, ou qui sort du mois
/// (`CongePris::jours`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CongePris {
    pub debut: Option<Jour>,
    pub fin: Option<Jour>,
}

impl CongePris {
    /// Sa periode dans `mois`, du premier au dernier jour. Un jour qui n'est pas dit se refuse ; un jour d'un autre mois
    /// aussi, car la carte de ce mois-la ne le retiendrait pas.
    pub fn jours(&self, mois: socle::mois::Mois) -> R<socle::date::Periode> {
        let refus = |phrase: String| socle::echec::cle(phrase, Champ::CongesPris.nom());
        let (Some(debut), Some(fin)) = (self.debut, self.fin) else {
            return Err(refus("Congés pris : saisissez le premier et le dernier jour.".to_string()));
        };
        if fin < debut {
            return Err(socle::refus!("Congés pris : le {} est avant le {}.", fin.jj_mm_aaaa(), debut.jj_mm_aaaa()));
        }
        if debut.mois_civil() != mois || fin.mois_civil() != mois {
            return Err(socle::refus!(
                "Congés pris du {} au {} : ne saisissez ici que les jours {}, les autres sur la carte de leur mois.",
                debut.jj_mm_aaaa(),
                fin.jj_mm_aaaa(),
                socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee))
            ));
        }
        socle::date::Periode::du_au(debut, fin)
    }
}

/// Une prime du mois : son montant, sa rubrique, son libelle (`null` : celui de sa rubrique).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prime {
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    pub montant: Montant,
    /// Sa rubrique au catalogue, que la carte choisit ; `null` tant qu'elle ne la dit pas (le calcul la demande).
    pub rubrique: Option<droit::catalogue::CodeDeRubrique>,
    pub libelle: Option<String>,
}

/// Le preavis de la fin du contrat : son genre (`droit::preavis`), et ses jours quand ils sont dits (`null` sinon).
///
/// Préavis d'une fin de contrat : son type, S21.G00.63.001, et ses dates, que la carte saisit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preavis {
    #[serde(rename = "type")]
    pub genre: droit::preavis::TypeDePreavis,
    pub debut: Option<Jour>,
    pub fin: Option<Jour>,
}

/// Les termes d'avant l'avenant qui change en cours de mois (`droit::periodes::TERMES_D_AVANT`), chacun `null` quand il
/// ne change pas.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Avant {
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub salaire_mensuel: Option<Par<Montant, NombreDeMois>>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub quotite_contrat: Option<Par<Heures, NombreDeMois>>,
}

/// Un engagement valide, dans la vue de son mois : le jour de sa validation (`null` : compte comme valide par le calcul
/// qui l'ecrit, `etats::calculer_les_rangs`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validee {
    #[serde(with = "socle::paris::ecrit::seconde::option")]
    pub le: Option<socle::paris::Moment>,
    /// LES LIGNES DE SA PAIE ECRITE DU MOIS (celles de son engagement), que le calcul qui la refait lit
    /// (`etats::calculer_les_rangs`) : une paie validee garde ce qu'elle a paye d'indemnite kilometrique
    /// (`crate::kilometres_au_bareme`). `None` : aucune paie ecrite. Elles ne s'ecrivent pas avec la vue.
    #[serde(skip)]
    pub paie_ecrite: Option<Vec<crate::LignePaie>>,
}

/// Ce que la saisie d'un mois pose pour tous ses engagements (le cachet par defaut), tel que la paie ecrite le garde
/// (`etats::MOIS_LU`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CeQueLeMoisDit {
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub taux_cachet: Option<Par<Montant, Cachets>>,
}

/// LE MOIS DE L'ECRAN (`Stock::vue_du_mois`) : le mois, le cachet qu'il dit par defaut, et la vue de chaque engagement qui
/// le touche, dans l'ordre de l'ecran.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VueDuMois {
    pub mois: socle::mois::Mois,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub taux_cachet: Option<Par<Montant, Cachets>>,
    pub engagements: Vec<Carte>,
}

impl VueDuMois {
    /// Un mois sans engagement.
    pub fn vide(mois: socle::mois::Mois) -> VueDuMois {
        VueDuMois { mois, taux_cachet: None, engagements: Vec::new() }
    }
}

/// LE RANG D'UN ENGAGEMENT DANS L'ECRAN DE SON MOIS : sa place parmi les engagements que le mois montre, dans l'ordre de
/// l'ecran (`Stock::du_mois`, `VueDuMois::engagements`). Ecrit en nombre, a partir de zero ; il se dit a partir
/// de un (`Display`). Ce n'est ni le rang d'un engagement dans son fichier (`stock::Objet::rang`), ni celui d'une ligne
/// (`ligne::RangDeLigne`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RangDansLeMois(usize);

impl RangDansLeMois {
    /// Chaque engagement du mois (ou ce qui se range comme eux), avec son rang.
    pub fn de_chacun<I: IntoIterator>(liste: I) -> impl Iterator<Item = (RangDansLeMois, I::Item)> {
        liste.into_iter().enumerate().map(|(i, x)| (RangDansLeMois(i), x))
    }

    /// Le rang du premier que `est` reconnait.
    pub fn du_premier<T>(liste: &[T], est: impl FnMut(&T) -> bool) -> Option<RangDansLeMois> {
        liste.iter().position(est).map(RangDansLeMois)
    }

    /// Celui de ce rang.
    pub fn dans<T>(self, liste: &[T]) -> Option<&T> {
        liste.get(self.0)
    }

    /// Celui de ce rang, a changer.
    pub fn dans_mut<T>(self, liste: &mut [T]) -> Option<&mut T> {
        liste.get_mut(self.0)
    }

    /// Sa place dans la liste.
    #[cfg(feature = "saisie")]
    pub(crate) fn place(self) -> usize {
        self.0
    }

    /// Celui de ce rang, pris de la liste.
    pub fn pris<T>(self, liste: Vec<T>) -> Option<T> {
        liste.into_iter().nth(self.0)
    }
}

impl std::fmt::Display for RangDansLeMois {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&(self.0 + 1), f)
    }
}
