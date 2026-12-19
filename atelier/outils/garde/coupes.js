/* LES TEXTES COUPÉS, cherchés dans la page par les gardes (`cliquable.js`, à chaque place ; `tout-cliquer.js`, dans
 * chaque carte, repli et boîte qu'il ouvre) : on ne coupe jamais un texte (Léandre : « mieux vaut laid que tronqué »). */
"use strict";

/** Dans la page : chaque texte visible qui est coupé (Léandre : « on ne coupe jamais un texte : mieux vaut laid que
 *  tronqué »). Un mot est coupé quand il sort, à gauche ou à droite, de ce qui le contient sans le montrer (tout ce qui
 *  n'a pas `overflow: visible` : une boîte qui défile, une case à `hidden`) ou de la fenêtre ; ou par le bas de ce qui le
 *  cache (`hidden`, `clip`) : défiler de haut en bas n'est pas couper. Une case ou une liste est coupée quand ce qu'elle
 *  montre est plus large qu'elle. Une ligne par chose qui coupe. */
function coupes(racine) {
  const r = document.querySelector(racine) || document.body;
  const dire = (e) => e.tagName.toLowerCase() + (e.id ? "#" + e.id : "") + (e.classList.length ? "." + [...e.classList].join(".") : "");
  const visible = (e) => e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
  const fautes = new Map();
  const noter = (ou, texte) => { if (!fautes.has(ou)) fautes.set(ou, texte.trim().replace(/\s+/g, " ").slice(0, 50)); };
  const marcheur = document.createTreeWalker(r, NodeFilter.SHOW_TEXT);
  for (let n; (n = marcheur.nextNode());) {
    const e = n.parentElement;
    if (!n.textContent.trim() || !e || e.closest("svg, option, script, style, select") || !visible(e)) continue;
    const rg = document.createRange(); rg.selectNodeContents(n);
    const morceaux = [...rg.getClientRects()].filter((q) => q.width > 1 && q.height > 1);
    if (!morceaux.length) continue;
    let coupe = null;
    for (let a = e; a && a !== document.documentElement && !coupe; a = a.parentElement) {
      const st = getComputedStyle(a);
      const cote = st.overflowX !== "visible", bas = st.overflowY === "hidden" || st.overflowY === "clip";
      if (!cote && !bas) continue;
      const b = a.getBoundingClientRect();
      const g = b.left + a.clientLeft, d = g + a.clientWidth, h = b.top + a.clientTop, f = h + a.clientHeight;
      if (morceaux.some((q) => (cote && (q.left < g - 1 || q.right > d + 1)) || (bas && (q.top < h - 1 || q.bottom > f + 1)))) coupe = dire(a);
      // Ce qui est posé sur la fenêtre (`position: fixed`, une liste ouverte) échappe à ce qui le contient.
      if (st.position === "fixed") break;
    }
    if (!coupe && morceaux.some((q) => q.left < -1 || q.right > innerWidth + 1)) coupe = "la fenêtre";
    if (coupe) noter(`texte coupé par ${coupe}`, n.textContent);
  }
  // Une case, une liste : ce qu'elle montre (sa valeur, le choix pris) tient dans sa largeur.
  const sonde = document.createElement("span");
  sonde.style.cssText = "position:absolute;visibility:hidden;white-space:pre";
  document.body.appendChild(sonde);
  // Une case de texte : une date, un nombre, un mot de passe ne s'affichent pas comme leur valeur.
  for (const e of r.querySelectorAll("select, input:not([type]), input[type=text], input[type=email], input[type=tel], input[type=search], input[type=url]")) {
    if (!visible(e)) continue;
    const montre = e.matches("select") ? (e.selectedOptions[0] || {}).text || "" : e.value || e.placeholder || "";
    if (!montre.trim()) continue;
    const st = getComputedStyle(e);
    sonde.style.font = st.font; sonde.style.letterSpacing = st.letterSpacing; sonde.textContent = montre;
    // Une liste garde à droite la place de sa flèche (son `padding-right`) : le choix tient avant. La place se prend
    // de la largeur entière : dans Chromium, le `clientWidth` d'une case de texte a déjà ôté ses marges intérieures.
    const place = e.getBoundingClientRect().width - parseFloat(st.borderLeftWidth) - parseFloat(st.borderRightWidth)
      - parseFloat(st.paddingLeft) - parseFloat(st.paddingRight);
    if (sonde.getBoundingClientRect().width > place + 1) noter(`${e.matches("select") ? "liste" : "case"} coupée (${dire(e)})`, montre);
  }
  sonde.remove();
  return [...fautes].map(([ou, texte]) => [ou, `${ou} : « ${texte} »`]);
}

module.exports = { coupes };
