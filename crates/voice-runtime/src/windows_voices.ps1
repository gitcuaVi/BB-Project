$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$tab = [char]9
$listed = 0
# Each engine is optional: a machine without one of them still offers the voices of the other.
try {
    Add-Type -AssemblyName System.Speech
    $synthesizer = [System.Speech.Synthesis.SpeechSynthesizer]::new()
    try {
        foreach ($voice in $synthesizer.GetInstalledVoices()) {
            if ($voice.Enabled) {
                [Console]::Out.WriteLine('desktop' + $tab + $voice.VoiceInfo.Culture.Name + $tab + $voice.VoiceInfo.Name)
            }
        }
    } finally {
        $synthesizer.Dispose()
    }
    $listed++
} catch { }
try {
    $null = [Windows.Media.SpeechSynthesis.SpeechSynthesizer, Windows.Media.SpeechSynthesis, ContentType = WindowsRuntime]
    foreach ($voice in [Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices) {
        [Console]::Out.WriteLine('onecore' + $tab + $voice.Language + $tab + $voice.DisplayName)
    }
    $listed++
} catch { }
if ($listed -eq 0) { exit 2 }
