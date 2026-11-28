const sampleRate = 24_000;
const sampleCount = 19_200;
const headerLength = 44;
const peak = 0.12;
const fadeSamples = 480;

/** Short, quiet tone with a fade at both ends to avoid clicks. */
export function createTestTone(): ArrayBuffer {
  const buffer = new ArrayBuffer(headerLength + sampleCount * 2);
  const view = new DataView(buffer);
  const fourCC = (offset: number, label: string) => {
    for (let index = 0; index < label.length; index += 1) {
      view.setUint8(offset + index, label.charCodeAt(index));
    }
  };
  fourCC(0, "RIFF");
  view.setUint32(4, buffer.byteLength - 8, true);
  fourCC(8, "WAVE");
  fourCC(12, "fmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true); // PCM
  view.setUint16(22, 1, true); // mono
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, sampleRate * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  fourCC(36, "data");
  view.setUint32(40, sampleCount * 2, true);
  for (let index = 0; index < sampleCount; index += 1) {
    const fade = Math.min(index / fadeSamples, (sampleCount - index - 1) / fadeSamples, 1);
    const wave = Math.sin(2 * Math.PI * 660 * index / sampleRate);
    view.setInt16(headerLength + index * 2, Math.round(wave * fade * peak * 32_767), true);
  }
  return buffer;
}
