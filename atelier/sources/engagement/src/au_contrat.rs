//! LA REMUNERATION TELLE QU'UN CONTRAT LA DIT : le travail fait le brut, un defraiement se dit entier, a cote (Leandre,
//! 27/12/2026 : « Un défraiement, c'est pas un brut »). La paie coupe un frais a sa limite d'exoneration
//! (`crate::frais_au_dela`) et compte la part qui la depasse dans le brut, sauf facture : c'est l'affaire du bulletin,
//! apres coup. Ce qui est convenu est la nuit entiere, a son prix, avec ou sans facture.
//!
//! Les textes : C. trav. L. 1242-12, 7° (« Le montant de la rémunération et de ses différentes composantes, y compris les
//! primes et accessoires de salaire s'il en existe », `atelier/reference/sources/code-du-travail/xml/L1242-12.xml`) ; l'annexe
//! du cirque de la convention 3090, KALIARTI000028157878, 2.1.2, nomme a part « le montant de la rémunération » et « les
//! modalités d'attribution de l'indemnité journalière de déplacement ou de prise en charge des frais professionnels ».

use crate::calcul::{LigneBrut, Paie};
use crate::ligne::PaiementDeLigne;
use droit::catalogue::Regles;
use socle::date::Jour;
use socle::grandeurs::{Brut, Montant, NonNul};

/// Les lignes que le contrat cite, chaque frais entier, et le brut qu'il dit : celui de la paie, sans la part des frais
/// qui depasse leur limite.
pub struct RemunerationDuContrat {
    pub lignes: Vec<LigneBrut>,
    pub brut: Brut,
}

/// Une ligne citee, et ses jours : ils disent quel frais une part au-dela complete.
struct Citee {
    ligne: LigneBrut,
    jours: Vec<Jour>,
}

impl RemunerationDuContrat {
    /// Celle de la paie `p`, dont chaque ligne de remuneration vient de la ligne d'engagement de meme rang
    /// (`calcul::lignes_brut`). `regles` : les copies de rubriques de la compagnie.
    pub fn de(p: &Paie, regles: &Regles) -> RemunerationDuContrat {
        let remuneration = |l: &LigneBrut| crate::remuneration_ensemble(&regles.de(&l.code));
        let mut citees: Vec<Citee> = Vec::new();
        let mut brut = p.brut;
        for (l, b) in p.engagement.lignes.iter().zip(&p.remuneration) {
            let jours: Vec<Jour> = l.dates().iter().map(|d| d.jour()).collect();
            // Une part dans le brut dont le frais, lui, n'y est pas (`remuneration_ensemble`) : elle rejoint celui de ses jours.
            let est_son_frais = |c: &Citee| b.soumis.vraie() && !c.ligne.soumis.vraie() && remuneration(&c.ligne) == remuneration(b);
            let siens: Vec<usize> = (0..citees.len()).filter(|i| est_son_frais(&citees[*i]) && jours.iter().all(|j| citees[*i].jours.contains(j))).collect();
            let Some((&premier, autres)) = siens.split_first() else {
                citees.push(Citee { ligne: b.clone(), jours });
                continue;
            };
            brut -= Brut::dit(b.montant);
            if autres.is_empty() {
                completer(&mut citees[premier].ligne, b);
                reunir_au_meme_prix(&mut citees, premier);
            } else {
                // Deux repas des memes jours : rien d'ecrit ne dit lequel depasse. Leur total est juste, un prix ne le serait pas.
                for i in autres.iter().rev() {
                    let c = citees.remove(*i);
                    en_un_total(&mut citees[premier].ligne, c.ligne.montant);
                    citees[premier].jours.extend(c.jours);
                }
                en_un_total(&mut citees[premier].ligne, b.montant);
            }
        }
        RemunerationDuContrat { lignes: citees.into_iter().map(|c| c.ligne).collect(), brut }
    }
}

/// Le frais `l` retrouve son prix entier : sa part au-dela `part` revient sur ses unites.
fn completer(l: &mut LigneBrut, part: &LigneBrut) {
    let entier = match l.paiement {
        PaiementDeLigne::Unites(q, _) => NonNul::de(q).map(|unites| PaiementDeLigne::Unites(q, (l.paiement.montant() + part.paiement.montant()).par(unites))),
        _ => None,
    };
    match entier {
        Some(p) => {
            l.paiement = p;
            l.montant = p.montant().au_centime();
        }
        None => en_un_total(l, part.montant),
    }
}

/// La ligne `l` ne dit plus que son total, `de_plus` compris.
fn en_un_total(l: &mut LigneBrut, de_plus: Montant) {
    l.montant += de_plus;
    l.paiement = PaiementDeLigne::une_fois(l.unite, l.montant);
}

/// Le frais au rang `i`, entier, et un autre de la meme rubrique au meme prix n'en font qu'un : la paie n'avait separe
/// leurs jours que par leur limite (`crate::frais_au_dela`).
fn reunir_au_meme_prix(citees: &mut Vec<Citee>, i: usize) {
    let PaiementDeLigne::Unites(q, prix) = citees[i].ligne.paiement else { return };
    let meme = |c: &Citee| matches!(c.ligne.paiement, PaiementDeLigne::Unites(_, p) if socle::texte::euros_du_taux(p) == socle::texte::euros_du_taux(prix));
    let Some(j) = (0..i).find(|j| citees[*j].ligne.code == citees[i].ligne.code && meme(&citees[*j])) else { return };
    let c = citees.remove(i);
    let PaiementDeLigne::Unites(deja, _) = citees[j].ligne.paiement else { return };
    let p = PaiementDeLigne::Unites(deja + q, prix);
    citees[j].ligne.paiement = p;
    citees[j].ligne.montant = p.montant().au_centime();
    citees[j].jours.extend(c.jours);
}
