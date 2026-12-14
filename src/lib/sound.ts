// Tiny synthesized UI sounds for Big Picture (no audio files to ship).
let ctx: AudioContext | null = null;

function tone(freq: number, dur: number, vol: number, type: OscillatorType = "sine") {
  try {
    ctx ??= new AudioContext();
    const o = ctx.createOscillator();
    const g = ctx.createGain();
    o.type = type;
    o.frequency.value = freq;
    g.gain.setValueAtTime(vol, ctx.currentTime);
    g.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + dur);
    o.connect(g).connect(ctx.destination);
    o.start();
    o.stop(ctx.currentTime + dur);
  } catch { /* audio unavailable */ }
}

export const sfx = {
  move: () => tone(880, 0.045, 0.025, "triangle"),
  select: () => { tone(660, 0.07, 0.04, "triangle"); setTimeout(() => tone(990, 0.09, 0.035, "triangle"), 55); },
  back: () => tone(420, 0.08, 0.035, "triangle"),
};
