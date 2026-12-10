# Знаки валют по языку и региону из замера macOS (signs.txt: язык регион код знак) -> locale_currency_signs.rs.
# и место знака (placement.txt: язык регион вид).
# Запуск: python3 signs.py signs.txt locale_currency_signs.rs <версия macOS> placement.txt  (см. run.sh)
import collections, sys
rows = [l.rstrip('\n').split(' ', 3) for l in open(sys.argv[1], encoding='utf-8')]
codes = sorted({c for _, _, c, _ in rows})
by = collections.defaultdict(collections.Counter)
for l, r, c, s in rows:
    by[(l, c)][s] += 1
top = {k: v.most_common(1)[0][0] for k, v in by.items()}
langs = sorted({l for l, _, _, _ in rows})
def pack(pairs): return '|'.join(f'{c}={s}' for c, s in sorted(pairs))
diffs = collections.defaultdict(list)
for l, r, c, s in rows:
    if s != top[(l, c)]:
        diffs[(l, r)].append((c, s))
sets = sorted({pack(v) for v in diffs.values()})
index = {s: i for i, s in enumerate(sets)}
q = lambda x: '"' + x.replace('\\', '\\\\').replace('"', '\\"') + '"'
o = ['//! Создано из замера знаков валют macOS (NumberFormatter, вид «валюта», знак каждого кода ISO',
     '//! для пар «язык + регион» листа), macOS %s. Не править руками: пересборка — tools/locale-formats/run.sh.' % (sys.argv[3] if len(sys.argv) > 3 else '?'), '',
     '/// Коды ISO валют macOS (Locale.commonISOCurrencyCodes).',
     'pub(crate) const CODES: &str = %s;' % q('|'.join(codes)), '',
     '/// Знаки языка, отличные от кода, по большинству регионов: «код=знак|…».',
     'pub(crate) const BY_LANGUAGE: &[(&str, &str)] = &[']
o += ['    (%s, %s),' % (q(l), q(pack((c, top[(l, c)]) for c in codes if top[(l, c)] != c))) for l in langs]
o += ['];', '', '/// Наборы отличий региона от знаков языка: «код=знак|…».', 'pub(crate) const REGION_SETS: &[&str] = &[']
o += ['    %s,' % q(s) for s in sets]
o += ['];', '', '/// Регионы языка с отличиями: «регион:номер набора|…».', 'pub(crate) const REGIONS: &[(&str, &str)] = &[']
for l in langs:
    o.append('    (%s, %s),' % (q(l), q('|'.join(f'{r}:{index[pack(v)]}' for (ll, r), v in sorted(diffs.items()) if ll == l))))
o += ['];']
place = [l.split() for l in open(sys.argv[4], encoding='utf-8')]
kinds = collections.defaultdict(collections.Counter)
for l, r, k in place:
    kinds[l][k] += 1
o += ['', '/// Место знака валюты: вид языка по большинству регионов и регионы с другим видом —',
      '/// «вид|регион:вид|…»; p — до числа вплотную, P — до числа через пробел, s — после через пробел, S — после вплотную.',
      'pub(crate) const PLACEMENT: &[(&str, &str)] = &[']
for l in langs:
    main = kinds[l].most_common(1)[0][0]
    o.append('    (%s, %s),' % (q(l), q('|'.join([main] + [f'{r}:{k}' for ll, r, k in place if ll == l and k != main]))))
o += ['];']
open(sys.argv[2], 'w', encoding='utf-8').write('\n'.join(o) + '\n')
print(len(codes), 'кодов,', len(sets), 'наборов,', len(diffs), 'пар с отличиями')
