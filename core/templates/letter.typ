// Letter to a member: call for payment or account statement.
// Data comes from letters.rs (amounts already formatted in French).
// Layout follows the former spreadsheet letters: Carlito (Calibri metrics), boxed tables.
#let d = json(bytes(sys.inputs.data))
#let doc = d.doc
#show: page-setup

#assoc-box(d.assoc)
#v(0.5cm)
#pad(left: 9.3cm, [#d.member.name \ #d.member.address.join(linebreak())])

// --- letter body (call only)
#if doc.kind == "call" [
  #v(0.5cm)
  #align(right, d.place_date)
  #v(0.4cm)
  #for p in doc.body.split("\n\n") [
    #multiline(p)
    #parbreak()
  ]
  #doc.signature.join(linebreak())
  #v(0.4cm)
  #align(center, underline(strong(doc.title)))
] else [
  #v(0.5cm)
  #align(center)[#strong(doc.title) \ #strong[EXERCICE #doc.year] \ #doc.period]
  #if doc.at("provisional", default: false) [
    #align(center, text(fill: red-ink)[*PROVISOIRE* \ #text(size: 9pt)[Arrêté des comptes émis avant approbation des comptes par l'assemblée générale]])
  ]
]
#v(0.4cm)

#strong(doc.groups_title)
#v(0.1cm)
#stack(
  table(
    columns: (5.3cm, 2.6cm),
    stroke: 0.5pt,
    align: (x, y) => if x == 1 { right } else { left },
    inset: cell,
    ..doc.groups.map(g => (g.label, n(g.amount))).flatten(),
    table.cell(align: right, strong[Total]), strong(n(doc.total)),
  ),
  if doc.has_share {
    table(
      columns: (5.3cm, 2.6cm, 1.8cm),
      stroke: (x, y) => if x == 0 { none } else { 0.5pt },
      align: (x, y) => if x == 2 { left } else { right },
      inset: cell,
      strong[Votre quote-part], strong(doc.permille), strong[Millièmes],
      [], strong(n(doc.share)), strong[Euros],
    )
  } else {
    block(above: 0.3cm)[Vous n'avez plus de lot dans l'association pour cet exercice.]
  },
)
#v(0.4cm)

#if doc.account_title != "" [
  #strong(doc.account_title)
  #v(0.1cm)
]
// account and result share the same right edge
#let width = 12.8cm
#let last = doc.rows.len() + 2 // the total row, after the rows and one blank row
#block(width: width, table(
  columns: (2cm, 7cm, 1.9cm, 1.9cm),
  // vertical lines everywhere, horizontal ones only around the header and the total
  stroke: (x, y) => (
    left: 0.5pt, right: 0.5pt,
    top: if y <= 1 or y == last { 0.5pt },
    bottom: if y == last { 0.5pt },
  ),
  fill: (x, y) => if y == 0 { luma(205) },
  align: (x, y) => if x == 1 { left } else if y == 0 or x == 0 { center } else { right },
  inset: cell,
  table.header([Date], [Rappel de votre compte], [Dépenses], [Recettes]),
  ..doc.rows.map(r => (r.date, r.label, n(r.debit), n(r.credit))).flatten(),
  [], [], [], [],
  table.cell(colspan: 2, align: right)[Total], n(doc.debit), n(doc.credit),
))
#v(0.4cm)

// result: yellow "amount to pay" on a call, boxed balance otherwise
#let due = doc.at("payment", default: "") != ""
#block(width: width, align(right, table(
  columns: (auto, 2.6cm),
  stroke: (x, y) => if due or x == 1 { 0.8pt },
  fill: if due { rgb("#ffff00") },
  align: (x, y) => if x == 0 { center } else { right },
  inset: (x: 6pt, y: 3pt),
  strong(doc.result_label), strong(doc.result),
)))

#if due [
  #v(0.4cm)
  #pad(left: 1.8cm, block(stroke: (left: 1.2pt), inset: (left: 6pt, y: 2pt))[
    // the first line and the "- …" lines are the instructions: in bold
    #let ls = doc.payment.split("\n")
    #for (i, l) in ls.enumerate() {
      if i == 0 or l.starts-with("-") [*#l* \ ] else {
        if i > 0 and (i == 1 or ls.at(i - 1).starts-with("-")) { v(0.5em) }
        [#h(1em)#l \ ]
      }
    }
  ])
]
