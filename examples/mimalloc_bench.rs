//! Allocation benchmark for comparing the system allocator vs optional `mimalloc`
//! across representative video-editor CPU workloads (project JSON round-trip,
//! timeline undo/redo snapshots, frame transition blending, and audio envelope evaluation).

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use egui::{Color32, ColorImage};
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;
use video_editor::audio::envelope_eval::apply_volume_envelope;
use video_editor::core::clip::Clip;
use video_editor::core::envelope::CurveType;
use video_editor::core::history::TimelineHistory;
use video_editor::core::project::Project;
use video_editor::core::time::TimeCode;
use video_editor::core::transition::TransitionKind;
use video_editor::media::transition_blend::blend_transition;

fn build_sample_project() -> Project {
    let mut project = Project::default();
    let track_id = project.timeline.tracks[0].id;
    let mut cursor = TimeCode::ZERO;
    for i in 0..200u64 {
        let clip_id = project.timeline.next_id();
        let dur = TimeCode::from_micros(3_500_000);
        let mut clip = Clip::new(
            clip_id,
            track_id,
            format!("Clip #{i:03} — Vacation Scene"),
            PathBuf::from(format!("/media/clips/scene_{i:03}.mp4")),
            dur,
            true,
            true,
        );
        clip.timeline_start = cursor;
        clip.volume_envelope
            .add_node(TimeCode::from_micros(1_000_000), 0.75, CurveType::SmoothBezier);
        clip.volume_envelope
            .add_node(TimeCode::from_micros(2_500_000), 1.15, CurveType::EaseInOut);
        cursor += dur;
        if let Some(track) = project.timeline.get_track_mut(track_id) {
            track.add_clip(clip);
        }
    }
    project
}

#[inline]
fn mix(acc: u64, v: u64) -> u64 {
    acc.rotate_left(7).wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(v)
}

fn run_iteration(base: &Project, frame_a: &ColorImage, frame_b: &ColorImage) -> u64 {
    let mut acc = 0x517C_C1B7_2722_0A95u64;

    // 1. Project JSON serialize + deserialize round-trips.
    for _ in 0..4 {
        let json = serde_json::to_string(base).expect("serialize project");
        acc = mix(acc, json.len() as u64);
        let decoded: Project = black_box(serde_json::from_str(&json).expect("deserialize project"));
        let last_end = decoded.timeline.tracks[0]
            .clips
            .last()
            .map_or(0, |c| c.timeline_end().micros.cast_unsigned());
        acc = mix(acc, decoded.timeline.tracks[0].clips.len() as u64);
        acc = mix(acc, last_end);
    }

    // 2. Timeline undo/redo snapshot churn.
    let mut history = TimelineHistory::new(32);
    let mut tl = base.timeline.clone();
    for _ in 0..16 {
        history.push_snapshot(&tl);
    }
    while let Some(prev) = history.undo(&tl) {
        tl = black_box(prev);
        acc = mix(acc, tl.tracks[0].clips.len() as u64);
    }
    while let Some(next) = history.redo(&tl) {
        tl = black_box(next);
        acc = mix(acc, tl.tracks[0].clips.len() as u64);
    }

    // 3. Frame transition blending (640x360 RGBA frames).
    for (idx, kind) in [
        TransitionKind::CrossFade,
        TransitionKind::WipeLeft,
        TransitionKind::SlideUp,
        TransitionKind::ZoomIn,
    ]
    .iter()
    .enumerate()
    {
        let blended = black_box(blend_transition(frame_a, frame_b, *kind, 0.25 + idx as f32 * 0.15));
        let mid = blended.pixels[blended.pixels.len() / 2];
        let px_val = u64::from(u32::from_le_bytes(mid.to_array()));
        acc = mix(acc, px_val);
    }

    // 4. Audio envelope evaluation over stereo buffer.
    let mut audio = vec![0.5f32; 48_000 * 2];
    if let Some(clip) = base.timeline.tracks[0].clips.first() {
        apply_volume_envelope(&mut audio, TimeCode::ZERO, 48_000, 2, &clip.volume_envelope);
        let audio = black_box(audio);
        for &s in audio.iter().step_by(2048) {
            acc = mix(acc, u64::from(s.to_bits()));
        }
    }

    black_box(acc)
}

fn main() {
    let alloc_name = if cfg!(feature = "mimalloc") {
        "mimalloc"
    } else {
        "system"
    };
    let project = build_sample_project();
    let frame_a = ColorImage::new([640, 360], Color32::from_rgb(40, 120, 200));
    let frame_b = ColorImage::new([640, 360], Color32::from_rgb(210, 90, 60));

    // Warmup iteration (discarded).
    let _ = run_iteration(&project, &frame_a, &frame_b);

    let iters = 5;
    let t0 = Instant::now();
    let mut checksum = 0u64;
    for _ in 0..iters {
        checksum = mix(checksum, run_iteration(&project, &frame_a, &frame_b));
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "allocator={alloc_name} iters={iters} total_ms={elapsed_ms:.2} per_iter_ms={:.2} checksum={checksum:#018x}",
        elapsed_ms / f64::from(iters)
    );
}
