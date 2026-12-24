/* L'ASSISTANT : son rond, et sa petite fenêtre. */
"use strict";

/** LE MINITEL, le dessin de l'assistant (la charte, « L'ASSISTANT »). */
const MINITEL = `<svg viewBox="0 -2 98 100" aria-hidden="true"><path d="M19 22 C36 17 52 12 69 9 C71 23 72 37 74 50 C58 56 42 62 27 67 C23 52 21 37 19 22"/><path d="M19 22 C13 19 8 18 3 17 C4 28 5 38 8 49 C14 55 20 61 27 67"/><path d="M3 17 C7 13 10 10 14 9 C26 6 37 3 48 2 C55 4 62 6 69 9"/><path d="M27 27 C39 23 50 20 61 18 C62 27 64 36 65 45 C54 48 43 52 33 55 C30 46 28 36 27 27"/><path d="M27 67 C34 76 41 85 49 94 C64 87 79 81 95 75 C88 67 81 58 74 50"/><path d="M42 72 C52 68 62 64 71 61"/><path d="M49 81 C59 77 70 73 81 69"/></svg>`;

/** Où l'adresse de la petite fenêtre se trouve, quand elle sort du logiciel (`routes::assistant::CHEMIN`). */
const FENETRE_DE_L_ASSISTANT = "/assistant";

/** LA CONVERSATION DANS `cadre`, telle que la route `bouton.route` la rend : sa tête (le Minitel, son titre, le modèle qui
 *  répond, la croix, qui appelle `fermer`), et l'écran, posé par le dessinateur de tous. Ce qui n'est pas encore envoyé ne
 *  retient personne. Entrée envoie ; Maj + Entrée passe à la ligne. */
async function poserLaConversation(cadre, bouton, fermer) {
  cadre.innerHTML = `<div class="assistant-tete fenetre-tire">${MINITEL}<strong>${echapper(bouton.titre)}</strong><span class="discret" data-modele></span><span class="fenetre-boutons"><button type="button" class="croix">×</button></span></div>
    <div class="assistant-corps"></div>`;
  const corps = cadre.querySelector(".assistant-corps");
  const croix = cadre.querySelector(".croix");
  croix.onclick = fermer;
  corps.enFenetre = true;
  corps.quandPose = (r) => {
    cadre.querySelector("[data-modele]").textContent = r.modele || "";
    croix.title = r.fermer;
    croix.setAttribute("aria-label", r.fermer);
  };
  const poser = (r) => {
    poserLEcranRendu(corps, r, relire);
    const cases = corps.querySelector("[data-ecran-cases]");
    if (cases) oublierLEcran(cases);
    corps.scrollTop = corps.scrollHeight;
  };
  // Une lecture qui manque se dit, et se refait : la conversation ne reste pas en attente.
  const relire = async () => {
    try { poser(await api(bouton.route)); }
    catch (e) {
      dire(e, "erreur");
      setTimeout(() => { if (corps.isConnected && !SERVEUR_PERDU) relire(); }, 10000);
    }
  };
  corps.quandEnregistre = (r) => { poser(r); return true; };
  corps.addEventListener("keydown", (ev) => {
    if (ev.key !== "Enter" || ev.shiftKey || ev.isComposing || !ev.target.matches("textarea")) return;
    ev.preventDefault();
    corps.querySelector("[data-enregistrer]").click();
  });
  await relire();
  const texte = corps.querySelector("textarea");
  if (texte) texte.focus();
}

/** `x` SE DÉPLACE PAR `poignee`, au doigt comme à la souris, et reste dans la page ; ce poste garde sa place sous `cle`. Un
 *  appui sans mouvement reste un clic. Rend de quoi la replacer, quand elle se montre de nouveau. */
function rendreDeplacable(x, poignee, cle) {
  const poser = (g, h) => {
    const borne = (v, max) => Math.max(0, Math.min(v, max));
    Object.assign(x.style, { left: `${borne(g, innerWidth - x.offsetWidth)}px`, top: `${borne(h, innerHeight - x.offsetHeight)}px`, right: "auto", bottom: "auto" });
  };
  let place = null;
  try { place = JSON.parse(localStorage.getItem(cle)); } catch (e) { /* ce navigateur ne garde rien : la place de la charte */ }
  if (place) poser(place.g, place.h);
  const replacer = () => { if (x.style.left && x.isConnected && !x.hidden) poser(parseFloat(x.style.left), parseFloat(x.style.top)); };
  addEventListener("resize", replacer);
  poignee.addEventListener("pointerdown", (ev) => {
    if (ev.button || (ev.target.closest("button") && ev.target.closest("button") !== poignee)) return;
    const r = x.getBoundingClientRect();
    const [dx, dy, x0, y0] = [ev.clientX - r.left, ev.clientY - r.top, ev.clientX, ev.clientY];
    let bouge = false;
    // Tenu dès l'appui : un geste rapide sort de la poignée avant son premier mouvement.
    poignee.setPointerCapture(ev.pointerId);
    const suivre = (e) => {
      if (!bouge && Math.hypot(e.clientX - x0, e.clientY - y0) < 5) return;
      bouge = true;
      poser(e.clientX - dx, e.clientY - dy);
    };
    const lacher = () => {
      poignee.removeEventListener("pointermove", suivre);
      poignee.removeEventListener("pointerup", lacher);
      poignee.removeEventListener("pointercancel", lacher);
      if (!bouge) return;
      // Le clic qui suit un déplacement n'en est pas un.
      const taire = (e) => { e.stopPropagation(); e.preventDefault(); };
      poignee.addEventListener("click", taire, { capture: true, once: true });
      setTimeout(() => poignee.removeEventListener("click", taire, { capture: true }), 0);
      try { localStorage.setItem(cle, JSON.stringify({ g: parseFloat(x.style.left), h: parseFloat(x.style.top) })); } catch (e) { /* ce navigateur ne garde rien */ }
    };
    poignee.addEventListener("pointermove", suivre);
    poignee.addEventListener("pointerup", lacher);
    poignee.addEventListener("pointercancel", lacher);
  });
  return replacer;
}

/** LE ROND DE L'ASSISTANT, tel que l'état de la compagnie le rend (`assistant`, route `etat`) : montré quand il est connecté,
 *  retiré avec sa fenêtre quand il ne l'est plus. Dans la fenêtre du logiciel, il ouvre la sienne, à lui, qu'on pose où l'on
 *  veut, même hors du logiciel ; dans un navigateur, elle s'ouvre dans la page. */
function poserLeRondDeLAssistant(bouton) {
  const rond = document.getElementById("assistant-rond");
  const pose = document.getElementById("assistant");
  if (!bouton) {
    if (rond) rond.remove();
    if (pose) pose.remove();
    return;
  }
  if (rond) return;
  const b = document.createElement("button");
  Object.assign(b, { type: "button", id: "assistant-rond", className: "assistant-rond", title: bouton.titre, innerHTML: MINITEL });
  b.setAttribute("aria-label", bouton.titre);
  document.body.append(b);
  const replacer = rendreDeplacable(b, b, "assistant-rond");
  b.onclick = () => {
    if (window.fenetrePuppetPaie) { window.open(FENETRE_DE_L_ASSISTANT); return; }
    const x = document.createElement("section");
    Object.assign(x, { id: "assistant", className: "assistant assistant-pose" });
    document.body.append(x);
    b.hidden = true;
    poserLaConversation(x, bouton, () => { x.remove(); b.hidden = false; replacer(); });
    rendreDeplacable(x, x.querySelector(".assistant-tete"), "assistant");
  };
}
