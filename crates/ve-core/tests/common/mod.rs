use proptest::prelude::*;

pub fn any_f32_edge() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(f32::NAN),
        Just(f32::INFINITY),
        Just(f32::NEG_INFINITY),
        Just(0.0f32),
        Just(-0.0f32),
        -1e6f32..1e6f32,
    ]
}

#[allow(dead_code, reason = "used by ve-core property tests; not all integration suites need f64")]
pub fn any_f64_edge() -> impl Strategy<Value = f64> {
    prop_oneof![
        Just(f64::NAN),
        Just(f64::INFINITY),
        Just(f64::NEG_INFINITY),
        Just(0.0f64),
        -1e7f64..1e7f64,
    ]
}
