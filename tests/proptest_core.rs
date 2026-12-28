use proptest::prelude::*;
use std::path::PathBuf;
use video_editor::assert_all_finite;
use video_editor::audio::envelope_eval::apply_volume_envelope;
use video_editor::core::clip::Clip;
use video_editor::core::envelope::{CurveType, VolumeEnvelope, VolumeNode};
use video_editor::core::time::TimeCode;
use video_editor::core::verify::{FiniteF32, FiniteF64, UnitF32};

fn any_f32_edge() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(f32::NAN),
        Just(f32::INFINITY),
        Just(f32::NEG_INFINITY),
        Just(0.0f32),
        Just(-0.0f32),
        -1e6f32..1e6f32,
    ]
}

fn any_f64_edge() -> impl Strategy<Value = f64> {
    prop_oneof![
        Just(f64::NAN),
        Just(f64::INFINITY),
        Just(f64::NEG_INFINITY),
        Just(0.0f64),
        -1e7f64..1e7f64,
    ]
}

proptest! {
    #[test]
    fn prop_timecode_from_micros_is_non_negative(m in any::<i64>()) {
        let tc = TimeCode::from_micros(m);
        prop_assert!(tc.micros >= 0);
        if m >= 0 {
            prop_assert_eq!(tc.micros, m);
        } else {
            prop_assert_eq!(tc.micros, 0);
        }
    }

    #[test]
    fn prop_timecode_from_secs_handles_edges(secs in any_f64_edge()) {
        let tc = TimeCode::from_secs_f64(secs);
        prop_assert!(tc.micros >= 0);
        if !secs.is_finite() || secs <= 0.0 {
            prop_assert_eq!(tc.micros, 0);
        }
    }

    #[test]
    fn prop_timecode_frames_and_pixels_are_safe(
        frames in -10_000i64..10_000,
        fps in any_f64_edge(),
        pixels in any_f32_edge(),
        pps in any_f32_edge(),
    ) {
        let tc = TimeCode::from_frames(frames, fps);
        prop_assert!(tc.micros >= 0);
        let back = tc.as_frames(fps);
        prop_assert!(back >= 0);

        let from_px = TimeCode::from_pixels(pixels, pps);
        prop_assert!(from_px.micros >= 0);
    }

    #[test]
    fn prop_timecode_arithmetic_invariants(a in 0i64..1_000_000_000, b in 0i64..1_000_000_000) {
        let ta = TimeCode::from_micros(a);
        let tb = TimeCode::from_micros(b);
        let sum = ta + tb;
        let diff = ta - tb;
        prop_assert!(sum >= ta && sum >= tb);
        prop_assert!(diff >= TimeCode::ZERO);
        prop_assert_eq!(sum.micros, a + b);
        prop_assert_eq!(diff.micros, (a - b).max(0));
    }

    #[test]
    fn prop_volume_node_and_envelope_always_finite_and_bounded(
        gain_a in any_f32_edge(),
        gain_b in any_f32_edge(),
        eval_ms in 0i64..20_000,
        sample_in in -1.0f32..1.0f32,
    ) {
        let node = VolumeNode::new(1, TimeCode::ZERO, gain_a, CurveType::Linear);
        prop_assert!(node.gain.is_finite() && (0.0..=4.0).contains(&node.gain));

        let mut env = VolumeEnvelope::new();
        env.add_node(TimeCode::ZERO, gain_a, CurveType::SmoothBezier);
        env.add_node(TimeCode::from_micros(10_000_000), gain_b, CurveType::Linear);

        let g = env.eval_gain(TimeCode::from_micros(eval_ms * 1_000));
        prop_assert!(g.is_finite() && (0.0..=4.0).contains(&g));

        let mut samples = [sample_in; 16];
        apply_volume_envelope(&mut samples, TimeCode::from_micros(eval_ms * 1_000), 48_000, 2, &env);
        assert_all_finite!(&samples);
    }

    #[test]
    fn prop_clip_split_conserves_duration_and_continuity(
        start_s in 0i64..600,
        dur_s in 2i64..600,
        split_frac in 1i64..99,
    ) {
        let start = TimeCode::from_micros(start_s * 1_000_000);
        let dur = TimeCode::from_micros(dur_s * 1_000_000);
        let mut clip = Clip::new(
            1,
            10,
            "Prop Clip".to_string(),
            PathBuf::from("clip.mp4"),
            dur,
            true,
            true,
        );
        clip.timeline_start = start;

        let offset = (dur.micros * split_frac / 100).max(1).min(dur.micros - 1);
        let split_at = TimeCode::from_micros(start.micros + offset);

        let right = clip.split_at(split_at, 2);
        prop_assert!(right.is_some());
        if let Some(right) = right {
            prop_assert_eq!(clip.duration().micros + right.duration().micros, dur.micros);
            prop_assert_eq!(right.source_in, clip.source_out);
            prop_assert_eq!(right.timeline_start, split_at);
        }
    }

    #[test]
    fn prop_verify_boundary_types_clamped(
        v32 in any_f32_edge(),
        fb32 in any_f32_edge(),
        v64 in any_f64_edge(),
        fb64 in any_f64_edge(),
    ) {
        let out32 = FiniteF32::clamped(v32, 0.0, 10.0, fb32);
        prop_assert!(out32.is_finite() && (0.0..=10.0).contains(&out32));

        let out64 = FiniteF64::clamped(v64, -5.0, 5.0, fb64);
        prop_assert!(out64.is_finite() && (-5.0..=5.0).contains(&out64));

        let unit = UnitF32::clamped(v32);
        prop_assert!(unit.get().is_finite() && (0.0..=1.0).contains(&unit.get()));
    }
}
