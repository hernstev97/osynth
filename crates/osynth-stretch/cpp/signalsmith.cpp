// Dünne C-Schicht über Signalsmith Stretch (C++-Template, MIT), damit Rust es über eine
// einfache C-ABI aufrufen kann. Gleiche Einstellungen wie im Blindtest (presetDefault,
// fester Zufalls-Seed). Dazu die Bausteine von `exact()`, damit Rust stückweise rendern
// und dazwischen abbrechen kann.
#include "signalsmith-stretch.h"

#include <cmath>
#include <memory>

using SS = signalsmith::stretch::SignalsmithStretch<float>;

extern "C" {

void *osynth_ss_new(int channels, float sampleRate, long seed) {
    if (channels < 1 || channels > 64) {
        return nullptr;
    }
    if (!std::isfinite(sampleRate) || sampleRate < 1000.0f || sampleRate > 768000.0f) {
        return nullptr;
    }
    try {
        auto s = std::make_unique<SS>(seed);
        s->presetDefault(channels, sampleRate);
        return s.release();
    } catch (...) {
        return nullptr;
    }
}

void osynth_ss_delete(void *h) {
    if (!h) {
        return;
    }
    try {
        delete static_cast<SS *>(h);
    } catch (...) {
    }
}

void osynth_ss_set_transpose_semitones(void *h, float semitones) {
    if (!h || !std::isfinite(semitones)) {
        return;
    }
    if (semitones < -48.0f) {
        semitones = -48.0f;
    } else if (semitones > 48.0f) {
        semitones = 48.0f;
    }
    try {
        static_cast<SS *>(h)->setTransposeSemitones(semitones);
    } catch (...) {
    }
}

int osynth_ss_input_latency(void *h) {
    if (!h) {
        return 0;
    }
    try {
        return static_cast<SS *>(h)->inputLatency();
    } catch (...) {
        return 0;
    }
}

int osynth_ss_output_latency(void *h) {
    if (!h) {
        return 0;
    }
    try {
        return static_cast<SS *>(h)->outputLatency();
    } catch (...) {
        return 0;
    }
}

int osynth_ss_output_seek_length(void *h, float rate) {
    if (!h || !std::isfinite(rate) || rate <= 0.0f) {
        return 0;
    }
    if (rate > 1024.0f) {
        rate = 1024.0f;
    }
    try {
        return static_cast<SS *>(h)->outputSeekLength(rate);
    } catch (...) {
        return 0;
    }
}

void osynth_ss_output_seek(void *h, const float *const *in, int inputLength) {
    if (!h || !in || inputLength < 0) {
        return;
    }
    try {
        static_cast<SS *>(h)->outputSeek(in, inputLength);
    } catch (...) {
    }
}

void osynth_ss_process(void *h, const float *const *in, int inSamples, float *const *out, int outSamples) {
    if (!h || !in || !out || inSamples < 0 || outSamples < 0) {
        return;
    }
    try {
        static_cast<SS *>(h)->process(in, inSamples, out, outSamples);
    } catch (...) {
    }
}

void osynth_ss_flush(void *h, float *const *out, int outSamples, float rate) {
    if (!h || !out || outSamples <= 0 || !std::isfinite(rate) || rate < 0.0f) {
        return;
    }
    if (rate > 1024.0f) {
        rate = 1024.0f;
    }
    try {
        static_cast<SS *>(h)->flush(out, outSamples, rate);
    } catch (...) {
    }
}

}
