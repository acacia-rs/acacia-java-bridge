//! A packet body written by hand.

use acacia_java_proto::{Error, Wire};

pub struct Raw(pub Vec<u8>);

impl Wire for Raw {
    fn read(input: &mut &[u8]) -> Result<Self, Error> {
        Ok(Self(std::mem::take(input).to_vec()))
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0);
    }
}
