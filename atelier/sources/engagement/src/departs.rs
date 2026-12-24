//! CE QUI EST PARTI, tel que la couche des envois le dit a l'engagement. L'engagement ne lit pas le journal des envois :
//! il est du cote des envois, au-dessus de lui. Le moteur lit le journal (`envois::journal::departs`) et passe a chaque
//! fonction de l'engagement qui en a besoin ce qui est parti de chaque engagement (la cle de la fiche de son salarie et
//! son numero de contrat), et sur quelle version (`Depart`). L'engagement s'en sert pour savoir ce qui est fige (les
//! documents d'un mois partis), quand garder une version datee, et ce qui est a refaire (`etats::a_refaire`).

use std::collections::BTreeMap;

use droit::contexte::IdSalarie;
use socle::mois::Mois;

use crate::numeros::NumeroContrat;

/// Ce qui part d'un engagement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Envoi {
    /// Un papier a signer : le contrat (a la signature ou imprime pour une remise en main propre), le contrat refait qui
    /// annule et remplace celui qui est parti, ou un avenant.
    Contrat,
    /// La declaration prealable a l'embauche.
    Dpae,
    /// Les documents d'un mois au salarie (bulletin, certificat Conges Spectacles, AER).
    Documents,
    /// La DSN mensuelle d'un mois.
    Dsn,
    /// Un signalement d'evenement (DSN de nature 04, 05, 07 ou 08 : arret, reprise, fin de contrat) qui cite son contrat.
    Signalement,
}

/// Un depart : quoi, pour quel mois (documents et DSN), sur quelle version de l'engagement, et quand. Un papier a signer
/// parti sur une version dite y est aussi (`Envoi::Contrat`) : la version qu'il emporte se garde ; ce qu'il en est de sa
/// signature, c'est son `Papier` qui le dit.
#[derive(Debug, Clone)]
pub struct Depart {
    pub envoi: Envoi,
    pub mois: Option<Mois>,
    /// Le mois de la DSN qui a declare `mois` quand ce n'est pas la sienne : la correction d'un mois passe, portee par la
    /// DSN d'un mois suivant. `None` : la DSN du mois lui-meme.
    pub par: Option<Mois>,
    /// Le numero de l'avenant quand ce qui est parti est un avenant au contrat, pas le contrat.
    pub avenant: Option<crate::numeros::NumeroDAvenant>,
    pub version: crate::stock::VersionDeLEngagement,
    pub le: socle::paris::InstantOuJour,
}

/// UN PAPIER PARTI A SIGNER (le contrat, le contrat refait, un avenant), tel que la seule lecture du journal le dit
/// (`envois::journal`) : ce que la seule decision sur les papiers d'un engagement lit (`etats::etat_des_papiers`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Papier {
    /// Le numero de l'avenant ; `None` : le contrat (ou celui qui l'a refait).
    pub avenant: Option<crate::numeros::NumeroDAvenant>,
    /// Quand il est revenu signe : le dernier mot que sa ligne du journal en garde ; `None` : pas signe, ou la mention
    /// retiree.
    pub signe: Option<socle::paris::Moment>,
    /// Parti par courriel ; sinon remis en main propre.
    pub par_courriel: bool,
    /// La version de l'engagement sur laquelle il est parti. `None` : une ancienne ligne du journal l'a fait partir sans
    /// la dire ; il reste un papier parti (il peut revenir signe), mais ce qu'il a dit ne se compare pas.
    pub version: Option<crate::stock::VersionDeLEngagement>,
    pub le: socle::paris::InstantOuJour,
    /// Le rang de sa ligne au journal des envois, ou se lit ce qu'il est (son fichier, son code, ses modifications).
    pub ligne: usize,
}

/// Ce qui est parti, engagement par engagement : `(cle du salarie, numero du contrat)`.
#[derive(Debug, Clone, Default)]
pub struct Departs {
    par_engagement: std::sync::Arc<BTreeMap<(IdSalarie, NumeroContrat), Vec<Depart>>>,
    papiers: std::sync::Arc<BTreeMap<(IdSalarie, NumeroContrat), Vec<Papier>>>,
    /// Les contrats dont un avenant est parti sans dire son numero : il n'est ni le contrat, ni un avenant qu'on
    /// sache placer parmi ses papiers.
    avenants_sans_numero: std::sync::Arc<std::collections::BTreeSet<(IdSalarie, NumeroContrat)>>,
    /// Les mois dont la DSN est partie en disant ce qu'elle emporte, meme rien : une DSN sans salarie n'est le depart
    /// d'aucun engagement, et son mois est declare.
    dsn_du_mois: std::sync::Arc<std::collections::BTreeSet<Mois>>,
}

impl Departs {
    /// Les mois dont une DSN partie declare un engagement (sans salarie : `dsn_partie`).
    pub fn mois_aux_engagements_declares(&self) -> std::collections::BTreeSet<Mois> {
        self.par_engagement.values().flatten().filter(|d| d.envoi == Envoi::Dsn).filter_map(|d| d.mois).collect()
    }

    /// Note que la DSN de `mois` est partie : seul `envois::journal` le fait, en lisant le journal.
    pub fn noter_dsn(&mut self, mois: Mois) {
        std::sync::Arc::make_mut(&mut self.dsn_du_mois).insert(mois);
    }

    /// La DSN de `mois` est-elle partie, avec ou sans salarie ?
    pub fn dsn_partie(&self, mois: Mois) -> bool {
        self.dsn_du_mois.contains(&mois)
    }

    /// Note un depart de l'engagement du salarie `cle` au numero `numero`.
    pub fn noter(&mut self, cle: &IdSalarie, numero: &NumeroContrat, d: Depart) {
        std::sync::Arc::make_mut(&mut self.par_engagement).entry((cle.clone(), numero.clone())).or_default().push(d);
    }

    /// Note un papier parti a signer du contrat du salarie `cle` au numero `numero` : seul `envois::journal` le fait,
    /// en lisant le journal.
    pub fn noter_papier(&mut self, cle: &IdSalarie, numero: &NumeroContrat, p: Papier) {
        std::sync::Arc::make_mut(&mut self.papiers).entry((cle.clone(), numero.clone())).or_default().push(p);
    }

    /// Note qu'un avenant au contrat du salarie `cle` au numero `numero` est parti sans dire son numero : seul
    /// `envois::journal` le fait, en lisant le journal.
    pub fn noter_avenant_sans_numero(&mut self, cle: &IdSalarie, numero: &NumeroContrat) {
        std::sync::Arc::make_mut(&mut self.avenants_sans_numero).insert((cle.clone(), numero.clone()));
    }

    /// Un avenant a ce contrat est-il parti sans dire son numero ?
    pub fn avenant_sans_numero(&self, cle: &IdSalarie, numero: &NumeroContrat) -> bool {
        self.avenants_sans_numero.contains(&(cle.clone(), numero.clone()))
    }

    /// Les departs de cet engagement, dans l'ordre ou ils sont partis.
    pub fn de(&self, cle: &IdSalarie, numero: &NumeroContrat) -> &[Depart] {
        match self.par_engagement.get(&(cle.clone(), numero.clone())) {
            Some(d) => d,
            None => &[],
        }
    }

    /// Les papiers partis a signer de ce contrat, dans l'ordre du journal.
    pub fn papiers(&self, cle: &IdSalarie, numero: &NumeroContrat) -> &[Papier] {
        match self.papiers.get(&(cle.clone(), numero.clone())) {
            Some(p) => p,
            None => &[],
        }
    }

    /// Les engagements dont quelque chose est parti (un papier a signer compris) : `(cle du salarie, numero)`.
    pub fn engagements(&self) -> impl Iterator<Item = (&IdSalarie, &NumeroContrat)> {
        let mut cles: Vec<&(IdSalarie, NumeroContrat)> = self.par_engagement.keys().chain(self.papiers.keys()).chain(self.avenants_sans_numero.iter()).collect();
        cles.sort();
        cles.dedup();
        cles.into_iter().map(|(c, n)| (c, n))
    }
}
