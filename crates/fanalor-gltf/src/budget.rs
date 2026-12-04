//! The running totals a file is charged as it is read, against
//! [`Limits`]: a count is charged *before* what it asks for is allocated.

use crate::error::GltfError;
use crate::limits::Limits;

/// What a file has used so far of each total [`Limits`] caps.
#[derive(Debug)]
pub(crate) struct Budget {
    pub(crate) vertices: Charge,
    pub(crate) indices: Charge,
    pub(crate) buffer_bytes: Charge,
    pub(crate) image_bytes: Charge,
}

impl Budget {
    pub(crate) fn new(limits: &Limits) -> Self {
        Self {
            vertices: Charge::new("the vertices together", "vertices", limits.vertices),
            indices: Charge::new("the indices together", "indices", limits.indices),
            buffer_bytes: Charge::new("the buffers read", "bytes", limits.buffer_bytes),
            image_bytes: Charge::new("the embedded images", "bytes", limits.image_bytes),
        }
    }
}

/// One running total and its cap.
#[derive(Debug)]
pub(crate) struct Charge {
    what: &'static str,
    unit: &'static str,
    used: u64,
    cap: u64,
}

impl Charge {
    fn new(what: &'static str, unit: &'static str, cap: usize) -> Self {
        Self {
            what,
            unit,
            used: 0,
            cap: cap as u64,
        }
    }

    /// Adds `amount`, or refuses — leaving the total as it was — when it
    /// would pass the cap.
    pub(crate) fn take(&mut self, amount: usize) -> Result<(), GltfError> {
        let total = self.used.saturating_add(amount as u64);
        if total > self.cap {
            return Err(GltfError::OverCap {
                what: self.what.to_owned(),
                size: total,
                cap: self.cap,
                unit: self.unit,
            });
        }
        self.used = total;
        Ok(())
    }

    /// What is left before the cap.
    pub(crate) fn remaining(&self) -> usize {
        usize::try_from(self.cap - self.used).unwrap_or(usize::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_charge_past_the_cap_is_refused_and_not_counted() {
        let mut charge = Charge::new("the things", "things", 10);
        charge.take(6).expect("under");
        assert_eq!(charge.remaining(), 4);
        let e = charge.take(5).expect_err("over");
        assert_eq!(e.to_string(), "the things is 11 things, over the cap of 10");
        assert_eq!(charge.remaining(), 4);
        charge.take(4).expect("exactly the cap");
        assert!(charge.take(usize::MAX).is_err(), "saturates, never wraps");
    }
}
