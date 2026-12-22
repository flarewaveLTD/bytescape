use std::cmp::Ordering;

/// The best `limit` of any number of items, in order, without keeping them all.
pub struct TopList<T> {
    items: Vec<T>,
    limit: usize,
    compare: fn(&T, &T) -> Ordering,
    /// Where the worst item that still counts is, once there are enough.
    worst: Option<usize>,
}

impl<T> TopList<T> {
    pub fn new(limit: usize, compare: fn(&T, &T) -> Ordering) -> Self {
        Self { items: Vec::new(), limit, compare, worst: None }
    }

    pub fn add(&mut self, item: T) {
        self.items.push(item);
        // Sorting now and then, not on every add, keeps millions of items fast.
        if self.items.len() > (self.limit * 4).max(64) {
            self.trim();
        }
    }

    /// False if there are enough better ones already: spares making the item.
    /// `beats` compares it with the worst that still counts.
    pub fn has_room_for(&self, beats: impl FnOnce(&T) -> bool) -> bool {
        self.worst.is_none_or(|worst| beats(&self.items[worst]))
    }

    pub fn into_vec(mut self) -> Vec<T> {
        self.trim();
        self.items
    }

    fn trim(&mut self) {
        self.items.sort_by(self.compare);
        self.items.truncate(self.limit);
        self.worst = self.limit.checked_sub(1).filter(|&last| last < self.items.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_best_in_order_also_when_the_rest_is_never_made() {
        for limit in [0, 1, 7, 5000] {
            for skips_hopeless in [false, true] {
                let mut top = TopList::new(limit, |a: &u32, b| b.cmp(a));
                let mut made = 0;
                // Every number below 1000 once, in a scattered order.
                for number in (0..1000).map(|index| index * 617 % 1000) {
                    if !skips_hopeless || top.has_room_for(|&worst| number > worst) {
                        top.add(number);
                        made += 1;
                    }
                }
                assert_eq!(top.into_vec(), (0..1000).rev().take(limit).collect::<Vec<_>>());
                assert_eq!(made < 1000, skips_hopeless && (1..1000).contains(&limit), "{limit}");
            }
        }
    }
}
