// Letter to a member: call for payment or account statement.
// Data comes from letters.rs (amounts already formatted in French).
#let d = json(bytes(sys.inputs.data))
#let doc = d.doc

#set page(paper: "a4", margin: (x: 2cm, top: 1.4cm, bottom: 1.4cm))
#set text(font: "Libertinus Serif", size: 10pt, lang: "fr")
#set par(justify: true)

#let multiline(text) = text.split("\n").join(linebreak())

// --- header: association top left, recipient in the window-envelope position
#grid(columns: (1fr, 8cm),
  [#strong(d.assoc.name) \ #d.assoc.address.join(linebreak())],
  [],
)
#v(0.3cm)
#align(right, box(width: 8cm, align(left)[#d.member.name \ #d.member.address.join(linebreak())]))
#v(0.25cm)
#align(right, d.place_date)
#v(0.3cm)

// --- letter body (call only)
#if doc.kind == "call" [
  #for p in doc.body.split("\n\n") [
    #multiline(p)
    #parbreak()
  ]
  #v(0.3cm)
  #pad(left: 9cm, doc.signature.join(linebreak()))
  #v(0.4cm)
]

#align(center)[
  #text(size: 14pt, weight: "bold", doc.title)
  #if "subtitle" in doc [ \ #doc.subtitle ]
]
#if doc.at("provisional", default: false) [
  #align(center, text(fill: rgb("#b3261e"))[*PROVISOIRE* \ #text(size: 9pt)[Arrêté des comptes émis avant approbation des comptes par l'assemblée générale]])
]
#v(0.25cm)

// first-amount: index of the first column holding amounts (right-aligned)
#let money-table(columns, first-amount, header, rows, footer) = table(
  columns: columns,
  stroke: (x, y) => if y == 0 { (bottom: 0.6pt) } else { (bottom: 0.3pt + luma(200)) },
  align: (x, y) => if x >= first-amount { right } else { left },
  inset: (x: 5pt, y: 3pt),
  table.header(..header.map(h => strong(h))),
  ..rows.flatten(),
  ..footer.map(f => strong(f)),
)

== #doc.groups_title
#money-table(
  (1fr, 4cm), 1,
  ("Poste", "Montant"),
  doc.groups.map(g => (g.label, g.amount)),
  ("Total", doc.total),
)
#v(0.2cm)
#if doc.has_share [
  #align(right)[Votre quote-part : *#doc.permille millièmes*, soit *#doc.share*]
] else [
  #align(right)[Vous n'avez plus de lot dans l'association pour cet exercice.]
]
#v(0.25cm)

== #doc.account_title
#money-table(
  (2.3cm, 1fr, 3cm, 3cm), 2,
  ("Date", "Libellé", "Débit", "Crédit"),
  doc.rows.map(r => (r.date, r.label, r.debit, r.credit)),
  ("", "Total", doc.debit, doc.credit),
)
#v(0.3cm)
#align(right, box(stroke: 0.8pt, inset: 8pt)[#strong(doc.result_label) : #strong(doc.result)])

#if doc.at("payment", default: "") != "" [
  #v(0.3cm)
  #block(fill: luma(245), inset: 10pt, radius: 3pt, width: 100%, multiline(doc.payment))
]
