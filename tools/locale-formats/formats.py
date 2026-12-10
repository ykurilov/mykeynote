# Таблицы форматов «язык + регион» из замера Foundation (fmt.json) -> locale_formats.rs.
# Запуск: python3 formats.py fmt.json locale_formats.rs cur.txt <версия macOS>  (см. run.sh)
import json,re,collections,sys
rows=json.load(open(sys.argv[1]))
def marker(pat,val):
    rx=''; i=0; g=False
    while i<len(pat):
        ch=pat[i]
        if ch=="'":
            j=pat.index("'",i+1); rx+=re.escape(pat[i+1:j] or "'"); i=j+1; continue
        if ch.isalpha():
            j=i
            while j<len(pat) and pat[j]==ch: j+=1
            if ch in 'aB' and not g: rx+='(?P<m>.+?)'; g=True
            else: rx+= '.+?' if ch in 'aB' else r'\d+'
            i=j; continue
        rx+=re.escape(ch); i+=1
    m=re.fullmatch(rx,val); return m.group('m') if (m and g) else ''
def h12(p): return any(c in p for c in 'hK')
def s(x): return json.dumps(x,ensure_ascii=False)
def split(by_key, val):
    """(значение по ключу, исключения [(l, r, значение)])"""
    by=collections.defaultdict(list)
    for r in rows: by[by_key(r)].append((r,val(r)))
    top={k:collections.Counter(v for _,v in lst).most_common(1)[0][0] for k,lst in by.items()}
    exc=[(r['l'],r['r'],v) for k,lst in by.items() for r,v in lst if v!=top[k]]
    return top, sorted(exc)
date, date_exc = split(lambda r:r['r'], lambda r:r['shortP'])
cycle, cycle_exc = split(lambda r:r['r'], lambda r:h12(r['tmediumP']))
time, time_exc = split(lambda r:(r['l'],h12(r['tmediumP'])), lambda r:(r['tmediumP'].replace('B','a'), r['tshortP'].replace('B','a')))
num, num_exc = split(lambda r:r['r'], lambda r:(r['dec'], r['grp'], r['grp'] in r['num']))
r12=[r for r in rows if h12(r['tmediumP'])]
by=collections.defaultdict(list)
for r in r12: by[r['l']].append((r,(marker(r['tmediumP'],r['tmedium']),marker(r['tshortP'],r['tshort']))))
per={l:collections.Counter(v for _,v in lst).most_common(1)[0][0] for l,lst in by.items()}
per_exc=sorted((r['l'],r['r'],v) for l,lst in by.items() for r,v in lst if v!=per[l])
B=lambda b:'true' if b else 'false'
o=['//! Создано из замера форматов macOS для пар «язык + регион» (DateFormatter, NumberFormatter,',
   '//! 33 языка листа × 249 регионов), macOS %s. Не править руками: пересборка — tools/locale-formats/run.sh.' % (sys.argv[4] if len(sys.argv) > 4 else '?'),'',
   '/// Короткая дата по региону.','pub(crate) const SHORT_DATE: &[(&str, &str)] = &[']
o+=['    (%s, %s),'%(s(k),s(v)) for k,v in sorted(date.items())]+['];','','/// Короткая дата, где язык меняет формат региона: язык, регион, формат.','pub(crate) const SHORT_DATE_BY_LANGUAGE: &[(&str, &str, &str)] = &[']
o+=['    (%s, %s, %s),'%(s(l),s(r),s(v)) for l,r,v in date_exc]+['];','','/// 12-часовое время в регионе.','pub(crate) const HOURS_12: &[(&str, bool)] = &[']
o+=['    (%s, %s),'%(s(k),B(v)) for k,v in sorted(cycle.items())]+['];','','/// Исключения 12-часового времени: язык, регион.','pub(crate) const HOURS_12_BY_LANGUAGE: &[(&str, &str, bool)] = &[']
o+=['    (%s, %s, %s),'%(s(l),s(r),B(v)) for l,r,v in cycle_exc]+['];','','/// Время языка: язык, 12 часов, с секундами, без секунд.','pub(crate) const TIME: &[(&str, bool, &str, &str)] = &[']
o+=['    (%s, %s, %s, %s),'%(s(l),B(c),s(a),s(b)) for (l,c),(a,b) in sorted(time.items())]+['];','','/// Время, где регион меняет формат языка: язык, регион, с секундами, без секунд.','pub(crate) const TIME_BY_REGION: &[(&str, &str, &str, &str)] = &[']
o+=['    (%s, %s, %s, %s),'%(s(l),s(r),s(a),s(b)) for l,r,(a,b) in time_exc]+['];','','/// Числа по региону: дробная часть, разряды, разряд в 1234.','pub(crate) const NUMBERS: &[(&str, &str, &str, bool)] = &[']
o+=['    (%s, %s, %s, %s),'%(s(k),s(a),s(b),B(c)) for k,(a,b,c) in sorted(num.items())]+['];','','/// Числа, где язык меняет формат региона: язык, регион, дробная часть, разряды, разряд в 1234.','pub(crate) const NUMBERS_BY_LANGUAGE: &[(&str, &str, &str, &str, bool)] = &[']
o+=['    (%s, %s, %s, %s, %s),'%(s(l),s(r),s(a),s(b),B(c)) for l,r,(a,b,c) in num_exc]+['];','','/// До и после полудня по языку.','pub(crate) const DAY_PERIODS: &[(&str, &str, &str)] = &[']
o+=['    (%s, %s, %s),'%(s(l),s(a),s(b)) for l,(a,b) in sorted(per.items())]+['];','','/// До и после полудня, где регион меняет обозначения языка.','pub(crate) const DAY_PERIODS_BY_REGION: &[(&str, &str, &str, &str)] = &[']
o+=['    (%s, %s, %s, %s),'%(s(l),s(r),s(a),s(b)) for l,r,(a,b) in per_exc]+['];']
open(sys.argv[2],'w').write('\n'.join(o)+'\n')
print(len(date_exc),len(cycle_exc),len(time_exc),len(num_exc),len(per_exc))
# Знаков у валюты региона, если не 2 (cur.txt: регион, валюта, знаки, образец).
if len(sys.argv) > 3:
    cur=[l.split(' ',3) for l in open(sys.argv[3]).read().splitlines()]
    o=['','/// Знаков после запятой у валюты региона, где их не два (IDR, JPY — 0; BHD — 3).','pub(crate) const CURRENCY_DIGITS: &[(&str, u8)] = &[']
    o+=['    (%s, %s),'%(s(r),d) for r,c,d,_ in sorted(cur) if d!='2']+['];']
    o+=['','/// Код ISO валюты региона (NumberFormatter.currencyCode): «Валюта» в ячейках и ВАЛЮТАКОД() по региону документа.','pub(crate) const CURRENCY_CODES: &[(&str, &str)] = &[']
    o+=['    (%s, %s),'%(s(r),s(c)) for r,c,d,_ in sorted(cur) if c!='-']+['];']
    open(sys.argv[2],'a').write('\n'.join(o)+'\n')
