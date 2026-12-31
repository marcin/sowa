// Każda funkcja z src/gzip.sowa to tutaj `pub fn` o tej samej nazwie. Błąd to nazwa wariantu.
use flate2::{read::MultiGzDecoder, write::GzEncoder, Compression};
use std::io::{Read, Write};

pub fn pack(data: &[u8]) -> Vec<u8> {
    let mut out = GzEncoder::new(Vec::new(), Compression::best());
    // Zapis do pamięci się nie psuje.
    out.write_all(data).unwrap();
    out.finish().unwrap()
}

pub fn unpack(data: &[u8], limit: i64) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::new();
    let read = MultiGzDecoder::new(data).take(limit as u64 + 1).read_to_end(&mut out);
    if out.len() as i64 > limit {
        return Err("TooBig");
    }
    read.map_err(|_| "NotGzip")?;
    Ok(out)
}
