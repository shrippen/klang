//! The rates a card open alone can be asked for.

/// Ranges from and to, as the card offers them; empty: its rate is not to be changed.
#[derive(Debug, Clone, Default)]
pub(crate) struct Offered {
    ranges: Vec<(u32, u32)>,
    /// Offered, but it did not open at them.
    refused: Vec<u32>,
}

impl Offered {
    pub(crate) fn ranges(ranges: Vec<(u32, u32)>) -> Offered {
        Offered {
            ranges,
            refused: Vec::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn exact(rates: &[u32]) -> Offered {
        Offered::ranges(rates.iter().map(|&rate| (rate, rate)).collect())
    }

    /// Whether there is any to change to.
    pub(crate) fn any(&self) -> bool {
        !self.ranges.is_empty()
    }

    /// Exactly `rate`, not one near it.
    pub(crate) fn has(&self, rate: u32) -> bool {
        let offered = self
            .ranges
            .iter()
            .any(|&(from, to)| (from..=to).contains(&rate));
        offered && !self.refused.contains(&rate)
    }

    pub(crate) fn refuse(&mut self, rate: u32) {
        self.refused.push(rate);
    }

    /// These ranges, with what `before` refused.
    pub(crate) fn refusing_as(self, before: &Offered) -> Offered {
        Offered {
            refused: before.refused.clone(),
            ..self
        }
    }

    pub(crate) fn forget_refused(&mut self) {
        self.refused.clear();
    }
}
