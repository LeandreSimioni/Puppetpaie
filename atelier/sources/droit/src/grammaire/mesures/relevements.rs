//! CE QUI SE RELEVE CHAQUE ANNEE COMME LA PREMIERE TRANCHE DE L'IMPOT : les limites de la taxe sur les salaires, et le tarif de la retenue a la source d'un non-resident.

use super::{notion, Rapport};
use crate::grammaire::taxe_sur_les_salaires::{AbattementDesAssociations, MotDeLaTaxe, TauxMajore, TauxMajores};
use crate::grammaire::seuils::{Effet, MotDesSeuils};
use crate::grammaire::frais::MotDesFrais;
use crate::grammaire::{Calculs, Lecteur, Lu, MotDeLaPaie, Regle};
use crate::mots::{NomDeDefinition, TextesDeLAbattement, TextesDeLaRetenue, TextesDUnReleve, TextesDUnTarif, TextesDUneTranche};
use crate::source::Fondement;
use socle::arrondi::Arrondi;
use socle::date::{Duree, EnMois, Jour};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Effectif, Montant, NonNul, Taux};
use socle::mois::Annee;
use socle::valeur_de_texte::Fois;
use std::collections::BTreeMap;

const TAXE: Lu = Lu::Regle(Regle::DeLaTaxe(MotDeLaTaxe::Taxe));

/// LA LIMITE SUPERIEURE DE LA PREMIERE TRANCHE DE L'IMPOT, avant et apres la loi de finances d'une annee.
#[derive(Debug, Clone)]
pub struct PremiereTranche {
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

/// CE QUE LA RETENUE PREND DE CHAQUE EURO D'UN MOIS, jusqu'a une limite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrancheDeLaRetenue {
    pub taux: Taux,
    pub jusqu_a: Option<Montant>,
}

/// LE TARIF D'UN MOIS DE LA RETENUE, a compter d'un jour.
#[derive(Debug, Clone)]
pub struct TarifDeLaRetenue {
    a_compter_du: Jour,
    d_un_an: (Montant, Montant),
    pub tranches: [TrancheDeLaRetenue; 3],
    pub source: Fondement,
}

/// LA RETENUE A LA SOURCE SUR LES SALAIRES D'UN NON-RESIDENT, un tarif apres l'autre.
#[derive(Debug, Clone)]
pub struct RetenueDesNonResidents {
    tarifs: Vec<TarifDeLaRetenue>,
    pub abattement_des_salaires: Taux,
    pub des_artistes: RetenueDesArtistes,
    /// Une retenue d'un mois qui ne depasse pas ce montant ne se fait pas.
    pub sans_retenue_jusqu_a: Montant,
}

/// La retenue d'un artiste : ce qui s'en abat, puis son taux.
#[derive(Debug, Clone, Copy)]
pub struct RetenueDesArtistes {
    pub abattement: Taux,
    pub taux: Taux,
}

impl RetenueDesNonResidents {
    pub fn tarif(&self, jour: Jour) -> R<&TarifDeLaRetenue> {
        self.tarifs.iter().rev().find(|t| t.a_compter_du <= jour).ok_or_else(|| socle::refus!("Le tarif de la retenue à la source des salariés domiciliés hors de France n'est pas dans le logiciel pour le {}.", jour.jj_mm_aaaa()))
    }
}

impl Calculs {
    /// Le tarif de la retenue que la grammaire a lu.
    pub fn formules_de_la_retenue_des_non_residents(&self) -> Vec<String> {
        let dite = &self.retenue_des_non_residents;
        let hors_du_tarif = [
            format!("[retenue à la source d'un non-résident, abattement des salaires] = {} %", socle::texte::virgule(dite.abattement_des_salaires)),
            format!("[retenue à la source d'un artiste non-résident] = {} % après un abattement de {} %", socle::texte::virgule(dite.des_artistes.taux), socle::texte::virgule(dite.des_artistes.abattement)),
            format!("[retenue à la source d'un non-résident, par mois] nulle jusqu'à {}", socle::texte::euros(dite.sans_retenue_jusqu_a)),
        ];
        let tarifs = dite.tarifs.iter().map(|t| {
            let tranches = t.tranches.iter().map(|x| match x.jusqu_a {
                Some(limite) => format!("{} % jusqu'à {}", socle::texte::virgule(x.taux), socle::texte::euros(limite)),
                None => format!("{} % au-delà", socle::texte::virgule(x.taux)),
            });
            format!("[retenue à la source d'un non-résident, par mois] à compter du {} : {}", t.a_compter_du.jj_mm_aaaa(), tranches.collect::<Vec<_>>().join(", "))
        });
        tarifs.chain(hors_du_tarif).collect()
    }
}

/// Ce que la loi dit du tarif d'un an : ses deux limites, ses deux taux, et comment il fait un mois.
struct TarifDeLaLoi {
    d_un_an: (Montant, Montant),
    taux: (Taux, Taux),
    mois: NonNul<Coefficient>,
    arrondi: Arrondi,
}

impl TarifDeLaLoi {
    fn d_un_mois(&self, d_un_an: (Montant, Montant)) -> (Montant, Montant) {
        let mois = |m: Montant| self.arrondi.de(m.par(self.mois) * NonNul::<Coefficient>::une().grandeur());
        (mois(d_un_an.0), mois(d_un_an.1))
    }

    fn tranches(&self, (premiere, seconde): (Montant, Montant)) -> [TrancheDeLaRetenue; 3] {
        [
            TrancheDeLaRetenue { taux: Taux::ZERO, jusqu_a: Some(premiere) },
            TrancheDeLaRetenue { taux: self.taux.0, jusqu_a: Some(seconde) },
            TrancheDeLaRetenue { taux: self.taux.1, jusqu_a: None },
        ]
    }
}

impl Lecteur<'_> {
    pub(in crate::grammaire) fn premieres_tranches(&self, t: &BTreeMap<NomDeDefinition, TextesDUneTranche>) -> R<Vec<PremiereTranche>> {
        t.values().map(|textes| self.premiere_tranche(textes, &mut Vec::new())).collect()
    }

    /// LE TARIF D'UNE ANNEE PUBLIEE, puis celui de chaque annee ou la loi releve la premiere tranche.
    pub(in crate::grammaire) fn retenue_des_non_residents(&self, t: &TextesDeLaRetenue, tranches: &[PremiereTranche]) -> R<RetenueDesNonResidents> {
        let (loi, mut tarifs) = (self.tarif_de_la_loi(t)?, Vec::new());
        for textes in t.de_l_annee.values() {
            tarifs.push(self.tarif_publie(textes, &loi)?);
        }
        tarifs.sort_by_key(|x: &TarifDeLaRetenue| x.a_compter_du);
        if tarifs.last().is_none_or(|x| x.d_un_an != loi.d_un_an) {
            return Err(self.pas_l_annee_d_avant(&t.tarif.montant));
        }
        for tranche in tranches {
            let Some(avant) = tarifs.last().filter(|x| x.a_compter_du < tranche.a_compter_du()) else { return Err(self.pas_l_annee_d_avant(&t.tarif.montant)) };
            let d_un_an = (tranche.releve(avant.d_un_an.0, loi.arrondi), tranche.releve(avant.d_un_an.1, loi.arrondi));
            let source = Fondement::reunis([&t.tarif.montant, &t.par_mois, &t.tarif.proportion, &t.tarif.arrondi, &tranche.source].to_vec()).ok_or_else(|| socle::fichiers::absent("le texte d'un montant relevé"))?;
            tarifs.push(TarifDeLaRetenue { a_compter_du: tranche.a_compter_du(), d_un_an, tranches: loi.tranches(loi.d_un_mois(d_un_an)), source });
        }
        let (n, frais, formules) = (notion, Lu::DesFrais(MotDesFrais::FraisProfessionnels), &mut Vec::new());
        let sujets = [n("retenue_a_la_source"), n("net"), n("impot_sur_le_revenu"), n("apres"), n("abattement"), frais.clone()];
        let abattement_des_salaires = self.selon(&t.abattement_des_salaires, &sujets, formules, |x| x.posee(Rapport::Vaut))?;
        let sujets = [n("brut"), n("apres"), n("deduction"), n("abattement"), frais];
        let abattement = self.selon(&t.des_artistes.base, &sujets, formules, |x| x.posee(Rapport::Vaut))?;
        self.selon(&t.des_artistes.sans_les_cotisations, &[n("exclu_du_calcul")], formules, |_| Ok(()))?;
        let taux = self.selon(&t.des_artistes.taux, &[], formules, |x| x.posee(Rapport::Vaut))?;
        let sujets = [n("retenue_a_la_source"), Lu::Regle(Regle::NEst), Lu::Regle(Regle::Ni), n("tresor"), Lu::Regle(Regle::Lorsque), n("mois"), n("pensionne"), n("credirentier"), n("donner_lieu")];
        let sans_retenue_jusqu_a = self.selon(&t.sans_retenue, &sujets, formules, |x| x.posee(Rapport::AuPlus))?;
        Ok(RetenueDesNonResidents { tarifs, abattement_des_salaires, des_artistes: RetenueDesArtistes { abattement, taux }, sans_retenue_jusqu_a })
    }

    fn tarif_de_la_loi(&self, t: &TextesDeLaRetenue) -> R<TarifDeLaLoi> {
        let formules = &mut Vec::new();
        let sujets = [notion("tarif"), notion("appliquer"), Lu::Regle(Regle::Effet(Effet::Assujetti))];
        let (d_un_an, taux) = self.selon(&t.tarif.montant, &sujets, formules, |x| {
            if x.posee::<Duree<EnMois>>(Rapport::Vaut)? != Duree::<EnMois>::UNE_ANNEE {
                return Err(x.faute("son tarif n'est pas celui d'un an"));
            }
            let des: Montant = x.posee(Rapport::AuDela)?;
            let premier: Taux = x.posee(Rapport::Vaut)?;
            let (de, a): (Montant, Montant) = (x.posee(Rapport::AuDela)?, x.posee(Rapport::AuPlus)?);
            let second: Taux = x.posee(Rapport::Vaut)?;
            let au_dela: Montant = x.posee(Rapport::AuDela)?;
            match des == de && a == au_dela {
                true => Ok(((de, a), (premier, second))),
                false => Err(x.faute("ses fractions ne se suivent pas")),
            }
        })?;
        Ok(TarifDeLaLoi { d_un_an, taux, mois: self.parts_d_un_an(&t.par_mois)?, arrondi: self.se_releve(&t.tarif, &[notion("tarif")], formules)? })
    }

    /// « par trimestre, au mois, a la semaine ou a la journee, [...] divisees respectivement par » : ce que vaut le mois.
    fn parts_d_un_an(&self, textes: &Fondement) -> R<NonNul<Coefficient>> {
        let [s] = textes.sources()[..] else { return Err(socle::fichiers::absent("le tarif d'un mois")) };
        let lus = self.lire(s)?;
        let durees = ["trimestre", "mois", "hebdomadaire", "journee"].map(notion);
        let (avant, apres) = lus.iter().position(|l| *l == Lu::Regle(Regle::Divise)).and_then(|i| lus.split_at_checked(i)).ok_or_else(|| self.faute(s, "elle ne divise rien"))?;
        let nommees: Vec<&Lu> = avant.iter().filter(|l| durees.contains(l)).collect();
        let nombres: Vec<Coefficient> = apres.iter().filter_map(|l| if let Lu::Nombre(n) = l { Some(*n) } else { None }).collect();
        if nommees.len() != nombres.len() || !apres.contains(&notion("respectivement")) || !avant.contains(&notion("tarif")) {
            return Err(self.faute(s, "elle ne donne pas un nombre à chaque durée"));
        }
        nommees.iter().zip(nombres).find(|(l, _)| ***l == durees[1]).and_then(|(_, n)| NonNul::de(n)).ok_or_else(|| self.faute(s, "elle ne dit pas le tarif d'un mois"))
    }

    fn tarif_publie(&self, t: &TextesDUnTarif, loi: &TarifDeLaLoi) -> R<TarifDeLaRetenue> {
        let a_compter_du: Jour = self.selon(&t.a_compter_du, &[Lu::DesSeuils(MotDesSeuils::Seuil), notion("retenue_a_la_source"), notion("non_resident")], &mut Vec::new(), |x| {
            let jour: Jour = x.posee(Rapport::AuMoins)?;
            // L'annee de son titre.
            x.posee::<Fois>(Rapport::Vaut).map(|_| jour)
        })?;
        let (d_un_an, d_un_mois) = (self.de_a(&t.d_un_an)?, self.de_a(&t.d_un_mois)?);
        if d_un_mois != loi.d_un_mois(d_un_an) {
            return Err(self.pas_l_annee_d_avant(&t.d_un_mois));
        }
        let source = Fondement::reunis([&t.a_compter_du, &t.d_un_an, &t.d_un_mois].to_vec()).ok_or_else(|| socle::fichiers::absent("le tarif d'une année"))?;
        Ok(TarifDeLaRetenue { a_compter_du, d_un_an, tranches: loi.tranches(d_un_mois), source })
    }

    /// Une ligne d'un tarif : de ce montant a celui-la.
    fn de_a(&self, textes: &Fondement) -> R<(Montant, Montant)> {
        let [s] = textes.sources()[..] else { return Err(socle::fichiers::absent("la ligne d'un tarif")) };
        match self.lire(s)?[..] {
            [Lu::Montant(de), Lu::Montant(a)] if de < a => Ok((de, a)),
            _ => Err(self.faute(s, "elle ne dit pas ses deux limites")),
        }
    }

    fn premiere_tranche(&self, t: &TextesDUneTranche, formules: &mut Vec<String>) -> R<PremiereTranche> {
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
