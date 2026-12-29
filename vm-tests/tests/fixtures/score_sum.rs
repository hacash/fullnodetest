//! One source for the score kernel, with two independently measured slot layouts.
use fitsh_compiler::ir::rv64::Rv64Mode;
use std::borrow::Cow;

pub const SOURCE: &str = include_str!("../fitsh_kernels_score_sum.inc");

pub struct Layout {
    pub name: &'static str,
    pub body: Cow<'static, str>,
    sizes: [usize; 3],
}

impl Layout {
    pub fn code_bytes(&self, mode: Rv64Mode) -> usize {
        match mode {
            Rv64Mode::Im => self.sizes[0],
            Rv64Mode::Imc => self.sizes[1],
            Rv64Mode::ImcRemap => self.sizes[2],
        }
    }
}

pub fn layouts() -> [Layout; 2] {
    // Only change slot selection. Keep the same buffer initializers, scope,
    // evaluation order and arithmetic in both programs.
    let mut compact = SOURCE.to_owned();
    for (declaration, automatic) in [
        ("var digs $100 =", "var digs ="),
        ("var ch $101 =", "var ch ="),
    ] {
        assert_eq!(compact.matches(declaration).count(), 1, "{declaration}");
        compact = compact.replacen(declaration, automatic, 1);
    }
    [
        Layout {
            name: "compact",
            body: Cow::Owned(compact),
            sizes: [5704, 4866, 3116],
        },
        Layout {
            name: "slots 100/101",
            body: Cow::Borrowed(SOURCE),
            sizes: [6048, 5254, 3426],
        },
    ]
}
