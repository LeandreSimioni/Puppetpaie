//! LE TROP-PERCU D'UN SALARIE : ce qu'une paie passee lui a verse de trop, une fois corrigee apres sa DSN, et ce qu'il en
//! rend, retenu sur ses paies suivantes (la rubrique `droit::catalogue::TROP_PERCU`, dans la limite de
//! `droit::trop_percu::plafond`) ou rembourse par virement (`Remboursement`). Les textes :
//! `atelier/reference/sources/trop-percu/LISEZ-MOI.md`.

use std::collections::BTreeMap;

use droit::catalogue::TROP_PERCU;
use droit::contexte::{Contexte, IdSalarie};
use socle::date::Jour;
use socle::echec::{erreur, Classe, R};
use socle::grandeurs::Montant;
use socle::mois::Mois;

use crate::calcul::{LigneBrut, Paie};
use crate::departs::Departs;
use crate::etats::{PorteursDesCorrections, PourquoiDeCote};
use crate::numeros::NumeroContrat;
use crate::stock::Stock;
use crate::variables::VariablesDeLaCompagnie;

/// Ce que ces lignes de paie retiennent d'un trop-percu (une retenue y est negative).
fn retenu(regles: &droit::catalogue::Regles, lignes: &[LigneBrut]) -> Montant {
    Montant::ZERO - lignes.iter().filter(|l| regles.de(&l.code) == TROP_PERCU).map(|l| l.montant).sum::<Montant>()
}

/// Ce que la paie `p` retient d'un trop-percu.
pub fn retenu_par(ctx: &Contexte, p: &Paie) -> R<Montant> {
    Ok(retenu(&ctx.lu.regles()?, &p.remuneration))
}

/// LE PLUS QUE LA PAIE `p` PUISSE RETENIR D'UN TROP-PERCU, `pas` son prelevement (`droit::trop_percu::plafond`) : jugee
/// seule, sur son brut et ses rappels, moins les cotisations et le prelevement. Ses lignes hors assiette (un
/// remboursement de frais, L3252-3, alinea 3 ; une indemnite) n'y comptent pas. `a_charge` : ses personnes a charge, que le
/// logiciel ne connait pas ; la carte dit ce qu'elles changent.
pub fn plafond(p: &Paie, pas: Option<&droit::pas::Versement>, a_charge: usize) -> R<Montant> {
    let preleve = match pas {
        Some(v) => v.impot_retenu(),
        None => Montant::ZERO,
    };
    let des_rappels = p.net_a_payer_verse() - p.net_a_payer;
    let net = p.brut - p.total_sal + des_rappels - preleve;
    droit::trop_percu::plafond(net, p.engagement.date_du_versement()?, a_charge)
}

/// UNE PAIE NE RETIENT D'UN TROP-PERCU QUE CE QUE LA LOI PERMET : au-dela, elle se refuse en disant la limite. La carte et
/// la validation la jugent toutes deux ici, leur prelevement connu.
pub(crate) fn juger(ctx: &Contexte, p: &Paie, pas: Option<&droit::pas::Versement>) -> R<()> {
    let retenu = retenu_par(ctx, p)?;
    if retenu <= Montant::ZERO {
        return Ok(());
    }
    let au_plus = plafond(p, pas, 0)?;
    if retenu <= au_plus {
        return Ok(());
    }
    // Le refus d'une case a corriger (`Classe::Manque`) : il reste sur cette paie, un calcul qui en refait d'autres continue.
    Err(erreur(Classe::Manque, match au_plus.est_nul() {
        true => format!("{} : rien ne peut être retenu d'un trop-perçu sur cette paie. Retirez la ligne : la personne rembourse par virement.", p.engagement.qui()),
        false => format!("{} : au plus {} peuvent être retenus d'un trop-perçu sur cette paie. Baissez le montant de la ligne.", p.engagement.qui(), socle::texte::euros(au_plus)),
    }))
}

/// UN REMBOURSEMENT DU SALARIE, PAR VIREMENT : ce qu'il a rendu d'un trop-percu, quand, et qui l'a note.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remboursement {
    pub salarie: IdSalarie,
    pub le: Jour,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub montant: Montant,
    #[serde(with = "socle::paris::ecrit::saisie")]
    pub saisi_le: socle::paris::Moment,
    pub qui: String,
}

/// `config/trop-percus-rembourses.json` : les remboursements notes de la compagnie, dans l'ordre ou ils s'ecrivent.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remboursements {
    quoi: String,
    pub notes: Vec<Remboursement>,
}

const QUOI: &str = "Ce que des salariés ont remboursé par virement d'une paie versée en trop. Noté depuis la carte d'un engagement ou l'Historique ; aucun calcul de paie ne le lit.";

/// Les remboursements notes, sous la racine.
pub const REMBOURSEMENTS: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("config/trop-percus-rembourses.json");

impl Remboursements {
    /// LA SEULE LECTURE de `config/trop-percus-rembourses.json`, stricte (`Classe::Illisible`) ; absent, aucun.
    pub fn lire(racine: &std::path::Path) -> R<Remboursements> {
        let p = REMBOURSEMENTS.dans(racine);
        if !socle::fichiers::existe_lu(&p)? {
            return Ok(Remboursements { quoi: QUOI.into(), notes: Vec::new() });
        }
        socle::forme::lire_fichier(&p, "Les remboursements de trop-perçus notés ne se lisent pas : reprenez leur fichier d'une sauvegarde, ou effacez-le et notez-les de nouveau.")
            .map_err(|m| m.reclasser(Classe::Illisible))
    }

    pub fn ecrire(&self, racine: &std::path::Path) -> R<()> {
        socle::ecriture::ecrire_json(&REMBOURSEMENTS.dans(racine), self, 1)
    }
}

/// CE QU'UN SALARIE DOIT D'UN TROP-PERCU : ce que ses paies corrigees lui avaient verse de trop (`du`, des mois
/// `origines` ; `etats::EcartDeclare`, ce que les etats disent « À récupérer sur le salarié »), ce que ses paies validees
/// en ont retenu, et ses remboursements notes. Les ecarts d'un meme mois d'origine se compensent : une correction defaite,
/// ou un contrat retire puis ressaisi sous un autre numero, ne laisse rien a rendre.
#[derive(Debug, Clone)]
pub struct TropPercu {
    pub salarie: IdSalarie,
    pub du: Montant,
    pub origines: Vec<Mois>,
    pub retenu: Montant,
    pub rembourses: Vec<Remboursement>,
}

impl TropPercu {
    pub fn rembourse(&self) -> Montant {
        self.rembourses.iter().map(|r| r.montant).sum()
    }

    /// Ce qui reste du ; negatif : le salarie a rendu plus qu'il ne devait.
    pub fn reste(&self) -> Montant {
        self.du - self.retenu - self.rembourse()
    }
}

/// LES TROP-PERCUS LUS (`trop_percus`) : ceux des salaries, et ce qui ne s'est pas lu, en une phrase chacun. Tant qu'une
/// chose ne se lit pas, un compte peut etre faux : la carte le dit et ne propose pas de retenir.
#[derive(Debug, Default)]
pub struct TropPercus {
    pub de_chacun: Vec<TropPercu>,
    pub non_lus: Vec<String>,
}

/// UN SALARIE PEUT-IL DEVOIR UN TROP-PERCU, sans rien calculer ? Seulement si l'un de ses contrats a change apres un
/// depart (une version passee), n'est plus actif, ou a deja ete corrige par une DSN.
pub fn peut_en_devoir(ctx: &Contexte, salarie: &IdSalarie, departs: &Departs) -> R<bool> {
    Ok(Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.contrats_du_salarie(salarie)?.iter().any(|o| {
        o.est_non_actif() || !o.brut.versions.is_empty() || o.carte().numero.as_ref().is_some_and(|n| departs.de(salarie, n).iter().any(|d| d.par.is_some()))
    }))
}

/// LES TROP-PERCUS DE LA COMPAGNIE, un par salarie qui en a eu un ou dont un remboursement est note, solde ou non ;
/// `seul` : du seul salarie nomme. `porteurs` : ceux du meme `seul`
/// (`compagnie::etat_dsn::porteurs_des_corrections_de`). `sauf` : la paie qu'on modifie, dont la retenue deja validee ne
/// se compte pas.
pub fn trop_percus(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, departs: &Departs, porteurs: &PorteursDesCorrections, seul: Option<&IdSalarie>, sauf: Option<(&NumeroContrat, Mois)>,
) -> R<TropPercus> {
    let mut non_lus: Vec<String> = porteurs.inconnus().map(|(m, p)| format!("Les corrections de {} ne se lisent pas : {}", m.libelle(socle::mois::Graphie::Accentuee), p)).collect();
    // Ce que chaque salarie doit de chaque mois d'origine ; negatif : c'est la compagnie qui lui doit.
    let mut par_mois: BTreeMap<IdSalarie, BTreeMap<Mois, Montant>> = BTreeMap::new();
    for porteur in porteurs.mois_qui_portent(departs) {
        let mut de_cote = Vec::new();
        for e in crate::etats::ecarts_portes(ctx, compagnie, porteur, departs, porteurs, seul, &mut de_cote)? {
            *par_mois.entry(e.apres.salarie.id.clone()).or_default().entry(e.mois_origine).or_insert(Montant::ZERO) -= e.a_verser().au_centime();
        }
        for d in de_cote {
            if let PourquoiDeCote::Ecart { phrase, .. } | PourquoiDeCote::NonLue(phrase) | PourquoiDeCote::Calcul(phrase) = &d.pourquoi {
                non_lus.push(format!("{} : {}", d.qui, phrase));
            }
        }
    }
    let notes: Vec<Remboursement> = Remboursements::lire(&ctx.racine)?.notes.into_iter().filter(|r| seul.is_none_or(|s| *s == r.salarie)).collect();
    for r in &notes {
        par_mois.entry(r.salarie.clone()).or_default();
    }
    let mut de_chacun = Vec::new();
    if par_mois.is_empty() {
        return Ok(TropPercus { de_chacun, non_lus });
    }
    let regles = ctx.lu.regles()?;
    let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    for (salarie, mois) in par_mois {
        let dus: BTreeMap<Mois, Montant> = mois.into_iter().filter(|(_, m)| *m > Montant::ZERO).collect();
        let rembourses: Vec<Remboursement> = notes.iter().filter(|r| r.salarie == salarie).cloned().collect();
        if dus.is_empty() && rembourses.is_empty() {
            continue;
        }
        let lu = socle::echec::ou_son_refus(retenu_sur_ses_paies(ctx, &stock, &regles, &salarie, sauf, &mut non_lus))?;
        match lu {
            Ok(retenu) => de_chacun.push(TropPercu { du: dus.values().copied().sum(), origines: dus.into_keys().collect(), retenu, rembourses, salarie }),
            Err(e) => non_lus.push(format!("{} : {}", ctx.nomme(&salarie), e.phrase)),
        }
    }
    Ok(TropPercus { de_chacun, non_lus })
}

/// Ce que les paies validees du salarie `salarie` ont retenu, sans celle de `sauf`. Une paie ecrite refusee ou qui ne se
/// lit plus ne dit pas ce qu'elle retient : elle va dans `non_lus`.
fn retenu_sur_ses_paies(
    ctx: &Contexte, stock: &Stock, regles: &droit::catalogue::Regles, salarie: &IdSalarie, sauf: Option<(&NumeroContrat, Mois)>, non_lus: &mut Vec<String>,
) -> R<Montant> {
    let mut total = Montant::ZERO;
    for o in stock.contrats_du_salarie(salarie)?.iter().filter(|o| !o.est_non_actif()) {
        for (mois, c) in crate::paies::presentes(&ctx.racine, o)? {
            if sauf.is_some_and(|(n, m)| o.carte().numero.as_ref() == Some(n) && m == mois) {
                continue;
            }
            match c.ecrite() {
                Some(p) => total += retenu(regles, &p.paie.remuneration),
                None => non_lus.push(format!("{} : sa paie de {} est à refaire.", ctx.nomme(salarie), mois.libelle(socle::mois::Graphie::Accentuee))),
            }
        }
    }
    Ok(total)
}
