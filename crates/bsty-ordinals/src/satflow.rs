//! ord's first-in-first-out sat assignment, applied to a whole transaction.
//!
//! Sats leave a transaction in the order they entered it: the inputs are laid end
//! to end, the outputs are laid end to end, and each sat lands in the output that
//! covers its position. Sats past the last output go to the miner as fee. The
//! transaction editor runs this before signing so the user sees exactly where
//! each inscription goes.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "to", rename_all = "snake_case")]
pub enum Destination {
    /// Lands in output `index`, `offset` sats into it.
    Output { index: usize, offset: u64 },
    /// Paid to the miner as fee (the inscription moves to the coinbase of the block).
    Fee,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct InscribedSat {
    pub input_index: usize,
    pub offset: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Flow {
    pub sat: InscribedSat,
    pub destination: Destination,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SatflowError {
    #[error("input {0} does not exist")]
    NoSuchInput(usize),
    #[error("offset {offset} is outside input {input} (value {value})")]
    OffsetOutside { input: usize, offset: u64, value: u64 },
}

/// Where does the sat at `offset` within input `input_index` go?
pub fn destination(inputs: &[u64], outputs: &[u64], sat: InscribedSat) -> Result<Destination, SatflowError> {
    let value = *inputs.get(sat.input_index).ok_or(SatflowError::NoSuchInput(sat.input_index))?;
    if sat.offset >= value {
        return Err(SatflowError::OffsetOutside { input: sat.input_index, offset: sat.offset, value });
    }
    let position: u64 = inputs[..sat.input_index].iter().sum::<u64>() + sat.offset;
    let mut start = 0u64;
    for (index, v) in outputs.iter().enumerate() {
        if position < start + v {
            return Ok(Destination::Output { index, offset: position - start });
        }
        start += v;
    }
    Ok(Destination::Fee)
}

/// Run [`destination`] for every inscribed sat.
pub fn trace(inputs: &[u64], outputs: &[u64], sats: &[InscribedSat]) -> Result<Vec<Flow>, SatflowError> {
    sats.iter().map(|s| Ok(Flow { sat: *s, destination: destination(inputs, outputs, *s)? })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sat(i: usize, o: u64) -> InscribedSat {
        InscribedSat { input_index: i, offset: o }
    }

    #[test]
    fn first_sat_of_first_input_goes_to_first_output() {
        assert_eq!(
            destination(&[10_000, 50_000], &[10_000, 48_000], sat(0, 0)).unwrap(),
            Destination::Output { index: 0, offset: 0 }
        );
    }

    #[test]
    fn later_input_lands_after_earlier_inputs() {
        // Funding input placed first pushes the inscription into the change output.
        assert_eq!(
            destination(&[50_000, 10_000], &[10_000, 48_000], sat(1, 0)).unwrap(),
            Destination::Output { index: 1, offset: 40_000 }
        );
    }

    #[test]
    fn past_outputs_is_fee() {
        assert_eq!(destination(&[10_000], &[9_000], sat(0, 9_500)).unwrap(), Destination::Fee);
    }

    #[test]
    fn rejects_bad_offsets() {
        assert!(destination(&[1000], &[900], sat(0, 1000)).is_err());
        assert!(destination(&[1000], &[900], sat(2, 0)).is_err());
    }
}
