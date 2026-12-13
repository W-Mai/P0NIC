//! Native crowd rasterization. Give each worker a consecutive segment of
//! the visible list, then merge in submission order. Equal-depth samples
//! therefore resolve exactly as in a single pass. No shared mutable pixels,
//! graphics handles, simulation state or UI dependencies cross threads.
use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver, SyncSender};

use mirui_sprite_stack::raster::{Frame, Workspace};

use super::{Actor, Camera, Fixed, SceneCanvas, draw_batch};

const MAX_HELPERS: usize = 3;
const MIN_BATCH: usize = 12;

struct Batch {
    actors: Vec<Actor>,
    /// Only return covered samples. The canvas itself stays on its thread.
    samples: Vec<(u32, Fixed, [u8; 4])>,
}

struct Worker {
    submit: SyncSender<(Camera, [u16; 2], Batch)>,
    done: Receiver<Batch>,
    available: Option<Batch>,
}

impl Worker {
    fn start() -> Option<Self> {
        let (submit, todo) = mpsc::sync_channel::<(Camera, [u16; 2], Batch)>(1);
        let (reply, done) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("arena-voxels".to_owned())
            .spawn(move || {
                let mut target: Option<(Frame, Workspace)> = None;
                while let Ok((cam, pixels, mut job)) = todo.recv() {
                    let [w, h] = pixels.map(usize::from);
                    if target
                        .as_ref()
                        .is_none_or(|(f, _)| (f.width, f.height) != (w, h))
                    {
                        let (Ok(frame), Ok(work)) = (Frame::new(w, h), Workspace::new(w, h)) else {
                            break;
                        };
                        target = Some((frame, work));
                    }
                    let (frame, work) = target.as_mut().unwrap();
                    job.samples.clear();
                    job.samples.reserve(w * h);
                    work.with_canvas(frame, |tile| {
                        tile.depth.fill(Fixed::MAX);
                        draw_batch(&job.actors, cam, pixels, tile);
                        let colors = tile.color.bytes.as_chunks::<4>().0;
                        for (i, &depth) in tile.depth.iter().enumerate() {
                            if depth != Fixed::MAX {
                                job.samples.push((i as u32, depth, colors[i]));
                            }
                        }
                    });
                    if reply.send(job).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            submit,
            done,
            available: Some(Batch {
                actors: Vec::with_capacity(super::super::CAP / 2),
                samples: Vec::new(),
            }),
        })
    }

    fn submit(&mut self, actors: &[Actor], cam: Camera, pixels: [u16; 2]) {
        if let Some(mut job) = self.available.take() {
            job.actors.clear();
            job.actors.extend_from_slice(actors);
            let _ = self.submit.send((cam, pixels, job));
        }
    }

    fn merge(&mut self, tile: &mut SceneCanvas<'_, '_>) -> bool {
        let Ok(job) = self.done.recv() else {
            return false;
        };
        let colors = tile.color.bytes.as_chunks_mut::<4>().0;
        for &(i, d, c) in &job.samples {
            let i = i as usize;
            if d <= tile.depth[i] {
                tile.depth[i] = d;
                colors[i] = c;
            }
        }
        self.available = Some(job);
        true
    }
}

thread_local! {
    static HELPERS: RefCell<Vec<Worker>> = RefCell::new({
        let cores=std::thread::available_parallelism().map_or(1,usize::from);
        (0..(cores-1).min(MAX_HELPERS)).filter_map(|_|Worker::start()).collect()
    });
}

pub(super) fn draw(
    actors: &[Actor],
    cam: Camera,
    pixels: [u16; 2],
    tile: &mut SceneCanvas<'_, '_>,
) {
    HELPERS.with_borrow_mut(|workers| {
        let n = workers
            .len()
            .min((actors.len() / MIN_BATCH).saturating_sub(1));
        let batch = |i| &actors[actors.len() * i / (n + 1)..actors.len() * (i + 1) / (n + 1)];
        for (i, worker) in workers[..n].iter_mut().enumerate() {
            worker.submit(batch(i + 1), cam, pixels);
        }
        draw_batch(batch(0), cam, pixels, tile);
        for (i, worker) in workers[..n].iter_mut().enumerate() {
            if !worker.merge(tile) {
                // A failed worker or resize must not lose any character.
                draw_batch(batch(i + 1), cam, pixels, tile);
            }
        }
        workers.retain(|w| w.available.is_some());
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::EnemyId;
    use crate::view::arena::{camera, stage::enemy_stack};
    use mirui_sprite_stack::Pose;

    #[test]
    fn parallel_crowds_match_serial_depth_and_color_even_on_ties_and_resize() {
        let actors: Vec<_> = (0..72)
            .map(|i| {
                // Every fourth group repeats a position with different flash.
                let n = i % 18;
                Actor::new(
                    enemy_stack(EnemyId::Hakimi, Fixed::ONE, false),
                    Pose {
                        position: [
                            Fixed::from_int(n % 6 * 25 - 65),
                            Fixed::ZERO,
                            Fixed::from_int(n / 6 * 35 - 44),
                        ],
                        yaw: Fixed::from_int(n * 13),
                        pitch: Fixed::ZERO,
                        roll: Fixed::from_int(n % 5),
                    },
                )
                .with_flash(Fixed::from_ratio(i / 18, 3))
            })
            .collect();
        for (width, height, perspective) in [(163, 95, false), (180, 101, true), (163, 95, true)] {
            let pixels = [width as u16, height as u16];
            let mut cam = camera::camera([Fixed::ZERO; 3]);
            if perspective {
                cam.pitch = Fixed::from_int(22);
                cam.focal_distance = Some(Fixed::from_int(260));
                cam.scale = Fixed::from_ratio(3, 2);
            }
            let mut frame = Frame::new(width, height).unwrap();
            let mut work = Workspace::new(width, height).unwrap();
            work.with_canvas(&mut frame, |tile| {
                tile.depth.fill(Fixed::MAX);
                tile.color.bytes.fill(0);
                draw_batch(&actors, cam, pixels, tile);
                let expected = (tile.depth.to_vec(), tile.color.bytes.to_vec());
                tile.depth.fill(Fixed::MAX);
                tile.color.bytes.fill(0);
                draw(&actors, cam, pixels, tile);
                assert!(expected.0 == tile.depth && expected.1 == tile.color.bytes);
            });
        }
    }
}
