//! `System.Random(seed)` as implemented by .NET's compat PRNG.
//! Filler buildings, clouds, and rain use this sequence, so the scene lines up
//! with `AudioTaskbar.exe --render`.

const MBIG: i32 = i32::MAX;
const MSEED: i32 = 1_618_033_98;

#[derive(Clone)]
pub struct NetRandom {
    seed_array: [i32; 56],
    inext: i32,
    inextp: i32,
}

impl NetRandom {
    pub fn new(seed: i32) -> Self {
        let subtraction = if seed == i32::MIN { i32::MAX } else { seed.abs() };
        let mut seed_array = [0i32; 56];
        let mut mj = MSEED.wrapping_sub(subtraction);
        seed_array[55] = mj;
        let mut mk = 1i32;
        for i in 1..55 {
            let ii = (21 * i) % 55;
            seed_array[ii as usize] = mk;
            mk = mj.wrapping_sub(mk);
            if mk < 0 {
                mk = mk.wrapping_add(MBIG);
            }
            mj = seed_array[ii as usize];
        }
        for _k in 1..5 {
            for i in 1..56 {
                seed_array[i] -= seed_array[1 + (i + 30) % 55];
                if seed_array[i] < 0 {
                    seed_array[i] += MBIG;
                }
            }
        }
        Self { seed_array, inext: 0, inextp: 21 }
    }

    fn sample_int(&mut self) -> i32 {
        let mut loc_inext = self.inext + 1;
        let mut loc_inextp = self.inextp + 1;
        if loc_inext >= 56 {
            loc_inext = 1;
        }
        if loc_inextp >= 56 {
            loc_inextp = 1;
        }
        let mut ret = self.seed_array[loc_inext as usize] - self.seed_array[loc_inextp as usize];
        if ret == MBIG {
            ret -= 1;
        }
        if ret < 0 {
            ret += MBIG;
        }
        self.seed_array[loc_inext as usize] = ret;
        self.inext = loc_inext;
        self.inextp = loc_inextp;
        ret
    }

    pub fn next_double(&mut self) -> f64 {
        self.sample_int() as f64 * (1.0 / MBIG as f64)
    }

    pub fn next_max(&mut self, max: i32) -> i32 {
        (self.next_double() * max as f64) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_sequence_is_stable() {
        let mut a = NetRandom::new(4242 + 1536);
        let mut b = NetRandom::new(4242 + 1536);
        for _ in 0..20 {
            assert_eq!(a.next_double().to_bits(), b.next_double().to_bits());
        }
        let first = NetRandom::new(1).next_double();
        assert!(first > 0.0 && first < 1.0);
    }
}
