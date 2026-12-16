// A small Markdown reader for aide.md: titles, paragraphs, lists, tables, code, quotes, bold,
// italic, links. Only what aide.md uses.

const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]!);
export const slug = (s: string) => s.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase()
  .replace(/[^a-z0-9 -]/g, '').trim().replace(/ +/g, '-');

function inline(s: string) {
  return esc(s)
    .replace(/`([^`]+)`/g, '<code>$1</code>')
    .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
    .replace(/\*([^*]+)\*/g, '<em>$1</em>')
    .replace(/\\\*/g, '*')
    .replace(/\[([^\]]+)\]\(([^)]+)\)/g, '<a href="$2">$1</a>');
}

export function markdown(src: string) {
  const lines = src.replace(/\r/g, '').split('\n');
  const out: string[] = [];
  let i = 0;
  const at = (k: number) => lines[k] ?? '';
  const cells = (l: string) => l.trim().replace(/^\||\|$/g, '').split('|').map((c) => c.trim());
  while (i < lines.length) {
    const l = at(i);
    let m: RegExpMatchArray | null;
    if (!l.trim()) { i++; continue; }
    if (l.startsWith('```')) {
      const code = [];
      while (++i < lines.length && !at(i).startsWith('```')) code.push(at(i));
      i++;
      out.push(`<pre>${esc(code.join('\n'))}</pre>`);
    } else if ((m = l.match(/^(#{1,4}) (.*)/))) {
      const n = m[1]!.length;
      out.push(`<h${n} id="${slug(m[2]!)}">${inline(m[2]!)}</h${n}>`);
      i++;
    } else if (l.startsWith('|')) {
      const rows = [];
      while (i < lines.length && at(i).startsWith('|')) rows.push(cells(at(i++)));
      const [head = [], , ...body] = rows; // the second row is the |---| separator
      out.push(`<table><thead><tr>${head.map((c) => `<th>${inline(c)}</th>`).join('')}</tr></thead>
        <tbody>${body.map((r) => `<tr>${r.map((c) => `<td>${inline(c)}</td>`).join('')}</tr>`).join('')}</tbody></table>`);
    } else if (/^(- |\d+\. )/.test(l)) {
      const tag = /^\d/.test(l) ? 'ol' : 'ul';
      const items = [];
      while (i < lines.length && /^(- |\d+\. )/.test(at(i))) items.push(at(i++).replace(/^(- |\d+\. )/, ''));
      out.push(`<${tag}>${items.map((x) => `<li>${inline(x)}</li>`).join('')}</${tag}>`);
    } else if (l.startsWith('>')) {
      const q = [];
      while (i < lines.length && at(i).startsWith('>')) q.push(at(i++).replace(/^> ?/, ''));
      out.push(`<blockquote>${inline(q.join(' '))}</blockquote>`);
    } else {
      // paragraph: consecutive lines, each kept on its own line
      const p = [];
      while (i < lines.length && at(i).trim() && !/^(#|```|\||- |\d+\. |>)/.test(at(i))) p.push(at(i++));
      out.push(`<p>${p.map(inline).join('<br>')}</p>`);
    }
  }
  return out.join('\n');
}
