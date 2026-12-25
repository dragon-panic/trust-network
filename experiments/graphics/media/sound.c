// Trusted test device. Accept bounded decoded mono PCM only, with the
// player controls on stdin after the preload. No media parser or file names.
#include <SDL3/SDL.h>
#include <stdio.h>

int main(void) {
    Uint32 size;
    static Uint8 pcm[8 * 48000 * 2];
    if (fread(&size, 4, 1, stdin) != 1 || !size || size > sizeof(pcm) || size % 2 ||
        fread(pcm, 1, size, stdin) != size) return 1;
    if (!SDL_SetHintWithPriority(SDL_HINT_AUDIO_DRIVER, "dummy", SDL_HINT_OVERRIDE) ||
        !SDL_Init(SDL_INIT_AUDIO)) return 1;
    SDL_AudioSpec spec = {.format = SDL_AUDIO_S16LE, .channels = 1, .freq = 48000};
    SDL_AudioStream *s = SDL_OpenAudioDeviceStream(SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, NULL, NULL);
    if (!s || !SDL_PutAudioStreamData(s, pcm, size) || !SDL_FlushAudioStream(s)) return 1;
    setvbuf(stdout, NULL, _IONBF, 0);
    puts("READY");
    for (;;) {
        int command = getchar();
        if (command == 'q' || command == EOF) break;
        if (command == 'p') {
            if (!SDL_PauseAudioStreamDevice(s) || !SDL_AudioStreamDevicePaused(s)) return 1;
            puts("PAUSED");
        } else if (command == 'g') {
            if (!SDL_ResumeAudioStreamDevice(s) || SDL_AudioStreamDevicePaused(s)) return 1;
            puts("PLAYING");
        } else if (command == 'm' || command == 'u') {
            float gain = command == 'm' ? 0.f : .5f;
            if (!SDL_SetAudioStreamGain(s, gain) || SDL_GetAudioStreamGain(s) != gain) return 1;
            puts(command == 'm' ? "MUTED" : "HALF");
        } else if (command == 'e' || command == 'c') {
            Uint32 ms = 0;
            if (command == 'c' && (fread(&ms, 4, 1, stdin) != 1 || ms > size / 96)) return 1;
            int target = command == 'e' ? 0 : (int)(size - ms * 96);
            int queued;
            while ((queued = SDL_GetAudioStreamQueued(s)) > target) SDL_Delay(1);
            if (queued < 0) return 1;
            puts(command == 'e' ? "ENDED" : "DUE");
        } else return 1;
    }
    SDL_DestroyAudioStream(s);
    SDL_Quit();
    return 0;
}
