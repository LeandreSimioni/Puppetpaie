//! LES TEXTES : le petit programme `textes`, jamais livre, que rien du logiciel ne prend. Il releve les textes deposes
//! (LEGI, KALI, les missions de la DGFiP), les veille (`sources`, `veille`), garde leurs empreintes, et lit ce que Git
//! emporterait avant chaque commit. Il ne prend rien au-dessus du mur : il se compile en deux minutes, et GitHub le refait
//! a chaque passage de ses flux (`textes.yml`, `publier.yml`).
#![forbid(unsafe_code)]

#[macro_use]
extern crate socle;

pub mod commandes;
pub mod empreintes;
pub mod releve;
pub mod sources;
pub mod veille;
pub mod verifier_avant_commit;

/// UN OBJET DONT L'ORDRE COMPTE (un referentiel ecrit dans l'ordre de son texte depose, un resume dans l'ordre ou il
/// s'est lu) : ses paires `(cle, valeur)`, lues (`socle::forme::en_ordre`, une cle repetee refuse) et ecrites
/// (`socle::ecriture::en_ordre`) dans leur ordre. Une cle posee de nouveau garde sa place et prend la valeur neuve.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(transparent, bound(serialize = "V: serde::Serialize"))]
pub struct EnOrdre<V>(#[serde(serialize_with = "socle::ecriture::en_ordre")] pub Vec<(String, V)>);

impl<V> EnOrdre<V> {
    pub fn new() -> EnOrdre<V> {
        EnOrdre(Vec::new())
    }

    /// La valeur de la cle `k`, si elle est posee.
    pub fn valeur(&self, k: &str) -> Option<&V> {
        self.0.iter().find(|(c, _)| c == k).map(|(_, v)| v)
    }

    /// Pose `v` sous la cle `k` : a sa place si elle l'est deja, a la fin sinon.
    pub fn poser(&mut self, k: String, v: V) {
        match self.0.iter_mut().find(|(c, _)| *c == k) {
            Some((_, deja)) => *deja = v,
            None => self.0.push((k, v)),
        }
    }

    /// La valeur de la cle `k`, posee d'abord par `neuve` si elle ne l'est pas.
    pub fn entree(&mut self, k: String, neuve: impl FnOnce() -> V) -> &mut V {
        let i = match self.0.iter().position(|(c, _)| *c == k) {
            Some(i) => i,
            None => {
                self.0.push((k, neuve()));
                self.0.len() - 1
            }
        };
        &mut self.0[i].1
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<'de, V: serde::Deserialize<'de>> serde::Deserialize<'de> for EnOrdre<V> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<EnOrdre<V>, D::Error> {
        socle::forme::en_ordre(d).map(EnOrdre)
    }
}
