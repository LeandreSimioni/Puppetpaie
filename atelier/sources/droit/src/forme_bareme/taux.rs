use super::{datee, LECTURE};
use crate::source::{regle, Fondement};
use serde::de::Error;
use crate::grammaire::{calculs, Cotisation, CotisationReduite, Qui};
use serde::{Deserialize, Deserializer};
use socle::echec::R;
use socle::grandeurs::lu::court;
use socle::grandeurs::{courte, Montant, Taux};
use socle::valeur_de_texte::{TauxDUneCase, ValeurDeTexte};
use std::collections::BTreeMap;

crate::cle_opaque! {
    pub struct NomDeTaux, "nom d'un taux";
}

impl socle::valeur_de_texte::Designation for TauxDeCotisation {}

regle! {
    pub struct TauxDit {
        pub taux: TauxDUneCase,
    }
}

/// UN TAUX QUE LE BAREME NOMME, et le texte qui le dit.
#[derive(Debug, Clone)]
pub struct TauxNomme {
    pub taux: Taux,
    pub source: Fondement,
}

#[derive(Debug, Clone)]
pub struct TauxNommes(std::sync::Arc<TableDesTaux>);

pub(super) type TableDesTaux = BTreeMap<NomDeTaux, Option<TauxNomme>>;

impl TauxNommes {
    pub fn du_nom(&self, nom: &NomDeTaux) -> Option<Taux> {
        self.0.get(nom)?.as_ref().map(|t| t.taux)
    }
}

impl socle::valeur_de_texte::Regle for TauxNommes {}

impl<'de> Deserialize<'de> for TauxNommes {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<TauxNommes, D::Error> {
        let jour = datee::jour_lu::<D::Error>()?;
        let ecrits = BTreeMap::<NomDeTaux, TauxEcrit>::deserialize(d)?;
        let mut table = TableDesTaux::new();
        let mut d_un_artiste = Vec::new();
        for (nom, ecrit) in ecrits {
            let taux = match ecrit {
                TauxEcrit::DUnTexte(t) => t.map(|t| TauxNomme { taux: t.taux.taux(), source: t.source }),
                TauxEcrit::DUneCotisation(c) => Some(c.lu(jour).map_err(|e| D::Error::custom(e.phrase))?),
                TauxEcrit::DUneContribution(c) => Some(c.lue().map_err(|e| D::Error::custom(e.phrase))?),
                TauxEcrit::DUnArtiste(plein) => {
                    d_un_artiste.push((nom, plein));
                    continue;
                }
            };
            table.insert(nom, taux);
        }
        for (nom, plein) in d_un_artiste {
            let taux = match table.get(&plein) {
                Some(Some(t)) => Some(t.au_tarif_d_un_artiste().map_err(|e| D::Error::custom(e.phrase))?),
                Some(None) => None,
                None => return Err(D::Error::custom(format!("la table des taux n'a pas de taux « {} »", plein))),
            };
            table.insert(nom, taux);
        }
        let table = std::sync::Arc::new(table);
        LECTURE.with(|l| {
            if let Some(l) = l.borrow_mut().as_mut() {
                l.taux = Some(table.clone());
            }
        });
        Ok(TauxNommes(table))
    }
}

impl TauxNomme {
    fn au_tarif_d_un_artiste(&self) -> R<TauxNomme> {
        let (taux, tarif) = crate::regles::regles()?.au_tarif_d_un_artiste(self.taux)?;
        let source = Fondement::reunis(vec![&self.source, &tarif]).ok_or_else(|| socle::fichiers::absent("le texte d'un taux"))?;
        Ok(TauxNomme { taux, source })
    }
}

/// UN TAUX TEL QUE LE BAREME L'ECRIT : le nombre d'un texte, la part d'une cotisation que la grammaire lit, ou le tarif
/// d'un artiste d'un autre taux.
enum TauxEcrit {
    DUnTexte(Option<TauxDit>),
    DUneCotisation(PartDUneCotisation),
    DUneContribution(ContributionNommee),
    DUnArtiste(NomDeTaux),
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum CotisationNommee {
    AssuranceMaladie,
    AssuranceVieillesse,
    AllocationsFamiliales,
    SolidaritePourLAutonomie,
    FnalDeMoinsDeCinquanteSalaries,
    FnalDesAutresEmployeurs,
}

/// Une contribution que son texte dit d'un seul taux.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ContributionNommee {
    Csg,
    CsgDeductible,
    CsgNonDeductible,
    Crds,
    DialogueSocial,
}

impl ContributionNommee {
    fn lue(self) -> R<TauxNomme> {
        let c = calculs()?;
        let nomme = |t: &crate::grammaire::TauxLu| TauxNomme { taux: t.taux, source: t.source.clone() };
        let (csg, deductible) = (&c.contribution_sociale_generalisee, &c.part_deductible_de_la_csg);
        Ok(match self {
            ContributionNommee::Csg => nomme(csg),
            ContributionNommee::CsgDeductible => nomme(deductible),
            ContributionNommee::CsgNonDeductible => TauxNomme {
                taux: csg.taux - deductible.taux,
                source: Fondement::reunis(vec![&csg.source, &deductible.source]).ok_or_else(|| socle::fichiers::absent("le texte d'un taux"))?,
            },
            ContributionNommee::Crds => nomme(&c.remboursement_de_la_dette_sociale),
            ContributionNommee::DialogueSocial => nomme(&c.dialogue_social),
        })
    }
}

/// Le taux plein ; reduit des points que dit un texte ; ou ces points seuls.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Retenu {
    #[default]
    Plein,
    Reduit,
    Points,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TauxDesigne {
    contribution: Option<ContributionNommee>,
    cotisation: Option<CotisationNommee>,
    qui: Option<Qui>,
    #[serde(default)]
    sous_le_plafond: bool,
    #[serde(default)]
    retenu: Retenu,
    tarif_d_un_artiste: Option<NomDeTaux>,
}

struct PartDUneCotisation {
    cotisation: CotisationNommee,
    qui: Qui,
    sous_le_plafond: bool,
    retenu: Retenu,
}

impl PartDUneCotisation {
    fn lu(&self, jour: socle::date::Jour) -> R<TauxNomme> {
        let c = calculs()?;
        let (pleine, reduite): (&Cotisation, Option<&CotisationReduite>) = match self.cotisation {
            CotisationNommee::AssuranceMaladie => (&c.assurance_maladie.pleine, Some(&c.assurance_maladie)),
            CotisationNommee::AssuranceVieillesse => (&c.assurance_vieillesse, None),
            CotisationNommee::AllocationsFamiliales => (&c.allocations_familiales.pleine, Some(&c.allocations_familiales)),
            CotisationNommee::SolidaritePourLAutonomie => (&c.solidarite_pour_l_autonomie, None),
            CotisationNommee::FnalDeMoinsDeCinquanteSalaries => (&c.fnal_de_moins_de_cinquante_salaries, None),
            CotisationNommee::FnalDesAutresEmployeurs => (&c.fnal_des_autres_employeurs, None),
        };
        let absent = || socle::fichiers::absent("le taux d'une cotisation");
        let (taux, source) = pleine.taux(jour, self.qui, self.sous_le_plafond).ok_or_else(absent)?;
        let points = || reduite.map(|r| &r.points).ok_or_else(absent);
        Ok(match self.retenu {
            Retenu::Plein => TauxNomme { taux, source },
            Retenu::Points => TauxNomme { taux: points()?.taux, source: points()?.source.clone() },
            Retenu::Reduit => TauxNomme { taux: taux - points()?.taux, source: Fondement::reunis(vec![&source, &points()?.source]).ok_or_else(absent)? },
        })
    }
}

impl<'de> Deserialize<'de> for TauxEcrit {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<TauxEcrit, D::Error> {
        struct Lecteur;
        impl<'de> serde::de::Visitor<'de> for Lecteur {
            type Value = TauxEcrit;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("les valeurs datées d'un taux, ou le taux d'une cotisation que la grammaire lit")
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, seq: A) -> Result<TauxEcrit, A::Error> {
                datee::regle_annoncee_facultative(serde::de::value::SeqAccessDeserializer::new(seq)).map(TauxEcrit::DUnTexte)
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<TauxEcrit, A::Error> {
                let t = TauxDesigne::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
                match (t.cotisation, t.qui, t.contribution, t.tarif_d_un_artiste) {
                    (Some(cotisation), Some(qui), None, None) => Ok(TauxEcrit::DUneCotisation(PartDUneCotisation { cotisation, qui, sous_le_plafond: t.sous_le_plafond, retenu: t.retenu })),
                    (None, None, Some(c), None) => Ok(TauxEcrit::DUneContribution(c)),
                    (None, None, None, Some(plein)) => Ok(TauxEcrit::DUnArtiste(plein)),
                    _ => Err(A::Error::custom("un taux est celui d'une cotisation et de qui la paie, ou le tarif d'un artiste")),
                }
            }
        }
        d.deserialize_any(Lecteur)
    }
}

fn nomme<E: Error>(nom: &NomDeTaux) -> Result<TauxNomme, E> {
    dans_la_table(nom)?.ok_or_else(|| E::custom(format!("le taux « {} » n'a pas de valeur ce jour-là", nom)))
}

fn dans_la_table<E: Error>(nom: &NomDeTaux) -> Result<Option<TauxNomme>, E> {
    LECTURE.with(|l| {
        let l = l.borrow();
        let table = l.as_ref().and_then(|l| l.taux.as_ref()).ok_or_else(|| E::custom("la table des taux se lit avant les lignes qui la nomment"))?;
        match table.get(nom) {
            Some(t) => Ok(t.clone()),
            None => Err(E::custom(format!("la table des taux n'a pas de taux « {} »", nom))),
        }
    })
}

pub(super) fn en_vigueur<E: Error>(nom: &NomDeTaux) -> Result<bool, E> {
    dans_la_table(nom).map(|t| t.is_some())
}

pub(super) fn bareme_livre() -> bool {
    LECTURE.with(|l| l.borrow().is_some())
}

#[derive(Debug, Clone)]
pub struct TauxDeCotisation {
    parts: Vec<PartDuTaux>,
}

#[derive(Debug, Clone)]
struct PartDuTaux {
    taux: Taux,
    dit_par: Option<Fondement>,
}

impl PartialEq for TauxDeCotisation {
    fn eq(&self, autre: &TauxDeCotisation) -> bool {
        self.parts().eq(autre.parts())
    }
}

impl ValeurDeTexte for TauxDeCotisation {
    fn lue<'de, D: Deserializer<'de>>(d: D) -> Result<TauxDeCotisation, D::Error> {
        <TauxDeCotisation as Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.taux().se_lit_dans(texte)
    }
}

impl TauxDeCotisation {
    pub fn de(taux: Taux, dit_par: Option<Fondement>) -> TauxDeCotisation {
        TauxDeCotisation { parts: vec![PartDuTaux { taux: courte(taux), dit_par }] }
    }

    pub fn taux(&self) -> Taux {
        courte(self.parts().sum())
    }

    pub fn parts(&self) -> impl Iterator<Item = Taux> + '_ {
        self.parts.iter().map(|p| p.taux)
    }

    pub fn dit_par(&self) -> Option<Fondement> {
        let textes: Option<Vec<&Fondement>> = self.parts.iter().map(|p| p.dit_par.as_ref()).collect();
        Fondement::reunis(textes?)
    }

    pub fn montant(&self, assiette: Montant) -> Montant {
        self.parts().map(|t| assiette.fois_taux(t).au_centime()).sum()
    }

    pub fn plus(&self, autre: &TauxDeCotisation) -> TauxDeCotisation {
        let mut somme = self.clone();
        if let Some(derniere) = somme.parts.last_mut() {
            derniere.taux = courte(derniere.taux + autre.taux());
            derniere.dit_par = match (&derniere.dit_par, autre.dit_par()) {
                (Some(a), Some(b)) => Fondement::reunis(vec![a, &b]),
                _ => None,
            };
        }
        somme
    }

    pub fn sans(&self, taux: Taux) -> TauxDeCotisation {
        let mut reste = self.clone();
        if let Some(derniere) = reste.parts.last_mut() {
            derniere.taux = courte(derniere.taux - taux);
        }
        reste
    }

    pub fn et(&self, autre: &TauxDeCotisation) -> TauxDeCotisation {
        TauxDeCotisation { parts: self.parts.iter().chain(&autre.parts).cloned().collect() }
    }

    pub fn la_premiere(&self) -> TauxDeCotisation {
        TauxDeCotisation { parts: self.parts.iter().take(1).cloned().collect() }
    }

    pub fn recompose(&self, principale: Taux, accessoire: Taux) -> TauxDeCotisation {
        let dit_par = self.dit_par();
        match self.parts.len() {
            1 => TauxDeCotisation::de(principale + accessoire, dit_par),
            _ => TauxDeCotisation::de(principale, dit_par.clone()).et(&TauxDeCotisation::de(accessoire, dit_par)),
        }
    }

    pub(crate) fn pose_sur(&self, dessous: Option<&TauxDeCotisation>) -> TauxDeCotisation {
        match dessous {
            Some(d) if self.parts.len() == 1 && self.parts.iter().all(|p| p.dit_par.is_none()) && self.taux() == d.taux() => d.clone(),
            _ => self.clone(),
        }
    }

    pub(crate) fn somme<'a>(mut taux: impl Iterator<Item = &'a TauxDeCotisation>) -> Option<TauxDeCotisation> {
        let premier = taux.next()?;
        Some(taux.fold(TauxDeCotisation::de(premier.taux(), premier.dit_par()), |somme, t| somme.plus(t)))
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Noms {
    Un(NomDeTaux),
    Somme(Vec<NomDeTaux>),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Ecrit {
    DUnSeulTenant(Noms),
    ChacunAuCentime(ChacunAuCentime),
    TarifDUnArtiste(TarifDUnArtiste),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChacunAuCentime {
    chacun_au_centime: Vec<Noms>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TarifDUnArtiste {
    tarif_d_un_artiste: NomDeTaux,
}

fn au_tarif_d_un_artiste<E: Error>(nom: &NomDeTaux) -> Result<TauxDeCotisation, E> {
    let t = nomme::<E>(nom)?.au_tarif_d_un_artiste().map_err(|e| E::custom(e.phrase))?;
    Ok(TauxDeCotisation::de(t.taux, Some(t.source)))
}

impl<'de> Deserialize<'de> for TauxDeCotisation {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<TauxDeCotisation, D::Error> {
        if !bareme_livre() {
            return court::Lue::<Taux>::deserialize(d).map(|t| TauxDeCotisation::de(t.0, None));
        }
        let (parts, minimum) = match Ecrit::deserialize(d)? {
            Ecrit::DUnSeulTenant(noms) => (vec![noms], 1),
            Ecrit::ChacunAuCentime(c) => (c.chacun_au_centime, 2),
            Ecrit::TarifDUnArtiste(t) => return au_tarif_d_un_artiste(&t.tarif_d_un_artiste),
        };
        if parts.len() < minimum {
            return Err(D::Error::custom("des taux arrondis chacun au centime sont au moins deux"));
        }
        let parts = parts.iter().map(|noms| {
            let noms = match noms {
                Noms::Un(nom) => std::slice::from_ref(nom),
                Noms::Somme(noms) if noms.len() > 1 => noms.as_slice(),
                Noms::Somme(_) => return Err(D::Error::custom("une somme de taux en nomme au moins deux")),
            };
            let dits = noms.iter().map(nomme).collect::<Result<Vec<TauxNomme>, D::Error>>()?;
            Ok(PartDuTaux { taux: courte(dits.iter().map(|t| t.taux).sum()), dit_par: Fondement::reunis(dits.iter().map(|t| &t.source).collect()) })
        });
        Ok(TauxDeCotisation { parts: parts.collect::<Result<_, D::Error>>()? })
    }
}

pub(crate) struct ComposantsDUneCompagnie(Vec<Taux>);

impl<'de> Deserialize<'de> for ComposantsDUneCompagnie {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<ComposantsDUneCompagnie, D::Error> {
        if bareme_livre() {
            return Err(D::Error::custom("le barème livré nomme ses taux, il n'écrit pas de composants"));
        }
        Vec::<court::Lue<Taux>>::deserialize(d).map(|l| ComposantsDUneCompagnie(l.into_iter().map(|t| t.0).collect()))
    }
}

pub(crate) fn d_une_couche(taux: Option<TauxDeCotisation>, composants: Option<ComposantsDUneCompagnie>, source: Option<&Fondement>) -> Option<TauxDeCotisation> {
    if bareme_livre() {
        return taux;
    }
    let taux: Vec<Taux> = match composants.filter(|c| !c.0.is_empty()) {
        Some(c) => c.0,
        None => taux?.parts().collect(),
    };
    Some(TauxDeCotisation { parts: taux.into_iter().map(|taux| PartDuTaux { taux, dit_par: source.cloned() }).collect() })
}

pub(crate) fn hors_des_taux(source: Option<Fondement>, un_taux: bool) -> Option<Fondement> {
    source.filter(|_| bareme_livre() || !un_taux)
}
