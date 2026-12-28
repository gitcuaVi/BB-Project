//! 10.05: offline Windows speech adapter, isolated in a bounded child process. It reads both the
//! desktop (SAPI, System.Speech) voices and the OneCore voices that Windows Settings installs.
//! Only the static scripts are executable; announcement text travels through UTF-8 stdin.
use crate::{Announcement, SpeechSynthesizer, SynthesisError};
use std::time::Duration;

/// Installed voice adapter. Default selection requires an installed vi-VN voice; an explicit
/// installed voice name may be supplied for preview/testing. No audio device is opened.
#[derive(Clone)]
pub struct WindowsTts {
    timeout: Duration,
    engine: VoiceEngine,
    voice_name: Option<String>,
}

impl std::fmt::Debug for WindowsTts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowsTts")
            .field("timeout", &self.timeout)
            .field("engine", &self.engine)
            .field("has_explicit_voice", &self.voice_name.is_some())
            .finish()
    }
}

impl WindowsTts {
    /// Uses a desktop voice; [Self::detect] also finds OneCore voices.
    /// Set this budget below the outer fallback budget so the child is reaped first.
    pub fn new(timeout: Duration, voice_name: Option<String>) -> Result<Self, SynthesisError> {
        if timeout.is_zero()
            || timeout > Duration::from_secs(30)
            || voice_name.as_ref().is_some_and(|name| {
                name.is_empty() || name.len() > 256 || name.chars().any(char::is_control)
            })
        {
            return Err(SynthesisError::Unavailable);
        }
        Ok(Self {
            timeout,
            engine: VoiceEngine::Desktop,
            voice_name,
        })
    }
}

/// Which Windows speech API owns a voice. The two lists are separate: Windows Settings only adds
/// OneCore voices, and most Vietnamese voices are of that kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceEngine {
    Desktop,
    OneCore,
}

/// A voice the OS reports as installed and enabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledVoice {
    pub engine: VoiceEngine,
    pub culture: String,
    pub name: String,
}

#[cfg(windows)]
const MAX_VOICE_LIST_BYTES: usize = 64 * 1024;
const VIETNAMESE_CULTURE: &str = "vi-VN";

impl WindowsTts {
    /// Voices installed on this machine. Used by Studio to decide whether spoken announcements
    /// are possible; it never changes the OS voice settings.
    pub fn installed_voices(timeout: Duration) -> Result<Vec<InstalledVoice>, SynthesisError> {
        #[cfg(windows)]
        {
            let mut command = process::powershell()?;
            command.arg(include_str!("windows_voices.ps1"));
            parse_voices(&process::run_text(command, timeout)?)
        }
        #[cfg(not(windows))]
        {
            let _ = timeout;
            Err(SynthesisError::Unavailable)
        }
    }

    /// Builds the adapter only when speech can actually be produced: the preferred voice must be
    /// installed, or (without a preference) an installed `vi-VN` voice must exist.
    /// `Ok(None)` means "use the recorded clips"; it is not an error.
    pub fn detect(
        synthesis_timeout: Duration,
        probe_timeout: Duration,
        preferred_voice: Option<&str>,
    ) -> Result<Option<Self>, SynthesisError> {
        let installed = Self::installed_voices(probe_timeout)?;
        let Some(voice) = select_voice(&installed, preferred_voice) else {
            return Ok(None);
        };
        let adapter = Self::new(synthesis_timeout, Some(voice.name.clone()))?;
        Ok(Some(Self {
            engine: voice.engine,
            ..adapter
        }))
    }
}

#[cfg(any(windows, test))]
fn parse_voices(output: &str) -> Result<Vec<InstalledVoice>, SynthesisError> {
    output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let mut fields = line.trim_end_matches('\r').splitn(3, '\t');
            let engine = match fields.next() {
                Some("desktop") => VoiceEngine::Desktop,
                Some("onecore") => VoiceEngine::OneCore,
                _ => return Err(SynthesisError::InvalidAudio),
            };
            let culture = fields.next().ok_or(SynthesisError::InvalidAudio)?;
            let name = fields.next().ok_or(SynthesisError::InvalidAudio)?;
            if culture.is_empty() || name.is_empty() {
                return Err(SynthesisError::InvalidAudio);
            }
            Ok(InstalledVoice {
                engine,
                culture: culture.to_owned(),
                name: name.to_owned(),
            })
        })
        .collect()
}

fn select_voice<'a>(
    installed: &'a [InstalledVoice],
    preferred: Option<&str>,
) -> Option<&'a InstalledVoice> {
    match preferred {
        Some(name) => installed.iter().find(|voice| voice.name == name),
        None => installed
            .iter()
            .find(|voice| voice.culture == VIETNAMESE_CULTURE),
    }
}

impl SpeechSynthesizer for WindowsTts {
    fn synthesize(&self, announcement: &Announcement) -> Result<Vec<i16>, SynthesisError> {
        #[cfg(windows)]
        {
            let mut command = process::powershell()?;
            // Always override inherited configuration, including for default selection.
            command.env("LQS_TTS_VOICE", self.voice_name.as_deref().unwrap_or(""));
            match self.engine {
                VoiceEngine::Desktop => {
                    command.arg(include_str!("windows_tts.ps1"));
                    process::run(command, announcement.text(), self.timeout)
                }
                VoiceEngine::OneCore => {
                    command.arg(include_str!("windows_onecore_tts.ps1"));
                    let wav = process::run_bytes(command, announcement.text(), self.timeout)?;
                    crate::speech_wav::decode_speech_wav(&wav)
                        .map_err(|_| SynthesisError::InvalidAudio)
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = announcement;
            Err(SynthesisError::Unavailable)
        }
    }

    fn is_ai_voice(&self) -> bool {
        // Keep the existing synthetic-voice disclosure visible for OS-generated speech.
        true
    }
}

#[cfg(any(windows, test))]
fn decode_pcm(bytes: &[u8]) -> Result<Vec<i16>, SynthesisError> {
    if bytes.is_empty()
        || !bytes.len().is_multiple_of(2)
        || bytes.len() > crate::wav::MAX_SAMPLES * 2
    {
        return Err(SynthesisError::InvalidAudio);
    }
    Ok(bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect())
}

#[cfg(windows)]
mod process {
    use super::*;
    use std::io::{Read, Write};
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc::{RecvTimeoutError, sync_channel};
    use std::time::Instant;

    pub(super) fn powershell() -> Result<Command, SynthesisError> {
        let root = std::env::var_os("SystemRoot").ok_or(SynthesisError::Unavailable)?;
        let executable =
            std::path::PathBuf::from(root).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        if !executable.is_absolute() {
            return Err(SynthesisError::Unavailable);
        }
        let mut command = Command::new(executable);
        command.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"]);
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        Ok(command)
    }

    /// Kill and reap before returning; do not leave a synthesis process after timeout.
    fn terminate(child: &mut Child) -> Result<(), SynthesisError> {
        if child
            .try_wait()
            .map_err(|_| SynthesisError::Unavailable)?
            .is_none()
        {
            child.kill().map_err(|_| SynthesisError::Unavailable)?;
        }
        child.wait().map_err(|_| SynthesisError::Unavailable)?;
        Ok(())
    }

    /// Runs a static script with no input and returns bounded UTF-8 stdout.
    pub(super) fn run_text(
        mut command: Command,
        timeout: Duration,
    ) -> Result<String, SynthesisError> {
        let started = Instant::now();
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| SynthesisError::Unavailable)?;
        let Some(output) = child.stdout.take() else {
            terminate(&mut child)?;
            return Err(SynthesisError::Unavailable);
        };
        let (sender, receiver) = sync_channel(1);
        let reader = match std::thread::Builder::new()
            .name("windows-voices-pipe".into())
            .spawn(move || {
                let mut bytes = Vec::new();
                let result = output
                    .take((MAX_VOICE_LIST_BYTES + 1) as u64)
                    .read_to_end(&mut bytes)
                    .map(|_| bytes)
                    .map_err(|_| SynthesisError::Unavailable);
                let _ = sender.send(result);
            }) {
            Ok(reader) => reader,
            Err(_) => {
                terminate(&mut child)?;
                return Err(SynthesisError::Unavailable);
            }
        };
        let result = match receiver.recv_timeout(timeout.saturating_sub(started.elapsed())) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => Err(SynthesisError::Timeout),
            Err(RecvTimeoutError::Disconnected) => Err(SynthesisError::Unavailable),
        };
        let exit = terminate_with_status(&mut child, started, timeout);
        let joined = reader.join().map_err(|_| SynthesisError::Unavailable);
        joined?;
        let bytes = result?;
        if !exit? || bytes.len() > MAX_VOICE_LIST_BYTES {
            return Err(SynthesisError::Unavailable);
        }
        String::from_utf8(bytes).map_err(|_| SynthesisError::InvalidAudio)
    }

    /// Like `terminate`, but reports whether the child had already exited successfully.
    fn terminate_with_status(
        child: &mut Child,
        started: Instant,
        timeout: Duration,
    ) -> Result<bool, SynthesisError> {
        // Closed stdout does not mean the process exited yet; wait within the same deadline.
        let succeeded = loop {
            match child.try_wait().map_err(|_| SynthesisError::Unavailable)? {
                Some(status) => break status.success(),
                None if started.elapsed() < timeout => std::thread::sleep(Duration::from_millis(5)),
                None => break false,
            }
        };
        terminate(child)?;
        Ok(succeeded)
    }

    pub(super) fn run(
        command: Command,
        text: &str,
        timeout: Duration,
    ) -> Result<Vec<i16>, SynthesisError> {
        decode_pcm(&run_bytes(command, text, timeout)?)
    }

    /// Gives a static script the text on stdin and returns its bounded stdout.
    pub(super) fn run_bytes(
        mut command: Command,
        text: &str,
        timeout: Duration,
    ) -> Result<Vec<u8>, SynthesisError> {
        // Bound input independently of the announcement constructor.
        if text.is_empty() || text.chars().count() > crate::MAX_ANNOUNCEMENT_CHARS {
            return Err(SynthesisError::Unavailable);
        }
        let started = Instant::now();
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| SynthesisError::Unavailable)?;
        let Some(mut input) = child.stdin.take() else {
            terminate(&mut child)?;
            return Err(SynthesisError::Unavailable);
        };
        let Some(output) = child.stdout.take() else {
            terminate(&mut child)?;
            return Err(SynthesisError::Unavailable);
        };
        let text = text.to_owned();
        let (sender, receiver) = sync_channel(1);
        let reader = match std::thread::Builder::new()
            .name("windows-tts-pipe".into())
            .spawn(move || {
                let result = (|| {
                    input
                        .write_all(text.as_bytes())
                        .map_err(|_| SynthesisError::Unavailable)?;
                    drop(input); // EOF lets the static script start synthesis.
                    let mut bytes = Vec::new();
                    output
                        .take((crate::wav::MAX_SAMPLES * 2 + 1) as u64)
                        .read_to_end(&mut bytes)
                        .map_err(|_| SynthesisError::Unavailable)?;
                    if bytes.len() > crate::wav::MAX_SAMPLES * 2 {
                        return Err(SynthesisError::InvalidAudio);
                    }
                    Ok(bytes)
                })();
                // Receiver is intentionally gone when the owner times out.
                let _ = sender.send(result);
            }) {
            Ok(reader) => reader,
            Err(_) => {
                terminate(&mut child)?;
                return Err(SynthesisError::Unavailable);
            }
        };
        let result = match receiver.recv_timeout(timeout.saturating_sub(started.elapsed())) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => Err(SynthesisError::Timeout),
            Err(RecvTimeoutError::Disconnected) => Err(SynthesisError::Unavailable),
        };
        // Even a process that closes stdout early must exit within the same deadline.
        let result = result.and_then(|samples| {
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        break if status.success() {
                            Ok(samples)
                        } else {
                            Err(SynthesisError::Unavailable)
                        };
                    }
                    Ok(None) if started.elapsed() < timeout => {
                        std::thread::sleep(Duration::from_millis(5))
                    }
                    Ok(None) => break Err(SynthesisError::Timeout),
                    Err(_) => break Err(SynthesisError::Unavailable),
                }
            }
        });
        let cleanup = terminate(&mut child);
        let joined = reader.join().map_err(|_| SynthesisError::Unavailable);
        cleanup?;
        joined?;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(culture: &str, name: &str) -> InstalledVoice {
        InstalledVoice {
            engine: VoiceEngine::Desktop,
            culture: culture.into(),
            name: name.into(),
        }
    }

    #[test]
    fn parses_voice_list_and_rejects_malformed_lines() {
        assert_eq!(
            parse_voices("desktop\ten-US\tMicrosoft Zira\r\nonecore\tvi-VN\tMicrosoft An\r\n\r\n"),
            Ok(vec![
                voice("en-US", "Microsoft Zira"),
                onecore("vi-VN", "Microsoft An")
            ])
        );
        assert_eq!(parse_voices(""), Ok(vec![]));
        for bad in [
            "no tab here",
            "vi-VN\tMicrosoft An",
            "onecore\t\tname",
            "onecore\tvi-VN\t",
            "other\tvi-VN\tname",
        ] {
            assert_eq!(parse_voices(bad), Err(SynthesisError::InvalidAudio));
        }
    }

    #[test]
    fn selects_vietnamese_by_default_and_only_installed_preferred_voices() {
        let installed = [voice("en-US", "Zira"), voice("vi-VN", "HoaiMy")];
        assert_eq!(select_voice(&installed, None), Some(&installed[1]));
        assert_eq!(select_voice(&installed, Some("Zira")), Some(&installed[0]));
        assert_eq!(select_voice(&installed, Some("Missing")), None);
        // A desktop voice that already works stays the choice when a OneCore voice is added.
        let both = [voice("vi-VN", "HoaiMy"), onecore("vi-VN", "Microsoft An")];
        assert_eq!(select_voice(&both, None), Some(&both[0]));
        assert_eq!(select_voice(&both[1..], None), Some(&both[1]));
        // English-only machines get clips, not mispronounced Vietnamese.
        assert_eq!(select_voice(&installed[..1], None), None);
    }

    fn onecore(culture: &str, name: &str) -> InstalledVoice {
        InstalledVoice {
            engine: VoiceEngine::OneCore,
            ..voice(culture, name)
        }
    }

    #[cfg(windows)]
    #[test]
    fn lists_installed_voices_from_the_os() {
        let voices = WindowsTts::installed_voices(Duration::from_secs(20)).unwrap_or_default();
        assert!(
            voices
                .iter()
                .all(|v| !v.name.is_empty() && !v.culture.is_empty())
        );
        assert!(
            WindowsTts::installed_voices(Duration::from_millis(1)).is_err(),
            "a 1 ms budget cannot start PowerShell"
        );
    }

    #[test]
    fn rejects_invalid_configuration_and_pcm() {
        for budget in [Duration::ZERO, Duration::from_secs(31)] {
            assert!(WindowsTts::new(budget, None).is_err());
        }
        for voice in ["", "voice\n", &"x".repeat(257)] {
            assert!(WindowsTts::new(Duration::from_secs(1), Some(voice.into())).is_err());
        }
        assert_eq!(decode_pcm(&[1, 0, 254, 255]), Ok(vec![1, -2]));
        for bytes in [vec![], vec![0], vec![0; crate::wav::MAX_SAMPLES * 2 + 2]] {
            assert_eq!(decode_pcm(&bytes), Err(SynthesisError::InvalidAudio));
        }
        assert_eq!(
            decode_pcm(&vec![0; crate::wav::MAX_SAMPLES * 2]).map(|s| s.len()),
            Ok(crate::wav::MAX_SAMPLES)
        );
    }

    #[test]
    fn unavailable_os_voice_uses_clip_through_the_public_synthesizer_port()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::{AnnouncementKind, BreakerPolicy, ClipLibrary, FallbackSynthesizer, announce};
        use live_quiz_domain::{Count, RoundCounts, RoundResult};
        use std::sync::Arc;
        let announcement = announce(&RoundResult::new(
            "LIGHTER".into(),
            None,
            None,
            RoundCounts {
                correct_users_count: Count::new(0)?,
                unique_participants_count: Count::new(0)?,
                accepted_comment_count: Count::new(0)?,
            },
        )?);
        let provider = WindowsTts::new(
            Duration::from_secs(10),
            Some("LQS nonexistent fixture voice".into()),
        )?;
        let fallback = FallbackSynthesizer::new(
            Some(Arc::new(provider)),
            ClipLibrary::chimes(),
            BreakerPolicy {
                job_budget: Duration::from_secs(15),
                ..BreakerPolicy::default()
            },
            Arc::new(|| 0),
        );
        assert_eq!(
            fallback.synthesize(&announcement)?,
            ClipLibrary::chimes().clip(AnnouncementKind::NoWinner)
        );
        assert_eq!(
            fallback.health().last_failure,
            Some(SynthesisError::Unavailable)
        );
        assert_eq!(fallback.health().fallback_jobs_total, 1);
        assert!(fallback.is_ai_voice());
        Ok(())
    }

    #[cfg(windows)]
    fn scripted(script: &str, text: &str, budget: Duration) -> Result<Vec<i16>, SynthesisError> {
        let mut command = process::powershell()?;
        command.arg(script);
        process::run(command, text, budget)
    }

    #[cfg(windows)]
    #[test]
    fn process_bounds_output_handles_exit_and_reaps_timeout() {
        let budget = Duration::from_secs(10);
        assert_eq!(
            scripted(
                "[Console]::OpenStandardOutput().Write([byte[]](1,0,254,255),0,4)",
                "test",
                budget
            ),
            Ok(vec![1, -2])
        );
        assert_eq!(
            scripted("exit 2", "test", budget),
            Err(SynthesisError::Unavailable)
        );
        assert_eq!(
            scripted(
                "[Console]::OpenStandardOutput().WriteByte(1)",
                "test",
                budget
            ),
            Err(SynthesisError::InvalidAudio)
        );
        assert_eq!(
            scripted(
                "$b = [byte[]]::new(1440002); [Console]::OpenStandardOutput().Write($b,0,$b.Length)",
                "test",
                budget
            ),
            Err(SynthesisError::InvalidAudio)
        );
        let started = std::time::Instant::now();
        assert_eq!(
            scripted(
                "Start-Sleep -Seconds 60",
                "test",
                Duration::from_millis(100)
            ),
            Err(SynthesisError::Timeout)
        );
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[cfg(windows)]
    #[test]
    fn stdin_round_trips_unicode_and_shell_metacharacters_as_plain_text()
    -> Result<(), SynthesisError> {
        let text = "Đáp án '$(); <speak> & ` tiếng Việt";
        let script = "[Console]::InputEncoding = [Text.UTF8Encoding]::new($false); $s = [Console]::In.ReadToEnd(); $b = [Text.Encoding]::Unicode.GetBytes($s); [Console]::OpenStandardOutput().Write($b,0,$b.Length)";
        let actual = scripted(script, text, Duration::from_secs(10))?;
        let expected: Vec<i16> = text.encode_utf16().map(|unit| unit as i16).collect();
        assert_eq!(actual, expected);
        Ok(())
    }

    /// Any OneCore voice stands in for "Microsoft An"; a Windows image without one has nothing to
    /// test here.
    #[cfg(windows)]
    #[test]
    fn a_onecore_voice_speaks_through_the_same_adapter() -> Result<(), Box<dyn std::error::Error>> {
        use crate::announce;
        use live_quiz_domain::{Count, RoundCounts, RoundResult};
        let voices = WindowsTts::installed_voices(Duration::from_secs(20))?;
        let Some(voice) = voices
            .into_iter()
            .find(|voice| voice.engine == VoiceEngine::OneCore)
        else {
            return Ok(());
        };
        let announcement = announce(&RoundResult::new(
            "LIGHTER".into(),
            None,
            None,
            RoundCounts {
                correct_users_count: Count::new(0)?,
                unique_participants_count: Count::new(0)?,
                accepted_comment_count: Count::new(0)?,
            },
        )?);
        let adapter = |name: &str| WindowsTts {
            timeout: Duration::from_secs(15),
            engine: VoiceEngine::OneCore,
            voice_name: Some(name.into()),
        };
        let samples = adapter(&voice.name).synthesize(&announcement)?;
        assert!(samples.len() > 24_000 && samples.iter().any(|sample| sample.abs() > 1_000));
        assert!(crate::encode_wav(&samples).is_ok());
        assert_eq!(
            adapter("LQS nonexistent fixture voice").synthesize(&announcement),
            Err(SynthesisError::Unavailable)
        );
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn installed_system_voice_produces_contract_audio_and_missing_voice_fails()
    -> Result<(), SynthesisError> {
        // Windows CI images supply SAPI desktop voices. Choose one explicitly for this
        // smoke test; production default still requires vi-VN rather than an English voice.
        let script = format!(
            "Add-Type -AssemblyName System.Speech; $probe = [System.Speech.Synthesis.SpeechSynthesizer]::new(); $env:LQS_TTS_VOICE = ($probe.GetInstalledVoices() | Where-Object Enabled | Select-Object -First 1).VoiceInfo.Name; $probe.Dispose(); {}",
            include_str!("windows_tts.ps1")
        );
        let samples = scripted(&script, "Xin chào. Hello.", Duration::from_secs(15))?;
        assert!(samples.iter().any(|sample| *sample != 0));
        let wav = crate::encode_wav(&samples).map_err(|_| SynthesisError::InvalidAudio)?;
        assert_eq!(
            crate::decode_wav(&wav).map_err(|_| SynthesisError::InvalidAudio)?,
            samples
        );
        let mut command = process::powershell()?;
        command.arg(include_str!("windows_tts.ps1"));
        command.env("LQS_TTS_VOICE", "LQS nonexistent fixture voice");
        assert_eq!(
            process::run(command, "hello", Duration::from_secs(10)),
            Err(SynthesisError::Unavailable)
        );
        Ok(())
    }
}
