//! LA DEDUCTION FORFAITAIRE SPECIFIQUE : les professions, le taux de chacune d'une annee a l'autre, et ses deux limites.

use super::{notion, Rapport, ValeurLue, NIE};
use crate::fiche::{FormeDeCase, ProfessionDfs};
use crate::forme_bareme::CategorieDfs;
use crate::grammaire::{Cas, Lecteur, Lu, MotDeLaPaie, Regle};
use crate::mots::{TextesDUneCategorie, TextesDeLaDeduction};
use crate::source::{Fondement, Source};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Montant, Taux};
use socle::mois::Annee;
use socle::texte::virgule;

/// Ce que le taux perd chaque annee, a compter de celle-ci.
#[derive(Debug, Clone, Copy)]
struct Baisse {
    a_compter_de: Annee,
    points: Taux,
}

/// LES PROFESSIONS D'UN MEME TAUX, et ce qu'il devient.
#[derive(Debug, Clone)]
pub struct CategorieDeLaDeduction {
    pub categorie: CategorieDfs,
    pub professions: Vec<ProfessionDfs>,
    taux: Taux,
    baisses: Vec<Baisse>,
    pub nulle_en: Annee,
}

impl CategorieDeLaDeduction {
    pub fn taux(&self, an: Annee) -> Taux {
        if an >= self.nulle_en {
            return Taux::ZERO;
        }
        let annees = self.baisses.first().map(|b| b.a_compter_de.jusqu_a(an));
        annees.into_iter().flatten().fold(self.taux, |taux, a| match self.baisses.iter().rev().find(|b| b.a_compter_de <= a) {
            Some(b) => taux - b.points,
            None => taux,
        })
    }
}

#[derive(Debug, Clone)]
pub struct DeductionDesProfessions {
    categories: Vec<CategorieDeLaDeduction>,
    pub par_annee: Montant,
    /// Ce que la reduction generale d'une paie abattue peut etre de celle de la meme paie sans abattement.
    pub limite_de_la_reduction: Taux,
}

impl DeductionDesProfessions {
    pub fn de(&self, p: ProfessionDfs) -> Option<&CategorieDeLaDeduction> {
        self.categories.iter().find(|c| c.professions.contains(&p))
    }

    pub fn au_taux(&self, taux: Taux, an: Annee) -> impl Iterator<Item = ProfessionDfs> + '_ {
        self.categories.iter().filter(move |c| c.taux(an) == taux).flat_map(|c| c.professions.iter().copied())
    }
}

/// « Artistes dramatiques, lyriques […] : 25 % » : les professions, puis leur taux.
fn professions_et_taux(lus: &[Lu]) -> Option<(Vec<ProfessionDfs>, Taux, &[Lu])> {
    let fin = lus.iter().position(|l| matches!(l, Lu::Taux(_)))?;
    let (Lu::Taux(taux), nommees) = (&lus[fin], &lus[..fin]) else { return None };
    let mut professions = Vec::new();
    for lu in nommees.iter().filter(|l| **l != Lu::Cas(Cas::Artiste, true) && **l != Lu::Regle(Regle::Ou)) {
        let Lu::Notion(nom) = lu else { return None };
        professions.push(ProfessionDfs::du_code(nom.as_str())?);
    }
    professions.sort();
    (!professions.is_empty()).then_some((professions, *taux, &lus[fin + 1..]))
}

impl Lecteur<'_> {
    /// « réduit de 2 points au 1er janvier de chaque année puis, à compter du 1er janvier 2026, de 3 points […] et devient nul ».
    fn suppression(&self, s: &Source, depart: Taux) -> R<(Vec<Baisse>, Annee)> {
        let faute = || self.faute(s, "ses baisses ne se suivent pas jusqu'à un taux nul");
        let lus = self.lire(s)?;
        let deduction = notion("deduction_forfaitaire_specifique");
        let une_annee = |j: &Jour| Some(j.annee()).filter(|a| a.premier_jour() == *j).ok_or_else(faute);
        // « Jusqu'au 31 décembre 2038, les taux de déduction […] sont réduits de la manière suivante ».
        let [Lu::JusquAu(fin), la_deduction, Lu::Regle(Regle::ReduitDe), apres_le_principe @ ..] = &lus[..] else { return Err(faute()) };
        if *la_deduction != notion("deduction") {
            return Err(faute());
        }
        let Some([Lu::Jour(veille), Lu::Taux(taux), suite @ ..]) = apres_le_principe.strip_prefix(&[notion("professions"), notion("spectacle_vivant"), deduction.clone()][..]) else { return Err(faute()) };
        let [Lu::Jour(debut), la_deduction, Lu::Regle(Regle::ReduitDe), premiers @ ..] = suite else { return Err(faute()) };
        if *taux != depart || *la_deduction != deduction || veille.lendemain()? != *debut {
            return Err(faute());
        }
        let (mut a_compter_de, mut reste, mut baisses) = (une_annee(debut)?, premiers, Vec::<Baisse>::new());
        loop {
            let [Lu::Points(points), Lu::JourDeLAnnee(chaque_annee), suite @ ..] = reste else { return Err(faute()) };
            if chaque_annee.de(a_compter_de)? != a_compter_de.premier_jour() || baisses.last().is_some_and(|b| b.a_compter_de >= a_compter_de) {
                return Err(faute());
            }
            baisses.push(Baisse { a_compter_de, points: *points });
            let suite = match suite {
                [Lu::Regle(Regle::Et | Regle::Jusqu), suite @ ..] => suite,
                _ => suite,
            };
            match suite {
                [nul, Lu::Jour(jour)] if *nul == notion("nul") && jour <= fin => return Ok((baisses, une_annee(jour)?)),
                [Lu::Jour(jour), suite @ ..] => (a_compter_de, reste) = (une_annee(jour)?, suite),
                _ => return Err(faute()),
            }
        }
    }

    fn categorie_de_la_deduction(&self, cle: &CategorieDfs, t: &TextesDUneCategorie, formules: &mut Vec<String>) -> R<CategorieDeLaDeduction> {
        let ([liste], [suppression]) = (&t.professions.sources()[..], &t.suppression.sources()[..]) else { return Err(socle::fichiers::absent("le texte de la déduction forfaitaire spécifique")) };
        let lus = self.lire(liste)?;
        let (professions, taux) = match professions_et_taux(&lus) {
            Some((professions, taux, [])) if virgule(taux) == cle.as_str() => (professions, taux),
            _ => return Err(self.faute(liste, "elle ne dit pas les professions de ce taux")),
        };
        let (baisses, nulle_en) = self.suppression(suppression, taux)?;
        let perd = baisses.iter().map(|b| format!("moins {} points par an dès {}", virgule(b.points), b.a_compter_de)).collect::<Vec<_>>().join(", ");
        formules.push(format!("[déduction forfaitaire spécifique, {}] = {} % ; {} ; nulle en {}", professions.iter().map(|p| p.as_str()).collect::<Vec<_>>().join(", "), virgule(taux), perd, nulle_en));
        Ok(CategorieDeLaDeduction { categorie: cle.clone(), professions, taux, baisses, nulle_en })
    }

    /// Le tableau des annees dit les memes taux que l'arrete.
    fn comme_au_tableau(&self, textes: &Fondement, categories: &[CategorieDeLaDeduction]) -> R<()> {
        for s in textes.sources() {
            let lus = self.lire(s)?;
            let (mut reste, mut derniere) = (&lus[..], None::<Annee>);
            while let Some((annee, mut suite)) = reste.split_first() {
                let annee = Annee::de(annee).ok_or_else(|| self.faute(s, "sa rangée ne commence pas par une année"))?;
                if derniere.map(Annee::suivante).transpose()?.is_some_and(|a| a != annee) {
                    return Err(self.faute(s, "ses années ne se suivent pas"));
                }
                derniere = Some(annee);
                let mut vues = Vec::new();
                for _ in categories {
                    let case = professions_et_taux(suite);
                    let (professions, taux, apres) = case.ok_or_else(|| self.faute(s, "elle ne dit pas le taux de chaque profession"))?;
                    if vues.contains(&professions) || !categories.iter().any(|c| c.professions == professions && c.taux(annee) == taux) {
                        return Err(self.faute(s, "elle dit un autre taux que l'arrêté"));
                    }
                    vues.push(professions);
                    suite = apres;
                }
                reste = suite;
            }
            if !derniere.is_some_and(|a| categories.iter().all(|c| c.nulle_en <= a)) {
                return Err(self.faute(s, "elle ne va pas jusqu'à un taux nul"));
            }
        }
        Ok(())
    }

    pub(super) fn deduction_des_professions(&self, t: &TextesDeLaDeduction, formules: &mut Vec<String>) -> R<DeductionDesProfessions> {
        let n = notion;
        let categories = t.categories.iter().map(|(cle, textes)| self.categorie_de_la_deduction(cle, textes, formules)).collect::<R<Vec<_>>>()?;
        // Chaque profession que connait une fiche a son taux, et un seul.
        let sans_un_taux = <ProfessionDfs as FormeDeCase>::VALEURS.iter().find(|p| categories.iter().flat_map(|c| &c.professions).filter(|x| x.as_str() == **p).count() != 1);
        if let Some(p) = sans_un_taux {
            return Err(socle::fichiers::absent(&format!("le taux de la déduction forfaitaire spécifique de la profession « {p} »")));
        }
        self.comme_au_tableau(&t.annee_par_annee, &categories)?;
        let par_annee = self.selon(&t.par_annee, &[n("deduction"), n("annee_civile")], formules, |x| x.posee(Rapport::AuPlus))?;
        let sujets = [n("reduction"), Lu::Mot(MotDeLaPaie::Remuneration), n("apres"), n("abattement"), n("forfaitaire"), n("professions"), n("pouvoir"), NIE];
        let limite_de_la_reduction = self.selon(&t.de_la_reduction, &sujets, formules, |x| {
            // Le jour de l'arrete, et celui de la redaction de l'article.
            x.posee::<Jour>(Rapport::Vaut)?;
            x.posee::<Jour>(Rapport::Vaut)?;
            x.posee(Rapport::AuPlus)
        })?;
        Ok(DeductionDesProfessions { categories, par_annee, limite_de_la_reduction })
    }
}
