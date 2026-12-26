//! Les signalements d'evenements, dans la version de la norme NEODeS que leur jour de
//! constitution appelle (`norme::du_signalement`) :
//! la nature 04 (arret de travail) et la nature 05 (reprise suite a arret).
//!
//! Un signalement ne porte ni paie, ni cotisation : un individu, un contrat,
//! un evenement. Chaque rubrique ecrite ici est une rubrique que le tableau
//! des usages admet pour la nature produite. Les refus de la norme
//! (`SignalementImpossible`) gardent leurs phrases ; les autres refus (fiche
//! introuvable, valeur absente, usage ou format hors norme) sont
//! `Echec::Autre`.

use droit::avis::Avis;
use droit::fiche::Lue as _;
use droit::{detail, dit};

use droit::contexte::{aujourdhui, Contexte};
use socle::date::Jour;
use crate::dsn::{self, Arret, Fichier, LOGICIEL, VERSION};
use socle::fichiers::repr;
use droit::nature_declaration::NatureDeLaDeclaration;
use droit::natures::{IdentifiantDeDeclaration, NumeroDOrdre};
use droit::type_declaration::TypeDeLaDeclaration;

/// LA NATURE D'UN SIGNALEMENT QUE CE MODULE ECRIT (S20.G00.05.001) : l'arret de travail (04), la reprise (05). Son code
/// est celui de sa nature dans la liste de la norme (`nature`) ; elle s'ecrit et se lit par lui.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NatureSignalement {
    Arret,
    Reprise,
}

impl NatureSignalement {
    /// Les deux, dans l'ordre de leurs codes (celui de `Ord`).
    pub const TOUS: [NatureSignalement; 2] = [NatureSignalement::Arret, NatureSignalement::Reprise];

    /// Sa nature dans la liste de la norme.
    pub fn nature(self) -> NatureDeLaDeclaration {
        match self {
            NatureSignalement::Arret => NatureDeLaDeclaration::SignalementArret,
            NatureSignalement::Reprise => NatureDeLaDeclaration::SignalementReprise,
        }
    }

    /// Celle de cette nature de la norme, si ce module l'ecrit.
    pub fn de(n: NatureDeLaDeclaration) -> Option<NatureSignalement> {
        NatureSignalement::TOUS.into_iter().find(|s| s.nature() == n)
    }
}

/// LA NATURE D'UN SIGNALEMENT EST UNE LISTE QU'UNE CHARGE LIT : son code est celui qu'elle ecrit (`04`, `05`).
impl socle::liste::ListeFermee for NatureSignalement {
    const TOUTES: &'static [NatureSignalement] = &NatureSignalement::TOUS;

    fn code(&self) -> socle::echec::R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> socle::echec::R<&'static str> {
        Ok(match self {
            NatureSignalement::Arret => "Arrêt",
            NatureSignalement::Reprise => "Reprise",
        })
    }
}

impl serde::Serialize for NatureSignalement {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.nature().serialize(s)
    }
}

impl<'de> serde::Deserialize<'de> for NatureSignalement {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let n = NatureDeLaDeclaration::deserialize(d)?;
        NatureSignalement::de(n).ok_or_else(|| {
            serde::de::Error::custom(format!("La nature de signalement {} n'est ni un arrêt (04) ni une reprise (05).", n))
        })
    }
}

/// Un refus : `Impossible` est `SignalementImpossible`, `Autre` le reste (le refus d'un signalement, `fctu::Echec`).
pub use crate::fctu::Echec;

type R<T> = Result<T, Echec>;

fn impossible<T>(refus: socle::echec::Echec) -> R<T> {
    Err(Echec::impossible(refus))
}

/// L'arret est-il subroge ? Son code de subrogation est le « oui » de la norme (S21.G00.60.004).
pub fn avec_subrogation(a: &Arret) -> socle::echec::R<bool> {
    Ok(a.saisi.subrogation == Some(droit::arrets::SubrogationDeLArret::Oui))
}

/// Ce que la norme refuse (`Echec::Impossible`) ; rend les avertissements.
pub fn verifier(a: &Arret, nature: NatureSignalement, constitution: Option<&Jour>) -> R<Vec<Avis>> {
    let textes = droit::avis::textes()?;
    let v = &a.saisi;
    let bloc = droit::arrets::bloc_60()?;
    let motif = match bloc.motifs_arret.code(v.motif) {
        Some(m) => m.clone(),
        None => {
            return impossible(socle::refus!(
                "Motif d'arrêt {} inconnu de la norme : choisissez-le dans la liste.",
                repr(v.motif.code())
            ))
        }
    };
    let m_s = v.motif;
    let libelle = motif.libelle.clone();

    if motif.annulation == Some(true) {
        return impossible(
            socle::refus!("Un signalement d'arrêt ou de reprise ne s'annule pas : il se remplace (même salarié, même contrat, type 03, et l'identifiant du dernier envoi validé).")
                .selon(&textes.arret_signale_a_tort),
        );
    }
    if motif.temps_partiel_therapeutique == Some(true) {
        return impossible(socle::refus!(
            "Le motif {} (temps partiel thérapeutique) ne se signale pas : il se \
déclare dans la DSN du mois, et le logiciel ne l'écrit pas.",
            m_s
        ).selon(&textes.temps_partiel_therapeutique));
    }
    if motif.reserve == Some(true) {
        return impossible(socle::refus!(
            "Le motif {} est une valeur de réserve de la norme : elle n'a pas encore de sens déclaré.",
            m_s
        ));
    }

    let travaille = v.dernier_jour_travaille;
    let debut = v.debut;
    let fin_prev = v.fin_previsionnelle;
    let debut_contrat = v.contrat_debut;
    let (accident, subrogation, reprise, reprise_motif) = (v.date_accident, v.subrogation, v.reprise, v.reprise_motif);

    // Le dernier jour travaille est la veille du debut prescrit, ou ce jour meme quand il a ete travaille
    // (S21.G00.60.002) : un arret ne commence pas avant un jour travaille.
    if debut < travaille {
        return impossible(socle::refus!(
            "Début de l'arrêt ({}) avant le dernier jour travaillé ({}) : corriger l'une des deux dates. L'arrêt commence le \
jour que l'avis prescrit, le dernier jour travaillé est la veille ou ce jour même.",
            debut.jj_mm_aaaa(),
            travaille.jj_mm_aaaa()
        ).selon(&textes.debut_d_un_arret));
    }
    if debut > fin_prev {
        return impossible(socle::refus!(
            "Début de l'arrêt ({}) après sa fin prescrite ({}) : corriger l'une des deux dates de l'avis.",
            debut.jj_mm_aaaa(),
            fin_prev.jj_mm_aaaa()
        ).selon(&textes.fin_d_un_arret));
    }
    let dernier = engagement::imprevus::dernier_jour_declare(v)?;
    if dernier > fin_prev {
        return impossible(socle::refus!(
            "Dernier jour travaillé ({}) postérieur à la fin prévisionnelle de l'arrêt ({}).",
            dernier.jj_mm_aaaa(),
            v.fin_previsionnelle.jj_mm_aaaa()
        ).selon(&textes.arret_apres_le_dernier_jour));
    }
    if dernier < debut_contrat {
        return impossible(socle::refus!(
            "Dernier jour travaillé ({}) antérieur au début du contrat ({}). Ce n'est pas ce \
contrat-là qui est suspendu.",
            dernier.jj_mm_aaaa(),
            v.contrat_debut.jj_mm_aaaa()
        ).selon(&textes.arret_pendant_le_contrat));
    }

    if motif.date_accident == Some(true) {
        let Some(accident) = accident else {
            return impossible(socle::refus!(
                "Motif {} ({}) : dites la date de l'accident ou de la première constatation.",
                m_s, libelle
            ).selon(&textes.date_d_un_accident));
        };
        if accident < debut_contrat {
            return impossible(socle::refus!(
                "Date de l'accident ({}) antérieure au début du contrat ({}).",
                accident.jj_mm_aaaa(),
                v.contrat_debut.jj_mm_aaaa()
            ).selon(&textes.accident_pendant_le_contrat));
        }
    } else if accident.is_some() {
        return impossible(socle::refus!(
            "Motif {} ({}) : il n'a pas de date d'accident. Elle ne se dit que \
pour un accident de trajet, un accident du travail ou une maladie professionnelle.",
            m_s, libelle
        ).selon(&textes.date_d_un_accident));
    }

    if nature == NatureSignalement::Arret {
        let Some(subrogation) = subrogation else {
            return impossible(
                socle::refus!("Dites si la compagnie touche les indemnités journalières à la place du salarié (subrogation) : oui l'engage à maintenir le salaire.")
                    .selon(&textes.subrogation),
            );
        };
        let subs = &bloc.subrogation.codes;
        if bloc.subrogation.code(subrogation).is_none() {
            let liste: Vec<String> = subs
                .iter()
                .map(|c| format!("{} ({})", c.code, c.libelle))
                .collect();
            return impossible(socle::refus!(
                "Subrogation {} : la norme ne connaît que {}.",
                repr(subrogation.code()),
                liste.join(", ")
            ));
        }
        // Sa fin ne precede pas son debut (CCH-12) : une periode ne s'ecrit pas a l'envers.
        if avec_subrogation(a)? {
            if v.periode_de_subrogation.is_none() {
                return impossible(socle::refus!("Subrogation demandée : dites son début et sa fin.").selon(&textes.dates_de_la_subrogation));
            }
        } else if v.periode_de_subrogation.is_some() {
            return impossible(socle::refus!("Sans subrogation, elle n'a ni début ni fin : effacez ses dates.").selon(&textes.dates_de_la_subrogation));
        }
    }

    if let Some(rep) = reprise {
        if rep < dernier || rep < debut_contrat {
            return impossible(socle::refus!(
                "Date de reprise ({}) antérieure au dernier jour travaillé ({}) ou au début du contrat ({}).",
                rep.jj_mm_aaaa(),
                dernier.jj_mm_aaaa(),
                v.contrat_debut.jj_mm_aaaa()
            ).selon(&textes.date_de_la_reprise));
        }
        if rep > fin_prev {
            return impossible(socle::refus!(
                "Date de reprise ({}) postérieure à la fin prévisionnelle de l'arrêt ({}) : ce n'est pas une \
reprise anticipée. Si l'arrêt s'est prolongé, prolongez-le d'abord.",
                rep.jj_mm_aaaa(),
                v.fin_previsionnelle.jj_mm_aaaa()
            ).selon(&textes.prolongation_d_un_arret));
        }
    }
    if nature == NatureSignalement::Reprise {
        let Some(reprise) = reprise else {
            return impossible(socle::refus!("Dites la date de la reprise : seule une reprise avant la fin prévue se signale.").selon(&textes.reprise_anticipee));
        };
        if reprise == fin_prev {
            return impossible(socle::refus!(
                "Reprise le {}, soit la fin prévisionnelle de l'arrêt : le signalement de reprise ne s'émet \
qu'en cas de reprise anticipée. Rien n'est à déclarer ; la DSN mensuelle portera la \
reprise.",
                reprise.jj_mm_aaaa()
            ).selon(&textes.reprise_anticipee));
        }
        if reprise_motif.is_none() {
            return impossible(
                socle::refus!("Dites le motif de la reprise.")
            );
        }
    }
    if let Some(reprise_motif) = reprise_motif {
        let mr = match bloc.motifs_reprise.code(reprise_motif) {
            Some(m) => m,
            None => {
                return impossible(socle::refus!(
                    "Motif de reprise {} inconnu de la norme : choisissez-le dans la liste.",
                    repr(reprise_motif.code())
                ))
            }
        };
        if mr.temps_partiel_therapeutique == Some(true) {
            return impossible(socle::refus!(
                "Le motif de reprise {} (temps partiel thérapeutique) ne se signale pas : la DSN du mois le déclare.",
                reprise_motif
            ).selon(&textes.reprise_therapeutique));
        }
        if reprise.is_none() {
            return impossible(
                socle::refus!("Un motif de reprise sans date de reprise : les deux vont ensemble.")
            );
        }
    }

    // Ce qui avertit sans bloquer (§4.4.13).
    let mut avertissements = Vec::new();
    let jour = match constitution {
        Some(j) => *j,
        None => aujourdhui()?,
    };
    for (libelle, case) in [
        ("Dernier jour travaillé", Some(v.dernier_jour_travaille)),
        ("Début de subrogation", v.periode_de_subrogation.map(|p| p.debut())),
        ("Date de reprise", reprise),
        ("Date de l'accident", accident),
    ] {
        let Some(le) = case else { continue };
        if le > jour {
            avertissements.push(
                Avis::avertir(dit!("{} : le {} n'est pas encore arrivé.", libelle, le.jj_mm_aaaa()), &textes.fait_deja_survenu)
                    .en_detail(detail!("Le fichier est fait le {} : un fait qui se signale est déjà survenu.", jour.jj_mm_aaaa())),
            );
        }
    }
    // UN MOTIF QUE LA DSN NE COUVRE PAS (le deuil d'enfant, 19) : la norme l'admet dans un signalement (S21.G00.60.001,
    // aucune regle CCH ne l'en exclut), donc rien ne se refuse (regle 7) ; mais l'Assurance Maladie ne le traite pas, et
    // l'attestation de salaire se fait sur net-entreprises. Ces motifs sont dans `obligations-base.json` (`sauf_motifs`).
    if let Some(a) = avertissement_hors_dsn(nature, m_s)? {
        avertissements.push(a);
    }
    Ok(avertissements)
}

/// Les options de `generer`.
pub struct Options {
    /// La nature de la declaration (S20.G00.05.001).
    pub nature_declaration: NatureSignalement,
    pub type_declaration: TypeDeLaDeclaration,
    pub ordre: NumeroDOrdre,
    pub remplace: Option<IdentifiantDeDeclaration>,
    pub mode: socle::mode::Mode,
    pub date_constitution: Option<Jour>,
}

impl Options {
    /// Un premier signalement d'arret normal, en reel, constitue le jour de son depot.
    pub fn normale() -> Options {
        Options {
            nature_declaration: NatureSignalement::Arret,
            type_declaration: TypeDeLaDeclaration::Normale,
            ordre: NumeroDOrdre::PREMIER,
            remplace: None,
            mode: socle::mode::Mode::Reel,
            date_constitution: None,
        }
    }
}

/// Le fichier d'un signalement, pret a deposer. `departs` : ce qui est parti, pour l'identite declaree (`ntt::poser_ntt`).
/// Avec ce que son en-tete porte (`dsn_ecrite::TraceDeLaDsn` : l'evenement, le dernier jour travaille, S21.G00.60.002).
pub fn generer(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, a: &Arret, o: &Options, departs: &engagement::departs::Departs) -> R<(String, crate::dsn_ecrite::TraceDeLaDsn)> {
    let nature = o.nature_declaration;
    let td = o.type_declaration;
    if td != TypeDeLaDeclaration::Normale && td != TypeDeLaDeclaration::AnnuleEtRemplace {
        return impossible(socle::refus!(
            "Type de déclaration {}. Un signalement d'arrêt ou de reprise est « 01 - normale » ou « 03 - annule \
et remplace intégral ».",
            repr(td.code())
        ));
    }
    let remplace = o.remplace;
    if td == TypeDeLaDeclaration::AnnuleEtRemplace && remplace.is_none() {
        return impossible(
            socle::refus!("Un annule-et-remplace doit viser la déclaration qu'il remplace : l'identifiant du dernier envoi validé par le point de dépôt, lu sur son certificat de conformité.")
                .selon(&droit::avis::textes()?.dernier_envoi_valide),
        );
    }
    if td == TypeDeLaDeclaration::Normale && remplace.is_some() {
        return impossible(
            socle::refus!("Un signalement normal n'en remplace aucun : seul un remplacement (type 03) nomme la déclaration qu'il vise.").selon(&droit::avis::textes()?.declaration_remplacee),
        );
    }

    // La configuration du dernier jour travaille : celle de la periode que le signalement declare.
    let arret = a.forme();
    ctx.exiger_lisible(droit::fiche::CeQueRegleUneCase::UnEcrit, Some(engagement::imprevus::dernier_jour_declare(arret)?), [&arret.salarie], None)?;
    let ctx = &ctx.au(&engagement::imprevus::dernier_jour_declare(arret)?)?;
    let ent = &ctx.entreprise;
    let fiche = engagement::imprevus::fiche_du_salarie(ctx, arret)?;
    let constitution = match o.date_constitution {
        Some(j) => j,
        None => aujourdhui()?,
    };
    verifier(a, nature, Some(&constitution))?;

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
    f.add(droit::rubrique!("S10.G00.00.008"), "01");
    f.add_case(droit::rubrique!("S10.G00.01.001"), &ent.siren, &ent, droit::fiche::CaseEntreprise::Siret)?;
    f.add_case(droit::rubrique!("S10.G00.01.002"), &ent.nic, &ent, droit::fiche::CaseEntreprise::Siret)?;
    f.add_case(droit::rubrique!("S10.G00.01.003"), &ent.raison_sociale, &ent, droit::fiche::CaseEntreprise::RaisonSociale)?;
    f.add_case(droit::rubrique!("S10.G00.01.004"), &ent.adresse, &ent, droit::fiche::CaseEntreprise::Adresse)?;
    f.add_case(droit::rubrique!("S10.G00.01.005"), &ent.code_postal, &ent, droit::fiche::CaseEntreprise::CodePostal)?;
    f.add_case(droit::rubrique!("S10.G00.01.006"), &ent.commune, &ent, droit::fiche::CaseEntreprise::Commune)?;
    f.add_complement(droit::rubrique!("S10.G00.01.009"), &ent.complement_adresse);
    dsn::contact_emetteur(&mut f, ent)?;

    // ---------------------------------------------------------- S20 declar.
    f.ecrire_code(nature.nature())?;
    f.ecrire_code(td)?;
    f.add(droit::rubrique!("S20.G00.05.003"), "11");
    f.add(droit::rubrique!("S20.G00.05.004"), o.ordre);
    if let Some(r) = remplace {
        f.add(droit::rubrique!("S20.G00.05.006"), r);
    }
    f.add(droit::rubrique!("S20.G00.05.007"), constitution.jjmmaaaa());
    crate::dsn::contact_chez_le_declare(&mut f, ent)?;

    // ------------------------------------------------------ S21 entreprise
    f.add_case(droit::rubrique!("S21.G00.06.001"), &ent.siren, &ent, droit::fiche::CaseEntreprise::Siret)?;
    f.add_case(droit::rubrique!("S21.G00.06.002"), &ent.nic, &ent, droit::fiche::CaseEntreprise::Siret)?;
    // L'etablissement est celui du salarie, comme dans ses mensuelles (`droit::bareme::entreprise_du_salarie`) : le NIC est
    // une donnee identifiante (cahier technique DSN 2026.1, § 2.5.1, p. 67).
    let etab = droit::bareme::entreprise_du_salarie(ent, &fiche)?;
    f.add_case(droit::rubrique!("S21.G00.11.001"), &etab.nic, &etab, droit::fiche::CaseEntreprise::Siret)?;
    f.add_case(droit::rubrique!("S21.G00.11.003"), &etab.adresse, &etab, droit::fiche::CaseEntreprise::Adresse)?;
    f.add_case(droit::rubrique!("S21.G00.11.004"), &etab.code_postal, &etab, droit::fiche::CaseEntreprise::CodePostal)?;
    f.add_case(droit::rubrique!("S21.G00.11.005"), &etab.commune, &etab, droit::fiche::CaseEntreprise::Commune)?;
    f.add_complement(droit::rubrique!("S21.G00.11.006"), &etab.complement_adresse);

    // Les adhesions qui valent le dernier jour travaille (`droit::adhesions`).
    let orgs = mur::organismes(ctx)?;
    let jour = engagement::imprevus::dernier_jour_declare(arret)?;
    for ad in orgs.adhesions_prevoyance.iter().filter(|ad| ad.en_vigueur(&socle::date::Periode::du_jour(jour))) {
        f.add(droit::rubrique!("S21.G00.15.001"), &ad.libelle);
        f.add(droit::rubrique!("S21.G00.15.002"), &ad.delegataire);
        f.add(droit::rubrique!("S21.G00.15.005"), &ad.reference);
    }

    // ------------------------------------------------------- S21 individu
    crate::ntt::poser_nir(&mut f, &fiche)?;
    f.add_case(droit::rubrique!("S21.G00.30.002"), &fiche.nom, &fiche, droit::fiche::CaseSalarie::Nom)?;
    f.add_case(droit::rubrique!("S21.G00.30.004"), &fiche.prenom, &fiche, droit::fiche::CaseSalarie::Prenom)?;
    f.add(droit::rubrique!("S21.G00.30.006"), fiche.date_naissance.exigee(&fiche, droit::fiche::CaseSalarie::DateNaissance)?.jjmmaaaa());
    f.add_case(droit::rubrique!("S21.G00.30.019"), &fiche.code_salarie, &fiche, droit::fiche::CaseSalarie::CodeSalarie)?;
    crate::ntt::poser_ntt(&mut f, ent, &fiche, crate::changements_individu::derniere_declaree(ctx, compagnie, &fiche, &engagement::imprevus::dernier_jour_declare(arret)?, departs)?.as_ref())?;

    // -------------------------------------------------------- S21 contrat
    f.add(droit::rubrique!("S21.G00.40.001"), arret.contrat_debut.jjmmaaaa());
    f.add_opt(droit::rubrique!("S21.G00.40.009"), arret.contrat_numero.as_ref().map(engagement::numeros::NumeroContrat::as_str))?;
    f.add_case(droit::rubrique!("S21.G00.40.019"), &etab.siret, &etab, droit::fiche::CaseEntreprise::Siret)?;

    let banque = Some(ent.banque.exigee(ent, droit::fiche::CaseEntreprise::Banque).map_err(Echec::Autre)?);
    if nature != NatureSignalement::Reprise && avec_subrogation(a)? && !banque.is_some_and(|b| b.iban.remplie().is_some() && b.bic.remplie().is_some()) {
        return impossible(
            socle::refus!("Subrogation demandée : l'IBAN et le BIC de la compagnie manquent. Saisissez-les dans la fiche Employeur, pas dans l'arrêt.")
                .selon(&droit::avis::textes()?.compte_de_la_subrogation),
        );
    }
    dsn::bloc_60(&mut f, a, nature.nature(), banque)?;

    let n = f.lignes.len() + 2;
    f.add(droit::rubrique!("S90.G00.90.001"), n);
    f.add(droit::rubrique!("S90.G00.90.002"), "1");
    let texte = f.texte();
    crate::usages::verifier_fichier(&texte)?;
    crate::formats::verifier_fichier(&texte)?;
    let trace = crate::dsn_ecrite::TraceDeLaDsn {
        nature: nature.nature(),
        envoi: o.mode,
        type_declaration: td,
        ordre: o.ordre,
        declare: socle::mois::MoisOuJour::Jour(engagement::imprevus::dernier_jour_declare(arret)?),
        constitution,
        etablissement: etab.nic.exigee(&etab, droit::fiche::CaseEntreprise::Siret)?.clone(),
    };
    Ok((texte, trace))
}

/// L'avertissement d'un signalement de nature `nature` (04 ou 05) dont le motif n'est pas couvert par la DSN
/// (`sauf_motifs.codes`) : la norme l'admet, le moteur ne le refuse pas (regle 7), il dit que l'Assurance Maladie
/// ne le traite pas et ce qui se fait a la place. `None` pour un motif couvert. Appele par `verifier`.
pub fn avertissement_hors_dsn(nature: NatureSignalement, motif: droit::arrets::MotifDArret) -> socle::echec::R<Option<Avis>> {
    let base = crate::obligations::base()?;
    let o = match nature {
        NatureSignalement::Arret => base.obligations.signalement_arret,
        NatureSignalement::Reprise => base.obligations.signalement_reprise,
    };
    if !o.sauf_motifs.is_some_and(|s| s.codes.contains(&motif)) {
        return Ok(None);
    }
    Ok(Some(
        Avis::avertir(dit!("L'Assurance Maladie ne lit pas ce congé dans la DSN : faites aussi l'attestation de salaire sur net-entreprises."), &droit::avis::textes()?.deuil_hors_dsn).en_detail(detail!(
            "Elle se fait au service « Attestation de salaire », à l'écran ou par fichier, dès réception de l'avis d'arrêt. Une \
fois faite, dites-la faite. La DSN du mois porte l'arrêt comme les autres."
        )),
    ))
}
