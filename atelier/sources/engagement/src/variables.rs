//! CE QUE LE CALCUL D'UNE PAIE SAIT DE SON SALARIE (`VariablesDUnePaie`), lu avant lui par sa seule porte
//! (`variables_de_la_paie`) : le calcul (`calcul::calculer_apres`) n'ouvre aucun fichier et ne relit aucune paie
//! validee ; il recoit ce qu'il lit.
//!
//! Chaque lecture garde ses notes a part (`socle::fichiers::noter_a_part`) et ne les pose au registre du calcul que
//! quand le calcul s'en sert (`Lecture::valeur`) : l'empreinte d'une paie reste la liste de ce qu'elle a lu, ni plus ni
//! moins. Une lecture qui refuse ne refuse que le calcul qui s'en sert, au moment ou il s'en sert : ce que le calcul
//! d'une paie ne lit pas (le plafond regularise d'un artiste) ne ferme pas sa paie.

use droit::contexte::{Contexte, IdSalarie};
use socle::echec::R;
use socle::fichiers::Notees;
use socle::mois::Mois;

use crate::calcul::Paie;
use crate::etats::PaieAnterieure;
use crate::imprevus::Imprevu;
use crate::stock::Objet;
use crate::Engagement;

/// UNE LECTURE FAITE PAR LA PORTE (`variables_de_la_paie`) : ce que son lecteur a rendu, ou son refus, et ce qu'il a
/// note, que le calcul pose a son registre quand il s'en sert (`valeur`).
#[derive(Clone)]
pub struct Lecture<T> {
    lu: R<T>,
    notees: Notees,
}

impl<T> Lecture<T> {
    fn faite(lire: impl FnOnce() -> R<T>) -> Lecture<T> {
        let (lu, notees) = socle::fichiers::noter_a_part(lire);
        Lecture { lu, notees }
    }

    /// Ce que le lecteur a rendu, ou son refus ; ce qu'il a note se pose au registre ouvert.
    pub(crate) fn valeur(&self) -> R<&T> {
        self.notees.rejouer();
        match &self.lu {
            Ok(v) => Ok(v),
            Err(e) => Err(e.clone()),
        }
    }
}

/// CE QUE LA PAIE D'UN ENGAGEMENT SAIT DE SON SALARIE POUR SON MOIS : les paies des cartes validees du mois qui la
/// precedent, dans l'ordre de la saisie ; pour chaque mois de l'annee civile avant le sien, ce qui lui a ete verse
/// (`etats::paies_du_salarie`), ses paies validees qui se regularisent (`etats::paies_validees_regularisees`) et ses
/// paies validees d'intermittent (`etats::paies_validees_intermittentes`) ; les engagements qui le nomment
/// (`stock::objets`), et ses imprevus (`imprevus::du_salarie`). Seule `variables_de_la_paie` la remplit.
#[derive(Clone)]
pub struct VariablesDUnePaie {
    /// Le salarie tel que l'engagement le nomme, la cle de sa fiche, et le mois de la paie : ce que les lectures valent.
    nomme: IdSalarie,
    salarie: IdSalarie,
    mois: Mois,
    /// Les paies des cartes validees du meme mois qui precedent celle-ci, dans l'ordre de la saisie.
    pub(crate) du_mois: Vec<Paie>,
    versees: Vec<(Mois, Lecture<Vec<PaieAnterieure>>)>,
    regularisees: Vec<(Mois, Lecture<Vec<Paie>>)>,
    intermittentes: Vec<(Mois, Lecture<Vec<Paie>>)>,
    /// Les engagements de la compagnie qui nomment le salarie, fichier par fichier, du plus ancien au plus recent.
    pub(crate) historique: Lecture<Vec<Objet>>,
    /// Les imprevus du salarie, dans l'ordre du magasin.
    imprevus: Lecture<Vec<Imprevu>>,
}

/// LA PORTE DES VARIABLES D'UNE PAIE : ce que la paie de l'engagement `eng` lira de son salarie, lu ici, avant elle,
/// avec le contexte que son calcul prend (au dernier jour de sa periode payee), et `du_mois`, les paies des cartes
/// validees du mois qui la precedent. Ce qui ne se lit pas reste a son refus, que seul le calcul qui s'en sert rend.
pub(crate) fn variables_de_la_paie(ctx: &Contexte, eng: &Engagement, du_mois: Vec<Paie>) -> R<VariablesDUnePaie> {
    let fin = eng.periode_payee()?.fin();
    let ctx = &ctx.au(&fin)?;
    let mois = fin.mois_civil();
    let salarie = ctx.fiche_de(&eng.salarie)?.id;
    let avant: Vec<Mois> = mois.annee().les_mois().into_iter().filter(|m| *m < mois).collect();
    let chaque = |lire: &dyn Fn(Mois) -> R<Vec<Paie>>| -> Vec<(Mois, Lecture<Vec<Paie>>)> { avant.iter().map(|m| (*m, Lecture::faite(|| lire(*m)))).collect() };
    let versees = avant.iter().map(|m| (*m, Lecture::faite(|| crate::etats::paies_du_salarie(ctx, *m, &salarie)))).collect();
    let regularisees = chaque(&|m| crate::etats::paies_validees_regularisees(ctx, m, &salarie));
    let intermittentes = chaque(&|m| crate::etats::paies_validees_intermittentes(ctx, m, &salarie));
    let nomme = eng.salarie.clone();
    let historique = Lecture::faite(|| Ok(crate::stock::objets(&ctx.racine)?.into_iter().filter(|o| o.carte().salarie.as_ref() == Some(&nomme)).collect()));
    let imprevus = Lecture::faite(|| crate::imprevus::du_salarie(&ctx.racine, &salarie));
    Ok(VariablesDUnePaie { nomme, salarie, mois, du_mois, versees, regularisees, intermittentes, historique, imprevus })
}

impl VariablesDUnePaie {
    /// Sont-elles celles d'une paie du salarie que l'engagement nomme `nomme`, payee en `mois` ?
    pub(crate) fn de(&self, nomme: &IdSalarie, mois: Mois) -> bool {
        &self.nomme == nomme && self.mois == mois
    }

    /// Les memes, les paies du mois qui precedent etant `du_mois` (une periode elementaire compte celles d'avant elle).
    pub(crate) fn apres(&self, du_mois: Vec<Paie>) -> VariablesDUnePaie {
        VariablesDUnePaie { du_mois, ..self.clone() }
    }

    /// Ce qui a ete verse au salarie `cle` en `m`, un mois de l'annee avant `mois`, celui de sa paie.
    pub(crate) fn versees(&self, mois: Mois, cle: &IdSalarie, m: Mois) -> R<&Vec<PaieAnterieure>> {
        self.lue(&self.versees, mois, cle, m)
    }

    /// Les paies validees qui se regularisent du salarie `cle` en `m`, un mois de l'annee avant `mois`.
    pub(crate) fn regularisees(&self, mois: Mois, cle: &IdSalarie, m: Mois) -> R<&Vec<Paie>> {
        self.lue(&self.regularisees, mois, cle, m)
    }

    /// Les paies validees d'intermittent du salarie `cle` en `m`, un mois de l'annee avant `mois`.
    pub(crate) fn intermittentes(&self, mois: Mois, cle: &IdSalarie, m: Mois) -> R<&Vec<Paie>> {
        self.lue(&self.intermittentes, mois, cle, m)
    }

    /// Les imprevus du salarie `cle`.
    pub(crate) fn imprevus(&self, cle: &IdSalarie) -> R<Vec<Imprevu>> {
        if cle != &self.salarie {
            return Err(defaut(cle, &self.salarie));
        }
        Ok(self.imprevus.valeur()?.clone())
    }

    /// La lecture de `m` : les lectures de l'annee valent pour le salarie et le mois de la porte, et pour les mois
    /// d'avant le sien.
    fn lue<'a, T>(&self, de: &'a [(Mois, Lecture<T>)], mois: Mois, cle: &IdSalarie, m: Mois) -> R<&'a T> {
        let lecture = de.iter().find(|(x, _)| *x == m).filter(|_| mois == self.mois && cle == &self.salarie);
        match lecture {
            Some((_, l)) => l.valeur(),
            None => Err(defaut(&format!("{} en {}, pour {}", cle, mois, m), &format!("{} en {}", self.salarie, self.mois))),
        }
    }
}

/// Une paie qui lit les variables d'une autre (`lue`) : un defaut du logiciel.
fn defaut(lue: &dyn std::fmt::Display, porte: &dyn std::fmt::Display) -> socle::echec::Echec {
    socle::echec::erreur(
        socle::echec::Classe::DefautDuLogiciel,
        format!("Défaut du logiciel : la paie de {} lit les variables de {}.", lue, porte),
    )
}
