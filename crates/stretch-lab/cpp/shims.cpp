// Dünne C-Schicht, damit Rust Signalsmith Stretch (C++-Template) und SoundTouch (C++-Klasse)
// über eine einfache C-ABI aufrufen kann.
#include "signalsmith-stretch.h"
#include <SoundTouch.h>
#include <cmath>

using SS = signalsmith::stretch::SignalsmithStretch<float>;

extern "C" {

void *ss_new(int channels, float sampleRate, long seed) {
    auto *s = new SS(seed);
    s->presetDefault(channels, sampleRate);
    return s;
}
void ss_delete(void *h) { delete static_cast<SS *>(h); }
void ss_set_transpose_semitones(void *h, float semitones) {
    static_cast<SS *>(h)->setTransposeSemitones(semitones);
}
int ss_input_latency(void *h) { return static_cast<SS *>(h)->inputLatency(); }
int ss_output_latency(void *h) { return static_cast<SS *>(h)->outputLatency(); }
int ss_block_samples(void *h) { return static_cast<SS *>(h)->blockSamples(); }
int ss_interval_samples(void *h) { return static_cast<SS *>(h)->intervalSamples(); }
void ss_process(void *h, const float *const *in, int inSamples, float *const *out, int outSamples) {
    static_cast<SS *>(h)->process(in, inSamples, out, outSamples);
}
void ss_version(int *v) {
    v[0] = int(SS::version[0]);
    v[1] = int(SS::version[1]);
    v[2] = int(SS::version[2]);
}

void *st_new(int sampleRate, int channels) {
    auto *s = new soundtouch::SoundTouch();
    s->setSampleRate(sampleRate);
    s->setChannels(channels);
    return s;
}
void st_delete(void *h) { delete static_cast<soundtouch::SoundTouch *>(h); }
void st_set_tempo(void *h, double tempo) { static_cast<soundtouch::SoundTouch *>(h)->setTempo(tempo); }
void st_set_pitch_semitones(void *h, double st) {
    static_cast<soundtouch::SoundTouch *>(h)->setPitchSemiTones(st);
}
void st_put(void *h, const float *interleaved, unsigned frames) {
    static_cast<soundtouch::SoundTouch *>(h)->putSamples(interleaved, frames);
}
unsigned st_receive(void *h, float *interleaved, unsigned maxFrames) {
    return static_cast<soundtouch::SoundTouch *>(h)->receiveSamples(interleaved, maxFrames);
}
unsigned st_available(void *h) { return static_cast<soundtouch::SoundTouch *>(h)->numSamples(); }
int st_get_setting(void *h, int id) { return static_cast<soundtouch::SoundTouch *>(h)->getSetting(id); }
const char *st_version() { return soundtouch::SoundTouch::getVersionString(); }

}
