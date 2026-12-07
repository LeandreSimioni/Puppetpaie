//! La demande du mot de passe du logiciel, faite PAR LE MOTEUR : une IA ne fait rien de reel sans humain.
//!
//! Pour un acte qui engage -- depot reel, envoi aux salaries, demande de signature, tout ce que
//! `preuve::verifier_preuve` et `coffre::exiger_mot_de_passe` gardent --, le moteur demande LUI-MEME le mot de
//! passe, par un canal qu'un agent ne tient pas :
//!
//!   1. s'il y a un ecran : la boite de dialogue du systeme (`fenetre_native`), qui pose la demande (`DemandeDuMotDePasse` :
//!      quel mot de passe, de qui, pour quel geste), mot pour mot comme la page ; la fermer, c'est refuser ;
//!   2. sinon, si un humain est au terminal : la question dans le terminal, SANS ECHO ;
//!   3. sinon (un agent seul, un conteneur) : REFUS, avec une phrase qui dit pourquoi et quoi faire.
//!
//! L'ACTE NE POSE PAS LA QUESTION LUI-MEME : il refuse sans rien ecrire, la question a part (`a_taper`, `ATaper`), et la
//! porte la pose hors de toute marche, puis le sert de nouveau avec le mot de passe tape dans sa charge. Le mot de passe
//! tape est verifie ICI contre le coffre, et ne va nulle part ailleurs que dans cette charge : ni fichier, ni journal, ni
//! erreur, ni sortie. Une demande refusee ne laisse rien derriere elle.
//!
//! LA MEME DEMANDE SERT A LA SEANCE (`ouvrir_seance` : le mot de passe tape une fois, garde 12 h par
//! `Coffre::garder_ouverture`). La seance OUVRE le coffre, elle n'AUTORISE JAMAIS un acte reel : `verifier_preuve` ne
//! lit ni la seance, ni `PUPPETPAIE_MOTDEPASSE`, ni le mot de passe retenu -- seulement la reponse d'une demande.
//!
//! COMMENT UNE COMMANDE S'EN SERT : au demarrage du processus, `let _canaux = demande::installer(Rc::new(
//! demande::Reel::du_poste()));` ; ensuite `verifier_preuve` et `exiger_mot_de_passe` demandent, et la commande
//! `coffre seance` appelle `ouvrir_seance`. Sans rien d'installe (la bibliotheque seule, les tests), la demande REFUSE.
//!
//! COMMENT LA REMPLACER DANS UN TEST : `let _g = demande::installer(Rc::new(demande::Fausse::mot("...")));` -- la
//! fausse repond ce qu'on lui a dit et compte les questions ; le garde rend l'installation precedente en tombant.
//! L'installation est PAR FIL, comme le mot de passe retenu : un test ne la transmet pas a un autre.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use crate::coffre::{retenir_mot_de_passe_tape, Coffre};
use socle::secret::Secret;
use socle::echec::{refus, Echec, R};
use socle::texte::Phrase;

/// Combien de fois on laisse retaper un mot de passe refuse avant de renoncer.
const ESSAIS: u8 = 3;

/// La duree de la seance (`coffre seance`) : douze heures.
pub const DUREE_DE_LA_SEANCE: std::time::Duration = std::time::Duration::from_secs(12 * 3_600);

/// QUI OUVRE LE COFFRE D'UNE COMPAGNIE, donc le seul mot de passe du logiciel qu'elle accepte (`Coffre::verifier_ouverture` :
/// une seule enveloppe) : le sien ; ou, rattachee a l'administrateur de l'installation, celui de l'administrateur, qui a
/// rescelle son enveloppe (le sien ne l'ouvre plus). `routes::coffre::qui_ouvre` le dit d'une compagnie.
#[derive(Clone, Debug, PartialEq)]
pub enum QuiOuvre {
    /// Une compagnie seule : son nom.
    Compagnie(String),
    /// L'administrateur : les compagnies que son mot de passe ouvre, en liste lisible (« A, B et C »).
    Administrateur(String),
}

impl QuiOuvre {
    /// De qui est le mot de passe, en mots : « de la Compagnie du Fil de Fer », « de l'administrateur, qui ouvre A et B ».
    fn de_qui(&self) -> String {
        match self {
            QuiOuvre::Compagnie(nom) => socle::texte::de(nom),
            QuiOuvre::Administrateur(compagnies) if compagnies.is_empty() => "de l'administrateur".to_string(),
            QuiOuvre::Administrateur(compagnies) => format!("de l'administrateur, qui ouvre {}", compagnies),
        }
    }
}

/// LA DEMANDE DU MOT DE PASSE DU LOGICIEL, telle qu'un humain la lit : ce qui est demande (`titre`), de qui (`de_qui`), pour
/// quel geste (`pour`). LA MEME PARTOUT : la boite de la page la pose telle qu'une route la rend, la fenetre du systeme et
/// le terminal la posent par `Question` ; un mot de passe refuse se dit avec les memes mots (`refus`). Jamais un secret.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct DemandeDuMotDePasse {
    pub titre: Phrase,
    pub de_qui: Phrase,
    pub pour: Phrase,
    /// De qui, en mots, pour le refus.
    #[serde(skip)]
    qui: String,
}

impl DemandeDuMotDePasse {
    /// La demande du mot de passe que `qui` accepte, pour `geste` (« poser le mot de passe net-entreprises (DSN) »).
    pub fn de(qui: &QuiOuvre, geste: &str) -> DemandeDuMotDePasse {
        let qui = qui.de_qui();
        DemandeDuMotDePasse { titre: Phrase::fixe("PuppetPaie : le mot de passe du logiciel"), de_qui: socle::phrase!("Celui {}.", qui), pour: socle::phrase!("Pour {}.", geste), qui }
    }

    /// Le refus d'un mot de passe qui n'ouvre pas le coffre : lequel etait attendu, puis `suite` (« Rien n'est parti. »).
    pub fn refus(&self, suite: &str) -> String {
        format!("Mot de passe refusé : ce n'est pas le mot de passe du logiciel {}. {}", self.qui, suite)
    }
}

/// Ce qu'un canal montre : un titre, des lignes, et l'essai en cours. Jamais un secret.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub titre: String,
    pub lignes: Vec<String>,
    /// 1 pour la premiere fois ; plus, apres un mot de passe refuse.
    pub essai: u8,
    /// Vrai quand le mot de passe precedent a ete refuse : le canal le dit a l'humain.
    pub precedent_refuse: bool,
    /// Vrai pour la seance (elle n'autorise aucun acte), faux pour un acte.
    pub seance: bool,
    /// La ligne qui precede la saisie, quand ce n'est pas celle du mot de passe du logiciel (poser le mot de passe d'un organisme :
    /// `saisir_secret`). Jamais un secret.
    pub invite: Option<String>,
}

/// Ce qu'un canal rapporte : le mot de passe tape (un secret, que `{:?}` ne montre jamais), ou le refus (fenetre fermee,
/// rien tape, personne la).
#[derive(Debug)]
pub enum Reponse {
    Mot(Secret),
    Refus(Echec),
}

/// Ce que l'appelant recoit : « accepte » ou « refuse », et le refus (sans rien du secret).
#[derive(Clone, Debug)]
pub enum Verdict {
    Accepte,
    Refuse(Echec),
}

/// Un moyen de poser la question a un humain : une fenetre, un terminal, une fausse.
pub trait Canal {
    fn demander(&self, question: &Question) -> Reponse;
}

// ------------------------------------------------------------------ l'installation (par fil)

thread_local! {
    static INSTALLE: RefCell<Option<Rc<dyn Canal>>> = const { RefCell::new(None) };
}

/// Tient l'installation d'un canal ; en tombant, rend celle d'avant.
pub struct Installation {
    avant: Option<Rc<dyn Canal>>,
}

impl Drop for Installation {
    fn drop(&mut self) {
        let avant = self.avant.take();
        INSTALLE.with(|c| *c.borrow_mut() = avant);
    }
}

/// Installe le canal qui repondra aux demandes de ce fil (`Reel::du_poste()` pour une commande, `Fausse` pour un test).
#[must_use = "l'installation ne dure que tant que son garde vit"]
pub fn installer(canal: Rc<dyn Canal>) -> Installation {
    let avant = INSTALLE.with(|c| c.borrow_mut().replace(canal));
    Installation { avant }
}

fn canal_installe() -> Option<Rc<dyn Canal>> {
    INSTALLE.with(|c| c.borrow().clone())
}

// ------------------------------------------------------------------ la demande

/// La phrase de refus quand personne ne peut taper : pourquoi, et quoi faire.
pub const SANS_HUMAIN: &str = "Rien n'est parti : aucun humain n'est là pour taper le mot de passe du logiciel (ni écran, ni terminal). \
Un acte réel ne se fait pas sans lui : le taper dans la case qui le demande, ou lancer l'acte depuis la fenetre PuppetPaie ou un terminal ouvert par vous.";

/// La question que pose la fenetre ou le terminal : la demande, mot pour mot (`DemandeDuMotDePasse`).
fn question(demande: &DemandeDuMotDePasse, essai: u8, precedent_refuse: bool, seance: bool) -> Question {
    Question { titre: demande.titre.to_string(), lignes: vec![demande.de_qui.to_string(), demande.pour.to_string()], essai, precedent_refuse, seance, invite: None }
}

/// Pose la question jusqu'a `ESSAIS` fois ; rend le mot de passe qui ouvre le coffre de `racine`, ou la phrase du refus.
/// Le mot de passe sort d'ici vers l'appelant interne seul (jamais vers un agent) ; rien d'autre n'en garde trace. Attendre
/// un humain n'ecrit rien : la question se pose hors de toute marche (`ATaper`).
fn obtenir(racine: &Path, canal: &dyn Canal, demande: &DemandeDuMotDePasse, seance: bool) -> R<Secret> {
    let coffre = Coffre::du_poste(racine);
    let mut refuse = false;
    for essai in 1..=ESSAIS {
        match canal.demander(&question(demande, essai, refuse, seance)) {
            Reponse::Refus(e) => return Err(e),
            Reponse::Mot(m) => {
                if m.devoiler().is_empty() {
                    return Err(refus("Rien n'a été tapé : refusé."));
                }
                // Un coffre illisible ne dit rien du mot de passe : son refus est celui du coffre.
                if coffre.verifier_ouverture(&m)? {
                    return Ok(m);
                }
                refuse = true;
            }
        }
    }
    Err(refus(demande.refus("Rien n'est parti.")))
}

fn sans_mot_de_passe_pose(racine: &Path) -> Option<Echec> {
    match Coffre::du_poste(racine).ouverture_exigee() {
        Ok(true) => None,
        Ok(false) => Some(refus(
            "Aucun mot de passe du logiciel n'est posé : rien ne peut partir en réel. Le poser d'abord (la fenêtre PuppetPaie le demande à sa première ouverture). Rien n'est parti.",
        )),
        Err(e) => Some(e),
    }
}

/// LE MOT DE PASSE D'UN ACTE, A TAPER PAR UN HUMAIN : ce que porte a part le refus d'un acte a qui rien n'a ete tape
/// (`a_taper`), qui n'a rien ecrit. La question se pose HORS DE TOUTE MARCHE (`AGENTS.md`, « Une marche après
/// l'autre ») : la porte la pose (`taper`), puis sert la route de nouveau, le mot de passe tape dans sa charge.
#[derive(Clone, serde::Serialize)]
pub struct ATaper {
    pub demande: DemandeDuMotDePasse,
    #[serde(skip)]
    racine: std::path::PathBuf,
    /// Le refus de l'acte, quand l'humain ne tape pas le bon (`mot_de_passe_de_l_acte`), dit par l'acte.
    #[serde(skip)]
    refuse: fn(Echec) -> Echec,
}

impl ATaper {
    /// La question posee a l'humain : le mot de passe verifie sur le coffre, ou le refus de l'acte.
    pub fn taper(&self) -> R<Secret> {
        mot_de_passe_de_l_acte(&self.racine, &self.demande).map_err(self.refuse)
    }
}

/// LE REFUS D'UN ACTE A QUI RIEN N'A ETE TAPE : sans mot de passe pose ou sans humain pour le taper, celui de
/// `mot_de_passe_de_l_acte`, dit par `refuse` ; sinon, il porte la question a poser (`ATaper`).
pub fn a_taper(racine: &Path, demande: &DemandeDuMotDePasse, refuse: fn(Echec) -> Echec) -> Echec {
    if let Some(e) = sans_mot_de_passe_pose(racine) {
        return refuse(e);
    }
    if canal_installe().is_none() {
        return refuse(refus(SANS_HUMAIN));
    }
    let a = ATaper { demande: demande.clone(), racine: racine.to_path_buf(), refuse };
    Echec { a_part: Some(socle::echec::APart::forme(a)), ..refuse(refus("Rien n'est parti : le mot de passe du logiciel n'a pas été tapé.")) }
}

/// L'aval d'un humain pour le geste que `demande` dit : le mot de passe tape, verifie sur le coffre de `racine`, RENDU a
/// l'appelant -- la porte le met dans la charge de l'acte (`ATaper`) ; l'administrateur le passe comme preuve au depot de
/// chaque compagnie, qui le reverifie sur son propre coffre (`verifier_preuve`). Rien n'est retenu ici. Refuse sans mot
/// de passe pose, sans humain, fenetre fermee.
pub fn mot_de_passe_de_l_acte(racine: &Path, demande: &DemandeDuMotDePasse) -> R<Secret> {
    if let Some(e) = sans_mot_de_passe_pose(racine) {
        return Err(e);
    }
    let Some(canal) = canal_installe() else { return Err(refus(SANS_HUMAIN)) };
    obtenir(racine, canal.as_ref(), demande, false)
}

/// La seance : le mot de passe que `qui` accepte, tape une fois, GARDE `DUREE_DE_LA_SEANCE` (`Coffre::garder_ouverture`) et
/// retenu pour la commande. Elle ouvre le coffre ; elle n'autorise jamais un acte reel.
pub fn ouvrir_seance(racine: &Path, qui: &QuiOuvre) -> Verdict {
    let geste = format!(
        "ouvrir le coffre pendant {}, sans autoriser aucun dépôt, envoi ni signature",
        socle::temps::ecrit::heures_dites(DUREE_DE_LA_SEANCE)
    );
    let demande = DemandeDuMotDePasse::de(qui, &geste);
    let ouverte = || -> R<()> {
        if let Some(e) = sans_mot_de_passe_pose(racine) {
            return Err(e);
        }
        let Some(canal) = canal_installe() else { return Err(refus(SANS_HUMAIN)) };
        let m = obtenir(racine, canal.as_ref(), &demande, true)?;
        let coffre = Coffre::du_poste(racine);
        let fin = coffre.maintenant.plus_duree(DUREE_DE_LA_SEANCE).ok_or_else(|| refus(socle::date::HORS_CALENDRIER))?;
        coffre.garder_ouverture(&m, fin)?;
        retenir_mot_de_passe_tape(&m);
        Ok(())
    };
    match ouverte() {
        Ok(()) => Verdict::Accepte,
        Err(e) => Verdict::Refuse(e),
    }
}

/// La phrase de refus quand personne ne peut taper un mot de passe a poser.
pub const SANS_HUMAIN_SAISIE: &str = "Rien n'a été posé : aucun humain n'est là pour taper le mot de passe sans l'afficher (ni écran, ni terminal). \
Poser un mot de passe est un geste d'humain : le taper dans sa case, ou le faire depuis un terminal ouvert par vous.";

/// La SAISIE d'un secret a POSER (le mot de passe d'un organisme, d'une boite courriel, le nouveau mot de passe du logiciel), par le
/// meme canal que la demande d'un acte : la fenetre du moteur s'il y en a une, sinon le terminal SANS ECHO, sinon un refus. Ni
/// l'entree standard ni la sortie standard ne servent (une commande y echange du JSON que lit un agent). `titre` et `lignes` disent
/// ce qu'on va poser (jamais un secret) ; `invite` est la ligne qui precede la frappe.
///
/// Rend le texte tape, ou la phrase du refus. RIEN n'est verifie ici (ce n'est pas une preuve d'acte : `mot_de_passe_de_l_acte`
/// en est une) et RIEN n'est retenu : l'appelant range le secret et le laisse tomber. Un texte vide est un refus.
pub fn saisir_secret(titre: &str, lignes: &[String], invite: &str) -> R<Secret> {
    let Some(canal) = canal_installe() else { return Err(refus(SANS_HUMAIN_SAISIE)) };
    let question = Question { titre: titre.into(), lignes: lignes.to_vec(), essai: 1, precedent_refuse: false, seance: false, invite: Some(invite.into()) };
    match canal.demander(&question) {
        Reponse::Mot(m) if m.devoiler().is_empty() => Err(refus("Rien n'a été tapé : rien n'est posé.")),
        Reponse::Mot(m) => Ok(m),
        Reponse::Refus(e) if e.phrase == SANS_HUMAIN && e.a_part.is_none() => Err(refus(SANS_HUMAIN_SAISIE)),
        Reponse::Refus(e) => Err(e),
    }
}

/// Un secret a poser, tape DEUX fois par le meme canal (`saisir_secret`) : la frappe ne s'affiche pas, la seconde la
/// confirme. Rend le texte, ou le refus (rien n'est pose).
pub fn saisir_deux_fois(titre: &str, lignes: &[String], invite: &str) -> R<Secret> {
    let mot = saisir_secret(titre, lignes, invite)?;
    let bis = saisir_secret("PuppetPaie : le retaper", &[], "le retaper (rien ne s'affiche) : ")?;
    if !bis.egal_a(mot.devoiler()) {
        return Err(refus("Les deux saisies diffèrent. Rien n'a été posé."));
    }
    Ok(mot)
}

// ------------------------------------------------------------------ une fausse, pour les tests

/// Une fausse demande : repond ce qu'on lui a dit, compte les questions et les garde (sans secret : une `Question` n'en
/// porte pas). `Fausse::mot("x")` tape toujours `x` ; `Fausse::ferme()` ferme la fenetre ; `Fausse::suite(...)` repond
/// dans l'ordre (la derniere reponse se repete).
pub struct Fausse {
    reponses: Vec<Option<String>>,
    rang: RefCell<usize>,
    vues: RefCell<Vec<Question>>,
}

impl Fausse {
    pub fn mot(mot: &str) -> Fausse {
        Fausse::suite(&[Some(mot)])
    }

    pub fn ferme() -> Fausse {
        Fausse::suite(&[None])
    }

    pub fn suite(reponses: &[Option<&str>]) -> Fausse {
        Fausse { reponses: reponses.iter().map(|r| r.map(String::from)).collect(), rang: RefCell::new(0), vues: RefCell::new(Vec::new()) }
    }

    /// Les questions posees, dans l'ordre.
    pub fn questions(&self) -> Vec<Question> {
        self.vues.borrow().clone()
    }

    pub fn nombre(&self) -> usize {
        self.vues.borrow().len()
    }
}

impl Canal for Fausse {
    fn demander(&self, question: &Question) -> Reponse {
        self.vues.borrow_mut().push(question.clone());
        let mut rang = self.rang.borrow_mut();
        let prochaine = self.reponses.get((*rang).min(self.reponses.len().saturating_sub(1))).cloned().flatten();
        *rang += 1;
        match prochaine {
            Some(m) => Reponse::Mot(Secret::nouveau(m)),
            None => Reponse::Refus(refus("Fenêtre fermée : refusé. Rien n'est parti.")),
        }
    }
}

/// La variable de la fausse demande des essais : ce que la fausse tape (`canal_de_la_route`).
pub const VARIABLE_ESSAIS: &str = "PUPPETPAIE_ESSAIS_DEMANDE";

/// LE CANAL D'UNE ROUTE SERVIE PAR `moteur route` : celui du poste (`Reel::du_poste`). En essai seulement
/// (`garde_reseau::en_essai`, que Cargo pose) et pour une compagnie dont les envois sont joues (une fictive : rien n'y part
/// ni n'y engage), la fausse demande tape ce que `VARIABLE_ESSAIS` dit : les exemples des fiches du coffre se jouent ainsi
/// sans humain. Une compagnie reelle n'a jamais que le canal du poste.
pub fn canal_de_la_route(racine: &Path) -> R<Rc<dyn Canal>> {
    // Le branchement de la compagnie ne se lit que pour la fausse demande des essais ; s'il ne se lit pas, la route refuse.
    let fausse = match variable(VARIABLE_ESSAIS)? {
        Some(m) if socle::garde_reseau::en_essai() && crate::bridage::branchement(racine)?.joue() => Some(m),
        Some(_) | None => None,
    };
    Ok(match fausse {
        Some(m) => Rc::new(Fausse::mot(&m)),
        None => Rc::new(Reel::du_poste()?),
    })
}

// ------------------------------------------------------------------ le canal reel

/// Le canal d'un poste : la fenetre s'il y a un ecran ET une fenetre, sinon le terminal s'il y a un humain, sinon rien.
pub struct Reel {
    /// Y a-t-il un ecran (`DISPLAY` / `WAYLAND_DISPLAY` sous Linux ; present sous Windows et macOS) ?
    pub ecran: bool,
    /// La boite de dialogue du systeme (`fenetre_native`). Sans elle, un ecran seul ne suffit pas : on passe au terminal, sinon on refuse.
    pub fenetre: Option<Box<dyn Canal>>,
    /// Le terminal de l'humain (`/dev/tty`), saisie sans echo.
    pub terminal: Option<Box<dyn Canal>>,
}

impl Reel {
    /// Les canaux de CE poste, d'apres l'environnement du processus.
    pub fn du_poste() -> R<Reel> {
        Ok(Reel { ecran: ecran_present()?, fenetre: fenetre_native(), terminal: terminal_du_poste() })
    }
}

/// La variable d'environnement `nom` : absente, ou son texte ; posee sans etre du texte, elle se refuse en se nommant.
fn variable(nom: &str) -> R<Option<String>> {
    match std::env::var(nom) {
        Ok(v) => Ok(Some(v)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => Err(refus(format!("La variable d'environnement {} n'est pas du texte : elle ne se lit pas.", nom))),
    }
}

/// Ce qu'un terminal demande quand la question ne dit pas son invite (le navigateur n'a pas de terminal).
#[cfg(any(unix, windows))]
const INVITE_DU_TERMINAL: &str = "Mot de passe du logiciel (rien ne s'affiche) : ";

/// L'invite de la question `q`, ou `de_base` quand elle ne dit pas la sienne.
fn invite<'a>(q: &'a Question, de_base: &'a str) -> &'a str {
    match q.invite.as_deref() {
        Some(i) => i,
        None => de_base,
    }
}

/// Y a-t-il un ecran ? Linux : un serveur d'affichage nomme ; Windows et macOS : oui (la session est graphique).
fn ecran_present() -> R<bool> {
    if cfg!(any(windows, target_os = "macos")) {
        return Ok(true);
    }
    let nomme = |n: &str| -> R<bool> { Ok(variable(n)?.is_some_and(|v| !v.is_empty())) };
    Ok(nomme("DISPLAY")? || nomme("WAYLAND_DISPLAY")?)
}

/// LA FENETRE : la boite de dialogue du systeme -- PowerShell sous Windows, `osascript` sous macOS, `zenity` ou `kdialog` sous Linux. Linux sans l'un ni l'autre : pas de
/// fenetre, on passe au terminal.
fn fenetre_native() -> Option<Box<dyn Canal>> {
    fenetre_systeme::Boite::du_poste().map(|b| Box::new(b) as Box<dyn Canal>)
}

mod fenetre_systeme {
    use super::{Canal, Question, Reponse};
    use std::process::{Command, Stdio};

    /// Combien de secondes la boite attend l'humain avant de se fermer (fermee = refus), comme le terminal.
    const ATTENTE_S: u32 = 180;

    const FERMEE: &str = "Fenêtre fermée : refusé. Rien n'est parti.";

    /// L'outil qui ouvre la boite sur ce poste.
    enum Outil {
        PowerShell,
        Osascript,
        Zenity,
        Kdialog,
    }

    /// La boite du systeme : ce qui va partir, un champ masque, « Envoyer » et « Annuler », au premier plan. Le texte
    /// tape revient par la SORTIE du processus de la boite (jamais un fichier, une variable ni un argument) ; la fermer,
    /// l'annuler ou la laisser expirer, c'est refuser.
    pub struct Boite(Outil);

    impl Boite {
        pub fn du_poste() -> Option<Boite> {
            if cfg!(windows) {
                return Some(Boite(Outil::PowerShell));
            }
            if cfg!(target_os = "macos") {
                return Some(Boite(Outil::Osascript));
            }
            if dans_le_chemin("zenity") {
                return Some(Boite(Outil::Zenity));
            }
            dans_le_chemin("kdialog").then_some(Boite(Outil::Kdialog))
        }
    }

    fn dans_le_chemin(nom: &str) -> bool {
        std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(nom).is_file()))
    }

    /// Le texte de la boite : les lignes de la question, le refus precedent, la ligne qui precede la saisie. Jamais un secret.
    fn texte(q: &Question) -> Vec<String> {
        let mut t = q.lignes.clone();
        if q.precedent_refuse {
            t.push(format!("Mot de passe refusé (essai {}).", q.essai));
        }
        t.push(super::invite(q, "Mot de passe du logiciel :").trim().to_string());
        t
    }

    impl Canal for Boite {
        fn demander(&self, q: &Question) -> Reponse {
            let lignes = texte(q);
            let sortie = match self.0 {
                Outil::PowerShell => powershell(&q.titre, &lignes),
                Outil::Osascript => Command::new("osascript")
                    .args([
                        "-e",
                        "on run argv",
                        "-e",
                        "activate",
                        "-e",
                        &format!("set r to display dialog (item 2 of argv) with title (item 1 of argv) default answer \"\" with hidden answer buttons {{\"Annuler\", \"Envoyer\"}} default button \"Envoyer\" cancel button \"Annuler\" giving up after {}", ATTENTE_S),
                        "-e",
                        "if gave up of r then error number -128",
                        "-e",
                        "return text returned of r",
                        "-e",
                        "end run",
                        &q.titre,
                        &lignes.join("\n"),
                    ])
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .output(),
                Outil::Zenity => Command::new("zenity")
                    .args([
                        "--entry".to_string(),
                        "--hide-text".to_string(),
                        format!("--title={}", q.titre),
                        // zenity lit son texte en balisage Pango : `&`, `<` et `>` s'echappent.
                        format!("--text={}", lignes.join("\n").replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")),
                        "--ok-label=Envoyer".to_string(),
                        "--cancel-label=Annuler".to_string(),
                        format!("--timeout={}", ATTENTE_S),
                    ])
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .output(),
                Outil::Kdialog => Command::new("kdialog")
                    .args(["--title", &q.titre, "--password", &lignes.join("\n")])
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .output(),
            };
            match sortie {
                Ok(s) if s.status.success() => {
                    let tape = String::from_utf8_lossy(&s.stdout).into_owned();
                    // La fin de ligne que la boite ajoute (`\n`, ou `\r\n`), et elle seule.
                    let mut sans_fin = tape.as_str();
                    if let Some(t) = sans_fin.strip_suffix('\n') {
                        sans_fin = t;
                        if let Some(t) = sans_fin.strip_suffix('\r') {
                            sans_fin = t;
                        }
                    }
                    Reponse::Mot(socle::secret::Secret::nouveau(sans_fin.to_string()))
                }
                Ok(_) => Reponse::Refus(socle::echec::refus(FERMEE)),
                Err(e) => Reponse::Refus(socle::refus!("La fenêtre du mot de passe ne s'ouvre pas ({}) : refusé. Rien n'est parti.", e)),
            }
        }
    }

    /// Windows : une petite fenetre Windows Forms, au premier plan, fermee seule au bout de `ATTENTE_S`. NON JOUEE DEPUIS LE
    /// CONTENEUR (pas de cible Windows) : a essayer sur le poste.
    #[cfg(windows)]
    fn powershell(titre: &str, lignes: &[String]) -> std::io::Result<std::process::Output> {
        use crate::poste::entre_apostrophes_powershell as ap;
        use std::os::windows::process::CommandExt;
        let script = format!(
            "[Console]::OutputEncoding=New-Object Text.UTF8Encoding($false); Add-Type -AssemblyName System.Windows.Forms; Add-Type -AssemblyName System.Drawing; \
             [Windows.Forms.Application]::EnableVisualStyles(); \
             $f=New-Object Windows.Forms.Form; $f.Text='{}'; $f.TopMost=$true; $f.StartPosition='CenterScreen'; \
             $f.FormBorderStyle='FixedDialog'; $f.MaximizeBox=$false; $f.MinimizeBox=$false; $f.ShowInTaskbar=$true; \
             $f.AutoSize=$true; $f.AutoSizeMode='GrowAndShrink'; $f.Padding=New-Object Windows.Forms.Padding(12); \
             $p=New-Object Windows.Forms.FlowLayoutPanel; $p.FlowDirection='TopDown'; $p.WrapContents=$false; $p.AutoSize=$true; \
             $l=New-Object Windows.Forms.Label; $l.Text='{}'; $l.AutoSize=$true; $l.MaximumSize=New-Object Drawing.Size(480,0); \
             $t=New-Object Windows.Forms.TextBox; $t.UseSystemPasswordChar=$true; $t.Width=320; \
             $b=New-Object Windows.Forms.FlowLayoutPanel; $b.AutoSize=$true; \
             $ok=New-Object Windows.Forms.Button; $ok.Text='Envoyer'; $ok.DialogResult=[Windows.Forms.DialogResult]::OK; \
             $no=New-Object Windows.Forms.Button; $no.Text='Annuler'; $no.DialogResult=[Windows.Forms.DialogResult]::Cancel; \
             $b.Controls.AddRange(@($ok,$no)); $p.Controls.AddRange(@($l,$t,$b)); $f.Controls.Add($p); \
             $f.AcceptButton=$ok; $f.CancelButton=$no; \
             $tm=New-Object Windows.Forms.Timer; $tm.Interval={}; $tm.add_Tick({{ $f.Close() }}); $tm.Start(); \
             $f.add_Shown({{ $f.Activate(); [void]$t.Focus() }}); \
             if($f.ShowDialog() -eq [Windows.Forms.DialogResult]::OK){{ [Console]::Out.Write($t.Text); exit 0 }} else {{ exit 1 }}",
            ap(titre),
            ap(&lignes.join("\r\n")),
            ATTENTE_S * 1000
        );
        // Le script passe encode (UTF-16, base 64) : ni guillemet ni retour a la ligne du texte ne le coupe en chemin.
        let octets: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
        Command::new("powershell")
            .args(["-NoProfile", "-STA", "-EncodedCommand", &envois::envoi::base64_brut(&octets)])
            .creation_flags(0x0800_0000)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
    }

    #[cfg(not(windows))]
    fn powershell(_: &str, _: &[String]) -> std::io::Result<std::process::Output> {
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "PowerShell n'est que sous Windows"))
    }
}

impl Canal for Reel {
    fn demander(&self, question: &Question) -> Reponse {
        if self.ecran {
            if let Some(f) = &self.fenetre {
                // Une fenetre fermee refuse : on ne retombe PAS sur le terminal, l'humain a dit non.
                return f.demander(question);
            }
        }
        if let Some(t) = &self.terminal {
            return t.demander(question);
        }
        Reponse::Refus(refus(SANS_HUMAIN))
    }
}

// ------------------------------------------------------------------ le terminal

#[cfg(unix)]
fn terminal_du_poste() -> Option<Box<dyn Canal>> {
    terminal_unix::Tty::presente().then(|| Box::new(terminal_unix::Tty) as Box<dyn Canal>)
}

/// Windows : la console, par l'API de la console (CONIN$ / CONOUT$, saisie sans echo) que fait la bibliotheque `rpassword`.
/// Comme sous Unix, ni l'entree ni la sortie standard : une console absente (un agent sans terminal) refuse.
#[cfg(windows)]
fn terminal_du_poste() -> Option<Box<dyn Canal>> {
    Some(Box::new(terminal_windows::Console))
}

#[cfg(not(any(unix, windows)))]
fn terminal_du_poste() -> Option<Box<dyn Canal>> {
    None
}

#[cfg(windows)]
mod terminal_windows {
    use super::{Canal, Question, Reponse};
    use std::sync::mpsc;
    use std::time::Duration;

    /// Combien de temps on attend l'humain avant de refuser.
    const ATTENTE: Duration = Duration::from_secs(180);

    /// La console de ce processus. NON COMPILE NI ESSAYE DEPUIS LE CONTENEUR (pas de cible Windows) : a essayer sur le poste.
    pub struct Console;

    impl Canal for Console {
        fn demander(&self, q: &Question) -> Reponse {
            let mut invite = format!("\n{}\n", q.titre);
            for l in &q.lignes {
                invite.push_str(&format!("  {}\n", l));
            }
            if q.precedent_refuse {
                invite.push_str(&format!("  Mot de passe refusé (essai {}).\n", q.essai));
            }
            invite.push_str(super::invite(q, super::INVITE_DU_TERMINAL));
            let (envoi, recu) = mpsc::channel();
            std::thread::spawn(move || {
                // Le delai passe, plus personne n'attend ce qui a ete tape.
                if let Err(parti) = envoi.send(rpassword::prompt_password(invite)) {
                    drop(parti);
                }
            });
            match recu.recv_timeout(ATTENTE) {
                Ok(Ok(m)) => Reponse::Mot(socle::secret::Secret::nouveau(m.trim_end_matches(['\r', '\n']).to_string())),
                Ok(Err(e)) => Reponse::Refus(socle::refus!("La console ne se lit pas ({}) : refusé. Rien n'est parti.", e)),
                Err(mpsc::RecvTimeoutError::Timeout | mpsc::RecvTimeoutError::Disconnected) => Reponse::Refus(socle::echec::refus("Rien n'a été tapé (délai dépassé, ou pas de console) : refusé. Rien n'est parti.")),
            }
        }
    }
}

#[cfg(unix)]
mod terminal_unix {
    use super::{Canal, Question, Reponse};
    use socle::echec::{refus_avec, Lieu};
    use std::fs::{File, OpenOptions};
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::time::Duration;

    /// Combien de temps on attend l'humain avant de refuser.
    const ATTENTE: Duration = Duration::from_secs(180);

    /// Le terminal de commande de ce processus, ouvert par son nom : ni l'entree standard (une commande y recoit sa
    /// demande JSON), ni la sortie (un agent la lit), le terminal lui-meme. Un processus sans terminal ne l'ouvre pas.
    pub struct Tty;

    fn ouvrir() -> std::io::Result<File> {
        OpenOptions::new().read(true).write(true).open("/dev/tty")
    }

    impl Tty {
        pub fn presente() -> bool {
            match ouvrir() {
                Ok(_) => true,
                // Un processus sans terminal ne l'ouvre pas : c'est la reponse.
                Err(sans) => {
                    drop(sans);
                    false
                }
            }
        }
    }

    /// `stty` avec le terminal pour entree ; sa sortie si elle reussit, sinon ce qui l'en empeche.
    fn stty(tty: &File, args: &[&str]) -> std::io::Result<String> {
        let entree = tty.try_clone()?;
        let sortie = Command::new("stty").args(args).stdin(Stdio::from(entree)).stderr(Stdio::null()).output()?;
        if !sortie.status.success() {
            return Err(std::io::Error::other(sortie.status.to_string()));
        }
        Ok(String::from_utf8_lossy(&sortie.stdout).trim().to_string())
    }

    /// Le refus du terminal, et ce qu'il a dit a part.
    #[track_caller]
    fn refus_du_terminal(phrase: &str, detail: impl std::fmt::Display) -> Reponse {
        Reponse::Refus(refus_avec(phrase, Lieu { detail: Some(detail.to_string()), ..Lieu::default() }))
    }

    /// Le refus d'un terminal qui ne masque pas la saisie, et ce qu'il a dit a part.
    #[track_caller]
    fn sans_masque(detail: std::io::Error) -> Reponse {
        refus_du_terminal("Ce terminal ne sait pas masquer la saisie : rien n'est tapé, refusé. Rien n'est parti.", detail)
    }

    impl Canal for Tty {
        fn demander(&self, q: &Question) -> Reponse {
            let mut tty = match ouvrir() {
                Ok(t) => t,
                Err(e) => return refus_du_terminal(super::SANS_HUMAIN, e),
            };
            // L'etat du terminal avant, pour le rendre tel quel : pas de saisie sans pouvoir masquer l'echo.
            let avant = match stty(&tty, &["-g"]) {
                Ok(a) => a,
                Err(e) => return sans_masque(e),
            };
            if let Err(e) = stty(&tty, &["-echo"]) {
                return sans_masque(e);
            }
            let mut invite = format!("\n{}\n", q.titre);
            for l in &q.lignes {
                invite.push_str(&format!("  {}\n", l));
            }
            if q.precedent_refuse {
                invite.push_str(&format!("  Mot de passe refusé (essai {}).\n", q.essai));
            }
            invite.push_str(super::invite(q, super::INVITE_DU_TERMINAL));
            let posee = write!(tty, "{}", invite).and_then(|()| tty.flush()).and_then(|()| tty.try_clone());
            let ligne = match posee {
                Ok(l) => {
                    let (envoi, recu) = mpsc::channel();
                    std::thread::spawn(move || {
                        let mut ligne = String::new();
                        let lu = BufReader::new(l).read_line(&mut ligne).map(|_| ligne).map_err(|e| e.to_string());
                        // Le delai passe, plus personne n'attend ce qui a ete tape.
                        if let Err(parti) = envoi.send(lu) {
                            drop(parti);
                        }
                    });
                    recu.recv_timeout(ATTENTE)
                }
                Err(e) => Ok(Err(e.to_string())),
            };
            // Rendre le terminal dans tous les cas : un terminal qui reste sans echo se dit.
            if let Err(e) = stty(&tty, &[&avant]).and_then(|_| writeln!(tty)) {
                return refus_du_terminal("Le terminal n'a pas été rendu tel qu'il était (sa saisie reste masquée) : refusé. Rien n'est parti.", e);
            }
            match ligne {
                Ok(Ok(l)) => Reponse::Mot(socle::secret::Secret::nouveau(l.trim_end_matches(['\r', '\n']).to_string())),
                Ok(Err(e)) => refus_du_terminal("Le terminal ne se lit pas : refusé. Rien n'est parti.", e),
                Err(mpsc::RecvTimeoutError::Timeout | mpsc::RecvTimeoutError::Disconnected) => Reponse::Refus(socle::echec::refus("Rien n'a été tapé (délai dépassé ou terminal fermé) : refusé. Rien n'est parti.")),
            }
        }
    }
}

// ====================================================================================================== les tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coffre::oublier_mot_de_passe_tape;
    use droit::contexte::Contexte;
    use std::path::PathBuf;
    use std::sync::{Mutex, MutexGuard};

    // Tout ce que ces tests inventent : un mot de passe du logiciel, des secrets d'organisme. Rien de reel.
    const LOGICIEL: &str = "Logiciel-de-test-0801";
    const NET: &str = "SecretNet-fictif-4471";
    const BOITE: &str = "boite-fictive-9921";

    /// La demande des actes de ces tests.
    fn demande(geste: &str) -> DemandeDuMotDePasse {
        DemandeDuMotDePasse::de(&QuiOuvre::Compagnie("La Compagnie d'essai".into()), geste)
    }

    // `PUPPETPAIE_CLE` est une variable du processus : un test a la fois y touche.
    static TOUR: Mutex<()> = Mutex::new(());

    struct Monde {
        _tour: MutexGuard<'static, ()>,
        racine: PathBuf,
        /// Le poste qui a ferme le coffre (sa cle y est).
        poste_a: PathBuf,
        /// Le poste d'ici (`PUPPETPAIE_CLE`) : sans la cle du coffre -- l'« AppData virtuel » d'un agent sous Windows.
        poste_b: PathBuf,
    }

    impl Monde {
        fn ctx(&self) -> Contexte {
            Contexte::nouveau(&self.racine, None).unwrap()
        }

        fn coffre_a(&self) -> Coffre {
            Coffre { racine: self.racine.clone(), dossier_cle: self.poste_a.clone(), maintenant: socle::piece::Zone::lue("2026-10-08T10:00:00", socle::piece::format::InstantIso).valeur().unwrap(), variables: Default::default() }
        }
    }

    impl Drop for Monde {
        fn drop(&mut self) {
            oublier_mot_de_passe_tape();
            std::env::remove_var("PUPPETPAIE_CLE");
            std::env::remove_var("PUPPETPAIE_MOTDEPASSE");
        }
    }

    /// Un coffre ferme par le mot de passe du logiciel, sur un poste A, trois secrets ; le processus est sur un poste B.
    fn monde() -> Monde {
        let tour = TOUR.lock().unwrap();
        let racine = crate::racine_d_essai(false);
        let poste_a = racine.join("poste-a");
        let poste_b = racine.join("poste-b");
        std::fs::create_dir_all(&poste_b).unwrap();
        for v in ["PUPPETPAIE_MOTDEPASSE", "NET_ENTREPRISES_MOTDEPASSE", "URSSAF_MOTDEPASSE", "COURRIEL_MOTDEPASSE", "COURRIEL_COMPTE"] {
            std::env::remove_var(v);
        }
        oublier_mot_de_passe_tape();
        let m = Monde { _tour: tour, racine, poste_a, poste_b };
        let c = m.coffre_a();
        c.poser_ouverture(&Secret::nouveau(LOGICIEL), None).unwrap();
        crate::coffre::retenir_mot_de_passe_tape(&Secret::nouveau(LOGICIEL));
        c.poser("net-entreprises", &Secret::nouveau(NET), None).unwrap();
        c.poser("courriel", &Secret::nouveau(BOITE), Some("moi@exemple.com")).unwrap();
        oublier_mot_de_passe_tape();
        std::env::set_var("PUPPETPAIE_CLE", &m.poste_b);
        m
    }

    fn le_poste_n_ouvre_pas(m: &Monde) -> bool {
        let r = crate::consultation::mot_de_passe_de_consultation(&m.ctx(), "net-entreprises");
        r.is_err()
    }

    /// La phrase du refus d'un acte reel demande sans preuve.
    /// La question a part, la porte la pose (`ATaper::taper`).
    fn proteger_un_acte(m: &Monde) -> String {
        let e = crate::preuve::verifier_preuve(&m.ctx(), None, &demande("déposer en réel la DSN de septembre 2026")).unwrap_err();
        match e.forme_a_part::<ATaper>() {
            Some(a) => a.taper().unwrap_err().phrase,
            None => e.phrase,
        }
    }

    // ------------------------------------------------------------ le mot de passe tape ouvre tout

    #[test]
    fn un_mauvais_mot_de_passe_n_ouvre_pas_et_ne_dit_rien_du_secret() {
        let m = monde();
        let mauvais = "Pas-le-bon-mot-de-passe-77";
        crate::coffre::retenir_mot_de_passe_tape(&Secret::nouveau(mauvais));
        for r in [
            crate::consultation::mot_de_passe_de_consultation(&m.ctx(), "net-entreprises").map(|_| ()).map_err(|e| e.phrase),
            crate::boite::mot_de_passe(&m.racine).map(|_| ()).map_err(|e| e.phrase),
            crate::preuve::motdepasse_organisme(&m.ctx(), "net-entreprises", None).map(|_| ()).map_err(|e| e.phrase),
        ] {
            let dit = r.expect_err("un mauvais mot de passe ne doit rien ouvrir");
            for secret in [NET, BOITE, LOGICIEL, mauvais] {
                assert!(!dit.contains(secret), "le refus ne doit nommer aucun mot de passe : {}", dit);
            }
        }
    }

    // ------------------------------------------------------------ l'acte reel : le moteur demande

    #[test]
    fn un_acte_reel_sans_demande_acceptee_est_refuse() {
        let m = monde();
        // Rien d'installe : la bibliotheque seule refuse, avec la phrase qui dit quoi faire.
        let dit = proteger_un_acte(&m);
        assert!(dit.contains("aucun humain") && dit.contains("terminal"), "{}", dit);
        // La fenetre fermee refuse.
        let fermee = Rc::new(Fausse::ferme());
        {
            let _g = installer(fermee.clone());
            assert!(proteger_un_acte(&m).contains("Fenêtre fermée"));
        }
        assert_eq!(fermee.nombre(), 1);
        // Trois mauvais mots de passe refusent, et la demande s'arrete la.
        let mauvaise = Rc::new(Fausse::mot("Pas-le-bon-mot-de-passe-77"));
        {
            let _g = installer(mauvaise.clone());
            let dit = proteger_un_acte(&m);
            assert!(dit.contains("refus") && !dit.contains("Pas-le-bon"), "{}", dit);
        }
        assert_eq!(mauvaise.nombre(), ESSAIS as usize);
        assert!(le_poste_n_ouvre_pas(&m));
    }

    #[test]
    fn la_question_dit_ce_qui_part_et_ne_porte_aucun_secret() {
        let m = monde();
        let f = Rc::new(Fausse::mot(LOGICIEL));
        let _g = installer(f.clone());
        assert!(mot_de_passe_de_l_acte(&m.racine, &demande("envoyer les documents de septembre 2026 à Ana, Bo et Cy")).is_ok());
        let q = &f.questions()[0];
        let texte = format!("{} {}", q.titre, q.lignes.join(" | "));
        for attendu in ["PuppetPaie : le mot de passe du logiciel", "de La Compagnie d'essai", "envoyer les documents de septembre 2026 à Ana, Bo et Cy"] {
            assert!(texte.contains(attendu), "{}", texte);
        }
        assert!(!q.seance);
        for secret in [NET, BOITE, LOGICIEL] {
            assert!(!texte.contains(secret));
        }
    }

    #[test]
    fn ni_la_variable_ni_le_mot_de_passe_retenu_ni_la_seance_ne_prouvent_un_acte() {
        let m = monde();
        // Le mot de passe est LA, par les trois voies qui ouvrent le coffre : aucune ne vaut aval.
        std::env::set_var("PUPPETPAIE_MOTDEPASSE", LOGICIEL);
        crate::coffre::retenir_mot_de_passe_tape(&Secret::nouveau(LOGICIEL));
        {
            let _g = installer(Rc::new(Fausse::mot(LOGICIEL)));
            assert!(matches!(ouvrir_seance(&m.racine, &QuiOuvre::Compagnie("La Compagnie d'essai".into())), Verdict::Accepte));
        }
        assert!(proteger_un_acte(&m).contains("aucun humain"));
        // Et la charge de la route, elle, reste une preuve (la fenetre Tk, la page) : le mot de passe tape y arrive.
        let preuve = crate::preuve::Preuve { motdepasse: Some(Secret::nouveau(LOGICIEL)), ..Default::default() };
        assert!(crate::preuve::verifier_preuve(&m.ctx(), Some(&preuve), &demande("x")).is_ok());
        let mauvaise = crate::preuve::Preuve { motdepasse: Some(Secret::nouveau("Pas-le-bon-mot-de-passe-77")), ..Default::default() };
        assert!(crate::preuve::verifier_preuve(&m.ctx(), Some(&mauvaise), &demande("x")).is_err());
    }

    // ------------------------------------------------------------ la seance

    #[test]
    fn la_seance_ouvre_le_coffre_mais_n_autorise_pas_un_acte_reel() {
        let m = monde();
        assert!(le_poste_n_ouvre_pas(&m));
        let f = Rc::new(Fausse::mot(LOGICIEL));
        {
            let _g = installer(f.clone());
            assert!(matches!(ouvrir_seance(&m.racine, &QuiOuvre::Compagnie("La Compagnie d'essai".into())), Verdict::Accepte));
        }
        assert!(f.questions()[0].seance);
        // Plus rien de retenu en memoire : c'est la seance GARDEE (12 h) qui ouvre, dans un processus neuf.
        oublier_mot_de_passe_tape();
        let lu = crate::consultation::mot_de_passe_de_consultation(&m.ctx(), "net-entreprises").unwrap();
        assert_eq!(lu.as_ref().map(Secret::devoiler), Some(NET));
        assert_eq!(crate::boite::mot_de_passe(&m.racine).unwrap().devoiler(), BOITE);
        // Mais un acte reel, lui, redemande -- et sans humain, refuse.
        assert!(proteger_un_acte(&m).contains("aucun humain"));
    }

    // ------------------------------------------------------------ sans humain

    fn tout_refuse(r: Reponse) -> String {
        match r {
            Reponse::Refus(e) => e.phrase,
            Reponse::Mot(_) => panic!("la demande aurait du refuser"),
        }
    }

    fn q() -> Question {
        question(&demande("x"), 1, false, false)
    }

    #[test]
    fn sans_ecran_ni_terminal_la_demande_refuse() {
        let sans = Reel { ecran: false, fenetre: None, terminal: None };
        assert_eq!(tout_refuse(sans.demander(&q())), SANS_HUMAIN);
        // Un ecran sans fenetre ni terminal ne suffit pas non plus.
        let ecran_seul = Reel { ecran: true, fenetre: None, terminal: None };
        assert_eq!(tout_refuse(ecran_seul.demander(&q())), SANS_HUMAIN);
        // Une fenetre sans ecran ne s'ouvre pas.
        let fenetre_sans_ecran = Reel { ecran: false, fenetre: Some(Box::new(Fausse::mot("x"))), terminal: None };
        assert_eq!(tout_refuse(fenetre_sans_ecran.demander(&q())), SANS_HUMAIN);
    }

}
