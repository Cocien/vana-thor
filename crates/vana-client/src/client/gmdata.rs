//! Zone and monster lists for the GM tab.
//!
//! `tools/gen_gmdata.py` reads a LandSandBoat checkout and writes `gm-data.txt`. That file is server
//! data, so it is not committed. The client reads it from its data folder (and, on Android, from
//! Download) the first time a picker opens. Without it the pickers say so and the id fields stay.

use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    pub id: u16,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mob {
    pub zone: u16,
    pub nm: bool,
    pub lo: u16,
    pub hi: u16,
    pub ids: Vec<u32>,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalog {
    zones: Vec<Zone>,
    mobs: Vec<Mob>,
}

impl Catalog {
    pub fn zones_matching(&self, query: &str) -> Vec<&Zone> {
        self.zones.iter().filter(|z| hit(&z.name, query)).collect()
    }

    pub fn zone_name(&self, id: u16) -> Option<&str> {
        self.zones.iter().find(|z| z.id == id).map(|z| z.name.as_str())
    }

    /// NMs first, then name. Several spawn ids of one name are already one row.
    pub fn mobs_in(&self, zone: u16, query: &str) -> Vec<&Mob> {
        let mut rows: Vec<&Mob> = self.mobs.iter().filter(|m| m.zone == zone && hit(&m.name, query)).collect();
        rows.sort_by(|a, b| {
            b.nm.cmp(&a.nm).then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        rows
    }
}

/// The first id that is not already up, or the first id when every one is (or none can be told apart).
pub fn pick_id(ids: &[u32], up: impl Fn(u32) -> bool) -> Option<u32> {
    if ids.is_empty() {
        return None;
    }
    ids.iter().copied().find(|id| !up(*id)).or_else(|| ids.first().copied())
}

pub fn filter_names(names: &[String], query: &str) -> Vec<String> {
    names.iter().filter(|n| hit(n, query)).cloned().collect()
}

/// `lo-hi` with an ASCII hyphen. The companion font has no en dash, which used to draw as `?`.
pub fn level_span(lo: u16, hi: u16) -> String {
    format!("{lo}-{hi}")
}

fn hit(name: &str, query: &str) -> bool {
    let q = query.trim();
    q.is_empty() || name.to_ascii_lowercase().contains(&q.to_ascii_lowercase())
}

pub fn parse(text: &str) -> Result<Catalog, String> {
    let mut zones = Vec::new();
    let mut mobs = Vec::new();
    let mut saw_version = false;
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let row = n + 1;
        if !saw_version {
            if line != "V1" {
                return Err(format!("line {row}: expected V1"));
            }
            saw_version = true;
            continue;
        }
        let mut cols = line.split('\t');
        match cols.next() {
            Some("Z") => {
                let id = cols.next().ok_or_else(|| format!("line {row}: zone id"))?;
                let name = cols.next().ok_or_else(|| format!("line {row}: zone name"))?;
                if cols.next().is_some() || name.is_empty() {
                    return Err(format!("line {row}: zone"));
                }
                let id: u16 = id.parse().map_err(|_| format!("line {row}: zone id"))?;
                zones.push(Zone { id, name: name.to_string() });
            }
            Some("M") => {
                let zone: u16 = cols
                    .next()
                    .ok_or_else(|| format!("line {row}: mob zone"))?
                    .parse()
                    .map_err(|_| format!("line {row}: mob zone"))?;
                let nm = match cols.next() {
                    Some("1") => true,
                    Some("0") => false,
                    _ => return Err(format!("line {row}: nm flag")),
                };
                let lo: u16 = cols
                    .next()
                    .ok_or_else(|| format!("line {row}: level"))?
                    .parse()
                    .map_err(|_| format!("line {row}: level"))?;
                let hi: u16 = cols
                    .next()
                    .ok_or_else(|| format!("line {row}: level"))?
                    .parse()
                    .map_err(|_| format!("line {row}: level"))?;
                let ids_raw = cols.next().ok_or_else(|| format!("line {row}: ids"))?;
                let name = cols.next().ok_or_else(|| format!("line {row}: name"))?;
                if cols.next().is_some() || name.is_empty() || ids_raw.is_empty() {
                    return Err(format!("line {row}: mob"));
                }
                let mut ids = Vec::new();
                for part in ids_raw.split(',') {
                    let id: u32 = part.parse().map_err(|_| format!("line {row}: id"))?;
                    if id == 0 {
                        return Err(format!("line {row}: id"));
                    }
                    ids.push(id);
                }
                ids.sort_unstable();
                ids.dedup();
                if ids.is_empty() {
                    return Err(format!("line {row}: ids"));
                }
                mobs.push(Mob { zone, nm, lo, hi, ids, name: name.to_string() });
            }
            _ => return Err(format!("line {row}: unknown row")),
        }
    }
    if !saw_version {
        return Err("empty gm-data".into());
    }
    zones.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()).then(a.id.cmp(&b.id)));
    Ok(Catalog { zones, mobs })
}

fn data_paths() -> Vec<PathBuf> {
    #[cfg(target_os = "android")]
    {
        vec![
            crate::config::data_dir().join("gm-data.txt"),
            PathBuf::from("/storage/emulated/0/Download/gm-data.txt"),
            PathBuf::from("/storage/emulated/0/vana-thor/gm-data.txt"),
        ]
    }
    #[cfg(not(target_os = "android"))]
    {
        vec![crate::config::data_dir().join("gm-data.txt")]
    }
}

/// The file from the first place that has one. A missing or unreadable file is remembered until the
/// process starts again: the GM tab then keeps the id fields.
pub fn catalog() -> Option<&'static Catalog> {
    static CACHE: OnceLock<Option<Catalog>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            for path in data_paths() {
                let Ok(text) = std::fs::read_to_string(&path) else { continue };
                if let Ok(cat) = parse(&text) {
                    return Some(cat);
                }
            }
            None
        })
        .as_ref()
}

pub const MISSING: &str = "Pickers need gm-data, see README.";

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
# fixture
V1
Z\t101\tEast Ronfaure
Z\t100\tWest Ronfaure
M\t100\t0\t2\t4\t2,1\tWild Rabbit
M\t100\t1\t3\t5\t9\tJaggedy-Eared Jack
M\t100\t0\t1\t1\t4\tForest Hare
M\t101\t1\t8\t10\t20\tFungus Beetle
";

    #[test]
    fn parse_orders_zones_and_keeps_spawn_ids_sorted() {
        let cat = parse(SAMPLE).unwrap();
        assert_eq!(
            cat.zones_matching("").iter().map(|z| z.name.as_str()).collect::<Vec<_>>(),
            ["East Ronfaure", "West Ronfaure"]
        );
        assert_eq!(cat.zone_name(100), Some("West Ronfaure"));
        assert!(MISSING.contains("gm-data"));
        let rabbit = cat.mobs_in(100, "rabbit");
        assert_eq!(rabbit.len(), 1);
        assert_eq!(rabbit[0].ids, vec![1, 2]);
        assert_eq!(parse("nope").unwrap_err(), "line 1: expected V1");
        assert!(parse("").is_err());
        assert!(parse("V1\nM\t1\t2\t1\t1\t3\tX\n").is_err());
    }

    #[test]
    fn mobs_are_nms_first_then_name_and_the_query_is_case_insensitive() {
        let cat = parse(SAMPLE).unwrap();
        let names: Vec<_> = cat.mobs_in(100, "").iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Jaggedy-Eared Jack", "Forest Hare", "Wild Rabbit"]);
        assert!(cat.mobs_in(100, "")[0].nm);
        assert_eq!(cat.mobs_in(100, "HARE")[0].name, "Forest Hare");
        assert!(cat.mobs_in(100, "beetle").is_empty());
        assert_eq!(cat.zones_matching("ron").len(), 2);
        assert_eq!(cat.zones_matching("east").len(), 1);
        assert_eq!(level_span(37, 41), "37-41");
    }

    #[test]
    fn pick_id_skips_one_that_is_already_up() {
        assert_eq!(pick_id(&[10, 11, 12], |n| n == 10), Some(11));
        assert_eq!(pick_id(&[10, 11], |n| n == 10 || n == 11), Some(10));
        assert_eq!(pick_id(&[], |_| false), None);
        let names = ["Bob".into(), "alice".into(), "Cara".into()];
        assert_eq!(filter_names(&names, "A"), vec!["alice".to_string(), "Cara".to_string()]);
        assert_eq!(filter_names(&names, "").len(), 3);
    }
}
