use anyhow::Result;
use rodio::OutputStream;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Upper bound in case the output device disappears and never finishes the playback.
const MAX_PLAYBACK_DURATION: Duration = Duration::from_secs(10);
/// Time for the device to play what is already buffered when the source ends.
const DRAIN_DURATION: Duration = Duration::from_millis(200);

/// Plays the sound on the current default output device, blocking until it is over.
///
/// The output stream only lives for the duration of the playback because an open stream
/// prevents the system from going to sleep, even when it is silent.
pub fn play_sound(path: &Path) -> Result<()> {
  let file = BufReader::new(File::open(path)?);
  let (_stream, stream_handle) = OutputStream::try_default()?;
  let sink = stream_handle.play_once(file)?;

  let started_at = Instant::now();
  while !sink.empty() && started_at.elapsed() < MAX_PLAYBACK_DURATION {
    sleep(Duration::from_millis(50));
  }
  sleep(DRAIN_DURATION);

  Ok(())
}
