// Situation of the owners at year end: one document sent to all members before the general assembly.
// Data comes from letters.rs (amounts already formatted in French; neg: shown in red).
#let d = json(bytes(sys.inputs.data))
#let doc = d.doc

#set page(paper: "a4", margin: (x: 2cm, top: 1.4cm, bottom: 1.4cm))
#set text(font: "Libertinus Serif", size: 10pt, lang: "fr")

#strong(d.assoc.name) \ #d.assoc.address.join(linebreak())
#v(0.25cm)
#align(right, d.place_date)
#v(0.5cm)

#align(center)[
  #text(size: 14pt, weight: "bold", doc.title) \ #doc.subtitle
]
#if doc.provisional [
  #align(center, text(fill: rgb("#b3261e"))[*PROVISOIRE* \ #text(size: 9pt)[Situation établie avant approbation des comptes par l'assemblée générale]])
]
#v(0.4cm)

#let amount(a) = if a.neg { text(fill: rgb("#b3261e"), a.text) } else { a.text }
#table(
  columns: (1fr, 4.5cm),
  stroke: (x, y) => if y == 0 { (bottom: 0.6pt) } else { (bottom: 0.3pt + luma(200)) },
  align: (x, y) => if x == 1 { right } else { left },
  inset: (x: 5pt, y: 3pt),
  table.header(strong("Propriétaire"), strong(doc.column)),
  ..doc.rows.map(r => (r.name, amount(r.amount))).flatten(),
  strong("Total"), strong(amount(doc.total)),
  [Créditeurs], amount(doc.creditors),
  [Débiteurs], amount(doc.debtors),
)
#v(0.3cm)
#text(size: 9pt)[Solde positif : avance du propriétaire. Solde négatif (en rouge) : montant restant dû.]
