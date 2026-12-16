// « Aide » screen: aide.md shown with a small Markdown reader (titles, paragraphs, lists,
// tables, code, quotes, bold, italic, links). Only what aide.md uses: no library.

const slug = (s) => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase()
  .replace(/[^a-z0-9 -]/g, "").trim().replace(/ +/g, "-");

function inline(s) {
  return esc(s)
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/\*([^*]+)\*/g, "<em>$1</em>")
    .replace(/\\\*/g, "*")
    .replace(/\[([^\]]+)\]\(([^)]+)\)/g, '<a href="$2">$1</a>');
}

function markdown(src) {
  const lines = src.replace(/\r/g, "").split("\n");
  const out = [];
  let i = 0;
  const cells = (l) => l.trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim());
  while (i < lines.length) {
    const l = lines[i];
    let m;
    if (!l.trim()) { i++; continue; }
    if (l.startsWith("```")) {
      const code = [];
      while (++i < lines.length && !lines[i].startsWith("```")) code.push(lines[i]);
      i++;
      out.push(`<pre>${esc(code.join("\n"))}</pre>`);
    } else if ((m = l.match(/^(#{1,4}) (.*)/))) {
      const n = m[1].length;
      out.push(`<h${n} id="${slug(m[2])}">${inline(m[2])}</h${n}>`);
      i++;
    } else if (l.startsWith("|")) {
      const rows = [];
      while (i < lines.length && lines[i].startsWith("|")) rows.push(cells(lines[i++]));
      const [head, , ...body] = rows; // the second row is the |---| separator
      out.push(`<table><thead><tr>${head.map((c) => `<th>${inline(c)}</th>`).join("")}</tr></thead>
        <tbody>${body.map((r) => `<tr>${r.map((c) => `<td>${inline(c)}</td>`).join("")}</tr>`).join("")}</tbody></table>`);
    } else if (/^(- |\d+\. )/.test(l)) {
      const ordered = /^\d/.test(l);
      const items = [];
      while (i < lines.length && /^(- |\d+\. )/.test(lines[i])) items.push(lines[i++].replace(/^(- |\d+\. )/, ""));
      const tag = ordered ? "ol" : "ul";
      out.push(`<${tag}>${items.map((x) => `<li>${inline(x)}</li>`).join("")}</${tag}>`);
    } else if (l.startsWith(">")) {
      const q = [];
      while (i < lines.length && lines[i].startsWith(">")) q.push(lines[i++].replace(/^> ?/, ""));
      out.push(`<blockquote>${inline(q.join(" "))}</blockquote>`);
    } else {
      // paragraph: consecutive lines, each kept on its own line
      const p = [];
      while (i < lines.length && lines[i].trim() && !/^(#|```|\||- |\d+\. |>)/.test(lines[i])) p.push(lines[i++]);
      out.push(`<p>${p.map(inline).join("<br>")}</p>`);
    }
  }
  return out.join("\n");
}

let beforeHelp = null; // screen to come back to

async function showHelp() {
  const text = await fetch("aide.md").then((r) => r.text()).catch((e) => `Aide introuvable : ${e}`);
  const version = await window.__TAURI__.app.getVersion().catch(() => "?");
  if (!document.querySelector(".help")) beforeHelp = $("main").innerHTML;
  $("main").innerHTML = `<div class="yearbar"><button data-help="back">← Retour</button>
    <span class="hint">Compta ASL, version ${esc(version)}</span></div>
    <article class="help">${markdown(text)}</article>`;
  window.scrollTo(0, 0);
}

$("help").onclick = showHelp;
$("main").addEventListener("click", (e) => {
  if (e.target.closest("[data-help=back]")) {
    if (dir) show();
    else $("main").innerHTML = beforeHelp;
    return;
  }
  // links inside the help: sections of the page
  const a = e.target.closest(".help a[href^='#']");
  if (a) {
    e.preventDefault();
    document.getElementById(a.getAttribute("href").slice(1))?.scrollIntoView({ behavior: "smooth" });
  }
});
