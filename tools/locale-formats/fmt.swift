// Поведение форматов macOS для пар «язык + регион»: строки образца и шаблоны.
import Foundation
let langs = try! String(contentsOfFile: CommandLine.arguments[1], encoding: .utf8).split(separator: "\n").map(String.init)
let regions = try! String(contentsOfFile: CommandLine.arguments[2], encoding: .utf8).split(separator: "\n").map(String.init)
var c = DateComponents(); c.year = 2014; c.month = 1; c.day = 5; c.hour = 7; c.minute = 8; c.second = 9
var cal = Calendar(identifier: .gregorian); cal.timeZone = TimeZone(identifier: "UTC")!
let d = cal.date(from: c)!
c.hour = 19; let e = cal.date(from: c)!
var out: [[String: String]] = []
for l in langs { for r in regions {
  let loc = Locale(identifier: "\(l)_\(r)")
  let f = DateFormatter(); f.locale = loc; f.timeZone = cal.timeZone; f.calendar = Calendar(identifier: .gregorian)
  func s(_ ds: DateFormatter.Style, _ ts: DateFormatter.Style, _ x: Date) -> (String, String) { f.dateStyle = ds; f.timeStyle = ts; return (f.string(from: x), f.dateFormat ?? "") }
  var row: [String: String] = ["l": l, "r": r]
  for (k, ds, ts, x) in [("short", DateFormatter.Style.short, DateFormatter.Style.none, d), ("medium", .medium, .none, d), ("long", .long, .none, d), ("full", .full, .none, d), ("tshort", .none, .short, e), ("tmedium", .none, .medium, d), ("sample", .short, .medium, d)] {
    let (v, p) = s(ds, ts, x); row[k] = v; row[k + "P"] = p }
  let n = NumberFormatter(); n.locale = loc; n.numberStyle = .decimal; n.minimumFractionDigits = 2; n.maximumFractionDigits = 2
  row["num"] = n.string(from: 1234.56); row["dec"] = n.decimalSeparator; row["grp"] = n.groupingSeparator
  let m = NumberFormatter(); m.locale = loc; m.numberStyle = .currency; m.maximumFractionDigits = 0
  row["cur"] = m.string(from: 4568); row["sym"] = m.currencySymbol
  let p = NumberFormatter(); p.locale = loc; p.numberStyle = .percent; row["pct"] = p.string(from: 0.25)
  out.append(row) } }
let data = try! JSONSerialization.data(withJSONObject: out, options: [.sortedKeys])
FileManager.default.createFile(atPath: CommandLine.arguments[3], contents: data)
print("rows", out.count)
