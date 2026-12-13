// Click a column header to sort the table by it (again: reverse). Works on every table except the
// budget (its group subtotals must stay above their lines). The choice is kept while the screens are
// redrawn: a table is recognised by its header texts.
// Pinned rows stay where they are: the "add" rows (tr.new), a line being created (tr.editing[data-idx=""])
// and message rows (a single cell spanning the table).

const sorts = new Map(); // header texts → { col, dir: 1 | -1 }

const headerKey = (table) => [...table.tHead.rows[0].cells].map((th) => th.textContent.trim()).join("|");
const sortable = (table) => table.tHead && table.tBodies[0] && table.id !== "budget";
const pinned = (tr) => tr.matches("tr.new, tr.editing[data-idx='']") || tr.cells.length === 1;

/** What a cell shows, as something comparable: a number (amount, millièmes, date) or text. */
function cellValue(td) {
  if (!td) return null;
  const field = td.querySelector("input:not([type=checkbox]), select, textarea");
  const raw = (field ? (field.tagName === "SELECT" ? field.selectedOptions[0]?.textContent : field.value) : td.textContent) ?? "";
  const t = raw.trim();
  if (!t || t === "—") return null;
  const date = t.match(/^(\d{2})\/(\d{2})\/(\d{4})$/);
  if (date) return Number(date[3] + date[2] + date[1]);
  const n = t.replace(/[\s  €]/g, "").replace("−", "-");
  if (/^-?\d+(,\d+)?$/.test(n)) return Number(n.replace(",", ".")); // 1 234,56 €
  if (/^-?\d+\.\d+$/.test(n)) return Number(n); // millièmes 22.709
  return t;
}

function compare(a, b) {
  if (a === null || b === null) return a === b ? 0 : a === null ? 1 : -1; // empty cells last
  if (typeof a === "number" && typeof b === "number") return a - b;
  return String(a).localeCompare(String(b), "fr", { numeric: true, sensitivity: "base" });
}

function applySort(table) {
  const s = sorts.get(headerKey(table));
  for (const th of table.tHead.rows[0].cells) {
    th.classList.toggle("sortable", th.textContent.trim() !== "");
    th.removeAttribute("aria-sort");
  }
  if (!s) return;
  table.tHead.rows[0].cells[s.col]?.setAttribute("aria-sort", s.dir > 0 ? "ascending" : "descending");
  const body = table.tBodies[0], rows = [...body.rows];
  const movable = rows.filter((r) => !pinned(r));
  const first = rows.findIndex((r) => !pinned(r));
  if (first < 0) return; // nothing to sort
  const top = rows.slice(0, first);
  const bottom = rows.filter((r) => pinned(r) && !top.includes(r));
  const sorted = movable
    .map((r, i) => ({ r, i, v: cellValue(r.cells[s.col]) }))
    .sort((a, b) => s.dir * compare(a.v, b.v) || a.i - b.i) // stable: equal values keep their order
    .map((x) => x.r);
  const order = [...top, ...sorted, ...bottom];
  if (order.some((r, i) => r !== rows[i])) body.append(...order); // only when it changes (no redraw loop)
}

const applyAll = () => document.querySelectorAll("#main table").forEach((t) => sortable(t) && applySort(t));

$("main").addEventListener("click", (e) => {
  const th = e.target.closest("thead th.sortable");
  const table = th?.closest("table");
  if (!th || !sortable(table)) return;
  const key = headerKey(table), cur = sorts.get(key);
  sorts.set(key, { col: th.cellIndex, dir: cur?.col === th.cellIndex ? -cur.dir : 1 });
  applySort(table);
});

// screens are redrawn often (saves, edits, tab changes): sort again after each redraw
let pending = false;
new MutationObserver(() => {
  if (pending) return;
  pending = true;
  queueMicrotask(() => { pending = false; applyAll(); });
}).observe($("main"), { childList: true, subtree: true });
