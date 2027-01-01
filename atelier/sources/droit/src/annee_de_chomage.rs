use crate::allocation::{ActiviteReprise, Allocation};
use crate::emplois::AnnexeChomage;
use socle::date::{Duree, EnMois, Jour, Periode};
use socle::echec::R;
use socle::grandeurs::{Heures, Jours, Montant, NombreDeMois, NonNul, Par, PlafondDeLaSecuriteSociale, SalaireDeReferenceDuChomage, Smic, Taux};
use socle::mois::{Annee, Mois};

/// CE QUE LA PERSONNE PAIE DE CSG ET DE CRDS sur son allocation, selon son revenu fiscal de reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TauxDeCsg {
    Plein,
    Reduit,
    ExonereDeCsg,
    ExonereDeCsgEtDeCrds,
}

impl TauxDeCsg {
    /// Les deux bouts de ce qu'une allocation peut verser quand la personne ne dit pas son taux.
    pub const FOURCHETTE: [TauxDeCsg; 2] = [TauxDeCsg::Plein, TauxDeCsg::ExonereDeCsgEtDeCrds];

    /// Le taux de CSG que la personne paie, lu dans `c` ; le plein vaut `plein`.
    fn csg(&self, c: &crate::allocation::ContributionsSurLAllocation, plein: Taux) -> Option<Taux> {
        match self {
            TauxDeCsg::Plein => Some(plein),
            TauxDeCsg::Reduit => Some(c.csg_reduite),
            TauxDeCsg::ExonereDeCsg | TauxDeCsg::ExonereDeCsgEtDeCrds => None,
        }
    }

    /// Le taux de CRDS que la personne paie ; le plein vaut `plein`.
    fn crds(&self, plein: Taux) -> Option<Taux> {
        match self {
            TauxDeCsg::Plein | TauxDeCsg::Reduit | TauxDeCsg::ExonereDeCsg => Some(plein),
            TauxDeCsg::ExonereDeCsgEtDeCrds => None,
        }
    }
}

/// Le taux de CSG est une liste fermee.
impl socle::liste::ListeFermee for TauxDeCsg {
    const TOUTES: &'static [TauxDeCsg] = &[TauxDeCsg::Plein, TauxDeCsg::Reduit, TauxDeCsg::ExonereDeCsg, TauxDeCsg::ExonereDeCsgEtDeCrds];

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(match self {
            TauxDeCsg::Plein => "Taux plein (imposable)",
            TauxDeCsg::Reduit => "Taux réduit",
            TauxDeCsg::ExonereDeCsg => "Exonéré de CSG, la CRDS due",
            TauxDeCsg::ExonereDeCsgEtDeCrds => "Exonéré de CSG et de CRDS",
        })
    }
}

/// CE QUE L'OUVERTURE DES DROITS DONNE A L'ANNEE.
#[derive(Debug, Clone)]
pub struct OuvertureDesDroits {
    pub annexe: AnnexeChomage,
    pub allocation: Montant,
    pub salaire_de_reference: SalaireDeReferenceDuChomage,
    pub heures: Heures,
    pub fin: Jour,
    pub anniversaire: Option<Jour>,
    pub salaires_de_la_periode: Option<Montant>,
    pub jours_travailles: Option<Jours>,
    pub smic_horaire: Option<Par<Smic, Heures>>,
    pub csg: Option<TauxDeCsg>,
}

/// LE TRAVAIL D'UN MOIS DE L'ANNEE.
#[derive(Debug, Clone)]
pub struct TravailDuMois {
    pub mois: Mois,
    pub heures: Heures,
    pub salaire: Option<Montant>,
}

/// L'ALLOCATION D'UN JOUR PAYE.
#[derive(Debug, Clone, PartialEq)]
pub struct AllocationDuJour {
    pub brute: Montant,
    pub salaire_journalier_moyen: Par<Montant, Jours>,
    pub participation: Montant,
}

impl AllocationDuJour {
    /// L'allocation d'un jour telle qu'on la dit.
    pub fn apres_participation(&self) -> Montant {
        self.brute - self.participation
    }

    /// Ce que valent les jours payes `jours` a l'allocation d'un jour telle qu'on la dit, au centime.
    pub fn pour_les_jours(&self, jours: Jours) -> Montant {
        (chaque_jour(self.apres_participation()) * jours).au_centime()
    }
}

/// UNE FRANCHISE, quand elle se compte.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FranchiseComptee {
    pub jours: Jours,
    pub par_mois: Jours,
}

/// LA FRANCHISE DE SALAIRES, comptee.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FranchiseDeSalairesComptee {
    pub franchise: FranchiseComptee,
    pub smic_mensuel: Smic,
    pub smic_journalier: Smic,
}

/// CE QUI MANQUE A L'ANNEE pour se compter entiere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManqueDeLAnnee {
    JoursTravailles,
    SalairesDeLaPeriode,
    Smic,
    DelaiDAttente,
    SalaireDuMois(Mois),
    PlafondDeLAnnee(Annee),
}

/// UN MOIS DE L'ANNEE.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiviteIndemnisee {
    pub heures: Heures,
    pub jours_de_travail: Jours,
    pub retires: Jours,
    pub indemnisables: Jours,
}

/// LE PLAFOND DU CUMUL D'UN MOIS.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlafondDuCumul {
    NeJouePas,
    SousLePlafond(Montant),
    Plafonne(Montant),
    Inconnu,
}

/// UN MOIS DE L'ANNEE D'INDEMNISATION.
#[derive(Debug, Clone, PartialEq)]
pub struct MoisDeChomage {
    pub mois: Mois,
    pub activite: ActiviteIndemnisee,
    pub delai: Jours,
    pub conges: Jours,
    pub franchise_salaires: Jours,
    pub jours_payes: Jours,
    pub brute: Montant,
    pub participation: Montant,
    pub contributions: Montant,
    /// Ce que la CSG et la CRDS prennent a chacun de ses jours.
    pub contributions_du_jour: Montant,
    pub versee: Montant,
    pub cumul: PlafondDuCumul,
    pub salaire: Option<Montant>,
}

/// L'ANNEE D'INDEMNISATION.
#[derive(Debug, Clone, PartialEq)]
pub struct AnneeDeChomage {
    pub periode: Periode,
    pub jour: AllocationDuJour,
    pub delai: Option<Jours>,
    pub conges: Option<FranchiseComptee>,
    pub salaires: Option<FranchiseDeSalairesComptee>,
    pub mois: Vec<MoisDeChomage>,
    pub jours_payes: Jours,
    pub brute: Montant,
    pub participation: Montant,
    pub contributions: Montant,
    pub versee: Montant,
    pub manques: Vec<ManqueDeLAnnee>,
}

impl MoisDeChomage {
    /// L'allocation du mois telle qu'on la dit.
    pub fn apres_participation(&self) -> Montant {
        self.brute - self.participation
    }
}

impl AnneeDeChomage {
    /// L'allocation de l'annee telle qu'on la dit.
    pub fn apres_participation(&self) -> Montant {
        self.brute - self.participation
    }

    /// Les jours de l'annee.
    pub fn jours(&self) -> Jours {
        Jours::du_compte(socle::compte::Compte::de(self.periode.jours()))
    }

    /// Le salaire brut de ses mois, quand chaque mois travaille le dit.
    pub fn salaires(&self) -> Option<Montant> {
        self.mois.iter().try_fold(Montant::ZERO, |total, m| match (m.activite.heures.est_nul(), m.salaire) {
            (true, _) => Some(total),
            (false, Some(s)) => Some(total + s),
            (false, None) => None,
        })
    }
}

fn chaque_jour(allocation: Montant) -> Par<Montant, Jours> {
    allocation.par(NonNul::une())
}

/// LE PLAFOND MENSUEL DE LA SECURITE SOCIALE QUE L'ANNEE `an` PREND.
pub fn plafond_mensuel_livre(an: Annee) -> R<Option<PlafondDeLaSecuriteSociale>> {
    Ok(crate::contexte::socle_livre_au(&an.premier_jour())?.ok().map(|s| s.plafond_securite_sociale.mensuel()))
}

/// LA PARTICIPATION RETRAITE D'UN JOUR sur l'allocation brute `allocation` de l'annexe `annexe`.
pub fn participation_retraite(t: &Allocation, annexe: AnnexeChomage, salaire: SalaireDeReferenceDuChomage, heures: Heures, allocation: Montant) -> R<(Par<Montant, Jours>, Montant, Montant)> {
    let a = t.activite(annexe);
    let jours = a.heures_par_jour.combien_font(heures).ok_or_else(|| socle::fichiers::absent("heures_par_jour"))?;
    let sjm = match NonNul::de(jours) {
        Some(jours) => salaire.montant().par(jours),
        None => return Err(socle::refus!("le salaire journalier moyen ne se calcule pas : aucune heure travaillée")),
    };
    let due = sjm.fois_taux(t.participation.taux) * Jours::UN;
    let apres = (allocation - due).max(t.aj_minimale.montant).min(allocation);
    Ok((sjm, allocation - apres, apres))
}

/// L'ALLOCATION D'UN JOUR PAYE.
pub fn allocation_du_jour(t: &Allocation, o: &OuvertureDesDroits) -> R<AllocationDuJour> {
    let (sjm, participation, _) = participation_retraite(t, o.annexe, o.salaire_de_reference, o.heures, o.allocation)?;
    Ok(AllocationDuJour { brute: o.allocation, salaire_journalier_moyen: sjm, participation })
}

/// LA CSG ET LA CRDS QUE PREND UN JOUR verse ce jour-la.
fn contributions_d_un_jour(t: &Allocation, o: &OuvertureDesDroits, verse_le: Jour) -> R<Montant> {
    let c = &t.contributions;
    let retenues = crate::grammaire::calculs()?.retenues_d_un_revenu_de_remplacement(crate::grammaire::RevenuDeRemplacement::Chomage, verse_le)?;
    let assiette = (o.allocation - o.allocation.fois_taux(c.abattement)).au_centime();
    // Ce qu'une contribution prend.
    let prise = |taux: Option<Taux>, base: Montant| -> Montant {
        match taux {
            Some(x) => assiette.fois_taux(x).au_centime().min((base - c.plancher).max(Montant::ZERO)),
            None => Montant::ZERO,
        }
    };
    Ok(match (o.csg, c.jouent(o.allocation)) {
        (_, false) => Montant::ZERO,
        (Some(taux), true) => {
            let csg = prise(taux.csg(c, retenues.csg), o.allocation);
            csg + prise(taux.crds(retenues.crds), o.allocation - csg)
        }
        (None, true) => return Err(socle::fichiers::absent("le taux de CSG de la personne")),
    })
}

/// LES JOURS DE TRAVAIL QUE FONT LES HEURES `heures` sous l'activite `a`.
fn jours_de_travail(a: &ActiviteReprise, heures: Heures) -> R<Jours> {
    a.heures_par_jour.combien_font(heures).ok_or_else(|| socle::fichiers::absent("heures_par_jour"))
}

/// UN MOIS DE `jours_du_mois` JOURS OU L'ON TRAVAILLE `heures`.
pub fn activite_du_mois(t: &Allocation, annexe: AnnexeChomage, jours_du_mois: Jours, heures: Heures) -> R<ActiviteIndemnisee> {
    let a = t.activite(annexe);
    let jt = jours_de_travail(a, heures)?;
    let retires = jt * a.coefficient.nombre();
    let au_dela_du_seuil = a.jours_sans_allocation.retient(jt);
    let indemnisables = match au_dela_du_seuil {
        true => Jours::ZERO,
        false => (jours_du_mois - retires).max(Jours::ZERO),
    };
    Ok(ActiviteIndemnisee { heures, jours_de_travail: jt, retires, indemnisables })
}

/// LES JOURS TRAVAILLES D'UN MOIS QU'AUCUNE AEM NE DIT, ENVIRON.
pub fn jours_travailles_environ(t: &Allocation, annexe: AnnexeChomage, heures: Heures) -> R<Jours> {
    Ok(t.franchise_conges.arrondi.de(jours_de_travail(t.activite(annexe), heures)?))
}

/// LA FRANCHISE DE CONGES PAYES pour `jours_travailles` jours de la periode.
fn franchise_de_conges(t: &Allocation, jours_travailles: Jours) -> R<FranchiseComptee> {
    let f = &t.franchise_conges;
    let par_jour_travaille = NonNul::de(f.par_jours_travailles).map(|n| f.jours_de_conges.par(n)).ok_or_else(|| socle::fichiers::absent("par_jours_travailles"))?;
    let jours = f.arrondi.de(par_jour_travaille * jours_travailles).min(f.plafond);
    let par_mois = if f.seuil_du_forfait.retient(jours) { f.forfait } else { f.forfait_au_dela };
    Ok(FranchiseComptee { jours, par_mois })
}

/// LA FRANCHISE DE SALAIRES.
fn franchise_de_salaires(t: &Allocation, salaires: Montant, sjm: Par<Montant, Jours>, smic: Par<Smic, Heures>, mois: Duree<EnMois>) -> R<FranchiseDeSalairesComptee> {
    let f = &t.franchise_salaires;
    let par_semaine = f.heures_par_semaine;
    let smic_mensuel = crate::contrat_d_apprentissage::smic_mensuel(smic)?;
    let smic_journalier = (smic * par_semaine * Par::d_une_semaine()).au_centime();
    let absent = || socle::fichiers::absent("le SMIC de la franchise de salaires");
    let des_salaires = salaires.rapportee_a(smic_mensuel.montant()).ok_or_else(absent)?.en_coefficient();
    let du_sjm = sjm.sur(smic_journalier.montant().fois_part(f.smic_journaliers.nombre())).ok_or_else(absent)?.en_coefficient();
    let jours = f.arrondi.de((Jours::UN * (des_salaires * du_sjm) - f.jours_deduits).max(Jours::ZERO));
    let sur = NonNul::de(mois.min(f.mois_de_repartition).en_nombre()).ok_or_else(|| socle::fichiers::absent("les mois civils de l'indemnisation"))?;
    let par_mois = f.arrondi_du_mois.de(jours.par(sur) * NombreDeMois::UN);
    Ok(FranchiseDeSalairesComptee { franchise: FranchiseComptee { jours, par_mois }, smic_mensuel, smic_journalier: smic_journalier * Jours::UN })
}

/// CE QUE PREND UNE DEDUCTION de jours `du` sur les jours `j` qui restent au mois.
fn prendre(j: &mut Jours, du: Jours) -> Jours {
    let pris = (*j).min(du);
    *j -= pris;
    pris
}

pub fn date_anniversaire(fin: Jour) -> R<Jour> {
    fin.apres(crate::allocation::allocation()?.date_anniversaire.apres)
}

/// LE DEBUT DE L'ANNEE ET SON DELAI D'ATTENTE.
fn debut_et_delai(t: &Allocation, o: &OuvertureDesDroits) -> R<(Jour, Option<Jours>)> {
    let lendemain_de_la_fin = o.fin.lendemain()?;
    Ok(match o.anniversaire {
        None => (lendemain_de_la_fin, Some(t.delai_d_attente.jours)),
        Some(da) if da >= o.fin => (da.lendemain()?, Some(Jours::ZERO)),
        Some(da) => match date_anniversaire(da)? < lendemain_de_la_fin {
            true => (lendemain_de_la_fin, Some(t.delai_d_attente.jours)),
            false => (lendemain_de_la_fin, None),
        },
    })
}

/// L'ANNEE D'INDEMNISATION de l'ouverture `o`.
pub fn annee(t: &Allocation, o: &OuvertureDesDroits, travail: &[TravailDuMois], pmss: &dyn Fn(Annee) -> R<Option<PlafondDeLaSecuriteSociale>>) -> R<Option<AnneeDeChomage>> {
    let (debut, delai_total) = debut_et_delai(t, o)?;
    let fin = date_anniversaire(o.fin)?;
    if debut > fin {
        return Ok(None);
    }
    let periode = Periode::du_au(debut, fin)?;
    let mois = periode.mois();
    let jour = allocation_du_jour(t, o)?;
    let mut manques = Vec::new();
    if delai_total.is_none() {
        manques.push(ManqueDeLAnnee::DelaiDAttente);
    }
    let conges = match o.jours_travailles {
        Some(j) => Some(franchise_de_conges(t, j)?),
        None => {
            manques.push(ManqueDeLAnnee::JoursTravailles);
            None
        }
    };
    let salaires = match (o.salaires_de_la_periode, o.smic_horaire) {
        (Some(s), Some(smic)) => Some(franchise_de_salaires(t, s, jour.salaire_journalier_moyen, smic, Duree::du_nombre_de(&mois))?),
        (None, _) => {
            manques.push(ManqueDeLAnnee::SalairesDeLaPeriode);
            None
        }
        (Some(_), None) => {
            manques.push(ManqueDeLAnnee::Smic);
            None
        }
    };
    // Ce qui reste de chaque deduction, et pour une franchise ce que les mois precedents n'ont pas pris.
    let mut delai = delai_total;
    let mut cp = conges.map(|f| (f.jours, Jours::ZERO));
    let mut fs = salaires.map(|f| (f.franchise.jours, Jours::ZERO));
    let mut out = Vec::new();
    for (k, m) in mois.iter().enumerate() {
        let dans = match Periode::du_mois(*m).croise(&periode) {
            Some(p) => p,
            None => continue,
        };
        let du_mois: Vec<&TravailDuMois> = travail.iter().filter(|x| x.mois == *m).collect();
        let heures: Heures = du_mois.iter().map(|x| x.heures).sum();
        let salaire = du_mois.iter().try_fold(Montant::ZERO, |total, x| x.salaire.map(|s| total + s));
        // L'activite, et l'allocation a verser.
        let activite = activite_du_mois(t, o.annexe, Jours::du_compte(socle::compte::Compte::de(dans.jours())), heures)?;
        let mut jours = activite.indemnisables;
        let mut a_verser = (chaque_jour(jour.brute) * jours).au_centime();
        // Le plafond du cumul.
        let cumul = match (heures.est_nul() || a_verser.est_nul(), salaire) {
            (true, _) => PlafondDuCumul::NeJouePas,
            (false, None) => {
                manques.push(ManqueDeLAnnee::SalaireDuMois(*m));
                PlafondDuCumul::Inconnu
            }
            (false, Some(s)) => match pmss(m.annee())? {
                None => {
                    if !manques.contains(&ManqueDeLAnnee::PlafondDeLAnnee(m.annee())) {
                        manques.push(ManqueDeLAnnee::PlafondDeLAnnee(m.annee()));
                    }
                    PlafondDuCumul::Inconnu
                }
                Some(p) => {
                    let plafond = t.activite_reprise.cumul.plafonds_mensuels.le_montant(p.montant()).au_centime();
                    match s + a_verser > plafond {
                        false => PlafondDuCumul::SousLePlafond(plafond),
                        true => {
                            a_verser = (plafond - s).max(Montant::ZERO);
                            let payes = chaque_jour(jour.brute).combien_font(a_verser).ok_or_else(|| socle::fichiers::absent("l'allocation journalière"))?;
                            jours = t.activite_reprise.cumul.arrondi.de(payes);
                            PlafondDuCumul::Plafonne(plafond)
                        }
                    }
                }
            },
        };
        // Le delai d'attente, puis les franchises.
        let pris_delai = match &mut delai {
            Some(reste) => {
                let pris = prendre(&mut jours, *reste);
                *reste -= pris;
                pris
            }
            None => Jours::ZERO,
        };
        let forfait_cp = conges.map(|f| f.par_mois);
        let part_cp = match (&cp, forfait_cp) {
            (Some((reste, reliquat)), Some(forfait)) => forfait.min(*reste - *reliquat),
            _ => Jours::ZERO,
        };
        // Apres les premiers mois de la repartition, ce qui reste de la franchise de salaires est du entier.
        let part_fs = match (&fs, salaires) {
            (Some((reste, reliquat)), Some(f)) => match k < t.franchise_salaires.mois_de_repartition.compte().combien() {
                true => f.franchise.par_mois.min(*reste - *reliquat),
                false => *reste - *reliquat,
            },
            _ => Jours::ZERO,
        };
        let cp_du_mois = prendre(&mut jours, part_cp);
        let fs_du_mois = prendre(&mut jours, part_fs);
        // Une franchise qui ne se compte pas ne prend rien.
        let cp_reliquat = match cp {
            Some((_, reliquat)) => prendre(&mut jours, reliquat),
            None => Jours::ZERO,
        };
        let fs_reliquat = match fs {
            Some((_, reliquat)) => prendre(&mut jours, reliquat),
            None => Jours::ZERO,
        };
        if let Some((reste, reliquat)) = &mut cp {
            *reste -= cp_du_mois + cp_reliquat;
            *reliquat = *reliquat - cp_reliquat + (part_cp - cp_du_mois);
        }
        if let Some((reste, reliquat)) = &mut fs {
            *reste -= fs_du_mois + fs_reliquat;
            *reliquat = *reliquat - fs_reliquat + (part_fs - fs_du_mois);
        }
        let jours_payes = jours;
        let brute = (chaque_jour(jour.brute) * jours_payes).au_centime().min(a_verser);
        // Ce que chaque jour paye retient, jamais plus que ce que le mois verse.
        let participation = (chaque_jour(jour.participation) * jours_payes).au_centime().min(brute);
        let apres = brute - participation;
        let contributions_du_jour = contributions_d_un_jour(t, o, t.paiement.terme_echu.d_un_mois(*m))?;
        let contributions = (chaque_jour(contributions_du_jour) * jours_payes).au_centime().min(apres);
        let versee = apres - contributions;
        out.push(MoisDeChomage {
            mois: *m,
            activite,
            delai: pris_delai,
            conges: cp_du_mois + cp_reliquat,
            franchise_salaires: fs_du_mois + fs_reliquat,
            jours_payes,
            brute,
            participation,
            contributions,
            contributions_du_jour,
            versee,
            cumul,
            salaire: if heures.est_nul() { None } else { salaire },
        });
    }
    let jours_payes = out.iter().map(|m| m.jours_payes).sum();
    let brute = out.iter().map(|m| m.brute).sum();
    let participation = out.iter().map(|m| m.participation).sum();
    let contributions = out.iter().map(|m| m.contributions).sum();
    let versee = out.iter().map(|m| m.versee).sum();
    Ok(Some(AnneeDeChomage {
        periode,
        jour,
        delai: delai_total,
        conges,
        salaires,
        mois: out,
        jours_payes,
        brute,
        participation,
        contributions,
        versee,
        manques,
    }))
}
