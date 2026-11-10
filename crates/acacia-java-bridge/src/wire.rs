//! A bounds-checked reader for hand-parsed Java frames: what vanilla's `FriendlyByteBuf` reads, with errors rather
//! than panics. Used where azalea's layout is stale or too strict (docs/PROTOCOL_AUDIT.md) and by the chunk
//! wire checker.

pub type Result<T> = std::result::Result<T, String>;

pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn is_empty(&self) -> bool {
        self.pos == self.buf.len()
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.buf.len());
        let end = end.ok_or_else(|| format!("wanted {n} bytes at {}, {} left", self.pos, self.buf.len() - self.pos))?;
        let out = &self.buf[self.pos..end];
        self.pos = end;
        Ok(out)
    }

    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn bool(&mut self) -> Result<bool> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            b => Err(format!("boolean byte {b}")),
        }
    }

    pub fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap()))
    }

    pub fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_be_bytes(self.take(8)?.try_into().unwrap()))
    }

    pub fn var_int(&mut self) -> Result<u32> {
        let mut value = 0u32;
        for i in 0..5 {
            let b = self.u8()?;
            value |= u32::from(b & 0x7F) << (7 * i);
            if b & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err("VarInt longer than 5 bytes".into())
    }

    /// A plain-text component as network NBT: a string tag (vanilla's own form) or the `{text: ..}` compound azalea
    /// writes, which the codec accepts equally.
    #[cfg(test)]
    pub fn plain_component(&mut self) -> Result<String> {
        let name = |r: &mut Self| -> Result<String> {
            let n = r.u16()? as usize;
            Ok(String::from_utf8_lossy(r.take(n)?).into_owned())
        };
        match self.u8()? {
            8 => name(self),
            10 => {
                let (tag, key) = (self.u8()?, name(self)?);
                let text = name(self)?;
                (tag == 8 && key == "text" && self.u8()? == 0).then_some(text).ok_or_else(|| "not a plain text compound".into())
            }
            tag => Err(format!("component tag {tag}")),
        }
    }

    /// `ByteBufCodecs.stringUtf8(max)`: VarInt byte length (at most 3 per char), UTF-8, at most `max` chars.
    pub fn string(&mut self, max: usize) -> Result<&'a str> {
        let len = self.var_int()? as usize;
        if len > max * 3 {
            return Err(format!("string of {len} bytes over the {max}-char limit"));
        }
        let s = std::str::from_utf8(self.take(len)?).map_err(|e| e.to_string())?;
        (s.chars().count() <= max).then_some(s).ok_or_else(|| format!("string over {max} chars"))
    }
}

/// A VarInt, as `FriendlyByteBuf.writeVarInt`.
pub fn var_int(out: &mut Vec<u8>, mut v: u32) {
    while v >= 0x80 {
        out.push(v as u8 & 0x7F | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}
