// AudioWorklet: kumpulkan 250 ms audio mono, kirim sebagai PCM16 beserta puncak volumenya
registerProcessor("sf-mic", class extends AudioWorkletProcessor {
  constructor() { super(); this.buf = new Int16Array(4000); this.n = 0; this.peak = 0; }
  process([input]) {
    for (const x of input[0] || []) {
      this.peak = Math.max(this.peak, Math.abs(x));
      this.buf[this.n++] = Math.max(-1, Math.min(1, x)) * 32767;
      if (this.n === this.buf.length) {
        this.port.postMessage({ pcm: this.buf.slice().buffer, peak: this.peak });
        this.n = this.peak = 0;
      }
    }
    return true;
  }
});
