//! Notable-monster names for the companion map. Generated from the server catalog; see tools/gen_nmcat.py.

include!("nmcat_data.rs");

/// The catalog name for a server entity id, if that mob is in the NM list.
pub fn name(id: u32) -> Option<&'static str> {
    let i = NMS.binary_search_by_key(&id, |n| n.id).ok()?;
    Some(NMS[i].name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amarok_is_looked_up_by_entity_id() {
        assert_eq!(name(17670567), Some("Amarok"));
        assert_eq!(name(1), None);
    }

    #[test]
    fn the_table_is_sorted_and_ids_are_unique() {
        let ids: Vec<u32> = NMS.iter().map(|n| n.id).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(ids, sorted);
        assert!(ids.len() > 1000);
    }
}
