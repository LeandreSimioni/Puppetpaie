//! LA PAIE D'UN CONTRAT D'APPRENTISSAGE (`droit::contrat_d_apprentissage` porte ses regles et leurs textes) : la part de sa
//! remuneration qui ne cotise pas, celle qui n'est pas imposable, et son salaire minimum.

use droit::contexte::Contexte;
use droit::contrat_d_apprentissage as regles;
use droit::fiche::Lue as _;
use droit::assiette::Assiette;
use droit::forme_bareme::{IdDeCotisation, FAMILLE_ALLEGEMENTS, FAMILLE_RETRAITE, REGIME_LOCAL, VIEIL_DEPLAF};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Montant, MontantUnitaire};
use socle::mois::Mois;

use crate::calcul::{BaseDeCotisation, LigneCotisation, Paie};
use crate::saisie::Carte;
use crate::Engagement;

/// La ligne du bulletin qui porte l'exoneration des cotisations de l'apprenti.
pub const EXONERATION: IdDeCotisation = IdDeCotisation::du_moteur("exoneration_apprenti");

/// L'EXONERATION DE LA PAIE `eng`, au SMIC horaire `smic` ; `None` : ce n'est pas la paie d'un apprenti.
pub(crate) fn exoneration(eng: &Engagement, smic: MontantUnitaire) -> R<Option<regles::Exoneration>> {
    match eng.formation_en_cours()? {
        Some(_) => regles::exoneration(eng.contrat().debut(), &eng.periode_payee()?, smic).map(Some),
        None => Ok(None),
    }
}

/// LE BRUT DE LA PAIE `p` SOUMIS A LA CSG, que son abattement compte (CSS L. 136-2, I) : le brut entier, ou, pour un
/// apprenti, ce qui depasse la part exoneree que la paie ecrit (`Assiette::ApprentiExonere`), rien si son contrat ne doit
/// pas la CSG. Celui d'un mois decoupe est la somme de ses periodes : l'apprentissage d'un CDI peut y finir.
pub(crate) fn brut_de_la_csg(p: &Paie) -> R<Montant> {
    p.elementaires().into_iter().map(brut_d_une_periode).sum()
}

fn brut_d_une_periode(p: &Paie) -> R<Montant> {
    let Some(base) = p.bases.get(&Assiette::ApprentiExonere) else { return Ok(p.brut) };
    let exonere = base.en_euros(Assiette::ApprentiExonere)?;
    match exoneration(&p.engagement, p.smic)? {
        Some(e) if e.csg_au_dela => Ok(p.brut - exonere),
        Some(_) | None => Ok(Montant::ZERO),
    }
}

/// CE QUI COTISE A LA VIEILLESSE, dans les lignes d'une paie : la base de sa ligne deplafonnee, deduction forfaitaire
/// specifique faite. L'exoneration s'y compte : elle est une part des cotisations dues. Sans cette ligne, rien ne cotise.
fn assiette_cotisee(lignes: &[LigneCotisation]) -> R<Montant> {
    match lignes.iter().find(|l| l.est(&VIEIL_DEPLAF)) {
        Some(l) => l.base.en_euros(Assiette::Brut),
        None => Ok(Montant::ZERO),
    }
}

/// CE QUE CHAQUE COTISATION DE L'APPRENTI A D'EXONERE, au centime, dont `exonere` ne cotise pas (`Assiette::ApprentiExonere`) :
/// la ligne du bulletin en est la somme, le 131 de la DSN la retranche des siennes, et chaque organisme en encaisse d'autant
/// moins. Ce sont les cotisations du salarie « d'origine légale et conventionnelle » (BOSS, exoneration contrat
/// d'apprentissage, § 110) : la vieillesse, la retraite complementaire et la CET, le regime local d'Alsace-Moselle. Ni la
/// prevoyance, ni la sante, ni l'Apec (meme §), ni la CSG, qui a son assiette.
pub fn parts_exonerees(lignes: &[LigneCotisation], exonere: Montant) -> R<Vec<(IdDeCotisation, Montant)>> {
    let cotisee = assiette_cotisee(lignes)?;
    if cotisee.est_nul() {
        return Ok(Vec::new());
    }
    Ok(lignes
        .iter()
        .filter(|l| l.famille == FAMILLE_RETRAITE || l.est(&REGIME_LOCAL))
        .map(|l| (l.id.clone(), l.montant_sal.prorata(exonere, cotisee).au_centime()))
        .collect())
}

/// CE QUI NE COTISE PAS DE LA PAIE D'UN APPRENTI, jusqu'au plafond de `e`, et la ligne « Exoneration » du bulletin, la somme des
/// parts de ses cotisations `lignes` (`parts_exonerees`) ; sans ligne : rien a exonerer.
pub(crate) fn exonere_de_la_paie(e: &regles::Exoneration, lignes: &[LigneCotisation]) -> R<(Montant, Option<LigneCotisation>)> {
    let cotisee = assiette_cotisee(lignes)?;
    let base = e.exonere(cotisee);
    let parts = parts_exonerees(lignes, base)?;
    let exonere: Montant = parts.iter().map(|(_, m)| *m).sum();
    if exonere.est_nul() {
        return Ok((base, None));
    }
    let dues: Montant = lignes.iter().filter(|l| parts.iter().any(|(id, _)| l.est(id))).map(|l| l.montant_sal).sum();
    let ligne = LigneCotisation {
        id: EXONERATION,
        famille: FAMILLE_ALLEGEMENTS,
        libelle: "Exonération de cotisations salariales de l'apprenti".into(),
        base: BaseDeCotisation::Montant(base),
        taux_pat: None,
        montant_pat: Montant::ZERO,
        taux_sal: dues.rapport(cotisee).map(|r| socle::grandeurs::courte(r.en_taux().a_deux_decimales())),
        montant_sal: -exonere,
        masquer_base_et_taux: false,
    };
    Ok((base, Some(ligne)))
}

/// LE SALAIRE NON IMPOSABLE QUE PORTENT DES ASSIETTES (`Assiette::ApprentiNonImposable`) ; zero d'un autre contrat.
pub(crate) fn non_imposable_de(bases: &std::collections::BTreeMap<Assiette, BaseDeCotisation>) -> Montant {
    match bases.get(&Assiette::ApprentiNonImposable) {
        Some(BaseDeCotisation::Montant(m)) => *m,
        Some(BaseDeCotisation::Heures(_)) | None => Montant::ZERO,
    }
}

/// LE SALAIRE NON IMPOSABLE D'UN APPRENTI SUR UNE PAIE de net imposable `net` : « dans une limite annuelle égale au montant
/// annuel du salaire minimum de croissance » (CGI 81 bis), les paies d'avant de l'annee (`deja`) comprises. Le montant
/// annuel est celui des douze mois de l'annee, chacun au SMIC de son dernier jour ; un mois a venir, au dernier SMIC connu.
pub(crate) fn non_imposable(ctx: &Contexte, net: Montant, mois: Mois, deja: impl FnOnce() -> R<Montant>) -> R<Montant> {
    if net <= Montant::ZERO {
        return Ok(Montant::ZERO);
    }
    let mut annuel = Montant::ZERO;
    for m in mois.annee().les_mois() {
        annuel += regles::smic_mensuel(ctx.smic(&m.dernier_jour())?);
    }
    Ok(net.min((annuel - deja()?).max(Montant::ZERO)))
}

/// Le minimum d'un contrat d'alternance (`minimum`).
pub(crate) enum MinimumDuContrat {
    SansAlternance,
    /// L'apprentissage finit dans ce mois : chaque periode se juge pour elle (`Paie::elementaires`), le mois entier non.
    FinDansLeMois,
    /// Son minimum depend de son age, et sa fiche ne dit pas sa naissance.
    NaissanceInconnue,
    DeLAlternance(droit::alternance::Minimum),
}

/// LE MINIMUM DE LA PAIE `eng`, d'un salarie ne le `naissance`, en apprentissage ou en professionnalisation. L'annee
/// d'apprentissage est celle du premier jour paye : un mois ou elle change n'est pas juge au taux de l'annee qui commence. Le
/// mois ou finit une professionnalisation, dont la paie ne se coupe pas (`periodes::bornes`), se juge a son minimum.
pub(crate) fn minimum(eng: &Engagement, naissance: Option<&Jour>) -> R<MinimumDuContrat> {
    let payee = eng.periode_payee()?;
    use droit::alternance::ContratDAlternance as C;
    let finit = eng.alternance.as_ref().filter(|a| a.jusqu_au.is_some_and(|f| payee.debut() <= f && f < payee.fin())).map(|a| &a.contrat);
    let contrat = match finit {
        Some(C::Apprentissage(_)) => return Ok(MinimumDuContrat::FinDansLeMois),
        Some(c @ C::Professionnalisation { .. }) => Some(c),
        None => eng.alternance_en_cours()?,
    };
    let Some(contrat) = contrat else { return Ok(MinimumDuContrat::SansAlternance) };
    let Some(naissance) = naissance else { return Ok(MinimumDuContrat::NaissanceInconnue) };
    contrat.minimum(naissance, &eng.contrat().debut(), &payee.debut()).map(MinimumDuContrat::DeLAlternance)
}

/// LE SALAIRE MENSUEL MINIMUM QUE PREND LA CARTE D'UN SALARIE EN ALTERNANCE qui ne dit pas encore le sien : sa part du SMIC,
/// pour les heures par mois du contrat, au dernier jour de `mois`. `None` : elle n'en dit pas une en cours, ou il manque son
/// annee, son debut, ses heures ou la naissance du salarie. Le minimum de la convention, quand il vaut, se dit sur la carte
/// (`minima::avertissements`).
pub fn salaire_minimum(ctx: &Contexte, c: &Carte, mois: Mois) -> R<Option<MontantUnitaire>> {
    use droit::alternance::ContratDAlternance as C;
    use droit::natures::NatureDeContrat as N;
    let jour = mois.dernier_jour();
    let en_cours = |fin: Option<Jour>| fin.is_some_and(|f| f >= jour);
    let contrat = if c.nature == Some(N::Apprentissage) || (c.nature == Some(N::Cdi) && en_cours(c.fin_d_apprentissage)) {
        let (Some(annee_au_debut), Some(diplome)) = (c.annee_d_apprentissage, c.diplome_prepare) else { return Ok(None) };
        C::Apprentissage(regles::Formation { annee_au_debut, diplome })
    } else if c.nature == Some(N::Professionnalisation) || (c.nature == Some(N::Cdi) && en_cours(c.fin_de_professionnalisation)) {
        C::Professionnalisation { bac_pro: c.bac_pro == Some(true) }
    } else {
        return Ok(None);
    };
    let (Some(debut), Some(heures), Some(salarie)) = (c.debut, c.quotite_contrat, &c.salarie) else { return Ok(None) };
    let Some(naissance) = ctx.fiche_de(salarie)?.date_naissance.dite().copied() else { return Ok(None) };
    let part = contrat.minimum(&naissance, &debut, &jour)?.part_du_smic;
    Ok(Some((heures * ctx.smic(&jour)?).fois_taux(part).au_centime().pour_une_unite()))
}
