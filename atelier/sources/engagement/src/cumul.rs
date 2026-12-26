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
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        if r.compte_pour != droit::catalogue::ComptePour::OuvertureDesDroits {
            continue;
        }
        // Le signe porte aussi sur les heures, comme au calcul (`calcul::lignes_brut`) : une ligne « - » en retire.
        heures += r.sens.de(l.heures_comptees(r.unite, r.heures_par_unite(l.heures()))?);
    }
    Ok(heures.entieres())
}

// ------------------------------------------------------------------- lecture

/// CE QUE LA COMPAGNIE A DECLARE pour les droits de ses intermittents : les lignes qui se comptent (`comptees`), et
/// celles qui ne se comptent pas (`non_comptees`). Chaque lecteur qui rend un compte a une personne dit aussi ce qui
/// n'y entre pas.
///
/// Ce que la compagnie a déclaré pour les droits de ses intermittents : les lignes qui se comptent
/// (`droit::cumul::Declare`) et celles qui ne se comptent pas ; une ligne qui ne se compte pas, son salarié, ses dates
/// et pourquoi (sa pièce importée ne dit pas ses heures, ses cachets ou son brut ; son métier ne se lit pas ; son
/// annexe ne se dit pas), que dit chaque lecteur qui rend un compte.
#[derive(Debug, Clone, Default)]
pub struct LignesDeclarees {
    pub comptees: Vec<Declare>,
    pub non_comptees: Vec<LigneNonComptee>,
}

/// UNE LIGNE QUI NE SE COMPTE PAS : son salarie, ses dates, et pourquoi (une piece importee qui ne dit pas ses heures,
/// ses cachets ou son brut ; un metier qui ne se lit pas ; une annexe qui ne se dit pas).
#[derive(Debug, Clone, PartialEq)]
pub struct LigneNonComptee {
    pub salarie: droit::contexte::IdSalarie,
    pub debut: Option<socle::date::Jour>,
    /// Sans fin ni debut, ses dates ne se lisent pas.
    pub fin: Option<socle::date::Jour>,
    /// Pourquoi, en une phrase qui finit par son point.
    pourquoi: String,
}

impl LigneNonComptee {
    fn de(l: &Declare, pourquoi: String) -> LigneNonComptee {
        LigneNonComptee { salarie: l.salarie.clone(), debut: l.debut, fin: Some(l.fin), pourquoi }
    }

    fn dates(&self) -> String {
        match (self.debut, self.fin) {
            (Some(d), Some(f)) => format!(" du {} au {}", d.jj_mm_aaaa(), f.jj_mm_aaaa()),
            (Some(d), None) => format!(" du {}", d.jj_mm_aaaa()),
            (None, Some(f)) => format!(" finissant le {}", f.jj_mm_aaaa()),
            (None, None) => String::new(),
        }
    }

    /// Sa phrase, sur la page de son salarie : « Le contrat du 01/03/2026 au 05/03/2026 ne compte pas : … ».
    pub fn phrase(&self) -> String {
        format!("Le contrat{} ne compte pas : {}", self.dates(), self.pourquoi)
    }
}

/// D'ou vient une ligne : ce qui dit son annexe n'est pas le meme (`annexes_dites`).
#[derive(Clone, Copy)]
enum Origine {
    /// Une paie d'un engagement valide : son metier se choisit sur sa carte.
    Paie,
    /// Un contrat que l'import atteste : son metier est celui de ses pieces (`carte::metier_de`).
    Import,
}

/// UN METIER QUI NE SE LIT PAS (un metier cree absent des metiers de la compagnie, leur fichier illisible) ne ferme pas
/// les droits de tous : la ligne qui le porte ne compte pas, et sa phrase dit pourquoi, sur son salarie ; une autre
/// panne remonte.
fn metier_illisible(e: &socle::echec::Echec) -> bool {
    matches!(e.classe, Some(socle::echec::Classe::Manque | socle::echec::Classe::Illisible))
}

/// L'ANNEXE D'UNE LIGNE D'HEURES DE TRAVAIL QUI NE LA DIT PAS (une paie dont ni la carte ni le code declare ne nomment
/// un metier, un contrat importe sans metier ni code emploi) : la seule que disent les lignes de son salarie ; s'il n'y
/// en a pas une seule (elles en disent deux, ou aucune), elle ne se compte pas tant que son metier n'est pas dit, et sa
/// phrase le dit (Léandre, 01/12/2026 : rien ne se devine ; comme les pieces d'un intermittent,
/// `routes::accueil::droits_des_pieces`). Une ligne sans heures de travail (des cachets, de l'enseignement) n'a pas a
/// la dire : l'annexe ne joue que sur la limite des heures d'un artiste (`droit::cumul::MoisCompte`).
///
/// Sa phrase ne nomme que le geste qui la change : une paie validee a fige son metier (`droit::fiche::SalarieDuContrat::
/// fige`), et seul le metier choisi sur sa carte, a sa modification, la recalcule (le code emploi de la fiche ne touche
/// pas une paie validee : elle se lit telle qu'elle est ecrite, `etats::tels_qu_ecrits`) ; un contrat importe ne lit que ses pieces
/// (`carte::metier_de`), et aucun geste ne lui donne un metier : la phrase dit ce qui manque.
fn annexes_dites(tous: Vec<(Declare, Origine)>, non_comptees: &mut Vec<LigneNonComptee>) -> Vec<Declare> {
    let mut dites: std::collections::BTreeMap<droit::contexte::IdSalarie, Vec<droit::emplois::AnnexeChomage>> = Default::default();
    for (l, _) in &tous {
        if let Some(a) = l.annexe {
            let siennes = dites.entry(l.salarie.clone()).or_default();
            if !siennes.contains(&a) {
                siennes.push(a);
            }
        }
    }
    let mut out = Vec::new();
    for (mut l, origine) in tous {
        if l.annexe.is_some() || l.heures - l.heures_enseignement <= Heures::ZERO {
            out.push(l);
            continue;
        }
        match dites.get(&l.salarie).filter(|a| a.len() == 1).and_then(|a| a.first().copied()) {
            Some(a) => {
                l.annexe = Some(a);
                out.push(l);
            }
            None => {
                let pourquoi = match origine {
                    Origine::Paie => "aucun métier ne dit s'il est d'artiste ou de technicien ; ouvrez sa carte, choisissez son « Métier », puis « Modifier l'engagement ».",
                    Origine::Import => "ses pièces importées ne disent pas son métier, ni donc s'il est d'artiste ou de technicien.",
                };
                non_comptees.push(LigneNonComptee::de(&l, pourquoi.to_string()))
            }
        }
    }
    out
}

/// Les contrats que l'import atteste (`importe::contrats_lus` : une AEM, un bulletin, un certificat), sauf ceux des
/// permanents, qui n'ouvrent aucun droit. Vide tant qu'on n'a rien importe. Un contrat dont l'engagement n'a pas de bornes
/// ne se compte pas : rien ne le situe. Un contrat dont la piece ne dit pas ses heures, ses cachets ou son brut ne se
/// compte pas non plus (une valeur non dite ne compte pas zero), et se dit, comme sur la page des droits
/// (`routes::accueil::droits_des_pieces`) : le certificat Congés Spectacles ne dit pas les heures, ni, d'un artiste, si
/// son nombre compte des cachets ou des jours (`routes::importation::bulletins::contrat_du_certificat`). Un contrat dont
/// le metier ne se lit pas (son code, ou le metier qu'il nomme) ne se compte pas non plus, et se dit (`metier_illisible`).
fn lire_importes(ctx: &Contexte) -> R<LignesDeclarees> {
    let mut lues = LignesDeclarees::default();
    // Un contrat repris dont rien ne se lit plus ne se compte pas, et se dit a son salarie.
    for (m, a) in crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.abimes().filter(|(_, a)| a.est_importe()) {
        if let Some(salarie) = a.salarie() {
            lues.non_comptees.push(LigneNonComptee { salarie, debut: a.debut(), fin: None, pourquoi: a.refus(m).phrase });
        }
    }
    for i in crate::importe::tous(&ctx.lu)? {
        if i.permanent()? {
            continue;
        }
        let Some(c) = i.contrat_lu()? else { continue };
        let Some(contrat) = c.periode else { continue };
        // Un contrat qui continue ici : ce que les pieces attestent s'arrete a son dernier mois verse, la suite est
        // dans les paies de ce logiciel.
        let periode = match (i.continue_apres()?, contrat.fermee()) {
            (Some(dernier), _) => contrat.sans_fin().fermee_au(dernier.dernier_jour())?,
            (None, Some(p)) => p,
            (None, None) => continue,
        };
        let non_comptee = |pourquoi: String| LigneNonComptee { salarie: c.salarie.clone(), debut: Some(periode.debut()), fin: Some(periode.fin()), pourquoi };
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
            lues.non_comptees.push(non_comptee(format!("{} ne dit pas {}.", piece, quoi.join(" ni "))));
            continue;
        };
        // L'annexe du metier de son dernier avenant (`carte::metier_de`) ; aucune s'il n'en dit pas (`annexes_dites`).
        // Un emploi permanent (`emplois::Metier::emploi_permanent`) ne releve d'aucune annexe : ses heures ne sont pas
        // celles d'un artiste ou d'un technicien du spectacle, et ne se pretent pas l'annexe du salarie.
        let annexe = match crate::carte::metier_de(i.objet()).and_then(|m| m.map(|m| i.objet().metier_choisi(&m, &ctx.lu)).transpose()) {
            Ok(Some(m)) if m.emploi_permanent() => continue,
            Ok(m) => m.and_then(|m| m.annexe()),
            Err(e) if metier_illisible(&e) => {
                lues.non_comptees.push(non_comptee(e.phrase));
                continue;
            }
            Err(e) => return Err(e),
        };
        lues.comptees.push(Declare {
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
    Ok(lues)
}

/// Les lignes declarees par une paie d'intermittent (les permanents n'ouvrent aucun droit) : la sienne, quand elle paie
/// le mois, et une par rappel de salaire qu'elle verse (`rappel::RappelCotise`), a la periode du mois qu'il corrige, de
/// son brut, sans heure ni cachet : « cet élément de rémunération est rattaché au mois d'avril » (guide Urssaf des
/// regularisations v5.2, § 3.1, `atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt`
/// l. 651-654), et la DSN le date ainsi (`declarations::dsn::rappels_du_versement`). Une paie dont le metier ne se lit
/// plus ne se compte pas, et se dit dans `non_comptees` (`metier_illisible`).
fn lignes_de_paie(ctx: &Contexte, p: &Paie, non_comptees: &mut Vec<LigneNonComptee>) -> R<Vec<Declare>> {
    let e = &p.engagement;
    if e.nat()?.mensuelle() || (e.sans_paie() && p.rappels.is_empty()) {
        return Ok(Vec::new());
    }
    let Some(paie) = engagement_de_paie(ctx, p, non_comptees)? else { return Ok(Vec::new()) };
    let rappels = p.rappels.iter().map(|r| Declare {
        debut: Some(r.periode.debut()),
        fin: r.periode.fin(),
        heures: Heures::ZERO,
        cachets: socle::grandeurs::Cachets::ZERO,
        brut: Some(r.brut),
        heures_enseignement: Heures::ZERO,
        ..paie.clone()
    });
    let mut lignes: Vec<Declare> = rappels.collect();
    if !e.sans_paie() {
        lignes.insert(0, paie);
    }
    Ok(lignes)
}

/// CE QU'UNE PAIE SEULE COMPTE POUR LES DROITS D'UN INTERMITTENT (la simulation d'une paie,
/// `routes::accueil::simulation`) : la ligne que la position declare pour elle (`engagement_de_paie`), ses cachets, ses
/// heures entieres et l'annexe de son metier ; `None` : un emploi permanent, ou un metier qui ne se lit plus.
pub fn ce_que_compte_la_paie(ctx: &Contexte, p: &Paie) -> R<Option<Declare>> {
    engagement_de_paie(ctx, p, &mut Vec::new())
}

/// La ligne de la paie `p` elle-meme (`lignes_de_paie`) ; `None` : son metier ne se lit plus (`non_comptees`) ou c'est
/// un emploi permanent.
fn engagement_de_paie(ctx: &Contexte, p: &Paie, non_comptees: &mut Vec<LigneNonComptee>) -> R<Option<Declare>> {
    let e = &p.engagement;
    // Un engagement sans heures n'en declare aucune.
    let heures = e.heures.into_iter().map(Heures::entieres).sum::<Heures>();
    let periode = e.periode_payee()?;
    // L'annexe du metier de la paie, tel qu'elle l'a lu a son calcul (`SalarieDuContrat::metier_de_la_paie` : celui de
    // la carte, sinon celui du code declare) : un metier cree retire depuis ne la change pas ; aucune s'il n'y en a pas
    // (`annexes_dites`).
    let annexe = match p.salarie.metier_de_la_paie() {
        // Un emploi permanent ne releve d'aucune annexe : ses heures ne comptent pour aucune (voir `lire_importes`).
        Ok(Some(m)) if m.emploi_permanent() => return Ok(None),
        Ok(m) => m.and_then(|m| m.annexe()),
        Err(x) if metier_illisible(&x) => {
            non_comptees.push(LigneNonComptee { salarie: p.salarie.id.clone(), debut: Some(periode.debut()), fin: Some(periode.fin()), pourquoi: x.phrase });
            return Ok(None);
        }
        Err(x) => return Err(x),
    };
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
        annexe,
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
    /// La porte de la compagnie du geste : les paies validees de chaque mois se lisent par elle.
    compagnie: &'a crate::variables::VariablesDeLaCompagnie,
    jusqu_au: Option<Mois>,
    salaries: Option<std::collections::BTreeSet<droit::contexte::IdSalarie>>,
    departs: &'a crate::departs::Departs,
    importes: std::cell::RefCell<Option<LignesDeclarees>>,
    lus: std::cell::RefCell<std::collections::BTreeMap<Mois, LignesDeclarees>>,
}

impl<'a> Passe<'a> {
    pub fn lire(
        ctx: &'a Contexte,
        compagnie: &'a crate::variables::VariablesDeLaCompagnie,
        jusqu_au: Option<Mois>,
        salaries: Option<std::collections::BTreeSet<droit::contexte::IdSalarie>>,
        departs: &'a crate::departs::Departs,
    ) -> Passe<'a> {
        Passe { ctx, compagnie, jusqu_au, salaries, departs, importes: Default::default(), lus: Default::default() }
    }

    /// TOUT ce que la compagnie a declare, trie par (debut, fin, salarie) : les engagements importes, puis les paies.
    /// `paies_courantes` : les paies d'un mois deja lues par l'appelant ; elles remplacent celles de leur mois. Un mois a
    /// la fois importe et saisi compte les deux : un engagement importe ne touche aucun mois de la saisie
    /// (`stock::Objet::couvre`), aucune paie d'ici ne le declare une seconde fois. Avec ce qui ne se compte pas
    /// (`lire_importes`, `lignes_de_paie`, `annexes_dites`).
    pub fn engagements(&self, paies_courantes: Option<&[Paie]>) -> R<LignesDeclarees> {
        let ctx = self.ctx;
        self.lire_importes()?;
        let mut groupes: Vec<(Mois, LignesDeclarees)> = Vec::new();
        for p in paies_courantes.into_iter().flatten() {
            let mois = p.engagement.mois;
            let i = match groupes.iter().position(|(m, _)| *m == mois) {
                Some(i) => i,
                None => {
                    groupes.push((mois, LignesDeclarees::default()));
                    groupes.len() - 1
                }
            };
            let g = &mut groupes[i].1;
            let lignes = lignes_de_paie(ctx, p, &mut g.non_comptees)?;
            g.comptees.extend(lignes);
        }
        for stem in crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.mois_saisis(Mois::du_jour(&ctx.aujourdhui))? {
            if groupes.iter().any(|(m, _)| *m == stem) || self.jusqu_au.is_some_and(|j| stem > j) {
                continue;
            }
            if let Some(d) = self.lus.borrow().get(&stem) {
                groupes.push((stem, d.clone()));
                continue;
            }
            let sien = |v: &crate::etats::Valide| self.salaries.as_ref().is_none_or(|s| v.objet().carte().salarie.as_ref().is_some_and(|c| s.contains(c)));
            let mut g = LignesDeclarees::default();
            if let Some((_, paies, de_cote)) = crate::etats::validees_du_mois_et_de_cote(ctx, self.compagnie, stem, self.departs, &sien)? {
                // Une paie qui ne se lit pas ne se compte pas, et se dit a son salarie.
                g.non_comptees.extend(de_cote.into_iter().filter_map(|d| {
                    let pourquoi = format!("{}.", d.non_comptee());
                    Some(LigneNonComptee { salarie: d.salarie?, debut: d.dates.map(|p| p.debut()), fin: d.dates.and_then(|p| p.fin()), pourquoi })
                }));
                for p in &paies {
                    let lignes = lignes_de_paie(ctx, p, &mut g.non_comptees)?;
                    g.comptees.extend(lignes);
                }
            }
            // Les versements de rappels valides des contrats finis (`etats::versements_valides_du_mois`) : des paies du
            // mois qui ne versent que des rappels, que la DSN du mois declare comme ceux d'une paie.
            for p in crate::etats::versements_valides_du_mois(ctx, self.compagnie, stem)? {
                if self.salaries.as_ref().is_none_or(|s| s.contains(&p.salarie.id)) {
                    let lignes = lignes_de_paie(ctx, &p, &mut g.non_comptees)?;
                    g.comptees.extend(lignes);
                }
            }
            self.lus.borrow_mut().insert(stem, g.clone());
            groupes.push((stem, g));
        }
        let mut tous: Vec<(Declare, Origine)> = Vec::new();
        let mut non_comptees = Vec::new();
        let importes = self.importes.borrow().clone();
        let lues = importes.into_iter().map(|d| (d, Origine::Import)).chain(groupes.into_iter().map(|(_, d)| (d, Origine::Paie)));
        for (d, origine) in lues {
            tous.extend(d.comptees.into_iter().map(|l| (l, origine)));
            non_comptees.extend(d.non_comptees);
        }
        let mut comptees = annexes_dites(tous, &mut non_comptees);
        comptees.sort_by(|a, b| (a.debut, a.fin, &a.salarie).cmp(&(b.debut, b.fin, &b.salarie)));
        Ok(LignesDeclarees { comptees, non_comptees })
    }

    /// Les contrats importes, lus une fois.
    fn lire_importes(&self) -> R<()> {
        if self.importes.borrow().is_none() {
            *self.importes.borrow_mut() = Some(lire_importes(self.ctx)?);
        }
        Ok(())
    }
}
