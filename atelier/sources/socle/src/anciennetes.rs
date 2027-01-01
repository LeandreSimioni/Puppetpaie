use crate::date::{Anciennete, Duree, EnMois, MOIS_D_UNE_ANNEE};
use crate::grandeurs::{du_decimal, Heures, HeuresSupplementaires, MoisDeSalaire};
use crate::num::Decimal;
use crate::valeur_de_texte::{a_plat, commence_par, de_l_un_a_l_autre, mots_de, nombre_dit_dans, rang_du_mot, Borne, Lue, ValeurDeTexte};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rangs {
    DeLaA(u32, u32),
    APartirDeLa(u32),
    AuDelaDeLa(u32),
}

impl Rangs {
    fn avant(self) -> u32 {
        match self {
            Rangs::DeLaA(n, _) | Rangs::APartirDeLa(n) => n.saturating_sub(1),
            Rangs::AuDelaDeLa(n) => n,
        }
    }

    fn dernier(self) -> Option<u32> {
        match self {
            Rangs::DeLaA(_, n) => Some(n),
            Rangs::APartirDeLa(_) | Rangs::AuDelaDeLa(_) => None,
        }
    }

    fn dits_dans(self, texte: &str, unite: &str) -> bool {
        let plat = a_plat(texte);
        let mots = mots_de(&plat);
        let suivis = |dits: &[(&[&str], u32)]| {
            let long: usize = dits.iter().map(|(devant, _)| devant.len() + 1).sum();
            mots.windows(long + 1).any(|m| {
                let mut reste = m;
                let tous = dits.iter().all(|(devant, n)| {
                    let la = reste.starts_with(devant) && rang_du_mot(reste[devant.len()]) == Some(*n);
                    reste = &reste[devant.len() + 1..];
                    la
                });
                tous && reste[0].starts_with(unite)
            })
        };
        match self {
            Rangs::DeLaA(de, a) => suivis(&[(&["de", "la"], de), (&["à", "la"], a)]) || suivis(&[(&["entre", "la"], de), (&["et", "la"], a)]),
            Rangs::APartirDeLa(n) => suivis(&[(&["à", "partir", "de", "la"], n)]) || suivis(&[(&["à", "compter", "de", "la"], n)]),
            Rangs::AuDelaDeLa(n) => suivis(&[(&["au-delà", "de", "la"], n)]),
        }
    }
}

impl<'de> serde::Deserialize<'de> for Rangs {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Rangs, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged, deny_unknown_fields)]
        enum Ecrits {
            DeLaA { de_la: u32, a_la: u32 },
            APartirDeLa { a_partir_de_la: u32 },
            AuDelaDeLa { au_dela_de_la: u32 },
        }
        Ok(match <Ecrits as serde::Deserialize>::deserialize(d)? {
            Ecrits::DeLaA { de_la, a_la } => Rangs::DeLaA(de_la, a_la),
            Ecrits::APartirDeLa { a_partir_de_la } => Rangs::APartirDeLa(a_partir_de_la),
            Ecrits::AuDelaDeLa { au_dela_de_la } => Rangs::AuDelaDeLa(au_dela_de_la),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anciennetes(Dites);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Dites {
    Borne(Borne<Duree<EnMois>>),
    De(Duree<EnMois>, Duree<EnMois>),
    PremieresAnnees(u32),
    ApresMoisEtDemi(u32),
    Annees(Rangs),
}

impl From<Borne<Duree<EnMois>>> for Anciennetes {
    fn from(b: Borne<Duree<EnMois>>) -> Anciennetes {
        Anciennetes(Dites::Borne(b))
    }
}

impl Anciennetes {
    pub fn debut(self) -> Anciennete {
        match self.0 {
            Dites::Borne(b) if b.ouvre() => Anciennete::from(b.nombre()),
            Dites::Borne(_) | Dites::PremieresAnnees(_) => Anciennete::ZERO,
            Dites::De(de, _) => Anciennete::from(de),
            Dites::ApresMoisEtDemi(n) => Anciennete::mois_et_demi(n),
            Dites::Annees(rangs) => ans(rangs.avant()),
        }
    }

    pub fn atteintes(self, anciennete: Anciennete) -> bool {
        anciennete >= self.debut()
    }

    pub fn comprennent(self, anciennete: Anciennete) -> bool {
        self.atteintes(anciennete) && match self.0 {
            Dites::De(_, a) => anciennete < Anciennete::from(a),
            Dites::Borne(_) | Dites::PremieresAnnees(_) | Dites::ApresMoisEtDemi(_) | Dites::Annees(_) => self.haut(anciennete) == anciennete,
        }
    }

    pub fn haut(self, anciennete: Anciennete) -> Anciennete {
        match self.0 {
            Dites::Borne(b) => b.reportee(Anciennete::from).haut_de_la_tranche(anciennete),
            Dites::De(_, a) => anciennete.min(Anciennete::from(a)),
            Dites::PremieresAnnees(n) => anciennete.min(ans(n)),
            Dites::ApresMoisEtDemi(_) => anciennete,
            Dites::Annees(rangs) => match rangs.dernier() {
                Some(n) => anciennete.min(ans(n)),
                None => anciennete,
            },
        }
    }
}

fn ans(n: u32) -> Anciennete {
    Anciennete::from(Duree::annees(n))
}

impl ValeurDeTexte for Anciennetes {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Anciennetes, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Ecrites {
            De(DeLUneALAutre),
            PremieresAnnees(PremieresAnnees),
            ApresMoisEtDemi(ApresMoisEtDemi),
            Annees(Rangs),
            Borne(Lue<Borne<Duree<EnMois>>>),
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct DeLUneALAutre {
            de: Lue<Duree<EnMois>>,
            a: Lue<Duree<EnMois>>,
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct PremieresAnnees {
            premieres_annees: u32,
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct ApresMoisEtDemi {
            apres_mois_et_demi: u32,
        }
        Ok(Anciennetes(match <Ecrites as serde::Deserialize>::deserialize(d)? {
            Ecrites::De(DeLUneALAutre { de: Lue(de), a: Lue(a) }) => Dites::De(de, a),
            Ecrites::PremieresAnnees(PremieresAnnees { premieres_annees }) => Dites::PremieresAnnees(premieres_annees),
            Ecrites::ApresMoisEtDemi(ApresMoisEtDemi { apres_mois_et_demi }) => Dites::ApresMoisEtDemi(apres_mois_et_demi),
            Ecrites::Annees(rangs) => Dites::Annees(rangs),
            Ecrites::Borne(Lue(b)) => Dites::Borne(b),
        }))
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        match self.0 {
            Dites::Borne(b) => b.se_lit_dans(texte),
            Dites::De(de, a) => {
                let (de, a) = (de.mois_a_ecrire(), a.mois_a_ecrire());
                let en_ans = de.is_multiple_of(MOIS_D_UNE_ANNEE) && a.is_multiple_of(MOIS_D_UNE_ANNEE);
                de_l_un_a_l_autre(texte, de, a, "mois") || (en_ans && de_l_un_a_l_autre(texte, de / MOIS_D_UNE_ANNEE, a / MOIS_D_UNE_ANNEE, "an"))
            }
            Dites::PremieresAnnees(n) => nombre_dit_dans(texte, Decimal::from(n), &|_, _| true, &["premières année"]),
            Dites::ApresMoisEtDemi(n) => nombre_dit_dans(texte, Decimal::from(n) + Decimal::ONE / Decimal::TWO, &|avant, _| avant.trim_end().ends_with("après"), &["mois"]),
            Dites::Annees(rangs) => rangs.dits_dans(texte, "année"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeuresDeLaSemaine(Rangs);

impl HeuresDeLaSemaine {
    pub fn combien(self) -> Option<HeuresSupplementaires> {
        self.0.dernier().map(|n| du_decimal(Decimal::from(n.saturating_sub(self.0.avant()))))
    }

    pub fn avant(self) -> Heures {
        du_decimal(Decimal::from(self.0.avant()))
    }
}

impl ValeurDeTexte for HeuresDeLaSemaine {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<HeuresDeLaSemaine, D::Error> {
        <Rangs as serde::Deserialize>::deserialize(d).map(HeuresDeLaSemaine)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.0.dits_dans(texte, "heure")
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LigneDAnciennete {
    ans: u32,
    mois: MoisDeSalaire,
}

impl LigneDAnciennete {
    pub fn depuis(self) -> Anciennete {
        ans(self.ans)
    }

    pub fn mois(self) -> MoisDeSalaire {
        self.mois
    }

    pub fn vers(self, suivante: LigneDAnciennete, anciennete: Anciennete) -> MoisDeSalaire {
        self.mois.vers(suivante.mois, anciennete.part_entre(self.depuis(), suivante.depuis()))
    }
}

impl ValeurDeTexte for LigneDAnciennete {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<LigneDAnciennete, D::Error> {
        <(u32, MoisDeSalaire) as serde::Deserialize>::deserialize(d).map(|(ans, mois)| LigneDAnciennete { ans, mois })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        // Une rangee d'un tableau.
        let rangees = || texte.lines().filter(|l| l.contains('|')).filter_map(|l| l.trim_matches(['|', ' ']).split_once('|').zip(l.trim_matches(['|', ' ']).rsplit_once('|')));
        if rangees().any(|((ouvre, _), (_, ferme))| nombre_dit_dans(ouvre, Decimal::from(self.ans), &|_, _| true, &["an"]) && commence_par(ferme.trim_start(), self.mois.nombre())) {
            return true;
        }
        nombre_dit_dans(texte, Decimal::from(self.ans), &|_, apres| commence_par(apres.trim_start().trim_start_matches(crate::texte::COUPURE), self.mois.nombre()), &["an"])
    }
}
