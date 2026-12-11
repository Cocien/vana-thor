//! Treasure pool rows for the companion tab.
//!
//! Time left is the slot's StartTime on the server clock plus the pool's five minutes
//! (LandSandBoat `treasure_livetime`). Lot and Pass go through the game's own c2s 0x041 / 0x042.

use super::treasure::Slot;

/// Five minutes, in the server clock's milliseconds.
pub const POOL_MS: u32 = 5 * 60 * 1000;

/// Milliseconds left before the pool drops the item. `now` and `start` are the same clock
/// (the map session's ms count, which zone-in sets from the server). A start in the future,
/// or one already five minutes old, has nothing left.
pub fn time_left_ms(start: u32, now: u32) -> u32 {
    let age = now.wrapping_sub(start);
    if age >= POOL_MS { 0 } else { POOL_MS - age }
}

/// `m:ss` from [`time_left_ms`].
pub fn format_left(ms: u32) -> String {
    let secs = ms / 1000;
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// One pool slot the tab can show or act on. Built from [`Slot`].
#[derive(Clone, Debug)]
pub struct PoolSlot {
    pub index: u8,
    pub state: u8,
    pub item: u16,
    pub qty: u32,
    pub start: u32,
    pub acted: u32,
    pub own_lot: i16,
    pub high_lot: u16,
    pub high_name: String,
}

impl PoolSlot {
    pub fn from_slot(index: u8, s: &Slot) -> Self {
        Self {
            index,
            state: s.state,
            item: s.item,
            qty: s.qty,
            start: s.start,
            acted: s.acted,
            own_lot: s.own_lot,
            high_lot: s.high_lot,
            high_name: s.high_name.clone(),
        }
    }
}

/// Still in the pool, and we have not lotted or passed. Matches the treasure window's own tests.
pub fn eligible(s: &PoolSlot) -> bool {
    s.state == 2 && s.item != 0 && !lotted(s) && !passed(s)
}

fn lotted(s: &PoolSlot) -> bool {
    s.own_lot > 0 || (s.own_lot == 0 && s.acted == 2)
}

fn passed(s: &PoolSlot) -> bool {
    s.own_lot == -1 || (s.own_lot == 0 && s.acted == 1)
}

/// Slots Lot all and Pass all may send for: in the pool, not yet answered, oldest StartTime first.
pub fn targets(slots: &[PoolSlot]) -> Vec<u8> {
    let mut rows: Vec<&PoolSlot> = slots.iter().filter(|s| eligible(s)).collect();
    rows.sort_by(|a, b| a.start.cmp(&b.start).then(a.index.cmp(&b.index)));
    rows.into_iter().map(|s| s.index).collect()
}

/// Our lot, or Pass, for the row.
pub fn mine_label(s: &PoolSlot) -> String {
    if passed(s) {
        "Pass".into()
    } else if s.own_lot > 0 {
        format!("You {}", s.own_lot)
    } else if lotted(s) {
        "Lot".into()
    } else {
        "—".into()
    }
}

/// The highest lot on the row.
pub fn high_label(s: &PoolSlot) -> String {
    if s.high_lot > 0 && !s.high_name.is_empty() {
        format!("{} {}", s.high_name, s.high_lot)
    } else if s.high_lot > 0 {
        s.high_lot.to_string()
    } else {
        "No lots".into()
    }
}

/// The list above the Lot / Pass row, and the four buttons. The buttons stay when the pool is empty.
pub fn bar(body: [f32; 4], target: f32, gap: f32) -> ([f32; 4], [[f32; 4]; 4]) {
    let h = target.min((body[3] - gap).max(1.0) * 0.45).max(1.0);
    let y = body[1] + (body[3] - h).max(0.0);
    let list_h = (y - gap - body[1]).max(1.0);
    let list = [body[0], body[1], body[2], list_h];
    let w = ((body[2] - gap * 3.0) / 4.0).max(1.0);
    let mut buttons = [[0.0; 4]; 4];
    for i in 0..4 {
        buttons[i] = [body[0] + (w + gap) * i as f32, y, w, h];
    }
    (list, buttons)
}

pub const LOT_LABELS: [&str; 4] = ["Lot", "Pass", "Lot all", "Pass all"];

/// Rows the tab lists: in the pool, oldest first.
pub fn listed(slots: &[PoolSlot]) -> Vec<PoolSlot> {
    let mut rows: Vec<PoolSlot> = slots.iter().filter(|s| s.state == 2 && s.item != 0).cloned().collect();
    rows.sort_by(|a, b| a.start.cmp(&b.start).then(a.index.cmp(&b.index)));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(index: u8, state: u8, item: u16, start: u32, acted: u32, own: i16) -> PoolSlot {
        PoolSlot { index, state, item, qty: 1, start, acted, own_lot: own, high_lot: 0, high_name: String::new() }
    }

    #[test]
    fn time_left_is_five_minutes_from_the_start() {
        assert_eq!(time_left_ms(1_000, 1_000), POOL_MS);
        assert_eq!(format_left(POOL_MS), "5:00");
        assert_eq!(time_left_ms(1_000, 1_000 + 1_000), POOL_MS - 1_000);
        assert_eq!(format_left(POOL_MS - 1_000), "4:59");
        assert_eq!(time_left_ms(1_000, 1_000 + POOL_MS), 0);
        assert_eq!(format_left(0), "0:00");
        assert_eq!(time_left_ms(1_000, 1_000 + POOL_MS + 50_000), 0);
        // The clock is a wrapping millisecond count.
        assert_eq!(time_left_ms(u32::MAX - 500, 1_000), POOL_MS - 1_501);
    }

    #[test]
    fn lot_all_and_pass_all_skip_answered_and_gone_slots() {
        let slots = vec![
            slot(0, 2, 100, 50, 0, 0),
            slot(1, 2, 101, 10, 2, 0),
            slot(2, 3, 102, 5, 0, 0),
            slot(3, 2, 103, 20, 1, 0),
            slot(4, 2, 0, 1, 0, 0),
            slot(5, 2, 105, 40, 0, -1),
            slot(6, 2, 106, 30, 0, 40),
            slot(7, 2, 107, 15, 0, 0),
        ];
        // 7 (start 15), then 0 (start 50). 5 is passed. 1 and 6 are lotted, 3 passed, 2 gone, 4 empty.
        assert_eq!(targets(&slots), vec![7, 0]);
        assert!(!eligible(&slots[1]));
        assert!(!eligible(&slots[2]));
        assert!(!eligible(&slots[3]));
        assert!(!eligible(&slots[5]));
        assert!(!eligible(&slots[6]));
        assert_eq!(mine_label(&slots[3]), "Pass");
        assert_eq!(mine_label(&slots[6]), "You 40");
        let mut named = slots[0].clone();
        named.high_lot = 80;
        named.high_name = "Alice".into();
        assert_eq!(high_label(&named), "Alice 80");
        assert_eq!(high_label(&slots[0]), "No lots");
    }
}
