// Situation of the owners at year end: one document sent to all members before the general assembly.
// Data comes from letters.rs (amounts already formatted in French; neg: shown in red).
#let d = json(bytes(sys.inputs.data))
#let doc = d.doc
#show: page-setup

#assoc-box(d.assoc)
#v(1.5cm)
#align(center)[#strong(doc.title) \ #strong[EXERCICE #doc.year] \ #doc.period]
#if doc.provisional [
  #align(center, text(fill: red-ink)[*PROVISOIRE* \ #text(size: 9pt)[Situation établie avant approbation des comptes par l'assemblée générale]])
]
#v(1.2cm)

#let amount(a, bold: true) = {
  let t = n(a.text)
  let t = if bold { strong(t) } else { t }
  if a.neg { text(fill: red-ink, t) } else { t }
}
#let boxed(..rows) = table(
  columns: (5.1cm, 5.1cm),
  stroke: (x, y) => (left: 0.5pt, right: 0.5pt, top: if y == 0 { 0.5pt }, bottom: if y == rows.pos().len() - 1 { 0.5pt }),
  align: (x, y) => if x == 1 { right } else { left },
  inset: cell,
  ..rows.pos().flatten(),
)
#align(center, {
  table(
    columns: (5.1cm, 5.1cm), stroke: 0.5pt, align: center + horizon, inset: (x: 4pt, y: 8pt),
    strong[Propriétaires], strong(doc.column),
  )
  v(0.25cm)
  boxed(..doc.rows.map(r => (r.name, amount(r.amount))))
  v(0.25cm)
  boxed((strong[TOTAL], amount(doc.total)))
  v(0.25cm)
  table(columns: (5.1cm, 5.1cm), stroke: 0.5pt, align: (x, y) => if x == 1 { right } else { left }, inset: cell,
    strong[Créditeurs], amount(doc.creditors), strong[Débiteurs], amount(doc.debtors))
})
