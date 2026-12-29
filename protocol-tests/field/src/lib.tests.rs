#[cfg(test)]
const TEST_POLICY: AddressPolicy = AddressPolicy::new(35).unwrap();

/// ```compile_fail,E0599
/// field::AddressPolicy::new(35).unwrap().is_contract(&field::Address::default());
/// ```
#[allow(dead_code)]
struct DocExample1;

/// ```compile_fail,E0599
/// field::Address::default().is_privkey(field::AddressPolicy::new(35).unwrap());
/// ```
#[allow(dead_code)]
struct DocExample2;

/// ```compile_fail,E0599
/// field::AddressPolicy::new(35).unwrap().roles();
/// ```
#[allow(dead_code)]
struct DocExample3;

/// ```compile_fail,E0599
/// let _ = field::AddressPolicy::default();
/// ```
#[allow(dead_code)]
struct DocExample4;

/// ```compile_fail,E0599
/// let _ = field::DecodeContext::default();
/// ```
#[allow(dead_code)]
struct DocExample5;
