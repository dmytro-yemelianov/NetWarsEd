//! Measures CPU scene construction and modern batch preparation, not GPU time.
use netwars_client::{
    classic_models::local_models,
    draw::{RenderBuffer, Viewport},
    spatial::{FlightScene, PilotInput},
};
use netwars_modern::batch::{Batch, Vertex};
use netwars_spatial::Input;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    hint::black_box,
    sync::atomic::{AtomicUsize, Ordering},
    time::Instant,
};

struct CountingAlloc;
static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static A: CountingAlloc = CountingAlloc;

fn main() {
    let combat = std::env::args().skip(1).any(|arg| arg == "--combat");
    let classic_visual = std::env::args()
        .skip(1)
        .any(|arg| arg == "--classic-visual");
    let mut scene = FlightScene::mission();
    if !classic_visual {
        scene.set_smooth_geometry(true);
    }
    if combat {
        scene.restart_at_level(4);
        scene.stage_intro_frame();
    } else {
        for _ in 0..256 {
            scene.tick(Input::default());
        }
    }
    let viewport = Viewport::new(640.0, 350.0);
    let models = local_models();
    let mut commands = RenderBuffer::new();
    let mut batch = Batch::default();
    let mut render_times = Vec::new();
    let mut batch_times = Vec::new();
    let mut simulation_times = Vec::new();
    let mut render_allocs = Vec::new();
    let mut peak_commands = 0;
    let mut peak_vertices = 0;
    let mut peak_enemies = 0;
    let mut peak_player_bullets = 0;
    let mut peak_hostile_missiles = 0;
    let frames = if combat { 1100 } else { 2100 };
    for frame in 0..frames {
        if combat {
            let simulation_start = Instant::now();
            scene.tick_with_controls(PilotInput {
                flight: Input {
                    accelerate: frame < 140,
                    yaw_right: (40..90).contains(&frame),
                    pitch_up: (90..130).contains(&frame),
                    fire: (50..1000).contains(&frame),
                    ..Input::default()
                },
                missile: frame % 48 == 0,
            });
            if frame >= 100 {
                simulation_times.push(simulation_start.elapsed().as_nanos());
            }
        }
        let alloc_before = ALLOC_COUNT.load(Ordering::Relaxed);
        let start = Instant::now();
        commands.clear();
        scene.render(&viewport, &mut commands);
        let rendered = Instant::now();
        let scene_alloc = ALLOC_COUNT.load(Ordering::Relaxed) - alloc_before;
        batch.build(&commands, models.as_deref());
        let batched = Instant::now();
        black_box(&batch.vertices);
        peak_commands = peak_commands.max(commands.commands.len());
        peak_vertices = peak_vertices.max(batch.vertices.len());
        peak_enemies = peak_enemies.max(
            scene
                .enemies
                .iter()
                .filter(|enemy| enemy.active > 0)
                .count(),
        );
        peak_player_bullets = peak_player_bullets.max(
            scene
                .bullets
                .iter()
                .filter(|bullet| bullet.remaining > 0)
                .count(),
        );
        peak_hostile_missiles = peak_hostile_missiles.max(
            scene
                .hostile_missiles
                .iter()
                .filter(|missile| missile.active > 0)
                .count(),
        );
        if frame >= 100 {
            render_times.push(rendered.duration_since(start).as_nanos());
            batch_times.push(batched.duration_since(rendered).as_nanos());
            render_allocs.push(scene_alloc);
        }
    }
    render_times.sort_unstable();
    batch_times.sort_unstable();
    simulation_times.sort_unstable();
    render_allocs.sort_unstable();
    let n = render_times.len();
    let bytes = batch.vertices.len() * std::mem::size_of::<Vertex>();
    let simulation_p95 = if simulation_times.is_empty() {
        0.0
    } else {
        simulation_times[simulation_times.len() * 95 / 100] as f64 / 1000.0
    };
    println!("scenario={} samples={n} simulation_p95_us={simulation_p95:.1} scene_median_us={:.1} scene_p95_us={:.1} scene_alloc_median={} scene_alloc_p95={} batch_median_us={:.1} batch_p95_us={:.1} commands={} vertices={} upload_bytes={} peak_commands={peak_commands} peak_vertices={peak_vertices} peak_enemies={peak_enemies} peak_player_bullets={peak_player_bullets} peak_hostile_missiles={peak_hostile_missiles} gpu_draws_per_frame=1 classic_assets={}",
        if combat { "combat" } else { "static" },
        render_times[n / 2] as f64 / 1000.0, render_times[n * 95 / 100] as f64 / 1000.0,
        render_allocs[n / 2], render_allocs[n * 95 / 100],
        batch_times[n / 2] as f64 / 1000.0, batch_times[n * 95 / 100] as f64 / 1000.0,
        commands.commands.len(), batch.vertices.len(), bytes, models.is_some());
}
