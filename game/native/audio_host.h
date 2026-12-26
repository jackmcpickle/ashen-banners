// The way out for sound, called only from the thread that mixes. See game/audio.blood.
#pragma once
#include <stddef.h>
#include <stdint.h>

// Sleeps until frames are wanted and returns how many: 0 after a while without need, -1 where nothing
// can ever play. The first call only answers which.
int32_t ab_audio_wait(void);
// Hands over frames, left and right by turns; `n` counts floats.
void ab_audio_push(const float *lr, size_t n);
void ab_audio_close(void);
