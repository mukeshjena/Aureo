//! The functions formulas call: sums and counts, rounding, choices, looking up, words and dates.

use std::collections::BTreeMap;

use super::super::style::{Style, TO_1970};
use super::super::Place;
use super::rule::Rule;
use super::{Found, Val};
use crate::pilot::{civil_from_days, days_from_civil};

/// The one value of an argument that is not a range.
fn single(args: &[Found], n: usize) -> Option<&Val> {
    args.get(n).filter(|a| a.len() == 1).map(|a| &a[0].1)
}

fn number(args: &[Found], n: usize) -> Option<f64> {
    single(args, n)?.num()
}

/// A number that may be left out.
fn number_or(args: &[Found], n: usize, usual: f64) -> Option<f64> {
    match args.get(n) {
        Some(_) => number(args, n),
        None => Some(usual),
    }
}

fn numbers(args: &[Found]) -> Vec<f64> {
    let all = args.iter().flatten();
    all.filter_map(|(_, v)| match v {
        Val::Num(n) => Some(*n),
        _ => None,
    })
    .collect()
}

/// `None` for what is not known here.
pub fn call(name: &str, args: &[Found]) -> Option<Val> {
    // Newer functions are written with a mark in front.
    let name = name.trim_start_matches("_XLFN.");
    let name = name.trim_start_matches("_XLWS.");
    let all = numbers(args);
    if let Some(got) = over_all(name, args, &all) {
        return Some(Val::Num(got));
    }
    choice(name, args)
        .or_else(|| look_up(name, args))
        .or_else(|| words(name, args))
        .or_else(|| arithmetic(name, args).map(Val::Num))
        .or_else(|| with_rules(name, args).map(Val::Num))
}

/// One number out of many.
fn over_all(name: &str, args: &[Found], all: &[f64]) -> Option<f64> {
    let sum: f64 = all.iter().sum();
    let count = all.len() as f64;
    // The largest and the smallest must not hide a fault among the others.
    let best = |of: fn(f64, f64) -> f64| match sum.is_finite() {
        true => all.iter().copied().reduce(of).unwrap_or_default(),
        false => sum,
    };
    let sorted = |all: &[f64]| {
        let mut all = all.to_vec();
        all.sort_by(f64::total_cmp);
        all
    };
    Some(match name {
        "SUM" => sum,
        "AVERAGE" if all.is_empty() => f64::INFINITY,
        "AVERAGE" => sum / count,
        "MIN" => best(f64::min),
        "MAX" => best(f64::max),
        "COUNT" => count,
        "COUNTA" => {
            let filled = args.iter().flatten().filter(|v| v.1 != Val::Empty);
            filled.count() as f64
        }
        "PRODUCT" => all.iter().product(),
        "MEDIAN" if !all.is_empty() => {
            let (all, half) = (sorted(all), all.len() / 2);
            match all.len() % 2 {
                0 => f64::midpoint(all[half - 1], all[half]),
                _ => all[half],
            }
        }
        "SUBTOTAL" => {
            let of = match number(args, 0)? as u32 % 100 {
                1 => "AVERAGE",
                2 => "COUNT",
                3 => "COUNTA",
                4 => "MAX",
                5 => "MIN",
                6 => "PRODUCT",
                9 => "SUM",
                _ => return None,
            };
            let rest = args.get(1..)?;
            return over_all(of, rest, &numbers(rest));
        }
        "SUMPRODUCT" => {
            let (first, others) = args.split_first()?;
            let others: Vec<BTreeMap<Place, &Val>> = others.iter().map(by_place).collect();
            let of = |v: Option<&&Val>| match v {
                Some(Val::Num(n)) => *n,
                _ => 0.0,
            };
            let rows = first.iter().map(|(at, v)| {
                let more = others.iter().map(|o| of(o.get(at)));
                of(Some(&v)) * more.product::<f64>()
            });
            rows.sum()
        }
        "LARGE" | "SMALL" => {
            let all = sorted(&numbers(args.get(..1)?));
            let nth = (number(args, 1)? as usize).checked_sub(1)?;
            let at = match name {
                "SMALL" => nth,
                _ => all.len().checked_sub(nth + 1)?,
            };
            *all.get(at)?
        }
        "RANK" | "RANK.EQ" => {
            let (own, up) = (number(args, 0)?, number_or(args, 2, 0.0)? != 0.0);
            let all = numbers(args.get(1..2)?);
            let ahead = all
                .iter()
                .filter(|n| if up { **n < own } else { **n > own });
            ahead.count() as f64 + 1.0
        }
        _ => return None,
    })
}

fn by_place(range: &Found) -> BTreeMap<Place, &Val> {
    range.iter().map(|(at, v)| (*at, v)).collect()
}

/// Choices between values.
fn choice(name: &str, args: &[Found]) -> Option<Val> {
    let flag = |yes: bool| Some(Val::Num(f64::from(u8::from(yes))));
    let truths = || args.iter().flatten().map(|(_, v)| Some(v.num()? != 0.0));
    let or_else = |fails: fn(f64) -> bool| {
        let first = single(args, 0)?;
        match first {
            Val::Num(n) if fails(*n) => single(args, 1).cloned(),
            _ => Some(first.clone()),
        }
    };
    match name {
        "IF" => match (number(args, 0)? != 0.0, args.len()) {
            (true, 2 | 3) => single(args, 1).cloned(),
            (false, 3) => single(args, 2).cloned(),
            _ => None,
        },
        "IFS" => {
            for (n, _) in args.iter().enumerate().step_by(2) {
                if number(args, n)? != 0.0 {
                    return single(args, n + 1).cloned();
                }
            }
            None
        }
        "IFERROR" => or_else(|n| !n.is_finite()),
        "IFNA" => or_else(f64::is_nan),
        "AND" => flag(truths().collect::<Option<Vec<_>>>()?.iter().all(|t| *t)),
        "OR" => flag(truths().collect::<Option<Vec<_>>>()?.iter().any(|t| *t)),
        "NOT" => flag(number(args, 0)? == 0.0),
        "ISBLANK" => flag(*single(args, 0)? == Val::Empty),
        _ => None,
    }
}

fn same(a: &Val, b: &Val) -> bool {
    match (a, b) {
        (Val::Text(a), Val::Text(b)) => a.to_lowercase() == b.to_lowercase(),
        (Val::Num(a), Val::Num(b)) => a == b,
        _ => false,
    }
}

/// Finds something in one range and gives what stands at that place in another.
fn look_up(name: &str, args: &[Found]) -> Option<Val> {
    const NOWHERE: Val = Val::Num(f64::NAN);
    let at = |range: &Found, place: Place| {
        let hit = range.iter().find(|(p, _)| *p == place);
        hit.map_or(Val::Empty, |(_, v)| v.clone())
    };
    // Where it stands; without `exact` the last one that is not larger, as in sorted steps.
    let find = |range: &Found, exact: bool, inside: &dyn Fn(Place) -> bool| {
        let wanted = single(args, 0)?;
        let mut cells = range.iter().filter(|(p, _)| inside(*p));
        if exact {
            return cells.find(|(_, v)| same(v, wanted)).map(|(p, _)| *p);
        }
        let below = cells.filter(|(_, v)| match (v, wanted) {
            (Val::Num(a), Val::Num(b)) => a <= b,
            (Val::Text(a), Val::Text(b)) => a.to_lowercase() <= b.to_lowercase(),
            _ => false,
        });
        below.last().map(|(p, _)| *p)
    };
    Some(match name {
        "VLOOKUP" => {
            let (table, col) = (args.get(1)?, (number(args, 2)? as usize).checked_sub(1)?);
            let exact = number_or(args, 3, 1.0)? == 0.0;
            find(table, exact, &|p| p.1 == 0).map_or(NOWHERE, |p| at(table, (p.0, col)))
        }
        "HLOOKUP" => {
            let (table, row) = (args.get(1)?, (number(args, 2)? as usize).checked_sub(1)?);
            let exact = number_or(args, 3, 1.0)? == 0.0;
            find(table, exact, &|p| p.0 == 0).map_or(NOWHERE, |p| at(table, (row, p.1)))
        }
        // Only the usual way: the same value, searched from the top.
        "XLOOKUP" if args.len() <= 4 => match find(args.get(1)?, true, &|_| true) {
            Some(place) => at(args.get(2)?, place),
            None => args
                .get(3)
                .map_or(Some(NOWHERE), |_| single(args, 3).cloned())?,
        },
        "MATCH" => {
            let exact = match number_or(args, 2, 1.0)? as i32 {
                0 => true,
                1 => false,
                _ => return None,
            };
            let place = find(args.get(1)?, exact, &|_| true);
            place.map_or(NOWHERE, |p| Val::Num((p.0 + p.1 + 1) as f64))
        }
        "INDEX" => {
            let range = args.first()?;
            let first = number(args, 1)?;
            if first.is_nan() {
                return Some(NOWHERE);
            }
            let first = (first as usize).checked_sub(1)?;
            // One number counts along a single row or column.
            let flat = range.iter().all(|(p, _)| p.0 == 0) && range.iter().any(|(p, _)| p.1 > 0);
            match args.get(2) {
                Some(_) => at(range, (first, (number(args, 2)? as usize).checked_sub(1)?)),
                None if flat => at(range, (0, first)),
                None => at(range, (first, 0)),
            }
        }
        _ => return None,
    })
}

fn words(name: &str, args: &[Found]) -> Option<Val> {
    let text = || Some(single(args, 0)?.text());
    let part = |n: f64| Some(number_or(args, 1, n)?.max(0.0) as usize);
    Some(Val::Text(match name {
        "CONCAT" | "CONCATENATE" => args.iter().flatten().map(|(_, v)| v.text()).collect(),
        "UPPER" => text()?.to_uppercase(),
        "LOWER" => text()?.to_lowercase(),
        "TRIM" => text()?.split_whitespace().collect::<Vec<_>>().join(" "),
        "LEFT" => text()?.chars().take(part(1.0)?).collect(),
        "RIGHT" => {
            let (text, keep) = (text()?, part(1.0)?);
            let skip = text.chars().count().saturating_sub(keep);
            text.chars().skip(skip).collect()
        }
        "MID" => {
            let (from, long) = (part(1.0)?.checked_sub(1)?, number(args, 2)?.max(0.0));
            text()?.chars().skip(from).take(long as usize).collect()
        }
        "LEN" => return Some(Val::Num(text()?.chars().count() as f64)),
        "TEXT" => Style::text(&single(args, 1)?.text(), number(args, 0)?)?,
        _ => return None,
    }))
}

fn arithmetic(name: &str, args: &[Found]) -> Option<f64> {
    let first = || number(args, 0);
    let day = || {
        let days = first()?;
        (1.0..2_958_466.0)
            .contains(&days)
            .then(|| civil_from_days(days as i64 - TO_1970))
    };
    Some(match name {
        "ABS" => first()?.abs(),
        "INT" => first()?.floor(),
        "SQRT" => first()?.sqrt(),
        "POWER" => first()?.powf(number(args, 1)?),
        "MOD" => {
            let by = number(args, 1)?;
            if by == 0.0 {
                f64::INFINITY
            } else {
                first()? - by * (first()? / by).floor()
            }
        }
        "ROUND" | "ROUNDUP" | "ROUNDDOWN" => {
            let ten = 10f64.powf(number_or(args, 1, 0.0)?);
            // 1.15 * 100 is a hair under 115 for a computer.
            let n = first()? * ten;
            let n = n + n.signum() * n.abs() * 1e-14;
            let whole = match name {
                "ROUND" => n.round(),
                "ROUNDDOWN" => n.trunc(),
                _ if (n.abs() - n.abs().round()).abs() < 1e-9 => n.round(),
                _ => n.signum() * n.abs().ceil(),
            };
            whole / ten
        }
        "YEAR" => day()?.0 as f64,
        "MONTH" => f64::from(day()?.1),
        "DAY" => f64::from(day()?.2),
        "DATE" => {
            let months = first()? as i64 * 12 + number(args, 1)? as i64 - 1;
            let (year, month) = (months.div_euclid(12), months.rem_euclid(12) as u32 + 1);
            let days = days_from_civil(year, month, 1) + number(args, 2)? as i64 - 1;
            (days + TO_1970) as f64
        }
        "DAYS" => first()? - number(args, 1)?,
        _ => return None,
    })
}

/// SUMIF, COUNTIFS and their like: only the cells for which every condition holds.
fn with_rules(name: &str, args: &[Found]) -> Option<f64> {
    // Where the summed cells are, and where the pairs of a range and its condition begin.
    let (summed, pairs) = match (name, args.len()) {
        ("SUMIF" | "AVERAGEIF" | "COUNTIF", 2) => (&args[0], args),
        ("SUMIF" | "AVERAGEIF", 3) => (&args[2], &args[..2]),
        ("SUMIFS" | "AVERAGEIFS" | "MAXIFS" | "MINIFS", 3..) => (&args[0], &args[1..]),
        ("COUNTIFS", 2..) => (&args[0], args),
        _ => return None,
    };
    let counts = name.starts_with("COUNT");
    let mut rules = Vec::new();
    for pair in pairs.chunks(2) {
        let [range, said] = pair else { return None };
        let rule = Rule::of(&said.first()?.1)?;
        if counts && rule.means_empty() {
            return None;
        }
        rules.push((by_place(range), rule));
    }
    let fits = |at: &Place| {
        rules
            .iter()
            .all(|(cells, rule)| rule.fits(cells.get(at).unwrap_or(&&Val::Empty)))
    };
    let kept: Found = summed.iter().filter(|(at, _)| fits(at)).cloned().collect();
    if counts {
        return Some(kept.len() as f64);
    }
    let of = name.trim_end_matches('S').trim_end_matches("IF");
    let kept = [kept];
    over_all(of, &kept, &numbers(&kept))
}
