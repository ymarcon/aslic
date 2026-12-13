// « Évolution » tab: key figures of every year, as SVG bar charts (no library).
// Colors: the first three slots of a palette checked for colour-blind readers; values stay in text colors.
const SERIES = ["#257de0", "#f47230", "#00b894"];
const compact = new Intl.NumberFormat("fr-FR", { notation: "compact", maximumFractionDigits: 1 });

// ~4 round ticks covering [lo, hi]
function ticks(lo, hi) {
  const raw = (hi - lo) / 5 || 1;
  const p = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * p).find((s) => s >= raw);
  const out = [];
  for (let v = Math.floor(lo / step) * step; v <= hi + step / 2; v += step) out.push(v);
  if (out.at(-1) < hi) out.push(out.at(-1) + step);
  return out;
}

// bar from the baseline to y, its far end rounded (4px)
function bar(x, base, y, w) {
  const r = Math.min(4, w / 2, Math.abs(base - y));
  if (y < base) return `M${x},${base}V${y + r}Q${x},${y} ${x + r},${y}H${x + w - r}Q${x + w},${y} ${x + w},${y + r}V${base}Z`;
  return `M${x},${base}V${y - r}Q${x},${y} ${x + r},${y}H${x + w - r}Q${x + w},${y} ${x + w},${y - r}V${base}Z`;
}

/** Grouped bars: one group per year, one bar per series. domain: shared [lo, hi] (small multiples). */
function barChart(years, series, { width = 640, height = 240, domain = null, current = null } = {}) {
  const W = width, H = height, L = 52, R = 8, T = 10, B = 24;
  const all = series.flatMap((s) => s.values);
  const [lo, hi] = domain ?? [Math.min(0, ...all), Math.max(0, ...all)];
  const tk = ticks(lo, hi);
  const y = (v) => T + (H - T - B) * (1 - (v - tk[0]) / (tk.at(-1) - tk[0]));
  const gw = (W - L - R) / years.length;
  const bw = Math.min(30, (gw * 0.7 - 2 * (series.length - 1)) / series.length);
  const grid = tk.map((v) => `<line x1="${L}" x2="${W - R}" y1="${y(v)}" y2="${y(v)}" class="${v === 0 ? "zero" : "grid"}"/>
    <text x="${L - 6}" y="${y(v) + 4}" class="tick" text-anchor="end">${compact.format(v)} €</text>`).join("");
  const bars = years.map((yr, i) => {
    const x0 = L + gw * i + (gw - (bw * series.length + 2 * (series.length - 1))) / 2;
    const marks = series.map((s, j) => {
      const v = s.values[i];
      return `<path d="${bar(x0 + j * (bw + 2), y(0), y(v), bw)}" fill="${s.color}"><title>${esc(s.name)} ${yr.year} : ${money(v)}</title></path>`;
    }).join("");
    const label = `${yr.year}${yr.closed ? "" : "*"}`;
    return `${marks}<text x="${L + gw * (i + 0.5)}" y="${H - 6}" text-anchor="middle" class="tick${yr.year === current ? " cur" : ""}">${label}</text>`;
  }).join("");
  const legend = series.length > 1 ? `<div class="legend">${series.map((s) => `<span><i style="background:${s.color}"></i>${esc(s.name)}</span>`).join("")}</div>` : "";
  return `${legend}<svg viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" class="chart" role="img">${grid}${bars}</svg>`;
}

/** Same figures as a table: years in columns. */
function figuresTable(years, rows) {
  return `<details class="figures"><summary>Voir les chiffres</summary><table>
    <thead><tr><th></th>${years.map((y) => `<th class="n">${y.year}${y.closed ? "" : "*"}</th>`).join("")}</tr></thead>
    <tbody>${rows.map(([name, vals]) => `<tr><td>${esc(name)}</td>${vals.map((v) => `<td class="n">${money(v)}</td>`).join("")}</tr>`).join("")}</tbody></table></details>`;
}

async function evolutionPanel(current) {
  const el = $("p-evolution");
  const ys = await invoke("evolution", { dir }).catch((e) => (el.innerHTML = `<div class="alert">${esc(e)}</div>`, null));
  if (!ys) return;
  if (ys.length < 2) {
    el.innerHTML = `<p class="hint">Les graphiques apparaissent dès que le dossier contient au moins deux exercices.</p>`;
    return;
  }
  const num = (k) => ys.map((y) => Number(y[k]));
  const spend = [
    { name: "Budget voté", color: SERIES[0], values: num("budget") },
    { name: "Dépenses réalisées", color: SERIES[1], values: num("realized") },
  ];
  const cash = [
    { name: "Banque au 31/12", color: SERIES[0], values: num("bank") },
    { name: "Soldes des propriétaires", color: SERIES[1], values: num("balances") },
    { name: "Dettes fournisseurs", color: SERIES[2], values: num("debts") },
  ];
  // areas of expense: every group seen in any year, in the order of the latest year
  const labels = [...new Set(ys.toReversed().flatMap((y) => y.groups.map((g) => g.label)))];
  const groups = labels.map((l) => ({ name: l, color: SERIES[0], values: ys.map((y) => Number(y.groups.find((g) => g.label === l)?.amount ?? 0)) }));
  const flat = groups.flatMap((g) => g.values);
  const domain = [Math.min(0, ...flat), Math.max(0, ...flat)];
  // drawn at their real size, so that the text keeps its size (redrawn when the tab is shown again)
  const cw = el.clientWidth || 900;
  const cols = Math.max(1, Math.floor((cw + 12) / (300 + 12)));
  const mw = Math.floor((cw - 12 * (cols - 1)) / cols);
  const open = ys.some((y) => !y.closed) ? `<p class="hint">* exercice en cours : chiffres provisoires.</p>` : "";
  el.innerHTML = `
    <h2>Budget et dépenses réalisées</h2>
    ${barChart(ys, spend, { width: cw, current })}
    ${figuresTable(ys, spend.map((s) => [s.name, s.values]))}
    <h2>Trésorerie au 31 décembre</h2>
    <p class="hint">Banque = soldes des propriétaires (avances − retards) + dettes fournisseurs + écart de contrôle.</p>
    ${barChart(ys, cash, { width: cw, current })}
    ${figuresTable(ys, cash.map((s) => [s.name, s.values]))}
    <h2>Dépenses réalisées par rubrique</h2>
    <p class="hint">Même échelle pour toutes les rubriques. Un montant négatif : dépense estimée les années précédentes, finalement moins chère.</p>
    <div class="multiples">${groups.map((g) => `<div><h3>${esc(g.name)}</h3>${barChart(ys, [g], { width: mw, height: 160, domain, current })}</div>`).join("")}</div>
    ${figuresTable(ys, groups.map((g) => [g.name, g.values]))}
    ${open}`;
}
