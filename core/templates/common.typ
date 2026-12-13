// Shared by every document (prepended to each template by letters.rs).
#let red-ink = rgb("#c00000")
#let cell = (x: 4pt, y: 3.5pt)
#let page-setup(body) = {
  set page(paper: "a4", margin: (left: 2.2cm, right: 2.2cm, top: 2.2cm, bottom: 1.8cm))
  set text(font: "Carlito", size: 10pt, lang: "fr")
  set par(justify: false, leading: 0.45em, spacing: 1em)
  body
}
#let multiline(text) = text.split("\n").join(linebreak())
// amount without the euro sign, as in the tables of the former letters
#let n(s) = s.replace("\u{a0}€", "")
// association name and address, top left, in bold with a rule on the left and below
#let assoc-box(a) = block(stroke: (left: 0.8pt, bottom: 1.5pt), inset: (left: 3pt, right: 1.2cm, y: 3pt),
  text(size: 11pt, strong[#a.name \ #a.address.join(linebreak())]))
