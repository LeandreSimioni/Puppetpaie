//! LE TROP-PERCU D'UN SALARIE : ce qu'une paie passee lui a verse de trop, une fois corrigee apres sa DSN, et ce qu'il en
//! rend, retenu sur ses paies suivantes (la rubrique `droit::catalogue::TROP_PERCU`, dans la limite de
//! `droit::trop_percu::plafond`) ou rembourse par virement (`Remboursement`). Les textes :
//! `atelier/reference/sources/trop-percu/LISEZ-MOI.md`.

use std::collections::BTreeMap;

use droit::avis::Avis;
use droit::catalogue::TROP_PERCU;
use droit::contexte::{Contexte, IdSalarie};
use droit::dit;
use socle::date::Jour;
use socle::echec::{Classe, R};
use socle::grandeurs::{ImpotPreleve, Montant, NetApresImpot};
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
pub fn plafond(p: &Paie, pas: Option<&droit::pas::Versement>, a_charge: socle::compte::Compte) -> R<Montant> {
    let preleve = match pas {
        Some(v) => v.impot_retenu(),
        None => ImpotPreleve::ZERO,
    };
    let des_rappels = (p.net_a_payer_verse() - p.net_a_payer).montant();
    let net = p.brut.montant() - p.total_sal.montant() + des_rappels - preleve.montant();
    droit::trop_percu::plafond(net, p.engagement.date_du_versement()?, a_charge)
}

/// POURQUOI LA PAIE `p` NE PEUT RIEN RETENIR (`plafond` nul) : son net ne depasse pas ce que la loi laisse toujours.
pub fn pourquoi_rien(p: &Paie) -> R<Avis> {
    let le = p.engagement.date_du_versement()?;
    let laisse = droit::trop_percu::toujours_laisse(le)?;
    Ok(Avis::info(dit!("Rien ne se retient sur cette paie : elle ne dépasse pas les {} toujours laissés. La personne peut rembourser par virement.", socle::texte::euros(laisse)), droit::trop_percu::textes(le)?))
}

/// CE QU'UNE PAIE RETIENT D'UN TROP-PERCU AU-DELA DE CE QUE LA LOI PERMET : la paie le retient comme la carte le dit, et dit
/// la limite et son texte. La carte et la validation la jugent toutes deux ici, leur prelevement connu.
pub(crate) fn au_dela(ctx: &Contexte, p: &Paie, pas: Option<&droit::pas::Versement>) -> R<Option<Avis>> {
    let retenu = retenu_par(ctx, p)?;
    if retenu <= Montant::ZERO {
        return Ok(None);
    }
    let au_plus = plafond(p, pas, socle::compte::Compte::AUCUN)?;
    if retenu <= au_plus {
        return Ok(None);
    }
    let (le, euros) = (p.engagement.date_du_versement()?, socle::texte::euros::<Montant>);
    let phrase = match au_plus.est_nul() {
        true => dit!("Cette paie retient {} de trop-perçu : c'est trop, elle ne dépasse pas les {} toujours laissés à la personne.", euros(retenu), euros(droit::trop_percu::toujours_laisse(le)?)),
        false => dit!("Cette paie retient {} de trop-perçu : la limite est de {}.", euros(retenu), euros(au_plus)),
    };
    Ok(Some(Avis::avertir(phrase, droit::trop_percu::textes(le)?)))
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
    pub montant: NetApresImpot,
    #[serde(with = "socle::paris::ecrit::saisie")]
    pub saisi_le: socle::paris::Moment,
    pub qui: String,
}

/// CE QUE VERSAIT UNE PAIE AVANT QU'UNE MODIFICATION LA CHANGE, a la baisse, ou a la hausse passe son jour de paiement
/// (sans la question, le virement paierait deux fois ce qui est deja parti), sa DSN pas encore partie : la carte validee demande encore si
/// ce montant est deja parti (`trop-percu-deja-verse`), jusqu'a cette DSN ou a sa reponse (`DejaVerse`, ou `pas_verse`). La validation qui la baisse l'ecrit
/// (`garder_les_baisses`) : la paie d'avant, elle, ne se garde pas.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaieBaissee {
    pub engagement: NumeroDEngagement,
    pub mois: Mois,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub versait: NetApresImpot,
    /// Le mois ou etait cette paie, quand la modification a fait passer l'engagement a `mois` : la question se pose alors
    /// meme si le montant n'a pas baisse, et jusqu'a sa reponse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etait_en: Option<Mois>,
}

/// `config/trop-percus.json` : ce que la compagnie a note des trop-percus, dans l'ordre ou cela s'ecrit.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotesDesTropPercus {
    quoi: String,
    pub deja_verses: Vec<DejaVerse>,
    pub rembourses: Vec<Remboursement>,
    /// Une seule par paie : la premiere restee sans reponse, ce qui a pu partir d'abord (la question laisse corriger le
    /// montant).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub baissees: Vec<PaieBaissee>,
}

const QUOI: &str = "Ce que la compagnie a noté des paies versées en trop : un montant déjà versé quand la paie a été corrigée avant sa DSN, un remboursement par virement ; et, noté par le logiciel, ce que versait une paie que sa correction a baissée (baissees). Noté depuis la carte d'un engagement ou l'Historique ; aucun calcul de paie ne le lit.";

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

    /// La paie de `mois` de l'engagement `engagement`, telle qu'elle etait avant d'etre baissee ; `None` : elle ne l'a pas ete.
    pub fn baissee(&self, engagement: &NumeroDEngagement, mois: Mois) -> Option<&PaieBaissee> {
        self.baissees.iter().find(|b| b.engagement == *engagement && b.mois == mois)
    }
}

/// Le net paye que la page `p` a ecrit, son prelevement retire (`Paie::net_paye`).
fn net_paye_ecrit(p: &PaieEcrite) -> NetApresImpot {
    let net = p.paie.net_a_payer + crate::rappel::RappelCotise::net_a_payer_de(&p.paie.rappels);
    match &p.pas {
        Some(v) => net.apres(v.impot_retenu()),
        None => net.apres(ImpotPreleve::ZERO),
    }
}

/// LE CONTRAT DE L'ENGAGEMENT `o` N'A PAS COMMENCE au jour de la compagnie : rien n'y est travaille, aucune paie n'en est
/// versee, et la carte ne demande pas si l'ancien montant est parti. Une avance se dit sur la carte (l'acompte).
fn pas_commence(ctx: &Contexte, o: &crate::stock::Objet) -> bool {
    o.carte().debut_lu().is_some_and(|j| j > ctx.aujourdhui)
}

/// CE QU'UNE PAIE VALIDEE VERSAIT AVANT UNE MODIFICATION : son mois, son net, et le jour de versement qu'elle a ecrit
/// (`Engagement::versement_dit`).
#[derive(Debug, Clone, Copy)]
pub struct PaieVersee {
    pub mois: Mois,
    pub versait: NetApresImpot,
    pub le: Option<Jour>,
}

/// CE QUE VERSE LA PAIE VALIDEE de `mois` de l'engagement `engagement` : pendant qu'on le modifie, ce que versait la paie
/// d'avant. `None` : aucune paie validee, ou un contrat qui n'a pas commence (`pas_commence`), ou un
/// brouillon qui la donne a un autre salarie.
pub fn net_valide(ctx: &Contexte, engagement: &NumeroDEngagement, mois: Mois) -> R<Option<NetApresImpot>> {
    let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let Some((_, o)) = stock.du_numero(mois, engagement)? else { return Ok(None) };
    let au_brouillon = o.brut.brouillon.as_ref().filter(|b| b.mois == mois).is_some_and(|b| b.carte.salarie != o.carte().salarie);
    if pas_commence(ctx, o) || au_brouillon {
        return Ok(None);
    }
    Ok(crate::paies::chapitre(&ctx.racine, o, mois)?.as_ref().and_then(|c| c.ecrite()).map(net_paye_ecrit))
}

/// La compagnie a-t-elle repondu, sur le brouillon de la carte de `mois`, que l'ancien montant n'est pas parti
/// (`stock::CarteEnBrouillon::pas_verse`) ?
pub fn dite_pas_versee(ctx: &Contexte, engagement: &NumeroDEngagement, mois: Mois) -> R<bool> {
    let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    Ok(stock.du_numero(mois, engagement)?.is_some_and(|(_, o)| o.brut.brouillon.as_ref().is_some_and(|b| b.mois == mois && b.pas_verse)))
}

/// CE QUE VERSENT LES PAIES VALIDEES de l'engagement `o`, mois par mois : lu avant de modifier sa carte de `mois`, ce que
/// `garder_les_baisses` compare apres. Une paie qui ne se lit pas n'y est pas, ni celle d'un mois a venir, que personne n'a
/// encore versee (une validation ecrit les pages des douze mois suivants) ; celle de la carte elle-meme y est toujours,
/// si son contrat a commence (`pas_commence`).
pub fn nets_valides(ctx: &Contexte, o: &crate::stock::Objet, mois: Mois) -> R<Vec<PaieVersee>> {
    let mut out = Vec::new();
    if pas_commence(ctx, o) {
        return Ok(out);
    }
    let present = ctx.aujourdhui.mois_civil();
    for m in crate::paies::mois_ecrits(&ctx.racine, o)?.into_iter().filter(|m| *m <= present || *m == mois) {
        let lue = socle::echec::de_cote(crate::paies::chapitre(&ctx.racine, o, m))?.flatten();
        out.extend(lue.as_ref().and_then(|c| c.ecrite()).map(|p| PaieVersee { mois: m, versait: net_paye_ecrit(p), le: p.paie.engagement.date_paiement }));
    }
    Ok(out)
}

/// CE QUI EST DEJA PARTI D'UNE PAIE A VERSER : le contrat dont c'est la paie, le montant, et si la compagnie l'a dit
/// (`DejaVerse`) ou si la question attend encore sa reponse (`PaieBaissee`).
#[derive(Debug, Clone)]
pub struct DejaParti {
    pub salarie: IdSalarie,
    pub contrat: Option<NumeroContrat>,
    pub montant: NetApresImpot,
    pub note: bool,
}

/// Ce qui est deja parti des paies de `mois`, que l'etat des virements retire de ce qu'il verse, et les questions sans
/// reponse, qu'il rappelle ; celle d'une paie revenue a ce qu'elle versait ne se pose plus, comme sur sa carte. Des notes qui ne se lisent pas remontent : sans elles, on verserait peut-etre deux fois.
pub fn deja_partis(ctx: &Contexte, mois: Mois) -> R<Vec<DejaParti>> {
    let notes = NotesDesTropPercus::lire(&ctx.racine)?;
    let dites = notes.deja_verses.iter().filter(|d| d.mois == mois).map(|d| (&d.engagement, d.montant, true));
    let demandees = notes.baissees.iter().filter(|b| b.mois == mois && notes.deja_verse(&b.engagement, mois).is_none()).map(|b| (&b.engagement, b.versait, false));
    let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let mut out = Vec::new();
    for (engagement, montant, note) in dites.chain(demandees) {
        // Un engagement retire ou efface n'a plus de paie a verser.
        let Some((_, o)) = stock.du_numero(mois, engagement)? else { continue };
        let Some(salarie) = o.carte().salarie.clone() else { continue };
        let change_de_mois = notes.baissee(engagement, mois).is_some_and(|b| b.etait_en.is_some());
        if !note && !change_de_mois && net_valide(ctx, engagement, mois)?.is_some_and(|n| n == montant) {
            continue;
        }
        out.push(DejaParti { salarie, contrat: o.carte().numero.clone(), montant, note });
    }
    Ok(out)
}

/// L'engagement `engagement` a-t-il encore une paie a faire en `mois` ? Ce qui ne se lit pas ne se dit pas parti.
pub fn touche_encore(ctx: &Contexte, engagement: &NumeroDEngagement, mois: Mois) -> R<bool> {
    let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    Ok(match stock.du_numero(mois, engagement)? {
        Some((_, o)) => !matches!(socle::echec::de_cote(o.couvre(mois))?, Some(false)),
        None => false,
    })
}

/// L'ENGAGEMENT `engagement` VIENT D'ETRE MODIFIE, sa carte est a l'ecran de `ecran` ; ses paies versaient `avant`
/// (`nets_valides`). Chacune, sauf celle d'un mois qui se corrige dans une DSN suivante (`ailleurs` : elle dit elle-meme
/// ce qui a ete verse), garde ce qu'elle versait si elle baisse (`garder_la_baisse`), les mois suivants d'un contrat au
/// mois compris. Sa seule paie passee a un autre mois : ce qu'on en savait, et la question, la suivent. `pas_verse` : le
/// mois dont la compagnie a deja dit que l'ancien montant n'est pas parti (`stock::CarteEnBrouillon::pas_verse`).
pub fn garder_les_baisses(
    ctx: &Contexte, engagement: &NumeroDEngagement, avant: &[PaieVersee], ecran: Mois, pas_verse: Option<Mois>, ailleurs: &dyn Fn(Mois) -> R<bool>,
) -> R<()> {
    let partie = match avant {
        [p] if p.mois != ecran && !touche_encore(ctx, engagement, p.mois)? => Some(p.mois),
        _ => None,
    };
    for paie @ PaieVersee { mois, versait, .. } in avant {
        if ailleurs(*mois)? {
            continue;
        }
        if partie == Some(*mois) {
            demenager(ctx, engagement, *mois, ecran, (pas_verse != Some(*mois)).then_some(*versait))?;
        } else if pas_verse != Some(*mois) {
            garder_la_baisse(ctx, engagement, paie)?;
        }
    }
    Ok(())
}

/// LA PAIE DE L'ENGAGEMENT `engagement` PASSE DU MOIS `de` AU MOIS `vers` : le montant deja verse qu'on en avait note la
/// suit ; sinon, elle versait `versait`, et la carte demande si c'est deja parti. `None` : la compagnie a deja repondu non.
fn demenager(ctx: &Contexte, engagement: &NumeroDEngagement, de: Mois, vers: Mois, versait: Option<NetApresImpot>) -> R<()> {
    let Some(mut notes) = socle::echec::de_cote(NotesDesTropPercus::lire(&ctx.racine))? else { return Ok(()) };
    let mut avait = notes.baissee(engagement, de).cloned();
    notes.baissees.retain(|b| !(b.engagement == *engagement && b.mois == de));
    if notes.deja_verse(engagement, vers).is_none() {
        if let Some(d) = notes.deja_verses.iter_mut().find(|d| d.engagement == *engagement && d.mois == de) {
            d.mois = vers;
            avait = None;
        } else if let Some(versait) = versait {
            let versait = match &avait {
                Some(b) => b.versait,
                None => versait,
            };
            // Revenue au mois ou elle etait d'abord, la paie n'a pas change de mois : seule une baisse se demande encore.
            let etait_en = avait.as_ref().and_then(|b| b.etait_en).or(Some(de)).filter(|m| *m != vers);
            avait = Some(PaieBaissee { engagement: *engagement, mois: vers, versait, etait_en });
        } else {
            avait = None;
        }
        notes.baissees.extend(avait);
    }
    notes.ecrire(&ctx.racine)
}

/// « NON, PAS ENCORE VERSE » : l'ancien montant de la paie de `mois` de l'engagement `o` n'est pas parti. Ce qu'elle versait
/// s'oublie, et le brouillon qui la baisse le retient jusqu'a sa validation. `false` : rien ne le demandait.
pub fn pas_verse(ctx: &Contexte, o: &crate::stock::Objet, adresse: &crate::stock::AdresseDeLaCarte, mois: Mois) -> R<bool> {
    let mut notes = NotesDesTropPercus::lire(&ctx.racine)?;
    let brouillon = o.brut.brouillon.as_ref().filter(|b| b.mois == mois && !b.pas_verse).cloned();
    let gardee = notes.baissee(&adresse.engagement, mois).is_some();
    if gardee {
        notes.baissees.retain(|b| !(b.engagement == adresse.engagement && b.mois == mois));
        notes.ecrire(&ctx.racine)?;
    }
    let change = gardee || brouillon.is_some();
    if let Some(b) = brouillon {
        crate::stock::poser_le_brouillon(ctx, adresse.mois, adresse, Some(crate::stock::CarteEnBrouillon { pas_verse: true, ..b }))?;
    }
    Ok(change)
}

/// LA PAIE DE `mois` DE L'ENGAGEMENT `engagement` VIENT D'ETRE REVALIDEE, elle versait `avant` (`net_valide`) : plus basse, ce
/// qu'elle versait se garde (`PaieBaissee`) ; plus haute, il se garde si son jour de paiement est passe ; celui qu'une
/// modification d'avant a garde, sans reponse, reste ; sauf si le montant deja verse est
/// note. Une paie qui reste a refaire, ou qui n'est plus de ce mois, le garde aussi : ce qu'elle versait n'est ecrit nulle part ailleurs. Des notes qui ne se lisent pas n'empechent pas de valider : l'Historique le dit.
fn garder_la_baisse(ctx: &Contexte, engagement: &NumeroDEngagement, paie: &PaieVersee) -> R<()> {
    let PaieVersee { mois, versait: avant, le } = *paie;
    let apres = socle::echec::de_cote(net_valide(ctx, engagement, mois))?.flatten();
    let monte = apres.is_some_and(|apres| apres > avant);
    if apres == Some(avant) || (monte && le.is_some_and(|j| j > ctx.aujourdhui)) {
        return Ok(());
    }
    let Some(mut notes) = socle::echec::de_cote(NotesDesTropPercus::lire(&ctx.racine))? else { return Ok(()) };
    if notes.deja_verse(engagement, mois).is_some() || notes.baissee(engagement, mois).is_some() {
        return Ok(());
    }
    notes.baissees.push(PaieBaissee { engagement: *engagement, mois, versait: avant, etait_en: None });
    notes.ecrire(&ctx.racine)
}

/// CE QUI A ETE VERSE DE TROP d'un montant deja verse note : lui, moins ce que paie la paie corrigee. La paie corrigee est
/// celle que la DSN du mois a declaree, une fois que le mois ne se corrige plus dans elle : ce qu'une DSN suivante en
/// change est un `EcartDeclare`, le contrat qui manquait a sa DSN compris. D'ici la, la paie presente. Un engagement
/// retire ou efface ne paie rien ; une paie corrigee qui verse autant ou plus ne laisse rien a rendre.
fn trop_de(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, stock: &Stock, departs: &Departs, ailleurs: bool, d: &DejaVerse) -> R<Montant> {
    let Some((_, o)) = stock.du_numero(d.mois, &d.engagement)? else { return Ok(d.montant.montant()) };
    let paye = match ailleurs {
        true => crate::etats::paies_declarees(ctx, compagnie, o, departs, d.mois, None)?.iter().find(|x| x.par.is_none()).map(|x| match &x.paie.pas {
            Some(v) => x.paie.net_paye(v),
            None => x.paie.net_a_payer_verse().apres(ImpotPreleve::ZERO),
        }),
        false if o.est_non_actif() => None,
        false => match crate::paies::chapitre(&ctx.racine, o, d.mois)? {
            Some(c) => match c.ecrite() {
                Some(p) => Some(net_paye_ecrit(p)),
                None => return Err(socle::refus!("sa paie {} est à refaire.", socle::texte::de(&d.mois.libelle(socle::mois::Graphie::Accentuee)))),
            },
            None => None,
        },
    };
    Ok(match paye {
        Some(p) if p < d.montant => (d.montant - p).montant().au_centime(),
        Some(_) => Montant::ZERO,
        None => d.montant.montant(),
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
/// depart (une version passee qui est partie), n'est plus actif, ou a deja ete corrige par une DSN, ou si la compagnie
/// a note quelque chose de lui. Des notes qui ne se lisent pas ne concernent pas chaque carte : l'Historique le dit.
pub fn peut_en_devoir(ctx: &Contexte, salarie: &IdSalarie, departs: &Departs) -> R<bool> {
    let notes = socle::echec::de_cote(NotesDesTropPercus::lire(&ctx.racine))?;
    if notes.is_some_and(|n| n.deja_verses.iter().any(|d| d.salarie == *salarie) || n.rembourses.iter().any(|r| r.salarie == *salarie)) {
        return Ok(true);
    }
    Ok(Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.contrats_du_salarie(salarie)?.iter().any(|o| {
        o.est_non_actif() || o.brut.une_version_est_partie() || o.carte().numero.as_ref().is_some_and(|n| departs.de(salarie, n).iter().any(|d| d.par.is_some()))
    }))
}

/// CE QUE CHAQUE SALARIE DOIT DE CHAQUE MOIS D'ORIGINE, avant ce qu'il en a rendu ; negatif : c'est la compagnie qui lui
/// doit. `avant` : tel qu'avant les ecarts que la DSN de ce mois porte. `deja_verses` : chaque montant note, et ce qu'il a
/// verse de trop.
struct Dus {
    par_mois: BTreeMap<IdSalarie, BTreeMap<Mois, Montant>>,
    deja_verses: BTreeMap<IdSalarie, Vec<(DejaVerse, Option<Montant>)>>,
    non_lus: Vec<String>,
}

fn dus(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, stock: &Stock, notes: &NotesDesTropPercus, departs: &Departs, porteurs: &PorteursDesCorrections, seul: Option<&IdSalarie>, avant: Option<Mois>,
) -> R<Dus> {
    let mut non_lus: Vec<String> = porteurs.inconnus().map(|(m, p)| format!("Les corrections {} ne se lisent pas : {}", socle::texte::de(&m.libelle(socle::mois::Graphie::Accentuee)), p)).collect();
    let mut par_mois: BTreeMap<IdSalarie, BTreeMap<Mois, Montant>> = BTreeMap::new();
    for porteur in porteurs.mois_qui_portent(departs).into_iter().filter(|p| avant.is_none_or(|m| *p < m)) {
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
    let mut deja_verses: BTreeMap<IdSalarie, Vec<(DejaVerse, Option<Montant>)>> = BTreeMap::new();
    for d in notes.deja_verses.iter().filter(|d| seul.is_none_or(|s| *s == d.salarie)) {
        let du_mois = par_mois.entry(d.salarie.clone()).or_default().entry(d.mois).or_insert(Montant::ZERO);
        let ailleurs = match porteurs.de(d.mois) {
            OuSeCorrige::DansSaDsn => Some(false),
            OuSeCorrige::Ailleurs(_) => Some(true),
            // Deja dit par `porteurs.inconnus`.
            OuSeCorrige::NeSeLitPas(_) => None,
        };
        let trop = match ailleurs.map(|a| socle::echec::ou_son_refus(trop_de(ctx, compagnie, stock, departs, a, d))).transpose()? {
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
    Ok(Dus { par_mois, deja_verses, non_lus })
}

/// CE QUE LE SALARIE `salarie` A ENCORE DE TROP DE CHAQUE MOIS D'ORIGINE, avant les ecarts que la DSN de `mois` porte : ce
/// qu'il doit, moins ce que ses paies jusqu'a `mois` en ont retenu et ce qu'il a rembourse d'ici la, le plus ancien
/// d'abord. Un ecart de `mois` qui lui redonne ce qu'il a garde n'est pas un virement : l'argent est deja chez lui
/// (`documents::etats_paie::etat_des_virements`). Refus : une de ces choses ne se lit pas.
pub fn encore_garde(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, departs: &Departs, porteurs: &PorteursDesCorrections, salarie: &IdSalarie, mois: Mois,
) -> R<BTreeMap<Mois, Montant>> {
    let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let notes = NotesDesTropPercus::lire(&ctx.racine)?;
    let Dus { mut par_mois, mut non_lus, .. } = dus(ctx, compagnie, &stock, &notes, departs, porteurs, Some(salarie), Some(mois))?;
    let mut gardes: BTreeMap<Mois, Montant> = par_mois.remove(salarie).into_iter().flatten().filter(|(_, m)| *m > Montant::ZERO).collect();
    if gardes.is_empty() && non_lus.is_empty() {
        return Ok(gardes);
    }
    let retenu = retenu_sur_ses_paies(ctx, &stock, &ctx.lu.regles()?, salarie, None, Some(mois), &mut non_lus)?;
    if !non_lus.is_empty() {
        return Err(socle::refus!("Ce que {} a déjà reçu ne se lit pas en entier : {}", ctx.nomme(salarie), non_lus.join(" ")));
    }
    let mut rendu = retenu + notes.rembourses.iter().filter(|r| r.salarie == *salarie && r.le <= mois.dernier_jour()).map(|r| r.montant).sum::<Montant>();
    for g in gardes.values_mut() {
        let pris = rendu.max(Montant::ZERO).min(*g);
        *g -= pris;
        rendu -= pris;
    }
    Ok(gardes)
}

/// LES TROP-PERCUS DE LA COMPAGNIE, un par salarie qui en a eu un ou de qui la compagnie a note quelque chose, solde ou non ;
/// `seul` : du seul salarie nomme. `porteurs` : ceux du meme `seul`
/// (`compagnie::etat_dsn::porteurs_des_corrections_de`). `sauf` : la paie qu'on modifie, dont la retenue deja validee ne
/// se compte pas.
pub fn trop_percus(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, departs: &Departs, porteurs: &PorteursDesCorrections, seul: Option<&IdSalarie>, sauf: Option<(&NumeroContrat, Mois)>,
) -> R<TropPercus> {
    let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let notes = NotesDesTropPercus::lire(&ctx.racine)?;
    let Dus { mut par_mois, mut deja_verses, mut non_lus } = dus(ctx, compagnie, &stock, &notes, departs, porteurs, seul, None)?;
    for r in notes.rembourses.iter().filter(|r| seul.is_none_or(|s| *s == r.salarie)) {
        par_mois.entry(r.salarie.clone()).or_default();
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
        let lu = socle::echec::ou_son_refus(retenu_sur_ses_paies(ctx, &stock, &regles, &salarie, sauf, None, &mut non_lus))?;
        match lu {
            Ok(retenu) => de_chacun.push(TropPercu { du: dus.values().copied().sum(), origines: dus.into_keys().collect(), retenu, rembourses, deja_verses, salarie }),
            Err(e) => non_lus.push(format!("{} : {}", ctx.nomme(&salarie), e.phrase)),
        }
    }
    Ok(TropPercus { de_chacun, non_lus })
}

/// Ce que les paies validees du salarie `salarie` ont retenu, sans celle de `sauf`, et jusqu'au mois `jusqu_a`. Une paie ecrite refusee ou qui ne se
/// lit plus ne dit pas ce qu'elle retient : elle va dans `non_lus`.
fn retenu_sur_ses_paies(
    ctx: &Contexte, stock: &Stock, regles: &droit::catalogue::Regles, salarie: &IdSalarie, sauf: Option<(&NumeroContrat, Mois)>, jusqu_a: Option<Mois>, non_lus: &mut Vec<String>,
) -> R<Montant> {
    let mut total = Montant::ZERO;
    for o in stock.contrats_du_salarie(salarie)?.iter().filter(|o| !o.est_non_actif()) {
        for (mois, c) in crate::paies::presentes(&ctx.racine, o)? {
            if jusqu_a.is_some_and(|m| mois > m) || sauf.is_some_and(|(n, m)| o.carte().numero.as_ref() == Some(n) && m == mois) {
                continue;
            }
            match c.ecrite() {
                Some(p) => total += retenu(regles, &p.paie.remuneration),
                None => non_lus.push(format!("{} : sa paie {} est à refaire.", ctx.nomme(salarie), socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee)))),
            }
        }
    }
    Ok(total)
}
