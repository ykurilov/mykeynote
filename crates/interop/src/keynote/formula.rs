//! Декодер формул таблиц Keynote (`TSCE.FormulaArchive` → строка `=...` для `mk-model`).
//!
//! Keynote хранит формулы в обратной польской записи (`ASTNodeArrayArchive`).
//! Поддерживаются локальные ссылки на ячейки и диапазоны, арифметика, сравнения,
//! конкатенация, проценты, литералы (числа, строки, булевы, даты) и таблица функций TSCE.
//! Межтабличные ссылки и неподдерживаемые узлы возвращают `None` — импортёр оставляет
//! вычисленное значение ячейки из файла и записывает пометку в отчёт.

use super::wire::ProtoMsg;

const MAX_AST_NODES: usize = 1024;
/// Предел длины формулы и строкового литерала (8 КБ): отсекает квадратичный рост и раздутые литералы.
const MAX_FORMULA_LEN: usize = 8 * 1024;
const MAX_COL: i32 = 10_000;
const MAX_ROW: i32 = 100_000;
const NUMBER_NODE_DECIMAL_HIGH: u64 = 0x3040_0000_0000_0000;
const FULL_COL_SENTINEL: i32 = 0x7FFF;
const FULL_ROW_SENTINEL: i32 = 0x7FFF_FFFF;

// Приоритеты операторов для расстановки скобок при переводе RPN → инфикс.
const PREC_CMP: u8 = 1;
const PREC_CONCAT: u8 = 2;
const PREC_ADD: u8 = 3;
const PREC_MUL: u8 = 4;
const PREC_POW: u8 = 5;
const PREC_UNARY: u8 = 6;
const PREC_ATOM: u8 = 7;

/// Извлечь 128-битный UUID из `TSP.UUID` (`lower = f1`, `upper = f2`).
pub(crate) fn parse_uuid(msg: &ProtoMsg) -> Option<(u64, u64)> {
    let lo = msg.u64(1)?;
    let hi = msg.u64(2)?;
    if lo == 0 && hi == 0 {
        None
    } else {
        Some((lo, hi))
    }
}

/// Декодировать `TSCE.FormulaArchive` для ячейки `(cell_row, cell_col)` (0-based)
/// в строку формулы вида `"=SUM(C2:C3)"`. При неподдерживаемой конструкции возвращает `None`.
pub(crate) fn decode_formula(
    formula_msg: &ProtoMsg,
    cell_row: usize,
    cell_col: usize,
    table_uuid: Option<(u64, u64)>,
) -> Option<String> {
    let arr = formula_msg.msg(1)?;
    let nodes = arr.repeated_msg(1);
    if nodes.is_empty() || nodes.len() > MAX_AST_NODES {
        return None;
    }

    let mut stack: Vec<(String, u8)> = Vec::new();
    for node in &nodes {
        let node_type = node.u32(1)?;
        match node_type {
            // Бинарные операторы: 1 +, 2 -, 3 *, 4 /, 5 ^, 6 &, 7 >, 8 >=, 9 <, 10 <=, 11 =, 12 <>
            1..=12 => {
                let (rhs, rp) = stack.pop()?;
                let (lhs, lp) = stack.pop()?;
                let (op, prec, non_assoc_rhs) = match node_type {
                    1 => ("+", PREC_ADD, false),
                    2 => ("-", PREC_ADD, true),
                    3 => ("*", PREC_MUL, false),
                    4 => ("/", PREC_MUL, true),
                    5 => ("^", PREC_POW, true),
                    6 => ("&", PREC_CONCAT, false),
                    7 => (">", PREC_CMP, true),
                    8 => (">=", PREC_CMP, true),
                    9 => ("<", PREC_CMP, true),
                    10 => ("<=", PREC_CMP, true),
                    11 => ("=", PREC_CMP, true),
                    12 => ("<>", PREC_CMP, true),
                    _ => return None,
                };
                if lhs.len().saturating_add(rhs.len()).saturating_add(op.len() + 4) > MAX_FORMULA_LEN
                {
                    return None;
                }
                let l = if lp < prec { format!("({lhs})") } else { lhs };
                let r = if rp < prec || (non_assoc_rhs && rp == prec) {
                    format!("({rhs})")
                } else {
                    rhs
                };
                let combined = format!("{l}{op}{r}");
                if combined.len() > MAX_FORMULA_LEN {
                    return None;
                }
                stack.push((combined, prec));
            }
            // Унарный минус (13), унарный плюс (14), процент (15).
            13 => {
                let (arg, ap) = stack.pop()?;
                if arg.len().saturating_add(3) > MAX_FORMULA_LEN {
                    return None;
                }
                let s = if ap < PREC_UNARY { format!("-({arg})") } else { format!("-{arg}") };
                stack.push((s, PREC_UNARY));
            }
            14 => {
                // Унарный плюс — оставляем аргумент на стеке без изменений.
                if stack.is_empty() {
                    return None;
                }
            }
            15 => {
                let (arg, ap) = stack.pop()?;
                if arg.len().saturating_add(3) > MAX_FORMULA_LEN {
                    return None;
                }
                let s = if ap < PREC_UNARY { format!("({arg})%") } else { format!("{arg}%") };
                stack.push((s, PREC_UNARY));
            }
            // Вызов функции (16).
            16 => {
                let fn_idx = node.u32(2)?;
                let name = function_name(fn_idx)?;
                let argc = node.u32(3).unwrap_or(0) as usize;
                if stack.len() < argc {
                    return None;
                }
                let start = stack.len() - argc;
                let total_len: usize = stack[start..]
                    .iter()
                    .map(|(s, _)| s.len())
                    .fold(name.len() + 2 + argc.saturating_sub(1), usize::saturating_add);
                if total_len > MAX_FORMULA_LEN {
                    return None;
                }
                let args: Vec<String> = stack.drain(start..).map(|(s, _)| s).collect();
                // Разделитель `;` однозначен в любой локали `mk-model` (запятая между цифрами
                // в русской локали читается как десятичная, например `1000,1` → `1000.1`).
                stack.push((format!("{name}({})", args.join(";")), PREC_ATOM));
            }
            // Числовой литерал (17).
            17 => {
                let s = if node.u64(43) == Some(NUMBER_NODE_DECIMAL_HIGH) {
                    node.u64(42)?.to_string()
                } else {
                    let v = node.f64(4)?;
                    if !v.is_finite() {
                        return None;
                    }
                    format_number_literal(v)
                };
                if s.len() > MAX_FORMULA_LEN {
                    return None;
                }
                stack.push((s, PREC_ATOM));
            }
            // Логический литерал (18 = BOOLEAN_NODE, 23 = TOKEN_NODE).
            18 | 23 => {
                let b = node.bool(10).or_else(|| node.bool(5))?;
                stack.push((if b { "TRUE" } else { "FALSE" }.to_string(), PREC_ATOM));
            }
            // Строковый литерал (19).
            19 => {
                let raw = node.str(6).unwrap_or("");
                if raw.len() > MAX_FORMULA_LEN {
                    return None;
                }
                let escaped = raw.replace('"', "\"\"");
                if escaped.len().saturating_add(2) > MAX_FORMULA_LEN {
                    return None;
                }
                stack.push((format!("\"{escaped}\""), PREC_ATOM));
            }
            // Дата (20) — секунды от 2001-01-01 → DATE(y,m,d).
            20 => {
                let secs = node.f64(7)?;
                if !secs.is_finite() {
                    return None;
                }
                let (y, m, d) = apple_secs_to_ymd(secs)?;
                stack.push((format!("DATE({y};{m};{d})"), PREC_ATOM));
            }
            // Пустой аргумент (22).
            22 => {
                stack.push((String::new(), PREC_ATOM));
            }
            // Скобки / список аргументов (25).
            25 => {
                let argc = node.u32(13).unwrap_or(0) as usize;
                if stack.len() < argc {
                    return None;
                }
                let start = stack.len() - argc;
                let total_len: usize = stack[start..]
                    .iter()
                    .map(|(s, _)| s.len())
                    .fold(2 + argc.saturating_sub(1), usize::saturating_add);
                if total_len > MAX_FORMULA_LEN {
                    return None;
                }
                let args: Vec<String> = stack.drain(start..).map(|(s, _)| s).collect();
                stack.push((format!("({})", args.join(";")), PREC_ATOM));
            }
            // Старая локальная ссылка (27).
            27 => {
                let lr = node.msg(15)?;
                let r = lr.u32(1)? as i32;
                let c = lr.u32(2)? as i32;
                let r_abs = lr.u32(3).unwrap_or(0) != 0;
                let c_abs = lr.u32(4).unwrap_or(0) != 0;
                let s = format_cell_ref(c, r, c_abs, r_abs)?;
                stack.push((s, PREC_ATOM));
            }
            // Диапазон `a:b` (29 = COLON_NODE, 45 = COLON_NODE_WITH_UIDS).
            29 | 45 => {
                let (b, _) = stack.pop()?;
                let (a, _) = stack.pop()?;
                if a.len().saturating_add(b.len()).saturating_add(1) > MAX_FORMULA_LEN {
                    return None;
                }
                stack.push((format!("{a}:{b}"), PREC_ATOM));
            }
            // Битая ссылка (30 / 46).
            30 | 46 => {
                stack.push(("#REF!".to_string(), PREC_ATOM));
            }
            // Пробелы и маркеры thunk (32, 33, 34, 35) — игнорируем.
            32 | 33 | 34 | 35 => {}
            // Локальная ссылка на ячейку/строку/столбец (36 = CELL_REFERENCE_NODE).
            36 => {
                if is_foreign_table_ref(node, table_uuid) {
                    return None;
                }
                let s = decode_cell_ref_node(node, cell_row, cell_col)?;
                stack.push((s, PREC_ATOM));
            }
            // Диапазон `ASTColonTractArchive` (67 = COLON_TRACT_NODE).
            67 => {
                if is_foreign_table_ref(node, table_uuid) {
                    return None;
                }
                let s = decode_colon_tract_node(node, cell_row, cell_col)?;
                stack.push((s, PREC_ATOM));
            }
            // Межтабличные, массивы, длительность, LET/LAMBDA, категории, неизвестные функции и т.д.
            _ => return None,
        }
    }

    if stack.len() != 1 {
        return None;
    }
    let expr = stack.pop()?.0;
    if expr.is_empty() || expr.len() + 1 > MAX_FORMULA_LEN {
        return None;
    }
    Some(format!("={expr}"))
}

fn is_foreign_table_ref(node: &ProtoMsg, table_uuid: Option<(u64, u64)>) -> bool {
    let Some(extra) = node.msg(28) else {
        return false;
    };
    let Some(ref_uuid) = extra.msg(1).and_then(|u| parse_uuid(&u)) else {
        return false;
    };
    match table_uuid {
        Some(local) => ref_uuid != local,
        None => true,
    }
}

fn decode_cell_ref_node(node: &ProtoMsg, cell_row: usize, cell_col: usize) -> Option<String> {
    let col_msg = node.msg(26);
    let row_msg = node.msg(27);
    match (col_msg, row_msg) {
        (Some(cm), Some(rm)) => {
            let c_abs = cm.bool(2).unwrap_or(false);
            let r_abs = rm.bool(2).unwrap_or(false);
            let c_raw = cm.sint32(1).unwrap_or(0);
            let r_raw = rm.sint32(1).unwrap_or(0);
            let col = if c_abs { c_raw } else { (cell_col as i32).checked_add(c_raw)? };
            let row = if r_abs { r_raw } else { (cell_row as i32).checked_add(r_raw)? };
            format_cell_ref(col, row, c_abs, r_abs)
        }
        (Some(cm), None) => {
            let c_abs = cm.bool(2).unwrap_or(false);
            let c_raw = cm.sint32(1).unwrap_or(0);
            let col = if c_abs { c_raw } else { (cell_col as i32).checked_add(c_raw)? };
            let c_str = format_col_ref(col, c_abs)?;
            Some(format!("{c_str}:{c_str}"))
        }
        (None, Some(rm)) => {
            let r_abs = rm.bool(2).unwrap_or(false);
            let r_raw = rm.sint32(1).unwrap_or(0);
            let row = if r_abs { r_raw } else { (cell_row as i32).checked_add(r_raw)? };
            let r_str = format_row_ref(row, r_abs)?;
            Some(format!("{r_str}:{r_str}"))
        }
        (None, None) => None,
    }
}

fn decode_colon_tract_node(node: &ProtoMsg, cell_row: usize, cell_col: usize) -> Option<String> {
    let tract = node.msg(40)?;
    let sticky = node.msg(33);
    let r0_abs = sticky.as_ref().and_then(|s| s.bool(1)).unwrap_or(false);
    let c0_abs = sticky.as_ref().and_then(|s| s.bool(2)).unwrap_or(false);
    let r1_abs = sticky.as_ref().and_then(|s| s.bool(3)).unwrap_or(false);
    let c1_abs = sticky.as_ref().and_then(|s| s.bool(4)).unwrap_or(false);

    let rel_cols = tract.repeated_msg(1);
    let rel_rows = tract.repeated_msg(2);
    let abs_cols = tract.repeated_msg(3);
    let abs_rows = tract.repeated_msg(4);

    let resolve_axis = |abs_flag: bool,
                        abs_list: &[ProtoMsg],
                        rel_list: &[ProtoMsg],
                        base: usize,
                        sentinel: i32,
                        is_end: bool|
     -> Option<Option<i32>> {
        let pick_abs = || -> Option<i32> {
            let m = abs_list.first()?;
            let b = m.u32(1)? as i32;
            let v = if is_end { m.u32(2).map(|x| x as i32).unwrap_or(b) } else { b };
            Some(v)
        };
        let pick_rel = || -> Option<i32> {
            let m = rel_list.first()?;
            let b = m.i32(1)?;
            let v = if is_end { m.i32(2).unwrap_or(b) } else { b };
            (base as i32).checked_add(v)
        };
        let v = if abs_flag {
            pick_abs()?
        } else if rel_list.is_empty() {
            let a = pick_abs()?;
            if a == sentinel {
                return Some(None);
            }
            a
        } else {
            pick_rel()?
        };
        if v == sentinel {
            Some(None)
        } else {
            Some(Some(v))
        }
    };

    let r0 = resolve_axis(r0_abs, &abs_rows, &rel_rows, cell_row, FULL_ROW_SENTINEL, false)?;
    let r1 = resolve_axis(r1_abs, &abs_rows, &rel_rows, cell_row, FULL_ROW_SENTINEL, true)?;
    let c0 = resolve_axis(c0_abs, &abs_cols, &rel_cols, cell_col, FULL_COL_SENTINEL, false)?;
    let c1 = resolve_axis(c1_abs, &abs_cols, &rel_cols, cell_col, FULL_COL_SENTINEL, true)?;

    match (c0, c1, r0, r1) {
        (Some(c0), Some(c1), Some(r0), Some(r1)) => {
            let a = format_cell_ref(c0, r0, c0_abs, r0_abs)?;
            let b = format_cell_ref(c1, r1, c1_abs, r1_abs)?;
            if c0 == c1 && r0 == r1 && c0_abs == c1_abs && r0_abs == r1_abs {
                Some(a)
            } else {
                Some(format!("{a}:{b}"))
            }
        }
        (Some(c0), Some(c1), None, None) => {
            let a = format_col_ref(c0, c0_abs)?;
            let b = format_col_ref(c1, c1_abs)?;
            Some(format!("{a}:{b}"))
        }
        (None, None, Some(r0), Some(r1)) => {
            let a = format_row_ref(r0, r0_abs)?;
            let b = format_row_ref(r1, r1_abs)?;
            Some(format!("{a}:{b}"))
        }
        _ => None,
    }
}

fn format_col_ref(col: i32, abs: bool) -> Option<String> {
    if !(0..MAX_COL).contains(&col) {
        return None;
    }
    let mut n = col as u32 + 1;
    let mut letters = Vec::new();
    while n > 0 {
        let rem = ((n - 1) % 26) as u8;
        letters.push((b'A' + rem) as char);
        n = (n - 1) / 26;
    }
    letters.reverse();
    let name: String = letters.into_iter().collect();
    Some(if abs { format!("${name}") } else { name })
}

fn format_row_ref(row: i32, abs: bool) -> Option<String> {
    if !(0..MAX_ROW).contains(&row) {
        return None;
    }
    let n = row + 1;
    Some(if abs { format!("${n}") } else { n.to_string() })
}

fn format_cell_ref(col: i32, row: i32, col_abs: bool, row_abs: bool) -> Option<String> {
    Some(format!("{}{}", format_col_ref(col, col_abs)?, format_row_ref(row, row_abs)?))
}

fn format_number_literal(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// Секунды от 2001-01-01 (эпоха Core Data / Apple) → `(год, месяц, день)`.
fn apple_secs_to_ymd(secs: f64) -> Option<(i32, u32, u32)> {
    let days_2001 = (secs / 86_400.0).floor() as i64;
    // 2001-01-01 = 11323 дней от 1970-01-01.
    let z = days_2001.checked_add(11_323 + 719_468)?;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    Some((i32::try_from(y).ok()?, m as u32, d as u32))
}

fn function_name(idx: u32) -> Option<&'static str> {
    match idx {
        1 => Some("ABS"),
        2 => Some("ACCRINT"),
        3 => Some("ACCRINTM"),
        4 => Some("ACOS"),
        5 => Some("ACOSH"),
        6 => Some("ADDRESS"),
        7 => Some("AND"),
        8 => Some("AREAS"),
        9 => Some("ASIN"),
        10 => Some("ASINH"),
        11 => Some("ATAN"),
        12 => Some("ATAN2"),
        13 => Some("ATANH"),
        14 => Some("AVEDEV"),
        15 => Some("AVERAGE"),
        16 => Some("AVERAGEA"),
        17 => Some("CEILING"),
        18 => Some("CHAR"),
        19 => Some("CHOOSE"),
        20 => Some("CLEAN"),
        21 => Some("CODE"),
        22 => Some("COLUMN"),
        23 => Some("COLUMNS"),
        24 => Some("COMBIN"),
        25 => Some("CONCATENATE"),
        26 => Some("CONFIDENCE"),
        27 => Some("CORREL"),
        28 => Some("COS"),
        29 => Some("COSH"),
        30 => Some("COUNT"),
        31 => Some("COUNTA"),
        32 => Some("COUNTBLANK"),
        33 => Some("COUNTIF"),
        34 => Some("COUPDAYBS"),
        35 => Some("COUPDAYS"),
        36 => Some("COUPDAYSNC"),
        37 => Some("COUPNUM"),
        38 => Some("COVAR"),
        39 => Some("DATE"),
        40 => Some("DATEDIF"),
        41 => Some("DAY"),
        42 => Some("DB"),
        43 => Some("DDB"),
        44 => Some("DEGREES"),
        45 => Some("DISC"),
        46 => Some("DOLLAR"),
        47 => Some("EDATE"),
        48 => Some("EVEN"),
        49 => Some("EXACT"),
        50 => Some("EXP"),
        51 => Some("FACT"),
        52 => Some("FALSE"),
        53 => Some("FIND"),
        54 => Some("FIXED"),
        55 => Some("FLOOR"),
        56 => Some("FORECAST"),
        57 => Some("FV"),
        58 => Some("GCD"),
        59 => Some("HLOOKUP"),
        60 => Some("HOUR"),
        61 => Some("HYPERLINK"),
        62 => Some("IF"),
        63 => Some("INDEX"),
        64 => Some("INDIRECT"),
        65 => Some("INT"),
        66 => Some("INTERCEPT"),
        67 => Some("IPMT"),
        68 => Some("IRR"),
        69 => Some("ISBLANK"),
        70 => Some("ISERROR"),
        71 => Some("ISEVEN"),
        72 => Some("ISODD"),
        73 => Some("ISPMT"),
        74 => Some("LARGE"),
        75 => Some("LCM"),
        76 => Some("LEFT"),
        77 => Some("LEN"),
        78 => Some("LN"),
        79 => Some("LOG"),
        80 => Some("LOG10"),
        81 => Some("LOOKUP"),
        82 => Some("LOWER"),
        83 => Some("MATCH"),
        84 => Some("MAX"),
        85 => Some("MAXA"),
        86 => Some("MEDIAN"),
        87 => Some("MID"),
        88 => Some("MIN"),
        89 => Some("MINA"),
        90 => Some("MINUTE"),
        91 => Some("MIRR"),
        92 => Some("MOD"),
        93 => Some("MODE"),
        94 => Some("MONTH"),
        95 => Some("MROUND"),
        96 => Some("NOT"),
        97 => Some("NOW"),
        98 => Some("NPER"),
        99 => Some("NPV"),
        100 => Some("ODD"),
        101 => Some("OFFSET"),
        102 => Some("OR"),
        103 => Some("PERCENTILE"),
        104 => Some("PI"),
        105 => Some("PMT"),
        106 => Some("POISSON"),
        107 => Some("POWER"),
        108 => Some("PPMT"),
        109 => Some("PRICE"),
        110 => Some("PRICEDISC"),
        111 => Some("PRICEMAT"),
        112 => Some("PROB"),
        113 => Some("PRODUCT"),
        114 => Some("PROPER"),
        115 => Some("PV"),
        116 => Some("QUOTIENT"),
        117 => Some("RADIANS"),
        118 => Some("RAND"),
        119 => Some("RANDBETWEEN"),
        120 => Some("RANK"),
        121 => Some("RATE"),
        122 => Some("REPLACE"),
        123 => Some("REPT"),
        124 => Some("RIGHT"),
        125 => Some("ROMAN"),
        126 => Some("ROUND"),
        127 => Some("ROUNDDOWN"),
        128 => Some("ROUNDUP"),
        129 => Some("ROW"),
        130 => Some("ROWS"),
        131 => Some("SEARCH"),
        132 => Some("SECOND"),
        133 => Some("SIGN"),
        134 => Some("SIN"),
        135 => Some("SINH"),
        136 => Some("SLN"),
        137 => Some("SLOPE"),
        138 => Some("SMALL"),
        139 => Some("SQRT"),
        140 => Some("STDEV"),
        141 => Some("STDEVA"),
        142 => Some("STDEVP"),
        143 => Some("STDEVPA"),
        144 => Some("SUBSTITUTE"),
        145 => Some("SUMIF"),
        146 => Some("SUMPRODUCT"),
        147 => Some("SUMSQ"),
        148 => Some("SYD"),
        149 => Some("T"),
        150 => Some("TAN"),
        151 => Some("TANH"),
        152 => Some("TIME"),
        153 => Some("TIMEVALUE"),
        154 => Some("TODAY"),
        155 => Some("TRIM"),
        156 => Some("TRUE"),
        157 => Some("TRUNC"),
        158 => Some("UPPER"),
        159 => Some("VALUE"),
        160 => Some("VAR"),
        161 => Some("VARA"),
        162 => Some("VARP"),
        163 => Some("VARPA"),
        164 => Some("VDB"),
        165 => Some("VLOOKUP"),
        166 => Some("WEEKDAY"),
        167 => Some("YEAR"),
        168 => Some("SUM"),
        185 => Some("EFFECT"),
        186 => Some("NOMINAL"),
        187 => Some("NORMDIST"),
        188 => Some("NORMSDIST"),
        189 => Some("NORMINV"),
        190 => Some("NORMSINV"),
        191 => Some("YIELD"),
        192 => Some("YIELDDISC"),
        193 => Some("YIELDMAT"),
        194 => Some("BONDDURATION"),
        195 => Some("BONDMDURATION"),
        196 => Some("ERF"),
        197 => Some("ERFC"),
        198 => Some("STANDARDIZE"),
        199 => Some("INTRATE"),
        200 => Some("RECEIVED"),
        201 => Some("CUMIPMT"),
        202 => Some("CUMPRINC"),
        203 => Some("EOMONTH"),
        204 => Some("WORKDAY"),
        205 => Some("MONTHNAME"),
        206 => Some("WEEKNUM"),
        207 => Some("DUR2HOURS"),
        208 => Some("DUR2MINUTES"),
        209 => Some("DUR2SECONDS"),
        210 => Some("DUR2DAYS"),
        211 => Some("DUR2WEEKS"),
        212 => Some("DURATION"),
        213 => Some("EXPONDIST"),
        214 => Some("YEARFRAC"),
        215 => Some("ZTEST"),
        216 => Some("SUMX2MY2"),
        217 => Some("SUMX2PY2"),
        218 => Some("SUMXMY2"),
        219 => Some("SQRTPI"),
        220 => Some("TRANSPOSE"),
        221 => Some("DEVSQ"),
        222 => Some("FREQUENCY"),
        223 => Some("DELTA"),
        224 => Some("FACTDOUBLE"),
        225 => Some("GESTEP"),
        226 => Some("PERCENTRANK"),
        227 => Some("GAMMALN"),
        228 => Some("DATEVALUE"),
        229 => Some("GAMMADIST"),
        230 => Some("GAMMAINV"),
        231 => Some("SUMIFS"),
        232 => Some("AVERAGEIFS"),
        233 => Some("COUNTIFS"),
        234 => Some("AVERAGEIF"),
        235 => Some("IFERROR"),
        236 => Some("DAYNAME"),
        237 => Some("BESSELJ"),
        238 => Some("BESSELY"),
        239 => Some("LOGNORMDIST"),
        240 => Some("LOGINV"),
        241 => Some("TDIST"),
        242 => Some("BINOMDIST"),
        243 => Some("NEGBINOMDIST"),
        244 => Some("FDIST"),
        245 => Some("PERMUT"),
        246 => Some("CHIDIST"),
        247 => Some("CHITEST"),
        248 => Some("TTEST"),
        249 => Some("QUARTILE"),
        250 => Some("MULTINOMIAL"),
        251 => Some("CRITBINOM"),
        252 => Some("BASETONUM"),
        253 => Some("NUMTOBASE"),
        254 => Some("TINV"),
        255 => Some("CONVERT"),
        256 => Some("CHIINV"),
        257 => Some("FINV"),
        258 => Some("BETADIST"),
        259 => Some("BETAINV"),
        260 => Some("NETWORKDAYS"),
        261 => Some("DAYS360"),
        262 => Some("HARMEAN"),
        263 => Some("GEOMEAN"),
        264 => Some("DEC2HEX"),
        265 => Some("DEC2BIN"),
        266 => Some("DEC2OCT"),
        267 => Some("BIN2HEX"),
        268 => Some("BIN2DEC"),
        269 => Some("BIN2OCT"),
        270 => Some("OCT2BIN"),
        271 => Some("OCT2DEC"),
        272 => Some("OCT2HEX"),
        273 => Some("HEX2BIN"),
        274 => Some("HEX2DEC"),
        275 => Some("HEX2OCT"),
        276 => Some("LINEST"),
        277 => Some("DUR2MILLISECONDS"),
        278 => Some("STRIPDURATION"),
        280 => Some("INTERSECT.RANGES"),
        285 => Some("UNION.RANGES"),
        286 => Some("SERIESSUM"),
        287 => Some("POLYNOMIAL"),
        288 => Some("WEIBULL"),
        289 => Some("CONFIDENCE.T"),
        290 => Some("COVARIANCE.S"),
        291 => Some("MODE.MULT"),
        292 => Some("PERCENTILE.EXC"),
        293 => Some("PERCENTRANK.EXC"),
        294 => Some("QUARTILE.EXC"),
        295 => Some("RANK.AVG"),
        296 => Some("FIND.CASEINSENSITIVE"),
        297 => Some("PLAINTEXT"),
        298 => Some("STOCK"),
        299 => Some("STOCKH"),
        300 => Some("CURRENCY"),
        301 => Some("CURRENCYH"),
        302 => Some("CURRENCYCONVERT"),
        303 => Some("CURRENCYCODE"),
        304 => Some("ISNUMBER"),
        305 => Some("ISTEXT"),
        306 => Some("ISDATE"),
        309 => Some("MAXIFS"),
        310 => Some("MINIFS"),
        311 => Some("XIRR"),
        312 => Some("XNPV"),
        313 => Some("IFS"),
        314 => Some("XLOOKUP"),
        315 => Some("XMATCH"),
        316 => Some("SUBTOTAL"),
        317 => Some("COUNTMATCHES"),
        318 => Some("TEXTBEFORE"),
        319 => Some("TEXTBETWEEN"),
        320 => Some("TEXTAFTER"),
        321 => Some("REGEX"),
        322 => Some("REFERENCE.NAME"),
        323 => Some("FORMULATEXT"),
        324 => Some("REGEX.EXTRACT"),
        325 => Some("GETPIVOTDATA"),
        328 => Some("TEXTJOIN"),
        329 => Some("CONCAT"),
        330 => Some("BITAND"),
        331 => Some("BITOR"),
        332 => Some("BITXOR"),
        333 => Some("BITLSHIFT"),
        334 => Some("BITRSHIFT"),
        335 => Some("ISOWEEKNUM"),
        336 => Some("SWITCH"),
        338 => Some("SEQUENCE"),
        341 => Some("ARRAYTOTEXT"),
        342 => Some("FILTER"),
        343 => Some("SORT"),
        344 => Some("SORTBY"),
        345 => Some("UNIQUE"),
        346 => Some("RANDARRAY"),
        347 => Some("TEXTSPLIT"),
        348 => Some("TOCOL"),
        349 => Some("TOROW"),
        350 => Some("TAKE"),
        351 => Some("DROP"),
        352 => Some("EXPAND"),
        353 => Some("CHOOSEROWS"),
        354 => Some("CHOOSECOLS"),
        355 => Some("HSTACK"),
        356 => Some("VSTACK"),
        357 => Some("WRAPCOLS"),
        358 => Some("WRAPROWS"),
        359 => Some("MDETERM"),
        360 => Some("MINVERSE"),
        361 => Some("MMULT"),
        362 => Some("MUNIT"),
        363 => Some("LET"),
        364 => Some("LAMBDA"),
        365 => Some("MAKEARRAY"),
        366 => Some("MAP"),
        367 => Some("REDUCE"),
        368 => Some("SCAN"),
        369 => Some("BYROW"),
        370 => Some("BYCOL"),
        371 => Some("ISOMITTED"),
        372 => Some("LAMBDA.APPLY"),
        373 => Some("ISNUMBERORDATE"),
        374 => Some("ACOT"),
        375 => Some("ACOTH"),
        376 => Some("COT"),
        377 => Some("COTH"),
        378 => Some("CSC"),
        379 => Some("CSCH"),
        380 => Some("SEC"),
        381 => Some("SECH"),
        382 => Some("XOR"),
        383 => Some("COMBINA"),
        384 => Some("GAMMA"),
        386 => Some("FISHER"),
        387 => Some("FISHERINV"),
        388 => Some("PERMUTATIONA"),
        389 => Some("DAYS"),
        390 => Some("PEARSON"),
        391 => Some("RSQ"),
        _ => None,
    }
}
