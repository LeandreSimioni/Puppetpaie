//! La boite simulee des compagnies fictives : elle garde ce qu'on lui envoie, sans rien envoyer. Et ce que l'IMAP de
//! Microsoft recoit du jeton d'une boite.

use envois::courriel::{BoiteSimulee, Courriel, Identification, Imap, SorteDeRefusDeLaBoite};

use crate::outils::dossier_de_test;

#[test]
fn boite_simulee_garde_sans_envoyer() {
    let r = dossier_de_test("courriel", "boite-envoi");
    let fiche: droit::fiche::ChampsEntreprise = socle::forme::lire_texte(r#"{"signataire": {"email": "direction@demo.invalid"}}"#, "la fiche").unwrap();
    let mut b = BoiteSimulee::nouvelle(&r, &fiche).unwrap();
    let m1 = b"From: a@b.fr\nMessage-ID: <un.deux@demo.invalid>\nSubject: un\n\ncorps\n".to_vec();
    let m2 = b"From: a@b.fr\nSubject: sans identifiant\n\ncorps\n".to_vec();
    assert_eq!(b.envoyer(&m1).unwrap().texte(), "<un.deux@demo.invalid>");
    // Sans identifiant, la boite en donne un, comme un serveur.
    assert!(b.envoyer(&m2).unwrap().texte().contains('@'));
    // Chaque message est ecrit tel quel dans `courriels-simules/`, et nulle part ailleurs.
    let ecrits: Vec<Vec<u8>> =
        std::fs::read_dir(r.join("courriels-simules")).unwrap().map(|e| std::fs::read(e.unwrap().path()).unwrap()).collect();
    assert_eq!(ecrits.len(), 2);
    assert!(ecrits.contains(&m1) && ecrits.contains(&m2));
    b.fermer().unwrap();
}

/// Un serveur qui a deja tout repondu, et ce qu'on lui a ecrit.
struct DejaRepondu {
    repond: std::io::Cursor<&'static [u8]>,
    recu: std::rc::Rc<std::cell::RefCell<Vec<u8>>>,
}
impl std::io::Read for DejaRepondu {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        self.repond.read(b)
    }
}
impl std::io::Write for DejaRepondu {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.recu.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// L'exemple de Microsoft (`microsoft-imap-smtp-oauth2-20261226.txt`, « SASL XOAUTH2 ») : la meme adresse et le meme jeton
/// donnent la meme ligne ; et son « NO AUTHENTICATE failed. » est un refus de l'identification.
#[test]
fn le_jeton_d_une_boite_chez_microsoft_s_ecrit_comme_sa_page_le_montre() {
    let recu = std::rc::Rc::default();
    let flux = DejaRepondu { repond: std::io::Cursor::new(b"* OK The Microsoft Exchange IMAP4 service is ready.\r\nA0001 NO AUTHENTICATE failed.\r\n"), recu: std::rc::Rc::clone(&recu) };
    let jeton = Identification::Jeton(socle::secret::Secret::nouveau("EwBAAl3BAAUFFpUAo7J3Ve0bjLBWZWCclRC3EoAA"));
    let refus = Imap::ouvrir(flux, "test@contoso.onmicrosoft.com", &jeton, "INBOX").err().unwrap();
    assert!(refus.sorte == SorteDeRefusDeLaBoite::IdentificationRefusee);
    let ecrit = String::from_utf8(recu.borrow().clone()).unwrap();
    assert_eq!(ecrit, "A0001 AUTHENTICATE XOAUTH2 dXNlcj10ZXN0QGNvbnRvc28ub25taWNyb3NvZnQuY29tAWF1dGg9QmVhcmVyIEV3QkFBbDNCQUFVRkZwVUFvN0ozVmUwYmpMQldaV0NjbFJDM0VvQUEBAQ==\r\n");
}
