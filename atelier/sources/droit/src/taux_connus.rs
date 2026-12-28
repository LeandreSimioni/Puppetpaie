//! LES TAUX QUE LE BAREME CONNAIT A UN JOUR, cotisation par cotisation, quel que soit le contrat : ceux du corps du
//! bareme et ceux que chaque couche pose (le statut, la nature, la categorie, la convention, l'organisation patronale). Ce qui repond a une seule question, sans compagnie ni salarie : une ligne qu'un bulletin imprime
//! est-elle un calcul que ce moteur connait, pour sa periode (`engagement::ecarts`) ? Il ne dit pas lequel de ces taux un
//! contrat paie : c'est la pile (`bareme::bareme_applique`).

use std::collections::{BTreeMap, BTreeSet};

use crate::bareme::parts_t1;
use crate::forme_bareme::{Cet, Contribution, IdDeCotisation, Part, Pile, Rubrique, RubriqueModifiee, TauxDeCotisation, TauxParPopulation, CET, CONTRIBUTION_DE_RUPTURE, FORFAIT_SOCIAL, MALADIE, REGIME_LOCAL, RETRAITE_T1, RETRAITE_T2};
use socle::grandeurs::{courte, Taux};

/// Les taux connus, par cotisation et par part.
#[derive(Debug, Clone, Default)]
pub struct TauxConnus(BTreeMap<(IdDeCotisation, bool), BTreeSet<Taux>>);

impl TauxConnus {
    /// Ceux du bareme `pile` : le socle livre (`contexte::socle_livre_au`), ou celui d'une compagnie, avec sa surcouche.
    pub fn de(pile: &Pile) -> TauxConnus {
        let mut c = TauxConnus::default();
        c.ajouter(pile);
        c
    }

    /// Ceux de la part `part` de la cotisation `id`.
    pub fn de_la_part(&self, id: &IdDeCotisation, part: Part) -> impl Iterator<Item = Taux> + '_ {
        self.0.get(&(id.clone(), part == Part::TauxPat)).into_iter().flatten().copied()
    }

    fn note(&mut self, id: &IdDeCotisation, part: Part, taux: Option<Taux>) {
        if let Some(t) = taux.filter(|t| *t != Taux::ZERO) {
            self.0.entry((id.clone(), part == Part::TauxPat)).or_default().insert(courte(t));
        }
    }

    /// Une part, seule, et avec la contribution d'equilibre technique que la ligne fond en elle quand elle est due.
    fn part(&mut self, id: &IdDeCotisation, part: Part, taux: Option<&TauxDeCotisation>, cet: Option<&Cet>) {
        let Some(taux) = taux else { return };
        self.note(id, part, Some(taux.taux()));
        if let Some(cet) = cet {
            self.note(id, part, Some(taux.plus(if part == Part::TauxPat { &cet.pat } else { &cet.sal }).taux()));
        }
    }

    fn rubrique(&mut self, r: &Rubrique) {
        let cet = r.cet_si_depasse.as_ref();
        self.part(&r.id, Part::TauxPat, r.taux_pat.as_ref(), cet);
        self.part(&r.id, Part::TauxSal, r.taux_sal.as_ref(), cet);
        if let (Some(t), Some(c)) = (&r.taux_pat, &r.complement) {
            self.note(&r.id, Part::TauxPat, Some(t.plus(&c.taux).taux()));
        }
    }

    fn modifiees(&mut self, l: &Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>) {
        for (id, r) in l.iter().flatten() {
            let cet = r.cet_si_depasse.as_ref();
            self.part(id, Part::TauxPat, r.taux_pat.as_ref(), cet);
            self.part(id, Part::TauxSal, r.taux_sal.as_ref(), cet);
        }
    }

    fn categorie(&mut self, c: &crate::forme_bareme::CoucheCategorie) {
        self.modifiees(&c.rubriques);
        c.rubriques_ajoutees.iter().flatten().for_each(|r| self.rubrique(r));
        c.par_statut.iter().flatten().for_each(|(_, s)| self.categorie(s));
    }

    fn contributions(&mut self, l: &Option<Vec<Contribution>>) {
        for c in l.iter().flatten() {
            self.note(&c.id, Part::TauxPat, c.taux_pat);
            self.note(&c.id, Part::TauxSal, c.taux_sal);
            for t in c.par_representation.iter().flatten().map(|(_, t)| t) {
                match t {
                    TauxParPopulation::Un(t) => self.note(&c.id, Part::TauxPat, Some(*t)),
                    TauxParPopulation::Par { intermittent, permanent } => {
                        self.note(&c.id, Part::TauxPat, Some(*intermittent));
                        self.note(&c.id, Part::TauxPat, Some(*permanent));
                    }
                }
            }
        }
    }

    /// Ajoute ceux du bareme `pile`.
    pub fn ajouter(&mut self, pile: &Pile) {
        let mut siens = TauxConnus::default();
        siens.lire(pile);
        for (k, v) in siens.0 {
            self.0.entry(k).or_default().extend(v);
        }
    }

    fn lire(&mut self, pile: &Pile) {
        pile.rubriques_bulletin.iter().for_each(|r| self.rubrique(r));
        for s in pile.par_statut.values() {
            s.rubriques_bulletin.iter().flatten().for_each(|r| self.rubrique(r));
            self.note(&REGIME_LOCAL, Part::TauxSal, Some(s.regime_local_alsace_moselle.taux_sal.taux()));
        }
        self.sans_la_majoration_du_chomage(pile);
        for n in pile.par_nature.values() {
            self.modifiees(&n.rubriques);
            n.rubriques_ajoutees.iter().flatten().for_each(|r| self.rubrique(r));
            n.par_statut.iter().flatten().for_each(|(_, s)| self.modifiees(&s.rubriques));
        }
        pile.par_categorie.values().for_each(|c| self.categorie(c));
        for couche in pile.par_convention.values().filter_map(|c| c.bareme.as_ref()) {
            self.contributions(&couche.contributions_conventionnelles);
            self.modifiees(&couche.rubriques);
            for n in couche.par_nature.iter().flatten().map(|(_, n)| n) {
                self.modifiees(&n.rubriques);
                self.modifiees(&n.rubriques_ajoutees);
                n.par_statut.iter().flatten().for_each(|(_, s)| self.modifiees(&s.rubriques));
            }
            for c in couche.par_categorie.iter().flatten().map(|(_, c)| c) {
                self.modifiees(&c.rubriques);
                c.par_statut.iter().flatten().for_each(|(_, s)| self.categorie(s));
            }
        }
        self.contributions(&pile.contributions_conventionnelles);
        if let Some(h) = &pile.chomage_hors_des_annexes {
            self.modifiees(&Some(h.rubriques.clone()));
        }
        if let Some(r) = &pile.regime_local_alsace_moselle {
            self.note(&REGIME_LOCAL, Part::TauxSal, Some(r.taux_sal.taux()));
        }
        self.note(&FORFAIT_SOCIAL, Part::TauxPat, Some(pile.forfait_social.taux_pat));
        self.note(&CONTRIBUTION_DE_RUPTURE, Part::TauxPat, Some(pile.contribution_de_rupture.taux_pat));
        for t in pile.non_residents.iter().flat_map(|n| n.maladie.values()) {
            self.note(&MALADIE, Part::TauxSal, Some(*t));
        }
        self.le_cpf_d_un_cdd(pile);
        self.la_retraite(pile);
        // LE REGIME LOCAL D'ALSACE-MOSELLE, qu'un autre logiciel imprime sur la ligne de la maladie, au taux du salarie.
        for t in self.de_la_part(&REGIME_LOCAL, Part::TauxSal).collect::<Vec<_>>() {
            self.note(&MALADIE, Part::TauxSal, Some(t));
        }
    }

    /// La contribution du CPF d'un CDD, qui s'ajoute au taux de sa ligne.
    fn le_cpf_d_un_cdd(&mut self, pile: &Pile) {
        for c in pile.par_nature.values().filter_map(|n| n.cpf_cdd.as_ref()) {
            for t in self.de_la_part(&c.rubrique, Part::TauxPat).collect::<Vec<_>>() {
                self.note(&c.rubrique, Part::TauxPat, Some(t + c.taux.taux()));
            }
        }
    }

    /// La majoration du chomage d'un CDDU court, comprise dans le taux du corps (`bareme::bareme_majoration_chomage`) : ce
    /// taux sans elle. Lue avant les natures et le chomage hors des annexes, qui ne la portent pas.
    fn sans_la_majoration_du_chomage(&mut self, pile: &Pile) {
        let m = &pile.majoration_chomage_cddu;
        for t in self.de_la_part(&m.rubrique, Part::TauxPat).filter(|t| *t > m.taux.taux()).collect::<Vec<_>>() {
            self.note(&m.rubrique, Part::TauxPat, Some(t - m.taux.taux()));
        }
    }

    /// LA RETRAITE COMPLEMENTAIRE EN TRANCHE 1 : chaque taux (le droit commun, celui d'une organisation patronale) sous
    /// chaque repartition de branche, avec la CEG ; et avec la CET, que le modele du bulletin imprime sur la meme ligne
    /// (arrete du 25/02/2016, art. 3 : « Retraite complementaire, CEG et CET »), en tranche 2 aussi.
    fn la_retraite(&mut self, pile: &Pile) {
        if let Some(rep) = &pile.retraite_t1_repartition {
            let organisations = pile.par_organisation_patronale.values().filter_map(|o| o.retraite_t1.as_ref()).flat_map(|t| [t.artiste, t.technicien]).flatten();
            let taux: Vec<Taux> = std::iter::once(rep.taux_droit_commun).chain(organisations).collect();
            let branches = rep.par_idcc.values().flat_map(|b| [b.permanent, b.technicien, b.artiste]).flatten();
            for r in std::iter::once(rep.avant_1999).chain(branches) {
                for t in &taux {
                    let (pat, sal) = parts_t1(*t, r.parts().1);
                    self.note(&RETRAITE_T1, Part::TauxPat, Some(pat + rep.ceg.pat.taux()));
                    self.note(&RETRAITE_T1, Part::TauxSal, Some(sal + rep.ceg.sal.taux()));
                }
            }
        }
        for part in [Part::TauxPat, Part::TauxSal] {
            let cet: Vec<Taux> = self.de_la_part(&CET, part).collect();
            for id in [RETRAITE_T1, RETRAITE_T2] {
                for t in self.de_la_part(&id, part).collect::<Vec<_>>() {
                    cet.iter().for_each(|c| self.note(&id, part, Some(t + *c)));
                }
            }
        }
    }
}
