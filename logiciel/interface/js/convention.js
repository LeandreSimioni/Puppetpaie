/* LA PAGE DE LA CONVENTION (`convention.html`), ouverte à côté du logiciel par son adresse
 * (`droit::texte_de_convention::adresse`) : la fenêtre y pose la réponse de la route `convention` (`#reponse`), et ce script la
 * dessine. Il n'appelle aucune route : chaque lien est l'adresse d'une autre page de la convention, que la route rend.
 * La page ne cherche rien : les endroits à surligner et les cases d'un nombre sont ceux que la route nomme. */
"use strict";

/** Un morceau de texte et ses styles, tels que la route les rend (chaque style, sa balise). */
function morceauDeConvention(m) {
  const balise = { gras: "strong", italique: "em", souligne: "u", exposant: "sup", gris: "span", petit: "small" };
  return (m.styles || []).reduceRight((h, s) => {
    const b = balise[s];
    return b === "span" ? `<span class="gris">${h}</span>` : `<${b}>${h}</${b}>`;
  }, echapper(m.texte));
}

/** Les lignes d'un alinéa, un saut de ligne entre chacune. */
function lignesDeConvention(a) {
  return a.lignes.map((l) => l.map(morceauDeConvention).join("")).join("<br>");
}

/** La classe d'un alignement, tel que la route le rend. */
const classeDAlignement = (a, prefixe = "al") => (a ? ` ${prefixe}-${a}` : "");

/** Les blocs d'un article, chacun marqué de son endroit (`data-endroit` : ses rangs, joints d'un point), comme la route
 *  compte les endroits qu'elle surligne. */
function blocsDeConvention(blocs, chemin) {
  return blocs.map((b, k) => {
    const ici = [...chemin, k];
    const e = `data-endroit="${ici.join(".")}"`;
    if (b.paragraphe) return `<p ${e} class="c-alinea${classeDAlignement(b.paragraphe.alignement)}">${lignesDeConvention(b.paragraphe)}</p>`;
    if (b.texte) return `<div ${e} class="c-alinea${classeDAlignement(b.texte.alignement)}">${lignesDeConvention(b.texte)}</div>`;
    if (b.division) return `<div ${e} class="c-division${classeDAlignement(b.division.alignement)}">${blocsDeConvention(b.division.blocs, ici)}</div>`;
    const t = b.tableau;
    const rangee = (r, i) => `<tr data-endroit="${[...ici, i].join(".")}" class="${classeDAlignement(r.alignement).trim()}">${r.cases.map((c, j) => {
      const entete = !!c.entete, x = c.entete || c.donnee, la = [...ici, i, j];
      const etendue = `${x.colonnes ? ` colspan="${x.colonnes}"` : ""}${x.rangees ? ` rowspan="${x.rangees}"` : ""}`;
      const classe = `${classeDAlignement(x.alignement).trim()}${classeDAlignement(x.alignement_vertical, "va")}`;
      return `<${entete ? "th" : "td"} data-endroit="${la.join(".")}"${etendue} class="${classe}">${blocsDeConvention(x.blocs, la)}</${entete ? "th" : "td"}>`;
    }).join("")}</tr>`;
    const n = (t.entete || []).length;
    return `<div ${e} class="c-cadre"><table class="c-tableau">${n ? `<thead>${t.entete.map(rangee).join("")}</thead>` : ""}`
      + `<tbody>${t.rangees.map((r, i) => rangee(r, n + i)).join("")}</tbody></table></div>`;
  }).join("");
}

/** Un lien vers un article : l'adresse de sa page, que la route rend. */
const lienDeConvention = (l, classe) => `<a class="${classe}" href="${echapper(l.adresse)}">${echapper(l.libelle)}</a>`;

/** Un titre du plan (un texte, une section) : déplié quand il porte l'article ouvert, sinon un lien vers son premier article. */
function titreDuPlan(x, classe) {
  const titre = `${echapper(x.titre)}${x.dit ? `<small>${echapper(x.dit)}</small>` : ""}`;
  if (!x.contenu) return `<a class="${classe} c-ferme" href="${echapper(x.adresse)}">${titre}</a>`;
  return `<details class="${classe}" open><summary>${titre}</summary>${planDeConvention(x.contenu)}</details>`;
}

/** Les éléments du plan : chaque section, un titre ; chaque article, un lien. */
function planDeConvention(elements) {
  return elements.map((x) => (x.section ? titreDuPlan(x.section, "c-section")
    : lienDeConvention(x.article, `c-article${x.article.ouvert === "ici" ? " ici" : ""}`))).join("");
}

/** LA RECHERCHE, telle que la route la rend (`recherche`) : sa case, qui envoie les mots à la page de la convention
 *  (`chemin`, sous sa clé, avec ce qu'elle garde de la page : `garde`) ; dessous, ce qu'elle a trouvé (`trouves` : sa
 *  phrase, puis chaque article, un lien). */
function rechercheDeConvention(r) {
  const gardees = Object.entries(r.garde).map(([k, v]) => `<input type="hidden" name="${echapper(k)}" value="${echapper(v)}">`).join("");
  const trouves = r.trouves ? `<div class="c-trouves"><p>${echapper(r.trouves.phrase)}</p>${r.trouves.articles.map((x) =>
    `<a class="c-trouve${x.ouvert === "ici" ? " ici" : ""}" href="${echapper(x.adresse)}">${echapper(x.libelle)}<small>${echapper(x.dit)}</small></a>`).join("")}</div>` : "";
  return `<form class="c-cherche" method="get" action="${echapper(r.chemin)}">${gardees}<input type="search" name="${echapper(r.cle)}"${
    r.valeur ? ` value="${echapper(r.valeur)}"` : ""} placeholder="${echapper(r.libelle)}" aria-label="${echapper(r.libelle)}"></form>${trouves}`;
}

/** LE TEXTE D'UNE CONVENTION, tel que la route le rend : le plan à gauche, l'article ouvert au centre, et ses liens. */
function dessinerLaConvention(c) {
  const plan = c.plan.map((r) => `<div class="c-rubrique">${r.contenu ? `<b>${echapper(r.titre)}</b>${r.contenu.map((t) => titreDuPlan(t, "c-texte")).join("")}`
    : `<b><a class="c-ferme" href="${echapper(r.adresse)}">${echapper(r.titre)}</a></b>`}</div>`).join("");
  const a = c.article;
  const voisin = (l) => (l ? lienDeConvention(l, "c-voisin") : "<span></span>");
  return `<div class="convention">
    <div class="c-gauche">${rechercheDeConvention(c.recherche)}
    <nav class="c-plan"><p class="c-titre">${echapper(c.titre)}</p>${plan}</nav></div>
    <article class="c-lecture">
      <header class="c-entete">
        <p class="c-d-ou">${echapper(a.texte)}</p>
        <h3>${echapper(a.titre)}</h3>
        ${a.chemin ? `<p class="c-chemin">${a.chemin.map(echapper).join(" › ")}</p>` : ""}
        <p class="c-etat">${echapper(a.etat)}</p>
      </header>
      <div class="c-corps">${blocsDeConvention(a.blocs, [])}</div>
      ${a.nota ? `<aside class="c-nota">${blocsDeConvention(a.nota, ["nota"])}</aside>` : ""}
      <footer class="c-liens">${voisin(a.precedent)}<a href="${echapper(a.legifrance.adresse)}" target="_blank" rel="noopener">${echapper(a.legifrance.libelle)}</a>${voisin(a.suivant)}</footer>
      <p class="c-source">${echapper(c.source)}</p>
    </article>
  </div>`;
}

/** La réponse posée dans la page : ses phrases (ou la phrase de son refus), et le texte de la convention qu'elle rend ;
 *  les endroits que la route nomme se marquent (le passage surligné, sur lequel la page s'ouvre ; les cases d'un nombre). */
function poserLaConvention() {
  const page = document.getElementById("convention");
  const r = JSON.parse(document.getElementById("reponse").textContent);
  if (!r.ok) {
    page.innerHTML = `<div class="encart erreur">${echapper(r.refus.phrase)}</div>`;
    return;
  }
  const c = r.resultat.convention;
  if (c) document.title = c.titre;
  page.innerHTML = phrasesDe(r.resultat).map((p) => `<p>${echapper(p)}</p>`).join("") + (c ? dessinerLaConvention(c) : "");
  if (!c) return;
  // Une case de recherche vide ne part pas : le vide s'écrit absent (la route refuse un texte vide).
  const cherche = page.querySelector(`.c-cherche [name="${CSS.escape(c.recherche.cle)}"]`);
  cherche.form.onsubmit = () => { if (!cherche.value.trim()) cherche.removeAttribute("name"); };
  const corps = page.querySelector(".c-corps");
  const marquer = (endroits, classe) => (endroits || []).forEach((e) => {
    const x = corps.querySelector(`[data-endroit="${e.join(".")}"]`);
    if (x) x.classList.add(classe);
  });
  marquer(c.article.nombres, "nombre");
  marquer(c.article.surligne, "surligne");
  const ici = page.querySelector(".c-article.ici");
  if (ici) ici.scrollIntoView({ block: "nearest" });
  const premier = corps.querySelector(".surligne");
  if (premier) premier.scrollIntoView({ block: "center" });
}

poserLaConvention();
