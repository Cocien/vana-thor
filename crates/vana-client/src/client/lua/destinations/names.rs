//! Names in zone DATs give us a zone to visit, never an exact location.
#[derive(Default)]
pub struct Directory(Vec<(String, u16, String)>);

fn compact(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The optional reference pack disambiguates the same name in different zones.
pub fn lookup(label: &str) -> String {
    let name = label
        .rsplit_once(" (")
        .filter(|(_, n)| n.strip_suffix(')').is_some_and(|v| v.parse::<u16>().is_ok()))
        .map_or(label, |(name, _)| name);
    compact(name)
}

/// Some English journal files pad unused slots with numbered internal labels.
pub fn reserved(title: &str) -> bool {
    if matches!(title, "カンパニエミッション" | "Campaign Operation" | "JNQuest" | "（仮）" | "none" | "???")
    {
        return true;
    }
    let base = title.trim_end_matches(|c: char| c.is_ascii_digit());
    base != title
        && matches!(
            base,
            "FRクエスト"
                | "ASミッション"
                | "ATクエスト"
                | "ZLシナリオ"
                | "BSミッション"
                | "WSミッション"
                | "WGクエスト"
                | "OTクエスト"
                | "SDクエスト"
                | "ATシナリオ"
                | "BSクエスト"
                | "Windurst Quest #"
                | "FR Quest "
        )
}

impl Directory {
    pub fn build<S: AsRef<str>>(entries: impl IntoIterator<Item = (u16, S)>) -> Self {
        let mut rows = Vec::new();
        for (zone, name) in entries {
            let name = name.as_ref().trim();
            if name.starts_with("NPC[")
                || name.contains(char::REPLACEMENT_CHARACTER)
                || name.chars().any(char::is_control)
            {
                continue;
            }
            let key = compact(name);
            if !key.is_empty() {
                rows.push((key, zone, name.to_string()));
            }
        }
        rows.sort_unstable();
        rows.dedup_by(|a, b| a.1 == b.1 && a.0 == b.0);
        Self(rows)
    }

    #[cfg(test)]
    pub fn find(&self, query: &str) -> Vec<(u16, &str)> {
        self.find_in(query, None)
    }

    pub fn find_in(&self, query: &str, zone: Option<u16>) -> Vec<(u16, &str)> {
        let q = compact(query);
        let matches = |z: u16| zone.is_none_or(|id| id == z);
        if q.is_empty() {
            if zone.is_none() {
                return vec![];
            }
            return self.0.iter().filter(|(_, z, _)| matches(*z)).map(|(_, z, n)| (*z, n.as_str())).collect();
        }
        let first = self.0.partition_point(|(k, _, _)| k < &q);
        let end = self.0.partition_point(|(k, _, _)| k <= &q);
        let mut rows: Vec<_> =
            self.0[first..end].iter().filter(|(_, z, _)| matches(*z)).map(|(_, z, n)| (*z, n.as_str())).collect();
        if q.chars().count() >= 3 && rows.len() < 40 {
            let prefix = self.0[end..].iter().take_while(|(k, _, _)| k.starts_with(&q));
            let other = self.0.iter().filter(|(k, _, _)| !k.starts_with(&q) && k.contains(&q));
            rows.extend(
                prefix
                    .chain(other)
                    .filter(|(_, z, _)| matches(*z))
                    .take(40 - rows.len())
                    .map(|(_, z, n)| (*z, n.as_str())),
            );
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_precedes_the_global_name_limit() {
        let names = Directory::build((1..=80).map(|z| (z, "Merchant")).chain([(80, "Trader")]));
        assert_eq!(names.find_in("mer", Some(80)), vec![(80, "Merchant")]);
        assert_eq!(names.find_in("", Some(80)).len(), 2);
        assert!(names.find_in("", None).is_empty());
    }

    #[test]
    fn skip_only_known_padding_and_allow_short_exact_names() {
        for tag in
            ["FRクエスト107", "カンパニエミッション", "Windurst Quest #22", "JNQuest", "（仮）", "Campaign Operation"]
        {
            assert!(reserved(tag), "{tag}");
        }
        for name in ["Odyssey", "限界への挑戦", "A Quest for Heroes", "Smokescreen I (W)"] {
            assert!(!reserved(name), "{name}");
        }
        let names = Directory::build([(1, "Mi"), (2, "Milo")]);
        assert_eq!(names.find("mi"), vec![(1, "Mi")]);
        let names = Directory::build((1..=60).map(|n| (n, "Merchant")));
        assert_eq!(names.find("Merchant").len(), 60);
    }

    #[test]
    fn installed_names_resolve_to_distinct_zones_without_guessing_a_position() {
        let names = Directory::build([
            (241, "Nanaa Mihgo"),
            (241, "Nanaa Mihgo"),
            (239, "Nanaa Mihgo"),
            (240, "BOAT"),
            (240, "Hakkuru-Rinkuru"),
            (240, ""),
            (240, "NPC[1]"),
        ]);
        assert_eq!(names.find("nanaa mihgo"), vec![(239, "Nanaa Mihgo"), (241, "Nanaa Mihgo")]);
        assert_eq!(names.find("Hakkuru rinkuru"), vec![(240, "Hakkuru-Rinkuru")]);
        assert!(names.find("npc").is_empty());
        assert!(names.find("mi").is_empty());
        assert_eq!(lookup("Nanaa Mihgo (241)"), "nanaamihgo");
        assert_eq!(lookup("Home Point #3"), "homepoint3");
    }
}
