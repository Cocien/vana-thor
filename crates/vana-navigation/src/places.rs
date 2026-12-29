//! Rank installed names for search and conservatively repair place names in spoken chat.
use strsim::levenshtein;

#[derive(Default)]
pub struct Places(Vec<Place>);
struct Place {
    id: u16,
    name: String,
    key: String,
    words: usize,
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

// Recognisers sometimes supply an entire real-world address. Bind variants to a name,
// never to a hard-coded zone number on a server which may have a different area table.
fn spoken(key: &str) -> String {
    match key {
        "easthartford" | "easthartfordconnecticut" | "eastsarutabaruta" | "eastsarutabarooota" => {
            "eastsarutabaruta".into()
        }
        "westronfar" | "westronfare" => "westronfaure".into(),
        _ => {
            for (heard, actual) in
                [("winders", "windurst"), ("winters", "windurst"), ("windhurst", "windurst"), ("windurst", "windurst")]
            {
                if let Some(end) = key.strip_prefix(heard)
                    && matches!(end, "wood" | "woods" | "walls" | "water" | "waters" | "port")
                {
                    return format!(
                        "{actual}{}",
                        match end {
                            "wood" => "woods",
                            "water" => "waters",
                            s => s,
                        }
                    );
                }
            }
            if matches!(key, "tarungicanyon" | "tarongicanyon" | "tahrongicanyon" | "tarangicanyon") {
                return "tahrongicanyon".into();
            }
            key.into()
        }
    }
}

impl Places {
    pub fn add(&mut self, id: u16, name: &str) {
        let key = compact(name);
        if !key.is_empty() && key.len() <= 80 {
            self.0.push(Place { id, name: name.to_owned(), key, words: name.split_whitespace().count() });
        }
    }

    pub fn ranked(&self, query: &str, here: u16, near: &[u16]) -> Vec<u16> {
        let raw = compact(&query.chars().take(80).collect::<String>());
        if raw.is_empty() {
            return vec![];
        }
        let q = spoken(&raw);
        let number = q.parse::<u16>().ok();
        let mut out = Vec::new();
        for p in &self.0 {
            let name = &p.key;
            let score = if Some(p.id) == number || *name == raw {
                0
            } else if *name == q {
                1
            } else if name.starts_with(&q) {
                5
            } else if name.contains(&q) {
                10
            } else {
                let limit = (q.len() / 3).clamp(1, 6);
                if q.len() < 4 || name.len().abs_diff(q.len()) > limit {
                    continue;
                }
                let edit = levenshtein(name, &q);
                if edit > limit {
                    continue;
                }
                15 + edit
            };
            let proximity = if p.id == here {
                0
            } else if near.contains(&p.id) {
                1
            } else {
                2
            };
            out.push((score, proximity, &p.name, p.id));
        }
        out.sort_unstable();
        out.into_iter().map(|v| v.3).collect()
    }

    /// Only unambiguous, multi-word names are rewritten. Retain casing and punctuation
    /// around a match, and refuse to merge spans over a sentence boundary.
    pub fn correct(&self, text: &str) -> String {
        let words: Vec<_> = text.split_whitespace().collect();
        if words.len() < 2 || words.len() > 80 {
            return text.to_owned();
        }
        let mut out = Vec::new();
        let mut i = 0;
        while i < words.len() {
            let mut chosen = None;
            for n in (2..=(words.len() - i).min(5)).rev() {
                let slice = &words[i..i + n];
                if slice[..n - 1].iter().any(|s| s.ends_with(['.', '!', '?'])) {
                    continue;
                }
                let raw = compact(&slice.concat());
                if raw.len() < 7 || raw.len() > 64 {
                    continue;
                }
                let query = spoken(&raw);
                let mut best = usize::MAX;
                let mut found = None;
                for p in &self.0 {
                    if p.words < 2 {
                        continue;
                    }
                    let d = if p.key == raw {
                        0
                    } else if p.key == query {
                        1
                    } else {
                        if raw != query
                            || raw.len() < 10
                            || n != p.words
                            || p.key.len().abs_diff(raw.len()) > 1
                            || raw.as_bytes().get(..3) != p.key.as_bytes().get(..3)
                        {
                            continue;
                        }
                        if levenshtein(&p.key, &raw) != 1 {
                            continue;
                        }
                        2
                    };
                    if d < best {
                        best = d;
                        found = Some(&p.name)
                    } else if d == best {
                        found = None
                    }
                }
                if let Some(name) = found {
                    let last = words[i + n - 1];
                    let prefix =
                        &words[i][..words[i].len() - words[i].trim_start_matches(|c: char| !c.is_alphanumeric()).len()];
                    let suffix = &last[last.trim_end_matches(|c: char| !c.is_alphanumeric()).len()..];
                    chosen = Some((n, format!("{prefix}{name}{suffix}")));
                    break;
                }
            }
            let (used, value) = chosen.unwrap_or_else(|| (1, words[i].to_string()));
            out.push(value);
            i += used;
        }
        out.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spoken_destinations_and_channel_drafts() {
        let mut names = Places::default();
        for (id, s) in [
            (115, "West Sarutabaruta"),
            (116, "East Sarutabaruta"),
            (241, "Windurst Woods"),
            (239, "Windurst Waters"),
            (100, "West Ronfaure"),
            (230, "Southern San d'Oria"),
            (12, "Hall of the Gods"),
        ] {
            names.add(id, s)
        }
        for (query, want) in [
            ("Winders Woods", 241),
            ("East Hartford, Connecticut", 116),
            ("winders waters", 239),
            ("win durst wood", 241),
            ("east saru", 116),
            ("west ron far", 100),
            ("Southern San Doria", 230),
            ("241", 241),
        ] {
            assert_eq!(names.ranked(query, 116, &[241]).first(), Some(&want), "{query}");
        }
        assert_eq!(names.ranked("wind", 116, &[241]).first(), Some(&241));
        assert!(names.ranked("qzzx123nomatch", 116, &[]).is_empty());
        for (input, out) in [
            ("Meet me in Winders Woods!", "Meet me in Windurst Woods!"),
            ("East Hartford, Connecticut to Winders Woods.", "East Sarutabaruta to Windurst Woods."),
            ("I saw a wave in the woods", "I saw a wave in the woods"),
            ("we went east to the party", "we went east to the party"),
            ("let's go to the hall", "let's go to the hall"),
            ("from Southern San Doria", "from Southern San d'Oria"),
            ("Winders Woods and Winders Waters", "Windurst Woods and Windurst Waters"),
        ] {
            assert_eq!(names.correct(input), out, "{input}");
        }
    }
}
