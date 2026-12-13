// Settings screen: the rules of the selected year (<year>/association.toml): owners (names,
// addresses, letter), share table (clé de répartition) and letter texts. A closed year's rules are read-only.
// Works on a copy `A`; nothing is written until "Enregistrer".

let A = null, info = null, known = new Set(), part = "owners", dirty = false;

async function openSettings(notice = "") {
  try {
    info = await invoke("get_assoc", { dir, year: Number($("year").value) });
    A = structuredClone(info.assoc);
    known = new Set(info.used); // ids used in the year's accounts: read-only
    dirty = false;
    renderSettings(notice);
  } catch (e) {
    $("main").innerHTML = `<div class="alert">${esc(e)}</div>`;
  }
}

function renderSettings(notice = "") {
  $("main").innerHTML = notice + `
    <div class="yearbar">
      <button data-set="back">← Retour aux comptes</button>
      <span class="hint">${info.closed ? `Règles de l'exercice clôturé ${info.year} : lecture seule.`
        : `Règles propres à l'exercice ${info.year}.`}</span>
      <span class="spacer"></span>
      <span class="hint" id="dirty">${dirty ? "Modifications non enregistrées" : ""}</span>
      ${info.closed ? "" : `<button data-set="save" class="primary">Enregistrer</button>`}
    </div>
    <nav class="tabs" role="tablist">
      <button role="tab" data-part="owners" aria-selected="${part === "owners"}">Propriétaires <span class="count">${A.members.length}</span></button>
      <button role="tab" data-part="shares" aria-selected="${part === "shares"}">Répartition</button>
      <button role="tab" data-part="letters" aria-selected="${part === "letters"}">Courriers</button>
    </nav>
    <section role="tabpanel">${part === "owners" ? owners() : part === "shares" ? shares() : letters()}</section>`;
  if (part === "shares") previewShares();
}

// --- owners
function owners() {
  const opts = (v) => [["", "Standard"], ...info.variants.map((k) => [k, k])]
    .map(([k, l]) => `<option value="${esc(k)}" ${(v ?? "") === k ? "selected" : ""}>${esc(l)}</option>`).join("");
  const ro = info.closed ? "disabled" : "";
  return `<table class="form">
    <thead><tr><th>Identifiant</th><th>Nom</th><th>Adresse</th><th>Courrier</th><th></th></tr></thead>
    <tbody>${A.members.map((m, i) => `<tr>
      <td><input data-path="members.${i}.id" value="${esc(m.id)}" ${known.has(m.id) ? "readonly title=\"Utilisé dans les comptes : non modifiable\"" : ""} size="12" ${ro}></td>
      <td><input data-path="members.${i}.name" value="${esc(m.name)}" size="30" ${ro}></td>
      <td><textarea data-path="members.${i}.address" rows="3" cols="34" ${ro}>${esc(m.address)}</textarea></td>
      <td><select data-path="members.${i}.letter" ${ro}>${opts(m.letter)}</select></td>
      <td>${info.closed || known.has(m.id) ? "" : `<button data-set="del-member" data-i="${i}" title="Supprimer">✕</button>`}</td></tr>`).join("")}
    </tbody></table>
    ${info.closed ? "" : `<p><button data-set="add-member">+ Ajouter un propriétaire</button>
    <span class="hint">Un propriétaire qui figure dans les comptes de l'exercice ne peut pas être supprimé.</span></p>`}`;
}

// --- association details and letter texts
function letters() {
  const ro = info.closed ? "readonly" : "";
  const field = (path, label, rows, hint = "") => {
    const v = path.split(".").reduce((o, k) => o?.[k], A) ?? "";
    return `<label class="field"><span>${label}${hint ? ` <small class="hint">${hint}</small>` : ""}</span>
      ${rows ? `<textarea data-path="${path}" rows="${rows}" ${ro}>${esc(v)}</textarea>` : `<input data-path="${path}" value="${esc(v)}" ${ro}>`}</label>`;
  };
  const VARIANTS = { copro: "Appel, variante « copro » (propriétaires ayant ce modèle de courrier)", anticipation: "Appel par anticipation (tant que le budget n'est pas voté)" };
  return `<div class="budgetform">
      <span class="hint">${info.closed ? "Exercice clôturé : textes figés." : `Textes des courriers ${info.year}. Variables possibles : ${info.placeholders.join(", ")}.`}</span>
      <span class="spacer"></span>
      <button data-set="preview" data-kind="call">Aperçu appel</button><button data-set="preview" data-kind="statement">Aperçu arrêté</button>
    </div>
    <div class="letters">
      <fieldset><legend>Association</legend>
        ${field("name", "Nom")}${field("address", "Adresse", 3)}${field("city", "Ville", 0, "en tête de lettre : « Ville, le 01/05/2026 »")}
      </fieldset>
      <fieldset><legend>Appel de charges</legend>
        ${field("letters.call", "Texte de l'appel", 9)}
        ${Object.keys(A.letters.variants).map((k) => field(`letters.variants.${k}`, VARIANTS[k] ?? `Variante « ${esc(k)} »`, 9)).join("")}
        ${field("letters.payment", "Modalités de paiement", 6, "imprimées sous le montant à payer")}
        ${field("letters.signature", "Signature", 2)}
      </fieldset>
    </div>`;
}

// --- share table of the year
function shares() {
  const t = A.shares, locked = info.closed, ro = locked ? "disabled" : "";
  const memberOpts = (v) => A.members.map((m) => `<option value="${esc(m.id)}" ${m.id === v ? "selected" : ""}>${esc(m.name)}</option>`).join("");
  return `<p class="hint">Répartition de l'exercice ${info.year}. Le propriétaire au 1er janvier paie l'année entière :
      une vente se reporte dans la répartition de l'exercice suivant.</p>

    <h2>Tronçons</h2>
    <table class="form"><thead><tr><th>Code</th><th>Nom</th><th class="n">Longueur (m)</th><th></th></tr></thead>
    <tbody>${t.segments.map((s, i) => `<tr>
      <td><input data-path="shares.segments.${i}.id" value="${esc(s.id)}" size="4" ${ro}></td>
      <td><input data-path="shares.segments.${i}.label" value="${esc(s.label)}" size="30" ${ro}></td>
      <td class="n"><input class="amount" data-path="shares.segments.${i}.length_m" data-type="num" value="${esc(s.length_m).replace(".", ",")}" ${ro}></td>
      <td>${locked ? "" : `<button data-set="del-seg" data-i="${i}" title="Supprimer">✕</button>`}</td></tr>`).join("")}
    </tbody></table>
    ${locked ? "" : `<p><button data-set="add-seg">+ Ajouter un tronçon</button></p>`}

    <h2>Lots</h2>
    <table class="form"><thead><tr><th>Propriétaire</th><th>Parcelles</th><th class="n">Logements</th>
      <th>Tronçons desservis</th><th class="n">Millièmes</th><th></th></tr></thead>
    <tbody>${t.lots.map((l, i) => `<tr>
      <td><select data-path="shares.lots.${i}.member" ${ro}>${memberOpts(l.member)}</select></td>
      <td><input data-path="shares.lots.${i}.parcels" data-type="list" value="${esc((l.parcels || []).join(" "))}" size="12" ${ro}></td>
      <td class="n"><input class="amount small" type="number" min="1" data-path="shares.lots.${i}.dwellings" data-type="int" value="${l.dwellings}" ${ro}></td>
      <td>${t.segments.map((s) => `<label class="seg"><input type="checkbox" data-lot="${i}" data-seg="${esc(s.id)}"
        ${l.segments.includes(s.id) ? "checked" : ""} ${ro}> ${esc(s.id)}</label>`).join(" ")}</td>
      <td class="n" data-pm="${esc(l.member)}"></td>
      <td>${locked ? "" : `<button data-set="del-lot" data-i="${i}" title="Supprimer">✕</button>`}</td></tr>`).join("")}
    </tbody>
    <tfoot><tr><td colspan="4">Total</td><td class="n" id="pm-total"></td><td></td></tr></tfoot></table>
    ${locked ? "" : `<p><button data-set="add-lot">+ Ajouter un lot</button>
      <span class="hint">Un même propriétaire peut avoir plusieurs lots : ses millièmes s'additionnent.</span></p>`}
    <div id="pm-error"></div>`;
}

let previewTimer;
function previewShares() {
  clearTimeout(previewTimer);
  previewTimer = setTimeout(async () => {
    const cells = document.querySelectorAll("[data-pm]");
    try {
      const pm = await invoke("preview_shares", { table: A.shares });
      for (const c of cells) c.textContent = (pm[c.dataset.pm] ?? "—").toString().replace(".", ",");
      $("pm-total").textContent = Object.values(pm).reduce((t, v) => t + Number(v), 0).toFixed(3).replace(".", ",");
      $("pm-error").innerHTML = "";
    } catch (e) {
      for (const c of cells) c.textContent = "";
      $("pm-error").innerHTML = `<div class="alert">${esc(e)}</div>`;
    }
  }, 200);
}

// --- editing
function setPath(path, value) {
  const keys = path.split(".");
  let o = A;
  for (const k of keys.slice(0, -1)) o = o[k];
  o[keys.at(-1)] = value;
}

function touched() {
  dirty = true;
  const d = $("dirty");
  if (d) d.textContent = "Modifications non enregistrées";
}

$("main").addEventListener("input", (e) => {
  if (!A || !e.target.closest("[role=tabpanel]")) return;
  const el = e.target;
  if (el.dataset.path) {
    const v = el.value, type = el.dataset.type;
    const value = type === "int" ? parseInt(v, 10) || 0
      : type === "num" ? v.replace(/\s/g, "").replace(",", ".")
      : type === "list" ? v.split(/[\s,;]+/).filter(Boolean)
      : el.tagName === "SELECT" && el.dataset.path.endsWith(".letter") ? v || null
      : v;
    setPath(el.dataset.path, value);
  } else if (el.dataset.seg) {
    const lot = A.shares.lots[el.dataset.lot];
    lot.segments = el.checked ? [...new Set([...lot.segments, el.dataset.seg])] : lot.segments.filter((s) => s !== el.dataset.seg);
  } else return;
  touched();
  if (part === "shares") previewShares();
});

$("main").addEventListener("click", async (e) => {
  const b = e.target.closest("[data-set], [data-part]");
  if (!b || !A) return;
  if (b.dataset.part) { part = b.dataset.part; return renderSettings(); }
  const t = A.shares, i = Number(b.dataset.i);
  switch (b.dataset.set) {
    case "back":
      if (dirty && !(await window.__TAURI__.dialog.ask("Abandonner les modifications non enregistrées ?", { title: "Association" }))) return;
      A = null;
      return show();
    case "save":
      try {
        await invoke("save_assoc", { dir, year: info.year, assoc: A });
        return openSettings(`<div class="alert ok">Règles ${info.year} enregistrées. Les exercices suivants sont recalculés.</div>`);
      } catch (err) {
        return renderSettings(`<div class="alert">Non enregistré :<ul>${String(err).split("\n").map((l) => `<li>${esc(l)}</li>`).join("")}</ul></div>`);
      }
    case "preview":
      // the preview uses the saved texts: save first what was typed
      try {
        if (dirty && !info.closed) {
          await invoke("save_assoc", { dir, year: info.year, assoc: A });
          dirty = false;
          renderSettings(`<div class="alert ok">Règles ${info.year} enregistrées.</div>`);
        }
        await invoke("preview_letter", { dir, year: info.year, kind: b.dataset.kind });
      } catch (err) {
        renderSettings(`<div class="alert">Non enregistré :<ul>${String(err).split("\n").map((l) => `<li>${esc(l)}</li>`).join("")}</ul></div>`);
      }
      return;
    case "add-member": A.members.push({ id: "", name: "", address: "" }); break;
    case "del-member": A.members.splice(i, 1); break;
    case "add-seg": t.segments.push({ id: "", label: "", length_m: "0" }); break;
    case "del-seg": {
      const id = t.segments[i].id;
      t.segments.splice(i, 1);
      t.lots.forEach((l) => (l.segments = l.segments.filter((s) => s !== id)));
      break;
    }
    case "add-lot": t.lots.push({ member: A.members[0]?.id ?? "", parcels: [], dwellings: 1, segments: t.segments.map((s) => s.id) }); break;
    case "del-lot": t.lots.splice(i, 1); break;
    default: return;
  }
  touched();
  renderSettings();
});
