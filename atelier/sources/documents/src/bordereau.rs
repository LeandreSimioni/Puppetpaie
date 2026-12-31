use droit::avis::Selon;
use droit::organismes::{CodeCtp, FormatDeCtp, QualifiantDAssiette};
use socle::date::Jour;
use socle::grandeurs::{Montant, Taux};
use socle::echec::{refus, R};
use socle::texte::euros;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// Une ligne 23, en donnee : ce que la DSN ecrit en 001 a 005. `assiette`
/// (formats A, C, D, E, K, Z) ou `montant` (format F), jamais les deux.
#[derive(Clone, Debug)]
pub struct LigneBordereau {
    pub code: CodeCtp,
    pub qualifiant: QualifiantDAssiette,
    /// Le taux que la ligne porte (S21.G00.23.003), a deux decimales ; vide si elle n'en porte pas.
    pub taux_at: Option<TauxDeLaLigne>,
    pub assiette: Option<Montant>,
    pub montant: Option<Montant>,
    /// La commune du versement mobilite (S21.G00.23.006).
    pub commune: Option<droit::fiche::CodeInsee>,
}

/// LE TAUX QU'UNE LIGNE 23 PORTE (S21.G00.23.003) : le taux AT/MP de la ligne d'un CTP qui le porte, ou celui du
/// versement mobilite de l'autorite (format Z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TauxDeLaLigne {
    AtMp(Taux),
    Mobilite(Taux),
}

impl TauxDeLaLigne {
    pub fn taux(self) -> Taux {
        match self {
            TauxDeLaLigne::AtMp(t) | TauxDeLaLigne::Mobilite(t) => t,
        }
    }
}

/// Une ligne de la table : effet, fin, format, taux plafonne, taux deplafonne, libelle.
struct Ligne {
    effet: Jour,
    fin: Option<Jour>,
    format: FormatDeCtp,
    plafonne: Option<Taux>,
    deplafonne: Option<Taux>,
    libelle: String,
}

type Table = HashMap<CodeCtp, Vec<Ligne>>;

/// Une date de la table : AAAA-MM-JJ ; vide, rien.
fn date_table(texte: &str) -> R<Option<Jour>> {
    let texte = texte.trim();
    if texte.is_empty() {
        return Ok(None);
    }
    use socle::piece::{format, DateMalEcrite, Zone};
    match Zone::lue(texte, format::AaaaMmJj).valeur() {
        Ok(jour) => Ok(Some(jour)),
        Err(DateMalEcrite::Illisible(morceau)) => {
            Err(socle::echec::a_la_cle(socle::du_logiciel!("La table des cotisations livrée avec le logiciel porte une date illisible."), "date", &morceau))
        }
        Err(DateMalEcrite::Impossible(phrase)) => Err(refus(phrase)),
    }
}

fn taux(texte: &str) -> R<Option<Taux>> {
    let texte = texte.trim();
    if texte.is_empty() {
        return Ok(None);
    }
    socle::grandeurs::lu::en_texte(texte).map(Some)
}

/// Les enregistrements d'un CSV a point-virgule (guillemets doubles admis).
fn enregistrements(texte: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut rec: Vec<String> = Vec::new();
    let mut champ = String::new();
    let mut guillemets = false;
    let mut vu = false;
    let mut it = texte.chars().peekable();
    while let Some(c) = it.next() {
        if guillemets {
            if c == '"' {
                if it.peek() == Some(&'"') {
                    champ.push('"');
                    it.next();
                } else {
                    guillemets = false;
                }
            } else {
                champ.push(c);
            }
            continue;
        }
        match c {
            '"' if champ.is_empty() => {
                guillemets = true;
                vu = true;
            }
            ';' => {
                rec.push(std::mem::take(&mut champ));
                vu = true;
            }
            '\r' | '\n' => {
                if c == '\r' && it.peek() == Some(&'\n') {
                    it.next();
                }
                if vu || !champ.is_empty() {
                    rec.push(std::mem::take(&mut champ));
                    out.push(std::mem::take(&mut rec));
                }
                vu = false;
            }
            c => {
                champ.push(c);
                vu = true;
            }
        }
    }
    if vu || !champ.is_empty() {
        rec.push(champ);
        out.push(rec);
    }
    out
}

/// Code -> lignes de la table.
fn lire(texte: &str) -> R<Table> {
    // Le BOM d'un fichier enregistre par un tableur n'est pas une donnee.
    let texte = match texte.strip_prefix('\u{feff}') {
        Some(sans_bom) => sans_bom,
        None => texte,
    };
    let fautive = |detail: &str| socle::echec::a_la_cle(socle::du_logiciel!("La table des cotisations livrée avec le logiciel ne se lit pas."), "colonne", detail);
    let mut recs = enregistrements(texte).into_iter();
    let entete = recs.next().ok_or_else(|| fautive("la table est vide"))?;
    let col = |nom: &str| entete.iter().position(|c| c == nom).ok_or_else(|| fautive(nom));
    let (c_code, c_effet, c_fin, c_fmt) = (col("Code")?, col("Date d'effet")?, col("Date de fin")?, col("Format")?);
    let (c_pl, c_dep, c_lib) = (col("Taux plafonné")?, col("Taux déplafonné")?, col("Libellé")?);
    let mut table = Table::new();
    for r in recs {
        // Chaque enregistrement a les colonnes de l'en-tete ; une case vide est un texte vide.
        let v = |c: usize| r.get(c).map(String::as_str).ok_or_else(|| fautive(&entete[c]));
        let code = v(c_code)?.trim().trim_matches('\'');
        if code.is_empty() {
            continue;
        }
        let code = CodeCtp::lire(code)?;
        let Some(effet) = date_table(v(c_effet)?)? else { continue };
        let ligne = Ligne {
            effet,
            fin: date_table(v(c_fin)?)?,
            format: FormatDeCtp::lire(v(c_fmt)?.trim()).map_err(|e| socle::echec::a_la_cle(socle::du_logiciel!("La table des cotisations livrée avec le logiciel ne se lit pas."), "format", &e.phrase))?,
            plafonne: taux(v(c_pl)?)?,
            deplafonne: taux(v(c_dep)?)?,
            libelle: v(c_lib)?.to_string(),
        };
        table.entry(code).or_default().push(ligne);
    }
    Ok(table)
}

/// La table, donnee livree rangée dans le programme, lue une fois par processus.
fn table() -> R<Arc<Table>> {
    static CACHE: OnceLock<Arc<Table>> = OnceLock::new();
    socle::forme::livree_en_texte(&CACHE, include_str!("../../../reference/sources/urssaf-codes-types-personnel-20261221.csv"), lire)
}

/// La ligne de la table en vigueur ce jour-la pour ce CTP : la date d'effet la
/// plus recente l'emporte, a egalite la ligne encore ouverte ; fermee a ce jour,
/// aucune.
fn ligne_de_table<'a>(t: &'a Table, code: &CodeCtp, jour: &Jour) -> Option<&'a Ligne> {
    let mut meilleure: Option<&Ligne> = None;
    for l in t.get(code)?.iter().filter(|l| l.effet <= *jour) {
        if meilleure.is_none_or(|m| (l.effet, l.fin.is_none()) > (m.effet, m.fin.is_none())) {
            meilleure = Some(l);
        }
    }
    // Une ligne sans date de fin reste ouverte.
    meilleure.filter(|l| l.fin.is_none_or(|f| *jour < f))
}

/// LE LIBELLE D'UN CTP dans la table (l'export du bordereau le montre a cote du code) : celui de sa derniere ligne encore
/// ouverte, sinon celui de sa premiere ligne ; `None` : la table n'a pas ce code.
pub fn libelle_du_ctp(code: &CodeCtp) -> R<Option<String>> {
    let t = table()?;
    let Some(lignes) = t.get(code) else { return Ok(None) };
    Ok(lignes.iter().rev().find(|l| l.fin.is_none()).or(lignes.first()).map(|l| l.libelle.clone()))
}

/// Le montant d'une ligne 23, a l'euro.
pub fn montant_ligne(l: &LigneBordereau, jour: &Jour) -> R<Montant> {
    let t = table()?;
    let Some(t) = ligne_de_table(&t, &l.code, jour) else {
        return Err(socle::refus!(
            "CTP {} absent de la table de l'Urssaf au {} : le montant du \
bordereau ne peut pas se calculer. Mettre à jour la table (source \
urssaf-codes-types-personnel). Rien n'est écrit.",
            l.code,
            jour.jj_mm_aaaa()
        ));
    };
    // La part du taux AT/MP que la ligne porte, valorisee a part ; une ligne sans taux AT n'en a pas.
    let part_at = |a: Montant| -> R<Option<Montant>> { l.taux_at.map(|at| droit::regles::declare(a.fois_taux(at.taux()))).transpose() };
    match t.format {
        // F et R : le CTP porte le signe negatif, le montant (23.005) s'ecrit positif (tableau DIDA de l'Urssaf,
        // `chomage-permanents/urssaf-equivalence-dida-20260611.csv`, CTP 003 et 004 ; guide Urssaf du 04/06/2026, format R).
        FormatDeCtp::F | FormatDeCtp::R => {
            let m = l.montant.ok_or_else(|| socle::fichiers::absent("montant"))?;
            Ok(-droit::regles::declare(m)?)
        }
        // Z, Y et V portent leur taux en 23.003 (guide Urssaf v5.2, `editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt`,
        // l. 376-384 : « Y » pour le seul « CTP 901 Versement Mobilité Additionnel », « Z » pour « les lignes mobilité (hors
        // VMRR) », « V Taux à renseigner hors taux AT », « CTP 820 VMRR ») : le montant est l'assiette a ce taux.
        FormatDeCtp::Z | FormatDeCtp::Y | FormatDeCtp::V => {
            let a = l.assiette.ok_or_else(|| socle::fichiers::absent("assiette"))?;
            part_at(a)?.ok_or_else(|| socle::fichiers::absent("taux_at"))
        }
        FormatDeCtp::A | FormatDeCtp::C | FormatDeCtp::D | FormatDeCtp::E | FormatDeCtp::K => {
            let plafonne = l.qualifiant == QualifiantDAssiette::AssiettePlafonnee;
            let Some(tx) = (if plafonne { t.plafonne } else { t.deplafonne }) else {
                return Err(socle::refus!(
                    "CTP {} ({}), qualifiant {} : la table de l'Urssaf ne donne pas de taux {}. \
Rien n'est écrit.",
                    l.code,
                    t.libelle,
                    l.qualifiant,
                    if plafonne { "plafonne" } else { "deplafonne" }
                ));
            };
            let a = l.assiette.ok_or_else(|| socle::fichiers::absent("assiette"))?;
            let principale = droit::regles::declare(a.fois_taux(tx))?;
            Ok(match part_at(a)? {
                Some(at) => principale + at,
                None => principale,
            })
        }
        fmt @ FormatDeCtp::B => Err(socle::refus!(
            "CTP {} ({}) : format {} de la table de l'Urssaf, que le moteur ne sait pas \
valoriser. Rien n'est écrit.",
            l.code, t.libelle, fmt
        )),
    }
}

/// Le montant du bordereau (S21.G00.22.005) : la somme de ses lignes, a deux decimales.
pub fn montant(lignes: &[LigneBordereau], jour: &Jour) -> R<Montant> {
    let mut s = Montant::ZERO;
    for l in lignes {
        s += montant_ligne(l, jour)?;
    }
    // Un zero n'a pas de signe.
    Ok(if s.est_nul() { Montant::ZERO } else { s.au_centime() })
}

/// A qui va un versement, pour ce que devient un credit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destinataire {
    Urssaf,
    /// Un organisme complementaire, dont le versement porte des composants (bloc S21.G00.55).
    Complementaire,
    Dgfip,
    /// Agirc-Arrco, Conges Spectacles, France Travail : aucun texte particulier.
    Autre,
}

/// Ce qu'un versement ecrit (S21.G00.20.005, jamais negatif) et le credit que la somme due laisse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AVerser {
    pub montant: Montant,
    /// Ce que la somme due avait de negatif (0 sinon).
    pub credit: Montant,
}

/// Le versement d'une somme due `du` (deja arrondie comme l'organisme l'attend) : elle-meme, ou zero et le credit.
pub fn a_verser(du: Montant) -> R<AVerser> {
    let (montant, credit) = droit::grammaire::calculs()?.mesures.manieres.credit_d_un_organisme.ecrit(du);
    Ok(AVerser { montant, credit })
}

/// La reprise d'un credit Urssaf (guide Urssaf, § 6.4) : `courant`, le bordereau du mois (22.005) ; `credit`, ce que les
/// bordereaux des mois corriges ont de negatif (positif ici). Le versement du mois est le bordereau moins le credit, dans
/// la limite du bordereau ; `deduit` est ce qui a ete repris, le reste demeure a l'Urssaf.
pub fn reprise_urssaf(courant: Montant, credit: Montant) -> R<(AVerser, Montant)> {
    let deduit = credit.max(Montant::ZERO).min(courant.max(Montant::ZERO));
    let v = a_verser(courant - deduit)?;
    Ok((AVerser { montant: v.montant, credit: credit.max(Montant::ZERO) - deduit + v.credit }, deduit))
}

/// LE CREDIT D'UN ORDRE DE PAIEMENT (`declarations::dsn::OrdreDePaiement.credit`), tel que la page le dit : combien, ce que la
/// compagnie fait, et le texte qui le dit ; les deux montants au centime.
#[derive(Clone, Debug, PartialEq)]
pub struct Credit {
    /// Ce que la compagnie a verse en trop et qui n'est pas repris par ce versement.
    pub reste: Montant,
    /// Ce que ce versement reprend deja (l'Urssaf seulement).
    pub deduit: Montant,
    /// Le titre de l'encart (« Trop versé : 65,72 € »).
    pub titre: String,
    pub que_faire: String,
    /// Les textes qui le disent.
    pub selon: Selon,
}

/// Ce que devient le credit d'un versement : `reste`, le credit que le versement ne reprend pas ; `deduit`, ce qu'il
/// reprend (l'Urssaf seulement). `None` quand il n'y a rien a dire.
pub fn credit(dest: Destinataire, reste: Montant, deduit: Montant) -> R<Option<Credit>> {
    if reste <= Montant::ZERO && deduit <= Montant::ZERO {
        return Ok(None);
    }
    let textes = droit::avis::textes()?;
    const DEMANDER: &str = "Aucun texte relevé ne dit comment l'organisme rend ce crédit : demandez-lui s'il vous le \
rembourse ou le déduit d'une prochaine échéance.";
    let (titre, que_faire, selon) = match dest {
        Destinataire::Urssaf if reste <= Montant::ZERO => (
            format!("Trop versé déduit : {}", euros(deduit)),
            "Ce qui a été payé en trop sur un mois corrigé est retiré de ce versement, dans la limite du bordereau du \
mois. Rien d'autre à faire ; si la somme est importante, le guide Urssaf conseille de l'expliquer à votre Urssaf par \
le service en ligne « échange avec mon Urssaf »."
                .to_string(),
            Selon::from(&textes.credit_de_l_urssaf),
        ),
        Destinataire::Urssaf => (
            if deduit > Montant::ZERO {
                format!("Trop versé : {} déduits, {} à réclamer", euros(deduit), euros(reste))
            } else {
                format!("Trop versé : {} à réclamer", euros(reste))
            },
            format!(
                "Le trop versé dépasse le bordereau de ce mois : {}{} ne peuvent pas en être déduits. Contactez votre \
Urssaf (service en ligne « échange avec mon Urssaf ») pour qu'elle vous les rende ou les impute.",
                if deduit > Montant::ZERO { "ce versement tombe à zéro, et les " } else { "les " },
                euros(reste)
            ),
            Selon::from(&textes.credit_de_l_urssaf),
        ),
        Destinataire::Complementaire => (
            format!("Trop versé : {}", euros(reste)),
            format!(
                "Rien à payer ce mois-ci : les corrections font plus de cotisations en moins que le mois n'en doit. Le \
versement est déclaré à zéro, le crédit dans les composants de versement. {}",
                DEMANDER
            ),
            Selon::from(&textes.credit_d_une_complementaire),
        ),
        Destinataire::Dgfip => (
            format!("Prélèvement à la source en trop : {}", euros(reste)),
            "Rien à reverser ce mois-ci : les régularisations rendent plus que le mois ne retient. Demandez le \
remboursement au service des impôts des entreprises, par la messagerie sécurisée de votre espace professionnel sur \
impots.gouv.fr."
                .to_string(),
            Selon::from(&textes.credit_du_prelevement),
        ),
        Destinataire::Autre => (
            format!("Trop versé : {}", euros(reste)),
            format!(
                "Rien à payer ce mois-ci : les corrections font plus de cotisations en moins que le mois n'en doit. Un \
versement ne peut pas être négatif : il est déclaré à zéro, et le crédit reste dans les cotisations des salariés. {}",
                DEMANDER
            ),
            Selon::from(&textes.versement_jamais_negatif),
        ),
    };
    // Les guillemets ne se separent pas de ce qu'ils citent en fin de ligne (« échange avec mon Urssaf »).
    let que_faire = que_faire.replace("« ", "«\u{a0}").replace(" »", "\u{a0}»");
    Ok(Some(Credit { reste: reste.max(Montant::ZERO).au_centime(), deduit: deduit.au_centime(), titre, que_faire, selon }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Montant {
        socle::grandeurs::lu::norme(s).unwrap()
    }

    /// Un versement n'est jamais negatif (S21.G00.20.005, « non signe, valeur zero autorisee ») : une somme due negative
    /// s'ecrit 0.00 et devient un credit (`atelier/reference/norme-dsn/texte/bloc-S21.G00.20.txt`).
    #[test]
    fn une_somme_due_negative_se_verse_a_zero_et_laisse_un_credit() {
        assert_eq!(a_verser(d("12.30")).unwrap(), AVerser { montant: d("12.30"), credit: Montant::ZERO });
        let v = a_verser(d("-65.72")).unwrap();
        assert_eq!((socle::grandeurs::ecrit::norme::montant(v.montant).as_str(), v.credit), ("0.00", d("65.72")));
    }

    /// Guide Urssaf, § 6.4 : 2000 dus en fevrier, 400 trop verses en janvier, 1600 verses ; la deduction s'arrete au
    /// bordereau courant, le reste demeure a l'Urssaf (`atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation.txt`).
    #[test]
    fn la_reprise_urssaf_s_arrete_au_bordereau_du_mois() {
        let (v, deduit) = reprise_urssaf(d("2000.00"), d("400.00")).unwrap();
        assert_eq!((v.montant, v.credit, deduit), (d("1600.00"), Montant::ZERO, d("400.00")));
        let (v, deduit) = reprise_urssaf(d("300.00"), d("400.00")).unwrap();
        assert_eq!((v.montant, v.credit, deduit), (d("0.00"), d("100.00"), d("300.00")));
        let c = credit(Destinataire::Urssaf, v.credit, deduit).unwrap().unwrap();
        assert!(c.titre.contains("300,00") && c.titre.contains("100,00"), "le titre dit le deduit et le reste a reclamer : {}", c.titre);
    }
}
