use std::time::Duration;

#[derive(Default)]
pub struct Profile {
    menu: Vec<Sample>,
    mission: Vec<Sample>,
    pub ticks: u64,
}

struct Sample {
    interval: f64,
    scene: f64,
    batch: f64,
    submit: f64,
}

impl Profile {
    pub fn record(
        &mut self,
        mission: bool,
        interval: f64,
        scene: Duration,
        batch: Duration,
        submit: Duration,
        ticks: u64,
    ) {
        let sample = Sample {
            interval,
            scene: scene.as_secs_f64(),
            batch: batch.as_secs_f64(),
            submit: submit.as_secs_f64(),
        };
        if mission {
            self.mission.push(sample);
            self.ticks = ticks;
        } else {
            self.menu.push(sample);
        }
    }

    pub fn report(&self) {
        fn line(name: &str, samples: &[Sample]) {
            if samples.is_empty() {
                return;
            }
            let mut frame: Vec<_> = samples.iter().map(|s| s.interval).collect();
            let mut scene: Vec<_> = samples.iter().map(|s| s.scene).collect();
            let mut batch: Vec<_> = samples.iter().map(|s| s.batch).collect();
            let mut submit: Vec<_> = samples.iter().map(|s| s.submit).collect();
            for list in [&mut frame, &mut scene, &mut batch, &mut submit] {
                list.sort_by(f64::total_cmp);
            }
            let n = samples.len();
            let avg_fps = n as f64 / frame.iter().sum::<f64>();
            println!("profile {name}: frames={n} fps={avg_fps:.1} interval_p95_ms={:.2} scene_p95_ms={:.2} batch_p95_ms={:.2} submit_p95_ms={:.2}",
                frame[n * 95 / 100] * 1000.0, scene[n * 95 / 100] * 1000.0,
                batch[n * 95 / 100] * 1000.0, submit[n * 95 / 100] * 1000.0);
        }
        line("menu", &self.menu);
        line("mission", &self.mission);
        println!("profile mission simulation ticks={}", self.ticks);
    }
}
