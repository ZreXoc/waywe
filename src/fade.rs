use std::time::{Duration, Instant};

const FRAME_INTERVAL: Duration = Duration::from_micros(16_667);

#[derive(Clone, Copy)]
enum Phase {
    Out(usize),
    Loading,
    In,
}

pub struct Fade {
    phase: Phase,
    started: Instant,
    next_frame: Instant,
    half_duration: Duration,
    last_opacity: Option<u8>,
}

pub struct Frame {
    pub opacity: u8,
    pub load: Option<usize>,
    pub complete: bool,
}

impl Fade {
    pub fn new(index: usize, duration: Duration, now: Instant) -> Self {
        Self {
            phase: Phase::Out(index),
            started: now,
            next_frame: now,
            half_duration: (duration / 2).max(Duration::from_nanos(1)),
            last_opacity: None,
        }
    }

    pub fn waiting_for_video(&self) -> bool {
        matches!(self.phase, Phase::Loading)
    }

    pub fn video_ready(&mut self, now: Instant) {
        if self.waiting_for_video() {
            self.phase = Phase::In;
            self.started = now;
            self.next_frame = now;
        }
    }

    pub fn wait(&self, now: Instant) -> Option<Duration> {
        if self.waiting_for_video() {
            None
        } else {
            Some(self.next_frame.saturating_duration_since(now))
        }
    }

    pub fn tick(&mut self, now: Instant) -> Option<Frame> {
        if self.waiting_for_video() || now < self.next_frame {
            return None;
        }
        let progress = (now.saturating_duration_since(self.started).as_secs_f64()
            / self.half_duration.as_secs_f64())
        .min(1.0);
        let opacity = match self.phase {
            Phase::Out(_) => progress,
            Phase::In => 1.0 - progress,
            Phase::Loading => unreachable!(),
        };
        let opacity = (opacity * 255.0).round() as u8;
        self.next_frame = (now + FRAME_INTERVAL).min(self.started + self.half_duration);
        let mut frame = Frame {
            opacity,
            load: None,
            complete: false,
        };
        if progress >= 1.0 {
            match self.phase {
                Phase::Out(index) => {
                    self.phase = Phase::Loading;
                    frame.load = Some(index);
                }
                Phase::In => frame.complete = true,
                Phase::Loading => unreachable!(),
            }
        }
        if self.last_opacity == Some(opacity) && frame.load.is_none() && !frame.complete {
            return None;
        }
        self.last_opacity = Some(opacity);
        Some(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_covers_video_before_loading_and_clears_mask_after_ready() {
        let t = Instant::now();
        let mut fade = Fade::new(3, Duration::from_millis(400), t);
        let first = fade.tick(t).unwrap();
        assert_eq!(first.opacity, 0);
        assert!(first.load.is_none());
        assert!(fade.tick(t + Duration::from_millis(5)).is_none());
        let middle = fade.tick(t + Duration::from_millis(100)).unwrap();
        assert_eq!(middle.opacity, 128);
        let black = fade.tick(t + Duration::from_millis(200)).unwrap();
        assert_eq!(black.opacity, 255);
        assert_eq!(black.load, Some(3));
        assert!(!black.complete);
        assert!(fade.tick(t + Duration::from_secs(5)).is_none());
        assert!(fade.wait(t + Duration::from_secs(5)).is_none());
        fade.video_ready(t + Duration::from_secs(5));
        assert!(fade.tick(t + Duration::from_secs(5)).is_none());
        assert_eq!(
            fade.tick(t + Duration::from_millis(5100)).unwrap().opacity,
            128
        );
        let end = fade.tick(t + Duration::from_millis(5200)).unwrap();
        assert_eq!(end.opacity, 0);
        assert!(end.complete);
        assert!(end.load.is_none());
    }

    #[test]
    fn delayed_frames_still_finish_at_phase_deadlines() {
        let t = Instant::now();
        let mut fade = Fade::new(1, Duration::from_millis(2), t);
        assert_eq!(fade.tick(t + Duration::from_secs(1)).unwrap().load, Some(1));
        fade.video_ready(t + Duration::from_secs(2));
        assert!(fade.tick(t + Duration::from_secs(3)).unwrap().complete);
    }
}
