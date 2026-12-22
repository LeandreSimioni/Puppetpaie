//! Les corrections des mois deja deposes, telles que la DSN d'un mois suivant les embarque : `regularisations_pour`,
//! `resume_regularisations` ; ce qui est du se choisit dans l'engagement (`engagement::etats::corrections_dues`,
//! `engagement::etats::annulations_dues`), la seule selection.
//!
//! Corriger, c'est modifier l'engagement et le revalider. Ce qui est a corriger se tire de la comparaison entre la
//! version presente de chaque engagement valide et celle sur laquelle les DSN parties l'ont declare
//! (`engagement::etats::correction_due`), pour un mois dont l'annule-et-remplace n'est plus admis
//! (`se_corrige_ailleurs`). La paie d'avant (`Reg::avant`) est la derniere paie declaree du contrat, elle ne se recalcule
//! pas (regle 4) ; la paie d'apres est la paie ecrite de la version presente. La DSN declare ces deux paies telles
//! quelles ; elle ne fabrique aucun bulletin : celui de la paie corrigee part avec les documents de son mois.


use engagement::calcul::Paie;
use engagement::stock::VersionDeLEngagement;
use engagement::variables::VariablesDeLaCompagnie;
use droit::contexte::Contexte;
use socle::date::Jour;
use socle::mois::Mois;
use socle::texte::euros;
use socle::echec::R;
use socle::echec::{erreur, Classe};
use socle::grandeurs::Montant;
use socle::echec::Echec;
use crate::versement_declare::{self, VersementDeclare};


/// Une correction embarquee : un contrat d'un mois deja declare dont la paie validee presente n'est plus celle que les
/// DSN parties ont declaree, et les deux paies.
pub struct Reg {
    pub mois: Mois,
    /// La version presente de l'engagement, que la correction declare, et le jour ou elle a ete validee.
    pub version: VersionDeLEngagement,
    pub decidee_le: Option<Jour>,
    /// La paie d'avant : la derniere paie declaree du contrat, telle que la version de l'engagement sur laquelle la DSN
    /// est partie la porte (`versement_declare::dernier_declare`) ; ce qui s'en imprime et le contrat qu'elle declare. Ce que la correction
    /// annule, au nominatif comme a l'agrege, se lit dans `declare` ; ce qui a ete paye, dans `net_deja_verse`.
    pub avant: Paie,
    /// Le dernier etat declare du contrat : le versement de la paie declaree, celle de la DSN du mois d'origine ou de la
    /// derniere correction deja portee (`versement_declare::dernier_declare`).
    pub declare: VersementDeclare,
    /// Le net a payer avant impot deja verse au salarie pour le contrat, lu dans la derniere paie declaree : celle du
    /// mois d'origine, ou celle de la derniere correction deja portee (`versement_declare::dernier_declare`).
    pub net_deja_verse: Montant,
    /// La paie corrigee : celle que la version presente de l'engagement valide a ecrite pour le mois d'origine.
    pub apres: Paie,
}

/// LES CORRECTIONS QU'UNE DSN PORTE (`regularisations_pour`), et la phrase de chacune qu'elle ne porte pas : la paie
/// declaree qu'elle corrige ne se lit plus (`Classe::PaiePartieIllisible`). Celle-la reste due, et la DSN part sans elle.
pub struct CorrectionsDeLaDsn {
    pub portees: Vec<Reg>,
    pub de_cote: Vec<String>,
}

impl CorrectionsDeLaDsn {
    /// Le resultat `lu` d'une correction de `mois` pour l'engagement `o` ; `None` : elle se met de cote.
    fn ou_de_cote<T>(&mut self, ctx: &Contexte, mois: Mois, o: &engagement::stock::Objet, lu: R<T>) -> R<Option<T>> {
        match lu {
            Err(e) if e.classe == Some(Classe::PaiePartieIllisible) => {
                self.de_cote.push(format!(
                    "{} : cette DSN ne porte pas sa correction de {}, et part sans elle. La paie déjà déclarée ne se lit plus. Écrire à l'éditeur, « Un problème, une idée ? ».",
                    engagement::etats::qui_de(ctx, o),
                    mois.libelle(socle::mois::Graphie::Accentuee)
                ));
                Ok(None)
            }
            lu => lu.map(Some),
        }
    }
}

/// UN MOIS SE CORRIGE DANS UNE DSN SUIVANTE quand sa DSN reelle est partie (un depart DSN du mois lui-meme, `departs`)
/// et que son annule-et-remplace n'est plus admis (la veille de l'echeance passee, cahier technique DSN §1.4.2) ; tant qu'il l'est,
/// sa propre DSN se refait. Un mois dont la DSN est celle de l'ancien logiciel (`engagement::importe::dsn_deposee`) se
/// corrige toujours ailleurs : sa DSN n'a pas ete faite ici et ne se refait pas ici (regle 4).
pub fn se_corrige_ailleurs(ctx: &Contexte, departs: &engagement::departs::Departs, mois: Mois) -> R<bool> {
    use engagement::departs::Envoi;
    if engagement::importe::dsn_deposee(&ctx.lu, mois).map_err(|e| e.reclasser(Classe::Illisible))?.is_some() {
        return Ok(true);
    }
    let partie = departs
        .engagements()
        .any(|(c, n)| departs.de(c, n).iter().any(|d| d.envoi == Envoi::Dsn && d.par.is_none() && d.mois == Some(mois)));
    if !partie {
        return Ok(false);
    }
    let limite = crate::echeance_dsn::de_la_compagnie(ctx, mois)?.veille()?;
    Ok(ctx.aujourdhui > limite)
}

/// `regularisations_pour` : les corrections que la DSN de `mois_courant` porte, de chaque mois anterieur qui se corrige
/// ailleurs que dans sa DSN (`se_corrige_ailleurs`), chacune avec le versement DECLARE (`versement_declare::dernier_declare`), sa paie
/// d'avant (telle que declaree, ou telle que la correction portee precedente l'a laissee) et sa paie d'apres (la paie
/// ecrite de la version presente) ; et celles qu'elle ne porte pas (`CorrectionsDeLaDsn`).
pub fn regularisations_pour(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois_courant: Mois, departs: &engagement::departs::Departs) -> R<CorrectionsDeLaDsn> {
    let mut out = CorrectionsDeLaDsn { portees: Vec::new(), de_cote: Vec::new() };
    for mois in engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues).and_then(|s| s.mois_saisis(Mois::du_jour(&ctx.aujourdhui))).map_err(|e| e.reclasser(Classe::Illisible))? {
        if mois >= mois_courant {
            break;
        }
        if !se_corrige_ailleurs(ctx, departs, mois)? {
            continue;
        }
        annulations(ctx, compagnie, departs, mois, mois_courant, &mut out)?;
        let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
        let Some(data) = stock.vue_du_mois(mois)? else { continue };
        // Ce qu'une regularisation corrige ne se dit pas sans chaque carte validee du mois.
        stock.toutes_les_validees_se_lisent(&ctx.lu, mois)?;
        for c in engagement::etats::corrections_dues(ctx, compagnie, mois, Some(mois_courant), departs, engagement::etats::tout_le_mois)? {
            let c = c?;
            let Some(due) = out.ou_de_cote(ctx, mois, c.valide.objet(), c.due).map_err(|m| m.reclasser(Classe::MoisNonRegularisable))? else { continue };
            let Some(declarees) = due else { continue };
            let apres = c.valide.paie(ctx, compagnie, &data, c.rang)?;
            let version = c.valide.version().ok_or_else(|| {
                erreur(
                    Classe::MoisNonRegularisable,
                    format!("Correction de {} pour {} : la validation de l'engagement ne porte pas son numéro de version, ce qu'elle déclare ne se dit pas. La revalider.", mois, documents::tableaux_export::qui_souple(&apres.salarie)),
                )
            })?;
            let decidee_le = Some(c.valide.le().jour_de_paris());
            if declarees.is_empty() {
                out.portees.push(ajout(mois, version, decidee_le, apres)?);
                continue;
            }
            let numero = apres.engagement.numero.clone();
            let refus = |quoi: &str| {
                erreur(
                    Classe::MoisNonRegularisable,
                    format!(
                        "Correction de {} pour {} (contrat {}) : {}. Une regularisation annule ce qui a ete DECLARE : elle le lit dans la version de l'engagement sur laquelle la DSN est partie, elle ne le recalcule pas. La DSN de {} ne se produit pas tant que ce n'est pas regle.",
                        mois,
                        documents::tableaux_export::qui_souple(&apres.salarie),
                        engagement::numeros::numero_dit(numero.as_ref(), "", "", "sans numero"),
                        quoi,
                        mois_courant
                    ),
                )
            };
            if numero.is_none() {
                return Err(refus("le numero sous lequel le contrat a ete declare (S21.G00.40.009) n'est pas connu"));
            }
            let lu = versement_declare::dernier_declare(ctx, compagnie, c.valide.objet(), departs, mois, mois_courant)
                .map_err(|e| Echec { a_part: e.a_part, ..refus(&e.phrase) })?
                .ok_or_else(|| refus(&format!("aucune DSN partie n'a declare ce contrat pour {}", mois)))?;
            out.portees.push(Reg {
                mois,
                version,
                decidee_le,
                avant: lu.avant,
                declare: lu.versement,
                net_deja_verse: lu.net_deja_verse,
                apres,
            });
        }
    }
    out.portees.extend(versements_a_corriger(ctx, compagnie, mois_courant, departs)?);
    Ok(out)
}

/// LES CORRECTIONS DES VERSEMENTS DE RAPPELS DE CONTRATS FINIS que la DSN de `mois_courant` porte, de chaque mois
/// anterieur qui se corrige ailleurs (`se_corrige_ailleurs`) : le versement se corrige par le meme chemin qu'une paie
/// (Leandre, 03/12/2026 : « il doit être déclaré par la DSN ») : ce que la DSN a emporte de lui
/// (`engagement::etats::VersementACorriger::declare`) s'annule et l'etat present le remplace ; rien de declare, il se
/// declare en entier (`ajout`). Les mois parcourus vont du premier mois saisi au mois d'avant `mois_courant` : un
/// versement vit dans un mois d'apres son contrat.
fn versements_a_corriger(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois_courant: Mois, departs: &engagement::departs::Departs) -> R<Vec<Reg>> {
    let mut out = Vec::new();
    let Some(premier) = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues).and_then(|s| s.mois_saisis(Mois::du_jour(&ctx.aujourdhui))).map_err(|e| e.reclasser(Classe::Illisible))?.into_iter().next() else { return Ok(out) };
    let mut mois = premier;
    while mois < mois_courant {
        if se_corrige_ailleurs(ctx, departs, mois)? {
            for c in engagement::etats::versements_a_corriger(ctx, compagnie, mois, mois_courant, departs).map_err(|m| m.reclasser(Classe::MoisNonRegularisable))? {
                let version = c.valide.version().ok_or_else(|| {
                    erreur(
                        Classe::MoisNonRegularisable,
                        format!("Correction de {} pour {} : le contrat ne porte pas son numéro de version. Le revalider.", mois, documents::tableaux_export::qui_souple(&c.present.salarie)),
                    )
                })?;
                let decidee_le = Some(c.le.jour_de_paris());
                out.push(match c.declare {
                    None => ajout(mois, version, decidee_le, c.present)?,
                    Some(avant) => Reg {
                        mois,
                        version,
                        decidee_le,
                        declare: versement_declare::du_versement_de_rappels(ctx, &avant, mois)?,
                        net_deja_verse: avant.net_a_payer_verse(),
                        avant,
                        apres: c.present,
                    },
                });
            }
        }
        mois = mois.suivant();
    }
    Ok(out)
}

/// LES ANNULATIONS DE `mois` que la DSN de `mois_courant` porte : chaque engagement non actif que la derniere DSN qui a
/// declare ce mois a declare actif (`NonActif::correction_due`). Ce qui a ete declare pour lui, lu dans la version sur
/// laquelle elle est partie (`versement_declare::dernier_declare`, regle 4), s'annule en entier, et rien ne le remplace :
/// la paie d'apres est la meme, annulee (`Paie::annulee`), et le redacteur n'ecrit d'elle que l'annulation. Cahier
/// technique DSN 2027.1, `atelier/reference/norme-dsn/texte-2027/chapitre-2-principes-de-constitution.txt` : §2.1.2.1
/// (p. 19, « une correction est un evenement connu apres la date de cloture de la paie. Il donne lieu a la declaration
/// d'une correction dans la DSN suivante ») et §2.1.3.6 (p. 30, l'approche « par annulation et remplacement » : une
/// « annulation de la declaration initiale accompagnee si opportun d'une declaration corrective » ; ici, aucune).
fn annulations(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, departs: &engagement::departs::Departs, mois: Mois, mois_courant: Mois, out: &mut CorrectionsDeLaDsn) -> R<()> {
    // Le refus de ce mois (`Echec::refuse_un_mois`) dit que ses engagements ne se lisent pas ; le reste (une panne)
    // remonte avec sa classe.
    let non_actifs = engagement::etats::non_actifs_du_mois(ctx, mois).map_err(|e| match e.refuse_un_mois() {
        true => e.reclasser(Classe::Illisible),
        false => e,
    })?;
    for a in engagement::etats::annulations_dues(ctx, compagnie, mois, &non_actifs, mois_courant, departs, engagement::etats::tout_le_mois) {
        let a = a?;
        let n = a.non_actif;
        if out.ou_de_cote(ctx, mois, n.objet(), a.due)?.flatten().is_none() {
            continue;
        }
        let lu = versement_declare::dernier_declare(ctx, compagnie, n.objet(), departs, mois, mois_courant)?
            .ok_or_else(|| {
                let numero = engagement::numeros::numero_dit(n.objet().carte().numero.as_ref(), "le contrat ", "", "un contrat sans numero");
                erreur(Classe::Illisible, format!("{} : aucune DSN partie n'a declare {} de ce mois", mois, numero))
            })?;
        let apres = lu.avant.annulee();
        out.portees.push(Reg {
            mois,
            version: n.version(),
            decidee_le: Some(n.le().jour_de_paris()),
            avant: lu.avant,
            declare: lu.versement,
            net_deja_verse: lu.net_deja_verse,
            apres,
        });
    }
    Ok(())
}

/// La version de l'engagement d'un mois corrige qu'une DSN porte (`versions_portees`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct VersionPortee {
    pub salarie: droit::contexte::IdSalarie,
    pub numero: engagement::numeros::NumeroContrat,
    pub version: VersionDeLEngagement,
    /// Le mois corrige.
    pub mois: Mois,
}

/// LES VERSIONS QUE PORTENT LES CORRECTIONS `regs` (`regularisations_pour`, lues par la fabrication de la DSN) pour
/// l'etablissement `nic` : pour chacune, la version de l'engagement du mois corrige, `{"salarie", "numero", "version",
/// "mois": <le mois corrige>}`. Ce que la DSN fabriquee dit porter, et ce que la ligne du journal de son depot emporte.
pub fn versions_portees(ctx: &Contexte, regs: &[Reg], nic: &droit::fiche::Nic) -> R<Vec<VersionPortee>> {
    let fiche = &ctx.entreprise;
    let plusieurs = !fiche.secondaires().is_empty();
    let mut out = Vec::new();
    for r in regs {
        if plusieurs && droit::bareme::etablissement_de(fiche, &r.apres.salarie)? != *nic {
            continue;
        }
        let numero = r.apres.engagement.numero.clone().ok_or_else(|| {
            erreur(Classe::MoisNonRegularisable, format!("{} : la correction de {} n'a pas de numero de contrat (S21.G00.40.009).", r.mois, documents::tableaux_export::qui_souple(&r.apres.salarie)))
        })?;
        let v = VersionPortee { salarie: r.apres.salarie.id.clone(), numero, version: r.version, mois: r.mois };
        if !out.contains(&v) {
            out.push(v);
        }
    }
    Ok(out)
}

/// LA CORRECTION D'UN CONTRAT AJOUTE APRES LA LIMITE (un contrat oublie) : rien n'a ete declare pour lui -- la DSN
/// deposee du mois ne le porte pas. Le declare est vide et le net deja declare verse nul : la DSN suivante declare le
/// contrat en entier, ses montants rattaches au mois
/// d'origine (cahier technique DSN 2026.1, §2.1.2.1 : « une correction est un evenement connu apres la date de cloture
/// de la paie. Il donne lieu a la declaration d'une correction dans la DSN suivante », et §2.2.2.5 ; fiche
/// net-entreprises 1741 : un contrat que le systeme DSN ne connait pas encore se declare en entier dans la DSN mensuelle
/// qui le porte), et le versement de la correction declare son net. Son bulletin est celui de son mois, qui part avec
/// les documents de ce mois (`routes::gestes::depart::fabriquer_documents`).
fn ajout(mois: Mois, version: VersionDeLEngagement, decidee_le: Option<Jour>, apres: Paie) -> R<Reg> {
    if apres.engagement.numero.is_none() {
        return Err(erreur(
            Classe::MoisNonRegularisable,
            format!("{} : le contrat ajoute apres la DSN de ce mois n'a pas de numero (S21.G00.40.009). Le revalider.", mois),
        ));
    }
    let declare = VersementDeclare {
        declaree: None,
        net_imposable: Montant::ZERO,
        non_imposable: Montant::ZERO,
        net_verse: Montant::ZERO,
        net_social: Montant::ZERO,
        rappels_net_social: Montant::ZERO,
        rappels_en_net: Default::default(),
        frais: Montant::ZERO,
        brut: Montant::ZERO,
        lignes: Vec::new(),
        affiliations: Vec::new(),
        taux_pas: None,
        debut_contrat: None,
    };
    Ok(Reg { mois, version, decidee_le, avant: apres.clone(), declare, net_deja_verse: Montant::ZERO, apres })
}

/// `resume_regularisations` : une ligne lisible par correction embarquee.
pub fn resume_regularisations(regs: &[Reg]) -> R<Vec<String>> {
    let mut out = Vec::new();
    for r in regs {
        let s = &r.apres.salarie;
        if s.nom.is_none() {
            return Err(socle::fichiers::manque("nom"));
        }
        // Une regularisation corrige un contrat deja declare : son numero se lit (regle 4).
        let numero = r.apres.engagement.numero.as_ref().ok_or_else(|| socle::fichiers::manque("numero"))?;
        out.push(format!(
            "{}, contrat {} ({}) : brut {} → {}, net {} → {}",
            documents::tableaux_export::qui_souple(s),
            numero,
            r.mois.libelle(socle::mois::Graphie::Accentuee),
            euros(r.declare.brut),
            euros(r.apres.brut),
            euros(r.net_deja_verse),
            euros(r.apres.net_a_payer),
        ));
    }
    Ok(out)
}

/// Les regularisations de la DSN (`dsn::Regularisation`) : la paie declaree et la paie corrigee.
pub fn pour_la_dsn(regs: &[&Reg]) -> Vec<crate::dsn::Regularisation> {
    regs.iter()
        .map(|r| crate::dsn::Regularisation {
            mois: r.mois,
            avant: r.avant.clone(),
            declare: r.declare.clone(),
            apres: r.apres.clone(),
            net_deja_verse: r.net_deja_verse,
            decidee_le: r.decidee_le,
        })
        .collect()
}


