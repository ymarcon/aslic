// commands that only read or make documents: the others change the folder and can be undone
const READS = new Set(["open", "summary", "letters", "situation", "export_xlsx", "preview_letter", "get_assoc", "preview_shares", "evolution", "last_action", "undo"]);
async function invoke(cmd, args) {
  try {
    return await window.__TAURI__.core.invoke(cmd, args);
  } finally {
    if (!READS.has(cmd)) refreshUndo();
  }
}
const { open } = window.__TAURI__.dialog;
const $ = (id) => document.getElementById(id);

const eur = new Intl.NumberFormat("fr-FR", { style: "currency", currency: "EUR" });
const money = (s) => eur.format(Number(s));
// balance: + = credit, − = owes
const bal = (s) => `<span class="${Number(s) < 0 ? "neg" : Number(s) > 0 ? "pos" : ""}">${money(s)}</span>`;
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const sum = (rows, k) => rows.reduce((t, r) => t + Number(r[k]), 0);

let dir = localStorage.getItem("dir");

// keep: year to stay on (after closing, preparing next year…); otherwise the oldest open year
async function openDir(d, keep = null, notice = "") {
  try {
    const a = await invoke("open", { dir: d });
    dir = d;
    localStorage.setItem("dir", d);
    $("name").textContent = a.name;
    $("year").innerHTML = a.years.map((y) => `<option>${y}</option>`).join("");
    // year shown: the one asked for, else the last one selected in this folder, else the oldest open one
    const saved = Number(localStorage.getItem(`year:${d}`));
    $("year").value = [keep, saved].find((y) => y && a.years.includes(y)) ?? a.current;
    localStorage.setItem(`year:${d}`, $("year").value);
    for (const b of ["year", "docs", "assoc", "undo"]) $(b).hidden = false;
    await refreshUndo();
    await show(notice);
  } catch (e) {
    $("main").innerHTML = `<div class="alert">${esc(e)}</div>`;
  }
}

// --- undo the last action (whole folder)
async function refreshUndo() {
  const what = dir ? await window.__TAURI__.core.invoke("last_action", { dir }).catch(() => null) : null;
  $("undo").disabled = !what;
  $("undo").title = what ? `Annuler la dernière action : ${what} (Ctrl+Z)` : "Aucune action à annuler";
}

async function undo() {
  const what = await window.__TAURI__.core.invoke("last_action", { dir }).catch(() => null);
  if (!what || !(await window.__TAURI__.dialog.ask(`Annuler : ${what} ?`, { title: "Annuler la dernière action" }))) return;
  try {
    const done = await window.__TAURI__.core.invoke("undo", { dir });
    await openDir(dir, Number($("year").value), `<div class="alert ok">Action annulée : ${esc(done)}.</div>`);
  } catch (e) {
    $("main").insertAdjacentHTML("afterbegin", `<div class="alert">${esc(e)}</div>`);
  }
}

async function show(notice = "") {
  A = null; // leave the settings screen (settings.js)
  const s = await invoke("summary", { dir, year: Number($("year").value) }).catch((e) => ({ errors: [String(e)] }));
  if (s.errors.length) {
    $("main").innerHTML = notice + `<div class="alert">Les comptes ${s.year ?? ""} contiennent des erreurs :<ul>${s.errors.map((e) => `<li>${esc(e)}</li>`).join("")}</ul></div>`;
    return;
  }
  const assigned = new Set(s.entries.map((e) => e.raw.member)); // owners with at least one bank line
  const tr = s.members.some((m) => Number(m.transfers) !== 0); // show the column only when used
  const gapMoved = Math.abs(Number(s.gap) - Number(s.gap_opening)) >= 0.005;
  $("main").innerHTML = notice + `
    <div class="cards">
      <div class="card"><div class="k">Banque au 1er janvier</div><div class="v">${money(s.bank_opening)}</div></div>
      <div class="card"><div class="k">Banque (opérations saisies)</div><div class="v">${money(s.bank)}</div></div>
      <div class="card"><div class="k">Dépenses réalisées / budget</div><div class="v">${money(s.realized_total)} <small>/ ${money(s.budget_total)}</small></div></div>
      <div class="card"><div class="k">Dettes fournisseurs</div><div class="v">${money(sum(s.payables, "amount"))}</div></div>
    </div>
    <div class="alert ${gapMoved ? "" : "ok"}">
      Contrôle : banque − soldes des propriétaires − dettes = ${money(s.gap)}
      ${gapMoved ? ` au lieu de ${money(s.gap_opening)} au 1er janvier : une opération manque ou est mal saisie.` : " (inchangé depuis le 1er janvier)."}
    </div>
    ${s.carry?.length ? `<details class="alert warn-box"><summary>Le 1er janvier ${s.year} ne reprend pas exactement la clôture ${s.year - 1}
      (${s.carry.length} différence${s.carry.length > 1 ? "s" : ""}, reprises telles quelles des anciens tableaux)</summary>
      <ul>${s.carry.map((d) => `<li>${esc(d)}</li>`).join("")}</ul></details>` : ""}
    ${yearBar(s)}

    ${tabBar(s)}
    <section id="p-members" role="tabpanel"><table>
      <thead><tr><th>Propriétaire</th><th class="n">Millièmes</th><th class="n">Solde au 1er janv.</th><th class="n">Versé</th>${tr ? `<th class="n">Transferts</th>` : ""}
        <th class="n">Appel ${s.year}</th><th class="n">Reste à payer</th><th class="n">Quote-part réalisée</th><th class="n">Solde fin d'exercice</th></tr></thead>
      <tbody>${s.members.map((m) => `<tr${assigned.has(m.id) ? "" : ` class="todo" title="Aucune opération bancaire affectée à ce propriétaire"`}><td>${esc(m.name)}</td><td class="n">${Number(m.permille) ? m.permille : "—"}</td><td class="n">${bal(m.opening)}</td>
        <td class="n">${money(m.paid)}</td>${tr ? `<td class="n">${bal(m.transfers)}</td>` : ""}<td class="n">${money(m.call)}</td><td class="n ${Number(m.due) > 0 ? "neg" : ""}">${money(m.due)}</td>
        <td class="n">${money(m.charge)}</td><td class="n">${bal(m.closing)}</td></tr>`).join("")}</tbody>
      <tfoot><tr><td>Total</td><td></td><td class="n">${money(sum(s.members, "opening"))}</td><td class="n">${money(sum(s.members, "paid"))}</td>${tr ? `<td class="n">${money(sum(s.members, "transfers"))}</td>` : ""}
        <td class="n">${money(sum(s.members, "call"))}</td><td class="n">${money(sum(s.members, "due"))}</td>
        <td class="n">${money(sum(s.members, "charge"))}</td><td class="n">${money(sum(s.members, "closing"))}</td></tr></tfoot>
    </table>${transfersPanel(s)}</section>

    <section id="p-expenses" role="tabpanel">${expenses(s)}${expensePies(s)}</section>

    <section id="p-payables" role="tabpanel">${payablesPanel(s)}</section>

    <section id="p-entries" role="tabpanel">${entriesPanel(s)}</section>

    <section id="p-letters" role="tabpanel">${letterForm(s)}</section>

    <section id="p-evolution" role="tabpanel"></section>`;
  selectTab(tab);
}

// --- tabs (the selected one survives refreshes and restarts)
const TABS = [
  ["members", "Propriétaires", (s) => s.members.length],
  ["expenses", "Dépenses", null],
  ["payables", "Dettes", (s) => s.payables.length],
  ["entries", "Opérations bancaires", (s) => s.todo ? `${s.entries.length}</span> <span class="count warn">${s.todo} à affecter` : s.entries.length],
  ["letters", "Courriers", null],
  ["evolution", "Évolution", null],
];
let tab = localStorage.getItem("tab") || "members";

function tabBar(s) {
  return `<nav class="tabs" role="tablist">${TABS.map(([id, label, count]) =>
    `<button role="tab" id="t-${id}" aria-controls="p-${id}" data-tab="${id}">${label}${count ? ` <span class="count">${count(s)}</span>` : ""}</button>`).join("")}</nav>`;
}

function selectTab(id) {
  if (!TABS.some(([t]) => t === id)) id = "members";
  tab = id;
  localStorage.setItem("tab", id);
  for (const [t] of TABS) {
    $(`t-${t}`).setAttribute("aria-selected", t === id);
    $(`p-${t}`).hidden = t !== id;
  }
  if (id === "evolution") evolutionPanel(Number($("year").value)); // all years: loaded when shown
}

$("main").addEventListener("click", (e) => {
  const b = e.target.closest("[data-tab]");
  if (b) selectTab(b.dataset.tab);
});

// --- letters: association details and texts of this year
let LH = null; // working copy of the year's letterhead

function letterForm(s) {
  LH = structuredClone(s.letterhead);
  const ro = s.closed ? "readonly" : "";
  const field = (path, label, rows, hint = "") => {
    const v = path.split(".").reduce((o, k) => o?.[k], LH) ?? "";
    return `<label class="field"><span>${label}${hint ? ` <small class="hint">${hint}</small>` : ""}</span>
      ${rows ? `<textarea data-lh="${path}" rows="${rows}" ${ro}>${esc(v)}</textarea>` : `<input data-lh="${path}" value="${esc(v)}" ${ro}>`}</label>`;
  };
  const VARIANTS = { copro: "Appel, variante « copro » (propriétaires ayant ce modèle de courrier)", anticipation: "Appel par anticipation (tant que le budget n'est pas voté)" };
  return `<div class="budgetform">
      <span class="hint">${s.closed ? `Exercice clôturé : textes figés.` : `Textes utilisés pour les courriers ${s.year}. Variables possibles : ${s.placeholders.join(", ")}.`}</span>
      <span class="spacer"></span>
      <button data-lt="call">Aperçu appel</button><button data-lt="statement">Aperçu arrêté</button>
      ${s.closed ? "" : `<button data-lt="save" class="primary">Enregistrer</button>`}
    </div>
    <div class="letters">
      <fieldset><legend>Association</legend>
        ${field("name", "Nom")}${field("address", "Adresse", 3)}${field("city", "Ville", 0, "en tête de lettre : « Ville, le 01/05/2026 »")}
      </fieldset>
      <fieldset><legend>Appel de charges</legend>
        ${field("letters.call", "Texte de l'appel", 9)}
        ${Object.keys(LH.letters.variants).map((k) => field(`letters.variants.${k}`, VARIANTS[k] ?? `Variante « ${esc(k)} »`, 9)).join("")}
        ${field("letters.payment", "Modalités de paiement", 6, "imprimées sous le montant à payer")}
        ${field("letters.signature", "Signature", 2)}
      </fieldset>
    </div>`;
}

$("main").addEventListener("input", (e) => {
  const path = e.target.dataset.lh;
  if (!path || !LH) return;
  const keys = path.split(".");
  keys.slice(0, -1).reduce((o, k) => o[k], LH)[keys.at(-1)] = e.target.value;
});

$("main").addEventListener("click", async (e) => {
  const b = e.target.closest("[data-lt]");
  if (!b) return;
  const year = Number($("year").value);
  try {
    if (b.dataset.lt === "save" || !document.querySelector("[data-lh][readonly]")) {
      await invoke("set_letterhead", { dir, year, letterhead: LH }); // previews use saved texts
    }
    if (b.dataset.lt === "save") return show(`<div class="alert ok">Textes des courriers ${year} enregistrés.</div>`);
    await invoke("preview_letter", { dir, year, kind: b.dataset.lt });
  } catch (err) {
    const box = document.createElement("div");
    box.className = "alert";
    box.innerHTML = `Non enregistré :<ul>${String(err).split("\n").map((l) => `<li>${esc(l)}</li>`).join("")}</ul>`;
    document.querySelector(".letters")?.before(box);
  }
});

// --- year status and actions
function yearBar(s) {
  const y = s.year, b = [];
  let status;
  if (s.closed) {
    status = `Exercice ${y} clôturé${s.provisional ? ", comptes pas encore approuvés en AG (arrêtés « provisoires »)" : ", comptes approuvés en AG"}.`;
    if (!s.next_closed) b.push(`<button data-act="reopen">Rouvrir ${y}</button>`);
  } else {
    status = `Exercice ${y} en cours${s.ag_date ? `, budget voté en AG le ${frDate(s.ag_date)}` : ", budget non voté (projet) : les appels sont envoyés par anticipation"}.`;
    if (!s.prev_closed) status += ` Clôturez d'abord ${y - 1}.`;
    else if (s.todo) status += ` Clôture possible quand les ${s.todo} opération(s) « à affecter » seront affectées.`;
    else b.push(`<button data-act="close">Clôturer ${y}…</button>`);
  }
  if (!s.has_next && s.prev_closed) b.push(`<button data-act="next">Préparer l'exercice ${y + 1}</button>`);
  return `<div class="yearbar"><span>${status}</span><span class="spacer"></span>${b.join("")}</div>`;
}

// Dates: always shown and typed as dd/mm/yyyy (the browser's date picker follows the system
// language, so plain text fields are used); stored as yyyy-mm-dd.
const frDate = (iso) => iso.split("-").reverse().join("/");
/** "5/3/2026", "05/03/26" → "2026-03-05"; "" → null; throws on anything else (31/02 included). */
function isoDate(fr, what = "Date") {
  const t = String(fr).trim();
  if (!t) return null;
  const m = t.match(/^(\d{1,2})[\/.-](\d{1,2})[\/.-](\d{2}|\d{4})$/);
  const [d, mo, y] = m ? [Number(m[1]), Number(m[2]), Number(m[3].length === 2 ? "20" + m[3] : m[3])] : [];
  const ok = m && mo >= 1 && mo <= 12 && d >= 1 && d <= new Date(y, mo, 0).getDate();
  if (!ok) throw `${what} « ${t} » : à saisir au format jj/mm/aaaa.`;
  return `${y}-${String(mo).padStart(2, "0")}-${String(d).padStart(2, "0")}`;
}
const dateInput = (attrs, iso) =>
  `<input ${attrs} class="date" value="${iso ? frDate(iso) : ""}" placeholder="jj/mm/aaaa" inputmode="numeric" maxlength="10" size="10">`;

// --- expenses: budget (editable while the year is open) and realized, with last year as reference
function expenses(s) {
  const edit = !s.closed, prev = s.has_prev, y = s.year;
  const head = `<tr><th>Poste</th>${prev ? `<th class="n ref">Budget ${y - 1}</th><th class="n ref">Réalisé ${y - 1}</th>` : ""}
    <th class="n">Budget ${y}</th><th class="n">Réalisé ${y}</th><th class="n">Écart</th></tr>`;
  const cell = (c) => edit
    ? `<input class="amount" data-cat="${c.id}" data-group="${esc(c.group)}" value="${Number(c.budget) ? Number(c.budget).toFixed(2).replace(".", ",") : ""}" placeholder="0" aria-label="Budget ${esc(c.label)}">`
    : money(c.budget);
  // sumKey: group whose budget subtotal is refreshed live ("*" = all), none for plain lines
  const line = (label, cs, cls, budgetCell, sumKey) =>
    `<tr class="${cls}" ${sumKey ? `data-sum="${esc(sumKey)}"` : ""}><td>${esc(label)}</td>
      ${prev ? `<td class="n ref">${money(sum(cs, "prev_budget"))}</td><td class="n ref">${money(sum(cs, "prev_realized"))}</td>` : ""}
      <td class="n b">${budgetCell}</td><td class="n">${money(sum(cs, "realized"))}</td><td class="n d">${bal(sum(cs, "budget") - sum(cs, "realized"))}</td></tr>`;
  let rows = "";
  for (const g of [...new Set(s.categories.map((c) => c.group))]) {
    const cs = s.categories.filter((c) => c.group === g);
    if (cs.length === 1 && cs[0].label === g) rows += line(g, cs, "", cell(cs[0]));
    else {
      rows += line(g, cs, "group", money(sum(cs, "budget")), g);
      for (const c of cs) rows += line("    " + c.label, [c], "", cell(c));
    }
  }
  const total = line("Total", s.categories, "total", money(s.budget_total), "*");
  const form = edit ? `<div class="budgetform">
      <label>Budget voté en AG le ${dateInput('id="ag"', s.ag_date)}</label>
      <span class="hint">Laisser vide tant que le budget est un projet.</span>
      <span class="spacer"></span><button id="save-budget" class="primary">Enregistrer le budget</button>
    </div>` : "";
  return form + `<table id="budget"><thead>${head}</thead><tbody>${rows}</tbody><tfoot>${total}</tfoot></table>`;
}

const num = (v) => Number(String(v).replace(/[\s\u202f€]/g, "").replace(",", ".")) || 0;

// live subtotals while typing
$("main").addEventListener("input", (e) => {
  if (!e.target.matches("#budget input[data-cat]")) return;
  const inputs = [...document.querySelectorAll("#budget input[data-cat]")];
  const total = (sel) => inputs.filter(sel).reduce((t, i) => t + num(i.value), 0);
  for (const tr of document.querySelectorAll("#budget tr[data-sum]")) {
    const g = tr.dataset.sum;
    tr.querySelector(".b").textContent = money(total((i) => g === "*" || i.dataset.group === g));
  }
});

async function act(name) {
  const y = Number($("year").value);
  const { ask } = window.__TAURI__.dialog;
  try {
    if (name === "close") {
      if (!(await ask(`Clôturer l'exercice ${y} ?\n\nLes opérations de ${y} ne pourront plus être modifiées (sauf en rouvrant l'exercice). Les soldes seront reportés sur ${y + 1}.`, { title: "Clôture", kind: "warning" }))) return;
      await invoke("close_year", { dir, year: y });
      return openDir(dir, y, `<div class="alert ok">Exercice ${y} clôturé, soldes reportés sur ${y + 1}.</div>`);
    }
    if (name === "reopen") {
      if (!(await ask(`Rouvrir l'exercice ${y} pour le corriger ?`, { title: "Réouverture" }))) return;
      await invoke("reopen_year", { dir, year: y });
      return openDir(dir, y, `<div class="alert ok">Exercice ${y} rouvert.</div>`);
    }
    if (name === "next") {
      await invoke("create_next", { dir, year: y });
      selectTab("expenses");
      return openDir(dir, y + 1, `<div class="alert ok">Exercice ${y + 1} créé : saisissez son budget. Ses soldes d'ouverture suivront ${y} jusqu'à sa clôture.</div>`);
    }
  } catch (e) {
    show(`<div class="alert">${esc(e)}</div>`);
  }
}

$("main").addEventListener("click", async (e) => {
  const a = e.target.closest("[data-act]");
  if (a) return act(a.dataset.act);
  if (e.target.id !== "save-budget") return;
  // only the budget table: other tabs' forms (debts, transfers, bank lines) also have amount fields
  const budget = Object.fromEntries([...document.querySelectorAll("#budget input[data-cat]")].map((i) => [i.dataset.cat, i.value]));
  try {
    await invoke("set_budget", { dir, year: Number($("year").value), budget, agDate: isoDate($("ag").value, "Date d'AG") });
    show(`<div class="alert ok">Budget enregistré.</div>`);
  } catch (err) {
    // keep what was typed: show the error above the form instead of reloading
    document.querySelector(".budget-error")?.remove();
    const box = document.createElement("div");
    box.className = "alert budget-error";
    box.textContent = `Budget non enregistré : ${err}`;
    $("p-expenses").prepend(box);
  }
});

$("open").onclick = async () => {
  const d = await open({ directory: true, title: "Dossier de l'association" });
  if (d) openDir(d);
};
$("year").onchange = () => { editing = null; localStorage.setItem(`year:${dir}`, $("year").value); show(); };
$("assoc").onclick = () => openSettings();
$("undo").onclick = undo;
// Ctrl+Z (⌘Z): undo the last action, except while typing (the field undoes its own text)
document.addEventListener("keydown", (ev) => {
  if ((ev.ctrlKey || ev.metaKey) && !ev.shiftKey && ev.key.toLowerCase() === "z" && !ev.target.closest?.("input, textarea, select") && dir && !$("undo").disabled) {
    ev.preventDefault();
    undo();
  }
});
$("situation").onclick = async () => {
  try {
    const r = await invoke("situation", { dir, year: Number($("year").value) });
    show(`<div class="alert ok">Situation des propriétaires enregistrée : ${esc(r.file)}</div>`);
  } catch (e) {
    show(`<div class="alert">${esc(e)}</div>`);
  }
};
$("xlsx").onclick = async () => {
  try {
    const r = await invoke("export_xlsx", { dir, year: Number($("year").value) });
    show(`<div class="alert ok">Classeur enregistré : ${esc(r.file)}</div>`);
  } catch (e) {
    show(`<div class="alert">${esc(e)}</div>`);
  }
};
document.addEventListener("click", (ev) => { if (ev.target.closest?.("#import")) importCsv(); });
async function importCsv() {
  const file = await open({ title: "Opérations au format Compta (CSV)", filters: [{ name: "CSV", extensions: ["csv"] }] });
  if (!file) return;
  try {
    const r = await invoke("import_csv", { dir, year: Number($("year").value), file });
    const errs = r.errors.length ? `<ul>${r.errors.map((e) => `<li>${esc(e)}</li>`).join("")}</ul>` : "";
    await show(`<div class="alert ${r.errors.length ? "" : "ok"}">${r.added} opération(s) et ${r.payables} dette(s) ajoutée(s).
      ${r.errors.length ? `${r.errors.length} ligne(s) ignorée(s), à corriger puis réimporter :` : ""}${errs}</div>`);
  } catch (e) {
    await show(`<div class="alert">${esc(e)}</div>`);
  }
}

async function letters(kind, what) {
  try {
    const r = await invoke("letters", { dir, year: Number($("year").value), kind });
    await show(`<div class="alert ok">${r.count} ${what} enregistré(s) dans ${esc(r.folder)}</div>`);
  } catch (e) {
    await show(`<div class="alert">${esc(e)}</div>`);
  }
}
// close the Documents menu on a choice or a click elsewhere
document.addEventListener("click", (ev) => { if (!ev.target.closest?.("#docs summary")) $("docs").open = false; });
$("calls").onclick = () => letters("call", "appel(s) de charges");
$("statements").onclick = () => letters("statement", "arrêté(s) des comptes");

// start once every script (settings.js, edit.js) is loaded
window.addEventListener("DOMContentLoaded", () => dir && openDir(dir));
