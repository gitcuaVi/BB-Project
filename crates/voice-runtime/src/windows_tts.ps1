$ErrorActionPreference = 'Stop'
[Console]::InputEncoding = [System.Text.UTF8Encoding]::new($false)
try {
    Add-Type -AssemblyName System.Speech
    $announcementText = [Console]::In.ReadToEnd()
    $synthesizer = [System.Speech.Synthesis.SpeechSynthesizer]::new()
    $audioStream = [System.IO.MemoryStream]::new()
    try {
        $voiceName = [Environment]::GetEnvironmentVariable('LQS_TTS_VOICE')
        if ([string]::IsNullOrEmpty($voiceName)) {
            $voice = $synthesizer.GetInstalledVoices() | Where-Object {
                $_.Enabled -and $_.VoiceInfo.Culture.Name -eq 'vi-VN'
            } | Select-Object -First 1
            if ($null -eq $voice) { exit 2 }
            $voiceName = $voice.VoiceInfo.Name
        }
        $synthesizer.SelectVoice($voiceName)
        $format = [System.Speech.AudioFormat.SpeechAudioFormatInfo]::new(
            24000,
            [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen,
            [System.Speech.AudioFormat.AudioChannel]::Mono
        )
        $synthesizer.SetOutputToAudioStream($audioStream, $format)
        # Speak(string) treats content as plain text, never PowerShell or SSML.
        $synthesizer.Speak($announcementText)
        $synthesizer.SetOutputToNull()
        if ($audioStream.Length -eq 0 -or $audioStream.Length -gt 1440000) { exit 3 }
        $outputStream = [Console]::OpenStandardOutput()
        $audioStream.Position = 0
        $audioStream.CopyTo($outputStream)
        $outputStream.Flush()
    } finally {
        $synthesizer.Dispose()
        $audioStream.Dispose()
    }
} catch {
    # Do not emit exception messages: they can contain announcement text.
    exit 2
}
