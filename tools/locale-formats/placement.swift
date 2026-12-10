// Место знака валюты в паре «язык + регион» (NumberFormatter, вид «валюта», positiveFormat): l r вид.
// Вид: p — знак до числа вплотную, P — до числа через пробел, s — после через пробел, S — после вплотную.
import Foundation
let langs = try! String(contentsOfFile: CommandLine.arguments[1], encoding: .utf8).split(separator: "\n").map(String.init)
let regions = try! String(contentsOfFile: CommandLine.arguments[2], encoding: .utf8).split(separator: "\n").map(String.init)
for l in langs { for r in regions {
  let n = NumberFormatter(); n.locale = Locale(identifier: "\(l)_\(r)"); n.numberStyle = .currency
  let p = Array((n.positiveFormat ?? "").unicodeScalars.filter { $0 != "\u{200F}" && $0 != "\u{200E}" })
  let space: (Unicode.Scalar) -> Bool = { $0 == " " || $0 == "\u{00A0}" || $0 == "\u{202F}" }
  let kind: String
  if p.first == "¤" { kind = p.count > 1 && space(p[1]) ? "P" : "p" }
  else { kind = p.count > 1 && space(p[p.count - 2]) ? "s" : "S" }
  print(l, r, kind)
} }
