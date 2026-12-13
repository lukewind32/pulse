//! Natural speech with the Kokoro model, run on this PC through sherpa-onnx's C library.
//! The library is loaded only when needed, so Pulse still starts (and falls back to the Windows
//! voice) if the voice files are missing. Struct layouts follow c-api.h from sherpa-onnx 1.13.8,
//! the version get-voice.ps1 pins; update both together.

use std::ffi::{CString, c_char};
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;

use libloading::os::windows::{LOAD_WITH_ALTERED_SEARCH_PATH, Library};

type Text = *const c_char;

#[repr(C)]
struct Vits { model: Text, lexicon: Text, tokens: Text, data_dir: Text, noise_scale: f32, noise_scale_w: f32, length_scale: f32, dict_dir: Text }
#[repr(C)]
struct Matcha { acoustic_model: Text, vocoder: Text, lexicon: Text, tokens: Text, data_dir: Text, noise_scale: f32, length_scale: f32, dict_dir: Text }
#[repr(C)]
struct Kokoro { model: Text, voices: Text, tokens: Text, data_dir: Text, length_scale: f32, dict_dir: Text, lexicon: Text, lang: Text }
#[repr(C)]
struct Kitten { model: Text, voices: Text, tokens: Text, data_dir: Text, length_scale: f32 }
#[repr(C)]
struct Zipvoice { tokens: Text, encoder: Text, decoder: Text, vocoder: Text, data_dir: Text, lexicon: Text, feat_scale: f32, t_shift: f32, target_rms: f32, guidance_scale: f32 }
#[repr(C)]
struct Pocket { paths: [Text; 7], voice_embedding_cache_capacity: i32 }
#[repr(C)]
struct Supertonic { paths: [Text; 7] }
#[repr(C)]
struct Model { vits: Vits, num_threads: i32, debug: i32, provider: Text, matcha: Matcha, kokoro: Kokoro, kitten: Kitten, zipvoice: Zipvoice, pocket: Pocket, supertonic: Supertonic }
#[repr(C)]
struct Config { model: Model, rule_fsts: Text, max_num_sentences: i32, rule_fars: Text, silence_scale: f32 }
#[repr(C)]
struct Audio { samples: *const f32, n: i32, sample_rate: i32 }

type Create = unsafe extern "C" fn(*const Config) -> *const std::ffi::c_void;
type Destroy = unsafe extern "C" fn(*const std::ffi::c_void);
type Generate = unsafe extern "C" fn(*const std::ffi::c_void, Text, i32, f32) -> *const Audio;
type Free = unsafe extern "C" fn(*const Audio);

struct Engine {
    handle: *const std::ffi::c_void,
    generate: Generate,
    free: Free,
    destroy: Destroy,
    _library: Library, // must outlive the function pointers
}

impl Engine {
    fn load(root: &Path) -> Option<Engine> {
        if !root.join("ready").is_file() {
            return None;
        }
        let path = |p: &str| CString::new(root.join(p).to_string_lossy().replace('/', "\\")).ok();
        let (model, voices) = (path(r"model\model.onnx")?, path(r"model\voices.bin")?);
        let (tokens, data) = (path(r"model\tokens.txt")?, path(r"model\espeak-ng-data")?);
        let provider = CString::new("cpu").ok()?;
        let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).clamp(2, 8));
        unsafe {
            let library = Library::load_with_flags(root.join(r"engine\lib\sherpa-onnx-c-api.dll"), LOAD_WITH_ALTERED_SEARCH_PATH).ok()?;
            let create: Create = *library.get(b"SherpaOnnxCreateOfflineTts\0").ok()?;
            let destroy: Destroy = *library.get(b"SherpaOnnxDestroyOfflineTts\0").ok()?;
            let generate: Generate = *library.get(b"SherpaOnnxOfflineTtsGenerate\0").ok()?;
            let free: Free = *library.get(b"SherpaOnnxDestroyOfflineTtsGeneratedAudio\0").ok()?;
            // All-zero means "not set" for every field.
            let mut config: Config = std::mem::zeroed();
            config.model.num_threads = threads as i32;
            config.model.provider = provider.as_ptr();
            config.model.kokoro.model = model.as_ptr();
            config.model.kokoro.voices = voices.as_ptr();
            config.model.kokoro.tokens = tokens.as_ptr();
            config.model.kokoro.data_dir = data.as_ptr();
            config.model.kokoro.length_scale = 1.0;
            config.rule_fsts = null();
            config.max_num_sentences = 1;
            config.silence_scale = 0.2;
            let handle = create(&config);
            (!handle.is_null()).then_some(Engine { handle, generate, free, destroy, _library: library })
        }
    }

    /// Speaks `text` in voice `sid` and returns it as a WAV file.
    fn speak(&self, text: &str, sid: i32) -> Option<Vec<u8>> {
        let text = CString::new(text.replace('\0', "")).ok()?;
        unsafe {
            let audio = (self.generate)(self.handle, text.as_ptr(), sid, 1.0);
            if audio.is_null() {
                return None;
            }
            let a = &*audio;
            let wav = (!a.samples.is_null() && a.n > 0)
                .then(|| wav(std::slice::from_raw_parts(a.samples, a.n as usize), a.sample_rate as u32));
            (self.free)(audio);
            wav
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        unsafe { (self.destroy)(self.handle) }
    }
}

fn wav(samples: &[f32], rate: u32) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + size).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&size.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    out
}

pub fn base64(data: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { SET[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

struct Job {
    generation: u64,
    text: String, // empty: just load the model
    sid: i32,
}

/// A background thread that owns the model. Results arrive through `send` as base64 WAV,
/// or None when this voice could not be used.
pub struct Speaker {
    jobs: Sender<Job>,
    live: Arc<AtomicU64>,
}

impl Speaker {
    pub fn start(root: PathBuf, send: impl Fn(u64, Option<String>) + Send + 'static) -> Speaker {
        let (jobs, queue) = channel::<Job>();
        let live = Arc::new(AtomicU64::new(0));
        let newest = live.clone();
        std::thread::spawn(move || {
            let mut engine: Option<Engine> = None;
            loop {
                let job = match queue.recv_timeout(Duration::from_secs(600)) {
                    Ok(job) => job,
                    Err(RecvTimeoutError::Timeout) => {
                        engine = None; // give the memory back after ten quiet minutes
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                };
                if job.generation < newest.load(Ordering::Relaxed) {
                    continue; // the user has moved on
                }
                if engine.is_none() {
                    engine = Engine::load(&root);
                }
                if !job.text.is_empty() {
                    let audio = engine.as_ref().and_then(|e| e.speak(&job.text, job.sid));
                    send(job.generation, audio.map(|w| base64(&w)));
                }
            }
        });
        Speaker { jobs, live }
    }

    pub fn say(&self, generation: u64, text: String, sid: i32) {
        let _ = self.jobs.send(Job { generation, text, sid });
    }

    /// Drops anything queued before `generation`.
    pub fn hush(&self, generation: u64) {
        self.live.store(generation, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the installed voice files: cargo test --release -- --ignored --nocapture
    #[test]
    #[ignore]
    fn speaks_with_installed_voice() {
        let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join(r"Programs\Pulse\kokoro");
        let started = std::time::Instant::now();
        let engine = Engine::load(&root).expect("voice files load");
        println!("loaded in {:?}", started.elapsed());
        for sid in [1, 5, 9] {
            let started = std::time::Instant::now();
            let audio = engine.speak("Sure. Mount Fuji is the tallest mountain in Japan.", sid).expect("audio");
            println!("voice {sid}: {:.1} s of speech in {:?}", (audio.len() - 44) as f32 / 48000.0, started.elapsed());
            std::fs::write(std::env::temp_dir().join(format!("pulse-voice-{sid}.wav")), &audio).unwrap();
            assert!(audio.len() > 48000);
        }
    }
}
