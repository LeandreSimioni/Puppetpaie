//! LE BULLETIN DE PAIE : ses rangees, et ou chaque ligne de la paie s'y range.

use super::{notion, ANNUEL, NIE, REMUNERATION};
use crate::bulletins::{LibellesDuBulletin, ModeleDuBulletin, PartieDuBulletin, RangeeDuModele, TotalDuBulletin};
use crate::forme_bareme::IdDeCotisation;
use crate::grammaire::frais::MotDesFrais;
use crate::grammaire::seuils::{Effet, MotDesSeuils};
use crate::grammaire::taxe_sur_les_salaires::MotDeLaTaxe;
use crate::grammaire::{cases, passages, ColonneDeTaux, Lecteur, Lu, Qui, Regle};
use crate::regles::LigneDuBulletin;
use crate::source::{Fondement, Source};
use crate::mots::Facons;
use socle::echec::R;
use std::collections::BTreeMap;

/// Le modele ecrit ce mot dans chaque case a remplir.
const VALEUR: &str = "Valeur";

/// Une rangee dont les cases attendent des montants.
struct AMontants {
    libelle: String,
    dits: Vec<Lu>,
    titre: Option<(String, Vec<Lu>)>,
    partie: Option<PartieDuBulletin>,
    base: bool,
    salarie: bool,
    lignes: Vec<IdDeCotisation>,
}

/// Ses mots porteurs : ce qui relie ne range rien.
fn porteurs(lus: Vec<Lu>) -> Vec<Lu> {
    lus.into_iter().filter(|l| !matches!(l, Lu::Regle(Regle::Et | Regle::Ou | Regle::Divise | Regle::Effet(Effet::Obligatoire)))).collect()
}

fn dit_tout(ligne: &[Lu], rangee: &[Lu]) -> bool {
    !rangee.is_empty() && rangee.iter().all(|l| ligne.contains(l))
}

impl<'a> Lecteur<'a> {
    pub(in crate::grammaire) fn lignes_de_la_paie(&self, s: &Source) -> R<Vec<(IdDeCotisation, Vec<Lu>)>> {
        self.ce_qu_en_dit_le_vocabulaire(s, &self.mots.lignes_de_la_paie)
    }

    fn totaux_de_la_paie(&self, s: &Source) -> R<Vec<(TotalDuBulletin, Vec<Lu>)>> {
        self.ce_qu_en_dit_le_vocabulaire(s, &self.mots.totaux_de_la_paie)
    }

    /// Chaque chose de la paie, et ce que le vocabulaire en dit : aucun texte n'y emploie un mot.
    fn ce_qu_en_dit_le_vocabulaire<C: Clone>(&self, s: &Source, dits: &BTreeMap<C, Facons>) -> R<Vec<(C, Vec<Lu>)>> {
        let servies = self.servies.borrow().clone();
        let lues = dits.iter().map(|(chose, dits)| {
            let mots: Vec<Vec<Lu>> = dits.toutes().iter().map(|d| self.libelle(s, d)).collect::<R<_>>()?;
            Ok((chose.clone(), porteurs(mots.concat())))
        });
        let lues = lues.collect();
        self.servies.replace(servies);
        lues
    }

    /// Les lignes de la paie qu'une phrase enumere ; elle dit `sujets` aussi, et rien d'autre.
    pub(super) fn ligne_du_bulletin(&self, textes: &Fondement, sujets: &[Lu]) -> R<LigneDuBulletin> {
        let hors_de_la_paie = [Lu::DesSeuils(MotDesSeuils::EffortDeConstruction), Lu::Regle(Regle::DeLaTaxe(MotDeLaTaxe::Taxe))];
        let ne_nomment_rien = [REMUNERATION, NIE, Lu::Qui(Qui::Employeur)];
        let mut sans_ligne: Vec<String> = Vec::new();
        let mut cotisations: Vec<IdDeCotisation> = Vec::new();
        let mut dits: Vec<Lu> = Vec::new();
        for s in textes.sources() {
            let lignes = self.lignes_de_la_paie(s)?;
            for lu in porteurs(self.lire(s)?) {
                let nomme = matches!(lu, Lu::Notion(_) | Lu::Calcule(_));
                let siennes: Vec<&IdDeCotisation> = lignes.iter().filter(|(_, mots)| nomme && mots.contains(&lu)).map(|(id, _)| id).collect();
                if hors_de_la_paie.contains(&lu) {
                    sans_ligne.push(self.nom_de(&lu));
                } else if siennes.is_empty() && !ne_nomment_rien.contains(&lu) && !sujets.contains(&lu) {
                    return Err(self.faute(s, &format!("elle parle aussi de « {} »", self.nom_de(&lu))));
                }
                cotisations.extend(siennes.into_iter().filter(|id| !cotisations.contains(id)).cloned().collect::<Vec<_>>());
                dits.push(lu);
            }
        }
        match (textes.sources().first(), sujets.iter().find(|l| !dits.contains(l))) {
            (Some(s), Some(tu)) => Err(self.faute(s, &format!("elle ne parle pas de « {} »", self.nom_de(tu)))),
            (Some(s), None) if cotisations.is_empty() => Err(self.faute(s, "elle ne nomme aucune cotisation de la paie")),
            _ => Ok(LigneDuBulletin { cotisations, sans_ligne, source: textes.clone() }),
        }
    }

    /// LE MODELE DU BULLETIN : `autres` se totalisent dans la rangee que nomme `rubrique`.
    pub(super) fn modele_du_bulletin(&self, textes: &Fondement, rubrique: &Lu, autres: &[&IdDeCotisation]) -> R<ModeleDuBulletin> {
        let [s] = self.sources_de(textes)?;
        let total = Lu::Regle(Regle::Colonne(ColonneDeTaux::Total));
        let (obligatoires, facultatives) = (notion("cotisations_obligatoires"), notion("cotisations_facultatives"));
        let des_exonerations = [Lu::DesFrais(MotDesFrais::Exoneration), notion("allegement")];
        let mut colonnes: Vec<String> = Vec::new();
        let mut nommees: Vec<(String, Vec<Lu>)> = Vec::new();
        let mut rangees: Vec<AMontants> = Vec::new();
        let mut du_cumul: Option<String> = None;
        let (mut partie, mut titre) = (None, None);
        for (_, passage) in passages(&s.citation) {
            let dites: Vec<&str> = cases(passage).into_iter().map(|(c, _)| c.trim()).collect();
            let [libelle, valeurs @ ..] = &dites[..] else { continue };
            if libelle.is_empty() {
                (partie, titre) = (None, None);
                continue;
            }
            let dits = porteurs(self.libelle(s, libelle)?);
            if valeurs.iter().all(|v| v.is_empty()) {
                titre = Some((libelle.to_string(), dits));
                continue;
            }
            let attend = |colonne: usize| valeurs.get(colonne).is_some_and(|v| *v == VALEUR);
            if !valeurs.contains(&VALEUR) {
                // Elle nomme les colonnes de la partie qu'elle ouvre.
                partie = match &dits[..] {
                    [d] if *d == obligatoires => {
                        colonnes = valeurs.iter().filter(|v| !v.is_empty()).map(|v| v.to_string()).collect();
                        Some(PartieDuBulletin::Obligatoires)
                    }
                    [d] if *d == facultatives => Some(PartieDuBulletin::Facultatives),
                    _ => None,
                };
                for v in valeurs.iter().filter(|v| !v.is_empty()) {
                    if self.libelle(s, v)? == [notion("cumul"), ANNUEL] {
                        du_cumul = Some(v.to_string());
                    }
                }
                nommees.push((libelle.to_string(), dits));
                continue;
            }
            let partie = if dits == des_exonerations { Some(PartieDuBulletin::Exonerations) } else { partie };
            if partie.is_none() || dits.contains(&total) || dits == des_exonerations {
                nommees.push((libelle.to_string(), dits.clone()));
            }
            if partie.is_some() && !dits.contains(&total) {
                rangees.push(AMontants { libelle: libelle.to_string(), dits, titre: titre.clone(), partie, base: attend(0), salarie: attend(2), lignes: Vec::new() });
            }
        }
        // Chaque ligne va a la rangee qui en dit le plus.
        let lignes = self.lignes_de_la_paie(s)?;
        let mut sous_un_titre: Vec<(IdDeCotisation, String)> = Vec::new();
        for (id, mots) in &lignes {
            if autres.contains(&id) {
                continue;
            }
            let siennes: Vec<usize> = (0..rangees.len()).filter(|i| dit_tout(mots, &rangees[*i].dits)).collect();
            let du_titre = || rangees.iter().filter_map(|r| r.titre.as_ref()).find(|(_, t)| dit_tout(mots, t)).map(|(t, _)| t.clone());
            let mieux = siennes.iter().copied().max_by_key(|i| rangees[*i].dits.len());
            if siennes.iter().any(|i| Some(*i) != mieux && mieux.is_some_and(|m| rangees[m].dits.len() == rangees[*i].dits.len())) {
                return Err(self.faute(s, &format!("deux de ses rangées disent autant la ligne « {} » de la paie", id)));
            }
            match mieux {
                Some(i) => rangees[i].lignes.push(id.clone()),
                None => sous_un_titre.push((id.clone(), du_titre().ok_or_else(|| self.faute(s, &format!("aucune de ses rangées n'est celle de la ligne « {} » de la paie", id)))?)),
            }
        }
        let des_autres = rangees.iter_mut().find(|r| r.dits == [rubrique.clone()]).ok_or_else(|| self.faute(s, &format!("elle n'a plus la rangée « {} »", self.nom_de(rubrique))))?;
        des_autres.lignes = lignes.iter().map(|(id, _)| id).filter(|id| autres.contains(id)).cloned().collect();
        let de_la_ligne = |id: &IdDeCotisation| lignes.iter().find(|(l, _)| l == id).map(|(_, mots)| mots.as_slice());
        let mut modele: Vec<RangeeDuModele> = Vec::new();
        let mut sans_ligne = Vec::new();
        for r in rangees {
            let Some(partie) = r.partie.filter(|_| !r.lignes.is_empty()) else {
                sans_ligne.push(r.libelle);
                continue;
            };
            let groupe = r.titre.filter(|(_, t)| r.lignes.iter().filter_map(de_la_ligne).all(|mots| dit_tout(mots, t))).map(|(t, _)| t);
            modele.push(RangeeDuModele { libelle: Some(r.libelle), groupe, partie, totalisee: !r.base, salarie: r.salarie, lignes: r.lignes });
        }
        for (id, titre) in sous_un_titre {
            let derniere = modele.iter().rposition(|r| r.groupe.as_ref() == Some(&titre)).ok_or_else(|| self.faute(s, "un de ses titres ne porte aucune ligne de la paie"))?;
            let partie = modele[derniere].partie;
            modele.insert(derniere + 1, RangeeDuModele { libelle: None, groupe: Some(titre), partie, totalisee: false, salarie: true, lignes: vec![id] });
        }
        let mut nomme = |mots: &[Lu]| match nommees.iter().position(|(_, d)| d == mots) {
            Some(i) => Ok(nommees.remove(i).0),
            None => Err(self.faute(s, &format!("elle n'a plus la rangée « {} »", mots.iter().map(|m| self.nom_de(m)).collect::<Vec<_>>().join(", ")))),
        };
        let totaux = self.totaux_de_la_paie(s)?.into_iter().map(|(t, mots)| Ok((t, nomme(&mots)?))).collect::<R<BTreeMap<_, _>>>()?;
        if let Some(t) = TotalDuBulletin::TOUS.into_iter().find(|t| t.au_modele() != totaux.contains_key(t)) {
            return Err(self.faute(s, &format!("le vocabulaire ne dit pas comme il faut {}", t.dit())));
        }
        let libelles = LibellesDuBulletin {
            totaux,
            obligatoires: nomme(&[obligatoires.clone()])?,
            total_des_obligatoires: nomme(&[total, obligatoires])?,
            exonerations: nomme(&des_exonerations)?,
            facultatives: nomme(&[facultatives])?,
            remboursements: nomme(&[notion("remboursement"), notion("deduction")])?,
            impot: nomme(&[notion("impot_sur_le_revenu")])?,
            cumul_annuel: du_cumul.ok_or_else(|| self.faute(s, "elle n'a plus la colonne du cumul annuel"))?,
        };
        let colonnes = <[String; 4]>::try_from(colonnes).map_err(|_| self.faute(s, "elle ne nomme plus ses quatre colonnes"))?;
        sans_ligne.extend(nommees.into_iter().map(|(l, _)| l));
        Ok(ModeleDuBulletin { rangees: modele, colonnes, libelles, sans_ligne, source: textes.clone() })
    }
}
