//! Dekompresor zlib/DEFLATE minimal (port gaya "puff"), untuk array FBX terkompresi.

struct Bits<'a> { d: &'a [u8], pos: usize, buf: u32, cnt: u32 }

struct Huff { count: [u16; 16], symbol: Vec<u16> }

fn construct(lengths: &[u8]) -> Huff {
    let mut count = [0u16; 16];
    for &l in lengths { count[l as usize] += 1; }
    let mut offs = [0u16; 16];
    for len in 1..15 { offs[len + 1] = offs[len] + count[len]; }
    let mut symbol = vec![0u16; lengths.len()];
    for (sym, &l) in lengths.iter().enumerate() {
        if l != 0 { symbol[offs[l as usize] as usize] = sym as u16; offs[l as usize] += 1; }
    }
    Huff { count, symbol }
}

impl<'a> Bits<'a> {
    fn bits(&mut self, n: u32) -> Result<u32, String> {
        while self.cnt < n {
            let b = *self.d.get(self.pos).ok_or("inflate: data habis")? as u32;
            self.pos += 1;
            self.buf |= b << self.cnt;
            self.cnt += 8;
        }
        let v = self.buf & ((1u32 << n) - 1);
        self.buf >>= n;
        self.cnt -= n;
        Ok(v)
    }
    fn decode(&mut self, h: &Huff) -> Result<u16, String> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= self.bits(1)? as i32;
            let count = h.count[len] as i32;
            if code - count < first {
                return Ok(h.symbol[(index + (code - first)) as usize]);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("inflate: kode huffman tidak valid".into())
    }
}

const LBASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEXT: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DBASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DEXT: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

fn codes(b: &mut Bits, out: &mut Vec<u8>, lit: &Huff, dist: &Huff) -> Result<(), String> {
    loop {
        let sym = b.decode(lit)? as usize;
        if sym < 256 { out.push(sym as u8); }
        else if sym == 256 { return Ok(()); }
        else {
            let s = sym - 257;
            if s >= 29 { return Err("inflate: simbol panjang tidak valid".into()); }
            let len = LBASE[s] as usize + b.bits(LEXT[s] as u32)? as usize;
            let ds = b.decode(dist)? as usize;
            if ds >= 30 { return Err("inflate: simbol jarak tidak valid".into()); }
            let d = DBASE[ds] as usize + b.bits(DEXT[ds] as u32)? as usize;
            if d > out.len() { return Err("inflate: jarak melebihi output".into()); }
            for _ in 0..len { let c = out[out.len() - d]; out.push(c); }
        }
    }
}

/// Dekompresi aliran zlib (header 2 byte, checksum diabaikan).
pub fn zlib_decompress(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 2 { return Err("zlib: terlalu pendek".into()); }
    let mut b = Bits { d: &data[2..], pos: 0, buf: 0, cnt: 0 };
    let mut out = Vec::new();
    loop {
        let last = b.bits(1)?;
        match b.bits(2)? {
            0 => {
                b.buf = 0; b.cnt = 0;
                let p = b.pos;
                if p + 4 > b.d.len() { return Err("inflate: stored header".into()); }
                let len = u16::from_le_bytes([b.d[p], b.d[p + 1]]) as usize;
                b.pos += 4;
                if b.pos + len > b.d.len() { return Err("inflate: stored data".into()); }
                out.extend_from_slice(&b.d[b.pos..b.pos + len]);
                b.pos += len;
            }
            1 => {
                let mut l = [0u8; 288];
                for i in 0..144 { l[i] = 8; }
                for i in 144..256 { l[i] = 9; }
                for i in 256..280 { l[i] = 7; }
                for i in 280..288 { l[i] = 8; }
                codes(&mut b, &mut out, &construct(&l), &construct(&[5u8; 30]))?;
            }
            2 => {
                let nlen = b.bits(5)? as usize + 257;
                let ndist = b.bits(5)? as usize + 1;
                let ncode = b.bits(4)? as usize + 4;
                if nlen > 286 || ndist > 30 { return Err("inflate: jumlah kode".into()); }
                const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                let mut lengths = [0u8; 320];
                for i in 0..ncode { lengths[ORDER[i]] = b.bits(3)? as u8; }
                let lencode = construct(&lengths[..19]);
                let mut idx = 0;
                let mut ls = [0u8; 320];
                while idx < nlen + ndist {
                    let sym = b.decode(&lencode)?;
                    if sym < 16 { ls[idx] = sym as u8; idx += 1; }
                    else {
                        let (prev, rep) = match sym {
                            16 => { if idx == 0 { return Err("inflate: ulang tanpa awal".into()); } (ls[idx - 1], 3 + b.bits(2)? as usize) }
                            17 => (0, 3 + b.bits(3)? as usize),
                            _ => (0, 11 + b.bits(7)? as usize),
                        };
                        if idx + rep > nlen + ndist { return Err("inflate: terlalu banyak panjang".into()); }
                        for _ in 0..rep { ls[idx] = prev; idx += 1; }
                    }
                }
                let lit = construct(&ls[..nlen]);
                let dis = construct(&ls[nlen..nlen + ndist]);
                codes(&mut b, &mut out, &lit, &dis)?;
            }
            _ => return Err("inflate: tipe blok tidak valid".into()),
        }
        if last == 1 { break; }
    }
    Ok(out)
}
