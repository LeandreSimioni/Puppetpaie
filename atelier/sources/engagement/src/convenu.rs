//! CE QUI CHANGE D'UN CONTRAT SIGNE : une seule liste (`Changements`), entre ce que disait la version d'un engagement sur
//! laquelle le papier est parti et ce que dit une autre de ses versions (`ce_qui_change`). Tout ce qui parle d'un avenant
//! la lit : s'il en faut un (`Changements::effet`), depuis quand, a quel mois son texte se compare
//! (`Changements::mois`), ce qu'il dit en clair (`documents::avenant::changements_en_clair`).
//!
//! Elle compare CE QUI EST CONVENU, jamais la facon de remplir la carte : le debut et la fin du contrat, ses termes, chacun
//! a sa date (`versions::termes_changes`), et chaque jour de travail (`LignePaie::convenues`). Les deux versions sont
//! ecrites, leurs paies aussi : rien ne se recalcule. Chaque changement dit s'il se fait signer
//! (`Changement::se_signe`) ; celui qui ne se signe pas n'appelle aucun avenant, et se dit dans celui qu'un autre
//! appelle.
//!
//! CE QUI NE SE SIGNE PAS :
//! - un frais ou une prime en plus (`Part::EnPlus`), et la facture d'un frais ; ce que le contrat en promettait et qui
//!   baisse, si (code civil, art. 1193) ;
//! - des heures en plus un jour deja convenu, au meme taux (`LignePaie::ramenee_au_jour`) : l'employeur peut en
//!   demander (C. trav. L. 3121-28, L. 3123-28), et le contrat le dit deja (R. 1221-34, 12°) ; ni les heures d'un jour du
//!   planning, que le contrat laissait a dire et que la carte de son mois remplit ;
//! - un taux ou un salaire qui monte au minimum de la convention ou de la loi, et pas au-dela (`AuMinimum`) : R. 1221-40
//!   dispense de l'ecrire quand « la modification […] résulte exclusivement d'un changement des dispositions
//!   législatives et réglementaires ou des stipulations conventionnelles en vigueur »
//!   (`atelier/reference/sources/code-du-travail/ articles-20261029.md`, l. 857) ;
//! - la rupture : elle met fin au contrat signe, elle ne le modifie pas (C. trav. L. 1243-1, `articles-20261028.md`).
//!   La fin qu'elle avance et les jours d'apres cette fin ne se signent pas ; un taux qui change avec elle, si.
//!
//! Les lignes d'un contrat paye au mois ne se comparent pas : elles se composent chaque mois.

use std::collections::{BTreeMap, BTreeSet};

use crate::calcul::Paie;
use crate::saisie::Champ;
use crate::stock::{Objet, Saisie, Version};
use crate::variables::VariablesDeLaCompagnie;
use crate::versions::TermeChange;
use crate::LignePaie;
use droit::catalogue::{RegleDeRubrique, Unite};
use droit::contexte::Contexte;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Montant, NombreDeMois, Par};
use socle::mois::Mois;

/// Ce que dit une version d'un engagement : sa saisie, et la version dont les paies ecrites la paient.
#[derive(Clone, Copy)]
pub(crate) struct Dite<'a> {
    pub(crate) saisie: &'a Saisie,
    pub(crate) version: Version<'a>,
}

/// UN CHANGEMENT du contrat : ce qui change (`quoi`), a partir de quel jour, et s'il se fait signer.
#[derive(Debug, Clone, PartialEq)]
pub struct Changement {
    pub depuis: Jour,
    pub quoi: CeQuiChange,
    pub se_signe: bool,
}

/// Ce qui change du contrat, avant et apres ; `None`, ou aucune ligne : il ne le disait pas, ou ne le dit plus.
#[derive(Debug, Clone, PartialEq)]
pub enum CeQuiChange {
    Debut { avant: Option<Jour>, apres: Option<Jour> },
    Fin { avant: Option<Jour>, apres: Option<Jour> },
    Terme(TermeChange),
    /// Les lignes d'un jour (`LignePaie::convenues`), celles qui different seulement ; ou celles d'un mois qui ne disent
    /// pas leur jour.
    Jour { avant: Vec<LignePaie>, apres: Vec<LignePaie> },
}

/// LA LISTE DE CE QUI CHANGE D'UN CONTRAT (`ce_qui_change`), dans l'ordre des jours. Vide : le contrat dit la meme chose.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Changements(Vec<Changement>);

impl Changements {
    pub fn tous(&self) -> &[Changement] {
        &self.0
    }

    /// LE JOUR OU L'AVENANT PREND EFFET (R. 1221-40 : « au plus tard à la date de prise d'effet de cette modification »,
    /// `atelier/reference/sources/code-du-travail/articles-20261029.md`, l. 856) : le premier changement qui se fait
    /// signer. `None` : aucun ne se signe, il n'y a pas d'avenant.
    pub fn effet(&self) -> Option<Jour> {
        self.0.iter().filter(|c| c.se_signe).map(|c| c.depuis).min()
    }

    /// LES MOIS OU LE TEXTE DU CONTRAT SE COMPARE : ceux des changements qui se signent, puis les autres.
    pub fn mois(&self) -> Vec<Mois> {
        let mut out: Vec<Mois> = Vec::new();
        for c in self.0.iter().filter(|c| c.se_signe).chain(self.0.iter().filter(|c| !c.se_signe)) {
            let m = c.depuis.mois_civil();
            if !out.contains(&m) {
                out.push(m);
            }
        }
        out
    }
}

/// CE QUI CHANGE du contrat de l'engagement `o` entre ce que disait le papier (`signe`) et ce que dit une autre version
/// (`dit`).
pub(crate) fn ce_qui_change(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, signe: Dite, dit: Dite) -> R<Changements> {
    let (saisie_signee, saisie_dite) = crate::versions::comparables(signe.saisie, dit.saisie);
    let (avant, apres) = (o.d_apres_la_saisie(&saisie_signee), o.d_apres_la_saisie(&saisie_dite));
    let mensuel = apres.mensuel()?;
    let debut = apres.carte().debut_lu().ok_or_else(|| crate::carte::manque(Champ::Debut))?;
    // Ce que le contrat dit depuis toujours change a son debut, au plus tot le premier jour que l'engagement tient.
    let au_debut = debut.max(apres.premier_mois().premier_jour());
    // La fin qu'une rupture, que le papier ne disait pas, donne au contrat ; elle se dit sur la carte du mois ou il finit.
    let rompue = |s: &Saisie| std::iter::once(&s.carte).chain(s.faits.values()).any(|c| c.motif_rupture.is_some());
    let rompu_le = if rompue(&saisie_dite) && !rompue(&saisie_signee) { apres.carte().fin_lue() } else { None };
    let mut minimum = AuMinimum { ctx, compagnie, o, version: dit.version, paies: BTreeMap::new() };

    let mut out = bornes_changees(&avant, &apres, rompu_le)?;
    for t in crate::versions::termes_changes(&saisie_signee, &saisie_dite, au_debut) {
        let monte = match (t.terme, &t.avant, &t.apres) {
            (Champ::SalaireMensuel, Some(crate::saisie::Valeur::ParMois(a)), Some(crate::saisie::Valeur::ParMois(b))) if b > a => Some(*b),
            _ => None,
        };
        let au_minimum = match monte {
            Some(salaire) => minimum.du_salaire(t.jour.mois_civil(), salaire)?,
            None => false,
        };
        // La prime d'anciennete remise ne se signe pas : la convention la doit. Enlevee, le contrat la promettait.
        let remise = t.terme == Champ::PrimeAnciennete && !matches!(t.apres, Some(crate::saisie::Valeur::Oui(false)));
        out.push(Changement { depuis: t.jour, se_signe: !au_minimum && !remise, quoi: CeQuiChange::Terme(t) });
    }
    if !mensuel {
        out.extend(jours_changes(ctx, o, (signe.version, &avant), (dit.version, &apres), debut, rompu_le, &mut minimum)?);
    }
    out.sort_by_key(|c| c.depuis);
    Ok(Changements(out))
}

/// LE DEBUT ET LA FIN DU CONTRAT QUI CHANGENT, tels que l'engagement les lit (`Carte::debut_lu`, `Carte::fin_lue`) : a la
/// premiere des deux dates ; une fin qui recule, au premier jour ajoute apres elle, ou le lendemain.
fn bornes_changees(avant: &Objet, apres: &Objet, rompu_le: Option<Jour>) -> R<Vec<Changement>> {
    let mut out = Vec::new();
    let (a, b) = (avant.carte().debut_lu(), apres.carte().debut_lu());
    if a != b {
        out.extend(a.into_iter().chain(b).min().map(|depuis| Changement { depuis, quoi: CeQuiChange::Debut { avant: a, apres: b }, se_signe: true }));
    }
    let (a, b) = (avant.carte().fin_lue(), apres.carte().fin_lue());
    let depuis = match (a, b) {
        (a, b) if a == b => None,
        (Some(a), Some(b)) if b < a => Some(b),
        (Some(a), _) => {
            let carte = apres.carte();
            let ajoute = carte.dates().iter().chain(carte.planning().iter()).map(|d| d.jour()).filter(|j| *j > a).min();
            Some(match ajoute {
                Some(jour) => jour,
                None => a.lendemain()?,
            })
        }
        (None, b) => b,
    };
    out.extend(depuis.map(|depuis| Changement { depuis, quoi: CeQuiChange::Fin { avant: a, apres: b }, se_signe: rompu_le.is_none() }));
    Ok(out)
}

/// CE QU'UNE LIGNE EST AU CONTRAT.
enum Part {
    /// Le travail et son salaire, un avantage en nature, une absence : tout changement se signe.
    Travail,
    /// Un frais (Cass. soc., 11 janvier 2017, n° 15-23.341 : « un remboursement de frais et non un complément de
    /// salaire ») ou une prime que la compagnie donne en plus (INFERENCE de Cass. soc., 20 octobre 1982, n° 80-41.143 :
    /// celle qui n'a pas « un caractère fixe et obligatoire » n'est pas due, et le contrat ne la promettait pas ;
    /// `atelier/reference/sources/cassation-avenant/`) : seul se signe ce que le contrat en promettait et qui baisse.
    EnPlus,
}

/// La part de `l`, et l'unite de sa rubrique. `None` : elle est hors du contrat. Une indemnite de fin de contrat, un
/// acompte, une mention disent ce qui arrive et que la loi regle ; la livraison en range d'autres
/// (`LignePaie::change_le_contrat`).
fn part_de(ctx: &Contexte, l: &LignePaie) -> R<Option<(Part, Unite)>> {
    use droit::catalogue::NatureDeRubrique as N;
    if !l.change_le_contrat(&ctx.lu.regles()?)? {
        return Ok(None);
    }
    let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
    let part = match r.nature {
        N::Salaire | N::AvantageNature | N::Absence => Part::Travail,
        N::Frais | N::Prime => Part::EnPlus,
        N::Indemnite | N::Retenue | N::Mention => return Ok(None),
    };
    Ok(Some((part, r.unite)))
}

/// LES JOURS QUI CHANGENT, mois par mois : chaque version y dit son mois tel que sa carte le montre (`Objet::vue`), un mois
/// qu'elle n'a pas ouvert sur le planning du premier.
fn jours_changes(
    ctx: &Contexte, o: &Objet, (signe, avant): (Version, &Objet), (dit, apres): (Version, &Objet), debut: Jour, rompu_le: Option<Jour>, minimum: &mut AuMinimum,
) -> R<Vec<Changement>> {
    let mut mois: BTreeSet<Mois> = crate::paies::mois_ecrits(&ctx.lu.racine, o)?.into_iter().collect();
    for x in [avant, apres] {
        mois.extend(x.mois_saisis());
        mois.extend(x.carte().planning().iter().map(|d| d.jour().mois_civil()));
    }
    let convenues = |x: &Objet, m: Mois| -> R<(Vec<LignePaie>, Vec<LignePaie>)> {
        let Some(carte) = x.vue(m, &ctx.lu.catalogues)? else { return Ok(Default::default()) };
        let (mut travail, mut en_plus) = (Vec::new(), Vec::new());
        for l in carte.lignes() {
            match part_de(ctx, l)? {
                Some((Part::Travail, unite)) => travail.push((l, unite)),
                Some((Part::EnPlus, unite)) => en_plus.push((l, unite)),
                None => {}
            }
        }
        let lieu = carte.lieu.as_deref();
        Ok((LignePaie::convenues(travail, lieu)?, LignePaie::convenues(en_plus, lieu)?))
    };
    let (mut out, mut en_plus) = (Vec::new(), Vec::new());
    for m in &mois {
        let ((travail_signe, plus_signe), (travail_dit, plus_dit)) = (convenues(avant, *m)?, convenues(apres, *m)?);
        let sans_jour = debut.max(m.premier_jour());
        for (depuis, a, b) in differences(travail_signe, travail_dit, sans_jour) {
            let mut se_signe = !coupes_par_la_rupture(&a, &b, rompu_le);
            if se_signe && a.len() == b.len() {
                let mut tous = true;
                for (promis, ligne) in a.iter().zip(&b) {
                    tous = tous && monte_sans_se_signer(promis, ligne, *m, minimum)?;
                }
                se_signe = !tous;
            }
            out.push(Changement { depuis, quoi: CeQuiChange::Jour { avant: a, apres: b }, se_signe });
        }
        en_plus.extend(differences(plus_signe, plus_dit, sans_jour));
    }
    if !en_plus.is_empty() {
        let (regles, baissees) = (ctx.lu.regles()?, remunerations_baissees(o, &ctx.lu, signe, dit, &mois)?);
        for (depuis, a, b) in en_plus {
            let baisse = a.iter().any(|promis| baissees.contains(&crate::remuneration_ensemble(&regles.de(promis.rubrique()))) && !b.iter().any(|l| l.tient(promis)));
            let se_signe = baisse && !coupes_par_la_rupture(&a, &b, rompu_le);
            out.push(Changement { depuis, quoi: CeQuiChange::Jour { avant: a, apres: b }, se_signe });
        }
    }
    Ok(out)
}

/// CE QUI DIFFERE ENTRE DEUX SUITES DE LIGNES CONVENUES (`LignePaie::convenues`), jour par jour ; une ligne sans jour,
/// au jour `sans_jour`.
fn differences(mut avant: Vec<LignePaie>, mut apres: Vec<LignePaie>, sans_jour: Jour) -> Vec<(Jour, Vec<LignePaie>, Vec<LignePaie>)> {
    avant.retain(|l| match apres.iter().position(|x| x == l) {
        Some(i) => {
            apres.remove(i);
            false
        }
        None => true,
    });
    let mut jours: BTreeMap<Jour, (Vec<LignePaie>, Vec<LignePaie>)> = BTreeMap::new();
    let jour_de = |l: &LignePaie| match l.premier_jour() {
        Some(j) => j,
        None => sans_jour,
    };
    for l in avant {
        jours.entry(jour_de(&l)).or_default().0.push(l);
    }
    for l in apres {
        jours.entry(jour_de(&l)).or_default().1.push(l);
    }
    jours.into_iter().map(|(j, (a, b))| (j, a, b)).collect()
}

/// Ces lignes ne different-elles que par la rupture du contrat, qui retire les jours d'apres sa fin
/// (`crate::lignes_coupees_a_la_fin`) ?
fn coupes_par_la_rupture(avant: &[LignePaie], apres: &[LignePaie], rompu_le: Option<Jour>) -> bool {
    rompu_le.is_some_and(|fin| crate::lignes_coupees_a_la_fin(avant, apres, fin))
}

/// La ligne `l` ne fait-elle que remplir ou monter `promis` sans se signer : ce que le jour laissait a dire, plus d'heures
/// (`LignePaie::ramenee_au_jour`), un taux porte au minimum ? Un taux de travail est toujours dit : une carte ne se valide
/// pas sans lui.
fn monte_sans_se_signer(promis: &LignePaie, l: &LignePaie, mois: Mois, minimum: &mut AuMinimum) -> R<bool> {
    let mut ramenee = l.ramenee_au_jour(promis);
    if let (Some(Some(ancien)), Some(Some(neuf))) = (promis.taux_saisi(), l.taux_saisi()) {
        if neuf > ancien && minimum.de_la_ligne(mois, l)? {
            ramenee = ramenee.au_taux(ancien);
        }
    }
    Ok(ramenee == *promis)
}

/// CE QUI PAIE LE MINIMUM, ET PAS PLUS (`minima::au_plus_le_minimum`), dans les paies ecrites de la version `version` ;
/// chacune se lit une fois. Un minimum qui ne se lit pas ne se sait pas atteint : non, et ce qui a change se fait signer.
struct AuMinimum<'a> {
    ctx: &'a Contexte,
    compagnie: &'a VariablesDeLaCompagnie,
    o: &'a Objet,
    version: Version<'a>,
    paies: BTreeMap<Mois, Option<Paie>>,
}

impl AuMinimum<'_> {
    /// La ligne de la paie de `mois` qui paie `l` : la meme rubrique, le meme taux, et ses jours.
    fn de_la_ligne(&mut self, mois: Mois, l: &LignePaie) -> R<bool> {
        let jours = l.jours();
        self.de(mois, |p| {
            crate::minima::saisies_de(p)
                .iter()
                .position(|x| x.is_some_and(|x| x.rubrique() == l.rubrique() && x.taux_saisi() == l.taux_saisi() && jours.iter().all(|j| x.jours().contains(j))))
        })
    }

    /// Le salaire du mois `salaire`, tel que la paie de `mois` le paie.
    fn du_salaire(&mut self, mois: Mois, salaire: Par<Montant, NombreDeMois>) -> R<bool> {
        let regles = self.ctx.lu.regles()?;
        self.de(mois, |p| p.remuneration.iter().position(|l| regles.de(&l.code) == crate::conges::MOIS_PAYE && l.paiement.par_mois() == Some(salaire)))
    }

    fn de(&mut self, mois: Mois, laquelle: impl Fn(&Paie) -> Option<usize>) -> R<bool> {
        if !self.paies.contains_key(&mois) {
            let lue = socle::echec::de_cote(self.lire(mois))?.flatten();
            self.paies.insert(mois, lue);
        }
        let Some(Some(paie)) = self.paies.get(&mois) else { return Ok(false) };
        let Some(i) = laquelle(paie) else { return Ok(false) };
        Ok(socle::echec::de_cote(crate::minima::au_plus_le_minimum(self.ctx, paie, i))? == Some(true))
    }

    /// La paie de `mois`, avec le compte du mois de son salarie, que le minimum d'un cachet lit.
    fn lire(&self, mois: Mois) -> R<Option<Paie>> {
        let Some(mut paie) = crate::etats::paie_ecrite_relue(self.ctx, self.compagnie, self.o, self.version, mois)? else { return Ok(None) };
        let vue = crate::vue_requise(&self.ctx.lu, mois)?;
        let numero = self.o.carte().numero.as_ref();
        let Some(carte) = vue.engagements.iter().find(|c| numero.is_some() && c.numero.as_ref() == numero) else { return Ok(None) };
        let compte = crate::minima::compte_du_salarie(&self.ctx.lu.regles()?, &vue, &paie.salarie.id, crate::minima::CarteDuCompte::Ecrite(carte))?;
        paie.ecrire().compte_du_mois = Some(compte);
        Ok(Some(paie))
    }
}

/// LES REMUNERATIONS QUI BAISSENT de la version `signe` a la version `dit` : le total de chacune, sur ceux des `mois`
/// que les deux ont payes (`crate::remuneration_ensemble` : un repas et sa part au-dela de la limite n'en font qu'une).
/// Un repas qui change de jour, ou dont la facture arrive, ne baisse rien ; ni un arret, qui arrive apres la signature
/// (`arret_de_travail`, `retabli`).
fn remunerations_baissees(o: &Objet, lu: &droit::contexte::LuDeLaCompagnie, signe: Version, dit: Version, mois: &BTreeSet<Mois>) -> R<BTreeSet<RegleDeRubrique>> {
    let regles = lu.regles()?;
    let convenue = |l: &&crate::calcul::LigneBrut| !l.arret_de_travail && !l.retabli;
    let mut totaux: BTreeMap<RegleDeRubrique, (Montant, Montant)> = BTreeMap::new();
    for m in mois {
        let paie = |v: Version| crate::etats::paie_ecrite_de_la_version(&lu.racine, o, v, *m);
        let (Some(a), Some(b)) = (paie(signe)?, paie(dit)?) else { continue };
        for l in a.paie.remuneration.iter().filter(convenue) {
            totaux.entry(crate::remuneration_ensemble(&regles.de(&l.code))).or_insert((Montant::ZERO, Montant::ZERO)).0 += l.montant;
        }
        for l in b.paie.remuneration.iter().filter(convenue) {
            totaux.entry(crate::remuneration_ensemble(&regles.de(&l.code))).or_insert((Montant::ZERO, Montant::ZERO)).1 += l.montant;
        }
    }
    Ok(totaux.into_iter().filter(|(_, (promis, dit))| dit < promis).map(|(regle, _)| regle).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Code du travail L. 1243-1 (`atelier/reference/sources/code-du-travail/articles-20261028.md`) : rompre un CDD avant
    /// son terme ne modifie pas le contrat signe, rien ne se refait signer ; changer en meme temps ce qu'il paie, si.
    #[test]
    fn un_contrat_rompu_n_a_pas_d_avenant() {
        let ligne = |n: usize, taux: &str| -> Vec<LignePaie> {
            let jours = ["2026-05-04", "2026-05-05", "2026-05-06", "2026-05-07", "2026-05-08"][..n].iter().map(|j| format!(r#""{}""#, j)).collect::<Vec<_>>().join(", ");
            let texte = format!(r#"{{"forme": "unites", "rubrique": "cachet", "quantite": {{"cachets": {}}}, "taux": {}, "lieu": "Salle", "dates": [{}], "planning": []}}"#, n, taux, jours);
            LignePaie::convenues([(&socle::forme::lire_texte(&texte, "ligne").unwrap(), Unite::Cachet)], None).unwrap()
        };
        let jour = |j: &str| -> Jour { socle::forme::lire_texte(&format!("{:?}", j), "le jour du test").unwrap() };
        let a_signer = |taux: &str, rompu_le: Option<Jour>| differences(ligne(5, "150"), ligne(3, taux), jour("2026-05-01")).iter().filter(|(_, a, b)| !coupes_par_la_rupture(a, b, rompu_le)).count();
        assert_eq!(a_signer("150", Some(jour("2026-05-06"))), 0);
        assert_eq!(a_signer("180", Some(jour("2026-05-06"))), 3, "un taux change avec la rupture se refait signer");
        assert_eq!(a_signer("150", None), 2, "sans rupture, des jours retires sont un avenant");
    }

    /// Ce que le contrat ne dit pas ne le change pas : une case cochee sur un jour signe (l'amplitude, qui majore ses
    /// heures ; un bug echappe a la relecture du 27/12/2026). Les heures qu'un jour du planning laissait a dire, ou
    /// des heures en plus, ne se signent pas ; des heures en moins, si (R. 1221-34, 12°).
    #[test]
    fn remplir_un_jour_convenu_n_est_pas_un_avenant() {
        let jour = |quantite: &str, date: &str| -> LignePaie {
            let texte = format!(r#"{{"forme": "unites", "rubrique": "heures", "quantite": {}, "taux": 15, "lieu": null, "dates": [{}], "planning": []}}"#, quantite, date);
            LignePaie::convenues([(&socle::forme::lire_texte(&texte, "ligne").unwrap(), Unite::Heure)], Some("Salle")).unwrap().remove(0)
        };
        let (nu, huit, dix) = (r#""2026-05-04""#, r#"{"heures": 8}"#, r#"{"heures": 10}"#);
        assert_eq!(jour(dix, r#"{"jour": "2026-05-04", "cases": ["amplitude"], "lieu": "Salle"}"#), jour(dix, nu));
        for (signe, dit, tenu) in [("null", huit, true), (huit, dix, true), (dix, huit, false)] {
            assert_eq!(jour(dit, nu).ramenee_au_jour(&jour(signe, nu)) == jour(signe, nu), tenu, "{} puis {}", signe, dit);
        }
    }
}
