//! LA COMPLEMENTAIRE SANTE DES PERMANENTS DE LA 3090 : ce que coute chaque niveau de garantie, en part du plafond du mois.

use super::notion;
use super::valeurs_datees::{ValeurDatee, ValeursDatees};
use crate::fiche::AnnexeConvention;
use crate::forme_bareme::NiveauDeGarantie;
use crate::grammaire::{Cas, Lecteur, Lu, MotDeLaPaie};
use crate::mots::TextesDUnNiveauDeSante;
use crate::source::{Fondement, Source};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Coefficient, Taux};
use std::collections::BTreeMap;

const PLAFOND: Lu = Lu::Mot(MotDeLaPaie::Plafond);

/// LA CLAUSE DE LA CONVENTION que suit un niveau : le socle, ou les garanties d'une annexe.
#[derive(Debug, Clone)]
pub struct ClauseDeSante {
    pub annexe: Option<AnnexeConvention>,
    pub taux: ValeursDatees<Taux>,
}

/// CE QUE COUTE UN NIVEAU : pour l'assure, son conjoint et chacun de ses enfants.
#[derive(Debug, Clone)]
pub struct TarifsDeSante {
    pub assure: ValeursDatees<Taux>,
    pub conjoint: ValeursDatees<Taux>,
    pub enfant: ValeursDatees<Taux>,
    clause: Option<ClauseDeSante>,
}

#[derive(Debug, Clone)]
pub struct SanteDesPermanents(BTreeMap<NiveauDeGarantie, TarifsDeSante>);

impl SanteDesPermanents {
    pub fn du(&self, niveau: &NiveauDeGarantie) -> Option<&TarifsDeSante> {
        self.0.get(niveau)
    }

    pub fn niveaux(&self) -> impl Iterator<Item = (&NiveauDeGarantie, &TarifsDeSante)> {
        self.0.iter()
    }

    /// Le minimum de la convention : la clause de l'annexe, ou le socle.
    pub fn minimum(&self, annexe: Option<&AnnexeConvention>) -> Option<&ClauseDeSante> {
        let clauses = || self.0.values().filter_map(|t| t.clause.as_ref());
        let de_l_annexe = annexe.and_then(|a| clauses().find(|c| c.annexe.as_ref() == Some(a)));
        de_l_annexe.or_else(|| clauses().find(|c| c.annexe.is_none()))
    }

    /// Les jours ou l'une de ces cotisations commence.
    pub(crate) fn jours(&self) -> impl Iterator<Item = Jour> + '_ {
        self.0.values().flat_map(|t| [&t.assure, &t.conjoint, &t.enfant]).flat_map(ValeursDatees::jours)
    }

    /// Ce qui change apres ce jour : quand, et la phrase qui le dit.
    pub(crate) fn annonces(&self, jour: &Jour) -> Vec<(Jour, String)> {
        let mut annonces = Vec::new();
        for (niveau, tarifs) in &self.0 {
            for (qui, taux) in [("assuré", &tarifs.assure), ("conjoint", &tarifs.conjoint), ("enfant", &tarifs.enfant)] {
                for deux in taux.toutes().windows(2).filter(|d| d[1].a_compter_du > *jour && d[0].valeur != d[1].valeur) {
                    let nom = format!("la complémentaire santé de la convention 3090 (niveau {}, {}), en part du plafond mensuel de la Sécurité sociale,", niveau, qui);
                    annonces.push((deux[1].a_compter_du, crate::forme_bareme::passe_de(&nom, deux[0].valeur, deux[1].valeur)));
                }
            }
        }
        annonces
    }
}

impl Lecteur<'_> {
    /// Un taux que l'organisme ecrit avec des zeros de trop (« 1.4400 »).
    pub(super) fn au_centieme(&self, s: &Source, taux: Taux) -> R<Taux> {
        let t = taux.a_deux_decimales();
        if t == taux { Ok(t) } else { Err(self.faute(s, "ce taux a plus de deux décimales")) }
    }

    /// « PERMANENT SVP SANTE NIV1 (ADU/ENF) […] CONJOINT PSS […] 1.4400 » : le niveau, le jour et le taux de cette personne.
    fn cotisation_de_la_fiche(&self, s: &Source, personne: &'static str) -> R<(Lu, ValeurDatee<Taux>)> {
        let faute = || self.faute(s, "elle n'est pas la cotisation de cette personne");
        let lus: Vec<Lu> = self.lire(s)?.into_iter().filter(|l| !matches!(l, Lu::JusquAu(_))).collect();
        let [Lu::Cas(Cas::Permanent, true), svp, sante, niveau, groupe, regime, Lu::Jour(jour), qui, plafond, Lu::Nombre(_), Lu::Taux(taux), Lu::Nombre(fois), assiette] = &lus[..] else { return Err(faute()) };
        let du_groupe = if personne == "isole" { "isole" } else { "adultes_et_enfants" };
        let attendus = [(svp, notion("spectacle_vivant")), (sante, notion("sante")), (groupe, notion(du_groupe)), (regime, notion("regime_general")), (qui, notion(personne)), (plafond, PLAFOND), (assiette, PLAFOND)];
        if attendus.iter().any(|(lu, attendu)| *lu != attendu) || *fois != Coefficient::UN {
            return Err(faute());
        }
        Ok((niveau.clone(), ValeurDatee { a_compter_du: *jour, valeur: self.au_centieme(s, *taux)?, source: Fondement::de(vec![s.clone()].into()) }))
    }

    /// Les cotisations successives d'une personne, et le niveau que toutes nomment.
    fn cotisations_de_la_fiche(&self, t: &Fondement, personne: &'static str) -> R<(Lu, Vec<ValeurDatee<Taux>>)> {
        let mut niveau = None;
        let mut valeurs = Vec::new();
        for s in t.sources() {
            let (le_sien, valeur) = self.cotisation_de_la_fiche(s, personne)?;
            if niveau.replace(le_sien.clone()).is_some_and(|n| n != le_sien) {
                return Err(self.faute(s, "elle est d'un autre niveau"));
            }
            valeurs.push(valeur);
        }
        Ok((niveau.ok_or_else(|| socle::fichiers::absent("la cotisation d'un niveau de santé"))?, valeurs))
    }

    /// « Pour le socle la cotisation globale […] s'élève à : – 1,29 % du PMSS au 1er janvier 2025 ; … ».
    fn clause_de_sante(&self, t: &Fondement, niveau: &Lu) -> R<Vec<ValeurDatee<Taux>>> {
        let [s] = t.sources()[..] else { return Err(socle::fichiers::absent("la clause de la complémentaire santé")) };
        let lus = self.lire(s)?;
        let suite = lus.strip_prefix(&[niveau.clone(), notion("frais_de_sante")][..]).filter(|s| !s.is_empty()).ok_or_else(|| self.faute(s, "elle n'est pas la clause de ce niveau"))?;
        let une = |x: &[Lu]| match x {
            [Lu::Taux(taux), plafond, Lu::Jour(jour)] if *plafond == PLAFOND => Ok(ValeurDatee { a_compter_du: *jour, valeur: self.au_centieme(s, *taux)?, source: t.clone() }),
            _ => Err(self.faute(s, "elle ne dit pas un taux du plafond et son jour")),
        };
        suite.chunks(3).map(une).collect()
    }

    fn niveau_de_sante(&self, t: &TextesDUnNiveauDeSante) -> R<TarifsDeSante> {
        let (niveau, mut assure) = self.cotisations_de_la_fiche(&t.assure, "isole")?;
        let d_une_autre_personne = |t: &Fondement, personne: &'static str| {
            let (le_sien, valeurs) = self.cotisations_de_la_fiche(t, personne)?;
            match le_sien == niveau {
                true => self.suite(valeurs),
                false => Err(socle::fichiers::absent("la cotisation de chaque personne d'un même niveau")),
            }
        };
        let (conjoint, enfant) = (d_une_autre_personne(&t.conjoint, "conjoint")?, d_une_autre_personne(&t.enfant, "enfant")?);
        let clause = match &t.de_la_convention {
            None => None,
            Some(textes) => {
                let dites = self.clause_de_sante(textes, &niveau)?;
                for dite in &dites {
                    match assure.iter_mut().find(|v| v.a_compter_du == dite.a_compter_du) {
                        Some(v) if v.valeur == dite.valeur => v.source = Fondement::reunis(vec![&dite.source, &v.source]).ok_or_else(|| socle::fichiers::absent("les textes d'une cotisation"))?,
                        Some(_) => return Err(socle::fichiers::absent("un même taux de santé dans la convention et chez l'organisme")),
                        None => assure.push(dite.clone()),
                    }
                }
                assure.sort_by_key(|v| v.a_compter_du);
                let annexe = match &niveau {
                    n if *n == notion("garanties_du_socle") => None,
                    n if *n == notion("garanties_de_l_annexe_2") => Some(AnnexeConvention::A2),
                    _ => return Err(socle::fichiers::absent("la garantie de la convention que ce niveau suit")),
                };
                Some(ClauseDeSante { annexe, taux: self.suite(dites)? })
            }
        };
        Ok(TarifsDeSante { assure: self.suite(assure)?, conjoint, enfant, clause })
    }

    pub(super) fn sante_des_permanents(&self, t: &BTreeMap<NiveauDeGarantie, TextesDUnNiveauDeSante>, formules: &mut Vec<String>) -> R<SanteDesPermanents> {
        let mut niveaux = BTreeMap::new();
        for (cle, textes) in t {
            let tarifs = self.niveau_de_sante(textes)?;
            for (qui, taux) in [("assuré", &tarifs.assure), ("conjoint", &tarifs.conjoint), ("enfant", &tarifs.enfant)] {
                let dits = taux.toutes().iter().map(|v| format!("{} % dès le {}", socle::texte::virgule(v.valeur), v.a_compter_du.jj_mm_aaaa())).collect::<Vec<_>>();
                formules.push(format!("[complémentaire santé, niveau {}, {}] = {} du plafond du mois", cle, qui, dits.join(", ")));
            }
            niveaux.insert(cle.clone(), tarifs);
        }
        Ok(SanteDesPermanents(niveaux))
    }
}
