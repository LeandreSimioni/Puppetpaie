//! L'ECRAN QU'UNE ROUTE REND (`catalogue::Ecran::Rendu`), tel qu'on le voit et le saisit : ce qu'il dit en tete, ses
//! rangs (chacun son titre, ce qu'il dit, sa pastille, ce qui s'y regarde et ses gestes), ses cases, l'historique de ses
//! cases datees et le geste qui les enregistre. La page le pose tel quel (`js/avance.js`, `poserLEcranRendu`) ; qui lit
//! la reponse en ligne de commande voit la meme chose.

use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::catalogue::{Affiche, Route};
use crate::fiches::{CaseDeLaFiche, HistoireDUneCase};
use crate::imprevus::GesteDeRoute;
use crate::ouverture::DocumentMontre;
use crate::{Encart, SansCharge};
use droit::fiche::CaseDeFiche;
use socle::ecran::Pastille;
use socle::ecriture::ValeurDeCase;

/// Ce que dit la zone ou l'on depose des fichiers, la meme partout (`.depot`) : l'import, et les pages du site.
pub(crate) const GLISSER_OU_CLIQUER: &str = "Glissez-les ici, ou cliquez pour les choisir.";

/// CE QUE LA PAGE FAIT DE LA REPONSE D'UN GESTE, dit par la route (`page_ensuite`) : la page ne le devine pas a la forme de la
/// reponse, elle suit ce mot ; qui lit la reponse en ligne de commande le lit de meme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApresLeGeste {
    /// La reponse porte un ecran (`EcranRendu`) : il se pose a la place de celui ou le geste s'est fait.
    PoserLEcran,
    /// L'ecran ou le geste s'est fait se relit (la route qui rend sa place).
    Relire,
    /// La compagnie que la reponse nomme (`ouvrir`) s'ouvre.
    Ouvrir,
    /// La page se relit entiere : la compagnie ouverte s'est fermee le temps du geste et revient changee (« Prendre la
    /// main » a recupere le Drive) ; l'accueil, ses conditions d'utilisation acceptees, montre ses compagnies.
    Rouvrir,
    /// L'ecran ou le geste s'est fait reste tel qu'il est (l'apercu d'un modele de contrat : le fichier ecrit se propose).
    Garder,
    /// La reponse porte un ecran (`EcranRendu` : l'etat exporte, son tableau) : il se pose sous les gestes de l'ecran ou
    /// le geste s'est fait, qui reste tel qu'il est, ses cases comprises ; le geste suivant le remplace.
    PoserDessous,
    /// La reponse porte un ecran (`EcranRendu` : le compte rendu de l'import) : la boite ou le geste s'est fait se ferme, et
    /// il se pose sur la page qui l'avait ouverte.
    PoserSurLaPage,
}

/// UN GESTE QUI N'A PAS FINI (une fictive qui se telecharge, un depot dont le retour est attendu) : il se refait, avec la
/// meme charge, dans `relire_ms` ; ce qui suit l'avancement le montre. Il se pose a plat dans la reponse
/// (`#[serde(flatten)]`) : `page_ensuite`, qui dit « attendre », et son delai, toujours ensemble.
#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct Attente {
    page_ensuite: Attendre,
    relire_ms: u64,
}

/// Le mot d'une attente (`page_ensuite`).
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Attendre {
    Attendre,
}

impl Attente {
    /// Le geste se refait dans `relire_ms`.
    pub(crate) fn dans(relire_ms: u64) -> Attente {
        Attente { page_ensuite: Attendre::Attendre, relire_ms }
    }

    /// Dans combien de temps il se refait.
    pub(crate) fn relire_ms(&self) -> u64 {
        self.relire_ms
    }
}

/// UN GESTE QUI SE CONFIRME (une DSN reelle deja partie pour le mois, refusee ; un engagement dont un envoi est parti,
/// qu'on retire ou qu'on modifie ; un message urgent) : sa boite, son titre, ce qu'elle dit (`encarts`),
/// quand un terme vaut d'un autre jour, la case de ce jour (`jour`), le mot de passe du logiciel que « oui » demande
/// (`mot_de_passe`, quand la compagnie le demande aux actes reels), le choix par defaut (`non`, qui refait le geste la
/// case `cle` fausse quand `non_refait` le dit), et celui qui refait le meme geste, la case `cle` de sa charge vraie, ou
/// portant `valeur` (`oui`). En ligne de commande, on rappelle la route avec cette case.
/// Porte par un refus (la DSN deja partie), il se relit dans ce qu'il porte a part (`enveloppe::APart`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConfirmerLeGeste {
    pub(crate) titre: Cow<'static, str>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) encarts: Vec<Encart>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) jour: Option<JourDEffet>,
    pub(crate) non: Cow<'static, str>,
    pub(crate) oui: Cow<'static, str>,
    pub(crate) cle: Cow<'static, str>,
    /// CE QUE « OUI » PORTE SOUS `cle` (les avis qu'on a lus : `depot_acte::Anormal`) ; rien : vrai.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) valeur: Vec<String>,
    /// LE MOT DE PASSE DU LOGICIEL QUE « OUI » DEMANDE (un acte reel : le courriel urgent) : la boite le fait taper sous
    /// ce libelle, et « oui » le porte dans la charge (`motdepasse`) ; aucun : « oui » part sans lui.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) mot_de_passe: Option<Cow<'static, str>>,
    /// « NON » REFAIT LE GESTE, la case `cle` fausse (le message urgent part en ticket normal) ; faux : « non » ne fait rien.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) non_refait: bool,
}

/// LE JOUR D'OU VAUT CE QU'ON CONFIRME (un terme qui change en cours de mois) : d'ou il vaut, en une phrase (`dit`), et
/// sa case : son libelle, ce qu'elle montre d'abord (`propose`), la cle de la charge sous laquelle il part.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct JourDEffet {
    pub(crate) dit: String,
    pub(crate) libelle: Cow<'static, str>,
    pub(crate) propose: String,
    pub(crate) cle: Cow<'static, str>,
}

/// CE QU'UN ECRAN ATTEND (le compte rendu d'un test) : la route qui va le chercher et sa charge, et quand ; la page
/// l'appelle dans `relire_ms`, puis relit l'ecran, qui dit s'il attend encore. En ligne de commande, on l'appelle de meme.
#[derive(Debug, Serialize)]
pub(crate) struct AttenteDeLEcran<C> {
    pub(crate) route: Route,
    pub(crate) charge: C,
    pub(crate) relire_ms: u64,
}

/// UN ECRAN QU'UNE ROUTE REND : ce qu'il dit en tete (`encarts`), ses gestes de l'ecran entier, ses rangs dans l'ordre ou il les montre, ses cases
/// (`CaseDeLaFiche`, dessinees comme celles d'une fiche), l'historique de ses cases datees en mots, et le geste qui
/// enregistre ses cases ou ses coches (la page le montre avec elles). Ce qui est vide ne s'ecrit pas. `C` : la charge que l'ecran donne a ses
/// routes (ce qui designe la chose d'un rang a ses gestes et a ce qui s'y regarde, ou la charge du geste qui
/// enregistre) ; `K` : la cle de ses cases.
#[derive(Debug, Serialize)]
pub(crate) struct EcranRendu<C, K = CaseDeFiche> {
    /// A QUOI SERT CETTE PAGE de la Configuration, en une phrase courte : le « i » a cote de son nom, que le menu donne
    /// (`catalogue::PageAuMenu`) ; aucune : son nom suffit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) aide: Option<Cow<'static, str>>,
    /// Les textes qui fondent ce que dit ce « i », a cote de lui.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) lire: Vec<droit::source::TexteALire>,
    /// Ce que ce « i » a de plus a dire, qui ne vient que demande (`explication::LeI`) : comment s'y prendre sur cette page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) i: Option<crate::explication::LeI>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) encarts: Vec<Encart>,
    /// Les gestes de l'ecran entier, sous ce qu'il dit en tete (« Remettre les comptes livrés ») : ceux seulement que le
    /// moteur ouvre.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) gestes: Vec<GesteDeRoute<C>>,
    /// Les categories de ses faits, dans leur ordre, montrees ou non (l'Historique, `ligne_du_temps`) : sa route les prend en charge
    /// (`ordre`, `montrees`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) categories_au_choix: Vec<crate::ligne_du_temps::CategorieAuChoix>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) rangs: Vec<RangDeLEcran<C>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) cases: Vec<CaseDeLaFiche<K>>,
    /// Ses coches rangees par bloc (les metiers par famille, les rubriques citees), a la place de cases.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) coches_par_bloc: Option<CochesParBloc<C, K>>,
    /// Comment ses cases se montrent : en grille, comme une fiche ; ou en tableau.
    #[serde(skip_serializing_if = "DispositionDesCases::en_grille")]
    pub(crate) disposition: DispositionDesCases,
    /// Ses tableaux, sous ses rangs (le tableau de la charte, `socle::ecran::TableauRendu`) : ce qui se lit en colonnes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) tableaux: Vec<socle::ecran::TableauRendu>,
    /// Son fil, sous ses tableaux (la piece « fil » de la charte, `FilRendu`) : des messages et ce qui leur repond.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fil: Option<FilRendu<C>>,
    /// CE QUI VIENT APRES CE QU'IL MONTRE : le rang qui se deplie sur le reste d'une liste longue
    /// (`RangDeLEcran::les_autres`) ; les autres etats d'un besoin des exports, apres celui qui est ouvert. Aucun : tout
    /// est la.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) suite: Vec<RangDeLEcran<C>>,
    /// SES ARCHIVES, a la fin de ses rangs ; aucune : cet ecran n'archive rien.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) archives: Option<Archives<C>>,
    /// Ce qui se lit replie, sous ses tableaux : chaque depliant son titre et ses lignes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) replis: Vec<Depliant>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) historique: Vec<HistoireDUneCase>,
    /// CE QUE L'ECRAN OUVRE A COTE DE LUI, sans rien ecrire (« + un salarié » : une fiche neuve), chacun son bouton, sous ce
    /// qu'il dit en tete ; aucun : rien.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) ouvrir: Vec<Bouton<C>>,
    /// SES TUILES (l'accueil : une compagnie de ce poste chacune, et celle qui en ajoute une), sous ce qu'il dit en tete,
    /// dans l'ordre ou il les montre : celles d'un meme bloc, plus petites, viennent sous son titre. Aucune : rien.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) tuiles: Vec<TuileDeLEcran<C>>,
    /// CE QUI PARLE DU LOGICIEL LUI-MEME, et non de ce que l'ecran montre (l'accueil : ou il est sur ce poste, ses
    /// conditions d'utilisation), chacun sa lecture, qui s'ouvre en boite. Aucun : rien.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) sur_le_logiciel: Vec<Bouton<C>>,
    /// CE QU'IL POSE SOUS LUI, d'emblee : l'ecran que rend chaque autre lecture (le Drive, sous « D'où vient-elle ? » ; le
    /// cout de l'annee et les droits, sous l'en-tete d'une fiche), dans l'ordre, lus quand celui-ci se pose, et qui se
    /// relisent seuls apres leurs gestes. Aucune : rien.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) dessous: Vec<LectureDessous<C>>,
    /// CE QUE L'ECRAN FAIT EN SE MONTRANT : la route qu'il appelle sans charge quand il se pose (les reponses de
    /// l'editeur, lues en ouvrant « Un problème, une idée ? ») ; aucune : rien. En ligne de commande, on l'appelle
    /// apres avoir lu l'ecran.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) en_se_montrant: Option<Route>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) enregistrer: Option<EnregistrerLEcran<C>>,
    /// L'ECRAN SE RELIT A CHAQUE CASE CHANGEE (la boite d'un imprevu : ce qui est saisi ouvre d'autres cases) : sa route,
    /// appelee avec sa charge et ce que disent ses cases, chacune sous sa cle, le rend de nouveau, et la page le repose.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) se_relit_a_chaque_case: bool,
    /// CE QU'IL ATTEND (`AttenteDeLEcran`) ; rien : il n'attend rien.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) attendre: Option<AttenteDeLEcran<C>>,
}

/// LE FIL D'UN ECRAN (« Vos messages », dans « Un problème, une idée ? ») : son intitule, et chaque message, la question
/// posee et ce qui y repond. La page le dessine avec la piece « fil » de la charte (`dessinerLeFil`, `js/avance.js`) et
/// n'y decide rien : ce qui est neuf, c'est la route qui le dit.
///
/// Le fil d'un écran, la pièce « fil » de la charte : « Vos messages » de « Un problème, une idée ? ») : son intitulé,
/// chaque message sa question, son jour et ses gestes (`MessageDuFil`), et ce qui lui répond (`ReponseDuFil` : la réponse de
/// l'éditeur, son libellé, son jour, la pastille « Nouvelle » tant qu'elle n'est pas lue ; ou ce qui en tient lieu, «
/// Pas encore de réponse. » ; `routes::ecran::MessageDuFil` ; `routes::ecran::ReponseDuFil`.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct FilRendu<C> {
    pub(crate) intitule: &'static str,
    pub(crate) messages: Vec<MessageDuFil<C>>,
}

/// UN MESSAGE DU FIL : la question (son texte) et son jour, ce qui y repond, et ce qu'on peut faire de lui (« Supprimer »).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct MessageDuFil<C> {
    pub(crate) question: String,
    pub(crate) le: String,
    pub(crate) reponse: ReponseDuFil,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) gestes: Vec<GesteDeRoute<C>>,
}

/// CE QUI REPOND A UN MESSAGE DU FIL : la reponse, son libelle, son texte, son jour quand on le sait, et la pastille
/// « Nouvelle » tant qu'elle n'est pas lue ; ou, sans reponse, ce qui en tient lieu (« Pas encore de réponse. »).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "sorte", rename_all = "snake_case")]
pub(crate) enum ReponseDuFil {
    Reponse {
        qui: &'static str,
        texte: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        le: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        nouvelle: Option<socle::ecran::Pastille>,
    },
    Attente {
        texte: String,
    },
}

/// UN ECRAN QUI S'OUVRE EN BOITE (`catalogue::Ecran::Boite` : les pieces d'un carre) : son titre, le mot qui la referme, et
/// l'ecran, que la page pose dans la boite avec le meme dessinateur (`ouvrirLEcranEnBoite`, `js/avance.js`).
#[derive(Debug, Serialize)]
pub(crate) struct EcranEnBoite<E> {
    pub(crate) titre: String,
    pub(crate) fermer: &'static str,
    /// La boite se ferme quand un de ses gestes a ecrit (l'avenant parti : il n'y a plus rien a y faire) ; sinon, elle se
    /// relit.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) se_ferme_apres_un_geste: bool,
    #[serde(flatten)]
    pub(crate) ecran: E,
}

/// LA FENETRE D'UNE CASE DU TABLEAU DE BORD, la piece de la charte (`interface.css`, « LA FENÊTRE D'UNE CASE DU TABLEAU DE
/// BORD ») que rendent les quatre cases du mois : `embauches-du-mois` (DPAE), `signature-apercu` (Contrats),
/// `depot-apercu` et `dsn-partie` (DSN), `envoi-apercu` (Documents). Son titre est celui de sa case, et son mois ; un
/// encart n'y vient que pour un probleme ; puis une ligne par chose ; et ses boutons, en bas. Ce qu'elle est se change ici,
/// son dessin dans la charte.
impl<C, K> EcranEnBoite<EcranRendu<C, K>> {
    pub(crate) fn du_tableau_de_bord(etape: crate::etapes::QuelleEtape, mois: socle::mois::Mois, ecran: EcranRendu<C, K>) -> Self {
        EcranEnBoite {
            titre: format!("{} — {}", etape.nom(), mois.libelle(socle::mois::Graphie::Accentuee)),
            fermer: crate::FERMER,
            se_ferme_apres_un_geste: false,
            ecran,
        }
    }
}

/// UN BOUTON, CE QUE TOUT CLIC A EN COMMUN, quoi qu'il fasse : ce qu'il dit (`libelle`), la route qu'il appelle et sa
/// charge, son rang dans son ecran, qui donne sa forme (`RangDuGeste`), et ce qu'il dit au survol (`titre`). La page le
/// dessine d'une seule facon (`unBouton`, `js/avance.js`) ; en ligne de commande, on appelle la route avec la charge.
///
/// Un geste le porte avec ce que sa boite fait saisir (`imprevus::GesteDeRoute`), une etape avec ce qui la suit
/// (`etapes::Action`). Seul, il ouvre une lecture a cote de l'ecran, sans rien ecrire (la fiche d'un salarie, que la page
/// pose sous la liste ; une fiche neuve) : la page de cette place la pose ou elle la montre (`quandOuvre`). Un refus en
/// porte un a part (la demande d'une valeur a saisir de nouveau, `redire::la_demande`) : il s'y relit (`enveloppe::APart`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bouton<C> {
    pub(crate) libelle: Cow<'static, str>,
    pub(crate) route: Route,
    pub(crate) charge: C,
    #[serde(rename = "page_rang")]
    pub(crate) rang: RangDuGeste,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) titre: Option<Cow<'static, str>>,
}

impl<C> Bouton<C> {
    /// Le bouton `libelle` de `route` sur `charge`, second dans son ecran.
    pub(crate) fn de(libelle: impl Into<Cow<'static, str>>, route: Route, charge: C) -> Bouton<C> {
        Bouton { libelle: libelle.into(), route, charge, rang: RangDuGeste::Second, titre: None }
    }

    /// Le meme, au rang `rang`.
    pub(crate) fn au_rang(self, rang: RangDuGeste) -> Bouton<C> {
        Bouton { rang, ..self }
    }
}

/// LE RANG D'UN BOUTON DANS SON ECRAN, d'ou la page tire sa forme (`classeDuGeste`) : le principal (« Importer »,
/// « Envoyer le réel »), en bouton principal ; un second, en lien ; un secondaire, en bouton secondaire a cote du
/// principal (« Annuler » de la carte ouverte d'un engagement).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RangDuGeste {
    Principal,
    Second,
    Secondaire,
}

impl RangDuGeste {
    /// Le geste principal si `principal`, un geste second sinon.
    pub(crate) fn principal_si(principal: bool) -> RangDuGeste {
        if principal { RangDuGeste::Principal } else { RangDuGeste::Second }
    }
}

/// CE QU'UN CLIC SUR UN RANG OUVRE, une seule chose. C'est ce qui decide de son dessin (Leandre, 24/12/2026 : « Une fiche
/// ou un engagement, c'est une case. Et le reste, c'est une liste avec des traits ») : un rang qui ouvre une fiche est une
/// boite, tout autre une ligne.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CeQueLeRangOuvre<C> {
    /// Une fiche, a cote de l'ecran (`fiche`) ; et ce que le rang ouvre aussi (`aussi` : les anciens numeros d'un
    /// spectacle), chacun son lien sous ce qu'il dit, apres le mot qui les nomme.
    Ouvre {
        fiche: Bouton<C>,
        #[serde(skip_serializing_if = "Option::is_none")]
        aussi: Option<OuvrirAussi<C>>,
    },
    /// L'ecran d'une lecture (sa route et sa charge, sans case), sous le rang. Une lecture avancee (sa fiche,
    /// `Ecran::avance()`) range le rang sous « Avance », en fin d'ecran (`poserLEcranRendu`).
    Deplie(GesteDeRoute<C>),
    /// Le seul papier du rang.
    OuvreLePapier(crate::etapes::Action),
}

/// Ce qu'un rang ouvre aussi : le mot qui les nomme, et chacun.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct OuvrirAussi<C> {
    pub(crate) dit: &'static str,
    pub(crate) liens: Vec<Bouton<C>>,
}

impl<C, K> EcranRendu<C, K> {
    /// Un ecran qui ne dit encore rien : ce qu'il montre s'y pose par son nom (`..EcranRendu::vide()`).
    pub(crate) fn vide() -> Self {
        EcranRendu {
            aide: None,
            lire: Vec::new(),
            i: None,
            encarts: Vec::new(),
            gestes: Vec::new(),
            categories_au_choix: Vec::new(),
            rangs: Vec::new(),
            cases: Vec::new(),
            coches_par_bloc: None,
            disposition: DispositionDesCases::EnGrille,
            tableaux: Vec::new(),
            fil: None,
            suite: Vec::new(),
            archives: None,
            replis: Vec::new(),
            historique: Vec::new(),
            ouvrir: Vec::new(),
            tuiles: Vec::new(),
            sur_le_logiciel: Vec::new(),
            dessous: Vec::new(),
            en_se_montrant: None,
            enregistrer: None,
            se_relit_a_chaque_case: false,
            attendre: None,
        }
    }
}

/// LES ARCHIVES D'UNE LISTE DE FICHES : une case grise sous les fiches actives (Leandre, 24/12/2026 : « une case grise avec
/// archivés dans lesquelles on puisse glisser les cartes »), ou l'on glisse une carte qui porte le geste
/// `IconeDuGeste::Archiver` ; un clic sur elle l'ouvre ou la ferme. Ouverte, ses fiches viennent dessous, les memes
/// cartes que les actives ; fermee, elle n'en apporte aucune.
#[derive(Debug, Serialize)]
pub(crate) struct Archives<C> {
    /// Ce qu'elle dit (« Archivés (3) »).
    pub(crate) dit: String,
    /// Ce qu'elle dit pendant qu'on y glisse une carte.
    pub(crate) lacher: &'static str,
    /// Le geste qui l'ouvre ou la ferme ; aucun : elle est vide, ou la recherche en montre ce qu'elle a trouve.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) basculer: Option<GesteDeRoute<C>>,
    pub(crate) rangs: Vec<RangDeLEcran<C>>,
}

impl<C> Archives<C> {
    /// Les archives d'une liste qui en a `combien` : leur nombre, ce qui les ouvre ou les ferme (la route de la liste et sa
    /// charge), et ouvertes, leurs rangs.
    pub(crate) fn de(combien: usize, basculer: Option<(Route, C)>, rangs: Vec<RangDeLEcran<C>>) -> Archives<C> {
        let libelle = if rangs.is_empty() { const { Affiche::new("Voir les archives") } } else { const { Affiche::new("Refermer les archives") } };
        Archives {
            dit: if combien == 0 { "Archivés".to_string() } else { format!("Archivés ({})", combien) },
            lacher: "Lâchez pour archiver",
            basculer: basculer.map(|(route, charge)| GesteDeRoute::de(route, charge, libelle)),
            rangs,
        }
    }
}

/// COMMENT LES CASES D'UN ECRAN RENDU SE MONTRENT, une seule facon a la fois.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DispositionDesCases {
    /// En grille, comme une fiche (rien ne s'ecrit).
    EnGrille,
    /// UNE LISTE DE CHOSES PAREILLES (les postes du plan comptable) : un tableau.
    EnTableau(ListeEnTableau),
}

impl DispositionDesCases {
    fn en_grille(&self) -> bool {
        matches!(self, DispositionDesCases::EnGrille)
    }
}

/// LES COCHES D'UN ECRAN, PAR BLOC, et le mot de la case ou l'on tape pour n'en voir que quelques-unes (`page_chercher`) : un
/// seul bloc se voit d'un coup, et n'en a pas.
#[derive(Debug, Serialize)]
pub(crate) struct CochesParBloc<C, K> {
    #[serde(skip_serializing_if = "Option::is_none")]
    page_chercher: Option<&'static str>,
    /// Le bouton qui ouvre ce que chaque coche fait lire (`AvanceDUneCoche::ALire`), dit une fois pour toutes.
    #[serde(skip_serializing_if = "Option::is_none")]
    a_lire_sous: Option<&'static str>,
    blocs: Vec<BlocDeCoches<C, K>>,
}

impl<C, K> CochesParBloc<C, K> {
    /// Les blocs `blocs`, sans ceux qui n'ont pas de coche ; aucun : l'ecran n'a pas de coches.
    pub(crate) fn de(blocs: Vec<BlocDeCoches<C, K>>) -> Option<CochesParBloc<C, K>> {
        let blocs: Vec<BlocDeCoches<C, K>> = blocs.into_iter().filter(|b| !b.coches.is_empty()).collect();
        (!blocs.is_empty()).then(|| CochesParBloc { page_chercher: (blocs.len() > 1).then_some(CHERCHER), a_lire_sous: None, blocs })
    }

    /// Les memes, dont ce que chaque coche fait lire s'ouvre du bouton `bouton`.
    pub(crate) fn a_lire_sous(self, bouton: Affiche) -> CochesParBloc<C, K> {
        CochesParBloc { a_lire_sous: Some(bouton.texte()), ..self }
    }
}

/// DES COCHES PAREILLES SOUS UN MEME TITRE (les metiers d'une famille, les rubriques que la convention cite) : le titre se
/// dit une fois, et chaque coche ne dit que ce qui la distingue.
#[derive(Debug, Serialize)]
pub(crate) struct BlocDeCoches<C, K> {
    pub(crate) titre: String,
    pub(crate) coches: Vec<CocheDUnBloc<C, K>>,
}

/// UNE COCHE D'UN BLOC : sa cle dans la charge du geste qui enregistre, son libelle, si elle est cochee ; sa bulle au survol
/// (`aide`), ce que le moteur dit sous elle (`dit`), et pourquoi elle ne se coche pas pour l'instant (`fermee`), quand il y
/// en a.
#[derive(Debug, Serialize)]
pub(crate) struct CocheDUnBloc<C, K> {
    pub(crate) cle: K,
    pub(crate) libelle: String,
    pub(crate) cochee: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) aide: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) dit: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fermee: Option<&'static str>,
    #[serde(flatten)]
    pub(crate) avance: Option<AvanceDUneCoche<C>>,
}

/// CE QU'UNE COCHE A SOUS « AVANCE » : la lecture qui le rend quand on l'ouvre, ou, quand on ne lit que cette coche, son geste.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AvanceDUneCoche<C> {
    ALire(LectureDUnePiece<C>),
    Geste(Box<GesteDeRoute<C>>),
}

/// Le mot de la case qui filtre des blocs de coches.
const CHERCHER: &str = "Rechercher";

/// CE QUI S'INSERE DANS LES TEXTES D'UNE CASE (`CaseDeLaFiche::inserant` : les paragraphes d'un modele de contrat) : le
/// libelle de la liste (« + une donnée »), et sa liste longue, dont chaque choix est le texte qu'il insere (`code` :
/// `{{contrat.lieu}}`, ou `[si contrat.lieu] ` en tete de la ligne) sous son nom ; ses choix se lisent par la route `liste`.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct AInserer {
    pub(crate) libelle: &'static str,
    pub(crate) liste: crate::liste::ListeLongue,
}

/// UN DEPLIANT D'UN ECRAN RENDU : ce qui se lit quand on l'ouvre et qu'on n'a pas besoin de voir d'emblee (« Ce qu'on met
/// dans le dossier d'import ») ; son titre, la seule chose qui se voit ferme, et ses lignes ; le rang sous lequel il se
/// lit (`sous`, son rang dans l'ecran : le pourquoi de ce qui est du), aucun : apres l'ecran.
#[derive(Debug, Serialize)]
pub(crate) struct Depliant {
    pub(crate) titre: String,
    pub(crate) lignes: Vec<LigneDuDepliant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sous: Option<usize>,
}

impl Depliant {
    /// Un depliant, apres l'ecran.
    pub(crate) fn de(titre: String, lignes: Vec<LigneDuDepliant>) -> Depliant {
        Depliant { titre, lignes, sous: None }
    }

    /// Le meme, sous le rang `i` de l'ecran.
    pub(crate) fn sous_le_rang(self, i: usize) -> Depliant {
        Depliant { sous: Some(i), ..self }
    }
}

/// UNE LIGNE D'UN DEPLIANT : son titre (aucun : elle ne dit que ses phrases), ses phrases, une par ligne, et les textes
/// qui les fondent, chacun son lien.
#[derive(Debug, Default, Serialize)]
pub(crate) struct LigneDuDepliant {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) titre: Option<String>,
    pub(crate) dit: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) lire: Vec<droit::source::TexteALire>,
}

impl LigneDuDepliant {
    /// Des phrases, sans texte a lire.
    pub(crate) fn de(titre: Option<String>, dit: Vec<String>) -> LigneDuDepliant {
        LigneDuDepliant { titre, dit, lire: Vec::new() }
    }

    /// Les mots des textes de `selon`, chacun son lien.
    pub(crate) fn des_textes(selon: &droit::avis::Selon) -> LigneDuDepliant {
        LigneDuDepliant { titre: None, dit: selon.mots().lines().map(str::to_string).collect(), lire: selon.liens() }
    }
}

/// DES CASES QUI SONT UNE LISTE DE CHOSES PAREILLES (Léandre, 13/12/2026 : « des choses différentes, une grille ; des
/// choses pareilles, un tableau ») : une rangee par case, son libelle dans la premiere colonne (`nom`) ; une colonne par
/// partie, nommee une fois (`colonnes`), la case d'une rangee qui n'a pas cette partie vide.
///
/// Cases d'un écran rendu qui sont une liste de choses pareilles, montrées en tableau : le nom de la première colonne,
/// ses colonnes ; Configuration › Plan comptable) ; une colonne de ce tableau (la partie qu’elle montre, son nom, qui
/// est celui de la partie) ; pas un `TableauRendu` : chaque rangée y est une case qui se saisit et se lit comme sur une
/// fiche, pas des cellules déjà dites ni les rangées d’une seule case (`SaisieDuTableau` ;
/// `routes::ecran::ColonneDeLaListe`.
#[derive(Debug, Serialize)]
pub(crate) struct ListeEnTableau {
    pub(crate) nom: &'static str,
    pub(crate) colonnes: Vec<ColonneDeLaListe>,
}

/// UNE COLONNE D'UNE LISTE EN TABLEAU : la cle de la partie qu'elle montre, et son nom, qui est celui de la partie
/// (`en_texte`) : il s'ecrit une fois, en tete de la colonne.
#[derive(Debug, Serialize)]
pub(crate) struct ColonneDeLaListe {
    pub(crate) partie: &'static str,
    pub(crate) libelle: &'static str,
}

impl ColonneDeLaListe {
    pub(crate) const fn de(partie: &'static str, libelle: Affiche) -> ColonneDeLaListe {
        ColonneDeLaListe { partie, libelle: libelle.texte() }
    }

    /// La partie de texte qu'une rangee porte sous cette colonne, sa cle et son nom les siens, et ce qu'elle dit (`aide`).
    pub(crate) fn en_texte(&self, aide: String) -> crate::fiches::PartieDeLaFiche {
        crate::fiches::PartieDeLaFiche::texte(self.partie, Affiche::new(self.libelle), aide, None)
    }
}

/// UN RANG D'UN ECRAN RENDU : le groupe ou il se range (`bloc` : le sous-titre que la page pose quand il change, comme
/// celui des cases d'une fiche ; aucun : hors de tout groupe), son titre, ce qu'il dit (une ligne chacune), sa pastille, le
/// document qui s'y regarde (`montre`, aucun : rien a regarder) et ses gestes, ceux seulement que le moteur ouvre ; un rang
/// qui se deplie (`CeQueLeRangOuvre::Deplie`) montre dessous l'ecran que rend sa lecture, lue a l'ouverture (Leandre, 13/12/2026 : « fabrique
/// sur l'existant en reprenant les bases dans la charte » ; « On ne charge que ce qu'on ouvre », `atelier/AGENTS.md`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct RangDeLEcran<C> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bloc: Option<String>,
    pub(crate) titre: String,
    /// Ce qui l'explique, et n'est pas a faire, en une phrase courte, au survol de son titre ; aucun : rien a expliquer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) aide: Option<std::borrow::Cow<'static, str>>,
    pub(crate) dit: Vec<String>,
    /// Ce qu'il demande et qu'un texte fonde, chacun avec son « i » et ses liens, sous ce qu'il dit.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) avis: Vec<crate::mois::AvisVu>,
    /// Sa pastille ; aucune : le rang n'a pas d'etat a dire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pastille: Option<Pastille>,
    /// LES PAPIERS QUE LE RANG NOMME, un par ligne (`PapierDuRang`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) papiers: Vec<PapierDuRang>,
    /// Ce qui manque a la fiche qu'il ouvre, a cote de sa pastille ; aucun : rien n'y manque, ou il n'en ouvre pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) manque: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) montre: Option<DocumentMontre<C>>,
    /// Les dossiers que le rang dit, en tete de ce qu'il dit, chacun avec ce qui l'ouvre (aucun : rien a ouvrir).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) dossiers: Vec<DossierDuRang>,
    pub(crate) gestes: Vec<GesteDeRoute<C>>,
    /// Ce qu'un clic sur lui ouvre ; rien : il ne s'ouvre pas.
    #[serde(flatten)]
    pub(crate) ouvre: Option<CeQueLeRangOuvre<C>>,
    /// Les etapes que le rang propose (`etapes::Action`) : sur son mois, elles se font dans
    /// Engagements ; dans une boite ouverte depuis le mois (les gestes d'un carre, ouvrir une piece), la page de la boite
    /// les fait (`agir`, `ouvrirLEcranEnBoite`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) actions: Vec<crate::etapes::Action>,
    /// Sa case a cocher, quand les gestes de l'ecran prennent les rangs coches (`Coche`) ; aucune : il ne se coche pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) coche: Option<Coche>,
    /// Le geste qui ouvre la demande, quand ce que le rang dit est le refus d'une valeur a saisir de nouveau
    /// (`redire::la_demande`) ; aucun : rien n'attend pour lui.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) redire: Option<Bouton<SansCharge>>,
    /// La case a remplir ailleurs que le rang nomme, son endroit en lien, sous ce qu'il dit ; aucune : rien a remplir
    /// ailleurs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) remplir: Option<crate::fiches::CaseARemplirVue>,
    /// Un fait de l'Historique : son jour, son heure, sa categorie, qui il concerne (`ligne_du_temps`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fait: Option<crate::ligne_du_temps::ReperesDuFait>,
}

/// UNE CASE A COCHER D'UNE LISTE, celle d'un rang (une embauche a declarer)
/// ou d'un de ses papiers (un contrat, un bulletin) : ce qui la designe d'une lecture de l'ecran a la suivante (`cle`),
/// cochee a l'ouverture ou non, et ce qu'elle donne, cochee, aux gestes de l'ecran qui ont des cases (`part`, case par
/// case : la cle d'une case est celle de la charge du geste) ; ces gestes partent sur ce qui est coche, sans boite. Des
/// papiers d'un rang qui partent ensemble ont la meme cle : cocher l'un coche les autres.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Coche {
    pub(crate) cle: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) cochee: bool,
    pub(crate) part: BTreeMap<String, ValeurDeCase>,
}

impl Coche {
    /// La case `cle`, cochee ou non, qui donne `part` (une case vide n'en est pas).
    pub(crate) fn de<P: Serialize>(cle: String, cochee: bool, part: &P) -> Coche {
        Coche { cle, cochee, part: ValeurDeCase::de(part).and_then(|p| p.cases()).into_iter().flatten().filter_map(|(k, v)| Some((k, v?))).collect() }
    }
}

/// UN PAPIER QUE LE RANG NOMME, sur sa ligne : son nom, qu'un clic ouvre quand il se montre ; en pastille, ce qu'il faut en savoir que ni
/// sa case ni le bouton ne disent (« envoyé le 27/07 », « envoyez d'abord la DSN »), et ce qu'un clic sur elle change (`change` : noter le papier signe, ou pas) ; sa case (`Coche`) ; aucune : il ne se coche pas
/// seul.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct PapierDuRang {
    pub(crate) dit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) ouvre: Option<crate::etapes::Action>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) i: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pastille: Option<Pastille>,
    /// Ou en est la signature d'un papier a signer, dont sa pastille vient ; aucun : il ne se signe pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) etat: Option<crate::contrats::EtatDuPapier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) change: Option<crate::etapes::Action>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) coche: Option<Coche>,
}

/// Le libelle de la lecture d'un rang qui se deplie : la page ne le montre pas, le rang se deplie d'un clic.
const DEPLIER: Affiche = Affiche::new("Déplier");

impl<C> RangDeLEcran<C> {
    /// Un rang `titre`, qui dit `dit`, sans pastille, sans rien a regarder ni geste : ce qui lui manque s'y pose par son
    /// nom (`..RangDeLEcran::dit`).
    pub(crate) fn dit(titre: String, dit: Vec<String>) -> Self {
        RangDeLEcran { bloc: None, titre, aide: None, dit, avis: Vec::new(), pastille: None, papiers: Vec::new(), manque: None, montre: None, dossiers: Vec::new(), gestes: Vec::new(), ouvre: None, actions: Vec::new(), coche: None, redire: None, remplir: None, fait: None }
    }

    /// Le meme, dans le bloc `bloc`.
    pub(crate) fn dans(self, bloc: &str) -> Self {
        RangDeLEcran { bloc: Some(bloc.to_string()), ..self }
    }

    /// Le rang `titre`, qui dit `dit`, et se deplie sur l'ecran que la route `route` rend pour `charge`.
    pub(crate) fn qui_deplie(titre: String, dit: Vec<String>, route: Route, charge: C) -> Self {
        debug_assert!(crate::catalogue::catalogue().iter().any(|f| f.route == route && f.ecran.se_deplie()), "{} se déplie sous un rang : sa fiche le dit (Ecran::Deplie)", route.nom());
        RangDeLEcran { ouvre: Some(CeQueLeRangOuvre::Deplie(GesteDeRoute::de(route, charge, DEPLIER))), ..RangDeLEcran::dit(titre, dit) }
    }

    /// « VOIR LES AUTRES » : sous les plus recentes d'une liste longue (`MONTRES_D_ABORD`), le rang qui se deplie sur les
    /// `combien` autres, que la route `route` rend pour `charge`, lues quand on l'ouvre.
    pub(crate) fn les_autres(combien: usize, route: Route, charge: C) -> Self {
        RangDeLEcran::qui_deplie(VOIR_LES_AUTRES.to_string(), vec![format!("{} de plus.", combien)], route, charge)
    }
}

/// CE QU'UNE LISTE LONGUE MONTRE D'ABORD (Leandre, 14/12/2026 : « oui ça pour toutes les listes longues, journal… ») : ses
/// plus recentes, autant ; les autres se deplient sous elles (`RangDeLEcran::les_autres`).
pub(crate) const MONTRES_D_ABORD: usize = 10;
const VOIR_LES_AUTRES: &str = "Voir les autres";

/// UN DOSSIER QU'UN RANG DIT, ET CE QUI L'OUVRE : la ligne qui le dit (`dit`), ou il est (`ou`), et le libelle de ce
/// qui l'ouvre (`ouvrir`). Sur ce poste, la page l'ouvre par le geste de la fenetre `ouvrir` (`compagnie::poste::ouvrir`) ;
/// sur le Drive, c'est un lien vers sa page Google. En ligne de commande, on lit le chemin ou l'adresse.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct DossierDuRang {
    pub(crate) dit: String,
    #[serde(flatten)]
    pub(crate) ou: OuEstLeDossier,
    pub(crate) ouvrir: &'static str,
}

/// OU EST CE QU'UN RANG DIT : un dossier sur ce poste (son chemin : la page le cree s'il n'existe pas encore), un fichier
/// de la compagnie (son chemin sous elle : il s'ouvre tel qu'il est), un document d'un mois (le meme, qui se telecharge
/// aussi : l'adresse ou la fenetre le sert, `socle::ecran::adresse_du_fichier_ecrit`, et le bouton qui le telecharge ; la
/// fenetre du poste l'ouvre, un navigateur le telecharge), ou une page en ligne (son adresse : le Drive, le site ou
/// s'acquitte un mandat).
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum OuEstLeDossier {
    Poste {
        #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
        chemin: std::path::PathBuf,
    },
    Fichier { fichier: socle::fichiers::CheminRelatif },
    DocumentDuMois { fichier: socle::fichiers::CheminRelatif, nom: socle::fichiers::NomDeFichier, telecharger_a: String, telecharger: &'static str },
    EnLigne { adresse: String },
}

impl OuEstLeDossier {
    /// Le dossier `id` du Drive, a l'adresse ou Google le montre.
    pub(crate) fn sur_le_drive(id: &envois::drive::IdDrive) -> OuEstLeDossier {
        OuEstLeDossier::EnLigne { adresse: format!("https://drive.google.com/drive/folders/{}", id) }
    }

    /// Un document ecrit `fichier` que `/fichier-ecrit` sert (le document d'un mois, `documents::DossierDuMois::chemin`,
    /// sous `sorties/<mois>/` ; un apercu, dans le dossier des apercus), qui s'ouvre ou se telecharge.
    pub(crate) fn document_du_mois(fichier: socle::fichiers::CheminRelatif) -> OuEstLeDossier {
        let telecharger_a = socle::ecran::adresse_du_fichier_ecrit(&fichier);
        OuEstLeDossier::DocumentDuMois { nom: fichier.nom(), fichier, telecharger_a, telecharger: socle::ecran::TELECHARGER_LE_FICHIER }
    }
}

impl DossierDuRang {
    /// Le fichier `fichier` de la compagnie, et ce qui l'ouvre.
    pub(crate) fn fichier(fichier: socle::fichiers::CheminRelatif, ouvrir: &'static str) -> DossierDuRang {
        DossierDuRang { dit: String::new(), ou: OuEstLeDossier::Fichier { fichier }, ouvrir }
    }

    /// La page en ligne `adresse`, et ce qui l'ouvre.
    pub(crate) fn en_ligne(adresse: String, ouvrir: &'static str) -> DossierDuRang {
        DossierDuRang { dit: String::new(), ou: OuEstLeDossier::EnLigne { adresse }, ouvrir }
    }
}

/// LE GESTE QUI ENREGISTRE LES CASES D'UN ECRAN RENDU : sa route, sa charge (`C`), le champ de cette charge ou vont les
/// cases de l'ecran (`dans` : chacune sous sa cle, une case vide nulle ; aucun : chacune sous sa cle dans la charge
/// meme, une case vide absente, celles d'une boite de saisie, `imprevus::SaisieDUnImprevu`), et son libelle. Ce n'est
/// pas un `GesteDeRoute` : un geste fait saisir dans sa boite des champs de la charge de sa route, que sa fiche decrit ;
/// celui-ci envoie les cases que l'ecran a rendues et posees, toutes ensemble.
#[derive(Debug, Serialize)]
pub(crate) struct EnregistrerLEcran<C> {
    route: Route,
    charge: C,
    #[serde(skip_serializing_if = "Option::is_none")]
    dans: Option<&'static str>,
    libelle: &'static str,
    /// LA CASE DE L'ECRAN QUI DIT COMMENT IL PART (sa cle, parmi `cases` : « Urgent » de « Envoyer »), que la page montre
    /// avec lui.
    #[serde(skip_serializing_if = "Option::is_none")]
    precise_par: Option<&'static str>,
}

impl<C> EnregistrerLEcran<C> {
    /// Les cases vont toutes dans le champ `dans` de la charge (sa route rend l'ecran enregistre).
    pub(crate) fn de(route: Route, charge: C, dans: &'static str, libelle: Affiche) -> EnregistrerLEcran<C> {
        EnregistrerLEcran { route, charge, dans: Some(dans), libelle: libelle.texte(), precise_par: None }
    }

    /// Les cases vont chacune sous sa cle dans la charge meme.
    pub(crate) fn a_plat(route: Route, charge: C, libelle: Affiche) -> EnregistrerLEcran<C> {
        EnregistrerLEcran { route, charge, dans: None, libelle: libelle.texte(), precise_par: None }
    }

    /// La case `cle` de l'ecran dit comment il part (`precise_par`).
    pub(crate) fn que_precise(self, cle: &'static str) -> EnregistrerLEcran<C> {
        EnregistrerLEcran { precise_par: Some(cle), ..self }
    }
}

/// UNE TUILE D'UN ECRAN RENDU (l'accueil : une compagnie de ce poste, ou celle qui en ajoute une) : le bloc ou elle se
/// range (aucun : en tete, hors de tout bloc), son titre (le nom de la compagnie), ce qu'elle dit (son lieu, quand son nom
/// ne suffit pas), sa tete,
/// ce que fait un clic sur elle, et ses gestes, ceux seulement que le moteur ouvre (sa couleur, la remettre a zero).
#[derive(Debug, Serialize)]
pub(crate) struct TuileDeLEcran<C> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bloc: Option<String>,
    pub(crate) titre: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) dit: Vec<String>,
    pub(crate) tete: TeteDeLaTuile,
    pub(crate) clic: ClicDeLaTuile<C>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) gestes: Vec<GesteDeRoute<C>>,
}

/// LA TETE D'UNE TUILE, un rond : celui d'une compagnie, de sa couleur (aucune : une compagnie fictive, raye),
/// portant son logo (le fichier que la route nomme) ou, sans logo, son initiale ; ou le « + » qui en ajoute une.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TeteDeLaTuile {
    Compagnie {
        #[serde(skip_serializing_if = "Option::is_none")]
        couleur: Option<compagnie::installation::CouleurDeCompagnie>,
        initiale: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        logo: Option<String>,
    },
    Ajouter,
}

/// CE QUE FAIT UN CLIC SUR UNE TUILE : son geste (ouvrir la compagnie ; telecharger une fictive, puis l'ouvrir), ou ce
/// qu'elle ouvre a cote, dans sa boite (« Ajouter une compagnie »).
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ClicDeLaTuile<C> {
    Geste(GesteDeRoute<C>),
    Ouvre(Bouton<C>),
}

/// UNE LECTURE QUI REND UNE PIECE D'UN ECRAN (les cartes d'un mois, son apercu, les imprevus d'un salarie) : sa route et
/// sa charge ; la page l'appelle telle quelle, sans nommer la route.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct LectureDUnePiece<C> {
    pub(crate) route: Route,
    pub(crate) charge: C,
}

/// LA LECTURE DONT L'ECRAN SE POSE SOUS UN AUTRE, d'emblee : sa route et sa charge, sans case. Celle qui
/// demande quelque chose (`a_faire` : « Pour démarrer » tant qu'il y reste une chose a dire) passe avant ce que l'autre montre.
#[derive(Debug, Serialize)]
pub(crate) struct LectureDessous<C> {
    pub(crate) route: Route,
    pub(crate) charge: C,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) a_faire: bool,
}
