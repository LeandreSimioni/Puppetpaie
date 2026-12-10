// L'EMPREINTE DES SOURCES, que les `build.rs` de l'espace incluent (`include!`), et que le binaire de l'atelier refait a
// son lancement pour savoir s'il a ete compile sur les sources presentes (`atelier::fraicheur`) : FNV-1a 64 bits sur les
// fichiers des sources de la crate et de celles dont elle depend (`dossiers_des_sources`, lues dans les manifestes), sur
// les fichiers qu'elles rangent dans le programme (`ranges_par`) et sur le verrou de l'espace, dans l'ordre des noms ;
// chaque dossier, chaque fichier range, chaque manifeste et le verrou refont l'empreinte quand ils changent. Les noms sont relatifs au dossier de la crate (`base`) : la meme empreinte, d'ou qu'on la calcule. Un
// dossier ou un fichier qui ne se lit pas arrete le calcul en le disant : une empreinte qui l'aurait saute ne dirait plus
// ce qui est compile.

fn illisible(chemin: &std::path::Path, e: std::io::Error) -> ! {
    panic!("l'empreinte des sources ne lit pas {} : {}", chemin.display(), e)
}

/// Les fichiers sous `dossier` (relatif a `base`), dans l'ordre des noms, chacun nomme relativement a `base`.
fn fichiers(base: &std::path::Path, dossier: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let lu = base.join(dossier);
    let mut v: Vec<std::path::PathBuf> = Vec::new();
    for e in std::fs::read_dir(&lu).unwrap_or_else(|e| illisible(&lu, e)) {
        v.push(dossier.join(e.unwrap_or_else(|e| illisible(&lu, e)).file_name()));
    }
    v.sort();
    for p in v {
        if base.join(&p).is_dir() {
            fichiers(base, &p, out);
        } else {
            out.push(p);
        }
    }
}

/// LES DOSSIERS QUE LA MARQUE COUVRE, lus dans les manifestes : les sources (`src`) de chaque crate de l'espace dont la
/// crate `base` depend, de proche en proche, dans l'ordre ou ses manifestes les nomment, puis les siennes. `noter` :
/// dire a Cargo de refaire la marque quand un manifeste change (un `build.rs`). `aussi` : les crates de l'espace que la
/// marque couvre sans que `base` en depende, nommees par leur dossier ; leurs sources viennent avant celles de `base`.
fn dossiers_des_sources(base: &std::path::Path, aussi: &[&str], noter: bool) -> Vec<std::path::PathBuf> {
    let mut crates = vec![std::path::PathBuf::from(".")];
    let mut i = 0;
    while i < crates.len() {
        let manifeste = crates[i].join("Cargo.toml");
        let texte = std::fs::read_to_string(base.join(&manifeste)).unwrap_or_else(|e| illisible(&base.join(&manifeste), e));
        if noter {
            println!("cargo:rerun-if-changed={}", manifeste.display());
        }
        for nom in dependances_de_l_espace(&texte) {
            let d = std::path::Path::new("..").join(nom);
            if !crates.contains(&d) {
                crates.push(d);
            }
        }
        i += 1;
    }
    let mut dossiers: Vec<std::path::PathBuf> = crates[1..].iter().map(|c| c.join("src")).collect();
    for nom in aussi {
        let d = std::path::Path::new("..").join(nom).join("src");
        if !dossiers.contains(&d) {
            dossiers.push(d);
        }
    }
    dossiers.push(std::path::PathBuf::from("src"));
    dossiers
}

/// LES FICHIERS QU'UNE SOURCE RANGE DANS LE PROGRAMME : le chemin ecrit de chacun de ses `include_str!("…")` et
/// `include_bytes!("…")`, relatif au dossier de la source comme le compilateur le lit, rendu ici relatif a `base`. Ce que
/// le programme porte est une source comme le code ; ce qu'il ne porte pas (un fichier pose a cote, lu a l'execution,
/// comme ceux que la publication ecrit dans `logiciel/donnees/`) n'est pas dans la marque.
fn ranges_par(source: &std::path::Path, texte: &str) -> Vec<std::path::PathBuf> {
    let dossier = source.parent().unwrap_or(std::path::Path::new(""));
    let mut v = Vec::new();
    for ouverture in ["include_str!(\"", "include_bytes!(\""] {
        for morceau in texte.split(ouverture).skip(1) {
            if let Some((chemin, _)) = morceau.split_once('"') {
                v.push(sans_detour(&dossier.join(chemin)));
            }
        }
    }
    v
}

/// Le chemin `p` sans `.` ni `x/..` : un fichier range se nomme d'une seule facon, quelle que soit la source qui le range.
fn sans_detour(p: &std::path::Path) -> std::path::PathBuf {
    let mut v: Vec<std::path::Component> = Vec::new();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir if matches!(v.last(), Some(std::path::Component::Normal(_))) => {
                v.pop();
            }
            c => v.push(c),
        }
    }
    v.iter().collect()
}

/// Les crates de l'espace dont un manifeste depend : le dernier element du `path` de chaque dependance de ses tables
/// `[dependencies]` (et `[target.….dependencies]`). Celles de ses essais (`[dev-dependencies]`) et de sa construction
/// (`[build-dependencies]`) ne sont pas compilees dans la crate.
fn dependances_de_l_espace(manifeste: &str) -> Vec<String> {
    let mut des_dependances = false;
    let mut noms = Vec::new();
    for ligne in manifeste.lines().map(str::trim) {
        if ligne.starts_with('[') {
            des_dependances = ligne.ends_with("dependencies]") && !ligne.ends_with("dev-dependencies]") && !ligne.ends_with("build-dependencies]");
            continue;
        }
        if !des_dependances {
            continue;
        }
        if let Some((chemin, _)) = ligne.split_once("path = \"").and_then(|(_, reste)| reste.split_once('"')) {
            if let Some(nom) = std::path::Path::new(chemin).file_name() {
                noms.push(nom.to_string_lossy().into_owned());
            }
        }
    }
    noms
}

/// L'empreinte des sources de la crate `base`, de celles qu'elle nomme `aussi` et du `verrou` (relatif a `base`).
/// `noter` : un `build.rs`, qui dit a Cargo quoi surveiller.
fn empreinte_des_sources(base: &std::path::Path, aussi: &[&str], verrou: &str, noter: bool) -> u64 {
    let dossiers = dossiers_des_sources(base, aussi, noter);
    let mut liste = Vec::new();
    for d in &dossiers {
        fichiers(base, d, &mut liste);
    }
    let mut ranges: Vec<std::path::PathBuf> = Vec::new();
    for p in liste.iter().filter(|p| p.extension().is_some_and(|e| e == "rs")) {
        let texte = std::fs::read_to_string(base.join(p)).unwrap_or_else(|e| illisible(&base.join(p), e));
        ranges.extend(ranges_par(p, &texte));
    }
    ranges.sort();
    ranges.dedup();
    if noter {
        for r in &ranges {
            println!("cargo:rerun-if-changed={}", r.display());
        }
    }
    liste.extend(ranges);
    liste.push(std::path::PathBuf::from(verrou));
    let mut h: u64 = 0xcbf29ce484222325;
    for p in &liste {
        let nom = p.to_string_lossy().replace('\\', "/");
        let contenu = std::fs::read(base.join(p)).unwrap_or_else(|e| illisible(&base.join(p), e));
        for o in nom.bytes().chain([0]).chain(contenu) {
            h = (h ^ o as u64).wrapping_mul(0x100000001b3);
        }
    }
    if noter {
        for d in &dossiers {
            println!("cargo:rerun-if-changed={}", d.display());
        }
        println!("cargo:rerun-if-changed={}", verrou);
    }
    h
}
