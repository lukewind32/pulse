//! Pulse's ears. The speech recogniser built into Windows (SAPI) listens only for the wake phrase. A
//! question is then recorded straight from the microphone, ended by a stretch of silence, saved for
//! Whisper, turned into text and deleted.

use std::collections::VecDeque;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread::{JoinHandle, sleep};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::Speech::*;
use windows::Win32::System::Com::*;
use windows::core::{HSTRING, Interface, PCWSTR, w};

const NO_WINDOW: u32 = 0x0800_0000;
const RATE: u32 = 16000;
const FRAME_BYTES: usize = RATE as usize / 10 * 2; // tenths of a second, 16-bit mono

type Send_ = Arc<dyn Fn(Value) + Send + Sync>;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Paused,
    Wake,
    Listen,
}

struct State {
    mode: Mode,
    session: u32,  // changes whenever a new question should be recorded
    barge: bool,   // how the current recording should behave
    patient: bool,
    quit: bool,
}

impl State {
    fn set(&mut self, next: Mode) {
        if next == Mode::Listen {
            self.session += 1;
        }
        self.mode = next;
    }

    fn listen(&mut self, interrupting: bool, wait_long: bool) {
        // While already listening for an interruption, keep that recording: more sentences or a follow-up may arrive.
        let running = self.mode == Mode::Listen && self.barge;
        self.barge = interrupting;
        self.patient = wait_long;
        if !running {
            self.set(Mode::Listen);
        }
    }
}

pub struct Voice {
    state: Arc<Mutex<State>>,
    threads: Vec<JoinHandle<()>>,
}

impl Voice {
    /// `dir` holds the temporary recording. Events arrive through `send`.
    pub fn start(dir: &Path, phrase: &str, send: impl Fn(Value) + Send + Sync + 'static) -> Option<Voice> {
        std::fs::create_dir_all(dir).ok()?;
        let state = Arc::new(Mutex::new(State { mode: Mode::Wake, session: 0, barge: false, patient: false, quit: false }));
        let send: Send_ = Arc::new(send);
        let (phrase, wake_state, wake_send) = (phrase.to_string(), state.clone(), send.clone());
        let wake = std::thread::spawn(move || {
            if let Err(why) = unsafe { wake_loop(&phrase, &wake_state, &wake_send, None) } {
                wake_send(json!({ "event": "error", "message": why.message() }));
            }
        });
        let (record_state, wav) = (state.clone(), dir.join("question.wav"));
        let recorder = std::thread::spawn(move || {
            let mut handled = 0;
            loop {
                let next = {
                    let s = record_state.lock().unwrap();
                    if s.quit {
                        break;
                    }
                    (s.mode == Mode::Listen && s.session != handled).then_some(s.session)
                };
                if let Some(session) = next {
                    handled = session;
                    unsafe { record(session, &record_state, &send, &wav) };
                }
                sleep(Duration::from_millis(30));
            }
        });
        Some(Voice { state, threads: vec![wake, recorder] })
    }

    /// "wake": wait for the wake phrase. "listen": take a question now. "follow": keep waiting for the next
    /// question. "barge": listen for an interruption while Pulse talks. "pause": ignore the microphone.
    pub fn command(&mut self, what: &str) {
        let mut s = self.state.lock().unwrap();
        match what {
            "wake" => s.set(Mode::Wake),
            "listen" => s.listen(false, false),
            "follow" => s.listen(false, true),
            "barge" => s.listen(true, false),
            "pause" => s.set(Mode::Paused),
            _ => {}
        }
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.state.lock().unwrap().quit = true;
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

// ---------------------------------------------------------------- wake phrase

/// Listens on the microphone until told to quit. With `test`, listens to that sound file instead and
/// returns when it ends.
unsafe fn wake_loop(phrase: &str, state: &Mutex<State>, send: &Send_, test: Option<&Path>) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let result = (|| {
            let recognizer: ISpRecognizer = CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_ALL)?;
            // the US English recogniser, whatever Windows' own language is
            let engines: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
            engines.SetId(SPCAT_RECOGNIZERS, false)?;
            let found = engines.EnumTokens(w!("Language=409"), PCWSTR::null())?;
            let mut engine = None;
            found.Next(1, &mut engine, None)?;
            let engine = engine.ok_or_else(|| windows::core::Error::new(windows::Win32::Foundation::E_FAIL, "no English speech recogniser"))?;
            recognizer.SetRecognizer(&engine)?;
            match test {
                Some(file) => {
                    let stream: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_ALL)?;
                    stream.BindToFile(&HSTRING::from(file), SPFM_OPEN_READONLY, None, None, 0)?;
                    recognizer.SetInput(&stream, true)?;
                }
                None => {
                    let microphone: ISpAudio = CoCreateInstance(&SpMMAudioIn, None, CLSCTX_ALL)?;
                    recognizer.SetInput(&microphone, true)?;
                }
            }

            let context = recognizer.CreateRecoContext()?;
            context.SetNotifyWin32Event()?;
            let flag = |event: SPEVENTENUM| 1u64 << event.0;
            let always = flag(SPEI_RESERVED1) | flag(SPEI_RESERVED2);
            let wanted = flag(SPEI_RECOGNITION) | flag(SPEI_END_SR_STREAM) | always;
            context.SetInterest(wanted, wanted)?;

            let grammar = context.CreateGrammar(1)?;
            grammar.ResetGrammar(0x409)?;
            let mut start = SPSTATEHANDLE::default();
            grammar.GetRule(w!("wake"), 1, (SPRAF_TopLevel.0 | SPRAF_Active.0) as u32, true, &mut start)?;
            grammar.AddWordTransition(start, SPSTATEHANDLE::default(), &HSTRING::from(phrase), w!(" "), SPWT_LEXICAL, 1.0, std::ptr::null())?;
            grammar.Commit(0)?;
            let properties: ISpProperties = recognizer.cast()?;
            let _ = properties.SetPropertyNum(w!("ResponseSpeed"), 400); // ms of silence that ends the phrase
            grammar.SetRuleState(PCWSTR::null(), std::ptr::null_mut(), SPRS_ACTIVE)?;
            recognizer.SetRecoState(if test.is_some() { SPRST_ACTIVE_ALWAYS } else { SPRST_ACTIVE })?;
            if test.is_none() {
                send(json!({ "event": "ready" }));
            }

            let started = Instant::now();
            loop {
                if state.lock().unwrap().quit || test.is_some() && started.elapsed() > Duration::from_secs(60) {
                    return Ok(());
                }
                let _ = context.WaitForNotifyEvent(50);
                loop {
                    let (mut event, mut fetched) = (SPEVENT::default(), 0u32);
                    if context.GetEvents(1, &mut event, &mut fetched).is_err() || fetched == 0 {
                        break;
                    }
                    let kind = event._bitfield & 0xFFFF;
                    if kind == SPEI_END_SR_STREAM.0 && test.is_some() {
                        return Ok(());
                    }
                    if kind != SPEI_RECOGNITION.0 || event.lParam.0 == 0 {
                        continue;
                    }
                    // the event hands over the result, which is released when dropped
                    let result = ISpRecoResult::from_raw(event.lParam.0 as *mut _);
                    let Ok(heard) = result.GetPhrase() else { continue };
                    let confidence = (*heard).Base.Rule.SREngineConfidence;
                    let seconds = (*heard).Base.ulAudioSizeTime as f64 / 1e7;
                    CoTaskMemFree(Some(heard as *const _));
                    if test.is_some() {
                        send(json!({ "event": "candidate", "confidence": confidence, "seconds": seconds }));
                    }
                    // Only a confident, short utterance counts, so the word inside a longer sentence does not.
                    let mut s = state.lock().unwrap();
                    if s.mode == Mode::Wake && confidence >= 0.85 && seconds <= 2.0 {
                        send(json!({ "event": "wake" }));
                        s.set(Mode::Listen);
                    }
                }
            }
        })();
        CoUninitialize();
        result
    }
}

// ---------------------------------------------------------------- recording a question

fn loudness(frame: &[u8]) -> f64 {
    let sum: f64 = frame.chunks_exact(2).map(|p| f64::from(i16::from_le_bytes([p[0], p[1]])).powi(2)).sum();
    (sum / (frame.len() / 2).max(1) as f64).sqrt()
}

#[derive(PartialEq, Debug)]
enum Outcome {
    More,
    Finished,
    Nothing, // nothing was said
}

/// Fed one frame at a time; decides where the question starts and ends.
struct Question {
    kept: Vec<u8>,
    lead: VecDeque<Vec<u8>>, // a little audio from before speech starts
    floor: f64,
    frames: u32,
    loud: u32,
    quiet: u32,
    speaking: bool,
    interrupted: bool,
}

impl Question {
    fn new() -> Question {
        Question { kept: Vec::new(), lead: VecDeque::new(), floor: 100.0, frames: 0, loud: 0, quiet: 0, speaking: false, interrupted: false }
    }

    fn add(&mut self, frame: &[u8], barge: bool, patient: bool) -> Outcome {
        let level = loudness(frame);
        // While Pulse is talking, demand a clearer voice so its own sound does not count.
        let voiced = level > if barge && !self.speaking { f64::max(900.0, self.floor * 4.0) } else { f64::max(350.0, self.floor * 3.0) };
        if !voiced {
            self.floor = self.floor * 0.9 + level * 0.1;
        }
        self.frames += 1;
        if !self.speaking {
            self.lead.push_back(frame.to_vec());
            if self.lead.len() > 5 {
                self.lead.pop_front();
            }
            self.loud = if voiced { self.loud + 1 } else { 0 };
            if self.loud >= if barge { 3 } else { 2 } {
                self.speaking = true;
                self.kept.extend(self.lead.iter().flatten());
                self.interrupted = barge;
                self.frames = 0;
            }
            if barge {
                return Outcome::More;
            }
            // 3 minutes, or 8 s, of silence
            return if !self.speaking && self.frames > if patient { 1800 } else { 80 } { Outcome::Nothing } else { Outcome::More };
        }
        self.kept.extend_from_slice(frame);
        self.quiet = if voiced { 0 } else { self.quiet + 1 };
        // 1.5 s pause, or 30 s in all
        if self.quiet >= 15 || self.frames > 300 { Outcome::Finished } else { Outcome::More }
    }

    fn save(&self, path: &Path) -> std::io::Result<()> {
        let size = self.kept.len() as u32;
        let mut out = Vec::with_capacity(44 + self.kept.len());
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + size).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&RATE.to_le_bytes());
        out.extend_from_slice(&(RATE * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&self.kept);
        std::fs::write(path, out)
    }
}

/// Records from the default microphone until the question ends or listening is cancelled.
unsafe fn record(mine: u32, state: &Mutex<State>, send: &Send_, wav: &Path) {
    let current = || {
        let s = state.lock().unwrap();
        (!s.quit && s.mode == Mode::Listen && s.session == mine).then_some((s.barge, s.patient))
    };
    let format = WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
    let failed = |send: &Send_| {
        state.lock().unwrap().set(Mode::Paused);
        send(json!({ "event": "error", "message": "could not open the microphone" }));
    };
    unsafe {
        let mut device = HWAVEIN::default();
        if waveInOpen(Some(&mut device), WAVE_MAPPER, &format, None, None, CALLBACK_NULL) != 0 {
            failed(send);
            return;
        }
        let size = std::mem::size_of::<WAVEHDR>() as u32;
        // the driver keeps these addresses until the device is closed
        let mut buffers = vec![[0u8; FRAME_BYTES]; 8];
        let mut headers: Vec<WAVEHDR> = buffers
            .iter_mut()
            .map(|b| WAVEHDR { lpData: windows::core::PSTR(b.as_mut_ptr()), dwBufferLength: FRAME_BYTES as u32, ..Default::default() })
            .collect();
        let base = headers.as_mut_ptr();
        for i in 0..headers.len() {
            waveInPrepareHeader(device, base.add(i), size);
            waveInAddBuffer(device, base.add(i), size);
        }
        waveInStart(device);
        let mut question = Question::new();
        let mut interrupted_once = false; // after an interruption it is an ordinary question
        let started = Instant::now();
        let (mut next, mut outcome) = (0, Outcome::More);
        while outcome == Outcome::More {
            let Some((barge, patient)) = current() else { break };
            let barge = barge && !interrupted_once;
            let header = std::ptr::read_volatile(base.add(next));
            if header.dwFlags & WHDR_DONE == 0 {
                if !barge && !patient && started.elapsed() > Duration::from_secs(40) {
                    outcome = Outcome::Nothing;
                }
                sleep(Duration::from_millis(20));
                continue;
            }
            let frame = std::slice::from_raw_parts(header.lpData.0, header.dwBytesRecorded as usize).to_vec();
            outcome = question.add(&frame, barge, patient);
            if !barge {
                // lets the orb ripple with the voice
                send(json!({ "event": "level", "v": (loudness(&frame) / 30.0).min(100.0) as u32 }));
            }
            if question.interrupted {
                question.interrupted = false;
                interrupted_once = true;
                state.lock().unwrap().barge = false;
                send(json!({ "event": "interrupt" }));
            }
            waveInAddBuffer(device, base.add(next), size);
            next = (next + 1) % headers.len();
        }
        waveInReset(device);
        for i in 0..headers.len() {
            waveInUnprepareHeader(device, base.add(i), size);
        }
        waveInClose(device);
        if outcome == Outcome::More || current().is_none() {
            return;
        }
        state.lock().unwrap().set(Mode::Paused);
        if outcome == Outcome::Nothing {
            send(json!({ "event": "timeout" }));
            return;
        }
        if question.save(wav).is_err() {
            failed(send);
            return;
        }
        send(json!({ "event": "transcribing" }));
        // on its own thread, so turning the microphone off never waits for Whisper
        let (send, wav) = (send.clone(), wav.to_path_buf());
        std::thread::spawn(move || {
            let text = transcribe(&wav).unwrap_or_default();
            let _ = std::fs::remove_file(&wav); // recordings are not kept
            send(json!({ "event": "heard", "text": text }));
        });
    }
}

fn transcribe(wav: &Path) -> Option<String> {
    let root = std::env::current_exe().ok()?.parent()?.join("whisper");
    let installed = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Programs\Pulse\whisper");
    let dir = if root.join("ready").is_file() { root } else { installed };
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).clamp(2, 8));
    let output = Command::new(dir.join(r"engine\Release\whisper-cli.exe"))
        .arg("-m")
        .arg(dir.join("ggml-small.en.bin"))
        .arg("-f")
        .arg(wav)
        .args(["-l", "en", "-nt", "-np", "-t", &threads.to_string()])
        .creation_flags(NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    // Drop sound descriptions such as [BLANK_AUDIO] or (music).
    let text = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !(l.starts_with('[') && l.ends_with(']') || l.starts_with('(') && l.ends_with(')')))
        .collect::<Vec<_>>()
        .join(" ");
    Some(text.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(amplitude: i16) -> Vec<u8> {
        (0..FRAME_BYTES / 2).flat_map(|i| (if i % 2 == 0 { amplitude } else { -amplitude }).to_le_bytes()).collect()
    }

    #[test]
    fn a_question_ends_after_a_pause() {
        let mut q = Question::new();
        assert_eq!(q.add(&tone(3000), false, false), Outcome::More);
        assert_eq!(q.add(&tone(3000), false, false), Outcome::More);
        for _ in 0..14 {
            assert_eq!(q.add(&tone(10), false, false), Outcome::More);
        }
        assert_eq!(q.add(&tone(10), false, false), Outcome::Finished);
        let mut silent = Question::new();
        assert!((0..80).all(|_| silent.add(&tone(10), false, false) == Outcome::More));
        assert_eq!(silent.add(&tone(10), false, false), Outcome::Nothing);
    }

    /// Needs Windows speech: set PULSE_TEST_WAVE to a sound file, then
    /// cargo test --release wake_on_a_file -- --ignored --nocapture
    #[test]
    #[ignore]
    fn wake_on_a_file() {
        let wave = PathBuf::from(std::env::var_os("PULSE_TEST_WAVE").expect("PULSE_TEST_WAVE"));
        let state = Mutex::new(State { mode: Mode::Wake, session: 0, barge: false, patient: false, quit: false });
        let send: Send_ = Arc::new(|event| println!("{event}"));
        unsafe { wake_loop("pulse", &state, &send, Some(&wave)) }.unwrap();
    }
}
