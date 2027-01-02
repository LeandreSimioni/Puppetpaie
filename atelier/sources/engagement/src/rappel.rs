//! LE RAPPEL DE SALAIRE VERSE AVEC UNE PAIE (`ligne::RappelDeSalaire`). « Si un employeur verse en juillet un élément
//! de rémunération due au titre du mois d'avril, alors cet élément de rémunération est rattaché au mois d'avril. Il est
//! donc appliqué les taux et plafonds du mois d'avril » (guide Urssaf des regularisations v5.2, § 3.1,
//! `atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt` l. 651-654 ; BOSS, assiette
//! generale, § 920, `atelier/reference/sources/boss/boss-assiette-generale-20260801.txt` l. 1229-1231).
//!
//! Le rappel se saisit et se verse avec la paie du mois M ou il est paye : son brut, son net imposable et son net sont
//! de cette paie (son prelevement a la source est celui de M : BOFiP, BOI-IR-PAS-30-10-50, § 1, « au titre du mois au
//! cours duquel est intervenu le versement »). Ses cotisations sont celles du mois R qu'il corrige : une part depend de
//! toute la paie de R (le complement maladie au-dela d'un seuil de SMIC, la reduction generale, le plafond restant),
//! si bien qu'elles sont la difference de deux calculs de R, faits au meme moment, au contexte de R :
//! `calcul(R + rappels d'avant M + rappels de M) − calcul(R + rappels d'avant M)` (`etats::rappels_verses`). La DSN de
//! M les declare en difference : « Si l'erreur porte sur une assiette, la régularisation s'opère en différentiel »
//! (meme guide, l. 714).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use droit::assiette::Assiette;
use socle::echec::R;
use socle::grandeurs::{AssietteDeLaCsg, AssietteDuChomage, Brut, CotisationsDeLEmployeur, CotisationsDuSalarie, CoutEmployeur, HeuresDAbsence, HeuresRemunerees, HeuresTravaillees, Montant, NetApresImpot, NetAvantImpot, NetDeclareEnDsn, NetImposable, NetSocial, PlafondDeLaSecuriteSociale, SalaireDeBase, SalaireRetabli, Smic, Taux};
use socle::mois::Mois;

use crate::calcul::{BaseDeCotisation, LigneBrut, LigneCotisation, Paie};
use crate::paie_ecrite::{bases, lignes_relues};
use socle::grandeurs::ecrit::nombre;

/// LES COTISATIONS D'UN RAPPEL DE SALAIRE, au contexte du mois qu'il corrige : ce que ses lignes ajoutent a la paie de
/// ce mois (le module). Chaque montant est une difference ; une ligne de cotisation dont la base et les deux montants ne
/// changent pas n'y est pas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RappelCotise {
    /// Le mois qu'il corrige.
    pub mois_rappele: Mois,
    /// Le contrat qu'il corrige quand ce n'est pas celui de ce qui le porte (`ligne::MoisRappele::contrat`) : un contrat
    /// fini du salarie, dont la DSN du mois porte alors le bloc du contrat (`dsn`, S21.G00.51.010, 78.006). `None` : le
    /// contrat de la paie qui le porte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contrat: Option<crate::numeros::NumeroContrat>,
    /// La periode payee de ce mois, aux dates de laquelle la DSN le declare (S21.G00.51.001-002, 78.002-003).
    pub periode: socle::date::Periode,
    /// Ses lignes de remuneration, telles que le calcul de ce mois les compose.
    pub remuneration: Vec<LigneBrut>,
    #[serde(with = "nombre")]
    pub brut: Brut,
    #[serde(with = "nombre")]
    pub base_csg: AssietteDeLaCsg,
    /// Ce qu'il ajoute a la part du brut que l'abattement de la CSG abat (`calcul::Contenu::part_abattue_csg`), que la
    /// masse de l'annee compte (`calcul::ajouter_a_l_annee`).
    #[serde(with = "nombre")]
    pub part_abattue_csg: Montant,
    /// Ce qu'il ajoute a ce que le mois qu'il corrige reintegre de ses contributions de l'employeur a la prevoyance
    /// (`calcul::Contenu::prevoyance_reintegree`), ecrit seulement quand il n'est pas nul : un rappel qui ne l'ecrit pas n'y
    /// ajoute rien, comme un rappel ecrit avant que le calcul le compte.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "nombre::option")]
    pub prevoyance_reintegree: Option<Montant>,
    #[serde(with = "nombre")]
    pub assiette_chomage: AssietteDuChomage,
    #[serde(with = "nombre")]
    pub salaire_retabli: SalaireRetabli,
    /// Ce qu'il ajoute a chaque assiette du mois qu'il corrige.
    #[serde(with = "bases")]
    pub bases: BTreeMap<Assiette, BaseDeCotisation>,
    /// Ce qu'il ajoute a chaque cotisation de ce mois, au taux de ce mois quand il est le meme avec et sans lui ; sans
    /// taux, sinon.
    #[serde(deserialize_with = "lignes_relues")]
    pub lignes: Vec<LigneCotisation>,
    #[serde(with = "nombre")]
    pub total_pat: CotisationsDeLEmployeur,
    #[serde(with = "nombre")]
    pub total_sal: CotisationsDuSalarie,
    #[serde(with = "nombre")]
    pub net_a_payer: NetAvantImpot,
    #[serde(with = "nombre")]
    pub net_social: NetSocial,
    #[serde(with = "nombre")]
    pub net_imposable: NetImposable,
    #[serde(with = "nombre")]
    pub cout_employeur: CoutEmployeur,
    /// LA SITUATION DU MOIS QU'IL CORRIGE, telle que le calcul de ce mois l'a lue : la nature de son contrat, le statut
    /// du salarie et la deduction forfaitaire specifique (sa `montant` : ce que le rappel y ajoute). Le rappel « est
    /// rattaché au mois d'avril » (guide Urssaf des regularisations v5.2, § 3.1, l. 651-654) : ce que sa paie en dit
    /// (`en_paie`) est la situation de ce mois, pas celle du mois qui le verse (la masse de l'annee,
    /// `calcul::ajouter_a_l_annee`, et ses bases en DSN).
    pub nature: droit::natures::NatureDeContrat,
    pub statut: droit::fiche::Statut,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deduction_forfaitaire: Option<crate::calcul::DeductionForfaitaire>,
}

impl RappelCotise {
    /// Le rappel du mois `r` dont les lignes de remuneration sont `remuneration`, de la paie de `r` calculee avec lui
    /// (`avec`) et sans lui (`sans`).
    pub(crate) fn de(r: Mois, contrat: Option<crate::numeros::NumeroContrat>, remuneration: Vec<LigneBrut>, avec: &Paie, sans: &Paie) -> R<RappelCotise> {
        let mut assiettes: Vec<Assiette> = avec.bases.keys().chain(sans.bases.keys()).copied().collect();
        assiettes.sort();
        assiettes.dedup();
        let mut bases = BTreeMap::new();
        for a in assiettes {
            // Une assiette qu'un seul des deux calculs a : l'autre n'y met rien.
            let d = match (avec.bases.get(&a), sans.bases.get(&a)) {
                (Some(x), Some(y)) => x.moins(*y)?,
                (Some(x), None) => *x,
                (None, Some(y)) => BaseDeCotisation::nulle(a).moins(*y)?,
                (None, None) => continue,
            };
            if !d.est_nulle() {
                bases.insert(a, d);
            }
        }
        // La deduction du mois qu'il corrige, pour ce qu'il y ajoute : sans elle avant lui, toute la sienne est de lui.
        let deduction_forfaitaire = match (&avec.deduction_forfaitaire, &sans.deduction_forfaitaire) {
            (Some(a), Some(s)) => Some(crate::calcul::DeductionForfaitaire { montant: a.montant - s.montant, ..a.clone() }),
            (Some(a), None) => Some(a.clone()),
            (None, _) => None,
        };
        Ok(RappelCotise {
            nature: avec.engagement.nature,
            statut: crate::calcul::statut_de(&avec.salarie)?,
            deduction_forfaitaire,
            mois_rappele: r,
            contrat,
            periode: avec.engagement.periode_payee()?,
            remuneration,
            brut: avec.brut - sans.brut,
            base_csg: avec.base_csg - sans.base_csg,
            part_abattue_csg: avec.part_abattue_csg - sans.part_abattue_csg,
            prevoyance_reintegree: Some(avec.prevoyance_reintegree - sans.prevoyance_reintegree).filter(|m| !m.est_nul()),
            assiette_chomage: avec.assiette_chomage - sans.assiette_chomage,
            salaire_retabli: avec.salaire_retabli - sans.salaire_retabli,
            bases,
            lignes: lignes_en_difference(&avec.lignes, &sans.lignes)?,
            total_pat: avec.total_pat - sans.total_pat,
            total_sal: avec.total_sal - sans.total_sal,
            net_a_payer: avec.net_a_payer - sans.net_a_payer,
            net_social: avec.net_social - sans.net_social,
            net_imposable: avec.net_imposable - sans.net_imposable,
            cout_employeur: avec.cout_employeur - sans.cout_employeur,
        })
    }

    /// CE QUE LA DSN DU MOIS DE `de` DECLARE DE LUI, sous le versement de `de` : une paie de son contrat, a la periode du
    /// mois qu'il corrige, dont chaque montant, chaque assiette et chaque ligne de cotisation est la sienne, en
    /// difference (« la régularisation s'opère en différentiel », guide Urssaf des regularisations v5.2,
    /// `atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt` l. 714). Une assiette de
    /// `de` que le rappel ne change pas y est nulle.
    pub fn en_paie(&self, de: &Paie) -> Paie {
        let mut p = de.clone();
        let c = p.ecrire();
        if let Some(n) = &self.contrat {
            c.engagement.numero = Some(n.clone());
        }
        c.engagement.periode = Some(self.periode);
        // La situation du mois qu'il corrige (`nature`, `statut`, `deduction_forfaitaire`), pas celle de `de`.
        c.engagement.nature = self.nature;
        c.salarie.fiche.champs.statut = Some(self.statut);
        c.deduction_forfaitaire = self.deduction_forfaitaire.clone();
        c.brut = self.brut;
        // Il n'ouvre aucun plafond (BOSS, assiette generale, § 920, l. 1229-1231 : « aucun plafond n'est applicable »).
        c.smic_des_heures = Smic::ZERO;
        c.plafond_urssaf = PlafondDeLaSecuriteSociale::ZERO;
        c.part_abattue_csg = self.part_abattue_csg;
        c.prevoyance_reintegree = crate::paie_ecrite::reintegree_ecrite(self.prevoyance_reintegree);
        c.base_csg = self.base_csg;
        c.assiette_chomage = self.assiette_chomage;
        c.salaire_retabli = self.salaire_retabli;
        c.salaire_de_base = SalaireDeBase::ZERO;
        c.bases = de.bases.keys().filter(|a| !self.bases.contains_key(a)).map(|a| (*a, BaseDeCotisation::nulle(*a))).chain(self.bases.iter().map(|(a, b)| (*a, *b))).collect();
        c.lignes = self.lignes.clone();
        c.remuneration = self.remuneration.clone();
        c.total_pat = self.total_pat;
        c.total_sal = self.total_sal;
        c.net_a_payer = self.net_a_payer;
        c.net_social = self.net_social;
        c.net_imposable = self.net_imposable;
        c.cout_employeur = self.cout_employeur;
        c.reduction_generale = None;
        c.avertissements = Vec::new();
        c.periodes = Vec::new();
        c.rappels = Vec::new();
        c.pas = None;
        p
    }

    /// Son montant net verse (S21.G00.50.004), comme celui d'une paie (`calcul::Paie::net_verse`) : son net imposable,
    /// moins ce que ses lignes reintegrent dans la base fiscale.
    pub fn net_verse(&self) -> NetDeclareEnDsn {
        NetDeclareEnDsn::dit(self.net_imposable.montant() + crate::apprentissage::non_imposable_de(&self.bases) - crate::calcul::reintegrations(&self.lignes))
    }

    /// Le net imposable des rappels `rappels`, qui s'ajoute a celui du mois ou ils sont verses (son prelevement a la
    /// source, son bloc 50).
    pub fn net_imposable_de(rappels: &[RappelCotise]) -> NetImposable {
        rappels.iter().map(|r| r.net_imposable).sum()
    }

    /// Leur net a payer, qui se verse avec la paie du mois.
    pub fn net_a_payer_de(rappels: &[RappelCotise]) -> NetAvantImpot {
        rappels.iter().map(|r| r.net_a_payer).sum()
    }

    /// Leur net social (S21.G00.58, type 03, du mois ou ils sont verses).
    pub fn net_social_de(rappels: &[RappelCotise]) -> NetSocial {
        rappels.iter().map(|r| r.net_social).sum()
    }
}

/// LE VERSEMENT D'UN MOIS QUI NE VERSE QUE DES RAPPELS D'UN CONTRAT FINI : la carte du salarie en M qui ne porte que des
/// rappels d'un contrat dont la fin precede M ne le rouvre pas (Leandre, 03/12/2026, decision B : la paie de R reste
/// validee et intouchee) ; elle s'ecrit a part, dans l'entree de ce contrat au fichier des paies de M
/// (`paies::Entree::versement`), avec son etat : en saisie, puis valide avec le mois. Ce mois n'est pas un mois du contrat :
/// il n'a pas de periode, et rien de lui ne passe par `Engagement` ; ses rappels se cotisent comme ceux d'une paie
/// (`etats::rappels_des_lignes`), seul le porteur change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Versement {
    /// Ses lignes, toutes des rappels de salaire de ce contrat (`ligne::RappelDeSalaire`), telles que la carte les dit.
    pub lignes: Vec<crate::LignePaie>,
    /// Le jour de son versement quand la carte le dit (sa case « Date de paiement ») ; sinon celui que la compagnie a
    /// choisi (`etats::jour_du_versement_de_rappels`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_paiement: Option<socle::date::Jour>,
    /// Ce que la validation du mois en a ecrit ; `None` : en saisie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valide: Option<VersementDeRappels>,
    /// CE QUE LES DSN EN ONT DECLARE, dans l'ordre : chaque etat valide qu'une DSN a emporte avant qu'il se modifie
    /// (`etats::modifier_le_versement`), comme une paie garde la version de son engagement sur laquelle la DSN est partie.
    /// Une correction du versement annule le dernier (`etats::versements_a_corriger`). Vide : rien de declare avant l'etat
    /// present.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub declares: Vec<VersementDeRappels>,
    /// Valide, sa carte qu'on modifie, pas encore ecrite : un brouillon qu'aucun calcul ne lit, comme celui d'un
    /// engagement valide (`stock::Ecrit::brouillon`). « Modifier l'engagement » l'ecrit, « Annuler » l'efface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brouillon: Option<crate::stock::CarteEnBrouillon>,
}

impl Versement {
    /// L'ETAT VALIDE `fait` EST-IL PARTI dans une DSN qui declare `mois` (la sienne ou une correction, `departs` du contrat
    /// `numero` de `salarie`) ? Le contrat garde sa version quand son versement change : c'est le moment qui le dit, un
    /// depart DSN de `mois` au plus tot a la validation de cet etat. `porteur` : seules les DSN des mois d'avant comptent.
    pub fn declare_par(
        fait: &VersementDeRappels, departs: &crate::departs::Departs, salarie: &droit::contexte::IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois,
        porteur: Option<Mois>,
    ) -> bool {
        let valide = socle::paris::InstantOuJour::from(fait.le);
        departs.de(salarie, numero).iter().any(|d| {
            d.envoi == crate::departs::Envoi::Dsn && d.mois == Some(mois) && porteur.is_none_or(|p| d.par.or(d.mois).is_some_and(|m| m < p)) && d.le >= valide
        })
    }

    /// UNE DSN A-T-ELLE DECLARE CE VERSEMENT DE `mois`, quel qu'en soit l'etat (`declare_par`, sans le moment) ?
    pub fn une_dsn_l_a_declare(departs: &crate::departs::Departs, salarie: &droit::contexte::IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois, porteur: Option<Mois>) -> bool {
        departs
            .de(salarie, numero)
            .iter()
            .any(|d| d.envoi == crate::departs::Envoi::Dsn && d.mois == Some(mois) && porteur.is_none_or(|p| d.par.or(d.mois).is_some_and(|m| m < p)))
    }
}

/// CE QU'UN VERSEMENT DE RAPPELS VALIDE A ECRIT (`Versement::valide`) : ses rappels cotises, le jour et le prelevement a
/// la source de son versement (BOI-IR-PAS-30-10-50, § 1 : « au titre du mois au cours duquel est intervenu le versement
/// du rappel »), et le numero du bulletin qui l'a dit, quand ses documents sont partis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersementDeRappels {
    pub rappels: Vec<RappelCotise>,
    pub date_du_versement: socle::date::Jour,
    pub pas: droit::pas::Versement,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bulletin: Option<crate::numeros::NumeroDeBulletin>,
    /// Le moment de sa validation : ce qu'une DSN partie apres lui a emporte (`Versement::declare_par`).
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub le: socle::paris::Moment,
}

impl VersementDeRappels {
    /// Deux etats valides disent-ils les memes chiffres (ses rappels, son jour, son prelevement) ? Ce qui ne change
    /// qu'eux (le moment, le numero du bulletin) n'est pas une correction.
    pub fn memes_chiffres(&self, autre: &VersementDeRappels) -> bool {
        self.rappels == autre.rappels && self.date_du_versement == autre.date_du_versement && self.pas == autre.pas
    }

    pub fn brut(&self) -> Brut {
        self.rappels.iter().map(|r| r.brut).sum()
    }
    pub fn total_sal(&self) -> CotisationsDuSalarie {
        self.rappels.iter().map(|r| r.total_sal).sum()
    }
    pub fn total_pat(&self) -> CotisationsDeLEmployeur {
        self.rappels.iter().map(|r| r.total_pat).sum()
    }
    pub fn cout_employeur(&self) -> CoutEmployeur {
        self.rappels.iter().map(|r| r.cout_employeur).sum()
    }
    pub fn net_imposable(&self) -> NetImposable {
        RappelCotise::net_imposable_de(&self.rappels)
    }
    pub fn net_a_payer(&self) -> NetAvantImpot {
        RappelCotise::net_a_payer_de(&self.rappels)
    }
    pub fn net_social(&self) -> NetSocial {
        RappelCotise::net_social_de(&self.rappels)
    }
    pub fn net_verse(&self) -> NetDeclareEnDsn {
        self.rappels.iter().map(RappelCotise::net_verse).sum()
    }
    /// Le net paye : le net a payer moins l'impot retenu (`droit::pas::Versement::impot_retenu`).
    pub fn net_paye(&self) -> NetApresImpot {
        self.net_a_payer().apres(self.pas.impot_retenu())
    }
}

impl VersementDeRappels {
    /// LE VERSEMENT EN PAIE DU MOIS `mois`, telle que la lisent les etats, les documents et la DSN : une paie de ce mois
    /// qui ne paie rien d'elle-meme et porte ces rappels et leur prelevement, comme la paie d'un contrat present qui ne
    /// verse que des rappels (`Paie::sans_paie` faux, `Engagement::sans_paie` vrai) ; seul le porteur change. Sa base est
    /// la paie du dernier mois paye du contrat (`contrat` : son salarie, son contrat, ses affiliations), son mois est
    /// `mois`, sa periode le mois entier (le contrat ne le touche pas : les blocs 50, 58 et 78 du versement se datent dans
    /// le mois de la declaration qui le porte, CCH-13 de S21.G00.50.001, `norme-dsn/texte/bloc-S21.G00.50.txt`), et son jour
    /// de versement le sien.
    pub fn en_paie(&self, contrat: &Paie, mois: Mois) -> Paie {
        let mut p = contrat_fini_au_mois(contrat, mois);
        let c = p.ecrire();
        c.engagement.date_paiement = Some(self.date_du_versement);
        c.numero_bulletin = self.bulletin.clone();
        c.rappels = self.rappels.clone();
        c.pas = Some(self.pas.clone());
        p
    }
}

/// LE CONTRAT FINI DE LA PAIE `contrat` (celle de son dernier mois paye) DANS LE MOIS `mois` D'APRES SA FIN : une paie de
/// ce mois qui ne paie rien, ce que le bloc 40 d'une DSN de ce mois lit d'un contrat dont des rappels de salaire se
/// versent (`VersementDeRappels::en_paie` ; la DSN d'un mois ou la carte d'un autre contrat en porte, `dsn::fabriquer`).
/// Sa periode est le mois entier : le contrat ne le touche pas.
pub fn contrat_fini_au_mois(contrat: &Paie, mois: Mois) -> Paie {
    let mut p = contrat.clone();
    let c = p.ecrire();
    c.engagement.mois = mois;
    c.engagement.periode = Some(socle::date::Periode::du_mois(mois));
    c.engagement.lignes = Vec::new();
    c.engagement.dates_travail = Vec::new();
    c.engagement.planning = Vec::new();
    c.engagement.suspensions = Vec::new();
    c.engagement.cachets = socle::grandeurs::Cachets::ZERO;
    c.engagement.jours = socle::grandeurs::Jours::ZERO;
    c.engagement.heures = None;
    c.brut = Brut::ZERO;
    c.base_csg = AssietteDeLaCsg::ZERO;
    c.smic_des_heures = Smic::ZERO;
    c.plafond_urssaf = PlafondDeLaSecuriteSociale::ZERO;
    c.part_abattue_csg = Montant::ZERO;
    c.prevoyance_reintegree = Montant::ZERO;
    c.heures = HeuresRemunerees::ZERO;
    c.lignes = Vec::new();
    c.total_pat = CotisationsDeLEmployeur::ZERO;
    c.total_sal = CotisationsDuSalarie::ZERO;
    c.net_a_payer = NetAvantImpot::ZERO;
    c.net_social = NetSocial::ZERO;
    c.net_imposable = NetImposable::ZERO;
    c.cout_employeur = CoutEmployeur::ZERO;
    c.numero_bulletin = None;
    c.bases = contrat.bases.keys().map(|a| (*a, BaseDeCotisation::nulle(*a))).collect();
    c.remuneration = Vec::new();
    c.reduction_generale = None;
    c.deduction_forfaitaire = None;
    c.avertissements = Vec::new();
    c.salaire_de_base = SalaireDeBase::ZERO;
    c.salaire_retabli = SalaireRetabli::ZERO;
    c.assiette_chomage = AssietteDuChomage::ZERO;
    c.heures_travaillees = HeuresTravaillees::ZERO;
    c.heures_absence = HeuresDAbsence::ZERO;
    c.rappels = Vec::new();
    c.periodes = Vec::new();
    c.pas = None;
    c.conges = None;
    c.conges_avant = None;
    c.compte_du_mois = None;
    p
}

/// Les lignes de cotisation de `avec` moins celles de `sans`, appariees par cotisation, la k-ieme de l'une avec la
/// k-ieme de l'autre ; une ligne de l'une seule s'y prend entiere, de son signe. Le taux reste quand il est le meme des
/// deux cotes : sinon la difference n'est pas la base par un taux.
pub(crate) fn lignes_en_difference(avec: &[LigneCotisation], sans: &[LigneCotisation]) -> R<Vec<LigneCotisation>> {
    let rang = |lignes: &[LigneCotisation], i: usize| lignes[..i].iter().filter(|l| l.id == lignes[i].id).count();
    let trouvee = |lignes: &[LigneCotisation], l: &LigneCotisation, k: usize| lignes.iter().filter(|x| x.id == l.id).nth(k).cloned();
    let meme = |a: Option<Taux>, b: Option<Taux>| a.filter(|_| a == b);
    let mut out = Vec::new();
    for (i, a) in avec.iter().enumerate() {
        let l = match trouvee(sans, a, rang(avec, i)) {
            Some(s) => LigneCotisation {
                base: a.base.moins(s.base)?,
                montant_pat: a.montant_pat - s.montant_pat,
                montant_sal: a.montant_sal - s.montant_sal,
                taux_pat: meme(a.taux_pat, s.taux_pat),
                taux_sal: meme(a.taux_sal, s.taux_sal),
                ..a.clone()
            },
            None => a.clone(),
        };
        out.push(l);
    }
    for (i, s) in sans.iter().enumerate() {
        if trouvee(avec, s, rang(sans, i)).is_none() {
            out.push(LigneCotisation {
                base: s.base.moins(s.base)?.moins(s.base)?,
                montant_pat: Montant::ZERO - s.montant_pat,
                montant_sal: Montant::ZERO - s.montant_sal,
                ..s.clone()
            });
        }
    }
    out.retain(|l| !(l.base.est_nulle() && l.montant_pat.est_nul() && l.montant_sal.est_nul()));
    Ok(out)
}
