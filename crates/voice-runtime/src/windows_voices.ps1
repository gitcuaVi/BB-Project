$ErrorActionPreference = 'Stop'
try {
    Add-Type -AssemblyName System.Speech
    $synthesizer = [System.Speech.Synthesis.SpeechSynthesizer]::new()
    try {
        foreach ($voice in $synthesizer.GetInstalledVoices()) {
            if ($voice.Enabled) {
                [Console]::Out.WriteLine($voice.VoiceInfo.Culture.Name + "`t" + $voice.VoiceInfo.Name)
            }
        }
    } finally {
        $synthesizer.Dispose()
    }
} catch {
    exit 2
}
