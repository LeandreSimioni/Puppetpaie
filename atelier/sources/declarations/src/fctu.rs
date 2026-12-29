//! Le signalement de fin de contrat de travail unique, nature 07.
//!
//! Il porte l'evenement ET la paie du solde de tout compte (cahier technique
//! 2026.1 p. 107) : un individu, un contrat, un bloc 62 et un bloc 63
//! obligatoires, ni bordereau ni ordre de telepaiement. Les controles qui lui
//! sont propres (CCH-14, CCH-15, CCH-11) sont tenus ici ; `Echec::Impossible` est la regle de la norme qui s'oppose.

use droit::avis::Avis;
use droit::fiche::Lue as _;
use droit::{detail, dit};

use droit::base_assujettie::BaseAssujettie;
use droit::contexte::{aujourdhui, Contexte};
use socle::date::{Jour, Periode};
use crate::dsn::{
    autre_revenu, bases_et_cotisations, bloc_anciennete, bloc_contrat_fctu, primes_et_indemnites,
    remunerations, usage_admet, Arret, Fichier, RangDuContrat, LOGICIEL, VERSION,
};
use droit::natures::ConnuDeLaDsn;
use engagement::Engagement;
use socle::echec::{Classe, R};
use socle::grandeurs::Signe;
use socle::fichiers::repr;
use droit::natures::{IdentifiantDeDeclaration, NumeroDOrdre, RubriqueDeLaNorme, TypeDeRemuneration};
use droit::type_declaration::TypeDeLaDeclaration;
use droit::preavis::{TransactionEnCours, TypeDePreavis};
use droit::type_de_prime::TypeDePrime;

pub const NATURE: droit::nature_declaration::NatureDeLaDeclaration = droit::nature_declaration::NatureDeLaDeclaration::SignalementFinDeContrat;
/// CCH-14 (cahier technique p. 293) : la base assujettie de prevoyance n'a
/// pas sa place dans un signalement de fin de contrat.
const BASES_INTERDITES: [BaseAssujettie; 1] = [BaseAssujettie::PrevoyanceSanteRetraite];
/// Les types qu'un FCTU admet : pas de « 02 » ni de « 05 », qui ne sont « autorises que pour une nature de declaration
/// "01 - DSN Mensuelle" » (CCH-14, `atelier/reference/norme-dsn/texte/bloc-S20.G00.05.txt` l. 70-71).
const ADMIS: [TypeDeLaDeclaration; 3] = [TypeDeLaDeclaration::Normale, TypeDeLaDeclaration::AnnuleEtRemplace, TypeDeLaDeclaration::Annule];

/// Un refus d'un signalement : `Impossible` est la regle de la norme qui s'oppose (un refus ne la ou elle s'oppose, de
/// classe `Refuse`) ; `Autre` tout le reste.
#[derive(Debug, Clone)]
pub enum Echec {
    Impossible(socle::echec::Echec),
    Autre(socle::echec::Echec),
}

impl From<socle::echec::Echec> for Echec {
    fn from(e: socle::echec::Echec) -> Echec {
        Echec::Autre(e)
    }
}

impl Echec {
    /// La regle de la norme qui s'oppose : `refus`, sa phrase et le texte qu'elle applique.
    pub fn impossible(refus: socle::echec::Echec) -> Echec {
        Echec::Impossible(refus.reclasser(Classe::Refuse))
    }

    /// Le refus, de la classe `classe` que son lecteur lui donne ; il garde ce qu'il porte a part.
    pub fn en_classe(self, classe: Classe) -> socle::echec::Echec {
        match self {
            Echec::Impossible(e) | Echec::Autre(e) => e.reclasser(classe),
        }
    }
}

/// `fctu-base.json`, lu par sa forme (`droit::preavis::base`).
fn nomenclatures() -> R<std::sync::Arc<droit::preavis::BaseFctu>> {
    droit::preavis::base()
}

/// `FinDeContrat.libelle_preavis` : le libelle du type de preavis ; un type que la nomenclature ne connait pas refuse en
/// le nommant.
pub fn libelle_preavis(type_preavis: TypeDePreavis) -> R<String> {
    match nomenclatures()?.types_preavis.du_code(type_preavis) {
        Some(c) => Ok(c.libelle.clone()),
        None => Err(socle::echec::cle(socle::mots!("Le type de préavis « {} » n'est pas dans la nomenclature de la DSN.", type_preavis), "type_preavis")),
    }
}

/// Le code par defaut d'une nomenclature.
fn defaut<T: Copy>(n: &droit::preavis::Nomenclature<T>, quoi: &str) -> R<T> {
    n.defaut().ok_or_else(|| socle::echec::livree(&droit::preavis::FCTU, quoi))
}

/// La fin d'un contrat, telle qu'elle se declare. Le dernier jour travaille et paye
/// (S21.G00.62.006) n'y est pas : il se lit sur le contrat, par `dernier_jour_paye`, comme dans la mensuelle.
#[derive(Debug, Clone)]
pub struct FinDeContrat {
    pub fin: Jour,
    pub motif: droit::natures::MotifDeRupture,
    pub mois_rattachement: socle::mois::Mois,
    pub type_preavis: TypeDePreavis,
    pub preavis_debut: Option<Jour>,
    pub preavis_fin: Option<Jour>,
    pub notification: Option<Jour>,
    pub signature_convention: Option<Jour>,
    pub engagement_licenciement: Option<Jour>,
    pub transaction: Option<TransactionEnCours>,
}


// ------------------------------------------------ le dernier jour travaille et paye

/// Le type de preavis (S21.G00.63.001) est-il un preavis NON effectue ? Le drapeau `non_effectue` de
/// `fctu-base.json` : 02, 03, 10, 50, 51, 61, que nomme la CCH-12 de S21.G00.62.006 (cahier technique DSN 2026.1,
/// p. 275). Un type inconnu refuse.
pub fn preavis_non_effectue(type_preavis: TypeDePreavis) -> R<bool> {
    match nomenclatures()?.types_preavis.du_code(type_preavis) {
        Some(c) => Ok(c.non_effectue == Some(true)),
        None => Err(socle::refus!(
            "Type de préavis {} inconnu de la norme : choisissez-le dans la liste.",
            repr(type_preavis.code())
        )),
    }
}

// ------------------------------------------------ le type de preavis et ce que la paie verse

/// Les lignes d'une paie declarees en indemnite compensatrice de preavis (S21.G00.52.001), en (code, libelle).
pub fn indemnites_de_preavis_versees(paie: &engagement::calcul::Paie) -> R<Vec<(TypeDePrime, String)>> {
    let codes = droit::preavis::codes_52_de_l_indemnite_de_preavis()?;
    Ok(paie
        .remuneration
        .iter()
        .filter(|l| !l.montant.est_nul())
        .filter_map(|l| l.dsn_bloc52.filter(|c| codes.contains(c)).map(|c| (c, l.libelle.clone())))
        .collect())
}

/// Les controles de S21.G00.62.006 (cahier technique DSN 2026.1, p. 275-276) : CCH-15, le jour tombe dans le contrat
/// (`debut` = 40.001, `fin` = 62.001) ; CCH-12, sur un preavis non effectue, il precede le debut du preavis (63.002).
fn controler_62_006(
    jour_paye: &Jour, debut: &Jour, fin: &Jour, type_preavis: Option<TypeDePreavis>, debut_preavis: Option<&Jour>,
) -> R<()> {
    let textes = droit::avis::textes()?;
    if jour_paye > fin {
        return Err(socle::refus!(
            "Le dernier jour travaillé et payé au salaire habituel ({}) est postérieur à la fin du contrat ({}).",
            jour_paye.iso(),
            fin.iso()
        ).selon(&textes.dernier_jour_paye_du_contrat));
    }
    if jour_paye < debut {
        return Err(socle::refus!(
            "Le dernier jour travaillé et payé au salaire habituel ({}) est antérieur au début du contrat ({}).",
            jour_paye.iso(),
            debut.iso()
        ).selon(&textes.dernier_jour_paye_du_contrat));
    }
    if let (Some(t), Some(dp)) = (type_preavis, debut_preavis) {
        if preavis_non_effectue(t)? && jour_paye >= dp {
            return Err(socle::refus!(
                "Préavis « {} » : le dernier jour travaillé et payé au salaire habituel ({}) doit précéder le début du \
préavis ({}).",
                libelle_preavis(t)?,
                jour_paye.iso(),
                dp.iso()
            ).selon(&textes.dernier_jour_avant_le_preavis));
        }
    }
    Ok(())
}

/// S21.G00.62.006, « Dernier jour travaille paye selon le salaire defini par le contrat de travail ou la convention
/// collective » (cahier technique DSN 2026.1, p. 275, `atelier/reference/norme-dsn/texte/bloc-S21.G00.62.txt`) : LA
/// SEULE SOURCE, que lisent la mensuelle (`dsn::bloc_contrat_fctu`, le mois ou le contrat finit) et le FCTU du meme
/// contrat. La mensuelle doit reporter « a l'identique » ce que porte le signalement (§ 2.5.2, p. 68).
///
/// Le jour que la saisie dit (`dernier_jour_paye`) ; sinon la fin du contrat, qui n'est ce jour-la que si le preavis
/// a ete effectue ou qu'il n'y en a pas. Sur un preavis NON effectue (02, 03, 10, 50, 51, 61), le dernier jour paye au
/// salaire habituel precede le debut du preavis (CCH-12) : sans saisie, le moteur refuse plutot que de le deviner.
pub fn dernier_jour_paye(e: &Engagement) -> R<Jour> {
    let numero = e.numero_declare()?;
    let fin = e.contrat().fin().ok_or_else(|| socle::refus!("Le contrat {} n'a pas de fin.", numero))?;
    let preavis = e.preavis.as_ref();
    let type_preavis = preavis.map(|p| p.genre);
    let debut_preavis = preavis.and_then(|p| p.debut);
    let jour_paye = match e.dernier_jour_paye {
        Some(j) => j,
        None => {
            if let Some(t) = type_preavis {
                if preavis_non_effectue(t)? {
                    return Err(socle::refus!(
                        "Contrat {} : préavis « {} », et la saisie ne dit pas le dernier jour travaillé et payé au salaire \
habituel (« Dernier jour payé »). Sur un préavis non effectué, ce n'est pas la fin du contrat ({}) : il \
précède le début du préavis. Saisissez-le.",
                        numero,
                        libelle_preavis(t)?,
                        fin.iso()
                    ).selon(&droit::avis::textes()?.dernier_jour_avant_le_preavis));
                }
            }
            fin
        }
    };
    controler_62_006(&jour_paye, &e.contrat().debut(), &fin, type_preavis, debut_preavis.as_ref())
        .map_err(|m| m.reformuler(|m| format!("Contrat {} : {}", numero, m)))?;
    Ok(jour_paye)
}

// ------------------------------------------------------------- les controles

/// `verifier` : refuse ce que la norme refuse ; rend les avertissements.
pub fn verifier(fin: &FinDeContrat, e: &Engagement, type_declaration: TypeDeLaDeclaration) -> Result<Vec<Avis>, Echec> {
    let textes = droit::avis::textes()?;
    let mut avertissements = Vec::new();
    if !ADMIS.contains(&type_declaration) {
        return Err(Echec::impossible(socle::refus!(
            "Type de déclaration {}. Un FCTU est {}.",
            repr(type_declaration.code()),
            ADMIS.iter().map(|t| format!("{} - {}", t.code(), t.libelle())).collect::<Vec<_>>().join(", ")
        )));
    }
    let nomenclatures = nomenclatures()?;
    let types = &nomenclatures.types_preavis;
    let preavis = match types.du_code(fin.type_preavis) {
        Some(p) => p,
        None => {
            return Err(Echec::impossible(socle::refus!(
                "Type de préavis {} inconnu de la norme : choisissez-le dans la liste.",
                repr(fin.type_preavis.code())
            )))
        }
    };
    let libelle = preavis.libelle.clone();
    let dates = preavis.dates;
    let (debut_p, fin_p) = (fin.preavis_debut, fin.preavis_fin);

    // Le bloc 63 est (1,*) : un FCTU en porte toujours un.
    if dates && !(debut_p.is_some() && fin_p.is_some()) {
        return Err(Echec::impossible(socle::refus!(
            "Préavis « {} » : dites son début et sa fin. Si le contrat n'a pas de préavis, choisissez « pas de clause de \
préavis applicable », sans dates.",
            libelle
        ).selon(&textes.dates_d_un_preavis)));
    }
    if !dates && (debut_p.is_some() || fin_p.is_some()) {
        return Err(Echec::impossible(socle::refus!(
            "Préavis « {} » : il n'a ni début ni fin. Effacez ses dates.",
            libelle
        ).selon(&textes.dates_d_un_preavis)));
    }
    if let (true, Some(pd), Some(pf)) = (dates, debut_p, fin_p) {
        if pf < pd {
            return Err(Echec::impossible(socle::refus!(
                "Préavis : la date de fin ({}) est antérieure à la date de début ({}).",
                pf.iso(),
                pd.iso()
            ).selon(&textes.fin_d_un_preavis)));
        }
        // CCH-16 : le preavis commence apres le debut du contrat.
        if pd < e.contrat().debut() {
            return Err(Echec::impossible(socle::refus!(
                "Préavis : il commence le {}, avant le début du contrat ({}).",
                pd.iso(),
                e.contrat().debut().iso()
            ).selon(&textes.preavis_pendant_le_contrat)));
        }
        // CCH-13 : le preavis commence apres la notification de la rupture.
        if let Some(n) = fin.notification {
            if pd < n {
                return Err(Echec::impossible(socle::refus!(
                    "Préavis : il commence le {}, avant la notification de la rupture ({}).",
                    pd.iso(),
                    n.iso()
                ).selon(&textes.preavis_apres_la_notification)));
            }
        }
    }

    // CCH-11 et CCH-12 du bloc 63 : deux motifs limitent le type de preavis.
    if let Some(limite) = types.permis_au_motif(fin.motif) {
        let permis = &limite.types;
        if !permis.contains(&fin.type_preavis) {
            let conventionnelle = fin.motif == droit::natures::MotifDeRupture::RuptureConventionnelle;
            let mut noms = Vec::new();
            for c in permis {
                let lib = types.du_code(*c).map(|x| x.libelle.clone());
                noms.push(format!("« {} - {} »", c, lib.ok_or_else(|| socle::fichiers::absent(c.code()))?));
            }
            return Err(Echec::impossible(socle::refus!(
                "Préavis « {} » avec le motif de rupture {} : il n'y va que {}. {}",
                libelle,
                fin.motif,
                noms.join(", "),
                if conventionnelle {
                    "Une rupture conventionnelle n'a pas de préavis : sa convention fixe la date de rupture."
                } else {
                    "Une rupture en période d'essai a un délai de prévenance, pas un préavis."
                }
            ).selon(if conventionnelle { &textes.preavis_d_une_rupture_conventionnelle } else { &textes.preavis_d_un_essai })));
        }
    }

    // CCH-11 de S21.G00.62.003 : la notification tombe dans le contrat.
    if let Some(nt_j) = fin.notification {
        if !(e.contrat().contient(&nt_j) && nt_j <= fin.fin) {
            avertissements.push(
                Avis::avertir(dit!("La rupture est notifiée le {}, hors du contrat.", nt_j.jj_mm_aaaa()), &textes.rupture_notifiee_pendant_le_contrat).en_detail(detail!(
                    "Elle se notifie entre le premier jour du contrat, le {}, et sa fin, le {}.",
                    e.contrat().debut().jj_mm_aaaa(),
                    fin.fin.jj_mm_aaaa()
                )),
            );
        }
    }

    // CCH-12 de S21.G00.62.003 : pour ces motifs, la date de notification est obligatoire.
    if fin.notification.is_none() && droit::preavis::notification_exigee(fin.motif)? {
        return Err(Echec::impossible(socle::refus!(
            "Motif de rupture {} : dites le jour où la rupture a été notifiée. Sans lui, le signalement serait refusé. Rien n'est écrit.",
            fin.motif
        ).selon(&textes.notification_obligatoire)));
    }

    // S21.G00.62.006 se lit sur le contrat, comme dans la mensuelle ; ses controles valent aussi contre la fin et le
    // preavis que ce signalement declare (62.001, 63.001, 63.002).
    let jour_paye = dernier_jour_paye(e).map_err(Echec::Impossible)?;
    controler_62_006(&jour_paye, &e.contrat().debut(), &fin.fin, Some(fin.type_preavis), debut_p.as_ref())
        .map_err(Echec::Impossible)?;

    // CCH-11 de S21.G00.62.002 : le motif doit etre autorise pour la nature du contrat (091/092 pas pour un CDD).
    let nat = e.nat()?;
    if let Some(refus) = nat.motif_rupture_refuse(fin.motif, e.en_apprentissage()?, e.numero_declare()?)? {
        return Err(Echec::impossible(refus));
    }

    if nat.stage() {
        return Err(Echec::impossible(socle::refus!("Un stage n'a pas de signalement de fin de contrat : sa fin part dans la DSN du mois.")));
    }

    // La derogation du CDDU (circuit derogatoire, motif 031 d'un contrat infra DSN mensuelle, au calendrier :
    // `ConnuDeLaDsn::du_contrat`) : le moteur le DIT plutot que de refuser, car « Aucun signalement de type FCTU n'est
    // attendu quand la dérogation est appliquée, sauf demande expresse du salarié » (fiche 2062, `net-entreprises-base-
    // connaissances/net-entreprises-fiche2062-derogations-fin-de-contrat-fctu-20250905.txt`, l. 14). Rompu avant son
    // terme, ou deja declare par une DSN precedente, le CDDU se signale.
    if !nat.signalement_fctu(Some(fin.motif), ConnuDeLaDsn::du_contrat(e.contrat().debut(), e.mois)) {
        avertissements.push(
            Avis::info(dit!("Contrat {} : aucun signalement n'est attendu, sauf si le salarié le demande.", e.numero_declare()?), &textes.fin_dite_par_la_dsn_du_mois)
                .en_detail(detail!("Sa fin part dans la DSN du mois.")),
        );
        return Ok(avertissements);
    }
    // LE DELAI ET SON TEXTE : le § 5.2 du cahier technique (p. 107) dit cinq jours ouvres, mais en ecarte les artistes et
    // techniciens du spectacle ; pour un contrat d'usage qui se signale, les cinq jours sont ceux de la fiche 2062 (« dans
    // les 5 jours suivant la survenance de la fin de contrat de travail », l. 4), et la note de `obligations-base.json`
    // (`signalement_fin_contrat`) dit ce qui s'infere.
    let base = droit::obligations::base()?;
    let delai = base.delai_dit(&base.obligations.signalement_fin_contrat.delai);
    let texte = if nat.circuit_ouvert_au_motif(None) { &textes.fin_signalee_en_cinq_jours } else { &textes.delai_d_un_signalement };
    avertissements.push(Avis::info(dit!("Contrat fini le {} : le signalement est dû {}.", fin.fin.jj_mm_aaaa(), delai), texte));
    Ok(avertissements)
}

// ------------------------------------------------------------ les blocs 62/63

/// La fin du contrat et son preavis, dans l'ordre de l'arborescence. `e` : le contrat, d'ou se lit S21.G00.62.006
/// (`dernier_jour_paye`). `maintien` : S21.G00.62.016, l'affiliation du salarie qui continue (`dsn::FinDeclaree`).
pub fn bloc_62_63(f: &mut Fichier, fin: &FinDeContrat, e: &Engagement, maintien: Option<&str>) -> R<()> {
    f.add(droit::rubrique!("S21.G00.62.001"), fin.fin.jjmmaaaa());
    f.ecrire_code(fin.motif)?;
    if let Some(n) = fin.notification {
        f.add(droit::rubrique!("S21.G00.62.003"), n.jjmmaaaa());
    }
    if let Some(s) = fin.signature_convention {
        f.add(droit::rubrique!("S21.G00.62.004"), s.jjmmaaaa());
    }
    if let Some(s) = fin.engagement_licenciement {
        f.add(droit::rubrique!("S21.G00.62.005"), s.jjmmaaaa());
    }
    f.add(droit::rubrique!("S21.G00.62.006"), dernier_jour_paye(e)?.jjmmaaaa());
    // << Transaction en cours >> est OBLIGATOIRE : elle se declare meme pour
    // dire qu'il n'y en a pas.
    match &fin.transaction {
        Some(t) => f.add(droit::rubrique!("S21.G00.62.008"), t),
        None => f.add(droit::rubrique!("S21.G00.62.008"), defaut(&nomenclatures()?.transaction, "transaction")?),
    }
    if let Some(m) = maintien {
        f.add(droit::rubrique!("S21.G00.62.016"), m);
    }
    // S21.G00.62.020 : « cette date doit etre renseignee au premier jour du
    // mois (sous la forme 01mmaaaa) » -- cahier technique p. 278.
    f.add(droit::rubrique!("S21.G00.62.020"), fin.mois_rattachement.premier_jour().jjmmaaaa());
    f.add(droit::rubrique!("S21.G00.63.001"), &fin.type_preavis);
    if let Some(p) = fin.preavis_debut {
        f.add(droit::rubrique!("S21.G00.63.002"), p.jjmmaaaa());
    }
    if let Some(p) = fin.preavis_fin {
        f.add(droit::rubrique!("S21.G00.63.003"), p.jjmmaaaa());
    }
    Ok(())
}

// ---------------------------------------------------------------- generation

/// Les parametres de `generer`, avec leurs defauts.
pub struct Options {
    pub type_declaration: TypeDeLaDeclaration,
    pub ordre: NumeroDOrdre,
    pub remplace: Option<IdentifiantDeDeclaration>,
    pub mode: socle::mode::Mode,
    pub date_constitution: Option<Jour>,
}

impl Options {
    /// Un premier signalement normal, en reel, constitue le jour de son depot.
    pub fn normale() -> Options {
        Options { type_declaration: TypeDeLaDeclaration::Normale, ordre: NumeroDOrdre::PREMIER, remplace: None, mode: socle::mode::Mode::Reel, date_constitution: None }
    }
}

/// Le fichier d'un FCTU, pret a deposer : les suspensions de l'engagement de la paie (bloc 65) ;
/// `arrets` : les arrets a reporter (bloc 60) ; `departs` : ce qui est parti, pour lire les engagements valides du mois.
/// Avec ce que son en-tete porte (`dsn_ecrite::TraceDeLaDsn` : l'evenement, la fin du contrat, S21.G00.62.001).
pub fn generer(
    ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, paie: &engagement::calcul::Paie, fin: &FinDeContrat, o: &Options, arrets: &[Arret],
    departs: &engagement::departs::Departs,
) -> Result<(String, crate::dsn_ecrite::TraceDeLaDsn), Echec> {
    let type_declaration = o.type_declaration;
    let remplace = o.remplace;
    if matches!(type_declaration, TypeDeLaDeclaration::AnnuleEtRemplace | TypeDeLaDeclaration::Annule) && remplace.is_none() {
        return Err(Echec::impossible(socle::refus!(
            "Un signalement « {} » doit viser la déclaration qu'il reprend (S20.G00.05.006) : sans elle, la \
plate-forme rend B1-208-08.",
            type_declaration.libelle()
        )));
    }
    if type_declaration == TypeDeLaDeclaration::Normale && remplace.is_some() {
        return Err(Echec::impossible(
            socle::refus!("Un signalement normal ne remplace aucune déclaration : seul un annule et remplace, ou un annule, dit laquelle \
(S20.G00.05.006).").selon(&droit::avis::textes()?.declaration_remplacee)
        ));
    }
    verifier(fin, &paie.engagement, type_declaration)?;
    // Le type de preavis (63.001) et l'indemnite que la paie du solde verse (52.001) disent la meme chose.
    if let Some(pourquoi) = droit::preavis::desaccord_du_preavis(fin.type_preavis,&indemnites_de_preavis_versees(paie)?)? {
        return Err(Echec::impossible(socle::refus!(
            "Contrat {} : {}",
            paie.engagement.numero_declare()?,
            pourquoi.dit()
        )));
    }

    let e = &paie.engagement;

    let fin_jour = fin.fin;
    ctx.exiger_lisible(droit::fiche::CeQueRegleUneCase::UnEcrit, Some(e.contrat().debut()), [&paie.salarie.id], paie.spectacle.as_ref().map(|s| &s.cle))?;
    let ctx = &ctx.au(&fin_jour)?;
    let orgs = mur::organismes(ctx)?;
    // UNE SEULE FICHE, celle que la DSN mensuelle du mois de la fin lit (`dsn::bar_du`) : la fiche au dernier jour de ce
    // mois. L'en-tete, l'etablissement et le bareme du mois (celui de l'etablissement du salarie) la lisent ; la licence,
    // elle, est celle en vigueur au jour de la fin du contrat (`ctx.licence(&fin_jour)`, plus bas).
    let mois_fin = fin_jour.mois_civil();
    let nic = droit::bareme::etablissement_de(&ctx.entreprise_au(&mois_fin.dernier_jour()), &paie.salarie)?;
    let bar = crate::dsn::bar_du(ctx, &orgs, &nic, mois_fin, &engagement::taxe_apprentissage::MoisExoneresDeTaxe::nouveau(ctx))?;
    let ent0 = &bar.entreprise.fiche;
    let s = &paie.salarie;
    let constitution = match o.date_constitution {
        Some(j) => j,
        None => aujourdhui()?,
    };
    let payee = e.periode_payee()?;

    // La version de la norme d'un signalement suit le jour ou il est constitue (`norme-dsn-base.json`, une inference :
    // `note`) ; un jour que la donnee ne couvre pas refuse.
    let norme = crate::norme::du_signalement(&constitution)?;
    // L'etablissement est celui du salarie, comme dans ses mensuelles (`droit::bareme::entreprise_du_salarie`) : le NIC est
    // une donnee identifiante (cahier technique DSN 2026.1, § 2.5.1, p. 67).
    let etab = droit::bareme::entreprise_du_salarie(ent0, &paie.salarie)?;
    let mut f = Fichier::en_norme(norme).d_un_etablissement(droit::urssaf::identifiant(ent0, &etab)?);
    // ------------------------------------------------------------ S10 envoi
    f.add(droit::rubrique!("S10.G00.00.001"), LOGICIEL);
    f.add(droit::rubrique!("S10.G00.00.002"), LOGICIEL);
    f.add(droit::rubrique!("S10.G00.00.003"), VERSION);
    f.add(droit::rubrique!("S10.G00.00.005"), droit::natures::ListeDeLaNorme::code_de_la_norme(o.mode));
    f.ecrire_la_version()?;
    f.add(droit::rubrique!("S10.G00.00.007"), "01");
    f.add(droit::rubrique!("S10.G00.00.008"), "01");
    f.add_case(droit::rubrique!("S10.G00.01.001"), &ent0.siren, &ent0, droit::fiche::CaseEntreprise::Siret)?;
    f.add_case(droit::rubrique!("S10.G00.01.002"), &ent0.nic, &ent0, droit::fiche::CaseEntreprise::Siret)?;
    f.add_case(droit::rubrique!("S10.G00.01.003"), &ent0.raison_sociale, &ent0, droit::fiche::CaseEntreprise::RaisonSociale)?;
    f.add_case(droit::rubrique!("S10.G00.01.004"), &ent0.adresse, &ent0, droit::fiche::CaseEntreprise::Adresse)?;
    f.add_case(droit::rubrique!("S10.G00.01.005"), &ent0.code_postal, &ent0, droit::fiche::CaseEntreprise::CodePostal)?;
    f.add_case(droit::rubrique!("S10.G00.01.006"), &ent0.commune, &ent0, droit::fiche::CaseEntreprise::Commune)?;
    f.add_complement(droit::rubrique!("S10.G00.01.009"), &ent0.complement_adresse);
    crate::dsn::contact_emetteur(&mut f, ent0)?;

    // ---------------------------------------------------------- S20 declaration
    f.ecrire_code(NATURE)?;
    f.ecrire_code(type_declaration)?;
    f.add(droit::rubrique!("S20.G00.05.003"), "11");
    f.add(droit::rubrique!("S20.G00.05.004"), o.ordre);
    // S20.G00.05.005 (mois principal declare) est INTERDITE : un signalement
    // ne declare pas un mois.
    if let Some(r) = remplace {
        f.add(droit::rubrique!("S20.G00.05.006"), r);
    }
    f.add(droit::rubrique!("S20.G00.05.007"), constitution.jjmmaaaa());
    f.add(droit::rubrique!("S20.G00.05.010"), "01");
    crate::dsn::contact_chez_le_declare(&mut f, ent0)?;

    // ------------------------------------------------------------ S21 entreprise
    f.add_case(droit::rubrique!("S21.G00.06.001"), &ent0.siren, &ent0, droit::fiche::CaseEntreprise::Siret)?;
    f.add_case(droit::rubrique!("S21.G00.06.002"), &ent0.nic, &ent0, droit::fiche::CaseEntreprise::Siret)?;
    // Code APEN et code APET : retires de la norme P27V01 (cahier 2027.1.1, p. 142 et 145) ; la version en decide.
    if usage_admet(&f, droit::rubrique!("S21.G00.06.003"), NATURE)? {
        f.add_case(droit::rubrique!("S21.G00.06.003"), &ent0.naf, &ent0, droit::fiche::CaseEntreprise::Naf)?;
    }
    f.add_case(droit::rubrique!("S21.G00.06.004"), &ent0.adresse, &ent0, droit::fiche::CaseEntreprise::Adresse)?;
    f.add_case(droit::rubrique!("S21.G00.06.005"), &ent0.code_postal, &ent0, droit::fiche::CaseEntreprise::CodePostal)?;
    f.add_case(droit::rubrique!("S21.G00.06.006"), &ent0.commune, &ent0, droit::fiche::CaseEntreprise::Commune)?;
    f.add_complement(droit::rubrique!("S21.G00.06.007"), &ent0.complement_adresse);
    for (rub, case, cle) in [
        (droit::rubrique!("S21.G00.11.001"), &etab.nic.en_texte(), droit::fiche::CaseEntreprise::Siret),
        (droit::rubrique!("S21.G00.11.002"), &etab.naf.en_texte(), droit::fiche::CaseEntreprise::Naf),
        (droit::rubrique!("S21.G00.11.003"), &etab.adresse.en_texte(), droit::fiche::CaseEntreprise::Adresse),
        (droit::rubrique!("S21.G00.11.004"), &etab.code_postal.en_texte(), droit::fiche::CaseEntreprise::CodePostal),
        (droit::rubrique!("S21.G00.11.005"), &etab.commune.en_texte(), droit::fiche::CaseEntreprise::Commune),
        (droit::rubrique!("S21.G00.11.022"), &etab.idcc.en_texte(), droit::fiche::CaseEntreprise::Idcc),
    ] {
        if rub == droit::rubrique!("S21.G00.11.002") && !usage_admet(&f, droit::rubrique!("S21.G00.11.002"), NATURE)? {
            continue;
        }
        f.add_case(rub, case, &etab, cle)?;
        if rub == droit::rubrique!("S21.G00.11.005") {
            f.add_complement(droit::rubrique!("S21.G00.11.006"), &etab.complement_adresse);
        }
    }
    // Les adhesions prevoyance, sans S21.G00.15.004 : la rubrique « personnel
    // couvert » est interdite dans un signalement.
    // Le numero de licence EN VIGUEUR a la fin du contrat, pas la liste.
    let mut ent_l = etab.clone();
    ent_l.licence_spectacle = ctx.licence(&fin_jour);
    for a in &orgs.adhesions_prevoyance {
        f.add(droit::rubrique!("S21.G00.15.001"), &a.libelle);
        f.add(droit::rubrique!("S21.G00.15.002"), &a.delegataire);
        f.add(droit::rubrique!("S21.G00.15.005"), &a.reference);
    }

    // ------------------------------------------------------------ S21 individu
    crate::dsn::bloc_individu(&mut f, NATURE, s, false, paie.engagement.formation_en_cours()?)?;
    crate::ntt::poser_ntt(&mut f, &ent_l, s, crate::changements_individu::derniere_declaree(ctx, compagnie, &paie.salarie, &fin_jour, departs)?.as_ref())?;

    // ------------------------------------------------------------ S21 contrat
    let siens: Vec<&Arret> = arrets.iter().collect();
    // Les emplois multiples (`40.036`) : les autres contrats du salarie dans la periode de paie du signalement.
    let du_mois = crate::dsn::contrats_du_mois(ctx, compagnie, payee.debut().mois_civil(), departs)?;
    let emplois = crate::dsn::emplois_multiples(paie, &du_mois.iter().collect::<Vec<_>>());
    bloc_contrat_fctu(&mut f, paie, &ent_l, &orgs, RangDuContrat::PREMIER, &crate::dsn::CompagnieDuContrat::du_mois(&bar, crate::dsn::places_par_contrat(&bar)?), crate::dsn::FinDeclaree::dite(compagnie, paie)?, &siens, NATURE, Some(fin), emplois)?;

    // ------------------------------------------------------------ S21 versement
    // La date de versement : la fin de la periode de paie.
    f.add(droit::rubrique!("S21.G00.50.001"), payee.fin().jjmmaaaa());
    f.add(droit::rubrique!("S21.G00.50.003"), crate::dsn::NumeroDeVersement::PREMIER);
    f.add(droit::rubrique!("S21.G00.50.020"), defaut(&nomenclatures()?.rattachement_versement, "rattachement_versement")?);
    // Un mois decoupe en periodes elementaires : les remunerations et les bases de chacune, datees de ses bornes.
    let bornes = |q: &engagement::calcul::Paie| -> R<Periode> {
        if paie.periodes.is_empty() { Ok(payee) } else { q.engagement.periode_payee() }
    };
    for q in paie.elementaires() {
        remunerations(&mut f, q, &bornes(q)?, Signe::Plus)?;
    }
    primes_et_indemnites(&mut f, paie, &payee, Signe::Plus)?;
    autre_revenu(&mut f, paie, &bar, &payee, Signe::Plus)?;
    // Les bases de prevoyance ne partent pas dans un FCTU (CCH-14, p. 293).
    for q in paie.elementaires() {
        bases_et_cotisations(&mut f, paie, q, &bar, &orgs, &bornes(q)?, Signe::Plus, NATURE, &BASES_INTERDITES, None)?;
    }

    // ------------------------------------------------------------ S21 anciennete
    let depuis = *s.date_anciennete.exigee(&s, droit::fiche::CaseSalarie::DateAnciennete)?;
    bloc_anciennete(&mut f, paie, socle::date::Anciennete::en_jours(&depuis, &fin_jour))?;

    let n = f.lignes.len() + 2;
    f.add(droit::rubrique!("S90.G00.90.001"), n);
    f.add(droit::rubrique!("S90.G00.90.002"), "1");
    let texte = f.texte();
    crate::usages::verifier_fichier(&texte)?;
    crate::formats::verifier_fichier(&texte)?;
    let trace = crate::dsn_ecrite::TraceDeLaDsn {
        nature: NATURE,
        envoi: o.mode,
        type_declaration,
        ordre: o.ordre,
        declare: socle::mois::MoisOuJour::Jour(fin_jour),
        constitution,
        etablissement: etab.nic.exigee(&etab, droit::fiche::CaseEntreprise::Siret)?.clone(),
    };
    Ok((texte, trace))
}

/// Les deux controles que la nature 07 ajoute.
///
/// CCH-14 de S21.G00.78.001 (`atelier/reference/norme-dsn/texte/bloc-S21.G00.78.txt`, l. 153-155) : « Si la "Nature
/// de la déclaration - S20.G00.05.001" est "07 - Signalement Fin du contrat de travail Unique", alors la valeur "31 -
/// Eléments de cotisation Prévoyance, Santé, retraite supplémentaire" est interdite pour la rubrique "Code de base
/// assujettie - S21.G00.78.001". »
///
/// CCH-15 de S21.G00.51 (`atelier/reference/norme-dsn/texte/bloc-S21.G00.51.txt`, l. 166-169 ; le meme mot pour mot
/// dans `texte-2027/bloc-S21.G00.51.txt`, l. 194-197) : « pour un même bloc « Versement individu - S21.G00.50 », au
/// moins trois blocs « Rémunération - S21.G00.51 » enfants sont requis : un de type (S21.G00.51.011) « 001 », [...] un
/// de type « 002 » [...] et un de type « 010 » ». Les blocs 51 se comptent donc versement par versement : chaque bloc
/// 50 s'ouvre par sa rubrique 50.001, et ses blocs 51 sont ceux qui le suivent jusqu'au bloc 50 suivant.
pub fn verifier_controles_07(texte: &str) -> Result<(), Echec> {
    let textes = droit::avis::textes()?;
    // Chaque ligne qui ecrit une rubrique, sa rubrique et sa valeur.
    let lignes: Vec<(RubriqueDeLaNorme, &str)> = texte.lines().filter_map(|l| crate::usages::rubrique_valeur(l.trim())).collect();
    let de = |r: RubriqueDeLaNorme| lignes.iter().filter(move |(k, _)| *k == r).map(|(_, v)| *v);
    let mut bases = de(droit::rubrique!("S21.G00.78.001")).map(BaseAssujettie::du_code);
    if bases.any(|b| b == Some(BaseAssujettie::PrevoyanceSanteRetraite)) {
        return Err(Echec::impossible(
            socle::refus!("Un signalement de fin de contrat ne déclare pas de base de prévoyance (code 31), et celui-ci en porte une.").selon(&textes.prevoyance_hors_du_signalement)
        ));
    }
    // Les types des blocs 51 de chaque versement, dans l'ordre du fichier : un bloc 51 est toujours enfant d'un bloc 50.
    let mut versements: Vec<Vec<Option<TypeDeRemuneration>>> = Vec::new();
    for (r, v) in &lignes {
        if *r == droit::rubrique!("S21.G00.50.001") {
            versements.push(Vec::new());
        } else if *r == droit::rubrique!("S21.G00.51.011") {
            let Some(dernier) = versements.last_mut() else {
                return Err(socle::echec::erreur(
                    socle::echec::Classe::DefautDuLogiciel,
                    socle::du_logiciel!("Le signalement de fin de contrat écrit un bloc 51 hors de tout bloc 50 (S21.G00.51.011 avant tout S21.G00.50.001)."),
                )
                .into());
            };
            dernier.push(TypeDeRemuneration::du_code(v));
        }
    }
    // Un signalement sans aucun versement n'a pas les blocs 51 que CCH-15 exige.
    if versements.is_empty() {
        versements.push(Vec::new());
    }
    let plusieurs = versements.len() > 1;
    for (i, types) in versements.iter().enumerate() {
        let manquants: Vec<&str> = [TypeDeRemuneration::Brute, TypeDeRemuneration::AssietteChomage, TypeDeRemuneration::SalaireDeBase]
            .into_iter()
            .filter(|t| !types.contains(&Some(*t)))
            .map(TypeDeRemuneration::code)
            .collect();
        if !manquants.is_empty() {
            return Err(Echec::impossible(socle::refus!(
                "Un signalement de fin de contrat déclare trois rémunérations par versement — « 001 » \
(rémunération brute non plafonnée), « 002 » (salaire brut soumis à contributions chômage) et « 010 » (salaire de \
base). {}Manque{} : {}.",
                if plusieurs { format!("Versement {} : ", i + 1) } else { String::new() },
                if manquants.len() > 1 { "nt" } else { "" },
                manquants.join(", ")
            ).selon(&textes.remunerations_du_signalement)));
        }
    }
    Ok(())
}
