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
        let dur = TimeCode::from_micros(3_500_000);
        let mut clip = Clip::new(
            i + 1,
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
            track.clips.push(clip);
        }
    }
    project
}

fn run_iteration(base: &Project, frame_a: &ColorImage, frame_b: &ColorImage) -> usize {
    let mut acc = 0usize;

    // 1. Project JSON serialize + deserialize round-trips.
    for _ in 0..4 {
        let json = serde_json::to_string(base).expect("serialize project");
        acc ^= json.len();
        let decoded: Project = serde_json::from_str(&json).expect("deserialize project");
        acc ^= decoded.timeline.tracks[0].clips.len();
    }

    // 2. Timeline undo/redo snapshot churn.
    let mut history = TimelineHistory::new(32);
    let mut tl = base.timeline.clone();
    for _ in 0..16 {
        history.push_snapshot(&tl);
    }
    while let Some(prev) = history.undo(&tl) {
        tl = prev;
        acc ^= tl.tracks.len();
    }
    while let Some(next) = history.redo(&tl) {
        tl = next;
        acc ^= tl.tracks.len();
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
        let blended = blend_transition(frame_a, frame_b, *kind, 0.25 + idx as f32 * 0.15);
        acc ^= blended.pixels.len();
    }

    // 4. Audio envelope evaluation over stereo buffer.
    let mut audio = vec![0.5f32; 48_000 * 2];
    if let Some(clip) = base.timeline.tracks[0].clips.first() {
        apply_volume_envelope(&mut audio, TimeCode::ZERO, 48_000, 2, &clip.volume_envelope);
        acc ^= audio.len();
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
    let mut checksum = 0usize;
    for _ in 0..iters {
        checksum ^= run_iteration(&project, &frame_a, &frame_b);
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "allocator={alloc_name} iters={iters} total_ms={elapsed_ms:.2} per_iter_ms={:.2} checksum={checksum}",
        elapsed_ms / f64::from(iters)
    );
}
