//! The sort JavaScript's `Array.prototype.sort` performs (V8's TimSort).
//!
//! One part has an unreadable price, so the price comparison is not consistent.
//! Where such an item ends up depends on the exact algorithm, and so do the
//! build lists.

const MIN_GALLOP_WINS: usize = 7;

struct State<'a, T, F> {
    a: &'a mut [T],
    cmp: F,
    min_gallop: usize,
    runs: Vec<(usize, usize)>,
}

/// `cmp` follows JavaScript: negative means "first comes before"; NaN counts as equal.
pub fn sort_by<T: Copy, F: Fn(&T, &T) -> f64>(a: &mut [T], cmp: F) {
    let length = a.len();
    if length < 2 {
        return;
    }
    let mut state = State {
        a,
        cmp,
        min_gallop: MIN_GALLOP_WINS,
        runs: Vec::new(),
    };
    let (mut n, mut r) = (length, 0);
    while n >= 64 {
        r |= n & 1;
        n >>= 1;
    }
    let min_run = n + r;
    let (mut low, mut remaining) = (0, length);
    while remaining != 0 {
        let mut run = state.count_run(low, low + remaining);
        if run < min_run {
            let forced = min_run.min(remaining);
            state.insertion(low, low + run, low + forced);
            run = forced;
        }
        state.runs.push((low, run));
        state.collapse();
        low += run;
        remaining -= run;
    }
    while state.runs.len() > 1 {
        let mut n = state.runs.len() - 2;
        if n > 0 && state.runs[n - 1].1 < state.runs[n + 1].1 {
            n -= 1;
        }
        state.merge_at(n);
    }
}

impl<T: Copy, F: Fn(&T, &T) -> f64> State<'_, T, F> {
    fn before(&self, x: &T, y: &T) -> bool {
        (self.cmp)(x, y) < 0.0
    }

    fn count_run(&mut self, low_arg: usize, high: usize) -> usize {
        let low = low_arg + 1;
        if low == high {
            return 1;
        }
        let mut length = 2;
        let descending = self.before(&self.a[low], &self.a[low_arg]);
        for i in low + 1..high {
            if self.before(&self.a[i], &self.a[i - 1]) != descending {
                break;
            }
            length += 1;
        }
        if descending {
            self.a[low_arg..low_arg + length].reverse();
        }
        length
    }

    /// Binary insertion sort of `low..high`, where `low..start` is already sorted.
    fn insertion(&mut self, low: usize, start: usize, high: usize) {
        for i in start.max(low + 1)..high {
            let pivot = self.a[i];
            let (mut left, mut right) = (low, i);
            while left < right {
                let mid = left + ((right - left) >> 1);
                if self.before(&pivot, &self.a[mid]) {
                    right = mid;
                } else {
                    left = mid + 1;
                }
            }
            self.a.copy_within(left..i, left + 1);
            self.a[left] = pivot;
        }
    }

    fn invariant(&self, n: usize) -> bool {
        n < 2 || self.runs[n - 2].1 > self.runs[n - 1].1 + self.runs[n].1
    }

    fn collapse(&mut self) {
        while self.runs.len() > 1 {
            let mut n = self.runs.len() - 2;
            if !self.invariant(n + 1) || !self.invariant(n) {
                if self.runs[n - 1].1 < self.runs[n + 1].1 {
                    n -= 1;
                }
                self.merge_at(n);
            } else if self.runs[n].1 <= self.runs[n + 1].1 {
                self.merge_at(n);
            } else {
                break;
            }
        }
    }

    fn merge_at(&mut self, i: usize) {
        let (mut start_a, mut len_a) = self.runs[i];
        let (start_b, mut len_b) = self.runs[i + 1];
        self.runs[i].1 = len_a + len_b;
        self.runs.remove(i + 1);

        let k = gallop_right(&self.cmp, self.a, &self.a[start_b], start_a, len_a, 0);
        start_a += k;
        len_a -= k;
        if len_a == 0 {
            return;
        }
        len_b = gallop_left(&self.cmp, self.a, &self.a[start_a + len_a - 1], start_b, len_b, len_b - 1);
        if len_b == 0 {
            return;
        }
        if len_a <= len_b {
            self.merge_low(start_a, len_a, start_b, len_b);
        } else {
            self.merge_high(start_a, len_a, start_b, len_b);
        }
    }

    fn merge_low(&mut self, start_a: usize, mut len_a: usize, start_b: usize, mut len_b: usize) {
        let work: Vec<T> = self.a[start_a..start_a + len_a].to_vec();
        let (mut dest, mut temp, mut b) = (start_a, 0, start_b);

        self.a[dest] = self.a[b];
        dest += 1;
        b += 1;
        len_b -= 1;

        // True when only the last item of A is left and the rest of B goes before it.
        let copy_b = 'merge: {
            if len_b == 0 {
                break 'merge false;
            }
            if len_a == 1 {
                break 'merge true;
            }
            let mut min_gallop = self.min_gallop;
            loop {
                let (mut wins_a, mut wins_b) = (0, 0);
                loop {
                    if self.before(&self.a[b], &work[temp]) {
                        self.a[dest] = self.a[b];
                        dest += 1;
                        b += 1;
                        wins_b += 1;
                        wins_a = 0;
                        len_b -= 1;
                        if len_b == 0 {
                            break 'merge false;
                        }
                        if wins_b >= min_gallop {
                            break;
                        }
                    } else {
                        self.a[dest] = work[temp];
                        dest += 1;
                        temp += 1;
                        wins_a += 1;
                        wins_b = 0;
                        len_a -= 1;
                        if len_a == 1 {
                            break 'merge true;
                        }
                        if wins_a >= min_gallop {
                            break;
                        }
                    }
                }
                min_gallop += 1;
                let mut first = true;
                while wins_a >= MIN_GALLOP_WINS || wins_b >= MIN_GALLOP_WINS || first {
                    first = false;
                    min_gallop = 1.max(min_gallop - 1);
                    self.min_gallop = min_gallop;

                    wins_a = gallop_right(&self.cmp, &work, &self.a[b], temp, len_a, 0);
                    if wins_a > 0 {
                        self.a[dest..dest + wins_a].copy_from_slice(&work[temp..temp + wins_a]);
                        dest += wins_a;
                        temp += wins_a;
                        len_a -= wins_a;
                        if len_a == 1 {
                            break 'merge true;
                        }
                        if len_a == 0 {
                            break 'merge false;
                        }
                    }
                    self.a[dest] = self.a[b];
                    dest += 1;
                    b += 1;
                    len_b -= 1;
                    if len_b == 0 {
                        break 'merge false;
                    }

                    wins_b = gallop_left(&self.cmp, self.a, &work[temp], b, len_b, 0);
                    if wins_b > 0 {
                        self.a.copy_within(b..b + wins_b, dest);
                        dest += wins_b;
                        b += wins_b;
                        len_b -= wins_b;
                        if len_b == 0 {
                            break 'merge false;
                        }
                    }
                    self.a[dest] = work[temp];
                    dest += 1;
                    temp += 1;
                    len_a -= 1;
                    if len_a == 1 {
                        break 'merge true;
                    }
                }
                min_gallop += 1;
                self.min_gallop = min_gallop;
            }
        };
        if copy_b {
            self.a.copy_within(b..b + len_b, dest);
            self.a[dest + len_b] = work[temp];
        } else if len_a > 0 {
            self.a[dest..dest + len_a].copy_from_slice(&work[temp..temp + len_a]);
        }
    }

    fn merge_high(&mut self, start_a: usize, mut len_a: usize, start_b: usize, mut len_b: usize) {
        let work: Vec<T> = self.a[start_b..start_b + len_b].to_vec();
        // Positions are one past the item meant, so that they never go below zero.
        let (mut dest, mut temp, mut a) = (start_b + len_b, len_b, start_a + len_a);

        dest -= 1;
        a -= 1;
        self.a[dest] = self.a[a];
        len_a -= 1;

        // True when only the first item of B is left and the rest of A goes after it.
        let copy_a = 'merge: {
            if len_a == 0 {
                break 'merge false;
            }
            if len_b == 1 {
                break 'merge true;
            }
            let mut min_gallop = self.min_gallop;
            loop {
                let (mut wins_a, mut wins_b) = (0, 0);
                loop {
                    if self.before(&work[temp - 1], &self.a[a - 1]) {
                        dest -= 1;
                        a -= 1;
                        self.a[dest] = self.a[a];
                        wins_a += 1;
                        wins_b = 0;
                        len_a -= 1;
                        if len_a == 0 {
                            break 'merge false;
                        }
                        if wins_a >= min_gallop {
                            break;
                        }
                    } else {
                        dest -= 1;
                        temp -= 1;
                        self.a[dest] = work[temp];
                        wins_b += 1;
                        wins_a = 0;
                        len_b -= 1;
                        if len_b == 1 {
                            break 'merge true;
                        }
                        if wins_b >= min_gallop {
                            break;
                        }
                    }
                }
                min_gallop += 1;
                let mut first = true;
                while wins_a >= MIN_GALLOP_WINS || wins_b >= MIN_GALLOP_WINS || first {
                    first = false;
                    min_gallop = 1.max(min_gallop - 1);
                    self.min_gallop = min_gallop;

                    let k = gallop_right(&self.cmp, self.a, &work[temp - 1], start_a, len_a, len_a - 1);
                    wins_a = len_a - k;
                    if wins_a > 0 {
                        dest -= wins_a;
                        a -= wins_a;
                        self.a.copy_within(a..a + wins_a, dest);
                        len_a -= wins_a;
                        if len_a == 0 {
                            break 'merge false;
                        }
                    }
                    dest -= 1;
                    temp -= 1;
                    self.a[dest] = work[temp];
                    len_b -= 1;
                    if len_b == 1 {
                        break 'merge true;
                    }

                    let k = gallop_left(&self.cmp, &work, &self.a[a - 1], 0, len_b, len_b - 1);
                    wins_b = len_b - k;
                    if wins_b > 0 {
                        dest -= wins_b;
                        temp -= wins_b;
                        self.a[dest..dest + wins_b].copy_from_slice(&work[temp..temp + wins_b]);
                        len_b -= wins_b;
                        if len_b == 1 {
                            break 'merge true;
                        }
                        if len_b == 0 {
                            break 'merge false;
                        }
                    }
                    dest -= 1;
                    a -= 1;
                    self.a[dest] = self.a[a];
                    len_a -= 1;
                    if len_a == 0 {
                        break 'merge false;
                    }
                }
                min_gallop += 1;
                self.min_gallop = min_gallop;
            }
        };
        if copy_a {
            dest -= len_a;
            a -= len_a;
            self.a.copy_within(a..a + len_a, dest);
            self.a[dest - 1] = work[temp - 1];
        } else if len_b > 0 {
            self.a[dest - len_b..dest].copy_from_slice(&work[..len_b]);
        }
    }
}

/// Where `key` goes in the sorted run `a[base..base + length]`, before equal items.
fn gallop_left<T, F: Fn(&T, &T) -> f64>(cmp: &F, a: &[T], key: &T, base: usize, length: usize, hint: usize) -> usize {
    gallop(length, hint, |i| cmp(&a[base + i], key) < 0.0)
}

/// Where `key` goes in the sorted run `a[base..base + length]`, after equal items.
fn gallop_right<T, F: Fn(&T, &T) -> f64>(cmp: &F, a: &[T], key: &T, base: usize, length: usize, hint: usize) -> usize {
    gallop(length, hint, |i| !(cmp(key, &a[base + i]) < 0.0))
}

/// `precedes(i)`: the key belongs after item `i`.
fn gallop(length: usize, hint: usize, precedes: impl Fn(usize) -> bool) -> usize {
    let (length, hint) = (length as isize, hint as isize);
    let at = |i: isize| precedes(i as usize);
    let (mut last, mut offset) = (0isize, 1isize);
    if at(hint) {
        let max = length - hint;
        while offset < max && at(hint + offset) {
            last = offset;
            offset = (offset << 1) + 1;
        }
        offset = offset.min(max);
        last += hint;
        offset += hint;
    } else {
        let max = hint + 1;
        while offset < max && !at(hint - offset) {
            last = offset;
            offset = (offset << 1) + 1;
        }
        offset = offset.min(max);
        (last, offset) = (hint - offset, hint - last);
    }
    last += 1;
    while last < offset {
        let mid = last + ((offset - last) >> 1);
        if at(mid) {
            last = mid + 1;
        } else {
            offset = mid;
        }
    }
    offset as usize
}
