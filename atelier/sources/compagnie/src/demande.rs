//! La demande du mot de passe du logiciel, faite PAR LE MOTEUR : une IA ne fait rien de reel sans humain.
//!
//! Pour un acte qui engage -- depot reel, envoi aux salaries, demande de signature, tout ce que
//! `preuve::verifier_preuve` et `coffre::exiger_mot_de_passe` gardent --, le moteur demande LUI-MEME le mot de
//! passe, par un canal qu'un agent ne tient pas : la boite de la page, dans la fenetre, qui met ce qu'on y tape dans la
//! charge (`preuve::Preuve`) ; hors de la fenetre, si un humain est au terminal, la question dans le terminal, SANS ECHO ;
//! sinon (un agent seul, un conteneur), REFUS, avec une phrase qui dit pourquoi et quoi faire.
//!
//! L'APPELANT (une route, une commande, un agent) NE RECOIT QUE `Accepte` OU `Refuse(phrase)`. Le mot de passe tape
//! est verifie ICI contre le coffre, retenu pour la suite de la commande (il ouvre le coffre : `coffre::
//! retenir_mot_de_passe_tape`), et ne va nulle part ailleurs : ni fichier, ni journal, ni erreur, ni sortie. Une demande
//! refusee ne laisse rien derriere elle.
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
/// une seule enveloppe) : le sien, que dit son nom. `routes::coffre::qui_ouvre` le dit d'une compagnie.
#[derive(Clone, Debug, PartialEq)]
pub struct QuiOuvre(pub String);

impl QuiOuvre {
    /// De qui est le mot de passe, en mots : « de la Compagnie du Fil de Fer ».
    fn de_qui(&self) -> String {
        socle::texte::de(&self.0)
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
pub const SANS_HUMAIN: &str = "Rien n'est parti : aucun humain n'est là pour taper le mot de passe du logiciel. \
Un acte réel ne se fait pas sans lui : le lancer depuis la fenêtre PuppetPaie, qui le demande, ou depuis un terminal ouvert par vous.";

/// La question que pose la fenetre ou le terminal : la demande, mot pour mot (`DemandeDuMotDePasse`).
fn question(demande: &DemandeDuMotDePasse, essai: u8, precedent_refuse: bool, seance: bool) -> Question {
    Question { titre: demande.titre.to_string(), lignes: vec![demande.de_qui.to_string(), demande.pour.to_string()], essai, precedent_refuse, seance, invite: None }
}

/// Pose la question jusqu'a `ESSAIS` fois ; rend le mot de passe qui ouvre le coffre de `racine`, ou la phrase du refus.
/// Le mot de passe sort d'ici vers l'appelant interne seul (jamais vers un agent) ; rien d'autre n'en garde trace.
fn obtenir(racine: &Path, canal: &dyn Canal, demande: &DemandeDuMotDePasse, seance: bool) -> R<Secret> {
    let coffre = Coffre::du_poste(racine);
    let mut refuse = false;
    for essai in 1..=ESSAIS {
        // Attendre un humain n'ecrit rien : hors de la marche (`socle::marche`).
        match socle::marche::dehors(|| canal.demander(&question(demande, essai, refuse, seance))) {
            Reponse::Refus(e) => return Err(e),
            Reponse::Mot(m) => {
                if m.devoiler().is_empty() {
                    return Err(socle::refus!("Rien n'a été tapé : refusé."));
                }
                // Un coffre illisible ne dit rien du mot de passe : son refus est celui du coffre.
                if coffre.verifier_ouverture(&m)? {
                    return Ok(m);
                }
                refuse = true;
            }
        }
    }
    Err(refus(demande.refus(&socle::mots!("Rien n'est parti."))))
}

fn sans_mot_de_passe_pose(racine: &Path) -> Option<Echec> {
    match Coffre::du_poste(racine).ouverture_exigee() {
        Ok(true) => None,
        Ok(false) => Some(socle::refus!("Aucun mot de passe du logiciel n'est posé : rien ne peut partir en réel. Le poser d'abord (la fenêtre PuppetPaie le demande à sa première ouverture). Rien n'est parti.")),
        Err(e) => Some(e),
    }
}

/// Demande l'aval d'un humain pour le geste que `demande` dit. Accepte : le mot de passe verifie est retenu pour la suite
/// de la commande (il ouvre le coffre). Refuse : rien n'est retenu, rien n'est ecrit.
pub fn autoriser_acte(racine: &Path, demande: &DemandeDuMotDePasse) -> Verdict {
    match mot_de_passe_de_l_acte(racine, demande) {
        Ok(m) => {
            retenir_mot_de_passe_tape(&m);
            Verdict::Accepte
        }
        Err(e) => Verdict::Refuse(e),
    }
}

/// Le mot de passe qu'un humain tape pour un acte de la compagnie `racine`, verifie sur son coffre et RENDU a l'appelant,
/// qui le passe comme preuve au geste. Rien n'est retenu ici. Refuse comme `autoriser_acte` : sans mot de passe pose, sans humain, fenetre fermee.
pub fn mot_de_passe_de_l_acte(racine: &Path, demande: &DemandeDuMotDePasse) -> R<Secret> {
    if let Some(e) = sans_mot_de_passe_pose(racine) {
        return Err(e);
    }
    let Some(canal) = canal_installe() else { return Err(refus(SANS_HUMAIN)) };
    obtenir(racine, canal.as_ref(), demande, false)
}

/// LA SEANCE DE LA COMPAGNIE `racine`, que `motdepasse` ouvre : gardee `DUREE_DE_LA_SEANCE` sur ce poste, elle sert
/// chaque processus qui ouvre cette compagnie (la fenetre, la ligne de commande), qui ne
/// redemande donc pas le mot de passe. Elle n'autorise aucun acte reel.
pub fn garder_la_seance(racine: &Path, motdepasse: &Secret) -> R<()> {
    let coffre = Coffre::du_poste(racine);
    let fin = coffre.maintenant.plus_duree(DUREE_DE_LA_SEANCE).ok_or_else(|| refus(socle::date::HORS_CALENDRIER))?;
    coffre.garder_ouverture(motdepasse, fin)?;
    Ok(())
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
        garder_la_seance(racine, &m)?;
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
/// Rend le texte tape, ou la phrase du refus. RIEN n'est verifie ici (ce n'est pas une preuve d'acte : `autoriser_acte` en est
/// une) et RIEN n'est retenu : l'appelant range le secret et le laisse tomber. Un texte vide est un refus.
pub fn saisir_secret(titre: &str, lignes: &[String], invite: &str) -> R<Secret> {
    let Some(canal) = canal_installe() else { return Err(refus(SANS_HUMAIN_SAISIE)) };
    let question = Question { titre: titre.into(), lignes: lignes.to_vec(), essai: 1, precedent_refuse: false, seance: false, invite: Some(invite.into()) };
    match canal.demander(&question) {
        Reponse::Mot(m) if m.devoiler().is_empty() => Err(socle::refus!("Rien n'a été tapé : rien n'est posé.")),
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
        return Err(socle::refus!("Les deux saisies diffèrent. Rien n'a été posé."));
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
            None => Reponse::Refus(socle::refus!("Fenêtre fermée : refusé. Rien n'est parti.")),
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
    Ok(match fausse_des_essais(racine)? {
        Some(f) => f,
        None => Rc::new(Reel::du_poste()?),
    })
}

/// LE CANAL D'UNE ROUTE QUE LA FENETRE SERT A UN PROGRAMME (`moteur route`, l'assistant) : le mot de passe ne se tape que dans une
/// boite de la fenetre, d'un clic de la personne (`ParLaFenetre`) ; le terminal d'ou la fenetre a ete lancee n'y sert pas. La
/// fausse demande des essais, comme pour `moteur route`.
pub fn canal_de_la_fenetre(racine: &Path) -> R<Rc<dyn Canal>> {
    Ok(match fausse_des_essais(racine)? {
        Some(f) => f,
        None => Rc::new(ParLaFenetre),
    })
}

/// La fausse demande des essais, quand ils la posent pour une compagnie dont les envois sont joues.
fn fausse_des_essais(racine: &Path) -> R<Option<Rc<dyn Canal>>> {
    // Le branchement de la compagnie ne se lit que pour la fausse demande des essais ; s'il ne se lit pas, la route refuse.
    Ok(match variable(VARIABLE_ESSAIS)? {
        Some(m) if disque::garde_reseau::en_essai() && crate::demo::branchement(racine)?.joue() => Some(Rc::new(Fausse::mot(&m)) as Rc<dyn Canal>),
        Some(_) | None => None,
    })
}

/// Ce que dit une route qu'un programme fait servir a la fenetre, et qui a besoin du mot de passe du logiciel.
pub const DANS_LA_FENETRE: &str = "Rien n'est parti : cet acte demande le mot de passe du logiciel. La personne le fait elle-même dans la fenêtre PuppetPaie : elle ouvre son écran, clique, et y tape son mot de passe.";

/// Le canal d'une route qu'un programme fait servir a la fenetre : il refuse, la personne fait l'acte.
pub struct ParLaFenetre;

impl Canal for ParLaFenetre {
    fn demander(&self, _: &Question) -> Reponse {
        Reponse::Refus(refus(DANS_LA_FENETRE))
    }
}

// ------------------------------------------------------------------ la case de la fenetre

/// Ce que dit la fenetre quand sa case du mot de passe est restee vide : la personne est la, elle n'a rien tape.
pub const CASE_VIDE: &str = "Rien n'est parti : le mot de passe du logiciel n'est pas tapé. Le taper dans sa case, puis recommencer.";

/// Le canal de la page de la fenetre : le mot de passe se tape dans la case de sa boite, qui le met dans la charge
/// (`preuve::Preuve`) ; s'il manque a la charge, c'est que la case est restee vide.
pub struct CaseDeLaFenetre;

impl Canal for CaseDeLaFenetre {
    fn demander(&self, _: &Question) -> Reponse {
        Reponse::Refus(refus(CASE_VIDE))
    }
}

// ------------------------------------------------------------------ le canal reel

/// Le canal d'un poste : le terminal s'il y a un humain, sinon rien. A l'ecran, le mot de passe se tape dans la boite de la
/// page, qui le met dans la charge (`preuve::Preuve`).
pub struct Reel {
    /// Le terminal de l'humain (`/dev/tty`), saisie sans echo.
    pub terminal: Option<Box<dyn Canal>>,
}

impl Reel {
    /// Les canaux de CE poste, d'apres l'environnement du processus.
    pub fn du_poste() -> R<Reel> {
        Ok(Reel { terminal: terminal_du_poste() })
    }
}

/// La variable d'environnement `nom` : absente, ou son texte ; posee sans etre du texte, elle se refuse en se nommant.
fn variable(nom: &str) -> R<Option<String>> {
    match std::env::var(nom) {
        Ok(v) => Ok(Some(v)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => Err(socle::refus!("La variable d'environnement {} n'est pas du texte : elle ne se lit pas.", nom)),
    }
}

/// Ce qu'un terminal demande quand la question ne dit pas son invite (le navigateur n'a pas de terminal).
#[cfg(any(unix, windows))]
const INVITE_DU_TERMINAL: &str = "Mot de passe du logiciel (rien ne s'affiche) : ";

/// L'invite de la question `q`, ou `de_base` quand elle ne dit pas la sienne.
#[cfg(any(unix, windows))]
fn invite<'a>(q: &'a Question, de_base: &'a str) -> &'a str {
    match q.invite.as_deref() {
        Some(i) => i,
        None => de_base,
    }
}

impl Canal for Reel {
    fn demander(&self, question: &Question) -> Reponse {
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
                Err(mpsc::RecvTimeoutError::Timeout | mpsc::RecvTimeoutError::Disconnected) => Reponse::Refus(socle::refus!("Rien n'a été tapé (délai dépassé, ou pas de console) : refusé. Rien n'est parti.")),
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
                Err(mpsc::RecvTimeoutError::Timeout | mpsc::RecvTimeoutError::Disconnected) => Reponse::Refus(socle::refus!("Rien n'a été tapé (délai dépassé ou terminal fermé) : refusé. Rien n'est parti.")),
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
        DemandeDuMotDePasse::de(&QuiOuvre("La Compagnie d'essai".into()), geste)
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
            mur::contexte(&self.racine, None).unwrap()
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
    fn proteger_un_acte(m: &Monde) -> String {
        crate::preuve::verifier_preuve(&m.ctx(), None, &demande("déposer en réel la DSN de septembre 2026")).unwrap_err().phrase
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
        assert!(matches!(autoriser_acte(&m.racine, &demande("envoyer les documents de septembre 2026 à Ana, Bo et Cy")), Verdict::Accepte));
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
            assert!(matches!(ouvrir_seance(&m.racine, &QuiOuvre("La Compagnie d'essai".into())), Verdict::Accepte));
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
            assert!(matches!(ouvrir_seance(&m.racine, &QuiOuvre("La Compagnie d'essai".into())), Verdict::Accepte));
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
    fn sans_terminal_la_demande_refuse() {
        let sans = Reel { terminal: None };
        assert_eq!(tout_refuse(sans.demander(&q())), SANS_HUMAIN);
    }

}
