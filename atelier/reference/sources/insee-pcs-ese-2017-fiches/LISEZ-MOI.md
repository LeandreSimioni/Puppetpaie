# `insee-pcs-ese-2017-fiches/`

Les fiches de rubriques de la PCS-ESE 2017 de l'Insee, le texte de leur page
(`https://www.insee.fr/fr/metadonnees/pcsese2017/rubriqueRegroupee/<code>`, publiée le 19/12/2025), déposées le
15/10/2026 : 353b, 353c, 354b, 354c, 354e, 354f, 465b, 637c. Déposées le 03/12/2026, le texte de la page converti
par `pandoc`, les fiches des emplois permanents du spectacle (administration, accueil, billetterie) : 372c, 373c,
373d, 374d, 375b, 461b, 461d, 461f, 462e, 464a, 478a, 534a, 541b, 541c, 541d, 542a, 543b, 543h, 544a, 552a, 554g,
561b, 561c, 564b ; et, de même, celles de la filière salle et restauration des cabarets (annexe 3 de la 3090,
titre VII) : 377a, 468a, 488a, 561d, 561e, 561f, 636d ; et, de même, celles des derniers emplois permanents de la
3090 et de la 1285 : 372d, 425a, 435b, 543f, 643a, 684a. La table entière des codes, sans les définitions, est `../dsn-nomenclatures/table-PCSESE-20260924.txt`.

## Où le moteur s'en sert

- `droit::fiche::CodePcsEse::statut_de_sa_fiche` : le statut (artiste ou technicien) que la fiche d'un code fonde, et
  lui seul. Artiste : 354b, 354c, 354e (« dans le cadre d'un spectacle vivant ou audiovisuel », l. 35) et 354f
  (« Artistes du cirque et des spectacles divers », l. 34). Technicien : 465b (« une activité d'ordre technique »,
  l. 35) et 637c (« il ne leur est pas reconnu une activité de création », l. 36). 353b et 353c ne fondent ni l'un ni
  l'autre : 353b range un « Producteur réalisateur » (l. 54), 353c le réalisateur et le régisseur général ensemble
  (l. 51-52). Un code sans fiche déposée ne fonde rien.
- Une fiche classe une profession ; elle ne dit pas le statut d'artiste du spectacle, ni celui de
  technicien. Ranger tout un code d'un côté se lit dans l'intitulé et la définition de la rubrique, que certains de ses
  métiers ne suivent pas : 354b compte un « Accordeur » (l. 54) ; 354f un « Mannequin », un « Présentateur », un
  « Animateur (radio, télévision » (l. 47, 56, 59) ; 465b des « tâches technico-administratives » (l. 35). Le statut
  ainsi posé se corrige sur la fiche du salarié.
- `droit::emplois::Metier::pcs_ese_dans` (que lisent `resoudre` et `controler_fiche`) : la PCS-ESE qu'une convention
  donne à un emploi qu'elle classe dans une catégorie dont la fiche Insee de sa PCS ne veut pas, quand la table par
  catégorie ne la remplace pas (`pcs_selon_la_convention` de `logiciel/donnees/emplois-base.json`) : cadres dans la
  1285, le programmateur prend la 353b (« responsables de programmation [...] des spectacles », l. 34), le responsable
  presse et communication la 375b (« Cadres des relations publiques et de la communication »), et, au plus proche (décision D17 de l'éditeur), le
  responsable de billetterie la 374d (« Cadres commerciaux des petites et moyennes entreprises ») et le responsable de
  l'accueil la 373d (« Cadres des autres services administratifs des petites et moyennes entreprises »).
- `droit::emplois::resoudre` : la PCS-ESE (S21.G00.40.004) d'un métier du catalogue dont l'engagement dit le niveau
  suit la catégorie de ce niveau (de même pour un métier que la convention du contrat classe autrement que le catalogue
  par défaut, `cadre_selon_la_convention`, `statut_selon_la_convention` : l'infographiste agent de maîtrise de la 1285
  prend la 465b) (`pcs_par_categorie` de `logiciel/donnees/emplois-base.json`), quand sa PCS du
  catalogue est une de celles que l'entrée remplace (`remplace`, parmi 353c, 465b, 637c) : un cadre 353c (catégorie
  agrégée 3, « Cadres », l. 32 ; 637c renvoie le chef costumier « cadre » en 353c, l. 70), un agent de maîtrise 465b
  (catégorie agrégée 4, « Professions intermédiaires », l. 32, qui « comprend également les personnels techniques
  exerçant des fonctions d'encadrement », l. 35 ; la norme DSN range l'agent de maîtrise en profession intermédiaire,
  40.002 = 05 ; 637c renvoie le chef machiniste « non cadre » en 465b, l. 74). Un employé n'a pas de rubrique unique
  (637c ou 465b selon le métier) : il garde celle du catalogue, sauf la 353c, dont toutes les professions sont
  « cadre » : les fiches renvoient en 465b le non-cadre de ses professions (353c, l. 83 ; 637c, l. 69 et
  74 ; 465b, l. 60), il y prend la 465b. Hors catalogue, la PCS reste celle de la fiche.
- `droit::emplois::FicheDuCatalogue::dire_la_pcs` : le code que la compagnie donne elle-même à un métier (Configuration ›
  Métiers, « Avancé ») passe avant toutes ces règles.
- `logiciel/donnees/emplois-base.json` : la `pcs_ese` des emplois permanents du catalogue (codes `CAT-`, sans
  annexe), chacune avec la profession de la fiche que sa `note` cite, ou celle de la profession la plus proche (décision D17 de l'éditeur) quand aucune fiche ne
  nomme le métier (la billetterie, le contrôle des billets, la réservation, l'écailler, le saucier, le webmaster, la
  médiation).
- L'import le lit pour une fiche neuve dont la DSN ne nomme aucun métier (`routes::import`, `fiche_salarie`) : hors de
  ces six codes, le statut reste vide et le calcul le demande.

## Empreintes

Le SHA-256 de chaque fichier de ce dossier, tel que déposé (`textes empreintes`).

- `353b.txt` : `9738ee51eddc01a5cc343c9aae291f1288b2280115840918b25a848f8b9b0556`
- `353c.txt` : `53ae5c99aa175d94f5e2e05b9a925b897a8127ce3ec81aae4be6dd1b6943a8da`
- `354b.txt` : `f499486370e0e3b2ee56b3deb869c17fa6fe19e3dab3c3971179b38f136f8d51`
- `354c.txt` : `12de43e53595e4cd0f3fe725840f47acb3646703738145e3e9216c720b3b16d3`
- `354e.txt` : `4a57d0ddf29052a8bbd761ec4436670580abb43c4565fea94102a73a1d07af78`
- `354f.txt` : `a63dc3469a7187094b85e9b5dc14eec6c725c9f809c7b1f605321a70525e8704`
- `372c.txt` : `d074e1353ceb449114d987e7e0657a36c0b9ffaa157e8b70b0f33675d1515b3d`
- `372d.txt` : `c65a810ebe5779fed0ece9bdd69307d4d0c5f98932261a93df4cf6dbf8322dfb`
- `373c.txt` : `dbab7611d107b4ccd4333d1d6a7e7fde24ad471186c6c321d1580262cd5abc6c`
- `373d.txt` : `117291173caeb4f84d7496785421ac267f57824b6bfe6bdbc16d83edaf352a68`
- `374d.txt` : `64f3ed02b49ec2dd8fe09c3ca962af579a3901715767bd2c92f17eb0b99d8778`
- `375b.txt` : `ebccb2d202d10a5c58ab7c94cca5b678f6665756a25ea45bfc4691eac755716e`
- `377a.txt` : `81e0ab5e998b2b364d042c76e7d05b147a4807174de3a7d2be20fa35b133fdd4`
- `425a.txt` : `1d084202f7a01c4a37fe620fa7ed42219d86285455419c3e30b21c8553b80c8d`
- `435b.txt` : `33b6d9f073517c9ae9dd284af4480baab9867d96cb552a5aaee6090adc77d0ca`
- `461b.txt` : `e3ede0876e76311e366c00f01fd3b06946bd5fe401de471ac00549cac67f5679`
- `461d.txt` : `3db2d039dcca257565f7b2dd1472be37e3587d63170fa226c63ef6816a687cf2`
- `461f.txt` : `6a127eef3624c47ed47064c8a9d8a464350e12af2faef90f6f45408743050558`
- `462e.txt` : `f0b4929dfed661a157cce7ebd8f3b4427d5e5c12997b6468744e0cea5900cd05`
- `464a.txt` : `f151b2b564a4695b4c14da693955212ff85d322d4a95cb003ceac2112b212b5e`
- `465b.txt` : `8bb787f4e7cfbd6b39e53d7e6a91ed4c3efe9b3c33d7f3747a3c8aafce2b898e`
- `468a.txt` : `4a77f6f63e0d9274251694614be0ec1eaeeb5699bf692ab88f521af4b4cdd99b`
- `478a.txt` : `d1f356b9558decd055a2aba4b9cfe5d3372946051d7b9a81fd6796c4d69cb726`
- `488a.txt` : `27849abb4b1c021e787a63e6df57d06d05fd31d507edd73cd6cd99cb37bbc806`
- `534a.txt` : `8e8b48546b0a8adcd83c322541111894899ca99b20870e72095dea42fdd4827a`
- `541b.txt` : `4e4f1c5b393324e3462137290abf8797141ed0530c1d5004f56e3109956505ec`
- `541c.txt` : `0a493b2bdcc6c0fb089167550bd8f330338e6c81dc41f4e825a33b25f2f05fc2`
- `541d.txt` : `455a86814c5ba46bc1346509c9e84658e564ba8234345a30b31da40aa31d47d3`
- `542a.txt` : `61cf64294e177243ccbdde87c102d1c07b03d3b72f146f6617d0f3ded10578d5`
- `543b.txt` : `ce2fcb5744fa34d0f96ae37a969f1f1a0944f92a9f93ed46600d6683aafa83f5`
- `543f.txt` : `67e307ac95ecba33e5881b0ae05404cd17febc717f5232a6cfdffeb06bec56bf`
- `543h.txt` : `d459f38ec96324e8fbd37f5ad33b74c6d170dcd8afacb41151b262f7c8324238`
- `544a.txt` : `1edf7956d73e4d5cf4786ba6166fc9ccf883a45a3a0f74079422e923f66767b1`
- `552a.txt` : `0ff5fcfbdce94bd6317208aec76bfba3e32c52d262b26c75887eb6146c3189b0`
- `554g.txt` : `ace72be36fbc27f79f4445f142f61ea17399545ddf753be8bfc451fe92ac2e5a`
- `561b.txt` : `aa65208d36b0a4c51a76315d7130e94de7722631ab1eade50bc4bf29bd04cd4c`
- `561c.txt` : `d1dd2448dc5d219d4a1fba100d334c26401ddf2307c9f30921ead13651e79e38`
- `561d.txt` : `f15c03f41c23dd4e45559348f9d8c9b7bf06d95cbbae3e695af8356c065a5738`
- `561e.txt` : `f807bd6c0b28565d43a37428131f36dd697cfcd53e52c06176fff0b1f43f97e1`
- `561f.txt` : `056cd7847485cf71bd47e9bc212880636cb519b890ee47533955d86d52774ace`
- `564b.txt` : `7b967611d9ab720b99aae5feb7865a56e97856224fb7813d2b2aa88e3e1bd383`
- `636d.txt` : `656d609a78707947cf4a9e9448a0a11f63e463d66d0731b871b56c4195e4f24b`
- `637c.txt` : `d2bb5ab088cbb11c273fe2c43ecbccd434bd6c9793c6c9f01d079650aad37864`
- `643a.txt` : `7643acbcc08885886f1b7d03e30764c3545cfb10dd3df114689a5ebeb26823ba`
- `684a.txt` : `3fb124b1d934e35886597a28c6d46b5a84c57a4b91c97d3f105e54aee156f8d7`
