//! LA PAIE D'UN CONTRAT D'APPRENTISSAGE (`droit::contrat_d_apprentissage` porte ses regles et leurs textes) : la part de sa
//! remuneration qui ne cotise pas, celle qui n'est pas imposable, et son salaire minimum.

use droit::contexte::Contexte;
use droit::contrat_d_apprentissage as regles;
use droit::fiche::Lue as _;
use droit::assiette::Assiette;
use socle::conditions::{BacPro, DejaCeNiveau};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Brut, Heures, Montant, NombreDeMois, Par, Smic};
use socle::mois::Mois;

pub use ::calcul::apprenti::{parts_exonerees, EXONERATION};

use crate::calcul::{BaseDeCotisation, Paie};
use crate::saisie::Carte;
use crate::Engagement;

/// L'EXONERATION DE LA PAIE `eng`, au SMIC horaire `smic` ; `None` : ce n'est pas la paie d'un apprenti.
pub(crate) fn exoneration(eng: &Engagement, smic: Par<Smic, Heures>) -> R<Option<regles::Exoneration>> {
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
    let Some(base) = p.bases.get(&Assiette::ApprentiExonere) else {
        // Sans l'indemnite de rupture au-dela du du, que rien n'abat (`RubriqueDuMois::csg_sans_abattement`).
        let sans_abattement = crate::calcul::sans_abattement(&p.remuneration, |l| l.soumis.vraie())?;
        return Ok(p.brut.montant() - sans_abattement);
    };
    let exonere = base.en_euros(Assiette::ApprentiExonere)?;
    match exoneration(&p.engagement, p.smic)? {
        Some(e) if e.csg_au_dela => Ok(p.brut.montant() - exonere),
        Some(_) | None => Ok(Montant::ZERO),
    }
}

/// LE SALAIRE NON IMPOSABLE QUE PORTENT DES ASSIETTES (`Assiette::ApprentiNonImposable`) ; zero d'un autre contrat.
pub(crate) fn non_imposable_de(bases: &std::collections::BTreeMap<Assiette, BaseDeCotisation>) -> Montant {
    match bases.get(&Assiette::ApprentiNonImposable) {
        Some(BaseDeCotisation::Montant(m)) => *m,
        Some(BaseDeCotisation::Heures(_)) | None => Montant::ZERO,
    }
}

/// CE QUE L'ANNEE LAISSE ENCORE NON IMPOSABLE du salaire d'un apprenti ou de la gratification d'un stagiaire avant la paie du
/// mois `mois` : « dans une limite annuelle égale au montant annuel du salaire minimum de croissance » (CGI 81 bis), les
/// paies d'avant de l'annee (`deja`) comprises. Le montant annuel est celui des douze mois de l'annee, chacun au SMIC de son
/// dernier jour ; un mois a venir, au dernier SMIC connu.
pub(crate) fn reste_non_imposable(mois: Mois, deja: impl FnOnce() -> R<Montant>) -> R<Montant> {
    let mut annuel = Montant::ZERO;
    for m in mois.annee().les_mois() {
        annuel += regles::smic_mensuel(droit::contexte::smic(&m.dernier_jour())?)?.montant();
    }
    Ok((annuel - deja()?).max(Montant::ZERO))
}

/// Le minimum d'un contrat d'alternance (`minimum`).
pub(crate) enum MinimumDuContrat {
    SansAlternance,
    /// L'apprentissage finit dans ce mois : chaque periode se juge pour elle (`Paie::elementaires`), le mois entier non.
    FinDansLeMois,
    /// Son minimum depend de son age, et sa fiche ne dit pas sa naissance.
    NaissanceInconnue(droit::avis::Selon),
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
    let Some(naissance) = naissance else { return Ok(MinimumDuContrat::NaissanceInconnue(contrat.textes_des_minimums()?)) };
    contrat.minimum(naissance, &eng.contrat().debut(), &payee.debut()).map(MinimumDuContrat::DeLAlternance)
}

/// LE SALAIRE MENSUEL MINIMUM QUE PREND LA CARTE D'UN SALARIE EN ALTERNANCE qui ne dit pas encore le sien : sa part du SMIC,
/// pour les heures par mois du contrat, au dernier jour de `mois`. `None` : elle n'en dit pas une en cours, ou il manque son
/// annee, son debut, ses heures ou la naissance du salarie. Le minimum de la convention, quand il vaut, se dit sur la carte
/// (`minima::avertissements`).
pub fn salaire_minimum(ctx: &Contexte, c: &Carte, mois: Mois) -> R<Option<Par<Brut, NombreDeMois>>> {
    use droit::alternance::ContratDAlternance as C;
    use droit::natures::NatureDeContrat as N;
    let jour = mois.dernier_jour();
    let en_cours = |fin: Option<Jour>| fin.is_some_and(|f| f >= jour);
    let contrat = if c.nature == Some(N::Apprentissage) || (c.nature == Some(N::Cdi) && en_cours(c.fin_d_apprentissage)) {
        let (Some(annee_au_debut), Some(diplome)) = (c.annee_d_apprentissage, c.diplome_prepare) else { return Ok(None) };
        C::Apprentissage(regles::Formation { annee_au_debut, diplome, deja_ce_niveau: DejaCeNiveau::si(droit::fiche::cochee(c.deja_ce_niveau)) })
    } else if c.nature == Some(N::Professionnalisation) || (c.nature == Some(N::Cdi) && en_cours(c.fin_de_professionnalisation)) {
        C::Professionnalisation { bac_pro: BacPro::si(droit::fiche::cochee(c.bac_pro)) }
    } else {
        return Ok(None);
    };
    let (Some(debut), Some(heures), Some(salarie)) = (c.debut, c.quotite_contrat, &c.salarie) else { return Ok(None) };
    let Some(naissance) = ctx.fiche_de(salarie)?.date_naissance.dite().copied() else { return Ok(None) };
    let part = contrat.minimum(&naissance, &debut, &jour)?.part_du_smic;
    Ok(Some(Par::<Brut, NombreDeMois>::dit((droit::contexte::smic(&jour)? * heures).fois_taux(part).au_centime().montant())))
}
