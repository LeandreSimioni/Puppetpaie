//! LES LIMITES DE LA TAXE SUR LES SALAIRES, relevees chaque annee comme la premiere tranche de l'impot.

use super::{notion, Rapport};
use crate::grammaire::taxe_sur_les_salaires::{AbattementDesAssociations, MotDeLaTaxe, TauxMajore, TauxMajores};
use crate::grammaire::{Lecteur, Lu, MotDeLaPaie, Regle};
use crate::mots::{TextesDeLAbattement, TextesDUnReleve, TextesDUneTranche};
use crate::source::Fondement;
use socle::arrondi::Arrondi;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Effectif, Montant, NonNul, Taux};
use socle::mois::Annee;
use socle::valeur_de_texte::Fois;

const TAXE: Lu = Lu::Regle(Regle::DeLaTaxe(MotDeLaTaxe::Taxe));

/// LA LIMITE SUPERIEURE DE LA PREMIERE TRANCHE DE L'IMPOT, avant et apres la loi de finances d'une annee.
#[derive(Debug, Clone)]
pub(in crate::grammaire) struct PremiereTranche {
    annee: Annee,
    avant: NonNul<Montant>,
    apres: Montant,
    source: Fondement,
}

impl PremiereTranche {
    /// Ce montant, releve dans la meme proportion.
    fn releve(&self, m: Montant, arrondi: Arrondi) -> Montant {
        arrondi.de(m.par(self.avant) * self.apres)
    }

    fn a_compter_du(&self) -> Jour {
        self.annee.premier_jour()
    }
}

impl Lecteur<'_> {
    pub(in crate::grammaire) fn premiere_tranche(&self, t: &TextesDUneTranche, formules: &mut Vec<String>) -> R<PremiereTranche> {
        let annee = self.selon(&t.loi, &[], formules, |x| {
            let annee = x.posee(Rapport::Vaut)?;
            // Le renvoi de sa note.
            x.posee::<Fois>(Rapport::Vaut).map(|_| annee)
        })?;
        let [s] = t.bareme.sources()[..] else { return Err(socle::fichiers::absent("le barème de l'impôt")) };
        // Le bareme ouvre l'article 197, et sa premiere tranche le bareme.
        let bareme = self.remplacement(s)?.filter(|r| r.article == "197");
        let (avant, apres) = match bareme.as_ref().and_then(|r| r.valeurs.first()) {
            Some((Lu::Montant(avant), Lu::Montant(apres))) => (NonNul::de(*avant).ok_or_else(|| self.faute(s, "elle remplace un montant nul"))?, *apres),
            _ => return Err(self.faute(s, "elle ne relève pas le barème de l'impôt")),
        };
        let source = Fondement::reunis([&t.loi, &t.bareme].to_vec()).ok_or_else(|| socle::fichiers::absent("le barème de l'impôt"))?;
        Ok(PremiereTranche { annee, avant, apres, source })
    }

    /// « dans la meme proportion que la limite superieure de la premiere tranche », et l'arrondi.
    fn se_releve(&self, t: &TextesDUnReleve, en_plus: &[Lu], formules: &mut Vec<String>) -> R<Arrondi> {
        let mut sujets = ["releve_chaque_annee", "meme_proportion", "limite_superieure", "premiere_tranche", "impot_sur_le_revenu"].map(notion).to_vec();
        sujets.extend_from_slice(en_plus);
        self.selon(&t.proportion, &sujets, formules, |_| Ok(()))?;
        match t.arrondi.sources()[..] {
            [s] => self.arrondi_dit(s),
            _ => Err(socle::fichiers::absent("l'arrondi d'un montant relevé")),
        }
    }

    /// Les limites des taux majores, relevees une annee apres l'autre.
    pub(in crate::grammaire) fn limites_relevees(&self, t: &TextesDUnReleve, tranches: &[PremiereTranche], normal: Taux, majores: &mut Vec<TauxMajores>, formules: &mut Vec<String>) -> R<()> {
        let sujets = [TAXE, Lu::Mot(MotDeLaPaie::Remuneration), Lu::Regle(Regle::Annuel), notion("individuel")];
        let dits = self.selon(&t.montant, &sujets, formules, |x| {
            // Le 1 de l'article, qui dit le taux normal.
            x.posee::<Fois>(Rapport::Vaut)?;
            if x.posee::<Taux>(Rapport::Vaut)? != normal {
                return Err(x.faute("elle part d'un autre taux normal"));
            }
            let premier = TauxMajore { taux: x.posee::<Taux>(Rapport::Vaut)? - normal, au_dela: x.posee(Rapport::AuMoins)? };
            let jusqu_a: Montant = x.posee(Rapport::AuPlus)?;
            let second = TauxMajore { taux: x.posee::<Taux>(Rapport::Vaut)? - normal, au_dela: x.posee(Rapport::AuDela)? };
            match jusqu_a == second.au_dela {
                true => Ok((premier, second)),
                false => Err(x.faute("ses deux fractions ne se suivent pas")),
            }
        })?;
        let arrondi = self.se_releve(t, &[notion("annee_precedente")], formules)?;
        if majores.last().is_none_or(|m| (m.premier, m.second) != dits) {
            return Err(self.pas_l_annee_d_avant(&t.montant));
        }
        for tranche in tranches {
            let Some(avant) = majores.last().filter(|m| m.a_compter_du < tranche.a_compter_du()) else { return Err(self.pas_l_annee_d_avant(&t.montant)) };
            let releve = |m: TauxMajore| TauxMajore { au_dela: tranche.releve(m.au_dela, arrondi), ..m };
            let neuf = TauxMajores { a_compter_du: tranche.a_compter_du(), premier: releve(avant.premier), second: releve(avant.second), source: self.ensemble_d_un_releve(t, tranche)? };
            majores.push(neuf);
        }
        Ok(())
    }

    pub(in crate::grammaire) fn abattements(&self, t: &TextesDeLAbattement, tranches: &[PremiereTranche], formules: &mut Vec<String>) -> R<Vec<AbattementDesAssociations>> {
        let n = notion;
        let associations = ["association", "syndicat", "union", "mutuelle", "groupements_de_collectivites", "exclusivement", "personne_morale"].map(n).to_vec();
        let mut lus = Vec::new();
        for textes in t.de_l_annee.values() {
            let sujets = [&associations[..], &[n("abattement"), Lu::Regle(Regle::Lorsque), Lu::Regle(Regle::CelleCi)]].concat();
            let (annee, montant) = self.selon(textes, &sujets, formules, |x| {
                x.posee::<Effectif>(Rapport::InferieurA)?;
                Ok((x.posee::<Annee>(Rapport::Vaut)?, x.posee(Rapport::Vaut)?))
            })?;
            lus.push(AbattementDesAssociations { a_compter_du: annee.premier_jour(), montant, source: textes.clone() });
        }
        lus.sort_by_key(|a| a.a_compter_du);
        let autres = ["fondation", "reconnu", "utilite_publique", "fonds_de_dotation", "centre_de_lutte_contre_le_cancer", "exigible"].map(n);
        let sujets = [&associations[..], &autres, &[TAXE, Lu::Mot(MotDeLaPaie::Remuneration), Lu::Regle(Regle::ALaChargeDe), Lu::Regle(Regle::Lorsque), Lu::Regle(Regle::CelleCi), Lu::Regle(Regle::NEst)]].concat();
        let dit: Montant = self.selon(&t.releve.montant, &sujets, formules, |x| {
            if x.posee::<Effectif>(Rapport::InferieurA)? != x.posee::<Effectif>(Rapport::AuMoins)? {
                return Err(x.faute("elle oublie des mutuelles entre deux effectifs"));
            }
            x.posee(Rapport::AuDela)
        })?;
        let arrondi = self.se_releve(&t.releve, &[Lu::Regle(Regle::DeLaTaxe(MotDeLaTaxe::CeMontant))], formules)?;
        if lus.last().is_none_or(|a| a.montant != dit) {
            return Err(self.pas_l_annee_d_avant(&t.releve.montant));
        }
        for tranche in tranches {
            let Some(avant) = lus.last().filter(|a| a.a_compter_du < tranche.a_compter_du()) else { return Err(self.pas_l_annee_d_avant(&t.releve.montant)) };
            let neuf = AbattementDesAssociations { a_compter_du: tranche.a_compter_du(), montant: tranche.releve(avant.montant, arrondi), source: self.ensemble_d_un_releve(&t.releve, tranche)? };
            lus.push(neuf);
        }
        Ok(lus)
    }

    fn ensemble_d_un_releve(&self, t: &TextesDUnReleve, tranche: &PremiereTranche) -> R<Fondement> {
        Fondement::reunis([&t.montant, &t.proportion, &t.arrondi, &tranche.source].to_vec()).ok_or_else(|| socle::fichiers::absent("le texte d'un montant relevé"))
    }

    fn pas_l_annee_d_avant(&self, textes: &Fondement) -> socle::echec::Echec {
        match textes.sources().first() {
            Some(s) => self.faute(s, "ses montants ne sont pas ceux de l'année d'avant le relèvement"),
            None => socle::fichiers::absent("le texte d'un montant relevé"),
        }
    }
}
