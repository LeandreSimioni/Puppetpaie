//! UNE FORMULE ECRITE DANS UN TEXTE : ses valeurs, ses signes, ses parentheses ; le calcul en sort.

use super::{en_mots, Lecteur, Lu};
use crate::source::Source;
use socle::echec::R;
use socle::grandeurs::{Coefficient, Montant, NonNul};

/// LE NOM D'UNE VALEUR dans une formule : les mots du vocabulaire qui la disent, ou la lettre que le texte lui donne.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum NomDeValeur {
    Dite(Vec<Lu>),
    Lettre(char),
}

/// CE QUE VAUT UNE PARTIE D'UNE FORMULE : un nombre, ou de l'argent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ValeurDeFormule {
    Nombre(Coefficient),
    Argent(Montant),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Signe {
    Plus,
    Moins,
    Fois,
    Sur,
    Puissance,
}

impl ValeurDeFormule {
    fn avec(self, signe: Signe, autre: ValeurDeFormule) -> Option<ValeurDeFormule> {
        use ValeurDeFormule::{Argent, Nombre};
        match (self, signe, autre) {
            (Nombre(a), Signe::Plus, Nombre(b)) => Some(Nombre(a + b)),
            (Nombre(a), Signe::Moins, Nombre(b)) => Some(Nombre(a - b)),
            (Nombre(a), Signe::Fois, Nombre(b)) => Some(Nombre(a * b)),
            (Nombre(a), Signe::Fois, Argent(b)) => Some(Argent(b * a)),
            (Nombre(a), Signe::Sur, Nombre(b)) => NonNul::de(b).map(|b| Nombre(a.par(b).en_coefficient())),
            (Argent(a), Signe::Sur, Argent(b)) => NonNul::de(b).map(|b| Nombre(a.par(b).en_coefficient())),
            (Nombre(a), Signe::Puissance, Nombre(b)) => a.puissance(b).map(Nombre),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum FormuleEcrite {
    Nombre(Coefficient),
    Nommee(NomDeValeur),
    Operation(Box<FormuleEcrite>, Signe, Box<FormuleEcrite>),
}

impl FormuleEcrite {
    /// Ce qu'elle vaut, ses valeurs donnees ; rien quand une manque ou qu'une operation ne se fait pas.
    pub(super) fn vaut(&self, valeur: &dyn Fn(&NomDeValeur) -> Option<ValeurDeFormule>) -> Option<ValeurDeFormule> {
        match self {
            FormuleEcrite::Nombre(n) => Some(ValeurDeFormule::Nombre(*n)),
            FormuleEcrite::Nommee(nom) => valeur(nom),
            FormuleEcrite::Operation(a, signe, b) => a.vaut(valeur)?.avec(*signe, b.vaut(valeur)?),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Jeton {
    Valeur(FormuleEcrite),
    Signe(Signe),
    Ouvre,
    Ferme,
}

struct Jetons(std::iter::Peekable<std::vec::IntoIter<Jeton>>);

impl Jetons {
    fn somme(&mut self) -> Option<FormuleEcrite> {
        self.suite(&[Signe::Plus, Signe::Moins], Jetons::produit)
    }

    fn produit(&mut self) -> Option<FormuleEcrite> {
        self.suite(&[Signe::Fois, Signe::Sur], Jetons::facteur)
    }

    fn suite(&mut self, signes: &[Signe], partie: fn(&mut Jetons) -> Option<FormuleEcrite>) -> Option<FormuleEcrite> {
        let mut dite = partie(self)?;
        while let Some(Jeton::Signe(signe)) = self.0.next_if(|j| matches!(j, Jeton::Signe(s) if signes.contains(s))) {
            dite = FormuleEcrite::Operation(Box::new(dite), signe, Box::new(partie(self)?));
        }
        Some(dite)
    }

    /// Une valeur, ou une parenthese ; ce qui la touche apres sa fermeture est son exposant : « [...] P ».
    fn facteur(&mut self) -> Option<FormuleEcrite> {
        match self.0.next()? {
            Jeton::Valeur(v) => Some(v),
            Jeton::Ouvre => {
                let dedans = self.somme()?;
                self.0.next_if_eq(&Jeton::Ferme)?;
                match self.0.next_if(|j| matches!(j, Jeton::Valeur(_))) {
                    Some(Jeton::Valeur(exposant)) => Some(FormuleEcrite::Operation(Box::new(dedans), Signe::Puissance, Box::new(exposant))),
                    _ => Some(dedans),
                }
            }
            Jeton::Signe(_) | Jeton::Ferme => None,
        }
    }
}

impl Lecteur<'_> {
    /// « Coefficient = (T/0,6) x (...) » : ce qu'elle calcule, et la formule.
    pub(super) fn formule_ecrite(&self, s: &Source) -> R<(Vec<Lu>, FormuleEcrite)> {
        let (calcule, formule) = s.citation.split_once('=').ok_or_else(|| self.faute(s, "elle n'écrit pas de formule"))?;
        let (mut jetons, mut debut) = (Vec::new(), 0);
        for (i, c) in formule.char_indices() {
            let suite = formule[i + c.len_utf8()..].trim_start();
            let jeton = match c {
                '×' => Jeton::Signe(Signe::Fois),
                '/' => Jeton::Signe(Signe::Sur),
                '+' => Jeton::Signe(Signe::Plus),
                '-' | '−' if suite.starts_with(|c: char| c.is_ascii_digit()) => Jeton::Signe(Signe::Moins),
                '(' | '[' => Jeton::Ouvre,
                ')' | ']' => Jeton::Ferme,
                _ => continue,
            };
            jetons.extend(self.valeur_ecrite(s, &formule[debut..i])?);
            jetons.push(jeton);
            debut = i + c.len_utf8();
        }
        jetons.extend(self.valeur_ecrite(s, &formule[debut..])?);
        let mut jetons = Jetons(jetons.into_iter().peekable());
        let dite = jetons.somme().filter(|_| jetons.0.next().is_none()).ok_or_else(|| self.faute(s, "sa formule ne se lit pas"))?;
        Ok((self.libelle(s, calcule)?, dite))
    }

    /// Un nombre, un nom, ou rien entre deux signes.
    fn valeur_ecrite(&self, s: &Source, mots: &str) -> R<Option<Jeton>> {
        let mut lettres = mots.chars().filter(|c| c.is_alphanumeric());
        let nommee = match (&self.libelle(s, mots)?[..], lettres.next(), lettres.next()) {
            ([], None, _) => return Ok(None),
            ([Lu::Nombre(n)], ..) => FormuleEcrite::Nombre(*n),
            ([], Some(lettre), None) => FormuleEcrite::Nommee(NomDeValeur::Lettre(lettre)),
            (dits @ [_, ..], ..) if !dits.iter().any(|l| matches!(l, Lu::Nombre(_))) => FormuleEcrite::Nommee(NomDeValeur::Dite(dits.to_vec())),
            _ => return Err(self.faute(s, &format!("sa formule emploie « {} », qui n'est pas une valeur", en_mots(mots).join(" ")))),
        };
        Ok(Some(Jeton::Valeur(nommee)))
    }
}
