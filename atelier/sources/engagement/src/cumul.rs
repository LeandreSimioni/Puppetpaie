//! Ce que la compagnie a declare, pour les cumuls des annexes 8 et 10 (`droit::cumul`) : les engagements importes, puis les
//! paies de ses engagements, une ligne declaree (`Declare`) par paie d'intermittent.


use crate::calcul::Paie;
use droit::contexte::Contexte;
use droit::cumul::Declare;
use socle::echec::R;
use socle::grandeurs::Heures;
use socle::mois::Mois;

/// La part d'enseignement de lignes de paie, en heures entieres : les rubriques dont le catalogue dit
/// `compte_pour = ouverture_des_droits`.
fn heures_enseignement(ctx: &Contexte, lignes: &[crate::LignePaie]) -> R<Heures> {
    let mut heures = Heures::ZERO;
    for l in lignes {
        let r = droit::catalogue::rubrique(&ctx.racine, l.rubrique(), &ctx.lue_au)?;
        if r.compte_pour != droit::catalogue::ComptePour::OuvertureDesDroits {
            continue;
        }
        // Le signe porte aussi sur les heures, comme au calcul (`calcul::lignes_brut`) : une ligne « - » en retire.
        heures += r.sens.de(l.heures_comptees(r.unite, r.heures_par_unite(l.heures()))?);
    }
    Ok(heures.entieres())
}

// ------------------------------------------------------------------- lecture

/// Ce que les contrats importes declarent, et ceux qui ne se comptent pas, chacun avec son salarie et la phrase qui le dit.
type Importes = (Vec<Declare>, Vec<(droit::contexte::IdSalarie, String)>);

/// Les contrats que l'import atteste (`importe::contrats_lus` : une AEM, un bulletin, un certificat), sauf ceux des
/// permanents, qui n'ouvrent aucun droit. Vide tant qu'on n'a rien importe. Un contrat dont l'engagement n'a pas de bornes
/// ne se compte pas : rien ne le situe. Un contrat dont la piece ne dit pas ses heures, ses cachets ou son brut ne se
/// compte pas non plus (une valeur non dite ne compte pas zero), et se dit, comme sur la page des droits
/// (`routes::accueil::droits_des_pieces`) : le certificat Congés Spectacles ne dit pas les heures, ni, d'un artiste, si
/// son nombre compte des cachets ou des jours (`routes::importation::bulletins::contrat_du_certificat`). Un contrat dont
/// le metier ne se lit pas ne se compte pas non plus, et se dit.
fn lire_importes(ctx: &Contexte) -> R<Importes> {
    let mut out = Vec::new();
    let mut non_comptes = Vec::new();
    for i in crate::importe::tous(&ctx.racine)?.into_iter().filter(|i| !i.permanent()) {
        let Some(c) = i.contrat_lu()? else { continue };
        let Some(contrat) = c.periode else { continue };
        // Un contrat qui continue ici : ce que les pieces attestent s'arrete a son dernier mois verse, la suite est
        // dans les paies de ce logiciel.
        let periode = match (i.continue_apres(), contrat.fermee()) {
            (Some(dernier), _) => contrat.sans_fin().fermee_au(dernier.dernier_jour())?,
            (None, Some(p)) => p,
            (None, None) => continue,
        };
        // Une piece d'intermittent atteste ses heures, ses cachets et son brut (l'AEM, le bulletin, le certificat :
        // `import`) ; les heures d'enseignement, seulement celles qu'elle distingue. Ses jours, les droits ne les lisent pas.
        let a = &c.contrat;
        let (Some(heures), Some(cachets), Some(brut)) = (a.heures, a.cachets, a.brut) else {
            let quoi: Vec<&str> = [(a.heures.is_none(), "ses heures"), (a.cachets.is_none(), "ses cachets"), (a.brut.is_none(), "son brut")]
                .into_iter()
                .filter_map(|(manque, quoi)| manque.then_some(quoi))
                .collect();
            let piece = match a.atteste_par {
                crate::importe::Attestation::Aem => "son AEM",
                crate::importe::Attestation::Bulletin => "son bulletin",
                crate::importe::Attestation::Certificat => "son certificat Congés Spectacles",
            };
            non_comptes.push((
                c.salarie.clone(),
                format!("Le contrat du {} au {} ne compte pas : {} ne dit pas {}.", periode.debut().jj_mm_aaaa(), periode.fin().jj_mm_aaaa(), piece, quoi.join(" ni ")),
            ));
            continue;
        };
        // L'annexe du metier de son dernier avenant (`carte::metier_de`) ; aucune s'il n'en dit pas. Un metier qui ne se
        // lit pas (un metier cree absent des metiers de la compagnie, leur fichier illisible) ne ferme pas les droits de
        // tous : ce contrat ne compte pas, et sa phrase dit pourquoi, sur son salarie ; une autre panne remonte.
        let annexe = match crate::carte::metier_de(i.objet())?.map(|m| m.metier(&ctx.racine)).transpose() {
            Ok(m) => m.map(|m| m.annexe()),
            Err(e) if matches!(e.classe, Some(socle::echec::Classe::Manque | socle::echec::Classe::Illisible)) => {
                non_comptes.push((c.salarie.clone(), format!("Le contrat du {} au {} ne compte pas : {}", periode.debut().jj_mm_aaaa(), periode.fin().jj_mm_aaaa(), e.phrase)));
                continue;
            }
            Err(e) => return Err(e),
        };
        out.push(Declare {
            salarie: c.salarie.clone(),
            debut: Some(periode.debut()),
            fin: periode.fin(),
            heures,
            cachets,
            brut: Some(brut),
            heures_enseignement: a.heures_enseignement.into_iter().sum(),
            heures_formation: Heures::ZERO,
            employeur: droit::cumul::EmployeurDeLaLigne::LaCompagnie,
            annexe,
        });
    }
    Ok((out, non_comptes))
}

/// Une ligne declaree par paie d'intermittent (les permanents n'ouvrent aucun droit).
fn engagement_de_paie(ctx: &Contexte, p: &Paie) -> R<Option<Declare>> {
    let e = &p.engagement;
    if e.sans_paie() || e.nat()?.mensuelle() {
        return Ok(None);
    }
    // Un engagement sans heures n'en declare aucune.
    let heures = e.heures.into_iter().map(Heures::entieres).sum::<Heures>();
    let periode = e.periode_payee()?;
    Ok(Some(Declare {
        salarie: p.salarie.id.clone(),
        debut: Some(periode.debut()),
        fin: periode.fin(),
        heures,
        cachets: e.cachets,
        brut: Some(p.brut),
        heures_enseignement: heures_enseignement(ctx, &e.lignes)?.min(heures),
        heures_formation: Heures::ZERO,
        employeur: droit::cumul::EmployeurDeLaLigne::LaCompagnie,
        // L'annexe du metier de la paie, tel qu'elle l'a lu a son calcul (`SalarieDuContrat::metier_de_la_paie` : celui de
        // la carte, sinon celui du code declare) : un metier cree retire depuis ne la change pas ; aucune s'il n'y en a pas.
        annexe: p.salarie.metier_de_la_paie()?.map(|m| m.annexe()),
    }))
}

/// CE QUE LA COMPAGNIE A DECLARE, LU UNE FOIS POUR UN GESTE QUI EN TIRE PLUSIEURS CUMULS (les bulletins d'un envoi) : les
/// engagements importes, et les paies ecrites des engagements valides des salaries `salaries` (leurs cles ; `None` :
/// tous) dans chaque mois saisi jusqu'a `jusqu_au` (les mois d'apres ne se lisent pas : un mois passe ne depend pas des
/// suivants). Chaque mois se lit dans les paies ecrites de ses engagements valides (`etats::validees_du_mois`) : ce qui
/// est en saisie n'est pas paye, il n'entre dans aucun cumul. Un mois se lit la premiere fois qu'un cumul le demande, et
/// une seule fois.
pub struct Passe<'a> {
    ctx: &'a Contexte,
    jusqu_au: Option<Mois>,
    salaries: Option<std::collections::BTreeSet<droit::contexte::IdSalarie>>,
    departs: &'a crate::departs::Departs,
    importes: std::cell::RefCell<Option<Importes>>,
    lus: std::cell::RefCell<std::collections::BTreeMap<Mois, Vec<Declare>>>,
}

impl<'a> Passe<'a> {
    pub fn lire(
        ctx: &'a Contexte,
        jusqu_au: Option<Mois>,
        salaries: Option<std::collections::BTreeSet<droit::contexte::IdSalarie>>,
        departs: &'a crate::departs::Departs,
    ) -> Passe<'a> {
        Passe { ctx, jusqu_au, salaries, departs, importes: Default::default(), lus: Default::default() }
    }

    /// TOUT ce que la compagnie a declare, trie par (debut, fin, salarie) : les engagements importes, puis les paies.
    /// `paies_courantes` : les paies d'un mois deja lues par l'appelant ; elles remplacent celles de leur mois. Un mois a
    /// la fois importe et saisi compte les deux : un engagement importe ne touche aucun mois de la saisie
    /// (`stock::Objet::couvre`), aucune paie d'ici ne le declare une seconde fois.
    pub fn engagements(&self, paies_courantes: Option<&[Paie]>) -> R<Vec<Declare>> {
        let ctx = self.ctx;
        self.lire_importes()?;
        let mut groupes: Vec<(Mois, Vec<Declare>)> = Vec::new();
        for p in paies_courantes.into_iter().flatten() {
            let mois = p.engagement.mois;
            let i = match groupes.iter().position(|(m, _)| *m == mois) {
                Some(i) => i,
                None => {
                    groupes.push((mois, Vec::new()));
                    groupes.len() - 1
                }
            };
            if let Some(e) = engagement_de_paie(ctx, p)? {
                groupes[i].1.push(e);
            }
        }
        for stem in crate::stock::mois_saisis(&ctx.racine)? {
            if groupes.iter().any(|(m, _)| *m == stem) || self.jusqu_au.is_some_and(|j| stem > j) {
                continue;
            }
            if let Some(es) = self.lus.borrow().get(&stem) {
                groupes.push((stem, es.clone()));
                continue;
            }
            let sien = |v: &crate::etats::Valide| self.salaries.as_ref().is_none_or(|s| v.objet().carte().salarie.as_ref().is_some_and(|c| s.contains(c)));
            let mut es = Vec::new();
            if let Some((_, paies)) = crate::etats::validees_du_mois_parmi(ctx, stem, self.departs, &sien)? {
                for p in &paies {
                    if let Some(e) = engagement_de_paie(ctx, p)? {
                        es.push(e);
                    }
                }
            }
            self.lus.borrow_mut().insert(stem, es.clone());
            groupes.push((stem, es));
        }
        let mut tous: Vec<Declare> = self.importes.borrow().iter().flat_map(|(declares, _)| declares).cloned().collect();
        tous.extend(groupes.into_iter().flat_map(|(_, es)| es));
        tous.sort_by(|a, b| (a.debut, a.fin, &a.salarie).cmp(&(b.debut, b.fin, &b.salarie)));
        Ok(tous)
    }

    /// Les contrats importes qui ne se comptent pas faute d'une valeur que leur piece ne dit pas : le salarie de chacun,
    /// et sa phrase (`lire_importes`).
    pub fn non_comptes(&self) -> R<Vec<(droit::contexte::IdSalarie, String)>> {
        self.lire_importes()?;
        Ok(self.importes.borrow().iter().flat_map(|(_, non)| non).cloned().collect())
    }

    /// Les contrats importes, lus une fois.
    fn lire_importes(&self) -> R<()> {
        if self.importes.borrow().is_none() {
            *self.importes.borrow_mut() = Some(lire_importes(self.ctx)?);
        }
        Ok(())
    }
}

/// TOUT ce que la compagnie a declare (`Passe::engagements`), pour un seul cumul.
pub fn lire_engagements(ctx: &Contexte, paies_courantes: Option<&[Paie]>, departs: &crate::departs::Departs) -> R<Vec<Declare>> {
    Passe::lire(ctx, None, None, departs).engagements(paies_courantes)
}
