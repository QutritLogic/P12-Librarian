//! Slots, rearranging plans, names and search: the rules the UI works by,
//! without any drawing.

use p12_core::Location;

pub const USER_BANKS: [&str; 4] = ["U1", "U2", "U3", "U4"];
pub const ALL_BANKS: [&str; 8] = ["U1", "U2", "U3", "U4", "F1", "F2", "F3", "F4"];
pub const PROGRAMS_PER_BANK: usize = 99;
pub const MAX_NAME_LENGTH: usize = 20;

/// Offered in the Tags dialog alongside the user's own tags.
pub const STARTER_TAGS: [&str; 10] = [
    "Pad", "Bass", "Lead", "Keys", "Strings", "Brass", "Pluck", "FX", "Arp", "Split",
];

/// `U1:05` from a bank and program number.
pub fn slot(bank: &str, program: usize) -> String {
    format!("{bank}:{program:02}")
}

/// The 99 slots of a bank, in order.
pub fn bank_slots(bank: &str) -> Vec<String> {
    (1..=PROGRAMS_PER_BANK).map(|n| slot(bank, n)).collect()
}

/// Every User slot, U1:01 to U4:99, in order.
pub fn user_slots() -> Vec<String> {
    USER_BANKS.iter().flat_map(|b| bank_slots(b)).collect()
}

pub fn is_user_slot(location: &str) -> bool {
    location.starts_with('U')
}

/// Pairs of slots: (from, to) for moves, or the two slots of a swap.
pub type Pairs = Vec<(String, String)>;

/// Pairs the slots of the dragged patches with consecutive slots from the drop
/// target, to swap them, or says why it can't be done.
pub fn swap_plan(sources: &[String], target: &str) -> Result<Pairs, String> {
    if sources.len() == 1 && sources[0] == target {
        return Ok(Vec::new()); // dropped back where it was
    }
    let bank = &target[..2];
    let slots = bank_slots(bank);
    let start = slots
        .iter()
        .position(|s| s == target)
        .unwrap_or(slots.len());
    let targets: Vec<&String> = slots.iter().skip(start).take(sources.len()).collect();
    if targets.len() < sources.len() {
        return Err(format!(
            "There aren't {} slots from {target} to the end of {bank}.",
            sources.len()
        ));
    }
    if targets.iter().any(|t| sources.contains(t)) {
        return Err(
            "Those slots overlap the ones being dragged. Drop them on slots outside the selection to swap."
                .into(),
        );
    }
    Ok(sources
        .iter()
        .zip(targets)
        .map(|(s, t)| (s.clone(), t.clone()))
        .collect())
}

/// Moves the patches in User slots `sources` so the first lands on `target` and
/// the rest follow in slot order; the patches in between shift up or down to
/// close the gap. U1 to U4 count as one run of slots. Returns (from, to) pairs
/// for the slots that change, or why it can't be done.
pub fn move_plan(sources: &[String], target: &str) -> Result<Pairs, String> {
    let all = user_slots();
    let moving: Vec<&String> = all.iter().filter(|s| sources.contains(s)).collect();
    let rest: Vec<&String> = all.iter().filter(|s| !sources.contains(s)).collect();
    let at = all.iter().position(|s| s == target).unwrap_or(all.len());
    if at + moving.len() > all.len() {
        return Err(format!(
            "There aren't {} slots from {target} to the end of U4.",
            moving.len()
        ));
    }
    let order: Vec<&String> = rest[..at]
        .iter()
        .chain(&moving)
        .chain(&rest[at..])
        .copied()
        .collect();
    Ok(order
        .iter()
        .zip(&all)
        .filter(|(from, to)| **from != *to)
        .map(|(from, to)| ((*from).clone(), to.clone()))
        .collect())
}

/// The slot `offset` places after `start` in the same bank, or None past program 99.
pub fn offset_slot(start: &str, offset: usize) -> Option<String> {
    let (bank, program) = start.split_once(':')?;
    let n = program.parse::<usize>().ok()? + offset;
    (n <= PROGRAMS_PER_BANK).then(|| slot(bank, n))
}

/// Consecutive User slots from `bank`:`start`, continuing into the next bank;
/// None past U4:99.
pub fn consecutive_user_slots(bank: &str, start: usize, count: usize) -> Option<Vec<String>> {
    let first = USER_BANKS.iter().position(|b| *b == bank)? * PROGRAMS_PER_BANK + start - 1;
    if first + count > USER_BANKS.len() * PROGRAMS_PER_BANK {
        return None;
    }
    Some(
        (first..first + count)
            .map(|n| slot(USER_BANKS[n / PROGRAMS_PER_BANK], n % PROGRAMS_PER_BANK + 1))
            .collect(),
    )
}

/// Why a name can't be stored on a Prophet 12 (manual p.82), or None if it can.
pub fn name_problem(name: &str) -> Option<String> {
    if name.trim().is_empty() {
        return Some("A patch needs a name".into());
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        return Some(format!("Longer than {MAX_NAME_LENGTH} characters"));
    }
    name.chars()
        .find(|&c| !(' '..='}').contains(&c) || "*/:<>?\\|".contains(c))
        .map(|bad| format!("“{bad}” can't be used in a name"))
}

/// The program `by` places after `from`, through all the banks and round again.
pub fn step_program(from: Location, by: isize) -> Location {
    let per_bank = PROGRAMS_PER_BANK as isize;
    let all = per_bank * ALL_BANKS.len() as isize;
    let at = isize::from(from.bank()) * per_bank + isize::from(from.program());
    let at = (at + by).rem_euclid(all);
    // In range, being a remainder of the number of programs.
    Location::new((at / per_bank) as u8, (at % per_bank) as u8).unwrap_or(from)
}

/// Note name as the Prophet 12 shows it: C3 is middle C (MIDI note 60).
pub fn note_name(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!(
        "{}{}",
        NAMES[usize::from(note % 12)],
        i32::from(note / 12) - 2
    )
}

/// What a list can be narrowed to with `is:` words in a search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchFilter {
    Dup,
    Same,
    Differs,
    Missing,
}

/// A search box's text, split into what it asks for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    /// Lowercase words that must all occur in the name or slot.
    pub terms: Vec<String>,
    /// Lowercase tags searched for with `#tag`, without the `#`.
    pub tags: Vec<String>,
    /// The `is:dup`, `is:same`, `is:differs` and `is:missing` words.
    pub filters: Vec<SearchFilter>,
}

impl Query {
    pub fn parse(text: &str) -> Self {
        let mut query = Self::default();
        for word in text.to_lowercase().split_whitespace() {
            if let Some(tag) = word.strip_prefix('#') {
                if !tag.is_empty() {
                    query.tags.push(tag.to_string());
                }
            } else if let Some(filter) = word.strip_prefix("is:") {
                let filter = match filter {
                    "dup" => SearchFilter::Dup,
                    "same" => SearchFilter::Same,
                    "differs" => SearchFilter::Differs,
                    "missing" => SearchFilter::Missing,
                    _ => continue,
                };
                query.filters.push(filter);
            } else {
                query.terms.push(word.to_string());
            }
        }
        query
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty() && self.tags.is_empty() && self.filters.is_empty()
    }

    /// True if every term occurs in the patch name or its slot.
    pub fn matches_text(&self, name: &str, location: &str) -> bool {
        let haystack = format!("{name} {location}").to_lowercase();
        self.terms.iter().all(|t| haystack.contains(t.as_str()))
    }

    /// True if every searched tag starts one of the patch's tags, ignoring case.
    pub fn matches_tags(&self, tags: &[String]) -> bool {
        self.tags.iter().all(|s| {
            tags.iter()
                .any(|t| t.to_lowercase().starts_with(s.as_str()))
        })
    }

    /// True if a tag is one being searched for, to highlight it.
    pub fn highlights_tag(&self, tag: &str) -> bool {
        let tag = tag.to_lowercase();
        self.tags.iter().any(|t| tag.starts_with(t.as_str()))
    }
}

/// Splits `text` into parts, marking those that match any search term.
pub fn highlight_parts(text: &str, terms: &[String]) -> Vec<(String, bool)> {
    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = chars
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let mut marked = vec![false; chars.len()];
    for term in terms {
        let term: Vec<char> = term.chars().collect();
        if term.is_empty() || term.len() > lower.len() {
            continue;
        }
        for i in 0..=lower.len() - term.len() {
            if lower[i..i + term.len()] == term[..] {
                marked[i..i + term.len()].fill(true);
            }
        }
    }
    let mut parts: Vec<(String, bool)> = Vec::new();
    for (c, m) in chars.into_iter().zip(marked) {
        match parts.last_mut() {
            Some((text, match_)) if *match_ == m => text.push(c),
            _ => parts.push((c.to_string(), m)),
        }
    }
    parts
}

/// "U1:05, U2:07" for a few places, or the first few and how many more.
pub fn places(list: &[String]) -> String {
    if list.len() <= 3 {
        list.join(", ")
    } else {
        format!("{} and {} more", list[..3].join(", "), list.len() - 3)
    }
}

/// Slots as a short list, e.g. "U3:14, U4:02" or "5 slots".
pub fn slot_list(locations: &[String]) -> String {
    if locations.len() <= 3 {
        locations.join(", ")
    } else {
        format!("{} slots", locations.len())
    }
}

/// "1 patch", "3 patches": a count with the word in singular or plural.
pub fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Rough time for `slots` slots: each is read, written and read back.
pub fn duration(slots: usize) -> String {
    let seconds = (slots as f64 * 0.25).ceil() as usize;
    if seconds < 5 {
        "a few seconds".into()
    } else if seconds < 90 {
        format!("about {seconds} seconds")
    } else {
        format!("about {} minutes", (seconds as f64 / 60.0).round())
    }
}

/// Automatic backups (restore points) are never overwritten by Save. They are
/// named `before-<what>-YYYYMMDD-HHMMSS.syx`, with `-2`, `-3`… for more in the
/// same second, by the app and by `p12 send`.
pub fn is_restore_point(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let Some(rest) = name
        .strip_prefix("before-")
        .and_then(|n| n.strip_suffix(".syx"))
    else {
        return false;
    };
    let digits = |s: &str, n| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = rest.split('-').collect();
    parts.windows(2).any(|w| digits(w[0], 8) && digits(w[1], 6))
}

/// "U1:05" sorts by bank (User banks first, as in the tabs) and number; "edit 3" after the slots.
pub fn slot_sort_key(location: &str) -> String {
    let b = location.as_bytes();
    if b.len() >= 4
        && (b[0] == b'U' || b[0] == b'F')
        && b[1].is_ascii_digit()
        && b[2] == b':'
        && let Ok(n) = location[3..].parse::<u32>()
    {
        return format!("{}{}{n:03}", if b[0] == b'U' { 0 } else { 1 }, b[1] as char);
    }
    format!("9{location:0>12}")
}

/// Compares names as people read them: ignoring case, and numbers by value.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = a.peek().filter(|c| c.is_ascii_digit()) {
                    na.push(*c);
                    a.next();
                }
                let mut nb = String::new();
                while let Some(c) = b.peek().filter(|c| c.is_ascii_digit()) {
                    nb.push(*c);
                    b.next();
                }
                let (na, nb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let order = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                let order = x.to_lowercase().cmp(y.to_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
                a.next();
                b.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn pairs(list: &[(&str, &str)]) -> Pairs {
        list.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn swaps_with_consecutive_slots() {
        assert_eq!(
            swap_plan(&slots(&["U1:01", "U1:02"]), "U2:10"),
            Ok(pairs(&[("U1:01", "U2:10"), ("U1:02", "U2:11")]))
        );
        assert_eq!(swap_plan(&slots(&["U1:01"]), "U1:01"), Ok(vec![]));
        assert!(swap_plan(&slots(&["U1:01", "U1:02"]), "U1:99").is_err());
        assert!(swap_plan(&slots(&["U1:01", "U1:02"]), "U1:02").is_err());
    }

    #[test]
    fn moves_and_shifts_the_rest() {
        // U1:03 to U1:01: U1:01 and U1:02 shift down one place.
        assert_eq!(
            move_plan(&slots(&["U1:03"]), "U1:01"),
            Ok(pairs(&[
                ("U1:03", "U1:01"),
                ("U1:01", "U1:02"),
                ("U1:02", "U1:03")
            ]))
        );
        assert_eq!(move_plan(&slots(&["U1:03"]), "U1:03"), Ok(vec![]));
        // Across a bank boundary.
        let plan = move_plan(&slots(&["U1:99"]), "U2:01").unwrap();
        assert_eq!(plan, pairs(&[("U2:01", "U1:99"), ("U1:99", "U2:01")]));
        assert!(move_plan(&slots(&["U1:01", "U1:02"]), "U4:99").is_err());
    }

    #[test]
    fn slots_and_offsets() {
        assert_eq!(offset_slot("U1:98", 1).as_deref(), Some("U1:99"));
        assert_eq!(offset_slot("U1:98", 2), None);
        assert_eq!(
            consecutive_user_slots("U1", 98, 3),
            Some(slots(&["U1:98", "U1:99", "U2:01"]))
        );
        assert_eq!(consecutive_user_slots("U4", 99, 2), None);
        assert_eq!(user_slots().len(), 396);
    }

    #[test]
    fn names() {
        assert_eq!(name_problem("Big Dirty Choir"), None);
        assert!(name_problem("a/b").is_some());
        assert!(name_problem("").is_some() && name_problem("  ").is_some());
        assert!(name_problem(&"x".repeat(21)).is_some());
        assert_eq!(note_name(60), "C3");
        assert_eq!(note_name(36), "C1");
    }

    #[test]
    fn queries() {
        let q = Query::parse("Pad #War is:dup is:nope");
        assert_eq!(q.terms, ["pad"]);
        assert_eq!(q.tags, ["war"]);
        assert_eq!(q.filters, [SearchFilter::Dup]);
        assert!(q.matches_text("Big Pad", "U1:01"));
        assert!(q.matches_tags(&["Warm".into()]));
        assert!(!q.matches_tags(&["Cold".into()]));
        assert!(Query::parse("  ").is_empty());
        assert_eq!(
            highlight_parts("Big Dirty Choir", &["dirty".into()]),
            vec![
                ("Big ".into(), false),
                ("Dirty".into(), true),
                (" Choir".into(), false)
            ]
        );
    }

    #[test]
    fn sorting_keys() {
        assert!(slot_sort_key("U1:05") < slot_sort_key("U2:01"));
        assert!(slot_sort_key("U4:99") < slot_sort_key("F1:01"));
        assert!(slot_sort_key("F4:99") < slot_sort_key("edit 1"));
        assert_eq!(natural_cmp("pad 2", "Pad 10"), std::cmp::Ordering::Less);
        assert!(is_restore_point("/x/before-write-20261008-213831.syx"));
        assert!(!is_restore_point("/x/p12-list.syx"));
        assert!(is_restore_point("before-layer-b-20261008-213831-2.syx"));
        assert!(is_restore_point("C:\\x\\before-send-20261008-213831.syx"));
        assert!(!is_restore_point("/x/before-the-gig.syx"));
        assert!(!is_restore_point("/x/before-2026.syx"));
    }

    #[test]
    fn steps_through_the_banks_and_round() {
        let at = |slot: &str| slot.parse::<Location>().unwrap();
        for (from, by, to) in [
            ("U1:01", 1, "U1:02"),
            ("U1:99", 1, "U2:01"),
            ("U2:01", -1, "U1:99"),
            ("F4:99", 1, "U1:01"),
            ("U1:01", -1, "F4:99"),
        ] {
            assert_eq!(step_program(at(from), by), at(to), "{from} {by}");
        }
    }
}
