/// ```compile_fail,E0061
/// vmwire::rt::ContractAddress::from_addr(field::Address::default());
/// ```
#[allow(dead_code)]
struct DocExample0;

/// ```compile_fail,E0061
/// vmwire::rt::ContractAddress::calculate(&field::Address::default(),&field::Uint4::from(1));
/// ```
#[allow(dead_code)]
struct DocExample1;

/// ```compile_fail,E0061
/// vmwire::rt::create_scriptmh_addr([0;20]);
/// ```
#[allow(dead_code)]
struct DocExample2;

/// ```compile_fail,E0061
/// vmwire::rt::Value::Bytes(vec![0;21]).cast_addr();
/// ```
#[allow(dead_code)]
struct DocExample3;
