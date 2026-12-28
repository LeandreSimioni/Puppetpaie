//! LES TAUX DU BAREME, CHACUN ECRIT UNE FOIS. Le bareme livre ouvre par la table de ses taux (`taux`) : un nom, et ses
//! valeurs datees, chacune avec le texte qui la dit (`TauxDit`). Une ligne du bulletin, une cotisation de la DSN, une couche
//! ne les reecrivent pas : elles les nomment (`TauxDeCotisation`). La surcouche d'une compagnie, qui n'a pas de table, ecrit ses
//! nombres.

use super::{datee, LECTURE};
use crate::source::{regle, Fondement};
use serde::de::Error;
use serde::{Deserialize, Deserializer};
use socle::grandeurs::lu::court;
use socle::grandeurs::{courte, Montant, Taux};
use socle::valeur_de_texte::{TauxDUneCase, ValeurDeTexte};
use std::collections::BTreeMap;

crate::cle_opaque! {
    /// LE NOM D'UN TAUX DU BAREME LIVRE (`vieillesse_plafonnee_pat`), la cle de sa table `taux`.
    pub struct NomDeTaux, "nom d'un taux";
}

/// Une ligne nomme son taux : elle ne l'ecrit pas.
impl socle::valeur_de_texte::Designation for TauxDeCotisation {}

regle! {
    /// UN TAUX DU BAREME, tel que son texte le dit.
    pub struct TauxDit {
        pub taux: TauxDUneCase,
    }
}

/// LA TABLE DES TAUX DU BAREME LIVRE (`taux`), lue avant toutes ses lignes : la lecture en cours garde chaque taux au jour
/// lu, et les lignes l'y prennent par son nom. `None` : ce jour-la, aucun texte ne le dit (il n'existe pas encore, ou plus).
#[derive(Debug, Clone)]
pub struct TauxNommes(std::sync::Arc<TableDesTaux>);

/// Chaque taux de la table au jour lu, par son nom.
pub(super) type TableDesTaux = BTreeMap<NomDeTaux, Option<TauxDit>>;

impl TauxNommes {
    /// Le taux que la table nomme `nom` ce jour-la ; `None` : aucun texte ne le dit, ou elle n'en a pas de ce nom.
    pub fn du_nom(&self, nom: &NomDeTaux) -> Option<Taux> {
        self.0.get(nom)?.as_ref().map(|t| t.taux.taux())
    }
}

/// Chaque taux de la table est lu comme une regle (`TauxDit`) : elle n'en porte pas d'autre.
impl socle::valeur_de_texte::Regle for TauxNommes {}

impl<'de> Deserialize<'de> for TauxNommes {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<TauxNommes, D::Error> {
        struct AuJour(Option<TauxDit>);
        impl<'de> Deserialize<'de> for AuJour {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<AuJour, D::Error> {
                datee::regle_annoncee_facultative(d).map(AuJour)
            }
        }
        let table = BTreeMap::<NomDeTaux, AuJour>::deserialize(d)?;
        let table: std::sync::Arc<TableDesTaux> = std::sync::Arc::new(table.into_iter().map(|(nom, t)| (nom, t.0)).collect());
        LECTURE.with(|l| {
            if let Some(l) = l.borrow_mut().as_mut() {
                l.taux = Some(table.clone());
            }
        });
        Ok(TauxNommes(table))
    }
}

/// Le taux que la table nomme `nom`, au jour de la lecture en cours.
fn nomme<E: Error>(nom: &NomDeTaux) -> Result<TauxDit, E> {
    dans_la_table(nom)?.ok_or_else(|| E::custom(format!("le taux « {} » n'a pas de valeur ce jour-là", nom)))
}

fn dans_la_table<E: Error>(nom: &NomDeTaux) -> Result<Option<TauxDit>, E> {
    LECTURE.with(|l| {
        let l = l.borrow();
        let table = l.as_ref().and_then(|l| l.taux.as_ref()).ok_or_else(|| E::custom("la table des taux se lit avant les lignes qui la nomment"))?;
        match table.get(nom) {
            Some(t) => Ok(t.clone()),
            None => Err(E::custom(format!("la table des taux n'a pas de taux « {} »", nom))),
        }
    })
}

/// Le taux que la table nomme `nom` a-t-il une valeur au jour de la lecture en cours ? Un nom que la table n'a pas se refuse.
pub(super) fn en_vigueur<E: Error>(nom: &NomDeTaux) -> Result<bool, E> {
    dans_la_table(nom).map(|t| t.is_some())
}

/// Le bareme livre se lit-il en ce moment ? Ses lignes nomment leurs taux ; celles d'une compagnie les ecrivent.
pub(super) fn bareme_livre() -> bool {
    LECTURE.with(|l| l.borrow().is_some())
}

/// LE TAUX D'UNE PART D'UNE LIGNE : la somme de ses `parts`, et le texte qui le dit. Chaque part se paie arrondie au centime,
/// apart des autres ; une seule part, un seul arrondi, meme si plusieurs taux la composent. Sans texte : le taux est celui de
/// la compagnie, de son contrat, ou d'une piece importee.
///
/// Dans le bareme livre : `"nom"`, `["nom", "nom"]` (leur somme, arrondie une fois), ou `{"chacun_au_centime": [...]}` (une
/// part par element, elle-meme un nom ou une somme), ou `{"tarif_d_un_artiste": "nom"}` (le taux de tous, au tarif d'un
/// artiste, quand aucun texte n'ecrit le sien). Dans la surcouche d'une compagnie : son nombre.
#[derive(Debug, Clone)]
pub struct TauxDeCotisation {
    /// Jamais vide.
    parts: Vec<PartDuTaux>,
}

/// Une part d'un taux de ligne, qui s'arrondit seule au centime, et le texte qui la dit.
#[derive(Debug, Clone)]
struct PartDuTaux {
    taux: Taux,
    dit_par: Option<Fondement>,
}

/// Deux taux sont le meme quand ils se paient pareil : leurs textes ne comptent pas.
impl PartialEq for TauxDeCotisation {
    fn eq(&self, autre: &TauxDeCotisation) -> bool {
        self.parts().eq(autre.parts())
    }
}

/// Un taux nomme, dit aussi par la ligne d'un tableau : le meme taux s'y lit.
impl ValeurDeTexte for TauxDeCotisation {
    fn lue<'de, D: Deserializer<'de>>(d: D) -> Result<TauxDeCotisation, D::Error> {
        <TauxDeCotisation as Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.taux().se_lit_dans(texte)
    }
}

impl TauxDeCotisation {
    /// Le taux `taux`, dit par le texte `dit_par` ; aucun : celui de la compagnie, de son contrat, d'une piece importee.
    pub fn de(taux: Taux, dit_par: Option<Fondement>) -> TauxDeCotisation {
        TauxDeCotisation { parts: vec![PartDuTaux { taux: courte(taux), dit_par }] }
    }

    /// Le taux entier : la somme de ses parts.
    pub fn taux(&self) -> Taux {
        courte(self.parts().sum())
    }

    /// Ses parts, celles qui s'arrondissent chacune au centime.
    pub fn parts(&self) -> impl Iterator<Item = Taux> + '_ {
        self.parts.iter().map(|p| p.taux)
    }

    /// Le texte qui le dit : ceux de ses parts ; aucun quand l'une d'elles n'en a pas.
    pub fn dit_par(&self) -> Option<Fondement> {
        let textes: Option<Vec<&Fondement>> = self.parts.iter().map(|p| p.dit_par.as_ref()).collect();
        Fondement::reunis(textes?)
    }

    /// CE QU'IL FAIT PAYER SUR `assiette` : la somme de ses parts, chacune au centime. Le seul endroit qui l'arrondit, pour le
    /// bulletin comme pour la DSN.
    pub fn montant(&self, assiette: Montant) -> Montant {
        self.parts().map(|t| assiette.fois_taux(t).au_centime()).sum()
    }

    /// Lui, et `autre` fondu dans sa derniere part (un complement, la CET d'un cadre) : le meme nombre d'arrondis.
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

    /// Lui sans `taux`, que sa derniere part comprend (la majoration du chomage qu'un contrat ne doit pas).
    pub fn sans(&self, taux: Taux) -> TauxDeCotisation {
        let mut reste = self.clone();
        if let Some(derniere) = reste.parts.last_mut() {
            derniere.taux = courte(derniere.taux - taux);
        }
        reste
    }

    /// Lui, et `autre` a cote, chacun au centime (la contribution d'un CDD au compte personnel de formation).
    pub fn et(&self, autre: &TauxDeCotisation) -> TauxDeCotisation {
        TauxDeCotisation { parts: self.parts.iter().chain(&autre.parts).cloned().collect() }
    }

    /// Sa premiere part, seule (la solidarite pour l'autonomie, sans le dialogue social qui la suit).
    pub fn la_premiere(&self) -> TauxDeCotisation {
        TauxDeCotisation { parts: self.parts.iter().take(1).cloned().collect() }
    }

    /// `principale` et `accessoire` a la place de ses parts, dits par les memes textes, arrondis comme lui : chacun au centime
    /// s'il a plusieurs parts, une seule fois sinon (la retraite d'une branche et la CEG, `bareme::bareme_retraite_t1`).
    pub fn recompose(&self, principale: Taux, accessoire: Taux) -> TauxDeCotisation {
        let dit_par = self.dit_par();
        match self.parts.len() {
            1 => TauxDeCotisation::de(principale + accessoire, dit_par),
            _ => TauxDeCotisation::de(principale, dit_par.clone()).et(&TauxDeCotisation::de(accessoire, dit_par)),
        }
    }

    /// CE QU'UNE COUCHE POSE A LA PLACE D'UN TAUX : le sien ; mais une compagnie qui redit le meme taux n'y change rien, et il
    /// garde ses parts et son texte.
    pub(crate) fn pose_sur(&self, dessous: Option<&TauxDeCotisation>) -> TauxDeCotisation {
        match dessous {
            Some(d) if self.parts.len() == 1 && self.parts.iter().all(|p| p.dit_par.is_none()) && self.taux() == d.taux() => d.clone(),
            _ => self.clone(),
        }
    }

    /// La somme de plusieurs, arrondie une fois ; `None` : aucun.
    pub(crate) fn somme<'a>(mut taux: impl Iterator<Item = &'a TauxDeCotisation>) -> Option<TauxDeCotisation> {
        let premier = taux.next()?;
        Some(taux.fold(TauxDeCotisation::de(premier.taux(), premier.dit_par()), |somme, t| somme.plus(t)))
    }
}

/// Un taux nomme, ou la somme de plusieurs : une part.
#[derive(Deserialize)]
#[serde(untagged)]
enum Noms {
    Un(NomDeTaux),
    Somme(Vec<NomDeTaux>),
}

/// Le taux d'une ligne du bareme livre, tel qu'il s'ecrit.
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

/// Le taux que la table nomme, au tarif d'un artiste (`regles::TarifDUnArtiste`), arrondi au centieme. INFERENCE sur
/// l'arrondi : aucun texte ne le dit, et tous les taux d'artiste que l'Urssaf publie le suivent.
fn au_tarif_d_un_artiste<E: Error>(nom: &NomDeTaux) -> Result<TauxDeCotisation, E> {
    let plein = nomme(nom)?;
    let tarif = crate::regles::regles().map_err(|e| E::custom(e.phrase))?.tarif_d_un_artiste.clone();
    let taux = (plein.taux.taux() * tarif.part.en_coefficient()).loin_de_zero(2);
    Ok(TauxDeCotisation::de(taux, Fondement::reunis(vec![&plein.source, &tarif.source])))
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
            let dits = noms.iter().map(nomme).collect::<Result<Vec<TauxDit>, D::Error>>()?;
            Ok(PartDuTaux { taux: courte(dits.iter().map(|t| t.taux.taux()).sum()), dit_par: Fondement::reunis(dits.iter().map(|t| &t.source).collect()) })
        });
        Ok(TauxDeCotisation { parts: parts.collect::<Result<_, D::Error>>()? })
    }
}

/// LES TAUX D'UNE PART QUE LA SURCOUCHE D'UNE COMPAGNIE ECRIT PAR SES COMPOSANTS (`composants`, `composants_pat`,
/// `composants_sal`), chacun au centime. Le bareme livre ne les ecrit pas : il nomme ses taux.
pub(crate) struct ComposantsDUneCompagnie(Vec<Taux>);

impl<'de> Deserialize<'de> for ComposantsDUneCompagnie {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<ComposantsDUneCompagnie, D::Error> {
        if bareme_livre() {
            return Err(D::Error::custom("le barème livré nomme ses taux, il n'écrit pas de composants"));
        }
        Vec::<court::Lue<Taux>>::deserialize(d).map(|l| ComposantsDUneCompagnie(l.into_iter().map(|t| t.0).collect()))
    }
}

/// LE TAUX QU'UNE COUCHE ECRIT D'UNE PART : ses composants quand elle les ecrit, sinon son taux ; le texte qu'une compagnie
/// donne a sa ligne (`source`) est celui de ses taux.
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

/// Le texte qu'une couche donne a sa ligne en dehors de ses taux : celui du bareme livre ; celui d'une compagnie est a ses
/// taux, quand elle en ecrit.
pub(crate) fn hors_des_taux(source: Option<Fondement>, un_taux: bool) -> Option<Fondement> {
    source.filter(|_| bareme_livre() || !un_taux)
}
