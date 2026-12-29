use super::*;
use crate::testing::*;

use blake2::Digest as BlakeDigest;
use libsecp256k1::{
    Message as SecpMessage, PublicKey as SecpPublicKey, RecoveryId as SecpRecoveryId,
    SecretKey as SecpSecretKey, Signature as SecpSignature, recover as secp_recover,
    sign as secp_sign,
};
use p256::ecdsa::{
    Signature as P256Signature, SigningKey as P256SigningKey, VerifyingKey as P256VerifyingKey,
};
//
//
use sha2::Sha256;
use tiny_keccak::{Hasher, Keccak};

fn sha256(d: &[u8]) -> [u8; 32] {
    Sha256::digest(d).into()
}

fn blake2s256(d: &[u8]) -> [u8; 32] {
    <blake2::Blake2s256 as BlakeDigest>::digest(d).into()
}

fn blake2b256(d: &[u8]) -> [u8; 32] {
    <blake2::Blake2b<blake2::digest::consts::U32> as BlakeDigest>::digest(d).into()
}

fn keccak256(d: &[u8]) -> [u8; 32] {
    let mut k = Keccak::v256();
    let mut out = [0u8; 32];
    k.update(d);
    k.finalize(&mut out);
    out
}

fn node(tag: u8) -> [u8; 32] {
    [tag; 32]
}

fn esc(b: &[u8]) -> String {
    let mut s = String::from("\"");
    for byte in b {
        s.push_str(&format!("\\x{byte:02x}"));
    }
    s.push('"');
    s
}

fn chain(nodes: &[[u8; 32]]) -> Vec<u8> {
    nodes.iter().flatten().copied().collect()
}

fn fit_nodes(nodes: &[[u8; 32]]) -> String {
    esc(&chain(nodes))
}

fn hash64(kind: u8, input: &[u8; 64]) -> [u8; 32] {
    if kind == 0 {
        sha256(input)
    } else {
        keccak256(input)
    }
}

fn merkle_root_ref(kind: u8, pair: u8, leaf: &[u8; 32], sibs: &[[u8; 32]], path: u64) -> [u8; 32] {
    let mut n = *leaf;
    for (i, s) in sibs.iter().enumerate() {
        let (l, r) = if pair == 1 {
            if n <= *s { (n, *s) } else { (*s, n) }
        } else if path & (1u64 << i) == 0 {
            (n, *s)
        } else {
            (*s, n)
        };
        let mut input = [0u8; 64];
        input[..32].copy_from_slice(&l);
        input[32..].copy_from_slice(&r);
        n = hash64(kind, &input);
    }
    n
}

fn multi_root_ref(kind: u8, leaves: &[[u8; 32]], proof: &[[u8; 32]], flags: &[u8]) -> [u8; 32] {
    use std::collections::VecDeque;
    let mut queue: VecDeque<[u8; 32]> = VecDeque::from(leaves.to_vec());
    let hashes = leaves.len() + proof.len() - 1;
    let mut proof_at = 0usize;
    for op in 0..hashes {
        let a = queue.pop_front().expect("reference input is well-formed");
        let flag = (flags[op / 8] >> (op % 8)) & 1 != 0;
        let b = if flag {
            queue.pop_front().expect("reference input is well-formed")
        } else {
            let p = proof[proof_at];
            proof_at += 1;
            p
        };
        let (l, r) = if a <= b { (a, b) } else { (b, a) };
        let mut input = [0u8; 64];
        input[..32].copy_from_slice(&l);
        input[32..].copy_from_slice(&r);
        queue.push_back(hash64(kind, &input));
    }
    assert_eq!(queue.len(), 1);
    queue.pop_front().unwrap()
}

fn bitmap_find_ref(bm: &[u8], start: u64, end: u64, target: u8, reverse: bool) -> (bool, u64) {
    let bit_len = (bm.len() as u64) * 8;
    assert!(start <= end && end <= bit_len);
    if start >= end {
        return (false, 0);
    }
    let mut found: Option<u64> = None;
    let first = (start / 8) as usize;
    let last = ((end - 1) / 8) as usize;
    for byte_at in first..=last {
        let byte_start = (byte_at as u64) * 8;
        let lo = start.saturating_sub(byte_start).min(8) as u32;
        let hi = end.saturating_sub(byte_start).min(8) as u32;
        let mask: u8 = (0xFFu8 << lo) & (0xFFu8 >> (8 - hi));
        let candidates = if target == 1 {
            bm[byte_at] & mask
        } else {
            !bm[byte_at] & mask
        };
        if candidates != 0 {
            let bit = if reverse {
                7 - candidates.leading_zeros()
            } else {
                candidates.trailing_zeros()
            };
            let idx = byte_start + bit as u64;
            found = Some(idx);
            if !reverse {
                break;
            }
        }
    }
    found.map_or((false, 0), |i| (true, i))
}

enum RecoverOutcome {
    Key([u8; 65]),
    Fault(String),
}

fn secp_recover_ref(digest: &[u8; 32], sig: &[u8; 64], recid: u8) -> RecoverOutcome {
    const HALF_ORDER: [u8; 32] = [
        0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0x5d, 0x57, 0x6e, 0x73, 0x57, 0xa4, 0x50, 0x1d, 0xdf, 0xe9, 0x2f, 0x46, 0x68, 0x1b,
        0x20, 0xa0,
    ];
    let fault =
        || RecoverOutcome::Fault("secp256k1_recover invalid signature or recovery id".into());
    let s32: [u8; 32] = sig[32..].try_into().unwrap();
    if sig[..32].iter().all(|b| *b == 0) || s32.iter().all(|b| *b == 0) || s32 > HALF_ORDER {
        return fault();
    }
    let signature = match SecpSignature::parse_standard(sig) {
        Ok(s) => s,
        Err(_) => return fault(),
    };
    let recovery_id = match SecpRecoveryId::parse(recid) {
        Ok(r) => r,
        Err(_) => return fault(),
    };
    match secp_recover(&SecpMessage::parse(digest), &signature, &recovery_id) {
        Ok(pk) => RecoverOutcome::Key(pk.serialize()),

        Err(_) => fault(),
    }
}

pub struct Vectors {
    a: [u8; 32],
    b: [u8; 32],
    sibs3: Vec<u8>,
    mr_d1_sha_left: String,
    mr_d1_sha_right: String,
    mr_d1_kec_left: String,
    mr_d1_sorted: String,
    mr_d3_sha: String,
    mr_d3_sha_alt: String,
    sibs32: String,
    mr_d32_path0: String,
    mr_d32_pathmax: String,
    leaf_l0: String,
    leaf_l1: String,
    leaf_l2: String,
    leaf_l3: String,
    proof_p0: String,
    proof_p1: String,
    flags_zero_byte: String,
    flags_one: String,
    flags_011: String,
    flags_101: String,
    flags_110: String,
    flags_111: String,
    flags_100: String,
    flags_010: String,
    flags_pad: String,
    flags_len_two: String,
    flags_empty: String,
    proof31: String,
    flags4_zero: String,
    leaves32: String,
    flags4_all: String,
    mm_single_proof: String,
    mm_two_leaves: String,
    mm_two_leaves_kec: String,
    mm_31_flags011: String,
    mm_31_flags101: String,
    mm_31_flags110: String,
    mm_4_balanced: String,
    mm_22_a: String,
    mm_22_b: String,
    mm_chain32: String,
    mm_full32: String,
    bm_a: String,
    bm_b: String,
    bm_ff: String,
    bm_zero: String,
    bm_bit4: String,
    bm_empty: String,
    bm_fwd: (bool, u64),
    bm_rev: (bool, u64),
    bm_zerofwd: (bool, u64),
    bm_win35: (bool, u64),
    bm_win35r: (bool, u64),
    bm_bit4out: (bool, u64),
    bm_bit4in: (bool, u64),
    p256_digest: String,
    p256_sig: String,
    p256_pk: String,
    p256_malleated: String,
    p256_malleated_result: &'static str,
    secp_digest: String,
    secp_sig: String,
    secp_pk65: String,
    secp_rid: u8,
    secp_results: Vec<(u8, RecoverOutcome)>,
    secp_other_sig: String,
    secp_other_rid: u8,
    secp_other_outcome: RecoverOutcome,
    flags0: String,
    vs_signer_addr: String,
    vs_other_addr: String,
    vs_sign: String,
    vs_sign_tampered: String,
    vs_sign_crossed: String,
    h_b2s: String,
    h_b2b: String,
    h_pre_u32: u32,
    h_pre_u160: String,
}

pub fn vectors() -> Vectors {
    let a = node(0xa1);
    let b = node(0xb2);

    let d1_sha_left = {
        let mut inb = [0u8; 64];
        inb[..32].copy_from_slice(&a);
        inb[32..].copy_from_slice(&b);
        hash64(0, &inb)
    };
    let d1_sha_right = {
        let mut inb = [0u8; 64];
        inb[..32].copy_from_slice(&b);
        inb[32..].copy_from_slice(&a);
        hash64(0, &inb)
    };
    let d1_kec_left = {
        let mut inb = [0u8; 64];
        inb[..32].copy_from_slice(&a);
        inb[32..].copy_from_slice(&b);
        hash64(1, &inb)
    };
    let d1_sorted = {
        let mut inb = [0u8; 64];
        let (x, y) = if a <= b { (a, b) } else { (b, a) };
        inb[..32].copy_from_slice(&x);
        inb[32..].copy_from_slice(&y);
        hash64(0, &inb)
    };

    let sibs3: Vec<[u8; 32]> = vec![node(1), node(2), node(3)];
    let d3_sha = merkle_root_ref(0, 0, &a, &sibs3, 0b101);
    let d3_sha_alt = merkle_root_ref(0, 0, &a, &sibs3, 0b010);

    let sibs32: Vec<[u8; 32]> = (0..32u8).map(node).collect();
    let d32_path0 = merkle_root_ref(0, 0, &a, &sibs32, 0);
    let d32_pathmax = merkle_root_ref(0, 0, &a, &sibs32, 0xFFFF_FFFF);

    let l0 = node(0x10);
    let l1 = node(0x11);
    let l2 = node(0x12);
    let l3 = node(0x13);
    let p0 = node(0x20);
    let p1 = node(0x21);

    let mm_single_proof = multi_root_ref(0, &[l0], &[p0], &[0]);
    let mm_two_leaves = multi_root_ref(0, &[l0, l1], &[], &[1]);
    let mm_two_leaves_kec = multi_root_ref(1, &[l0, l1], &[], &[1]);
    let mm_31_flags011 = multi_root_ref(0, &[l0, l1, l2], &[p0], &[0b011]);
    let mm_31_flags101 = multi_root_ref(0, &[l0, l1, l2], &[p0], &[0b101]);
    let mm_31_flags110 = multi_root_ref(0, &[l0, l1, l2], &[p0], &[0b110]);
    let mm_4_balanced = multi_root_ref(0, &[l0, l1, l2, l3], &[], &[0b111]);
    let mm_22_a = multi_root_ref(0, &[l0, l1], &[p0, p1], &[0b100]);
    let mm_22_b = multi_root_ref(0, &[l0, l1], &[p0, p1], &[0b010]);
    let proof31: Vec<[u8; 32]> = (0..31u8).map(|i| node(0x40 + i)).collect();
    let mm_chain32 = multi_root_ref(0, &[a], &proof31, &[0; 4]);
    let leaves32: Vec<[u8; 32]> = (0..32u8).map(|i| node(0x60 + i)).collect();
    let mut flags_all = [0u8; 4];
    for i in 0..31 {
        flags_all[i / 8] |= 1 << (i % 8);
    }
    let mm_full32 = multi_root_ref(0, &leaves32, &[], &flags_all);

    let bm_a: [u8; 2] = [0x81, 0x80];
    let bm_b: [u8; 2] = [0xff, 0x7f];
    let bm_ff: [u8; 1] = [0xff];
    let bm_zero: [u8; 1] = [0x00];
    let bm_bit4: [u8; 1] = [0x10];

    let sk = p256::SecretKey::from_slice(&[0x07u8; 32]).expect("p256 secret");
    let signing = P256SigningKey::from(&sk);
    let p256_digest: [u8; 32] = sha256(b"hacd-vm-crypto-p256-prehash");
    let (sig, _rid) = signing
        .sign_prehash_recoverable(&p256_digest)
        .expect("p256 prehash sign");
    let sig_bytes: [u8; 64] = sig.to_bytes().into();
    let vk = P256VerifyingKey::from(&signing);
    let point = vk.to_encoded_point(false);
    let pk_bytes: Vec<u8> = point.as_bytes()[1..].to_vec();

    let malleated: P256Signature = {
        use p256::elliptic_curve::ff::PrimeField;
        let mut bytes = sig_bytes;
        let s_arr: [u8; 32] = bytes[32..].try_into().unwrap();
        let s: Option<p256::Scalar> = p256::Scalar::from_repr(s_arr.into()).into();
        let n_minus: [u8; 32] = (-s.expect("s scalar"))
            .to_repr()
            .as_slice()
            .try_into()
            .unwrap();
        bytes[32..].copy_from_slice(&n_minus);
        P256Signature::from_slice(&bytes).expect("malleated p256 signature")
    };
    let malleated_valid = {
        use p256::ecdsa::signature::hazmat::PrehashVerifier;
        vk.verify_prehash(&p256_digest, &malleated).is_ok()
    };

    let seckey = SecpSecretKey::parse(&[0x42u8; 32]).expect("secp secret");
    let secp_digest: [u8; 32] = sha256(b"hacd-vm-crypto-secp-digest");
    let (sig_obj, rid) = secp_sign(&SecpMessage::parse(&secp_digest), &seckey);
    let secp_sig: [u8; 64] = sig_obj.serialize();
    let secp_pk: [u8; 65] = SecpPublicKey::from_secret_key(&seckey).serialize();
    let secp_results: Vec<(u8, RecoverOutcome)> = (0..4u8)
        .map(|i| (i, secp_recover_ref(&secp_digest, &secp_sig, i)))
        .collect();

    let other_digest: [u8; 32] = sha256(b"hacd-vm-crypto-secp-other");
    let (other_sig_obj, other_rid) = secp_sign(&SecpMessage::parse(&other_digest), &seckey);
    let other_sig: [u8; 64] = other_sig_obj.serialize();
    let secp_other_outcome = secp_recover_ref(&secp_digest, &other_sig, other_rid.serialize());

    let vs_signer = sys::Account::create_by_password("hacd-vm-crypto-vs-signer")
        .expect("verify_signature signer account");
    let vs_other = sys::Account::create_by_password("hacd-vm-crypto-vs-other")
        .expect("verify_signature other account");
    let vs_digest: [u8; 32] = sha256(b"hacd-vm-crypto-vs-digest");
    let vs_sig: [u8; 64] = vs_signer.do_sign(&vs_digest);
    let vs_pk33: [u8; 33] = vs_signer.public_key().serialize_compressed();
    let vs_other_sig: [u8; 64] = vs_other.do_sign(&vs_digest);
    let mut vs_tampered = vs_sig;
    vs_tampered[0] ^= 0x01;
    let vs_crossed: Vec<u8> = vs_pk33.iter().chain(vs_other_sig.iter()).copied().collect();
    let vs_sign_buf: Vec<u8> = vs_pk33.iter().chain(vs_sig.iter()).copied().collect();
    let vs_tampered_buf: Vec<u8> = vs_pk33.iter().chain(vs_tampered.iter()).copied().collect();
    let vs_signer_addr = field::Address::from(*vs_signer.address()).to_readable();
    let vs_other_addr = field::Address::from(*vs_other.address()).to_readable();

    let h_msg = b"hacd-vm-crypto-hash-msg";
    let h_b2s = blake2s256(h_msg);
    let h_b2b = blake2b256(h_msg);
    let h_sha = sha256(h_msg);
    let h_pre_u32 = u32::from_be_bytes(h_sha[..4].try_into().expect("u32 prefix"));
    let h_pre_u160: [u8; 20] = h_sha[..20].try_into().expect("u160 prefix");

    Vectors {
        a,
        b,
        sibs3: chain(&sibs3),
        mr_d1_sha_left: esc(&d1_sha_left),
        mr_d1_sha_right: esc(&d1_sha_right),
        mr_d1_kec_left: esc(&d1_kec_left),
        mr_d1_sorted: esc(&d1_sorted),
        mr_d3_sha: esc(&d3_sha),
        mr_d3_sha_alt: esc(&d3_sha_alt),
        sibs32: fit_nodes(&sibs32),
        mr_d32_path0: esc(&d32_path0),
        mr_d32_pathmax: esc(&d32_pathmax),
        leaf_l0: esc(&l0),
        leaf_l1: esc(&l1),
        leaf_l2: esc(&l2),
        leaf_l3: esc(&l3),
        proof_p0: esc(&p0),
        proof_p1: esc(&p1),
        flags_zero_byte: esc(&[0u8; 1]),
        flags_one: esc(&[1u8; 1]),
        flags_011: esc(&[0b011]),
        flags_101: esc(&[0b101]),
        flags_110: esc(&[0b110]),
        flags_111: esc(&[0b111]),
        flags_100: esc(&[0b100]),
        flags_010: esc(&[0b010]),
        flags_pad: esc(&[0b1000_0000]),
        flags_len_two: esc(&[0b11, 0]),
        flags_empty: esc(&[]),
        proof31: fit_nodes(&proof31),
        flags4_zero: esc(&[0u8; 4]),
        leaves32: fit_nodes(&leaves32),
        flags4_all: esc(&flags_all),
        mm_single_proof: esc(&mm_single_proof),
        mm_two_leaves: esc(&mm_two_leaves),
        mm_two_leaves_kec: esc(&mm_two_leaves_kec),
        mm_31_flags011: esc(&mm_31_flags011),
        mm_31_flags101: esc(&mm_31_flags101),
        mm_31_flags110: esc(&mm_31_flags110),
        mm_4_balanced: esc(&mm_4_balanced),
        mm_22_a: esc(&mm_22_a),
        mm_22_b: esc(&mm_22_b),
        mm_chain32: esc(&mm_chain32),
        mm_full32: esc(&mm_full32),
        bm_a: esc(&bm_a),
        bm_b: esc(&bm_b),
        bm_ff: esc(&bm_ff),
        bm_zero: esc(&bm_zero),
        bm_bit4: esc(&bm_bit4),
        bm_empty: esc(&[]),
        bm_fwd: bitmap_find_ref(&bm_a, 0, 16, 1, false),
        bm_rev: bitmap_find_ref(&bm_a, 0, 16, 1, true),
        bm_zerofwd: bitmap_find_ref(&bm_b, 0, 16, 0, false),
        bm_win35: bitmap_find_ref(&bm_ff, 3, 5, 1, false),
        bm_win35r: bitmap_find_ref(&bm_ff, 3, 5, 1, true),
        bm_bit4out: bitmap_find_ref(&bm_bit4, 0, 4, 1, false),
        bm_bit4in: bitmap_find_ref(&bm_bit4, 4, 5, 1, false),
        p256_digest: esc(&p256_digest),
        p256_sig: esc(&sig_bytes),
        p256_pk: esc(&pk_bytes),
        p256_malleated: esc(&malleated.to_bytes()),
        p256_malleated_result: if malleated_valid { "true" } else { "false" },
        secp_digest: esc(&secp_digest),
        secp_sig: esc(&secp_sig),
        secp_pk65: esc(&secp_pk),
        secp_rid: rid.serialize(),
        secp_results,
        secp_other_sig: esc(&other_sig),
        secp_other_rid: other_rid.serialize(),
        secp_other_outcome,
        flags0: esc(&[0u8; 1]),
        vs_signer_addr,
        vs_other_addr,
        vs_sign: esc(&vs_sign_buf),
        vs_sign_tampered: esc(&vs_tampered_buf),
        vs_sign_crossed: esc(&vs_crossed),
        h_b2s: esc(&h_b2s),
        h_b2b: esc(&h_b2b),
        h_pre_u32,
        h_pre_u160: esc(&h_pre_u160),
    }
}

impl Vectors {
    pub fn group_name(group: &str) -> &'static str {
        match group {
            "mr" => "VmMr",
            "mrd32" => "VmMrD32",
            "mm" => "VmMm",
            "mmx" => "VmMmx",
            "bm" => "VmBm",
            "p256" => "VmP256",
            "secp" => "VmSecp",
            "vs" => "VmVs",
            "hash" => "VmHash3",
            _ => "VmCrypto",
        }
    }

    pub fn group_src(&self, group: &str) -> Vec<ContractSource> {
        let names: &[&str] = match group {
            "mr" => &[
                "mr_identity_and_ordered_depth1",
                "mr_sorted_pair_mode",
                "mr_depth3_bits",
                "mr_bad_kind",
                "mr_bad_pair",
                "mr_short_leaf",
                "mr_long_leaf",
                "mr_bad_sibs",
                "mr_depth33",
                "mr_path_pair0",
                "mr_path_pair1",
                "mr_kind_bool",
                "mr_kind_300",
                "mr_leaf_addr",
                "mr_sibs_bool",
                "mr_path_bytes",
            ],
            "mrd32" => &["mr_depth32_boundary"],
            "mm" => &[
                "mm_single_and_with_proof",
                "mm_two_leaves_and_keccak",
                "mm_three_one_flag_orders",
                "mm_balanced4_and_2plus2",
                "mm_bad_kind",
                "mm_no_leaves",
                "mm_leaves_len",
                "mm_proof_len",
                "mm_exceeds",
                "mm_flags_len_short",
                "mm_flags_len_long",
                "mm_flags_pad",
                "mm_proof_exhaust",
                "mm_flag_exhaust",
                "mm_leaves_bool",
                "mm_flags_addr",
            ],
            "mmx" => &["mm_extremes32"],
            "bm" => &[
                "bm_forward_and_reverse",
                "bm_target_zero",
                "bm_windows",
                "bm_boundaries_and_empty",
                "bm_small_literals_coerce",
                "bm_start_gt_end",
                "bm_end_overflow",
                "bm_target_2",
                "bm_reverse_u8",
                "bm_bitmap_bool",
                "bm_start_bool",
                "bm_end_bytes",
                "bm_target_addr",
            ],
            "p256" => &[
                "p256_valid_signature",
                "p256_invalid_encodings_answer_false",
                "p256_digest_len",
                "p256_sig_len",
                "p256_pk_len",
                "p256_digest_bool",
                "p256_pk_addr",
            ],
            "secp" => &[
                "secp_recover_id0",
                "secp_recover_id1",
                "secp_recover_id2",
                "secp_recover_id3",
                "secp_other_signature",
                "secp_digest_len",
                "secp_sig_len",
                "secp_zero_sig",
                "secp_recid_4",
                "secp_recid_bool",
                "secp_digest_addr",
            ],
            "vs" => &[
                "vs_valid_signature",
                "vs_wrong_digest_or_addr_false",
                "vs_tampered_signature_false",
                "vs_crossed_pubkey_false",
                "vs_hash_bool",
                "vs_addr_bool",
                "vs_sign_short",
                "vs_sign_oversized",
            ],
            "hash" => &["hash_blake2_digests", "hash_sha2_prefix_u32"],
            _ => &[],
        };
        let all = self.probes();
        let mut body = String::new();
        for n in names {
            let probe = all
                .iter()
                .find(|probe| probe.contains(&format!("ircode {n}(")))
                .unwrap_or_else(|| panic!("missing probe {n} in generated VmCrypto source"));
            body.push_str(probe);
            body.push('\n');
        }
        let cname = Self::group_name(group);
        let src = format!("use pragma 0.1.0\n\ncontract {cname} {{\n{body}}}\n");
        vec![make_contract_source(cname, &src)]
    }

    fn probes(&self) -> Vec<String> {
        let v = self;
        let mut p: Vec<String> = Vec::new();

        p.push(format!(
            "    function external ircode mr_identity_and_ordered_depth1() -> u64 {{\n        assert merkle_root(0, 0, {}, \"\", 0 as u64) == {}\n        assert merkle_root(1, 0, {}, \"\", 0 as u64) == {}\n        assert merkle_root(0, 0, {}, {}, 0 as u64) == {}\n        assert merkle_root(0, 0, {}, {}, 1 as u64) == {}\n        assert merkle_root(1, 0, {}, {}, 0 as u64) == {}\n        return 1\n    }}\n",
            esc(&v.a), esc(&v.a), esc(&v.a), esc(&v.a),
            esc(&v.a), esc(&v.b), v.mr_d1_sha_left,
            esc(&v.a), esc(&v.b), v.mr_d1_sha_right,
            esc(&v.a), esc(&v.b), v.mr_d1_kec_left,
        ));
        p.push(format!(
            "    function external ircode mr_sorted_pair_mode() -> u64 {{\n        assert merkle_root(0, 1, {}, {}, 0 as u64) == {}\n        assert merkle_root(0, 1, {}, {}, 0 as u64) == {}\n        assert merkle_root(0, 1, {}, {}, 0 as u64) != merkle_root(0, 0, {}, {}, 1 as u64)\n        assert merkle_root(1, 1, {}, {}, 0 as u64) != merkle_root(0, 1, {}, {}, 0 as u64)\n        return 1\n    }}\n",
            esc(&v.a), esc(&v.b), v.mr_d1_sorted,
            esc(&v.b), esc(&v.a), v.mr_d1_sorted,
            esc(&v.a), esc(&v.b), esc(&v.a), esc(&v.b),
            esc(&v.a), esc(&v.b), esc(&v.a), esc(&v.b),
        ));
        p.push(format!(
            "    function external ircode mr_depth3_bits() -> u64 {{\n        assert merkle_root(0, 0, {}, {}, 5 as u64) == {}\n        assert merkle_root(0, 0, {}, {}, 2 as u64) == {}\n        assert merkle_root(0, 0, {}, {}, 5 as u64) != merkle_root(0, 0, {}, {}, 2 as u64)\n        return 1\n    }}\n",
            esc(&v.a), esc(&v.sibs3), v.mr_d3_sha,
            esc(&v.a), esc(&v.sibs3), v.mr_d3_sha_alt,
            esc(&v.a), esc(&v.sibs3), esc(&v.a), esc(&v.sibs3),
        ));
        p.push(format!(
            "    function external ircode mr_depth32_boundary() -> u64 {{\n        assert merkle_root(0, 0, {}, {}, 0 as u64) == {}\n        assert merkle_root(0, 0, {}, {}, 4294967295 as u64) == {}\n        return 1\n    }}\n",
            esc(&v.a), v.sibs32, v.mr_d32_path0,
            esc(&v.a), v.sibs32, v.mr_d32_pathmax,
        ));

        p.push(format!(
            "    function external ircode mm_single_and_with_proof() -> u64 {{\n        assert merkle_multi_root(0, {}, \"\", {}) == {}\n        assert merkle_multi_root(0, {}, {}, {}) == {}\n        return 1\n    }}\n",
            v.leaf_l0, v.flags_empty, v.leaf_l0,
            v.leaf_l0, v.proof_p0, v.flags_zero_byte, v.mm_single_proof,
        ));
        p.push(format!(
            "    function external ircode mm_two_leaves_and_keccak() -> u64 {{\n        assert merkle_multi_root(0, {} ++ {}, \"\", {}) == {}\n        assert merkle_multi_root(0, {} ++ {}, \"\", {}) == {}\n        assert merkle_multi_root(1, {} ++ {}, \"\", {}) == {}\n        return 1\n    }}\n",
            v.leaf_l0, v.leaf_l1, v.flags_one, v.mm_two_leaves,
            v.leaf_l1, v.leaf_l0, v.flags_one, v.mm_two_leaves,
            v.leaf_l0, v.leaf_l1, v.flags_one, v.mm_two_leaves_kec,
        ));
        p.push(format!(
            "    function external ircode mm_three_one_flag_orders() -> u64 {{\n        assert merkle_multi_root(0, {} ++ {} ++ {}, {}, {}) == {}\n        assert merkle_multi_root(0, {} ++ {} ++ {}, {}, {}) == {}\n        assert merkle_multi_root(0, {} ++ {} ++ {}, {}, {}) == {}\n        return 1\n    }}\n",
            v.leaf_l0, v.leaf_l1, v.leaf_l2, v.proof_p0, v.flags_011, v.mm_31_flags011,
            v.leaf_l0, v.leaf_l1, v.leaf_l2, v.proof_p0, v.flags_101, v.mm_31_flags101,
            v.leaf_l0, v.leaf_l1, v.leaf_l2, v.proof_p0, v.flags_110, v.mm_31_flags110,
        ));
        p.push(format!(
            "    function external ircode mm_balanced4_and_2plus2() -> u64 {{\n        assert merkle_multi_root(0, {} ++ {} ++ {} ++ {}, \"\", {}) == {}\n        assert merkle_multi_root(0, {} ++ {}, {} ++ {}, {}) == {}\n        assert merkle_multi_root(0, {} ++ {}, {} ++ {}, {}) == {}\n        return 1\n    }}\n",
            v.leaf_l0, v.leaf_l1, v.leaf_l2, v.leaf_l3, v.flags_111, v.mm_4_balanced,
            v.leaf_l0, v.leaf_l1, v.proof_p0, v.proof_p1, v.flags_100, v.mm_22_a,
            v.leaf_l0, v.leaf_l1, v.proof_p0, v.proof_p1, v.flags_010, v.mm_22_b,
        ));
        p.push(format!(
            "    function external ircode mm_extremes32() -> u64 {{\n        assert merkle_multi_root(0, {}, {}, {}) == {}\n        assert merkle_multi_root(0, {}, \"\", {}) == {}\n        return 1\n    }}\n",
            esc(&v.a), v.proof31, v.flags4_zero, v.mm_chain32,
            v.leaves32, v.flags4_all, v.mm_full32,
        ));

        p.push(format!(
            "    function external ircode bm_forward_and_reverse() -> u64 {{\n        var f = bitmap_find({}, 0 as u64, 16 as u64, 1, false)\n        assert item_get(f, 0) == {}\n        assert (item_get(f, 1) as u64) == {}\n        var r = bitmap_find({}, 0 as u64, 16 as u64, 1, true)\n        assert item_get(r, 0) == {}\n        assert (item_get(r, 1) as u64) == {}\n        return 1\n    }}\n",
            v.bm_a, boollit(v.bm_fwd.0), v.bm_fwd.1,
            v.bm_a, boollit(v.bm_rev.0), v.bm_rev.1,
        ));
        p.push(format!(
            "    function external ircode bm_target_zero() -> u64 {{\n        var z = bitmap_find({}, 0 as u64, 16 as u64, 0, false)\n        assert item_get(z, 0) == {}\n        assert (item_get(z, 1) as u64) == {}\n        var none = bitmap_find({}, 0 as u64, 8 as u64, 0, false)\n        assert item_get(none, 0) == false\n        assert (item_get(none, 1) as u64) == 0\n        return 1\n    }}\n",
            v.bm_b, boollit(v.bm_zerofwd.0), v.bm_zerofwd.1, v.bm_b,
        ));
        p.push(format!(
            "    function external ircode bm_windows() -> u64 {{\n        var f3 = bitmap_find({}, 3 as u64, 5 as u64, 1, false)\n        assert item_get(f3, 0) == {}\n        assert (item_get(f3, 1) as u64) == {}\n        var r4 = bitmap_find({}, 3 as u64, 5 as u64, 1, true)\n        assert (item_get(r4, 1) as u64) == {}\n        var out = bitmap_find({}, 0 as u64, 4 as u64, 1, false)\n        assert item_get(out, 0) == {}\n        var inn = bitmap_find({}, 4 as u64, 5 as u64, 1, false)\n        assert (item_get(inn, 1) as u64) == {}\n        return 1\n    }}\n",
            v.bm_ff, boollit(v.bm_win35.0), v.bm_win35.1,
            v.bm_ff, v.bm_win35r.1,
            v.bm_bit4, boollit(v.bm_bit4out.0),
            v.bm_bit4, v.bm_bit4in.1,
        ));
        p.push(format!(
            "    function external ircode bm_boundaries_and_empty() -> u64 {{\n        var e = bitmap_find({}, 0 as u64, 0 as u64, 1, false)\n        assert item_get(e, 0) == false\n        assert (item_get(e, 1) as u64) == 0\n        var z = bitmap_find({}, 0 as u64, 8 as u64, 0, true)\n        assert (item_get(z, 1) as u64) == 7\n        var same = bitmap_find({}, 4 as u64, 4 as u64, 1, false)\n        assert item_get(same, 0) == false\n        return 1\n    }}\n",
            v.bm_empty, v.bm_zero, v.bm_ff,
        ));
        p.push(format!(
            "    function external ircode bm_small_literals_coerce() -> u64 {{\n        var f = bitmap_find({}, 0, 16, 1, false)\n        var g = bitmap_find({}, 0 as u64, 16 as u64, 1, false)\n        assert item_get(f, 0) == item_get(g, 0)\n        assert item_get(f, 1) == item_get(g, 1)\n        assert merkle_root(0, 0, {}, {}, 0) == {}\n        return 1\n    }}\n",
            v.bm_a, v.bm_a,
            esc(&v.a), esc(&v.b), v.mr_d1_sha_left,
        ));

        p.push(format!(
            "    function external ircode p256_valid_signature() -> u64 {{\n        assert p256_verify({}, {}, {}) == true\n        assert p256_verify(sha2(\"hacd-vm-crypto-p256-other\"), {}, {}) == false\n        return 1\n    }}\n",
            v.p256_digest, v.p256_sig, v.p256_pk, v.p256_sig, v.p256_pk,
        ));
        p.push(format!(
            "    function external ircode p256_invalid_encodings_answer_false() -> u64 {{\n        assert p256_verify({}, {}, {}) == false\n        assert p256_verify({}, {}, {}) == false\n        assert p256_verify({}, {}, {}) == {}\n        return 1\n    }}\n",
            v.p256_digest, esc(&[0u8; 64]), v.p256_pk,
            v.p256_digest, v.p256_sig, esc(&[0u8; 64]),
            v.p256_digest, v.p256_malleated, v.p256_pk, v.p256_malleated_result,
        ));

        for (id, outcome) in &v.secp_results {
            match outcome {
                RecoverOutcome::Key(k) => p.push(format!(
                    "    function external ircode secp_recover_id{}() -> u64 {{\n        var pk = secp256k1_recover({}, {}, {})\n        assert pk == {}\n        assert size(pk) == 65\n        return 1\n    }}\n",
                    id, v.secp_digest, v.secp_sig, id, esc(k),
                )),
                RecoverOutcome::Fault(_) => p.push(format!(
                    "    function external ircode secp_recover_id{}() -> u64 {{\n        var pk = secp256k1_recover({}, {}, {})\n        assert pk == pk\n        return 1\n    }}\n",
                    id, v.secp_digest, v.secp_sig, id,
                )),
            }
        }
        match &v.secp_other_outcome {
            RecoverOutcome::Key(k) => p.push(format!(
                "    function external ircode secp_other_signature() -> u64 {{\n        assert secp256k1_recover({}, {}, {}) == {}\n        assert secp256k1_recover({}, {}, 0) != {}\n        return 1\n    }}\n",
                v.secp_digest, v.secp_other_sig, v.secp_other_rid, esc(k),
                v.secp_digest, v.secp_sig, esc(k),
            )),
            RecoverOutcome::Fault(_) => p.push(format!(
                "    function external ircode secp_other_signature() -> u64 {{\n        var pk = secp256k1_recover({}, {}, {})\n        assert pk == pk\n        return 1\n    }}\n",
                v.secp_digest, v.secp_other_sig, v.secp_other_rid,
            )),
        }

        p.push(format!(
            "    function external ircode vs_valid_signature() -> u64 {{\n        assert verify_signature(sha2(\"hacd-vm-crypto-vs-digest\"), {}, {}) == true\n        return 1\n    }}\n",
            v.vs_signer_addr, v.vs_sign,
        ));
        p.push(format!(
            "    function external ircode vs_wrong_digest_or_addr_false() -> u64 {{\n        assert verify_signature(sha2(\"hacd-vm-crypto-vs-other\"), {}, {}) == false\n        assert verify_signature(sha2(\"hacd-vm-crypto-vs-digest\"), {}, {}) == false\n        return 1\n    }}\n",
            v.vs_signer_addr, v.vs_sign, v.vs_other_addr, v.vs_sign,
        ));
        p.push(format!(
            "    function external ircode vs_tampered_signature_false() -> u64 {{\n        assert verify_signature(sha2(\"hacd-vm-crypto-vs-digest\"), {}, {}) == false\n        return 1\n    }}\n",
            v.vs_signer_addr, v.vs_sign_tampered,
        ));
        p.push(format!(
            "    function external ircode vs_crossed_pubkey_false() -> u64 {{\n        assert verify_signature(sha2(\"hacd-vm-crypto-vs-digest\"), {}, {}) == false\n        return 1\n    }}\n",
            v.vs_signer_addr, v.vs_sign_crossed,
        ));

        p.push(format!(
            "    function external ircode hash_blake2_digests() -> u64 {{\n        assert blake2s256(\"hacd-vm-crypto-hash-msg\") == {}\n        assert blake2b256(\"hacd-vm-crypto-hash-msg\") == {}\n        assert size(blake2s256(\"hacd-vm-crypto-hash-msg\")) == 32\n        assert blake2s256(\"hacd-vm-crypto-hash-msg\") != blake2b256(\"hacd-vm-crypto-hash-msg\")\n        assert blake2s256(\"other\") != {}\n        return 1\n    }}\n",
            v.h_b2s, v.h_b2b, v.h_b2s,
        ));
        p.push(format!(
            "    function external ircode hash_sha2_prefix_u32() -> u64 {{\n        var d = sha2(\"hacd-vm-crypto-hash-msg\")\n        assert sha2_prefix_u32(\"hacd-vm-crypto-hash-msg\") == ({} as u32)\n        assert (buf_u32(d, 0 as u64) as u32) == sha2_prefix_u32(\"hacd-vm-crypto-hash-msg\")\n        assert sha2_prefix_u160(\"hacd-vm-crypto-hash-msg\") == {}\n        assert sha2_prefix_u32(\"other\") != ({} as u32)\n        return 1\n    }}\n",
            v.h_pre_u32, v.h_pre_u160, v.h_pre_u32,
        ));

        let mut neg = |name: &str, expr: &str| {
            p.push(format!(
                "    function external ircode {}() -> u64 {{\n        var r = {}\n        assert r == r\n        return 1\n    }}\n",
                name, expr
            ));
        };

        neg(
            "mr_bad_kind",
            &format!("merkle_root(2, 0, {}, {}, 0 as u64)", esc(&v.a), esc(&v.b)),
        );
        neg(
            "mr_bad_pair",
            &format!("merkle_root(0, 2, {}, {}, 0 as u64)", esc(&v.a), esc(&v.b)),
        );
        neg(
            "mr_short_leaf",
            &format!(
                "merkle_root(0, 0, {}, {}, 0 as u64)",
                esc(&v.a[..31]),
                esc(&v.b)
            ),
        );
        neg(
            "mr_long_leaf",
            &format!(
                "merkle_root(0, 0, {}, {}, 0 as u64)",
                esc(&[0x11u8; 33]),
                esc(&v.b)
            ),
        );
        neg(
            "mr_bad_sibs",
            &format!(
                "merkle_root(0, 0, {}, {}, 0 as u64)",
                esc(&v.a),
                esc(&[0u8; 33])
            ),
        );
        neg(
            "mr_depth33",
            &format!(
                "merkle_root(0, 0, {}, {}, 0 as u64)",
                esc(&v.a),
                fit_nodes(&(0..33u8).map(node).collect::<Vec<_>>())
            ),
        );
        neg(
            "mr_path_pair0",
            &format!("merkle_root(0, 0, {}, {}, 2 as u64)", esc(&v.a), esc(&v.b)),
        );
        neg(
            "mr_path_pair1",
            &format!("merkle_root(0, 1, {}, {}, 1 as u64)", esc(&v.a), esc(&v.b)),
        );
        neg(
            "mr_kind_bool",
            &format!(
                "merkle_root(true, 0, {}, {}, 0 as u64)",
                esc(&v.a),
                esc(&v.b)
            ),
        );
        neg(
            "mr_kind_300",
            &format!(
                "merkle_root(300 as u16, 0, {}, {}, 0 as u64)",
                esc(&v.a),
                esc(&v.b)
            ),
        );
        neg(
            "mr_leaf_addr",
            &format!("merkle_root(0, 0, tx_main_addr(), {}, 0 as u64)", esc(&v.b)),
        );
        neg(
            "mr_sibs_bool",
            &format!("merkle_root(0, 0, {}, true, 0 as u64)", esc(&v.a)),
        );
        neg(
            "mr_path_bytes",
            &format!("merkle_root(0, 0, {}, {}, \"x\")", esc(&v.a), esc(&v.b)),
        );

        neg(
            "mm_bad_kind",
            &format!(
                "merkle_multi_root(2, {}, {}, {})",
                v.leaf_l0, v.proof_p0, v.flags_empty
            ),
        );
        neg(
            "mm_no_leaves",
            &format!(
                "merkle_multi_root(0, \"\", {}, {})",
                v.proof_p0, v.flags_empty
            ),
        );
        neg(
            "mm_leaves_len",
            &format!(
                "merkle_multi_root(0, {}, {}, {})",
                esc(&[0u8; 33]),
                v.proof_p0,
                v.flags_empty
            ),
        );
        neg(
            "mm_proof_len",
            &format!(
                "merkle_multi_root(0, {}, {}, {})",
                v.leaf_l0,
                esc(&[0u8; 33]),
                v.flags_empty
            ),
        );
        neg(
            "mm_exceeds",
            &format!(
                "merkle_multi_root(0, {}, \"\", {})",
                fit_nodes(&(0..33u8).map(node).collect::<Vec<_>>()),
                esc(&[0u8; 5])
            ),
        );
        neg(
            "mm_flags_len_short",
            &format!(
                "merkle_multi_root(0, {} ++ {} ++ {} ++ {}, \"\", {})",
                v.leaf_l0, v.leaf_l1, v.leaf_l2, v.leaf_l3, v.flags_empty
            ),
        );
        neg(
            "mm_flags_len_long",
            &format!(
                "merkle_multi_root(0, {} ++ {}, \"\", {})",
                v.leaf_l0, v.leaf_l1, v.flags_len_two
            ),
        );
        neg(
            "mm_flags_pad",
            &format!(
                "merkle_multi_root(0, {} ++ {}, \"\", {})",
                v.leaf_l0, v.leaf_l1, v.flags_pad
            ),
        );
        neg(
            "mm_proof_exhaust",
            &format!(
                "merkle_multi_root(0, {} ++ {}, \"\", {})",
                v.leaf_l0, v.leaf_l1, v.flags0
            ),
        );
        neg(
            "mm_flag_exhaust",
            &format!(
                "merkle_multi_root(0, {}, {}, {})",
                v.leaf_l0, v.proof_p0, v.flags_one
            ),
        );
        neg(
            "mm_leaves_bool",
            &format!(
                "merkle_multi_root(0, true, {}, {})",
                v.proof_p0, v.flags_empty
            ),
        );
        neg(
            "mm_flags_addr",
            &format!(
                "merkle_multi_root(0, {}, {}, tx_main_addr())",
                v.leaf_l0, v.proof_p0
            ),
        );

        neg(
            "bm_start_gt_end",
            &format!("bitmap_find({}, 5 as u64, 3 as u64, 1, false)", v.bm_ff),
        );
        neg(
            "bm_end_overflow",
            &format!("bitmap_find({}, 0 as u64, 9 as u64, 1, false)", v.bm_ff),
        );
        neg(
            "bm_target_2",
            &format!("bitmap_find({}, 0 as u64, 8 as u64, 2, false)", v.bm_ff),
        );
        neg(
            "bm_reverse_u8",
            &format!("bitmap_find({}, 0 as u64, 8 as u64, 1, 0)", v.bm_ff),
        );
        neg(
            "bm_bitmap_bool",
            "bitmap_find(true, 0 as u64, 8 as u64, 1, false)",
        );
        neg(
            "bm_start_bool",
            &format!("bitmap_find({}, true, 8 as u64, 1, false)", v.bm_ff),
        );
        neg(
            "bm_end_bytes",
            &format!("bitmap_find({}, 0 as u64, \"x\", 1, false)", v.bm_ff),
        );
        neg(
            "bm_target_addr",
            &format!(
                "bitmap_find({}, 0 as u64, 8 as u64, tx_main_addr(), false)",
                v.bm_ff
            ),
        );

        neg(
            "p256_digest_len",
            &format!(
                "p256_verify({}, {}, {})",
                esc(&[7u8; 31]),
                v.p256_sig,
                v.p256_pk
            ),
        );
        neg(
            "p256_sig_len",
            &format!(
                "p256_verify({}, {}, {})",
                v.p256_digest,
                esc(&[0u8; 63]),
                v.p256_pk
            ),
        );
        neg(
            "p256_pk_len",
            &format!(
                "p256_verify({}, {}, {})",
                v.p256_digest,
                v.p256_sig,
                esc(&[0u8; 65])
            ),
        );
        neg(
            "p256_digest_bool",
            &format!("p256_verify(true, {}, {})", v.p256_sig, v.p256_pk),
        );
        neg(
            "p256_pk_addr",
            &format!(
                "p256_verify({}, {}, tx_main_addr())",
                v.p256_digest, v.p256_sig
            ),
        );

        neg(
            "secp_digest_len",
            &format!("secp256k1_recover({}, {}, 0)", esc(&[0u8; 31]), v.secp_sig),
        );
        neg(
            "secp_sig_len",
            &format!(
                "secp256k1_recover({}, {}, 0)",
                v.secp_digest,
                esc(&[0u8; 65])
            ),
        );
        neg(
            "secp_zero_sig",
            &format!(
                "secp256k1_recover({}, {}, 0)",
                v.secp_digest,
                esc(&[0u8; 64])
            ),
        );
        neg(
            "secp_recid_4",
            &format!("secp256k1_recover({}, {}, 4)", v.secp_digest, v.secp_sig),
        );
        neg(
            "secp_recid_bool",
            &format!("secp256k1_recover({}, {}, true)", v.secp_digest, v.secp_sig),
        );
        neg(
            "secp_digest_addr",
            &format!("secp256k1_recover(tx_main_addr(), {}, 0)", v.secp_sig),
        );

        neg(
            "vs_hash_bool",
            &format!(
                "verify_signature(true, {}, {})",
                v.vs_signer_addr, v.vs_sign
            ),
        );
        neg(
            "vs_addr_bool",
            &format!(
                "verify_signature(sha2(\"hacd-vm-crypto-vs-digest\"), true, {})",
                v.vs_sign
            ),
        );
        neg(
            "vs_sign_short",
            &format!(
                "verify_signature(sha2(\"hacd-vm-crypto-vs-digest\"), {}, {})",
                v.vs_signer_addr,
                esc(&[0u8; 96])
            ),
        );
        neg(
            "vs_sign_oversized",
            &format!(
                "verify_signature(sha2(\"hacd-vm-crypto-vs-digest\"), {}, {})",
                v.vs_signer_addr,
                esc(&[0u8; 98])
            ),
        );
        p
    }
}

fn boollit(b: bool) -> &'static str {
    if b { "true" } else { "false" }
}

pub fn register(registry: &mut TestRegistry) {
    let v = vectors();
    let group_of = |id: &str| -> &'static str {
        match id {
            "VMS.10.4" => "mrd32",
            "VMS.11.5" => "mmx",
            i if i.starts_with("VMS.10.") => "mr",
            i if i.starts_with("VMS.11.") => "mm",
            i if i.starts_with("VMS.12.") => "bm",
            i if i.starts_with("VMS.13.") => "p256",
            i if i.starts_with("VMS.14.") => "secp",
            i if i.starts_with("VMS.16.") => "vs",
            i if i.starts_with("VMS.17.") => "hash",
            _ => "mr",
        }
    };
    let cname = |id: &str| Vectors::group_name(group_of(id));
    let sources = |id: &str| v.group_src(group_of(id));

    let positives: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.10.1",
            "merkle_root identity and ordered depth-1",
            "depth 0 returns the leaf for both hash kinds; path bit 0/1 selects left/right and the fold equals the pinned sha256/keccak value",
            "mr_identity_and_ordered_depth1",
        ),
        (
            "VMS.10.2",
            "merkle_root sorted pairing",
            "pair_mode 1 sorts the pair (order independent) and differs from ordered pairing; keccak differs from sha256",
            "mr_sorted_pair_mode",
        ),
        (
            "VMS.10.3",
            "merkle_root depth-3 path bits",
            "path bits 101 vs 010 fold to the two pinned different roots at depth 3",
            "mr_depth3_bits",
        ),
        (
            "VMS.10.4",
            "merkle_root depth-32 boundary",
            "the maximum proof depth 32 folds correctly for path 0 and the full 32-bit path",
            "mr_depth32_boundary",
        ),
        (
            "VMS.11.1",
            "merkle_multi_root single leaf and with proof",
            "one leaf answers itself; one leaf plus one proof (flag 0) returns the pinned sorted pair fold",
            "mm_single_and_with_proof",
        ),
        (
            "VMS.11.2",
            "merkle_multi_root two leaves flag",
            "flag 1 merges the two leaves; swapping input order changes nothing (sorted pairing); keccak differs",
            "mm_two_leaves_and_keccak",
        ),
        (
            "VMS.11.3",
            "merkle_multi_root three leaves one proof",
            "flag words 011/101/110 produce the three distinct pinned fold orders",
            "mm_three_one_flag_orders",
        ),
        (
            "VMS.11.4",
            "merkle_multi_root balanced four and 2+2 streams",
            "a balanced four-leaf tree and both proof-consuming flag layouts pin exact roots",
            "mm_balanced4_and_2plus2",
        ),
        (
            "VMS.11.5",
            "merkle_multi_root 32-node extremes",
            "one leaf against a 31-node proof stream, and 32 leaves with every op flagged, both fold to the pinned roots",
            "mm_extremes32",
        ),
        (
            "VMS.12.1",
            "bitmap_find forward and reverse",
            "bitmap 0x81 0x80: first set bit is 0, reverse answers 15; both tuple items pinned",
            "bm_forward_and_reverse",
        ),
        (
            "VMS.12.2",
            "bitmap_find target 0",
            "the zero of 0xFF 0x7F sits at bit 15; an all-ones window answers not-found at index 0",
            "bm_target_zero",
        ),
        (
            "VMS.12.3",
            "bitmap_find windows mask",
            "window [3,5) of 0xFF reports 3 forward and 4 reverse; bit 4 of 0x10 is outside [0,4) and inside [4,5)",
            "bm_windows",
        ),
        (
            "VMS.12.4",
            "bitmap_find boundaries and empty",
            "an empty bitmap answers not-found (not a fault); a zero bitmap reverse finds bit 7; start==end is not-found",
            "bm_boundaries_and_empty",
        ),
        (
            "VMS.12.5",
            "bitmap_find small uint literals coerce",
            "plain integer literals and explicit `as u64` casts select the same bit, and a bare path literal folds like the u64 cast",
            "bm_small_literals_coerce",
        ),
        (
            "VMS.13.1",
            "p256_verify valid signature and wrong digest",
            "the P-256 prehash signature verifies true; the same signature over a different digest is false",
            "p256_valid_signature",
        ),
        (
            "VMS.13.2",
            "p256_verify malformed inputs answer false",
            "an all-zero signature and an off-curve public key are false (not faults); the malleated n-s signature follows the pinned outcome",
            "p256_invalid_encodings_answer_false",
        ),
    ];
    for (id, name, description, function) in positives {
        let mut steps = deploy_steps(cname(id), &format!("Deploy {}", cname(id)));
        steps.extend(assert_returns_one(cname(id), function, description));
        register_success(registry, id, name, description, sources(id), steps);
    }

    let mut secp_cases: Vec<(String, String, String, String)> = Vec::new();
    for (id, outcome) in &v.secp_results {
        let probe = format!("secp_recover_id{id}");
        match outcome {
            RecoverOutcome::Key(k) => secp_cases.push((
                format!("VMS.14.{id}"),
                format!("secp256k1_recover with id {id}"),
                format!(
                    "recovery id {id} reproduces the pinned uncompressed key {}",
                    hex_of(k)
                ),
                probe,
            )),
            RecoverOutcome::Fault(msg) => secp_cases.push((
                format!("VMS.14.{id}"),
                format!("secp256k1_recover id {id} rejected"),
                format!("recovery id {id} faults: {msg}"),
                probe,
            )),
        }
    }
    for (id, name, description, probe) in &secp_cases {
        let is_positive = !name.contains("rejected");
        let mut steps = deploy_steps(cname(id), &format!("Deploy {}", cname(id)));
        if is_positive {
            steps.extend(assert_returns_one(cname(id), probe, description));
            register_success(registry, id, name, description, sources(id), steps);
        } else {
            steps.push(sandbox_step(cname(id), probe, description));
            register_revert(
                registry,
                id,
                name,
                description,
                sources(id),
                steps,
                "NativeFuncError(601): secp256k1_recover invalid signature or recovery id",
            );
        }
    }

    match &v.secp_other_outcome {
        RecoverOutcome::Key(_) => {
            let mut steps = deploy_steps(cname("VMS.14.5"), "Deploy VmSecp");
            steps.extend(assert_returns_one(
                cname("VMS.14.5"),
                "secp_other_signature",
                "a signature made for a different digest recovers a different, pinned key",
            ));
            register_success(
                registry,
                "VMS.14.5",
                "secp256k1_recover cross-digest recovers other key",
                "a signature made for another digest never yields the true key and its own recovery is pinned",
                sources("VMS.14.5"),
                steps,
            );
        }
        RecoverOutcome::Fault(_) => {
            let mut steps = deploy_steps(cname("VMS.14.5"), "Deploy VmSecp");
            steps.push(sandbox_step(
                cname("VMS.14.5"),
                "secp_other_signature",
                "a signature made for a different digest does not recover at all",
            ));
            register_revert(
                registry,
                "VMS.14.5",
                "secp256k1_recover cross-digest rejected",
                "a signature made for another digest never yields any public key over this digest",
                sources("VMS.14.5"),
                steps,
                "NativeFuncError(601): secp256k1_recover invalid signature or recovery id",
            );
        }
    }

    let reverts: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.10.5",
            "merkle_root hash_kind 2 rejected",
            "mr_bad_kind",
            "NativeFuncError(601): merkle_root invalid hash_kind 2",
        ),
        (
            "VMS.10.6",
            "merkle_root pair_mode 2 rejected",
            "mr_bad_pair",
            "NativeFuncError(601): merkle_root invalid pair_mode 2",
        ),
        (
            "VMS.10.7",
            "merkle_root short leaf rejected",
            "mr_short_leaf",
            "NativeFuncError(601): merkle_root leaf must be 32 bytes",
        ),
        (
            "VMS.10.8",
            "merkle_root long leaf rejected",
            "mr_long_leaf",
            "NativeFuncError(601): merkle_root leaf must be 32 bytes",
        ),
        (
            "VMS.10.9",
            "merkle_root unaligned siblings rejected",
            "mr_bad_sibs",
            "NativeFuncError(601): merkle_root siblings length must be a multiple of 32",
        ),
        (
            "VMS.10.10",
            "merkle_root depth 33 rejected",
            "mr_depth33",
            "NativeFuncError(601): merkle_root depth exceeds 32",
        ),
        (
            "VMS.10.11",
            "merkle_root ordered path beyond proof",
            "mr_path_pair0",
            "NativeFuncError(601): merkle_root path has bits outside the proof",
        ),
        (
            "VMS.10.12",
            "merkle_root sorted path must be zero",
            "mr_path_pair1",
            "NativeFuncError(601): merkle_root path has bits outside the proof",
        ),
        (
            "VMS.10.13",
            "merkle_root bool hash_kind rejected",
            "mr_kind_bool",
            "NativeFuncError(601): native func 'merkle_root' requires hash_kind uint convertible to u8",
        ),
        (
            "VMS.10.14",
            "merkle_root u16 hash_kind 300 rejected",
            "mr_kind_300",
            "NativeFuncError(601): native func 'merkle_root' requires hash_kind uint convertible to u8",
        ),
        (
            "VMS.10.15",
            "merkle_root address as leaf rejected",
            "mr_leaf_addr",
            "NativeFuncError(601): native func 'merkle_root' requires leaf bytes argument",
        ),
        (
            "VMS.10.16",
            "merkle_root bool siblings rejected",
            "mr_sibs_bool",
            "NativeFuncError(601): native func 'merkle_root' requires siblings bytes argument",
        ),
        (
            "VMS.10.17",
            "merkle_root bytes path rejected",
            "mr_path_bytes",
            "NativeFuncError(601): native func 'merkle_root' requires path uint convertible to u64",
        ),
        (
            "VMS.11.6",
            "merkle_multi_root hash_kind 2 rejected",
            "mm_bad_kind",
            "NativeFuncError(601): merkle_multi_root invalid hash_kind 2",
        ),
        (
            "VMS.11.7",
            "merkle_multi_root empty leaves rejected",
            "mm_no_leaves",
            "NativeFuncError(601): merkle_multi_root requires at least one leaf",
        ),
        (
            "VMS.11.8",
            "merkle_multi_root unaligned leaves rejected",
            "mm_leaves_len",
            "NativeFuncError(601): merkle_multi_root leaves length must be a multiple of 32",
        ),
        (
            "VMS.11.9",
            "merkle_multi_root unaligned proof rejected",
            "mm_proof_len",
            "NativeFuncError(601): merkle_multi_root proof length must be a multiple of 32",
        ),
        (
            "VMS.11.10",
            "merkle_multi_root 33 nodes rejected",
            "mm_exceeds",
            "NativeFuncError(601): merkle_multi_root leaves plus proof exceeds 32 nodes",
        ),
        (
            "VMS.11.11",
            "merkle_multi_root missing flags rejected",
            "mm_flags_len_short",
            "NativeFuncError(601): merkle_multi_root flags length must be 1",
        ),
        (
            "VMS.11.12",
            "merkle_multi_root oversized flags rejected",
            "mm_flags_len_long",
            "NativeFuncError(601): merkle_multi_root flags length must be 1",
        ),
        (
            "VMS.11.13",
            "merkle_multi_root padded flag bits rejected",
            "mm_flags_pad",
            "NativeFuncError(601): merkle_multi_root flags has nonzero unused bits",
        ),
        (
            "VMS.11.14",
            "merkle_multi_root proof exhausted",
            "mm_proof_exhaust",
            "NativeFuncError(601): merkle_multi_root proof exhausted",
        ),
        (
            "VMS.11.15",
            "merkle_multi_root flagged node missing",
            "mm_flag_exhaust",
            "NativeFuncError(601): merkle_multi_root queue exhausted for flagged node",
        ),
        (
            "VMS.11.16",
            "merkle_multi_root bool leaves rejected",
            "mm_leaves_bool",
            "NativeFuncError(601): native func 'merkle_multi_root' requires leaves bytes argument",
        ),
        (
            "VMS.11.17",
            "merkle_multi_root address flags rejected",
            "mm_flags_addr",
            "NativeFuncError(601): native func 'merkle_multi_root' requires flags bytes argument",
        ),
        (
            "VMS.12.6",
            "bitmap_find start above end",
            "bm_start_gt_end",
            "NativeFuncError(601): bitmap_find range must satisfy start <= end <= bitmap bits",
        ),
        (
            "VMS.12.7",
            "bitmap_find end past the bitmap",
            "bm_end_overflow",
            "NativeFuncError(601): bitmap_find range must satisfy start <= end <= bitmap bits",
        ),
        (
            "VMS.12.8",
            "bitmap_find target 2 rejected",
            "bm_target_2",
            "NativeFuncError(601): bitmap_find target must be 0 or 1",
        ),
        (
            "VMS.12.9",
            "bitmap_find reverse must be bool",
            "bm_reverse_u8",
            "NativeFuncError(601): bitmap_find reverse must be bool",
        ),
        (
            "VMS.12.10",
            "bitmap_find bool bitmap rejected",
            "bm_bitmap_bool",
            "NativeFuncError(601): native func 'bitmap_find' requires bitmap bytes argument",
        ),
        (
            "VMS.12.11",
            "bitmap_find bool start rejected",
            "bm_start_bool",
            "NativeFuncError(601): native func 'bitmap_find' requires start uint convertible to u64",
        ),
        (
            "VMS.12.12",
            "bitmap_find bytes end rejected",
            "bm_end_bytes",
            "NativeFuncError(601): native func 'bitmap_find' requires end uint convertible to u64",
        ),
        (
            "VMS.12.13",
            "bitmap_find address target rejected",
            "bm_target_addr",
            "NativeFuncError(601): native func 'bitmap_find' requires target uint convertible to u8",
        ),
        (
            "VMS.13.3",
            "p256_verify short digest",
            "p256_digest_len",
            "NativeFuncError(601): p256_verify digest must be 32 bytes",
        ),
        (
            "VMS.13.4",
            "p256_verify short signature",
            "p256_sig_len",
            "NativeFuncError(601): p256_verify signature must be 64 bytes",
        ),
        (
            "VMS.13.5",
            "p256_verify oversized public key",
            "p256_pk_len",
            "NativeFuncError(601): p256_verify public_key must be 64 bytes",
        ),
        (
            "VMS.13.6",
            "p256_verify bool digest",
            "p256_digest_bool",
            "NativeFuncError(601): native func 'p256_verify' requires digest bytes argument",
        ),
        (
            "VMS.13.7",
            "p256_verify address public key",
            "p256_pk_addr",
            "NativeFuncError(601): native func 'p256_verify' requires public_key bytes argument",
        ),
        (
            "VMS.14.6",
            "secp256k1_recover short digest",
            "secp_digest_len",
            "NativeFuncError(601): secp256k1_recover digest must be 32 bytes",
        ),
        (
            "VMS.14.7",
            "secp256k1_recover oversized signature",
            "secp_sig_len",
            "NativeFuncError(601): secp256k1_recover signature must be 64 bytes",
        ),
        (
            "VMS.14.8",
            "secp256k1_recover zero signature",
            "secp_zero_sig",
            "NativeFuncError(601): secp256k1_recover invalid signature or recovery id",
        ),
        (
            "VMS.14.9",
            "secp256k1_recover id 4 rejected",
            "secp_recid_4",
            "NativeFuncError(601): secp256k1_recover invalid signature or recovery id",
        ),
        (
            "VMS.14.10",
            "secp256k1_recover bool recovery id",
            "secp_recid_bool",
            "NativeFuncError(601): native func 'secp256k1_recover' requires recovery_id uint convertible to u8",
        ),
        (
            "VMS.14.11",
            "secp256k1_recover address digest",
            "secp_digest_addr",
            "NativeFuncError(601): native func 'secp256k1_recover' requires digest bytes argument",
        ),
    ];
    for (id, name, function, expected) in reverts {
        let mut steps = deploy_steps(cname(id), &format!("Deploy {}", cname(id)));
        steps.push(sandbox_step(cname(id), function, name));
        register_revert(registry, id, name, name, sources(id), steps, expected);
    }

    let vs_positives: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.16.1",
            "verify_signature valid signer pair",
            "the tx-style Sign over a 32-byte digest verifies true for the signer's own address",
            "vs_valid_signature",
        ),
        (
            "VMS.16.2",
            "verify_signature wrong digest or address",
            "the same Sign is false over a different digest and false for a different address",
            "vs_wrong_digest_or_addr_false",
        ),
        (
            "VMS.16.3",
            "verify_signature tampered signature",
            "a one-bit-flipped signature stays parseable but answers false",
            "vs_tampered_signature_false",
        ),
        (
            "VMS.16.4",
            "verify_signature crossed public key",
            "another key's signature under the signer's public key answers false",
            "vs_crossed_pubkey_false",
        ),
    ];
    for (id, name, description, function) in vs_positives {
        let mut steps = deploy_steps(cname(id), &format!("Deploy {}", cname(id)));
        steps.extend(assert_returns_one(cname(id), function, description));
        register_success(registry, id, name, description, sources(id), steps);
    }

    let vs_reverts: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.16.5",
            "verify_signature bool hash rejected",
            "vs_hash_bool",
            "NativeFuncError(601): native func 'verify_signature' requires hash bytes argument",
        ),
        (
            "VMS.16.6",
            "verify_signature bool address rejected",
            "vs_addr_bool",
            "NativeFuncError(601): native func 'verify_signature' requires address address argument",
        ),
        (
            "VMS.16.7",
            "verify_signature truncated Sign rejected",
            "vs_sign_short",
            "NativeFuncError(601): buffer too short for Fixed<64>",
        ),
        (
            "VMS.16.8",
            "verify_signature oversized Sign rejected",
            "vs_sign_oversized",
            "NativeFuncError(601): call verify_signature sign parse length mismatch: used 97, total 98",
        ),
    ];
    for (id, name, function, expected) in vs_reverts {
        let mut steps = deploy_steps(cname(id), &format!("Deploy {}", cname(id)));
        steps.push(sandbox_step(cname(id), function, name));
        register_revert(registry, id, name, name, sources(id), steps, expected);
    }

    let hash_positives: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.17.1",
            "blake2 digests match the reference",
            "blake2s256 and blake2b256 answer their pinned reference digests and differ from each other",
            "hash_blake2_digests",
        ),
        (
            "VMS.17.2",
            "sha2_prefix_u32 agrees with the digest",
            "sha2_prefix_u32 equals the big-endian head of sha2 (cross-checked through buf_u32) and sha2_prefix_u160 the 20-byte head",
            "hash_sha2_prefix_u32",
        ),
    ];
    for (id, name, description, function) in hash_positives {
        let mut steps = deploy_steps(cname(id), &format!("Deploy {}", cname(id)));
        steps.extend(assert_returns_one(cname(id), function, description));
        register_success(registry, id, name, description, sources(id), steps);
    }

    register_maincall(registry, &v);
}

fn hex_of(b: &[u8; 65]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn register_maincall(registry: &mut TestRegistry, v: &Vectors) {
    let body = |description: &str, fit_body: String| TestStep::CallContractFitsh {
        description: description.to_string(),
        password: "123457".to_string(),
        fee: "1:248".to_string(),
        gas_max: 255,
        lib_bindings: vec![],
        fit_body,
    };

    let successes = vec![
        (
            "VMS.15.1",
            "merkle_root commits inside a real tx",
            "the depth-3 fold pinned by the reference runs inside a mined ContractMainCall",
            body(
                "MainCall merkle_root pinned fold",
                format!(
                    "var r = merkle_root(0, 0, {}, {}, 5 as u64)\nassert r == {}\nvar k = merkle_root(1, 1, {}, {}, 0 as u64)\nassert size(k) == 32\nreturn 0",
                    esc(&v.a),
                    esc(&v.sibs3),
                    v.mr_d3_sha.clone(),
                    esc(&v.a),
                    esc(&v.b)
                ),
            ),
        ),
        (
            "VMS.15.2",
            "merkle_multi_root commits inside a real tx",
            "the two-leaf flagged fold runs inside a mined ContractMainCall",
            body(
                "MainCall merkle_multi_root pinned fold",
                format!(
                    "var r = merkle_multi_root(0, {} ++ {}, \"\", {})\nassert r == {}\nreturn 0",
                    v.leaf_l0, v.leaf_l1, v.flags_one, v.mm_two_leaves
                ),
            ),
        ),
        (
            "VMS.15.3",
            "bitmap_find commits inside a real tx",
            "the reverse-scan tuple is asserted with the reference index inside the transaction body",
            body(
                "MainCall bitmap_find pinned tuple",
                format!(
                    "var f = bitmap_find({}, 0 as u64, 16 as u64, 1, true)\nassert item_get(f, 0) == {}\nassert (item_get(f, 1) as u64) == {}\nreturn 0",
                    v.bm_a,
                    boollit(v.bm_rev.0),
                    v.bm_rev.1
                ),
            ),
        ),
        (
            "VMS.15.4",
            "p256_verify commits inside a real tx",
            "a valid P-256 prehash signature verifies true (and a wrong digest false) inside the mined tx",
            body(
                "MainCall p256_verify true",
                format!(
                    "assert p256_verify({}, {}, {}) == true\nassert p256_verify(sha2(\"wrong\"), {}, {}) == false\nreturn 0",
                    v.p256_digest, v.p256_sig, v.p256_pk, v.p256_sig, v.p256_pk
                ),
            ),
        ),
        (
            "VMS.15.5",
            "secp256k1_recover commits inside a real tx",
            "the recovered 65-byte uncompressed key equals the signer's pinned key inside the mined tx",
            body(
                "MainCall secp256k1_recover known key",
                format!(
                    "var pk = secp256k1_recover({}, {}, {})\nassert pk == {}\nreturn 0",
                    v.secp_digest, v.secp_sig, v.secp_rid, v.secp_pk65
                ),
            ),
        ),
        (
            "VMS.15.8",
            "verify_signature commits inside a real tx",
            "the tx-style Sign verifies true (and a wrong digest false) inside the mined tx",
            body(
                "MainCall verify_signature true",
                format!(
                    "assert verify_signature(sha2(\"hacd-vm-crypto-vs-digest\"), {}, {}) == true\nassert verify_signature(sha2(\"hacd-vm-crypto-vs-other\"), {}, {}) == false\nreturn 0",
                    v.vs_signer_addr, v.vs_sign, v.vs_signer_addr, v.vs_sign
                ),
            ),
        ),
    ];
    for (id, name, description, step) in successes {
        let steps = vec![
            step,
            TestStep::MintBlock {
                description: format!("Mint native tx {id}"),
            },
            TestStep::Verify {
                description: format!("Verify {id} committed"),
                assertion: Assertion::TxSuccess,
            },
        ];
        register_success(registry, id, name, description, vec![], steps);
    }

    let bad_kind = body(
        "MainCall merkle_root invalid kind must fail",
        format!(
            "var r = merkle_root(2, 0, {}, {}, 0 as u64)\nreturn 0",
            esc(&v.a),
            esc(&v.b)
        ),
    );
    register_revert(
        registry,
        "VMS.15.6",
        "MainCall merkle_root fault rejected on submit",
        "a tx calling merkle_root with an out-of-range hash_kind fails during txpool validation",
        vec![],
        vec![bad_kind],
        "NativeFuncError(601): merkle_root invalid hash_kind 2",
    );

    let zero_sig = body(
        "MainCall secp256k1_recover zero signature must fail",
        format!(
            "var pk = secp256k1_recover({}, {}, 0)\nreturn 0",
            v.secp_digest,
            esc(&[0u8; 64])
        ),
    );
    register_revert(
        registry,
        "VMS.15.7",
        "MainCall secp256k1_recover fault rejected on submit",
        "a tx recovering an all-zero signature fails during txpool validation with the pinned fault",
        vec![],
        vec![zero_sig],
        "NativeFuncError(601): secp256k1_recover invalid signature or recovery id",
    );

    let bad_addr = body(
        "MainCall verify_signature tampered Sign must fail",
        format!(
            "assert verify_signature(sha2(\"hacd-vm-crypto-vs-digest\"), {}, {}) == false\nreturn 0",
            v.vs_signer_addr,
            esc(&[0u8; 96])
        ),
    );
    register_revert(
        registry,
        "VMS.15.9",
        "MainCall verify_signature fault rejected on submit",
        "a tx decoding a truncated Sign fails during txpool validation with the pinned fault",
        vec![],
        vec![bad_addr],
        "NativeFuncError(601): buffer too short for Fixed<64>",
    );
}
