// SHA-256 na instrukcjach procesora. Potrzebny tylko do podpisu programu (image.rs).

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
    0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
    0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[target_feature(enable = "sha2")]
unsafe fn blocks(s: &mut [u32; 8], b: &[u8]) {
    use std::arch::aarch64::*;
    // SAFETY: wszystkie odczyty mieszczą się w 64-bajtowych kawałkach b, w K i w s.
    unsafe {
        let (mut a, mut e) = (vld1q_u32(s.as_ptr()), vld1q_u32(s.as_ptr().add(4)));
        for c in b.chunks_exact(64) {
            let (a0, e0) = (a, e);
            let mut w = [0, 16, 32, 48].map(|i| vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(c.as_ptr().add(i)))));
            for i in 0..16 {
                let k = vaddq_u32(w[i & 3], vld1q_u32(K.as_ptr().add(4 * i)));
                (a, e) = (vsha256hq_u32(a, e, k), vsha256h2q_u32(e, a, k));
                w[i & 3] = vsha256su1q_u32(vsha256su0q_u32(w[i & 3], w[(i + 1) & 3]), w[(i + 2) & 3], w[(i + 3) & 3]);
            }
            (a, e) = (vaddq_u32(a, a0), vaddq_u32(e, e0));
        }
        vst1q_u32(s.as_mut_ptr(), a);
        vst1q_u32(s.as_mut_ptr().add(4), e);
    }
}

pub fn sha256(b: &[u8]) -> [u8; 32] {
    let mut s = [0x6a09e667u32, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let whole = b.len() & !63;
    let mut end = [0u8; 128];
    let rest = &b[whole..];
    end[..rest.len()].copy_from_slice(rest);
    end[rest.len()] = 0x80;
    let n = if rest.len() < 56 { 64 } else { 128 };
    end[n - 8..n].copy_from_slice(&(b.len() as u64 * 8).to_be_bytes());
    // SAFETY: każdy procesor arm64 firmy Apple ma instrukcje SHA-256.
    unsafe {
        blocks(&mut s, &b[..whole]);
        blocks(&mut s, &end[..n]);
    }
    let mut out = [0; 32];
    for (o, x) in out.chunks_exact_mut(4).zip(s) {
        o.copy_from_slice(&x.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn known() {
        let hex = |b: &[u8]| super::sha256(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
        assert_eq!(hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(hex(&[b'a'; 1000]), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
    }
}
