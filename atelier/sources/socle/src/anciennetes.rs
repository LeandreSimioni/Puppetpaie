//! LES ANCIENNETES ET LES HEURES QU'UN TEXTE VISE, telles qu'il les ecrit : « au moins deux ans », « de 6 à 7 ans », « pour
//! les 10 premières années », « à partir de la 11e année », « de la 36e à la 43e heure ». Leurs nombres et leurs mots se
//! comparent au texte (`valeur_de_texte::ValeurDeTexte`) ; d'eux seuls vient ou elles commencent et ou elles s'arretent.

use crate::date::{Anciennete, Duree, EnMois, MOIS_D_UNE_ANNEE};
use crate::grandeurs::{du_decimal, Heures, HeuresSupplementaires, MoisDeSalaire};
use crate::num::Decimal;
use crate::valeur_de_texte::{a_plat, commence_par, de_l_un_a_l_autre, mots_de, nombre_dit_dans, rang_du_mot, Borne, Lue, ValeurDeTexte};

/// DES RANGS QU'UN TEXTE DIT DE L'UN A L'AUTRE (« de la 1re à la 10e année », « à partir de la 44e heure ») : le premier, et
/// le dernier quand il en dit un.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rangs {
    /// `{"de_la": 1, "a_la": 10}`.
    DeLaA(u32, u32),
    /// `{"a_partir_de_la": 11}`.
    APartirDeLa(u32),
    /// « au-delà de la quinzième année » : `{"au_dela_de_la": 15}`.
    AuDelaDeLa(u32),
}

impl Rangs {
    /// Combien de rangs avant eux : la dixieme annee commence quand neuf sont accomplies.
    fn avant(self) -> u32 {
        match self {
            Rangs::DeLaA(n, _) | Rangs::APartirDeLa(n) => n.saturating_sub(1),
            Rangs::AuDelaDeLa(n) => n,
        }
    }

    /// Le dernier rang, quand le texte en dit un.
    fn dernier(self) -> Option<u32> {
        match self {
            Rangs::DeLaA(_, n) => Some(n),
            Rangs::APartirDeLa(_) | Rangs::AuDelaDeLa(_) => None,
        }
    }

    /// Sont-ils dits dans `texte`, l'`unite` juste apres le dernier rang ?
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

/// LES ANCIENNETES QU'UN TEXTE VISE (celles d'une tranche, d'un palier, d'une ligne).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anciennetes(Dites);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Dites {
    /// « au moins deux ans », « moins de 2 ans », « après 10 ans » : `{"au_moins": {"ans": 2}}`.
    Borne(Borne<Duree<EnMois>>),
    /// « de 6 à 7 ans », « entre 2 et 5 ans » : `{"de": {"ans": 6}, "a": {"ans": 7}}`.
    De(Duree<EnMois>, Duree<EnMois>),
    /// « pour les 10 premières années » : `{"premieres_annees": 10}`.
    PremieresAnnees(u32),
    /// « après 7 mois et demi » : `{"apres_mois_et_demi": 7}`.
    ApresMoisEtDemi(u32),
    Annees(Rangs),
}

impl Anciennetes {
    /// L'ANCIENNETE D'OU ELLES PARTENT : « après 10 ans », de dix ans accomplis (`Borne::accomplie`) ; la dixieme annee, de
    /// neuf ans accomplis ; « moins de 2 ans », de l'embauche.
    pub fn debut(self) -> Anciennete {
        match self.0 {
            Dites::Borne(b) if b.ouvre() => Anciennete::from(b.nombre()),
            Dites::Borne(_) | Dites::PremieresAnnees(_) => Anciennete::ZERO,
            Dites::De(de, _) => Anciennete::from(de),
            Dites::ApresMoisEtDemi(n) => Anciennete::mois_et_demi(n),
            Dites::Annees(rangs) => ans(rangs.avant()),
        }
    }

    /// `anciennete` les a-t-elle atteintes ?
    pub fn atteintes(self, anciennete: Anciennete) -> bool {
        anciennete >= self.debut()
    }

    /// `anciennete` en est-elle ? Leur derniere, exclue : ce qui la suit la prend.
    pub fn comprennent(self, anciennete: Anciennete) -> bool {
        self.atteintes(anciennete) && match self.0 {
            Dites::De(_, a) => anciennete < Anciennete::from(a),
            Dites::Borne(_) | Dites::PremieresAnnees(_) | Dites::ApresMoisEtDemi(_) | Dites::Annees(_) => self.haut(anciennete) == anciennete,
        }
    }

    /// JUSQU'OU ELLES VONT DANS `anciennete` : pas plus loin que la derniere que le texte dit, jusqu'au bout quand il n'en dit
    /// pas.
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

/// LES HEURES DE LA SEMAINE QU'UN TEXTE VISE PAR LEUR RANG (« de la 36e à la 43e heure », « à partir de la 44e heure »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeuresDeLaSemaine(Rangs);

impl HeuresDeLaSemaine {
    /// Combien il y en a, toutes supplementaires : un rang de la semaine se vise au-dela de la duree legale. `None` : jusqu'au
    /// bout de la semaine.
    pub fn combien(self) -> Option<HeuresSupplementaires> {
        self.0.dernier().map(|n| du_decimal(Decimal::from(n.saturating_sub(self.0.avant()))))
    }

    /// Les heures de la semaine qui les precedent.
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

/// UNE LIGNE DU TABLEAU D'UNE CONVENTION (« 11 ans 1,20 ») : des annees d'anciennete, et les mois de salaire de la case qui
/// les suit. La donnee l'ecrit `[11, 1.2]`.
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

    /// Les mois de salaire de `anciennete`, entre cette ligne et la `suivante`, au prorata.
    pub fn vers(self, suivante: LigneDAnciennete, anciennete: Anciennete) -> MoisDeSalaire {
        self.mois.vers(suivante.mois, anciennete.part_entre(self.depuis(), suivante.depuis()))
    }
}

impl ValeurDeTexte for LigneDAnciennete {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<LigneDAnciennete, D::Error> {
        <(u32, MoisDeSalaire) as serde::Deserialize>::deserialize(d).map(|(ans, mois)| LigneDAnciennete { ans, mois })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        // Une citation saute la colonne du taux : « 1 an […] 0,33 ».
        nombre_dit_dans(texte, Decimal::from(self.ans), &|_, apres| commence_par(apres.trim_start().trim_start_matches("[…]"), self.mois.nombre()), &["an"])
    }
}
