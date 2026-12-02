use std::sync::{Mutex, MutexGuard};

use super::census;
use super::harness::{self, Obs};
use vm::fitshc::Rv64imBodyMeta;

static TIER2_LOCK: Mutex<()> = Mutex::new(());

fn tier2_lock() -> MutexGuard<'static, ()> {
    match TIER2_LOCK.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn be_u64(v: u64) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

fn be_wire(vals: &[u64]) -> Vec<u8> {
    vals.iter().flat_map(|v| v.to_be_bytes()).collect()
}

fn expect_kv(errno: u64, payload: &[u8]) -> Obs {
    let mut w = be_u64(errno);
    w.extend_from_slice(payload);
    Obs::Ok(w)
}

const DICT_WALK_BODY: &str = r#"var n = size(data)
var bad = 0u64
var i = 0u64
var closed = 0u64
// bytes faces in the prologue: the rv64 kernel subset keeps one static
// face per slot, so a bytes write must never meet a branch-local int slot
var acc = ""
var kstart = "start"
if n < 5 {
 bad = 1u64
} else {
 if byte(data,0)!=123 {
  bad = 1u64
 } else {
  i = 1u64
  while bad==0&&closed==0 {
   var k0 = i
   while i < n {
    var c = byte(data,i)
    if c>=97&&c<=122 { i+=1 } else { break }
   }
   if i==k0 { bad = 1u64; break }
   if i>=n { bad = 1u64; break }
   if byte(data,i)!=61 { bad = 1u64; break }
   i+=1
   var v0 = i
   while i < n {
    var cv = byte(data,i)
    if (cv>=48&&cv<=57)||(cv>=65&&cv<=90)||(cv>=97&&cv<=122) { i+=1 } else { break }
   }
   if i==v0 { bad = 1u64; break }
   if i>=n { bad = 1u64; break }
   var ke = v0-1
   var p = 1u64
   var dup = 0u64
   while dup==0&&p < k0 {
    var pc = byte(data,p-1)
    if pc==123||pc==44 {
     var a = p
     while a < n {
      var ca = byte(data,a)
      if ca>=97&&ca<=122 { a+=1 } else { break }
     }
     if a-p==ke-k0 {
      var eq = 1u64
      var q = 0u64
      while q < ke-k0 {
       if byte(data,p+q)!=byte(data,k0+q) { eq = 0u64 }
       q+=1
      }
      if eq==1 { dup = 1u64 }
     }
    }
    p+=1
   }
   if dup==1 { bad = 1u64; break }
   var term = byte(data,i)
   if term==44 { i+=1 } else {
    if term==125 { closed = 1u64; i+=1 } else { bad = 1u64; break }
   }
  }
  if bad==0 {
   if i!=n { bad = 1u64 }
  }
 }
}
if bad==0 {
 var ksrc = 0u64
 var klen = 5u64
 var vpos = 0u64
 var vlen = 0u64
 var steps = 0u64
 var done = 0u64
 while done==0&&bad==0 {
  if steps>=64 {
   bad = 1u64
  } else {
   var found = 0u64
   var wp = 1u64
   while found==0&&wp < n {
    var wpc = byte(data,wp-1)
    if wpc==123||wpc==44 {
     var wa = wp
     while wa < n {
      var wca = byte(data,wa)
      if wca>=97&&wca<=122 { wa+=1 } else { break }
     }
     if wa-wp==klen {
      var weq = 1u64
      var wq = 0u64
      while wq < klen {
       var wkb = byte(data,vpos+wq)
       if ksrc==0 { wkb = byte(kstart,wq) }
       if byte(data,wp+wq)!=wkb { weq = 0u64 }
       wq+=1
      }
      if weq==1 {
       found = 1u64
       var wb = wa+1
       var we2 = wb
       while we2 < n {
        var wce = byte(data,we2)
        if (wce>=48&&wce<=57)||(wce>=65&&wce<=90)||(wce>=97&&wce<=122) { we2+=1 } else { break }
       }
       vpos = wb
       vlen = we2-wb
      }
     }
    }
    if found==0 { wp+=1 }
   }
   if found==0 {
    bad = 1u64
   } else {
    acc = acc++buf_cut(data,vpos,vlen)
    var wfin = 0u64
    if vlen==3 {
     if byte(data,vpos)==101 {
      if byte(data,vpos+1)==110 {
       if byte(data,vpos+2)==100 { wfin = 1u64 }
      }
     }
    }
    if wfin==1 { done = 1u64 } else { ksrc = 1u64; klen = vlen; steps+=1 }
   }
  }
 }
}
if bad!=0 { acc = "" }
return acc
"#;

fn g17_dict_ref(doc: &[u8]) -> Option<Vec<u8>> {
    let lower = |c: u8| c.is_ascii_lowercase();
    let alnum = |c: u8| c.is_ascii_alphanumeric();
    let n = doc.len();
    if n < 5 || doc[0] != b'{' {
        return None;
    }
    let mut i = 1usize;
    let mut closed = false;
    while !closed {
        let k0 = i;
        while i < n && lower(doc[i]) {
            i += 1;
        }
        if i == k0 || i >= n || doc[i] != b'=' {
            return None;
        }
        i += 1;
        let v0 = i;
        while i < n && alnum(doc[i]) {
            i += 1;
        }
        if i == v0 || i >= n {
            return None;
        }

        let ke = v0 - 1;
        let mut p = 1usize;
        while p < k0 {
            if doc[p - 1] == b'{' || doc[p - 1] == b',' {
                let mut a = p;
                while a < n && lower(doc[a]) {
                    a += 1;
                }
                if a - p == ke - k0 && doc[p..a] == doc[k0..ke] {
                    return None;
                }
            }
            p += 1;
        }
        match doc[i] {
            b',' => i += 1,
            b'}' => {
                closed = true;
                i += 1;
            }
            _ => return None,
        }
    }
    if i != n {
        return None;
    }

    let mut acc: Vec<u8> = Vec::new();
    let mut key: Vec<u8> = b"start".to_vec();
    let mut steps = 0u64;
    loop {
        if steps >= 64 {
            return None;
        }
        let mut found = None;
        let mut p = 1usize;
        while p < n {
            if doc[p - 1] == b'{' || doc[p - 1] == b',' {
                let mut a = p;
                while a < n && lower(doc[a]) {
                    a += 1;
                }
                if a - p == key.len() && doc[p..a] == key[..] {
                    let b = a + 1;
                    let mut e = b;
                    while e < n && alnum(doc[e]) {
                        e += 1;
                    }
                    found = Some((b, e));
                    break;
                }
            }
            p += 1;
        }
        let (b, e) = found?;
        acc.extend_from_slice(&doc[b..e]);
        if &doc[b..e] == b"end" {
            return Some(acc);
        }
        key = doc[b..e].to_vec();
        steps += 1;
    }
}

fn dict_chain_doc(hops: usize) -> String {
    let key = |idx: usize| -> String {
        let a = (b'a' + (idx / 26) as u8) as char;
        let b = (b'a' + (idx % 26) as u8) as char;
        format!("{a}{b}")
    };
    let mut doc = String::from("{start=");
    doc.push_str(&key(0));
    for i in 0..hops - 2 {
        doc.push_str(&format!(",{}={}", key(i), key(i + 1)));
    }
    doc.push_str(&format!(",{}=end}}", key(hops - 2)));
    doc
}

#[test]
fn g17_dict_walk_ab_golden() {
    let _g = tier2_lock();
    let body = DICT_WALK_BODY;
    assert!(body.len() <= 4096, "dict body {} > 4KB", body.len());

    let light: Vec<(&str, Obs)> = vec![
        ("{start=ab,ab=cd,cd=end}", Obs::Ok(b"abcdend".to_vec())),
        ("{start=end}", Obs::Ok(b"end".to_vec())),
        ("{start=a,start=end}", Obs::Ok(Vec::new())),
        ("{start=a;end=b}", Obs::Ok(Vec::new())),
        ("{start=a,}", Obs::Ok(Vec::new())),
        ("{}", Obs::Ok(Vec::new())),
        ("", Obs::Ok(Vec::new())),
        ("nonsense", Obs::Ok(Vec::new())),
        ("{start=end}x", Obs::Ok(Vec::new())),
        ("{a=b}", Obs::Ok(Vec::new())),
        ("{start = a}", Obs::Ok(Vec::new())),
    ];
    for (doc, want) in &light {
        let golden = dict_golden(doc.as_bytes());
        assert_eq!(&golden, want, "golden disagrees with pinned want: {doc}");
        let out = harness::assert3(body, doc.as_bytes(), None);
        assert_eq!(&out, want, "dict walk divergence for doc: {doc}");
    }

    let container = harness::compile_body_container(body, &Rv64imBodyMeta::default());

    let heavy_chain: Vec<(&str, Obs)> = vec![
        ("{start=ab,ab=cd,cd=ab}", Obs::Ok(Vec::new())),
        ("{start=aa,aa=aa}", Obs::Ok(Vec::new())),
    ];
    for (doc, want) in &heavy_chain {
        let golden = dict_golden(doc.as_bytes());
        assert_eq!(&golden, want, "golden disagrees with pinned want: {doc}");
        let b_native = harness::container_native_obs(&container, doc.as_bytes(), 50_000_000);
        assert_eq!(
            &b_native, want,
            "dict walk B-native divergence for doc: {doc}"
        );
        let b_chain = harness::fitsh_rv64_obs(body, doc.as_bytes());
        assert_eq!(
            &b_chain, want,
            "dict walk B-chain divergence for doc: {doc}"
        );
        let a = harness::fitsh_hvm_obs(body, "run", doc.as_bytes());
        assert_eq!(
            a,
            Obs::Trap(31),
            "dict walk A budget face drifted: {}",
            a.repr()
        );
    }
    // rv64 codegen minimization (2026-11-19): the B-chain's instruction
    // stream shrank ~27%. The 64-hop chain now COMPLETES inside the 50M cycle
    // budget and produces the golden output (it used to run out of gas
    // mid-walk); the 65-hop chain still exceeds the budget. Gas/spacecap
    // limits are explicitly outside the three-way semantic equality bar
    // (charter §2.1), so a B-chain that finishes must match the golden and
    // one that runs out of gas is a budget face, not a divergence.
    let heavy_native: Vec<(String, Obs, bool)> = vec![
        (
            dict_chain_doc(64),
            Obs::Ok({
                let mut acc = Vec::new();
                for i in 0..63 {
                    acc.extend_from_slice(dict_key_bytes(i));
                }
                acc.extend_from_slice(b"end");
                acc
            }),
            false, // must finish now (the minimization bought this)
        ),
        (dict_chain_doc(65), Obs::Ok(Vec::new()), true),
    ];
    for (doc, want, may_trap) in &heavy_native {
        let golden = dict_golden(doc.as_bytes());
        assert_eq!(&golden, want, "golden disagrees with pinned want: {doc}");
        let b_native = harness::container_native_obs(&container, doc.as_bytes(), 50_000_000);
        assert_eq!(
            &b_native, want,
            "dict walk B-native divergence for doc: {doc}"
        );
        let b_chain = harness::fitsh_rv64_obs(body, doc.as_bytes());
        match &b_chain {
            Obs::Trap(31) if *may_trap => {}
            got => assert_eq!(
                got,
                want,
                "dict walk B-chain must match golden when it finishes: {}",
                b_chain.repr()
            ),
        }
        // The HVM bytecode channel is untouched by this campaign — its
        // budget face stays pinned at Trap(31).
        let a = harness::fitsh_hvm_obs(body, "run", doc.as_bytes());
        assert_eq!(
            a,
            Obs::Trap(31),
            "dict walk A budget face drifted: {}",
            a.repr()
        );
    }
    for t in [
        "op:BYTE:ImcRemap",
        "op:SIZE:ImcRemap",
        "op:CUT:ImcRemap",
        "op:CAT:ImcRemap",
        "op:EQ:ImcRemap",
        "op:LT:ImcRemap",
        "op:GT:ImcRemap",
        "op:CU64:ImcRemap",
        "op:IRWHILE:ImcRemap",
        "op:IRBREAK:ImcRemap",
        "op:IRIF:ImcRemap",
    ] {
        census::record_case(t, "g17.dict.walk");
    }
}

fn dict_golden(doc: &[u8]) -> Obs {
    match g17_dict_ref(doc) {
        Some(acc) => Obs::Ok(acc),
        None => Obs::Ok(Vec::new()),
    }
}

fn dict_key_bytes(idx: usize) -> &'static [u8] {
    const KEYS: [&str; 64] = [
        "aa", "ab", "ac", "ad", "ae", "af", "ag", "ah", "ai", "aj", "ak", "al", "am", "an", "ao",
        "ap", "aq", "ar", "as", "at", "au", "av", "aw", "ax", "ay", "az", "ba", "bb", "bc", "bd",
        "be", "bf", "bg", "bh", "bi", "bj", "bk", "bl", "bm", "bn", "bo", "bp", "bq", "br", "bs",
        "bt", "bu", "bv", "bw", "bx", "by", "bz", "ca", "cb", "cc", "cd", "ce", "cf", "cg", "ch",
        "ci", "cj", "ck", "cl",
    ];
    KEYS[idx].as_bytes()
}

const HACD_LINE_BODY: &str = r#"// g17 tier2: single protocol line parse (cropped from
// hacd_protocol_identifier_only.parse_protocol_text) - output = errno BE u64++identifier
var n = size(data)
var errno = 0u64
var i = 0u64
var state = 0u64
var key_seen = 0u64
var key_done = 0u64
var key_gap = 0u64
var key_ch = 0 as u8
var value_started = 0u64
var value_start = 0u64
var value_finish = 0u64
var need_lower = 0u64
var closed = 0u64
// kernel width law (one static face per slot): every bytes local sits in the
// prologue below the branch-local int segment; the branch blocks then reuse
// one int-only slot segment. Assignments stay at their original sites.
var ident = ""
var oe = ""
var lo = ""
if n < 5 {
 errno = 1001u64
} else {
 while errno==0&&i < n&&closed==0 {
  var ch = byte(data,i)
  if state==0 {
   if ch==9||ch==10||ch==13||ch==32 { i+=1 } else {
    if ch!=123 { errno = 1001u64 } else { state = 1u64; i+=1 }
   }
  } else {
   if state==1 {
    if ch==9||ch==10||ch==13||ch==32 { i+=1 } else {
     if ch==125 { errno = 1003u64 } else {
      if ch==44||ch==58 { errno = 1001u64 } else {
       key_seen = 1u64
       key_done = 0u64
       key_gap = 0u64
       key_ch = ch
       state = 2u64
       i+=1
      }
     }
    }
   } else {
    if state==2 {
     if ch==58 {
      if key_seen==0||key_done==1 { errno = 1012u64 } else {
       if key_ch==73 { key_ch = 105 }
       if key_ch!=105 { errno = 1012u64 } else { state = 3u64; i+=1 }
      }
     } else {
      if ch==44||ch==125 { errno = 1001u64 } else {
       if ch==9||ch==10||ch==13||ch==32 { key_gap = 1u64; i+=1 } else {
        if key_gap==1 { errno = 1005u64 } else { key_done = 1u64; i+=1 }
       }
      }
     }
    } else {
     if state==3 {
      if ch==9||ch==10||ch==13||ch==32 { i+=1 } else {
       if ch==44 { errno = 1012u64 } else {
        if ch==125 { errno = 1003u64 } else {
         value_started = 1u64
         value_start = i
         value_finish = i + 1
         if ch>=65&&ch<=90 { need_lower = 1u64 }
         if (ch>=48&&ch<=57)||(ch>=65&&ch<=90)||(ch>=97&&ch<=122)||ch==95 {
          state = 4u64
          i+=1
         } else {
          errno = 1005u64
         }
        }
       }
      }
     } else {
      if state==4 {
       if ch==125 { closed = 1u64 } else {
        if ch==44 { errno = 1012u64 } else {
         if ch==9||ch==10||ch==13||ch==32 { state = 5u64; i+=1 } else {
          if (ch>=48&&ch<=57)||(ch>=65&&ch<=90)||(ch>=97&&ch<=122)||ch==95 {
           if ch>=65&&ch<=90 { need_lower = 1u64 }
           value_finish = i + 1
           i+=1
          } else {
           errno = 1005u64
          }
         }
        }
       }
      } else {
       if ch==125 { closed = 1u64 } else {
        if ch==44 { errno = 1012u64 } else {
         if ch==9||ch==10||ch==13||ch==32 { i+=1 } else { errno = 1005u64 }
        }
       }
      }
     }
    }
   }
  }
 }
 if errno==0 {
  if closed==0 {
   errno = 1001u64
  } else {
   i+=1
   while i < n {
    var ch2 = byte(data,i)
    if ch2!=9&&ch2!=10&&ch2!=13&&ch2!=32 { errno = 1001u64 }
    i+=1
   }
   if errno==0 {
    if value_started==0||value_finish<=value_start {
     errno = 1003u64
    }
   }
  }
 }
}
if errno==0 {
 ident = buf_cut(data,value_start,value_finish - value_start)
 if need_lower==1 {
  var q = 0u64
  while q < value_finish - value_start {
   var c = byte(data,value_start + q)
   if c>=65&&c<=90 { c+=32 }
   lo = lo++(c as bytes)
   q+=1
  }
  ident = lo
 }
}
oe = errno as bytes
return oe++ident
"#;

fn g17_hacd_line_ref(doc: &[u8]) -> (u64, Vec<u8>) {
    let ws = |c: u8| c == 9 || c == 10 || c == 13 || c == 32;
    let ident_char = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let n = doc.len();
    if n < 5 {
        return (1001, Vec::new());
    }
    let mut errno = 0u64;
    let mut i = 0usize;
    let mut state = 0u8;
    let mut key_seen = false;
    let mut key_done = false;
    let mut key_gap = false;
    let mut key_ch = 0u8;
    let mut value_started = false;
    let mut value_start = 0usize;
    let mut value_finish = 0usize;
    let mut need_lower = false;
    let mut doc_closed = false;
    while errno == 0 && i < n && !doc_closed {
        let ch = doc[i];
        match state {
            0 => {
                if ws(ch) {
                    i += 1;
                } else if ch != b'{' {
                    errno = 1001;
                } else {
                    state = 1;
                    i += 1;
                }
            }
            1 => {
                if ws(ch) {
                    i += 1;
                } else if ch == b'}' {
                    errno = 1003;
                } else if ch == b',' || ch == b':' {
                    errno = 1001;
                } else {
                    key_seen = true;
                    key_done = false;
                    key_gap = false;
                    key_ch = ch;
                    state = 2;
                    i += 1;
                }
            }
            2 => {
                if ch == b':' {
                    if !key_seen || key_done {
                        errno = 1012;
                    } else {
                        if key_ch == 73 {
                            key_ch = 105;
                        }
                        if key_ch != 105 {
                            errno = 1012;
                        } else {
                            state = 3;
                            i += 1;
                        }
                    }
                } else if ch == b',' || ch == b'}' {
                    errno = 1001;
                } else if ws(ch) {
                    key_gap = true;
                    i += 1;
                } else if key_gap {
                    errno = 1005;
                } else {
                    key_done = true;
                    i += 1;
                }
            }
            3 => {
                if ws(ch) {
                    i += 1;
                } else if ch == b',' {
                    errno = 1012;
                } else if ch == b'}' {
                    errno = 1003;
                } else {
                    value_started = true;
                    value_start = i;
                    value_finish = i + 1;
                    if (65..=90).contains(&ch) {
                        need_lower = true;
                    }
                    if ident_char(ch) {
                        state = 4;
                        i += 1;
                    } else {
                        errno = 1005;
                    }
                }
            }
            4 => {
                if ch == b'}' {
                    doc_closed = true;
                } else if ch == b',' {
                    errno = 1012;
                } else if ws(ch) {
                    state = 5;
                    i += 1;
                } else if !ident_char(ch) {
                    errno = 1005;
                } else {
                    if (65..=90).contains(&ch) {
                        need_lower = true;
                    }
                    value_finish = i + 1;
                    i += 1;
                }
            }
            _ => {
                if ch == b'}' {
                    doc_closed = true;
                } else if ch == b',' {
                    errno = 1012;
                } else if ws(ch) {
                    i += 1;
                } else {
                    errno = 1005;
                }
            }
        }
    }
    if errno == 0 {
        if !doc_closed {
            return (1001, Vec::new());
        }
        i += 1;
        while i < n {
            if !ws(doc[i]) {
                return (1001, Vec::new());
            }
            i += 1;
        }
        if !value_started || value_finish <= value_start {
            return (1003, Vec::new());
        }
        let mut ident = doc[value_start..value_finish].to_vec();
        if need_lower {
            for c in ident.iter_mut() {
                if (65..=90).contains(c) {
                    *c += 32;
                }
            }
        }
        return (0, ident);
    }
    (errno, Vec::new())
}

#[test]
fn g17_hacd_protocol_line_ab_golden() {
    let _g = tier2_lock();
    let body = HACD_LINE_BODY;
    assert!(body.len() <= 4096, "hacd line body {} > 4KB", body.len());

    let cases: Vec<(&str, u64, &str)> = vec![
        ("{i:AbC_9}", 0, "abc_9"),
        ("{i:abc}", 0, "abc"),
        ("{ i:Ab }", 0, "ab"),
        ("{i:_9z}", 0, "_9z"),
        ("{ i:}", 1003, ""),
        ("", 1001, ""),
        ("{}", 1001, ""),
        ("{x:abc}", 1012, ""),
        ("{I:abc}", 0, "abc"),
        ("{i:ab c}", 1005, ""),
        ("{i:abc}x", 1001, ""),
        ("{i:abc} ", 0, "abc"),
        ("{ii:abc}", 1012, ""),
        ("{ab c:x}", 1005, ""),
        ("{i:ab-c}", 1005, ""),
        ("{i:abc,d}", 1012, ""),
    ];
    for (doc, werrno, wident) in &cases {
        let (gerrno, gident) = g17_hacd_line_ref(doc.as_bytes());
        assert_eq!(*werrno, gerrno, "golden errno drifted: {doc}");
        assert_eq!(
            wident.as_bytes(),
            gident.as_slice(),
            "golden ident drifted: {doc}"
        );
        let want = expect_kv(gerrno, &gident);
        let out = harness::assert3(body, doc.as_bytes(), None);
        assert_eq!(out, want, "hacd line divergence for doc: {doc}");
    }
    for t in [
        "op:BYTE:ImcRemap",
        "op:SIZE:ImcRemap",
        "op:CUT:ImcRemap",
        "op:CAT:ImcRemap",
        "op:EQ:ImcRemap",
        "op:ADD:ImcRemap",
        "op:CU64:ImcRemap",
        "op:SUB:ImcRemap",
        "op:IRWHILE:ImcRemap",
        "op:IRIF:ImcRemap",
    ] {
        census::record_case(t, "g17.hacd.line");
    }
}

const STRING_MAP_BODY: &str = r#"// g17 tier2: string_map_parser cropped - heap_read -> byte,map -> k:v; doc-order bytes
var n = size(data)
var errno = 0u64
var out = ""
var i = 0u64
var state = 0u64
var ks = 0u64
var kf = 0u64
var vs = 0u64
var vf = 0u64
var pairs = 0u64
// bytes face in the prologue (one static face per slot)
var oe = ""
if n < 2 {
 errno = 1u64
} else {
 while errno==0&&i < n {
  var ch = byte(data,i)
  var ic = 0u64
  if (ch>=48&&ch<=57)||(ch>=65&&ch<=90)||(ch>=97&&ch<=122)||ch==95 { ic = 1u64 }
  if state==0 {
   if ch!=123 { errno = 1u64 } else { state = 1u64; i+=1 }
  } else {
   if state==1 {
    if ch==125 {
     if pairs > 0 { errno = 1u64 } else { state = 5u64; i+=1 }
    } else {
     if ic==0 { errno = 1u64 } else { ks = i; kf = i + 1; state = 2u64; i+=1 }
    }
   } else {
    if state==2 {
     if ch==58 {
      if kf<=ks { errno = 1u64 } else { state = 3u64; i+=1 }
     } else {
      if ic==0 { errno = 1u64 } else { kf = i + 1; i+=1 }
     }
    } else {
     if state==3 {
      if ic==0 { errno = 1u64 } else { vs = i; vf = i + 1; state = 4u64; i+=1 }
     } else {
      if state==4 {
       if ch==44||ch==125 {
        out = out++buf_cut(data,ks,kf - ks)++":"++buf_cut(data,vs,vf - vs)++";"
        pairs+=1
        if ch==44 { state = 1u64 } else { state = 5u64 }
        i+=1
       } else {
        if ic==0 { errno = 1u64 } else { vf = i + 1; i+=1 }
       }
      } else {
       errno = 1u64
      }
     }
    }
   }
  }
 }
 if errno==0 {
  if state!=5 { errno = 1u64 }
 }
}
if errno!=0 { out = "" }
oe = errno as bytes
return oe++out
"#;

fn g17_string_map_ref(doc: &[u8]) -> (u64, Vec<u8>) {
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let n = doc.len();
    let mut errno = 0u64;
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    let mut state = 0u8;
    let (mut ks, mut kf, mut vs, mut vf) = (0usize, 0usize, 0usize, 0usize);
    let mut pairs = 0u64;
    if n < 2 {
        errno = 1;
    }
    while errno == 0 && i < n {
        let ch = doc[i];
        match state {
            0 => {
                if ch != b'{' {
                    errno = 1;
                } else {
                    state = 1;
                    i += 1;
                }
            }
            1 => {
                if ch == b'}' {
                    if pairs > 0 {
                        errno = 1;
                    } else {
                        state = 5;
                        i += 1;
                    }
                } else if !ident(ch) {
                    errno = 1;
                } else {
                    ks = i;
                    kf = i + 1;
                    state = 2;
                    i += 1;
                }
            }
            2 => {
                if ch == b':' {
                    if kf <= ks {
                        errno = 1;
                    } else {
                        state = 3;
                        i += 1;
                    }
                } else if !ident(ch) {
                    errno = 1;
                } else {
                    kf = i + 1;
                    i += 1;
                }
            }
            3 => {
                if !ident(ch) {
                    errno = 1;
                } else {
                    vs = i;
                    vf = i + 1;
                    state = 4;
                    i += 1;
                }
            }
            4 => {
                if ch == b',' || ch == b'}' {
                    out.extend_from_slice(&doc[ks..kf]);
                    out.push(b':');
                    out.extend_from_slice(&doc[vs..vf]);
                    out.push(b';');
                    pairs += 1;
                    state = if ch == b',' { 1 } else { 5 };
                    i += 1;
                } else if !ident(ch) {
                    errno = 1;
                } else {
                    vf = i + 1;
                    i += 1;
                }
            }
            _ => errno = 1,
        }
    }
    if errno == 0 && state != 5 {
        errno = 1;
    }
    if errno != 0 {
        out.clear();
    }
    (errno, out)
}

#[test]
fn g17_string_map_ab_golden() {
    let _g = tier2_lock();
    let body = STRING_MAP_BODY;
    assert!(body.len() <= 4096, "string_map body {} > 4KB", body.len());

    let cases: Vec<(&str, u64, &str)> = vec![
        ("{a:1,b:2}", 0, "a:1;b:2;"),
        ("{}", 0, ""),
        ("{a:1}", 0, "a:1;"),
        ("{a:b_c9,Z_1:End}", 0, "a:b_c9;Z_1:End;"),
        ("{a:1", 1, ""),
        ("{a:}", 1, ""),
        ("{a:1,x}", 1, ""),
        ("a:1", 1, ""),
        ("{a:1}x", 1, ""),
        ("{a:1,,b:2}", 1, ""),
        ("{a:1,}", 1, ""),
        ("{a}", 1, ""),
    ];
    for (doc, werrno, wpairs) in &cases {
        let (gerrno, gout) = g17_string_map_ref(doc.as_bytes());
        assert_eq!(*werrno, gerrno, "golden errno drifted: {doc}");
        assert_eq!(
            wpairs.as_bytes(),
            gout.as_slice(),
            "golden pairs drifted: {doc}"
        );
        let want = expect_kv(gerrno, &gout);
        let out = harness::assert3(body, doc.as_bytes(), None);
        assert_eq!(out, want, "string_map divergence for doc: {doc}");
    }
    for t in [
        "op:BYTE:ImcRemap",
        "op:SIZE:ImcRemap",
        "op:CUT:ImcRemap",
        "op:CAT:ImcRemap",
        "op:EQ:ImcRemap",
        "op:CU64:ImcRemap",
        "op:IRWHILE:ImcRemap",
        "op:IRIF:ImcRemap",
    ] {
        census::record_case(t, "g17.string_map");
    }
}

const SEMI_JSON_BODY: &str = r#"// g17 tier2: simple_semi_json_parser cropped - ascii_parse_flat_kv
// (123,59,44,125,ALNUM,ALNUM,flags=7) hand-rolled at byte level
var n = size(data)
var errno = 0u64
var out = ""
var i = 0u64
var closed = 0u64
// bytes face in the prologue (one static face per slot)
var oe = ""
while i < n {
 var cw = byte(data,i)
 if cw==9||cw==10||cw==13||cw==32 { i+=1 } else { break }
}
if i>=n {
 errno = 1u64
} else {
 if byte(data,i)!=123 {
  errno = 1u64
 } else {
  i+=1
  while errno==0&&closed==0 {
   while i < n {
    var cw2 = byte(data,i)
    if cw2==9||cw2==10||cw2==13||cw2==32 { i+=1 } else { break }
   }
   if i>=n {
    errno = 1u64
   } else {
    var h = byte(data,i)
    if h==125 {
     i+=1
     while i < n {
      var co = byte(data,i)
      if co==9||co==10||co==13||co==32 { i+=1 } else { break }
     }
     if i!=n { errno = 1u64 }
     closed = 1u64
    } else {
     var k0 = i
     while i < n {
      var ck = byte(data,i)
      if (ck>=48&&ck<=57)||(ck>=65&&ck<=90)||(ck>=97&&ck<=122) { i+=1 } else { break }
     }
     if i==k0 {
      errno = 2u64
     } else {
      var k1 = i
      while i < n {
       var cw3 = byte(data,i)
       if cw3==9||cw3==10||cw3==13||cw3==32 { i+=1 } else { break }
      }
      if i>=n {
       errno = 1u64
      } else {
       if byte(data,i)!=44 {
        errno = 1u64
       } else {
        i+=1
        while i < n {
         var cw4 = byte(data,i)
         if cw4==9||cw4==10||cw4==13||cw4==32 { i+=1 } else { break }
        }
        var v0 = i
        while i < n {
         var cv = byte(data,i)
         if (cv>=48&&cv<=57)||(cv>=65&&cv<=90)||(cv>=97&&cv<=122) { i+=1 } else { break }
        }
        if i==v0 {
         errno = 2u64
        } else {
         var dup = 0u64
         var oi = 0u64
         var olen = size(out)
         while dup==0&&oi < olen {
          var cj = oi
          while cj < olen {
           if byte(out,cj)!=58 { cj+=1 } else { break }
          }
          if cj - oi==k1 - k0 {
           var eq = 1u64
           var q = 0u64
           while q < k1 - k0 {
            if byte(out,oi + q)!=byte(data,k0 + q) { eq = 0u64 }
            q+=1
           }
           if eq==1 { dup = 1u64 }
          }
          while cj < olen {
           if byte(out,cj)!=59 { cj+=1 } else { break }
          }
          oi = cj + 1
         }
         if dup==1 {
          errno = 4u64
         } else {
          out = out++buf_cut(data,k0,k1 - k0)++":"++buf_cut(data,v0,i - v0)++";"
          while i < n {
           var cw5 = byte(data,i)
           if cw5==9||cw5==10||cw5==13||cw5==32 { i+=1 } else { break }
          }
          if i>=n {
           errno = 1u64
          } else {
           var s = byte(data,i)
           if s==59 {
            i+=1
           } else {
            if s==125 {
             i+=1
             while i < n {
              var cw6 = byte(data,i)
              if cw6==9||cw6==10||cw6==13||cw6==32 { i+=1 } else { break }
             }
             if i!=n { errno = 1u64 }
             closed = 1u64
            } else {
             errno = 1u64
            }
           }
          }
         }
        }
       }
      }
     }
    }
   }
  }
 }
}
if errno!=0 { out = "" }
oe = errno as bytes
return oe++out
"#;

fn g17_semi_json_ref(doc: &[u8]) -> (u64, Vec<u8>) {
    let ws = |c: u8| c == 9 || c == 10 || c == 13 || c == 32;
    let alnum = |c: u8| c.is_ascii_alphanumeric();
    let n = doc.len();
    let mut errno = 0u64;
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    let mut closed = false;
    while i < n && ws(doc[i]) {
        i += 1;
    }
    if i >= n || doc[i] != b'{' {
        errno = 1;
    } else {
        i += 1;
        while errno == 0 && !closed {
            while i < n && ws(doc[i]) {
                i += 1;
            }
            if i >= n {
                errno = 1;
            } else if doc[i] == b'}' {
                i += 1;
                while i < n && ws(doc[i]) {
                    i += 1;
                }
                if i != n {
                    errno = 1;
                }
                closed = true;
            } else {
                let k0 = i;
                while i < n && alnum(doc[i]) {
                    i += 1;
                }
                if i == k0 {
                    errno = 2;
                } else {
                    let k1 = i;
                    while i < n && ws(doc[i]) {
                        i += 1;
                    }
                    if i >= n || doc[i] != b',' {
                        errno = 1;
                    } else {
                        i += 1;
                        while i < n && ws(doc[i]) {
                            i += 1;
                        }
                        let v0 = i;
                        while i < n && alnum(doc[i]) {
                            i += 1;
                        }
                        if i == v0 {
                            errno = 2;
                        } else {
                            let mut dup = false;
                            let mut oi = 0usize;
                            while !dup && oi < out.len() {
                                let mut cj = oi;
                                while cj < out.len() && out[cj] != b':' {
                                    cj += 1;
                                }
                                if cj - oi == k1 - k0 && out[oi..cj] == doc[k0..k1] {
                                    dup = true;
                                }
                                while cj < out.len() && out[cj] != b';' {
                                    cj += 1;
                                }
                                oi = cj + 1;
                            }
                            if dup {
                                errno = 4;
                            } else {
                                out.extend_from_slice(&doc[k0..k1]);
                                out.push(b':');
                                out.extend_from_slice(&doc[v0..i]);
                                out.push(b';');
                                while i < n && ws(doc[i]) {
                                    i += 1;
                                }
                                if i >= n {
                                    errno = 1;
                                } else if doc[i] == b';' {
                                    i += 1;
                                } else if doc[i] == b'}' {
                                    i += 1;
                                    while i < n && ws(doc[i]) {
                                        i += 1;
                                    }
                                    if i != n {
                                        errno = 1;
                                    }
                                    closed = true;
                                } else {
                                    errno = 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if errno != 0 {
        out.clear();
    }
    (errno, out)
}

#[test]
fn g17_semi_json_ab_golden() {
    let _g = tier2_lock();
    let body = SEMI_JSON_BODY;
    assert!(body.len() <= 4096, "semi_json body {} > 4KB", body.len());

    let cases: Vec<(&str, u64, &str)> = vec![
        ("{a,1;b,2}", 0, "a:1;b:2;"),
        ("{}", 0, ""),
        (" { a , 1 ; b , 2 } ", 0, "a:1;b:2;"),
        ("{a,1;}", 0, "a:1;"),
        ("{a,1;b,2;}  ", 0, "a:1;b:2;"),
        ("{a,}", 2, ""),
        ("{,1}", 2, ""),
        ("{a,1;b,2", 1, ""),
        ("{a,1:b,2}", 1, ""),
        ("{a,1;a,9}", 4, ""),
        ("x{a,1}", 1, ""),
        ("{a,1}x", 1, ""),
        ("{a,$;b,2}", 2, ""),
    ];
    for (doc, werrno, wpairs) in &cases {
        let (gerrno, gout) = g17_semi_json_ref(doc.as_bytes());
        assert_eq!(*werrno, gerrno, "golden errno drifted: {doc}");
        assert_eq!(
            wpairs.as_bytes(),
            gout.as_slice(),
            "golden pairs drifted: {doc}"
        );
        let want = expect_kv(gerrno, &gout);
        let out = harness::assert3(body, doc.as_bytes(), None);
        assert_eq!(out, want, "semi_json divergence for doc: {doc}");
    }
    for t in [
        "op:BYTE:ImcRemap",
        "op:SIZE:ImcRemap",
        "op:CUT:ImcRemap",
        "op:CAT:ImcRemap",
        "op:EQ:ImcRemap",
        "op:CU64:ImcRemap",
        "op:IRWHILE:ImcRemap",
        "op:IRIF:ImcRemap",
    ] {
        census::record_case(t, "g17.semi_json");
    }
}

const PERP_LIQ_BODY: &str = r#"// g17 tier2: perp_position.liquidation_price pure crop
// wire = [margin 8B][size 8B][entry 8B] BE
var m = 0u64
var i = 0u64
while i < 8 {
 m = m * 256u64 + byte(data,i)
 i+=1
}
var s = 0u64
var j = 0u64
while j < 8 {
 s = s * 256u64 + byte(data,8 + j)
 j+=1
}
var e = 0u64
var k = 0u64
while k < 8 {
 e = e * 256u64 + byte(data,16 + k)
 k+=1
}
var z = 0u64
if s==0 {
 return z as bytes
}
var step = m / s
if e > step {
 return (e - step) as bytes
}
return z as bytes
"#;

#[test]
fn g17_perp_liquidation_ab_golden() {
    let _g = tier2_lock();
    let body = PERP_LIQ_BODY;
    let cases: Vec<((u64, u64, u64), u64)> = vec![
        ((1000, 10, 5000), 4900),
        ((500, 0, 12345), 0),
        ((0, 10, 7000), 7000),
        ((5, 1, 6), 1),
        ((5, 1, 5), 0),
        ((999, 1000, 4242), 4242),
        ((1000, 10, 100), 0),
        ((1u64 << 63, 3, u64::MAX), u64::MAX - (1u64 << 63) / 3),
        ((u64::MAX, 1, u64::MAX), 0),
    ];
    for ((m, s, e), want) in cases.iter().copied() {
        let g = if s == 0 {
            0
        } else {
            let step = m / s;
            if e > step { e - step } else { 0 }
        };
        assert_eq!(want, g, "golden drifted: m={m} s={s} e={e}");
        let input = be_wire(&[m, s, e]);
        let out = harness::assert3(&body, &input, None);
        assert_eq!(
            out,
            Obs::Ok(be_u64(want)),
            "perp liq divergence: m={m} s={s} e={e}"
        );
    }
    for t in [
        "op:DIV:ImcRemap",
        "op:SUB:ImcRemap",
        "op:GT:ImcRemap",
        "op:MUL:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:CU64:ImcRemap",
    ] {
        census::record_case(t, "g17.perp.liq");
    }
}

const TWAP_BODY: &str = r#"// g17 tier2: price_feed TWAP cumulative window pure crop
// wire = [p_init 8B]++[(p 8B)(dt 8B)]* ; output = cum 8B++last 8B
var total = size(data)
var last = 0u64
var i = 0u64
while i < 8 {
 last = last * 256u64 + byte(data,i)
 i+=1
}
var k = (total - 8) / 16
var cum = 0u64
var j = 0u64
// bytes faces in the prologue (one static face per slot)
var oc = ""
var ol = ""
while j < k {
 var p = 0u64
 var b = 8 + j * 16
 var t = 0u64
 while t < 8 {
  p = p * 256u64 + byte(data,b + t)
  t+=1
 }
 var dt = 0u64
 var u = 0u64
 while u < 8 {
  dt = dt * 256u64 + byte(data,b + 8 + u)
  u+=1
 }
 if dt > 0 {
  cum = cum + last * dt
 }
 last = p
 j+=1
}
oc = cum as bytes
ol = last as bytes
return oc++ol
"#;

fn g17_twap_ref(entries: &[(u64, u64)], init: u64) -> Obs {
    let mut last = init;
    let mut cum = 0u64;
    for (p, dt) in entries {
        if *dt > 0 {
            let prod = match last.checked_mul(*dt) {
                Some(v) => v,
                None => return Obs::Trap(90),
            };
            cum = match cum.checked_add(prod) {
                Some(v) => v,
                None => return Obs::Trap(90),
            };
        }
        last = *p;
    }
    let mut w = be_u64(cum);
    w.extend_from_slice(&be_u64(last));
    Obs::Ok(w)
}

#[test]
fn g17_price_feed_twap_ab_golden() {
    let _g = tier2_lock();
    let body = TWAP_BODY;
    assert!(body.len() <= 4096, "twap body {} > 4KB", body.len());

    struct TwapCase {
        name: &'static str,
        init: u64,
        entries: Vec<(u64, u64)>,
    }
    let cases = vec![
        TwapCase {
            name: "normal window",
            init: 100,
            entries: vec![(110, 5), (120, 3)],
        },
        TwapCase {
            name: "single point",
            init: 42,
            entries: vec![],
        },
        TwapCase {
            name: "zero dt all",
            init: 9,
            entries: vec![(50, 0), (60, 0)],
        },
        TwapCase {
            name: "zero dt mid",
            init: 9,
            entries: vec![(50, 0), (60, 4)],
        },
        TwapCase {
            name: "last*dt ovf",
            init: 1u64 << 63,
            entries: vec![(0, 2)],
        },
        TwapCase {
            name: "cum ovf",
            init: u64::MAX,
            entries: vec![(u64::MAX, 1), (1, 1)],
        },
        TwapCase {
            name: "big safe",
            init: 1u64 << 32,
            entries: vec![(1u64 << 32, 2)],
        },
    ];
    for c in &cases {
        let mut input = be_u64(c.init);
        for (p, dt) in &c.entries {
            input.extend_from_slice(&be_u64(*p));
            input.extend_from_slice(&be_u64(*dt));
        }
        let want = g17_twap_ref(&c.entries, c.init);
        let out = harness::assert3(&body, &input, None);
        match want {
            Obs::Trap(code) => {
                assert!(
                    matches!(out, Obs::Trap(_)),
                    "twap {} should trap: {}",
                    c.name,
                    out.repr()
                );
                let a = harness::fitsh_hvm_obs(&body, "run", &input);
                assert_eq!(
                    a,
                    Obs::Trap(code),
                    "twap {} consensus code drifted: {}",
                    c.name,
                    a.repr()
                );
            }
            Obs::Ok(_) => assert_eq!(out, want, "twap divergence: {}", c.name),
        }
    }

    census::record_case("g:sub-ovf-90", "g17.twap.trap");
    census::record_case("g:mul-ovf-90", "g17.twap.trap");
    for t in [
        "op:MUL:ImcRemap",
        "op:ADD:ImcRemap",
        "op:SUB:ImcRemap",
        "op:DIV:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:CAT:ImcRemap",
        "op:CU64:ImcRemap",
        "op:IRWHILE:ImcRemap",
    ] {
        census::record_case(t, "g17.twap");
    }
}

const LENDING_RATE_BODY: &str = r#"// g17 tier2: lending_pool rate curve pure crop (u64 scaling)
// wire = [total_deposited 8B][total_borrowed 8B]; out = util/brate/srate 8B each
var dep = 0u64
var i = 0u64
while i < 8 {
 dep = dep * 256u64 + byte(data,i)
 i+=1
}
var bor = 0u64
var j = 0u64
while j < 8 {
 bor = bor * 256u64 + byte(data,8 + j)
 j+=1
}
var util = 0u64
if dep!=0 {
 util = bor * 10000u64 / dep
}
var brate = 200u64 + util * 1800u64 / 10000u64
var srate = brate * util / 10000u64
srate = srate * 9000u64 / 10000u64
var ou = util as bytes
var ob = brate as bytes
var os = srate as bytes
return ou++ob++os
"#;

fn g17_lending_rate_ref(dep: u64, bor: u64) -> Obs {
    let mut util: u64 = 0;
    if dep != 0 {
        let num = match bor.checked_mul(10_000) {
            Some(v) => v,
            None => return Obs::Trap(90),
        };
        util = num / dep;
    }
    let t = match util.checked_mul(1800) {
        Some(v) => v,
        None => return Obs::Trap(90),
    };
    let brate = 200u64.checked_add(t / 10_000).expect("brate add safe");
    let t2 = match brate.checked_mul(util) {
        Some(v) => v,
        None => return Obs::Trap(90),
    };
    let mut srate = t2 / 10_000;
    let t3 = match srate.checked_mul(9000) {
        Some(v) => v,
        None => return Obs::Trap(90),
    };
    srate = t3 / 10_000;
    let mut w = be_u64(util);
    w.extend_from_slice(&be_u64(brate));
    w.extend_from_slice(&be_u64(srate));
    Obs::Ok(w)
}

#[test]
fn g17_lending_rate_curve_ab_golden() {
    let _g = tier2_lock();
    let body = LENDING_RATE_BODY;
    assert!(body.len() <= 4096, "lending body {} > 4KB", body.len());

    let ok_cases: Vec<(u64, u64)> = vec![
        (100_000, 50_000),
        (100_000, 0),
        (0, 50_000),
        (100_000, 100_000),
        (100_000, 150_000),
    ];
    for (dep, bor) in &ok_cases {
        let want = g17_lending_rate_ref(*dep, *bor);
        let out = harness::assert3(&body, &be_wire(&[*dep, *bor]), None);
        assert_eq!(out, want, "lending rate divergence: dep={dep} bor={bor}");
    }

    let input = be_wire(&[1, 1u64 << 61]);
    let out = harness::assert3(&body, &input, None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "lending util mul ovf should trap: {}",
        out.repr()
    );
    let a = harness::fitsh_hvm_obs(&body, "run", &input);
    assert_eq!(
        a,
        Obs::Trap(90),
        "lending util mul ovf consensus code drifted: {}",
        a.repr()
    );

    let input = be_wire(&[1, 1_800_000_000_000_000_000]);
    let out = harness::assert3(&body, &input, None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "lending brate mul ovf should trap: {}",
        out.repr()
    );
    let a = harness::fitsh_hvm_obs(&body, "run", &input);
    assert_eq!(
        a,
        Obs::Trap(90),
        "lending brate mul ovf consensus code drifted: {}",
        a.repr()
    );
    census::record_case("g:mul-ovf-90", "g17.lending.trap");
    for t in [
        "op:MUL:ImcRemap",
        "op:DIV:ImcRemap",
        "op:ADD:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:CU64:ImcRemap",
        "op:IRIF:ImcRemap",
        "op:IRWHILE:ImcRemap",
    ] {
        census::record_case(t, "g17.lending");
    }
}

const CPMM_QUOTE_BODY: &str = r#"// g17 tier2: AssetPairCpmmBase._swap_quote pure crop (u64 scaling)
// wire = [fee_num 8B][rin 8B][rout 8B][ain 8B]; out = errno 8B++quote 8B
var fee_num = 0u64
var i = 0u64
while i < 8 {
 fee_num = fee_num * 256u64 + byte(data,i)
 i+=1
}
var rin = 0u64
var j = 0u64
while j < 8 {
 rin = rin * 256u64 + byte(data,8 + j)
 j+=1
}
var rout = 0u64
var k = 0u64
while k < 8 {
 rout = rout * 256u64 + byte(data,16 + k)
 k+=1
}
var ain = 0u64
var q = 0u64
while q < 8 {
 ain = ain * 256u64 + byte(data,24 + q)
 q+=1
}
var errno = 0u64
var out = 0u64
// bytes faces in the prologue (one static face per slot)
var oe = ""
var oo = ""
if rin==0||rout==0||ain==0 {
 errno = 1u64
} else {
 var eff = ain * fee_num
 var den = rin * 10000u64 + eff
 out = rout * eff / den
 if out==0||out>=rout {
  errno = 2u64
  out = 0u64
 }
}
oe = errno as bytes
oo = out as bytes
return oe++oo
"#;

fn g17_cpmm_quote_ref(fee_num: u64, rin: u64, rout: u64, ain: u64) -> Obs {
    if rin == 0 || rout == 0 || ain == 0 {
        return expect_kv(1, &be_u64(0));
    }
    let eff = match ain.checked_mul(fee_num) {
        Some(v) => v,
        None => return Obs::Trap(90),
    };
    let r10k = match rin.checked_mul(10_000) {
        Some(v) => v,
        None => return Obs::Trap(90),
    };
    let den = match r10k.checked_add(eff) {
        Some(v) => v,
        None => return Obs::Trap(90),
    };
    let prod = match rout.checked_mul(eff) {
        Some(v) => v,
        None => return Obs::Trap(90),
    };
    let out = prod / den;
    if out == 0 || out >= rout {
        return expect_kv(2, &be_u64(0));
    }
    expect_kv(0, &be_u64(out))
}

#[test]
fn g17_cpmm_swap_quote_ab_golden() {
    let _g = tier2_lock();
    let body = CPMM_QUOTE_BODY;
    assert!(body.len() <= 4096, "cpmm body {} > 4KB", body.len());

    let ok_cases: Vec<(u64, u64, u64, u64)> = vec![
        (30, 1_000_000, 2_000_000, 100_000),
        (30, 0, 5, 5),
        (9999, 1_000_000, 1_000_000, 1),
        (9999, 1_000, 1_000_000, 1_000_000),
    ];
    for (fee_num, rin, rout, ain) in &ok_cases {
        let want = g17_cpmm_quote_ref(*fee_num, *rin, *rout, *ain);
        let out = harness::assert3(&body, &be_wire(&[*fee_num, *rin, *rout, *ain]), None);
        assert_eq!(
            out, want,
            "cpmm quote divergence: fee={fee_num} rin={rin} rout={rout} ain={ain}"
        );
    }

    let input = be_wire(&[9999, 1000, 1u64 << 32, 1u64 << 32]);
    let out = harness::assert3(&body, &input, None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "cpmm rout*eff ovf should trap: {}",
        out.repr()
    );
    let a = harness::fitsh_hvm_obs(&body, "run", &input);
    assert_eq!(
        a,
        Obs::Trap(90),
        "cpmm rout*eff ovf consensus code drifted: {}",
        a.repr()
    );

    let input = be_wire(&[9999, 1000, 1000, 1u64 << 55]);
    let out = harness::assert3(&body, &input, None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "cpmm eff ovf should trap: {}",
        out.repr()
    );
    let a = harness::fitsh_hvm_obs(&body, "run", &input);
    assert_eq!(
        a,
        Obs::Trap(90),
        "cpmm eff ovf consensus code drifted: {}",
        a.repr()
    );

    let input = be_wire(&[9999, 1u64 << 52, 1000, 1u64 << 40]);
    let out = harness::assert3(&body, &input, None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "cpmm den ovf should trap: {}",
        out.repr()
    );
    let a = harness::fitsh_hvm_obs(&body, "run", &input);
    assert_eq!(
        a,
        Obs::Trap(90),
        "cpmm den ovf consensus code drifted: {}",
        a.repr()
    );
    census::record_case("g:mul-ovf-90", "g17.cpmm.trap");
    for t in [
        "op:MUL:ImcRemap",
        "op:DIV:ImcRemap",
        "op:ADD:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:CU64:ImcRemap",
        "op:IRIF:ImcRemap",
        "op:IRWHILE:ImcRemap",
    ] {
        census::record_case(t, "g17.cpmm");
    }
}

#[test]
fn g17_body_size_ledger() {
    let sizes = [
        ("dict_walk", DICT_WALK_BODY.len()),
        ("hacd_line", HACD_LINE_BODY.len()),
        ("string_map", STRING_MAP_BODY.len()),
        ("semi_json", SEMI_JSON_BODY.len()),
        ("perp_liq", PERP_LIQ_BODY.len()),
        ("twap", TWAP_BODY.len()),
        ("lending_rate", LENDING_RATE_BODY.len()),
        ("cpmm_quote", CPMM_QUOTE_BODY.len()),
    ];
    for (name, sz) in sizes {
        assert!(sz <= 4096, "g17 body {name} = {sz}B > 4096");
    }
    eprintln!(
        "g17 body sizes: {}",
        sizes
            .iter()
            .map(|(n, s)| format!("{n}={s}B"))
            .collect::<Vec<_>>()
            .join(" ")
    );
}

#[test]
#[ignore = "known A/B divergence: byte() out-of-range trap code 42(HVM) vs 71(RV64IM)"]
fn g17_div_sub_underflow_trap_code_divergence() {
    let body = "var x = byte(data, 0)\nreturn x as bytes\n";
    let a = harness::fitsh_hvm_obs(body, "run", &[]);
    let b_native = harness::container_native_obs(
        &harness::compile_body_container(body, &vm::fitshc::Rv64imBodyMeta::default()),
        &[],
        50_000_000,
    );
    assert_eq!(a, Obs::Trap(42), "A side drifted: {}", a.repr());
    assert_eq!(
        b_native,
        Obs::Trap(71),
        "B-native side drifted: {}",
        b_native.repr()
    );
}
