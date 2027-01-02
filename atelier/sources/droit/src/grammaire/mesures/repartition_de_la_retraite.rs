//! LA RETRAITE COMPLEMENTAIRE EN TRANCHE 1 : ce que l'employeur et le salarie en paient, convention par convention.

use super::notion;
use crate::fiche::{Idcc, Statut};
use crate::grammaire::{Cas, Lecteur, Lu, MotCalcule, Pour, Qui, Regle};
use crate::mots::{NomDeCotisation, NomDeTableau};
use crate::source::{Fondement, Source};
use socle::arrondi::{Arrondi, Unite, Vers};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::Taux;
use socle::mois::Annee;
use socle::valeur_de_texte::FractionDeTexte;
use std::collections::BTreeMap;

const RETRAITE: NomDeCotisation = NomDeCotisation::du_moteur("retraite_complementaire");
const PERMANENTS: NomDeTableau = NomDeTableau::du_moteur("permanents");
const TECHNICIENS: NomDeTableau = NomDeTableau::du_moteur("techniciens_non_cadres");

/// POUR QUI UNE BRANCHE REPARTIT LA COTISATION.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColonneDeRepartition {
    Permanent,
    Intermittent(Statut),
}

impl std::fmt::Display for ColonneDeRepartition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ColonneDeRepartition::Permanent => f.write_str("permanent"),
            ColonneDeRepartition::Intermittent(s) => f.write_str(s.as_str()),
        }
    }
}

/// LA PART DU SALARIE, pour chacun.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PartsDuSalarie {
    permanent: FractionDeTexte,
    technicien: FractionDeTexte,
    artiste: FractionDeTexte,
}

impl PartsDuSalarie {
    fn de(&self, colonne: ColonneDeRepartition) -> FractionDeTexte {
        match colonne {
            ColonneDeRepartition::Permanent => self.permanent,
            ColonneDeRepartition::Intermittent(Statut::Technicien) => self.technicien,
            ColonneDeRepartition::Intermittent(Statut::Artiste) => self.artiste,
        }
    }
}

/// CE QUE VAUT LA REPARTITION DANS TOUTES LES BRANCHES, quand le premier salarie est venu avant cette annee.
#[derive(Debug, Clone, Copy, PartialEq)]
struct DAvant {
    annee: Annee,
    salarie: FractionDeTexte,
}

#[derive(Debug, Clone)]
pub struct RepartitionDeLaRetraite {
    d_avant: DAvant,
    branches: BTreeMap<Idcc, PartsDuSalarie>,
    arrondi: Arrondi,
}

impl RepartitionDeLaRetraite {
    /// La part du salarie ; `None` : le tableau n'a pas cette convention.
    pub fn du_salarie(&self, premiere_embauche: Option<&Jour>, idcc: Option<&Idcc>, colonne: ColonneDeRepartition) -> Option<FractionDeTexte> {
        match premiere_embauche.is_some_and(|j| *j < self.d_avant.annee.premier_jour()) {
            true => Some(self.d_avant.salarie),
            false => Some(self.branches.get(idcc?)?.de(colonne)),
        }
    }

    pub fn toutes(&self) -> impl Iterator<Item = FractionDeTexte> + '_ {
        std::iter::once(self.d_avant.salarie).chain(self.branches.values().flat_map(|b| [b.permanent, b.technicien, b.artiste]))
    }

    /// (la part patronale, la part salariale) de ce taux.
    pub fn parts(&self, total: Taux, du_salarie: FractionDeTexte) -> (Taux, Taux) {
        let salarie = self.arrondi.de(du_salarie.de(total));
        (total - salarie, salarie)
    }
}

/// La part du salarie (« 60/40 » ; « 2/3 – 1/3 »), la seconde.
fn seconde_part(lus: &[Lu]) -> Option<FractionDeTexte> {
    match lus {
        [Lu::Fraction(toutes)] => toutes.les_deux_parts().map(|(_, salarie)| salarie),
        [Lu::Fraction(employeur), Lu::Fraction(salarie)] => employeur.font_un_tout(*salarie).then_some(*salarie),
        _ => None,
    }
}

impl Lecteur<'_> {
    /// « Répartition part patronale / part salariale […] Si premier salarié avant 1999 : répartition 50/50 […] | 2/3 – 1/3 ».
    fn une_colonne<'l>(&self, s: &Source, lus: &'l [Lu], pour: &[Lu]) -> R<(DAvant, FractionDeTexte, &'l [Lu])> {
        let faute = || self.faute(s, "une de ses colonnes ne dit pas une répartition");
        let (repartition, divise) = (notion("repartition"), Lu::Regle(Regle::Divise));
        let [r, Lu::Qui(Qui::Employeur), d, Lu::Qui(Qui::Salarie), Lu::Jour(a_compter_du), Lu::Regle(Regle::Si), premier, Lu::Qui(Qui::Salarie), avant, Lu::Annee(annee), r2, sinon @ Lu::Fraction(_), suite @ ..] = lus else { return Err(faute()) };
        if *r != repartition || *r2 != repartition || *d != divise || *premier != notion("premier") || *avant != notion("avant") || *a_compter_du != annee.premier_jour() {
            return Err(faute());
        }
        let salarie = seconde_part(std::slice::from_ref(sinon)).ok_or_else(faute)?;
        let suite = suite.strip_prefix(pour).ok_or_else(faute)?;
        let (dites, suite) = suite.split_at(suite.iter().take_while(|l| matches!(l, Lu::Fraction(_))).count());
        Ok((DAvant { annee: *annee, salarie }, seconde_part(dites).ok_or_else(faute)?, suite))
    }

    fn une_branche(&self, s: &Source, idcc: &Idcc) -> R<(DAvant, PartsDuSalarie)> {
        let faute = || self.faute(s, "elle n'est pas la ligne de cette convention");
        let lus = self.lire(s)?;
        let [nom, Lu::Nombre(n), suite @ ..] = &lus[..] else { return Err(faute()) };
        if *nom != notion("idcc") || socle::texte::virgule(*n) != idcc.as_ref() {
            return Err(faute());
        }
        let intermittent = |cas| [Lu::Cas(cas, true), Lu::Pour(Pour::Intermittent)];
        let (d_avant, permanent, suite) = self.une_colonne(s, suite, &[Lu::Cas(Cas::Permanent, true)])?;
        let (d_un_technicien, technicien, suite) = self.une_colonne(s, suite, &intermittent(Cas::Technicien))?;
        let (d_un_artiste, artiste, suite) = self.une_colonne(s, suite, &intermittent(Cas::Artiste))?;
        match suite.is_empty() && d_avant == d_un_technicien && d_avant == d_un_artiste {
            true => Ok((d_avant, PartsDuSalarie { permanent, technicien, artiste })),
            false => Err(faute()),
        }
    }

    /// Ce que les tableaux de la retraite ecrivent de la part du salarie, et ce qu'elle vaut avant d'etre arrondie.
    fn parts_arrondies(&self, tableau: &NomDeTableau, connues: &[FractionDeTexte]) -> R<(Source, Vec<(Taux, Taux)>)> {
        let manque = || socle::fichiers::absent("la retraite complémentaire d'un tableau");
        let textes = self.mots.tableaux_de_la_retraite.get(tableau).ok_or_else(manque)?;
        let mut exemples = Vec::new();
        for s in textes.sources() {
            let lignes = self.lignes_du_tableau(s)?;
            let sur = self.tranche(&MotCalcule::Tranche1, None).ok_or_else(manque)?;
            let de = |qui| lignes.iter().find(|(nom, p)| *nom == RETRAITE && p.sur == crate::grammaire::AssietteLue::Une(sur) && p.qui == Some(qui)).map(|(_, p)| p.taux).ok_or_else(manque);
            let (employeur, salarie) = (de(Qui::Employeur)?, de(Qui::Salarie)?);
            let mut exacts: Vec<Taux> = connues.iter().map(|f| f.de(employeur + salarie)).filter(|t| [Vers::LeBas, Vers::LeHaut].iter().any(|v| Arrondi::a(Unite::Centieme, *v).de(*t) == salarie)).collect();
            exacts.dedup();
            let [exact] = exacts[..] else { return Err(self.faute(s, "aucune répartition, ou plus d'une, n'y donne la part du salarié")) };
            exemples.push((exact, salarie));
        }
        Ok(((*textes.sources().first().ok_or_else(manque)?).clone(), exemples))
    }

    pub(super) fn repartition_de_la_retraite(&self, t: &BTreeMap<Idcc, Fondement>, formules: &mut Vec<String>) -> R<RepartitionDeLaRetraite> {
        let mut d_avant: Option<DAvant> = None;
        let mut branches = BTreeMap::new();
        for (idcc, textes) in t {
            let [s] = self.sources_de::<1>(textes)?;
            let (avant, parts) = self.une_branche(s, idcc)?;
            if d_avant.replace(avant).is_some_and(|a| a != avant) {
                return Err(self.faute(s, "elle ne dit pas la même chose d'avant que les autres branches"));
            }
            let dite = |p: FractionDeTexte| p.to_string();
            formules.push(format!("[part du salarié dans la retraite en tranche 1, convention {}] = {} (permanent), {} (technicien), {} (artiste)", idcc.as_ref(), dite(parts.permanent), dite(parts.technicien), dite(parts.artiste)));
            branches.insert(idcc.clone(), parts);
        }
        let d_avant = d_avant.ok_or_else(|| socle::fichiers::absent("la répartition de la retraite d'une convention"))?;
        let d_une_colonne = |de: fn(&PartsDuSalarie) -> FractionDeTexte| branches.values().map(de).collect::<Vec<_>>();
        let (s, mut exemples) = self.parts_arrondies(&PERMANENTS, &d_une_colonne(|b| b.permanent))?;
        exemples.extend(self.parts_arrondies(&TECHNICIENS, &d_une_colonne(|b| b.technicien))?.1);
        let arrondi = self.arrondi_montre(&s, Unite::Centieme, &exemples)?;
        formules.push(format!("[la même, premier salarié avant {}] = {} ; arrondie {}", d_avant.annee, d_avant.salarie, arrondi));
        Ok(RepartitionDeLaRetraite { d_avant, branches, arrondi })
    }
}
