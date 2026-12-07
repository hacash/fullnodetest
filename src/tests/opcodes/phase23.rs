use crate::testing::*;
pub fn register(_registry: &mut TestRegistry) {}

#[cfg(test)]
fn ck(src: &str, label: &str) {
    assert!(
        crate::testing::compile_fitsh_contract(src).is_ok(),
        "{} should compile",
        label
    );
}

#[cfg(test)]
mod unit_tests {
    use super::ck;

    #[test]
    fn e1_arith() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f(a:u64,b:u64,c:u64,d:u64,e:u64)->u64{return a+b*c-d/e}}",
            "arith",
        );
    }
    #[test]
    fn e2_paren() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f(a:u64,b:u64,c:u64,d:u64)->u64{return(a+b)*(c-d)}}",
            "paren",
        );
    }
    #[test]
    fn e3_cmp() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f(a:u64,b:u64,c:u64)->u64{if a<b and b<c{return 1};return 0}}",
            "cmp",
        );
    }
    #[test]
    fn e5_choose() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f(x:u64)->u64{return choose(x>0,x/2,0)}}",
            "choose",
        );
    }
    #[test]
    fn e6_cast() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f(x:u64)->u8{return x as u8}}",
            "cast",
        );
    }
    #[test]
    fn e6b_cast_bytes() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f(x:u64)->bytes{return x as bytes}}",
            "cast bytes",
        );
    }

    #[test]
    fn s1_var() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var x=42;var s=\"hello\";return x}}",
            "var",
        );
    }
    #[test]
    fn s2_assign() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var x=0;x=10;return x}}",
            "assign",
        );
    }
    #[test]
    fn s3_comp() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var x=10;x+=5;var z=2;z*=4;return x}}",
            "compound",
        );
    }
    #[test]
    fn s4_bind() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{bind x=42;return x}}",
            "bind",
        );
    }
    #[test]
    fn s5_while() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f(n:u64)->u64{var i=0;var s=0;while i<n{s=s+i;i=i+1};return s}}",
            "while",
        );
    }
    #[test]
    fn s6_if() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f(x:u64)->u64{if x==0{return 1};return 2}}",
            "if",
        );
    }

    #[test]
    fn l1_int() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var a=42 as u64;return a}}",
            "int",
        );
    }
    #[test]
    fn l2_hex() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var h=0x48656c;return 1}}",
            "hex",
        );
    }
    #[test]
    fn l3_str() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->bytes{var s=\"hello\";return s}}",
            "str",
        );
    }
    #[test]
    fn l4_bool() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var t=true;if t{return 1};return 0}}",
            "bool",
        );
    }
    #[test]
    fn l5_nil() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var n=nil;if n is nil{return 1};return 0}}",
            "nil",
        );
    }

    #[test]
    fn c1_list() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var li=[1,2,3];return length(li)as u64}}",
            "list",
        );
    }
    #[test]
    fn c1b_elist() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var li=[];return length(li)as u64}}",
            "empty list",
        );
    }
    #[test]
    fn c2_map() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var mp=map{\"k\":1};return has_key(mp,\"k\")as u64}}",
            "map",
        );
    }
    #[test]
    fn c2b_emap() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var mp=map{};return 1}}",
            "empty map",
        );
    }
    #[test]
    fn c3_tuple() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var t=tuple { 1,2 };return item_get(t,0)as u64}}",
            "tuple",
        );
    }
    #[test]
    fn c3b_mixed() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var t=tuple { \"a\",42 };return 1}}",
            "mixed tuple",
        );
    }
    #[test]
    fn c4_nested() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{function external ircode f()->u64{var n=[[1,2],[3,4]];return item_get(item_get(n,0),1)as u64}}",
            "nested",
        );
    }

    #[test]
    fn t1_lib() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{\nlibrary[\nH:emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS\n]\nfunction external ircode f()->u64{return 1}}",
            "lib",
        );
    }
    #[test]
    fn t2_inherit() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{\ninherit[\nX:emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS\n]\nfunction external ircode f()->u64{return 1}}",
            "inherit",
        );
    }
    #[test]
    fn t3_abstract() {
        ck(
            "pragma fitsh 1.0.0\ncontract C{abstract PayableHAC(from:address,amount:bytes){return 0}\nfunction external ircode f()->u64{return 1}}",
            "abstract",
        );
    }
}
