//! LES SUSPENSIONS DU CONTRAT : ce que chacune fait du salaire, des conges et de l'anciennete.

use super::fin_de_contrat::Fautes;
use super::{notion, LORSQUE, NIE, REMUNERATION};
use crate::avis::Selon;
use crate::grammaire::seuils::MotDesSeuils;
use crate::grammaire::{Lecteur, Lu, Regle};
use crate::permanents::{AncienneteDeSuspension, MotifDeSuspension, TexteDUneSuspension, TextesDesSuspensions};
use crate::source::{Fondement, Source};
use socle::conditions::{AcquiertConges, ParUneCaisse, Remunere};
use socle::echec::R;
use socle::valeur_de_texte::TempsDit;

/// CE QU'UN TEXTE DIT D'UNE SUSPENSION ; rien, quand il n'en parle pas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Dits {
    remunere: Option<Remunere>,
    acquiert_conges: Option<AcquiertConges>,
    anciennete: Option<AncienneteDeSuspension>,
    par_une_caisse: Option<ParUneCaisse>,
}

/// CE QU'EMPORTE UN MOTIF DE SUSPENSION, sa regle propre ou, sans elle, la regle generale.
#[derive(Debug, Clone)]
pub struct ProprietesDeSuspension {
    pub code: MotifDeSuspension,
    pub libelle: String,
    pub remunere: Remunere,
    pub acquiert_conges: AcquiertConges,
    pub anciennete: AncienneteDeSuspension,
    /// Le texte qui dit ce que l'anciennete en compte.
    pub selon_l_anciennete: Selon,
    /// La norme ne le declare que pour les conges qu'une caisse paie.
    pub par_une_caisse: ParUneCaisse,
    pub source: Fondement,
}

/// Les mots d'une phrase, tous, et ce qu'elle dit.
fn phrases() -> Vec<(Vec<Lu>, Dits)> {
    use AncienneteDeSuspension::{Aucune, Entiere, Moitie};
    let n = notion;
    let compte = Lu::Regle(Regle::PrisEnCompte);
    let rien = Dits::default();
    let nom_seul = [
        "conge_parental",
        "conge_sabbatique",
        "conge_de_creation",
        "conge_pour_enfant_malade",
        "conge_familial",
        "conge_de_solidarite_familiale",
        "conge_de_presence_parentale",
        "conge_de_formation_syndicale",
        "conge_de_formation_professionnelle",
    ];
    let noms = nom_seul.map(|nom| (vec![n(nom)], rien));
    let phrases = vec![
        (
            vec![n("suspension"), n("contrat_de_travail"), n("absence"), n("temps_plein"), NIE, n("maintien"), REMUNERATION, NIE, n("modifier"), n("obligations_contractuelles"), n("cesser_de_s_exercer"), n("temporaire")],
            Dits { remunere: Some(Remunere::si(false)), ..rien },
        ),
        (vec![n("avoir_droit"), n("conge"), n("mois"), n("travail_effectif")], Dits { acquiert_conges: Some(AcquiertConges::si(false)), ..rien }),
        (vec![n("assimile"), n("travail_effectif"), n("conge")], Dits { acquiert_conges: Some(AcquiertConges::si(true)), ..rien }),
        (
            vec![Lu::Regle(Regle::Sauf), n("suspension"), n("contrat_de_travail"), n("elu_local"), NIE, compte.clone(), n("anciennete")],
            Dits { anciennete: Some(Aucune), ..rien },
        ),
        (vec![n("avoir_droit"), n("conge_sabbatique"), n("contrat_de_travail"), n("suspension")], rien),
        (
            vec![n("conge"), n("non_remunere"), LORSQUE, n("maladie"), n("accident"), n("certificat_medical"), n("enfant"), Lu::Regle(Regle::InferieurA)],
            Dits { remunere: Some(Remunere::si(false)), ..rien },
        ),
        (vec![n("conge_de_formation_syndicale"), n("avoir_droit"), n("maintien"), REMUNERATION], Dits { remunere: Some(Remunere::si(true)), ..rien }),
        (
            vec![n("assimile"), n("travail_effectif"), n("conge"), n("droits"), n("prestation"), n("assurances_sociales"), n("prestations_familiales"), n("contrat_de_travail")],
            Dits { acquiert_conges: Some(AcquiertConges::si(true)), anciennete: Some(Entiere), ..rien },
        ),
        (vec![n("conge"), NIE, n("reduction"), REMUNERATION, n("compter"), n("indemnite"), n("assimile"), n("travail_effectif")], Dits { remunere: Some(Remunere::si(true)), acquiert_conges: Some(AcquiertConges::si(true)), ..rien }),
        (vec![n("projet_de_transition"), n("assimile"), Lu::DesSeuils(MotDesSeuils::PeriodeDeTravail), n("droits"), n("conge"), n("anciennete")], Dits { acquiert_conges: Some(AcquiertConges::si(true)), anciennete: Some(Entiere), ..rien }),
        (vec![n("heures_chomees"), compte.clone(), n("acquis"), n("droits"), n("conge")], Dits { acquiert_conges: Some(AcquiertConges::si(true)), ..rien }),
        (vec![n("conge_parental"), n("temps_plein"), compte.clone(), Lu::Fraction(crate::grammaire::sur(1, 2)), n("droits"), n("anciennete")], Dits { anciennete: Some(Moitie), ..rien }),
        (vec![compte.clone(), n("avantage"), n("anciennete")], Dits { anciennete: Some(Entiere), ..rien }),
        (vec![n("conge_de_presence_parentale"), compte, n("droits"), n("anciennete")], Dits { anciennete: Some(Entiere), ..rien }),
        (vec![n("conge"), n("non_remunere")], Dits { remunere: Some(Remunere::si(false)), ..rien }),
        (vec![n("chomage"), NIE, n("rupture"), n("contrat_de_travail")], rien),
        (vec![n("projet_de_transition"), n("conge_de_reconversion")], rien),
        (vec![n("conge"), n("indemnise"), n("caisse_de_conges_payes")], Dits { remunere: Some(Remunere::si(true)), par_une_caisse: Some(ParUneCaisse::si(true)), ..rien }),
    ];
    noms.into_iter().chain(phrases).collect()
}

/// De qui la phrase parle, ou a quoi elle renvoie.
fn passe(lu: &Lu) -> bool {
    matches!(lu, Lu::Qui(_) | Lu::Article(_) | Lu::PrevuPar(_) | Lu::Rubrique(_) | Lu::Regle(Regle::Et | Regle::Ou | Regle::LeSien | Regle::Pendant | Regle::CelleCi) | Lu::JoursOuvrables(_) | Lu::Temps(TempsDit::Mois(_)))
}

impl Dits {
    /// Ce que deux phrases du meme motif disent ensemble ; rien, si elles se contredisent.
    fn avec(self, autre: Dits) -> Option<Dits> {
        fn un<T: PartialEq + Copy>(a: Option<T>, b: Option<T>) -> Option<Option<T>> {
            match (a, b) {
                (Some(x), Some(y)) if x != y => None,
                _ => Some(a.or(b)),
            }
        }
        Some(Dits {
            remunere: un(self.remunere, autre.remunere)?,
            acquiert_conges: un(self.acquiert_conges, autre.acquiert_conges)?,
            anciennete: un(self.anciennete, autre.anciennete)?,
            par_une_caisse: un(self.par_une_caisse, autre.par_une_caisse)?,
        })
    }
}

impl Lecteur<'_> {
    pub(super) fn suspensions(&self, t: &TextesDesSuspensions, formules: &mut Vec<String>) -> R<Vec<ProprietesDeSuspension>> {
        let connues = phrases();
        let mut fautes = Fautes::default();
        let generales: Vec<_> = [&t.sans_maintien, &t.conges, &t.anciennete].into_iter().map(|f| fautes.note(self.d_une_suspension(&f.source, &connues))).collect();
        let lus: Vec<_> = t.motifs.iter().map(|m| fautes.note(self.d_un_motif(m, &connues))).collect();
        let (generales, lus): (Option<Vec<_>>, Option<Vec<_>>) = (generales.into_iter().collect(), lus.into_iter().collect());
        let (generales, lus) = fautes.sinon(generales.zip(lus))?;
        let generale = generales.into_iter().map(|(_, dits)| dits).try_fold(Dits::default(), Dits::avec);
        let (Some(remunere), Some(acquiert_conges), Some(compte)) = (generale.and_then(|g| g.remunere), generale.and_then(|g| g.acquiert_conges), generale.and_then(|g| g.anciennete)) else {
            return Err(socle::refus!("Les textes des suspensions ne disent pas ce qu'une suspension fait du salaire, des congés et de l'ancienneté."));
        };
        formules.push(format!("suspension : payée {}, congés acquis {}, ancienneté {:?}", remunere.vraie(), acquiert_conges.vraie(), compte));
        let motifs = lus.into_iter().map(|(code, dits, m)| {
            let (anciennete, selon_l_anciennete) = match dits.anciennete {
                Some(a) => (a, Selon::from(&m.source)),
                None => (compte, Selon::from(&t.anciennete.source)),
            };
            ProprietesDeSuspension {
                code,
                libelle: m.libelle.as_str().to_string(),
                remunere: if let Some(dit) = dits.remunere { dit } else { remunere },
                acquiert_conges: if let Some(dit) = dits.acquiert_conges { dit } else { acquiert_conges },
                anciennete,
                selon_l_anciennete,
                par_une_caisse: ParUneCaisse::si(crate::fiche::cochee(dits.par_une_caisse)),
                source: m.source.clone(),
            }
        });
        let motifs: Vec<ProprietesDeSuspension> = motifs.collect();
        formules.extend(motifs.iter().map(|m| {
            let caisse = if m.par_une_caisse.vraie() { ", payés par une caisse" } else { "" };
            format!("suspension {} ({}) : payée {}, congés acquis {}, ancienneté {:?}{}", m.code.code(), m.libelle, m.remunere.vraie(), m.acquiert_conges.vraie(), m.anciennete, caisse)
        }));
        Ok(motifs)
    }

    fn d_un_motif<'t>(&self, m: &'t TexteDUneSuspension, connues: &[(Vec<Lu>, Dits)]) -> R<(MotifDeSuspension, Dits, &'t TexteDUneSuspension)> {
        let (code, dits) = self.d_une_suspension(&m.source, connues)?;
        let code = code.ok_or_else(|| socle::refus!("Aucune ligne de la norme ne donne le code de cette suspension : {}.", m.libelle.as_str()))?;
        Ok((code, dits, m))
    }

    /// Le code que la norme lui donne, et ce que ses phrases en disent, chacune lue en entier.
    fn d_une_suspension(&self, textes: &Fondement, connues: &[(Vec<Lu>, Dits)]) -> R<(Option<MotifDeSuspension>, Dits)> {
        let (mut code, mut dits) = (None, Dits::default());
        for s in textes.sources() {
            let mut lus = self.lire(s)?;
            let nomme = lus.iter().find_map(|l| if let Lu::Code(c, libelle) = l { Some((MotifDeSuspension::du_code(c), libelle.clone())) } else { None });
            if let Some((nomme, libelle)) = nomme {
                let nomme = nomme.ok_or_else(|| self.faute(s, "elle nomme un motif que le logiciel ne connaît pas"))?;
                if code.replace(nomme).is_some() {
                    return Err(self.faute(s, "ce motif a déjà un code"));
                }
                lus.retain(|l| !matches!(l, Lu::Code(..)));
                lus.extend(self.libelle(s, &libelle)?);
            }
            lus.retain(|l| !passe(l));
            if lus.is_empty() {
                continue;
            }
            let dit = self.de_la_phrase(s, &lus, connues)?;
            dits = dits.avec(dit).ok_or_else(|| self.faute(s, "elle contredit un autre texte de la même suspension"))?;
        }
        Ok((code, dits))
    }

    fn de_la_phrase(&self, s: &Source, lus: &[Lu], connues: &[(Vec<Lu>, Dits)]) -> R<Dits> {
        let tous = |a: &[Lu], b: &[Lu]| a.iter().all(|l| b.contains(l));
        let nies = |mots: &[Lu]| mots.iter().filter(|l| **l == NIE).count();
        let connue = connues.iter().find(|(mots, _)| tous(mots, lus) && tous(lus, mots) && nies(mots) == nies(lus));
        connue.map(|(_, dit)| *dit).ok_or_else(|| {
            let mots: Vec<String> = lus.iter().map(|l| self.nom_de(l)).collect();
            self.faute(s, &format!("elle ne dit pas ce qu'une suspension fait du salaire, des congés ou de l'ancienneté « {} »", mots.join(" », « ")))
        })
    }
}
