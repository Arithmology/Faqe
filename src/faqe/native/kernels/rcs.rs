#![forbid(unsafe_code)]

// A sparse Fisher-Yates deck. The caller supplies one fixed prefix buffer.
// Higher halves are sorted unconsumed positions, lower halves are words.
fn pop(rows: &mut [u64], used: &mut usize, slot: u32) -> u32 {
    let at = rows[..*used].partition_point(|&x| (x >> 32) < slot as u64);
    if at == *used || rows[at] >> 32 != slot as u64 {
        return slot;
    }
    let value = rows[at] as u32;
    for i in at + 1..*used {
        rows[i - 1] = rows[i];
    }
    *used -= 1;
    value
}

pub fn choose(rows: &mut [u64], used: &mut usize, front: u32, pos: u32) -> Option<u32> {
    if *used >= rows.len() || pos < front {
        return None;
    }
    let old = pop(rows, used, front);
    if pos == front {
        return Some(old);
    }
    let result = pop(rows, used, pos);
    let at = rows[..*used].partition_point(|&x| (x >> 32) < pos as u64);
    for i in (at..*used).rev() {
        rows[i + 1] = rows[i];
    }
    rows[at] = ((pos as u64) << 32) | old as u64;
    *used += 1;
    Some(result)
}

pub fn suffix(rows: &[u64], cursor: &mut usize, pos: u32) -> u32 {
    if let Some(&v) = rows.get(*cursor) {
        if v >> 32 == pos as u64 {
            *cursor += 1;
            return v as u32;
        }
    }
    pos
}
