//! Profile thumbnails: still images drawn one at a time on a worker thread, kept for the 64 most
//! recently shown profiles, plus one live preview for the card under the pointer.

use std::collections::{HashMap, HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};

use egui::{ColorImage, TextureHandle, TextureOptions};

use super::render::{draw, feed_live, feed_sample};
use crate::profile::Profile;
use crate::scene::Scene;
use crate::widgets::Resources;

/// Image px a thumbnail fits in.
const SIZE: [f32; 2] = [440.0, 240.0];
/// Still images kept in memory.
const KEEP: usize = 64;
/// A card goes live after the pointer rests on it this long.
const HOVER_DELAY: Duration = Duration::from_millis(300);
/// Live preview frame interval.
const LIVE_FRAME: Duration = Duration::from_millis(120);

#[derive(Clone)]
struct Job {
    name: String,
    path: PathBuf,
    modified: Option<SystemTime>,
    /// Live frame number, or `None` for the still image.
    live: Option<u32>,
}

struct Done {
    name: String,
    modified: Option<SystemTime>,
    live: Option<u32>,
    result: Result<ColorImage, String>,
}

/// What a card can show.
pub enum Thumb<'a> {
    Ready(&'a TextureHandle),
    Failed(&'a str),
    Waiting,
}

enum Entry {
    Ready(TextureHandle),
    Failed(String),
}

struct Cached {
    entry: Entry,
    modified: Option<SystemTime>,
}

/// Work shared with the worker thread.
#[derive(Default)]
struct Queue {
    state: Mutex<QueueState>,
    wake: Condvar,
}

#[derive(Default)]
struct QueueState {
    /// Jobs the worker takes from the front; the UI replaces the list every frame.
    jobs: Vec<Job>,
    /// Still images the worker has taken and the UI hasn't received yet: not asked for again.
    taken: HashSet<String>,
}

struct Live {
    name: String,
    path: PathBuf,
    since: Instant,
    phase: u32,
    texture: Option<TextureHandle>,
    asked_at: Option<Instant>,
}

pub struct Thumbs {
    queue: Arc<Queue>,
    done: Option<Receiver<Done>>,
    cache: HashMap<String, Cached>,
    /// Least recently shown first.
    order: VecDeque<String>,
    /// Still images wanted this frame, in the order cards were drawn.
    wanted: Vec<Job>,
    live: Option<Live>,
    hovered: Option<(String, PathBuf)>,
}

impl Default for Thumbs {
    fn default() -> Self {
        Self {
            queue: Arc::new(Queue::default()),
            done: None,
            cache: HashMap::new(),
            order: VecDeque::new(),
            wanted: Vec::new(),
            live: None,
            hovered: None,
        }
    }
}

impl Thumbs {
    /// The still image of a profile that's on screen now; asks for it when missing or out of date.
    pub fn get(&mut self, name: &str, path: &Path, modified: Option<SystemTime>) -> Thumb<'_> {
        if let Some(i) = self.order.iter().position(|n| n == name) {
            self.order.remove(i);
        }
        self.order.push_back(name.to_owned());
        let fresh = self.cache.get(name).is_some_and(|c| c.modified == modified);
        if !fresh && !self.wanted.iter().any(|j| j.name == name) {
            self.wanted.push(Job {
                name: name.to_owned(),
                path: path.to_owned(),
                modified,
                live: None,
            });
        }
        match self.cache.get(name).map(|c| &c.entry) {
            Some(Entry::Ready(texture)) => Thumb::Ready(texture),
            // A broken file isn't tried again until it changes.
            Some(Entry::Failed(error)) => Thumb::Failed(error),
            None => Thumb::Waiting,
        }
    }

    /// The card under the pointer this frame, if any.
    pub fn hover(&mut self, name: &str, path: &Path) {
        self.hovered = Some((name.to_owned(), path.to_owned()));
    }

    /// The live preview of `name`, once it has a frame.
    pub fn live(&self, name: &str) -> Option<&TextureHandle> {
        self.live
            .as_ref()
            .filter(|l| l.name == name)
            .and_then(|l| l.texture.as_ref())
    }

    #[cfg(test)]
    pub fn kept(&self) -> usize {
        self.cache.len()
    }

    /// Takes finished images, drops the oldest past `KEEP`, and hands the worker this frame's list.
    pub fn end_frame(&mut self, ctx: &egui::Context) {
        let done: Vec<Done> = self
            .done
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        let received: Vec<String> = done
            .iter()
            .filter(|d| d.live.is_none())
            .map(|d| d.name.clone())
            .collect();
        for d in done {
            match d.live {
                Some(phase) => {
                    if let (Some(live), Ok(image)) = (&mut self.live, d.result)
                        && live.name == d.name
                    {
                        live.phase = phase + 1;
                        match &mut live.texture {
                            Some(t) => t.set(image, TextureOptions::LINEAR),
                            None => {
                                live.texture = Some(ctx.load_texture(
                                    format!("live-{}", d.name),
                                    image,
                                    TextureOptions::LINEAR,
                                ))
                            }
                        }
                    }
                }
                None => {
                    let entry = match d.result {
                        Ok(image) => Entry::Ready(ctx.load_texture(
                            format!("thumb-{}", d.name),
                            image,
                            TextureOptions::LINEAR,
                        )),
                        Err(e) => Entry::Failed(e),
                    };
                    self.cache.insert(
                        d.name,
                        Cached {
                            entry,
                            modified: d.modified,
                        },
                    );
                }
            }
        }
        while self.cache.len() > KEEP {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.cache.remove(&oldest);
        }

        let mut jobs = Vec::new();
        match (self.hovered.take(), &mut self.live) {
            (Some((name, _)), Some(live)) if live.name == name => {
                let due = live.asked_at.is_none_or(|t| t.elapsed() >= LIVE_FRAME);
                if live.since.elapsed() >= HOVER_DELAY && due {
                    live.asked_at = Some(Instant::now());
                    jobs.push(Job {
                        name: live.name.clone(),
                        path: live.path.clone(),
                        modified: None,
                        live: Some(live.phase),
                    });
                }
                ctx.request_repaint_after(LIVE_FRAME);
            }
            (Some((name, path)), _) => {
                self.live = Some(Live {
                    name,
                    path,
                    since: Instant::now(),
                    phase: 0,
                    texture: None,
                    asked_at: None,
                });
                ctx.request_repaint_after(HOVER_DELAY);
            }
            (None, _) => self.live = None,
        }
        jobs.append(&mut self.wanted);
        if !jobs.is_empty() {
            self.start(ctx);
        }
        let mut queue = self.queue.state.lock().unwrap_or_else(|p| p.into_inner());
        for name in &received {
            queue.taken.remove(name);
        }
        // A still being drawn now isn't asked for twice.
        jobs.retain(|j| j.live.is_some() || !queue.taken.contains(&j.name));
        // Cards scrolled away are dropped: only this frame's list is left.
        queue.jobs = jobs;
        drop(queue);
        self.queue.wake.notify_one();
    }

    fn start(&mut self, ctx: &egui::Context) {
        if self.done.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let queue = self.queue.clone();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("thumbnails".into())
            .spawn(move || worker(&queue, &tx, &ctx));
        if let Err(e) = spawned {
            tracing::error!(error = %e, "thumbnail thread");
        }
        self.done = Some(rx);
    }
}

fn worker(queue: &Queue, out: &Sender<Done>, ctx: &egui::Context) {
    let resources = match Resources::load() {
        Ok(r) => r,
        Err(e) => {
            tracing::error!("thumbnails: {e:#}");
            return;
        }
    };
    loop {
        let job = {
            let mut state = queue.state.lock().unwrap_or_else(|p| p.into_inner());
            while state.jobs.is_empty() {
                state = queue.wake.wait(state).unwrap_or_else(|p| p.into_inner());
            }
            let job = state.jobs.remove(0);
            if job.live.is_none() {
                state.taken.insert(job.name.clone());
            }
            job
        };
        // One bad profile becomes a ⚠ card instead of stopping the rest (in builds that unwind).
        let result = catch_unwind(AssertUnwindSafe(|| render(&job, &resources)))
            .unwrap_or_else(|_| Err("the renderer crashed on this profile".into()));
        let done = Done {
            name: job.name,
            modified: job.modified,
            live: job.live,
            result,
        };
        if out.send(done).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

fn render(job: &Job, resources: &Resources) -> Result<ColorImage, String> {
    let profile = Profile::load(&job.path).map_err(|e| format!("{e:#}"))?;
    let mut scene = Scene::build(&profile, resources).map_err(|e| format!("{e:#}"))?;
    let (w, h) = scene.size;
    let fit = (SIZE[0] / w.max(1.0)).min(SIZE[1] / h.max(1.0)).min(1.5);
    let dpi = fit / scene.scale;
    let now = Instant::now();
    match job.live {
        Some(phase) => feed_live(&mut scene, now, phase),
        None => feed_sample(&mut scene, now),
    }
    let pixmap = draw(&mut scene, dpi, now).map_err(|e| format!("{e:#}"))?;
    let size = [pixmap.width() as usize, pixmap.height() as usize];
    Ok(ColorImage::from_rgba_premultiplied(size, pixmap.data()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_a_profile_and_reports_a_broken_one() {
        let res = Resources::load().unwrap();
        let job = |path: &str| Job {
            name: "x".into(),
            path: PathBuf::from(path),
            modified: None,
            live: None,
        };
        let image = render(&job("assets/profiles/default.toml"), &res).unwrap();
        assert!(image.size[0] as f32 <= SIZE[0] + 1.0 && image.size[1] as f32 <= SIZE[1] + 1.0);
        let live = render(
            &Job {
                live: Some(3),
                ..job("assets/profiles/gamepad.toml")
            },
            &res,
        );
        assert!(live.is_ok());
        assert!(render(&job("assets/profiles/missing.toml"), &res).is_err());
    }

    #[test]
    fn a_still_being_drawn_is_not_asked_for_again() {
        let ctx = egui::Context::default();
        let mut thumbs = Thumbs::default();
        thumbs.queue.state.lock().unwrap().taken.insert("a".into());
        for name in ["a", "b"] {
            thumbs.get(name, Path::new("missing.toml"), None);
        }
        thumbs.end_frame(&ctx);
        let state = thumbs.queue.state.lock().unwrap();
        assert!(
            !state.jobs.iter().any(|j| j.name == "a"),
            "a is being drawn"
        );
        assert!(
            state.jobs.iter().any(|j| j.name == "b") || state.taken.contains("b"),
            "b went to the worker"
        );
    }

    #[test]
    fn keeps_at_most_64_and_asks_for_missing_ones() {
        let ctx = egui::Context::default();
        let mut thumbs = Thumbs::default();
        for i in 0..100 {
            let name = format!("p{i}");
            assert!(matches!(
                thumbs.get(&name, Path::new("x.toml"), None),
                Thumb::Waiting
            ));
            thumbs.cache.insert(
                name,
                Cached {
                    entry: Entry::Failed("x".into()),
                    modified: None,
                },
            );
        }
        // Not started: nothing is drawn, only the cache is trimmed.
        thumbs.wanted.clear();
        thumbs.end_frame(&ctx);
        assert_eq!(thumbs.kept(), KEEP);
        assert!(matches!(
            thumbs.get("p99", Path::new("x.toml"), None),
            Thumb::Failed(_)
        ));
        assert!(matches!(
            thumbs.get("p0", Path::new("x.toml"), None),
            Thumb::Waiting
        ));
    }
}
