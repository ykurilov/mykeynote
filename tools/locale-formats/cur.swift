// Знаков после запятой у валюты региона по macOS (NumberFormatter, вид «валюта»).
import Foundation
let regions = try! String(contentsOfFile: CommandLine.arguments[1], encoding: .utf8).split(separator: "\n").map(String.init)
for r in regions {
  let n = NumberFormatter(); n.locale = Locale(identifier: "ru_\(r)"); n.numberStyle = .currency
  print(r, n.currencyCode ?? "-", n.maximumFractionDigits, n.string(from: 4567.89) ?? "")
}
