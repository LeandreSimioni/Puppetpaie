//! LA LECTURE D'UNE FORME : une donnee lue (un fichier, un bareme, la charge d'une route) est une structure derivee
//! (`serde::Deserialize`), dont chaque type porte `#[serde(deny_unknown_fields)]` (garde par
//! `moteur/tests/fichiers/structure.rs`) : une cle que la forme ne connait pas est refusee. Seule la reponse d'un tiers
//! (`ReponseDUnTiers`, Google) peut porter en plus des cles qu'on ignore a la porte (`lire_reponse_tiers`). `lire` est la
//! seule fonction qui la lit ; son refus est une phrase du moteur, la cle fautive (son chemin dans la donnee) et ce qui ne
//! va pas a part (`echec::Lieu`).
//!
//! C'est un des deux modules du BORD (avec `ecriture`, qui ecrit) : les seuls endroits ou le JSON se manipule sans forme
//! (seul `socle` depend de `serde_json`, `une_crate_ne_prend_qu_a_celles_du_dessous`) ; tout autre module passe par eux.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::echec::{refus_avec, Lieu, Echec, R};
use serde::de::DeserializeOwned;
use serde_json::Value;

// Un refus de lecture se note la ou la forme se lit (`#[track_caller]`), pas ici : aucune fermeture ne le construit.

/// LA LECTURE RAPIDE D'UN TEXTE JSON EN `T`, entier et rien apres : `None` s'il ne se lit pas ainsi. Chaque lecture de ce
/// fichier la tente d'abord ; seul un refus refait la lecture en suivant le chemin de chaque case (`serde_path_to_error`),
/// pour nommer la case fautive : ce suivi ne se paie que quand il sert.
fn vite<T: DeserializeOwned>(octets: &[u8]) -> Option<T> {
    serde_json::from_slice(octets).ok()
}

/// La donnee `v` lue en `T`. `phrase` est celle du refus, pour l'ecran (« Le barème livré ne se lit pas : le signaler au
/// développeur. ») ; le chemin de la cle et le detail vont a part. Elle se lit dans son texte (`lire_texte`) : un nombre
/// n'y passe jamais par un flottant, que la lecture d'une `Value` lui donnerait.
#[track_caller]
pub fn lire<T: DeserializeOwned>(v: &Value, phrase: &'static str) -> R<T> {
    let texte = v.to_string();
    if let Some(t) = vite(texte.as_bytes()) {
        return Ok(t);
    }
    let mut d = serde_json::Deserializer::from_str(&texte);
    match serde_path_to_error::deserialize(&mut d) { Ok(t) => Ok(t), Err(e) => Err(refus(phrase, None, &e, &texte, false)) }
}

thread_local! {
    /// Vrai le temps de lire une saisie (`lire_saisie`).
    static EN_SAISIE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// La phrase du dernier refus qu'un type a fait d'une saisie en sachant ou il cite ce qu'on a tape
    /// (`refus_qui_cite`) : la lecture de la saisie la reprend (`donnee_en_clair`), au lieu du texte que serde en garde.
    static DERNIER_REFUS_CITANT: RefCell<Option<PhraseQuiCite>> = const { RefCell::new(None) };
}

/// Ce qu'une faute de forme dit quand elle ne peut pas dire ce qui est venu.
const SANS_FORME: &str = "la valeur n'a pas la forme attendue";

/// LA PLACE DE CE QUI A ETE TAPE DANS UN GABARIT (`PhraseQuiCite::au_gabarit`) : un caractere de controle, qu'aucune
/// phrase du logiciel n'ecrit.
pub const A_CITER: &str = "\u{0}";

/// UNE PHRASE DE REFUS QUI SAIT CE QU'ELLE CITE : des mots du logiciel, et chaque valeur venue d'ailleurs (ce qui a ete
/// tape, un nom, un chemin, un nombre), a sa place. C'est la phrase de tout echec (`echec::Echec::phrase`). Elle ne
/// se fait que par ses constructeurs : des mots ecrits dans le code (`mots`, `From<&'static str>`), une valeur citee
/// (`citee`), un gabarit (`cite!` : chaque valeur inseree s'y dit comme son type le dit, `Citable`), un message libre
/// (`libre`) ; aucun ne prend un texte compose sans dire qu'il le cite. La personne la lit entiere, par une seule
/// methode (`dite`) : elle n'a ni `Display`, ni `Deref`, ni `Serialize` en clair. Ce qui part a l'editeur la prend
/// masquee (`masquee`, une `PhraseMasquee`), et son `Debug` aussi. Un message qu'un type a ecrit sans dire ou il cite
/// (`Error::custom`, hors de `refus_qui_cite`) ne se dit qu'a la personne : a l'editeur, et la ou rien ne se cite, il
/// devient « la valeur n'a pas la forme attendue ».
#[derive(Clone, PartialEq, Eq)]
pub struct PhraseQuiCite {
    morceaux: Vec<MorceauDePhrase>,
    /// La phrase entiere, faite une fois (`en(Dire::Entiere)`) : ce que la personne lit.
    dite: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MorceauDePhrase {
    /// Des mots du logiciel.
    Mots(String),
    /// Ce qui a ete tape, tel quel.
    Citee(String),
    /// Ce qui ne se dit que si l'on peut citer (« , pas le texte « x » »), et ce qui se dit sinon.
    SiCitee { citant: PhraseQuiCite, sinon: String },
    /// Le message d'un type, dont on ne sait pas ou il cite.
    Libre(String),
}

/// Comment une `PhraseQuiCite` se dit.
enum Dire<'a> {
    Entiere,
    Masquee(&'a dyn Fn(&str) -> String),
    SansCiter,
}

impl PhraseQuiCite {
    /// La phrase de ces morceaux, sa forme entiere faite une fois.
    fn de(morceaux: Vec<MorceauDePhrase>) -> PhraseQuiCite {
        let mut p = PhraseQuiCite { morceaux, dite: String::new() };
        p.dite = p.en(&Dire::Entiere);
        p
    }

    /// DES MOTS ECRITS DANS LE CODE, qui ne citent rien. Un texte compose (`format!`) ne s'y met pas : il cite ce qu'il
    /// insere (`cite!`).
    pub fn mots(t: &'static str) -> PhraseQuiCite {
        PhraseQuiCite::de(vec![MorceauDePhrase::Mots(t.to_string())])
    }

    /// LES MOTS QUE CE FICHIER COMPOSE LUI-MEME : la traduction d'une faute de serde (`en_clair` : ce qu'on attend, la
    /// ligne et la colonne), le nom d'un mois ; ce qui est venu y est cite a part. Prive : hors d'ici, des mots ne sont
    /// que du texte ecrit dans le code (`mots`).
    pub(crate) fn mots_composes(t: String) -> PhraseQuiCite {
        PhraseQuiCite::de(vec![MorceauDePhrase::Mots(t)])
    }

    /// CE QUI EST VENU D'AILLEURS, `valeur`, seul et cite tout entier : ce qui a ete tape, un nom, un chemin, un texte relu
    /// dont on ne sait rien.
    pub fn citee(valeur: impl Into<String>) -> PhraseQuiCite {
        PhraseQuiCite::de(vec![MorceauDePhrase::Citee(valeur.into())])
    }

    /// LA PHRASE DU GABARIT `gabarit` (le texte litteral de `cite!`, ses `{}` a la place de chaque valeur), chaque place
    /// remplie de sa citation, dans l'ordre : le texte du gabarit sont des mots du logiciel, chaque valeur se dit comme son
    /// type le dit (`Citable`). La seule porte de `cite!`, qui tient qu'il y a une citation par place (`gabarit_juste`).
    #[doc(hidden)]
    pub fn du_gabarit(gabarit: &'static str, citations: Vec<Citation>) -> PhraseQuiCite {
        let mut citations = citations.into_iter();
        PhraseQuiCite::rempli(gabarit, |_| citations.next().map(|Citation(m)| m).unwrap_or_default())
    }

    /// LA MEME, D'UN GABARIT AUX PLACES NOMMEES (`{texte}`, `{max}` : `cite!(g, texte = …, max = …)`) : chaque place
    /// recoit la citation de son nom, autant de fois qu'elle revient (`gabarit_nomme_juste` tient que chaque nom est donne).
    #[doc(hidden)]
    pub fn du_gabarit_nomme(gabarit: &'static str, citations: Vec<(&'static str, Citation)>) -> PhraseQuiCite {
        PhraseQuiCite::rempli(gabarit, |nom| citations.iter().find(|(n, _)| *n == nom).map(|(_, Citation(m))| m.clone()).unwrap_or_default())
    }

    /// Le gabarit `gabarit`, son texte en mots, chaque place `{nom}` (`nom` vide pour `{}`) remplie par `place`.
    fn rempli(gabarit: &'static str, mut place: impl FnMut(&str) -> Vec<MorceauDePhrase>) -> PhraseQuiCite {
        let mut morceaux = Vec::new();
        let mut texte = String::new();
        let mut c = gabarit.chars().peekable();
        while let Some(x) = c.next() {
            match (x, c.peek()) {
                ('{', Some('{')) | ('}', Some('}')) => {
                    c.next();
                    texte.push(x);
                }
                ('{', _) => {
                    let nom: String = c.by_ref().take_while(|y| *y != '}').collect();
                    if !texte.is_empty() {
                        morceaux.push(MorceauDePhrase::Mots(std::mem::take(&mut texte)));
                    }
                    morceaux.extend(place(&nom));
                }
                _ => texte.push(x),
            }
        }
        if !texte.is_empty() {
            morceaux.push(MorceauDePhrase::Mots(texte));
        }
        PhraseQuiCite::de(morceaux)
    }

    /// La phrase suivie de `autre`.
    pub fn puis(self, autre: PhraseQuiCite) -> PhraseQuiCite {
        let mut morceaux = self.morceaux;
        morceaux.extend(autre.morceaux);
        PhraseQuiCite::de(morceaux)
    }

    /// La phrase suivie des mots `t`.
    pub fn puis_mots(self, t: &'static str) -> PhraseQuiCite {
        self.puis(PhraseQuiCite::mots(t))
    }

    /// La phrase suivie de ce qui a ete tape, `valeur`.
    pub fn puis_citee(self, valeur: impl Into<String>) -> PhraseQuiCite {
        self.puis(PhraseQuiCite::citee(valeur))
    }

    /// LA MEME, SANS LE POINT QUI LA FINIT, pour la mettre entre parentheses : un point que les mots du logiciel
    /// portent a la fin ; ce qui est cite n'y change pas.
    pub fn sans_point_final(self) -> PhraseQuiCite {
        let mut morceaux = self.morceaux;
        if let Some(MorceauDePhrase::Mots(t)) = morceaux.last_mut() {
            let garde = t.trim_end_matches('.').len();
            t.truncate(garde);
        }
        PhraseQuiCite::de(morceaux)
    }

    /// Les phrases `toutes`, l'une apres l'autre, separees des mots `entre` ; aucune : la phrase vide.
    pub fn jointes(toutes: impl IntoIterator<Item = PhraseQuiCite>, entre: &'static str) -> PhraseQuiCite {
        let mut morceaux = Vec::new();
        for (i, p) in toutes.into_iter().enumerate() {
            if i > 0 {
                morceaux.push(MorceauDePhrase::Mots(entre.to_string()));
            }
            morceaux.extend(p.morceaux);
        }
        PhraseQuiCite::de(morceaux)
    }

    /// LA MEME PHRASE, OU LES MOTS DU LOGICIEL `de` DEVIENNENT `par` : ce qui est cite n'y change pas.
    pub fn mots_remplaces(self, de: &'static str, par: &'static str) -> PhraseQuiCite {
        let morceaux = self
            .morceaux
            .into_iter()
            .map(|m| match m {
                MorceauDePhrase::Mots(t) => MorceauDePhrase::Mots(t.replace(de, par)),
                autre => autre,
            })
            .collect();
        PhraseQuiCite::de(morceaux)
    }

    /// `citant` la ou l'on cite, `sinon` la ou l'on ne cite pas.
    fn si_citee(citant: PhraseQuiCite, sinon: &str) -> PhraseQuiCite {
        PhraseQuiCite::de(vec![MorceauDePhrase::SiCitee { citant, sinon: sinon.to_string() }])
    }

    /// Le message `m` d'un type ou d'un refus, dont on ne sait pas ou il cite : la personne le lit entier, l'editeur
    /// recoit « la valeur n'a pas la forme attendue ».
    pub fn libre(m: &str) -> PhraseQuiCite {
        PhraseQuiCite::de(vec![MorceauDePhrase::Libre(m.to_string())])
    }

    /// LA PHRASE ENTIERE, telle que la personne qui a tape la lit : l'ecran, la reponse d'une route, un courriel. La
    /// seule facon de la lire en clair ; ce qui part a l'editeur la prend masquee (`masquee`).
    pub fn dite(&self) -> String {
        self.dite.clone()
    }

    /// La phrase entiere, empruntee (`dite`).
    pub fn dite_ici(&self) -> &str {
        &self.dite
    }

    /// LA PHRASE TELLE QU'ELLE PART A L'EDITEUR, par le seul masque (`masque::masquer`) : des mots du logiciel, et chaque
    /// valeur citee reduite a sa forme ; un message libre devient « la valeur n'a pas la forme attendue ».
    pub fn masquee(&self) -> PhraseMasquee {
        PhraseMasquee(self.en(&Dire::Masquee(&crate::masque::masquer)))
    }

    /// LA PHRASE `self`, OU `ancienne` VIENT A CHAQUE PLACE QUE `place` Y TIENT (une valeur citee faite de `place` :
    /// `Echec::reformuler`, dont la phrase neuve se compose avec `place` pour l'ancienne). Les mots et les citations de
    /// l'ancienne restent ce qu'ils sont ; ce qui entoure `place` dans une meme citation reste cite.
    pub(crate) fn a_la_place(self, place: &str, ancienne: &PhraseQuiCite) -> PhraseQuiCite {
        let mut morceaux = Vec::new();
        for m in self.morceaux {
            match m {
                MorceauDePhrase::Citee(v) if v.contains(place) => {
                    for (i, autour) in v.split(place).enumerate() {
                        if i > 0 {
                            morceaux.extend(ancienne.morceaux.iter().cloned());
                        }
                        if !autour.is_empty() {
                            morceaux.push(MorceauDePhrase::Citee(autour.to_string()));
                        }
                    }
                }
                autre => morceaux.push(autre),
            }
        }
        PhraseQuiCite::de(morceaux)
    }

    /// LA PHRASE D'UNE DONNEE DONT LES VALEURS NE SE DISENT JAMAIS (`lire_texte_sans_valeur`) : sans rien de ce qui est
    /// venu. Une phrase qui cite sans le dire a part (`citee` hors d'un `si_citee`) ne se dit pas : « la valeur n'a pas
    /// la forme attendue ».
    fn sans_citer(&self) -> PhraseMasquee {
        match self.morceaux.iter().any(|m| matches!(m, MorceauDePhrase::Citee(_))) {
            true => PhraseMasquee::mots(SANS_FORME),
            false => PhraseMasquee(self.en(&Dire::SansCiter)),
        }
    }

    fn en(&self, dire: &Dire) -> String {
        let mut out = String::new();
        for m in &self.morceaux {
            match (m, dire) {
                (MorceauDePhrase::Mots(t), _) => out.push_str(t),
                (MorceauDePhrase::Citee(v), Dire::Entiere) => out.push_str(v),
                (MorceauDePhrase::Citee(v), Dire::Masquee(changer)) => out.push_str(&changer(v)),
                (MorceauDePhrase::Citee(_), Dire::SansCiter) => out.push_str(SANS_FORME),
                (MorceauDePhrase::SiCitee { citant, .. }, Dire::Entiere | Dire::Masquee(_)) => out.push_str(&citant.en(dire)),
                (MorceauDePhrase::SiCitee { sinon, .. }, Dire::SansCiter) => out.push_str(sinon),
                (MorceauDePhrase::Libre(t), Dire::Entiere) => out.push_str(t),
                (MorceauDePhrase::Libre(_), Dire::Masquee(_) | Dire::SansCiter) => out.push_str(SANS_FORME),
            }
        }
        out
    }
}

/// Une phrase qui sait ce qu'elle cite se montre a un developpeur masquee : sa forme de l'editeur.
impl std::fmt::Debug for PhraseQuiCite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PhraseQuiCite({:?})", self.masquee().0)
    }
}

/// UNE PHRASE MASQUEE : ce qui part a l'editeur (un incident, le fil du moteur, un bilan, ce qu'un refus porte a part),
/// et seulement cela. Elle ne se fait que par le masque : une phrase qui sait ce qu'elle cite, masquee
/// (`PhraseQuiCite::masquee`) ; un texte dont on ne sait rien, masque tout entier (`du_texte`) ; des mots ecrits dans le
/// code (`mots`). Chaque canal vers l'editeur ne prend qu'elle : une valeur en clair n'y entre pas.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PhraseMasquee(String);

impl PhraseMasquee {
    /// Des mots ecrits dans le code : ils ne citent rien.
    pub fn mots(t: &'static str) -> PhraseMasquee {
        PhraseMasquee(t.to_string())
    }

    /// UN TEXTE DONT ON NE SAIT PAS CE QU'IL CITE (le message d'une bibliotheque, ce qu'une page a vu casser, une ligne
    /// relue) : masque tout entier (`masque::masquer`), seuls les codes de rubrique DSN gardes.
    pub fn du_texte(t: &str) -> PhraseMasquee {
        PhraseMasquee(crate::masque::masquer(t))
    }

    /// Le message d'une erreur (`Display`), dont on ne sait pas ce qu'il cite : masque tout entier (`du_texte`).
    pub fn de_l_erreur(e: &dyn std::fmt::Display) -> PhraseMasquee {
        PhraseMasquee::du_texte(&e.to_string())
    }

    /// UN TEXTE MASQUE SAUF LES MOTS D'UN VOCABULAIRE QUI NE DESIGNENT PERSONNE (la table de lecture des bulletins,
    /// `masque::masquer_avec`).
    pub fn avec_vocabulaire(t: &str, vocabulaire: &std::collections::HashSet<String>) -> PhraseMasquee {
        PhraseMasquee(crate::masque::masquer_avec(t, vocabulaire))
    }

    /// La phrase suivie de `autre`.
    pub fn puis(mut self, autre: PhraseMasquee) -> PhraseMasquee {
        self.0.push_str(&autre.0);
        self
    }

    /// La phrase suivie des mots `t`.
    pub fn puis_mots(mut self, t: &'static str) -> PhraseMasquee {
        self.0.push_str(t);
        self
    }

    /// La phrase, ce que `motif` trouve remplace par les mots `par` : elle reste masquee (un regroupement qui ne doit pas
    /// distinguer deux montants les remplace par un mot).
    pub fn remplacee(self, motif: &regex::Regex, par: &'static str) -> PhraseMasquee {
        PhraseMasquee(motif.replace_all(&self.0, par).into_owned())
    }

    /// La phrase coupee a ses `n` premiers caracteres.
    pub fn coupee(self, n: usize) -> PhraseMasquee {
        PhraseMasquee(self.0.chars().take(n).collect())
    }

    /// La phrase suivie d'une forme masquee, ecrite en une ligne.
    pub fn puis_detail(mut self, d: &crate::masque::DetailMasque) -> PhraseMasquee {
        self.0.push_str(&crate::ecriture::json_en_ligne(d));
        self
    }

    /// Son texte, tel qu'il part.
    pub fn texte(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for PhraseMasquee {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Elle s'ecrit en son texte, marquee deja masquee : une forme qui la porte et qui part a l'editeur
/// (`masque::DetailMasque::de`) ne la remasque pas.
impl serde::Serialize for PhraseMasquee {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_newtype_struct(crate::masque::DEJA_MASQUE, &self.0)
    }
}

/// Relue (un refus garde dans un fichier, `Lieu`), elle se masque de nouveau tout entiere : ce qui est ecrit n'est pas
/// sur d'etre passe par le masque. Un texte deja masque n'y change pas (`X` reste `X`, `9` reste `9`).
impl<'de> serde::Deserialize<'de> for PhraseMasquee {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<PhraseMasquee, D::Error> {
        String::deserialize(d).map(|t| PhraseMasquee::du_texte(&t))
    }
}

impl From<&'static str> for PhraseMasquee {
    fn from(t: &'static str) -> PhraseMasquee {
        PhraseMasquee::mots(t)
    }
}

impl PartialEq<str> for PhraseQuiCite {
    fn eq(&self, autre: &str) -> bool {
        self.dite == autre
    }
}

impl PartialEq<&str> for PhraseQuiCite {
    fn eq(&self, autre: &&str) -> bool {
        self.dite == *autre
    }
}

impl PartialEq<String> for PhraseQuiCite {
    fn eq(&self, autre: &String) -> bool {
        &self.dite == autre
    }
}

/// Des mots ecrits dans le code : ils ne citent rien. Un `String` ne s'y convertit pas : ce qu'il compose, il le cite
/// (`cite!`).
impl From<&'static str> for PhraseQuiCite {
    fn from(t: &'static str) -> PhraseQuiCite {
        PhraseQuiCite::mots(t)
    }
}

/// LE GABARIT `g` D'UN `cite!` EST-IL JUSTE pour `n` valeurs : ses seules places sont `{}` (ni nom, ni position, ni
/// mise en forme : chaque valeur se dit par son type, `Citable`), et il y en a `n`. Les `{{` et `}}` sont du texte. Lu a
/// la compilation (`cite!`).
#[doc(hidden)]
pub const fn gabarit_juste(g: &str, n: usize) -> bool {
    let o = g.as_bytes();
    let mut i = 0;
    let mut places = 0;
    while i < o.len() {
        match o[i] {
            b'{' if i + 1 < o.len() && o[i + 1] == b'{' => i += 2,
            b'}' if i + 1 < o.len() && o[i + 1] == b'}' => i += 2,
            b'{' if i + 1 < o.len() && o[i + 1] == b'}' => {
                places += 1;
                i += 2;
            }
            b'{' | b'}' => return false,
            _ => i += 1,
        }
    }
    places == n
}

/// LE GABARIT `g` D'UN `cite!` AUX VALEURS NOMMEES `noms` EST-IL JUSTE : chaque place est `{nom}`, d'un nom donne (ni
/// `{}`, ni mise en forme). Lu a la compilation (`cite!`).
#[doc(hidden)]
pub const fn gabarit_nomme_juste(g: &str, noms: &[&str]) -> bool {
    let o = g.as_bytes();
    let mut i = 0;
    while i < o.len() {
        match o[i] {
            b'{' if i + 1 < o.len() && o[i + 1] == b'{' => i += 2,
            b'}' if i + 1 < o.len() && o[i + 1] == b'}' => i += 2,
            b'{' => {
                let debut = i + 1;
                let mut fin = debut;
                while fin < o.len() && o[fin] != b'}' {
                    fin += 1;
                }
                if fin == o.len() || fin == debut {
                    return false;
                }
                let mut k = 0;
                let mut trouve = false;
                while k < noms.len() && !trouve {
                    let n = noms[k].as_bytes();
                    if n.len() == fin - debut {
                        let mut j = 0;
                        while j < n.len() && n[j] == o[debut + j] {
                            j += 1;
                        }
                        trouve = j == n.len();
                    }
                    k += 1;
                }
                if !trouve {
                    return false;
                }
                i = fin + 1;
            }
            b'}' => return false,
            _ => i += 1,
        }
    }
    true
}

/// CE QU'UNE VALEUR DEVIENT A SA PLACE DANS UNE PHRASE (`Citable::citation`) : en clair, ou masquee quand elle part a
/// l'editeur. Seul son type la fait (`en_clair`, `masquee`).
pub struct Citation(Vec<MorceauDePhrase>);

impl Citation {
    /// Une valeur qui ne designe personne : un nombre, une date, un mois, un montant, un code, un choix, le nom d'une case
    /// ou d'un organisme, un mot du logiciel. L'editeur la lit telle quelle.
    pub fn en_clair(t: impl std::fmt::Display) -> Citation {
        Citation(vec![MorceauDePhrase::Mots(t.to_string())])
    }

    /// Une valeur qui peut designer quelqu'un, ou dont on ne sait rien (un nom, un NIR, un IBAN, un courriel, un chemin,
    /// un texte tape ou lu dans un fichier) : la personne la lit, l'editeur n'en recoit que la forme (`masque::masquer`).
    pub fn masquee(t: impl std::fmt::Display) -> Citation {
        Citation(vec![MorceauDePhrase::Citee(t.to_string())])
    }
}

/// UNE VALEUR QUI SE MET DANS UNE PHRASE (`cite!`) : SON TYPE DIT SI ELLE SE DIT EN CLAIR OU MASQUEE. Un type qui ne
/// l'implemente pas ne se cite pas : le compilateur refuse. Un texte (`str`, `String`) est masque : on ne sait pas d'ou
/// il vient ; un mot ecrit dans le code se dit `Mot`.
pub trait Citable {
    fn citation(&self) -> Citation;
}

impl<T: Citable + ?Sized> Citable for &T {
    fn citation(&self) -> Citation {
        (**self).citation()
    }
}

impl<T: Citable + ?Sized> Citable for Box<T> {
    fn citation(&self) -> Citation {
        (**self).citation()
    }
}

/// UN MOT DU LOGICIEL, ECRIT DANS LE CODE (le libelle d'une case, le nom d'un organisme, d'une rubrique, d'un fichier
/// livre) : il se cite en clair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mot(pub &'static str);

impl Citable for Mot {
    fn citation(&self) -> Citation {
        Citation::en_clair(self.0)
    }
}

/// Une phrase dans une phrase : ses mots et ses citations restent ce qu'ils sont.
impl Citable for PhraseQuiCite {
    fn citation(&self) -> Citation {
        Citation(self.morceaux.clone())
    }
}

/// Un refus dans une phrase : sa phrase, ses mots et ses citations tels qu'ils sont.
impl Citable for crate::echec::Echec {
    fn citation(&self) -> Citation {
        self.phrase.citation()
    }
}

impl Citable for str {
    fn citation(&self) -> Citation {
        Citation::masquee(self)
    }
}

/// Un texte qu'une personne a dit : masque.
impl Citable for TexteDit {
    fn citation(&self) -> Citation {
        Citation::masquee(&self.0)
    }
}

impl Citable for std::borrow::Cow<'_, str> {
    fn citation(&self) -> Citation {
        Citation::masquee(self)
    }
}

impl Citable for String {
    fn citation(&self) -> Citation {
        Citation::masquee(self)
    }
}

impl Citable for char {
    fn citation(&self) -> Citation {
        Citation::masquee(self)
    }
}

/// Un chemin peut nommer une personne (le dossier d'un salarie, le nom d'une piece) : masque.
impl Citable for std::path::Display<'_> {
    fn citation(&self) -> Citation {
        Citation::masquee(self)
    }
}

/// Le nom d'un fichier ou son chemin dans la compagnie peut nommer quelqu'un (une piece importee, un bulletin) : masque.
impl Citable for crate::fichiers::NomDeFichier {
    fn citation(&self) -> Citation {
        Citation::masquee(self)
    }
}

impl Citable for crate::fichiers::CheminRelatif {
    fn citation(&self) -> Citation {
        Citation::masquee(self)
    }
}

/// Ce que le systeme dit d'un fichier : sa sorte et son numero, qui ne nomment rien.
impl Citable for std::io::Error {
    fn citation(&self) -> Citation {
        match self.raw_os_error() {
            Some(n) => Citation::en_clair(format!("{} (os {})", self.kind(), n)),
            None => Citation::en_clair(self.kind()),
        }
    }
}

/// Ce que la lecture d'un nombre dit de sa faute : sa sorte, qui ne cite rien.
impl Citable for std::num::ParseIntError {
    fn citation(&self) -> Citation {
        Citation::en_clair(self)
    }
}

/// Ce qu'un texte qui n'est pas de l'UTF-8 dit : la place de l'octet fautif, qui ne cite rien.
impl Citable for std::str::Utf8Error {
    fn citation(&self) -> Citation {
        Citation::en_clair(self)
    }
}

/// Ce qu'une lecture de serde dit : elle peut citer ce qu'elle a lu, masque.
impl Citable for serde::de::value::Error {
    fn citation(&self) -> Citation {
        Citation::masquee(self)
    }
}

/// Ce que dit le reseau : il peut nommer l'adresse et ce qu'elle porte, masque.
impl Citable for ureq::Error {
    fn citation(&self) -> Citation {
        Citation::masquee(self)
    }
}

/// Ce qu'une archive zip dit d'elle-meme : sa sorte de faute, qui ne nomme rien.
impl Citable for zip::result::ZipError {
    fn citation(&self) -> Citation {
        Citation::en_clair(self)
    }
}

/// Ce que dit un XML qui ne se lit pas : il peut citer ce qu'il a lu, masque.
impl Citable for roxmltree::Error {
    fn citation(&self) -> Citation {
        Citation::masquee(self)
    }
}

/// Ce que serde dit d'une donnee : il peut citer ce qu'il a lu, masque.
impl Citable for serde_json::Error {
    fn citation(&self) -> Citation {
        Citation::masquee(self)
    }
}

macro_rules! citables_en_clair {
    ($($t:ty),* $(,)?) => {
        $(impl Citable for $t {
            fn citation(&self) -> Citation {
                Citation::en_clair(self)
            }
        })*
    };
}

citables_en_clair!(
    u8,
    u16,
    u32,
    u64,
    u128,
    usize,
    i8,
    i16,
    i32,
    i64,
    i128,
    isize,
    f32,
    f64,
    bool,
    rust_decimal::Decimal,
    crate::echec::Classe,
    crate::mois::Mois,
    crate::mois::Annee,
    crate::mois::PeriodeDemandee,
    crate::mois::RangDansLAnnee,
    crate::mois::MoisOuJour,
    crate::date::JourDeLaSemaine,
    crate::date::Periode,
    crate::fichiers::Empreinte,
    crate::fichiers::EmpreinteCourte,
    crate::garde_reseau::Url,
    crate::paris::InstantOuJour,
    crate::paris::HeureDuJour,
    std::string::FromUtf8Error,
    std::path::StripPrefixError,
    getrandom::Error,
    crate::grandeurs::Octets,
    crate::grandeurs::EcartEnOctets,
);

/// Un jour : une date, en clair, telle que les phrases l'ecrivent (`JJ/MM/AAAA`).
impl Citable for crate::date::Jour {
    fn citation(&self) -> Citation {
        Citation::en_clair(self.jj_mm_aaaa())
    }
}

impl<U: crate::date::Unite> Citable for crate::date::Duree<U> {
    fn citation(&self) -> Citation {
        Citation::en_clair(self)
    }
}

impl<const N: u8> Citable for crate::grandeurs::RangDansUneGrille<N> {
    fn citation(&self) -> Citation {
        Citation::en_clair(self)
    }
}

/// LE REFUS QU'UN TYPE FAIT DE CE QU'ON A TAPE, en disant ou sa phrase `p` le cite : la lecture d'une saisie
/// (`lire_saisie`) la reprend telle quelle, et ce qui en part a l'editeur la porte valeur masquee. La seule facon, pour
/// un type, de citer sa saisie dans son refus. Hors d'une saisie, c'est le refus de serde de sa phrase entiere.
pub fn refus_qui_cite<E: serde::de::Error>(p: PhraseQuiCite) -> E {
    let m = p.dite();
    if EN_SAISIE.get() {
        DERNIER_REFUS_CITANT.with(|d| *d.borrow_mut() = Some(p));
    }
    E::custom(m)
}

/// LE REFUS `p` QU'UN TYPE REND A SERDE PAR SON `Display` (`echec::Echec`, masque) : dans une saisie, la lecture le
/// reprend entier, comme `refus_qui_cite`.
pub(crate) fn retenir_le_refus_citant(p: &PhraseQuiCite) {
    if EN_SAISIE.get() {
        DERNIER_REFUS_CITANT.with(|d| *d.borrow_mut() = Some(p.clone()));
    }
}

/// Le refus citant que le message `m` d'un type a dit, s'il l'a dit par `refus_qui_cite` ; sinon, `m` libre.
fn citant_du_message(m: &str) -> PhraseQuiCite {
    match DERNIER_REFUS_CITANT.with(|d| d.borrow_mut().take()) {
        Some(p) if p.dite_ici() == m || p.masquee().texte() == m => p,
        Some(_) | None => PhraseQuiCite::libre(m),
    }
}

/// LA PHRASE D'UNE CASE TAPEE QUI SE REFUSE, la seule : la case, nommee comme l'ecran la montre, et pourquoi
/// (« Taux AT/MP : « 1 5 » ne se lit pas : on attend un taux en pourcent… »).
pub fn case_refusee(case: &str, raison: &str) -> String {
    format!("{} : {}", case, raison)
}

/// La meme phrase, dont la raison `raison` sait ce qu'elle cite ; le nom de la case se cite selon son type (un libelle
/// du logiciel en clair, une cle tapee masquee).
pub fn case_refusee_qui_cite(case: impl Citable, raison: PhraseQuiCite) -> PhraseQuiCite {
    crate::cite!("{} : ", case).puis(raison)
}

/// LA CASE OU UNE SAISIE `v` SE REFUSE AU CHEMIN `chemin` : une faute qui a un chemin se dit par sa case, a tout niveau
/// (une valeur qui ne se lit pas, une cle inconnue ou qui manque dans une case) : la case du changement qui la porte
/// (`{"case": …, "valeur": …}`, celui de la carte), sinon la premiere cle du chemin (une cle inconnue de la charge est
/// au chemin de son nom). Aucune pour une faute a la racine de la saisie (une cle qui manque a la charge).
fn case_au_chemin(v: &Value, chemin: &serde_path_to_error::Path) -> Option<crate::echec::CaseDeLaSaisie> {
    use crate::echec::CaseDeLaSaisie;
    use serde_path_to_error::Segment;
    let mut ici = Some(v);
    let mut premiere: Option<String> = None;
    let mut case: Option<String> = None;
    for s in chemin.iter() {
        if let Some(Value::Object(o)) = ici {
            if let Some(Value::String(c)) = o.get("case") {
                case = Some(c.clone());
            }
        }
        ici = match s {
            Segment::Map { key } => {
                if premiere.is_none() {
                    premiere = Some(key.clone());
                }
                ici.and_then(|x| x.get(key.as_str()))
            }
            Segment::Seq { index } => ici.and_then(|x| x.get(*index)),
            Segment::Enum { .. } | Segment::Unknown => ici,
        };
    }
    match (case, premiere) {
        (Some(c), _) => Some(CaseDeLaSaisie::DUnChangement(c)),
        (None, Some(c)) => Some(CaseDeLaSaisie::Cle(c)),
        (None, None) => None,
    }
}

/// UNE SAISIE LUE (la charge d'une route) : la donnee `v` lue en `T` comme `lire`, le texte de chaque notion qui range sa
/// saisie (`droit::fiche::FormeDeCase::RANGER`) d'abord range dans sa forme (`range_si_saisi`), comme la saisie d'une
/// fiche. Un fichier se lit par `lire`, tel qu'il est ecrit. Une case dont la valeur ne se lit pas (un texte tape qui ne
/// se convertit pas, un nombre hors de sa forme) refuse la saisie en portant sa case, son chemin et la raison
/// (`echec::CaseRefusee`), dont la route fait sa phrase ; une cle exigee qui manque a la racine, de meme, a sa case
/// (`cle_qui_manque`) ; une autre faute de la saisie elle-meme, par `phrase`.
#[track_caller]
pub fn lire_saisie<T: DeserializeOwned>(v: &Value, phrase: &'static str) -> R<T> {
    lire_saisie_au_chemin(v, phrase).map_err(|(_, e)| e)
}

/// `lire_saisie`, et, sur un refus, le chemin de la faute (`serde_path_to_error::Segment`, ses cles et ses rangs), puis
/// la cle exigee qui manque au bout de ce chemin, quand c'est elle la faute.
fn lire_saisie_au_chemin<T: DeserializeOwned>(v: &Value, phrase: &'static str) -> Result<T, ((Vec<serde_path_to_error::Segment>, Option<String>), Echec)> {
    let _remise = EnSaisie::ouverte();
    let texte = v.to_string();
    if let Some(t) = vite(texte.as_bytes()) {
        return Ok(t);
    }
    DERNIER_REFUS_CITANT.with(|d| *d.borrow_mut() = None);
    let mut d = serde_json::Deserializer::from_str(&texte);
    let e = match serde_path_to_error::deserialize(&mut d) {
        Ok(t) => return Ok(t),
        Err(e) => e,
    };
    let detail = en_clair(e.inner(), &texte, false);
    let manque = cle_qui_manque(&e.inner().to_string());
    let chemin: Vec<serde_path_to_error::Segment> = e.path().iter().cloned().collect();
    let echec = match (case_au_chemin(v, e.path()), manque.clone()) {
        (Some(case), _) => case_refusee_a(phrase, case, e.path().to_string(), detail),
        (None, Some(cle)) => case_refusee_a(phrase, crate::echec::CaseDeLaSaisie::Cle(cle.clone()), cle, detail),
        // Une faute a la racine de la saisie n'a pas de case : sa raison part a part, et ne cite rien de ce qui a ete
        // tape (elle n'a pas de case pour la masquer).
        (None, None) => refus_au_detail(phrase, None, &e, detail.sans_citer()),
    };
    Err(((chemin, manque), echec))
}

/// UNE CASE ECARTEE D'UNE SAISIE LUE EN DOUCEUR (`Objet::lire_saisie_en_ecartant`) : la cle de la saisie qui la porte ;
/// dans une liste de rangees, le rang de la rangee ecartee tel qu'il a ete envoye, et la partie fautive ; ce qui y etait
/// ecrit (aucun : la valeur manquait) ; et, d'une rangee dont une partie la nomme (`RangeesDouces::nommee_par`), ce
/// nom tel qu'il a ete envoye, quand c'est un texte. La route en fait la phrase qui dit quoi corriger, sous la case, par
/// la forme de la case et ce qui y est ecrit.
#[derive(Debug, Clone)]
pub struct CaseEcartee {
    pub cle: String,
    pub rang: Option<usize>,
    pub partie: Option<String>,
    pub ecrit: Option<String>,
    pub nommee: Option<String>,
}

/// UNE LISTE DE RANGEES TAPEES, lue en douceur (`Objet::lire_saisie_en_ecartant`) : sa cle, et la partie qui nomme
/// chacune de ses rangees, quand elle en a une (la paie d'une correction).
#[derive(Debug, Clone, Copy)]
pub struct RangeesDouces<'a> {
    pub cle: &'a str,
    pub nommee_par: Option<&'a str>,
}

/// UNE SAISIE LUE EN DOUCEUR (`Objet::lire_saisie_en_ecartant`) : ce qui se lit, les cases ecartees, et pour chaque
/// liste de rangees qui en a perdu, les rangs envoyes des rangees ecartees, dans l'ordre.
#[derive(Debug)]
pub struct SaisieDouce<T> {
    pub lue: T,
    pub ecartees: Vec<CaseEcartee>,
    retires: HashMap<String, Vec<usize>>,
}

impl<T> SaisieDouce<T> {
    /// Le rang envoye de la rangee `i` gardee de la liste `cle` : chaque rangee ecartee avant elle la recule d'un cran.
    pub fn rang(&self, cle: &str, i: usize) -> usize {
        let mut r = i;
        for x in self.retires.get(cle).into_iter().flatten() {
            if *x <= r {
                r += 1;
            }
        }
        r
    }

    /// Note la rangee gardee `i` de la liste `cle` ecartee, et rend son rang envoye.
    fn retirer(&mut self, cle: &str, i: usize) -> usize {
        let rang = self.rang(cle, i);
        let r = self.retires.entry(cle.to_string()).or_default();
        r.push(rang);
        r.sort_unstable();
        rang
    }

    /// Ecarte la rangee `i` gardee de la liste `cle` (que la route a deja retiree de sa valeur lue), pour la partie
    /// `partie` ecrite `ecrit` : une valeur que sa forme lit, mais que la route refuse (un nombre negatif).
    pub fn ecarter(&mut self, cle: &str, i: usize, partie: &str, ecrit: Option<String>, nommee: Option<String>) {
        let rang = self.retirer(cle, i);
        self.ecartees.push(CaseEcartee { cle: cle.to_string(), rang: Some(rang), partie: Some(partie.to_string()), ecrit, nommee });
    }
}

/// LA CLE EXIGEE QUI MANQUE A LA RACINE D'UNE SAISIE (« missing field `quoi` ») : la case fautive est elle, que le chemin
/// de la faute (la racine) ne nomme pas.
fn cle_qui_manque(m: &str) -> Option<String> {
    let m = match m.split_once(" at line ") {
        Some((avant, _)) => avant,
        None => m,
    };
    m.strip_prefix("missing field `").and_then(|r| r.strip_suffix('`')).map(str::to_string)
}

/// Le temps d'une lecture d'une saisie (`EN_SAISIE`) : l'etat d'avant revient en sortant, panique comprise ; une lecture
/// de fichier qui suit n'est jamais rangee.
struct EnSaisie(bool);

impl EnSaisie {
    fn ouverte() -> EnSaisie {
        EnSaisie(EN_SAISIE.replace(true))
    }
}

impl Drop for EnSaisie {
    fn drop(&mut self) {
        EN_SAISIE.set(self.0);
    }
}

/// LE REFUS DU METIER A UNE CASE DE LA CHARGE, de classe `classe` : la case `cle`, au chemin `chemin` dans la saisie
/// (« alineas[6].texte »), pour la raison `detail`. La route le dit par le libelle de sa case (`routes::case_nommee`),
/// et l'ecran qui montre la case la marque (`js/avance.js`, `marquerLaCaseRefusee`).
#[track_caller]
pub fn refus_a_la_case(classe: crate::echec::Classe, cle: &str, chemin: String, detail: PhraseQuiCite) -> Echec {
    Echec { classe: Some(classe), phrase: detail.clone(), ..case_refusee_a("", crate::echec::CaseDeLaSaisie::Cle(cle.to_string()), chemin, detail) }
}

/// LE REFUS D'UNE SAISIE A SA CASE `case` (au chemin `cle`), pour la raison `detail` : la route en fait sa phrase
/// (`echec::CaseRefusee`), et c'est elle que la memoire des echecs note, la ou la route la fait
/// (`routes::case_nommee`) ; `phrase` est celle d'un appel qui ne la nomme pas.
#[track_caller]
fn case_refusee_a(phrase: &'static str, case: crate::echec::CaseDeLaSaisie, cle: String, detail: PhraseQuiCite) -> Echec {
    Echec {
        classe: None,
        phrase: PhraseQuiCite::mots(phrase),
        a_part: Some(crate::echec::APart::Case(crate::echec::CaseRefusee { case, cle, detail, ecrite_vide: false, libelle: None })),
        ne: crate::echec::Naissance::ici(),
    }
}

/// Lit-on une saisie (`lire_saisie`) ?
pub(crate) fn en_saisie() -> bool {
    EN_SAISIE.get()
}

/// LE TEXTE `texte` D'UNE NOTION QUI RANGE SA SAISIE, a sa lecture : range par `ranger` (son `FormeDeCase::RANGER`) dans
/// une saisie (`lire_saisie`), tel quel ailleurs.
pub fn range_si_saisi(texte: String, ranger: fn(&str) -> String) -> String {
    if EN_SAISIE.get() {
        ranger(&texte)
    } else {
        texte
    }
}

/// UNE DONNEE LIVREE RANGEE DANS LE PROGRAMME (`include_str!` d'un fichier de `logiciel/donnees/`) : son texte lu par sa
/// forme `B` (`lire_texte`, `phrase` pour son refus), construit par `construire` et gardé dans `cache`, une fois par
/// processus. Elle ne change qu'avec le programme : aucun fichier ne s'ouvre.
#[track_caller]
pub fn livree<B: DeserializeOwned, T>(cache: &'static OnceLock<Arc<T>>, texte: &'static str, phrase: &'static str, construire: impl FnOnce(B) -> R<T>) -> R<Arc<T>> {
    livree_en_texte(cache, texte, |t| construire(lire_texte(t, phrase)?))
}

/// UNE DONNEE LIVREE RANGEE DANS LE PROGRAMME QUI N'EST PAS DU JSON (le CSV des codes types de personnel de l'Urssaf) : son texte lu
/// par `lire`, sa forme, et gardé dans `cache`, une fois par processus, comme `livree`.
#[track_caller]
pub fn livree_en_texte<T>(cache: &'static OnceLock<Arc<T>>, texte: &'static str, lire: impl FnOnce(&'static str) -> R<T>) -> R<Arc<T>> {
    if let Some(t) = cache.get() {
        return Ok(t.clone());
    }
    let t = Arc::new(lire(texte)?);
    Ok(cache.get_or_init(|| t).clone())
}

/// Le texte JSON `texte` lu en `T` (`lire`, sans passer par une `Value`).
#[track_caller]
pub fn lire_texte<T: DeserializeOwned>(texte: &str, phrase: &'static str) -> R<T> {
    if let Some(t) = vite(texte.as_bytes()) {
        return Ok(t);
    }
    let mut d = serde_json::Deserializer::from_str(texte);
    match serde_path_to_error::deserialize(&mut d) { Ok(t) => Ok(t), Err(e) => Err(refus(phrase, None, &e, texte, true)) }
}

/// UNE FORME QUI EST LA REPONSE D'UN TIERS (Google, qui ajoute des cles a ses reponses sans prevenir) : elle se declare
/// telle dans son code, a cote de sa structure, et n'a pas `deny_unknown_fields`. Elle ne se lit que par
/// `lire_reponse_tiers`. Nos formes et les retours de la norme (net-entreprises, Urssaf) ne la portent jamais.
pub trait ReponseDUnTiers: DeserializeOwned {}

/// LA PORTE DES TIERS : le texte JSON `texte`, reponse d'un tiers, lu en `T`, comme `lire_texte`. On n'y lit que des
/// cles connues et typees : une cle exigee qui manque, ou d'un autre type, refuse la reponse. Une cle que le tiers ajoute
/// et que `T` ne declare pas est ignoree a la porte : ni lue, ni gardee, ni transmise. Sans cela, une cle neuve de Google
/// couperait la connexion et le Drive jusqu'a une nouvelle version.
#[track_caller]
pub fn lire_reponse_tiers<T: ReponseDUnTiers>(texte: &str, phrase: &'static str) -> R<T> {
    lire_texte(texte, phrase)
}

/// UN TEXTE QU'ECRIT UN JSON, A SON ENDROIT : une valeur texte ou une cle, son pointeur (RFC 6901), et ce que dit l'objet
/// d'une liste le plus proche au-dessus (`entree` : ses valeurs simples, dans l'ordre du fichier, `(cle, valeur)`). Ce
/// n'est pas une lecture : un balayage qui cherche un motif dans un fichier, quelle que soit sa forme
/// (`atelier::releve::texte_kali::citations`, les articles de convention que citent nos donnees, notes comprises).
#[derive(Debug, Clone)]
pub struct TexteDuJson {
    pub pointeur: String,
    pub texte: String,
    pub entree: Vec<(String, String)>,
}

/// Chaque texte du JSON `texte` (`TexteDuJson`), dans l'ordre du fichier ; un texte qui n'est pas du JSON refuse.
#[track_caller]
pub fn textes_du_json(texte: &str, phrase: &'static str) -> R<Vec<TexteDuJson>> {
    let mut d = serde_json::Deserializer::from_str(texte);
    let v: Value = match serde_path_to_error::deserialize(&mut d) {
        Ok(v) => v,
        Err(e) => return Err(refus(phrase, None, &e, texte, true)),
    };
    let mut out = Vec::new();
    balayer(&v, "", &[], &mut out);
    Ok(out)
}

/// Les valeurs simples (texte, nombre, booleen) de l'objet `o`, dans son ordre.
fn valeurs_simples(o: &serde_json::Map<String, Value>) -> Vec<(String, String)> {
    o.iter()
        .filter_map(|(k, x)| match x {
            Value::String(s) => Some((k.clone(), s.clone())),
            Value::Number(n) => Some((k.clone(), n.to_string())),
            Value::Bool(b) => Some((k.clone(), b.to_string())),
            _ => None,
        })
        .collect()
}

fn balayer(v: &Value, pointeur: &str, entree: &[(String, String)], out: &mut Vec<TexteDuJson>) {
    match v {
        Value::String(s) => out.push(TexteDuJson { pointeur: pointeur.to_string(), texte: s.clone(), entree: entree.to_vec() }),
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                let ici = format!("{}/{}", pointeur, i);
                match x {
                    Value::Object(o) => balayer(x, &ici, &valeurs_simples(o), out),
                    _ => balayer(x, &ici, entree, out),
                }
            }
        }
        Value::Object(o) => {
            for (k, x) in o {
                let ici = format!("{}/{}", pointeur, k.replace('~', "~0").replace('/', "~1"));
                out.push(TexteDuJson { pointeur: ici.clone(), texte: k.clone(), entree: entree.to_vec() });
                balayer(x, &ici, entree, out);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// UNE FORME ECRITE (`Serialize`) RELUE EN `T` : ce qu'elle ecrit, lu par `lire`.
#[track_caller]
pub fn relire<T: DeserializeOwned>(t: &(impl serde::Serialize + ?Sized), phrase: &'static str) -> R<T> {
    lire(&crate::ecriture::en_valeur(t), phrase)
}

/// UN OBJET JSON QUI PASSE UNE PORTE AVANT D'ETRE LU EN SA FORME : la charge d'une route, que sa route lit
/// (`routes::enveloppe::Charge`), ce qu'une route rend, que la porte controle et que le moteur relit
/// (`routes::enveloppe::Rendu`). Il ne se lit qu'en une forme (`lire`) ; ce que l'enveloppe en voit sans forme (le mot de
/// passe qu'elle porte, le mois d'une charge) se lit aussi en une forme, sur les seules cles que l'enveloppe nomme
/// (`lire_cles`). Son JSON ne se touche qu'ici et dans `ecriture` (`ecriture::en_objet`).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(transparent)]
pub struct Objet(pub(crate) serde_json::Map<String, Value>);

/// Un objet, et rien d'autre.
impl<'de> serde::Deserialize<'de> for Objet {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Objet, D::Error> {
        serde_json::Map::deserialize(d).map(Objet)
    }
}

impl Objet {
    /// L'objet sans aucune cle, `{}` : la charge d'une route qui ne prend rien.
    pub fn sans_cle() -> Objet {
        Objet(serde_json::Map::new())
    }

    /// LE TEXTE JSON `texte`, UN OBJET : un texte qui n'est pas du JSON se refuse par `illisible`
    /// (`Classe::DemandeIllisible`) ; une autre valeur qu'un objet, par `pas_un_objet` (`Classe::MalFormee`).
    #[track_caller]
    pub fn du_texte(texte: &str, illisible: &'static str, pas_un_objet: &'static str) -> R<Objet> {
        match lire_texte::<Value>(texte, illisible).map_err(|e| e.reclasser(crate::echec::Classe::DemandeIllisible))? {
            Value::Object(m) => Ok(Objet(m)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => Err(crate::echec::erreur(crate::echec::Classe::MalFormee, pas_un_objet)),
        }
    }

    /// L'OBJET LU EN SA FORME `T`, sans ses cles `sans` (ce que l'enveloppe porte a cote de la forme) : comme `lire`.
    #[track_caller]
    pub fn lire<T: DeserializeOwned>(&self, sans: &[&str], phrase: &'static str) -> R<T> {
        let mut m = self.0.clone();
        for c in sans {
            m.remove(*c);
        }
        lire(&Value::Object(m), phrase)
    }

    /// L'objet, une saisie (la charge d'une route), sans ses cles `sans`, lu en `T` comme `lire`, chaque texte range
    /// dans la forme de sa notion (`lire_saisie`).
    #[track_caller]
    pub fn lire_saisie<T: DeserializeOwned>(&self, sans: &[&str], phrase: &'static str) -> R<T> {
        let mut m = self.0.clone();
        for c in sans {
            m.remove(*c);
        }
        lire_saisie(&Value::Object(m), phrase)
    }

    /// L'OBJET, UNE SAISIE, LU EN SA FORME `T` comme `lire_saisie`, mais en douceur pour ses cases tapees : une valeur
    /// qui ne se lit pas ne refuse pas la saisie, elle s'ecarte (`CaseEcartee`), seule ; le reste se lit. Sous une cle
    /// `douces` (une case d'une seule valeur), la cle entiere ; sous une cle `en_rangees` (une liste de rangees), la
    /// rangee qui porte la faute, quand c'est la valeur d'une de ses parties (ou une partie exigee qui manque). Une
    /// faute de forme (une cle inconnue, d'une rangee ou de la racine ; une liste qui n'en est pas une ; une valeur
    /// d'une autre cle ; un chemin que la saisie ne nomme pas par ses cles et ses rangs) refuse comme `lire_saisie`.
    pub fn lire_saisie_en_ecartant<T: DeserializeOwned>(&self, sans: &[&str], douces: &[&str], en_rangees: &[RangeesDouces<'_>], phrase: &'static str) -> R<SaisieDouce<T>> {
        use serde_path_to_error::Segment;
        let mut m = self.0.clone();
        for c in sans {
            m.remove(*c);
        }
        let mut douce = SaisieDouce { lue: (), ecartees: Vec::new(), retires: HashMap::new() };
        loop {
            let ((chemin, manque), echec) = match lire_saisie_au_chemin::<T>(&Value::Object(m.clone()), phrase) {
                Ok(lue) => return Ok(SaisieDouce { lue, ecartees: douce.ecartees, retires: douce.retires }),
                Err(e) => e,
            };
            if echec.case_refusee().is_none() {
                return Err(echec);
            }
            let ecrit_de = |v: Option<&Value>| match v {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) => Some(s.clone()),
                Some(autre) => Some(autre.to_string()),
            };
            match chemin.as_slice() {
                // Une case d'une seule valeur : la valeur elle-meme ne se lit pas.
                [Segment::Map { key }] if douces.contains(&key.as_str()) => {
                    let ecrit = ecrit_de(m.get(key));
                    m.remove(key);
                    douce.ecartees.push(CaseEcartee { cle: key.clone(), rang: None, partie: None, ecrit, nommee: None });
                }
                // Une rangee d'une liste : la valeur d'une de ses parties, ou une partie exigee qui manque (une cle
                // inconnue de la rangee n'a ni l'une ni l'autre : elle refuse).
                [Segment::Map { key }, Segment::Seq { index }, reste @ ..] if en_rangees.iter().any(|l| l.cle == key.as_str()) => {
                    let nommee_par = en_rangees.iter().find(|l| l.cle == key.as_str()).and_then(|l| l.nommee_par);
                    let partie = match (reste, manque) {
                        ([Segment::Map { key: p }], _) => p.clone(),
                        ([], Some(p)) => p,
                        _ => return Err(echec),
                    };
                    let Some(Value::Array(rangees)) = m.get_mut(key) else { return Err(echec) };
                    let Some(rangee) = rangees.get(*index) else { return Err(echec) };
                    let ecrit = ecrit_de(rangee.get(partie.as_str()));
                    let nommee = nommee_par.and_then(|n| rangee.get(n)).and_then(Value::as_str).map(str::to_string);
                    rangees.remove(*index);
                    let cle = key.clone();
                    let rang = douce.retirer(&cle, *index);
                    douce.ecartees.push(CaseEcartee { cle, rang: Some(rang), partie: Some(partie), ecrit, nommee });
                }
                _ => return Err(echec),
            }
        }
    }

    /// LES SEULES CLES `cles` DE L'OBJET (celles qu'il porte), LUES EN LEUR FORME `T` : ce que l'enveloppe lit a cote de
    /// la forme de la route (le mot de passe, le mois d'une charge ; ce qu'un rendu porte pour le banc). Strict comme
    /// `lire` : une valeur d'une autre forme la refuse, et le refus ne la cite pas (`lire_texte_sans_valeur`) : il part
    /// a l'editeur avec l'incident, et la valeur peut etre un mot de passe.
    #[track_caller]
    pub fn lire_cles<T: DeserializeOwned>(&self, cles: &[&str], phrase: &'static str) -> R<T> {
        let m: serde_json::Map<String, Value> = self.0.iter().filter(|(k, _)| cles.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
        lire_texte_sans_valeur(&Value::Object(m).to_string(), phrase)
    }

    /// LE JOUR DU MOIS `mois` QUE CETTE SAISIE DIT A `cle` (le numero du jour, tape ou en nombre, lu par la lecture du
    /// nombre tape), lu une fois en `Jour` : le numero d'un jour n'existe qu'ecrit. Absent ou nul, aucun. Un numero qui
    /// ne se lit pas, ou qui n'est pas un jour de ce mois, refuse la saisie a sa case (`echec::CaseRefusee`), `phrase` pour
    /// qui ne la nomme pas.
    #[track_caller]
    pub fn jour_du_mois(&self, cle: &str, mois: crate::mois::Mois, phrase: &'static str) -> R<Option<crate::date::Jour>> {
        let Some(v) = self.0.get(cle).filter(|v| !v.is_null()) else { return Ok(None) };
        let refusee = |detail: PhraseQuiCite| case_refusee_a(phrase, crate::echec::CaseDeLaSaisie::Cle(cle.to_string()), cle.to_string(), detail);
        // Relu de son texte, comme `lire_saisie` : un nombre JSON (`3.0`) se lit comme le meme nombre tape (« 3,0 »).
        let n = {
            let _remise = EnSaisie::ouverte();
            DERNIER_REFUS_CITANT.with(|d| *d.borrow_mut() = None);
            let texte = v.to_string();
            let mut d = serde_json::Deserializer::from_str(&texte);
            crate::grandeurs::lu::entier(&mut d, "un jour du mois, de 1 à 31").map_err(|e| refusee(en_clair(&e, &texte, false)))?
        };
        match u32::try_from(n).ok().and_then(|n| mois.jour(n)) {
            Some(j) => Ok(Some(j)),
            None => Err(refusee(PhraseQuiCite::mots("« ").puis_citee(n.to_string()).puis(PhraseQuiCite::mots_composes(format!(" » n'est pas un jour de {}", mois.libelle(crate::mois::Graphie::Accentuee)))))),
        }
    }

    /// Ses cles, dans l'ordre ecrit.
    pub fn cles(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }

    /// LA CASE `cle` EST-ELLE ECRITE VIDE ? Ecrite nulle, ou un texte blanc. Absente, elle n'est pas ecrite : une charge
    /// qui ne la porte pas est mal faite, pas laissee vide.
    pub fn ecrite_vide(&self, cle: &str) -> bool {
        match self.0.get(cle) {
            Some(Value::Null) => true,
            Some(Value::String(s)) => s.chars().all(blanc),
            None | Some(_) => false,
        }
    }

    /// LA VALEUR DE LA SEULE CLE `cle`, LUE EN SA FORME `T` comme une saisie (`lire_saisie`) ; absente, aucune.
    #[track_caller]
    pub fn lire_une<T: DeserializeOwned>(&self, cle: &str, phrase: &'static str) -> R<Option<T>> {
        match self.0.get(cle) {
            Some(v) => lire_saisie(v, phrase).map(Some),
            None => Ok(None),
        }
    }

    /// CHAQUE ENTREE DONT LA CLE EST GARDEE (`garder`), LUE SEULE EN SA FORME `T`, comme l'objet
    /// `{nom_cle: cle, nom_valeur: valeur}` d'une saisie (`lire_saisie`) : une entree fautive ne fait pas taire les
    /// suivantes. Sa faute : le chemin sous la valeur (vide pour la valeur elle-meme) et ce qui ne va pas.
    pub fn chacune<T: DeserializeOwned>(&self, garder: impl Fn(&str) -> bool, nom_cle: &str, nom_valeur: &str) -> Vec<(String, Result<T, (String, PhraseQuiCite)>)> {
        let mut out = Vec::new();
        for (cle, valeur) in self.0.iter().filter(|(k, _)| garder(k)) {
            let mut entree = serde_json::Map::new();
            entree.insert(nom_cle.to_string(), Value::String(cle.clone()));
            entree.insert(nom_valeur.to_string(), valeur.clone());
            out.push((cle.clone(), une_entree(&Value::Object(entree), nom_valeur)));
        }
        out
    }

    /// L'OBJET D'UN FORMULAIRE, SES CASES BLANCHES VIDES : une case que la page laisse blanche (`""`, des blancs) n'y dit
    /// rien, a toute profondeur (une case d'une structure, d'une ligne) ; elle s'ecrit nulle (`null`).
    pub fn sans_textes_blancs(&self) -> Objet {
        fn blanchir(v: &Value) -> Value {
            match v {
                Value::String(t) if t.trim().is_empty() => Value::Null,
                Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), blanchir(x))).collect()),
                Value::Array(a) => Value::Array(a.iter().map(blanchir).collect()),
                x => x.clone(),
            }
        }
        Objet(self.0.iter().map(|(k, x)| (k.clone(), blanchir(x))).collect())
    }

    /// L'objet sans sa cle `cle`.
    pub fn retirer(&mut self, cle: &str) {
        self.0.remove(cle);
    }

    /// L'objet qui porte le texte `texte` a `cle`.
    pub fn poser_texte(&mut self, cle: &str, texte: String) {
        self.0.insert(cle.to_string(), Value::String(texte));
    }

    /// L'OBJET, CHAQUE CLE MASQUEE SELON CE QUE `de_la_cle` DIT D'ELLE (`Masque` ; ce qui se note d'une charge,
    /// `routes::enveloppe::Charge::a_noter`), ses textes et ses nombres changes par `changer`. Ce que `de_la_cle` ne sait
    /// pas dire refuse, et rien n'est rendu masque a moitie : l'objet n'est change que si tout se dit.
    /// `connue` dit si la compagnie a deja un texte sous ce nom dans ses fichiers (`Masque::SiConnue`).
    pub fn masquer(&self, de_la_cle: &dyn Fn(&str) -> R<Masque>, changer: &dyn Fn(&str) -> String, connue: &dyn Fn(Connue, &str) -> R<bool>) -> R<ObjetMasque> {
        let mut o = self.0.clone();
        for (k, x) in o.iter_mut() {
            masquer_dans(x, &de_la_cle(k)?, changer, connue)?;
        }
        Ok(ObjetMasque(Objet(o)))
    }

    /// L'OBJET SANS LES TEXTES DES CLES QUI COMMENCENT PAR `prefixe`, a toute profondeur : chacun vide.
    pub fn vider_les_textes(&self, prefixe: &str) -> Objet {
        fn vider(v: &Value, prefixe: &str) -> Value {
            match v {
                Value::Object(o) => Value::Object(vider_l_objet(o, prefixe)),
                Value::Array(a) => Value::Array(a.iter().map(|x| vider(x, prefixe)).collect()),
                x => x.clone(),
            }
        }
        fn vider_l_objet(o: &serde_json::Map<String, Value>, prefixe: &str) -> serde_json::Map<String, Value> {
            o.iter().map(|(k, x)| (k.clone(), if k.starts_with(prefixe) && x.is_string() { Value::String(String::new()) } else { vider(x, prefixe) })).collect()
        }
        Objet(vider_l_objet(&self.0, prefixe))
    }

    /// LE FICHIER D'UN AUTRE PROGRAMME, QU'ON COMPLETE SANS RIEN Y PERDRE (les reglages de l'appli Claude,
    /// `compagnie::claude`) : `valeur` posee sous `cle` › `nom`, l'objet `cle` cree s'il manque ; tout le reste, que le
    /// moteur ne lit pas, reste tel quel. `cle` qui porte autre chose qu'un objet se refuse par `pas_un_objet`.
    pub fn poser_dans<T: serde::Serialize + ?Sized>(&mut self, cle: &str, nom: &str, valeur: &T, pas_un_objet: &'static str) -> R<()> {
        let sous = self.0.entry(cle.to_string()).or_insert_with(|| Value::Object(serde_json::Map::new()));
        match sous {
            Value::Object(o) => {
                o.insert(nom.to_string(), crate::ecriture::en_valeur(valeur));
                Ok(())
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => Err(crate::echec::erreur(crate::echec::Classe::MalFormee, pas_un_objet)),
        }
    }

    /// `cle` › `nom` porte-t-il exactement `valeur` ?
    pub fn porte_dans<T: serde::Serialize + ?Sized>(&self, cle: &str, nom: &str, valeur: &T) -> bool {
        self.0.get(cle).and_then(|s| s.get(nom)) == Some(&crate::ecriture::en_valeur(valeur))
    }
}

/// UN OBJET DEJA MASQUE PAR SES TYPES (`Objet::masquer`, son seul faiseur) : la charge d'une route telle qu'elle part a
/// l'editeur (`routes::enveloppe::Charge::a_noter`). La frontiere (`compagnie::diagnostic`) ne le remasque pas par le nom
/// de ses cles : elle n'y cherche que ce qu'elle seule connait, les noms des fiches dans un texte.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjetMasque(Objet);

/// Il s'ecrit en son objet, marque deja masque (`masque::DetailMasque::de` ne le remasque pas).
impl serde::Serialize for ObjetMasque {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_newtype_struct(crate::masque::DEJA_MASQUE, &self.0)
    }
}

impl ObjetMasque {
    /// La case `cle`, si l'objet la porte, devient `marque` (un mot du logiciel, jamais une saisie) : une case secrete.
    pub fn taire(&mut self, cle: &str, marque: &'static str) {
        if let Some(x) = self.0 .0.get_mut(cle) {
            *x = Value::String(marque.to_string());
        }
    }
}

/// UNE ENTREE LUE SEULE (`Objet::chacune`, `Liste::chacun`) comme une saisie : sa faute, le chemin sous `sous` (vide pour la
/// valeur elle-meme) et ce qui ne va pas, ce qui a ete tape cite a sa place.
fn une_entree<T: DeserializeOwned>(v: &Value, sous: &str) -> Result<T, (String, PhraseQuiCite)> {
    let _remise = EnSaisie::ouverte();
    let texte = v.to_string();
    if let Some(t) = vite(texte.as_bytes()) {
        return Ok(t);
    }
    DERNIER_REFUS_CITANT.with(|d| *d.borrow_mut() = None);
    let mut d = serde_json::Deserializer::from_str(&texte);
    match serde_path_to_error::deserialize(&mut d) {
        Ok(t) => Ok(t),
        Err(e) => {
            let chemin = e.path().to_string();
            let chemin = match chemin.strip_prefix(sous) {
                Some(reste) => reste.trim_start_matches('.').to_string(),
                None if chemin == "." => String::new(),
                None => chemin,
            };
            Err((chemin, en_clair(e.inner(), &texte, false)))
        }
    }
}

/// LE TEXTE `texte` QUE LE MOTEUR POSE DANS UNE CASE (une forme declaree qu'il fabrique de la lisible), lu dans le type de
/// sa case comme un changement `{nom_cle: cle, nom_valeur: texte}` qui se saisit : sa faute, le chemin et ce qui ne va pas.
pub fn un_texte_pose<T: DeserializeOwned>(nom_cle: &str, cle: &str, nom_valeur: &str, texte: &str) -> Result<T, (String, PhraseQuiCite)> {
    let mut entree = serde_json::Map::new();
    entree.insert(nom_cle.to_string(), Value::String(cle.to_string()));
    entree.insert(nom_valeur.to_string(), Value::String(texte.to_string()));
    une_entree(&Value::Object(entree), nom_valeur)
}

/// UNE LISTE QUE SA FORME LIT ELEMENT PAR ELEMENT (les changements d'une fiche, `droit::fiche::Changements`) : chacun lu
/// seul, une faute ne faisant pas taire les suivants (`chacun`). Vide, elle ne dit aucun changement.
#[derive(Clone, Debug, PartialEq)]
pub struct Liste(Vec<Value>);

impl<'de> serde::Deserialize<'de> for Liste {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Liste, D::Error> {
        Vec::<Value>::deserialize(d).map(Liste)
    }
}

/// Elle s'ecrit comme elle se lit : ses elements, tels quels (la charge d'un geste qu'une route rend).
impl serde::Serialize for Liste {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

impl Liste {

    /// CHAQUE ELEMENT LU SEUL EN SA FORME `T`, comme une saisie (`lire_saisie`) ; sa faute : le chemin sous `sous` et ce qui
    /// ne va pas.
    pub fn chacun<T: DeserializeOwned>(&self, sous: &str) -> Vec<Result<T, (String, PhraseQuiCite)>> {
        self.0.iter().map(|v| une_entree(v, sous)).collect()
    }
}

/// UNE CLE CONNUE QUE LE LOGICIEL NE LIT PAS : une note d'un fichier (`quoi`, `note`, `source` : atelier/AGENTS.md,
/// « Chaque forme est declaree une fois »), ou une valeur que le fichier porte pour qui l'ecrit. La forme la nomme, pour
/// refuser toute cle inconnue (`deny_unknown_fields`), et n'en garde rien : son type ne porte aucune valeur
/// (`PhantomData`, que le compilateur sait vide). Elle se lit par `non_lue`, exigee :
/// `#[serde(deserialize_with = "socle::forme::non_lue")]` ; une note qui peut manquer ajoute `default`, qui ne fabrique
/// aucune valeur.
pub type NonLue = std::marker::PhantomData<Rien>;

/// Ce qu'une cle non lue garde : rien (aucune valeur de ce type n'existe).
pub enum Rien {}

/// La valeur d'une cle non lue (`NonLue`) : n'importe quelle valeur JSON, parcourue et jetee.
pub fn non_lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<NonLue, D::Error> {
    <serde::de::IgnoredAny as serde::Deserialize>::deserialize(d).map(|_| std::marker::PhantomData)
}

// ------------------------------------------------------------------ le fichier d'une installation posee

thread_local! {
    /// Vrai le temps de lire le fichier d'une installation posee (`lire_fichier_pose_en_phrase`).
    static EN_FICHIER_POSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Le temps d'une lecture du fichier d'une installation posee (`EN_FICHIER_POSE`) : l'etat d'avant revient en sortant,
/// panique comprise.
struct EnFichierPose(bool);

impl EnFichierPose {
    fn ouvert() -> EnFichierPose {
        EnFichierPose(EN_FICHIER_POSE.replace(true))
    }
}

impl Drop for EnFichierPose {
    fn drop(&mut self) {
        EN_FICHIER_POSE.set(self.0);
    }
}

/// LE FICHIER D'UNE INSTALLATION POSEE (les fiches de la compagnie : `mur::lire_fiche_posee`), lu comme
/// `lire_fichier_en_phrase`, a ceci pres : la valeur d'une case qui n'a plus la forme de son type se garde telle
/// quelle et ne dit rien (`LueOuIllisible`), une cle que la forme ne connait pas se garde et ne dit rien
/// (`ClesInconnues`). Le logiciel est doux : une valeur qu'une version precedente ou une main a ecrite ne ferme pas la
/// compagnie. Un fichier qui n'est pas du JSON, ou dont la structure d'ensemble est fausse, se refuse comme ailleurs. Les
/// donnees livrees et les charges des routes ne passent jamais par ici : elles restent strictes.
/// UNE FOIS PAR CONTENU, comme `partagee` : la forme qu'on en avait tiree sert tant que ses octets sont ceux d'alors.
#[track_caller]
pub fn lire_fichier_pose_en_phrase<T: DeserializeOwned + Send + Sync + 'static>(fichier: &Path, phrase: impl Fn(&str, &PhraseQuiCite) -> PhraseQuiCite) -> R<Arc<T>> {
    let cle = (fichier.to_path_buf(), TypeId::of::<T>());
    let octets = crate::fichiers::octets(fichier).map_err(|e| crate::echec::du_disque(fichier, &e))?;
    // Les siennes, a part : une forme lue posee ne sert jamais a une lecture stricte du meme fichier (`partagee`).
    static POSEES: OnceLock<CacheDesFormes> = OnceLock::new();
    let cache = POSEES.get_or_init(|| Mutex::new(HashMap::new()));
    let deja = crate::memoire::tenu(cache).get(&cle).filter(|(vus, _)| **vus == octets).map(|(_, f)| f.clone());
    let f: Forme = match deja {
        Some(f) => f,
        None => {
            let texte = std::str::from_utf8(&octets).map_err(|_| crate::echec::du_disque(fichier, &std::io::Error::new(std::io::ErrorKind::InvalidData, "stream did not contain valid UTF-8")))?;
            let t: T = {
                let _remise = EnFichierPose::ouvert();
                du_texte_en_phrase(texte, phrase)?
            };
            let f: Forme = Arc::new(t);
            crate::fichiers::ranger(cache, cle, (Arc::new(octets), f.clone()));
            f
        }
    };
    f.downcast::<T>().map_err(|_| crate::echec::erreur(crate::echec::Classe::DefautDuLogiciel, "Une forme partagée n'a pas le type de sa lecture : le signaler au développeur."))
}
/// Lit-on le fichier d'une installation posee (`lire_fichier_pose_en_phrase`) ? Ce qu'une installation a pu ecrire et
/// que la forme neuve ne prend plus (le texte d'avant d'une case a choix, `droit::versement`) ne se lit que la.
pub fn en_fichier_pose() -> bool {
    EN_FICHIER_POSE.get()
}

/// UNE VALEUR ILLISIBLE : la valeur qu'une case d'un fichier pose porte et que son type ne lit pas, gardee telle
/// qu'ecrite pour se reecrire telle quelle (rien ne s'ecrit par-dessus sans geste) ; elle ne dit rien au calcul. A
/// cote d'elle, ce que son type a dit en la refusant (`refus_du_type`), pour l'editeur. Deux valeurs illisibles
/// sont la meme quand elles portent la meme valeur.
#[derive(Debug, Clone)]
pub struct ValeurIllisible {
    valeur: Value,
    refus: RefusDuType,
}

impl PartialEq for ValeurIllisible {
    fn eq(&self, autre: &Self) -> bool {
        self.valeur == autre.valeur
    }
}

/// LES TEXTES DE `v` AU BOUT DE `chemin`, CHANGES PAR `changer` : une liste sur le chemin se parcourt valeur par valeur ;
/// au bout du chemin, un texte change, et chaque texte d'une liste ou d'un objet (un texte libre ecrit dans une autre
/// forme que la sienne ne garde pas ses mots). Un nombre au bout du chemin (un numero ecrit sans guillemets, un NIR en
/// nombre) change aussi, par son texte, et devient ce texte change. Un texte ou un nombre trouve la ou le chemin attendait
/// une structure (une ancienne forme, une saisie refusee) peut tout porter : il change entier. Ce qui manque, un oui-non
/// et le vide restent tels quels.
fn changer_les_textes_dans(v: &mut Value, chemin: &[&str], changer: &dyn Fn(&str) -> String) {
    if let Value::Number(n) = v {
        *v = Value::String(changer(&n.to_string()));
        return;
    }
    match (v, chemin.split_first()) {
        (Value::String(t), _) => *t = changer(t),
        (Value::Array(l), _) => l.iter_mut().for_each(|x| changer_les_textes_dans(x, chemin, changer)),
        (Value::Object(o), None) => o.values_mut().for_each(|x| changer_les_textes_dans(x, &[], changer)),
        (Value::Object(o), Some((cle, reste))) => {
            if let Some(x) = o.get_mut(*cle) {
                changer_les_textes_dans(x, reste, changer);
            }
        }
        (Value::Number(_) | Value::Bool(_) | Value::Null, _) => {}
    }
}

/// CE QUI SE MASQUE D'UNE VALEUR AVANT DE PARTIR A L'EDITEUR (`masquer_dans` ; la charge d'un geste,
/// `routes::enveloppe::Charge::a_noter`) : ce qui peut designer une personne (un nom, un NIR, un IBAN, un courriel) ne
/// garde que sa forme ; ce qui ne le peut pas (un jour, un montant, un choix d'une liste fermee, un code), si son type
/// le lit, part tel quel.
pub enum Masque {
    /// Elle part telle quelle : elle ne peut designer personne.
    Clair,
    /// Ses textes et ses nombres, a toute profondeur, changes : elle peut designer une personne, ou l'on ne sait pas ce
    /// qu'elle porte.
    Entier,
    /// Ses textes et ses nombres au bout de chacun de ces chemins (le chemin vide : la valeur entiere ; une liste sur le
    /// chemin se parcourt valeur par valeur ; un texte ou un nombre la ou le chemin attendait une structure, entier).
    Chemins(Vec<Vec<&'static str>>),
    /// Un objet, ou chaque objet d'une liste : chaque cle selon ce que la fonction dit d'elle (une valeur faite de
    /// parties, une ligne de paie). Une valeur qui n'est ni objet, ni liste, ni nulle, entiere.
    ParCle(Box<dyn Fn(&str) -> R<Masque>>),
    /// Une liste de changements `{"case", "valeur"}` (ceux d'une fiche, d'une carte) : chacun que son type lit (`lu`), la
    /// case reste et la valeur selon ce que la fonction dit de sa case ; un changement que son type refuse peut tout
    /// porter : sa valeur et ses autres cles partent entieres, et sa case reste si elle est une case connue (`connue` :
    /// un mot du logiciel, pris dans une liste fermee), entiere sinon. Une valeur qui n'est ni liste ni nulle, entiere.
    ParCase { lu: SeLit, connue: fn(&str) -> bool, de_la_case: Box<dyn Fn(&str) -> R<Masque>> },
    /// Une valeur que son type lit (`lu`) se masque selon `si_lue` ; une valeur qu'il refuse peut tout porter (un nom tape
    /// dans la case d'un jour, d'un choix, d'un code), et part entiere.
    SiLisible { lu: SeLit, si_lue: Box<Masque> },
    /// Un texte qu'un type ouvert lit (il accepte tout texte non vide : la cle d'un spectacle, un code de rubrique, un
    /// numero de contrat) : en clair si la compagnie le connait deja sous ce nom dans ses fichiers (`Connue`), entier
    /// sinon. Une valeur qui n'est ni texte ni nulle, entiere.
    SiConnue(Connue),
}

/// CE QUE LA COMPAGNIE CONNAIT DEJA SOUS UN NOM DANS SES FICHIERS (`Masque::SiConnue`) : un spectacle de sa fiche, une
/// rubrique de son catalogue, un numero de contrat d'un de ses engagements. Un tel nom ne designe personne de neuf : il
/// part en clair ; un autre texte, que le type ouvert a lu, peut tout porter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connue {
    Spectacle,
    Rubrique,
    Contrat,
}

/// CE QUI DIT SI UNE VALEUR SE LIT PAR UN TYPE (`se_lit::<T>`, que le type du champ ou du changement donne a
/// `Masque::SiLisible` et `Masque::ParCase`).
pub type SeLit = fn(&Value) -> bool;

/// LA VALEUR `v` SE LIT-ELLE PAR LE TYPE `T` (sa seule porte, `Deserialize`), telle que la route la lit : en saisie
/// (`EnSaisie`), le texte de chaque notion range d'abord dans sa forme (`range_si_saisi`), comme `lire_saisie`. Ce que la
/// route accepte parce qu'elle le range (le point d'un code APE, les blancs de bord d'un SIRET colle) se lit ici aussi.
pub fn se_lit<T: serde::de::DeserializeOwned>(v: &Value) -> bool {
    let _remise = EnSaisie::ouverte();
    T::deserialize(v).is_ok()
}

/// LE TEXTE `t`, TAPE DANS UNE CASE, SE LIT-IL PAR LE TYPE `T` (`se_lit`) : la valeur d'une case de la page, telle que le
/// fil de ses gestes la recoit.
pub fn texte_se_lit<T: serde::de::DeserializeOwned>(t: &str) -> bool {
    se_lit::<T>(&Value::String(t.to_string()))
}

/// LA VALEUR `v` MASQUEE SELON `m` (`Masque`), ses textes et ses nombres changes par `changer` (`changer_les_textes_dans`) ;
/// `connues` dit ce que la compagnie a deja sous un nom (`Masque::SiConnue`).
fn masquer_dans(v: &mut Value, m: &Masque, changer: &dyn Fn(&str) -> String, connues: &dyn Fn(Connue, &str) -> R<bool>) -> R<()> {
    match m {
        Masque::Clair => {}
        Masque::Entier => changer_les_textes_dans(v, &[], changer),
        Masque::Chemins(chemins) => {
            for chemin in chemins {
                changer_les_textes_dans(v, chemin, changer);
            }
        }
        Masque::SiConnue(c) => match v {
            Value::String(t) => {
                if !connues(*c, t)? {
                    *t = changer(t);
                }
            }
            Value::Null => {}
            Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => changer_les_textes_dans(v, &[], changer),
        },
        Masque::ParCle(de_la_cle) => match v {
            Value::Object(o) => {
                for (k, x) in o.iter_mut() {
                    masquer_dans(x, &de_la_cle(k)?, changer, connues)?;
                }
            }
            Value::Array(l) => {
                for x in l.iter_mut() {
                    masquer_dans(x, m, changer, connues)?;
                }
            }
            Value::Null => {}
            Value::Bool(_) | Value::Number(_) | Value::String(_) => changer_les_textes_dans(v, &[], changer),
        },
        Masque::ParCase { lu, connue, de_la_case } => match v {
            Value::Array(l) => {
                for x in l.iter_mut() {
                    let lisible = lu(x);
                    let case = x.get("case").and_then(Value::as_str).map(str::to_string);
                    match (x, case) {
                        (Value::Object(o), Some(case)) => {
                            // Lu par son type, la valeur selon sa case ; refuse, tout entier, sauf le nom d'une case connue.
                            let de_la_valeur = match lisible {
                                true => de_la_case(&case)?,
                                false => Masque::Entier,
                            };
                            for (k, y) in o.iter_mut() {
                                match k.as_str() {
                                    "case" if lisible || connue(&case) => {}
                                    "valeur" => masquer_dans(y, &de_la_valeur, changer, connues)?,
                                    _ => changer_les_textes_dans(y, &[], changer),
                                }
                            }
                        }
                        (x, _) => changer_les_textes_dans(x, &[], changer),
                    }
                }
            }
            Value::Null => {}
            Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_) => changer_les_textes_dans(v, &[], changer),
        },
        Masque::SiLisible { lu, si_lue } => match lu(v) {
            true => masquer_dans(v, si_lue, changer, connues)?,
            false => changer_les_textes_dans(v, &[], changer),
        },
    }
    Ok(())
}

/// CE QU'UN TYPE A DIT EN REFUSANT UNE VALEUR, tel que la lecture de serde le rend : sa categorie
/// (`serde_json::error::Category` : `Data`, une valeur d'une autre forme que le type, ou que le type refuse ; `Syntax`,
/// `Eof`, `Io`). Sa phrase n'en est pas gardee : celle de serde cite la valeur refusee, qui peut tout porter, et ne part
/// donc pas a l'editeur (`routes::non_lus`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RefusDuType {
    categorie: &'static str,
}

impl RefusDuType {
    /// Ce que le refus de serde `e` dit.
    fn de(e: &serde_json::Error) -> RefusDuType {
        use serde_json::error::Category;
        let categorie = match e.classify() {
            Category::Data => "Data",
            Category::Syntax => "Syntax",
            Category::Eof => "Eof",
            Category::Io => "Io",
        };
        RefusDuType { categorie }
    }
}

impl ValeurIllisible {
    /// Ce que son type a dit en la refusant (`RefusDuType`).
    pub fn refus_du_type(&self) -> &RefusDuType {
        &self.refus
    }

    /// LA MEME VALEUR, TOUS SES TEXTES ET SES NOMBRES CHANGES PAR `changer` (ce qui part a l'editeur, `routes::non_lus`) :
    /// son type la refuse, elle peut tout porter, quelle que soit la forme de sa case (`changer_les_textes_dans`).
    pub fn masquee(&self, changer: &dyn Fn(&str) -> String) -> ValeurIllisible {
        let mut valeur = self.valeur.clone();
        changer_les_textes_dans(&mut valeur, &[], changer);
        ValeurIllisible { valeur, refus: self.refus.clone() }
    }

    /// LE GENRE JSON DE CE QUI EST ECRIT : « texte », « nombre », « oui-non », « liste », « objet », ou « null ».
    pub fn genre(&self) -> &'static str {
        match &self.valeur {
            Value::Null => "null",
            Value::Bool(_) => "oui-non",
            Value::Number(_) => "nombre",
            Value::String(_) => "texte",
            Value::Array(_) => "liste",
            Value::Object(_) => "objet",
        }
    }

    /// LA VALEUR TELLE QU'UN ADMINISTRATEUR LA LIT : un texte tel quel, un nombre ou un oui-non tel qu'il s'ecrit, une
    /// liste ou un objet par leurs valeurs, separees d'un point median (les cles d'un objet sont des noms internes : elles
    /// ne se montrent pas) ; rien d'ecrit, un tiret.
    pub fn ecrite(&self) -> String {
        fn feuilles(v: &Value, out: &mut Vec<String>) {
            match v {
                Value::Null => {}
                Value::String(t) => out.push(t.clone()),
                Value::Array(l) => l.iter().for_each(|x| feuilles(x, out)),
                Value::Object(o) => o.values().for_each(|x| feuilles(x, out)),
                Value::Bool(_) | Value::Number(_) => out.push(v.to_string()),
            }
        }
        let mut out = Vec::new();
        feuilles(&self.valeur, &mut out);
        if out.is_empty() {
            return "—".to_string();
        }
        out.join(" · ")
    }

    /// Combien elle porte d'elements, quand c'est une liste.
    pub fn elements(&self) -> Option<usize> {
        match &self.valeur {
            Value::Array(l) => Some(l.len()),
            _ => None,
        }
    }

    /// Est-ce un objet, des cases ecrites ensemble ?
    pub fn est_un_objet(&self) -> bool {
        matches!(self.valeur, Value::Object(_))
    }
}

/// Elle se reecrit telle qu'elle a ete lue.
impl serde::Serialize for ValeurIllisible {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.valeur.serialize(s)
    }
}

/// UNE VALEUR LUE EN `T`, OU ILLISIBLE : dans un fichier pose (`en_fichier_pose`), une valeur que `T` ne lit pas se
/// garde (`ValeurIllisible`) ; partout ailleurs, elle refuse la lecture comme `T` le ferait. Absente, elle vaut ce que
/// `T` vaut par defaut (une case absente : vide).
#[derive(Debug, Clone, PartialEq)]
pub enum LueOuIllisible<T> {
    Lue(T),
    Illisible(ValeurIllisible),
}

impl<T: Default> Default for LueOuIllisible<T> {
    fn default() -> Self {
        LueOuIllisible::Lue(T::default())
    }
}

impl<'de, T: DeserializeOwned> serde::Deserialize<'de> for LueOuIllisible<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        if !EN_FICHIER_POSE.get() {
            return T::deserialize(d).map(LueOuIllisible::Lue);
        }
        let v = <Value as serde::Deserialize>::deserialize(d)?;
        // Relue dans son texte : un nombre n'y passe jamais par un flottant (`lire`).
        let texte = v.to_string();
        let mut lu = serde_json::Deserializer::from_str(&texte);
        match T::deserialize(&mut lu) {
            Ok(t) => Ok(LueOuIllisible::Lue(t)),
            Err(e) => Ok(LueOuIllisible::Illisible(ValeurIllisible { valeur: v, refus: RefusDuType::de(&e) })),
        }
    }
}

/// LES CLES QU'UNE FORME NE CONNAIT PAS, dans un fichier pose : chacune gardee telle qu'ecrite, pour se reecrire telle
/// quelle (`#[serde(flatten)]` a l'ecriture) ; elles ne disent rien au calcul. Partout ailleurs, une cle inconnue
/// refuse la lecture (`garder`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClesInconnues(Vec<(String, Value)>);

impl ClesInconnues {
    /// LA CLE `cle` QUE LA FORME NE CONNAIT PAS (ses cles : `connues`), sa valeur au bout de `m` : gardee dans un fichier
    /// pose (`en_fichier_pose`), refusee partout ailleurs (« unknown field », comme `deny_unknown_fields`).
    pub fn garder<'de, A: serde::de::MapAccess<'de>>(&mut self, cle: String, m: &mut A, connues: &'static [&'static str]) -> Result<(), A::Error> {
        if !EN_FICHIER_POSE.get() {
            return Err(<A::Error as serde::de::Error>::unknown_field(&cle, connues));
        }
        let v: Value = m.next_value()?;
        self.0.push((cle, v));
        Ok(())
    }

    /// Leurs noms, dans l'ordre du fichier.
    pub fn noms(&self) -> Vec<&str> {
        self.0.iter().map(|(k, _)| k.as_str()).collect()
    }
}

/// Elles se reecrivent telles qu'elles ont ete lues, a cote des cles connues (`#[serde(flatten)]`).
impl serde::Serialize for ClesInconnues {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut m = s.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            m.serialize_entry(k, v)?;
        }
        m.end()
    }
}

/// Le fichier JSON `fichier` lu en `T` (`lire_texte`, du texte que rend `fichiers::texte`). Le disque qui refuse se dit par `echec::du_disque` ; une forme fausse par `phrase`, le
/// chemin du fichier, la cle et le detail a part.
#[track_caller]
pub fn lire_fichier<T: DeserializeOwned>(fichier: &Path, phrase: &'static str) -> R<T> {
    let texte = match crate::fichiers::texte(fichier) { Ok(t) => t, Err(e) => return Err(crate::echec::du_disque(fichier, &e)) };
    crate::compteurs::compter(crate::compteurs::Compteur::FeuillesLues);
    if let Some(t) = vite(texte.as_bytes()) {
        return Ok(t);
    }
    let mut d = serde_json::Deserializer::from_str(&texte);
    match serde_path_to_error::deserialize(&mut d) { Ok(t) => Ok(t), Err(e) => Err(refus(phrase, Some(fichier), &e, &texte, true).reclasser(crate::echec::Classe::Abime)) }
}

/// UNE DONNEE DONT LES VALEURS NE S'AFFICHENT JAMAIS (l'identite d'une vraie compagnie, `compagnie::essai`) : le
/// texte JSON `texte` lu en `T`, comme `lire_texte`, jusqu'a sa fin. Son refus ne dit que le chemin de la cle fautive, et
/// ce qui ne va pas sans la valeur : la cle qui manque, la cle inconnue (son nom), la forme attendue, la ligne et la
/// colonne d'un texte qui n'est pas du JSON. Aucun message libre (celui de serde, celui du moteur), qui peut citer la
/// valeur, ne sort : `en_clair`, dit sans rien citer (`PhraseQuiCite::sans_citer`).
#[track_caller]
pub fn lire_texte_sans_valeur<T: DeserializeOwned>(texte: &str, phrase: &'static str) -> R<T> {
    if let Some(t) = vite(texte.as_bytes()) {
        return Ok(t);
    }
    let mut d = serde_json::Deserializer::from_str(texte);
    let t = match serde_path_to_error::deserialize(&mut d) { Ok(t) => t, Err(e) => return Err(refus_sans_valeur(phrase, &e.path().to_string(), e.inner(), texte)) };
    match d.end() { Ok(()) => Ok(t), Err(e) => Err(refus_sans_valeur(phrase, ".", &e, texte)) }
}

#[track_caller]
fn refus_sans_valeur(phrase: &'static str, chemin: &str, e: &serde_json::Error, texte: &str) -> Echec {
    let detail = en_clair(e, texte, true).sans_citer();
    refus_avec(phrase, Lieu { cle: Some(if chemin == "." { String::new() } else { chemin.to_string() }), detail: Some(detail), ..Lieu::default() })
}

/// Le refus d'une lecture du texte `texte` (`ecrit` : tel qu'il est ecrit ; sinon une `Value` relue, `en_clair`).
#[track_caller]
fn refus(phrase: &'static str, fichier: Option<&Path>, e: &serde_path_to_error::Error<serde_json::Error>, texte: &str, ecrit: bool) -> Echec {
    refus_au_detail(phrase, fichier, e, en_clair(e.inner(), texte, ecrit).masquee())
}

/// Le refus d'une lecture, sa raison `detail` deja masquee.
#[track_caller]
fn refus_au_detail(phrase: &'static str, fichier: Option<&Path>, e: &serde_path_to_error::Error<serde_json::Error>, detail: PhraseMasquee) -> Echec {
    let cle = e.path().to_string();
    refus_avec(
        phrase,
        Lieu {
            chemin: fichier.map(|f| f.to_string_lossy().into_owned()),
            cle: Some(if cle == "." { String::new() } else { cle }),
            detail: Some(detail).filter(|d| !d.texte().is_empty()),
            ..Lieu::default()
        },
    )
}

/// UNE ERREUR DE SERDE DITE EN FRANCAIS, LA SEULE TRADUCTION : toute lecture de la porte y passe. Ce qui est attendu,
/// puis ce qui est venu, dans les mots de qui saisit (« on attend un texte, pas le nombre 1 ») ; un texte qui n'est pas
/// du JSON, avec sa ligne et sa colonne. Chaque forme que serde et serde_json ecrivent y est dite (serde_core 1.0.229,
/// `de/mod.rs` et `de/impls.rs` ; serde_derive 1.0.229 ; serde_json 1.0.151, `error.rs` et `value/de.rs`) ; un message
/// que le moteur ecrit lui-meme (`Error::custom`, un `expecting` du depot) est deja en francais et passe tel quel. Ce qui
/// est venu y est cite a sa place (`PhraseQuiCite`) : une donnee dont les valeurs ne s'affichent jamais
/// (`lire_texte_sans_valeur`) la dit sans rien citer, ni aucun message libre ; ce qui part a l'editeur, la valeur
/// masquee. `texte` : le texte lu ; `ecrit`, s'il l'est tel qu'on l'a ecrit (un fichier, un
/// texte recu), sa faute se situe par sa ligne et sa colonne ; sinon c'est une `Value` relue (une charge), dont le texte
/// n'a ete tape par personne : sa position ne dit rien.
fn en_clair(e: &serde_json::Error, texte: &str, ecrit: bool) -> PhraseQuiCite {
    use serde_json::error::Category;
    let brut = e.to_string();
    let m = match brut.rsplit_once(" at line ") {
        Some((avant, _)) => avant,
        None => brut.as_str(),
    };
    let ou = match ecrit {
        true => format!(" (ligne {}, colonne {})", e.line(), e.column()),
        false => String::new(),
    };
    // Une faute de syntaxe sur un JSON lisible vient de la forme (serde_json la dit dans la lecture) : un nombre, un
    // oui ou une liste la ou un choix s'attend (`deserialize_enum`, « expected value »), un element de plus que la liste
    // n'en lit (`end_seq`, « trailing characters »). Une `Value` relue est toujours un JSON lisible.
    let lisible = !ecrit || serde_json::from_str::<serde::de::IgnoredAny>(texte).is_ok();
    let mots = PhraseQuiCite::mots_composes;
    match e.classify() {
        Category::Data => donnee_en_clair(m, nombre_avant(texte, e.line(), e.column())),
        Category::Syntax | Category::Eof | Category::Io if lisible => mots(match m {
            "expected value" => format!("la valeur n'est pas un des choix prévus{}", ou),
            "trailing characters" => format!("la liste a trop d'éléments{}", ou),
            _ => format!("la valeur n'a pas la forme attendue{}", ou),
        }),
        Category::Eof => mots(format!("le texte s'arrête avant sa fin{}", ou)),
        Category::Syntax | Category::Io => mots(match m {
            "trailing characters" => format!("il y a de trop après la fin{}", ou),
            "trailing comma" => format!("une virgule est de trop{}", ou),
            "number out of range" => format!("le nombre est trop grand{}", ou),
            _ => format!("ce n'est pas un JSON lisible{}", ou),
        }),
    }
}

/// Une faute de forme (`en_clair`, `Category::Data`), sans sa position, ce qui est venu cite a sa place.
/// `nombre` : le nombre que serde_json venait de lire, quand il ne l'ecrit pas (`nombre_avant`).
fn donnee_en_clair(m: &str, nombre: Option<&str>) -> PhraseQuiCite {
    let mots = PhraseQuiCite::mots_composes;
    // Ce qui est venu, apres ce qu'on attend : il ne se dit que la ou l'on cite.
    let pas = |recu: PhraseQuiCite| PhraseQuiCite::si_citee(PhraseQuiCite::mots(", pas ").puis(recu), "");
    // Ce que serde n'attend pas sous un nom qu'on sait dire : la valeur venue, si elle se dit.
    let sans_forme = |recu: PhraseQuiCite| PhraseQuiCite::si_citee(recu.puis_mots(" n'a pas la forme attendue"), SANS_FORME);
    if let Some(r) = m.strip_prefix("invalid type: ").or_else(|| m.strip_prefix("invalid value: ")) {
        return match r.rsplit_once(", expected ").map(|(recu, attendu)| (recu_en_clair(recu, nombre), attendu_en_clair(attendu))) {
            Some((recu, Some(attendu))) => mots(format!("on attend {}", attendu)).puis(pas(recu)),
            Some((recu, None)) => sans_forme(recu),
            None => mots(SANS_FORME.to_string()),
        };
    }
    if let Some(r) = m.strip_prefix("invalid length ") {
        return match r.rsplit_once(", expected ").map(|(n, attendu)| (mots(format!("une liste {}", d_elements(n))), attendu_en_clair(attendu))) {
            Some((recu, Some(attendu))) => mots(format!("on attend {}", attendu)).puis(pas(recu)),
            Some((recu, None)) => sans_forme(recu),
            None => mots("la liste n'a pas la longueur attendue".to_string()),
        };
    }
    if let Some((valeur, reste)) = m.strip_prefix("unknown variant `").and_then(|r| r.split_once("`, ")) {
        let citee = PhraseQuiCite::mots("« ").puis_citee(valeur).puis_mots(" »");
        return match reste.strip_prefix("expected ") {
            Some(choix) => mots(format!("on attend {}", liste_en_clair(&entre_accents(choix)))).puis(pas(citee)),
            None => PhraseQuiCite::si_citee(citee.puis_mots(" n'est pas un choix possible ici"), "aucun choix n'est possible ici"),
        };
    }
    if let Some((cle, reste)) = m.strip_prefix("unknown field `").and_then(|r| r.split_once("`, ")) {
        return mots(match reste.strip_prefix("expected ").map(entre_accents) {
            Some(cles) if cles.len() == 1 => format!("la clé « {} » n'est pas connue ici (attendue : {})", cle, liste_en_clair(&cles)),
            Some(cles) => format!("la clé « {} » n'est pas connue ici (attendues : {})", cle, liste_en_clair(&cles)),
            None => format!("la clé « {} » n'est pas connue ici : aucune n'est attendue", cle),
        });
    }
    // Sous `#[serde(flatten)]` et `deny_unknown_fields`, la cle de trop se dit seule (serde_derive, `de/struct_.rs`).
    if let Some(cle) = m.strip_prefix("unknown field `").and_then(|r| r.strip_suffix('`')) {
        return mots(format!("la clé « {} » n'est pas connue ici", cle));
    }
    if let Some(cle) = m.strip_prefix("missing field `").and_then(|r| r.strip_suffix('`')) {
        return mots(format!("la clé « {} » manque", cle));
    }
    if let Some(cle) = m.strip_prefix("duplicate field `").and_then(|r| r.strip_suffix('`')) {
        return mots(format!("la clé « {} » est écrite deux fois", cle));
    }
    if m.starts_with("data did not match any variant of untagged enum ") {
        return mots("la valeur n'a aucune des formes admises ici".to_string());
    }
    // Les autres messages de serde (serde `private/de.rs`, serde_core `de/mod.rs` et `de/impls.rs`, serde_derive).
    if m.starts_with("no variant of enum ") && m.ends_with(" found in flattened data") {
        return mots("aucun des choix prévus n'est écrit".to_string());
    }
    if m.starts_with("overflow deserializing ") {
        return mots("le nombre est trop grand".to_string());
    }
    match m {
        "value is missing" => return mots("la valeur manque".to_string()),
        "unexpected map key" => return mots("une clé n'est pas connue ici".to_string()),
        "can only flatten structs and maps"
        | "untagged and internally tagged enums do not support enum input"
        | "i128 is not supported"
        | "u128 is not supported"
        | "cannot deserialize `!`" => return mots(SANS_FORME.to_string()),
        _ => {}
    }
    // Un message que le moteur ecrit lui-meme (`Error::custom`), en francais : il peut citer la valeur, et ne dit ou que
    // s'il est passe par `refus_qui_cite`.
    citant_du_message(m)
}

/// Les noms entre accents graves d'une liste de serde (« `a` », « `a` or `b` », « one of `a`, `b` »).
fn entre_accents(l: &str) -> Vec<&str> {
    l.split('`').skip(1).step_by(2).collect()
}

/// Des choix, des cles, dits en francais : « « a », « b » ou « c » » (`en_clair`, `liste::pas_de_la_liste`).
pub fn liste_en_clair(noms: &[&str]) -> String {
    let dits: Vec<String> = noms.iter().map(|n| format!("« {} »", n)).collect();
    match dits.split_last() {
        Some((dernier, [])) => dernier.clone(),
        Some((dernier, avant)) => format!("{} ou {}", avant.join(", "), dernier),
        None => String::new(),
    }
}

/// UNE VALEUR VENUE, CITEE : « x » ; une valeur vide, une espace en bord ou un caractere de controle (un retour a la
/// ligne) ne se verraient pas entre chevrons : elle s'ecrit alors echappee, entre apostrophes (`fichiers::repr`).
pub fn citee(t: &str) -> String {
    match t.is_empty() || t != t.trim() || t.chars().any(char::is_control) {
        true => crate::fichiers::repr(t),
        false => format!("« {} »", t),
    }
}

/// « de N éléments », « d'un seul élément ».
fn d_elements(n: &str) -> String {
    match n {
        "1" => "d'un seul élément".to_string(),
        _ => format!("de {} éléments", n),
    }
}

/// CE QUE SERDE ATTEND (`Visitor::expecting`), dit en francais. Un `expecting` du depot est ecrit en francais et
/// commence par son determinant (« un objet », « le nom d'un jour de la semaine », « l'… ») : il passe tel quel. Toute
/// autre forme que serde ou une crate ecrit, et que cette liste ne dit pas, est de l'anglais : aucune (`None`), la faute
/// se dit sans elle (« la valeur n'a pas la forme attendue »).
fn attendu_en_clair(a: &str) -> Option<String> {
    // Ce que serde_derive ajoute a l'`expecting` d'une forme lue en liste : « … with 2 elements ».
    let (forme, elements) = match a.rsplit_once(" with ") {
        Some((f, n)) if n.ends_with(" elements") || n == "1 element" => (f, n.split(' ').next()),
        _ => (a, None),
    };
    let en_liste = || match elements {
        Some(n) => format!("une liste {}", d_elements(n)),
        None => "une liste".to_string(),
    };
    let dit = match forme {
        "a string" | "a borrowed string" | "string" | "os string" | "path string" | "a borrowed path" => "un texte",
        "a boolean" => "vrai ou faux (true ou false)",
        "a character" => "un seul caractère",
        "integer with support for saturating semantics" => "un nombre entier",
        // Le nom d'un type de nombre a virgule de serde : « f » et sa largeur.
        _ if forme.strip_prefix('f').is_some_and(|l| l == "32" || l == "64") => "un nombre",
        "a sequence" => "une liste",
        "an empty array" => "une liste vide",
        // `AuMoinsUn`, lue vide.
        "au moins un élément" => "une liste d'au moins un élément",
        "fewer elements in array" => "une liste plus courte",
        "a map" => "un objet",
        "map with a single key" => "un objet d'une seule clé",
        "string or map" => "un texte ou un objet",
        "fewer elements in map" => "un objet de moins de clés",
        "unit" => "une case vide",
        "option" => "une valeur, ou une case vide",
        "any value" => "une valeur",
        "byte array" | "a byte array" | "a borrowed byte array" => "des octets",
        "variant identifier" => "un des choix prévus",
        "newtype variant" => "un choix avec sa valeur",
        "tuple variant" => "un choix avec sa liste",
        "struct variant" => "un choix avec ses clés",
        "field identifier" => "le nom d'une clé",
        _ => {
            if let Some(t) = forme.strip_prefix("a nonzero ") {
                return plage(t).map(|(min, max)| match min.starts_with('-') {
                    true => format!("un nombre entier non nul de {} à {}", min, max),
                    false => format!("un nombre entier de 1 à {}", max),
                });
            }
            if let Some((min, max)) = plage(forme) {
                return Some(format!("un nombre entier de {} à {}", min, max));
            }
            if let Some(n) = forme.strip_prefix("a tuple of size ").or_else(|| forme.strip_prefix("an array of length ")) {
                return Some(format!("une liste {}", d_elements(n)));
            }
            if let Some(n) = forme.strip_suffix(" elements in sequence").or_else(|| forme.strip_suffix(" element in sequence")) {
                return Some(format!("une liste {}", d_elements(n)));
            }
            if let Some(n) = forme.strip_suffix(" elements in map").or_else(|| forme.strip_suffix(" element in map")) {
                return Some(match n {
                    "1" => "un objet d'une seule clé".to_string(),
                    _ => format!("un objet de {} clés", n),
                });
            }
            if forme.starts_with("tuple struct ") || forme.starts_with("tuple variant ") {
                return Some(en_liste());
            }
            if forme.starts_with("struct ") {
                return Some("un objet".to_string());
            }
            if forme.starts_with("unit struct ") {
                return Some("une case vide".to_string());
            }
            if forme.starts_with("unit variant ") {
                return Some("le choix seul".to_string());
            }
            if ["enum ", "internally tagged enum ", "adjacently tagged enum ", "variant of enum "].iter().any(|p| forme.starts_with(p)) {
                return Some("un des choix prévus".to_string());
            }
            // Les cles d'une enum etiquetee (serde `private/de.rs`) : « "t" or "c" », « "t", "c", or other ignored fields »,
            // « a type tag `t` or any other value ».
            if let Some(t) = forme.strip_prefix("a type tag `").and_then(|r| r.strip_suffix("` or any other value")) {
                return Some(format!("la clé « {} », ou une autre", t));
            }
            if forme.starts_with('"') {
                let noms: Vec<&str> = forme.split('"').skip(1).step_by(2).collect();
                return Some(match forme.ends_with(", or other ignored fields") {
                    true => format!("{}, ou une autre clé", noms.iter().map(|n| format!("« {} »", n)).collect::<Vec<_>>().join(", ")),
                    false => liste_en_clair(&noms),
                });
            }
            let premier = forme.split([' ', '\'']).next();
            return match premier.is_some_and(|p| ["un", "une", "des", "du", "le", "la", "les", "l", "ce", "ces"].contains(&p)) {
                true => Some(a.to_string()),
                false => None,
            };
        }
    };
    Some(dit.to_string())
}

/// LA PLAGE D'UN TYPE D'ENTIER (`u8`, `i32`, `usize`…), dite comme on l'ecrit : « -128 », « 4 294 967 295 ».
fn plage(t: &str) -> Option<(String, String)> {
    let (min, max) = match t {
        "u8" => (u8::MIN.to_string(), u8::MAX.to_string()),
        "u16" => (u16::MIN.to_string(), u16::MAX.to_string()),
        "u32" => (u32::MIN.to_string(), u32::MAX.to_string()),
        "u64" => (u64::MIN.to_string(), u64::MAX.to_string()),
        "u128" => (u128::MIN.to_string(), u128::MAX.to_string()),
        "usize" => (usize::MIN.to_string(), usize::MAX.to_string()),
        "i8" => (i8::MIN.to_string(), i8::MAX.to_string()),
        "i16" => (i16::MIN.to_string(), i16::MAX.to_string()),
        "i32" => (i32::MIN.to_string(), i32::MAX.to_string()),
        "i64" => (i64::MIN.to_string(), i64::MAX.to_string()),
        "i128" => (i128::MIN.to_string(), i128::MAX.to_string()),
        "isize" => (isize::MIN.to_string(), isize::MAX.to_string()),
        _ => return None,
    };
    Some((par_milliers(&min), par_milliers(&max)))
}

/// Un entier ecrit en chiffres, par tranches de trois (« -2 147 483 648 »).
fn par_milliers(n: &str) -> String {
    let (signe, chiffres) = match n.strip_prefix('-') {
        Some(c) => ("-", c),
        None => ("", n),
    };
    let mut out = String::from(signe);
    for (i, c) in chiffres.chars().enumerate() {
        if i > 0 && (chiffres.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// LE NOMBRE QUE LE TEXTE `texte` ECRIT JUSTE AVANT SA POSITION (`ligne`, `colonne`, celles de l'erreur) : serde_json
/// situe la faute d'un nombre qu'il garde en texte (`arbitrary_precision`) apres ce nombre, sans l'ecrire. Aucun si ce
/// qui precede n'est pas un nombre.
fn nombre_avant(texte: &str, ligne: usize, colonne: usize) -> Option<&str> {
    let avant = texte.lines().nth(ligne.checked_sub(1)?)?.get(..colonne)?;
    let debut = match avant.rfind(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))) {
        Some(i) => i + 1,
        None => 0,
    };
    Some(&avant[debut..]).filter(|n| serde_json::from_str::<serde_json::Number>(n).is_ok())
}

/// Un nombre ecrit comme on le tape : entier s'il l'est (`3.0`, « 3 »), sinon a virgule (`1.5`, « 1,5 »).
fn nombre_dit(x: &str) -> PhraseQuiCite {
    let cite = match x.strip_suffix(".0") {
        Some(entier) => entier.to_string(),
        None => x.replace('.', ","),
    };
    PhraseQuiCite::mots("le nombre ").puis_citee(cite)
}

/// CE QUE SERDE A RECU (`de::Unexpected`, et `null` de serde_json), dit en francais ; `nombre`, le texte d'un nombre que
/// serde_json ne cite pas (`number`). Une forme qu'on ne sait pas dire : « une autre valeur ».
fn recu_en_clair(r: &str, nombre: Option<&str>) -> PhraseQuiCite {
    let entre = |prefixe: &str, fin: char| r.strip_prefix(prefixe).and_then(|v| v.strip_suffix(fin));
    if let Some(n) = entre("integer `", '`') {
        return PhraseQuiCite::mots("le nombre ").puis_citee(n);
    }
    if let Some(x) = entre("floating point `", '`') {
        return nombre_dit(x);
    }
    if r == "number" {
        return match nombre {
            Some(x) => nombre_dit(x),
            None => PhraseQuiCite::mots("un nombre"),
        };
    }
    if let Some(b) = entre("boolean `", '`') {
        return PhraseQuiCite::mots(if b == "true" { "la valeur vrai (true)" } else { "la valeur faux (false)" });
    }
    if let Some(c) = entre("character `", '`') {
        return PhraseQuiCite::mots("le caractère « ").puis_citee(c).puis_mots(" »");
    }
    if let Some(t) = entre("string \"", '"') {
        return PhraseQuiCite::mots("le texte « ").puis_citee(t).puis_mots(" »");
    }
    PhraseQuiCite::mots(match r {
        "byte array" => "des octets",
        "null" | "unit value" => "une case vide",
        "Option value" => "une valeur facultative",
        "newtype struct" => "une valeur",
        "sequence" => "une liste",
        "map" => "un objet",
        "unit variant" => "un choix seul",
        "enum" | "newtype variant" | "tuple variant" | "struct variant" => "un choix",
        _ => "une autre valeur",
    })
}

/// LE DECIMAL D'UN NOMBRE A VIRGULE D'UN FICHIER, lu exactement dans son texte (le lecteur JSON le garde en texte :
/// `arbitrary_precision`) : sans zero en queue, une decimale au moins sous 10^16 (`1.0` reste `1.0`, `1.50` est
/// `1.5`, `1e5` est `100000.0`).
fn decimal_ecrit(t: &str) -> crate::echec::R<crate::num::Decimal> {
    use std::str::FromStr;
    let d = match crate::num::Decimal::from_str(t).or_else(|_| crate::num::Decimal::from_scientific(t)) {
        Ok(d) => d.normalize(),
        Err(e) => {
            return Err(crate::echec::refus_avec(
                crate::cite!("nombre hors de portee : {}", t),
                crate::echec::Lieu { detail: Some(PhraseMasquee::de_l_erreur(&e)), ..Default::default() },
            ))
        }
    };
    let mut d = d;
    if d.scale() == 0 && d.abs() < crate::num::Decimal::from(10_000_000_000_000_000i64) {
        d.rescale(1);
    }
    Ok(d)
}

/// UN NOMBRE LU TEL QU'IL EST ECRIT (un instant en secondes, `paris::Moment`) : son texte, sans passer par un flottant.
pub fn nombre_en_texte<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    use serde::Deserialize;
    serde_json::Number::deserialize(d).map(|n| n.to_string())
}

/// LE TEXTE D'UN NOMBRE A VIRGULE QUE LE LECTEUR JSON REND : `arbitrary_precision` le passe en objet a cle privee, que
/// `serde_json::Number` sait lire.
pub(crate) fn texte_a_virgule<'de, A: serde::de::MapAccess<'de>>(m: A) -> Result<String, A::Error> {
    use serde::Deserialize;
    serde_json::Number::deserialize(serde::de::value::MapAccessDeserializer::new(m)).map(|n| n.to_string())
}

/// UN NOMBRE JSON DE SON TEXTE (un decimal, un instant) : il s'ecrit tel quel, exact (`ecriture::nombre_ecrit`).
pub fn nombre_du_texte(t: &str) -> serde_json::Number {
    match t.parse::<serde_json::Number>() {
        Ok(n) => n,
        Err(e) => unreachable!("un nombre s'ecrit en chiffres : {} ({})", t, e),
    }
}

/// UN MONTANT OU UN TAUX EN DECIMAL : un entier garde son echelle nulle, un nombre a virgule sa forme la plus courte
/// (`1.0` reste `1.0`, `decimal_ecrit`), un nombre ecrit en texte se lit (`num::dec_texte`).
/// `#[serde(deserialize_with = "socle::forme::decimal")]`.
pub(crate) fn decimal<'de, D: serde::Deserializer<'de>>(d: D) -> Result<crate::num::Decimal, D::Error> {
    d.deserialize_any(EnDecimal { texte: TexteLu::Ecrit })
}

/// LA LECTURE D'UNE GRANDEUR (`grandeurs`) : un nombre JSON ; dans une saisie (`lire_saisie`, la charge d'une route), ce
/// qu'une personne a tape, converti par `tapee` (`grandeurs::lu::tapee`, la seule conversion d'une saisie) ; dans un
/// fichier, jamais un texte.
pub(crate) fn decimal_en_nombre<'de, D: serde::Deserializer<'de>>(d: D, tapee: fn(&str) -> Result<crate::num::Decimal, PhraseQuiCite>) -> Result<crate::num::Decimal, D::Error> {
    d.deserialize_any(EnDecimal { texte: if EN_SAISIE.get() { TexteLu::Tape(tapee) } else { TexteLu::Refuse } })
}

/// `decimal` d'une grandeur qu'un fichier ecrit en texte (une ligne de paie) : dans une saisie, ce qu'une personne a tape,
/// converti par `tapee`, comme `decimal_en_nombre`.
pub(crate) fn decimal_ou_tape<'de, D: serde::Deserializer<'de>>(d: D, tapee: fn(&str) -> Result<crate::num::Decimal, PhraseQuiCite>) -> Result<crate::num::Decimal, D::Error> {
    d.deserialize_any(EnDecimal { texte: if EN_SAISIE.get() { TexteLu::Tape(tapee) } else { TexteLu::Ecrit } })
}

/// Ce qu'un nombre ecrit en texte devient : refuse, lu tel qu'un fichier l'ecrit (`num::dec_texte`), ou converti comme
/// une personne l'a tape.
enum TexteLu {
    Refuse,
    Ecrit,
    Tape(fn(&str) -> Result<crate::num::Decimal, PhraseQuiCite>),
}

/// Le visiteur de `decimal` ; `texte` : ce qu'un nombre ecrit en texte devient.
struct EnDecimal {
    texte: TexteLu,
}

impl<'de> serde::de::Visitor<'de> for EnDecimal {
    type Value = crate::num::Decimal;
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("un nombre")
    }
    fn visit_i64<E: serde::de::Error>(self, i: i64) -> Result<Self::Value, E> {
        Ok(i.into())
    }
    fn visit_u64<E: serde::de::Error>(self, u: u64) -> Result<Self::Value, E> {
        Ok(u.into())
    }
    fn visit_map<A: serde::de::MapAccess<'de>>(self, m: A) -> Result<Self::Value, A::Error> {
        let texte = texte_a_virgule(m)?;
        match self.texte {
            // Dans une saisie, un nombre se lit comme le meme nombre tape (`1e3` se refuse comme « 1e3 »).
            TexteLu::Tape(tapee) => tapee(&texte).map_err(refus_qui_cite),
            TexteLu::Refuse | TexteLu::Ecrit => decimal_ecrit(&texte).map_err(|e| serde::de::Error::custom(e)),
        }
    }
    fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<Self::Value, E> {
        match self.texte {
            TexteLu::Refuse => Err(E::custom(format!("« {} » est écrit en texte : écrire le nombre sans guillemets", s))),
            TexteLu::Ecrit => crate::num::dec_texte(s).map_err(|e| E::custom(e)),
            TexteLu::Tape(tapee) => tapee(s).map_err(refus_qui_cite),
        }
    }
}

/// `decimal`, quand la valeur peut manquer ou etre nulle (avec `#[serde(default)]`).
pub(crate) fn decimal_opt<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<crate::num::Decimal>, D::Error> {
    <Option<Nombre> as serde::Deserialize>::deserialize(d).map(|n| n.map(|n| n.0))
}

/// UN TEXTE DIT : jamais vide ni blanc. `Option<TexteDit>` est la case facultative d'une charge : absente ou nulle, elle
/// est vide (`None`) ; un texte vide ou blanc (`""`, des espaces, des separateurs) ne dit rien et se refuse a la porte.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(transparent)]
pub struct TexteDit(String);

/// CE QUE DIT LE REFUS D'UNE CASE ECRITE SANS RIEN DEDANS (`""`, des espaces) : la seule phrase de ce refus, pour un
/// texte dit (`TexteDit`), une heure facultative, la valeur d'un changement de fiche. Elle dit ce qui est, sans
/// s'adresser a personne, et vaut ainsi pour toute case : la porte la met apres le libelle de la case (`case_refusee` :
/// « Prénom : rien n'y est écrit ») ; une case qu'une charge exige, ecrite ainsi, se dit comme une case exigee vide,
/// « à remplir » (`routes::case_nommee`) ; dans une donnee livree, elle dit au developpeur quelle valeur est vide.
pub const RIEN_D_ECRIT: &str = "rien n'y est écrit";

impl TexteDit {
    /// Le texte `t`, dit ; vide ou blanc, il se refuse.
    pub fn lire(t: &str) -> R<TexteDit> {
        if t.chars().all(blanc) {
            return Err(crate::refus!("{}", Mot(RIEN_D_ECRIT)));
        }
        Ok(TexteDit(t.to_string()))
    }
}

/// Un caractere qui ne dit rien : un blanc, ou un separateur d'information (U+001C a U+001F, que `char::is_whitespace`
/// ne compte pas).
pub fn blanc(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

impl<'de> serde::Deserialize<'de> for TexteDit {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = <String as serde::Deserialize>::deserialize(d)?;
        TexteDit::lire(&t).map_err(|e| serde::de::Error::custom(e))
    }
}

impl std::ops::Deref for TexteDit {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for TexteDit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// UN OBJET DONT L'ORDRE COMPTE (un catalogue montre dans l'ordre du fichier), lu en paires `(cle, valeur)` :
/// `#[serde(deserialize_with = "socle::forme::en_ordre")]` sur un `Vec<(K, T)>` (`K` : un texte, ou un type qui se lit
/// d'un texte). Une cle repetee refuse.
pub fn en_ordre<'de, D, K, T>(d: D) -> Result<Vec<(K, T)>, D::Error>
where
    D: serde::Deserializer<'de>,
    K: serde::Deserialize<'de> + PartialEq + std::fmt::Display,
    T: serde::Deserialize<'de>,
{
    struct Visiteur<K, T>(std::marker::PhantomData<(K, T)>);
    impl<'de, K: serde::Deserialize<'de> + PartialEq + std::fmt::Display, T: serde::Deserialize<'de>> serde::de::Visitor<'de> for Visiteur<K, T> {
        type Value = Vec<(K, T)>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("un objet")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
            let mut out: Vec<(K, T)> = Vec::new();
            while let Some((k, v)) = m.next_entry::<K, T>()? {
                if out.iter().any(|(x, _)| *x == k) {
                    return Err(serde::de::Error::custom(format!("la clé {} est répétée", k)));
                }
                out.push((k, v));
            }
            Ok(out)
        }
    }
    d.deserialize_map(Visiteur(std::marker::PhantomData))
}

/// UN TAUX, UNE QUOTITE, UN COEFFICIENT, UNE QUANTITE QUE LE CALCUL LIT : un nombre (jamais un texte), en decimal, dans
/// sa forme la plus courte, une decimale au moins (`num::court` : `24` se lit `24.0`, `0.10` se lit `0.1`).
/// `#[serde(deserialize_with = "socle::forme::court")]`.
pub(crate) fn court<'de, D: serde::Deserializer<'de>>(d: D) -> Result<crate::num::Decimal, D::Error> {
    struct EnCourt;
    impl<'de> serde::de::Visitor<'de> for EnCourt {
        type Value = crate::num::Decimal;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("un nombre")
        }
        fn visit_i64<E: serde::de::Error>(self, i: i64) -> Result<Self::Value, E> {
            Ok(crate::num::court(i.into()))
        }
        fn visit_u64<E: serde::de::Error>(self, u: u64) -> Result<Self::Value, E> {
            Ok(crate::num::court(u.into()))
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, m: A) -> Result<Self::Value, A::Error> {
            decimal_ecrit(&texte_a_virgule(m)?).map(crate::num::court).map_err(|e| serde::de::Error::custom(e))
        }
    }
    d.deserialize_any(EnCourt)
}

/// Un nombre lu comme `court`, la ou un champ ne se pose pas (une valeur de table, une liste datee), ou la ou il peut
/// manquer (`Option<Court>` : absent ou nul, il est vide).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Court(pub(crate) crate::num::Decimal);

impl Court {
    /// Le nombre tel qu'une phrase le cite, le fichier qui l'écrit nommé à côté (« 1 500 », « 12,5 »).
    pub fn dit(&self) -> String {
        crate::texte::nombre_dit_par_milliers(self.0)
    }
}

impl<'de> serde::Deserialize<'de> for Court {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        court(d).map(Court)
    }
}

/// DEUX TEXTES QUI ECRIVENT LE MEME NOMBRE, a 1e-25 pres (`"2.50"` et `"2.5"` ; un oracle relu, un decimal a 28 chiffres
/// d'un cote) ; un texte qui n'est pas un nombre ecrit au point decimal n'en ecrit aucun.
pub fn memes_nombres_ecrits(x: &str, y: &str) -> bool {
    use std::str::FromStr;
    use crate::num::Decimal;
    match (Decimal::from_str(x), Decimal::from_str(y)) {
        (Ok(x), Ok(y)) => (x - y).abs() < Decimal::from_parts(1, 0, 0, false, 25),
        _ => false,
    }
}

/// Le refus d'un nombre qui ne se lit pas, avec le texte en cause.
pub fn illisible(t: &str) -> PhraseQuiCite {
    crate::cite!("nombre illisible : {}", crate::fichiers::repr(t))
}

/// Un nombre decimal, lu comme `decimal`, la ou un champ ne se pose pas (une valeur de table).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nombre(pub(crate) crate::num::Decimal);

impl Nombre {
    /// LE NOMBRE QU'UNE RUBRIQUE DE LA NORME ECRIT (une DSN : `151.67`, `-2`), comme `num::decimal_lu` le lit, son
    /// echelle gardee : la seule lecture d'un nombre de la norme, avant ou apres que sa place dise sa grandeur
    /// (`grandeurs::lu::norme`) ; `None` : le texte n'est pas un nombre.
    pub fn de_la_norme(t: &str) -> Option<Nombre> {
        crate::num::decimal_lu(t).map(Nombre)
    }

    /// LE NOMBRE QU'UNE PIECE IMPRIME, a la francaise ou non (`num::decimal_a_virgule` : « 1 512,40 », « 0.000 », un
    /// signe en tete), son echelle gardee : la seule lecture d'un nombre imprime, avant ou apres que sa place dise sa
    /// grandeur (`grandeurs::lu::texte`) ; `None` : le texte n'est pas un nombre.
    pub fn a_virgule(t: &str) -> Option<Nombre> {
        crate::num::decimal_a_virgule(t).map(Nombre)
    }
}

impl<'de> serde::Deserialize<'de> for Nombre {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        decimal(d).map(Nombre)
    }
}

/// Il se reecrit en nombre JSON, sa valeur gardee : un entier tel quel (`3`), sinon a virgule dans sa forme la plus
/// courte (`86.67` ; `12.50` s'ecrit `12.5` : `ecrire_a_virgule`) ; une donnee relue puis reecrite (une description de
/// l'atelier) garde la valeur de ses nombres, pas leurs zeros de fin.
impl serde::Serialize for Nombre {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match (self.0.scale(), i64::try_from(self.0.mantissa())) {
            (0, Ok(n)) => s.serialize_i64(n),
            _ => ecrire_a_virgule(&self.0, s),
        }
    }
}

/// Le nombre tel qu'il est lu, son echelle gardee (`12.50`) : ce qu'un avertissement de lecture cite.
impl std::fmt::Display for Nombre {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// UNE LISTE QU'UNE FORME EXIGE NON VIDE (les paliers d'une regle, dont le dernier vaut au-dela) : lue d'un tableau,
/// un tableau vide se refuse a la lecture ; son dernier element se lit sans refus.
#[derive(Debug, Clone, PartialEq)]
pub struct AuMoinsUn<T> {
    avant: Vec<T>,
    dernier: T,
}

impl<T> AuMoinsUn<T> {
    /// Les elements de `liste`, dans l'ordre ; `None` : elle est vide (la forme qui la lit le refuse en ses mots).
    pub fn de(mut liste: Vec<T>) -> Option<AuMoinsUn<T>> {
        let dernier = liste.pop()?;
        Some(AuMoinsUn { avant: liste, dernier })
    }

    /// La liste d'un seul element.
    pub fn un(seul: T) -> AuMoinsUn<T> {
        AuMoinsUn { avant: Vec::new(), dernier: seul }
    }

    /// Ses elements, dans l'ordre.
    pub fn iter(&self) -> impl Iterator<Item = &T> + Clone {
        self.avant.iter().chain(std::iter::once(&self.dernier))
    }

    /// Son dernier element.
    pub fn dernier(&self) -> &T {
        &self.dernier
    }
}

/// Ses elements, dans l'ordre.
impl<T> IntoIterator for AuMoinsUn<T> {
    type Item = T;
    type IntoIter = std::iter::Chain<std::vec::IntoIter<T>, std::iter::Once<T>>;
    fn into_iter(self) -> Self::IntoIter {
        self.avant.into_iter().chain(std::iter::once(self.dernier))
    }
}

impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for AuMoinsUn<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        AuMoinsUn::de(Vec::<T>::deserialize(d)?).ok_or_else(|| serde::de::Error::invalid_length(0, &"au moins un élément"))
    }
}

/// Elle s'ecrit en tableau, ses elements dans l'ordre : la forme qu'elle lit.
impl<T: serde::Serialize> serde::Serialize for AuMoinsUn<T> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.iter())
    }
}

/// UNE VALEUR QUI PEUT NE RIEN DIRE : nulle (`null`), vide (`""`), ou dite, lue en `T` sans passer par une valeur
/// intermediaire (le chemin d'un refus va jusqu'a la cle fautive de `T`). C'est la lecture d'un changement de case de
/// fiche (`droit::fiche::nulle_ou_dite`), qui refuse `""`, quand son type ne range pas sa saisie (`rangee_puis_lue`).
#[derive(Debug, Clone, PartialEq)]
pub enum Remplie<T> {
    Nulle,
    Vide,
    Dite(T),
}

impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for Remplie<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::value::{BoolDeserializer, I64Deserializer, MapAccessDeserializer, SeqAccessDeserializer, StrDeserializer, U64Deserializer};
        struct Lue<T>(std::marker::PhantomData<T>);
        impl<'de, T: serde::Deserialize<'de>> serde::de::Visitor<'de> for Lue<T> {
            type Value = Remplie<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("une valeur, nulle ou vide")
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(Remplie::Nulle)
            }
            fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(Remplie::Nulle)
            }
            fn visit_some<D: serde::Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
                d.deserialize_any(self)
            }
            fn visit_bool<E: serde::de::Error>(self, b: bool) -> Result<Self::Value, E> {
                T::deserialize(BoolDeserializer::<E>::new(b)).map(Remplie::Dite)
            }
            fn visit_i64<E: serde::de::Error>(self, i: i64) -> Result<Self::Value, E> {
                T::deserialize(I64Deserializer::<E>::new(i)).map(Remplie::Dite)
            }
            fn visit_u64<E: serde::de::Error>(self, u: u64) -> Result<Self::Value, E> {
                T::deserialize(U64Deserializer::<E>::new(u)).map(Remplie::Dite)
            }
            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<Self::Value, E> {
                if s.is_empty() {
                    return Ok(Remplie::Vide);
                }
                T::deserialize(StrDeserializer::<E>::new(s)).map(Remplie::Dite)
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, a: A) -> Result<Self::Value, A::Error> {
                T::deserialize(SeqAccessDeserializer::new(a)).map(Remplie::Dite)
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, a: A) -> Result<Self::Value, A::Error> {
                T::deserialize(MapAccessDeserializer::new(a)).map(Remplie::Dite)
            }
        }
        d.deserialize_any(Lue(std::marker::PhantomData))
    }
}

/// UNE VALEUR SAISIE RANGEE PUIS LUE (`Remplie`) : chaque texte qu'elle porte prend la forme que `rangee` lui donne
/// selon son chemin (les cles des objets qui y menent, `[]` pour la valeur elle-meme) avant d'etre lu en `T`. C'est la
/// lecture d'un changement de case de fiche dont le type range sa saisie (`droit::fiche::nulle_ou_dite`) : elle passe
/// par une valeur intermediaire, et le refus d'un texte range dit sa phrase sans le chemin sous la case.
pub fn rangee_puis_lue<'de, D, T>(d: D, rangee: &dyn Fn(&[String], &str) -> Option<String>) -> Result<Remplie<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: DeserializeOwned,
{
    use serde::Deserialize;
    let mut v = match Remplie::<Value>::deserialize(d)? {
        Remplie::Nulle => return Ok(Remplie::Nulle),
        Remplie::Vide => return Ok(Remplie::Vide),
        Remplie::Dite(v) => v,
    };
    ranger_les_textes(&mut v, &mut Vec::new(), rangee);
    // Relue depuis son texte JSON : un nombre a virgule y reste le texte ecrit (`arbitrary_precision`) ;
    // lue de la `Value` meme, il arriverait en flottant.
    let texte = serde_json::to_string(&v).map_err(serde::de::Error::custom)?;
    serde_json::from_str::<T>(&texte).map(Remplie::Dite).map_err(serde::de::Error::custom)
}

/// Chaque texte de `v`, a son chemin `chemin`, range par `rangee`.
fn ranger_les_textes(v: &mut Value, chemin: &mut Vec<String>, rangee: &dyn Fn(&[String], &str) -> Option<String>) {
    match v {
        Value::String(t) => {
            if let Some(r) = rangee(chemin, t) {
                *t = r;
            }
        }
        Value::Array(a) => {
            for x in a {
                ranger_les_textes(x, chemin, rangee);
            }
        }
        Value::Object(o) => {
            for (k, x) in o.iter_mut() {
                chemin.push(k.clone());
                ranger_les_textes(x, chemin, rangee);
                chemin.pop();
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Ecrit un decimal en nombre a virgule (une grandeur en nombre JSON, un taux rendu), exact, comme les fichiers l'ecrivent
/// (`ecriture::a_virgule` : `130.0`).
pub(crate) fn ecrire_a_virgule<S: serde::Serializer>(d: &crate::num::Decimal, s: S) -> Result<S::Ok, S::Error> {
    use serde::Serialize;
    match crate::ecriture::a_virgule(&d.to_string()) {
        Some(t) => nombre_du_texte(&t).serialize(s),
        None => unreachable!("un décimal s'écrit en chiffres : {}", d),
    }
}

/// `ecrire_a_virgule`, quand la valeur peut manquer (nulle, elle s'ecrit `null`).
pub(crate) fn ecrire_a_virgule_opt<S: serde::Serializer>(d: &Option<crate::num::Decimal>, s: S) -> Result<S::Ok, S::Error> {
    match d {
        Some(d) => ecrire_a_virgule(d, s),
        None => s.serialize_none(),
    }
}

/// UNE ABSENCE QU'UN AUTRE QUE NOUS ECRIT `""` : la liste des retours de l'API de net-entreprises (un `id`, une `url`
/// non renseignes, comme `<url/>` dans sa liste XML : guide de l'API DSN v6.8,
/// `atelier/reference/sources/gip-mds-api-dsn/gip-mds-guide-implementation-api-dsn-v6.8-20260706.txt`), le serveur du
/// filet (le `ticket` d'un retour qui n'en a pas encore). `#[serde(default, deserialize_with =
/// "socle::forme::absent_si_vide")]` : `""` ou `null` se lit `None` ; tout autre texte se lit dans la forme de la valeur.
/// Nos propres formes n'ecrivent jamais `""` pour une absence : `null`, ou rien.
pub fn absent_si_vide<'de, T: serde::de::DeserializeOwned, D: serde::Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    let Some(texte) = <Option<String> as serde::Deserialize>::deserialize(d)?.filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    T::deserialize(serde::de::IntoDeserializer::<D::Error>::into_deserializer(texte)).map(Some)
}

/// UN NOMBRE D'UNE DONNEE, garde tel qu'il s'ecrit (`130.0` reste `130.0`, `12` reste `12`) : il se relit et se
/// reecrit a l'identique. Un texte n'en est pas un.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "serde_json::Number", into = "serde_json::Number")]
pub struct NombreLu(serde_json::Number);

impl TryFrom<serde_json::Number> for NombreLu {
    type Error = std::convert::Infallible;
    fn try_from(n: serde_json::Number) -> Result<NombreLu, Self::Error> {
        Ok(NombreLu(n))
    }
}

impl From<NombreLu> for serde_json::Number {
    fn from(n: NombreLu) -> serde_json::Number {
        n.0
    }
}

impl NombreLu {
    /// Le decimal du nombre : un entier tel quel, un nombre a virgule par sa forme la plus courte (`decimal_ecrit`).
    pub(crate) fn decimal(&self) -> R<crate::num::Decimal> {
        match (self.0.as_i64(), self.0.as_u64()) {
            (Some(i), _) => Ok(i.into()),
            (_, Some(u)) => Ok(u.into()),
            (None, None) => decimal_ecrit(&self.0.to_string()),
        }
    }

    /// L'ENTIER QU'IL VAUT EXACTEMENT, ECRIT en chiffres (`12` et `12.0` : « 12 »), comme un entier lu s'ecrit (la cle
    /// d'une case d'un classeur, qui confond `12` et `12.0`) ; `None` : il n'est pas entier, ou ne tient pas en 64 bits
    /// signes ; un nombre hors de portee d'un decimal se refuse.
    pub fn entier_ecrit(&self) -> R<Option<String>> {
        use rust_decimal::prelude::ToPrimitive;
        Ok(Some(self.decimal()?).filter(|d| d.fract().is_zero()).and_then(|d| d.to_i64()).map(|n| n.to_string()))
    }

    /// SA PARTIE ENTIERE, vers zero, en compte (une longueur ecrite `12.7` : 12) ; `None` : elle est negative, ou ne
    /// tient pas en memoire ; un nombre hors de portee d'un decimal se refuse.
    pub fn compte_tronque(&self) -> R<Option<usize>> {
        use rust_decimal::prelude::ToPrimitive;
        Ok(self.decimal()?.trunc().to_usize())
    }

    /// Le nombre dans sa forme la plus courte (`12.50` : `12.5` ; « -0 » s'ecrit « 0 » : `num::nombre`) : la forme
    /// canonique d'un nombre d'un oracle ; un nombre hors de portee d'un decimal se refuse.
    pub fn sans_zero(&self) -> R<String> {
        self.decimal().map(crate::num::nombre)
    }

    /// Le nombre est-il nul (`0`, `0.0`) ?
    pub fn est_nul(&self) -> bool {
        matches!(self.decimal(), Ok(d) if d.is_zero())
    }

    /// Le nombre tel qu'une donnee l'ecrit : un entier tel quel, un nombre a virgule sous sa forme ecrite (`130.0`,
    /// `ecriture::a_virgule`).
    pub fn ecrit(&self) -> String {
        crate::ecriture::nombre_ecrit(&self.0)
    }

    /// Le nombre qu'un texte ecrit en JSON (`12`, `1.50`, `1e-5`), exact ; l'erreur dit pourquoi ce n'en est pas un.
    pub fn du_texte(t: &str) -> Result<NombreLu, serde_json::Error> {
        t.parse::<serde_json::Number>().map(NombreLu)
    }

    pub fn as_u64(&self) -> Option<u64> {
        self.0.as_u64()
    }

    /// Un entier lu en chiffres (la case entiere d'un classeur, `lecture_xlsx`), qui s'ecrit tel quel.
    pub(crate) fn de_l_entier(n: i64) -> NombreLu {
        NombreLu(n.into())
    }
}

impl From<u64> for NombreLu {
    fn from(n: u64) -> NombreLu {
        NombreLu(n.into())
    }
}

impl std::fmt::Display for NombreLu {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Les trois cles qui expliquent un objet d'un fichier, sans rien dire au calcul : `quoi` (ce qu'il est), `note` (une
/// remarque, un pourquoi, une regle d'emploi), `source` (le texte depose qui le fonde).
pub const NOTES: [&str; 3] = ["quoi", "note", "source"];

/// UN OBJET DE FICHES ET SA NOTE (`config/salaries.json`, `config/spectacles.json`) : la note (`note`), et les fiches dans
/// l'ordre du fichier, chacune sous sa cle lue en `K`. Une cle repetee refuse. `#[serde(deserialize_with)]` ne s'y pose
/// pas : la forme l'appelle de son `Deserialize`.
pub fn fiches_et_note<'de, D, K, F>(d: D, note: &'static str) -> Result<(Option<String>, Vec<(K, F)>), D::Error>
where
    D: serde::Deserializer<'de>,
    K: serde::Deserialize<'de>,
    F: serde::Deserialize<'de>,
{
    use serde::de::IntoDeserializer;
    struct Lues<K, F>(&'static str, std::marker::PhantomData<(K, F)>);
    impl<'de, K: serde::Deserialize<'de>, F: serde::Deserialize<'de>> serde::de::Visitor<'de> for Lues<K, F> {
        type Value = (Option<String>, Vec<(K, F)>);
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("un objet de fiches")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
            let (mut note, mut fiches, mut vues) = (None, Vec::new(), std::collections::HashSet::new());
            while let Some(k) = m.next_key::<String>()? {
                if k == self.0 {
                    note = Some(m.next_value()?);
                } else if !vues.insert(k.clone()) {
                    return Err(serde::de::Error::custom(format!("la clé {} est répétée", k)));
                } else {
                    let cle = K::deserialize(k.as_str().into_deserializer())?;
                    fiches.push((cle, m.next_value()?));
                }
            }
            Ok((note, fiches))
        }
    }
    d.deserialize_map(Lues(note, std::marker::PhantomData))
}

/// `lire_en_phrase`, du fichier JSON `fichier` (`fichiers::texte`) ;
/// le disque qui refuse se dit par `echec::du_disque`.
#[track_caller]
pub fn lire_fichier_en_phrase<T: DeserializeOwned>(fichier: &Path, phrase: impl Fn(&str, &PhraseQuiCite) -> PhraseQuiCite) -> R<T> {
    let texte = match crate::fichiers::texte(fichier) { Ok(t) => t, Err(e) => return Err(crate::echec::du_disque(fichier, &e)) };
    du_texte_en_phrase(&texte, phrase)
}

/// Le texte JSON d'un fichier lu en `T`, comme `lire_fichier_en_phrase`.
#[track_caller]
fn du_texte_en_phrase<T: DeserializeOwned>(texte: &str, phrase: impl Fn(&str, &PhraseQuiCite) -> PhraseQuiCite) -> R<T> {
    crate::compteurs::compter(crate::compteurs::Compteur::FeuillesLues);
    if let Some(t) = vite(texte.as_bytes()) {
        return Ok(t);
    }
    let mut d = serde_json::Deserializer::from_str(texte);
    match serde_path_to_error::deserialize(&mut d) { Ok(t) => Ok(t), Err(e) => Err(refus_en_phrase(&phrase, &e, texte)) }
}

#[track_caller]
fn refus_en_phrase(phrase: &impl Fn(&str, &PhraseQuiCite) -> PhraseQuiCite, e: &serde_path_to_error::Error<serde_json::Error>, texte: &str) -> Echec {
    let chemin = e.path().to_string();
    let chemin = if chemin == "." { String::new() } else { chemin };
    let raison = en_clair(e.inner(), texte, true);
    let detail = raison.masquee();
    refus_avec(phrase(&chemin, &raison), Lieu { cle: Some(chemin), detail: Some(detail).filter(|d| !d.texte().is_empty()), ..Lieu::default() })
}

// ------------------------------------------------------------------ les formes partagees

/// Une forme lue, rangee par son type.
type Forme = Arc<dyn Any + Send + Sync>;

/// Ce que chaque fichier lu a donne, par son chemin et le type de sa forme : ses octets d'alors, et sa forme.
type CacheDesFormes = Mutex<HashMap<(PathBuf, TypeId), (Arc<Vec<u8>>, Forme)>>;

/// Les formes lues ou ecrites (`partagee`, `ecrite`), par contenu.
fn formes() -> &'static CacheDesFormes {
    static CACHE: OnceLock<CacheDesFormes> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// LE FICHIER `chemin` VIENT D'ETRE ECRIT DES OCTETS `octets`, TIRES DE `forme` (`ecriture::ecrire_forme`) : sa lecture
/// (`partagee`) la rend sans relire le fichier, pendant le geste comme apres, tant que ses octets sont ceux-la.
pub(crate) fn ecrite<T: Send + Sync + 'static>(chemin: &Path, octets: Vec<u8>, forme: Arc<T>) {
    let cle = (chemin.to_path_buf(), TypeId::of::<T>());
    crate::fichiers::ranger(formes(), cle.clone(), (Arc::new(octets), forme.clone() as Forme));
    change_pendant_le_geste(chemin);
    garder_dans_le_geste(cle, Some(forme));
}

/// UN FICHIER LU EN SA FORME `T`, UNE FOIS PAR CONTENU : hors d'un geste, le fichier se relit a chaque fois (ses octets),
/// et la forme qu'on en avait tiree ne sert que si ses octets sont exactement ceux d'alors. Rien ne se lit perime, quel
/// que soit qui l'a ecrit et quand (une autre fenetre, une restauration, une cle USB aux dates a deux secondes pres) :
/// seule la lecture s'epargne. PENDANT UN GESTE (`geste`), il se lit une fois : la lecture du geste le garde, et ce que
/// le geste ecrit ou efface (`ecriture::ecrire_json`, `ecriture::effacer`) se relit. `None` s'il n'existe pas.
/// Partage : on ne la modifie pas ; deux lectures du meme contenu rendent la meme forme (`Arc::ptr_eq`). Le disque qui
/// refuse le fichier est une panne, de sa classe (`fichiers::panne`) ; un JSON illisible se dit par `echec::du_disque`,
/// une forme fausse par `phrase`, la cle et le detail a part (`lire`) : le fichier est abime (`Classe::Abime`).
#[track_caller]
pub fn partagee<T: DeserializeOwned + Send + Sync + 'static>(chemin: &Path, phrase: &'static str) -> R<Option<Arc<T>>> {
    let cle = (chemin.to_path_buf(), TypeId::of::<T>());
    let en_t = |f: Forme| f.downcast::<T>().map_err(|_| crate::echec::erreur(crate::echec::Classe::DefautDuLogiciel, "Une forme partagée n'a pas le type de sa lecture : le signaler au développeur."));
    if let Some(lu) = GESTE.with(|g| g.borrow().as_ref().and_then(|l| l.get(&cle).cloned())) {
        return lu.map(en_t).transpose();
    }
    let cache = formes();
    let octets = match crate::fichiers::octets(chemin) {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            garder_dans_le_geste(cle, None);
            return Ok(None);
        }
        Err(e) => return Err(crate::fichiers::panne(&e, chemin)),
    };
    let deja = crate::memoire::tenu(cache).get(&cle).filter(|(vus, _)| **vus == octets).map(|(_, f)| f.clone());
    let f = match deja {
        Some(f) => f,
        None => {
            crate::compteurs::compter(crate::compteurs::Compteur::FeuillesLues);
            let f: Forme = Arc::new(des_octets::<T>(chemin, &octets, phrase)?);
            crate::fichiers::ranger(cache, cle.clone(), (Arc::new(octets), f.clone()));
            f
        }
    };
    garder_dans_le_geste(cle, Some(f.clone()));
    en_t(f).map(Some)
}

/// Les octets JSON du fichier `chemin` lus en `T` : un JSON illisible se dit par `echec::du_disque`, une forme fausse par
/// `phrase`, la cle et le detail a part.
#[track_caller]
fn des_octets<T: DeserializeOwned>(chemin: &Path, octets: &[u8], phrase: &'static str) -> R<T> {
    if let Some(t) = vite(octets) {
        return Ok(t);
    }
    let mut d = serde_json::Deserializer::from_slice(octets);
    let t = match serde_path_to_error::deserialize(&mut d) {
        Ok(t) => t,
        Err(e) if e.inner().classify() == serde_json::error::Category::Data => return Err(refus(phrase, None, &e, &String::from_utf8_lossy(octets), true).reclasser(crate::echec::Classe::Abime)),
        Err(e) => return Err(crate::echec::du_disque(&chemin, e.inner())),
    };
    match d.end() { Ok(()) => Ok(t), Err(e) => Err(crate::echec::du_disque(&chemin, &e)) }
}

thread_local! {
    /// LA LECTURE DU GESTE EN COURS (`geste`) : chaque forme que `partagee` a servie, par son chemin et son type (`None` :
    /// absent).
    static GESTE: RefCell<Option<HashMap<(PathBuf, TypeId), Option<Forme>>>> = const { RefCell::new(None) };
}

fn garder_dans_le_geste(cle: (PathBuf, TypeId), f: Option<Forme>) {
    GESTE.with(|g| {
        if let Some(l) = g.borrow_mut().as_mut() {
            l.insert(cle, f);
        }
    });
}

/// Le geste vient d'ecrire ou d'effacer `chemin` (`ecriture::ecrire_json`, `ecriture::effacer`), ou de l'ecrire dans un
/// brouillon que ses lectures voient, ou de laisser tomber ce brouillon (`engagement::stock::Brouillon`) : ce qu'il en
/// avait lu ne vaut plus, il le relit ; un calcul sur un dossier qui le contient (`une_fois_par_geste`) se refait.
pub fn change_pendant_le_geste(chemin: &Path) {
    GESTE.with(|g| {
        if let Some(l) = g.borrow_mut().as_mut() {
            l.retain(|(p, _), _| p != chemin && !chemin.starts_with(p));
        }
    });
}

/// UN CALCUL SUR CE QUE PORTE LE DOSSIER `dossier`, FAIT UNE FOIS PAR GESTE (`geste`), rangé par son type `T` : le
/// premier appel du geste le fait, les suivants rendent le meme ; ce que le geste ecrit ou efface sous `dossier` le
/// defait (`change_pendant_le_geste`). Hors d'un geste, il se fait a chaque appel. Un calcul qui echoue ne se garde pas.
pub fn une_fois_par_geste<T: Send + Sync + 'static>(dossier: &Path, calcul: impl FnOnce() -> R<T>) -> R<Arc<T>> {
    let cle = (dossier.to_path_buf(), TypeId::of::<T>());
    if let Some(Some(f)) = GESTE.with(|g| g.borrow().as_ref().and_then(|l| l.get(&cle).cloned())) {
        return f.downcast::<T>().map_err(|_| crate::echec::refus("Un calcul du geste n'a pas le type de sa lecture : le signaler au développeur."));
    }
    let t = Arc::new(calcul()?);
    garder_dans_le_geste(cle, Some(t.clone()));
    Ok(t)
}

/// CE QUE LE GESTE A DEJA CALCULE SUR LE DOSSIER `dossier` (`une_fois_par_geste`, rangé par son type `T`), sans rien
/// calculer, dans le geste en cours : `None` hors d'un geste, si ce geste ne l'a pas fait, ou si ce qu'il a ecrit depuis
/// l'a defait. Rien ne se garde d'un geste a l'autre.
pub fn deja_dans_le_geste<T: Send + Sync + 'static>(dossier: &Path) -> Option<Arc<T>> {
    let cle = (dossier.to_path_buf(), TypeId::of::<T>());
    GESTE.with(|g| g.borrow().as_ref().and_then(|l| l.get(&cle).cloned().flatten())).and_then(|f| f.downcast::<T>().ok())
}

/// UN GESTE (une route, l'etat d'un mois refait) LIT UNE FOIS ce que la compagnie porte et que `partagee` sert (les
/// engagements, leurs paies, les imprevus) : rendu par `geste`, la lecture vit tant que son garde vit, et tombe avec
/// lui ; un geste ouvert depuis un autre lit dans la lecture de celui-ci. Le geste le plus exterieur est aussi la
/// frontiere des compteurs (`compteurs`) : il les remet a zero en s'ouvrant, et fixe sa duree en se fermant.
pub struct Geste(bool);

#[must_use = "la lecture du geste ne vit que tant que son garde vit"]
pub fn geste() -> Geste {
    let exterieur = GESTE.with(|g| {
        let mut g = g.borrow_mut();
        if g.is_some() {
            return false;
        }
        *g = Some(HashMap::new());
        true
    });
    if exterieur {
        crate::compteurs::ouvrir_le_geste();
    }
    Geste(exterieur)
}

impl Drop for Geste {
    fn drop(&mut self) {
        if self.0 {
            GESTE.with(|g| *g.borrow_mut() = None);
            crate::compteurs::fermer_le_geste();
        }
    }
}

/// LES PHRASES QUE REND UNE ROUTE, celles que l'ecran lit : la `phrase` (un texte), les `phrases` (une liste de textes)
/// et les `aides` (une table de textes) de la reponse et de chaque ligne qu'elle porte, a toute profondeur. Elles se
/// lisent en leur forme : une `phrase` qui n'est pas un texte refuse la lecture ; absente ou `null`, il n'y en a pas. Ce
/// qui porte un autre nom est la forme de la route, deja ecrite : il se parcourt, sans s'y lire. Le parcours d'un JSON
/// brut est une porte : il vit ici (`routes::enveloppe::Rendu` le lit).
#[derive(Clone, Debug, Default)]
pub struct PhrasesRendues {
    /// Chaque `phrase` : la sienne, celle de chaque ligne (une carte, un carre, la frise d'un engagement).
    phrase: Vec<PhraseRendue>,
    /// Les lignes des `phrases` et les textes des `aides`.
    autres: Vec<PhraseRendue>,
    /// Les pas des chemins qui menent a une phrase, chacun une fois, avec celui qui le precede (`Noeud`) : seule une
    /// cle qui mene a une phrase y entre, et le chemin ne s'ecrit que pour la phrase qu'on note (`PhraseSituee::chemin`).
    noeuds: Vec<Noeud>,
}

impl PhrasesRendues {
    /// Toutes, chaque `phrase` d'abord.
    pub fn toutes(&self) -> impl Iterator<Item = PhraseSituee<'_>> {
        self.phrase.iter().chain(&self.autres).map(|phrase| PhraseSituee { noeuds: &self.noeuds, phrase })
    }

    /// LA PLUS LONGUE DES `phrase` : chacune s'affiche dans la place de la route (`Fiche::phrase`). Aucune : rien.
    pub fn plus_longue(&self) -> Option<PhraseSituee<'_>> {
        self.phrase.iter().max_by_key(|p| p.texte.chars().count()).map(|phrase| PhraseSituee { noeuds: &self.noeuds, phrase })
    }
}

/// Une phrase que rend une route, et le dernier pas de son chemin (`PhrasesRendues::noeuds` ; aucun : la racine).
#[derive(Clone, Debug)]
struct PhraseRendue {
    noeud: Option<usize>,
    texte: String,
}

/// Un pas d'un chemin, et le pas qui le precede (aucun : la racine de la reponse).
#[derive(Clone, Debug)]
struct Noeud {
    avant: Option<usize>,
    pas: Pas,
}

/// UNE PHRASE QUE REND UNE ROUTE, et son chemin dans la reponse (`encarts[2].phrase`, `boite.rangs[0].phrases[1]`) : les
/// cles traversees et le rang dans chaque liste. Le chemin n'est fait que des noms de la forme de la route : il dit au
/// developpeur quelle phrase est fautive sans rien dire d'elle, ni de la compagnie (`Pas`).
#[derive(Clone, Copy, Debug)]
pub struct PhraseSituee<'a> {
    noeuds: &'a [Noeud],
    phrase: &'a PhraseRendue,
}

impl PhraseSituee<'_> {
    pub fn texte(&self) -> &str {
        &self.phrase.texte
    }

    /// Son chemin, ecrit : `encarts[2].phrase`.
    pub fn chemin(&self) -> String {
        let mut pas = Vec::new();
        let mut n = self.phrase.noeud;
        // Chaque noeud ne nomme que des noeuds poses avant lui (`Parcours::poser`).
        while let Some(i) = n {
            let noeud = &self.noeuds[i];
            pas.push(&noeud.pas);
            n = noeud.avant;
        }
        pas.reverse();
        chemin_ecrit(&pas)
    }

    /// Sa longueur, en caracteres.
    pub fn longueur(&self) -> usize {
        self.phrase.texte.chars().count()
    }
}

impl<'de> serde::Deserialize<'de> for PhrasesRendues {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<PhrasesRendues, D::Error> {
        let mut p = PhrasesRendues::default();
        let mut chemin = Vec::new();
        serde::de::DeserializeSeed::deserialize(Parcours { rendu: &mut p, chemin: &mut chemin }, d)?;
        Ok(p)
    }
}

/// UN PAS DU CHEMIN D'UNE PHRASE : une cle de la reponse, ou un rang dans une liste. Une cle qui n'a pas la forme d'un
/// nom de la forme d'une route (des minuscules ASCII, des chiffres et des soulignes, une minuscule en tete : ce que
/// `serde` ecrit d'un champ) peut etre une donnee, celle d'une table qu'une reponse range par une cle de la compagnie (un
/// salarie, un mois) : elle ne se dit pas, `*` la remplace. La cle d'un salarie que le logiciel donne est en capitales
/// (`routes::fiches::ecriture`, `propre`) ; une cle importee tout en minuscules, d'un seul mot, passerait : le
/// caviardage du journal des incidents (`compagnie::diagnostic`) la relit encore.
#[derive(Clone, Debug)]
enum Pas {
    Cle(String),
    /// Une cle qui peut etre une donnee : `*`.
    Masquee,
    Rang(usize),
}

impl Pas {
    /// La cle `cle`, que le parcours a lue : elle passe dans le pas sans copie. Le nom d'une cle de forme, un mois
    /// (`crate::mois::Mois`, « 2026-11 ») ou un code de la norme DSN (« S21.G00.40.001 ») ne designent personne et
    /// restent ; toute autre cle peut etre une donnee.
    fn de_la_cle(cle: String) -> Pas {
        let mut c = cle.chars();
        let nom = c.next().is_some_and(|p| p.is_ascii_lowercase()) && c.all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == '_');
        let mois = || se_lit::<crate::mois::Mois>(&Value::String(cle.clone()));
        if nom || mois() || code_de_la_norme(&cle) { Pas::Cle(cle) } else { Pas::Masquee }
    }
}

/// UN CODE DE LA NORME DSN : un bloc (`S21`), une rubrique (`S21.G00.40`) ou une donnee (`S21.G00.40.001`).
fn code_de_la_norme(cle: &str) -> bool {
    let chiffres = |s: &str, n: usize| s.len() == n && s.bytes().all(|o| o.is_ascii_digit());
    let parties: Vec<&str> = cle.split('.').collect();
    let attendu: [&dyn Fn(&str) -> bool; 4] = [
        &|p| p.strip_prefix('S').is_some_and(|r| chiffres(r, 2)),
        &|p| p.strip_prefix('G').is_some_and(|r| chiffres(r, 2)),
        &|p| chiffres(p, 2),
        &|p| chiffres(p, 3),
    ];
    parties.len() <= attendu.len() && parties.iter().zip(attendu.iter()).all(|(p, ok)| ok(p))
}

/// Le chemin `pas`, ecrit : `encarts[2].phrase`.
fn chemin_ecrit(pas: &[&Pas]) -> String {
    let mut s = String::new();
    for p in pas {
        match p {
            Pas::Rang(n) => s.push_str(&format!("[{}]", n)),
            Pas::Cle(c) => {
                if !s.is_empty() {
                    s.push('.');
                }
                s.push_str(c);
            }
            Pas::Masquee => {
                if !s.is_empty() {
                    s.push('.');
                }
                s.push('*');
            }
        }
    }
    s
}

/// Un pas du chemin present : pas encore pose (aucune phrase ne s'est trouvee au-dessous), ou pose, son noeud.
enum Etape {
    Libre(Pas),
    Posee(usize),
}

/// Ce qu'une cle du rendu porte : une `phrase`, des `phrases`, une table de textes (`aides`, `mots_communs`), ou la
/// forme de la route, qui se parcourt.
enum SorteDeCle {
    Phrase,
    Phrases,
    Table,
    Forme,
}

/// Le parcours d'une valeur du rendu, qui range ses phrases dans `PhrasesRendues`, chacune avec le chemin qui y mene.
struct Parcours<'a> {
    rendu: &'a mut PhrasesRendues,
    chemin: &'a mut Vec<Etape>,
}

impl Parcours<'_> {
    /// LE CHEMIN PRESENT, POSE : chaque pas encore libre devient un noeud, a la suite de celui qui le precede ; son
    /// dernier noeud (aucun : la racine).
    fn poser(&mut self) -> Option<usize> {
        let mut avant = None;
        for e in self.chemin.iter_mut() {
            let n = match e {
                Etape::Posee(n) => *n,
                Etape::Libre(pas) => {
                    let pas = std::mem::replace(pas, Pas::Masquee);
                    self.rendu.noeuds.push(Noeud { avant, pas });
                    let n = self.rendu.noeuds.len() - 1;
                    *e = Etape::Posee(n);
                    n
                }
            };
            avant = Some(n);
        }
        avant
    }

    /// La phrase `texte`, au chemin present suivi de `pas` (aucun : la cle presente est la sienne).
    fn situee(&mut self, pas: Option<Pas>, texte: String) -> PhraseRendue {
        let avant = self.poser();
        let noeud = match pas {
            Some(pas) => {
                self.rendu.noeuds.push(Noeud { avant, pas });
                Some(self.rendu.noeuds.len() - 1)
            }
            None => avant,
        };
        PhraseRendue { noeud, texte }
    }
}

impl<'de> serde::de::DeserializeSeed<'de> for Parcours<'_> {
    type Value = ();
    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> serde::de::Visitor<'de> for Parcours<'_> {
    type Value = ();

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("ce qu'une route rend")
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(mut self, mut m: A) -> Result<(), A::Error> {
        while let Some(cle) = m.next_key::<String>()? {
            let sorte = match cle.as_str() {
                "phrase" => SorteDeCle::Phrase,
                "phrases" => SorteDeCle::Phrases,
                "aides" | "mots_communs" => SorteDeCle::Table,
                _ => SorteDeCle::Forme,
            };
            self.chemin.push(Etape::Libre(Pas::de_la_cle(cle)));
            match sorte {
                SorteDeCle::Phrase => {
                    if let Some(t) = m.next_value::<Option<String>>()? {
                        let p = self.situee(None, t);
                        self.rendu.phrase.push(p);
                    }
                }
                SorteDeCle::Phrases => {
                    for (n, t) in m.next_value::<Option<Vec<String>>>()?.into_iter().flatten().enumerate() {
                        let p = self.situee(Some(Pas::Rang(n)), t);
                        self.rendu.autres.push(p);
                    }
                }
                SorteDeCle::Table => {
                    for (c, t) in m.next_value::<Option<std::collections::BTreeMap<String, String>>>()?.into_iter().flatten() {
                        let p = self.situee(Some(Pas::de_la_cle(c)), t);
                        self.rendu.autres.push(p);
                    }
                }
                SorteDeCle::Forme => m.next_value_seed(Parcours { rendu: &mut *self.rendu, chemin: &mut *self.chemin })?,
            }
            self.chemin.pop();
        }
        Ok(())
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut s: A) -> Result<(), A::Error> {
        let mut n = 0;
        loop {
            self.chemin.push(Etape::Libre(Pas::Rang(n)));
            let suite = s.next_element_seed(Parcours { rendu: &mut *self.rendu, chemin: &mut *self.chemin })?;
            self.chemin.pop();
            if suite.is_none() {
                return Ok(());
            }
            n += 1;
        }
    }

    fn visit_some<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_any(self)
    }

    // Une valeur seule n'est la phrase de rien.
    fn visit_none<E: serde::de::Error>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<(), E> {
        Ok(())
    }

    fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<(), E> {
        Ok(())
    }

    fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<(), E> {
        Ok(())
    }

    fn visit_str<E: serde::de::Error>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use std::collections::BTreeMap;
    use std::num::NonZeroU32;

    // Des formes qui ne se lisent jamais : leurs cases ne servent qu'a refuser (`_`, `()`).
    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fiche {
        #[serde(rename = "a")]
        _a: u32,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vide {}

    #[derive(Debug, Deserialize)]
    enum Choix {
        A,
        B(()),
        C {
            #[serde(rename = "x")]
            _x: (),
        },
        D((), ()),
    }

    // Une enum lue sous `flatten` ou sous une enum etiquetee : serde la lit dans ce qu'il a garde (serde `private/de.rs`).
    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct AplatChoix {
        #[serde(flatten)]
        _c: Choix,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct AplatNombre {
        #[serde(flatten)]
        _n: u32,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Interne {
        #[serde(rename = "a")]
        _a: u32,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct AplatStrict {
        #[serde(flatten)]
        _i: Interne,
    }

    #[derive(Debug, Deserialize)]
    #[serde(tag = "t")]
    enum Porte {
        P {
            #[serde(rename = "c")]
            _c: Choix,
        },
    }

    // Un message libre du moteur (`Error::custom`) qui cite la valeur.
    #[derive(Debug)]
    struct Bavard;

    impl<'de> Deserialize<'de> for Bavard {
        fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Bavard, D::Error> {
            let t = String::deserialize(d)?;
            Err(serde::de::Error::custom(format!("« {} » ne se lit pas", t)))
        }
    }

    #[derive(Debug, Deserialize)]
    enum Aucun {}

    #[derive(Debug, Deserialize)]
    #[serde(untagged)]
    enum Ou {
        N {
            #[serde(rename = "n")]
            _n: u32,
        },
        O {
            #[serde(rename = "o")]
            _o: bool,
        },
    }

    #[derive(Debug, Deserialize)]
    #[serde(tag = "t", deny_unknown_fields)]
    enum Etiquete {
        E,
    }

    #[derive(Debug, Deserialize)]
    struct Rien;

    #[derive(Debug, Deserialize)]
    struct Paire((), ());

    /// Le detail que la porte rend, avec la valeur (`lire_texte`) puis sans (`lire_texte_sans_valeur`).
    fn details<T: DeserializeOwned + std::fmt::Debug>(texte: &str) -> [String; 2] {
        let detail = |e: Echec| match e.a_part {
            Some(crate::echec::APart::Lieu(Lieu { detail: Some(d), .. })) => d.texte().to_string(),
            autre => panic!("{} : pas de lieu ({:?})", texte, autre.is_some()),
        };
        [detail(lire_texte::<T>(texte, "x").unwrap_err()), detail(lire_texte_sans_valeur::<T>(texte, "x").unwrap_err())]
    }

    /// Le detail que la porte rend d'une saisie (`lire_saisie`, la charge d'une route), sa case comprise.
    fn saisie<T: DeserializeOwned + std::fmt::Debug>(texte: &str) -> String {
        let v: Value = serde_json::from_str(texte).unwrap();
        match lire_saisie::<T>(&v, "x").unwrap_err().a_part {
            Some(crate::echec::APart::Lieu(Lieu { detail: Some(d), .. })) => d.texte().to_string(),
            Some(crate::echec::APart::Case(c)) => c.detail.dite(),
            autre => panic!("{} : pas de detail ({:?})", texte, autre.is_some()),
        }
    }

    /// UNE ERREUR DE SERDE NE SORT DE LA PORTE QU'EN FRANCAIS (`en_clair`) : un echantillon de chaque forme que serde et
    /// serde_json ecrivent passe par la porte, avec et sans sa valeur, et aucun de leurs mots anglais n'en sort.
    #[test]
    fn une_erreur_de_serde_se_dit_en_francais() {
        let mut dits: Vec<String> = Vec::new();
        let mut d = |l: [String; 2]| dits.extend(l);
        d(details::<String>("1"));
        d(details::<String>("1.5"));
        d(details::<String>("true"));
        d(details::<String>("null"));
        d(details::<String>("[]"));
        d(details::<String>("{}"));
        d(details::<bool>("\"x\""));
        d(details::<u32>("-1"));
        d(details::<u8>("\"x\""));
        d(details::<char>("\"ab\""));
        d(details::<NonZeroU32>("0"));
        d(details::<Vec<u32>>("{}"));
        d(details::<[u32; 2]>("[1]"));
        d(details::<(u32, u32)>("[1]"));
        d(details::<(u32, u32)>("[1, 2, 3]"));
        d(details::<BTreeMap<String, u32>>("[]"));
        d(details::<Fiche>("{\"b\": 1}"));
        d(details::<Fiche>("{}"));
        d(details::<Fiche>("{\"a\": 1, \"a\": 2}"));
        d(details::<Fiche>("1"));
        d(details::<Vide>("{\"b\": 1}"));
        d(details::<Choix>("\"D\""));
        d(details::<Choix>("1"));
        d(details::<Choix>("\"B\""));
        d(details::<Choix>("{\"C\": 1}"));
        d(details::<Aucun>("\"D\""));
        d(details::<Ou>("\"x\""));
        d(details::<Etiquete>("1"));
        d(details::<Rien>("1"));
        d(details::<Paire>("1"));
        d(details::<()>("1"));
        d(details::<Fiche>("{"));
        d(details::<Vec<u32>>("[1 2]"));
        d(details::<Vec<u32>>("[1,]"));
        d(details::<Fiche>("{\"a\" 1}"));
        d(details::<u8>("300"));
        d(details::<i8>("-300"));
        d(details::<Choix>("{\"D\": 1}"));
        d(details::<AplatChoix>("{\"x\": 1}"));
        d(details::<AplatNombre>("{}"));
        d(details::<AplatStrict>("{\"a\": 1, \"b\": 2}"));
        d(details::<Porte>("{\"t\": \"P\", \"c\": 1}"));
        d(details::<Porte>("{\"t\": \"P\", \"c\": {}}"));
        let [bavard, bavard_tu] = details::<Bavard>("\"secret\"");
        assert!(bavard.contains("secret") && !bavard_tu.contains("secret"), "{} / {}", bavard, bavard_tu);
        dits.extend([bavard, bavard_tu]);
        // Les memes par une saisie (une `Value` relue) : sans position, et un choix qui recoit un nombre, une liste ou
        // vrai le dit.
        let saisies = [
            saisie::<String>("null"),
            saisie::<String>("1.5"),
            saisie::<u8>("300"),
            saisie::<Paire>("[1]"),
            saisie::<Choix>("1"),
            saisie::<Choix>("[1]"),
            saisie::<Choix>("true"),
            saisie::<Choix>("{\"D\": 1}"),
            saisie::<AplatChoix>("{\"x\": 1}"),
            saisie::<Porte>("{\"t\": \"P\", \"c\": 1}"),
        ];
        for choix in &saisies[4..7] {
            assert!(choix.contains("un des choix prévus") && !choix.contains("ligne"), "« {} »", choix);
        }
        dits.extend(saisies.iter().cloned());
        // Les mots de serde et de serde_json (`en_clair`), et le nom d'un type de nombre (une lettre, sa largeur).
        const ANGLAIS: [&str; 75] = [
            "invalid", "expected", "unknown", "missing", "duplicate", "field", "fields", "variant", "variants", "integer",
            "floating", "boolean", "string", "sequence", "map", "struct", "enum", "unit", "option", "array", "tuple",
            "length", "size", "character", "byte", "identifier", "element", "elements", "data", "match", "untagged",
            "eof", "parsing", "trailing", "line", "column", "number", "value", "nonzero", "borrowed", "newtype", "one",
            "there", "are", "comma", "characters", "range", "while", "fewer", "any", "path", "ident", "escape", "key",
            "must", "tagged", "internally", "null", "with", "single", "or", "flatten", "flattened", "found", "no", "can",
            "only", "structs", "maps", "is", "other", "ignored", "type", "tag", "supported",
        ];
        let type_de_nombre = |m: &str| m.len() > 1 && m.starts_with(['i', 'u', 'f']) && m[1..].chars().all(|c| c.is_ascii_digit());
        for dit in &dits {
            assert!(!dit.is_empty() && !dit.contains('`'), "« {} »", dit);
            let anglais: Vec<&str> =
                dit.split(|c: char| !c.is_alphanumeric()).filter(|m| ANGLAIS.contains(&m.to_lowercase().as_str()) || type_de_nombre(m)).collect();
            assert!(anglais.is_empty(), "« {} » dit {:?}", dit, anglais);
        }
        for attendu in [
            "on attend un texte, pas le nombre 1",
            "on attend un texte, pas une case vide",
            "on attend un texte, pas le nombre 1,5",
            "on attend un nombre entier de 0 à 255, pas le nombre 300",
            "on attend une liste de 2 éléments, pas une liste d'un seul élément",
        ] {
            assert!(dits.iter().any(|d| d == attendu), "« {} » : {:#?}", attendu, dits);
        }
        assert!(dits.iter().any(|d| d.starts_with("ce n'est pas un JSON lisible (ligne ")), "{:#?}", dits);
    }
}
