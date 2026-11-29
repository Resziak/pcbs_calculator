use pcbs_core::jssort::sort_by;

/// Fixed pseudo-random numbers, with long ordered runs so that merging has to gallop.
fn values(len: usize, spread: u64) -> Vec<u64> {
    let mut seed = 1u64;
    (0..len)
        .map(|i| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            match (i / 200) % 4 {
                0 => (seed >> 33) % spread,
                1 => i as u64 % spread,
                2 => spread - i as u64 % spread,
                _ => (i as u64 / 7) % spread,
            }
        })
        .collect()
}

#[test]
fn matches_a_stable_sort() {
    for len in [0, 1, 2, 3, 31, 64, 65, 500, 4000, 20000] {
        for spread in [2, 50, 1000, 1_000_000] {
            let input = values(len, spread);
            let mut want: Vec<usize> = (0..len).collect();
            want.sort_by_key(|&i| input[i]);
            let mut got: Vec<usize> = (0..len).collect();
            sort_by(&mut got, |a, b| input[*a] as f64 - input[*b] as f64);
            assert_eq!(got, want, "length {len}, spread {spread}");
        }
    }
}
