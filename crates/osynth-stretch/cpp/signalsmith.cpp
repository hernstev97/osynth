// Dünne C-Schicht über Signalsmith Stretch (C++-Template, MIT), damit Rust es über eine
// einfache C-ABI aufrufen kann. Gleiche Einstellungen wie im Blindtest (presetDefault,
// fester Zufalls-Seed). Dazu die Bausteine von `exact()`, damit Rust stückweise rendern
// und dazwischen abbrechen kann.
#include "signalsmith-stretch.h"

using SS = signalsmith::stretch::SignalsmithStretch<float>;

extern "C" {

void *osynth_ss_new(int channels, float sampleRate, long seed) {
    auto *s = new SS(seed);
    s->presetDefault(channels, sampleRate);
    return s;
}
void osynth_ss_delete(void *h) { delete static_cast<SS *>(h); }
void osynth_ss_set_transpose_semitones(void *h, float semitones) {
    static_cast<SS *>(h)->setTransposeSemitones(semitones);
}
int osynth_ss_input_latency(void *h) { return static_cast<SS *>(h)->inputLatency(); }
int osynth_ss_output_latency(void *h) { return static_cast<SS *>(h)->outputLatency(); }
int osynth_ss_output_seek_length(void *h, float rate) {
    return static_cast<SS *>(h)->outputSeekLength(rate);
}
void osynth_ss_output_seek(void *h, const float *const *in, int inputLength) {
    static_cast<SS *>(h)->outputSeek(in, inputLength);
}
void osynth_ss_process(void *h, const float *const *in, int inSamples, float *const *out, int outSamples) {
    static_cast<SS *>(h)->process(in, inSamples, out, outSamples);
}
void osynth_ss_flush(void *h, float *const *out, int outSamples, float rate) {
    static_cast<SS *>(h)->flush(out, outSamples, rate);
}

}
