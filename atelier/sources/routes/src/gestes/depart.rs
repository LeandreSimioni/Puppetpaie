//! CE QUI PART SE FABRIQUE A SON DEPART, depuis l'engagement valide (`engagement::etats::validees_du_mois`) :
//!
//! - la DSN du mois, quand on la depose (`fabriquer_dsn`, que la route `depot-apercu` appelle aussi, pour la montrer) : des
//!   qu'un engagement du mois est valide, sans attendre ni DPAE ni contrat ; a son depot, les bulletins du mois qui ne
//!   sont pas encore fabriques se fabriquent d'abord (`fabriquer_les_bulletins_qui_manquent`), et la DSN se fabrique
//!   depuis les paies ecrites ; la DSN n'ecrit aucune paie ; son apercu ne fabrique aucun bulletin et ne note que le
//!   fichier deja note qu'il refait (`DsnPour`). Le moteur dit si c'est un depot initial ou un annule-et-remplace ; apres la
//!   veille de l'echeance, la correction d'un mois deja declare part dans la DSN d'un mois suivant (cahier technique DSN
//!   §1.4.2 ; `produire_regularisations::regularisations_pour`), et un annule-et-remplace fait quand meme le dit ;
//! - le bulletin et le certificat Conges Spectacles, quand les documents partent au salarie (`fabriquer_documents`, la
//!   route `envoyer-documents`). Le numero du bulletin (`N/AAAA`, suite de l'annee) et le premier N CE du certificat
//!   s'ecrivent alors dans la paie de l'engagement (`DocumentsFabriques::engager`) et se relisent ensuite. Une paie partie
//!   puis refaite part sous un numero nouveau, comme un bulletin rectificatif de celui qui est parti, et l'original reste
//!   a cote ; quand la DSN du mois ne se refait plus, le rectificatif porte l'ecart avec le bulletin parti. Chaque paie a un
//!   seul bulletin et un seul paiement : la DSN ne fabrique aucun bulletin.
//!
//! L'AER ne se fabrique pas : France Travail la renvoie apres la DSN, et elle part avec les documents quand elle est la.
//! Un numero de contrat s'ecrit dans l'engagement a sa validation (`engagement::numeros`) ; tout ce qui part le lit la.

use droit::fiche::{Lue as _, Nic};
use socle::echec::Classe;
use socle::grandeurs::Montant;
use socle::fichiers::{Empreinte, EmpreinteCourte, NomDeFichier};
use socle::mode::Mode;
use socle::mois::{Graphie, Mois};
use socle::paris::{InstantOuJour, Moment};
use crate::dossier_salarie::cle_de;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use documents::conges_spectacles::{self, ContratDuCertificat};
use declarations::produire_regularisations::{self as regularisations, Reg};
use crate::etapes::Moteur;
use crate::gestes::depot_acte::Anormal;
use compagnie::pieces_ecrites::{cle_de_piece, journal_des_ecritures, noter_piece_ecrite, refuser_si_partie};
use droit::contexte::{Contexte, IdSalarie};
use engagement::numeros::{NumeroContrat, NumeroDeBulletin, NumeroDeCertificat};
use droit::natures::NumeroDOrdre;
use droit::type_declaration::TypeDeLaDeclaration;
use engagement::calcul::Paie;
use crate::mois::AvisVu;
use droit::{detail, dit};
use engagement::Avis;
use engagement::variables::VariablesDeLaCompagnie;
use socle::echec::{de_cote, erreur};
use socle::echec::Echec;
use socle::echec::R;
use documents::ecrire_documents::Reserves;
use documents::SorteDePieceProduite;

fn os(chemin: &Path, e: std::io::Error) -> Echec {
    socle::echec::du_disque(chemin, &e).reclasser(Classe::Disque)
}

/// Les fichiers des dossiers `dossiers` (un dossier absent n'en a aucun) ; un dossier qui ne se lit pas se dit.
fn fichiers_dans(dossiers: &[PathBuf]) -> R<Vec<PathBuf>> {
    let mut v = Vec::new();
    for d in dossiers {
        if !disque::fichiers::present(d)? {
            continue;
        }
        for e in std::fs::read_dir(d).map_err(|e| os(d, e))? {
            let p = e.map_err(|e| os(d, e))?.path();
            if p.is_file() {
                v.push(p);
            }
        }
    }
    Ok(v)
}


// ------------------------------------------------------------- le journal des pieces ecrites

/// LA DSN DU MOIS EST-ELLE ECRITE ? Une DSN mensuelle du mois notee au journal des ecritures, et toujours la ou le moteur
/// l'a ecrite (les sorties du mois, `documents::sorties_du_mois::SortiesDuMois`). Un fichier DSN que le moteur n'a pas
/// note (pose a la main) ne compte pas, ni aucun quand le journal ne se lit pas : la DSN est a ecrire. C'est le critere des rappels (`crate::rappels::dsn_deposable`) et de l'etape de depot (`routes::etapes`).
pub(crate) fn mois_ecrit(racine: &Path, mois: Mois) -> R<bool> {
    let prefixe = format!("{}/", mois);
    let sorties = documents::sorties_du_mois::SortiesDuMois::du_mois(racine, mois)?;
    for k in de_cote(journal_des_ecritures(racine))?.iter().flat_map(|d| d.keys()) {
        if let Some(nom) = k.strip_prefix(&prefixe).filter(|n| crate::etapes::est_une_dsn_mensuelle(n)) {
            if sorties.existe(documents::PieceDuMois::Dsn.dossier(), &NomDeFichier::lire(nom)?)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

// ------------------------------------------------------------- la DSN, a son depot

/// Ce que doit etre la prochaine DSN REELLE de ce mois : `(type, ordre, remplace)`. Normale d'ordre 1 si rien n'est
/// passe ; sinon annule-et-remplace au rang suivant.
fn forme_de_la_dsn(ctx: &Contexte, m: &mut Moteur, le_mois: Mois, nic: Option<&Nic>) -> R<(TypeDeLaDeclaration, NumeroDOrdre)> {
    let faits = m.depots_reels(le_mois, nic)?;
    let dernier = m.dernier_ordre(le_mois, &faits)?;
    // CE QUE LA PLATE-FORME A VU EN REEL ce mois civil, lu en silence dans les bilans archives
    // (`ordre_signalements::dernier_ordre_des_mensuelles`) : le rang se compte « au cours du mois courant » (cahier
    // technique DSN, p. 136), toutes declarations du SIREN confondues, d'ou qu'elles soient parties (un autre poste).
    let vues = envois::ordre_signalements::dernier_ordre_des_mensuelles(&ctx.racine, &envois::ordre_signalements::siren_de(ctx)?, Mode::Reel, ctx.aujourdhui.mois_civil(), le_mois)?;
    let dernier = match dernier {
        Some(d) => vues.ordre.into_iter().fold(d, Ord::max),
        // Une mensuelle du mois acceptee en reel que le journal ignore : la suivante la remplace.
        None if vues.du_mois_acceptee => vues.ordre.into_iter().fold(envois::ordre_signalements::PREMIER_RANG, Ord::max),
        None => return Ok((TypeDeLaDeclaration::Normale, vues.suivant()?)),
    };
    Ok((TypeDeLaDeclaration::AnnuleEtRemplace, NumeroDOrdre::suivant(Some(dernier))?))
}

/// La declaration qu'un annule-et-remplace remplace (la derniere DSN mensuelle partie du mois, `dsn_parties`)
/// portait-elle un versement du prelevement a la source (S21.G00.20.002 = DGFIP_PAS) ? `None` : aucune n'est partie.
fn remplacee_versait_pas_de(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, m: &mut Moteur, mois: Mois, nic: Option<&Nic>) -> R<Option<bool>> {
    Ok(dsn_parties(ctx, compagnie, m, mois, nic)?.last().map(verse_a_la_dgfip))
}

/// La DSN porte-t-elle un versement du prelevement a la source ?
fn verse_a_la_dgfip(f: &declarations::dsn::Fabriquee) -> bool {
    f.ordres.iter().any(|o| o.reference.as_deref() == Some(declarations::dsn::DGFIP_PAS))
}

// ------------------------------------------------------------- ce qu'une DSN porte

/// La forme d'une DSN mensuelle : son en-tete, l'etablissement qu'elle declare, et le jour de sa constitution.
struct Forme {
    type_dsn: TypeDeLaDeclaration,
    ordre: NumeroDOrdre,
    /// Le NIC de l'etablissement ; `None` : la compagnie n'en a qu'un.
    etablissement: Option<Nic>,
    constitution: socle::date::Jour,
    remplacee_versait_pas: Option<bool>,
}

impl Forme {
    fn options(&self) -> declarations::dsn::Options {
        declarations::dsn::Options {
            date_constitution: Some(self.constitution),
            mode: Mode::Reel,
            type_declaration: self.type_dsn,
            ordre: self.ordre,
            etablissement: self.etablissement.clone(),
            remplacee_versait_pas: self.remplacee_versait_pas,
            ..declarations::dsn::Options::normale()
        }
    }
}
/// LA DSN DE `mois` TELLE QU'ELLE PARTIRAIT, sous la forme `forme` : depuis les paies ecrites des engagements valides du
/// mois de son etablissement, avec ce que `fabriquer_dsn` lui donne (les corrections a porter, les arrets du mois).
fn fabriquer_du_present(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, lu: &Lu, mois: Mois, forme: &Forme) -> R<declarations::dsn::Fabriquee> {
    lu.present(ctx, mois, forme)?.fabriquer(ctx, compagnie, mois, &forme.options())
}

/// CE QUE LA DSN DE `mois` LIT, tous etablissements confondus : ce qui est parti, les paies ecrites des engagements
/// valides du mois, les corrections d'autres mois a porter, les arrets du mois. Une fabrication le lit une fois (ses
/// avis, la DSN de chaque etablissement, le fichier deja ecrit qu'elle compare) : rien ne s'ecrit entre deux lectures.
struct Lu {
    departs: engagement::departs::Departs,
    paies: Vec<Paie>,
    regs: Vec<Reg>,
    /// Les corrections que cette DSN ne porte pas, chacune sa phrase.
    de_cote: Vec<String>,
    arrets: Vec<declarations::dsn::Arret>,
}

impl Lu {
    fn du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois) -> R<Lu> {
        let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
        let (_data, mut paies) = documents::ecrire_documents::paies_aux_numeros_declares(ctx, compagnie, mois, engagement::etats::DeQui::TousEnsemble, &departs)?;
        // Les versements de rappels des contrats finis se declarent avec le mois qui les verse (BOI-IR-PAS-30-10-50, § 1).
        paies.extend(engagement::etats::versements_valides_du_mois(ctx, compagnie, mois)?);
        let regularisations::CorrectionsDeLaDsn { portees: regs, de_cote } = regularisations::regularisations_pour(ctx, compagnie, mois, &departs)?;
        let arrets = crate::gestes::marques_depot::arrets_pour(ctx, mois, &departs)?;
        Ok(Lu { departs, paies, regs, de_cote, arrets })
    }

    /// Ce que la DSN de l'etablissement de `forme` en declare.
    fn present(&self, ctx: &Contexte, mois: Mois, forme: &Forme) -> R<Present> {
        let fiche = ctx.entreprise_du_mois(mois);
        let du_nic = |sal: &droit::fiche::SalarieDuContrat| de_l_etablissement(&fiche, forme.etablissement.as_ref(), sal);
        let mut paies: Vec<Paie> = Vec::new();
        for p in &self.paies {
            if du_nic(&p.salarie)? {
                paies.push(p.clone());
            }
        }
        let mut regs_e: Vec<&Reg> = Vec::new();
        for r in &self.regs {
            if du_nic(&r.apres.salarie)? {
                regs_e.push(r);
            }
        }
        let regs_dsn = regularisations::pour_la_dsn(&regs_e);
        let mut arrets: Vec<declarations::dsn::Arret> = Vec::new();
        for a in &self.arrets {
            let sal = engagement::imprevus::fiche_du_salarie(ctx, &a.saisi)?;
            if du_nic(&sal)? {
                arrets.push(declarations::dsn::Arret { saisi: a.saisi.clone() });
            }
        }
        Ok(Present { paies, regs: regs_dsn, arrets, departs: self.departs.clone() })
    }
}

/// Le salarie est-il de l'etablissement `nic` (celui de sa fiche) ? Sans etablissement nomme, la DSN les declare tous.
pub(crate) fn de_l_etablissement(fiche: &droit::fiche::ChampsEntreprise, nic: Option<&Nic>, sal: &droit::fiche::SalarieDuContrat) -> R<bool> {
    let du = |n: &Nic| -> R<bool> { Ok(droit::bareme::etablissement_de(fiche, sal)? == *n) };
    Ok(nic.map(du).transpose()?.is_none_or(|oui| oui))
}

/// CE QU'UNE DSN DE `mois` DECLARERAIT AUJOURD'HUI pour l'etablissement de `forme` : les paies ecrites de ses engagements
/// valides, les corrections d'autres mois a porter, les arrets du mois.
struct Present {
    paies: Vec<Paie>,
    regs: Vec<declarations::dsn::Regularisation>,
    arrets: Vec<declarations::dsn::Arret>,
    departs: engagement::departs::Departs,
}

impl Present {
    /// Ni paie ni correction : rien a declarer (un mois tenu avant ce logiciel, un mois sans engagement).
    fn vide(&self) -> bool {
        self.paies.is_empty() && self.regs.is_empty()
    }

    /// LA DSN FABRIQUEE (`dsn::fabriquer`), la seule porte des gestes vers elle : un refus garde sa classe (un manque de
    /// la compagnie reste un manque, une valeur illisible une panne : `Echec::dit_un_manque`), et son refus ordinaire,
    /// sans classe (une adhesion qui manque, `dsn::affiliations` ; une dispense contredite par le bulletin), reste un
    /// refus d'usage (`compagnie::incidents::nature_de`).
    fn fabriquer(&self, ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, options: &declarations::dsn::Options) -> R<declarations::dsn::Fabriquee> {
        declarations::dsn::fabriquer(ctx, compagnie, &self.paies, mois, &self.regs, &self.arrets, options, &self.departs)
    }
}

/// LA DSN QUE PORTE LE FICHIER `chemin` (mois principal `mois`, etablissement `nic` ; le principal sans lui), fabriquee
/// de nouveau depuis les paies des engagements qu'elle couvre (`fabriquer_du_present`), sous la forme que son en-tete
/// dit, au jour ou elle a ete constituee. `None` : le fichier ne dit plus ce que disent les paies, il se refait.
pub(crate) fn refabriquer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, chemin: &Path, mois: socle::mois::Mois, nic: Option<&Nic>) -> R<Option<declarations::dsn::Fabriquee>> {
    refabriquer_sur(ctx, compagnie, None, chemin, mois, nic)
}

/// `refabriquer`, sur ce que la fabrication en cours a deja lu (`lu`), ou sur ce qui se lit maintenant.
fn refabriquer_sur(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, lu: Option<&Lu>, chemin: &Path, mois: Mois, nic: Option<&Nic>) -> R<Option<declarations::dsn::Fabriquee>> {
    // Un fichier qui n'est pas la (encore jamais ecrit) se fait ; un fichier qui ne se lit pas se refuse.
    let octets = match disque::fichiers::octets(chemin) {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(os(chemin, e)),
    };
    // Sa constitution, son type et son ordre : ce que sa fabrication a note (`pieces_ecrites::trace_de_la_dsn`). Une DSN
    // dont l'en-tete ne les dit pas n'est pas celle du moteur : elle se refait.
    let Some(trace) = compagnie::pieces_ecrites::trace_de_la_dsn(&ctx.racine, chemin)? else {
        return Ok(None);
    };
    let (constitution, type_dsn, ordre) = (trace.constitution, trace.type_declaration, trace.ordre);
    let plusieurs = !ctx.entreprise_du_mois(mois).secondaires().is_empty();
    let nic = match nic {
        Some(n) => n.clone(),
        None => ctx.entreprise.nic.exigee(&ctx.entreprise, droit::fiche::CaseEntreprise::Siret)?.clone(),
    };
    let remplacee_versait_pas = if type_dsn.remplace() {
        let mut m = Moteur::nouveau(ctx, compagnie);
        remplacee_versait_pas_de(ctx, compagnie, &mut m, mois, plusieurs.then_some(&nic))?
    } else {
        None
    };
    let forme = Forme { type_dsn, ordre, etablissement: plusieurs.then_some(nic), constitution, remplacee_versait_pas };
    let f = match lu {
        Some(lu) => fabriquer_du_present(ctx, compagnie, lu, mois, &forme)?,
        None => fabriquer_du_present(ctx, compagnie, &Lu::du_mois(ctx, compagnie, mois)?, mois, &forme)?,
    };
    Ok((declarations::dsn::en_latin1(&f.texte).map_err(|e| e.reclasser(Classe::Illisible))? == octets).then_some(f))
}

/// L'engagement du salarie `cle` au contrat `numero` qu'une piece partie en `mois` nomme, actif ou non, ou qu'il soit
/// ecrit maintenant (`engagement::stock::Stock::du_contrat`).
fn engagement_de(ctx: &Contexte, mois: Mois, cle: &IdSalarie, numero: &NumeroContrat) -> R<engagement::stock::Objet> {
    engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?
        .du_contrat(cle, numero)?
        .ok_or_else(|| erreur(Classe::Illisible, socle::mots!("{} : aucun engagement {} ne porte le contrat {} qu'une DSN partie a déclaré.", cle, socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee)), numero)))
}

/// La paie de `mois` que la version `version` de l'engagement `o` (salarie `cle`, contrat `numero`) a ecrite
/// (`engagement::etats::paie_de_la_version_n`).
fn paie_de_la_version(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &engagement::stock::Objet, cle: &IdSalarie, numero: &NumeroContrat, mois: Mois, version: engagement::stock::VersionDeLEngagement,
) -> R<Paie> {
    engagement::etats::paie_de_la_version_n(ctx, compagnie, o, version, mois)?
        .ok_or_else(|| erreur(Classe::Illisible, socle::mots!("{} : la version {} du contrat {} n'a pas de paie {}.", cle, version, numero, socle::texte::de(&mois.libelle(Graphie::Accentuee)))))
}

/// Le jour ou la version `n` de l'engagement `o` a ete validee (`le` de la presente, `valide_le` d'une passee) ; `None`
/// si l'engagement ne le dit pas. Un jour qui ne se lit pas se refuse.
fn valide_le(o: &engagement::stock::Objet, n: engagement::stock::VersionDeLEngagement) -> R<Option<socle::date::Jour>> {
    use engagement::stock::Version;
    let Some(le) = o.brut.valide.iter().map(Version::Presente).chain(o.brut.versions.iter().map(Version::Passee)).find(|v| v.numero() == Some(n)).and_then(|v| v.valide_le()) else {
        return Ok(None);
    };
    Ok(Some(le.jour_de_paris()))
}

/// LA DSN MENSUELLE PARTIE que dit la ligne `lignes[rang]` du journal, fabriquee de nouveau par la fonction qui l'a
/// fabriquee (`dsn::fabriquer`) depuis les versions qu'elle a emportees (`versions` de sa ligne) : les paies de son mois,
/// et les corrections des mois passes qu'elle portait -- leur paie d'apres, la version emportee ; ce qu'elles annulaient,
/// le dernier etat declare par ce qui etait parti avant elle (`versement_declare::dernier_declare` sur les lignes qui la
/// precedent) ; les arrets du mois de son etablissement, qu'elle reporte. `remplacee_versait_pas` : sur un
/// annule-et-remplace, si la DSN remplacee versait a la DGFiP.
fn dsn_partie(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, m: &mut Moteur, lignes: &[envois::journal::Ligne], rang: usize, remplacee_versait_pas: Option<bool>,
) -> R<declarations::dsn::Fabriquee> {
    let l = &lignes[rang];
    let e = l.dsn().ok_or_else(|| erreur(Classe::Illisible, "journal : la DSN partie n'est pas une DSN".to_string()))?;
    let le_mois = e.mois.ok_or_else(|| erreur(Classe::Illisible, "journal : une DSN partie sans son mois".to_string()))?;
    let mois = le_mois.to_string();
    let type_dsn = e.detail.type_declaration.ok_or_else(|| erreur(Classe::Illisible, "journal : une DSN partie sans son type".to_string()))?;
    let plusieurs = !ctx.entreprise_du_mois(le_mois).secondaires().is_empty();
    let nic = match l.etablissement() {
        Some(n) => n.clone(),
        None => ctx.entreprise.nic.exigee(&ctx.entreprise, droit::fiche::CaseEntreprise::Siret)?.clone(),
    };
    // Constituee le jour ou son fichier a ete ecrit (le journal des ecritures), sinon le jour de son depot.
    let fichier = l.fichier().ok_or_else(|| erreur(Classe::Illisible, "journal : une DSN partie sans son fichier".to_string()))?;
    let ecrite = journal_des_ecritures(&ctx.racine)?.remove(&format!("{}/{}", mois, fichier)).map(|n| n.quand);
    let constitution = match ecrite {
        Some(q) => q.jour_de_paris(),
        None => l.quand().jour(),
    };
    let forme = Forme { type_dsn, ordre: m.ordre_de_la_ligne(le_mois, l)?, etablissement: plusieurs.then_some(nic), constitution, remplacee_versait_pas };
    let avant = envois::journal::departs_des_lignes(&lignes[..rang]);
    let ctx_m = ctx.du_mois(le_mois)?;
    let mut paies: Vec<Paie> = Vec::new();
    let mut regs: Vec<declarations::dsn::Regularisation> = Vec::new();
    for v in l.versions().into_iter().flatten() {
        let (cle, numero, version) = (v.salarie.clone(), v.numero.clone(), v.version);
        let Some(c) = v.mois.filter(|&c| c != le_mois) else {
            let o = engagement_de(ctx, le_mois, &cle, &numero)?;
            paies.push(paie_de_la_version(&ctx_m, compagnie, &o, &cle, &numero, le_mois, version)?);
            continue;
        };
        let ctx_c = ctx.du_mois(c)?;
        let o = engagement_de(ctx, c, &cle, &numero)?;
        let dernier = declarations::versement_declare::dernier_declare(&ctx_c, compagnie, &o, &avant, c, le_mois)?;
        // La version d'un non actif : la correction annulait ce qui avait ete declare (`Paie::annulee`), le jour ou il
        // a cesse d'etre actif. Sinon, le jour ou la version qu'elle emporte a ete validee.
        let (apres, decidee_le) = match (engagement::etats::NonActif::de(o.clone()).filter(|n| n.version() == version), &dernier) {
            (Some(n), Some(d)) => (d.avant.annulee(), Some(n.le().jour_de_paris())),
            _ => (paie_de_la_version(&ctx_c, compagnie, &o, &cle, &numero, c, version)?, valide_le(&o, version)?),
        };
        regs.push(match dernier {
            Some(d) => declarations::dsn::Regularisation {
                mois: c,
                avant: d.avant,
                declare: d.versement,
                apres,
                net_deja_verse: d.net_deja_verse,
                decidee_le,
            },
            // Un contrat ajoute apres la limite : rien n'etait declare ni verse pour lui.
            None => declarations::dsn::Regularisation {
                mois: c,
                avant: apres.clone(),
                declare: declarations::versement_declare::VersementDeclare {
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
                },
                apres,
                net_deja_verse: Montant::ZERO,
                decidee_le,
            },
        });
    }
    let mut arrets: Vec<declarations::dsn::Arret> = Vec::new();
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    for a in crate::gestes::marques_depot::arrets_pour(ctx, le_mois, &departs)? {
        if let Some(n) = &forme.etablissement {
            let sal = engagement::imprevus::fiche_du_salarie(ctx, &a.saisi)?;
            if droit::bareme::etablissement_de(&ctx.entreprise, &sal)? != *n {
                continue;
            }
        }
        arrets.push(a);
    }
    Present { paies, regs, arrets, departs }.fabriquer(ctx, compagnie, le_mois, &forme.options())
}

/// LES DSN MENSUELLES PARTIES de `mois` pour l'etablissement `nic` (`Null` : le principal), reelles et acceptees, dans
/// l'ordre de leur rang, chacune fabriquee de nouveau telle qu'elle est partie (`dsn_partie`) ; un annule-et-remplace
/// sait ainsi si celle qu'il remplacait versait a la DGFiP.
fn dsn_parties(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, m: &mut Moteur, mois: Mois, nic: Option<&Nic>) -> R<Vec<declarations::dsn::Fabriquee>> {
    let lignes = m.lignes()?;
    let mut faits: Vec<(NumeroDOrdre, usize)> = Vec::new();
    for l in m.depots_reels(mois, nic)? {
        let Some(rang) = lignes.iter().position(|x| *x == l) else { continue };
        faits.push((m.ordre_de_la_ligne(mois, &l)?, rang));
    }
    faits.sort();
    let mut out: Vec<declarations::dsn::Fabriquee> = Vec::new();
    for (_, rang) in faits {
        let versait = out.last().map(verse_a_la_dgfip);
        out.push(dsn_partie(ctx, compagnie, m, &lignes, rang, versait)?);
    }
    Ok(out)
}

/// CE QU'UNE DSN DE `mois` FAIT VERSER, pour l'etablissement `nic` (le principal sans lui) : la derniere DSN mensuelle
/// partie du mois, telle qu'elle est partie (ses paies et les corrections d'autres mois qu'elle portait, `dsn_parties`) ;
/// si aucune n'est partie, celle qui partirait aujourd'hui (`fabriquer_du_present`). Rend aussi si elle est partie.
/// `None` : rien n'est parti et rien n'est a declarer pour cet etablissement (ni paie validee, ni correction).
/// Elle est la piece d'un etat des organismes (`declarations::etats_organismes::DsnDuMois`) : celle qui partirait se
/// calcule, et son refus reste sur ce mois de l'etat.
pub(crate) fn dsn_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, nic: Option<&Nic>) -> R<Option<(declarations::dsn::Fabriquee, bool)>> {
    let mut m = Moteur::nouveau(ctx, compagnie);
    let plusieurs = !ctx.entreprise_du_mois(mois).secondaires().is_empty();
    let nic = match nic {
        Some(n) => n.clone(),
        None => ctx.entreprise.nic.exigee(&ctx.entreprise, droit::fiche::CaseEntreprise::Siret)?.clone(),
    };
    if let Some(f) = dsn_parties(ctx, compagnie, &mut m, mois, plusieurs.then_some(&nic))?.pop() {
        return Ok(Some((f, true)));
    }
    let forme = Forme { type_dsn: TypeDeLaDeclaration::Normale, ordre: NumeroDOrdre::PREMIER, etablissement: plusieurs.then_some(nic), constitution: ctx.aujourdhui, remplacee_versait_pas: None };
    let present = Lu::du_mois(ctx, compagnie, mois)?.present(ctx, mois, &forme)?;
    if present.vide() {
        return Ok(None);
    }
    Ok(Some((present.fabriquer(ctx, compagnie, mois, &forme.options())?, false)))
}

/// La DSN du mois, telle que le depot la prend.
pub(crate) struct DsnFabriquee {
    /// Une DSN par etablissement, le principal d'abord, avec ce qu'elle seule declare des imprevus (`imprevus_declares`).
    pub(crate) fichiers: Vec<(PathBuf, CeQuiSeDit)>,
    /// Ce qui vaut pour le mois, tous etablissements confondus.
    pub(crate) du_mois: CeQuiSeDit,
}

/// CE QUE LA FABRIQUE D'UNE DSN DIT AVANT SON DEPOT : ce qui est a regarder, et ce qui informe. Une regle s'y dit par son
/// avis (`Avis`, avec son texte) ; un constat dit un fichier de la compagnie (une paie mise de cote, une fiche archivee).
#[derive(Debug, Default)]
pub(crate) struct CeQuiSeDit {
    a_regarder: Vec<AvisVu>,
    informations: Vec<AvisVu>,
}

impl CeQuiSeDit {
    fn avis(&mut self, a: &Avis) {
        self.poser(a, AvisVu::de(a));
    }

    /// L'avis de la paie de `qui`, parmi ceux des autres.
    fn avis_de(&mut self, qui: &str, a: &Avis) {
        self.poser(a, AvisVu::de_qui(qui, a));
    }

    fn poser(&mut self, a: &Avis, vu: AvisVu) {
        match a.est_une_info() {
            true => self.informations.push(vu),
            false => self.a_regarder.push(vu),
        }
    }

    fn constat(&mut self, phrase: String) {
        self.a_regarder.push(AvisVu::constat(phrase));
    }
}

impl DsnFabriquee {
    /// Ce que la fabrique dit avant le depot de la DSN d'un etablissement (`siens`, ce qu'elle seule declare) : les
    /// avertissements, et les informations, chacun avec son lien.
    pub(crate) fn avis(&self, siens: &CeQuiSeDit) -> (Vec<AvisVu>, Vec<AvisVu>) {
        (
            self.du_mois.a_regarder.iter().chain(&siens.a_regarder).cloned().collect(),
            self.du_mois.informations.iter().chain(&siens.informations).cloned().collect(),
        )
    }
}

/// CE QUE LA DSN DE L'ETABLISSEMENT `nic` DECLARE DES IMPREVUS, pour son avis : les arrets de travail qu'elle reporte
/// (`Arret::a_reporter`, signales ou non), et les suspensions (bloc 65) qu'elle declare ; ceux de ses salaries seuls
/// (`de_l_etablissement`), comme la DSN qu'elle fabrique.
fn imprevus_declares(
    ctx: &Contexte,
    nomenclature: &droit::arrets::Bloc60,
    arrets: &[declarations::dsn::Arret],
    suspensions: &[engagement::imprevus::SuspensionSaisie],
    fiche: &droit::fiche::ChampsEntreprise,
    nic: Option<&Nic>,
) -> R<CeQuiSeDit> {
    let textes = droit::avis::textes()?;
    let mut avis = CeQuiSeDit::default();
    let mut non_signales = 0;
    for a in arrets {
        let a = &a.saisi;
        if !de_l_etablissement(fiche, nic, &engagement::imprevus::fiche_du_salarie(ctx, a)?)? {
            continue;
        }
        let motif_libelle = crate::imprevus::libelle_motif(nomenclature, a)?;
        let reprise = a.reprise;
        let fin = match reprise {
            Some(r) => r,
            None => a.fin_previsionnelle,
        };
        avis.avis(&Avis::info(
            dit!(
                "Arrêt de travail déclaré : {}, {}, du {} au {}{}.",
                ctx.nomme(&a.salarie),
                motif_libelle,
                engagement::imprevus::dernier_jour_declare(a).map_err(|e| e.reclasser(Classe::Illisible))?.jj_mm_aaaa(),
                fin.jj_mm_aaaa(),
                if reprise.is_some() { " (reprise)" } else { " (fin prévisionnelle)" }
            ),
            &textes.arret_de_travail,
        ));
        // Un signalement (04 ou 05) en est-il parti ? Ce qui ne s'en lit pas refuse la DSN, qui le reporte.
        let envois = crate::obligations::ce_qui_est_parti(ctx, &engagement::imprevus::Imprevu::Arret(a.clone()))??;
        if crate::obligations::signalement_du(a.motif)? && !envois.iter().any(|e| declarations::signalement::NatureSignalement::de(e.nature_declaration).is_some()) {
            non_signales += 1;
        }
    }
    for s in suspensions {
        if !de_l_etablissement(fiche, nic, &engagement::imprevus::fiche_du_salarie(ctx, s)?)? {
            continue;
        }
        avis.avis(&Avis::info(dit!("Suspension déclarée : {}, motif {}, du {} au {}.", ctx.nomme(&s.salarie), s.motif, s.debut.jj_mm_aaaa(), s.fin.jj_mm_aaaa()), &textes.suspension_du_contrat));
    }
    if non_signales > 0 {
        avis.avis(
            &Avis::avertir(
                dit!("{} : la DSN ne remplace pas le signalement.", socle::ecran::compte(non_signales, "arrêt jamais signalé", "arrêts jamais signalés")),
                &textes.delai_d_un_signalement,
            )
            .en_detail(detail!("Arrêts de travail › Signaler.")),
        );
    }
    Ok(avis)
}

/// CE QUE LA DSN DE `mois` DIT QUAND ELLE PART HORS DE SA FENETRE : « le dépôt initial de la DSN "normale" peut être émis
/// jusqu'à 1 mois à l'avance et 3 mois en retard » (cahier technique DSN 2026.1, § 1.4.2,
/// `atelier/reference/norme-dsn/texte/chapitre-1-la-norme.txt` ; `Echeance::fenetre`). Avant, le jour ou elle commence a se
/// deposer ; apres, jusqu'a quand elle se deposait. `None` : elle est dans sa fenetre.
fn hors_de_sa_fenetre(ctx: &Contexte, mois: Mois) -> R<Option<Avis>> {
    use declarations::echeance_dsn::FenetreDeDepot;
    let echeance = declarations::echeance_dsn::de_la_compagnie(ctx, mois)?;
    let du_mois = socle::texte::de(&mois.libelle(Graphie::Accentuee));
    let regles = droit::regles::regles()?;
    let depot = &regles.depot_de_la_dsn;
    let phrase = match echeance.fenetre(&ctx.aujourdhui)? {
        FenetreDeDepot::Ouverte | FenetreDeDepot::EnRetard => return Ok(None),
        FenetreDeDepot::PasEncore => dit!("La DSN {} se dépose à partir du {} : au plus {} à l'avance.", du_mois, echeance.premier_depot()?.jj_mm_aaaa(), depot.avance),
        FenetreDeDepot::Fermee => dit!("La DSN {} se déposait jusqu'au {} : au plus {} en retard.", du_mois, echeance.dernier_depot()?.jj_mm_aaaa(), depot.retard),
    };
    Ok(Some(Avis::avertir(phrase, &depot.source)))
}

/// CE QUE LA DSN DU MOIS `mois` A D'ANORMAL, QUEL QU'EN SOIT LE FICHIER : hors de sa fenetre, l'exercice clos, des paies de
/// l'ancien logiciel, personne a declarer. Sa boite le dit avant l'envoi (`fabriquer_dsn`), son depot reel le demande
/// (`depot_acte::demander_si_anormal`), et l'horloge des fictives s'y arrete.
pub(crate) fn avis_du_depot(ctx: &Contexte, mois: Mois) -> R<Vec<(Anormal, Avis)>> {
    let textes = droit::avis::textes()?;
    let du_mois = socle::texte::de(&mois.libelle(Graphie::Accentuee));
    let mut avis: Vec<_> = hors_de_sa_fenetre(ctx, mois)?.into_iter().map(|a| (Anormal::HorsDeSaFenetre, a)).collect();
    if let Some(clos) = crate::rappels::exercice_clos(ctx, mois.annee())? {
        avis.push((
            Anormal::ExerciceClos,
            Avis::avertir(
                dit!("L'exercice {} est clôturé depuis le {} : ce qui change maintenant manque à son export comptable.", mois.annee(), clos.le.jour_de_paris().jj_mm_aaaa()),
                &textes.cloture_d_un_exercice,
            )
            .en_detail(detail!("Pour le corriger : « Rouvrir l'exercice », sous les engagements du mois.")),
        ));
    }
    if engagement::importe::un_verse_en(&ctx.lu, mois)? {
        avis.push((
            Anormal::AncienLogiciel,
            Avis::avertir(
                dit!("Des paies {} viennent de votre ancien logiciel, et cette DSN ne les déclare pas. Si la sienne est partie, importez-la.", du_mois),
                &textes.une_dsn_par_mois,
            ),
        ));
    }
    let valides = engagement::etats::valides_du_mois(ctx, mois)?;
    if !valides.is_empty() && !valides.contains(&true) {
        avis.push((
            Anormal::Personne,
            Avis::avertir(dit!("Aucun engagement {} n'est validé : cette DSN ne déclare personne.", du_mois), &textes.dsn_sans_salarie)
                .en_detail(detail!("Pour les déclarer : « Valider l'engagement », puis la DSN se refait.")),
        ));
    }
    Ok(avis)
}

/// LA DSN DU MOIS, A SON DEPOT : une par etablissement, depuis les paies ecrites des engagements valides du mois, avec
/// les corrections des mois deja declares qu'elle porte, les arrets qu'elle reporte, les suspensions, l'OETH d'avril et
/// la CSA de mars. Un mois deja declare repart en annule-et-remplace, sous un nom a lui (`_AR<ordre>`) : le fichier
/// depose reste tel qu'il est parti. Un fichier deja ecrit qui dit exactement la meme chose est repris tel quel : le test
/// qu'il a passe vaut pour lui.
///
/// A SON DEPOT, LES BULLETINS DU MOIS SE FABRIQUENT D'ABORD (`fabriquer_les_bulletins_qui_manquent`), et la DSN se
/// fabrique depuis les paies qu'ils ont ecrites : elle n'ecrit elle-meme aucune paie. Son apercu ne fabrique aucun
/// bulletin : il montre la DSN depuis les paies du mois telles qu'elles se lisent, et ne note au journal des pieces que
/// le fichier deja note qu'il refait.
///
/// CE QUI EST ANORMAL SE DIT ET NE L'EMPECHE PAS (`avertissements`) : un exercice clos, un depot trop tot ou trop tard, un
/// mois dont aucun engagement n'est valide, un annule-et-remplace hors delai. Refus avant la fabrication des bulletins, qui
/// n'ecrivent rien : un mois de l'ancien logiciel, dont les paies ne se calculent pas ici
/// (`import::mois::refuser_la_dsn_de_l_ancien_logiciel`) ; un fichier de la DSN deja parti, qui se reecrirait. Les refus
/// d'apres (ce que les bulletins exigent, les controles qui lisent le fichier) se jouent dans la marche : les paies et les
/// engagements qu'elle a ecrits restent dans son brouillon, qui ne se pose pas.
pub(crate) fn fabriquer_dsn(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, le_mois: Mois, qui: &str, pour: DsnPour) -> R<DsnFabriquee> {
    let mois = le_mois;
    import::mois::refuser_la_dsn_de_l_ancien_logiciel(ctx, mois)?;
    let textes = droit::avis::textes()?;
    let mut du_mois = CeQuiSeDit::default();
    for (_, a) in avis_du_depot(ctx, mois)? {
        du_mois.avis(&a);
    }
    if let engagement::taxe_apprentissage::TaxeDuMois::PasEtablie(a) = engagement::taxe_apprentissage::MoisExoneresDeTaxe::nouveau(ctx).taxe(mois)? {
        du_mois.avis(&a);
    }
    // Un envoi que le journal ne dit plus est peut-etre celui de cette DSN.
    if let Some(abime) = envois::journal::lu(&ctx.racine)?.abime_dit() {
        du_mois.constat(abime);
    }

    // RIEN NE PART D'UN ENGAGEMENT EN SAISIE : la DSN declare les engagements valides du mois (aucun : `avis_du_depot`).
    let valides = engagement::etats::valides_du_mois(ctx, le_mois)?;
    let en_saisie = valides.iter().filter(|v| !**v).count();
    if en_saisie > 0 && en_saisie < valides.len() {
        du_mois.avis(&Avis::avertir(
            dit!(
                "{} {} encore en saisie, hors de cette DSN. Une fois tout validé, elle se refait.",
                socle::ecran::compte(en_saisie, "engagement", "engagements"),
                socle::texte::de(&mois.libelle(Graphie::Accentuee))
            ),
            &textes.dsn_a_l_image_de_la_paie,
        ));
    }
    let fiche = ctx.entreprise_du_mois(mois);
    let principal = fiche.nic_principal();
    let plusieurs = !fiche.secondaires().is_empty();
    let mut m = Moteur::nouveau(ctx, compagnie);
    // CE QUI EST PARTI NE SE REECRIT PAS (`refuser_si_partie`), et cela se lit avant d'ecrire quoi que ce soit (les
    // bulletins, leurs numeros, la DSN) ; une DSN de plus part sous un autre nom, a son ordre (`forme_de_la_dsn`). Un etablissement par NIC quand la compagnie en a plusieurs ; sinon le principal, sans NIC ;
    // celle du principal garde son nom de toujours, les autres portent leur NIC, et un annule-et-remplace son ordre.
    let nics: Vec<Option<Nic>> = if plusieurs { fiche.nics()?.into_iter().map(Some).collect() } else { vec![None] };
    let etiq = le_mois.etiquette();
    let sorties_du_mois = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, le_mois)?;
    let mut formes: Vec<(Option<Nic>, TypeDeLaDeclaration, NumeroDOrdre, String)> = Vec::new();
    for nic in &nics {
        let (type_dsn, ordre) = forme_de_la_dsn(ctx, &mut m, le_mois, nic.as_ref())?;
        let nom = match nic {
            Some(x) if Some(x) != principal => format!("{}{}_{}.dsn", SorteDePieceProduite::Dsn.prefixe(), etiq, x),
            _ => format!("{}{}.dsn", SorteDePieceProduite::Dsn.prefixe(), etiq),
        };
        let nom = if type_dsn.remplace() { format!("{}_AR{}.dsn", &nom[..nom.len() - ".dsn".len()], ordre) } else { nom };
        if let Some(f) = sorties_du_mois.fichier(documents::PieceDuMois::Dsn.dossier(), &NomDeFichier::lire(&nom)?)? {
            refuser_si_partie(&ctx.racine, &f)?;
        }
        formes.push((nic.clone(), type_dsn, ordre, nom));
    }
    // LE REEL PART AVEC LE FICHIER QUE SON TEST A DIT CONFORME (Leandre, 12/12/2026 : « si on enchaine DSN de test et DSN
    // reel, ca sert a rien de refabriquer le fichier ») : chaque DSN du mois est la, sous le nom, le type et l'ordre
    // qu'elle aurait aujourd'hui, et son contenu a un test conforme. Sa note dit qu'elle declare la paie d'aujourd'hui
    // (`paie_changee_depuis_l_ecriture`) ; sinon elle se fabrique comme a son depot : le contenu tranche, et le fichier qui
    // dit la meme chose se reprend, son test avec lui.
    if pour == DsnPour::DepotReel {
        if let Some(fichiers) = testees(ctx, &m, le_mois, &sorties_du_mois, &formes)? {
            return Ok(DsnFabriquee { fichiers: fichiers.into_iter().map(|f| (f, CeQuiSeDit::default())).collect(), du_mois: CeQuiSeDit::default() });
        }
    }
    // LES BULLETINS AVANT LA DSN, a son depot : ils ecrivent la paie du mois, dans le brouillon du geste, pose une fois la
    // DSN ecrite.
    let (brouillon, des_bulletins) = match pour {
        DsnPour::Depot | DsnPour::DepotReel => {
            let b = engagement::stock::Brouillon::au_besoin(&ctx.racine);
            (b, fabriquer_les_bulletins_qui_manquent(ctx, compagnie, mois, qui)?)
        }
        DsnPour::Apercu => (None, Vec::new()),
    };
    let _verrou = documents::ecrire_documents::prendre_le_verrou(ctx, qui)?;
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let lu = Lu::du_mois(ctx, compagnie, mois)?;
    let paies = &lu.paies;
    lu.de_cote.iter().for_each(|phrase| du_mois.constat(phrase.clone()));
    sans_taux_recu(ctx, paies.iter())?.iter().for_each(|a| du_mois.avis(a));
    crate::mois::archives_employees(paies)?.into_iter().for_each(|phrase| du_mois.constat(phrase));
    for p in paies {
        let qui = crate::nom_a_l_ecran(&p.salarie, &p.salarie.id);
        p.avertissements.iter().for_each(|a| du_mois.avis_de(&qui, a));
    }
    communes_sans_versement_mobilite(ctx, paies)?.iter().for_each(|a| du_mois.avis(a));
    let reportees = crate::metier::imprevus::magasin(declarations::dsn::suspensions_reportees(ctx, le_mois, &departs))?;
    for p in paies {
        let qui = crate::nom_a_l_ecran(&p.salarie, &p.salarie.id);
        if p.sans_paie() {
            let contrat = engagement::numeros::numero_dit(p.engagement.numero.as_ref(), "contrat ", "", "un contrat sans numéro");
            du_mois.avis_de(
                &qui,
                &Avis::info(dit!("{} en cours, aucun cachet en {} : la DSN le déclare avec un versement à zéro.", contrat, mois.libelle(Graphie::Accentuee)), &textes.contrat_sans_versement),
            );
        }
        declarations::dsn::suspensions_non_declarees(p, le_mois, &reportees)?.iter().for_each(|a| du_mois.avis_de(&qui, a));
        // Le dernier mois d'un contrat paye au mois : la fin du contrat se signale apres cette DSN, un geste a faire.
        if let Some(a_faire) = p.engagement.fin_de_contrat_a_faire()? {
            du_mois.avis_de(&qui, &a_faire);
        }
    }

    // Elle s'ecrit dans les sorties du mois, par leur porte (l'archive de l'exercice, quand l'annee est close).
    let fabriquee = sorties_du_mois.ecrire(|sorties| {
    let sortie = documents::PieceDuMois::Dsn.dossier().sous(sorties);

    // LES CORRECTIONS DES MOIS DEJA DECLARES : la DSN de ce mois les porte, datees de leur mois d'origine.
    let regs = &lu.regs;
    // La DSN DECLARE, ELLE NE FABRIQUE AUCUN BULLETIN : le bulletin d'une paie corrigee part avec les documents de son
    // mois (`fabriquer_documents` : le rectificatif d'un bulletin parti, ou le bulletin d'une paie qui n'est jamais
    // partie). Une correction a zero (la paie d'apres est `sans_paie`) n'a pas de bulletin : le net deja verse se retient.
    for (r, ligne) in regs.iter().zip(regularisations::resume_regularisations(ctx, &regs)?) {
        du_mois.avis(&Avis::info(dit!("Régularisation : {}.", ligne), &textes.annule_et_remplace));
        let qui = format!("{} ({})", crate::nom_a_l_ecran(&r.apres.salarie, &r.apres.salarie.id), r.mois.libelle(Graphie::Accentuee));
        r.apres.avertissements.iter().for_each(|a| du_mois.avis_de(&qui, a));
        if r.apres.sans_paie() {
            du_mois.avis_de(
                &qui,
                &Avis::info(dit!("sa paie est retirée. Le net déjà versé se retient ; prévenez le salarié par écrit."), &textes.somme_versee_a_tort),
            );
        }
    }
    if paies.is_empty() && regs.is_empty() {
        du_mois.avis(&Avis::info(dit!("Aucun salarié en {} : une DSN « néant » part quand même.", mois.libelle(Graphie::Accentuee)), &textes.dsn_sans_salarie));
    }
    // LA DECLARATION OETH D'AVRIL : elle ajoute au bordereau Urssaf une contribution (CTP 730 ou 740).
    if let Some(doeth) = declarations::oeth::declaration(ctx, mois)? {
        du_mois.avis(&doeth.avis()?);
    }
    // LA CONTRIBUTION SUPPLEMENTAIRE A L'APPRENTISSAGE DE MARS : le bloc 82 (079 ou 080) et le CTP 998 (`csa`).
    if let Some(c) = declarations::csa::declaration(ctx, compagnie, mois, &departs)? {
        du_mois.avis(&c.avis()?);
    }
    // LES SUSPENSIONS (bloc 65) : chacune se declare entiere dans la DSN de chaque mois qu'elle traverse, et dans celle qui
    // la reporte quand elle a ete saisie apres le depart de celles de ses mois (`dsn::suspensions_reportees`).
    let mut suspensions = Vec::new();
    for s in crate::metier::imprevus::magasin(engagement::imprevus::du_mois(&ctx.racine, le_mois, Some(engagement::imprevus::GenreDImprevu::Suspension)))? {
        let engagement::imprevus::Imprevu::Suspension(s) = s else { continue };
        suspensions.push(s);
    }
    suspensions.extend(reportees);
    let nomenclature = crate::metier::imprevus::nomenclatures()?;

    // UNE DSN PAR ETABLISSEMENT (`formes`) : chacun avec ses salaries, ses corrections et ses arrets. Un etablissement
    // sans salarie ce mois-ci depose quand meme la sienne, sans individu : une DSN est due chaque mois, par SIRET.
    let mut a_ecrire: Vec<(PathBuf, declarations::dsn::Fabriquee, Vec<envois::journal::Version>, bool)> = Vec::new();
    let mut reprises: Vec<(PathBuf, Vec<envois::journal::Version>, declarations::dsn_ecrite::TraceDeLaDsn)> = Vec::new();
    let mut fichiers: Vec<(PathBuf, CeQuiSeDit)> = Vec::new();
    for (n, type_dsn, ordre, nom) in formes {
        // Ce que la DSN de cet etablissement declare des imprevus : ses arrets reportes, ses suspensions.
        let mut siens = imprevus_declares(ctx, &nomenclature, &lu.arrets, &suspensions, &fiche, n.as_ref())?;
        let mut remplacee_versait_pas = None;
        if type_dsn.remplace() {
            remplacee_versait_pas = remplacee_versait_pas_de(ctx, compagnie, &mut m, mois, n.as_ref())?;
            // L'annule-et-remplace est celui de la DSN de cet etablissement : il se dit avec elle seule.
            siens.avis(&Avis::info(
                dit!(
                    "La DSN {} est déjà partie : celle-ci la remplace en entier (ordre {}), paiements compris. À envoyer au plus tard le {} à minuit.",
                    socle::texte::de(&mois.libelle(Graphie::Accentuee)),
                    ordre,
                    m.limite(le_mois)?.jj_mm_aaaa()
                ),
                &textes.annule_et_remplace,
            ));
            if let Some(a) = m.hors_delai(le_mois)? {
                siens.avis(&a);
            }
        }
        let f_dsn = sortie.join(&nom);
        // LE FICHIER DEJA ECRIT QUI DIT LA MEME CHOSE se reprend (`refabriquer`) : meme declaration, au jour ou il a ete
        // constitue. A son depot, un fichier que seul un apercu a ecrit (rien n'en est note au journal des pieces) se
        // refait : son depot le note, au jour ou il est constitue. Un fichier deja note se note de nouveau quand il se
        // refait, apercu compris : la note dit toujours le fichier ecrit (`a_noter`). Repris a son depot, il declare la paie
        // d'aujourd'hui : sa note en prend les bulletins et les corrections (`noter_la_reprise`).
        let notee = compagnie::pieces_ecrites::piece_notee(&ctx.racine, &f_dsn)?.is_some();
        let a_noter = pour != DsnPour::Apercu || notee;
        // Ce que la DSN de cet etablissement corrige des mois passes : elle le dit a son depot.
        let portees = versions_portees(ctx, &lu.regs, match n.as_ref() {
            Some(x) => x,
            None => fiche.nic.exigee(&fiche, droit::fiche::CaseEntreprise::Siret)?,
        })?;
        let reprise = if pour == DsnPour::Apercu || notee { refabriquer_sur(ctx, compagnie, Some(&lu), &f_dsn, le_mois, n.as_ref())? } else { None };
        if let Some(reprise) = reprise {
            if pour != DsnPour::Apercu {
                reprises.push((f_dsn.clone(), portees, reprise.trace));
            }
        } else {
            let forme = Forme { type_dsn, ordre, etablissement: n, constitution: ctx.aujourdhui, remplacee_versait_pas };
            a_ecrire.push((f_dsn.clone(), fabriquer_du_present(ctx, compagnie, &lu, mois, &forme)?, portees, a_noter));
        }
        fichiers.push((f_dsn, siens));
    }
    if !reprises.is_empty() {
        let du_mois = engagement::etats::bulletins_du_mois(ctx, compagnie, le_mois, &departs)?;
        for (f, portees, trace) in reprises {
            compagnie::pieces_ecrites::noter_la_reprise(&ctx.racine, &cle_de_piece(&f), ce_qu_elle_declare(&du_mois, portees), trace)?;
        }
    }
    if !a_ecrire.is_empty() {
        std::fs::create_dir_all(&sortie).map_err(|e| os(&sortie, e))?;
        for (f, fabriquee, _, _) in &a_ecrire {
            declarations::dsn::ecrire(&fabriquee.texte, f).map_err(|m| m.reclasser(Classe::Disque))?;
        }
        // Les bulletins que chaque DSN notee porte : l'ecran dira si ceux du mois changent avant l'envoi ; et ce que son
        // en-tete porte. L'apercu ne note que le fichier deja note qu'il refait : un mois qu'aucune DSN n'a ecrit ne l'est
        // pas par lui.
        if a_ecrire.iter().any(|(_, _, _, a_noter)| *a_noter) {
            let du_mois = engagement::etats::bulletins_du_mois(ctx, compagnie, le_mois, &departs)?;
            for (f, fabriquee, portees, _) in a_ecrire.into_iter().filter(|(_, _, _, a_noter)| *a_noter) {
                noter_piece_ecrite(&ctx.racine, &cle_de_piece(&f), None, Some(ce_qu_elle_declare(&du_mois, portees)), Some(fabriquee.trace))?;
            }
        }
    }
    // Ce que la fabrication des bulletins a dit, et que la DSN ne dit pas deja.
    for a in des_bulletins {
        if !du_mois.a_regarder.contains(&a) {
            du_mois.a_regarder.push(a);
        }
    }
    Ok(DsnFabriquee { fichiers, du_mois })
    })?;
    if let Some(b) = brouillon {
        b.ecrire()?;
    }
    Ok(fabriquee)
}

/// Ce qu'une DSN mensuelle declare, tel que sa note le garde : le mois `m`, et les corrections `versions_portees`.
fn ce_qu_elle_declare(m: &engagement::etats::BulletinsDuMois, versions_portees: Vec<envois::journal::Version>) -> compagnie::pieces_ecrites::CeQuElleDeclare {
    let versions = m.versions.iter().map(|(salarie, numero, version)| envois::journal::Version { salarie: salarie.clone(), numero: numero.clone(), version: *version, mois: None }).collect();
    compagnie::pieces_ecrites::CeQuElleDeclare { bulletins: m.faits.clone(), versions, versions_portees }
}

/// POUR QUOI LA DSN D'UN MOIS SE FABRIQUE (`fabriquer_dsn`) : son depot (la route `deposer` en test, l'horloge), ou les
/// bulletins du mois se fabriquent d'abord et ou la DSN se note au journal des pieces ; son depot reel, qui prend tel
/// quel le fichier que son test a dit conforme (`testees`), et sinon se fabrique comme un depot ; ou son apercu (la
/// route `depot-apercu`), qui la montre depuis les paies telles qu'elles se lisent, sans fabriquer aucun bulletin ; elle
/// ne note que le fichier deja note qu'elle refait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DsnPour {
    Depot,
    DepotReel,
    Apercu,
}

/// LES DSN DU MOIS (`formes` : chacune sous le nom, le type et l'ordre qu'elle aurait aujourd'hui) TELLES QUE LEUR TEST
/// LES A DITES CONFORMES : chacune est sur le disque, son en-tete dit ce type et cet ordre, son contenu a un test conforme
/// (`depot_acte::repetition_du_fichier`), et elle declare la paie d'aujourd'hui (`Moteur::paie_changee_depuis_l_ecriture`).
/// `None` des qu'une ne l'est pas : le mois se fabrique.
fn testees(ctx: &Contexte, m: &Moteur, mois: Mois, sorties_du_mois: &documents::sorties_du_mois::SortiesDuMois, formes: &[(Option<Nic>, TypeDeLaDeclaration, NumeroDOrdre, String)]) -> R<Option<Vec<PathBuf>>> {
    let lignes = envois::journal::lu(&ctx.racine)?.lignes;
    let mut out = Vec::new();
    for (_, type_dsn, ordre, nom) in formes {
        let Some(f) = sorties_du_mois.fichier(documents::PieceDuMois::Dsn.dossier(), &NomDeFichier::lire(nom)?)? else { return Ok(None) };
        let Some(trace) = compagnie::pieces_ecrites::trace_de_la_dsn(&ctx.racine, &f)? else { return Ok(None) };
        if trace.type_declaration != *type_dsn || trace.ordre != *ordre || !crate::gestes::depot_acte::repetition_du_fichier(&lignes, documents::Acte::Dsn, &f)?.ouvre_le_reel() || m.paie_changee_depuis_l_ecriture(mois, &f)? {
            return Ok(None);
        }
        out.push(f);
    }
    Ok(Some(out))
}

// ------------------------------------------------------------- les documents, a leur envoi

/// Les documents d'un mois, fabriques pour ceux a qui ils partent : leurs numeros sont reserves, pas encore ecrits.
pub(crate) struct DocumentsFabriques {
    _verrou: disque::verrou::Verrou,
    reserves: Reserves,
    /// `(cle du salarie, numero du contrat, numero de bulletin, premier et dernier N CE)` : ce qui s'ecrit dans les paies au
    /// depart.
    a_poser: Vec<(IdSalarie, NumeroContrat, Option<NumeroDeBulletin>, Option<(NumeroDeCertificat, NumeroDeCertificat)>)>,
    pub(crate) avertissements: Vec<AvisVu>,
}

impl DocumentsFabriques {
    /// LES DOCUMENTS SONT PARTIS : leurs numeros s'ecrivent dans les paies des engagements, et les compteurs passent
    /// au-dessus.
    pub(crate) fn engager(self, ctx: &Contexte, mois: Mois) -> R<()> {
        self.reserves.valider(ctx)?;
        for (cle, numero, bulletin, ce) in &self.a_poser {
            engagement::etats::poser_numeros_des_documents(ctx, mois, cle, numero, bulletin.as_ref(), ce.map(|(premier, _)| premier))?;
        }
        Ok(())
    }

    /// UN ENVOI COUPE EN ROUTE : seuls les salaries `servis` ont recu leurs documents, eux seuls ont leurs numeros. Les
    /// compteurs passent au-dessus du plus grand numero servi ; ceux des autres se rendent, ils les reprendront a leur
    /// depart.
    pub(crate) fn engager_servis(self, ctx: &Contexte, mois: Mois, servis: &[&IdSalarie]) -> R<()> {
        let mut bornes = Reserves::default();
        let (mut bulletin_max, mut ce_max): (Option<NumeroDeBulletin>, Option<NumeroDeCertificat>) = (None, None);
        let an = mois.annee();
        for (cle, numero, bulletin, ce) in self.a_poser.iter().filter(|a| servis.contains(&&a.0)) {
            bulletin_max = bulletin_max.max(*bulletin);
            if let Some((_, dernier)) = ce {
                ce_max = Some(ce_max.into_iter().chain([*dernier]).fold(*dernier, NumeroDeCertificat::max));
            }
            engagement::etats::poser_numeros_des_documents(ctx, mois, cle, numero, bulletin.as_ref(), ce.map(|(premier, _)| premier))?;
        }
        if let Some(n) = bulletin_max {
            bornes.enregistrer_bulletin(n);
        }
        if let Some(n) = ce_max {
            bornes.enregistrer_certificat(an, n);
        }
        bornes.valider(ctx)
    }
}

/// L'ECART D'UNE PAIE REFAITE AVEC LE BULLETIN PARTI (`parti`, ce qu'il a paye), verse -- ou retenu -- avec la paie du
/// mois de la DSN qui porte la correction de `mois` pour l'engagement `v`, telle que `departs` la connait : celle d'un
/// mois suivant qui l'a deja declaree (`engagement::etats::paies_declarees`, la derniere correction portee) quand aucune
/// correction n'est plus due (`engagement::etats::correction_due`), sinon celle qui portera la suivante
/// (`etat_dsn::dsn_qui_porte`). L'ecart : le seul calcul de l'ecart (`engagement::etats::EcartDeNet`, que ce que le mois
/// verse lit aussi), la difference de net et le prelevement a la source sur la difference de net imposable (BOFiP,
/// BOI-IR-PAS-30-10-50, § 1 et § 90, `atelier/reference/sources/bofip/BOI-IR-PAS-30-10-50-extrait-regularisation.md`).
/// Un trop-verse se reprend au taux initialement utilise, celui que la DSN du mois d'origine a declare
/// (`engagement::etats::taux_de_pas_initial`, que `departs` disent) : le meme que la DSN qui porte la correction, pas
/// celui du dernier bulletin parti.
pub(crate) fn ecart_avec_le_bulletin_parti(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &engagement::etats::Valide, departs: &engagement::departs::Departs, mois: Mois, apres: &Paie, parti: &Paie,
) -> R<engagement::etats::EcartDeNet> {
    let declarees = engagement::etats::paies_declarees(ctx, compagnie, v.objet(), departs, mois, None)?;
    let deja_portee = match engagement::etats::correction_due(ctx, compagnie, v, departs, mois, None)? {
        None => declarees.last().and_then(|d| d.par),
        Some(_) => None,
    };
    let mois_versement = match deja_portee {
        Some(par) => par,
        None => compagnie::etat_dsn::dsn_qui_porte(ctx, mois)?,
    };
    // Aucune DSN n'a encore declare ce mois pour ce contrat (ajoute apres le depart de la DSN) : le taux « applique lors
    // du versement de l'indu » (BOFiP, § 90) est celui du bulletin parti, qui a paye.
    let taux_initial = engagement::etats::taux_de_pas_initial(&declarees).or(parti.pas.as_ref().map(|p| p.taux));
    engagement::etats::EcartDeNet::entre(ctx, parti, apres, taux_initial, mois_versement)
}

/// LE RECTIFICATIF DE CHAQUE PAIE PARTIE PUIS REFAITE de `mois`, au rang de sa paie dans `paies` (les paies des
/// engagements valides du mois, `engagement::etats::validees_du_mois`, au meme rang que `ecrits`). Tant que la DSN du
/// mois se refait, il remplace le bulletin parti ; quand elle ne se refait plus (`se_corrige_ailleurs`), il porte l'ecart
/// avec ce bulletin, verse avec la paie du mois dont la DSN declare la correction (`ecart_avec_le_bulletin_parti`).
/// `garder` : les engagements valides que `paies` et `ecrits` portent (`lus_pour`).
fn rectificatifs_du_mois(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &engagement::departs::Departs, paies: &[Paie], ecrits: &[engagement::etats::NumerosEcrits],
    garder: &dyn Fn(&engagement::etats::Valide) -> bool,
) -> R<HashMap<usize, documents::bulletin::Rectificatif>> {
    let clos = regularisations::se_corrige_ailleurs(ctx, departs, mois)?;
    let valides: Vec<engagement::etats::Valide> = engagement::etats::tels_qu_ecrits(ctx, mois, departs)?.iter().filter_map(|e| e.valide().cloned()).filter(|v| garder(v)).collect();
    let mut rectificatifs: HashMap<usize, documents::bulletin::Rectificatif> = HashMap::new();
    for (i, apres) in paies.iter().enumerate() {
        let Some(r) = ecrits.get(i).and_then(|e| e.rectifie.clone()) else { continue };
        let parti = match (clos, valides.get(i)) {
            (true, Some(v)) => engagement::etats::paie_partie(ctx, compagnie, v.objet(), departs, mois)?.map(|p| (p, v)),
            _ => None,
        };
        let ecart = match parti {
            Some((parti, v)) => Some(ecart_avec_le_bulletin_parti(ctx, compagnie, v, departs, mois, apres, &parti)?),
            None => None,
        };
        rectificatifs.insert(i, documents::bulletin::Rectificatif { rectifie: r, mois_origine: mois, ecart });
    }
    Ok(rectificatifs)
}

/// Le numero d'un bulletin dans un nom de fichier : `12/2026` -> `12-2026`.
fn numero_en_nom(n: &NumeroDeBulletin) -> String {
    n.to_string().replace('/', "-")
}

/// LES DOCUMENTS DU MOIS, FABRIQUES A LEUR ENVOI, pour les salaries `cles` : depuis les paies ecrites des engagements
/// valides (chaque contrat sous le numero que sa validation lui a ecrit), un `Bulletin_<cle>_<Mois>.pdf` (tous ses
/// bulletins du mois) et un `CertificatCS_<cle>_<Mois>.pdf` par salarie,
/// dans `sorties/<mois>/envoi/`. Un bulletin parti garde son numero ; un bulletin qui part pour la premiere fois prend le
/// suivant de l'annee ; une paie partie puis refaite part sous un nouveau numero, imprimee comme le rectificatif de celle
/// qui est partie, et le bulletin d'origine se garde a cote (`sorties/<mois>/Bulletin_<cle>_<Mois>_<numero>.pdf`). Les N CE
/// suivent la sequence continue des certificats. L'archive du mois (`Bulletins_<Mois>.pdf`, `CertificatsCS_<Mois>.pdf` et
/// son recapitulatif) porte tous les documents numerotes du mois.
/// CE QUE LES BULLETINS EXIGENT DES FICHES (`exige_par` de `champs-base.json`, la liste que « Pour demarrer » lit) :
/// l'entreprise, et le spectacle de chaque paie dont la nature declare un numero d'objet (S21.G00.40.050, la marque des
/// annexes VIII et X) ; tout ce qui manque, d'un coup, avant que rien ne s'ecrive. Une valeur a saisir de nouveau que l'un
/// d'eux porte le refuse aussi (`Contexte::exiger_lisible`).
fn exiges_des_bulletins(ctx: &Contexte, ent: &droit::fiche::ChampsEntreprise, paies: &[&Paie]) -> R<()> {
    match droit::cases_des_fiches::refus_des_manques(BULLETIN, &fiches_des_bulletins(ctx, ent, paies)?, &[])? {
        Some(m) => Err(m),
        None => Ok(()),
    }
}

/// L'acte qui exige des fiches ce que les bulletins portent.
const BULLETIN: droit::cases_des_fiches::ActeExigeant = droit::cases_des_fiches::ActeExigeant::Bulletin;

/// Les fiches que les bulletins des paies `paies` lisent, lisibles (`exiges_des_bulletins`), chacune avec l'endroit ou elle se
/// remplit.
fn fiches_des_bulletins<'a>(ctx: &Contexte, ent: &'a droit::fiche::ChampsEntreprise, paies: &[&'a Paie]) -> R<Vec<(droit::cases_des_fiches::FicheAJuger<'a>, droit::fiche::OuRemplir)>> {
    use droit::cases_des_fiches::FicheAJuger;
    ctx.exiger_lisible(droit::fiche::CeQueRegleUneCase::UnEcrit, paies.iter().map(|p| p.engagement.contrat().debut()).min(), paies.iter().map(|p| &p.salarie.id), paies.iter().filter_map(|p| p.spectacle.as_ref()).map(|s| &s.cle))?;
    let mut fiches: Vec<(FicheAJuger<'_>, droit::fiche::OuRemplir)> = vec![(FicheAJuger::Entreprise(ent), droit::fiche::OuRemplir::Entreprise)];
    let mut spectacles: Vec<&str> = Vec::new();
    for p in paies {
        let Some(sp) = p.spectacle.as_ref() else { continue };
        if !p.engagement.nat()?.ecrit(droit::rubrique!("S21.G00.40.050")) || spectacles.contains(&sp.cle.as_str()) {
            continue;
        }
        spectacles.push(&sp.cle);
        let nom = match sp.titre.portee() {
            Some(titre) => titre.to_string(),
            None => sp.cle.to_string(),
        };
        fiches.push((FicheAJuger::Spectacle(&sp.champs), droit::fiche::OuRemplir::Spectacle { cle: sp.cle.clone(), nom }));
    }
    Ok(fiches)
}

/// CE QUE LES BULLETINS DES PAIES `paies` ATTENDENT D'UNE FICHE, dit avant l'acte, avec sa case : elle manque, ou se saisit
/// de nouveau ; `None` : rien.
fn attendu_des_bulletins(ctx: &Contexte, ent: &droit::fiche::ChampsEntreprise, paies: &[&Paie]) -> R<Option<Echec>> {
    let fiches = match fiches_des_bulletins(ctx, ent, paies) {
        Err(e) if e.classe == Some(Classe::ValeurARedire) => return Ok(Some(e)),
        lues => lues?,
    };
    let manque = droit::cases_des_fiches::manques_dits(BULLETIN, &fiches, &[])?;
    Ok(manque.map(|(case, m)| case.refus(Classe::CaseExigee, socle::mots!("Pour {}, il manque {}.", BULLETIN.en_clair(), m))))
}

/// CE QUE LES BULLETINS QUI RESTENT A FABRIQUER EN `mois` ATTENDENT D'UNE FICHE (`attendu_des_bulletins`), avec sa case ;
/// `None` : rien.
pub(crate) fn manque_des_bulletins(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois) -> R<Option<Echec>> {
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let cles = engagement::etats::bulletins_du_mois(ctx, compagnie, mois, &departs)?.manquent;
    if cles.is_empty() {
        return Ok(None);
    }
    let sien = |v: &engagement::etats::Valide| v.objet().carte().salarie.as_ref().is_some_and(|s| cles.contains(s));
    let Some((_, paies)) = engagement::etats::validees_du_mois_parmi(ctx, compagnie, mois, &departs, &sien)? else { return Ok(None) };
    let ent = ctx.pour_un_modele(&ctx.entreprise_du_mois(mois));
    attendu_des_bulletins(ctx, &ent, &paies.iter().filter(|p| !p.sans_paie()).collect::<Vec<_>>())
}

/// LES SALARIES PARMI `cles` DONT LE BULLETIN ATTEND UNE CASE DE FICHE, chacun avec ce qui lui manque et sa case : ce qui
/// manque a son spectacle ne retient que lui.
pub(crate) fn incomplets(ctx: &Contexte, mois: Mois, cles: &[IdSalarie], paies: &[Paie]) -> R<HashMap<IdSalarie, Echec>> {
    let ent = ctx.pour_un_modele(&ctx.entreprise_du_mois(mois));
    let mut attendent = HashMap::new();
    for cle in cles {
        if let Some(e) = attendu_des_bulletins(ctx, &ent, &paies.iter().filter(|p| p.salarie.id == *cle && !p.sans_paie()).collect::<Vec<_>>())? {
            attendent.insert(cle.clone(), e);
        }
    }
    Ok(attendent)
}

/// CE QUE LA DSN DE L'ETABLISSEMENT `nic` CORRIGE DES MOIS PASSES, parmi les corrections `regs`
/// (`produire_regularisations::versions_portees`), dans la forme que la ligne du journal de son depot emporte
/// (`envois::journal::Version`) et que sa note garde (`pieces_ecrites::PieceNotee`).
pub(crate) fn versions_portees(ctx: &Contexte, regs: &[Reg], nic: &Nic) -> R<Vec<envois::journal::Version>> {
    Ok(regularisations::versions_portees(ctx, regs, nic)?
        .into_iter()
        .map(|p| envois::journal::Version { salarie: p.salarie, numero: p.numero, version: p.version, mois: Some(p.mois) })
        .collect())
}

/// LES BULLETINS DE `mois` QUI NE SONT PAS ENCORE FABRIQUES, au depot de sa DSN (Leandre : « Quand on fabrique la DSN,
/// on ferme aussi le mois, c'est-a-dire qu'on fabrique aussi tous les bulletins par le meme geste ») : ceux des salaries
/// dont une page du mois, telle qu'elle est ecrite, attend son bulletin (`engagement::etats::bulletins_du_mois`, sans
/// rien calculer). Ils se fabriquent par `fabriquer_documents`, dans le brouillon du geste ; la DSN se fabrique
/// ensuite depuis les paies ecrites. Rend les avertissements de leur fabrication.
fn fabriquer_les_bulletins_qui_manquent(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, qui: &str) -> R<Vec<AvisVu>> {
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let cles = engagement::etats::bulletins_du_mois(ctx, compagnie, mois, &departs)?.manquent;
    if cles.is_empty() {
        return Ok(Vec::new());
    }
    let faits = fabriquer_documents(ctx, compagnie, mois, &cles, qui)?;
    let avertissements = faits.avertissements.clone();
    faits.engager(ctx, mois)?;
    Ok(avertissements)
}

/// CE QUE LIT LA FABRICATION DES DOCUMENTS DE `mois` POUR `cles` : chaque engagement valide du mois (l'archive du mois
/// porte tous ses documents numerotes), sauf celui d'un autre salarie qui ne se lit pas : sa fiche, sa carte
/// (`attendues_du_mois`), sa paie ecrite, ou son bulletin parti quand il se rectifie. Son refus reste sur son salarie, et ne ferme pas les
/// bulletins des autres. Celui d'un salarie de `cles` se lit, et son refus, qui le nomme, refuse la fabrication.
fn lus_pour<'a>(
    ctx: &'a Contexte, compagnie: &'a VariablesDeLaCompagnie, mois: Mois, departs: &'a engagement::departs::Departs, cles: &'a [IdSalarie],
) -> R<impl Fn(&engagement::etats::Valide) -> bool + 'a> {
    let illisibles = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.attendues_du_mois(mois)?;
    Ok(move |v: &engagement::etats::Valide| {
        let de_l_envoi = v.objet().carte().salarie.as_ref().is_some_and(|s| cles.contains(s));
        de_l_envoi
            || v.objet().carte().salarie.as_ref().is_none_or(|s| ctx.fiche_lue(s).is_ok())
                && illisibles.iter().all(|c| c.objet.place != v.objet().place)
                && match v.paie_ecrite(&ctx.racine, mois) {
                    Err(e) => e.vient_du_disque(),
                    Ok(p) => {
                        !p.is_some_and(|p| p.rectifie.is_some())
                            || !matches!(engagement::etats::paie_partie(ctx, compagnie, v.objet(), departs, mois), Err(e) if e.classe == Some(Classe::PaiePartieIllisible))
                    }
                }
    })
}

pub(crate) fn fabriquer_documents(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, cles: &[IdSalarie], qui: &str) -> R<DocumentsFabriques> {
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    // Dans le brouillon du geste, pose une fois les documents fabriques : un refus n'ecrit rien. Les engagements en cours
    // ce mois-la recoivent leurs chapitres jusqu'a douze mois apres lui.
    let brouillon = engagement::stock::Brouillon::au_besoin(&ctx.racine);
    engagement::etats::prolonger_les_chapitres(ctx, compagnie, mois)?;
    let garder = lus_pour(ctx, compagnie, mois, &departs, cles)?;
    let validees = engagement::etats::validees_du_mois_parmi(ctx, compagnie, mois, &departs, &garder)?;
    let ent = ctx.pour_un_modele(&ctx.entreprise_du_mois(mois));
    if let Some((_, paies)) = &validees {
        exiges_des_bulletins(ctx, &ent, &paies.iter().filter(|p| cles.contains(&p.salarie.id) && !p.sans_paie()).collect::<Vec<_>>())?;
    }
    let verrou = documents::ecrire_documents::prendre_le_verrou(ctx, qui)?;
    let mut faits = DocumentsFabriques { _verrou: verrou, reserves: Reserves::default(), a_poser: Vec::new(), avertissements: Vec::new() };
    // Les versements de rappels des contrats finis ont leur bulletin du mois, apres les paies des engagements : ils n'ont
    // pas de rang dans la saisie, leur numero de bulletin est dans leur entree (`engagement::rappel::VersementDeRappels`).
    // Un mois qui ne verse que des rappels n'a aucun engagement valide.
    let mut paies: Vec<_> = validees.into_iter().flat_map(|(_, p)| p).collect();
    paies.extend(engagement::etats::versements_valides_du_mois(ctx, compagnie, mois)?);
    if paies.is_empty() {
        if let Some(b) = brouillon {
            b.ecrire()?;
        }
        return Ok(faits);
    }
    faits.avertissements.extend(sans_taux_recu(ctx, paies.iter().filter(|p| cles.contains(&p.salarie.id)))?.iter().map(AvisVu::de));
    let ecrits = engagement::etats::numeros_des_documents(ctx, mois, &departs, &garder)?;
    let an = mois.annee();
    let etiq = mois.etiquette();
    // Ils s'ecrivent dans les sorties du mois, par leur porte (en vrac, ou dans l'archive de l'exercice d'une annee
    // close : ce qui y est deja ne se refait pas, ce qui est neuf y entre).
    let faits = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?.ecrire(|sortie| {
    let dossier = documents::PieceDuMois::Bulletin.dossier().sous(sortie);
    std::fs::create_dir_all(&dossier).map_err(|e| os(&dossier, e))?;
    let part = |p: &Paie| cles.contains(&p.salarie.id);
    let mut a_poser: HashMap<usize, (Option<NumeroDeBulletin>, Option<(NumeroDeCertificat, NumeroDeCertificat)>)> = HashMap::new();

    // LES BULLETINS : un numero par paie qui a des cachets, ecrit dans la paie a son depart.
    // Le numero de chaque bulletin, a cote de sa paie : celui que la paie ecrite porte, sinon celui que ce depart reserve.
    // Les numeros neufs se donnent dans l'ordre ou les documents partent (`cles`), salarie par salarie : ceux d'un salarie
    // se suivent, et un envoi coupe en route laisse aux servis les premiers, sans trou.
    let mut numeros: Vec<Option<NumeroDeBulletin>> = vec![None; paies.len()];
    let mut numerotees: Vec<bool> = vec![false; paies.len()];
    for i in 0..paies.len() {
        if paies[i].sans_paie() {
            continue;
        }
        // Une paie d'un engagement : le numero ecrit a son rang ; un versement de rappels : celui de son entree.
        let ecrit = match ecrits.get(i) {
            Some(e) => e.bulletin.clone(),
            None => paies[i].numero_bulletin.clone(),
        };
        if let Some(b) = ecrit {
            numeros[i] = Some(b);
            numerotees[i] = true;
        }
    }
    for cle in cles {
        for i in (0..paies.len()).filter(|i| cle_de(&paies[*i]) == *cle) {
            if paies[i].sans_paie() || numerotees[i] {
                continue;
            }
            let numero = faits.reserves.prochain_bulletin(ctx, an)?;
            faits.reserves.enregistrer_bulletin(numero);
            numeros[i] = Some(numero);
            a_poser.entry(i).or_default().0 = Some(numero);
            numerotees[i] = true;
        }
    }
    let rectificatifs = rectificatifs_du_mois(ctx, compagnie, mois, &departs, &paies, &ecrits, &garder)?;

    // LES CERTIFICATS CONGES SPECTACLES : un par contrat qui finit ce mois-ci, numerotes dans la sequence continue, dans
    // l'ordre ou les documents partent, salarie par salarie, comme les bulletins.
    let (mut pour_cs, avert_cs) = crate::dossier_salarie::certificats_dus(ctx, &paies)?;
    faits.avertissements.extend(avert_cs.into_iter().map(AvisVu::constat));
    // Dans l'ordre des salaries demandes ; un salarie qu'ils ne nomment pas vient apres eux.
    pour_cs.sort_by_key(|(cle, _, _)| (cles.iter().position(|c| c == cle).is_none(), cles.iter().position(|c| c == cle)));
    let mut prochain_ce: Option<NumeroDeCertificat> = None;
    let mut certificats: Vec<(usize, &ContratDuCertificat, NumeroDeCertificat)> = Vec::new();
    for (cle, debut, pc) in &pour_cs {
        let Some(pc) = pc else { continue };
        let Some(i) = (0..paies.len()).find(|i| cle_de(&paies[*i]) == *cle && paies[*i].engagement.contrat().debut() == *debut) else { continue };
        let n = match ecrits.get(i).and_then(|e| e.premier_ce) {
            Some(n) => n,
            None if part(&paies[i]) => {
                let n = match prochain_ce {
                    Some(n) => n,
                    None => documents::ecrire_documents::prochain_certificat(ctx)?,
                };
                // Un numero par periode de conges du contrat, a partir de `n`.
                if let Some(dernier) = n.suite().zip(conges_spectacles::decouper(pc)?).map(|(x, _)| x).last() {
                    prochain_ce = Some(dernier.suivant());
                    faits.reserves.enregistrer_certificat(an, dernier);
                    a_poser.entry(i).or_default().1 = Some((n, dernier));
                }
                if ctx.fiche_de(cle)?.nir.is_none() {
                    faits.avertissements.push(AvisVu::constat(format!(
                        concat!("{} : certificat Congés Spectacles sans numéro de sécurité sociale : à saisir dans sa fiche (", droit::page!(Salaries), ")."),
                        crate::nom_a_l_ecran(&paies[i].salarie, cle)
                    )));
                }
                n
            }
            None => continue,
        };
        certificats.push((i, pc, n));
    }

    // LE BULLETIN D'ORIGINE RESTE : une paie refaite part sous un nouveau numero, et ce qui est parti se garde.
    for (i, p) in paies.iter().enumerate().filter(|(i, p)| part(p) && numerotees[*i]) {
        if let (Some(r), true) = (ecrits.get(i).and_then(|e| e.rectifie.as_ref()), a_poser.get(&i).is_some_and(|x| x.0.is_some())) {
            let cle = cle_de(p);
            let piece = envois::envoi::chemin_de_la_piece(documents::PieceDuMois::Bulletin, sortie, &cle, &etiq);
            let gardee = documents::PieceDuMois::BulletinGarde;
            let garde = gardee.dossier().sous(sortie).join(format!("{}{}_{}_{}.pdf", gardee.sorte().prefixe(), cle, etiq, numero_en_nom(r)));
            if piece.exists() && !garde.exists() {
                std::fs::copy(&piece, &garde).map_err(|e| os(&garde, e))?;
            }
        }
    }
    let impression = Impression { compagnie, paies: &paies, numeros: &numeros, rectificatifs: &rectificatifs, certificats: &certificats };
    imprimer(ctx, mois, sortie, &ent, &impression, cles, false)?;
    let mut poses: Vec<(usize, (Option<NumeroDeBulletin>, Option<(NumeroDeCertificat, NumeroDeCertificat)>))> = a_poser.into_iter().collect();
    poses.sort_by_key(|(i, _)| *i);
    faits.a_poser = poses
        .into_iter()
        .map(|(i, (b, ce))| {
            let numero = paies[i].engagement.numero.clone().ok_or_else(|| erreur(Classe::Illisible, socle::mots!("{} : une paie qui part sans numéro de contrat.", cle_de(&paies[i]))))?;
            Ok((cle_de(&paies[i]), numero, b, ce))
        })
        .collect::<R<_>>()?;
    Ok(faits)
    })?;
    if let Some(b) = brouillon {
        b.ecrire()?;
    }
    Ok(faits)
}

/// LE BULLETIN DE `salarie` POUR `mois`, fait a part pour se regarder (`apercu-du-bulletin`) : depuis ses paies validees
/// ecrites (`validees_du_mois_parmi`, rien ne se recalcule), par la meme fabrique que le depart
/// (`documents::bulletin::jeux_et_description`), SANS NUMERO (`None` : le bulletin se dit « aperçu » la ou il porte son
/// numero), dans le dossier des apercus (`signature::dossier_des_apercus`). Aucun numero ne se reserve, rien ne s'ecrit
/// dans les sorties du mois ni au journal, rien ne part. Sans paie validee de lui ce mois-ci, rien a montrer : refus. Avec le PDF,
/// le bulletin en clair de chaque paie (`crate::documents::bulletin_en_clair`), au prelevement que le PDF imprime ; a plusieurs
/// paies, chacune sous sa periode.
pub(crate) fn bulletin_a_part(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> R<(PathBuf, Vec<socle::ecran::TableauRendu>)> {
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let mut paies = paies_validees_de(ctx, compagnie, mois, salarie, &departs)?;
    paies.retain(|p| !p.sans_paie());
    if paies.is_empty() {
        return Err(erreur(
            Classe::AucunDocument,
            socle::mots!("{} n'a pas de paie validée {} : aucun bulletin à montrer.", ctx.nomme(salarie), socle::texte::de(&mois.libelle(Graphie::Accentuee))),
        ));
    }
    let ent = ctx.pour_un_modele(&ctx.entreprise_du_mois(mois));
    exiges_des_bulletins(ctx, &ent, &paies.iter().collect::<Vec<_>>())?;
    let numeros: Vec<Option<NumeroDeBulletin>> = vec![None; paies.len()];
    let passe = documents::bulletin::passe_des_bulletins(ctx, compagnie, &paies, mois, &departs)?;
    let description = documents::bulletin::jeux_et_description(ctx, compagnie, &paies, &numeros, &ent, mois, None, false, &HashMap::new(), &departs, &passe)?;
    let f = ecrire_l_apercu(ctx, documents::PieceDuMois::Bulletin, salarie, mois, &description)?;
    let pas = documents::prelevement::des_paies(ctx, compagnie, &paies, &departs)?;
    let plusieurs = paies.len() > 1;
    let mut en_clair = Vec::new();
    for (p, pas) in paies.iter().zip(&pas) {
        // Une paie qui n'est pas un mois sans paie porte son prelevement (`prelevement::des_paies`), comme au PDF.
        let pas = pas.as_ref().ok_or_else(|| socle::refus!("{} : la paie de {} n'a pas de prélèvement à la source.", salarie, p.engagement.mois))?;
        let periode = p.engagement.periode_payee()?;
        let titre = plusieurs.then(|| format!("Du {} au {}", periode.debut().jj_mm_aaaa(), periode.fin().jj_mm_aaaa()));
        en_clair.push(crate::documents::bulletin_en_clair(ctx, p, Some(documents::bulletin::ImpotDuBulletin::du_versement(pas)), titre)?);
    }
    Ok((f, en_clair))
}

/// LE CERTIFICAT CONGES SPECTACLES DE `salarie` POUR `mois`, fait a part pour se regarder (`apercu-du-certificat`) : ceux de
/// ses contrats qui finissent ce mois-ci (`dossier_salarie::certificats_dus`), par la meme fabrique que le depart
/// (`conges_spectacles::description_des_contrats`), « aperçu » a la place du numero, dans le dossier des apercus : comme
/// `bulletin_a_part`, rien ne se reserve, rien ne s'ecrit ailleurs, rien ne part. Aucun contrat fini : refus.
pub(crate) fn certificat_a_part(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> R<PathBuf> {
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let paies = paies_validees_de(ctx, compagnie, mois, salarie, &departs)?;
    let (dus, _) = crate::dossier_salarie::certificats_dus(ctx, &paies)?;
    let contrats: Vec<(&ContratDuCertificat, Option<NumeroDeCertificat>)> = dus.iter().filter_map(|(_, _, c)| c.as_ref()).map(|c| (c, None)).collect();
    if contrats.is_empty() {
        return Err(erreur(
            Classe::AucunDocument,
            socle::mots!("{} n'a pas de contrat validé qui finit en {} : aucun certificat à montrer.", ctx.nomme(salarie), mois.libelle(Graphie::Accentuee)),
        ));
    }
    let ent = ctx.pour_un_modele(&ctx.entreprise_du_mois(mois));
    exiges_des_bulletins(ctx, &ent, &paies.iter().collect::<Vec<_>>())?;
    ecrire_l_apercu(ctx, documents::PieceDuMois::CertificatCs, salarie, mois, &conges_spectacles::description_des_contrats(&contrats, &ent)?)
}

/// Les paies validees de `salarie` pour `mois`, et ses versements, ecrits : rien ne se recalcule.
fn paies_validees_de(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie, departs: &engagement::departs::Departs) -> R<Vec<Paie>> {
    let de_lui = |v: &engagement::etats::Valide| v.objet().carte().salarie.as_ref() == Some(salarie);
    let mut paies: Vec<Paie> = engagement::etats::validees_du_mois_parmi(ctx, compagnie, mois, departs, &de_lui)?.into_iter().flat_map(|(_, p)| p).collect();
    paies.extend(engagement::etats::versements_valides_du_mois_parmi(ctx, compagnie, mois, &|s| s == salarie)?);
    Ok(paies)
}

/// L'apercu d'une piece, ecrit dans le dossier des apercus : son nom le dit, qu'il ne se confonde pas avec la piece partie.
fn ecrire_l_apercu(ctx: &Contexte, piece: documents::PieceDuMois, salarie: &IdSalarie, mois: Mois, description: &fabrique_pdf::Description) -> R<PathBuf> {
    let nom = envois::envoi::nom_de_la_piece(piece, salarie, &mois.etiquette())?;
    let f = crate::gestes::signature::dossier_des_apercus(ctx)?.join(format!("Apercu_{}", nom.texte()));
    documents::fabrique::ecrire_pdf(description, &f)?;
    Ok(f)
}

/// Ce qu'un envoi de documents imprime : les paies du mois, au meme rang le numero de bulletin de chacune (`None` : elle
/// n'en a pas), le rectificatif de celles qui en sont un, et les certificats Conges Spectacles numerotes (rang de la paie,
/// certificat, premier N CE) ; et la porte de leur compagnie, que les bulletins lisent.
struct Impression<'a> {
    compagnie: &'a VariablesDeLaCompagnie,
    paies: &'a [Paie],
    numeros: &'a [Option<NumeroDeBulletin>],
    rectificatifs: &'a HashMap<usize, documents::bulletin::Rectificatif>,
    certificats: &'a [(usize, &'a ContratDuCertificat, NumeroDeCertificat)],
}

/// Le nom d'une piece de l'archive du mois `etiq` : le prefixe de sa sorte, l'etiquette du mois, puis `fin`
/// (`Bulletins_<Mois>.pdf`, `CertificatsCS_<Mois>.pdf`, `CertificatsCS_<Mois>_recapitulatif.txt`).
pub(crate) fn archive_du_mois(sorte: SorteDePieceProduite, etiq: &str, fin: &str) -> String {
    format!("{}{}{}", sorte.prefixe(), etiq, fin)
}

/// LES DOCUMENTS D'UN ENVOI, ECRITS : un `Bulletin_<cle>_<Mois>.pdf` (tous ses bulletins du mois) et un
/// `CertificatCS_<cle>_<Mois>.pdf` par salarie de `cles`, dans `sorties/<mois>/envoi/`, et l'archive du mois
/// (`Bulletins_<Mois>.pdf`, `CertificatsCS_<Mois>.pdf` et son recapitulatif), qui porte tous les documents numerotes.
/// `absents` : seuls les fichiers qui manquent s'ecrivent (une piece partie refaite pour se lire). `sortie` : les
/// sorties du mois, que leur porte donne (`SortiesDuMois::ecrire`).
fn imprimer(ctx: &Contexte, le_mois: Mois, sortie: &Path, ent: &droit::contexte::EntrepriseDuDocument, imp: &Impression, cles: &[IdSalarie], absents: bool) -> R<()> {
    let etiq = le_mois.etiquette();
    let dossier = documents::PieceDuMois::Bulletin.dossier().sous(&sortie);
    std::fs::create_dir_all(&dossier).map_err(|e| os(&dossier, e))?;
    let a_ecrire = |f: &Path| !(absents && f.exists());
    let paies = imp.paies;
    let numerotee = |i: usize| imp.numeros.get(i).is_some_and(Option::is_some);
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;

    // UN JEU DE DOCUMENTS PAR SALARIE QUI LES RECOIT, et l'archive du mois : tous ses documents numerotes.
    let mut destinataires: Vec<IdSalarie> = Vec::new();
    for p in paies.iter().filter(|p| cles.contains(&p.salarie.id)) {
        if !destinataires.contains(&p.salarie.id) {
            destinataires.push(cle_de(p));
        }
    }
    let siennes = |cle: &IdSalarie| -> Vec<usize> { (0..paies.len()).filter(|i| cle_de(&paies[*i]) == *cle && numerotee(*i)).collect() };
    let piece_de = |cle: &IdSalarie| envois::envoi::chemin_de_la_piece(documents::PieceDuMois::Bulletin, &sortie, cle, &etiq);
    let archivees: Vec<usize> = (0..paies.len()).filter(|i| numerotee(*i)).collect();
    let archive = documents::PieceDuMois::Bulletins.dossier().sous(&sortie).join(archive_du_mois(SorteDePieceProduite::Bulletins, &etiq, ".pdf"));
    let archive_a_ecrire = !archivees.is_empty() && a_ecrire(&archive);

    // Ce que les bulletins cumulent se lit une fois, pour tous les salaries qu'ils impriment.
    let mut imprimees: Vec<usize> = destinataires.iter().filter(|c| a_ecrire(&piece_de(c))).flat_map(|c| siennes(c)).collect();
    if archive_a_ecrire {
        imprimees.extend(&archivees);
    }
    imprimees.sort_unstable();
    imprimees.dedup();
    let leurs_paies: Vec<Paie> = imprimees.iter().map(|i| paies[*i].clone()).collect();
    let passe = documents::bulletin::passe_des_bulletins(ctx, imp.compagnie, &leurs_paies, le_mois, &departs)?;
    let bulletins = |rangs: &[usize], toutes: Option<&[Paie]>| -> R<fabrique_pdf::Description> {
        let imprimees: Vec<Paie> = rangs.iter().map(|i| paies[*i].clone()).collect();
        let rectifs: HashMap<usize, documents::bulletin::Rectificatif> = rangs.iter().enumerate().filter_map(|(k, i)| imp.rectificatifs.get(i).map(|r| (k, r.clone()))).collect();
        let leurs_numeros: Vec<Option<NumeroDeBulletin>> = rangs.iter().map(|i| imp.numeros[*i].clone()).collect();
        documents::bulletin::jeux_et_description(ctx, imp.compagnie, &imprimees, &leurs_numeros, ent, le_mois, toutes, false, &rectifs, &departs, &passe)
    };

    for cle in &destinataires {
        let siennes = siennes(cle);
        let piece = piece_de(cle);
        if !siennes.is_empty() && a_ecrire(&piece) {
            documents::fabrique::ecrire_pdf(&bulletins(&siennes, Some(paies))?, &piece)?;
        }
        let ses_certificats: Vec<(&ContratDuCertificat, Option<NumeroDeCertificat>)> = imp.certificats.iter().filter(|(i, _, _)| cle_de(&paies[*i]) == *cle).map(|(_, pc, n)| (*pc, Some(*n))).collect();
        let piece = envois::envoi::chemin_de_la_piece(documents::PieceDuMois::CertificatCs, &sortie, cle, &etiq);
        if !ses_certificats.is_empty() && a_ecrire(&piece) {
            let description = conges_spectacles::description_des_contrats(&ses_certificats, ent)?;
            documents::fabrique::ecrire_pdf(&description, &piece)?;
        }
    }

    if archive_a_ecrire {
        documents::fabrique::ecrire_pdf(&bulletins(&archivees, None)?, &archive)?;
    }
    if !imp.certificats.is_empty() {
        let mut paires: Vec<(&ContratDuCertificat, Option<NumeroDeCertificat>)> = imp.certificats.iter().map(|(_, pc, n)| (*pc, Some(*n))).collect();
        paires.sort_by_key(|(_, n)| *n);
        let archives = documents::PieceDuMois::CertificatsCs.dossier().sous(&sortie);
        let archive = archives.join(archive_du_mois(SorteDePieceProduite::CertificatsCs, &etiq, ".pdf"));
        if a_ecrire(&archive) {
            let description = conges_spectacles::description_des_contrats(&paires, ent)?;
            documents::fabrique::ecrire_pdf(&description, &archive)?;
        }
        let recap = archives.join(archive_du_mois(SorteDePieceProduite::CertificatsCs, &etiq, "_recapitulatif.txt"));
        if a_ecrire(&recap) {
            let texte = conges_spectacles::recapitulatif(&paires, ent)?;
            std::fs::write(&recap, texte).map_err(|e| os(&recap, e))?;
        }
    }
    Ok(())
}

// ------------------------------------------------------------- une piece partie, refaite pour se lire

/// UNE PIECE PARTIE, pour la lire : son fichier dans `sorties/<mois>/` ou son `envoi/` ; s'il manque, refait a
/// l'identique depuis ce que le journal dit d'elle -- la ligne qui l'a fait partir, les versions des engagements qu'elle
/// a emportees, le jour ou elle a ete fabriquee -- et remis a sa place. Regle 4 : refaite pour se lire, jamais pour
/// repartir ; ce qui se redepose se fabrique a son depart (`fabriquer_dsn`, `fabriquer_documents`).
///
/// Se refont : la DSN mensuelle (`dsn_partie`, et l'empreinte que le journal a notee a son depot le verifie), les
/// bulletins, rectificatifs compris, et les certificats Conges Spectacles d'un envoi de documents, avec l'archive du mois.
/// Ce qui vient d'un organisme (l'AER, un bilan, un compte rendu) ne se refait pas : il se lit dans `retours/`.
/// Refus : un nom qui n'est pas celui d'une piece partie de `mois`, une piece qui ne se refait pas, une piece refaite
/// qui ne dit pas ce qui est parti. Rend le chemin de la piece relatif a la compagnie (`sorties/<mois>/[envoi/]<fichier>`),
/// qui s'ouvre par la porte des sorties du mois (`SortiesDuMois::a_ouvrir`), dans l'archive d'une annee close comme en vrac.
pub(crate) fn piece_partie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, le_mois: Mois, fichier: &NomDeFichier) -> R<socle::fichiers::CheminRelatif> {
    let nom = fichier.texte();
    let mois = le_mois;
    // La piece, la ou les sorties du mois la gardent (son envoi, puis ses sorties) : en vrac, ou dans l'archive de
    // l'exercice d'une annee close.
    let sorties_du_mois = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, le_mois)?;
    let trouvee = || -> R<Option<PathBuf>> {
        match sorties_du_mois.chercher(fichier)? {
            Some(d) => sorties_du_mois.fichier(d, fichier),
            None => Ok(None),
        }
    };
    let absente = || {
        socle::echec::refus_avec(
            socle::mots!("Ce document n'est plus dans les sorties de son mois : le journal dit qu'il est parti, le fichier a été déplacé ou effacé."),
            socle::echec::Lieu { chemin: Some(documents::DossierDuMois::Sorties.chemin(mois).to_string()), fichier: Some(fichier.clone().into()), ..Default::default() },
        )
        .reclasser(Classe::Refuse)
    };
    if let Some(d) = sorties_du_mois.chercher(fichier)? {
        return Ok(d.chemin(mois).joint(fichier));
    }
    // RIEN NE SE REFAIT DANS UNE ANNEE CLOSE : ses pieces sont dans l'archive de son exercice ; une declaration deposee ne
    // se regenere pas (regle 4).
    if let documents::sorties_du_mois::SortiesDuMois::DansLExercice { .. } = sorties_du_mois {
        // Prendre la piece dans l'archive : une archive presente qui ne se lit pas le dit ici, a ce geste seul.
        sorties_du_mois.octets(documents::DossierDuMois::Sorties, fichier)?;
        return Err(absente());
    }
    let mut m = Moteur::nouveau(ctx, compagnie);
    let lignes = m.lignes()?;
    use documents::Acte;
    use envois::journal::Ligne;
    let du_mois = |l: &Ligne| l.mois() == Some(le_mois) && l.accepte();
    let etiq = le_mois.etiquette();
    // Ce qui se refait s'ecrit dans les sorties du mois, par leur porte (l'annee est ouverte : en vrac, sous la compagnie).
    let refaite = sorties_du_mois.ecrire(|sortie| {

    // LA DSN MENSUELLE : la derniere ligne qui l'a deposee, le reel devant son test.
    let deposee = |mode: Mode| lignes.iter().rposition(|l| l.acte() == Acte::Dsn && l.fichier() == Some(fichier) && du_mois(l) && l.mode() == mode);
    let deposee = deposee(Mode::Reel).or_else(|| deposee(Mode::Test));
    if crate::etapes::est_une_dsn_mensuelle(nom) {
        let Some(rang) = deposee else {
            return Err(socle::refus!("{} : le journal ne dit pas qu'elle est partie.", nom));
        };
        let f = documents::PieceDuMois::Dsn.dossier().sous(sortie).join(nom);
        refaire_la_dsn(ctx, compagnie, &mut m, &lignes, rang, &f)?;
        return Ok(f);
    }
    // LES SIGNALEMENTS (amorcage, arret, reprise, fin de contrat) : leur ligne porte le mois de l'evenement, et le fichier
    // est range dans ce mois. Ce qu'une ligne de DSN nomme se lit selon l'acte, jamais par son prefixe
    // (`documents::FichierDuJournal::Depose`, comme l'Historique) : un `Bulletin_x.dsn` pose n'est pas un bulletin.
    if let Some(rang) = deposee {
        let f = documents::FichierDuJournal::Depose.dossier().sous(sortie).join(nom);
        refaire_le_signalement(ctx, compagnie, mois, &lignes[rang], &f)?;
        return Ok(f);
    }
    // LA DPAE : son enregistrement, son `.zip` et son recapitulatif, d'apres la derniere ligne qui l'a deposee ; ce qu'une
    // ligne de DPAE nomme se lit aussi selon l'acte. L'enregistrement que designent son recapitulatif
    // (`<base>_recapitulatif.txt`) et son `.zip` (`<base>.txt.zip`).
    let sorte = SorteDePieceProduite::du_nom(nom);
    let base = match (recapitulatif_de(nom), nom.strip_suffix(".zip")) {
        (Some(b), _) => format!("{}.txt", b),
        (None, Some(b)) => b.to_string(),
        (None, None) => nom.to_string(),
    };
    let dpae = |mode: Mode| lignes.iter().rposition(|l| l.acte() == Acte::Dpae && l.fichier().map(NomDeFichier::texte) == Some(base.as_str()) && du_mois(l) && l.mode() == mode);
    match dpae(Mode::Reel).or_else(|| dpae(Mode::Test)) {
        Some(rang) => {
            let dossier = documents::FichierDuJournal::Depose.dossier().sous(&sortie);
            refaire_la_dpae(ctx, compagnie, mois, &lignes[rang], &dossier.join(&base))?;
            return Ok(dossier.join(nom));
        }
        None if matches!(sorte, Some((SorteDePieceProduite::Dpae, _))) => return Err(socle::refus!("{} : le journal ne dit pas qu'elle est partie.", nom)),
        None => {}
    }

    // LES DOCUMENTS D'UN ENVOI AUX SALARIES, et l'archive du mois.
    let des_documents = matches!(sorte, Some((SorteDePieceProduite::Bulletin | SorteDePieceProduite::CertificatCs, _)))
        || [
            archive_du_mois(SorteDePieceProduite::Bulletins, &etiq, ".pdf"),
            archive_du_mois(SorteDePieceProduite::CertificatsCs, &etiq, ".pdf"),
            archive_du_mois(SorteDePieceProduite::CertificatsCs, &etiq, "_recapitulatif.txt"),
        ]
        .contains(&nom.to_string());
    if des_documents {
        let envois: Vec<usize> = (0..lignes.len()).filter(|r| lignes[*r].acte() == Acte::Documents && du_mois(&lignes[*r])).collect();
        // LE BULLETIN D'ORIGINE GARDE A COTE DE SON RECTIFICATIF (`Bulletin_<cle>_<Mois>_<N-AAAA>.pdf`, ou `N/AAAA` est le
        // numero rectifie) : la piece du salarie telle que l'a ecrite le dernier envoi ou son bulletin portait ce numero.
        let du_bulletin = match sorte {
            Some((SorteDePieceProduite::Bulletin, reste)) => Some(reste),
            _ => None,
        };
        let garde = du_bulletin.and_then(|r| r.strip_suffix(".pdf")).and_then(|r| r.rsplit_once('_')).and_then(|(tete, n)| {
            let cle = tete.strip_suffix(etiq.as_str())?.strip_suffix('_')?;
            n.split_once('-').filter(|(a, b)| a.chars().all(|c| c.is_ascii_digit()) && b.len() == 4).map(|(a, b)| (cle.to_string(), format!("{}/{}", a, b)))
        });
        if let Some((cle, numero)) = garde {
            let cle = IdSalarie::lire(&cle).map_err(|_| crate::archives::piece_etrangere(nom))?;
            let piece = envois::envoi::chemin_de_la_piece(documents::PieceDuMois::Bulletin, &sortie, &cle, &etiq);
            let gardee = documents::PieceDuMois::BulletinGarde.dossier().sous(&sortie).join(nom);
            for rang in envois.iter().rev() {
                if !refaire_les_documents(ctx, compagnie, mois, &lignes, *rang, false)?.iter().any(|(c, n)| *c == cle && n.as_ref().is_some_and(|n| n.to_string() == numero)) {
                    continue;
                }
                // Cet envoi ne refait que cette piece : ce qu'il ecrirait d'autre n'est pas le dernier etat parti.
                let dossiers = [documents::DossierDuMois::Sorties, documents::DossierDuMois::Envoi].map(|d| d.sous(&sortie));
                let avant = fichiers_dans(&dossiers)?;
                let de_cote = piece.with_extension("pdf.presente");
                let presente = piece.exists();
                if presente {
                    std::fs::rename(&piece, &de_cote).map_err(|e| os(&piece, e))?;
                }
                let fait = refaire_les_documents(ctx, compagnie, mois, &lignes, *rang, true).and_then(|_| std::fs::rename(&piece, &gardee).map_err(|e| os(&piece, e)));
                let nettoye = fichiers_dans(&dossiers).and_then(|apres| apres.into_iter().filter(|f| !avant.contains(f) && *f != gardee).try_for_each(|f| disque::fichiers::effacer(&f)));
                if presente {
                    std::fs::rename(&de_cote, &piece).map_err(|e| os(&de_cote, e))?;
                }
                fait?;
                nettoye?;
                return Ok(gardee);
            }
            return Err(socle::refus!("{} : aucun envoi de documents {} n'a fait partir le bulletin n° {}.", nom, socle::texte::de(&mois.libelle(Graphie::Accentuee)), numero));
        }
        // Du dernier envoi au premier : le fichier est celui que le dernier envoi qui le porte a ecrit.
        for rang in envois.into_iter().rev() {
            refaire_les_documents(ctx, compagnie, mois, &lignes, rang, true)?;
        }
        return trouvee()?
            .ok_or_else(|| socle::refus!("{} : aucun envoi de documents {} ne l'a fait partir.", nom, socle::texte::de(&mois.libelle(Graphie::Accentuee))));
    }
    // LE CONTRAT ET L'AVENANT : la derniere ligne qui les a fait partir.
    let contrat_ou_avenant = match sorte {
        Some((SorteDePieceProduite::Contrat, _)) => Some(documents::PieceDuMois::Contrat),
        Some((SorteDePieceProduite::Avenant, _)) => Some(documents::PieceDuMois::Avenant),
        _ => None,
    };
    if let Some(piece) = contrat_ou_avenant {
        let dossier = piece.dossier().sous(&sortie);
        // L'EXEMPLAIRE CONTRESIGNE : le contrat parti, plus la mention que sa signature a notee (`contresigner`).
        let signe = lignes.iter().rev().filter(|l| l.mois() == Some(le_mois)).flat_map(|l| envois::etats::revenus(l)).find(|r| r.fichier_signe.as_ref() == Some(fichier));
        if let Some(r) = signe {
            let Some(envoye) = envois::releve_signatures::souche_contresignee(&nom) else {
                return Err(socle::refus!("{} : la signature notée ne dit pas quel contrat parti elle signe.", nom));
            };
            let Some(mention) = r.mention.clone().filter(|m| !m.is_empty()) else {
                return Err(socle::refus!("{} : la signature notée ne dit pas la mention de l'artiste ; il ne se refait pas.", nom));
            };
            let Some(code) = r.code.as_ref() else {
                return Err(socle::refus!("{} : la signature notée ne dit pas la demande à laquelle elle répond ; il ne se refait pas.", nom));
            };
            let pdf = dossier.join(nom);
            contresigner(ctx, compagnie, &lignes, code, &dossier.join(format!("{}.pdf", envoye)), &pdf, &mention)?;
            return Ok(pdf);
        }
        let porte = |l: &Ligne| l.signature().is_some_and(|s| s.detail.contrats.iter().any(|c| c.fichier == *fichier));
        if let Some(rang) = lignes.iter().rposition(|l| du_mois(l) && porte(l)) {
            let pdf = dossier.join(nom);
            // Parti par courriel, il a son empreinte : le refait la redonne, ou il ne s'ecrit pas ; imprime, ses clauses le gardent.
            let empreinte = lignes[rang].signature().and_then(|s| s.detail.contrats.iter().find(|c| c.fichier == *fichier)).and_then(|c| c.empreinte.as_ref());
            match empreinte {
                Some(e) => std::fs::write(&pdf, contrat_parti(ctx, compagnie, &lignes, rang, &pdf, e)?).map_err(|e| os(&pdf, e))?,
                None => refaire_le_contrat(ctx, compagnie, &lignes, rang, &pdf, &pdf)?,
            }
            return Ok(pdf);
        }
    }
    if matches!(sorte, Some((SorteDePieceProduite::Amorcage, _))) && recapitulatif_de(nom).is_some() {
        return Err(socle::refus!(
            "{} est la note qui accompagnait les signalements d'amorçage au moment de les déposer : elle n'est pas partie et ne se refait pas ; les signalements partis s'ouvrent, eux.",
            nom
        ));
    }
    // L'AER vient de France Travail : elle ne se refait pas, elle se relit dans `retours/` (l'archive du retour 46) et se
    // range de nouveau comme a sa releve (`routes::documents::ranger_aer_detail`), signee au jour de cette releve.
    if matches!(sorte, Some((SorteDePieceProduite::Aer, _))) {
        let mut archives: Vec<(PathBuf, NomDeFichier)> = Vec::new();
        for p in disque::fichiers::entrees(&ctx.racine.join(envois::retours::RETOURS))?.into_iter().flatten() {
            let n = NomDeFichier::du(&p)?;
            if p.is_file() && n.texte().split('_').any(|x| x == NATURE_AER) {
                archives.push((p, n));
            }
        }
        // Une archive qui ne se lit pas se saute au rangement et se note.
        for (a, n) in archives {
            let n = n.texte();
            // Le nom de l'archive commence par l'instant de sa releve, `AAAAMMJJ-HHMMSS`.
            let (jour, heure) = n
                .get(..15)
                .and_then(|p| p.split_once('-'))
                .ok_or_else(|| erreur(Classe::Illisible, socle::mots!("instant illisible : {}", socle::fichiers::repr(&n))))?;
            let quand = socle::piece::Zone::lue(&[jour, heure].concat(), socle::piece::format::InstantCompact).valeur()
                .ok_or_else(|| erreur(Classe::Illisible, socle::mots!("instant illisible : {}", socle::fichiers::repr(&n))))?;
            let (jour, instant) = instant_de(quand.into())?;
            let ctx_j = contexte_du_jour(ctx, jour)?;
            let fait = socle::temps::pendant(instant, || crate::documents::ranger_aer_detail(&ctx_j, Some(mois), Some(std::slice::from_ref(&a)), false))?;
            for p in &fait.illisibles {
                compagnie::incidents::noter_retour_illisible(&ctx.racine, p)?;
            }
            if let Some(f) = trouvee()? {
                return Ok(f);
            }
        }
        return Err(socle::echec::refus_avec(
            socle::mots!("Cette attestation vient de France Travail : elle ne se refait pas, elle se relit dans ses retours, où aucun retour (nature 46) lisible ne la porte : le fichier a été déplacé, effacé, ou ne se lit pas."),
            socle::echec::Lieu { chemin: Some(envois::retours::RETOURS.to_string()), fichier: Some(fichier.clone().into()), ..Default::default() },
        )
        .reclasser(Classe::Refuse));
    }
    Err(absente())
    })?;
    socle::fichiers::CheminRelatif::sous(&ctx.racine, &refaite)
}

/// Le contexte de la compagnie au jour `jour`, ce jour-la etant aujourd'hui : celui de la route qui a fabrique une piece.
fn contexte_du_jour(ctx: &Contexte, jour: socle::date::Jour) -> R<Contexte> {
    mur::contexte_au_jour(&ctx.racine, jour)
}

/// Le moment d'une heure du journal, et son jour de Paris. Un jour sans heure se refuse.
fn instant_de(quand: InstantOuJour) -> R<(socle::date::Jour, Moment)> {
    let InstantOuJour::Instant(i) = quand else {
        return Err(erreur(Classe::Illisible, socle::mots!("instant illisible : {}", socle::fichiers::repr(&quand.iso()))));
    };
    Ok((i.jour_de_paris(), i))
}

/// LA DSN MENSUELLE QUE DIT LA LIGNE `lignes[rang]`, refaite (`dsn_partie`) au jour ou son fichier a ete ecrit (le journal
/// des ecritures), et ecrite a `cible` si ses octets ont l'empreinte que le journal a notee a son depot.
fn refaire_la_dsn(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, m: &mut Moteur, lignes: &[envois::journal::Ligne], rang: usize, cible: &Path) -> R<()> {
    let l = &lignes[rang];
    let le_mois = l.mois().ok_or_else(|| erreur(Classe::Illisible, "journal : une DSN partie sans son mois".to_string()))?;
    let plusieurs = !ctx.entreprise_du_mois(le_mois).secondaires().is_empty();
    let nic = match (plusieurs, l.etablissement()) {
        (true, Some(n)) => Some(n.clone()),
        (true, None) => Some(ctx.entreprise.nic.exigee(&ctx.entreprise, droit::fiche::CaseEntreprise::Siret)?.clone()),
        (false, _) => None,
    };
    // Un annule-et-remplace : la DSN qu'il remplacait versait-elle a la DGFiP ?
    let mut avant: Vec<(NumeroDOrdre, usize)> = Vec::new();
    for x in m.depots_reels(le_mois, nic.as_ref())? {
        if let Some(r) = lignes.iter().position(|y| *y == x).filter(|r| *r < rang) {
            avant.push((m.ordre_de_la_ligne(le_mois, &x)?, r));
        }
    }
    avant.sort();
    let type_dsn = l.dsn().and_then(|e| e.detail.type_declaration);
    let versait = match avant.last() {
        Some((_, r)) if type_dsn.is_some_and(TypeDeLaDeclaration::remplace) => Some(verse_a_la_dgfip(&dsn_partie(ctx, compagnie, m, lignes, *r, None)?)),
        _ => None,
    };
    let f = dsn_partie(ctx, compagnie, m, lignes, rang, versait)?;
    let octets = declarations::dsn::en_latin1(&f.texte).map_err(|e| e.reclasser(Classe::Illisible))?;
    if l.empreinte() != Some(&Empreinte::des_octets(&octets).courte()) {
        return Err(erreur(
            Classe::Refuse,
            socle::mots!("{} ne se refait pas à l'identique de ce qui est parti : le fichier a été déplacé ou effacé.", NomDeFichier::du(cible)?),
        ));
    }
    if let Some(parent) = cible.parent() {
        std::fs::create_dir_all(parent).map_err(|e| os(parent, e))?;
    }
    std::fs::write(cible, &octets).map_err(|e| os(cible, e))
}

/// QUAND LA PIECE `nom` DE `mois` A ETE ECRITE : le journal des ecritures, sinon l'instant de la ligne `l` qui l'a
/// fait partir ; `(jour, moment, instant ecrit)`.
fn ecrite_a(ctx: &Contexte, mois: Mois, nom: &str, l: &envois::journal::Ligne) -> R<(socle::date::Jour, Moment, Moment)> {
    let quand = match journal_des_ecritures(&ctx.racine)?.remove(&format!("{}/{}", mois, nom)) {
        Some(n) => n.quand.into(),
        None => l.quand(),
    };
    let (jour, instant) = instant_de(quand)?;
    Ok((jour, instant, instant.a_la_seconde()))
}

/// Les paies que la ligne `l` a emportees (`versions`), chacune dans la version sur laquelle elle est partie, vues en
/// `mois`.
fn paies_emportees(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, l: &envois::journal::Ligne) -> R<Vec<Paie>> {
    let ctx_m = ctx.du_mois(mois)?;
    let mut out = Vec::new();
    for v in l.versions().into_iter().flatten() {
        let (cle, numero, version) = (v.salarie.clone(), v.numero.clone(), v.version);
        let o = engagement_de(ctx, mois, &cle, &numero)?;
        out.push(paie_de_la_version(&ctx_m, compagnie, &o, &cle, &numero, mois, version)?);
    }
    Ok(out)
}

/// Les fichiers `ecrits` se gardent s'ils ont l'empreinte que la ligne `l` a notee au depot du premier ; sinon ils
/// s'effacent et le refus le dit : une piece refaite qui ne dit pas ce qui est parti ne se montre pas.
fn garder_si_identique(l: &envois::journal::Ligne, ecrits: &[PathBuf]) -> R<()> {
    let premier = &ecrits[0];
    let ecrit = disque::fichiers::octets(premier).map_err(|e| os(premier, e))?;
    if l.empreinte() == Some(&Empreinte::des_octets(&ecrit).courte()) {
        return Ok(());
    }
    let refus = erreur(
        Classe::Refuse,
        socle::mots!("{} ne se refait pas à l'identique de ce qui est parti : le fichier a été déplacé ou effacé.", NomDeFichier::du(premier)?),
    );
    Err(ecrits.iter().fold(refus, |e, f| disque::fichiers::effacer_apres(e, f)))
}

/// LA DPAE QUE DIT LA LIGNE `l` (`cible` : son enregistrement), refaite par la fonction qui l'a ecrite
/// (`routes::depots::ecrire_la_dpae`) : les embauches qu'elle a emportees, dans leur version, horodatee de l'instant ou
/// elle a ete ecrite, au jour de cet instant. Avec son `.zip` et son recapitulatif ; verifiee par l'empreinte que le
/// journal a notee a son depot. Le journal ne dit pas l'heure d'embauche qu'elle portait, et la case a pu changer depuis :
/// elle se refait a chacune des heures que la compagnie a dites, et a celle du depart ; l'empreinte dit laquelle est partie.
fn refaire_la_dpae(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, l: &envois::journal::Ligne, cible: &Path) -> R<()> {
    let nom = NomDeFichier::du(cible)?;
    let (jour, instant, quand) = ecrite_a(ctx, mois, nom.texte(), l)?;
    let ctx_j = contexte_du_jour(ctx, jour)?;
    let paies = paies_emportees(&ctx_j, compagnie, mois, l)?;
    let retenues: Vec<&Paie> = paies.iter().collect();
    let base = cible.file_stem().ok_or_else(|| erreur(Classe::Illisible, socle::mots!("journal : {} n'est pas un nom de fichier", nom)))?.to_string_lossy().into_owned();
    let recap = cible.with_file_name(format!("{}_recapitulatif.txt", base));
    let zip = cible.with_file_name(format!("{}.zip", nom));
    let mut heures = vec![declarations::dpae::heure_d_embauche(&ctx_j.entreprise)];
    let dites = ctx.entreprise_brute().heure_embauche.as_deref().into_iter().flatten().filter_map(|h| h.valeur);
    for h in dites.chain([declarations::dpae::HEURE_AU_DEPART]) {
        if !heures.contains(&h) {
            heures.push(h);
        }
    }
    let mut refait = Ok(());
    for h in heures {
        socle::temps::pendant(instant, || crate::depots::ecrire_la_dpae(&ctx_j, &retenues, h, cible, &recap, quand))?;
        refait = garder_si_identique(l, &[cible.to_path_buf(), zip.clone(), recap.clone()]);
        if refait.is_ok() {
            break;
        }
    }
    refait
}

/// LE SIGNALEMENT QUE DIT LA LIGNE `l` (amorcage 08, arret 04, reprise 05, fin de contrat 07), refait a `cible` par ce qui
/// l'a ecrit, sous le numero d'ordre que sa ligne porte, constitue le jour ou il a ete ecrit, a l'instant de son ecriture ;
/// verifie par l'empreinte que le journal a notee a son depot. Un annule-et-remplace ne se refait pas : sa ligne ne dit pas
/// ce qu'il remplacait.
fn refaire_le_signalement(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, l: &envois::journal::Ligne, cible: &Path) -> R<()> {
    let nom = NomDeFichier::du(cible)?;
    let manque = |quoi: &str| erreur(Classe::Illisible, socle::mots!("journal : {} sans {}", nom, quoi));
    let detail = l.dsn().map(|e| e.detail.clone()).ok_or_else(|| manque("son signalement"))?;
    let nature = detail.nature_declaration.ok_or_else(|| manque("sa nature"))?;
    let ordre = detail.ordre.ok_or_else(|| manque("son numéro d'ordre"))?;
    if detail.type_declaration.is_some_and(|t| t != TypeDeLaDeclaration::Normale) {
        return Err(erreur(Classe::Refuse, socle::mots!("{} annulait et remplaçait un signalement : il ne se refait pas ; le fichier a été déplacé ou effacé.", nom)));
    }
    let (jour, instant, _) = ecrite_a(ctx, mois, nom.texte(), l)?;
    let ctx_j = contexte_du_jour(ctx, jour)?;
    let premier = || l.versions().and_then(|v| v.first()).map(|v| v.salarie.clone()).ok_or_else(|| manque("le salarié qu'il signale"));
    let refaire = || -> R<()> {
        match nature {
            declarations::amorcage::NATURE => {
                let apres_le_prefixe = match SorteDePieceProduite::du_nom(nom.texte()) {
                    Some((SorteDePieceProduite::Amorcage, reste)) => Some(reste),
                    _ => None,
                };
                let motif = apres_le_prefixe
                    .and_then(|r| r.get(..2))
                    .and_then(droit::nature_declaration::NatureDEvenementDeclencheur::du_code)
                    .ok_or_else(|| manque("le motif de son amorcage"))?;
                let paies = paies_emportees(&ctx_j, compagnie, mois, l)?;
                let paie = paies.first().ok_or_else(|| erreur(Classe::Illisible, socle::mots!("journal : {} n'emporte aucun engagement", nom)))?;
                let options = declarations::amorcage::Options {
                    motif,
                    type_declaration: TypeDeLaDeclaration::Normale,
                    ordre,
                    remplace: None,
                    mode: Mode::Reel,
                    date_constitution: Some(jour),
                };
                // Refait a l'identique de ce qui est parti : sa note au journal des ecritures, trace comprise, reste celle
                // de sa premiere ecriture.
                let (texte, _) = declarations::amorcage::generer(&ctx_j, compagnie, paie, &options, &envois::journal::lu(&ctx.racine).map(|j| j.departs)?).map_err(|e| e.en_classe(Classe::Illisible))?;
                declarations::dsn::ecrire(&texte, cible).map_err(|e| e.reclasser(Classe::Illisible))
            }
            declarations::fctu::NATURE => {
                let charge = crate::imprevus::ChargeFinContratSignaler::refait(mois, premier()?, ordre, jour);
                crate::imprevus::signaler_la_fin(&ctx_j, compagnie, &charge, true, crate::imprevus::OrdreDuSignalement::Dit(ordre)).map(|_| ())
            }
            n => {
                // L'arret tel qu'il etait a l'ecriture : celui de ses etats d'alors que l'empreinte reconnait.
                let premier = premier()?;
                let evenement = detail.evenement.ok_or_else(|| manque("l'événement qu'il signale"))?;
                let dernier = crate::imprevus::dernier_jour_saisi(&ctx_j, &premier, evenement)?;
                let nature = crate::imprevus::NatureSignalement::de(n).ok_or_else(|| {
                    erreur(Classe::Illisible, socle::mots!("La nature de signalement {} n'est ni un arrêt (04) ni une reprise (05).", n))
                })?;
                let charge = crate::imprevus::ChargeArretSignaler::refait(premier.clone(), dernier, nature, ordre, jour);
                let mut rendu = Ok(());
                for a in crate::imprevus::etats_d_alors(&ctx_j, &premier, &dernier, compagnie::maintenant())? {
                    crate::imprevus::signaler_l_arret(&ctx_j, compagnie, &charge, Some(&a), crate::imprevus::OrdreDuSignalement::Dit(ordre))?;
                    rendu = garder_si_identique(l, &[cible.to_path_buf()]);
                    // Un etat d'alors qui ne redonne pas l'empreinte : le suivant s'essaie ; le dernier refus est rendu.
                    if matches!(rendu, Ok(())) {
                        break;
                    }
                }
                rendu
            }
        }
    };
    socle::temps::pendant(instant, refaire)?;
    garder_si_identique(l, &[cible.to_path_buf()])
}

/// L'EXEMPLAIRE CONTRESIGNE `signe` DU CONTRAT (OU DE L'AVENANT) `envoye` QU'A FAIT PARTIR LA DEMANDE DE SIGNATURE `code` :
/// le PDF parti, octet pour octet (l'empreinte que la demande a notee), plus la mention de l'artiste dans sa case, par une
/// mise a jour incrementale (`fabrique_pdf::marquage::contresigner`). On ne contresigne que ce qui est parti : le PDF se
/// lit ou il est ; s'il manque ou a change, il se refait (`refaire_le_contrat`) et doit redonner l'empreinte notee, sinon
/// refus. Le fichier `envoye` n'est jamais reecrit.
pub(crate) fn contresigner(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, lignes: &[envois::journal::Ligne], code: &documents::fiche_questionnaire::CodeDeDemande, envoye: &Path, signe: &Path, mention: &str,
) -> R<()> {
    let nom = NomDeFichier::du(envoye)?;
    let entree = |l: &envois::journal::Ligne| l.signature().and_then(|s| s.detail.contrats.iter().find(|c| c.fichier == nom && c.code.as_ref() == Some(code)).cloned());
    let Some(rang) = lignes.iter().rposition(|l| entree(l).is_some()) else {
        return Err(socle::refus!("{} : aucune demande de signature ne porte le code {}.", nom, code));
    };
    let Some(empreinte) = entree(&lignes[rang]).and_then(|c| c.empreinte) else {
        return Err(socle::refus!("{} est parti sans son empreinte : rien ne dit que c'est lui qu'on contresigne. Relancer la demande de signature.", nom));
    };
    let octets = contrat_parti(ctx, compagnie, lignes, rang, envoye, &empreinte)?;
    let contresigne = fabrique_pdf::marquage::contresigner(&octets, mention).map_err(|r| documents::fabrique::echec(r).reformuler(|p| format!("{} : {}", nom, p)))?;
    if let Some(parent) = signe.parent() {
        std::fs::create_dir_all(parent).map_err(|e| os(parent, e))?;
    }
    std::fs::write(signe, contresigne).map_err(|e| os(signe, e))
}

/// LES OCTETS DU CONTRAT (OU DE L'AVENANT) `envoye` TELS QU'ILS SONT PARTIS, d'empreinte `empreinte` (notee par la
/// demande de signature `lignes[rang]`) : le fichier, s'il a cette empreinte ; sinon refait a cote, par la ligne qui
/// l'a ecrit (celle-ci, ou une plus ancienne qui a fait partir les memes octets : la relance d'un avenant reprend le
/// PDF parti). Refus quand rien ne redonne l'empreinte. Le fichier `envoye` n'est pas reecrit.
fn contrat_parti(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, lignes: &[envois::journal::Ligne], rang: usize, envoye: &Path, empreinte: &EmpreinteCourte) -> R<Vec<u8>> {
    match disque::fichiers::octets(envoye) {
        Ok(o) if Empreinte::des_octets(&o).courte() == *empreinte => return Ok(o),
        // Le fichier a change, ou n'est plus la : il se refait.
        Ok(_change) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(os(envoye, e)),
    }
    let nom = NomDeFichier::du(envoye)?;
    let refait = envoye.with_extension("pdf.refait");
    let a_empreinte = |l: &envois::journal::Ligne| l.signature().is_some_and(|s| s.detail.contrats.iter().any(|c| c.fichier == nom && c.empreinte.as_ref() == Some(empreinte)));
    for r in (0..=rang).rev().filter(|r| a_empreinte(&lignes[*r])) {
        let o = match refaire_le_contrat(ctx, compagnie, lignes, r, envoye, &refait).and_then(|_| disque::fichiers::octets(&refait).map_err(|e| os(&refait, e))) {
            Ok(o) => {
                disque::fichiers::effacer(&refait)?;
                o
            }
            Err(e) => return Err(disque::fichiers::effacer_apres(e, &refait)),
        };
        if Empreinte::des_octets(&o).courte() == *empreinte {
            return Ok(o);
        }
    }
    Err(erreur(Classe::Refuse, socle::mots!("{} ne se refait pas à l'identique de ce qui est parti : le fichier parti a été déplacé ou effacé.", nom)))
}

/// LE CONTRAT OU L'AVENANT `pdf` QU'A FAIT PARTIR LA LIGNE `lignes[rang]` (une demande de signature ou une impression),
/// ecrit a `vers`. Il est
/// refait par ce qui l'a ecrit (`documents::contrat::description`, `ecrire_avenant`) :
/// chaque contrat dans la version de l'engagement que la ligne a emportee, avec le modele fige a son depart
/// (`modeles_contrat::du_contrat_parti`), au jour et a l'heure de son depart ; un contrat
/// qui en remplacait un autre le dit en tete, d'apres le contrat parti avant lui ; un avenant cite ce que sa ligne a
/// note (articles modifies, effet), date du contrat qu'il modifie. Verifie par les clauses que la ligne a notees de chaque
/// contrat : la piece refaite qui ne les redit pas s'efface et se refuse.
pub(crate) fn refaire_le_contrat(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, lignes: &[envois::journal::Ligne], rang: usize, pdf: &Path, vers: &Path) -> R<()> {
    let l = &lignes[rang];
    let nom = NomDeFichier::du(pdf)?;
    let (jour, instant) = instant_de(l.quand())?;
    let ctx_j = contexte_du_jour(ctx, jour)?;
    // Ce qui etait parti avant cette ligne : le contrat qu'un avenant modifie, ou qu'un contrat refait remplace.
    let avant = envois::journal::departs_des_lignes(&lignes[..rang]);
    let contrats: Vec<&envois::journal::ContratParti> = l.signature().into_iter().flat_map(|s| s.detail.contrats.iter().filter(|c| c.fichier == nom)).collect();
    let mut paies: Vec<Paie> = Vec::new();
    for c in &contrats {
        let numero = c.numero.clone().ok_or_else(|| erreur(Classe::Illisible, socle::mots!("journal : un contrat de {} est parti sans numéro", nom)))?;
        let (cle, mois_c) = (c.salarie.clone(), c.mois);
        let version = l
            .versions()
            .into_iter()
            .flatten()
            .find(|v| v.salarie == c.salarie && c.numero.as_ref() == Some(&v.numero))
            .map(|v| v.version)
            .ok_or_else(|| erreur(Classe::Illisible, socle::mots!("journal : le contrat {} est parti sans sa version", numero)))?;
        let o = engagement_de(&ctx_j, mois_c, &cle, &numero)?;
        // Un avenant part au mois du contrat qu'il modifie ; la version qu'il emporte se lit au mois de ses dates
        // (`engagement::etats::mois_de_la_version`), comme a son ecriture (`signature::avenant_ecrit`).
        let v = o.brut.version(version).ok_or_else(|| erreur(Classe::Illisible, socle::mots!("{} : le contrat {} n'a pas de version {}.", cle, numero, version)))?;
        let mois_v = engagement::etats::mois_de_la_version(&o, v, mois_c, &ctx_j.lu.catalogues)?;
        paies.push(paie_de_la_version(&ctx_j.du_mois(mois_v)?, compagnie, &o, &cle, &numero, mois_v, version)?);
    }
    let (Some(premier), Some(p0)) = (contrats.first(), paies.first()) else {
        return Err(erreur(Classe::Illisible, socle::mots!("journal : aucun contrat ne part dans {}", nom)));
    };
    let ent = documents::avenant::ent_du_mois(&ctx_j, premier.mois);
    let pages = documents::contrat::Pages::du_depart(premier.pages);
    let ecrire = || -> R<()> {
        let numero_av = match premier.piece() {
            envois::journal::PieceDuContrat::Contrat => None,
            envois::journal::PieceDuContrat::Avenant(n) => Some(n),
            envois::journal::PieceDuContrat::AvenantSansNumero => return Err(erreur(Classe::Illisible, socle::mots!("journal : {} sans numéro d'avenant", nom))),
        };
        if let Some(numero_av) = numero_av {
            // Le contrat qu'il modifie : parti avant lui, avec son modele fige ; ou signe hors du logiciel (`ailleurs`),
            // date de son premier jour, avec le modele que son engagement suit.
            let (date_contrat, modele) = if premier.ailleurs {
                (premier.contrat.debut(), crate::modeles_contrat::du_contrat(&ctx_j, p0)?)
            } else {
                let pas_parti = || erreur(Classe::Illisible, socle::mots!("journal : {} modifie un contrat qui n'est pas parti avant lui", nom));
                let parti = envois::etats::contrat_parti(&lignes[..rang], &avant, &premier.salarie, premier.numero.as_ref()).ok_or_else(pas_parti)?;
                let numero = premier.numero.as_ref().ok_or_else(pas_parti)?;
                let date = engagement::etats::date_du_contrat(avant.papiers(&premier.salarie, numero)).ok_or_else(pas_parti)?;
                (date, crate::modeles_contrat::du_contrat_parti(&ctx_j, parti.modele.as_ref(), p0)?)
            };
            let modifs = crate::gestes::signature::pour_la_piece(premier.modifications.as_deref().ok_or_else(|| erreur(Classe::Illisible, socle::mots!("journal : {} sans les articles qu'il modifie", nom)))?);
            let effet = premier.effet.ok_or_else(|| erreur(Classe::Illisible, socle::mots!("journal : {} sans sa date d'effet", nom)))?;
            // Refait sous son numero (`_remplace`), il annule l'avenant du meme numero parti avant lui.
            let remplace = if nom.texte().strip_suffix("remplace.pdf").is_some_and(|b| b.ends_with('_')) {
                let pas_parti = || erreur(Classe::Illisible, socle::mots!("journal : {} remplace un avenant qui n'est pas parti avant lui", nom));
                let numero = premier.numero.as_ref().ok_or_else(pas_parti)?;
                let refait = avant.papiers(&premier.salarie, numero).iter().rev().find(|x| x.avenant == Some(numero_av)).ok_or_else(pas_parti)?;
                Some(refait.le.jour())
            } else {
                None
            };
            return documents::contrat::ecrire_avenant(&ctx_j, p0, &ent, vers, &modifs, numero_av, date_contrat, effet, jour, &modele, premier.ailleurs, remplace, pages);
        }
        let mut remplacements: Vec<((IdSalarie, socle::date::Jour, NumeroContrat), (String, socle::date::Jour))> = Vec::new();
        if nom.texte().strip_suffix("remplace.pdf").is_some_and(|b| b.ends_with('_')) {
            for c in &contrats {
                let parti = envois::etats::contrat_parti(&lignes[..rang], &avant, &c.salarie, c.numero.as_ref())
                    .ok_or_else(|| erreur(Classe::Illisible, socle::mots!("journal : {} remplace un contrat qui n'est pas parti avant lui", nom)))?;
                let numero = match &parti.numero {
                    Some(n) => n.to_string(),
                    None => SANS_NUMERO.to_string(),
                };
                let le_sien = c.numero.as_ref().ok_or_else(|| erreur(Classe::Illisible, socle::mots!("journal : un contrat de {} est parti sans numéro", nom)))?;
                let date = engagement::etats::date_du_contrat(avant.papiers(&c.salarie, le_sien))
                    .ok_or_else(|| erreur(Classe::Illisible, socle::mots!("journal : {} remplace un contrat qui n'est pas parti avant lui", nom)))?;
                remplacements.push(((c.salarie.clone(), c.contrat.debut(), le_sien.clone()), (numero, date)));
            }
        }
        // Chaque contrat avec le modele qu'il suivait a son depart.
        let mut modeles = Vec::new();
        for (c, p) in contrats.iter().zip(&paies) {
            modeles.push(crate::modeles_contrat::du_contrat_parti(&ctx_j, c.modele.as_ref(), p)?);
        }
        let notees: Vec<_> = contrats.iter().map(|c| c.clauses.iter().flatten().map(|(k, v)| (*k, v.clone())).collect()).collect();
        documents::fabrique::ecrire_pdf(&documents::contrat::description(&ctx_j, &paies, &modeles, &ent, &remplacements, &notees, pages)?, vers)
    };
    socle::temps::pendant(instant, ecrire)?;
    let mut pareils = Ok(true);
    for (c, p) in contrats.iter().zip(&paies) {
        if let (Some(cl), Ok(true)) = (&c.clauses, &pareils) {
            // La remuneration du papier est celle que ses clauses notent (`documents::contrat::remuneration_du_papier`).
            let sauf_la_remuneration = |m: &std::collections::BTreeMap<droit::marqueurs::Marqueur, Option<String>>| m.iter().filter(|(k, _)| !documents::contrat::REMUNERATION_NOTEE.contains(k)).map(|(k, v)| (*k, v.clone())).collect::<Vec<_>>();
            pareils = crate::gestes::signature::clauses_du_contrat(&ctx_j, p, &ent).map(|refaites| sauf_la_remuneration(&refaites) == sauf_la_remuneration(cl));
        }
    }
    match pareils {
        Ok(true) => Ok(()),
        Ok(false) => Err(disque::fichiers::effacer_apres(
            erreur(Classe::Refuse, socle::mots!("{} ne se refait pas à l'identique de ce qui est parti : le fichier a été déplacé ou effacé.", nom)),
            vers,
        )),
        Err(e) => Err(disque::fichiers::effacer_apres(e, vers)),
    }
}

/// Le nom d'une archive de retour d'AER : `<instant>_nature46_…`, la nature 46 de France Travail.
const NATURE_AER: &str = "nature46";

/// La base d'un recapitulatif (`<base>_recapitulatif.txt`), si `nom` en est un.
fn recapitulatif_de(nom: &str) -> Option<&str> {
    nom.strip_suffix("recapitulatif.txt")?.strip_suffix('_')
}

/// Ce que la tete d'un contrat qui en remplace un autre dit du contrat parti avant lui quand celui-ci n'avait pas de
/// numero (signe hors du logiciel).
const SANS_NUMERO: &str = "(sans numéro)";

/// La paie ecrite de `mois` que porte la version de l'engagement `o` dont le bulletin a le numero `numero`.
fn paie_ecrite_au_bulletin(racine: &Path, o: &engagement::stock::Objet, mois: Mois, numero: &NumeroDeBulletin) -> R<Option<engagement::paie_ecrite::PaieEcrite>> {
    Ok(engagement::paies::ecrites(racine, o, mois)?.into_iter().find(|p| p.bulletin.as_ref() == Some(numero)))
}

/// LES DOCUMENTS QU'A FAIT PARTIR LA LIGNE `lignes[rang]` (un envoi aux salaries de `mois`), refaits tels qu'ils sont
/// partis : chaque engagement du mois dans la version sur laquelle ses derniers documents etaient partis a ce moment-la
/// (`engagement::etats::paie_partie`), sous les numeros que cette version porte ; le rectificatif d'une paie refaite,
/// avec l'ecart au bulletin parti avant lui quand la DSN du mois ne se refaisait plus ; au jour et a l'heure de l'envoi.
/// Seuls les fichiers qui manquent s'ecrivent, et aucun si `ecrire` est faux. Rend, pour chaque paie de l'envoi, le
/// salarie et le numero de son bulletin.
fn refaire_les_documents(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, lignes: &[envois::journal::Ligne], rang: usize, ecrire: bool) -> R<Vec<(IdSalarie, Option<NumeroDeBulletin>)>> {
    let l = &lignes[rang];
    let (jour, instant) = instant_de(l.quand())?;
    let cles: Vec<IdSalarie> = l.documents().ok_or_else(|| erreur(Classe::Illisible, "journal : la ligne n'est pas un envoi de documents".to_string()))?.detail.salaries.iter().map(|s| s.cle.clone()).collect();
    let refaire = || -> R<Vec<(IdSalarie, Option<NumeroDeBulletin>)>> {
        let ctx = contexte_du_jour(ctx, jour)?.du_mois(mois)?;
        let jusqu_a = envois::journal::departs_des_lignes(&lignes[..=rang]);
        let avant = envois::journal::departs_des_lignes(&lignes[..rang]);
        let clos = regularisations::se_corrige_ailleurs(&ctx, &avant, mois)?;
        let mut paies: Vec<Paie> = Vec::new();
        let mut numeros: Vec<Option<NumeroDeBulletin>> = Vec::new();
        let mut premiers_ce: Vec<Option<NumeroDeCertificat>> = Vec::new();
        let mut rectificatifs: HashMap<usize, documents::bulletin::Rectificatif> = HashMap::new();
        for e in engagement::etats::tels_qu_ecrits(&ctx, mois, &envois::journal::lu(&ctx.racine).map(|j| j.departs)?)? {
            let Some(v) = e.valide() else { continue };
            let p = match engagement::etats::paie_partie(&ctx, compagnie, v.objet(), &jusqu_a, mois) {
                // Celle d'un salarie que l'envoi ne nomme pas, et qui ne se lit plus, ne ferme pas les autres.
                Err(e) if e.classe == Some(Classe::PaiePartieIllisible) && !v.objet().carte().salarie.as_ref().is_some_and(|s| cles.contains(s)) => continue,
                lue => lue?,
            };
            let Some(p) = p else { continue };
            let ecrite = match p.numero_bulletin.as_ref() {
                Some(n) => paie_ecrite_au_bulletin(&ctx.racine, v.objet(), mois, n)?,
                None => None,
            };
            if let Some(r) = ecrite.as_ref().and_then(|x| x.rectifie.as_ref()) {
                let parti = if clos { engagement::etats::paie_partie(&ctx, compagnie, v.objet(), &avant, mois)? } else { None };
                let ecart = match parti {
                    Some(parti) => Some(ecart_avec_le_bulletin_parti(&ctx, compagnie, v, &avant, mois, &p, &parti)?),
                    None => None,
                };
                rectificatifs.insert(paies.len(), documents::bulletin::Rectificatif { rectifie: r.clone(), mois_origine: mois, ecart });
            }
            numeros.push(if p.sans_paie() { None } else { p.numero_bulletin.clone() });
            premiers_ce.push(ecrite.as_ref().and_then(|x| x.ce));
            paies.push(p);
        }
        let (mut pour_cs, _) = crate::dossier_salarie::certificats_dus(&ctx, &paies)?;
        // Dans l'ordre des salaries de l'envoi ; un salarie que l'envoi ne nomme pas vient apres eux.
        pour_cs.sort_by_key(|(cle, _, _)| (cles.iter().position(|c| c == cle).is_none(), cles.iter().position(|c| c == cle)));
        let mut certificats: Vec<(usize, &ContratDuCertificat, NumeroDeCertificat)> = Vec::new();
        for (cle, debut, pc) in &pour_cs {
            let Some(pc) = pc else { continue };
            let Some(i) = (0..paies.len()).find(|i| cle_de(&paies[*i]) == *cle && paies[*i].engagement.contrat().debut() == *debut) else { continue };
            if let Some(n) = premiers_ce[i] {
                certificats.push((i, pc, n));
            }
        }
        let ent = ctx.pour_un_modele(&ctx.entreprise_du_mois(mois));
        let impression = Impression { compagnie, paies: &paies, numeros: &numeros, rectificatifs: &rectificatifs, certificats: &certificats };
        if ecrire {
            // Dans les sorties du mois, par leur porte : `piece_partie` ne refait rien dans une annee close.
            documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?.ecrire(|sortie| imprimer(&ctx, mois, sortie, &ent, &impression, &cles, true))?;
        }
        Ok(paies.iter().zip(&numeros).map(|(p, n)| (cle_de(p), n.clone())).collect())
    };
    socle::temps::pendant(instant, refaire)
}

/// LES COMMUNES DES PAIES `paies` QUI DOIVENT LE VERSEMENT MOBILITE ET QUE LA TABLE DE L'URSSAF N'A PAS
/// (`droit::bareme::commune_sans_versement_mobilite`), chacune une fois : rien n'est du, et une commune fausse se verrait ici.
fn communes_sans_versement_mobilite(ctx: &Contexte, paies: &[Paie]) -> R<Vec<Avis>> {
    let mut communes = std::collections::BTreeSet::new();
    for p in paies.iter().filter(|p| !p.sans_paie()) {
        // Une information ne ferme pas la DSN : la paie dont la commune ne se lit pas n'en dit rien ici.
        let sienne = engagement::calcul::pile_de_la_paie(ctx, p)
            .and_then(|pile| droit::bareme::commune_sans_versement_mobilite(&pile, &p.engagement.periode_payee()?.fin()));
        communes.extend(de_cote(sienne)?.flatten());
    }
    let selon = &droit::regles::regles()?.effectifs.versement_mobilite.source;
    communes
        .into_iter()
        .map(|code| {
            let nom = match droit::communes::du_code_insee(&code)? {
                Some(c) => format!("{} ({})", c.nom, code),
                None => code.to_string(),
            };
            Ok(Avis::info(dit!("Aucun versement mobilité à {} : la commune n'est pas dans la table de l'Urssaf.", nom), selon)
                .en_detail(detail!("Si ce n'est pas la bonne commune, corrigez l'adresse dans {}.", droit::page!(Employeur))))
        })
        .collect()
}

/// LE TAUX DE PAS DES PAIES QUI PARTENT : une phrase par salarie dont une paie n'a pas de taux transmis par la DGFiP qui
/// vaille le jour de son paiement. Elle prend alors le taux non personnalise de la grille : « Lorsque le débiteur ne dispose
/// pas d'un taux calculé par l'administration fiscale [...] il est appliqué un taux proportionnel » (CGI, art. 204 H, III,
/// 1, `atelier/reference/sources/code-general-des-impots/xml/204_H.xml` l. 126). Se dit au depot de la DSN et a la
/// production des bulletins, pour ces paies-la seulement.
fn sans_taux_recu<'a>(ctx: &Contexte, paies: impl Iterator<Item = &'a Paie>) -> R<Vec<Avis>> {
    let textes = droit::avis::textes()?;
    let mut lignes: Vec<Avis> = Vec::new();
    // La paie dit le taux qu'elle a pris (`Paie::pas`, ecrit a la validation) : un autre type que « 01 » (taux transmis
    // par la DGFiP, S21.G00.50.007) est la grille.
    for p in paies.filter(|p| p.pas.as_ref().is_some_and(|v| !v.type_taux.is_some_and(droit::type_taux_pas::TypeDeTauxPas::transmis))) {
        let paye_le = p.engagement.date_du_versement()?;
        let pourquoi = droit::pas::avertissements(ctx, Some(&[p.salarie.id.clone()]), Some(paye_le), Some(p.engagement.mois))?;
        let demande: String = compagnie::amorcage_demande::en_cours(ctx, &cle_de(p))?
            .map(|d| format!(" ; taux demandé le {}, réponse attendue au plus tard le {}", d.quand.jj_mm_aaaa(), d.avant.jj_mm_aaaa()))
            .into_iter()
            .collect();
        // UN TAUX ARRIVE APRES QUE LA PAIE EST PARTIE (ses documents), avant son paiement : rien ne dit qu'aucun taux ne
        // valait. La paie garde la grille, sans regularisation : « Aucune régularisation ne doit être effectuée par le
        // débiteur en raison de la réception pour la première fois d'un taux personnalisé alors qu'il a, jusque-là,
        // régulièrement appliqué les grilles de taux par défaut. Le taux personnalisé ne s'applique que pour l'avenir »
        // (BOI-IR-PAS-30-10-50, § 20, `atelier/reference/sources/bofip/BOI-IR-PAS-30-10-50-20190227.html`).
        let l = match pourquoi.first() {
            Some(x) => Avis::avertir(dit!("{}{} : sa paie prend le taux non personnalisé.", x, demande), &textes.taux_par_defaut),
            None => Avis::avertir(
                dit!("{} : son taux d'impôt est arrivé après le départ de sa paie. Il vaut pour les suivantes.", ctx.nomme(&cle_de(p))),
                &textes.taux_recu_apres,
            ),
        };
        if !lignes.contains(&l) {
            lignes.push(l);
        }
    }
    Ok(lignes)
}
