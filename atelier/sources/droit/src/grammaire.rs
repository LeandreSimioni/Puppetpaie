//! LA GRAMMAIRE : chaque calcul d'une paie est la phrase d'un texte, faite de mots du vocabulaire. Un mot est un type
//! (`Mot`), defini dans `vocabulaire.json` avec son texte et les facons dont les textes le disent. Une phrase est une operation
//! entre des mots (`Phrase`), avec son texte dans `grammaire.json` : elle ne se lit pas si ce texte n'ecrit pas chacun de ses
//! mots et son operation, et le logiciel ne se fabrique pas. Un montant qui a un mot (`Chiffre`) ne se fait que par une phrase ;
//! il garde celles qui l'ont fait, et leurs textes avec elles (`Chiffre::selon`).

use crate::avis::Selon;
use crate::source::{regle, regles, Fondement};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Montant};
use socle::valeur_de_texte::{facon_dite_dans, MotsDuTexte, Regle};
use std::marker::PhantomData;
use std::sync::{Arc, OnceLock};

// ------------------------------------------------------------------------------------------------------------ les mots

regle! {
    /// UN MOT DU VOCABULAIRE : toutes les facons dont les textes le disent, chacune ecrite dans un des siens.
    pub struct UnMot {
        pub facons: Vec<MotsDuTexte>,
    }
}

/// UN MOT DE LA LOI QU'UN MONTANT PORTE. Deux montants de mots differents ne se confondent pas : la phrase qui attend un
/// plafond ne prend pas une remuneration.
pub trait Mot {
    fn dans(mots: &Mots) -> &UnMot;
}

/// UN MOT DONT LE MONTANT VIENT DU DEHORS DU CALCUL : une case que la personne remplit, un chiffre qu'un texte fixe.
#[diagnostic::on_unimplemented(message = "« {Self} » se calcule : son montant ne vient que d'une phrase de `grammaire.json`")]
pub trait Donne: Mot {}

macro_rules! les_mots {
    ($($(#[$m:meta])* $mot:ident = $champ:ident $(: $donne:ident)?,)*) => {
        $(
            $(#[$m])*
            #[derive(Debug, Clone, Copy, PartialEq, Eq)]
            pub struct $mot;

            impl Mot for $mot {
                fn dans(mots: &Mots) -> &UnMot {
                    &mots.$champ
                }
            }

            $(impl $donne for $mot {})?
        )*

        regles! {
            /// LES MOTS D'UNE PAIE (`vocabulaire.json`, `paie`).
            pub struct Mots {
                $(pub $champ: UnMot,)*
            }
        }
    };
}

les_mots! {
    /// Ce sur quoi se calculent les cotisations de securite sociale d'une paie : sa remuneration, deduction faite, prevoyance
    /// reintegree comprise.
    BaseDesCotisations = base_des_cotisations,
    /// Le montant brut que l'abattement de la CSG compte.
    BrutDeLaCsg = brut_de_la_csg,
    /// Le plafond de la securite sociale d'une paie.
    Plafond = plafond: Donne,
    /// La remuneration dans la limite du plafond.
    Tranche1 = tranche_1,
    /// Entre le plafond et huit plafonds.
    Tranche2 = tranche_2,
    /// Les deux tranches ensemble.
    Tranches1Et2 = tranches_1_et_2,
    /// Entre le plafond et quatre : la tranche 2 d'une prevoyance conventionnelle.
    Tranche2DePrevoyance = tranche_2_de_prevoyance,
    /// Ce sur quoi se calcule la contribution d'equilibre technique.
    AssietteDeLaCet = assiette_de_la_cet,
    /// La part du brut que la CSG abat pour frais professionnels.
    PartAbattue = part_abattue,
    /// Ce sur quoi se calcule la cotisation Apec d'un cadre.
    AssietteDeLApec = assiette_de_l_apec,
    /// Ce sur quoi se calcule la contribution d'assurance chomage.
    AssietteDuChomage = assiette_du_chomage,
}

// -------------------------------------------------------------------------------------------------------- les chiffres

/// LES PHRASES QUI ONT FAIT UN MONTANT, une par bit, a leur rang dans `grammaire.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Trace(u128);

impl Trace {
    const AUCUNE: Trace = Trace(0);

    fn avec(self, autre: Trace) -> Trace {
        Trace(self.0 | autre.0)
    }

    fn et(self, rang: u32) -> Trace {
        Trace(self.0 | 1 << rang)
    }

    fn a(self, rang: u32) -> bool {
        self.0 & 1 << rang != 0
    }
}

/// UN MONTANT QUI A UN MOT, et les phrases qui l'ont fait.
pub struct Chiffre<M> {
    montant: Montant,
    trace: Trace,
    mot: PhantomData<fn() -> M>,
}

impl<M> Clone for Chiffre<M> {
    fn clone(&self) -> Chiffre<M> {
        *self
    }
}

impl<M> Copy for Chiffre<M> {}

impl<M> std::fmt::Debug for Chiffre<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.montant.fmt(f)
    }
}

impl<M> PartialEq for Chiffre<M> {
    fn eq(&self, autre: &Chiffre<M>) -> bool {
        self.montant == autre.montant
    }
}

impl<M> Chiffre<M> {
    /// Rien : aucune somme de ce mot.
    pub const AUCUN: Chiffre<M> = Chiffre { montant: Montant::ZERO, trace: Trace::AUCUNE, mot: PhantomData };

    fn fait(montant: Montant, trace: Trace) -> Chiffre<M> {
        Chiffre { montant, trace, mot: PhantomData }
    }

    /// Celui qu'une paie deja faite a ecrit.
    pub(crate) fn ecrit(montant: Montant) -> Chiffre<M> {
        Chiffre::fait(montant, Trace::AUCUNE)
    }

    pub fn montant(self) -> Montant {
        self.montant
    }

    pub fn au_centime(self) -> Chiffre<M> {
        Chiffre::fait(self.montant.au_centime(), self.trace)
    }

    /// Tous les textes qui l'ont fait : ceux de ses phrases, puis ceux des mots qu'elles emploient. `None` : aucune phrase.
    pub fn selon(self) -> R<Option<Selon>> {
        let (g, mots) = (grammaire()?, crate::mots::mots()?);
        let mut selon: Option<Selon> = None;
        for p in g.toutes().into_iter().filter(|p| self.trace.a(p.rang())) {
            for texte in std::iter::once(p.texte()).chain(p.mots(&mots.paie).into_iter().map(|m| &m.source)) {
                selon = Some(match selon {
                    Some(s) => s.joint(texte),
                    None => texte.into(),
                });
            }
        }
        Ok(selon)
    }
}

impl<M: Donne> Chiffre<M> {
    pub fn donne(montant: Montant) -> Chiffre<M> {
        Chiffre::fait(montant, Trace::AUCUNE)
    }
}

// -------------------------------------------------------------------------------------------------------- les phrases

/// UNE OPERATION QU'UNE PHRASE DIT : ses mots, et les facons dont un texte la dit. Ce sont des mots de mathematiques : ils
/// n'ont pas de texte.
pub trait Operation {
    const DITE: &'static [&'static str];

    fn mots(mots: &Mots) -> Vec<&UnMot>;
}

/// UNE PHRASE : son operation, et le texte qui l'ecrit.
#[derive(Debug, Clone)]
pub struct Phrase<O> {
    source: Fondement,
    rang: u32,
    operation: PhantomData<fn() -> O>,
}

impl<'de, O> serde::Deserialize<'de> for Phrase<O> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Phrase<O>, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Ecrite {
            source: Fondement,
            #[serde(rename = "note")]
            _note: Option<String>,
        }
        let e = Ecrite::deserialize(d)?;
        Ok(Phrase { source: e.source, rang: 0, operation: PhantomData })
    }
}

impl<O> Regle for Phrase<O> {
    fn citations(&self) -> Vec<&str> {
        self.source.citations()
    }
}

/// Une phrase, quelle que soit son operation.
trait PhraseDite {
    fn rang(&self) -> u32;
    fn texte(&self) -> &Fondement;
    fn mots<'a>(&self, mots: &'a Mots) -> Vec<&'a UnMot>;
    fn dite(&self) -> &'static [&'static str];
}

impl<O: Operation> PhraseDite for Phrase<O> {
    fn rang(&self) -> u32 {
        self.rang
    }

    fn texte(&self) -> &Fondement {
        &self.source
    }

    fn mots<'a>(&self, mots: &'a Mots) -> Vec<&'a UnMot> {
        O::mots(mots)
    }

    fn dite(&self) -> &'static [&'static str] {
        O::DITE
    }
}

/// CE QUE LA PHRASE `nom` NE DIT PAS DANS SON TEXTE : un de ses mots, ou son operation.
fn ce_qui_manque(nom: &str, p: &dyn PhraseDite, mots: &Mots) -> Option<String> {
    let textes = p.texte().citations();
    let dite = |facon: &str| textes.iter().any(|t| facon_dite_dans(t, facon));
    let manque = |facons: Vec<&str>| (!facons.iter().any(|f| dite(f))).then(|| format!("{} : son texte n'écrit aucun de ces mots : {}", nom, facons.join(", ")));
    p.mots(mots).into_iter().map(|m| m.facons.iter().map(MotsDuTexte::as_str).collect()).chain([p.dite().to_vec()]).find_map(manque)
}

macro_rules! les_phrases {
    ($($(#[$m:meta])* $nom:ident: $operation:ty,)*) => {
        regles! {
            /// LES PHRASES D'UNE PAIE (`grammaire.json`).
            pub struct Grammaire {
                $($(#[$m])* pub $nom: Phrase<$operation>,)*
            }
        }

        impl Grammaire {
            /// Chacune a son rang, et ses mots dans son texte ; sinon la grammaire ne se lit pas.
            fn verifiee(mut self, mots: &Mots) -> R<Grammaire> {
                let mut rang = 0;
                $(
                    self.$nom.rang = rang;
                    rang += 1;
                )*
                if rang > u128::BITS {
                    return Err(socle::echec::refus(socle::du_logiciel!("La grammaire livrée a plus de phrases que la trace d'un montant n'en garde.")));
                }
                let fautes: Vec<String> = [$(ce_qui_manque(stringify!($nom), &self.$nom, mots),)*].into_iter().flatten().collect();
                match fautes.is_empty() {
                    true => Ok(self),
                    false => Err(socle::echec::refus(format!("{} {}", ILLISIBLE, fautes.join(" ; ")))),
                }
            }

            fn toutes(&self) -> Vec<&dyn PhraseDite> {
                vec![$(&self.$nom,)*]
            }
        }
    };
}

const ILLISIBLE: &str = socle::du_logiciel!("La grammaire livrée avec le logiciel ne se lit pas.");

/// LA SEULE LECTURE DE `grammaire.json`.
pub fn grammaire() -> R<Arc<Grammaire>> {
    static CACHE: OnceLock<Arc<Grammaire>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/grammaire.json"), ILLISIBLE, |g: Grammaire| g.verifiee(&crate::mots::mots()?.paie))
}

/// « A dans la limite de L » : le plus petit des deux.
pub struct DansLaLimite<A, L, R>(PhantomData<(A, L, R)>);

impl<A: Mot, L: Mot, R: Mot> Operation for DansLaLimite<A, L, R> {
    const DITE: &'static [&'static str] = &["dans la limite", "ne dépasse pas", "n'excède pas"];

    fn mots(m: &Mots) -> Vec<&UnMot> {
        vec![A::dans(m), L::dans(m), R::dans(m)]
    }
}

impl<A, L, R> Phrase<DansLaLimite<A, L, R>> {
    pub fn faite(&self, a: Chiffre<A>, limite: Chiffre<L>) -> Chiffre<R> {
        Chiffre::fait(a.montant.min(limite.montant), a.trace.avec(limite.trace).et(self.rang))
    }
}

/// « A dans la limite de tant de fois L » : le nombre vient de sa regle.
pub struct DansTantDeFois<A, L, R>(PhantomData<(A, L, R)>);

impl<A: Mot, L: Mot, R: Mot> Operation for DansTantDeFois<A, L, R> {
    const DITE: &'static [&'static str] = &["fois"];

    fn mots(m: &Mots) -> Vec<&UnMot> {
        vec![A::dans(m), L::dans(m), R::dans(m)]
    }
}

impl<A, L, R> Phrase<DansTantDeFois<A, L, R>> {
    pub fn faite(&self, a: Chiffre<A>, limite: Chiffre<L>, fois: Coefficient) -> Chiffre<R> {
        Chiffre::fait(a.montant.min(limite.montant * fois), a.trace.avec(limite.trace).et(self.rang))
    }
}

/// « La part de A comprise entre L et tant de fois L ».
pub struct Entre<A, L, R>(PhantomData<(A, L, R)>);

impl<A: Mot, L: Mot, R: Mot> Operation for Entre<A, L, R> {
    const DITE: &'static [&'static str] = &["compris entre", "comprise entre"];

    fn mots(m: &Mots) -> Vec<&UnMot> {
        vec![A::dans(m), L::dans(m), R::dans(m)]
    }
}

impl<A, L, R> Phrase<Entre<A, L, R>> {
    pub fn faite(&self, a: Chiffre<A>, bas: Chiffre<L>, fois: Coefficient) -> Chiffre<R> {
        let part = Montant::ZERO.max(a.montant.min(bas.montant * fois) - bas.montant);
        Chiffre::fait(part, a.trace.avec(bas.trace).et(self.rang))
    }
}

/// « Quand A excede L, sur B » : B entier, ou rien.
pub struct SiExcede<A, L, B, R>(PhantomData<(A, L, B, R)>);

impl<A: Mot, L: Mot, B: Mot, R: Mot> Operation for SiExcede<A, L, B, R> {
    const DITE: &'static [&'static str] = &["excède", "dépasse"];

    fn mots(m: &Mots) -> Vec<&UnMot> {
        vec![A::dans(m), L::dans(m), B::dans(m), R::dans(m)]
    }
}

impl<A, L, B, R> Phrase<SiExcede<A, L, B, R>> {
    pub fn faite(&self, a: Chiffre<A>, limite: Chiffre<L>, b: Chiffre<B>) -> Chiffre<R> {
        let trace = a.trace.avec(limite.trace).avec(b.trace).et(self.rang);
        Chiffre::fait(if a.montant > limite.montant { b.montant } else { Montant::ZERO }, trace)
    }
}

/// « La somme des » : ce que l'annee a deja d'un mot, et ce que la paie y ajoute. `F` : les mots qui se cumulent.
pub struct FaitMasse;

/// Un mot que l'annee cumule.
pub trait SeCumule: Mot {}

impl SeCumule for BaseDesCotisations {}
impl SeCumule for BrutDeLaCsg {}
impl SeCumule for Plafond {}

impl Operation for FaitMasse {
    const DITE: &'static [&'static str] = &["fait masse", "la somme des"];

    fn mots(m: &Mots) -> Vec<&UnMot> {
        vec![BaseDesCotisations::dans(m), Plafond::dans(m)]
    }
}

impl Phrase<FaitMasse> {
    pub fn faite<M: SeCumule>(&self, avant: Chiffre<M>, paie: Chiffre<M>) -> Chiffre<M> {
        Chiffre::fait(avant.montant + paie.montant, avant.trace.avec(paie.trace).et(self.rang))
    }
}

/// « Diminuée du montant des assiettes plafonnées appliquées » : ce qui reste a cotiser d'une assiette plafonnee de l'annee.
pub struct DiminueeDesAppliquees;

/// Un mot dont l'assiette, plafonnee, se regularise sur l'annee.
pub trait SeRegularise: Mot {}

impl SeRegularise for Tranche1 {}
impl SeRegularise for Tranche2 {}
impl SeRegularise for Tranches1Et2 {}
impl SeRegularise for Tranche2DePrevoyance {}
impl SeRegularise for AssietteDeLaCet {}
impl SeRegularise for PartAbattue {}

impl Operation for DiminueeDesAppliquees {
    const DITE: &'static [&'static str] = &["diminuée du montant"];

    fn mots(m: &Mots) -> Vec<&UnMot> {
        vec![BaseDesCotisations::dans(m), Plafond::dans(m), Tranche1::dans(m)]
    }
}

impl Phrase<DiminueeDesAppliquees> {
    pub fn faite<M: SeRegularise>(&self, de_l_annee: Chiffre<M>, appliquees: Chiffre<M>) -> Chiffre<M> {
        Chiffre::fait(de_l_annee.montant - appliquees.montant, de_l_annee.trace.avec(appliquees.trace).et(self.rang))
    }
}

les_phrases! {
    masse_de_l_annee: FaitMasse,
    regularisation: DiminueeDesAppliquees,
    tranche_1: DansLaLimite<BaseDesCotisations, Plafond, Tranche1>,
    tranche_2: Entre<BaseDesCotisations, Plafond, Tranche2>,
    tranches_1_et_2: DansTantDeFois<BaseDesCotisations, Plafond, Tranches1Et2>,
    tranche_2_de_prevoyance: Entre<BaseDesCotisations, Plafond, Tranche2DePrevoyance>,
    assiette_de_la_cet: SiExcede<BaseDesCotisations, Plafond, Tranches1Et2, AssietteDeLaCet>,
    part_abattue: DansTantDeFois<BrutDeLaCsg, Plafond, PartAbattue>,
    assiette_de_l_apec: DansTantDeFois<BaseDesCotisations, Plafond, AssietteDeLApec>,
    assiette_du_chomage: DansTantDeFois<BaseDesCotisations, Plafond, AssietteDuChomage>,
}
