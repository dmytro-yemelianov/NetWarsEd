//! Throwaway feasibility probe. Exercises exactly the constructs the real
//! kernel will depend on. Deleted in Task 2 once the gate is recorded.
#![no_std]

pub const TABLE_LEN: usize = 1024;
pub const TABLE: [i32; TABLE_LEN] = [7; TABLE_LEN];

pub struct Slot {
    pub alive: bool,
    pub generation: u16,
    pub value: i32,
}

pub struct Store {
    pub slots: [Slot; 4],
}

/// Guarded saturating add that stays entirely in i32.
pub fn sat_add(a: i32, b: i32) -> i32 {
    if b > 0 && a > i32::MAX - b {
        i32::MAX
    } else if b < 0 && a < i32::MIN - b {
        i32::MIN
    } else {
        a + b
    }
}

/// Global fixed-size array indexed by a value provably in range.
pub fn table_lookup(index_u16: u16) -> i32 {
    let i: usize = (index_u16 >> 6) as usize;
    TABLE[i]
}

/// Nested loop with NO control transfer between levels: the inner loop
/// records a result and runs to completion.
pub fn lowest_match(store: &Store, target: i32) -> u8 {
    let mut found: u8 = 255;
    let mut i: usize = 0;
    while i < 4 {
        if store.slots[i].alive && store.slots[i].value == target && found == 255 {
            found = i as u8;
        }
        i += 1;
    }
    found
}

/// Struct mutation through &mut, the kernel's core shape.
pub fn bump(store: &mut Store, index: usize) -> bool {
    if index >= 4 {
        false
    } else {
        store.slots[index].value = sat_add(store.slots[index].value, 1);
        store.slots[index].generation = ((store.slots[index].generation as u32 + 1) % 65536) as u16;
        true
    }
}

/// ADDITION to the plan's probe (`lowest_match` above is a single loop despite
/// its doc comment). Genuinely nested loops with NO control transfer between
/// levels: the inner loop runs to completion on every outer iteration, and the
/// shared state is mutated through `&mut`. This is the hit-resolution shape.
pub fn nested_apply(store: &mut Store, targets: &[i32; 4]) -> u8 {
    let mut applied: u8 = 0;
    let mut i: usize = 0;
    while i < 4 {
        let mut j: usize = 0;
        while j < 4 {
            if store.slots[i].alive && store.slots[i].value == targets[j] {
                store.slots[i].value = sat_add(store.slots[i].value, 1);
                applied += 1;
            }
            j += 1;
        }
        i += 1;
    }
    applied
}
