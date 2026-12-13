// Editing a year (open years only): bank lines, this year's debts, transfers between members.
// Each change goes through a Rust command that validates it and refuses stale edits.

let Y = null; // summary currently shown
let editing = null; // bank line being edited: null, "new" or its index in the year file

const today = () => { // local date, yyyy-mm-dd
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};
const fixed = (n) => (Math.round(n * 100) / 100).toFixed(2);

// --- bank lines
function assignSelect(s, e = {}) {
  const o = s.options;
  const settles = [e.settles ?? []].flat(); // one id or a list
  const several = settles.length > 1;
  const opt = (v, label, sel) => `<option value="${esc(v)}" ${sel ? "selected" : ""}>${esc(label)}</option>`;
  return `<select data-f="assign" aria-label="Affectation">
    ${opt("", "— à affecter —", !e.member && !e.category && !settles.length)}
    <optgroup label="Versement d'un propriétaire">${o.members.map((m) => opt(`m:${m.id}`, m.name, e.member === m.id)).join("")}</optgroup>
    <optgroup label="Dépense de l'exercice">${o.categories.map((c) => opt(`c:${c.id}`, c.label, e.category === c.id)).join("")}</optgroup>
    ${o.debts.length ? `<optgroup label="Règlement d'une dette reportée">${o.debts.map((p) =>
      opt(`p:${p.id}`, `${p.label} (${p.exercice}, ${money(p.amount)})`, !several && settles[0] === p.id)).join("")}
      ${o.debts.length > 1 ? opt("p*", "Plusieurs dettes…", several) : ""}</optgroup>` : ""}
  </select>
  <div class="debts" ${several ? "" : "hidden"}>${o.debts.map((p) => `<label><input type="checkbox" data-debt="${esc(p.id)}" ${settles.includes(p.id) ? "checked" : ""}>
    ${esc(p.label)} (${p.exercice}, ${money(p.amount)})</label>`).join("")}</div>`;
}

function entryForm(s, line) {
  const e = line?.raw ?? { date: today(), label: "", amount: "-0" };
  const pick = line?.todo && line.suggest ? line.suggest.entry : e; // unassigned: the suggestion is preselected
  const amount = Math.abs(Number(e.amount));
  return `<tr class="editing" data-idx="${line ? line.idx : ""}">
    <td>${dateInput('data-f="date"', e.date)}</td>
    <td><input data-f="label" value="${esc(e.label)}" placeholder="Libellé"></td>
    <td>${assignSelect(s, pick)}</td>
    <td class="n"><select data-f="sign" aria-label="Sens"><option value="-1" ${Number(e.amount) <= 0 ? "selected" : ""}>Sortie</option>
      <option value="1" ${Number(e.amount) > 0 ? "selected" : ""}>Entrée</option></select>
      <input class="amount" data-f="amount" value="${amount ? fixed(amount).replace(".", ",") : ""}" placeholder="0,00"></td>
    <td class="actions"><button data-ed="entry-save" class="primary">Enregistrer</button><button data-ed="cancel">Annuler</button></td>
  </tr>`;
}

// filters of the bank lines, kept while the screen is redrawn
let filterText = "";
const filterWhat = new Set();
const TODO = "À affecter";
const whatOf = (e) => (e.todo ? TODO : e.what);
const plain = (t) => String(t).normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
function shown(e) {
  if (filterWhat.size && !filterWhat.has(whatOf(e))) return false;
  // every word typed must appear somewhere: date, description, assignment, note, amount (1489,40 or 1 489,40)
  const hay = plain([e.date, e.label, whatOf(e), e.note ?? "", e.amount, money(e.amount), money(e.amount).replace(/\s/g, "")].join(" "));
  return plain(filterText).split(/\s+/).filter(Boolean).every((w) => hay.includes(w));
}
function entriesTotals(s) {
  const rows = s.entries.filter(shown);
  const credit = rows.reduce((t, e) => t + Math.max(Number(e.amount), 0), 0);
  const debit = rows.reduce((t, e) => t + Math.min(Number(e.amount), 0), 0);
  const card = (k, v) => `<div class="card"><div class="k">${k}</div><div class="v">${v}</div></div>`;
  return card(rows.length === s.entries.length ? "Opérations" : `Opérations affichées (sur ${s.entries.length})`, rows.length)
    + card("Crédits", bal(fixed(credit))) + card("Débits", bal(fixed(debit))) + card("Solde", bal(fixed(credit + debit)));
}
let filterGroups = []; // [title, names] of the list shown
const openGroups = new Set(); // groups unfolded
// a whole group ticked is named by its title
function whatLabel() {
  if (!filterWhat.size) return "Affectation : toutes";
  const full = filterGroups.filter(([, ws]) => ws.length && ws.every((w) => filterWhat.has(w)));
  const parts = [...full.map(([t]) => t), ...[...filterWhat].filter((w) => !full.some(([, ws]) => ws.includes(w)))];
  return `Affectation : ${parts.length <= 2 ? parts.join(" + ") : `${filterWhat.size} choisies`}`;
}
// redraw only what the filters change (typing keeps the focus)
function filterEntries() {
  document.querySelectorAll("tr[data-row]").forEach((tr) => (tr.hidden = !shown(Y.entries.find((e) => e.idx === Number(tr.dataset.row)))));
  const foot = document.querySelector("#entries-foot");
  if (foot) foot.innerHTML = entriesTotals(Y);
  const sum = document.querySelector(".ef-what summary");
  if (sum) sum.textContent = whatLabel();
  const reset = document.querySelector("[data-ed=ef-reset]");
  if (reset) reset.hidden = !filterText && !filterWhat.size;
  syncGroups();
}
const kindOf = (e) => (e.todo ? "todo" : e.raw.member ? "m" : e.raw.category ? "c" : "p");
const GROUPS = [["m", "Propriétaires"], ["c", "Dépenses"], ["p", "Règlements de dettes"]];
function entriesFilters(s) {
  const count = new Map(), kind = new Map();
  for (const e of s.entries) {
    count.set(whatOf(e), (count.get(whatOf(e)) ?? 0) + 1);
    kind.set(whatOf(e), kindOf(e));
  }
  for (const w of filterWhat) if (!count.has(w)) count.set(w, 0); // chosen in another year: can still be unticked
  const item = (w) => `<label><input type="checkbox" data-ef="${esc(w)}" ${filterWhat.has(w) ? "checked" : ""}> ${esc(w)} <small>${count.get(w)}</small></label>`;
  const names = [...count.keys()].sort((a, b) => a.localeCompare(b, "fr"));
  filterGroups = GROUPS.map(([k, title]) => [title, names.filter((w) => kind.get(w) === k)]);
  const groups = filterGroups.map(([title, ws]) => {
    const open = openGroups.has(title);
    return ws.length ? `<div class="ef-group"><div class="ef-head">
        <button type="button" class="ef-fold" data-group="${esc(title)}" aria-expanded="${open}" title="${open ? "Replier" : "Déplier"}">${open ? "▾" : "▸"}</button>
        <label><input type="checkbox" data-efg> ${title}</label><small>${ws.reduce((t, w) => t + count.get(w), 0)}</small></div>
      <div class="ef-items" ${open ? "" : "hidden"}>${ws.map(item).join("")}</div></div>` : "";
  });
  const other = names.filter((w) => w !== TODO && !GROUPS.some(([k]) => kind.get(w) === k)); // chosen elsewhere, absent here
  return `<div class="filters">
    <input type="search" id="ef-text" placeholder="Rechercher (libellé, date, montant…)" value="${esc(filterText)}" aria-label="Rechercher">
    <details class="ef-what"><summary>${esc(whatLabel())}</summary><div class="ef-list">
      ${count.has(TODO) ? item(TODO) : ""}${groups.join("")}${other.map(item).join("")}
    </div></details>
    <button data-ed="ef-reset" ${filterText || filterWhat.size ? "" : "hidden"}>Effacer les filtres</button>
  </div>`;
}
// keep the open list inside the window: below its button (above when there is more room there),
// shifted left if needed, scrolling inside if too tall
function placeList() {
  const list = document.querySelector(".ef-what[open] .ef-list");
  if (!list) return;
  const button = list.parentElement.getBoundingClientRect(), margin = 12;
  const below = innerHeight - button.bottom - margin, above = button.top - margin;
  const up = below < 250 && above > below;
  Object.assign(list.style, { top: up ? "auto" : "100%", bottom: up ? "100%" : "auto", maxHeight: `${up ? above : below}px`, left: "0px" });
  const right = button.left + list.offsetWidth;
  if (right > innerWidth - margin) list.style.left = `${Math.max(margin - button.left, innerWidth - margin - right)}px`;
}
addEventListener("resize", placeList);
document.addEventListener("toggle", (ev) => ev.target.matches?.(".ef-what") && placeList(), true);

// a group's box: ticked when all its lines are, half-ticked when some are
function syncGroups() {
  document.querySelectorAll(".ef-group").forEach((g) => {
    const boxes = [...g.querySelectorAll("[data-ef]")], on = boxes.filter((c) => c.checked).length;
    const head = g.querySelector("[data-efg]");
    head.checked = on === boxes.length;
    head.indeterminate = on > 0 && on < boxes.length;
  });
}

function entriesPanel(s) {
  Y = s;
  const edit = !s.closed;
  const row = (e) => editing === e.idx ? entryForm(s, e) : `<tr class="${e.todo ? "todo" : ""}" data-row="${e.idx}" ${shown(e) ? "" : "hidden"}>
    <td>${e.date}</td><td>${esc(e.label)}</td>
    <td>${e.todo ? `<strong>À affecter</strong>${e.note ? ` <small>(${esc(e.note)})</small>` : ""}${e.suggest && edit ? `
      <div class="suggest">Suggestion : <b>${esc(e.suggest.label)}</b> <small>${esc(e.suggest.why)}</small>
        <button data-ed="accept" data-idx="${e.idx}">Accepter</button></div>` : ""}` : esc(e.what)}</td>
    <td class="n">${bal(e.amount)}</td>
    <td class="actions">${edit ? `<button data-ed="entry-edit" data-idx="${e.idx}">${e.todo ? "Affecter" : "Modifier"}</button>
      <button data-ed="entry-del" data-idx="${e.idx}" title="Supprimer">✕</button>` : ""}</td></tr>`;
  return `${edit ? `<div class="budgetform">
      ${s.todo ? `<span class="warn">${s.todo} opération(s) à affecter : à régler avant la clôture.</span>` : `<span class="hint">Opérations importées ou saisies à la main.</span>`}
      <span class="spacer"></span>
      ${s.entries.filter((e) => e.todo && e.suggest).length > 1 ? `<button data-ed="accept-all">Accepter les ${s.entries.filter((e) => e.todo && e.suggest).length} suggestions</button>` : ""}
      <button id="import" title="Importer des opérations bancaires au format Compta (CSV)">Importer (CSV)…</button>
      <button data-ed="entry-new">+ Ajouter une opération</button></div>` : ""}
    ${entriesFilters(s)}
    <div class="cards" id="entries-foot">${entriesTotals(s)}</div>
    <table class="form"><thead><tr><th>Date</th><th>Libellé</th><th>Affectation</th><th class="n">Montant</th><th></th></tr></thead>
    <tbody>${editing === "new" ? entryForm(s, null) : ""}${s.entries.map(row).join("")}</tbody></table>`;
}

function readEntry(tr, line) {
  const f = (k) => tr.querySelector(`[data-f=${k}]`).value;
  const amount = num(f("amount"));
  const date = isoDate(f("date"));
  if (!date) throw "Date à indiquer.";
  if (!amount) throw "Montant à indiquer.";
  const e = { date, label: f("label").trim(), amount: fixed(Number(f("sign")) * Math.abs(amount)) };
  const [k, id] = f("assign").split(/:(.*)/);
  if (k === "m") e.member = id;
  else if (k === "c") e.category = id;
  else if (k === "p") e.settles = id;
  else if (k === "p*") {
    e.settles = [...tr.querySelectorAll(".debts:not([hidden]) [data-debt]:checked")].map((c) => c.dataset.debt);
    if (e.settles.length < 2) throw "Cocher au moins deux dettes (ou choisir la dette dans la liste).";
  }
  else if (line?.raw.note) e.note = line.raw.note; // still unassigned: keep the import note
  return e;
}

// --- debts of this year (carried ones are read-only)
function payablesPanel(s) {
  const edit = !s.closed;
  const cats = (v) => s.options.categories.map((c) => `<option value="${esc(c.id)}" ${c.id === v ? "selected" : ""}>${esc(c.label)}</option>`).join("");
  const row = (p) => p.editable && edit ? `<tr data-id="${esc(p.id)}">
      <td><input data-f="label" value="${esc(p.label)}"></td><td><select data-f="category">${cats(p.category)}</select></td>
      <td class="n">${p.exercice}</td><td class="n"><input class="amount" data-f="amount" value="${fixed(Number(p.amount)).replace(".", ",")}"></td>
      <td class="actions"><button data-ed="pay-save">Enregistrer</button><button data-ed="pay-del" title="Supprimer">✕</button></td></tr>`
    : `<tr><td>${esc(p.label)}</td><td>${esc(p.category_label)}</td><td class="n">${p.exercice}${p.exercice < s.year ? " <small class=\"hint\">(reportée)</small>" : ""}</td>
      <td class="n">${money(p.amount)}</td><td></td></tr>`;
  return `${edit ? `<div class="budgetform"><span class="hint">Dépenses de ${s.year} non payées à la clôture (facture pas encore reçue, estimation du déneigement…).
      Elles comptent dans le réalisé de ${s.year} ; leur règlement se fera depuis une opération bancaire de l'exercice suivant.</span></div>` : ""}
    <table class="form"><thead><tr><th>Libellé</th><th>Poste</th><th class="n">Exercice</th><th class="n">Montant</th><th></th></tr></thead>
    <tbody>${s.payables.map(row).join("") || `<tr><td colspan="5" class="hint">Aucune dette en attente de règlement.</td></tr>`}
    ${edit ? `<tr data-id="" class="new"><td><input data-f="label" placeholder="Nouvelle dette (ex. Déneigement ${s.year}-${s.year + 1})"></td>
      <td><select data-f="category">${cats(null)}</select></td><td class="n">${s.year}</td>
      <td class="n"><input class="amount" data-f="amount" placeholder="0,00"></td><td class="actions"><button data-ed="pay-add">Ajouter</button></td></tr>` : ""}
    </tbody></table>`;
}

function readPayable(tr) {
  const f = (k) => tr.querySelector(`[data-f=${k}]`).value;
  if (!f("label").trim()) throw "Libellé à indiquer.";
  if (!(num(f("amount")) > 0)) throw "Montant à indiquer.";
  return { id: "", label: f("label").trim(), category: f("category"), exercice: Y.year, amount: fixed(num(f("amount"))) };
}

// --- transfers between members (under the owners table)
function transfersPanel(s) {
  const edit = !s.closed;
  if (!edit && !s.transfers.length) return "";
  const members = s.options.members.map((m) => `<option value="${esc(m.id)}">${esc(m.name)}</option>`).join("");
  return `<h2>Transferts entre propriétaires</h2>
    <p class="hint">Un montant passe du compte d'un propriétaire à celui d'un autre, sans passer par la banque (ex. reprise du solde du vendeur par l'acheteur).</p>
    <table class="form"><thead><tr><th>Date</th><th>Libellé</th><th>Du compte de</th><th>Au compte de</th><th class="n">Montant</th><th></th></tr></thead>
    <tbody>${s.transfers.map((t) => `<tr><td>${t.date}</td><td>${esc(t.label)}</td><td>${esc(t.from)}</td><td>${esc(t.to)}</td>
      <td class="n">${money(t.amount)}</td><td class="actions">${edit ? `<button data-ed="tr-del" data-idx="${t.idx}" title="Supprimer">✕</button>` : ""}</td></tr>`).join("")}
    ${edit ? `<tr class="new"><td>${dateInput('data-f="date"', today().startsWith(String(s.year)) ? today() : `${s.year}-12-31`)}</td>
      <td><input data-f="label" placeholder="Libellé"></td><td><select data-f="from">${members}</select></td><td><select data-f="to">${members}</select></td>
      <td class="n"><input class="amount" data-f="amount" placeholder="0,00"></td><td class="actions"><button data-ed="tr-add">Ajouter</button></td></tr>` : ""}
    </tbody></table>`;
}

// --- actions
// the affectation list closes on a click elsewhere
document.addEventListener("click", (ev) => {
  const open = document.querySelector(".ef-what[open]");
  if (open && !open.contains(ev.target)) open.open = false;
  if (ev.target.closest(".ef-what summary")) {
    syncGroups();
  }
  const fold = ev.target.closest(".ef-fold");
  if (fold) {
    const items = fold.closest(".ef-group").querySelector(".ef-items"), title = fold.dataset.group;
    items.hidden = !items.hidden;
    if (items.hidden) openGroups.delete(title);
    else openGroups.add(title);
    fold.textContent = items.hidden ? "▸" : "▾";
    fold.setAttribute("aria-expanded", !items.hidden);
    fold.title = items.hidden ? "Déplier" : "Replier";
    placeList();
  }
});
$("main").addEventListener("input", (ev) => {
  if (ev.target.id !== "ef-text") return;
  filterText = ev.target.value;
  filterEntries();
});
$("main").addEventListener("change", (ev) => {
  const boxes = ev.target.matches("[data-efg]") ? ev.target.closest(".ef-group").querySelectorAll("[data-ef]") : ev.target.matches("[data-ef]") ? [ev.target] : [];
  for (const c of boxes) {
    c.checked = ev.target.checked;
    filterWhat[c.checked ? "add" : "delete"](c.dataset.ef);
  }
  if (boxes.length) filterEntries();
  if (ev.target.matches("[data-f=assign]")) ev.target.nextElementSibling.hidden = ev.target.value !== "p*";
});
$("main").addEventListener("click", async (ev) => {
  const b = ev.target.closest("[data-ed]");
  if (!b || !Y) return;
  const year = Y.year, tr = b.closest("tr");
  const line = (idx) => Y.entries.find((e) => e.idx === Number(idx));
  const call = async (cmd, args, msg) => {
    await invoke(cmd, { dir, year, ...args });
    editing = null;
    await show(`<div class="alert ok">${msg}</div>`);
  };
  try {
    switch (b.dataset.ed) {
      case "ef-reset":
        filterText = "";
        filterWhat.clear();
        $("ef-text").value = "";
        document.querySelectorAll("[data-ef]").forEach((c) => (c.checked = false));
        return filterEntries();
      case "entry-new": editing = "new"; break;
      case "entry-edit": editing = Number(b.dataset.idx); break;
      case "cancel": editing = null; break;
      case "entry-save": {
        const old = tr.dataset.idx === "" ? null : line(tr.dataset.idx);
        return call("put_entry", { index: old?.idx ?? null, original: old?.raw ?? null, entry: readEntry(tr, old) }, "Opération enregistrée.");
      }
      case "accept": {
        const l = line(b.dataset.idx);
        return call("put_entry", { index: l.idx, original: l.raw, entry: l.suggest.entry }, `« ${esc(l.label)} » affectée : ${esc(l.suggest.label)}.`);
      }
      case "accept-all": {
        const todo = Y.entries.filter((e) => e.todo && e.suggest);
        if (!(await window.__TAURI__.dialog.ask(todo.map((l) => `${l.date}  ${l.label}  →  ${l.suggest.label}`).join("\n"), { title: `Accepter ${todo.length} suggestions ?` }))) return;
        let done = 0, error = "";
        for (const l of todo) {
          try {
            await invoke("put_entry", { dir, year, index: l.idx, original: l.raw, entry: l.suggest.entry });
            done++;
          } catch (err) {
            error = `<br>« ${esc(l.label)} » : ${esc(err)}`;
            break;
          }
        }
        editing = null;
        return show(`<div class="alert ${error ? "" : "ok"}">${done} opération(s) affectée(s) sur ${todo.length}.${error}</div>`);
      }
      case "entry-del": {
        const old = line(b.dataset.idx);
        if (!(await window.__TAURI__.dialog.ask(`Supprimer l'opération « ${old.label} » (${old.date}) ?`, { title: "Suppression" }))) return;
        return call("put_entry", { index: old.idx, original: old.raw, entry: null }, "Opération supprimée.");
      }
      case "pay-add": return call("put_payable", { id: null, payable: readPayable(tr) }, "Dette ajoutée.");
      case "pay-save": return call("put_payable", { id: tr.dataset.id, payable: readPayable(tr) }, "Dette enregistrée.");
      case "pay-del": return call("put_payable", { id: tr.dataset.id, payable: null }, "Dette supprimée.");
      case "tr-add": {
        const f = (k) => tr.querySelector(`[data-f=${k}]`).value;
        if (!(num(f("amount")) > 0)) throw "Montant à indiquer.";
        const date = isoDate(f("date"));
        if (!date) throw "Date à indiquer.";
        const t = { date, label: f("label").trim() || "Transfert", from: f("from"), to: f("to"), amount: fixed(num(f("amount"))) };
        return call("put_transfer", { index: null, original: null, transfer: t }, "Transfert ajouté.");
      }
      case "tr-del": {
        const t = Y.transfers.find((x) => x.idx === Number(b.dataset.idx));
        return call("put_transfer", { index: t.idx, original: t.raw, transfer: null }, "Transfert supprimé.");
      }
      default: return;
    }
    $("p-entries").innerHTML = entriesPanel(Y);
    $("p-entries").querySelector("[data-f=label], [data-f=assign]")?.focus();
  } catch (e) {
    const box = document.createElement("div");
    box.className = "alert edit-error";
    box.innerHTML = String(e).split("\n").map(esc).join("<br>");
    document.querySelector(".edit-error")?.remove();
    b.closest("section")?.prepend(box);
  }
});
