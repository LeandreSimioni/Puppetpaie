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
use crate::etats::{OuSeCorrige, PorteursDesCorrections, PourquoiDeCote};
use crate::numero_d_engagement::NumeroDEngagement;
use crate::numeros::NumeroContrat;
use crate::paie_ecrite::PaieEcrite;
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

/// UN MONTANT DEJA VERSE quand la paie a ete corrigee avant sa DSN : ce que son virement a emporte. Seule la compagnie le
/// sait : elle le note (`trop-percu-deja-verse`), et ce que la paie corrigee verse de moins devient un trop-percu. Il suit
/// l'engagement (`NumeroDEngagement`) : tant que rien n'est parti, le numero du contrat peut encore changer.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DejaVerse {
    pub salarie: IdSalarie,
    pub engagement: NumeroDEngagement,
    pub mois: Mois,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub montant: Montant,
    #[serde(with = "socle::paris::ecrit::saisie")]
    pub saisi_le: socle::paris::Moment,
    pub qui: String,
}

/// CE QUE VERSAIT UNE PAIE AVANT QU'UNE MODIFICATION LA BAISSE, sa DSN pas encore partie : la carte validee demande encore si
/// ce montant est deja parti (`trop-percu-deja-verse`), jusqu'a cette DSN. La validation qui la baisse l'ecrit
/// (`garder_la_baisse`) : la paie d'avant, elle, ne se garde pas.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaieBaissee {
    pub engagement: NumeroDEngagement,
    pub mois: Mois,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub versait: Montant,
}

/// `config/trop-percus.json` : ce que la compagnie a note des trop-percus, dans l'ordre ou cela s'ecrit.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotesDesTropPercus {
    quoi: String,
    pub deja_verses: Vec<DejaVerse>,
    pub rembourses: Vec<Remboursement>,
    /// Une seule par paie : la plus haute.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub baissees: Vec<PaieBaissee>,
}

const QUOI: &str = "Ce que la compagnie a noté des paies versées en trop : un montant déjà versé quand la paie a été corrigée avant sa DSN, un remboursement par virement. Noté depuis la carte d'un engagement ou l'Historique ; aucun calcul de paie ne le lit.";

/// Les notes des trop-percus, sous la racine.
pub const NOTES: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("config/trop-percus.json");

impl NotesDesTropPercus {
    /// LA SEULE LECTURE de `config/trop-percus.json`, stricte (`Classe::Illisible`) ; absent, aucune note.
    pub fn lire(racine: &std::path::Path) -> R<NotesDesTropPercus> {
        let p = NOTES.dans(racine);
        if !disque::fichiers::existe_lu(&p)? {
            return Ok(NotesDesTropPercus { quoi: QUOI.into(), deja_verses: Vec::new(), rembourses: Vec::new(), baissees: Vec::new() });
        }
        disque::forme::lire_fichier(&p, "Les notes des trop-perçus ne se lisent pas : reprenez leur fichier d'une sauvegarde, ou effacez-le et notez-les de nouveau.")
            .map_err(|m| m.reclasser(Classe::Illisible))
    }

    pub fn ecrire(&self, racine: &std::path::Path) -> R<()> {
        disque::ecriture::ecrire_json(&NOTES.dans(racine), self, 1)
    }

    /// Ce que la paie de `mois` de l'engagement `engagement` avait deja verse, s'il est note.
    pub fn deja_verse(&self, engagement: &NumeroDEngagement, mois: Mois) -> Option<&DejaVerse> {
        self.deja_verses.iter().find(|d| d.engagement == *engagement && d.mois == mois)
    }

    /// Ce que versait la paie de `mois` de l'engagement `engagement` avant d'etre baissee ; `None` : elle ne l'a pas ete.
    pub fn versait(&self, engagement: &NumeroDEngagement, mois: Mois) -> Option<Montant> {
        self.baissees.iter().find(|b| b.engagement == *engagement && b.mois == mois).map(|b| b.versait)
    }

    /// Le montant deja verse `d` se note : la question de sa paie a sa reponse.
    pub fn noter(&mut self, d: DejaVerse) {
        self.baissees.retain(|b| !(b.engagement == d.engagement && b.mois == d.mois));
        self.deja_verses.push(d);
    }
}

/// Le net paye que la page `p` a ecrit, son prelevement retire (`Paie::net_paye`).
fn net_paye_ecrit(p: &PaieEcrite) -> Montant {
    let net = p.paie.net_a_payer + crate::rappel::RappelCotise::net_a_payer_de(&p.paie.rappels);
    match &p.pas {
        Some(v) => net - v.impot_retenu(),
        None => net,
    }
}

/// CE QUE VERSE LA PAIE VALIDEE de `mois` de l'engagement `engagement` : pendant qu'on le modifie, ce que versait la paie
/// d'avant. `None` : aucune paie validee.
pub fn net_valide(ctx: &Contexte, engagement: &NumeroDEngagement, mois: Mois) -> R<Option<Montant>> {
    let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let Some((_, o)) = stock.du_numero(mois, engagement)? else { return Ok(None) };
    Ok(crate::paies::chapitre(&ctx.racine, o, mois)?.as_ref().and_then(|c| c.ecrite()).map(net_paye_ecrit))
}

/// LA PAIE DE `mois` DE L'ENGAGEMENT `engagement` VIENT D'ETRE REVALIDEE, elle versait `avant` (`net_valide`) : plus basse, ce
/// qu'elle versait se garde (`PaieBaissee`), le plus haut quand elle baisse deux fois ; sauf si le montant deja verse est
/// note. Des notes qui ne se lisent pas n'empechent pas de valider : l'Historique le dit.
pub fn garder_la_baisse(ctx: &Contexte, engagement: &NumeroDEngagement, mois: Mois, avant: Montant) -> R<()> {
    if !socle::echec::de_cote(net_valide(ctx, engagement, mois))?.flatten().is_some_and(|apres| apres < avant) {
        return Ok(());
    }
    let Some(mut notes) = socle::echec::de_cote(NotesDesTropPercus::lire(&ctx.racine))? else { return Ok(()) };
    if notes.deja_verse(engagement, mois).is_some() || notes.versait(engagement, mois).is_some_and(|m| m >= avant) {
        return Ok(());
    }
    notes.baissees.retain(|b| !(b.engagement == *engagement && b.mois == mois));
    notes.baissees.push(PaieBaissee { engagement: *engagement, mois, versait: avant });
    notes.ecrire(&ctx.racine)
}

/// CE QUI A ETE VERSE DE TROP d'un montant deja verse note : lui, moins ce que paie la paie corrigee. La paie corrigee est
/// celle que la DSN du mois a declaree, une fois que le mois ne se corrige plus dans elle : ce qu'une DSN suivante en
/// change est un `EcartDeclare`, le contrat qui manquait a sa DSN compris. D'ici la, la paie presente. Un engagement
/// retire ou efface ne paie rien ; une paie corrigee qui verse autant ou plus ne laisse rien a rendre.
fn trop_de(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, stock: &Stock, departs: &Departs, ailleurs: bool, d: &DejaVerse) -> R<Montant> {
    let Some((_, o)) = stock.du_numero(d.mois, &d.engagement)? else { return Ok(d.montant) };
    let paye = match ailleurs {
        true => crate::etats::paies_declarees(ctx, compagnie, o, departs, d.mois, None)?.iter().find(|x| x.par.is_none()).map(|x| match &x.paie.pas {
            Some(v) => x.paie.net_paye(v),
            None => x.paie.net_a_payer_verse(),
        }),
        false if o.est_non_actif() => None,
        false => match crate::paies::chapitre(&ctx.racine, o, d.mois)? {
            Some(c) => match c.ecrite() {
                Some(p) => Some(net_paye_ecrit(p)),
                None => return Err(socle::refus!("sa paie de {} est à refaire.", d.mois.libelle(socle::mois::Graphie::Accentuee))),
            },
            None => None,
        },
    };
    Ok(match paye {
        Some(p) if p < d.montant => (d.montant - p).au_centime(),
        Some(_) => Montant::ZERO,
        None => d.montant,
    })
}

/// CE QU'UN SALARIE DOIT D'UN TROP-PERCU : ce que ses paies corrigees lui avaient verse de trop (`du`, des mois
/// `origines` ; `etats::EcartDeclare`, ce que les etats disent « À récupérer sur le salarié », et les montants deja verses
/// que la compagnie a notes, `DejaVerse`), ce que ses paies validees
/// en ont retenu, et ses remboursements notes. Les ecarts d'un meme mois d'origine se compensent : une correction defaite,
/// ou un contrat retire puis ressaisi sous un autre numero, ne laisse rien a rendre.
#[derive(Debug, Clone)]
pub struct TropPercu {
    pub salarie: IdSalarie,
    pub du: Montant,
    pub origines: Vec<Mois>,
    pub retenu: Montant,
    pub rembourses: Vec<Remboursement>,
    /// Chaque montant deja verse note, et ce qu'il a verse de trop (compris dans `du`) ; `None` : sa paie ne se lit pas.
    pub deja_verses: Vec<(DejaVerse, Option<Montant>)>,
}

impl TropPercu {
    pub fn rembourse(&self) -> Montant {
        self.rembourses.iter().map(|r| r.montant).sum()
    }

    /// Le montant deja verse, qui a verse `trop` de trop, se retire-t-il de ses notes ? Pas une fois retenu ou rembourse : le
    /// retirer ferait oublier ce que le salarie a rendu.
    pub fn se_retire(&self, trop: Montant) -> bool {
        trop.est_nul() || self.reste() >= trop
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
/// depart (une version passee), n'est plus actif, ou a deja ete corrige par une DSN, ou si la compagnie a note quelque chose de lui.
/// Des notes qui ne se lisent pas ne concernent pas chaque carte : l'Historique le dit.
pub fn peut_en_devoir(ctx: &Contexte, salarie: &IdSalarie, departs: &Departs) -> R<bool> {
    let notes = socle::echec::de_cote(NotesDesTropPercus::lire(&ctx.racine))?;
    if notes.is_some_and(|n| n.deja_verses.iter().any(|d| d.salarie == *salarie) || n.rembourses.iter().any(|r| r.salarie == *salarie)) {
        return Ok(true);
    }
    Ok(Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.contrats_du_salarie(salarie)?.iter().any(|o| {
        o.est_non_actif() || !o.brut.versions.is_empty() || o.carte().numero.as_ref().is_some_and(|n| departs.de(salarie, n).iter().any(|d| d.par.is_some()))
    }))
}

/// LES TROP-PERCUS DE LA COMPAGNIE, un par salarie qui en a eu un ou de qui la compagnie a note quelque chose, solde ou non ;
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
    let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let notes = NotesDesTropPercus::lire(&ctx.racine)?;
    for r in notes.rembourses.iter().filter(|r| seul.is_none_or(|s| *s == r.salarie)) {
        par_mois.entry(r.salarie.clone()).or_default();
    }
    let mut deja_verses: BTreeMap<IdSalarie, Vec<(DejaVerse, Option<Montant>)>> = BTreeMap::new();
    for d in notes.deja_verses.iter().filter(|d| seul.is_none_or(|s| *s == d.salarie)) {
        let du_mois = par_mois.entry(d.salarie.clone()).or_default().entry(d.mois).or_insert(Montant::ZERO);
        let ailleurs = match porteurs.de(d.mois) {
            OuSeCorrige::DansSaDsn => Some(false),
            OuSeCorrige::Ailleurs(_) => Some(true),
            // Deja dit par `porteurs.inconnus`.
            OuSeCorrige::NeSeLitPas(_) => None,
        };
        let trop = match ailleurs.map(|a| socle::echec::ou_son_refus(trop_de(ctx, compagnie, &stock, departs, a, d))).transpose()? {
            Some(Ok(m)) => {
                *du_mois += m;
                Some(m)
            }
            Some(Err(e)) => {
                non_lus.push(format!("{} : {}", ctx.nomme(&d.salarie), e.phrase));
                None
            }
            None => None,
        };
        deja_verses.entry(d.salarie.clone()).or_default().push((d.clone(), trop));
    }
    let mut de_chacun = Vec::new();
    if par_mois.is_empty() {
        return Ok(TropPercus { de_chacun, non_lus });
    }
    let regles = ctx.lu.regles()?;
    for (salarie, mois) in par_mois {
        let dus: BTreeMap<Mois, Montant> = mois.into_iter().filter(|(_, m)| *m > Montant::ZERO).collect();
        let rembourses: Vec<Remboursement> = notes.rembourses.iter().filter(|r| r.salarie == salarie).cloned().collect();
        let deja_verses: Vec<(DejaVerse, Option<Montant>)> = deja_verses.remove(&salarie).into_iter().flatten().collect();
        if dus.is_empty() && rembourses.is_empty() && deja_verses.is_empty() {
            continue;
        }
        let lu = socle::echec::ou_son_refus(retenu_sur_ses_paies(ctx, &stock, &regles, &salarie, sauf, &mut non_lus))?;
        match lu {
            Ok(retenu) => de_chacun.push(TropPercu { du: dus.values().copied().sum(), origines: dus.into_keys().collect(), retenu, rembourses, deja_verses, salarie }),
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
