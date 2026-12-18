//! Le refus du moteur, et la memoire de l'endroit ou il se construit.
//!
//! Un `Echec` porte sa phrase et, s'il y a lieu, sa classe (`Classe`) que les routes rendent a la page et au LLM, et ou
//! il est ne (`Naissance`). Chaque echec construit se note aussi ici (l'endroit dans le code, le fil, l'instant) : la
//! trace d'un refus (`diagnostic::trace_du_refus`) y lit ce qui l'a precede sur le fil ou il est ne.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, OnceLock};
use crate::temps::maintenant_ms;

/// LES CLASSES D'UN REFUS, chacune une fois, par son nom : celui que la reponse d'une route ecrit (`classe`), que la fiche
/// d'une route nomme pour dire quoi corriger, que le journal et les incidents notent.
macro_rules! classes {
    ($($(#[doc = $d:literal])* $v:ident,)*) => {
        /// LA CLASSE D'UN REFUS, en mots du logiciel. Le code qui refuse la choisit ; celui qui rattrape un refus la
        /// compare, jamais sa phrase.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
        pub enum Classe {
            $($(#[doc = $d])* $v,)*
        }

        impl Classe {
            /// Le nom de la classe, tel que la reponse d'une route et le journal l'ecrivent.
            pub const fn nom(self) -> &'static str {
                match self {
                    $(Classe::$v => stringify!($v),)*
                }
            }
        }
    };
}

classes! {
    /// Le geste est refuse : ce que la phrase dit ; rien n'est ecrit.
    Refuse,
    /// Une donnee manque : le champ de la demande, la fiche ou la ligne que la phrase nomme.
    Manque,
    /// Le taux AT/MP de l'annee manque : la notification de la CARSAT le dit, la fiche Employeur le porte.
    TauxAtmpAbsent,
    /// L'effectif d'une annee manque : celui que l'Urssaf a calcule, ou la date de la premiere embauche.
    EffectifAbsent,
    /// Le bareme livre n'a pas encore la valeur qu'un calcul lit ce jour-la (`droit::contexte::SansValeur`) : la mise a
    /// jour qui l'apporte la donne.
    BaremeSansValeur,
    /// Le chapitre d'une validation de l'ancienne forme n'a pas encore sa page : la marche qui suit la mise a jour
    /// (`engagement::etats::apres_une_mise_a_jour`) l'ecrit.
    ChapitreARecalculer,
    /// Une valeur ne se lit pas : la date, le nombre ou la donnee que la phrase dit illisible.
    Illisible,
    /// La demande est mal formee : un champ qu'elle ne connait pas, ou d'une autre forme.
    MalFormee,
    /// Une forme que le logiciel ne sait pas remplir (le modele d'un compte du plan comptable).
    FormeNonPortee,
    /// Un calcul ne se fait pas (un nombre hors de ses bornes, une division par zero).
    CalculImpossible,
    /// Un fichier attendu n'est pas sur le disque.
    FichierAbsent,
    /// Le disque refuse un fichier (interdit, un dossier a sa place, plein).
    Disque,
    /// Un fichier de la compagnie se lit mais ne se relit pas : son JSON coupe, un texte qui n'est pas de l'UTF-8, une
    /// forme que son type refuse (`du_disque`, `abime`, `forme::lire_fichier`). Il se montre a sa place comme un refus
    /// ordinaire (`Echec::dit_un_manque`), et part a l'editeur comme une panne.
    Abime,
    /// Un XML (un retour d'organisme) ne se lit pas.
    XmlIllisible,
    /// Une archive zip ne se lit pas : ce n'en est pas une.
    ArchiveIllisible,
    /// Une archive zip que le logiciel ne lit pas (sa compression, son chiffrement, sa fin coupee).
    ArchiveNonLue,
    /// Le reseau ne repond pas, ou coupe la reponse.
    Reseau,
    /// Le reseau n'a pas repondu a temps.
    DelaiDepasse,
    /// Le coffre des mots de passe ne s'ouvre pas, ou n'a pas ce qu'on lui demande.
    Coffre,
    /// Le coffre est abime.
    CoffreIllisible,
    /// Un organisme (net-entreprises, l'Urssaf) refuse la demande.
    Organisme,
    /// Un organisme refuse le depot.
    DepotRefuse,
    /// Google refuse (le Drive, l'autorisation).
    Google,
    /// La boite courriel refuse.
    Courriel,
    /// Un courriel est parti, avec un avertissement a lire.
    CourrielAvecAvertissement,
    /// Le serveur de l'editeur (le filet) refuse.
    Filet,
    /// L'acte reel demande le mot de passe du logiciel, tape par un humain.
    PreuveInsuffisante,
    /// La saisie n'est pas finie.
    SaisieIncomplete,
    /// Un acte ou un calcul refuse : une case que la compagnie n'a pas dite et qu'il exige (une case d'une fiche,
    /// `declarations::champs::refus_des_manques` ; la licence, le CSE, la taxe sur les salaires, les contrats des
    /// organismes), celle qu'une ligne bloquante de « Pour démarrer » demande (`declarations::demarrage::manques`).
    CaseExigee,
    /// Aucun document a envoyer ou a imprimer.
    AucunDocument,
    /// La fiche porte des anomalies.
    FicheRefusee,
    /// Une valeur d'une fiche ne se lit plus : la saisir de nouveau (la route `valeurs-illisibles` la demande) avant
    /// tout autre geste.
    ValeurARedire,
    /// La DSN de ce mois est deja deposee.
    DsnDejaDeposee,
    /// La repetition d'un depot manque.
    RepetitionManquante,
    /// Une modification que la DSN ne declare pas.
    ModificationNonDeclarable,
    /// Un mois qui ne se regularise pas.
    MoisNonRegularisable,
    /// La fabrique des documents refuse.
    FabriqueRefus,
    /// Une version plus recente du logiciel est exigee.
    VersionExigee,
    /// Un code d'une liste de la norme DSN que la version du fichier n'a pas dans sa liste.
    HorsDeLaVersion,
    /// Une DSN faite par l'ancien logiciel.
    DsnDeLAncienLogiciel,
    /// Les compteurs sont verrouilles.
    CompteursVerrouilles,
    /// L'amorcage ne se fait pas.
    AmorcageImpossible,
    /// L'acte reel est refuse ici.
    ActeReelRefuse,
    /// Un modele de contrat incomplet.
    ModeleIncomplet,
    /// Un envoi refuse a une fictive ajoutee (la demo).
    EnvoiBride,
    /// La copie de developpement ne fait pas d'acte reel.
    CopieDeDeveloppement,
    /// L'edition est bridee (la demo).
    EditionBridee,
    /// Aucune boite courriel n'est posee.
    BoiteAbsente,
    /// Le contrat n'a pas de sortie.
    SortieAbsente,
    /// Le numero d'ordre est trop petit.
    OrdreTropPetit,
    /// L'annule et remplace est hors delai.
    AnnuleRemplaceHorsDelai,
    /// L'exercice est clos.
    ExerciceClos,
    /// Plusieurs sauvegardes conviennent.
    SauvegardeAmbigue,
    /// Aucune sauvegarde.
    SauvegardeAbsente,
    /// Le dossier n'est pas vide.
    DossierNonVide,
    /// Un engagement est en saisie.
    EngagementEnSaisie,
    /// Le logiciel s'est arrete sur la route : un defaut, a signaler.
    DefautDuLogiciel,
    /// Le nom n'est celui d'aucune route.
    RouteInconnue,
    /// La demande ne se lit pas : ce n'est pas du JSON.
    DemandeIllisible,
    /// La page n'est pas reconnue (son jeton).
    NonAutorise,
    /// Le serveur de la fenetre refuse la requete (trop grosse, coupee).
    RequeteRefusee,
}

impl Classe {
    /// LE REFUS D'UN MOIS, pour l'etat qui lit ce mois parmi d'autres (`Echec::refus_du_mois`) : une case que la compagnie
    /// n'a pas dite, une valeur que le bareme n'a pas encore, un mois qui ne se lit pas (illisible, abime) ou qui ne se
    /// regularise pas. Il se dit sur ce mois et ne ferme pas les autres. Tout le reste remonte avec sa classe : une panne
    /// (le disque, un defaut du logiciel), une valeur a saisir de nouveau (`ValeurARedire`, que sa route demande), une
    /// forme, un calcul ou une piece que le moteur ne sait pas faire (qui part a l'editeur). Chaque classe est rangee ici,
    /// sans cas par defaut : une classe neuve ne compile pas tant qu'elle ne l'est pas. Ce n'est pas la nature d'un
    /// incident (`compagnie::incidents::nature_de`), qui repond a une autre question (part-il a l'editeur ?) : un barème
    /// sans valeur part a l'editeur et n'est pourtant que le refus de son mois ; un fichier absent ou le reseau coupe n'y
    /// partent pas et ne sont pourtant pas le refus d'un mois.
    pub const fn refuse_un_mois(self) -> bool {
        match self {
            Classe::Refuse
            | Classe::Manque
            | Classe::TauxAtmpAbsent
            | Classe::EffectifAbsent
            | Classe::BaremeSansValeur
            | Classe::ChapitreARecalculer
            | Classe::Illisible
            | Classe::Abime
            | Classe::SaisieIncomplete
            | Classe::CaseExigee
            | Classe::MoisNonRegularisable => true,
            Classe::MalFormee
            | Classe::FormeNonPortee
            | Classe::CalculImpossible
            | Classe::FichierAbsent
            | Classe::Disque
            | Classe::XmlIllisible
            | Classe::ArchiveIllisible
            | Classe::ArchiveNonLue
            | Classe::Reseau
            | Classe::DelaiDepasse
            | Classe::Coffre
            | Classe::CoffreIllisible
            | Classe::Organisme
            | Classe::DepotRefuse
            | Classe::Google
            | Classe::Courriel
            | Classe::CourrielAvecAvertissement
            | Classe::Filet
            | Classe::PreuveInsuffisante
            | Classe::AucunDocument
            | Classe::FicheRefusee
            | Classe::ValeurARedire
            | Classe::DsnDejaDeposee
            | Classe::RepetitionManquante
            | Classe::ModificationNonDeclarable
            | Classe::FabriqueRefus
            | Classe::VersionExigee
            | Classe::HorsDeLaVersion
            | Classe::DsnDeLAncienLogiciel
            | Classe::CompteursVerrouilles
            | Classe::AmorcageImpossible
            | Classe::ActeReelRefuse
            | Classe::ModeleIncomplet
            | Classe::EnvoiBride
            | Classe::CopieDeDeveloppement
            | Classe::EditionBridee
            | Classe::BoiteAbsente
            | Classe::SortieAbsente
            | Classe::OrdreTropPetit
            | Classe::AnnuleRemplaceHorsDelai
            | Classe::ExerciceClos
            | Classe::SauvegardeAmbigue
            | Classe::SauvegardeAbsente
            | Classe::DossierNonVide
            | Classe::EngagementEnSaisie
            | Classe::DefautDuLogiciel
            | Classe::RouteInconnue
            | Classe::DemandeIllisible
            | Classe::NonAutorise
            | Classe::RequeteRefusee => false,
        }
    }

    /// La classe d'un fichier que le disque refuse : absent, ou refuse.
    pub fn du_disque(e: &std::io::Error) -> Classe {
        match e.kind() {
            std::io::ErrorKind::NotFound => Classe::FichierAbsent,
            _ => Classe::Disque,
        }
    }
}

impl std::fmt::Display for Classe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.nom())
    }
}

/// LA CLASSE D'UN ECHEC NOTE en memoire : la classe d'un refus classe, un refus ordinaire, ou une panique. Elle
/// s'ecrit (`Display`) par le nom de la classe, `-` pour un refus ordinaire, `panique` : ce que le diagnostic montre.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClasseNotee {
    Classe(Classe),
    Ordinaire,
    Panique,
}

impl ClasseNotee {
    /// La classe notee d'un refus : la sienne, ou un refus ordinaire (`None`).
    pub fn du_refus(classe: Option<Classe>) -> ClasseNotee {
        match classe {
            Some(c) => ClasseNotee::Classe(c),
            None => ClasseNotee::Ordinaire,
        }
    }
}

impl std::fmt::Display for ClasseNotee {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClasseNotee::Classe(c) => f.write_str(c.nom()),
            ClasseNotee::Ordinaire => f.write_str("-"),
            ClasseNotee::Panique => f.write_str("panique"),
        }
    }
}

/// UN REFUS : sa classe (`None` pour un refus ordinaire), sa phrase, en mots, pour l'ecran, ce qu'il porte a part
/// (`APart` : un lieu, ou la forme de la couche qui refuse), dans sa forme, jamais dans la phrase, et ou il est ne
/// (`Naissance`), qui voyage avec lui jusqu'a l'incident. Il ne se construit que par ses constructeurs (`refus`,
/// `refus_avec`, `erreur`, `noter_et`, ceux de ce module) : seuls eux font une `Naissance`, et ils la notent
/// (`noter_echec`). Le meme refus reformule ou reclasse (`..e`) garde la sienne.
#[derive(Debug, Clone)]
pub struct Echec {
    pub classe: Option<Classe>,
    /// SA PHRASE, QUI SAIT CE QU'ELLE CITE (`forme::PhraseQuiCite`) : la personne la lit entiere (elle se lit comme un
    /// `String`), l'editeur la recoit masquee (`PhraseQuiCite::masquee`). Aucun texte compose ne s'y met sans dire ce
    /// qu'il cite (`cite!`, `refus!`).
    pub phrase: crate::forme::PhraseQuiCite,
    pub a_part: Option<APart>,
    pub ne: Naissance,
}

/// OU ET QUAND UN ECHEC EST NE : l'endroit du code que `#[track_caller]` donne a son constructeur, l'instant et le fil.
/// L'incident d'un refus le lit sur l'echec meme (`incidents::genre_d_un_refus`, `diagnostic::trace_du_refus`), sans
/// le chercher. Il ne se fait que dans le socle (`Naissance::ici`), par les constructeurs d'un echec.
#[derive(Debug, Clone)]
pub struct Naissance {
    ou: &'static std::panic::Location<'static>,
    t: u64,
    fil: String,
}

impl Naissance {
    /// L'endroit de l'appelant du constructeur (`#[track_caller]` jusqu'a lui), maintenant, sur ce fil.
    #[track_caller]
    pub(crate) fn ici() -> Naissance {
        Naissance { ou: std::panic::Location::caller(), t: maintenant_ms(), fil: fil_courant() }
    }

    /// Son `fichier:ligne`, a partir de la crate qui le porte (`endroit_lisible`) : ce que dit la trace.
    pub fn endroit(&self) -> String {
        endroit_lisible(&format!("{}:{}", self.ou.file(), self.ou.line()))
    }

    /// Son fichier seul, a partir de la crate qui le porte (« envois/src/transport.rs ») : ce que dit le genre d'un
    /// incident, qui ne change pas quand une ligne bouge dans le fichier.
    pub fn fichier(&self) -> String {
        endroit_lisible(self.ou.file())
    }

    /// L'instant ou il est ne, en millisecondes.
    pub fn t(&self) -> u64 {
        self.t
    }

    /// Le fil ou il est ne, tel que la memoire le nomme (`fil_courant`).
    pub fn fil(&self) -> &str {
        &self.fil
    }
}

/// Le resultat d'une fonction qui peut refuser.
pub type R<T> = Result<T, Echec>;

/// UN REFUS SE DIT, HORS DE SA PHRASE, MASQUE : c'est ce qu'une lecture de serde (`try_from`) recoit de lui, et rien d'un
/// `Display` ne part en clair. Dans une saisie, la lecture reprend la phrase entiere, et ce qu'elle cite
/// (`forme::refus_qui_cite`) ; la personne la lit par `dite`, et seulement par elle.
impl std::fmt::Display for Echec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::forme::retenir_le_refus_citant(&self.phrase);
        f.write_str(self.phrase.masquee().texte())
    }
}

impl Echec {
    /// La classe du refus telle que le journal et les incidents la notent : un refus ordinaire (`None`) s'y nomme
    /// `Exception`.
    pub fn classe_notee(&self) -> &'static str {
        classe_notee(self.classe)
    }

    /// CE REFUS DIT-IL UNE CHOSE QUE LA COMPAGNIE N'A PAS ENCORE DITE (une case d'une fiche, l'effectif, le taux AT/MP,
    /// une saisie pas finie, un refus ordinaire du metier), et non une panne (le disque, un fichier livre, une valeur
    /// illisible, un calcul impossible) ? Une route qui lit rend le premier a sa place, dans sa reponse, et laisse
    /// remonter la seconde : regarder n'est jamais refuse, une panne ne se deguise pas en manque. Un fichier de la
    /// compagnie abime (`Classe::Abime`) se rend aussi a sa place : il ne ferme que ce qui le lit.
    pub fn dit_un_manque(&self) -> bool {
        matches!(self.classe, None | Some(Classe::Abime | Classe::Refuse | Classe::Manque | Classe::TauxAtmpAbsent | Classe::EffectifAbsent | Classe::SaisieIncomplete | Classe::CaseExigee | Classe::BaremeSansValeur | Classe::ChapitreARecalculer))
    }

    /// EST-CE LE REFUS D'UN MOIS, que l'etat qui le lit pour son compte (les paies d'un mois, ses ecritures) dit sur ce
    /// mois et met de cote (`Classe::refuse_un_mois`) ? Un refus sans classe l'est aussi. Le reste remonte avec sa classe.
    pub fn refuse_un_mois(&self) -> bool {
        self.classe.is_none_or(Classe::refuse_un_mois)
    }

    /// CE QUE DIT LE REFUS D'UN MOIS A L'ETAT QUI LE LIT POUR SON COMPTE : un refus ordinaire (`Classe::Refuse`), que
    /// l'etat dit sur ce mois ou met de cote (`refuse_un_mois`) ; tout autre echec reste ce qu'il est et remonte avec sa
    /// classe (une panne, une valeur a saisir de nouveau, un defaut qui part a l'editeur).
    pub fn refus_du_mois(self) -> Echec {
        match self.refuse_un_mois() {
            true => self.reclasser(Classe::Refuse),
            false => self,
        }
    }

    /// CE REFUS S'ECRIT-IL A LA PLACE DE LA PAGE D'UN CHAPITRE (`engagement::paies::RefusDuChapitre`) ? Une case que la
    /// compagnie n'a pas dite (`manque_une_case`), ou une valeur que le bareme livre n'a pas encore ce jour-la : la
    /// compagnie ou la mise a jour la donne, et le chapitre se recalcule alors. Le reste (un refus sans classe, une panne)
    /// remonte.
    pub fn refuse_un_chapitre(&self) -> bool {
        self.manque_une_case() || matches!(self.classe, Some(Classe::BaremeSansValeur | Classe::ChapitreARecalculer))
    }

    /// LE DISQUE A-T-IL REFUSE UN FICHIER (ne pas l'ouvrir, ne pas le lire : `fichiers::panne`, `du_disque`) ? Une panne,
    /// a la difference d'un fichier lu dont le contenu ne se lit pas (abime, sans classe) : une lecture qui met de cote
    /// ce qui ne se lit pas la laisse remonter.
    pub fn vient_du_disque(&self) -> bool {
        matches!(self.classe, Some(Classe::Disque | Classe::FichierAbsent))
    }

    /// CE REFUS DIT-IL UNE CASE QUE LA COMPAGNIE N'A PAS ENCORE DITE (une case d'une fiche, l'effectif, le taux AT/MP,
    /// une saisie pas finie) ? Plus etroit que `dit_un_manque` : un refus ordinaire (sans classe, `Refuse`) peut dire une
    /// donnee livree qui manque ou un bareme incomplet, une panne qu'aucune case ne repare. Ce qui met une chose de cote
    /// pour lire le reste (`engagement::etats::PaieDeCote`) ne met de cote que ceci ; le reste remonte.
    pub fn manque_une_case(&self) -> bool {
        matches!(self.classe, Some(Classe::Manque | Classe::CaseExigee | Classe::TauxAtmpAbsent | Classe::EffectifAbsent | Classe::SaisieIncomplete))
    }

    /// LE MEME REFUS, SA PHRASE RECOMPOSEE PAR `f` (« <ce qu'on faisait> : <la phrase> », `cite!`) : `f` recoit la place
    /// de l'ancienne phrase (`forme::A_CITER`), qu'elle cite comme toute valeur, et l'ancienne y revient telle qu'elle
    /// est, mots et citations (`PhraseQuiCite::a_la_place`). Sa classe et ce qu'il porte a part restent, l'endroit ou il
    /// est ne aussi.
    pub fn reformuler(self, f: impl FnOnce(&str) -> crate::forme::PhraseQuiCite) -> Echec {
        let phrase = f(crate::forme::A_CITER).a_la_place(crate::forme::A_CITER, &self.phrase);
        Echec { phrase, ..self }
    }

    /// Le meme refus, rendu dans la classe `classe` : sa phrase, ce qu'il porte a part et l'endroit ou il est ne restent.
    pub fn reclasser(self, classe: Classe) -> Echec {
        Echec { classe: Some(classe), ..self }
    }

    /// Le refus tel qu'un terminal le dit : sa phrase, puis, sur la ligne suivante, ce qu'il porte a part, en objet.
    pub fn en_lignes(&self) -> String {
        match &self.a_part {
            Some(a) => format!("{}\n{}", self.phrase.dite_ici(), crate::ecriture::json_en_ligne(a)),
            None => self.phrase.dite(),
        }
    }

    /// Le meme, tel qu'il part a l'editeur (un incident, le fil) : sa phrase masquee (`PhraseQuiCite::masquee`), et ce
    /// qu'il porte a part masque par ses types (`masque::DetailMasque`).
    pub fn en_lignes_masquees(&self) -> crate::forme::PhraseMasquee {
        let phrase = self.phrase.masquee();
        match &self.a_part {
            Some(a) => phrase.puis_mots("\n").puis_detail(&crate::masque::DetailMasque::de(a)),
            None => phrase,
        }
    }

    /// Le meme refus, survenu en lisant le fichier `chemin` : son chemin va a part, s'il n'en porte pas deja un. Un refus
    /// qui porte la forme de sa couche (`APart::Forme`) la garde telle quelle : elle dit ce que sa couche veut dire.
    pub fn au_fichier(mut self, chemin: &std::path::Path) -> Echec {
        let chemin = || Some(chemin.to_string_lossy().into_owned());
        match &mut self.a_part {
            None => self.a_part = Some(APart::Lieu(Lieu { chemin: chemin(), ..Lieu::default() })),
            Some(APart::Lieu(a)) => a.chemin = a.chemin.take().or_else(chemin),
            Some(APart::Forme(_)) | Some(APart::Case(_)) => {}
        }
        self
    }

    /// LA FORME `T` QU'IL PORTE A PART, s'il en porte une de ce type (`APart::forme`) : la couche qui la connait la reprend
    /// typee. Une autre forme, un lieu, une case ou rien : aucune.
    pub fn forme_a_part<T: std::any::Any>(&self) -> Option<&T> {
        self.a_part.as_ref().and_then(APart::forme_typee)
    }

    /// LE STATUT HTTP D'UN TIERS QUI A REPONDU, s'il est la panne d'un tiers (`PanneDUnTiers`) qui en porte un : le seul
    /// statut d'un echec, que lisent la releve, la sauvegarde et le refus d'une route.
    pub fn statut_du_tiers(&self) -> Option<u16> {
        self.forme_a_part::<PanneDUnTiers>().and_then(|p| p.statut)
    }

    /// LA CASE D'UNE SAISIE QUI LE FAIT, s'il est le refus d'une saisie a l'une de ses cases (`forme::lire_saisie`).
    pub fn case_refusee(&self) -> Option<&CaseRefusee> {
        match &self.a_part {
            Some(APart::Case(c)) => Some(c),
            Some(APart::Lieu(_)) | Some(APart::Forme(_)) | None => None,
        }
    }
}

/// CE QUI NE SE LIT PAS NE FERME PAS UNE LECTURE (« Le logiciel est doux » : une route qui lit repond avec ce qu'elle
/// sait) : une lecture qui refuse rend `None`, et ce qui en a besoin ne se dit pas ; seul le disque qui refuse remonte
/// (`Echec::vient_du_disque`, que la porte pose). Le fichier qui ne se lit pas se dit avec sa phrase la ou il se regarde
/// (le mois, `routes::ouverture::bilan_des_mois`).
pub fn de_cote<T>(r: R<T>) -> R<Option<T>> {
    Ok(ou_son_refus(r)?.ok())
}

/// La meme lecture, qui garde son refus entier (sa classe, sa phrase, ce qu'il porte a part) pour le dire sur la chose
/// qui ne se lit pas ; seul le disque qui refuse remonte, comme `de_cote`.
pub fn ou_son_refus<T>(r: R<T>) -> R<Result<T, Echec>> {
    match r {
        Ok(t) => Ok(Ok(t)),
        Err(e) if e.vient_du_disque() => Err(e),
        Err(e) => Ok(Err(e)),
    }
}

/// UN REFUS ORDINAIRE, en une phrase qui sait ce qu'elle cite (des mots ecrits dans le code, ou `cite!` : un texte
/// compose, un `String`, ne s'y met pas), son endroit note.
#[track_caller]
pub fn refus(phrase: impl Into<crate::forme::PhraseQuiCite>) -> Echec {
    noter_et(None, phrase)
}

/// UN REFUS ORDINAIRE QUI PORTE QUELQUE CHOSE A PART : sa phrase se lit a l'ecran, en mots ; ce qui n'est pas fait pour
/// l'ecran (le chemin d'un fichier, la cle d'une donnee, le nom d'un fichier livre, ce que le systeme a dit) va dans
/// `a_part` (un `Lieu`, ou la forme de la couche qui refuse, `APart::forme`), que la reponse de la route rend a cote de
/// la phrase.
#[track_caller]
pub fn refus_avec(phrase: impl Into<crate::forme::PhraseQuiCite>, a_part: impl Into<APart>) -> Echec {
    Echec { a_part: Some(a_part.into()), ..noter_et(None, phrase) }
}

/// Un refus ordinaire qui nomme un dossier ou un fichier : la phrase en mots, le chemin a part (`chemin`).
#[track_caller]
pub fn au_chemin(phrase: impl Into<crate::forme::PhraseQuiCite>, chemin: &std::path::Path) -> Echec {
    refus_avec(phrase, Lieu { chemin: Some(chemin.to_string_lossy().into_owned()), ..Lieu::default() })
}

/// La classe d'un refus telle que le journal et les incidents la notent : un refus ordinaire (`None`) s'y nomme
/// `Exception`.
pub fn classe_notee(classe: Option<Classe>) -> &'static str {
    match classe {
        Some(c) => c.nom(),
        None => "Exception",
    }
}

/// Un echec de classe `classe`, son endroit note.
#[track_caller]
pub fn erreur(classe: Classe, phrase: impl Into<crate::forme::PhraseQuiCite>) -> Echec {
    noter_et(Some(classe), phrase)
}

/// UN REFUS RELU (un refus ecrit dans un fichier, `engagement::paies::RefusDuChapitre`) : il est ne la ou il se relit, et
/// ne se note pas en memoire (`noter_echec`) : il n'est pas arrive maintenant, et sa trace ne dit rien. Sa phrase relue
/// ne dit plus ce qu'elle citait : elle est citee tout entiere (`PhraseQuiCite::citee`).
#[track_caller]
pub fn relu(classe: Option<Classe>, phrase: impl Into<String>, a_part: Option<APart>) -> Echec {
    Echec { classe, phrase: crate::forme::PhraseQuiCite::citee(phrase), a_part, ne: Naissance::ici() }
}

/// Un echec de classe quelconque (`None` : un refus ordinaire), son endroit note comme pour `erreur`. La memoire des
/// echecs, qui part a l'editeur avec un incident, garde sa phrase masquee (`PhraseQuiCite::masquee`).
#[track_caller]
pub fn noter_et(classe: Option<Classe>, phrase: impl Into<crate::forme::PhraseQuiCite>) -> Echec {
    let phrase = phrase.into();
    let ne = Naissance::ici();
    let message = phrase.masquee().coupee(300);
    garder(Echoue { t: ne.t, fil: ne.fil.clone(), ou: ne.endroit(), classe: ClasseNotee::du_refus(classe), message });
    Echec { classe, phrase, a_part: None, ne }
}

// ===================================================================================================== la memoire

/// La fenetre de la memoire : les trois minutes d'avant.
pub const FENETRE_MS: u64 = 180_000;
/// Au plus tant d'echecs gardes.
const ECHECS_MAX: usize = 80;

/// Un echec note : quand, sur quel fil, ou dans le code (`endroit_lisible`), sa classe et le debut de sa phrase.
#[derive(Clone, Debug)]
pub struct Echoue {
    pub t: u64,
    pub fil: String,
    pub ou: String,
    pub classe: ClasseNotee,
    pub message: crate::forme::PhraseMasquee,
}

fn les_echecs() -> &'static Mutex<VecDeque<Echoue>> {
    static E: OnceLock<Mutex<VecDeque<Echoue>>> = OnceLock::new();
    E.get_or_init(|| Mutex::new(VecDeque::new()))
}


/// Le fil courant, tel que la memoire le nomme.
pub fn fil_courant() -> String {
    let t = std::thread::current();
    match t.name() {
        Some(n) => format!("{} {:?}", n, t.id()),
        None => format!("{:?}", t.id()),
    }
}

/// Un echec vient d'etre construit : son endroit dans le code, garde en memoire (les 80 derniers, trois minutes). La
/// memoire part a l'editeur avec un incident : elle garde la phrase masquee (`PhraseQuiCite::masquee`).
#[track_caller]
pub fn noter_echec(classe: Option<Classe>, message: &crate::forme::PhraseQuiCite) {
    let l = std::panic::Location::caller();
    noter_echec_a(&format!("{}:{}", l.file(), l.line()), ClasseNotee::du_refus(classe), message);
}

/// Un echec ne a l'endroit `ou` (une panique donne le sien), garde en memoire comme `noter_echec`, sa phrase masquee.
pub fn noter_echec_a(ou: &str, classe: ClasseNotee, message: &crate::forme::PhraseQuiCite) {
    garder(Echoue {
        t: maintenant_ms(),
        fil: fil_courant(),
        ou: endroit_lisible(ou),
        classe,
        message: message.masquee().coupee(300),
    });
}

/// L'echec `e` garde en memoire (les 80 derniers, trois minutes).
fn garder(e: Echoue) {
    let mut l = echecs_notes();
    while l.len() >= ECHECS_MAX || l.front().is_some_and(|x| x.t + FENETRE_MS < e.t) {
        l.pop_front();
    }
    l.push_back(e);
}

/// Les echecs notes, du plus ancien au plus recent.
pub fn echecs_notes() -> MutexGuard<'static, VecDeque<Echoue>> {
    crate::memoire::tenu(les_echecs())
}

/// UN ENDROIT DU CODE, TEL QU'IL SE LIT PAREIL SUR CHAQUE MACHINE QUI A COMPILE : le chemin que le compilateur donne
/// (`std::panic::Location::file`) est relatif sur un poste, absolu sur une autre machine
/// (« /home/runner/…/atelier/sources/engagement/src/etats.rs », « C:\…\engagement\src\etats.rs ») ; il se lit en
/// barres droites et a partir du dossier de sa crate, celui qui precede son dernier `src/`
/// (« engagement/src/etats.rs:1260 »).
fn endroit_lisible(ou: &str) -> String {
    let ou = ou.replace('\\', "/");
    match ou.rfind("/src/") {
        Some(i) => match ou[..i].rfind('/') {
            Some(j) => ou[j + 1..].to_string(),
            None => ou,
        },
        None => ou,
    }
}

// ============================================================================================ ce qui va a part

/// CE QU'UN REFUS PORTE A PART, ecrit sans etiquette : l'objet rendu est celui de la variante. Un `Lieu` (un chemin, un
/// fichier, une cle, ce qui a ete lu), ou la forme que declare la couche qui refuse (l'etat d'un depot, les anomalies
/// d'une fiche, l'archive alteree), gardee typee jusqu'a la porte, qui l'ecrit une fois ; personne ne la relit. Ou la case
/// d'une saisie qui se refuse (`CaseRefusee`), dont la route fait sa phrase.
#[derive(Clone, serde::Serialize)]
#[serde(untagged)]
pub enum APart {
    Lieu(Lieu),
    Forme(#[serde(serialize_with = "forme_ecrite")] std::sync::Arc<dyn FormeAPart>),
    Case(CaseRefusee),
}

/// UNE CASE D'UNE SAISIE QUI SE REFUSE (`forme::lire_saisie`, la charge d'une route) : sa case, la ou la faute est ; son
/// chemin dans la saisie et pourquoi, ecrits a part (`cle`, `detail`). La route en fait sa phrase (`forme::case_refusee`),
/// la case nommee comme sa fiche la montre.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CaseRefusee {
    #[serde(skip)]
    pub case: CaseDeLaSaisie,
    /// Le chemin de la case dans la saisie : des noms de champ et des rangs, en clair vers l'editeur.
    #[serde(serialize_with = "crate::masque::en_clair")]
    pub cle: String,
    /// Pourquoi, ce qui a ete tape cite a sa place : la personne le lit entier (la phrase que la route en fait), et il
    /// s'ecrit masque.
    #[serde(serialize_with = "phrase_masquee")]
    pub detail: crate::forme::PhraseQuiCite,
    /// La case est ecrite vide (nulle, ou un texte blanc : `forme::Objet::ecrite_vide`) : si la forme l'exige, la
    /// personne ne l'a pas remplie (`routes::case_nommee`).
    #[serde(skip)]
    pub ecrite_vide: bool,
}

/// Une phrase qui sait ce qu'elle cite s'ecrit masquee (`PhraseQuiCite::masquee`).
fn phrase_masquee<S: serde::Serializer>(p: &crate::forme::PhraseQuiCite, s: S) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(&p.masquee(), s)
}

/// LA CASE D'UNE SAISIE OU UNE FAUTE EST : la cle de la saisie qui la porte, ou la case que nomme le changement qui la
/// porte (`{"case": "salaire_mensuel", "valeur": …}`, la carte).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaseDeLaSaisie {
    Cle(String),
    DUnChangement(String),
}

impl APart {
    /// Ce que porte a part la couche qui refuse, dans sa forme declaree.
    pub fn forme(f: impl serde::Serialize + Send + Sync + 'static) -> APart {
        APart::Forme(std::sync::Arc::new(f))
    }

    /// LA FORME `T`, si c'en est une de ce type (`APart::forme`) : la couche qui la connait la reprend typee. Une autre
    /// forme, un lieu ou une case : aucune.
    pub fn forme_typee<T: std::any::Any>(&self) -> Option<&T> {
        match self {
            APart::Forme(f) => {
                let quelconque: &dyn std::any::Any = f.as_ref();
                quelconque.downcast_ref::<T>()
            }
            APart::Lieu(_) | APart::Case(_) => None,
        }
    }

    /// Le lieu que le refus porte a part, s'il en porte un.
    pub fn lieu(&self) -> Option<&Lieu> {
        match self {
            APart::Lieu(l) => Some(l),
            APart::Forme(_) | APart::Case(_) => None,
        }
    }
}

impl From<Lieu> for APart {
    fn from(l: Lieu) -> APart {
        APart::Lieu(l)
    }
}

/// Une forme d'une couche, ecrite telle qu'elle se declare.
fn forme_ecrite<S: serde::Serializer>(f: &std::sync::Arc<dyn FormeAPart>, s: S) -> Result<S::Ok, S::Error> {
    let ecrite: &dyn erased_serde::Serialize = f.as_ref();
    erased_serde::serialize(ecrite, s)
}

/// LA FORME QU'UNE COUCHE MET A PART D'UN REFUS (`APart::forme`) : elle s'ecrit telle qu'elle se declare, et la couche
/// au-dessus qui connait son type la reprend telle quelle (`Echec::forme_a_part`), sans la relire.
pub trait FormeAPart: erased_serde::Serialize + std::any::Any + Send + Sync {}

impl<T: serde::Serialize + std::any::Any + Send + Sync> FormeAPart for T {}

impl std::fmt::Debug for APart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            APart::Lieu(l) => f.debug_tuple("Lieu").field(l).finish(),
            APart::Forme(_) => f.debug_tuple("Forme").field(&crate::ecriture::json_en_ligne(self)).finish(),
            APart::Case(c) => f.debug_tuple("Case").field(c).finish(),
        }
    }
}

/// CE QUE LE SOCLE MET A PART D'UN REFUS : le chemin d'un fichier, le fichier livre ou de la compagnie qu'il vise
/// (relatif a sa racine : un nom, un chemin, un dossier), la cle d'une donnee, ce qui a ete lu ou ce que le systeme a
/// dit. Ce qui n'est pas dit ne s'ecrit pas. Il se relit avec le refus d'un chapitre qui le garde
/// (`engagement::paies::RefusDuChapitre`).
#[derive(Debug, Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lieu {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chemin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fichier: Option<crate::fichiers::CheminRelatif>,
    /// La cle d'une donnee (un nom de champ, son chemin dans la forme, une variable du poste) : un mot du logiciel, en
    /// clair vers l'editeur (`masque::en_clair`).
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "crate::masque::en_clair")]
    pub cle: Option<String>,
    /// Ce qui a ete lu, ou ce que le systeme a dit : en clair, sauf ce que son type dit personnel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<crate::forme::PhraseMasquee>,
}

/// UNE PANNE D'UN TIERS (un organisme, Google, le serveur de l'editeur), ce qu'elle porte a part (`APart::forme`) : ce
/// qu'il a dit ou ce que le systeme en a dit (`detail`), et son statut HTTP quand il a repondu. Elle voyage avec
/// l'echec jusqu'au refus de la route, ou le journal des incidents la lit (`routes::filet::RefusANoter`).
#[derive(Debug, Clone, serde::Serialize)]
pub struct PanneDUnTiers {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<crate::forme::PhraseMasquee>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statut: Option<u16>,
}

impl PanneDUnTiers {
    /// LA REPONSE D'UN TIERS DIT-ELLE QUELQUE CHOSE DU LOGICIEL ? Il a repondu (un `statut`), et ce n'est pas une erreur
    /// de son service (5xx) : un tiers injoignable ou en panne ne dit rien du logiciel, la veille le reessaie seule, et
    /// un tiers en panne ne fait pas un incident a chaque passage. Le seul critere, pour la releve
    /// (`envois::suites::Suites::panne`) comme pour le refus d'une route.
    pub fn statut_parlant(statut: Option<u16>) -> bool {
        statut.is_some_and(|c| !PanneDUnTiers::erreur_de_son_service(c))
    }

    /// Le statut `statut` dit-il une erreur du service du tiers (5xx) ?
    pub fn erreur_de_son_service(statut: u16) -> bool {
        (500..=599).contains(&statut)
    }

    /// Cette panne dit-elle quelque chose du logiciel (`statut_parlant`) ?
    pub fn dit_quelque_chose_du_logiciel(&self) -> bool {
        PanneDUnTiers::statut_parlant(self.statut)
    }
}

/// UN FICHIER QUE LE DISQUE REFUSE (absent, interdit, illisible, mal forme) : la phrase dit ce qui arrive, en mots ; le
/// chemin et la raison du systeme vont a part (`chemin`, `detail`). Un refus du moteur sur ce que le fichier porte (une
/// phrase, `String`) garde sa phrase, et le chemin va a part. LA PORTE DIT CE QUI EST ARRIVE : le disque qui refuse
/// d'ouvrir ou de lire (une erreur d'entree-sortie) est une panne, de sa classe (`Classe::du_disque` : `FichierAbsent`,
/// `Disque`), qui ne se deguise pas en manque (`Echec::dit_un_manque`) ; un fichier lu dont le contenu ne se lit pas (un
/// JSON coupe, un texte qui n'est pas de l'UTF-8) est abime (`Classe::Abime`), comme une forme que son type refuse.
#[track_caller]
pub fn du_disque<E: std::fmt::Display + 'static>(chemin: &std::path::Path, e: &E) -> Echec {
    let a_part = |detail: Option<crate::forme::PhraseMasquee>| Lieu { chemin: Some(chemin.to_string_lossy().into_owned()), detail, ..Lieu::default() };
    let e_ = e as &dyn std::any::Any;
    if let Some(phrase) = e_.downcast_ref::<String>() {
        return refus_avec(crate::forme::PhraseQuiCite::citee(phrase.as_str()), a_part(None));
    }
    const ABIME: &str = "Un fichier de la compagnie ne se lit pas : il est abîmé.";
    let io = e_.downcast_ref::<std::io::Error>().filter(|io| io.kind() != std::io::ErrorKind::InvalidData);
    let phrase = match io.map(std::io::Error::kind) {
        Some(std::io::ErrorKind::NotFound) => "Un fichier de la compagnie manque.",
        Some(std::io::ErrorKind::PermissionDenied) => "Le poste refuse l'accès à un fichier de la compagnie : un autre programme le tient peut-être ouvert.",
        Some(std::io::ErrorKind::StorageFull) => "Le disque est plein : un fichier de la compagnie ne s'écrit pas.",
        Some(_) => "Le disque refuse un fichier de la compagnie.",
        None => ABIME,
    };
    let echec = refus_avec(phrase, a_part(Some(crate::forme::PhraseMasquee::de_l_erreur(e))));
    match io {
        Some(io) => echec.reclasser(Classe::du_disque(io)),
        None => echec.reclasser(Classe::Abime),
    }
}

/// UNE DONNEE QUI NE SE LIT PAS LA OU ELLE DEVRAIT : `quoi` la dit en mots (« Une paie écrite ne se relit pas. ») ; la cle
/// et ce qui a ete lu vont a part (`cle`, `detail`).
#[track_caller]
pub fn a_la_cle(quoi: impl Into<crate::forme::PhraseQuiCite>, cle: &str, detail: impl crate::forme::Citable) -> Echec {
    let detail = crate::cite!("{}", detail).masquee();
    refus_avec(quoi, Lieu { cle: Some(cle.to_string()), detail: Some(detail).filter(|d| !d.texte().is_empty()), ..Lieu::default() })
}

/// UNE DONNEE LIVREE AVEC LE LOGICIEL QUI MANQUE OU NE SE LIT PAS (un referentiel de `donnees/`) : rien que la compagnie
/// puisse corriger ; le fichier et la cle vont a part.
#[track_caller]
pub fn livree(fichier: &crate::fichiers::CheminRelatif, cle: &str) -> Echec {
    refus_avec(LIVREE, Lieu { fichier: Some(fichier.clone()), cle: Some(cle.to_string()), ..Lieu::default() })
}

/// La meme donnee livree, et ce qui la situe en mots, qui n'est pas un chemin (`detail` : la convention et l'article,
/// la table qu'elle est).
#[track_caller]
pub fn livree_dite(fichier: &crate::fichiers::CheminRelatif, cle: &str, detail: impl crate::forme::Citable) -> Echec {
    let detail = crate::cite!("{}", detail);
    refus_avec(LIVREE, Lieu { fichier: Some(fichier.clone()), cle: Some(cle.to_string()), detail: Some(detail.masquee()), ..Lieu::default() })
}

/// La phrase du refus d'une donnee livree (`livree`).
pub const LIVREE: &str = "Une donnée livrée avec le logiciel manque ou ne se lit pas : le signaler au développeur.";

/// UNE DEMANDE MAL FORMEE : la charge d'une route n'a pas, a `cle`, ce qu'il faut (`attendu` : « un texte », « une
/// liste »). La cle va a part.
#[track_caller]
pub fn charge(cle: &str, attendu: &str) -> Echec {
    self::cle(crate::cite!("La demande est mal formée : {} est attendu.", attendu), cle)
}

/// Un refus en mots, et la cle de la donnee qu'il vise, a part.
#[track_caller]
pub fn cle(phrase: impl Into<crate::forme::PhraseQuiCite>, cle: &str) -> Echec {
    refus_avec(phrase, Lieu { cle: Some(cle.to_string()), ..Lieu::default() })
}

/// Une paie ecrite (ce que la validation d'un engagement a garde) qui ne se relit pas : la cle va a part (`a_la_cle`).
pub const PAIE_ILLISIBLE: &str = "Une paie écrite ne se relit pas : revalider l'engagement.";

/// UNE PAIE ECRITE QUI NE SE RELIT PAS, a la cle `cle` : une panne (`Classe::Illisible`), pas une case que la compagnie
/// aurait a dire (`Echec::dit_un_manque`).
#[track_caller]
pub fn paie_illisible(cle: &str) -> Echec {
    self::cle(PAIE_ILLISIBLE, cle).reclasser(Classe::Illisible)
}

/// UN FICHIER DE LA COMPAGNIE QUI NE PORTE PAS CE QU'IL DEVRAIT (une forme inattendue) : la phrase en mots, le chemin et ce
/// qui ne va pas a part.
#[track_caller]
pub fn abime(chemin: &std::path::Path, detail: impl crate::forme::Citable) -> Echec {
    refus_avec(
        "Un fichier de la compagnie ne se lit pas : il est abîmé.",
        Lieu { chemin: Some(chemin.to_string_lossy().into_owned()), detail: Some(crate::cite!("{}", detail).masquee()), ..Lieu::default() },
    )
    .reclasser(Classe::Abime)
}
