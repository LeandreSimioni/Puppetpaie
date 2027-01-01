//! LES REGLES GENERALES : l'effectif, la taxe sur les salaires, les pays, le bulletin, et les codes que la norme leur donne.

use super::fin_de_contrat::{Fautes, DANS_LA_LIMITE_DE};
use super::paquet::{Montree, Paquet};
use super::{notion, MoisDeDeclaration, Rapport, ANNUEL, LORSQUE, NIE, REMUNERATION};
use crate::code_cotisation::CodeCotisation81;
use crate::fiche::MotifNonAssujettissement;
use crate::grammaire::arrondis::MotDesArrondis;
use crate::grammaire::seuils::{Effet, MotDesSeuils};
use crate::grammaire::taxe_sur_les_salaires::MotDeLaTaxe;
use crate::grammaire::{en_mots, Cas, Lecteur, Lu, MotCalcule, Regle};
use crate::mots::NomDeCotisation;
use crate::natures::{DispositifDePolitiquePublique, MotifDeRecours, MotifDeRupture};
use crate::regles::*;
use crate::source::{Fondement, Source};
use crate::type_de_prime::TypeDePrime;
use socle::arrondi::{Unite, Vers};
use socle::echec::R;
use socle::grandeurs::{Heures, Taux};
use socle::pays::CodePays;
use socle::valeur_de_texte::{Borne, Fois, JourDUneAnnee};

const fn r(regle: Regle) -> Lu {
    Lu::Regle(regle)
}

const ASSUJETTI: Lu = r(Regle::Effet(Effet::Assujetti));
const EXONERE: Lu = r(Regle::Effet(Effet::Exonere));
const APPRENTI: Lu = Lu::Cas(Cas::Apprenti, true);
const TAXE: Lu = r(Regle::DeLaTaxe(MotDeLaTaxe::Taxe));


impl<'a> Lecteur<'a> {
    /// UNE LIGNE DE LA NORME, son code et ce que son libelle dit.
    fn code_de_la_norme<T>(&self, s: &Source, du_code: fn(&str) -> Option<T>) -> R<(T, Vec<Lu>)> {
        match &self.lire(s)?[..] {
            [Lu::Code(code, libelle)] => {
                let code = du_code(code).ok_or_else(|| self.faute(s, "elle donne un code que le logiciel ne connaît pas"))?;
                Ok((code, self.libelle(s, libelle)?))
            }
            _ => Err(self.faute(s, "ce n'est pas la ligne d'un code de la norme")),
        }
    }

    /// Les codes de ces lignes : chacune nomme un de ces mots, et chacun de ces mots a la sienne.
    fn codes_qui_nomment<T>(&self, textes: &Fondement, un_de: &[Lu], du_code: fn(&str) -> Option<T>) -> R<Vec<T>> {
        let sources = textes.sources();
        let mut sans_code = un_de.to_vec();
        let mut codes = Vec::new();
        for s in &sources {
            let (code, dits) = self.code_de_la_norme(s, du_code)?;
            if !un_de.iter().any(|m| dits.contains(m)) {
                return Err(self.faute(s, "ce code nomme autre chose que ce que dit la loi"));
            }
            sans_code.retain(|m| !dits.contains(m));
            codes.push(code);
        }
        match (sans_code.first(), sources.first()) {
            (Some(m), Some(s)) => Err(self.faute(s, &format!("aucun code ne nomme « {} », que dit la loi", self.nom_de(m)))),
            _ => Ok(codes),
        }
    }

    /// LES PAYS QU'UN TEXTE NOMME, et ses autres mots.
    fn pays_nommes(&self, s: &Source) -> R<(Vec<CodePays>, Vec<Lu>)> {
        let liste = socle::pays::liste()?;
        let mut noms: Vec<(Vec<String>, &CodePays)> = liste.iter().flat_map(|p| [(en_mots(&p.nom_officiel), &p.code), (en_mots(&p.nom), &p.code)]).filter(|(m, _)| !m.is_empty()).collect();
        noms.sort_by_key(|(m, _)| std::cmp::Reverse(m.len()));
        let mots = en_mots(&s.citation);
        let (mut reste, mut pays, mut lus) = (&mots[..], Vec::new(), Vec::new());
        while !reste.is_empty() {
            if let Some((nom, code)) = noms.iter().find(|(nom, _)| reste.starts_with(nom)) {
                pays.push((*code).clone());
                reste = &reste[nom.len()..];
                continue;
            }
            let (lu, suite) = self.un_pas(reste).map_err(|quoi| self.faute(s, &quoi))?;
            // Un pays que le dictionnaire connait sous un autre nom.
            let autre = lu.as_ref().and_then(|l| if let Lu::Notion(n) = l { liste.iter().find(|p| socle::pays::cle_de_nom(&p.nom) == socle::pays::cle_de_nom(n.as_str())) } else { None });
            match autre {
                Some(p) => pays.push(p.code.clone()),
                None => lus.extend(lu),
            }
            reste = suite;
        }
        Ok((pays, lus))
    }

    /// Les pays de cette phrase, qui dit `sujets` et rien d'autre.
    fn pays_de(&self, s: &Source, sujets: &[Lu]) -> R<Vec<CodePays>> {
        let (pays, lus) = self.pays_nommes(s)?;
        let lus: Vec<Lu> = lus.into_iter().filter(|l| !matches!(l, Lu::Regle(Regle::Et) | Lu::Article(_))).collect();
        if let Some(autre) = lus.iter().find(|l| !sujets.contains(l)) {
            return Err(self.faute(s, &format!("elle parle aussi de « {} »", self.nom_de(autre))));
        }
        if let Some(tu) = sujets.iter().find(|l| !lus.contains(l)) {
            return Err(self.faute(s, &format!("elle ne parle pas de « {} »", self.nom_de(tu))));
        }
        match pays.is_empty() {
            true => Err(self.faute(s, "elle ne nomme aucun pays")),
            false => Ok(pays),
        }
    }

    pub(in crate::grammaire) fn sources_de<'t, const N: usize>(&self, textes: &'t Fondement) -> R<[&'t Source; N]> {
        <[&Source; N]>::try_from(textes.sources()).map_err(|_| socle::fichiers::absent("une phrase d'une règle générale"))
    }

    pub(super) fn regles_generales(&self, t: &TextesDesRegles, formules: &mut Vec<String>) -> R<Regles> {
        let mut f = Fautes::default();
        let contrats_exclus = self.contrats_exclus(&t.contrats_exclus, &mut f, formules);
        let versement_mobilite = f.note(self.assujettis_au_versement(&t.versement_mobilite.source, formules));
        let declaration = f.note(self.mois_de_la_declaration(&t.declaration_des_travailleurs_handicapes.source, formules));
        let hors_de_la_taxe = f.note(self.hors_de_la_taxe(&t.hors_de_la_taxe_sur_les_salaires.source, formules));
        let rapport_reduit = f.note(self.rapport_reduit(&t.rapport_reduit.source, formules));
        let union_europeenne = f.note(self.union_europeenne(&t.union_europeenne.source));
        let hors_des_traites = f.note(self.liste_d_etats(&t.hors_des_traites.source, &[notion("traites"), NIE, ASSUJETTI]));
        let espace = f.note(self.liste_d_etats(&t.espace_economique_europeen.source, &[notion("ressortissant"), notion("espace_economique_europeen")]));
        let grille = f.note(self.grille_des_cddu(&t.grille_des_cddu_2642.source));
        let associations = f.note(self.taxe_d_apprentissage_des_associations(&t.taxe_d_apprentissage_des_associations.source, formules));
        let garanties_maintenues = f.note(self.garanties_maintenues(&t.garanties_maintenues.source, formules));
        let indemnite_au_dela_du_du = f.note(self.indemnite_au_dela_du_du(&t.indemnite_au_dela_du_du.source, formules));
        let rubrique = notion("autres_contributions");
        let autres_charges = f.note(self.ligne_du_bulletin(&t.autres_charges.source, &[rubrique.clone()]));
        let propres_au_spectacle = f.note(self.ligne_du_bulletin(&t.charges_propres_au_spectacle.source, &[rubrique.clone(), notion("charges_de_l_employeur_seul"), r(Regle::Non), notion("pouvoir"), notion("bulletin_de_paie")]));
        let des_autres: Vec<_> = autres_charges.iter().chain(&propres_au_spectacle).flat_map(|l| l.cotisations.iter()).collect();
        let modele_du_bulletin = f.note(self.modele_du_bulletin(&t.modele_du_bulletin.source, &rubrique, &des_autres));
        let cumul_annuel = f.note(self.cumul_annuel(&t.cumul_annuel.source, formules));
        let dispositif_d_un_apprenti = f.note(self.dispositif_d_un_apprenti(&t.dispositif_d_un_apprenti.source));
        let regles = (|| {
            Some(Regles {
                effectifs: SeuilsDEffectif { contrats_exclus: contrats_exclus?, versement_mobilite: versement_mobilite? },
                emploi_des_travailleurs_handicapes: EmploiDesTravailleursHandicapes { declaration: declaration? },
                taxe_sur_les_salaires: PartTaxeeDesSalaires { hors_de_la_taxe: hors_de_la_taxe?, rapport_reduit: rapport_reduit? },
                nationalites: Nationalites { union_europeenne: union_europeenne?, hors_des_traites: hors_des_traites?, espace_economique_europeen: espace? },
                grille_audiovisuelle_2642: grille?,
                taxe_d_apprentissage_des_associations: associations?,
                garanties_maintenues: garanties_maintenues?,
                indemnite_au_dela_du_du: indemnite_au_dela_du_du?,
                lignes_du_bulletin: LignesDuBulletin { autres_charges: autres_charges?, propres_au_spectacle: propres_au_spectacle?, modele: modele_du_bulletin?, cumul_annuel: cumul_annuel? },
                dispositif_d_un_apprenti: dispositif_d_un_apprenti?,
            })
        })();
        let regles = f.sinon(regles)?;
        formules.extend(regles.formules());
        Ok(regles)
    }

    fn contrats_exclus(&self, t: &TextesDesContratsExclus, f: &mut Fautes, formules: &mut Vec<String>) -> Option<ContratsExclus> {
        let n = notion;
        let effectif = Lu::Effectif;
        let non_compte = [NIE, r(Regle::PrisEnCompte), effectif.clone()];
        let avec = |mots: Vec<Lu>| [&non_compte[..], &mots].concat();
        let rien: Montree<()> = |_| Ok(());
        let (initiative, accompagnement, professionnalisation) = (n("contrat_initiative_emploi"), n("contrat_d_accompagnement"), n("contrat_de_professionnalisation"));
        let mut p = Paquet::de(self, &t.loi, f, formules);
        let des_accidents = [r(Regle::Sauf), n("tarification"), Lu::Calcule(MotCalcule::Cotisation(NomDeCotisation::du_moteur("accidents_du_travail")))];
        let personnes = p.dit(&[&non_compte[..], &des_accidents].concat(), rien);
        let salaries = p.dit(&[n("exclu_du_decompte"), effectif.clone()], rien);
        let apprentis = p.dit(&avec(vec![APPRENTI]), rien);
        let initiatives = p.dit(&avec(vec![initiative.clone(), n("aide_financiere")]), rien);
        let accompagnes = p.dit(&avec(vec![accompagnement.clone(), n("aide_financiere")]), rien);
        let sujets = avec(vec![professionnalisation.clone(), n("expiration"), n("contrat_de_travail"), n("duree_determinee"), n("duree_indeterminee"), n("action_de_professionnalisation"), LORSQUE]);
        let professionnels = p.dit(&sujets, rien);
        let sujets = [
            n("contrat_de_travail"),
            n("duree_determinee"),
            n("mise_a_disposition"),
            n("entreprise_exterieure"),
            r(Regle::YCompris),
            n("travail_temporaire"),
            n("exclu_du_decompte"),
            effectif,
            LORSQUE,
            n("remplacement"),
            n("absent"),
            n("suspension"),
            n("conge"),
            n("maternite"),
            n("adoption"),
            n("conge_parental"),
        ];
        let remplacants = p.dit(&sujets, rien);
        let loi = p.source();
        let dispositifs = f.note(self.codes_qui_nomment(&t.dispositifs, &[n("contrat_d_apprentissage"), initiative, accompagnement, professionnalisation], DispositifDePolitiquePublique::du_code));
        let motifs_de_recours = f.note(self.codes_qui_nomment(&t.motifs_de_recours, &[n("voie_de_l_apprentissage"), n("remplacement")], MotifDeRecours::du_code));
        (personnes?, salaries?, apprentis?, initiatives?, accompagnes?, professionnels?, remplacants?);
        Some(ContratsExclus { dispositifs: dispositifs?, motifs_de_recours: motifs_de_recours?, source: loi? })
    }

    fn assujettis_au_versement(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<SeuilDEffectif> {
        let n = notion;
        let sujets = [n("ile_de_france"), n("personne_physique"), n("personne_morale"), n("public"), n("prive"), ASSUJETTI, n("versement_mobilite"), LORSQUE, r(Regle::CelleCi), r(Regle::Sauf), n("fondation"), n("association"), n("reconnu"), n("utilite_publique"), n("non_lucratif"), n("caractere_social"), n("associations_intermediaires")];
        let [ailleurs, en_ile_de_france] = self.sources_de(textes)?;
        let seul = |s: &Source| Fondement::de(vec![s.clone()].into());
        let des_communes = [n("pouvoir"), n("commune"), n("communaute_urbaine"), n("population"), n("habitants"), r(Regle::EtQue), n("communes_touristiques"), n("ressort"), n("intercommunalite"), n("organisation_de_la_mobilite"), n("communes_membres"), r(Regle::Atteint), n("seuil_indique"), n("une_metropole"), n("metropole_de_lyon"), r(Regle::SousReserve)];
        let une = self.selon(&seul(ailleurs), &[&sujets[..], &des_communes].concat(), formules, |x| {
            let effectif = x.borne()?;
            let (peuplee, touristique): (Fois, Fois) = (x.posee(Rapport::AuDela)?, x.posee(Rapport::InferieurA)?);
            match peuplee == touristique {
                true => Ok(effectif),
                false => Err(x.faute("elle compte deux populations différentes")),
            }
        })?;
        let autre = self.selon(&seul(en_ile_de_france), &sujets, formules, |x| x.borne())?;
        match une == autre {
            true => Ok(SeuilDEffectif { effectif: une, source: textes.clone() }),
            false => Err(self.faute(ailleurs, "l'effectif n'est plus le même en Île-de-France et ailleurs")),
        }
    }

    fn mois_de_la_declaration(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<MoisDeDeclaration> {
        let n = notion;
        let sujets = [ASSUJETTI, Lu::DesSeuils(MotDesSeuils::EmploiDesTravailleursHandicapes), n("renseignement"), n("declaration"), n("annee_suivante"), r(Regle::Effectue)];
        let a_dire = [
            n("travailleurs_handicapes"), n("mise_a_disposition"), n("travail_temporaire"), n("groupement_d_employeurs"), n("avant"), n("deduction"), n("non_plafonnee"), n("sous_traitance"), n("prestation"), n("entreprises_adaptees"),
            n("aide_par_le_travail"), n("independants_handicapes"), n("portage_salarial"), LORSQUE, n("salarie_porte"), n("reconnu"), n("depenses_deductibles"), n("aptitude_particuliere"), super::SI, n("accord_agree"),
        ];
        let mois = self.selon(textes, &[&sujets[..], &a_dire].concat(), formules, |x| x.posee(Rapport::Vaut))?;
        Ok(MoisDeDeclaration { mois, source: textes.clone() })
    }

    fn hors_de_la_taxe(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<PartSoumiseALaTva> {
        let n = notion;
        let sujets = [TAXE, r(Regle::ALaChargeDe), n("paiement"), REMUNERATION, LORSQUE, NIE, NIE, ASSUJETTI, n("tva"), n("chiffre_d_affaires"), n("annee_civile"), n("avant")];
        let exemptes = [
            r(Regle::Sauf), n("collectivites_locales"), n("regies_personnalisees"), n("groupements_de_collectivites"), n("etablissements_de_cooperation"), n("services_d_incendie"), n("centres_d_action_sociale"), n("personnalite_propre"), n("subventionnes"),
            n("formation_des_personnels_communaux"), n("caisses_des_ecoles"), n("enseignement_superieur"), n("delivre_au_nom_de_l_etat"), n("diplome"), n("annees_d_etudes"), n("apres"), n("baccalaureat"),
        ];
        let part = self.selon(textes, &[&sujets[..], &exemptes].concat(), formules, |x| {
            // Les annees d'etudes du diplome.
            x.posee::<Fois>(Rapport::Vaut)?;
            x.borne()
        })?;
        Ok(PartSoumiseALaTva { part, source: textes.clone() })
    }

    /// Entre deux parts, celle que le tableau met a la place.
    fn rapport_reduit(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<RapportReduit> {
        let n = notion;
        let [quand, tableau, arrondi] = self.sources_de(textes)?;
        let seul = |s: &Source| Fondement::de(vec![s.clone()].into());
        let sujets = [LORSQUE, n("substituer"), n("chiffre_d_affaires")];
        let (de, a): (Borne<Taux>, Borne<Taux>) = self.selon(&seul(quand), &sujets, formules, |x| Ok((x.borne()?, x.borne()?)))?;
        self.selon(&seul(arrondi), &[LORSQUE, n("pouvoir"), r(Regle::DesArrondis(MotDesArrondis::Arrondi)), r(Regle::DesArrondis(MotDesArrondis::A(Unite::Entier))), r(Regle::DesArrondis(MotDesArrondis::Vers(Vers::LeBas)))], formules, |_| Ok(()))?;
        let arrondi = self.arrondi_dit(arrondi)?;
        let faute = || self.faute(tableau, "son tableau ne se lit pas");
        let lus = self.lire(tableau)?;
        let nombres = |lus: &[Lu]| lus.iter().map(|l| if let Lu::Nombre(n) = l { Some(Taux::UN_POUR_CENT * *n) } else { None }).collect::<Option<Vec<_>>>().ok_or_else(faute);
        let (assujetti, chiffre, tva) = (ASSUJETTI, n("chiffre_d_affaires"), n("tva"));
        let au_dela = lus.iter().position(|l| *l == r(Regle::AuDelaDe)).ok_or_else(faute)?;
        let (hors_tva, retenue) = match (&lus[..au_dela], &lus[au_dela + 1..]) {
            ([c, Lu::Regle(Regle::Nie | Regle::Non), s, v, hors @ ..], [Lu::Nombre(_), taxe, remuneration, retenues @ .., sans]) if *c == chiffre && *s == assujetti && *v == tva && *taxe == TAXE && *remuneration == REMUNERATION && *sans == n("reduction") => (nombres(hors)?, nombres(retenues)?),
            _ => return Err(faute()),
        };
        if hors_tva.first() != Some(&de.nombre()) || hors_tva.last() != Some(&a.nombre()) {
            return Err(self.faute(tableau, "son tableau ne va plus d'une limite à l'autre"));
        }
        // « Plus de 20 | Pas de réduction » : la derniere part est la meme des deux cotes.
        if hors_tva.last() != retenue.last() {
            return Err(self.faute(tableau, "son tableau réduit encore au-delà de sa limite"));
        }
        let tableau = TableauDuRapport::des_rangees(&hors_tva, &retenue).ok_or_else(faute)?;
        Ok(RapportReduit { tableau, arrondi, source: textes.clone() })
    }

    /// Les Etats que le traite nomme, moins celui qui s'est retire.
    fn union_europeenne(&self, textes: &Fondement) -> R<ListeDEtats> {
        let [traite, retrait] = self.sources_de(textes)?;
        let mut etats = self.pays_de(traite, &[notion("traites"), ASSUJETTI])?;
        let retires = self.pays_de(retrait, &[notion("retrait"), notion("union_europeenne"), notion("communaute_de_l_energie_atomique")])?;
        if let Some(inconnu) = retires.iter().find(|p| !etats.contains(p)) {
            return Err(self.faute(retrait, &format!("elle retire un État que le traité ne nomme pas ({})", inconnu)));
        }
        etats.retain(|p| !retires.contains(p));
        Ok(ListeDEtats { etats, source: textes.clone() })
    }

    fn liste_d_etats(&self, textes: &Fondement, sujets: &[Lu]) -> R<ListeDEtats> {
        let [s] = self.sources_de(textes)?;
        Ok(ListeDEtats { etats: self.pays_de(s, sujets)?, source: textes.clone() })
    }

    /// La semaine courte et la longue, puis la journee de chacune.
    fn grille_des_cddu(&self, textes: &Fondement) -> R<HeuresDeLaGrille> {
        let [s] = self.sources_de(textes)?;
        let heures: Option<Vec<Heures>> = self.lire(s)?.iter().map(<Heures as super::ValeurLue>::de).collect();
        match heures.as_deref() {
            Some([semaine, longue, journee, journee_longue, de_base, ..]) if semaine < longue && journee < journee_longue && longue > journee_longue && de_base == semaine => {
                Ok(HeuresDeLaGrille { semaine: *semaine, journee: *journee, source: textes.clone() })
            }
            _ => Err(self.faute(s, "elle ne dit plus les heures de la semaine et de la journée")),
        }
    }

    fn taxe_d_apprentissage_des_associations(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<TaxeDApprentissageDesAssociations> {
        let n = notion;
        let [guide, tables @ ..]: [&Source; 3] = self.sources_de(textes)?;
        let sujets = [n("association"), n("fondation"), n("fonds_de_dotation"), n("congregation"), n("syndicat"), n("non_lucratif"), r(Regle::CelleCi), ASSUJETTI, r(Regle::Non), n("impot_sur_les_societes")];
        let depuis = self.selon(&Fondement::de(vec![guide.clone()].into()), &sujets, formules, |x| x.posee(Rapport::Vaut))?;
        let motifs = tables.into_iter().map(|table| {
            let cases: Vec<&str> = table.citation.split(';').map(str::trim).collect();
            let [_, code, libelle, ..] = cases[..] else { return Err(self.faute(table, "ce n'est pas la rangée d'un motif")) };
            let dits = self.libelle(table, libelle)?;
            if dits.is_empty() || !dits.iter().all(|l| sujets.contains(l)) {
                return Err(self.faute(table, "ce motif n'est pas l'un de ceux que le guide nomme"));
            }
            MotifNonAssujettissement::du_code(code).ok_or_else(|| self.faute(table, "elle donne un code que le logiciel ne connaît pas"))
        });
        Ok(TaxeDApprentissageDesAssociations { depuis, motifs: motifs.collect::<R<_>>()?, source: textes.clone() })
    }

    fn garanties_maintenues(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<GarantiesMaintenues> {
        let n = notion;
        let [loi, licenciement, rupture] = self.sources_de(textes)?;
        let sujets = [
            n("garantie_collective"),
            n("deces"),
            n("atteinte_a_la_personne"),
            n("maternite"),
            n("incapacite"),
            n("invalidite"),
            n("maintien"),
            n("gratuit"),
            n("garanties"),
            LORSQUE,
            n("cessation_du_contrat"),
            r(Regle::Non),
            n("faute_lourde"),
            r(Regle::Effet(Effet::OuvreDroit)),
            n("prise_en_charge"),
            n("organisme_de_l_assurance_chomage"),
            n("indemnisation"),
            n("chomage"),
            DANS_LA_LIMITE_DE,
            n("dernier"),
            n("contrat_de_travail"),
            n("continu"),
        ];
        self.selon(&Fondement::de(vec![loi.clone()].into()), &sujets, formules, |_| Ok(()))?;
        let codes = Fondement::de(vec![licenciement.clone(), rupture.clone()].into());
        Ok(GarantiesMaintenues { sauf: self.codes_qui_nomment(&codes, &[n("faute_lourde")], MotifDeRupture::du_code)?, source: textes.clone() })
    }

    fn indemnite_au_dela_du_du(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<IndemniteAuDelaDuDu> {
        let n = notion;
        let [type_du_tout, quand, type_exonere, part] = self.sources_de(textes)?;
        let seul = |s: &Source| Fondement::de(vec![s.clone()].into());
        self.selon(&seul(quand), &[n("licenciement"), NIE, n("texte_reglementaire"), n("accord_collectif")], formules, |_| Ok(()))?;
        let (tout, dit) = self.code_de_la_norme(type_du_tout, TypeDePrime::du_code)?;
        let (exoneree, dite) = self.code_de_la_norme(type_exonere, TypeDePrime::du_code)?;
        if dit != [n("indemnite_transactionnelle")] || dite != [n("indemnite_transactionnelle"), EXONERE] {
            return Err(self.faute(type_du_tout, "les deux types ne sont plus le tout et sa part exonérée"));
        }
        // « Le type 055 est créé » : ce que la fiche nomme est le code de la norme.
        match &self.lire(part)?[..] {
            [Lu::Nombre(n), EXONERE, transactionnelle] if format!("{:0>3}", socle::texte::virgule(*n)) == exoneree.code() && *transactionnelle == notion("indemnite_transactionnelle") => {}
            _ => return Err(self.faute(part, "elle ne dit plus que ce type déclare la part exonérée")),
        }
        Ok(IndemniteAuDelaDuDu { tout, exoneree, source: textes.clone() })
    }

    fn cumul_annuel(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<CumulAnnuel> {
        let sujets = [notion("cumul"), ANNUEL, notion("bulletin_de_paie"), notion("deja")];
        self.selon(textes, &sujets, formules, |x| {
            let (debut, fin): (JourDUneAnnee, JourDUneAnnee) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            let depuis = debut.apres_la_fin(fin).ok_or_else(|| x.faute("ses deux jours ne font pas une année entière"))?;
            Ok(CumulAnnuel { depuis, source: textes.clone() })
        })
    }

    /// Un contrat d'apprentissage a un code sous un effectif, un autre a partir de lui ; chacun nomme sa loi, comme son exoneration.
    fn dispositif_d_un_apprenti(&self, textes: &Fondement) -> R<DispositifDUnApprenti> {
        let [petite, grande, exoneration, autre] = self.sources_de(textes)?;
        // Le dernier nombre de la loi nommee est son annee.
        let annee = |s: &Source, dits: &[Lu]| {
            let de_la_loi = dits.iter().position(|l| *l == notion("loi")).and_then(|i| dits[i..].last());
            match de_la_loi {
                Some(Lu::Jour(j)) => Ok(j.annee().to_string()),
                Some(Lu::MoisCivil(m)) => Ok(m.annee().to_string()),
                Some(Lu::Nombre(n)) => Ok(socle::texte::virgule(*n)),
                _ => Err(self.faute(s, "elle ne nomme plus sa loi")),
            }
        };
        let contrat = |s: &Source, dessous: bool| {
            let (dispositif, dits) = self.code_de_la_norme(s, DispositifDePolitiquePublique::du_code)?;
            let effectif = dits.iter().find_map(|l| if let Lu::Cas(Cas::MoinsDe(n), d) = l { (*d == dessous).then_some(*n) } else { None });
            let effectif = effectif.filter(|_| dits.contains(&notion("contrat_d_apprentissage"))).ok_or_else(|| self.faute(s, "ce n'est plus l'apprentissage d'une entreprise de cet effectif"))?;
            Ok::<_, socle::echec::Echec>((effectif, dispositif, annee(s, &dits)?))
        };
        let exonerations = [exoneration, autre].map(|s| {
            let (code, dits) = self.code_de_la_norme(s, CodeCotisation81::du_code)?;
            match dits.starts_with(&[notion("exoneration"), APPRENTI]) {
                true => Ok((code, annee(s, &dits)?)),
                false => Err(self.faute(s, "ce n'est plus l'exonération d'un apprenti")),
            }
        });
        let exonerations = exonerations.into_iter().collect::<R<Vec<_>>>()?;
        let codes = |s: &Source, dispositif, loi: &str| match exonerations.iter().find(|(_, l)| l == loi) {
            Some((exoneration, _)) => Ok(CodesDUnApprenti { dispositif, exoneration: *exoneration }),
            None => Err(self.faute(s, "aucune exonération n'est de sa loi")),
        };
        let ((sous, du_petit, sa_loi), (a_partir_de, du_grand, l_autre)) = (contrat(petite, true)?, contrat(grande, false)?);
        match sous == a_partir_de {
            true => Ok(DispositifDUnApprenti { effectif: Borne::au_moins(a_partir_de), dessous: codes(petite, du_petit, &sa_loi)?, atteint: codes(grande, du_grand, &l_autre)?, source: textes.clone() }),
            false => Err(self.faute(petite, "les deux codes ne se partagent plus au même effectif")),
        }
    }
}

impl Regles {
    fn formules(&self) -> Vec<String> {
        let etats = |l: &ListeDEtats| l.etats.iter().map(|e| e.to_string()).collect::<Vec<_>>().join(", ");
        let ids = |l: &LigneDuBulletin| l.cotisations.iter().map(|c| c.as_str().to_string()).collect::<Vec<_>>().join(", ");
        let exclus = &self.effectifs.contrats_exclus;
        let (n, b) = (&self.nationalites, &self.lignes_du_bulletin);
        let rangees = b.modele.rangees.iter().map(|r| {
            let noms = [&r.groupe, &r.libelle].into_iter().flatten().map(String::as_str).collect::<Vec<_>>().join(" / ");
            format!("[bulletin] {:?} : {} = {}", r.partie, noms, r.lignes.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", "))
        });
        let vides = b.modele.sans_ligne.iter().map(|l| format!("[bulletin] sans ligne de paie : {}", l));
        let mut formules = vec![
            format!("[hors de l'effectif] = dispositifs {}, motifs de recours {}", exclus.dispositifs.iter().map(|d| d.code()).collect::<Vec<_>>().join(", "), exclus.motifs_de_recours.iter().map(|m| m.code()).collect::<Vec<_>>().join(", ")),
            format!("[versement mobilité] {:?}", self.effectifs.versement_mobilite.effectif),
            format!("[part réduite de la taxe sur les salaires] {:?}", self.taxe_sur_les_salaires.rapport_reduit.tableau),
            format!("[Union européenne] = {}", etats(&n.union_europeenne)),
            format!("[hors des traités] = {}", etats(&n.hors_des_traites)),
            format!("[Espace économique européen] = {}", etats(&n.espace_economique_europeen)),
            format!("[grille des CDDU 2642] = {:?}, {:?}", self.grille_audiovisuelle_2642.semaine, self.grille_audiovisuelle_2642.journee),
            format!("[taxe d'apprentissage des associations] = motifs {}, depuis {}", self.taxe_d_apprentissage_des_associations.motifs.iter().map(|m| m.as_str()).collect::<Vec<_>>().join(", "), self.taxe_d_apprentissage_des_associations.depuis),
            format!("[garanties perdues] = {}", self.garanties_maintenues.sauf.iter().map(|m| m.code()).collect::<Vec<_>>().join(", ")),
            format!("[au-delà du dû] = {}, exonéré {}", self.indemnite_au_dela_du_du.tout.code(), self.indemnite_au_dela_du_du.exoneree.code()),
            format!("[autres contributions] = {} ; sans ligne de paie : {}", ids(&b.autres_charges), b.autres_charges.sans_ligne.join(", ")),
            format!("[propres au spectacle] = {}", ids(&b.propres_au_spectacle)),
            format!("[codes d'un apprenti] {:?} : {:?}, sinon {:?}", self.dispositif_d_un_apprenti.effectif, self.dispositif_d_un_apprenti.atteint, self.dispositif_d_un_apprenti.dessous),
        ];
        formules.extend(rangees.chain(vides));
        formules
    }
}
