#[cfg(test)]
mod recipe_tests {
    use super::*;

    #[test]
    fn wrapper_calls_user_kernel_with_and_without_input() {
        let with = wrapper_source("/abs/kernel.rs", "kernel", true);
        assert!(with.contains("#[path = \"/abs/kernel.rs\"]"));
        assert!(with.contains("user::kernel(input, out)"));
        assert!(with.contains("n as u64"));
        assert!(!with.contains("fn calc_halt"));
        assert!(with.contains(".option norvc"));
        assert!(!with.contains("options(noreturn)"));
        let without = wrapper_source("/abs/kernel.rs", "kernel", false);
        assert!(without.contains("user::kernel(out)"));
    }

    #[test]
    fn recipes_cover_all_profiles() {
        for p in ProfileName::ALL {
            for strict in [false, true] {
                let r = p.recipe(strict);
                assert!(!r.target.is_empty());
                assert!(r.id.contains(if r.build_std { "custom" } else { "builtin" }));
                if r.build_std {
                    assert!(r.target_json.is_some());
                    assert!(!cargo_extra_args(&r).is_empty());
                } else {
                    assert!(r.target_features.is_some());
                    assert!(cargo_extra_args(&r).is_empty());
                }
            }
        }
    }

    #[test]
    fn target_jsons_disable_a_c_d_f() {
        let (_, json) = ProfileName::Rv64im.recipe(false).target_json.unwrap();
        assert!(json.contains("\"+m,-a,-c,-d,-f\""));
        let (_, json) = ProfileName::Rv64imb.recipe(false).target_json.unwrap();
        assert!(json.contains("+zba"));
        assert!(json.contains("-a,-c,-d,-f"));
    }
}
