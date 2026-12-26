# Les messageries : leurs serveurs IMAP et SMTP, et le mot de passe d'un logiciel de messagerie (relevé du 14/12/2026)

Relevé pour le ticket #952 : la boîte courriel d'une compagnie peut être chez n'importe quelle messagerie (Léandre,
14/12/2026). Ses serveurs se disent avec elle ; une messagerie dont la page d'aide est ici les propose, d'après le domaine
de l'adresse. Une messagerie sans page ici ne propose rien.

Pages relevées le 14/12/2026 par `curl -L` (en français), puis transcrites par `pandoc -f html -t plain --wrap=none` (le
texte entier de la page, navigation comprise ; aucune retouche) ; la page d'OVHcloud, servie en Markdown, par `pandoc -f
markdown -t plain --wrap=none`. Les originaux, d'entreprises privées, vont au dépôt privé
(`reference-privee/sources/messageries/`) ; leurs condensats SHA-256 sont donnés ici.

| fichier | d'où | SHA-256 de l'original |
|---|---|---|
| `google-gmail-imap-smtp-20261214.txt` | https://developers.google.com/workspace/gmail/imap/imap-smtp?hl=fr (mise à jour du 03/11/2026) | `14c0968a6cbf35b11f311c358b4c12ea3e0051c0deeb3507c136cdcbfa551d2b` |
| `google-mots-de-passe-d-application-20261214.txt` | https://support.google.com/accounts/answer/185833?hl=fr | `2e916c09b6da6c80c6296168e2719f90e2e405f16abaf06395186c7d27cfe56e` |
| `orange-mail-orange-configurer-manuellement-20261214.txt` | https://assistance.orange.fr/mobile-tablette/tous-les-mobiles-et-tablettes/installer-et-utiliser/utiliser-internet-mail-et-cloud/mail/l-application-mail-de-votre-telephone/parametrer-et-configurer/comment-configurer-manuellement-l-acces-a-votre-boite-mail-orange-avec-votre-mobile-huawei-sous-android-_334922-869230 | `ca114c3da2d2ed5f5458a354e3355af19d548da29969208d0a4f749e506e85eb` |
| `free-email-application-de-messagerie-20261214.txt` | https://assistance.free.fr/articles/609 | `cd428bf823a05655cc5683418eb7a54d1b2d19a651371e80a16bb59d73925403` |
| `sfr-configurer-messagerie-20261214.txt` | https://assistance.sfr.fr/sfrmail-appli/sfrmail/configurer-messagerie-recevoir-email-sfr.html | `3cb16c0ba0aa7cb9e683dee562c2ca2c48a96819ba7b3bc557fe8cf505521958` |
| `laposte-parametrer-logiciel-de-messagerie-20261214.txt` | https://postmaster.laposte.net/kb/guide/fr/comment-parametrer-laposte-net-sur-mon-logiciel-de-messagerie-suite-a-larret-des-protocoles-en-clair-non-cryptes-QVucxkFcED | `064660048ddb8c36bfcf80e4cba35e494a7271c15eef8200f5142454de23855f` |
| `apple-icloud-reglages-serveur-mail-20261214.txt` | https://support.apple.com/fr-fr/102525 | `8e8cfd04dccb2afa6e1bc5c9d3fa9aff7ed8db1d977ba99410918ea74b252671` |
| `yahoo-imap-reglages-20261214.txt` | https://help.yahoo.com/kb/SLN4075.html?locale=fr_FR | `bb1b6cc0298dff55d9b18219fd5714fa4007cc9a4b7fa6a553890c115a6c503b` |
| `microsoft-outlook-com-pop-imap-smtp-20261214.txt` | https://support.microsoft.com/fr-fr/office/param%C3%A8tres-pop-imap-et-smtp-pour-outlook-com-d088b986-291d-42b8-9564-9c414e2aa040 | `590b8ea577efa0ba79082c5355ed8fd706464710ec263a85e4c927c25c626db4` |
| `ovh-mx-plan-premiers-pas-20261214.txt` | https://docs.ovhcloud.com/fr/guides/web-cloud/email-and-collaborative-solutions/mx-plan/email-generalities.md | `627b92e025dc2a9a632389420fe816a3d9c272e90d90be2ccbec19d0960f1ed8` |
| `microsoft-imap-smtp-oauth2-20261226.txt` | https://learn.microsoft.com/en-us/exchange/client-developer/legacy-protocols/how-to-authenticate-an-imap-pop-smtp-application-by-using-oauth (en anglais, relevée le 26/12/2026) | `4dd0ed77fc58eed908182e3c9b7fb2f97760f75c5a3f19dee9d3f5d9bb4829c0` |
| `microsoft-code-d-autorisation-oauth2-20261226.txt` | https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-auth-code-flow (en anglais, relevée le 26/12/2026) | `c70c0f91435772d627ff0d7b594da26b3c819becb4e85b92056d9f6e8309c674` |
| `microsoft-adresses-de-retour-20261226.txt` | https://learn.microsoft.com/en-us/entra/identity-platform/reply-url (en anglais, relevée le 26/12/2026) | `0c4e575ba23b45ad632dc06389a439be7c2ba6567839738e89a90e00c4d638c9` |
| `microsoft-jetons-de-rafraichissement-20261226.txt` | https://learn.microsoft.com/en-us/entra/identity-platform/refresh-tokens (en anglais, relevée le 26/12/2026) | `7f7bac5dc01fe4085b1656194ae9252e42e021f04279b717f605e6eb9539e167` |
| `microsoft-permissions-oauth2-20261226.txt` | https://learn.microsoft.com/en-us/entra/identity-platform/scopes-oidc (en anglais, relevée le 26/12/2026) | `50bca6fdfe583cba21eb6840eb1868675de01050c95fa180c14eca30907c537a` |
| `microsoft-declarer-une-application-20261226.txt` | https://learn.microsoft.com/en-us/entra/identity-platform/quickstart-register-app (en anglais, relevée le 26/12/2026) | `8902aa57afa3cea47cd473d1a6771ea02ce9aa8979c41cbbd5efbbc28ec45807` |
| `microsoft-ajouter-une-adresse-de-retour-20261226.txt` | https://learn.microsoft.com/en-us/entra/identity-platform/how-to-add-redirect-uri (en anglais, relevée le 26/12/2026) | `576f55a6cadf86dbb975052faf086c3c49c5e498b3c3e7463f2ac2c44de9a860` |
| `microsoft-365-smtp-authentifie-20261226.txt` | https://learn.microsoft.com/en-us/exchange/clients-and-mobile-in-exchange-online/authenticated-client-smtp-submission (en anglais, relevée le 26/12/2026) | `c92b0be00e97308d6ce2d3bf13993c9b02ae19c2f12f71e307a2e76020fd3829` |
| `microsoft-365-imap-smtp-20261226.txt` | https://learn.microsoft.com/en-us/exchange/clients-and-mobile-in-exchange-online/pop3-and-imap4/pop3-and-imap4 (en anglais, relevée le 26/12/2026) | `80e6ba27ce8f05c0f48e89d3ce457a81dae31775145cba00a01ac3646da77747` |
| `microsoft-editeur-verifie-20261226.txt` | https://learn.microsoft.com/en-us/entra/identity-platform/publisher-verification-overview (en anglais, relevée le 26/12/2026) | `0aa242e66923b88e4063900769caa71de816cb5eceb3524355bc9e6783b8dcb6` |

## Ce qu'on en lit

- **Gmail** : IMAP `imap.gmail.com`, 993, « SSL/TLS implicite » ; SMTP `smtp.gmail.com`, 465, « SSL/TLS implicite ». Le
  mot de passe : « Pour créer un mot de passe d'application, vous devez activer la validation en deux étapes dans votre
  compte Google. »
- **Orange** : `imap.orange.fr`, 993, SSL/TLS ; `smtp.orange.fr`, 465, SSL/TLS ; « Nom utilisateur : adresse mail
  Orange », « Mot de passe : mot de passe de messagerie ». La page fait aussi décocher « Exiger identification » pour le
  serveur sortant : le moteur s'identifie toujours (voir plus bas).
- **Free** : `imap.free.fr`, « port sécurisé SSL 993 » ; `smtp.free.fr`, « ports sécurisés STARTTLS 587 ou 465 », et
  « utilisez le serveur sortant smtp.free.fr sur le port 587 par défaut ».
- **SFR** : « Pour toutes les boîtes mail @sfr.fr, @neuf.fr, @cegetel.net, et @9online.fr » ; `smtp.sfr.fr`, « port :
  465 avec SSL/TLS » ; `imap.sfr.fr`, port 993.
- **La Poste** : `imap.laposte.net`, 993 ; `smtp.laposte.net`, 587, la sécurité dite « SSL/TLS (ou SSL ou TLS) ».
- **iCloud** : `imap.mail.me.com`, 993 ; `smtp.mail.me.com`, 587, « Authentification SMTP obligatoire : oui », « Nom
  d'utilisateur : votre adresse e-mail Mail iCloud complète (par exemple, johnappleseed@icloud.com, et non
  johnappleseed) » ; « Mot de passe : générez un mot de passe pour application. » Pour l'IMAP, la page dit que le nom
  d'utilisateur est « généralement » la partie avant l'arobase, et l'adresse entière si la connexion échoue.
- **Yahoo Mail** : `imap.mail.yahoo.com`, 993, « SSL requis : Oui » ; `smtp.mail.yahoo.com`, « 465 ou 587 » ; « Mot de
  passe - Générer un mot de passe d'application ».
- **Outlook.com** : `outlook.office365.com`, 993 ; `smtp-mail.outlook.com`, 587 ; « L'accès POP & IMAP est désactivé par
  défaut » ; « Outlook.com nécessite l'utilisation de Modern Auth / OAuth2 » : pas de mot de passe, un jeton.
- **Microsoft 365** (la boîte d'une organisation, sur son domaine) : `outlook.office365.com`, 993 ; `smtp.office365.com`,
  587 ; « must also support OAuth 2.0 authentication ». L'envoi se permet boîte par boîte (« Authenticated SMTP »).
- **Le jeton** (`microsoft-imap-smtp-oauth2`) : permissions `IMAP.AccessAsUser.All`, `SMTP.Send` et `offline_access` ; IMAP
  `AUTHENTICATE XOAUTH2 <base64>` ; SMTP `AUTH XOAUTH2`, 334, puis le base64 ; l'exemple chiffré est rejoué par un test.
- **L'accord de la personne** (`microsoft-code-d-autorisation-oauth2`) : la fenêtre `/authorize`, le code échangé à
  `/token` ; une application de bureau n'envoie pas de secret ; un jeton de rafraîchissement neuf remplace l'ancien. Il
  s'éteint en 90 jours sans usage, ou si le mot de passe du compte change (`microsoft-jetons-de-rafraichissement`).
- **L'adresse de retour** : `http://localhost`, dont le port est ignoré (`microsoft-adresses-de-retour`).
- **L'application se déclare une fois**, par l'éditeur (`microsoft-declarer-une-application`,
  `microsoft-ajouter-une-adresse-de-retour`) ; un éditeur non vérifié peut voir une organisation demander l'accord de son
  administrateur (`microsoft-editeur-verifie`).
- **OVHcloud (MX Plan)** : `imap.mail.ovh.net` ou `ssl0.ovh.net`, 993 ; `smtp.mail.ovh.net` ou `ssl0.ovh.net`, 465. Ses
  adresses sont sur le domaine de la compagnie, qui ne nomme pas OVHcloud : aucun domaine ne la propose ; la compagnie
  tape ses serveurs.

## Ce qui est une inférence

- **Le domaine d'une adresse nomme sa messagerie** : SFR (ses quatre domaines) et iCloud (`icloud.com`, dans l'exemple
  du nom d'utilisateur) le disent dans leur page ; pour Gmail (`gmail.com`), Orange (`orange.fr`), Free (`free.fr`),
  La Poste (`laposte.net`), Yahoo Mail (`yahoo.fr`, `yahoo.com`) et Outlook.com (`outlook`, `hotmail`, `live`, `msn`, ses
  noms successifs), c'est le domaine qui porte le nom de la messagerie.
- **Le port 587 se joint par STARTTLS, tout autre par TLS implicite** (`envois::courriel`) : Free et iCloud le disent
  du 587 ; La Poste dit « SSL/TLS » pour son 587, et le moteur y fait STARTTLS. Yahoo Mail offre 465 ou 587 : 465 est
  proposé.
- **Le nom d'utilisateur est l'adresse entière** pour toutes : le moteur s'identifie par l'adresse de la boîte. Pour
  l'IMAP d'iCloud, c'est le second essai que la page conseille.

## Où le moteur s'en sert

- `logiciel/donnees/messageries-base.json` : chaque messagerie, ses domaines, ses serveurs et ce qu'elle dit du mot de
  passe, chacun avec sa `source` (vérifiée dans ces transcriptions par `moteur/tests/fichiers/sources.rs`) ; lu par
  `compagnie::boite::messagerie_de`.
- `routes::coffre` (`coffre-etat`, l'écran des mots de passe) : les cases des serveurs de la boîte courriel montrent ceux
  de la messagerie de l'adresse posée, quand rien n'est écrit, et la case du mot de passe dit ce que sa page en dit ;
  `coffre-poser` les nomme dans son refus quand un serveur manque.
- `envois::courriel::mot_de_passe_refuse` : la phrase d'un mot de passe refusé vaut pour toute messagerie, Gmail, iCloud
  et Yahoo Mail disant chacune qu'un logiciel de messagerie s'y connecte par un mot de passe d'application.

- `envois::microsoft`, `envois::courriel` (`xoauth2`, `microsoft_refuse`, `microsoft_refuse_l_envoi`) et `compagnie::boite`
  (`SecretDeLaBoite`, `jeton_d_acces`) : la boîte chez Microsoft, son accord, son jeton et ses refus.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`moteur-atelier empreintes`).

- `apple-icloud-reglages-serveur-mail-20261214.txt` : `e4c133f953de75f54dd12124e8b2339936431f22a0e752de1d7e178f2ac42e54`
- `free-email-application-de-messagerie-20261214.txt` : `3a3f3db8a3eed50af6964a642384c841f48d239721f2780e42ca1de797c98319`
- `google-gmail-imap-smtp-20261214.txt` : `93f99238dffd9017c85c291795c6c2a5cde63f6ffccebce0380cb2962baf45a2`
- `google-mots-de-passe-d-application-20261214.txt` : `f69b123f6dc3a37ce68a06c530f4a6bf1ac82f97add7df74670085a51dc17a22`
- `laposte-parametrer-logiciel-de-messagerie-20261214.txt` : `424ce08fbea45be50aafee2046a0bc43b72c465f5a7d7a85dda17e2de06e6c7a`
- `microsoft-365-imap-smtp-20261226.txt` : `580c58969932246b511f0fec5c488761946618cedac81b145c801b8a91892f2e`
- `microsoft-365-smtp-authentifie-20261226.txt` : `8ebe3fd785a85b1217ff347ba5be2840c1d3a964ad7a51964200e213d348529a`
- `microsoft-adresses-de-retour-20261226.txt` : `77c4108a3bf0746e5065af02b7ac013056776ff4516794447eadfd2fbb5caf7c`
- `microsoft-ajouter-une-adresse-de-retour-20261226.txt` : `ef22f9b9f612adc2561b38e29dc77cbd667e2e1bc267f31195be87de425b64ce`
- `microsoft-code-d-autorisation-oauth2-20261226.txt` : `76626f1244c117e3fc96cd03cb7da6834e0ace72899c5ab9b56d9a35b4f0013c`
- `microsoft-declarer-une-application-20261226.txt` : `314a38738d48998285c96955c2071f65d61eeda8cd9c14cad81e4f48cde0b4a1`
- `microsoft-editeur-verifie-20261226.txt` : `e08575bfaa22b2991712217f0c6f4930d80222f380b63d2675d41e1e28dfdfe0`
- `microsoft-imap-smtp-oauth2-20261226.txt` : `c97757430a583b413a9360aa152a6a38cf9eba27686f4f8da38571027cc54e2a`
- `microsoft-jetons-de-rafraichissement-20261226.txt` : `0cf8998b8ef1c8189648058ad915172a5fd5527719a5a2ee6281644e165b6f0b`
- `microsoft-permissions-oauth2-20261226.txt` : `406f413a4513e06927731feae7b52ec1efbee411c5c3d7e781e7ee34d05413cc`
- `microsoft-outlook-com-pop-imap-smtp-20261214.txt` : `0bc601c18bf1744dc3d4cbfc4b93adc0c7c4a11181c76243fc8ec10b13d8feaa`
- `orange-mail-orange-configurer-manuellement-20261214.txt` : `3370ac52e3bac90b4ea0c422d732d27f70c69e4e2873b21445c256557e95fdaa`
- `ovh-mx-plan-premiers-pas-20261214.txt` : `055af709d4fde983cc6cd9558344f9109a0ce69d97d1b999b1ee2da44ea0d729`
- `sfr-configurer-messagerie-20261214.txt` : `d4a7c2a933e1b5c2ef9c6cffa402318a138b8624609aab9f71576632e47c199d`
- `yahoo-imap-reglages-20261214.txt` : `aa9002ed0aa2a8c8c6622325c38a5c5fbffc0f0cdd6df82af729723382d76892`
