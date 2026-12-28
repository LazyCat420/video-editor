use proptest::prelude::*;
use std::path::PathBuf;
use video_editor::assert_all_finite;
use video_editor::audio::envelope_eval::apply_volume_envelope;
use video_editor::core::clip::Clip;
use video_editor::core::envelope::{CurveType, VolumeEnvelope};
use video_editor::core::time::TimeCode;

// one-source: allow — separate workspace crate integration test target cannot share a private proptest strategy from ve-core without adding proptest to ve-core's non-dev dependencies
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

proptest! {
    #[test]
    fn prop_audio_envelope_eval_stays_finite(
        gain_a in any_f32_edge(),
        gain_b in any_f32_edge(),
        eval_ms in 0i64..20_000,
        sample_in in -1.0f32..1.0f32,
    ) {
        let mut env = VolumeEnvelope::new();
        env.add_node(TimeCode::ZERO, gain_a, CurveType::SmoothBezier);
        env.add_node(TimeCode::from_micros(10_000_000), gain_b, CurveType::Linear);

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
}
