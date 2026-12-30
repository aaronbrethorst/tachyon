//! Addresses of Central America, the Caribbean and Greenland. The English-speaking islands write the number before the
//! street, the Spanish-speaking countries behind it, and both number houses with a letter and streets with a number.

use crate::asia::{clean, has_digit, is_label, is_lettered, is_number, is_postcode, number, Role};
use std::borrow::Cow;

/// Whether a query for the shard of the United States is read by the rules of Puerto Rico: "PR", "Puerto Rico" or one of
/// the island's ZIP codes stands in it.
pub fn is_puerto_rico(q: &str) -> bool {
    let has = |w: &str| q.split(|c: char| !c.is_alphanumeric()).any(|t| t.eq_ignore_ascii_case(w));
    let zip = |t: &str| t.len() == 5 && matches!(&t[..3], "006" | "007" | "009") && t.bytes().all(|b| b.is_ascii_digit());
    if q.split(|c: char| !c.is_ascii_alphanumeric()).any(zip) {
        return true;
    }
    // ("Calle 19 51": two numbers behind a Spanish street are the street's and the house's)
    let mut t = q.split([' ', ',']).filter(|t| !t.is_empty());
    if t.next().is_some_and(|k| is_spanish_kind(&clean(k).to_lowercase()))
        && t.next().is_some_and(is_number)
        && t.next().is_some_and(is_number)
    {
        return true;
    }
    (has("pr") && q.contains(',')) || (has("puerto") && has("rico"))
}

/// A street's name as people type it, when a shard is built.
pub fn tidy_street(cc: &str, name: &mut String) {
    if matches!(cc, "cr" | "cu" | "do" | "gt" | "hn" | "ni" | "pa" | "sv") {
        plain_ordinals(name);
    }
    if cc == "cu" {
        name_street(name);
    }
}

pub const ORDINALS: [char; 2] = ['ª', 'º'];

/// `7ª Calle` is typed `7a calle`.
pub fn plain_ordinals(name: &mut String) {
    if name.contains(ORDINALS) {
        *name = name.replace('ª', "a").replace('º', "o");
    }
}

/// The map calls many streets of Cuba `57` or `B` and others `Calle 57`; people say and write `Calle`.
fn name_street(name: &mut String) {
    let digits = name.bytes().take_while(u8::is_ascii_digit).count();
    let letters = &name[digits..];
    if (1..=3).contains(&name.len()) && letters.len() <= 1 && letters.bytes().all(|b| b.is_ascii_uppercase()) {
        name.insert_str(0, "Calle ");
    }
}

/// Whether a query for the shard of the Netherlands is read by the rules of Aruba, Bonaire, Curaçao and Sint Maarten: no
/// Dutch postcode, a Caribbean island/capital or Papiamento street prefix, and a lettered house number (`Kaya Butuela F10`),
/// which the Netherlands do not have.
pub fn is_dutch_caribbean(q: &str) -> bool {
    let street = q.split(',').next().unwrap_or(q);
    let mut before = false;
    let lettered = |t: &str| t.starts_with(|c: char| c.is_ascii_alphabetic()) && is_lettered(t) && clean(t).len() <= 6;
    let kaya = |t: &str| ["kaya", "caya", "kaminda", "caminda"].iter().any(|k| t.eq_ignore_ascii_case(k));
    let island = q.split(|c: char| !c.is_alphanumeric()).any(|t| {
        matches!(
            t.to_lowercase().as_str(),
            "curacao"
                | "curaçao"
                | "aruba"
                | "bonaire"
                | "maarten"
                | "saba"
                | "eustatius"
                | "willemstad"
                | "oranjestad"
                | "kralendijk"
                | "philipsburg"
                | "antillen"
        )
    });
    let first = street.split_whitespace().next().unwrap_or("");
    let found = (island || kaya(first))
        && street.split_whitespace().any(|t| {
            let hit = before && lettered(t);
            before |= t.chars().any(char::is_alphabetic);
            hit
        });
    let tokens: Vec<&str> = q.split([' ', ',']).filter(|t| !t.is_empty()).collect();
    found && !tokens.iter().enumerate().any(|(i, t)| crate::text::nl_postcode(t, tokens.get(i + 1).copied()).is_some())
}

/// Short forms that only the place in the address makes clear: `C. 2` is `Calle 2`, `5a Av. Nte.` is `5a Avenida Norte`.
pub fn write_out(q: &str) -> Cow<'_, str> {
    if q.contains(ORDINALS) {
        return Cow::Owned(write_out(&q.replace('ª', "a").replace('º', "o")).into_owned());
    }
    let bare = |t: &str| clean(t).to_lowercase();
    let mut out: Option<String> = None;
    let mut at = 0;
    // (all words of this part so far have a digit, as in "6a C. 3-27" and "119 C. 2")
    let mut first = true;
    let mut kind = false;
    let mut from = 0;
    for piece in q.split_inclusive([' ', ',']) {
        let t = piece.trim_end_matches([' ', ',']);
        let start = from;
        from += piece.len();
        if t.is_empty() {
            continue;
        }
        let w = bare(t);
        let next = q[from..].trim_start();
        let more = !piece.ends_with(',') && !next.is_empty() && !next.starts_with(',');
        let full = match w.as_str() {
            "c" if first && more && (t.ends_with('.') || next.chars().take_while(|c| c.is_alphabetic()).count() > 1) => "Calle",
            "av" | "ave" | "avda" if first && more => "Avenida",
            "carr" if first && more => "Carretera",
            "cjon" | "cjón" if first && more => "Callejón",
            "nte" if kind => "Norte",
            "ote" if kind => "Oriente",
            "pte" if kind => "Poniente",
            _ => "",
        };
        kind |= !full.is_empty() || is_spanish_kind(&w);
        if !full.is_empty() {
            let o = out.get_or_insert_with(|| String::with_capacity(q.len() + 16));
            o.push_str(&q[at..start]);
            o.push_str(full);
            at = start + t.len();
        }
        first = first && has_digit(t);
        if piece.ends_with(',') {
            first = false;
        }
    }
    match out {
        Some(mut o) => {
            o.push_str(&q[at..]);
            Cow::Owned(o)
        }
        None => Cow::Borrowed(q),
    }
}

fn is_spanish_kind(w: &str) -> bool {
    matches!(
        w,
        "calle"
            | "avenida"
            | "av"
            | "ave"
            | "callejon"
            | "callejón"
            | "pasaje"
            | "pje"
            | "diagonal"
            | "bulevar"
            | "boulevard"
            | "transversal"
            | "ruta"
            | "vía"
            | "via"
    )
}

/// The island of a postcode that no other country writes: `KY1-1601`, `BB15028`, `VG1110`, `MSR1110`, `AI-2640`.
pub fn country_of_postcode(t: &str) -> Option<&'static str> {
    island_postcode(t, None)?;
    ["ky", "bb", "vg", "vc", "ms", "ai", "lc"].into_iter().find(|cc| t.get(..2).is_some_and(|h| h.eq_ignore_ascii_case(cc)))
}

/// Whether a normalised number (`build::norm_num`) is one of the Caribbean island postcodes produced by
/// `island_postcode` (`ky11601`, `bb18075`, `vg1110`, `vc0100`, `msr1110`, `ai2640`, `lc01601`, `tkca1zz`,
/// or Bermuda's `sn02`/`hm17` in a Bermuda shard) so search scores it as a postcode rather than a house number.
pub fn is_norm_island_postcode(q: &str, cc: &str) -> bool {
    if !q.is_ascii() || q.len() < 4 {
        return false;
    }
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    if q == "tkca1zz" {
        return true;
    }
    let (head, tail) = q.split_at(2);
    match head {
        "ky" | "bb" | "lc" => digits(tail, 5),
        "vg" | "vc" | "ai" => digits(tail, 4),
        "ms" => tail.strip_prefix('r').is_some_and(|d| digits(d, 4)),
        "cr" | "dd" | "dv" | "fl" | "ge" | "hm" | "hs" | "ma" | "pg" | "sb" | "sn" | "wk" => {
            (cc == "bm" || cc.is_empty() || cc == "world") && digits(tail, 2)
        }
        _ => false,
    }
}

/// The postcodes of the islands: `KY1-1601`, `BB15028`, `LC01 601`, `HM 17`, `VG1110`, `VC0100`, `MSR1110`, `AI-2640`,
/// `TKCA 1ZZ`. Gives the number of tokens.
fn island_postcode(t: &str, next: Option<&str>) -> Option<usize> {
    let t = clean(t);
    if !t.is_ascii() || t.len() < 2 {
        return None;
    }
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    let next = next.map(clean).filter(|n| n.is_ascii());
    let up = t.to_ascii_uppercase();
    let (head, tail) = up.split_at(2);
    let one = match head {
        "KY" => tail.len() == 6 && digits(&tail[..1], 1) && tail.as_bytes()[1] == b'-' && digits(&tail[2..], 4),
        "BB" => digits(tail, 5),
        "VG" | "VC" => digits(tail, 4),
        "MS" => tail.strip_prefix('R').is_some_and(|d| digits(d, 4)),
        "AI" => digits(tail.trim_start_matches('-'), 4),
        "LC" => digits(tail, 5),
        _ => false,
    };
    if one {
        return Some(1);
    }
    let two = match head {
        "LC" => digits(tail, 2) && next.is_some_and(|n| digits(n, 3)),
        "TK" => tail == "CA" && next.is_some_and(|n| n.eq_ignore_ascii_case("1zz")),
        "CR" | "DD" | "DV" | "FL" | "GE" | "HM" | "HS" | "MA" | "PG" | "SB" | "SN" | "WK" => {
            tail.is_empty() && next.is_some_and(|n| digits(n, 2))
        }
        _ => false,
    };
    two.then_some(2)
}

/// The roles of the tokens of an address, segment by segment (`segs` are the parts between commas).
/// `last` : the house number stands behind the street, also when a number stands before it (`6a Calle 3-27`).
pub fn roles(segs: &[Vec<&str>], last: bool) -> Vec<Vec<Role>> {
    let mut out: Vec<Vec<Role>> = segs.iter().map(|s| vec![Role::Any; s.len()]).collect();
    // the postcodes are set aside first: "SN 02" and "KY1-1601" look like house numbers
    let mut rest: Vec<Vec<&str>> = Vec::with_capacity(segs.len());
    let mut origin: Vec<Vec<usize>> = Vec::with_capacity(segs.len());
    for (si, s) in segs.iter().enumerate() {
        let (mut r, mut o, mut i) = (Vec::new(), Vec::new(), 0);
        // Panama, El Salvador and Greenland have postcodes of four digits: "Industrivej 2D, 3900 Nuuk", and behind a house
        // number "calle oscurana 87 san salvador 1103"
        let four = |t: &str| t.len() == 4 && t.bytes().all(|b| b.is_ascii_digit());
        let named = |i: usize| s.get(i).is_some_and(|t| is_spanish_kind(&clean(t).to_lowercase()));
        let numbers = (0..s.len().saturating_sub(1))
            .any(|i| (is_number(s[i]) || is_lettered(s[i])) && !(i == 1 && named(0)) && !(i == 0 && named(1)));
        while i < s.len() {
            let postcode = (si > 0 && i == 0 && s.len() > 1) || (i > 0 && i + 1 == s.len() && (si > 0 || numbers));
            if postcode && four(s[i]) {
                out[si][i] = number(s[i]);
                i += 1;
                continue;
            }
            // (the first token of an address is no postcode)
            match island_postcode(s[i], s.get(i + 1).copied()).filter(|_| !last && si + i > 0) {
                Some(n) => {
                    out[si][i] = Role::Number(crate::build::norm_num(&s[i..i + n].concat()), 0);
                    out[si][i + 1..i + n].fill(Role::Skip);
                    i += n;
                }
                None => {
                    r.push(s[i]);
                    o.push(i);
                    i += 1;
                }
            }
        }
        rest.push(r);
        origin.push(o);
    }
    let found = street_last(&rest, last).unwrap_or_else(|| crate::asia::roles(&rest));
    for ((o, r), out) in origin.iter().zip(found).zip(&mut out) {
        for (&i, role) in o.iter().zip(r) {
            out[i] = role;
        }
    }
    // ("7 1/2 Retirement Road" is one number)
    if let Some([whole, half, _, ..]) = segs.first().map(Vec::as_slice) {
        if is_number(whole) && matches!(*half, "1/2" | "1/4" | "3/4" | "½") {
            // (the count is of the normalised number's digits, which has no "#")
            let whole = clean(whole);
            let digits = whole.bytes().take_while(u8::is_ascii_digit).count();
            out[0][0] = Role::Number(crate::build::norm_num(&format!("{whole}{half}")), digits);
            out[0][1] = Role::Skip;
        }
    }
    out
}

/// "<street> <number>": `6a Calle 3-27`, `Calle 17 #1001`, `Kirkegårdsvej B-1341`, `Calle 4ta Norte Casa #57`, with the
/// town behind it when no comma stands between them.
fn street_last(segs: &[Vec<&str>], last: bool) -> Option<Vec<Vec<Role>>> {
    let s = segs.first()?;
    let kind = |i: usize| s.get(i).is_some_and(|t| is_spanish_kind(&clean(t).to_lowercase()));
    let word = |t: &str| clean(t).chars().any(char::is_alphabetic);
    let marked = |i: usize| s[i].starts_with('#') || s[i - 1] == "#" || is_label(s[i - 1]);
    let house = |i: usize| {
        let (t, before) = (s[i], clean(s[i - 1]).to_lowercase());
        let highway =
            matches!(before.as_str(), "carretera" | "ruta" | "km" | "kilometro" | "kilómetro" | "zona" | "highway" | "route" | "road");
        (is_number(t) || is_lettered(t)) && (t.starts_with('#') || !is_postcode(t)) && !highway && s[..i].iter().any(|t| word(t))
    };
    let end = s.len().checked_sub(1).filter(|&e| e > 0)?;
    // ("119 Calle 2" is number 119 where the number stands first)
    let starts = (is_number(s[0]) || is_lettered(s[0])) && !is_postcode(s[0]) && !(last && kind(1));
    // ("Calle 5" and "Calle 5a" are streets: the number is their name)
    let name = |i: usize| i == 1 && kind(0) && !marked(1);
    // ("#17 A" and "5-65 A" are 17A and 5-65A, "km 9.5" is what the map has as the number)
    let joined = end.checked_sub(1).filter(|&n| n > 0 && last).filter(|&n| {
        let letter = clean(s[end]).len() == 1 && s[end].bytes().all(|b| b.is_ascii_alphabetic());
        let km = s[n].eq_ignore_ascii_case("km") && is_number(s[end]);
        km || (letter && house(n) && !name(n) && is_number(s[n]))
    });
    if let Some(n) = joined {
        let mut out: Vec<Vec<Role>> = segs.iter().map(|s| vec![Role::Any; s.len()]).collect();
        for i in (0..n).filter(|&i| has_digit(s[i])) {
            out[0][i] = Role::Text;
        }
        out[0][n] = number(&format!("{}{}", clean(s[n]), clean(s[end])));
        out[0][end] = Role::Skip;
        return Some(out);
    }
    // ("Calle Pipil 13 Poligono K1" is a house in a block of El Salvador)
    let block = |i: usize| {
        let word = matches!(clean(s.get(i)?).to_lowercase().as_str(), "poligono" | "polígono");
        (word && has_digit(s.get(i + 1)?)).then_some(i + 1)
    };
    let in_block = (1..end).find_map(|n| (last && house(n) && !name(n) && is_number(s[n])).then(|| block(n + 1))?.map(|e| (n, e)));
    if let Some((n, e)) = in_block {
        let mut out: Vec<Vec<Role>> = segs.iter().map(|s| vec![Role::Any; s.len()]).collect();
        for i in (0..n).filter(|&i| has_digit(s[i])) {
            out[0][i] = Role::Text;
        }
        out[0][n] = number(&s[n..=e].concat());
        out[0][n + 1..=e].fill(Role::Skip);
        return Some(out);
    }
    // ("#472 apartamento 8" is number 472)
    let flat = |t: &str| {
        let t = clean(t).to_lowercase();
        matches!(t.as_str(), "ap" | "apt" | "apto" | "apartamento" | "piso" | "altos" | "bajos" | "int" | "interior")
    };
    let hash = (1..end).find(|&i| s[i].starts_with('#') && house(i) && flat(s[i + 1]));
    if let Some(n) = hash {
        let mut out: Vec<Vec<Role>> = segs.iter().map(|s| vec![Role::Any; s.len()]).collect();
        for i in (0..n).filter(|&i| has_digit(s[i])) {
            out[0][i] = Role::Text;
        }
        out[0][n] = number(clean(s[n]));
        out[0][n + 1] = Role::Skip;
        if n + 2 <= end && (has_digit(s[n + 2]) || clean(s[n + 2]).len() == 1) {
            out[0][n + 2] = Role::Skip;
        }
        return Some(out);
    }
    let at_end = house(end) && !name(end) && (marked(end) || (!starts && (last || is_lettered(s[end]))));
    // ("calle 22 la habana" has no house number)
    if name(1) && has_digit(s[1]) && !segs.iter().flatten().enumerate().any(|(i, t)| i != 1 && has_digit(t)) {
        let mut out: Vec<Vec<Role>> = segs.iter().map(|s| vec![Role::Any; s.len()]).collect();
        out[0][1] = Role::Text;
        return Some(out);
    }
    let found = if at_end {
        end
    } else {
        let crossing = |t: &str| clean(t).split_once('-').is_some_and(|(a, b)| is_number(a) && is_number(b));
        let behind_kind = |i: usize| (i == 2 && ((kind(0) && has_digit(s[1])) || (kind(1) && has_digit(s[0])))) && is_number(s[i]);
        let middle = |f: &dyn Fn(usize) -> bool| (1..end).find(|&i| house(i) && !name(i) && f(i));
        middle(&|i| i > 1 && marked(i))
            .or_else(|| middle(&|i| last && crossing(s[i])))
            .or_else(|| middle(&|i| last && behind_kind(i)))
            .or_else(|| middle(&|i| !starts && is_lettered(s[i]) && (s[i].contains('-') || !last || kind(0))))
            // ("7a avenida norte 30 antigua guatemala")
            .or_else(|| (1..end).rev().find(|&i| last && house(i) && !name(i) && is_number(s[i])))?
    };
    let mut out: Vec<Vec<Role>> = segs.iter().map(|s| vec![Role::Any; s.len()]).collect();
    // ("0051" is number 51, not a postcode)
    let t = clean(s[found]);
    let plain = t.trim_start_matches('0');
    out[0][found] = number(if plain.starts_with(|c: char| c.is_ascii_digit()) { plain } else { t });
    for i in 0..found {
        if i + 1 == found && marked(found) && !s[found].starts_with('#') {
            out[0][i] = Role::Skip;
        } else if has_digit(s[i]) {
            out[0][i] = Role::Text;
        }
    }
    // ("calle 65 #4802 a san jose")
    if let Some(l) = s.get(found + 1).filter(|l| s[found].starts_with('#') && l.len() == 1 && l.as_bytes()[0].is_ascii_alphabetic()) {
        out[0][found] = number(&format!("{}{}", clean(s[found]), l));
        out[0][found + 1] = Role::Skip;
    }
    if s[found].starts_with('#') && is_label(s[found - 1]) {
        out[0][found - 1] = Role::Skip;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{parse_for, PostcodeMode};

    #[test]
    fn numbers_of_the_caribbean_and_central_america() {
        // (query, number, a word that stays in the name)
        for (q, number, word) in [
            ("6a Calle 3-27, 01001 Ciudad de Guatemala", "3-27", "6a"),
            ("6a c. 3-27 ciudad de guatemala 01001", "3-27", "6a"),
            ("4a avenida 8-15 mixco 01901", "8-15", "4a"),
            ("Calle 17 #1001, 10303 El Vedado", "1001", "17"),
            ("Calle 17 # 1001, 10303 El Vedado", "1001", "17"),
            ("calle 74 #4111 ciudad de san jose de las lajas 32700", "4111", "74"),
            ("Calle 4ta Norte Casa #57, Penonomé", "57", "4ta"),
            ("Calle 19 0051, San José", "51", "19"),
            ("Carlos de la Torre #17 A, 50404 Santa Clara", "17a", "Torre"),
            ("10a Avenida 5-65 A, 01064 Villa Nueva", "5-65a", "10a"),
            ("Carretera Panamericana km 38, 1401 Cojutepeque", "km38", "Panamericana"),
            ("avenida 65 #4802 a ciudad de san jose de las lajas 32700", "4802a", "65"),
            ("Oscar Primelles #472 apartamento 8, 70100 Camaguey", "472", "Primelles"),
            ("calle 11 #60 altos holguin 80100", "60", "11"),
            ("Avenida Urracá 2 M49, San Miguelito", "m49", "2"),
            ("calle pipil 13 poligono k1 antiguo cuscatlan 1502", "13poligonok1", "pipil"),
            ("calle siena a134 san miguelito", "a134", "miguelito"),
            ("calle oscurana 87 san salvador 1103", "87", "oscurana"),
            ("7a avenida norte 30 antigua guatemala 10101", "30", "7a"),
            ("avenida 21 c norte 3 bethania 0818", "3", "21"),
            ("Calle 1 199, 0924 San Martín de Porres", "199", "1"),
            ("50a Calle S.E. P1, 14154 Managua", "p1", "50a"),
            ("Calle La Sierra 5C, 3970 Antiguo Cuscatlán", "5c", "Sierra"),
        ] {
            let p = parse_for(q, PostcodeMode::Central);
            assert_eq!(p.nums[0].0, crate::build::norm_num(number), "{q}");
            assert!(p.text.split_whitespace().any(|w| w == word), "{q}: {}", p.text);
        }
        for (q, number, word) in [
            ("EB-22 Calle Tilo, Bayamón, PR 00950", "eb-22", "Tilo"),
            ("119 C. 2, Bayamón, PR 00956", "119", "2"),
            ("Kirkegårdsvej B-1341, 3920 Qaqortoq", "b-1341", "Kirkegårdsvej"),
            ("kaya tronchi e4 curacao", "e4", "tronchi"),
            ("Industrivej 2D, 3900 Nuuk", "2d", "Nuuk"),
            ("quikoq 24 qasigiannguit 3951", "24", "quikoq"),
            ("kirkegardsvej b-1341 qaqortoq 3920", "b-1341", "qaqortoq"),
        ] {
            let p = parse_for(q, PostcodeMode::Caribbean);
            assert_eq!(p.nums[0].0, crate::build::norm_num(number), "{q}");
            assert!(p.text.split_whitespace().any(|w| w == word), "{q}: {}", p.text);
        }
        // a number that belongs to the name
        assert!(parse_for("Calle 5, Managua", PostcodeMode::Central).nums.len() <= 1);
    }

    #[test]
    fn postcodes_of_the_islands() {
        for (q, number, postcode) in [
            ("6 Garden Path, Southampton, SN 02", "6", "SN02"),
            ("389 Old Robin Road, Northern Lights, KY1-1601", "389", "KY1-1601"),
            ("179 Ocean Drive, Wellhouse, BB18075", "179", "BB18075"),
            ("21 June Street, Gros Islet, LC01 601", "21", "LC01601"),
            ("3 French Pool Access, Providenciales, TKCA 1ZZ", "3", "TKCA1ZZ"),
        ] {
            let p = parse_for(q, PostcodeMode::Caribbean);
            let nums: Vec<&str> = p.nums.iter().map(|n| n.0.as_str()).collect();
            assert_eq!(nums, [number, &crate::build::norm_num(postcode)], "{q}");
        }
    }

    /// The search splits a number after its leading digits, so they must be there.
    #[test]
    fn leading_digits_of_any_query() {
        let parts = [
            "#", "##7", "7", "1/2", "½", "¼", "#7½", "Calle", "C.", "km", "Casa", "A", "ñ", "B-13", "5ª", "०७", "７", "-", "KY1-1601",
            "LC01",
        ];
        for mode in [PostcodeMode::Caribbean, PostcodeMode::Central, PostcodeMode::Fr] {
            for n in 0..parts.len().pow(3) {
                let t = [parts[n % 20], parts[n / 20 % 20], parts[n / 400]];
                for q in [format!("{} {} {} Road, 7 Kingston", t[0], t[1], t[2]), format!("{} {}, {}", t[0], t[1], t[2])] {
                    for (num, digits) in parse_for(&q, mode).nums {
                        assert!(num.get(..digits).is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit())), "{q}: {num} {digits}");
                    }
                }
            }
        }
    }

    #[test]
    fn half_numbers_of_jamaica() {
        for q in ["7 1/2 Retirement Road, Kingston", "7 1/2 retirement road kingston", "#7 1/2 Retirement Road, Kingston"] {
            let p = parse_for(q, PostcodeMode::Caribbean);
            assert_eq!(p.nums.iter().map(|n| n.0.as_str()).collect::<Vec<_>>(), [crate::build::norm_num("7 1/2")], "{q}");
        }
    }

    #[test]
    fn a_second_house_beside_a_french_number() {
        let nums = |q: &str| parse_for(q, PostcodeMode::Fr).nums;
        assert_eq!(nums("2 bis Avenue des Balcons, 97200 Fort-de-France")[0].0, "2bis");
        assert_eq!(nums("106 Ter Chemin Notre Dame de la Paix, 97418 Le Tampon")[0].0, "106ter");
        assert_eq!(nums("2 Avenue des Balcons")[0].0, "2");
    }

    #[test]
    fn short_forms_of_spanish_streets() {
        assert_eq!(write_out("6a C. 3-27, Guatemala"), "6a Calle 3-27, Guatemala");
        assert_eq!(write_out("83a Av. Nte. 217, San Salvador"), "83a Avenida Norte 217, San Salvador");
        assert_eq!(write_out("202 C. Rosario, San Juan, PR"), "202 Calle Rosario, San Juan, PR");
        assert_eq!(write_out("C 38, Santa Clara"), "C 38, Santa Clara");
        assert_eq!(write_out("10 Lake Ave, Belize City"), "10 Lake Ave, Belize City");
    }

    #[test]
    fn aruba_and_curacao_are_told_from_the_netherlands() {
        assert!(is_dutch_caribbean("Kaya Butuela F10, Curaçao"));
        assert!(is_dutch_caribbean("kaya butuela f10 curacao"));
        assert!(is_dutch_caribbean("Blue Bay BB35, Willemstad"));
        assert!(!is_dutch_caribbean("Damrak 1, 1012 LG Amsterdam"));
        assert!(!is_dutch_caribbean("Paviljoen B12, 1012 LG Amsterdam"));
        assert!(!is_dutch_caribbean("Paviljoen B12, Amsterdam"));
        assert!(!is_dutch_caribbean("Rijksweg A2, Utrecht"));
        assert!(!is_dutch_caribbean("Wernetstraat 18, Oranjestad"));
        assert_eq!(crate::text::canon("kalverstr", crate::text::NL), "kalverstraat");
    }

    #[test]
    fn normalised_island_postcodes_are_recognised() {
        for (q, cc) in [
            ("ky11601", "ky"),
            ("bb18075", "bb"),
            ("vg1110", "vg"),
            ("vc0100", "vc"),
            ("msr1110", "ms"),
            ("ai2640", "ai"),
            ("lc01601", "lc"),
            ("tkca1zz", "tc"),
            ("sn02", "bm"),
            ("hm17", "bm"),
        ] {
            assert!(is_norm_island_postcode(q, cc), "{q} ({cc})");
        }
        assert!(!is_norm_island_postcode("sn02", "nl"));
        assert!(!is_norm_island_postcode("eb22", "us"));
        assert!(!is_norm_island_postcode("b1341", "gl"));
    }

    #[test]
    fn streets_of_cuba_without_a_name() {
        for (name, want) in
            [("57", "Calle 57"), ("B", "Calle B"), ("12A", "Calle 12A"), ("Martí", "Martí"), ("1ra", "1ra"), ("Calle 5", "Calle 5")]
        {
            let mut n = name.to_string();
            name_street(&mut n);
            assert_eq!(n, want);
        }
    }

    #[test]
    fn postcodes_name_the_island() {
        assert_eq!(country_of_postcode("KY1-9006"), Some("ky"));
        assert_eq!(country_of_postcode("BB15028"), Some("bb"));
        assert_eq!(country_of_postcode("BB1"), None);
        assert_eq!(country_of_postcode("MS39201"), None);
        assert_eq!(country_of_postcode("HM"), None);
    }

    #[test]
    fn ordinals_as_typed() {
        assert_eq!(write_out("5ª Av. Sur 12, Izalco"), "5a Avenida Sur 12, Izalco");
        let mut name = "5ª Avenida Sur".to_string();
        plain_ordinals(&mut name);
        assert_eq!(name, "5a Avenida Sur");
    }

    #[test]
    fn puerto_rico_is_told_from_the_rest_of_the_united_states() {
        assert!(is_puerto_rico("119 Calle 2, Bayamón, PR 00956"));
        assert!(is_puerto_rico("119 calle 2 bayamon 00956"));
        assert!(is_puerto_rico("Calle 19 51, San José"));
        assert!(!is_puerto_rico("123 Calle Real, Goleta, CA 93117"));
        assert!(!is_puerto_rico("1600 Pennsylvania Ave NW, Washington, DC 20500"));
    }
}
