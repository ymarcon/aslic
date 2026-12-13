const { invoke } = window.__TAURI__.core;
const { open } = window.__TAURI__.dialog;
const $ = (id) => document.getElementById(id);

const eur = new Intl.NumberFormat("fr-FR", { style: "currency", currency: "EUR" });
const money = (s) => eur.format(Number(s));
// balance: + = credit, − = owes
const bal = (s) => `<span class="${Number(s) < 0 ? "neg" : Number(s) > 0 ? "pos" : ""}">${money(s)}</span>`;
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const sum = (rows, k) => rows.reduce((t, r) => t + Number(r[k]), 0);

let dir = localStorage.getItem("dir");

async function openDir(d) {
  try {
    const a = await invoke("open", { dir: d });
    dir = d;
    localStorage.setItem("dir", d);
    $("name").textContent = a.name;
    $("year").innerHTML = a.years.map((y) => `<option>${y}</option>`).join("");
    $("year").value = a.years.at(-1);
    for (const b of ["year", "import", "calls", "statements"]) $(b).hidden = false;
    await show();
  } catch (e) {
    $("main").innerHTML = `<div class="alert">${esc(e)}</div>`;
  }
}

async function show(notice = "") {
  const s = await invoke("summary", { dir, year: Number($("year").value) }).catch((e) => ({ errors: [String(e)] }));
  if (s.errors.length) {
    $("main").innerHTML = notice + `<div class="alert">Les comptes ${s.year ?? ""} contiennent des erreurs :<ul>${s.errors.map((e) => `<li>${esc(e)}</li>`).join("")}</ul></div>`;
    return;
  }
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

    ${tabBar(s)}
    <section id="p-members" role="tabpanel"><table>
      <thead><tr><th>Propriétaire</th><th class="n">Millièmes</th><th class="n">Solde au 1er janv.</th><th class="n">Versé</th>${tr ? `<th class="n">Transferts</th>` : ""}
        <th class="n">Appel ${s.year}</th><th class="n">Reste à payer</th><th class="n">Quote-part réalisée</th><th class="n">Solde fin d'exercice</th></tr></thead>
      <tbody>${s.members.map((m) => `<tr><td>${esc(m.name)}</td><td class="n">${Number(m.permille) ? m.permille : "—"}</td><td class="n">${bal(m.opening)}</td>
        <td class="n">${money(m.paid)}</td>${tr ? `<td class="n">${bal(m.transfers)}</td>` : ""}<td class="n">${money(m.call)}</td><td class="n ${Number(m.due) > 0 ? "neg" : ""}">${money(m.due)}</td>
        <td class="n">${money(m.charge)}</td><td class="n">${bal(m.closing)}</td></tr>`).join("")}</tbody>
      <tfoot><tr><td>Total</td><td></td><td class="n">${money(sum(s.members, "opening"))}</td><td class="n">${money(sum(s.members, "paid"))}</td>${tr ? `<td class="n">${money(sum(s.members, "transfers"))}</td>` : ""}
        <td class="n">${money(sum(s.members, "call"))}</td><td class="n">${money(sum(s.members, "due"))}</td>
        <td class="n">${money(sum(s.members, "charge"))}</td><td class="n">${money(sum(s.members, "closing"))}</td></tr></tfoot>
    </table></section>

    <section id="p-expenses" role="tabpanel"><table>
      <thead><tr><th>Poste</th><th class="n">Budget</th><th class="n">Réalisé</th><th class="n">Écart</th></tr></thead>
      <tbody>${groups(s.categories)}</tbody>
      <tfoot><tr><td>Total</td><td class="n">${money(s.budget_total)}</td><td class="n">${money(s.realized_total)}</td>
        <td class="n">${bal(Number(s.budget_total) - Number(s.realized_total))}</td></tr></tfoot>
    </table></section>

    <section id="p-payables" role="tabpanel">
    ${s.payables.length ? `<table><thead><tr><th>Libellé</th><th class="n">Exercice</th><th class="n">Montant</th></tr></thead>
      <tbody>${s.payables.map((p) => `<tr><td>${esc(p.label)}</td><td class="n">${p.exercice}</td><td class="n">${money(p.amount)}</td></tr>`).join("")}</tbody></table>`
      : `<p class="empty">Aucune dette en attente de règlement.</p>`}
    </section>

    <section id="p-entries" role="tabpanel">
      <table><thead><tr><th>Date</th><th>Libellé</th><th>Affectation</th><th class="n">Montant</th></tr></thead>
      <tbody>${s.entries.map((e) => `<tr><td>${e.date}</td><td>${esc(e.label)}</td><td>${esc(e.what)}</td><td class="n">${bal(e.amount)}</td></tr>`).join("")}</tbody></table>
    </section>`;
  selectTab(tab);
}

// --- tabs (the selected one survives refreshes and restarts)
const TABS = [
  ["members", "Propriétaires", (s) => s.members.length],
  ["expenses", "Dépenses", null],
  ["payables", "Dettes", (s) => s.payables.length],
  ["entries", "Opérations bancaires", (s) => s.entries.length],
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
}

$("main").addEventListener("click", (e) => {
  const b = e.target.closest("[data-tab]");
  if (b) selectTab(b.dataset.tab);
});

function groups(cats) {
  let html = "";
  for (const g of [...new Set(cats.map((c) => c.group))]) {
    const rows = cats.filter((c) => c.group === g);
    const line = (label, b, r, cls = "") =>
      `<tr class="${cls}"><td>${esc(label)}</td><td class="n">${money(b)}</td><td class="n">${money(r)}</td><td class="n">${bal(b - r)}</td></tr>`;
    if (rows.length === 1 && rows[0].label === g) html += line(g, Number(rows[0].budget), Number(rows[0].realized), "group");
    else {
      html += line(g, sum(rows, "budget"), sum(rows, "realized"), "group");
      for (const c of rows) html += line("    " + c.label, Number(c.budget), Number(c.realized));
    }
  }
  return html;
}

$("open").onclick = async () => {
  const d = await open({ directory: true, title: "Dossier de l'association" });
  if (d) openDir(d);
};
$("year").onchange = () => show();
$("import").onclick = async () => {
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
};

async function letters(kind, what) {
  try {
    const r = await invoke("letters", { dir, year: Number($("year").value), kind });
    await show(`<div class="alert ok">${r.count} ${what} enregistré(s) dans ${esc(r.folder)}</div>`);
  } catch (e) {
    await show(`<div class="alert">${esc(e)}</div>`);
  }
}
$("calls").onclick = () => letters("call", "appel(s) de charges");
$("statements").onclick = () => letters("statement", "arrêté(s) des comptes");

if (dir) openDir(dir);
