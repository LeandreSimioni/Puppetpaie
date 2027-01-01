//! Ce qu'une DSN a declare pour un contrat : son versement (bloc 50) et les blocs qui le suivent, tels que les fonctions
//! de la mensuelle les ecrivent depuis la paie qu'elle a declaree.
//!
//! C'est ce que les blocs negatifs d'une regularisation annulent. La norme (§ 2.1.3.6, p. 30 et 49) annule « le
//! montant declare » : un premier rappel de -1000 (ce qui est parti), un second de 1200 (ce qui aurait du partir). Ce
//! qui a ete declare se lit dans la version de l'engagement sur laquelle la DSN est partie (regle 4 :
//! `engagement::etats::paies_declarees`) ; ses rubriques s'ecrivent depuis cette paie par les fonctions de la mensuelle
//! (`dsn::versement_ecrit`), ses montants sont ceux de la paie. Une rubrique que l'annulation ne sait pas reprendre
//! REFUSE (regle 1).

use droit::autre_revenu_brut::AutreElementDeRevenuBrut;
use droit::contexte::Contexte;
use droit::natures::{RubriqueDeLaNorme, TypeDeRemuneration};
use droit::pas::TauxDePas;
use engagement::calcul::Paie;

use socle::echec::{refus_avec, Lieu, Echec, R};
use socle::grandeurs::{Brut, Montant, NetAvantImpot, NetDeclareEnDsn, NetImposable, NetSocial, Signe};
use socle::mois::Mois;

/// Les rubriques d'un versement que l'annulation reprend, et si elles portent un montant ou une quantite (a changer de
/// signe) : les heures en plus (51.012) et la mesure d'une activite (53.002) s'ecrivent comme un montant, a deux decimales,
/// et la norme les admet negatives (`-?[0]*(0|[1-9][0-9]*)\.[0-9]{2}`, `atelier/reference/norme-dsn/texte/
/// bloc-S21.G00.51.txt`, `bloc-S21.G00.53.txt`).
/// Le bloc 52 (primes) n'y est pas : `bloc_regularisation` ne l'a jamais ecrit, ni avant ni apres (fiche N7,
/// § 2.1.3.6.1) ; le reprendre d'un seul cote annulerait une prime sans la redeclarer.
const REPRISES: [(RubriqueDeLaNorme, bool); 32] = [
    (r("S21.G00.51.001"), false),
    (r("S21.G00.51.002"), false),
    (r("S21.G00.51.010"), false),
    (r("S21.G00.51.011"), false),
    (r("S21.G00.51.012"), true),
    (r("S21.G00.51.013"), true),
    (r("S21.G00.53.001"), false),
    (r("S21.G00.53.002"), true),
    (r("S21.G00.53.003"), false),
    (r("S21.G00.54.001"), false),
    (r("S21.G00.54.002"), true),
    (r("S21.G00.54.003"), false),
    (r("S21.G00.54.004"), false),
    (r("S21.G00.54.005"), false),
    (r("S21.G00.58.001"), false),
    (r("S21.G00.58.002"), false),
    (r("S21.G00.58.003"), false),
    (r("S21.G00.58.004"), true),
    (r("S21.G00.78.001"), false),
    (r("S21.G00.78.002"), false),
    (r("S21.G00.78.003"), false),
    (r("S21.G00.78.004"), true),
    (r("S21.G00.78.005"), false),
    (r("S21.G00.78.006"), false),
    (r("S21.G00.79.001"), false),
    (r("S21.G00.79.004"), true),
    (r("S21.G00.81.001"), false),
    (r("S21.G00.81.002"), false),
    (r("S21.G00.81.003"), true),
    (r("S21.G00.81.004"), true),
    (r("S21.G00.81.005"), false),
    (r("S21.G00.81.007"), false),
];

const fn r(texte: &'static str) -> RubriqueDeLaNorme {
    RubriqueDeLaNorme::du_moteur(texte)
}

/// Le versement d'un contrat, tel qu'une DSN l'a declare.
///
/// Versement déclaré : ce qu'une DSN partie a déclaré pour un contrat : ses rubriques écrites, ses nets, son brut, ses
/// frais, son taux de PAS ; ce qu'une correction annule ; avec la paie et le bulletin qu'il annule, `DernierDeclare`.
/// Ses formes : ce que la mensuelle écrit, `declarations::dsn::VersementEcrit` ; le bloc 50 d'une DSN lue,
/// `declarations::dsn_lue::VersementLu`, et ce qu'il dit des nets et du prélèvement, `engagement::importe::Nets`, que
/// la paie d'un contrat qu'il paie seul reprend, et que porte la paie versée d'un engagement importé,
/// `PaieVersee.nets`.
#[derive(Clone, Debug)]
pub struct VersementDeclare {
    /// Le mois de la paie declaree ; aucun : rien n'a ete declare (un contrat ajoute apres la limite). Il se dit par
    /// `dit`.
    pub declaree: Option<Mois>,
    /// Son net imposable ; la DSN y ajoute le salaire non imposable d'un apprenti (S21.G00.50.002, `dsn::remuneration_nette_fiscale`).
    pub net_imposable: NetImposable,
    /// S21.G00.50.011 : le salaire non imposable d'un apprenti.
    pub non_imposable: Montant,
    /// S21.G00.50.004 (le montant net verse de la norme : la RNF moins CSG/CRDS non deductible et sante patronale).
    pub net_verse: NetDeclareEnDsn,
    /// S21.G00.58.004 du type 03 de la periode d'origine : le montant net social declare pour elle (`dsn::net_social`).
    /// Ni lui ni les frais ne disent ce qui a ete paye : le net deja verse se lit sur le bulletin
    /// (`produire_regularisations`).
    pub net_social: NetSocial,
    /// Les montants nets sociaux que des corrections deja portees ont declares aux dates du mois de leur versement (norme
    /// DSN 2026.1, S21.G00.58.003, p. 265 ; BOSS, montant net social, Q 35 et Q 41 : `dsn::blocs_58_de_la_correction`) :
    /// ils sont declares pour ce contrat, hors de la periode d'origine. Zero sans correction portee.
    pub rappels_net_social: NetSocial,
    /// De meme pour les autres elements calcules en net (S21.G00.58, `dsn::autres_elements_en_net`), par type.
    pub rappels_en_net: std::collections::BTreeMap<&'static str, Montant>,
    /// Les remboursements de frais declares : la somme des S21.G00.54.002 de type 07, 08 et 09 (`FRAIS_54`).
    pub frais: Montant,
    /// S21.G00.51.013 du type 001.
    pub brut: Brut,
    /// Les rubriques 51, 53, 54, 58, 78, 79 et 81 du versement, dans l'ordre ecrit, valeurs telles quelles ; le bloc 58
    /// est celui de la periode d'origine (les rappels sont dans `rappels_net_social`).
    pub lignes: Vec<(RubriqueDeLaNorme, String)>,
    /// Les affiliations du contrat : (S21.G00.70.012, S21.G00.70.013).
    pub affiliations: Vec<(droit::code_cotisation::IdentifiantDAffiliation, droit::organismes::ReferenceDAdhesion)>,
    /// S21.G00.50.006 du versement du mois d'origine : le taux de prelevement a la source applique ce mois-la, que le
    /// bloc 56 d'un indu cite (S21.G00.56.006, « le taux applique le mois de l'erreur ou de l'indu », cahier technique
    /// 2026.1, `atelier/reference/norme-dsn/texte/bloc-S21.G00.56.txt`). Apres une correction deja portee, il reste
    /// celui du mois d'origine, le taux « initialement utilise » (BOFiP, BOI-IR-PAS-30-10-50, § 90) : le versement de
    /// rappel porte le taux de SON mois, qui n'est pas le mois de l'erreur (`engagement::etats::taux_de_pas_initial`, que
    /// le bulletin rectificatif lit aussi). `None` : le versement n'en porte pas.
    pub taux_pas: Option<TauxDePas>,
    /// S21.G00.40.001 (JJMMAAAA) : la date de debut declaree, la DERNIERE (une correction deja portee a pu la changer).
    /// Une correction qui la change la declare en S21.G00.41.021 (fiche net-entreprises 1952). `None` : rien de declare
    /// (un contrat ajoute apres la limite).
    pub debut_contrat: Option<socle::date::Jour>,
}

/// Ce qui a ete declare en `mois`, en mots, pour les messages.
fn paie_declaree(mois: Mois) -> String {
    format!("la paie déclarée de {}", mois)
}

impl VersementDeclare {
    /// Ce qui a ete declare, en mots, pour les messages (« la paie declaree de 2026-07 ») ; aucun mois : la correction
    /// d'un contrat ajoute apres la DSN de son mois, que la DSN deposee ne porte pas
    /// (`produire_regularisations::ajout`, `routes::gestes::depart`).
    pub fn dit(&self) -> String {
        match self.declaree {
            Some(m) => paie_declaree(m),
            None => "rien de déclaré : le contrat a été ajouté après la DSN de son mois, qui ne le porte pas".to_string(),
        }
    }

    /// Les lignes des blocs dont le numero est donne (`"51"`, `"78"`...), dans l'ordre ecrit.
    pub fn blocs<'a>(&'a self, blocs: &'a [&str]) -> impl Iterator<Item = &'a (RubriqueDeLaNorme, String)> + 'a {
        self.lignes.iter().filter(move |(r, _)| {
            let ecrite = r.to_string();
            blocs.iter().any(|b| ecrite.get(8..10) == Some(*b))
        })
    }
}

/// Les types de S21.G00.54.001 qui remboursent des frais professionnels (au forfait, pris en charge, au reel).
pub const FRAIS_54: [AutreElementDeRevenuBrut; 3] =
    [AutreElementDeRevenuBrut::FraisRemboursesAuForfait, AutreElementDeRevenuBrut::FraisPrisEnChargeParLEmployeur, AutreElementDeRevenuBrut::FraisRemboursesAuReel];

/// La rubrique porte-t-elle un montant a changer de signe ; `None` : on ne sait pas l'annuler.
pub fn est_un_montant(rubrique: RubriqueDeLaNorme) -> Option<bool> {
    REPRISES.iter().find(|(r, _)| *r == rubrique).map(|(_, m)| *m)
}

/// Le refus d'un montant `v` de la rubrique `k` qui ne se lit pas, dans `quoi`.
#[track_caller]
pub(crate) fn illisible(k: RubriqueDeLaNorme, v: &str, quoi: &str) -> Echec {
    refus_avec(
        socle::mots!("La DSN déposée porte un montant illisible en {}.", k),
        Lieu { detail: Some(format!("{} : {}", quoi, v)), ..Lieu::default() },
    )
}

/// Le brut (S21.G00.51.013 du type 001) de lignes de versement ; chaque rubrique y doit etre de celles que
/// l'annulation sait reprendre, chaque montant lisible. Les lignes sont lues telles que la norme les ecrit : la porte.
fn verifier_et_brut(lignes: &[(RubriqueDeLaNorme, String)], numero: &engagement::numeros::NumeroContrat, quoi: &str) -> R<Brut> {
    let mut brut: Option<Brut> = None;
    let mut type_51: Option<TypeDeRemuneration> = None;
    for (k, v) in lignes {
        let k = *k;
        let montant = est_un_montant(k).ok_or_else(|| socle::refus!("le versement du contrat {} porte {} dans {}, que l'annulation ne sait pas reprendre", numero, k, quoi))?;
        if montant {
            montant_ecrit(k, v, quoi)?;
        }
        if k == droit::rubrique!("S21.G00.51.011") {
            type_51 = TypeDeRemuneration::du_code(v);
        } else if k == droit::rubrique!("S21.G00.51.013") && type_51 == Some(TypeDeRemuneration::Brute) {
            let m = montant_ecrit(k, v, quoi)?;
            brut = Some(brut.into_iter().sum::<Brut>() + Brut::dit(m));
        }
    }
    brut.ok_or_else(|| socle::refus!("le versement du contrat {} ne déclare pas de brut (S21.G00.51.011 = 001) dans {}", numero, quoi))
}

/// Le montant net social declare : le S21.G00.58.004 du seul bloc 58 de type 03 de ces lignes ; aucun ou plusieurs
/// refusent. Les lignes sont lues telles que la norme les ecrit : la porte.
fn net_social_de(lignes: &[(RubriqueDeLaNorme, String)], numero: &engagement::numeros::NumeroContrat, quoi: &str) -> R<NetSocial> {
    let mut type_58: Option<&str> = None;
    let mut nets = Vec::new();
    for (k, v) in lignes {
        if *k == droit::rubrique!("S21.G00.58.003") {
            type_58 = Some(v);
        } else if *k == droit::rubrique!("S21.G00.58.004") && type_58 == Some("03") {
            nets.push(montant_ecrit(*k, v, quoi)?);
        }
    }
    match nets[..] {
        [n] => Ok(NetSocial::dit(n)),
        _ => Err(socle::refus!(
            "le versement du contrat {} déclare {} montant(s) net social (S21.G00.58.003 = 03) dans {} : le net versé au salarié ne se lit pas",
            numero,
            nets.len(),
            quoi
        )),
    }
}

/// Les frais declares : la somme des S21.G00.54.002 dont le 54.001 est dans `FRAIS_54` (lignes deja verifiees lisibles),
/// lues telles que la norme les ecrit : la porte.
fn frais_de(lignes: &[(RubriqueDeLaNorme, String)], quoi: &str) -> R<Montant> {
    let mut type_54: Option<AutreElementDeRevenuBrut> = None;
    let mut total = Montant::ZERO;
    for (k, v) in lignes {
        if *k == droit::rubrique!("S21.G00.54.001") {
            type_54 = AutreElementDeRevenuBrut::du_code(v);
        } else if *k == droit::rubrique!("S21.G00.54.002") && type_54.is_some_and(|t| FRAIS_54.contains(&t)) {
            total += montant_ecrit(*k, v, quoi)?;
        }
    }
    Ok(total)
}

/// Le montant `v` de la rubrique `k`, tel que la norme l'ecrit (la porte de sa lecture) ; illisible, il refuse.
fn montant_ecrit(k: RubriqueDeLaNorme, v: &str, quoi: &str) -> R<Montant> {
    socle::grandeurs::lu::norme::<Montant>(v).ok_or_else(|| illisible(k, v, quoi))
}

/// Le versement que la paie declaree `p` de `mois` a fait partir, tel que les fonctions de la mensuelle l'ecrivent
/// (`dsn::versement_ecrit`) : ses rubriques (bloc 50 a part, sans le bloc 52), les affiliations du contrat, et ses
/// montants, ceux de la paie, et le taux de PAS du mois d'origine `taux_pas`. Refus : une rubrique que l'annulation ne
/// sait pas reprendre, un montant net social absent.
fn de_la_paie(ctx: &Contexte, p: &Paie, mois: Mois, taux_pas: Option<TauxDePas>) -> R<VersementDeclare> {
    let quoi = paie_declaree(mois);
    let numero = p.engagement.numero.clone().ok_or_else(|| socle::refus!("{} n'a pas de numéro de contrat : ce qu'elle a déclaré ne se relit pas", quoi))?;
    let ecrit = crate::dsn::versement_ecrit(ctx, p, mois)?;
    let du_bloc = |r: &RubriqueDeLaNorme, bloc: &str| r.to_string().starts_with(bloc);
    let lignes: Vec<(RubriqueDeLaNorme, String)> =
        ecrit.rubriques.into_iter().filter(|(k, _)| !du_bloc(k, "S21.G00.52.") && !du_bloc(k, "S21.G00.50.")).collect();
    let brut = verifier_et_brut(&lignes, &numero, &quoi)?;
    let net_social = net_social_de(&lignes, &numero, &quoi)?;
    let frais = frais_de(&lignes, &quoi)?;
    Ok(VersementDeclare {
        declaree: Some(mois),
        net_imposable: p.net_imposable_verse(),
        non_imposable: p.non_imposable_verse(),
        net_verse: p.net_verse_avec_les_rappels()?,
        net_social,
        rappels_net_social: NetSocial::ZERO,
        rappels_en_net: Default::default(),
        frais,
        brut,
        lignes,
        affiliations: ecrit.affiliations,
        taux_pas,
        debut_contrat: Some(p.engagement.contrat().debut()),
    })
}

/// LE VERSEMENT DECLARE D'UN VERSEMENT DE RAPPELS D'UN CONTRAT FINI, `avant` (son dernier etat declare en paie de `mois`,
/// `engagement::etats::VersementACorriger::declare`) : il s'ecrit comme la mensuelle l'a ecrit (`de_la_paie`), au taux
/// de prelevement de son versement, celui « initialement utilise » (BOFiP, BOI-IR-PAS-30-10-50, § 90).
pub fn du_versement_de_rappels(ctx: &Contexte, avant: &Paie, mois: Mois) -> R<VersementDeclare> {
    de_la_paie(ctx, avant, mois, avant.pas.as_ref().map(|p| p.taux))
}

/// Le dernier etat declare d'un contrat avant la DSN d'un mois : ce qu'une correction de ce contrat annule.
pub struct DernierDeclare {
    /// Le versement de la derniere paie declaree, ses montants nets sociaux ramenes a la periode d'origine.
    pub versement: VersementDeclare,
    /// Le net a payer avant impot de la derniere paie declaree, ses rappels de salaire compris : ce qui a ete paye au
    /// salarie.
    pub net_deja_verse: NetAvantImpot,
    /// La derniere paie declaree.
    pub avant: Paie,
    /// Le numero du dernier bulletin qu'une paie declaree de ce contrat porte : celui qu'une correction rectifie.
    pub bulletin: Option<engagement::numeros::NumeroDeBulletin>,
}

/// LE DERNIER ETAT DECLARE de l'engagement `o` pour `mois`, par les DSN des mois anterieurs a `mois_courant` (`departs` :
/// ce qui etait parti) : la paie de la version sur laquelle la DSN de `mois` est partie, puis celle de chaque correction
/// deja portee (`engagement::etats::paies_declarees`) ; le versement de la derniere s'ecrit comme la mensuelle l'ecrit
/// (`de_la_paie`).
///
/// Le montant net social (`dsn::blocs_58_de_la_correction`) : une correction qui a change le net paye en a declare la
/// difference aux dates du mois de son versement (le rappel), et laisse le montant d'origine ; une correction qui ne l'a
/// pas change a redeclare le montant d'origine. Les rappels deja declares se tirent de la suite des paies declarees, et
/// le montant d'origine est le dernier montant net social declare moins eux. Le taux de prelevement est celui de la paie
/// du mois d'origine ; la date de debut, la derniere declaree (`engagement::etats::debut_declare`). `None` : aucune DSN
/// n'a declare ce contrat pour `mois`.
pub fn dernier_declare(
    ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, o: &engagement::stock::Objet, departs: &engagement::departs::Departs, mois: Mois, mois_courant: Mois,
) -> R<Option<DernierDeclare>> {
    let declarees = engagement::etats::paies_declarees(ctx, compagnie, o, departs, mois, Some(mois_courant))?;
    let Some(derniere) = declarees.last() else { return Ok(None) };
    let mut etat = de_la_paie(ctx, &derniere.paie, mois, engagement::etats::taux_de_pas_initial(&declarees))?;
    let mut rappels = NetSocial::ZERO;
    for paire in declarees.windows(2) {
        let (avant, puis) = (&paire[0].paie, &paire[1].paie);
        // Les rappels de salaire qu'une paie verse sont de son versement (`Paie::net_a_payer_verse`).
        if avant.net_a_payer_verse() != puis.net_a_payer_verse() {
            rappels += puis.net_social_verse() - avant.net_social_verse();
            for (signe, p) in [(Signe::Plus, puis), (Signe::Moins, avant)] {
                for (t, m) in crate::dsn::autres_elements_en_net(p, mois)? {
                    *etat.rappels_en_net.entry(t).or_insert(Montant::ZERO) += signe.de(m);
                }
            }
        }
    }
    if !rappels.est_nul() {
        let origine_58 = etat.net_social - rappels;
        let mut type_03 = false;
        const TYPE_58: RubriqueDeLaNorme = droit::rubrique!("S21.G00.58.003");
        const MONTANT_58: RubriqueDeLaNorme = droit::rubrique!("S21.G00.58.004");
        for (k, v) in etat.lignes.iter_mut() {
            match *k {
                TYPE_58 => type_03 = v == "03",
                MONTANT_58 if type_03 => *v = socle::grandeurs::ecrit::norme::montant(origine_58.montant()),
                _ => {}
            }
        }
        etat.net_social = origine_58;
        etat.rappels_net_social = rappels;
    }
    if let Some(d) = engagement::etats::debut_declare(ctx, o, departs, mois_courant)? {
        etat.debut_contrat = Some(d);
    }
    let bulletin = declarees.iter().rev().find_map(|d| d.paie.numero_bulletin.clone());
    let net_deja_verse = derniere.paie.net_a_payer_verse();
    let avant = declarees.into_iter().next_back().map(|d| d.paie).ok_or_else(|| socle::refus!("aucune paie déclarée"))?;
    Ok(Some(DernierDeclare { versement: etat, net_deja_verse, avant, bulletin }))
}
