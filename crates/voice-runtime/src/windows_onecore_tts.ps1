$ErrorActionPreference = 'Stop'
[Console]::InputEncoding = [System.Text.UTF8Encoding]::new($false)
try {
    Add-Type -AssemblyName System.Runtime.WindowsRuntime
    $null = [Windows.Media.SpeechSynthesis.SpeechSynthesizer, Windows.Media.SpeechSynthesis, ContentType = WindowsRuntime]
    $null = [Windows.Media.SpeechSynthesis.SpeechSynthesisStream, Windows.Media.SpeechSynthesis, ContentType = WindowsRuntime]
    $announcementText = [Console]::In.ReadToEnd()
    $voiceName = [Environment]::GetEnvironmentVariable('LQS_TTS_VOICE')
    $voice = [Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices | Where-Object {
        $_.DisplayName -eq $voiceName
    } | Select-Object -First 1
    if ($null -eq $voice) { exit 2 }
    $synthesizer = [Windows.Media.SpeechSynthesis.SpeechSynthesizer]::new()
    try {
        $synthesizer.Voice = $voice
        # Windows PowerShell cannot await a WinRT operation, so it goes through a .NET task.
        $asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
            $_.Name -eq 'AsTask' -and $_.IsGenericMethod -and
            $_.GetGenericArguments().Count -eq 1 -and $_.GetParameters().Count -eq 1
        } | Select-Object -First 1
        # SynthesizeText treats content as plain text, never PowerShell or SSML.
        $operation = $synthesizer.SynthesizeTextToStreamAsync($announcementText)
        $task = $asTask.MakeGenericMethod([Windows.Media.SpeechSynthesis.SpeechSynthesisStream]).Invoke($null, @($operation))
        $speech = $task.GetAwaiter().GetResult()
        if ($speech.Size -eq 0 -or $speech.Size -gt 1440000) { exit 3 }
        # A complete WAV: its header tells the caller the sample rate of this voice.
        $outputStream = [Console]::OpenStandardOutput()
        [System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($speech).CopyTo($outputStream)
        $outputStream.Flush()
    } finally {
        $synthesizer.Dispose()
    }
} catch {
    # Do not emit exception messages: they can contain announcement text.
    exit 2
}
