// Знак каждой валюты ISO в паре «язык + регион» (NumberFormatter, вид «валюта»): l r код знак.
import Foundation
let langs = try! String(contentsOfFile: CommandLine.arguments[1], encoding: .utf8).split(separator: "\n").map(String.init)
let regions = try! String(contentsOfFile: CommandLine.arguments[2], encoding: .utf8).split(separator: "\n").map(String.init)
let codes = Locale.commonISOCurrencyCodes
for l in langs { for r in regions {
  let n = NumberFormatter(); n.locale = Locale(identifier: "\(l)_\(r)"); n.numberStyle = .currency
  for c in codes { n.currencyCode = c; print(l, r, c, n.currencySymbol ?? "") }
} }
