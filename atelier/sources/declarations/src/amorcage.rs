//! Le signalement d'amorcage des donnees variables (SADV), nature 08.
//!
//! La seule facon de DEMANDER a la DGFiP le taux de prelevement a la source
//! d'un salarie. Un signalement, un individu : l'envoi, la declaration,
//! l'entreprise, l'etablissement, l'individu, le contrat -- et rien de ce qui
//! se paye. `Echec::Impossible` est la regle de la norme qui s'oppose.

use droit::fiche::Lue as _;
use std::collections::HashSet;

use engagement::calcul::Paie;
use droit::contexte::{aujourdhui, Contexte};
use socle::date::{Anciennete, Duree, Jour};
use crate::dsn::{
    affiliations, bloc_anciennete, bloc_contrat, usage_admet, Fichier, RangDuContrat, LOGICIEL, VERSION,
};
use crate::fctu::Echec;
use socle::fichiers::repr;
use socle::echec::R;
use droit::nature_declaration::NatureDEvenementDeclencheur;
use droit::natures::{IdentifiantDeDeclaration, NumeroDOrdre};
use droit::type_declaration::TypeDeLaDeclaration;

pub const NATURE: droit::nature_declaration::NatureDeLaDeclaration = droit::nature_declaration::NatureDeLaDeclaration::SignalementAmorcage;
pub const EMBAUCHE: NatureDEvenementDeclencheur = NatureDEvenementDeclencheur::Embauche;
pub const CHANGEMENT_DE_LOGICIEL: NatureDEvenementDeclencheur = NatureDEvenementDeclencheur::ChangementDeDeclarant;

/// Les types qu'un amorcage admet. Pas de « 03 - annule et remplace integral » : « CCH-15 : Le type de declaration "03 -
/// declaration annule et remplace integral" est interdit pour une nature de declaration (S20.G00.05.001) "08 -
/// Signalement amorcage des donnees variables". » (cahier technique 2026.1, p. 135,
/// `atelier/reference/norme-dsn/texte/bloc-S20.G00.05.txt`). Un amorcage se corrige en l'annulant, puis en en deposant
/// un nouveau (§ 1.4.3.4, p. 15).
const ADMIS: [TypeDeLaDeclaration; 2] = [TypeDeLaDeclaration::Normale, TypeDeLaDeclaration::Annule];

/// `amorcage-base.json`.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Base {
    #[serde(deserialize_with = "socle::forme::non_lue")]
    quoi: socle::forme::NonLue,
    #[serde(deserialize_with = "socle::forme::non_lue")]
    note: socle::forme::NonLue,
    motifs: Motifs,
}

/// Les natures d'evenement declencheur (S20.G00.05.011).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Motifs {
    #[serde(deserialize_with = "socle::forme::non_lue")]
    note: socle::forme::NonLue,
    codes: Vec<Motif>,
}

/// Une nature d'evenement declencheur : son code, son libelle, et si le moteur l'emet (`saisissable`). `dgfip` et
/// `organismes_complementaires` disent a qui la norme destine l'amorcage : le moteur ne les lit pas.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Motif {
    code: NatureDEvenementDeclencheur,
    libelle: String,
    saisissable: bool,
    #[serde(deserialize_with = "socle::forme::non_lue")]
    dgfip: socle::forme::NonLue,
    #[serde(deserialize_with = "socle::forme::non_lue")]
    organismes_complementaires: socle::forme::NonLue,
}

fn motifs_de_la_norme() -> R<std::sync::Arc<Base>> {
    static CACHE: std::sync::OnceLock<std::sync::Arc<Base>> = std::sync::OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/amorcage-base.json"), socle::du_logiciel!("Les motifs d'amorçage livrés avec le logiciel ne se lisent pas."), Ok)
}

/// Le libelle du motif ; un motif que la norme ne connait pas refuse en le nommant.
pub fn libelle_motif(motif: NatureDEvenementDeclencheur) -> R<String> {
    match motifs_de_la_norme()?.motifs.codes.iter().find(|c| c.code == motif) {
        Some(c) => Ok(c.libelle.clone()),
        None => Err(socle::echec::cle(socle::mots!("Le motif « {} » n'est pas un motif d'amorçage de la norme.", motif), "motif")),
    }
}

/// Les parametres de `generer`, avec leurs defauts.
pub struct Options {
    pub motif: NatureDEvenementDeclencheur,
    pub type_declaration: TypeDeLaDeclaration,
    pub ordre: NumeroDOrdre,
    pub remplace: Option<IdentifiantDeDeclaration>,
    pub mode: socle::mode::Mode,
    pub date_constitution: Option<Jour>,
}

/// `verifier` : refuse ce que la norme -- ou le bon sens de la demande -- refuse.
pub fn verifier(paie: &Paie, motif: NatureDEvenementDeclencheur, type_declaration: TypeDeLaDeclaration, remplace: Option<IdentifiantDeDeclaration>) -> Result<(), Echec> {
    let impossible = |refus: socle::echec::Echec| Err(Echec::impossible(refus));
    let base = motifs_de_la_norme()?;
    let tous = &base.motifs.codes;
    let m = match tous.iter().find(|c| c.code == motif) {
        Some(m) => m,
        None => {
            return impossible(socle::refus!(
                "Nature d'événement déclencheur {} inconnue de la norme (S20.G00.05.011). Les sept valeurs sont \
dans amorcage-base.json.",
                repr(motif.code())
            ))
        }
    };
    if !m.saisissable {
        let portes: Vec<String> = tous
            .iter()
            .filter(|c| c.saisissable)
            .map(|c| format!("{} ({})", c.code, c.libelle))
            .collect();
        return impossible(socle::refus!(
            "Le motif {} ({}) existe dans la norme, mais ce moteur ne l'émet pas : il sert l'affiliation aux \
organismes complémentaires, pas la demande d'un taux de PAS. Les deux portes d'un salarié sont {}.",
            motif,
            m.libelle,
            portes.join(" et ")
        ));
    }
    if type_declaration == TypeDeLaDeclaration::AnnuleEtRemplace {
        return impossible(
            socle::refus!("Une demande de taux ne s'annule et ne se remplace pas d'un seul envoi. Annulez d'abord le dernier envoi \
validé (type 04), puis refaites la demande (type 01).")
                .selon(&droit::avis::textes()?.amorcage_sans_remplacement),
        );
    }
    if !ADMIS.contains(&type_declaration) {
        return impossible(socle::refus!(
            "Type de déclaration {}. Un signalement d'amorçage est {}.",
            repr(type_declaration.code()),
            ADMIS.iter().map(|t| format!("<< {} - {} >>", t.code(), t.libelle())).collect::<Vec<_>>().join(", ")
        ));
    }
    let libelle_type = type_declaration.libelle();
    if type_declaration == TypeDeLaDeclaration::Annule && remplace.is_none() {
        return impossible(socle::refus!(
            "Un signalement << {} >> doit viser la déclaration qu'il reprend : l'identifiant du \
dernier envoi VALIDÉ par le point de dépôt, lu sur son certificat de conformité. Sans lui, la plate-forme rend \
B1-208-08.",
            libelle_type
        ).selon(&droit::avis::textes()?.dernier_envoi_valide));
    }
    if type_declaration == TypeDeLaDeclaration::Normale && remplace.is_some() {
        return impossible(
            socle::refus!("Un signalement normal n'en remplace aucun : seuls une annulation et un remplacement nomment la déclaration qu'ils visent.")
                .selon(&droit::avis::textes()?.declaration_remplacee),
        );
    }

    // Le NIR, et pas un numero technique temporaire : sans NIR, la DGFiP n'a
    // personne a qui repondre.
    if paie.salarie.nir.dite().is_none() {
        let qui = paie.salarie.id.to_string();
        return impossible(socle::refus!(
            "{} n'a pas de numéro de sécurité sociale : les impôts ne donnent pas de taux sans lui. Son prélèvement à la \
source suit le barème jusqu'à ce que la caisse lui donne son numéro ; saisissez-le alors sur sa fiche ({}).",
            qui,
            droit::page!(Salaries)
        ));
    }
    Ok(())
}

/// Le fichier d'un signalement d'amorcage, pret a deposer, et ce que son en-tete porte (`dsn_ecrite::TraceDeLaDsn` :
/// l'evenement, le debut du contrat ; au changement de logiciel, qui ne declare aucun contrat, sa constitution).
pub fn generer(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, paie: &Paie, o: &Options, departs: &engagement::departs::Departs) -> Result<(String, crate::dsn_ecrite::TraceDeLaDsn), Echec> {
    verifier(paie, o.motif, o.type_declaration, o.remplace)?;
    let ctx = &ctx.au(&paie.engagement.contrat().debut())?;
    let e = &paie.engagement;
    let s = &paie.salarie;
    let ent = &ctx.entreprise;
    ctx.exiger_lisible(droit::fiche::CeQueRegleUneCase::UnEcrit, Some(e.contrat().debut()), [&paie.salarie.id], paie.spectacle.as_ref().map(|s| &s.cle))?;
    crate::dsn::exiges(ent, std::iter::once(&paie.salarie), paie.declaree_a_la_caisse_des_conges()?)?;
    let constitution = match o.date_constitution {
        Some(j) => j,
        None => aujourdhui()?,
    };
    // Le bareme ne se lit pas ici : le taux AT/MP et la place d'une affiliation (70.012) sont interdits en nature 08 ;
    // le bloc 70 n'y porte que la reference de l'adhesion (70.013), que les organismes disent (`dsn::affiliations`).
    // Aucune contribution du mois (la CASC-SVP, une contribution de branche) : elles se rattachent aux paies d'un mois
    // que l'amorcage ne declare pas, et aucun texte depose ne dit qu'un amorcage les attend (la fiche de codification
    // de la CASC-SVP, `casc-svp-fiche-codification-dsn-202606.txt`, ne parle que de la mensuelle). Les blocs 15 et 70
    // lisent ce meme fait.
    let effectifs = ctx.effectif()?;
    let du_contrat = crate::dsn::CompagnieDuContrat::amorcage(ent, &effectifs);
    let remplace = o.remplace;

    // La version de la norme d'un signalement suit le jour ou il est constitue (`norme-dsn-base.json`, une inference).
    let norme = crate::norme::du_signalement(&constitution)?;
    let mut f = Fichier::en_norme(norme);
    // ------------------------------------------------------------ S10 envoi
    f.add(droit::rubrique!("S10.G00.00.001"), LOGICIEL);
    f.add(droit::rubrique!("S10.G00.00.002"), LOGICIEL);
    f.add(droit::rubrique!("S10.G00.00.003"), VERSION);
    f.add(droit::rubrique!("S10.G00.00.005"), droit::natures::ListeDeLaNorme::code_de_la_norme(o.mode));
    f.ecrire_la_version()?;
    f.add(droit::rubrique!("S10.G00.00.007"), "01");
    // << 02 - envoi neant >> n'a pas de sens ici.
    f.add(droit::rubrique!("S10.G00.00.008"), "01");
    f.add_case(droit::rubrique!("S10.G00.01.001"), &ent.siren, &ent, droit::fiche::CaseEntreprise::Siret)?;
    f.add_case(droit::rubrique!("S10.G00.01.002"), &ent.nic, &ent, droit::fiche::CaseEntreprise::Siret)?;
    f.add_case(droit::rubrique!("S10.G00.01.003"), &ent.raison_sociale, &ent, droit::fiche::CaseEntreprise::RaisonSociale)?;
    f.add_case(droit::rubrique!("S10.G00.01.004"), &ent.adresse, &ent, droit::fiche::CaseEntreprise::Adresse)?;
    f.add_case(droit::rubrique!("S10.G00.01.005"), &ent.code_postal, &ent, droit::fiche::CaseEntreprise::CodePostal)?;
    f.add_case(droit::rubrique!("S10.G00.01.006"), &ent.commune, &ent, droit::fiche::CaseEntreprise::Commune)?;
    f.add_complement(droit::rubrique!("S10.G00.01.009"), &ent.complement_adresse);
    crate::dsn::contact_emetteur(&mut f, ent)?;

    // ---------------------------------------------------------- S20 declaration
    f.ecrire_code(NATURE)?;
    f.ecrire_code(o.type_declaration)?;
    f.add(droit::rubrique!("S20.G00.05.003"), "11");
    f.add(droit::rubrique!("S20.G00.05.004"), o.ordre);
    if let Some(r) = remplace {
        f.add(droit::rubrique!("S20.G00.05.006"), r);
    }
    f.add(droit::rubrique!("S20.G00.05.007"), constitution.jjmmaaaa());
    // La rubrique qui fait tout le message : sans elle, le point de depot ne
    // sait pas a qui transmettre le signalement (fiche 2984).
    f.add(droit::rubrique!("S20.G00.05.011"), o.motif);
    // L'etablissement est celui du salarie, comme dans ses mensuelles (`droit::bareme::entreprise_du_salarie`) : le NIC est
    // une donnee identifiante (cahier technique DSN 2026.1, § 2.5.1, p. 67).
    let etab = droit::bareme::entreprise_du_salarie(ent, &paie.salarie)?;
    // Le changement de logiciel nomme l'etablissement qui declarait le dernier contrat connu du salarie (S20.G00.05.012,
    // p. 138) : le sien.
    let changement = o.motif == CHANGEMENT_DE_LOGICIEL;
    if changement {
        let siret = match &etab.siret {
            Some(s) => s.clone(),
            None => droit::fiche::Siret::de(etab.siren.exigee(&etab, droit::fiche::CaseEntreprise::Siret)?, etab.nic.exigee(&etab, droit::fiche::CaseEntreprise::Siret)?),
        };
        f.add(droit::rubrique!("S20.G00.05.012"), siret.to_string());
    }
    crate::dsn::contact_chez_le_declare(&mut f, ent)?;

    // ------------------------------------------------------------ S21 entreprise
    f.add_case(droit::rubrique!("S21.G00.06.001"), &ent.siren, &ent, droit::fiche::CaseEntreprise::Siret)?;
    f.add_case(droit::rubrique!("S21.G00.06.002"), &ent.nic, &ent, droit::fiche::CaseEntreprise::Siret)?;
    for (rub, case, cle) in [
        (droit::rubrique!("S21.G00.11.001"), &etab.nic.en_texte(), droit::fiche::CaseEntreprise::Siret),
        (droit::rubrique!("S21.G00.11.002"), &etab.naf.en_texte(), droit::fiche::CaseEntreprise::Naf),
        (droit::rubrique!("S21.G00.11.003"), &etab.adresse.en_texte(), droit::fiche::CaseEntreprise::Adresse),
        (droit::rubrique!("S21.G00.11.004"), &etab.code_postal.en_texte(), droit::fiche::CaseEntreprise::CodePostal),
        (droit::rubrique!("S21.G00.11.005"), &etab.commune.en_texte(), droit::fiche::CaseEntreprise::Commune),
    ] {
        // Le code APET : obligatoire en amorcage en P26V01, retire de la norme P27V01 (cahier 2027.1.1, p. 145).
        if rub == droit::rubrique!("S21.G00.11.002") && !usage_admet(&f, droit::rubrique!("S21.G00.11.002"), NATURE)? {
            continue;
        }
        f.add_case(rub, case, &etab, cle)?;
        if rub == droit::rubrique!("S21.G00.11.005") {
            f.add_complement(droit::rubrique!("S21.G00.11.006"), &etab.complement_adresse);
        }
    }

    // Les adhesions prevoyance que le contrat designe, et elles seules -- sauf
    // au changement de logiciel, qui n'affilie rien.
    let orgs = mur::organismes(ctx)?;
    let rattachees: HashSet<droit::organismes::ReferenceDAdhesion> = if changement {
        HashSet::new()
    } else {
        // Celles auxquelles le salarie est affilie a l'embauche (`dsn::rattachements`) : un bloc 15 que nul bloc 70 ne
        // cite n'aurait personne de couvert ; les contributions du mois sont celles que lit son bloc 70 (`du_contrat`).
        let refs = affiliations(&orgs, &*e.nat()?, du_contrat.contributions(), &e.periode_payee()?)?;
        crate::dsn::rattachements(paie, &orgs, ent, refs)?.into_iter().map(|a| a.reference).collect()
    };
    for a in &orgs.adhesions_prevoyance {
        if !rattachees.contains(&a.reference) {
            continue;
        }
        f.add(droit::rubrique!("S21.G00.15.001"), &a.libelle);
        f.add(droit::rubrique!("S21.G00.15.002"), &a.delegataire);
        f.add(droit::rubrique!("S21.G00.15.005"), &a.reference);
    }

    // ------------------------------------------------------------ S21 individu
    crate::dsn::bloc_individu(&mut f, NATURE, s, true, e.formation_en_cours()?)?;
    crate::ntt::poser_ntt(&mut f, ent, s, crate::changements_individu::derniere_declaree(ctx, compagnie, &paie.salarie, &e.contrat().debut(), departs)?.as_ref())?;

    // ------------------------------------------------------------ S21 contrat
    if !changement {
        // Les emplois multiples (`40.036`) : les autres contrats du salarie dans le mois de l'embauche.
        let du_mois = crate::dsn::contrats_du_mois(ctx, compagnie, e.periode_payee()?.debut().mois_civil(), departs)?;
        let emplois = crate::dsn::emplois_multiples(paie, &du_mois.iter().collect::<Vec<_>>());
        bloc_contrat(&mut f, paie, &etab, &orgs, RangDuContrat::PREMIER, &du_contrat, false, &[], NATURE, emplois)?;
        // L'anciennete, due des qu'une adhesion prevoyance est declaree.
        // Elle part de `date_anciennete` de la fiche, que la validation du premier engagement pose (comme le FCTU).
        let depuis = *s.date_anciennete.exigee(&s, droit::fiche::CaseSalarie::DateAnciennete)?;
        // La norme interdit zero (CCH-12) : un debut avant la date d'anciennete en declare un jour.
        let jours = Anciennete::en_jours(&depuis, &e.contrat().debut());
        bloc_anciennete(&mut f, paie, if jours.nulle() { Duree::jours(1) } else { jours })?;
    }

    let n = f.lignes.len() + 2;
    f.add(droit::rubrique!("S90.G00.90.001"), n);
    f.add(droit::rubrique!("S90.G00.90.002"), "1");
    let texte = f.texte();
    crate::usages::verifier_fichier(&texte)?;
    crate::formats::verifier_fichier(&texte)?;
    crate::ntt::verifier_fichier(&texte)?;
    let trace = crate::dsn_ecrite::TraceDeLaDsn {
        nature: NATURE,
        envoi: o.mode,
        type_declaration: o.type_declaration,
        ordre: o.ordre,
        declare: socle::mois::MoisOuJour::Jour(if changement { constitution } else { e.contrat().debut() }),
        constitution,
        etablissement: etab.nic.exigee(&etab, droit::fiche::CaseEntreprise::Siret)?.clone(),
    };
    Ok((texte, trace))
}
