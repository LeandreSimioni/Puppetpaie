//! La version de la norme DSN (NEODeS) qu'un fichier porte, `S10.G00.00.006`.
//!
//! Le mois principal declare d'une DSN mensuelle, le jour ou un signalement se constitue choisissent la version
//! (`droit::norme_dsn`, `logiciel/donnees/norme-dsn-base.json`) ; une annee dont la norme n'est pas livree refuse.
//! Chaque version a sa table des usages et sa table des formats (`usages::table_de`, `formats::table_de`).
//!
//! Le fichier en cours de fabrication porte sa norme (`dsn::Fichier::en_norme`) : « ce fichier est-il en P27V01 ? »
//! se demande a lui, par la table de sa version (`Norme::admet`), en un seul endroit.

use crate::usages::{lignes, rubrique_valeur};
use droit::natures::{ListeDeLaNorme, RubriqueDeLaNorme, VersionDeLaNorme};
use droit::norme_dsn::{normes, VersionLivree};
use droit::source::Fondement;
use socle::date::Jour;
use socle::echec::{refus_avec, Lieu, R};
use socle::fichiers::CheminRelatif;
use socle::mois::Mois;
use std::sync::Arc;

const BASE: CheminRelatif = CheminRelatif::du_moteur("norme-dsn-base.json");

/// Une version de la norme que le moteur sait ecrire (`P26V01`, `P27V01`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Norme {
    pub version: VersionDeLaNorme,
}

/// Les versions livrees, de la plus ancienne a la plus recente.
pub fn versions() -> R<Vec<Norme>> {
    Ok(normes()?.versions.iter().map(Norme::de).collect())
}

fn liste_des_versions() -> R<String> {
    Ok(versions()?.iter().map(|n| n.version.to_string()).collect::<Vec<_>>().join(", "))
}

/// Le refus d'une version que le logiciel ne livre pas, ecrite `version`.
fn inconnue(version: &str) -> R<socle::echec::Echec> {
    Ok(refus_avec(
        socle::mots!("Version de la norme DSN « {} » inconnue du logiciel (versions livrées : {}). Rien n'est écrit.", version, liste_des_versions()?),
        Lieu { fichier: Some(BASE), ..Lieu::default() },
    ))
}

impl Norme {
    fn de(v: &VersionLivree) -> Norme {
        Norme { version: v.nom.version }
    }

    /// La version nommee, si le logiciel la livre.
    pub fn connue(version: VersionDeLaNorme) -> R<Norme> {
        match Norme::livree(version)? {
            Some(n) => Ok(n),
            None => Err(inconnue(version.code())?),
        }
    }

    /// La version nommee si le logiciel la livre, `None` sinon.
    pub fn livree(version: VersionDeLaNorme) -> R<Option<Norme>> {
        Ok(normes()?.versions.iter().find(|v| v.nom.version == version).map(Norme::de))
    }

    /// Ce que l'entree de cette version dans la base partagee rend (`lire`) : rien n'est recopie.
    fn entree<T>(&self, lire: impl FnOnce(&VersionLivree) -> T) -> R<T> {
        match normes()?.versions.iter().find(|v| v.nom.version == self.version) {
            Some(v) => Ok(lire(v)),
            None => Err(socle::echec::livree(&BASE, &format!("versions.{}", self.version))),
        }
    }

    /// Le rang de la version `version` dans la donnee : refus si elle n'y est pas (une borne d'une liste de la norme qui
    /// nomme une version que le logiciel ne livre pas).
    pub fn rang(version: VersionDeLaNorme) -> R<usize> {
        normes()?.versions.iter().position(|v| v.nom.version == version).ok_or_else(|| socle::echec::livree(&BASE, &format!("versions.{}", version)))
    }

    /// La liste de la norme que `v` remplit a-t-elle son code dans CETTE version ? Le code dit ses bornes
    /// (`droit::natures::ListeDeLaNorme::depuis`, `jusqu_a`), comparees dans l'ordre des versions de la donnee.
    pub fn a_dans_sa_liste<T: ListeDeLaNorme>(&self, v: T) -> R<bool> {
        let ici = Norme::rang(self.version)?;
        // Une borne que le code ne dit pas ne le borne pas.
        if let Some(d) = v.depuis() {
            if Norme::rang(d)? > ici {
                return Ok(false);
            }
        }
        if let Some(j) = v.jusqu_a() {
            if ici > Norme::rang(j)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// La rubrique est-elle admise (O ou C) pour cette nature dans le tableau des usages de CETTE version ? C'est la
    /// question que les generateurs posent avant d'ecrire une rubrique qu'une version a retiree (06.003, 11.002 en
    /// P27V01) ou ajoutee.
    pub fn admet(&self, rubrique: RubriqueDeLaNorme, nature: droit::nature_declaration::NatureDeLaDeclaration) -> R<bool> {
        Ok(matches!(crate::usages::usage(self, rubrique, nature)?, Some(crate::usages::Usage::O | crate::usages::Usage::C)))
    }

    /// Le texte qui dit de ne pas renseigner cette rubrique dans cette version, que son tableau des usages admet pourtant ;
    /// aucun : elle s'y ecrit.
    pub fn a_ne_pas_renseigner(&self, rubrique: RubriqueDeLaNorme) -> R<Option<Fondement>> {
        self.entree(|e| e.a_ne_pas_renseigner.iter().flatten().find(|r| r.rubrique == rubrique).map(|r| r.source.clone()))
    }

    /// Cette version applique-t-elle la regle d'ecriture `laquelle` : ce qu'elle ajoute a la precedente et qui ne se lit pas
    /// dans ses tables d'usages et de formats ?
    pub fn applique(&self, laquelle: fn(&VersionLivree) -> &Option<Fondement>) -> R<bool> {
        self.entree(|e| laquelle(e).is_some())
    }

    /// Le code de cotisation (S21.G00.81.001) sous lequel la CET patronale se declare dans cette version.
    pub fn cotisation_cet_patronale(&self) -> R<droit::code_cotisation::CodeCotisation81> {
        self.entree(|e| e.cet_patronale.code)
    }
}

/// La version d'une DSN mensuelle, d'apres son mois principal declare.
pub fn de_la_mensuelle(mois: Mois) -> R<Norme> {
    let normes = normes()?;
    normes.de_la_mensuelle(mois).map(Norme::de).ok_or_else(|| {
        socle::refus!(
            "DSN de {} : la norme DSN de cette année-là n'est pas livrée avec le logiciel. Elle arrive avec une mise à jour. Rien n'est écrit.",
            mois
        )
        .selon(&normes.la_mensuelle_suit_son_mois)
    })
}

/// La version d'un signalement (arret, reprise, fin de contrat unique, amorcage), d'apres le jour ou il est constitue
/// (S20.G00.05.007) : un signalement n'a pas de mois principal declare.
pub fn du_signalement(constitution: &Jour) -> R<Norme> {
    normes()?.du_signalement(constitution).map(Norme::de).ok_or_else(|| {
        socle::refus!(
            "Signalement constitué le {} : la norme DSN de cette année-là n'est pas livrée avec le logiciel. Elle arrive avec une mise à jour. Rien n'est écrit.",
            constitution.jj_mm_aaaa()
        )
    })
}

/// La version que le fichier porte lui-meme (S10.G00.00.006) ; refus si elle manque ou si le logiciel ne la connait pas
/// -- ses tables d'usages et de formats sont celles d'une version.
pub fn du_fichier(texte: &str) -> R<Norme> {
    for ligne in lignes(texte) {
        if let Some((_, v)) = rubrique_valeur(ligne).filter(|(r, _)| *r == VersionDeLaNorme::RUBRIQUE) {
            let lue = match VersionDeLaNorme::du_code(v) {
                Some(version) => Norme::connue(version),
                None => Err(inconnue(v)?),
            };
            return lue.map_err(|e| {
                e.reformuler(|e| format!("{} = '{}' : le fichier ne se contrôle pas, ses tables d'usages et de formats sont celles d'une version. {}", VersionDeLaNorme::RUBRIQUE, v, e))
            });
        }
    }
    Err(socle::refus!(
        "Le fichier ne porte pas {} (numéro de version de la norme) : ses tables d'usages et de formats ne se choisissent \
pas. Rien n'est écrit.",
        VersionDeLaNorme::RUBRIQUE
    ))
}

/// Pourquoi la valeur `v` de la rubrique `r` n'est pas dans la liste que la table des formats de cette version releve
/// pour elle (`valeurs` de `formats-dsn-*-base.json`), avec le libelle qu'elle a dans les autres versions livrees ;
/// `None` si elle y est, ou si la rubrique n'a pas de liste dans cette version. « Une rubrique assortie d'une liste de
/// valeurs ne peut contenir qu'une des valeurs indiquees dans cette liste » (cahier 2027.1.1, p. 86,
/// `atelier/reference/norme-dsn/texte-2027/chapitre-4-controles.txt`, l. 164).
fn hors_de_sa_liste(tables: &[(VersionDeLaNorme, Arc<crate::formats::Table>)], r: RubriqueDeLaNorme, v: &str) -> Option<String> {
    let [(version, ici), autres @ ..] = tables else { return None };
    let liste = ici.formats.get(&r)?.valeurs.as_ref()?;
    if liste.contains_key(v) {
        return None;
    }
    let ailleurs: Vec<String> = autres
        .iter()
        .filter_map(|(autre, t)| t.formats.get(&r)?.valeurs.as_ref()?.get(v).map(|l| format!("{} : « {} - {} »", autre, v, l)))
        .collect();
    let ailleurs = if ailleurs.is_empty() { String::new() } else { format!(" (la liste de {})", ailleurs.join(" ; ")) };
    Some(format!("la liste de la rubrique relevée pour {} ne l'a pas{}", version, ailleurs))
}

/// Les valeurs que la liste de leur rubrique, dans la version du fichier, n'a pas (`hors_de_sa_liste`), et les
/// rubriques que son tableau des usages admet mais que sa description dit « a ne pas renseigner »
/// (`Norme::a_ne_pas_renseigner`) : refus, avec leur texte.
pub fn verifier_les_valeurs(texte: &str, norme: &Norme) -> R<()> {
    let mut tables = vec![(norme.version, crate::formats::table_de(norme)?)];
    for autre in versions()?.into_iter().filter(|n| n != norme) {
        tables.push((autre.version, crate::formats::table_de(&autre)?));
    }
    let mut refus = Vec::new();
    for ligne in lignes(texte) {
        // Une ligne qui n'ecrit pas une rubrique n'est dans aucune table.
        let Some((r, v)) = rubrique_valeur(ligne) else { continue };
        if let Some(pourquoi) = hors_de_sa_liste(&tables, r, v) {
            let dit = format!("    {} = '{}' : {}", r, v, pourquoi);
            if !refus.contains(&dit) {
                refus.push(dit);
            }
        }
        if let Some(texte) = norme.a_ne_pas_renseigner(r)? {
            return Err(socle::refus!("La norme {} dit de ne pas renseigner la rubrique {} : rien n'est écrit.", norme.version, r).selon(&texte));
        }
    }
    if refus.is_empty() {
        return Ok(());
    }
    Err(refus_avec(
        socle::mots!(
            "Valeur(s) que la norme {} n'admet plus dans leur liste — la plate-forme refuserait le fichier :\n{}\n  Rien n'est écrit.",
            norme.version,
            refus.join("\n")
        ),
        Lieu { fichier: Some(crate::formats::fichier_de(norme.version)), cle: Some("valeurs".to_string()), ..Lieu::default() },
    ))
}
